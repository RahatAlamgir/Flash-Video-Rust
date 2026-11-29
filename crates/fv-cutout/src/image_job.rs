//! Cut-out for a still picture: run the model once and save the picture again as a PNG with transparency, at the
//! picture's own full size. The preview and the export then simply use that PNG instead of the original.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};


use fv_media::data_folder::data_folder;
use fv_media::hide::hide_window;
use fv_media::locate::{find_ffmpeg, find_ffprobe};
use super::engine::{status, Target};
use super::frames::{working_size, FrameReader};
use super::matter::open;

#[derive(Debug, Clone)]
pub struct ImageRequest {
    pub id: String,
    pub path: String,
    pub target: Target,
}

#[derive(Debug, Clone)]
pub struct ImageDone {
    /// The finished PNG (the picture with its background made transparent).
    pub path: String,
}

/// The picture's size in pixels.
fn picture_size(path: &str) -> Result<(u32, u32), String> {
    let ffprobe = find_ffprobe().ok_or("FFprobe was not found.")?;
    let mut command = Command::new(ffprobe);
    command
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0", "--", path])
        .stdin(Stdio::null());
    hide_window(&mut command);
    let output = command.output().map_err(|e| format!("Could not start FFprobe: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (w, h) = text.trim().split_once(',').ok_or("The picture could not be read.")?;
    match (w.trim().parse::<u32>(), h.trim().parse::<u32>()) {
        (Ok(w), Ok(h)) if w > 0 && h > 0 => Ok((w, h)),
        _ => Err("The picture could not be read.".into()),
    }
}

pub fn run(request: &ImageRequest, cancel: &AtomicBool) -> Result<ImageDone, String> {
    if request.id.is_empty() || !request.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("The cut-out has an invalid name.".into());
    }
    let s = status();
    if !(s.runtime && if request.target == Target::Person { s.person } else { s.product }) {
        return Err("The AI files have not been downloaded yet.".into());
    }
    let (full_w, full_h) = picture_size(&request.path)?;
    let (w, h) = working_size(full_w, full_h);

    // The model looks at the picture at working size.
    let mut matter = open(request.target)?;
    let mut reader = FrameReader::still(&request.path, w, h)?;
    let mut frame = Vec::new();
    let got = reader.next(&mut frame);
    reader.stop();
    if !got? {
        return Err("The picture could not be read.".into());
    }
    if cancel.load(Ordering::SeqCst) {
        return Err("The cut-out was cancelled.".into());
    }
    let mask = matter.matte(&frame, w, h)?;

    // Save the mask as a grey picture (PGM), then make the PNG: the original at full size with the mask as its transparency.
    let folder = data_folder("cutouts");
    let mask_file = folder.join(format!("{}.mask.pgm", request.id));
    let output = folder.join(format!("{}.png", request.id));
    {
        let mut file = std::fs::File::create(&mask_file).map_err(|e| format!("Could not save the mask: {e}"))?;
        file.write_all(format!("P5\n{w} {h}\n255\n").as_bytes()).map_err(|e| e.to_string())?;
        file.write_all(&mask).map_err(|e| e.to_string())?;
    }
    let ffmpeg = find_ffmpeg().ok_or("FFmpeg was not found.")?;
    let part = output.with_extension("png.part");
    let mut command = Command::new(ffmpeg);
    command
        .args(["-y", "-v", "error", "-nostdin", "-i", &request.path, "-i", &mask_file.to_string_lossy()])
        .args(["-filter_complex", &format!("[1:v]scale={full_w}:{full_h}:flags=bicubic,format=gray[m];[0:v]format=rgb24[a];[a][m]alphamerge[o]")])
        .args(["-map", "[o]", "-frames:v", "1", "-f", "image2", "-c:v", "png"])
        .arg(&part)
        .stdin(Stdio::null())
        .stderr(Stdio::piped());
    hide_window(&mut command);
    let finished = command.output().map_err(|e| format!("Could not start FFmpeg: {e}"))?;
    let _ = std::fs::remove_file(&mask_file);
    if !finished.status.success() {
        let _ = std::fs::remove_file(&part);
        let text = String::from_utf8_lossy(&finished.stderr).trim().to_owned();
        return Err(if text.is_empty() { "FFmpeg could not save the picture.".into() } else { text });
    }
    let _ = std::fs::remove_file(&output);
    std::fs::rename(&part, &output).map_err(|e| format!("Could not save the picture: {e}"))?;
    Ok(ImageDone { path: output.to_string_lossy().into_owned() })
}
