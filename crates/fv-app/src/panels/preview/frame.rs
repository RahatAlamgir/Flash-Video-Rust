//! Where the canvas is on screen: fitted into the preview area, then zoomed and moved. Pure maths.

use eframe::egui::{Rect, Vec2, vec2};

pub const MIN_VIEW_ZOOM: f32 = 0.25;
pub const MAX_VIEW_ZOOM: f32 = 8.0;
/// Zoom change for the + and - buttons.
pub const BUTTON_STEP: f32 = 1.25;
/// How far past the edge of the canvas you may pan, in pixels.
const PAN_SLACK: f32 = 60.0;
/// Empty space kept around the canvas when it is fitted.
pub const MARGIN: f32 = 26.0;

/// The biggest rectangle with the given width / height that fits in `outer`, centred.
pub fn fit_rect(outer: Rect, aspect: f32) -> Rect {
    let aspect = aspect.max(0.01);
    let (w, h) = if outer.width() / outer.height().max(1.0) > aspect {
        (outer.height() * aspect, outer.height())
    } else {
        (outer.width(), outer.width() / aspect)
    };
    Rect::from_center_size(outer.center(), vec2(w.max(1.0), h.max(1.0)))
}

/// How far the canvas may be moved: when it is bigger than the area, until its far edge is nearly at the area's
/// edge; when it is smaller, it stays in the middle.
pub fn clamp_pan(pan: Vec2, canvas: Vec2, area: Vec2) -> Vec2 {
    let limit = |canvas: f32, area: f32| if canvas > area { (canvas - area) / 2.0 + PAN_SLACK } else { 0.0 };
    let (lx, ly) = (limit(canvas.x, area.x), limit(canvas.y, area.y));
    vec2(pan.x.clamp(-lx, lx), pan.y.clamp(-ly, ly))
}

/// The canvas rectangle on screen.
pub fn canvas_rect(area: Rect, aspect: f32, zoom: f32, pan: Vec2) -> (Rect, Vec2) {
    let fitted = fit_rect(area.shrink(MARGIN), aspect);
    let size = fitted.size() * zoom;
    let pan = clamp_pan(pan, size, area.size());
    (Rect::from_center_size(area.center() + pan, size), pan)
}

/// New zoom and pan after zooming by `factor` around `mouse` (measured from the middle of the area),
/// so the point under the mouse stays where it is.
pub fn zoom_about(zoom: f32, pan: Vec2, factor: f32, mouse: Vec2) -> (f32, Vec2) {
    let next = (zoom * factor).clamp(MIN_VIEW_ZOOM, MAX_VIEW_ZOOM);
    let applied = next / zoom;
    (next, mouse - (mouse - pan) * applied)
}

/// "Fit" or "150%".
pub fn zoom_label(zoom: f32) -> String {
    if (zoom - 1.0).abs() < 1e-3 { "Fit".to_owned() } else { format!("{}%", (zoom * 100.0).round()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    fn area() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 500.0))
    }

    #[test]
    fn fitting_keeps_the_shape_and_stays_inside() {
        for aspect in [16.0 / 9.0, 9.0 / 16.0, 1.0, 2.4] {
            let r = fit_rect(area(), aspect);
            assert!((r.width() / r.height() - aspect).abs() < 1e-3);
            assert!(area().contains_rect(r.shrink(0.01)));
            assert_eq!(r.center(), area().center());
        }
    }

    #[test]
    fn a_canvas_that_fits_cannot_be_moved() {
        let (rect, pan) = canvas_rect(area(), 16.0 / 9.0, 1.0, vec2(300.0, -200.0));
        assert_eq!(pan, Vec2::ZERO);
        assert_eq!(rect.center(), area().center());
    }

    #[test]
    fn a_zoomed_canvas_can_be_moved_but_not_away() {
        let (_, pan) = canvas_rect(area(), 16.0 / 9.0, 4.0, vec2(9999.0, 0.0));
        let (rect, _) = canvas_rect(area(), 16.0 / 9.0, 4.0, pan);
        // its left edge is not further right than a little inside the area
        assert!(rect.left() <= area().left() + PAN_SLACK + 1.0, "{}", rect.left());
        assert!(pan.x > 0.0);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_mouse() {
        let mouse = vec2(120.0, -40.0);
        let (zoom, pan) = zoom_about(1.0, vec2(10.0, 5.0), 2.0, mouse);
        assert_eq!(zoom, 2.0);
        // the canvas point under the mouse: (mouse - pan) / zoom must be the same before and after
        let before = (mouse - vec2(10.0, 5.0)) / 1.0;
        let after = (mouse - pan) / 2.0;
        assert!((before - after).length() < 1e-4);
    }

    #[test]
    fn zoom_is_limited() {
        assert_eq!(zoom_about(7.9, Vec2::ZERO, 10.0, Vec2::ZERO).0, MAX_VIEW_ZOOM);
        assert_eq!(zoom_about(0.3, Vec2::ZERO, 0.01, Vec2::ZERO).0, MIN_VIEW_ZOOM);
    }

    #[test]
    fn label() {
        assert_eq!(zoom_label(1.0), "Fit");
        assert_eq!(zoom_label(1.5), "150%");
    }
}
