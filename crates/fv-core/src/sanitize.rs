//! Keeps edited values in a sensible range. Edits call these after the user's change is applied.

use crate::model::look::{ChromaKey, Crop, EnhanceSettings};
use crate::model::overlay::OverlayProps;
use crate::model::style::EffectsStyle;
use crate::model::transform::VideoTransform;
use crate::util::clamp;

/// Degrees in the range -180 to 180.
pub fn clean_rotation(degrees: f64) -> f64 {
    let turned = (((degrees + 180.0) % 360.0) + 360.0) % 360.0 - 180.0;
    (turned * 100.0).round() / 100.0
}

/// Which edge differs between two crops (the one the user just edited), if any.
pub fn changed_edge(before: &Crop, after: &Crop) -> Option<Edge> {
    if before.left != after.left {
        Some(Edge::Left)
    } else if before.top != after.top {
        Some(Edge::Top)
    } else if before.right != after.right {
        Some(Edge::Right)
    } else if before.bottom != after.bottom {
        Some(Edge::Bottom)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

/// Each edge 0 to 90%, and left + right (and top + bottom) never cut away everything.
/// `changed` is the edge just edited: the other one gives way.
pub fn clean_crop(crop: &Crop, changed: Option<Edge>) -> Crop {
    let mut c = Crop {
        left: clamp(crop.left, 0.0, 0.9),
        top: clamp(crop.top, 0.0, 0.9),
        right: clamp(crop.right, 0.0, 0.9),
        bottom: clamp(crop.bottom, 0.0, 0.9),
    };
    if c.left + c.right > 0.9 {
        if changed == Some(Edge::Left) {
            c.left = 0.9 - c.right;
        } else {
            c.right = 0.9 - c.left;
        }
    }
    if c.top + c.bottom > 0.9 {
        if changed == Some(Edge::Top) {
            c.top = 0.9 - c.bottom;
        } else {
            c.bottom = 0.9 - c.top;
        }
    }
    c
}

pub fn clean_effects(fx: &mut EffectsStyle) {
    fx.shadow_opacity = clamp(fx.shadow_opacity, 0.0, 1.0);
    fx.glow_opacity = clamp(fx.glow_opacity, 0.0, 1.0);
    fx.shadow_blur = clamp(fx.shadow_blur, 0.0, 0.15);
    fx.shadow_distance = clamp(fx.shadow_distance, 0.0, 0.15);
    fx.glow_size = clamp(fx.glow_size, 0.0, 0.15);
    fx.shadow_angle = ((fx.shadow_angle % 360.0) + 360.0) % 360.0;
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub fn clean_chroma(c: &mut ChromaKey) {
    c.color = if is_hex_color(&c.color) { c.color.to_lowercase() } else { "#00ff00".into() };
    c.similarity = clamp(c.similarity, 0.0, 1.0);
    c.softness = clamp(c.softness, 0.0, 1.0);
}

pub fn clean_enhance(e: &mut EnhanceSettings) {
    e.denoise = e.denoise.min(3);
    e.sharpen = clamp(e.sharpen, 0.0, 1.0);
    e.brightness = clamp(e.brightness, -1.0, 1.0);
    e.contrast = clamp(e.contrast, 0.0, 2.0);
    e.saturation = clamp(e.saturation, 0.0, 3.0);
}

pub const MIN_VIDEO_SCALE: f64 = 0.05;
pub const MAX_VIDEO_SCALE: f64 = 10.0;

/// Clean a video transform after an edit. `old` is how it was before (to know which crop edge changed).
pub fn clean_transform(old: &VideoTransform, next: &mut VideoTransform, clip_duration: f64) {
    next.x = clamp(next.x, 0.0, 1.0);
    next.y = clamp(next.y, 0.0, 1.0);
    next.scale = clamp(next.scale, MIN_VIDEO_SCALE, MAX_VIDEO_SCALE);
    next.opacity = clamp(next.opacity, 0.0, 1.0);
    next.rotation = clean_rotation(next.rotation);
    next.crop = clean_crop(&next.crop, changed_edge(&old.crop, &next.crop));
    next.animation.in_duration = clamp(next.animation.in_duration, 0.0, clip_duration);
    next.animation.out_duration = clamp(next.animation.out_duration, 0.0, clip_duration);
    clean_effects(&mut next.effects);
    clean_enhance(&mut next.enhance);
    clean_chroma(&mut next.chroma);
}

/// Clean a text / picture / shape overlay after an edit.
pub fn clean_overlay(old: &OverlayProps, next: &mut OverlayProps, clip_duration: f64) {
    // What kind of overlay it is can't change.
    if old.text.is_none() || next.text.is_none() {
        next.text = old.text.clone();
    }
    if old.shape.is_none() || next.shape.is_none() {
        next.shape = old.shape.clone();
    }
    next.x = clamp(next.x, 0.0, 1.0);
    next.y = clamp(next.y, 0.0, 1.0);
    next.width = clamp(next.width, 0.02, 8.0);
    next.aspect = if next.text.is_some() { 0.0 } else { clamp(next.aspect, 0.05, 20.0) };
    next.opacity = clamp(next.opacity, 0.0, 1.0);
    next.rotation = clean_rotation(next.rotation);
    next.crop = clean_crop(&next.crop, changed_edge(&old.crop, &next.crop));
    next.animation.in_duration = clamp(next.animation.in_duration, 0.0, clip_duration);
    next.animation.out_duration = clamp(next.animation.out_duration, 0.0, clip_duration);
    clean_effects(&mut next.effects);
    clean_chroma(&mut next.chroma);
    if let Some(t) = &mut next.text {
        t.font_size = clamp(t.font_size, 0.01, 0.5);
    }
    if let Some(s) = &mut next.shape {
        s.border_width = clamp(s.border_width, 0.001, 0.2);
        s.border_opacity = clamp(s.border_opacity, 0.0, 1.0);
        s.fill_opacity = clamp(s.fill_opacity, 0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_wraps() {
        assert_eq!(clean_rotation(190.0), -170.0);
        assert_eq!(clean_rotation(-190.0), 170.0);
        assert_eq!(clean_rotation(720.0), 0.0);
        assert_eq!(clean_rotation(12.3456), 12.35);
    }

    #[test]
    fn crop_edges_give_way_to_the_edited_one() {
        let c = Crop { left: 0.6, right: 0.6, top: 0.0, bottom: 0.0 };
        let out = clean_crop(&c, Some(Edge::Left));
        assert!((out.left - 0.3).abs() < 1e-12 && out.right == 0.6);
        let out = clean_crop(&c, Some(Edge::Right));
        assert!(out.left == 0.6 && (out.right - 0.3).abs() < 1e-12);
        assert_eq!(clean_crop(&Crop { left: 2.0, ..Default::default() }, None).left, 0.9);
    }

    #[test]
    fn chroma_colour_is_checked() {
        let mut c = ChromaKey { color: "nonsense".into(), similarity: 3.0, ..Default::default() };
        clean_chroma(&mut c);
        assert_eq!((c.color.as_str(), c.similarity), ("#00ff00", 1.0));
        c.color = "#AABBCC".into();
        clean_chroma(&mut c);
        assert_eq!(c.color, "#aabbcc");
    }
}
