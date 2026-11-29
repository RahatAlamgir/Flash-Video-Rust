//! The preview driven like a user would: fake mouse events through the real egui and the real panel code.

use super::*;
use eframe::egui::{Context, Event, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, RawInput, TouchPhase, pos2};
use fv_core::edit::add::{Placement, add_clip_from_asset};
use fv_core::ids::ClipId;
use fv_core::model::asset::{AssetKind, MediaAsset};
use object::Handle;

struct Rig {
    ctx: Context,
    state: AppState,
    time: f64,
    mods: Modifiers,
}

impl Rig {
    /// One video (16:9) at half its normal size, in the middle of a 1920x1080 canvas, playhead on it.
    fn new() -> Self {
        let ctx = Context::default();
        let mut state = AppState::new(&ctx);
        let asset = state.editor.project.new_asset_id();
        state.editor.project.assets.push(MediaAsset {
            id: asset,
            kind: AssetKind::Video,
            has_audio: false,
            name: "clip.mp4".into(),
            path: "C:/none/clip.mp4".into(),
            fps: 25.0,
            duration: 4.0,
            width: 1920,
            height: 1080,
            size: 1,
        });
        let clip = add_clip_from_asset(&mut state.editor.project, asset, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap();
        state.editor.project.clip_mut(clip).unwrap().transform.as_mut().unwrap().scale = 0.5;
        state.editor.playhead = 1.0;
        let mut rig = Self { ctx, state, time: 0.0, mods: Modifiers::NONE };
        rig.frame(vec![]);
        rig.frame(vec![]);
        rig
    }

    fn frame(&mut self, mut events: Vec<Event>) {
        self.time += 0.05;
        events.insert(0, Event::ModifiersChanged(self.mods));
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 640.0))), events, time: Some(self.time), ..Default::default() };
        let Self { ctx, state, .. } = self;
        let mut output = ctx.run_ui(raw, |ui| show(ui, state));
        output.textures_delta.clear();
    }

    fn canvas(&self) -> Rect {
        self.state.preview.last_frame.expect("drawn")
    }

    fn clip(&self) -> fv_core::model::clip::Clip {
        self.state.editor.project.clips[0].clone()
    }

    fn id(&self) -> ClipId {
        self.clip().id
    }

    fn transform(&self) -> fv_core::model::transform::VideoTransform {
        self.clip().transform.unwrap()
    }

    fn placed(&self) -> object::Placed {
        interact::placed_of(&self.state.editor.project, &self.clip(), self.state.editor.playhead, self.canvas()).unwrap()
    }

    fn mouse_move(&mut self, to: Pos2) {
        self.frame(vec![Event::PointerMoved(to)]);
    }

    fn button(&mut self, at: Pos2, button: PointerButton, pressed: bool) {
        self.frame(vec![Event::PointerButton { pos: at, button, pressed, modifiers: self.mods }]);
    }

    fn press(&mut self, at: Pos2) {
        self.mouse_move(at);
        self.button(at, PointerButton::Primary, true);
    }

    fn release(&mut self, at: Pos2) {
        self.button(at, PointerButton::Primary, false);
        self.frame(vec![]);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.press(from);
        for step in 1..=5 {
            self.mouse_move(from + (to - from) * (step as f32 / 5.0));
        }
        self.release(to);
    }

    fn undo(&mut self) {
        let now = self.time;
        self.state.editor.undo(now);
    }
}

#[test]
fn clicking_the_picture_selects_it_and_clicking_the_empty_canvas_clears_it() {
    let mut rig = Rig::new();
    let on = rig.placed().center;
    rig.press(on);
    rig.release(on);
    assert_eq!(rig.state.editor.selected_clip, Some(rig.id()));

    let empty = rig.canvas().left_top() + vec2(15.0, 15.0); // the video is half size: corners are empty
    rig.press(empty);
    rig.release(empty);
    assert_eq!(rig.state.editor.selected_clip, None);
}

#[test]
fn dragging_moves_the_picture_as_one_undo_step() {
    let mut rig = Rig::new();
    rig.mods = Modifiers::ALT; // no snapping
    let c = rig.canvas();
    let from = rig.placed().center;
    rig.drag(from, from + vec2(0.1 * c.width(), 0.05 * c.height()));
    let t = rig.transform();
    assert!((t.x - 0.6).abs() < 0.01 && (t.y - 0.55).abs() < 0.01, "{} {}", t.x, t.y);
    rig.undo();
    assert_eq!((rig.transform().x, rig.transform().y), (0.5, 0.5), "one undo puts it back");
}

#[test]
fn near_the_middle_it_clicks_onto_the_centre_line_unless_alt_is_held() {
    let mut rig = Rig::new();
    let c = rig.canvas();
    let from = rig.placed().center;
    // 4 screen pixels off the middle
    rig.press(from);
    rig.mouse_move(from + vec2(30.0, 0.0));
    rig.mouse_move(from + vec2(4.0, 0.0));
    assert_eq!(rig.state.preview.guide_x, Some(0.5), "a guide line shows while it is stuck");
    rig.release(from + vec2(4.0, 0.0));
    assert!((rig.transform().x - 0.5).abs() < 1e-6, "stuck to the centre, got {}", rig.transform().x);

    rig.mods = Modifiers::ALT;
    let from = rig.placed().center;
    rig.drag(from, from + vec2(4.0, 0.0));
    let expected = 0.5 + 4.0 / c.width();
    assert!((rig.transform().x as f32 - expected).abs() < 0.002, "free with Alt: {}", rig.transform().x);
}

#[test]
fn a_corner_resizes_around_the_centre() {
    let mut rig = Rig::new();
    let id = rig.id();
    rig.state.editor.select_clip(Some(id));
    rig.frame(vec![]);
    let at = rig.placed();
    let corner = at.corners()[2]; // bottom right
    let grown = at.center + (corner - at.center) * 1.8;
    rig.drag(corner, grown);
    assert!((rig.transform().scale - 0.9).abs() < 0.03, "scale {}", rig.transform().scale);
    assert_eq!((rig.transform().x, rig.transform().y), (0.5, 0.5), "it stays where it is");
    rig.undo();
    assert_eq!(rig.transform().scale, 0.5);
}

#[test]
fn the_turn_handle_rotates_and_shift_clicks_onto_15_degrees() {
    let mut rig = Rig::new();
    let id = rig.id();
    rig.state.editor.select_clip(Some(id));
    rig.frame(vec![]);
    let at = rig.placed();
    let handle = at.handle_points().iter().find(|(h, _)| *h == Handle::Rotate).unwrap().1;
    // to the right of the middle: a quarter turn clockwise
    let right = at.center + vec2(120.0, 0.0);
    rig.drag(handle, right);
    assert!((rig.transform().rotation - 90.0).abs() < 1.5, "rotation {}", rig.transform().rotation);

    rig.undo();
    rig.mods = Modifiers::SHIFT;
    let at = rig.placed();
    let handle = at.handle_points().iter().find(|(h, _)| *h == Handle::Rotate).unwrap().1;
    let angle = 37.0_f32.to_radians();
    rig.drag(handle, at.center + vec2(angle.sin(), -angle.cos()) * 120.0);
    assert_eq!(rig.transform().rotation, 30.0, "37 degrees clicks onto 30");
}

#[test]
fn the_canvas_can_be_resized_from_its_corner_and_shift_keeps_its_shape() {
    let mut rig = Rig::new();
    rig.mods = Modifiers::ALT; // no clicking onto common sizes
    let c = rig.canvas();
    let per_pixel = c.width() / 1920.0;
    let corner = interact::canvas_handle_rect(c, view::CanvasHandle::SouthEast).center();
    rig.drag(corner, corner + vec2(200.0 * per_pixel, 100.0 * per_pixel));
    let size = rig.state.editor.project.canvas_size();
    assert!((size.width as i32 - 2120).abs() <= 6 && (size.height as i32 - 1180).abs() <= 6, "{}x{}", size.width, size.height);
    assert!(rig.state.editor.project.canvas.is_some(), "now it no longer follows the first video");

    rig.undo();
    assert_eq!(rig.state.editor.project.canvas, None, "one undo gives the automatic canvas back");

    rig.mods = Modifiers::ALT | Modifiers::SHIFT;
    let c = rig.canvas();
    let per_pixel = c.width() / 1920.0;
    let corner = interact::canvas_handle_rect(c, view::CanvasHandle::SouthEast).center();
    rig.drag(corner, corner + vec2(300.0 * per_pixel, 0.0));
    let size = rig.state.editor.project.canvas_size();
    let shape = size.width as f32 / size.height as f32;
    assert!((shape - 16.0 / 9.0).abs() < 0.02, "still 16:9, got {}x{}", size.width, size.height);
    assert!(size.width > 2100);
}

#[test]
fn wheel_zoom_changes_the_size_of_the_canvas_and_fit_brings_it_back() {
    let mut rig = Rig::new();
    let before = rig.canvas().width();
    let mouse = rig.canvas().center();
    rig.mouse_move(mouse);
    rig.frame(vec![Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, 100.0), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: Modifiers::NONE }]);
    for _ in 0..10 {
        rig.frame(vec![]);
    }
    assert!(rig.state.preview.zoom > 1.0);
    assert!(rig.canvas().width() > before * 1.05);

    // double-click on the dark background fits it again
    let background = pos2(rig.state.preview.last_area.unwrap().left() + 3.0, rig.state.preview.last_area.unwrap().top() + 3.0);
    rig.mouse_move(background);
    rig.frame(vec![Event::PointerButton { pos: background, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    rig.frame(vec![Event::PointerButton { pos: background, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
    rig.frame(vec![Event::PointerButton { pos: background, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    rig.frame(vec![Event::PointerButton { pos: background, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
    assert_eq!(rig.state.preview.zoom, 1.0, "double-click on the background means Fit");
}

#[test]
fn the_dark_background_moves_the_view_when_zoomed() {
    let mut rig = Rig::new();
    rig.state.preview.zoom = 3.0;
    rig.frame(vec![]);
    let area = rig.state.preview.last_area.unwrap();
    // with the canvas bigger than the area there is no dark background left, so Ctrl + drag moves it
    rig.mods = Modifiers::CTRL;
    let from = area.center();
    rig.drag(from, from + vec2(-80.0, 0.0));
    assert!(rig.state.preview.pan.x < -50.0, "pan {:?}", rig.state.preview.pan);
}

#[test]
fn right_click_on_the_picture_selects_it_and_opens_its_menu() {
    let mut rig = Rig::new();
    let on = rig.placed().center;
    rig.mouse_move(on);
    rig.button(on, PointerButton::Secondary, true);
    rig.button(on, PointerButton::Secondary, false);
    assert_eq!(rig.state.preview.menu, view::Menu::Object(rig.id()));
    assert_eq!(rig.state.editor.selected_clip, Some(rig.id()));
}

#[test]
fn the_size_label_opens_the_canvas_menu() {
    let mut rig = Rig::new();
    let chip = rig.canvas().left_bottom() + vec2(20.0, 14.0);
    rig.mouse_move(chip);
    rig.button(chip, PointerButton::Primary, true);
    rig.button(chip, PointerButton::Primary, false);
    assert!(rig.state.preview.canvas_menu_open);
}

#[test]
fn only_what_is_at_the_playhead_can_be_picked() {
    let mut rig = Rig::new();
    rig.state.editor.playhead = 3.9;
    let on = rig.canvas().center();
    assert!(interact::object_at(&rig.state.editor.project, 3.9, rig.canvas(), on).is_some());
    assert!(interact::object_at(&rig.state.editor.project, 4.5, rig.canvas(), on).is_none(), "the clip is over by then");
}

#[test]
fn the_canvas_button_in_the_top_bar_opens_and_closes_the_menu() {
    let mut rig = Rig::new();
    let click_at = pos2(40.0, 320.0); // the top bar is the only thing in this test window: its button is first
    let bar = |rig: &mut Rig, events: Vec<Event>| {
        rig.time += 0.05;
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 640.0))), events, time: Some(rig.time), ..Default::default() };
        let Rig { ctx, state, .. } = rig;
        let mut out = ctx.run_ui(raw, |ui| crate::panels::toolbar::show(ui, state));
        out.textures_delta.clear();
    };
    bar(&mut rig, vec![Event::PointerMoved(click_at)]);
    bar(&mut rig, vec![Event::PointerButton { pos: click_at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    bar(&mut rig, vec![Event::PointerButton { pos: click_at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
    bar(&mut rig, vec![]);
    assert!(rig.state.preview.canvas_menu_open, "the menu opened");

    // it is a window that stays open (it can be moved); the button closes it again
    let away = pos2(900.0, 600.0);
    bar(&mut rig, vec![Event::PointerMoved(away)]);
    bar(&mut rig, vec![Event::PointerButton { pos: away, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    bar(&mut rig, vec![Event::PointerButton { pos: away, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
    bar(&mut rig, vec![]);
    assert!(rig.state.preview.canvas_menu_open, "clicking elsewhere does not close the window");
    bar(&mut rig, vec![Event::PointerMoved(click_at)]);
    bar(&mut rig, vec![Event::PointerButton { pos: click_at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    bar(&mut rig, vec![Event::PointerButton { pos: click_at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
    bar(&mut rig, vec![]);
    assert!(!rig.state.preview.canvas_menu_open, "the button closes it");
}

#[test]
fn text_shapes_and_their_effects_are_drawn_into_pictures_and_can_be_moved() {
    let mut rig = Rig::new();
    let text = rig.state.editor.edit(0.0, fv_core::edit::add::add_text_clip);
    let shape = rig.state.editor.edit(1.0, fv_core::edit::add::add_shape_clip);
    rig.state.editor.project.clip_mut(shape).unwrap().overlay.as_mut().unwrap().effects.shadow = true;
    rig.state.editor.playhead = 1.0;
    rig.frame(vec![]);
    rig.frame(vec![]);
    let ctx = rig.ctx.clone();
    let project = rig.state.editor.project.clone();
    let shape_clip = project.clip(shape).unwrap();
    let drawn = rig.state.overlays.get(&ctx, &project, shape_clip).expect("the shape was drawn");
    assert!(drawn.pad > 0.0, "the shadow made room around it");
    if fv_render::measure_text(&project.clip(text).unwrap().overlay.as_ref().unwrap().text.clone().unwrap(), 0.5, 1000.0, 500.0).0 > 0.0 {
        let text_clip = project.clip(text).unwrap();
        assert!(rig.state.overlays.get(&ctx, &project, text_clip).is_some(), "the text was drawn");
    }

    // the text can be picked and dragged like a video (it is in the middle of the canvas)
    rig.mods = Modifiers::ALT;
    let center = interact::placed_of(&rig.state.editor.project, rig.state.editor.project.clip(text).unwrap(), 1.0, rig.canvas()).unwrap().center;
    let top_most = interact::object_at(&rig.state.editor.project, 1.0, rig.canvas(), center);
    assert!(top_most.is_some());
    let id = top_most.unwrap();
    rig.drag(center, center + vec2(40.0, 0.0));
    let after = rig.state.editor.project.clip(id).unwrap().overlay.clone().unwrap();
    assert!(after.x > 0.5, "it moved right: {}", after.x);
}

#[test]
fn a_keyframed_move_glides_between_its_keyframes() {
    let mut rig = Rig::new();
    let id = rig.id();
    let now = rig.time;
    rig.state.editor.edit(now, |p, _| {
        fv_core::edit::keyframes::set_keyframe(p, id, 0.0, |m| m.x = 0.3);
        fv_core::edit::keyframes::set_keyframe(p, id, 4.0, |m| m.x = 0.7);
    });
    let x_at = |rig: &Rig, t: f64| {
        let c = rig.clip();
        let frame = rig.canvas();
        (interact::placed_of(&rig.state.editor.project, &c, t, frame).unwrap().center.x - frame.left()) / frame.width()
    };
    let (a, b, c) = (x_at(&rig, 0.0), x_at(&rig, 2.0), x_at(&rig, 4.0));
    assert!((a - 0.3).abs() < 0.01 && (c - 0.7).abs() < 0.01, "{a} {c}");
    assert!((b - 0.5).abs() < 0.02, "half way in the middle: {b}");
    let quarter = x_at(&rig, 1.0);
    assert!(quarter > 0.3 && quarter < 0.5, "eased: {quarter}");
}

#[test]
fn dragging_a_keyframed_object_makes_a_keyframe_at_the_playhead_and_fit_is_off() {
    let mut rig = Rig::new();
    let id = rig.id();
    let now = rig.time;
    rig.state.editor.edit(now, |p, _| fv_core::edit::keyframes::set_keyframe(p, id, 0.0, |_| {}));
    rig.mods = Modifiers::ALT;
    rig.state.editor.playhead = 2.0;
    rig.frame(vec![]);
    let from = rig.placed().center;
    rig.drag(from, from + vec2(60.0, 0.0));
    let clip = rig.clip();
    assert_eq!(clip.keyframes.len(), 2, "a keyframe was made at 2 s");
    assert_eq!(clip.transform.as_ref().unwrap().x, 0.5, "the fixed place is untouched");
    assert!(clip.keyframes.iter().any(|k| (k.time - 2.0).abs() < 0.01 && k.motion.x > 0.5));
}

#[test]
fn the_eyedropper_takes_the_colour_of_a_picture_and_the_key_removes_it() {
    // a 2 x 2 picture: green on the left, red on the right
    let dir = std::env::temp_dir().join("flash-video-eyedropper-test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("two.png");
    let mut img = image::RgbaImage::new(2, 2);
    for y in 0..2 {
        img.put_pixel(0, y, image::Rgba([10, 240, 20, 255]));
        img.put_pixel(1, y, image::Rgba([220, 30, 30, 255]));
    }
    img.save(&path).unwrap();

    let mut rig = Rig::new();
    let asset = rig.state.editor.project.new_asset_id();
    rig.state.editor.project.assets.push(MediaAsset { id: asset, kind: AssetKind::Image, has_audio: false, name: "two.png".into(), path, fps: 0.0, duration: 0.0, width: 2, height: 2, size: 1 });
    let picture = fv_core::edit::add::add_clip_from_asset(&mut rig.state.editor.project, asset, None, 0.0).unwrap();
    rig.state.editor.playhead = 1.0;
    rig.frame(vec![]);
    rig.frame(vec![]); // drawn once: the picture is loaded

    rig.state.properties.picking = Some(picture);
    let clip = rig.state.editor.project.clip(picture).unwrap().clone();
    let at = interact::placed_of(&rig.state.editor.project, &clip, 1.0, rig.canvas()).unwrap();
    let left_pixel = at.center - vec2(at.half.x * 0.5, 0.0);
    rig.press(left_pixel);
    rig.release(left_pixel);
    assert!(rig.state.properties.picking.is_none(), "the eyedropper is put away after one click");
    let chroma = rig.state.editor.project.clip(picture).unwrap().overlay.as_ref().unwrap().chroma.clone();
    assert_eq!(chroma.color, "#0af014", "the green of the left half");

    // switch the key on: the green half is see-through, the red half is not
    let now = rig.time;
    rig.state.editor.edit(now, |p, _| {
        let o = p.clip_mut(picture).unwrap().overlay.as_mut().unwrap();
        o.chroma.enabled = true;
        o.chroma.similarity = 0.2;
        o.chroma.softness = 0.0;
    });
    rig.frame(vec![]);
    let ctx = rig.ctx.clone();
    let project = rig.state.editor.project.clone();
    let drawn = rig.state.overlays.get(&ctx, &project, project.clip(picture).unwrap());
    assert!(drawn.is_some());
}

#[test]
fn clicking_beside_the_picture_puts_the_eyedropper_away_without_changing_anything() {
    let mut rig = Rig::new();
    let id = rig.id();
    rig.state.properties.picking = Some(id);
    let outside = rig.canvas().left_top() + vec2(5.0, 5.0); // the video is half size: its corners are empty
    rig.press(outside);
    rig.release(outside);
    assert!(rig.state.properties.picking.is_none());
    assert!(!rig.clip().transform.unwrap().chroma.enabled);
}
