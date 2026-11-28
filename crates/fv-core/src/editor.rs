//! The editing session: the project plus undo history, selection and the playhead.
//! This is what the UI holds. Edits go through `edit` (one undo step each) or through
//! `begin_drag` / `end_drag` for things that change the project many times (dragging, sliders).

use crate::history::{History, StepKind};
use crate::ids::{AssetId, ClipId};
use crate::model::project::Project;

#[derive(Debug, Default)]
pub struct Editor {
    pub project: Project,
    pub history: History,
    pub selected_clip: Option<ClipId>,
    pub selected_asset: Option<AssetId>,
    /// Current timeline position in seconds.
    pub playhead: f64,
}

impl Editor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Run one edit as one undo step, then drop a selection that no longer exists.
    pub fn edit<R>(&mut self, now: f64, change: impl FnOnce(&mut Project, f64) -> R) -> R {
        self.history.begin_step(&self.project);
        let result = change(&mut self.project, self.playhead);
        self.history.end_step(&self.project, StepKind::Normal, now);
        self.fix_selection();
        result
    }

    /// Like `edit`, for typing in a text box (steps close together merge into one).
    pub fn edit_typing<R>(&mut self, now: f64, change: impl FnOnce(&mut Project, f64) -> R) -> R {
        self.history.begin_step(&self.project);
        let result = change(&mut self.project, self.playhead);
        self.history.end_step(&self.project, StepKind::Typing, now);
        result
    }

    /// Start of a drag / slider movement: everything until `end_drag` is one step.
    pub fn begin_drag(&mut self) {
        self.history.begin_step(&self.project);
    }

    pub fn end_drag(&mut self, now: f64) {
        self.history.end_step(&self.project, StepKind::Normal, now);
        self.fix_selection();
    }

    pub fn undo(&mut self, now: f64) -> bool {
        let done = self.history.undo(&mut self.project, now);
        self.fix_selection();
        done
    }

    pub fn redo(&mut self, now: f64) -> bool {
        let done = self.history.redo(&mut self.project, now);
        self.fix_selection();
        done
    }

    pub fn select_clip(&mut self, id: Option<ClipId>) {
        self.selected_clip = id;
        self.selected_asset = None;
    }

    pub fn select_asset(&mut self, id: Option<AssetId>) {
        self.selected_asset = id;
        self.selected_clip = None;
    }

    fn fix_selection(&mut self) {
        if self.selected_clip.is_some_and(|id| self.project.clip(id).is_none()) {
            self.selected_clip = None;
        }
        if self.selected_asset.is_some_and(|id| self.project.asset(id).is_none()) {
            self.selected_asset = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::add::add_text_clip;
    use crate::edit::delete_duplicate::delete_clip;
    use crate::edit::split::split_at_playhead;
    use crate::test_support::*;

    #[test]
    fn selection_follows_the_edits() {
        let mut e = Editor::new();
        let id = e.edit(0.0, add_text_clip);
        e.select_clip(Some(id));
        e.edit(1.0, |p, _| delete_clip(p, id));
        assert_eq!(e.selected_clip, None);
        e.undo(2.0);
        assert!(e.project.clip(id).is_some());
    }

    #[test]
    fn full_editing_session_with_undo() {
        let mut e = Editor::new();
        let a = add_test_video(&mut e.project, 10.0);
        let c = e.edit(0.0, |p, _| put_on_timeline(p, a, 0, 0.0));
        e.playhead = 4.0;
        let second = e.edit(1.0, |p, ph| split_at_playhead(p, ph, Some(c))).unwrap();
        assert_eq!(e.project.clips.len(), 2);
        e.select_clip(Some(second));
        assert!(e.undo(2.0));
        assert_eq!(e.project.clips.len(), 1);
        assert_eq!(e.selected_clip, None, "the second half no longer exists");
        assert!(e.redo(3.0));
        assert_eq!(e.project.clips.len(), 2);
    }

    #[test]
    fn drag_is_one_step() {
        let mut e = Editor::new();
        let id = e.edit(0.0, add_text_clip);
        e.begin_drag();
        for i in 1..10 {
            e.project.clip_mut(id).unwrap().start = f64::from(i);
            e.begin_drag();
        }
        e.end_drag(1.0);
        e.undo(2.0);
        assert_eq!(e.project.clip(id).unwrap().start, 0.0);
    }
}
