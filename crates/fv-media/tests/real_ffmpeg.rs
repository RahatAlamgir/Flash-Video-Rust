//! Tests that run the real FFmpeg on a short generated video. They are skipped (with a note) when FFmpeg is
//! not on this PC. Set `FV_FFMPEG_DIR` to a folder holding ffmpeg.exe and ffprobe.exe to point at one.

use fv_core::model::asset::AssetKind;
use fv_media::locate::{ffmpeg_command, find_ffmpeg, find_ffprobe};
use fv_media::probe::probe_file;
use fv_media::thumbnail::{image_thumbnail, video_thumbnail};
use fv_media::visuals::{build_filmstrip, build_waveform};
use std::path::{Path, PathBuf};

fn have_ffmpeg() -> bool {
    let ok = find_ffmpeg().is_some() && find_ffprobe().is_some();
    if !ok {
        eprintln!("SKIPPED: FFmpeg not found (set FV_FFMPEG_DIR)");
    }
    ok
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flash-video-media-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn make(args: &[&str], out: &Path) {
    let mut c = ffmpeg_command().unwrap();
    c.args(["-v", "error", "-y"]).args(args).arg(out);
    let status = c.status().unwrap();
    assert!(status.success(), "ffmpeg failed to make {}", out.display());
}

#[test]
fn a_real_video_is_probed_thumbnailed_and_filmstripped() {
    if !have_ffmpeg() {
        return;
    }
    let video = temp("test.mkv");
    make(
        &["-f", "lavfi", "-i", "testsrc=size=640x360:rate=25:duration=4", "-f", "lavfi", "-i", "sine=frequency=440:duration=4", "-shortest"],
        &video,
    );

    let p = probe_file(&video).unwrap();
    assert_eq!((p.kind, p.width, p.height, p.has_audio), (AssetKind::Video, 640, 360, true));
    assert!((p.duration - 4.0).abs() < 0.2, "duration {}", p.duration);
    assert!((p.fps - 25.0).abs() < 0.01);

    let t = video_thumbnail(&video, p.duration, p.width, p.height).unwrap();
    assert_eq!((t.width, t.height), (192, 108));
    assert_eq!(t.data.len(), 192 * 108 * 4);
    assert!(t.data.chunks(4).any(|px| px[0] != 0 || px[1] != 0 || px[2] != 0), "not all black");

    let f = build_filmstrip(&video, p.duration, p.width, p.height).unwrap();
    assert_eq!((f.image.width, f.image.height), (128 * f.count, 72));
    assert!(f.count >= 2);

    let w = build_waveform(&video).unwrap();
    assert!(w.peaks.len() >= 190 && w.peaks.len() <= 210, "peaks {}", w.peaks.len());
    let loudest = *w.peaks.iter().max().unwrap();
    assert!((20..=60).contains(&loudest), "FFmpeg's sine is about 1/8 of full scale, got {loudest}");
}

#[test]
fn sound_and_picture_files_are_read() {
    if !have_ffmpeg() {
        return;
    }
    let sound = temp("test.wav");
    make(&["-f", "lavfi", "-i", "sine=frequency=300:duration=2"], &sound);
    let p = probe_file(&sound).unwrap();
    assert_eq!((p.kind, p.width, p.has_audio), (AssetKind::Audio, 0, true));

    let picture = temp("test.png");
    make(&["-f", "lavfi", "-i", "color=c=red:size=300x200:duration=1", "-frames:v", "1"], &picture);
    let p = probe_file(&picture).unwrap();
    assert_eq!((p.kind, p.width, p.height, p.has_audio), (AssetKind::Image, 300, 200, false));
    let t = image_thumbnail(&picture).unwrap();
    assert_eq!((t.width, t.height), (162, 108));
    let px = &t.data[0..4];
    assert!(px[0] > 240 && px[1] < 15 && px[2] < 15 && px[3] == 255, "red, got {px:?}");
}

#[test]
fn a_broken_file_gives_an_error_not_a_crash() {
    if !have_ffmpeg() {
        return;
    }
    let junk = temp("junk.mp4");
    std::fs::write(&junk, b"this is not a video").unwrap();
    assert!(probe_file(&junk).is_err());
}
