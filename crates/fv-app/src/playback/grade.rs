//! The colour changes and background removal of a video clip at one moment.

use fv_core::model::clip::{Clip, ClipKind};
use fv_core::motion::keyframes::motion_at;
use fv_render::{Grade, KeyColor};

/// How the picture of `clip` is graded `local_time` seconds into it. Brightness, contrast and colour can change
/// over time with keyframes.
pub fn grade_of(clip: &Clip, local_time: f64) -> Grade {
    let Some(t) = clip.transform.as_ref().filter(|_| clip.kind == ClipKind::Video) else { return Grade::default() };
    let m = motion_at(clip, local_time);
    Grade {
        key: (t.chroma.enabled && clip.active_cutout().is_none()).then(|| KeyColor::new(&t.chroma.color, t.chroma.similarity, t.chroma.softness)),
        brightness: m.brightness as f32,
        contrast: m.contrast as f32,
        saturation: m.saturation as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fv_core::edit::add::{Placement, add_clip_from_asset, add_text_clip};
    use fv_core::edit::keyframes::set_keyframe;
    use fv_core::model::asset::{AssetKind, MediaAsset};
    use fv_core::model::project::Project;

    fn video() -> (Project, fv_core::ids::ClipId) {
        let mut p = Project::default();
        let a = p.new_asset_id();
        p.assets.push(MediaAsset { id: a, kind: AssetKind::Video, has_audio: false, name: "v".into(), path: "C:/v".into(), fps: 25.0, duration: 10.0, width: 1280, height: 720, size: 1 });
        let c = add_clip_from_asset(&mut p, a, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap();
        (p, c)
    }

    #[test]
    fn a_plain_clip_is_not_graded() {
        let (p, c) = video();
        assert!(grade_of(p.clip(c).unwrap(), 1.0).is_identity());
        let mut q = Project::default();
        let t = add_text_clip(&mut q, 0.0);
        assert!(grade_of(q.clip(t).unwrap(), 0.0).is_identity());
    }

    #[test]
    fn settings_and_keyframes_reach_the_grade() {
        let (mut p, c) = video();
        let t = p.clip_mut(c).unwrap().transform.as_mut().unwrap();
        t.chroma.enabled = true;
        t.enhance.brightness = 0.2;
        let g = grade_of(p.clip(c).unwrap(), 1.0);
        assert!(g.key.is_some());
        assert!((g.brightness - 0.2).abs() < 1e-6);

        set_keyframe(&mut p, c, 0.0, |m| m.brightness = 0.0);
        set_keyframe(&mut p, c, 4.0, |m| m.brightness = 0.4);
        let mid = grade_of(p.clip(c).unwrap(), 2.0).brightness;
        assert!(mid > 0.15 && mid < 0.25, "half way between the keyframes: {mid}");
    }
}
