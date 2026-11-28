//! Undo and redo (up to 20 steps). A step is one thing the user did:
//!  - a drag, resize or slider movement is ONE step, however many tiny changes it makes
//!  - a menu click or a key press is one step
//!  - typing in a text box is merged into one step
//!
//! What is remembered: the clips, the tracks, the canvas and the media library. Selection, the playhead
//! and zoom are not. Importing media is not a step of its own (undoing never un-imports a file).

use crate::model::asset::MediaAsset;
use crate::model::canvas::Canvas;
use crate::model::clip::Clip;
use crate::model::project::Project;

pub const MAX_UNDO_STEPS: usize = 20;
/// Typing that pauses for longer than this (seconds) starts a new step.
pub const TYPING_MERGE_SECONDS: f64 = 1.0;

/// What kind of change ended a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Normal,
    /// Typing in a text box: steps close together are merged.
    Typing,
}

#[derive(Clone, Debug)]
struct Snapshot {
    clips: Vec<Clip>,
    track_count: u32,
    canvas: Option<Canvas>,
    assets: Vec<MediaAsset>,
}

impl Snapshot {
    fn of(p: &Project) -> Self {
        Self { clips: p.clips.clone(), track_count: p.track_count, canvas: p.canvas, assets: p.assets.clone() }
    }

    /// Did anything the user would call a change happen between two snapshots?
    fn same_content(&self, other: &Self) -> bool {
        self.clips == other.clips && self.track_count == other.track_count && self.canvas == other.canvas
    }
}

#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// The state from before the step that is in progress.
    pending: Option<Snapshot>,
    last_commit_time: f64,
    last_commit_was_typing: bool,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    /// Call right BEFORE changing the project (at the start of an action or a drag). Does nothing if a step is
    /// already in progress, so a drag that changes the project many times stays one step.
    pub fn begin_step(&mut self, p: &Project) {
        if self.pending.is_none() {
            self.pending = Some(Snapshot::of(p));
        }
    }

    /// Call when the action or drag is finished. `now` is seconds from any steady clock.
    pub fn end_step(&mut self, p: &Project, kind: StepKind, now: f64) {
        let Some(before) = self.pending.take() else { return };
        let after = Snapshot::of(p);

        // Nothing changed, or only new media was added (not worth a step of its own).
        let assets_kept = before.assets.iter().all(|a| after.assets.iter().any(|n| n.id == a.id));
        if before.same_content(&after) && (assets_kept || before.assets.len() == after.assets.len()) {
            return;
        }

        let typing = kind == StepKind::Typing;
        let merge = typing && self.last_commit_was_typing && now - self.last_commit_time < TYPING_MERGE_SECONDS && !self.undo.is_empty();
        if !merge {
            self.undo.push(before);
            if self.undo.len() > MAX_UNDO_STEPS {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last_commit_time = now;
        self.last_commit_was_typing = typing;
    }

    /// Is a step in progress (a drag, say)?
    pub fn in_progress(&self) -> bool {
        self.pending.is_some()
    }

    /// Go back one step. Returns false if there is nothing to undo (or a drag is happening).
    pub fn undo(&mut self, p: &mut Project, now: f64) -> bool {
        if self.pending.is_some() {
            self.end_step(p, StepKind::Normal, now); // finish anything still in progress
        }
        let Some(target) = self.undo.pop() else { return false };
        self.redo.push(Snapshot::of(p));
        restore(p, target);
        self.last_commit_was_typing = false;
        true
    }

    /// Go forward again after an undo. Returns false if there is nothing to redo.
    pub fn redo(&mut self, p: &mut Project, now: f64) -> bool {
        if self.pending.is_some() {
            self.end_step(p, StepKind::Normal, now);
        }
        let Some(target) = self.redo.pop() else { return false };
        self.undo.push(Snapshot::of(p));
        restore(p, target);
        self.last_commit_was_typing = false;
        true
    }

    pub fn undo_steps(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_steps(&self) -> usize {
        self.redo.len()
    }
}

/// Put the project back as it was, without removing anything imported since.
fn restore(p: &mut Project, s: Snapshot) {
    p.clips = s.clips;
    p.track_count = s.track_count;
    p.canvas = s.canvas;
    for a in s.assets {
        if !p.assets.iter().any(|c| c.id == a.id) {
            p.assets.push(a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::add::add_text_clip;
    use crate::edit::assets::{add_asset, remove_asset};
    use crate::test_support::*;

    /// Run one action as one step.
    fn act(h: &mut History, p: &mut Project, now: f64, f: impl FnOnce(&mut Project)) {
        h.begin_step(p);
        f(p);
        h.end_step(p, StepKind::Normal, now);
    }

    #[test]
    fn undo_and_redo_one_action() {
        let mut p = Project::default();
        let mut h = History::new();
        act(&mut h, &mut p, 0.0, |p| {
            add_text_clip(p, 0.0);
        });
        assert_eq!(p.clips.len(), 1);
        assert!(h.undo(&mut p, 1.0));
        assert!(p.clips.is_empty());
        assert!(h.redo(&mut p, 2.0));
        assert_eq!(p.clips.len(), 1);
        assert!(!h.redo(&mut p, 3.0));
    }

    #[test]
    fn a_drag_with_many_changes_is_one_step() {
        let mut p = Project::default();
        let mut h = History::new();
        act(&mut h, &mut p, 0.0, |p| {
            add_text_clip(p, 0.0);
        });
        let id = p.clips[0].id;
        h.begin_step(&p);
        for i in 1..=30 {
            p.clip_mut(id).unwrap().start = f64::from(i) * 0.1;
            h.begin_step(&p); // every mouse-move asks again: ignored while the drag is in progress
        }
        assert!(h.in_progress());
        h.end_step(&p, StepKind::Normal, 5.0);
        assert_eq!(h.undo_steps(), 2);
        h.undo(&mut p, 6.0);
        assert_eq!(p.clip(id).unwrap().start, 0.0);
    }

    #[test]
    fn typing_merges_until_a_pause() {
        let mut p = Project::default();
        let mut h = History::new();
        act(&mut h, &mut p, 0.0, |p| {
            add_text_clip(p, 0.0);
        });
        let id = p.clips[0].id;
        let type_char =|h: &mut History, p: &mut Project, now: f64, ch: char| {
            h.begin_step(p);
            let o = p.clip_mut(id).unwrap().overlay.as_mut().unwrap();
            o.text.as_mut().unwrap().text.push(ch);
            h.end_step(p, StepKind::Typing, now);
        };
        type_char(&mut h, &mut p, 1.0, 'a'); // first typing step: pushed
        type_char(&mut h, &mut p, 1.3, 'b'); // merged
        type_char(&mut h, &mut p, 1.6, 'c'); // merged
        assert_eq!(h.undo_steps(), 2);
        type_char(&mut h, &mut p, 5.0, 'd'); // after a pause: new step
        assert_eq!(h.undo_steps(), 3);
        h.undo(&mut p, 6.0);
        let text = |p: &Project| p.clip(id).unwrap().overlay.as_ref().unwrap().text.as_ref().unwrap().text.clone();
        assert_eq!(text(&p), "Your textabc");
        h.undo(&mut p, 7.0);
        assert_eq!(text(&p), "Your text");
    }

    #[test]
    fn at_most_20_steps_and_new_edit_clears_redo() {
        let mut p = Project::default();
        let mut h = History::new();
        for i in 0..25 {
            act(&mut h, &mut p, f64::from(i), |p| {
                add_text_clip(p, 0.0);
            });
        }
        assert_eq!(h.undo_steps(), 20);
        h.undo(&mut p, 30.0);
        assert_eq!(h.redo_steps(), 1);
        act(&mut h, &mut p, 31.0, |p| {
            add_text_clip(p, 0.0);
        });
        assert_eq!(h.redo_steps(), 0);
    }

    #[test]
    fn importing_media_is_not_a_step_and_is_never_undone() {
        let mut p = Project::default();
        let mut h = History::new();
        act(&mut h, &mut p, 0.0, |p| {
            add_text_clip(p, 0.0);
        });
        act(&mut h, &mut p, 1.0, |p| {
            let id = p.new_asset_id();
            add_asset(p, crate::model::asset::MediaAsset { id, ..p_asset() });
        });
        assert_eq!(h.undo_steps(), 1);
        h.undo(&mut p, 2.0);
        assert!(p.clips.is_empty());
        assert_eq!(p.assets.len(), 1, "the imported file stays in the library");
    }

    fn p_asset() -> crate::model::asset::MediaAsset {
        let mut tmp = Project::default();
        let id = add_test_video(&mut tmp, 5.0);
        tmp.asset(id).unwrap().clone()
    }

    #[test]
    fn removing_media_can_be_undone() {
        let mut p = Project::default();
        let mut h = History::new();
        let a = add_test_video(&mut p, 5.0);
        put_on_timeline(&mut p, a, 0, 0.0);
        act(&mut h, &mut p, 0.0, |p| remove_asset(p, a));
        assert!(p.assets.is_empty() && p.clips.is_empty());
        h.undo(&mut p, 1.0);
        assert_eq!(p.assets.len(), 1);
        assert_eq!(p.clips.len(), 1);
    }

    #[test]
    fn changes_that_change_nothing_are_not_steps() {
        let mut p = Project::default();
        let mut h = History::new();
        act(&mut h, &mut p, 0.0, |_| {});
        assert_eq!(h.undo_steps(), 0);
        assert!(!h.undo(&mut p, 1.0));
    }

    #[test]
    fn undo_finishes_a_step_in_progress() {
        let mut p = Project::default();
        let mut h = History::new();
        h.begin_step(&p);
        add_text_clip(&mut p, 0.0);
        assert!(h.undo(&mut p, 1.0));
        assert!(p.clips.is_empty());
    }
}
