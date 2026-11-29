//! The data the interface sends when the user presses Export.

use serde::Deserialize;

use super::look::{Crop, Look};

/// One timeline clip, described in seconds.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportClip {
    /// Source file on disk.
    pub path: String,
    /// Track number; higher tracks are drawn on top.
    pub track: u32,
    /// Where the clip begins on the timeline.
    pub start: f64,
    /// Used part of the source file.
    pub in_point: f64,
    pub out_point: f64,
    pub speed: f64,
    /// 0.0 to 1.0
    pub volume: f64,
    /// Noise removal: 0 off, 1 light, 2 medium, 3 strong.
    #[serde(default)]
    pub denoise: u32,
    /// Cut low rumble.
    #[serde(default)]
    pub low_cut: bool,
    /// Even out loudness.
    #[serde(default)]
    pub normalize: bool,
    /// Seconds of fade at the start / end of the clip's sound.
    #[serde(default)]
    pub fade_in: f64,
    #[serde(default)]
    pub fade_out: f64,
    /// Where the middle of the picture sits in the frame, as fractions (0.5, 0.5 = centred).
    #[serde(default = "half")]
    pub pos_x: f64,
    #[serde(default = "half")]
    pub pos_y: f64,
    /// How big the picture is: 1 = fits the frame, 0.5 = half that size, 2 = twice.
    #[serde(default = "one")]
    pub zoom: f64,
    /// How see-through the picture is: 1 = solid, 0 = invisible.
    #[serde(default = "one")]
    pub opacity: f64,
    /// Where the picture is at different moments (empty = it stays at `pos_x`, `pos_y`, `zoom`).
    #[serde(default)]
    pub keyframes: Vec<Keyframe>,
    /// How the picture looks beyond its place and size (turn, crop, fades, clean-up, shadow and glow...).
    #[serde(default)]
    pub look: Look,
    /// A detached sound: play only the clip's audio, draw no picture.
    #[serde(default)]
    pub audio_only: bool,
    /// The sound was detached into its own clip: draw only the clip's picture.
    #[serde(default)]
    pub mute_audio: bool,
    /// AI cut-out: a mask video that is laid over the clip's picture as its transparency (see commands/cutout).
    #[serde(default)]
    pub matte: Option<Matte>,
}

/// The mask made by the AI cut-out. Its first frame is the source file's picture at `from` seconds.
#[derive(Debug, Clone, Deserialize)]
pub struct Matte {
    pub path: String,
    pub from: f64,
}

/// One moment on an object's path (see keyframes.rs).
#[derive(Debug, Clone, Deserialize)]
pub struct Keyframe {
    /// Seconds after the clip's start.
    pub t: f64,
    /// Where the middle of the object is, in output pixels.
    pub x: f64,
    pub y: f64,
    /// Size multiplier on top of the object's own size.
    pub scale: f64,
    /// The rest of what a keyframe holds. Anything missing means "no change".
    #[serde(default)]
    pub rotation: f64,
    #[serde(default = "one")]
    pub opacity: f64,
    #[serde(default = "one")]
    pub volume: f64,
    #[serde(default)]
    pub crop: Crop,
    /// How strong the shadow and the glow are at this moment (videos).
    #[serde(default = "one")]
    pub shadow_opacity: f64,
    #[serde(default = "one")]
    pub glow_opacity: f64,
    /// Picture clean-up at this moment (videos): sharpness, brightness, contrast, colour.
    #[serde(default)]
    pub sharpen: f64,
    #[serde(default)]
    pub brightness: f64,
    #[serde(default = "one")]
    pub contrast: f64,
    #[serde(default = "one")]
    pub saturation: f64,
}

impl Keyframe {
    /// A keyframe that only sets the place and size (the rest at their normal values).
    #[cfg(test)]
    pub fn at(t: f64, x: f64, y: f64, scale: f64) -> Keyframe {
        Keyframe { t, x, y, scale, rotation: 0.0, opacity: 1.0, volume: 1.0, crop: Crop::default(), shadow_opacity: 1.0, glow_opacity: 1.0, sharpen: 0.0, brightness: 0.0, contrast: 1.0, saturation: 1.0 }
    }

    /// One value of every keyframe as (time, value) pairs.
    pub fn track_of(keys: &[Keyframe], value: fn(&Keyframe) -> f64) -> Vec<(f64, f64)> {
        keys.iter().map(|k| (k.t, value(k))).collect()
    }

    pub fn xs(keys: &[Keyframe]) -> Vec<(f64, f64)> {
        keys.iter().map(|k| (k.t, k.x)).collect()
    }
    pub fn ys(keys: &[Keyframe]) -> Vec<(f64, f64)> {
        keys.iter().map(|k| (k.t, k.y)).collect()
    }
    pub fn scales(keys: &[Keyframe]) -> Vec<(f64, f64)> {
        keys.iter().map(|k| (k.t, k.scale)).collect()
    }
}

/// Keyframes must be in time order, apart from each other, and sensible numbers.
fn check_keyframes(keys: &[Keyframe]) -> Result<(), String> {
    if keys.len() > 500 {
        return Err("Too many keyframes.".into());
    }
    for k in keys {
        let c = &k.crop;
        let numbers = [k.t, k.x, k.y, k.scale, k.rotation, k.opacity, k.volume, k.shadow_opacity, k.glow_opacity, k.sharpen, k.brightness, k.contrast, k.saturation, c.left, c.top, c.right, c.bottom];
        if !numbers.iter().all(|n| n.is_finite()) {
            return Err("A keyframe has an invalid number.".into());
        }
        if ![k.opacity, k.volume, k.shadow_opacity, k.glow_opacity].iter().all(|v| (0.0..=1.0).contains(v)) {
            return Err("A keyframe opacity or volume must be between 0% and 100%.".into());
        }
        if [c.left, c.top, c.right, c.bottom].iter().any(|v| !(0.0..=0.9).contains(v)) || c.left + c.right > 0.95 || c.top + c.bottom > 0.95 {
            return Err("A keyframe crop must leave part of the picture.".into());
        }
        if !(0.01..=50.0).contains(&k.scale) {
            return Err("A keyframe size is out of range.".into());
        }
    }
    if keys.windows(2).any(|pair| pair[1].t - pair[0].t < 0.001) {
        return Err("Keyframes must be in time order.".into());
    }
    Ok(())
}

fn half() -> f64 {
    0.5
}

fn one() -> f64 {
    1.0
}

impl ExportClip {
    /// How long the clip lasts on the timeline.
    pub fn duration(&self) -> f64 {
        (self.out_point - self.in_point) / self.speed
    }

    pub fn end(&self) -> f64 {
        self.start + self.duration()
    }
}

/// Animation names the interface may send (they match the preview's animations).
pub const ANIMATION_KINDS: [&str; 8] =
    ["none", "fade", "slide-left", "slide-right", "slide-up", "slide-down", "zoom", "pop"];

/// A text or image laid over the video.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOverlay {
    /// "text" or "image"
    pub kind: String,
    pub track: u32,
    pub start: f64,
    pub duration: f64,
    /// Where the middle of the overlay sits in the output frame, in pixels.
    pub center_x: f64,
    pub center_y: f64,
    /// Size of the overlay in the output frame, in pixels.
    pub width_px: u32,
    pub height_px: u32,
    /// 0.0 to 1.0
    pub opacity: f64,
    pub anim_in: String,
    pub anim_in_duration: f64,
    pub anim_out: String,
    pub anim_out_duration: f64,
    /// Images: the file to use.
    pub image_path: Option<String>,
    /// Text, shapes and effect pictures: already drawn as a PNG picture (by `fv-render`, the same code as the preview).
    pub png: Option<Vec<u8>>,
    /// Where the overlay is at different moments (empty = it stays at `center_x`, `center_y`).
    #[serde(default)]
    pub keyframes: Vec<Keyframe>,
    /// Turn, crop and opacity over time.
    #[serde(default)]
    pub look: Look,
}

impl ExportOverlay {
    pub fn end(&self) -> f64 {
        self.start + self.duration
    }

    fn validate(&self) -> Result<(), String> {
        let numbers = [
            self.start,
            self.duration,
            self.center_x,
            self.center_y,
            self.opacity,
            self.anim_in_duration,
            self.anim_out_duration,
        ];
        if numbers.iter().any(|n| !n.is_finite()) {
            return Err("An overlay has an invalid number.".into());
        }
        if self.start < 0.0 || self.duration <= 0.0 {
            return Err("An overlay has an invalid time range.".into());
        }
        check_keyframes(&self.keyframes)?;
        self.look.validate()?;
        if !(0.0..=1.0).contains(&self.opacity) || self.anim_in_duration < 0.0 || self.anim_out_duration < 0.0 {
            return Err("An overlay has an invalid look setting.".into());
        }
        if !(1..=16384).contains(&self.width_px) || !(1..=16384).contains(&self.height_px) {
            return Err("An overlay has an invalid size.".into());
        }
        for kind in [&self.anim_in, &self.anim_out] {
            if !ANIMATION_KINDS.contains(&kind.as_str()) {
                return Err(format!("Unknown animation: {kind}"));
            }
        }
        match self.kind.as_str() {
            "text" if self.png.is_none() => Err("A text overlay has no picture.".into()),
            "image" if self.image_path.is_none() => Err("An image overlay has no file.".into()),
            "text" | "image" => Ok(()),
            other => Err(format!("Unknown overlay type: {other}")),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub output_path: String,
    /// "mp4" or "mkv"
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Quality: lower is better and bigger (H.264 CRF).
    pub crf: u32,
    /// "cpu", "nvenc", "qsv" or "amf"
    pub encoder: String,
    pub clips: Vec<ExportClip>,
    #[serde(default)]
    pub overlays: Vec<ExportOverlay>,
}

impl ExportRequest {
    /// Where the last clip or overlay ends.
    pub fn total_duration(&self) -> f64 {
        let clips = self.clips.iter().map(ExportClip::end);
        let overlays = self.overlays.iter().map(ExportOverlay::end);
        clips.chain(overlays).fold(0.0, f64::max)
    }

    /// Reject anything that would make FFmpeg fail in a confusing way.
    pub fn validate(&self) -> Result<(), String> {
        if self.clips.is_empty() && self.overlays.is_empty() {
            return Err("There is nothing on the timeline to export.".into());
        }
        if self.output_path.trim().is_empty() {
            return Err("No output file was chosen.".into());
        }
        if self.format != "mp4" && self.format != "mkv" {
            return Err(format!("Unsupported format: {}", self.format));
        }
        if !(16..=7680).contains(&self.width) || !(16..=7680).contains(&self.height) {
            return Err("The video size must be between 16 and 7680 pixels.".into());
        }
        if !self.width.is_multiple_of(2) || !self.height.is_multiple_of(2) {
            return Err("The video width and height must be even numbers.".into());
        }
        if !(1..=120).contains(&self.fps) {
            return Err("The frame rate must be between 1 and 120.".into());
        }
        if !super::encoders::is_known(&self.encoder) {
            return Err(format!("Unknown encoder: {}", self.encoder));
        }
        if self.crf > 51 {
            return Err("The quality value must be between 0 and 51.".into());
        }
        for clip in &self.clips {
            let numbers = [
                clip.start,
                clip.in_point,
                clip.out_point,
                clip.speed,
                clip.volume,
                clip.fade_in,
                clip.fade_out,
                clip.pos_x,
                clip.pos_y,
                clip.zoom,
                clip.opacity,
            ];
            if numbers.iter().any(|n| !n.is_finite()) {
                return Err("A clip has an invalid number.".into());
            }
            if clip.start < 0.0 || clip.in_point < 0.0 || clip.out_point <= clip.in_point {
                return Err("A clip has an invalid time range.".into());
            }
            if !(0.24..=4.01).contains(&clip.speed) {
                return Err("A clip speed must be between 0.25x and 4x.".into());
            }
            if !(0.05..=10.0).contains(&clip.zoom) {
                return Err("A clip size must be between 5% and 1000%.".into());
            }
            if !(0.0..=1.0).contains(&clip.opacity) {
                return Err("A clip opacity must be between 0% and 100%.".into());
            }
            check_keyframes(&clip.keyframes)?;
            clip.look.validate()?;
            if let Some(matte) = &clip.matte
                && (matte.path.is_empty() || !matte.from.is_finite() || matte.from > clip.in_point + 0.001)
            {
                return Err("A clip's cut-out does not cover the part of the clip that is used.".into());
            }
            if clip.audio_only && clip.mute_audio {
                return Err("A clip can't be both sound-only and muted.".into());
            }
            if clip.denoise > 3 || clip.fade_in < 0.0 || clip.fade_out < 0.0 {
                return Err("A clip has an invalid audio setting.".into());
            }
            if !(0.0..=1.0).contains(&clip.volume) {
                return Err("A clip volume must be between 0% and 100%.".into());
            }
        }
        for overlay in &self.overlays {
            overlay.validate()?;
        }
        Ok(())
    }
}
