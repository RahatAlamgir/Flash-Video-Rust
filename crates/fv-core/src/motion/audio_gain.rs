//! Volume changes caused by fades.

use crate::model::audio::AudioSettings;

/// Volume multiplier (0 to 1) caused by the fades, `time` seconds into a clip that lasts `duration` seconds.
/// Used by the preview; the export uses FFmpeg's own fades.
pub fn fade_gain(audio: &AudioSettings, time: f64, duration: f64) -> f64 {
    let mut gain: f64 = 1.0;
    if audio.fade_in > 0.0 && time < audio.fade_in {
        gain = gain.min((time / audio.fade_in).max(0.0));
    }
    let remaining = duration - time;
    if audio.fade_out > 0.0 && remaining < audio.fade_out {
        gain = gain.min((remaining / audio.fade_out).max(0.0));
    }
    gain
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_ramp_at_both_ends() {
        let a = AudioSettings { fade_in: 2.0, fade_out: 1.0, ..Default::default() };
        assert_eq!(fade_gain(&a, 0.0, 10.0), 0.0);
        assert_eq!(fade_gain(&a, 1.0, 10.0), 0.5);
        assert_eq!(fade_gain(&a, 5.0, 10.0), 1.0);
        assert_eq!(fade_gain(&a, 9.5, 10.0), 0.5);
        assert_eq!(fade_gain(&AudioSettings::default(), 0.0, 10.0), 1.0);
    }
}
