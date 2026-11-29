//! The colour picker: a small swatch that opens a window you can move. The window has a square for saturation and
//! brightness with a hue bar beside it, the new colour next to the current one, the colour as `#rrggbb` and as
//! red / green / blue numbers, an eyedropper (takes a colour from anywhere in the program window), the colours used
//! recently, the colours the user saved, ready-made colours and OK / Cancel. The colour changes on the page while you
//! pick (so you see the result); Cancel puts the old colour back.

use super::buttons;
use super::exclusive;
use super::eyedropper;
use super::icons::{Icon, icon_button_sized};
use super::popup;
use super::swatches::{self, Swatches};
use crate::theme::colors::*;
use eframe::egui::ecolor::Hsva;
use eframe::egui::{self, Align, Align2, Button, Color32, DragValue, Id, Layout, Mesh, Rect, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, pos2, vec2};

/// Ready-made colours.
pub const PRESETS: [&str; 16] = [
    "#000000", "#3a3a3a", "#808080", "#c0c0c0", "#ffffff", "#ff3b30", "#ff8a00", "#ffd60a", "#34c759", "#00c7a8", "#30b0c7", "#0a84ff", "#5e5ce6", "#bf5af2", "#ff375f", "#a2845e",
];

const SQUARE: egui::Vec2 = vec2(176.0, 184.0);
const HUE_WIDTH: f32 = 16.0;
const SIDE_WIDTH: f32 = 128.0;

#[derive(Clone, Default)]
struct State {
    open: bool,
    hsva: Hsva,
    original: [u8; 3],
    hex: String,
}

/// What the user did in the window this frame.
#[derive(Default)]
struct Outcome {
    changed: bool,
    ok: bool,
    cancel: bool,
}

pub fn to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

pub fn from_hex(text: &str) -> Option<[u8; 3]> {
    let t = text.trim().trim_start_matches('#');
    if t.len() != 6 || !t.is_ascii() {
        return None;
    }
    let n = u32::from_str_radix(t, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

fn hsva_of(rgb: [u8; 3]) -> Hsva {
    Hsva::from_srgba_unmultiplied([rgb[0], rgb[1], rgb[2], 255])
}

fn color_of(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

fn palette_id() -> Id {
    Id::unique("flash-video-swatches")
}

/// The remembered colours (read from disk the first time).
fn palette(ctx: &egui::Context) -> Swatches {
    if let Some(found) = ctx.data(|d| d.get_temp::<Swatches>(palette_id())) {
        return found;
    }
    let loaded = if cfg!(test) { Swatches::default() } else { swatches::load(&swatches::file()) };
    ctx.data_mut(|d| d.insert_temp(palette_id(), loaded.clone()));
    loaded
}

fn set_palette(ctx: &egui::Context, value: Swatches) {
    if !cfg!(test) {
        swatches::store(&swatches::file(), &value);
    }
    ctx.data_mut(|d| d.insert_temp(palette_id(), value));
}

/// A colour swatch (with its hex text). Clicking it opens the picker window. Returns true when `rgb` changed.
pub fn color_button(ui: &mut Ui, label: &str, rgb: &mut [u8; 3]) -> bool {
    let id = ui.scope_id().with(("color-picker", label));
    let ctx = ui.ctx().clone();
    let mut state: State = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let mut changed = false;

    if let Some(picked) = eyedropper::take_result(&ctx, id) {
        *rgb = picked;
        state.hsva = hsva_of(picked);
        changed = true;
    }

    let swatch = ui
        .horizontal(|ui| {
            let (rect, response) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
            ui.painter().rect(rect, 4.0, color_of(*rgb), Stroke::new(1.0, if state.open { ACCENT } else { BORDER }), StrokeKind::Inside);
            ui.label(RichText::new(to_hex(*rgb)).monospace().color(TEXT_DIM).size(11.0));
            response
        })
        .inner;
    let swatch = swatch.on_hover_text("Choose a colour");
    if swatch.clicked() {
        state.open = !state.open;
        if state.open {
            state.hsva = hsva_of(*rgb);
            state.original = *rgb;
            state.hex = to_hex(*rgb);
            exclusive::claim(&ctx, id.value());
        }
    }

    if state.open && exclusive::yields(&ctx, id.value()) {
        // something else opened: same as Cancel
        if *rgb != state.original {
            *rgb = state.original;
            changed = true;
        }
        state.open = false;
    }

    if state.open {
        popup::movable(&ctx, label).id(id.with("window")).pivot(Align2::RIGHT_TOP).default_pos(swatch.rect.left_top() - vec2(12.0, 0.0)).show(&ctx, |ui| {
            let outcome = content(ui, id, &mut state, rgb);
            changed |= outcome.changed;
            if outcome.ok {
                let mut p = palette(ui.ctx());
                p.used(*rgb);
                set_palette(ui.ctx(), p);
                state.open = false;
            }
            if outcome.cancel {
                if *rgb != state.original {
                    *rgb = state.original;
                    changed = true;
                }
                state.open = false;
            }
        });
    }
    ctx.data_mut(|d| d.insert_temp(id, state));
    changed
}

/// What is inside the window.
fn content(ui: &mut Ui, id: Id, state: &mut State, rgb: &mut [u8; 3]) -> Outcome {
    let mut out = Outcome::default();
    // the colour was changed from outside (undo, another clip): follow it, keeping the hue when grey or black
    if state.hsva.to_srgb() != *rgb {
        state.hsva = hsva_of(*rgb);
    }

    ui.horizontal_top(|ui| {
        // saturation (left to right) and brightness (bottom to top)
        let (square, response) = ui.allocate_exact_size(SQUARE, Sense::click_and_drag());
        paint_square(ui, square, state.hsva.h);
        if (response.dragged() || response.clicked())
            && let Some(p) = response.interact_pointer_pos()
        {
            state.hsva.s = ((p.x - square.left()) / square.width()).clamp(0.0, 1.0);
            state.hsva.v = (1.0 - (p.y - square.top()) / square.height()).clamp(0.0, 1.0);
            out.changed = true;
        }
        let dot = pos2(square.left() + state.hsva.s * square.width(), square.top() + (1.0 - state.hsva.v) * square.height());
        ui.painter().circle_stroke(dot, 6.0, Stroke::new(2.0, Color32::WHITE));
        ui.painter().circle_stroke(dot, 7.5, Stroke::new(1.0, Color32::BLACK));

        // hue, red at the top
        let (bar, response) = ui.allocate_exact_size(vec2(HUE_WIDTH, SQUARE.y), Sense::click_and_drag());
        paint_hue_bar(ui, bar);
        if (response.dragged() || response.clicked())
            && let Some(p) = response.interact_pointer_pos()
        {
            state.hsva.h = ((p.y - bar.top()) / bar.height()).clamp(0.0, 1.0);
            out.changed = true;
        }
        let y = bar.top() + state.hsva.h * bar.height();
        ui.painter().rect_stroke(Rect::from_center_size(pos2(bar.center().x, y), vec2(HUE_WIDTH + 4.0, 6.0)), 2.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Outside);

        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.set_width(SIDE_WIDTH);
            side(ui, id, state, &mut out);
        });
    });

    ui.add_space(8.0);
    swatch_rows(ui, state, &mut out);

    buttons::row(ui, |ui| {
        out.ok = buttons::primary(ui, "OK").clicked();
        out.cancel = buttons::secondary(ui, "Cancel").clicked();
    });

    if out.changed {
        *rgb = state.hsva.to_srgb();
        state.hex = to_hex(*rgb);
    }
    out
}

/// The column to the right of the square: new / current, hex, R G B and the eyedropper.
fn side(ui: &mut Ui, id: Id, state: &mut State, out: &mut Outcome) {
    ui.label(RichText::new("New / Current").color(TEXT_DIM).size(11.0));
    let (rect, response) = ui.allocate_exact_size(vec2(SIDE_WIDTH, 44.0), Sense::click());
    let new = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.center().y));
    let current = Rect::from_min_max(pos2(rect.min.x, rect.center().y), rect.max);
    ui.painter().rect_filled(new, egui::CornerRadius { nw: 4, ne: 4, ..Default::default() }, color_of(state.hsva.to_srgb()));
    ui.painter().rect_filled(current, egui::CornerRadius { sw: 4, se: 4, ..Default::default() }, color_of(state.original));
    ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
    if response.on_hover_text("Top: the new colour. Bottom: the colour you started with (click to go back to it).").clicked() {
        state.hsva = hsva_of(state.original);
        out.changed = true;
    }
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        ui.add_sized([34.0, 22.0], egui::Label::new(RichText::new("Hex").color(TEXT_DIM).size(12.0)));
        let response = ui.add_sized([86.0, 22.0], TextEdit::singleline(&mut state.hex).font(egui::TextStyle::Monospace));
        if response.changed() {
            if let Some(value) = from_hex(&state.hex) {
                state.hsva = hsva_of(value);
                out.changed = true;
            }
        } else if !response.has_focus() {
            state.hex = to_hex(state.hsva.to_srgb());
        }
    });
    let mut value = state.hsva.to_srgb();
    let mut edited = false;
    for (name, channel) in ["R", "G", "B"].into_iter().zip(value.iter_mut()) {
        ui.horizontal(|ui| {
            ui.add_sized([34.0, 22.0], egui::Label::new(RichText::new(name).color(TEXT_DIM).size(12.0)));
            edited |= ui.add_sized([86.0, 22.0], DragValue::new(channel).range(0..=255).speed(0.5)).changed();
        });
    }
    if edited {
        state.hsva = hsva_of(value);
        out.changed = true;
    }

    ui.add_space(4.0);
    if eyedropper::is_active(ui.ctx(), id) {
        ui.label(RichText::new("Click anywhere in the window...").color(ACCENT).size(11.0));
    } else {
        ui.horizontal(|ui| {
            if icon_button_sized(ui, Icon::Pipette, true, 26.0).on_hover_text("Pick a colour from anywhere in the window").clicked() {
                eyedropper::start(ui.ctx(), id);
            }
            if ui.add_sized([SIDE_WIDTH - 32.0, 26.0], Button::new("Eyedropper")).clicked() {
                eyedropper::start(ui.ctx(), id);
            }
        });
    }
}

/// A small clickable colour square. Hover text is the hex.
fn chip(ui: &mut Ui, rgb: [u8; 3], selected: bool, size: egui::Vec2) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let stroke = if selected { Stroke::new(2.0, ACCENT) } else { Stroke::new(1.0, if response.hovered() { TEXT_DIM } else { BORDER }) };
    ui.painter().rect(rect, 3.0, color_of(rgb), stroke, StrokeKind::Inside);
    response.on_hover_text(to_hex(rgb))
}

/// Recent, My swatches and the ready-made row.
fn swatch_rows(ui: &mut Ui, state: &mut State, out: &mut Outcome) {
    let ctx = ui.ctx().clone();
    let mut p = palette(&ctx);
    let mut edited = false;
    let current = state.hsva.to_srgb();
    let mut choose = None;

    ui.label(RichText::new("Recent").color(TEXT_DIM).size(11.0));
    ui.horizontal(|ui| {
        if p.recent.is_empty() {
            ui.label(RichText::new("Colours you pick with OK show here.").color(TEXT_FAINT).size(11.0));
        }
        for c in &p.recent {
            if chip(ui, *c, *c == current, vec2(22.0, 22.0)).clicked() {
                choose = Some(*c);
            }
        }
    });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("My swatches").color(TEXT_DIM).size(11.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("+ Save this color").clicked() && p.save(current) {
                edited = true;
            }
        });
    });
    let mut forget = None;
    if p.saved.is_empty() {
        ui.label(RichText::new("Click + Save this color to keep colors you like here.").color(TEXT_FAINT).size(11.0));
    } else {
        ui.horizontal_wrapped(|ui| {
            for c in &p.saved {
                let response = chip(ui, *c, *c == current, vec2(22.0, 22.0));
                if response.clicked() {
                    choose = Some(*c);
                }
                response.context_menu(|ui| {
                    if ui.button("Remove this swatch").clicked() {
                        forget = Some(*c);
                        ui.close();
                    }
                });
            }
        });
    }
    if let Some(c) = forget {
        p.forget(c);
        edited = true;
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for hex in PRESETS {
            let value = from_hex(hex).unwrap_or([0, 0, 0]);
            if chip(ui, value, value == current, vec2(20.0, 20.0)).clicked() {
                choose = Some(value);
            }
        }
    });

    if let Some(c) = choose {
        state.hsva = hsva_of(c);
        out.changed = true;
    }
    if edited {
        set_palette(&ctx, p);
    }
}

/// White to the pure hue from left to right, then clear to black from top to bottom.
fn paint_square(ui: &Ui, rect: Rect, hue: f32) {
    let pure = Color32::from(Hsva::new(hue, 1.0, 1.0, 1.0));
    let mut across = Mesh::default();
    across.colored_vertex(rect.left_top(), Color32::WHITE);
    across.colored_vertex(rect.right_top(), pure);
    across.colored_vertex(rect.right_bottom(), pure);
    across.colored_vertex(rect.left_bottom(), Color32::WHITE);
    across.add_triangle(0, 1, 2);
    across.add_triangle(0, 2, 3);
    ui.painter().add(across);
    let mut down = Mesh::default();
    down.colored_vertex(rect.left_top(), Color32::TRANSPARENT);
    down.colored_vertex(rect.right_top(), Color32::TRANSPARENT);
    down.colored_vertex(rect.right_bottom(), Color32::BLACK);
    down.colored_vertex(rect.left_bottom(), Color32::BLACK);
    down.add_triangle(0, 1, 2);
    down.add_triangle(0, 2, 3);
    ui.painter().add(down);
    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
}

/// The hue bar, red at the top and back to red at the bottom.
fn paint_hue_bar(ui: &Ui, rect: Rect) {
    const STEPS: usize = 6;
    let mut mesh = Mesh::default();
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let color = Color32::from(Hsva::new(t, 1.0, 1.0, 1.0));
        let y = rect.top() + t * rect.height();
        mesh.colored_vertex(pos2(rect.left(), y), color);
        mesh.colored_vertex(pos2(rect.right(), y), color);
        if i > 0 {
            let k = (i * 2) as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k + 1, k);
        }
    }
    ui.painter().add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Event, Modifiers, PointerButton, RawInput};

    fn run(ctx: &Context, time: f64, events: Vec<Event>, rgb: &mut [u8; 3]) -> bool {
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(700.0, 600.0))), events, time: Some(time), ..Default::default() };
        let mut changed = false;
        let mut out = ctx.run_ui(raw, |ui| changed = color_button(ui, "Color", rgb));
        out.textures_delta.clear();
        changed
    }

    fn press(ctx: &Context, time: &mut f64, at: egui::Pos2, rgb: &mut [u8; 3]) -> bool {
        let mut changed = false;
        for events in [
            vec![Event::PointerMoved(at)],
            vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
            vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }],
            vec![],
        ] {
            *time += 0.1;
            changed |= run(ctx, *time, events, rgb);
        }
        changed
    }

    /// The window is a layer of its own on top of the page.
    fn is_open(ctx: &Context) -> bool {
        ctx.memory(|m| m.areas().visible_layer_ids().len() > 1)
    }

    /// Where the window is (the layer that is not the page).
    fn open_window(ctx: &Context) -> Option<Rect> {
        ctx.memory(|m| m.areas().visible_layer_ids().into_iter().filter(|l| l.order == egui::Order::Middle).find_map(|l| m.area_rect(l.id)))
    }

    #[test]
    fn hex_round_trips_and_rejects_nonsense() {
        assert_eq!(from_hex("#ff8000"), Some([255, 128, 0]));
        assert_eq!(from_hex("ff8000"), Some([255, 128, 0]));
        assert_eq!(to_hex([1, 2, 255]), "#0102ff");
        for bad in ["", "#fff", "#gggggg", "#ff80000", "ééé"] {
            assert_eq!(from_hex(bad), None, "{bad}");
        }
    }

    #[test]
    fn every_ready_made_colour_is_valid_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for hex in PRESETS {
            assert!(from_hex(hex).is_some(), "{hex}");
            assert!(seen.insert(hex), "{hex} twice");
        }
    }

    #[test]
    fn a_colour_goes_through_hsv_and_back_unchanged() {
        for rgb in [[0, 0, 0], [255, 255, 255], [255, 93, 108], [12, 200, 77], [128, 128, 128]] {
            assert_eq!(hsva_of(rgb).to_srgb(), rgb);
        }
    }

    #[test]
    fn the_swatch_opens_a_window_and_a_click_in_the_square_changes_the_colour_and_cancel_puts_it_back() {
        let ctx = Context::default();
        let mut rgb = [10, 20, 30];
        let mut time = 0.0;
        run(&ctx, 0.05, vec![], &mut rgb);
        assert!(!is_open(&ctx));
        press(&ctx, &mut time, pos2(24.0, 14.0), &mut rgb); // the swatch is the first thing in the page
        assert!(is_open(&ctx), "clicking the swatch opens the picker");
        assert_eq!(rgb, [10, 20, 30], "opening changes nothing");

        let window = open_window(&ctx).expect("the window is on screen");
        // the square is under the title bar, inside the window's margin
        let in_square = window.min + vec2(60.0, 100.0);
        assert!(press(&ctx, &mut time, in_square, &mut rgb), "a click in the square changes the colour");
        assert_ne!(rgb, [10, 20, 30]);
        assert!(is_open(&ctx), "and the window stays open");

        // Cancel is the lower button of the right-hand pair: it puts the old colour back and closes
        let window = open_window(&ctx).unwrap();
        press(&ctx, &mut time, window.max - vec2(100.0, 22.0), &mut rgb);
        assert_eq!(rgb, [10, 20, 30], "cancel restores the colour");
        assert!(!is_open(&ctx), "and closes the window");
    }
}
