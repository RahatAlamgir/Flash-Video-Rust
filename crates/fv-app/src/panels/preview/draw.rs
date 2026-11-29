//! Drawing the canvas: the pictures (turned, cropped, see-through), placeholders, the selection with its handles,
//! guide lines, and the handles on the canvas edge.

use super::interact::{CANVAS_HANDLES, canvas_handle_rect, has_side_handles, objects_at, opacity, placed_of};
use super::object::{Handle, Placed, placed};
use fv_render::RenderMetrics;
use super::view::Drag;
use crate::state::AppState;
use crate::theme::colors::*;
use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::{Align2, Color32, Context, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureId, pos2, vec2};
use fv_core::model::clip::{Clip, ClipKind};

const GUIDE: Color32 = Color32::from_rgb(0xff, 0x4d, 0xd8);

/// A picture on a (possibly turned and cropped) quad. `pad` is the room around the object (for shadow and glow)
/// that the picture also holds, in screen pixels.
fn picture(painter: &Painter, texture: TextureId, at: &Placed, pad: f32, tint: Color32) {
    let full = at.half * 2.0 + vec2(pad * 2.0, pad * 2.0);
    let uv = |p: Pos2| pos2((p.x + at.half.x + pad) / full.x, (p.y + at.half.y + pad) / full.y);
    // with a crop the shadow around the cut edges is cut as well
    let r = if at.crop == Default::default() { at.visible_local().expand(pad) } else { at.visible_local() };
    let points = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    let mut mesh = Mesh::with_texture(texture);
    for p in points {
        mesh.vertices.push(Vertex { pos: at.to_screen(p.to_vec2()), uv: uv(p), color: tint });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

fn outline(painter: &Painter, corners: [Pos2; 4], stroke: Stroke) {
    painter.add(Shape::closed_line(corners.to_vec(), stroke));
}

fn kind_label(clip: &Clip) -> &'static str {
    match clip.kind {
        ClipKind::Text => "Text",
        ClipKind::Shape => "Shape",
        ClipKind::Image => "Picture",
        _ => "",
    }
}

/// The picture of every object at the playhead, bottom track first.
pub fn objects(painter: &Painter, ctx: &Context, state: &mut AppState, frame: Rect) {
    let clipped = painter.with_clip_rect(frame);
    let AppState { editor, playback, overlays, .. } = state;
    let playhead = editor.playhead;
    let project = &editor.project;
    for clip in objects_at(project, playhead) {
        let local = playhead - clip.start;
        let Some(at) = placed(project, clip, local, frame, &RenderMetrics, true) else { continue };
        let alpha = opacity(clip, playhead);
        let tint = Color32::WHITE.gamma_multiply(alpha);
        if clip.kind == ClipKind::Video {
            if let Some(texture) = playback.layer_texture(clip.id) {
                picture(&clipped, texture.id(), &at, 0.0, tint);
            }
        } else if let Some(drawn) = overlays.get(ctx, project, clip) {
            picture(&clipped, drawn.texture.id(), &at, drawn.pad * frame.width(), tint);
        } else {
            // nothing could be drawn (a missing file, no fonts): show where it is
            let color = Color32::WHITE.gamma_multiply(0.6 * alpha);
            outline(&clipped, at.corners(), Stroke::new(1.5, color));
            clipped.text(at.center, Align2::CENTER_CENTER, kind_label(clip), FontId::proportional(12.0), color);
        }
    }
}

/// The frame's border and, while an object is dragged, the lines it clicks onto.
pub fn frame_lines(painter: &Painter, state: &AppState, frame: Rect) {
    painter.rect_stroke(frame, CornerRadius::ZERO, Stroke::new(1.0, BORDER), StrokeKind::Outside);
    let clipped = painter.with_clip_rect(frame.expand(1.0));
    let guide = Stroke::new(1.0, GUIDE);
    if let Some(line) = state.preview.guide_x {
        let x = frame.left() + frame.width() * line;
        clipped.vline(x, frame.y_range(), guide);
    }
    if let Some(line) = state.preview.guide_y {
        let y = frame.top() + frame.height() * line;
        clipped.hline(frame.x_range(), y, guide);
    }
}

/// The box around the selected object with its handles.
pub fn selection(painter: &Painter, state: &AppState, frame: Rect) {
    let playhead = state.editor.playhead;
    let Some(clip) = state.editor.selected_clip.and_then(|id| state.editor.project.clip(id)) else { return };
    if clip.kind == ClipKind::Audio || !clip.contains(playhead) {
        return;
    }
    let Some(at) = placed_of(&state.editor.project, clip, playhead, frame) else { return };
    let p = painter.with_clip_rect(frame.expand(40.0));
    outline(&p, at.corners(), Stroke::new(1.5, ACCENT));

    let sides = has_side_handles(clip);
    let points = at.handle_points();
    let top = points.iter().find(|(h, _)| *h == Handle::N).map(|(_, p)| *p);
    let turn = points.iter().find(|(h, _)| *h == Handle::Rotate).map(|(_, p)| *p);
    if let (Some(top), Some(turn)) = (top, turn) {
        p.line_segment([top, turn], Stroke::new(1.0, ACCENT));
    }
    for (handle, at_point) in points {
        match handle {
            Handle::Rotate => {
                p.circle_filled(at_point, 5.5, BG_0);
                p.circle_stroke(at_point, 5.5, Stroke::new(1.5, ACCENT));
            }
            Handle::N | Handle::E | Handle::S | Handle::W if !sides => {}
            _ => {
                let size = if handle.is_corner() { 9.0 } else { 7.0 };
                let r = Rect::from_center_size(at_point, vec2(size, size));
                p.rect_filled(r, CornerRadius::same(2), Color32::WHITE);
                p.rect_stroke(r, CornerRadius::same(2), Stroke::new(1.5, ACCENT), StrokeKind::Inside);
            }
        }
    }
}

/// The little handles on the right edge, bottom edge and bottom-right corner that resize the canvas.
pub fn canvas_handles(painter: &Painter, state: &AppState, frame: Rect, pointer: Option<Pos2>) {
    let active = match &state.preview.drag {
        Drag::Canvas { handle, .. } => Some(*handle),
        _ => None,
    };
    for handle in CANVAS_HANDLES {
        let r = canvas_handle_rect(frame, handle);
        let hot = active == Some(handle) || pointer.is_some_and(|p| r.expand(2.0).contains(p));
        painter.rect_filled(r, CornerRadius::same(3), if hot { ACCENT } else { TEXT_FAINT });
    }
}
