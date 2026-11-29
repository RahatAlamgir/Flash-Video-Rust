//! Where an object (video, picture, shape, text) is on screen at a moment, and the handles around it. Pure maths.

use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};
use fv_core::edit::arrange::TextMetrics;
use fv_core::model::asset::AssetKind;
use fv_core::model::clip::{Clip, ClipKind};
use fv_core::model::look::Crop;
use fv_core::model::project::Project;
use fv_core::motion::animation::animation_at;
use fv_core::motion::keyframes::motion_at;

/// How far above the box the turn handle sits, in screen pixels.
pub const ROTATE_OFFSET: f32 = 26.0;
/// How close (screen pixels) the mouse must be to a handle to grab it.
pub const GRAB_RADIUS: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Move,
    Rotate,
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
}

impl Handle {
    pub fn is_corner(self) -> bool {
        matches!(self, Handle::Nw | Handle::Ne | Handle::Se | Handle::Sw)
    }
}

/// An object on screen: the middle of its full (uncropped) picture, half its size, how it is turned and cropped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub center: Pos2,
    /// Half the width and height of the full picture, in screen pixels.
    pub half: Vec2,
    /// Clockwise, in radians.
    pub rotation: f32,
    pub crop: Crop,
}

fn rotate(v: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

impl Placed {
    /// A point `local` away from the centre (before turning), as a screen position.
    pub fn to_screen(self, local: Vec2) -> Pos2 {
        self.center + rotate(local, self.rotation)
    }

    pub fn to_local(self, p: Pos2) -> Vec2 {
        rotate(p - self.center, -self.rotation)
    }

    /// The part that stays visible after cropping, relative to the centre (before turning).
    pub fn visible_local(&self) -> Rect {
        let w = self.half.x * 2.0;
        let h = self.half.y * 2.0;
        let c = &self.crop;
        Rect::from_min_max(
            pos2(-self.half.x + c.left as f32 * w, -self.half.y + c.top as f32 * h),
            pos2(self.half.x - c.right as f32 * w, self.half.y - c.bottom as f32 * h),
        )
    }

    /// Corners of the visible part on screen: top-left, top-right, bottom-right, bottom-left.
    pub fn corners(&self) -> [Pos2; 4] {
        let r = self.visible_local();
        [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(|p| self.to_screen(p.to_vec2()))
    }

    pub fn contains(&self, p: Pos2) -> bool {
        self.visible_local().contains(self.to_local(p).to_pos2())
    }

    /// Where each handle is.
    pub fn handle_points(&self) -> [(Handle, Pos2); 9] {
        let r = self.visible_local();
        let at = |p: Pos2| self.to_screen(p.to_vec2());
        [
            (Handle::Nw, at(r.left_top())),
            (Handle::N, at(pos2(r.center().x, r.top()))),
            (Handle::Ne, at(r.right_top())),
            (Handle::E, at(pos2(r.right(), r.center().y))),
            (Handle::Se, at(r.right_bottom())),
            (Handle::S, at(pos2(r.center().x, r.bottom()))),
            (Handle::Sw, at(r.left_bottom())),
            (Handle::W, at(pos2(r.left(), r.center().y))),
            (Handle::Rotate, at(pos2(r.center().x, r.top() - ROTATE_OFFSET))),
        ]
    }

    /// The handle under `p`, or `Move` when it is on the object itself.
    pub fn handle_at(&self, p: Pos2, with_sides: bool) -> Option<Handle> {
        let mut best: Option<(Handle, f32)> = None;
        for (handle, at) in self.handle_points() {
            if !with_sides && matches!(handle, Handle::N | Handle::E | Handle::S | Handle::W) {
                continue;
            }
            let d = at.distance(p);
            if d <= GRAB_RADIUS && best.is_none_or(|(_, b)| d < b) {
                best = Some((handle, d));
            }
        }
        best.map(|(h, _)| h).or_else(|| self.contains(p).then_some(Handle::Move))
    }

    /// Half the width and height of the box that just holds the (turned) picture.
    pub fn turned_half(&self) -> Vec2 {
        turned_half(self.half, self.rotation)
    }
}

pub fn turned_half(half: Vec2, rotation: f32) -> Vec2 {
    let (s, c) = (rotation.sin().abs(), rotation.cos().abs());
    vec2(half.x * c + half.y * s, half.x * s + half.y * c)
}

/// Size of the object in canvas pixels (before the keyframe scale), or None when it has no picture.
fn canvas_size_of(project: &Project, clip: &Clip, metrics: &dyn TextMetrics) -> Option<Vec2> {
    let canvas = project.canvas_size();
    let (cw, ch) = (f64::from(canvas.width), f64::from(canvas.height));
    match clip.kind {
        ClipKind::Video => {
            let asset = project.asset(clip.asset_id?).filter(|a| a.kind == AssetKind::Video)?;
            let t = clip.transform.as_ref()?;
            let (aw, ah) = (f64::from(asset.width.max(1)), f64::from(asset.height.max(1)));
            let fit = (cw / aw).min(ch / ah) * t.scale;
            Some(vec2((aw * fit) as f32, (ah * fit) as f32))
        }
        ClipKind::Image | ClipKind::Shape => {
            let o = clip.overlay.as_ref()?;
            let width = o.width * cw;
            Some(vec2(width as f32, (width / o.aspect.max(0.01)) as f32))
        }
        ClipKind::Text => {
            let o = clip.overlay.as_ref()?;
            let (w, h) = metrics.text_size(o.text.as_ref()?, o.width, cw, ch);
            Some(vec2(w as f32, h as f32))
        }
        ClipKind::Audio => None,
    }
}

/// Where the clip's object is on screen when the canvas is drawn in `frame`, `local_time` seconds into the clip.
/// With `animated`, the enter / exit animation is included (for drawing); without, only the settings and keyframes
/// (for handles and clicking).
pub fn placed(project: &Project, clip: &Clip, local_time: f64, frame: Rect, metrics: &dyn TextMetrics, animated: bool) -> Option<Placed> {
    let size = canvas_size_of(project, clip, metrics)?;
    let canvas = project.canvas_size();
    let unit = frame.width() / canvas.width.max(1) as f32;
    let motion = motion_at(clip, local_time);
    let (mut x, mut y, mut scale) = (motion.x as f32, motion.y as f32, motion.scale as f32);
    if animated {
        let anim = match (&clip.transform, &clip.overlay) {
            (Some(t), _) => Some(&t.animation),
            (_, Some(o)) => Some(&o.animation),
            _ => None,
        };
        if let Some(a) = anim {
            let s = animation_at(a, local_time, clip.duration());
            x += s.dx as f32;
            y += s.dy as f32;
            scale *= s.scale as f32;
        }
    }
    Some(Placed {
        center: pos2(frame.left() + x * frame.width(), frame.top() + y * frame.height()),
        half: size * unit * scale / 2.0,
        rotation: (motion.rotation as f32).to_radians(),
        crop: motion.crop,
    })
}

/// Opacity of the clip's object now (settings, keyframes and animation).
pub fn opacity_at(clip: &Clip, local_time: f64) -> f32 {
    let motion = motion_at(clip, local_time);
    let anim = match (&clip.transform, &clip.overlay) {
        (Some(t), _) => animation_at(&t.animation, local_time, clip.duration()).opacity,
        (_, Some(o)) => animation_at(&o.animation, local_time, clip.duration()).opacity,
        _ => 1.0,
    };
    (motion.opacity * anim).clamp(0.0, 1.0) as f32
}

/// Click an object onto the frame along one direction: its centre onto the middle, or its start / end edge onto
/// the frame's edge. Returns the new centre and where the guide line goes (0, 0.5 or 1 of the frame).
pub fn snap_axis(center: f32, half: f32, length: f32, tolerance: f32) -> Option<(f32, f32)> {
    let options = [(length / 2.0, 0.5), (half, 0.0), (length - half, 1.0)];
    let mut best: Option<(f32, f32)> = None;
    let mut best_distance = tolerance;
    for (target, line) in options {
        let distance = (center - target).abs();
        if distance < best_distance {
            best = Some((target, line));
            best_distance = distance;
        }
    }
    best
}

/// Keep a turn continuous: 170 then -170 is a small turn, so it is written 190 (and counting goes on round and round).
pub fn continuous_degrees(raw: f32, last: f32) -> f32 {
    raw + 360.0 * ((last - raw) / 360.0).round()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fv_core::edit::add::{Placement, add_clip_from_asset};
    use fv_core::model::asset::MediaAsset;
    use fv_core::model::style::TextStyle;
    use std::f32::consts::FRAC_PI_2;

    struct Fixed;
    impl TextMetrics for Fixed {
        fn text_size(&self, _: &TextStyle, _: f64, _: f64, _: f64) -> (f64, f64) {
            (400.0, 100.0)
        }
    }

    fn near(a: Pos2, b: Pos2) -> bool {
        a.distance(b) < 1e-3
    }

    fn placed_box(rotation: f32) -> Placed {
        Placed { center: pos2(100.0, 100.0), half: vec2(40.0, 20.0), rotation, crop: Crop::default() }
    }

    #[test]
    fn corners_follow_the_turn() {
        let p = placed_box(0.0);
        assert!(near(p.corners()[0], pos2(60.0, 80.0)));
        assert!(near(p.corners()[2], pos2(140.0, 120.0)));
        // a quarter turn clockwise: the top-left corner moves to the top-right
        let q = placed_box(FRAC_PI_2);
        assert!(near(q.corners()[0], pos2(120.0, 60.0)), "{:?}", q.corners()[0]);
    }

    #[test]
    fn clicking_respects_turning() {
        let q = placed_box(FRAC_PI_2); // 80 wide and 40 tall becomes 40 wide and 80 tall
        assert!(q.contains(pos2(100.0, 135.0)), "inside the turned (tall) box");
        assert!(!q.contains(pos2(145.0, 100.0)), "outside it, though inside the unturned one");
    }

    #[test]
    fn cropping_shrinks_the_clickable_part() {
        let mut p = placed_box(0.0);
        p.crop = Crop { left: 0.5, top: 0.0, right: 0.0, bottom: 0.0 };
        assert!(!p.contains(pos2(70.0, 100.0)));
        assert!(p.contains(pos2(130.0, 100.0)));
        assert!(near(p.corners()[0], pos2(100.0, 80.0)));
    }

    #[test]
    fn handles_win_over_the_body_and_the_turn_handle_is_above() {
        let p = placed_box(0.0);
        assert_eq!(p.handle_at(pos2(141.0, 121.0), true), Some(Handle::Se));
        assert_eq!(p.handle_at(pos2(100.0, 100.0), true), Some(Handle::Move));
        assert_eq!(p.handle_at(pos2(100.0, 80.0 - ROTATE_OFFSET), true), Some(Handle::Rotate));
        assert_eq!(p.handle_at(pos2(300.0, 300.0), true), None);
        assert_eq!(p.handle_at(pos2(140.0, 100.0), true), Some(Handle::E));
        assert_eq!(p.handle_at(pos2(140.0, 100.0), false), Some(Handle::Move), "no side handles for a video: it is body");
    }

    #[test]
    fn turned_box_is_bigger() {
        let h = turned_half(vec2(40.0, 20.0), std::f32::consts::FRAC_PI_4);
        assert!((h.x - 42.43).abs() < 0.01 && (h.y - 42.43).abs() < 0.01);
        assert_eq!(turned_half(vec2(40.0, 20.0), 0.0), vec2(40.0, 20.0));
    }

    #[test]
    fn snapping_picks_the_nearest_line_within_reach() {
        // frame 1000 long, object half 100
        assert_eq!(snap_axis(504.0, 100.0, 1000.0, 8.0), Some((500.0, 0.5)));
        assert_eq!(snap_axis(106.0, 100.0, 1000.0, 8.0), Some((100.0, 0.0)));
        assert_eq!(snap_axis(895.0, 100.0, 1000.0, 8.0), Some((900.0, 1.0)));
        assert_eq!(snap_axis(300.0, 100.0, 1000.0, 8.0), None);
    }

    #[test]
    fn turning_stays_continuous() {
        assert_eq!(continuous_degrees(-170.0, 170.0), 190.0);
        assert_eq!(continuous_degrees(10.0, 5.0), 10.0);
        assert_eq!(continuous_degrees(170.0, -170.0), -190.0);
    }

    fn project_with_video() -> (Project, fv_core::ids::ClipId) {
        let mut p = Project::default();
        let id = p.new_asset_id();
        p.assets.push(MediaAsset { id, kind: AssetKind::Video, has_audio: false, name: "v".into(), path: "C:/v".into(), fps: 25.0, duration: 5.0, width: 1920, height: 1080, size: 1 });
        let clip = add_clip_from_asset(&mut p, id, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap();
        (p, clip)
    }

    #[test]
    fn a_fresh_video_fills_the_frame_and_follows_its_scale() {
        let (mut p, id) = project_with_video();
        let frame = Rect::from_min_size(pos2(50.0, 20.0), vec2(960.0, 540.0)); // canvas 1920x1080 at half size
        let clip = p.clip(id).unwrap().clone();
        let placed1 = placed(&p, &clip, 0.0, frame, &Fixed, false).unwrap();
        assert!(near(placed1.center, frame.center()));
        assert!((placed1.half.x - 480.0).abs() < 0.01 && (placed1.half.y - 270.0).abs() < 0.01);

        p.clip_mut(id).unwrap().transform.as_mut().unwrap().scale = 0.5;
        let clip = p.clip(id).unwrap().clone();
        let smaller = placed(&p, &clip, 0.0, frame, &Fixed, false).unwrap();
        assert!((smaller.half.x - 240.0).abs() < 0.01);
    }

    #[test]
    fn sound_has_no_place_on_the_canvas() {
        let (mut p, id) = project_with_video();
        p.clip_mut(id).unwrap().kind = ClipKind::Audio;
        let clip = p.clip(id).unwrap().clone();
        assert!(placed(&p, &clip, 0.0, Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0)), &Fixed, false).is_none());
    }
}
