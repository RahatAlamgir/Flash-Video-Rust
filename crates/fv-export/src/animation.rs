//! Entrance and exit animations, written as FFmpeg expressions. Used for text / pictures / shapes and for videos.
//!
//! IMPORTANT: the animation formulas here must match `src/overlay/animation.ts` in the
//! interface, so the exported video moves exactly like the preview.
//!
//! An animation has two halves, "in" (when the object appears) and "out" (when it leaves).
//! Each half has a progress `p` that goes 0 -> 1 during "in" and 1 -> 0 during "out",
//! where p = 1 means "fully shown". Kinds:
//!   fade        opacity follows p
//!   slide-*     opacity follows p, and it travels in from (or out to) that side
//!   zoom        opacity follows p, size grows from 50% to 100%
//!   pop         opacity follows p, size overshoots slightly then settles
//!
//! Opacity uses FFmpeg's `fade` (a straight line in time); movement and size use
//! the same easing as the preview.

use super::graph::num;

/// How far a slide travels, as a fraction of the frame.
const SLIDE_DISTANCE: f64 = 0.25;

/// One object's animation settings and where it sits in time.
pub struct Anim<'a> {
    pub in_kind: &'a str,
    pub in_duration: f64,
    pub out_kind: &'a str,
    pub out_duration: f64,
    /// When it begins in the whole video, and how long it lasts.
    pub start: f64,
    pub duration: f64,
}

impl Anim<'_> {
    pub fn end(&self) -> f64 {
        self.start + self.duration
    }
    pub fn in_on(&self) -> bool {
        is_on(self.in_kind, self.in_duration)
    }
    pub fn out_on(&self) -> bool {
        is_on(self.out_kind, self.out_duration)
    }
    /// The fades, as filters for a stream that has an alpha channel and whose time starts at 0.
    pub fn fade_filters(&self) -> Vec<String> {
        let mut filters = Vec::new();
        if self.in_on() {
            filters.push(format!("fade=t=in:st=0:d={}:alpha=1", num(self.in_duration)));
        }
        if self.out_on() {
            let start = (self.duration - self.out_duration).max(0.0);
            filters.push(format!("fade=t=out:st={}:d={}:alpha=1", num(start), num(self.out_duration)));
        }
        filters
    }

    /// Size changes (zoom, pop) as expressions of `t` = seconds since the object began. Empty if there are none.
    pub fn scale_exprs(&self) -> Vec<String> {
        let mut scales = Vec::new();
        if self.in_on() {
            let p = progress_in("t", "0", self.in_duration);
            scales.push(phase(self.in_kind, &p, 1.0, 1.0).scale);
        }
        if self.out_on() {
            let p = progress_out("t", &num(self.duration), self.out_duration);
            scales.push(phase(self.out_kind, &p, 1.0, 1.0).scale);
        }
        scales.retain(|s| s != "1");
        scales
    }

    /// Slide offsets (in pixels) to add to the object's place, as expressions of `t` = time in the whole video.
    /// Returns the pieces to add to x and to y (each starts with a `+`; empty when there is no slide).
    pub fn offset_exprs(&self, frame_w: f64, frame_h: f64) -> (String, String) {
        let (mut x, mut y) = (String::new(), String::new());
        let mut add = |phase: Phase| {
            if phase.dx != "0" {
                x.push_str(&format!("+{}", phase.dx));
            }
            if phase.dy != "0" {
                y.push_str(&format!("+{}", phase.dy));
            }
        };
        if self.in_on() {
            let p = progress_in("t", &num(self.start), self.in_duration);
            add(phase(self.in_kind, &p, frame_w, frame_h));
        }
        if self.out_on() {
            let p = progress_out("t", &num(self.end()), self.out_duration);
            add(phase(self.out_kind, &p, frame_w, frame_h));
        }
        (x, y)
    }
}

/// What one half of an animation does, written as FFmpeg expressions.
struct Phase {
    dx: String,
    dy: String,
    scale: String,
}

impl Phase {
    fn none() -> Self {
        Phase { dx: "0".into(), dy: "0".into(), scale: "1".into() }
    }
}

/// Ease-out: fast at first, slow at the end. `p` is an FFmpeg expression.
fn ease(p: &str) -> String {
    format!("(1-pow(1-({p}),3))")
}

/// Movement and size for animation `kind` at progress `p` (an FFmpeg expression).
fn phase(kind: &str, p: &str, frame_w: f64, frame_h: f64) -> Phase {
    let away = |distance: f64, sign: &str| format!("({sign}(1-{})*{})", ease(p), num(distance));
    match kind {
        "slide-left" => Phase { dx: away(SLIDE_DISTANCE * frame_w, "-"), ..Phase::none() },
        "slide-right" => Phase { dx: away(SLIDE_DISTANCE * frame_w, ""), ..Phase::none() },
        "slide-up" => Phase { dy: away(SLIDE_DISTANCE * frame_h, "-"), ..Phase::none() },
        "slide-down" => Phase { dy: away(SLIDE_DISTANCE * frame_h, ""), ..Phase::none() },
        "zoom" => Phase { scale: format!("(0.5+0.5*{})", ease(p)), ..Phase::none() },
        "pop" => Phase {
            scale: format!("(1+2.70158*pow(({p})-1,3)+1.70158*pow(({p})-1,2))"),
            ..Phase::none()
        },
        _ => Phase::none(),
    }
}

fn is_on(kind: &str, duration: f64) -> bool {
    kind != "none" && duration > 0.0
}

/// Progress of the "in" half at `time`, for an object that starts at `start`.
fn progress_in(time: &str, start: &str, duration: f64) -> String {
    format!("clip(({time}-{start})/{},0,1)", num(duration))
}

/// Progress of the "out" half at `time`, for an object that ends at `end`.
fn progress_out(time: &str, end: &str, duration: f64) -> String {
    format!("clip(({end}-{time})/{},0,1)", num(duration))
}
