//! Frames in and out of FFmpeg: it decodes the clip into raw colour frames that the model reads one by one, and a
//! second FFmpeg collects the model's answers (one grey picture per frame) into a lossless mask video.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use fv_media::hide::hide_window;
use fv_media::locate::find_ffmpeg;

/// The model works on pictures at most this big on the long side (bigger clips are shrunk for it; the mask is
/// stretched back up when it is used).
pub const MAX_SIDE: u32 = 960;
/// And at most this many frames a second (a 60 fps clip gets a 30 fps mask).
pub const MAX_FPS: f64 = 30.0;

/// The size the model works at: the clip's own shape, long side at most `MAX_SIDE`, both sides even.
pub fn working_size(width: u32, height: u32) -> (usize, usize) {
    let scale = (f64::from(MAX_SIDE) / f64::from(width.max(height).max(1))).min(1.0);
    let even = |v: f64| ((v * scale / 2.0).round() as usize * 2).max(2);
    (even(f64::from(width)), even(f64::from(height)))
}

/// The frame rate the mask is made at.
pub fn working_fps(fps: f64) -> f64 {
    if fps.is_finite() && fps > 1.0 { fps.min(MAX_FPS) } else { 30.0 }
}

/// FFmpeg reading `seconds` of `input` from `from`, as raw colour frames of `width` x `height` on its output.
pub struct FrameReader {
    child: Child,
    out: ChildStdout,
    frame_bytes: usize,
}

impl FrameReader {
    pub fn start(input: &str, from: f64, seconds: f64, fps: f64, width: usize, height: usize) -> Result<Self, String> {
        let ffmpeg = find_ffmpeg().ok_or("FFmpeg was not found.")?;
        let mut command = Command::new(ffmpeg);
        command
            .args(["-v", "error", "-nostdin", "-ss", &format!("{from:.6}"), "-t", &format!("{seconds:.6}"), "-i", input, "-an"])
            .args(["-vf", &format!("fps={fps},scale={width}:{height}:flags=bicubic")])
            .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        hide_window(&mut command);
        let mut child = command.spawn().map_err(|e| format!("Could not start FFmpeg: {e}"))?;
        let out = child.stdout.take().ok_or("Could not read FFmpeg's pictures.")?;
        Ok(FrameReader { child, out, frame_bytes: width * height * 3 })
    }

    /// The one picture of a still image file.
    pub fn still(input: &str, width: usize, height: usize) -> Result<Self, String> {
        let ffmpeg = find_ffmpeg().ok_or("FFmpeg was not found.")?;
        let mut command = Command::new(ffmpeg);
        command
            .args(["-v", "error", "-nostdin", "-i", input, "-an", "-map", "0:v:0", "-frames:v", "1"])
            .args(["-vf", &format!("scale={width}:{height}:flags=bicubic")])
            .args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        hide_window(&mut command);
        let mut child = command.spawn().map_err(|e| format!("Could not start FFmpeg: {e}"))?;
        let out = child.stdout.take().ok_or("Could not read FFmpeg's pictures.")?;
        Ok(FrameReader { child, out, frame_bytes: width * height * 3 })
    }

    /// The next frame, or None when the clip has ended.
    pub fn next(&mut self, buffer: &mut Vec<u8>) -> Result<bool, String> {
        buffer.resize(self.frame_bytes, 0);
        let mut filled = 0;
        while filled < self.frame_bytes {
            let n = self.out.read(&mut buffer[filled..]).map_err(|e| format!("Could not read a picture from FFmpeg: {e}"))?;
            if n == 0 {
                return Ok(false); // the end (a half frame at the very end is dropped)
            }
            filled += n;
        }
        Ok(true)
    }

    pub fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// FFmpeg collecting grey frames into a lossless video file (the mask).
pub struct MaskWriter {
    child: Child,
    input: Option<ChildStdin>,
}

impl MaskWriter {
    pub fn start(output: &Path, fps: f64, width: usize, height: usize) -> Result<Self, String> {
        let ffmpeg = find_ffmpeg().ok_or("FFmpeg was not found.")?;
        let mut command = Command::new(ffmpeg);
        command
            .args(["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "gray", "-s", &format!("{width}x{height}")])
            .args(["-framerate", &format!("{fps}"), "-i", "-", "-c:v", "ffv1", "-level", "3", "-pix_fmt", "gray", "-f", "matroska"])
            .arg(output)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        hide_window(&mut command);
        let mut child = command.spawn().map_err(|e| format!("Could not start FFmpeg: {e}"))?;
        let input = child.stdin.take();
        Ok(MaskWriter { child, input })
    }

    pub fn write(&mut self, frame: &[u8]) -> Result<(), String> {
        self.input
            .as_mut()
            .ok_or("The mask file is already closed.")?
            .write_all(frame)
            .map_err(|e| format!("Could not save the mask: {e}"))
    }

    /// Close the file properly. Returns FFmpeg's complaint if it failed.
    pub fn finish(mut self) -> Result<(), String> {
        drop(self.input.take()); // closing its input tells FFmpeg the video is complete
        let finished = self.child.wait_with_output().map_err(|e| e.to_string())?;
        if finished.status.success() {
            Ok(())
        } else {
            let text = String::from_utf8_lossy(&finished.stderr).trim().to_owned();
            Err(if text.is_empty() { "FFmpeg could not save the mask.".into() } else { text })
        }
    }

    pub fn abort(mut self) {
        drop(self.input.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_clips_are_shrunk_to_an_even_size_and_small_ones_kept() {
        assert_eq!(working_size(1920, 1080), (960, 540));
        assert_eq!(working_size(1080, 1920), (540, 960));
        assert_eq!(working_size(3840, 2160), (960, 540));
        assert_eq!(working_size(640, 360), (640, 360));
        assert_eq!(working_size(641, 361), (642, 362));
    }

    #[test]
    fn the_mask_never_runs_faster_than_30_frames_a_second() {
        assert_eq!(working_fps(60.0), 30.0);
        assert_eq!(working_fps(25.0), 25.0);
        assert_eq!(working_fps(0.0), 30.0);
    }
}
