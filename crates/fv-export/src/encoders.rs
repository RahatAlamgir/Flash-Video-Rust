//! Video encoders: the CPU one (x264) and the graphics-card ones (NVIDIA, Intel, AMD).
//!
//! A card's encoder can be listed by FFmpeg and still not work on this PC (no such card,
//! old driver), so each one is tried on a tiny test video before it is offered.

use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::thread;

use serde::Serialize;

use super::ffmpeg::{find_ffmpeg, hide_window};

#[derive(Debug, Clone, Serialize)]
pub struct EncoderInfo {
    pub id: &'static str,
    pub label: &'static str,
}

/// (id, label, FFmpeg codec name)
const GPU_ENCODERS: [(&str, &str, &str); 3] = [
    ("nvenc", "NVIDIA NVENC", "h264_nvenc"),
    ("qsv", "Intel Quick Sync", "h264_qsv"),
    ("amf", "AMD AMF", "h264_amf"),
];

static DETECTED: OnceLock<Vec<EncoderInfo>> = OnceLock::new();

/// The graphics-card encoders that really work here. The answer is remembered.
pub fn detect() -> &'static Vec<EncoderInfo> {
    DETECTED.get_or_init(|| {
        let Some(ffmpeg) = find_ffmpeg() else { return Vec::new() };

        let tests: Vec<_> = GPU_ENCODERS
            .iter()
            .map(|&(id, label, codec)| {
                let ffmpeg = ffmpeg.clone();
                thread::spawn(move || works(&ffmpeg, codec).then_some(EncoderInfo { id, label }))
            })
            .collect();
        tests.into_iter().filter_map(|t| t.join().ok().flatten()).collect()
    })
}

/// Try encoding a few frames with `codec`.
fn works(ffmpeg: &std::path::Path, codec: &str) -> bool {
    let mut command = Command::new(ffmpeg);
    command
        .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i"])
        .arg("color=c=black:s=256x256:r=30:d=0.3")
        .args(["-frames:v", "5", "-pix_fmt", "yuv420p", "-c:v", codec, "-f", "null", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_window(&mut command);
    command.status().map(|s| s.success()).unwrap_or(false)
}

pub fn is_known(id: &str) -> bool {
    id == "cpu" || GPU_ENCODERS.iter().any(|(gpu_id, _, _)| *gpu_id == id)
}

pub fn is_gpu(id: &str) -> bool {
    id != "cpu"
}

/// FFmpeg options that pick the encoder and set quality. `crf` is the usual
/// 0 to 51 scale (lower = better); each card's encoder reads it its own way.
pub fn video_args(encoder: &str, crf: u32) -> Vec<String> {
    let q = crf.to_string();
    let args: Vec<&str> = match encoder {
        "nvenc" => vec!["-c:v", "h264_nvenc", "-preset", "p5", "-tune", "hq", "-rc", "vbr", "-cq", &q, "-b:v", "0"],
        "qsv" => vec!["-c:v", "h264_qsv", "-preset", "medium", "-global_quality", &q],
        "amf" => vec![
            "-c:v", "h264_amf", "-quality", "quality", "-rc", "cqp", "-qp_i", &q, "-qp_p", &q, "-qp_b", &q,
        ],
        _ => vec!["-c:v", "libx264", "-preset", "medium", "-crf", &q],
    };
    args.into_iter().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_uses_x264() {
        assert_eq!(video_args("cpu", 23), ["-c:v", "libx264", "-preset", "medium", "-crf", "23"]);
    }

    #[test]
    fn each_card_gets_its_own_quality_option() {
        assert!(video_args("nvenc", 20).join(" ").contains("h264_nvenc"));
        assert!(video_args("nvenc", 20).join(" ").contains("-cq 20"));
        assert!(video_args("qsv", 20).join(" ").contains("-global_quality 20"));
        assert!(video_args("amf", 20).join(" ").contains("-qp_i 20"));
    }

    #[test]
    fn unknown_ids_are_rejected_or_fall_back() {
        assert!(is_known("cpu") && is_known("nvenc") && is_known("qsv") && is_known("amf"));
        assert!(!is_known("magic"));
        assert!(video_args("magic", 23).join(" ").contains("libx264"));
        assert!(!is_gpu("cpu") && is_gpu("nvenc"));
    }
}
