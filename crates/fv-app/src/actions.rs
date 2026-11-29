//! Edits the user can ask for from more than one place (buttons, menus, shortcuts).
//! Each is one undo step and tells the playback engine that the project changed.

use crate::state::AppState;
use fv_core::edit::delete_duplicate::{delete_clip, duplicate_clip};
use fv_core::edit::detach_audio::{detach_audio, restore_audio};
use fv_core::edit::split::split_at_playhead;
use fv_core::edit::tracks_canvas::{add_track, remove_top_track};
use fv_core::ids::ClipId;

pub fn split(state: &mut AppState, now: f64) {
    let selected = state.editor.selected_clip;
    if let Some(second_half) = state.editor.edit(now, |p, playhead| split_at_playhead(p, playhead, selected)) {
        state.editor.select_clip(Some(second_half));
    }
    state.playback.project_changed(&mut state.editor);
}

pub fn delete(state: &mut AppState, now: f64, id: ClipId) {
    state.editor.edit(now, |p, _| delete_clip(p, id));
    state.playback.project_changed(&mut state.editor);
}

pub fn delete_selected(state: &mut AppState, now: f64) {
    if let Some(id) = state.editor.selected_clip {
        delete(state, now, id);
    }
}

pub fn duplicate(state: &mut AppState, now: f64, id: ClipId) {
    if let Some(copy) = state.editor.edit(now, |p, _| duplicate_clip(p, id)) {
        state.editor.select_clip(Some(copy));
    }
    state.playback.project_changed(&mut state.editor);
}

/// Pull a video's sound out into its own clip.
pub fn split_audio(state: &mut AppState, now: f64, id: ClipId) {
    state.editor.edit(now, |p, _| detach_audio(p, id));
    state.playback.project_changed(&mut state.editor);
}

pub fn use_own_sound_again(state: &mut AppState, now: f64, id: ClipId) {
    state.editor.edit(now, |p, _| restore_audio(p, id));
    state.playback.project_changed(&mut state.editor);
}

pub fn add_track_on_top(state: &mut AppState, now: f64) {
    state.editor.edit(now, |p, _| add_track(p));
}

pub fn remove_top_track_if_empty(state: &mut AppState, now: f64) {
    state.editor.edit(now, |p, _| remove_top_track(p));
}

pub fn undo(state: &mut AppState, now: f64) {
    if state.editor.undo(now) {
        state.playback.project_changed(&mut state.editor);
    }
}

pub fn redo(state: &mut AppState, now: f64) {
    if state.editor.redo(now) {
        state.playback.project_changed(&mut state.editor);
    }
}

/// Can the top track be removed (more than one track and nothing on the top one)?
pub fn can_remove_top_track(state: &AppState) -> bool {
    let p = &state.editor.project;
    p.track_count > 1 && !p.clips.iter().any(|c| c.track == p.track_count - 1)
}

/// K: add a keyframe to the selected clip at the playhead, or remove the one that is there.
pub fn toggle_keyframe(state: &mut AppState, now: f64) {
    let Some(id) = state.editor.selected_clip else { return };
    state.editor.edit(now, |p, playhead| fv_core::edit::keyframes::toggle_keyframe_at_playhead(p, id, playhead));
}
