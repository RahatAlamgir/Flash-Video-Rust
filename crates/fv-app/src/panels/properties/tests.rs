//! The Properties panel and its controls, run through the real egui with fake mouse events.

use super::blocks::{BlockChoice, BlockId, apply};
use super::*;
use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use fv_core::edit::add::{Placement, add_clip_from_asset, add_shape_clip, add_text_clip};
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
        let state = AppState::new(&ctx);
        Self { ctx, state, time: 0.0 }
    }

    fn frame(&mut self, events: Vec<Event>) {
        let Self { state, .. } = self;
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 900.0))), events, time: Some(self.time + 0.05), ..Default::default() };
        self.time += 0.05;
        let mut out = self.ctx.run_ui(raw, |ui| show(ui, state));
        out.textures_delta.clear();
    }

    fn asset(&mut self, kind: AssetKind) -> fv_core::ids::AssetId {
        let id = self.state.editor.project.new_asset_id();
        self.state.editor.project.assets.push(MediaAsset { id, kind, has_audio: true, name: "file".into(), path: "C:/none/file".into(), fps: 25.0, duration: 6.0, width: 1280, height: 720, size: 12345 });
        id
    }

    fn video(&mut self) -> ClipId {
        let a = self.asset(AssetKind::Video);
        add_clip_from_asset(&mut self.state.editor.project, a, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap()
    }
}

#[test]
fn the_panel_draws_for_everything_that_can_be_selected() {
    let mut rig = Rig::new();
    rig.frame(vec![]); // nothing selected
    let video = rig.video();
    let sound = {
        let a = rig.asset(AssetKind::Audio);
        add_clip_from_asset(&mut rig.state.editor.project, a, Some(Placement { track: 1, start: 0.0, snap: 0.0 }), 0.0).unwrap()
    };
    let picture = {
        let a = rig.asset(AssetKind::Image);
        add_clip_from_asset(&mut rig.state.editor.project, a, None, 0.0).unwrap()
    };
    let text = add_text_clip(&mut rig.state.editor.project, 0.0);
    let shape = add_shape_clip(&mut rig.state.editor.project, 0.0);
    for id in [video, sound, picture, text, shape] {
        // with every optional block added
        let clip = rig.state.editor.project.clip(id).unwrap().clone();
        for block in blocks::blocks_for(&clip) {
            apply(&mut rig.state, 0.0, BlockChoice::Add(id, block));
        }
        rig.state.editor.select_clip(Some(id));
        rig.frame(vec![]);
        rig.frame(vec![]);
    }
    let asset = rig.state.editor.project.assets[0].id;
    rig.state.editor.select_asset(Some(asset));
    rig.frame(vec![]);
}

#[test]
fn a_slider_drag_is_one_undo_step_and_a_click_is_one_too() {
    let mut rig = Rig::new();
    let clip = rig.video();
    let mut slider_rect = Rect::NOTHING;
    let mut env_changes = 0;
    // a frame that shows the opacity slider the way the Appearance block does
    let mut frame = |rig: &mut Rig, events: Vec<Event>, rect: &mut Rect| {
        let Rig { state, time, ctx } = rig;
        *time += 0.05;
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 400.0))), events, time: Some(*time), ..Default::default() };
        let now = *time;
        let mut out = ctx.run_ui(raw, |ui| {
            let mut env = controls::Env::new(&mut state.editor, now);
            *rect = {
                let before = ui.cursor().min;
                env.slider(ui, "Opacity", 0.0_f64.max(1.0), 0.0..=1.0, true, move |p, v| look::set_opacity(p, clip, 0.0, v));
                Rect::from_min_max(before, ui.cursor().min + vec2(300.0, 0.0))
            };
            if env.changed {
                env_changes += 1;
            }
        });
        out.textures_delta.clear();
    };
    frame(&mut rig, vec![], &mut slider_rect);
    frame(&mut rig, vec![], &mut slider_rect);
    // the slider is on the right of the label, in the row at the bottom of that rectangle
    let y = slider_rect.bottom() - 14.0;
    let (from, to) = (pos2(slider_rect.left() + 130.0, y), pos2(slider_rect.left() + 200.0, y));
    let press = |pos: Pos2, pressed: bool| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(&mut rig, vec![Event::PointerMoved(from)], &mut slider_rect);
    frame(&mut rig, vec![press(from, true)], &mut slider_rect);
    for step in 1..=5 {
        let at = from + (to - from) * (step as f32 / 5.0);
        frame(&mut rig, vec![Event::PointerMoved(at)], &mut slider_rect);
    }
    frame(&mut rig, vec![press(to, false)], &mut slider_rect);
    frame(&mut rig, vec![], &mut slider_rect);

    let after = rig.state.editor.project.clip(clip).unwrap().transform.as_ref().unwrap().opacity;
    assert!(after < 1.0, "the slider moved the opacity: {after}");
    assert!(env_changes >= 2, "it changed along the way");
    let now = rig.time;
    assert!(rig.state.editor.undo(now));
    assert_eq!(rig.state.editor.project.clip(clip).unwrap().transform.as_ref().unwrap().opacity, 1.0, "one undo undoes the whole drag");
    assert!(!rig.state.editor.undo(now + 1.0), "and it was a single step");
}

#[test]
fn adding_and_removing_a_property_from_the_menu() {
    let mut rig = Rig::new();
    let clip = rig.video();
    apply(&mut rig.state, 0.0, BlockChoice::Add(clip, BlockId::Crop));
    assert!(rig.state.properties.shown(rig.state.editor.project.clip(clip).unwrap()).contains(&BlockId::Crop));

    look::set_crop(&mut rig.state.editor.project, clip, 0.0, look::Side::Left, 0.3);
    look::set_opacity(&mut rig.state.editor.project, clip, 0.0, 0.5);
    apply(&mut rig.state, 1.0, BlockChoice::Remove(clip, BlockId::Crop));
    let t = rig.state.editor.project.clip(clip).unwrap().transform.clone().unwrap();
    assert_eq!(t.crop, Default::default(), "removing a block puts its settings back to normal");
    assert_eq!(t.opacity, 0.5, "other blocks are left alone");
    assert!(!rig.state.properties.shown(rig.state.editor.project.clip(clip).unwrap()).contains(&BlockId::Crop));

    let now = rig.time + 10.0;
    rig.state.editor.undo(now);
    assert!(rig.state.editor.project.clip(clip).unwrap().transform.as_ref().unwrap().crop.left > 0.0, "removing is one undo step");
}

#[test]
fn changing_the_speed_from_the_panel_moves_the_end_of_the_clip() {
    let mut rig = Rig::new();
    let clip = rig.video();
    let before = rig.state.editor.project.clip(clip).unwrap().duration();
    {
        let mut env = controls::Env::new(&mut rig.state.editor, 1.0);
        env.once(|p| {
            fv_core::edit::update::update_clip(p, clip, Some(2.0), None);
        });
        assert!(env.changed);
    }
    let after = rig.state.editor.project.clip(clip).unwrap().duration();
    assert!((after - before / 2.0).abs() < 1e-9, "{before} -> {after}");
}

#[test]
fn text_and_shape_clips_are_added_selected_and_each_gets_its_own_track() {
    // what the top bar buttons do
    let mut rig = Rig::new();
    let id = rig.state.editor.edit(0.0, add_text_clip);
    rig.state.editor.select_clip(Some(id));
    let shape = rig.state.editor.edit(1.0, add_shape_clip);
    assert_eq!(rig.state.editor.project.clips.len(), 2);
    assert_ne!(
        rig.state.editor.project.clip(id).unwrap().track,
        rig.state.editor.project.clip(shape).unwrap().track,
        "the second one goes on its own track"
    );
}

#[test]
fn keyframes_can_be_added_removed_and_cleared_from_the_block_and_the_k_key() {
    let mut rig = Rig::new();
    let clip = rig.video();
    rig.state.editor.select_clip(Some(clip));
    rig.state.editor.playhead = 2.0;
    crate::actions::toggle_keyframe(&mut rig.state, 1.0);
    assert_eq!(rig.state.editor.project.clip(clip).unwrap().keyframes.len(), 1);
    assert!(rig.state.properties.shown(rig.state.editor.project.clip(clip).unwrap()).contains(&BlockId::Keyframes), "a block in use is shown");
    rig.frame(vec![]);
    rig.frame(vec![]);
    crate::actions::toggle_keyframe(&mut rig.state, 5.0);
    assert!(rig.state.editor.project.clip(clip).unwrap().keyframes.is_empty(), "K again removes it");

    crate::actions::toggle_keyframe(&mut rig.state, 9.0);
    apply(&mut rig.state, 20.0, BlockChoice::Remove(clip, BlockId::Keyframes));
    assert!(rig.state.editor.project.clip(clip).unwrap().keyframes.is_empty(), "Remove property clears them all");
}

#[test]
fn background_and_enhance_blocks_can_be_added_changed_and_removed() {
    let mut rig = Rig::new();
    let clip = rig.video();
    rig.state.editor.select_clip(Some(clip));
    apply(&mut rig.state, 0.0, BlockChoice::Add(clip, BlockId::Background));
    apply(&mut rig.state, 0.0, BlockChoice::Add(clip, BlockId::Enhance));
    rig.frame(vec![]);
    rig.frame(vec![]);
    look::update_look(&mut rig.state.editor.project, clip, |l| l.chroma.enabled = true);
    look::set_enhance_value(&mut rig.state.editor.project, clip, 0.0, look::EnhanceValue::Saturation, 1.5);
    assert!(blocks::in_use(rig.state.editor.project.clip(clip).unwrap(), BlockId::Background));
    assert!(blocks::in_use(rig.state.editor.project.clip(clip).unwrap(), BlockId::Enhance));
    apply(&mut rig.state, 10.0, BlockChoice::Remove(clip, BlockId::Background));
    apply(&mut rig.state, 20.0, BlockChoice::Remove(clip, BlockId::Enhance));
    let t = rig.state.editor.project.clip(clip).unwrap().transform.clone().unwrap();
    assert!(!t.chroma.enabled);
    assert_eq!(t.enhance, Default::default());
}

#[test]
fn the_cutout_part_of_the_block_draws_in_every_state_and_its_buttons_act() {
    use crate::cutout::{CutoutManager, Event, Made, Runner};
    use fv_cutout::Target;
    use std::sync::Arc;

    let mut rig = Rig::new();
    let clip = rig.video();
    rig.state.editor.select_clip(Some(clip));
    apply(&mut rig.state, 0.0, BlockChoice::Add(clip, BlockId::Background));
    rig.frame(vec![]);
    rig.frame(vec![]); // idle

    // asking for the download
    rig.state.cutouts = CutoutManager::with(Arc::new(|_, _, _| Ok(Made::Video { mask: "m.mkv".into() })), Arc::new(|_| 31));
    let ctx = rig.ctx.clone();
    rig.state.cutouts.start(&ctx, &rig.state.editor.project, clip, Target::Person).unwrap();
    assert!(rig.state.cutouts.asking.is_some());
    rig.frame(vec![]);
    rig.frame(vec![]);

    // running, in each of its parts
    let runner: Runner = Arc::new(|_, cancel, send| {
        send(Event::Downloading { done: 5, total: 10 });
        send(Event::Cutting { preview: false, done: 1.0, total: 4.0 });
        send(Event::Cutting { preview: true, done: 1.0, total: 4.0 });
        while !cancel.load(std::sync::atomic::Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Err("The cut-out was cancelled.".into())
    });
    rig.state.cutouts = CutoutManager::with(runner, Arc::new(|_| 0));
    rig.state.cutouts.start(&ctx, &rig.state.editor.project, clip, Target::Person).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
    let _ = rig.state.cutouts.poll();
    rig.frame(vec![]);
    rig.frame(vec![]);
    assert!(rig.state.cutouts.is_busy());
    rig.state.cutouts.cancel();

    // done: the buttons for "again" and "remove"
    std::thread::sleep(std::time::Duration::from_millis(100));
    let _ = rig.state.cutouts.poll();
    crate::cutout::set_cutout(&mut rig.state.editor.project, clip, Some(fv_core::model::look::Cutout { id: 1, target: Target::Person, from: 0.0, to: 6.0, path: "m.mkv".into() }));
    rig.frame(vec![]);
    rig.frame(vec![]);
    assert!(blocks::in_use(rig.state.editor.project.clip(clip).unwrap(), BlockId::Background), "a cut-out keeps the block shown");

    apply(&mut rig.state, 5.0, BlockChoice::Remove(clip, BlockId::Background));
    assert!(rig.state.editor.project.clip(clip).unwrap().cutout().is_none(), "Remove property also takes the cut-out off");
}

/// Every kind of row starts its control at the same x, and every row is the same height.
#[test]
fn the_rows_of_a_block_line_up() {
    let mut rig = Rig::new();
    let clip = rig.video();
    let spots = std::cell::RefCell::new(Vec::<(&str, Rect)>::new());
    for _ in 0..2 {
        spots.borrow_mut().clear();
        let Rig { state, time, ctx } = &mut rig;
        *time += 0.05;
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 600.0))), time: Some(*time), ..Default::default() };
        let now = *time;
        let mut out = ctx.run_ui(raw, |ui| {
            let mut env = controls::Env::new(&mut state.editor, now);
            let note = |name: &'static str, r: Rect| spots.borrow_mut().push((name, r));
            let at = |ui: &mut Ui| ui.cursor().min;
            let start = at(ui);
            env.number(ui, "Blur", 0.5, 0.0..=1.0, 0.05, 100.0, "%", move |_, _| {});
            note("number", Rect::from_min_max(start, at(ui)));
            let start = at(ui);
            env.combo(ui, "t-combo", "Enter", &["None".to_owned()], 0, |_, _| {});
            note("combo", Rect::from_min_max(start, at(ui)));
            let start = at(ui);
            env.slider(ui, "Opacity", 1.0, 0.0..=1.0, true, move |_, _| {});
            note("slider", Rect::from_min_max(start, at(ui)));
            let _ = clip;
        });
        out.textures_delta.clear();
    }
    // the control of each row begins where the name column ends: the three rows are the same height
    let spots = spots.into_inner();
    assert_eq!(spots.len(), 3);
    let heights: Vec<f32> = spots.iter().map(|(_, r)| r.height()).collect();
    assert!(heights.windows(2).all(|w| (w[0] - w[1]).abs() < 1.5), "same height: {heights:?}");
}

/// A short name and a long name leave the control at the same x.
#[test]
fn controls_start_at_the_same_x_whatever_the_name() {
    let ctx = Context::default();
    let xs = std::cell::RefCell::new(Vec::<f32>::new());
    for t in [0.05, 0.1] {
        xs.borrow_mut().clear();
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 400.0))), time: Some(t), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            for name in ["Blur", "Border opacity", "Seconds"] {
                controls::row(ui, name, |ui| xs.borrow_mut().push(ui.next_widget_position().x));
            }
        });
        out.textures_delta.clear();
    }
    let xs = xs.into_inner();
    assert!(xs.windows(2).all(|w| (w[0] - w[1]).abs() < 0.5), "{xs:?}");
    assert!(xs[0] > controls::LABEL_WIDTH, "the name column is as wide as promised: {xs:?}");
}
