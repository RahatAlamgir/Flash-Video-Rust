//! Crash recovery (there is no Save / Open): the project is silently saved a few seconds after each change to
//! `data/recovery/project.json`. The file is written to a temporary name and then renamed, so a crash in the middle
//! of writing can never leave a broken file. A clean exit deletes it. If it is there at the next start, the app asks
//! whether to restore the last session.

use fv_core::model::project::Project;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// How long the project must stay unchanged before it is saved (so dragging does not write the file all the time).
const QUIET_SECONDS: f64 = 3.0;

pub struct Recovery {
    /// Where the file is kept. `None`: recovery is off (tests).
    folder: Option<PathBuf>,
    /// What the project looked like when we last looked.
    seen: Project,
    changed_at: f64,
    /// The seen project is not on disk yet.
    dirty: bool,
    /// The project found at start, waiting for the user's answer. Nothing is saved before the answer.
    pub pending: Option<Project>,
}

pub fn file_in(folder: &Path) -> PathBuf {
    folder.join("project.json")
}

/// Write the project so that the real file is always either the old one or the new one, never half of it.
pub fn save(folder: &Path, project: &Project) -> Result<(), String> {
    let json = serde_json::to_vec(project).map_err(|e| e.to_string())?;
    let temp = folder.join("project.json.tmp");
    let mut file = fs::File::create(&temp).map_err(|e| format!("Could not save the recovery file: {e}"))?;
    file.write_all(&json).and_then(|()| file.sync_all()).map_err(|e| format!("Could not save the recovery file: {e}"))?;
    drop(file);
    fs::rename(&temp, file_in(folder)).map_err(|e| format!("Could not save the recovery file: {e}"))
}

/// The saved project, if there is one that can be read and has something in it.
pub fn load(folder: &Path) -> Option<Project> {
    let bytes = fs::read(file_in(folder)).ok()?;
    let project: Project = serde_json::from_slice(&bytes).ok()?;
    (!project.clips.is_empty() || !project.assets.is_empty()).then_some(project)
}

fn is_empty(project: &Project) -> bool {
    project.clips.is_empty() && project.assets.is_empty()
}

impl Recovery {
    /// Recovery that does nothing.
    pub fn off() -> Self {
        Self { folder: None, seen: Project::default(), changed_at: 0.0, dirty: false, pending: None }
    }

    /// Recovery in `folder`; a project left behind by a crash waits for the user's answer in `pending`.
    pub fn new(folder: PathBuf) -> Self {
        let pending = load(&folder);
        Self { folder: Some(folder), seen: Project::default(), changed_at: 0.0, dirty: false, pending }
    }

    /// Call every frame. Saves once the project has been quiet for a few seconds. Returns true while a save is waiting
    /// (so the window knows to wake up again).
    pub fn update(&mut self, project: &Project, now: f64, busy: bool) -> bool {
        let Some(folder) = &self.folder else { return false };
        if self.pending.is_some() {
            return false; // the old session has not been answered yet: do not overwrite it
        }
        if *project != self.seen {
            self.seen = project.clone();
            self.changed_at = now;
            self.dirty = true;
        }
        if self.dirty && !busy && now - self.changed_at >= QUIET_SECONDS {
            self.dirty = false;
            if is_empty(&self.seen) {
                let _ = fs::remove_file(file_in(folder)); // nothing worth keeping
            } else if let Err(message) = save(folder, &self.seen) {
                eprintln!("flash-video: {message}");
            }
        }
        self.dirty
    }

    /// The program is closing normally: there is nothing to recover.
    pub fn clean_exit(&self) {
        if let Some(folder) = &self.folder {
            let _ = fs::remove_file(file_in(folder));
            let _ = fs::remove_file(folder.join("project.json.tmp"));
        }
    }

    /// The user answered "Start fresh".
    pub fn discard_pending(&mut self) {
        self.pending = None;
        self.clean_exit();
    }

    /// The user answered "Restore": the project to use. The file stays until the next autosave replaces it.
    pub fn take_pending(&mut self) -> Option<Project> {
        self.pending.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fv_core::edit::add::{Placement, add_clip_from_asset, add_text_clip};
    use fv_core::model::asset::{AssetKind, MediaAsset};

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("flash-video-recovery-test").join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn project() -> Project {
        let mut p = Project::default();
        let a = p.new_asset_id();
        p.assets.push(MediaAsset { id: a, kind: AssetKind::Video, has_audio: true, name: "v.mp4".into(), path: "C:/v.mp4".into(), fps: 25.0, duration: 8.0, width: 1280, height: 720, size: 5 });
        add_clip_from_asset(&mut p, a, Some(Placement { track: 0, start: 1.0, snap: 0.0 }), 0.0).unwrap();
        add_text_clip(&mut p, 0.0);
        p
    }

    #[test]
    fn a_saved_project_comes_back_exactly() {
        let dir = folder("roundtrip");
        let p = project();
        save(&dir, &p).unwrap();
        assert_eq!(load(&dir), Some(p));
        assert!(!dir.join("project.json.tmp").exists(), "no temporary file is left");
    }

    #[test]
    fn nothing_is_saved_until_the_project_has_been_quiet_for_a_few_seconds() {
        let dir = folder("quiet");
        let mut r = Recovery::new(dir.clone());
        let mut p = project();
        assert!(r.update(&p, 10.0, false), "a change is waiting");
        assert!(!file_in(&dir).exists());
        p.clips[0].start = 2.0; // changed again: the wait starts over
        r.update(&p, 12.5, false);
        r.update(&p, 14.0, false);
        assert!(!file_in(&dir).exists(), "only 1.5 s since the last change");
        assert!(!r.update(&p, 15.6, false), "saved, nothing waits any more");
        assert_eq!(load(&dir).unwrap().clips[0].start, 2.0);
        // unchanged: not written again
        let before = fs::metadata(file_in(&dir)).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        r.update(&p, 30.0, false);
        assert_eq!(fs::metadata(file_in(&dir)).unwrap().modified().unwrap(), before);
    }

    #[test]
    fn a_drag_in_progress_is_not_saved_until_it_ends() {
        let dir = folder("busy");
        let mut r = Recovery::new(dir.clone());
        let p = project();
        r.update(&p, 1.0, true);
        r.update(&p, 20.0, true);
        assert!(!file_in(&dir).exists());
        r.update(&p, 21.0, false);
        assert!(file_in(&dir).exists());
    }

    #[test]
    fn a_clean_exit_deletes_the_file_and_a_crash_leaves_it() {
        let dir = folder("exit");
        let mut r = Recovery::new(dir.clone());
        r.update(&project(), 1.0, false);
        r.update(&project(), 10.0, false);
        assert!(file_in(&dir).exists());
        // a crash: nothing runs. The next start finds the project waiting.
        let next = Recovery::new(dir.clone());
        assert!(next.pending.is_some());
        // a clean exit
        r.clean_exit();
        assert!(!file_in(&dir).exists());
        assert!(Recovery::new(dir).pending.is_none());
    }

    #[test]
    fn the_old_session_is_not_overwritten_before_the_user_answers() {
        let dir = folder("pending");
        save(&dir, &project()).unwrap();
        let mut r = Recovery::new(dir.clone());
        assert!(r.pending.is_some());
        // the window starts with an empty project: it must not replace the saved one
        r.update(&Project::default(), 50.0, false);
        r.update(&Project::default(), 99.0, false);
        assert!(load(&dir).is_some(), "still there");
        let restored = r.take_pending().unwrap();
        assert_eq!(restored.clips.len(), 2);
        r.update(&restored, 100.0, false);
        r.update(&restored, 110.0, false);
        assert!(load(&dir).is_some());

        let mut again = Recovery::new(folder("fresh"));
        save(&again.folder.clone().unwrap(), &project()).unwrap();
        again = Recovery::new(again.folder.clone().unwrap());
        again.discard_pending();
        assert!(again.pending.is_none() && load(again.folder.as_ref().unwrap()).is_none(), "Start fresh deletes it");
    }

    #[test]
    fn a_broken_or_empty_file_is_ignored_and_an_emptied_project_removes_the_file() {
        let dir = folder("broken");
        fs::write(file_in(&dir), b"{ not json").unwrap();
        assert!(load(&dir).is_none());
        fs::write(file_in(&dir), serde_json::to_vec(&Project::default()).unwrap()).unwrap();
        assert!(load(&dir).is_none(), "an empty project is not worth restoring");

        let dir = folder("emptied");
        let mut r = Recovery::new(dir.clone());
        r.update(&project(), 1.0, false);
        r.update(&project(), 10.0, false);
        assert!(file_in(&dir).exists());
        r.update(&Project::default(), 20.0, false);
        r.update(&Project::default(), 30.0, false);
        assert!(!file_in(&dir).exists(), "the user deleted everything: nothing to recover");
    }

    #[test]
    fn recovery_that_is_off_does_nothing() {
        let mut r = Recovery::off();
        assert!(!r.update(&project(), 1.0, false));
        r.clean_exit();
    }
}
