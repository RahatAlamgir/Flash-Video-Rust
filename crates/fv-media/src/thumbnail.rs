//! Small pictures for the media panel: one frame of a video, or a shrunken picture.

use crate::hide::hide_window;
use crate::locate::ffmpeg_command;
use std::path::Path;
use std::process::Stdio;

/// A picture as raw RGBA bytes (4 per pixel, not premultiplied).
#[derive(Clone, Debug, PartialEq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// The biggest thumbnail, in pixels.
pub const THUMB_W: u32 = 192;
pub const THUMB_H: u32 = 108;

/// The size of a picture of `w` x `h` shrunk to fit a `max_w` x `max_h` box (never bigger, even numbers, at least 2).
pub fn fit_box(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    let (w, h) = (w.max(1), h.max(1));
    let scale = (f64::from(max_w) / f64::from(w)).min(f64::from(max_h) / f64::from(h)).min(1.0);
    let even = |n: f64| ((n.round() as u32) / 2 * 2).max(2);
    (even(f64::from(w) * scale), even(f64::from(h) * scale))
}

/// One frame from a video, taken a little way in (a black first frame is common).
pub fn video_thumbnail(path: &Path, duration: f64, width: u32, height: u32) -> Result<Rgba, String> {
    let (tw, th) = fit_box(width, height, THUMB_W, THUMB_H);
    let at = (duration * 0.1).clamp(0.0, 5.0);
    let mut command = ffmpeg_command()?;
    command.args(["-v", "error", "-ss", &format!("{at:.3}"), "-i"]).arg(path);
    command.args(["-frames:v", "1", "-vf", &format!("scale={tw}:{th}"), "-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    hide_window(&mut command);
    let output = command.output().map_err(|e| format!("Could not start FFmpeg: {e}"))?;
    let expected = (tw * th * 4) as usize;
    if output.stdout.len() != expected {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if message.is_empty() { "No picture could be taken from the video.".into() } else { message });
    }
    Ok(Rgba { width: tw, height: th, data: output.stdout })
}

/// A picture file at (at most) the given size, for drawing it on the canvas.
pub fn picture_pixels(path: &Path, max_w: u32, max_h: u32) -> Result<Rgba, String> {
    let img = image::open(path).map_err(|e| format!("The picture could not be read ({e})"))?;
    let img = if img.width() > max_w || img.height() > max_h { img.thumbnail(max_w, max_h) } else { img };
    let rgba = img.to_rgba8();
    Ok(Rgba { width: rgba.width(), height: rgba.height(), data: rgba.into_raw() })
}

/// A shrunken copy of a picture file.
pub fn image_thumbnail(path: &Path) -> Result<Rgba, String> {
    let img = image::open(path).map_err(|e| format!("The picture could not be read ({e})"))?;
    let small = img.thumbnail(THUMB_W, THUMB_H).to_rgba8();
    Ok(Rgba { width: small.width(), height: small.height(), data: small.into_raw() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_keep_the_shape_and_never_grow() {
        assert_eq!(fit_box(1920, 1080, 192, 108), (192, 108));
        assert_eq!(fit_box(1080, 1920, 192, 108), (60, 108));
        assert_eq!(fit_box(100, 50, 192, 108), (100, 50));
        assert_eq!(fit_box(0, 0, 192, 108), (2, 2));
        assert_eq!(fit_box(1001, 1001, 192, 108).0 % 2, 0);
    }
}
