//! Everything the screen shows and edits, in one place.

use crate::cutout::CutoutManager;
use crate::dialogs::export::ExportDialog;
use crate::dialogs::ffmpeg_setup::FfmpegDialog;
use crate::jobs::Jobs;
use crate::media_store::MediaStore;
use crate::panels::media::MediaView;
use crate::recovery::Recovery;
use crate::panels::preview::{OverlayCache, PreviewView};
use crate::panels::properties::PropertiesView;
use crate::panels::timeline::TimelineView;
use crate::playback::Playback;
use crate::widgets::toast::Toasts;
use eframe::egui::Context;
use fv_core::editor::Editor;
use fv_media::locate::{find_ffmpeg, find_ffprobe};

pub struct AppState {
    pub playback: Playback,
    /// Show the debug line in the preview (F3).
    pub show_debug: bool,
    pub editor: Editor,
    pub media: MediaStore,
    pub jobs: Jobs,
    pub toasts: Toasts,
    pub ffmpeg_dialog: FfmpegDialog,
    pub media_view: MediaView,
    pub timeline: TimelineView,
    pub preview: PreviewView,
    pub overlays: OverlayCache,
    pub properties: PropertiesView,
    pub export_dialog: ExportDialog,
    pub cutouts: CutoutManager,
    pub recovery: Recovery,
}

impl AppState {
    pub fn new(ctx: &Context) -> Self {
        let mut state = Self {
            playback: Playback::new(ctx),
            show_debug: false,
            editor: Editor::new(),
            media: MediaStore::default(),
            jobs: Jobs::new(ctx.clone()),
            toasts: Toasts::default(),
            ffmpeg_dialog: FfmpegDialog::Hidden,
            media_view: MediaView::default(),
            timeline: TimelineView::default(),
            preview: PreviewView::default(),
            overlays: OverlayCache::default(),
            properties: PropertiesView::default(),
            export_dialog: ExportDialog::default(),
            cutouts: CutoutManager::default(),
            recovery: Recovery::off(),
        };
        if find_ffmpeg().is_none() || find_ffprobe().is_none() {
            state.ask_for_ffmpeg();
        }
        state
    }

    /// Show the "FFmpeg is needed" window (unless a download is already going).
    pub fn ask_for_ffmpeg(&mut self) {
        if matches!(self.ffmpeg_dialog, FfmpegDialog::Hidden) {
            self.ffmpeg_dialog = FfmpegDialog::Asking;
        }
    }

    /// Seconds from the window's clock (used to time undo steps).
    pub fn now(ctx: &Context) -> f64 {
        ctx.input(|i| i.time)
    }
}
