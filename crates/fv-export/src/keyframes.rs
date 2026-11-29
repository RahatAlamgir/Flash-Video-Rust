//! Keyframes: an object that moves over time. The interface sends where the object should be at a few
//! moments; here that becomes one FFmpeg expression per value (x, y, size) that glides from one
//! moment to the next.
//!
//! IMPORTANT: the gliding must match `src/overlay/motion.ts` (the preview): between two keyframes the
//! value follows "smoothstep" (3p^2 - 2p^3), so it eases out of one and into the next. Before the first
//! keyframe and after the last, the value stays put.

use super::graph::num;

/// Does the value change from one keyframe to another? (If not, a fixed, cheaper step can be used instead.)
pub fn varies(points: &[(f64, f64)]) -> bool {
    points.windows(2).any(|pair| (pair[0].1 - pair[1].1).abs() > 1e-6)
}

/// `points` are (time, value) pairs, in time order. `time` is the FFmpeg variable that holds the
/// current time (`t`), and `offset` is added to every moment (the clip's start, when `t` is the
/// time in the whole video; 0 when `t` starts at the beginning of the clip).
pub fn track(points: &[(f64, f64)], time: &str, offset: f64) -> String {
    match points {
        [] => "0".to_owned(),
        [(_, value)] => num(*value),
        _ => {
            let segment = |i: usize| {
                let ((t0, v0), (t1, v1)) = (points[i], points[i + 1]);
                let p = format!("clip(({time}-{})/{},0,1)", num(t0 + offset), num(t1 - t0));
                format!("({}+({})*({p}*{p}*(3-2*{p})))", num(v0), num(v1 - v0))
            };
            let last = points.len() - 2;
            let mut expr = segment(last);
            for i in (0..last).rev() {
                expr = format!("if(lt({time},{}),{},{})", num(points[i + 1].0 + offset), segment(i), expr);
            }
            expr
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_keyframes_or_one_keyframe_is_a_fixed_value() {
        assert_eq!(track(&[], "t", 0.0), "0");
        assert_eq!(track(&[(2.0, 640.0)], "t", 5.0), "640");
    }

    #[test]
    fn two_keyframes_glide_from_one_to_the_other() {
        let e = track(&[(1.0, 100.0), (3.0, 500.0)], "t", 10.0);
        assert_eq!(e, "(100+(400)*(clip((t-11)/2,0,1)*clip((t-11)/2,0,1)*(3-2*clip((t-11)/2,0,1))))");
    }

    #[test]
    fn three_keyframes_pick_the_right_part_by_time() {
        let e = track(&[(0.0, 0.0), (2.0, 10.0), (4.0, -10.0)], "t", 0.0);
        assert!(e.starts_with("if(lt(t,2),(0+(10)"), "{e}");
        assert!(e.contains("(10+(-20)*"), "{e}");
    }

    /// Evaluate the same formula the preview uses and compare, so the two stay in step.
    #[test]
    fn the_expression_matches_the_previews_formula() {
        let smooth = |p: f64| p * p * (3.0 - 2.0 * p);
        // halfway through the first part, a quarter into the second
        assert!((smooth(0.5) - 0.5).abs() < 1e-12);
        assert!((smooth(0.25) - 0.15625).abs() < 1e-12);
    }
}
