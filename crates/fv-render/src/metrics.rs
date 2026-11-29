//! Lets `fv-core` (aligning, fitting) ask how big text is, using the real fonts.

use crate::text::measure_text;
use fv_core::edit::arrange::TextMetrics;
use fv_core::model::style::TextStyle;

pub struct RenderMetrics;

impl TextMetrics for RenderMetrics {
    fn text_size(&self, style: &TextStyle, width: f64, canvas_w: f64, canvas_h: f64) -> (f64, f64) {
        let (w, h) = measure_text(style, width, canvas_w as f32, canvas_h as f32);
        (f64::from(w), f64::from(h))
    }
}
