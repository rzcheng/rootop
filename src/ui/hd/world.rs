//! The Sky Garden's cached layer: the sky and its weather, crisp clouds, the sea of clouds,
//! the islets, the floating island with its underside and dangling roots, the grass lip, the
//! pond, the beds and the Guardian (leaf strokes, fruit, blossoms). It changes only as the sky,
//! the weather or the data change, so it is built in slices on idle frames (`Builder::step`)
//! and crossfaded in. Ported from the concept's `hd5.py` (and `hd2.py` / `hd3.py`).
//!
//! Style rule: crisp pixel shapes, stepped light, hand-placed anti-aliasing (one
//! 50% pixel on a silhouette's stair steps); no blur, no alpha-faded edges.
use super::px::*;
use super::rig::grade_at;
use crate::ui::extras::year::{self, Dress};
use crate::ui::garden::Season;
use crate::ui::tree::Skeleton;
use std::f32::consts::PI;

/// Scene px per standard kitty px.
pub const K: f32 = 2.0;
/// Below this height (HD px, 16 rows) the island is a thin ledge: no room to roam, so finished
/// runs play in place.
pub const SMALL_H: i32 = 128;

/// A bed in HD px: its span and its runs' slot centres.
#[derive(Clone, Debug, PartialEq)]
pub struct BedGeo {
    pub x0: i32,
    pub x1: i32,
    pub slots: Vec<f32>,
    /// a terrace behind the front row (HD px above the ground line)
    pub lift: i32,
}

/// The play spots on the meadow (HD px), each present only when there is room for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spots {
    /// the pond's span (x0, x1)
    pub pond: Option<(i32, i32)>,
    /// leapfrog's first slot (three slots `LEAP_GAP` apart)
    pub leap: Option<f32>,
    /// the tower's base x
    pub tower: Option<f32>,
    /// the dive tower's base x, on the pond's near bank (its members wait left of it): where the
    /// tower stands while nobody floats in the pond, so its top one can dive in
    pub dive: Option<f32>,
    /// the swing seat's rest x (under the long limb)
    pub swing: Option<f32>,
    /// where the players sit on the island's edge at night: the first seat, and the seats' pitch
    pub sit: Option<(f32, f32)>,
}
pub const LEAP_GAP: f32 = 24.0;

/// Everything the layer is built from. Two equal inputs build identical layers.
#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
    pub w: i32,
    pub h: i32,
    pub gy: i32,
    pub skel: SkelKey,
    pub rig: Vec<u32>,
    pub mood: MoodBits,
    /// the strain level drawn (0..3): the sky's weather
    pub ld: i32,
    pub beds: Vec<BedGeo>,
    pub spots: Spots,
    /// the crown's fill per disk category (quantized), low disk, memory pressure
    pub cats: [u16; 6],
    pub low: bool,
    pub pressure: u8,
    pub big_fruit: u8,
    /// it leaves its far islets out (`works::sky`: the Works have islands of their own)
    pub no_islets: bool,
    /// what the season lays on the land (`None`: the plain garden)
    pub dress: Option<Dress>,
}

/// The mood isn't `PartialEq` (floats); its quantized bits stand in for it.
#[derive(Clone, Debug, PartialEq)]
pub struct MoodBits(pub Vec<u32>);
#[derive(Clone, Debug, PartialEq)]
pub struct SkelKey(pub Vec<i32>);
impl SkelKey {
    pub fn of(s: &Skeleton) -> SkelKey {
        let q = |v: f32| (v * 8.0).round() as i32;
        let mut v = vec![s.gy, q(s.x0), q(s.x1), q(s.tx), q(s.knoll.0), q(s.knoll.1), q(s.knoll.2), s.small as i32, s.short as i32, s.pads.len() as i32];
        for b in &s.pads {
            v.extend([q(b.0), q(b.1), q(b.2), q(b.3)]);
        }
        let gg = s.gauge;
        v.extend([gg.x0, gg.yt, gg.yb, gg.w, q(s.unit * 100.0)]);
        if let Some(sw) = s.swing {
            v.extend([q(sw.ax[0]), q(sw.ax[1]), q(sw.seat_y)]);
        }
        SkelKey(v)
    }
}

/// The island and the tree in HD px.
#[derive(Clone, Debug)]
pub struct Geo {
    pub w: i32,
    pub h: i32,
    pub gy: i32,
    /// where the cloud sea starts (the far horizon)
    pub horizon: i32,
    pub small: bool,
    pub tx: f32,
    pub cx0: f32,
    pub cx1: f32,
    pub cw: f32,
    /// per column: the grass surface, and the island's underside
    pub surf: Vec<f32>,
    pub under: Vec<f32>,
    pub beds: Vec<BedGeo>,
    pub spots: Spots,
    pub skel: Skeleton,
}

impl Geo {
    pub fn new(w: i32, h: i32, gy: i32, skel: &Skeleton, beds: Vec<BedGeo>, spots: Spots) -> Geo {
        let small = h < SMALL_H;
        let tx = skel.tx * K;
        let (cx0, cx1) = (skel.x0 * K, skel.x1 * K);
        let cw = (cx1 - cx0).max(16.0);
        let surf: Vec<f32> = (0..w).map(|x| skel.surf(x as f32 / K) * K).collect();
        // the island's underside: deepest under the tree, rounded drips along it
        let d = ((h - gy) as f32 * 0.72).max(6.0);
        let base = |x: f32| -> f32 {
            let deep = if small { 0.45 } else { 0.24 + 0.76 * (-((x - tx) / (w as f32 * 0.3)).powi(2)).exp() };
            gy as f32 + if small { 5.0 } else { 7.0 } + d * deep + 2.0 * (x * 0.045).sin()
        };
        let mut drips = vec![];
        let (mut x, mut i) = (-12.0f32, 0);
        while x < w as f32 + 12.0 {
            let dw = 4.0 + 8.0 * hs(i as f32, 3.3);
            let ln = (2.0 + 11.0 * hs(i as f32, 5.1).powf(1.6)) * (0.5 + 0.7 * (base(x) - gy as f32) / d.max(1.0)) * if small { 0.4 } else { 1.0 };
            drips.push((x, dw, ln));
            x += dw * 1.25 + 3.0 * hs(i as f32, 7.0);
            i += 1;
        }
        let under: Vec<f32> = (0..w)
            .map(|x| {
                let x = x as f32;
                let mut b = base(x);
                for &(dx, dw, ln) in &drips {
                    let u = (x - dx) / dw;
                    if u.abs() < 1.0 {
                        b = b.max(base(dx) + ln * (1.0 - u * u).powf(0.65));
                    }
                }
                b.min(h as f32 - 1.0)
            })
            .collect();
        Geo { w, h, gy, horizon: (gy as f32 * 0.62) as i32, small, tx, cx0, cx1, cw, surf, under, beds, spots, skel: skel.clone() }
    }
    #[inline]
    pub fn surf_at(&self, x: f32) -> f32 {
        let i = (x.round() as i32).clamp(0, self.w - 1) as usize;
        self.surf[i]
    }
    #[inline]
    pub fn under_at(&self, x: f32) -> f32 {
        let i = (x.round() as i32).clamp(0, self.w - 1) as usize;
        self.under[i]
    }
}

/// A dense map over a box: which front leaf ball draws each crown pixel (index + 1, 0 none).
#[derive(Clone, Debug, Default)]
pub struct Owner {
    pub x0: i32,
    pub y0: i32,
    pub w: i32,
    pub h: i32,
    pub v: Vec<u16>,
}
impl Owner {
    fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Owner {
        let (w, h) = ((x1 - x0 + 1).max(1), (y1 - y0 + 1).max(1));
        Owner { x0, y0, w, h, v: vec![0; (w * h) as usize] }
    }
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u16 {
        let (dx, dy) = (x - self.x0, y - self.y0);
        if dx >= 0 && dy >= 0 && dx < self.w && dy < self.h { self.v[(dy * self.w + dx) as usize] } else { 0 }
    }
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, b: u16) {
        let (dx, dy) = (x - self.x0, y - self.y0);
        if dx >= 0 && dy >= 0 && dx < self.w && dy < self.h {
            self.v[(dy * self.w + dx) as usize] = b;
        }
    }
}

/// The finished layer, and the geometry the moving parts need.
pub struct Layer {
    pub inp: Inputs,
    pub img: Buf8,
    pub geo: Geo,
    pub owner: Owner,
    /// per column: the crown's lowest leaf (the swing's ropes vanish above it)
    pub leaf_bottom: Vec<i32>,
    /// the swing's anchors on the bough (HD px), the sap gauge's window and its sap's top row,
    /// and the swap vessels' columns per trunk row (left, right)
    pub swing: Option<crate::ui::pine::SwingGeo>,
    pub gauge: Option<(super::pine::Gauge, f32)>,
    pub vessels: Vec<(f32, f32)>,
    /// the vessels' top row (they end under the lowest pad)
    pub vessel_top: i32,
    /// the roots dangling from the underside: (x, y, t along it) per pixel row
    pub roots: Vec<Vec<(f32, f32, f32)>>,
    /// the pond's waterfall: (x, top y, bottom y, width); the islets' thread falls
    pub fall: Option<(f32, f32, f32, i32)>,
    pub threads: Vec<(f32, f32, f32, i32, f32)>,
    /// the grass colour under the sprouts (their bounce light)
    pub ground_c: Rgb,
    /// ripe fruit (x, y, colour) for the night lanterns
    pub fruit: Vec<(f32, f32, Rgb)>,
    /// the crown's top edge, left to right (where today's tokens blossom)
    pub crown_top: Vec<(i32, i32)>,
    /// on fire (strain level 3): what the fire layer keeps for the frames
    pub fire: Option<super::fire::Fire>,
}

// ---------------------------------------------------------------- field helpers (metaballs)
struct Field {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    v: Vec<f32>,
}
impl Field {
    fn new(lobes: &[(f32, f32, f32)], x0: i32, y0: i32, w: i32, h: i32) -> Field {
        let mut v = vec![0.0f32; (w.max(1) * h.max(1)) as usize];
        for &(a, b, r) in lobes {
            let ylo = ((b - r) as i32 - y0).max(0);
            let yhi = ((b + r) as i32 + 2 - y0).min(h);
            let xlo = ((a - r) as i32 - x0).max(0);
            let xhi = ((a + r) as i32 + 2 - x0).min(w);
            for y in ylo..yhi {
                let yy = (y + y0) as f32;
                for x in xlo..xhi {
                    let q = ((x + x0) as f32 - a).powi(2) / (r * r) + (yy - b).powi(2) / (r * r);
                    if q < 1.0 {
                        v[(y * w + x) as usize] += (1.0 - q) * (1.0 - q);
                    }
                }
            }
        }
        Field { x0, y0, w, h, v }
    }
    #[inline]
    fn f(&self, i: i32, j: i32) -> f32 {
        if i >= 0 && j >= 0 && i < self.w && j < self.h { self.v[(j * self.w + i) as usize] } else { 0.0 }
    }
}

struct FieldStyle<'a> {
    thr: f32,
    tones: &'a [Rgb],
    haze: Option<Rgb>,
    dep: f32,
    flat: Option<i32>,
    rim: Option<Rgb>,
    solid_below: Option<&'a dyn Fn(f32) -> f32>,
    base_y: Option<f32>,
    alpha: f32,
}

/// A crisp cloud body from a field: inside above `thr` (or below a solid line), stepped light
/// from the field's normal, one 50% AA pixel on the silhouette's stair corners, a lit rim on
/// the sun side; `flat`: the y of a flat bottom (cumulus).
fn shade_field<P: Paint>(cv: &mut P, l: &Light, fd: &Field, s: &FieldStyle) {
    let (w, h) = (fd.w, fd.h);
    let mut ins = vec![false; (w * h) as usize];
    for j in 0..h {
        let y = j + fd.y0;
        for i in 0..w {
            if s.flat.is_some_and(|f| y > f) {
                continue;
            }
            ins[(j * w + i) as usize] = fd.f(i, j) >= s.thr || s.solid_below.is_some_and(|sb| y as f32 >= sb((i + fd.x0) as f32));
        }
    }
    let inn = |i: i32, j: i32| i >= 0 && j >= 0 && i < w && j < h && ins[(j * w + i) as usize];
    let hz = |c: Rgb| match s.haze {
        Some(hc) => mix(c, hc, s.dep),
        None => c,
    };
    for j in 0..h {
        let y = j + fd.y0;
        if y < 0 || y >= cv.h() {
            continue;
        }
        for i in 0..w {
            let x = i + fd.x0;
            if x < 0 || x >= cv.w() {
                continue;
            }
            if !inn(i, j) {
                let n = inn(i - 1, j) as i32 + inn(i + 1, j) as i32 + inn(i, j - 1) as i32 + inn(i, j + 1) as i32;
                if n >= 2 && fd.f(i, j) > s.thr * 0.55 {
                    let c = match s.rim {
                        None => s.tones[1],
                        Some(r) => mix(s.tones[2], r, 0.5),
                    };
                    cv.pa(x as f32, y as f32, hz(c), 0.5 * s.alpha);
                }
                continue;
            }
            let gx = fd.f(i + 2, j) - fd.f(i - 2, j) + 0.5 * (fd.f(i + 1, j) - fd.f(i - 1, j));
            let gy = fd.f(i, j + 2) - fd.f(i, j - 2) + 0.5 * (fd.f(i, j + 1) - fd.f(i, j - 1));
            let (nx, ny, nz) = (-gx, -gy, 0.55);
            let nn = (nx * nx + ny * ny + nz * nz).sqrt();
            let (lx, ly) = l.dir2(x as f32, y as f32);
            let mut diff = cl((nx * lx + ny * ly) / nn * 0.8 + (-ny / nn) * 0.25 + nz / nn * 0.3 + if s.base_y.is_some() { 0.12 } else { 0.0 });
            if let Some(by) = s.base_y {
                diff *= 0.55 + 0.45 * cl((by - y as f32) / 8.0);
            }
            let k = ((diff * s.tones.len() as f32) as usize).min(s.tones.len() - 1);
            let mut c = s.tones[k];
            let edge = !inn(i, j - 1) || !inn(i - 1, j) || !inn(i + 1, j);
            if let Some(r) = s.rim
                && edge
                && (nx * lx + ny * ly) > 0.0
            {
                c = r;
            }
            c = hz(c);
            if s.alpha < 1.0 {
                cv.pa(x as f32, y as f32, c, s.alpha);
            } else {
                cv.put(x, y, c);
            }
        }
    }
}

fn cloud_tones(m: &Mood, n: usize) -> Vec<Rgb> {
    (0..n).map(|k| mix(m.cloud_dark, m.cloud_lit, k as f32 / (n - 1) as f32)).collect()
}

// ---------------------------------------------------------------- sky
fn sky_rows<P: Paint>(cv: &mut P, l: &Light, horizon: i32, y0: i32, y1: i32) {
    let m = &l.m;
    let st = m.sky;
    for y in y0..y1.min(cv.h()) {
        let t = cl(y as f32 / (horizon + 6).max(1) as f32);
        let seg = ((t * 3.0) as usize).min(2);
        let c = mix(st[seg], st[seg + 1], t * 3.0 - seg as f32);
        for x in 0..cv.w() {
            cv.put(x, y, c);
        }
    }
    // bloom around the sun and a warm band along the horizon
    let r = cv.w() as f32 * 0.42;
    let kc = m.key;
    for y in y0.max(0)..y1.min(horizon + 30).min(cv.h()) {
        for x in 0..cv.w() {
            let d = ((x as f32 - l.sx) * 0.8).hypot(y as f32 - l.sy) / r;
            if d < 1.0 {
                cv.add(x as f32, y as f32, kc, m.bloom * (1.0 - d).powf(2.4));
            }
        }
        let hb = 1.0 - (y - horizon).abs() as f32 / (horizon as f32 * 0.35 + 1.0);
        if hb > 0.0 {
            for x in 0..cv.w() {
                cv.add(x as f32, y as f32, kc, m.bloom * 0.22 * hb * hb);
            }
        }
    }
}

fn stars<P: Paint>(cv: &mut P, l: &Light, horizon: i32) {
    let k = cl((l.m.night - 0.3) / 0.7);
    if k <= 0.0 {
        return;
    }
    let w = cv.w() as f32;
    for i in 0..(cv.w() * horizon / 160) {
        let (x, y) = (hs(i as f32, 1.7) * w, hs(i as f32, 9.1) * horizon as f32 * 0.95);
        let b = 0.25 + 0.7 * hs(i as f32, 3.3).powi(2);
        cv.add(x, y, [230.0, 235.0, 255.0], b * k);
        if b > 0.75 {
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                cv.add(x + dx, y + dy, [200.0, 210.0, 255.0], 0.25 * k);
            }
        }
    }
    for x in 0..cv.w() {
        let yc = horizon as f32 * (0.15 + 0.5 * x as f32 / w);
        for y in (yc - 14.0) as i32..(yc + 14.0) as i32 {
            let n = hs((x / 3) as f32, (y / 2) as f32) * 0.6 + 0.4 * (x as f32 * 0.05 + y as f32 * 0.11).sin().powi(2);
            cv.add(x as f32, y as f32, [120.0, 120.0, 180.0], 0.05 * n * (1.0 - (y as f32 - yc).abs() / 14.0) * k);
        }
    }
}

fn sun_disc<P: Paint>(cv: &mut P, l: &Light) {
    let m = &l.m;
    let (sx, sy) = (l.sx, l.sy);
    if m.heat >= 2.5 {
        cv.glow(sx, sy, 34.0, hx(0xff8a3a), 0.6);
        cv.disc(sx, sy, 9.5, hx(0xffc070), 1.0);
        cv.disc(sx, sy, 8.0, hx(0x0c0406), 1.0);
        return;
    }
    if m.night() {
        cv.glow(sx, sy, 26.0, [170.0, 190.0, 255.0], 0.25);
        cv.disc(sx, sy, 7.5, hx(0xf2f4ff), 1.0);
        for (dx, dy, r) in [(-2.0, -1.0, 1.6), (2.0, 2.0, 1.2), (-1.0, 3.0, 0.9)] {
            cv.disc(sx + dx, sy + dy, r, hx(0xd0d6ee), 1.0);
        }
        return;
    }
    cv.glow(sx, sy, 22.0, m.key, 0.5);
    cv.disc(sx, sy, if m.sun.1 > 0.6 { 8.5 } else { 7.0 }, mix(m.key, WHITE, 0.55), 1.0);
    cv.disc(sx, sy, 6.0, mix(m.key, WHITE, 0.85), 1.0);
}

/// Flat-bottomed cumulus from a lobe field (crisp clouds). `n_scale`/`size_k` set the
/// weather: calm skies keep a few small clouds, busy ones build.
fn clouds<P: Paint>(cv: &mut P, l: &Light, horizon: i32, n_scale: f32, size_k: f32) {
    let m = &l.m;
    let w = cv.w() as f32;
    let hz = horizon as f32;
    let n = (((w * hz / 26000.0) as i32).max(2) as f32 * n_scale).round().max(1.0) as i32;
    let tones = cloud_tones(m, 4);
    let rim = mix(mix(m.key, WHITE, 0.55), m.cloud_lit, 0.3);
    for ci in 0..n {
        let cif = ci as f32;
        let mut cx = w * (0.05 + 0.9 * hs(cif, 7.7));
        let base = hz * (0.2 + 0.55 * hs(cif, 3.1));
        let size = (0.7 + 0.9 * hs(cif, 5.5)) * if base < hz * 0.45 { 1.25 } else { 0.8 } * size_k;
        if (cx - l.sx).abs() < 60.0 * size && (base - l.sy).abs() < 30.0 {
            cx += 120.0 * size;
        }
        let mm = 7 + (hs(cif, 2.0) * 6.0) as i32;
        let mut lobes = vec![];
        for j in 0..mm {
            let t = (j as f32 + 0.5) / mm as f32;
            let r = (5.0 + 11.0 * (PI * t).sin() * (0.6 + 0.6 * hs(j as f32, cif))) * size;
            lobes.push((cx + (t - 0.5) * 74.0 * size, base - r * 0.5 - hs(j as f32, cif + 3.0) * 4.0 * size, r));
        }
        let x0 = lobes.iter().map(|d| d.0 - d.2).fold(f32::MAX, f32::min) as i32 - 3;
        let x1 = lobes.iter().map(|d| d.0 + d.2).fold(f32::MIN, f32::max) as i32 + 3;
        let y0 = lobes.iter().map(|d| d.1 - d.2).fold(f32::MAX, f32::min) as i32 - 3;
        let fd = Field::new(&lobes, x0, y0, x1 - x0, base as i32 - y0 + 2);
        let st = FieldStyle {
            thr: 0.3,
            tones: &tones,
            haze: None,
            dep: 0.0,
            flat: Some(base as i32),
            rim: Some(rim),
            solid_below: None,
            base_y: Some(base),
            alpha: if m.night() { 0.85 } else { 1.0 },
        };
        shade_field(cv, l, &fd, &st);
    }
}

/// The CPU weather's hero: a towering cumulonimbus built from tiers of lobes, lit from the sun
/// in four stepped tones (Thunderhead). `hot` leans it toward the heat haze.
fn thunderhead<P: Paint>(cv: &mut P, l: &Light, horizon: i32, scale: f32) {
    let m = &l.m;
    let w = cv.w() as f32;
    let cx = w * 0.42;
    let base = horizon as f32 + 2.0;
    let top = (horizon as f32 * (1.0 - 0.94 * scale)).max(8.0);
    let hgt = base - top;
    let tiers = 7;
    let mut lobes = vec![];
    // (a tower, not a bank: its width follows its height, and each tier has enough lobes to
    // close up, however short the sky)
    let r0 = hgt / tiers as f32;
    for ti in 0..tiers {
        let f = ti as f32 / (tiers - 1) as f32;
        let y = base - hgt * f;
        let width = (hgt * 0.95 * (1.0 - 0.5 * f) + hgt * 0.22 * (f * 3.0).sin()).min(w * 0.22);
        let n = ((2.0 * width / (r0 * 1.05)).ceil() as i32 + 1).max(3);
        for j in 0..n {
            let u = (j as f32 + 0.5) / n as f32 - 0.5;
            let r = r0 * (0.95 + 0.6 * hs(ti as f32, j as f32)) * (1.2 - 0.4 * u.abs());
            lobes.push((cx + u * width * 2.0 + (hs(j as f32, ti as f32) - 0.5) * r0 * 0.6 + f * hgt * 0.15, y - r * 0.3, r));
        }
    }
    let x0 = lobes.iter().map(|l| l.0 - l.2).fold(f32::MAX, f32::min) as i32 - 2;
    let x1 = lobes.iter().map(|l| l.0 + l.2).fold(f32::MIN, f32::max) as i32 + 2;
    let y0 = lobes.iter().map(|l| l.1 - l.2).fold(f32::MAX, f32::min) as i32 - 2;
    let fd = Field::new(&lobes, x0, y0, x1 - x0 + 1, base as i32 - y0 + 1);
    let tones = [m.cloud_dark, mix(m.cloud_dark, m.cloud_lit, 0.42), mix(m.cloud_dark, m.cloud_lit, 0.72), m.cloud_lit];
    for j in 0..fd.h {
        let y = j + y0;
        if y < 0 || y >= base as i32 || y >= cv.h() {
            continue;
        }
        for i in 0..fd.w {
            let x = i + x0;
            if x < 0 || x >= cv.w() {
                continue;
            }
            let v0 = fd.f(i, j);
            if v0 < 0.25 {
                // hand-placed AA: one half step on the stair corners
                if v0 > 0.16 {
                    let n =
                        (fd.f(i - 1, j) >= 0.25) as i32 + (fd.f(i + 1, j) >= 0.25) as i32 + (fd.f(i, j - 1) >= 0.25) as i32 + (fd.f(i, j + 1) >= 0.25) as i32;
                    if n >= 2 {
                        cv.pa(x as f32, y as f32, tones[1], 0.5);
                    }
                }
                continue;
            }
            let gx = fd.f(i + 3, j) - fd.f(i - 3, j) + 0.5 * (fd.f(i + 1, j) - fd.f(i - 1, j));
            let gy = fd.f(i, j + 3) - fd.f(i, j - 3) + 0.5 * (fd.f(i, j + 1) - fd.f(i, j - 1));
            let (nx, ny, nz) = (-gx, -gy, 0.9);
            let nn = (nx * nx + ny * ny + nz * nz).sqrt();
            let (lx, ly) = l.dir2(x as f32, y as f32);
            let diff = cl((nx * lx + ny * ly) / nn * 0.9 + nz / nn * 0.35);
            let ao = cl((base - y as f32) / (hgt * 0.35));
            let v = diff * (0.45 + 0.55 * ao) + 0.06;
            let mut c = tones[((v * 4.0) as usize).min(3)];
            if v0 < 0.34 {
                c = mix(c, m.sky[2], 0.3);
            }
            cv.put(x, y, mix(c, m.haze, 0.15 * (1.0 - ao)));
        }
    }
}

/// The sea of clouds: banks of irregular cumulus lobes (not semicircles), crisp silhouettes,
/// stepped light, lit tops, hazier with distance. `bank`: which of the four.
fn cloud_sea_bank<P: Paint>(cv: &mut P, l: &Light, y_top: f32, bank: usize) {
    let m = &l.m;
    let (w, h) = (cv.w(), cv.h() as f32);
    let tones = cloud_tones(m, 4);
    let rim = mix(mix(m.key, WHITE, 0.5), m.cloud_lit, 0.35);
    let banks = [
        (y_top, 12.0, 13.0, 0.55),
        (y_top + (h - y_top) * 0.27, 16.0, 19.0, 0.34),
        (y_top + (h - y_top) * 0.55, 20.0, 26.0, 0.16),
        (y_top + (h - y_top) * 0.82, 24.0, 30.0, 0.05),
        // (a bank past the bottom edge: its lobes fill the band under the island, which the
        // bank above leaves as flat fill)
        (y_top + (h - y_top) * 1.04, 26.0, 32.0, 0.0),
    ];
    let (yb, amp, r0, dep) = banks[bank];
    let k = bank as f32;
    let mut lobes = vec![];
    let (mut x, mut i) = (-30.0f32, 0);
    while x < w as f32 + 40.0 {
        let fi = i as f32;
        let r = r0 * (0.5 + 0.9 * hs(fi, k + 0.3).powf(1.3));
        lobes.push((x, yb - amp * hs(k + 1.7, fi) - r * 0.35, r));
        if hs(fi, k + 9.1) < 0.5 {
            lobes.push((x + r * 0.5, yb - amp * hs(k + 1.7, fi) - r * 0.9, r * 0.55));
        }
        x += r * (0.75 + 0.55 * hs(k, fi));
        i += 1;
    }
    let mut xf = -20.0f32;
    while xf < w as f32 + 30.0 {
        lobes.push((xf, yb + r0 * 0.1, r0 * (0.8 + 0.3 * hs(xf, k))));
        xf += r0 * 0.9;
    }
    let y0 = (yb - amp - r0 * 2.2) as i32;
    let fd = Field::new(&lobes, -2, y0, w + 4, (h as i32 - y0).max(1));
    let line = move |_x: f32| yb + r0 * 0.3;
    let st = FieldStyle { thr: 0.32, tones: &tones, haze: Some(m.haze), dep, flat: None, rim: Some(rim), solid_below: Some(&line), base_y: None, alpha: 1.0 };
    shade_field(cv, l, &fd, &st);
}

/// The backdrop of the week scene (`extras::week`): this look's sky and two banks of its clouds,
/// each in a light of its own, the clouds from row `top`.
pub(crate) fn week_backdrop<P: Paint>(cv: &mut P, sky: &Light, clouds: &Light, horizon: i32, top: f32) {
    sky_rows(cv, sky, horizon, 0, cv.h());
    stars(cv, sky, horizon);
    cloud_sea_bank(cv, clouds, top, 0);
    cloud_sea_bank(cv, clouds, top, 2);
}

// ---------------------------------------------------------------- foliage (leaf strokes)
fn leaf_dab<P: Paint>(cv: &mut P, x: i32, y: i32, c: Rgb, kind: usize) {
    const PTS: [[(i32, i32); 4]; 5] = [
        [(0, 0), (1, 0), (-1, 0), (0, -1)],
        [(0, 0), (1, 0), (0, 1), (-1, 0)],
        [(0, 0), (1, -1), (0, -1), (-1, 0)],
        [(0, 0), (-1, -1), (0, -1), (1, 0)],
        [(0, 0), (1, 0), (2, -1), (0, 1)],
    ];
    for (dx, dy) in PTS[kind % 5] {
        cv.pi(x + dx, y + dy, c);
    }
}

/// A leaf ball (`layer` 0 = the cool back layer, 1 = front) as many small lit leaf strokes.
/// Light: the ball's sphere normal blended with the whole crown's, against the sun; sky light
/// from above; occlusion toward the crown's underside; translucency where the sun is behind.
#[allow(clippy::too_many_arguments)]
pub fn foliage_ball<P: Paint>(
    cv: &mut P,
    l: &Light,
    bi: usize,
    ball: (f32, f32, f32, u8),
    crown: (f32, f32, f32, f32),
    ramp: &dyn Fn(f32, u8) -> Rgb,
    glint: bool,
    haze: f32,
    mut owner: Option<&mut Owner>,
) {
    let m = &l.m;
    let (cx0, cy0, cx1, cy1) = crown;
    let (ccx, ccy) = ((cx0 + cx1) / 2.0, (cy0 + cy1) / 2.0);
    let (mut lx, mut ly) = l.dir2(ccx, ccy);
    let mut lz = 0.45 + 0.4 * (1.0 - lx.abs());
    let nrm = (lx * lx + ly * ly + lz * lz).sqrt();
    (lx, ly, lz) = (lx / nrm, ly / nrm, lz / nrm);
    let (bx, by, r, layer) = ball;
    let bif = bi as f32;
    let mut dabs: Vec<(f32, f32, f32, f32, f32)> = vec![];
    let mut y = by - r - 1.0;
    while y < by + r + 1.0 {
        let mut x = bx - r - 1.0;
        while x < bx + r + 1.0 {
            let (jx, jy) = ((hs(x, y + bif) - 0.5) * 2.2, (hs(y, x + bif) - 0.5) * 1.6);
            let (px_, py_) = (x + jx, y + jy);
            let (dx, dy) = (px_ - bx, py_ - by);
            let a = dy.atan2(dx);
            let re = r * (1.0 + 0.1 * (5.0 * a + bif).sin() + 0.06 * (11.0 * a + bif * 2.0).sin());
            let d = dx.hypot(dy) / re;
            if d <= 1.0 || (d < 1.12 && hs(px_, py_) < 0.35) {
                dabs.push((px_, py_, dx / re, dy / re, d.min(1.0)));
            }
            x += 2.0;
        }
        y += 1.6;
    }
    dabs.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (px_, py_, mut nx, mut ny, d) in dabs {
        let mut nz = (1.0 - d * d).max(0.0).sqrt();
        if cx1 - cx0 > 40.0 {
            let (gx, gy) = ((px_ - ccx) / ((cx1 - cx0) / 2.0), (py_ - ccy) / ((cy1 - cy0) / 2.0));
            let gd = gx.hypot(gy).min(1.0);
            nx = nx * 0.45 + gx * 0.55;
            ny = ny * 0.45 + gy * 0.55;
            nz = nz * 0.45 + (1.0 - gd * gd).max(0.0).sqrt() * 0.55;
            let nn = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
            (nx, ny, nz) = (nx / nn, ny / nn, nz / nn);
        }
        let diff = (nx * lx + ny * ly + nz * lz).max(0.0).powf(1.25);
        let vert = cl((py_ - cy0) / (cy1 - cy0).max(1.0));
        let ao = (0.55 + 0.45 * (1.0 - vert).powf(0.7)) * if layer == 0 { 0.62 } else { 1.0 } * (0.8 + 0.2 * nz);
        let sky_k = cl(0.5 - ny * 0.5 + 0.3);
        let alb = ramp(hs(px_ * 1.3, py_), layer);
        let mut c = l.shade(alb, diff * (0.85 + 0.3 * hs(py_, px_)), ao, sky_k);
        let rim = (1.0 - nz) * (nx * lx + ny * ly).max(0.0);
        if m.backlit > 0.0 && rim > 0.2 {
            c = mix(c, if m.night() { mix(alb, m.key, 0.3) } else { mix(alb, m.key, 0.55) }, cl(rim * m.backlit * 0.9));
        }
        if glint && diff > 0.82 && hs(px_, py_ * 2.1) < 0.05 && !m.night() {
            c = mix(c, mix(m.key, WHITE, 0.6), 0.75);
        }
        if haze > 0.0 {
            c = mix(c, m.haze, haze);
        }
        let (ix, iy) = (rnd(px_), rnd(py_));
        leaf_dab(cv, ix, iy, c, (hs(px_, py_ + 7.0) * 5.0) as usize);
        if let Some(o) = owner.as_deref_mut() {
            o.set(ix, iy, bi as u16 + 1);
        }
    }
}

// ---------------------------------------------------------------- islets
fn rock_tones(l: &Light, dep: f32) -> [Rgb; 3] {
    let hz = l.m.haze;
    [mix(l.sh(hx(0x5a4e50), 0.2), hz, dep), mix(l.sh(hx(0x7a6656), 0.45), hz, dep), mix(l.sh(hx(0x94806a), 0.85), hz, dep)]
}

/// A floating islet in the big island's style: grass cap, stepped rock, rounded drips, a small
/// leaf-stroke tree. `dress`: what the season has it wear, and its first tree's number. Returns its
/// thread fall, if it has one.
#[allow(clippy::too_many_arguments)]
fn islet<P: Paint>(cv: &mut P, l: &Light, x: f32, y: f32, s: f32, dep: f32, fall: bool, dress: Option<(Dress, usize)>) -> Option<(f32, f32, f32, i32, f32)> {
    let m = &l.m;
    let w = 24.0 * s;
    let rt = rock_tones(l, dep);
    let (lx, _) = l.dir2(x, y);
    for xx in (x - w) as i32..=(x + w) as i32 {
        let u = (xx as f32 + 0.5 - x) / w;
        if u.abs() >= 1.0 {
            continue;
        }
        let top = y - 2.0 * s * (1.0 - u * u);
        let drip = 4.0 * s * (xx as f32 * 0.9 / s + x).sin().max(0.0).powi(3);
        let bot = y + (14.0 * s * (1.0 - u * u).powf(1.4) + drip) * (1.0 - 0.15 * u.abs());
        for yy in top as i32..=bot as i32 {
            let snow = dress.map_or(0.0, |(d, _)| if m.snow > 0.5 { (d.step + 1) as f32 } else { 0.0 }).min((2.0 * s).ceil());
            let c = if snow > 0.0 && (yy as f32 - top) < snow + 1.0 {
                // (a shaded row under the white: white alone is lost against the clouds)
                mix(l.sh(if (yy as f32 - top) < snow { year::SNOW } else { year::SNOW_SH }, 0.95), m.haze, dep * 0.6)
            } else if (yy as f32 - top) < 2.0 * s {
                mix(l.sh(if (yy as f32 - top) < s { hx(0x78b450) } else { hx(0x4f8a3c) }, 0.95), m.haze, dep)
            } else {
                let f = (yy as f32 - top) / (bot - top).max(1.0);
                let side = u * if lx > 0.0 { 1.0 } else { -1.0 };
                let mut k = if side > 0.35 && f < 0.7 {
                    2
                } else if side > -0.3 {
                    1
                } else {
                    0
                };
                if f > 0.8 {
                    k = 0;
                }
                rt[k]
            };
            cv.pi(xx, yy, c);
        }
        if bot - bot.floor() > 0.4 {
            cv.pa(xx as f32, bot.floor() + 1.0, rt[0], 0.5);
        }
    }
    let greens = [hx(0x5a9e44), hx(0x6cb04c), hx(0x80c056), hx(0x98d066)];
    // (lifted at night, or the moon leaves them as dark as the green ones)
    let lift = |c: Rgb| c.map(|v| v * (1.0 + 0.8 * m.night));
    let blossom = year::BLOSSOM_TREE.map(lift);
    let russet = year::RUSSET_TREE.map(lift);
    // (petals let the daylight through: shaded like leaves, blossom came out slate grey)
    let thin = (1.0 - m.night) * (1.0 - cl(m.heat - 2.0));
    let (amb, amb_k, key_k) = (mix(m.amb, m.key, 0.55 * thin), m.amb_k * (1.0 + 1.6 * thin), m.key_k * (1.0 - 0.55 * thin));
    let mut petal = Light::new(Mood { amb, amb_k, key_k, ..*m }, 1.0, 1.0);
    (petal.sx, petal.sy) = (l.sx, l.sy);
    let n = if s > 0.9 { 2 } else { 1 };
    for j in 0..n {
        let tx = x + (j as f32 - 0.4) * w * 0.55;
        let r = 5.5 * s * (0.85 + 0.3 * hs(j as f32, x));
        let trunk_c = mix(l.sh(hx(0x6a4a34), 0.55), m.haze, dep);
        // (one that hasn't turned yet is still green; in winter it still has autumn's leaves)
        let (leaves, lit) = match dress {
            None => (greens, l),
            Some((d, i)) => match (d.season, year::turned(i + j, d.step)) {
                (Season::Winter, true) => {
                    bare_tree(cv, l, tx, y - 2.0 * s, r, dep);
                    continue;
                }
                (Season::Autumn, true) | (Season::Winter, false) => (russet, l),
                (Season::Spring, true) => (blossom, &petal),
                _ => (greens, l),
            },
        };
        for k in 0..(r * 0.9) as i32 {
            cv.p(tx, y - 2.0 * s - k as f32, trunk_c);
        }
        let (ccx, ccy) = (tx, y - 2.0 * s - r * 1.5);
        let balls = [(ccx, ccy, r, 1u8), (ccx - r * 0.5, ccy + r * 0.3, r * 0.7, 1), (ccx + r * 0.55, ccy + r * 0.25, r * 0.65, 1)];
        let bx = (ccx - r * 1.5, ccy - r, ccx + r * 1.5, ccy + r);
        let ramp = |h: f32, _layer: u8| leaves[((h * 4.0) as usize).min(3)];
        for (bi, b) in balls.iter().enumerate() {
            foliage_ball(cv, lit, bi, *b, bx, &ramp, false, dep * 0.3, None);
        }
    }
    if fall { Some((x + w * 0.45, y + 2.0, y + 70.0 * s, ((2.0 * s) as i32).max(2), dep)) } else { None }
}

/// An islet's tree in winter, its foot at (`x`, `y`): a trunk, two forks a side and a tip, one px
/// strokes, with a little snow on each.
fn bare_tree<P: Paint>(cv: &mut P, l: &Light, x: f32, y: f32, r: f32, dep: f32) {
    let k = mix(l.sh(year::BARK, 0.6), l.m.haze, dep * 0.6);
    let snow = mix(l.sh(year::SNOW, 0.95), l.m.haze, dep * 0.4);
    let tall = (r * 1.6).round();
    for q in 0..=tall as i32 {
        cv.p(x, y - q as f32, k);
    }
    let snows = l.m.snow > 0.5; // (not on fire)
    if snows {
        cv.p(x, y - tall - 1.0, snow);
    }
    for (side, at, len) in [(-1.0, 0.35, 0.6), (1.0, 0.45, 0.6), (-1.0, 0.7, 0.32), (1.0, 0.78, 0.28)] {
        let (y0, n) = (y - (tall * at).round(), (r * len).round().max(1.0));
        for q in 1..=n as i32 {
            cv.p(x + side * q as f32, y0 - q as f32, k);
        }
        if snows {
            cv.p(x + side * n, y0 - n - 1.0, snow);
        }
    }
}

/// A thin waterfall as a crisp ribbon: edge, body, streaks that slide down in colour only.
pub fn thread_fall<P: Paint>(cv: &mut P, m: &Mood, f: (f32, f32, f32, i32, f32), t: f64, behind: Option<&dyn Fn(i32, i32) -> bool>) {
    let (x, y0, y1, w, dep) = f;
    let body = mix(hx(0xd8eefc), m.haze, dep);
    let edge = mix(hx(0xa8cce8), m.haze, dep);
    let hi = mix(WHITE, m.haze, dep * 0.6);
    let y1 = y1.min(cv.h() as f32);
    let shift = (t * 18.0).floor() as i32;
    for y in y0 as i32..y1 as i32 {
        let f = (y as f32 - y0) / (y1 - y0).max(1.0);
        for q in 0..w {
            let mut c = if (q == 0 || q == w - 1) && w > 2 { edge } else { body };
            if hs((q + x as i32) as f32, ((y - shift).div_euclid(5)) as f32) < 0.3 && q != 0 && q != w - 1 {
                c = hi;
            }
            if f > 0.75 && hs((q + y) as f32, x) > 1.2 - f {
                continue;
            }
            // (it falls in the distance: the island hides it)
            if behind.is_some_and(|h| h((x + q as f32).round() as i32, y)) {
                continue;
            }
            cv.p(x + q as f32, y as f32, c);
        }
    }
}

// ---------------------------------------------------------------- the island
fn island_body<P: Paint>(cv: &mut P, l: &Light, g: &Geo, x0: i32, x1: i32) {
    let m = &l.m;
    let bounce = mix(m.cloud_lit, m.key, 0.2);
    let rim_dark = mix(m.amb, BLACK, 0.55);
    for x in x0.max(0)..x1.min(g.w) {
        let xf = x as f32;
        let top = g.surf[x as usize].round() as i32;
        let bot = g.under[x as usize];
        let bi = bot as i32;
        let (lx, _) = l.dir2(xf, (top as f32 + bot) / 2.0);
        for y in (top + 4)..(bi + 1).min(g.h) {
            let d = (y - top) as f32;
            let f = (y - top) as f32 / (bot - top as f32).max(1.0);
            let wav = 2.5 * (xf * 0.035 + 1.3).sin() + 1.5 * (xf * 0.11).sin();
            let (mut alb, diff) = if d < 7.0 + wav * 0.3 {
                (if hs((x / 3) as f32, y as f32) < 0.06 { hx(0x7a5a3a) } else { hx(0x4a3324) }, 0.3)
            } else if f < 0.38 + wav / 60.0 {
                (hx(0x6e5440), 0.32)
            } else if f < 0.68 + wav / 50.0 {
                (hx(0x7a6a5a), 0.3)
            } else {
                (hx(0x5c5466), 0.26)
            };
            for sf in [0.38, 0.68] {
                if (f - (sf + wav / 55.0)).abs() < 0.5 / (bot - top as f32).max(1.0) {
                    alb = mix(alb, BLACK, 0.3);
                }
            }
            let mut c = l.shade(alb, diff + 0.12 + 0.18 * if lx > 0.0 { 1.0 } else { 0.0 } * (1.0 - f), 0.95 - 0.35 * f, 1.0);
            if bot - (y as f32) < 4.0 {
                c = mix(c, l.sh(mix(alb, bounce, 0.5), 0.6), 0.45 * (1.0 - (bot - y as f32) / 4.0));
            }
            if y == bi {
                c = mix(c, rim_dark, 0.45);
            }
            cv.put(x, y, c);
        }
        if bot - bi as f32 > 0.35 && bi + 1 < g.h {
            cv.pa(xf, (bi + 1) as f32, mix(l.sh(hx(0x5c5466), 0.3), rim_dark, 0.4), 0.5);
        }
    }
}

/// Chunky lit stones set into the rock: three tones each from the key light, a dark seat under.
fn stones<P: Paint>(cv: &mut P, l: &Light, g: &Geo, seed: f32) {
    let (cw, ch) = (9, 6);
    let ytop = (g.gy + 6) as f32;
    for gx in -1..g.w / cw + 2 {
        for gyy in (ytop as i32 / ch)..(g.h / ch + 1) {
            let (gxf, gyf) = (gx as f32, gyy as f32);
            if hs(gxf * 1.3, gyf + seed) > 0.2 {
                continue;
            }
            let sx = gx as f32 * cw as f32 + hs(gxf, gyf * 2.1 + seed) * cw as f32;
            let sy = gyy as f32 * ch as f32 + hs(gyf, gxf * 1.7 + seed) * ch as f32;
            let ybot = g.under_at(sx) - 3.0;
            if sy < ytop + 7.0 || sy > ybot - 4.0 {
                continue;
            }
            let r = 1.2 + 1.8 * hs(gxf + 5.0, gyf + seed);
            let f = (sy - ytop) / (ybot - ytop).max(1.0);
            let alb = mix(hx(0x8a7460), hx(0x6c6474), f);
            let (lx, ly) = l.dir2(sx, sy);
            for yy in (sy - r) as i32..(sy + r) as i32 + 2 {
                for xx in (sx - r * 1.3) as i32..(sx + r * 1.3) as i32 + 2 {
                    let (dxn, dyn_) = ((xx as f32 + 0.5 - sx) / (r * 1.3), (yy as f32 + 0.5 - sy) / r);
                    let d = dxn * dxn + dyn_ * dyn_;
                    if d <= 1.0 {
                        let diff = dxn * lx + dyn_ * ly + 0.3;
                        let k = if diff > 0.55 {
                            0.58
                        } else if diff > 0.05 {
                            0.4
                        } else {
                            0.26
                        };
                        cv.pi(xx, yy, l.shade(alb, k, 0.85 - 0.3 * f, 1.0));
                    } else if d <= 1.5 && dyn_ > 0.3 {
                        cv.pi(xx, yy, l.shade(mix(alb, BLACK, 0.45), 0.2, 0.8, 1.0));
                    }
                }
            }
        }
    }
}

/// Moss clumps and short vines hanging off the underside.
fn moss<P: Paint>(cv: &mut P, l: &Light, g: &Geo) {
    let mc = [l.sh(hx(0x3f6e30), 0.35), l.sh(hx(0x5a8f3c), 0.7), l.sh(hx(0x86b85a), 1.0)];
    let w = g.w as f32;
    for i in 0..(g.w / 7) {
        let fi = i as f32;
        let x = hs(fi, 4.4) * w;
        if hs(fi, 8.8) < 0.45 {
            continue;
        }
        let b = g.under_at(x);
        let wdt = 2 + (hs(fi, 2.2) * 4.0) as i32;
        let mut hgt = 1;
        for q in 0..wdt {
            hgt = 1 + (2.5 * (PI * (q as f32 + 0.5) / wdt as f32).sin() * (0.6 + 0.6 * hs(fi, q as f32))) as i32;
            for k in -1..hgt {
                let c = if k == -1 {
                    mc[2]
                } else if k < hgt - 1 {
                    mc[1]
                } else {
                    mc[0]
                };
                cv.p(x + q as f32, g.under_at(x + q as f32) + k as f32, c);
            }
        }
        if !g.small && hs(fi, 1.1) < 0.35 {
            let ln = 4 + (hs(fi, 6.6) * 12.0) as i32;
            for k in 0..ln {
                let vx = x + 1.0 + (k as f32 * 0.5 + fi).sin() * 0.6;
                let y = b + (hgt + k) as f32;
                cv.p(vx, y, if k % 3 != 0 { mc[1] } else { mc[2] });
                if k % 4 == 2 {
                    cv.p(vx + if (k / 4) % 2 == 1 { 1.0 } else { -1.0 }, y, mc[2]);
                }
            }
        }
    }
}

/// The roots: memory. They dangle from the underside below the tree (the sap is drawn per
/// frame, as far as RAM is used). Returns each root's path (x, y, t along it).
fn roots<P: Paint>(cv: &mut P, l: &Light, g: &Geo) -> Vec<Vec<(f32, f32, f32)>> {
    let h = g.h as f32;
    let n = if g.small { 4 } else { 7 };
    let mut out = vec![];
    let lit = l.sh(hx(0x9a7c60), 0.75);
    let mid = l.sh(hx(0x7a6048), 0.4);
    let dk = l.sh(hx(0x4e3c2e), 0.25);
    for j in 0..n {
        let jf = j as f32;
        let c = (n - 1) as f32 / 2.0;
        let rx0 = g.tx + (jf - c) * g.cw * 0.085 + 4.0 * hs(jf, 3.0);
        let ry0 = g.under_at(rx0) - 1.0;
        let ln = ((h - ry0) * (0.55 + 0.55 * hs(jf, 2.0)) + 14.0) * if g.small { 0.5 } else { 1.0 };
        let mut pts = vec![];
        for i in 0..ln as i32 {
            let t = i as f32 / ln;
            let x = rx0 + (t * 4.2 + jf * 1.3).sin() * 4.0 * t + (jf - c) * 3.0 * t;
            let y = ry0 + i as f32;
            if y >= h {
                break;
            }
            pts.push((x, y, t));
            let w = 3.2 * (1.0 - t).powf(0.9) + 1.0;
            let wr = w.round() as i32;
            for q in 0..wr {
                let cc = if q == 0 {
                    lit
                } else if q == wr - 1 {
                    dk
                } else {
                    mid
                };
                cv.p(x + q as f32 - w / 2.0, y, cc);
            }
            if i % 11 == 7 && t > 0.2 {
                let sd = if hs(jf, i as f32) < 0.5 { 1.0 } else { -1.0 };
                for k in 0..3 + (hs(i as f32, jf) * 3.0) as i32 {
                    cv.p(x + sd * (w / 2.0 + k as f32), y + k as f32 * 0.6, mid);
                }
            }
        }
        out.push(pts);
    }
    out
}

/// How white the grass is: in a dressed winter its blades are frosted, as in the standard look.
fn frost(m: &Mood, dressed: bool) -> f32 {
    if m.snow > 0.5 && dressed { 0.45 } else { 0.0 }
}

/// The grass lip: a lit top row, a short dark band, tufts that overhang the cut edge, and blade
/// clusters with backlit tips (one crisp pixel each). `skip`: spans kept clear (beds, pond);
/// `flowers`: a few of its own, where no season lays any.
fn grass<P: Paint>(cv: &mut P, l: &Light, g: &Geo, skip: &[(i32, i32)], straw: f32, flowers: bool) {
    let m = &l.m;
    let snow = m.snow > 0.5;
    let white = frost(m, !flowers);
    let straw_c = |c: Rgb| mix(mix(c, hx(0xc8b070), straw), hx(0xe8eef6), white);
    let (g_lit, g_mid, g_dk) = (straw_c(hx(0x8cc860)), straw_c(hx(0x6aa84a)), straw_c(hx(0x3f6e30)));
    let (cl_, cm, cd) = (l.sh(g_lit, 0.95), l.sh(g_mid, 0.7), l.sh(g_dk, 0.35));
    let tipc = mix(mix(m.key, WHITE, 0.3), cl_, 0.5);
    let skip_at = |x: i32| skip.iter().any(|&(a, b)| a <= x && x <= b);
    for x in 0..g.w {
        let xf = x as f32;
        let y = g.surf[x as usize].round();
        let (lx, _) = l.dir2(xf, y);
        for k in 0..4 {
            let c = if k == 0 {
                if snow { l.sh(hx(0xf4f8ff), 0.95) } else { cl_ }
            } else if k < 2 {
                cm
            } else {
                cd
            };
            cv.p(xf, y + k as f32, c);
        }
        let hgt = (3.0 * (xf * 0.31 + 1.7 * (xf * 0.07).sin()).sin().max(0.0).powi(2)) as i32 + if hs(xf, 3.3) < 0.12 { 2 } else { 0 };
        for k in 0..hgt {
            cv.p(xf, y + 4.0 + k as f32, if k < hgt - 1 { cm } else { cd });
        }
        if skip_at(x) {
            continue;
        }
        let cluster = 0.5 + 0.5 * (xf * 0.23 + 2.0 * (xf * 0.05).sin()).sin();
        if hs(xf, 7.7) < 0.35 + 0.5 * cluster {
            let h = 1 + (hs(xf, 2.2) * 5.0 * (0.4 + 0.6 * cluster)) as i32 + if hs(xf, 9.0) < 0.08 { 2 } else { 0 };
            let lean = if hs(xf, 4.4) < 0.3 {
                1.0
            } else if hs(xf, 4.4) > 0.85 {
                -1.0
            } else {
                0.0
            };
            for j in 1..=h {
                let t = j as f32 / h as f32;
                let mut c = if t < 0.4 { cm } else { cl_ };
                if m.backlit > 0.5 && t > 0.6 && lx.abs() > 0.5 && h > 3 {
                    c = tipc;
                }
                cv.p(xf + if t > 0.6 { lean } else { 0.0 }, y - j as f32, c);
            }
        }
    }
    // a few meadow flowers (crisp 4-pixel crosses) away from the beds and play spots
    for j in 0..if flowers { g.w / 9 } else { 0 } {
        let fx = hs(j as f32, 1.9) * g.w as f32;
        if skip.iter().any(|&(a, b)| (a - 6) as f32 <= fx && fx <= (b + 6) as f32) {
            continue;
        }
        let fy = g.surf_at(fx) - 2.0 - (hs(j as f32, 4.2) * 3.0).floor();
        let fc = if m.night() { hx(0xe8ecff) } else { [hx(0xf4c0d1), hx(0xfbeaf0), hx(0xfac775), hx(0xc8b8f0)][(j % 4) as usize] };
        let lit = if m.night() { fc } else { l.sh(fc, 0.95) };
        for (dx, dy) in [(0.0, 0.0), (-1.0, 0.0), (1.0, 0.0), (0.0, -1.0)] {
            cv.p(fx + dx, fy + dy, lit);
        }
        cv.p(fx, fy + 1.0, cd);
    }
}

/// A pond scooped into the meadow: water lit by the sky, a bright surface line, stones at the
/// banks. Returns its waterfall (x, top y, bottom, width).
fn pond<P: Paint>(cv: &mut P, l: &Light, g: &Geo, x0: i32, x1: i32) -> (f32, f32, f32, i32) {
    let m = &l.m;
    let y = g.surf_at((x0 + x1) as f32 / 2.0) as i32 + 1;
    let wt = if m.night() { mix(m.sky[3], hx(0x8aa0d0), 0.5) } else { mix(m.sky[3], WHITE, 0.3) };
    let wm = mix(mix(m.sky[2], hx(0x5ab8c8), 0.55), WHITE, 0.1);
    let wd = mix(m.sky[1], hx(0x2a6a88), 0.55);
    let bank = l.sh(hx(0x4a3324), 0.3);
    for x in x0..x1 {
        let u = (x as f32 + 0.5 - (x0 + x1) as f32 / 2.0) / ((x1 - x0) as f32 / 2.0);
        let dpt = 9.0 * (1.0 - u.abs().powf(2.5)).max(0.0).sqrt();
        for k in -3..=dpt as i32 {
            if k < 0 {
                let c = cv.get(x as f32, (y - 7) as f32);
                cv.pi(x, y + k, c); // clear the grass lip above the water
                continue;
            }
            let mut c = if k == 0 {
                wt
            } else if (k as f32) < dpt * 0.55 {
                wm
            } else {
                wd
            };
            if k == 0 && hs(x as f32, 2.0) < 0.2 {
                c = WHITE;
            }
            if k > 0 && (k as f32) < dpt * 0.55 && hs((x / 3) as f32, k as f32) < 0.08 {
                c = mix(wm, WHITE, 0.4);
            }
            cv.pi(x, y + k, c);
        }
        cv.pi(x, y + dpt as i32 + 1, bank);
        cv.pi(x, y + dpt as i32 + 2, mix(bank, BLACK, 0.2));
    }
    for xs in [x0 - 4, x1 - 1] {
        for (ox, oy) in [(0, 0), (1, 0), (2, 0), (3, 0), (0, 1), (1, 1), (2, 1), (3, 1), (1, -1), (2, -1)] {
            cv.pi(xs + ox, y - 1 + oy, l.sh(hx(0x9a8a7a), if oy < 0 || (oy == 0 && ox < 3) { 0.95 } else { 0.45 }));
        }
    }
    ((x1 + 3) as f32, y as f32, g.h as f32, 4)
}

/// A raised bed: mounded tilled soil with furrow marks, a plank front with a lit top edge, two
/// posts with caps.
fn bed<P: Paint>(cv: &mut P, l: &Light, x0: i32, x1: i32, gy: i32) {
    let (soil_t, soil_m, soil_d) = (l.sh(hx(0x7a5638), 0.85), l.sh(hx(0x4a3424), 0.45), l.sh(hx(0x2e2218), 0.3));
    let (pl_t, pl_m, pl_d) = (l.sh(hx(0xb08050), 0.95), l.sh(hx(0x8a5e34), 0.55), l.sh(hx(0x5e3e22), 0.3));
    for x in x0 + 2..x1 - 1 {
        let t = (x - x0) as f32 / (x1 - x0).max(1) as f32;
        let mound = if 0.05 < t && t < 0.95 { 2 } else { 1 };
        cv.pi(x, gy - mound, soil_t);
        for k in -mound + 1..=0 {
            cv.pi(x, gy + k, if (x - x0) % 6 != 0 { soil_m } else { soil_d });
        }
        for k in 1..6 {
            let mut c = if k == 1 {
                pl_t
            } else if k == 5 {
                pl_d
            } else {
                pl_m
            };
            if k == 3 && (x - x0) % 23 == 11 {
                c = pl_d;
            }
            cv.pi(x, gy + k, c);
        }
        if hs(x as f32, 4.4) < 0.07 {
            cv.pi(x, gy - mound - 1, l.sh(hx(0x9a8a72), 0.9));
        }
    }
    for px_ in [x0, x1 - 3] {
        let (lx, _) = l.dir2(px_ as f32, gy as f32);
        for yy in gy - 6..gy + 7 {
            for k in 0..3 {
                let c = if (k == 0) == (lx < 0.0) {
                    pl_t
                } else if k == 2 {
                    pl_d
                } else {
                    pl_m
                };
                cv.pi(px_ + k, yy, c);
            }
        }
        for k in -1..4 {
            cv.pi(px_ + k, gy - 7, pl_t);
        }
        cv.pi(px_ - 1, gy - 6, pl_d);
        cv.pi(px_ + 3, gy - 6, pl_d);
    }
}

/// The pixels of a bed's two posts (as `bed` draws them), for a bed from `x0` to `x1` on the
/// ground line `gy`: they stand in front of the runs in their slots (see `Play::draw`).
pub fn post_px(x0: i32, x1: i32, gy: i32) -> Vec<(i32, i32)> {
    let mut v = vec![];
    for px_ in [x0, x1 - 3] {
        for yy in gy - 6..gy + 7 {
            v.extend((0..3).map(|k| (px_ + k, yy)));
        }
        v.extend((-1..4).map(|k| (px_ + k, gy - 7)));
        v.push((px_ - 1, gy - 6));
        v.push((px_ + 3, gy - 6));
    }
    v
}

// ---------------------------------------------------------------- the Guardian
/// The trunk's rows from the skeleton (HD px): centre and half width per y, the foot flared; it
/// swells round the sap gauge's window so the swap vessels fit in the grooves either side.
fn trunk_rows(g: &Geo) -> (i32, Vec<(f32, f32)>) {
    let pts: Vec<(f32, f32, f32)> = g.skel.trunk.iter().map(|&(x, y, w)| (x * K, y * K, w * K)).collect();
    if pts.len() < 2 {
        return (0, vec![]);
    }
    let at = |y: f32| -> (f32, f32) {
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            if b.1 <= y && y <= a.1 {
                let f = (a.1 - y) / (a.1 - b.1).max(1e-6);
                return (a.0 + (b.0 - a.0) * f, a.2 + (b.2 - a.2) * f);
            }
        }
        let l = pts[pts.len() - 1];
        if y < l.1 { (l.0, l.2) } else { (pts[0].0, pts[0].2) }
    };
    let top = pts[pts.len() - 1].1.round() as i32;
    let foot = g.surf_at(pts[0].0).round() as i32 + 1;
    let w0 = pts[0].2;
    let gg = super::pine::gauge(g);
    let mut rows = vec![];
    for y in top..=foot {
        let t = cl((y - top) as f32 / (foot - top).max(1) as f32);
        let (mut cx, mut w) = at(y as f32);
        if let Some(gg) = gg {
            let d = (gg.yt - y).max(y - gg.yb).max(0) as f32;
            let nr = 1.0 - sm(0.0, 8.0, d);
            cx += (gg.x0 as f32 + gg.w as f32 / 2.0 - cx) * nr;
            w = w.max((gg.w + 12) as f32 * nr);
            if y > gg.yb {
                // (below the gauge the trunk stays close to the swell's width: the roots spread
                // the foot, so a narrow window's tree doesn't stand on a wide wedge)
                w = w.min((gg.w + 12) as f32 * 1.1);
            }
        }
        // the foot flares out onto the knoll
        rows.push((cx, w / 2.0 + t.powi(6) * w0 * 0.15));
    }
    (top, rows)
}

/// The swap vessels' columns per trunk row (left, right): in the bark grooves either side of the
/// gauge, running together up the middle where the trunk thins.
fn vessel_cols(g: &Geo, top: i32, rows: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let gg = super::pine::gauge(g);
    let mut cols: Vec<(f32, f32)> = rows
        .iter()
        .enumerate()
        .map(|(i, &(cx, hw))| {
            let y = top + i as i32;
            if let Some(gg) = gg.filter(|gg| (gg.yt - 2..=gg.yb + 2).contains(&y)) {
                return ((gg.x0 - 4) as f32, (gg.x0 + gg.w + 3) as f32);
            }
            let off = (hw - 3.0).clamp(0.0, gg.map(|gg| gg.w as f32 / 2.0 + 3.5).unwrap_or(hw * 0.3));
            ((cx - off).round(), (cx + off).round())
        })
        .collect();
    // (a vessel moves at most a pixel a row, outward from the gauge: a bead never jumps sideways)
    let n = cols.len();
    let anchor = gg.map(|gg| ((gg.yt - top).clamp(0, n as i32 - 1) as usize, (gg.yb - top).clamp(0, n as i32 - 1) as usize));
    let (a, b) = anchor.unwrap_or((0, 0));
    let step = |prev: (f32, f32), cur: &mut (f32, f32)| {
        cur.0 = cur.0.clamp(prev.0 - 1.0, prev.0 + 1.0);
        cur.1 = cur.1.clamp(prev.1 - 1.0, prev.1 + 1.0);
    };
    for i in (b + 1)..n {
        let p = cols[i - 1];
        step(p, &mut cols[i]);
    }
    for i in (0..a).rev() {
        let p = cols[i + 1];
        step(p, &mut cols[i]);
    }
    cols
}

fn trunk<P: Paint>(cv: &mut P, l: &Light, top: i32, rows: &[(f32, f32)]) -> Vec<(i32, i32)> {
    let m = &l.m;
    let n = rows.len().max(1) as f32;
    let mut wood = vec![];
    for (i, &(cxr, hw)) in rows.iter().enumerate() {
        let y = top + i as i32;
        let t = i as f32 / n;
        let (lx, _) = l.dir2(cxr, y as f32);
        for x in (cxr - hw) as i32..=(cxr + hw) as i32 {
            let u = (x as f32 - cxr) / hw.max(0.5);
            let nz = (1.0 - u * u).max(0.0).sqrt();
            let diff = cl(u * lx + nz * 0.45);
            let mut alb = hx(0x7a5a40);
            let gq = (x as f32 - cxr + 1.4 * (y as f32 * 0.21).sin() + 0.8 * (y as f32 * 0.07 + x as f32).sin()).rem_euclid(4.0);
            if gq < 1.0 && u.abs() < 0.85 {
                alb = mix(alb, hx(0x3a2618), 0.55);
            }
            if diff < 0.3 && hs((x / 2) as f32, (y / 3) as f32) < 0.35 && t > 0.3 {
                alb = mix(alb, hx(0x6a8a4a), 0.5);
            }
            let mut c = l.shade(alb, (diff * 4.0).round() / 4.0, 0.75 + 0.25 * t, 1.0);
            if (1.0 - nz) * (u * lx).max(0.0) > 0.5 {
                c = mix(c, mix(m.key, WHITE, 0.3), 0.35 * m.backlit);
            }
            cv.pi(x, y, c);
            wood.push((x, y));
        }
    }
    wood
}

/// The swap vessels in the trunk (static part: the channels and the fill; beads move per frame).
/// They run on up behind the pads (only the bark shows them).
fn vessels<P: Paint>(cv: &mut P, l: &Light, top: i32, cols: &[(f32, f32)], swap: f32, owner: &Owner) {
    let n = cols.len() as i32;
    if n < 8 {
        return;
    }
    let (y0, y1) = ((n as f32 * 0.12) as i32, n - 3);
    let h = (y1 - y0) as f32;
    let fill_to = y1 as f32 - h * swap;
    let mint = hx(0x9ccbb8);
    for i in y0..=y1 {
        let (lx, rx) = cols[i as usize];
        let y = top + i;
        let groove = l.sh(hx(0x3a2a1e), 0.4);
        for x in [lx, rx] {
            if owner.get(x as i32, y) == 0 {
                cv.p(x, y as f32, groove);
            }
        }
        if i as f32 >= fill_to && owner.get(lx as i32, y) == 0 {
            cv.p(lx, y as f32, l.sh(mix(mint, hx(0x3a5a4a), 0.45), 0.4));
        }
    }
}

/// The limbs `which` picks (tapered, lit along their top edge). Returns the bough's underside
/// and top per column, and the limbs' pixels (for the pads' shadows).
fn limbs<P: Paint>(cv: &mut P, l: &Light, g: &Geo, which: &dyn Fn(usize) -> bool) -> (Vec<f32>, Vec<f32>, Vec<(i32, i32)>) {
    let mut under = vec![f32::NAN; g.w as usize];
    let mut over = vec![f32::NAN; g.w as usize];
    let mut wood = vec![];
    for (li, (path, w0, w1)) in g.skel.limbs.iter().enumerate() {
        if !which(li) {
            continue;
        }
        let q: Vec<(f32, f32)> = path.iter().map(|&(x, y)| (x * K, y * K)).collect();
        let mut pts = vec![];
        for s in q.windows(2) {
            let ((ax, ay), (bx, by)) = (s[0], s[1]);
            let n = ((bx - ax).hypot(by - ay) / 0.5).max(1.0) as i32;
            for k in 0..=n {
                let f = k as f32 / n as f32;
                pts.push((ax + (bx - ax) * f, ay + (by - ay) * f));
            }
        }
        let np = pts.len().max(2) as f32;
        for (i, &(x, y)) in pts.iter().enumerate() {
            let t = i as f32 / (np - 1.0);
            let w = ((w0 + (w1 - w0) * t) * K).max(2.0);
            for k in (-w / 2.0) as i32..=(w / 2.0) as i32 {
                let c = if k == (-w / 2.0) as i32 { l.sh(hx(0x9a7656), 0.9) } else { l.sh(hx(0x7a5a40), if k < 0 { 0.55 } else { 0.25 }) };
                cv.p(x, y + k as f32, c);
                wood.push((rnd(x), rnd(y + k as f32)));
            }
            if li == 0 {
                let xi = x.round() as i32;
                if (0..g.w).contains(&xi) {
                    let (u, o) = (&mut under[xi as usize], &mut over[xi as usize]);
                    let (v, vt) = (rnd(y + (w / 2.0) as i32 as f32) as f32 + 1.0, rnd(y + (-w / 2.0) as i32 as f32) as f32);
                    *u = if u.is_nan() { v } else { u.max(v) };
                    *o = if o.is_nan() { vt } else { o.min(vt) };
                }
            }
        }
    }
    (under, over, wood)
}

/// The swing's anchors on the bough (HD px): the ropes' x where the standard tree ties them, the
/// bough's top and underside there, and the seat 13 px over the grass (where the players sit;
/// 6 on the tree panel).
fn swing_geo(g: &Geo, under: &[f32], over: &[f32]) -> Option<crate::ui::pine::SwingGeo> {
    let s = g.skel.swing?;
    // (where the play spots put it, else where the standard tree ties it; nudged toward the
    // trunk until both ropes sit on the bough)
    let half = (s.ax[1] - s.ax[0]) * K / 2.0;
    let mid0 = g.spots.swing.unwrap_or((s.ax[0] + s.ax[1]) / 2.0 * K);
    let on = |x: i32| x >= 0 && (x as usize) < under.len() && !under[x as usize].is_nan() && !over[x as usize].is_nan();
    let mid = (0..24).map(|d| mid0 + d as f32).find(|m| on((m - half).round() as i32) && on((m + half).round() as i32))?;
    let mut sg = crate::ui::pine::SwingGeo::default();
    for r in 0..2 {
        let x = (mid + if r == 0 { -half } else { half }).round() as i32;
        (sg.ax[r], sg.top[r], sg.bot[r]) = (x as f32, over[x as usize], under[x as usize]);
    }
    // (the tree panel's swing, with no beds, hangs lower: Elder Moss needs the room)
    sg.seat_y = (g.surf_at(mid) - if g.beds.is_empty() && g.spots == Spots::default() { 6.0 } else { 13.0 }).round();
    (sg.seat_y - sg.bot[0].max(sg.bot[1]) >= 8.0).then_some(sg)
}

// ---------------------------------------------------------------- blossoms
/// A blossom on the crown's rim, crisp (no spikes, no soft edges): a small one is a plus in its
/// agent's tint round a honey centre; a honey bloom (a million tokens) is a round five-pixel
/// flower, lit at its top left.
pub fn blossom<P: Paint>(cv: &mut P, x: i32, y: i32, c: Rgb, center: Rgb, honey: bool) {
    if honey {
        for dy in -2i32..=2 {
            for dx in -2i32..=2 {
                if dx * dx + dy * dy > 4 {
                    continue;
                }
                let k = if dx + dy < 0 {
                    mix(HONEY, WHITE, 0.35)
                } else if dx + dy > 1 {
                    mix(HONEY, hx(0xa06010), 0.4)
                } else {
                    HONEY
                };
                cv.pi(x + dx, y + dy, k);
            }
        }
        cv.pi(x, y, hx(0xfff1c0));
        return;
    }
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1)] {
        cv.pi(x + dx, y + dy, c);
    }
    cv.pi(x, y + 1, mix(c, BLACK, 0.25));
    cv.pi(x, y, center);
}

// ---------------------------------------------------------------- the builder (in slices)
/// Builds a layer a slice at a time: `step` does one bounded piece of work and says whether
/// the layer is finished. The result is identical however it is sliced.
pub struct Builder {
    pub inp: Inputs,
    pub geo: Geo,
    l: Light,
    img: Buf8,
    stage: u32,
    sub: i32,
    owner: Owner,
    limb_y: Vec<f32>,
    limb_top: Vec<f32>,
    /// the trunk's and limbs' pixels (the pads cast their shadows on them)
    wood: Vec<(i32, i32)>,
    vessels: Vec<(f32, f32)>,
    vessel_top: i32,
    gauge: Option<(super::pine::Gauge, f32)>,
    trunk_top: i32,
    trunk_rows: Vec<(f32, f32)>,
    roots: Vec<Vec<(f32, f32, f32)>>,
    fall: Option<(f32, f32, f32, i32)>,
    threads: Vec<(f32, f32, f32, i32, f32)>,
    fruit: Vec<(f32, f32, Rgb)>,
    crown_top: Vec<(i32, i32)>,
    /// the data the marks are drawn from (not part of the geometry)
    pub data: Data,
    /// on fire: what the frames need, and the layer as it was before a stage (what a stage
    /// painted is what changed)
    fire: Option<super::fire::Fire>,
    snap: Vec<[u8; 3]>,
    charred: bool,
}

/// What the crown's marks show (in `Inputs` quantized; here at full precision).
#[derive(Clone, Debug, Default)]
pub struct Data {
    pub cats: [f32; 6],
    pub swap: f32,
    pub big_fruit: u8,
}

const ROWS: i32 = 48;

impl Builder {
    pub fn new(inp: Inputs, geo: Geo, mood: Mood, data: Data) -> Builder {
        let l = Light::new(mood, inp.w as f32, geo.horizon as f32);
        let cbox = super::pine::crown_box(&geo);
        let owner = Owner::new(cbox.0 as i32 - 4, cbox.1 as i32 - 4, cbox.2 as i32 + 4, cbox.3 as i32 + 4);
        Builder {
            img: Buf8::new(inp.w, inp.h),
            l,
            stage: 0,
            sub: 0,
            owner,
            limb_y: vec![],
            limb_top: vec![],
            wood: vec![],
            vessels: vec![],
            vessel_top: 0,
            gauge: None,
            trunk_top: 0,
            trunk_rows: vec![],
            roots: vec![],
            fall: None,
            threads: vec![],
            fruit: vec![],
            crown_top: vec![],
            fire: (inp.ld >= 3).then(super::fire::Fire::default),
            snap: vec![],
            charred: false,
            data,
            inp,
            geo,
        }
    }

    /// Do one slice of work; true once the layer is complete.
    pub fn step(&mut self) -> bool {
        let (w, h) = (self.inp.w, self.inp.h);
        let g = &self.geo;
        let l = self.l;
        let cv = &mut self.img;
        match self.stage {
            0 => {
                // the sky, a band of rows at a time
                let y0 = self.sub;
                sky_rows(cv, &l, g.horizon, y0, y0 + ROWS);
                if self.fire.is_some() {
                    super::fire::hell_sky(cv, g.horizon, y0, y0 + ROWS);
                }
                self.sub += ROWS;
                if self.sub < h {
                    return false;
                }
            }
            1 => {
                stars(cv, &l, g.horizon);
                sun_disc(cv, &l);
                if let Some(f) = self.fire.as_mut() {
                    f.cls = vec![super::fire::C_SKY; (w * h) as usize];
                }
            }
            2 => {
                // the CPU weather: calm keeps a few small clouds, busy builds cumulus, sweaty
                // raises the thunderhead, on fire a dark plume lit from below
                match self.inp.ld {
                    0 => clouds(cv, &l, g.horizon, 0.5, 0.8),
                    1 => clouds(cv, &l, g.horizon, 1.0, 1.0),
                    2 => {
                        thunderhead(cv, &l, g.horizon, 0.85);
                        clouds(cv, &l, g.horizon, 0.5, 0.9);
                    }
                    // on fire: no thunderhead; a big volcano rises behind the cloud sea
                    _ => {
                        if let Some(f) = self.fire.as_mut() {
                            f.volc = super::fire::volcano(cv, g, &l, &mut f.cls);
                            self.snap = cv.px.clone();
                        }
                    }
                }
            }
            3..=5 => cloud_sea_bank(cv, &l, g.horizon as f32 + 2.0, (self.stage - 3) as usize),
            6 => {
                cloud_sea_bank(cv, &l, g.horizon as f32 + 2.0, 3);
                cloud_sea_bank(cv, &l, g.horizon as f32 + 2.0, 4);
                // on fire: the sea lit from below
                if let Some(f) = self.fire.as_mut() {
                    f.seams = super::fire::sea_from_below(cv, &self.snap, &mut f.cls, g.horizon);
                    self.snap = cv.px.clone();
                }
            }
            7 => {
                let isl: &[(f32, f32, f32, f32)] = if g.small {
                    &[(0.12, 0.62, 0.7, 0.45), (0.4, 0.55, 0.5, 0.6)]
                } else {
                    &[(0.1, 0.7, 1.1, 0.45), (0.44, 0.56, 0.7, 0.6), (0.3, 0.86, 1.4, 0.3), (0.6, 0.84, 1.0, 0.38)]
                };
                let hz = g.horizon as f32;
                let isl = if self.inp.no_islets { &isl[..0] } else { isl };
                for (j, &(fx, fy, s, dep)) in isl.iter().enumerate() {
                    let x = w as f32 * fx;
                    // keep clear of the crown
                    if x + 30.0 * s > g.cx0 - 6.0 {
                        continue;
                    }
                    if let Some(f) = islet(cv, &l, x, hz * fy + (g.gy as f32 - hz) * 0.2, s, dep, j == 0 || j == 2, self.inp.dress.map(|d| (d, 26 + 2 * j))) {
                        self.threads.push(f);
                    }
                }
                for &f in &self.threads {
                    if self.fire.is_some() {
                        super::fire::lava_thread(cv, f, 0.0, None);
                    } else {
                        thread_fall(cv, &l.m, f, 0.0, None);
                    }
                }
            }
            8 => {
                let x0 = self.sub;
                island_body(cv, &l, g, x0, x0 + 160);
                self.sub += 160;
                if self.sub < w {
                    return false;
                }
            }
            9 => {
                stones(cv, &l, g, 1.0);
                moss(cv, &l, g);
            }
            10 => self.roots = roots(cv, &l, g),
            11 => {
                let mut skip: Vec<(i32, i32)> = g.beds.iter().map(|b| (b.x0 - 2, b.x1 + 2)).collect();
                if let Some((a, b)) = g.spots.pond {
                    skip.push((a - 4, b + 4));
                }
                let straw = if self.inp.pressure >= 2 || self.inp.ld >= 2 { 0.45 } else { 0.0 };
                grass(cv, &l, g, &skip, straw, self.inp.dress.is_none());
                if let Some((a, b)) = g.spots.pond {
                    self.fall = Some(pond(cv, &l, g, a, b));
                }
                for b in &g.beds {
                    let gyb = g.gy - b.lift;
                    bed(cv, &l, b.x0, b.x1, gyb);
                }
                if let Some(d) = self.inp.dress {
                    year::litter_hd(cv, &l, g, d, self.inp.ld, self.inp.low);
                }
            }
            12 => {
                // the Cloud Pine: its shadow on the grass, the tiers' boughs, the twisting trunk
                super::pine::ground_shadow(cv, &l, g);
                let (_, _, wood) = limbs(cv, &l, g, &|li| li > 0);
                let (top, rows) = trunk_rows(g);
                self.wood = trunk(cv, &l, top, &rows);
                self.wood.extend(wood);
                let straw = if self.inp.pressure >= 2 || self.inp.ld >= 2 { 0.45 } else { 0.0 };
                let roots = super::pine::foot(cv, &l, g, top, &rows, straw, frost(&l.m, self.inp.dress.is_some()));
                self.wood.extend(roots);
                self.vessels = vessel_cols(g, top, &rows);
                (self.trunk_top, self.trunk_rows) = (top, rows);
            }
            13 => {
                // the cloud pads, lit as volumes
                super::pine::paint_pads(cv, &l, g, self.inp.ld, self.inp.low, &mut self.owner);
            }
            14 => {
                // the sweeping bough in front of its pad, then the pads' shadows on the wood, and
                // the vessels in the bark
                let (under, over, wood) = limbs(cv, &l, g, &|li| li == 0);
                self.wood.extend(wood);
                (self.limb_y, self.limb_top) = (under, over);
                super::pine::wood_shade(cv, g, &self.wood, &self.owner);
                self.wood = vec![];
                // (the vessels end under the lowest pad over the trunk: the beads fade out there)
                let o = &self.owner;
                let cut = self
                    .vessels
                    .iter()
                    .enumerate()
                    .filter(|(i, v)| o.get(v.0 as i32, self.trunk_top + *i as i32) > 0 || o.get(v.1 as i32, self.trunk_top + *i as i32) > 0)
                    .map(|(i, _)| i + 2)
                    .max()
                    .unwrap_or(0);
                let cut = cut.min(self.vessels.len());
                self.vessels.drain(..cut);
                self.vessel_top = self.trunk_top + cut as i32;
                vessels(cv, &l, self.vessel_top, &self.vessels, self.data.swap, &self.owner);
            }
            15 if self.fire.is_some() && !self.charred => {
                // on fire: the island and the Guardian char (one slice of its own)
                self.charred = true;
                if let Some(f) = self.fire.as_mut() {
                    (f.cracks, f.coals) = super::fire::char_island(cv, &self.snap, &mut f.cls, g, &self.owner, (self.trunk_top, &self.trunk_rows));
                    super::fire::finish(f, g, &l);
                }
                self.snap = vec![];
                return false;
            }
            15 => {
                // a soft vignette (rows at a time)
                let vc = mix(l.m.amb, BLACK, 0.45);
                let y0 = self.sub;
                for y in y0..(y0 + ROWS).min(h) {
                    for x in 0..w {
                        let u = ((x as f32 - w as f32 * 0.5) / (w as f32 * 0.62)).powi(2) + ((y as f32 - h as f32 * 0.42) / (h as f32 * 0.7)).powi(2);
                        let v = cl((u - 0.55) / 0.9) * 0.32;
                        if v > 0.0 {
                            let p = cv.read(x, y);
                            cv.put(x, y, mix(p, [p[0] * vc[0] / 255.0, p[1] * vc[1] / 255.0, p[2] * vc[2] / 255.0], v));
                        }
                    }
                }
                self.sub += ROWS;
                if self.sub < h {
                    return false;
                }
            }
            16 => {
                // the light grade (dawn and dusk): the crown keeps 70% of its green
                let m = l.m;
                if m.grade_k > 0.001 {
                    let y0 = self.sub;
                    for y in y0..(y0 + ROWS).min(h) {
                        for x in 0..w {
                            let c = cv.read(x, y);
                            let gc = grade_at(&m.grade, lum(c));
                            let k = if self.owner.get(x, y) > 0 { m.grade_k * 0.3 } else { m.grade_k };
                            cv.put(x, y, mix(c, gc, k));
                        }
                    }
                    self.sub += ROWS;
                    if self.sub < h {
                        return false;
                    }
                }
            }
            17 => self.marks(),
            _ => return true,
        }
        self.stage += 1;
        self.sub = 0;
        false
    }

    /// The data marks, drawn after the grade in true colour: fruit (disk), blossoms (tokens),
    /// heavy fruit (big files).
    fn marks(&mut self) {
        let l = self.l;
        let cv = &mut self.img;
        // the disk: the sap gauge in the trunk
        if let Some(gg) = super::pine::gauge(&self.geo) {
            let level = super::pine::paint_gauge(cv, &l, gg, &self.data.cats, self.inp.ld);
            self.gauge = Some((gg, level));
        }
        // the crown's top edge, left to right (today's tokens blossom along it, per frame)
        let mut top: Vec<(i32, i32)> = vec![];
        {
            let o = &self.owner;
            for dx in 0..o.w {
                for dy in 0..o.h {
                    if o.v[(dy * o.w + dx) as usize] > 0 {
                        top.push((o.x0 + dx, o.y0 + dy));
                        break;
                    }
                }
            }
        }
        let (x0, x1) = (self.geo.cx0 + self.geo.cw * 0.1, self.geo.cx1 - self.geo.cw * 0.05);
        top.retain(|p| x0 as i32 <= p.0 && p.0 <= x1 as i32);
        self.crown_top = top;
        // a watering can after the last bed (decoration, shaded by the scene's light), where it fits
        if let Some(last) = self.geo.beds.iter().filter(|b| b.lift == 0).map(|b| b.x1).max() {
            let x = (last + 26) as f32;
            let free = self.geo.spots.pond.map(|p| p.0 as f32 - 8.0).unwrap_or(self.geo.tx - 40.0);
            if x + 14.0 < free && !self.geo.small {
                super::sprites::watering_can(cv, &l, x, self.geo.gy as f32 - 1.0);
            }
        }
        // big recent files: pine cones under the bough, clear of the swing's ropes
        let limb: Vec<i32> = (0..self.geo.w).filter(|&x| !self.limb_y[x as usize].is_nan()).collect();
        if let (Some(&a), Some(&b)) = (limb.first(), limb.last()) {
            let sk = self.geo.skel.swing.map(|sg| (sg.ax[0] + sg.ax[1]) / 2.0 * K);
            let swing_x = self.geo.spots.swing.or(sk);
            // (along the bough from the trunk: past the swing, near its tip, by the trunk; any
            // spot within reach of the ropes is passed over)
            let spots = [0.66, 0.8, 0.14, 0.5, 0.3, 0.9]
                .into_iter()
                .map(|f: f32| (b as f32 - (b - a) as f32 * f).round())
                .filter(|&x| swing_x.is_none_or(|s| (x - s).abs() > 16.0));
            for bx in spots.take((self.data.big_fruit as usize).min(3)) {
                let Some(&ly) = self.limb_y.get(bx as usize).filter(|v| !v.is_nan()) else { continue };
                super::pine::cone(cv, &l, bx, ly, self.inp.ld >= 3);
            }
        }
    }

    pub fn done(&self) -> bool {
        self.stage > 17
    }

    pub fn into_layer(self) -> Layer {
        let g = &self.geo;
        // the crown's lowest leaf per column
        let o = &self.owner;
        let mut leaf_bottom = vec![-1; g.w as usize];
        for dy in 0..o.h {
            for dx in 0..o.w {
                if o.v[(dy * o.w + dx) as usize] > 0 {
                    let (x, y) = (o.x0 + dx, o.y0 + dy);
                    if (0..g.w).contains(&x) {
                        let b = &mut leaf_bottom[x as usize];
                        *b = (*b).max(y);
                    }
                }
            }
        }
        Layer {
            img: self.img,
            owner: self.owner,
            leaf_bottom,
            swing: swing_geo(&self.geo, &self.limb_y, &self.limb_top),
            gauge: self.gauge,
            vessels: self.vessels,
            vessel_top: self.vessel_top,
            roots: self.roots,
            fall: self.fall,
            threads: self.threads,
            ground_c: self.l.sh(hx(0x6aa84a), 0.9),
            fruit: self.fruit,
            crown_top: self.crown_top,
            fire: self.fire,
            geo: self.geo,
            inp: self.inp,
        }
    }
}
