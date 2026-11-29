//! The pictures made for each imported file: thumbnail (a texture on the graphics card), film strip and waveform.

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use fv_core::ids::AssetId;
use fv_media::thumbnail::Rgba;
use fv_media::visuals::{Filmstrip, Waveform};
use std::collections::HashMap;

#[derive(Default)]
pub struct Visuals {
    pub thumbnail: Option<TextureHandle>,
    /// Kept as pixels for now; the timeline turns it into textures (in tiles) when it draws clips.
    pub filmstrip: Option<Filmstrip>,
    pub waveform: Option<Waveform>,
}

#[derive(Default)]
pub struct MediaStore {
    items: HashMap<AssetId, Visuals>,
}

pub fn texture_from(ctx: &Context, name: String, image: &Rgba) -> TextureHandle {
    let color = ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], &image.data);
    ctx.load_texture(name, color, TextureOptions::LINEAR)
}

impl MediaStore {
    pub fn get(&self, id: AssetId) -> Option<&Visuals> {
        self.items.get(&id)
    }

    pub fn set_thumbnail(&mut self, ctx: &Context, id: AssetId, image: &Rgba) {
        self.items.entry(id).or_default().thumbnail = Some(texture_from(ctx, format!("thumb-{}", id.0), image));
    }

    pub fn set_filmstrip(&mut self, id: AssetId, strip: Filmstrip) {
        self.items.entry(id).or_default().filmstrip = Some(strip);
    }

    pub fn set_waveform(&mut self, id: AssetId, wave: Waveform) {
        self.items.entry(id).or_default().waveform = Some(wave);
    }

    /// Forget a removed file's pictures.
    pub fn remove(&mut self, id: AssetId) {
        self.items.remove(&id);
    }
}
