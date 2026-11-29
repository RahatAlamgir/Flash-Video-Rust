//! How a picture (a video clip, or a text / picture / shape overlay) looks beyond its place and size:
//! turning, cropping, fading in and out, changing over time, clean-up, shadow and glow.
//! The interface sends this as the `look` of a clip or overlay; anything missing means "no change".

use serde::Deserialize;

/// Edges cut away, each as a fraction of the picture (0 to 0.9).
#[derive(Debug, Clone, Copy, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Crop {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Crop {
    pub fn is_none(&self) -> bool {
        self.left <= 0.0 && self.top <= 0.0 && self.right <= 0.0 && self.bottom <= 0.0
    }
}

/// Shadow and glow around a video. Sizes are in pixels of the finished video.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Effects {
    pub shadow: bool,
    pub shadow_color: String,
    pub shadow_opacity: f64,
    pub shadow_blur: f64,
    pub shadow_distance: f64,
    /// Degrees: 0 = right, 90 = down.
    pub shadow_angle: f64,
    pub glow: bool,
    pub glow_color: String,
    pub glow_opacity: f64,
    pub glow_size: f64,
}

impl Default for Effects {
    fn default() -> Self {
        Effects {
            shadow: false,
            shadow_color: "#000000".into(),
            shadow_opacity: 0.6,
            shadow_blur: 0.0,
            shadow_distance: 0.0,
            shadow_angle: 45.0,
            glow: false,
            glow_color: "#ffffff".into(),
            glow_opacity: 0.9,
            glow_size: 0.0,
        }
    }
}

impl Effects {
    pub fn any(&self) -> bool {
        self.shadow || self.glow
    }
}

/// Remove one colour from the picture (a green screen): every pixel close to `color` becomes see-through.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Chroma {
    pub enabled: bool,
    pub color: String,
    /// How far from the colour still counts as the colour, 0 to 1.
    pub similarity: f64,
    /// Soft edge: how gradually the picture becomes see-through, 0 to 1.
    pub softness: f64,
}

impl Default for Chroma {
    fn default() -> Self {
        Chroma { enabled: false, color: "#00ff00".into(), similarity: 0.3, softness: 0.1 }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Look {
    /// Background removal (one colour).
    pub chroma: Chroma,
    /// An AI cut-out mask is laid over the picture (so the colour removal is skipped and transparency is kept).
    pub cutout: bool,
    /// Degrees clockwise.
    pub rotation: f64,
    pub crop: Crop,
    /// Entrance and exit animations (videos; overlays have their own fields).
    pub anim_in: String,
    pub anim_in_duration: f64,
    pub anim_out: String,
    pub anim_out_duration: f64,
    pub effects: Effects,
    /// Videos: the picture's own size in the file, so rotating / cropping never changes how big it is drawn.
    pub src_width: u32,
    pub src_height: u32,
    // ---- clean-up (videos) ----
    /// Picture noise removal: 0 off, 1 light, 2 medium, 3 strong.
    pub denoise_video: u32,
    /// 0 to 1
    pub sharpen: f64,
    /// -1 to 1 (0 = unchanged)
    pub brightness: f64,
    /// 0 to 2 (1 = unchanged)
    pub contrast: f64,
    /// 0 to 3 (1 = unchanged)
    pub saturation: f64,
    /// Slow motion: make in-between frames so it is smooth instead of stuttering.
    pub smooth_slow: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            chroma: Chroma::default(),
            cutout: false,
            rotation: 0.0,
            crop: Crop::default(),
            anim_in: "none".into(),
            anim_in_duration: 0.5,
            anim_out: "none".into(),
            anim_out_duration: 0.5,
            effects: Effects::default(),
            src_width: 0,
            src_height: 0,
            denoise_video: 0,
            sharpen: 0.0,
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            smooth_slow: false,
        }
    }
}

impl Look {
    pub fn validate(&self) -> Result<(), String> {
        let numbers = [
            self.rotation,
            self.crop.left,
            self.crop.top,
            self.crop.right,
            self.crop.bottom,
            self.anim_in_duration,
            self.anim_out_duration,
            self.sharpen,
            self.brightness,
            self.contrast,
            self.saturation,
            self.effects.shadow_opacity,
            self.effects.shadow_blur,
            self.effects.shadow_distance,
            self.effects.shadow_angle,
            self.effects.glow_opacity,
            self.effects.glow_size,
            self.chroma.similarity,
            self.chroma.softness,
        ];
        if numbers.iter().any(|n| !n.is_finite()) {
            return Err("A clip has an invalid look setting.".into());
        }
        let c = &self.crop;
        if [c.left, c.top, c.right, c.bottom].iter().any(|v| !(0.0..=0.9).contains(v)) || c.left + c.right > 0.95 || c.top + c.bottom > 0.95 {
            return Err("A crop must leave part of the picture.".into());
        }
        if self.anim_in_duration < 0.0 || self.anim_out_duration < 0.0 {
            return Err("An animation can't have a negative length.".into());
        }
        for kind in [&self.anim_in, &self.anim_out] {
            if !super::request::ANIMATION_KINDS.contains(&kind.as_str()) {
                return Err(format!("Unknown animation: {kind}"));
            }
        }
        if !(0.0..=1.0).contains(&self.chroma.similarity) || !(0.0..=1.0).contains(&self.chroma.softness) {
            return Err("The background removal settings are out of range.".into());
        }
        if self.denoise_video > 3 || !(0.0..=1.0).contains(&self.sharpen) || !(-1.0..=1.0).contains(&self.brightness) {
            return Err("A clip has an invalid clean-up setting.".into());
        }
        if !(0.0..=3.0).contains(&self.contrast) || !(0.0..=3.0).contains(&self.saturation) {
            return Err("A clip has an invalid colour setting.".into());
        }
        Ok(())
    }
}
