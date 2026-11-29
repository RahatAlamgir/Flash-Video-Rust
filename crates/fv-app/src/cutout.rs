//! AI cut-out jobs in the background: asking before the download, the download, the model working on a clip,
//! progress, cancel, and putting the result on the clip. The heavy work is `fv-cutout`'s; this keeps it off the
//! window's thread and tells the window how it is going.

use crate::state::AppState;
use eframe::egui::Context;
use fv_core::ids::ClipId;
use fv_core::model::clip::ClipKind;
use fv_core::model::look::Cutout;
use fv_core::model::project::Project;
use fv_cutout::Target;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

/// What the model is asked to cut out.
#[derive(Clone, Debug)]
pub struct Job {
    pub id: u64,
    pub clip: ClipId,
    pub target: Target,
    pub path: PathBuf,
    /// The used part of the file (videos only).
    pub from: f64,
    pub to: f64,
    pub is_picture: bool,
}

/// What a finished job made.
#[derive(Clone, Debug, PartialEq)]
pub enum Made {
    /// A mask video (and next to it the see-through preview).
    Video { mask: PathBuf },
    /// A PNG with a transparent background.
    Picture { path: PathBuf },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Downloading { done: u64, total: u64 },
    /// `preview` is the last part: making the see-through copy.
    Cutting { preview: bool, done: f64, total: f64 },
    Finished(Result<Made, String>),
}

/// Does the work of one job. Replaced in tests, so they need no AI model.
pub type Runner = Arc<dyn Fn(&Job, &AtomicBool, &dyn Fn(Event)) -> Result<Made, String> + Send + Sync>;

/// How many megabytes this target still has to download (0 = it is all there).
pub type NeedMb = Arc<dyn Fn(Target) -> u64 + Send + Sync>;

pub fn real_runner() -> Runner {
    Arc::new(|job, cancel, send| {
        if fv_cutout::engine::download_size_mb(job.target) > 0 {
            fv_cutout::engine::install(job.target, cancel, &|p| send(Event::Downloading { done: p.done, total: p.total }))?;
        }
        let id = format!("cut-{}", job.id);
        let path = job.path.to_string_lossy().into_owned();
        if job.is_picture {
            let done = fv_cutout::image_job::run(&fv_cutout::image_job::ImageRequest { id, path, target: job.target }, cancel)?;
            Ok(Made::Picture { path: PathBuf::from(done.path) })
        } else {
            let request = fv_cutout::job::Request { id, path, from: job.from, to: job.to, target: job.target };
            let done = fv_cutout::job::run(&request, cancel, &|p| send(Event::Cutting { preview: p.stage == "preview", done: p.done, total: p.total }))?;
            Ok(Made::Video { mask: PathBuf::from(done.mask_path) })
        }
    })
}

/// A job that is going on.
pub struct Running {
    pub job: Job,
    /// 0 to 1 (the model's work is most of the time; making the preview copy is the last bit).
    pub progress: f32,
    pub downloading: bool,
    pub preview: bool,
    cancel: Arc<AtomicBool>,
    events: Receiver<Event>,
}

pub struct CutoutManager {
    pub running: Option<Running>,
    /// Waiting for the user's yes to the download.
    pub asking: Option<Job>,
    /// What was chosen for each clip before it is cut out.
    pub choice: HashMap<ClipId, Target>,
    runner: Runner,
    need_mb: NeedMb,
    next_id: u64,
}

impl Default for CutoutManager {
    fn default() -> Self {
        Self::with(real_runner(), Arc::new(fv_cutout::engine::download_size_mb))
    }
}

/// What the window learns when a job ends.
pub struct Ended {
    pub job: Job,
    pub result: Result<Made, String>,
}

impl CutoutManager {
    pub fn with(runner: Runner, need_mb: NeedMb) -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as u64);
        Self { running: None, asking: None, choice: HashMap::new(), runner, need_mb, next_id: seed }
    }

    pub fn target_of(&self, clip: &fv_core::model::clip::Clip) -> Target {
        self.choice.get(&clip.id).copied().or_else(|| clip.cutout().map(|c| c.target)).unwrap_or(if clip.kind == ClipKind::Image { Target::Product } else { Target::Person })
    }

    pub fn download_mb(&self, target: Target) -> u64 {
        (self.need_mb)(target)
    }

    pub fn is_busy(&self) -> bool {
        self.running.is_some()
    }

    /// Cut out the background of a video clip's used part, or of a picture. When files have to be downloaded first,
    /// the user is asked (see `asking`).
    pub fn start(&mut self, ctx: &Context, project: &Project, clip_id: ClipId, target: Target) -> Result<(), String> {
        if self.is_busy() {
            return Ok(());
        }
        let clip = project.clip(clip_id).ok_or("The clip is gone.")?;
        let asset = clip.asset_id.and_then(|id| project.asset(id)).ok_or("This clip has no file.")?;
        if !matches!(clip.kind, ClipKind::Video | ClipKind::Image) {
            return Err("Only videos and pictures can be cut out.".into());
        }
        self.next_id += 1;
        let job = Job { id: self.next_id, clip: clip_id, target, path: asset.path.clone(), from: clip.in_point, to: clip.out_point, is_picture: clip.kind == ClipKind::Image };
        if self.download_mb(target) > 0 {
            self.asking = Some(job);
        } else {
            self.spawn(ctx, job);
        }
        Ok(())
    }

    /// The user said yes to the download.
    pub fn confirm_download(&mut self, ctx: &Context) {
        if let Some(job) = self.asking.take() {
            self.spawn(ctx, job);
        }
    }

    fn spawn(&mut self, ctx: &Context, job: Job) {
        let (tx, events): (Sender<Event>, Receiver<Event>) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (runner, ctx, worker_job, worker_cancel) = (self.runner.clone(), ctx.clone(), job.clone(), cancel.clone());
        let downloading = self.download_mb(job.target) > 0;
        std::thread::spawn(move || {
            let send = |event: Event| {
                let _ = tx.send(event);
                ctx.request_repaint();
            };
            let result = runner(&worker_job, &worker_cancel, &send);
            send(Event::Finished(result));
        });
        self.running = Some(Running { job, progress: 0.0, downloading, preview: false, cancel, events });
    }

    pub fn cancel(&mut self) {
        self.asking = None;
        if let Some(r) = &self.running {
            r.cancel.store(true, Ordering::SeqCst);
        }
    }

    /// Take what the background work has to say. Returns the job that just ended, if one did.
    pub fn poll(&mut self) -> Option<Ended> {
        let mut ended = None;
        if let Some(r) = &mut self.running {
            while let Ok(event) = r.events.try_recv() {
                match event {
                    Event::Downloading { done, total } => {
                        r.downloading = true;
                        r.progress = if total > 0 { (done as f64 / total as f64) as f32 } else { 0.0 };
                    }
                    Event::Cutting { preview, done, total } => {
                        r.downloading = false;
                        r.preview = preview;
                        let share = if total > 0.0 { (done / total) as f32 } else { 0.0 };
                        r.progress = if preview { 0.85 + share * 0.15 } else { share * 0.85 };
                    }
                    Event::Finished(result) => ended = Some(Ended { job: r.job.clone(), result }),
                }
            }
        }
        if ended.is_some() {
            self.running = None;
        }
        ended
    }
}

/// Put a finished cut-out on its clip (one undo step), or tell the user why it did not work.
pub fn finish(state: &mut AppState, now: f64, ended: Ended) {
    let Ended { job, result } = ended;
    match result {
        Ok(made) => {
            let cutout = match made {
                Made::Video { mask } => Cutout { id: job.id, target: job.target, from: job.from, to: job.to, path: mask },
                Made::Picture { path } => Cutout { id: job.id, target: job.target, from: 0.0, to: 0.0, path },
            };
            state.editor.edit(now, |p, _| set_cutout(p, job.clip, Some(cutout)));
            state.playback.project_changed(&mut state.editor);
            state.toasts.info("The background is cut out.");
        }
        Err(message) => {
            if !message.contains("cancelled") {
                state.toasts.error(format!("Could not cut out the background. {message}"));
            }
        }
    }
}

/// Give the clip a cut-out, or take it off (going back to the original picture).
pub fn set_cutout(p: &mut Project, id: ClipId, cutout: Option<Cutout>) {
    let Some(clip) = p.clip_mut(id) else { return };
    if clip.kind == ClipKind::Video {
        if let Some(t) = &mut clip.transform {
            t.cutout = cutout;
        }
    } else if let Some(o) = &mut clip.overlay {
        o.cutout = cutout;
    }
}

/// Every frame: see how the job is doing and apply a finished one.
pub fn update(state: &mut AppState, now: f64) {
    if let Some(ended) = state.cutouts.poll() {
        finish(state, now, ended);
    }
}

pub fn remove(state: &mut AppState, now: f64, id: ClipId) {
    state.editor.edit(now, |p, _| set_cutout(p, id, None));
    state.playback.project_changed(&mut state.editor);
}

#[cfg(test)]
mod tests {
    use super::*;
    use fv_core::edit::add::{Placement, add_clip_from_asset};
    use fv_core::model::asset::{AssetKind, MediaAsset};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    fn video_state(ctx: &Context) -> (AppState, ClipId) {
        let mut state = AppState::new(ctx);
        let a = state.editor.project.new_asset_id();
        state.editor.project.assets.push(MediaAsset { id: a, kind: AssetKind::Video, has_audio: false, name: "v".into(), path: "C:/v.mp4".into(), fps: 25.0, duration: 10.0, width: 1280, height: 720, size: 1 });
        let clip = add_clip_from_asset(&mut state.editor.project, a, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap();
        state.editor.project.clip_mut(clip).unwrap().in_point = 1.0;
        state.editor.project.clip_mut(clip).unwrap().out_point = 5.0;
        (state, clip)
    }

    fn wait(state: &mut AppState, now: f64) {
        let began = Instant::now();
        while state.cutouts.is_busy() && began.elapsed() < Duration::from_secs(10) {
            update(state, now);
            std::thread::sleep(Duration::from_millis(10));
        }
        update(state, now);
    }

    fn fake(steps: Vec<Event>, result: Result<Made, String>) -> Runner {
        let steps = Arc::new(Mutex::new(steps));
        Arc::new(move |_job, cancel, send| {
            for step in steps.lock().unwrap().iter() {
                if cancel.load(Ordering::SeqCst) {
                    return Err("The cut-out was cancelled.".into());
                }
                send(step.clone());
            }
            result.clone()
        })
    }

    #[test]
    fn a_finished_cutout_is_put_on_the_clip_with_the_used_part_and_can_be_undone() {
        let ctx = Context::default();
        let (mut state, clip) = video_state(&ctx);
        let mask = PathBuf::from("D:/data/cutouts/cut-1.mask.mkv");
        state.cutouts = CutoutManager::with(fake(vec![Event::Cutting { preview: false, done: 5.0, total: 10.0 }], Ok(Made::Video { mask: mask.clone() })), Arc::new(|_| 0));
        state.cutouts.start(&ctx, &state.editor.project, clip, Target::Person).unwrap();
        assert!(state.cutouts.is_busy());
        wait(&mut state, 1.0);
        let c = state.editor.project.clip(clip).unwrap().cutout().cloned().expect("the cut-out was added");
        assert_eq!((c.from, c.to, c.target, c.path), (1.0, 5.0, Target::Person, mask));
        assert!(state.editor.project.clip(clip).unwrap().active_cutout().is_some());

        let now = 50.0;
        assert!(state.editor.undo(now));
        assert!(state.editor.project.clip(clip).unwrap().cutout().is_none(), "one undo takes it off");
    }

    #[test]
    fn progress_counts_the_model_work_as_most_and_the_preview_as_the_end() {
        let ctx = Context::default();
        let (mut state, clip) = video_state(&ctx);
        // a job that never ends by itself, so the numbers can be looked at
        let (hold_tx, hold_rx) = channel::<()>();
        let hold = Arc::new(Mutex::new(hold_rx));
        let runner: Runner = Arc::new(move |_j, _c, send| {
            send(Event::Cutting { preview: false, done: 5.0, total: 10.0 });
            send(Event::Cutting { preview: true, done: 1.0, total: 2.0 });
            let _ = hold.lock().unwrap().recv_timeout(Duration::from_secs(5));
            Ok(Made::Video { mask: "m.mkv".into() })
        });
        state.cutouts = CutoutManager::with(runner, Arc::new(|_| 0));
        state.cutouts.start(&ctx, &state.editor.project, clip, Target::Person).unwrap();
        let began = Instant::now();
        while state.cutouts.running.as_ref().is_some_and(|r| !r.preview) && began.elapsed() < Duration::from_secs(5) {
            let _ = state.cutouts.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        let r = state.cutouts.running.as_ref().unwrap();
        assert!(r.preview && (r.progress - 0.925).abs() < 0.01, "85% + half of the last 15%: {}", r.progress);
        let _ = hold_tx.send(());
        wait(&mut state, 1.0);
        assert!(!state.cutouts.is_busy());
    }

    #[test]
    fn a_download_is_asked_for_first_and_only_a_yes_starts_it() {
        let ctx = Context::default();
        let (mut state, clip) = video_state(&ctx);
        state.cutouts = CutoutManager::with(fake(vec![], Ok(Made::Video { mask: "m.mkv".into() })), Arc::new(|_| 31));
        state.cutouts.start(&ctx, &state.editor.project, clip, Target::Person).unwrap();
        assert!(!state.cutouts.is_busy(), "nothing starts before the yes");
        assert_eq!(state.cutouts.asking.as_ref().map(|j| j.clip), Some(clip));
        assert_eq!(state.cutouts.download_mb(Target::Person), 31);

        state.cutouts.cancel(); // "Not now"
        assert!(state.cutouts.asking.is_none() && !state.cutouts.is_busy());

        state.cutouts.start(&ctx, &state.editor.project, clip, Target::Person).unwrap();
        state.cutouts.confirm_download(&ctx);
        assert!(state.cutouts.is_busy());
        wait(&mut state, 2.0);
        assert!(state.editor.project.clip(clip).unwrap().cutout().is_some());
    }

    #[test]
    fn cancelling_leaves_the_clip_alone_and_failures_are_shown_to_the_user() {
        let ctx = Context::default();
        let (mut state, clip) = video_state(&ctx);
        state.cutouts = CutoutManager::with(Arc::new(|_j, _c, _s| Err("The AI files have not been downloaded yet.".into())), Arc::new(|_| 0));
        state.cutouts.start(&ctx, &state.editor.project, clip, Target::Product).unwrap();
        wait(&mut state, 1.0);
        assert!(state.editor.project.clip(clip).unwrap().cutout().is_none());
        assert!(state.toasts.latest().is_some_and(|t| t.contains("Could not cut out")), "the problem is shown");

        let gate = Arc::new(AtomicBool::new(false));
        let waiting = gate.clone();
        state.cutouts = CutoutManager::with(
            Arc::new(move |_j, cancel, _s| {
                while !cancel.load(Ordering::SeqCst) && !waiting.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err("The cut-out was cancelled.".into())
            }),
            Arc::new(|_| 0),
        );
        state.cutouts.start(&ctx, &state.editor.project, clip, Target::Person).unwrap();
        state.cutouts.cancel();
        wait(&mut state, 1.0);
        gate.store(true, Ordering::SeqCst);
        assert!(!state.cutouts.is_busy() && state.editor.project.clip(clip).unwrap().cutout().is_none(), "cancelled quietly");
    }

    #[test]
    fn a_picture_gets_its_transparent_png_and_the_clip_can_go_back_to_the_original() {
        let ctx = Context::default();
        let mut state = AppState::new(&ctx);
        let a = state.editor.project.new_asset_id();
        state.editor.project.assets.push(MediaAsset { id: a, kind: AssetKind::Image, has_audio: false, name: "p.png".into(), path: "C:/p.png".into(), fps: 0.0, duration: 0.0, width: 100, height: 100, size: 1 });
        let clip = add_clip_from_asset(&mut state.editor.project, a, None, 0.0).unwrap();
        state.cutouts = CutoutManager::with(fake(vec![], Ok(Made::Picture { path: "D:/data/cutouts/cut-9.png".into() })), Arc::new(|_| 0));
        assert_eq!(state.cutouts.target_of(state.editor.project.clip(clip).unwrap()), Target::Product, "pictures start on Product");
        state.cutouts.start(&ctx, &state.editor.project, clip, Target::Product).unwrap();
        wait(&mut state, 1.0);
        let c = state.editor.project.clip(clip).unwrap().cutout().cloned().unwrap();
        assert_eq!(c.path, PathBuf::from("D:/data/cutouts/cut-9.png"));

        remove(&mut state, 9.0, clip);
        assert!(state.editor.project.clip(clip).unwrap().cutout().is_none());
    }
}
