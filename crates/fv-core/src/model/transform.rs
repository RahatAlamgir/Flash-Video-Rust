//! Where a video's picture sits in the frame and how it looks.

use super::look::{AnimationSettings, ChromaKey, Crop, Cutout, EnhanceSettings};
use super::style::EffectsStyle;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoTransform {
    /// Centre of the picture as a fraction of the frame (0.5 = middle).
    pub x: f64,
    pub y: f64,
    /// 1 = fits the frame; 0.5 = half that size; 2 = twice.
    pub scale: f64,
    pub opacity: f64,
    /// Degrees clockwise.
    pub rotation: f64,
    pub crop: Crop,
    pub animation: AnimationSettings,
    pub effects: EffectsStyle,
    pub enhance: EnhanceSettings,
    pub chroma: ChromaKey,
    pub cutout: Option<Cutout>,
}

impl Default for VideoTransform {
    /// A video starts centred and fitted to the frame.
    fn default() -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            scale: 1.0,
            opacity: 1.0,
            rotation: 0.0,
            crop: Crop::default(),
            animation: AnimationSettings::default(),
            effects: EffectsStyle::default(),
            enhance: EnhanceSettings::default(),
            chroma: ChromaKey::default(),
            cutout: None,
        }
    }
}
