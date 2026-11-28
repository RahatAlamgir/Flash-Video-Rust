//! Flash Video core: the project data and every editing rule. No UI, no FFmpeg, no files.
//! Everything here can be tested without a window.
//!
//! - `model`     plain data (project, clips, styles, keyframes)
//! - `timeline`  clip timing, neighbours, placement and snapping
//! - `motion`    animations, keyframe values and fades (shared by preview and export)
//! - `edit`      editing rules (add, move, trim, split, delete, duplicate, detach audio, arrange, keyframes...)
//! - `history`   undo / redo
//! - `editor`    project + history + selection + playhead, what the UI holds

pub mod edit;
pub mod editor;
pub mod history;
pub mod ids;
pub mod model;
pub mod motion;
pub mod sanitize;
pub mod timeline;
pub mod util;

#[cfg(test)]
mod test_support;
