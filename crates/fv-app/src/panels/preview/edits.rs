//! What dragging does to the project. With keyframes a change goes into the keyframe at the playhead; without,
//! into the object's own settings.

use super::view::Start;
use fv_core::edit::keyframes::change_at_playhead;
use fv_core::edit::update::{update_overlay, update_video_transform};
use fv_core::ids::ClipId;
use fv_core::model::clip::ClipKind;
use fv_core::model::project::Project;

fn is_video(p: &Project, id: ClipId) -> bool {
    p.clip(id).is_some_and(|c| c.kind == ClipKind::Video)
}

pub fn set_position(p: &mut Project, id: ClipId, x: f64, y: f64, playhead: f64) {
    if change_at_playhead(p, id, playhead, |m| {
        m.x = x;
        m.y = y;
    }) {
        return;
    }
    if is_video(p, id) {
        update_video_transform(p, id, |t| {
            t.x = x;
            t.y = y;
        });
    } else {
        update_overlay(p, id, |o| {
            o.x = x;
            o.y = y;
        });
    }
}

pub fn set_rotation(p: &mut Project, id: ClipId, degrees: f64, playhead: f64) {
    if change_at_playhead(p, id, playhead, |m| m.rotation = degrees) {
        return;
    }
    if is_video(p, id) {
        update_video_transform(p, id, |t| t.rotation = degrees);
    } else {
        update_overlay(p, id, |o| o.rotation = degrees);
    }
}

/// Make the object `factor` times as big as it was when the drag began.
pub fn scale_from_start(p: &mut Project, id: ClipId, start: &Start, factor: f64) {
    if change_at_playhead(p, id, start.playhead, |m| m.scale = start.motion_scale * factor) {
        return;
    }
    if start.is_video {
        update_video_transform(p, id, |t| t.scale = start.base_scale * factor);
    } else {
        update_overlay(p, id, |o| {
            o.width = start.width * factor;
            if let Some(t) = &mut o.text {
                t.font_size = start.font_size * factor;
            }
        });
    }
}

/// Stretch a picture, shape or text sideways: for text this moves where the lines wrap.
pub fn set_width(p: &mut Project, id: ClipId, width: f64) {
    update_overlay(p, id, |o| o.width = width);
}

/// Stretch a picture or shape up or down: its width stays, its shape changes.
pub fn set_aspect(p: &mut Project, id: ClipId, aspect: f64) {
    update_overlay(p, id, |o| o.aspect = aspect);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;
    use fv_core::edit::add::{Placement, add_clip_from_asset, add_shape_clip, add_text_clip};
    use fv_core::edit::keyframes::toggle_keyframe_at_playhead;
    use fv_core::model::asset::{AssetKind, MediaAsset};

    fn start_of(p: &Project, id: ClipId, playhead: f64) -> Start {
        let c = p.clip(id).unwrap();
        let m = fv_core::motion::keyframes::motion_at(c, playhead - c.start);
        Start {
            motion_scale: m.scale,
            base_scale: c.transform.as_ref().map_or(1.0, |t| t.scale),
            width: c.overlay.as_ref().map_or(0.0, |o| o.width),
            font_size: c.overlay.as_ref().and_then(|o| o.text.as_ref()).map_or(0.0, |t| t.font_size),
            keyed: !c.keyframes.is_empty(),
            is_text: c.kind == ClipKind::Text,
            is_video: c.kind == ClipKind::Video,
            center: pos2(0.0, 0.0),
            rotation_degrees: 0.0,
            playhead,
        }
    }

    fn video() -> (Project, ClipId) {
        let mut p = Project::default();
        let a = p.new_asset_id();
        p.assets.push(MediaAsset { id: a, kind: AssetKind::Video, has_audio: false, name: "v".into(), path: "C:/v".into(), fps: 25.0, duration: 10.0, width: 1920, height: 1080, size: 1 });
        let c = add_clip_from_asset(&mut p, a, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap();
        (p, c)
    }

    #[test]
    fn a_video_moves_by_its_own_settings() {
        let (mut p, c) = video();
        set_position(&mut p, c, 0.3, 0.7, 1.0);
        let t = p.clip(c).unwrap().transform.clone().unwrap();
        assert_eq!((t.x, t.y), (0.3, 0.7));
        assert!(p.clip(c).unwrap().keyframes.is_empty());
    }

    #[test]
    fn with_keyframes_the_change_goes_into_the_keyframe_at_the_playhead() {
        let (mut p, c) = video();
        toggle_keyframe_at_playhead(&mut p, c, 2.0);
        set_position(&mut p, c, 0.2, 0.2, 4.0);
        let clip = p.clip(c).unwrap();
        assert_eq!(clip.keyframes.len(), 2, "a keyframe was made at 4 s");
        assert_eq!(clip.transform.as_ref().unwrap().x, 0.5, "the fixed setting is untouched");
        let k = clip.keyframes.iter().find(|k| (k.time - 4.0).abs() < 0.01).unwrap();
        assert_eq!((k.motion.x, k.motion.y), (0.2, 0.2));
    }

    #[test]
    fn scaling_is_always_measured_from_where_the_drag_began() {
        let (mut p, c) = video();
        let start = start_of(&p, c, 1.0);
        scale_from_start(&mut p, c, &start, 2.0);
        scale_from_start(&mut p, c, &start, 1.5);
        assert_eq!(p.clip(c).unwrap().transform.as_ref().unwrap().scale, 1.5, "not 3.0");
    }

    #[test]
    fn scaling_text_changes_its_width_and_font_together() {
        let mut p = Project::default();
        let c = add_text_clip(&mut p, 0.0);
        let before = p.clip(c).unwrap().overlay.clone().unwrap();
        let start = start_of(&p, c, 0.5);
        scale_from_start(&mut p, c, &start, 1.5);
        let after = p.clip(c).unwrap().overlay.clone().unwrap();
        assert!(after.width > before.width);
        assert!(after.text.unwrap().font_size > before.text.unwrap().font_size);
    }

    #[test]
    fn rotation_and_stretching() {
        let mut p = Project::default();
        let s = add_shape_clip(&mut p, 0.0);
        set_rotation(&mut p, s, 45.0, 0.0);
        set_width(&mut p, s, 0.5);
        set_aspect(&mut p, s, 2.0);
        let o = p.clip(s).unwrap().overlay.clone().unwrap();
        assert_eq!((o.rotation, o.width, o.aspect), (45.0, 0.5, 2.0));
    }
}
