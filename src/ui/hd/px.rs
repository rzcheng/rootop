//! HD (beta) drawing core: colour helpers, the light rig, a paint target shared by the frame
//! canvas and the 8-bit cached layers, and the sprite buffer every character is drawn through
//! (one crisp 1-px outline round its whole silhouette, the face painted after it).
//!
//! Ported from the concept renderer (`px.py`, `hd2.py`, `hd3.py`, `sprites5.py`). Everything
//! here is pure: no clocks, no randomness; variety comes from `hs` and `hf` hashes of stable
//! things (positions, run ids).
use super::super::canvas::Canvas;
pub use super::super::color::Rgb;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

pub const WHITE: Rgb = [255.0, 255.0, 255.0];
pub const BLACK: Rgb = [0.0, 0.0, 0.0];

pub const fn hx(v: u32) -> Rgb {
    [((v >> 16) & 255) as f32, ((v >> 8) & 255) as f32, (v & 255) as f32]
}

// the concept's shared palette (px.py)
/// (the characters' sheets use it)
#[cfg(test)]
pub const PETAL: Rgb = hx(0xF4C0D1);
pub const CENTER: Rgb = hx(0xFAC775);
pub const EYE: Rgb = hx(0x1c2414);
pub const BLUSH: Rgb = hx(0xF09AB0);
pub const ORG: Rgb = hx(0xEF9F27);
pub const RED: Rgb = hx(0xE24B4A);
#[cfg(test)]
pub const YEL: Rgb = hx(0xFAC775);
pub const HONEY: Rgb = hx(0xF6C453);

#[inline]
pub fn cl(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}
#[inline]
pub fn clr(v: f32, a: f32, b: f32) -> f32 {
    v.clamp(a, b)
}
#[inline]
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = cl(k);
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}
#[inline]
pub fn lum(c: Rgb) -> f32 {
    (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]) / 255.0
}
#[inline]
pub fn sat(c: Rgb, k: f32) -> Rgb {
    let g = (c[0] + c[1] + c[2]) / 3.0;
    [g + (c[0] - g) * k, g + (c[1] - g) * k, g + (c[2] - g) * k]
}
/// The concept's position hash (0..1), in f64 like the original so values match it.
#[inline]
pub fn hs(a: f32, b: f32) -> f32 {
    let x = ((a as f64) * 12.9898 + (b as f64) * 78.233).sin() * 43758.5453;
    (x - x.floor()) as f32
}
/// smoothstep from a to b
#[inline]
pub fn sm(a: f32, b: f32, x: f32) -> f32 {
    let t = if b != a {
        cl((x - a) / (b - a))
    } else if x >= b {
        1.0
    } else {
        0.0
    };
    t * t * (3.0 - 2.0 * t)
}
/// Round half up (the concept's `int(round(v))` for the values that matter; ties never decide a pose).
#[inline]
pub fn rnd(v: f32) -> i32 {
    (v + 0.5).floor() as i32
}
/// Stable 0..1 hash of a run id (any string) and a salt: `crc32("{key}:{k}") % 100003 / 100003`.
pub fn hf(key: &str, k: u32) -> f32 {
    let s = format!("{key}:{k}");
    (crc32(s.as_bytes()) % 100003) as f32 / 100003.0
}
pub fn crc32(b: &[u8]) -> u32 {
    let mut c: u32 = 0xFFFF_FFFF;
    for &x in b {
        c ^= x as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}
/// Quantize time so a pose holds at least `step` seconds.
#[inline]
pub fn hold(t: f64, step: f64) -> f64 {
    (t / step).floor() * step
}
/// The pose index of a two-pose toggle held `step` seconds.
#[inline]
pub fn flip(t: f64, step: f64) -> bool {
    ((t / step).floor() as i64).rem_euclid(2) == 1
}
#[inline]
pub fn ease(u: f32) -> f32 {
    let u = cl(u);
    u * u * (3.0 - 2.0 * u)
}

// ---------------------------------------------------------------- paint targets
/// Something pixels can be painted into: the frame canvas (f32) or a cached 8-bit layer.
pub trait Paint {
    fn w(&self) -> i32;
    fn h(&self) -> i32;
    /// raw write, in bounds already checked by the caller
    fn put(&mut self, x: i32, y: i32, c: Rgb);
    /// raw read, in bounds
    fn read(&self, x: i32, y: i32) -> Rgb;
    #[inline]
    fn ok(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w() && y < self.h()
    }
    #[inline]
    fn p(&mut self, x: f32, y: f32, c: Rgb) {
        let (x, y) = (rnd(x), rnd(y));
        if self.ok(x, y) {
            self.put(x, y, c);
        }
    }
    #[inline]
    fn pi(&mut self, x: i32, y: i32, c: Rgb) {
        if self.ok(x, y) {
            self.put(x, y, c);
        }
    }
    #[inline]
    fn pa(&mut self, x: f32, y: f32, c: Rgb, a: f32) {
        let (x, y) = (rnd(x), rnd(y));
        if a > 0.0 && self.ok(x, y) {
            let d = self.read(x, y);
            self.put(x, y, mix(d, c, a));
        }
    }
    /// read, clamped to the edges (the concept's `get`)
    #[inline]
    fn get(&self, x: f32, y: f32) -> Rgb {
        if self.w() <= 0 || self.h() <= 0 {
            return BLACK;
        }
        let x = rnd(x).clamp(0, self.w() - 1);
        let y = rnd(y).clamp(0, self.h() - 1);
        self.read(x, y)
    }
    /// additive light (bloom, shafts, glows)
    #[inline]
    fn add(&mut self, x: f32, y: f32, c: Rgb, a: f32) {
        let (x, y) = (rnd(x), rnd(y));
        if a > 0.0 && self.ok(x, y) {
            let p = self.read(x, y);
            self.put(x, y, [(p[0] + c[0] * a).min(255.0), (p[1] + c[1] * a).min(255.0), (p[2] + c[2] * a).min(255.0)]);
        }
    }
    fn disc(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        for y in (cy - r - 1.0) as i32..(cy + r + 2.0) as i32 {
            for x in (cx - r - 1.0) as i32..(cx + r + 2.0) as i32 {
                if (x as f32 - cx).hypot(y as f32 - cy) <= r {
                    self.pa(x as f32, y as f32, c, a);
                }
            }
        }
    }
    fn glow(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        for y in (cy - r - 1.0) as i32..(cy + r + 2.0) as i32 {
            for x in (cx - r - 1.0) as i32..(cx + r + 2.0) as i32 {
                let d = (x as f32 - cx).hypot(y as f32 - cy) / r;
                if d < 1.0 {
                    self.pa(x as f32, y as f32, c, a * (1.0 - d) * (1.0 - d));
                }
            }
        }
    }
}

impl Paint for Canvas {
    #[inline]
    fn w(&self) -> i32 {
        self.w
    }
    #[inline]
    fn h(&self) -> i32 {
        self.h
    }
    #[inline]
    fn put(&mut self, x: i32, y: i32, c: Rgb) {
        if y < self.clip_y {
            self.px[(y * self.w + x) as usize] = c;
        }
    }
    #[inline]
    fn read(&self, x: i32, y: i32) -> Rgb {
        self.px[(y * self.w + x) as usize]
    }
}

/// An 8-bit RGB layer (the cached backgrounds: 3 bytes a pixel).
#[derive(Clone, Default)]
pub struct Buf8 {
    pub w: i32,
    pub h: i32,
    pub px: Vec<[u8; 3]>,
}
impl Buf8 {
    pub fn new(w: i32, h: i32) -> Self {
        Buf8 { w, h, px: vec![[0; 3]; (w.max(0) * h.max(0)) as usize] }
    }
    #[inline]
    pub fn at(&self, i: usize) -> Rgb {
        let p = self.px[i];
        [p[0] as f32, p[1] as f32, p[2] as f32]
    }
}
#[inline]
pub fn to8(c: Rgb) -> [u8; 3] {
    [c[0].clamp(0.0, 255.0).round() as u8, c[1].clamp(0.0, 255.0).round() as u8, c[2].clamp(0.0, 255.0).round() as u8]
}
impl Paint for Buf8 {
    #[inline]
    fn w(&self) -> i32 {
        self.w
    }
    #[inline]
    fn h(&self) -> i32 {
        self.h
    }
    #[inline]
    fn put(&mut self, x: i32, y: i32, c: Rgb) {
        self.px[(y * self.w + x) as usize] = to8(c);
    }
    #[inline]
    fn read(&self, x: i32, y: i32) -> Rgb {
        self.at((y * self.w + x) as usize)
    }
}

/// An f32 scratch layer (tests render the character sheets into it).
#[cfg(test)]
#[derive(Clone, Default)]
pub struct BufF {
    pub w: i32,
    pub h: i32,
    pub px: Vec<Rgb>,
}
#[cfg(test)]
impl BufF {
    pub fn new(w: i32, h: i32) -> Self {
        BufF { w, h, px: vec![[0.0; 3]; (w.max(0) * h.max(0)) as usize] }
    }
}
#[cfg(test)]
impl Paint for BufF {
    #[inline]
    fn w(&self) -> i32 {
        self.w
    }
    #[inline]
    fn h(&self) -> i32 {
        self.h
    }
    #[inline]
    fn put(&mut self, x: i32, y: i32, c: Rgb) {
        self.px[(y * self.w + x) as usize] = c;
    }
    #[inline]
    fn read(&self, x: i32, y: i32) -> Rgb {
        self.px[(y * self.w + x) as usize]
    }
}

// ---------------------------------------------------------------- the light rig
/// One light rig: a key light (sun or moon), an ambient sky light, haze, bloom and the rest.
#[derive(Clone, Copy, Debug)]
pub struct Mood {
    /// sky gradient, top to the horizon
    pub sky: [Rgb; 4],
    pub key: Rgb,
    pub key_k: f32,
    pub amb: Rgb,
    pub amb_k: f32,
    pub haze: Rgb,
    /// the key light's place, as fractions of the width and of the horizon's height
    pub sun: (f32, f32),
    pub bloom: f32,
    pub rays: f32,
    pub backlit: f32,
    pub mist: f32,
    /// 0 day .. 1 night (blends; `night()` is the hard switch for night-only details)
    pub night: f32,
    pub cloud_lit: Rgb,
    pub cloud_dark: Rgb,
    /// Two-Tone's gradient map (dawn and dusk), and how strongly it applies (0 = none)
    pub grade: [Rgb; 5],
    pub grade_k: f32,
    /// CPU weather: 0 calm, 1 busy, 2 sweaty, 3 on fire (fractional while easing)
    pub heat: f32,
    /// winter: snow caps on the land
    pub snow: f32,
}

impl Mood {
    pub fn night(&self) -> bool {
        self.night > 0.5
    }
    /// Blend two rigs (time of day or weather easing): every colour and scalar mixes.
    pub fn lerp(&self, b: &Mood, k: f32) -> Mood {
        let k = cl(k);
        let f = |x: f32, y: f32| x + (y - x) * k;
        let m = |x: Rgb, y: Rgb| mix(x, y, k);
        let mut sky = self.sky;
        let mut grade = self.grade;
        for i in 0..4 {
            sky[i] = m(self.sky[i], b.sky[i]);
        }
        for i in 0..5 {
            grade[i] = m(self.grade[i], b.grade[i]);
        }
        Mood {
            sky,
            key: m(self.key, b.key),
            key_k: f(self.key_k, b.key_k),
            amb: m(self.amb, b.amb),
            amb_k: f(self.amb_k, b.amb_k),
            haze: m(self.haze, b.haze),
            sun: (f(self.sun.0, b.sun.0), f(self.sun.1, b.sun.1)),
            bloom: f(self.bloom, b.bloom),
            rays: f(self.rays, b.rays),
            backlit: f(self.backlit, b.backlit),
            mist: f(self.mist, b.mist),
            night: f(self.night, b.night),
            cloud_lit: m(self.cloud_lit, b.cloud_lit),
            cloud_dark: m(self.cloud_dark, b.cloud_dark),
            grade,
            grade_k: f(self.grade_k, b.grade_k),
            heat: f(self.heat, b.heat),
            snow: f(self.snow, b.snow),
        }
    }
    /// The rig's identity, quantized: a cached layer is rebuilt only when this changes.
    pub fn key_bits(&self) -> Vec<u32> {
        let q = |v: f32| (v * 64.0).round() as i32 as u32;
        let mut out = vec![];
        for c in self.sky.iter().chain([&self.key, &self.amb, &self.haze, &self.cloud_lit, &self.cloud_dark]).chain(self.grade.iter()) {
            out.extend([c[0] as u32, c[1] as u32, c[2] as u32]);
        }
        out.extend(
            [self.key_k, self.amb_k, self.sun.0, self.sun.1, self.bloom, self.rays, self.backlit, self.mist, self.night, self.grade_k, self.heat, self.snow]
                .map(q),
        );
        out
    }
}

/// The rig placed in a scene: where the key light sits, and how it lights a surface.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub m: Mood,
    key: [f32; 3],
    amb: [f32; 3],
    pub sx: f32,
    pub sy: f32,
}

impl Light {
    pub fn new(m: Mood, w: f32, horizon: f32) -> Light {
        let lin = |c: Rgb| [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0];
        Light { m, key: lin(m.key), amb: lin(m.amb), sx: w * m.sun.0, sy: horizon * m.sun.1 }
    }
    /// `albedo × (ambient × occlusion + key × facing)`, with a gentle shoulder so bright light
    /// never clips flat.
    #[inline]
    pub fn shade(&self, albedo: Rgb, diff: f32, ao: f32, sky: f32) -> Rgb {
        let m = &self.m;
        let mut out = [0.0; 3];
        for i in 0..3 {
            let a = albedo[i] / 255.0;
            let v = a * (self.amb[i] * m.amb_k * ao * (0.75 + 0.25 * sky) + self.key[i] * m.key_k * diff);
            out[i] = v / (1.0 + 0.22 * v) * 1.22 * 255.0;
        }
        out
    }
    /// `shade` with ao 1 and full sky (the common case)
    #[inline]
    pub fn sh(&self, albedo: Rgb, diff: f32) -> Rgb {
        self.shade(albedo, diff, 1.0, 1.0)
    }
    /// Unit vector from (x, y) toward the key light.
    #[inline]
    pub fn dir2(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = (self.sx - x, self.sy - y);
        let d = dx.hypot(dy);
        if d <= 0.0 { (0.0, -1.0) } else { (dx / d, dy / d) }
    }
    /// The 3-D light direction for a character at (x, y): the key's direction plus a frontal
    /// fill `lz` (the sprouts use 0.95), normalised.
    #[inline]
    pub fn l3(&self, x: f32, y: f32, lz: f32) -> (f32, f32, f32) {
        let (lx, ly) = self.dir2(x, y);
        let n = (lx * lx + ly * ly + lz * lz).sqrt();
        (lx / n, ly / n, lz / n)
    }
    /// A character colour lit by the rig, keeping much of its own colour (characters are the
    /// most saturated things on screen). `keep`: None = the default (0.45 by day, 0.34 at night).
    #[inline]
    pub fn tone(&self, base: Rgb, diff: f32, keep: Option<f32>) -> Rgb {
        let lit = self.shade(base, 0.3 + 0.7 * diff, 1.0, 1.0);
        let k = keep.unwrap_or(if self.m.night() { 0.34 } else { 0.45 });
        sat(mix(lit, base, k), 1.12)
    }
    /// Shadow, mid, light, highlight: four crisp tones (cool teal shadow, warm light).
    pub fn ramp4(&self, base: Rgb) -> [Rgb; 4] {
        let cool = mix(base, hx(0x3f8f86), 0.3);
        let sh = self.tone(cool, 0.3, Some(0.6));
        let md = self.tone(base, 0.66, Some(0.6));
        let lt = self.tone(mix(base, self.m.key, 0.1), 1.0, Some(0.55));
        let hi = mix(lt, mix(WHITE, self.m.key, 0.2), 0.65);
        [sh, md, lt, hi]
    }
    /// Round 4's character shade (fruit): keeps 42% of its own colour by day, 20% at night.
    pub fn char_shade(&self, base: Rgb, diff: f32) -> Rgb {
        let lit = self.shade(base, 0.3 + 0.7 * diff, 1.0, 1.0);
        mix(lit, base, if self.m.night() { 0.2 } else { 0.42 })
    }
}

// ---------------------------------------------------------------- the sprite buffer
#[derive(Default)]
pub struct FxH(u64);
impl Hasher for FxH {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(5) ^ b as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
        }
    }
    #[inline]
    fn write_i32(&mut self, v: i32) {
        self.0 = (self.0.rotate_left(5) ^ v as u32 as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}
pub type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<FxH>>;

/// The sprouts' outline ink.
pub const INK: Rgb = hx(0x1a2216);

/// A sprite buffer: pixels, the set that forms the silhouette, and pixels painted after the
/// outline (face details, glints) that never change the silhouette.
#[derive(Clone, Default)]
pub struct Spr {
    pub px: FxMap<(i32, i32), Rgb>,
    pub solid: FxMap<(i32, i32), ()>,
    pub top: FxMap<(i32, i32), Rgb>,
}

impl Spr {
    pub fn new() -> Self {
        Spr::default()
    }
    /// a silhouette pixel
    #[inline]
    pub fn p(&mut self, x: f32, y: f32, c: Rgb) {
        let k = (rnd(x), rnd(y));
        self.px.insert(k, c);
        self.solid.insert(k, ());
    }
    /// a pixel that is drawn but is not part of the silhouette (the outline goes round it)
    #[inline]
    pub fn p_soft(&mut self, x: f32, y: f32, c: Rgb) {
        self.px.insert((rnd(x), rnd(y)), c);
    }
    #[inline]
    pub fn has(&self, x: i32, y: i32) -> bool {
        self.solid.contains_key(&(x, y))
    }
    #[inline]
    pub fn at(&self, x: i32, y: i32) -> Option<Rgb> {
        self.px.get(&(x, y)).copied()
    }
    /// painted after the outline (face details, glints): never changes the silhouette
    #[inline]
    pub fn over(&mut self, x: f32, y: f32, c: Rgb) {
        self.top.insert((rnd(x), rnd(y)), c);
    }
    /// A pattern of rows: each char in `cmap` paints (after the outline when `after`).
    pub fn pat(&mut self, x0: i32, y0: i32, rows: &[&str], cmap: &[(char, Rgb)], after: bool) {
        for (j, row) in rows.iter().enumerate() {
            for (i, ch) in row.chars().enumerate() {
                if let Some((_, c)) = cmap.iter().find(|(k, _)| *k == ch) {
                    let (x, y) = ((x0 + i as i32) as f32, (y0 + j as i32) as f32);
                    if after { self.over(x, y, *c) } else { self.p(x, y, *c) }
                }
            }
        }
    }
    /// One crisp 1-px outline round the whole silhouette: darker on the shadow side (`k_dark`
    /// of the ink), softer where the light falls (`k_lit`). Every character goes through this.
    pub fn outline(&mut self, lx: f32, ly: f32, ink: Rgb, k_dark: f32, k_lit: f32) {
        let mut out: FxMap<(i32, i32), (Rgb, bool)> = FxMap::default();
        let mut keys: Vec<(i32, i32)> = self.solid.keys().copied().collect();
        keys.sort_unstable(); // a stable order: the same sprite always gets the same outline
        for (x, y) in keys {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let q = (x + dx, y + dy);
                if self.solid.contains_key(&q) {
                    continue;
                }
                let facing = dx as f32 * lx + dy as f32 * ly;
                let lit = facing > 0.45;
                let k = if lit { k_lit } else { k_dark };
                let base = self.px.get(&(x, y)).copied().unwrap_or(ink);
                let c = mix(base, ink, k);
                // the shadow side always wins; among lit sides the first one stays (as the
                // concept's `if q not in out or facing <= 0.45`)
                if !lit || !out.contains_key(&q) {
                    out.insert(q, (c, lit));
                }
            }
        }
        for (q, (c, _)) in out {
            self.px.insert(q, c);
            self.solid.insert(q, ());
        }
    }
    /// The sprouts' outline (ink, k_dark 0.78, k_lit 0.42).
    pub fn outline_std(&mut self, lx: f32, ly: f32) {
        self.outline(lx, ly, INK, 0.78, 0.42);
    }
    /// Draw it: the body, then what was painted after the outline. Rows below `clip` are left out.
    pub fn blit<P: Paint + ?Sized>(&self, cv: &mut P, clip: Option<i32>, alpha: f32) {
        self.blit_at(cv, 0, 0, clip, alpha);
    }
    pub fn blit_at<P: Paint + ?Sized>(&self, cv: &mut P, dx: i32, dy: i32, clip: Option<i32>, alpha: f32) {
        for (&(x, y), &c) in self.px.iter().chain(self.top.iter()) {
            let (x, y) = (x + dx, y + dy);
            if clip.is_some_and(|cy| y > cy) || !cv.ok(x, y) {
                continue;
            }
            if alpha >= 1.0 {
                cv.put(x, y, c);
            } else if alpha > 0.0 {
                let d = cv.read(x, y);
                cv.put(x, y, mix(d, c, alpha));
            }
        }
    }
    /// Like `blit_at`, but skips pixels `hide` says are hidden (behind the crown).
    pub fn blit_hidden<P: Paint + ?Sized>(&self, cv: &mut P, dx: i32, dy: i32, alpha: f32, hide: &dyn Fn(i32, i32) -> bool) {
        for (&(x, y), &c) in self.px.iter().chain(self.top.iter()) {
            let (x, y) = (x + dx, y + dy);
            if !cv.ok(x, y) || hide(x, y) {
                continue;
            }
            if alpha >= 1.0 {
                cv.put(x, y, c);
            } else if alpha > 0.0 {
                let d = cv.read(x, y);
                cv.put(x, y, mix(d, c, alpha));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_match_the_concept() {
        // python: (zlib.crc32(b"lr5-s2:1") % 100003) / 100003
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert!((0.0..1.0).contains(&hf("lr5-s2", 1)));
        // python: hs(1, 2) = frac(sin(1*12.9898 + 2*78.233) * 43758.5453)
        let x = ((12.9898f64 + 2.0 * 78.233).sin() * 43758.5453).rem_euclid(1.0) as f32;
        assert!((hs(1.0, 2.0) - x).abs() < 1e-6);
    }

    #[test]
    fn the_outline_goes_round_the_whole_silhouette_once() {
        let mut s = Spr::new();
        for y in 0..3 {
            for x in 0..3 {
                s.p(x as f32, y as f32, [200.0; 3]);
            }
        }
        s.outline_std(1.0, 0.0);
        // 3x3 body + 12 edge-adjacent outline pixels (no corners)
        assert_eq!(s.solid.len(), 9 + 12);
        // the lit side (right) is softer than the shadow side (left)
        let l = s.at(-1, 1).unwrap();
        let r = s.at(3, 1).unwrap();
        assert!(lum(r) > lum(l));
    }
}
