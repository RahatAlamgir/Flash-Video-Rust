//! Short messages that appear in a corner and fade away.

use crate::theme::colors::*;
use eframe::egui::{self, Align2, Area, Color32, Context, Frame, Id, Order, RichText, Stroke, vec2};

const LIFETIME_SECONDS: f64 = 5.0;

struct Toast {
    text: String,
    is_error: bool,
    born: f64,
}

#[derive(Default)]
pub struct Toasts {
    list: Vec<Toast>,
    /// Messages added before we know the time; stamped on the next `show`.
    waiting: Vec<(String, bool)>,
}

impl Toasts {
    pub fn info(&mut self, text: impl Into<String>) {
        self.waiting.push((text.into(), false));
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.waiting.push((text.into(), true));
    }

    /// The newest message (for tests).
    #[cfg(test)]
    pub fn latest(&self) -> Option<&str> {
        self.waiting.last().map(|(t, _)| t.as_str()).or_else(|| self.list.last().map(|t| t.text.as_str()))
    }

    /// Draw the messages in the bottom-right corner.
    pub fn show(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        for (text, is_error) in self.waiting.drain(..) {
            self.list.push(Toast { text, is_error, born: now });
        }
        self.list.retain(|t| now - t.born < LIFETIME_SECONDS);
        if self.list.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        Area::new(Id::unique("toasts")).order(Order::Foreground).anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, -16.0)).show(ctx, |ui| {
            ui.set_max_width(380.0);
            for toast in &self.list {
                let fade = ((LIFETIME_SECONDS - (now - toast.born)) / 0.5).clamp(0.0, 1.0) as f32;
                let border = if toast.is_error { DANGER } else { BORDER };
                Frame::new()
                    .fill(BG_3.gamma_multiply(fade))
                    .stroke(Stroke::new(1.0, border.gamma_multiply(fade)))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        let color = if toast.is_error { Color32::from_rgb(255, 160, 168) } else { TEXT };
                        ui.label(RichText::new(&toast.text).color(color.gamma_multiply(fade)));
                    });
                ui.add_space(6.0);
            }
        });
    }
}
