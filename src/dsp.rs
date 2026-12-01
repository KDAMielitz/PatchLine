//! Pure DSP helpers. No I/O, no allocation, safe to call on the audio thread.

pub const GAIN_MIN_DB: f32 = -60.0;
pub const GAIN_MAX_DB: f32 = 12.0;

/// dB to linear gain. At or below the floor is treated as silence.
pub fn db_to_lin(db: f32) -> f32 {
    if db <= GAIN_MIN_DB {
        0.0
    } else {
        10f32.powf(db.min(GAIN_MAX_DB) / 20.0)
    }
}

/// Convert one interleaved input frame to a stereo pair.
/// Mono is duplicated, stereo passes through, wider layouts use channels 0 and 1.
pub fn frame_to_stereo(frame: &[f32]) -> (f32, f32) {
    match frame.len() {
        0 => (0.0, 0.0),
        1 => (frame[0], frame[0]),
        _ => (frame[0], frame[1]),
    }
}

/// Write a stereo pair into one interleaved output frame.
/// Mono outputs get the average. Extra channels are silent.
pub fn stereo_to_frame(l: f32, r: f32, out: &mut [f32]) {
    match out.len() {
        0 => {}
        1 => out[0] = 0.5 * (l + r),
        _ => {
            out[0] = l;
            out[1] = r;
            for s in &mut out[2..] {
                *s = 0.0;
            }
        }
    }
}

/// Smoothed gain, one-pole, so fader moves do not click.
pub struct Smoother {
    current: f32,
    coeff: f32,
}

impl Smoother {
    pub fn new(initial: f32, coeff: f32) -> Self {
        Self { current: initial, coeff }
    }
    #[inline]
    pub fn next(&mut self, target: f32) -> f32 {
        self.current += (target - self.current) * self.coeff;
        self.current
    }
}

/// Largest speed-up or slow-down the drift controller may apply (0.5%).
pub const MAX_DRIFT: f64 = 0.005;

/// Resampling ratio (input frames consumed per output frame).
/// `base` is in_rate / out_rate. `fill` and `target` are ring fill levels in
/// frames. A ring fuller than target means the input is running ahead, so the
/// output reads slightly faster, and the other way round.
pub fn drift_ratio(base: f64, fill: f64, target: f64) -> f64 {
    if target <= 0.0 {
        return base;
    }
    let err = (fill - target) / target;
    base * (1.0 + (err * 0.01).clamp(-MAX_DRIFT, MAX_DRIFT))
}

/// Linear-interpolating stereo resampler with a variable ratio.
/// Allocation-free. Linear interpolation is cheap but not high fidelity
/// (some aliasing on large rate gaps); fine for voice, upgradeable later.
pub struct Resampler {
    pos: f64,
    prev: (f32, f32),
    next: (f32, f32),
}

impl Resampler {
    pub fn new() -> Self {
        // pos starts at 1 so the first output pulls two source frames.
        Self { pos: 1.0, prev: (0.0, 0.0), next: (0.0, 0.0) }
    }

    /// Produce one output frame. `source` yields the next input frame, or None
    /// when the input has run dry (state is left intact so the caller can retry).
    #[inline]
    pub fn next_frame(
        &mut self,
        ratio: f64,
        source: &mut impl FnMut() -> Option<(f32, f32)>,
    ) -> Option<(f32, f32)> {
        while self.pos >= 1.0 {
            let f = source()?;
            self.prev = self.next;
            self.next = f;
            self.pos -= 1.0;
        }
        let t = self.pos as f32;
        let out = (
            self.prev.0 + (self.next.0 - self.prev.0) * t,
            self.prev.1 + (self.next.1 - self.prev.1) * t,
        );
        self.pos += ratio;
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ratio: f64, input: &[f32]) -> Vec<f32> {
        let mut r = Resampler::new();
        let mut i = 0;
        let mut src = || {
            let v = input.get(i).copied();
            i += 1;
            v.map(|s| (s, s))
        };
        let mut out = vec![];
        while let Some((l, _)) = r.next_frame(ratio, &mut src) {
            out.push(l);
        }
        out
    }

    #[test]
    fn unity_ratio_is_a_one_frame_delay() {
        let input: Vec<f32> = (0..50).map(|n| n as f32).collect();
        let out = run(1.0, &input);
        assert!(out.len() >= 48);
        for (k, v) in out.iter().enumerate().skip(2) {
            assert!((v - (k as f32 - 1.0)).abs() < 1e-4, "k={} v={}", k, v);
        }
    }

    #[test]
    fn output_length_follows_ratio() {
        let input = vec![0.0f32; 48000];
        // 48k in -> 44.1k out: ratio = 48000/44100
        let n = run(48000.0 / 44100.0, &input).len() as f64;
        assert!((n - 44100.0).abs() < 5.0, "got {}", n);
        // 44.1k in -> 48k out
        let input = vec![0.0f32; 44100];
        let n = run(44100.0 / 48000.0, &input).len() as f64;
        assert!((n - 48000.0).abs() < 5.0, "got {}", n);
    }

    #[test]
    fn resampled_ramp_stays_a_ramp() {
        // A linear ramp must stay linear after interpolation.
        let input: Vec<f32> = (0..200).map(|n| n as f32).collect();
        let out = run(1.5, &input);
        for w in out.windows(2).skip(2) {
            assert!(((w[1] - w[0]) - 1.5).abs() < 1e-3);
        }
    }

    #[test]
    fn dry_source_keeps_state() {
        let mut r = Resampler::new();
        assert!(r.next_frame(1.0, &mut || None).is_none());
        let mut n = 0;
        let mut src = || {
            n += 1;
            Some((n as f32, n as f32))
        };
        assert!(r.next_frame(1.0, &mut src).is_some());
    }

    #[test]
    fn drift_controller_direction_and_limit() {
        let base = 1.0;
        assert!(drift_ratio(base, 2000.0, 1000.0) > base); // too full: read faster
        assert!(drift_ratio(base, 200.0, 1000.0) < base); // too empty: read slower
        assert_eq!(drift_ratio(base, 1000.0, 1000.0), base);
        // never beyond the limit, even when wildly off
        assert!(drift_ratio(base, 1e9, 1000.0) <= base * (1.0 + MAX_DRIFT) + 1e-12);
        assert!(drift_ratio(base, 0.0, 1000.0) >= base * (1.0 - MAX_DRIFT) - 1e-12);
        assert_eq!(drift_ratio(base, 5.0, 0.0), base);
    }

    #[test]
    fn db_conversion() {
        assert!((db_to_lin(0.0) - 1.0).abs() < 1e-6);
        assert!((db_to_lin(-6.0) - 0.501_187).abs() < 1e-4);
        assert!((db_to_lin(6.0) - 1.995_262).abs() < 1e-4);
        assert_eq!(db_to_lin(-60.0), 0.0);
        assert_eq!(db_to_lin(-100.0), 0.0);
        // clamped at the ceiling
        assert!((db_to_lin(40.0) - db_to_lin(GAIN_MAX_DB)).abs() < 1e-6);
    }

    #[test]
    fn mono_is_duplicated_and_stereo_passes() {
        assert_eq!(frame_to_stereo(&[0.5]), (0.5, 0.5));
        assert_eq!(frame_to_stereo(&[0.1, 0.2]), (0.1, 0.2));
        assert_eq!(frame_to_stereo(&[0.1, 0.2, 0.9, 0.9]), (0.1, 0.2));
        assert_eq!(frame_to_stereo(&[]), (0.0, 0.0));
    }

    #[test]
    fn output_mapping() {
        let mut mono = [9.0];
        stereo_to_frame(0.2, 0.4, &mut mono);
        assert!((mono[0] - 0.3).abs() < 1e-6);

        let mut six = [9.0; 6];
        stereo_to_frame(0.2, 0.4, &mut six);
        assert_eq!(six, [0.2, 0.4, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn smoother_converges_without_overshoot() {
        let mut s = Smoother::new(0.0, 0.2);
        let mut last = 0.0;
        for _ in 0..200 {
            let v = s.next(1.0);
            assert!(v >= last && v <= 1.0);
            last = v;
        }
        assert!((last - 1.0).abs() < 1e-3);
    }
}
