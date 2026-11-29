//! Top bar (empty for now: Canvas, Text, Picture, Shape and Export come later).

use crate::state::AppState;
use eframe::egui::Ui;

pub fn show(ui: &mut Ui, _state: &mut AppState) {
    ui.horizontal_centered(|ui| {
        ui.label("Toolbar");
    });
}

