//! Flash Video: a fast desktop video editor (pure Rust, egui).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod app;
mod cutout;
mod dialogs;
mod format;
mod import;
mod input;
mod jobs;
mod media_store;
mod panels;
mod playback;
mod recovery;
mod state;
mod theme;
mod widgets;

use eframe::egui;

fn window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(include_bytes!("../../../assets/app-icon.png")).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

fn main() -> eframe::Result {
    // The installer runs `flash-video.exe --install-ffmpeg` at the end of the installation (no window).
    if std::env::args().any(|a| a == "--install-ffmpeg") {
        std::process::exit(fv_media::setup::install_for_installer());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Flash Video")
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([1100.0, 700.0]);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    eframe::run_native("Flash Video", options, Box::new(|cc| Ok(Box::new(app::FlashVideoApp::new(cc)))))
}
