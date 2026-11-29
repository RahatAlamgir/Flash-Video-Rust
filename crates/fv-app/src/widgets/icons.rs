//! Small icon buttons. The icons are drawn with shapes (not a font), so they look the same on every PC.

use crate::theme::colors::*;
use eframe::egui::{Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    ToStart,
    ToEnd,
    Split,
    Trash,
    Pipette,
}

/// A square button with an icon. Hover text is set by the caller.
pub fn icon_button(ui: &mut Ui, icon: Icon, enabled: bool) -> Response {
    icon_button_sized(ui, icon, enabled, 26.0)
}

pub fn icon_button_sized(ui: &mut Ui, icon: Icon, enabled: bool, size: f32) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), sense);
    if ui.is_rect_visible(rect) {
        let hot = enabled && response.hovered();
        let fill = if hot { BG_3 } else { BG_2 };
        let color = if !enabled {
            TEXT_FAINT
        } else if icon == Icon::Trash && hot {
            DANGER
        } else {
            TEXT
        };
        ui.painter().rect(rect, 4.0, fill, Stroke::new(1.0, BORDER), StrokeKind::Inside);
        draw(ui.painter(), icon, rect.shrink(size * 0.26), color);
    }
    response
}

/// Draw `icon` filling `r`.
pub fn draw(p: &Painter, icon: Icon, r: Rect, color: Color32) {
    let (w, h) = (r.width(), r.height());
    let at = |x: f32, y: f32| pos2(r.left() + x * w, r.top() + y * h);
    let line = Stroke::new((w * 0.12).max(1.3), color);
    let triangle = |a: Pos2, b: Pos2, c: Pos2| p.add(Shape::convex_polygon(vec![a, b, c], color, Stroke::NONE));
    match icon {
        Icon::Play => {
            triangle(at(0.12, 0.0), at(0.12, 1.0), at(0.95, 0.5));
        }
        Icon::Pause => {
            p.rect_filled(Rect::from_min_max(at(0.1, 0.0), at(0.4, 1.0)), 1.0, color);
            p.rect_filled(Rect::from_min_max(at(0.6, 0.0), at(0.9, 1.0)), 1.0, color);
        }
        Icon::ToStart => {
            p.line_segment([at(0.08, 0.0), at(0.08, 1.0)], line);
            triangle(at(0.9, 0.0), at(0.9, 1.0), at(0.25, 0.5));
        }
        Icon::ToEnd => {
            p.line_segment([at(0.92, 0.0), at(0.92, 1.0)], line);
            triangle(at(0.1, 0.0), at(0.1, 1.0), at(0.75, 0.5));
        }
        Icon::Split => {
            // two pieces of a clip and the cut between them
            p.rect_stroke(Rect::from_min_max(at(0.0, 0.3), at(0.4, 0.8)), 1.0, line, StrokeKind::Inside);
            p.rect_stroke(Rect::from_min_max(at(0.6, 0.3), at(1.0, 0.8)), 1.0, line, StrokeKind::Inside);
            p.line_segment([at(0.5, -0.1), at(0.5, 1.1)], Stroke::new(line.width, ACCENT));
        }
        Icon::Pipette => {
            // the glass tube, its rubber end and the tip
            p.line_segment([at(0.2, 0.8), at(0.68, 0.32)], Stroke::new(line.width * 1.8, color));
            p.line_segment([at(0.1, 0.95), at(0.22, 0.83)], Stroke::new(line.width, color));
            p.circle_filled(at(0.8, 0.2), w * 0.2, color);
            p.line_segment([at(0.62, 0.0), at(1.0, 0.38)], Stroke::new(line.width * 1.2, color));
        }
        Icon::Trash => {
            p.line_segment([at(0.0, 0.2), at(1.0, 0.2)], line); // lid
            p.line_segment([at(0.35, 0.2), at(0.35, 0.02)], line); // handle
            p.line_segment([at(0.35, 0.02), at(0.65, 0.02)], line);
            p.line_segment([at(0.65, 0.02), at(0.65, 0.2)], line);
            p.add(Shape::closed_line(vec![at(0.12, 0.2), at(0.2, 1.0), at(0.8, 1.0), at(0.88, 0.2)], line));
            p.line_segment([at(0.4, 0.4), at(0.4, 0.8)], Stroke::new(line.width * 0.8, color));
            p.line_segment([at(0.6, 0.4), at(0.6, 0.8)], Stroke::new(line.width * 0.8, color));
        }
    }
}
