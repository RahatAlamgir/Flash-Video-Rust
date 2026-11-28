//! Lining up and sizing objects on the canvas: align, fit, fill, reset. Works for videos, text, pictures, shapes.

use super::keyframes::set_keyframe;
use super::update::{update_overlay, update_video_transform};
use crate::ids::ClipId;
use crate::model::clip::{Clip, ClipKind};
use crate::model::project::Project;
use crate::model::style::TextStyle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignTo {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

/// Measures text. The core has no fonts, so whoever draws text (fv-render) provides this.
pub trait TextMetrics {
    /// Size in pixels (width, height) of the text drawn on a canvas of `canvas_w` x `canvas_h`,
    /// wrapping at `width` (a fraction of the canvas width).
    fn text_size(&self, style: &TextStyle, width: f64, canvas_w: f64, canvas_h: f64) -> (f64, f64);
}

fn is_picture_like(clip: &Clip) -> bool {
    matches!(clip.kind, ClipKind::Image | ClipKind::Shape)
}

/// Can this clip be moved and sized on the canvas? (Detached sounds can't.)
pub fn is_canvas_object(clip: &Clip) -> bool {
    clip.kind != ClipKind::Audio
}

/// How big the object is, as fractions of the canvas (1 = as wide / tall as the canvas).
fn object_size(p: &Project, clip: &Clip, metrics: &dyn TextMetrics) -> Option<(f64, f64)> {
    let canvas = p.canvas_size();
    let (w, h) = (f64::from(canvas.width), f64::from(canvas.height));
    match (clip.kind, &clip.transform, &clip.overlay) {
        (ClipKind::Video, Some(t), _) => {
            let asset = p.asset(clip.asset_id?)?;
            let (aw, ah) = (f64::from(asset.width), f64::from(asset.height));
            let fit = (w / aw).min(h / ah) * t.scale;
            Some((aw * fit / w, ah * fit / h))
        }
        (_, _, Some(o)) if is_picture_like(clip) => Some((o.width, o.width * w / o.aspect / h)),
        (ClipKind::Text, _, Some(o)) => {
            let (bw, bh) = metrics.text_size(o.text.as_ref()?, o.width, w, h);
            Some((bw / w, bh / h))
        }
        _ => None,
    }
}

fn position(clip: &Clip) -> Option<(f64, f64)> {
    match (clip.kind, &clip.transform, &clip.overlay) {
        (ClipKind::Video, Some(t), _) => Some((t.x, t.y)),
        (_, _, Some(o)) => Some((o.x, o.y)),
        _ => None,
    }
}

/// With keyframes the object is placed for the moment the playhead is at.
fn set_position(p: &mut Project, id: ClipId, x: f64, y: f64, playhead: f64) {
    let Some(clip) = p.clip(id) else { return };
    if !clip.keyframes.is_empty() {
        let local = playhead - clip.start;
        set_keyframe(p, id, local, |m| {
            m.x = x;
            m.y = y;
        });
    } else if clip.kind == ClipKind::Video {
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

/// Move the object so its edge (or centre) meets the canvas edge (or centre).
pub fn align_clip(p: &mut Project, id: ClipId, to: AlignTo, metrics: &dyn TextMetrics, playhead: f64) {
    let Some(clip) = p.clip(id) else { return };
    let (Some((w, h)), Some((mut x, mut y))) = (object_size(p, clip, metrics), position(clip)) else { return };
    match to {
        AlignTo::Left => x = w / 2.0,
        AlignTo::Right => x = 1.0 - w / 2.0,
        AlignTo::Center => x = 0.5,
        AlignTo::Top => y = h / 2.0,
        AlignTo::Bottom => y = 1.0 - h / 2.0,
        AlignTo::Middle => y = 0.5,
    }
    set_position(p, id, x, y, playhead);
}

/// Centre the object and make it as big as it can be while staying fully inside the canvas.
pub fn fit_to_canvas(p: &mut Project, id: ClipId, metrics: &dyn TextMetrics) {
    let Some(clip) = p.clip(id).cloned() else { return };
    let canvas = p.canvas_size();
    let (w, h) = (f64::from(canvas.width), f64::from(canvas.height));
    if clip.kind == ClipKind::Video {
        update_video_transform(p, id, |t| {
            t.x = 0.5;
            t.y = 0.5;
            t.scale = 1.0; // a video's normal size already fits
        });
    } else if let (true, Some(o)) = (is_picture_like(&clip), &clip.overlay) {
        let width = (o.aspect * h / w).min(1.0); // the width at which the picture touches the canvas on its longer side
        update_overlay(p, id, |o| {
            o.x = 0.5;
            o.y = 0.5;
            o.width = width;
        });
    } else if clip.kind == ClipKind::Text
        && let Some((sw, sh)) = object_size(p, &clip, metrics)
    {
        let factor = (1.0 / sw).min(1.0 / sh);
        update_overlay(p, id, |o| {
            o.x = 0.5;
            o.y = 0.5;
            o.width *= factor;
            if let Some(t) = &mut o.text {
                t.font_size *= factor;
            }
        });
    }
}

/// Centre the object and make it cover the whole canvas (parts that stick out are cropped).
pub fn fill_canvas(p: &mut Project, id: ClipId) {
    let Some(clip) = p.clip(id).cloned() else { return };
    let canvas = p.canvas_size();
    let (w, h) = (f64::from(canvas.width), f64::from(canvas.height));
    if clip.kind == ClipKind::Video {
        let Some(asset) = clip.asset_id.and_then(|a| p.asset(a)) else { return };
        let across = w / f64::from(asset.width);
        let down = h / f64::from(asset.height);
        let scale = across.max(down) / across.min(down);
        update_video_transform(p, id, |t| {
            t.x = 0.5;
            t.y = 0.5;
            t.scale = scale;
        });
    } else if let (true, Some(o)) = (is_picture_like(&clip), &clip.overlay) {
        let width = (o.aspect * h / w).max(1.0);
        update_overlay(p, id, |o| {
            o.x = 0.5;
            o.y = 0.5;
            o.width = width;
        });
    }
}

/// Put the object back in the middle (and, for a video, back to its normal size).
pub fn reset_placement(p: &mut Project, id: ClipId, playhead: f64) {
    let Some(clip) = p.clip(id) else { return };
    if !clip.keyframes.is_empty() {
        let local = playhead - clip.start;
        set_keyframe(p, id, local, |m| {
            m.x = 0.5;
            m.y = 0.5;
            m.scale = 1.0;
        });
    } else if clip.kind == ClipKind::Video {
        update_video_transform(p, id, |t| {
            t.x = 0.5;
            t.y = 0.5;
            t.scale = 1.0;
        });
    } else {
        update_overlay(p, id, |o| {
            o.x = 0.5;
            o.y = 0.5;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::add::{add_clip_from_asset, add_shape_clip, add_text_clip};
    use crate::model::asset::AssetKind;
    use crate::test_support::*;

    /// Pretends every letter is 10 px wide and 20 px tall, one line, ignoring wrapping.
    struct Stub;
    impl TextMetrics for Stub {
        fn text_size(&self, style: &TextStyle, _width: f64, _w: f64, _h: f64) -> (f64, f64) {
            (style.text.chars().count() as f64 * 10.0, 20.0)
        }
    }

    #[test]
    fn video_aligns_by_its_fitted_size() {
        let mut p = Project::default();
        // a square video on a 16:9 canvas: fits by height, so it is 1080/1920 = 0.5625 of the width
        let a = add_test_asset(&mut p, AssetKind::Video, 5.0, 1000, 1000, true);
        let b = add_test_video(&mut p, 5.0);
        put_on_timeline(&mut p, b, 0, 0.0); // first video: canvas follows it (1920x1080)
        let sq = put_on_timeline(&mut p, a, 1, 0.0);
        align_clip(&mut p, sq, AlignTo::Left, &Stub, 0.0);
        let t = p.clip(sq).unwrap().transform.as_ref().unwrap();
        assert!((t.x - 0.28125).abs() < 1e-9, "x = {}", t.x);
        align_clip(&mut p, sq, AlignTo::Bottom, &Stub, 0.0);
        let t = p.clip(sq).unwrap().transform.as_ref().unwrap();
        assert!((t.y - 0.5).abs() < 1e-9, "full height already: y = {}", t.y);
    }

    #[test]
    fn fit_and_fill_a_video() {
        let mut p = Project::default();
        let wide = add_test_video(&mut p, 5.0);
        put_on_timeline(&mut p, wide, 0, 0.0); // canvas 1920x1080
        let a = add_test_asset(&mut p, AssetKind::Video, 5.0, 1000, 1000, true);
        let sq = put_on_timeline(&mut p, a, 1, 0.0);
        fill_canvas(&mut p, sq);
        // across = 1.92, down = 1.08: cover needs the larger over the smaller
        let s = p.clip(sq).unwrap().transform.as_ref().unwrap().scale;
        assert!((s - 1.92 / 1.08).abs() < 1e-9);
        fit_to_canvas(&mut p, sq, &Stub);
        assert_eq!(p.clip(sq).unwrap().transform.as_ref().unwrap().scale, 1.0);
    }

    #[test]
    fn pictures_fit_and_fill_by_their_own_shape() {
        let mut p = Project::default(); // canvas falls back to 1920x1080
        let a = add_test_asset(&mut p, AssetKind::Image, 3600.0, 1000, 1000, false);
        let c = add_clip_from_asset(&mut p, a, None, 0.0).unwrap();
        fit_to_canvas(&mut p, c, &Stub);
        assert!((p.clip(c).unwrap().overlay.as_ref().unwrap().width - 0.5625).abs() < 1e-9);
        fill_canvas(&mut p, c);
        assert_eq!(p.clip(c).unwrap().overlay.as_ref().unwrap().width, 1.0);
    }

    #[test]
    fn text_aligns_and_fits_using_the_metrics() {
        let mut p = Project::default(); // 1920x1080, "Your text" = 9 letters = 90 x 20 px
        let t = add_text_clip(&mut p, 0.0);
        align_clip(&mut p, t, AlignTo::Right, &Stub, 0.0);
        let x = p.clip(t).unwrap().overlay.as_ref().unwrap().x;
        assert!((x - (1.0 - 45.0 / 1920.0)).abs() < 1e-9);
        fit_to_canvas(&mut p, t, &Stub);
        let o = p.clip(t).unwrap().overlay.as_ref().unwrap();
        // limited by the width (1920/90 = 21.3x bigger), but the font size is capped at 0.5 of the frame height
        assert_eq!(o.text.as_ref().unwrap().font_size, 0.5);
        assert_eq!((o.x, o.y), (0.5, 0.5));
    }

    #[test]
    fn with_keyframes_the_position_goes_into_a_keyframe() {
        let mut p = Project::default();
        let s = add_shape_clip(&mut p, 0.0);
        set_keyframe(&mut p, s, 0.0, |_| {});
        reset_placement(&mut p, s, 2.0);
        let clip = p.clip(s).unwrap();
        assert_eq!(clip.keyframes.len(), 2);
        assert_eq!(clip.overlay.as_ref().unwrap().x, 0.5);
        align_clip(&mut p, s, AlignTo::Left, &Stub, 3.0);
        assert!(p.clip(s).unwrap().keyframes.last().unwrap().motion.x < 0.5);
    }
}
