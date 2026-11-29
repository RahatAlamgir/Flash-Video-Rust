//! What a clip is called on the timeline, and its colour.

use crate::theme::colors::*;
use eframe::egui::Color32;
use fv_core::model::clip::{Clip, ClipKind};
use fv_core::model::project::Project;

pub const VIDEO_COLOR: Color32 = Color32::from_rgb(0x3a, 0x55, 0xa8);
pub const SOUND_COLOR: Color32 = Color32::from_rgb(0x2f, 0x7d, 0x5f);
pub const PICTURE_COLOR: Color32 = Color32::from_rgb(0x7a, 0x4f, 0xa8);
pub const TEXT_COLOR: Color32 = Color32::from_rgb(0xb0, 0x74, 0x2a);
pub const SHAPE_COLOR: Color32 = Color32::from_rgb(0x2a, 0x8a, 0x9a);
pub const PLAYHEAD_COLOR: Color32 = DANGER;

pub fn clip_color(kind: ClipKind) -> Color32 {
    match kind {
        ClipKind::Video => VIDEO_COLOR,
        ClipKind::Audio => SOUND_COLOR,
        ClipKind::Image => PICTURE_COLOR,
        ClipKind::Text => TEXT_COLOR,
        ClipKind::Shape => SHAPE_COLOR,
    }
}

/// "RoundedRectangle" -> "Rounded rectangle".
fn spaced(name: &str) -> String {
    let mut out = String::new();
    for (i, ch) in name.chars().enumerate() {
        if ch.is_uppercase() && i > 0 {
            out.push(' ');
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn clip_name(project: &Project, clip: &Clip) -> String {
    let file = clip.asset_id.and_then(|id| project.asset(id)).map(|a| a.name.clone());
    match clip.kind {
        ClipKind::Text => {
            let first = clip.overlay.as_ref().and_then(|o| o.text.as_ref()).and_then(|t| t.text.lines().next().map(str::to_owned));
            first.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "Text".to_owned())
        }
        ClipKind::Shape => clip.overlay.as_ref().and_then(|o| o.shape.as_ref()).map_or_else(|| "Shape".to_owned(), |s| spaced(&format!("{:?}", s.kind))),
        ClipKind::Video | ClipKind::Image | ClipKind::Audio => file.unwrap_or_else(|| "Missing file".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel_case_becomes_words() {
        assert_eq!(spaced("RoundedRectangle"), "Rounded rectangle");
        assert_eq!(spaced("Star"), "Star");
    }

    #[test]
    fn every_kind_has_its_own_colour() {
        use ClipKind::*;
        let colors: Vec<_> = [Video, Audio, Image, Text, Shape].into_iter().map(clip_color).collect();
        for (i, a) in colors.iter().enumerate() {
            assert!(colors.iter().skip(i + 1).all(|b| a != b));
        }
    }
}
