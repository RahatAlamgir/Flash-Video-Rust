//! A small label that follows the mouse while a media card is being dragged to the timeline.

use crate::state::AppState;
use crate::theme::colors::*;
use eframe::egui::{self, Color32, Context, CornerRadius, CursorIcon, FontId, Id, LayerId, Order, Rect, Stroke, StrokeKind, vec2};
use fv_core::ids::AssetId;

pub fn show(ctx: &Context, state: &AppState) {
    let Some(id) = egui::DragAndDrop::payload::<AssetId>(ctx) else { return };
    let Some(pos) = ctx.pointer_latest_pos() else { return };
    let Some(asset) = state.editor.project.asset(*id) else { return };

    ctx.set_cursor_icon(CursorIcon::Grabbing);
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("drag-ghost")));
    let galley = painter.layout_no_wrap(asset.name.clone(), FontId::proportional(12.0), TEXT);
    let rect = Rect::from_min_size(pos + vec2(14.0, 14.0), galley.size() + vec2(14.0, 8.0));
    painter.rect_filled(rect, CornerRadius::same(5), BG_3.gamma_multiply(0.95));
    painter.rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0, ACCENT), StrokeKind::Inside);
    painter.galley(rect.min + vec2(7.0, 4.0), galley, Color32::WHITE);
}
