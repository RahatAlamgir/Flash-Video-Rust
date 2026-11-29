//! The controls the Properties blocks are made of. Each one edits the project through the editor, so that
//! dragging a slider is one undo step and a click is one undo step.

use crate::theme::colors::*;
use eframe::egui::{self, Align, ComboBox, DragValue, Layout, Response, RichText, Slider, Ui, vec2};
use fv_core::editor::Editor;
use fv_core::model::project::Project;
use std::ops::RangeInclusive;

pub struct Env<'a> {
    pub editor: &'a mut Editor,
    pub now: f64,
    /// Something in the project was changed this frame.
    pub changed: bool,
}

impl<'a> Env<'a> {
    pub fn new(editor: &'a mut Editor, now: f64) -> Self {
        Self { editor, now, changed: false }
    }

    /// Apply a change made with a control that can be dragged (slider, number box): the whole drag is one step.
    fn after_drag(&mut self, response: &Response, apply: impl FnOnce(&mut Project)) {
        if response.drag_started() {
            self.editor.begin_drag();
        }
        if response.changed() {
            if self.editor.history.in_progress() {
                apply(&mut self.editor.project);
            } else {
                self.editor.edit(self.now, |p, _| apply(p));
            }
            self.changed = true;
        }
        if response.drag_stopped() {
            self.editor.end_drag(self.now);
        }
    }

    /// A change made once (a click): one undo step.
    pub fn once(&mut self, apply: impl FnOnce(&mut Project)) {
        self.editor.edit(self.now, |p, _| apply(p));
        self.changed = true;
    }

    /// A change made while typing: steps close together are merged into one.
    fn typing(&mut self, apply: impl FnOnce(&mut Project)) {
        self.editor.edit_typing(self.now, |p, _| apply(p));
        self.changed = true;
    }

    /// A slider with its name on the left. `percent` shows 0..1 as 0%..100%.
    pub fn slider(&mut self, ui: &mut Ui, label: &str, value: f64, range: RangeInclusive<f64>, percent: bool, apply: impl FnOnce(&mut Project, f64)) {
        self.slider_unit(ui, label, value, range, percent, "", apply);
    }

    /// Same as `slider`, with a unit after the number (for example "x").
    #[allow(clippy::too_many_arguments)]
    pub fn slider_unit(&mut self, ui: &mut Ui, label: &str, value: f64, range: RangeInclusive<f64>, percent: bool, unit: &str, apply: impl FnOnce(&mut Project, f64)) {
        let mut v = value;
        let response = row(ui, label, |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 64.0).max(40.0);
            let mut slider = Slider::new(&mut v, range);
            slider = if percent {
                slider.custom_formatter(|n, _| format!("{:.0}%", n * 100.0)).custom_parser(|s| s.trim().trim_end_matches('%').parse::<f64>().ok().map(|n| n / 100.0))
            } else {
                slider.max_decimals(2).suffix(unit.to_owned())
            };
            ui.add(slider)
        });
        self.after_drag(&response, |p| apply(p, v));
    }

    /// A number box with its name beside it. `scale` converts the stored value for display (100 = shown as percent).
    #[allow(clippy::too_many_arguments)]
    pub fn number(&mut self, ui: &mut Ui, label: &str, value: f64, range: RangeInclusive<f64>, step: f64, scale: f64, suffix: &str, apply: impl FnOnce(&mut Project, f64)) {
        let mut shown = value * scale;
        let response = row(ui, label, |ui| ui.add(DragValue::new(&mut shown).range(range.start() * scale..=range.end() * scale).speed(step).suffix(suffix.to_owned())));
        self.after_drag(&response, |p| apply(p, shown / scale));
    }

    pub fn checkbox(&mut self, ui: &mut Ui, label: &str, value: bool, apply: impl FnOnce(&mut Project, bool)) {
        let mut v = value;
        if ui.checkbox(&mut v, label).changed() {
            self.once(|p| apply(p, v));
        }
    }

    /// A colour as "#rrggbb".
    pub fn color(&mut self, ui: &mut Ui, label: &str, hex: &str, apply: impl FnOnce(&mut Project, String)) {
        let (r, g, b) = fv_render::parse_hex(hex);
        let mut rgb = [r, g, b];
        let changed = row(ui, label, |ui| crate::widgets::color_picker::color_button(ui, label, &mut rgb));
        if changed {
            let text = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
            self.typing(|p| apply(p, text));
        }
    }

    /// A drop-down list of choices; `apply` gets the chosen index.
    pub fn combo(&mut self, ui: &mut Ui, id: &str, label: &str, options: &[String], current: usize, apply: impl FnOnce(&mut Project, usize)) {
        let mut chosen = None;
        row(ui, label, |ui| {
            ComboBox::from_id_salt(id).width(ui.available_width()).selected_text(options.get(current).cloned().unwrap_or_default()).show_ui(ui, |ui| {
                for (i, name) in options.iter().enumerate() {
                    if ui.selectable_label(i == current, name).clicked() {
                        chosen = Some(i);
                    }
                }
            });
        });
        if let Some(i) = chosen.filter(|i| *i != current) {
            self.once(|p| apply(p, i));
        }
    }

    /// A text box of several lines.
    pub fn text_area(&mut self, ui: &mut Ui, text: &str, apply: impl FnOnce(&mut Project, String)) {
        let mut value = text.to_owned();
        let response = ui.add(egui::TextEdit::multiline(&mut value).desired_rows(3).desired_width(f32::INFINITY).hint_text("Type your text"));
        if response.changed() {
            self.typing(|p| apply(p, value));
        }
    }
}

/// A button of a group where one is chosen. Returns true when it was clicked.
pub fn choice(ui: &mut Ui, text: impl Into<egui::WidgetText>, selected: bool, hint: &str) -> bool {
    ui.add(egui::Button::new(text).selected(selected).min_size(vec2(28.0, ROW_HEIGHT))).on_hover_text(hint).clicked()
}

/// Every row of a block has the same height and a name column of the same width, so the controls line up.
pub const ROW_HEIGHT: f32 = 24.0;
pub const LABEL_WIDTH: f32 = 92.0;

/// A name on the left (always the same width) and its control filling the rest of the row.
pub fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(LABEL_WIDTH, ROW_HEIGHT), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_size(vec2(LABEL_WIDTH, ROW_HEIGHT)); // without this the cell shrinks to the text
            ui.add(egui::Label::new(RichText::new(label.trim_end()).color(TEXT_DIM).size(12.0)).truncate());
        });
        add(ui)
    })
    .inner
}

/// A small heading line inside a block.
pub fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(TEXT_FAINT).size(11.0));
}

/// A block of the panel: a title that can be clicked to minimise it (it is remembered).
pub fn card<R>(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui) -> R) {
    egui::Frame::new().fill(BG_2).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::CollapsingHeader::new(RichText::new(title).strong()).id_salt(("card", title)).default_open(true).show(ui, |ui| {
            ui.add_space(2.0);
            body(ui);
        });
    });
    ui.add_space(6.0);
}
