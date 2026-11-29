//! Playing the timeline: the clock, the video layers, the sound.
//!
//! While playing, the sound card's frame counter is the clock; each screen frame the engine works out which
//! clips are active, keeps their decoders running, and shows the newest picture whose time has come.
//! While paused, moving the playhead asks for single pictures (the newest request wins).

mod audio_out;
mod clock;
mod grade;
mod layers;
mod mixer;
mod plan;
mod stills;

use audio_out::AudioOut;
use clock::Clock;
use eframe::egui::Context;
use fv_core::editor::Editor;
use fv_core::ids::ClipId;
use fv_core::model::clip::Clip;
use fv_core::model::project::Project;
use fv_media::decode::{AudioRequest, AudioStream, FfmpegSource, FrameSource};
use layers::{FrameCache, Layer};
use mixer::{Voice, gain_cell, set_gain};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use std::time::Instant;
use stills::{StillJob, StillWorker};

/// The clock starts moving this long after Play is pressed, so decoders can get ready.
const PREROLL_SECONDS: f64 = 0.25;
/// Used for the clock when there is no sound card.
const FALLBACK_RATE: u32 = 48_000;

/// Numbers shown in the debug line (F3).
#[derive(Default, Clone, Copy)]
pub struct Stats {
    /// How long the last scrubbed picture took, in milliseconds.
    pub still_ms: f32,
    pub has_sound_card: bool,
    /// New pictures put on screen while playing (to check that playback keeps up).
    pub frames_shown: u64,
}

pub struct Playback {
    audio: Option<AudioOut>,
    clock: Clock,
    source: Arc<dyn FrameSource>,
    stills: StillWorker,
    layers: HashMap<ClipId, Layer>,
    /// Clips on screen right now, bottom track first.
    visible: Vec<ClipId>,
    cache: FrameCache,
    gains: HashMap<ClipId, Arc<AtomicU32>>,
    /// Clips whose sound was already started in this run (so it is not started twice).
    spawned: HashSet<ClipId>,
    seq: u64,
    wall_start: Instant,
    pub playing: bool,
    pub stats: Stats,
}

impl Playback {
    pub fn new(ctx: &Context) -> Self {
        let audio = AudioOut::open();
        let rate = audio.as_ref().map_or(FALLBACK_RATE, AudioOut::sample_rate);
        let source: Arc<dyn FrameSource> = Arc::new(FfmpegSource);
        Self {
            stats: Stats { has_sound_card: audio.is_some(), ..Stats::default() },
            audio,
            clock: Clock::new(rate),
            stills: StillWorker::spawn(source.clone(), ctx.clone()),
            source,
            layers: HashMap::new(),
            visible: Vec::new(),
            cache: FrameCache::default(),
            gains: HashMap::new(),
            spawned: HashSet::new(),
            seq: 0,
            wall_start: Instant::now(),
            playing: false,
        }
    }

    /// Sound frames played so far (from the sound card, or a wall clock without one).
    fn frames_now(&self) -> u64 {
        match &self.audio {
            // what the card has played, minus what it still holds in its buffer
            Some(a) => a.frames_played().saturating_sub(a.buffer_frames()),
            None => (self.wall_start.elapsed().as_secs_f64() * f64::from(FALLBACK_RATE)) as u64,
        }
    }

    fn frames_for_scheduling(&self) -> u64 {
        match &self.audio {
            Some(a) => a.frames_played(),
            None => self.frames_now(),
        }
    }

    // ---------------------------------------------------------------- controls

    pub fn toggle(&mut self, editor: &mut Editor) {
        if self.playing { self.pause(editor) } else { self.play(editor) }
    }

    pub fn play(&mut self, editor: &mut Editor) {
        let total = editor.project.total_duration();
        if total <= 0.0 {
            return;
        }
        if editor.playhead >= total - 0.03 {
            editor.playhead = 0.0;
        }
        self.start_running(editor.playhead);
    }

    fn start_running(&mut self, from: f64) {
        self.stop_everything();
        // The sound frame the clock counts from. Sound is scheduled against what the card has been given.
        self.clock.run(from, self.frames_for_scheduling(), PREROLL_SECONDS);
        self.playing = true;
        if let Some(a) = &self.audio {
            a.play();
        }
    }

    pub fn pause(&mut self, editor: &mut Editor) {
        if !self.playing {
            return;
        }
        let t = self.clock.time(self.frames_now()).min(editor.project.total_duration());
        editor.playhead = t;
        self.clock.pause(t);
        self.playing = false;
        self.stop_everything();
        if let Some(a) = &self.audio {
            a.pause();
        }
    }

    /// Move the playhead (playing carries on from the new place).
    pub fn seek(&mut self, editor: &mut Editor, to: f64) {
        let to = to.clamp(0.0, editor.project.total_duration().max(0.0));
        editor.playhead = to;
        if self.playing {
            self.start_running(to);
        } else {
            self.clock.pause(to);
        }
    }

    /// The project was edited (moved, cut, deleted, undone...). While playing, everything is set up again from the
    /// playhead so the new arrangement is what plays; while paused the picture follows by itself.
    pub fn project_changed(&mut self, editor: &mut Editor) {
        if self.playing {
            if editor.project.total_duration() <= 0.0 {
                self.pause(editor);
            } else {
                let t = self.clock.time(self.frames_now()).min(editor.project.total_duration());
                editor.playhead = t;
                self.start_running(t);
            }
        }
    }

    /// Stop all decoders and sound (the pictures on screen stay).
    fn stop_everything(&mut self) {
        if let Some(a) = &self.audio {
            a.clear();
        }
        self.gains.clear();
        self.spawned.clear();
        for layer in self.layers.values_mut() {
            layer.stop_stream();
            layer.shown_key = None;
            layer.requested = None;
        }
    }

    // ---------------------------------------------------------------- every screen frame

    pub fn update(&mut self, ctx: &Context, editor: &mut Editor) {
        self.receive_stills(ctx);

        if self.playing {
            let total = editor.project.total_duration();
            let t = self.clock.time(self.frames_now());
            if t >= total {
                editor.playhead = total;
                self.clock.pause(total);
                self.playing = false;
                self.stop_everything();
                if let Some(a) = &self.audio {
                    a.pause();
                }
            } else {
                editor.playhead = t;
                ctx.request_repaint();
            }
        }

        let t = editor.playhead;
        let project = &editor.project;
        let wanted: Vec<(ClipId, u32)> =
            plan::video_clips(project, t, if self.playing { plan::VIDEO_PRELOAD } else { 0.0 }).iter().map(|c| (c.id, c.track)).collect();
        self.layers.retain(|id, _| wanted.iter().any(|(w, _)| w == id));

        self.visible.clear();
        for (id, track) in &wanted {
            let Some(clip) = project.clip(*id) else { continue };
            let Some(asset) = clip.asset_id.and_then(|a| project.asset(a)) else { continue };
            let cutout = clip.active_cutout();
            // the clip got (or lost) an AI cut-out: start over with the right file
            if self.layers.get(id).is_some_and(|l| l.cutout_id != cutout.map(|c| c.id)) {
                self.layers.remove(id);
            }
            let layer = self.layers.entry(*id).or_insert_with(|| Layer::new(*id, *track, asset, cutout));
            layer.track = *track;
            layer.set_grade(ctx, grade::grade_of(clip, (t - clip.start).clamp(0.0, clip.duration())));
            if clip.contains(t) {
                self.visible.push(*id);
            }
            if self.playing {
                let start = clip.source_time_at(t.max(clip.start));
                if layer.follow(ctx, self.source.as_ref(), start, start) {
                    self.stats.frames_shown += 1;
                }
            } else if clip.contains(t) {
                let key = layer.key_of(clip.source_time_at(t));
                scrub(layer, key, clip, &self.stills, &mut self.cache, &mut self.seq, ctx);
            }
        }

        if self.playing {
            self.update_sound(project, t);
        }
    }

    fn receive_stills(&mut self, ctx: &Context) {
        while let Ok(done) = self.stills.done.try_recv() {
            let Some(layer) = self.layers.get_mut(&done.clip) else { continue };
            if layer.requested != Some((done.key, done.seq)) {
                continue; // an old answer: a newer picture was asked for since
            }
            layer.requested = None;
            layer.shown_key = Some(done.key);
            self.stats.still_ms = done.millis;
            if let Ok(frame) = done.result {
                let image = self.cache.insert(layer.asset, done.key, frame.image);
                layer.show(ctx, image);
            }
        }
    }

    // ---------------------------------------------------------------- sound

    fn update_sound(&mut self, project: &Project, t: f64) {
        let Some(audio) = &self.audio else { return };
        for clip in plan::sound_clips(project, t, plan::AUDIO_LOOKAHEAD) {
            if self.spawned.contains(&clip.id) {
                continue;
            }
            self.spawned.insert(clip.id);
            if let Some(voice) = make_voice(project, clip, t, &self.clock, audio.sample_rate(), &mut self.gains) {
                audio.add_voice(voice);
            }
        }
        for (id, cell) in &self.gains {
            if let Some(clip) = project.clip(*id) {
                set_gain(cell, plan::clip_gain(clip, t));
            }
        }
        for id in audio.voice_clips() {
            if project.clip(id).is_none_or(|c| t >= c.end() + 0.5) {
                audio.remove_voice(id);
                self.gains.remove(&id);
            }
        }
    }

    /// How much real sound has been mixed (0 without a sound card).
    pub fn sound_mixed(&self) -> u64 {
        self.audio.as_ref().map_or(0, AudioOut::voice_frames)
    }

    // ---------------------------------------------------------------- for drawing

    #[cfg(test)]
    /// The pictures to draw now, bottom first: picture.
    pub fn visible_layers(&self) -> impl Iterator<Item = &eframe::egui::TextureHandle> {
        self.visible.iter().filter_map(|id| self.layers.get(id)).filter_map(|l| l.texture.as_ref())
    }

    /// The colour of a clip's picture as decoded at (`u`, `v`) (each 0 to 1 across it): for the eyedropper.
    pub fn sample_layer(&self, clip: fv_core::ids::ClipId, u: f32, v: f32) -> Option<[u8; 3]> {
        self.layers.get(&clip)?.sample(u, v)
    }

    /// The picture of one clip on screen now, if it has one.
    pub fn layer_texture(&self, clip: fv_core::ids::ClipId) -> Option<&eframe::egui::TextureHandle> {
        if !self.visible.contains(&clip) {
            return None;
        }
        self.layers.get(&clip).and_then(|l| l.texture.as_ref())
    }

    /// A file was removed from the library: forget its pictures.
    pub fn forget_asset(&mut self, id: fv_core::ids::AssetId) {
        self.cache.forget_asset(id);
    }
}

/// While paused: show the picture for frame `key`, from the cache or by asking for it.
fn scrub(layer: &mut Layer, key: i64, clip: &Clip, stills: &StillWorker, cache: &mut FrameCache, seq: &mut u64, ctx: &Context) {
    if layer.shown_key == Some(key) || layer.requested.is_some_and(|r| r.0 == key) {
        return;
    }
    if let Some(image) = cache.get(layer.asset, key) {
        layer.show(ctx, image);
        layer.shown_key = Some(key);
        layer.requested = None;
        return;
    }
    *seq += 1;
    layer.requested = Some((key, *seq));
    let at = key as f64 / layer.fps();
    stills.request(StillJob { clip: clip.id, seq: *seq, key, request: layer.request_at(at.max(0.0)) });
}

/// Start the sound of a clip: from now (if the clip is already playing) or from its start.
fn make_voice(
    project: &Project,
    clip: &Clip,
    t: f64,
    clock: &Clock,
    sample_rate: u32,
    gains: &mut HashMap<ClipId, Arc<AtomicU32>>,
) -> Option<Voice> {
    let asset = project.asset(clip.asset_id?)?;
    let from = t.max(clip.start);
    let start = clip.source_time_at(from);
    let length = clip.out_point - start;
    if length < 0.01 {
        return None;
    }
    let request = AudioRequest { path: asset.path.clone(), start, length, speed: clip.speed, sample_rate };
    let stream = match AudioStream::start(&request) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("flash-video: could not decode the sound of {}: {e}", asset.path.display());
            return None;
        }
    };
    let gain = gain_cell(plan::clip_gain(clip, from));
    gains.insert(clip.id, gain.clone());
    Some(Voice::new(clip.id, Box::new(stream), clock.frame_for_time(from), gain))
}
#[cfg(test)]
mod tests;
