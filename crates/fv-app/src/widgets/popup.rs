//! Every pop-up window starts in the middle of the screen and can be moved by dragging it.

use eframe::egui::{Align2, Context, Window};

/// A window that opens in the middle and can be dragged anywhere (and stays where the user put it).
pub fn movable(ctx: &Context, title: &str) -> Window<'static> {
    Window::new(title.to_owned()).collapsible(false).resizable(false).movable(true).pivot(Align2::CENTER_CENTER).default_pos(ctx.content_rect().center())
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, Modifiers, PointerButton, RawInput, Rect, pos2, vec2};

    #[test]
    fn a_popup_opens_in_the_middle_and_follows_a_drag_of_its_title() {
        let ctx = Context::default();
        let mut time = 0.0;
        let where_is_it = std::cell::Cell::new(Rect::NOTHING);
        let mut run = |events: Vec<Event>| {
            time += 0.05;
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 600.0))), events, time: Some(time), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                let ctx = ui.ctx().clone();
                if let Some(r) = movable(&ctx, "Test").show(&ctx, |ui| ui.label("hello")) {
                    where_is_it.set(r.response.rect);
                }
            });
            out.textures_delta.clear();
        };
        run(vec![]);
        run(vec![]);
        let start = where_is_it.get();
        assert!((start.center().x - 500.0).abs() < 2.0 && (start.center().y - 300.0).abs() < 2.0, "opens in the middle: {start:?}");

        let grab = pos2(start.center().x, start.top() + 8.0); // the title bar
        run(vec![Event::PointerMoved(grab)]);
        run(vec![Event::PointerButton { pos: grab, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
        run(vec![Event::PointerMoved(grab + vec2(150.0, 90.0))]);
        run(vec![Event::PointerButton { pos: grab + vec2(150.0, 90.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
        run(vec![]);
        let moved = where_is_it.get();
        assert!((moved.min.x - start.min.x - 150.0).abs() < 3.0 && (moved.min.y - start.min.y - 90.0).abs() < 3.0, "moved by the drag: {start:?} -> {moved:?}");
    }
}
