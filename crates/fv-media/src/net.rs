//! Downloading a file for the user (FFmpeg, the AI models). Every download is checked the same way:
//! it can be cancelled, it reports how far it got, and it returns the file's SHA-256 so the caller can
//! compare it with the checksum the publisher gives.

use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(40)).build()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Download `url` into `dest`. `what` is a name for error messages ("FFmpeg"). `report(done, total)` is told how
/// far it is (total is 0 when the server doesn't say). Stops with an error as soon as `cancel` is set.
/// Returns the SHA-256 of what was written.
pub fn download(url: &str, dest: &Path, what: &str, cancel: &AtomicBool, report: &dyn Fn(u64, u64)) -> Result<String, String> {
    let response = agent()
        .get(url)
        .call()
        .map_err(|e| format!("Could not download {what}. Check your internet connection. ({e})"))?;
    let total: u64 = response.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);

    let mut reader = response.into_reader();
    let mut file = File::create(dest).map_err(|e| format!("Could not write to the app folder: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let (mut done, mut last_report) = (0u64, Instant::now());

    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err("The download was cancelled.".into());
        }
        let n = reader.read(&mut buffer).map_err(|e| format!("The download was interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        file.write_all(&buffer[..n]).map_err(|e| format!("Could not write to the app folder: {e}"))?;
        done += n as u64;
        if last_report.elapsed() >= Duration::from_millis(150) {
            report(done, total);
            last_report = Instant::now();
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    report(done, total.max(done));
    Ok(hex(&hasher.finalize()))
}
