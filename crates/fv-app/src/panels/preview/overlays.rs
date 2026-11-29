//! Text, shapes and pictures as pictures on the graphics card. They are drawn with `fv-render` (the same code the
//! export uses) and only drawn again when something that changes how they look has changed.

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use fv_core::ids::ClipId;
use fv_core::model::clip::{Clip, ClipKind};
use fv_core::model::project::Project;
use fv_media::thumbnail::{Rgba, picture_pixels};
use fv_render::{Bitmap, KeyColor, key_straight, render_image, render_shape, render_text};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

/// Overlays are drawn for a canvas no wider than this (bigger canvases are drawn smaller and stretched).
const MAX_RENDER_WIDTH: f32 = 1920.0;
/// Graphics cards cannot make pictures bigger than this.
const MAX_TEXTURE: u32 = 8000;
/// Pictures from files are loaded no bigger than this.
const PICTURE_MAX: (u32, u32) = (1920, 1080);

struct Item {
    key: u64,
    texture: TextureHandle,
    /// Room around the object for shadow and glow, as a fraction of the canvas width.
    pad: f32,
}

#[derive(Default)]
pub struct OverlayCache {
    items: HashMap<ClipId, Item>,
    pictures: HashMap<PathBuf, Option<Rgba>>,
}

/// What `get` hands back.
pub struct Drawn<'a> {
    pub texture: &'a TextureHandle,
    /// Room around the object, as a fraction of the canvas width.
    pub pad: f32,
}

fn hash_of(parts: &[String]) -> u64 {
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    hasher.finish()
}

/// The file a picture clip shows: its AI cut-out (a transparent PNG) when it has one, else the file itself.
pub fn picture_path(project: &Project, clip: &Clip) -> Option<PathBuf> {
    if let Some(cut) = clip.active_cutout() {
        return Some(cut.path.clone());
    }
    Some(project.asset(clip.asset_id?)?.path.clone())
}

impl OverlayCache {
    /// The picture of a text, shape or picture clip, made now if its look changed.
    pub fn get(&mut self, ctx: &Context, project: &Project, clip: &Clip) -> Option<Drawn<'_>> {
        let o = clip.overlay.as_ref()?;
        let canvas = project.canvas_size();
        let k = (MAX_RENDER_WIDTH / canvas.width.max(1) as f32).min(1.0);
        let (rw, rh) = (canvas.width as f32 * k, canvas.height as f32 * k);
        let fx = Some(&o.effects);

        // what the picture depends on: not where it is, how it is turned or how see-through it is
        let key = match clip.kind {
            ClipKind::Text => hash_of(&[format!("{:?}", (&o.text, o.width, &o.effects)), format!("{rw}x{rh}")]),
            ClipKind::Shape => hash_of(&[format!("{:?}", (&o.shape, o.width, o.aspect, &o.effects)), format!("{rw}x{rh}")]),
            ClipKind::Image => hash_of(&[format!("{:?}", (picture_path(project, clip), o.width, o.aspect, &o.effects, &o.chroma)), format!("{rw}x{rh}")]),
            _ => return None,
        };
        if self.items.get(&clip.id).is_none_or(|i| i.key != key) {
            let bitmap = match clip.kind {
                ClipKind::Text => render_text(o.text.as_ref()?, o.width, rw, rh, fx),
                ClipKind::Shape => render_shape(o.shape.as_ref()?, o.width, o.aspect, rw, rh, fx),
                _ => {
                    let path = picture_path(project, clip)?;
                    let picture = self.pictures.entry(path.clone()).or_insert_with(|| picture_pixels(&path, PICTURE_MAX.0, PICTURE_MAX.1).ok());
                    let picture = picture.as_ref()?;
                    // the crop is applied when the picture is put on screen (it can change with keyframes)
                    let mut pixels = picture.data.clone();
                    if o.chroma.enabled {
                        key_straight(&mut pixels, &KeyColor::new(&o.chroma.color, o.chroma.similarity, o.chroma.softness));
                    }
                    render_image(&pixels, picture.width, picture.height, o.width, o.aspect, rw, rh, &Default::default(), fx)?
                }
            };
            let texture = texture_of(ctx, clip.id, &bitmap)?;
            self.items.insert(clip.id, Item { key, texture, pad: bitmap.pad / rw });
        }
        self.items.get(&clip.id).map(|i| Drawn { texture: &i.texture, pad: i.pad })
    }

    /// The colour of a picture file at (`u`, `v`), each 0 to 1 across it: for the eyedropper.
    pub fn sample(&self, path: &Path, u: f32, v: f32) -> Option<[u8; 3]> {
        let p = self.pictures.get(path)?.as_ref()?;
        let x = ((u * p.width as f32) as i64).clamp(0, i64::from(p.width) - 1) as usize;
        let y = ((v * p.height as f32) as i64).clamp(0, i64::from(p.height) - 1) as usize;
        let i = (y * p.width as usize + x) * 4;
        p.data.get(i..i + 3).map(|c| [c[0], c[1], c[2]])
    }

    /// Forget clips and files that are gone.
    pub fn forget_missing(&mut self, project: &Project) {
        self.items.retain(|id, _| project.clip(*id).is_some());
        let in_use = |path: &PathBuf| project.assets.iter().any(|a| &a.path == path) || project.clips.iter().any(|c| c.cutout().is_some_and(|cut| &cut.path == path));
        self.pictures.retain(|path, _| in_use(path));
    }
}

fn texture_of(ctx: &Context, id: ClipId, bitmap: &Bitmap) -> Option<TextureHandle> {
    if bitmap.width == 0 || bitmap.height == 0 || bitmap.width > MAX_TEXTURE || bitmap.height > MAX_TEXTURE {
        return None;
    }
    let image = ColorImage::from_rgba_premultiplied([bitmap.width as usize, bitmap.height as usize], &bitmap.rgba);
    Some(ctx.load_texture(format!("overlay-{}", id.0), image, TextureOptions::LINEAR))
}
