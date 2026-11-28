//! Keyframes: making things change over time.
//!
//! One keyframe holds everything about a clip at one moment. Add one, move the playhead, change anything,
//! and a keyframe is made there; played, everything glides from one to the next. Once a clip has keyframes,
//! every such change at the playhead sets a keyframe at the playhead.

use crate::ids::ClipId;
use crate::model::clip::Clip;
use crate::model::keyframe::{Keyframe, Motion};
use crate::model::project::Project;
use crate::motion::keyframes::motion_at;
use crate::sanitize::{changed_edge, clean_crop};
use crate::util::clamp;

/// Two keyframes closer than this (seconds) are the same one.
pub const SAME_MOMENT: f64 = 0.03;
pub const MIN_KEY_SCALE: f64 = 0.05;
pub const MAX_KEY_SCALE: f64 = 20.0;

/// The playhead as seconds after the clip's start, or None when the playhead is outside the clip.
pub fn local_time_of(clip: &Clip, playhead: f64) -> Option<f64> {
    let local = playhead - clip.start;
    (local >= 0.0 && local <= clip.duration()).then_some(local)
}

/// The index of the keyframe at this moment.
pub fn keyframe_index_at(clip: &Clip, local_time: f64) -> Option<usize> {
    clip.keyframes.iter().position(|k| (k.time - local_time).abs() < SAME_MOMENT)
}

fn clean_motion(old: &Motion, m: &mut Motion) {
    m.x = clamp(m.x, 0.0, 1.0);
    m.y = clamp(m.y, 0.0, 1.0);
    m.scale = clamp(m.scale, MIN_KEY_SCALE, MAX_KEY_SCALE);
    m.rotation = clamp((m.rotation * 100.0).round() / 100.0, -1440.0, 1440.0);
    m.opacity = clamp(m.opacity, 0.0, 1.0);
    m.volume = clamp(m.volume, 0.0, 1.0);
    m.crop = clean_crop(&m.crop, changed_edge(&old.crop, &m.crop));
    m.shadow_opacity = clamp(m.shadow_opacity, 0.0, 1.0);
    m.glow_opacity = clamp(m.glow_opacity, 0.0, 1.0);
    m.sharpen = clamp(m.sharpen, 0.0, 1.0);
    m.brightness = clamp(m.brightness, -1.0, 1.0);
    m.contrast = clamp(m.contrast, 0.0, 2.0);
    m.saturation = clamp(m.saturation, 0.0, 3.0);
}

/// Set (or create) the keyframe at `local_time`. Anything `change` leaves alone stays as the clip is at that moment.
pub fn set_keyframe(p: &mut Project, id: ClipId, local_time: f64, change: impl FnOnce(&mut Motion)) {
    let Some(clip) = p.clip_mut(id) else { return };
    let time = clamp(local_time, 0.0, clip.duration());
    let index = keyframe_index_at(clip, time);
    let (key_time, old) = match index {
        Some(i) => (clip.keyframes[i].time, clip.keyframes[i].motion.clone()),
        None => (time, motion_at(clip, time)),
    };
    let mut motion = old.clone();
    change(&mut motion);
    clean_motion(&old, &mut motion);
    let key = Keyframe { time: key_time, motion };
    match index {
        Some(i) => clip.keyframes[i] = key,
        None => {
            clip.keyframes.push(key);
            clip.keyframes.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
    }
}

pub fn remove_keyframe(p: &mut Project, id: ClipId, index: usize) {
    if let Some(c) = p.clip_mut(id)
        && index < c.keyframes.len()
    {
        c.keyframes.remove(index);
    }
}

/// Remove every keyframe of a clip (it keeps its fixed settings).
pub fn clear_keyframes(p: &mut Project, id: ClipId) {
    if let Some(c) = p.clip_mut(id) {
        c.keyframes.clear();
    }
}

/// Add a keyframe at the playhead, or remove the one that is there (the K key).
pub fn toggle_keyframe_at_playhead(p: &mut Project, id: ClipId, playhead: f64) {
    let Some(clip) = p.clip(id) else { return };
    let Some(local) = local_time_of(clip, playhead) else { return };
    match keyframe_index_at(clip, local) {
        Some(i) => remove_keyframe(p, id, i),
        None => set_keyframe(p, id, local, |_| {}),
    }
}

/// A change to something a keyframe holds. If the clip has keyframes it is made as a keyframe at the playhead
/// and this returns true (nothing more to do; outside the clip nothing happens, still true). If the clip has
/// none, returns false and the caller changes the fixed setting instead.
pub fn change_at_playhead(p: &mut Project, id: ClipId, playhead: f64, change: impl FnOnce(&mut Motion)) -> bool {
    let Some(clip) = p.clip(id) else { return false };
    if clip.keyframes.is_empty() {
        return false;
    }
    if let Some(local) = local_time_of(clip, playhead) {
        set_keyframe(p, id, local, change);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    fn setup() -> (Project, ClipId) {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let c = put_on_timeline(&mut p, a, 0, 2.0);
        (p, c)
    }

    #[test]
    fn toggle_adds_then_removes_at_the_playhead() {
        let (mut p, c) = setup();
        toggle_keyframe_at_playhead(&mut p, c, 5.0);
        assert_eq!(p.clip(c).unwrap().keyframes.len(), 1);
        assert_eq!(p.clip(c).unwrap().keyframes[0].time, 3.0);
        toggle_keyframe_at_playhead(&mut p, c, 5.01); // within SAME_MOMENT
        assert!(p.clip(c).unwrap().keyframes.is_empty());
        toggle_keyframe_at_playhead(&mut p, c, 50.0); // outside the clip
        assert!(p.clip(c).unwrap().keyframes.is_empty());
    }

    #[test]
    fn keyframes_stay_sorted_and_values_in_range() {
        let (mut p, c) = setup();
        set_keyframe(&mut p, c, 6.0, |m| m.x = 5.0);
        set_keyframe(&mut p, c, 1.0, |m| m.opacity = 0.2);
        let keys = &p.clip(c).unwrap().keyframes;
        assert_eq!(keys.iter().map(|k| k.time).collect::<Vec<_>>(), vec![1.0, 6.0]);
        assert_eq!(keys[1].motion.x, 1.0);
        assert_eq!(keys[0].motion.opacity, 0.2);
    }

    #[test]
    fn editing_an_existing_moment_keeps_its_other_values() {
        let (mut p, c) = setup();
        set_keyframe(&mut p, c, 2.0, |m| m.x = 0.2);
        set_keyframe(&mut p, c, 2.01, |m| m.y = 0.9);
        let keys = &p.clip(c).unwrap().keyframes;
        assert_eq!(keys.len(), 1);
        assert_eq!((keys[0].motion.x, keys[0].motion.y), (0.2, 0.9));
    }

    #[test]
    fn a_new_key_starts_from_what_the_clip_looks_like_there() {
        let (mut p, c) = setup();
        set_keyframe(&mut p, c, 0.0, |m| m.x = 0.0);
        set_keyframe(&mut p, c, 4.0, |m| m.x = 1.0);
        set_keyframe(&mut p, c, 2.0, |m| m.opacity = 0.5); // between the two: x is already halfway
        let k = &p.clip(c).unwrap().keyframes[1];
        assert_eq!((k.time, k.motion.x, k.motion.opacity), (2.0, 0.5, 0.5));
    }

    #[test]
    fn change_at_playhead_only_acts_with_keyframes() {
        let (mut p, c) = setup();
        assert!(!change_at_playhead(&mut p, c, 3.0, |m| m.opacity = 0.1));
        set_keyframe(&mut p, c, 0.0, |_| {});
        assert!(change_at_playhead(&mut p, c, 5.0, |m| m.opacity = 0.1));
        assert_eq!(p.clip(c).unwrap().keyframes.len(), 2);
        assert!(change_at_playhead(&mut p, c, 99.0, |m| m.opacity = 0.9)); // outside: nothing happens
        assert_eq!(p.clip(c).unwrap().keyframes.len(), 2);
        clear_keyframes(&mut p, c);
        assert!(p.clip(c).unwrap().keyframes.is_empty());
    }
}
