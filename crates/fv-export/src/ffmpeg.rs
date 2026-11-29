//! Asking FFmpeg and FFprobe simple questions. (Finding them is `fv-media`'s job.)

use std::path::Path;
use std::process::{Command, Stdio};

pub use fv_media::hide::hide_window;
pub use fv_media::locate::{find_ffmpeg, find_ffprobe, version_line};

/// How loud the background noise of a clip is, in dB: the level of its quietest
/// 0.1 second. Used to tell the noise remover what to remove. `None` if it can't be measured
/// (for example the clip is pure digital silence).
pub fn measure_noise_level(ffmpeg: &Path, file: &str, in_point: f64, duration: f64) -> Option<f64> {
    let mut command = Command::new(ffmpeg);
    command
        .args(["-hide_banner", "-nostats", "-ss", &format!("{in_point:.6}"), "-t", &format!("{duration:.6}")])
        .args(["-i", file, "-vn", "-af", "astats=measure_perchannel=none:measure_overall=RMS_trough:length=0.1"])
        .args(["-f", "null", "-"])
        .stdin(Stdio::null());
    hide_window(&mut command);
    let output = command.output().ok()?;
    parse_rms_trough(&String::from_utf8_lossy(&output.stderr))
}

/// Finds the "RMS trough" value in astats' report. (FFmpeg misspells it "RMS through".)
fn parse_rms_trough(report: &str) -> Option<f64> {
    report
        .lines()
        .find(|line| line.contains("RMS through dB") || line.contains("RMS trough dB"))
        .and_then(|line| line.rsplit(':').next())
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|db| db.is_finite())
}

/// Does the file have at least one audio stream?
pub fn has_audio(ffprobe: &Path, file: &str) -> bool {
    let mut command = Command::new(ffprobe);
    command.args(["-v", "error", "-select_streams", "a", "-show_entries", "stream=index", "-of", "csv=p=0", file]);
    hide_window(&mut command);
    command.output().map(|o| !String::from_utf8_lossy(&o.stdout).trim().is_empty()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::parse_rms_trough;

    #[test]
    fn reads_the_misspelled_ffmpeg_label() {
        let report = "[Parsed_astats_0 @ 0000] Overall\n[Parsed_astats_0 @ 0000] RMS through dB: -34.733429\n";
        assert_eq!(parse_rms_trough(report), Some(-34.733429));
    }

    #[test]
    fn silence_and_missing_values_give_none() {
        assert_eq!(parse_rms_trough("RMS through dB: -inf"), None);
        assert_eq!(parse_rms_trough("nothing useful here"), None);
    }
}
