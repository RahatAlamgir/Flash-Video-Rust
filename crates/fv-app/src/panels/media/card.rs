//! The cards: one grid view and one list view. Both draw the same pieces and report what the user clicked.

use super::{CardAction, thumb};
use crate::format::{format_size, format_time};
use crate::state::AppState;
use crate::theme::colors::*;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, text::LayoutJob, vec2,
};
use fv_core::model::asset::{AssetKind, MediaAsset};

const NAME_HEIGHT: f32 = 40.0;
const LIST_ROW_HEIGHT: f32 = 48.0;
const GAP: f32 = 8.0;

/// "1:05" for videos and sounds, "Picture" for pictures.
fn length_text(asset: &MediaAsset) -> String {
    if asset.kind == AssetKind::Image { "Picture".into() } else { format_time(asset.duration) }
}

fn details_text(asset: &MediaAsset) -> String {
    let mut parts = vec![length_text(asset)];
    if asset.width > 0 {
        parts.push(format!("{}x{}", asset.width, asset.height));
    }
    if asset.fps > 0.0 {
        parts.push(format!("{:.0} fps", asset.fps));
    }
    parts.push(format_size(asset.size));
    parts.join("  |  ")
}

/// One line of text that ends with "..." when it doesn't fit.
fn one_line(ui: &Ui, text: &str, width: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    rows(ui, text, width, color, 1)
}

/// Up to `rows` lines of text; the last one ends with "..." when it still doesn't fit.
fn rows(ui: &Ui, text: &str, width: f32, color: Color32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::simple(text.to_owned(), FontId::proportional(12.0), color, width);
    job.wrap.max_width = width;
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

fn menu(response: &Response, asset: &MediaAsset, actions: &mut Vec<CardAction>) {
    response.context_menu(|ui| {
        if ui.button("Add to timeline").clicked() {
            actions.push(CardAction::AddToTimeline(asset.id));
            ui.close();
        }
        if ui.button("Remove from library").clicked() {
            actions.push(CardAction::Remove(asset.id));
            ui.close();
        }
    });
}

/// Clicks on the card itself and the small "x" that shows on hover.
fn interact(ui: &mut Ui, rect: Rect, asset: &MediaAsset, selected: bool, actions: &mut Vec<CardAction>) -> Response {
    let id = Id::unique(("media-card", asset.id.0));
    let response = ui.interact(rect, id, Sense::click_and_drag());
    if response.drag_started() {
        // carried to the timeline, which adds it where it is dropped
        response.dnd_set_drag_payload(asset.id);
    }
    if response.clicked() {
        actions.push(CardAction::Select(asset.id));
    }
    if response.double_clicked() {
        actions.push(CardAction::AddToTimeline(asset.id));
    }
    if response.hovered() || selected {
        let x_rect = Rect::from_min_size(rect.right_top() + vec2(-22.0, 4.0), vec2(18.0, 18.0));
        let x = ui.interact(x_rect, id.with("remove"), Sense::click());
        let painter = ui.painter();
        painter.rect_filled(x_rect, CornerRadius::same(4), if x.hovered() { DANGER } else { BG_0.gamma_multiply(0.8) });
        painter.text(x_rect.center(), Align2::CENTER_CENTER, "x", FontId::proportional(12.0), TEXT);
        if x.clicked() {
            actions.push(CardAction::Remove(asset.id));
        }
        x.on_hover_text("Remove from the library");
    }
    menu(&response, asset, actions);
    response.on_hover_text(format!("{}\n{}", asset.name, details_text(asset)))
}

pub fn grid(ui: &mut Ui, state: &AppState, actions: &mut Vec<CardAction>) {
    let size = state.media_view.size;
    let thumb_h = (size * 9.0 / 16.0).round();
    let card = vec2(size, thumb_h + NAME_HEIGHT);
    let columns = (((ui.available_width() + GAP) / (size + GAP)).floor() as usize).max(1);
    let selected = state.editor.selected_asset;

    egui::Grid::new("media-grid").spacing([GAP, GAP]).show(ui, |ui| {
        for (i, asset) in state.editor.project.assets.iter().enumerate() {
            let (rect, _) = ui.allocate_exact_size(card, Sense::hover());
            let is_selected = selected == Some(asset.id);
            let painter = ui.painter();
            let picture = Rect::from_min_size(rect.min, vec2(size, thumb_h));
            thumb::paint(painter, picture, asset, state.media.get(asset.id));

            // length badge
            let badge = one_line(ui, &length_text(asset), size, TEXT);
            let badge_rect = Rect::from_min_size(
                picture.right_bottom() - vec2(badge.size().x + 10.0, badge.size().y + 6.0),
                badge.size() + vec2(8.0, 2.0),
            );
            ui.painter().rect_filled(badge_rect, CornerRadius::same(3), Color32::from_black_alpha(170));
            ui.painter().galley(badge_rect.min + vec2(4.0, 1.0), badge, TEXT);

            let name = rows(ui, &asset.name, size, if is_selected { TEXT } else { TEXT_DIM }, 2); // two lines, so long names are cut less
            ui.painter().galley(rect.min + vec2(0.0, thumb_h + 4.0), name, TEXT_DIM);

            if is_selected {
                ui.painter().rect_stroke(picture, CornerRadius::same(4), Stroke::new(2.0, ACCENT), StrokeKind::Inside); // inside the picture, so the scroll area never clips the top line
            }
            interact(ui, rect, asset, is_selected, actions);
            if (i + 1) % columns == 0 {
                ui.end_row();
            }
        }
    });
}

pub fn list(ui: &mut Ui, state: &AppState, actions: &mut Vec<CardAction>) {
    let selected = state.editor.selected_asset;
    for asset in &state.editor.project.assets {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), LIST_ROW_HEIGHT), Sense::hover());
        let is_selected = selected == Some(asset.id);
        let painter = ui.painter();
        if is_selected {
            painter.rect_filled(rect, CornerRadius::same(6), ACCENT_STRONG.gamma_multiply(0.35));
        }
        let picture = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(64.0, 36.0));
        thumb::paint(painter, picture, asset, state.media.get(asset.id));

        let text_x = picture.right() + 10.0;
        let width = (rect.right() - text_x - 28.0).max(20.0);
        let name = one_line(ui, &asset.name, width, TEXT);
        let details = one_line(ui, &details_text(asset), width, TEXT_FAINT);
        ui.painter().galley(pos(text_x, rect.top() + 8.0), name, TEXT);
        ui.painter().galley(pos(text_x, rect.top() + 26.0), details, TEXT_FAINT);

        interact(ui, rect, asset, is_selected, actions);
    }
}

fn pos(x: f32, y: f32) -> egui::Pos2 {
    egui::pos2(x, y)
}
