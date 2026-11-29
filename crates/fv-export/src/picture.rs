//! The steps a picture goes through before it is sized and placed, shared by videos and by text / picture /
//! shape overlays: crop, turn, fade in and out, see-through, shadow and glow.
//!
//! Turning, cropping and opacity can change over time with the object's keyframes (one keyframe holds all of
//! them, see keyframes.rs). When they do not actually change between the keyframes, the cheaper fixed steps are used.
//!
//! Everything here happens at the picture's own size (before the final scale), and in an order chosen so that
//! FFmpeg keeps resizing per frame afterwards (a pixel-format step after a per-frame scale stops it).

use super::animation::Anim;
use super::chain::Chain;
use super::graph::num;
use super::keyframes;
use super::look::{Crop, Effects, Look};
use super::request::Keyframe;

/// `#rrggbb` as three numbers. Anything unreadable becomes black.
fn rgb(hex: &str) -> (u8, u8, u8) {
    let digits = hex.trim_start_matches('#');
    let n = if digits.len() == 6 { u32::from_str_radix(digits, 16).unwrap_or(0) } else { 0 };
    (((n >> 16) & 255) as u8, ((n >> 8) & 255) as u8, (n & 255) as u8)
}

/// How each changeable value is done: one fixed value, or an expression that follows the keyframes.
struct Plan {
    rotation_degrees: f64,
    /// The turn, in radians, as an expression of the time since the picture began (when it changes).
    rotation_expr: Option<String>,
    opacity: f64,
    opacity_expr: Option<String>,
    crop: Crop,
    /// left, top, right, bottom as expressions (when the crop changes).
    crop_exprs: Option<[String; 4]>,
}

fn plan(look: &Look, opacity: f64, keys: &[Keyframe]) -> Plan {
    if keys.is_empty() {
        return Plan { rotation_degrees: look.rotation, rotation_expr: None, opacity, opacity_expr: None, crop: look.crop, crop_exprs: None };
    }
    let first = &keys[0];
    let rotations = Keyframe::track_of(keys, |k| k.rotation.to_radians());
    let opacities = Keyframe::track_of(keys, |k| k.opacity);
    let edge = |f: fn(&Keyframe) -> f64| Keyframe::track_of(keys, f);
    let (lefts, tops, rights, bottoms) = (edge(|k| k.crop.left), edge(|k| k.crop.top), edge(|k| k.crop.right), edge(|k| k.crop.bottom));
    let crop_varies = [&lefts, &tops, &rights, &bottoms].iter().any(|t| keyframes::varies(t));
    Plan {
        rotation_degrees: first.rotation,
        rotation_expr: keyframes::varies(&rotations).then(|| keyframes::track(&rotations, "t", 0.0)),
        opacity: first.opacity,
        opacity_expr: keyframes::varies(&opacities).then(|| keyframes::track(&opacities, "T", 0.0)),
        crop: first.crop,
        crop_exprs: crop_varies.then(|| {
            [
                keyframes::track(&lefts, "T", 0.0),
                keyframes::track(&tops, "T", 0.0),
                keyframes::track(&rights, "T", 0.0),
                keyframes::track(&bottoms, "T", 0.0),
            ]
        }),
    }
}

/// Add the picture steps to `chain`. The stream comes out as `yuva420p` (with transparency) ready to be scaled.
///
/// - `opacity`: the fixed opacity (used when there are no keyframes)
/// - `keys`: the object's keyframes (turn, opacity and crop follow them when they change)
/// - `fit_to`: scale the picture to this size right after cropping (pictures that come from a file)
/// - `to_source`: output pixels -> picture pixels, to size the shadow / glow (they scale with the picture)
/// - `plain_yuv`: when nothing needs transparency, just make it `yuv420p` instead (videos)
#[allow(clippy::too_many_arguments)]
pub fn picture_steps(
    chain: &mut Chain,
    look: &Look,
    opacity: f64,
    keys: &[Keyframe],
    anim: &Anim,
    fit_to: Option<(u32, u32)>,
    to_source: f64,
    plain_yuv: bool,
) {
    let plan = plan(look, opacity, keys);
    let turned = plan.rotation_degrees.abs() > 0.01 || plan.rotation_expr.is_some();
    let cropped = !plan.crop.is_none() || plan.crop_exprs.is_some();
    let see_through = plan.opacity < 0.999 || plan.opacity_expr.is_some();
    let effects_on = look.effects.any() && to_source > 0.0;
    let keyed = look.chroma.enabled && !look.cutout;
    let alpha_needed = keyed || look.cutout || turned || cropped || see_through || effects_on || anim.in_on() || anim.out_on();
    if plain_yuv && !alpha_needed {
        chain.push("format=yuv420p");
        return;
    }

    chain.push("format=rgba");

    // Background removal: pixels close to the chosen colour become see-through (before anything is cut or turned).
    if keyed {
        let (r, g, b) = rgb(&look.chroma.color);
        chain.push(format!(
            "colorkey=color=0x{r:02x}{g:02x}{b:02x}:similarity={}:blend={}",
            num(look.chroma.similarity.max(0.001)),
            num(look.chroma.softness)
        ));
    }

    // Crop that stays the same: cut the edges, then put transparent edges back so the picture keeps its size and centre.
    if plan.crop_exprs.is_none() && !plan.crop.is_none() {
        let c = &plan.crop;
        let (kx, ky) = (1.0 - c.left - c.right, 1.0 - c.top - c.bottom);
        chain.push(format!("crop=w='iw*{}':h='ih*{}':x='iw*{}':y='ih*{}'", num(kx), num(ky), num(c.left), num(c.top)));
        chain.push(format!(
            "pad=w='round(iw/{kx})':h='round(ih/{ky})':x='round(iw/{kx}*{l})':y='round(ih/{ky}*{t})':color=black@0",
            kx = num(kx),
            ky = num(ky),
            l = num(c.left),
            t = num(c.top)
        ));
    }
    if let Some((w, h)) = fit_to {
        chain.push(format!("scale={w}:{h}"));
    }

    // Crop that changes over time: make the cut-away edges transparent, a bit differently each frame.
    if let Some(edges) = &plan.crop_exprs {
        chain.push("format=yuva420p");
        crop_mask_step(chain, edges);
        chain.push("format=rgba");
    }

    // Turn it, on a bigger transparent canvas so no corner is cut off.
    if let Some(expr) = &plan.rotation_expr {
        chain.push(format!("rotate=a='{expr}':ow='ceil(hypot(iw,ih))':oh='ceil(hypot(iw,ih))':c=black@0"));
    } else if plan.rotation_degrees.abs() > 0.01 {
        let rad = num(plan.rotation_degrees.to_radians());
        chain.push(format!("rotate=a={rad}:ow=rotw({rad}):oh=roth({rad}):c=black@0"));
    }

    for fade in anim.fade_filters() {
        chain.push(fade);
    }
    if plan.opacity_expr.is_none() && plan.opacity < 0.999 {
        chain.push(format!("colorchannelmixer=aa={}", num(plan.opacity)));
    }

    if effects_on {
        effects_steps(chain, &look.effects, to_source, keys);
    }

    chain.push("format=yuva420p");

    if let Some(expr) = &plan.opacity_expr {
        alpha_step(chain, &format!("A*({expr})"));
    }
}

/// Change the transparency channel of the stream with an expression (`A` is the old value). `blend` can use the
/// time `T` and the position `X`, `Y` (with the size `W`, `H`) in its expression; the colour planes pass through.
fn alpha_step(chain: &mut Chain, alpha_expr: &str) {
    chain.flush();
    let (a, b, out) = (chain.fresh(), chain.fresh(), chain.fresh());
    let from = chain.label.clone();
    chain.parts.push(format!("[{from}]split[{a}][{b}]"));
    chain.parts.push(format!("[{a}][{b}]blend=c0_expr=A:c1_expr=A:c2_expr=A:c3_expr='{alpha_expr}'[{out}]"));
    chain.label = out;
}

/// Cut away the edges (fractions that follow the keyframes) by making them transparent.
fn crop_mask_step(chain: &mut Chain, [left, top, right, bottom]: &[String; 4]) {
    let inside = format!("gte(X,W*({left}))*lt(X,W*(1-({right})))*gte(Y,H*({top}))*lt(Y,H*(1-({bottom})))");
    alpha_step(chain, &format!("A*({inside})"));
}

/// Shadow and glow: soft coloured copies of the picture's shape, laid under it. Sizes arrive in output
/// pixels and are turned into the picture's own pixels with `to_source`.
fn effects_steps(chain: &mut Chain, fx: &Effects, to_source: f64, keys: &[Keyframe]) {
    let glow = fx.glow && fx.glow_size > 0.0;
    let shadow = fx.shadow;
    if !glow && !shadow {
        return;
    }
    let glow_blur = fx.glow_size * to_source;
    let shadow_blur = fx.shadow_blur * to_source;
    let distance = fx.shadow_distance * to_source;
    let angle = fx.shadow_angle.to_radians();
    let (dx, dy) = ((angle.cos() * distance).round() as i64, (angle.sin() * distance).round() as i64);

    // Room around the picture for the soft edges (each side).
    let mut reach: f64 = 0.0;
    if glow {
        reach = reach.max(glow_blur * 2.0);
    }
    if shadow {
        reach = reach.max(shadow_blur * 2.0 + distance);
    }
    let pad = reach.ceil().max(1.0) as i64;
    chain.push(format!("pad=w=iw+{}:h=ih+{}:x={pad}:y={pad}:color=black@0", pad * 2, pad * 2));

    // Split the picture: an empty (transparent) base, the glow, the shadow, and the picture itself.
    chain.flush();
    let source = chain.label.clone();
    let count = 2 + usize::from(glow) + usize::from(shadow);
    let labels: Vec<String> = (0..count).map(|_| chain.fresh()).collect();
    chain.parts.push(format!("[{source}]split={count}{}", labels.iter().map(|l| format!("[{l}]")).collect::<String>()));
    let mut next_label = labels.iter();

    let base = next_label.next().unwrap();
    let mut current = chain.fresh();
    chain.parts.push(format!("[{base}]lutrgb=r=0:g=0:b=0:a=0[{current}]"));

    // `x` and `y` are where the layer lands relative to the picture.
    let lay = |chain: &mut Chain, layer: &str, x: i64, y: i64, current: &mut String| {
        let out = chain.fresh();
        chain.parts.push(format!("[{current}][{layer}]overlay=x={x}:y={y}:format=rgb[{out}]"));
        *current = out;
    };
    // How strong each layer is: fixed, or following the keyframes (the strength is then worked out per frame).
    let strength = |fixed: f64, value: fn(&Keyframe) -> f64| -> (f64, Option<String>) {
        if keys.is_empty() {
            return (fixed, None);
        }
        let track = Keyframe::track_of(keys, value);
        (value(&keys[0]), keyframes::varies(&track).then(|| keyframes::track(&track, "T", 0.0)))
    };
    let tint = |chain: &mut Chain, input: &str, color: &str, blur: f64, (opacity, expr): (f64, Option<String>)| -> String {
        let (r, g, b) = rgb(color);
        let out = chain.fresh();
        let blur_step = if blur > 0.05 { format!(",gblur=sigma={}", num(blur / 2.0)) } else { String::new() };
        let Some(expr) = expr else {
            chain.parts.push(format!("[{input}]lutrgb=r={r}:g={g}:b={b}{blur_step},colorchannelmixer=aa={}[{out}]", num(opacity)));
            return out;
        };
        // Changing strength: tint and blur at full strength, then scale the see-through channel by the keyframes.
        let (solid, a, b2) = (chain.fresh(), chain.fresh(), chain.fresh());
        chain.parts.push(format!("[{input}]lutrgb=r={r}:g={g}:b={b}{blur_step}[{solid}]"));
        chain.parts.push(format!("[{solid}]split[{a}][{b2}]"));
        chain.parts.push(format!("[{a}][{b2}]blend=c0_expr=A:c1_expr=A:c2_expr=A:c3_expr='A*({expr})'[{out}]"));
        out
    };
    let shadow_strength = strength(fx.shadow_opacity, |k| k.shadow_opacity);
    let glow_strength = strength(fx.glow_opacity, |k| k.glow_opacity);

    if glow {
        let input = next_label.next().unwrap().clone();
        let tinted = tint(chain, &input, &fx.glow_color, glow_blur, glow_strength.clone());
        // Twice, so the glow is strong close to the picture and fades outward.
        let (g1, g2) = (chain.fresh(), chain.fresh());
        chain.parts.push(format!("[{tinted}]split[{g1}][{g2}]"));
        lay(chain, &g1, 0, 0, &mut current);
        lay(chain, &g2, 0, 0, &mut current);
    }
    if shadow {
        let input = next_label.next().unwrap().clone();
        let tinted = tint(chain, &input, &fx.shadow_color, shadow_blur, shadow_strength.clone());
        lay(chain, &tinted, dx, dy, &mut current);
    }
    let picture = next_label.next().unwrap().clone();
    lay(chain, &picture, 0, 0, &mut current);
    chain.label = current;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anim(kind: &str) -> Anim<'_> {
        Anim { in_kind: kind, in_duration: 1.0, out_kind: "none", out_duration: 0.5, start: 2.0, duration: 4.0 }
    }

    fn key(t: f64) -> Keyframe {
        Keyframe { t, x: 0.0, y: 0.0, scale: 1.0, rotation: 0.0, opacity: 1.0, volume: 1.0, crop: Crop::default(), shadow_opacity: 1.0, glow_opacity: 1.0, sharpen: 0.0, brightness: 0.0, contrast: 1.0, saturation: 1.0 }
    }

    fn lines(look: &Look, opacity: f64, keys: &[Keyframe], anim: &Anim, plain: bool) -> String {
        let mut chain = Chain::new("0:v", "p");
        picture_steps(&mut chain, look, opacity, keys, anim, None, 1.0, plain);
        chain.finish("out").join(";")
    }

    #[test]
    fn shadow_and_glow_strength_follow_the_keyframes() {
        let mut look = Look::default();
        look.effects.shadow = true;
        look.effects.glow = true;
        look.effects.glow_size = 5.0;
        let mut b = key(2.0);
        b.shadow_opacity = 0.0;
        let text = lines(&look, 1.0, &[key(0.0), b], &anim("none"), true);
        // the shadow changes (blend on the see-through channel), the glow stays a fixed strength
        assert_eq!(text.matches("c3_expr='A*(").count(), 1, "{text}");
        assert!(text.contains("colorchannelmixer=aa=1["), "{text}");
    }

    #[test]
    fn background_removal_keys_the_colour_before_anything_else() {
        let mut look = Look::default();
        look.chroma.enabled = true;
        look.chroma.color = "#00ff00".into();
        look.crop.left = 0.1;
        let text = lines(&look, 1.0, &[], &anim("none"), true);
        let key = text.find("colorkey=color=0x00ff00:similarity=0.3:blend=0.1").expect(&text);
        assert!(text.find("format=rgba").unwrap() < key && key < text.find("crop=").unwrap(), "{text}");
        assert!(text.contains("format=yuva420p"), "{text}");
    }

    #[test]
    fn a_plain_video_only_needs_its_pixel_format() {
        assert_eq!(lines(&Look::default(), 1.0, &[], &anim("none"), true), "[0:v]format=yuv420p[out]");
    }

    #[test]
    fn crop_cuts_then_pads_back_to_the_full_size() {
        let mut look = Look::default();
        look.crop.left = 0.1;
        look.crop.bottom = 0.2;
        let text = lines(&look, 1.0, &[], &anim("none"), true);
        assert!(text.contains("crop=w='iw*0.9':h='ih*0.8':x='iw*0.1':y='ih*0'"), "{text}");
        assert!(text.contains("pad=w='round(iw/0.9)':h='round(ih/0.8)':x='round(iw/0.9*0.1)':y='round(ih/0.8*0)'"), "{text}");
    }

    #[test]
    fn rotation_uses_a_bigger_transparent_canvas() {
        let look = Look { rotation: 90.0, ..Look::default() };
        let text = lines(&look, 1.0, &[], &anim("none"), true);
        assert!(text.contains("rotate=a=1.570796:ow=rotw(1.570796):oh=roth(1.570796):c=black@0"), "{text}");
        assert!(text.ends_with("format=yuva420p[out]"), "{text}");
    }

    #[test]
    fn fades_and_fixed_opacity_come_before_the_final_format() {
        let text = lines(&Look::default(), 0.5, &[], &anim("fade"), true);
        assert!(text.contains("fade=t=in:st=0:d=1:alpha=1"), "{text}");
        assert!(text.contains("colorchannelmixer=aa=0.5"), "{text}");
    }

    #[test]
    fn keyframes_that_change_opacity_use_blend_and_replace_the_fixed_opacity() {
        let mut keys = vec![key(0.0), key(2.0)];
        keys[1].opacity = 0.0;
        let text = lines(&Look::default(), 0.5, &keys, &anim("none"), true);
        assert!(!text.contains("colorchannelmixer"), "{text}");
        assert!(text.contains("blend=c0_expr=A:c1_expr=A:c2_expr=A:c3_expr='A*((1+(-1)*"), "{text}");
        assert!(text.contains("clip((T-0)/2,0,1)"), "{text}");
    }

    #[test]
    fn keyframes_that_do_not_change_a_value_keep_the_cheap_fixed_step() {
        // the same turn, opacity and crop in both keyframes: no blend, no per-frame rotate
        let mut keys = vec![key(0.0), key(2.0)];
        for k in &mut keys {
            k.rotation = 90.0;
            k.opacity = 0.5;
            k.crop.left = 0.2;
        }
        let text = lines(&Look::default(), 1.0, &keys, &anim("none"), true);
        assert!(!text.contains("blend="), "{text}");
        assert!(text.contains("rotate=a=1.570796:ow=rotw("), "{text}");
        assert!(text.contains("colorchannelmixer=aa=0.5") && text.contains("crop=w='iw*0.8'"), "{text}");
    }

    #[test]
    fn a_turn_that_changes_is_worked_out_for_every_frame() {
        let mut keys = vec![key(0.0), key(2.0)];
        keys[1].rotation = 180.0;
        let text = lines(&Look::default(), 1.0, &keys, &anim("none"), true);
        assert!(text.contains("rotate=a='(0+(3.141593)*"), "{text}");
        assert!(text.contains("ow='ceil(hypot(iw,ih))'"), "{text}");
    }

    #[test]
    fn a_crop_that_changes_makes_the_edges_transparent_before_the_turn() {
        let mut keys = vec![key(0.0), key(2.0)];
        keys[1].crop.left = 0.5;
        keys[1].rotation = 20.0;
        let text = lines(&Look::default(), 1.0, &keys, &anim("none"), true);
        let mask = text.find("gte(X,W*((0+(0.5)*").expect("mask");
        let rotate = text.find("rotate=").expect("rotate");
        assert!(mask < rotate, "the crop is made in the picture's own space, before it is turned: {text}");
    }

    #[test]
    fn shadow_and_glow_are_layered_under_the_picture() {
        let look = Look {
            effects: Effects {
                shadow: true,
                shadow_blur: 10.0,
                shadow_distance: 20.0,
                shadow_angle: 90.0,
                glow: true,
                glow_size: 8.0,
                glow_color: "#ffd23f".into(),
                ..Effects::default()
            },
            ..Look::default()
        };
        let text = lines(&look, 1.0, &[], &anim("none"), true);
        assert!(text.contains("pad=w=iw+80:h=ih+80:x=40:y=40:color=black@0"), "{text}");
        assert!(text.contains("split=4"), "{text}");
        assert!(text.contains("lutrgb=r=255:g=210:b=63,gblur=sigma=4"), "{text}");
        assert!(text.contains("overlay=x=0:y=20:format=rgb"), "the shadow is moved down by its distance: {text}");
    }
}
