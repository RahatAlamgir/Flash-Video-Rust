//! A running FFmpeg process whose output is read on a helper thread.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread::JoinHandle;

use crate::hide::hide_window;

/// An FFmpeg process that is killed when this is dropped. Output arrives as pieces of `piece_size` bytes
/// (the last one may be shorter) through a channel that holds at most `queue` pieces: when the receiver is slow,
/// FFmpeg waits instead of running ahead.
pub struct Piped {
    child: Child,
    pub pieces: Receiver<Vec<u8>>,
    reader: Option<JoinHandle<()>>,
}

impl Piped {
    pub fn spawn(mut command: Command, piece_size: usize, queue: usize) -> Result<Self, String> {
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        hide_window(&mut command);
        let mut child = command.spawn().map_err(|e| format!("Could not start FFmpeg: {e}"))?;
        let mut stdout = child.stdout.take().ok_or("FFmpeg gave no output.")?;
        let (tx, pieces) = sync_channel::<Vec<u8>>(queue);
        let reader = std::thread::Builder::new()
            .name("fv-pipe".into())
            .spawn(move || {
                loop {
                    let mut piece = vec![0u8; piece_size];
                    let mut filled = 0;
                    while filled < piece_size {
                        match stdout.read(&mut piece[filled..]) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => filled += n,
                        }
                    }
                    if filled == 0 {
                        return; // end of output
                    }
                    piece.truncate(filled);
                    let last = filled < piece_size;
                    if tx.send(piece).is_err() || last {
                        return;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { child, pieces, reader: Some(reader) })
    }
}

impl Drop for Piped {
    fn drop(&mut self) {
        let _ = self.child.kill(); // makes the reader thread see the end of the output
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            // The reader may be blocked sending into a full channel: dropping `pieces` first would free it,
            // but the field is dropped after this function, so just don't wait for it here.
            drop(reader);
        }
    }
}
