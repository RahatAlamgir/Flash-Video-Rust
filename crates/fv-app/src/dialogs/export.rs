//! The Export window: format, size, frame rate, quality, encoder; then a progress bar with Cancel, and
//! "Show in folder" when it is done.

use crate::state::AppState;
use crate::theme::colors::*;
use crate::widgets::buttons;
use eframe::egui::{self, Context, ProgressBar, RichText, Ui};
use fv_core::model::project::Project;
use fv_export::encoders::EncoderInfo;
use fv_export::from_project::resolve_size;
use fv_export::{Event, ExportJob, ExportSettings, Format, Quality, Resolution, build_request};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

const FRAME_RATES: [u32; 7] = [0, 24, 25, 30, 50, 60, 120];

/// How the export is going.
pub enum Stage {
    /// Choosing the settings.
    Choosing,
    /// The save dialog is open.
    PickingFile(Receiver<Option<PathBuf>>),
    Running { job: ExportJob, percent: f64, seconds: f64 },
    Done { path: String },
    Failed(String),
    Cancelled,
}

pub struct ExportDialog {
    pub open: bool,
    pub settings: ExportSettings,
    /// Graphics-card encoders that work here; `None` while they are being tried.
    pub encoders: Option<Vec<EncoderInfo>>,
    detecting: Option<Receiver<Vec<EncoderInfo>>>,
    pub stage: Stage,
}

impl Default for ExportDialog {
    fn default() -> Self {
        Self { open: false, settings: ExportSettings::default(), encoders: None, detecting: None, stage: Stage::Choosing }
    }
}

impl ExportDialog {
    /// Show the window. The graphics cards are tried in the background the first time.
    pub fn open(&mut self, ctx: &Context) {
        self.open = true;
        crate::widgets::exclusive::claim(ctx, crate::widgets::exclusive::EXPORT);
        if matches!(self.stage, Stage::Done { .. } | Stage::Failed(_) | Stage::Cancelled) {
            self.stage = Stage::Choosing;
        }
        if self.encoders.is_none() && self.detecting.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(fv_export::encoders::detect().clone());
                ctx.request_repaint();
            });
            self.detecting = Some(rx);
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(self.stage, Stage::Running { .. } | Stage::PickingFile(_))
    }

    /// Build the request and start FFmpeg, writing to `path`.
    pub fn begin(&mut self, project: &Project, path: PathBuf, wake: impl Fn() + Send + 'static) {
        let path_text = path.to_string_lossy().into_owned();
        self.stage = match build_request(project, &self.settings, &path_text).and_then(|request| ExportJob::start(request, wake)) {
            Ok(job) => Stage::Running { job, percent: 0.0, seconds: 0.0 },
            Err(message) => Stage::Failed(message),
        };
    }

    /// Take what the background work has to say. Call every frame.
    pub fn poll(&mut self, project: &Project, ctx: &Context) {
        if let Some(rx) = &self.detecting
            && let Ok(list) = rx.try_recv()
        {
            self.encoders = Some(list);
            self.detecting = None;
        }
        let mut next = None;
        let mut start_with = None;
        match &mut self.stage {
            Stage::Running { job, percent, seconds, .. } => {
                while let Ok(event) = job.events.try_recv() {
                    match event {
                        Event::Progress { percent: p, seconds: s } => {
                            *percent = p;
                            *seconds = s;
                        }
                        Event::Finished { ok, cancelled, error, path } => {
                            next = Some(if ok {
                                Stage::Done { path }
                            } else if cancelled {
                                Stage::Cancelled
                            } else {
                                Stage::Failed(error.unwrap_or_else(|| "The export failed.".into()))
                            });
                        }
                    }
                }
            }
            Stage::PickingFile(rx) => {
                if let Ok(answer) = rx.try_recv() {
                    match answer {
                        Some(path) => start_with = Some(path),
                        None => next = Some(Stage::Choosing),
                    }
                }
            }
            _ => {}
        }
        if let Some(stage) = next {
            self.stage = stage;
        }
        if let Some(path) = start_with {
            let wake = ctx.clone();
            self.begin(project, path, move || wake.request_repaint());
        }
    }
}

fn label_of(choice: Resolution, project: &Project) -> String {
    let (w, h) = resolve_size(project, choice);
    match choice {
        Resolution::Match => format!("Same as the canvas ({w} x {h})"),
        Resolution::P1080 => format!("1080p ({w} x {h})"),
        Resolution::P720 => format!("720p ({w} x {h})"),
        Resolution::P480 => format!("480p ({w} x {h})"),
    }
}

fn fps_label(fps: u32) -> String {
    if fps == 0 { "Same as the first video".into() } else { format!("{fps} fps") }
}

fn settings_ui(ui: &mut Ui, settings: &mut ExportSettings, encoders: &Option<Vec<EncoderInfo>>, project: &Project) {
    egui::Grid::new("export-grid").num_columns(2).min_col_width(70.0).spacing([14.0, 10.0]).show(ui, |ui| {
        ui.label("Format");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut settings.format, Format::Mp4, "MP4").on_hover_text("Plays almost everywhere");
            ui.selectable_value(&mut settings.format, Format::Mkv, "MKV").on_hover_text("Safer if the export is interrupted");
        });
        ui.end_row();

        ui.label("Size");
        egui::ComboBox::from_id_salt("export-size").selected_text(label_of(settings.resolution, project)).width(250.0).show_ui(ui, |ui| {
            for choice in [Resolution::Match, Resolution::P1080, Resolution::P720, Resolution::P480] {
                ui.selectable_value(&mut settings.resolution, choice, label_of(choice, project));
            }
        });
        ui.end_row();

        ui.label("Frame rate");
        egui::ComboBox::from_id_salt("export-fps").selected_text(fps_label(settings.fps)).width(250.0).show_ui(ui, |ui| {
            for fps in FRAME_RATES {
                ui.selectable_value(&mut settings.fps, fps, fps_label(fps));
            }
        });
        ui.end_row();

        ui.label("Quality");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut settings.quality, Quality::High, "High").on_hover_text("Best picture, biggest file");
            ui.selectable_value(&mut settings.quality, Quality::Balanced, "Balanced");
            ui.selectable_value(&mut settings.quality, Quality::Small, "Small file").on_hover_text("Smallest file, softer picture");
        });
        ui.end_row();

        ui.label("Encoder");
        let current = match (settings.encoder.as_str(), encoders) {
            ("cpu", _) => "CPU (works everywhere)".to_owned(),
            (id, Some(list)) => list.iter().find(|e| e.id == id).map_or_else(|| id.to_owned(), |e| e.label.to_owned()),
            (id, None) => id.to_owned(),
        };
        egui::ComboBox::from_id_salt("export-encoder").selected_text(current).width(250.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut settings.encoder, "cpu".to_owned(), "CPU (works everywhere)");
            for e in encoders.iter().flatten() {
                ui.selectable_value(&mut settings.encoder, e.id.to_owned(), e.label);
            }
            if encoders.is_none() {
                ui.label(RichText::new("Looking for graphics cards...").color(TEXT_DIM));
            }
        });
        ui.end_row();
    });
}

pub fn show(ctx: &Context, state: &mut AppState) {
    let project = state.editor.project.clone();
    state.export_dialog.poll(&project, ctx);
    if !state.export_dialog.open {
        return;
    }
    // another pop-up opened: close this one (an export that is running keeps going; the window can be opened again)
    if crate::widgets::exclusive::yields(ctx, crate::widgets::exclusive::EXPORT) {
        state.export_dialog.open = false;
        return;
    }

    let mut close = false;
    let mut choose_file = false;
    let mut cancel = false;
    let mut reveal: Option<String> = None;
    let project_empty = state.editor.project.clips.is_empty();

    let dialog = &mut state.export_dialog;
    crate::widgets::popup::movable(ctx, "Export").show(ctx, |ui| {
        ui.set_width(334.0);
        match &dialog.stage {
            Stage::Choosing => {
                if project_empty {
                    ui.label("There is nothing on the timeline to export yet.");
                } else {
                    settings_ui(ui, &mut dialog.settings, &dialog.encoders, &state.editor.project);
                }
                buttons::row(ui, |ui| {
                    if buttons::primary_enabled(ui, !project_empty, "Export...").clicked() {
                        choose_file = true;
                    }
                    if buttons::secondary(ui, "Cancel").clicked() {
                        close = true;
                    }
                });
            }
            Stage::PickingFile(_) => {
                ui.label("Choose where to save the video...");
            }
            Stage::Running { percent, seconds, .. } => {
                ui.label(format!("Exporting... {:.0}% ({} made)", percent, crate::format::format_time(*seconds)));
                ui.add(ProgressBar::new((*percent / 100.0) as f32).show_percentage());
                buttons::row(ui, |ui| {
                    if buttons::secondary(ui, "Cancel").clicked() {
                        cancel = true;
                    }
                });
            }
            Stage::Done { path } => {
                ui.label(RichText::new("The video is ready.").strong());
                ui.label(RichText::new(path).color(TEXT_DIM).size(11.0));
                buttons::row(ui, |ui| {
                    if buttons::primary(ui, "OK").clicked() {
                        close = true;
                    }
                    if buttons::secondary(ui, "Show in folder").clicked() {
                        reveal = Some(path.clone());
                    }
                });
            }
            Stage::Failed(message) => {
                ui.label(RichText::new("The export did not work.").color(DANGER).strong());
                egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| ui.label(RichText::new(message).size(11.0)));
                buttons::row(ui, |ui| {
                    if buttons::primary(ui, "Back").clicked() {
                        dialog.stage = Stage::Choosing;
                    }
                    if buttons::secondary(ui, "Cancel").clicked() {
                        close = true;
                    }
                });
            }
            Stage::Cancelled => {
                ui.label("The export was cancelled.");
                buttons::row(ui, |ui| {
                    if buttons::primary(ui, "Back").clicked() {
                        dialog.stage = Stage::Choosing;
                    }
                });
            }
        }
    });

    if cancel && let Stage::Running { job, .. } = &state.export_dialog.stage {
        job.cancel();
    }
    if close && !state.export_dialog.is_running() {
        state.export_dialog.open = false;
        if !matches!(state.export_dialog.stage, Stage::Choosing) {
            state.export_dialog.stage = Stage::Choosing;
        }
    }
    if let Some(path) = reveal {
        show_in_folder(&path);
    }
    if choose_file {
        let (tx, rx) = std::sync::mpsc::channel();
        let (ext, wake) = (state.export_dialog.settings.format.extension(), ctx.clone());
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new().set_title("Save the video").add_filter("Video", &[ext]).set_file_name(format!("Flash Video export.{ext}")).save_file();
            let _ = tx.send(picked);
            wake.request_repaint();
        });
        state.export_dialog.stage = Stage::PickingFile(rx);
    }
}

/// Open the folder with the file selected.
pub fn show_in_folder(path: &str) {
    let mut command = std::process::Command::new("explorer");
    command.arg(format!("/select,{}", path.replace('/', "\\")));
    let _ = command.spawn();
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, RawInput, Rect, pos2, vec2};
    use fv_core::edit::add::{Placement, add_clip_from_asset};
    use fv_core::model::asset::{AssetKind, MediaAsset};
    use fv_media::locate::{ffmpeg_command, find_ffmpeg};
    use fv_media::probe::probe_file;
    use std::time::{Duration, Instant};

    fn frame(ctx: &Context, state: &mut AppState, t: f64) {
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0))), time: Some(t), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx().clone();
            show(&ctx, state);
        });
        out.textures_delta.clear();
    }

    fn state_with_video(ctx: &Context) -> Option<AppState> {
        find_ffmpeg()?;
        let path = std::env::temp_dir().join("flash-video-export-dialog-test.mp4");
        if !path.exists() {
            let mut c = ffmpeg_command().ok()?;
            c.args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=320x180:rate=25:duration=2", "-c:v", "libx264", "-preset", "ultrafast"]).arg(&path);
            assert!(c.status().ok()?.success());
        }
        let probe = probe_file(&path).ok()?;
        let mut state = AppState::new(ctx);
        let id = state.editor.project.new_asset_id();
        state.editor.project.assets.push(MediaAsset { id, kind: AssetKind::Video, has_audio: false, name: "t".into(), path, fps: probe.fps, duration: probe.duration, width: probe.width, height: probe.height, size: probe.size });
        add_clip_from_asset(&mut state.editor.project, id, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0)?;
        Some(state)
    }

    #[test]
    fn the_window_opens_finds_the_graphics_cards_and_exports_with_a_progress_bar() {
        let ctx = Context::default();
        let Some(mut state) = state_with_video(&ctx) else { return eprintln!("SKIPPED: no FFmpeg") };
        state.export_dialog.open(&ctx);
        let began = Instant::now();
        let mut t = 0.0;
        while state.export_dialog.encoders.is_none() && began.elapsed() < Duration::from_secs(20) {
            t += 0.05;
            frame(&ctx, &mut state, t);
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(state.export_dialog.encoders.is_some(), "the graphics cards were tried");

        // what the Export... button does after the save dialog: start for real
        let out = std::env::temp_dir().join("flash-video-export-dialog-out.mp4");
        let _ = std::fs::remove_file(&out);
        state.export_dialog.settings.resolution = Resolution::P480;
        let project = state.editor.project.clone();
        state.export_dialog.begin(&project, out.clone(), || {});
        assert!(state.export_dialog.is_running());
        let began = Instant::now();
        while state.export_dialog.is_running() && began.elapsed() < Duration::from_secs(60) {
            t += 0.05;
            frame(&ctx, &mut state, t);
            std::thread::sleep(Duration::from_millis(30));
        }
        assert!(matches!(state.export_dialog.stage, Stage::Done { .. }), "finished");
        assert!(out.is_file());
        let probe = probe_file(&out).unwrap();
        assert_eq!((probe.width, probe.height), (852, 480), "480 p, shape of the 16:9 canvas");
    }

    #[test]
    fn a_problem_is_shown_in_the_window_instead_of_crashing() {
        let ctx = Context::default();
        let mut state = AppState::new(&ctx);
        state.export_dialog.open = true;
        let project = state.editor.project.clone();
        state.export_dialog.begin(&project, std::env::temp_dir().join("never.mp4"), || {});
        assert!(matches!(&state.export_dialog.stage, Stage::Failed(m) if m.contains("nothing on the timeline")), "an empty project");
        frame(&ctx, &mut state, 0.1);
        frame(&ctx, &mut state, 0.2);
    }
}
