//! Tracks and the canvas size.

use crate::model::canvas::{Canvas, MAX_CANVAS, MIN_CANVAS, make_even};
use crate::model::project::Project;
use crate::timeline::math::MAX_TRACKS;

pub fn add_track(p: &mut Project) -> bool {
    if p.track_count < MAX_TRACKS {
        p.track_count += 1;
        true
    } else {
        false
    }
}

/// Remove the top track, but only if nothing is on it.
pub fn remove_top_track(p: &mut Project) -> bool {
    if p.track_count <= 1 || p.clips.iter().any(|c| c.track == p.track_count - 1) {
        return false;
    }
    p.track_count -= 1;
    true
}

/// Set the canvas to an exact size (kept even, within limits).
pub fn set_canvas_size(p: &mut Project, width: u32, height: u32) {
    p.canvas = Some(Canvas {
        width: make_even(width.clamp(MIN_CANVAS, MAX_CANVAS)),
        height: make_even(height.clamp(MIN_CANVAS, MAX_CANVAS)),
    });
}

/// Go back to following the first video clip.
pub fn use_automatic_canvas(p: &mut Project) {
    p.canvas = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::canvas::{CANVAS_PRESETS, describe_aspect};
    use crate::test_support::*;

    #[test]
    fn tracks_have_limits() {
        let mut p = Project::default();
        while add_track(&mut p) {}
        assert_eq!(p.track_count, 8);
        let a = add_test_video(&mut p, 5.0);
        put_on_timeline(&mut p, a, 7, 0.0);
        assert!(!remove_top_track(&mut p), "a clip is on the top track");
        p.clips.clear();
        while remove_top_track(&mut p) {}
        assert_eq!(p.track_count, 1);
    }

    #[test]
    fn canvas_follows_the_first_video_until_set() {
        let mut p = Project::default();
        assert_eq!((p.canvas_size().width, p.canvas_size().height), (1920, 1080));
        let a = add_test_asset(&mut p, crate::model::asset::AssetKind::Video, 5.0, 1281, 721, false);
        put_on_timeline(&mut p, a, 0, 0.0);
        assert_eq!((p.canvas_size().width, p.canvas_size().height), (1280, 720), "made even");
        set_canvas_size(&mut p, 99999, 10);
        assert_eq!((p.canvas_size().width, p.canvas_size().height), (7680, 64));
        use_automatic_canvas(&mut p);
        assert_eq!(p.canvas_size().width, 1280);
    }

    #[test]
    fn sizes_are_named_by_the_short_side() {
        let mut p = Project::default();
        assert_eq!(p.frame_size_for_short_side(720), Canvas { width: 1280, height: 720 });
        set_canvas_size(&mut p, 1080, 1920);
        assert_eq!(p.frame_size_for_short_side(720), Canvas { width: 720, height: 1280 });
    }

    #[test]
    fn aspect_names() {
        assert_eq!(describe_aspect(1920, 1080), "16:9");
        assert_eq!(describe_aspect(1080, 1920), "9:16");
        assert_eq!(describe_aspect(1080, 1080), "1:1");
        assert_eq!(describe_aspect(2560, 1080), "2.37:1");
        assert_eq!(CANVAS_PRESETS.len(), 6);
    }
}
