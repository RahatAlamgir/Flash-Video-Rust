//! Clip timing: lengths, neighbours, what plays when.

use crate::ids::ClipId;
use crate::model::clip::Clip;
use crate::util::EPS;

/// Shortest a clip is allowed to be, in seconds of source.
pub const MIN_CLIP_SOURCE: f64 = 0.1;
pub const MIN_SPEED: f64 = 0.25;
pub const MAX_SPEED: f64 = 4.0;
/// The most tracks a project can have.
pub const MAX_TRACKS: u32 = 8;
/// Pictures can be stretched on the timeline up to this many seconds.
pub const MAX_OVERLAY_SECONDS: f64 = 3600.0;
/// How long a new text, picture or shape lasts.
pub const DEFAULT_OVERLAY_SECONDS: f64 = 5.0;

/// Clips on one track, in time order.
pub fn clips_on_track(clips: &[Clip], track: u32, exclude: Option<ClipId>) -> Vec<&Clip> {
    let mut list: Vec<&Clip> = clips.iter().filter(|c| c.track == track && Some(c.id) != exclude).collect();
    list.sort_by(|a, b| a.start.total_cmp(&b.start));
    list
}

/// Is there room on `track` for something of `duration` seconds starting at `start`?
pub fn is_range_free(clips: &[Clip], track: u32, start: f64, duration: f64, exclude: Option<ClipId>) -> bool {
    clips_on_track(clips, track, exclude).iter().all(|o| start + duration <= o.start + EPS || start >= o.end() - EPS)
}

/// The clip playing on `track` at time `t`, if any.
pub fn clip_at_time(clips: &[Clip], track: u32, t: f64) -> Option<&Clip> {
    clips.iter().find(|c| c.track == track && t >= c.start && t < c.end())
}

/// How far a clip may grow in each direction before it hits a neighbour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub min_start: f64,
    pub max_end: f64,
}

pub fn neighbor_limits(clips: &[Clip], clip: &Clip) -> Limits {
    let others = clips_on_track(clips, clip.track, Some(clip.id));
    let end = clip.end();
    let min_start = others.iter().filter(|o| o.end() <= clip.start + EPS).map(|o| o.end()).fold(0.0, f64::max);
    let max_end = others.iter().filter(|o| o.start >= end - EPS).map(|o| o.start).fold(f64::INFINITY, f64::min);
    Limits { min_start, max_end }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ClipId;
    use crate::model::clip::ClipKind;

    pub fn clip(id: u64, track: u32, start: f64, len: f64) -> Clip {
        let mut c = Clip::new(ClipId(id), ClipKind::Video, None);
        c.track = track;
        c.start = start;
        c.out_point = len;
        c
    }

    #[test]
    fn duration_follows_speed() {
        let mut c = clip(1, 0, 2.0, 10.0);
        c.speed = 2.0;
        assert_eq!(c.duration(), 5.0);
        assert_eq!(c.end(), 7.0);
    }

    #[test]
    fn touching_clips_do_not_overlap() {
        let clips = vec![clip(1, 0, 0.0, 5.0)];
        assert!(is_range_free(&clips, 0, 5.0, 3.0, None));
        assert!(!is_range_free(&clips, 0, 4.0, 3.0, None));
        assert!(is_range_free(&clips, 1, 0.0, 3.0, None));
        assert!(is_range_free(&clips, 0, 0.0, 3.0, Some(ClipId(1))));
    }

    #[test]
    fn limits_stop_at_neighbours() {
        let clips = vec![clip(1, 0, 0.0, 4.0), clip(2, 0, 5.0, 2.0), clip(3, 0, 10.0, 2.0)];
        let l = neighbor_limits(&clips, &clips[1]);
        assert_eq!(l, Limits { min_start: 4.0, max_end: 10.0 });
        let l = neighbor_limits(&clips, &clips[2]);
        assert_eq!(l.max_end, f64::INFINITY);
    }

    #[test]
    fn clip_at_time_is_half_open() {
        let clips = vec![clip(1, 0, 1.0, 2.0)];
        assert!(clip_at_time(&clips, 0, 1.0).is_some());
        assert!(clip_at_time(&clips, 0, 3.0).is_none());
    }
}
