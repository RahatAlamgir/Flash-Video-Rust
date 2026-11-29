//! The colours the picker remembers: the last few used ("Recent") and the ones the user saved ("My swatches").
//! They are kept in `data/settings/swatches.json` next to the program, so they survive restarts.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const MAX_RECENT: usize = 6;
pub const MAX_SAVED: usize = 16;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Swatches {
    pub recent: Vec<[u8; 3]>,
    pub saved: Vec<[u8; 3]>,
}

impl Swatches {
    /// A colour was chosen with OK: it goes to the front of Recent (once).
    pub fn used(&mut self, rgb: [u8; 3]) {
        self.recent.retain(|c| *c != rgb);
        self.recent.insert(0, rgb);
        self.recent.truncate(MAX_RECENT);
    }

    /// "+ Save this color". Returns false when it was already saved or there is no room.
    pub fn save(&mut self, rgb: [u8; 3]) -> bool {
        if self.saved.contains(&rgb) || self.saved.len() >= MAX_SAVED {
            return false;
        }
        self.saved.push(rgb);
        true
    }

    pub fn forget(&mut self, rgb: [u8; 3]) {
        self.saved.retain(|c| *c != rgb);
    }
}

pub fn file() -> PathBuf {
    fv_media::data_folder::data_folder("settings").join("swatches.json")
}

/// What is in `path`, or nothing when it is missing or unreadable.
pub fn load(path: &Path) -> Swatches {
    std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

pub fn store(path: &Path, swatches: &Swatches) {
    if let Ok(json) = serde_json::to_vec(swatches) {
        let temp = path.with_extension("tmp");
        if std::fs::write(&temp, json).is_ok() {
            let _ = std::fs::rename(temp, path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_colours_keep_the_newest_first_without_repeats() {
        let mut s = Swatches::default();
        for i in 0..8u8 {
            s.used([i, 0, 0]);
        }
        s.used([5, 0, 0]);
        assert_eq!(s.recent.len(), MAX_RECENT);
        assert_eq!(s.recent[0], [5, 0, 0]);
        assert_eq!(s.recent.iter().filter(|c| **c == [5, 0, 0]).count(), 1);
    }

    #[test]
    fn saved_colours_are_unique_limited_and_removable() {
        let mut s = Swatches::default();
        assert!(s.save([1, 2, 3]));
        assert!(!s.save([1, 2, 3]), "already there");
        for i in 0..40u8 {
            s.save([i, 9, 9]);
        }
        assert_eq!(s.saved.len(), MAX_SAVED);
        s.forget([1, 2, 3]);
        assert!(!s.saved.contains(&[1, 2, 3]));
    }

    #[test]
    fn they_survive_a_restart_and_a_broken_file_gives_nothing() {
        let dir = std::env::temp_dir().join("flash-video-swatches-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("swatches.json");
        let mut s = Swatches::default();
        s.used([9, 8, 7]);
        s.save([1, 1, 1]);
        store(&path, &s);
        assert_eq!(load(&path), s);
        std::fs::write(&path, b"{ nope").unwrap();
        assert_eq!(load(&path), Swatches::default());
        assert_eq!(load(&dir.join("missing.json")), Swatches::default());
    }
}
