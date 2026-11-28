//! Top bar (empty for now: Canvas, Text, Picture, Shape and Export come later).

use eframe::egui::Ui;

pub fn show(ui: &mut Ui) {
    ui.horizontal_centered(|ui| {
        ui.label("Toolbar");
    });
}

