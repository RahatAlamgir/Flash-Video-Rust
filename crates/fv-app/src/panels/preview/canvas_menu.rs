//! The Canvas size menu (opened from the top bar or by clicking the size label under the canvas):
//! presets, an exact width and height, and "follow the first video".

use crate::state::AppState;
use crate::theme::colors::*;
use eframe::egui::{DragValue, RichText, Ui};
use fv_core::edit::tracks_canvas::{set_canvas_size, use_automatic_canvas};
use fv_core::model::canvas::{CANVAS_PRESETS, MAX_CANVAS, MIN_CANVAS, describe_aspect};

/// "1920 x 1080 | 16:9" and whether it follows the first video.
pub fn label(state: &AppState) -> String {
    let c = state.editor.project.canvas_size();
    let auto = if state.editor.project.canvas.is_none() { " | auto" } else { "" };
    format!("{} x {} | {}{auto}", c.width, c.height, describe_aspect(c.width, c.height))
}

pub fn content(ui: &mut Ui, state: &mut AppState, now: f64) {
    ui.set_min_width(260.0);
    ui.label(RichText::new("Canvas size").strong());
    ui.add_space(4.0);
    let current = state.editor.project.canvas_size();
    for (name, w, h) in CANVAS_PRESETS {
        let active = current.width == w && current.height == h;
        let text = format!("{name}    {w} x {h}  |  {}", describe_aspect(w, h));
        if ui.selectable_label(active, text).clicked() {
            state.editor.edit(now, |p, _| set_canvas_size(p, w, h));
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        let (mut w, mut h) = (current.width, current.height);
        ui.label("Width");
        let cw = ui.add(DragValue::new(&mut w).range(MIN_CANVAS..=MAX_CANVAS).speed(2.0)).changed();
        ui.label("x Height");
        let ch = ui.add(DragValue::new(&mut h).range(MIN_CANVAS..=MAX_CANVAS).speed(2.0)).changed();
        if cw || ch {
            state.editor.edit_typing(now, |p, _| set_canvas_size(p, w, h));
        }
    });
    let auto = state.editor.project.canvas.is_none();
    if ui.selectable_label(auto, "Follow the first video").clicked() {
        state.editor.edit(now, |p, _| use_automatic_canvas(p));
    }
    ui.add_space(4.0);
    ui.label(RichText::new("You can also drag the handles on the edge of the preview. Hold Shift to keep the shape.").color(TEXT_DIM).size(11.0));
}
