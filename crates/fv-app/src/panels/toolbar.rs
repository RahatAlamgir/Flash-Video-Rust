//! Top bar: the Canvas size button (opens a window you can move) and the buttons that add text and shapes, and Export.
//! Pictures are added by importing them in the media panel.

use super::preview::canvas_menu;
use crate::state::AppState;
use eframe::egui::{Align, Button, Layout, Ui};
use fv_core::edit::add::{add_shape_clip, add_text_clip};
use fv_core::model::canvas::describe_aspect;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let now = AppState::now(ui.ctx());
    ui.horizontal_centered(|ui| {
        let size = state.editor.project.canvas_size();
        let text = format!("Canvas  {} × {}", size.width, size.height);
        let button = ui.add(Button::new(text).selected(state.preview.canvas_menu_open)).on_hover_text(format!("Canvas size | {}", describe_aspect(size.width, size.height)));
        if button.clicked() {
            state.preview.canvas_menu_open = !state.preview.canvas_menu_open;
            if state.preview.canvas_menu_open {
                crate::widgets::exclusive::claim(ui.ctx(), crate::widgets::exclusive::CANVAS);
            }
        }
        canvas_menu::window(ui.ctx(), state, now);

        ui.separator();
        if ui.button("Text").on_hover_text("Add a piece of text at the playhead").clicked() {
            let id = state.editor.edit(now, add_text_clip);
            state.editor.select_clip(Some(id));
        }
        if ui.button("Shape").on_hover_text("Add a shape at the playhead").clicked() {
            let id = state.editor.edit(now, add_shape_clip);
            state.editor.select_clip(Some(id));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if crate::widgets::buttons::primary(ui, "Export").on_hover_text("Save the video as a file").clicked() {
                state.export_dialog.open(ui.ctx());
            }
        });
    });
}
