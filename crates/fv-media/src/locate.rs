//! Finding FFmpeg on this PC.
//!
//! Order: the `FV_FFMPEG_DIR` folder (for development and tests), the `ffmpeg` folder next to the app,
//! the PATH, then the folder where `winget install Gyan.FFmpeg` puts it.

use crate::hide::hide_window;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

/// Programs found earlier (so we don't start `ffmpeg -version` every time).
static FOUND: Mutex<[Option<PathBuf>; 2]> = Mutex::new([None, None]);

pub fn find_ffmpeg() -> Option<PathBuf> {
    locate("ffmpeg", 0)
}

pub fn find_ffprobe() -> Option<PathBuf> {
    locate("ffprobe", 1)
}

/// Forget what was found (after FFmpeg was downloaded or removed).
pub fn forget_found() {
    *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = [None, None];
}

/// The folder next to the app where the app's own copy of the program folders live: `<app folder>`.
pub fn app_folder() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
}

/// The `ffmpeg` folder next to the app. FFmpeg is downloaded here when the PC has none, so uninstalling
/// the app takes it away too.
pub fn app_ffmpeg_folder() -> Option<PathBuf> {
    Some(app_folder()?.join("ffmpeg"))
}

fn locate(name: &str, slot: usize) -> Option<PathBuf> {
    if let Some(path) = FOUND.lock().unwrap_or_else(|e| e.into_inner())[slot].clone()
        && (path.is_file() || path == Path::new(name)) {
            return Some(path);
        }
    let found = search(name)?;
    FOUND.lock().unwrap_or_else(|e| e.into_inner())[slot] = Some(found.clone());
    Some(found)
}

fn search(name: &str) -> Option<PathBuf> {
    let exe = format!("{name}.exe");
    let candidates = [
        std::env::var_os("FV_FFMPEG_DIR").map(|d| PathBuf::from(d).join(&exe)),
        app_ffmpeg_folder().map(|d| d.join(&exe)),
    ];
    if let Some(own) = candidates.into_iter().flatten().find(|p| p.is_file()) {
        return Some(own);
    }
    if runs_ok(Path::new(name)) {
        return Some(PathBuf::from(name));
    }
    let packages = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Microsoft").join("WinGet").join("Packages");
    for package in std::fs::read_dir(packages).ok()?.flatten() {
        if !package.file_name().to_string_lossy().starts_with("Gyan.FFmpeg") {
            continue;
        }
        for build in std::fs::read_dir(package.path()).ok()?.flatten() {
            let candidate = build.path().join("bin").join(&exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn runs_ok(program: &Path) -> bool {
    let mut command = Command::new(program);
    command.arg("-version").stdout(Stdio::null()).stderr(Stdio::null());
    hide_window(&mut command);
    command.status().map(|s| s.success()).unwrap_or(false)
}

/// First line of `ffmpeg -version`, e.g. "ffmpeg version 9.0 ...".
pub fn version_line(ffmpeg: &Path) -> Option<String> {
    let mut command = Command::new(ffmpeg);
    command.arg("-version");
    hide_window(&mut command);
    let output = command.output().ok()?;
    String::from_utf8_lossy(&output.stdout).lines().next().map(str::to_owned)
}

/// A ready-to-use `ffmpeg` command (no console window, no stdin), or an error if FFmpeg is missing.
pub fn ffmpeg_command() -> Result<Command, String> {
    let path = find_ffmpeg().ok_or("FFmpeg was not found.")?;
    let mut command = Command::new(path);
    command.stdin(Stdio::null());
    hide_window(&mut command);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_folders_are_next_to_the_program() {
        let folder = app_ffmpeg_folder().unwrap();
        assert!(folder.ends_with("ffmpeg"));
        assert_eq!(folder.parent(), app_folder().as_deref());
    }
}
