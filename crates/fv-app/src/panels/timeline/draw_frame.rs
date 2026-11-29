//! The timeline's background: ruler, track rows, track names, red playhead line and scrollbar.

use super::geometry::Geometry;
use super::layout::*;
use super::names::PLAYHEAD_COLOR;
use crate::theme::colors::*;
use eframe::egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

pub fn background(painter: &Painter, g: &Geometry) {
    painter.rect_filled(g.body, 0.0, BG_1);
    // track rows, top track first
    let rows = painter.with_clip_rect(g.tracks);
    for track in 0..g.track_count {
        let top = g.row_top(track);
        let row = Rect::from_min_max(pos2(g.tracks.left(), top), pos2(g.tracks.right(), top + TRACK_HEIGHT));
        rows.rect_filled(row, 0.0, if track % 2 == 0 { BG_1 } else { BG_2.gamma_multiply(0.55) });
        rows.hline(row.x_range(), row.bottom(), Stroke::new(1.0, BORDER));
    }
    // names
    painter.rect_filled(g.labels, 0.0, BG_2);
    let names = painter.with_clip_rect(g.labels);
    for track in 0..g.track_count {
        let top = g.row_top(track);
        names.text(pos2(g.labels.center().x, top + TRACK_HEIGHT / 2.0), Align2::CENTER_CENTER, format!("T{}", track + 1), FontId::proportional(12.0), TEXT_DIM);
        names.hline(g.labels.x_range(), top + TRACK_HEIGHT, Stroke::new(1.0, BORDER));
    }
    painter.vline(g.labels.right(), g.tracks.y_range(), Stroke::new(1.0, BORDER));
    painter.rect_filled(Rect::from_min_max(g.body.left_top(), pos2(g.ruler.left(), g.ruler.bottom())), 0.0, BG_2);
}

pub fn ruler(painter: &Painter, g: &Geometry) {
    let p = painter.with_clip_rect(g.ruler);
    p.rect_filled(g.ruler, 0.0, BG_2);
    p.hline(g.ruler.x_range(), g.ruler.bottom() - 0.5, Stroke::new(1.0, BORDER));

    let step = ruler_step(g.zoom);
    let minor = step / 5.0;
    let (first, last) = g.visible_times();
    let from = (first / minor).floor().max(0.0) as i64;
    let to = (last / minor).ceil() as i64;
    for i in from..=to {
        let t = i as f64 * minor;
        let x = g.x_of(t);
        let major = i % 5 == 0;
        let height = if major { 12.0 } else { 6.0 };
        p.vline(x, (g.ruler.bottom() - height)..=g.ruler.bottom(), Stroke::new(1.0, if major { TEXT_FAINT } else { BORDER }));
        if major {
            p.text(pos2(x + 4.0, g.ruler.top() + 3.0), Align2::LEFT_TOP, ruler_label(t), FontId::proportional(11.0), TEXT_DIM);
        }
    }
}

/// The red line down all rows and its handle in the ruler.
pub fn playhead(painter: &Painter, g: &Geometry, t: f64) {
    let x = g.x_of(t);
    let area = g.ruler.union(g.tracks);
    if x < area.left() - 8.0 || x > area.right() + 8.0 {
        return;
    }
    let p = painter.with_clip_rect(area.expand2(vec2(8.0, 0.0)));
    p.vline(x, g.ruler.top()..=g.tracks.bottom(), Stroke::new(1.5, PLAYHEAD_COLOR));
    let top = g.ruler.top() + 1.0;
    let head: Vec<Pos2> = vec![pos2(x - 6.0, top), pos2(x + 6.0, top), pos2(x + 6.0, top + 9.0), pos2(x, top + 15.0), pos2(x - 6.0, top + 9.0)];
    p.add(Shape::convex_polygon(head, PLAYHEAD_COLOR, Stroke::NONE));
}

/// The draggable part of the scrollbar (None when everything fits).
pub fn thumb_rect(g: &Geometry, content: f32) -> Option<Rect> {
    let visible = g.visible_width();
    if content <= visible + 0.5 {
        return None;
    }
    let thumb_w = (g.scrollbar.width() * visible / content).max(24.0);
    let travel = g.scrollbar.width() - thumb_w;
    let at = g.scrollbar.left() + travel * (g.scroll_x / (content - visible)).clamp(0.0, 1.0);
    Some(Rect::from_min_size(pos2(at, g.scrollbar.top() + 2.0), vec2(thumb_w, g.scrollbar.height() - 4.0)))
}

/// A thin bar under the tracks: drag it to scroll sideways.
pub fn scrollbar(painter: &Painter, g: &Geometry, content: f32) {
    painter.rect_filled(g.scrollbar, 0.0, BG_0);
    if let Some(thumb) = thumb_rect(g, content) {
        painter.rect_filled(thumb, CornerRadius::same(3), Color32::from_gray(0x50));
    }
}

/// The scroll position for a thumb dragged by `dx` pixels from where it was at `scroll_at_start`.
pub fn scroll_for_thumb_drag(g: &Geometry, content: f32, scroll_at_start: f32, dx: f32) -> f32 {
    let visible = g.visible_width();
    let thumb_w = (g.scrollbar.width() * visible / content).max(24.0);
    let travel = (g.scrollbar.width() - thumb_w).max(1.0);
    scroll_at_start + dx * (content - visible) / travel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_the_thumb_all_the_way_scrolls_to_the_end() {
        let g = Geometry::new(Rect::from_min_size(pos2(0.0, 0.0), vec2(1056.0, 300.0)), 50.0, 0.0, 0.0, 2);
        let content = 4000.0;
        let visible = g.visible_width();
        let thumb_w = (g.scrollbar.width() * visible / content).max(24.0);
        let travel = g.scrollbar.width() - thumb_w;
        let end = scroll_for_thumb_drag(&g, content, 0.0, travel);
        assert!((end - (content - visible)).abs() < 0.5, "{end}");
    }
}
