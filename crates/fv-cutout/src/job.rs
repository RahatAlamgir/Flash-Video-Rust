//! One cut-out job: run the model over the used part of a clip and save two files.
//!
//! - the mask (`<id>.mask.mkv`): a grey video, white where the thing to keep is. The export lays it over the original
//!   file, so the exported picture keeps the original's full quality.
//! - the preview (`<id>.webm`): a see-through copy the preview can play (VP9 with transparency), at most 960 wide.
//!
//! Frame `k` of both files is the clip's source at `from + k / fps`.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};


use fv_media::data_folder::data_folder;
use fv_media::hide::hide_window;
use fv_media::locate::find_ffmpeg;
use fv_media::probe::probe_file;
use fv_core::model::asset::AssetKind;
use super::engine::{status, Target};
use super::frames::{working_fps, working_size, FrameReader, MaskWriter};
use super::matter::open;

#[derive(Debug, Clone)]
pub struct Request {
    /// Names the files; letters, digits and dashes only.
    pub id: String,
    pub path: String,
    /// The part of the source to cut out, in seconds.
    pub from: f64,
    pub to: f64,
    pub target: Target,
}

#[derive(Debug, Clone)]
pub struct Done {
    pub mask_path: String,
    pub preview_path: String,
    pub from: f64,
    pub to: f64,
    pub width: usize,
    pub height: usize,
    pub fps: f64,
}

/// What the interface shows. `stage` is "cut" (the model, frame by frame) or "preview" (making the see-through copy).
#[derive(Debug, Clone)]
pub struct Progress {
    pub stage: &'static str,
    pub done: f64,
    pub total: f64,
}

/// Where the files of a job go.
pub fn files_of(id: &str) -> (PathBuf, PathBuf) {
    let folder = data_folder("cutouts");
    (folder.join(format!("{id}.mask.mkv")), folder.join(format!("{id}.webm")))
}

fn check(request: &Request) -> Result<(), String> {
    if request.id.is_empty() || !request.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("The cut-out has an invalid name.".into());
    }
    if !(request.from.is_finite() && request.to.is_finite() && request.from >= 0.0 && request.to > request.from) {
        return Err("The part of the clip to cut out is not valid.".into());
    }
    let s = status();
    let ready = s.runtime && if request.target == Target::Person { s.person } else { s.product };
    if !ready {
        return Err("The AI files have not been downloaded yet.".into());
    }
    Ok(())
}

pub fn run(request: &Request, cancel: &AtomicBool, report: &dyn Fn(Progress)) -> Result<Done, String> {
    check(request)?;
    let probe = probe_file(std::path::Path::new(&request.path))?;
    if probe.kind != AssetKind::Video || probe.width == 0 || probe.height == 0 {
        return Err("The cut-out needs a video or a picture.".into());
    }
    let (width, height) = working_size(probe.width, probe.height);
    let fps = working_fps(probe.fps);
    let seconds = request.to - request.from;
    let expected_frames = (seconds * fps).ceil().max(1.0);
    let (mask_path, preview_path) = files_of(&request.id);
    let mask_part = mask_path.with_extension("mkv.part");

    let mut matter = open(request.target)?;
    let mut reader = FrameReader::start(&request.path, request.from, seconds, fps, width, height)?;
    let mut writer = MaskWriter::start(&mask_part, fps, width, height)?;

    let result = (|| -> Result<(), String> {
        let mut frame = Vec::new();
        let (mut count, mut last_report) = (0.0_f64, Instant::now() - Duration::from_secs(1));
        while reader.next(&mut frame)? {
            if cancel.load(Ordering::SeqCst) {
                return Err("The cut-out was cancelled.".into());
            }
            writer.write(&matter.matte(&frame, width, height)?)?;
            count += 1.0;
            if last_report.elapsed() >= Duration::from_millis(300) {
                last_report = Instant::now();
                report(Progress { stage: "cut", done: count.min(expected_frames), total: expected_frames });
            }
        }
        if count < 1.0 {
            return Err("The clip has no pictures in that part.".into());
        }
        Ok(())
    })();
    reader.stop();
    match result {
        Ok(()) => writer.finish()?,
        Err(e) => {
            writer.abort();
            let _ = std::fs::remove_file(&mask_part);
            return Err(e);
        }
    }
    let _ = std::fs::remove_file(&mask_path);
    std::fs::rename(&mask_part, &mask_path).map_err(|e| format!("Could not save the mask: {e}"))?;

    report(Progress { stage: "cut", done: expected_frames, total: expected_frames });
    make_preview(request, &mask_path, &preview_path, fps, (width, height), probe.has_audio, cancel, report)?;
    Ok(Done {
        mask_path: mask_path.to_string_lossy().into_owned(),
        preview_path: preview_path.to_string_lossy().into_owned(),
        from: request.from,
        to: request.to,
        width,
        height,
        fps,
    })
}

/// The see-through copy for the preview: the clip's picture with the mask as its transparency (and its sound).
#[allow(clippy::too_many_arguments)]
fn make_preview(
    request: &Request,
    mask: &std::path::Path,
    output: &std::path::Path,
    fps: f64,
    (width, height): (usize, usize),
    has_audio: bool,
    cancel: &AtomicBool,
    report: &dyn Fn(Progress),
) -> Result<(), String> {
    let ffmpeg = find_ffmpeg().ok_or("FFmpeg was not found.")?;
    let seconds = request.to - request.from;
    let part = output.with_extension("webm.part");
    let _ = std::fs::remove_file(&part);

    let mut command = Command::new(ffmpeg);
    command
        .args(["-y", "-v", "error", "-nostdin", "-ss", &format!("{:.6}", request.from), "-t", &format!("{seconds:.6}"), "-i", &request.path])
        .args(["-i", &mask.to_string_lossy()])
        .args(["-filter_complex", &format!("[0:v]fps={fps},scale={width}:{height},format=rgb24[a];[1:v]format=gray[m];[a][m]alphamerge[o]")])
        .args(["-map", "[o]"]);
    if has_audio {
        command.args(["-map", "0:a:0", "-c:a", "libopus", "-b:a", "96k"]);
    }
    command
        .args(["-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-b:v", "0", "-crf", "34", "-deadline", "realtime", "-cpu-used", "8"])
        .args(["-row-mt", "1", "-auto-alt-ref", "0", "-t", &format!("{seconds:.6}")])
        .args(["-progress", "pipe:1", "-nostats", "-f", "webm"])
        .arg(&part)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_window(&mut command);
    let mut child = command.spawn().map_err(|e| format!("Could not start FFmpeg: {e}"))?;
    let stdout = child.stdout.take().ok_or("Could not read FFmpeg's progress.")?;
    let mut last = Instant::now() - Duration::from_secs(1);
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&part);
            return Err("The cut-out was cancelled.".into());
        }
        if let Some(done) = progress_seconds(&line)
            && last.elapsed() >= Duration::from_millis(300)
        {
            last = Instant::now();
            report(Progress { stage: "preview", done: done.clamp(0.0, seconds), total: seconds });
        }
    }
    let finished = child.wait_with_output().map_err(|e| e.to_string())?;
    if !finished.status.success() {
        let _ = std::fs::remove_file(&part);
        let text = String::from_utf8_lossy(&finished.stderr).trim().to_owned();
        return Err(if text.is_empty() { "FFmpeg could not make the preview.".into() } else { text });
    }
    let _ = std::fs::remove_file(output);
    std::fs::rename(&part, output).map_err(|e| format!("Could not save the preview: {e}"))
}

/// Seconds of video made so far, from one line of FFmpeg's `-progress` output.
pub fn progress_seconds(line: &str) -> Option<f64> {
    let micros = line.strip_prefix("out_time_us=")?.trim().parse::<i64>().ok()?;
    Some(micros.max(0) as f64 / 1_000_000.0)
}

/// The see-through preview that was made next to a mask (`<id>.mask.mkv` -> `<id>.webm`).
pub fn preview_of(mask: &std::path::Path) -> std::path::PathBuf {
    let name = mask.file_name().map(|n| n.to_string_lossy().replace(".mask.mkv", ".webm")).unwrap_or_default();
    mask.with_file_name(name)
}

#[cfg(test)]
mod preview_name_tests {
    use super::*;

    #[test]
    fn the_preview_sits_next_to_its_mask() {
        let p = preview_of(std::path::Path::new("D:/data/cutouts/abc-1.mask.mkv"));
        assert_eq!(p, std::path::Path::new("D:/data/cutouts/abc-1.webm"));
        let (mask, preview) = files_of("x-1");
        assert_eq!(preview_of(&mask), preview, "the same pair `files_of` makes");
    }
}
