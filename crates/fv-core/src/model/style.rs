//! Text, shape and shadow / glow styles.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextAlign {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    pub text: String,
    pub font_family: String,
    /// Font size as a fraction of the frame height (0.08 = 8%).
    pub font_size: f64,
    pub color: String,
    pub bold: bool,
    pub italic: bool,
    pub align: TextAlign,
    /// Dark outline around the letters.
    pub outline: bool,
    /// Coloured box behind the text.
    pub background: bool,
    pub background_color: String,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            text: "Your text".into(),
            font_family: "Segoe UI".into(),
            font_size: 0.09,
            color: "#ffffff".into(),
            bold: true,
            italic: false,
            align: TextAlign::Center,
            outline: true,
            background: false,
            background_color: "#000000".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShapeKind {
    #[default]
    Rectangle,
    Rounded,
    Ellipse,
    Triangle,
    Star,
    Diamond,
    Hexagon,
    Heart,
    Plus,
    ArrowRight,
    ArrowLeft,
    ArrowUp,
    ArrowDown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapeStyle {
    pub kind: ShapeKind,
    pub fill_color: String,
    pub fill_opacity: f64,
    /// The outline is off until the user turns it on.
    pub border: bool,
    pub border_color: String,
    /// Fraction of the frame height.
    pub border_width: f64,
    pub border_opacity: f64,
}

impl Default for ShapeStyle {
    fn default() -> Self {
        Self {
            kind: ShapeKind::Rectangle,
            fill_color: "#4c6bdf".into(),
            fill_opacity: 1.0,
            border: false,
            border_color: "#ffffff".into(),
            border_width: 0.01,
            border_opacity: 1.0,
        }
    }
}

/// Shadow and glow. Sizes are fractions of the frame height (0.01 = 1%).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectsStyle {
    pub shadow: bool,
    pub shadow_color: String,
    pub shadow_opacity: f64,
    pub shadow_blur: f64,
    pub shadow_distance: f64,
    /// Degrees (0 = right, 90 = down).
    pub shadow_angle: f64,
    pub glow: bool,
    pub glow_color: String,
    pub glow_opacity: f64,
    pub glow_size: f64,
}

impl Default for EffectsStyle {
    fn default() -> Self {
        Self {
            shadow: false,
            shadow_color: "#000000".into(),
            shadow_opacity: 0.6,
            shadow_blur: 0.015,
            shadow_distance: 0.01,
            shadow_angle: 45.0,
            glow: false,
            glow_color: "#ffffff".into(),
            glow_opacity: 0.9,
            glow_size: 0.02,
        }
    }
}
