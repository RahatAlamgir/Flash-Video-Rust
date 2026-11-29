//! The project and the export choices become an `ExportRequest`: positions in output pixels, text / shapes /
//! effect pictures drawn by `fv-render` (the same code as the preview) and saved as PNG pictures.

use crate::look::{Chroma, Crop, Effects, Look};
use crate::request::{ExportClip, ExportOverlay, ExportRequest, Keyframe, Matte};
use fv_core::model::asset::MediaAsset;
use fv_core::model::clip::{Clip, ClipKind};
use fv_core::model::look::Crop as CoreCrop;
use fv_core::model::project::Project;
use fv_core::model::style::EffectsStyle;
use fv_media::thumbnail::picture_pixels;
use fv_render::{Bitmap, KeyColor, key_straight, render_image, render_shape, render_text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Mp4,
    Mkv,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Mp4 => "mp4",
            Format::Mkv => "mkv",
        }
    }
}

/// The output size: the canvas itself, or the canvas's shape at a standard short side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    Match,
    P1080,
    P720,
    P480,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    High,
    Balanced,
    Small,
}

impl Quality {
    /// Lower number = better picture and bigger file.
    pub fn crf(self) -> u32 {
        match self {
            Quality::High => 18,
            Quality::Balanced => 23,
            Quality::Small => 28,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExportSettings {
    pub format: Format,
    pub resolution: Resolution,
    /// Frames per second, or 0 for "the same as the first video".
    pub fps: u32,
    pub quality: Quality,
    /// "cpu" or the id of a working graphics-card encoder ("nvenc", "qsv", "amf").
    pub encoder: String,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self { format: Format::Mp4, resolution: Resolution::Match, fps: 0, quality: Quality::Balanced, encoder: "cpu".into() }
    }
}

pub fn resolve_size(project: &Project, choice: Resolution) -> (u32, u32) {
    let short = match choice {
        Resolution::Match => {
            let c = project.canvas_size();
            return (c.width, c.height);
        }
        Resolution::P1080 => 1080,
        Resolution::P720 => 720,
        Resolution::P480 => 480,
    };
    let c = project.frame_size_for_short_side(short);
    (c.width, c.height)
}

/// 0 = "the same as the first video": that video's own rate (rounded), or 30 if it isn't known.
pub fn resolve_fps(project: &Project, choice: u32) -> u32 {
    if choice > 0 {
        return choice.min(120);
    }
    let mut videos: Vec<&Clip> = project.clips.iter().filter(|c| c.kind == ClipKind::Video).collect();
    videos.sort_by(|a, b| a.track.cmp(&b.track).then(a.start.total_cmp(&b.start)));
    videos
        .iter()
        .filter_map(|c| c.asset_id.and_then(|id| project.asset(id)))
        .find(|a| a.fps > 0.0)
        .map_or(30, |a| (a.fps.round() as u32).clamp(1, 120))
}

fn crop_of(c: &CoreCrop) -> Crop {
    Crop { left: c.left, top: c.top, right: c.right, bottom: c.bottom }
}

/// Shadow and glow in the form the export reads: sizes in pixels of the finished video.
fn effects_of(fx: &EffectsStyle, height: f64) -> Effects {
    Effects {
        shadow: fx.shadow,
        shadow_color: fx.shadow_color.clone(),
        shadow_opacity: fx.shadow_opacity,
        shadow_blur: fx.shadow_blur * height,
        shadow_distance: fx.shadow_distance * height,
        shadow_angle: fx.shadow_angle,
        glow: fx.glow,
        glow_color: fx.glow_color.clone(),
        glow_opacity: fx.glow_opacity,
        glow_size: fx.glow_size * height,
    }
}

/// A clip's keyframes in output pixels. Moments closer than a thousandth of a second are merged away.
fn keyframes_of(clip: &Clip, width: f64, height: f64) -> Vec<Keyframe> {
    let mut result: Vec<Keyframe> = Vec::new();
    for k in &clip.keyframes {
        if result.last().is_some_and(|last| k.time - last.t < 0.001) {
            continue;
        }
        let m = &k.motion;
        result.push(Keyframe {
            t: k.time,
            x: m.x * width,
            y: m.y * height,
            scale: m.scale,
            rotation: m.rotation,
            opacity: m.opacity,
            volume: m.volume,
            crop: crop_of(&m.crop),
            shadow_opacity: m.shadow_opacity,
            glow_opacity: m.glow_opacity,
            sharpen: m.sharpen,
            brightness: m.brightness,
            contrast: m.contrast,
            saturation: m.saturation,
        });
    }
    result
}

fn video_look(clip: &Clip, asset: &MediaAsset, height: f64, cutout: bool) -> Look {
    let Some(t) = clip.transform.as_ref().filter(|_| clip.kind == ClipKind::Video) else { return Look::default() };
    Look {
        chroma: Chroma { enabled: t.chroma.enabled, color: t.chroma.color.clone(), similarity: t.chroma.similarity, softness: t.chroma.softness },
        cutout,
        rotation: t.rotation,
        crop: crop_of(&t.crop),
        anim_in: animation_name(t.animation.in_kind),
        anim_in_duration: t.animation.in_duration,
        anim_out: animation_name(t.animation.out_kind),
        anim_out_duration: t.animation.out_duration,
        effects: effects_of(&t.effects, height),
        src_width: asset.width,
        src_height: asset.height,
        denoise_video: u32::from(t.enhance.denoise),
        sharpen: t.enhance.sharpen,
        brightness: t.enhance.brightness,
        contrast: t.enhance.contrast,
        saturation: t.enhance.saturation,
        smooth_slow: t.enhance.smooth_slow,
    }
}

fn animation_name(kind: fv_core::model::look::AnimationKind) -> String {
    use fv_core::model::look::AnimationKind::*;
    match kind {
        None => "none",
        Fade => "fade",
        SlideLeft => "slide-left",
        SlideRight => "slide-right",
        SlideUp => "slide-up",
        SlideDown => "slide-down",
        Zoom => "zoom",
        Pop => "pop",
    }
    .to_owned()
}

fn png(bitmap: &Bitmap) -> Result<Vec<u8>, String> {
    bitmap.to_png()
}

/// Text, shapes and pictures: positions in output pixels, everything but plain pictures already drawn.
fn overlays(project: &Project, width: u32, height: u32) -> Result<Vec<ExportOverlay>, String> {
    let (w, h) = (f64::from(width), f64::from(height));
    let mut result = Vec::new();
    for clip in &project.clips {
        let Some(o) = clip.overlay.as_ref().filter(|_| clip.kind != ClipKind::Video && clip.kind != ClipKind::Audio) else { continue };

        // Shadow / glow that change over time are drawn by the export frame by frame, so the picture is made without
        // them; otherwise they are drawn into the picture.
        let keys = keyframes_of(clip, w, h);
        let fx_on = o.effects.shadow || o.effects.glow;
        let fx_animated = fx_on && keys.iter().any(|k| k.shadow_opacity != keys[0].shadow_opacity || k.glow_opacity != keys[0].glow_opacity);
        let drawn_fx = if fx_animated { EffectsStyle { shadow: false, glow: false, ..o.effects.clone() } } else { o.effects.clone() };
        let look_with = |crop_baked: bool| Look {
            rotation: o.rotation,
            crop: if crop_baked { Crop::default() } else { crop_of(&o.crop) },
            effects: if fx_animated { effects_of(&o.effects, h) } else { Effects::default() },
            ..Look::default()
        };
        let common = |look: Look, bitmap: Option<&Bitmap>| ExportOverlay {
            kind: "text".into(),
            track: clip.track,
            start: clip.start,
            duration: clip.duration(),
            center_x: o.x * w,
            center_y: o.y * h,
            width_px: bitmap.map_or(1, |b| b.width),
            height_px: bitmap.map_or(1, |b| b.height),
            opacity: o.opacity,
            anim_in: animation_name(o.animation.in_kind),
            anim_in_duration: o.animation.in_duration,
            anim_out: animation_name(o.animation.out_kind),
            anim_out_duration: o.animation.out_duration,
            image_path: None,
            png: None,
            keyframes: keys.clone(),
            look,
        };

        let drawn = |bitmap: Bitmap, look: Look| -> Result<ExportOverlay, String> {
            let mut overlay = common(look, Some(&bitmap));
            overlay.png = Some(png(&bitmap)?);
            Ok(overlay)
        };

        match clip.kind {
            ClipKind::Text => {
                let Some(style) = &o.text else { continue };
                result.push(drawn(render_text(style, o.width, w as f32, h as f32, Some(&drawn_fx)), look_with(false))?);
            }
            ClipKind::Shape => {
                let Some(style) = &o.shape else { continue };
                // a shape is drawn like text and sent as a picture, with its fill opacity drawn in
                result.push(drawn(render_shape(style, o.width, o.aspect, w as f32, h as f32, Some(&drawn_fx)), look_with(false))?);
            }
            _ => {
                let Some(asset) = clip.asset_id.and_then(|id| project.asset(id)) else { continue };
                // With an AI cut-out the picture is the cut-out PNG (a transparent background) instead of the file.
                let source = clip.active_cutout().map_or_else(|| asset.path.clone(), |c| c.path.clone());
                // A picture with background removal or effects is drawn here (crop included), like text.
                if (fx_on && !fx_animated) || o.chroma.enabled {
                    let picture = picture_pixels(&source, 4096, 4096)?;
                    let mut pixels = picture.data.clone();
                    if o.chroma.enabled {
                        key_straight(&mut pixels, &KeyColor::new(&o.chroma.color, o.chroma.similarity, o.chroma.softness));
                    }
                    let crop = CoreCrop { left: o.crop.left, top: o.crop.top, right: o.crop.right, bottom: o.crop.bottom };
                    let Some(bitmap) = render_image(&pixels, picture.width, picture.height, o.width, o.aspect, w as f32, h as f32, &crop, Some(&drawn_fx)) else { continue };
                    result.push(drawn(bitmap, look_with(true))?);
                } else {
                    let width_px = (o.width * w).round().max(1.0) as u32;
                    let mut overlay = common(look_with(false), None);
                    overlay.kind = "image".into();
                    overlay.width_px = width_px;
                    overlay.height_px = ((o.width * w) / o.aspect.max(0.01)).round().max(1.0) as u32;
                    overlay.image_path = Some(source.to_string_lossy().into_owned());
                    result.push(overlay);
                }
            }
        }
    }
    Ok(result)
}

/// Everything FFmpeg needs to make the video.
pub fn build_request(project: &Project, settings: &ExportSettings, output_path: &str) -> Result<ExportRequest, String> {
    let (width, height) = resolve_size(project, settings.resolution);
    let (w, h) = (f64::from(width), f64::from(height));
    let mut clips = Vec::new();
    for clip in &project.clips {
        // Videos and sounds go to FFmpeg as clips; text, pictures and shapes are sent as overlays.
        if !matches!(clip.kind, ClipKind::Video | ClipKind::Audio) {
            continue;
        }
        let Some(asset) = clip.asset_id.and_then(|id| project.asset(id)) else { continue };
        let t = clip.transform.as_ref();
        // An AI cut-out is laid over the picture as its transparency (the mask video; it starts where the cut-out did).
        let cut = if clip.kind == ClipKind::Video { clip.active_cutout() } else { None };
        clips.push(ExportClip {
            path: asset.path.to_string_lossy().into_owned(),
            track: clip.track,
            start: clip.start,
            in_point: clip.in_point,
            out_point: clip.out_point,
            speed: clip.speed,
            volume: clip.volume,
            denoise: u32::from(clip.audio.denoise),
            low_cut: clip.audio.low_cut,
            normalize: clip.audio.normalize,
            fade_in: clip.audio.fade_in,
            fade_out: clip.audio.fade_out,
            pos_x: t.map_or(0.5, |t| t.x),
            pos_y: t.map_or(0.5, |t| t.y),
            zoom: t.map_or(1.0, |t| t.scale),
            opacity: t.map_or(1.0, |t| t.opacity),
            keyframes: keyframes_of(clip, w, h),
            look: if clip.kind == ClipKind::Video { video_look(clip, asset, h, cut.is_some()) } else { Look::default() },
            audio_only: clip.kind == ClipKind::Audio,
            mute_audio: clip.kind == ClipKind::Video && clip.audio_detached,
            matte: cut.map(|c| Matte { path: c.path.to_string_lossy().into_owned(), from: c.from.min(clip.in_point) }),
        });
    }
    Ok(ExportRequest {
        output_path: output_path.to_owned(),
        format: settings.format.extension().to_owned(),
        width,
        height,
        fps: resolve_fps(project, settings.fps),
        crf: settings.quality.crf(),
        encoder: settings.encoder.clone(),
        clips,
        overlays: overlays(project, width, height)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fv_core::edit::add::{Placement, add_clip_from_asset, add_shape_clip, add_text_clip};
    use fv_core::edit::detach_audio::detach_audio;
    use fv_core::edit::keyframes::set_keyframe;
    use fv_core::model::asset::AssetKind;

    fn project_with_video(fps: f64, w: u32, h: u32) -> (Project, fv_core::ids::ClipId) {
        let mut p = Project::default();
        let a = p.new_asset_id();
        p.assets.push(MediaAsset { id: a, kind: AssetKind::Video, has_audio: true, name: "v".into(), path: "C:/clips/v.mp4".into(), fps, duration: 10.0, width: w, height: h, size: 1 });
        let c = add_clip_from_asset(&mut p, a, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap();
        (p, c)
    }

    #[test]
    fn sizes_follow_the_canvas_shape_and_are_named_by_the_short_side() {
        let (p, _) = project_with_video(25.0, 1920, 1080);
        assert_eq!(resolve_size(&p, Resolution::Match), (1920, 1080));
        assert_eq!(resolve_size(&p, Resolution::P720), (1280, 720));
        assert_eq!(resolve_size(&p, Resolution::P480), (852, 480), "widths are kept even");
        let (v, _) = project_with_video(25.0, 1080, 1920);
        assert_eq!(resolve_size(&v, Resolution::P720), (720, 1280), "a vertical canvas: 720 is the short side");
    }

    #[test]
    fn the_frame_rate_follows_the_first_video_unless_chosen() {
        let (p, _) = project_with_video(29.97, 1920, 1080);
        assert_eq!(resolve_fps(&p, 0), 30);
        assert_eq!(resolve_fps(&p, 60), 60);
        assert_eq!(resolve_fps(&Project::default(), 0), 30, "nothing to follow");
        let (silent, _) = project_with_video(0.0, 1920, 1080);
        assert_eq!(resolve_fps(&silent, 0), 30, "an unknown rate");
    }

    #[test]
    fn video_clips_become_clips_with_their_look_and_keyframes_in_pixels() {
        let (mut p, c) = project_with_video(25.0, 1280, 720);
        p.clip_mut(c).unwrap().transform.as_mut().unwrap().rotation = 15.0;
        p.clip_mut(c).unwrap().transform.as_mut().unwrap().enhance.sharpen = 0.4;
        set_keyframe(&mut p, c, 0.0, |m| m.x = 0.25);
        set_keyframe(&mut p, c, 4.0, |m| m.x = 0.75);
        let request = build_request(&p, &ExportSettings { resolution: Resolution::P720, fps: 24, quality: Quality::High, ..ExportSettings::default() }, "D:/out.mp4").unwrap();
        assert_eq!((request.width, request.height, request.fps, request.crf), (1280, 720, 24, 18));
        assert_eq!(request.format, "mp4");
        let clip = &request.clips[0];
        assert_eq!(clip.path, "C:/clips/v.mp4");
        assert_eq!((clip.look.rotation, clip.look.sharpen), (15.0, 0.4));
        assert_eq!((clip.look.src_width, clip.look.src_height), (1280, 720));
        assert_eq!(clip.keyframes.len(), 2);
        assert_eq!((clip.keyframes[0].x, clip.keyframes[1].x), (320.0, 960.0), "fractions became output pixels");
        assert_eq!(clip.keyframes[0].y, 360.0);
        request.validate().expect("a request that FFmpeg can be given");
    }

    #[test]
    fn a_detached_sound_becomes_a_sound_only_clip_and_the_video_is_muted() {
        let (mut p, c) = project_with_video(25.0, 1280, 720);
        detach_audio(&mut p, c).unwrap();
        let request = build_request(&p, &ExportSettings::default(), "D:/out.mp4").unwrap();
        assert_eq!(request.clips.len(), 2);
        let video = request.clips.iter().find(|c| !c.audio_only).unwrap();
        let sound = request.clips.iter().find(|c| c.audio_only).unwrap();
        assert!(video.mute_audio && !sound.mute_audio);
    }

    #[test]
    fn text_and_shapes_are_drawn_into_pictures_with_their_effects() {
        let mut p = Project::default();
        let t = add_text_clip(&mut p, 0.0);
        let s = add_shape_clip(&mut p, 1.0);
        p.clip_mut(s).unwrap().overlay.as_mut().unwrap().effects.shadow = true;
        p.clip_mut(t).unwrap().overlay.as_mut().unwrap().rotation = 20.0;
        let request = build_request(&p, &ExportSettings { resolution: Resolution::P720, format: Format::Mkv, ..ExportSettings::default() }, "D:/out.mkv").unwrap();
        assert_eq!(request.format, "mkv");
        assert_eq!(request.overlays.len(), 2);
        for o in &request.overlays {
            let bytes = o.png.as_ref().expect("drawn");
            assert_eq!(&bytes[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a], "a real PNG");
            assert!(o.width_px > 1 && o.height_px > 1);
        }
        let shape = request.overlays.iter().find(|o| o.start == 1.0).unwrap();
        let plain = fv_render::render_shape(p.clip(s).unwrap().overlay.as_ref().unwrap().shape.as_ref().unwrap(), 0.3, 1.5, 1280.0, 720.0, None);
        assert!(shape.width_px > plain.width, "the shadow made the picture bigger");
        assert_eq!(request.overlays.iter().find(|o| o.start == 0.0).unwrap().look.rotation, 20.0);
        request.validate().expect("valid");
    }

    #[test]
    fn a_shadow_that_changes_over_time_is_left_to_the_export_to_draw() {
        let mut p = Project::default();
        let s = add_shape_clip(&mut p, 0.0);
        p.clip_mut(s).unwrap().overlay.as_mut().unwrap().effects.shadow = true;
        set_keyframe(&mut p, s, 0.0, |m| m.shadow_opacity = 0.0);
        set_keyframe(&mut p, s, 2.0, |m| m.shadow_opacity = 1.0);
        let request = build_request(&p, &ExportSettings { resolution: Resolution::P720, ..ExportSettings::default() }, "D:/out.mp4").unwrap();
        let o = &request.overlays[0];
        assert!(o.look.effects.shadow, "the export draws it frame by frame");
        assert!(o.look.effects.shadow_blur > 0.0, "sizes in pixels");
        let plain = fv_render::render_shape(p.clip(s).unwrap().overlay.as_ref().unwrap().shape.as_ref().unwrap(), 0.3, 1.5, 1280.0, 720.0, None);
        assert_eq!(o.width_px, plain.width, "the picture itself has no shadow in it");
    }

    #[test]
    fn an_empty_project_is_refused_with_a_clear_message() {
        let request = build_request(&Project::default(), &ExportSettings::default(), "D:/out.mp4").unwrap();
        assert_eq!(request.validate().unwrap_err(), "There is nothing on the timeline to export.");
    }
}

#[cfg(test)]
mod cutout_tests {
    use super::*;
    use fv_core::edit::add::{Placement, add_clip_from_asset};
    use fv_core::model::asset::AssetKind;
    use fv_core::model::look::{Cutout, CutoutTarget};

    fn with_cutout() -> (Project, fv_core::ids::ClipId) {
        let mut p = Project::default();
        let a = p.new_asset_id();
        p.assets.push(MediaAsset { id: a, kind: AssetKind::Video, has_audio: false, name: "v".into(), path: "C:/v.mp4".into(), fps: 25.0, duration: 10.0, width: 1280, height: 720, size: 1 });
        let c = add_clip_from_asset(&mut p, a, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap();
        p.clip_mut(c).unwrap().in_point = 2.0;
        p.clip_mut(c).unwrap().out_point = 6.0;
        p.clip_mut(c).unwrap().transform.as_mut().unwrap().cutout = Some(Cutout { id: 5, target: CutoutTarget::Person, from: 2.02, to: 6.0, path: "D:/data/cutouts/x.mask.mkv".into() });
        (p, c)
    }

    #[test]
    fn a_cutout_becomes_a_mask_laid_over_the_original() {
        let (p, _) = with_cutout();
        let request = build_request(&p, &ExportSettings::default(), "D:/out.mp4").unwrap();
        let clip = &request.clips[0];
        let matte = clip.matte.as_ref().expect("the mask is used");
        assert_eq!(matte.path, "D:/data/cutouts/x.mask.mkv");
        assert!(matte.from <= clip.in_point, "never starts after the clip (that would be refused): {}", matte.from);
        assert!(clip.look.cutout);
        request.validate().expect("valid");
    }

    #[test]
    fn a_cutout_that_no_longer_covers_the_clip_is_not_used() {
        let (mut p, c) = with_cutout();
        p.clip_mut(c).unwrap().out_point = 9.0;
        let request = build_request(&p, &ExportSettings::default(), "D:/out.mp4").unwrap();
        assert!(request.clips[0].matte.is_none() && !request.clips[0].look.cutout);
    }
}
