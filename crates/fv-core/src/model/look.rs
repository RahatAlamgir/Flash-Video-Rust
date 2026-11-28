//! How a picture looks: crop, enhance, background removal, AI cut-out, animation.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Edges cut away from a picture, each as a fraction of it (0 to 0.9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Picture clean-up for videos.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnhanceSettings {
    /// Picture noise removal: 0 off .. 3 strong.
    pub denoise: u8,
    /// 0 to 1
    pub sharpen: f64,
    /// -1 to 1 (0 = unchanged)
    pub brightness: f64,
    /// 0 to 2 (1 = unchanged)
    pub contrast: f64,
    /// 0 to 3 (1 = unchanged)
    pub saturation: f64,
    /// Make in-between frames when slowed down.
    pub smooth_slow: bool,
}

impl Default for EnhanceSettings {
    fn default() -> Self {
        Self { denoise: 0, sharpen: 0.0, brightness: 0.0, contrast: 1.0, saturation: 1.0, smooth_slow: false }
    }
}

/// Remove one colour (a green screen): pixels close to it become see-through.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChromaKey {
    pub enabled: bool,
    /// `#rrggbb`
    pub color: String,
    /// How far from the colour still counts, 0 to 1.
    pub similarity: f64,
    /// Soft edge, 0 to 1.
    pub softness: f64,
}

impl Default for ChromaKey {
    fn default() -> Self {
        Self { enabled: false, color: "#00ff00".into(), similarity: 0.3, softness: 0.1 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CutoutTarget {
    Person,
    Product,
}

/// An AI cut-out of a video or picture, once it has been made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cutout {
    pub id: u64,
    pub target: CutoutTarget,
    /// Source seconds the cut-out covers.
    pub from: f64,
    pub to: f64,
    /// Mask video (for video) or the transparent PNG (for a picture).
    pub path: PathBuf,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnimationKind {
    #[default]
    None,
    Fade,
    SlideLeft,
    SlideRight,
    SlideUp,
    SlideDown,
    Zoom,
    Pop,
}

/// How something appears ("in") and disappears ("out").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimationSettings {
    pub in_kind: AnimationKind,
    pub in_duration: f64,
    pub out_kind: AnimationKind,
    pub out_duration: f64,
}

impl Default for AnimationSettings {
    fn default() -> Self {
        Self { in_kind: AnimationKind::None, in_duration: 0.5, out_kind: AnimationKind::None, out_duration: 0.5 }
    }
}
