//! Slice engine: one input device -> gain/mute -> one output device (A1).
//!
//! cpal streams are not Send on Windows, so a dedicated thread owns them and
//! is told to stop through a channel. The audio callbacks never lock, allocate
//! or log. Control values travel through atomics.
//!
//! Known limits of this slice (tracked in build-log.md):
//! - input is resampled to the output rate with linear interpolation, and the
//!   ratio is nudged (max 0.5%) from the ring fill level to absorb clock drift
//! - f32 sample format only

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, SampleRate, StreamConfig};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;

use crate::dsp::{db_to_lin, drift_ratio, frame_to_stereo, stereo_to_frame, Resampler, Smoother};

#[derive(Clone)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
}


pub struct DeviceList {
    pub inputs: Vec<DeviceInfo>,
    pub outputs: Vec<DeviceInfo>,
}

/// Values shared between the UI thread and the audio callbacks.
struct Shared {
    gain_db: AtomicU32, // f32 bits
    mute: AtomicBool,
    peak: AtomicU32, // f32 bits, peak since last read
    in_rate: AtomicU32,
    out_rate: AtomicU32,
    error: Mutex<Option<String>>,
}

impl Shared {
    fn new() -> Self {
        Self {
            in_rate: AtomicU32::new(0),
            out_rate: AtomicU32::new(0),
            gain_db: AtomicU32::new(0f32.to_bits()),
            mute: AtomicBool::new(false),
            peak: AtomicU32::new(0f32.to_bits()),
            error: Mutex::new(None),
        }
    }
}

struct Running {
    stop: Sender<()>,
    join: JoinHandle<()>,
}

pub struct Engine {
    shared: Arc<Shared>,
    running: Mutex<Option<Running>>,
}

impl Engine {
    pub fn new() -> Self {
        Self { shared: Arc::new(Shared::new()), running: Mutex::new(None) }
    }

    pub fn list_devices() -> Result<DeviceList, String> {
        let host = cpal::default_host();
        let names = |devs: Result<Vec<Device>, String>| -> Vec<DeviceInfo> {
            devs.unwrap_or_default()
                .iter()
                .filter_map(|d| d.name().ok())
                .map(|n| DeviceInfo { id: n.clone(), name: n })
                .collect()
        };
        let inputs = names(host.input_devices().map(|i| i.collect()).map_err(|e| e.to_string()));
        let outputs = names(host.output_devices().map(|i| i.collect()).map_err(|e| e.to_string()));
        Ok(DeviceList { inputs, outputs })
    }

    pub fn start(&self, input_id: String, output_id: String) -> Result<(), String> {
        self.stop();
        *self.shared.error.lock().unwrap() = None;
        self.shared.peak.store(0f32.to_bits(), Ordering::Relaxed);

        let shared = Arc::clone(&self.shared);
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();

        let join = thread::spawn(move || match build_streams(&input_id, &output_id, shared) {
            Ok((input, output)) => {
                let _ = ready_tx.send(Ok(()));
                let _ = stop_rx.recv(); // wait for stop (or sender dropped)
                drop(input);
                drop(output);
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e));
            }
        });

        match ready_rx.recv() {
            Ok(Ok(())) => {
                *self.running.lock().unwrap() = Some(Running { stop: stop_tx, join });
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = join.join();
                Err(e)
            }
            Err(_) => Err("audio thread ended unexpectedly".into()),
        }
    }

    pub fn stop(&self) {
        if let Some(r) = self.running.lock().unwrap().take() {
            let _ = r.stop.send(());
            let _ = r.join.join();
        }
        self.shared.in_rate.store(0, Ordering::Relaxed);
        self.shared.out_rate.store(0, Ordering::Relaxed);
    }

    pub fn set_gain_db(&self, db: f32) {
        self.shared.gain_db.store(db.to_bits(), Ordering::Relaxed);
    }

    pub fn set_mute(&self, mute: bool) {
        self.shared.mute.store(mute, Ordering::Relaxed);
    }

    /// (input Hz, output Hz) of the running streams, or None when stopped.
    pub fn rates(&self) -> Option<(u32, u32)> {
        let (i, o) = (self.shared.in_rate.load(Ordering::Relaxed), self.shared.out_rate.load(Ordering::Relaxed));
        if i == 0 || o == 0 { None } else { Some((i, o)) }
    }

    /// Peak since the last call. An Err means a stream failed (e.g. device unplugged).
    pub fn read_peak(&self) -> Result<f32, String> {
        if let Some(e) = self.shared.error.lock().unwrap().clone() {
            return Err(e);
        }
        Ok(f32::from_bits(self.shared.peak.swap(0f32.to_bits(), Ordering::Relaxed)))
    }
}

fn find_device(devices: impl Iterator<Item = Device>, name: &str) -> Option<Device> {
    devices.into_iter().find(|d| d.name().map(|n| n == name).unwrap_or(false))
}

/// Pick a config for `device` at `rate`, f32 only.
fn config_at_rate(device: &Device, rate: u32, input: bool) -> Result<StreamConfig, String> {
    let ranges: Vec<_> = if input {
        device.supported_input_configs().map_err(|e| e.to_string())?.collect()
    } else {
        device.supported_output_configs().map_err(|e| e.to_string())?.collect()
    };
    ranges
        .into_iter()
        .filter(|r| r.sample_format() == SampleFormat::F32)
        .filter(|r| r.min_sample_rate().0 <= rate && rate <= r.max_sample_rate().0)
        .map(|r| r.with_sample_rate(SampleRate(rate)).config())
        .next()
        .ok_or_else(|| format!("This device cannot run at {} Hz in f32 format.", rate))
}

fn build_streams(
    input_id: &str,
    output_id: &str,
    shared: Arc<Shared>,
) -> Result<(cpal::Stream, cpal::Stream), String> {
    let host = cpal::default_host();
    let in_dev = find_device(host.input_devices().map_err(|e| e.to_string())?, input_id)
        .ok_or_else(|| format!("Input device \"{}\" was not found.", input_id))?;
    let out_dev = find_device(host.output_devices().map_err(|e| e.to_string())?, output_id)
        .ok_or_else(|| format!("Output device \"{}\" was not found.", output_id))?;

    // The output's default rate is the master clock (like A1 in the original).
    // The input runs at its own default rate and is resampled to the master.
    let out_rate = out_dev.default_output_config().map_err(|e| e.to_string())?.sample_rate().0;
    let in_rate = in_dev.default_input_config().map_err(|e| e.to_string())?.sample_rate().0;
    let out_cfg = config_at_rate(&out_dev, out_rate, false)?;
    let in_cfg = config_at_rate(&in_dev, in_rate, true)?;
    shared.in_rate.store(in_rate, Ordering::Relaxed);
    shared.out_rate.store(out_rate, Ordering::Relaxed);

    let in_ch = in_cfg.channels as usize;
    let out_ch = out_cfg.channels as usize;

    // Ring carries interleaved stereo frames at the INPUT rate.
    // 250 ms of room, ~30 ms target fill.
    let capacity = (in_rate as usize / 4) * 2;
    let target_frames = (in_rate / 33) as f64;
    let prefill = target_frames as usize * 2;
    let base_ratio = in_rate as f64 / out_rate as f64;
    let (mut prod, mut cons) = HeapRb::<f32>::new(capacity).split();

    let in_shared = Arc::clone(&shared);
    let mut smoother = Smoother::new(db_to_lin(f32::from_bits(shared.gain_db.load(Ordering::Relaxed))), 0.01);
    let input_err = Arc::clone(&shared);
    let input = in_dev
        .build_input_stream(
            &in_cfg,
            move |data: &[f32], _| {
                let db = f32::from_bits(in_shared.gain_db.load(Ordering::Relaxed));
                let target = if in_shared.mute.load(Ordering::Relaxed) { 0.0 } else { db_to_lin(db) };
                let mut peak = 0f32;
                for frame in data.chunks(in_ch) {
                    let g = smoother.next(target);
                    let (l, r) = frame_to_stereo(frame);
                    let (l, r) = (l * g, r * g);
                    peak = peak.max(l.abs()).max(r.abs());
                    prod.push_slice(&[l, r]); // drops on overflow, never blocks
                }
                let cur = f32::from_bits(in_shared.peak.load(Ordering::Relaxed));
                if peak > cur {
                    in_shared.peak.store(peak.to_bits(), Ordering::Relaxed);
                }
            },
            move |e| {
                *input_err.error.lock().unwrap() = Some(format!("Input stopped: {}", e));
            },
            None,
        )
        .map_err(|e| e.to_string())?;

    let output_err = Arc::clone(&shared);
    let mut primed = false;
    let mut resampler = Resampler::new();
    let mut fill_avg = target_frames;
    let output = out_dev
        .build_output_stream(
            &out_cfg,
            move |data: &mut [f32], _| {
                let fill = (cons.occupied_len() / 2) as f64;
                if !primed && cons.occupied_len() >= prefill {
                    primed = true;
                    fill_avg = fill;
                }
                // Smooth the fill level so the ratio does not jitter per callback.
                fill_avg += (fill - fill_avg) * 0.05;
                let ratio = drift_ratio(base_ratio, fill_avg, target_frames);
                let mut source = || {
                    let mut pair = [0f32; 2];
                    if cons.pop_slice(&mut pair) == 2 {
                        Some((pair[0], pair[1]))
                    } else {
                        None
                    }
                };
                for frame in data.chunks_mut(out_ch) {
                    let mut pair = (0.0, 0.0);
                    if primed {
                        match resampler.next_frame(ratio, &mut source) {
                            Some(p) => pair = p,
                            None => primed = false, // underrun: rebuffer
                        }
                    }
                    stereo_to_frame(pair.0, pair.1, frame);
                }
            },
            move |e| {
                *output_err.error.lock().unwrap() = Some(format!("Output stopped: {}", e));
            },
            None,
        )
        .map_err(|e| e.to_string())?;

    input.play().map_err(|e| e.to_string())?;
    output.play().map_err(|e| e.to_string())?;
    Ok((input, output))
}
