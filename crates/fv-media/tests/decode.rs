//! Decoding tests with the real FFmpeg (skipped when it is missing; set `FV_FFMPEG_DIR`).
//! The `#[ignore]` benchmark prints how fast the pipe approach is:
//! `cargo test -p fv-media --test decode bench -- --ignored --nocapture`

use fv_media::decode::{AudioRequest, AudioStream, FfmpegSource, FrameSource, Poll, StreamRequest};
use fv_media::locate::{ffmpeg_command, find_ffmpeg};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("flash-video-decode-test");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn make(args: &[&str], out: &Path) {
    let mut c = ffmpeg_command().unwrap();
    c.args(["-v", "error", "-y"]).args(args).arg(out);
    assert!(c.status().unwrap().success());
}

/// A 1080p25 test video with sound, made once per test run.
fn sample(seconds: u32) -> Option<PathBuf> {
    find_ffmpeg()?;
    let path = temp(&format!("sample-{seconds}.mp4"));
    if !path.exists() {
        let src = format!("testsrc2=size=1920x1080:rate=25:duration={seconds}");
        let snd = format!("sine=frequency=440:duration={seconds}");
        make(&["-f", "lavfi", "-i", &src, "-f", "lavfi", "-i", &snd, "-c:v", "libx264", "-preset", "ultrafast", "-g", "50", "-shortest"], &path);
    }
    Some(path)
}

fn request(path: &Path, start: f64) -> StreamRequest {
    StreamRequest { path: path.to_path_buf(), start, fps: 25.0, width: 960, height: 540 }
}

fn wait_frame(stream: &mut Box<dyn fv_media::decode::FrameStream>) -> Option<fv_media::decode::Frame> {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        match stream.poll() {
            Poll::Frame(f) => return Some(f),
            Poll::Pending => std::thread::sleep(Duration::from_millis(1)),
            Poll::Ended => return None,
        }
    }
    None
}

#[test]
fn a_stream_delivers_frames_in_order_from_the_start_time() {
    let Some(path) = sample(4) else { return eprintln!("SKIPPED: no FFmpeg") };
    let mut stream = FfmpegSource.open_stream(&request(&path, 1.0)).unwrap();
    let first = wait_frame(&mut stream).unwrap();
    let second = wait_frame(&mut stream).unwrap();
    assert!((first.time - 1.0).abs() < 1e-9 && (second.time - 1.04).abs() < 1e-9);
    assert_eq!((first.image.width, first.image.height, first.image.data.len()), (960, 540, 960 * 540 * 4));
    let mut count = 2;
    while wait_frame(&mut stream).is_some() {
        count += 1;
    }
    assert!((74..=76).contains(&count), "3 s at 25 fps, got {count}");
}

#[test]
fn a_still_is_the_right_size_and_not_black() {
    let Some(path) = sample(4) else { return eprintln!("SKIPPED: no FFmpeg") };
    let frame = FfmpegSource.still(&request(&path, 2.0)).unwrap();
    assert_eq!(frame.image.data.len(), 960 * 540 * 4);
    assert!(frame.image.data.chunks(4).any(|p| p[0] > 20));
    assert!(FfmpegSource.still(&request(&path, 100.0)).is_err(), "past the end there is no picture");
}

#[test]
fn audio_has_the_right_length_and_speed_changes_it() {
    let Some(path) = sample(4) else { return eprintln!("SKIPPED: no FFmpeg") };
    let count = |speed: f64| {
        let mut s = AudioStream::start(&AudioRequest { path: path.clone(), start: 0.0, length: 4.0, speed, sample_rate: 48000 }).unwrap();
        let (mut frames, deadline) = (0usize, Instant::now() + Duration::from_secs(20));
        loop {
            match s.try_piece() {
                Ok(Some(piece)) => frames += piece.len() / 2,
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(2)),
                _ => break,
            }
        }
        frames
    };
    let normal = count(1.0);
    assert!((normal as f64 - 4.0 * 48000.0).abs() < 4800.0, "4 s of sound, got {normal} frames");
    let double = count(2.0);
    assert!((double as f64 - 2.0 * 48000.0).abs() < 9600.0, "double speed is half as long, got {double}");
}

#[test]
fn dropping_a_stream_stops_ffmpeg() {
    let Some(path) = sample(4) else { return eprintln!("SKIPPED: no FFmpeg") };
    let start = Instant::now();
    for _ in 0..5 {
        let mut stream = FfmpegSource.open_stream(&request(&path, 0.0)).unwrap();
        let _ = wait_frame(&mut stream);
    } // each is dropped here while FFmpeg still has frames to give
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
#[ignore]
fn bench() {
    let Some(path) = sample(60) else { return eprintln!("SKIPPED: no FFmpeg") };
    println!("--- decoding 1080p25 H.264 to 960x540 through an FFmpeg pipe ---");

    // 1. how fast can pictures be taken in a row (playback needs 25-60 per second)
    let mut stream = FfmpegSource.open_stream(&request(&path, 0.0)).unwrap();
    let first = Instant::now();
    wait_frame(&mut stream).unwrap();
    println!("start-up to the first picture: {:?}", first.elapsed());
    let (begin, mut n) = (Instant::now(), 0);
    while n < 300 && wait_frame(&mut stream).is_some() {
        n += 1;
    }
    println!("streaming: {n} pictures in {:?} = {:.0} pictures per second", begin.elapsed(), f64::from(n) / begin.elapsed().as_secs_f64());
    drop(stream);

    // 2. how long does a scrub take (a new picture at a random place)
    let mut times = Vec::new();
    for i in 0..20 {
        let at = 2.0 + f64::from(i) * 2.7;
        let t = Instant::now();
        FfmpegSource.still(&request(&path, at)).unwrap();
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(|a, b| a.total_cmp(b));
    println!("scrubbing (a picture at a new time): median {:.0} ms, slowest {:.0} ms, fastest {:.0} ms", times[10], times[19], times[0]);
}

/// The AI cut-out's preview is a WebM with a transparency channel: the pictures must come out see-through.
#[test]
fn a_see_through_webm_is_decoded_with_its_transparency() {
    if find_ffmpeg().is_none() {
        return eprintln!("SKIPPED: no FFmpeg");
    }
    let path = temp("alpha.webm");
    // red picture; the mask is white on the left half and black on the right half
    make(
        &[
            "-f", "lavfi", "-i", "color=c=red:s=64x32:r=25:d=1", "-f", "lavfi", "-i", "color=c=black:s=64x32:r=25:d=1",
            "-f", "lavfi", "-i", "color=c=white:s=32x32:r=25:d=1",
            "-filter_complex", "[2:v]pad=64:32:0:0:black,format=gray[m];[0:v]format=rgb24[a];[a][m]alphamerge[o]",
            "-map", "[o]", "-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-b:v", "0", "-crf", "20", "-deadline", "realtime", "-cpu-used", "8", "-auto-alt-ref", "0", "-t", "1",
        ],
        &path,
    );
    let request = StreamRequest { path: path.clone(), start: 0.0, fps: 25.0, width: 64, height: 32 };
    let mut stream = FfmpegSource.open_stream(&request).unwrap();
    let frame = wait_frame(&mut stream).expect("a picture");
    let px = |x: usize, y: usize| {
        let i = (y * 64 + x) * 4;
        [frame.image.data[i], frame.image.data[i + 1], frame.image.data[i + 2], frame.image.data[i + 3]]
    };
    assert!(px(8, 16)[3] > 240 && px(8, 16)[0] > 200, "left half is kept (red): {:?}", px(8, 16));
    assert!(px(56, 16)[3] < 15, "right half is see-through: {:?}", px(56, 16));
}
