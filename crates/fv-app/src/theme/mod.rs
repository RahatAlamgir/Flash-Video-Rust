//! Look of the app: colours, fonts and egui style.

pub mod colors;
pub mod fonts;
pub mod style;

use eframe::egui::Context;

/// Installs fonts and the dark flat style.
pub fn install(ctx: &Context) {
    fonts::install(ctx);
    style::apply(ctx);
}
