//! Top bar: the Canvas size menu and the buttons that add text, pictures and shapes (Export comes later).

use super::preview::canvas_menu;
use crate::state::AppState;
use eframe::egui::{Popup, PopupCloseBehavior, Ui};
use fv_core::edit::add::{add_shape_clip, add_text_clip};
use fv_core::model::canvas::describe_aspect;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let now = AppState::now(ui.ctx());
    ui.horizontal_centered(|ui| {
        let size = state.editor.project.canvas_size();
        let button = ui.button(format!("Canvas  {} x {}", size.width, size.height)).on_hover_text(format!("Canvas size | {}", describe_aspect(size.width, size.height)));
        let mut open = state.preview.canvas_menu_open;
        if button.clicked() {
            open = !open;
        }
        Popup::from_response(&button).open_bool(&mut open).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| canvas_menu::content(ui, state, now));
        state.preview.canvas_menu_open = open;

        ui.separator();
        if ui.button("Text").on_hover_text("Add a piece of text at the playhead").clicked() {
            let id = state.editor.edit(now, add_text_clip);
            state.editor.select_clip(Some(id));
        }
        if ui.button("Shape").on_hover_text("Add a shape at the playhead").clicked() {
            let id = state.editor.edit(now, add_shape_clip);
            state.editor.select_clip(Some(id));
        }
        if ui.button("Picture").on_hover_text("Import pictures (then double-click one in the library to put it on the timeline)").clicked() {
            state.jobs.pick_files();
        }
        ui.with_layout(eframe::egui::Layout::right_to_left(eframe::egui::Align::Center), |ui| {
            if ui.button(eframe::egui::RichText::new("Export").strong()).on_hover_text("Save the video as a file").clicked() {
                state.export_dialog.open(ui.ctx());
            }
        });
    });
}
