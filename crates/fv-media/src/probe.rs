//! Reading a file's facts (length, size, frame rate, sound) with FFprobe; pictures are read directly.

use crate::hide::hide_window;
use crate::kinds::kind_of_path;
use crate::locate::find_ffprobe;
use fv_core::model::asset::AssetKind;
use fv_core::timeline::math::MAX_OVERLAY_SECONDS;
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};

/// What we learned about a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub kind: AssetKind,
    /// Seconds. Pictures get a very long length so they can be stretched on the timeline.
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    /// Frames per second (0 for sound files and pictures).
    pub fps: f64,
    pub has_audio: bool,
    pub size: u64,
}

/// "30000/1001" -> 29.97
fn parse_rate(text: &str) -> f64 {
    match text.split_once('/') {
        Some((a, b)) => {
            let (a, b) = (a.parse::<f64>().unwrap_or(0.0), b.parse::<f64>().unwrap_or(0.0));
            if b > 0.0 { a / b } else { 0.0 }
        }
        None => text.parse().unwrap_or(0.0),
    }
}

/// Turn FFprobe's JSON (`-show_format -show_streams`) into a `Probe`.
pub fn parse_probe(json: &Value, size: u64) -> Result<Probe, String> {
    let streams = json["streams"].as_array().cloned().unwrap_or_default();
    // A "video" stream that is only cover art (in an MP3, for example) is not a video.
    let video = streams.iter().find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"].as_i64().unwrap_or(0) == 0);
    let audio = streams.iter().find(|s| s["codec_type"] == "audio");
    if video.is_none() && audio.is_none() {
        return Err("The file has no video or sound that can be read.".into());
    }
    let duration = json["format"]["duration"]
        .as_str()
        .and_then(|d| d.parse::<f64>().ok())
        .or_else(|| video.and_then(|v| v["duration"].as_str()).and_then(|d| d.parse().ok()))
        .filter(|d| d.is_finite() && *d > 0.0)
        .ok_or("The file has no length.")?;

    Ok(Probe {
        kind: if video.is_some() { AssetKind::Video } else { AssetKind::Audio },
        duration,
        width: video.and_then(|v| v["width"].as_u64()).unwrap_or(0) as u32,
        height: video.and_then(|v| v["height"].as_u64()).unwrap_or(0) as u32,
        fps: video.and_then(|v| v["avg_frame_rate"].as_str().or(v["r_frame_rate"].as_str())).map(parse_rate).unwrap_or(0.0),
        has_audio: audio.is_some(),
        size,
    })
}

fn probe_with_ffprobe(path: &Path, size: u64) -> Result<Probe, String> {
    let ffprobe = find_ffprobe().ok_or("FFprobe was not found.")?;
    let mut command = Command::new(ffprobe);
    command.args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams", "--"]).arg(path).stdin(Stdio::null());
    hide_window(&mut command);
    let output = command.output().map_err(|e| format!("Could not start FFprobe: {e}"))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if message.is_empty() { "The file could not be read.".into() } else { message });
    }
    let json: Value = serde_json::from_slice(&output.stdout).map_err(|e| format!("Unreadable FFprobe answer: {e}"))?;
    parse_probe(&json, size)
}

fn probe_picture(path: &Path, size: u64) -> Result<Probe, String> {
    let (width, height) = image::image_dimensions(path).map_err(|e| format!("The file could not be read as a picture ({e})"))?;
    Ok(Probe { kind: AssetKind::Image, duration: MAX_OVERLAY_SECONDS, width, height, fps: 0.0, has_audio: false, size })
}

/// Read any supported file: video and sound with FFprobe, pictures directly.
pub fn probe_file(path: &Path) -> Result<Probe, String> {
    let kind = kind_of_path(path).ok_or("This kind of file is not supported.")?;
    let meta = std::fs::metadata(path).map_err(|e| format!("Cannot read the file: {e}"))?;
    if !meta.is_file() {
        return Err("This is not a file.".into());
    }
    // (A file named like a video that only holds sound is reported as sound: what is really inside wins.)
    if kind == AssetKind::Image { probe_picture(path, meta.len()) } else { probe_with_ffprobe(path, meta.len()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_rates_are_read() {
        assert!((parse_rate("30000/1001") - 29.97).abs() < 0.01);
        assert_eq!(parse_rate("25/1"), 25.0);
        assert_eq!(parse_rate("0/0"), 0.0);
        assert_eq!(parse_rate("24"), 24.0);
    }

    #[test]
    fn a_video_with_sound_is_read_from_ffprobes_answer() {
        let json: Value = serde_json::from_str(
            r#"{"streams":[
                {"codec_type":"video","codec_name":"h264","width":1920,"height":1080,"avg_frame_rate":"30000/1001","disposition":{"attached_pic":0}},
                {"codec_type":"audio","codec_name":"aac"}],
               "format":{"duration":"12.5"}}"#,
        )
        .unwrap();
        let p = parse_probe(&json, 1000).unwrap();
        assert_eq!((p.kind, p.width, p.height, p.has_audio, p.size), (AssetKind::Video, 1920, 1080, true, 1000));
        assert_eq!(p.duration, 12.5);
        assert!((p.fps - 29.97).abs() < 0.01);
    }

    #[test]
    fn cover_art_in_a_sound_file_does_not_make_it_a_video() {
        let json: Value = serde_json::from_str(
            r#"{"streams":[
                {"codec_type":"audio","codec_name":"mp3"},
                {"codec_type":"video","codec_name":"mjpeg","width":500,"height":500,"disposition":{"attached_pic":1}}],
               "format":{"duration":"200.1"}}"#,
        )
        .unwrap();
        let p = parse_probe(&json, 5).unwrap();
        assert_eq!((p.kind, p.width), (AssetKind::Audio, 0));
    }

    #[test]
    fn files_without_streams_or_length_are_refused() {
        let none: Value = serde_json::from_str(r#"{"streams":[],"format":{"duration":"3"}}"#).unwrap();
        assert!(parse_probe(&none, 1).is_err());
        let zero: Value = serde_json::from_str(r#"{"streams":[{"codec_type":"audio","codec_name":"mp3"}],"format":{}}"#).unwrap();
        assert!(parse_probe(&zero, 1).is_err());
    }

    #[test]
    fn unsupported_and_missing_files_are_refused() {
        assert!(probe_file(Path::new("notes.txt")).is_err());
        assert!(probe_file(Path::new("C:/definitely/not/here.mp4")).is_err());
    }
}
