//! Helpers for tests only.

use crate::ids::{AssetId, ClipId};
use crate::model::asset::{AssetKind, MediaAsset};
use crate::model::project::Project;

/// Add an asset to the project and return its id.
pub fn add_test_asset(p: &mut Project, kind: AssetKind, duration: f64, width: u32, height: u32, has_audio: bool) -> AssetId {
    let id = p.new_asset_id();
    p.assets.push(MediaAsset {
        id,
        kind,
        has_audio,
        name: format!("asset{}", id.0),
        path: format!("C:/media/asset{}", id.0).into(),
        fps: 30.0,
        duration,
        width,
        height,
        size: 1000,
    });
    id
}

/// A 1920x1080 video with sound.
pub fn add_test_video(p: &mut Project, duration: f64) -> AssetId {
    add_test_asset(p, AssetKind::Video, duration, 1920, 1080, true)
}

/// Put an asset on the timeline and return the clip's id.
pub fn put_on_timeline(p: &mut Project, asset: AssetId, track: u32, start: f64) -> ClipId {
    use crate::edit::add::{Placement, add_clip_from_asset};
    add_clip_from_asset(p, asset, Some(Placement { track, start, snap: 0.0 }), 0.0).expect("clip added")
}
