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
  fv-render/        Drawing text, shapes, effects (preview + export) [Phase 6]
  fv-media/         FFmpeg: find, download, probe, decode          [Phase 2-3]
  fv-export/        Export with FFmpeg                              [Phase 8]
  fv-cutout/        AI cut-out                                      [Phase 9]
  fv-app/           The egui program (flash-video.exe)
    src/main.rs     Starts the window
    src/app.rs      Main app, lays out the panels
    src/theme/      Colours, fonts, style
    src/panels/     One file per screen area
```

## Status

Phase 0 (set up): empty four-panel window with the dark theme.
