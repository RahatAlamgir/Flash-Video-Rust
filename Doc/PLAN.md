# Flash Video (Rust + egui): rebuild plan

This is the working plan, and the prompt I give myself, for rebuilding **Flash Video** (`D:\AiBuild\Flash Video`,
Tauri + TypeScript) as a **pure Rust desktop app with egui** in `D:\AiBuild\Flash Video Rust`.
I follow it phase by phase, tick the boxes, and keep it up to date when a decision changes.

---

## 0. Prompt to myself (read this before every phase)

> You are rebuilding Flash Video, a Windows video editor, in pure Rust with egui/eframe. The old app is the
> **spec**: `D:\AiBuild\Flash Video\README.md` lists every feature, and its `src/` (TypeScript) and `src-tauri/src/`
> (Rust) hold the exact behaviour, formulas and defaults. Before you build a feature, read the matching old files
> (named in each phase below) and copy what they do (features, rules, formulas, defaults), not how they look.
>
> Rules:
> 1. **One phase at a time.** Finish it, run `cargo build`, `cargo test`, `cargo clippy`, launch the app and check the
>    "Done when" list before moving on. **NEVER commit or push to git/GitHub** (user rule); update Doc/log.md instead.
> 2. **Many small files, one job each** (the user's rule). No file over ~300 lines; split it when it grows.
>    Every folder has a short `//!` doc comment saying what it is for.
> 3. **One formula, one place.** The old app had to keep TS and Rust copies of the animation / keyframe / chroma
>    formulas in sync. Now the preview and the export call the **same Rust function**. Never copy a formula.
> 4. **UI never blocks.** Anything slow (FFmpeg, probing, decoding, AI, downloads) runs on a worker thread and
>    talks to the UI through channels. The UI asks for a repaint when a result arrives.
> 5. **The project state is plain data** (`fv-core`), with no egui types in it, so it can be tested without a window.
> 6. **Carry over old Rust code** (export, cut-out, FFmpeg setup, visuals, media probing) instead of rewriting it.
>    Remove the Tauri parts (`#[tauri::command]`, `AppHandle`, `emit`) and use plain functions + progress callbacks.
> 7. **Copy features and behaviour, not the visual design.** The boxes, buttons, borders and layout details
>    don't have to match the old app: use whatever fits egui best. Keep it dark and flat (section 6).
> 8. Plain words in UI text and docs, like the old README.
> 9. When something can't match the old app, write it down in "Differences from the old app" in the README.

---

## 1. What the old app is (summary)

- Layout: media library (left), preview (centre), properties (right), timeline (bottom), top toolbar.
- Media: import video / sound / pictures (button or drop from Explorer); grid or list with thumbnails.
- Timeline: many tracks, free clip placement with gaps, drag/trim/split/delete, snapping (Alt turns it off),
  wheel zoom around the mouse (~5% a notch), Shift/Alt + wheel scroll, playhead moves only from the ruler,
  film strips on video clips, waveforms on sounds, tiled pictures on picture clips, keyframe diamonds.
- Preview: play/pause/jump, canvas zoom 25–800%, panning, click to select, move/resize/rotate with handles,
  snapping to centre lines and edges, canvas edge + size label + resize handles.
- Clips: video, audio (detached), text, picture, shape. Speed, volume, opacity, rotation, crop, enter/exit
  animations (fade, slide ×4, zoom, pop), shadow and glow, chroma key, enhance (denoise, sharpen, brightness,
  contrast, saturation, smooth slow motion), audio tools (denoise, low cut, normalize, fades), keyframes for
  position/size/turn/opacity/crop/volume/effects/enhance, split audio, AI cut-out (person = RVM, product = U²-Net,
  via ONNX Runtime + DirectML, downloaded when first needed).
- Properties panel: collapsible cards, optional blocks added / removed from the right-click menu.
- Undo/redo: 20 steps, one drag = one step, typing merged.
- Export: MP4/MKV, H.264 + AAC, size / fps / quality / encoder (CPU, NVENC, QSV, AMF detected at start),
  progress + cancel. Built as one FFmpeg filter graph.
- FFmpeg: looked for next to the app, on PATH, in the winget folder; downloaded (checksum checked) if missing.
  Installer runs `flash-video.exe --install-ffmpeg`. Everything is kept in `data/` next to the app.

Size of the old code: ~8,000 lines of TypeScript (UI and preview) + ~4,000 lines of Rust (backend).
**The Rust backend is mostly reused; the TypeScript is rewritten as egui.**

---

## 2. Main technical decisions

| Topic | Choice | Why |
|---|---|---|
| UI | **eframe + egui**, wgpu backend | Asked for. GPU drawing, fast for the timeline. |
| Preview video decoding | **FFmpeg as a child process** sending raw RGBA frames through a pipe, at preview size | Plays **every** format (no more "preview copies"), no C library to link, uses the FFmpeg the app already has. Hidden behind a `FrameSource` trait so it can be swapped for `ffmpeg-next` later if scrubbing is too slow. |
| Preview audio | FFmpeg child process → f32 PCM → our own mixer → **cpal** output | Same reasoning. The audio device clock drives the playhead while playing, so sound and picture stay in sync. |
| Text, shapes, shadow, glow | **tiny-skia** (drawing) + **cosmic-text** (text layout, system fonts) | One CPU renderer makes the picture for the preview (egui texture) **and** for the export (PNG). Exactly the same result. |
| Preview layering | egui `Mesh` per layer: a turned quad, crop through UVs, opacity through tint | Cheap and exact. Chroma key and colour changes are done on the CPU on the preview-sized frame (rayon). |
| Export | Old `export/` code (FFmpeg filter graph), fed from the Rust project directly | Already tested. |
| AI cut-out | Old `cutout/` code with `ort` (load-dynamic, DirectML) | Already working. |
| File dialogs | **rfd** | Native Windows dialogs. |
| Drop from Explorer | egui `dropped_files` | Built in. |
| Undo | Snapshots of the project with `Arc` sharing | Same idea as the old `history.ts`. |
| Save / load project | **New:** `.fvproj` (JSON via serde) | The old app had none. Cheap to add because the state is plain data. (Ask the user.) |
| Installer | **NSIS script** made with `makensis` (reuses `installer-hooks.nsh` logic) | Tauri's bundler is gone. Per-user install, no admin. |
| Errors / logs | `anyhow` in workers, `log` + `env_logger` | Simple. |

**Risk to check early (Phase 3):** smooth playback and scrubbing through FFmpeg pipes with 2–3 video tracks.
If it isn't good enough: (a) decode ahead into a small frame cache, (b) `-hwaccel auto`, (c) switch the
`FrameSource` to `ffmpeg-next`.

---

## 3. Project structure (Cargo workspace)

```
Flash Video Rust/
  Cargo.toml                workspace
  README.md                 features, how to run, structure, differences from the old app
  PLAN.md                   this file
  assets/                   app icon, UI icons (SVG/PNG)
  installer/                NSIS script + hooks
  crates/
    fv-core/                project data and rules. No UI, no FFmpeg. Fully unit-tested.
      model/                asset.rs, clip.rs, style.rs (text/shape/effects), look.rs (crop/enhance/chroma), canvas.rs, project.rs
      timeline/             math.rs (durations, clip at time), placement.rs (where a drop may land), snap.rs
      edit/                 add.rs, split.rs, trim.rs, delete.rs, duplicate.rs, detach_audio.rs, arrange.rs, keyframes.rs
      motion/               animation.rs (enter/exit), keyframes.rs (value at a moment, easing), audio_gain.rs (fades)
      history.rs            undo/redo, 20 steps, step grouping
      ids.rs, defaults.rs, sanitize.rs
    fv-render/              CPU drawing shared by preview and export
      text.rs, shape.rs, effects.rs (shadow/glow/blur), chroma.rs, color.rs (brightness/contrast/saturation), image.rs
    fv-media/               everything that talks to FFmpeg
      locate.rs, setup/ (download + checksum), probe.rs, decode/ (video.rs, audio.rs, frame_cache.rs), visuals.rs (film strip, waveform), net.rs, data_folder.rs
    fv-export/              old src-tauri export/ folder, Tauri removed
      request.rs (built from fv-core::Project), graph.rs, overlay_graph.rs, picture.rs, look.rs, keyframes.rs, animation.rs, chain.rs, encoders.rs, runner.rs
    fv-cutout/              old cutout/ folder, Tauri removed
    fv-app/                 the egui program (binary `flash-video.exe`)
      main.rs               start, `--install-ffmpeg` flag
      app.rs                eframe::App: owns state, routes messages
      theme/                colours.rs, fonts.rs, style.rs, icons.rs
      jobs/                 worker threads + channels (import, visuals, export, cutout, download)
      playback/             clock.rs, video_layers.rs, audio_mixer.rs, sync.rs
      panels/
        toolbar.rs, media/ (grid.rs, list.rs, card.rs)
        preview/ (view.rs, compose.rs, zoom.rs, handles.rs, canvas_handles.rs, snap_guides.rs)
        timeline/ (view.rs, ruler.rs, tracks.rs, clip.rs, clip_visuals.rs, drag.rs, zoom.rs)
        properties/ (panel.rs, header.rs, blocks.rs, card.rs, video.rs, audio.rs, text.rs, shape.rs, picture.rs,
                     appearance.rs, crop.rs, enhance.rs, effects.rs, chroma.rs, animation.rs, keyframes.rs, cutout.rs)
      dialogs/              export.rs, ffmpeg_setup.rs, cutout_setup.rs, confirm.rs
      widgets/              context_menu.rs, switch.rs, slider_row.rs, color_row.rs, button_group.rs, toast.rs
      input/                shortcuts.rs, drop_files.rs
    tests/ (per crate)      unit tests next to code; integration tests in each crate's tests/
```

Why a workspace: `fv-core`, `fv-render`, `fv-export` build and test without the UI, and changes to the UI don't
recompile the heavy parts.

---

## 4. Phases

Each phase ends with: build + tests + clippy clean, the app launched and checked by hand, README updated, Doc/log.md entry. No git commits or pushes, ever.

### Phase 0: Set up
- [ ] `git init`, `.gitignore` (target/, data/, ffmpeg/).
- [ ] Workspace + empty crates; `cargo add` the latest eframe/egui (wgpu), rfd, serde, serde_json, anyhow, log,
      env_logger, crossbeam-channel, rayon, tiny-skia, cosmic-text, image, cpal, ureq, zip, sha2, ort.
- [ ] Copy `assets/app-icon.png` and the `.ico`; set the window icon and the exe icon (`winres` / `embed-resource`).
- [ ] Window 1440×900, min 1100×700, title "Flash Video", dark background `#0d0e12`.
- [ ] Theme: old colours, Segoe UI from `C:\Windows\Fonts`, 13 px, radius 8.
- [ ] Empty four-panel layout + top toolbar (resizable side panels).
- **Done when:** the window opens with the empty layout in the right colours.

### Phase 1: Core model (`fv-core`), no UI
Port from: `src/types.ts`, `state/timelineMath.ts`, `state/history.ts`, `state/audio.ts`, `services/editor.ts`,
`clipActions.ts`, `videoEditor.ts`, `arrange.ts`, `keyframes.ts`, `overlay/animation.ts`, `motion.ts`,
`defaults.ts`, `sanitize.ts`, `frame.ts`, `canvasPresets.ts`.
- [ ] All data types (Asset, Clip + kinds, Transform, Crop, Enhance, Chroma, Animation, Text/Shape/Effects style,
      Keyframe, Canvas, Project) with serde and the same defaults.
- [ ] Timeline maths, placement rules, snapping (clip edges + playhead).
- [ ] Edits: add, move, trim, split (keeps keyframes on both halves), delete, duplicate, detach / reattach audio,
      align / fit / fill / reset, canvas set / reset / follow first video.
- [ ] Motion: enter/exit animation formulas, keyframe values with easing, audio fade gain.
- [ ] History: 20 steps, `begin_step` / `end_step` for drags, typing merge (1 s).
- **Done when:** tests cover each edit, split with keyframes, snapping, animation and keyframe values at known times
  (copy the numbers from the old TS behaviour), undo/redo grouping.

### Phase 2: FFmpeg, import, media panel
Port from: `export/ffmpeg.rs`, `ffmpeg_setup.rs`, `net.rs`, `data_folder.rs`, `media.rs`, `visuals.rs`;
UI from `mediaPanel.ts`, `mediaImport.ts`, `dragDrop.ts`, `ffmpegSetup.ts`.
- [ ] Find FFmpeg (app folder → PATH → winget). Download dialog with progress if missing; `--install-ffmpeg` flag.
- [ ] `data/` folder next to the exe for everything we save.
- [ ] Import through rfd and by dropping files; probe in a worker; all the old file types.
- [ ] Thumbnails (one frame through FFmpeg) and the film strip / waveform jobs, cached in `data/`.
- [ ] Media panel: grid with size slider, list view, cards with name / length, delete media.
- **Done when:** importing MP4, MKV, MP3, PNG shows correct cards with thumbnails; a missing FFmpeg shows the dialog.

### Phase 3: Video and audio decoding + basic preview (the risky part, so it comes early)
- [ ] `FrameSource` trait; FFmpeg pipe decoder (start at a time, read frames at preview size, stop, restart on seek).
- [ ] Frame cache + "latest request wins" for scrubbing while paused.
- [ ] Audio decoder per clip → mixer (volume, speed, fades) → cpal; device clock drives the playhead.
- [ ] Preview panel shows the canvas with the frame at the playhead; play / pause / start / end; Space.
- **Done when:** a 1080p MP4 and an MKV play smoothly with sound in sync, and scrubbing a paused clip updates
  within ~150 ms. Measure it and write the numbers in the README. If it is too slow, apply the fallbacks in section 2 now.

### Phase 4: Timeline
Port from: `components/timeline.ts`, `clipVisuals.ts`, `services/timelineDrag.ts`, `ui/timelineLayout.ts`, `utils/wheel.ts`.
- [x] Ruler with time labels; playhead moved only from the ruler / red handle.
- [x] Tracks (add / remove), clips drawn with colours by kind, names, film strip / waveform / tiled picture,
      drawing only what is on screen.
- [x] Drag media from the panel to a track; move clips across time and tracks; trim edges; snapping, Alt to turn off.
- [x] Wheel zoom around the mouse (~5%/notch), Shift+wheel sideways, Alt+wheel up/down.
- [x] Right-click menus: clip (Split, Split audio, Duplicate, Delete) and empty space (Add track, Remove top track).
- [x] Shortcuts: S, Delete, Home, End, Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z.
- [x] Multi-track playback: higher tracks on top, gaps are black, all audio mixed.
- **Done when:** a 3-track edit with gaps, trims and splits plays correctly; undo/redo works for every action.

### Phase 5: Preview editing
Port from: `components/preview.ts`, `previewZoom.ts`, `overlayLayer.ts`, `canvasHandles.ts`, `canvasMenu.ts`,
`services/overlayDrag.ts`, `arrange.ts`, `overlay/geometry.ts`.
- [x] Layering with turned quads, crop, opacity.
- [x] Click to select, drag to move with snapping to centre lines and edges (Alt off), corner resize, side stretch
      (text wrap width), rotate handle (Shift = 15° steps).
- [x] Canvas zoom 25–800%, Fit label, panning (Ctrl+drag, middle button, background drag, Shift/Alt+wheel).
- [x] Canvas edge, size label + menu, resize handles (Shift keeps shape, snaps to standard sizes),
      toolbar Canvas dropdown with presets and exact width / height.
- [x] Canvas right-click menu: Align ×6, Fit, Fill, Reset, Duplicate, Delete.
- **Done when:** moving, resizing, turning and aligning a video works at any zoom and the canvas can be resized.

### Phase 6: Properties panel + text, pictures, shapes
Port from: `components/properties.ts`, `blocks.ts`, `collapsible.ts`, `overlaySection.ts`, `audioSection.ts`,
`overlay/textRenderer.ts`, `shapeRenderer.ts`, `effects.ts`, `imageRenderer.ts`.
- [x] Panel header (kind, name, length), card blocks that minimise (remembered), switches, button groups, shape grid.
- [x] Optional blocks shown only when added (Add / Remove property in right-click menus) or already in use.
- [x] `fv-render`: text (fonts list from the old app, bold, italic, alignment, outline, background box, wrapping),
      the 14 shapes with fill and optional border, shadow and glow, pictures with crop and effects.
- [x] Toolbar: Text, Picture, Shape. Their clips on their own tracks.
- [x] Blocks: speed, volume, opacity, rotation, crop, animation / transitions, shadow and glow, audio tools, source details.
- **Done when:** every block changes the preview live, and every slider drag is one undo step.

### Phase 7: Keyframes, chroma key, enhance
Port from: `motionSection.ts`, `services/keyframes.ts`, `overlay/chromaKey.ts`, `enhance` parts of `geometry.ts`.
- [x] Keyframes block (add here, list, jump, remove, K key), diamonds on clips, sliders show the value at the playhead,
      Fit/Fill off and only corners resize while a clip has keyframes.
- [x] Chroma key (colour, range, soft edge, eyedropper from the preview) with the colorkey-matching formula.
- [x] Enhance (brightness, contrast, saturation in preview; denoise, sharpen, smooth slow only in export; Auto enhance).
- **Done when:** a keyframed move plays smoothly in the preview, and a green-screen clip is keyed.

### Phase 8: Export
Port from: `src-tauri/src/commands/export/*`, `src/services/exporter.ts`, `exportLook.ts`, `components/exportDialog.ts`.
- [x] Move the export folder into `fv-export`; replace JSON-from-TS with a builder from `fv_core::Project`.
      Text / shape / effect pictures come from `fv-render` (same code as the preview).
- [x] Keyframes and animations: the export expressions are built from the same `fv-core::motion` constants.
- [x] Encoder detection at start (CPU, NVENC, QSV, AMF).
- [x] Export dialog: MP4/MKV, size (source / 1080 / 720 / 480, named by short side), fps (24–120, same as first video),
      quality, encoder, progress bar, cancel, "Show in folder".
- [x] Bring the old tests over (`graph.rs` unit tests, `end_to_end` ignored tests with the same env vars).
- **Done when:** old tests pass, and a real export of a project with every feature looks like the preview
  (compare frames by eye at 3 moments).

### Phase 9: AI cut-out
Port from: `src-tauri/src/commands/cutout/*`, `services/cutout.ts`, `components/cutoutSection.ts`, `cutoutSetup.ts`.
- [x] Move `cutout/` into `fv-cutout`, progress through callbacks.
- [x] Setup dialog (asks, downloads ONNX Runtime + models into `data/ai`, checksum checked).
- [x] Person / Product, "Cut out the background", progress, cancel, "Cut out again" when the clip got longer.
- [x] Preview plays the see-through result; the export lays the mask over the original.
- **Done when:** a person video and a product picture are cut out and exported correctly.

### Phase 10: Save / load, polish, installer
- [x] **Crash recovery, not manual saving** (user's choice): the app silently autosaves the current project to
      `data/recovery/project.json` (a few seconds after each change, written to a temp file then renamed so a crash
      mid-write can't corrupt it). On a clean exit the file is deleted. If it exists at start, the app asks
      "Restore your last session?". No Save / Open menu.
- [x] Toasts, empty states, tooltips, keyboard focus rules (shortcuts off while typing).
- [x] Performance check: 30 clips, a 1-hour video, high timeline zoom; profile with `puffin` if slow.
- [x] Release profile (lto, codegen-units 1, strip, panic abort), `windows_subsystem = "windows"`.
- [x] NSIS installer: per-user to `%LOCALAPPDATA%\Flash Video`, runs `--install-ffmpeg`, removes `ffmpeg/` and `data/`
      on uninstall but not on update, real size in Settings > Apps.
- [x] README: features, how to run, structure, tests, differences from the old app.
- **Done when:** a clean install on this PC works from the Start Menu, and uninstall leaves nothing behind.

---

## 5. Feature parity checklist (tick when it works in the new app)

- [x] Import (button + drop), all file types  - [x] Grid / list media view
- [x] Multi-track timeline, gaps, snapping      - [x] Wheel zoom / scroll rules
- [x] Split / trim / delete / duplicate          - [x] Split audio / use own sound again
- [x] Undo / redo 20 steps with grouping         - [x] Playback with mixed audio
- [x] Canvas zoom / pan / resize / presets       - [x] Move / resize / turn / align objects
- [x] Text, pictures, shapes                     - [x] Shadow and glow (all kinds)
- [x] Crop, opacity, rotation                    - [x] Enter / exit animations, transitions
- [x] Keyframes (all values)                     - [x] Chroma key
- [x] Enhance                                    - [x] Audio tools
- [x] Optional property blocks, collapsible      - [x] Right-click menus
- [x] Export with all settings (GPU encoders: detected, not tried)    - [~] AI cut-out (product tested; person only on a synthetic video)
- [~] FFmpeg detection + download (the real download test was not run in this build)    - [x] `data/` folder, installer, uninstall cleanup

---

## 6. Look

The UI does **not** have to copy the old one box for box: egui's own widgets and styling are fine. The only
things kept are the overall feel and these colours, as a starting palette that can change.
Colours from the old `styles/base.css`:
`bg-0 #0d0e12`, `bg-1 #14161c`, `bg-2 #1b1e26`, `bg-3 #252936`, `border #2a2f3b`, `text #e7e9ee`,
`text-dim #9aa1b0`, `text-faint #6b7280`, `accent #6c8cff`, `accent-strong #4c6bdf`, `danger / playhead #ff5d6c`,
`clip #34499e`, `clip-border #5a73d6`, radius 8, Segoe UI 13 px. Flat colours only, no gradients.

---

## 7. Open questions for the user (answer before or during Phase 0)

1. Preview decoding through FFmpeg pipes (recommended), or link the FFmpeg libraries (`ffmpeg-next`: faster
   scrubbing, but a much harder build on Windows)?
2. Save files: **answered**: no manual save, only autosave for crash recovery (Phase 10).
3. Old app stays untouched in `D:\AiBuild\Flash Video`: **answered**: yes, read-only.
1. FFmpeg pipes vs libraries: **answered**: use the FFmpeg program (pipes). If Phase 3 measurements are not good enough, switch to `ffmpeg-next` libraries.
