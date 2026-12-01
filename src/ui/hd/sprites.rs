//! HD (beta) characters and props (round 5), ported from `sprites5.py` (plus `fruit_lit` and
//! `dock_lit` from `sprites_hd.py`, `mailbox` and `watering_can` from `hd5.py`).
//!
//! Every character is painted into a small sprite buffer (`Spr`), gets ONE crisp 1-px outline round
//! its whole silhouette (darker on the shadow side, softer on the lit side), and then its face is
//! painted after the outline with `over`. Light comes from the scene's rig in stepped tones: no
//! gradients, no blur. Everything is a pure function of its inputs: no randomness, no clocks.
//!
//! Each prop has a `*_spr` builder (so a scene can bake the sprite once and `blit_at` it) and a
//! drawing function that builds and blits.
use super::px::*;
use std::f32::consts::PI;

// ---------------------------------------------------------------- per-run looks
pub const BODIES: [(&str, Rgb); 5] = [("mint", hx(0xC0DD97)), ("lime", hx(0xD4E87E)), ("sage", hx(0xA6DCB0)), ("pea", hx(0xA2D47C)), ("butter", hx(0xE6E49C))];
pub const PETALS: [Rgb; 5] = [hx(0xF4C0D1), hx(0xFFC9A6), hx(0xFBEEF4), hx(0xD9C4F6), hx(0xFAD77A)];
pub const BOWS: [Rgb; 3] = [hx(0xE0566A), hx(0x5A8FE0), hx(0xF2B640)];
const LEAF_C: Rgb = hx(0x5E9A22);
const TIP_C: Rgb = hx(0x9CCB5C);
const STEM_C: Rgb = hx(0x3B6D11);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    Classic,
    Round,
    Heart,
    Curl,
    Blade,
}
impl Leaf {
    pub const ALL: [Leaf; 5] = [Leaf::Classic, Leaf::Round, Leaf::Heart, Leaf::Curl, Leaf::Blade];
    #[cfg_attr(not(test), allow(dead_code))] // (the variety tests name them)
    pub fn name(self) -> &'static str {
        ["classic", "round", "heart", "curl", "blade"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    None,
    Acorn,
    Bow,
    Freckles,
    Cowlick,
}
impl Extra {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn name(self) -> &'static str {
        ["none", "acorn", "bow", "freckles", "cowlick"][self as usize]
    }
}
/// the concept's table (`none` twice, so most runs wear nothing)
const EXTRAS: [Extra; 6] = [Extra::None, Extra::Acorn, Extra::Bow, Extra::Freckles, Extra::Cowlick, Extra::None];

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub body: Rgb,
    #[cfg_attr(not(test), allow(dead_code))]
    pub body_name: &'static str,
    pub leaf: Leaf,
    pub extra: Extra,
    pub petal: Rgb,
    pub bow: Rgb,
    /// seconds added to every idle loop, so a bed never moves in unison
    pub phase: f64,
    pub size: f32,
}

/// What a stable hash of the run's id picks (same salts as the concept's `look_of`).
pub fn look_of(id: &str) -> Look {
    let b = (hf(id, 1) * 5.0) as usize;
    Look {
        body: BODIES[b].1,
        body_name: BODIES[b].0,
        leaf: Leaf::ALL[(hf(id, 2) * 5.0) as usize],
        extra: EXTRAS[(hf(id, 29) * 6.0) as usize],
        petal: PETALS[(hf(id, 4) * 5.0) as usize],
        bow: BOWS[(hf(id, 5) * 3.0) as usize],
        phase: hf(id, 6) as f64 * 100.0,
        size: 0.96 + 0.08 * hf(id, 7),
    }
}

/// how far out of the soil each running stage stands
const EMERGE: [f32; 5] = [0.5, 0.68, 0.86, 1.0, 1.0];
const STEM_H: [i32; 5] = [3, 5, 7, 10, 13];

// ---------------------------------------------------------------- the sprout
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Run,
    Stall,
    Done,
    Wilt,
}

#[derive(Clone, Copy, Debug)]
pub struct Run<'a> {
    pub id: &'a str,
    /// 0..4
    pub stage: u8,
    pub state: State,
    /// CPU strain 0..3
    pub heat: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feet {
    Stand,
    Sit,
    Dangle,
    Tuck,
    Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Chill,
    Busy,
    Sweaty,
    Fire,
    Sleep,
    X,
    Joy,
    Happy,
    Strain,
    Wow,
    Look,
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// squash -1..1 (positive: wider and shorter)
    pub sq: f32,
    /// arm angles in degrees (left, right); 0 points right, 90 down. None = (140, 40)
    pub arms: Option<(f32, f32)>,
    /// where the eyes look (dx, dy) in px
    pub look: Option<(f32, f32)>,
    pub blink: bool,
    pub feet: Feet,
    /// which foot is lifted for `Feet::Step` (0 or 1)
    pub step: u8,
    /// override the face (None: the state and CPU strain pick it)
    pub face: Option<Face>,
    /// facing, -1.0 or 1.0
    pub dir: f32,
    /// px the top of the body leans sideways
    pub lean: f32,
    /// px the stem leans
    pub bend: f32,
    /// override how far out of the soil it stands (0..1)
    pub emerge: Option<f32>,
    /// a finished run's flower shows while this is above 0
    pub flower_t: f32,
    /// the nightcap worn when stalled: 1 worn; below 1 it lifts off by `(1-cap)*6` px and fades
    /// (a dithered fade, so it stays crisp); 0 gone. For waking up.
    pub cap: f32,
    /// shifts the cap's pompom by up to 1 px (y), so it lags a breath behind the body
    pub cap_lag: f32,
    /// wears the cap though it isn't stalled (waking up: `cap` says how far it's off)
    pub capped: bool,
    /// on fire: how far its head fire (a napper's smouldering pompom) is in, 0..1 in quarters:
    /// the fire's light on it, face and all, and its leaves charred (baked with the pose)
    pub fire: f32,
}
impl Default for Pose {
    fn default() -> Pose {
        Pose {
            sq: 0.0,
            arms: None,
            look: None,
            blink: false,
            feet: Feet::Stand,
            step: 0,
            face: None,
            dir: 1.0,
            lean: 0.0,
            bend: 0.0,
            emerge: None,
            flower_t: 1.0,
            cap: 1.0,
            cap_lag: 0.0,
            capped: false,
            fire: 0.0,
        }
    }
}

/// Where the parts of a drawn sprout are (for the props that go on or round it).
#[derive(Clone, Copy, Debug)]
pub struct Info {
    pub cx: f32,
    pub cy: f32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub rx: f32,
    #[allow(dead_code)]
    pub ry: f32,
    pub top: f32,
    pub head: f32,
    pub stem_top: (f32, f32),
    pub bottom: f32,
}

#[inline]
fn tn(l: &Light, c: Rgb, d: f32) -> Rgb {
    l.tone(c, d, None)
}
#[inline]
fn tk(l: &Light, c: Rgb, d: f32, k: f32) -> Rgb {
    l.tone(c, d, Some(k))
}

struct LeafPaint {
    dk: Rgb,
    lt: Rgb,
    rib: Rgb,
    tip: Rgb,
    key: Rgb,
    backlit: f32,
    lx: f32,
    ly: f32,
}

/// a crisp leaf: every pixel tested in the leaf's own frame; light upper half, darker lower half, a midrib
#[allow(clippy::too_many_arguments)]
fn leaf(s: &mut Spr, lp: &LeafPaint, ox: f32, oy: f32, ang: f32, ln: f32, wd: f32, shape: Leaf) {
    let a = ang.to_radians();
    let (sa, ca) = a.sin_cos();
    let facing = ca * lp.lx + sa * lp.ly;
    let r = ln + wd;
    for yy in (oy - r) as i32 - 1..(oy + r) as i32 + 2 {
        for xx in (ox - r) as i32 - 1..(ox + r) as i32 + 2 {
            let (px, py) = (xx as f32 + 0.5 - ox, yy as f32 + 0.5 - oy);
            let u = px * ca + py * sa;
            let v = -px * sa + py * ca;
            if u < 0.0 || u > ln {
                continue;
            }
            let t = u / ln;
            let hw = match shape {
                Leaf::Round => wd * 0.5 * (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt() * if t > 0.25 { 1.0 } else { 0.7 },
                Leaf::Heart => wd * 0.5 * (PI * t).sin().powf(0.55) * (1.2 - 0.4 * t),
                Leaf::Blade => wd * 0.5 * (1.0 - t).max(0.0).powf(0.7) * (t * 4.0 + 0.3).min(1.0),
                _ => wd * 0.5 * (PI * t).sin().powf(0.8),
            };
            if v.abs() > hw {
                continue;
            }
            let up = v * ca < 0.0;
            let mut c = if up { lp.lt } else { lp.dk };
            if v.abs() < 0.5 && t < 0.75 && wd > 3.0 {
                c = lp.rib;
            }
            if facing > 0.3 && t > 0.55 && lp.backlit > 0.3 {
                c = mix(c, mix(lp.tip, lp.key, 0.5), 0.4 * facing * lp.backlit);
            }
            s.p(xx as f32, yy as f32, c);
        }
    }
}

const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
/// A part painted over `under` (its pixels `keys`) faded to `k` by ordered dither, after the
/// outline: where a pixel goes, what was under it returns, or nothing (outside the rest's ring).
fn dissolve(s: &mut Spr, under: &FxMap<(i32, i32), Rgb>, keys: &[(i32, i32)], k: f32) {
    let near = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let mut ring: FxMap<(i32, i32), ()> = FxMap::default();
    for &(x, y) in under.keys() {
        for (dx, dy) in near {
            ring.insert((x + dx, y + dy), ());
        }
    }
    let mut region: FxMap<(i32, i32), ()> = FxMap::default();
    for &(x, y) in keys {
        region.insert((x, y), ());
        for (dx, dy) in near {
            region.insert((x + dx, y + dy), ());
        }
    }
    let mut region: Vec<(i32, i32)> = region.into_keys().collect();
    region.sort_unstable();
    for (x, y) in region {
        if dither_keep(x, y, k) {
            continue;
        }
        if let Some(&c) = under.get(&(x, y)) {
            s.px.insert((x, y), c);
        } else if !ring.contains_key(&(x, y)) {
            s.px.remove(&(x, y));
            s.solid.remove(&(x, y));
        }
    }
}

/// ordered-dither fade: a pixel is kept while its threshold is below `a` (a >= 1 keeps all)
#[inline]
fn dither_keep(x: i32, y: i32, a: f32) -> bool {
    a >= 1.0 || (BAYER[(((y & 3) << 2) | (x & 3)) as usize] as f32 + 0.5) / 16.0 < a
}

/// Build the finished sprout sprite (outline and face included) without drawing it. Returns the
/// sprite, where its parts are, and the row below which it is cut off (rows below the soil while
/// it is still coming out of it).
pub fn sprout_spr(l: &Light, x: f32, gy: f32, run: &Run, pose: &Pose, ground: Option<Rgb>) -> (Spr, Info, Option<i32>) {
    let m = &l.m;
    let lk = look_of(run.id);
    let stage = (run.stage as usize).min(4);
    let heat = (run.heat as usize).min(3);
    let (done, stall, wilt) = (run.state == State::Done, run.state == State::Stall, run.state == State::Wilt);
    let running = run.state == State::Run;
    // (a napping run sits out to its arms at least, so its sleeping face shows under the cap;
    // its stage still reads in its stem and leaves)
    let emerge = pose.emerge.unwrap_or(if done || wilt {
        1.0
    } else if stall {
        EMERGE[stage].max(0.86)
    } else {
        EMERGE[stage]
    });
    let sz = lk.size;
    let rx = 10.0 * sz * (1.0 + 0.1 * pose.sq);
    let ry = 8.6 * sz * (1.0 - 0.13 * pose.sq);
    let foot = 2.0;
    let full_h = 2.0 * ry + foot;
    let bottom = gy + (1.0 - emerge) * (full_h + 1.0);
    let cx = x;
    let mut cy = bottom - foot - ry;
    if matches!(pose.feet, Feet::Sit | Feet::Dangle | Feet::Tuck) {
        cy = gy - ry + 1.0; // sitting: the body rests on the surface
    }
    let (lx, ly, lz) = l.l3(cx, cy, 0.95);
    let mut base = lk.body;
    if running && heat >= 2 {
        base = mix(base, hx(0xF2B48A), 0.18 * (heat as f32 - 1.0)); // flushed with strain
    }
    if wilt {
        base = mix(base, hx(0x9a9478), 0.62);
    }
    if stall {
        base = mix(base, hx(0xB8C8D8), 0.18);
    }
    let [sh, md, lt, hi] = l.ramp4(base);
    let mut s = Spr::new();
    let clip_y = if emerge < 1.0 { Some(gy.floor() as i32) } else { None };

    // feet / legs
    let fc = tn(l, mix(base, hx(0x3e6a22), 0.55), 0.4);
    let fcl = tn(l, mix(base, hx(0x3e6a22), 0.4), 0.8);
    let d = pose.dir;
    match pose.feet {
        Feet::Stand | Feet::Step => {
            for (i, fx) in [-5.0f32, 4.0].into_iter().enumerate() {
                let lift = if pose.feet == Feet::Step && i == pose.step as usize { 1.0 } else { 0.0 };
                for dx in -1..3 {
                    for dy in 0..2 {
                        if dy == 1 && (dx == -1 || dx == 2) {
                            continue;
                        }
                        s.p(cx + fx + dx as f32, bottom - 2.0 + dy as f32 - lift, if dy == 0 { fcl } else { fc });
                    }
                }
            }
        }
        Feet::Sit => {
            for fx in [2, 6] {
                for dx in 0..3 {
                    s.p(cx + d * (fx + dx) as f32, cy + ry - 1.0, fc);
                    s.p(cx + d * (fx + dx) as f32, cy + ry - 2.0, fcl);
                }
            }
        }
        Feet::Dangle => {
            for fx in [-4.0f32, 3.0] {
                for dy in 1..4 {
                    s.p(cx + fx, cy + ry + dy as f32 - 1.0, fc);
                    s.p(cx + fx + 1.0, cy + ry + dy as f32 - 1.0, if dy < 3 { fcl } else { fc });
                }
                s.p(cx + fx + 2.0, cy + ry + 2.0, fc);
            }
        }
        Feet::Tuck => {}
    }

    // arms (nubs): drawn before the body so the body overlaps their roots
    let arms = pose.arms.unwrap_or((140.0, 40.0));
    if emerge >= 0.85 {
        for (side, ang) in [(-1.0f32, arms.0), (1.0, arms.1)] {
            let (sn, cs) = ang.to_radians().sin_cos();
            let (sx0, sy0) = (cx + side * (rx - 1.5), cy + 2.0);
            for k in 0..5 {
                let (ax, ay) = (sx0 + cs * k as f32 * 0.85, sy0 + sn * k as f32 * 0.85);
                for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    s.p(ax + ox as f32 - 0.5, ay + oy as f32 - 0.5, if oy == 1 { md } else { lt });
                }
            }
        }
    }

    // body: a seedling bulb (slightly onion-tipped), lit in stepped tones
    let tl = pose.lean;
    for yy in (cy - ry - 2.0) as i32..(cy + ry + 2.0) as i32 {
        let dyn_ = (yy as f32 + 0.5 - cy) / ry;
        if dyn_.abs() > 1.0 {
            continue;
        }
        let p_ = if dyn_ < 0.0 { 2.0 } else { 2.5 };
        let hw = rx * (1.0 - dyn_.abs().powf(p_)).powf(1.0 / p_);
        let shift = if tl != 0.0 { tl * cl(-dyn_) } else { 0.0 };
        for xx in (cx - rx - 2.0) as i32..(cx + rx + 3.0) as i32 {
            let dxn = (xx as f32 + 0.5 - cx - shift) / hw.max(0.01);
            if dxn.abs() > 1.0 {
                continue;
            }
            let (nxn, nyn) = (dxn * hw / rx, dyn_);
            let nz = (1.0 - nxn * nxn - nyn * nyn * 0.85).max(0.0).sqrt();
            let diff = nxn * lx + nyn * ly + nz * lz;
            let mut c = if diff < 0.18 {
                sh
            } else if diff < 0.6 {
                md
            } else {
                lt
            };
            if dyn_ > 0.62 && diff < 0.62 {
                // bounce from the ground on the underside
                if let Some(g) = ground {
                    c = mix(c, g, 0.25);
                }
            }
            s.p(xx as f32, yy as f32, c);
        }
    }
    let tipx = cx + tl;
    for dx in -1..=1 {
        // the onion tip where the stem leaves
        s.p(tipx + dx as f32, cy - ry - 0.5, md);
    }
    // highlight: a crisp 3-px cluster toward the light
    let (hxp, hyp) = (cx + lx * rx * 0.42 + tl * 0.5, cy - ry * 0.45 + ly * 1.5);
    for (ox, oy) in [(0, 0), (1, 0), (0, 1)] {
        s.p(hxp + ox as f32, hyp + oy as f32, hi);
    }
    // rim of key light on the sun side
    let rimc = mix(lt, mix(m.key, WHITE, 0.45), if !m.night() { 0.55 } else { 0.3 });
    let side = if lx > 0.0 { 1 } else { -1 };
    let keys: Vec<(i32, i32)> = s.solid.keys().copied().collect();
    for (xx, yy) in keys {
        let dyc = yy as f32 - cy;
        if !s.has(xx + side, yy)
            && dyc.abs() < ry * 0.75
            && dyc * ly >= -2.0
            && let Some(c) = s.at(xx, yy)
            && (c == lt || c == md)
        {
            s.p(xx as f32, yy as f32, rimc);
        }
    }

    // ---- stem, leaves, flower or bud
    let top_y = cy - ry - 1.0;
    let sth = STEM_H[stage] + if done { 2 } else { 0 };
    let mut bend = pose.bend;
    if wilt {
        bend = -4.0 * d;
    }
    let stem_dk = tn(l, if !wilt { STEM_C } else { hx(0x7a6a40) }, 0.5);
    let stem_lt = tn(l, if !wilt { mix(STEM_C, TIP_C, 0.45) } else { hx(0x9a8a58) }, 0.95);
    let mut pts: Vec<(f32, f32)> = Vec::with_capacity(sth as usize);
    for k in 0..sth {
        let u = k as f32 / (sth - 1).max(1) as f32;
        let sx = tipx + bend * u * u;
        let sy = top_y - k as f32 + if wilt { bend.abs() * 0.35 * u * u } else { 0.0 };
        pts.push((sx, sy));
        s.p(sx, sy, stem_dk);
        s.p(sx + 1.0, sy, stem_lt);
    }
    let (ex_, ey_) = pts.last().copied().unwrap_or((tipx, top_y));
    let mut leaf_c = if !wilt { LEAF_C } else { hx(0x8a7038) };
    let mut tip_c = if !wilt { TIP_C } else { hx(0xb09050) };
    if running && heat == 2 {
        leaf_c = mix(leaf_c, hx(0x8a8a30), 0.3);
        tip_c = mix(tip_c, hx(0xc8c060), 0.25);
    }
    let sty = lk.leaf;
    let droop = if wilt {
        50.0
    } else if stall {
        12.0
    } else {
        0.0
    };
    let lp = LeafPaint {
        dk: tk(l, leaf_c, 0.5, 0.55),
        lt: tk(l, mix(leaf_c, tip_c, 0.65), 1.0, 0.55),
        rib: tn(l, mix(leaf_c, STEM_C, 0.5), 0.55),
        tip: tip_c,
        key: m.key,
        backlit: m.backlit,
        lx,
        ly,
    };
    let pair = |s: &mut Spr, ox: f32, oy: f32, ln: f32, wd: f32, spread: f32, small: bool| {
        let shp = if sty == Leaf::Curl && small { Leaf::Classic } else { sty };
        let (mut a1, mut a2) = (-180.0 + spread + droop, -spread - droop);
        if sty == Leaf::Blade {
            (a1, a2) = (-120.0 + droop, -60.0 - droop);
        }
        if sty == Leaf::Heart {
            (a1, a2) = (-150.0 + droop, -30.0 - droop);
        }
        if sty == Leaf::Curl && !small {
            leaf(s, &lp, ox, oy, a1, ln, wd, Leaf::Classic);
            // a curly tendril on the other side
            let tc = tn(l, tip_c, 0.85);
            for (qx, qy) in [(1, 0), (2, -1), (3, -2), (4, -3), (4, -4), (3, -5), (2, -5), (1, -4), (2, -3)] {
                s.p(ox + 1.0 + qx as f32, oy + qy as f32, tc);
            }
            return;
        }
        leaf(s, &lp, ox, oy, a1, ln, wd, shp);
        leaf(s, &lp, ox + 1.5, oy, a2, ln, wd, shp);
    };
    let (ln0, wd0) = match sty {
        Leaf::Round => (5.5, 5.0),
        Leaf::Heart => (6.0, 5.0),
        Leaf::Blade => (8.5, 3.2),
        _ => (7.5, 4.2),
    };
    let sc = if !done { [0.55, 0.72, 0.86, 1.0, 1.0][stage] } else { 1.0 };
    let flower = done && pose.flower_t > 0.0;
    if flower {
        pair(&mut s, ex_, ey_ + 3.0, ln0 * 0.85, wd0 * 0.9, 25.0, false);
    } else {
        pair(&mut s, ex_, ey_ + 1.0, ln0 * sc, wd0 * sc, 25.0, false);
    }
    if (stage >= 3 || done) && sth > 6 {
        let (mx, my) = pts[pts.len() / 2];
        pair(&mut s, mx, my + 1.0, ln0 * 0.6, wd0 * 0.6, 15.0, true);
    }
    if flower {
        let pc = lk.petal;
        let (p_dk, p_lt) = (tn(l, mix(pc, hx(0xc06080), 0.25), 0.55), tn(l, pc, 1.0));
        let (fx, fy) = (ex_ + 0.5, ey_ - 3.5);
        let cen = tk(l, CENTER, 1.0, 0.7);
        let cend = tk(l, hx(0xd08a2a), 0.6, 0.7);
        for yy in (fy - 6.0) as i32..(fy + 6.0) as i32 {
            for xx in (fx - 6.0) as i32..(fx + 6.0) as i32 {
                let (ddx, ddy) = (xx as f32 + 0.5 - fx, yy as f32 + 0.5 - fy);
                let dd = ddx.hypot(ddy * 1.08);
                let th = ddy.atan2(ddx) + std::f32::consts::FRAC_PI_2 + 0.3;
                let lobe = (th * 2.5).cos().abs();
                if dd > 4.6 * (0.62 + 0.38 * lobe) {
                    continue;
                }
                let c = if dd < 1.5 {
                    if ddx + ddy < 0.5 { cen } else { cend }
                } else if lobe < 0.3 && dd > 1.6 {
                    p_dk
                } else if ddx * lx + ddy * ly > -1.2 {
                    p_lt
                } else {
                    p_dk
                };
                s.p(xx as f32, yy as f32, c);
            }
        }
    } else if stage == 4 && !wilt {
        // a closed bud: almost there
        let bud = if !stall { mix(lk.petal, TIP_C, 0.45) } else { mix(TIP_C, hx(0x9fd8f0), 0.4) };
        for oy in -4..0 {
            let w = if oy == -4 || oy == -1 { 1 } else { 2 };
            for ox in -w + 1..=w {
                s.p(ex_ + ox as f32, ey_ + oy as f32, tn(l, bud, if ox > 0 { 0.9 } else { 0.5 }));
            }
        }
        s.p(ex_ + 1.0, ey_ - 4.0, tn(l, lk.petal, 1.0));
    }

    // ---- accessories (silhouette)
    let cap_amt = cl(pose.cap);
    let cap_drawn = (stall || pose.capped) && cap_amt > 0.0;
    // its hat or bow (if it has one) crossfades with the cap: gone while it naps
    let extra_k = if stall || pose.capped { 1.0 - cap_amt } else { 1.0 };
    let extra = lk.extra;
    let mut cap_keys: Vec<(i32, i32)> = Vec::new();
    let mut body_px: Option<FxMap<(i32, i32), Rgb>> = None;
    if cap_drawn {
        // a nightcap, worn to one side: a striped cone whose tip flops over, with a pompom
        let lift = (1.0 - cap_amt) * 6.0;
        if cap_amt < 1.0 {
            body_px = Some(s.px.clone());
        }
        let capp = |s: &mut Spr, keys: &mut Vec<(i32, i32)>, x: f32, y: f32, c: Rgb| {
            s.p(x, y - lift, c);
            if cap_amt < 1.0 {
                keys.push((rnd(x), rnd(y - lift)));
            }
        };
        let capc = [hx(0x6a7ed8), hx(0xeef0fa)];
        let mut path = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 17];
        for (i, pt) in path.iter_mut().enumerate() {
            let u = i as f32 / 16.0;
            let (px, py) = if u < 0.45 {
                let q = u / 0.45;
                (cx - 3.0 - 1.5 * q, cy - ry - 1.0 - 5.0 * q)
            } else {
                let q = (u - 0.45) / 0.55;
                (cx - 4.5 - 6.5 * (q * 1.4).sin(), cy - ry - 6.0 + 7.0 * q * q)
            };
            *pt = (px, py, 5.2 * (1.0 - u) + 0.8, u);
        }
        for &(px, py, hw, u) in &path {
            let band = ((u * 6.0) as i32 % 2) as usize;
            for k in -(hw as i32)..=(hw as i32) {
                let c = tn(l, capc[band], if k < 0 { 0.95 } else { 0.6 });
                capp(&mut s, &mut cap_keys, px + k as f32, py, c);
                capp(&mut s, &mut cap_keys, px + k as f32, py + 0.5, c);
            }
        }
        for k in -6..5 {
            // fluffy brim
            let hxn = (cx - 3.0 + k as f32 - cx) / rx;
            let yb = cy - ry * (1.0 - hxn * hxn).max(0.0).sqrt() - 0.5;
            capp(&mut s, &mut cap_keys, cx - 3.0 + k as f32, yb, tn(l, WHITE, 0.95));
            capp(&mut s, &mut cap_keys, cx - 3.0 + k as f32, yb - 1.0, tn(l, WHITE, if k > 1 { 0.7 } else { 0.95 }));
        }
        let (pxe, pye) = (path[16].0, path[16].1 + pose.cap_lag.clamp(-1.0, 1.0));
        for (ox, oy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
            capp(&mut s, &mut cap_keys, pxe + ox as f32 - 0.5, pye + oy as f32 + 1.5, tn(l, WHITE, if oy < 1 { 0.95 } else { 0.65 }));
        }
    }
    let mut extra_keys: Vec<(i32, i32)> = Vec::new();
    let mut under_extra: Option<FxMap<(i32, i32), Rgb>> = None;
    if extra_k > 0.0 {
        if extra_k < 1.0 {
            under_extra = Some(s.px.clone());
        }
        match extra {
            Extra::Acorn => {
                let (cap, capd) = (tn(l, hx(0xa8743c), 0.95), tn(l, hx(0x7a4e26), 0.45));
                for j in 0..4 {
                    let w = [4.5f32, 6.5, 7.5, 7.0][j];
                    for i in (-w) as i32..=w as i32 {
                        let mut c = if (i + j as i32).rem_euclid(3) != 0 { cap } else { capd };
                        if j == 3 {
                            c = capd;
                        }
                        s.p(tipx + i as f32, cy - ry - 2.0 + j as f32, c);
                    }
                }
                s.p(tipx - 1.0, cy - ry - 3.0, cap);
            }
            Extra::Bow => {
                let bc = lk.bow;
                let (b1, b2) = (tn(l, bc, 0.95), tn(l, bc, 0.45));
                let (bx, by) = (cx + 6.0 * d, cy - ry + 2.0);
                for (ox, oy, c) in [
                    (-3, -1, b1),
                    (-2, -1, b1),
                    (-3, 0, b2),
                    (-2, 0, b1),
                    (-3, 1, b2),
                    (-1, 0, b2),
                    (1, -1, b1),
                    (2, -1, b1),
                    (2, 0, b1),
                    (1, 0, b2),
                    (2, 1, b2),
                    (0, 0, b1),
                ] {
                    s.p(bx + ox as f32, by + oy as f32, c);
                }
            }
            Extra::Cowlick => {
                let (cc, cd) = (tn(l, TIP_C, 0.95), tn(l, LEAF_C, 0.5));
                for (ox, oy) in [(-3, 0), (-4, -1), (-5, -2), (-5, -3), (-4, -4), (-3, -4), (-2, -3), (-3, -2)] {
                    s.p(tipx + ox as f32 * d, cy - ry + oy as f32 + 0.5, if oy > -3 { cc } else { cd });
                }
            }
            _ => {}
        }
        if let Some(under) = &under_extra {
            extra_keys = s.px.iter().filter(|(k, c)| under.get(k) != Some(c)).map(|(k, _)| *k).collect();
        }
    }

    // ---- the single crisp outline, then the face on top
    s.outline_std(lx, ly);
    // a cap going on or coming off fades by ordered dither, after the one outline was drawn round
    // everything (so the ring dissolves with it); where it lifts off the head the head's own
    // pixels return; a hat or bow fades the other way
    if let Some(body) = &body_px {
        dissolve(&mut s, body, &cap_keys, cap_amt);
    }
    if let Some(under) = &under_extra {
        dissolve(&mut s, under, &extra_keys, extra_k);
    }

    let fx0 = cx + tl * 0.3 + pose.look.map_or(0.0, |v| v.0);
    let fyo = pose.look.map_or(0.0, |v| v.1);
    let ey = rnd(cy - 2.5 + fyo);
    let catch = mix(WHITE, m.sky[3], 0.2);
    let e = mix(EYE, m.amb, 0.1);
    let face = pose.face.unwrap_or(if done {
        Face::Joy
    } else if stall {
        Face::Sleep
    } else if wilt {
        Face::X
    } else {
        [Face::Chill, Face::Busy, Face::Sweaty, Face::Fire][heat]
    });
    let (el, er) = (rnd(fx0 - 6.0), rnd(fx0 + 2.0));
    let mo = rnd(fx0) - 2; // mouth origin
    let my = ey + 6;
    let ec = [('E', e)];
    if pose.blink && matches!(face, Face::Busy | Face::Fire | Face::Look) {
        for x0 in [el, er] {
            s.pat(x0, ey + 3, &["EEEE"], &ec, true);
        }
    } else if matches!(face, Face::Busy | Face::Look) {
        for x0 in [el, er] {
            s.pat(x0, ey, &[".EE.", "EwEE", "EwEE", "EEcE", ".EE."], &[('E', e), ('w', catch), ('c', mix(catch, e, 0.45))], true);
        }
    }
    let squeeze = |s: &mut Spr| {
        s.pat(el, ey + 1, &["EE..", "..EE", "EE.."], &ec, true);
        s.pat(er, ey + 1, &["..EE", "EE..", "..EE"], &ec, true);
    };
    match face {
        Face::Busy => s.pat(mo, my, &["E.E.E", ".E.E."], &ec, true),
        Face::Look => s.pat(mo + 1, my, &["E..E", ".EE."], &ec, true),
        Face::Chill => {
            let (g, gl) = (hx(0x16141e), mix(WHITE, m.key, 0.3));
            s.pat(el - 1, ey + 1, &["GGGGGGGGGGGGG", "GgGGG...GgGGG", "GGgGG...GGgGG", ".GGG.....GGG."], &[('G', g), ('g', gl)], true);
            s.pat(mo + 1, my, &["....E", ".EEE."], &ec, true);
        }
        Face::Sweaty => {
            squeeze(&mut s);
            s.pat(mo, my, &[".E.E.", "E.E.E"], &ec, true);
        }
        Face::Fire => {
            for x0 in [el, er] {
                s.pat(x0, ey, &[".OO.", "OWWO", "OWEO", "OWWO", ".OO."], &[('O', e), ('W', WHITE), ('E', e)], true);
            }
            s.pat(mo + 1, my, &[".EE.", "ERRE", "ERRE", ".EE."], &[('E', e), ('R', hx(0xb0303a))], true);
        }
        Face::Sleep => {
            for x0 in [el, er] {
                s.pat(x0, ey + 2, &["E..E", ".EE."], &ec, true);
            }
            s.pat(mo + 2, my, &["EE"], &ec, true);
        }
        Face::X => {
            for x0 in [el, er] {
                s.pat(x0, ey + 1, &["E..E", ".EE.", ".EE.", "E..E"], &ec, true);
            }
            s.pat(mo, my + 1, &[".EEE.", "E...E"], &ec, true);
        }
        Face::Joy | Face::Happy => {
            for x0 in [el, er] {
                s.pat(x0, ey + 1, &[".EE.", "E..E", "E..E"], &ec, true);
            }
            if face == Face::Joy {
                s.pat(mo, my - 1, &["EEEEE", "ERRRE", ".EEE."], &[('E', e), ('R', hx(0xe0707e))], true);
            } else {
                s.pat(mo, my - 1, &["E...E", ".EEE."], &ec, true);
            }
        }
        Face::Strain => {
            // holding up a friend: squeezed eyes, flat brave mouth
            squeeze(&mut s);
            s.pat(mo, my, &["EEEEE"], &ec, true);
        }
        Face::Wow => {
            // looking up at the dragon
            for x0 in [el, er] {
                s.pat(x0, ey - 1, &[".EE.", "EwwE", "EwEE", "EEEE", ".EE."], &[('E', e), ('w', catch)], true);
            }
            s.pat(mo + 1, my, &[".EE.", "ERRE", ".EE."], &[('E', e), ('R', hx(0xe0707e))], true);
        }
    }
    // blush, freckles
    let bl = mix(BLUSH, m.key, 0.1);
    let ba = if !matches!(face, Face::Joy | Face::Wow | Face::Sweaty | Face::Fire) { 0.55 } else { 0.85 };
    for bx in [rnd(fx0 - 9.0), rnd(fx0 + 6.0)] {
        for (ox, oy) in [(0, 0), (1, 0), (2, 0), (1, 1)] {
            let k = (bx + ox, ey + 5 + oy);
            if let Some(c) = s.at(k.0, k.1) {
                s.over(k.0 as f32, k.1 as f32, mix(c, bl, ba));
            }
        }
    }
    if extra == Extra::Freckles && !stall {
        let fr = tk(l, mix(base, hx(0x8a4a22), 0.75), 0.6, 0.7);
        for (ox, oy) in [(-9, 3), (-7, 3), (-8, 4), (7, 3), (9, 3), (8, 4)] {
            s.over((rnd(fx0) + ox) as f32, (ey + oy) as f32, fr);
        }
    }
    if pose.fire > 0.0 && (running || stall) {
        // the head fire's light: from its stem top (its leaves char), or a napper's pompom
        if stall {
            super::fire::fire_light(&mut s, cx, cy, (cx - 11.0).round(), (cy - ry + 1.0).round() - 2.0, 9.0, 0.8 * pose.fire, None);
        } else {
            super::fire::fire_light(&mut s, cx, cy, ex_.round(), ey_.round() - 1.0, rx * 2.2, pose.fire, Some(cy - ry - 1.5));
        }
    }
    let info = Info { cx, cy, rx, ry, top: top_y - sth as f32, head: cy - ry, stem_top: (ex_, ey_), bottom };
    (s, info, clip_y)
}

/// Build and draw a sprout. `clip` cuts rows below it (None: below the soil line while it emerges).
#[allow(clippy::too_many_arguments)]
#[cfg_attr(not(test), allow(dead_code))] // (the scene bakes or draws its own)
pub fn sprout<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, gy: f32, run: &Run, pose: &Pose, clip: Option<i32>, ground: Option<Rgb>) -> Info {
    let (s, info, own) = sprout_spr(l, x, gy, run, pose, ground);
    s.blit(cv, clip.or(own), 1.0);
    info
}

/// a crisp two-step shadow ellipse under a character (`w` the half-width, `k` its strength)
pub fn contact_shadow<P: Paint + ?Sized>(cv: &mut P, l: &Light, cx: f32, gy: f32, w: i32, k: f32) {
    let dk = mix(l.m.amb, BLACK, 0.55);
    for xx in -w - 1..w + 2 {
        let u = xx as f32 / (w as f32 + 0.5);
        if u.abs() <= 1.0 {
            for (yy, a) in [(0, 0.42f32), (1, 0.22)] {
                if u.abs() < 0.8 || yy == 0 {
                    cv.pa(cx + xx as f32, gy + yy as f32, dk, a * k * if u.abs() > 0.8 { 0.7 } else { 1.0 });
                }
            }
        }
    }
}

/// a little lip of turned soil where a sprout comes out of the bed
pub fn soil_rim<P: Paint + ?Sized>(cv: &mut P, l: &Light, cx: f32, gy: f32, w: i32) {
    let (c1, c2) = (l.sh(hx(0x6a4a30), 0.9), l.sh(hx(0x3a2a1c), 0.5));
    for i in -w..=w {
        let h = 1 + if i.abs() as f32 > w as f32 * 0.55 && hs(i as f32, cx) < 0.6 { 1 } else { 0 };
        for k in 0..h {
            cv.p(cx + i as f32, gy - k as f32, if k == h - 1 { c1 } else { c2 });
        }
    }
}

// ---------------------------------------------------------------- props and effects
/// a sweat drop (fades with `alpha`)
pub fn sweat<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, y: f32, alpha: f32) {
    let mut s = Spr::new();
    for (ox, oy, c) in [
        (0, 0, hx(0xbfe8ff)),
        (0, 1, hx(0x9fd8f0)),
        (-1, 1, hx(0x9fd8f0)),
        (1, 1, hx(0x7cc0e8)),
        (0, 2, hx(0x7cc0e8)),
        (-1, 2, hx(0x9fd8f0)),
        (1, 2, hx(0x6ab0e0)),
    ] {
        s.p(x + ox as f32, y + oy as f32, c);
    }
    let (lx, ly) = l.dir2(x, y);
    s.outline(lx, ly, hx(0x1a3a5a), 0.55, 0.35);
    s.over(x - 1.0, y + 1.0, WHITE);
    s.blit(cv, None, alpha);
}

const ZG: [&str; 5] = ["EEE", "..E", ".E.", "E..", "EEE"];
const ZG_SMALL: [&str; 3] = ["EE", ".E", "EE"];

/// a z drifting up from a napping head (fades with `a`)
pub fn zz<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, y: f32, a: f32, small: bool) {
    let c = mix(hx(0xe8ecff), l.m.key, 0.15);
    let sh = mix(l.m.amb, BLACK, 0.5);
    let rows: &[&str] = if small { &ZG_SMALL } else { &ZG };
    for (j, r) in rows.iter().enumerate() {
        for (i, ch) in r.chars().enumerate() {
            if ch == 'E' {
                cv.pa(x + i as f32, y + j as f32, c, a);
                cv.pa(x + i as f32 + 1.0, y + j as f32 + 1.0, sh, a * 0.5);
            }
        }
    }
}

/// leaf flames: heights are sums of slow sines, quantized to 0.25 s poses (no frame-to-frame
/// randomness). (The character sheets' fire; the scene's head fires are `fire::flame_spr`.)
#[cfg(test)]
pub fn flames<P: Paint + ?Sized>(cv: &mut P, t: f64, x: f32, y: f32, w: i32) {
    let tq = ((t / 0.25).floor() * 0.25) as f32;
    let cols = [hx(0xb0201a), RED, ORG, YEL, hx(0xfff2b0)];
    let wf = w as f32;
    for i in (-w).div_euclid(2)..w.div_euclid(2) + 1 {
        let h = 3.0 + 2.5 * (0.5 + 0.5 * (tq * 3.1 + i as f32 * 1.7).sin()) * (1.0 - i.abs() as f32 / (wf / 2.0 + 1.0));
        for k in 0..=(h as i32) {
            let f = k as f32 / h.max(1.0);
            let c = if (i.abs() as f32) < wf / 2.0 - 1.0 { cols[(((1.0 - f) * 4.4) as usize).min(4)] } else { cols[(((1.0 - f) * 2.4) as usize).min(2)] };
            cv.p(x + i as f32, y - k as f32, c);
        }
    }
}

/// a little headlamp for working through the night: a warm cone (colour only) and a bright lens
pub fn headlamp<P: Paint + ?Sized>(cv: &mut P, _l: &Light, x: f32, y: f32, d: f32) {
    let lamp = hx(0xfff0b0);
    for k in 2..26i32 {
        for j in (-k).div_euclid(3)..k / 3 + 1 {
            cv.add(x + d * k as f32, y + k as f32 * 0.45 + j as f32, lamp, 0.16 * (1.0 - k as f32 / 26.0));
        }
    }
    for (ox, oy, c) in [(0, 0, hx(0x2a2a30)), (1, 0, lamp), (1, -1, WHITE), (0, -1, hx(0x2a2a30)), (-1, 0, hx(0x2a2a30))] {
        cv.p(x + ox as f32 * d, y + oy as f32, c);
    }
}

/// The cloud sprite of a raincloud grown to `s` (1 = full size), standing on the row `y + 1`.
fn raincloud_spr(l: &Light, x: f32, y: f32, s: f32) -> Spr {
    let mut sp = Spr::new();
    let (dk, md, lt) = (hx(0x7a7f94), hx(0x9aa0b4), hx(0xc4c8d6));
    for (bx0, by0, r0) in [(0.0f32, 0.0f32, 3.2f32), (4.0, -1.5, 3.8), (8.0, 0.0, 3.0)] {
        // grown about the middle of the base line
        let (bx, by, r) = (4.0 + (bx0 - 4.0) * s, 1.0 + (by0 - 1.0) * s, r0 * s);
        for yy in (by - r - 1.0) as i32..(by + r + 1.0) as i32 {
            for xx in (bx - r - 1.0) as i32..(bx + r + 2.0) as i32 {
                let (fx, fy) = (xx as f32, yy as f32);
                if (fx - bx).powi(2) + (fy - by).powi(2) <= r * r && fy <= 1.5 {
                    sp.p(
                        x + fx,
                        y + fy,
                        if fy < by - r * 0.3 {
                            lt
                        } else if fy < 1.0 {
                            md
                        } else {
                            dk
                        },
                    );
                }
            }
        }
    }
    for xx in rnd(4.0 - 6.0 * s)..=rnd(4.0 + 6.0 * s) {
        sp.p(x + xx as f32, y + 1.0, dk);
    }
    let (lx, ly) = l.dir2(x, y);
    sp.outline(lx, ly, hx(0x2a2e40), 0.55, 0.35);
    sp
}

/// A tiny personal raincloud sulks over a crashed run. `gather` 0..1 grows the cloud in from a
/// small puff (give it 1 s); `rain` 0..1 fades the drops in. Drops fall 10 px/s and always start
/// inside the cloud.
pub fn raincloud<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, y: f32, t: f64, gather: f32, rain: f32) {
    if gather <= 0.0 {
        return;
    }
    let s = if gather >= 1.0 { 1.0 } else { 0.3 + 0.7 * ease(gather) };
    let sp = raincloud_spr(l, x, y, s);
    for i in 0..3 {
        let ph = ((t * 10.0 + i as f64 * 4.3).rem_euclid(14.0)) as f32;
        let dx = 4.0 + (1.0 + i as f32 * 3.0 - 4.0) * s;
        cv.pa(x + dx, y + 1.0 + ph, hx(0x8ac4ec), rain);
        cv.pa(x + dx, y + 2.0 + ph, hx(0x6aa8dc), rain);
    }
    sp.blit(cv, None, if gather >= 1.0 { 1.0 } else { cl(gather * 5.0) });
}

/// A small puddle forming under a crashed run (`k` 0..1): crisp pixels, a lit rim on the top row,
/// a darker lower row, one glint. It widens as it forms; `gy` is the surface under the feet.
pub fn puddle<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, gy: f32, k: f32) {
    if k <= 0.0 {
        return;
    }
    let m = &l.m;
    let hw = rnd(1.0 + 12.0 * ease(k));
    let a = cl(k * 5.0);
    let water = mix(mix(m.sky[3], hx(0x6aa8dc), 0.6), l.sh(hx(0x4a7aa8), 0.6), 0.5);
    let deep = mix(water, hx(0x2a3a5a), 0.35);
    let rim = mix(water, WHITE, 0.45);
    let x0 = rnd(x);
    let y0 = rnd(gy) + 1;
    // rows: a wide thin top, a body row, a narrower foot
    for (row, w) in [(0, hw), (1, hw - 1), (2, (hw - 3).max(0))] {
        if w <= 0 && row > 0 {
            continue;
        }
        for dx in -w..=w {
            let c = match row {
                0 => rim,
                1 => water,
                _ => deep,
            };
            cv.pa((x0 + dx) as f32, (y0 + row) as f32, c, a);
        }
    }
    if hw >= 4 {
        cv.pa((x0 - hw / 2) as f32, (y0 + 1) as f32, WHITE, a * 0.8);
    }
}

/// The marker of a run that bloomed and went off to play: a plant stake topped with its own flower.
pub fn marker_spr(l: &Light, x: f32, gy: f32, petal: Rgb) -> Spr {
    let (wood, wd) = (l.sh(hx(0xc89a5a), 0.95), l.sh(hx(0x7a5430), 0.4));
    let mut s = Spr::new();
    for k in 0..8 {
        s.p(x, gy - k as f32, wood);
        s.p(x + 1.0, gy - k as f32, wd);
    }
    let (pc, pd) = (tk(l, petal, 1.0, 0.65), tk(l, mix(petal, hx(0xc06080), 0.3), 0.55, 0.65));
    for (ox, oy) in [(0, -2), (1, -2), (-1, -1), (0, -1), (1, -1), (2, -1), (-2, 0), (-1, 0), (2, 0), (3, 0), (-1, 1), (0, 1), (1, 1), (2, 1), (0, 2), (1, 2)] {
        s.p(x + ox as f32, gy - 11.0 + oy as f32, if oy < 1 { pc } else { pd });
    }
    s.p(x, gy - 11.0, tk(l, CENTER, 1.0, 0.7));
    s.p(x + 1.0, gy - 11.0, tk(l, CENTER, 0.7, 0.7));
    let (lx, ly) = l.dir2(x, gy);
    s.outline(lx, ly, INK, 0.7, 0.45);
    s
}
#[cfg_attr(not(test), allow(dead_code))] // (the scene bakes or draws its own)
pub fn marker<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, gy: f32, petal: Rgb) {
    marker_spr(l, x, gy, petal).blit(cv, None, 1.0);
}

/// A striped swim ring round a floating sprout's middle (seen from the side: a fat band). The
/// two water-line pixels each side are part of the sprite (painted after the outline).
pub fn swim_ring_spr(l: &Light, x: f32, y: f32) -> Spr {
    let mut s = Spr::new();
    let (c1, c2) = (tk(l, hx(0xf06a6a), 1.0, 0.7), tk(l, hx(0xfff4ea), 1.0, 0.7));
    let (d1, d2) = (tk(l, hx(0xc04a50), 0.5, 0.7), tk(l, hx(0xd8ccc4), 0.5, 0.7));
    for xx in -13..14i32 {
        let band = ((xx + 13) / 4) % 2;
        let h = if xx.abs() < 11 {
            4
        } else if xx.abs() < 13 {
            3
        } else {
            2
        };
        for k in 0..h {
            let yy = y - 2.0 + k as f32 + if xx.abs() >= 11 && k == 0 { 1.0 } else { 0.0 };
            let c = if k < h - 1 {
                if band == 1 { c1 } else { c2 }
            } else if band == 1 {
                d1
            } else {
                d2
            };
            s.p(x + xx as f32, yy, c);
        }
    }
    let (lx, ly) = l.dir2(x, y);
    s.outline(lx, ly, INK, 0.6, 0.4);
    s.over(x - 8.0, y - 2.0, WHITE);
    s.over(x - 7.0, y - 2.0, WHITE);
    let wl = mix(l.m.sky[3], WHITE, 0.5);
    for xx in [-15.0, -14.0, 14.0, 15.0] {
        s.over(x + xx, y + 1.0, wl);
    }
    s
}
#[cfg_attr(not(test), allow(dead_code))] // (the scene bakes or draws its own)
pub fn swim_ring<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, y: f32) {
    swim_ring_spr(l, x, y).blit(cv, None, 1.0);
}

// ---------------------------------------------------------------- bees
/// A bee: the wings (pale, see-through: pixels with their alpha, drawn first) and the body.
pub struct BeeSpr {
    pub wings: Vec<(i32, i32, Rgb, f32)>,
    pub body: Spr,
}
impl BeeSpr {
    pub fn blit_at<P: Paint + ?Sized>(&self, cv: &mut P, dx: i32, dy: i32) {
        for &(x, y, c, a) in &self.wings {
            cv.pa((x + dx) as f32, (y + dy) as f32, c, a);
        }
        self.body.blit_at(cv, dx, dy, None, 1.0);
    }
    pub fn blit<P: Paint + ?Sized>(&self, cv: &mut P) {
        self.blit_at(cv, 0, 0);
    }
}

/// Round, fuzzy, big-eyed; wings flap between two poses held 0.2 s; antennae with bobbles; pollen
/// in the agent's colour. `d` is the facing (-1.0 or 1.0).
pub fn bee_spr(l: &Light, x: f32, y: f32, t: f64, d: f32, pollen: Option<Rgb>) -> BeeSpr {
    let m = &l.m;
    let (lx, ly, lz) = l.l3(x, y, 0.9);
    let mut s = Spr::new();
    let (x, y) = (rnd(x) as f32, rnd(y) as f32);
    let body = hx(0xF8C650);
    let [sh, md, lt, _hi] = l.ramp4(body);
    let stripe = tk(l, hx(0x3a2616), 0.6, 0.7);
    for yy in -5..6i32 {
        for xx in -6..7i32 {
            let (dxn, dyn_) = (xx as f32 / 6.4, yy as f32 / 5.4);
            if dxn * dxn + dyn_ * dyn_ <= 1.0 {
                let nz = (1.0 - dxn * dxn - dyn_ * dyn_).max(0.0).sqrt();
                let diff = dxn * lx * d + dyn_ * ly + nz * lz;
                let mut c = if diff < 0.2 {
                    sh
                } else if diff < 0.6 {
                    md
                } else {
                    lt
                };
                if (xx == -4 || xx == -3 || xx == 0) && !(xx == 0 && yy.abs() > 3) {
                    c = if xx != 0 { stripe } else { mix(stripe, c, 0.2) };
                }
                s.p(x + xx as f32 * d, y + yy as f32, c);
            }
        }
    }
    s.p(x - 7.0 * d, y + 1.0, stripe);
    s.p(x - 8.0 * d, y + 1.0, stripe);
    for (ox, oy) in [(3, -6), (4, -7), (4, -8), (5, -9), (6, -9), (5, -10), (6, -10), (1, -6), (1, -7), (0, -8), (0, -9), (-1, -9), (0, -10), (-1, -10)] {
        s.p(x + ox as f32 * d, y + oy as f32, stripe);
    }
    if let Some(pol) = pollen {
        let (pc, pd) = (tk(l, pol, 1.0, 0.7), tk(l, pol, 0.5, 0.7));
        for (ox, oy) in [(-1, 0), (0, 0), (-1, 1), (0, 1), (1, 1), (-1, 2), (0, 2)] {
            s.p(x + ox as f32 * d, y + 6.0 + oy as f32, if oy < 2 { pc } else { pd });
        }
    }
    s.outline(lx * d, ly, hx(0x2a1a0c), 0.78, 0.42);
    // wings: pale, outlined lightly, two poses
    let up = ((t / 0.2).floor() as i64).rem_euclid(2) == 0;
    let wc = mix(WHITE, m.sky[3], 0.2);
    let wo = mix(wc, hx(0x5a6a8a), 0.45);
    let mut w = Spr::new();
    let (cxw, cyw, rw, rh) = if up { (-2.0f32, -8.0f32, 3.6f32, 2.6f32) } else { (-5.0, -6.0, 3.8, 2.2) };
    for yy in -4..5i32 {
        for xx in -5..6i32 {
            if (xx as f32 / rw).powi(2) + (yy as f32 / rh).powi(2) <= 1.0 {
                w.p(x + (cxw + xx as f32) * d, y + cyw + yy as f32, wc);
            }
        }
    }
    w.outline(0.0, -1.0, wo, 1.0, 1.0);
    let wings = w.px.iter().filter(|(k, _)| !s.px.contains_key(k)).map(|(k, &c)| (k.0, k.1, c, if c != wc { 0.8 } else { 0.62 })).collect();
    let e = hx(0x1a1410);
    for (ox, oy) in [(3, -2), (4, -2), (3, -1), (4, -1), (3, 0), (4, 0)] {
        s.over(x + ox as f32 * d, y + oy as f32, e);
    }
    s.over(x + 3.0 * d, y - 2.0, WHITE);
    s.over(x + 4.0 * d, y + 2.0, e);
    s.over(x + 5.0 * d, y + 2.0, e);
    let bl = mix(md, BLUSH, 0.75);
    s.over(x + 2.0 * d, y + 1.0, bl);
    s.over(x + d, y + 1.0, bl);
    BeeSpr { wings, body: s }
}
/// A bee resting on a post, alive (`bee_life::Look`): the flying bee's body, with its wings
/// folded on its back (or up, or down), a face that blinks, squints, sleeps or says "o", the
/// antenna tips that flick, a foreleg that rubs its face, and the lift of a breath or a hop.
/// Drawn at `alpha`, facing `d` (1 right, -1 left).
#[allow(clippy::too_many_arguments)]
pub fn bee_rest<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, y: f32, d: f32, b: &crate::ui::bee_life::Look, alpha: f32) {
    let y = y - b.lift.round();
    let (lx, ly, lz) = l.l3(x, y, 0.9);
    let mut s = Spr::new();
    let (x, y) = (rnd(x) as f32, rnd(y) as f32);
    let body = hx(0xF8C650);
    let [sh, md, lt, _hi] = l.ramp4(body);
    let stripe = tk(l, hx(0x3a2616), 0.6, 0.7);
    for yy in -5..6i32 {
        for xx in -6..7i32 {
            let (dxn, dyn_) = (xx as f32 / 6.4, yy as f32 / 5.4);
            if dxn * dxn + dyn_ * dyn_ <= 1.0 {
                let nz = (1.0 - dxn * dxn - dyn_ * dyn_).max(0.0).sqrt();
                let diff = dxn * lx * d + dyn_ * ly + nz * lz;
                let mut c = if diff < 0.2 {
                    sh
                } else if diff < 0.6 {
                    md
                } else {
                    lt
                };
                if (xx == -4 || xx == -3 || xx == 0) && !(xx == 0 && yy.abs() > 3) {
                    c = if xx != 0 { stripe } else { mix(stripe, c, 0.2) };
                }
                s.p(x + xx as f32 * d, y + yy as f32, c);
            }
        }
    }
    s.p(x - 7.0 * d, y + 1.0, stripe);
    s.p(x - 8.0 * d, y + 1.0, stripe);
    let tw = b.twitch as i32;
    for (ox, oy) in [
        (3, -6),
        (4, -7),
        (4, -8),
        (5 + tw, -9),
        (6 + tw, -9),
        (5 + tw, -10),
        (6 + tw, -10),
        (1, -6),
        (1, -7),
        (0, -8),
        (0, -9),
        (-1 + tw, -9),
        (tw, -10),
        (-1 + tw, -10),
    ] {
        s.p(x + ox as f32 * d, y + oy as f32, stripe);
    }
    s.outline(lx * d, ly, hx(0x2a1a0c), 0.78, 0.42);
    // wings: folded on its back, or up, or down
    let wc = mix(WHITE, l.m.sky[3], 0.2);
    let wo = mix(wc, hx(0x5a6a8a), 0.7);
    let mut w = Spr::new();
    let (cxw, cyw, rw, rh) = match b.wings {
        1 => (-2.0f32, -8.0f32, 3.6f32, 2.6f32),
        2 => (-5.0, -6.0, 3.8, 2.2),
        _ => (-4.0, -7.0, 3.4, 1.8),
    };
    for yy in -4..5i32 {
        for xx in -5..6i32 {
            if (xx as f32 / rw).powi(2) + (yy as f32 / rh).powi(2) <= 1.0 {
                w.p(x + (cxw + xx as f32) * d, y + cyw + yy as f32, wc);
            }
        }
    }
    w.outline(0.0, -1.0, wo, 1.0, 1.0);
    // the face
    let e = hx(0x1a1410);
    let eye_px: &[(i32, i32)] = match b.eyes {
        1 => &[(3, -1), (4, -1)],
        2 => &[(2, -1), (3, -2), (4, -2), (5, -1)],
        3 => &[(2, -1), (3, 0), (4, 0), (5, -1)],
        _ => &[(3, -2), (4, -2), (3, -1), (4, -1), (3, 0), (4, 0)],
    };
    for &(ox, oy) in eye_px {
        s.over(x + ox as f32 * d, y + oy as f32, e);
    }
    if b.eyes == 0 {
        s.over(x + if b.look < 0 { 4.0 } else { 3.0 } * d, y + if b.look < 0 { 0.0 } else { -2.0 }, WHITE);
    }
    let mouth: &[(i32, i32)] = if b.mouth == 1 { &[(4, 2), (5, 2), (4, 3), (5, 3)] } else { &[(4, 2), (5, 2)] };
    for &(ox, oy) in mouth {
        s.over(x + ox as f32 * d, y + oy as f32, e);
    }
    let bl = mix(md, BLUSH, 0.75);
    s.over(x + 2.0 * d, y + 1.0, bl);
    s.over(x + d, y + 1.0, bl);
    if b.clean > 0 {
        let up = if b.clean == 1 { 1.0 } else { 0.0 };
        for (ox, oy) in [(6.0, 2.0 + up), (7.0, 1.0 + up), (7.0, up)] {
            s.over(x + ox * d, y + oy, stripe);
        }
    }
    for (&(px, py), &c) in &w.px {
        if !s.px.contains_key(&(px, py)) && cv.ok(px, py) {
            let a = if c != wc { 0.8 } else { 0.62 } * alpha;
            let dst = cv.read(px, py);
            cv.put(px, py, mix(dst, c, a));
        }
    }
    s.blit(cv, None, alpha);
}

/// A tiny heart over a bee that cheers (HD px), at `alpha`.
pub fn bee_heart<P: Paint + ?Sized>(cv: &mut P, x: f32, y: f32, alpha: f32) {
    let pink = hx(0xF06E96);
    for (ox, oy) in [(-1, 0), (1, 0), (-2, 1), (-1, 1), (0, 1), (1, 1), (2, 1), (-1, 2), (0, 2), (1, 2), (0, 3)] {
        cv.pa(x + ox as f32, y + oy as f32, pink, alpha);
    }
}

/// A little "z" (3×3 HD px) over a sleeping bee, at `alpha`.
pub fn bee_zee<P: Paint + ?Sized>(cv: &mut P, x: f32, y: f32, alpha: f32) {
    let c = hx(0xF0F0FF);
    for (ox, oy) in [(0, 0), (1, 0), (2, 0), (1, 1), (0, 2), (1, 2), (2, 2)] {
        cv.pa(x + ox as f32, y + oy as f32, c, alpha);
    }
}

#[cfg_attr(not(test), allow(dead_code))] // (the scene bakes or draws its own)
pub fn bee<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, y: f32, t: f64, d: f32, pollen: Option<Rgb>) {
    bee_spr(l, x, y, t, d, pollen).blit(cv);
}

// ---------------------------------------------------------------- scene props
/// a fruit on the crown: a lit sphere with a rim light, a glint and a tiny stem
#[cfg_attr(not(test), allow(dead_code))] // (the scene bakes or draws its own)
pub fn fruit_lit<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, y: f32, c: Rgb, big: bool) {
    let (lx, ly, lz) = l.l3(x, y, 0.6);
    let r = if !big { 2.2f32 } else { 3.3 };
    let cy = y + r;
    let stem = l.sh(hx(0x3a4a22), 0.5);
    cv.p(x, y - 1.0, stem);
    cv.p(x, y - 2.0, stem);
    cv.p(x + 1.0, y - 2.0, l.sh(hx(0x5a8a3a), 0.8));
    for yy in (cy - r - 1.0) as i32..(cy + r + 2.0) as i32 {
        for xx in (x - r - 1.0) as i32..(x + r + 2.0) as i32 {
            let (dxn, dyn_) = ((xx as f32 - x) / r, (yy as f32 - cy) / r);
            let d = dxn * dxn + dyn_ * dyn_;
            if d <= 1.0 {
                let nz = (1.0 - d).sqrt();
                let diff = (dxn * lx + dyn_ * ly + nz * lz).max(0.0);
                let mut cc = l.char_shade(c, diff);
                if diff > 0.9 {
                    cc = mix(cc, WHITE, 0.55);
                }
                if (1.0 - nz) * (dxn * lx + dyn_ * ly).max(0.0) > 0.35 {
                    cc = mix(cc, mix(l.m.key, WHITE, 0.4), 0.5);
                }
                cv.p(xx as f32, yy as f32, cc);
            } else if d < 1.35 {
                cv.pa(xx as f32, yy as f32, mix(c, BLACK, 0.55), 0.35);
            }
        }
    }
}

/// The floating thermometer: glass with a sky reflection, a lit liquid column, a round bulb.
/// `cpu` 0..1 is the fill (continuous: the top row is blended); `heat` 0..3 colours the liquid
/// (green, yellow, orange, red; continuous) and drives what happens to the glass, in step with
/// the garden: sweaty, a hairline crack near the top and beads of sweat sliding down it; on fire
/// (from 2.5) the cap blows off, the crack spreads down the tube and glows where it crosses the
/// column, the column spurts out of the open top in arcs both ways and seeps from the cracks,
/// and the top catches fire (a small flame, held 0.25 s a pose). `t` is the world clock (it
/// holds in calm).
#[allow(clippy::too_many_arguments)]
pub fn thermo<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, y: f32, cpu: f32, heat: f32, t: f64, calm: bool) {
    let m = &l.m;
    let stops = [hx(0x7fd07a), hx(0xd8c24a), hx(0xEF9F27), hx(0xE24B4A)];
    let hh = clr(heat, 0.0, 3.0);
    let i = (hh.floor() as usize).min(2);
    let liq = mix(stops[i], stops[i + 1], hh - i as f32);
    let ol = hx(0x1a1c22);
    let glass = mix(m.sky[1], WHITE, 0.55);
    let (tw, th) = (7i32, 20i32);
    let gc = mix(glass, hx(0x8aa0b0), 0.25);
    // how far each stage is in (eased with the strain level: nothing pops)
    let sweat_k = sm(1.5, 2.0, heat);
    let fire_k = sm(2.5, 2.9, heat);
    let g = sm(2.0, 3.0, heat);
    if g > 0.0 {
        let p = 0.5 + 0.5 * (((t * 4.0).floor() / 4.0 * 2.4).sin() as f32);
        cv.glow(x + 3.0, y + 16.0, 18.0, RED, (0.2 + 0.1 * p * fire_k) * g);
    }
    for dy in 0..th {
        for dx in 0..tw {
            let edge = dx == 0 || dx == tw - 1 || dy == 0;
            let mut c = if edge { ol } else { gc };
            if !edge && dx == 1 {
                c = mix(c, WHITE, 0.6); // glass highlight
            }
            if dy == 0 && (2..tw - 2).contains(&dx) {
                // the cap: blown off on fire (it fades as the fire comes in)
                cv.pa(x + dx as f32, y, c, 1.0 - fire_k);
                continue;
            }
            cv.p(x + dx as f32, y + dy as f32, c);
        }
    }
    for dy in 1..3 {
        cv.p(x + 1.0 + dy as f32, y + 1.0, mix(WHITE, glass, 0.3));
    }
    let fill = clr(cpu, 0.0, 1.0) * (th - 3) as f32;
    let full = fill.floor() as i32;
    let frac = fill - full as f32;
    let col = |dx: i32| {
        if dx == 2 {
            mix(liq, WHITE, 0.35)
        } else if dx < tw - 3 {
            liq
        } else {
            mix(liq, BLACK, 0.25)
        }
    };
    for dy in 0..full {
        let yy = y + (th - 1 - dy) as f32;
        for dx in 2..tw - 2 {
            cv.p(x + dx as f32, yy, col(dx));
        }
    }
    if frac > 0.0 && full < th - 3 {
        let yy = y + (th - 1 - full) as f32;
        for dx in 2..tw - 2 {
            cv.p(x + dx as f32, yy, mix(gc, col(dx), frac));
        }
    }
    let top_y = y + (th - 1 - full) as f32;
    let (bx, by) = (x + tw as f32 / 2.0 - 0.5, y + th as f32 + 3.5);
    cv.disc(bx, by, 5.0, ol, 1.0);
    cv.disc(bx, by, 3.9, liq, 1.0);
    cv.disc(x + tw as f32 / 2.0 - 1.8, y + th as f32 + 2.2, 1.2, mix(liq, WHITE, 0.6), 1.0);
    for i in 0..3 {
        // tick marks
        cv.p(x + tw as f32, y + 4.0 + i as f32 * 5.0, ol);
        cv.p(x + tw as f32 + 1.0, y + 4.0 + i as f32 * 5.0, ol);
    }
    // the crack: a hairline near the top when sweaty; on fire it runs down the tube, glowing
    // where it crosses the column
    let crack: [(f32, f32); 8] = [(5.0, 1.0), (5.0, 2.0), (4.0, 3.0), (4.0, 4.0), (3.0, 5.0), (4.0, 6.0), (3.0, 7.0), (2.0, 8.0)];
    for (i, &(dx, dy)) in crack.iter().enumerate() {
        let a = if i < 4 { sweat_k } else { fire_k };
        if a > 0.0 {
            // (where it crosses the column it glows as the column's own highlight)
            let c = if y + dy >= top_y && (2.0..5.0).contains(&dx) { mix(hx(0xf4f8ff), mix(liq, WHITE, 0.35), fire_k) } else { hx(0xf4f8ff) };
            cv.pa(x + dx, y + dy, c, a);
        }
    }
    for &(dx, dy) in &[(1.0f32, 11.0f32), (2.0, 12.0), (2.0, 13.0), (1.0, 14.0)] {
        cv.pa(x + dx, y + dy, if y + dy >= top_y { mix(liq, WHITE, 0.35) } else { hx(0xf4f8ff) }, fire_k);
    }
    if fire_k > 0.0 {
        // the top catches fire: a small flame (it grows in), held 0.25 s a pose (still in calm)
        let pose = super::fire::pose_of(t, 1.7, calm);
        let f = super::fire::flame_spr(pose, 4.0 + 5.0 * fire_k, 2.4, false, true);
        f.blit_at(cv, (x + 3.0) as i32, y as i32 - 1, None, fire_k);
    }
    if calm {
        return;
    }
    if sweat_k > 0.0 && fire_k < 1.0 {
        // beads of sweat slide down the glass
        for k in 0..2 {
            let ph = (((t / 2.2 + k as f64 * 0.5) % 1.0) + 1.0) as f32 % 1.0;
            let side = if k == 0 { -1.0 } else { tw as f32 };
            cv.pa(x + side, y + 3.0 + k as f32 * 5.0 + ph * 6.0, hx(0x8fd0f8), 0.9 * sm(0.0, 0.3, ph) * (1.0 - sm(0.85, 1.0, ph)) * sweat_k * (1.0 - fire_k));
        }
    }
    if fire_k > 0.0 {
        // the column spurts out of the open top in arcs both ways (at most 14 px/s), and drops
        // seep from the cracks and run down the glass
        for i in 0..6 {
            let u = (((t / 1.3 + i as f64 / 6.0) % 1.0) + 1.0) as f32 % 1.0;
            let sd = if i % 2 == 0 { -1.0 } else { 1.0 };
            let up = 6.0 * (u * 2.2).min(1.0).powf(0.6) * (1.0 - u).max(0.0).powf(0.15);
            let (dx, dy) = (sd * (1.0 + u * 9.0), -up + (u * 18.0 - 6.0).max(0.0));
            let a = fire_k * sm(0.0, 0.08, u) * (1.0 - sm(0.75, 1.0, u));
            cv.pa(x + 3.0 + dx, y - 1.0 + dy, liq, a);
            cv.pa(x + 3.0 + dx, y + dy, mix(liq, BLACK, 0.25), a);
        }
        for (i, (cx, cy0)) in [(x + tw as f32, y + 5.0), (x - 1.0, y + 12.0)].into_iter().enumerate() {
            let u = (((t / 1.7 + i as f64 * 0.5) % 1.0) + 1.0) as f32 % 1.0;
            cv.pa(cx, cy0 + u * 8.0, liq, fire_k * sm(0.0, 0.1, u) * (1.0 - sm(0.7, 1.0, u)));
        }
    }
}

/// A tiny mailbox at each bed's end; `flag` 0 (down) .. 1 (up) is the flag arm's angle. The
/// lantern (and its glow) is `mailbox_lamp`.
#[cfg_attr(not(test), allow(dead_code))] // (the scene bakes or draws its own)
pub fn mailbox_spr(l: &Light, x: f32, gy: f32, flag: f32) -> Spr {
    let (wood, wd) = (l.sh(hx(0xb88a50), 0.9), l.sh(hx(0x6a4a2a), 0.35));
    let mut sp = Spr::new();
    for k in 0..12 {
        sp.p_soft(x, gy - k as f32, wood);
        sp.p_soft(x + 1.0, gy - k as f32, wd);
    }
    let (box_c, boxd) = (tk(l, hx(0x6aa0d8), 0.95, 0.6), tk(l, hx(0x4a78b0), 0.45, 0.6));
    for yy in -5..0i32 {
        for xx in -4..6i32 {
            if yy == -5 && (xx == -4 || xx == 5) {
                continue;
            }
            sp.p(x + xx as f32, gy - 12.0 + yy as f32, if yy < -2 { box_c } else { boxd });
        }
    }
    // the flag: an arm turning on a pivot at the box's lower corner, a pennant on its tip
    let k = cl(flag);
    let phi = (1.0 - k) * PI;
    let (dx, dy) = (phi.sin(), -phi.cos());
    let (nx, ny) = (-dy, dx);
    let (px, py) = (x + 6.0, gy - 13.0);
    let fc = tk(l, hx(0xe0505a), 1.0, 0.7);
    for u in 0..5 {
        sp.p(px + dx * u as f32, py + dy * u as f32, wd);
    }
    let (tx, ty) = (px + dx * 4.0, py + dy * 4.0);
    for v in 1..4 {
        sp.p(tx + nx * v as f32, ty + ny * v as f32, fc);
    }
    for v in 1..3 {
        sp.p(tx - dx + nx * v as f32, ty - dy + ny * v as f32, fc);
    }
    let (lx, ly) = l.dir2(x, gy);
    sp.outline(lx, ly, hx(0x1a2030), 0.6, 0.4);
    sp.over(x - 3.0, gy - 15.0, mix(box_c, WHITE, 0.5));
    sp
}

/// The mailbox lantern: a warm glow and a little lamp, faded in by `lamp` 0..1.
#[cfg_attr(not(test), allow(dead_code))] // (the scene bakes or draws its own)
pub fn mailbox_lamp<P: Paint + ?Sized>(cv: &mut P, x: f32, gy: f32, lamp: f32) {
    if lamp <= 0.0 {
        return;
    }
    cv.glow(x - 4.0, gy - 9.0, 14.0, hx(0xffd27a), 0.35 * lamp);
    for (ox, oy, c) in [
        (-5, -10, hx(0x4a3424)),
        (-5, -9, hx(0xffe6a0)),
        (-4, -9, hx(0xffd27a)),
        (-5, -8, hx(0xffd27a)),
        (-4, -8, hx(0xf0b050)),
        (-5, -7, hx(0x4a3424)),
        (-4, -7, hx(0x4a3424)),
        (-4, -10, hx(0x4a3424)),
    ] {
        cv.pa(x + ox as f32, gy + oy as f32, c, lamp);
    }
}

pub fn mailbox<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, gy: f32, flag: f32, lamp: f32) {
    mailbox_spr(l, x, gy, flag).blit(cv, None, 1.0);
    mailbox_lamp(cv, x, gy, lamp);
}

/// a watering can between the beds (decoration only)
#[cfg_attr(not(test), allow(dead_code))] // (the scene bakes or draws its own)
pub fn watering_can_spr(l: &Light, x: f32, gy: f32) -> Spr {
    let mut sp = Spr::new();
    let (c1, c2) = (tk(l, hx(0x7ab8a8), 0.95, 0.5), tk(l, hx(0x4a8478), 0.45, 0.5));
    for yy in -6..0i32 {
        for xx in 0..8i32 {
            sp.p(x + xx as f32, gy + yy as f32, if yy < -3 && xx < 5 { c1 } else { c2 });
        }
    }
    for k in 0..5 {
        // spout
        sp.p(x + 8.0 + k as f32, gy - 3.0 - k as f32 * 0.6, c1);
    }
    for (ox, oy) in [(1, -8), (2, -9), (3, -9), (4, -9), (5, -9), (6, -8)] {
        // handle
        sp.p(x + ox as f32, gy + oy as f32, c2);
    }
    let (lx, ly) = l.dir2(x, gy);
    sp.outline(lx, ly, hx(0x1a2a2a), 0.6, 0.4);
    sp.over(x + 1.0, gy - 5.0, mix(c1, WHITE, 0.6));
    sp
}
pub fn watering_can<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, gy: f32) {
    watering_can_spr(l, x, gy).blit(cv, None, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- the rigs of the concept's character sheet (hd3 LOOKS["island"] with hd5's golden-hour tweak; island_night)
    fn rig(night: bool) -> Mood {
        if !night {
            Mood {
                sky: [hx(0x283a7c), hx(0x6458a8), hx(0xe48c9c), hx(0xffd2a4)],
                key: hx(0xffc890),
                key_k: 1.35,
                amb: hx(0x6a70c4),
                amb_k: 0.62,
                haze: hx(0xf6c4b4),
                sun: (0.26, 0.8),
                bloom: 0.55,
                rays: 0.1,
                backlit: 0.9,
                mist: 0.0,
                night: 0.0,
                cloud_lit: hx(0xffe0c4),
                cloud_dark: hx(0x9a8ac8),
                grade: [hx(0x1e1c50), hx(0x4a2e72), hx(0xb4587a), hx(0xf2a070), hx(0xffdca6)],
                grade_k: 0.3,
                heat: 0.0,
                snow: 0.0,
            }
        } else {
            Mood {
                sky: [hx(0x050818), hx(0x0e1838), hx(0x1c2c5c), hx(0x30406e)],
                key: hx(0xa6bcff),
                key_k: 0.5,
                amb: hx(0x23325e),
                amb_k: 0.62,
                haze: hx(0x2c3e6c),
                sun: (0.22, 0.28),
                bloom: 0.22,
                rays: 0.02,
                backlit: 0.35,
                mist: 0.0,
                night: 1.0,
                cloud_lit: hx(0x7a8ac4),
                cloud_dark: hx(0x222c58),
                grade: [[0.0; 3]; 5],
                grade_k: 0.0,
                heat: 0.0,
                snow: 0.0,
            }
        }
    }

    struct Strip {
        cv: BufF,
        l: Light,
        gy: i32,
        ground: Rgb,
    }
    fn strip(w: i32, h: i32, night: bool) -> Strip {
        let m = rig(night);
        let hz = (h as f32 * 0.55) as i32;
        let mut l = Light::new(m, w as f32, hz as f32);
        l.sx = -w as f32 * 0.4;
        l.sy = -(h as f32) * 0.6;
        let gy = h - 12;
        let mut cv = BufF::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let c = if y < gy {
                    let k = y as f32 / gy as f32;
                    if !night { mix(m.sky[2], m.sky[3], k) } else { mix(m.sky[1], m.sky[2], k) }
                } else {
                    mix(l.sh(hx(0x6aa84a), 0.8), l.sh(hx(0x3f6e30), 0.4), (y - gy) as f32 / (h - gy) as f32)
                };
                cv.px[(y * w + x) as usize] = c;
            }
        }
        for x in 0..w {
            cv.p(x as f32, gy as f32, l.sh(hx(0x8cc860), 0.95));
        }
        let ground = l.sh(hx(0x6aa84a), 0.9);
        Strip { cv, l, gy, ground }
    }

    #[derive(Clone, Copy)]
    enum Fx {
        Zz(f64),
        Rain(f64),
        Sweat(f64),
        Fire(f64),
        Lamp,
    }

    /// play5.slot_pose (blink left out: the sheet turns it off)
    fn slot_pose(id: &str, state: State, stage: u8, t: f64, heat: u8, night: bool) -> (Pose, f32, Vec<Fx>) {
        let tt = t + look_of(id).phase;
        let mut p = Pose::default();
        let mut fx = vec![];
        match state {
            State::Stall => {
                p.sq = if flip(tt, 1.6) { 0.15 } else { 0.0 };
                fx.push(Fx::Zz(tt));
                return (p, 0.0, fx);
            }
            State::Wilt => {
                p.arms = Some((120.0, 60.0));
                fx.push(Fx::Rain(t));
                return (p, 0.0, fx);
            }
            State::Done => {
                p.face = Some(Face::Wow);
                let w = flip(tt, 0.3);
                p.arms = Some((150.0, if w { -70.0 } else { -35.0 }));
                return (p, 0.0, fx);
            }
            State::Run => {}
        }
        if stage == 0 {
            let g = (hold(tt, 1.4) / 1.4) as i64 % 4;
            p.look = Some([(-1.0, 0.0), (0.0, 0.0), (1.0, 0.0), (0.0, 0.0)][g as usize]);
            p.face = Some(Face::Look);
            return (p, 0.0, fx);
        }
        if night {
            fx.push(Fx::Lamp);
        }
        match heat {
            0 => {
                p.lean = (tt * 0.9).sin().round() as f32;
                p.arms = Some((-150.0, -30.0));
                (p, 0.0, fx)
            }
            1 => {
                let bob = if flip(tt, 0.45) { 1.0 } else { 0.0 };
                p.sq = 0.18 * bob;
                let cyc = tt % 7.0;
                if cyc < 1.0 {
                    p.arms = Some((-140.0, -40.0));
                } else if cyc < 3.0 {
                    p.look = Some((if hf(id, 11) < 0.5 { -1.0 } else { 1.0 }, 0.0));
                } else {
                    let a = 10.0 * bob;
                    p.arms = Some((140.0 - a, 40.0 + a));
                }
                (p, 0.0, fx)
            }
            2 => {
                let f = flip(tt, 0.25);
                p.arms = Some((140.0, if f { -60.0 } else { -20.0 }));
                fx.push(Fx::Sweat(tt));
                (p, 0.0, fx)
            }
            _ => {
                let f = flip(tt, 0.25);
                p.arms = Some((if f { -120.0 } else { -150.0 }, if f { -60.0 } else { -30.0 }));
                fx.push(Fx::Fire(tt));
                (p, -2.0 * (tt * 3.6).sin().abs() as f32, fx)
            }
        }
    }

    /// hd5.draw_sprout
    fn draw_sprout(st: &mut Strip, run: &Run, x: f32, gy: f32, pose: &Pose, fx: &[Fx]) -> Info {
        let near = gy >= (st.gy - 3) as f32;
        contact_shadow(&mut st.cv, &st.l, x, gy, if matches!(pose.feet, Feet::Sit | Feet::Dangle) { 8 } else { 9 }, if near { 1.0 } else { 0.0 });
        let info = sprout(&mut st.cv, &st.l, x, gy, run, pose, None, Some(st.ground));
        for f in fx {
            match *f {
                Fx::Zz(tt) => {
                    for i in 0..2 {
                        let ph = ((tt * 3.0 + i as f64 * 6.0) % 12.0) as f32;
                        let a = (PI * ph / 12.0).sin();
                        zz(&mut st.cv, &st.l, info.cx + 9.0 + ph * 0.5 + (ph * 0.5).sin(), info.head - 2.0 - ph, a, i == 1);
                    }
                }
                Fx::Rain(tt) => raincloud(&mut st.cv, &st.l, info.cx - 5.0, info.top - 6.0, tt, 1.0, 1.0),
                Fx::Sweat(tt) => {
                    let ph = ((tt * 6.0) % 10.0) as f32;
                    sweat(&mut st.cv, &st.l, info.cx + 9.0, info.head + 1.0 + ph.floor(), (PI * ph / 10.0).sin());
                }
                Fx::Fire(tt) => flames(&mut st.cv, tt, info.stem_top.0 + 0.5, info.stem_top.1 + 1.0, 7),
                Fx::Lamp => headlamp(&mut st.cv, &st.l, info.cx + 5.0, info.head + 3.0, 1.0),
            }
        }
        if run.state == State::Run && run.stage < 3 {
            soil_rim(&mut st.cv, &st.l, x, gy, 9);
        }
        info
    }

    fn save_ppm(cv: &BufF, path: &std::path::Path) {
        let mut out = format!("P6\n{} {}\n255\n", cv.w, cv.h).into_bytes();
        for c in &cv.px {
            out.extend(c.iter().map(|v| v.clamp(0.0, 255.0) as u8));
        }
        std::fs::write(path, out).unwrap();
    }

    fn xs(n: usize, pitch: i32) -> Vec<f32> {
        (0..n as i32).map(|i| (pitch / 2 + 6 + i * pitch) as f32).collect()
    }
    fn run_of(id: &str, stage: u8, state: State, heat: u8) -> Run<'_> {
        Run { id, stage, state, heat }
    }

    /// The character sheet of render_r5.py (no captions), one PPM per row, at the golden-hour and night rigs.
    /// `ROOTOP_SHEET_OUT=dir cargo test --release hd::sprites -- --ignored sheet`
    #[test]
    #[ignore]
    fn sheet() {
        let dir = std::path::PathBuf::from(std::env::var("ROOTOP_SHEET_OUT").unwrap_or_else(|_| std::env::temp_dir().display().to_string()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = |name: &str, st: &Strip| save_ppm(&st.cv, &dir.join(format!("rust_{name}.ppm")));
        let (dw, dh) = (|n: i32, p: i32| p * n + 10, 64);

        // stages
        let mut st = strip(dw(6, 44), dh, false);
        for (i, &x) in xs(6, 44).iter().enumerate() {
            let state = if i == 5 { State::Done } else { State::Run };
            let r = run_of("build-18", (i as u8).min(4), state, 1);
            let (mut pose, _, fx) = slot_pose(r.id, r.state, r.stage, 1.0, 1, false);
            if i == 5 {
                pose = Pose { face: Some(Face::Joy), ..Pose::default() };
            }
            let gy = (st.gy - 2) as f32;
            draw_sprout(&mut st, &r, x, gy, &pose, if i < 5 { &fx } else { &[] });
        }
        out("r0_stages", &st);

        // moods
        let mut st = strip(dw(4, 56), dh, false);
        for (i, &x) in xs(4, 56).iter().enumerate() {
            let r = run_of("lr1-s4", 3, State::Run, i as u8);
            let (mut pose, dy, fx) = slot_pose(r.id, r.state, 3, 0.35, i as u8, false);
            if i == 0 {
                pose.arms = Some((-150.0, -30.0));
            }
            let gy = (st.gy - 2) as f32 + dy;
            draw_sprout(&mut st, &r, x, gy, &pose, &fx);
        }
        out("r1_moods", &st);

        // states
        let mut st = strip(dw(4, 56), dh, false);
        let specs = [("lint-9", 2, State::Stall), ("build-20", 3, State::Done), ("e2e-4", 2, State::Wilt), ("docs-2", 0, State::Run)];
        for (i, (&x, &(id, stage, state))) in xs(4, 56).iter().zip(specs.iter()).enumerate() {
            let r = run_of(id, stage, state, 1);
            let (mut pose, dy, fx) = slot_pose(id, state, stage, if i == 0 { 2.1 } else { 0.5 }, 1, false);
            if i == 1 {
                pose = Pose { face: Some(Face::Joy), arms: Some((-150.0, -30.0)), ..Pose::default() };
            }
            let gy = (st.gy - 2) as f32 + dy;
            draw_sprout(&mut st, &r, x, gy, &pose, &fx);
        }
        out("r2_states", &st);

        // per-run variants
        let mut st = strip(dw(10, 36), dh, false);
        let ids = ["lr0-s1", "build-18", "lr6-s2", "e2e-5", "lr3-s1", "build-17", "docs-2", "lr7-s0", "lr2-s3", "api-11"];
        for (i, &x) in xs(10, 36).iter().enumerate() {
            let state = if i % 4 == 3 { State::Done } else { State::Run };
            let r = run_of(ids[i], if i % 3 != 0 { 3 } else { 4 }, state, 1);
            let pose = Pose { face: Some(if state == State::Run { Face::Busy } else { Face::Joy }), look: Some((0.0, 0.0)), ..Pose::default() };
            let gy = (st.gy - 2) as f32;
            draw_sprout(&mut st, &r, x, gy, &pose, &[]);
        }
        out("r3_variants", &st);

        // play poses
        let mut st = strip(dw(7, 46), dh, false);
        let r = run_of("build-18", 3, State::Done, 1);
        let poses = [
            Pose { sq: 0.55, face: Some(Face::Happy), arms: Some((110.0, 70.0)), ..Pose::default() },
            Pose { sq: -0.3, face: Some(Face::Joy), arms: Some((-60.0, -60.0)), ..Pose::default() },
            Pose { face: Some(Face::Busy), arms: Some((-120.0, -60.0)), feet: Feet::Step, step: 1, ..Pose::default() },
            Pose { face: Some(Face::Strain), arms: Some((150.0, 30.0)), sq: 0.12, ..Pose::default() },
            Pose { feet: Feet::Sit, face: Some(Face::Joy), arms: Some((-110.0, -70.0)), ..Pose::default() },
            Pose { face: Some(Face::Wow), arms: Some((150.0, -70.0)), ..Pose::default() },
        ];
        let dys = [0.0, -8.0, 0.0, 0.0, -10.0, 0.0];
        let xv = xs(7, 46);
        for i in 0..6 {
            let x = xv[i];
            if i == 4 {
                let gy = (st.gy - 12) as f32;
                draw_sprout(&mut st, &r, x, gy, &poses[i], &[]);
                let (c1, c2, c3) = (tn(&st.l, hx(0xb08050), 0.95), tn(&st.l, hx(0x6a4a2a), 0.45), tk(&st.l, hx(0xc8b48a), 0.85, 0.4));
                for k in -9..10 {
                    st.cv.p(x + k as f32, (st.gy - 11) as f32, c1);
                    st.cv.p(x + k as f32, (st.gy - 10) as f32, c2);
                }
                for side in [-7.0, 7.0] {
                    for k in 0..40 {
                        st.cv.p(x + side, (st.gy - 12 - k) as f32, c3);
                    }
                }
            } else {
                let gy = (st.gy - 2) as f32 + dys[i];
                draw_sprout(&mut st, &r, x, gy, &poses[i], &[]);
            }
        }
        let x = xv[6];
        for k in -18..19 {
            for j in 0..8 {
                let c = if j == 0 {
                    hx(0xd8f0f8)
                } else if j < 4 {
                    hx(0x6ab0cc)
                } else {
                    hx(0x4a8aae)
                };
                st.cv.p(x + k as f32, (st.gy - 1 + j) as f32, c);
            }
        }
        let pose = Pose { feet: Feet::Tuck, face: Some(Face::Happy), arms: Some((-145.0, -35.0)), ..Pose::default() };
        sprout(&mut st.cv, &st.l, x, st.gy as f32, &run_of("build-18", 3, State::Done, 1), &pose, Some(st.gy - 1), None);
        swim_ring(&mut st.cv, &st.l, x, (st.gy - 1) as f32);
        out("r4_plays", &st);

        // night
        let mut st = strip(dw(4, 56), dh, true);
        let xv = xs(4, 56);
        let (r0, r1, r2, r3) = (
            run_of("lr5-s2", 4, State::Run, 1),
            run_of("lr0-s1", 3, State::Done, 1),
            run_of("lr6-s2", 3, State::Done, 1),
            run_of("lint-9", 2, State::Stall, 1),
        );
        let (pose, _, fx) = slot_pose(r0.id, r0.state, 4, 3.5, 1, true);
        let gy = (st.gy - 2) as f32;
        draw_sprout(&mut st, &r0, xv[0], gy, &pose, &fx);
        let pose = Pose { feet: Feet::Dangle, face: Some(Face::Wow), arms: Some((150.0, -80.0)), look: Some((0.0, -1.0)), ..Pose::default() };
        let gy1 = (st.gy + 1) as f32;
        draw_sprout(&mut st, &r1, xv[1], gy1, &pose, &[]);
        let pose = Pose { face: Some(Face::Sleep), arms: Some((140.0, 40.0)), ..Pose::default() };
        draw_sprout(&mut st, &r2, xv[2], gy, &pose, &[]);
        let (pose, _, fx) = slot_pose(r3.id, r3.state, 2, 2.1, 1, false);
        draw_sprout(&mut st, &r3, xv[3], gy, &pose, &fx);
        out("r5_night", &st);

        // bees and props
        let mut st = strip(dw(9, 40), 72, false);
        let xv = xs(9, 40);
        let by = (st.gy - 24) as f32;
        bee(&mut st.cv, &st.l, xv[0], by, 0.0, 1.0, Some(hx(0xF3ECD9)));
        bee(&mut st.cv, &st.l, xv[1], by, 0.25, -1.0, Some(PETAL));
        bee(&mut st.cv, &st.l, xv[2], by, 0.0, 1.0, None);
        fruit_lit(&mut st.cv, &st.l, xv[3], (st.gy - 30) as f32, RED, false);
        fruit_lit(&mut st.cv, &st.l, xv[4], (st.gy - 30) as f32, ORG, true);
        marker(&mut st.cv, &st.l, xv[5], st.gy as f32, PETALS[0]);
        mailbox(&mut st.cv, &st.l, xv[6], st.gy as f32, 1.0, 0.0);
        watering_can(&mut st.cv, &st.l, xv[7] - 4.0, st.gy as f32);
        thermo(&mut st.cv, &st.l, xv[8] - 3.0, (st.gy - 34) as f32, 8.0 / 17.0, 1.0, 0.0, false);
        out("r6_props", &st);

        // the new behaviours, on a wider strip: the cap waking, the cloud gathering, a puddle, the flag, a lit mailbox
        let mut st = strip(dw(9, 40), 72, false);
        let xv = xs(9, 40);
        let gy = (st.gy - 2) as f32;
        for (i, cap) in [1.0f32, 0.75, 0.5, 0.25].into_iter().enumerate() {
            let r = run_of("lint-9", 2, State::Stall, 1);
            let pose = Pose { cap, cap_lag: if i == 1 { 1.0 } else { 0.0 }, ..Pose::default() };
            draw_sprout(&mut st, &r, xv[i], gy, &pose, &[]);
        }
        for (i, g) in [0.1f32, 0.4, 0.7, 1.0].into_iter().enumerate() {
            raincloud(&mut st.cv, &st.l, 170.0 + i as f32 * 18.0, 14.0, 0.3, g, if i == 3 { 1.0 } else { 0.0 });
        }
        for (i, k) in [0.1f32, 0.4, 0.7, 1.0].into_iter().enumerate() {
            puddle(&mut st.cv, &st.l, 180.0 + i as f32 * 30.0, st.gy as f32, k);
        }
        for (i, f) in [0.0f32, 0.33, 0.66, 1.0].into_iter().enumerate() {
            mailbox(&mut st.cv, &st.l, 305.0 + i as f32 * 14.0, st.gy as f32, f, 0.0);
        }
        out("r7_new", &st);

        let mut st = strip(dw(6, 40), 72, true);
        mailbox(&mut st.cv, &st.l, 30.0, st.gy as f32, 1.0, 1.0);
        mailbox(&mut st.cv, &st.l, 70.0, st.gy as f32, 0.0, 0.5);
        thermo(&mut st.cv, &st.l, 110.0, (st.gy - 34) as f32, 0.97, 3.0, 0.0, false);
        out("r8_night_props", &st);
    }

    // ---- unit tests
    #[test]
    fn look_of_is_stable_and_spread() {
        let a = look_of("build-18");
        let b = look_of("build-18");
        assert_eq!((a.body_name, a.leaf, a.extra, a.size, a.phase), (b.body_name, b.leaf, b.extra, b.size, b.phase));
        let mut hues = std::collections::HashSet::new();
        let mut leaves = std::collections::HashSet::new();
        let mut extras = std::collections::HashSet::new();
        let mut petals = std::collections::HashSet::new();
        for i in 0..300 {
            let k = look_of(&format!("lr{i}-s{}", i % 5));
            hues.insert(k.body_name);
            leaves.insert(k.leaf.name());
            extras.insert(k.extra.name());
            petals.insert(k.petal.map(|v| v as u32));
            assert!((0.96..=1.04).contains(&k.size) && (0.0..100.0).contains(&k.phase));
        }
        assert_eq!((hues.len(), leaves.len(), extras.len(), petals.len()), (5, 5, 5, 5));
    }

    #[test]
    fn every_pose_builds_and_wears_one_outline() {
        for night in [false, true] {
            let l = {
                let mut l = Light::new(rig(night), 200.0, 60.0);
                l.sx = -80.0;
                l.sy = -40.0;
                l
            };
            let feet = [Feet::Stand, Feet::Sit, Feet::Dangle, Feet::Tuck, Feet::Step];
            let faces = [
                None,
                Some(Face::Chill),
                Some(Face::Busy),
                Some(Face::Sweaty),
                Some(Face::Fire),
                Some(Face::Sleep),
                Some(Face::X),
                Some(Face::Joy),
                Some(Face::Happy),
                Some(Face::Strain),
                Some(Face::Wow),
                Some(Face::Look),
            ];
            let mut n = 0;
            for (si, state) in [State::Run, State::Stall, State::Done, State::Wilt].into_iter().enumerate() {
                for stage in 0..5u8 {
                    for heat in 0..4u8 {
                        for id in ["lr0-s1", "build-18", "lr6-s2", "e2e-5", "lr3-s1", "docs-2", "api-11", "x"] {
                            let k = n + si;
                            n += 1;
                            let pose = Pose {
                                feet: feet[k % 5],
                                face: faces[k % faces.len()],
                                sq: [0.0, 0.55, -0.3][k % 3],
                                lean: [0.0, 1.0, -1.0][k % 3],
                                bend: [0.0, 3.0, -2.0][(k / 3) % 3],
                                blink: k % 4 == 0,
                                cap: [1.0, 0.5, 0.0][(k / 5) % 3],
                                cap_lag: [0.0, 1.0][k % 2],
                                look: if k % 5 == 0 { Some((1.0, -1.0)) } else { None },
                                dir: if k % 2 == 0 { 1.0 } else { -1.0 },
                                flower_t: if k % 7 == 0 { 0.0 } else { 1.0 },
                                emerge: if k % 6 == 0 { Some(0.3) } else { None },
                                ..Pose::default()
                            };
                            let (s, info, _) = sprout_spr(&l, 60.0, 80.0, &run_of(id, stage, state, heat), &pose, Some([90.0, 120.0, 60.0]));
                            assert!(info.rx > 8.0 && s.solid.len() > 100);
                            // a single 1-px ring: the boundary (silhouette pixels touching air) is all outline,
                            // so each boundary pixel touches an interior pixel, and no interior pixel touches air
                            let air = |x: i32, y: i32| !s.solid.contains_key(&(x, y));
                            let near = [(1, 0), (-1, 0), (0, 1), (0, -1)];
                            for &(x, y) in s.solid.keys() {
                                let edge = near.iter().any(|&(dx, dy)| air(x + dx, y + dy));
                                // (a cap fading by dither is the one exception: its ring dissolves with it)
                                if edge && pose.cap >= 1.0 {
                                    let has_inner = near.iter().any(|&(dx, dy)| {
                                        let (qx, qy) = (x + dx, y + dy);
                                        !air(qx, qy) && !near.iter().any(|&(ex, ey)| air(qx + ex, qy + ey))
                                    });
                                    assert!(has_inner, "outline pixel ({x},{y}) of {id} {state:?} stage {stage} has no body behind it");
                                }
                            }
                        }
                    }
                }
            }
            assert!(n > 600);
        }
    }

    #[test]
    fn props_build_without_panicking() {
        let mut l = Light::new(rig(false), 200.0, 60.0);
        l.sx = -80.0;
        l.sy = -40.0;
        let mut cv = BufF::new(120, 90);
        for (g, r) in [(0.0, 0.0), (0.2, 0.0), (1.0, 1.0)] {
            raincloud(&mut cv, &l, 30.0, 20.0, 1.7, g, r);
            puddle(&mut cv, &l, 30.0, 60.0, g);
        }
        for f in [0.0, 0.5, 1.0] {
            mailbox(&mut cv, &l, 60.0, 80.0, f, f);
        }
        thermo(&mut cv, &l, 90.0, 20.0, 0.0, 0.0, 0.0, false);
        thermo(&mut cv, &l, 90.0, 20.0, 1.0, 3.0, 0.0, false);
        flames(&mut cv, 3.3, 20.0, 40.0, 7);
        zz(&mut cv, &l, 10.0, 10.0, 0.5, false);
        bee(&mut cv, &l, 50.0, 50.0, 0.1, -1.0, Some(PETAL));
    }
}
