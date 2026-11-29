//! Changing the colours of a picture and removing one colour (a green screen), for the preview.
//! The export does the same with FFmpeg's `colorkey` and `eq` filters; the key uses the same formula, so what you
//! see here is what you get: the distance between two colours (0 = the same, 1 = black against white) is compared
//! with the range, and the soft edge makes the border fade out gradually instead of cutting.

use crate::color::parse_hex;

/// The colour to remove.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyColor {
    pub rgb: (u8, u8, u8),
    /// How far from the colour still counts, 0 to 1.
    pub similarity: f32,
    /// Soft edge, 0 to 1.
    pub softness: f32,
}

impl KeyColor {
    pub fn new(hex: &str, similarity: f64, softness: f64) -> Self {
        Self { rgb: parse_hex(hex), similarity: similarity as f32, softness: softness as f32 }
    }

    /// How much of a pixel stays (0 = gone, 1 = kept).
    pub fn keep(&self, r: u8, g: u8, b: u8) -> f32 {
        let (dr, dg, db) = (f32::from(r) - f32::from(self.rgb.0), f32::from(g) - f32::from(self.rgb.1), f32::from(b) - f32::from(self.rgb.2));
        let diff = ((dr * dr + dg * dg + db * db) / (255.0 * 255.0 * 3.0)).sqrt();
        let similarity = self.similarity.max(0.001);
        if self.softness > 0.0001 {
            ((diff - similarity) / self.softness).clamp(0.0, 1.0)
        } else if diff > similarity {
            1.0
        } else {
            0.0
        }
    }
}

/// Everything done to a video picture on its way to the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    pub key: Option<KeyColor>,
    /// -1..1, 0 = unchanged.
    pub brightness: f32,
    /// 0..2, 1 = unchanged.
    pub contrast: f32,
    /// 0..3, 1 = unchanged.
    pub saturation: f32,
}

impl Default for Grade {
    fn default() -> Self {
        Self { key: None, brightness: 0.0, contrast: 1.0, saturation: 1.0 }
    }
}

impl Grade {
    pub fn is_identity(&self) -> bool {
        self.key.is_none() && self.brightness.abs() < 0.001 && (self.contrast - 1.0).abs() < 0.001 && (self.saturation - 1.0).abs() < 0.001
    }
}

/// Apply `grade` to opaque pixels (RGBA, 4 bytes each, as a video frame). The result is premultiplied, so removed
/// pixels get see-through.
pub fn apply_grade(rgba: &mut [u8], grade: &Grade) {
    if grade.is_identity() {
        return;
    }
    let colours = grade.brightness.abs() >= 0.001 || (grade.contrast - 1.0).abs() >= 0.001 || (grade.saturation - 1.0).abs() >= 0.001;
    for px in rgba.as_chunks_mut::<4>().0 {
        let keep = grade.key.map_or(1.0, |k| k.keep(px[0], px[1], px[2]));
        let mut c = [f32::from(px[0]) / 255.0, f32::from(px[1]) / 255.0, f32::from(px[2]) / 255.0];
        if colours {
            for v in &mut c {
                *v = ((*v * (1.0 + grade.brightness) - 0.5) * grade.contrast + 0.5).clamp(0.0, 1.0);
            }
            let gray = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            for v in &mut c {
                *v = (gray + (*v - gray) * grade.saturation).clamp(0.0, 1.0);
            }
        }
        px[0] = (c[0] * keep * 255.0).round() as u8;
        px[1] = (c[1] * keep * 255.0).round() as u8;
        px[2] = (c[2] * keep * 255.0).round() as u8;
        px[3] = (f32::from(px[3]) * keep).round() as u8;
    }
}

/// Make pixels see-through where they match the colour. For pictures with straight (not premultiplied) alpha.
pub fn key_straight(rgba: &mut [u8], key: &KeyColor) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let keep = key.keep(px[0], px[1], px[2]);
        if keep < 1.0 {
            px[3] = (f32::from(px[3]) * keep).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn green() -> KeyColor {
        KeyColor::new("#00ff00", 0.3, 0.0)
    }

    #[test]
    fn the_key_colour_goes_and_far_colours_stay() {
        let k = green();
        assert_eq!(k.keep(0, 255, 0), 0.0);
        assert_eq!(k.keep(255, 0, 255), 1.0);
        assert_eq!(k.keep(30, 230, 30), 0.0, "a slightly different green is inside the range");
        assert_eq!(k.keep(200, 40, 40), 1.0);
    }

    #[test]
    fn range_widens_what_is_removed_and_soft_edge_blends() {
        let near = (140u8, 255u8, 140u8);
        assert_eq!(KeyColor::new("#00ff00", 0.2, 0.0).keep(near.0, near.1, near.2), 1.0);
        assert_eq!(KeyColor::new("#00ff00", 0.6, 0.0).keep(near.0, near.1, near.2), 0.0);
        let soft = KeyColor::new("#00ff00", 0.2, 0.3).keep(near.0, near.1, near.2);
        assert!(soft > 0.0 && soft < 1.0, "half way in the soft edge: {soft}");
    }

    #[test]
    fn grade_makes_removed_pixels_see_through_and_keeps_others() {
        let mut px = vec![0, 255, 0, 255, 200, 20, 20, 255];
        apply_grade(&mut px, &Grade { key: Some(green()), ..Grade::default() });
        assert_eq!(&px[0..4], &[0, 0, 0, 0], "green is gone (premultiplied: all zero)");
        assert_eq!(&px[4..8], &[200, 20, 20, 255]);
    }

    #[test]
    fn nothing_to_do_changes_nothing() {
        let before = vec![10, 20, 30, 255, 200, 100, 50, 255];
        let mut px = before.clone();
        apply_grade(&mut px, &Grade::default());
        assert_eq!(px, before);
        assert!(Grade::default().is_identity());
    }

    #[test]
    fn brightness_contrast_and_saturation() {
        let mut px = vec![100, 100, 100, 255];
        apply_grade(&mut px, &Grade { brightness: 0.5, ..Grade::default() });
        assert_eq!(px[0], 150, "brightness multiplies by 1.5");

        let mut px = vec![200, 200, 200, 255];
        apply_grade(&mut px, &Grade { contrast: 0.0, ..Grade::default() });
        assert_eq!(px[0], 128, "no contrast: everything is mid grey");

        let mut px = vec![255, 0, 0, 255];
        apply_grade(&mut px, &Grade { saturation: 0.0, ..Grade::default() });
        assert!(px[0] == px[1] && px[1] == px[2] && px[0] > 40 && px[0] < 70, "red becomes grey: {px:?}");
        let mut px = vec![200, 100, 100, 255];
        let before = px.clone();
        apply_grade(&mut px, &Grade { saturation: 2.0, ..Grade::default() });
        assert!(px[0] > before[0] && px[1] < before[1], "more colour: {px:?}");
    }

    #[test]
    fn pictures_with_their_own_see_through_parts_keep_them() {
        let mut px = vec![255, 0, 255, 100, 0, 255, 0, 200];
        key_straight(&mut px, &green());
        assert_eq!(px[3], 100, "kept pixel keeps its own alpha");
        assert_eq!(px[7], 0, "keyed pixel is gone");
    }
}
