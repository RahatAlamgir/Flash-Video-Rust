//! A piece of an asset placed on the timeline.

use super::audio::AudioSettings;
use super::look::Cutout;
use super::keyframe::Keyframe;
use super::overlay::OverlayProps;
use super::transform::VideoTransform;
use crate::ids::{AssetId, ClipId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClipKind {
    Video,
    Text,
    Image,
    /// A sound (a sound file, or the sound detached from a video).
    Audio,
    Shape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub kind: ClipKind,
    /// The file. Text and shape clips have none.
    pub asset_id: Option<AssetId>,
    /// Text, picture and shape clips.
    pub overlay: Option<OverlayProps>,
    /// Video clips.
    pub transform: Option<VideoTransform>,
    /// The video's sound was detached into its own clip, so the video itself is silent.
    pub audio_detached: bool,
    /// 0 is the bottom track; higher tracks play on top.
    pub track: u32,
    /// Where the clip begins on the timeline, seconds.
    pub start: f64,
    /// Used part of the source, seconds.
    pub in_point: f64,
    pub out_point: f64,
    pub speed: f64,
    /// 0 to 1
    pub volume: f64,
    pub audio: AudioSettings,
    pub keyframes: Vec<Keyframe>,
}

impl Clip {
    /// A clip with neutral settings; callers fill in what differs.
    pub fn new(id: ClipId, kind: ClipKind, asset_id: Option<AssetId>) -> Self {
        Self {
            id,
            kind,
            asset_id,
            overlay: None,
            transform: None,
            audio_detached: false,
            track: 0,
            start: 0.0,
            in_point: 0.0,
            out_point: 0.0,
            speed: 1.0,
            volume: 1.0,
            audio: AudioSettings::default(),
            keyframes: Vec::new(),
        }
    }

    /// How long the clip lasts on the timeline (speed changes it).
    pub fn duration(&self) -> f64 {
        (self.out_point - self.in_point) / self.speed
    }

    pub fn end(&self) -> f64 {
        self.start + self.duration()
    }

    /// Where in the source file the timeline time `t` falls (clamped to the used part).
    pub fn source_time_at(&self, t: f64) -> f64 {
        (self.in_point + (t - self.start) * self.speed).clamp(self.in_point, self.out_point)
    }

    /// Is the timeline time `t` inside the clip (start included, end excluded)?
    pub fn contains(&self, t: f64) -> bool {
        t >= self.start && t < self.end()
    }

    /// The AI cut-out this clip has, whether or not it still covers it.
    pub fn cutout(&self) -> Option<&Cutout> {
        if self.kind == ClipKind::Video { self.transform.as_ref()?.cutout.as_ref() } else { self.overlay.as_ref()?.cutout.as_ref() }
    }

    /// The cut-out the clip is using right now. A video's cut-out only covers the part of the file it was made for: if the
    /// clip has since been stretched past that (trimmed longer), it is not used until it is made again.
    pub fn active_cutout(&self) -> Option<&Cutout> {
        let cut = self.cutout()?;
        if self.kind != ClipKind::Video {
            return Some(cut); // a picture's cut-out is the whole picture
        }
        const SLACK: f64 = 0.05;
        (self.in_point >= cut.from - SLACK && self.out_point <= cut.to + SLACK).then_some(cut)
    }

    /// Has the clip a cut-out that no longer covers it?
    pub fn cutout_outdated(&self) -> bool {
        self.cutout().is_some() && self.active_cutout().is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_cutout_only_counts_while_it_covers_the_used_part() {
        use super::super::look::CutoutTarget;
        let cut = Cutout { id: 1, target: CutoutTarget::Person, from: 2.0, to: 8.0, path: "mask.mkv".into() };
        let mut c = Clip::new(ClipId(1), ClipKind::Video, None);
        c.transform = Some(VideoTransform { cutout: Some(cut), ..VideoTransform::default() });
        c.in_point = 2.0;
        c.out_point = 8.0;
        assert!(c.active_cutout().is_some() && !c.cutout_outdated());
        c.out_point = 8.04;
        assert!(c.active_cutout().is_some(), "a little slack is allowed");
        c.out_point = 9.0;
        assert!(c.active_cutout().is_none() && c.cutout_outdated(), "lengthened: cut out again");
        c.in_point = 3.0;
        c.out_point = 5.0;
        assert!(c.active_cutout().is_some(), "shortened inside: still fine");
    }

    #[test]
    fn a_picture_cutout_is_always_active() {
        use super::super::look::CutoutTarget;
        let mut c = Clip::new(ClipId(2), ClipKind::Image, None);
        let mut o = OverlayProps::new_shape();
        o.cutout = Some(Cutout { id: 2, target: CutoutTarget::Product, from: 0.0, to: 0.0, path: "cut.png".into() });
        c.overlay = Some(o);
        assert!(c.active_cutout().is_some());
        assert!(Clip::new(ClipId(3), ClipKind::Image, None).cutout().is_none());
    }

    #[test]
    fn source_time_follows_start_trim_and_speed() {
        let mut c = Clip::new(ClipId(1), ClipKind::Video, None);
        c.start = 10.0;
        c.in_point = 4.0;
        c.out_point = 14.0;
        c.speed = 2.0; // lasts 5 s on the timeline: 10..15
        assert_eq!(c.source_time_at(10.0), 4.0);
        assert_eq!(c.source_time_at(12.0), 8.0);
        assert_eq!(c.source_time_at(0.0), 4.0, "before the clip: clamped");
        assert_eq!(c.source_time_at(99.0), 14.0, "after the clip: clamped");
        assert!(c.contains(10.0) && c.contains(14.99) && !c.contains(15.0) && !c.contains(9.9));
    }
}
