//! The main window. Talks to the engine only through `Engine`'s public methods.

use std::time::Duration;

use eframe::egui::{self, Align, Layout, RichText, Sense, Stroke, StrokeKind, Vec2};

use crate::dsp::{GAIN_MAX_DB, GAIN_MIN_DB};
use crate::engine::{DeviceInfo, DeviceList, Engine};
use crate::meter::{db_to_fill, decay, peak_to_db, FLOOR_DB};
use crate::theme;

const HW_STRIPS: usize = 5;
const VIRTUAL_STRIPS: usize = 3;

pub struct App {
    engine: Engine,
    devices: DeviceList,
    input: Option<String>,
    output: Option<String>,
    gain_db: f32,
    mute: bool,
    running: bool,
    error: Option<String>,
    meter_db: f32,
    clipped: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let (devices, error) = match Engine::list_devices() {
            Ok(d) => (d, None),
            Err(e) => (DeviceList { inputs: vec![], outputs: vec![] }, Some(e)),
        };
        Self {
            engine: Engine::new(),
            devices,
            input: None,
            output: None,
            gain_db: 0.0,
            mute: false,
            running: false,
            error,
            meter_db: FLOOR_DB,
            clipped: false,
        }
    }

    /// Start or stop the audio path to match the current device choices.
    fn sync_audio(&mut self) {
        match (&self.input, &self.output) {
            (Some(i), Some(o)) => match self.engine.start(i.clone(), o.clone()) {
                Ok(()) => {
                    self.engine.set_gain_db(self.gain_db);
                    self.engine.set_mute(self.mute);
                    self.running = true;
                    self.error = None;
                }
                Err(e) => {
                    self.running = false;
                    self.error = Some(e);
                }
            },
            _ => {
                self.engine.stop();
                self.running = false;
            }
        }
    }

    fn poll_meter(&mut self) {
        if !self.running {
            self.meter_db = FLOOR_DB;
            return;
        }
        match self.engine.read_peak() {
            Ok(peak) => {
                if peak >= 1.0 {
                    self.clipped = true;
                }
                self.meter_db = decay(self.meter_db, peak_to_db(peak), 3.0);
            }
            Err(e) => {
                // A stream failed, for example the device was unplugged.
                self.error = Some(e);
                self.running = false;
            }
        }
    }
}

fn device_combo(ui: &mut egui::Ui, id: &str, label: &str, devices: &[DeviceInfo], sel: &mut Option<String>) -> bool {
    let before = sel.clone();
    let shown = sel.clone().unwrap_or_else(|| "Choose a device".to_string());
    egui::ComboBox::from_id_salt(id)
        .width(theme::STRIP_WIDTH - 16.0)
        .selected_text(RichText::new(shown).size(11.0))
        .show_ui(ui, |ui| {
            for d in devices {
                ui.selectable_value(sel, Some(d.id.clone()), &d.name);
            }
        })
        .response
        .on_hover_text(label);
    *sel != before
}

fn draw_meter(ui: &mut egui::Ui, db: f32) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(theme::METER_WIDTH, theme::FADER_HEIGHT), Sense::hover());
    // Screen readers get the value through the readout label, not this bar.
    let _ = resp;
    let p = ui.painter();
    p.rect_filled(rect, 2.0, theme::BG);
    p.rect_stroke(rect, 2.0, Stroke::new(1.0, theme::BORDER), StrokeKind::Inside);
    let h = rect.height() * db_to_fill(db);
    let fill = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - h), rect.max);
    p.rect_filled(fill, 2.0, theme::meter_colour(db));
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_meter();
        // Keep the meter moving at ~30 Hz while audio runs.
        if self.running {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }

        egui::Panel::top("header").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("PatchLine");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let text = match (self.running, self.engine.rates()) {
                        (true, Some((i, o))) if i != o => {
                            format!("Audio running: input {} Hz resampled to {} Hz", i, o)
                        }
                        (true, Some((_, o))) => format!("Audio running at {} Hz", o),
                        (true, None) => "Audio running".to_string(),
                        _ => "Pick an input and an output to start".to_string(),
                    };
                    ui.label(RichText::new(text).color(theme::TEXT_MUTED));
                });
            });
        });

        if let Some(err) = self.error.clone() {
            egui::Panel::top("error").show(ui, |ui| {
                ui.colored_label(theme::DANGER, err);
            });
        }

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let mut changed = false;
                    for i in 0..HW_STRIPS {
                        let live = i == 0;
                        egui::Frame::group(ui.style()).fill(theme::SURFACE).show(ui, |ui| {
                            ui.set_width(theme::STRIP_WIDTH);
                            ui.vertical(|ui| {
                                ui.label(format!("Input {}", i + 1));
                                if live {
                                    let inputs = self.devices.inputs.clone();
                                    changed |= device_combo(ui, "in0", "Input device", &inputs, &mut self.input);
                                } else {
                                    ui.add_enabled(false, egui::Button::new(RichText::new("Not in this slice").size(11.0)));
                                }
                                ui.add_enabled_ui(live, |ui| {
                                    ui.horizontal(|ui| {
                                        let mut g = if live { self.gain_db } else { 0.0 };
                                        let r = ui.add(
                                            egui::Slider::new(&mut g, GAIN_MIN_DB..=GAIN_MAX_DB)
                                                .vertical()
                                                .step_by(0.5)
                                                .show_value(false),
                                        );
                                        if live {
                                            if r.double_clicked() {
                                                g = 0.0;
                                            }
                                            if (g - self.gain_db).abs() > f32::EPSILON {
                                                self.gain_db = g;
                                                self.engine.set_gain_db(g);
                                            }
                                        }
                                        draw_meter(ui, if live { self.meter_db } else { FLOOR_DB });
                                    });
                                    ui.label(
                                        RichText::new(format!("{:.1} dB", if live { self.gain_db } else { 0.0 }))
                                            .monospace()
                                            .color(theme::TEXT_MUTED),
                                    );
                                    let mute_text = if live && self.mute { "Muted" } else { "Mute" };
                                    let mut btn = egui::Button::new(mute_text);
                                    if live && self.mute {
                                        btn = btn.fill(theme::DANGER);
                                    }
                                    if ui.add(btn).clicked() && live {
                                        self.mute = !self.mute;
                                        self.engine.set_mute(self.mute);
                                    }
                                    if live && self.clipped {
                                        if ui.small_button(RichText::new("CLIP - clear").color(theme::DANGER)).clicked() {
                                            self.clipped = false;
                                        }
                                    }
                                });
                            });
                        });
                    }
                    for i in 0..VIRTUAL_STRIPS {
                        egui::Frame::group(ui.style()).fill(theme::SURFACE).show(ui, |ui| {
                            ui.set_width(theme::STRIP_WIDTH);
                            ui.label(RichText::new(format!("Virtual {}", i + 1)).color(theme::TEXT_MUTED));
                            ui.label(RichText::new("Needs a virtual cable. Coming later.").size(11.0).color(theme::TEXT_MUTED));
                        });
                    }
                    ui.add_space(16.0);
                    egui::Frame::group(ui.style()).fill(theme::SURFACE).show(ui, |ui| {
                        ui.set_width(theme::STRIP_WIDTH * 1.4);
                        ui.vertical(|ui| {
                            ui.label("Output A1");
                            let outputs = self.devices.outputs.clone();
                            changed |= device_combo(ui, "outA1", "Output A1 device", &outputs, &mut self.output);
                            ui.label(
                                RichText::new("Input and output must share a sample rate in this slice.")
                                    .size(11.0)
                                    .color(theme::TEXT_MUTED),
                            );
                        });
                    });
                    if changed {
                        self.sync_audio();
                    }
                });
            });
        });
    }
}
