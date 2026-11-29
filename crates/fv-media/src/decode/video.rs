//! Video pictures through an FFmpeg pipe.

use super::pipe::Piped;
use super::still::take_still;
use super::{Frame, FrameSource, FrameStream, Poll, StreamRequest};
use crate::locate::ffmpeg_command;
use crate::thumbnail::Rgba;
use std::sync::mpsc::TryRecvError;

/// How many decoded pictures may wait in the pipe before FFmpeg is made to wait.
const QUEUE: usize = 6;

/// The FFmpeg-program way of decoding video.
#[derive(Clone, Copy, Debug, Default)]
pub struct FfmpegSource;

/// FFmpeg arguments that decode `request` into raw RGBA pictures of the requested size at a fixed frame rate.
pub(super) fn base_command(request: &StreamRequest) -> Result<std::process::Command, String> {
    let mut command = ffmpeg_command()?;
    command.args(["-v", "error", "-nostdin", "-ss", &format!("{:.4}", request.start.max(0.0))]);
    // A see-through preview (the AI cut-out) is VP9 with an alpha channel, which only the libvpx decoder reads.
    if request.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("webm")) {
        command.args(["-c:v", "libvpx-vp9"]);
    }
    command.arg("-i").arg(&request.path);
    let filter = format!("fps={:.5},scale={}:{}:flags=fast_bilinear", request.fps.max(1.0), request.width, request.height);
    command.args(["-an", "-sn", "-vf", &filter, "-f", "rawvideo", "-pix_fmt", "rgba"]);
    Ok(command)
}

struct PipeStream {
    piped: Piped,
    request: StreamRequest,
    next_index: u64,
    frame_bytes: usize,
}

impl FrameStream for PipeStream {
    fn poll(&mut self) -> Poll {
        match self.piped.pieces.try_recv() {
            Ok(data) if data.len() == self.frame_bytes => {
                let time = self.request.start + self.next_index as f64 / self.request.fps.max(1.0);
                self.next_index += 1;
                Poll::Frame(Frame { time, image: Rgba { width: self.request.width, height: self.request.height, data } })
            }
            Ok(_) => Poll::Ended, // a cut-off last picture
            Err(TryRecvError::Empty) => Poll::Pending,
            Err(TryRecvError::Disconnected) => Poll::Ended,
        }
    }
}

impl FrameSource for FfmpegSource {
    fn open_stream(&self, request: &StreamRequest) -> Result<Box<dyn FrameStream>, String> {
        let frame_bytes = (request.width * request.height * 4) as usize;
        let mut command = base_command(request)?;
        command.arg("-");
        let piped = Piped::spawn(command, frame_bytes, QUEUE)?;
        Ok(Box::new(PipeStream { piped, request: request.clone(), next_index: 0, frame_bytes }))
    }

    fn still(&self, request: &StreamRequest) -> Result<Frame, String> {
        take_still(request)
    }
}
