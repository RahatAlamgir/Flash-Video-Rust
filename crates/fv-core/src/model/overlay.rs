//! Position, size and look of a text, picture or shape laid over the video.

use super::asset::MediaAsset;
use super::look::{AnimationSettings, ChromaKey, Crop, Cutout};
use super::style::{EffectsStyle, ShapeStyle, TextStyle};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OverlayProps {
    /// Centre as a fraction of the frame.
    pub x: f64,
    pub y: f64,
    /// Width as a fraction of the frame width (for text: the width it wraps at).
    pub width: f64,
    /// Picture's own shape (width / height). 0 for text.
    pub aspect: f64,
    pub opacity: f64,
    pub rotation: f64,
    pub crop: Crop,
    pub animation: AnimationSettings,
    pub text: Option<TextStyle>,
    pub shape: Option<ShapeStyle>,
    pub effects: EffectsStyle,
    pub chroma: ChromaKey,
    pub cutout: Option<Cutout>,
}

impl OverlayProps {
    fn base(width: f64, aspect: f64) -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            width,
            aspect,
            opacity: 1.0,
            rotation: 0.0,
            crop: Crop::default(),
            animation: AnimationSettings::default(),
            text: None,
            shape: None,
            effects: EffectsStyle::default(),
            chroma: ChromaKey::default(),
            cutout: None,
        }
    }

    /// New text, in the middle, 60% of the frame wide.
    pub fn new_text() -> Self {
        Self { text: Some(TextStyle::default()), ..Self::base(0.6, 0.0) }
    }

    /// A picture starts at half the frame width, keeping its own shape.
    pub fn new_image(asset: &MediaAsset) -> Self {
        Self::base(0.5, f64::from(asset.width) / f64::from(asset.height.max(1)))
    }

    /// A blue rectangle, a third of the frame wide, with no border.
    pub fn new_shape() -> Self {
        Self { shape: Some(ShapeStyle::default()), ..Self::base(0.3, 1.5) }
    }
}
