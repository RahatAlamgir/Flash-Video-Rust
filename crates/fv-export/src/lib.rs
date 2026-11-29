//! Export: turns the project into an FFmpeg command and runs it.
//!
//!  - `from_project.rs`  the project and the export choices become an `ExportRequest`
//!  - `request.rs`       what the export needs to know, in seconds and output pixels
//!  - `graph.rs`         turns it into an FFmpeg filter graph (has unit tests)
//!  - `overlay_graph.rs` text / shape / picture overlays and their animations (must match the preview)
//!  - `animation.rs`, `keyframes.rs`, `picture.rs`, `look.rs`, `chain.rs`  pieces of the graph
//!  - `ffmpeg.rs`        simple questions to FFmpeg
//!  - `encoders.rs`      CPU and graphics-card encoders (detects which work)
//!  - `runner.rs`        runs FFmpeg, reports progress, handles cancel

mod animation;
pub mod from_project;
mod chain;
pub mod encoders;
pub mod ffmpeg;
mod graph;
mod keyframes;
pub mod look;
mod overlay_graph;
mod picture;
pub mod request;
pub mod runner;

pub use from_project::{ExportSettings, Format, Quality, Resolution, build_request};
pub use request::ExportRequest;
pub use runner::{Event, ExportJob, build_command};
