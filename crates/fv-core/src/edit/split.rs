//! Cutting a clip in two at the playhead.

use crate::ids::ClipId;
use crate::model::clip::Clip;
use crate::model::keyframe::Keyframe;
use crate::model::look::{AnimationKind, AnimationSettings};
use crate::model::project::Project;
use crate::motion::keyframes::motion_at;
use crate::timeline::math::MIN_CLIP_SOURCE;

fn animation_mut(clip: &mut Clip) -> Option<&mut AnimationSettings> {
    match (&mut clip.transform, &mut clip.overlay) {
        (Some(t), _) => Some(&mut t.animation),
        (_, Some(o)) => Some(&mut o.animation),
        _ => None,
    }
}

/// Cut a clip in two at the playhead. Both halves stay exactly where they were.
/// Prefers the selected clip; otherwise the topmost clip under the playhead.
/// Returns the id of the second half (which becomes the selection).
pub fn split_at_playhead(p: &mut Project, playhead: f64, selected: Option<ClipId>) -> Option<ClipId> {
    let under = |c: &Clip| playhead > c.start && playhead < c.end();
    let hit_id = selected
        .and_then(|id| p.clip(id))
        .filter(|c| under(c))
        .or_else(|| p.clips.iter().filter(|c| under(c)).max_by_key(|c| c.track))
        .map(|c| c.id)?;
    let hit = p.clip(hit_id)?.clone();

    let source_time = hit.in_point + (playhead - hit.start) * hit.speed;
    if source_time - hit.in_point < MIN_CLIP_SOURCE || hit.out_point - source_time < MIN_CLIP_SOURCE {
        return None;
    }

    // Keyframes: each half keeps its own, and both get a keyframe at the cut so the movement carries on unbroken.
    let cut = playhead - hit.start;
    let here = Keyframe { time: cut, motion: motion_at(&hit, cut) };
    let (keys_before, keys_after) = if hit.keyframes.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        let mut before: Vec<Keyframe> = hit.keyframes.iter().filter(|k| k.time < cut).cloned().collect();
        before.push(here.clone());
        let mut after = vec![Keyframe { time: 0.0, ..here }];
        after.extend(hit.keyframes.iter().filter(|k| k.time > cut).map(|k| Keyframe { time: k.time - cut, motion: k.motion.clone() }));
        (before, after)
    };

    // The fade-in (and entrance animation) stays with the first half, the fade-out (and exit animation) with the second.
    let mut first = hit.clone();
    first.out_point = source_time;
    first.keyframes = keys_before;
    first.audio.fade_out = 0.0;
    if let Some(a) = animation_mut(&mut first) {
        a.out_kind = AnimationKind::None;
    }

    let second_id = p.new_clip_id();
    let mut second = hit;
    second.id = second_id;
    second.start = playhead;
    second.in_point = source_time;
    second.keyframes = keys_after;
    second.audio.fade_in = 0.0;
    if let Some(a) = animation_mut(&mut second) {
        a.in_kind = AnimationKind::None;
    }

    let index = p.clips.iter().position(|c| c.id == hit_id)?;
    p.clips[index] = first;
    p.clips.insert(index + 1, second);
    Some(second_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::keyframe::Motion;
    use crate::motion::keyframes::base_motion;
    use crate::test_support::*;

    fn setup() -> (Project, ClipId) {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let c = put_on_timeline(&mut p, a, 0, 2.0);
        (p, c)
    }

    #[test]
    fn splits_into_two_that_fill_the_same_space() {
        let (mut p, c) = setup();
        let second = split_at_playhead(&mut p, 6.0, None).unwrap();
        let (a, b) = (p.clip(c).unwrap(), p.clip(second).unwrap());
        assert_eq!((a.start, a.end()), (2.0, 6.0));
        assert_eq!((b.start, b.end()), (6.0, 12.0));
        assert_eq!((a.out_point, b.in_point), (4.0, 4.0));
        assert_eq!(p.clips.len(), 2);
    }

    #[test]
    fn split_respects_speed() {
        let (mut p, c) = setup();
        p.clip_mut(c).unwrap().speed = 2.0; // lasts 5 s on the timeline: 2..7
        let second = split_at_playhead(&mut p, 4.0, None).unwrap();
        assert_eq!(p.clip(second).unwrap().in_point, 4.0); // 2 s of timeline = 4 s of source
    }

    #[test]
    fn nothing_to_split_outside_or_too_close_to_an_edge() {
        let (mut p, _) = setup();
        assert!(split_at_playhead(&mut p, 1.0, None).is_none());
        assert!(split_at_playhead(&mut p, 12.0, None).is_none());
        assert!(split_at_playhead(&mut p, 2.05, None).is_none());
        assert_eq!(p.clips.len(), 1);
    }

    #[test]
    fn fades_and_animations_are_shared_out() {
        let (mut p, c) = setup();
        {
            let clip = p.clip_mut(c).unwrap();
            clip.audio.fade_in = 1.0;
            clip.audio.fade_out = 1.0;
            let anim = &mut clip.transform.as_mut().unwrap().animation;
            anim.in_kind = AnimationKind::Fade;
            anim.out_kind = AnimationKind::Fade;
        }
        let second = split_at_playhead(&mut p, 6.0, None).unwrap();
        let (a, b) = (p.clip(c).unwrap(), p.clip(second).unwrap());
        assert_eq!((a.audio.fade_in, a.audio.fade_out), (1.0, 0.0));
        assert_eq!((b.audio.fade_in, b.audio.fade_out), (0.0, 1.0));
        assert_eq!(a.transform.as_ref().unwrap().animation.in_kind, AnimationKind::Fade);
        assert_eq!(a.transform.as_ref().unwrap().animation.out_kind, AnimationKind::None);
        assert_eq!(b.transform.as_ref().unwrap().animation.in_kind, AnimationKind::None);
        assert_eq!(b.transform.as_ref().unwrap().animation.out_kind, AnimationKind::Fade);
    }

    #[test]
    fn keyframes_continue_across_the_cut() {
        let (mut p, c) = setup();
        let base = base_motion(p.clip(c).unwrap());
        let key = |time: f64, x: f64| Keyframe { time, motion: Motion { x, ..base.clone() } };
        p.clip_mut(c).unwrap().keyframes = vec![key(0.0, 0.0), key(2.0, 0.5), key(8.0, 1.0)];
        let second = split_at_playhead(&mut p, 6.0, None).unwrap(); // cut = 4 s into the clip
        let (a, b) = (p.clip(c).unwrap(), p.clip(second).unwrap());
        let times = |c: &Clip| c.keyframes.iter().map(|k| k.time).collect::<Vec<_>>();
        assert_eq!(times(a), vec![0.0, 2.0, 4.0]);
        assert_eq!(times(b), vec![0.0, 4.0]);
        // the value at the cut is the same on both sides
        assert_eq!(a.keyframes[2].motion, b.keyframes[0].motion);
        assert!(a.keyframes[2].motion.x > 0.5 && a.keyframes[2].motion.x < 1.0);
    }

    #[test]
    fn prefers_selected_then_topmost() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let low = put_on_timeline(&mut p, a, 0, 0.0);
        let high = put_on_timeline(&mut p, a, 1, 0.0);
        let s = split_at_playhead(&mut p, 5.0, Some(low)).unwrap();
        assert_eq!(p.clip(s).unwrap().track, 0);
        let s = split_at_playhead(&mut p, 3.0, None).unwrap();
        assert_eq!(p.clip(s).unwrap().track, 1);
        assert!(p.clip(high).is_some());
    }
}
