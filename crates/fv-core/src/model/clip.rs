//! A piece of an asset placed on the timeline.

use super::audio::AudioSettings;
use super::keyframe::Keyframe;
use super::overlay::OverlayProps;
use super::transform::VideoTransform;
use crate::ids::{AssetId, ClipId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClipKind {
    Video,
    Text,
    Image,
    /// A sound (a sound file, or the sound detached from a video).
    Audio,
    Shape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub kind: ClipKind,
    /// The file. Text and shape clips have none.
    pub asset_id: Option<AssetId>,
    /// Text, picture and shape clips.
    pub overlay: Option<OverlayProps>,
    /// Video clips.
    pub transform: Option<VideoTransform>,
    /// The video's sound was detached into its own clip, so the video itself is silent.
    pub audio_detached: bool,
    /// 0 is the bottom track; higher tracks play on top.
    pub track: u32,
    /// Where the clip begins on the timeline, seconds.
    pub start: f64,
    /// Used part of the source, seconds.
    pub in_point: f64,
    pub out_point: f64,
    pub speed: f64,
    /// 0 to 1
    pub volume: f64,
    pub audio: AudioSettings,
    pub keyframes: Vec<Keyframe>,
}

impl Clip {
    /// A clip with neutral settings; callers fill in what differs.
    pub fn new(id: ClipId, kind: ClipKind, asset_id: Option<AssetId>) -> Self {
        Self {
            id,
            kind,
            asset_id,
            overlay: None,
            transform: None,
            audio_detached: false,
            track: 0,
            start: 0.0,
            in_point: 0.0,
            out_point: 0.0,
            speed: 1.0,
            volume: 1.0,
            audio: AudioSettings::default(),
            keyframes: Vec::new(),
        }
    }

    /// How long the clip lasts on the timeline (speed changes it).
    pub fn duration(&self) -> f64 {
        (self.out_point - self.in_point) / self.speed
    }

    pub fn end(&self) -> f64 {
        self.start + self.duration()
    }
}
