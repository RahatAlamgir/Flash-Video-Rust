//! Shadow and glow around an object. The object is drawn first on its own; this puts it on a bigger canvas
//! (room for the soft edges) with the glow and shadow painted underneath.

use crate::Bitmap;
use crate::color::parse_hex;
use fv_core::model::style::EffectsStyle;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

/// Soft edges reach about this many times their blur size.
const REACH: f32 = 2.0;

/// Extra room needed on every side, in pixels.
pub fn padding(fx: &EffectsStyle, frame_height: f32) -> u32 {
    let mut pad: f32 = 0.0;
    if fx.glow {
        pad = pad.max(fx.glow_size as f32 * frame_height * REACH);
    }
    if fx.shadow {
        pad = pad.max((fx.shadow_blur as f32 * REACH + fx.shadow_distance as f32) * frame_height);
    }
    pad.ceil() as u32
}

/// Soften a coverage map (one value 0..1 per pixel) like a gaussian blur of the given sigma (three box blurs).
fn blur(alpha: &mut [f32], width: usize, height: usize, sigma: f32) {
    if sigma < 0.3 || width == 0 || height == 0 {
        return;
    }
    // box sizes whose three passes together approximate a gaussian
    let ideal = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let mut lower = ideal.floor() as usize;
    if lower.is_multiple_of(2) {
        lower = lower.saturating_sub(1);
    }
    let lower = lower.max(1);
    let upper = lower + 2;
    let m = ((12.0 * sigma * sigma - 3.0 * (lower * lower) as f32 - 12.0 * lower as f32 - 9.0) / (-4.0 * lower as f32 - 4.0)).round().clamp(0.0, 3.0) as usize;
    let mut scratch = vec![0.0; alpha.len()];
    for pass in 0..3 {
        let size = if pass < m { lower } else { upper };
        box_pass(alpha, &mut scratch, width, height, size / 2, true);
        box_pass(&scratch, alpha, width, height, size / 2, false);
    }
}

/// One running-average pass along rows (`horizontal`) or columns, reading `from`, writing `to`. Outside is empty.
fn box_pass(from: &[f32], to: &mut [f32], width: usize, height: usize, radius: usize, horizontal: bool) {
    let (lines, length) = if horizontal { (height, width) } else { (width, height) };
    let at = |line: usize, i: usize| if horizontal { line * width + i } else { i * width + line };
    let window = (2 * radius + 1) as f32;
    for line in 0..lines {
        let mut sum = 0.0;
        for i in 0..=radius.min(length - 1) {
            sum += from[at(line, i)];
        }
        for i in 0..length {
            to[at(line, i)] = sum / window;
            let add = i + radius + 1;
            if add < length {
                sum += from[at(line, add)];
            }
            if i >= radius {
                sum -= from[at(line, i - radius)];
            }
        }
    }
}

/// A coloured, blurred copy of the object's shape, placed on a canvas of `size` with the object at (`x`, `y`).
fn shadow_layer(object: &Pixmap, size: (u32, u32), at: (i32, i32), color: &str, opacity: f32, sigma: f32) -> Option<Pixmap> {
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut alpha = vec![0.0f32; w * h];
    let (ow, oh) = (object.width() as i32, object.height() as i32);
    let data = object.data();
    for y in 0..oh {
        for x in 0..ow {
            let (cx, cy) = (x + at.0, y + at.1);
            if cx < 0 || cy < 0 || cx >= w as i32 || cy >= h as i32 {
                continue;
            }
            alpha[cy as usize * w + cx as usize] = f32::from(data[((y * ow + x) * 4 + 3) as usize]) / 255.0;
        }
    }
    blur(&mut alpha, w, h, sigma);
    let (r, g, b) = parse_hex(color);
    let mut layer = Pixmap::new(size.0, size.1)?;
    for (i, pixel) in layer.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let a = (alpha[i] * opacity).clamp(0.0, 1.0);
        pixel.copy_from_slice(&[(f32::from(r) * a).round() as u8, (f32::from(g) * a).round() as u8, (f32::from(b) * a).round() as u8, (a * 255.0).round() as u8]);
    }
    Some(layer)
}

/// Put the object (`object_width` x `object_height` frame pixels, already drawn in `layer`) on a canvas with room
/// around it and paint glow and shadow under it. With no effects switched on the layer is returned as it is.
pub fn apply(layer: Pixmap, object_width: f32, object_height: f32, fx: Option<&EffectsStyle>, frame_height: f32) -> Bitmap {
    let Some(fx) = fx.filter(|f| f.glow || f.shadow) else { return Bitmap::from_pixmap(layer, object_width, object_height, 0.0) };
    let pad = padding(fx, frame_height);
    if pad == 0 {
        return Bitmap::from_pixmap(layer, object_width, object_height, 0.0);
    }
    let size = (layer.width() + pad * 2, layer.height() + pad * 2);
    let Some(mut canvas) = Pixmap::new(size.0, size.1) else { return Bitmap::from_pixmap(layer, object_width, object_height, 0.0) };
    let origin = (pad as i32, pad as i32);
    let paint = PixmapPaint::default();

    if fx.glow {
        let sigma = fx.glow_size as f32 * frame_height / 2.0;
        if let Some(glow) = shadow_layer(&layer, size, origin, &fx.glow_color, fx.glow_opacity as f32, sigma) {
            // twice, so the glow is strong near the object
            canvas.draw_pixmap(0, 0, glow.as_ref(), &paint, Transform::identity(), None);
            canvas.draw_pixmap(0, 0, glow.as_ref(), &paint, Transform::identity(), None);
        }
    }
    if fx.shadow {
        let angle = (fx.shadow_angle as f32).to_radians();
        let distance = fx.shadow_distance as f32 * frame_height;
        let at = (origin.0 + (angle.cos() * distance).round() as i32, origin.1 + (angle.sin() * distance).round() as i32);
        let sigma = fx.shadow_blur as f32 * frame_height / 2.0;
        if let Some(shadow) = shadow_layer(&layer, size, at, &fx.shadow_color, fx.shadow_opacity as f32, sigma) {
            canvas.draw_pixmap(0, 0, shadow.as_ref(), &paint, Transform::identity(), None);
        }
    }
    canvas.draw_pixmap(origin.0, origin.1, layer.as_ref(), &paint, Transform::identity(), None);
    Bitmap::from_pixmap(canvas, object_width, object_height, pad as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32) -> Pixmap {
        let mut p = Pixmap::new(w, h).unwrap();
        p.fill(tiny_skia::Color::from_rgba8(255, 0, 0, 255));
        p
    }

    #[test]
    fn nothing_switched_on_changes_nothing() {
        let out = apply(solid(20, 10), 20.0, 10.0, Some(&EffectsStyle::default()), 1000.0);
        assert_eq!((out.width, out.height, out.pad), (20, 10, 0.0));
        let out = apply(solid(20, 10), 20.0, 10.0, None, 1000.0);
        assert_eq!((out.width, out.height), (20, 10));
    }

    #[test]
    fn room_is_made_for_the_soft_edges() {
        let fx = EffectsStyle { shadow: true, shadow_blur: 0.02, shadow_distance: 0.01, ..EffectsStyle::default() };
        let pad = padding(&fx, 1000.0);
        assert_eq!(pad, 50, "(0.02 * 2 + 0.01) * 1000");
        let out = apply(solid(100, 40), 100.0, 40.0, Some(&fx), 1000.0);
        assert_eq!((out.width, out.height), (200, 140));
        assert_eq!(out.pad, 50.0);
        assert_eq!(out.pixel(50 + 50, 50 + 20), [255, 0, 0, 255], "the object itself is on top, untouched");
    }

    #[test]
    fn a_shadow_falls_where_the_angle_says_and_is_softer_at_the_edge() {
        // 90 degrees = straight down
        let fx = EffectsStyle { shadow: true, shadow_angle: 90.0, shadow_distance: 0.02, shadow_blur: 0.01, shadow_opacity: 1.0, ..EffectsStyle::default() };
        let out = apply(solid(100, 40), 100.0, 40.0, Some(&fx), 1000.0);
        let pad = out.pad as u32;
        let below = out.alpha_at(pad + 50, pad + 40 + 8);
        let above = out.alpha_at(pad + 50, pad.saturating_sub(8));
        assert!(below > 150, "dark under the object: {below}");
        assert!(above < 20, "little above it: {above}");
        let far = out.alpha_at(pad + 50, pad + 40 + 32);
        assert!(far < below, "fades with distance");
    }

    #[test]
    fn a_glow_is_all_around_and_in_its_own_colour() {
        let fx = EffectsStyle { glow: true, glow_size: 0.02, glow_color: "#00ff00".into(), glow_opacity: 1.0, ..EffectsStyle::default() };
        let out = apply(solid(60, 60), 60.0, 60.0, Some(&fx), 1000.0);
        let pad = out.pad as u32;
        for (x, y) in [(pad - 5, pad + 30), (pad + 65, pad + 30), (pad + 30, pad - 5), (pad + 30, pad + 65)] {
            let [r, g, _, a] = out.pixel(x, y);
            assert!(a > 60 && g > r, "glow at ({x},{y}): {:?}", out.pixel(x, y));
        }
    }

    #[test]
    fn blur_keeps_the_total_amount() {
        let mut v = vec![0.0f32; 21 * 21];
        v[10 * 21 + 10] = 1.0;
        blur(&mut v, 21, 21, 2.0);
        let total: f32 = v.iter().sum();
        assert!((total - 1.0).abs() < 0.02, "{total}");
        assert!(v[10 * 21 + 10] < 0.5 && v[10 * 21 + 10] > v[10 * 21 + 14]);
    }
}
