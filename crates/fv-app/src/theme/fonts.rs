//! Fonts: Segoe UI from Windows when it exists, otherwise egui's built-in font.

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let path = r"C:\Windows\Fonts\segoeui.ttf";
    if let Ok(bytes) = std::fs::read(path) {
        fonts
            .font_data
            .insert("segoe".into(), Arc::new(FontData::from_owned(bytes)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "segoe".into());
    }
    ctx.set_fonts(fonts);
}
