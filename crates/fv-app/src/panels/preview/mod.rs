//! The preview: the canvas with the picture at the playhead, editing it with the mouse, and the play controls below.

pub mod canvas_menu;
mod draw;
mod edits;
mod frame;
mod interact;
mod menu;
mod overlays;
mod object;
mod transport;
mod view;

#[cfg(test)]
mod tests;

pub use overlays::OverlayCache;
pub use view::PreviewView;

use crate::state::AppState;
use crate::theme::colors::*;
use eframe::egui::{self, Align2, Button, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Ui, UiBuilder, vec2};
use frame::{BUTTON_STEP, canvas_rect, zoom_about, zoom_label};

pub fn show(ui: &mut Ui, state: &mut AppState) {
    egui::Panel::bottom("transport").exact_size(transport::HEIGHT).show(ui, |ui| transport::show(ui, state));
    canvas_area(ui, state);
}

fn canvas_area(ui: &mut Ui, state: &mut AppState) {
    let ctx = ui.ctx().clone();
    let now = AppState::now(&ctx);
    let area = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(area, Sense::click_and_drag());

    state.overlays.forget_missing(&state.editor.project);
    if state.properties.picking.is_some() && response.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    let size = state.editor.project.canvas_size();
    let aspect = size.width as f32 / size.height.max(1) as f32;
    let place = |state: &mut AppState| {
        let (frame, pan) = canvas_rect(area, aspect, state.preview.zoom, state.preview.pan);
        state.preview.pan = pan;
        frame
    };
    let frame = place(state);
    state.preview.last_area = Some(area);
    interact::handle(&ctx, state, area, frame, &response, now);
    let frame = place(state);
    state.preview.last_frame = Some(frame);
    menu::show(&response, state, frame, now);

    let painter = ui.painter_at(area);
    painter.rect_filled(frame, CornerRadius::ZERO, Color32::BLACK);
    draw::objects(&painter, &ctx, state, frame);
    draw::frame_lines(&painter, state, frame);
    draw::selection(&painter, state, frame);
    draw::canvas_handles(&painter, state, frame, ctx.pointer_hover_pos());

    if state.editor.project.clips.is_empty() {
        painter.text(frame.center(), Align2::CENTER_CENTER, "Double-click a video in the media panel to put it on the timeline", FontId::proportional(14.0), TEXT_FAINT);
    }

    // the size label under the canvas opens the Canvas menu
    let chip = Rect::from_min_size(frame.left_bottom() + vec2(0.0, 6.0), vec2(280.0, 18.0));
    if chip.bottom() < area.bottom() {
        let text = RichText::new(canvas_menu::label(state)).size(11.0).color(TEXT_DIM);
        if ui.put(chip, Button::new(text).frame(false)).on_hover_text("Canvas size. Click to change it.").clicked() {
            state.preview.canvas_menu_open = true;
            crate::widgets::exclusive::claim(ui.ctx(), crate::widgets::exclusive::CANVAS);
        }
    }
    zoom_controls(ui, state, area);

    if state.show_debug {
        let stats = state.playback.stats;
        let text = format!(
            "scrub picture: {:.0} ms | sound card: {} | pictures shown: {} | sound mixed: {:.1} s",
            stats.still_ms,
            if stats.has_sound_card { "yes" } else { "none (silent)" },
            stats.frames_shown,
            state.playback.sound_mixed() as f64 / 48000.0
        );
        painter.text(Pos2::new(area.left() + 8.0, area.top() + 6.0), Align2::LEFT_TOP, text, FontId::monospace(11.0), ACCENT);
    }
}

/// "-  Fit  +" in the bottom right corner.
fn zoom_controls(ui: &mut Ui, state: &mut AppState, area: Rect) {
    let strip = Rect::from_min_size(area.right_bottom() - vec2(150.0, 28.0), vec2(142.0, 22.0));
    ui.scope_builder(UiBuilder::new().max_rect(strip).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        let view = &mut state.preview;
        if ui.small_button("+").on_hover_text("Zoom in").clicked() {
            (view.zoom, view.pan) = zoom_about(view.zoom, view.pan, BUTTON_STEP, egui::Vec2::ZERO);
        }
        if ui.add_sized([52.0, 18.0], Button::new(zoom_label(view.zoom))).on_hover_text("Fit the canvas to the window").clicked() {
            view.zoom = 1.0;
            view.pan = egui::Vec2::ZERO;
        }
        if ui.small_button("-").on_hover_text("Zoom out").clicked() {
            (view.zoom, view.pan) = zoom_about(view.zoom, view.pan, 1.0 / BUTTON_STEP, egui::Vec2::ZERO);
        }
    });
}
