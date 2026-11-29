//! A picture from a file, drawn with its crop and shadow / glow.

use crate::Bitmap;
use crate::effects;
use fv_core::model::look::Crop;
use fv_core::model::style::EffectsStyle;
use tiny_skia::{FilterQuality, Paint, Pattern, Pixmap, Rect, SpreadMode, Transform};

/// Draw a picture (`pixels`: straight, not premultiplied, RGBA, `image_w` x `image_h`) as a box `width` (a fraction
/// of the frame width) wide with the given shape. The cropped edges are cut away; the picture keeps its size.
#[allow(clippy::too_many_arguments)]
pub fn render_image(pixels: &[u8], image_w: u32, image_h: u32, width: f64, aspect: f64, frame_w: f32, frame_h: f32, crop: &Crop, fx: Option<&EffectsStyle>) -> Option<Bitmap> {
    let box_w = (width as f32 * frame_w).max(2.0);
    let box_h = (box_w / (aspect as f32).max(0.01)).max(2.0);
    let mut source = Pixmap::new(image_w, image_h)?;
    if pixels.len() < (image_w * image_h * 4) as usize {
        return None;
    }
    for (dst, src) in source.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(pixels.as_chunks::<4>().0) {
        let a = u32::from(src[3]);
        dst.copy_from_slice(&[(u32::from(src[0]) * a / 255) as u8, (u32::from(src[1]) * a / 255) as u8, (u32::from(src[2]) * a / 255) as u8, src[3]]);
    }

    let mut out = Pixmap::new(box_w.ceil().max(1.0) as u32, box_h.ceil().max(1.0) as u32)?;
    let scale = Transform::from_scale(box_w / image_w as f32, box_h / image_h as f32);
    let paint = Paint { shader: Pattern::new(source.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, 1.0, scale), ..Paint::default() };
    let (cl, ct) = (crop.left as f32 * box_w, crop.top as f32 * box_h);
    let visible = Rect::from_xywh(cl, ct, (box_w * (1.0 - (crop.left + crop.right) as f32)).max(0.0), (box_h * (1.0 - (crop.top + crop.bottom) as f32)).max(0.0));
    if let Some(rect) = visible {
        out.fill_rect(rect, &paint, Transform::identity(), None);
    }
    Some(effects::apply(out, box_w, box_h, fx, frame_h))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2 x 2 picture: red, green / blue, white.
    fn picture() -> Vec<u8> {
        vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255]
    }

    #[test]
    fn the_picture_is_scaled_to_its_box() {
        let b = render_image(&picture(), 2, 2, 0.1, 2.0, 1000.0, 1000.0, &Crop::default(), None).unwrap();
        assert_eq!((b.width, b.height), (100, 50));
        assert_eq!(b.pixel(5, 5), [255, 0, 0, 255], "red top left");
        assert_eq!(b.pixel(95, 5), [0, 255, 0, 255], "green top right");
        assert_eq!(b.pixel(5, 45), [0, 0, 255, 255], "blue bottom left");
    }

    #[test]
    fn cropped_edges_are_cut_away_and_the_rest_stays_in_place() {
        let crop = Crop { left: 0.5, top: 0.0, right: 0.0, bottom: 0.0 };
        let b = render_image(&picture(), 2, 2, 0.1, 1.0, 1000.0, 1000.0, &crop, None).unwrap();
        assert_eq!((b.width, b.height), (100, 100), "the box keeps its size");
        assert_eq!(b.alpha_at(10, 10), 0, "the left half is gone");
        assert_eq!(b.pixel(90, 10), [0, 255, 0, 255], "the right half is where it was");
    }

    #[test]
    fn transparent_pixels_stay_transparent_and_a_short_buffer_is_refused() {
        let clear = [255u8, 0, 0, 0].repeat(4);
        let b = render_image(&clear, 2, 2, 0.05, 1.0, 1000.0, 1000.0, &Crop::default(), None).unwrap();
        assert_eq!(b.alpha_at(10, 10), 0);
        assert!(render_image(&[0, 0, 0], 2, 2, 0.1, 1.0, 1000.0, 1000.0, &Crop::default(), None).is_none());
    }

    #[test]
    fn effects_add_room_around_a_picture() {
        let fx = EffectsStyle { glow: true, ..EffectsStyle::default() };
        let plain = render_image(&picture(), 2, 2, 0.1, 1.0, 1000.0, 1000.0, &Crop::default(), None).unwrap();
        let glowing = render_image(&picture(), 2, 2, 0.1, 1.0, 1000.0, 1000.0, &Crop::default(), Some(&fx)).unwrap();
        assert!(glowing.width > plain.width);
    }
}
