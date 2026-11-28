//! A file the user imported into the media library.

use crate::ids::AssetId;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetKind {
    Video,
    Image,
    Audio,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MediaAsset {
    pub id: AssetId,
    pub kind: AssetKind,
    /// Does the file have a sound track? (Always false for pictures, true for sound files.)
    pub has_audio: bool,
    pub name: String,
    pub path: PathBuf,
    /// Frames per second of a video (0 when unknown).
    pub fps: f64,
    /// Length in seconds. Pictures have no real length.
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    /// File size in bytes.
    pub size: u64,
}
