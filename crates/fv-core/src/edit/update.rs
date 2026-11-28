//! Changing a clip's settings. Each change is a closure over the plain data; values are cleaned afterwards.

use crate::ids::ClipId;
use crate::model::audio::AudioSettings;
use crate::model::clip::ClipKind;
use crate::model::overlay::OverlayProps;
use crate::model::project::Project;
use crate::model::transform::VideoTransform;
use crate::sanitize::{clean_overlay, clean_transform};
use crate::timeline::math::{MAX_SPEED, MIN_SPEED, neighbor_limits};
use crate::util::clamp;

/// Move, resize, turn, crop or restyle a video's picture. Values are kept in range.
pub fn update_video_transform(p: &mut Project, id: ClipId, change: impl FnOnce(&mut VideoTransform)) {
    let Some(clip) = p.clip_mut(id) else { return };
    if clip.kind != ClipKind::Video {
        return;
    }
    let duration = clip.duration();
    let Some(t) = &mut clip.transform else { return };
    let old = t.clone();
    change(t);
    clean_transform(&old, t, duration);
}

/// Change a text, picture or shape clip's position, size, look, text or animation. Values are kept in range.
pub fn update_overlay(p: &mut Project, id: ClipId, change: impl FnOnce(&mut OverlayProps)) {
    let Some(clip) = p.clip_mut(id) else { return };
    let duration = clip.duration();
    let Some(o) = &mut clip.overlay else { return };
    let old = o.clone();
    change(o);
    clean_overlay(&old, o, duration);
}

/// Change speed or volume, keeping the clip from running into a neighbour. Returns false if it was refused.
pub fn update_clip(p: &mut Project, id: ClipId, speed: Option<f64>, volume: Option<f64>) -> bool {
    let Some(clip) = p.clip(id) else { return false };
    let mut new_speed = clamp(speed.unwrap_or(clip.speed), MIN_SPEED, MAX_SPEED);
    let new_volume = clamp(volume.unwrap_or(clip.volume), 0.0, 1.0);

    let room = neighbor_limits(&p.clips, clip).max_end - clip.start;
    if room.is_finite() {
        new_speed = new_speed.max((clip.out_point - clip.in_point) / room);
    }
    if new_speed > MAX_SPEED {
        return false;
    }
    if let Some(c) = p.clip_mut(id) {
        c.speed = new_speed;
        c.volume = new_volume;
    }
    true
}

/// Change a clip's sound settings. Fades are kept inside the clip and can't overlap.
pub fn update_clip_audio(p: &mut Project, id: ClipId, change: impl FnOnce(&mut AudioSettings)) {
    let Some(clip) = p.clip_mut(id) else { return };
    let duration = clip.duration();
    let old = clip.audio.clone();
    let mut a = old.clone();
    change(&mut a);
    a.denoise = a.denoise.min(3);
    a.fade_in = clamp(a.fade_in, 0.0, duration);
    a.fade_out = clamp(a.fade_out, 0.0, duration);
    if a.fade_in + a.fade_out > duration {
        if a.fade_in != old.fade_in {
            a.fade_out = duration - a.fade_in;
        } else {
            a.fade_in = duration - a.fade_out;
        }
    }
    clip.audio = a;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::look::AnimationKind;
    use crate::test_support::*;

    fn video() -> (Project, ClipId) {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let c = put_on_timeline(&mut p, a, 0, 0.0);
        (p, c)
    }

    #[test]
    fn transform_values_are_kept_in_range() {
        let (mut p, c) = video();
        update_video_transform(&mut p, c, |t| {
            t.x = 3.0;
            t.scale = 99.0;
            t.rotation = 190.0;
            t.crop.left = 0.8;
            t.animation.in_kind = AnimationKind::Fade;
            t.animation.in_duration = 50.0;
        });
        let t = p.clip(c).unwrap().transform.as_ref().unwrap();
        assert_eq!((t.x, t.scale, t.rotation, t.crop.left), (1.0, 10.0, -170.0, 0.8));
        assert_eq!(t.animation.in_duration, 10.0);
    }

    #[test]
    fn overlay_kind_cannot_change() {
        let mut p = Project::default();
        let t = crate::edit::add::add_text_clip(&mut p, 0.0);
        update_overlay(&mut p, t, |o| {
            o.text = None;
            o.width = 100.0;
            o.opacity = -1.0;
        });
        let o = p.clip(t).unwrap().overlay.as_ref().unwrap();
        assert!(o.text.is_some());
        assert_eq!((o.width, o.opacity, o.aspect), (8.0, 0.0, 0.0));
    }

    #[test]
    fn speed_is_limited_and_cannot_hit_a_neighbour() {
        let (mut p, c) = video();
        assert!(update_clip(&mut p, c, Some(100.0), None));
        assert_eq!(p.clip(c).unwrap().speed, 4.0);
        assert!(update_clip(&mut p, c, Some(1.0), Some(5.0)));
        assert_eq!(p.clip(c).unwrap().volume, 1.0);
        // a neighbour 6 s after the start: slowing down would run into it, so the speed is raised to fit
        let a = p.assets[0].id;
        put_on_timeline(&mut p, a, 0, 12.0);
        assert!(update_clip(&mut p, c, Some(0.25), None));
        let clip = p.clip(c).unwrap();
        assert!(clip.end() <= 12.0 + 1e-9);
    }

    #[test]
    fn fades_stay_inside_the_clip() {
        let (mut p, c) = video();
        update_clip_audio(&mut p, c, |a| a.fade_in = 8.0);
        update_clip_audio(&mut p, c, |a| a.fade_out = 6.0);
        let a = &p.clip(c).unwrap().audio;
        assert_eq!((a.fade_in, a.fade_out), (4.0, 6.0), "the one just edited keeps its value");
        update_clip_audio(&mut p, c, |a| a.fade_in = 9.0);
        let a = &p.clip(c).unwrap().audio;
        assert_eq!((a.fade_in, a.fade_out), (9.0, 1.0));
        update_clip_audio(&mut p, c, |a| a.denoise = 9);
        assert_eq!(p.clip(c).unwrap().audio.denoise, 3);
    }
}
