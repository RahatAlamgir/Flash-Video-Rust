//! The mouse in the preview: select, move, resize and turn objects, resize the canvas, zoom and pan the view.

use super::edits;
use super::frame::{MAX_VIEW_ZOOM, MIN_VIEW_ZOOM, zoom_about};
use super::object::{Handle, Placed, continuous_degrees, opacity_at, placed, snap_axis};
use fv_render::RenderMetrics;
use super::view::{CanvasHandle, Drag, Start};
use crate::state::AppState;
use eframe::egui::{Context, PointerButton, Pos2, Rect, Response, Vec2, pos2, vec2};
use fv_core::edit::tracks_canvas::set_canvas_size;
use fv_core::ids::ClipId;
use fv_core::model::canvas::NICE_SIZES;
use fv_core::model::clip::{Clip, ClipKind};
use fv_core::model::project::Project;
use fv_core::motion::keyframes::motion_at;

/// How close (screen pixels) an object's edge or centre must be to the frame's lines to click onto them.
const SNAP_PIXELS: f32 = 8.0;
/// The mouse must go this far before a press counts as a drag.
const DRAG_THRESHOLD: f32 = 3.0;

/// Clips that have something to show at `playhead`, bottom track first.
pub fn objects_at(project: &Project, playhead: f64) -> Vec<&Clip> {
    let mut list: Vec<&Clip> = project.clips.iter().filter(|c| c.kind != ClipKind::Audio && c.contains(playhead)).collect();
    list.sort_by_key(|c| c.track);
    list
}

pub fn placed_of(project: &Project, clip: &Clip, playhead: f64, frame: Rect) -> Option<Placed> {
    placed(project, clip, playhead - clip.start, frame, &RenderMetrics, false)
}

/// The top object under `pos`.
pub fn object_at(project: &Project, playhead: f64, frame: Rect, pos: Pos2) -> Option<ClipId> {
    objects_at(project, playhead).into_iter().rev().find(|c| placed_of(project, c, playhead, frame).is_some_and(|p| p.contains(pos))).map(|c| c.id)
}

/// Can this object be stretched by its sides? (Videos and anything with keyframes only scale from the corners.)
pub fn has_side_handles(clip: &Clip) -> bool {
    clip.kind != ClipKind::Video && clip.keyframes.is_empty()
}

pub fn canvas_handle_rect(frame: Rect, handle: CanvasHandle) -> Rect {
    match handle {
        CanvasHandle::East => Rect::from_center_size(pos2(frame.right() + 9.0, frame.center().y), vec2(10.0, 40.0)),
        CanvasHandle::South => Rect::from_center_size(pos2(frame.center().x, frame.bottom() + 9.0), vec2(40.0, 10.0)),
        CanvasHandle::SouthEast => Rect::from_center_size(pos2(frame.right() + 9.0, frame.bottom() + 9.0), vec2(14.0, 14.0)),
    }
}

pub const CANVAS_HANDLES: [CanvasHandle; 3] = [CanvasHandle::East, CanvasHandle::South, CanvasHandle::SouthEast];

pub fn canvas_handle_at(frame: Rect, pos: Pos2) -> Option<CanvasHandle> {
    CANVAS_HANDLES.into_iter().find(|h| canvas_handle_rect(frame, *h).expand(2.0).contains(pos))
}

fn start_for(clip: &Clip, playhead: f64, at: &Placed) -> Start {
    let motion = motion_at(clip, playhead - clip.start);
    Start {
        motion_scale: motion.scale,
        base_scale: clip.transform.as_ref().map_or(1.0, |t| t.scale),
        width: clip.overlay.as_ref().map_or(0.0, |o| o.width),
        font_size: clip.overlay.as_ref().and_then(|o| o.text.as_ref()).map_or(0.0, |t| t.font_size),
        keyed: !clip.keyframes.is_empty(),
        is_text: clip.kind == ClipKind::Text,
        is_video: clip.kind == ClipKind::Video,
        center: at.center,
        rotation_degrees: motion.rotation as f32,
        playhead,
    }
}

/// All mouse and wheel input for this frame. `area` is the whole preview, `frame` the canvas on screen.
pub fn handle(ctx: &Context, state: &mut AppState, area: Rect, frame: Rect, response: &Response, now: f64) {
    let (pressed, down, released, middle_pressed, middle_down, middle_released, mods, pointer) = ctx.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.pointer.button_pressed(PointerButton::Middle),
            i.pointer.middle_down(),
            i.pointer.button_released(PointerButton::Middle),
            i.modifiers,
            i.pointer.interact_pos(),
        )
    });

    if response.hovered() {
        wheel(ctx, state, area);
        if response.double_clicked()
            && let Some(pos) = pointer
            && !frame.contains(pos)
        {
            state.preview.zoom = 1.0;
            state.preview.pan = Vec2::ZERO;
        }
    }
    if (pressed || middle_pressed)
        && response.hovered()
        && let Some(pos) = pointer
    {
        press(state, frame, pos, middle_pressed || mods.ctrl, now);
    } else if (down || middle_down) && let Some(pos) = pointer {
        dragging(state, frame, pos, mods);
    }
    if released || middle_released {
        finish(state, now);
    }
}

fn press(state: &mut AppState, frame: Rect, pos: Pos2, pan: bool, now: f64) {
    if let Some(id) = state.properties.picking.take() {
        pick_color(state, frame, pos, id, now);
        return;
    }
    if pan {
        state.preview.drag = Drag::Pan { origin: pos, pan_at_start: state.preview.pan };
        return;
    }
    if let Some(handle) = canvas_handle_at(frame, pos) {
        state.editor.begin_drag();
        let start = state.editor.project.canvas_size();
        state.preview.drag = Drag::Canvas { handle, origin: pos, start, screen_per_pixel: frame.width() / start.width.max(1) as f32 };
        return;
    }

    let playhead = state.editor.playhead;
    // the selected object's handles come first
    let selected = state.editor.selected_clip.and_then(|id| state.editor.project.clip(id)).filter(|c| c.kind != ClipKind::Audio && c.contains(playhead));
    if let Some(clip) = selected
        && let Some(at) = placed_of(&state.editor.project, clip, playhead, frame)
        && let Some(handle) = at.handle_at(pos, has_side_handles(clip))
    {
        let (id, start) = (clip.id, start_for(clip, playhead, &at));
        begin_object_drag(state, id, handle, pos, start);
        return;
    }
    if let Some(id) = object_at(&state.editor.project, playhead, frame, pos) {
        state.editor.select_clip(Some(id));
        let clip = state.editor.project.clip(id).expect("just found");
        let at = placed_of(&state.editor.project, clip, playhead, frame).expect("it has a place");
        let start = start_for(clip, playhead, &at);
        begin_object_drag(state, id, Handle::Move, pos, start);
        return;
    }
    if frame.contains(pos) {
        state.editor.select_clip(None);
    } else {
        // the dark background moves the view
        state.preview.drag = Drag::Pan { origin: pos, pan_at_start: state.preview.pan };
    }
}

/// The eyedropper: take the colour under the mouse from the picture of the clip being edited.
fn pick_color(state: &mut AppState, frame: Rect, pos: Pos2, id: ClipId, now: f64) {
    let playhead = state.editor.playhead;
    let Some(clip) = state.editor.project.clip(id).cloned() else { return };
    let Some(at) = placed_of(&state.editor.project, &clip, playhead, frame) else { return };
    let local = at.to_local(pos);
    let (u, v) = ((local.x + at.half.x) / (at.half.x * 2.0), (local.y + at.half.y) / (at.half.y * 2.0));
    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
        return; // clicked beside the picture: the eyedropper is put away
    }
    let rgb = match clip.kind {
        ClipKind::Video => state.playback.sample_layer(id, u, v),
        _ => super::overlays::picture_path(&state.editor.project, &clip).and_then(|path| state.overlays.sample(&path, u, v)),
    };
    if let Some([r, g, b]) = rgb {
        crate::panels::properties::set_chroma_color(state, now, id, format!("#{r:02x}{g:02x}{b:02x}"));
    }
}

fn begin_object_drag(state: &mut AppState, id: ClipId, handle: Handle, origin: Pos2, start: Start) {
    state.editor.begin_drag();
    let last_degrees = start.rotation_degrees;
    state.preview.drag = Drag::Object { id, handle, origin, start, moved: false, last_degrees };
}

fn dragging(state: &mut AppState, frame: Rect, pos: Pos2, mods: eframe::egui::Modifiers) {
    match state.preview.drag.clone() {
        Drag::None => {}
        Drag::Pan { origin, pan_at_start } => state.preview.pan = pan_at_start + (pos - origin),
        Drag::Canvas { handle, origin, start, screen_per_pixel } => resize_canvas(state, handle, origin, pos, start, screen_per_pixel, mods),
        Drag::Object { id, handle, origin, start, mut moved, mut last_degrees } => {
            if !moved && origin.distance(pos) > DRAG_THRESHOLD {
                moved = true;
            }
            if moved {
                drag_object(state, frame, id, handle, origin, pos, &start, &mut last_degrees, mods);
            }
            state.preview.drag = Drag::Object { id, handle, origin, start, moved, last_degrees };
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn drag_object(state: &mut AppState, frame: Rect, id: ClipId, handle: Handle, origin: Pos2, pos: Pos2, start: &Start, last_degrees: &mut f32, mods: eframe::egui::Modifiers) {
    let playhead = start.playhead;
    let project = &mut state.editor.project;
    match handle {
        Handle::Move => {
            let mut center = start.center + (pos - origin);
            state.preview.guide_x = None;
            state.preview.guide_y = None;
            if !mods.alt
                && let Some(clip) = project.clip(id)
                && let Some(at) = placed_of(project, clip, playhead, frame)
            {
                let half = at.turned_half();
                if let Some((c, line)) = snap_axis(center.x - frame.left(), half.x, frame.width(), SNAP_PIXELS) {
                    center.x = frame.left() + c;
                    state.preview.guide_x = Some(line);
                }
                if let Some((c, line)) = snap_axis(center.y - frame.top(), half.y, frame.height(), SNAP_PIXELS) {
                    center.y = frame.top() + c;
                    state.preview.guide_y = Some(line);
                }
            }
            let x = f64::from((center.x - frame.left()) / frame.width());
            let y = f64::from((center.y - frame.top()) / frame.height());
            edits::set_position(project, id, x, y, playhead);
        }
        Handle::Rotate => {
            // pointing straight up means no turn; Shift clicks onto every 15 degrees
            let v = pos - start.center;
            let raw = v.y.atan2(v.x).to_degrees() + 90.0;
            let mut degrees = continuous_degrees(raw, *last_degrees);
            if mods.shift {
                degrees = (degrees / 15.0).round() * 15.0;
            }
            *last_degrees = degrees;
            edits::set_rotation(project, id, f64::from(degrees), playhead);
        }
        corner if corner.is_corner() => {
            let before = origin.distance(start.center).max(1.0);
            let factor = (pos.distance(start.center) / before).clamp(0.05, 20.0);
            edits::scale_from_start(project, id, start, f64::from(factor));
        }
        side => {
            if start.is_video || start.keyed {
                return; // the sides do nothing there
            }
            let turn = start.rotation_degrees.to_radians();
            let d = pos - start.center;
            let along = d.x * turn.cos() + d.y * turn.sin();
            let across = -d.x * turn.sin() + d.y * turn.cos();
            match side {
                Handle::E | Handle::W => edits::set_width(project, id, f64::from((2.0 * along.abs() / frame.width()).clamp(0.03, 2.0))),
                _ if !start.is_text => {
                    let height = (2.0 * across.abs()).max(4.0);
                    edits::set_aspect(project, id, f64::from(start.width as f32 * frame.width() / height));
                }
                _ => {}
            }
        }
    }
}

fn snap_to_nice(value: f32, tolerance: f32) -> f32 {
    NICE_SIZES.iter().map(|s| *s as f32).find(|s| (s - value).abs() <= tolerance).unwrap_or(value)
}

fn resize_canvas(state: &mut AppState, handle: CanvasHandle, origin: Pos2, pos: Pos2, start: fv_core::model::canvas::Canvas, screen_per_pixel: f32, mods: eframe::egui::Modifiers) {
    let (w0, h0) = (start.width as f32, start.height as f32);
    let (dx, dy) = ((pos.x - origin.x) / screen_per_pixel, (pos.y - origin.y) / screen_per_pixel);
    let mut width = w0 + if handle == CanvasHandle::South { 0.0 } else { dx };
    let mut height = h0 + if handle == CanvasHandle::East { 0.0 } else { dy };
    if !mods.alt {
        let tolerance = SNAP_PIXELS / screen_per_pixel;
        if handle != CanvasHandle::South {
            width = snap_to_nice(width, tolerance);
        }
        if handle != CanvasHandle::East {
            height = snap_to_nice(height, tolerance);
        }
    }
    if mods.shift {
        // keep the shape: the side that was dragged decides the other
        let aspect = w0 / h0;
        match handle {
            CanvasHandle::East => height = width / aspect,
            CanvasHandle::South => width = height * aspect,
            CanvasHandle::SouthEast => {
                if (width / w0 - 1.0).abs() >= (height / h0 - 1.0).abs() {
                    height = width / aspect;
                } else {
                    width = height * aspect;
                }
            }
        }
    }
    set_canvas_size(&mut state.editor.project, width.round().max(0.0) as u32, height.round().max(0.0) as u32);
}

fn finish(state: &mut AppState, now: f64) {
    match std::mem::take(&mut state.preview.drag) {
        Drag::Object { .. } | Drag::Canvas { .. } => state.editor.end_drag(now),
        Drag::Pan { .. } | Drag::None => {}
    }
    state.preview.guide_x = None;
    state.preview.guide_y = None;
}

/// Wheel: zoom around the mouse; Shift (or sideways) pans sideways; Alt pans up and down.
fn wheel(ctx: &Context, state: &mut AppState, area: Rect) {
    let (delta, mods, mouse) = ctx.input(|i| (i.smooth_scroll_delta, i.modifiers, i.pointer.hover_pos()));
    if delta == Vec2::ZERO {
        return;
    }
    let view = &mut state.preview;
    if mods.shift || delta.x.abs() > delta.y.abs() {
        view.pan.x += if delta.x != 0.0 { delta.x } else { delta.y };
    } else if mods.alt {
        view.pan.y += delta.y;
    } else {
        let factor = crate::panels::timeline::wheel_zoom_factor(delta.y);
        let from_middle = mouse.map_or(Vec2::ZERO, |m| m - area.center());
        let (zoom, pan) = zoom_about(view.zoom, view.pan, factor, from_middle);
        view.zoom = zoom.clamp(MIN_VIEW_ZOOM, MAX_VIEW_ZOOM);
        view.pan = pan;
    }
}

/// Opacity helper re-exported for drawing.
pub fn opacity(clip: &Clip, playhead: f64) -> f32 {
    opacity_at(clip, playhead - clip.start)
}
