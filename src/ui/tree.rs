//! The Guardian Tree: the garden's landmark, where each kind of machine state owns one place,
//! one kind of motion and one colour.
//!
//! | channel | place          | motion                         | data              |
//! |---------|----------------|--------------------------------|-------------------|
//! | CROWN   | pads + fruit   | swell, glint                   | disk (categories) |
//! | TRUNK   | two vessels    | vertical beads only            | swap direction    |
//! | ROOTS   | soil cut-away  | outward surges, knots, cracks  | memory + pressure |
//! | RIM     | crown top edge | blossoms, commuting bees       | today's AI tokens |
//!
//! The static parts (bark, leaves, fruit, blossoms, the root glow) are painted once per data or
//! mood change into a cached layer; each frame only re-applies that layer and draws the ambient
//! motion on top. While a choreographed event plays, the static parts are painted directly so the
//! event can bend them. Geometry is authored for a 44-px sky (x in 108..172) and scaled to the
//! garden's height; taller (graphics-mode) gardens keep the tree 44 px tall, on the ground.
use super::canvas::Canvas;
use super::choreo::Kind;
use super::color::*;
use std::collections::{HashMap, HashSet};

pub const NIGHT: Rgb = hex(0x0b1024);
type P = (i32, i32);

pub fn hs(a: f32, b: f32) -> f32 {
    let v = ((a as f64) * 127.1 + (b as f64) * 311.7).sin() * 43758.5453;
    (v - v.floor()) as f32
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}
/// A sine bump over [a, b] of an event's progress (0 outside, or when the event isn't playing).
pub fn window(u: Option<f32>, a: f32, b: f32) -> f32 {
    match u {
        Some(u) if u >= a && u <= b => (std::f32::consts::PI * (u - a) / (b - a)).sin(),
        _ => 0.0,
    }
}
pub fn frac(x: f64) -> f32 {
    (x - x.floor()) as f32
}
pub fn sat(c: Rgb, k: f32) -> Rgb {
    let g = (c[0] + c[1] + c[2]) / 3.0;
    [g + (c[0] - g) * k, g + (c[1] - g) * k, g + (c[2] - g) * k]
}
pub fn lum(c: Rgb) -> f32 {
    (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]) / 255.0
}

/// The light the tree stands in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Mood {
    pub night: bool,
    pub dusk: bool,
    pub hot: bool,
}

/// Light a material colour for the mood; `under` (0..1) is closeness to the ground (hell glow).
pub fn lit(c: Rgb, md: Mood, under: f32) -> Rgb {
    let mut c = c;
    if md.hot {
        c = mix(c, BLACK, 0.28);
        return mix(c, RED, 0.30 * under);
    }
    if md.dusk {
        c = mix(c, hex(0x4a3570), 0.22);
        c = mix(c, hex(0xF0997B), 0.06);
    }
    if md.night {
        c = mix(c, NIGHT, 0.40);
    }
    c
}

// ---------------------------------------------------------------- palette (below the sprouts' chroma)
const SAP: [Rgb; 3] = [hex(0x9ccbb8), hex(0xd6a865), hex(0xd07a5e)];
const SAP_HELL: [Rgb; 3] = [hex(0x8a3a24), hex(0xd2692e), hex(0xf0c27a)];
const NECTAR: Rgb = hex(0xeadbb0);
pub const BLOSSOM: Rgb = hex(0xf3ecd9);
const LUSH: [Rgb; 4] = [hex(0x1c331c), hex(0x2a5026), hex(0x447334), hex(0x6c9850)];
const HEAVY: [Rgb; 4] = [hex(0x152815), hex(0x203e1e), hex(0x32562a), hex(0x4f763e)];
const BACK: [Rgb; 4] = [hex(0x142320), hex(0x1d3430), hex(0x2b4a40), hex(0x3f6452)];
const AUTUMN0: [Rgb; 4] = [hex(0x4a2814), hex(0x86461c), hex(0xbb7228), hex(0xdca24c)];
const DRY: [Rgb; 4] = [hex(0x2a2414), hex(0x423a1c), hex(0x5e5226), hex(0x7c6e36)];
const EMBER: [Rgb; 4] = [hex(0x3a0c0a), hex(0x86200f), hex(0xd04a1c), hex(0xf39a32)];
const CHAR: [Rgb; 4] = [hex(0x120d0c), hex(0x1e1716), hex(0x2c2220), hex(0x3e302b)];
const ASH: [Rgb; 4] = [hex(0x0e0a0a), hex(0x181212), hex(0x221a18), hex(0x2e2422)];
const BARK: [Rgb; 5] = [hex(0x231812), hex(0x3e2c22), hex(0x5a463a), hex(0x7c6a5a), hex(0x968470)];
const BARK_CHAR: [Rgb; 5] = [hex(0x0c0909), hex(0x171111), hex(0x221a18), hex(0x302422), hex(0x3c2e2a)];
const MOSS: Rgb = hex(0x7f8c6c);
const LICHEN: Rgb = hex(0xa8d8c4);
/// Disk categories in fill order (system first, the reclaimable caches last, next to free space).
pub const CATS: [Rgb; 6] = [hex(0x5F5E5A), hex(0x5DCAA5), hex(0x8a8a80), hex(0xED93B1), hex(0x7F77DD), hex(0xEF9F27)];

fn autumn() -> [Rgb; 4] {
    AUTUMN0.map(|c| sat(c, 0.8))
}
pub fn honey() -> Rgb {
    mix(hex(0xE8B04B), hex(0xf3ecd9), 0.22)
}
/// Agent tints for blossoms and pollen.
pub fn agent_tint(a: &str) -> Rgb {
    match a {
        "claude" => hex(0xdcb878),
        "codex" => hex(0xa9c8d2),
        "gemini" => hex(0xbcaee0),
        _ => hex(0xc8c0a8),
    }
}
fn fruit_tint(c: Rgb) -> Rgb {
    sat(mix(c, hex(0xE6D6AE), 0.18), 0.70)
}
fn rate_tier(mbps: f32) -> usize {
    if mbps < 0.05 {
        0
    } else if mbps < 5.0 {
        1
    } else if mbps < 50.0 {
        2
    } else {
        3
    }
}

/// What the tree shows. Filled from the model on each data tick (see `ui::App::tree_data`).
#[derive(Clone, Debug, Default)]
pub struct TreeData {
    /// share of the disk's capacity per category, in `CATS` order
    pub cats: [f32; 6],
    /// RAM in use, 0..1, and pressure (0 ok, 1 warn, 2 critical)
    pub mem: f32,
    pub pressure: u8,
    /// swap in use relative to RAM (0..1) and the current paging rates
    pub swap: f32,
    pub swap_out_mbps: f32,
    pub swap_in_mbps: f32,
    pub compress_pps: f32,
    /// big recent files (up to 3 heavy fruit on the long limb)
    pub big_fruit: u8,
    /// today's work tokens, in millions, and the per-agent split of them
    pub tok_m: f32,
    pub tok_split: Vec<(Rgb, f32)>,
    /// live agent sessions: (tint, normalised rate 0..1, bed centre x if the bed is on screen)
    pub sessions: Vec<(Rgb, f32, Option<i32>)>,
}

impl TreeData {
    /// A plausible machine for `--scene` renders: `free` disk fraction, `mem` pressure level 0..2.
    pub fn mock(free: f32, mem: f32) -> Self {
        let low = free < 0.10;
        let base = if low { [0.09, 0.07, 0.15, 0.20, 0.29, 0.14] } else { [0.09, 0.07, 0.12, 0.09, 0.15, 0.06] };
        let sum: f32 = base.iter().sum();
        let cats = base.map(|c| c / sum * (1.0 - free));
        let p = mem.round().clamp(0.0, 2.0) as u8;
        TreeData {
            cats,
            mem: [0.58, 0.90, 0.97][p as usize],
            pressure: p,
            swap: if low { 0.45 } else { 0.2 },
            swap_out_mbps: if p >= 1 { 22.0 } else { 0.0 },
            swap_in_mbps: if p >= 1 { 2.0 } else { 1.2 },
            compress_pps: if p >= 1 { 90_000.0 } else { 43_000.0 },
            big_fruit: if low { 2 } else { 0 },
            tok_m: if low { 0.6 } else { 2.4 },
            tok_split: vec![(agent_tint("claude"), 0.7), (agent_tint("codex"), 0.2), (agent_tint("gemini"), 0.1)],
            sessions: vec![(agent_tint("claude"), 0.5, Some(50)), (agent_tint("codex"), 0.2, Some(115))],
        }
    }
}

/// Event progress for this frame (from the choreographer).
#[derive(Clone, Copy, Default, Debug)]
pub struct Acts {
    pub u: [Option<f32>; 9],
}
impl Acts {
    pub fn get(&self, k: Kind) -> Option<f32> {
        self.u[Kind::ALL.iter().position(|x| *x == k).unwrap_or(0)]
    }
    pub fn set(&mut self, k: Kind, v: f32) {
        if let Some(i) = Kind::ALL.iter().position(|x| *x == k) {
            self.u[i] = Some(v);
        }
    }
    /// Only the events that bend the static parts (sap colour, fruit, blossoms, the crown top).
    /// The swap events and most of the Seedwyrm's flight are overlay-only: the cache stays valid.
    fn static_part(&self) -> Acts {
        let mut a = Acts::default();
        for k in [Kind::Pressure, Kind::Milestone, Kind::BigFile, Kind::StormMem, Kind::StormDisk, Kind::Freed] {
            if let Some(u) = self.get(k) {
                a.set(k, u);
            }
        }
        if let Some(u) = self.get(Kind::Wyrm).filter(|u| (0.04..=0.27).contains(u)) {
            a.set(Kind::Wyrm, u); // the gust in the crown top as it leaves
        }
        a
    }
    fn any(&self) -> bool {
        self.u.iter().any(|v| v.is_some())
    }
}

// ---------------------------------------------------------------- geometry (authored for gy = 44)
const TRUNK_PTS: [(f32, f32, f32); 5] = [(158.0, 44.0, 12.5), (156.5, 37.0, 10.5), (154.0, 29.0, 9.0), (151.5, 21.0, 8.0), (150.5, 15.0, 6.5)];
/// (points, width at the trunk, width at the tip)
type Limb = (&'static [(f32, f32)], f32, f32);
const LIMBS: [Limb; 4] = [
    (&[(151.0, 19.0), (144.0, 16.0), (137.0, 13.5), (129.0, 12.5), (120.0, 13.0), (112.0, 12.5)], 3.4, 1.0),
    (&[(154.0, 19.0), (160.0, 17.0), (166.0, 15.0)], 2.6, 1.2),
    (&[(150.5, 16.0), (149.0, 11.0), (148.0, 6.0)], 2.8, 1.2),
    (&[(152.0, 17.0), (157.0, 12.0), (161.0, 7.0)], 1.8, 1.0),
];
/// (cx, cy, rx, ry, layer, role, pad): layer 0 = back (cool, dark), 1 = mid, 2 = front;
/// role 1 = the tip pad's drooping clump; pad 0 = head, 1 = reaching, 2 = tip, 3 = low
type Clump = (f32, f32, f32, f32, u8, u8, u8);
const CLUMPS: [Clump; 30] = [
    // the crown head (top pad): a full dome over the trunk
    (150.0, 4.0, 10.5, 5.0, 0, 0, 0),
    (163.0, 4.5, 8.5, 5.0, 0, 0, 0),
    (170.0, 8.0, 5.0, 5.5, 0, 0, 0),
    (140.0, 6.0, 5.5, 3.6, 0, 0, 0),
    (148.0, 6.2, 10.0, 4.8, 1, 0, 0),
    (161.0, 7.0, 9.0, 5.4, 1, 0, 0),
    (156.5, 2.2, 7.5, 2.8, 1, 0, 0),
    (165.5, 12.0, 6.0, 3.2, 1, 0, 0),
    (154.0, 9.5, 8.5, 3.6, 2, 0, 0),
    (143.0, 8.8, 5.5, 3.0, 2, 0, 0),
    (151.0, 2.6, 6.0, 2.6, 2, 0, 0),
    (162.0, 4.0, 4.5, 2.4, 2, 0, 0),
    // the reaching pad over the next bed, on the long limb, with a belly of leaves under it
    (127.0, 8.2, 9.0, 4.0, 0, 0, 1),
    (130.0, 10.6, 9.5, 4.4, 1, 0, 1),
    (125.0, 6.2, 6.0, 2.8, 1, 0, 1),
    (129.0, 15.0, 7.0, 2.4, 1, 0, 1),
    (123.0, 12.4, 6.5, 3.0, 2, 0, 1),
    (136.0, 12.6, 5.5, 3.0, 2, 0, 1),
    (133.0, 7.6, 5.0, 2.8, 2, 0, 1),
    // the tip pad
    (113.5, 12.4, 5.5, 3.2, 1, 1, 2),
    (117.0, 14.2, 4.5, 2.2, 2, 0, 2),
    (110.5, 11.0, 3.5, 2.8, 0, 0, 2),
    (115.0, 10.2, 3.0, 2.0, 2, 0, 2),
    (118.5, 9.6, 3.5, 2.2, 0, 0, 2),
    // the low pad on the right limb
    (167.0, 14.5, 6.0, 4.2, 0, 0, 3),
    (163.0, 16.5, 7.0, 3.8, 1, 0, 3),
    (158.0, 19.5, 6.0, 3.0, 2, 0, 3),
    (169.0, 19.5, 4.0, 3.2, 2, 0, 3),
    (172.0, 15.5, 3.0, 3.0, 1, 0, 3),
    (160.0, 21.6, 4.0, 1.8, 1, 0, 3),
];
const ROOTS: [(&[(f32, f32)], u8); 8] = [
    (&[(-4.0, 0.0), (-9.0, 2.0), (-16.0, 4.0), (-24.0, 5.0), (-32.0, 4.0), (-41.0, 5.0), (-50.0, 6.0), (-58.0, 5.0)], 2),
    (&[(-2.0, 0.0), (-4.0, 3.0), (-8.0, 6.0), (-14.0, 7.0), (-21.0, 7.0), (-27.0, 6.0)], 2),
    (&[(4.0, 0.0), (8.0, 2.0), (11.0, 4.0), (14.0, 6.0)], 2),
    (&[(1.0, 0.0), (1.0, 4.0), (2.0, 7.0), (2.0, 9.0)], 2),
    (&[(-24.0, 5.0), (-28.0, 2.0), (-34.0, 1.0), (-39.0, 2.0)], 1),
    (&[(-41.0, 5.0), (-45.0, 7.0), (-51.0, 8.0)], 1),
    (&[(-32.0, 4.0), (-35.0, 6.0), (-37.0, 8.0)], 1),
    (&[(11.0, 4.0), (13.0, 7.0), (12.0, 9.0)], 1),
];

fn line_px(pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut out = vec![];
    for w in pts.windows(2) {
        let ((ax, ay), (bx, by)) = (w[0], w[1]);
        let n = (((bx - ax).hypot(by - ay)) / 0.35).max(1.0) as i32;
        for k in 0..=n {
            let f = k as f32 / n as f32;
            out.push((ax + (bx - ax) * f, ay + (by - ay) * f));
        }
    }
    out
}
fn ipath(pts: &[(f32, f32)]) -> Vec<P> {
    let mut out: Vec<P> = vec![];
    for (x, y) in line_px(pts) {
        let k = (x.round() as i32, y.round() as i32);
        if out.last() != Some(&k) {
            out.push(k);
        }
    }
    out
}

type LimbPx = (i32, i32, i32, i32);
type LimbGeo = (Vec<(f32, f32)>, Vec<LimbPx>);

#[derive(Clone, Copy)]
struct CrownPx {
    layer: u8,
    nx: f32,
    ny: f32,
    edge: f32,
    /// the light on this pixel's leaf tuft (-1 shaded .. 1 lit), and whether it sits in the
    /// dark crease under a tuft
    tl: f32,
    crease: bool,
}

/// The leaf tuft a crown pixel belongs to: a jittered grid of tuft centres (cell `c` px),
/// nearest and second-nearest distance. Returns (tuft light, crease).
fn tuft(x: f32, y: f32, c: f32) -> (f32, bool) {
    let cy = c * 0.8;
    let (ci, cj) = ((x / c).floor(), (y / cy).floor());
    let (mut f1, mut f2, mut d) = (f32::MAX, f32::MAX, (0.0, 0.0));
    for dj in -1..=1 {
        for di in -1..=1 {
            let (gi, gj) = (ci + di as f32, cj + dj as f32);
            let sx = (gi + 0.15 + 0.7 * hs(gi * 1.7 + 0.3, gj * 3.1)) * c;
            let sy = (gj + 0.15 + 0.7 * hs(gi * 2.9 + 5.0, gj * 1.3)) * cy;
            let (dx, dy) = (x - sx, (y - sy) * 1.2);
            let dd = dx.hypot(dy);
            if dd < f1 {
                (f2, f1, d) = (f1, dd, (dx, dy));
            } else if dd < f2 {
                f2 = dd;
            }
        }
    }
    let tl = (-(d.0 * 0.55 + d.1 * 0.95) / (c * 0.6)).clamp(-1.0, 1.0);
    (tl, d.1 > 0.0 && f2 - f1 < 1.1)
}
struct NetPx {
    p: P,
    d: f32,
    w: u8,
    under: bool,
}
/// A dense membership grid over a bounding box (cheaper than hashing per pixel).
#[derive(Default)]
struct Grid {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    v: Vec<bool>,
}
impl Grid {
    fn of(pts: &[P]) -> Grid {
        let (Some(x0), Some(y0)) = (pts.iter().map(|p| p.0).min(), pts.iter().map(|p| p.1).min()) else { return Grid::default() };
        let w = pts.iter().map(|p| p.0).max().unwrap_or(x0) - x0 + 1;
        let h = pts.iter().map(|p| p.1).max().unwrap_or(y0) - y0 + 1;
        let mut g = Grid { x0, y0, w, h, v: vec![false; (w * h) as usize] };
        for p in pts {
            g.v[((p.1 - y0) * w + p.0 - x0) as usize] = true;
        }
        g
    }
    #[inline]
    fn has(&self, x: i32, y: i32) -> bool {
        let (dx, dy) = (x - self.x0, y - self.y0);
        dx >= 0 && dy >= 0 && dx < self.w && dy < self.h && self.v[(dy * self.w + dx) as usize]
    }
}

struct Slot {
    x: i32,
    y: i32,
    cells: Vec<P>,
    r: f32,
}

pub struct Geo {
    /// (gy, h, ax, low, the fitted scales in thousandths or 0)
    key: (i32, i32, i32, bool, [i32; 3]),
    pub small: bool,
    /// a short garden: no room above the sprouts, so the crown keeps only its head and low pads
    pub short: bool,
    kx: f32,
    ky: f32,
    oy: f32,
    pts: Vec<(f32, f32, f32)>,
    crown: HashMap<P, CrownPx>,
    rank: HashMap<P, f32>,
    rim: Vec<P>,
    big_spots: Vec<P>,
    trunk: Vec<(P, f32, f32, i32)>,
    /// per limb: its path, and its pixels (x, y, row within the limb, limb width)
    limbs: Vec<LimbGeo>,
    net: Vec<NetPx>,
    net_grid: Grid,
    /// the crown for painting: each pixel with its fill rank (front pads), and a membership grid
    cpx: Vec<(P, CrownPx, f32)>,
    cgrid: Grid,
    chains: Vec<Vec<(i32, i32, f32)>>,
    maxd: f32,
    xyl: Vec<P>,
    phl: Vec<P>,
    branches: [Vec<P>; 3],
    kh: P,
    pub tx: f32,
    pub x0: f32,
    pub x1: f32,
    /// lowest crown pixel per column (for keeping weeds under the leaves)
    pub bottom: HashMap<i32, i32>,
    slots: Vec<Slot>,
}

impl Geo {
    fn at(&self, y: f32) -> (f32, f32) {
        let p = &self.pts;
        for w in p.windows(2) {
            let (a, b) = (w[0], w[1]);
            if b.1 <= y && y <= a.1 {
                let f = (a.1 - y) / (a.1 - b.1).max(1e-6);
                return (a.0 + (b.0 - a.0) * f, a.2 + (b.2 - a.2) * f);
            }
        }
        let l = p[p.len() - 1];
        if y < l.1 { (l.0, l.2) } else { (p[0].0, p[0].2) }
    }

    /// `ax` is the scene x that the authored x = 172 maps to (the tree's right edge). `fit`:
    /// one uniform scale for the whole tree (the Disk view's panel, see `Tree::fit`) instead
    /// of the garden's sizing: (width, crown height, trunk height) scales.
    fn build(gy: i32, h: i32, ax: i32, low: bool, fit: Option<Fit>) -> Geo {
        let s = match fit {
            Some((sc, _, _)) => ((sc * 44.0 - 15.0) / 26.0).clamp(0.0, 1.0),
            None => ((gy as f32 - 18.0) / 26.0).clamp(0.0, 1.0),
        };
        // a 3-px margin above the crown (the rim blossoms sit on its top edge). Taller gardens
        // grow the tree to fill that height: up to 1.5× as wide (less in narrow windows), the
        // crown and trunk a little taller still (ky for the crown, kt below authored y = 20).
        // When the width cap stops it, the trunk keeps growing; the crown either reaches the
        // margin or clears the HUD pills by a good gap (never just under them).
        let (kx, ky, kt, oy) = if let Some((sc, ky, kt)) = fit {
            (sc, ky, kt, gy as f32 - 20.0 * ky - 24.0 * kt)
        } else if gy >= 47 {
            let r = ((gy - 47) as f32 / 25.0).min(1.0);
            let (ck, tk) = (1.0 + 0.2 * r, 1.0 + 0.15 * r);
            let fill = (gy - 3) as f32;
            let wmax = (0.3 * (ax + 4) as f32 / 66.0).clamp(1.0, 1.5);
            let sc = (fill / (20.0 * ck + 24.0 * tk)).clamp(1.0, wmax);
            let ky = sc * ck;
            let kt = (sc * tk).max(((fill - 20.0 * ky) / 24.0).min(sc * 1.45));
            let oy = gy as f32 - 20.0 * ky - 24.0 * kt;
            if oy < 14.0 { (sc, ky, (fill - 20.0 * ky) / 24.0, 3.0) } else { (sc, ky, kt, oy) }
        } else {
            let ky = (gy as f32 - 3.0) / 44.0;
            (0.62 + 0.38 * s, ky, ky, 3.0)
        };
        // (a fitted tree is always whole: it keeps the long limb and the tip pad at any size)
        let small = if fit.is_some() { ky < 0.62 } else { gy < 30 };
        let short = fit.is_none() && gy < 34;
        let fx = |x: f32| ax as f32 - (172.0 - x) * kx;
        let fy = |y: f32| if y <= 20.0 { oy + y * ky } else { oy + 20.0 * ky + (y - 20.0) * kt };
        // ---- trunk
        let pts: Vec<(f32, f32, f32)> = TRUNK_PTS.iter().map(|&(x, y, w)| (fx(x), if y < 44.0 { fy(y) } else { gy as f32 }, w * kx)).collect();
        let mut g = Geo {
            key: (gy, h, ax, low, fit_key(fit)),
            small,
            short,
            kx,
            ky,
            oy,
            pts,
            crown: HashMap::new(),
            rank: HashMap::new(),
            rim: vec![],
            big_spots: vec![],
            trunk: vec![],
            limbs: vec![],
            net: vec![],
            net_grid: Grid::default(),
            cpx: vec![],
            cgrid: Grid::default(),
            chains: vec![],
            maxd: 1.0,
            xyl: vec![],
            phl: vec![],
            branches: [vec![], vec![], vec![]],
            kh: (0, 0),
            tx: 0.0,
            x0: 0.0,
            x1: 0.0,
            bottom: HashMap::new(),
            slots: vec![],
        };
        let ytop = g.pts[4].1.round() as i32;
        let flare = (3.0 + 3.0 * s).round() as i32;
        let fl_k = 1.2 + 0.7 * s;
        for y in ytop..gy {
            let (mut xc, mut w) = g.at(y as f32);
            xc += (y as f32 * 0.5).sin() * 0.35;
            let up = gy - y;
            if up <= flare {
                w += (flare - up + 1) as f32 * fl_k;
            }
            let (xa, xb) = ((xc - w / 2.0).round() as i32, (xc + w / 2.0).round() as i32);
            for x in xa..=xb {
                g.trunk.push(((x, y), (x - xa) as f32 / (xb - xa).max(1) as f32, xc, up));
            }
        }
        // ---- limbs (tapered)
        for (li, (pts, w0, w1)) in LIMBS.iter().enumerate() {
            let (w0, w1) = (*w0, *w1);
            let pts: &[(f32, f32)] = if short && li == 0 { &pts[..2] } else { pts };
            let q: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| (fx(x), fy(y))).collect();
            let raw = line_px(&q);
            let mut px = vec![];
            for (i, &(x, y)) in raw.iter().enumerate() {
                let w = w0 + (w1 - w0) * i as f32 / (raw.len() - 1).max(1) as f32;
                let w = ((w * if small { 0.6 } else { kx }).round() as i32).max(1);
                for o in 0..w {
                    px.push((x.round() as i32, (y + (o - w / 2) as f32).round() as i32, o, w));
                }
            }
            g.limbs.push((q, px));
        }
        // ---- crown
        let ry_k = ky * (1.0 + 0.25 * (1.0 - s));
        let cl: Vec<(f32, f32, f32, f32, u8)> = CLUMPS
            .iter()
            .filter(|c| !short || c.6 == 0 || c.6 == 3) // short: no reaching or tip pad
            .map(|&(cx, cy, rx, ry, layer, role, _)| {
                let mut cy2 = fy(cy);
                if low && role == 1 {
                    cy2 += if small { 1.0 } else { 2.0 };
                }
                (fx(cx), cy2, (rx * kx).max(1.6), (ry * ry_k).max(1.4), layer)
            })
            .collect();
        let mut order: Vec<usize> = (0..cl.len()).collect();
        order.sort_by(|&a, &b| cl[b].4.cmp(&cl[a].4).then(cl[b].1.total_cmp(&cl[a].1)));
        let xmin = cl.iter().map(|c| c.0 - c.2).fold(f32::MAX, f32::min);
        let xmax = cl.iter().map(|c| c.0 + c.2).fold(f32::MIN, f32::max);
        let ymax = cl.iter().map(|c| c.1 + c.3).fold(f32::MIN, f32::max);
        let mut keys: Vec<P> = vec![];
        // leaves: each clump's edge is scalloped into rounded lobes, and its inside is read as
        // a heap of small leaf tufts (each lit on its upper left, with a dark crease beneath)
        let (lobe_px, amp) = if small { (2.0, 0.9) } else { (2.6 * kx.max(1.0), 1.5 * kx.max(1.0)) };
        let lobes: Vec<(f32, f32)> = cl.iter().enumerate().map(|(k, c)| ((c.2 + c.3) / lobe_px, hs(k as f32, 9.1) * 6.3)).collect();
        let tc = if small { 3.0 } else { 4.6 * kx.clamp(0.8, 1.3) };
        for y in (oy as i32 - 2)..(ymax.round() as i32 + 3) {
            for x in (xmin as i32 - 3)..(xmax as i32 + 3) {
                for &i in &order {
                    let (cx, cy, rx, ry, layer) = cl[i];
                    let (nx, ny) = ((x as f32 - cx) / rx, (y as f32 - cy) / ry);
                    let d = nx.hypot(ny);
                    if d > 2.2 {
                        continue;
                    }
                    let (n, ph) = lobes[i];
                    let bump = ((ny.atan2(nx) * n * 0.5 + ph).sin().abs() - 0.45) * amp * (0.5 + 0.5 * smooth(0.4, -0.5, ny));
                    let dn = d - ((hs(x as f32, y as f32) - 0.5) * 1.1 + bump) / rx.min(ry);
                    if dn <= 1.0 {
                        let (tl, crease) = tuft(x as f32, y as f32, tc);
                        g.crown.insert((x, y), CrownPx { layer, nx, ny, edge: (1.0 - dn) * rx.min(ry), tl, crease });
                        keys.push((x, y));
                        break;
                    }
                }
            }
        }
        if low {
            g.crown.retain(|k, v| {
                let r = hs((k.0.div_euclid(2)) as f32 * 1.7, (k.1.div_euclid(2)) as f32 * 2.3);
                !((v.edge < 2.0 && r < 0.55) || (v.edge < 3.5 && r < 0.14))
            });
            keys.retain(|k| g.crown.contains_key(k));
        }
        let mut front: Vec<(P, f32)> = keys
            .iter()
            .filter(|k| g.crown[k].layer >= 1)
            .map(|&k| (k, -(k.1 as f32 + 1.2 * (k.0 as f32 * 0.45).sin() + 0.7 * (k.0 as f32 * 1.3 + 1.0).sin())))
            .collect();
        front.sort_by(|a, b| a.1.total_cmp(&b.1));
        let n = front.len().max(1) as f32;
        for (i, (k, _)) in front.iter().enumerate() {
            g.rank.insert(*k, i as f32 / n);
        }
        let order_px: Vec<P> = front.iter().map(|f| f.0).collect();
        // rim: the silhouette's top pixels, spaced
        let mut cand: Vec<P> = keys.iter().copied().filter(|k| !g.crown.contains_key(&(k.0, k.1 - 1)) && g.crown[k].ny < 0.2 && k.1 >= 1).collect();
        cand.sort();
        let sp = if small { 3 } else { 4 };
        for k in cand {
            if g.rim.iter().all(|o| (k.0 - o.0).abs() + (k.1 - o.1).abs() >= sp) {
                g.rim.push(k);
            }
        }
        for k in &keys {
            let b = g.bottom.entry(k.0).or_insert(k.1);
            *b = (*b).max(k.1);
        }
        g.cgrid = Grid::of(&keys);
        g.cpx = keys.iter().map(|k| (*k, CrownPx { ..g.crown[k] }, g.rank.get(k).copied().unwrap_or(1.0))).collect();
        // ---- roots
        g.tx = fx(TRUNK_PTS[0].0);
        let sy = (h - gy) as f32 / 8.0;
        let mut net: HashMap<P, (f32, u8)> = HashMap::new();
        let mut net_order: Vec<P> = vec![];
        for (ri, (pts, w)) in ROOTS.iter().enumerate() {
            let q: Vec<(f32, f32)> = pts.iter().map(|&(dx, dy)| (g.tx + dx * kx, gy as f32 + dy * sy)).collect();
            let k0 = (q[0].0.round() as i32, q[0].1.round() as i32);
            let d0 = net.get(&k0).map(|v| v.0).unwrap_or(0.0);
            let (mut d, mut prev, mut chain) = (d0, q[0], vec![]);
            for (x, y) in line_px(&q) {
                d += (x - prev.0).hypot(y - prev.1);
                prev = (x, y);
                let y = y + 0.75 * (x * 0.62 + ri as f32 * 1.9).sin() * ((d - d0) / 6.0).min(1.0);
                let ww = if *w == 1 || d > 10.0 * kx { 1 } else { 2 };
                let kk = (x.round() as i32, y.round() as i32);
                if gy <= kk.1 && kk.1 < h && chain.last().map(|c: &(i32, i32, f32)| (c.0, c.1) != kk).unwrap_or(true) {
                    chain.push((kk.0, kk.1, d));
                }
                for oy2 in 0..ww {
                    let q = (kk.0, kk.1 + oy2);
                    if gy <= q.1 && q.1 < h && !net.contains_key(&q) {
                        net.insert(q, (d, ww as u8));
                        net_order.push(q);
                    }
                }
            }
            g.chains.push(chain);
        }
        g.maxd = net.values().map(|v| v.0).fold(1.0, f32::max);
        for p in net_order {
            let (d, w) = net[&p];
            let under = net.contains_key(&(p.0, p.1 - 1)) && w == 2;
            g.net.push(NetPx { p, d, w, under });
        }
        g.net_grid = Grid::of(&g.net.iter().map(|n| n.p).collect::<Vec<P>>());
        // ---- vessels and the branch paths the beads take
        for y in (ytop..gy).rev() {
            let (mut xc, _) = g.at(y as f32);
            xc += (y as f32 * 0.5).sin() * 0.35;
            g.xyl.push(((xc - 1.0).round() as i32, y));
            g.phl.push((if small { (xc - 1.0).round() as i32 } else { (xc + 1.0).round() as i32 }, y));
        }
        g.branches = [ipath(&g.limbs[0].0), ipath(&g.limbs[2].0), ipath(&g.limbs[1].0)];
        let yk = fy(27.0);
        g.kh = ((g.at(yk).0).round() as i32 + if small { 1 } else { 2 }, yk.round() as i32);
        g.x0 = xmin;
        g.x1 = xmax;
        // ---- fruit slots (bottom-up through the front pads)
        let fr2 = !small;
        let (sxl, syl) = if fr2 { (4, 3) } else { (3, 2) };
        let mut taken: HashSet<P> = HashSet::new();
        for &(x, y) in &order_px {
            if y.rem_euclid(syl) != 0 || (x + (y.div_euclid(syl)) * if fr2 { 2 } else { 1 }).rem_euclid(sxl) != 0 {
                continue;
            }
            let j = if fr2 { ((hs(x as f32, y as f32 * 3.1) - 0.5) * 2.2).round() as i32 } else { 0 };
            let jy = if fr2 && hs(x as f32 * 2.7, y as f32) > 0.7 { 1 } else { 0 };
            let (x2, y2) = (x + j, y + jy);
            if [(x2 - 1, y2), (x2 + 2, y2), (x2, y2 - 1), (x2, y2 + 2)].iter().any(|c| taken.contains(c)) {
                continue;
            }
            let cells: Vec<P> = if fr2 { vec![(x2, y2), (x2 + 1, y2), (x2, y2 + 1), (x2 + 1, y2 + 1)] } else { vec![(x2, y2)] };
            if cells.iter().any(|c| !g.rank.contains_key(c)) {
                continue;
            }
            taken.extend(cells.iter().copied());
            let r = g.rank[&(x2, y2)];
            g.slots.push(Slot { x: x2, y: y2, cells, r });
        }
        // big blossom spots along the top of the rim, spread out
        let tx = g.tx;
        let mut top: Vec<P> = g.rim.iter().copied().filter(|k| k.1 >= 2).collect();
        if top.is_empty() {
            top = g.rim.clone();
        }
        top.sort_by(|a, b| a.1.cmp(&b.1).then((a.0 as f32 - tx + 8.0).abs().total_cmp(&(b.0 as f32 - tx + 8.0).abs())));
        for k in top {
            if g.big_spots.iter().all(|o| (k.0 - o.0).abs() >= 6) {
                g.big_spots.push(k);
            }
        }
        g.big_spots.truncate(8);
        g
    }
}

/// Per-frame inputs.
#[derive(Clone, Copy)]
pub struct In<'a> {
    pub gy: i32,
    pub ax: i32,
    pub d: &'a TreeData,
    pub md: Mood,
    /// eased free fraction of the disk, and whether it is low (< 10% free, eased)
    pub free: f32,
    pub low: bool,
    pub t: f64,
    pub acts: Acts,
    /// 0..1: how much ambient motion is held back while a stage event plays
    pub duck: f32,
}

/// Pixels the static paint hands to the per-frame overlay.
#[derive(Default)]
struct Stash {
    grooves: Vec<P>,
    flick: Vec<(P, Rgb)>,
    sm: Vec<P>,
}

/// A fitted tree's (width, crown height, trunk height) scales.
type Fit = (f32, f32, f32);
fn fit_key(f: Option<Fit>) -> [i32; 3] {
    f.map(|(a, b, c)| [a, b, c].map(|v| (v * 1000.0).round() as i32)).unwrap_or([0; 3])
}

#[derive(Default)]
pub struct Tree {
    pub geo: Option<Geo>,
    /// a whole tree fitted to its canvas (`Tree::fit`), not the garden's sizing
    fit: Option<Fit>,
    key: Vec<i32>,
    layer: Vec<(usize, Rgb)>,
    stash: Stash,
    paths: Paths,
    /// the Disk view panel's backdrop cache (only that panel's tree uses it)
    pub bg: PanelBg,
}

/// The Disk view panel's static backdrop (sky and haze, mountains or the hell ridges, soil),
/// cached per state and size, and which pixels the ridges cover (the flames burn behind them).
#[derive(Default)]
pub struct PanelBg {
    pub key: Vec<u32>,
    pub px: Vec<Rgb>,
    pub cover: Vec<u8>,
}

fn px(cv: &mut Canvas, x: i32, y: i32, c: Rgb) {
    cv.p(x as f32, y as f32, c);
}

fn sparkle(cv: &mut Canvas, x: f32, y: f32, c: Rgb, a: f32, r: i32) {
    if a <= 0.0 {
        return;
    }
    cv.pa(x, y, WHITE, a);
    for k in 1..=r {
        for (ox, oy) in [(k, 0), (-k, 0), (0, k), (0, -k)] {
            cv.pa(x + ox as f32, y + oy as f32, c, a * (0.75 - 0.25 * k as f32));
        }
    }
}

/// rootop's bee, with an optional pollen basket.
pub fn bee(cv: &mut Canvas, x: f32, y: f32, fly: bool, t: f64, a: f32, pollen: Option<Rgb>) {
    cv.pa(x, y, YEL, a);
    cv.pa(x + 1.0, y, SHADE, a);
    cv.pa(x + 2.0, y, YEL, a);
    if fly {
        if (t * 5.0).floor() as i64 % 2 == 1 {
            cv.pa(x + 1.0, y - 1.0, WHT, 0.85 * a);
        } else {
            cv.pa(x, y - 1.0, WHT, 0.85 * a);
            cv.pa(x + 2.0, y - 1.0, WHT, 0.85 * a);
        }
    }
    if let Some(p) = pollen {
        cv.pa(x + 1.0, y + 1.0, p, a);
    }
}

fn blossom(cv: &mut Canvas, x: f32, y: f32, k: f32, center: Rgb, md: Mood) {
    if k <= 0.0 {
        return;
    }
    let pet = lit(BLOSSOM, md, 0.0);
    if k < 0.5 {
        cv.pa(x, y, pet, k * 2.0);
        return;
    }
    let a = ((k - 0.5) * 2.0).min(1.0);
    for (ox, oy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        cv.pa(x + ox, y + oy, pet, a);
    }
    cv.p(x, y, lit(center, md, 0.0));
}

impl Tree {
    pub fn new() -> Self {
        Self::default()
    }
    /// Build (or keep) the geometry for this garden: `ax` = the tree's right edge.
    pub fn prepare(&mut self, gy: i32, h: i32, ax: i32, low: bool) {
        let fk = fit_key(self.fit);
        if self.geo.as_ref().map(|g| g.key != (gy, h, ax, low, fk)).unwrap_or(true) {
            self.geo = Some(Geo::build(gy, h, ax, low, self.fit));
            self.key.clear();
            self.paths = Paths::default();
        }
    }
    /// Size this tree to stand whole inside a `w`×`h` px scene (the Disk view's panel): the
    /// crown, trunk and roots all show, centred, with a small margin, at one uniform scale
    /// (the geometry is built at that size, so the pixels stay crisp). A box taller than the
    /// tree's shape lets it stand taller, as tall gardens do: the crown up to 1.2× and the
    /// trunk up to 1.45× the width's scale. Returns the ground line `gy` and the `ax` to draw
    /// it with; the soil below `gy` holds the roots.
    pub fn fit(&mut self, w: i32, h: i32, low: bool) -> (i32, i32) {
        // the whole tree spans authored x 100 (the long root) to 176 (the crown's right lobes),
        // and 46 px above the ground (the rim's blossoms sit on the crown's top edge)
        let (span, above, m) = (76.0, 46.0, 2.0);
        let q = |v: f32| (v * 100.0).floor() / 100.0; // 1/100 steps: a 1-px resize rarely rebuilds
        let soil_for = |sc: f32| (8.0 * sc).round().max(3.0);
        let fit = |soil: f32| (((w as f32 - 2.0 * m) / span).min((h as f32 - m - soil) / above)).max(0.2);
        let soil = soil_for(fit(3.0));
        let sc = q(fit(soil));
        let gy = h - soil as i32;
        // spare height: the crown, then the trunk, stand taller (22 authored px of crown above
        // y = 20, counting its top lobes; 24 of trunk below)
        let tall = (gy as f32 - m) - above * sc;
        let ky = q((sc + tall.max(0.0) / 22.0 * 0.5).min(sc * 1.2));
        let kt = q(((gy as f32 - m - 22.0 * ky) / 24.0).clamp(sc, sc * 1.45));
        // centre the span: authored x 138 is its middle, 34 px left of the right edge (172)
        let ax = (w as f32 / 2.0 + 34.0 * sc).round() as i32;
        self.fit = Some((sc, ky, kt));
        self.prepare(gy, h, ax, low);
        (gy, ax)
    }
    /// Left edge of the crown in scene px (for the dock, the lane and the eclipse).
    pub fn crown_x0(&self) -> f32 {
        self.geo.as_ref().map(|g| g.x0).unwrap_or(108.0)
    }
    /// The crown's box: left, right and top edge in scene px (the top includes the rim).
    pub fn crown_box(&self) -> Option<(f32, f32, f32)> {
        let g = self.geo.as_ref()?;
        let top = g.cpx.iter().map(|c| c.0.1).min()? - 1;
        Some((g.x0, g.x1, top as f32))
    }
    /// v2 trails: a few spread-out leaves along the crown's top (where reading bees hover).
    pub fn library(&self) -> Option<[(f32, f32); 3]> {
        let g = self.geo.as_ref()?;
        let n = g.rim.len();
        if n < 3 {
            return None;
        }
        // the rim is sorted by x: the leaves on the crown's near (left) side, toward the beds
        let at = |k: usize| (g.rim[k.min(n - 1)].0 as f32, g.rim[k.min(n - 1)].1 as f32);
        Some([at(1), at(3), at(5)])
    }
    pub fn crown_bottom(&self, x: i32) -> Option<i32> {
        self.geo.as_ref().and_then(|g| g.bottom.get(&x).copied())
    }
    pub fn small(&self) -> bool {
        self.geo.as_ref().map(|g| g.small).unwrap_or(false)
    }
    pub fn short(&self) -> bool {
        self.geo.as_ref().map(|g| g.short).unwrap_or(false)
    }
    /// The vertical scale of the 44-px authoring frame in this garden.
    pub fn ky(&self) -> f32 {
        self.geo.as_ref().map(|g| g.ky).unwrap_or(1.0)
    }
    /// The tree's y offset (a margin above the crown; taller gardens stand it on the ground).
    pub fn oy(&self) -> f32 {
        self.geo.as_ref().map(|g| g.oy).unwrap_or(0.0)
    }

    pub fn draw(&mut self, cv: &mut Canvas, i: &In) {
        let low = i.low;
        self.prepare(i.gy, cv.h, i.ax, low);
        let g = self.geo.take().expect("geo");
        let sa = i.acts.static_part();
        if sa.any() {
            self.key.clear();
            self.stash = Stash::default();
            paint_static(cv, &g, &In { acts: sa, ..*i }, &mut self.stash);
        } else {
            let d = i.d;
            let q = |v: f32, n: f32| (v * n).round() as i32;
            let mut key = vec![
                cv.w,
                cv.h,
                i.md.night as i32,
                i.md.dusk as i32,
                i.md.hot as i32,
                q(1.0 - i.free, 400.0),
                q(d.mem, 50.0),
                d.pressure as i32,
                q(d.swap, 50.0),
                d.big_fruit as i32,
                q(d.tok_m, 10.0),
            ];
            key.extend(d.cats.iter().map(|c| q(*c, 100.0)));
            key.extend(d.tok_split.iter().map(|c| q(c.1, 20.0)));
            if key != self.key {
                // paint the static parts, keep every pixel they changed
                // (only the tree's box is compared: its crown, trunk, roots and their glow)
                let (bx0, bx1) = ((g.x0 as i32 - 70).max(0), cv.w);
                let snap: Vec<Rgb> = (0..cv.h).flat_map(|y| (bx0..bx1).map(move |x| (x, y))).map(|(x, y)| cv.get(x, y)).collect();
                self.stash = Stash::default();
                paint_static(cv, &g, &In { acts: Acts::default(), ..*i }, &mut self.stash);
                self.layer.clear();
                let bw = (bx1 - bx0) as usize;
                for y in 0..cv.h {
                    for x in bx0..bx1 {
                        let k = (y * cv.w + x) as usize;
                        if cv.px[k] != snap[y as usize * bw + (x - bx0) as usize] {
                            self.layer.push((k, cv.px[k]));
                        }
                    }
                }
                self.key = key;
            } else {
                for &(k, c) in &self.layer {
                    if k < cv.px.len() {
                        cv.px[k] = c;
                    }
                }
            }
        }
        paint_dynamic(cv, &g, i, &self.stash, &mut self.paths);
        paint_rim_bees(cv, &g, i, &self.stash, &mut self.paths.bees);
        self.geo = Some(g);
    }
}

fn pals(md: Mood, low: bool) -> ([Rgb; 4], [Rgb; 4], [Rgb; 4]) {
    if md.hot {
        (EMBER, CHAR, ASH)
    } else if low {
        (autumn(), DRY, DRY.map(|c| mix(c, hex(0x1a1410), 0.4)))
    } else {
        (LUSH, HEAVY, BACK)
    }
}

fn sap_color(i: &In) -> (Rgb, [Rgb; 3]) {
    let tab = if i.md.hot { SAP_HELL } else { SAP };
    let pr = i.d.pressure.min(2) as usize;
    let mut c = tab[pr];
    if let Some(u) = i.acts.get(Kind::Pressure) {
        // motion: from the level it rose from to the one it is now (it ends where it rests)
        c = mix(tab[pr.saturating_sub(1)], tab[pr.max(1)], smooth(0.15, 0.55, u));
    }
    if i.md.night {
        c = mix(c, NIGHT, 0.22);
    }
    (c, tab)
}

fn reach_of(g: &Geo, i: &In) -> f32 {
    let mut mem = i.d.mem;
    if let Some(u) = i.acts.get(Kind::Pressure) {
        // the sap surges outward through the spike
        mem = (mem + 0.12 * (1.0 - smooth(0.6, 1.0, u)) * smooth(0.1, 0.5, u)).min(1.0);
    }
    mem * g.maxd
}

fn paint_static(cv: &mut Canvas, g: &Geo, i: &In, st: &mut Stash) {
    let md = i.md;
    let (hot, night, dusk) = (md.hot, md.night, md.dusk);
    let gy = i.gy;
    let small = g.small;
    let fr2 = !small;
    let low = i.low;
    let a = |k: Kind| i.acts.get(k);
    let (sapc, _) = sap_color(i);
    let pal = if hot { BARK_CHAR } else { BARK };
    let l = |c: Rgb| if hot { c } else { lit(c, md, 0.0) };
    if !hot {
        for x in (g.x0.round() as i32 + 4)..(i.ax + 1) {
            if hs(x as f32, 3.3) > 0.3 {
                cv.pa(x as f32, (gy - 1) as f32, BLACK, if night { 0.1 } else { 0.18 });
            }
        }
    }
    // ================================================= ROOTS: the sap's glow in the soil
    let reach = reach_of(g, i);
    let (ga, rad) = (
        if night {
            0.16
        } else if hot {
            0.20
        } else {
            0.07
        },
        if night { 2.2 } else { 1.6 },
    );
    // the glow, in a dense buffer over the roots' box (the kernel is precomputed)
    let ng = &g.net_grid;
    let (fx0, fy0, fw, fh) = (ng.x0 - 3, ng.y0 - 3, ng.w + 6, ng.h + 6);
    let mut field = vec![0f32; (fw.max(0) * fh.max(0)) as usize];
    let mut kern: Vec<(i32, i32, f32)> = vec![];
    for oy in -3..=3 {
        for ox in -3..=3 {
            let dd = (ox as f32).hypot(oy as f32 * 1.2);
            if dd <= rad {
                kern.push((ox, oy, ga * (1.0 - dd / (rad + 0.6))));
            }
        }
    }
    let ymin = gy - if night { 1 } else { 0 };
    for n in g.net.iter().filter(|n| n.d <= reach) {
        for &(ox, oy, av) in &kern {
            let (qx, qy) = (n.p.0 + ox, n.p.1 + oy);
            if qy >= ymin {
                let k = ((qy - fy0) * fw + qx - fx0) as usize;
                if av > field[k] {
                    field[k] = av;
                }
            }
        }
    }
    for (k, &av) in field.iter().enumerate() {
        let (qx, qy) = (fx0 + k as i32 % fw, fy0 + k as i32 / fw);
        if av > 0.0 && !ng.has(qx, qy) {
            cv.pa(qx as f32, qy as f32, sapc, av * if qy < gy { 0.6 } else { 1.0 });
        }
    }
    for n in &g.net {
        let q = (n.p.0, n.p.1 + 1);
        if !g.net_grid.has(q.0, q.1) && lum(cv.get(q.0, q.1)) > 0.28 {
            cv.pa(q.0 as f32, q.1 as f32, hex(0x2a1a10), 0.45);
        }
    }
    // ================================================= TRUNK: bark and the hollow
    let mut shud = 0;
    if let Some(u) = a(Kind::Pressure)
        && 0.3 < u
        && u < 0.55
    {
        shud = if ((u * 40.0) as i32) % 2 == 1 { 1 } else { -1 };
    }
    for &((x, y), p, xc, up) in &g.trunk {
        let mut lv: i32 = if p < 0.12 {
            4
        } else if p < 0.3 {
            3
        } else if p < 0.55 {
            2
        } else if p < 0.85 {
            1
        } else {
            0
        };
        let twist = x as f32 - xc + y as f32 * 0.55 + (y as f32 * 0.45).sin() * 1.2;
        let tw = twist.round() as i32;
        let groove = tw.rem_euclid(4) == 0 && 0.1 < p && p < 0.93;
        let plate = tw.rem_euclid(4) == 2 && 0.15 < p && p < 0.75 && hs(tw as f32, (y / 3) as f32) > 0.5;
        if groove {
            lv = (lv - 2).max(0);
        } else if plate {
            lv = (lv + 1).min(4);
        }
        if up <= 2 && (p < 0.08 || p > 0.92) {
            lv = 1;
        }
        let mut c = lit(pal[lv as usize], md, up as f32 / 30.0);
        if hot && groove && hs(x as f32, y as f32) > 0.35 {
            st.grooves.push((x + if up > 3 { shud } else { 0 }, y));
            c = hex(0x8a1a10);
        }
        if dusk && p < 0.2 && !hot {
            c = mix(c, hex(0xF0997B), 0.25);
        }
        if (night || hot) && up <= 7 {
            c = mix(c, sapc, 0.18 * (1.0 - up as f32 / 8.0) * (i.d.mem * 1.3).min(1.0));
        }
        if !hot && hs(x as f32 * 1.3, y as f32) > 0.93 && p < 0.6 {
            c = mix(c, lit(hex(0x5a7a3a), md, 0.0), 0.5);
        }
        if night && !hot && hs(x as f32 * 2.1, y as f32 * 1.7) > 0.975 {
            c = mix(c, LICHEN, 0.45); // a little magic: lichen that glows at night
        }
        px(cv, x + if up > 3 { shud } else { 0 }, y, c);
    }
    let (kx, ky) = g.kh;
    let hole: &[P] =
        if small { &[(0, 0), (0, 1)] } else { &[(0, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (2, 1), (-1, 2), (0, 2), (1, 2), (2, 2), (0, 3), (1, 3)] };
    for &(ox, oy) in hole {
        px(cv, kx + ox, ky + oy, l(hex(0x120b08)));
    }
    if !small {
        px(cv, kx, ky - 1, l(pal[3]));
        px(cv, kx + 1, ky + 4, l(pal[2]));
        px(cv, kx - 2, ky + 2, l(pal[1]));
    }
    // ================================================= limbs, aerial roots, moss
    for (_, pxs) in &g.limbs {
        for &(x, y, o, w) in pxs {
            px(
                cv,
                x,
                y,
                l(pal[if o == 0 {
                    3
                } else if o < w - 1 {
                    2
                } else {
                    1
                }]),
            );
        }
    }
    let lq = &g.limbs[0].0;
    let hang: [(f32, i32, bool); 5] = [(0.18, 9, true), (0.3, 5, false), (0.42, 12, true), (0.55, 6, false), (0.66, 4, false)];
    for (f, ln, root) in hang.into_iter().filter(|_| !g.short) {
        let fi = f * (lq.len() - 1) as f32;
        let (a0, b0) = (lq[fi as usize], lq[(fi as usize + 1).min(lq.len() - 1)]);
        let mx = a0.0 + (b0.0 - a0.0) * fi.fract();
        let my = a0.1 + (b0.1 - a0.1) * fi.fract() + 1.0;
        let ln = if small { (ln / 3).max(2) } else { (ln as f32 * g.kx).round() as i32 };
        for j in 0..ln {
            if root {
                cv.p(mx, my + j as f32, l(mix(pal[2], pal[1], j as f32 / ln as f32)));
            } else {
                cv.pa(mx, my + j as f32, l(MOSS), 0.85 - j as f32 * 0.12);
            }
        }
    }
    // ================================================= CROWN: disk
    let used = 1.0 - i.free;
    let mut bounds = vec![];
    let mut acc = 0.0;
    for (k, s) in i.d.cats.iter().enumerate() {
        bounds.push((acc, acc + s, k));
        acc += s;
    }
    let cat_at = |r: f32| bounds.iter().find(|b| b.0 <= r && r < b.1).map(|b| b.2);
    let (free_pal, used_pal, back_pal) = pals(md, low);
    let gust = a(Kind::Wyrm);
    for &((x, y), cp, rank) in &g.cpx {
        // the clump's own roundness, then the leaf tuft's (lit top left, a crease beneath)
        let lsh = -(cp.nx * 0.55 + cp.ny * 0.85) * 0.7 + cp.tl * 0.6;
        let mut lv: usize = if lsh > 0.62 {
            3
        } else if lsh > 0.02 {
            2
        } else if lsh > -0.6 {
            1
        } else {
            0
        };
        if cp.crease && cp.edge > 0.8 {
            lv = lv.saturating_sub(1);
        }
        if cp.edge < 1.0 && cp.ny > 0.15 {
            lv = 0;
        }
        let r = hs(x as f32 * 0.7, y as f32 * 1.3);
        if r < 0.06 || ((x + 2 * y).rem_euclid(7) == 0 && lv == 2 && cp.tl > 0.3) {
            lv = (lv + 1).min(3);
        } else if r > 0.94 {
            lv = lv.saturating_sub(1);
        }
        let mut c;
        if cp.layer == 0 {
            c = back_pal[lv];
        } else {
            let heavy = rank < used;
            c = if heavy { used_pal[lv] } else { free_pal[lv] };
            if hot && !heavy {
                st.flick.push(((x, y), free_pal[(lv + 1).min(3)]));
            }
        }
        if gust.is_some() && cp.layer == 2 && cp.ny < -0.3 && window(gust, 0.05, 0.25) > 0.3 && (x + y).rem_euclid(3) == 0 {
            c = free_pal[(lv + 1).min(3)]; // the wyrm's passing breath stirs the top
        }
        if !hot {
            c = lit(c, md, 0.0);
            if !night && !g.cgrid.has(x - 1, y - 1) && lv >= 2 && cp.layer >= 1 {
                c = mix(c, hex(0xd8e8b0), 0.18);
            }
            if dusk && !g.cgrid.has(x - 1, y) {
                c = mix(c, hex(0xF0997B), 0.35);
            }
            if night && !g.cgrid.has(x, y - 1) {
                c = mix(c, PRO, 0.28);
            }
        }
        px(cv, x, y, c);
    }
    // fruit, tinted by category, filling the pads bottom-up
    for s in &g.slots {
        if s.r >= used {
            continue;
        }
        let Some(ci) = cat_at(s.r) else { continue };
        let base = fruit_tint(CATS[ci]);
        let shades = if fr2 { vec![mix(base, WHITE, 0.30), base, base, mix(base, BLACK, 0.28)] } else { vec![base] };
        for (&(cx, cy), &c) in s.cells.iter().zip(shades.iter()) {
            let c = if hot {
                mix(mix(c, BLACK, 0.45), RED, 0.18)
            } else if night {
                mix(mix(c, hex(0xFFE2A8), 0.22), NIGHT, 0.16)
            } else {
                lit(c, md, 0.0)
            };
            px(cv, cx, cy, c);
        }
    }
    // ================================================= TRUNK: the swap vessels' resting fill
    let nv = (i.d.swap.min(1.0) * g.xyl.len() as f32).round() as usize;
    let dark = l(pal[0]);
    for (j, &(x, y)) in g.xyl.iter().enumerate() {
        px(cv, x + if gy - y > 3 { shud } else { 0 }, y, if j < nv { mix(sapc, pal[1], 0.84) } else { dark });
    }
    if !small {
        for &(x, y) in &g.phl {
            px(cv, x + if gy - y > 3 { shud } else { 0 }, y, dark);
        }
    }
    // ================================================= big recent files: heavy fruit on the long limb
    let ub = a(Kind::BigFile);
    let nb = i.d.big_fruit as usize;
    // motion: the data already counts the new file when its act plays: it is the last fruit
    // (no extra one that would pop off when the act ends)
    let shown = if ub.is_some() { nb.max(1) } else { nb }.min(3);
    for k in 0..shown {
        let f = [0.28, 0.42, 0.18][k];
        let fi = f * (lq.len() - 1) as f32;
        let (a0, b0) = (lq[fi as usize], lq[(fi as usize + 1).min(lq.len() - 1)]);
        let x = (a0.0 + (b0.0 - a0.0) * fi.fract()).round();
        let y = (a0.1 + (b0.1 - a0.1) * fi.fract()).round() + if small { 2.0 } else { 3.0 };
        let base = fruit_tint(CATS[[4, 3, 1][k]]);
        let fresh = ub.is_some() && k == shown - 1;
        let mut grow = 1.0;
        if fresh {
            let u = ub.unwrap_or(0.0);
            sparkle(cv, x, y, WHITE, window(ub, 0.0, 0.22), 2); // tell: a white glint on the limb
            grow = smooth(0.15, 0.55, u);
            if grow <= 0.0 {
                continue;
            }
        }
        cv.p(x, y - 1.0, l(pal[1]));
        let size = if grow > 0.6 && fr2 {
            3
        } else if fr2 {
            2
        } else {
            1
        };
        for oy in 0..size {
            for ox in 0..size {
                if size == 3 && [(0, 0), (2, 0), (0, 2), (2, 2)].contains(&(ox, oy)) {
                    continue;
                }
                let mut c = base;
                if (ox, oy) == (0, 0) || (ox, oy) == (1, 0) && size > 1 {
                    c = mix(base, WHITE, 0.3);
                }
                if oy == size - 1 && size > 1 {
                    c = mix(base, BLACK, 0.25);
                }
                c = if hot {
                    mix(c, BLACK, 0.4)
                } else if night {
                    mix(c, NIGHT, 0.2)
                } else {
                    lit(c, md, 0.0)
                };
                cv.p(x - (size / 2) as f32 + ox as f32, y + oy as f32, c);
            }
        }
        if fresh && let Some(u) = ub.filter(|u| *u > 0.35) {
            let v = (u - 0.35) / 0.65;
            for q in 0..3 {
                let qf = q as f32;
                cv.pa(x - 3.0 + qf * 3.0 + (v * 5.0 + qf).sin() * 1.5, y - 3.0 + v * (10.0 + qf * 4.0), l(free_pal[2 + q % 2]), 1.0 - v);
            }
        }
    }
    // ================================================= RIM: today's tokens
    paint_rim(cv, g, i, st);
    // ================================================= low disk: a pale scar and fallen leaves
    if low {
        let lj = lq[1];
        let pale = if hot { ORG } else { l(hex(0xE8D5A8)) };
        let cells: &[(f32, f32)] = if fr2 { &[(0.0, -1.0), (0.0, 0.0), (1.0, 1.0)] } else { &[(0.0, 0.0)] };
        for &(ox, oy) in cells {
            cv.p(lj.0 + ox, lj.1 + oy, pale);
        }
        let au = autumn();
        for k in 0..(if small { 8 } else { 16 }) {
            let x = g.x0 + 2.0 + hs(k as f32, 7.0) * (g.x1 - g.x0 - 4.0);
            if (x - g.tx).abs() < 7.0 {
                continue;
            }
            let c = if k % 4 != 0 { au[2 + (k % 2) as usize] } else { fruit_tint(CATS[(k % 6) as usize]) };
            cv.p(x, (gy - 1) as f32, if hot { mix(c, BLACK, 0.5) } else { lit(c, md, 0.0) });
        }
    }
}

fn paint_rim(cv: &mut Canvas, g: &Geo, i: &In, st: &mut Stash) {
    let md = i.md;
    let hot = md.hot;
    let fr2 = !g.small;
    if g.rim.is_empty() {
        return;
    }
    let today = i.d.tok_m.max(0.0);
    let mut big = today.floor() as usize;
    // (floor: the big bloom comes at the million, with its act, not at 0.95 M)
    let mut smalls = (((today - big as f32) * 10.0).floor() as usize).min(9);
    let um = i.acts.get(Kind::Milestone);
    let spots = &g.big_spots;
    // motion: the small blossoms' places come from the real count all through the act
    let reserve = &spots[..(big.max(1) + 1).min(spots.len())];
    if let Some(u) = um {
        // the count already crossed: the ten small blossoms fold into the new honey bloom
        if u < 0.6 {
            big = big.saturating_sub(1);
            smalls = 10;
        }
    }
    let mut sm: Vec<P> = g.rim.iter().copied().filter(|k| reserve.iter().all(|o| (k.0 - o.0).abs() + (k.1 - o.1).abs() > 2)).collect();
    if sm.is_empty() {
        sm = g.rim.clone();
    }
    let tint_at = |idx: usize, n: usize| -> Rgb {
        let r = (idx as f32 + 0.5) / n.max(1) as f32;
        let mut acc = 0.0;
        for &(c, f) in &i.d.tok_split {
            acc += f;
            if r <= acc {
                return c;
            }
        }
        i.d.tok_split.last().map(|x| x.0).unwrap_or(agent_tint(""))
    };
    let pet = if hot { hex(0x8a4a30) } else { lit(BLOSSOM, md, 0.0) };
    let hon = honey();
    for k in 0..smalls.min(10) {
        let (x, y) = sm[(k * sm.len() / 10).min(sm.len() - 1)];
        let (xf, yf) = (x as f32, y as f32);
        let c = tint_at(k, smalls);
        let c = if hot { mix(c, BLACK, 0.45) } else { lit(c, md, 0.0) };
        if let Some(u) = um {
            if u > 0.4 {
                // the small blossoms fly together into the bloom
                let v = smooth(0.4, 0.62, u);
                let (tx, ty) = spots[big.min(spots.len() - 1)];
                cv.pa(xf + (tx as f32 - xf) * v, yf - 1.0 + (ty as f32 - yf) * v, hon, 0.9 * (1.0 - smooth(0.5, 0.6, u)));
                continue;
            }
            let wx = g.x0 + (g.x1 - g.x0) * (u / 0.4);
            let gl = (1.0 - (xf - wx).abs() / 4.0).max(0.0);
            sparkle(cv, xf, yf - 1.0, hon, gl, 1);
        }
        // motion: the tenth (the one that made the million) opens as the act starts
        let op = match um {
            Some(u) if k == 9 => smooth(0.0, 0.12, u),
            _ => 1.0,
        };
        cv.pa(xf, yf - 1.0, pet, op);
        if fr2 {
            cv.pa(xf, yf, c, op);
            cv.pa(xf - 1.0, yf - 1.0, mix(pet, c, 0.3), 0.6 * op);
        } else {
            cv.pa(xf, yf - 1.0, c, op);
        }
    }
    if um.is_some() {
        let (x, y) = sm[0];
        sparkle(cv, x as f32, y as f32 - 2.0, hon, window(um, 0.0, 0.2), 2); // tell: a honey sparkle
    }
    // (from 0.6 on, `big` is the real count: the newest bloom is the last one)
    let nbig = big;
    for (k, spot) in spots.iter().enumerate().take(nbig) {
        let (x, y) = (spot.0 as f32, spot.1 as f32 - 1.0);
        let mut op = 1.0;
        if let Some(u) = um
            && k == nbig - 1
            && u >= 0.55
        {
            op = smooth(0.6, 0.8, u);
            let w = window(um, 0.6, 1.0);
            cv.disc(x, y, 4, hon, 0.22 * w);
            for ai in 0..8 {
                let ang = ai as f32 / 8.0 * std::f32::consts::TAU + 0.2;
                let n = (4.0 * smooth(0.6, 0.85, u)).round() as i32;
                for r in 2..2 + n {
                    let rf = r as f32;
                    cv.pa(x + ang.cos() * rf, y + ang.sin() * rf, hon, 0.7 * w * (1.0 - rf / 7.0));
                }
            }
        }
        if fr2 {
            blossom(cv, x, y, op, if hot { hex(0xc07a2a) } else { hon }, md);
            cv.pa(x, y - 2.0, pet, 0.5 * op);
        } else {
            cv.pa(x, y, hon, op);
        }
    }
    st.sm = sm;
}

/// The rim's commuting bees (one per live session), drawn over the dynamic layer.
fn paint_rim_bees(cv: &mut Canvas, g: &Geo, i: &In, st: &Stash, bees: &mut [(super::motion::Glide, super::motion::Fade, (f32, f32)); 3]) {
    let gy = i.gy;
    let t = i.t;
    let amb = 1.0 - 0.65 * i.duck;
    // ================================================= RIM: one commuting bee per live session
    // motion: each slot's bee glides when its path jumps (a new rate or bed, the duck sending it
    // home and back) and fades in and out with its session (rising away as it leaves)
    let frame = super::motion::Frame::new(cv.w, gy);
    let live = if st.sm.is_empty() { 0 } else { i.d.sessions.len().min(3) };
    for k in 0..3 {
        let slot = &mut bees[k];
        let on = k < live;
        let vis = slot.1.step(on, t, 0.8, 0.8);
        if vis <= 0.0 {
            slot.0 = Default::default();
            continue;
        }
        let (p, fly, pollen, speed) = if on {
            let sm = &st.sm;
            let (tint, rate, bed) = i.d.sessions[k];
            let bx = bed.map(|b| b as f32).unwrap_or(g.x0 - 20.0) + k as f32 * 4.0 - 4.0;
            let by = (gy - 12) as f32;
            let (tx, ty) = sm[(1 + k * 3) % sm.len()];
            let (tx, ty) = (tx as f32 - 1.0, ty as f32 - 2.0);
            if amb < 0.9 {
                ((bx, (gy - 3) as f32), false, None, 0.0) // ducked: it waits at its bed
            } else {
                let dist = (tx - bx).hypot(ty - by);
                let period = (12.0 - 6.0 * rate.min(1.0)).max(dist / 9.0 / 0.45 * 1.0) as f64;
                let ph = frac(t / period + k as f64 * 0.37);
                let arc = |v: f32| (std::f32::consts::PI * v).sin() * 4.0;
                if ph < 0.45 {
                    let v = smooth(0.0, 1.0, ph / 0.45);
                    ((bx + (tx - bx) * v, by + (ty - by) * v - arc(v)), true, Some(tint), 14.0)
                } else if ph < 0.6 {
                    ((tx, ty), false, None, 14.0)
                } else {
                    let v = smooth(0.0, 1.0, (ph - 0.6) / 0.4);
                    ((tx + (bx - tx) * v, ty + (by - ty) * v - arc(v)), true, None, 14.0)
                }
            }
        } else {
            // its session ended: up and away from where it was
            ((slot.2.0, slot.2.1 - 12.0), true, None, 0.0)
        };
        if on {
            slot.2 = p;
        }
        let (x, y) = slot.0.at(p, t, frame, speed);
        bee(cv, x.round(), y.round(), fly || !slot.0.settled(), t, vis, pollen);
    }
}

/// The bead paths and the lit root pixels for one sap reach (rebuilt only when it changes).
#[derive(Default)]
struct Paths {
    reach: i32,
    up: Vec<Vec<P>>,
    down: Vec<Vec<P>>,
    litc: Vec<(i32, i32, f32)>,
    /// motion: the rim's commuting bees (per slot): glide, presence, last path point
    bees: [(super::motion::Glide, super::motion::Fade, (f32, f32)); 3],
}

impl Paths {
    fn for_reach(&mut self, g: &Geo, reach: f32) {
        let rq = (reach * 2.0).round() as i32;
        if rq == self.reach && !self.up.is_empty() {
            return;
        }
        self.reach = rq;
        let maxd = g.maxd;
        self.up = (0..8)
            .map(|k| {
                let ch = &g.chains[[0, 1, 2, 3][k % 4]];
                let mut v: Vec<P> = ch.iter().filter(|c| c.2 <= reach.min(14.0)).map(|c| (c.0, c.1)).rev().collect();
                v.extend(g.xyl.iter().copied());
                v.extend(g.branches[k % 3].iter().copied());
                v
            })
            .collect();
        self.down = (0..8)
            .map(|k| {
                let ch = &g.chains[[1, 0, 3, 2][k % 4]];
                let mut v: Vec<P> = g.branches[k % 3].iter().rev().copied().collect();
                v.extend((if g.small { &g.xyl } else { &g.phl }).iter().rev().copied());
                v.extend(ch.iter().filter(|c| c.2 <= (maxd * 0.8).min(24.0)).map(|c| (c.0, c.1)));
                v
            })
            .collect();
        self.litc = g.chains.iter().flatten().copied().filter(|p| 3.0 < p.2 && p.2 <= reach).collect();
    }
}

fn paint_dynamic(cv: &mut Canvas, g: &Geo, i: &In, st: &Stash, paths: &mut Paths) {
    let md = i.md;
    let (hot, night) = (md.hot, md.night);
    let gy = i.gy;
    let t = i.t;
    let small = g.small;
    let fr2 = !small;
    let low = i.low;
    let amb = 1.0 - 0.65 * i.duck;
    let a = |k: Kind| i.acts.get(k);
    let (sapc, tab) = sap_color(i);
    let pr = i.d.pressure.min(2) as usize;
    let reach = reach_of(g, i);
    let maxd = g.maxd;
    // ================================================= ROOTS: sap reach (RAM), colour (pressure)
    // (distance, colour, strength): motion: each band fades in and out at its window's edges
    let edge = |u: f32, a: f32, b: f32| smooth(a, a + 0.06, u) * (1.0 - smooth(b - 0.06, b, u));
    let mut bands: Vec<(f32, Rgb, f32)> = vec![];
    if let Some(u) = a(Kind::SwapOut).filter(|u| *u < 0.4) {
        bands.push(((1.0 - u / 0.4) * reach, mix(tab[pr], WHITE, 0.5), edge(u, 0.0, 0.4)));
    }
    if let Some(u) = a(Kind::SwapIn).filter(|u| *u > 0.55) {
        bands.push(((u - 0.55) / 0.45 * maxd, NECTAR, edge(u, 0.55, 1.0)));
    }
    if let Some(u) = a(Kind::Pressure).filter(|u| *u < 0.6) {
        bands.push((u / 0.6 * maxd, mix(sapc, WHITE, 0.35), edge(u, 0.0, 0.6)));
    }
    let tq = (t * 4.0).floor() / 4.0; // root shimmer steps at 4 Hz
    for n in &g.net {
        let soil = cv.get(n.p.0, n.p.1);
        let wood = if hot {
            mix(soil, hex(0x3a2a26), 0.6)
        } else if lum(soil) < 0.28 {
            mix(soil, hex(0x9a7a58), 0.42)
        } else {
            mix(soil, hex(0x2a1a10), 0.55)
        };
        let mut c = if n.d <= reach {
            let sh = 0.5 + 0.5 * ((n.d * 0.55) as f64 - tq * 2.2).sin() as f32 * amb;
            let k = if n.under {
                0.30
            } else if !night && !hot {
                0.62
            } else {
                0.78
            };
            if reach - n.d < 1.6 { mix(sapc, WHITE, 0.35) } else { mix(wood, mix(sapc, WHITE, 0.12 * sh), k) }
        } else if n.under {
            mix(wood, BLACK, 0.25)
        } else {
            wood
        };
        for &(bd, bc, k) in &bands {
            if (n.d - bd).abs() < 2.5 {
                c = mix(c, bc, (1.0 - (n.d - bd).abs() / 2.5) * k);
            }
        }
        let _ = n.w;
        px(cv, n.p.0, n.p.1, c);
    }
    // compression knots (ambient, ducked): more as the compressor works harder
    let nk = ((i.d.compress_pps.max(1.0).log10() - 1.8).round().clamp(0.0, 4.0) * amb).round() as usize;
    paths.for_reach(g, reach);
    let paths = &*paths;
    let litc = &paths.litc;
    if !litc.is_empty() {
        for k in 0..nk {
            let ph = t * 0.9 + k as f64 * 0.37;
            let env = (std::f32::consts::PI * frac(ph)).sin();
            let (x, y, _) = litc[((hs(ph.floor() as f32, k as f32 * 7.1) * litc.len() as f32) as usize).min(litc.len() - 1)];
            let c = mix(cv.get(x, y), mix(sapc, WHITE, 0.5), 0.8 * env);
            px(cv, x, y, c);
            cv.pa((x - 1) as f32, y as f32, BLACK, 0.35 * env);
            cv.pa((x + 1) as f32, y as f32, BLACK, 0.35 * env);
        }
    }
    // pressure: cracks at rest for warn / critical; the spike opens them in sequence
    let up = a(Kind::Pressure);
    // (the spike opens the set of the level it rose to: the one that then stays)
    let show = if up.is_some() { pr.max(1) } else { pr };
    if show >= 1 {
        let cracks: &[i32] = if show == 1 { &[-7, -15, -27, -37, 8] } else { &[-5, -10, -15, -21, -27, -34, -42, 7, 12] };
        for (j, &dx) in cracks.iter().enumerate() {
            let mut dust = 0.0;
            if let Some(u) = up {
                let at = 0.3 + dx.abs() as f32 / 45.0 * 0.35;
                if u < at {
                    continue;
                }
                dust = window(up, at, at + 0.3);
            }
            let x = (g.tx + dx as f32 * g.kx).round() as i32;
            let zz = if j % 2 == 1 { [0, 1, 1, 0] } else { [0, -1, -1, 0] };
            for (k, z) in zz.iter().enumerate().take(2 + j % 3) {
                px(cv, x + z, gy + k as i32, hex(0x140d08));
                if night || hot {
                    cv.pa((x + z + 1) as f32, (gy + k as i32) as f32, sapc, 0.25);
                }
            }
            let base = cv.get(x + 2, gy + 1);
            px(cv, x + 1, gy - 1, mix(base, WHITE, 0.08));
            if dust > 0.0 {
                for q in 0..3 {
                    cv.pa((x + q - 1) as f32, (gy - 2 - q % 2) as f32 - dust * 2.0, mix(base, WHITE, 0.3), 0.7 * dust);
                }
            }
        }
    }
    if up.is_some() {
        // tell: an amber line flashes along the soil
        let av = window(up, 0.0, 0.2);
        for x in (g.tx - maxd).round() as i32..i.ax {
            cv.pa(x as f32, gy as f32, tab[1], 0.7 * av);
        }
    }
    // hellscape: the bark's grooves glow; ember leaves flicker
    if hot {
        for (k, &(x, y)) in st.grooves.iter().enumerate() {
            let v = (0.5 + 0.5 * (t * 2.1 + y as f64 * 0.9 + x as f64).sin() as f32) * 0.7;
            let _ = k;
            px(cv, x, y, mix(hex(0x8a1a10), ORG, v));
        }
        for &((x, y), c) in &st.flick {
            if (t * 1.7 + hs(x as f32, y as f32) as f64 * 40.0).sin() > 0.75 {
                px(cv, x, y, c);
            }
        }
    }
    // ================================================= TRUNK: swap beads
    let out_c = mix(tab[pr], WHITE, 0.5);
    let in_c = if hot { hex(0xf4d08a) } else { NECTAR };
    let up_path = |k: usize| -> &[P] { &paths.up[k % 8] };
    let down_path = |k: usize| -> &[P] { &paths.down[k % 8] };
    let bead = |cv: &mut Canvas, path: &[P], s: f32, col: Rgb, trail: usize, glow: f32, vis: f32| {
        if !(0.0..=1.0).contains(&s) || path.is_empty() {
            return;
        }
        // motion: it fades in where its path starts and out where it ends (never pops)
        let vis = vis * smooth(0.0, 0.1, s) * smooth(0.0, 0.1, 1.0 - s);
        let i0 = (s * (path.len() - 1) as f32) as i32;
        for bq in 0..=trail as i32 {
            let j = i0 - bq;
            if j >= 0 && (j as usize) < path.len() {
                let (x, y) = path[j as usize];
                let c = mix(col, cv.get(x, y), bq as f32 / (trail + 1) as f32);
                cv.pa(x as f32, y as f32, c, vis);
                if bq == 0 && fr2 {
                    cv.pa((x - 1) as f32, y as f32, col, 0.55 * vis);
                }
                if glow > 0.0 && bq == 0 {
                    cv.pa((x - 2) as f32, y as f32, col, glow * vis);
                    cv.pa((x + 1) as f32, y as f32, col, glow * vis);
                    cv.pa(x as f32, (y - 1) as f32, col, glow * 0.7 * vis);
                }
            }
        }
    };
    let fruit_near = |pt: P, n: usize| -> Vec<P> {
        let mut v: Vec<(f32, P)> =
            g.slots.iter().filter(|s| s.r < 1.0 - i.free).map(|s| (((s.x - pt.0) as f32).hypot((s.y - pt.1) as f32), (s.x, s.y))).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().take(n).map(|v| v.1).collect()
    };
    let flow = |cv: &mut Canvas, out: bool, tv: usize, ph: f64| {
        let n = ([0.0, 1.0, 3.0, 6.0][tv] * if tv <= 1 { 1.0 } else { amb }).round() as usize;
        let sp = [0.0, 0.22, 0.42, 0.75][tv];
        for k in 0..n {
            let s = frac(ph * sp + k as f64 / n.max(1) as f64);
            let path = if out { up_path(k) } else { down_path(k) };
            bead(cv, path, s, if out { out_c } else { in_c }, tv, [0.0, 0.0, 0.15, 0.3][tv], 1.0);
        }
        if tv == 3 {
            for &(x, y) in if out { &g.xyl } else { &g.phl } {
                cv.pa(x as f32, y as f32, if out { out_c } else { in_c }, 0.5 * amb);
            }
        }
    };
    if let Some(u) = a(Kind::SwapOut) {
        let (bx, by) = g.xyl[0];
        let av = window(Some(u), 0.0, 0.22); // tell: a mint ring at the trunk foot
        for q in 0..12 {
            let ang = q as f32 / 12.0 * std::f32::consts::TAU;
            cv.pa(bx as f32 + ang.cos() * (2.0 + u * 12.0), by as f32 + 1.0 + ang.sin() * 1.2, out_c, 0.8 * av);
        }
        for k in 0..8 {
            // motion: the beads still on their way fade out before the act ends
            bead(cv, up_path(k), u * 1.55 - 0.25 - k as f32 * 0.08, out_c, 3, 0.45, 1.0 - smooth(0.85, 1.0, u));
        }
        let w = window(Some(u), 0.15, 1.0);
        for &(x, y) in &g.xyl {
            cv.pa(x as f32, y as f32, out_c, 0.7 * w);
            cv.pa((x - 1) as f32, y as f32, out_c, 0.25 * w);
        }
        for p in &g.branches {
            let n = (smooth(0.55, 0.9, u) * p.len() as f32) as usize;
            for &(x, y) in &p[..n.min(p.len())] {
                cv.pa(x as f32, y as f32, out_c, 0.7 * (1.0 - smooth(0.9, 1.0, u)));
            }
            if let Some(&end) = p.last() {
                for (fx, fy) in fruit_near(end, 2) {
                    sparkle(cv, fx as f32, fy as f32, out_c, window(Some(u), 0.78, 1.0), 1);
                }
            }
        }
    } else {
        flow(cv, true, rate_tier(i.d.swap_out_mbps), t);
    }
    if let Some(u) = a(Kind::SwapIn) {
        let (tx, ty) = *g.phl.last().unwrap_or(&(0, 0));
        sparkle(cv, tx as f32, ty as f32, in_c, window(Some(u), 0.0, 0.22), 2); // tell: a cream flash at the top
        for p in &g.branches {
            if let Some(&end) = p.last() {
                for (fx, fy) in fruit_near(end, 2) {
                    sparkle(cv, fx as f32, fy as f32, in_c, window(Some(u), 0.0, 0.3), 1);
                }
            }
            let n = (smooth(0.1, 0.35, u) * p.len() as f32) as usize;
            for &(x, y) in p.iter().rev().take(n) {
                cv.pa(x as f32, y as f32, in_c, 0.5 * (1.0 - smooth(0.4, 0.6, u)));
            }
        }
        for k in 0..8 {
            bead(cv, down_path(k), u * 1.5 - 0.2 - k as f32 * 0.07, in_c, 3, 0.3, 1.0 - smooth(0.85, 1.0, u));
        }
        for &(x, y) in &g.phl {
            cv.pa(x as f32, y as f32, in_c, 0.5 * window(Some(u), 0.2, 0.85));
        }
    } else {
        flow(cv, false, rate_tier(i.d.swap_in_mbps), t + 0.7);
    }
    // ================================================= ambient particles
    let (x0, x1) = (g.x0, g.x1);
    if low {
        let au = autumn();
        for k in 0..((if small { 3.0 } else { 5.0 }) * amb).round() as usize {
            let v = frac(t * 0.16 + k as f64 / 5.0);
            let kf = k as f32;
            let x = x0 + 6.0 + hs(kf, 3.0) * (x1 - x0 - 12.0) - v * 6.0 + (v * 7.0 + kf).sin() * 1.5;
            let y = g.oy + 12.0 * g.kx + v * (gy as f32 - g.oy - 12.0 * g.kx);
            let c = if hot { mix(ORG, YEL, 0.3) } else { lit(au[3 - k % 2], md, 0.0) };
            cv.pa(x, y, c, 1.0 - (v - 0.8).max(0.0) * 4.0);
        }
    }
    if hot {
        for k in 0..4 {
            let v = frac(t * 0.35 + k as f64 / 4.0);
            let kf = k as f32;
            cv.pa(x0 + 8.0 + hs(kf, 11.0) * (x1 - x0 - 16.0) + (v * 5.0 + kf).sin() * 2.0, g.oy + 10.0 - v * 8.0, mix(YEL, ORG, v), 0.9 * (1.0 - v));
        }
    }
    if let Some(u) = up.filter(|u| 0.3 < *u && *u < 0.8) {
        // the spike shakes a few leaves loose
        let (fp, _, _) = pals(md, low);
        for k in 0..4 {
            let v = (u - 0.3) / 0.5;
            let kf = k as f32;
            cv.pa(
                x0 + 14.0 + kf * 9.0 + (v * 8.0 + kf).sin() * 1.2,
                g.oy + 18.0 * g.kx + v * (8.0 + kf * 3.0),
                if hot { fp[2] } else { lit(fp[2], md, 0.0) },
                1.0 - v,
            );
        }
    }
}

/// Turns the model's per-tick readings into what the tree shows, plus the event triggers.
/// Pure bookkeeping on the data tick: no I/O and nothing per frame.
/// Swap growing by more than this within `SWAP_WINDOW` seconds is a swap-out burst.
const SWAP_GREW: u64 = 256 << 20;
const SWAP_WINDOW: f64 = 4.0;

#[derive(Default)]
pub struct Feed {
    prev: Option<(f64, u64, u64, u64)>,
    /// swap used over the last few seconds (its growth is judged over a fixed window, whatever
    /// the data tick)
    swap_hist: std::collections::VecDeque<(f64, u64)>,
    swin_mean: f32,
    pressure: Option<u8>,
    tok_m: Option<u32>,
    seen: HashSet<String>,
    seeded: bool,
}

/// One tick's raw inputs for `Feed::update`.
pub struct Raw<'a> {
    pub t: f64,
    pub mem: crate::sys::Mem,
    /// bytes per category, in `CATS` order, and the disk's capacity
    pub cats: [u64; 6],
    pub total: u64,
    /// big recent files: (path, bytes, mtime)
    pub recent: Vec<(&'a str, u64, f64)>,
    /// today's work tokens and the per-agent split
    pub tok_today: u64,
    pub tok_split: Vec<(Rgb, f32)>,
    pub sessions: Vec<(Rgb, f32, Option<i32>)>,
}

impl Feed {
    pub fn update(&mut self, r: Raw) -> (TreeData, Vec<Kind>) {
        let m = r.mem;
        let mut ev = vec![];
        let mut d = TreeData::default();
        if r.total > 0 {
            for (k, b) in r.cats.iter().enumerate() {
                d.cats[k] = *b as f32 / r.total as f32;
            }
        }
        if m.total > 0 {
            d.mem = ((m.app + m.wired + m.compressed) as f32 / m.total as f32).clamp(0.0, 1.0);
            d.swap = (m.swap_used as f32 / m.total as f32).clamp(0.0, 1.0);
        }
        d.pressure = m.pressure.min(2);
        // paging rates from the cumulative counters
        if let Some((t0, si, so, co)) = self.prev {
            let dt = (r.t - t0).max(0.2) as f32;
            d.swap_in_mbps = m.swapin_bytes.saturating_sub(si) as f32 / 1e6 / dt;
            d.swap_out_mbps = m.swapout_bytes.saturating_sub(so) as f32 / 1e6 / dt;
            d.compress_pps = m.compressions.saturating_sub(co) as f32 / dt;
            let low = self.swap_hist.iter().map(|h| h.1).min().unwrap_or(m.swap_used);
            if d.swap_out_mbps > 50.0 || m.swap_used.saturating_sub(low) > SWAP_GREW {
                ev.push(Kind::SwapOut);
                self.swap_hist.clear(); // one burst per growth, not one per tick of the window
            }
            if d.swap_in_mbps > 5.0 && d.swap_in_mbps >= 3.0 * self.swin_mean.max(0.5) {
                ev.push(Kind::SwapIn);
            }
            self.swin_mean += (d.swap_in_mbps - self.swin_mean) * (dt / 60.0).min(1.0);
        }
        self.prev = Some((r.t, m.swapin_bytes, m.swapout_bytes, m.compressions));
        self.swap_hist.retain(|h| r.t - h.0 < SWAP_WINDOW);
        self.swap_hist.push_back((r.t, m.swap_used));
        // memory pressure stepping up
        if let Some(p) = self.pressure
            && d.pressure > p
        {
            ev.push(Kind::Pressure);
        }
        self.pressure = Some(d.pressure);
        // big files landing (the first sighting only seeds the list)
        let day = 24.0 * 3600.0;
        d.big_fruit = r.recent.iter().filter(|f| f.1 >= 500_000_000 && r.t - f.2 < day).count().min(3) as u8;
        for (p, b, _) in &r.recent {
            if *b >= 500_000_000 && self.seen.insert(p.to_string()) && self.seeded {
                ev.push(Kind::BigFile);
            }
        }
        if self.seen.len() > 256 {
            self.seen.clear();
            self.seeded = false;
        } else {
            self.seeded = true;
        }
        // tokens: each whole million today is a milestone
        d.tok_m = r.tok_today as f32 / 1e6;
        let mi = (r.tok_today / 1_000_000) as u32;
        if let Some(p) = self.tok_m
            && mi > p
        {
            ev.push(Kind::Milestone);
        }
        self.tok_m = Some(mi);
        d.tok_split = r.tok_split;
        d.sessions = r.sessions;
        (d, ev)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(t: f64, mem: crate::sys::Mem, tok: u64, recent: Vec<(&str, u64, f64)>) -> Raw<'_> {
        Raw { t, mem, cats: [1; 6], total: 10, recent, tok_today: tok, tok_split: vec![], sessions: vec![] }
    }

    /// Frame cost of the tree at a half-block size and a large graphics size, at rest and while
    /// events play: `cargo test --release ui::tree::tests::frame_cost -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn frame_cost() {
        for (w, h) in [(170, 52), (400, 80), (400, 232)] {
            let gy = h - 8;
            let d = TreeData::mock(0.42, 0.0);
            let t0 = std::time::Instant::now();
            let _ = Geo::build(gy, h, w - 4, false, None);
            eprintln!("{w}x{h} px: geometry built in {:.1} ms", t0.elapsed().as_secs_f64() * 1e3);
            let cases: [(&str, Option<(Kind, f32)>); 4] = [
                ("at rest", None),
                ("swap burst", Some((Kind::SwapOut, 0.5))),
                ("Seedwyrm flying", Some((Kind::Wyrm, 0.6))),
                ("pressure spike", Some((Kind::Pressure, 0.5))),
            ];
            let mut line = format!("{w}x{h} px:");
            for (name, ev) in cases {
                let mut cv = Canvas::new(w, h);
                let mut tree = Tree::new();
                let mut acts = Acts::default();
                if let Some((k, u)) = ev {
                    acts.set(k, u);
                }
                let n = 400;
                let mut best = f64::MAX;
                for rep in 0..3 {
                    let t0 = std::time::Instant::now();
                    for f in 0..n {
                        for (k, p) in cv.px.iter_mut().enumerate() {
                            *p = [60.0 + (k % 7) as f32, 120.0, 200.0]; // a fresh sky each frame
                        }
                        let i = In { gy, ax: w - 4, d: &d, md: Mood::default(), free: 0.42, low: false, t: (rep * n + f) as f64 / 12.0, acts, duck: 0.0 };
                        tree.draw(&mut cv, &i);
                    }
                    best = best.min(t0.elapsed().as_secs_f64() / n as f64 * 1e6);
                }
                line += &format!("  {name} {best:.0} µs");
            }
            eprintln!("{line}");
        }
    }

    #[test]
    fn fitted_tree_stands_whole_inside_its_box() {
        // the Disk view's panel sizes, from 80×24 half blocks to a wide kitty window, and tall
        // portrait boxes: every crown, trunk, limb and root pixel lands inside, with a margin
        for (w, h) in [(24, 20), (30, 22), (42, 30), (66, 50), (90, 64), (130, 96), (170, 100), (42, 90), (82, 170)] {
            for low in [false, true] {
                let mut tree = Tree::new();
                let (gy, _) = tree.fit(w, h, low);
                let g = tree.geo.as_ref().unwrap();
                assert!(!g.short, "{w}x{h}: the whole tree keeps its long limb");
                let mut px: Vec<P> = g.cpx.iter().map(|c| c.0).collect();
                px.extend(g.trunk.iter().map(|t| t.0));
                px.extend(g.limbs.iter().flat_map(|l| l.1.iter().map(|p| (p.0, p.1))));
                px.extend(g.net.iter().map(|n| n.p));
                for (x, y) in px {
                    assert!(x >= 0 && x < w && y >= 0 && y < h, "{w}x{h}: pixel ({x}, {y}) outside");
                }
                let top = g.cpx.iter().map(|c| c.0.1).min().unwrap();
                assert!(top >= 1 && gy < h, "{w}x{h}: crown top {top}, ground {gy}");
                // it fills the box: the width or the height is nearly used up
                let (x0, x1) = (g.x0.min(g.net.iter().map(|n| n.p.0 as f32).fold(f32::MAX, f32::min)), g.x1);
                assert!(x1 - x0 > w as f32 * 0.8 || (gy - top) as f32 > (h as f32 - 6.0) * 0.75, "{w}x{h}: too small ({x0}..{x1}, {top}..{gy})");
            }
        }
    }

    #[test]
    fn feed_triggers_on_steps_not_levels() {
        let mut f = Feed::default();
        let mut m = crate::sys::Mem { total: 16 << 30, app: 8 << 30, pressure: 1, ..Default::default() };
        let (_, ev) = f.update(raw(0.0, m, 2_400_000, vec![("/a", 600_000_000, 0.0)]));
        assert!(ev.is_empty(), "the first tick only seeds: {ev:?}");
        m.pressure = 2;
        m.swapout_bytes = 200_000_000; // 100 MB/s over 2 s
        let (d, ev) = f.update(raw(2.0, m, 3_000_000, vec![("/a", 600_000_000, 0.0), ("/b", 900_000_000, 1.0)]));
        assert!(ev.contains(&Kind::Pressure) && ev.contains(&Kind::SwapOut) && ev.contains(&Kind::Milestone) && ev.contains(&Kind::BigFile));
        assert!((d.swap_out_mbps - 100.0).abs() < 0.1);
        assert_eq!(d.big_fruit, 2);
        let (_, ev) = f.update(raw(4.0, m, 3_100_000, vec![("/a", 600_000_000, 0.0), ("/b", 900_000_000, 1.0)]));
        assert!(ev.is_empty(), "steady state: {ev:?}");
    }

    #[test]
    fn swap_growth_is_judged_over_a_window_not_a_tick() {
        // 300 MB of swap growth spread over 3 s of 1-s ticks (100 MB/s of swap-outs would
        // trigger on rate alone, so the counters stay quiet): one burst, then none
        let mut f = Feed::default();
        let mut m = crate::sys::Mem { total: 16 << 30, swap_used: 1 << 30, ..Default::default() };
        let mut fired = vec![];
        for k in 0..8 {
            if (1..=3).contains(&k) {
                m.swap_used += 100 << 20;
            }
            let (_, ev) = f.update(raw(k as f64, m, 0, vec![]));
            fired.push(ev.contains(&Kind::SwapOut));
        }
        assert_eq!(fired, [false, false, false, true, false, false, false, false]);
    }
}
