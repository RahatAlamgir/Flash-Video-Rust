//! Moving a clip to another time and/or track.

use super::add::snap_targets;
use crate::ids::ClipId;
use crate::model::project::Project;
use crate::timeline::placement::resolve_placement;

/// Move a clip. It never overlaps another clip on the track it lands on. Returns true if it moved.
pub fn move_clip_to(p: &mut Project, id: ClipId, track: u32, start: f64, snap: f64, playhead: f64) -> bool {
    let Some(clip) = p.clip(id) else { return false };
    let duration = clip.duration();
    let new_track = track.min(p.track_count - 1);
    let new_start = resolve_placement(&p.clips, new_track, start, duration, Some(id), snap, &snap_targets(snap, playhead));
    if new_track == clip.track && (new_start - clip.start).abs() < 1e-6 {
        return false;
    }
    if let Some(c) = p.clip_mut(id) {
        c.track = new_track;
        c.start = new_start;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn moves_and_snaps_to_playhead() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 4.0);
        let c = put_on_timeline(&mut p, a, 0, 0.0);
        assert!(move_clip_to(&mut p, c, 1, 6.9, 0.2, 7.0));
        let clip = p.clip(c).unwrap();
        assert_eq!((clip.track, clip.start), (1, 7.0));
    }

    #[test]
    fn same_place_is_not_a_move() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 4.0);
        let c = put_on_timeline(&mut p, a, 0, 1.0);
        assert!(!move_clip_to(&mut p, c, 0, 1.0, 0.0, 0.0));
    }

    #[test]
    fn cannot_land_on_another_clip() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 4.0);
        put_on_timeline(&mut p, a, 0, 0.0);
        let c = put_on_timeline(&mut p, a, 1, 0.0);
        move_clip_to(&mut p, c, 0, 1.0, 0.0, 0.0);
        assert_eq!(p.clip(c).unwrap().start, 4.0);
    }
}
