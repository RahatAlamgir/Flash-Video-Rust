//! The sound card: one output stream that runs the mixer.

use super::mixer::{Mixer, Voice};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

pub struct AudioOut {
    stream: Stream,
    mixer: Arc<Mutex<Mixer>>,
    played: Arc<AtomicU64>,
    /// How many sound frames the card holds in its buffer (roughly the delay between mixing and hearing).
    buffer_frames: Arc<AtomicU64>,
    sample_rate: u32,
}

fn lock(mixer: &Mutex<Mixer>) -> MutexGuard<'_, Mixer> {
    mixer.lock().unwrap_or_else(|e| e.into_inner())
}

impl AudioOut {
    /// Open the default sound card. None if there is none (playback then runs without sound).
    pub fn open() -> Option<Self> {
        let device = cpal::default_host().default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let sample_rate = config.sample_rate;

        let mixer = Arc::new(Mutex::new(Mixer::default()));
        let played = Arc::new(AtomicU64::new(0));
        let buffer_frames = Arc::new(AtomicU64::new(0));
        let (m, p, b) = (mixer.clone(), played.clone(), buffer_frames.clone());
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, config, m, p, b),
            SampleFormat::I16 => build::<i16>(&device, config, m, p, b),
            SampleFormat::U16 => build::<u16>(&device, config, m, p, b),
            SampleFormat::I32 => build::<i32>(&device, config, m, p, b),
            SampleFormat::F64 => build::<f64>(&device, config, m, p, b),
            _ => None,
        }?;
        Some(Self { stream, mixer, played, buffer_frames, sample_rate })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Sound frames played so far (the playback clock).
    pub fn frames_played(&self) -> u64 {
        self.played.load(Ordering::Relaxed)
    }

    pub fn buffer_frames(&self) -> u64 {
        self.buffer_frames.load(Ordering::Relaxed)
    }

    pub fn play(&self) {
        let _ = self.stream.play();
    }

    pub fn pause(&self) {
        let _ = self.stream.pause();
    }

    pub fn add_voice(&self, voice: Voice) {
        lock(&self.mixer).voices.push(voice);
    }

    pub fn remove_voice(&self, clip: fv_core::ids::ClipId) {
        lock(&self.mixer).voices.retain(|v| v.clip != clip);
    }

    pub fn clear(&self) {
        lock(&self.mixer).voices.clear();
    }

    /// How much real sound has been mixed so far (0 = nothing was ever audible).
    pub fn voice_frames(&self) -> u64 {
        lock(&self.mixer).voice_frames
    }

    pub fn voice_clips(&self) -> Vec<fv_core::ids::ClipId> {
        lock(&self.mixer).voices.iter().map(|v| v.clip).collect()
    }
}

fn build<T>(device: &Device, config: StreamConfig, mixer: Arc<Mutex<Mixer>>, played: Arc<AtomicU64>, buffer_frames: Arc<AtomicU64>) -> Option<Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels).max(1);
    let mut scratch: Vec<f32> = Vec::new();
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let frames = data.len() / channels;
                scratch.resize(frames * 2, 0.0);
                lock(&mixer).fill(&mut scratch);
                for (i, frame) in data.chunks_mut(channels).enumerate() {
                    let (l, r) = (scratch[i * 2], scratch[i * 2 + 1]);
                    for (c, sample) in frame.iter_mut().enumerate() {
                        let value = match (channels, c) {
                            (1, _) => (l + r) / 2.0,
                            (_, 0) => l,
                            (_, 1) => r,
                            _ => 0.0,
                        };
                        *sample = T::from_sample(value);
                    }
                }
                played.fetch_add(frames as u64, Ordering::Relaxed);
                buffer_frames.store(frames as u64, Ordering::Relaxed);
            },
            |e| eprintln!("flash-video: sound card error: {e}"),
            None,
        )
        .ok()
}
