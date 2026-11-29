//! Right-click on an object in the preview: line it up, fit or fill the canvas, reset, duplicate, delete.

use super::interact::object_at;
use fv_render::RenderMetrics;
use super::view::Menu;
use crate::actions;
use crate::panels::properties::blocks::{self, BlockChoice};
use crate::state::AppState;
use crate::theme::colors::DANGER;
use eframe::egui::{Rect, Response, RichText, Ui};
use fv_core::edit::arrange::{AlignTo, align_clip, fill_canvas, fit_to_canvas, reset_placement};
use fv_core::ids::ClipId;

#[derive(Clone, Copy)]
enum Choice {
    Align(AlignTo),
    Fit,
    Fill,
    Reset,
    Duplicate,
    Delete,
    Block(BlockChoice),
}

pub fn show(response: &Response, state: &mut AppState, frame: Rect, now: f64) {
    if response.secondary_clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        state.preview.menu = match object_at(&state.editor.project, state.editor.playhead, frame, pos) {
            Some(id) => {
                state.editor.select_clip(Some(id));
                Menu::Object(id)
            }
            None => Menu::None,
        };
    }

    let target = state.preview.menu;
    let mut choice = None;
    response.context_menu(|ui| match target {
        Menu::None => ui.close(),
        Menu::Object(id) => entries(ui, state, id, &mut choice),
    });
    let (Some(choice), Menu::Object(id)) = (choice, target) else { return };
    apply(state, id, choice, now);
}

fn entries(ui: &mut Ui, state: &AppState, id: ClipId, choice: &mut Option<Choice>) {
    pick(ui, choice, "Align left", Choice::Align(AlignTo::Left));
    pick(ui, choice, "Align centre", Choice::Align(AlignTo::Center));
    pick(ui, choice, "Align right", Choice::Align(AlignTo::Right));
    pick(ui, choice, "Align top", Choice::Align(AlignTo::Top));
    pick(ui, choice, "Align middle", Choice::Align(AlignTo::Middle));
    pick(ui, choice, "Align bottom", Choice::Align(AlignTo::Bottom));
    ui.separator();
    let keyed = state.editor.project.clip(id).is_some_and(|c| !c.keyframes.is_empty());
    ui.add_enabled_ui(!keyed, |ui| pick(ui, choice, "Fit to canvas", Choice::Fit));
    ui.add_enabled_ui(!keyed, |ui| pick(ui, choice, "Fill canvas", Choice::Fill));
    pick(ui, choice, "Reset position", Choice::Reset);
    if let Some(c) = blocks::menu_entries(ui, state, id) {
        *choice = Some(Choice::Block(c));
    }
    ui.separator();
    pick(ui, choice, "Duplicate", Choice::Duplicate);
    if ui.button(RichText::new("Delete").color(DANGER)).clicked() {
        *choice = Some(Choice::Delete);
        ui.close();
    }
}

fn pick(ui: &mut Ui, choice: &mut Option<Choice>, label: &str, value: Choice) {
    if ui.button(label).clicked() {
        *choice = Some(value);
        ui.close();
    }
}

fn apply(state: &mut AppState, id: ClipId, choice: Choice, now: f64) {
    match choice {
        Choice::Align(to) => state.editor.edit(now, |p, ph| align_clip(p, id, to, &RenderMetrics, ph)),
        Choice::Fit => state.editor.edit(now, |p, _| fit_to_canvas(p, id, &RenderMetrics)),
        Choice::Fill => state.editor.edit(now, |p, _| fill_canvas(p, id)),
        Choice::Reset => state.editor.edit(now, |p, ph| reset_placement(p, id, ph)),
        Choice::Duplicate => actions::duplicate(state, now, id),
        Choice::Delete => actions::delete(state, now, id),
        Choice::Block(c) => blocks::apply(state, now, c),
    }
}
