//! Film strips as pictures on the graphics card. A strip can be 8000 px wide, but cards limit a picture's size,
//! so each strip is cut into pieces of whole frames. They are made the first time a clip needs them.

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use fv_core::ids::AssetId;
use fv_core::model::project::Project;
use fv_media::visuals::Filmstrip;
use std::collections::HashMap;

/// No piece is wider than this many pixels.
const MAX_PIECE_WIDTH: usize = 2048;

pub struct StripTextures {
    pub frame_width: u32,
    pub frame_height: u32,
    pub count: u32,
    pub step: f64,
    frames_per_piece: u32,
    pieces: Vec<TextureHandle>,
}

impl StripTextures {
    fn new(ctx: &Context, id: AssetId, strip: &Filmstrip) -> Option<Self> {
        let count = strip.count.max(1) as usize;
        let total_w = strip.image.width as usize;
        let height = strip.image.height as usize;
        if total_w < count || height == 0 {
            return None;
        }
        let frame_w = total_w / count;
        let per_piece = (MAX_PIECE_WIDTH / frame_w).max(1);
        let mut pieces = Vec::new();
        for (n, first) in (0..count).step_by(per_piece).enumerate() {
            let frames = per_piece.min(count - first);
            let width = frames * frame_w;
            let mut data = Vec::with_capacity(width * height * 4);
            for row in 0..height {
                let from = (row * total_w + first * frame_w) * 4;
                data.extend_from_slice(&strip.image.data[from..from + width * 4]);
            }
            let image = ColorImage::from_rgba_unmultiplied([width, height], &data);
            pieces.push(ctx.load_texture(format!("strip-{}-{n}", id.0), image, TextureOptions::LINEAR));
        }
        Some(Self { frame_width: frame_w as u32, frame_height: height as u32, count: count as u32, step: strip.step, frames_per_piece: per_piece as u32, pieces })
    }

    /// The picture holding frame `index` and where the frame is inside it (0 to 1 across).
    pub fn frame(&self, index: u32) -> Option<(&TextureHandle, f32, f32)> {
        let piece = self.pieces.get((index / self.frames_per_piece) as usize)?;
        let in_piece = index % self.frames_per_piece;
        let frames_here = (self.count - (index / self.frames_per_piece) * self.frames_per_piece).min(self.frames_per_piece);
        let u0 = in_piece as f32 / frames_here as f32;
        Some((piece, u0, (in_piece + 1) as f32 / frames_here as f32))
    }
}

#[derive(Default)]
pub struct StripCache {
    items: HashMap<AssetId, Option<StripTextures>>,
}

impl StripCache {
    /// The textures of an asset's strip, made now if needed.
    pub fn get(&mut self, ctx: &Context, id: AssetId, strip: &Filmstrip) -> Option<&StripTextures> {
        self.items.entry(id).or_insert_with(|| StripTextures::new(ctx, id, strip)).as_ref()
    }

    /// Drop the textures of files that are no longer in the library.
    pub fn forget_missing(&mut self, project: &Project) {
        self.items.retain(|id, _| project.asset(*id).is_some());
    }
}
