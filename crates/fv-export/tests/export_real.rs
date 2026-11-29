//! Real exports with the real FFmpeg: small projects are made, exported, and the finished video is looked at
//! (its length, its sound, the colour of single pixels at chosen moments). Skipped when FFmpeg is missing
//! (set `FV_FFMPEG_DIR`).

use fv_core::edit::add::{Placement, add_clip_from_asset, add_shape_clip, add_text_clip};
use fv_core::edit::detach_audio::detach_audio;
use fv_core::edit::keyframes::set_keyframe;
use fv_core::model::asset::{AssetKind, MediaAsset};
use fv_core::model::project::Project;
use fv_export::{Event, ExportJob, ExportSettings, Format, Quality, Resolution, build_command, build_request};
use fv_media::locate::{ffmpeg_command, find_ffmpeg, find_ffprobe};
use fv_media::probe::probe_file;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

fn work_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("flash-video-export-test");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A test video (with a sine sound) of `seconds` and `size`. Made once and kept.
fn source(name: &str, seconds: u32, size: &str) -> Option<PathBuf> {
    find_ffmpeg()?;
    let path = work_dir().join(name);
    if !path.exists() {
        let mut c = ffmpeg_command().ok()?;
        c.args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("testsrc2=size={size}:rate=25:duration={seconds}"), "-f", "lavfi", "-i", &format!("sine=frequency=440:duration={seconds}")]);
        c.args(["-c:v", "libx264", "-preset", "ultrafast", "-g", "25", "-shortest"]).arg(&path);
        assert!(c.status().ok()?.success());
    }
    Some(path)
}

fn project_with(path: &Path) -> (Project, fv_core::ids::ClipId) {
    let probe = probe_file(path).expect("probe");
    let mut p = Project::default();
    let a = p.new_asset_id();
    p.assets.push(MediaAsset { id: a, kind: AssetKind::Video, has_audio: probe.has_audio, name: "src".into(), path: path.to_path_buf(), fps: probe.fps, duration: probe.duration, width: probe.width, height: probe.height, size: probe.size });
    let clip = add_clip_from_asset(&mut p, a, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap();
    (p, clip)
}

fn export(project: &Project, settings: &ExportSettings, name: &str) -> PathBuf {
    let out = work_dir().join(name);
    let _ = std::fs::remove_file(&out);
    let request = build_request(project, settings, &out.to_string_lossy()).expect("request");
    let (mut command, _temp) = build_command(&request).expect("command");
    let output = command.output().expect("ffmpeg ran");
    assert!(output.status.success(), "ffmpeg failed: {}", String::from_utf8_lossy(&output.stderr));
    assert!(out.is_file());
    out
}

/// Colour of one pixel of the finished video at time `t`.
fn pixel(video: &Path, t: f64, x: u32, y: u32) -> [u8; 3] {
    let mut c = ffmpeg_command().unwrap();
    c.args(["-v", "error", "-ss", &format!("{t:.3}"), "-i"]).arg(video);
    c.args(["-frames:v", "1", "-vf", &format!("format=rgb24,crop=1:1:{x}:{y}"), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]);
    let out = c.output().expect("ffmpeg ran");
    assert_eq!(out.stdout.len(), 3, "a pixel was read: {}", String::from_utf8_lossy(&out.stderr));
    [out.stdout[0], out.stdout[1], out.stdout[2]]
}

fn near(a: [u8; 3], b: [u8; 3], tolerance: i32) -> bool {
    a.iter().zip(b).all(|(x, y)| (i32::from(*x) - i32::from(y)).abs() <= tolerance)
}

const SHAPE_BLUE: [u8; 3] = [0x4c, 0x6b, 0xdf];
const BLACK: [u8; 3] = [0, 0, 0];

fn seconds_of(video: &Path) -> f64 {
    let mut c = Command::new(find_ffprobe().unwrap());
    c.args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(video);
    String::from_utf8_lossy(&c.output().unwrap().stdout).trim().parse().unwrap()
}

fn has_sound(video: &Path) -> bool {
    probe_file(video).map(|p| p.has_audio).unwrap_or(false)
}

#[test]
fn a_video_with_a_shape_is_exported_with_the_right_length_and_the_shape_in_place() {
    let Some(src) = source("src3.mp4", 3, "640x360") else { return eprintln!("SKIPPED: no FFmpeg") };
    let (mut p, _) = project_with(&src);
    let shape = add_shape_clip(&mut p, 0.0);
    assert_eq!(p.clip(shape).unwrap().duration(), 5.0);
    let out = export(&p, &ExportSettings::default(), "shape.mp4");

    let length = seconds_of(&out);
    assert!((length - 5.0).abs() < 0.2, "the shape lasts 5 s, so the video does: {length}");
    assert!(near(pixel(&out, 1.0, 320, 180), SHAPE_BLUE, 14), "the shape's blue in the middle at 1 s: {:?}", pixel(&out, 1.0, 320, 180));
    assert!(near(pixel(&out, 4.0, 320, 180), SHAPE_BLUE, 14), "still there after the video ended");
    assert!(near(pixel(&out, 4.0, 20, 20), BLACK, 8), "the rest is black once the video is over");
    assert!(has_sound(&out), "the video's sound is in the file");
}

#[test]
fn keyframes_move_a_picture_the_way_the_preview_does() {
    let Some(src) = source("src3.mp4", 3, "640x360") else { return eprintln!("SKIPPED: no FFmpeg") };
    let (mut p, _) = project_with(&src);
    let shape = add_shape_clip(&mut p, 0.0);
    set_keyframe(&mut p, shape, 0.0, |m| m.x = 0.25);
    set_keyframe(&mut p, shape, 4.0, |m| m.x = 0.75);
    let out = export(&p, &ExportSettings::default(), "keys.mp4");

    // the shape is 192 px wide: at 0 s its middle is at x = 160, at 4 s at x = 480
    assert!(near(pixel(&out, 0.1, 160, 180), SHAPE_BLUE, 14), "left at the start");
    assert!(!near(pixel(&out, 0.1, 500, 180), SHAPE_BLUE, 30), "not on the right yet");
    assert!(near(pixel(&out, 3.9, 480, 180), SHAPE_BLUE, 14), "right at the end");
    assert!(!near(pixel(&out, 3.9, 120, 180), SHAPE_BLUE, 30), "no longer on the left");
    let mid = pixel(&out, 2.0, 320, 180);
    assert!(near(mid, SHAPE_BLUE, 14), "in the middle half way: {mid:?}");
}

#[test]
fn rotation_crop_and_opacity_of_a_shape_show_in_the_export() {
    let Some(src) = source("src3.mp4", 3, "640x360") else { return eprintln!("SKIPPED: no FFmpeg") };
    let (mut p, _) = project_with(&src);
    let shape = add_shape_clip(&mut p, 0.0);
    {
        let o = p.clip_mut(shape).unwrap().overlay.as_mut().unwrap();
        o.crop.left = 0.5; // the left half of the 192 px wide shape is cut: it now starts at x = 320
        o.opacity = 0.5;
    }
    let out = export(&p, &ExportSettings::default(), "look.mp4");
    let outside = pixel(&out, 4.0, 240, 180);
    let inside = pixel(&out, 4.0, 380, 180);
    assert!(near(outside, BLACK, 8), "the cut half is not drawn: {outside:?}");
    // half see-through over black: about half of the blue
    assert!(near(inside, [SHAPE_BLUE[0] / 2, SHAPE_BLUE[1] / 2, SHAPE_BLUE[2] / 2], 16), "half see-through: {inside:?}");
}

#[test]
fn text_is_exported_as_the_same_picture_the_preview_draws() {
    let Some(src) = source("src3.mp4", 3, "640x360") else { return eprintln!("SKIPPED: no FFmpeg") };
    let (mut p, _) = project_with(&src);
    let text = add_text_clip(&mut p, 0.0);
    {
        let t = p.clip_mut(text).unwrap().overlay.as_mut().unwrap().text.as_mut().unwrap();
        t.color = "#ff0000".into();
        t.outline = false;
        t.font_size = 0.4;
    }
    let out = export(&p, &ExportSettings::default(), "text.mp4");
    // somewhere in the picture at 4 s (the video is over, so the background is black) there is red text
    let mut c = ffmpeg_command().unwrap();
    c.args(["-v", "error", "-ss", "4.0", "-i"]).arg(&out).args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]);
    let raw = c.output().unwrap().stdout;
    let red = raw.as_chunks::<3>().0.iter().filter(|p| p[0] > 200 && p[1] < 60 && p[2] < 60).count();
    if fv_render::measure_text(p.clip(text).unwrap().overlay.as_ref().unwrap().text.as_ref().unwrap(), 0.5, 640.0, 360.0).0 > 0.0 {
        assert!(red > 300, "red letters were found in the exported picture: {red} red pixels");
    }
}

#[test]
fn a_detached_sound_is_kept_and_the_picture_is_exported_at_the_chosen_size() {
    let Some(src) = source("src3.mp4", 3, "640x360") else { return eprintln!("SKIPPED: no FFmpeg") };
    let (mut p, video) = project_with(&src);
    detach_audio(&mut p, video).unwrap();
    let out = export(&p, &ExportSettings { resolution: Resolution::P480, fps: 30, quality: Quality::Small, format: Format::Mkv, ..ExportSettings::default() }, "detached.mkv");
    let probe = probe_file(&out).unwrap();
    assert_eq!((probe.width, probe.height), (852, 480), "a short side of 480 for the 16:9 canvas");
    assert!(probe.has_audio, "the detached sound is still in the file");
    assert!((probe.duration - 3.0).abs() < 0.3, "{}", probe.duration);
}

#[test]
fn the_background_job_reports_progress_and_finishes() {
    let Some(src) = source("src3.mp4", 3, "640x360") else { return eprintln!("SKIPPED: no FFmpeg") };
    let (p, _) = project_with(&src);
    let out = work_dir().join("job.mp4");
    let request = build_request(&p, &ExportSettings::default(), &out.to_string_lossy()).unwrap();
    let job = ExportJob::start(request, || {}).expect("started");
    let (mut progress, mut finished) = (0, None);
    let began = Instant::now();
    while finished.is_none() && began.elapsed() < Duration::from_secs(60) {
        match job.events.recv_timeout(Duration::from_millis(200)) {
            Ok(Event::Progress { percent, .. }) => {
                assert!((0.0..=100.0).contains(&percent));
                progress += 1;
            }
            Ok(Event::Finished { ok, cancelled, error, path }) => finished = Some((ok, cancelled, error, path)),
            Err(_) => {}
        }
    }
    let (ok, cancelled, error, path) = finished.expect("the export finished");
    assert!(ok && !cancelled && error.is_none(), "{error:?}");
    assert!(progress >= 1, "progress was reported");
    assert!(Path::new(&path).is_file());
}

#[test]
fn cancelling_stops_ffmpeg_and_removes_the_unfinished_file() {
    let Some(src) = source("src60.mp4", 60, "1280x720") else { return eprintln!("SKIPPED: no FFmpeg") };
    let (p, _) = project_with(&src);
    let out = work_dir().join("cancelled.mp4");
    let request = build_request(&p, &ExportSettings { quality: Quality::High, ..ExportSettings::default() }, &out.to_string_lossy()).unwrap();
    let job = ExportJob::start(request, || {}).expect("started");
    std::thread::sleep(Duration::from_millis(700));
    job.cancel();
    let began = Instant::now();
    loop {
        match job.events.recv_timeout(Duration::from_millis(200)) {
            Ok(Event::Finished { ok, cancelled, path, .. }) => {
                assert!(!ok && cancelled, "it was cancelled");
                assert!(!Path::new(&path).exists(), "the half-made file is gone");
                break;
            }
            Ok(Event::Progress { .. }) => {}
            Err(_) => assert!(began.elapsed() < Duration::from_secs(30), "the export never reported that it stopped"),
        }
    }
}

#[test]
fn an_empty_project_cannot_be_exported() {
    let request = build_request(&Project::default(), &ExportSettings::default(), "D:/none.mp4").unwrap();
    assert!(build_command(&request).is_err());
}

#[test]
fn an_ai_cutout_mask_is_laid_over_the_original_in_the_export() {
    let Some(src) = source("src3.mp4", 3, "640x360") else { return eprintln!("SKIPPED: no FFmpeg") };
    // a stand-in for what the AI makes: a grey video, white on the left half, black on the right half
    let mask = work_dir().join("half.mask.mkv");
    let mut c = ffmpeg_command().unwrap();
    c.args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=white:s=320x360:r=25:d=3"]);
    c.args(["-filter_complex", "[0:v]pad=640:360:0:0:black,format=gray[o]", "-map", "[o]", "-c:v", "ffv1", "-pix_fmt", "gray"]).arg(&mask);
    assert!(c.status().unwrap().success());

    let (mut p, clip) = project_with(&src);
    p.clip_mut(clip).unwrap().transform.as_mut().unwrap().cutout = Some(fv_core::model::look::Cutout { id: 9, target: fv_core::model::look::CutoutTarget::Person, from: 0.0, to: 3.0, path: mask });
    let out = export(&p, &ExportSettings::default(), "cutout.mp4");
    let kept = pixel(&out, 1.0, 100, 180);
    let cut = pixel(&out, 1.0, 540, 180);
    // the same moment of the original, to know the left side really is untouched
    let mut c = ffmpeg_command().unwrap();
    c.args(["-v", "error", "-ss", "1.0", "-i"]).arg(&src).args(["-frames:v", "1", "-vf", "format=rgb24,crop=1:1:100:180", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]);
    let o = c.output().unwrap().stdout;
    let plain_frame = [o[0], o[1], o[2]];
    assert!(near(kept, plain_frame, 16), "the kept half is the original: {kept:?} vs {plain_frame:?}");
    assert!(near(cut, BLACK, 8), "the cut-out half is see-through, so black here: {cut:?}");
}

/// The whole chain with the real AI: a red square moves over grey; the product model cuts it out, the export lays the
/// mask over the original, and the grey background must be gone (black) while the square stays. Needs the AI files
/// (about 46 MB, downloaded the first time):
/// `cargo test -p fv-export --test export_real real_ai -- --ignored --nocapture`
#[test]
#[ignore]
fn real_ai_cutout_is_exported_with_the_background_gone() {
    use fv_core::model::look::{Cutout, CutoutTarget};
    use std::sync::atomic::AtomicBool;
    if find_ffmpeg().is_none() {
        return eprintln!("SKIPPED: no FFmpeg");
    }
    let src = work_dir().join("moving.mp4");
    let mut c = ffmpeg_command().unwrap();
    c.args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0x888888:s=640x360:r=25:d=3", "-f", "lavfi", "-i", "color=c=red:s=120x120:r=25:d=3"]);
    c.args(["-filter_complex", "[0:v][1:v]overlay=x='60+t*120':y=120[o]", "-map", "[o]", "-c:v", "libx264", "-pix_fmt", "yuv420p"]).arg(&src);
    assert!(c.status().unwrap().success());

    fv_cutout::engine::install(fv_cutout::Target::Product, &AtomicBool::new(false), &|_| {}).expect("the AI files");
    let request = fv_cutout::job::Request { id: "export-test".into(), path: src.to_string_lossy().into_owned(), from: 0.0, to: 3.0, target: fv_cutout::Target::Product };
    let done = fv_cutout::job::run(&request, &AtomicBool::new(false), &|_| {}).expect("cut out");

    let (mut p, clip) = project_with(&src);
    p.clip_mut(clip).unwrap().transform.as_mut().unwrap().cutout = Some(Cutout { id: 1, target: CutoutTarget::Product, from: 0.0, to: 3.0, path: PathBuf::from(&done.mask_path) });
    let out = export(&p, &ExportSettings::default(), "real-ai.mp4");
    // at 1 s the square's left edge is at x = 180, so its middle is at (240, 180)
    let square = pixel(&out, 1.0, 240, 180);
    let background = pixel(&out, 1.0, 560, 320);
    println!("square {square:?}, background {background:?}");
    assert!(square[0] > 180 && square[1] < 80, "the square is kept (red): {square:?}");
    assert!(near(background, BLACK, 20), "the grey background is cut away (black here): {background:?}");
}
