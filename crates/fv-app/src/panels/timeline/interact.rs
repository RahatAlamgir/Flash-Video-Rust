//! The mouse on the timeline: pressing, dragging (scrub, move, trim, scrollbar), wheel zoom and scrolling.

use super::draw_frame::{scroll_for_thumb_drag, thumb_rect};
use super::geometry::Geometry;
use super::layout::*;
use super::view::Drag;
use crate::state::AppState;
use eframe::egui::{Context, Pos2, Response, vec2};
use fv_core::edit::add::snap_targets;
use fv_core::edit::move_clip::move_clip_to;
use fv_core::edit::trim::{TrimEdge, trim_clip_edge};
use fv_core::ids::ClipId;
use fv_core::model::project::Project;
use fv_core::timeline::placement::resolve_placement;

/// How far (pixels) the mouse must go before a press on a clip becomes a drag.
const DRAG_THRESHOLD: f32 = 5.0;
/// Pressing this close to the timeline's left or right edge while dragging scrolls it.
const AUTOSCROLL_ZONE: f32 = 24.0;
const AUTOSCROLL_SPEED: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Body,
    /// The grip at the clip's start.
    In,
    /// The grip at the clip's end.
    Out,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Ruler,
    Clip(ClipId, Zone),
    Empty,
}

pub fn hit_test(g: &Geometry, project: &Project, pos: Pos2) -> Hit {
    if g.ruler.contains(pos) {
        return Hit::Ruler;
    }
    if !g.tracks.contains(pos) {
        return Hit::Empty;
    }
    let track = g.track_at(pos.y);
    for clip in project.clips.iter().filter(|c| c.track == track) {
        let rect = g.clip_rect(clip).expand2(vec2(0.0, 4.0));
        if !rect.contains(pos) {
            continue;
        }
        let grip = HANDLE_WIDTH.min(rect.width() / 3.0);
        let zone = if pos.x < rect.left() + grip {
            Zone::In
        } else if pos.x > rect.right() - grip {
            Zone::Out
        } else {
            Zone::Body
        };
        return Hit::Clip(clip.id, zone);
    }
    Hit::Empty
}

/// Where something dragged to `pointer` would really land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub track: u32,
    /// The start asked for (before sticking to edges and avoiding overlaps).
    pub desired: f64,
    /// The start it will really get.
    pub start: f64,
    pub snap: f64,
}

/// What is being placed and what is around it.
#[derive(Clone, Copy, Debug)]
pub struct Dropping {
    pub pointer_y: f32,
    pub desired: f64,
    pub duration: f64,
    /// The clip being moved (it does not block itself).
    pub exclude: Option<ClipId>,
    pub playhead: f64,
    /// Alt: do not stick to edges.
    pub alt: bool,
}

pub fn landing(g: &Geometry, project: &Project, d: Dropping) -> Landing {
    let track = g.track_at(d.pointer_y);
    let snap = snap_seconds(g.zoom, d.alt);
    let desired = d.desired.max(0.0);
    let start = resolve_placement(&project.clips, track, desired, d.duration, d.exclude, snap, &snap_targets(snap, d.playhead));
    Landing { track, desired, start, snap }
}

/// Where a clip being moved would land right now.
pub fn move_landing(g: &Geometry, project: &Project, start: &fv_core::model::clip::Clip, origin_time: f64, pointer: Pos2, playhead: f64, alt: bool) -> Landing {
    let desired = start.start + (g.time_at(pointer.x) - origin_time);
    landing(g, project, Dropping { pointer_y: pointer.y, desired, duration: start.duration(), exclude: Some(start.id), playhead, alt })
}

/// All mouse and wheel input for this frame.
pub fn handle(ctx: &Context, state: &mut AppState, g: &Geometry, response: &Response, content: f32, now: f64) {
    let (pressed, down, released, mods, pointer) =
        ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released(), i.modifiers, i.pointer.interact_pos()));

    if response.hovered() {
        wheel(ctx, state, g, content);
    }
    if pressed
        && response.hovered()
        && let Some(pos) = pointer
    {
        press(state, g, pos, content);
    } else if down && let Some(pos) = pointer {
        dragging(ctx, state, g, pos, mods.alt, content);
    }
    if released {
        finish(state, g, pointer, mods.alt, now);
    }
}

fn press(state: &mut AppState, g: &Geometry, pos: Pos2, content: f32) {
    if g.scrollbar.contains(pos) {
        if let Some(thumb) = thumb_rect(g, content) {
            let scroll = if thumb.contains(pos) { g.scroll_x } else { scroll_for_thumb_drag(g, content, g.scroll_x, pos.x - thumb.center().x) };
            state.timeline.scroll_x = clamp_scroll(scroll, content, g.visible_width());
            state.timeline.drag = Drag::Scrollbar { origin_x: pos.x, scroll_at_start: state.timeline.scroll_x };
        }
        return;
    }
    match hit_test(g, &state.editor.project, pos) {
        Hit::Ruler => {
            state.timeline.drag = Drag::Scrub;
            state.playback.seek(&mut state.editor, g.time_at(pos.x));
        }
        Hit::Clip(id, zone) => {
            state.editor.select_clip(Some(id));
            let Some(start) = state.editor.project.clip(id).cloned() else { return };
            let origin_time = g.time_at(pos.x);
            state.timeline.drag = match zone {
                Zone::Body => Drag::Move { id, origin: pos, origin_time, active: false, start },
                Zone::In | Zone::Out => {
                    state.editor.begin_drag();
                    Drag::Trim { id, edge: if zone == Zone::In { TrimEdge::In } else { TrimEdge::Out }, origin_time, start }
                }
            };
        }
        Hit::Empty => {
            if g.tracks.contains(pos) {
                state.editor.select_clip(None);
            }
        }
    }
}

fn dragging(ctx: &Context, state: &mut AppState, g: &Geometry, pos: Pos2, alt: bool, content: f32) {
    let drag = state.timeline.drag.clone();
    match drag {
        Drag::None => {}
        Drag::Scrub => {
            state.playback.seek(&mut state.editor, g.time_at(pos.x));
            autoscroll(ctx, state, g, pos, content);
        }
        Drag::Scrollbar { origin_x, scroll_at_start } => {
            let scroll = scroll_for_thumb_drag(g, content, scroll_at_start, pos.x - origin_x);
            state.timeline.scroll_x = clamp_scroll(scroll, content, g.visible_width());
        }
        Drag::Move { id, origin, origin_time, active, start } => {
            if !active && origin.distance(pos) > DRAG_THRESHOLD {
                state.timeline.drag = Drag::Move { id, origin, origin_time, active: true, start };
            }
            autoscroll(ctx, state, g, pos, content);
        }
        Drag::Trim { id, edge, origin_time, start } => {
            let moved = g.time_at(pos.x) - origin_time;
            let mut delta = moved * start.speed;
            // an edge close to the red line sticks to it (Alt turns that off)
            let snap = snap_seconds(g.zoom, alt);
            if snap > 0.0 {
                let playhead = state.editor.playhead;
                let (edge_time, edge_now) = match edge {
                    TrimEdge::In => (start.start + moved, start.start),
                    TrimEdge::Out => (start.end() + moved, start.end()),
                };
                if (edge_time - playhead).abs() < snap {
                    delta = (playhead - edge_now) * start.speed;
                }
            }
            let source_time = match edge {
                TrimEdge::In => start.in_point + delta,
                TrimEdge::Out => start.out_point + delta,
            };
            trim_clip_edge(&mut state.editor.project, id, edge, source_time);
            autoscroll(ctx, state, g, pos, content);
        }
    }
}

/// Scroll sideways while the mouse waits at the edge of the timeline during a drag.
fn autoscroll(ctx: &Context, state: &mut AppState, g: &Geometry, pos: Pos2, content: f32) {
    let step = if pos.x > g.tracks.right() - AUTOSCROLL_ZONE {
        AUTOSCROLL_SPEED
    } else if pos.x < g.tracks.left() + AUTOSCROLL_ZONE {
        -AUTOSCROLL_SPEED
    } else {
        return;
    };
    state.timeline.scroll_x = clamp_scroll(g.scroll_x + step, content, g.visible_width());
    ctx.request_repaint();
}

fn finish(state: &mut AppState, g: &Geometry, pointer: Option<Pos2>, alt: bool, now: f64) {
    match std::mem::take(&mut state.timeline.drag) {
        Drag::Move { id, origin_time, active: true, start, .. } => {
            let Some(pos) = pointer else { return };
            let spot = move_landing(g, &state.editor.project, &start, origin_time, pos, state.editor.playhead, alt);
            state.editor.edit(now, |p, playhead| move_clip_to(p, id, spot.track, spot.desired, spot.snap, playhead));
            state.playback.project_changed(&mut state.editor);
        }
        Drag::Trim { .. } => {
            state.editor.end_drag(now);
            state.playback.project_changed(&mut state.editor);
        }
        _ => {}
    }
}

/// Mouse wheel: zoom around the mouse; Shift (or a sideways swipe) scrolls sideways; Alt scrolls up and down.
fn wheel(ctx: &Context, state: &mut AppState, g: &Geometry, content: f32) {
    let (delta, mods, mouse) = ctx.input(|i| (i.smooth_scroll_delta, i.modifiers, i.pointer.hover_pos()));
    if delta == vec2(0.0, 0.0) {
        return;
    }
    let view = &mut state.timeline;
    if mods.shift || delta.x.abs() > delta.y.abs() {
        let amount = if delta.x != 0.0 { delta.x } else { delta.y };
        view.scroll_x = clamp_scroll(g.scroll_x - amount, content, g.visible_width());
    } else if mods.alt {
        view.scroll_y = (g.scroll_y - delta.y).clamp(0.0, g.max_scroll_y());
    } else {
        let new_zoom = clamp_zoom(g.zoom * wheel_zoom_factor(delta.y));
        if new_zoom != g.zoom {
            let mouse_x = mouse.map_or(g.tracks.center().x, |m| m.x) - g.tracks.left();
            view.zoom = new_zoom;
            view.scroll_x = scroll_after_zoom(g.scroll_x, mouse_x, g.zoom, new_zoom).max(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Rect, pos2};
    use fv_core::edit::add::{Placement, add_clip_from_asset};
    use fv_core::model::asset::{AssetKind, MediaAsset};

    fn project_with_clip(start: f64, track: u32) -> (Project, ClipId) {
        let mut p = Project::default();
        p.track_count = 3;
        let id = p.new_asset_id();
        p.assets.push(MediaAsset { id, kind: AssetKind::Video, has_audio: false, name: "a".into(), path: "C:/a".into(), fps: 25.0, duration: 4.0, width: 1280, height: 720, size: 1 });
        let clip = add_clip_from_asset(&mut p, id, Some(Placement { track, start, snap: 0.0 }), 0.0).unwrap();
        (p, clip)
    }

    fn geo() -> Geometry {
        Geometry::new(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 300.0)), 100.0, 0.0, 0.0, 3)
    }

    #[test]
    fn pressing_the_ruler_scrubs() {
        let (p, _) = project_with_clip(1.0, 0);
        let g = geo();
        assert_eq!(hit_test(&g, &p, pos2(300.0, 10.0)), Hit::Ruler);
    }

    #[test]
    fn a_clip_has_two_grips_and_a_body() {
        let (p, id) = project_with_clip(1.0, 0);
        let g = geo();
        let r = g.clip_rect(p.clip(id).unwrap());
        let y = r.center().y;
        assert_eq!(hit_test(&g, &p, pos2(r.left() + 2.0, y)), Hit::Clip(id, Zone::In));
        assert_eq!(hit_test(&g, &p, pos2(r.right() - 2.0, y)), Hit::Clip(id, Zone::Out));
        assert_eq!(hit_test(&g, &p, pos2(r.center().x, y)), Hit::Clip(id, Zone::Body));
        assert_eq!(hit_test(&g, &p, pos2(r.right() + 20.0, y)), Hit::Empty);
    }

    #[test]
    fn a_clip_is_only_hit_on_its_own_track() {
        let (p, id) = project_with_clip(1.0, 0);
        let g = geo();
        let r = g.clip_rect(p.clip(id).unwrap());
        let on_other_track = pos2(r.center().x, g.row_top(2) + 20.0);
        assert_eq!(hit_test(&g, &p, on_other_track), Hit::Empty);
    }

    #[test]
    fn a_tiny_clip_can_still_be_grabbed_by_its_body() {
        let mut p = Project::default();
        let id = p.new_asset_id();
        p.assets.push(MediaAsset { id, kind: AssetKind::Video, has_audio: false, name: "a".into(), path: "C:/a".into(), fps: 25.0, duration: 0.15, width: 1280, height: 720, size: 1 });
        let clip = add_clip_from_asset(&mut p, id, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap();
        let g = geo();
        let r = g.clip_rect(p.clip(clip).unwrap());
        assert!(r.width() < 20.0);
        assert_eq!(hit_test(&g, &p, r.center()), Hit::Clip(clip, Zone::Body));
    }

    #[test]
    fn landing_follows_the_pointer_track_and_never_overlaps() {
        let (p, id) = project_with_clip(0.0, 0);
        let g = geo();
        // dragging the only clip from track 0 up to track 2, asking for 1.0 s
        let spot = landing(&g, &p, Dropping { pointer_y: g.row_top(2) + 10.0, desired: 1.0, duration: 4.0, exclude: Some(id), playhead: 0.0, alt: true });
        assert_eq!((spot.track, spot.start), (2, 1.0));
        // dropping a second 4 s clip onto the first one's track is pushed beside it
        let beside = landing(&g, &p, Dropping { pointer_y: g.row_top(0) + 10.0, desired: 1.0, duration: 4.0, exclude: None, playhead: 0.0, alt: true });
        assert_eq!(beside.track, 0);
        assert!(beside.start >= 4.0 - 1e-9, "{}", beside.start);
    }

    #[test]
    fn sticking_to_the_playhead_is_off_with_alt() {
        let (p, _) = project_with_clip(0.0, 0);
        let g = geo();
        let near = landing(&g, &p, Dropping { pointer_y: g.row_top(1) + 10.0, desired: 6.05, duration: 1.0, exclude: None, playhead: 6.0, alt: false });
        assert_eq!(near.start, 6.0);
        let alt = landing(&g, &p, Dropping { pointer_y: g.row_top(1) + 10.0, desired: 6.05, duration: 1.0, exclude: None, playhead: 6.0, alt: true });
        assert_eq!(alt.start, 6.05);
    }
}
