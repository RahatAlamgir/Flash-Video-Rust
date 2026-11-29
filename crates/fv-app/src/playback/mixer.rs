//! Mixing sound: every playing clip is a "voice" that delivers stereo sound pieces; the mixer adds them up.
//! This runs inside the sound card's callback, so it never waits: when a voice has nothing ready it is silent.

use fv_core::ids::ClipId;
use fv_media::decode::AudioStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// Where a voice gets its sound from: pieces of interleaved stereo samples.
pub trait PieceSource: Send {
    /// The next piece if one is ready; `Err(())` when the sound is over.
    #[allow(clippy::result_unit_err)]
    fn try_piece(&mut self) -> Result<Option<Vec<f32>>, ()>;
}

impl PieceSource for AudioStream {
    fn try_piece(&mut self) -> Result<Option<Vec<f32>>, ()> {
        AudioStream::try_piece(self)
    }
}

/// How quickly a voice's volume follows changes (per sound frame); avoids clicks.
const GAIN_SMOOTHING: f32 = 0.002;

pub struct Voice {
    pub clip: ClipId,
    source: Box<dyn PieceSource>,
    piece: Vec<f32>,
    pos: usize,
    /// The sound frame at which this voice's first sample belongs.
    start_frame: u64,
    started: bool,
    pub finished: bool,
    gain: Arc<AtomicU32>,
    current_gain: f32,
}

/// Volume set from the outside (the main thread) and read by the sound card's thread.
pub fn gain_cell(value: f32) -> Arc<AtomicU32> {
    Arc::new(AtomicU32::new(value.to_bits()))
}

pub fn set_gain(cell: &AtomicU32, value: f32) {
    cell.store(value.to_bits(), Ordering::Relaxed);
}

impl Voice {
    pub fn new(clip: ClipId, source: Box<dyn PieceSource>, start_frame: u64, gain: Arc<AtomicU32>) -> Self {
        let current_gain = f32::from_bits(gain.load(Ordering::Relaxed));
        Self { clip, source, piece: Vec::new(), pos: 0, start_frame, started: false, finished: false, gain, current_gain }
    }

    /// The next left / right pair, or None if nothing is ready (or the sound is over).
    fn next_frame(&mut self) -> Option<(f32, f32)> {
        while self.pos + 1 >= self.piece.len() {
            match self.source.try_piece() {
                Ok(Some(piece)) => {
                    self.piece = piece;
                    self.pos = 0;
                }
                Ok(None) => return None,
                Err(()) => {
                    self.finished = true;
                    return None;
                }
            }
        }
        let pair = (self.piece[self.pos], self.piece[self.pos + 1]);
        self.pos += 2;
        Some(pair)
    }
}

#[derive(Default)]
pub struct Mixer {
    pub voices: Vec<Voice>,
    /// Sound frames mixed so far.
    pub frames: u64,
    /// How many voice-frames of real sound were added (0 means nothing was ever audible).
    pub voice_frames: u64,
}

impl Mixer {
    /// Fill `out` (interleaved stereo) with the sum of all voices.
    pub fn fill(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        let frames = (out.len() / 2) as u64;
        let first = self.frames;
        let mut heard = 0u64;
        for voice in &mut self.voices {
            if voice.finished {
                continue;
            }
            let target = f32::from_bits(voice.gain.load(Ordering::Relaxed));
            for i in 0..frames {
                let at = first + i;
                if at < voice.start_frame {
                    continue;
                }
                if !voice.started {
                    // The first sound may arrive late: skip what should already have been played, to stay in sync.
                    let Some(pair) = voice.next_frame() else { break };
                    voice.started = true;
                    let late = at - voice.start_frame;
                    let mut kept = Some(pair);
                    for _ in 0..late {
                        kept = voice.next_frame();
                        if kept.is_none() {
                            break;
                        }
                    }
                    let Some((l, r)) = kept else { continue };
                    add(out, i as usize, l, r, voice, target);
                    heard += 1;
                    continue;
                }
                let Some((l, r)) = voice.next_frame() else { break }; // not ready: silence, try again next time
                add(out, i as usize, l, r, voice, target);
                heard += 1;
            }
        }
        for s in out.iter_mut() {
            *s = s.clamp(-1.0, 1.0);
        }
        self.frames += frames;
        self.voice_frames += heard;
    }
}

fn add(out: &mut [f32], i: usize, l: f32, r: f32, voice: &mut Voice, target: f32) {
    voice.current_gain += (target - voice.current_gain) * GAIN_SMOOTHING;
    out[i * 2] += l * voice.current_gain;
    out[i * 2 + 1] += r * voice.current_gain;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A sound made of pieces that are handed out one at a time.
    struct Pieces(VecDeque<Option<Vec<f32>>>, bool);
    impl PieceSource for Pieces {
        fn try_piece(&mut self) -> Result<Option<Vec<f32>>, ()> {
            match self.0.pop_front() {
                Some(p) => Ok(p),
                None if self.1 => Err(()),
                None => Ok(None),
            }
        }
    }

    fn constant(value: f32, frames: usize) -> Vec<f32> {
        vec![value; frames * 2]
    }

    fn voice(clip: u64, pieces: Vec<Option<Vec<f32>>>, start_frame: u64, gain: f32) -> Voice {
        Voice::new(ClipId(clip), Box::new(Pieces(pieces.into(), true)), start_frame, gain_cell(gain))
    }

    /// Gain smoothing makes volumes arrive gradually; tests use a voice that already is at its target.
    fn mix_one(v: Voice, n: usize) -> Vec<f32> {
        let mut m = Mixer { voices: vec![v], frames: 0, voice_frames: 0 };
        let mut out = vec![0.0; n * 2];
        m.fill(&mut out);
        out
    }

    #[test]
    fn a_voice_waits_for_its_start_frame() {
        let out = mix_one(voice(1, vec![Some(constant(0.5, 100))], 3, 1.0), 6);
        assert_eq!(&out[..6], &[0.0; 6], "three silent frames");
        assert_eq!(&out[6..], &[0.5; 6], "then the sound");
    }

    #[test]
    fn voices_are_added_and_clamped() {
        let mut m = Mixer { voices: vec![voice(1, vec![Some(constant(0.25, 10))], 0, 1.0), voice(2, vec![Some(constant(0.5, 10))], 0, 1.0)], frames: 0, voice_frames: 0 };
        let mut out = vec![0.0; 8];
        m.fill(&mut out);
        assert_eq!(out, vec![0.75; 8]);
        let mut loud = Mixer { voices: vec![voice(1, vec![Some(constant(0.9, 10))], 0, 1.0), voice(2, vec![Some(constant(0.9, 10))], 0, 1.0)], frames: 0, voice_frames: 0 };
        loud.fill(&mut out);
        assert_eq!(out, vec![1.0; 8]);
    }

    #[test]
    fn late_sound_skips_ahead_to_stay_in_sync() {
        // the voice should have started at frame 2, but its sound only arrives when frame 4 is being mixed
        let ramp: Vec<f32> = (0..20).flat_map(|i| [i as f32 / 100.0; 2]).collect();
        let mut m = Mixer { voices: vec![voice(1, vec![None, Some(ramp)], 2, 1.0)], frames: 0, voice_frames: 0 };
        let mut first = vec![0.0; 8]; // frames 0..4: nothing has arrived yet
        m.fill(&mut first);
        assert!(first.iter().all(|&s| s == 0.0));
        let mut second = vec![0.0; 8]; // frames 4..8: sample k belongs at frame 2 + k, so frame 4 plays sample 2
        m.fill(&mut second);
        let expected = [0.02, 0.03, 0.04, 0.05];
        for (i, want) in expected.iter().enumerate() {
            assert!((second[i * 2] - want).abs() < 1e-6, "frame {} should play {want}, got {}", 4 + i, second[i * 2]);
        }
    }

    #[test]
    fn an_empty_moment_is_silence_and_the_sound_carries_on_later() {
        let mut m = Mixer { voices: vec![voice(1, vec![Some(constant(0.5, 2)), None, Some(constant(0.5, 2))], 0, 1.0)], frames: 0, voice_frames: 0 };
        let mut out = vec![0.0; 8];
        m.fill(&mut out);
        assert_eq!(&out[..4], &[0.5; 4]);
        assert_eq!(&out[4..], &[0.0; 4], "nothing ready: silence");
        m.fill(&mut out);
        assert_eq!(&out[..4], &[0.5; 4]);
    }

    #[test]
    fn a_finished_sound_is_marked() {
        let mut m = Mixer { voices: vec![voice(1, vec![Some(constant(0.5, 1))], 0, 1.0)], frames: 0, voice_frames: 0 };
        let mut out = vec![0.0; 8];
        m.fill(&mut out);
        assert!(m.voices[0].finished);
    }

    #[test]
    fn volume_changes_gradually() {
        let gain = gain_cell(0.0);
        let v = Voice::new(ClipId(1), Box::new(Pieces(vec![Some(constant(1.0, 5000))].into(), true)), 0, gain.clone());
        let mut m = Mixer { voices: vec![v], frames: 0, voice_frames: 0 };
        set_gain(&gain, 1.0);
        let mut out = vec![0.0; 2000];
        m.fill(&mut out);
        assert!(out[0] < 0.01, "starts quiet");
        assert!(out[1998] > 0.5, "ends loud, got {}", out[1998]);
        assert!(out.windows(4).all(|w| w[2] >= w[0] - 1e-6), "never jumps back");
    }
}
