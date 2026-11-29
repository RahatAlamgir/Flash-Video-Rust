//! The playback clock. While playing, time comes from how many sound frames the sound card has played, so
//! sound and picture can never drift apart. (Without a sound card, a wall clock stands in.)

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Paused { at: f64 },
    /// Time `t0` is reached when the counter hits `origin_frames`.
    Running { t0: f64, origin_frames: u64 },
}

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    rate: f64,
    state: State,
}

impl Clock {
    pub fn new(sample_rate: u32) -> Self {
        Self { rate: f64::from(sample_rate), state: State::Paused { at: 0.0 } }
    }

    pub fn pause(&mut self, at: f64) {
        self.state = State::Paused { at };
    }

    /// Start at time `t0`. The clock begins moving `preroll` seconds from now, which gives the decoders time to
    /// get their first pictures and sound ready.
    pub fn run(&mut self, t0: f64, frames_now: u64, preroll: f64) {
        self.state = State::Running { t0, origin_frames: frames_now + (preroll * self.rate) as u64 };
    }

    /// The current time, given how many sound frames have been played so far.
    pub fn time(&self, frames_now: u64) -> f64 {
        match self.state {
            State::Paused { at } => at,
            State::Running { t0, origin_frames } => t0 + frames_now.saturating_sub(origin_frames) as f64 / self.rate,
        }
    }

    /// The sound frame at which timeline time `time` will be played (for scheduling sound).
    pub fn frame_for_time(&self, time: f64) -> u64 {
        match self.state {
            State::Paused { .. } => 0,
            State::Running { t0, origin_frames } => (origin_frames as f64 + (time - t0) * self.rate).max(0.0) as u64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paused_time_stands_still() {
        let mut c = Clock::new(48000);
        c.pause(3.5);
        assert_eq!(c.time(0), 3.5);
        assert_eq!(c.time(1_000_000), 3.5);
    }

    #[test]
    fn running_time_follows_the_sound_frames_after_the_preroll() {
        let mut c = Clock::new(48000);
        c.run(10.0, 96_000, 0.25); // origin at frame 96000 + 12000
        assert_eq!(c.time(96_000), 10.0);
        assert_eq!(c.time(108_000), 10.0, "still in the pre-roll");
        assert_eq!(c.time(108_000 + 48_000), 11.0);
    }

    #[test]
    fn sound_is_scheduled_on_the_same_timeline() {
        let mut c = Clock::new(48000);
        c.run(10.0, 0, 0.0);
        assert_eq!(c.frame_for_time(10.0), 0);
        assert_eq!(c.frame_for_time(12.5), 120_000);
        assert_eq!(c.frame_for_time(5.0), 0, "before the start: clamped");
    }
}
