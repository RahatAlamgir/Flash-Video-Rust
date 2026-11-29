//! Starts FFmpeg, reports progress to the interface, and supports cancelling.

use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;


use super::encoders::{is_gpu, video_args};
use super::ffmpeg::{find_ffmpeg, find_ffprobe, has_audio, hide_window, measure_noise_level};
use super::graph::{build, matte_inputs, sorted_items, ClipAudio, Item};
use super::request::ExportRequest;

/// Used when a clip's background noise level can't be measured.
const DEFAULT_NOISE_FLOOR_DB: f64 = -45.0;

/// A folder of temporary pictures (the text overlays) that is deleted when this is dropped.
pub struct TempFiles {
    dir: Option<PathBuf>,
}

impl TempFiles {
    fn new() -> Self {
        TempFiles { dir: None }
    }

    /// Saves PNG bytes into the temporary folder (created on first use) and returns the file path.
    fn save_png(&mut self, index: usize, bytes: &[u8]) -> Result<String, String> {
        let dir = match &self.dir {
            Some(dir) => dir.clone(),
            None => {
                let unique = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos());
                let dir = std::env::temp_dir().join(format!("flash-video-{}-{unique}", std::process::id()));
                std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create a temporary folder: {e}"))?;
                self.dir = Some(dir.clone());
                dir
            }
        };
        let path = dir.join(format!("text-{index}.png"));
        std::fs::write(&path, bytes).map_err(|e| format!("Could not save a text picture: {e}"))?;
        Ok(path.to_string_lossy().into_owned())
    }
}

impl Drop for TempFiles {
    fn drop(&mut self) {
        if let Some(dir) = &self.dir {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// Builds the full FFmpeg command line for a request. Keep the returned `TempFiles` alive until FFmpeg finishes.
pub fn build_command(request: &ExportRequest) -> Result<(Command, TempFiles), String> {
    request.validate()?;
    let ffmpeg = find_ffmpeg().ok_or("FFmpeg was not found. Install it with: winget install Gyan.FFmpeg")?;
    let ffprobe = find_ffprobe().ok_or("FFprobe was not found next to FFmpeg.")?;

    let items = sorted_items(request);
    let mut temp = TempFiles::new();

    // For every item: the file FFmpeg reads for it, and (for video clips) what its sound is like.
    let mut overlay_files: Vec<Option<String>> = Vec::new();
    let mut audio: Vec<ClipAudio> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match item {
            Item::Video(clip) => {
                // A clip whose sound was detached plays none; it is not even looked at.
                let present = !clip.mute_audio && has_audio(&ffprobe, &clip.path);
                // Noise removal needs to know how loud the background noise is, so listen to the clip first.
                let noise_floor_db = if present && clip.denoise > 0 {
                    measure_noise_level(&ffmpeg, &clip.path, clip.in_point, clip.out_point - clip.in_point)
                        .map_or(DEFAULT_NOISE_FLOOR_DB, |level| (level + 4.0).clamp(-80.0, -25.0))
                } else {
                    DEFAULT_NOISE_FLOOR_DB
                };
                audio.push(ClipAudio { present, noise_floor_db });
                overlay_files.push(None);
            }
            Item::Overlay(overlay) => {
                let file = match (&overlay.png, &overlay.image_path) {
                    (Some(png), _) => temp.save_png(index, png)?,
                    (None, Some(path)) => path.clone(),
                    (None, None) => return Err("An overlay has no picture.".into()),
                };
                audio.push(ClipAudio { present: false, noise_floor_db: DEFAULT_NOISE_FLOOR_DB });
                overlay_files.push(Some(file));
            }
        }
    }
    let graph = build(request, &items, &audio);

    let mut command = Command::new(ffmpeg);
    command.args(["-y", "-hide_banner", "-loglevel", "error", "-nostats", "-progress", "pipe:1"]);
    let gpu = is_gpu(&request.encoder);
    for (item, file) in items.iter().zip(&overlay_files) {
        match (item, file) {
            (Item::Video(clip), _) => {
                if clip.audio_only {
                    command.arg("-vn"); // only the sound is needed, so don't decode the picture
                } else if gpu {
                    // With a graphics card selected, let it help decode too (falls back to the CPU if it can't).
                    command.args(["-hwaccel", "auto"]);
                }
                command
                    .args(["-ss", &format!("{:.6}", clip.in_point)])
                    .args(["-t", &format!("{:.6}", clip.out_point - clip.in_point)])
                    .args(["-i", &clip.path]);
            }
            // A still picture is repeated for as long as the overlay lasts.
            (Item::Overlay(overlay), Some(path)) => {
                command
                    .args(["-loop", "1", "-framerate", &request.fps.to_string()])
                    .args(["-t", &format!("{:.6}", overlay.duration)])
                    .args(["-i", path]);
            }
            (Item::Overlay(_), None) => return Err("An overlay has no picture.".into()),
        }
    }
    // The cut-out masks, after all the items (the graph refers to them by number, see `matte_inputs`).
    for (item, input) in items.iter().zip(matte_inputs(&items)) {
        if let (Item::Video(clip), Some(_)) = (item, input) {
            let matte = clip.matte.as_ref().ok_or("A cut-out has no mask.")?;
            command
                .args(["-ss", &format!("{:.6}", (clip.in_point - matte.from).max(0.0))])
                .args(["-t", &format!("{:.6}", clip.out_point - clip.in_point)])
                .args(["-i", &matte.path]);
        }
    }
    command.args(["-filter_complex", &graph.filter]);
    command.args(["-map", graph.video_label]);
    match graph.audio_label {
        Some(label) => command.args(["-map", label]).args(["-c:a", "aac", "-b:a", "192k"]),
        None => command.arg("-an"),
    };
    command.args(video_args(&request.encoder, request.crf));
    command.args(["-pix_fmt", "yuv420p"]);
    if request.format == "mp4" {
        command.args(["-movflags", "+faststart"]);
    }
    command.args(["-t", &format!("{:.6}", request.total_duration())]);
    command.arg(&request.output_path);

    hide_window(&mut command);
    Ok((command, temp))
}

/// What a running export tells the program.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// `percent` 0 to 100; `seconds` of video made so far.
    Progress { percent: f64, seconds: f64 },
    Finished { ok: bool, cancelled: bool, error: Option<String>, path: String },
}

/// An export running in the background. Poll `events`; `cancel` stops it.
pub struct ExportJob {
    child: Arc<Mutex<Option<Child>>>,
    cancelled: Arc<AtomicBool>,
    pub events: Receiver<Event>,
}

impl ExportJob {
    /// Starts the export in the background. `wake` is called whenever there is something new in `events`.
    pub fn start(request: ExportRequest, wake: impl Fn() + Send + 'static) -> Result<ExportJob, String> {
        // `temp_files` holds the pictures FFmpeg reads; it is kept alive until the export ends.
        let (mut command, temp_files) = build_command(&request)?;
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|e| format!("Could not start FFmpeg: {e}"))?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let child = Arc::new(Mutex::new(Some(child)));
        let cancelled = Arc::new(AtomicBool::new(false));
        let (tx, events) = mpsc::channel();

        let total = request.total_duration();
        let path = request.output_path.clone();
        // Collect FFmpeg's error text so we can show it if something goes wrong.
        let error_reader = thread::spawn(move || {
            let mut text = String::new();
            if let Some(mut err) = stderr {
                let _ = err.read_to_string(&mut text);
            }
            text
        });
        let (child_for_thread, cancelled_for_thread) = (child.clone(), cancelled.clone());
        thread::spawn(move || {
            let _temp_files = temp_files; // deleted when this thread ends
            if let Some(out) = stdout {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if let Some(micros) = line.strip_prefix("out_time_us=").and_then(|v| v.trim().parse::<i64>().ok()) {
                        let seconds = (micros.max(0) as f64) / 1_000_000.0;
                        let percent = if total > 0.0 { (seconds / total * 100.0).clamp(0.0, 100.0) } else { 0.0 };
                        let _ = tx.send(Event::Progress { percent, seconds });
                        wake();
                    }
                }
            }
            let child = child_for_thread.lock().ok().and_then(|mut guard| guard.take());
            let success = child.map(|mut c| c.wait().map(|s| s.success()).unwrap_or(false)).unwrap_or(false);
            let cancelled = cancelled_for_thread.load(Ordering::SeqCst);
            let stderr_text = error_reader.join().unwrap_or_default();
            if !success || cancelled {
                let _ = std::fs::remove_file(&path);
            }
            let error = (!success && !cancelled).then(|| {
                let text = stderr_text.trim();
                if text.is_empty() { "FFmpeg stopped unexpectedly.".to_owned() } else { text.to_owned() }
            });
            let _ = tx.send(Event::Finished { ok: success && !cancelled, cancelled, error, path });
            wake();
        });
        Ok(ExportJob { child, cancelled, events })
    }

    /// Stops the export. A `Finished` event with `cancelled` follows.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.child.lock()
            && let Some(child) = guard.as_mut()
        {
            let _ = child.kill();
        }
    }
}
