//! Putting things on the timeline: media, text, shapes, pictures.

use crate::ids::{AssetId, ClipId};
use crate::model::asset::{AssetKind, MediaAsset};
use crate::model::clip::{Clip, ClipKind};
use crate::model::overlay::OverlayProps;
use crate::model::project::Project;
use crate::model::transform::VideoTransform;
use crate::timeline::math::{DEFAULT_OVERLAY_SECONDS, MAX_TRACKS, clips_on_track, is_range_free};
use crate::timeline::placement::resolve_placement;

/// Where the user dropped something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub track: u32,
    pub start: f64,
    /// Seconds within which the clip sticks to neighbouring edges (0 = no sticking).
    pub snap: f64,
}

/// Extra points clips stick to besides other clips: the playhead.
pub fn snap_targets(snap: f64, playhead: f64) -> Vec<f64> {
    if snap > 0.0 { vec![playhead] } else { Vec::new() }
}

/// Where a new overlay goes when the user didn't choose: at `start`, on the highest track that is free there.
/// If every track is busy, a new track is added.
fn choose_spot(p: &mut Project, start: f64, duration: f64) -> (u32, f64) {
    for track in (0..p.track_count).rev() {
        if is_range_free(&p.clips, track, start, duration, None) {
            return (track, start);
        }
    }
    if p.track_count < MAX_TRACKS {
        p.track_count += 1;
        return (p.track_count - 1, start);
    }
    let top = p.track_count - 1;
    (top, resolve_placement(&p.clips, top, start, duration, None, 0.0, &[]))
}

fn push_overlay_clip(p: &mut Project, kind: ClipKind, asset: Option<AssetId>, overlay: OverlayProps, track: u32, start: f64) -> ClipId {
    let id = p.new_clip_id();
    let mut clip = Clip::new(id, kind, asset);
    clip.overlay = Some(overlay);
    clip.track = track;
    clip.start = start;
    clip.out_point = DEFAULT_OVERLAY_SECONDS;
    p.clips.push(clip);
    id
}

/// A new piece of text, in the middle of the frame, at the playhead.
pub fn add_text_clip(p: &mut Project, playhead: f64) -> ClipId {
    let (track, start) = choose_spot(p, playhead, DEFAULT_OVERLAY_SECONDS);
    push_overlay_clip(p, ClipKind::Text, None, OverlayProps::new_text(), track, start)
}

/// A new shape, in the middle of the frame, at the playhead.
pub fn add_shape_clip(p: &mut Project, playhead: f64) -> ClipId {
    let (track, start) = choose_spot(p, playhead, DEFAULT_OVERLAY_SECONDS);
    push_overlay_clip(p, ClipKind::Shape, None, OverlayProps::new_shape(), track, start)
}

/// Put a picture from the media library on the timeline.
pub fn add_image_clip(p: &mut Project, asset: &MediaAsset, placement: Option<Placement>, playhead: f64) -> ClipId {
    let overlay = OverlayProps::new_image(asset);
    let (track, start) = match placement {
        Some(pl) => {
            let track = pl.track.min(p.track_count - 1);
            let edges = snap_targets(pl.snap, playhead);
            (track, resolve_placement(&p.clips, track, pl.start, DEFAULT_OVERLAY_SECONDS, None, pl.snap, &edges))
        }
        None => choose_spot(p, playhead, DEFAULT_OVERLAY_SECONDS),
    };
    push_overlay_clip(p, ClipKind::Image, Some(asset.id), overlay, track, start)
}

/// Put an asset on the timeline. Without a placement, a video or sound goes at the end of the bottom track.
pub fn add_clip_from_asset(p: &mut Project, asset_id: AssetId, placement: Option<Placement>, playhead: f64) -> Option<ClipId> {
    let asset = p.asset(asset_id)?.clone();
    // Pictures become overlay clips with their own sizing, not video clips.
    if asset.kind == AssetKind::Image {
        return Some(add_image_clip(p, &asset, placement, playhead));
    }

    let track = placement.map_or(0, |pl| pl.track.min(p.track_count - 1));
    let desired = placement.map_or_else(
        || clips_on_track(&p.clips, 0, None).iter().map(|c| c.end()).fold(0.0, f64::max),
        |pl| pl.start,
    );
    let snap = placement.map_or(0.0, |pl| pl.snap);
    let start = resolve_placement(&p.clips, track, desired, asset.duration, None, snap, &snap_targets(snap, playhead));

    // A sound file becomes a sound clip: no picture, so no position or look.
    let is_sound = asset.kind == AssetKind::Audio;
    let id = p.new_clip_id();
    let mut clip = Clip::new(id, if is_sound { ClipKind::Audio } else { ClipKind::Video }, Some(asset_id));
    if !is_sound {
        clip.transform = Some(VideoTransform::default());
    }
    clip.track = track;
    clip.start = start;
    clip.out_point = asset.duration;
    p.clips.push(clip);
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn video_goes_to_end_of_bottom_track_by_default() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let c1 = add_clip_from_asset(&mut p, a, None, 0.0).unwrap();
        let c2 = add_clip_from_asset(&mut p, a, None, 0.0).unwrap();
        assert_eq!(p.clip(c1).unwrap().start, 0.0);
        assert_eq!(p.clip(c2).unwrap().start, 10.0);
        assert_eq!(p.clip(c2).unwrap().out_point, 10.0);
        assert!(p.clip(c2).unwrap().transform.is_some());
    }

    #[test]
    fn sound_has_no_picture_settings() {
        let mut p = Project::default();
        let a = add_test_asset(&mut p, AssetKind::Audio, 30.0, 0, 0, true);
        let c = add_clip_from_asset(&mut p, a, None, 0.0).unwrap();
        assert_eq!(p.clip(c).unwrap().kind, ClipKind::Audio);
        assert!(p.clip(c).unwrap().transform.is_none());
    }

    #[test]
    fn picture_becomes_overlay_with_its_shape() {
        let mut p = Project::default();
        let a = add_test_asset(&mut p, AssetKind::Image, 3600.0, 800, 400, false);
        let c = add_clip_from_asset(&mut p, a, None, 2.0).unwrap();
        let clip = p.clip(c).unwrap();
        assert_eq!(clip.kind, ClipKind::Image);
        assert_eq!(clip.overlay.as_ref().unwrap().aspect, 2.0);
        assert_eq!((clip.start, clip.duration()), (2.0, 5.0));
        assert_eq!(clip.track, 2, "overlays go to the highest free track");
    }

    #[test]
    fn text_adds_a_track_when_all_are_busy() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        put_on_timeline(&mut p, a, 0, 0.0);
        put_on_timeline(&mut p, a, 1, 0.0);
        put_on_timeline(&mut p, a, 2, 0.0);
        let t = add_text_clip(&mut p, 1.0);
        assert_eq!(p.track_count, 4);
        assert_eq!(p.clip(t).unwrap().track, 3);
    }

    #[test]
    fn dropped_clip_never_overlaps() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        put_on_timeline(&mut p, a, 0, 0.0);
        let c = put_on_timeline(&mut p, a, 0, 3.0);
        assert_eq!(p.clip(c).unwrap().start, 10.0);
    }
}
