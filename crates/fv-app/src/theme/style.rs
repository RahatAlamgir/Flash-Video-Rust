//! Turns the palette into egui's visuals and spacing.

use super::colors::*;
use eframe::egui::{Context, CornerRadius, Stroke, Visuals};

pub fn apply(ctx: &Context) {
    let mut v = Visuals::dark();
    v.panel_fill = BG_1;
    v.window_fill = BG_1;
    v.extreme_bg_color = BG_0;
    v.faint_bg_color = BG_2;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = ACCENT_STRONG;
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.window_stroke = Stroke::new(1.0, BORDER);
    let radius = CornerRadius::same(6);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = BG_1;
    w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
    for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        s.corner_radius = radius;
    }
    w.noninteractive.corner_radius = radius;
    w.inactive.bg_fill = BG_3;
    w.inactive.weak_bg_fill = BG_3;
    w.hovered.bg_fill = Color32Ext::lighten();
    w.hovered.weak_bg_fill = Color32Ext::lighten();
    w.open.weak_bg_fill = BG_1; // the title bar of a pop-up uses this: same colour as the window body
    w.active.bg_fill = ACCENT_STRONG;
    w.active.weak_bg_fill = ACCENT_STRONG;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| s.spacing.interact_size.y = 24.0); // every button, box and drop-down is the same height
}

/// Small helper so the hover colour lives in one place.
struct Color32Ext;
impl Color32Ext {
    fn lighten() -> eframe::egui::Color32 {
        eframe::egui::Color32::from_rgb(0x34, 0x3a, 0x4b)
    }
}
