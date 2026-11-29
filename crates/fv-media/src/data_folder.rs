//! Where the app keeps the files it makes (cut-outs, AI models, recovery file). They live in a `data` folder
//! next to the app, so uninstalling the app removes them too. If that folder can't be written (a read-only
//! install), the temp folder is used instead.

use crate::locate::app_folder;
use std::path::PathBuf;

/// The folder `data/<name>`, created if needed.
pub fn data_folder(name: &str) -> PathBuf {
    if let Some(folder) = app_folder().map(|f| f.join("data").join(name))
        && std::fs::create_dir_all(&folder).is_ok() {
            return folder;
        }
    let fallback = std::env::temp_dir().join(format!("flash-video-{name}"));
    let _ = std::fs::create_dir_all(&fallback);
    fallback
}
