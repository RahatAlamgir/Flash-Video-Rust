//! Where a dropped or moved clip may really land: sticking to edges, never overlapping.

use super::math::clips_on_track;
use crate::ids::ClipId;
use crate::model::clip::Clip;
use crate::util::EPS;

/// Work out where a clip of `duration` can go on `track` when the user wants it at `desired_start`.
/// It sticks to nearby clip edges and `extra_edges` (such as the playhead) within `snap_distance`
/// seconds, and never overlaps another clip on the same track.
pub fn resolve_placement(
    clips: &[Clip],
    track: u32,
    desired_start: f64,
    duration: f64,
    exclude: Option<ClipId>,
    snap_distance: f64,
    extra_edges: &[f64],
) -> f64 {
    let others = clips_on_track(clips, track, exclude);
    let mut start = desired_start.max(0.0);

    if snap_distance > 0.0 {
        let edges: Vec<f64> = std::iter::once(0.0)
            .chain(extra_edges.iter().copied())
            .chain(others.iter().flat_map(|o| [o.start, o.end()]))
            .collect();
        let mut best = snap_distance;
        let mut snapped = start;
        for edge in edges {
            let start_gap = (start - edge).abs();
            if start_gap < best {
                best = start_gap;
                snapped = edge;
            }
            let end_gap = (start + duration - edge).abs();
            if end_gap < best {
                best = end_gap;
                snapped = edge - duration;
            }
        }
        start = snapped.max(0.0);
    }

    let is_free = |s: f64| others.iter().all(|o| s + duration <= o.start + EPS || s >= o.end() - EPS);
    if is_free(start) {
        return start;
    }

    // Blocked: use the closest free spot, flush against a neighbour.
    std::iter::once(0.0)
        .chain(others.iter().flat_map(|o| [o.end(), o.start - duration]))
        .filter(|&s| s >= 0.0 && is_free(s))
        .min_by(|a, b| (a - start).abs().total_cmp(&(b - start).abs()))
        .unwrap_or(start)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::clip::ClipKind;

    fn clip(id: u64, track: u32, start: f64, len: f64) -> Clip {
        let mut c = Clip::new(ClipId(id), ClipKind::Video, None);
        c.track = track;
        c.start = start;
        c.out_point = len;
        c
    }

    #[test]
    fn free_spot_is_kept() {
        let clips = vec![clip(1, 0, 0.0, 5.0)];
        assert_eq!(resolve_placement(&clips, 0, 7.0, 2.0, None, 0.0, &[]), 7.0);
        assert_eq!(resolve_placement(&clips, 0, -3.0, 2.0, None, 0.0, &[]), 5.0);
    }

    #[test]
    fn snaps_to_clip_edge_and_playhead() {
        let clips = vec![clip(1, 0, 0.0, 5.0)];
        assert_eq!(resolve_placement(&clips, 0, 5.2, 2.0, None, 0.3, &[]), 5.0);
        assert_eq!(resolve_placement(&clips, 0, 8.1, 2.0, None, 0.3, &[10.0]), 8.0);
        // too far: no snapping
        assert_eq!(resolve_placement(&clips, 0, 5.5, 2.0, None, 0.3, &[]), 5.5);
    }

    #[test]
    fn blocked_goes_to_closest_free_spot() {
        let clips = vec![clip(1, 0, 2.0, 4.0)];
        // wants 3.0 (overlaps); nearest free flush spots are 6.0 (after) and 0.0 (before, length 2 fits exactly)
        assert_eq!(resolve_placement(&clips, 0, 3.0, 2.0, None, 0.0, &[]), 0.0);
        assert_eq!(resolve_placement(&clips, 0, 4.5, 2.0, None, 0.0, &[]), 6.0);
    }

    #[test]
    fn moving_clip_ignores_itself() {
        let clips = vec![clip(1, 0, 2.0, 4.0)];
        assert_eq!(resolve_placement(&clips, 0, 3.0, 4.0, Some(ClipId(1)), 0.0, &[]), 3.0);
    }
}
