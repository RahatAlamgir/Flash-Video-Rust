//! Sizes and the maths between time, pixels and tracks. Pure functions, so they can be tested.

/// Height of one track row.
pub const TRACK_HEIGHT: f32 = 64.0;
pub const RULER_HEIGHT: f32 = 28.0;
/// Width of the column with the track names.
pub const LABEL_WIDTH: f32 = 56.0;
pub const SCROLLBAR_HEIGHT: f32 = 10.0;

/// Pixels per second.
pub const MIN_ZOOM: f32 = 5.0;
pub const MAX_ZOOM: f32 = 240.0;
pub const DEFAULT_ZOOM: f32 = 60.0;

/// Empty space kept after the last clip, in seconds.
pub const TAIL_SECONDS: f64 = 10.0;
/// How close (pixels) a clip edge must be to stick to another edge.
pub const SNAP_PIXELS: f32 = 10.0;
/// Width of the grab area at each end of a clip, in pixels.
pub const HANDLE_WIDTH: f32 = 8.0;

/// Smallest distance between two ruler labels, in pixels.
const MIN_LABEL_GAP: f32 = 90.0;
const RULER_STEPS: [f64; 12] = [0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0];

/// The wheel zooms by exp(delta * this): one notch (about 50 points) is roughly 5%.
const WHEEL_ZOOM_SPEED: f32 = 0.001;
/// The most one wheel event may count for, so a fast spin cannot jump far.
const MAX_WHEEL_DELTA: f32 = 150.0;

/// Seconds between two labelled ruler marks at this zoom.
pub fn ruler_step(zoom: f32) -> f64 {
    RULER_STEPS.iter().copied().find(|s| *s as f32 * zoom >= MIN_LABEL_GAP).unwrap_or(RULER_STEPS[RULER_STEPS.len() - 1])
}

/// "1:05".
pub fn ruler_label(seconds: f64) -> String {
    let minutes = (seconds / 60.0).floor() as u64;
    let secs = (seconds % 60.0).round() as u64;
    format!("{minutes}:{secs:02}")
}

/// The zoom multiplier for a wheel movement (up = zoom in).
pub fn wheel_zoom_factor(delta_y: f32) -> f32 {
    (delta_y.clamp(-MAX_WHEEL_DELTA, MAX_WHEEL_DELTA) * WHEEL_ZOOM_SPEED).exp()
}

pub fn clamp_zoom(zoom: f32) -> f32 {
    zoom.clamp(MIN_ZOOM, MAX_ZOOM)
}

/// Width of everything that can be scrolled to, in pixels.
pub fn content_width(total_seconds: f64, zoom: f32, visible: f32) -> f32 {
    ((total_seconds + TAIL_SECONDS) as f32 * zoom).max(visible)
}

pub fn clamp_scroll(scroll: f32, content: f32, visible: f32) -> f32 {
    scroll.clamp(0.0, (content - visible).max(0.0))
}

/// The scroll position that keeps the moment under the mouse where it is when the zoom changes.
/// `mouse_x` is the mouse position measured from the left edge of the visible timeline.
pub fn scroll_after_zoom(scroll: f32, mouse_x: f32, old_zoom: f32, new_zoom: f32) -> f32 {
    let time_under_mouse = (mouse_x + scroll) / old_zoom;
    time_under_mouse * new_zoom - mouse_x
}

/// The track under a vertical position measured from the top of the first (top) row. The top track is drawn first.
pub fn track_at(y: f32, track_count: u32) -> u32 {
    let row = (y / TRACK_HEIGHT).floor().max(0.0) as u32;
    (track_count.saturating_sub(1)).saturating_sub(row.min(track_count.saturating_sub(1)))
}

/// Distance from the top of the tracks to the top of `track`'s row.
pub fn track_top(track: u32, track_count: u32) -> f32 {
    (track_count.saturating_sub(1).saturating_sub(track)) as f32 * TRACK_HEIGHT
}

/// How many seconds a clip edge sticks, or 0 when stickiness is off (Alt held).
pub fn snap_seconds(zoom: f32, off: bool) -> f64 {
    if off { 0.0 } else { f64::from(SNAP_PIXELS / zoom) }
}

/// Which frame of a film strip a tile of the clip shows: the one nearest the moment shown in the tile's middle.
pub fn filmstrip_index(count: u32, step: f64, in_point: f64, pixels_per_source_second: f64, tile: u32, tile_width: f32) -> u32 {
    let time = in_point + (f64::from(tile) + 0.5) * f64::from(tile_width) / pixels_per_source_second;
    ((time / step).round().max(0.0) as u32).min(count.saturating_sub(1))
}

/// The loudness (0 to 1) of the source seconds `start..end`, for one bar of the waveform.
pub fn waveform_peak(peaks: &[u8], per_second: u32, start: f64, end: f64) -> f32 {
    let first = ((start * f64::from(per_second)).floor().max(0.0)) as usize;
    let last = ((end * f64::from(per_second)).ceil().max(0.0) as usize).max(first + 1).min(peaks.len());
    let loudest = peaks.get(first..last.max(first)).and_then(|s| s.iter().copied().max()).unwrap_or(0);
    f32::from(loudest) / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruler_labels_are_never_closer_than_the_minimum() {
        for zoom in [5.0, 12.0, 60.0, 240.0] {
            assert!(ruler_step(zoom) as f32 * zoom >= MIN_LABEL_GAP || ruler_step(zoom) == 1800.0);
        }
        assert_eq!(ruler_step(240.0), 0.5);
        assert_eq!(ruler_step(60.0), 2.0);
        assert_eq!(ruler_step(5.0), 30.0);
    }

    #[test]
    fn ruler_label_format() {
        assert_eq!(ruler_label(0.0), "0:00");
        assert_eq!(ruler_label(65.0), "1:05");
        assert_eq!(ruler_label(600.0), "10:00");
    }

    #[test]
    fn wheel_zoom_is_gentle_and_capped() {
        let notch = wheel_zoom_factor(50.0);
        assert!((1.04..1.06).contains(&notch), "{notch}");
        assert!((wheel_zoom_factor(-50.0) * notch - 1.0).abs() < 1e-5, "zooming in then out comes back");
        assert_eq!(wheel_zoom_factor(10_000.0), wheel_zoom_factor(150.0));
    }

    #[test]
    fn zoom_keeps_the_moment_under_the_mouse() {
        let (scroll, mouse, old, new) = (120.0, 300.0, 60.0, 90.0);
        let time_before = (mouse + scroll) / old;
        let after = scroll_after_zoom(scroll, mouse, old, new);
        assert!(((mouse + after) / new - time_before).abs() < 1e-4);
    }

    #[test]
    fn scroll_stays_inside_the_content() {
        assert_eq!(clamp_scroll(-5.0, 1000.0, 400.0), 0.0);
        assert_eq!(clamp_scroll(900.0, 1000.0, 400.0), 600.0);
        assert_eq!(clamp_scroll(50.0, 300.0, 400.0), 0.0, "content smaller than the view");
    }

    #[test]
    fn the_top_track_is_drawn_first() {
        // 3 tracks: row 0 = track 2 (top), row 2 = track 0
        assert_eq!(track_at(5.0, 3), 2);
        assert_eq!(track_at(TRACK_HEIGHT + 5.0, 3), 1);
        assert_eq!(track_at(TRACK_HEIGHT * 2.0 + 5.0, 3), 0);
        assert_eq!(track_at(9999.0, 3), 0);
        assert_eq!(track_at(-20.0, 3), 2);
        assert_eq!(track_top(2, 3), 0.0);
        assert_eq!(track_top(0, 3), TRACK_HEIGHT * 2.0);
        assert_eq!(track_at(10.0, 1), 0);
    }

    #[test]
    fn content_is_at_least_as_wide_as_the_view() {
        assert_eq!(content_width(0.0, 60.0, 5000.0), 5000.0);
        assert_eq!(content_width(20.0, 60.0, 100.0), 1800.0);
    }

    #[test]
    fn snap_can_be_turned_off() {
        assert_eq!(snap_seconds(50.0, true), 0.0);
        assert!((snap_seconds(50.0, false) - 0.2).abs() < 1e-6);
    }

    #[test]
    fn filmstrip_picks_the_frame_in_the_middle_of_the_tile_and_stays_inside() {
        // 10 frames 1 s apart; 40 px per source second; 80 px tiles show 2 s each
        assert_eq!(filmstrip_index(10, 1.0, 0.0, 40.0, 0, 80.0), 1); // middle = 1.0 s
        assert_eq!(filmstrip_index(10, 1.0, 0.0, 40.0, 1, 80.0), 3);
        assert_eq!(filmstrip_index(10, 1.0, 0.0, 40.0, 100, 80.0), 9, "never past the last frame");
        assert_eq!(filmstrip_index(10, 1.0, 2.0, 40.0, 0, 80.0), 3, "trimmed clips start later in the file");
    }

    #[test]
    fn waveform_takes_the_loudest_reading_in_range() {
        let peaks = [0u8, 0, 255, 0, 51, 0];
        assert_eq!(waveform_peak(&peaks, 2, 0.0, 2.0), 1.0);
        assert_eq!(waveform_peak(&peaks, 2, 2.0, 3.0), 0.2);
        assert_eq!(waveform_peak(&peaks, 2, 50.0, 51.0), 0.0, "past the end is silence");
        assert_eq!(waveform_peak(&peaks, 2, 0.0, 0.0), 0.0);
    }
}
