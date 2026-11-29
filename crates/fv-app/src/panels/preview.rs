//! The preview: the canvas with the picture at the playhead, and the play controls below it.

use crate::format::format_time;
use crate::state::AppState;
use crate::theme::colors::*;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Slider, Stroke, StrokeKind, Ui, pos2, vec2};

const TRANSPORT_HEIGHT: f32 = 44.0;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    egui::Panel::bottom("transport").exact_size(TRANSPORT_HEIGHT).show(ui, |ui| transport(ui, state));
    canvas(ui, state);
}

/// The biggest rectangle with the given width / height that fits in `outer`, centred.
fn fit_rect(outer: Rect, aspect: f32) -> Rect {
    let aspect = aspect.max(0.01);
    let (w, h) = if outer.width() / outer.height().max(1.0) > aspect {
        (outer.height() * aspect, outer.height())
    } else {
        (outer.width(), outer.width() / aspect)
    };
    Rect::from_center_size(outer.center(), vec2(w.max(1.0), h.max(1.0)))
}

fn canvas(ui: &mut Ui, state: &AppState) {
    let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let size = state.editor.project.canvas_size();
    let frame = fit_rect(area.shrink(14.0), size.width as f32 / size.height as f32);
    let painter = ui.painter_at(area);

    painter.rect_filled(frame, CornerRadius::ZERO, Color32::BLACK);
    let picture = painter.with_clip_rect(frame);
    let mut any = false;
    for (texture, aspect) in state.playback.visible_layers() {
        // Each video is shown as large as fits the canvas, keeping its own shape (moving and sizing come later).
        let rect = fit_rect(frame, aspect);
        picture.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        any = true;
    }
    painter.rect_stroke(frame, CornerRadius::ZERO, Stroke::new(1.0, BORDER), StrokeKind::Outside);

    if !any && state.editor.project.clips.is_empty() {
        painter.text(
            frame.center(),
            Align2::CENTER_CENTER,
            "Double-click a video in the media panel to put it on the timeline",
            FontId::proportional(14.0),
            TEXT_FAINT,
        );
    }
    painter.text(frame.left_bottom() + vec2(0.0, 6.0), Align2::LEFT_TOP, format!("{} x {}", size.width, size.height), FontId::proportional(11.0), TEXT_FAINT);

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

fn transport(ui: &mut Ui, state: &mut AppState) {
    let total = state.editor.project.total_duration();
    ui.horizontal_centered(|ui| {
        if ui.button("|<").on_hover_text("Go to the start (Home)").clicked() {
            state.playback.seek(&mut state.editor, 0.0);
        }
        let label = if state.playback.playing { "Pause" } else { "Play" };
        if ui.add_sized([64.0, 24.0], egui::Button::new(RichText::new(label).strong())).on_hover_text("Play / pause (Space)").clicked() {
            state.playback.toggle(&mut state.editor);
        }
        if ui.button(">|").on_hover_text("Go to the end (End)").clicked() {
            state.playback.seek(&mut state.editor, total);
        }
        ui.label(RichText::new(format!("{} / {}", format_time(state.editor.playhead), format_time(total))).monospace());

        ui.spacing_mut().slider_width = (ui.available_width() - 12.0).max(60.0);
        let mut t = state.editor.playhead;
        let response = ui.add_enabled(total > 0.0, Slider::new(&mut t, 0.0..=total.max(0.01)).show_value(false));
        if response.changed() {
            state.playback.seek(&mut state.editor, t);
        }
    });
}
