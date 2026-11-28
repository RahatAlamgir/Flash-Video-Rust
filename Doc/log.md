# Progress log

Every change to the project or the plan is recorded here with date and time.
**Newest at the top, oldest at the bottom.** Add new entries right under this line.

---

## 2026-11-29 01:24 | Phase 1 done (core data and editing rules)

- `fv-core` has the full data model (serde), timeline math, placement and snapping.
- Shared formulas: enter/exit animations, keyframes, audio fades.
- All edits: add, move, trim, split, delete, duplicate, detach audio, arrange, keyframes, tracks, canvas.
- Undo/redo: 20 steps, drags grouped, typing merged. `Editor` holds project + history + selection + playhead.
- 76 unit tests pass, clippy clean.

Decisions:
- Edits take closures instead of patch structs.
- Ids are numbers handed out by the project.
- No preview-copy fields on assets (FFmpeg decodes everything).
- Split now also shares enter/exit transitions on videos (the old app only did it for text and pictures).
- Text size comes from a `TextMetrics` trait that `fv-render` will implement.

## 2026-11-29 01:14 | Phase 0 done (set up)

- Workspace with 6 crates, eframe 0.37 (wgpu), dark theme, Segoe UI, icon, four-panel layout + toolbar.
- Build, tests and clippy clean. The app ran 8 seconds without crashing. The window has not been checked by eye yet.

## 2026-11-29 00:54 | Rule recorded: never commit or push

- Never commit or push to git/GitHub. Commit steps removed from the plan.
- `git init` had been run; no commits were made.

## 2026-11-29 00:39 | Decisions

- Preview decodes through the FFmpeg program (pipes). Switch to `ffmpeg-next` libraries if Phase 3 scrubbing or playback is not good enough.
- No manual save: autosave + crash recovery only.
- The old project `D:\AiBuild\Flash Video` is read-only.
- The UI does not need to match the old design 1:1.

## 2026-11-29 00:39 | Plan written

- `Doc/PLAN.md`: 11 phases (0-10). Nothing built yet.
