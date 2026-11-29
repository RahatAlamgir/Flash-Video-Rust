//! What the preview remembers between frames: how the canvas is zoomed and moved, and the drag in progress.

use super::object::Handle;
use eframe::egui::{Pos2, Rect, Vec2};
use fv_core::ids::ClipId;
use fv_core::model::canvas::Canvas;

/// The handles on the canvas's own edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasHandle {
    East,
    South,
    SouthEast,
}

/// What an object looked like when the mouse was pressed on it. Drags are measured from this.
#[derive(Clone, Debug)]
pub struct Start {
    /// Size as the clip is at this moment (keyframes included).
    pub motion_scale: f64,
    /// The clip's own setting: a video's scale.
    pub base_scale: f64,
    /// A picture's, shape's or text's width, and text's font size.
    pub width: f64,
    pub font_size: f64,
    /// Has keyframes: changes go into the keyframe at the playhead.
    pub keyed: bool,
    pub is_text: bool,
    pub is_video: bool,
    /// Where its middle was on screen.
    pub center: Pos2,
    pub rotation_degrees: f32,
    pub playhead: f64,
}

#[derive(Clone, Debug, Default)]
pub enum Drag {
    #[default]
    None,
    Pan { origin: Pos2, pan_at_start: Vec2 },
    Object { id: ClipId, handle: Handle, origin: Pos2, start: Start, moved: bool, last_degrees: f32 },
    Canvas { handle: CanvasHandle, origin: Pos2, start: Canvas, screen_per_pixel: f32 },
}

/// What a right-click menu belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Menu {
    #[default]
    None,
    Object(ClipId),
}

pub struct PreviewView {
    /// 1 = the canvas fits the window.
    pub zoom: f32,
    pub pan: Vec2,
    pub drag: Drag,
    pub menu: Menu,
    /// Guide lines while an object is moved: where (0, 0.5 or 1 of the frame) across and down.
    pub guide_x: Option<f32>,
    pub guide_y: Option<f32>,
    /// The Canvas size menu in the top bar is open.
    pub canvas_menu_open: bool,
    /// Where the canvas and the whole preview area were on screen last frame (tests use them to find things).
    pub last_frame: Option<Rect>,
    pub last_area: Option<Rect>,
}

impl Default for PreviewView {
    fn default() -> Self {
        Self { zoom: 1.0, pan: Vec2::ZERO, drag: Drag::None, menu: Menu::None, guide_x: None, guide_y: None, canvas_menu_open: false, last_frame: None, last_area: None }
    }
}
