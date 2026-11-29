//! Flash Video media: everything that talks to FFmpeg or the file system for media.
//!
//! - `locate`      find FFmpeg (app folder, PATH, winget)
//! - `setup`       download FFmpeg when the PC has none (checksum-checked)
//! - `probe`       read a file's length, size, frame rate, sound
//! - `thumbnail`   small pictures for the media panel
//! - `decode`      video pictures and sound for the preview (FFmpeg pipes)
//! - `visuals`     film strips and waveforms for the timeline
//! - `kinds`       which file types can be imported
//! - `net`, `data_folder`, `hide`  shared helpers

pub mod data_folder;
pub mod decode;
pub mod hide;
pub mod kinds;
pub mod locate;
pub mod net;
pub mod probe;
pub mod setup;
pub mod thumbnail;
pub mod visuals;
