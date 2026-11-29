//! "Restore your last session?" - shown at start when the last run did not end normally and left a recovery file.

use crate::import::requeue_pictures;
use crate::state::AppState;
use eframe::egui::{self, Align2, Context, RichText};
use fv_core::editor::Editor;
use fv_core::model::project::Project;

/// Put a saved project back: the library, the timeline and everything on it. Missing files are reported.
pub fn restore(state: &mut AppState, project: Project) {
    let missing = project.assets.iter().filter(|a| !a.path.exists()).count();
    state.editor = Editor::new();
    state.editor.project = project;
    state.playback.seek(&mut state.editor, 0.0);
    let assets = state.editor.project.assets.clone();
    for asset in &assets {
        if asset.path.exists() {
            requeue_pictures(state, asset);
        }
    }
    if missing > 0 {
        state.toasts.error(format!("{missing} file(s) of the last session could not be found any more. They are still in the project, but show nothing."));
    } else {
        state.toasts.info("Your last session is back.");
    }
}

pub fn show(ctx: &Context, state: &mut AppState) {
    let Some(project) = &state.recovery.pending else { return };
    let (clips, files) = (project.clips.len(), project.assets.len());
    let (mut restore_it, mut fresh) = (false, false);
    egui::Window::new("Restore your last session?").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label("Flash Video did not close normally last time. Your work was saved automatically:");
        ui.label(RichText::new(format!("{clips} clip(s) and {files} file(s) in the library")).strong());
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button(RichText::new("Restore").strong()).clicked() {
                restore_it = true;
            }
            if ui.button("Start fresh").clicked() {
                fresh = true;
            }
        });
    });
    if restore_it && let Some(project) = state.recovery.take_pending() {
        restore(state, project);
    }
    if fresh {
        state.recovery.discard_pending();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recovery::Recovery;
    use eframe::egui::{RawInput, Rect, pos2, vec2};
    use fv_core::edit::add::{Placement, add_clip_from_asset, add_text_clip};
    use fv_core::model::asset::{AssetKind, MediaAsset};

    fn frame(ctx: &Context, state: &mut AppState, t: f64) {
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0))), time: Some(t), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx().clone();
            show(&ctx, state);
        });
        out.textures_delta.clear();
    }

    /// The whole story: work, a crash, a new start that finds the work, and "Restore".
    #[test]
    fn work_survives_a_crash_and_comes_back_when_asked() {
        let dir = std::env::temp_dir().join("flash-video-recovery-app-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ctx = Context::default();

        // the first run: an edit, a few quiet seconds, then the "crash" (nothing is cleaned up)
        let mut first = AppState::new(&ctx);
        first.recovery = Recovery::new(dir.clone());
        let a = first.editor.project.new_asset_id();
        first.editor.project.assets.push(MediaAsset { id: a, kind: AssetKind::Video, has_audio: true, name: "gone.mp4".into(), path: "C:/does/not/exist.mp4".into(), fps: 25.0, duration: 8.0, width: 1280, height: 720, size: 5 });
        add_clip_from_asset(&mut first.editor.project, a, Some(Placement { track: 0, start: 1.5, snap: 0.0 }), 0.0).unwrap();
        add_text_clip(&mut first.editor.project, 0.0);
        let wanted = first.editor.project.clone();
        first.recovery.update(&first.editor.project, 1.0, false);
        first.recovery.update(&first.editor.project, 9.0, false);

        // the next run
        let mut second = AppState::new(&ctx);
        second.recovery = Recovery::new(dir.clone());
        assert!(second.recovery.pending.is_some(), "the last session was found");
        frame(&ctx, &mut second, 0.1); // the window is drawn
        frame(&ctx, &mut second, 0.2);
        assert!(second.editor.project.clips.is_empty(), "nothing is restored without a yes");

        let project = second.recovery.take_pending().unwrap();
        restore(&mut second, project);
        assert_eq!(second.editor.project, wanted, "the whole project is back");
        assert!(second.editor.history.in_progress() || !second.editor.undo(5.0), "a fresh history: nothing to undo");
        assert!(second.toasts.latest().is_some_and(|t| t.contains("could not be found")), "the missing file is reported");
    }

    #[test]
    fn start_fresh_forgets_the_old_session() {
        let dir = std::env::temp_dir().join("flash-video-recovery-app-test-fresh");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ctx = Context::default();
        let mut p = fv_core::model::project::Project::default();
        add_text_clip(&mut p, 0.0);
        crate::recovery::save(&dir, &p).unwrap();
        let mut state = AppState::new(&ctx);
        state.recovery = Recovery::new(dir.clone());
        frame(&ctx, &mut state, 0.1);
        state.recovery.discard_pending();
        assert!(crate::recovery::load(&dir).is_none() && state.recovery.pending.is_none());
        frame(&ctx, &mut state, 0.2);
    }
}
