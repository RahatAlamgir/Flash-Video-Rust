//! The canvas: the picture size of the finished video.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
}

pub const FALLBACK_CANVAS: Canvas = Canvas { width: 1920, height: 1080 };

pub const MIN_CANVAS: u32 = 64;
pub const MAX_CANVAS: u32 = 7680;

/// Common canvas shapes: (label, width, height).
pub const CANVAS_PRESETS: [(&str, u32, u32); 6] = [
    ("Landscape", 1920, 1080),
    ("Vertical", 1080, 1920),
    ("Square", 1080, 1080),
    ("Portrait", 1080, 1350),
    ("Classic", 1440, 1080),
    ("Cinema", 2560, 1080),
];

/// Sizes the canvas clicks onto when dragged close to them.
pub const NICE_SIZES: [u32; 12] = [360, 480, 540, 720, 1080, 1280, 1350, 1440, 1920, 2160, 2560, 3840];

/// Video sizes must be even numbers for H.264.
pub fn make_even(n: u32) -> u32 {
    (n - n % 2).max(16)
}

/// "16:9", "9:16", "1:1"... or a decimal like "2.35:1" when the shape isn't a simple ratio.
pub fn describe_aspect(width: u32, height: u32) -> String {
    fn gcd(a: u32, b: u32) -> u32 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    let d = gcd(width, height).max(1);
    let (w, h) = (width / d, height / d);
    if w <= 21 && h <= 21 {
        format!("{w}:{h}")
    } else {
        format!("{:.2}:1", f64::from(width) / f64::from(height))
    }
}
