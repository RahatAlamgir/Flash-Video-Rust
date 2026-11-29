//! End-to-end checks of the playback engine without a window: real FFmpeg, the real clock and (when there is one)
//! the real sound card. They are skipped when FFmpeg is missing (set `FV_FFMPEG_DIR`).

use super::*;
use eframe::egui::Context;
use fv_core::edit::add::{Placement, add_clip_from_asset};
use fv_core::model::asset::MediaAsset;
use fv_media::locate::{ffmpeg_command, find_ffmpeg};
use fv_media::probe::probe_file;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn make_sample(name: &str, seconds: u32) -> Option<PathBuf> {
    find_ffmpeg()?;
    let dir = std::env::temp_dir().join("flash-video-playback-test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    if !path.exists() {
        let src = format!("testsrc2=size=1280x720:rate=25:duration={seconds}");
        let snd = format!("sine=frequency=440:duration={seconds}");
        let mut c = ffmpeg_command().unwrap();
        c.args(["-v", "error", "-y", "-f", "lavfi", "-i", &src, "-f", "lavfi", "-i", &snd, "-c:v", "libx264", "-preset", "ultrafast", "-g", "25", "-shortest"]).arg(&path);
        assert!(c.status().unwrap().success());
    }
    Some(path)
}

fn editor_with(path: &std::path::Path, starts: &[f64]) -> Editor {
    let probe = probe_file(path).unwrap();
    let mut editor = Editor::new();
    let id = editor.project.new_asset_id();
    editor.project.assets.push(MediaAsset {
        id,
        kind: probe.kind,
        has_audio: probe.has_audio,
        name: "sample".into(),
        path: path.to_path_buf(),
        fps: probe.fps,
        duration: probe.duration,
        width: probe.width,
        height: probe.height,
        size: probe.size,
    });
    for (i, start) in starts.iter().enumerate() {
        add_clip_from_asset(&mut editor.project, id, Some(Placement { track: i as u32 % 2, start: *start, snap: 0.0 }), 0.0).unwrap();
    }
    editor
}

/// Run the engine like the window does (about 60 updates a second) for `seconds`.
fn run_for(playback: &mut Playback, ctx: &Context, editor: &mut Editor, seconds: f64) {
    let end = Instant::now() + Duration::from_secs_f64(seconds);
    while Instant::now() < end {
        playback.update(ctx, editor);
        std::thread::sleep(Duration::from_millis(16));
    }
}

#[test]
fn playing_moves_the_playhead_in_real_time_and_shows_pictures() {
    let Some(path) = make_sample("play.mp4", 6) else { return eprintln!("SKIPPED: no FFmpeg") };
    let ctx = Context::default();
    let mut playback = Playback::new(&ctx);
    let mut editor = editor_with(&path, &[0.0]);

    playback.play(&mut editor);
    let began = Instant::now();
    run_for(&mut playback, &ctx, &mut editor, 3.0);
    let wall = began.elapsed().as_secs_f64();
    let played = editor.playhead;
    println!("wall {wall:.2} s, playhead {played:.2} s, pictures shown {}, sound mixed {:.2} s, sound card: {}", playback.stats.frames_shown, playback.sound_mixed() as f64 / 48000.0, playback.stats.has_sound_card);

    // the clock starts after the 0.25 s pre-roll; it must then run at the speed of the real clock
    assert!((played - (wall - PREROLL_SECONDS)).abs() < 0.2, "playhead {played:.2} vs {:.2}", wall - PREROLL_SECONDS);
    let expected = (played * 25.0) as u64;
    assert!(playback.stats.frames_shown >= expected * 8 / 10, "only {} of about {expected} pictures were shown", playback.stats.frames_shown);
    assert!(playback.visible_layers().count() == 1, "a picture is on screen");
    if playback.stats.has_sound_card {
        let mixed = playback.sound_mixed() as f64 / 48000.0;
        assert!(mixed > played * 0.8, "sound mixed {mixed:.2} s of {played:.2} s played");
    }

    playback.pause(&mut editor);
    assert!(!playback.playing);
    let paused_at = editor.playhead;
    run_for(&mut playback, &ctx, &mut editor, 0.3);
    assert_eq!(editor.playhead, paused_at, "paused means standing still");
}

#[test]
fn playback_stops_at_the_end_and_play_starts_over() {
    let Some(path) = make_sample("short.mp4", 2) else { return eprintln!("SKIPPED: no FFmpeg") };
    let ctx = Context::default();
    let mut playback = Playback::new(&ctx);
    let mut editor = editor_with(&path, &[0.0]);
    playback.play(&mut editor);
    run_for(&mut playback, &ctx, &mut editor, 3.0);
    assert!(!playback.playing, "it stopped by itself");
    assert!((editor.playhead - 2.0).abs() < 0.05, "stopped at the end, got {}", editor.playhead);
    playback.play(&mut editor);
    assert!(playback.playing && editor.playhead == 0.0, "play at the end starts from the beginning");
    playback.pause(&mut editor);
}

#[test]
fn a_second_clip_starts_on_time_after_a_gap() {
    let Some(path) = make_sample("gap.mp4", 2) else { return eprintln!("SKIPPED: no FFmpeg") };
    let ctx = Context::default();
    let mut playback = Playback::new(&ctx);
    let mut editor = editor_with(&path, &[0.0, 3.0]); // 0..2, gap, 3..5
    playback.seek(&mut editor, 1.2);
    playback.play(&mut editor);
    run_for(&mut playback, &ctx, &mut editor, 2.0); // playhead about 1.2 + 1.75 = 2.95
    assert!(playback.visible_layers().count() == 0, "gap: nothing on screen at {:.2}", editor.playhead);
    run_for(&mut playback, &ctx, &mut editor, 0.9); // now about 3.8
    assert!(editor.playhead > 3.2, "playhead {}", editor.playhead);
    assert_eq!(playback.visible_layers().count(), 1, "the second clip is on screen");
    playback.pause(&mut editor);
}

#[test]
fn scrubbing_while_paused_shows_the_newest_picture_quickly() {
    let Some(path) = make_sample("scrub.mp4", 6) else { return eprintln!("SKIPPED: no FFmpeg") };
    let ctx = Context::default();
    let mut playback = Playback::new(&ctx);
    let mut editor = editor_with(&path, &[0.0]);

    // drag the playhead quickly through the video: 30 positions, one every 16 ms
    for i in 0..30 {
        playback.seek(&mut editor, f64::from(i) * 0.19);
        playback.update(&ctx, &mut editor);
        std::thread::sleep(Duration::from_millis(16));
    }
    let target = editor.playhead;
    let began = Instant::now();
    loop {
        playback.update(&ctx, &mut editor);
        let layer = playback.layers.values().next();
        if layer.is_some_and(|l| l.shown_key == Some(l.key_of(target)) && l.requested.is_none()) {
            break;
        }
        assert!(began.elapsed() < Duration::from_secs(3), "the final picture never arrived");
        std::thread::sleep(Duration::from_millis(5));
    }
    let settle = began.elapsed().as_secs_f64() * 1000.0;
    println!("after the drag stopped, the right picture arrived in {settle:.0} ms (a single picture takes {:.0} ms)", playback.stats.still_ms);
    assert!(settle < 400.0, "took {settle:.0} ms");
    assert_eq!(playback.visible_layers().count(), 1);

    // going back to a place already seen is instant (cache)
    playback.seek(&mut editor, 0.0);
    playback.update(&ctx, &mut editor);
    playback.seek(&mut editor, target);
    playback.update(&ctx, &mut editor);
    let layer = playback.layers.values().next().unwrap();
    assert_eq!(layer.shown_key, Some(layer.key_of(target)));
}

#[test]
fn cutting_while_playing_carries_on_and_the_cut_halves_still_play() {
    let Some(path) = make_sample("cut.mp4", 4) else { return eprintln!("SKIPPED: no FFmpeg") };
    let ctx = Context::default();
    let mut playback = Playback::new(&ctx);
    let mut editor = editor_with(&path, &[0.0]);
    playback.play(&mut editor);
    run_for(&mut playback, &ctx, &mut editor, 1.0);
    // cut the clip at 2.0 s while it plays, like pressing S
    let cut_at = 2.0;
    let before = editor.playhead;
    editor.edit(0.0, |p, _| fv_core::edit::split::split_at_playhead(p, cut_at, None));
    playback.project_changed(&mut editor);
    assert_eq!(editor.project.clips.len(), 2);
    assert!(playback.playing, "playing carries on");
    assert!((editor.playhead - before).abs() < 0.2, "the playhead did not jump");
    run_for(&mut playback, &ctx, &mut editor, 2.0);
    assert!(editor.playhead > 2.2, "playing went past the cut: {}", editor.playhead);
    assert_eq!(playback.visible_layers().count(), 1, "the second half is on screen");
    playback.pause(&mut editor);
}
