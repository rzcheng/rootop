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
/// Leaf-ball ramps, crease → highlight (each ball is shaded like a small sphere, lit top left).
const LUSH: [Rgb; 5] = [hex(0x1d3a22), hex(0x2c5a2e), hex(0x47803a), hex(0x74a64c), hex(0xa9cf6c)];
/// the back layer: cooler and darker, so the front balls stand out from it
const BACK: [Rgb; 5] = [hex(0x15292a), hex(0x1e3a36), hex(0x2c5246), hex(0x426c56), hex(0x5d8a66)];
const AUTUMN0: [Rgb; 5] = [hex(0x4a2814), hex(0x86461c), hex(0xbb7228), hex(0xdca24c), hex(0xf0c878)];
const DRY: [Rgb; 5] = [hex(0x2a2414), hex(0x423a1c), hex(0x5e5226), hex(0x7c6e36), hex(0x968a50)];
const EMBER: [Rgb; 5] = [hex(0x3a0c0a), hex(0x86200f), hex(0xb23a16), hex(0xd04a1c), hex(0xf39a32)];
const CHAR: [Rgb; 5] = [hex(0x120d0c), hex(0x1e1716), hex(0x2c2220), hex(0x3e302b), hex(0x4c3b34)];
const BARK: [Rgb; 5] = [hex(0x231812), hex(0x3e2c22), hex(0x5a463a), hex(0x7c6a5a), hex(0x968470)];
const BARK_CHAR: [Rgb; 5] = [hex(0x0c0909), hex(0x171111), hex(0x221a18), hex(0x302422), hex(0x3c2e2a)];
const MOSS: Rgb = hex(0x7f8c6c);
const LICHEN: Rgb = hex(0xa8d8c4);
/// Disk categories in fill order (system first, the reclaimable caches last, next to free space):
/// the legend's hues, a touch riper, as the fruit's colours.
pub const CATS: [Rgb; 6] = [hex(0x8C8A9E), hex(0x5DCAA5), hex(0xB8B4A0), hex(0xED93B1), hex(0x8F87E8), hex(0xEF9F27)];

fn autumn() -> [Rgb; 5] {
    AUTUMN0.map(|c| sat(c, 0.85))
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
/// The crown's pads (cx, cy, rx, ry), in authored px: the outline each part of the crown fills.
/// 0 = the head over the trunk, 1 = the reaching pad on the long limb over the next bed,
/// 2 = its tip, 3 = the low pad on the right limb. The leaf balls' centres fill each outline
/// shrunk by a ball's radius, so the silhouette holds at every size (bigger trees get more
/// balls, not a thinner crown).
const PADS: [(f32, f32, f32, f32); 4] = [(155.5, 10.0, 19.5, 11.0), (130.0, 12.0, 17.0, 9.0), (115.0, 12.5, 10.0, 7.0), (163.0, 17.0, 13.0, 9.5)];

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
    /// 0 = the back layer (cool, dark), 1 = a front leaf ball
    layer: u8,
    /// the ball it belongs to (front balls index `Geo::balls`)
    ball: u16,
    /// how far down its ball it sits (-1 top .. 1 bottom)
    ny: f32,
    /// its tone on the 5-tone ramp: 0 the dark crease .. 4 the highlight
    tone: u8,
}

/// One front leaf ball: its centre and radius, its visible pixels (for the wind wave), how
/// many it shows (it ripens by area), and the spots where its arc of fruit hangs.
struct Ball {
    x: f32,
    y: f32,
    r: f32,
    px: Vec<P>,
    fruit: Vec<P>,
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

pub struct Geo {
    /// (gy, h, ax, low, the fitted scales in thousandths or 0, the flat ground's end, density)
    key: (i32, i32, i32, bool, [i32; 3], i32, i32),
    gy: i32,
    pub small: bool,
    /// a short garden: no room above the sprouts, so the crown keeps only its head and low pads
    pub short: bool,
    kx: f32,
    /// the crown's art pixel (the scene density): the leaf texture and the fruit are drawn in
    /// blocks this size
    bk: i32,
    ky: f32,
    oy: f32,
    pts: Vec<(f32, f32, f32)>,
    crown: HashMap<P, CrownPx>,
    rim: Vec<P>,
    big_spots: Vec<P>,
    trunk: Vec<(P, f32, f32, i32)>,
    /// per limb: its path, and its pixels (x, y, row within the limb, limb width)
    limbs: Vec<LimbGeo>,
    net: Vec<NetPx>,
    net_grid: Grid,
    /// the crown for painting, and a membership grid
    cpx: Vec<(P, CrownPx)>,
    cgrid: Grid,
    /// the front leaf balls, lowest first (the order they ripen in), and which ball draws each
    /// crown pixel (`owner`: ball index + 1 over the crown's box, 0 for none or the back layer)
    balls: Vec<Ball>,
    owner: Vec<u16>,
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
    /// the knoll the trunk stands on: its height and its left and right spread
    knoll: (f32, f32, f32),
}

impl Geo {
    /// The ground's surface at x: flat, rising into the knoll under the trunk.
    pub fn surf(&self, x: f32) -> f32 {
        let (a, sl, sr) = self.knoll;
        let s = if x < self.tx { sl } else { sr };
        self.gy as f32 - a * (-((x - self.tx) / s).powi(2)).exp()
    }
    /// Which front ball draws (x, y): its index + 1, or 0.
    fn owner_at(&self, x: i32, y: i32) -> u16 {
        let g = &self.cgrid;
        let (dx, dy) = (x - g.x0, y - g.y0);
        if dx >= 0 && dy >= 0 && dx < g.w && dy < g.h { self.owner[(dy * g.w + dx) as usize] } else { 0 }
    }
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
    fn build(gy: i32, h: i32, ax: i32, low: bool, fit: Option<Fit>, clear: Option<i32>, k: i32) -> Geo {
        let kd = k.max(1) as f32;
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
        // ---- the knoll: the trunk stands on the meadow's highest point. Its left flank ends
        // before `clear` (the beds stay flat); a cramped flank makes it lower, never steeper.
        let tx = fx(TRUNK_PTS[0].0);
        let cw = (fx(172.0) - fx(108.0)).max(8.0);
        let mut ka = (2.0 * kd).max((gy - 3) as f32 * 0.05);
        let sr = cw * 0.42;
        let mut sl = sr;
        if let Some(cx) = clear {
            let room = (tx - cx as f32).max(1.0);
            loop {
                sl = sr.min(room / (2.0 * ka).max(1.01).ln().sqrt());
                if sl >= 1.6 * ka || ka <= 1.0 {
                    break;
                }
                ka -= 0.5;
            }
        }
        let foot = (gy as f32 - ka).round() as i32;
        // ---- trunk
        let pts: Vec<(f32, f32, f32)> =
            TRUNK_PTS.iter().map(|&(x, y, w)| (fx(x), if y < 44.0 { fy(y).min(foot as f32 - 1.0) } else { foot as f32 }, w * kx)).collect();
        let mut g = Geo {
            key: (gy, h, ax, low, fit_key(fit), clear.unwrap_or(-1), k),
            gy,
            small,
            short,
            kx,
            bk: 1,
            ky,
            oy,
            pts,
            crown: HashMap::new(),
            rim: vec![],
            big_spots: vec![],
            trunk: vec![],
            limbs: vec![],
            net: vec![],
            net_grid: Grid::default(),
            cpx: vec![],
            cgrid: Grid::default(),
            balls: vec![],
            owner: vec![],
            chains: vec![],
            maxd: 1.0,
            xyl: vec![],
            phl: vec![],
            branches: [vec![], vec![], vec![]],
            kh: (0, 0),
            tx,
            x0: 0.0,
            x1: 0.0,
            bottom: HashMap::new(),
            knoll: (ka, sl, sr),
        };
        let ytop = g.pts[4].1.round() as i32;
        let flare = (3.0 + 3.0 * s).round() as i32;
        let fl_k = 1.2 + 0.7 * s;
        for y in ytop..foot {
            let (mut xc, mut w) = g.at(y as f32);
            xc += (y as f32 * 0.5).sin() * 0.35;
            let up = foot - y;
            if up <= flare {
                w += (flare - up + 1) as f32 * fl_k;
            }
            let (xa, xb) = ((xc - w / 2.0).round() as i32, (xc + w / 2.0).round() as i32);
            for x in xa..=xb {
                let p = (x - xa) as f32 / (xb - xa).max(1) as f32;
                g.trunk.push(((x, y), p, xc, up));
                if y == foot - 1 {
                    // the flared foot reaches down the knoll's flanks to the grass
                    for yy in foot..g.surf(x as f32).round() as i32 {
                        g.trunk.push(((x, yy), p, xc, 0));
                    }
                }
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
        // ---- crown: a few leaf balls filling the pads, each shaded like a small sphere (lit at
        // the top left, a dark crease at the bottom right), over a cooler back layer
        let lo = if fit.is_some() {
            1.5
        } else if small {
            2.6
        } else {
            3.5
        };
        let r = (cw / 10.0).clamp(lo * kd, 11.0 * kd);
        g.bk = k.max(1);
        let pads: Vec<(f32, f32, f32, f32)> = PADS
            .iter()
            .enumerate()
            .filter(|(i, _)| !short || *i == 0 || *i == 3)
            .map(|(_, &(cx, cy, rx, ry))| (fx(cx), fy(cy), (rx * kx - 1.45 * r).max(0.5), (ry * ky - 1.3 * r).max(0.5)))
            .collect();
        let (stx, sty) = (r * 1.22, r * 0.95);
        let seed = 11.0;
        // each pad is filled row by row (rows spread over its own height, staggered, balls
        // spread across each row's width), with a little jitter; balls the next pad already
        // placed close by are left out
        let mut cents: Vec<(f32, f32, f32)> = vec![];
        for (pi, &(cx, cy, rx, ry)) in pads.iter().enumerate() {
            let rows = ((2.0 * ry / sty).round() as i32 + 1).max(1);
            for row in 0..rows {
                let v = if rows == 1 { 0.0 } else { -1.0 + 2.0 * row as f32 / (rows - 1) as f32 };
                let y = cy + v * ry;
                let half = rx * (1.0 - v * v * 0.6).max(0.0).sqrt();
                let cols = ((2.0 * half / stx).round() as i32 + 1).max(1);
                for col in 0..cols {
                    let u = if cols == 1 { 0.0 } else { -1.0 + 2.0 * col as f32 / (cols - 1) as f32 };
                    let x = cx + u * half + if row % 2 == 1 && cols > 1 { stx * 0.25 } else { 0.0 };
                    let (jx, jy) = ((hs(x + seed, y + pi as f32) - 0.5) * r * 0.4, (hs(y + seed, x) - 0.5) * r * 0.3);
                    let (bx, by) = (x + jx, y + jy);
                    if cents.iter().all(|c| (c.0 - bx).hypot((c.1 - by) * 1.2) > stx * 0.62) {
                        cents.push((bx, by, r * (0.82 + 0.3 * hs(bx, by + seed))));
                    }
                }
            }
        }
        cents.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
        if low {
            // low disk: the crown thins. About a third of the upper balls (the free ones: fruit
            // fills from the bottom) fall away and the bare limbs show
            let n = cents.len();
            let keep: Vec<(f32, f32, f32)> =
                cents.iter().enumerate().filter(|(i, _)| hs(*i as f32, 5.5) >= 0.35 || *i as f32 >= n as f32 * 0.75).map(|c| *c.1).collect();
            if keep.len() >= 3 {
                cents = keep;
            }
        }
        let mut crown: HashMap<P, CrownPx> = HashMap::new();
        let bk = g.bk;
        let ball = |crown: &mut HashMap<P, CrownPx>, cx: f32, cy: f32, rr: f32, layer: u8, bi: u16, sd: f32, tex: f32| {
            for y in (cy - rr - 2.0) as i32..=(cy + rr + 2.0) as i32 {
                for x in (cx - rr - 2.0) as i32..=(cx + rr + 2.0) as i32 {
                    let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                    let a = dy.atan2(dx);
                    let re = rr * (1.0 + 0.11 * (5.0 * a + sd).sin() + 0.05 * (9.0 * a + sd * 1.7).sin());
                    let d = dx.hypot(dy);
                    if d > re {
                        continue;
                    }
                    let q = (dx * -0.55 + dy * -0.83) / re;
                    let mut tone: u8 = if q < -0.5 || (d / re > 0.88 && dy > 0.0) {
                        0
                    } else if q < -0.05 {
                        1
                    } else if q < 0.45 {
                        2
                    } else if q < 0.75 || hs(x.div_euclid(bk) as f32, y.div_euclid(bk) as f32 * 1.3) < 0.45 {
                        3
                    } else {
                        4
                    };
                    if tone > 0 && q > -0.4 && hs(x.div_euclid(bk) as f32 * 1.1, y.div_euclid(bk) as f32) < tex {
                        tone -= 1; // leaf gaps: a shade darker, never in the crease
                    }
                    crown.insert((x, y), CrownPx { layer, ball: bi, ny: dy / re, tone });
                }
            }
        };
        for (i, &(cx, cy, rr)) in cents.iter().enumerate() {
            if hs(i as f32, 2.0) < 0.6 {
                ball(&mut crown, cx + rr * 0.35, cy - rr * 0.3, rr * 0.95, 0, 0, seed + i as f32, 0.05);
            }
        }
        for (i, &(cx, cy, rr)) in cents.iter().enumerate() {
            ball(&mut crown, cx, cy, rr, 1, i as u16, seed + i as f32 * 1.37, 0.09);
        }
        let mut keys: Vec<P> = crown.keys().copied().collect();
        keys.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        g.cgrid = Grid::of(&keys);
        g.owner = vec![0; g.cgrid.v.len()];
        g.balls = cents
            .iter()
            .map(|&(cx, cy, rr)| {
                let n = ((rr / (2.6 * bk as f32)) as usize).max(2);
                let fruit = (0..n)
                    .map(|i| {
                        let a = (40.0 + 100.0 * (i as f32 + 0.5) / n as f32).to_radians();
                        ((cx + a.cos() * rr * 0.78).round() as i32, (cy + a.sin() * rr * 0.62).round() as i32)
                    })
                    .collect();
                Ball { x: cx, y: cy, r: rr, px: vec![], fruit }
            })
            .collect();
        for k in &keys {
            let c = crown[k];
            if c.layer == 1 {
                let gi = ((k.1 - g.cgrid.y0) * g.cgrid.w + k.0 - g.cgrid.x0) as usize;
                g.owner[gi] = c.ball + 1;
                g.balls[c.ball as usize].px.push(*k);
            }
        }
        g.crown = crown;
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
        // the gaps between leaf balls count as crown too (what flies behind it doesn't flicker
        // through them): a column gets the lower of the nearest undersides either side
        let raw = g.bottom.clone();
        if let (Some(&xa), Some(&xb)) = (raw.keys().min(), raw.keys().max()) {
            let reach = (r * 1.5).ceil() as i32;
            for x in xa..=xb {
                let l = (1..=reach).find_map(|d| raw.get(&(x - d)).copied());
                let rr = (1..=reach).find_map(|d| raw.get(&(x + d)).copied());
                if let (Some(l), Some(rr)) = (l, rr) {
                    let b = g.bottom.entry(x).or_insert(l.min(rr));
                    *b = (*b).max(l.min(rr));
                }
            }
        }
        g.cpx = keys.iter().map(|k| (*k, g.crown[k])).collect();
        g.x0 = keys.iter().map(|k| k.0).min().unwrap_or(0) as f32;
        g.x1 = keys.iter().map(|k| k.0).max().unwrap_or(0) as f32;
        // ---- roots: they fan out from the trunk's foot through the knoll's soil; deep soil
        // (tall gardens) lets them dive
        let soil = (h - gy) as f32;
        let deep = soil >= 20.0 * kd;
        let depth = (soil + ka - 3.0 * kd).max(2.0);
        let spread = cw * 0.45;
        let nr = if deep { 8 } else { 6 };
        let ff = foot as f32;
        let mut roots: Vec<(Vec<(f32, f32)>, u8)> = vec![];
        for i in 0..nr {
            let fi = i as f32;
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let kk = (i / 2 + 1) as f32 / (nr as f32 / 2.0 + 0.5);
            let l = spread * (0.45 + 0.55 * kk) * (0.85 + 0.3 * hs(fi, 3.0)) * if side < 0.0 { 2.2 } else { 0.8 };
            let dmax = if deep { depth * (0.4 + 0.6 * hs(fi * 3.0, 3.0)) } else { depth * (0.35 + 0.65 * (1.0 - kk)) };
            let q: Vec<(f32, f32)> = (0..=8)
                .map(|st| {
                    let t = st as f32 / 8.0;
                    let (x, y) = if deep && i < 2 {
                        (tx + side * (1.0 + l * 0.25 * t) + (t * 5.0 + fi).sin() * 1.2, ff + 1.0 + depth * 0.95 * t)
                    } else {
                        (tx + side * (2.0 + l * t), ff + 1.0 + dmax * t.powf(if deep { 0.55 } else { 0.7 }) + (t * 6.0 + fi).sin() * 0.8)
                    };
                    let x = x.min(fx(175.0)); // (the right ones end at the scene's edge)
                    (x, y.max(g.surf(x) + 1.0).min((h - 2) as f32))
                })
                .collect();
            roots.push((q, 2));
        }
        // side roots off the long left ones
        for i in [0usize, 2] {
            let (q0, side) = (roots[i].0.clone(), -1.0);
            for (j, f) in [3usize, 6].iter().enumerate() {
                let (x, y) = q0[*f];
                let l = spread * 0.25 * (1.0 + j as f32 * 0.3);
                let q: Vec<(f32, f32)> =
                    (0..=4).map(|st| (x + side * l * st as f32 / 4.0, (y + depth * 0.22 * (st as f32 / 4.0).powf(0.8)).min((h - 2) as f32))).collect();
                roots.push((q, 1));
            }
        }
        let mut net: HashMap<P, (f32, u8)> = HashMap::new();
        let mut net_order: Vec<P> = vec![];
        for (ri, (q, w)) in roots.iter().enumerate() {
            let k0 = (q[0].0.round() as i32, q[0].1.round() as i32);
            let d0 = net.get(&k0).map(|v| v.0).unwrap_or(0.0);
            let (mut d, mut prev, mut chain) = (d0, q[0], vec![]);
            for (x, y) in line_px(q) {
                d += (x - prev.0).hypot(y - prev.1);
                prev = (x, y);
                let y = y + 0.75 * (x * 0.62 + ri as f32 * 1.9).sin() * ((d - d0) / 6.0).min(1.0);
                let ww = if *w == 1 || d > 10.0 * kx { 1 } else { 2 };
                let kk = (x.round() as i32, y.round() as i32);
                let below = |p: P| (p.1 as f32) > g.surf(p.0 as f32) && p.1 < h;
                if below(kk) && chain.last().map(|c: &(i32, i32, f32)| (c.0, c.1) != kk).unwrap_or(true) {
                    chain.push((kk.0, kk.1, d));
                }
                for oy2 in 0..ww {
                    let q = (kk.0, kk.1 + oy2);
                    if below(q) && !net.contains_key(&q) {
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
        for y in (ytop..foot).rev() {
            let (mut xc, _) = g.at(y as f32);
            xc += (y as f32 * 0.5).sin() * 0.35;
            g.xyl.push(((xc - 1.0).round() as i32, y));
            g.phl.push((if small { (xc - 1.0).round() as i32 } else { (xc + 1.0).round() as i32 }, y));
        }
        g.branches = [ipath(&g.limbs[0].0), ipath(&g.limbs[2].0), ipath(&g.limbs[1].0)];
        let yk = fy(27.0).min(foot as f32 - 4.0);
        g.kh = ((g.at(yk).0).round() as i32 + if small { 1 } else { 2 }, yk.round() as i32);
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
    /// winter: snow on the leaf balls' top edges (the season never changes the crown's colours)
    pub snow: bool,
    /// the crown's wind wave runs (not in calm mode)
    pub wave: bool,
}

impl In<'_> {
    /// Calm mode (no ambient motion): values snap on the tick, nothing crossfades.
    fn wave_off(&self) -> bool {
        !self.wave
    }
}

/// Pixels the static paint hands to the per-frame overlay.
#[derive(Default)]
struct Stash {
    grooves: Vec<P>,
    flick: Vec<(P, Rgb)>,
    sm: Vec<P>,
    /// the ripe fruit (top-left pixel each), and per front ball the pixels of its own fruit
    fruit: Vec<P>,
    bfruit: Vec<Vec<P>>,
    /// pixels the wind wave leaves alone (blossoms, other balls' fruit, snow)
    deco: HashSet<P>,
}

/// A cached static layer: (pixel index, colour, the background under it), sorted by pixel.
type Layer = Vec<(usize, Rgb, Rgb)>;

/// A fitted tree's (width, crown height, trunk height) scales.
type Fit = (f32, f32, f32);
fn fit_key(f: Option<Fit>) -> [i32; 3] {
    f.map(|(a, b, c)| [a, b, c].map(|v| (v * 1000.0).round() as i32)).unwrap_or([0; 3])
}

#[derive(Default)]
pub struct Tree {
    pub geo: Option<Geo>,
    /// the ground stays flat left of this x (the beds; the knoll rises right of it)
    pub clear: Option<i32>,
    /// scene density (`Canvas::density`)
    pub density: i32,
    /// a whole tree fitted to its canvas (`Tree::fit`), not the garden's sizing
    fit: Option<Fit>,
    key: Vec<i32>,
    /// the cached static layer: (pixel index, colour, the background under it)
    layer: Layer,
    /// motion: a repainted layer crossfades in from the one before it (new fruit, the crown
    /// thinning on low disk, the light changing): (start, seconds, the old layer)
    fade: Option<(f64, f64, Layer)>,
    /// the canvas size and the low state the layer was painted for
    layer_for: (i32, i32, bool),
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
        let k = self.density.max(1);
        let clear = if self.fit.is_some() { None } else { self.clear };
        if self.geo.as_ref().map(|g| g.key != (gy, h, ax, low, fk, clear.unwrap_or(-1), k)).unwrap_or(true) {
            self.geo = Some(Geo::build(gy, h, ax, low, self.fit, clear, k));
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
    /// The ground's surface at x (the knoll rises under the trunk; flat elsewhere).
    pub fn surf(&self, x: f32) -> f32 {
        self.geo.as_ref().map(|g| g.surf(x)).unwrap_or(0.0)
    }
    /// The trunk's x.
    pub fn trunk_x(&self) -> f32 {
        self.geo.as_ref().map(|g| g.tx).unwrap_or(0.0)
    }
    /// A key for what the ground under the tree depends on (the knoll's shape).
    pub fn ground_key(&self) -> [u32; 4] {
        self.geo.as_ref().map(|g| [g.tx.to_bits(), g.knoll.0.to_bits(), g.knoll.1.to_bits(), g.knoll.2.to_bits()]).unwrap_or([0; 4])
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
    /// Is (x, y) behind the crown? The crown counts as solid down to its underside (what flies
    /// behind it doesn't flicker through the gaps between its leaves).
    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.geo.as_ref().is_some_and(|g| g.bottom.get(&x).is_some_and(|&b| y <= b))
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
                i.snow as i32,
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
                let old = std::mem::take(&mut self.layer);
                let bw = (bx1 - bx0) as usize;
                for y in 0..cv.h {
                    for x in bx0..bx1 {
                        let k = (y * cv.w + x) as usize;
                        let bg = snap[y as usize * bw + (x - bx0) as usize];
                        if cv.px[k] != bg {
                            self.layer.push((k, cv.px[k], bg));
                        }
                    }
                }
                // (a new size starts fresh; the same size crossfades from what was shown)
                if !old.is_empty() && (self.layer_for.0, self.layer_for.1) == (cv.w, cv.h) && !i.wave_off() {
                    let dur = if self.layer_for.2 != low { 1.5 } else { 0.8 };
                    self.fade = Some((i.t, dur, old));
                } else {
                    self.fade = None;
                }
                self.layer_for = (cv.w, cv.h, low);
                self.key = key;
            } else {
                for &(k, c, _) in &self.layer {
                    if k < cv.px.len() {
                        cv.px[k] = c;
                    }
                }
            }
            if let Some((t0, dur, old)) = &self.fade {
                let u = smooth(0.0, 1.0, ((i.t - t0) / dur) as f32);
                if u >= 1.0 || i.t < *t0 {
                    self.fade = None;
                } else {
                    // both layers are sorted by pixel: walk them together
                    let (new, n) = (&self.layer, cv.px.len());
                    let (mut a, mut b) = (0, 0);
                    while a < old.len() || b < new.len() {
                        let ka = old.get(a).map(|e| e.0).unwrap_or(usize::MAX);
                        let kb = new.get(b).map(|e| e.0).unwrap_or(usize::MAX);
                        if ka == kb {
                            if ka < n {
                                cv.px[ka] = mix(old[a].1, new[b].1, u);
                            }
                            a += 1;
                            b += 1;
                        } else if ka < kb {
                            if ka < n {
                                cv.px[ka] = mix(old[a].1, cv.px[ka], u); // it was tree, now it is what lies behind
                            }
                            a += 1;
                        } else {
                            if kb < n {
                                cv.px[kb] = mix(new[b].2, new[b].1, u); // it was what lay behind
                            }
                            b += 1;
                        }
                    }
                }
            }
        }
        paint_dynamic(cv, &g, i, &self.stash, &mut self.paths);
        paint_rim_bees(cv, &g, i, &self.stash, &mut self.paths.bees);
        self.geo = Some(g);
    }
}

/// The leaf ramps: (front balls, back layer).
fn pals(md: Mood, low: bool) -> ([Rgb; 5], [Rgb; 5]) {
    if md.hot {
        (CHAR, CHAR.map(|c| mix(c, BLACK, 0.35)))
    } else if low {
        (autumn(), DRY.map(|c| mix(c, hex(0x1a1410), 0.4)))
    } else {
        (LUSH, BACK)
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
        // the crown's shade on the grass
        for x in (g.x0.round() as i32 + 4)..(i.ax + 1) {
            if hs(x as f32, 3.3) > 0.3 {
                let y = g.surf(x as f32).round();
                cv.pa(x as f32, y, BLACK, if night { 0.1 } else { 0.18 });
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
    let lift = if night { 1 } else { 0 };
    for n in g.net.iter().filter(|n| n.d <= reach) {
        for &(ox, oy, av) in &kern {
            let (qx, qy) = (n.p.0 + ox, n.p.1 + oy);
            if qy >= g.surf(qx as f32).round() as i32 - lift {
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
            cv.pa(qx as f32, qy as f32, sapc, av * if qy < g.surf(qx as f32).round() as i32 + 1 { 0.6 } else { 1.0 });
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
        let mut c = lit(pal[lv as usize], md, (up as f32 / 30.0).min(1.0));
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
    let (free_pal, back_pal) = pals(md, low);
    let gust = a(Kind::Wyrm);
    for &((x, y), cp) in &g.cpx {
        let lv = cp.tone as usize;
        let mut c = if cp.layer == 0 { back_pal[lv] } else { free_pal[lv] };
        if hot && cp.layer == 1 && (lv >= 3 || hs(x as f32 * 0.9, y as f32 * 1.7) < 0.08) {
            // charred leaves with embers glowing in them (they flicker)
            st.flick.push(((x, y), EMBER[(lv + 1).min(4)]));
        }
        if gust.is_some() && cp.layer == 1 && cp.ny < -0.3 && (x + y).rem_euclid(3) == 0 {
            // the wyrm's passing breath stirs the top (eased in and out, never switched)
            c = mix(c, free_pal[(lv + 1).min(4)], smooth(0.2, 0.8, window(gust, 0.05, 0.25)));
        }
        if !hot {
            c = lit(c, md, 0.0);
            if dusk && !g.cgrid.has(x - 1, y) {
                c = mix(c, hex(0xF0997B), 0.35);
            }
            if night && !g.cgrid.has(x, y - 1) {
                c = mix(c, PRO, 0.28);
            }
        }
        px(cv, x, y, c);
    }
    // winter: snow on the leaf balls' top edges only (the fruit below stays readable)
    if i.snow && !hot {
        for &((x, y), _) in &g.cpx {
            if !g.cgrid.has(x, y - 1) {
                px(cv, x, y, lit(hex(0xf4f8ff), md, 0.0));
                st.deco.insert((x, y));
                if hs(x as f32, 4.0) < 0.5 && g.cgrid.has(x, y + 1) {
                    px(cv, x, y + 1, lit(hex(0xdfe8f4), md, 0.0));
                    st.deco.insert((x, y + 1));
                }
            }
        }
    }
    // fruit: the balls ripen from the bottom up by the area they show, until `used` of the
    // crown is covered; a ripe ball carries an arc of fruit along its underside in its
    // category's colour, and the last one only part of its arc
    let area: Vec<f32> = g.balls.iter().map(|b| b.px.len() as f32).collect();
    let total: f32 = area.iter().sum::<f32>().max(1.0);
    let mut order: Vec<usize> = (0..g.balls.len()).collect();
    order.sort_by(|&a, &b| g.balls[b].y.total_cmp(&g.balls[a].y).then(g.balls[a].x.total_cmp(&g.balls[b].x)));
    let cat_used: f32 = i.d.cats.iter().sum();
    let mut bounds = vec![];
    let mut acc = 0.0;
    for (k, c) in i.d.cats.iter().enumerate() {
        acc += c / cat_used.max(1e-6);
        bounds.push((acc, k));
    }
    let target = used.clamp(0.0, 1.0) * total;
    st.bfruit = vec![vec![]; g.balls.len()];
    let mut acc = 0.0;
    for &bi in &order {
        if acc >= target || area[bi] <= 0.0 {
            if acc >= target {
                break;
            }
            continue;
        }
        let b = &g.balls[bi];
        let fill = ((target - acc) / area[bi]).clamp(0.0, 1.0);
        let mid = (acc + area[bi].min(target - acc) / 2.0) / target.max(1e-6);
        acc += area[bi];
        let ci = bounds.iter().find(|bd| mid <= bd.0 + 1e-6).map(|bd| bd.1).unwrap_or(5);
        let n = b.fruit.len();
        let k = if fill > 0.05 { ((n as f32 * fill).round() as usize).max(1) } else { 0 };
        let base = fruit_tint(CATS[ci]);
        for &(fx, fy) in b.fruit.iter().take(k) {
            let cells: &[(i32, i32, f32)] = if fr2 { &[(0, 0, 0.4), (1, 0, 0.0), (0, 1, 0.0), (1, 1, -0.28)] } else { &[(0, 0, 0.0)] };
            let stem = if hot { hex(0x2a1a14) } else { lit(hex(0x3a4a22), md, 0.0) };
            // (drawn in blocks of the crown's art pixel)
            let bk = g.bk;
            let block = |cv: &mut Canvas, bx: i32, by: i32, c: Rgb, st: &mut Stash| {
                for yy in 0..bk {
                    for xx in 0..bk {
                        px(cv, bx + xx, by + yy, c);
                        st.bfruit[bi].push((bx + xx, by + yy));
                    }
                }
            };
            block(cv, fx, fy - bk, stem, st);
            for &(ox, oy, sh) in cells {
                let c = if sh > 0.0 { mix(base, WHITE, sh) } else { mix(base, BLACK, -sh) };
                let c = if hot {
                    mix(mix(c, BLACK, 0.45), RED, 0.18)
                } else if night {
                    mix(mix(c, hex(0xFFE2A8), 0.22), NIGHT, 0.16)
                } else {
                    lit(c, md, 0.0)
                };
                block(cv, fx + ox * bk, fy + oy * bk, c, st);
            }
            if night && !hot {
                // a faint glow after dark, so the disk still reads
                for (ox, oy) in [(-1, 0), (2, 0), (0, -1), (1, 2), (-1, 1), (2, 1)] {
                    for yy in 0..bk {
                        for xx in 0..bk {
                            let q = (fx + ox * bk + xx, fy + oy * bk + yy);
                            if !st.bfruit[bi].contains(&q) {
                                cv.pa(q.0 as f32, q.1 as f32, mix(base, hex(0xFFE2A8), 0.4), 0.16);
                            }
                        }
                    }
                }
            }
            st.fruit.push((fx, fy));
        }
    }
    for f in &st.bfruit {
        st.deco.extend(f.iter().copied());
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
        // fallen leaves lie on the grass under the thinned crown
        let au = autumn();
        let n = ((g.x1 - g.x0) / 3.0).max(8.0) as i32;
        for k in 0..n {
            let x = (g.x0 + 2.0 + hs(k as f32, 7.0) * (g.x1 - g.x0 - 4.0)).round();
            if (x - g.tx).abs() < 7.0 * g.kx {
                continue;
            }
            let c = if k % 5 != 0 { au[2 + (k % 3) as usize] } else { fruit_tint(CATS[(k % 6) as usize]) };
            let y = g.surf(x).round() - if hs(k as f32, 2.0) < 0.3 { 1.0 } else { 0.0 };
            cv.p(x, y, if hot { mix(c, BLACK, 0.5) } else { lit(c, md, 0.0) });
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
    // (the wind wave leaves the blossoms where they are)
    let mut box_at = |x: i32, y: i32| {
        for yy in y - 3..=y + 1 {
            for xx in x - 2..=x + 2 {
                st.deco.insert((xx, yy));
            }
        }
    };
    for k in 0..smalls.min(10) {
        let (x, y) = sm[(k * sm.len() / 10).min(sm.len() - 1)];
        box_at(x, y);
    }
    for spot in spots.iter().take(nbig) {
        box_at(spot.0, spot.1);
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
        // (each path is joined end to end with short bridges, so a bead never jumps where a
        // root meets the trunk or the trunk meets a limb)
        let join = |parts: [Vec<P>; 3]| -> Vec<P> {
            let mut v: Vec<P> = vec![];
            for part in parts {
                if let (Some(&a), Some(&b)) = (v.last(), part.first())
                    && ((a.0 - b.0).abs() > 1 || (a.1 - b.1).abs() > 1)
                {
                    let mid = ipath(&[(a.0 as f32, a.1 as f32), (b.0 as f32, b.1 as f32)]);
                    v.extend(mid.into_iter().skip(1).take_while(|p| *p != b));
                }
                v.extend(part);
            }
            v
        };
        self.up = (0..8)
            .map(|k| {
                let ch = &g.chains[[0, 1, 2, 3][k % 4]];
                let roots: Vec<P> = ch.iter().filter(|c| c.2 <= reach.min(14.0)).map(|c| (c.0, c.1)).rev().collect();
                join([roots, g.xyl.clone(), g.branches[k % 3].clone()])
            })
            .collect();
        self.down = (0..8)
            .map(|k| {
                let ch = &g.chains[[1, 0, 3, 2][k % 4]];
                let br: Vec<P> = g.branches[k % 3].iter().rev().copied().collect();
                let vessel: Vec<P> = (if g.small { &g.xyl } else { &g.phl }).iter().rev().copied().collect();
                let roots: Vec<P> = ch.iter().filter(|c| c.2 <= (maxd * 0.8).min(24.0)).map(|c| (c.0, c.1)).collect();
                join([br, vessel, roots])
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
    // ================================================= CROWN: the wind wave
    // each front leaf ball steps 1 px up and right, holds, then steps back; the next column of
    // balls follows 0.15 s later, so a soft wave crosses the crown every 7 s. A ball's fruit
    // rides with it; blossoms, snow and other balls' fruit stay put, and a ball never steps
    // over one drawn in front of it.
    if i.wave && amb > 0.9 && !g.balls.is_empty() {
        const PERIOD: f64 = 7.0;
        const HOLD: f64 = 0.45;
        let col = (g.balls[0].r * 1.22).max(1.0);
        let mut moved: Vec<(P, Rgb, u16, bool)> = vec![];
        for (bi, b) in g.balls.iter().enumerate() {
            let delay = ((b.x - g.x0) / col).floor() as f64 * 0.15;
            if (t - delay).rem_euclid(PERIOD) >= HOLD {
                continue;
            }
            let own = st.bfruit.get(bi).map(|v| v.as_slice()).unwrap_or(&[]);
            moved.extend(b.px.iter().map(|&p| ((p.0 + 1, p.1 - 1), cv.get(p.0, p.1), bi as u16 + 1, false)));
            moved.extend(own.iter().map(|&p| ((p.0 + 1, p.1 - 1), cv.get(p.0, p.1), bi as u16 + 1, true)));
        }
        for (q, c, b, fruit) in moved {
            let own = |q: &P| st.bfruit.get(b as usize - 1).is_some_and(|v| v.contains(q));
            let ok = if fruit {
                !st.deco.contains(&q) || own(&q)
            } else {
                let o = g.owner_at(q.0, q.1);
                (o == 0 || o <= b) && (!st.deco.contains(&q) || own(&q))
            };
            if ok {
                px(cv, q.0, q.1, c);
            }
        }
    }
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
            let sy = g.surf(x as f32).round() as i32;
            let zz = if j % 2 == 1 { [0, 1, 1, 0] } else { [0, -1, -1, 0] };
            for (k, z) in zz.iter().enumerate().take(2 + j % 3) {
                px(cv, x + z, sy + k as i32, hex(0x140d08));
                if night || hot {
                    cv.pa((x + z + 1) as f32, (sy + k as i32) as f32, sapc, 0.25);
                }
            }
            let base = cv.get(x + 2, sy + 1);
            px(cv, x + 1, sy - 1, mix(base, WHITE, 0.08));
            if dust > 0.0 {
                for q in 0..3 {
                    cv.pa((x + q - 1) as f32, (sy - 2 - q % 2) as f32 - dust * 2.0, mix(base, WHITE, 0.3), 0.7 * dust);
                }
            }
        }
    }
    if up.is_some() {
        // tell: an amber line flashes along the soil
        let av = window(up, 0.0, 0.2);
        for x in (g.tx - maxd).round() as i32..i.ax {
            cv.pa(x as f32, g.surf(x as f32).round(), tab[1], 0.7 * av);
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
        let mut v: Vec<(f32, P)> = st.fruit.iter().map(|s| (((s.0 - pt.0) as f32).hypot((s.1 - pt.1) as f32), *s)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().take(n).map(|v| v.1).collect()
    };
    let flow = |cv: &mut Canvas, out: bool, tv: usize, ph: f64| {
        let n = ([0.0, 1.0, 3.0, 6.0][tv] * if tv <= 1 { 1.0 } else { amb }).round() as usize;
        let sp: f64 = [0.0, 0.22, 0.42, 0.75][tv];
        for k in 0..n {
            let path = if out { up_path(k) } else { down_path(k) };
            // (at most ~11 px/s along its path: a long trunk in a tall garden never makes a
            // bead step more than a pixel a frame)
            let sp = sp.min(11.0 / path.len().max(1) as f64);
            let s = frac(ph * sp + k as f64 / n.max(1) as f64);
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
        let (fp, _) = pals(md, low);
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
            let _ = Geo::build(gy, h, w - 4, false, None, Some(w - 40), 1);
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
                        let i = In {
                            gy,
                            ax: w - 4,
                            d: &d,
                            md: Mood::default(),
                            free: 0.42,
                            low: false,
                            t: (rep * n + f) as f64 / 12.0,
                            acts,
                            duck: 0.0,
                            snow: false,
                            wave: true,
                        };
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
