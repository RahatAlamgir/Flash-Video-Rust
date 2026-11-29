//! The eyedropper: take a colour from anywhere inside the program window.
//!
//! How it works: `start` asks for a screenshot of the window. When it arrives, the whole window is covered by an
//! invisible layer that shows the mouse pointer as a cross with a small magnifier. A click gives the colour under the
//! pointer back to whoever started it (`take_result`); Esc cancels.

use eframe::egui::{Align2, Area, Color32, Context, CursorIcon, FontId, Id, Key, Order, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use eframe::egui::ColorImage;
use std::sync::{Arc, Mutex};

const SESSION: &str = "flash-video-eyedropper-session";
/// Pixels shown on each side of the pointer in the magnifier.
const REACH: i32 = 5;
const CELL: f32 = 11.0;

type Slot = Arc<Mutex<Option<Arc<ColorImage>>>>;

#[derive(Clone)]
struct Session {
    owner: Id,
    /// Filled by the window system when the screenshot is ready.
    slot: Slot,
    image: Option<Arc<ColorImage>>,
}

impl Default for Session {
    fn default() -> Self {
        Self { owner: Id::NULL, slot: Arc::default(), image: None }
    }
}

fn session_id() -> Id {
    Id::unique(SESSION)
}

fn result_id(owner: Id) -> Id {
    owner.with("eyedropper-result")
}

/// Start picking for `owner` (any id the caller will use again to collect the result).
pub fn start(ctx: &Context, owner: Id) {
    let slot: Slot = Arc::default();
    ctx.data_mut(|d| d.insert_temp(session_id(), Session { owner, slot: slot.clone(), image: None }));
    let waker = ctx.clone();
    ctx.request_screenshot(move |image| {
        *slot.lock().unwrap() = Some(image);
        waker.request_repaint();
    });
    ctx.request_repaint();
}

/// True while `owner` is picking.
pub fn is_active(ctx: &Context, owner: Id) -> bool {
    ctx.data(|d| d.get_temp::<Session>(session_id())).is_some_and(|s| s.owner == owner)
}

/// The colour the user clicked, once (None when nothing was picked since the last call).
pub fn take_result(ctx: &Context, owner: Id) -> Option<[u8; 3]> {
    ctx.data_mut(|d| {
        let value = d.get_temp::<[u8; 3]>(result_id(owner));
        d.remove_temp::<[u8; 3]>(result_id(owner));
        value
    })
}

/// The colour of the pixel under `point` (in points), or None when it is outside the picture.
pub fn pixel_at(image: &ColorImage, point: eframe::egui::Pos2, pixels_per_point: f32) -> Option<[u8; 3]> {
    let (x, y) = ((point.x * pixels_per_point).floor() as i64, (point.y * pixels_per_point).floor() as i64);
    let [w, h] = image.size;
    if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
        return None;
    }
    let c = image.pixels[y as usize * w + x as usize];
    Some([c.r(), c.g(), c.b()])
}

/// Call once per frame, after everything else is drawn.
pub fn update(ctx: &Context) {
    let Some(mut session) = ctx.data(|d| d.get_temp::<Session>(session_id())) else { return };
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        ctx.data_mut(|d| d.remove_temp::<Session>(session_id()));
        return;
    }
    if session.image.is_none() {
        session.image = session.slot.lock().unwrap().clone();
        if session.image.is_none() {
            ctx.request_repaint();
            return;
        }
        ctx.data_mut(|d| d.insert_temp(session_id(), session.clone()));
    }
    let Some(image) = session.image.clone() else { return };

    let screen = ctx.content_rect();
    let ppp = ctx.pixels_per_point();
    let mut picked = None;
    Area::new(Id::unique("flash-video-eyedropper-layer")).order(Order::Debug).fixed_pos(screen.min).show(ctx, |ui| {
        let response = ui.allocate_rect(screen, Sense::click());
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        let Some(pointer) = ui.ctx().pointer_hover_pos() else { return };
        if let Some(rgb) = pixel_at(&image, pointer, ppp) {
            loupe(ui.painter(), &image, pointer, ppp, screen, rgb);
            if response.clicked() {
                picked = Some(rgb);
            }
        }
        ui.ctx().request_repaint();
    });
    if let Some(rgb) = picked {
        ctx.data_mut(|d| {
            d.insert_temp(result_id(session.owner), rgb);
            d.remove_temp::<Session>(session_id());
        });
        ctx.request_repaint();
    }
}

/// A small magnifier next to the pointer: the pixels around it, large, and the colour as text.
fn loupe(painter: &eframe::egui::Painter, image: &ColorImage, pointer: eframe::egui::Pos2, ppp: f32, screen: Rect, centre: [u8; 3]) {
    let side = CELL * (REACH * 2 + 1) as f32;
    let mut origin = pointer + vec2(22.0, 22.0);
    if origin.x + side > screen.right() {
        origin.x = pointer.x - 22.0 - side;
    }
    if origin.y + side + 22.0 > screen.bottom() {
        origin.y = pointer.y - 22.0 - side - 22.0;
    }
    let outer = Rect::from_min_size(origin, vec2(side, side + 22.0));
    painter.rect_filled(outer.expand(3.0), 4.0, Color32::from_black_alpha(220));
    let (px, py) = ((pointer.x * ppp).floor() as i64, (pointer.y * ppp).floor() as i64);
    let [w, h] = image.size;
    for dy in -REACH..=REACH {
        for dx in -REACH..=REACH {
            let (x, y) = (px + dx as i64, py + dy as i64);
            let color = if x >= 0 && y >= 0 && x < w as i64 && y < h as i64 { image.pixels[y as usize * w + x as usize] } else { Color32::BLACK };
            let cell = Rect::from_min_size(origin + vec2((dx + REACH) as f32 * CELL, (dy + REACH) as f32 * CELL), vec2(CELL, CELL));
            painter.rect_filled(cell, 0.0, color);
        }
    }
    let middle = Rect::from_min_size(origin + vec2(REACH as f32 * CELL, REACH as f32 * CELL), vec2(CELL, CELL));
    painter.rect_stroke(middle, 0.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Outside);
    painter.rect_stroke(middle.expand(1.5), 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Outside);
    painter.text(pos2(outer.center().x, outer.bottom() - 11.0), Align2::CENTER_CENTER, format!("#{:02x}{:02x}{:02x}", centre[0], centre[1], centre[2]), FontId::monospace(12.0), Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, Modifiers, PointerButton, RawInput, pos2};

    fn frame(ctx: &Context, time: f64, events: Vec<Event>) {
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0))), events, time: Some(time), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| update(ui.ctx()));
        out.textures_delta.clear();
    }

    fn click(ctx: &Context, time: &mut f64, at: eframe::egui::Pos2) {
        for events in [
            vec![Event::PointerMoved(at)],
            vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
            vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }],
            vec![],
        ] {
            *time += 0.05;
            frame(ctx, *time, events);
        }
    }

    /// A fake screenshot: left half red, right half blue.
    fn screenshot() -> Arc<ColorImage> {
        let mut image = ColorImage::filled([200, 100], Color32::from_rgb(255, 0, 0));
        for y in 0..100 {
            for x in 100..200 {
                image.pixels[y * 200 + x] = Color32::from_rgb(0, 0, 255);
            }
        }
        Arc::new(image)
    }

    #[test]
    fn a_pixel_is_found_by_its_position_and_outside_gives_nothing() {
        let image = screenshot();
        assert_eq!(pixel_at(&image, pos2(10.0, 10.0), 1.0), Some([255, 0, 0]));
        assert_eq!(pixel_at(&image, pos2(150.0, 10.0), 1.0), Some([0, 0, 255]));
        assert_eq!(pixel_at(&image, pos2(60.0, 10.0), 2.0), Some([0, 0, 255]), "at 2 pixels per point, point 60 is pixel 120");
        assert_eq!(pixel_at(&image, pos2(-1.0, 10.0), 1.0), None);
        assert_eq!(pixel_at(&image, pos2(10.0, 100.0), 1.0), None);
    }

    #[test]
    fn clicking_after_the_screenshot_arrives_gives_that_colour_once() {
        let ctx = Context::default();
        let owner = Id::unique("test-owner");
        let mut time = 0.0;
        start(&ctx, owner);
        assert!(is_active(&ctx, owner));

        // before the screenshot arrives a click picks nothing
        click(&ctx, &mut time, pos2(150.0, 50.0));
        assert_eq!(take_result(&ctx, owner), None);
        assert!(is_active(&ctx, owner), "still waiting");

        let session = ctx.data(|d| d.get_temp::<Session>(session_id())).unwrap();
        *session.slot.lock().unwrap() = Some(screenshot());
        frame(&ctx, 1.0, vec![]);
        time = 1.0;
        click(&ctx, &mut time, pos2(150.0, 50.0));
        assert_eq!(take_result(&ctx, owner), Some([0, 0, 255]));
        assert_eq!(take_result(&ctx, owner), None, "given only once");
        assert!(!is_active(&ctx, owner), "picking is over after one click");
    }

    #[test]
    fn escape_cancels() {
        let ctx = Context::default();
        let owner = Id::unique("test-owner-2");
        start(&ctx, owner);
        let escape = Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        frame(&ctx, 0.1, vec![escape]);
        assert!(!is_active(&ctx, owner));
        assert_eq!(take_result(&ctx, owner), None);
    }
}
