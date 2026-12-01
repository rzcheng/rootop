//! HD (beta) on fire: the Sky Garden's hellscape at the top strain level.
//!
//! The fire layer (`world::Builder` at strain level 3) is built and crossfaded like any other:
//! a plum-black to crimson sky, a big distant volcano poking up out of the cloud sea (its cone
//! baked), the cloud sea lit red from below with glowing seams where the fire under it shows
//! through, lava falls off the islets, and the island and the Guardian charred (glowing cracks,
//! coals, a lava field at its foot). The build records what moves later (`Fire`).
//!
//! What moves (`scene::moving_world`, from the scene's eased `Ramp`): fire light glowing up
//! behind the cloud skyline, the volcano's lava (rills, crater, a fountain) and its ash plume
//! drifting across the black sun, the corona, the seams' pulse, the cracks and coals, the pond
//! turning into a lava lake, its lavafall, the burners' light on the soil and embers.
//!
//! The head fires (`flame_spr`, `fire_light`) are the characters' own: one flame with three
//! tongues growing out of the stem, in the sprites' outline, lighting the sprout it grows from.
//!
//! Everything is a function of its inputs and the world clock: colour pulses step at 4 Hz, poses
//! hold 0.25 s, and nothing moves more than a pixel a frame at 16 fps.
use super::px::*;
use super::world::{Geo, Layer, Owner};
use std::collections::HashMap;

// ---------------------------------------------------------------- palettes (stepped tones)
/// the fire sky: plum-black to crimson
const HELL_SKY: [(f32, Rgb); 4] = [(0.0, hx(0x14040c)), (0.4, hx(0x2a0810)), (0.75, hx(0x4a0d14)), (1.0, hx(0x9a2818))];
/// the cloud sea lit from below: dark ash tops to ember-lit undersides
const UNDER: [Rgb; 5] = [hx(0x1c0a10), hx(0x2e0e14), hx(0x4c1416), hx(0x7c2218), hx(0xb43c1a)];
/// glowing seams: the fire under the clouds seen through the gaps
const SEAM: [Rgb; 4] = [hx(0xa82a14), hx(0xe8501c), hx(0xff8e26), hx(0xffcc62)];
const CHAR: [Rgb; 4] = [hx(0x120a0b), hx(0x1e110f), hx(0x2c1812), hx(0x3e2016)];
const COAL: [Rgb; 4] = [hx(0x0e0a0c), hx(0x1a1214), hx(0x281c1c), hx(0x3a2824)];
pub const LAVA: [Rgb; 4] = [hx(0x6a1410), hx(0xc8321a), hx(0xff7a20), hx(0xffcc5e)];
/// the volcano: dark plum basalt, distant
const BASALT: [Rgb; 4] = [hx(0x1a0c14), hx(0x26111a), hx(0x341820), hx(0x462026)];
/// the ash plume: ash tones, then lit from below
const PLUME: [Rgb; 7] = [hx(0x170c10), hx(0x231318), hx(0x331a1e), hx(0x4a2222), hx(0x76301e), hx(0xa8421c), hx(0xdc6a1e)];
/// the head fires: deep red, red, orange, yellow, white-hot core
pub const FL: [Rgb; 5] = [hx(0x9a1e16), hx(0xdc3a1c), hx(0xff7e22), hx(0xffc43e), hx(0xfff2c4)];
/// the flames' ink (the sprites' outline, warm)
const FINK: Rgb = hx(0x2c0806);
const RIM_IN: Rgb = hx(0xffc070);
const RIM_OUT: Rgb = hx(0xe0582a);
const CHAR_LEAF: [Rgb; 4] = [hx(0x24120c), hx(0x3a1c10), hx(0x562812), hx(0x7a3814)];

/// What each pixel of the fire layer is (what the frames may paint over).
pub const C_OTHER: u8 = 0;
pub const C_SKY: u8 = 1;
pub const C_SEA: u8 = 3;
pub const C_SUN: u8 = 4;
pub const C_VOLC: u8 = 5;

#[cfg(test)]
thread_local! {
    /// tests: the plume's puffs, the volcano's bombs, embers and sparks this frame (x, y, reach):
    /// they move, and the pop check leaves them be as it leaves the characters be
    pub static MOVERS: std::cell::RefCell<Vec<(f32, f32, f32)>> = const { std::cell::RefCell::new(vec![]) };
}

fn tone(l: f32, lo: f32, hi: f32) -> usize {
    (((l - lo) / (hi - lo)) * 4.0).clamp(0.0, 3.0) as usize
}
/// slow colour pulses step at 4 Hz
fn tb(t: f64) -> f64 {
    (t * 4.0).floor() / 4.0
}
fn frac(x: f64) -> f32 {
    (x - x.floor()) as f32
}
fn sn(x: f64) -> f32 {
    x.sin() as f32
}
const PI: f32 = std::f32::consts::PI;

/// What the fire layer keeps for the frames.
#[derive(Clone, Debug, Default)]
pub struct Fire {
    /// per pixel: sky, sea, sun, the volcano's cone, or anything else (`C_*`)
    pub cls: Vec<u8>,
    /// the cloud sea's glowing seams (x, y, tone)
    pub seams: Vec<(i32, i32, u8)>,
    /// the Guardian's glowing cracks and the lava field at its foot (x, y, crack)
    pub cracks: Vec<(i32, i32, u8)>,
    /// coals in the grass lip and the crown
    pub coals: Vec<(i32, i32)>,
    pub volc: Option<Volc>,
    /// per column: the cloud sea's skyline (the fire glows up behind it)
    pub sea_top: Vec<i32>,
    /// the black sun, when it is in open sky
    pub sun: Option<(f32, f32)>,
}

/// The volcano: big and distant, its peak near the top of the sky.
#[derive(Clone, Debug)]
pub struct Volc {
    pub vx: f32,
    pub peak: f32,
    pub hgt: f32,
    crater_hw: f32,
    /// lava rills: (x, y, how far down the rill 0..1)
    rills: Vec<(i32, i32, f32)>,
    crater: Vec<(i32, i32)>,
    /// the plume's path (a quadratic curve from the crater) and its length
    path: [(f32, f32); 3],
    len: f32,
}

/// The fire's eased states (the scene's): how far the fire is in, the pond simmering and turned
/// to lava, the volcano awake, and when (world clock) its plume began.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ramp {
    pub k: f32,
    pub simmer: f32,
    pub lava: f32,
    pub wake: f32,
    pub plume_t0: f64,
}

// ---------------------------------------------------------------- the build
/// The fire sky: the rows `y0..y1` (just drawn) pulled toward plum-black and crimson.
pub fn hell_sky<P: Paint>(cv: &mut P, horizon: i32, y0: i32, y1: i32) {
    for y in y0.max(0)..y1.min(cv.h()) {
        let u = cl(y as f32 / (horizon + 6).max(1) as f32);
        let j = HELL_SKY.iter().rposition(|s| s.0 <= u).unwrap_or(0).min(2);
        let (a, b) = (HELL_SKY[j], HELL_SKY[j + 1]);
        let target = mix(a.1, b.1, (u - a.0) / (b.0 - a.0));
        for x in 0..cv.w() {
            let c = cv.read(x, y);
            cv.put(x, y, mix(c, target, 0.65));
        }
    }
}

fn bez(p: &[(f32, f32); 3], u: f32) -> (f32, f32) {
    let (a, b, c) = ((1.0 - u) * (1.0 - u), 2.0 * u * (1.0 - u), u * u);
    (a * p[0].0 + b * p[1].0 + c * p[2].0, a * p[0].1 + b * p[1].1 + c * p[2].1)
}

/// The volcano's place and cone, drawn into the sky (before the cloud sea, the islets, the
/// island and the Guardian, which all stand in front of it). It stands where the sun is not:
/// its silhouette never takes the sun in, its crater stays left of the crown, and its plume
/// bends toward the sun. Its pixels are marked `C_VOLC`.
pub fn volcano(cv: &mut Buf8, g: &Geo, l: &Light, cls: &mut [u8]) -> Option<Volc> {
    let (w, h, hz) = (g.w, g.h, g.horizon);
    let wf = w as f32;
    let sun = (l.sx >= 0.0 && l.sy >= 0.0 && l.sx < wf && l.sy < hz as f32).then_some((l.sx, l.sy));
    // its peak near the top of the sky: about 0.93 of the sky's height
    let mut hgt = (hz as f32 * 0.93).min(hz as f32 - 4.0);
    for _ in 0..4 {
        if hgt < 14.0 {
            return None;
        }
        let peak = hz as f32 - hgt;
        let base_y = hz as f32 + 10.0;
        let hw_base = (hgt * 2.3).min(wf * 0.42);
        let crater_hw = (hgt * 0.07).clamp(3.0, 9.0);
        let hw_at = |y: f32| -> f32 {
            let u = cl((y - peak) / (base_y - peak));
            crater_hw + (hw_base - crater_hw) * (0.72 * u.powf(1.8) + 0.28 * u)
        };
        let ok = |vx: f32| -> bool {
            let clear_sun = match sun {
                Some((sx, sy)) => {
                    let r = 13.0;
                    if sy + r < peak - 2.0 { (vx - sx).abs() > crater_hw + 6.0 } else { (vx - sx).abs() > hw_at(sy + r) + r }
                }
                None => true,
            };
            clear_sun && vx - crater_hw > 34.0 && vx + crater_hw + 6.0 < g.cx0 - 4.0
        };
        // the middle of the sky between the sun and the crown, then outward
        let pref = match sun {
            Some((sx, _)) => ((sx + g.cx0) * 0.5).max(wf * 0.45),
            None => wf * 0.58,
        };
        let best = (0..w).flat_map(|d| [pref + d as f32, pref - d as f32]).find(|&vx| vx > 0.0 && vx < wf && ok(vx));
        let Some(vx) = best.map(f32::round) else {
            hgt *= 0.8;
            continue;
        };
        // the cone: gullies from the crater, a lighter left flank, a little distance haze, the
        // clouds' glow on its foot, crisp edges with one 50% step
        let mut px = vec![];
        for y in (peak as i32).max(0)..=(base_y as i32).min(h - 1) {
            let u = cl((y as f32 - peak) / (base_y - peak));
            let hw = hw_at(y as f32);
            let notch = y == peak as i32;
            for x in ((vx - hw).floor() as i32).max(0)..=((vx + hw).ceil() as i32).min(w - 1) {
                let a = (x as f32 - vx) / hw;
                if a.abs() > 1.0 + 0.5 / hw || notch && (x as f32 - vx).abs() < crater_hw * 0.45 {
                    continue;
                }
                let gully = (a * 6.5 + 0.8 * (u * 3.0 + a * 2.0).sin()).sin();
                let mut t: i32 = if a < -0.55 {
                    2
                } else if a < 0.35 {
                    1
                } else {
                    0
                };
                t += (gully > 0.55) as i32 - (gully < -0.6) as i32;
                let mut c = BASALT[t.clamp(0, 3) as usize];
                c = mix(c, cv.read(x, y.min(hz - 1).max(0)), 0.1 + 0.14 * (1.0 - u));
                let q = (cl((u - 0.55) / 0.45) * 3.0).floor() / 3.0;
                c = mix(c, hx(0x8a2418), 0.55 * q * q);
                if (x as f32 - vx).abs() > hw - 0.5 {
                    c = mix(cv.read(x, y), c, 0.5);
                }
                px.push((x, y, c));
            }
        }
        for &(x, y, c) in &px {
            cv.put(x, y, c);
            cls[(y * w + x) as usize] = C_VOLC;
        }
        // the lava rills: from the crater lip down the flanks, wiggling, one forking
        let mut rills = vec![];
        let rdef: [(f32, f32); 5] = [(-0.62, 0.78), (-0.22, 0.55), (0.12, 0.9), (0.42, 0.62), (0.75, 0.45)];
        for (ri, &(a0, ln)) in rdef.iter().enumerate() {
            let y_end = peak + ln * (base_y - peak) * 0.85;
            let mut lastx = i32::MIN;
            for y in (peak as i32 + 1)..=(y_end as i32) {
                let u = cl((y as f32 - peak) / (base_y - peak));
                let d = (y as f32 - peak) / (y_end - peak);
                let a = a0 * (0.35 + 0.65 * u.sqrt()) * if a0.abs() < 0.3 { 1.0 } else { 0.9 };
                let x = (vx + a * hw_at(y as f32) + 1.4 * (y as f32 * 0.45 + ri as f32 * 2.0).sin()).round() as i32;
                for k in 0..if d < 0.25 { 2 } else { 1 } {
                    rills.push((x + k, y, d));
                }
                if lastx != i32::MIN && (x - lastx).abs() > 1 {
                    rills.push(((x + lastx) / 2, y, d));
                }
                lastx = x;
                if ri == 2 && d > 0.4 {
                    rills.push(((x as f32 + (d - 0.4) * 14.0).round() as i32, y, d));
                }
            }
        }
        let on_cone = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && cls[(y * w + x) as usize] == C_VOLC;
        rills.retain(|&(x, y, _)| on_cone(x, y));
        let mut crater = vec![];
        for x in (vx - crater_hw) as i32..=(vx + crater_hw) as i32 {
            crater.push((x, peak as i32 + 1));
            if (x as f32 - vx).abs() < crater_hw * 0.45 {
                crater.push((x, peak as i32));
            }
        }
        // the plume bends downwind toward the sun, and drifts across its lower half
        let top = (vx, peak - 1.0);
        let path = match sun {
            Some((sx, sy)) if sy < peak + hgt * 0.3 => {
                let dir = if sx < vx { -1.0 } else { 1.0 };
                [top, (vx + (sx + dir * 30.0 - vx) * 0.3, peak.max(10.0)), (sx + dir * 30.0, sy + 11.0)]
            }
            _ => {
                let dir = if vx > wf * 0.5 { -1.0 } else { 1.0 };
                [top, (vx, (peak - hgt * 0.6).max(4.0)), (vx + dir * hgt * 1.5, (peak - hgt * 0.75).max(2.0))]
            }
        };
        let len = (1..=20).map(|i| (bez(&path, (i - 1) as f32 / 20.0), bez(&path, i as f32 / 20.0))).map(|(p, q)| (q.0 - p.0).hypot(q.1 - p.1)).sum();
        return Some(Volc { vx, peak, hgt, crater_hw, rills, crater, path, len });
    }
    None
}

/// The cloud sea lit from below (the pixels that changed since `before`, the sky and the
/// volcano, are the sea): its lobes' tops go dark ash, their undersides glow, and where a lobe's
/// top rose over the one behind, the fire under the clouds shows through a glowing seam. Marks
/// the sea `C_SEA` and returns the seams.
pub fn sea_from_below(cv: &mut Buf8, before: &[[u8; 3]], cls: &mut [u8], horizon: i32) -> Vec<(i32, i32, u8)> {
    let (w, h) = (cv.w, cv.h);
    let ix = |x: i32, y: i32| (y * w + x) as usize;
    for (i, c) in cls.iter_mut().enumerate() {
        if cv.px[i] != before[i] {
            *c = C_SEA;
        }
    }
    let src = cv.px.clone();
    let lum8 = |i: usize| lum([src[i][0] as f32, src[i][1] as f32, src[i][2] as f32]);
    let mut seams = vec![];
    let mut is_seam = vec![false; cls.len()];
    for y in 0..h {
        for x in 0..w {
            let i = ix(x, y);
            if cls[i] != C_SEA {
                continue;
            }
            let l = lum8(i);
            let depth = cl((y - horizon) as f32 / (h - horizon).max(1) as f32);
            let up_ok = y > 0 && matches!(cls[ix(x, y - 1)], C_SEA | C_SKY | C_VOLC);
            let la = if y > 0 { lum8(ix(x, y - 1)) } else { l };
            if up_ok && l - la > 0.085 {
                let s0 = (depth > 0.4) as u8;
                cv.put(x, y, SEAM[s0 as usize]);
                seams.push((x, y, s0));
                is_seam[i] = true;
            } else {
                // inverted: what was lit from above is now the dark top; hazed toward the far line
                let c = mix(UNDER[3 - tone(l, 0.06, 0.46)], HELL_SKY[2].1, 0.45 * (1.0 - depth).powi(3));
                cv.put(x, y, c);
            }
        }
    }
    for &(x, y, s0) in &seams {
        // the far lobe's underside over a seam catches the glow; the near lobe's top under it
        // is a dark silhouette
        for (d, k) in [(1, 0.55f32), (2, 0.3)] {
            if y - d >= 0 && cls[ix(x, y - d)] == C_SEA && !is_seam[ix(x, y - d)] {
                let c = cv.read(x, y - d);
                cv.put(x, y - d, mix(c, UNDER[4], k * if s0 > 0 { 1.0 } else { 0.7 }));
            }
        }
        if y + 1 < h && cls[ix(x, y + 1)] == C_SEA && !is_seam[ix(x, y + 1)] {
            let c = cv.read(x, y + 1);
            cv.put(x, y + 1, mix(c, UNDER[0], 0.5));
        }
    }
    seams
}

/// The island and the Guardian charred (the pixels that changed since `before`, the sky, the
/// sea and the volcano, are the island, the islets and the tree; drawn before the vignette and
/// the crown's marks, which keep their colours): charred grass with an ember lip, the fire's
/// light on the underside, charcoal bark, darkened leaves with coals, glowing cracks down the
/// trunk and a lava field at its foot. Returns (cracks, coals).
#[allow(clippy::type_complexity)]
pub fn char_island(
    cv: &mut Buf8,
    before: &[[u8; 3]],
    cls: &mut [u8],
    g: &Geo,
    owner: &Owner,
    trunk: (i32, &[(f32, f32)]),
) -> (Vec<(i32, i32, u8)>, Vec<(i32, i32)>) {
    let (w, h) = (g.w, g.h);
    let ix = |x: i32, y: i32| (y * w + x) as usize;
    let mask: Vec<bool> = cv.px.iter().zip(before).map(|(a, b)| a != b).collect();
    for (c, &m) in cls.iter_mut().zip(&mask) {
        if m {
            *c = C_OTHER;
        }
    }
    let other = |i: usize| mask[i];
    let src = cv.px.clone();
    let at = |i: usize| [src[i][0] as f32, src[i][1] as f32, src[i][2] as f32];
    let pond = g.spots.pond;
    let in_pond = |x: i32| pond.is_some_and(|(a, b)| x >= a - 4 && x <= b + 4);
    let mut coals = vec![];
    for x in 0..w {
        let sy = g.surf[x as usize].round() as i32;
        let un = g.under[x as usize].round() as i32;
        if !in_pond(x) {
            let mut first = true;
            for y in (sy - 9).max(0)..=(sy + 2).min(h - 1) {
                let i = ix(x, y);
                if !other(i) {
                    continue;
                }
                if first {
                    first = false;
                    if hs(x as f32, 3.3) < 0.16 {
                        cv.put(x, y, SEAM[1]);
                        coals.push((x, y));
                    } else {
                        cv.put(x, y, hx(0x5a1c12));
                    }
                } else {
                    cv.put(x, y, CHAR[tone(lum(at(i)), 0.1, 0.6)]);
                }
            }
        }
        for y in (sy + 3).max(0)..=(un + 12).min(h - 1) {
            let i = ix(x, y);
            if !other(i) {
                continue;
            }
            let mut c = at(i);
            if c[1] > c[0] && c[1] > c[2] {
                c = CHAR[tone(lum(c), 0.1, 0.6)]; // moss, scorched
            }
            let q = (cl(1.0 - (un - y) as f32 / 16.0) * 3.0).ceil() / 3.0;
            cv.put(x, y, mix(c, hx(0xd8481c), 0.5 * q * q));
        }
    }
    // the Guardian: charcoal bark and limbs, darkened leaves with coals in them
    let x0 = (g.cx0 - 8.0).max(0.0) as i32;
    for x in x0..w {
        let sy = g.surf[x as usize].round() as i32;
        for y in 0..(sy - 1).min(h) {
            let i = ix(x, y);
            if !other(i) {
                continue;
            }
            let c = at(i);
            if owner.get(x, y) == 0 {
                cv.put(x, y, COAL[tone(lum(c), 0.06, 0.45)]);
            } else if hs(x as f32 * 0.7, y as f32 * 1.3) < 0.035 {
                cv.put(x, y, SEAM[1]);
                coals.push((x, y));
            } else {
                cv.put(x, y, mix(c, BLACK, 0.25));
            }
        }
    }
    // glowing cracks down the trunk, and a lava field cracking the knoll at its foot
    let mut cracks = vec![];
    let (trunk_top, rows) = trunk;
    let nr = rows.len() as i32;
    if nr > 6 {
        for k in 0..(nr / 10 + 3).min(9) {
            let kf = k as f32;
            let y0 = (hs(kf, 1.1) * nr as f32 * 0.75) as i32;
            let (cx, hw) = rows[y0 as usize];
            let mut x = (cx + (hs(kf, 2.2) - 0.5) * hw * 1.1).round() as i32;
            for j in 0..6 + (hs(kf, 3.3) * 18.0) as i32 {
                let yi = y0 + j;
                if yi >= nr {
                    break;
                }
                let (cx, hw) = rows[yi as usize];
                let st = hs(kf * 7.0 + j as f32, 4.4);
                x += (st > 0.7) as i32 - (st < 0.3) as i32;
                x = x.clamp((cx - hw + 2.0) as i32, ((cx + hw - 2.0) as i32).max((cx - hw + 2.0) as i32));
                let y = trunk_top + yi;
                if y >= 0 && y < h && x >= 0 && x < w && other(ix(x, y)) {
                    cv.put(x, y, LAVA[1]);
                    cracks.push((x, y, k as u8));
                }
            }
        }
    }
    let tx = g.tx as i32;
    for x in (tx - 64).max(0)..(tx + 26).min(w) {
        if in_pond(x) || hs((x / 7) as f32, 9.9) > 0.78 {
            continue;
        }
        let y = g.surf[x as usize].round() as i32 + 1 + (1.4 * (x as f32 * 0.31).sin()).round() as i32;
        for d in 0..if x % 9 == 0 { 3 } else { 1 } {
            let yy = y + d;
            if yy >= 0 && yy < h && other(ix(x, yy)) {
                cv.put(x, yy, LAVA[1]);
                cracks.push((x, yy, 99));
            }
        }
    }
    (cracks, coals)
}

/// The sun's disc (it may be covered by the plume and ringed by the corona) and the sea's
/// skyline per column.
pub fn finish(fire: &mut Fire, g: &Geo, l: &Light) {
    let (w, h, hz) = (g.w, g.h, g.horizon);
    let (sx, sy) = (l.sx, l.sy);
    if sx >= 0.0 && sy >= 0.0 && sx < w as f32 && sy < hz as f32 {
        fire.sun = Some((sx, sy));
        for y in (sy - 11.0) as i32..=(sy + 11.0) as i32 {
            for x in (sx - 11.0) as i32..=(sx + 11.0) as i32 {
                if x >= 0 && y >= 0 && x < w && y < hz && (x as f32 - sx).hypot(y as f32 - sy) <= 10.5 {
                    fire.cls[(y * w + x) as usize] = C_SUN;
                }
            }
        }
    }
    fire.sea_top = (0..w).map(|x| (0..h).find(|&y| fire.cls[(y * w + x) as usize] == C_SEA).unwrap_or(h)).collect();
    // what was covered later (the islets, the island and the Guardian in front of the sea; the
    // sea in front of the volcano's foot) doesn't move
    let cls = &fire.cls;
    let at = |x: i32, y: i32| cls[(y * w + x) as usize];
    fire.seams.retain(|&(x, y, _)| at(x, y) == C_SEA);
    if let Some(v) = fire.volc.as_mut() {
        v.rills.retain(|&(x, y, _)| at(x, y) == C_VOLC);
        v.crater.retain(|&(x, y)| x >= 0 && y >= 0 && x < w && y < h && matches!(at(x, y), C_VOLC | C_SKY));
    }
}

/// A thread fall off an islet, as lava: a glowing ribbon whose bright streaks slide down
/// (colour only), breaking up into drops as it falls.
pub fn lava_thread<P: Paint>(cv: &mut P, f: (f32, f32, f32, i32, f32), t: f64, behind: Option<&dyn Fn(i32, i32) -> bool>) {
    let (x, y0, y1, w, dep) = f;
    let haze = hx(0x4a0d14);
    // (its streaks a half tone brighter: they slide without flicker)
    let (body, edge, hi) = (mix(LAVA[2], haze, dep * 0.6), mix(LAVA[1], haze, dep * 0.6), mix(mix(LAVA[2], LAVA[3], 0.5), haze, dep * 0.4));
    let y1 = y1.min(cv.h() as f32);
    let shift = (t * 18.0).floor() as i32;
    for y in y0 as i32..y1 as i32 {
        let f = (y as f32 - y0) / (y1 - y0).max(1.0);
        for q in 0..w {
            let mut c = if (q == 0 || q == w - 1) && w > 2 { edge } else { body };
            if hs((q + x as i32) as f32, ((y - shift).div_euclid(5)) as f32) < 0.3 && q != 0 && q != w - 1 {
                c = hi;
            }
            if f > 0.75 && hs((q + y) as f32, x) > 1.2 - f || behind.is_some_and(|b| b((x + q as f32).round() as i32, y)) {
                continue;
            }
            cv.p(x + q as f32, y as f32, c);
        }
    }
}

// ---------------------------------------------------------------- what moves
/// The fire world's motion for a frame (`tw` the world clock, `burners` where the head fires
/// burn: their light on the soil).
#[allow(clippy::too_many_arguments)]
pub fn world<P: Paint>(cv: &mut P, layer: &Layer, f: &Fire, r: &Ramp, tw: f64, burners: &[(f32, f32)], calm: bool) {
    let g = &layer.geo;
    let k = r.k;
    let (w, h, hz) = (g.w, g.h, g.horizon);
    // (it reads and writes the canvas by the layer's size: only ever onto a canvas that size)
    if f.cls.len() != (w * h) as usize || cv.w() != w || cv.h() != h {
        return;
    }
    let ix = |x: i32, y: i32| (y * w + x) as usize;
    let is = |x: i32, y: i32, a: u8, b: u8| x >= 0 && y >= 0 && x < w && y < h && matches!(f.cls[ix(x, y)], c if c == a || c == b);
    let tq = tb(tw);
    if k > 0.0 {
        // heat shimmer over the far line: soft bands drifting up (colour only, 4 Hz)
        for y in (hz - 40).max(0)..(hz - 2).max(0) {
            let a = 0.05 * k * cl((sn(y as f64 * 0.35 - tq * 1.4) - 0.3) / 0.7);
            if a < 0.008 {
                continue;
            }
            for x in 0..w {
                if f.cls[ix(x, y)] == C_SKY {
                    cv.add(x as f32, y as f32, ORG, a);
                }
            }
        }
        // the fire under the clouds glows up behind their skyline: tongues of light, not a wall
        let scale = cl((g.gy - hz) as f32 / 50.0).max(0.45) * k;
        for x in 0..w {
            let base = f.sea_top[x as usize];
            if base >= h {
                continue;
            }
            let xf = x as f64;
            let n = ((12.0 + 6.0 * sn(xf * 0.061 + tw * 0.7) + 3.5 * sn(xf * 0.17 - tw * 1.05) + 1.5 * sn(xf * 0.41 + tw * 0.5)) * scale).round() as i32;
            for j in 0..n {
                let y = base - j;
                if y < 0 || f.cls[ix(x, y)] != C_SKY {
                    continue;
                }
                let q = ((1.0 - j as f32 / n.max(1) as f32) * 4.0).floor() / 4.0;
                let c = cv.read(x, y);
                cv.put(x, y, mix(c, mix(hx(0x8a1c12), hx(0xff8a2a), q), (0.18 + 0.5 * q * q) * k));
            }
        }
    }
    // the volcano's lava: rills, the crater, its glow, a fountain
    if let Some(v) = &f.volc
        && r.wake > 0.0
    {
        let wake = r.wake;
        // (the rills come in from the crater down as it wakes, each pixel fading in)
        for &(x, y, d) in &v.rills {
            let a = cl((wake * 1.2 - d) * 5.0);
            if a <= 0.0 {
                continue;
            }
            // pulses of brighter lava slide down them (colour only, smooth)
            let b = 0.5 + 0.5 * sn((d as f64 * 2.2 - tw * 0.3) * std::f64::consts::TAU);
            let hot = mix(LAVA[1], mix(LAVA[2], LAVA[3], 0.45), b * (1.0 - sm(0.8, 1.0, d)));
            let c = cv.read(x, y);
            cv.put(x, y, mix(c, hot, a));
        }
        let hot = 0.5 + 0.5 * sn(tw * 1.7);
        for &(x, y) in &v.crater {
            let c = cv.read(x, y);
            cv.put(x, y, mix(c, mix(LAVA[2], LAVA[3], hot), cl(wake * 1.5)));
        }
        let (cx, cy) = (v.vx, v.peak);
        let gr = (v.hgt * 0.3).max(8.0);
        let ga = (0.18 + 0.06 * sn(tq * 1.7)) * wake;
        for yy in (cy - gr) as i32..(cy + 3.0) as i32 {
            for xx in (cx - gr) as i32..=(cx + gr) as i32 {
                let d = (xx as f32 - cx).hypot(yy as f32 - cy) / gr;
                if d < 1.0 && is(xx, yy, C_SKY, C_VOLC) {
                    cv.add(xx as f32, yy as f32, hx(0xff6a20), ga * (1.0 - d) * (1.0 - d));
                }
            }
        }
    }
    // the corona round the black sun breathes
    if let Some((sx, sy)) = f.sun
        && k > 0.0
    {
        let p = 0.5 + 0.5 * sn(tq * 1.2);
        for dy in -14..=14 {
            for dx in -14..=14 {
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                let (x, y) = (sx.round() as i32 + dx, sy.round() as i32 + dy);
                if !is(x, y, C_SKY, C_SUN) {
                    continue;
                }
                let c = cv.read(x, y);
                if (9.6..11.0).contains(&d) {
                    cv.put(x, y, mix(c, mix(hx(0xff7a2a), hx(0xffd070), p), k));
                } else if (11.0..13.0).contains(&d) {
                    cv.put(x, y, mix(c, hx(0xb02a14), 0.5 * k));
                }
            }
        }
    }
    // the ash plume: puffs rise from the crater along the wind's curve at 14 px/s, growing as
    // they go, each with two smaller lobes on its upper side (billows), lit from below (bright
    // near the crater, ash higher up), thinning out as they drift across the sun
    if let Some(v) = &f.volc
        && r.wake > 0.0
    {
        let per = (v.len / 14.0) as f64;
        let n = ((v.len / 8.0).ceil() as i32).max(6);
        let mut puffs: Vec<(f32, f32)> = (0..n)
            .filter_map(|i| {
                let q = tw / per + i as f64 / n as f64;
                let u = frac(q);
                (tw - u as f64 * per >= r.plume_t0).then_some((u, i as f32 + n as f32 * q.floor() as f32))
            })
            .collect();
        puffs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (r0, r1) = (2.5 + 0.06 * v.hgt, (0.15 * v.hgt + 3.0).min(14.0));
        for (u, id) in puffs {
            let (px, py) = bez(&v.path, u);
            // (born small and faint in the crater, growing as it rises: nothing pops)
            let rr = (r0 + (r1 - r0) * u.powf(0.7)) * (1.0 - 0.3 * sm(0.75, 1.0, u)) * (0.2 + 0.8 * sm(0.0, 0.12, u));
            let (px, py) = (px + (hs(id, 7.7) - 0.5) * rr * 0.9, py + (hs(id, 5.3) - 0.5) * rr * 0.7);
            let rad = rr * (0.75 + 0.5 * hs(id, 3.1));
            // (small where it is near the top of the window: it never leaves it)
            let rad = rad.min((py - 1.0) / 1.15).max(0.5);
            #[cfg(test)]
            MOVERS.with(|m| m.borrow_mut().push((px, py, rad * 1.4)));
            let lobes = [
                (0.0f32, 0.0f32, rad),
                ((hs(id, 1.3) - 0.5) * rad * 1.3, -rad * 0.45, rad * (0.45 + 0.2 * hs(id, 2.9))),
                ((hs(id, 4.1) - 0.5) * rad * 1.3, -rad * 0.3, rad * (0.4 + 0.2 * hs(id, 6.2))),
            ];
            let a = (1.0 - sm(0.6, 1.0, u)) * (0.15 + 0.85 * sm(0.0, 0.1, u));
            let ri = (rad * 1.3).ceil() as i32;
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    let (fx, fy) = (dx as f32, dy as f32);
                    if !lobes.iter().any(|&(lx, ly, lr)| (fx - lx).powi(2) + (fy - ly).powi(2) <= lr * lr) {
                        continue;
                    }
                    let (x, y) = (px.round() as i32 + dx, py.round() as i32 + dy);
                    if !(is(x, y, C_SKY, C_SUN) || is(x, y, C_VOLC, C_VOLC)) {
                        continue;
                    }
                    // (lit from below: brighter low in each puff and near the crater, in one smooth
                    // ramp over the whole plume, so puffs sliding over each other don't flash)
                    let hp = cl(1.0 - (v.peak + 6.0 - y as f32) / (0.6 * v.hgt));
                    let lit = 0.18 * (fy / rad).max(-1.0) + 1.15 * hp * hp - 0.04 * fx / rad - 0.05;
                    let c = plume_col(lit * 4.0 + 1.6);
                    if a >= 1.0 {
                        cv.put(x, y, c);
                    } else {
                        // the thinning tail: translucent
                        let cur = cv.read(x, y);
                        cv.put(x, y, mix(cur, c, 0.85 * a));
                    }
                }
            }
        }
    }
    // the volcano's fountain and its bombs, in front of the plume
    if let Some(v) = &f.volc
        && r.wake > 0.0
    {
        let wake = r.wake;
        let (cx, cy) = (v.vx, v.peak);
        if wake > 0.3 {
            // a lava fountain over the crater (its shape held, its glow breathing: colour only)
            // and bombs arcing out (never out of the window)
            let fs = (v.crater_hw * 0.9).clamp(2.0, 6.0) * cl((wake - 0.3) / 0.5);
            let m = fire_tones(0, fs * 1.6, fs * 0.55, Some([(-fs * 0.8, 0.0), (fs * 0.8, 0.0)]), 99.0, (fs * 0.35).max(1.0), false);
            let breathe = 0.5 + 0.5 * sn(tw * 2.3);
            for (&(x, y), &t) in &m {
                let (xx, yy) = (cx.round() as i32 + x, cy.round() as i32 + y);
                if is(xx, yy, C_SKY, C_VOLC) {
                    let c = cv.read(xx, yy);
                    let tc = mix(FL[(t as usize).min(3)], FL[(t as usize + 1).min(3)], breathe);
                    cv.put(xx, yy, mix(c, tc, cl((wake - 0.3) / 0.5)));
                }
            }
            let up = (v.hgt * 0.12).min(cy - 4.0).max(0.0);
            for i in 0..4 {
                let u = frac(tw / 2.4 + i as f64 / 4.0);
                let sd = (i as f32 - 1.5) / 1.5;
                let (x, y) = (cx + sd * u * v.hgt * 0.18, cy - 2.0 - (u * PI).sin() * up + u * u * 4.0);
                #[cfg(test)]
                MOVERS.with(|m| m.borrow_mut().push((x, y, 2.0)));
                if is(x.round() as i32, y.round() as i32, C_SKY, C_VOLC) {
                    let (c, a) = (mix(LAVA[3], LAVA[1], u), sm(0.0, 0.12, u) * (1.0 - u) * wake);
                    cv.pa(x, y, c, a);
                    if u < 0.5 {
                        cv.pa(x + 1.0, y, c, a);
                    }
                }
            }
        }
    }
    if k > 0.0 {
        // the seams pulse in a slow travelling wave (colour only)
        for &(x, y, s0) in &f.seams {
            let v = cl((sn(x as f64 * 0.045 + y as f64 * 0.15 - tw * 1.1) - 0.2) / 0.8);
            let s0 = s0 as usize;
            let c = cv.read(x, y);
            cv.put(x, y, mix(c, mix(SEAM[s0 + 1], SEAM[s0 + 2], v), v * k));
        }
        // the Guardian's cracks glow and its coals flicker (held 0.25 s)
        for &(x, y, kk) in &f.cracks {
            let v = 0.5 + 0.5 * sn(tw * 1.3 + y as f64 * 0.21 + kk as f64);
            let c = cv.read(x, y);
            cv.put(x, y, mix(c, mix(LAVA[2], LAVA[3], v), v * k));
        }
        for (i, &(x, y)) in f.coals.iter().enumerate() {
            let v = 0.5 + 0.5 * sn(tw * (1.1 + hs(i as f32, 1.0) as f64) + i as f64 * 2.3);
            let c = cv.read(x, y);
            cv.put(x, y, mix(c, SEAM[2], v * k));
        }
    }
    // the pond: a lava lake
    if let Some((x0, x1)) = g.spots.pond
        && r.lava > 0.0
    {
        lava_lake(cv, g, f, x0, x1, tw, r.lava, calm);
    }
    if k > 0.0 {
        // the head fires light the soil round them (flickering at 4 Hz)
        let fl = 0.88 + 0.12 * sn(tq * 5.3) * sn(tq * 3.1);
        for &(bx, gy) in burners {
            for y in (gy as i32 - 1)..(gy as i32 + 5) {
                for dx in -13i32..=13 {
                    let gl = 1.0 - (dx.abs() as f32 + (y as f32 - gy + 1.0).max(0.0) * 1.6) / 13.0;
                    if gl > 0.0 {
                        cv.add(bx + dx as f32, y as f32, ORG, 0.3 * gl * fl * k);
                    }
                }
            }
        }
        // embers rising off the sea and the meadow, and sparks lifting off the crown
        for e in 0..((w * h) / 3500).max(14) {
            let ef = e as f32;
            let per = 8.0 + 6.0 * hs(ef, 2.0) as f64;
            let u = frac(tw / per + hs(ef, 3.0) as f64);
            let x = hs(ef, 1.0) * w as f32 + 2.5 * sn(tw * 0.7 + e as f64) + u * 6.0;
            let y = h as f32 - 6.0 - hs(ef, 4.0) * h as f32 * 0.4 - u * per as f32 * 12.0;
            let a = sm(0.0, 0.1, u) * (1.0 - sm(0.6, 1.0, u)) * k;
            #[cfg(test)]
            MOVERS.with(|m| m.borrow_mut().push((x, y, 2.0)));
            cv.pa(x, y, mix(hx(0xffd070), hx(0xe2481c), u), a);
            if e % 5 == 0 {
                for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    cv.pa(x + dx, y + dy, hx(0xb0301a), a * 0.5);
                }
            }
        }
        let top = &layer.crown_top;
        if !top.is_empty() {
            for e in 0..8 {
                let ef = e as f32 + 50.0;
                let per = 6.0 + 3.0 * hs(ef, 2.0) as f64;
                let u = frac(tw / per + hs(ef, 3.0) as f64);
                let (cx, cy) = top[((hs(ef, 7.0) * top.len() as f32) as usize).min(top.len() - 1)];
                let (x, y) = (cx as f32 + 2.0 * sn(tw * 0.9 + e as f64), cy as f32 - u * per as f32 * 6.0);
                #[cfg(test)]
                MOVERS.with(|m| m.borrow_mut().push((x, y, 2.0)));
                cv.pa(x, y, mix(hx(0xffd070), hx(0xe2481c), u), sm(0.0, 0.1, u) * (1.0 - sm(0.5, 1.0, u)) * k);
            }
        }
    }
}

/// The plume's colour at a (fractional) step of its ramp.
fn plume_col(i: f32) -> Rgb {
    let i = i.clamp(0.0, 6.0);
    let j = (i as usize).min(5);
    mix(PLUME[j], PLUME[j + 1], i - j as f32)
}

/// The pond's basin (as `world::pond` digs it): the surface row and each column's depth.
fn basin(g: &Geo, x0: i32, x1: i32) -> (i32, impl Fn(i32) -> i32) {
    let y = g.surf_at((x0 + x1) as f32 / 2.0) as i32 + 1;
    (y, move |x: i32| {
        let u = (x as f32 + 0.5 - (x0 + x1) as f32 / 2.0) / ((x1 - x0) as f32 / 2.0);
        (9.0 * (1.0 - u.abs().powf(2.5)).max(0.0).sqrt()) as i32
    })
}

/// The lava lake over the pond's water (`lv` 0..1: how far the change has come): it fills with
/// glow from the bottom up, a crust forms on top (plates drifting toward the fall at 2 px/s,
/// glowing cracks between), bubbles swell and pop, and the banks and the air over it are lit.
#[allow(clippy::too_many_arguments)]
fn lava_lake<P: Paint>(cv: &mut P, g: &Geo, f: &Fire, x0: i32, x1: i32, tw: f64, lv: f32, calm: bool) {
    let (w, h) = (g.w, g.h);
    let tq = tb(tw);
    let (py, depth) = basin(g, x0, x1);
    let crust_a = cl((lv - 0.6) / 0.35);
    let drift = (tw * 2.0).floor() as i32;
    for x in x0..x1 {
        let d = depth(x);
        for kk in 0..=d {
            let y = py + kk;
            if y < 0 || y >= h {
                continue;
            }
            let fr = kk as f32 / d.max(1) as f32;
            let a = cl((lv - (1.0 - fr) * 0.5) * 2.6);
            if a <= 0.0 {
                continue;
            }
            let mut t: usize = if fr < 0.3 {
                3
            } else if fr < 0.7 {
                2
            } else {
                1
            };
            if sn(x as f64 * 0.45 + kk as f64 * 0.9 - tq * 0.9) > 0.72 {
                t = (t + 1).min(3);
            }
            let mut c = LAVA[t];
            if kk <= 1 && crust_a > 0.0 {
                let q = x - drift;
                let (pi, pk) = (q.div_euclid(7) as f32, q.rem_euclid(7));
                let gap = pk == 0 || (pk == 4 && hs(pi, 2.0) < 0.4);
                if !gap && (kk == 0 || hs(pi, 5.0) < 0.65) {
                    let ct = if kk == 0 && (pk == 1 || pk == 6) {
                        hx(0x6a2414)
                    } else if kk == 0 {
                        hx(0x3a1410)
                    } else {
                        hx(0x1e0a0a)
                    };
                    c = mix(c, ct, crust_a);
                } else if gap {
                    c = mix(c, hx(0xffe48a), crust_a);
                }
            }
            let cur = cv.read(x, y);
            cv.put(x, y, mix(cur, c, a));
        }
    }
    // bubbles: swell over four poses (0.25 s each), pop with a spark, then rest
    if lv > 0.5 && !calm {
        let a = cl((lv - 0.5) * 2.0);
        for b in 0..3 {
            let bf = b as f32;
            let per = 2.2 + 0.4 * bf as f64;
            let u = frac(tw / per + bf as f64 * 0.37);
            let ph = (u * per as f32 / 0.25) as i32;
            let bx = x0 + ((0.25 + 0.25 * bf) * (x1 - x0) as f32) as i32;
            let px: &[(i32, i32, Rgb)] = match ph {
                0 => &[(0, 0, LAVA[3])],
                1 => &[(-1, 0, LAVA[3]), (0, 0, LAVA[3]), (1, 0, LAVA[3]), (0, -1, LAVA[2])],
                2 => &[
                    (-1, -1, LAVA[2]),
                    (0, -1, hx(0x4a1a12)),
                    (1, -1, LAVA[2]),
                    (-1, 0, LAVA[3]),
                    (0, 0, LAVA[3]),
                    (1, 0, LAVA[3]),
                    (-2, 0, LAVA[2]),
                    (2, 0, LAVA[2]),
                ],
                3 => &[(0, 0, hx(0xfff0b0)), (-1, -2, LAVA[3]), (1, -3, LAVA[3])],
                _ => &[],
            };
            for &(dx, dy, c) in px {
                cv.pa((bx + dx) as f32, (py + dy) as f32, c, a);
            }
        }
    }
    // the banks and the soil round the lake catch its light, and a faint glow over it
    let cy = py as f32 + 2.0;
    let pulse = 0.85 + 0.15 * sn(tq * 1.9);
    for y in (py - 14).max(0)..(py + 14).min(h) {
        for x in (x0 - 18).max(0)..(x1 + 18).min(w) {
            if x >= x0 && x < x1 && y >= py && y <= py + depth(x) {
                continue;
            }
            if y < py && x >= x0 - 6 && x < x1 + 6 {
                let u = ((x as f32 - (x0 + x1) as f32 / 2.0) / ((x1 - x0) as f32 / 2.0 + 6.0)).abs();
                let d = u.hypot((py - y) as f32 / 9.0);
                if d < 1.0 {
                    cv.add(x as f32, y as f32, hx(0xff6a20), 0.16 * (1.0 - d) * (1.0 - d) * lv * pulse);
                }
                continue;
            }
            if f.cls[(y * w + x) as usize] != C_OTHER {
                continue;
            }
            let dxe = if x < x0 {
                (x0 - x) as f32
            } else if x >= x1 {
                (x - x1 + 1) as f32
            } else {
                0.0
            };
            let d = dxe.hypot((y as f32 - cy).max(0.0) * 0.8 + (cy - y as f32).max(0.0) * 1.4) / 16.0;
            if d < 1.0 {
                cv.add(x as f32, y as f32, hx(0xff6a20), 0.42 * (1.0 - d) * (1.0 - d) * lv * pulse);
            }
        }
    }
}

/// The pond's fall as lava (over the water fall; `a` fades it in): the same ribbon in lava
/// tones, streaks sliding down, and a smoke puff lit from below where it meets the clouds.
pub fn lavafall<P: Paint>(cv: &mut P, g: &Geo, fall: (f32, f32, f32, i32), t: f64, a: f32) {
    let (fx, y0, _, w) = fall;
    let bot = g.under_at(fx) + 30.0;
    let y1 = (g.h as f32).min(bot + 30.0);
    let shift = (t * 16.0).floor() as i32;
    for y in y0 as i32 - 1..y1 as i32 {
        let f = (y as f32 - y0) / (bot - y0).max(1.0);
        let out = ((y as f32 - y0) * 0.7).clamp(0.0, 4.0);
        let ww = w + (f > 0.45) as i32 + (f > 0.85) as i32;
        for q in -1..ww + 1 {
            let mut c = if q <= 0 || q >= ww - 1 { LAVA[1] } else { LAVA[2] };
            if q > 0 && q < ww - 1 && hs(q as f32, (y - shift).div_euclid(4) as f32) < 0.3 {
                c = mix(LAVA[2], LAVA[3], 0.5);
            }
            if f > 0.9 && hs((q * 7 + y) as f32, 3.3) < (f - 0.9) * 6.0 {
                continue;
            }
            if q == -1 || q == ww {
                c = mix(LAVA[0], BLACK, 0.3);
            }
            cv.pa(fx + out + q as f32 - (ww - w) as f32 / 2.0, y as f32, c, a);
        }
    }
    let (mx, my) = (fx + 4.0 + w as f32 / 2.0, bot + 26.0);
    for (ox, oy, r) in [(-5.0, 0.0, 4.5f32), (0.0, -2.0, 5.5), (5.0, 0.0, 4.5), (2.0, 3.0, 4.0), (-3.0, 3.0, 3.5)] {
        for yy in -r as i32..=r as i32 {
            for xx in -r as i32..=r as i32 {
                if ((xx * xx + yy * yy) as f32) <= r * r {
                    let c = if (yy as f32) > r * 0.3 {
                        hx(0xb04a1c)
                    } else if (yy as f32) > -r * 0.3 {
                        hx(0x6a2a1e)
                    } else {
                        hx(0x3a2022)
                    };
                    cv.pa(mx + ox + xx as f32, my + oy + yy as f32, c, a);
                }
            }
        }
    }
}

/// The pond simmering (strain 2.2 and up, before it turns): grey-lilac steam wisps rise off it
/// and small bubbles swell and pop on the water (held 0.25 s a pose).
pub fn simmer<P: Paint>(cv: &mut P, g: &Geo, tw: f64, r: &Ramp, calm: bool) {
    let Some((x0, x1)) = g.spots.pond else { return };
    let sa = r.simmer * (1.0 - 0.6 * r.lava);
    if sa <= 0.0 || calm {
        return;
    }
    let sy = g.surf_at((x0 + x1) as f32 / 2.0) + 1.0;
    let span = (x1 - x0) as f32;
    for i in 0..5 {
        let u = frac(tw / 2.0 + i as f64 / 5.0);
        let x = x0 as f32 + span * (0.15 + 0.17 * i as f32) + sn(tw + i as f64) * 1.5;
        let col = mix(mix(hx(0xe8e4ee), hx(0xa89ab0), u), hx(0x7a5a5a), r.lava);
        let dk = mix(hx(0x8a8098), hx(0x4a3a3a), r.lava);
        let (wx, wy) = (x + (u * 6.0 + i as f32).sin() * 1.5, sy - 2.0 - u * 14.0);
        let a = 0.85 * sm(0.0, 0.15, u) * (1.0 - u) * sa;
        for (dx, dy, c) in [(0.0, 0.0, col), (1.0, 0.0, col), (0.0, -1.0, col), (1.0, 1.0, dk), (0.0, 1.0, dk)] {
            cv.pa(wx + dx, wy + dy, c, a);
        }
    }
    let wa = r.simmer * (1.0 - r.lava);
    for i in 0..3 {
        let ph = ((tw / 0.25).floor() as i64 + i * 3).rem_euclid(6);
        let x = x0 as f32 + span * (0.25 + 0.22 * i as f32);
        let px: &[(f32, f32)] = match ph {
            0 => &[(0.0, 0.0)],
            1 => &[(-1.0, 0.0), (0.0, -1.0), (1.0, 0.0)],
            2 => &[(-2.0, -1.0), (2.0, -1.0), (0.0, -2.0)],
            _ => &[],
        };
        for &(dx, dy) in px {
            cv.pa(x + dx, sy + dy, WHITE, 0.9 * wa);
        }
    }
}

// ---------------------------------------------------------------- head fires
/// One tongue of a flame: its base (bottom centre), height, half width and how far its tip sways.
#[derive(Clone, Copy)]
struct Tongue {
    x: f32,
    y: f32,
    h: f32,
    r: f32,
    sway: f32,
}
/// a tongue's half width along it (0 at the base, 1 at the tip): round at the bottom, tapering
fn prof(v: f32) -> f32 {
    if v < 0.28 {
        let q = (0.28 - v) / 0.28;
        (1.0 - q * q).max(0.0).sqrt().max(0.6)
    } else {
        ((1.0 - v) / 0.72).max(0.0).powf(0.85)
    }
}
pub type Tones = HashMap<(i32, i32), u8>;
/// Paint a tongue into a tone map (0 deep red .. 4 white-hot): the tones step in from the edge
/// (nested teardrops), the core only low down, the tip a tone cooler; `cool` takes a tone off.
fn add_tongue(m: &mut Tones, tg: Tongue, cool: i32, core_e: f32) {
    for j in 0..=tg.h.ceil() as i32 {
        let v = j as f32 / tg.h.max(1.0);
        if v > 1.0 {
            break;
        }
        let hw = tg.r * prof(v);
        let cx = tg.x + tg.sway * v.powf(1.6);
        let y = (tg.y - j as f32).round() as i32;
        for x in (cx - hw - 0.5).floor() as i32..=(cx + hw + 0.5).ceil() as i32 {
            let dx = (x as f32 - cx).abs();
            if dx > hw + 0.3 {
                continue;
            }
            let e = (hw - dx).min((tg.h - j as f32) * 0.5).min(j as f32 * 0.9 + 1.0);
            let mut t: i32 = if e < 0.9 {
                1
            } else if e < 1.9 {
                2
            } else if e < core_e {
                3
            } else {
                4
            };
            if t == 4 && v > 0.42 {
                t = 3;
            }
            if v > 0.8 {
                t -= 1;
            }
            let t = (t - cool).clamp(0, 4) as u8;
            let e = m.entry((x, y)).or_insert(0);
            *e = (*e).max(t);
        }
    }
}
/// the four poses (held 0.25 s each): the middle tongue's height and sway (in half widths), and
/// the side tongues' heights (left, right)
const P_MAIN: [(f32, f32); 4] = [(1.0, -0.9), (0.86, 0.55), (0.96, 1.15), (0.8, 0.1)];
const P_SIDE: [(f32, f32); 4] = [(0.5, 0.62), (0.62, 0.46), (0.44, 0.6), (0.58, 0.5)];
/// how bright the fire is in each pose
pub const FLICK: [f32; 4] = [1.0, 0.84, 0.95, 0.8];
/// The pose a fire shows at `t` (held 0.25 s, offset per `seed`), or a still one in calm.
pub fn pose_of(t: f64, seed: f32, calm: bool) -> usize {
    if calm { ((seed * 7.3) as usize) % 4 } else { (((t + seed as f64 * 0.37) / 0.25).floor() as i64).rem_euclid(4) as usize }
}
/// A flame's tone map, its base at (0, 0): a tall middle tongue, two shorter ones (`sides`: their
/// bases relative to the middle one), and with `lick` a lick breaking off the top in two of the
/// four poses.
pub fn fire_tones(pose: usize, h: f32, r: f32, sides: Option<[(f32, f32); 2]>, core_e: f32, side_r: f32, lick: bool) -> Tones {
    let mut m = Tones::new();
    let (hm, sw) = P_MAIN[pose];
    let hh = h * hm;
    add_tongue(&mut m, Tongue { x: 0.0, y: 0.0, h: hh, r, sway: sw * r * 0.7 }, 0, core_e);
    if let Some(sd) = sides {
        for (i, (sx, sy)) in sd.into_iter().enumerate() {
            let k = if i == 0 { P_SIDE[pose].0 } else { P_SIDE[pose].1 };
            let out = if sx < 0.0 { -1.0 } else { 1.0 };
            add_tongue(&mut m, Tongue { x: sx, y: sy, h: h * k, r: side_r, sway: out * (0.8 + 0.25 * h * k / 4.0) }, 1, 99.0);
        }
    }
    if lick && pose.is_multiple_of(2) && hh > 7.0 {
        let tip = sw * r * 0.7;
        add_tongue(&mut m, Tongue { x: tip + 0.5, y: -(hh + 2.0).round(), h: (hh * 0.2).clamp(2.0, 3.5), r: (r * 0.32).max(1.0), sway: 0.0 }, 1, 99.0);
    }
    m
}

/// A head fire as a sprite, its base at (0, 0): one flame with three tongues (`nap`: a napper's
/// smoulder on its nightcap's pompom), through the sprites' outline in a warm ink, with no ink
/// under its base (it grows out of the stem).
pub fn flame_spr(pose: usize, h: f32, r: f32, nap: bool, peek: bool) -> Spr {
    let tones = if nap {
        fire_tones(pose, h, r, Some([(-1.6, 1.0), (1.6, 1.0)]), 99.0, 1.1, true)
    } else {
        fire_tones(pose, h, r, Some([(-r * 0.95, 1.0), (r * 0.95, 1.0)]), if peek { 2.6 } else { 2.9 }, (r * 0.55).max(1.4), !peek)
    };
    let mut s = Spr::new();
    for (&(x, y), &t) in &tones {
        s.p(x as f32, y as f32, FL[t as usize]);
    }
    s.outline(-0.4, -0.9, FINK, 0.72, 0.5);
    s.px.retain(|&(x, y), _| y < 1 || tones.contains_key(&(x, y)));
    s.solid.retain(|&(x, y), _| y < 1 || tones.contains_key(&(x, y)));
    s
}

/// The light a head fire throws on the sprout it grows from (baked with the pose, `k` 0..1): the
/// outline of the top and upper sides warms, the row inside it lights up, and the upper body,
/// face and all, takes a warm cast; with `char_y`, the leaves above that row char (dark, an
/// ember edge on top). `(fx, fy)` is where the light comes from, `reach` how far it carries.
#[allow(clippy::too_many_arguments)]
pub fn fire_light(s: &mut Spr, cx: f32, cy: f32, fx: f32, fy: f32, reach: f32, k: f32, char_y: Option<f32>) {
    let keys: Vec<(i32, i32)> = s.px.keys().copied().collect();
    let inm = |s: &Spr, x: i32, y: i32| s.px.contains_key(&(x, y));
    let edge = |s: &Spr, x: i32, y: i32, out: i32| inm(s, x, y) && (!inm(s, x, y - 1) || ((y as f32) < cy && !inm(s, x + out, y)));
    let mut out_px = vec![];
    for &(x, y) in &keys {
        let w = cl(1.2 - (x as f32 - fx).hypot(y as f32 - fy) / reach) * k;
        if w <= 0.0 {
            continue;
        }
        let cur = s.px[&(x, y)];
        let c = if let Some(cy0) = char_y
            && (y as f32) < cy0
        {
            // a leaf: charred, its top edge an ember
            let mut c = mix(cur, CHAR_LEAF[tone(lum(cur), 0.08, 0.7)], 0.85 * k);
            if !inm(s, x, y - 1) || !inm(s, x, y - 2) {
                c = mix(c, hx(0xff7a2a), 0.7 * k);
            }
            c
        } else {
            let out = if (x as f32) < cx { -1 } else { 1 };
            if edge(s, x, y, out) {
                mix(cur, RIM_OUT, 0.85 * w)
            } else if edge(s, x, y - 1, out) || edge(s, x - out, y, out) {
                mix(cur, RIM_IN, 0.7 * w)
            } else if (y as f32) < cy + 1.0 {
                mix(cur, hx(0xff9a50), 0.24 * w)
            } else {
                continue;
            }
        };
        out_px.push(((x, y), c, w));
    }
    for (p, c, _) in &out_px {
        s.px.insert(*p, *c);
    }
    // the face (painted after the outline) takes the warm cast too
    let top: Vec<((i32, i32), Rgb)> = s.top.iter().map(|(&p, &c)| (p, c)).collect();
    for ((x, y), c) in top {
        let w = cl(1.2 - (x as f32 - fx).hypot(y as f32 - fy) / reach) * k;
        if w > 0.0 && (y as f32) < cy + 1.0 && char_y.is_none_or(|c0| y as f32 >= c0) {
            s.top.insert((x, y), mix(c, hx(0xff9a50), 0.24 * w));
        }
    }
}

/// Smoke off a fire's tip: three puffs rising and fading (`thick` for a smoulder).
pub fn smoke<P: Paint + ?Sized>(cv: &mut P, tw: f64, x: f32, y: f32, k: f32, seed: f32, thick: f32) {
    for i in 0..3 {
        let u = frac((tw + seed as f64) / 2.4 + i as f64 / 3.0);
        let (sx, sy) = (x + (u * 4.0 + i as f32).sin() * 2.0 + u * 3.0, y - 2.0 - u * 16.0);
        let n = if u < 0.5 { 2 } else { 3 };
        let col = mix(hx(0x4a3a40), hx(0x7a6a70), u);
        for a in 0..n {
            for b in 0..n {
                cv.pa(sx + a as f32, sy + b as f32, col, 0.5 * thick * (1.0 - u) * k);
            }
        }
    }
}

/// Tears streaming from both eyes of a burning sprout (`cx`, `cy`, `ry` its body), a bright bead
/// running down each stream (held 0.25 s), and a drop flung off its chin; `clip` its ground.
#[allow(clippy::too_many_arguments)]
pub fn tears<P: Paint + ?Sized>(cv: &mut P, tw: f64, cx: f32, cy: f32, ry: f32, k: f32, clip: f32, seed: f32, calm: bool) {
    if k <= 0.3 {
        return;
    }
    let a = cl((k - 0.3) / 0.4);
    let tear = hx(0x8fd0f8);
    let ey = rnd(cy - 2.5);
    let (el, er) = (rnd(cx - 6.0), rnd(cx + 2.0));
    let len = (ry * 0.7).round() as i32;
    let bead = if calm { -1 } else { ((tw / 0.25).floor() as i32).rem_euclid(len.max(1)) };
    for (x, side) in [(el, -1.0f32), (er + 3, 1.0)] {
        for j in 0..len {
            let y = (ey + 5 + j) as f32;
            if y >= clip {
                break;
            }
            cv.pa(x as f32, y, if j == bead { hx(0xe8f8ff) } else { tear }, a);
        }
        if calm {
            continue;
        }
        let u = frac((tw + seed as f64) / 0.75 + if side < 0.0 { 0.0 } else { 0.5 });
        let (dx, dy) = (x as f32 + side * (1.0 + u * 4.0), (ey + 5 + len) as f32 + u * u * 6.0 - 2.0);
        if dy < clip {
            cv.pa(dx, dy, tear, a * (1.0 - u));
        }
    }
}
