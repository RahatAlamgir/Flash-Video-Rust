//! Right-click menus: on a clip, and on empty space in the tracks.

use super::geometry::Geometry;
use super::interact::{Hit, hit_test};
use super::view::MenuTarget;
use crate::actions;
use crate::panels::properties::blocks::{self, BlockChoice};
use crate::state::AppState;
use eframe::egui::{Response, RichText, Ui};
use fv_core::ids::ClipId;
use fv_core::model::clip::ClipKind;
use fv_core::timeline::math::MAX_TRACKS;

enum Choice {
    Split,
    SplitAudio(ClipId),
    OwnSoundAgain(ClipId),
    Duplicate(ClipId),
    Delete(ClipId),
    AddTrack,
    RemoveTopTrack,
    Block(BlockChoice),
}

pub fn show(response: &Response, state: &mut AppState, g: &Geometry, now: f64) {
    if response.secondary_clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        state.timeline.menu = match hit_test(g, &state.editor.project, pos) {
            Hit::Clip(id, _) => {
                state.editor.select_clip(Some(id));
                MenuTarget::Clip(id)
            }
            Hit::Empty if g.tracks.contains(pos) => MenuTarget::Empty,
            _ => MenuTarget::None,
        };
    }

    let mut choice = None;
    let target = state.timeline.menu;
    response.context_menu(|ui| match target {
        MenuTarget::None => ui.close(),
        MenuTarget::Clip(id) => clip_menu(ui, state, id, &mut choice),
        MenuTarget::Empty => empty_menu(ui, state, &mut choice),
    });

    match choice {
        Some(Choice::Split) => actions::split(state, now),
        Some(Choice::SplitAudio(id)) => actions::split_audio(state, now, id),
        Some(Choice::OwnSoundAgain(id)) => actions::use_own_sound_again(state, now, id),
        Some(Choice::Duplicate(id)) => actions::duplicate(state, now, id),
        Some(Choice::Delete(id)) => actions::delete(state, now, id),
        Some(Choice::AddTrack) => actions::add_track_on_top(state, now),
        Some(Choice::RemoveTopTrack) => actions::remove_top_track_if_empty(state, now),
        Some(Choice::Block(c)) => blocks::apply(state, now, c),
        None => {}
    }
}

fn clip_menu(ui: &mut Ui, state: &AppState, id: ClipId, choice: &mut Option<Choice>) {
    let project = &state.editor.project;
    let Some(clip) = project.clip(id) else {
        ui.close();
        return;
    };
    let playhead = state.editor.playhead;
    let can_split = playhead > clip.start && playhead < clip.end();
    if ui.add_enabled(can_split, egui_button("Split", "S")).clicked() {
        *choice = Some(Choice::Split);
        ui.close();
    }
    if clip.kind == ClipKind::Video {
        let has_sound = clip.asset_id.and_then(|a| project.asset(a)).is_some_and(|a| a.has_audio);
        if clip.audio_detached {
            if ui.button("Use the video's own sound again").clicked() {
                *choice = Some(Choice::OwnSoundAgain(id));
                ui.close();
            }
        } else if has_sound && ui.button("Split audio").clicked() {
            *choice = Some(Choice::SplitAudio(id));
            ui.close();
        }
    }
    if let Some(c) = blocks::menu_entries(ui, state, id) {
        *choice = Some(Choice::Block(c));
    }
    ui.separator();
    if ui.button("Duplicate").clicked() {
        *choice = Some(Choice::Duplicate(id));
        ui.close();
    }
    ui.separator();
    if ui.button(RichText::new("Delete").color(crate::theme::colors::DANGER)).clicked() {
        *choice = Some(Choice::Delete(id));
        ui.close();
    }
}

fn empty_menu(ui: &mut Ui, state: &AppState, choice: &mut Option<Choice>) {
    let full = state.editor.project.track_count >= MAX_TRACKS;
    if ui.add_enabled(!full, eframe::egui::Button::new("Add track")).clicked() {
        *choice = Some(Choice::AddTrack);
        ui.close();
    }
    if ui.add_enabled(actions::can_remove_top_track(state), eframe::egui::Button::new("Remove top track")).clicked() {
        *choice = Some(Choice::RemoveTopTrack);
        ui.close();
    }
}

/// A menu entry with its shortcut on the right.
fn egui_button<'a>(label: &'a str, shortcut: &'a str) -> eframe::egui::Button<'a> {
    eframe::egui::Button::new(label).shortcut_text(shortcut)
}
