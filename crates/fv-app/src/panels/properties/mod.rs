//! The Properties panel: what is selected, and the blocks that edit it.

pub mod blocks;
mod controls;
mod look;
mod sections;

#[cfg(test)]
mod tests;

pub use blocks::PropertiesView;

use crate::format::format_time;
use crate::panels::timeline::clip_color;
use crate::state::AppState;
use crate::theme::colors::*;
use blocks::BlockId;
use controls::{Env, card, note};
use eframe::egui::{RichText, ScrollArea, Ui};
use fv_core::model::asset::{AssetKind, MediaAsset};
use fv_core::model::clip::{Clip, ClipKind};

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let ctx = ui.ctx().clone();
    let now = AppState::now(&ctx);
    ui.heading("Properties");
    ui.separator();

    state.properties.forget_missing(&state.editor.project);
    let selected_clip = state.editor.selected_clip.and_then(|id| state.editor.project.clip(id)).cloned();
    let selected_asset = state.editor.selected_asset.and_then(|id| state.editor.project.asset(id)).cloned();
    if let Some(clip) = &selected_clip {
        state.properties.sync(clip);
    }

    let mut changed = false;
    let mut cutout_action = None;
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match (&selected_clip, &selected_asset) {
        (Some(clip), _) => {
            let AppState { editor, properties, playback, cutouts, .. } = state;
            let asset = clip.asset_id.and_then(|a| editor.project.asset(a)).cloned();
            let shown = properties.shown(clip);
            let hint = properties.has_hidden(clip);
            let mut env = Env::new(editor, now);
            let (seek, asked) = clip_blocks(&mut env, ui, &ctx, properties, cutouts, clip, asset.as_ref(), &shown, hint);
            cutout_action = asked;
            changed = env.changed;
            if changed {
                playback.project_changed(editor);
            }
            if let Some(t) = seek {
                playback.seek(editor, t);
            }
        }
        (None, Some(asset)) => {
            head(ui, asset.name.clone(), &asset_kind_label(asset), kind_color(asset));
            sections::source(ui, asset);
        }
        (None, None) => empty(ui, state),
    });
    let _ = changed;
    if let Some(action) = cutout_action {
        apply_cutout_action(state, &ctx, now, action);
    }
}

fn apply_cutout_action(state: &mut AppState, ctx: &eframe::egui::Context, now: f64, action: sections::CutoutAction) {
    use sections::CutoutAction::*;
    match action {
        Choose(id, target) => {
            state.cutouts.choice.insert(id, target);
        }
        Start(id, target) => {
            if let Err(message) = state.cutouts.start(ctx, &state.editor.project, id, target) {
                state.toasts.error(message);
            }
        }
        ConfirmDownload => state.cutouts.confirm_download(ctx),
        Cancel => state.cutouts.cancel(),
        Remove(id) => crate::cutout::remove(state, now, id),
    }
}

fn asset_kind_label(asset: &MediaAsset) -> String {
    match asset.kind {
        AssetKind::Video => "Video",
        AssetKind::Audio => "Sound",
        AssetKind::Image => "Picture",
    }
    .to_owned()
}

fn kind_color(asset: &MediaAsset) -> eframe::egui::Color32 {
    clip_color(match asset.kind {
        AssetKind::Video => ClipKind::Video,
        AssetKind::Audio => ClipKind::Audio,
        AssetKind::Image => ClipKind::Image,
    })
}

fn head(ui: &mut Ui, name: String, kind: &str, color: eframe::egui::Color32) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(eframe::egui::vec2(6.0, 34.0), eframe::egui::Sense::hover());
        ui.painter().rect_filled(rect, 3.0, color);
        ui.vertical(|ui| {
            ui.label(RichText::new(name).strong().size(14.0));
            ui.label(RichText::new(kind).color(TEXT_DIM).size(12.0));
        });
    });
    ui.add_space(8.0);
}

fn empty(ui: &mut Ui, state: &AppState) {
    ui.add_space(24.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("Nothing selected").size(15.0));
        ui.label(RichText::new("Select a clip on the timeline or in the preview to edit it.").color(TEXT_DIM));
    });
    ui.add_space(16.0);
    let p = &state.editor.project;
    card(ui, "Project", |ui| {
        let canvas = p.canvas_size();
        ui.label(format!("Canvas  {} x {}", canvas.width, canvas.height));
        ui.label(format!("Clips  {}", p.clips.len()));
        ui.label(format!("Length  {}", format_time(p.total_duration())));
    });
}

fn kind_label(clip: &Clip) -> &'static str {
    match clip.kind {
        ClipKind::Video => "Video",
        ClipKind::Text => "Text",
        ClipKind::Image => "Picture",
        ClipKind::Audio => "Sound",
        ClipKind::Shape => "Shape",
    }
}

#[allow(clippy::too_many_arguments)]
fn clip_blocks(env: &mut Env, ui: &mut Ui, ctx: &eframe::egui::Context, props: &mut PropertiesView, cutouts: &crate::cutout::CutoutManager, clip: &Clip, asset: Option<&MediaAsset>, shown: &[BlockId], hint: bool) -> (Option<f64>, Option<sections::CutoutAction>) {
    let mut seek = None;
    let mut action = None;
    let name = match clip.kind {
        ClipKind::Text | ClipKind::Shape => kind_label(clip).to_owned(),
        _ => asset.map_or_else(|| kind_label(clip).to_owned(), |a| a.name.clone()),
    };
    head(ui, name, &format!("{} | {}", kind_label(clip), format_time(clip.duration())), clip_color(clip.kind));
    if hint {
        note(ui, "Right-click the clip (in the preview or on the timeline) and choose Add property.");
        ui.add_space(4.0);
    }
    match clip.kind {
        ClipKind::Video | ClipKind::Audio => sections::playback(env, ui, clip),
        ClipKind::Text => sections::text(env, ui, clip),
        ClipKind::Shape => sections::shape(env, ui, ctx, &mut props.shape_icons, clip),
        ClipKind::Image => {}
    }
    for block in shown {
        match block {
            BlockId::Keyframes => seek = sections::keyframes(env, ui, clip).or(seek),
            BlockId::Background => sections::background(env, ui, clip, &mut props.picking, cutouts, &mut action),
            BlockId::Enhance => sections::enhance(env, ui, clip),
            BlockId::Appearance => sections::appearance(env, ui, clip),
            BlockId::Crop => sections::crop(env, ui, clip),
            BlockId::Effects => sections::effects(env, ui, clip),
            BlockId::Transitions => sections::transitions(env, ui, clip),
        }
    }
    sections::audio(env, ui, clip, asset);
    if let Some(asset) = asset {
        sections::source(ui, asset);
    }
    (seek, action)
}

/// Set the colour that "Remove background" takes away (from the eyedropper).
pub fn set_chroma_color(state: &mut AppState, now: f64, id: fv_core::ids::ClipId, hex: String) {
    state.editor.edit(now, |p, _| look::update_look(p, id, |l| l.chroma.color = hex));
    state.playback.project_changed(&mut state.editor);
}
