//! Decoding video and sound for the preview.
//!
//! Video and sound are read by running the FFmpeg program and receiving raw pictures / samples through a pipe.
//! Everything the app needs goes through the `FrameSource` trait, so this can later be swapped for the FFmpeg
//! libraries (`ffmpeg-next`) without touching the rest of the app, if scrubbing turns out too slow.

mod audio;
mod pipe;
mod still;
mod video;

use crate::thumbnail::Rgba;
use std::path::PathBuf;

pub use audio::{AudioRequest, AudioStream, speed_filter};
pub use video::FfmpegSource;

/// One decoded picture and the moment of the source file it shows (seconds).
#[derive(Clone, Debug)]
pub struct Frame {
    pub time: f64,
    pub image: Rgba,
}

/// What to decode: a file, from where, at which frame rate and picture size.
#[derive(Clone, Debug)]
pub struct StreamRequest {
    pub path: PathBuf,
    /// Seconds into the source file where the stream starts.
    pub start: f64,
    /// Frames per second of the source (frame `n` shows `start + n / fps`).
    pub fps: f64,
    /// Size of the pictures to deliver.
    pub width: u32,
    pub height: u32,
}

/// What a stream says when asked for the next picture.
pub enum Poll {
    Frame(Frame),
    /// Nothing ready yet (the decoder is still working).
    Pending,
    /// The stream is over (end of file, or it failed).
    Ended,
}

/// A running video decoder that delivers pictures in order, as fast as they are taken.
pub trait FrameStream: Send {
    fn poll(&mut self) -> Poll;
}

/// Where video pictures come from.
pub trait FrameSource: Send + Sync {
    /// Start decoding from `request.start`.
    fn open_stream(&self, request: &StreamRequest) -> Result<Box<dyn FrameStream>, String>;
    /// One picture at `request.start` (for scrubbing while paused).
    fn still(&self, request: &StreamRequest) -> Result<Frame, String>;
}
