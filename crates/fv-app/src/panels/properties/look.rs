//! Settings that videos keep in their `transform` and text, shapes and pictures keep in their `overlay`
//! (opacity, rotation, crop, shadow and glow, transitions), reached the same way for both. With keyframes the
//! values that keyframes hold are changed at the playhead instead.

use fv_core::edit::keyframes::change_at_playhead;
use fv_core::edit::update::{update_overlay, update_video_transform};
use fv_core::ids::ClipId;
use fv_core::model::clip::{Clip, ClipKind};
use fv_core::model::look::{AnimationSettings, ChromaKey, Crop, EnhanceSettings};
use fv_core::model::project::Project;
use fv_core::model::style::EffectsStyle;

/// Mutable view of the shared settings.
pub struct LookMut<'a> {
    pub opacity: &'a mut f64,
    pub rotation: &'a mut f64,
    pub crop: &'a mut Crop,
    pub cutout: &'a mut Option<fv_core::model::look::Cutout>,
    pub effects: &'a mut EffectsStyle,
    pub animation: &'a mut AnimationSettings,
    pub chroma: &'a mut ChromaKey,
}

pub fn update_look(p: &mut Project, id: ClipId, change: impl FnOnce(LookMut)) {
    let is_video = p.clip(id).is_some_and(|c| c.kind == ClipKind::Video);
    if is_video {
        update_video_transform(p, id, |t| change(LookMut { opacity: &mut t.opacity, rotation: &mut t.rotation, crop: &mut t.crop, effects: &mut t.effects, animation: &mut t.animation, chroma: &mut t.chroma, cutout: &mut t.cutout }));
    } else {
        update_overlay(p, id, |o| change(LookMut { opacity: &mut o.opacity, rotation: &mut o.rotation, crop: &mut o.crop, effects: &mut o.effects, animation: &mut o.animation, chroma: &mut o.chroma, cutout: &mut o.cutout }));
    }
}

/// Read-only copy of the shared settings.
#[derive(Clone)]
pub struct LookRef {
    pub effects: EffectsStyle,
    pub animation: AnimationSettings,
}

pub fn look_of(clip: &Clip) -> Option<LookRef> {
    match (&clip.transform, &clip.overlay) {
        (Some(t), _) if clip.kind == ClipKind::Video => Some(LookRef { effects: t.effects.clone(), animation: t.animation.clone() }),
        (_, Some(o)) => Some(LookRef { effects: o.effects.clone(), animation: o.animation.clone() }),
        _ => None,
    }
}

pub fn set_opacity(p: &mut Project, id: ClipId, playhead: f64, value: f64) {
    if !change_at_playhead(p, id, playhead, |m| m.opacity = value) {
        update_look(p, id, |l| *l.opacity = value);
    }
}

pub fn set_rotation(p: &mut Project, id: ClipId, playhead: f64, value: f64) {
    if !change_at_playhead(p, id, playhead, |m| m.rotation = value) {
        update_look(p, id, |l| *l.rotation = value);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

pub fn set_crop(p: &mut Project, id: ClipId, playhead: f64, side: Side, value: f64) {
    let set = |c: &mut Crop| match side {
        Side::Left => c.left = value,
        Side::Top => c.top = value,
        Side::Right => c.right = value,
        Side::Bottom => c.bottom = value,
    };
    if !change_at_playhead(p, id, playhead, |m| set(&mut m.crop)) {
        update_look(p, id, |l| set(l.crop));
    }
}

pub fn reset_crop(p: &mut Project, id: ClipId, playhead: f64) {
    if !change_at_playhead(p, id, playhead, |m| m.crop = Crop::default()) {
        update_look(p, id, |l| *l.crop = Crop::default());
    }
}

pub fn set_shadow_strength(p: &mut Project, id: ClipId, playhead: f64, value: f64) {
    if !change_at_playhead(p, id, playhead, |m| m.shadow_opacity = value) {
        update_look(p, id, |l| l.effects.shadow_opacity = value);
    }
}

/// Change a video's clean-up settings (the fixed ones).
pub fn update_enhance(p: &mut Project, id: ClipId, change: impl FnOnce(&mut EnhanceSettings)) {
    update_video_transform(p, id, |t| change(&mut t.enhance));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnhanceValue {
    Sharpen,
    Brightness,
    Contrast,
    Saturation,
}

/// These four can change over time: with keyframes they are set at the playhead.
pub fn set_enhance_value(p: &mut Project, id: ClipId, playhead: f64, which: EnhanceValue, v: f64) {
    let keyed = change_at_playhead(p, id, playhead, |m| match which {
        EnhanceValue::Sharpen => m.sharpen = v,
        EnhanceValue::Brightness => m.brightness = v,
        EnhanceValue::Contrast => m.contrast = v,
        EnhanceValue::Saturation => m.saturation = v,
    });
    if !keyed {
        update_enhance(p, id, |e| match which {
            EnhanceValue::Sharpen => e.sharpen = v,
            EnhanceValue::Brightness => e.brightness = v,
            EnhanceValue::Contrast => e.contrast = v,
            EnhanceValue::Saturation => e.saturation = v,
        });
    }
}

pub fn set_glow_strength(p: &mut Project, id: ClipId, playhead: f64, value: f64) {
    if !change_at_playhead(p, id, playhead, |m| m.glow_opacity = value) {
        update_look(p, id, |l| l.effects.glow_opacity = value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fv_core::edit::add::{Placement, add_clip_from_asset, add_text_clip};
    use fv_core::edit::keyframes::toggle_keyframe_at_playhead;
    use fv_core::model::asset::{AssetKind, MediaAsset};

    fn video() -> (Project, ClipId) {
        let mut p = Project::default();
        let a = p.new_asset_id();
        p.assets.push(MediaAsset { id: a, kind: AssetKind::Video, has_audio: false, name: "v".into(), path: "C:/v".into(), fps: 25.0, duration: 10.0, width: 1920, height: 1080, size: 1 });
        let c = add_clip_from_asset(&mut p, a, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap();
        (p, c)
    }

    #[test]
    fn the_same_setting_is_written_to_videos_and_overlays() {
        let (mut p, v) = video();
        set_opacity(&mut p, v, 0.0, 0.4);
        set_crop(&mut p, v, 0.0, Side::Left, 0.25);
        assert_eq!(p.clip(v).unwrap().transform.as_ref().unwrap().opacity, 0.4);
        assert_eq!(p.clip(v).unwrap().transform.as_ref().unwrap().crop.left, 0.25);

        let t = add_text_clip(&mut p, 0.0);
        set_opacity(&mut p, t, 1.0, 0.7);
        set_rotation(&mut p, t, 1.0, 30.0);
        let o = p.clip(t).unwrap().overlay.clone().unwrap();
        assert_eq!((o.opacity, o.rotation), (0.7, 30.0));
        assert!(look_of(p.clip(t).unwrap()).is_some());
    }

    #[test]
    fn with_keyframes_values_go_into_the_keyframe_at_the_playhead() {
        let (mut p, v) = video();
        toggle_keyframe_at_playhead(&mut p, v, 2.0);
        set_opacity(&mut p, v, 5.0, 0.3);
        let clip = p.clip(v).unwrap();
        assert_eq!(clip.transform.as_ref().unwrap().opacity, 1.0, "the fixed value is untouched");
        assert!(clip.keyframes.iter().any(|k| (k.time - 5.0).abs() < 0.01 && k.motion.opacity == 0.3));
    }

    #[test]
    fn crop_can_be_reset_and_values_stay_in_range() {
        let (mut p, v) = video();
        set_crop(&mut p, v, 0.0, Side::Right, 5.0);
        let right = p.clip(v).unwrap().transform.as_ref().unwrap().crop.right;
        assert!(right < 1.0, "crop is kept in range: {right}");
        reset_crop(&mut p, v, 0.0);
        assert_eq!(p.clip(v).unwrap().transform.as_ref().unwrap().crop, Crop::default());
    }

    #[test]
    fn shadow_strength_is_a_plain_setting_without_keyframes() {
        let (mut p, v) = video();
        set_shadow_strength(&mut p, v, 0.0, 0.2);
        set_glow_strength(&mut p, v, 0.0, 0.3);
        let fx = look_of(p.clip(v).unwrap()).unwrap().effects;
        assert_eq!((fx.shadow_opacity, fx.glow_opacity), (0.2, 0.3));
    }
}

#[cfg(test)]
mod enhance_tests {
    use super::*;
    use fv_core::edit::add::{Placement, add_clip_from_asset};
    use fv_core::edit::keyframes::toggle_keyframe_at_playhead;
    use fv_core::model::asset::{AssetKind, MediaAsset};

    #[test]
    fn enhance_values_are_fixed_without_keyframes_and_keyed_with_them() {
        let mut p = Project::default();
        let a = p.new_asset_id();
        p.assets.push(MediaAsset { id: a, kind: AssetKind::Video, has_audio: false, name: "v".into(), path: "C:/v".into(), fps: 25.0, duration: 10.0, width: 1280, height: 720, size: 1 });
        let c = add_clip_from_asset(&mut p, a, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap();
        set_enhance_value(&mut p, c, 1.0, EnhanceValue::Brightness, 0.3);
        assert_eq!(p.clip(c).unwrap().transform.as_ref().unwrap().enhance.brightness, 0.3);
        toggle_keyframe_at_playhead(&mut p, c, 2.0);
        set_enhance_value(&mut p, c, 6.0, EnhanceValue::Contrast, 1.4);
        let clip = p.clip(c).unwrap();
        assert_eq!(clip.transform.as_ref().unwrap().enhance.contrast, 1.0, "fixed value untouched");
        assert!(clip.keyframes.iter().any(|k| (k.time - 6.0).abs() < 0.01 && k.motion.contrast == 1.4));
        update_look(&mut p, c, |l| {
            l.chroma.enabled = true;
            l.chroma.color = "#00ff00".into();
        });
        assert!(p.clip(c).unwrap().transform.as_ref().unwrap().chroma.enabled);
    }
}
