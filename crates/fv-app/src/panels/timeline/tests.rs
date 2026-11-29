//! The timeline driven like a user would: fake mouse events go through the real egui and the real panel code.

use super::*;
use eframe::egui::{Context, Event, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, TouchPhase, pos2, vec2};
use fv_core::edit::add::{Placement, add_clip_from_asset};
use fv_core::ids::ClipId;
use fv_core::model::asset::{AssetKind, MediaAsset};

struct Rig {
    ctx: Context,
    state: AppState,
    time: f64,
}

impl Rig {
    fn new() -> Self {
        let ctx = Context::default();
        let mut state = AppState::new(&ctx);
        let asset = state.editor.project.new_asset_id();
        state.editor.project.assets.push(MediaAsset {
            id: asset,
            kind: AssetKind::Video,
            has_audio: true,
            name: "clip.mp4".into(),
            path: "C:/none/clip.mp4".into(),
            fps: 25.0,
            duration: 4.0,
            width: 1280,
            height: 720,
            size: 1,
        });
        let mut rig = Self { ctx, state, time: 0.0 };
        rig.add(asset, 0, 1.0);
        rig.frame(vec![]);
        rig.frame(vec![]);
        rig
    }

    fn add(&mut self, asset: fv_core::ids::AssetId, track: u32, start: f64) -> ClipId {
        add_clip_from_asset(&mut self.state.editor.project, asset, Some(Placement { track, start, snap: 0.0 }), 0.0).unwrap()
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 340.0))), events, time: Some(self.time), ..Default::default() };
        let Self { ctx, state, .. } = self;
        let mut output = ctx.run_ui(raw, |ui| show(ui, state));
        output.textures_delta.clear(); // nothing is drawn to a screen here
    }

    fn geo(&self) -> Geometry {
        self.state.timeline.last.expect("the timeline was drawn")
    }

    fn clip(&self) -> fv_core::model::clip::Clip {
        self.state.editor.project.clips[0].clone()
    }

    fn mouse_move(&mut self, to: Pos2) {
        self.frame(vec![Event::PointerMoved(to)]);
    }

    fn button(&mut self, at: Pos2, pressed: bool) {
        self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }

    /// Press at `from`, drag in a few steps to `to`, release.
    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.mouse_move(from);
        self.button(from, true);
        for step in 1..=4 {
            self.mouse_move(from + (to - from) * (step as f32 / 4.0));
        }
        self.button(to, false);
        self.frame(vec![]);
    }
}

#[test]
fn clicking_a_clip_selects_it_and_empty_space_clears_the_selection() {
    let mut rig = Rig::new();
    let g = rig.geo();
    let clip = rig.clip();
    let on_clip = g.clip_rect(&clip).center();
    rig.mouse_move(on_clip);
    rig.button(on_clip, true);
    rig.button(on_clip, false);
    assert_eq!(rig.state.editor.selected_clip, Some(clip.id));

    let empty = pos2(g.x_of(9.0), g.row_top(0) + 30.0);
    rig.mouse_move(empty);
    rig.button(empty, true);
    rig.button(empty, false);
    assert_eq!(rig.state.editor.selected_clip, None);
    assert_eq!(rig.clip().start, 1.0, "a click is not a move");
}

#[test]
fn pressing_the_ruler_moves_the_playhead_and_dragging_follows() {
    let mut rig = Rig::new();
    let g = rig.geo();
    let y = g.ruler.center().y;
    rig.drag(pos2(g.x_of(2.0), y), pos2(g.x_of(3.5), y));
    assert!((rig.state.editor.playhead - 3.5).abs() < 0.05, "{}", rig.state.editor.playhead);
    // the clip itself was not touched
    assert_eq!(rig.clip().start, 1.0);
}

#[test]
fn dragging_a_clip_to_another_track_and_time_moves_it_as_one_undo_step() {
    let mut rig = Rig::new();
    rig.state.editor.project.track_count = 3;
    rig.frame(vec![]);
    let g = rig.geo();
    let clip = rig.clip();
    let from = g.clip_rect(&clip).center();
    // 1.5 s to the right and up one track
    let to = from + vec2(1.5 * g.zoom, -TRACK_HEIGHT);
    rig.drag(from, to);

    let moved = rig.clip();
    assert_eq!(moved.track, 1);
    assert!((moved.start - 2.5).abs() < 0.2, "start {}", moved.start);

    let now = rig.time;
    rig.state.editor.undo(now);
    assert_eq!((rig.clip().track, rig.clip().start), (0, 1.0), "one undo brings it all the way back");
}

#[test]
fn dragging_the_left_edge_trims_the_start_and_keeps_the_end() {
    let mut rig = Rig::new();
    let g = rig.geo();
    let clip = rig.clip();
    let rect = g.clip_rect(&clip);
    let end_before = clip.end();
    let grip = pos2(rect.left() + 2.0, rect.center().y);
    rig.drag(grip, grip + vec2(1.0 * g.zoom, 0.0));

    let trimmed = rig.clip();
    assert!((trimmed.start - 2.0).abs() < 0.1, "start {}", trimmed.start);
    assert!((trimmed.in_point - 1.0).abs() < 0.1, "in point {}", trimmed.in_point);
    assert!((trimmed.end() - end_before).abs() < 1e-6, "the other end did not move");

    let now = rig.time;
    rig.state.editor.undo(now);
    assert_eq!((rig.clip().start, rig.clip().in_point), (1.0, 0.0), "the whole drag is one undo step");
}

#[test]
fn dragging_the_right_edge_shortens_the_clip() {
    let mut rig = Rig::new();
    let g = rig.geo();
    let rect = g.clip_rect(&rig.clip());
    let grip = pos2(rect.right() - 2.0, rect.center().y);
    rig.drag(grip, grip - vec2(1.5 * g.zoom, 0.0));
    let trimmed = rig.clip();
    assert!((trimmed.duration() - 2.5).abs() < 0.1, "length {}", trimmed.duration());
    assert_eq!(trimmed.start, 1.0);
}

#[test]
fn the_wheel_scrolls_up_and_down_and_shift_scrolls_sideways_but_nothing_zooms() {
    let mut rig = Rig::new();
    rig.state.editor.project.track_count = 12; // more rows than fit, so there is something to scroll
    rig.state.editor.project.clips[0].start = 30.0; // and a long way to the right
    rig.state.timeline.zoom = 100.0;
    let g = rig.geo();
    let mouse = pos2(g.x_of(3.0), g.tracks.center().y);
    let zoom_before = rig.state.timeline.zoom;
    rig.mouse_move(mouse);
    rig.frame(vec![]);
    assert!(rig.geo().max_scroll_y() > 0.0, "the rig must have rows to scroll");

    let wheel = |modifiers| Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, -80.0), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers };
    rig.frame(vec![wheel(Modifiers::NONE)]);
    for _ in 0..10 {
        rig.frame(vec![]);
    }
    assert!(rig.state.timeline.scroll_y > 0.0, "the wheel scrolls the tracks");
    assert_eq!(rig.state.timeline.scroll_x, 0.0, "and not sideways");
    assert_eq!(rig.state.timeline.zoom, zoom_before, "and does not zoom");

    let y_before = rig.state.timeline.scroll_y;
    rig.frame(vec![Event::ModifiersChanged(Modifiers::SHIFT), wheel(Modifiers::SHIFT)]);
    for _ in 0..10 {
        rig.frame(vec![]);
    }
    assert!(rig.state.timeline.scroll_x > 0.0, "shift + wheel scrolls sideways");
    assert_eq!(rig.state.timeline.scroll_y, y_before, "and not up and down");
    assert_eq!(rig.state.timeline.zoom, zoom_before);
}

#[test]
fn undo_and_redo_work_for_every_timeline_action() {
    let mut rig = Rig::new();
    let now = 100.0;
    let tracks_at_start = rig.state.editor.project.track_count;
    let clip = rig.clip().id;
    rig.state.editor.playhead = 2.0;
    rig.state.editor.select_clip(Some(clip));

    actions::split(&mut rig.state, now);
    assert_eq!(rig.state.editor.project.clips.len(), 2);
    actions::duplicate(&mut rig.state, now + 2.0, clip);
    assert_eq!(rig.state.editor.project.clips.len(), 3);
    actions::split_audio(&mut rig.state, now + 4.0, clip);
    assert_eq!(rig.state.editor.project.clips.len(), 4);
    actions::add_track_on_top(&mut rig.state, now + 6.0);
    actions::delete(&mut rig.state, now + 8.0, clip);
    assert_eq!(rig.state.editor.project.clips.len(), 3);

    actions::undo(&mut rig.state, now + 20.0);
    assert_eq!(rig.state.editor.project.clips.len(), 4, "delete undone");
    for _ in 0..4 {
        actions::undo(&mut rig.state, now + 20.0);
    }
    assert_eq!(rig.state.editor.project.clips.len(), 1, "everything undone");
    assert_eq!(rig.state.editor.project.track_count, tracks_at_start);
    for _ in 0..5 {
        actions::redo(&mut rig.state, now + 30.0);
    }
    assert_eq!(rig.state.editor.project.clips.len(), 3, "everything redone");
}

#[test]
fn drawing_a_crowded_timeline_does_not_fall_over() {
    let mut rig = Rig::new();
    let asset = rig.state.editor.project.assets[0].id;
    rig.state.editor.project.track_count = 8;
    for track in 0..8 {
        for n in 0..30 {
            rig.add(asset, track, f64::from(n) * 5.0);
        }
    }
    rig.state.timeline.zoom = MAX_ZOOM;
    for _ in 0..3 {
        rig.frame(vec![]);
    }
    rig.state.timeline.zoom = MIN_ZOOM;
    rig.state.timeline.scroll_x = 1.0e9;
    rig.frame(vec![]);
    assert!(rig.geo().scroll_x <= 150.0 * MIN_ZOOM + 1.0, "scroll is kept inside the timeline");
}

#[test]
fn dropping_a_media_card_on_a_track_adds_it_there() {
    let mut rig = Rig::new();
    rig.state.editor.project.track_count = 3;
    rig.frame(vec![]);
    let g = rig.geo();
    let asset = rig.state.editor.project.assets[0].id;
    let target = pos2(g.x_of(8.0), g.row_top(2) + 30.0);

    egui::DragAndDrop::set_payload(&rig.ctx, asset);
    rig.mouse_move(target);
    rig.mouse_move(target + vec2(1.0, 0.0));
    assert!(rig.state.timeline.last.is_some());
    rig.frame(vec![Event::PointerButton { pos: target, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);

    let clips = &rig.state.editor.project.clips;
    assert_eq!(clips.len(), 2, "the dropped media became a clip");
    let added = &clips[1];
    assert_eq!(added.track, 2, "on the track it was dropped on");
    assert!((added.start - 8.0).abs() < 0.3, "start {}", added.start);
    assert_eq!(rig.state.editor.selected_clip, Some(added.id));
}

/// 30 clips cut from a one-hour video, at the most and the least zoomed: a frame must stay quick (the numbers are
/// printed; run with `--release -- --nocapture` for the real ones).
#[test]
fn thirty_clips_of_a_one_hour_video_draw_quickly_at_every_zoom() {
    let mut rig = Rig::new();
    let asset = rig.state.editor.project.assets[0].id;
    rig.state.editor.project.assets[0].duration = 3600.0;
    rig.state.editor.project.clips.clear();
    rig.state.editor.project.track_count = 4;
    for n in 0..30u32 {
        let c = add_clip_from_asset(&mut rig.state.editor.project, asset, Some(Placement { track: n % 4, start: f64::from(n / 4) * 130.0 + f64::from(n % 4) * 3.0, snap: 0.0 }), 0.0).unwrap();
        let clip = rig.state.editor.project.clip_mut(c).unwrap();
        clip.in_point = f64::from(n) * 100.0;
        clip.out_point = clip.in_point + 120.0;
    }
    // the film strip and waveform every imported video has (110 frames of 72 px, 3600 s of sound)
    rig.state.media.set_filmstrip(asset, fv_media::visuals::Filmstrip { image: fv_media::thumbnail::Rgba { width: 110 * 72, height: 72, data: vec![90; 110 * 72 * 72 * 4] }, count: 110, step: 3600.0 / 110.0 });
    rig.state.media.set_waveform(asset, fv_media::visuals::Waveform { peaks: vec![120; 3600 * 50], per_second: 50 });
    let mut worst = 0.0f64;
    for zoom in [MIN_ZOOM, 30.0, MAX_ZOOM] {
        rig.state.timeline.zoom = zoom;
        rig.frame(vec![]);
        let began = std::time::Instant::now();
        for i in 0..20 {
            rig.state.timeline.scroll_x = 40.0 * i as f32;
            rig.frame(vec![]);
        }
        let per_frame = began.elapsed().as_secs_f64() * 1000.0 / 20.0;
        println!("zoom {zoom}: {per_frame:.2} ms a frame");
        worst = worst.max(per_frame);
    }
    assert!(worst < 120.0, "a frame took {worst:.1} ms");
}
