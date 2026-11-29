# Change log (fixes, changes, updates)

Everything fixed, changed or updated **after** the 10 build phases is recorded here, not in `log.md`
(`log.md` stays the history of the phases).
**Newest at the top, oldest at the bottom.** Add new entries right under this line.

---

## 2026-11-29 | README header like Flash Editor, direct download button

- README top now follows the Flash Editor page: centred icon, title with a line under it, a two-line description, a big two-colour **DOWNLOAD FOR WINDOWS | FLASH VIDEO 1.0.0** button, and small badges (latest v1.0.0, Windows 10 | 11, made with Rust, MIT licence).
- The button and the "Click here" link go to `.../releases/latest/download/Flash.Video.Setup.1.0.0.exe`: a direct link, so the download starts at once.
- The link names the file, so it needs updating with each new version (or upload the installer with a fixed name such as `Flash-Video-Setup.exe` and the link never changes).
- The badges are small pictures loaded from img.shields.io when the page is viewed. Nothing committed or pushed.

---

## 2026-11-29 | README with screenshot, icon, download link, and a free licence

- **README top:** app icon, title, a **Download for Windows** link (the latest GitHub release), your screenshot (`Doc/images/screenshot.webp`), a Download section (installer name, FFmpeg first start, SmartScreen note), and a Licence section at the bottom.
- **Licence:** new `LICENSE` file, **MIT** (free to use, copy, change and share, including for money; only the copyright line must stay). Copyright line says "2026 Rahat Alamgir". Set `license = "MIT"` in `Cargo.toml` for every crate.
- Checked: `cargo check` clean. The download link works once the release is published and the README is pushed. Nothing committed or pushed.

---

## 2026-11-29 | Version 1.0.0

- Version raised from 0.1.0 to **1.0.0** (`Cargo.toml`, the crate links in `fv-app` and `fv-render`, `installer/flash-video.nsi`). The old 0.1.0 installer was removed.
- Built: `target/release/flash-video.exe` and `installer/Flash Video Setup 1.0.0.exe`. All tests pass. Nothing committed, tagged or pushed.

---

## 2026-11-29 | Quick project check and release build

- Checked: clippy with warnings as errors (clean), all tests (fv-app 141, fv-core 79, fv-export 59...: all pass), working folder (build output, data, ffmpeg and installers are git-ignored; nothing odd to commit).
- Fixed: README said "Canvas menu" and did not list `src/widgets/`; both updated.
- Not a problem, left alone: `cargo fmt --check` differs on files I did not touch (the project was never rustfmt-formatted; it uses long lines).
- Built: `target/release/flash-video.exe` and `installer/Flash Video Setup 0.1.0.exe` (version 0.1.0, unchanged). Nothing committed or pushed.

---

## 2026-11-29 | Fix of the fix: gap above pop-up buttons, name column too narrow

- **Found from your screenshots:** (1) Export and Canvas size had a big empty gap above the buttons: the button row took all the height the window had left. It is now exactly one button high (`widgets/buttons.rs`). (2) In Properties the name column shrank to the text, so Blur / Distance / Angle / Size / Seconds boxes sat right after their names while Colour / Strength / Enter did not line up: the 92 px column was only a maximum. It is now a minimum (`row()` in `properties/controls.rs`).
- **New tests** (so this is measured, not guessed): rows with short and long names start their control at the same x; a button row is one button high and at the right edge; rows are the same height.
- Checked: clippy clean, all tests pass. Still not checked by eye.

---

## 2026-11-29 | Properties panel alignment, Export / Canvas spacing, one control height

- **Properties panel:** every row now has the same layout: the name in a fixed-width column on the left (92 px) and its control filling the rest. Applies to sliders (the name used to sit above them), number boxes, colour swatches, drop-downs (now fill the row), and the Source facts. New `row()` helper in `properties/controls.rs`; Speed shows its value as "1.00x" through a unit on the slider.
- Keyframe rows: the time button fills the row and the "x" is a same-size square button on the right. Person / Product, Pick-the-colour, bold / italic / align buttons use one `choice()` style (same height, selected = highlighted).
- **Whole app:** buttons, number boxes and drop-downs are all 24 px high (`theme/style.rs`).
- **Export window:** narrower (334 px, was 420) with the label column fitted to its drop-downs, so there is no empty strip on the right. **Canvas size:** "Follow the first video" is a normal button and the extra gap above the hint text is gone.
- Checked: clippy clean, all workspace tests pass (the slider-drag test was moved to the new row layout). Not checked by eye.

---

## 2026-11-29 | One button style for all pop-ups

- **Wrong:** pop-up buttons had different looks and some sat on the left, some on the right.
- **Changed:** new `widgets/buttons.rs` with the colour picker's style: the main action is blue, bold and rightmost; other buttons are plain; all the same height (28) and at least 84 wide; the row is always at the right edge. Used by the colour picker, Canvas size (OK / Cancel), Export (all screens), FFmpeg download (all screens), "Restore your last session?" (Restore / Start fresh), and the top-bar Export button.
- **Rule:** new pop-ups use `buttons::row` / `primary` / `secondary`, never a plain `ui.button`.
- Checked: clippy clean, fv-app tests pass (138). Not checked by eye.

---

## 2026-11-29 | Pop-up rule: no X button, Cancel instead; title bar colour

- **Rule (new):** pop-ups have no X button. Every pop-up is closed with its own **Cancel** (and OK where it applies).
- **Title bar colour:** the pop-up title bar was a different grey from the window body. It now has the same colour as the body (`w.open.weak_bg_fill = BG_1` in `theme/style.rs`).
- **Colour picker:** X removed (OK / Cancel only).
- **Canvas size:** X removed; new **OK / Cancel** buttons. The size still changes live while you pick; Cancel puts back the size the canvas had when the window opened. Opening another pop-up counts as Cancel.
- **Export:** "Close" is now "Cancel" (choose / failed screens) and "OK" on the "video is ready" screen. **FFmpeg download:** "Close" is now "Cancel".
- Checked: clippy clean, fv-app tests pass (138). Not checked by eye.

---

## 2026-11-29 | One pop-up at a time

- **Wrong:** Canvas size, Export, the colour picker and a right-click menu could all be open together.
- **Changed:** whatever opens last stays; the others close themselves (the colour picker acts like Cancel and puts the old colour back). A right-click outside the windows counts as opening a menu, so it closes any open window. New `widgets/exclusive.rs` (1 test); hooked into the Canvas button and label, Export, the colour picker and `app.rs`.
- A running export is not stopped when its window closes; press Export again to see it.
- Checked: clippy clean, fv-app tests pass (138). Not checked by eye.

---

## 2026-11-29 | Selected media card border

- **Wrong:** a selected card in the media grid showed its blue border on the left, right and bottom, but the top line was cut off (the border was drawn outside the picture and the scroll area clipped it).
- **Changed:** the border is now drawn inside the picture (`panels/media/card.rs`), so all four sides show.
- Checked: clippy clean. Not checked by eye.

---

## 2026-11-29 | Round 2: colour picker layout, Canvas button, media names

- **Colour picker redone to match your picture:** big saturation / brightness square with a vertical hue bar; on the right New / Current, Hex, R, G, B and an **Eyedropper** button; below it **Recent**, **My swatches** with "+ Save this color" (right-click a saved swatch to remove it), a row of ready-made colours, and **OK / Cancel**. The colour still changes on the page while you pick; Cancel (or the X) puts the old colour back; OK adds it to Recent. Recent and saved colours are kept in `data/settings/swatches.json` (new `widgets/swatches.rs`, 3 tests; `serde` added to fv-app).
- **Canvas button** is now a normal button like Text and Shape (it only looks "pressed" while its window is open).
- **Media cut-off:** long file names in the grid were cut to one line ("2026-10-13 10-..."). They now use two lines (card name area taller), and the full name is still in the hover text.
- Checked: clippy clean, all tests pass (fv-app 137), picker window test opens it, clicks the square, and cancels back to the old colour. Not checked by eye.

---

## 2026-11-29 | Round 1: top bar, timeline, pop-ups, colour picker

- **Canvas size** is now a window you can drag (it stays open until you press the button again or its X) instead of a drop-down. It shows preset cards with a little picture of each shape, the size and the ratio, a custom width x height, and "Follow the first video". The label under the canvas opens the same window. (`panels/preview/canvas_menu.rs`)
- **Picture button removed** from the top bar (pictures are imported in the media panel).
- **Timeline starts with 3 tracks** (was 2): `DEFAULT_TRACKS` in `fv-core/model/project.rs`; two core tests updated.
- **Split and Delete are icons** (scissors-style cut and bin), drawn with shapes so they look the same on every PC (`widgets/icons.rs`). The play bar also uses icons: play / pause, go to start, go to end.
- **Timeline wheel:** the wheel scrolls the tracks up and down, Shift + wheel scrolls left and right, and the wheel no longer zooms (zoom is the slider and the + / - buttons). Removed the unused zoom-around-mouse maths. Test replaced.
- **Every pop-up can be dragged:** Export, Restore, FFmpeg download, Canvas size and the colour picker open in the middle and move by their title bar (`widgets/popup.rs`, with a drag test).
- **New colour picker** (`widgets/color_picker.rs`): a swatch opens a movable window with a saturation / brightness square, a hue bar, the new colour next to the old one (click to go back), `#rrggbb` box, R / G / B numbers and 16 ready-made colours.
- **Eyedropper** (`widgets/eyedropper.rs`): the pipette button takes a screenshot of the program window, then a click picks the colour under the pointer (a magnifier shows the pixels and the hex); Esc cancels. It works inside this window only (including the video preview), not on other programs.
- Checked: clippy clean, all workspace tests pass (fv-app 134). Not checked by eye: how the new windows look, and the eyedropper on a real screenshot (the tests use a fake one).

---

## 2026-11-29 | Change log started

- Phases 0-10 are finished. From now on every fix, change and update is written in this file, with date, what was wrong or wanted, what was changed, and how it was checked.
