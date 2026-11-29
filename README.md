# Flash Video (Rust + egui)

A fast desktop video editor for Windows, rebuilt in pure Rust with egui. The old Tauri version
(`D:\AiBuild\Flash Video`) is the feature spec. See `Doc/PLAN.md` for the plan and `Doc/log.md` for progress.

## Run it

```powershell
cargo run -p fv-app
```

## Structure

```
Cargo.toml          Workspace
assets/             App icon
installer/          Installer script (later)
Doc/                PLAN.md (the plan) and log.md (progress, with date and time)
crates/
  fv-core/          Project data and editing rules (no UI)        [Phase 1]
  fv-render/        Drawing text, shapes, pictures, shadow and glow (preview + export) [Phase 6]
  fv-media/         FFmpeg: find, download, probe, decode          [Phase 2-3]
  fv-export/        Export with FFmpeg (project -> filter graph -> video) [Phase 8]
  fv-cutout/        AI cut-out (ONNX models, mask and preview files) [Phase 9]
  fv-app/           The egui program (flash-video.exe)
    src/main.rs     Starts the window
    src/app.rs      Main app, lays out the panels
    src/theme/      Colours, fonts, style
    src/panels/     One file or folder per screen area (panels/timeline/ is split by job)
    src/actions.rs  Edits shared by buttons, menus and shortcuts
```

## Status

- Phase 0 (set up): four-panel window with the dark theme.
- Phase 1 (core): project data, editing rules, undo/redo in `fv-core` (76 tests).
- Phase 2 (media): find / download FFmpeg, import files, thumbnails, media panel with grid and list views.
- Phase 3 (playback): decode video and sound through FFmpeg pipes, sound-card clock, play / pause / scrub in the preview (Space, Home, End; F3 shows a debug line). Timeline comes in Phase 4, so for now double-click media to put it on the timeline.
- Phase 4 (timeline): ruler, tracks, clips with film strip / waveform, drag / trim / snap, drag media from the library, wheel zoom, right-click menus, S / Delete / Ctrl+Z / Ctrl+Y. Window not yet checked by eye.
- Phase 5 (preview editing): zoom and pan the canvas, select / move / resize / turn objects, resize the canvas (edge handles and the Canvas menu), right-click align / fit / fill. Not yet checked by eye.
- Phase 6 (properties, text, shapes): `fv-render` draws text, shapes, pictures with shadow and glow; Properties panel with optional blocks; Text / Shape / Picture buttons. Not yet checked by eye.
- Phase 7 (keyframes, remove background, enhance): Keyframes block and K key, green-screen key with eyedropper, brightness / contrast / colour in the preview. Not yet checked by eye.
- Phase 8 (export): Export window with MP4 / MKV, size, frame rate, quality, encoder, progress and cancel; the old FFmpeg export engine now lives in `fv-export`. Real exports are tested pixel by pixel. Not yet checked by eye.
- Phase 9 (AI cut-out): Person / Product cut-out in the Remove background block with download question, progress and cancel; the preview plays the see-through result and the export lays the mask over the original. Tested with the real models on synthetic pictures and video (see the log); not yet with real footage of a person.

Tests that run the real FFmpeg need it on this PC. Point at a folder with `ffmpeg.exe` and `ffprobe.exe`:

```powershell
$env:FV_FFMPEG_DIR = "C:\path\to\ffmpeg\bin"; cargo test --workspace
```
