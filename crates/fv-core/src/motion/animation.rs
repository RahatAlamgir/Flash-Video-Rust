//! How text, pictures and videos move when they appear and disappear.
//!
//! The preview and the export both use these numbers (the export builds FFmpeg expressions from the same
//! constants and curves), so this is the ONE place the formulas live.
//!
//! An animation has an "in" half and an "out" half. Each has a progress `p` that is 1 when the
//! object is fully shown and falls towards 0 at the edge of the clip.

use crate::model::look::{AnimationKind, AnimationSettings};

/// How far a slide travels, as a fraction of the frame.
pub const SLIDE_DISTANCE: f64 = 0.25;

/// What the animation does at one moment. Offsets are fractions of the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimationState {
    pub opacity: f64,
    pub dx: f64,
    pub dy: f64,
    pub scale: f64,
}

/// Fast at first, slow at the end.
pub fn ease_out(p: f64) -> f64 {
    1.0 - (1.0 - p).powi(3)
}

/// Overshoots slightly, then settles.
pub fn back_out(p: f64) -> f64 {
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (p - 1.0).powi(3) + c1 * (p - 1.0).powi(2)
}

fn phase(kind: AnimationKind, p: f64) -> AnimationState {
    let mut s = AnimationState { opacity: 1.0, dx: 0.0, dy: 0.0, scale: 1.0 };
    if kind == AnimationKind::None {
        return s;
    }
    s.opacity = p; // everything except "none" fades along the way
    let away = (1.0 - ease_out(p)) * SLIDE_DISTANCE;
    match kind {
        AnimationKind::SlideLeft => s.dx = -away,
        AnimationKind::SlideRight => s.dx = away,
        AnimationKind::SlideUp => s.dy = -away,
        AnimationKind::SlideDown => s.dy = away,
        AnimationKind::Zoom => s.scale = 0.5 + 0.5 * ease_out(p),
        AnimationKind::Pop => s.scale = back_out(p),
        AnimationKind::None | AnimationKind::Fade => {}
    }
    s
}

/// The animation `local_time` seconds into a clip that lasts `duration` seconds.
pub fn animation_at(anim: &AnimationSettings, local_time: f64, duration: f64) -> AnimationState {
    let p_in = if anim.in_kind != AnimationKind::None && anim.in_duration > 0.0 {
        (local_time / anim.in_duration).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let p_out = if anim.out_kind != AnimationKind::None && anim.out_duration > 0.0 {
        ((duration - local_time) / anim.out_duration).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let a = phase(anim.in_kind, p_in);
    let b = phase(anim.out_kind, p_out);
    AnimationState { opacity: a.opacity * b.opacity, dx: a.dx + b.dx, dy: a.dy + b.dy, scale: a.scale * b.scale }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anim(in_kind: AnimationKind, out_kind: AnimationKind) -> AnimationSettings {
        AnimationSettings { in_kind, in_duration: 1.0, out_kind, out_duration: 1.0 }
    }

    #[test]
    fn curves_have_known_values() {
        assert!((ease_out(0.5) - 0.875).abs() < 1e-12);
        assert!((back_out(1.0) - 1.0).abs() < 1e-12);
        assert!(back_out(0.8) > 1.0, "pop overshoots");
    }

    #[test]
    fn none_is_untouched() {
        let s = animation_at(&anim(AnimationKind::None, AnimationKind::None), 0.0, 5.0);
        assert_eq!(s, AnimationState { opacity: 1.0, dx: 0.0, dy: 0.0, scale: 1.0 });
    }

    #[test]
    fn fade_in_and_out() {
        let a = anim(AnimationKind::Fade, AnimationKind::Fade);
        assert_eq!(animation_at(&a, 0.0, 5.0).opacity, 0.0);
        assert_eq!(animation_at(&a, 0.5, 5.0).opacity, 0.5);
        assert_eq!(animation_at(&a, 2.5, 5.0).opacity, 1.0);
        assert_eq!(animation_at(&a, 4.5, 5.0).opacity, 0.5);
        assert_eq!(animation_at(&a, 5.0, 5.0).opacity, 0.0);
    }

    #[test]
    fn slide_starts_off_to_the_side() {
        let a = anim(AnimationKind::SlideLeft, AnimationKind::None);
        let s = animation_at(&a, 0.0, 5.0);
        assert!((s.dx + SLIDE_DISTANCE).abs() < 1e-12);
        assert_eq!(animation_at(&a, 1.0, 5.0).dx, 0.0);
    }

    #[test]
    fn zoom_starts_at_half_size() {
        let a = anim(AnimationKind::Zoom, AnimationKind::None);
        assert_eq!(animation_at(&a, 0.0, 5.0).scale, 0.5);
        assert_eq!(animation_at(&a, 1.0, 5.0).scale, 1.0);
    }
}
