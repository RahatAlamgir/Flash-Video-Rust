//! Trimming a clip's edges.

use crate::ids::ClipId;
use crate::model::asset::AssetKind;
use crate::model::clip::ClipKind;
use crate::model::project::Project;
use crate::timeline::math::{MAX_OVERLAY_SECONDS, MIN_CLIP_SOURCE, neighbor_limits};
use crate::util::clamp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimEdge {
    In,
    Out,
}

/// Trim one edge of a clip to a point in the source file. The other edge stays put on the timeline,
/// and the clip can't grow into a neighbour. Keyframes keep their moments when the front moves.
pub fn trim_clip_edge(p: &mut Project, id: ClipId, edge: TrimEdge, source_time: f64) {
    let Some(clip) = p.clip(id).cloned() else { return };
    let asset = clip.asset_id.and_then(|a| p.asset(a));
    // Text and shapes have no file; their "source" is as long as the longest allowed overlay.
    if asset.is_none() && !matches!(clip.kind, ClipKind::Text | ClipKind::Shape) {
        return;
    }
    let has_real_length = matches!(clip.kind, ClipKind::Video | ClipKind::Audio);
    let source_length = match asset {
        Some(a) if has_real_length && a.kind != AssetKind::Image => a.duration,
        _ => MAX_OVERLAY_SECONDS,
    };
    let limits = neighbor_limits(&p.clips, &clip);

    let (mut in_point, mut out_point, mut start) = (clip.in_point, clip.out_point, clip.start);
    match edge {
        TrimEdge::In => {
            in_point = clamp(source_time, 0.0, out_point - MIN_CLIP_SOURCE);
            start = clip.start + (in_point - clip.in_point) / clip.speed;
            if start < limits.min_start {
                start = limits.min_start;
                in_point = clip.in_point + (start - clip.start) * clip.speed;
            }
        }
        TrimEdge::Out => {
            out_point = clamp(source_time, in_point + MIN_CLIP_SOURCE, source_length);
            if start + (out_point - in_point) / clip.speed > limits.max_end {
                out_point = in_point + (limits.max_end - start) * clip.speed;
            }
        }
    }
    let shift = start - clip.start;
    if let Some(c) = p.clip_mut(id) {
        c.in_point = in_point;
        c.out_point = out_point;
        c.start = start;
        if shift != 0.0 {
            for k in &mut c.keyframes {
                k.time -= shift;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::add::add_text_clip;
    use crate::test_support::*;

    #[test]
    fn trimming_the_front_moves_the_start_and_keeps_the_end() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let c = put_on_timeline(&mut p, a, 0, 5.0);
        trim_clip_edge(&mut p, c, TrimEdge::In, 3.0);
        let clip = p.clip(c).unwrap();
        assert_eq!((clip.start, clip.in_point, clip.end()), (8.0, 3.0, 15.0));
    }

    #[test]
    fn trimming_the_end_cannot_pass_the_file_or_a_neighbour() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let c = put_on_timeline(&mut p, a, 0, 0.0);
        trim_clip_edge(&mut p, c, TrimEdge::Out, 4.0);
        assert_eq!(p.clip(c).unwrap().end(), 4.0);
        trim_clip_edge(&mut p, c, TrimEdge::Out, 99.0);
        assert_eq!(p.clip(c).unwrap().end(), 10.0, "the file is 10 s long");

        trim_clip_edge(&mut p, c, TrimEdge::Out, 4.0);
        put_on_timeline(&mut p, a, 0, 6.0);
        trim_clip_edge(&mut p, c, TrimEdge::Out, 99.0);
        assert_eq!(p.clip(c).unwrap().end(), 6.0, "stops at the neighbour");
    }

    #[test]
    fn front_cannot_pass_the_previous_clip() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        put_on_timeline(&mut p, a, 0, 0.0);
        let c = put_on_timeline(&mut p, a, 0, 10.0);
        trim_clip_edge(&mut p, c, TrimEdge::In, 2.0);
        trim_clip_edge(&mut p, c, TrimEdge::In, 0.0);
        assert_eq!(p.clip(c).unwrap().start, 10.0);
    }

    #[test]
    fn minimum_length_is_kept() {
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let c = put_on_timeline(&mut p, a, 0, 0.0);
        trim_clip_edge(&mut p, c, TrimEdge::Out, 0.0);
        assert!((p.clip(c).unwrap().out_point - 0.1).abs() < 1e-12);
    }

    #[test]
    fn keyframes_keep_their_moments_when_the_front_moves() {
        use crate::model::keyframe::Keyframe;
        use crate::motion::keyframes::base_motion;
        let mut p = Project::default();
        let a = add_test_video(&mut p, 10.0);
        let c = put_on_timeline(&mut p, a, 0, 0.0);
        let m = base_motion(p.clip(c).unwrap());
        p.clip_mut(c).unwrap().keyframes = vec![Keyframe { time: 5.0, motion: m }];
        trim_clip_edge(&mut p, c, TrimEdge::In, 2.0);
        assert_eq!(p.clip(c).unwrap().keyframes[0].time, 3.0);
    }

    #[test]
    fn text_can_be_stretched_long() {
        let mut p = Project::default();
        let t = add_text_clip(&mut p, 0.0);
        trim_clip_edge(&mut p, t, TrimEdge::Out, 60.0);
        assert_eq!(p.clip(t).unwrap().duration(), 60.0);
    }
}
