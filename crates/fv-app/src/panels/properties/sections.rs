//! The blocks of the panel: playback, text, shape, appearance, crop, shadow and glow, transitions, audio, source.

use super::controls::{Env, ROW_HEIGHT, card, choice, note, row};
use super::look::{Side, look_of, reset_crop, set_crop, set_glow_strength, set_opacity, set_rotation, set_shadow_strength, update_look};
use crate::cutout::CutoutManager;
use crate::format::{format_size, format_time};
use fv_cutout::Target;
use eframe::egui::{ColorImage, Context, RichText, TextureHandle, TextureOptions, Ui, vec2};
use fv_core::edit::update::{update_clip, update_clip_audio, update_overlay};
use fv_core::ids::ClipId;
use fv_core::model::asset::{AssetKind, MediaAsset};
use fv_core::model::clip::{Clip, ClipKind};
use fv_core::model::look::AnimationKind;
use fv_core::model::style::{ShapeKind, ShapeStyle, TextAlign};
use fv_core::motion::keyframes::motion_at;
use fv_core::timeline::math::{MAX_SPEED, MIN_SPEED};
use std::collections::HashMap;

pub const FONT_FAMILIES: [&str; 10] = ["Segoe UI", "Arial", "Verdana", "Trebuchet MS", "Georgia", "Times New Roman", "Impact", "Comic Sans MS", "Courier New", "Consolas"];

pub const SHAPE_KINDS: [(ShapeKind, &str); 13] = [
    (ShapeKind::Rectangle, "Rectangle"),
    (ShapeKind::Rounded, "Rounded rectangle"),
    (ShapeKind::Ellipse, "Ellipse"),
    (ShapeKind::Triangle, "Triangle"),
    (ShapeKind::Diamond, "Diamond"),
    (ShapeKind::Star, "Star"),
    (ShapeKind::Hexagon, "Hexagon"),
    (ShapeKind::Heart, "Heart"),
    (ShapeKind::Plus, "Plus"),
    (ShapeKind::ArrowRight, "Arrow right"),
    (ShapeKind::ArrowLeft, "Arrow left"),
    (ShapeKind::ArrowUp, "Arrow up"),
    (ShapeKind::ArrowDown, "Arrow down"),
];

pub const ANIMATIONS: [(AnimationKind, &str, &str); 8] = [
    (AnimationKind::None, "None", "None"),
    (AnimationKind::Fade, "Fade in", "Fade out"),
    (AnimationKind::SlideLeft, "Slide in from left", "Slide out to left"),
    (AnimationKind::SlideRight, "Slide in from right", "Slide out to right"),
    (AnimationKind::SlideUp, "Slide in from top", "Slide out to top"),
    (AnimationKind::SlideDown, "Slide in from bottom", "Slide out to bottom"),
    (AnimationKind::Zoom, "Zoom in", "Zoom out"),
    (AnimationKind::Pop, "Pop in", "Pop out"),
];

const DENOISE: [&str; 4] = ["Off", "Light", "Medium", "Strong"];

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// The value a slider shows: with keyframes, the value at the playhead.
fn at_playhead(clip: &Clip, playhead: f64) -> fv_core::model::keyframe::Motion {
    motion_at(clip, (playhead - clip.start).clamp(0.0, clip.duration()))
}

pub fn playback(env: &mut Env, ui: &mut Ui, clip: &Clip) {
    let id = clip.id;
    let playhead = env.editor.playhead;
    card(ui, "Playback", |ui| {
        env.slider_unit(ui, "Speed", clip.speed, MIN_SPEED..=MAX_SPEED, false, "x", move |p, v| {
            update_clip(p, id, Some(v), None);
        });
        let volume = at_playhead(clip, playhead).volume;
        env.slider(ui, "Volume", volume, 0.0..=1.0, true, move |p, v| {
            if !fv_core::edit::keyframes::change_at_playhead(p, id, playhead, |m| m.volume = v) {
                update_clip(p, id, None, Some(v));
            }
        });
    });
}

pub fn text(env: &mut Env, ui: &mut Ui, clip: &Clip) {
    let Some(style) = clip.overlay.as_ref().and_then(|o| o.text.clone()) else { return };
    let id = clip.id;
    card(ui, "Text", |ui| {
        env.text_area(ui, &style.text, move |p, v| update_overlay(p, id, |o| {
            if let Some(t) = &mut o.text {
                t.text = v;
            }
        }));
        let fonts = strings(&FONT_FAMILIES);
        let current = FONT_FAMILIES.iter().position(|f| *f == style.font_family).unwrap_or(0);
        env.combo(ui, "font", "Font", &fonts, current, move |p, i| update_overlay(p, id, |o| {
            if let Some(t) = &mut o.text {
                t.font_family = FONT_FAMILIES[i].to_owned();
            }
        }));
        env.number(ui, "Size", style.font_size, 0.01..=0.5, 0.2, 100.0, "%", move |p, v| update_overlay(p, id, |o| {
            if let Some(t) = &mut o.text {
                t.font_size = v;
            }
        }));
        ui.horizontal(|ui| {
            if choice(ui, RichText::new("B").strong(), style.bold, "Bold") {
                env.once(|p| update_overlay(p, id, |o| o.text.iter_mut().for_each(|t| t.bold = !style.bold)));
            }
            if choice(ui, RichText::new("I").italics(), style.italic, "Italic") {
                env.once(|p| update_overlay(p, id, |o| o.text.iter_mut().for_each(|t| t.italic = !style.italic)));
            }
            ui.separator();
            for (align, name, hint) in [(TextAlign::Left, "Left", "Align left"), (TextAlign::Center, "Centre", "Align centre"), (TextAlign::Right, "Right", "Align right")] {
                if choice(ui, name, style.align == align, hint) {
                    env.once(|p| update_overlay(p, id, |o| o.text.iter_mut().for_each(|t| t.align = align)));
                }
            }
        });
        env.color(ui, "Colour", &style.color, move |p, v| update_overlay(p, id, |o| {
            if let Some(t) = &mut o.text {
                t.color = v;
            }
        }));
        env.checkbox(ui, "Outline", style.outline, move |p, v| update_overlay(p, id, |o| o.text.iter_mut().for_each(|t| t.outline = v)));
        env.checkbox(ui, "Background box", style.background, move |p, v| update_overlay(p, id, |o| o.text.iter_mut().for_each(|t| t.background = v)));
        if style.background {
            env.color(ui, "Box colour", &style.background_color, move |p, v| update_overlay(p, id, |o| {
            if let Some(t) = &mut o.text {
                t.background_color = v;
            }
        }));
        }
    });
}

fn shape_icon(ctx: &Context, icons: &mut HashMap<ShapeKind, TextureHandle>, kind: ShapeKind) -> TextureHandle {
    icons
        .entry(kind)
        .or_insert_with(|| {
            let style = ShapeStyle { kind, fill_color: "#c6cddd".into(), border: false, ..ShapeStyle::default() };
            let b = fv_render::render_shape(&style, 1.0, 1.0, 44.0, 44.0, None);
            let image = ColorImage::from_rgba_premultiplied([b.width as usize, b.height as usize], &b.rgba);
            ctx.load_texture(format!("shape-icon-{kind:?}"), image, TextureOptions::LINEAR)
        })
        .clone()
}

pub fn shape(env: &mut Env, ui: &mut Ui, ctx: &Context, icons: &mut HashMap<ShapeKind, TextureHandle>, clip: &Clip) {
    let Some(style) = clip.overlay.as_ref().and_then(|o| o.shape.clone()) else { return };
    let id = clip.id;
    card(ui, "Shape", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (kind, name) in SHAPE_KINDS {
                let texture = shape_icon(ctx, icons, kind);
                let button = eframe::egui::Button::image(eframe::egui::Image::new(&texture).fit_to_exact_size(vec2(22.0, 22.0))).selected(style.kind == kind);
                if ui.add(button).on_hover_text(name).clicked() {
                    env.once(|p| update_overlay(p, id, |o| o.shape.iter_mut().for_each(|s| s.kind = kind)));
                }
            }
        });
        env.color(ui, "Fill", &style.fill_color, move |p, v| update_overlay(p, id, |o| {
            if let Some(s) = &mut o.shape {
                s.fill_color = v;
            }
        }));
        env.slider(ui, "Fill opacity", style.fill_opacity, 0.0..=1.0, true, move |p, v| update_overlay(p, id, |o| o.shape.iter_mut().for_each(|s| s.fill_opacity = v)));
        env.checkbox(ui, "Border", style.border, move |p, v| update_overlay(p, id, |o| o.shape.iter_mut().for_each(|s| s.border = v)));
        if style.border {
            env.color(ui, "Border colour", &style.border_color, move |p, v| update_overlay(p, id, |o| {
            if let Some(s) = &mut o.shape {
                s.border_color = v;
            }
        }));
            env.number(ui, "Thickness", style.border_width, 0.001..=0.2, 0.05, 100.0, "%", move |p, v| update_overlay(p, id, |o| o.shape.iter_mut().for_each(|s| s.border_width = v)));
            env.slider(ui, "Border opacity", style.border_opacity, 0.0..=1.0, true, move |p, v| update_overlay(p, id, |o| o.shape.iter_mut().for_each(|s| s.border_opacity = v)));
        }
    });
}

pub fn appearance(env: &mut Env, ui: &mut Ui, clip: &Clip) {
    let id = clip.id;
    let playhead = env.editor.playhead;
    let m = at_playhead(clip, playhead);
    card(ui, "Appearance", |ui| {
        env.slider(ui, "Opacity", m.opacity, 0.0..=1.0, true, move |p, v| set_opacity(p, id, playhead, v));
        env.number(ui, "Rotation", m.rotation, -1440.0..=1440.0, 1.0, 1.0, "\u{b0}", move |p, v| set_rotation(p, id, playhead, v));
        note(ui, "Turn it with the round handle above it in the preview (hold Shift to click onto 15\u{b0} steps).");
    });
}

pub fn crop(env: &mut Env, ui: &mut Ui, clip: &Clip) {
    let id = clip.id;
    let playhead = env.editor.playhead;
    let c = at_playhead(clip, playhead).crop;
    card(ui, "Crop", |ui| {
        for (side, name, value) in [(Side::Left, "Left", c.left), (Side::Top, "Top", c.top), (Side::Right, "Right", c.right), (Side::Bottom, "Bottom", c.bottom)] {
            env.slider(ui, name, value, 0.0..=0.9, true, move |p, v| set_crop(p, id, playhead, side, v));
        }
        if ui.button("Reset crop").clicked() {
            env.once(|p| reset_crop(p, id, playhead));
        }
    });
}

pub fn effects(env: &mut Env, ui: &mut Ui, clip: &Clip) {
    let Some(look) = look_of(clip) else { return };
    let fx = look.effects;
    let id = clip.id;
    let playhead = env.editor.playhead;
    let m = at_playhead(clip, playhead);
    card(ui, "Shadow and glow", |ui| {
        env.checkbox(ui, "Shadow", fx.shadow, move |p, v| update_look(p, id, |l| l.effects.shadow = v));
        if fx.shadow {
            env.color(ui, "Colour", &fx.shadow_color, move |p, v| update_look(p, id, |l| l.effects.shadow_color = v));
            env.slider(ui, "Strength", m.shadow_opacity, 0.0..=1.0, true, move |p, v| set_shadow_strength(p, id, playhead, v));
            env.number(ui, "Blur", fx.shadow_blur, 0.0..=0.15, 0.05, 100.0, "%", move |p, v| update_look(p, id, |l| l.effects.shadow_blur = v));
            env.number(ui, "Distance", fx.shadow_distance, 0.0..=0.15, 0.05, 100.0, "%", move |p, v| update_look(p, id, |l| l.effects.shadow_distance = v));
            env.number(ui, "Angle", fx.shadow_angle, 0.0..=360.0, 1.0, 1.0, "\u{b0}", move |p, v| update_look(p, id, |l| l.effects.shadow_angle = v));
        }
        env.checkbox(ui, "Glow", fx.glow, move |p, v| update_look(p, id, |l| l.effects.glow = v));
        if fx.glow {
            env.color(ui, "Colour ", &fx.glow_color, move |p, v| update_look(p, id, |l| l.effects.glow_color = v));
            env.slider(ui, "Strength ", m.glow_opacity, 0.0..=1.0, true, move |p, v| set_glow_strength(p, id, playhead, v));
            env.number(ui, "Size", fx.glow_size, 0.0..=0.15, 0.05, 100.0, "%", move |p, v| update_look(p, id, |l| l.effects.glow_size = v));
        }
    });
}

pub fn transitions(env: &mut Env, ui: &mut Ui, clip: &Clip) {
    let Some(look) = look_of(clip) else { return };
    let a = look.animation;
    let id = clip.id;
    let title = if clip.kind == ClipKind::Video { "Transitions" } else { "Animation" };
    let index_of = |kind: AnimationKind| ANIMATIONS.iter().position(|(k, _, _)| *k == kind).unwrap_or(0);
    card(ui, title, |ui| {
        let ins: Vec<String> = ANIMATIONS.iter().map(|(_, i, _)| (*i).to_owned()).collect();
        let outs: Vec<String> = ANIMATIONS.iter().map(|(_, _, o)| (*o).to_owned()).collect();
        env.combo(ui, "anim-in", "Enter", &ins, index_of(a.in_kind), move |p, i| update_look(p, id, |l| l.animation.in_kind = ANIMATIONS[i].0));
        env.number(ui, "Seconds", a.in_duration, 0.0..=30.0, 0.05, 1.0, "", move |p, v| update_look(p, id, |l| l.animation.in_duration = v));
        env.combo(ui, "anim-out", "Exit", &outs, index_of(a.out_kind), move |p, i| update_look(p, id, |l| l.animation.out_kind = ANIMATIONS[i].0));
        env.number(ui, "Seconds ", a.out_duration, 0.0..=30.0, 0.05, 1.0, "", move |p, v| update_look(p, id, |l| l.animation.out_duration = v));
        if clip.kind == ClipKind::Video {
            note(ui, "For a crossfade, put the next video on a track above, overlapping the end of this one, and give it a Fade enter.");
        }
    });
}

/// Sound clean-up. Only for the clip that really plays the sound.
pub fn audio(env: &mut Env, ui: &mut Ui, clip: &Clip, asset: Option<&MediaAsset>) {
    let plays_sound = clip.kind == ClipKind::Audio || (clip.kind == ClipKind::Video && asset.is_some_and(|a| a.has_audio) && !clip.audio_detached);
    if !plays_sound {
        return;
    }
    let a = clip.audio.clone();
    let id: ClipId = clip.id;
    card(ui, "Audio", |ui| {
        env.combo(ui, "denoise", "Noise", &strings(&DENOISE), usize::from(a.denoise).min(3), move |p, i| update_clip_audio(p, id, |s| s.denoise = i as u8));
        env.checkbox(ui, "Reduce rumble (low cut)", a.low_cut, move |p, v| update_clip_audio(p, id, |s| s.low_cut = v));
        env.checkbox(ui, "Even out loudness", a.normalize, move |p, v| update_clip_audio(p, id, |s| s.normalize = v));
        env.number(ui, "Fade in", a.fade_in, 0.0..=60.0, 0.05, 1.0, " s", move |p, v| update_clip_audio(p, id, |s| s.fade_in = v));
        env.number(ui, "Fade out", a.fade_out, 0.0..=60.0, 0.05, 1.0, " s", move |p, v| update_clip_audio(p, id, |s| s.fade_out = v));
        note(ui, "Noise, rumble and loudness are applied when you export. Fades also play in the preview.");
    });
}

/// Facts about the file.
pub fn source(ui: &mut Ui, asset: &MediaAsset) {
    card(ui, "Source", |ui| {
        let row = |ui: &mut Ui, name: &str, value: String| {
            row(ui, name, |ui| ui.add(eframe::egui::Label::new(value).wrap()));
        };
        if asset.kind != AssetKind::Audio {
            row(ui, "Resolution", format!("{} x {}", asset.width, asset.height));
        }
        if asset.fps > 0.0 {
            row(ui, "Frame rate", format!("{} fps", (asset.fps * 100.0).round() / 100.0));
        }
        if asset.kind != AssetKind::Image {
            row(ui, "Length", format_time(asset.duration));
        }
        row(ui, "Size", format_size(asset.size));
        row(ui, "Path", asset.path.display().to_string());
    });
}

/// Keyframes: add one at the playhead, go to one, remove one. Returns a moment to move the playhead to.
pub fn keyframes(env: &mut Env, ui: &mut Ui, clip: &Clip) -> Option<f64> {
    use fv_core::edit::keyframes::{keyframe_index_at, local_time_of, remove_keyframe, toggle_keyframe_at_playhead};
    let id = clip.id;
    let playhead = env.editor.playhead;
    let local = local_time_of(clip, playhead);
    let on_key = local.is_some_and(|t| keyframe_index_at(clip, t).is_some());
    let mut seek = None;
    card(ui, "Keyframes", |ui| {
        let text = match local {
            None => "Move the playhead onto this clip to add a keyframe.",
            Some(_) if !clip.keyframes.is_empty() => "Move the playhead and change anything (drag it, turn it, move a slider): a keyframe is made at the playhead.",
            Some(_) if clip.kind == ClipKind::Audio => "A keyframe records the volume at this moment. Add one, move the playhead, change the volume, and it glides.",
            Some(_) => "A keyframe records everything at this moment: position, size, turn, opacity, crop and volume. Add one, move the playhead, change any of them, and they glide.",
        };
        note(ui, text);
        let label = if on_key { "Remove keyframe here (K)" } else { "Add keyframe here (K)" };
        if ui.add_enabled(local.is_some(), eframe::egui::Button::new(label)).clicked() {
            env.once(|p| toggle_keyframe_at_playhead(p, id, playhead));
        }
        let mut remove = None;
        for (i, k) in clip.keyframes.iter().enumerate() {
            ui.horizontal(|ui| {
                let go_width = (ui.available_width() - ROW_HEIGHT - ui.spacing().item_spacing.x).max(40.0);
                if ui.add(eframe::egui::Button::new(format!("{:.2} s", k.time)).min_size(vec2(go_width, ROW_HEIGHT))).on_hover_text("Go to this keyframe").clicked() {
                    seek = Some(clip.start + k.time);
                }
                if ui.add(eframe::egui::Button::new("x").min_size(vec2(ROW_HEIGHT, ROW_HEIGHT))).on_hover_text("Remove this keyframe").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            env.once(|p| remove_keyframe(p, id, i));
        }
    });
    seek
}

/// Remove one colour (a green screen).
pub fn background(env: &mut Env, ui: &mut Ui, clip: &Clip, picking: &mut Option<ClipId>, cutouts: &CutoutManager, action: &mut Option<CutoutAction>) {
    let chroma = match (&clip.transform, &clip.overlay) {
        (Some(t), _) if clip.kind == ClipKind::Video => t.chroma.clone(),
        (_, Some(o)) => o.chroma.clone(),
        _ => return,
    };
    let id = clip.id;
    card(ui, "Remove background", |ui| {
        env.checkbox(ui, "Remove one colour (green screen)", chroma.enabled, move |p, v| update_look(p, id, |l| l.chroma.enabled = v));
        if chroma.enabled {
            env.color(ui, "Colour", &chroma.color, move |p, v| update_look(p, id, |l| l.chroma.color = v));
            let picking_now = *picking == Some(id);
            if choice(ui, if picking_now { "Click the colour in the preview..." } else { "Pick the colour from the preview" }, picking_now, "Take the colour from the video in the preview") {
                *picking = if picking_now { None } else { Some(id) };
            }
            env.slider(ui, "Range", chroma.similarity, 0.0..=1.0, true, move |p, v| update_look(p, id, |l| l.chroma.similarity = v));
            env.slider(ui, "Soft edge", chroma.softness, 0.0..=1.0, true, move |p, v| update_look(p, id, |l| l.chroma.softness = v));
            note(ui, "Everything close to the colour becomes see-through, so what is on the tracks below shows instead. Raise Range until the background is gone, and Soft edge to blend the border.");
        }
        ai_cutout(ui, clip, cutouts, action);
    });
}

/// Clean-up for videos: noise, sharpness and colour.
pub fn enhance(env: &mut Env, ui: &mut Ui, clip: &Clip) {
    use super::look::{EnhanceValue, set_enhance_value, update_enhance};
    use fv_core::model::look::EnhanceSettings;
    let Some(e) = clip.transform.as_ref().map(|t| t.enhance.clone()) else { return };
    let id = clip.id;
    let playhead = env.editor.playhead;
    let m = at_playhead(clip, playhead);
    card(ui, "Enhance", |ui| {
        note(ui, "With keyframes, Sharpen, Brightness, Contrast and Colour are set at the playhead and change over time.");
        env.combo(ui, "enh-denoise", "Noise", &strings(&DENOISE), usize::from(e.denoise).min(3), move |p, i| update_enhance(p, id, |s| s.denoise = i as u8));
        env.slider(ui, "Sharpen", m.sharpen, 0.0..=1.0, true, move |p, v| set_enhance_value(p, id, playhead, EnhanceValue::Sharpen, v));
        env.slider(ui, "Brightness", m.brightness, -0.5..=0.5, true, move |p, v| set_enhance_value(p, id, playhead, EnhanceValue::Brightness, v));
        env.slider(ui, "Contrast", m.contrast, 0.5..=1.5, true, move |p, v| set_enhance_value(p, id, playhead, EnhanceValue::Contrast, v));
        env.slider(ui, "Colour", m.saturation, 0.0..=2.0, true, move |p, v| set_enhance_value(p, id, playhead, EnhanceValue::Saturation, v));
        env.checkbox(ui, "Smooth slow motion", e.smooth_slow, move |p, v| update_enhance(p, id, |s| s.smooth_slow = v));
        ui.horizontal(|ui| {
            if ui.button("Auto enhance").clicked() {
                env.once(|p| update_enhance(p, id, |s| *s = EnhanceSettings { denoise: 1, sharpen: 0.35, contrast: 1.08, saturation: 1.1, ..EnhanceSettings::default() }));
            }
            if ui.button("Reset").clicked() {
                env.once(|p| update_enhance(p, id, |s| *s = EnhanceSettings::default()));
            }
        });
        note(ui, "Colour changes show here. Noise, sharpening and smooth slow motion are applied when you export.");
    });
}

/// What the AI cut-out part of the block asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutoutAction {
    Choose(ClipId, Target),
    Start(ClipId, Target),
    ConfirmDownload,
    Cancel,
    Remove(ClipId),
}

/// The AI cut-out: choose what to keep (a person or a product), press the button, and an AI model removes the background.
fn ai_cutout(ui: &mut Ui, clip: &Clip, cutouts: &CutoutManager, action: &mut Option<CutoutAction>) {
    let id = clip.id;
    ui.separator();
    ui.label(RichText::new("AI cut-out").strong());
    let mine = cutouts.running.as_ref().filter(|r| r.job.clip == id);
    let busy = cutouts.is_busy();
    let target = mine.map_or_else(|| cutouts.target_of(clip), |r| r.job.target);
    ui.horizontal(|ui| {
        ui.add_enabled_ui(mine.is_none(), |ui| {
            if choice(ui, "Person", target == Target::Person, "People in video: soft hair edges, steady from frame to frame") {
                *action = Some(CutoutAction::Choose(id, Target::Person));
            }
            if choice(ui, "Product", target == Target::Product, "Products and objects: keeps the main object of the picture") {
                *action = Some(CutoutAction::Choose(id, Target::Product));
            }
        });
    });

    if let Some(r) = mine {
        let text = if r.downloading {
            "Downloading the AI files..."
        } else if r.preview {
            "Making the preview..."
        } else {
            "Cutting out the background..."
        };
        ui.add(eframe::egui::ProgressBar::new(r.progress.clamp(0.0, 1.0)).text(format!("{text} {:.0}%", r.progress * 100.0)));
        if ui.button("Cancel").clicked() {
            *action = Some(CutoutAction::Cancel);
        }
        return;
    }
    if let Some(job) = cutouts.asking.as_ref().filter(|j| j.clip == id) {
        note(ui, &format!("The first time, the AI engine and a small model (about {} MB) are downloaded into this app's data folder. The picture is cut out on this PC; nothing is sent anywhere.", cutouts.download_mb(job.target)));
        ui.horizontal(|ui| {
            if ui.button("Download and cut out").clicked() {
                *action = Some(CutoutAction::ConfirmDownload);
            }
            if ui.button("Not now").clicked() {
                *action = Some(CutoutAction::Cancel);
            }
        });
        return;
    }
    ui.horizontal(|ui| {
        let label = if clip.cutout().is_some() { "Cut out again" } else { "Cut out the background" };
        if ui.add_enabled(!busy, eframe::egui::Button::new(label)).clicked() {
            *action = Some(CutoutAction::Start(id, target));
        }
        if clip.cutout().is_some() && ui.button("Remove cut-out").clicked() {
            *action = Some(CutoutAction::Remove(id));
        }
    });
    let text = if clip.cutout_outdated() {
        "This clip was lengthened after the cut-out was made, so the cut-out is not used. Press Cut out again.".to_owned()
    } else if let Some(cut) = clip.cutout() {
        format!("Done ({}). {}", if cut.target == Target::Person { "person" } else { "product" }, if clip.kind == ClipKind::Video { "It covers the part of the clip you had when you pressed the button; if you lengthen the clip, cut it out again." } else { "" })
    } else {
        let mb = cutouts.download_mb(target);
        if mb > 0 { format!("The first time, about {mb} MB are downloaded (you are asked first).") } else { "Runs on this PC; nothing is sent anywhere.".to_owned() }
    };
    note(ui, &text);
}
