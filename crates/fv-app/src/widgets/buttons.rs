//! The one button style for pop-ups (taken from the colour picker): the main action is blue and bold, every other
//! button is plain, all are the same height, and the row sits at the right with the main action last (rightmost).

use crate::theme::colors::ACCENT_STRONG;
use eframe::egui::{Align, Button, Layout, Response, RichText, Ui, vec2};

const MIN_WIDTH: f32 = 84.0;
const HEIGHT: f32 = 28.0;

/// The main action of a pop-up (OK, Export, Restore...).
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    ui.add(Button::new(RichText::new(text).strong()).fill(ACCENT_STRONG).min_size(vec2(MIN_WIDTH, HEIGHT)))
}

/// Any other button of a pop-up (Cancel, Back...).
pub fn secondary(ui: &mut Ui, text: &str) -> Response {
    ui.add(Button::new(text).min_size(vec2(MIN_WIDTH, HEIGHT)))
}

/// Same as `primary`, but greyed out when `enabled` is false.
pub fn primary_enabled(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    ui.add_enabled(enabled, Button::new(RichText::new(text).strong()).fill(ACCENT_STRONG).min_size(vec2(MIN_WIDTH, HEIGHT)))
}

/// A row of buttons at the right edge. Add them from the right: the main action first, then the others.
pub fn row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(8.0);
    // exactly one button high: a bare right-to-left layout would take all the height the window has left
    ui.allocate_ui_with_layout(vec2(ui.available_width(), HEIGHT), Layout::right_to_left(Align::Center), add).inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, RawInput, Rect, pos2};

    #[test]
    fn a_button_row_is_one_button_high_and_sits_at_the_right_edge() {
        let ctx = Context::default();
        let seen = std::cell::Cell::new((0.0_f32, 0.0_f32, 0.0_f32));
        for t in [0.05, 0.1] {
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 600.0))), time: Some(t), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                let top = ui.cursor().min.y;
                let mut right = 0.0;
                row(ui, |ui| right = primary(ui, "OK").rect.right());
                seen.set((ui.cursor().min.y - top, right, ui.max_rect().right()));
            });
            out.textures_delta.clear();
        }
        let (height, button_right, edge) = seen.get();
        assert!(height < HEIGHT + 14.0, "the row did not grow to fill the window: {height}");
        assert!((edge - button_right).abs() < 20.0, "the main button is at the right edge: {button_right} vs {edge}");
    }
}
