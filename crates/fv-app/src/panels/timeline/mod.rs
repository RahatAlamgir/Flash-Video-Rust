//! The Timeline panel: ruler, track rows, clips, red playhead. Everything is drawn directly (no widgets per clip),
//! so only what is on screen costs anything.

mod draw_clip;
mod draw_frame;
mod geometry;
mod interact;
mod layout;
mod menus;
mod names;
mod strips;
mod view;

pub use layout::wheel_zoom_factor;
pub use names::clip_color;
pub use view::TimelineView;

#[cfg(test)]
mod tests;

use crate::actions;
use crate::state::AppState;
use crate::theme::colors::*;
use crate::widgets::icons::{Icon, icon_button};
use eframe::egui::{self, Align2, CursorIcon, FontId, RichText, Sense, Ui};
use fv_core::edit::add::{Placement, add_clip_from_asset};
use fv_core::ids::AssetId;
use fv_core::model::asset::AssetKind;
use fv_core::timeline::math::{DEFAULT_OVERLAY_SECONDS, MAX_TRACKS};
use geometry::Geometry;
use interact::{Hit, Zone};
use layout::*;
use view::Drag;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let now = AppState::now(ui.ctx());
    header(ui, state, now);

    let body = ui.available_rect_before_wrap();
    if body.width() < 120.0 || body.height() < RULER_HEIGHT + 30.0 {
        return;
    }
    let response = ui.allocate_rect(body, Sense::click_and_drag());
    let ctx = ui.ctx().clone();
    state.timeline.strips.forget_missing(&state.editor.project);

    // keep the scroll inside the timeline and follow the playhead while playing
    let tracks = state.editor.project.track_count;
    let total = state.editor.project.total_duration();
    let g = Geometry::new(body, state.timeline.zoom, 0.0, 0.0, tracks);
    let content = content_width(total, state.timeline.zoom, g.visible_width());
    let view = &mut state.timeline;
    view.scroll_x = clamp_scroll(view.scroll_x, content, g.visible_width());
    if state.playback.playing {
        let x = state.editor.playhead as f32 * view.zoom;
        if x > view.scroll_x + g.visible_width() - 40.0 || x < view.scroll_x {
            view.scroll_x = clamp_scroll(x - 60.0, content, g.visible_width());
        }
    }
    let make_geometry = |view: &TimelineView| {
        let mut g = Geometry::new(body, view.zoom, view.scroll_x, view.scroll_y, tracks);
        let max_y = g.max_scroll_y();
        g.scroll_y = view.scroll_y.clamp(0.0, max_y);
        g
    };
    let g = make_geometry(&state.timeline);
    state.timeline.scroll_y = g.scroll_y;

    interact::handle(&ctx, state, &g, &response, content, now);
    menus::show(&response, state, &g, now);
    drop_media(&ctx, state, &g, &response, now);
    set_cursor(&ctx, state, &g, &response);

    // draw with the scroll / zoom as they are after this frame's input
    let g = make_geometry(&state.timeline);
    paint(ui, state, &g, content);
    state.timeline.last = Some(g);
}

fn header(ui: &mut Ui, state: &mut AppState, now: f64) {
    ui.horizontal(|ui| {
        ui.heading("Timeline");
        ui.add_space(8.0);
        let selected = state.editor.selected_clip;
        if icon_button(ui, Icon::Split, selected.is_some()).on_hover_text("Split at the playhead (S)").clicked() {
            actions::split(state, now);
        }
        if icon_button(ui, Icon::Trash, selected.is_some()).on_hover_text("Delete the selected clip (Del)").clicked() {
            actions::delete_selected(state, now);
        }
        ui.add_space(8.0);
        let can_add = state.editor.project.track_count < MAX_TRACKS;
        if ui.add_enabled(can_add, egui::Button::new("+ Track")).on_hover_text("Add a track on top").clicked() {
            actions::add_track_on_top(state, now);
        }
        if ui.add_enabled(actions::can_remove_top_track(state), egui::Button::new("- Track")).on_hover_text("Remove the top track (it must be empty)").clicked() {
            actions::remove_top_track_if_empty(state, now);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let view = &mut state.timeline;
            if ui.small_button("+").on_hover_text("Zoom in").clicked() {
                view.zoom = clamp_zoom(view.zoom * 1.4);
            }
            ui.add(egui::Slider::new(&mut view.zoom, MIN_ZOOM..=MAX_ZOOM).logarithmic(true).show_value(false)).on_hover_text("Zoom");
            if ui.small_button("-").on_hover_text("Zoom out").clicked() {
                view.zoom = clamp_zoom(view.zoom / 1.4);
            }
            ui.label(RichText::new("Scroll: up / down  |  Shift + scroll: left / right  |  Alt: drag without sticking").color(TEXT_FAINT).size(11.0));
        });
    });
}

/// The mouse pointer shows what a press would do.
fn set_cursor(ctx: &egui::Context, state: &AppState, g: &Geometry, response: &egui::Response) {
    let trimming = matches!(state.timeline.drag, Drag::Trim { .. });
    if trimming {
        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
        return;
    }
    if !matches!(state.timeline.drag, Drag::None) || !response.hovered() {
        return;
    }
    if let Some(pos) = response.hover_pos()
        && let Hit::Clip(_, zone) = interact::hit_test(g, &state.editor.project, pos)
        && zone != Zone::Body
    {
        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
}

/// A media card dragged over the tracks: show where it would land, and add it when it is dropped.
fn drop_media(ctx: &egui::Context, state: &mut AppState, g: &Geometry, response: &egui::Response, now: f64) {
    let Some(pos) = ctx.pointer_hover_pos().filter(|p| g.tracks.contains(*p)) else { return };
    let alt = ctx.input(|i| i.modifiers.alt);
    let playhead = state.editor.playhead;

    let spot_for = |state: &AppState, id: AssetId| {
        let asset = state.editor.project.asset(id)?;
        let duration = if asset.kind == AssetKind::Image { DEFAULT_OVERLAY_SECONDS } else { asset.duration };
        let wanted = interact::Dropping { pointer_y: pos.y, desired: g.time_at(pos.x), duration, exclude: None, playhead, alt };
        Some((interact::landing(g, &state.editor.project, wanted), duration))
    };

    if let Some(id) = response.dnd_hover_payload::<AssetId>()
        && let Some((spot, duration)) = spot_for(state, *id)
    {
        state.timeline.drop_ghost = Some(g.box_for(spot.track, spot.start, duration));
        ctx.request_repaint();
    }
    if let Some(id) = response.dnd_release_payload::<AssetId>()
        && let Some((spot, _)) = spot_for(state, *id)
    {
        let asset = *id;
        let placement = Placement { track: spot.track, start: spot.desired, snap: spot.snap };
        if let Some(clip) = state.editor.edit(now, |p, ph| add_clip_from_asset(p, asset, Some(placement), ph)) {
            state.editor.select_clip(Some(clip));
        }
        state.playback.project_changed(&mut state.editor);
    }
}

fn paint(ui: &mut Ui, state: &mut AppState, g: &Geometry, content: f32) {
    let painter = ui.painter_at(g.body);
    let ctx = ui.ctx().clone();
    draw_frame::background(&painter, g);

    let hovered = ctx.pointer_hover_pos().filter(|p| g.body.contains(*p)).and_then(|p| match interact::hit_test(g, &state.editor.project, p) {
        Hit::Clip(id, _) => Some(id),
        _ => None,
    });
    let moving = match &state.timeline.drag {
        Drag::Move { id, active: true, .. } => Some(*id),
        _ => None,
    };

    let clips_painter = painter.with_clip_rect(g.tracks);
    let mut look = draw_clip::Look { ctx: &ctx, project: &state.editor.project, media: &state.media, strips: &mut state.timeline.strips };
    for clip in &state.editor.project.clips {
        let rect = g.clip_rect(clip);
        if rect.right() < g.tracks.left() - 1.0 || rect.left() > g.tracks.right() + 1.0 || rect.bottom() < g.tracks.top() || rect.top() > g.tracks.bottom() {
            continue;
        }
        let shown = draw_clip::State { selected: state.editor.selected_clip == Some(clip.id), hovered: hovered == Some(clip.id), faded: moving == Some(clip.id) };
        draw_clip::draw(&clips_painter, g, &mut look, clip, rect, &shown);
    }

    if state.editor.project.clips.is_empty() {
        clips_painter.text(g.tracks.center(), Align2::CENTER_CENTER, "Double-click media in the library, or drag it here", FontId::proportional(13.0), TEXT_FAINT);
    }

    // where a dragged clip would land
    if let Drag::Move { active: true, origin_time, start, .. } = &state.timeline.drag
        && let Some(pos) = ctx.pointer_hover_pos().or_else(|| ctx.input(|i| i.pointer.interact_pos()))
    {
        let alt = ctx.input(|i| i.modifiers.alt);
        let spot = interact::move_landing(g, &state.editor.project, start, *origin_time, pos, state.editor.playhead, alt);
        draw_clip::ghost(&painter, g, g.box_for(spot.track, spot.start, start.duration()));
    }
    if let Some(rect) = state.timeline.drop_ghost.take() {
        draw_clip::ghost(&painter, g, rect);
    }

    draw_frame::ruler(&painter, g);
    draw_frame::playhead(&painter, g, state.editor.playhead);
    draw_frame::scrollbar(&painter, g, content);
}
