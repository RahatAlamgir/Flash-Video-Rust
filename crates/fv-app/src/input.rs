//! Things the user does outside the panels: dropping files on the window.

use crate::actions;
use crate::import::import_paths;
use crate::state::AppState;
use crate::theme::colors::*;
use eframe::egui::{self, Align2, Color32, Context, FontId, LayerId, Order, Stroke, StrokeKind};

/// Files dropped from Explorer onto the window are imported; while they hover, the window shows a hint.
pub fn handle_file_drop(ctx: &Context, state: &mut AppState) {
    let dropped: Vec<_> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
    if !dropped.is_empty() {
        import_paths(state, dropped);
    }

    if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, egui::Id::unique("drop-hint")));
        let screen = ctx.content_rect();
        painter.rect_filled(screen, 0.0, Color32::from_black_alpha(150));
        painter.rect_stroke(screen.shrink(10.0), 12.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
        painter.text(screen.center(), Align2::CENTER_CENTER, "Drop to import", FontId::proportional(24.0), TEXT);
    }
}

/// Keyboard shortcuts (switched off while typing in a text box).
/// Space play / pause, Home / End, F3 debug line, S split, Delete, Ctrl+Z undo, Ctrl+Y or Ctrl+Shift+Z redo.
pub fn handle_shortcuts(ctx: &Context, state: &mut AppState) {
    if ctx.egui_wants_keyboard_input() {
        return;
    }
    use egui::{Key, Modifiers};
    let pressed = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
    if pressed(Key::Space) {
        state.playback.toggle(&mut state.editor);
    }
    if pressed(Key::Home) {
        state.playback.seek(&mut state.editor, 0.0);
    }
    if pressed(Key::End) {
        let end = state.editor.project.total_duration();
        state.playback.seek(&mut state.editor, end);
    }
    if pressed(Key::F3) {
        state.show_debug = !state.show_debug;
    }

    let now = AppState::now(ctx);
    let ctrl = |key, shift| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | if shift { Modifiers::SHIFT } else { Modifiers::NONE }, key));
    // the shifted shortcut first, so Ctrl+Shift+Z is not taken for Ctrl+Z
    if ctrl(Key::Z, true) || ctrl(Key::Y, false) {
        actions::redo(state, now);
    } else if ctrl(Key::Z, false) {
        actions::undo(state, now);
    }
    if pressed(Key::Escape) {
        state.properties.picking = None;
    }
    if pressed(Key::K) {
        actions::toggle_keyframe(state, now);
    }
    if pressed(Key::S) {
        actions::split(state, now);
    }
    if pressed(Key::Delete) || pressed(Key::Backspace) {
        actions::delete_selected(state, now);
    }
}
