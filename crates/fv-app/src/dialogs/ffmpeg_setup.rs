//! The "FFmpeg is needed" window: asks first, then downloads with a progress bar.

use crate::format::format_size;
use crate::state::AppState;
use crate::widgets::buttons;
use eframe::egui::{Context, ProgressBar};
use fv_media::setup::{Progress, Stage};

#[derive(Clone, Debug, Default)]
pub enum FfmpegDialog {
    /// Nothing to show.
    #[default]
    Hidden,
    /// FFmpeg is missing: ask whether to download it.
    Asking,
    Downloading(Option<Progress>),
    Failed(String),
}

impl FfmpegDialog {
    pub fn is_open(&self) -> bool {
        !matches!(self, Self::Hidden)
    }
}

pub fn show(ctx: &Context, state: &mut AppState) {
    if !state.ffmpeg_dialog.is_open() {
        return;
    }
    let mut start = false;
    let mut cancel = false;
    let mut close = false;

    crate::widgets::popup::movable(ctx, "FFmpeg is needed")
        .show(ctx, |ui| {
            ui.set_width(380.0);
            match &state.ffmpeg_dialog {
                FfmpegDialog::Hidden => {}
                FfmpegDialog::Asking => {
                    ui.label(
                        "Flash Video uses FFmpeg to read videos and sounds, make pictures for the timeline and export. \
                         It was not found on this PC.",
                    );
                    ui.add_space(6.0);
                    ui.label("Download it now? It is about 80 MB, is checked against the publisher's checksum, and is kept in Flash Video's own folder.");
                    buttons::row(ui, |ui| {
                        start = buttons::primary(ui, "Download FFmpeg").clicked();
                        close = buttons::secondary(ui, "Not now").clicked();
                    });
                }
                FfmpegDialog::Downloading(progress) => {
                    let (text, fraction) = match progress {
                        Some(Progress { stage: Stage::Download, done, total }) if *total > 0 => {
                            (format!("Downloading... {} of {}", format_size(*done), format_size(*total)), *done as f32 / *total as f32)
                        }
                        Some(Progress { stage: Stage::Verify, .. }) => ("Checking the download...".to_owned(), 1.0),
                        Some(Progress { stage: Stage::Unpack, .. }) => ("Unpacking...".to_owned(), 1.0),
                        _ => ("Starting...".to_owned(), 0.0),
                    };
                    ui.label(text);
                    ui.add(ProgressBar::new(fraction).animate(fraction == 0.0));
                    buttons::row(ui, |ui| {
                        cancel = buttons::secondary(ui, "Cancel").clicked();
                    });
                }
                FfmpegDialog::Failed(message) => {
                    ui.label(message.as_str());
                    buttons::row(ui, |ui| {
                        start = buttons::primary(ui, "Try again").clicked();
                        close = buttons::secondary(ui, "Cancel").clicked();
                    });
                }
            }
        });

    if start {
        state.ffmpeg_dialog = FfmpegDialog::Downloading(None);
        state.jobs.download_ffmpeg();
    }
    if cancel {
        state.jobs.cancel_ffmpeg_download();
    }
    if close {
        state.ffmpeg_dialog = FfmpegDialog::Hidden;
    }
}
