//! Importing files: ask for their facts, then add them to the library and make their pictures.

use crate::dialogs::ffmpeg_setup::FfmpegDialog;
use crate::jobs::{Event, Request};
use crate::state::AppState;
use eframe::egui::Context;
use fv_core::edit::assets::add_asset;
use fv_core::model::asset::{AssetKind, MediaAsset};
use fv_media::kinds::kind_of_path;
use fv_media::locate::{find_ffmpeg, find_ffprobe};
use fv_media::probe::Probe;
use std::path::{Path, PathBuf};

/// Start importing files (from the file dialog or dropped on the window).
pub fn import_paths(state: &mut AppState, paths: Vec<PathBuf>) {
    let (supported, skipped): (Vec<_>, Vec<_>) = paths.into_iter().partition(|p| kind_of_path(p).is_some());
    if !skipped.is_empty() {
        state.toasts.error(format!(
            "{} file(s) skipped. Use videos, sounds (MP3, WAV...) or PNG / JPG / WEBP / BMP / GIF pictures.",
            skipped.len()
        ));
    }
    for path in supported {
        state.jobs.request(Request::Probe(path));
    }
}

/// A file's facts arrived: add it to the library (or say why not).
pub fn on_probed(state: &mut AppState, ctx: &Context, path: PathBuf, result: Result<Probe, String>) {
    let name = file_name(&path);
    let probe = match result {
        Ok(p) => p,
        Err(error) => {
            let needs_ffmpeg = kind_of_path(&path).is_some_and(|k| k != AssetKind::Image) && (find_ffprobe().is_none() || find_ffmpeg().is_none());
            if needs_ffmpeg {
                state.ask_for_ffmpeg();
            }
            state.toasts.error(format!("Could not import {name}: {error}"));
            return;
        }
    };
    if state.editor.project.assets.iter().any(|a| a.path == path) {
        state.toasts.info(format!("{name} is already imported."));
        return;
    }

    let id = state.editor.project.new_asset_id();
    let asset = MediaAsset {
        id,
        kind: probe.kind,
        has_audio: probe.has_audio,
        name,
        path: path.clone(),
        fps: probe.fps,
        duration: probe.duration,
        width: probe.width,
        height: probe.height,
        size: probe.size,
    };
    add_asset(&mut state.editor.project, asset);
    state.editor.select_asset(Some(id));
    request_pictures(state, id, &path, &probe);
    ctx.request_repaint();
}

/// Ask for the thumbnail, and the film strip / waveform for the timeline.
fn request_pictures(state: &AppState, id: fv_core::ids::AssetId, path: &Path, probe: &Probe) {
    let path = path.to_path_buf();
    if probe.kind != AssetKind::Audio {
        state.jobs.request(Request::Thumbnail {
            id,
            path: path.clone(),
            kind: probe.kind,
            duration: probe.duration,
            width: probe.width,
            height: probe.height,
        });
    }
    if probe.kind == AssetKind::Video {
        state.jobs.request(Request::Filmstrip { id, path: path.clone(), duration: probe.duration, width: probe.width, height: probe.height });
    }
    if probe.has_audio {
        state.jobs.request(Request::Waveform { id, path });
    }
}

/// Handle one answer from the worker threads.
pub fn handle_event(state: &mut AppState, ctx: &Context, event: Event) {
    match event {
        Event::Picked(paths) => import_paths(state, paths),
        Event::Probed { path, result } => on_probed(state, ctx, path, result),
        Event::Thumbnail { id, result } => {
            if let Ok(image) = result {
                state.media.set_thumbnail(ctx, id, &image);
            }
        }
        Event::Filmstrip { id, result } => {
            if let Ok(strip) = result {
                state.media.set_filmstrip(id, strip);
            }
        }
        Event::Waveform { id, result } => {
            if let Ok(wave) = result {
                state.media.set_waveform(id, wave);
            }
        }
        Event::FfmpegProgress(p) => {
            if matches!(state.ffmpeg_dialog, FfmpegDialog::Downloading(_)) {
                state.ffmpeg_dialog = FfmpegDialog::Downloading(Some(p));
            }
        }
        Event::FfmpegDone(Ok(version)) => {
            state.ffmpeg_dialog = FfmpegDialog::Hidden;
            state.toasts.info(format!("FFmpeg is ready ({version})."));
        }
        Event::FfmpegDone(Err(message)) => {
            state.ffmpeg_dialog = if message.contains("cancelled") { FfmpegDialog::Hidden } else { FfmpegDialog::Failed(message) };
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// A file that is already in the project (a restored session): make its thumbnail, film strip and waveform again.
pub fn requeue_pictures(state: &AppState, asset: &MediaAsset) {
    let probe = Probe { kind: asset.kind, duration: asset.duration, width: asset.width, height: asset.height, fps: asset.fps, has_audio: asset.has_audio, size: asset.size };
    request_pictures(state, asset.id, &asset.path, &probe);
}
