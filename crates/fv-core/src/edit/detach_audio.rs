//! Pulling a video's sound out into its own audio clip.

use crate::ids::ClipId;
use crate::model::clip::{Clip, ClipKind};
use crate::model::project::Project;
use crate::timeline::math::{MAX_TRACKS, is_range_free};
use crate::timeline::placement::resolve_placement;

/// Where the detached sound goes: the nearest free track below the video, then above it,
/// and a new track if every track is busy there.
fn choose_sound_spot(p: &mut Project, video: &Clip) -> (u32, f64) {
    let duration = video.duration();
    let below = (0..video.track).rev();
    let above = (video.track + 1)..p.track_count;
    if let Some(t) = below.chain(above).find(|&t| is_range_free(&p.clips, t, video.start, duration, None)) {
        return (t, video.start);
    }
    if p.track_count < MAX_TRACKS {
        p.track_count += 1;
        return (p.track_count - 1, video.start);
    }
    // No room anywhere: the nearest free spot of the video's own track.
    (video.track, resolve_placement(&p.clips, video.track, video.start, duration, Some(video.id), 0.0, &[]))
}

/// Pull the sound out of a video clip into its own audio clip. The sound starts out exactly in sync
/// (same moment, same trim, same speed); after that it can be moved, trimmed, faded or deleted separately.
/// The video itself becomes silent. Returns the new sound clip's id.
pub fn detach_audio(p: &mut Project, id: ClipId) -> Option<ClipId> {
    let video = p.clip(id)?.clone();
    let asset_id = video.asset_id?;
    let has_audio = p.asset(asset_id)?.has_audio;
    if video.kind != ClipKind::Video || video.audio_detached || !has_audio {
        return None;
    }

    let (track, start) = choose_sound_spot(p, &video);
    let sound_id = p.new_clip_id();
    let mut sound = Clip::new(sound_id, ClipKind::Audio, Some(asset_id));
    sound.track = track;
    sound.start = start;
    sound.in_point = video.in_point;
    sound.out_point = video.out_point;
    sound.speed = video.speed;
    sound.volume = video.volume;
    sound.audio = video.audio.clone();
    p.clip_mut(id)?.audio_detached = true;
    p.clips.push(sound);
    Some(sound_id)
}

/// Let a video play its own sound again (the audio clip made earlier stays until you delete it).
pub fn restore_audio(p: &mut Project, id: ClipId) -> bool {
    match p.clip_mut(id) {
        Some(c) if c.kind == ClipKind::Video => {
            c.audio_detached = false;
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::asset::AssetKind;
    use crate::test_support::*;

    #[test]
    fn sound_starts_in_sync_on_a_free_track_and_video_goes_silent() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let v = put_on_timeline(&mut p, a, 1, 3.0);
        p.clip_mut(v).unwrap().speed = 2.0;
        p.clip_mut(v).unwrap().volume = 0.5;
        let s = detach_audio(&mut p, v).unwrap();
        let (video, sound) = (p.clip(v).unwrap(), p.clip(s).unwrap());
        assert!(video.audio_detached);
        assert_eq!(sound.kind, ClipKind::Audio);
        assert_eq!((sound.track, sound.start, sound.end()), (0, 3.0, video.end()));
        assert_eq!((sound.in_point, sound.out_point, sound.speed, sound.volume), (0.0, 10.0, 2.0, 0.5));
        assert!(detach_audio(&mut p, v).is_none(), "only once");
        assert!(restore_audio(&mut p, v));
        assert!(!p.clip(v).unwrap().audio_detached);
    }

    #[test]
    fn needs_a_video_with_sound() {
        let mut p = Project::default();
        let silent = add_test_asset(&mut p, AssetKind::Video, 5.0, 100, 100, false);
        let v = put_on_timeline(&mut p, silent, 0, 0.0);
        assert!(detach_audio(&mut p, v).is_none());
    }

    #[test]
    fn adds_a_track_when_nothing_is_free() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let v = put_on_timeline(&mut p, a, 0, 0.0);
        put_on_timeline(&mut p, a, 1, 0.0);
        let s = detach_audio(&mut p, v).unwrap();
        assert_eq!(p.track_count, 3);
        assert_eq!(p.clip(s).unwrap().track, 2);
    }
}
