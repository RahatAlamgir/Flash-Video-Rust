//! Text: measuring, wrapping and drawing (fill, outline, background box), with shadow and glow.

use crate::Bitmap;
use crate::color::color;
use crate::effects;
use crate::fonts::{Face, face};
use ab_glyph::{Font, GlyphId, OutlineCurve};
use fv_core::model::style::{EffectsStyle, TextAlign, TextStyle};
use tiny_skia::{BlendMode, FillRule, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

/// Line height as a multiple of the font size.
const LINE_HEIGHT: f32 = 1.25;
/// How much an italic is slanted when the family has no italic face of its own.
const SLANT: f32 = 0.2;

/// How wide text is: a real font when there is one, a rough guess otherwise.
struct Measure<'a> {
    face: Option<&'a Face>,
    px: f32,
}

impl Measure<'_> {
    fn units(&self) -> f32 {
        self.face.and_then(|f| f.font.units_per_em()).unwrap_or(1000.0)
    }

    fn advance(&self, id: GlyphId) -> f32 {
        self.face.map_or(self.px * 0.55, |f| f.font.h_advance_unscaled(id) * self.px / self.units())
    }

    fn width(&self, text: &str) -> f32 {
        let Some(face) = self.face else { return text.chars().count() as f32 * self.px * 0.55 };
        let mut width = 0.0;
        let mut previous: Option<GlyphId> = None;
        for ch in text.chars() {
            let id = face.font.glyph_id(ch);
            if let Some(p) = previous {
                width += face.font.kern_unscaled(p, id) * self.px / self.units();
            }
            width += self.advance(id);
            previous = Some(id);
        }
        width
    }
}

/// Break the text into lines that fit `max_width`. Respects the user's own line breaks.
fn wrap(measure: &Measure, text: &str, max_width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let attempt = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if measure.width(&attempt) <= max_width || line.is_empty() {
                line = attempt;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_owned();
            }
        }
        lines.push(line);
    }
    // a single very long word: cut it so it never runs outside the box
    lines.into_iter().flat_map(|l| split_long(measure, l, max_width)).collect()
}

fn split_long(measure: &Measure, line: String, max_width: f32) -> Vec<String> {
    if measure.width(&line) <= max_width || line.chars().count() < 2 {
        return vec![line];
    }
    let mut parts = Vec::new();
    let mut current = String::new();
    for ch in line.chars() {
        let mut longer = current.clone();
        longer.push(ch);
        if !current.is_empty() && measure.width(&longer) > max_width {
            parts.push(std::mem::take(&mut current));
            current.push(ch);
        } else {
            current = longer;
        }
    }
    parts.push(current);
    parts
}

struct Layout {
    px: f32,
    padding: f32,
    box_w: f32,
    box_h: f32,
    lines: Vec<String>,
}

fn layout(style: &TextStyle, width: f64, frame_w: f32, frame_h: f32, face: Option<&Face>) -> Layout {
    let px = (style.font_size as f32 * frame_h).max(4.0);
    let padding = px * if style.background { 0.3 } else { 0.12 };
    let box_w = (width as f32 * frame_w).max(px);
    let text = if style.text.is_empty() { " " } else { style.text.as_str() };
    let lines = wrap(&Measure { face, px }, text, box_w - padding * 2.0);
    let box_h = lines.len() as f32 * px * LINE_HEIGHT + padding * 2.0;
    Layout { px, padding, box_w, box_h, lines }
}

fn face_of(style: &TextStyle) -> Option<Face> {
    face(&style.font_family, style.bold, style.italic)
}

/// The size (width, height) in pixels the text takes up on a frame, wrapping at `width` (a fraction of the frame width).
pub fn measure_text(style: &TextStyle, width: f64, frame_w: f32, frame_h: f32) -> (f32, f32) {
    let l = layout(style, width, frame_w, frame_h, face_of(style).as_ref());
    (l.box_w, l.box_h)
}

/// The outline of one line of text as a path, its baseline starting at (`x`, `baseline`).
fn line_path(face: &Face, px: f32, text: &str, x: f32, baseline: f32) -> Option<Path> {
    let f = px / face.font.units_per_em().unwrap_or(1000.0);
    let slant = if face.slant { SLANT } else { 0.0 };
    let mut pb = PathBuilder::new();
    let mut pen = x;
    let mut previous: Option<GlyphId> = None;
    for ch in text.chars() {
        let id = face.font.glyph_id(ch);
        if let Some(p) = previous {
            pen += face.font.kern_unscaled(p, id) * f;
        }
        if let Some(outline) = face.font.outline(id) {
            let map = |p: ab_glyph::Point| (pen + p.x * f + slant * p.y * f, baseline - p.y * f);
            let mut last: Option<ab_glyph::Point> = None;
            for curve in &outline.curves {
                let start = match curve {
                    OutlineCurve::Line(a, _) | OutlineCurve::Quad(a, _, _) | OutlineCurve::Cubic(a, _, _, _) => *a,
                };
                if last.is_none_or(|l| (l.x - start.x).abs() > 1e-3 || (l.y - start.y).abs() > 1e-3) {
                    if last.is_some() {
                        pb.close();
                    }
                    let (sx, sy) = map(start);
                    pb.move_to(sx, sy);
                }
                match curve {
                    OutlineCurve::Line(_, b) => {
                        let (x, y) = map(*b);
                        pb.line_to(x, y);
                        last = Some(*b);
                    }
                    OutlineCurve::Quad(_, b, c) => {
                        let (bx, by) = map(*b);
                        let (cx, cy) = map(*c);
                        pb.quad_to(bx, by, cx, cy);
                        last = Some(*c);
                    }
                    OutlineCurve::Cubic(_, b, c, d) => {
                        let (bx, by) = map(*b);
                        let (cx, cy) = map(*c);
                        let (dx, dy) = map(*d);
                        pb.cubic_to(bx, by, cx, cy, dx, dy);
                        last = Some(*d);
                    }
                }
            }
            if last.is_some() {
                pb.close();
            }
        }
        pen += face.font.h_advance_unscaled(id) * f;
        previous = Some(id);
    }
    pb.finish()
}

fn paint(c: tiny_skia::Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.blend_mode = BlendMode::SourceOver;
    p.anti_alias = true;
    p
}

/// Draw `style` for a frame of `frame_w` x `frame_h`. `width` is the box width as a fraction of the frame width.
/// Shadow and glow make the picture a little bigger than the text box.
pub fn render_text(style: &TextStyle, width: f64, frame_w: f32, frame_h: f32, fx: Option<&EffectsStyle>) -> Bitmap {
    let face = face_of(style);
    let l = layout(style, width, frame_w, frame_h, face.as_ref());
    let mut pixmap = Pixmap::new(l.box_w.ceil().max(1.0) as u32, l.box_h.ceil().max(1.0) as u32).expect("text has a size");

    // the box behind the text has corners a quarter of the font size round
    if style.background
        && let Some(path) = crate::shapes::rounded(0.0, 0.0, l.box_w, l.box_h, l.px * 0.25)
    {
        pixmap.fill_path(&path, &paint(color(&style.background_color, 1.0)), FillRule::Winding, Transform::identity(), None);
    }

    if let Some(face) = &face {
        let measure = Measure { face: Some(face), px: l.px };
        let ascent = face.font.ascent_unscaled() * l.px / measure.units();
        for (i, line) in l.lines.iter().enumerate() {
            let w = measure.width(line);
            let x = match style.align {
                TextAlign::Left => l.padding,
                TextAlign::Right => l.box_w - l.padding - w,
                TextAlign::Center => (l.box_w - w) / 2.0,
            };
            let top = l.padding + i as f32 * l.px * LINE_HEIGHT;
            let baseline = top + l.px * (LINE_HEIGHT - 1.0) / 2.0 + ascent;
            let Some(path) = line_path(face, l.px, line, x, baseline) else { continue };
            if style.outline {
                let stroke = Stroke { width: (l.px * 0.12).max(2.0), line_join: LineJoin::Round, ..Stroke::default() };
                pixmap.stroke_path(&path, &paint(tiny_skia::Color::BLACK), &stroke, Transform::identity(), None);
            }
            pixmap.fill_path(&path, &paint(color(&style.color, 1.0)), FillRule::Winding, Transform::identity(), None);
        }
    }
    effects::apply(pixmap, l.box_w, l.box_h, fx, frame_h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::any_font;

    fn style(text: &str) -> TextStyle {
        TextStyle { text: text.into(), font_size: 0.1, color: "#ffffff".into(), outline: false, bold: false, ..TextStyle::default() }
    }

    fn ink(b: &Bitmap) -> usize {
        (0..b.height).flat_map(|y| (0..b.width).map(move |x| (x, y))).filter(|&(x, y)| b.alpha_at(x, y) > 128).count()
    }

    #[test]
    fn rough_measure_works_without_any_font() {
        let m = Measure { face: None, px: 10.0 };
        assert_eq!(m.width("abcd"), 22.0);
        let lines = wrap(&m, "aaa bbb ccc", 17.0);
        assert_eq!(lines, vec!["aaa", "bbb", "ccc"]);
        assert_eq!(wrap(&m, "one\ntwo", 1000.0), vec!["one", "two"], "own line breaks are kept");
        assert_eq!(wrap(&m, "abcdefghij", 20.0), vec!["abc", "def", "ghi", "j"], "a long word is cut");
    }

    #[test]
    fn text_has_a_box_size_and_draws_ink() {
        if !any_font() {
            return eprintln!("SKIPPED: no fonts on this computer");
        }
        let s = style("Hello");
        let (w, h) = measure_text(&s, 1.0, 1000.0, 500.0);
        let b = render_text(&s, 1.0, 1000.0, 500.0, None);
        assert_eq!((b.width as f32, b.height as f32), (w.ceil(), h.ceil()), "measuring and drawing agree");
        assert!(ink(&b) > 300, "letters were drawn: {}", ink(&b));
        assert_eq!((b.object_width, b.object_height), (w, h));
    }

    #[test]
    fn bigger_font_bigger_picture_and_narrow_boxes_wrap() {
        if !any_font() {
            return;
        }
        let one = measure_text(&style("Hello big wide world"), 1.0, 1000.0, 500.0);
        let wrapped = measure_text(&style("Hello big wide world"), 0.2, 1000.0, 500.0);
        assert!(wrapped.1 > one.1 * 1.5, "narrow box needs more lines: {} vs {}", wrapped.1, one.1);
        assert!(wrapped.0 <= 200.0 + 0.01);
        let mut bigger = style("Hello");
        bigger.font_size = 0.2;
        assert!(measure_text(&bigger, 1.0, 1000.0, 500.0).1 > measure_text(&style("Hello"), 1.0, 1000.0, 500.0).1);
    }

    #[test]
    fn alignment_moves_the_ink() {
        if !any_font() {
            return;
        }
        let columns = |align: TextAlign| {
            let mut s = style("Hi");
            s.align = align;
            let b = render_text(&s, 1.0, 1000.0, 500.0, None);
            let xs: Vec<u32> = (0..b.height).flat_map(|y| (0..b.width).map(move |x| (x, y))).filter(|&(x, y)| b.alpha_at(x, y) > 128).map(|(x, _)| x).collect();
            (*xs.iter().min().unwrap(), *xs.iter().max().unwrap(), b.width)
        };
        let (l0, _, w) = columns(TextAlign::Left);
        let (c0, c1, _) = columns(TextAlign::Center);
        let (_, r1, _) = columns(TextAlign::Right);
        assert!(l0 < 20, "left starts at the left edge: {l0}");
        assert!((c0 + c1) as f32 / 2.0 > w as f32 * 0.45 && ((c0 + c1) as f32 / 2.0) < w as f32 * 0.55, "centre is in the middle");
        assert!(r1 > w - 20, "right ends at the right edge: {r1} of {w}");
    }

    #[test]
    fn outline_background_and_colour() {
        if !any_font() {
            return;
        }
        let plain = render_text(&style("Hi"), 1.0, 1000.0, 500.0, None);
        let mut outlined = style("Hi");
        outlined.outline = true;
        let outlined_bitmap = render_text(&outlined, 1.0, 1000.0, 500.0, None);
        assert!(ink(&outlined_bitmap) > ink(&plain), "the outline adds dark pixels");

        let mut boxed = style("Hi");
        boxed.background = true;
        boxed.background_color = "#0000ff".into();
        let b = render_text(&boxed, 1.0, 1000.0, 500.0, None);
        assert_eq!(b.pixel(b.width / 2, 2), [0, 0, 255, 255], "the box is blue (inside its rounded corners)");

        let mut red = style("Hi");
        red.color = "#ff0000".into();
        let r = render_text(&red, 1.0, 1000.0, 500.0, None);
        let reddish = (0..r.height).flat_map(|y| (0..r.width).map(move |x| (x, y))).filter(|&(x, y)| r.pixel(x, y) == [255, 0, 0, 255]).count();
        assert!(reddish > 100, "the letters are red");
    }

    #[test]
    fn effects_make_the_picture_bigger() {
        let fx = EffectsStyle { shadow: true, ..EffectsStyle::default() };
        let plain = render_text(&style("Hi"), 1.0, 1000.0, 500.0, None);
        let shadowed = render_text(&style("Hi"), 1.0, 1000.0, 500.0, Some(&fx));
        assert!(shadowed.width > plain.width && shadowed.pad > 0.0);
        assert_eq!((shadowed.object_width, shadowed.object_height), (plain.object_width, plain.object_height));
    }
}
