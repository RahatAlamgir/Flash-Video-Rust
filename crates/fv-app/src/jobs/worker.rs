//! The worker thread: takes requests one at a time and sends back events.

use super::{Event, Request};
use eframe::egui::Context;
use fv_media::probe::probe_file;
use fv_media::thumbnail::{image_thumbnail, video_thumbnail};
use fv_media::visuals::{build_filmstrip, build_waveform};
use fv_core::model::asset::AssetKind;
use std::sync::mpsc::{Sender, channel};

pub fn spawn(name: &str, events: Sender<Event>, ctx: Context) -> Sender<Request> {
    let (tx, rx) = channel::<Request>();
    let spawned = std::thread::Builder::new().name(format!("fv-{name}")).spawn(move || {
        for request in rx {
            let event = run(request);
            if events.send(event).is_err() {
                break; // the app is closing
            }
            ctx.request_repaint();
        }
    });
    if let Err(e) = spawned {
        log_error(&format!("could not start the {name} worker: {e}"));
    }
    tx
}

fn run(request: Request) -> Event {
    match request {
        Request::Probe(path) => {
            let result = probe_file(&path);
            Event::Probed { path, result }
        }
        Request::Thumbnail { id, path, kind, duration, width, height } => {
            let result = match kind {
                AssetKind::Image => image_thumbnail(&path),
                AssetKind::Video => video_thumbnail(&path, duration, width, height),
                AssetKind::Audio => Err("Sounds have no picture.".into()),
            };
            Event::Thumbnail { id, result }
        }
        Request::Filmstrip { id, path, duration, width, height } => {
            Event::Filmstrip { id, result: build_filmstrip(&path, duration, width, height) }
        }
        Request::Waveform { id, path } => Event::Waveform { id, result: build_waveform(&path) },
    }
}

fn log_error(message: &str) {
    eprintln!("flash-video: {message}");
}
