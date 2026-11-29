//! What the timeline remembers between frames: zoom, scrolling, and the drag in progress.

use super::layout::DEFAULT_ZOOM;
use super::strips::StripCache;
use super::geometry::Geometry;
use eframe::egui::{Pos2, Rect};
use fv_core::edit::trim::TrimEdge;
use fv_core::ids::ClipId;
use fv_core::model::clip::Clip;

/// What a right-click menu belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuTarget {
    #[default]
    None,
    Clip(ClipId),
    Empty,
}

/// What the mouse is doing right now.
#[derive(Clone, Debug, Default)]
pub enum Drag {
    #[default]
    None,
    /// Moving the red line (pressed on the ruler).
    Scrub,
    /// Moving a clip: nothing changes until it is dropped, a ghost shows where it will land.
    /// It only counts as a move once the mouse has gone a few pixels (before that it is a click).
    Move { id: ClipId, origin: Pos2, origin_time: f64, active: bool, start: Clip },
    /// Trimming one edge: the clip changes live, all of it is one undo step.
    Trim { id: ClipId, edge: TrimEdge, origin_time: f64, start: Clip },
    /// Dragging the scrollbar thumb.
    Scrollbar { origin_x: f32, scroll_at_start: f32 },
}

pub struct TimelineView {
    /// Pixels per second.
    pub zoom: f32,
    /// How far the timeline is scrolled sideways / down, in pixels.
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub drag: Drag,
    /// What the right-click menu that is open was opened on.
    pub menu: MenuTarget,
    pub strips: StripCache,
    /// Where a media card being dragged over the tracks would land (set and used within one frame).
    pub drop_ghost: Option<Rect>,
    /// The layout of the last frame (tests and the preview use it to find things on screen).
    pub last: Option<Geometry>,
}

impl Default for TimelineView {
    fn default() -> Self {
        Self { zoom: DEFAULT_ZOOM, scroll_x: 0.0, scroll_y: 0.0, drag: Drag::None, menu: MenuTarget::None, strips: StripCache::default(), drop_ghost: None, last: None }
    }
}
