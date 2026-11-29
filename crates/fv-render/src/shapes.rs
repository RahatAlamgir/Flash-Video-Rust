//! The shapes: outlines and drawing with fill and border.

use crate::Bitmap;
use crate::color::color;
use crate::effects;
use fv_core::model::style::{EffectsStyle, ShapeKind, ShapeStyle};
use tiny_skia::{BlendMode, FillRule, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};

type Point = (f32, f32);

/// A right-pointing arrow in a 0..1 box: u runs along the arrow, v across it.
const ARROW: [Point; 7] = [(0.0, 0.28), (0.55, 0.28), (0.55, 0.0), (1.0, 0.5), (0.55, 1.0), (0.55, 0.72), (0.0, 0.72)];
/// How thick the arms of the cross are, as a fraction of the box.
const PLUS_ARM: f32 = 0.36;

fn polygon(points: &[Point], x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for (i, (u, v)) in points.iter().enumerate() {
        let (px, py) = (x + u * w, y + v * h);
        if i == 0 {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
    pb.close();
    pb.finish()
}

pub(crate) fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    const K: f32 = 0.552_285; // control point distance for a quarter circle
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * (1.0 - K);
    let (l, t, rt, b) = (x, y, x + w, y + h);
    let mut pb = PathBuilder::new();
    pb.move_to(l + r, t);
    pb.line_to(rt - r, t);
    pb.cubic_to(rt - k, t, rt, t + k, rt, t + r);
    pb.line_to(rt, b - r);
    pb.cubic_to(rt, b - k, rt - k, b, rt - r, b);
    pb.line_to(l + r, b);
    pb.cubic_to(l + k, b, l, b - k, l, b - r);
    pb.line_to(l, t + r);
    pb.cubic_to(l, t + k, l + k, t, l + r, t);
    pb.close();
    pb.finish()
}

fn heart(x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    // the well-known heart outline, drawn in a box 20 wide and 18.35 tall, stretched to fit
    let px = |v: f32| x + (v - 2.0) / 20.0 * w;
    let py = |v: f32| y + (v - 3.0) / 18.35 * h;
    let mut pb = PathBuilder::new();
    pb.move_to(px(12.0), py(21.35));
    pb.line_to(px(10.55), py(20.03));
    let mut curve = |a: f32, b: f32, c: f32, d: f32, e: f32, f: f32| pb.cubic_to(px(a), py(b), px(c), py(d), px(e), py(f));
    curve(5.4, 15.36, 2.0, 12.28, 2.0, 8.5);
    curve(2.0, 5.42, 4.42, 3.0, 7.5, 3.0);
    curve(9.24, 3.0, 10.91, 3.81, 12.0, 5.09);
    curve(13.09, 3.81, 14.76, 3.0, 16.5, 3.0);
    curve(19.58, 3.0, 22.0, 5.42, 22.0, 8.5);
    curve(22.0, 12.28, 18.6, 15.36, 13.45, 20.04);
    pb.line_to(px(12.0), py(21.35));
    pb.close();
    pb.finish()
}

fn star(x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    // a five-pointed star stretched to fill the box; on a unit circle it spans x -0.951..0.951 and y -1..0.809
    let points: Vec<Point> = (0..10)
        .map(|i| {
            let radius = if i % 2 == 0 { 1.0 } else { 0.4 };
            let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
            ((angle.cos() * radius + 0.951) / 1.902, (angle.sin() * radius + 1.0) / 1.809)
        })
        .collect();
    polygon(&points, x, y, w, h)
}

/// The outline of a shape inside the box (x, y, w, h).
pub fn outline(kind: ShapeKind, x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    let turned = |f: fn(f32, f32) -> Point| polygon(&ARROW.map(|(u, v)| f(u, v)), x, y, w, h);
    match kind {
        ShapeKind::Rectangle => Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect),
        ShapeKind::Rounded => rounded(x, y, w, h, w.min(h) * 0.2),
        ShapeKind::Ellipse => Rect::from_xywh(x, y, w, h).and_then(PathBuilder::from_oval),
        ShapeKind::Triangle => polygon(&[(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)], x, y, w, h),
        ShapeKind::Diamond => polygon(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], x, y, w, h),
        ShapeKind::Hexagon => polygon(&[(0.25, 0.0), (0.75, 0.0), (1.0, 0.5), (0.75, 1.0), (0.25, 1.0), (0.0, 0.5)], x, y, w, h),
        ShapeKind::Plus => {
            let (a, b) = (0.5 - PLUS_ARM / 2.0, 0.5 + PLUS_ARM / 2.0);
            polygon(&[(a, 0.0), (b, 0.0), (b, a), (1.0, a), (1.0, b), (b, b), (b, 1.0), (a, 1.0), (a, b), (0.0, b), (0.0, a), (a, a)], x, y, w, h)
        }
        ShapeKind::Heart => heart(x, y, w, h),
        ShapeKind::Star => star(x, y, w, h),
        ShapeKind::ArrowRight => turned(|u, v| (u, v)),
        ShapeKind::ArrowLeft => turned(|u, v| (1.0 - u, v)),
        ShapeKind::ArrowUp => turned(|u, v| (v, 1.0 - u)),
        ShapeKind::ArrowDown => turned(|u, v| (v, u)),
    }
}

fn paint(c: tiny_skia::Color, mode: BlendMode) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.blend_mode = mode;
    p.anti_alias = true;
    p
}

/// Draw `style` as a box `width` (a fraction of the frame width) wide with the given shape (width / height).
/// The fill and the border have their own opacity, and neither changes the other.
pub fn render_shape(style: &ShapeStyle, width: f64, aspect: f64, frame_width: f32, frame_height: f32, fx: Option<&EffectsStyle>) -> Bitmap {
    let box_w = (width as f32 * frame_width).max(2.0);
    let box_h = (box_w / (aspect as f32).max(0.01)).max(2.0);
    let (pw, ph) = (box_w.ceil().max(1.0) as u32, box_h.ceil().max(1.0) as u32);
    let mut pixmap = Pixmap::new(pw, ph).expect("a shape has a size");

    // the border sits inside the box, so the shape is never bigger than its size says
    let border = if style.border { (style.border_width as f32 * frame_height).max(1.0) } else { 0.0 };
    let inset = border / 2.0;
    if let Some(path) = outline(style.kind, inset, inset, (box_w - border).max(1.0), (box_h - border).max(1.0)) {
        pixmap.fill_path(&path, &paint(color(&style.fill_color, style.fill_opacity), BlendMode::SourceOver), FillRule::Winding, Transform::identity(), None);
        if border > 0.0 {
            let stroke = Stroke { width: border, line_join: LineJoin::Round, ..Stroke::default() };
            // clear the fill under the border first, so a see-through border shows what is behind the shape
            // and not the fill (that is what makes the two opacities independent)
            pixmap.stroke_path(&path, &paint(tiny_skia::Color::BLACK, BlendMode::DestinationOut), &stroke, Transform::identity(), None);
            pixmap.stroke_path(&path, &paint(color(&style.border_color, style.border_opacity), BlendMode::SourceOver), &stroke, Transform::identity(), None);
        }
    }
    effects::apply(pixmap, box_w, box_h, fx, frame_height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(kind: ShapeKind) -> ShapeStyle {
        ShapeStyle { kind, fill_color: "#ff0000".into(), ..ShapeStyle::default() }
    }

    fn drawn(kind: ShapeKind) -> Bitmap {
        render_shape(&style(kind), 0.1, 1.0, 1000.0, 1000.0, None) // 100 x 100
    }

    #[test]
    fn every_shape_has_an_outline_and_is_filled_in_the_middle() {
        use ShapeKind::*;
        for kind in [Rectangle, Rounded, Ellipse, Triangle, Star, Diamond, Hexagon, Heart, Plus, ArrowRight, ArrowLeft, ArrowUp, ArrowDown] {
            let b = drawn(kind);
            assert_eq!((b.width, b.height), (100, 100), "{kind:?}");
            let ink = (0..100u32).flat_map(|y| (0..100u32).map(move |x| (x, y))).filter(|&(x, y)| b.alpha_at(x, y) > 128).count();
            assert!(ink > 600, "{kind:?} covers only {ink} pixels");
            if kind != Heart && kind != Triangle {
                assert!(b.alpha_at(50, 50) > 200, "{kind:?} is solid in the middle");
            }
        }
    }

    #[test]
    fn corners_differ_between_shapes() {
        assert!(drawn(ShapeKind::Rectangle).alpha_at(2, 2) > 200, "a rectangle fills its corner");
        assert_eq!(drawn(ShapeKind::Ellipse).alpha_at(2, 2), 0, "an ellipse does not");
        assert_eq!(drawn(ShapeKind::Triangle).alpha_at(5, 20), 0, "a triangle is empty top left");
        assert!(drawn(ShapeKind::Triangle).alpha_at(50, 90) > 200);
        assert!(drawn(ShapeKind::Rounded).alpha_at(1, 1) < 100, "rounded corners are cut");
    }

    #[test]
    fn arrows_point_where_they_say() {
        let right = drawn(ShapeKind::ArrowRight);
        assert!(right.alpha_at(95, 50) > 128 || right.alpha_at(90, 50) > 128, "tip on the right");
        assert_eq!(right.alpha_at(5, 5), 0);
        let up = drawn(ShapeKind::ArrowUp);
        assert!(up.alpha_at(50, 5) > 128, "tip at the top");
        let down = drawn(ShapeKind::ArrowDown);
        assert!(down.alpha_at(50, 95) > 128, "tip at the bottom");
        let left = drawn(ShapeKind::ArrowLeft);
        assert!(left.alpha_at(5, 50) > 128, "tip on the left");
    }

    #[test]
    fn the_shape_has_the_asked_for_shape_and_size() {
        let b = render_shape(&style(ShapeKind::Rectangle), 0.2, 2.0, 1000.0, 1000.0, None);
        assert_eq!((b.width, b.height), (200, 100));
        assert_eq!((b.object_width, b.object_height), (200.0, 100.0));
    }

    #[test]
    fn border_and_fill_opacities_are_independent() {
        let s = ShapeStyle {
            kind: ShapeKind::Rectangle,
            fill_color: "#ff0000".into(),
            fill_opacity: 1.0,
            border: true,
            border_color: "#0000ff".into(),
            border_width: 0.1, // 100 px of a 1000 px tall frame
            border_opacity: 0.5,
        };
        let b = render_shape(&s, 0.5, 1.0, 1000.0, 1000.0, None); // 500 x 500
        let [_, _, blue, alpha] = b.pixel(20, 250);
        assert!(blue > 100 && (110..=145).contains(&alpha), "the border is half see-through and blue, not red on top of red: {:?}", b.pixel(20, 250));
        assert_eq!(b.pixel(250, 250), [255, 0, 0, 255], "the fill inside is untouched");
    }

    #[test]
    fn fill_opacity_does_not_touch_the_border() {
        let s = ShapeStyle { kind: ShapeKind::Rectangle, fill_color: "#ff0000".into(), fill_opacity: 0.0, border: true, border_color: "#00ff00".into(), border_width: 0.05, border_opacity: 1.0 };
        let b = render_shape(&s, 0.5, 1.0, 1000.0, 1000.0, None);
        assert_eq!(b.alpha_at(250, 250), 0, "no fill");
        assert_eq!(b.pixel(10, 250), [0, 255, 0, 255], "full border");
    }
}
