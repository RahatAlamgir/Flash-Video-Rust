//! Deleting and duplicating a clip.

use crate::ids::ClipId;
use crate::model::project::Project;
use crate::timeline::math::{MAX_TRACKS, is_range_free};
use crate::util::clamp;

/// Remove a clip. The space it leaves stays empty. Returns true if it existed.
pub fn delete_clip(p: &mut Project, id: ClipId) -> bool {
    let before = p.clips.len();
    p.clips.retain(|c| c.id != id);
    p.clips.len() != before
}

/// Copy a clip onto a free track at the same moment (the nearest free track above, then below, or a new one).
/// Text, pictures and shapes are nudged a little so the copy can be seen next to the original.
pub fn duplicate_clip(p: &mut Project, id: ClipId) -> Option<ClipId> {
    let original = p.clip(id)?.clone();
    let duration = original.duration();
    let above = (original.track + 1)..p.track_count;
    let below = (0..original.track).rev();

    let found = above.chain(below).find(|&t| is_range_free(&p.clips, t, original.start, duration, None));
    let track = match found {
        Some(t) => t,
        None => {
            if p.track_count >= MAX_TRACKS {
                return None; // no room anywhere
            }
            p.track_count += 1;
            p.track_count - 1
        }
    };

    let mut copy = original;
    copy.id = p.new_clip_id();
    copy.track = track;
    if let Some(o) = &mut copy.overlay {
        o.x = clamp(o.x + 0.03, 0.0, 1.0);
        o.y = clamp(o.y + 0.03, 0.0, 1.0);
    }
    let new_id = copy.id;
    p.clips.push(copy);
    Some(new_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::add::add_text_clip;
    use crate::test_support::*;

    #[test]
    fn delete_leaves_a_gap() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 5.0);
        let c1 = put_on_timeline(&mut p, a, 0, 0.0);
        let c2 = put_on_timeline(&mut p, a, 0, 5.0);
        assert!(delete_clip(&mut p, c1));
        assert!(!delete_clip(&mut p, c1));
        assert_eq!(p.clip(c2).unwrap().start, 5.0);
    }

    #[test]
    fn duplicate_goes_to_nearest_free_track_above_first() {
        let mut p = Project::default();
        p.track_count = 3;
        let a = add_test_video(&mut p, 5.0);
        let c = put_on_timeline(&mut p, a, 1, 0.0);
        let d = duplicate_clip(&mut p, c).unwrap();
        assert_eq!(p.clip(d).unwrap().track, 2);
        let e = duplicate_clip(&mut p, c).unwrap();
        assert_eq!(p.clip(e).unwrap().track, 0);
        let f = duplicate_clip(&mut p, c).unwrap();
        assert_eq!(p.clip(f).unwrap().track, 3, "a new track is added when all are busy");
        assert_eq!(p.track_count, 4);
    }

    #[test]
    fn duplicate_is_independent_and_overlays_are_nudged() {
        let mut p = Project::default();
        let t = add_text_clip(&mut p, 0.0);
        let d = duplicate_clip(&mut p, t).unwrap();
        assert_ne!(t, d);
        p.clip_mut(d).unwrap().overlay.as_mut().unwrap().text.as_mut().unwrap().text = "changed".into();
        let original = p.clip(t).unwrap().overlay.as_ref().unwrap();
        assert_eq!(original.text.as_ref().unwrap().text, "Your text");
        assert_eq!(original.x, 0.5);
        assert!((p.clip(d).unwrap().overlay.as_ref().unwrap().x - 0.53).abs() < 1e-12);
    }
}
