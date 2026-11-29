//! FFmpeg filters for text, picture and shape overlays: their look, entrance and exit animations,
//! and where they sit. The animation formulas live in `animation.rs` (and must match `src/overlay/animation.ts`).

use super::animation::Anim;
use super::chain::Chain;
use super::graph::num;
use super::keyframes;
use super::picture::picture_steps;
use super::request::{ExportOverlay, Keyframe};

fn anim_of(o: &ExportOverlay) -> Anim<'_> {
    Anim {
        in_kind: &o.anim_in,
        in_duration: o.anim_in_duration,
        out_kind: &o.anim_out,
        out_duration: o.anim_out_duration,
        start: o.start,
        duration: o.duration,
    }
}

/// Everything that happens to the picture before it is laid on the video, as graph lines from input `i`
/// to the stream `[v{i}]`: crop, turn, fades, opacity, size changes (zoom / pop / keyframes) and shifting
/// to its start time.
pub fn stream_graph(i: usize, o: &ExportOverlay) -> Vec<String> {
    let anim = anim_of(o);
    let mut chain = Chain::new(&format!("{i}:v"), &format!("o{i}"));
    let fit_to = (o.kind == "image").then_some((o.width_px, o.height_px));
    // (Shadow / glow that change over time arrive as settings and are drawn here; otherwise they are already in the picture.)
    let to_source = if o.look.effects.any() { 1.0 } else { 0.0 };
    picture_steps(&mut chain, &o.look, o.opacity, &o.keyframes, &anim, fit_to, to_source, false);

    // Zoom, pop and keyframe sizes change the size every frame. Here time `t` starts at 0 for the overlay.
    let mut scales = anim.scale_exprs();
    if !o.keyframes.is_empty() {
        scales.push(keyframes::track(&Keyframe::scales(&o.keyframes), "t", 0.0));
    }
    scales.retain(|s| s != "1");
    if !scales.is_empty() {
        let factor = scales.join("*");
        chain.push(format!("scale=w='max(2,iw*({factor}))':h='max(2,ih*({factor}))':eval=frame"));
    }

    chain.push(format!("setpts=PTS+{}/TB", num(o.start)));
    chain.finish(&format!("v{i}"))
}

/// The `x` and `y` expressions for the `overlay` filter: the centre position plus any slide offset.
/// (In the overlay filter, `t` is the time in the whole video and `w`/`h` are the overlay's size.)
pub fn position(o: &ExportOverlay, frame_w: u32, frame_h: u32) -> (String, String) {
    // With keyframes the centre is an expression of the time in the whole video.
    let (centre_x, centre_y) = if o.keyframes.is_empty() {
        (num(o.center_x), num(o.center_y))
    } else {
        (
            keyframes::track(&Keyframe::xs(&o.keyframes), "t", o.start),
            keyframes::track(&Keyframe::ys(&o.keyframes), "t", o.start),
        )
    };
    let (slide_x, slide_y) = anim_of(o).offset_exprs(f64::from(frame_w), f64::from(frame_h));
    (format!("{centre_x}-w/2{slide_x}"), format!("{centre_y}-h/2{slide_y}"))
}

#[cfg(test)]
mod tests {
    use super::super::look::Look;
    use super::*;

    fn overlay(anim_in: &str, anim_out: &str) -> ExportOverlay {
        ExportOverlay {
            kind: "text".into(),
            track: 1,
            start: 2.0,
            duration: 4.0,
            center_x: 640.0,
            center_y: 360.0,
            width_px: 300,
            height_px: 80,
            opacity: 1.0,
            anim_in: anim_in.into(),
            anim_in_duration: 0.5,
            anim_out: anim_out.into(),
            anim_out_duration: 1.0,
            image_path: None,
            png: Some(Vec::new()),
            keyframes: vec![],
            look: Look::default(),
        }
    }

    fn graph(o: &ExportOverlay) -> String {
        stream_graph(0, o).join(";")
    }

    #[test]
    fn a_still_overlay_has_no_animation_filters() {
        let o = overlay("none", "none");
        assert_eq!(graph(&o), "[0:v]format=rgba,format=yuva420p,setpts=PTS+2/TB[v0]");
        assert_eq!(position(&o, 1280, 720), ("640-w/2".to_owned(), "360-h/2".to_owned()));
    }

    #[test]
    fn fades_use_the_fade_filter_on_the_alpha_channel() {
        let chain = graph(&overlay("fade", "fade"));
        assert!(chain.contains("fade=t=in:st=0:d=0.5:alpha=1"));
        assert!(chain.contains("fade=t=out:st=3:d=1:alpha=1"));
        assert!(!chain.contains("scale="), "a fade must not change the size");
    }

    #[test]
    fn opacity_is_applied_and_images_are_resized() {
        let mut o = overlay("none", "none");
        o.kind = "image".into();
        o.opacity = 0.5;
        let chain = graph(&o);
        assert!(chain.contains("scale=300:80"));
        assert!(chain.contains("colorchannelmixer=aa=0.5"));
    }

    #[test]
    fn slides_move_the_position_and_zoom_changes_the_size() {
        let (x, y) = position(&overlay("slide-left", "slide-down"), 1280, 720);
        assert!(x.starts_with("640-w/2+(-(1-"), "x was {x}");
        assert!(x.contains("clip((t-2)/0.5,0,1)"));
        assert_eq!(y, "360-h/2+((1-(1-pow(1-(clip((6-t)/1,0,1)),3)))*180)");

        let chain = graph(&overlay("zoom", "pop"));
        assert!(chain.contains("eval=frame"));
        assert!(chain.contains("clip((t-0)/0.5,0,1)"));
        assert!(chain.contains("clip((4-t)/1,0,1)"));
    }

    #[test]
    fn keyframes_move_and_resize_an_overlay() {
        let mut o = overlay("none", "none");
        o.keyframes = vec![
            Keyframe::at(0.0, 100.0, 100.0, 1.0),
            Keyframe::at(2.0, 500.0, 300.0, 2.0),
        ];
        let (x, y) = position(&o, 1280, 720);
        // the overlay starts at 2s in the video, so its keyframes are at 2s and 4s there
        assert!(x.starts_with("(100+(400)*(clip((t-2)/2,0,1)"), "{x}");
        assert!(x.ends_with("-w/2"), "{x}");
        assert!(y.starts_with("(100+(200)*"), "{y}");
        // its size changes every frame, with the time since it started
        let chain = graph(&o);
        assert!(chain.contains("eval=frame") && chain.contains("(1+(1)*"), "{chain}");
    }

    #[test]
    fn rotation_crop_and_opacity_keys_are_part_of_the_picture() {
        let mut o = overlay("none", "none");
        o.kind = "image".into();
        o.look.rotation = 30.0;
        o.look.crop.left = 0.25;
        // opacity that changes between two keyframes (they sit at the picture's middle, so the position is not moved)
        let mut first = Keyframe::at(0.0, 640.0, 360.0, 1.0);
        let mut last = Keyframe::at(1.0, 640.0, 360.0, 1.0);
        first.opacity = 0.0;
        last.opacity = 1.0;
        first.rotation = 30.0;
        last.rotation = 30.0;
        first.crop.left = 0.25;
        last.crop.left = 0.25;
        o.keyframes = vec![first, last];
        let chain = graph(&o);
        let crop = chain.find("crop=").expect("crop");
        let scale = chain.find("scale=300:80").expect("scale");
        let rotate = chain.find("rotate=").expect("rotate");
        let blend = chain.find("blend=").expect("blend");
        assert!(crop < scale && scale < rotate && rotate < blend, "order: {chain}");
    }

    #[test]
    fn zero_length_animations_are_ignored() {
        let mut o = overlay("slide-left", "zoom");
        o.anim_in_duration = 0.0;
        o.anim_out_duration = 0.0;
        assert_eq!(graph(&o), "[0:v]format=rgba,format=yuva420p,setpts=PTS+2/TB[v0]");
        assert_eq!(position(&o, 1280, 720).0, "640-w/2");
    }
}
