//! Which files the app can import, by extension.

use fv_core::model::asset::AssetKind;
use std::path::Path;

pub const VIDEO_EXTENSIONS: [&str; 15] =
    ["mp4", "m4v", "mov", "mkv", "avi", "webm", "wmv", "flv", "mpg", "mpeg", "ts", "mts", "m2ts", "3gp", "ogv"];
pub const AUDIO_EXTENSIONS: [&str; 9] = ["mp3", "wav", "m4a", "aac", "ogg", "oga", "opus", "flac", "wma"];
pub const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];

/// Lower-case extension of a path ("" if none).
pub fn extension_of(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// What kind of media a file is, judging by its extension (None = not supported).
pub fn kind_of_path(path: &Path) -> Option<AssetKind> {
    let ext = extension_of(path);
    if VIDEO_EXTENSIONS.contains(&ext.as_str()) {
        Some(AssetKind::Video)
    } else if AUDIO_EXTENSIONS.contains(&ext.as_str()) {
        Some(AssetKind::Audio)
    } else if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        Some(AssetKind::Image)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_found_by_extension_ignoring_case() {
        assert_eq!(kind_of_path(Path::new("C:/a/Clip.MKV")), Some(AssetKind::Video));
        assert_eq!(kind_of_path(Path::new("song.flac")), Some(AssetKind::Audio));
        assert_eq!(kind_of_path(Path::new("pic.JPeG")), Some(AssetKind::Image));
        assert_eq!(kind_of_path(Path::new("notes.txt")), None);
        assert_eq!(kind_of_path(Path::new("noextension")), None);
    }
}
