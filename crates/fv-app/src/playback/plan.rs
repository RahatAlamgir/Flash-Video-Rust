//! Deciding what must be playing at a moment. Pure functions of the project, so they can be tested.

use fv_core::model::asset::AssetKind;
use fv_core::model::clip::{Clip, ClipKind};
use fv_core::model::project::Project;
use fv_core::motion::audio_gain::fade_gain;
use fv_core::motion::keyframes::motion_at;

/// Start decoding a video clip this many seconds before it begins, so it is ready on time.
pub const VIDEO_PRELOAD: f64 = 1.0;
/// Start a clip's sound this many seconds before it begins.
pub const AUDIO_LOOKAHEAD: f64 = 1.5;

/// Does this clip play sound?
pub fn has_sound(project: &Project, clip: &Clip) -> bool {
    let Some(asset) = clip.asset_id.and_then(|id| project.asset(id)) else { return false };
    match clip.kind {
        ClipKind::Video => asset.kind == AssetKind::Video && asset.has_audio && !clip.audio_detached,
        ClipKind::Audio => asset.kind == AssetKind::Audio || asset.has_audio,
        _ => false,
    }
}

/// Video clips to keep decoding at time `t`, bottom track first. Includes clips that start soon.
pub fn video_clips(project: &Project, t: f64, preload: f64) -> Vec<&Clip> {
    let mut list: Vec<&Clip> = project
        .clips
        .iter()
        .filter(|c| c.kind == ClipKind::Video)
        .filter(|c| c.asset_id.and_then(|id| project.asset(id)).is_some_and(|a| a.kind == AssetKind::Video))
        .filter(|c| t >= c.start - preload && t < c.end())
        .collect();
    list.sort_by(|a, b| a.track.cmp(&b.track).then(a.start.total_cmp(&b.start)));
    list
}

/// Clips whose sound should be running (or about to) at time `t`.
pub fn sound_clips(project: &Project, t: f64, lookahead: f64) -> Vec<&Clip> {
    project.clips.iter().filter(|c| has_sound(project, c) && t >= c.start - lookahead && t < c.end()).collect()
}

/// How loud a clip should be at timeline time `t`: its volume (or keyframed volume) and its fades.
pub fn clip_gain(clip: &Clip, t: f64) -> f32 {
    let local = (t - clip.start).clamp(0.0, clip.duration());
    let volume = motion_at(clip, local).volume;
    (volume * fade_gain(&clip.audio, local, clip.duration())).clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use fv_core::edit::add::{Placement, add_clip_from_asset, add_text_clip};
    use fv_core::edit::detach_audio::detach_audio;
    use fv_core::ids::AssetId;
    use fv_core::model::asset::MediaAsset;

    fn asset(p: &mut Project, kind: AssetKind, has_audio: bool) -> AssetId {
        let id = p.new_asset_id();
        p.assets.push(MediaAsset {
            id,
            kind,
            has_audio,
            name: "a".into(),
            path: "C:/a".into(),
            fps: 25.0,
            duration: 10.0,
            width: 1920,
            height: 1080,
            size: 1,
        });
        id
    }

    fn put(p: &mut Project, a: AssetId, track: u32, start: f64) -> fv_core::ids::ClipId {
        add_clip_from_asset(p, a, Some(Placement { track, start, snap: 0.0 }), 0.0).unwrap()
    }

    #[test]
    fn video_clips_include_the_ones_about_to_start_bottom_first() {
        let mut p = Project::default();
        let v = asset(&mut p, AssetKind::Video, true);
        let top = put(&mut p, v, 1, 0.0);
        let bottom = put(&mut p, v, 0, 0.0);
        let later = put(&mut p, v, 0, 10.5);
        let ids = |t: f64, pre: f64| video_clips(&p, t, pre).iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(ids(5.0, 1.0), vec![bottom, top], "lower tracks first");
        assert_eq!(ids(9.8, 1.0), vec![bottom, later, top], "`later` starts in 0.7 s: decoding begins early");
        assert_eq!(ids(9.8, 0.0), vec![bottom, top]);
        assert!(ids(30.0, 1.0).is_empty());
    }

    #[test]
    fn text_and_pictures_are_not_video() {
        let mut p = Project::default();
        add_text_clip(&mut p, 0.0);
        let img = asset(&mut p, AssetKind::Image, false);
        put(&mut p, img, 0, 0.0);
        assert!(video_clips(&p, 1.0, 1.0).is_empty());
        assert!(sound_clips(&p, 1.0, 1.0).is_empty());
    }

    #[test]
    fn a_video_with_detached_sound_is_silent_and_the_sound_clip_plays() {
        let mut p = Project::default();
        let v = asset(&mut p, AssetKind::Video, true);
        let video = put(&mut p, v, 0, 0.0);
        assert_eq!(sound_clips(&p, 1.0, 0.0).len(), 1);
        let sound = detach_audio(&mut p, video).unwrap();
        let ids: Vec<_> = sound_clips(&p, 1.0, 0.0).iter().map(|c| c.id).collect();
        assert_eq!(ids, vec![sound]);
        let silent = asset(&mut p, AssetKind::Video, false);
        let clip = put(&mut p, silent, 1, 0.0);
        assert!(!has_sound(&p, p.clip(clip).unwrap()));
    }

    #[test]
    fn gain_combines_volume_and_fades() {
        let mut p = Project::default();
        let v = asset(&mut p, AssetKind::Video, true);
        let c = put(&mut p, v, 0, 0.0);
        let clip = p.clip_mut(c).unwrap();
        clip.volume = 0.5;
        clip.audio.fade_in = 2.0;
        assert_eq!(clip_gain(p.clip(c).unwrap(), 5.0), 0.5);
        assert_eq!(clip_gain(p.clip(c).unwrap(), 1.0), 0.25);
        assert_eq!(clip_gain(p.clip(c).unwrap(), 0.0), 0.0);
    }
}
