//! Turns the timeline into an FFmpeg "filter graph": a recipe that scales every
//! clip, places it at its time, stacks tracks on top of each other and mixes the audio.
//!
//! Input numbering: input `i` is the i-th clip of the sorted list (lowest track first,
//! then by start time). Each clip is its own `-ss/-t/-i` input, so FFmpeg jumps straight
//! to the used part of a long file instead of decoding it from the beginning.

use super::animation::Anim;
use super::chain::Chain;
use super::keyframes;
use super::look::Look;
use super::overlay_graph;
use super::picture::picture_steps;
use super::request::{ExportClip, ExportOverlay, ExportRequest, Keyframe};

/// One thing drawn on the timeline: a video clip or a text/image overlay.
#[derive(Debug, Clone, Copy)]
pub enum Item<'a> {
    Video(&'a ExportClip),
    Overlay(&'a ExportOverlay),
}

impl Item<'_> {
    fn track(&self) -> u32 {
        match self {
            Item::Video(c) => c.track,
            Item::Overlay(o) => o.track,
        }
    }

    fn start(&self) -> f64 {
        match self {
            Item::Video(c) => c.start,
            Item::Overlay(o) => o.start,
        }
    }
}

/// What we know about one clip's sound.
#[derive(Debug, Clone, Copy)]
pub struct ClipAudio {
    /// Does the source file have sound at all?
    pub present: bool,
    /// Background noise level to remove, in dB (only used when noise removal is on).
    pub noise_floor_db: f64,
}

pub struct Graph {
    pub filter: String,
    /// Name of the final video stream inside the graph.
    pub video_label: &'static str,
    /// Name of the final audio stream, if any clip has sound.
    pub audio_label: Option<&'static str>,
}

/// Everything in drawing order: lowest track first, so higher tracks end up on top.
pub fn sorted_items(request: &ExportRequest) -> Vec<Item<'_>> {
    let mut items: Vec<Item> = request
        .clips
        .iter()
        .map(Item::Video)
        .chain(request.overlays.iter().map(Item::Overlay))
        .collect();
    items.sort_by(|a, b| {
        a.track()
            .cmp(&b.track())
            .then(a.start().partial_cmp(&b.start()).unwrap_or(std::cmp::Ordering::Equal))
    });
    items
}

/// `items` must be the result of `sorted_items`; `audio[i]` describes the sound of item i.
/// The extra input each clip's cut-out mask is read from (None for clips without one). Mask inputs come after every
/// item's own input, in item order; the runner adds them in the same order.
pub fn matte_inputs(items: &[Item]) -> Vec<Option<usize>> {
    let mut next = items.len();
    items
        .iter()
        .map(|item| match item {
            Item::Video(clip) if clip.matte.is_some() && !clip.audio_only => {
                next += 1;
                Some(next - 1)
            }
            _ => None,
        })
        .collect()
}

pub fn build(request: &ExportRequest, items: &[Item], audio: &[ClipAudio]) -> Graph {
    let (w, h, fps) = (request.width, request.height, request.fps);
    let total = request.total_duration();
    let mut parts: Vec<String> = Vec::new();
    let mattes = matte_inputs(items);

    // A black canvas the full length of the video.
    parts.push(format!(
        "color=c=black:s={w}x{h}:r={fps}:d={},format=yuv420p[base0]",
        num(total)
    ));

    for (i, item) in items.iter().enumerate() {
        match item {
            // A detached sound has no picture: just pass the canvas along.
            Item::Video(clip) if clip.audio_only => {
                let _ = clip;
                parts.push(format!("[base{i}]null[base{}]", i + 1));
            }
            // A video clip: change speed, fit into the frame at the chosen size, move to its time,
            // and lay it on top at the chosen position. The size is "fit the frame" x `zoom`.
            Item::Video(clip) => {
                let (video_lines, overlay_line) = video_graph(i, clip, w, h, fps, mattes[i]);
                parts.extend(video_lines);
                parts.push(overlay_line);
            }
            // Text or an image: size, fades and zoom, then placed (and slid) onto the frame.
            Item::Overlay(overlay) => {
                let (x, y) = overlay_graph::position(overlay, w, h);
                parts.extend(overlay_graph::stream_graph(i, overlay));
                parts.push(format!(
                    "[base{i}][v{i}]overlay=x='{x}':y='{y}':eof_action=pass:enable='between(t,{},{})'[base{}]",
                    num(overlay.start),
                    num(overlay.end()),
                    i + 1
                ));
            }
        }
    }
    parts.push(format!("[base{}]format=yuv420p[vout]", items.len()));

    // Audio: change speed and volume, delay to the clip's start time, then mix everything.
    let mut audio_labels = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let Item::Video(clip) = item else { continue };
        if clip.mute_audio {
            continue; // its sound was detached into another clip
        }
        let Some(info) = audio.get(i).filter(|a| a.present) else { continue };
        parts.push(format!("[{i}:a]{}[a{i}]", audio_filters(clip, info.noise_floor_db).join(",")));
        audio_labels.push(format!("[a{i}]"));
    }
    let audio_label = if audio_labels.is_empty() {
        None
    } else {
        // Mix everything onto a silent track as long as the whole video. Without it, FFmpeg mixes
        // clips that all start late into a track with scrambled timestamps (a broken file).
        parts.push(format!("anullsrc=r=48000:cl=stereo:d={}[silence]", num(total)));
        parts.push(format!(
            "[silence]{}amix=inputs={}:normalize=0:duration=first[aout]",
            audio_labels.concat(),
            audio_labels.len() + 1
        ));
        Some("[aout]")
    };

    Graph { filter: parts.join(";"), video_label: "[vout]", audio_label }
}

/// The graph lines for one video clip: the clip's own stream down to `[v{i}]`, and the line that lays it on the
/// canvas `[base{i}]` (making `[base{i+1}]`).
///
/// Order of the picture steps: speed -> in-between frames -> frame rate -> clean-up -> crop / turn / fades /
/// opacity / shadow (see picture.rs) -> size -> shift to the clip's start time.
fn video_graph(i: usize, clip: &ExportClip, w: u32, h: u32, fps: u32, matte_input: Option<usize>) -> (Vec<String>, String) {
    let look = &clip.look;
    let anim = Anim {
        in_kind: &look.anim_in,
        in_duration: look.anim_in_duration,
        out_kind: &look.anim_out,
        out_duration: look.anim_out_duration,
        start: clip.start,
        duration: clip.duration(),
    };

    // The size is "fit the frame" x `zoom`. Keyframes and zoom / pop animations change it every frame
    // (`t` is the time since the clip began) while the middle of the picture moves with the time in the whole video.
    let mut factors: Vec<String> = Vec::new();
    if !clip.keyframes.is_empty() {
        factors.push(keyframes::track(&Keyframe::scales(&clip.keyframes), "t", 0.0));
    }
    factors.extend(anim.scale_exprs());
    let changing = !factors.is_empty();
    let zoom = if changing { format!("({}*{})", num(clip.zoom), factors.join("*")) } else { num(clip.zoom) };
    let (centre_x, centre_y) = if clip.keyframes.is_empty() {
        (num(clip.pos_x * f64::from(w)), num(clip.pos_y * f64::from(h)))
    } else {
        (
            keyframes::track(&Keyframe::xs(&clip.keyframes), "t", clip.start),
            keyframes::track(&Keyframe::ys(&clip.keyframes), "t", clip.start),
        )
    };
    let (slide_x, slide_y) = anim.offset_exprs(f64::from(w), f64::from(h));
    let eval = if changing { ":eval=frame" } else { "" };

    // The picture's own size in the file keeps turning, cropping and shadows from changing how big it is drawn.
    let (src_w, src_h) = (look.src_width, look.src_height);
    let known = src_w > 0 && src_h > 0;
    let fit = if known {
        format!("min({w}/{src_w},{h}/{src_h})*{zoom}")
    } else {
        format!("min({w}/iw,{h}/ih)*{zoom}")
    };
    let to_source = if known { 1.0 / (f64::min(f64::from(w) / f64::from(src_w), f64::from(h) / f64::from(src_h)) * clip.zoom) } else { 0.0 };

    let mut chain = Chain::new(&format!("{i}:v"), &format!("c{i}"));
    chain.push(format!("setpts=(PTS-STARTPTS)/{}", num(clip.speed)));
    if look.smooth_slow && clip.speed < 0.999 {
        chain.push(format!("minterpolate=fps={fps}")); // makes the in-between frames of slow motion
    }
    chain.push(format!("fps={fps}"));
    enhance_steps(&mut chain, look, &clip.keyframes);
    if let Some(input) = matte_input {
        matte_steps(&mut chain, input, clip.speed, fps, look.src_width, look.src_height);
    }
    picture_steps(&mut chain, look, clip.opacity, &clip.keyframes, &anim, None, to_source, true);
    chain.push(format!("scale=w='max(2,round(iw*{fit}/2)*2)':h='max(2,round(ih*{fit}/2)*2)'{eval}"));
    chain.push("setsar=1");
    chain.push(format!("setpts=PTS+{}/TB", num(clip.start)));
    let lines = chain.finish(&format!("v{i}"));

    let overlay = format!(
        "[base{i}][v{i}]overlay=x='{centre_x}-w/2{slide_x}':y='{centre_y}-h/2{slide_y}':eof_action=pass:enable='between(t,{},{})'[base{}]",
        num(clip.start),
        num(clip.end()),
        i + 1
    );
    (lines, overlay)
}

/// Lay the AI cut-out mask over the picture as its transparency. The mask video is read from its own input, kept in
/// step with the clip (same speed, same frame rate) and stretched to the picture's own size.
fn matte_steps(chain: &mut Chain, input: usize, speed: f64, fps: u32, width: u32, height: u32) {
    chain.flush();
    let (mask, out) = (chain.fresh(), chain.fresh());
    let from = chain.label.clone();
    chain.parts.push(format!(
        "[{input}:v]setpts=(PTS-STARTPTS)/{},fps={fps},scale={width}:{height}:flags=bicubic,format=gray[{mask}]",
        num(speed)
    ));
    chain.parts.push(format!("[{from}][{mask}]alphamerge[{out}]"));
    chain.label = out;
}

/// Picture clean-up: noise removal, sharpening, then brightness / contrast / colour. Done on the picture at its
/// own size, before it is scaled, so it works with the most detail. With keyframes, sharpness, brightness, contrast
/// and colour follow them (noise removal is a fixed level).
fn enhance_steps(chain: &mut Chain, look: &Look, keys: &[Keyframe]) {
    match look.denoise_video {
        1 => chain.push("hqdn3d=2:1.5:3:2.25"),
        2 => chain.push("hqdn3d=4:3:6:4.5"),
        3 => chain.push("hqdn3d=8:6:12:9"),
        _ => {}
    }

    // Each value: the fixed one, or (with keyframes) the first key's value plus an expression when it changes.
    let value = |fixed: f64, f: fn(&Keyframe) -> f64| -> (f64, Option<Vec<(f64, f64)>>) {
        if keys.is_empty() {
            return (fixed, None);
        }
        let track = Keyframe::track_of(keys, f);
        let moves = keyframes::varies(&track);
        (f(&keys[0]), moves.then_some(track))
    };
    let (sharpen, sharpen_track) = value(look.sharpen, |k| k.sharpen);
    let (brightness, brightness_track) = value(look.brightness, |k| k.brightness);
    let (contrast, contrast_track) = value(look.contrast, |k| k.contrast);
    let (saturation, saturation_track) = value(look.saturation, |k| k.saturation);

    // Sharpening: a fixed strength, or the sharpened picture blended with the plain one by a changing amount.
    if let Some(track) = &sharpen_track {
        let top = track.iter().map(|(_, v)| *v).fold(0.0_f64, f64::max);
        if top > 0.001 {
            chain.flush();
            let (plain, sharp, sharpened, out) = (chain.fresh(), chain.fresh(), chain.fresh(), chain.fresh());
            let from = chain.label.clone();
            let weight: Vec<(f64, f64)> = track.iter().map(|(t, v)| (*t, v / top)).collect();
            chain.parts.push(format!("[{from}]split[{plain}][{sharp}]"));
            chain.parts.push(format!("[{sharp}]unsharp=5:5:{}:5:5:0[{sharpened}]", num(top * 1.5)));
            chain.parts.push(format!("[{plain}][{sharpened}]blend=all_expr='A*(1-({w}))+B*({w})'[{out}]", w = keyframes::track(&weight, "T", 0.0)));
            chain.label = out;
        }
    } else if sharpen > 0.001 {
        chain.push(format!("unsharp=5:5:{}:5:5:0", num(sharpen * 1.5)));
    }

    let moving = brightness_track.is_some() || contrast_track.is_some() || saturation_track.is_some();
    let expr = |fixed: f64, track: &Option<Vec<(f64, f64)>>| match track {
        Some(t) => keyframes::track(t, "t", 0.0),
        None => num(fixed),
    };
    if moving {
        chain.push(format!(
            "eq=brightness='{}':contrast='{}':saturation='{}':eval=frame",
            expr(brightness, &brightness_track),
            expr(contrast, &contrast_track),
            expr(saturation, &saturation_track)
        ));
    } else if brightness.abs() > 0.001 || (contrast - 1.0).abs() > 0.001 || (saturation - 1.0).abs() > 0.001 {
        chain.push(format!("eq=brightness={}:contrast={}:saturation={}", num(brightness), num(contrast), num(saturation)));
    }
}

/// All the sound processing for one clip, in the order it should happen:
/// clean the source (rumble, noise, loudness) -> change speed -> volume -> fades -> mix format -> delay.
fn audio_filters(clip: &ExportClip, noise_floor_db: f64) -> Vec<String> {
    let mut filters = vec!["asetpts=PTS-STARTPTS".to_owned()];

    if clip.low_cut {
        filters.push("highpass=f=80".into());
    }
    // How many decibels of noise to remove: light, medium, strong.
    let noise_reduction = match clip.denoise {
        1 => Some(8),
        2 => Some(14),
        3 => Some(22),
        _ => None,
    };
    if let Some(db) = noise_reduction {
        // `nf` is the noise level to remove. `rf=-80` lets the noise be pushed all the way down,
        // and `tn=0` keeps the filter from re-guessing the noise level (it guesses wrong).
        filters.push(format!("afftdn=nr={db}:nf={}:rf=-80:tn=0", num(noise_floor_db)));
    }
    if clip.normalize {
        filters.push("loudnorm=I=-16:TP=-1.5:LRA=11".into());
    }

    filters.extend(atempo_filters(clip.speed));
    // With keyframes the volume follows them (re-worked for every bit of sound, from the time since the clip began);
    // if it is the same in all of them, that is just one fixed volume.
    let volumes = Keyframe::track_of(&clip.keyframes, |k| k.volume);
    if clip.keyframes.is_empty() {
        filters.push(format!("volume={}", num(clip.volume)));
    } else if keyframes::varies(&volumes) {
        filters.push(format!("volume=volume='{}':eval=frame", keyframes::track(&volumes, "t", 0.0)));
    } else {
        filters.push(format!("volume={}", num(volumes[0].1)));
    }

    // Fades live on the clip's own timeline; keep them inside the clip and apart from each other.
    let duration = clip.duration();
    let fade_in = clip.fade_in.min(duration);
    let fade_out = clip.fade_out.min(duration - fade_in);
    if fade_in > 0.0 {
        filters.push(format!("afade=t=in:st=0:d={}", num(fade_in)));
    }
    if fade_out > 0.0 {
        filters.push(format!("afade=t=out:st={}:d={}", num(duration - fade_out), num(fade_out)));
    }

    filters.push("aresample=48000".into());
    filters.push("aformat=sample_fmts=fltp:channel_layouts=stereo".into());
    let delay_ms = (clip.start * 1000.0).round() as i64;
    if delay_ms > 0 {
        filters.push(format!("adelay={delay_ms}:all=1"));
    }
    filters
}

/// FFmpeg's `atempo` only accepts 0.5 to 2, so bigger changes are chained.
/// Returns no filters for normal speed.
fn atempo_filters(speed: f64) -> Vec<String> {
    if (speed - 1.0).abs() < 1e-6 {
        return Vec::new();
    }
    let mut remaining = speed;
    let mut steps = Vec::new();
    while remaining > 2.0 {
        steps.push(2.0);
        remaining /= 2.0;
    }
    while remaining < 0.5 {
        steps.push(0.5);
        remaining /= 0.5;
    }
    steps.push(remaining);
    steps.iter().map(|s| format!("atempo={}", num(*s))).collect()
}

/// A number written the way FFmpeg likes: no exponent, no needless zeros.
pub(super) fn num(value: f64) -> String {
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(track: u32, start: f64, in_point: f64, out_point: f64, speed: f64) -> ExportClip {
        ExportClip {
            path: "a.mp4".into(),
            track,
            start,
            in_point,
            out_point,
            speed,
            volume: 1.0,
            denoise: 0,
            low_cut: false,
            normalize: false,
            fade_in: 0.0,
            fade_out: 0.0,
            pos_x: 0.5,
            pos_y: 0.5,
            zoom: 1.0,
            opacity: 1.0,
            keyframes: vec![],
            look: Look::default(),
            audio_only: false,
            mute_audio: false,
            matte: None,
        }
    }

    fn sound() -> ClipAudio {
        ClipAudio { present: true, noise_floor_db: -45.0 }
    }

    fn request(clips: Vec<ExportClip>) -> ExportRequest {
        ExportRequest {
            output_path: "out.mp4".into(),
            format: "mp4".into(),
            width: 1280,
            height: 720,
            fps: 30,
            crf: 23,
            encoder: "cpu".into(),
            clips,
            overlays: Vec::new(),
        }
    }

    fn text_overlay(track: u32, start: f64, duration: f64) -> ExportOverlay {
        ExportOverlay {
            kind: "text".into(),
            track,
            start,
            duration,
            center_x: 640.0,
            center_y: 360.0,
            width_px: 300,
            height_px: 80,
            opacity: 1.0,
            anim_in: "fade".into(),
            anim_in_duration: 0.5,
            anim_out: "none".into(),
            anim_out_duration: 0.5,
            image_path: None,
            png: Some(vec![0]),
            keyframes: vec![],
            look: Look::default(),
        }
    }

    #[test]
    fn numbers_are_trimmed() {
        assert_eq!(num(10.0), "10");
        assert_eq!(num(0.0), "0");
        assert_eq!(num(1.5), "1.5");
        assert_eq!(num(100.0), "100");
    }

    #[test]
    fn tempo_is_chained_for_big_changes() {
        assert!(atempo_filters(1.0).is_empty());
        assert_eq!(atempo_filters(2.0), ["atempo=2"]);
        assert_eq!(atempo_filters(4.0), ["atempo=2", "atempo=2"]);
        assert_eq!(atempo_filters(0.25), ["atempo=0.5", "atempo=0.5"]);
        assert_eq!(atempo_filters(0.75), ["atempo=0.75"]);
    }

    #[test]
    fn audio_effects_run_in_a_sensible_order() {
        let mut c = clip(0, 2.0, 0.0, 10.0, 2.0); // lasts 5s on the timeline
        c.low_cut = true;
        c.denoise = 3;
        c.normalize = true;
        c.fade_in = 1.0;
        c.fade_out = 2.0;
        let chain = audio_filters(&c, -50.0).join(",");
        assert!(chain.contains("afftdn=nr=22:nf=-50:rf=-80:tn=0"));

        let position = |needle: &str| chain.find(needle).unwrap_or_else(|| panic!("missing {needle} in {chain}"));
        assert!(position("highpass") < position("afftdn"));
        assert!(position("afftdn") < position("loudnorm"));
        assert!(position("loudnorm") < position("atempo"));
        assert!(position("atempo") < position("volume"));
        assert!(position("volume") < position("afade=t=in"));
        assert!(position("afade=t=in") < position("afade=t=out:st=3:d=2"));
        assert!(position("afade=t=out") < position("aresample"));
        assert!(position("aresample") < position("adelay=2000"));
    }

    #[test]
    fn fades_are_kept_inside_the_clip() {
        let mut c = clip(0, 0.0, 0.0, 4.0, 1.0);
        c.fade_in = 3.0;
        c.fade_out = 3.0; // only 1s is left for the fade out
        let chain = audio_filters(&c, -45.0).join(",");
        assert!(chain.contains("afade=t=in:st=0:d=3"));
        assert!(chain.contains("afade=t=out:st=3:d=1"));
    }

    #[test]
    fn plain_clips_get_no_effects() {
        let chain = audio_filters(&clip(0, 0.0, 0.0, 4.0, 1.0), -45.0).join(",");
        for effect in ["highpass", "afftdn", "loudnorm", "afade", "atempo", "adelay"] {
            assert!(!chain.contains(effect), "{effect} should not be in {chain}");
        }
    }

    #[test]
    fn higher_tracks_are_drawn_last() {
        let req = request(vec![clip(1, 0.0, 0.0, 5.0, 1.0), clip(0, 9.0, 0.0, 5.0, 1.0)]);
        let sorted = sorted_items(&req);
        assert_eq!(sorted[0].track(), 0);
        assert_eq!(sorted[1].track(), 1);
    }

    #[test]
    fn overlays_are_layered_with_the_clips_by_track() {
        let mut req = request(vec![clip(0, 0.0, 0.0, 5.0, 1.0), clip(2, 0.0, 0.0, 5.0, 1.0)]);
        req.overlays = vec![text_overlay(1, 1.0, 3.0)];
        let items = sorted_items(&req);
        let kinds: Vec<_> = items.iter().map(|i| matches!(i, Item::Overlay(_))).collect();
        assert_eq!(kinds, [false, true, false], "the text (track 1) sits between the two clips");

        let graph = build(&req, &items, &[sound(), sound(), sound()]);
        assert!(graph.filter.contains("[1:v]format=rgba,fade=t=in:st=0:d=0.5:alpha=1,format=yuva420p,setpts=PTS+1/TB[v1]"));
        assert!(graph.filter.contains("overlay=x='640-w/2':y='360-h/2':eof_action=pass:enable='between(t,1,4)'[base2]"));
        // Only the two video clips have sound (plus the silent track they are mixed onto).
        assert!(graph.filter.contains("amix=inputs=3"));
        assert!(graph.filter.contains("[0:a]") && graph.filter.contains("[2:a]") && !graph.filter.contains("[1:a]"));
    }

    #[test]
    fn a_video_clip_is_sized_and_placed_by_its_zoom_and_position() {
        let mut c = clip(0, 1.0, 0.0, 5.0, 1.0);
        c.zoom = 0.5;
        c.pos_x = 0.25;
        c.pos_y = 0.75;
        let req = request(vec![c]);
        let items = sorted_items(&req);
        let graph = build(&req, &items, &[sound()]);

        assert!(graph.filter.contains("min(1280/iw,720/ih)*0.5"), "{}", graph.filter);
        assert!(graph.filter.contains("overlay=x='320-w/2':y='540-h/2'"), "{}", graph.filter);
        assert!(!graph.filter.contains("pad="), "the picture is placed by the overlay, not padded");
    }

    #[test]
    fn every_new_setting_ends_up_in_the_filter_graph() {
        let request: ExportRequest = serde_json::from_str(
            r#"{"outputPath":"x.mp4","format":"mp4","width":1280,"height":720,"fps":30,"crf":23,"encoder":"cpu","overlays":[],
            "clips":[{"path":"a.mkv","track":0,"start":2,"inPoint":0,"outPoint":10,"speed":0.5,"volume":1,
              "keyframes":[{"t":0,"x":640,"y":360,"scale":1,"rotation":0,"opacity":1,"volume":1,"crop":{"left":0.1},"sharpen":0.4,"contrast":1.1},
                           {"t":4,"x":700,"y":360,"scale":1,"rotation":40,"opacity":0,"volume":0,"crop":{"left":0.4},"sharpen":0.4,"contrast":1.1}],
              "look":{"rotation":15,"crop":{"left":0.1},
                "animIn":"fade","animInDuration":1,
                "effects":{"shadow":true,"shadowBlur":8,"shadowDistance":10,"glow":true,"glowSize":6},
                "srcWidth":1280,"srcHeight":720,"denoiseVideo":2,"sharpen":0.4,"contrast":1.1,"smoothSlow":true}}]}"#,
        )
        .unwrap();
        request.validate().unwrap();
        let items = sorted_items(&request);
        let graph = build(&request, &items, &[sound()]).filter;
        for part in [
            "minterpolate=fps=30",
            "hqdn3d=4:3:6:4.5",
            "unsharp=5:5:0.6:5:5:0",
            "eq=brightness=0:contrast=1.1:saturation=1",
            "gte(X,W*((0.1+(0.3)*",
            "rotate=a='(0+(0.698132)*",
            "fade=t=in:st=0:d=1:alpha=1",
            "split=4",
            "blend=c0_expr=A:c1_expr=A:c2_expr=A:c3_expr='A*(",
            "min(1280/1280,720/720)*(1*",
            "volume=volume='",
            ":eval=frame",
        ] {
            let wanted = if part == ":eval=frame" { "volume=volume=" } else { part };
            assert!(graph.contains(wanted), "missing {part} in {graph}");
        }
        // the picture steps all come before the final scale (a pixel-format step after a per-frame scale stops it resizing)
        let scale = graph.find("scale=w='max(2,round(iw*").expect("scale");
        for early in ["gte(X,", "rotate=", "fade=", "blend=", "hqdn3d="] {
            assert!(graph.find(early).unwrap() < scale, "{early} must come before the scale: {graph}");
        }
    }

    #[test]
    fn an_ai_cutout_mask_is_laid_over_the_picture_from_its_own_input() {
        use super::super::request::Matte;
        let mut c = clip(0, 0.0, 10.0, 14.0, 2.0);
        c.matte = Some(Matte { path: "mask.mkv".into(), from: 8.0 });
        c.look.cutout = true;
        c.look.src_width = 768;
        c.look.src_height = 432;
        let request = request(vec![c, clip(1, 5.0, 0.0, 3.0, 1.0)]);
        let items = sorted_items(&request);
        // the mask comes after both clips' own inputs (0 and 1), so it is input 2
        assert_eq!(matte_inputs(&items), vec![Some(2), None]);
        let graph = build(&request, &items, &[sound(), sound()]).filter;
        assert!(graph.contains("[2:v]setpts=(PTS-STARTPTS)/2,fps=30,scale=768:432:flags=bicubic,format=gray["), "{graph}");
        assert!(graph.contains("alphamerge"), "{graph}");
        // transparency is kept all the way (the picture is not flattened to yuv420p before it is laid on)
        assert!(graph.contains("format=yuva420p"), "{graph}");
        // and the mask is merged before the picture is scaled
        assert!(graph.find("alphamerge").unwrap() < graph.find("scale=w='max(2,round(iw*").unwrap(), "{graph}");
    }

    #[test]
    fn enhance_values_follow_the_keyframes() {
        use super::super::request::Keyframe;
        let mut c = clip(0, 0.0, 0.0, 6.0, 1.0);
        let mut a = Keyframe::at(0.0, 640.0, 360.0, 1.0);
        let mut b = Keyframe::at(2.0, 640.0, 360.0, 1.0);
        a.brightness = -0.2;
        b.brightness = 0.2;
        a.sharpen = 0.0;
        b.sharpen = 1.0;
        c.keyframes = vec![a, b];
        let request = request(vec![c]);
        let graph = build(&request, &sorted_items(&request), &[sound()]).filter;
        assert!(graph.contains("eq=brightness='"), "{graph}");
        assert!(graph.contains(":contrast='1':saturation='1':eval=frame") || graph.contains(":eval=frame"), "{graph}");
        // sharpened picture mixed with the plain one
        assert!(graph.contains("unsharp=5:5:1.5:5:5:0") && graph.contains("blend=all_expr="), "{graph}");
    }

    #[test]
    fn keyframes_move_and_resize_a_video_over_time() {
        use super::super::request::Keyframe;
        let mut c = clip(0, 2.0, 0.0, 6.0, 1.0);
        c.keyframes = vec![
            Keyframe::at(1.0, 320.0, 360.0, 1.0),
            Keyframe::at(4.0, 960.0, 360.0, 0.5),
        ];
        let req = request(vec![c]);
        let graph = build(&req, &sorted_items(&req), &[sound()]);
        // size: re-worked every frame, from the time since the clip began (1s and 4s)
        assert!(graph.filter.contains(":eval=frame"), "{}", graph.filter);
        assert!(graph.filter.contains("clip((t-1)/3,0,1)"), "{}", graph.filter);
        // position: from the time in the whole video (clip starts at 2s, so 3s and 6s)
        assert!(graph.filter.contains("overlay=x='(320+(640)*(clip((t-3)/3,0,1)"), "{}", graph.filter);

        let still = request(vec![clip(0, 0.0, 0.0, 5.0, 1.0)]);
        let graph = build(&still, &sorted_items(&still), &[sound()]);
        assert!(!graph.filter.contains("eval=frame"), "a video without keyframes keeps its simple scale");
    }

    #[test]
    fn bad_keyframes_are_rejected() {
        use super::super::request::Keyframe;
        let key = |t: f64, scale: f64| Keyframe::at(t, 1.0, 1.0, scale);
        let with = |keys: Vec<Keyframe>| {
            let mut c = clip(0, 0.0, 0.0, 5.0, 1.0);
            c.keyframes = keys;
            request(vec![c]).validate().is_ok()
        };
        assert!(with(vec![key(0.0, 1.0), key(2.0, 1.0)]));
        assert!(!with(vec![key(2.0, 1.0), key(1.0, 1.0)]), "out of order");
        assert!(!with(vec![key(1.0, 1.0), key(1.0, 1.0)]), "same moment twice");
        assert!(!with(vec![key(0.0, 0.0)]), "no size");
        assert!(!with(vec![key(f64::NAN, 1.0)]));
        let mut loud = key(0.0, 1.0);
        loud.volume = 1.5;
        assert!(!with(vec![loud]), "volume above 100%");
        let mut gone = key(0.0, 1.0);
        gone.crop.left = 0.7;
        gone.crop.right = 0.5;
        assert!(!with(vec![gone]), "a crop must leave part of the picture");
    }

    #[test]
    fn a_see_through_video_gets_a_transparency_channel() {
        let mut c = clip(0, 0.0, 0.0, 5.0, 1.0);
        c.opacity = 0.4;
        let req = request(vec![c]);
        let graph = build(&req, &sorted_items(&req), &[sound()]);
        assert!(graph.filter.contains("colorchannelmixer=aa=0.4,format=yuva420p"), "{}", graph.filter);

        let solid = request(vec![clip(0, 0.0, 0.0, 5.0, 1.0)]);
        let graph = build(&solid, &sorted_items(&solid), &[sound()]);
        assert!(!graph.filter.contains("colorchannelmixer"), "solid videos need no extra step");
    }

    #[test]
    fn a_detached_sound_draws_nothing_and_a_muted_clip_plays_no_sound() {
        let mut sound_only = clip(0, 0.0, 0.0, 5.0, 1.0);
        sound_only.audio_only = true;
        let mut picture_only = clip(1, 0.0, 0.0, 5.0, 1.0);
        picture_only.mute_audio = true;
        let req = request(vec![sound_only, picture_only]);
        let items = sorted_items(&req);
        let graph = build(&req, &items, &[sound(), sound()]);

        assert!(graph.filter.contains("[base0]null[base1]"), "{}", graph.filter);
        assert!(graph.filter.contains("[0:a]") && !graph.filter.contains("[1:a]"), "{}", graph.filter);
        assert!(graph.filter.contains("[1:v]") && !graph.filter.contains("[0:v]"), "{}", graph.filter);
        assert!(graph.filter.contains("amix=inputs=2"), "one sound + the silent track");

        let mut both = clip(0, 0.0, 0.0, 5.0, 1.0);
        both.audio_only = true;
        both.mute_audio = true;
        assert!(request(vec![both]).validate().is_err());
    }

    #[test]
    fn an_overlay_can_extend_the_video() {
        let mut req = request(vec![clip(0, 0.0, 0.0, 5.0, 1.0)]);
        req.overlays = vec![text_overlay(1, 4.0, 6.0)];
        assert_eq!(req.total_duration(), 10.0);
        assert!(req.validate().is_ok());
    }

    #[test]
    fn bad_overlays_are_rejected() {
        let ok = |o: ExportOverlay| {
            let mut req = request(vec![]);
            req.overlays = vec![o];
            req.validate().is_ok()
        };
        assert!(ok(text_overlay(1, 0.0, 3.0)));
        assert!(!ok(ExportOverlay { png: None, ..text_overlay(1, 0.0, 3.0) }));
        assert!(!ok(ExportOverlay { anim_in: "wobble".into(), ..text_overlay(1, 0.0, 3.0) }));
        assert!(!ok(ExportOverlay { opacity: 2.0, ..text_overlay(1, 0.0, 3.0) }));
        assert!(!ok(ExportOverlay { duration: 0.0, ..text_overlay(1, 0.0, 3.0) }));
        assert!(!ok(ExportOverlay { kind: "image".into(), ..text_overlay(1, 0.0, 3.0) }), "an image needs a file");
    }

    #[test]
    fn graph_places_clips_and_mixes_audio() {
        let req = request(vec![clip(0, 0.0, 0.0, 5.0, 1.0), clip(1, 8.0, 10.0, 13.0, 2.0)]);
        let sorted = sorted_items(&req);
        let graph = build(&req, &sorted, &[sound(), sound()]);

        // 5s clip + (3s at 2x = 1.5s) starting at 8s => 9.5s total.
        assert!(graph.filter.starts_with("color=c=black:s=1280x720:r=30:d=9.5"));
        assert!(graph.filter.contains("setpts=PTS+8/TB[v1]"));
        assert!(graph.filter.contains("enable='between(t,8,9.5)'"));
        assert!(graph.filter.contains("adelay=8000:all=1"));
        assert!(graph.filter.contains("atempo=2"));
        // two clips with sound + the silent track they are mixed onto
        assert!(graph.filter.contains("amix=inputs=3:normalize=0:duration=first"));
        assert!(graph.filter.contains("anullsrc=r=48000:cl=stereo:d=9.5[silence]"));
        assert_eq!(graph.audio_label, Some("[aout]"));
    }

    #[test]
    fn no_audio_means_no_audio_output() {
        let req = request(vec![clip(0, 0.0, 0.0, 5.0, 1.0)]);
        let sorted = sorted_items(&req);
        let graph = build(&req, &sorted, &[ClipAudio { present: false, noise_floor_db: -45.0 }]);
        assert_eq!(graph.audio_label, None);
        assert!(!graph.filter.contains("amix"));
    }

    #[test]
    fn bad_requests_are_rejected() {
        assert!(request(vec![]).validate().is_err());
        let mut odd = request(vec![clip(0, 0.0, 0.0, 5.0, 1.0)]);
        odd.width = 1281;
        assert!(odd.validate().is_err());
        assert!(request(vec![clip(0, 0.0, 5.0, 5.0, 1.0)]).validate().is_err());
        assert!(request(vec![clip(0, 0.0, 0.0, 5.0, 1.0)]).validate().is_ok());
    }
}
