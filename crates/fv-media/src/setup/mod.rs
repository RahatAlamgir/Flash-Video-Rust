//! Getting FFmpeg onto a PC that doesn't have it. The app asks the user first; then this downloads the build
//! into an `ffmpeg` folder next to the app, so it is removed together with the app when it is uninstalled.
//!
//! Safety: the download is checked against the checksum its publisher posts next to it, and only
//! `ffmpeg.exe` and `ffprobe.exe` are taken out of the zip.

mod checks;
mod unpack;

use crate::locate::{app_ffmpeg_folder, find_ffmpeg, forget_found, version_line};
use crate::net;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

pub use unpack::unpack;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Download,
    Verify,
    Unpack,
}

/// What the app shows while this runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub stage: Stage,
    pub done: u64,
    pub total: u64,
}

/// The whole job, into `folder`: download, check, unpack, clean up.
pub fn install_to(folder: &Path, cancel: &AtomicBool, report: &dyn Fn(Progress)) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| format!("Could not create the FFmpeg folder ({}): {e}", folder.display()))?;

    let expected = net::agent()
        .get(checks::HASH_URL)
        .call()
        .map_err(|e| format!("Could not reach the download site. Check your internet connection. ({e})"))?
        .into_string()
        .ok()
        .and_then(|text| checks::parse_hash(&text))
        .ok_or("Could not read the download's checksum.")?;

    let zip_path = folder.join("download.zip.part");
    let result = (|| {
        // Try each address in turn; the first that downloads completely wins.
        let mut last_error = String::new();
        let mut actual = None;
        for url in checks::download_urls() {
            let reporter = |done, total| report(Progress { stage: Stage::Download, done, total });
            match net::download(&url, &zip_path, "FFmpeg", cancel, &reporter) {
                Ok(hash) => {
                    actual = Some(hash);
                    break;
                }
                Err(e) if cancel.load(Ordering::SeqCst) => return Err(e),
                Err(e) => last_error = e,
            }
        }
        let actual = actual.ok_or(last_error)?;
        report(Progress { stage: Stage::Verify, done: 0, total: 0 });
        if actual != expected {
            return Err("The downloaded file did not match its checksum, so it was thrown away.".to_owned());
        }
        unpack(&zip_path, folder, cancel, report)
    })();
    let _ = fs::remove_file(&zip_path); // never leave the big zip behind
    forget_found();
    result
}

/// Download FFmpeg into the app's folder. Returns the version line of the installed program.
pub fn install(cancel: &AtomicBool, report: &dyn Fn(Progress)) -> Result<String, String> {
    let folder = app_ffmpeg_folder().ok_or("Could not find the app folder.")?;
    install_to(&folder, cancel, report)?;
    let path = find_ffmpeg().ok_or("FFmpeg was downloaded but could not be started.")?;
    version_line(&path).ok_or_else(|| "FFmpeg was downloaded but could not be started.".to_owned())
}

/// Used by the installer (`flash-video.exe --install-ffmpeg`, run at the end of the installation): make sure this PC
/// has FFmpeg, downloading it into the app's folder if not. Prints plain progress lines, which the installer shows
/// in its details list. Returns the exit code (0 = FFmpeg is there, 1 = it could not be downloaded).
pub fn install_for_installer() -> i32 {
    if let Some(path) = find_ffmpeg() {
        println!("FFmpeg is already on this PC ({}), nothing to download.", path.display());
        return 0;
    }
    let Some(folder) = app_ffmpeg_folder() else {
        println!("Could not find the app folder.");
        return 1;
    };
    println!("FFmpeg was not found on this PC. Downloading it (about 80 MB)...");

    let last_step = std::cell::Cell::new(u64::MAX);
    let report = |p: Progress| match p.stage {
        Stage::Download if p.total > 0 => {
            // one line for every 10% so the installer's list doesn't fill up
            let step = p.done * 10 / p.total;
            if step != last_step.get() {
                last_step.set(step);
                println!("Downloading FFmpeg: {}% ({:.0} of {:.0} MB)", step * 10, p.done as f64 / 1e6, p.total as f64 / 1e6);
            }
        }
        Stage::Verify => println!("Checking the download..."),
        _ => {}
    };
    match install_to(&folder, &AtomicBool::new(false), &report) {
        Ok(()) => {
            println!("FFmpeg is installed.");
            0
        }
        Err(error) => {
            println!("Could not download FFmpeg now: {error}");
            println!("Flash Video will offer to download it when it starts.");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real download (about 80 MB, needs internet): `cargo test -p fv-media real_download -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_download_installs_working_programs() {
        let dir = std::env::temp_dir().join("flash-video-real-download-test");
        let _ = fs::remove_dir_all(&dir);
        let started = std::time::Instant::now();
        install_to(&dir, &AtomicBool::new(false), &|_| {}).expect("download should work");
        println!("took {:?}", started.elapsed());
        for name in ["ffmpeg.exe", "ffprobe.exe"] {
            let exe = dir.join(name);
            assert!(exe.is_file(), "{name} missing");
            println!("{name}: {:?}", version_line(&exe));
        }
        assert!(!dir.join("download.zip.part").exists(), "the big zip must be removed");
    }
}
