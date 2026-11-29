//! Where things are on screen: the timeline's rectangles and the way between time and pixels.

use super::layout::*;
use eframe::egui::{Rect, pos2, vec2};
use fv_core::model::clip::Clip;

/// A clip is drawn a little smaller than its row so neighbouring rows don't touch.
const CLIP_PAD: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    /// Everything the timeline owns (below its header).
    pub body: Rect,
    /// The strip with the time marks.
    pub ruler: Rect,
    /// Where the clips are (scrolled).
    pub tracks: Rect,
    /// The column with track names.
    pub labels: Rect,
    pub scrollbar: Rect,
    pub zoom: f32,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub track_count: u32,
}

impl Geometry {
    pub fn new(body: Rect, zoom: f32, scroll_x: f32, scroll_y: f32, track_count: u32) -> Self {
        let left = body.left() + LABEL_WIDTH;
        let ruler = Rect::from_min_max(pos2(left, body.top()), pos2(body.right(), body.top() + RULER_HEIGHT));
        let scrollbar = Rect::from_min_max(pos2(left, body.bottom() - SCROLLBAR_HEIGHT), body.right_bottom());
        let tracks = Rect::from_min_max(ruler.left_bottom(), pos2(body.right(), scrollbar.top()));
        let labels = Rect::from_min_max(pos2(body.left(), tracks.top()), pos2(left, tracks.bottom()));
        Self { body, ruler, tracks, labels, scrollbar, zoom, scroll_x, scroll_y, track_count }
    }

    /// Width of the part where the timeline shows time.
    pub fn visible_width(&self) -> f32 {
        self.tracks.width()
    }

    /// Height of all track rows together.
    pub fn rows_height(&self) -> f32 {
        self.track_count as f32 * TRACK_HEIGHT
    }

    pub fn max_scroll_y(&self) -> f32 {
        (self.rows_height() - self.tracks.height()).max(0.0)
    }

    pub fn x_of(&self, t: f64) -> f32 {
        self.tracks.left() + t as f32 * self.zoom - self.scroll_x
    }

    pub fn time_at(&self, x: f32) -> f64 {
        f64::from((x - self.tracks.left() + self.scroll_x) / self.zoom)
    }

    /// Top of a track's row on screen.
    pub fn row_top(&self, track: u32) -> f32 {
        self.tracks.top() + track_top(track, self.track_count) - self.scroll_y
    }

    pub fn track_at(&self, y: f32) -> u32 {
        track_at(y - self.tracks.top() + self.scroll_y, self.track_count)
    }

    /// The box a clip (or something placed like one) is drawn in.
    pub fn box_for(&self, track: u32, start: f64, duration: f64) -> Rect {
        let left = self.x_of(start);
        let width = (duration as f32 * self.zoom).max(2.0);
        let top = self.row_top(track) + CLIP_PAD;
        Rect::from_min_size(pos2(left, top), vec2(width, TRACK_HEIGHT - 2.0 * CLIP_PAD))
    }

    pub fn clip_rect(&self, clip: &Clip) -> Rect {
        self.box_for(clip.track, clip.start, clip.duration())
    }

    /// The first and last moment on screen.
    pub fn visible_times(&self) -> (f64, f64) {
        (self.time_at(self.tracks.left()), self.time_at(self.tracks.right()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geo(scroll_x: f32) -> Geometry {
        Geometry::new(Rect::from_min_size(pos2(10.0, 100.0), vec2(800.0, 300.0)), 50.0, scroll_x, 0.0, 3)
    }

    #[test]
    fn time_and_pixels_are_inverse() {
        let g = geo(120.0);
        for t in [0.0, 1.5, 33.0] {
            assert!((g.time_at(g.x_of(t)) - t).abs() < 1e-4);
        }
        assert_eq!(g.x_of(0.0), 10.0 + LABEL_WIDTH - 120.0);
    }

    #[test]
    fn regions_do_not_overlap() {
        let g = geo(0.0);
        assert_eq!(g.ruler.bottom(), g.tracks.top());
        assert_eq!(g.tracks.bottom(), g.scrollbar.top());
        assert_eq!(g.labels.right(), g.tracks.left());
        assert_eq!(g.tracks.right(), g.body.right());
    }

    #[test]
    fn rows_match_the_track_numbering() {
        let g = geo(0.0);
        let top_track_row = g.row_top(2);
        assert_eq!(top_track_row, g.tracks.top());
        let y_in_track_0 = g.row_top(0) + 10.0;
        assert_eq!(g.track_at(y_in_track_0), 0);
        assert_eq!(g.track_at(g.tracks.top() + 1.0), 2);
    }

    #[test]
    fn vertical_scroll_moves_rows_and_hit_testing_together() {
        let mut g = geo(0.0);
        g.scroll_y = 30.0;
        assert_eq!(g.row_top(2), g.tracks.top() - 30.0);
        assert_eq!(g.track_at(g.row_top(1) + 5.0), 1);
    }

    #[test]
    fn clip_box_has_width_of_its_length() {
        let g = geo(0.0);
        let r = g.box_for(0, 2.0, 4.0);
        assert!((r.width() - 200.0).abs() < 1e-4);
        assert!((r.left() - g.x_of(2.0)).abs() < 1e-4);
        assert!(r.height() < TRACK_HEIGHT);
    }
}
