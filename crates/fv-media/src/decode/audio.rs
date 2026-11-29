//! Sound through an FFmpeg pipe: 32-bit float stereo at the sound card's sample rate, in small pieces.

use super::pipe::Piped;
use crate::locate::ffmpeg_command;
use std::path::PathBuf;
use std::sync::mpsc::TryRecvError;

/// How many sample frames (left + right pairs) are in each piece.
const PIECE_FRAMES: usize = 2048;
/// How many pieces may wait before FFmpeg is made to wait (about 1.5 seconds at 44.1 kHz).
const QUEUE: usize = 32;

#[derive(Clone, Debug)]
pub struct AudioRequest {
    pub path: PathBuf,
    /// Where in the source file to start, and how many source seconds to play.
    pub start: f64,
    pub length: f64,
    /// Playback speed (0.25 to 4).
    pub speed: f64,
    /// The sound card's sample rate.
    pub sample_rate: u32,
}

/// The FFmpeg filter that changes sound speed without changing pitch (`atempo` only accepts 0.5 to 2 per step).
pub fn speed_filter(speed: f64) -> Option<String> {
    let mut remaining = speed.clamp(0.25, 4.0);
    if (remaining - 1.0).abs() < 1e-6 {
        return None;
    }
    let mut steps = Vec::new();
    while remaining > 2.0 {
        steps.push("atempo=2.0".to_owned());
        remaining /= 2.0;
    }
    while remaining < 0.5 {
        steps.push("atempo=0.5".to_owned());
        remaining /= 0.5;
    }
    steps.push(format!("atempo={remaining:.6}"));
    Some(steps.join(","))
}

/// A running sound decoder. Pieces are interleaved stereo `f32`.
pub struct AudioStream {
    piped: Piped,
}

impl AudioStream {
    pub fn start(request: &AudioRequest) -> Result<Self, String> {
        let mut command = ffmpeg_command()?;
        command
            .args(["-v", "error", "-nostdin", "-ss", &format!("{:.4}", request.start.max(0.0)), "-t", &format!("{:.4}", request.length.max(0.0)), "-i"])
            .arg(&request.path);
        command.args(["-vn", "-sn"]);
        if let Some(filter) = speed_filter(request.speed) {
            command.args(["-af", &filter]);
        }
        command.args(["-ac", "2", "-ar", &request.sample_rate.to_string(), "-f", "f32le", "-"]);
        let piped = Piped::spawn(command, PIECE_FRAMES * 2 * 4, QUEUE)?;
        Ok(Self { piped })
    }

    /// The next piece, if one is ready. `Err(())` means the sound is over.
    #[allow(clippy::result_unit_err)]
    pub fn try_piece(&mut self) -> Result<Option<Vec<f32>>, ()> {
        match self.piped.pieces.try_recv() {
            Ok(bytes) => Ok(Some(bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_speed_needs_no_filter() {
        assert_eq!(speed_filter(1.0), None);
    }

    #[test]
    fn speeds_inside_one_step() {
        assert_eq!(speed_filter(1.5).unwrap(), "atempo=1.500000");
        assert_eq!(speed_filter(0.5).unwrap(), "atempo=0.500000");
        assert_eq!(speed_filter(2.0).unwrap(), "atempo=2.000000");
    }

    #[test]
    fn extreme_speeds_are_chained_and_multiply_back() {
        for speed in [0.25, 0.3, 3.0, 4.0, 2.5] {
            let filter = speed_filter(speed).unwrap();
            let product: f64 = filter.split(',').map(|s| s.trim_start_matches("atempo=").parse::<f64>().unwrap()).product();
            assert!((product - speed).abs() < 1e-5, "{speed}: {filter}");
            assert!(filter.split(',').all(|s| {
                let v: f64 = s.trim_start_matches("atempo=").parse().unwrap();
                (0.5..=2.0).contains(&v)
            }));
        }
    }

    #[test]
    fn out_of_range_speeds_are_clamped() {
        assert_eq!(speed_filter(100.0), speed_filter(4.0));
        assert_eq!(speed_filter(0.0), speed_filter(0.25));
    }
}
