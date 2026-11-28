//! The main egui app: owns the state and lays out the four panels.

use crate::panels;
use crate::theme;
use eframe::egui;

pub struct FlashVideoApp;

impl FlashVideoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        Self
    }
}

impl eframe::App for FlashVideoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("toolbar").exact_size(40.0).show(ui, panels::toolbar::show);
        egui::Panel::bottom("timeline")
            .resizable(true)
            .default_size(260.0)
            .size_range(120.0..=600.0)
            .show(ui, panels::timeline::show);
        egui::Panel::left("media")
            .resizable(true)
            .default_size(280.0)
            .size_range(180.0..=500.0)
            .show(ui, panels::media::show);
        egui::Panel::right("properties")
            .resizable(true)
            .default_size(300.0)
            .size_range(200.0..=520.0)
            .show(ui, panels::properties::show);
        egui::CentralPanel::default().show(ui, panels::preview::show);
    }
}
