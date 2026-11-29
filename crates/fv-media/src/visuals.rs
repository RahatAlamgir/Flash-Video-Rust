//! Pictures for the timeline, made with FFmpeg after a file is imported:
//!  - a "film strip": a row of small frames from the video
//!  - a "waveform": how loud the sound is, many times per second
//!
//! They take a few seconds, so the app makes them in the background.

use crate::hide::hide_window;
use crate::locate::ffmpeg_command;
use crate::thumbnail::Rgba;
use std::path::Path;
use std::process::Stdio;

/// Height of each small frame in the film strip, in pixels.
pub const FRAME_HEIGHT: u32 = 72;
const MAX_FRAME_WIDTH: u32 = 200;
/// Keep the whole strip narrower than this (graphics cards limit texture sizes).
const MAX_STRIP_WIDTH: u32 = 8000;
const MAX_FRAMES: u32 = 110;
/// Never take frames closer together than this many seconds.
const MIN_STEP_SECONDS: f64 = 0.5;

/// The sound is read at this sample rate to measure loudness (it doesn't need to be high).
const WAVE_SAMPLE_RATE: u32 = 4000;
/// How many loudness readings are made per second of sound.
pub const PEAKS_PER_SECOND: u32 = 50;

#[derive(Clone, Debug, PartialEq)]
pub struct Filmstrip {
    /// `count` frames side by side.
    pub image: Rgba,
    pub count: u32,
    /// Seconds of video between one frame and the next (frame k shows time k * step).
    pub step: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Waveform {
    /// One byte per reading, 0 (silent) to 255 (as loud as it gets).
    pub peaks: Vec<u8>,
    pub per_second: u32,
}

/// How the film strip is laid out: (width of one frame, number of frames, seconds between frames).
pub fn filmstrip_layout(duration: f64, video_width: u32, video_height: u32) -> (u32, u32, f64) {
    let aspect = f64::from(video_width.max(1)) / f64::from(video_height.max(1));
    let frame_width = ((((f64::from(FRAME_HEIGHT) * aspect) / 2.0).round() as u32) * 2).clamp(16, MAX_FRAME_WIDTH);
    let max_frames = (MAX_STRIP_WIDTH / frame_width).clamp(1, MAX_FRAMES);
    let step = (duration / f64::from(max_frames)).max(MIN_STEP_SECONDS);
    let count = ((duration / step).ceil() as u32).clamp(1, max_frames);
    (frame_width, count, step)
}

/// Loudness readings from raw 16-bit mono sound: the loudest sample in each group of `samples_per_reading`.
pub fn peaks_from_pcm(pcm: &[u8], samples_per_reading: usize) -> Vec<u8> {
    let samples: Vec<u16> = pcm.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs()).collect();
    samples
        .chunks(samples_per_reading.max(1))
        .map(|group| {
            let peak = group.iter().copied().max().unwrap_or(0);
            // 32768 is the loudest a 16-bit sample can be
            ((u32::from(peak) * 255) / 32768).min(255) as u8
        })
        .collect()
}

fn run(mut command: std::process::Command) -> Result<Vec<u8>, String> {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    hide_window(&mut command);
    let output = command.output().map_err(|e| format!("Could not start FFmpeg: {e}"))?;
    if !output.status.success() || output.stdout.is_empty() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(output.stdout)
}

pub fn build_filmstrip(path: &Path, duration: f64, width: u32, height: u32) -> Result<Filmstrip, String> {
    if !duration.is_finite() || duration <= 0.0 {
        return Err("The video has no length.".into());
    }
    let (frame_width, count, step) = filmstrip_layout(duration, width, height);
    // Take a frame every `step` seconds, fit each into the same size box, and put them in one row.
    let filter = format!(
        "fps={fps:.8},scale={frame_width}:{FRAME_HEIGHT}:force_original_aspect_ratio=decrease,\
         pad={frame_width}:{FRAME_HEIGHT}:(ow-iw)/2:(oh-ih)/2,tile={count}x1,format=rgba",
        fps = 1.0 / step
    );
    let mut command = ffmpeg_command()?;
    command.args(["-v", "error", "-an", "-sn", "-i"]).arg(path);
    command.args(["-vf", &filter, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
    let data = run(command)?;
    let (w, h) = (frame_width * count, FRAME_HEIGHT);
    if data.len() != (w * h * 4) as usize {
        return Err("The film strip came out the wrong size.".into());
    }
    Ok(Filmstrip { image: Rgba { width: w, height: h, data }, count, step })
}

pub fn build_waveform(path: &Path) -> Result<Waveform, String> {
    let mut command = ffmpeg_command()?;
    command.args(["-v", "error", "-i"]).arg(path);
    command.args(["-vn", "-ac", "1", "-ar", &WAVE_SAMPLE_RATE.to_string(), "-f", "s16le", "-"]);
    let pcm = run(command)?;
    Ok(Waveform { peaks: peaks_from_pcm(&pcm, (WAVE_SAMPLE_RATE / PEAKS_PER_SECOND) as usize), per_second: PEAKS_PER_SECOND })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_landscape_video_gets_wide_frames_and_a_reasonable_count() {
        let (w, count, step) = filmstrip_layout(223.0, 1280, 720);
        assert_eq!(w, 128);
        assert!((50..=MAX_FRAMES).contains(&count), "count {count}");
        assert!(w * count <= MAX_STRIP_WIDTH);
        assert!((step * f64::from(count) - 223.0).abs() < step);
    }

    #[test]
    fn short_videos_and_odd_shapes_stay_in_limits() {
        let (w, count, step) = filmstrip_layout(1.0, 1920, 1080);
        assert_eq!((count, step), (2, 0.5));
        assert_eq!(w, 128);
        let (w, _, _) = filmstrip_layout(10.0, 100, 4000); // very tall
        assert_eq!(w, 16);
        let (w, _, _) = filmstrip_layout(10.0, 4000, 100); // very wide
        assert_eq!(w, 200);
    }

    #[test]
    fn loudness_readings_use_the_loudest_sample_of_each_group() {
        let samples: [i16; 6] = [0, 1000, -32768, 5, 0, 0];
        let pcm: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(peaks_from_pcm(&pcm, 3), vec![255, 0]); // [0, 1000, -32768] is full scale; [5, 0, 0] is nearly silent
        assert_eq!(peaks_from_pcm(&pcm, 1)[1], 7); // 1000 / 32768 of full scale
        assert!(peaks_from_pcm(&[], 3).is_empty());
    }
}
