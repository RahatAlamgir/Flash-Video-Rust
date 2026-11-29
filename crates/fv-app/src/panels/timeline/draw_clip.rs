//! One clip on the timeline: colour, film strip / waveform / pictures, name, keyframe marks, edges.
//! Only the part on screen is drawn, however long or zoomed the clip is.

use super::geometry::Geometry;
use super::layout::*;
use super::names::{clip_color, clip_name};
use super::strips::StripCache;
use crate::media_store::MediaStore;
use crate::theme::colors::*;
use eframe::egui::{Color32, Context, CornerRadius, FontId, Painter, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use fv_core::model::asset::AssetKind;
use fv_core::model::clip::{Clip, ClipKind};
use fv_core::model::project::Project;

const WAVE_BAR: f32 = 2.0;
const ROUND: u8 = 4;

/// Things a clip needs to be drawn.
pub struct Look<'a> {
    pub ctx: &'a Context,
    pub project: &'a Project,
    pub media: &'a MediaStore,
    pub strips: &'a mut StripCache,
}

pub struct State {
    pub selected: bool,
    pub hovered: bool,
    /// Drawn faded (it is being dragged and a ghost shows where it will land).
    pub faded: bool,
}

pub fn draw(painter: &Painter, g: &Geometry, look: &mut Look, clip: &Clip, rect: Rect, state: &State) {
    let visible = rect.intersect(g.tracks);
    if !visible.is_positive() {
        return;
    }
    let alpha = if state.faded { 0.35 } else { 1.0 };
    let color = clip_color(clip.kind).gamma_multiply(alpha);
    painter.rect_filled(rect, CornerRadius::same(ROUND), color);

    // everything inside is cut off at the clip's edges and the visible part of the timeline
    let inner = painter.with_clip_rect(visible);
    match clip.kind {
        ClipKind::Video => film_strip(&inner, look, clip, rect, visible, alpha, g.zoom),
        ClipKind::Audio => waveform(&inner, look, clip, rect, visible, alpha, g.zoom),
        ClipKind::Image => tiled_picture(&inner, look, clip, rect, visible, alpha),
        ClipKind::Text | ClipKind::Shape => {}
    }
    keyframe_marks(&inner, clip, rect, g.zoom);

    // name, kept in view while the clip's left end is scrolled off
    let name = clip_name(look.project, clip);
    let galley = painter.layout_no_wrap(name, FontId::proportional(12.0), TEXT);
    let at = pos2(rect.left().max(g.tracks.left()) + 6.0, rect.top() + 4.0);
    let pill = Rect::from_min_size(at - vec2(3.0, 1.0), galley.size() + vec2(6.0, 2.0));
    let pill_visible = pill.intersect(rect);
    if pill_visible.is_positive() && rect.width() > 14.0 {
        let clipped = painter.with_clip_rect(rect.intersect(g.tracks));
        clipped.rect_filled(pill, CornerRadius::same(3), Color32::from_black_alpha((150.0 * alpha) as u8));
        clipped.galley(at, galley, TEXT);
    }

    // edge grips
    if state.selected || state.hovered {
        let grip = HANDLE_WIDTH.min(rect.width() / 3.0);
        for side in [Rect::from_min_size(rect.left_top(), vec2(grip, rect.height())), Rect::from_min_size(rect.right_top() - vec2(grip, 0.0), vec2(grip, rect.height()))] {
            inner.rect_filled(side, CornerRadius::same(2), Color32::from_white_alpha(70));
        }
    }
    let outline = if state.selected { Stroke::new(2.0, ACCENT) } else { Stroke::new(1.0, Color32::from_black_alpha(120)) };
    painter.with_clip_rect(g.tracks).rect_stroke(rect, CornerRadius::same(ROUND), outline, StrokeKind::Inside);
}

/// How many pixels of the clip are on screen, as a range measured from the clip's left edge.
fn visible_span(rect: Rect, visible: Rect) -> (f32, f32) {
    (visible.left() - rect.left(), visible.right() - rect.left())
}

fn film_strip(p: &Painter, look: &mut Look, clip: &Clip, rect: Rect, visible: Rect, alpha: f32, zoom: f32) {
    let Some(asset_id) = clip.asset_id else { return };
    let Some(strip) = look.media.get(asset_id).and_then(|v| v.filmstrip.as_ref()) else { return };
    let Some(textures) = look.strips.get(look.ctx, asset_id, strip) else { return };
    // each tile has the frame's own shape and is never stretched
    let tile_w = (rect.height() * textures.frame_width as f32 / textures.frame_height as f32).round().max(8.0);
    let pixels_per_source_second = f64::from(zoom) / clip.speed;
    let (from, to) = visible_span(rect, visible);
    let tint = Color32::WHITE.gamma_multiply(alpha);
    let mut tile = (from / tile_w).floor().max(0.0) as u32;
    while tile as f32 * tile_w < to {
        let index = filmstrip_index(textures.count, textures.step, clip.in_point, pixels_per_source_second, tile, tile_w);
        if let Some((texture, u0, u1)) = textures.frame(index) {
            let x = rect.left() + tile as f32 * tile_w;
            let target = Rect::from_min_size(pos2(x, rect.top()), vec2(tile_w, rect.height()));
            p.image(texture.id(), target, Rect::from_min_max(pos2(u0, 0.0), pos2(u1, 1.0)), tint);
        }
        tile += 1;
    }
    // a darker top so the name stays readable
    p.rect_filled(Rect::from_min_size(rect.min, vec2(rect.width(), 20.0)), 0.0, Color32::from_black_alpha((70.0 * alpha) as u8));
}

fn waveform(p: &Painter, look: &mut Look, clip: &Clip, rect: Rect, visible: Rect, alpha: f32, zoom: f32) {
    let Some(wave) = clip.asset_id.and_then(|id| look.media.get(id)).and_then(|v| v.waveform.as_ref()) else { return };
    let pixels_per_source_second = (f64::from(zoom) / clip.speed).max(1e-6);
    let (from, to) = visible_span(rect, visible);
    let middle = rect.center().y;
    let color = Color32::from_white_alpha((200.0 * alpha) as u8);
    let mut bars = Vec::new();
    let mut x = (from / WAVE_BAR).floor().max(0.0) * WAVE_BAR;
    while x < to {
        let start = clip.in_point + f64::from(x) / pixels_per_source_second;
        let end = clip.in_point + f64::from(x + WAVE_BAR) / pixels_per_source_second;
        let peak = waveform_peak(&wave.peaks, wave.per_second, start, end);
        // a gentle curve, so quiet sound is still visible next to loud sound
        let height = (peak.powf(0.6) * (rect.height() - 8.0)).max(1.0);
        bars.push(Shape::rect_filled(Rect::from_center_size(pos2(rect.left() + x + WAVE_BAR / 2.0, middle), vec2(WAVE_BAR - 0.5, height)), 0.0, color));
        x += WAVE_BAR;
    }
    p.extend(bars);
}

/// A picture shows itself repeated along the clip.
fn tiled_picture(p: &Painter, look: &mut Look, clip: &Clip, rect: Rect, visible: Rect, alpha: f32) {
    let Some(asset_id) = clip.asset_id else { return };
    let Some(asset) = look.project.asset(asset_id) else { return };
    if asset.kind != AssetKind::Image {
        return;
    }
    let Some(thumb) = look.media.get(asset_id).and_then(|v| v.thumbnail.as_ref()) else { return };
    let size = thumb.size_vec2();
    let tile_w = (rect.height() * size.x / size.y.max(1.0)).round().max(8.0);
    let (from, to) = visible_span(rect, visible);
    let tint = Color32::WHITE.gamma_multiply(alpha);
    let mut tile = (from / tile_w).floor().max(0.0) as u32;
    while (tile as f32 * tile_w) < to {
        let target = Rect::from_min_size(pos2(rect.left() + tile as f32 * tile_w, rect.top()), vec2(tile_w, rect.height()));
        p.image(thumb.id(), target, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        tile += 1;
    }
}

/// A small diamond for each keyframe at its moment (kept just inside the clip at its very ends).
fn keyframe_marks(p: &Painter, clip: &Clip, rect: Rect, zoom: f32) {
    let length = clip.duration();
    let width = rect.width();
    for k in clip.keyframes.iter().filter(|k| k.time >= 0.0 && k.time <= length) {
        let x = rect.left() + (k.time as f32 * zoom).clamp(9.0_f32.min(width / 2.0), (width - 9.0).max(9.0_f32.min(width / 2.0)));
        p.vline(x, rect.top()..=rect.bottom(), Stroke::new(1.0, Color32::from_white_alpha(60)));
        let c = pos2(x, rect.bottom() - 9.0);
        let diamond = vec![pos2(c.x, c.y - 5.0), pos2(c.x + 5.0, c.y), pos2(c.x, c.y + 5.0), pos2(c.x - 5.0, c.y)];
        p.add(Shape::convex_polygon(diamond, Color32::from_rgb(0xff, 0xd1, 0x66), Stroke::new(1.0, Color32::BLACK)));
    }
}

/// An outline where a dragged clip or dropped media would land.
pub fn ghost(painter: &Painter, g: &Geometry, rect: Rect) {
    let p = painter.with_clip_rect(g.tracks);
    p.rect_filled(rect, CornerRadius::same(ROUND), ACCENT.gamma_multiply(0.25));
    p.rect_stroke(rect, CornerRadius::same(ROUND), Stroke::new(2.0, ACCENT), StrokeKind::Inside);
}
