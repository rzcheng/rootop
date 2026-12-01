//! Elder Moss: an elder leafling who swings on the Cloud Pine's swing on the Disk view's tree
//! panel, in both looks (`k` = 1 standard, 2 HD at 1-px detail).
//!
//! He is a garden sprout grown old and wizardy: the sprouts' own bulb (11×9 standard, 20×17 HD),
//! stepped light, one crisp outline and their face grammar, with closed smiling eyes, brows like
//! snowdrifts, a wizard's hat folded from an autumn leaf (his own sprout curling out of the tip),
//! a jade leaf robe with its midrib across, a long flowing beard with a curled tip and a
//! handlebar mustache. He holds a crooked wooden wand with a glowing seed in its curl. Five runes
//! orbit him on a tilted ring, a third eye breathes on his brow, a warm aura breathes behind
//! him and four pollen motes drift round him.
//!
//! His loop runs every 12 s on wall-clock time: he meditates as he swings (0-4 s), strokes his
//! beard twice (4-6.5 s), peeks at you with one eye (6.9-7.9 s) and floats 2 px above the seat
//! (8.2-11.6 s) while his aura and runes brighten and the swing calms by half. Night makes the
//! seed his lantern and the aura gold; sweaty gives him a bead on his brow; on fire he is
//! unbothered, his aura and runes turned cool teal. Calm mode holds him still, meditating.
//!
//! Cost: the body (bulb, robe, hat, outline, brows and face) is painted once per pose and mood
//! and cached; each frame blits it and draws a few hundred px of beard, aura and sparks.
//! Ported from the concept's `wizard.py` and `wizardy.py` (`wizard_sage(..., "moss")`).
use super::canvas::Canvas;
use super::color::*;
use super::tree::{Mood, lit};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

const EYE: Rgb = hex(0x1E2A12);
const BLUSH: Rgb = hex(0xF2A6A6);
const OUT_HD: Rgb = hex(0x3E5A26);
const BROW: [Rgb; 2] = [hex(0xFBF8F0), hex(0xD0CABC)];
const BODY: Rgb = hex(0xCBD8B8);
const ROBE: [Rgb; 4] = [hex(0x1F5E4E), hex(0x2F8070), hex(0x48A68E), hex(0x9AD8BE)];
const HAT: [Rgb; 4] = [hex(0x6E3A14), hex(0xA85E22), hex(0xD88E36), hex(0xF0BC62)];
const BEARD: [Rgb; 4] = [hex(0xFFFDF6), hex(0xE8E2D4), hex(0xC4BCAC), hex(0x9A9284)];
const GLYPHS: [&[(i32, i32)]; 5] = [
    &[(0, 0), (1, 0), (2, 0), (1, 1), (1, 2)],
    &[(0, 0), (0, 1), (0, 2), (1, 1), (2, 0), (2, 2)],
    &[(1, 0), (0, 1), (2, 1), (1, 2)],
    &[(0, 0), (2, 0), (1, 1), (0, 2), (1, 2), (2, 2)],
    &[(0, 2), (1, 1), (2, 0), (2, 1), (2, 2)],
];
/// His loop (s) and the swing's period (s).
pub const LOOP: f64 = 12.0;
const SWING_T: f64 = 4.0;

fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Where he is in his loop: the beard stroke (0 rest .. 1 down the beard, or None), whether one
/// eye peeks open, and how high he floats (0..1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beat {
    pub stroke: Option<f32>,
    pub peek: bool,
    pub lift: f32,
}

pub fn beat(t: f64, calm: bool) -> Beat {
    if calm {
        return Beat::default();
    }
    let u = t.rem_euclid(LOOP) as f32;
    let mut b = Beat::default();
    if (4.0..6.5).contains(&u) {
        // twice down the beard and back up (a triangle: it starts and ends at rest)
        let f = ((u - 4.0) / 1.25).fract();
        b.stroke = Some(1.0 - (2.0 * f - 1.0).abs());
    }
    b.peek = (6.9..7.9).contains(&u);
    if (8.2..11.6).contains(&u) {
        b.lift = ease((u - 8.2) / 0.9) * (1.0 - ease((u - 10.7) / 0.9));
    }
    b
}

/// The swing's phase offset (s): its turning points never fall exactly on a frame (at any
/// frame rate), so a pixel near a turning point never steps out and straight back.
const PH0: f64 = 0.0137;

/// The swing's angle with him on it (`sg`: the swing): a pendulum on a 4 s period, calmer by
/// half while he floats; still in calm mode. Its turning points land on whole pixels (the seat
/// rests there, never flipping a pixel back and forth), and a new amplitude takes over only
/// mid-swing, where the seat passes its rest place (it never jumps).
pub fn swing_theta(t: f64, calm: bool, sg: &crate::ui::pine::SwingGeo) -> f32 {
    if calm {
        return 0.0;
    }
    let (cx, _, ln) = sg.pivot();
    if ln <= 1.0 {
        return 0.0;
    }
    let half = SWING_T / 2.0;
    let tz = ((t + PH0) / half).floor() * half - PH0;
    let a0 = ln * 0.13f32.sin() * (1.0 - 0.5 * beat(tz, false).lift);
    let a = ((cx + a0).round() - cx).clamp(0.5, ln * 0.5);
    (a / ln).asin() * (TAU as f64 * (t + PH0) / SWING_T).sin() as f32
}

/// A sprite being painted: pixels in paint order (a later one replaces an earlier one).
#[derive(Default)]
struct Spr {
    px: Vec<((i32, i32), Rgb)>,
    at: HashMap<(i32, i32), usize>,
}
impl Spr {
    fn p(&mut self, x: f32, y: f32, c: Rgb) {
        let q = (x.floor() as i32, y.floor() as i32);
        match self.at.get(&q) {
            Some(&i) => self.px[i].1 = c,
            None => {
                self.at.insert(q, self.px.len());
                self.px.push((q, c));
            }
        }
    }
    fn has(&self, q: (i32, i32)) -> bool {
        self.at.contains_key(&q)
    }
    /// One crisp outline: soft where the light comes from (the left and above), dark elsewhere.
    fn outline(&mut self, dark: Rgb, soft: Rgb) {
        let mut add: Vec<((i32, i32), Rgb)> = vec![];
        let mut seen: HashMap<(i32, i32), ()> = HashMap::new();
        for &((x, y), _) in &self.px {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let q = (x + dx, y + dy);
                if !self.has(q) && !seen.contains_key(&q) {
                    seen.insert(q, ());
                    add.push((q, if dx == -1 || dy == -1 { soft } else { dark }));
                }
            }
        }
        for (q, c) in add {
            self.p(q.0 as f32, q.1 as f32, c);
        }
    }
}

/// The seedling bulb in stepped tones (light from the top left), onion-tipped. Returns which
/// pixels are bulb and their tone (0 shade, 1 mid, 2 light).
fn bulb(s: &mut Spr, cx: f32, cy: f32, rx: f32, ry: f32, base: Rgb, k: i32) -> Vec<((i32, i32), u8)> {
    let (sh, md, lt) = (mix(base, hex(0x3A5A20), 0.32), base, mix(base, hex(0xFFFFF0), 0.35));
    let mut out = vec![];
    for yy in (cy - ry - 2.0) as i32..(cy + ry + 2.0) as i32 {
        let dyn_ = (yy as f32 + 0.5 - cy) / ry;
        if dyn_.abs() > 1.0 {
            continue;
        }
        let pw = if dyn_ < 0.0 { 2.0 } else { 2.5 };
        let hw = rx * (1.0 - dyn_.abs().powf(pw)).powf(1.0 / pw);
        for xx in (cx - rx - 2.0) as i32..(cx + rx + 3.0) as i32 {
            let dxn = (xx as f32 + 0.5 - cx) / hw.max(0.01);
            if dxn.abs() > 1.0 {
                continue;
            }
            let (nx, ny) = (dxn * hw / rx, dyn_);
            let nz = (1.0 - nx * nx - ny * ny * 0.85).max(0.0).sqrt();
            let diff = -0.55 * nx - 0.6 * ny + 0.58 * nz;
            let tone = if diff < 0.18 {
                0
            } else if diff < 0.6 {
                1
            } else {
                2
            };
            s.p(xx as f32, yy as f32, [sh, md, lt][tone as usize]);
            out.push(((xx, yy), tone));
        }
    }
    let tips: &[f32] = if k > 1 { &[-1.0, 0.0, 1.0] } else { &[0.0] };
    for &dx in tips {
        s.p(cx + dx, cy - ry - 0.5, md);
    }
    // a crisp highlight toward the light
    let (hxp, hyp) = (cx - rx * 0.42, cy - ry * 0.5);
    let hl: &[(f32, f32)] = if k > 1 { &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] } else { &[(0.0, 0.0)] };
    for &(ox, oy) in hl {
        s.p(hxp + ox, hyp + oy, mix(lt, WHITE, 0.5));
    }
    out
}

/// A cone of leaf (his hat): lit on the left, its tip bending a little to the right.
#[allow(clippy::too_many_arguments)]
fn cone(s: &mut Spr, cx: f32, hb: f32, hh: f32, hw: f32, k: i32, sway: f32, ramp: &[Rgb; 4], vein: bool) {
    let kf = k as f32;
    for j in 0..=(hh as i32) {
        let f = j as f32 / hh;
        let w = hw * (1.0 - f).powf(1.35);
        let xc = cx + 1.2 * kf * f * f + sway * f * f;
        for xx in (xc - w).floor() as i32..=(xc + w).ceil() as i32 {
            if (xx as f32 + 0.5 - xc).abs() > w + 0.3 {
                continue;
            }
            let side = (xx as f32 + 0.5 - xc) / w.max(0.5);
            let mut tone = if side < -0.35 {
                3
            } else if side < 0.3 {
                2
            } else {
                1
            };
            if j == 0 {
                tone = if k == 1 { 0 } else { 1 };
            }
            s.p(xx as f32, hb - j as f32, ramp[tone]);
        }
        if vein && k > 1 && 1 < j && f < 0.85 {
            s.p(xc + 0.5 - 0.6 * f, hb - j as f32, ramp[1]); // the leaf's vein
        }
    }
}

/// The hat folded from an autumn leaf, his own sprout curling out of its tip.
fn hat(s: &mut Spr, cx: f32, cy: f32, rx: f32, ry: f32, k: i32) {
    let hb = cy - ry * if k > 1 { 0.72 } else { 0.6 };
    let (hh, hw) = if k == 1 { (7.0, rx * 0.9) } else { (15.0, rx * 0.95) };
    cone(s, cx, hb, hh, hw, k, 0.0, &HAT, true);
    let tip = (cx + 1.2 * k as f32, hb - hh);
    let curl: &[(f32, f32)] = if k == 1 {
        &[(0.0, -1.0), (1.0, -2.0), (2.0, -2.0), (2.0, -1.0)]
    } else {
        &[(0.0, -1.0), (0.0, -2.0), (1.0, -3.0), (2.0, -4.0), (3.0, -4.0), (4.0, -3.0), (4.0, -2.0), (3.0, -1.0)]
    };
    for &(dx, dy) in curl {
        s.p(tip.0 + dx, tip.1 + dy, hex(0x5E9A22));
    }
    if k > 1 {
        let mut xx = (cx - hw) as i32 - 1;
        while xx < (cx + hw) as i32 + 2 {
            s.p(xx as f32, hb + 1.0, HAT[1]); // the brim's scallops
            xx += 3;
        }
    }
}

/// His body: the bulb in its jade leaf robe, a hand folded in front, the hat. Returns the face's
/// row (`fy`).
fn body(s: &mut Spr, cx: f32, sy: f32, k: i32) -> f32 {
    let (rx, ry) = if k == 1 { (5.5, 4.6) } else { (10.0, 8.6) };
    let cy = sy - ry + if k == 1 { 0.0 } else { 1.0 };
    let tones = bulb(s, cx, cy, rx, ry, BODY, k);
    for ((x, y), tone) in tones {
        let dyn_ = (y as f32 + 0.5 - cy) / ry;
        let edge = 0.2 + 0.22 * ((x as f32 + 0.5 - cx) / rx).abs().powf(1.5);
        if dyn_ > edge {
            let mut t = tone as usize + 1;
            if dyn_ > 0.8 {
                t = t.saturating_sub(1);
            }
            s.p(x as f32, y as f32, ROBE[t.min(2)]);
            let u = (x as f32 + 0.5 - cx) / rx + (dyn_ - 0.6) * 1.3;
            if u.abs() < if k > 1 { 0.09 } else { 0.12 } {
                s.p(x as f32, y as f32, ROBE[3]); // the leaf's midrib, running across him
            }
        }
    }
    let hand = mix(BODY, hex(0x3A5A20), 0.12);
    if k > 1 {
        // the left hand rests on the robe (the right one strokes the beard: drawn each frame)
        let hy = cy + ry * 0.45;
        for dx in 0..3 {
            for dy in 0..2 {
                s.p(cx - 3.0 + dx as f32, hy + dy as f32, if dy == 0 { hand } else { mix(hand, hex(0x3A5A20), 0.2) });
            }
        }
    } else {
        s.p(cx - 1.0, cy + 2.0, hand);
    }
    hat(s, cx, cy, rx, ry, k);
    if k > 1 {
        s.outline(OUT_HD, mix(OUT_HD, BODY, 0.45));
    } else {
        s.outline(mix(BODY, hex(0x3A5A20), 0.6), mix(BODY, hex(0x3A5A20), 0.45));
    }
    cy - 1.0
}

/// Snowdrift brows falling past his cheeks, closed smiling eyes (one peeks), blush.
fn face(s: &mut Spr, cx: f32, fy: f32, k: i32, peek: bool) {
    if k == 1 {
        for side in [-1.0f32, 1.0] {
            let ex = if side < 0.0 { cx - 3.0 } else { cx + 2.0 };
            let open = peek && side > 0.0;
            let lift = if open { 1.0 } else { 0.0 };
            let out = if side < 0.0 { -1.0 } else { 2.0 };
            s.p(ex, fy - 1.0 - lift, BROW[0]);
            s.p(ex + 1.0, fy - 1.0 - lift, BROW[0]);
            s.p(ex + out, fy - lift, BROW[1]);
            s.p(ex + out, fy + 1.0 - lift, BROW[1]);
            if open {
                s.p(ex, fy, WHITE);
                s.p(ex + 1.0, fy, EYE);
                s.p(ex + 1.0, fy + 1.0, EYE);
                s.p(ex, fy + 1.0, EYE);
            } else {
                s.p(ex, fy + 1.0, EYE);
                s.p(ex + 1.0, fy + 1.0, EYE);
            }
        }
        s.p(cx - 4.5, fy + 2.0, BLUSH);
        s.p(cx + 4.0, fy + 2.0, BLUSH);
        return;
    }
    for side in [-1.0f32, 1.0] {
        let ex = if side < 0.0 { cx - 5.0 } else { cx + 4.0 };
        let open = peek && side > 0.0;
        let lift = if open { 1.0 } else { 0.0 };
        let pts = [(-1.0, -2.0), (0.0, -2.0), (1.0, -2.0), (2.0, -2.0), (0.0, -3.0), (1.0, -3.0)];
        let out: [(f32, f32); 8] = if side < 0.0 {
            [(-2.0, -1.0), (-3.0, 0.0), (-3.0, 1.0), (-4.0, 2.0), (-4.0, 3.0), (-4.0, 4.0), (-5.0, 5.0), (-5.0, 6.0)]
        } else {
            [(3.0, -1.0), (4.0, 0.0), (4.0, 1.0), (5.0, 2.0), (5.0, 3.0), (5.0, 4.0), (6.0, 5.0), (6.0, 6.0)]
        };
        for (dx, dy) in pts {
            s.p(ex + dx, fy + dy - lift, BROW[0]);
        }
        for (i, (dx, dy)) in out.into_iter().enumerate() {
            s.p(ex + dx, fy + dy - lift, if i < 2 || i % 2 == 0 { BROW[0] } else { BROW[1] });
        }
        if open {
            for dy in 0..3 {
                for dx in 0..2 {
                    s.p(ex + dx as f32, fy + dy as f32, EYE);
                }
            }
            s.p(ex, fy, WHITE);
        } else {
            for (dx, dy) in [(-1.0, 1.0), (0.0, 2.0), (1.0, 2.0), (2.0, 1.0)] {
                s.p(ex + dx, fy + dy, EYE);
            }
        }
    }
    for dx in [-7.0, -6.0, 6.0, 7.0] {
        s.p(cx + dx, fy + 4.0, BLUSH);
    }
}

fn mood_key(md: Mood) -> u8 {
    md.night as u8 | (md.dusk as u8) << 1 | (md.hot as u8) << 2 | (md.sweaty as u8) << 3
}

/// A cached pose: pixels relative to (x, sy), and the face's row relative to sy.
struct Pose {
    px: Vec<(i32, i32, Rgb)>,
    fy: f32,
}

/// Elder Moss, with his painted poses.
#[derive(Default)]
pub struct Elder {
    poses: HashMap<(i32, bool, u8), Pose>,
}

/// Additive light (glows, runes, sparks).
fn add(cv: &mut Canvas, x: f32, y: f32, c: Rgb, a: f32) {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    if a <= 0.0 || xi < 0 || yi < 0 || xi >= cv.w || yi >= cv.h {
        return;
    }
    let p = cv.get(xi, yi);
    cv.set(xi, yi, [(p[0] + c[0] * a).min(255.0), (p[1] + c[1] * a).min(255.0), (p[2] + c[2] * a).min(255.0)]);
}
fn blend(cv: &mut Canvas, x: f32, y: f32, c: Rgb, a: f32) {
    cv.blend(x.floor() as i32, y.floor() as i32, c, a.clamp(0.0, 1.0));
}
/// A soft round glow, quantised to three rings so it stays pixel art.
fn glow(cv: &mut Canvas, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
    for y in (cy - r - 1.0) as i32..(cy + r + 2.0) as i32 {
        for x in (cx - r - 1.0) as i32..(cx + r + 2.0) as i32 {
            let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) / r.max(0.5);
            if d < 1.0 {
                add(cv, x as f32, y as f32, c, a * ((1.0 - d) * 3.0).ceil() / 3.0);
            }
        }
    }
}

impl Elder {
    pub fn new() -> Self {
        Self::default()
    }

    /// How far above the seat he reaches (his hat's curl), and below it (his beard's tip), in px.
    pub fn reach(k: i32) -> (i32, i32) {
        if k == 1 { (19, 14) } else { (38, 28) }
    }

    fn pose(&mut self, k: i32, peek: bool, md: Mood) -> &Pose {
        self.poses.entry((k, peek, mood_key(md))).or_insert_with(|| {
            let mut s = Spr::default();
            let fy = body(&mut s, 0.0, 0.0, k);
            face(&mut s, 0.0, fy, k, peek);
            let px = s.px.iter().map(|&((x, y), c)| (x, y, lit(c, md, 0.0))).collect();
            Pose { px, fy }
        })
    }

    /// Draw him sitting with his bulb's bottom on the seat at (x, sy), the swing at `theta`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, cv: &mut Canvas, x: f32, sy: f32, k: i32, md: Mood, t: f64, sg: &crate::ui::pine::SwingGeo, calm: bool) {
        let kf = k as f32;
        let b = beat(t, calm);
        let lift = b.lift;
        // calm: the loop holds still (the aura at rest, the runes and motes where they stand)
        let tt = if calm { 0.0 } else { t };
        let tf = tt as f32;
        // the swing's phase: the beard's own wave and its drag ride on it, so each of its rows
        // follows one smooth sine with the seat (rounded once: it never steps out and back)
        let ph = if calm { 0.0 } else { (TAU as f64 * (t + PH0) / SWING_T) as f32 };
        let theta = swing_theta(tt, calm, sg);
        let xf = x;
        let (x, sy) = (x.round(), sy.round());
        let dy = -(lift * 2.0 * kf).round();
        let cy = sy - (if k == 1 { 6.0 } else { 12.0 }) + dy;
        let hot = md.hot;
        let sway = theta.sin() * 4.0;
        // ---- behind him: the aura, the far runes and motes, the wand and its sparks
        let pulse = 0.5 + 0.5 * (tf * TAU / 4.0).sin();
        let acol = if hot {
            hex(0x3FD8B0)
        } else if md.night {
            hex(0xFFC860)
        } else {
            hex(0xFFF0B8)
        };
        let aa = (0.1 + 0.1 * pulse + 0.18 * lift) * if md.night { 0.9 } else { 1.0 };
        let (rx, ry) = ((9.0 + pulse + 2.0 * lift) * kf, (10.0 + pulse + 2.0 * lift) * kf);
        for yy in (cy - ry - 1.0) as i32..(cy + ry + 2.0) as i32 {
            for xx in (x - rx - 1.0) as i32..(x + rx + 2.0) as i32 {
                let d = ((xx as f32 + 0.5 - x) / rx).hypot((yy as f32 + 0.5 - cy) / ry);
                if d < 1.0 {
                    add(cv, xx as f32, yy as f32, acol, aa * ((1.0 - d).powf(1.6) * 4.0).ceil() / 4.0);
                }
            }
        }
        self.runes(cv, xf, cy, k, md, tf, lift, false);
        self.motes(cv, xf, cy, k, md, tf, lift, false);
        let gk = 0.5 + 0.5 * (tf * TAU / 4.0).sin();
        self.wand(cv, x, sy + dy, k, md, gk);
        if !calm {
            let (bx, top) = (x - if k == 1 { 8.0 } else { 15.0 }, sy + dy - if k == 1 { 13.0 } else { 27.0 });
            let (sx, syy) = (bx + if k == 1 { 1.5 } else { 2.5 }, top);
            for i in 0..4 {
                let ph = (tf * 0.6 + i as f32 / 4.0).fract();
                add(cv, (sx + (ph * 3.0 + i as f32).sin() * 2.0 * kf).round(), syy - ph * 9.0 * kf, hex(0xFFF4B0), (1.0 - ph) * 0.9);
            }
        }
        // ---- him
        let pose = self.pose(k, b.peek, md);
        let fy = pose.fy + sy + dy;
        for &(px_, py_, c) in &pose.px {
            cv.set(x as i32 + px_, (sy + dy) as i32 + py_, c);
        }
        // the long flowing beard: it widens below his chin and tapers to a curled tip; it waves
        // on its own and the swing drags it
        let g = BEARD.map(|c| lit(c, md, 0.0));
        let y0 = fy + if k == 1 { 3.0 } else { 5.0 };
        let ln = if k == 1 { 15 } else { 30 };
        let w0 = if k == 1 { 2.6 } else { 5.5 };
        let mut last = (x, y0);
        for j in 0..ln {
            let f = j as f32 / ln as f32;
            let width = w0 * (0.75 + 0.5 * ((f * 1.6).min(1.0) * PI * 0.5).sin()) * (1.0 - f).powf(0.7);
            let wave = (ph - f * 2.5).sin() * 1.2 * kf * f - sway * f * f * if k > 1 { 3.0 } else { 1.5 };
            let cxj = xf + wave;
            let c0 = cxj.round() as i32;
            for xx in (cxj - width).round() as i32..=(cxj + width).round() as i32 {
                let u = (xx as f32 + 0.5 - cxj) / width.max(0.5);
                let mut tone = if u < -0.3 {
                    0
                } else if u < 0.45 {
                    1
                } else {
                    2
                };
                if k > 1 && (xx - c0 + j / 2).rem_euclid(3 * k) == 0 {
                    tone = (tone + 1).min(3); // strands
                }
                cv.set(xx, (y0 + j as f32) as i32, g[tone]);
            }
            last = (cxj, y0 + j as f32);
        }
        let curl: &[(f32, f32)] =
            if k == 1 { &[(1.0, 0.0), (2.0, -1.0)] } else { &[(1.0, 0.0), (2.0, 0.0), (3.0, -1.0), (4.0, -2.0), (4.0, -3.0), (3.0, -4.0)] };
        for &(cx_, cy_) in curl {
            cv.set(last.0.round() as i32 + cx_ as i32, (last.1 + cy_).floor() as i32, g[1]);
        }
        // the handlebar mustache, its tips curling up
        let my = fy + if k == 1 { 2.0 } else { 4.0 };
        let pts: &[(f32, f32)] = if k == 1 {
            &[(1.0, 0.0), (2.0, -1.0)]
        } else {
            &[(1.0, 0.0), (2.0, 0.0), (3.0, 0.0), (4.0, -1.0), (5.0, -1.0), (6.0, -2.0), (6.0, -3.0), (5.0, -4.0)]
        };
        for side in [-1.0f32, 1.0] {
            let o = if side > 0.0 { 0.0 } else { 1.0 };
            for (i, &(dx, dy)) in pts.iter().enumerate() {
                let yy = my + dy + if k > 1 && i < 4 { 1.0 } else { 0.0 } - if i > 5 { (sway * 0.3).round() } else { 0.0 };
                cv.set((x + side * dx - o).floor() as i32, yy.floor() as i32, if i < 4 { g[1] } else { g[0] });
                if k > 1 && i < 3 {
                    cv.set((x + side * dx - o).floor() as i32, (my + dy + 2.0).floor() as i32, g[2]);
                }
            }
        }
        // stroking his beard: his hand runs down it and back
        if let Some(s) = b.stroke {
            let hand = lit(mix(BODY, hex(0x3A5A20), 0.12), md, 0.0);
            let hy = (fy + (if k == 1 { 4.0 } else { 7.0 }) + s * (if k == 1 { 3.0 } else { 7.0 })).round();
            let hx = x + if k == 1 { 0.0 } else { 1.0 };
            for dx in 0..(1 + k) {
                cv.set(hx as i32 + dx, hy as i32, hand);
                if k > 1 {
                    cv.set(hx as i32 + dx, hy as i32 + 1, mix(hand, hex(0x3A5A20), 0.2));
                }
            }
        }
        // the third eye breathes on his brow while he meditates
        if !b.peek {
            let a = 0.35 + 0.25 * (tf * TAU / 4.0).sin() + 0.4 * lift;
            let ey = fy - if k == 1 { 2.0 } else { 4.0 };
            add(cv, x - if k == 1 { 0.0 } else { 0.5 }, ey, hex(0xB8F8FF), a);
            if k > 1 {
                glow(cv, x, ey + 0.5, 3.0, hex(0x8FE8FF), 0.2 * a);
            }
        }
        if md.sweaty && !hot {
            let (sx, syy) = (x + if k == 1 { 5.0 } else { 9.0 }, fy - if k == 1 { 1.0 } else { 2.0 });
            let drop: &[(f32, f32)] = if k == 1 { &[(0.0, 0.0)] } else { &[(0.0, 0.0), (0.0, 1.0), (-1.0, 1.0), (0.0, 2.0), (-1.0, 2.0)] };
            for &(dx, dy2) in drop {
                cv.set((sx + dx) as i32, (syy + dy2) as i32, hex(0x9FD8FF));
            }
        }
        // ---- in front: the near runes and motes
        self.runes(cv, xf, cy, k, md, tf, lift, true);
        self.motes(cv, xf, cy, k, md, tf, lift, true);
    }

    /// The crooked wooden wand, a glowing seed in its curl (his lantern at night).
    fn wand(&self, cv: &mut Canvas, x: f32, y: f32, k: i32, md: Mood, gk: f32) {
        let kf = k as f32;
        let (wood, dark) = (lit(hex(0x8A5A34), md, 0.0), lit(hex(0x5A3820), md, 0.0));
        let (bx, top) = (x - if k == 1 { 8.0 } else { 15.0 }, y - if k == 1 { 13.0 } else { 27.0 });
        for q in 0..=((y - top) as i32) {
            let xx = bx + ((q as f32 / (4.0 * kf)).sin() * 0.6 * kf).round();
            cv.set(xx as i32, (top + q as f32) as i32, wood);
            if k > 1 {
                cv.set(xx as i32 + 1, (top + q as f32) as i32, dark);
            }
        }
        let crook: &[(f32, f32)] =
            if k == 1 { &[(1.0, -1.0), (2.0, -1.0), (2.0, 0.0)] } else { &[(1.0, -1.0), (2.0, -2.0), (3.0, -2.0), (4.0, -1.0), (4.0, 0.0), (3.0, 1.0)] };
        for &(dx, dy) in crook {
            cv.set((bx + dx) as i32, (top + dy) as i32, wood);
        }
        let (sx, sy) = (bx + if k == 1 { 1.5 } else { 2.5 }, top + if k == 1 { 0.5 } else { 0.0 });
        let lamp: f32 = if md.night && !md.hot { 1.7 } else { 1.0 };
        let r = (if k == 1 { 3.0 } else { 6.0 }) * (0.8 + 0.3 * gk) * lamp.min(1.3);
        glow(cv, sx + 0.5, sy + 0.5, r, hex(0xE8FFB0), (0.22 + 0.22 * gk) * lamp);
        let seed = mix(hex(0xC8F08A), hex(0xFFF6B0), 0.5 + 0.5 * gk);
        let n = if k == 1 { 1 } else { 2 };
        for dx in 0..n {
            for dy in 0..n {
                cv.set((sx + dx as f32).floor() as i32, (sy + dy as f32).floor() as i32, seed);
            }
        }
    }

    /// Five runes orbiting slowly on a tilted ring; the near half passes in front of him.
    #[allow(clippy::too_many_arguments)]
    fn runes(&self, cv: &mut Canvas, cx: f32, cy: f32, k: i32, md: Mood, t: f32, lift: f32, front: bool) {
        let kf = k as f32;
        let col = if md.hot { hex(0x3FD8B0) } else { hex(0x9FF0FF) };
        for (i, gl) in GLYPHS.iter().enumerate() {
            let ph = t * (TAU / 14.0) + i as f32 * TAU / 5.0;
            if (ph.sin() > 0.0) != front {
                continue;
            }
            let x = (cx + ph.cos() * (13.0 + 2.0 * lift) * kf).round();
            let y = (cy + ph.sin() * 3.5 * kf - 2.0 * kf - lift * 2.0 * kf).round();
            let a = ((0.35 + 0.35 * lift + 0.2 * (t * 1.7 + i as f32).sin()) * if md.night { 1.3 } else { 1.0 }).min(1.0);
            for &(dx, dy) in gl.iter() {
                if k == 1 && !matches!((dx, dy), (1, 1) | (0, 0) | (2, 2) | (1, 0)) {
                    continue;
                }
                add(cv, x + dx as f32, y + dy as f32, col, a);
            }
            if k > 1 {
                glow(cv, x + 1.5, y + 1.5, 4.0, col, 0.12 * a);
            }
        }
    }

    /// Four pollen motes drifting round him.
    #[allow(clippy::too_many_arguments)]
    fn motes(&self, cv: &mut Canvas, cx: f32, cy: f32, k: i32, md: Mood, t: f32, lift: f32, front: bool) {
        let kf = k as f32;
        let col = if md.hot { hex(0x9FF0D8) } else { hex(0xFFF4C0) };
        for i in 0..4 {
            let fi = i as f32;
            let ph = t * (TAU / (6.0 + fi)) + fi * 1.7;
            if (ph.sin() > 0.0) != front {
                continue;
            }
            let x = (cx + ph.cos() * (8.0 + fi) * kf).round();
            let y = (cy + ph.sin() * 2.5 * kf - (fi - 1.5) * 2.5 * kf - lift * 3.0 * kf).round();
            let tw = 0.55 + 0.45 * (t * 3.0 + fi * 2.0).sin();
            blend(cv, x, y, col, tw);
            if k > 1 {
                for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                    blend(cv, x + dx, y + dy, col, tw * 0.45);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn his_loop_starts_and_ends_at_rest() {
        let b0 = beat(0.0, false);
        assert_eq!(b0, Beat::default());
        // the stroke starts and ends with his hand at rest (no jump)
        assert!(beat(4.0, false).stroke.unwrap() < 0.01);
        assert!(beat(6.499, false).stroke.unwrap() < 0.01);
        assert!(beat(7.4, false).peek);
        assert!(beat(10.0, false).lift > 0.99);
        assert!(beat(11.59, false).lift < 0.01);
        assert_eq!(beat(10.0, true), Beat::default());
        let sg = crate::ui::pine::SwingGeo { ax: [40.0, 45.0], top: [20.0, 20.0], bot: [23.0, 23.0], seat_y: 50.0 };
        assert_eq!(swing_theta(1.0, true, &sg), 0.0);
        // the turning points land on whole pixels
        let (cx, ay, ln) = sg.pivot();
        let peak = (0..4000).map(|i| swing_theta(i as f64 / 1000.0, false, &sg)).fold(0.0f32, f32::max);
        let xp = cx + ln * peak.sin();
        assert!((xp - xp.round()).abs() < 0.02, "peak at {xp}");
        let _ = ay;
    }

    /// Each pose is painted once: drawing many frames keeps one sprite per pose and mood.
    #[test]
    fn poses_are_cached() {
        let mut e = Elder::new();
        let mut cv = Canvas::new(80, 80);
        let sg = crate::ui::pine::SwingGeo { ax: [35.0, 45.0], top: [20.0, 20.0], bot: [23.0, 23.0], seat_y: 50.0 };
        for f in 0..300 {
            let t = f as f64 / 12.0;
            let (x, y) = sg.seat(swing_theta(t, false, &sg));
            e.draw(&mut cv, x, y, 1, Mood::default(), t, &sg, false);
        }
        assert_eq!(e.poses.len(), 2, "meditating and peeking");
        assert!(cv.px.iter().all(|p| p.iter().all(|v| v.is_finite())));
    }
}
