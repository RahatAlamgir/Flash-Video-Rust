//! The Canvas size window (opened from the top bar or by clicking the size label under the canvas). It can be dragged
//! anywhere. Preset cards show the shape of each size; below them are an exact width and height and "follow the
//! first video".

use crate::state::AppState;
use crate::theme::colors::*;
use crate::widgets::popup;
use eframe::egui::{self, Align2, Context, DragValue, FontId, RichText, Sense, Stroke, StrokeKind, Ui, vec2};
use fv_core::edit::tracks_canvas::{set_canvas_size, use_automatic_canvas};
use fv_core::model::canvas::{CANVAS_PRESETS, MAX_CANVAS, MIN_CANVAS, describe_aspect};

/// "1920 x 1080 | 16:9" and whether it follows the first video.
pub fn label(state: &AppState) -> String {
    let c = state.editor.project.canvas_size();
    let auto = if state.editor.project.canvas.is_none() { " | auto" } else { "" };
    format!("{} x {} | {}{auto}", c.width, c.height, describe_aspect(c.width, c.height))
}

/// Show the window while it is open.
pub fn window(ctx: &Context, state: &mut AppState, now: f64) {
    // what the canvas was when the window opened, so Cancel can put it back
    let key = egui::Id::NULL.with("canvas-original");
    if !state.preview.canvas_menu_open {
        ctx.data_mut(|d| d.remove_temp::<Option<(u32, u32)>>(key));
        return;
    }
    let original: Option<Option<(u32, u32)>> = ctx.data(|d| d.get_temp(key));
    let original = original.unwrap_or_else(|| {
        let o = state.editor.project.canvas.as_ref().map(|c| (c.width, c.height));
        ctx.data_mut(|d| d.insert_temp(key, o));
        o
    });
    if crate::widgets::exclusive::yields(ctx, crate::widgets::exclusive::CANVAS) {
        // something else opened: same as Cancel
        state.editor.edit(now, |p, _| match original {
            Some((w, h)) => set_canvas_size(p, w, h),
            None => use_automatic_canvas(p),
        });
        state.preview.canvas_menu_open = false;
        return;
    }
    let mut finished = None; // Some(true) = OK, Some(false) = Cancel
    popup::movable(ctx, "Canvas size").show(ctx, |ui| {
        content(ui, state, now);
        crate::widgets::buttons::row(ui, |ui| {
            if crate::widgets::buttons::primary(ui, "OK").clicked() {
                finished = Some(true);
            }
            if crate::widgets::buttons::secondary(ui, "Cancel").clicked() {
                finished = Some(false);
            }
        });
    });
    if let Some(ok) = finished {
        if !ok {
            state.editor.edit(now, |p, _| match original {
                Some((w, h)) => set_canvas_size(p, w, h),
                None => use_automatic_canvas(p),
            });
        }
        state.preview.canvas_menu_open = false;
        ctx.data_mut(|d| d.remove_temp::<Option<(u32, u32)>>(key));
    }
}

pub fn content(ui: &mut Ui, state: &mut AppState, now: f64) {
    ui.set_width(300.0);
    let current = state.editor.project.canvas_size();
    let automatic = state.editor.project.canvas.is_none();

    ui.label(RichText::new("Presets").color(TEXT_DIM).size(11.0));
    ui.add_space(2.0);
    egui::Grid::new("canvas_presets").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
        for (i, (name, w, h)) in CANVAS_PRESETS.into_iter().enumerate() {
            let active = !automatic && current.width == w && current.height == h;
            if preset_card(ui, name, w, h, active).clicked() {
                state.editor.edit(now, |p, _| set_canvas_size(p, w, h));
            }
            if i % 2 == 1 {
                ui.end_row();
            }
        }
    });

    ui.add_space(8.0);
    ui.label(RichText::new("Custom size").color(TEXT_DIM).size(11.0));
    ui.horizontal(|ui| {
        let (mut w, mut h) = (current.width, current.height);
        let cw = ui.add(DragValue::new(&mut w).range(MIN_CANVAS..=MAX_CANVAS).speed(2.0).suffix(" px")).changed();
        ui.label("×");
        let ch = ui.add(DragValue::new(&mut h).range(MIN_CANVAS..=MAX_CANVAS).speed(2.0).suffix(" px")).changed();
        if cw || ch {
            state.editor.edit_typing(now, |p, _| set_canvas_size(p, w, h));
        }
        ui.label(RichText::new(describe_aspect(current.width, current.height)).color(TEXT_DIM));
    });

    ui.add_space(6.0);
    if ui.add(egui::Button::new("Follow the first video").selected(automatic)).on_hover_text("The canvas takes the size of the first video on the timeline").clicked() {
        state.editor.edit(now, |p, _| use_automatic_canvas(p));
    }
    ui.label(RichText::new("You can also drag the handles on the edge of the preview. Hold Shift to keep the shape.").color(TEXT_FAINT).size(11.0));
}

/// One preset: a little picture of its shape, its name, its size and ratio.
fn preset_card(ui: &mut Ui, name: &str, w: u32, h: u32, active: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(146.0, 50.0), Sense::click());
    let painter = ui.painter();
    let fill = if active {
        ACCENT_STRONG.gamma_multiply(0.45)
    } else if response.hovered() {
        BG_3
    } else {
        BG_2
    };
    painter.rect(rect, 6.0, fill, Stroke::new(1.0, if active { ACCENT } else { BORDER }), StrokeKind::Inside);

    // the shape, scaled into a 30 x 30 box
    let longest = w.max(h) as f32;
    let shape = vec2(30.0 * w as f32 / longest, 30.0 * h as f32 / longest);
    let shape_rect = egui::Rect::from_center_size(egui::pos2(rect.left() + 24.0, rect.center().y), shape);
    painter.rect(shape_rect, 2.0, BG_0, Stroke::new(1.5, if active { ACCENT } else { TEXT_DIM }), StrokeKind::Inside);

    let x = rect.left() + 48.0;
    painter.text(egui::pos2(x, rect.top() + 9.0), Align2::LEFT_TOP, name, FontId::proportional(13.0), TEXT);
    painter.text(egui::pos2(x, rect.top() + 28.0), Align2::LEFT_TOP, format!("{w}×{h}  {}", describe_aspect(w, h)), FontId::proportional(10.5), TEXT_DIM);
    response
}
