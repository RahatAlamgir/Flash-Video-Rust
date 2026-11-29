//! The optional blocks of the Properties panel (Appearance, Crop, Shadow and glow, Transitions). None is shown until
//! the user adds it from the right-click menu of the clip (in the preview or on the timeline), so the panel stays
//! short. A block that is already in use (a crop is set...) is always shown, and a block stays once shown.

use super::look::update_look;
use crate::state::AppState;
use eframe::egui::{TextureHandle, Ui};
use fv_core::ids::ClipId;
use fv_core::model::clip::{Clip, ClipKind};
use fv_core::edit::keyframes::clear_keyframes;
use fv_core::model::look::{AnimationKind, ChromaKey, Crop, EnhanceSettings};
use fv_core::model::style::ShapeKind;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockId {
    Keyframes,
    Appearance,
    Background,
    Crop,
    Enhance,
    Effects,
    Transitions,
}

/// In the order they appear in the panel (keyframes first: they change everything below over time).
const ORDER: [BlockId; 7] = [BlockId::Keyframes, BlockId::Appearance, BlockId::Background, BlockId::Crop, BlockId::Enhance, BlockId::Effects, BlockId::Transitions];

pub fn label(clip: &Clip, id: BlockId) -> &'static str {
    match id {
        BlockId::Keyframes => "Keyframes",
        BlockId::Appearance => "Appearance",
        BlockId::Background => "Remove background",
        BlockId::Crop => "Crop",
        BlockId::Enhance => "Enhance",
        BlockId::Effects => "Shadow and glow",
        BlockId::Transitions if clip.kind == ClipKind::Video => "Transitions",
        BlockId::Transitions => "Animation",
    }
}

/// Which blocks make sense for this kind of clip.
pub fn blocks_for(clip: &Clip) -> Vec<BlockId> {
    if clip.kind == ClipKind::Audio {
        return vec![BlockId::Keyframes];
    }
    let picture = matches!(clip.kind, ClipKind::Image | ClipKind::Video);
    ORDER
        .into_iter()
        .filter(|id| match id {
            BlockId::Background | BlockId::Crop => picture,
            BlockId::Enhance => clip.kind == ClipKind::Video,
            _ => true,
        })
        .collect()
}

/// Has the user already changed something in this block?
pub fn in_use(clip: &Clip, id: BlockId) -> bool {
    if id == BlockId::Keyframes {
        return !clip.keyframes.is_empty();
    }
    let Some((opacity, rotation, crop, effects, animation, chroma)) = (match (&clip.transform, &clip.overlay) {
        (Some(t), _) if clip.kind == ClipKind::Video => Some((t.opacity, t.rotation, t.crop, &t.effects, &t.animation, &t.chroma)),
        (_, Some(o)) => Some((o.opacity, o.rotation, o.crop, &o.effects, &o.animation, &o.chroma)),
        _ => None,
    }) else {
        return false;
    };
    match id {
        BlockId::Keyframes => false,
        BlockId::Appearance => opacity != 1.0 || rotation != 0.0,
        BlockId::Background => chroma.enabled || clip.cutout().is_some(),
        BlockId::Crop => crop != Crop::default(),
        BlockId::Enhance => clip.transform.as_ref().is_some_and(|t| t.enhance != EnhanceSettings::default()),
        BlockId::Effects => effects.shadow || effects.glow,
        BlockId::Transitions => animation.in_kind != AnimationKind::None || animation.out_kind != AnimationKind::None,
    }
}

/// Things the panel remembers while the app is open.
#[derive(Default)]
pub struct PropertiesView {
    /// The blocks the user added, per clip.
    added: HashMap<ClipId, HashSet<BlockId>>,
    /// The clip whose "Remove background" colour is being picked from the preview with the eyedropper.
    pub picking: Option<ClipId>,
    /// Small pictures of each shape for the picker.
    pub shape_icons: HashMap<ShapeKind, TextureHandle>,
}

impl PropertiesView {
    /// Blocks in use stay shown from now on.
    pub fn sync(&mut self, clip: &Clip) {
        let set = self.added.entry(clip.id).or_default();
        for id in blocks_for(clip) {
            if in_use(clip, id) {
                set.insert(id);
            }
        }
    }

    pub fn shown(&self, clip: &Clip) -> Vec<BlockId> {
        let set = self.added.get(&clip.id);
        blocks_for(clip).into_iter().filter(|id| set.is_some_and(|s| s.contains(id)) || in_use(clip, *id)).collect()
    }

    pub fn has_hidden(&self, clip: &Clip) -> bool {
        self.shown(clip).len() < blocks_for(clip).len()
    }

    pub fn forget_missing(&mut self, project: &fv_core::model::project::Project) {
        self.added.retain(|id, _| project.clip(*id).is_some());
    }
}

#[derive(Clone, Copy, Debug)]
pub enum BlockChoice {
    Add(ClipId, BlockId),
    Remove(ClipId, BlockId),
}

/// "Add property" and "Remove property" for a clip's right-click menu.
pub fn menu_entries(ui: &mut Ui, state: &AppState, id: ClipId) -> Option<BlockChoice> {
    let clip = state.editor.project.clip(id)?;
    let shown = state.properties.shown(clip);
    let hidden: Vec<BlockId> = blocks_for(clip).into_iter().filter(|b| !shown.contains(b)).collect();
    let mut choice = None;
    ui.add_enabled_ui(!hidden.is_empty(), |ui| {
        ui.menu_button("Add property", |ui| {
            for b in &hidden {
                if ui.button(label(clip, *b)).clicked() {
                    choice = Some(BlockChoice::Add(id, *b));
                    ui.close();
                }
            }
        });
    });
    ui.add_enabled_ui(!shown.is_empty(), |ui| {
        ui.menu_button("Remove property", |ui| {
            for b in &shown {
                if ui.button(label(clip, *b)).clicked() {
                    choice = Some(BlockChoice::Remove(id, *b));
                    ui.close();
                }
            }
        });
    });
    choice
}

/// Do what the menu asked. Removing a block puts its settings back to normal.
pub fn apply(state: &mut AppState, now: f64, choice: BlockChoice) {
    match choice {
        BlockChoice::Add(id, block) => {
            state.properties.added.entry(id).or_default().insert(block);
        }
        BlockChoice::Remove(id, block) => {
            state.editor.edit(now, |p, _| {
                if block == BlockId::Keyframes {
                    clear_keyframes(p, id);
                }
                if block == BlockId::Enhance {
                    super::look::update_enhance(p, id, |e| *e = EnhanceSettings::default());
                }
                update_look(p, id, |l| match block {
                    BlockId::Keyframes | BlockId::Enhance => {}
                    BlockId::Background => {
                        *l.chroma = ChromaKey::default();
                        *l.cutout = None;
                    }
                    BlockId::Appearance => {
                        *l.opacity = 1.0;
                        *l.rotation = 0.0;
                    }
                    BlockId::Crop => *l.crop = Crop::default(),
                    BlockId::Effects => {
                        l.effects.shadow = false;
                        l.effects.glow = false;
                    }
                    BlockId::Transitions => {
                        l.animation.in_kind = AnimationKind::None;
                        l.animation.out_kind = AnimationKind::None;
                    }
                });
            });
            if let Some(set) = state.properties.added.get_mut(&id) {
                set.remove(&block);
            }
            state.playback.project_changed(&mut state.editor);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fv_core::edit::add::{Placement, add_clip_from_asset, add_shape_clip, add_text_clip};
    use fv_core::model::asset::{AssetKind, MediaAsset};
    use fv_core::model::project::Project;

    fn clip_of(kind: &str) -> (Project, ClipId) {
        let mut p = Project::default();
        let id = match kind {
            "text" => add_text_clip(&mut p, 0.0),
            "shape" => add_shape_clip(&mut p, 0.0),
            _ => {
                let a = p.new_asset_id();
                let k = if kind == "sound" { AssetKind::Audio } else { AssetKind::Video };
                p.assets.push(MediaAsset { id: a, kind: k, has_audio: true, name: "m".into(), path: "C:/m".into(), fps: 25.0, duration: 5.0, width: 1280, height: 720, size: 1 });
                add_clip_from_asset(&mut p, a, Some(Placement { track: 0, start: 0.0, snap: 0.0 }), 0.0).unwrap()
            }
        };
        (p, id)
    }

    #[test]
    fn crop_is_for_pictures_and_videos_only() {
        let (p, text) = clip_of("text");
        assert!(!blocks_for(p.clip(text).unwrap()).contains(&BlockId::Crop));
        let (p, video) = clip_of("video");
        assert!(blocks_for(p.clip(video).unwrap()).contains(&BlockId::Crop));
        let (p, sound) = clip_of("sound");
        assert_eq!(blocks_for(p.clip(sound).unwrap()), vec![BlockId::Keyframes], "a sound can only have its volume keyframed");
    }

    #[test]
    fn nothing_is_shown_until_added_or_used_and_used_blocks_stay() {
        let (mut p, id) = clip_of("video");
        let mut view = PropertiesView::default();
        assert!(view.shown(p.clip(id).unwrap()).is_empty());
        assert!(view.has_hidden(p.clip(id).unwrap()));
        view.added.entry(id).or_default().insert(BlockId::Effects);
        assert_eq!(view.shown(p.clip(id).unwrap()), vec![BlockId::Effects]);

        p.clip_mut(id).unwrap().transform.as_mut().unwrap().opacity = 0.5;
        view.sync(p.clip(id).unwrap());
        p.clip_mut(id).unwrap().transform.as_mut().unwrap().opacity = 1.0;
        assert!(view.shown(p.clip(id).unwrap()).contains(&BlockId::Appearance), "stays after it went back to normal");
    }

    #[test]
    fn shapes_and_text_show_their_own_settings_always_so_blocks_are_only_the_optional_ones() {
        let (p, id) = clip_of("shape");
        assert_eq!(blocks_for(p.clip(id).unwrap()), vec![BlockId::Keyframes, BlockId::Appearance, BlockId::Effects, BlockId::Transitions]);
        assert_eq!(label(p.clip(id).unwrap(), BlockId::Transitions), "Animation");
        let (p, v) = clip_of("video");
        assert_eq!(label(p.clip(v).unwrap(), BlockId::Transitions), "Transitions");
    }
}
