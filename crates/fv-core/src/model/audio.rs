//! Sound clean-up settings for one clip.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioSettings {
    /// Background noise removal: 0 off, 1 light, 2 medium, 3 strong.
    pub denoise: u8,
    /// Cut low rumble (below about 80 Hz).
    pub low_cut: bool,
    /// Even out loudness.
    pub normalize: bool,
    /// Seconds to fade the sound in / out.
    pub fade_in: f64,
    pub fade_out: f64,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self { denoise: 0, low_cut: false, normalize: false, fade_in: 0.0, fade_out: 0.0 }
    }
}
