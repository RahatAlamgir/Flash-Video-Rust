# Progress log

Every change to the project or the plan is recorded here with date and time.
**Newest at the top, oldest at the bottom.** Add new entries right under this line.

---

## 2026-11-29 11:52 | Phase 10 done (recovery, installer, polish)

- Crash recovery (`recovery.rs`, `dialogs/recovery.rs`): the project is saved to `data/recovery/project.json` three quiet seconds after a change (not during a drag), written to a temporary name and renamed. A clean exit deletes it; after a crash the next start asks "Restore your last session?" (Restore / Start fresh) and does not overwrite the old file before the answer. Restoring brings back the library and timeline, remakes thumbnails / film strips / waveforms and reports files that are missing. No Save / Open menu. 9 tests, including the whole story (work, crash, restart, restore).
- Release profile (lto, one codegen unit, strip, panic abort) and `windows_subsystem = "windows"` were already set; the release program is 13.6 MB.
- Performance: building a frame of the timeline with 30 clips cut from a one-hour video (film strip and waveform present) at zoom 5, 30 and 240 takes about 0.03-0.05 ms in release (this measures building the drawing, not the graphics card). Test: `thirty_clips_of_a_one_hour_video_draw_quickly_at_every_zoom`.
- Installer (`installer/flash-video.nsi`, `installer/build.ps1`, NSIS taken from the cache Tauri left on this PC): per-user, Start Menu shortcut, runs `--install-ffmpeg`, registers the real size, uninstall removes `ffmpeg` and `data` too. Installer is 4.8 MB.
- Tried on this PC: a silent install to `%LOCALAPPDATA%\Flash Video` (with `FV_FFMPEG_DIR` set, so FFmpeg was not downloaded again), started from the Start Menu shortcut: the window opened, responded, used about 120 MB, created `data\recovery` and closed normally. Then a silent uninstall (with a fake `ffmpeg` folder and a `data` file added): the install folder, the Start Menu folder and both registry keys were gone.
- README rewritten (features, run, installer, structure, tests, differences). Parity checklist ticked below where a test or a real run showed it.
- Not done / not verified: how any of the windows look and feel by eye (the whole app was driven by tests, never watched), the FFmpeg download step of the installer (skipped on purpose here), graphics-card encoders, real footage of people, a 1-hour video actually played or edited (only drawn from fake strips), the Windows "Apps" list entry by eye.

## 2026-11-29 11:36 | Phase 9 tested with the real AI models

- Downloaded (with permission) ONNX Runtime + DirectML (about 40 MB) and the product model (4.6 MB) into `data/ai`; the person model (15 MB) too. The checksums matched.
- Product picture (a red square with an orange middle on grey): the square stayed opaque, the grey background became fully transparent (pixels read back from the saved PNG).
- Product video (3 s, 75 frames): cut out in 4.4 s (about 17 frames a second on this PC); mask + see-through preview made.
- Person video (the same moving square, so only the pipeline was checked, not how well it cuts out people): 75 frames in 25 s (about 3 frames a second), mask + preview made.
- Whole chain: the real product model cut the moving square, the export laid the mask over the original, and the exported video has the red square kept and the grey background black (new ignored test `real_ai_cutout_is_exported_with_the_background_gone`).
- Not tested: real footage of a person (none on this PC), the cut-out buttons and the preview playing the result by eye, and whether the 3 fps person speed is the graphics card or the CPU fallback (it falls back quietly).

## 2026-11-29 11:22 | Phase 9 built (AI cut-out) - the real AI models were NOT run yet

Built:
- `fv-cutout` (was empty): the old engine moved over without Tauri: downloads ONNX Runtime (DirectML) and the two models (person: Robust Video Matting, product: U2-Net) into `data/ai` with checksum checks (finding and downloading use `fv-media`), runs the model frame by frame on the graphics card with fallback to the CPU, saves a lossless mask video and a see-through VP9 preview next to it; pictures become a transparent PNG at full size. Cancel flag and progress callbacks instead of events.
- `fv-core`: `Clip::cutout`, `active_cutout` (a video's cut-out only counts while it covers the used part, 0.05 s slack) and `cutout_outdated`.
- App: `cutout.rs` runs jobs in a background thread (ask before downloading, download, cut, preview, cancel, one at a time) and puts the result on the clip as one undo step. The Remove background block has an AI cut-out part: Person / Product, "Cut out the background" / "Cut out again", progress bar, Cancel, "Download and cut out" / "Not now" question with the size in MB, "Remove cut-out", and a note when the clip was lengthened after the cut. Remove property also takes it off.
- Preview: a video with a cut-out plays the see-through WebM (decoded with libvpx, so the transparency is kept; a test proves it) from the second it was cut; its pictures are cached under their own name; its colour key is skipped. A picture with a cut-out shows the transparent PNG.
- Export: the mask is laid over the original file (old graph code), pictures use the cut-out PNG. A real export test builds a mask by hand (white left half) and checks that the left half is the original and the right half is see-through.
- Tests: fv-cutout 7, cut-out manager 5, plus panel, layer, converter, decode and real-export tests. Whole workspace passes, clippy clean, app starts. Two ignored real-AI tests (`fv-cutout/tests/real_ai.rs`) download about 46 MB and need a video / picture; they have NOT been run, so the models, DirectML and the speed are untested here.
- A power cut during this phase zeroed the end of two test files; they were rebuilt, nothing else was damaged.

## 2026-11-29 10:22 | Phase 8 done (export) - not yet seen by eye

Built:
- `fv-export` (was empty): the old app's export engine was already Rust, so it was moved over with its 50 tests (filter graph, overlays, animations, keyframes, picture look, encoders, runner). Tauri is gone: FFmpeg is found with `fv-media`, the runner is a plain `ExportJob` (events over a channel, cancel kills FFmpeg and deletes the half-made file), text pictures travel as PNG bytes instead of base64.
- New `from_project.rs` replaces the old TypeScript `exporter.ts` / `exportLook.ts`: Project + choices -> request. Output size (canvas / 1080 / 720 / 480 named by the short side), frame rate (same as the first video or 24-120), quality (CRF 18 / 23 / 28), MP4 or MKV, encoder. Keyframes become output pixels; text, shapes and pictures with effects or background removal are drawn by `fv-render` (the very same code as the preview) and saved as PNG; a shadow that changes over time is left to the export to draw frame by frame, as before. `Bitmap::to_png` added.
- Export window in the app (top bar, right side): format, size, frame rate, quality, encoder (graphics cards are tried in the background the first time: NVIDIA, Intel, AMD), save dialog, progress bar with Cancel, "Show in folder", errors shown in the window.
- Tests: 57 in `fv-export` (50 old + 7 new for the converter) and 8 real exports with FFmpeg (the finished video is opened and single pixels are checked at chosen moments): length, sound kept, shape colour in the middle, keyframed shape on the left at the start and on the right at the end, crop and opacity, red text found, detached sound and 852x480 MKV, background job progress and finish, cancel. 2 dialog tests in the app. Whole workspace passes, clippy clean, app starts.
- The old ignored `end_to_end` tests that needed environment variables and a real video were replaced by these tests, which make their own test videos.
- Not verified: the Export window by eye, the real save dialog, a graphics-card encoder (detection runs but no NVIDIA / Intel / AMD export was tried), long or 4K exports, and the by-eye comparison of preview and export on a project that uses every feature (only single pixels were compared). The AI cut-out is not exported yet (Phase 9).

## 2026-11-29 10:14 | Phase 7 done (keyframes, remove background, enhance) - not yet seen by eye

Built:
- Keyframes block (shown after Add property or when a clip has keyframes; sounds can have one for volume): add / remove at the playhead, list with go-to and remove, K key. Diamonds on clips and "drag makes a keyframe at the playhead" already worked; Fit and Fill are greyed out in the right-click menu while a clip has keyframes, and only corner handles resize. Sliders (opacity, rotation, crop, volume, shadow / glow strength, sharpen, brightness, contrast, colour) show and change the value at the playhead when keyframes exist.
- Remove background block for videos and pictures: colour, range, soft edge and an eyedropper that takes the colour from the picture in the preview (one click, Esc or a click beside the picture puts it away). `fv-render::grade` holds the same colorkey formula as the old app / export; videos are keyed on the CPU after decoding (the decoded frame is kept so a change redoes it instantly, also while paused), pictures before they are drawn.
- Enhance block for videos: noise, sharpen, brightness, contrast, colour, smooth slow motion, Auto enhance, Reset. Brightness / contrast / colour show in the preview (CPU grade); noise, sharpen and smooth slow motion are saved for the export (Phase 8), as in the old app.
- Remove property resets each block (clears keyframes, switches the key off, resets enhance...).
- 11 new tests (grade maths, grade from keyframes, keyframed move glides, dragging a keyframed object, eyedropper on a real PNG, block add / remove, K key). Whole workspace passes (108 in the app), clippy clean, app starts.
- Not verified by eye or against a real green-screen video: how the key looks on real footage and how fast the CPU grade is on a 4K video (frames are 960x540, so cost is small; measured only by reasoning).
- The AI cut-out part of "Remove background" comes with Phase 9.

## 2026-11-29 10:02 | Phase 6 done (properties panel, text / shapes / pictures) - not yet seen by eye

Built:
- `fv-render` (was empty): draws text (system fonts found with fontdb, wrapping, bold / italic, alignment, outline, background box), the 13 shapes (fill and border with independent opacities), pictures with crop, and shadow / glow around any of them. Pure CPU with tiny-skia + ab_glyph; the export (Phase 8) will use the very same code. 22 tests. `RenderMetrics` replaces the rough text measure so aligning and picking use real text sizes.
- Preview (`panels/preview/overlays.rs`): text, shapes and pictures are drawn by `fv-render` into textures, redrawn only when their look changes, then placed turned / cropped / see-through like videos. Pictures are loaded at up to 1920x1080 (first load is on the UI thread).
- Top bar: Text and Shape buttons add a clip at the playhead (own track) and select it; Picture opens the import dialog (then double-click the picture in the library).
- Properties panel (`panels/properties/`): header with kind colour, name and length; Playback (speed, volume), Text, Shape (picker with small pictures), Audio (noise, rumble, loudness, fades), Source details. Optional blocks Appearance, Crop, Shadow and glow, Transitions / Animation appear only after "Add property" in the right-click menu of the clip (preview and timeline) or when already in use; "Remove property" puts the settings back to normal. Blocks can be minimised (remembered). With keyframes, opacity / rotation / crop / strengths / volume change the keyframe at the playhead.
- Every slider drag is one undo step, a click is one step, typing merges. 17 new panel tests (real egui, fake mouse), whole app 99 tests; clippy clean; app starts.
- Not verified: how it looks and feels in the real window (fonts, layout of the panel, colour pickers, drawing quality of text and shapes next to the old app).

Not in this phase (later): keyframes block, remove-background / chroma key, Enhance (Phase 7); cut-out (Phase 9).
Known gaps: the old shape list had 14 entries in the plan, the core has 13 (as the old app); picture size / shape changes with the mouse use the same handles as text.

## 2026-11-29 09:35 | Phase 5 done (preview editing) - not yet seen by eye

Built (`fv-app/src/panels/preview/`, one small file per job):
- Canvas drawn in a frame that fits the window, with zoom 25-800% (wheel around the mouse, +/- buttons, "Fit" label, double-click the dark background) and panning (Ctrl+drag, middle button, dragging the dark background, Shift / Alt + wheel).
- Videos and pictures are drawn on turned, cropped, see-through quads (keyframes and enter / exit animation included). Text and shapes show as labelled boxes until Phase 6 draws them; text size uses a rough measure (`text_metrics.rs`) until `fv-render` exists.
- Click selects the top object, empty canvas clears the selection. Drag moves (clicks onto the centre lines and frame edges, magenta guide lines, Alt turns it off); corners resize around the centre; sides stretch pictures / shapes / text wrap width (not videos or keyframed objects); the turn handle rotates (Shift = 15 degree steps). With keyframes, changes go into the keyframe at the playhead. Each drag is one undo step.
- Canvas edge handles (right, bottom, corner) resize the canvas (clicks onto common sizes, Shift keeps the shape, Alt turns clicking off). Size label under the canvas and a Canvas button in the top bar open the same menu: presets, exact width and height, "Follow the first video".
- Right-click an object: Align x6, Fit, Fill, Reset position, Duplicate, Delete.
- 34 new tests (maths, edits, and the real panel driven with fake mouse events). Whole workspace passes, clippy clean, app starts and runs.
- A timing test in playback (real clock) failed once when the whole workspace ran in parallel and passed on every rerun; it is load-sensitive, not a bug in this phase.
- Not verified: how it looks and feels in the real window (handles, guides, picture drawing, drag feel, menus).

## 2026-11-29 09:10 | Phase 4 done (timeline) - not yet seen by eye

Built (`fv-app/src/panels/timeline/`, one small file per job):
- Ruler with time labels, red playhead (moved only from the ruler), track rows with names (top track first), vertical scroll (Alt+wheel), sideways scroll bar.
- Clips drawn by hand (no widget per clip), only the part on screen: colours by kind, name, film strip (cut into pieces of whole frames so no picture is wider than 2048 px), waveform bars, tiled pictures, keyframe diamonds, edge grips, selection outline.
- Mouse: click selects, drag moves (ghost shows where it lands, sticks to edges and the playhead, Alt turns that off, never overlaps), edge grips trim live (one undo step, sticks to the playhead), drag media cards from the library onto a track, wheel zoom around the mouse (about 5% a notch), Shift+wheel sideways, scrolls by itself when dragging at the edge.
- Right-click menus: clip (Split, Split audio or use its own sound again, Duplicate, Delete) and empty space (Add track, Remove top track). Header buttons Split, Delete, + Track, - Track, zoom slider.
- Shortcuts S, Delete, Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z (plus Space, Home, End from before). `actions.rs` holds the edits shared by buttons, menus and shortcuts.
- Playback now reacts to edits: cutting, moving or undoing while playing carries on from the playhead (`Playback::project_changed`).
- 10 new tests that drive the real panel with fake mouse events (select, scrub, move across tracks + undo, trim both edges + undo, wheel zoom, drop from the library, crowded timeline) plus layout, hit-test and landing tests; one playback test (cut while playing). All 54 fv-app tests pass, whole workspace passes, clippy clean, app starts and runs.
- Not verified: how it looks and feels in the real window (colours, film strip, drag feel, right-click menu), and the wheel on a real mouse.

Differences from the old app:
- Vertical scrolling and a scroll bar were added (8 tracks do not fit a small panel).
- A moved clip stays in place, faded, while an outline shows where it will land (the old one slid with the mouse).
- Menu entries for clip properties (Add / Remove property) come with the properties panel in Phase 6.

## 2026-11-29 03:05 | Phase 3 done (playback) - decision: keep the FFmpeg program, no switch to libraries

Measured with real FFmpeg (1080p25 H.264 decoded to 960x540, release build, this PC):
- Start-up to the first picture: 61 ms.
- Streaming: 764 pictures per second (playback needs 25-60), so about 12-30x faster than real time.
- Scrubbing (a picture at a new time): median 90 ms, slowest 103 ms (target was 150 ms).
- Headless engine test (60 updates/s, real sound card): after 3.02 s the playhead was 2.74 s (3.02 - 0.25 pre-roll = 2.77),
  70 pictures shown for 2.74 s of 25 fps video (68 expected), 2.78 s of sound mixed through the card.
- Dragging the playhead fast through a video: the right picture is on screen 123 ms after the drag stops (only the newest request is done).
- These are synthetic test videos (x264 ultrafast). A heavier real file (4K, HEVC, long GOP) still needs a try; the trait
  `FrameSource` is ready for a swap if one turns out too slow.

What was built:
- `fv-media/decode`: `FrameSource` / `FrameStream` traits, FFmpeg pipe implementation (stream + single picture),
  sound stream (`atempo` chain for speeds 0.25-4), processes are killed when dropped.
- `fv-app/playback`: clock driven by the sound card's frame counter (0.25 s pre-roll), mixer (voices, volume smoothing,
  late sound skips ahead to stay in sync), cpal output, per-clip video layers, scrub worker (newest request wins) with a
  32-picture cache, planning (what must play at time t; clips are started 1 s / 1.5 s early so they begin on time).
- Preview: canvas with the picture, Play/Pause, start/end, scrub slider, time label; Space, Home, End; F3 shows a debug line.
- Videos are drawn as large as fits the canvas (moving, sizing, opacity come in Phase 5). Text, pictures and shapes are not drawn yet (Phase 5-6).
- 4 + 4 + 7 new tests (decode with real FFmpeg, engine end to end, mixer, clock, planning, cache). All pass, clippy clean.
- Not verified by eye or ear: how the real window looks and sounds. Test with media in the app (see the README).

## 2026-11-29 02:10 | Phase 2 done (FFmpeg, import, media panel) - window not checked by eye yet

- `fv-media`: finds FFmpeg (dev folder via `FV_FFMPEG_DIR`, app folder, PATH, winget), downloads it with checksum + cancel,
  reads files with FFprobe (pictures read directly), makes thumbnails, film strips and waveforms. Ported from the old app,
  Tauri removed, no global state except a small cache of the found path.
- `fv-app`: worker threads + channel (`jobs/`), file dialog without freezing (`rfd`), drop files on the window,
  media panel with grid / list view, thumbnail size slider, select, double-click to add to the timeline, right-click menu,
  remove button, "FFmpeg is needed" dialog with progress, toasts, `--install-ffmpeg` flag for the installer.
- Tests: 17 unit + 3 real-FFmpeg tests in `fv-media` (generated video, sound and picture are probed, thumbnailed,
  film-stripped and waveformed), all pass. Whole workspace passes, clippy clean. App ran 10 s without crashing.
- Not verified: how the window looks, and importing through the real file dialog / drag-and-drop (needs a human).
- Real download test is marked ignored: `cargo test -p fv-media real_download -- --ignored --nocapture` (80 MB).

Decisions and differences from the old app:
- No preview copies: FFmpeg decodes everything, so the "Preparing preview" cards are gone.
- Film strip is capped at 8000 px wide (old: 16000) because graphics cards limit texture sizes; long videos get fewer frames.
- The film strip and waveform are kept as pixels/bytes; the timeline (Phase 4) turns them into textures.
- Thumbnails are not cached on disk yet, they are remade on each import. Media view settings are not remembered yet.
- Two worker threads: quick work (probe, thumbnail) and slow work (film strip, waveform), so an import never waits behind a film strip.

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
