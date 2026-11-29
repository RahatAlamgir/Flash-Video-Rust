//! The play controls under the canvas.

use crate::format::format_time;
use crate::state::AppState;
use eframe::egui::{self, RichText, Slider, Ui};

pub const HEIGHT: f32 = 44.0;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let total = state.editor.project.total_duration();
    ui.horizontal_centered(|ui| {
        if ui.button("|<").on_hover_text("Go to the start (Home)").clicked() {
            state.playback.seek(&mut state.editor, 0.0);
        }
        let label = if state.playback.playing { "Pause" } else { "Play" };
        if ui.add_sized([64.0, 24.0], egui::Button::new(RichText::new(label).strong())).on_hover_text("Play / pause (Space)").clicked() {
            state.playback.toggle(&mut state.editor);
        }
        if ui.button(">|").on_hover_text("Go to the end (End)").clicked() {
            state.playback.seek(&mut state.editor, total);
        }
        ui.label(RichText::new(format!("{} / {}", format_time(state.editor.playhead), format_time(total))).monospace());

        ui.spacing_mut().slider_width = (ui.available_width() - 12.0).max(60.0);
        let mut t = state.editor.playhead;
        let response = ui.add_enabled(total > 0.0, Slider::new(&mut t, 0.0..=total.max(0.01)).show_value(false));
        if response.changed() {
            state.playback.seek(&mut state.editor, t);
        }
    });
}
