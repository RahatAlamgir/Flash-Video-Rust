//! Keyframes: a clip at different moments.

use super::look::Crop;
use serde::{Deserialize, Serialize};

/// Everything a keyframe can hold about a clip at one moment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Motion {
    /// Centre as a fraction of the frame.
    pub x: f64,
    pub y: f64,
    /// Size multiplier on top of the object's own size.
    pub scale: f64,
    pub rotation: f64,
    pub opacity: f64,
    /// 0 to 1 (videos and sounds).
    pub volume: f64,
    pub crop: Crop,
    /// Strength of shadow and glow, 0 to 1.
    pub shadow_opacity: f64,
    pub glow_opacity: f64,
    /// Clean-up of a video's picture: sharpness 0..1, brightness -1..1, contrast 0..2, colour 0..3.
    pub sharpen: f64,
    pub brightness: f64,
    pub contrast: f64,
    pub saturation: f64,
}

/// One moment of a clip. `time` is seconds after the clip's start (timeline seconds, so speed does not change it).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    pub time: f64,
    pub motion: Motion,
}
