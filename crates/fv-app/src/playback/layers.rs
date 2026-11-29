//! One video layer per clip being shown: its decoder, and the texture with the picture on screen.

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use fv_core::ids::{AssetId, ClipId};
use fv_core::model::asset::MediaAsset;
use fv_core::model::look::Cutout;
use fv_media::decode::{Frame, FrameSource, FrameStream, Poll, StreamRequest};
use fv_media::thumbnail::{Rgba, fit_box};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use fv_render::{Grade, apply_grade};

/// Pictures are decoded no bigger than this (the preview does not need more).
const DECODE_MAX: (u32, u32) = (960, 540);
/// How many scrubbed pictures are remembered.
const CACHE_SIZE: usize = 32;

pub struct Layer {
    pub clip: ClipId,
    /// What the pictures are remembered under (the file, or its cut-out).
    pub asset: AssetId,
    /// The cut-out this layer plays, if any.
    pub cutout_id: Option<u64>,
    /// Source seconds at the start of the file that is played (the cut-out starts where it was cut).
    offset: f64,
    pub track: u32,
    path: PathBuf,
    fps: f64,
    size: (u32, u32),
    pub texture: Option<TextureHandle>,
    stream: Option<Box<dyn FrameStream>>,
    pending: Option<Frame>,
    stream_failed: bool,
    /// Frame number on screen (while paused).
    pub shown_key: Option<i64>,
    /// A picture that was asked for and has not arrived: (frame number, request number).
    pub requested: Option<(i64, u64)>,
    /// The picture as decoded, kept so it can be graded again when the settings change.
    last: Option<Arc<Rgba>>,
    grade: Grade,
}

impl Layer {
    /// With an AI cut-out the layer plays the see-through copy that was made of the used part of the file.
    pub fn new(clip: ClipId, track: u32, asset: &MediaAsset, cutout: Option<&Cutout>) -> Self {
        let size = fit_box(asset.width, asset.height, DECODE_MAX.0, DECODE_MAX.1);
        Self {
            clip,
            // pictures of a cut-out are different from the file's own, so they are remembered under another name
            asset: cutout.map_or(asset.id, |c| AssetId(c.id | (1 << 63))),
            cutout_id: cutout.map(|c| c.id),
            offset: cutout.map_or(0.0, |c| c.from),
            track,
            path: cutout.map_or_else(|| asset.path.clone(), |c| fv_cutout::job::preview_of(&c.path)),
            fps: if asset.fps > 0.0 { asset.fps } else { 25.0 },
            size,
            texture: None,
            stream: None,
            pending: None,
            stream_failed: false,
            shown_key: None,
            requested: None,
            last: None,
            grade: Grade::default(),
        }
    }

    pub fn fps(&self) -> f64 {
        self.fps
    }

    /// The frame number of source time `t`.
    pub fn key_of(&self, t: f64) -> i64 {
        (t * self.fps).round() as i64
    }

    pub fn request_at(&self, start: f64) -> StreamRequest {
        StreamRequest { path: self.path.clone(), start: (start - self.offset).max(0.0), fps: self.fps, width: self.size.0, height: self.size.1 }
    }

    /// Stop decoding (the picture on screen stays).
    pub fn stop_stream(&mut self) {
        self.stream = None;
        self.pending = None;
        self.stream_failed = false;
    }

    /// Put a picture on screen (with the layer's colour changes and background removal applied).
    pub fn show(&mut self, ctx: &Context, image: Arc<Rgba>) {
        self.last = Some(image);
        self.upload(ctx);
    }

    /// Change how the picture is graded; the picture on screen is redone when it differs.
    pub fn set_grade(&mut self, ctx: &Context, grade: Grade) {
        if grade != self.grade {
            self.grade = grade;
            if self.last.is_some() {
                self.upload(ctx);
            }
        }
    }

    /// The colour of the picture as decoded (before any change) at (`u`, `v`), each 0 to 1 across it.
    pub fn sample(&self, u: f32, v: f32) -> Option<[u8; 3]> {
        let image = self.last.as_ref()?;
        let x = ((u * image.width as f32) as i64).clamp(0, i64::from(image.width) - 1) as usize;
        let y = ((v * image.height as f32) as i64).clamp(0, i64::from(image.height) - 1) as usize;
        let i = (y * image.width as usize + x) * 4;
        image.data.get(i..i + 3).map(|p| [p[0], p[1], p[2]])
    }

    fn upload(&mut self, ctx: &Context) {
        let Some(image) = &self.last else { return };
        let mut data = image.data.clone();
        apply_grade(&mut data, &self.grade);
        let color = ColorImage::from_rgba_premultiplied([image.width as usize, image.height as usize], &data);
        match &mut self.texture {
            Some(texture) => texture.set(color, TextureOptions::LINEAR),
            None => self.texture = Some(ctx.load_texture(format!("layer-{}", self.clip.0), color, TextureOptions::LINEAR)),
        }
    }

    /// While playing: keep the decoder running and show the picture that belongs to source time `target`.
    /// Returns true when a new picture was put on screen.
    pub fn follow(&mut self, ctx: &Context, source: &dyn FrameSource, start: f64, target: f64) -> bool {
        if self.stream.is_none() && !self.stream_failed {
            match source.open_stream(&self.request_at(start)) {
                Ok(stream) => self.stream = Some(stream),
                Err(e) => {
                    eprintln!("flash-video: could not decode {}: {e}", self.path.display());
                    self.stream_failed = true;
                }
            }
        }
        let Some(stream) = &mut self.stream else { return false };
        let half_frame = 0.5 / self.fps;
        let mut newest: Option<Frame> = None;
        loop {
            if self.pending.is_none() {
                match stream.poll() {
                    Poll::Frame(f) => self.pending = Some(f),
                    Poll::Pending => break,
                    Poll::Ended => break, // the last picture stays on screen
                }
            }
            match &self.pending {
                Some(f) if f.time <= target - self.offset + half_frame => newest = self.pending.take(),
                _ => break,
            }
        }
        match newest {
            Some(frame) => {
                self.show(ctx, Arc::new(frame.image));
                true
            }
            None => false,
        }
    }
}

/// Recently scrubbed pictures, so going back to the same place is instant.
#[derive(Default)]
pub struct FrameCache {
    map: HashMap<(AssetId, i64), Arc<Rgba>>,
    order: VecDeque<(AssetId, i64)>,
}

impl FrameCache {
    pub fn get(&self, asset: AssetId, key: i64) -> Option<Arc<Rgba>> {
        self.map.get(&(asset, key)).cloned()
    }

    pub fn insert(&mut self, asset: AssetId, key: i64, image: Rgba) -> Arc<Rgba> {
        let image = Arc::new(image);
        if self.map.insert((asset, key), image.clone()).is_none() {
            self.order.push_back((asset, key));
            while self.order.len() > CACHE_SIZE {
                if let Some(old) = self.order.pop_front() {
                    self.map.remove(&old);
                }
            }
        }
        image
    }

    /// Forget pictures of a removed file.
    pub fn forget_asset(&mut self, asset: AssetId) {
        self.map.retain(|k, _| k.0 != asset);
        self.order.retain(|k| k.0 != asset);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pic() -> Rgba {
        Rgba { width: 1, height: 1, data: vec![0; 4] }
    }

    #[test]
    fn the_cache_remembers_recent_pictures_and_forgets_old_ones() {
        let mut c = FrameCache::default();
        let a = AssetId(1);
        for key in 0..40 {
            c.insert(a, key, pic());
        }
        assert!(c.get(a, 0).is_none(), "oldest are gone");
        assert!(c.get(a, 39).is_some());
        assert_eq!(c.map.len(), CACHE_SIZE);
        c.insert(a, 39, pic()); // the same picture again takes no extra room
        assert_eq!(c.order.len(), CACHE_SIZE);
        c.forget_asset(a);
        assert!(c.get(a, 39).is_none() && c.order.is_empty());
    }
}

#[cfg(test)]
mod cutout_tests {
    use super::*;
    use fv_core::model::asset::AssetKind;
    use fv_core::model::look::CutoutTarget;

    #[test]
    fn a_cutout_layer_plays_the_see_through_copy_from_where_it_was_cut() {
        let asset = MediaAsset { id: AssetId(3), kind: AssetKind::Video, has_audio: false, name: "v".into(), path: "C:/v.mp4".into(), fps: 25.0, duration: 20.0, width: 1280, height: 720, size: 1 };
        let plain = Layer::new(ClipId(1), 0, &asset, None);
        assert_eq!(plain.request_at(7.0).path, std::path::PathBuf::from("C:/v.mp4"));
        assert_eq!(plain.request_at(7.0).start, 7.0);

        let cut = Cutout { id: 77, target: CutoutTarget::Person, from: 5.0, to: 12.0, path: "D:/data/cutouts/cut-77.mask.mkv".into() };
        let layer = Layer::new(ClipId(1), 0, &asset, Some(&cut));
        let request = layer.request_at(7.0);
        assert_eq!(request.path, std::path::PathBuf::from("D:/data/cutouts/cut-77.webm"));
        assert_eq!(request.start, 2.0, "the copy starts at second 5 of the file");
        assert_eq!(layer.request_at(4.0).start, 0.0, "never before its start");
        assert_ne!(layer.asset, plain.asset, "its pictures are not mixed up with the file's own");
        assert_eq!(layer.cutout_id, Some(77));
    }
}
