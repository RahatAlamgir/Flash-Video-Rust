//! Slow work runs on worker threads and reports back through a channel, so the window never freezes.
//! The app asks with `Request`s (or the helper methods) and collects `Event`s every frame.

mod worker;

use eframe::egui::Context;
use fv_core::ids::AssetId;
use fv_core::model::asset::AssetKind;
use fv_media::probe::Probe;
use fv_media::setup::Progress;
use fv_media::thumbnail::Rgba;
use fv_media::visuals::{Filmstrip, Waveform};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

/// Work the app asks for.
pub enum Request {
    /// Read a file's facts.
    Probe(PathBuf),
    Thumbnail { id: AssetId, path: PathBuf, kind: AssetKind, duration: f64, width: u32, height: u32 },
    Filmstrip { id: AssetId, path: PathBuf, duration: f64, width: u32, height: u32 },
    Waveform { id: AssetId, path: PathBuf },
}

/// What came back.
pub enum Event {
    /// The user chose files in the file dialog.
    Picked(Vec<PathBuf>),
    Probed { path: PathBuf, result: Result<Probe, String> },
    Thumbnail { id: AssetId, result: Result<Rgba, String> },
    Filmstrip { id: AssetId, result: Result<Filmstrip, String> },
    Waveform { id: AssetId, result: Result<Waveform, String> },
    FfmpegProgress(Progress),
    FfmpegDone(Result<String, String>),
}

pub struct Jobs {
    /// Quick work: reading files, thumbnails.
    fast: Sender<Request>,
    /// Slow work: film strips and waveforms (kept apart so they never hold up an import).
    slow: Sender<Request>,
    events: Receiver<Event>,
    event_tx: Sender<Event>,
    ctx: Context,
    ffmpeg_cancel: Arc<AtomicBool>,
}

impl Jobs {
    pub fn new(ctx: Context) -> Self {
        let (event_tx, events) = channel();
        let fast = worker::spawn("fast", event_tx.clone(), ctx.clone());
        let slow = worker::spawn("slow", event_tx.clone(), ctx.clone());
        Self { fast, slow, events, event_tx, ctx, ffmpeg_cancel: Arc::new(AtomicBool::new(false)) }
    }

    pub fn request(&self, request: Request) {
        let queue = match request {
            Request::Probe(_) | Request::Thumbnail { .. } => &self.fast,
            Request::Filmstrip { .. } | Request::Waveform { .. } => &self.slow,
        };
        let _ = queue.send(request);
    }

    /// Everything that has arrived since the last call.
    pub fn poll(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    /// Open the file dialog without freezing the window; the answer arrives as `Event::Picked`.
    pub fn pick_files(&self) {
        let (tx, ctx) = (self.event_tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            use fv_media::kinds::{AUDIO_EXTENSIONS, IMAGE_EXTENSIONS, VIDEO_EXTENSIONS};
            let all: Vec<&str> = [&VIDEO_EXTENSIONS[..], &AUDIO_EXTENSIONS[..], &IMAGE_EXTENSIONS[..]].concat();
            let picked = rfd::FileDialog::new()
                .set_title("Import videos, sounds and pictures")
                .add_filter("Videos, sounds and pictures", &all)
                .add_filter("Videos", &VIDEO_EXTENSIONS)
                .add_filter("Sounds", &AUDIO_EXTENSIONS)
                .add_filter("Pictures", &IMAGE_EXTENSIONS)
                .pick_files();
            if let Some(files) = picked {
                let _ = tx.send(Event::Picked(files));
                ctx.request_repaint();
            }
        });
    }

    /// Download FFmpeg in the background; progress and the result arrive as events.
    pub fn download_ffmpeg(&self) {
        self.ffmpeg_cancel.store(false, Ordering::SeqCst);
        let (tx, ctx, cancel) = (self.event_tx.clone(), self.ctx.clone(), self.ffmpeg_cancel.clone());
        std::thread::spawn(move || {
            let report = |p| {
                let _ = tx.send(Event::FfmpegProgress(p));
                ctx.request_repaint();
            };
            let result = fv_media::setup::install(&cancel, &report);
            let _ = tx.send(Event::FfmpegDone(result));
            ctx.request_repaint();
        });
    }

    pub fn cancel_ffmpeg_download(&self) {
        self.ffmpeg_cancel.store(true, Ordering::SeqCst);
    }
}
