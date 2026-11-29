//! The project: everything that is saved, undone and exported. No UI types in here.

use super::asset::{AssetKind, MediaAsset};
use super::canvas::{Canvas, FALLBACK_CANVAS, make_even};
use super::clip::{Clip, ClipKind};
use crate::ids::{AssetId, ClipId};
use serde::{Deserialize, Serialize};

/// A new project starts with this many tracks.
pub const DEFAULT_TRACKS: u32 = 3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub assets: Vec<MediaAsset>,
    pub clips: Vec<Clip>,
    /// The canvas the user chose, or None to follow the first video clip.
    pub canvas: Option<Canvas>,
    pub track_count: u32,
    next_id: u64,
}

impl Default for Project {
    fn default() -> Self {
        Self { assets: Vec::new(), clips: Vec::new(), canvas: None, track_count: DEFAULT_TRACKS, next_id: 1 }
    }
}

impl Project {
    pub fn new_clip_id(&mut self) -> ClipId {
        self.next_id += 1;
        ClipId(self.next_id - 1)
    }

    pub fn new_asset_id(&mut self) -> AssetId {
        self.next_id += 1;
        AssetId(self.next_id - 1)
    }

    pub fn asset(&self, id: AssetId) -> Option<&MediaAsset> {
        self.assets.iter().find(|a| a.id == id)
    }

    pub fn clip(&self, id: ClipId) -> Option<&Clip> {
        self.clips.iter().find(|c| c.id == id)
    }

    pub fn clip_mut(&mut self, id: ClipId) -> Option<&mut Clip> {
        self.clips.iter_mut().find(|c| c.id == id)
    }

    /// Where the last clip ends.
    pub fn total_duration(&self) -> f64 {
        self.clips.iter().map(Clip::end).fold(0.0, f64::max)
    }

    /// The canvas size: what the user chose, or the first video clip's size, or Full HD.
    pub fn canvas_size(&self) -> Canvas {
        if let Some(c) = self.canvas {
            return c;
        }
        let first = self
            .clips
            .iter()
            .filter(|c| c.kind == ClipKind::Video)
            .min_by(|a, b| a.track.cmp(&b.track).then(a.start.total_cmp(&b.start)));
        first
            .and_then(|c| c.asset_id)
            .and_then(|id| self.asset(id))
            .filter(|a| a.kind == AssetKind::Video && a.width > 0 && a.height > 0)
            .map_or(FALLBACK_CANVAS, |a| Canvas { width: make_even(a.width), height: make_even(a.height) })
    }

    /// Width divided by height of the canvas.
    pub fn frame_aspect(&self) -> f64 {
        let c = self.canvas_size();
        f64::from(c.width) / f64::from(c.height)
    }

    /// The canvas shape at a standard quality, named by its SHORT side
    /// (1080 gives 1920x1080 for landscape and 1080x1920 for vertical).
    pub fn frame_size_for_short_side(&self, short: u32) -> Canvas {
        let aspect = self.frame_aspect();
        if aspect >= 1.0 {
            Canvas { width: make_even((f64::from(short) * aspect).round() as u32), height: make_even(short) }
        } else {
            Canvas { width: make_even(short), height: make_even((f64::from(short) / aspect).round() as u32) }
        }
    }
}
