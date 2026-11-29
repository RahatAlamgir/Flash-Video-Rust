//! Drawing text, shapes and pictures with shadow and glow into pixels.
//! The preview and the export both use this crate, so what you see is what you export.

mod color;
mod effects;
mod fonts;
mod grade;
mod image;
mod metrics;
mod shapes;
mod text;

pub use color::parse_hex;
pub use effects::padding;
pub use grade::{Grade, KeyColor, apply_grade, key_straight};
pub use image::render_image;
pub use metrics::RenderMetrics;
pub use shapes::render_shape;
pub use text::{measure_text, render_text};

use tiny_skia::Pixmap;

/// A drawn object: pixels (premultiplied RGBA, 4 bytes each) with room around it for shadow and glow.
#[derive(Clone, Debug)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// The object's own size in frame pixels (without the room for shadow and glow).
    pub object_width: f32,
    pub object_height: f32,
    /// Room added on every side for shadow and glow, in pixels.
    pub pad: f32,
}

impl Bitmap {
    pub(crate) fn from_pixmap(pixmap: Pixmap, object_width: f32, object_height: f32, pad: f32) -> Self {
        Self { width: pixmap.width(), height: pixmap.height(), rgba: pixmap.take(), object_width, object_height, pad }
    }

    /// The picture as a PNG file (for FFmpeg to read).
    pub fn to_png(&self) -> Result<Vec<u8>, String> {
        let size = tiny_skia::IntSize::from_wh(self.width, self.height).ok_or("The picture has no size.")?;
        let pixmap = Pixmap::from_vec(self.rgba.clone(), size).ok_or("The picture data is the wrong size.")?;
        pixmap.encode_png().map_err(|e| format!("The picture could not be saved: {e}"))
    }

    /// The alpha (0-255) of one pixel.
    pub fn alpha_at(&self, x: u32, y: u32) -> u8 {
        self.rgba[((y * self.width + x) * 4 + 3) as usize]
    }

    /// The (premultiplied) colour of one pixel.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }
}
