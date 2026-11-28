//! Editing rules. Each function changes a `Project` and keeps it valid (no overlaps, values in range).
//! They know nothing about the screen, selection or undo: `Editor` adds those.

pub mod add;
pub mod arrange;
pub mod assets;
pub mod delete_duplicate;
pub mod detach_audio;
pub mod keyframes;
pub mod move_clip;
pub mod split;
pub mod tracks_canvas;
pub mod trim;
pub mod update;
