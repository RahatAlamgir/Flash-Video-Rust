//! The media library panel: thumbnails in a grid (default) or a compact list.

mod card;
mod thumb;

use crate::state::AppState;
use crate::theme::colors::*;
use eframe::egui::{self, RichText, ScrollArea, Ui};
use fv_core::edit::add::add_clip_from_asset;
use fv_core::edit::assets::remove_asset;
use fv_core::ids::AssetId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Grid,
    List,
}

/// How the library is shown.
pub struct MediaView {
    pub mode: ViewMode,
    /// Width of a thumbnail in the grid, in pixels.
    pub size: f32,
}

pub const MIN_SIZE: f32 = 64.0;
pub const MAX_SIZE: f32 = 180.0;

impl Default for MediaView {
    fn default() -> Self {
        Self { mode: ViewMode::Grid, size: 96.0 }
    }
}

/// What the user asked for on a card.
pub(crate) enum CardAction {
    Select(AssetId),
    AddToTimeline(AssetId),
    Remove(AssetId),
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
    header(ui, state);
    ui.separator();

    let mut actions = Vec::new();
    if state.editor.project.assets.is_empty() {
        empty_state(ui);
    } else {
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match state.media_view.mode {
            ViewMode::Grid => card::grid(ui, state, &mut actions),
            ViewMode::List => card::list(ui, state, &mut actions),
        });
    }

    let ctx = ui.ctx().clone();
    let now = AppState::now(&ctx);
    for action in actions {
        match action {
            CardAction::Select(id) => state.editor.select_asset(Some(id)),
            CardAction::AddToTimeline(id) => {
                let clip = state.editor.edit(now, |p, playhead| add_clip_from_asset(p, id, None, playhead));
                if clip.is_some() {
                    state.editor.select_clip(clip);
                }
            }
            CardAction::Remove(id) => {
                state.editor.edit(now, |p, _| remove_asset(p, id));
                state.media.remove(id);
                state.playback.forget_asset(id);
            }
        }
    }
}

fn header(ui: &mut Ui, state: &mut AppState) {
    ui.horizontal(|ui| {
        ui.heading("Media");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(RichText::new("+").strong()).on_hover_text("Import videos, sounds and pictures").clicked() {
                state.jobs.pick_files();
            }
            let (label, tip) = match state.media_view.mode {
                ViewMode::Grid => ("List", "Switch to the list view"),
                ViewMode::List => ("Grid", "Switch to the grid view"),
            };
            if ui.button(label).on_hover_text(tip).clicked() {
                state.media_view.mode = if state.media_view.mode == ViewMode::Grid { ViewMode::List } else { ViewMode::Grid };
            }
            if state.media_view.mode == ViewMode::Grid {
                ui.add(egui::Slider::new(&mut state.media_view.size, MIN_SIZE..=MAX_SIZE).show_value(false))
                    .on_hover_text("Thumbnail size");
            }
        });
    });
}

fn empty_state(ui: &mut Ui) {
    ui.add_space(40.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("No media yet").size(16.0));
        ui.add_space(4.0);
        ui.label(RichText::new("Click + or drop videos, sounds and pictures anywhere in the window.").color(TEXT_DIM));
        ui.add_space(8.0);
    });
}
