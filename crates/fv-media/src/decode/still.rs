//! One picture from a video (for scrubbing while paused).

use super::video::base_command;
use super::{Frame, StreamRequest};
use crate::thumbnail::Rgba;
use std::process::Stdio;

pub fn take_still(request: &StreamRequest) -> Result<Frame, String> {
    let mut command = base_command(request)?;
    command.args(["-frames:v", "1", "-"]).stdout(Stdio::piped()).stderr(Stdio::piped());
    let output = command.output().map_err(|e| format!("Could not start FFmpeg: {e}"))?;
    let expected = (request.width * request.height * 4) as usize;
    if output.stdout.len() != expected {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if message.is_empty() { "No picture at that time.".into() } else { message });
    }
    Ok(Frame { time: request.start, image: Rgba { width: request.width, height: request.height, data: output.stdout } })
}
