//! Design tokens from planning/design/tokens.json. Change values there first,
//! then here. No colour literals anywhere else in the UI code.

use eframe::egui::{Color32, CornerRadius, Stroke, Visuals};

pub const BG: Color32 = Color32::from_rgb(0x16, 0x18, 0x1d);
pub const SURFACE: Color32 = Color32::from_rgb(0x20, 0x24, 0x2b);
pub const RAISED: Color32 = Color32::from_rgb(0x2b, 0x30, 0x38);
pub const BORDER: Color32 = Color32::from_rgb(0x3a, 0x40, 0x4a);
pub const BORDER_INPUT: Color32 = Color32::from_rgb(0x7b, 0x84, 0x94);
pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xeb, 0xf0);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0xa3, 0xab, 0xb8);
pub const ACCENT: Color32 = Color32::from_rgb(0x4d, 0xa3, 0xff);
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x08, 0x12, 0x1f);
pub const DANGER: Color32 = Color32::from_rgb(0xff, 0x6b, 0x6b);
pub const SUCCESS: Color32 = Color32::from_rgb(0x5f, 0xd3, 0x8d);
pub const WARNING: Color32 = Color32::from_rgb(0xf2, 0xb8, 0x4b);

pub const STRIP_WIDTH: f32 = 92.0;
pub const FADER_HEIGHT: f32 = 170.0;
pub const METER_WIDTH: f32 = 8.0;
pub const RADIUS_MD: u8 = 6;

pub fn meter_colour(db: f32) -> Color32 {
    if db > -3.0 {
        DANGER
    } else if db > -12.0 {
        WARNING
    } else {
        SUCCESS
    }
}

pub fn apply(ctx: &eframe::egui::Context) {
    let mut v = Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.extreme_bg_color = BG;
    v.widgets.noninteractive.bg_fill = SURFACE;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.bg_fill = RAISED;
    v.widgets.inactive.weak_bg_fill = RAISED;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_INPUT);
    v.widgets.hovered.bg_fill = RAISED;
    v.widgets.active.bg_fill = ACCENT;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, ON_ACCENT);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS_MD);
    v.widgets.inactive.corner_radius = CornerRadius::same(RADIUS_MD);
    ctx.set_visuals(v);
}
