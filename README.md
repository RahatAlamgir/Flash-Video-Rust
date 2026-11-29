<p align="center">
  <img src="assets/app-icon.png" alt="Flash Video icon" width="110">
</p>

<h1 align="center">Flash Video</h1>
<hr>

<p align="center">
  A fast video editor for Windows. Multi-track timeline, text and shapes, keyframes, effects<br>
  and AI background removal that runs on your own PC, all in one small program.
</p>

<p align="center">
  <a href="https://github.com/RahatAlamgir/Flash-Video-Rust/releases/latest/download/Flash.Video.Setup.1.0.0.exe"><img alt="Download for Windows: Flash Video 1.0.0" src="https://img.shields.io/badge/DOWNLOAD%20FOR%20WINDOWS-FLASH%20VIDEO%201.0.0-2563eb?labelColor=555555&style=for-the-badge"></a>
</p>

<p align="center">
  <img alt="latest v1.0.0" src="https://img.shields.io/badge/latest-v1.0.0-0e7fbf?labelColor=555555">
  <img alt="Windows 10 | 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0e7fbf?labelColor=555555">
  <img alt="made with Rust" src="https://img.shields.io/badge/made%20with-Rust-e05d2c?labelColor=555555">
  <img alt="MIT licence, free to use" src="https://img.shields.io/badge/licence-MIT%20(free)-3da639?labelColor=555555">
</p>

![Flash Video: media library, preview, properties and a multi-track timeline](Doc/images/screenshot.webp)

## Download

[**Click here to download the installer**](https://github.com/RahatAlamgir/Flash-Video-Rust/releases/latest/download/Flash.Video.Setup.1.0.0.exe) (the download starts at once), then run it.
All versions are on the [releases page](https://github.com/RahatAlamgir/Flash-Video-Rust/releases). FFmpeg is downloaded on first start, with your permission.
Windows SmartScreen may warn because the installer is not code-signed: choose "More info", then "Run anyway".

## About this project

The old Tauri version (`D:\AiBuild\Flash Video`) was the feature spec. `Doc/PLAN.md` is the plan, `Doc/log.md` the
progress with date and time, `Doc/changes.md` every fix and change made afterwards.

## Features

- **Library:** import videos, sounds and pictures (button or drop on the window), grid or list view, drag onto the timeline.
- **Timeline:** several tracks, gaps, snapping (Alt turns it off), split / trim / delete / duplicate, split a video's sound
  into its own clip, zoom slider (the wheel scrolls), 20-step undo / redo with grouped drags.
- **Playback:** video and mixed sound from FFmpeg pipes, a sound-card clock, scrubbing.
- **Preview editing:** select, move (click onto the centre lines), resize, turn, align; zoom and pan the canvas; resize the
  canvas by its edge or from the Canvas size window (top bar).
- **Text, shapes (13), pictures** with fill, border, outline, background box, shadow and glow, drawn by `fv-render`
  (the same code for the preview and the export).
- **Properties:** playback, text, shape, audio and optional blocks (Appearance, Crop, Shadow and glow, Transitions,
  Keyframes, Remove background, Enhance) added from the right-click menu.
- **Keyframes** for everything that can move or fade (K key); **green-screen key** with an eyedropper; **Enhance**;
  **AI cut-out** of people (video) and products (video or picture).
- **Export** to MP4 / MKV with size, frame rate, quality and encoder (CPU, NVIDIA, Intel, AMD), progress and cancel.
- **No Save / Open:** the project is saved silently; after a crash the app offers "Restore your last session?".
- FFmpeg is found on the PC or downloaded (with a checksum) the first time.

## Run it

```powershell
cargo run --release -p fv-app
```

If FFmpeg is not on the PC, the app asks to download it. To use a folder you already have (development):

```powershell
$env:FV_FFMPEG_DIR = "C:\path\to\ffmpeg\bin"
```

## Make the installer

```powershell
installer\build.ps1
```

Builds the release program and `installer\Flash Video Setup <version>.exe` (needs NSIS; the script finds it). The installer is
per-user (`%LOCALAPPDATA%\Flash Video`, no administrator rights), adds a Start Menu shortcut, downloads FFmpeg if the PC has
none, and the uninstaller removes everything including the `ffmpeg` and `data` folders the app made.

## Structure

```
Cargo.toml          Workspace
assets/             App icon
installer/          NSIS script and build.ps1
Doc/                PLAN.md (the plan) and log.md (progress, newest on top)
crates/
  fv-core/          Project data and editing rules, undo, keyframe maths (no UI)
  fv-render/        Text, shapes, pictures, shadow and glow, colour grade and key (CPU)
  fv-media/         FFmpeg: find, download, probe, decode, thumbnails, film strips, waveforms
  fv-export/        Project -> FFmpeg filter graph -> video file, with progress and cancel
  fv-cutout/        AI cut-out: downloads ONNX Runtime and the models, makes masks
  fv-app/           The egui program (flash-video.exe)
    src/main.rs       Starts the window
    src/app.rs        Main app, lays out the panels
    src/actions.rs    Edits shared by buttons, menus and shortcuts
    src/cutout.rs     AI cut-out jobs in the background
    src/recovery.rs   Silent autosave and crash recovery
    src/panels/       media/, timeline/, preview/, properties/ (each split by job), toolbar
    src/playback/     Clock, mixer, sound output, video layers, scrubbing
    src/dialogs/      FFmpeg download, export, restore-session windows
    src/theme/        Colours, fonts, style
    src/widgets/      Shared pieces: pop-up window, buttons, colour picker, eyedropper, icons, one-pop-up-at-a-time rule
```

## Tests

```powershell
$env:FV_FFMPEG_DIR = "C:\path\to\ffmpeg\bin"; cargo test --workspace
```

Tests that run the real FFmpeg need it on this PC (they skip themselves without it). They make their own small videos, export
real files and read single pixels back. Tests of the real AI models and the real FFmpeg download are marked `#[ignore]`
(about 46 MB and 80 MB):

```powershell
cargo test -p fv-cutout --test real_ai -- --ignored --nocapture
cargo test -p fv-export --test export_real real_ai -- --ignored --nocapture
```

A few playback tests use the real clock and sound card; if the PC is very busy they can fail once and pass on a rerun.

## Differences from the old app

- Pure Rust, no web view; the look is egui's own, with the old colours.
- No preview copies: FFmpeg decodes whatever it can read.
- No manual Save / Open; crash recovery instead.
- A moved timeline clip stays in place (faded) while an outline shows where it will land; the timeline also scrolls up and down.
- The film strip is capped at 8000 px (graphics cards limit picture sizes).

## Licence

Free to use, copy, change and share: [MIT licence](LICENSE). Copyright (c) 2026 Rahat Alamgir.
