//! Single pictures for scrubbing while paused. The worker only ever does the newest request of each clip, so
//! dragging quickly through a video never builds up a queue of old pictures.

use eframe::egui::Context;
use fv_core::ids::ClipId;
use fv_media::decode::{Frame, FrameSource, StreamRequest};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

pub struct StillJob {
    pub clip: ClipId,
    pub seq: u64,
    /// Which picture (frame number) this is, so the answer can be cached.
    pub key: i64,
    pub request: StreamRequest,
}

pub struct StillDone {
    pub clip: ClipId,
    pub seq: u64,
    pub key: i64,
    pub result: Result<Frame, String>,
    /// How long it took, in milliseconds.
    pub millis: f32,
}

pub struct StillWorker {
    jobs: Sender<StillJob>,
    pub done: Receiver<StillDone>,
}

impl StillWorker {
    pub fn spawn(source: Arc<dyn FrameSource>, ctx: Context) -> Self {
        let (jobs, job_rx) = channel::<StillJob>();
        let (done_tx, done) = channel::<StillDone>();
        let _ = std::thread::Builder::new().name("fv-stills".into()).spawn(move || {
            while let Ok(first) = job_rx.recv() {
                // Keep only the newest request of each clip.
                let mut latest: HashMap<ClipId, StillJob> = HashMap::new();
                latest.insert(first.clip, first);
                for job in job_rx.try_iter() {
                    latest.insert(job.clip, job);
                }
                for job in latest.into_values() {
                    let began = Instant::now();
                    let result = source.still(&job.request);
                    let millis = began.elapsed().as_secs_f32() * 1000.0;
                    if done_tx.send(StillDone { clip: job.clip, seq: job.seq, key: job.key, result, millis }).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            }
        });
        Self { jobs, done }
    }

    pub fn request(&self, job: StillJob) {
        let _ = self.jobs.send(job);
    }
}
