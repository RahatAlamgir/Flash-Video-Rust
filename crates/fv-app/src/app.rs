//! The main egui app: owns the state and lays out the panels.

use crate::state::AppState;
use crate::{dialogs, import, input, panels, theme, widgets};
use eframe::egui;

pub struct FlashVideoApp {
    state: AppState,
}

impl FlashVideoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        let mut state = AppState::new(&cc.egui_ctx);
        // crash recovery: a project left behind by a crash is offered in a window
        state.recovery = crate::recovery::Recovery::new(fv_media::data_folder::data_folder("recovery"));
        Self { state }
    }
}

impl eframe::App for FlashVideoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let state = &mut self.state;

        for event in state.jobs.poll() {
            import::handle_event(state, &ctx, event);
        }
        widgets::exclusive::watch_right_click(&ctx);
        input::handle_file_drop(&ctx, state);
        input::handle_shortcuts(&ctx, state);
        state.playback.update(&ctx, &mut state.editor);
        crate::cutout::update(state, AppState::now(&ctx));

        egui::Panel::top("toolbar").exact_size(40.0).show(ui, |ui| panels::toolbar::show(ui, state));
        egui::Panel::bottom("timeline")
            .resizable(true)
            .default_size(260.0)
            .size_range(120.0..=600.0)
            .show(ui, |ui| panels::timeline::show(ui, state));
        egui::Panel::left("media")
            .resizable(true)
            .default_size(300.0)
            .size_range(200.0..=520.0)
            .show(ui, |ui| panels::media::show(ui, state));
        egui::Panel::right("properties")
            .resizable(true)
            .default_size(300.0)
            .size_range(200.0..=520.0)
            .show(ui, |ui| panels::properties::show(ui, state));
        egui::CentralPanel::default().show(ui, |ui| panels::preview::show(ui, state));

        dialogs::ffmpeg_setup::show(&ctx, state);
        dialogs::export::show(&ctx, state);
        dialogs::recovery::show(&ctx, state);
        let waiting = state.recovery.update(&state.editor.project, AppState::now(&ctx), state.editor.history.in_progress());
        if waiting {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        widgets::drag_ghost::show(&ctx, state);
        widgets::eyedropper::update(&ctx);
        state.toasts.show(&ctx);
    }

    /// Closing normally: there is nothing to recover.
    fn on_exit(&mut self) {
        self.state.recovery.clean_exit();
    }
}
