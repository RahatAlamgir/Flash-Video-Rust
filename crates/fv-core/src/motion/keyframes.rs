//! What a clip looks like at a moment, from its keyframes.
//!
//! Between two keyframes every value eases out of the first and into the second ("smoothstep"), so it starts
//! and stops gently. Before the first keyframe and after the last it stays put. A clip without keyframes
//! just has its fixed settings. The export builds its FFmpeg expressions from this same curve.

use crate::model::clip::{Clip, ClipKind};
use crate::model::keyframe::Motion;
use crate::model::look::Crop;
use crate::util::mix;

/// Gentle start and stop: 0 -> 1 with zero speed at both ends.
pub fn smooth(p: f64) -> f64 {
    p * p * (3.0 - 2.0 * p)
}

/// The clip's fixed settings (what it looks like with no keyframes).
pub fn base_motion(clip: &Clip) -> Motion {
    let (x, y, rotation, opacity, crop, effects) = match (clip.kind, &clip.transform, &clip.overlay) {
        (ClipKind::Video, Some(t), _) => (t.x, t.y, t.rotation, t.opacity, t.crop, Some(&t.effects)),
        (_, _, Some(o)) => (o.x, o.y, o.rotation, o.opacity, o.crop, Some(&o.effects)),
        _ => (0.5, 0.5, 0.0, 1.0, Crop::default(), None),
    };
    let enhance = if clip.kind == ClipKind::Video { clip.transform.as_ref().map(|t| &t.enhance) } else { None };
    Motion {
        x,
        y,
        scale: 1.0,
        rotation,
        opacity,
        volume: clip.volume,
        crop,
        shadow_opacity: effects.map_or(1.0, |e| e.shadow_opacity),
        glow_opacity: effects.map_or(1.0, |e| e.glow_opacity),
        sharpen: enhance.map_or(0.0, |e| e.sharpen),
        brightness: enhance.map_or(0.0, |e| e.brightness),
        contrast: enhance.map_or(1.0, |e| e.contrast),
        saturation: enhance.map_or(1.0, |e| e.saturation),
    }
}

/// Blend two motions: `p` 0 gives `a`, 1 gives `b`.
pub fn blend(a: &Motion, b: &Motion, p: f64) -> Motion {
    Motion {
        x: mix(a.x, b.x, p),
        y: mix(a.y, b.y, p),
        scale: mix(a.scale, b.scale, p),
        rotation: mix(a.rotation, b.rotation, p),
        opacity: mix(a.opacity, b.opacity, p),
        volume: mix(a.volume, b.volume, p),
        crop: Crop {
            left: mix(a.crop.left, b.crop.left, p),
            top: mix(a.crop.top, b.crop.top, p),
            right: mix(a.crop.right, b.crop.right, p),
            bottom: mix(a.crop.bottom, b.crop.bottom, p),
        },
        shadow_opacity: mix(a.shadow_opacity, b.shadow_opacity, p),
        glow_opacity: mix(a.glow_opacity, b.glow_opacity, p),
        sharpen: mix(a.sharpen, b.sharpen, p),
        brightness: mix(a.brightness, b.brightness, p),
        contrast: mix(a.contrast, b.contrast, p),
        saturation: mix(a.saturation, b.saturation, p),
    }
}

/// The clip `local_time` seconds after its start.
pub fn motion_at(clip: &Clip, local_time: f64) -> Motion {
    let keys = &clip.keyframes;
    let (Some(first), Some(last)) = (keys.first(), keys.last()) else {
        return base_motion(clip);
    };
    if local_time <= first.time {
        return first.motion.clone();
    }
    if local_time >= last.time {
        return last.motion.clone();
    }
    let i = keys.iter().rposition(|k| k.time <= local_time).unwrap_or(0);
    let (a, b) = (&keys[i], &keys[i + 1]);
    let p = smooth((local_time - a.time) / (b.time - a.time));
    blend(&a.motion, &b.motion, p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ClipId;
    use crate::model::keyframe::Keyframe;
    use crate::model::transform::VideoTransform;

    fn video() -> Clip {
        let mut c = Clip::new(ClipId(1), ClipKind::Video, None);
        c.transform = Some(VideoTransform::default());
        c.out_point = 10.0;
        c
    }

    #[test]
    fn smooth_curve() {
        assert_eq!(smooth(0.0), 0.0);
        assert_eq!(smooth(0.5), 0.5);
        assert_eq!(smooth(1.0), 1.0);
        assert!((smooth(0.25) - 0.15625).abs() < 1e-12);
    }

    #[test]
    fn no_keyframes_gives_fixed_settings() {
        let mut c = video();
        c.transform.as_mut().unwrap().x = 0.3;
        c.volume = 0.5;
        let m = motion_at(&c, 4.0);
        assert_eq!((m.x, m.volume, m.scale, m.contrast), (0.3, 0.5, 1.0, 1.0));
    }

    #[test]
    fn keyframes_glide_with_easing() {
        let mut c = video();
        let mut a = base_motion(&c);
        a.x = 0.0;
        let mut b = a.clone();
        b.x = 1.0;
        c.keyframes = vec![Keyframe { time: 1.0, motion: a }, Keyframe { time: 3.0, motion: b }];
        assert_eq!(motion_at(&c, 0.0).x, 0.0); // before first
        assert_eq!(motion_at(&c, 1.0).x, 0.0);
        assert_eq!(motion_at(&c, 2.0).x, 0.5); // middle
        assert!((motion_at(&c, 1.5).x - 0.15625).abs() < 1e-12); // quarter way, eased
        assert_eq!(motion_at(&c, 9.0).x, 1.0); // after last
    }
}
