//! The Sprouts garden. A port of reference/garden-scene.html (+ water-tower.html and the
//! event choreography of event-animations.html onto the 11×9 sprite).
//! All motion is a function of real elapsed time `t` (seconds); nothing is random per frame.
use super::canvas::{Canvas, jsround};
use super::choreo::{Choreo, Kind};
use super::color::*;
use super::sky;
use super::tree::{Acts, In as TreeIn, Mood, Tree, TreeData};
use std::collections::HashMap;
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum St {
    Run,
    Done,
    Stall,
    Dead,
}

#[derive(Clone, Debug)]
pub struct Sprout {
    pub key: String,
    pub x: i32,
    pub i: f32, // per-sprout phase offset (stable)
    pub st: St,
    pub frac: f32,
    pub lbfgs: bool,
    /// v2 vital signs: the run's loss health
    pub health: crate::progress::Health,
}

#[derive(Clone, Debug, Default)]
pub struct Bed {
    pub name: String,
    pub x0: i32,
    pub x1: i32,
    pub sprouts: Vec<Sprout>,
    pub bees_fly: u32,
    pub bees_rest: u32,
    pub idle: bool,
    pub hidden: usize,
    /// > 0: a raised terrace behind the front row (scene pixels above the ground line)
    pub lift: i32,
    /// v2: this project's agent sessions that wait for the user or finished their turn
    pub calls: Vec<super::bees::Call>,
}

pub struct SceneIn<'a> {
    pub t: f64,
    pub hour: f64,
    pub heat: f32,
    pub change_t: f64,
    pub mem: f32,      // eased 0..2
    pub disk: f32,     // eased free fraction
    pub disk_low: f32, // eased 0..1 (water amber)
    pub cpu: f32,      // eased 0..1
    pub beds: &'a [Bed],
    pub weeds: [f32; 3],
    pub right_x: i32,
    pub compact: bool,
    pub fade: f32, // startup sky fade-in 0..1
}

const BODYMAP: [&str; 10] =
    ["...bbbbb...", ".bwwbbbbbb.", ".bwbbbbbbb.", "bbbbbbbbbbb", "bbbbbbbbbbb", "bbbbbbbbbbb", "bbbbbbbbbbb", ".bbbbbbbbb.", "..sssssss..", "..f.....f.."];
fn is_b(x: i32, y: i32) -> bool {
    (0..9).contains(&y) && (0..11).contains(&x) && BODYMAP[y as usize].as_bytes()[x as usize] != b'.'
}
const HOF: [i32; 6] = [0, 2, 3, 5, 6, 6];

fn hs(a: f32, b: f32) -> f32 {
    let x = ((a as f64) * 12.9898 + (b as f64) * 78.233).sin() * 43758.5453;
    (x - x.floor()) as f32
}
fn s(x: f64) -> f32 {
    x.sin() as f32
}
/// Slow, color-only background pulses step at 4 Hz: visually identical, far fewer changed cells.
fn tb(t: f64) -> f64 {
    (t * 4.0).floor() / 4.0
}
fn frac(x: f64) -> f32 {
    (x - x.floor()) as f32
}
fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}
fn eio(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

#[derive(Clone, Copy, Debug)]
enum PKind {
    Dust(f32, f32), // dir k, mult m
    Sparkle(f32),
    Petal(f32),
    Leaf,
}
#[derive(Clone, Copy, Debug)]
struct Particle {
    t0: f64,
    dur: f32,
    x: f32,
    y: f32,
    kind: PKind,
}

#[derive(Default, Clone, Debug)]
struct Anim {
    plant: Option<f64>,
    hop: Option<f64>,
    phase: Option<f64>,
    finish: Option<(f64, f32)>,
    wilt: Option<f64>,
    popin: Option<f64>,
    imp: Option<f64>,
}

struct Butterfly {
    t0: f64,
    key: String,
    sx: f32,
    sy: f32,
    /// motion: its sprout left: when, and from where it flies off
    left: Option<(f64, f32, f32)>,
}

pub struct Garden {
    m_key: String,
    m1: Vec<Option<Rgb>>,
    m2: Vec<Option<Rgb>>,
    hell: Canvas,
    /// cached static backdrops (exact: rebuilt whenever any input of the cached pixels changes)
    bg: Backdrops,
    anims: HashMap<String, Anim>,
    parts: Vec<Particle>,
    attn: Option<(f32, f64)>,
    bfly: Option<Butterfly>,
    pub batch_note: Option<(String, f64)>, // text, t0 (fades in)
    // per-frame derived
    sunx: f32,
    suny: f32,
    sky_bot: Rgb,
    phase: &'static str,
    w: i32,
    gy: i32,
    pub last_bed_x: HashMap<String, i32>,
    /// the Guardian Tree (landmark), what it shows, and the choreographer for its events
    pub tree: Tree,
    closeup: Tree,
    pub tree_data: TreeData,
    /// v2 trails: working bees' flights and the silk threads
    pub trails: super::trails::Trails,
    pub choreo: Choreo,
    /// calm mode: no ambient bob on the dock
    pub calm: bool,
    /// a 30-fps event started: the app keeps burst frames on until this time
    pub burst_req: f64,
    /// where the floating thermometer is this frame (scene px, the tube's centre)
    pub dock_x: f32,
    /// scene px per cell column, and the hot blend (for the HUD's placement)
    cell_w: i32,
    hh: f32,
    /// where the thermometer floats (see `Dock`)
    dock: Dock,
    /// v2 vital signs: per-sprout health looks (eased)
    vitals: super::vitals::Vitals,
    /// v2 sky clock: the runs' finish times as marks on the sun's arc (fed on the data tick)
    pub sky_clock: super::skyclock::SkyClock,
    /// the Lantern: what needs you, placed by the app on the data tick, and their fades
    pub lanterns: Vec<super::lantern::Lantern>,
    lantern_fx: super::lantern::Fx,
    /// motion: the garden's ordinary bees (enter / glide / exit)
    bees: super::motion::Life<(f32, f32, bool)>,
    /// motion: sprouts' arrivals, exits (ghosts) and glides
    sprout_motion: SproutMotion,
    /// motion: the hell eclipse's glide, and the weeds' eased heights (and when)
    eclipse: super::motion::Glide,
    weed_h: ([f32; 3], f64),
}

/// motion: sprouts that left (sinking back into the soil), sprouts that arrived without an
/// animation of their own (they pop in), and where each stands: a short re-layout glides it
/// along the soil, a long one burrows (sinks here, rises there).
#[derive(Default)]
struct SproutMotion {
    /// the sprouts on show last frame (copied only when the set changes) and its signature
    prev: Vec<(Sprout, i32)>,
    sig: u64,
    /// sprouts that left: (sprout, lift, x, since)
    ghosts: Vec<(Sprout, i32, i32, f64)>,
    /// per sprout: its glide along the soil, and a burrow (since, from x)
    pos: HashMap<u64, (super::motion::Glide, Option<(f64, f32)>)>,
    t: f64,
}

// (`DEPTH` px each, eased, played as burst frames: under a pixel a frame at 30 fps)
const SINK: f64 = 1.2;
/// how deep a sprout out of the soil is buried (px): its whole height
const DEPTH: f32 = 20.0;
/// a pop-in out of the soil (startup, a sprout with no plant animation): `DEPTH` px, eased
/// (burst frames)
const POPIN: f32 = 1.0;
const BURROW_DOWN: f64 = 0.9;
const BURROW_UP: f64 = 0.9;
/// a re-layout farther than this (px) burrows instead of gliding
const BURROW_DX: f32 = 16.0;

impl SproutMotion {
    fn update(&mut self, g: &mut Garden, beds: &[Bed], t: f64) {
        let gap = !(0.0..super::motion::GAP).contains(&(t - self.t));
        self.t = t;
        let mut h: u64 = 0xcbf29ce484222325;
        for b in beds {
            for sp in &b.sprouts {
                h = (h ^ super::motion::key(&[sp.key.as_bytes(), &b.lift.to_le_bytes()])).wrapping_mul(0x100000001b3);
            }
        }
        if gap {
            self.ghosts.clear();
        }
        if h != self.sig {
            let now: Vec<&str> = beds.iter().flat_map(|b| b.sprouts.iter().map(|s| s.key.as_str())).collect();
            if !gap {
                for (sp, lift) in &self.prev {
                    if !now.contains(&sp.key.as_str()) {
                        let x = self.pos.get(&super::motion::key(&[sp.key.as_bytes()])).and_then(|p| p.0.last()).map(|p| p.0.round() as i32).unwrap_or(sp.x);
                        self.ghosts.push((sp.clone(), *lift, x, t));
                    }
                }
                for b in beds {
                    for sp in &b.sprouts {
                        if !self.prev.iter().any(|p| p.0.key == sp.key) {
                            let a = g.anim(&sp.key);
                            // arrived with no entrance of its own (no plant: over the budget,
                            // calm, a job without progress data): it pops in
                            let entering = a.plant.is_some_and(|p| t < p + 1.7) || a.popin.is_some_and(|p| t < p + POPIN as f64);
                            if !entering {
                                a.popin = Some(t);
                            }
                            // a sprout back from sinking takes the ghost's place
                            self.ghosts.retain(|q| q.0.key != sp.key);
                        }
                    }
                }
            }
            self.prev = beds.iter().flat_map(|b| b.sprouts.iter().map(|s| (s.clone(), b.lift))).collect();
            self.pos.retain(|k, _| self.prev.iter().any(|p| super::motion::key(&[p.0.key.as_bytes()]) == *k));
            self.sig = h;
        }
        self.ghosts.retain(|q| t - q.3 < SINK);
    }
    /// Is a sprout sinking, burrowing or popping in (burst frames keep it under a pixel a frame)?
    fn moving(&self, t: f64) -> bool {
        !self.ghosts.is_empty() || self.pos.values().any(|p| p.1.is_some_and(|(b0, _)| t - b0 < BURROW_DOWN + BURROW_UP))
    }
    /// The sprouts sinking away: (sprout, lift, x, how far out of the soil).
    fn ghosts(&self, t: f64) -> impl Iterator<Item = (&Sprout, i32, i32, f32)> {
        self.ghosts.iter().map(move |(sp, lift, x, t0)| (sp, *lift, *x, 1.0 - super::motion::ease(((t - t0) / SINK) as f32)))
    }
    /// Where this sprout stands this frame, and how far out of the soil.
    fn place(&mut self, sp: &Sprout, t: f64, w: i32, gy: i32) -> (i32, f32) {
        let frame = super::motion::Frame::new(w, gy);
        let k = super::motion::key(&[sp.key.as_bytes()]);
        let mut target = (sp.x as f32, 0.0);
        let ghosts = &self.ghosts;
        let (glide, burrow) = self.pos.entry(k).or_insert_with(|| (super::motion::Glide::start_at(target, t, frame), None));
        // a sprout moving into the spot of one still sinking waits for it to be gone
        if let Some(last) = glide.last()
            && burrow.is_none()
            && (last.0 - target.0).abs() > 0.5
            && ghosts.iter().any(|g| (g.2 as f32 - target.0).abs() < 12.0 && t - g.3 < SINK)
        {
            target = glide.frame().map(last, &frame);
        }
        if burrow.is_none()
            && let Some(last) = glide.last()
            && t - glide.t() < super::motion::GAP
            && (glide.frame().map(last, &frame).0 - target.0).abs() > BURROW_DX
        {
            *burrow = Some((t, glide.frame().map(last, &frame).0));
            *glide = super::motion::Glide::start_at(target, t, frame);
        }
        if let Some((b0, from)) = *burrow {
            let u = t - b0;
            if u < BURROW_DOWN {
                return (from.round() as i32, 1.0 - super::motion::ease((u / BURROW_DOWN) as f32));
            } else if u < BURROW_DOWN + BURROW_UP {
                glide.at(target, t, frame, 0.0);
                return (sp.x, super::motion::ease(((u - BURROW_DOWN) / BURROW_UP) as f32));
            }
            *burrow = None;
        }
        let (x, _) = glide.at(target, t, frame, 0.0);
        (x.round() as i32, 1.0)
    }
}

/// Cached backdrop layers. Each is the exact result of the original drawing steps for its
/// inputs; the key holds every input bit for bit, so a cache hit gives identical pixels.
#[derive(Default)]
struct Backdrops {
    /// sky rows + far mountains + near hills (opaque layers), and what covers each pixel:
    /// 0 sky, 1 far mountains, 2 near hills (the sun, stars and clouds are drawn on top through it)
    sky_key: (Vec<u32>, String, i32),
    sky: Vec<Rgb>,
    sky_cover: Vec<u8>,
    /// the 8 soil rows
    ground_key: Vec<u32>,
    ground: Vec<Rgb>,
    /// hell sky rows + eclipse + backlit ridges + volcano; cover 1 ridge, 2 volcano
    hell_key: Vec<u32>,
    hell: Vec<Rgb>,
    hell_cover: Vec<u8>,
}

/// Measurement switch: `ROOTOP_NO_BGCACHE=1` rebuilds the cached backdrops every frame (the
/// work the scene did before they were cached), for before/after CPU comparisons.
fn bg_cache_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var("ROOTOP_NO_BGCACHE").is_ok())
}

fn bits(v: &mut Vec<u32>, c: Rgb) {
    v.extend_from_slice(&[c[0].to_bits(), c[1].to_bits(), c[2].to_bits()]);
}

/// The floating thermometer's place. It lives on the left of the sky (top-left corner) and
/// leaves only for what would sit on it: the sun or moon with its glow, the HUD pills, or
/// anything drawn after the sky (the crown in a narrow garden, tall terraces), found by
/// comparing a snapshot of the band it may use. The Seedwyrm's lane is avoided when some spot
/// allows it (short gardens have no sky to spare, so it then passes behind the glass).
/// It glides to a new spot (at most 1 px a frame, eased in and out) and comes home only once
/// home has been clear by a wider margin for a while, so it never flips back and forth.
#[derive(Default)]
struct Dock {
    /// the layout the place was chosen for: a new one places it at once
    key: (i32, i32, bool),
    /// where it is (glides) and where it is going (scene px, top of the tube)
    pos: (f32, f32),
    to: (f32, f32),
    v: f32,
    /// since when a nearer spot has been clear by the wide margin
    since: Option<f64>,
    /// which way the sun (or moon) last moved: a spot in its path needs more room
    sun_last: Option<f32>,
    sun_dir: f32,
    /// the probed band: rows y0..y1, columns 0..x1, as drawn right after the sky
    band: (i32, i32, i32),
    probe: Vec<Rgb>,
    /// per column of the band: covered by something drawn after the sky
    cover: Vec<bool>,
}

/// What a spot must keep clear of, for one frame.
struct DockAvoid {
    small: bool,
    sun: (f32, f32, f32),
    pills: (f32, f32, f32, f32),
    lane: Option<sky::Lane>,
}

impl Dock {
    const SETTLE: f64 = 2.0;
    /// the box the thermometer (outline, bulb, bob, beads) can cover, tube top at (x, y)
    fn bbox(x: f32, y: f32, small: bool) -> (f32, f32, f32, f32) {
        if small { (x - 3.0, y - 2.0, x + 3.0, y + 11.0) } else { (x - 5.0, y - 2.0, x + 5.0, y + 16.0) }
    }
    fn snapshot(&mut self, cv: &Canvas, y0: i32, y1: i32, x1: i32) {
        self.band = (y0.max(0), y1.min(cv.h - 1), x1.min(cv.w - 1));
        let (y0, y1, x1) = self.band;
        self.probe.clear();
        for y in y0..=y1 {
            for x in 0..=x1 {
                self.probe.push(cv.get(x, y));
            }
        }
    }
    fn compare(&mut self, cv: &Canvas) {
        let (y0, y1, x1) = self.band;
        self.cover.clear();
        self.cover.resize((x1 + 1).max(0) as usize, false);
        let mut i = 0;
        for y in y0..=y1 {
            for x in 0..=x1 {
                if self.probe.get(i).is_some_and(|p| *p != cv.get(x, y)) {
                    self.cover[x as usize] = true;
                }
                i += 1;
            }
        }
    }
    /// clear of the hard obstacles by `m` px (sun and glow, pills, whatever covers the band)
    fn clear(&self, (x, y): (f32, f32), m: f32, a: &DockAvoid) -> bool {
        let (x0, y0, x1, y1) = Dock::bbox(x, y, a.small);
        let (sx, sy, r) = a.sun;
        let (nx, ny) = (sx.clamp(x0, x1), sy.clamp(y0, y1));
        if (sx - nx).powi(2) + (sy - ny).powi(2) < (r + m).powi(2) {
            return false;
        }
        let (px0, py0, px1, py1) = a.pills;
        if x1 + m > px0 && x0 - m < px1 && y1 + m > py0 && y0 - m < py1 {
            return false;
        }
        let (bx0, bx1) = ((x0 - 1.0).max(0.0) as usize, (x1 + 1.0).max(0.0) as usize);
        !(bx0..=bx1).any(|k| self.cover.get(k).copied().unwrap_or(false))
    }
    /// clear of the Seedwyrm's lane (its body and wings span about 8 px above to 4 below)
    fn off_lane(&self, (x, y): (f32, f32), a: &DockAvoid) -> bool {
        let Some(l) = a.lane else { return true };
        let (x0, y0, x1, y1) = Dock::bbox(x, y, a.small);
        let mut xx = x0;
        while xx <= x1 {
            let ly = l.y(xx);
            if y1 > ly - 9.0 && y0 < ly + 5.0 {
                return false;
            }
            xx += 2.0;
        }
        true
    }
    /// The room a spot needs: `m`, and more ahead of the sun (it is coming that way), so the
    /// dock leaves once, far enough, rather than being pushed along a step at a time.
    fn room(&self, s: (f32, f32), m: f32, a: &DockAvoid) -> f32 {
        if self.sun_dir != 0.0 && (s.0 - a.sun.0).signum() == self.sun_dir { m + 30.0 } else { m }
    }
    /// The spot to head for: home while it is clear; otherwise the nearest clear spot (left
    /// first, along the top, then under the pills), clear of the lane when one is.
    fn choose(&self, spots: &[(f32, f32)], m: f32, a: &DockAvoid) -> Option<(f32, f32)> {
        let ok: Vec<&(f32, f32)> = spots.iter().filter(|s| self.clear(**s, self.room(**s, m, a), a)).collect();
        ok.iter().find(|s| self.off_lane(***s, a)).or(ok.first()).map(|s| **s)
    }
    /// One frame: pick where to go (with hysteresis), then glide there (`jump`: place at once).
    fn step(&mut self, key: (i32, i32, bool), spots: &[(f32, f32)], a: &DockAvoid, t: f64, jump: bool) -> (f32, f32) {
        let home = spots[0];
        if let Some(l) = self.sun_last
            && (a.sun.0 - l).abs() > 1e-4
        {
            self.sun_dir = (a.sun.0 - l).signum();
        }
        self.sun_last = Some(a.sun.0);
        if key != self.key {
            let first = self.key == (0, 0, false);
            self.key = key;
            self.to = self.choose(spots, 2.0, a).unwrap_or(home);
            self.since = None;
            if first || jump {
                (self.pos, self.v) = (self.to, 0.0);
                return self.pos;
            }
            // motion: a resize keeps it where it was (inside the new canvas) and it glides to
            // its new spot; spots are measured from the top-left, so they barely move
            let xm = spots.iter().map(|s| s.0).fold(home.0, f32::max);
            self.pos = (self.pos.0.clamp(home.0, xm), self.pos.1.clamp(home.1, spots.last().map(|s| s.1).unwrap_or(home.1)));
        }
        let rank = |p: (f32, f32)| spots.iter().position(|s| *s == p).unwrap_or(usize::MAX);
        if !self.clear(self.to, 1.0, a) || rank(self.to) == usize::MAX {
            // its spot is taken (or no longer offered): leave now, for the nearest spot with
            // room to spare (see `room`)
            self.to = self.choose(spots, 4.0, a).or_else(|| self.choose(spots, 2.0, a)).unwrap_or(home);
            self.since = None;
        } else if let Some(better) = self.choose(&spots[..rank(self.to)], 10.0, a) {
            // a nearer spot is clear by a wider margin than an escape asks (hysteresis): go
            // once it has stayed so
            let t0 = *self.since.get_or_insert(t);
            if t - t0 >= Dock::SETTLE {
                self.to = better;
                self.since = None;
            }
        } else {
            self.since = None;
        }
        let (dx, dy) = (self.to.0 - self.pos.0, self.to.1 - self.pos.1);
        let d = (dx * dx + dy * dy).sqrt();
        if jump || d < 0.05 {
            (self.pos, self.v) = (self.to, 0.0);
        } else {
            // ease in (speed builds up) and out (slows near the end), never over 1 px a frame
            self.v = (self.v + 0.08).min(1.0).min(0.06 + d * 0.12);
            let k = self.v.min(d) / d;
            self.pos = (self.pos.0 + dx * k, self.pos.1 + dy * k);
        }
        self.pos
    }
}

pub struct Ctx {
    t: f64,
    heat: f32,
    ld: i32,
    hh: f32,
    hw: f32,
    mem: f32,
    night: bool,
    change_t: f64,
}

impl Garden {
    pub fn new() -> Self {
        Garden {
            m_key: String::new(),
            m1: vec![],
            m2: vec![],
            hell: Canvas::new(1, 1),
            bg: Backdrops::default(),
            anims: HashMap::new(),
            parts: vec![],
            attn: None,
            bfly: None,
            batch_note: None,
            sunx: 80.0,
            suny: 20.0,
            sky_bot: SKYBLUE,
            phase: "day",
            w: 170,
            gy: 44,
            last_bed_x: HashMap::new(),
            tree: Tree::new(),
            closeup: Tree::new(),
            tree_data: TreeData::default(),
            trails: Default::default(), // v2 trails
            choreo: Choreo::new(),
            calm: false,
            burst_req: 0.0,
            dock_x: 0.0,
            cell_w: 1,
            hh: 0.0,
            dock: Dock::default(),
            vitals: Default::default(),
            sky_clock: Default::default(),
            lanterns: vec![],
            lantern_fx: Default::default(),
            bees: super::motion::Life::new(1.0, 1.2),
            sprout_motion: Default::default(),
            eclipse: Default::default(),
            weed_h: ([0.0; 3], f64::NEG_INFINITY),
        }
    }

    // ------------------------------------------------------------------ events
    pub fn attention(&mut self, x: f32, t: f64, secs: f64) {
        self.attn = Some((x, t + secs));
    }
    fn anim(&mut self, key: &str) -> &mut Anim {
        self.anims.entry(key.to_string()).or_default()
    }
    pub fn ev_plant(&mut self, key: &str, x: i32, t: f64) {
        self.anim(key).plant = Some(t);
        self.attention(x as f32 + 5.0, t, 2.4);
    }
    pub fn ev_popin(&mut self, key: &str, t: f64) {
        self.anim(key).popin = Some(t);
    }
    pub fn ev_stage(&mut self, key: &str, x: i32, stage: u8, t: f64) {
        self.anim(key).hop = Some(t);
        let y = (self.gy - 10 - HOF[stage.min(5) as usize] - 1) as f32;
        for k in [-1.0, 1.0] {
            self.parts.push(Particle { t0: t, dur: 0.46, x: x as f32 + 5.0, y, kind: PKind::Sparkle(k) });
        }
        self.attention(x as f32 + 5.0, t, 1.4);
    }
    pub fn ev_phase(&mut self, key: &str, x: i32, t: f64) {
        self.anim(key).phase = Some(t);
        let y = (self.gy - 10 - 6) as f32;
        for k in [-1.0, 1.0] {
            self.parts.push(Particle { t0: t + 0.6, dur: 0.46, x: x as f32 + 5.0, y, kind: PKind::Sparkle(k) });
        }
        self.attention(x as f32 + 5.0, t, 1.4);
    }
    pub fn ev_finish(&mut self, key: &str, x: i32, p0: f32, t: f64) {
        self.anim(key).finish = Some((t, p0));
        let fy = (self.gy - 10 - 6 - 2) as f32;
        for k in 0..3 {
            self.parts.push(Particle { t0: t + 1.64, dur: 1.7, x: x as f32 + 5.0, y: fy, kind: PKind::Petal(k as f32) });
        }
        self.attention(x as f32 + 5.0, t, 2.8);
    }
    pub fn ev_stall(&mut self, x: i32, t: f64) {
        self.attention(x as f32 + 5.0, t, 1.5);
    }
    pub fn ev_wilt(&mut self, key: &str, x: i32, stage: u8, t: f64) {
        self.anim(key).wilt = Some(t);
        let sy = (self.gy - 10 - HOF[stage.min(5) as usize]) as f32;
        self.parts.push(Particle { t0: t, dur: 1.3, x: x as f32 + 7.0, y: sy, kind: PKind::Leaf });
        self.attention(x as f32 + 5.0, t, 2.4);
    }
    pub fn ev_batch(&mut self, beds: &[Bed], project: &str, text: String, t: f64) {
        let Some(bed) = beds.iter().find(|b| b.name == project) else { return };
        for (i, sp) in bed.sprouts.iter().enumerate() {
            self.anim(&sp.key).imp = Some(t + i as f64 * 0.15);
        }
        let n = bed.sprouts.len();
        if n > 0 {
            let mid = &bed.sprouts[n / 2];
            self.bfly = Some(Butterfly { t0: t + n as f64 * 0.15 + 0.9, key: mid.key.clone(), sx: -6.0, sy: 14.0, left: None });
        }
        self.batch_note = Some((text, t + n as f64 * 0.15 + 4.9));
    }
    /// Is any one-shot animation still playing? (drives burst frame rate)
    pub fn busy(&self, t: f64) -> bool {
        let live = |o: Option<f64>, d: f64| o.map(|s| t >= s - 0.6 && t < s + d).unwrap_or(false);
        self.parts.iter().any(|p| t < p.t0 + p.dur as f64)
            || self.anims.values().any(|a| {
                live(a.plant, 1.7)
                    || live(a.hop, 0.3)
                    || live(a.phase, 0.6)
                    || a.finish.map(|f| t < f.0 + 2.0).unwrap_or(false)
                    || live(a.wilt, 1.0)
                    || live(a.imp, 0.55)
                    || live(a.popin, POPIN as f64)
            })
            || self.bfly.as_ref().map(|b| t < b.t0 + 4.0).unwrap_or(false)
            || self.choreo.bursting(t)
            || self.sprout_motion.moving(t)
    }
    /// A tree or sky event (choreographed: it may wait, merge or be absorbed). `arg`: the bed x
    /// a Seedwyrm seeds.
    pub fn ev_tree(&mut self, kind: Kind, t: f64, arg: Option<f32>) {
        self.choreo.trigger(kind, t, arg);
    }
    /// The scene x the HUD pills end at: left of the tree's crown (the dock floats on the left).
    /// `None` when the sky above the crown is free for them (tall gardens, `pill_h` scene px).
    /// Either way they step aside for the sun (or moon, or eclipse) when it rises under them.
    pub fn hud_right(&self, pill_h: i32) -> Option<i32> {
        let tall = self.tree.oy() >= pill_h as f32;
        let home = if tall { self.w as f32 } else { self.tree.crown_x0() - 2.0 };
        let pw = (31 * self.cell_w) as f32; // the widest pill, in scene px
        let r = if self.hh > 0.5 { 8.0 } else { 5.0 };
        let mut x = home;
        if self.suny - r < pill_h as f32 && self.sunx + r > home - pw && self.sunx - r < home {
            if self.sunx - r - 1.0 - pw >= 0.0 {
                x = self.sunx - r - 1.0; // left of the sun
            } else if self.sunx + r + 1.0 + pw <= home {
                x = self.sunx + r + 1.0 + pw; // right of it
            }
        }
        if tall && x >= home { None } else { Some(x as i32) }
    }
    /// motion: a crossfade (Rewind) carries the next change: actors take their places at once.
    pub fn snap_motion(&mut self) {
        self.bees = super::motion::Life::new(1.0, 1.2);
        self.sprout_motion = Default::default();
        self.eclipse = Default::default();
    }
    pub fn forget(&mut self, keep: &[&str]) {
        self.anims.retain(|k, _| keep.contains(&k.as_str()));
    }

    // ------------------------------------------------------------------ draw
    pub fn draw(&mut self, cv: &mut Canvas, si: &SceneIn) {
        let w = cv.w;
        let h = cv.h;
        let gy = h - 8;
        self.w = w;
        self.gy = gy;
        cv.overlays.clear();
        cv.ox = 0;
        cv.oy = 0;
        cv.clip_y = i32::MAX;
        #[cfg(test)]
        let mut prof = super::golden::Prof::start();
        let ld = jsround(si.heat).clamp(0, 3);
        let night_phase = phase_of(si.hour) == "night";
        let ctx = Ctx { t: si.t, heat: si.heat, ld, hh: cl(si.heat - 2.0), hw: cl(si.heat - 1.0), mem: si.mem, night: night_phase, change_t: si.change_t };
        self.parts.retain(|p| si.t < p.t0 + p.dur as f64);
        // the tree's geometry first: the dock, the eclipse and the weeds keep clear of it
        let md = Mood { night: night_phase, dusk: matches!(phase_of(si.hour), "dusk" | "dawn"), hot: ctx.hh > 0.5 };
        self.cell_w = cv.pxc;
        self.hh = ctx.hh;
        // the tree's right edge: its crown ends just inside the scene
        self.tree.prepare(gy, h, w - 4, si.disk_low > 0.5);
        let small = self.tree.small();
        let (dock_x, _) = sky::dock_at(self.tree.crown_x0(), self.tree.oy(), small, self.tree.short());
        for d in self.choreo.step(si.t) {
            self.burst_req = self.burst_req.max(si.t + d);
        }
        let (playing, duck) = self.choreo.active(si.t);
        self.trails.advance(si.t, 1.0 - 0.65 * duck); // v2 trails: working bees duck too
        let mut acts = Acts::default();
        let mut seeds: Vec<f32> = vec![];
        for (k, u, args) in playing {
            acts.set(k, u);
            if k == Kind::Wyrm {
                seeds = args.to_vec();
            }
        }
        #[cfg(test)]
        prof.mark("prep");
        self.draw_sky(cv, si, &ctx);
        #[cfg(test)]
        prof.mark("sky");
        // the Seedwyrm's lane and the eclipse still reckon with the dock's old home beside the
        // crown (the lane keeps its shape); the dock itself floats on the left (see `Dock`)
        let sunx = self.sunx;
        let dock_x = if si.heat <= 2.01 && (sunx - dock_x).abs() < 10.0 { (sunx - 12.0).round().max(4.0) } else { dock_x };
        let lx = if small { 4.0 } else { 6.0 };
        if si.heat > 2.01 {
            self.draw_hell(cv, &ctx, si.beds, dock_x as i32 - 6, lx + 8.0);
        }
        if !self.sky_clock.is_empty() {
            let pr = self.hud_right(2 * cv.pyr).unwrap_or(w);
            let geo = super::skyclock::Geo {
                w,
                gy,
                hour: si.hour,
                t: si.t,
                night: night_phase,
                hell: si.heat > 2.01,
                compact: si.compact || small,
                pxc: cv.pxc,
                pill_x0: (pr - 31 * cv.pxc) as f32,
                pill_x1: pr as f32,
                pill_bottom: (2 * cv.pyr) as f32,
                crown_x0: self.tree.crown_x0(),
                crown_oy: self.tree.oy(),
            };
            self.sky_clock.draw(cv, &geo);
        }
        #[cfg(test)]
        prof.mark("hell");
        // the dock's spots: the top-left corner first, then along the top toward the middle,
        // then the same under the HUD pills; never past the middle or near the crown
        let pill_bottom = (2 * cv.pyr) as f32;
        let top = 3.0;
        let low = pill_bottom + 3.0;
        let x_max = (w as f32 * 0.5).min(self.tree.crown_x0() - 8.0).max(lx);
        let mut spots: Vec<(f32, f32)> = vec![];
        for y in [top, low] {
            let mut x = lx;
            while x <= x_max {
                spots.push((x, y));
                x += 2.0;
            }
        }
        let (_, _, _, band_bot) = Dock::bbox(0.0, low, small);
        self.dock.snapshot(cv, 0, band_bot as i32 + 1, x_max as i32 + 7);
        #[cfg(test)]
        prof.mark("dock-snap");
        self.draw_ground(cv, si, &ctx);
        #[cfg(test)]
        prof.mark("ground");
        self.draw_weeds(cv, si, &ctx);
        #[cfg(test)]
        prof.mark("weeds");
        let flat_x0 = self.hud_right(2 * cv.pyr).map(|x| (x - 30 * cv.pxc) as f32).unwrap_or(dock_x - 7.0);
        let lane = sky::Lane { right: (w - 4) as f32, crown_x0: self.tree.crown_x0(), dock_x, flat_x0, pill_bottom, oy: self.tree.oy(), ky: self.tree.ky() };
        let small_sky = self.tree.short();
        let wyrm_u = acts.get(Kind::Wyrm);
        let wyrm_vis = self.choreo.vis(Kind::Wyrm, si.t);
        if let Some(u) = wyrm_u {
            sky::wyrm(cv, u, si.t, md, &lane, gy, &seeds, small_sky, false, wyrm_vis); // it slips out from behind the crown
        }
        // the crown's fill comes from the per-tick category totals (steady between ticks), so the
        // cached tree layer is only repainted when the data really changes
        let used: f32 = self.tree_data.cats.iter().sum();
        let free = if used > 0.0 { 1.0 - used } else { si.disk };
        let ti = TreeIn { gy, ax: w - 4, d: &self.tree_data, md, free, low: si.disk_low > 0.5, t: si.t, acts, duck };
        #[cfg(test)]
        prof.mark("wyrm");
        self.tree.draw(cv, &ti);
        #[cfg(test)]
        prof.mark("tree");
        self.draw_silk(cv, si); // v2 trails: behind the sprouts
        // motion: who arrived and who left since the last frame (ghosts sink into the soil),
        // then where each stands (glides, or burrows when re-laid out far away)
        let mut sm = std::mem::take(&mut self.sprout_motion);
        sm.update(self, si.beds, si.t);
        if sm.moving(si.t) {
            self.burst_req = self.burst_req.max(si.t + 0.5);
        }
        for (sp, lift, x, cap) in sm.ghosts(si.t) {
            self.draw_sprout(cv, sp, &ctx, lift, x, cap);
        }
        // terraces first (they sit behind), then the front beds
        for bed in si.beds.iter().filter(|b| b.lift > 0).chain(si.beds.iter().filter(|b| b.lift == 0)) {
            for sp in &bed.sprouts {
                let (x, cap) = sm.place(sp, si.t, self.w, self.gy);
                self.draw_sprout(cv, sp, &ctx, bed.lift, x, cap);
            }
        }
        self.sprout_motion = sm;
        #[cfg(test)]
        prof.mark("sprouts");
        // what the ground, tree and beds covered (bees, the butterfly and particles pass
        // through, so they are drawn after the probe), the sun and the HUD pills decide where
        // the thermometer floats
        self.dock.compare(cv);
        let tall = !self.tree.short() && self.tree.oy() >= pill_bottom;
        let pr = match self.hud_right(2 * cv.pyr) {
            Some(x) if x / cv.pxc - 31 >= 0 => x as f32,
            _ => w as f32,
        };
        let sun_r = if night_phase && si.heat <= 2.01 { 7.0 } else { 11.0 };
        let avoid = DockAvoid {
            small,
            sun: (self.sunx, self.suny, sun_r),
            pills: (pr - (31 * cv.pxc) as f32 - 1.0, 0.0, pr, pill_bottom),
            lane: if wyrm_u.is_some() || tall { Some(lane) } else { None },
        };
        let (thermo_x, thermo_y) = self.dock.step((w, h, small), &spots, &avoid, si.t, self.calm);
        self.sky_clock.thermo = Some((thermo_x, thermo_y, small));
        #[cfg(test)]
        prof.mark("dock-probe");
        self.draw_bees(cv, si, &ctx);
        #[cfg(test)]
        prof.mark("bees");
        self.draw_particles(cv, &ctx);
        self.draw_butterfly(cv, si, &ctx);
        super::lantern::draw(cv, &mut self.lantern_fx, &self.lanterns, gy, si.t, self.calm, night_phase || ctx.hh > 0.5);
        #[cfg(test)]
        prof.mark("particles");
        // the sky channel: the Seedwyrm's seeds land, then the dock floats over everything
        if let Some(u) = wyrm_u {
            sky::wyrm(cv, u, si.t, md, &lane, gy, &seeds, small_sky, true, wyrm_vis);
        }
        #[cfg(test)]
        prof.mark("wyrm");
        sky::thermo(cv, thermo_x.round(), thermo_y.round(), si.cpu, md, si.t, small, self.calm);
        #[cfg(test)]
        prof.mark("thermo");
        self.dock_x = thermo_x;
        if si.fade < 1.0 {
            let f = ease(si.fade);
            for p in cv.px.iter_mut() {
                *p = mix(BG, *p, f);
            }
        }
        #[cfg(test)]
        prof.mark("fade");
    }

    // v2 closeup: one sprout drawn on its own (into a small canvas the close-up scales up),
    // with the garden's own drawing; the garden's per-sprout bookkeeping is left as it was
    #[allow(clippy::too_many_arguments)]
    pub fn draw_sprout_alone(&mut self, cv: &mut Canvas, sp: &Sprout, gy: i32, t: f64, hour: f64, heat: f32, mem: f32, sun_left: bool) {
        let keys = [sp.key.clone(), format!("{}#fy", sp.key)];
        let saved: Vec<Option<i32>> = keys.iter().map(|k| self.last_bed_x.get(k).copied()).collect();
        let (gy0, w0, sun0, attn0, np) = (self.gy, self.w, self.sunx, self.attn, self.parts.len());
        let night = phase_of(hour) == "night";
        self.phase = sky_colors(hour).2;
        self.gy = gy;
        self.w = cv.w;
        self.sunx = if sun_left { -1000.0 } else { 1000.0 };
        // it looks along its vine (to the right)
        self.attn = Some((1000.0, t + 1.0));
        let c = Ctx { t, heat, ld: jsround(heat).clamp(0, 3), hh: cl(heat - 2.0), hw: cl(heat - 1.0), mem, night, change_t: -10.0 };
        self.draw_sprout(cv, sp, &c, 0, sp.x, 1.0);
        (self.gy, self.w, self.sunx, self.attn) = (gy0, w0, sun0, attn0);
        self.parts.truncate(np);
        for (k, v) in keys.into_iter().zip(saved) {
            match v {
                Some(v) => self.last_bed_x.insert(k, v),
                None => self.last_bed_x.remove(&k),
            };
        }
    }
    /// v2 closeup: the sky's two colours and phase for an hour
    pub fn sky_at(hour: f64) -> (Rgb, Rgb, &'static str) {
        sky_colors(hour)
    }
    // v2 closeup end

    fn sx(&self, x: f32) -> f32 {
        x * self.w as f32 / 170.0
    }
    fn sk(&self, y: f32) -> f32 {
        y * self.gy as f32 / 44.0
    }

    fn draw_sky(&mut self, cv: &mut Canvas, si: &SceneIn, c: &Ctx) {
        let gy = self.gy;
        let (t0, t1, ph) = sky_colors(si.hour);
        self.phase = ph;
        let hw = c.hw;
        let t = c.t;
        let m2 = cl(c.mem - 1.0);
        // the sky rows (cheap: one colour per row); the per-pixel fill comes from the cache below
        let mut rows_key: Vec<u32> = Vec::with_capacity(gy.max(0) as usize * 3);
        for y in 0..gy {
            let mut col = mix(t0, t1, y as f32 / (gy - 1) as f32);
            if y > gy - 8 {
                col = mix(col, WHITE, 0.06 * (y - (gy - 8)) as f32 / 8.0 * if ph == "night" { 0.3 } else { 1.0 });
            }
            col = mix(col, ORG, 0.38 * hw);
            col = mix(col, YEL, 0.06 * hw * (0.5 + 0.5 * s(y as f64 * 0.7 - tb(t) * 1.6)));
            col = mix(col, YEL, 0.12 * m2);
            bits(&mut rows_key, col);
            if y == gy - 1 {
                self.sky_bot = col;
            }
        }
        // the sun's (or moon's) place, needed by the mountain key. motion: around 20:00 and
        // 5:30 the two crossfade over the sky's 20 minutes (`nw`, the moon's weight) instead of
        // swapping in one frame; the brighter of the two is the one things look at
        let nw = phase_w(si.hour, "night");
        let moon = {
            let u = cl((((si.hour - 18.0) + 24.0) % 24.0) as f32 / 12.0);
            (self.sx(10.0 + u * 150.0), jsround(self.sk(24.0 - (PI * u).sin() * 17.0)) as f32)
        };
        let sun = {
            let u = cl(((si.hour - 6.0) / 12.0) as f32);
            (self.sx(10.0 + u * 150.0), jsround(self.sk(30.0 - (PI * u).sin() * 22.0)) as f32)
        };
        (self.sunx, self.suny) = if nw >= 0.5 { moon } else { sun };
        // static mountain layers, rebuilt at most when time-of-day / heat / soil state changes
        let key = format!(
            "{}|{}|{}|{}|{}|{}|{}",
            ph,
            (c.heat * 10.0).round() as i32,
            (c.mem * 2.0).round() as i32,
            (self.sunx / 4.0).round() as i32,
            self.w,
            gy,
            (si.hour * 6.0).floor() as i32
        );
        if key != self.m_key {
            self.m_key = key;
            self.build_mountains(c, si.hour);
        }
        // the opaque stack (rows, far mountains, near hills) is cached; what moves in between
        // (stars, sun or moon, clouds) is drawn on top, skipping the pixels a later layer covers
        let (w, n) = (self.w, (self.w * gy).max(0) as usize);
        let key = (rows_key, self.m_key.clone(), w);
        if key != self.bg.sky_key || self.bg.sky.len() != n || bg_cache_off() {
            self.bg.sky.clear();
            self.bg.sky.reserve(n);
            for y in 0..gy as usize {
                let c = [f32::from_bits(key.0[y * 3]), f32::from_bits(key.0[y * 3 + 1]), f32::from_bits(key.0[y * 3 + 2])];
                self.bg.sky.extend(std::iter::repeat_n(c, w as usize));
            }
            self.bg.sky_cover = vec![0; n];
            for (lvl, l) in [(1u8, &self.m1), (2u8, &self.m2)] {
                for (i, p) in l.iter().enumerate().take(n) {
                    if let Some(c) = p {
                        self.bg.sky[i] = *c;
                        self.bg.sky_cover[i] = lvl;
                    }
                }
            }
            self.bg.sky_key = key;
        }
        cv.px[..n].copy_from_slice(&self.bg.sky);
        std::mem::swap(&mut cv.mask, &mut self.bg.sky_cover);
        cv.mask_lvl = 1; // behind both mountain layers
        let skyat = |y: f32| mix(t0, t1, y / (gy - 1) as f32);
        if nw > 0.0 {
            let n = (38.0 * self.w as f32 / 170.0) as i32;
            for k in 0..n {
                let kf = k as f32;
                let a = (0.5 + 0.35 * s(tb(t) * 1.2 + kf as f64 * 2.3)) * (1.0 - hw) * if hs(kf, 4.0) > 0.8 { 1.0 } else { 0.55 };
                cv.pa(hs(kf, 1.0) * self.w as f32, hs(kf, 2.0) * self.sk(24.0), WHT, a * nw);
            }
            let (sx, sy) = moon;
            cv.disc(sx, sy, 5, WHT, 0.06 * nw);
            cv.disc(sx, sy, 2, WHT, nw);
            cv.disc(sx + 1.0, sy - 1.0, 1, skyat(sy - 1.0), nw);
        }
        if nw < 1.0 {
            let sw = 1.0 - nw;
            let (sx, sy) = sun;
            let r = if hw > 0.5 { 4 } else { 3 };
            let sc = mix(YEL, ORG, hw);
            cv.disc(sx, sy, 10, YEL, (0.04 + 0.07 * hw) * (0.85 + 0.15 * s(tb(t) * 1.2)) * sw);
            cv.disc(sx, sy, 6, YEL, (0.07 + 0.09 * hw) * (0.85 + 0.15 * s(tb(t) * 1.2 + 1.0)) * sw);
            cv.disc(sx, sy, r, sc, sw);
            cv.pa(sx - 1.0, sy - 1.0, mix(sc, WHITE, 0.5), sw);
            let fc = hex(0x712B13);
            // motion: the calm face and the strained one crossfade with the eased heat
            let (f0, f2) = (1.0 - tree_smooth(0.35, 0.65, c.heat), tree_smooth(1.35, 1.65, c.heat));
            if f0 > 0.0 {
                for dx in -2..=2 {
                    cv.pa(sx + dx as f32, sy - 1.0, SHADE, f0 * sw);
                }
                cv.pa(sx - 1.0, sy + 1.0, fc, f0 * sw);
                cv.pa(sx, sy + 2.0, fc, f0 * sw);
                cv.pa(sx + 1.0, sy + 1.0, fc, f0 * sw);
            }
            if f2 > 0.0 {
                for (a, b) in [(-2.0, -1.0), (2.0, -1.0), (-3.0, -3.0), (-2.0, -2.0), (3.0, -3.0), (2.0, -2.0), (-1.0, 2.0), (0.0, 2.0), (1.0, 2.0)] {
                    cv.pa(sx + a, sy + b, fc, f2 * sw);
                }
            }
        }
        cv.mask_lvl = 2; // behind the near hills only
        let ca = (0.7 - 0.52 * nw) * (1.0 - hw);
        let cc = mix(mix(WHITE, t1, 0.4), WHITE, phase_w(si.hour, "day"));
        if ca > 0.02 {
            let per = (self.w + 50) as f64;
            let sb = self.sky_bot;
            cloud(cv, ((t * 0.5) % per) as f32 - 30.0, self.sk(6.0).round(), mix(cc, sb, 0.2), ca, false, sb);
            cloud(cv, ((t * 0.5 + per * 0.55) % per) as f32 - 30.0, self.sk(11.0).round(), mix(cc, sb, 0.35), ca * 0.7, true, sb);
        }
        cv.mask_lvl = 0;
        std::mem::swap(&mut cv.mask, &mut self.bg.sky_cover);
        if nw < 1.0 && c.mem < 1.5 {
            let n = (5.0 * self.w as f32 / 170.0).round() as i32;
            for k in 0..n {
                let kf = k as f64;
                let x = ((kf * 33.0 + t * 1.4) % self.w as f64) as f32;
                let y = self.sk(16.0 + (k % 3) as f32 * 6.0) + s(t * 1.1 + kf) * 1.5;
                // motion: it drifts out at the right and in at the left, fading at both edges
                let edge = cl(x.min(self.w as f32 - 1.0 - x) / 8.0);
                cv.pa(x, y, YEL, 0.45 * (1.0 - hw) * (1.0 - cl(c.mem - 0.5)) * edge * (1.0 - nw));
            }
        }
        // fireflies at night (from event-animations), time-based
        if nw > 0.0 && c.hh < 0.5 {
            let n = (6.0 * self.w as f32 / 170.0).round() as i32;
            for k in 0..n {
                let kf = k as f64;
                let x = self.sx(12.0 + k as f32 * 14.0 * 170.0 / (6.0 * 14.0 + 12.0)) + s(t * 0.33 + kf * 1.7) * 6.0;
                let y = (gy - 8 - (k % 3) * 4) as f32 + s(t * 0.6 + kf) * 2.0;
                let g = 0.5 + 0.5 * s(t * 1.25 + kf * 3.0);
                cv.disc(x, y, 1, YEL, 0.10 * g * (1.0 - c.hh * 2.0) * nw);
                cv.pa(x, y, YEL, (0.55 + 0.45 * g) * (1.0 - c.hh * 2.0) * nw);
            }
        }
        // vultures circling over the desert
        let vul = cl(c.mem - 1.0) * (1.0 - cl((c.heat - 2.0) * 2.0));
        if vul > 0.02 {
            for k in 0..2 {
                let a = t * 0.5 + k as f64 * std::f64::consts::PI;
                let x = self.sx(70.0) + a.cos() as f32 * 22.0;
                let y = self.sk(9.0) + a.sin() as f32 * 4.0;
                let up = ((t * 3.0 + k as f64).floor() as i64 % 2) == 1;
                for (dx, dy) in [(-2.0, if up { -1.0 } else { 1.0 }), (-1.0, 0.0), (0.0, 0.0), (1.0, 0.0), (2.0, if up { -1.0 } else { 1.0 })] {
                    cv.pa(x + dx, y + dy, SHADE, vul);
                }
            }
        }
    }

    fn peaks(&self, which: u8) -> Vec<(f32, f32, f32)> {
        let base: &[(f32, f32, f32)] = match which {
            1 => &[(12.0, 15.0, 20.0), (50.0, 21.0, 26.0), (90.0, 15.0, 20.0), (131.0, 20.0, 25.0), (168.0, 14.0, 18.0)],
            2 => &[(30.0, 10.0, 18.0), (72.0, 12.0, 20.0), (114.0, 9.0, 16.0), (153.0, 11.0, 18.0)],
            _ => &[(10.0, 7.0, 16.0), (40.0, 9.0, 18.0), (72.0, 6.0, 14.0), (150.0, 8.0, 18.0), (176.0, 7.0, 14.0)],
        };
        let sc = (self.gy as f32 / 44.0).max(0.45);
        let mut out = vec![];
        // tile the 170-px pattern across the width; heights scale with the sky
        let mut off = 0.0;
        while off < self.w as f32 + 30.0 {
            for &(c, h, w) in base {
                out.push((c + off, h * sc, w * sc.max(0.7)));
            }
            off += 170.0;
        }
        out
    }

    fn build_mountains(&mut self, c: &Ctx, hour: f64) {
        let (w, gy) = (self.w, self.gy);
        let n = (w.max(0) * gy.max(0)) as usize;
        self.m1 = vec![None; n];
        self.m2 = vec![None; n];
        let ph = phase_of(hour);
        let hw = c.hw;
        let (tints, k): ([Rgb; 4], [f32; 4]) = match ph {
            "day" => ([hex(0x378ADD), hex(0x185FA5), hex(0x3B6D11), hex(0xffffff)], [0.26, 0.3, 0.45, 0.55]),
            "dawn" => ([hex(0x7F77DD), hex(0x534AB7), hex(0x27500A), hex(0xFBEAF0)], [0.38, 0.48, 0.55, 0.45]),
            "dusk" => ([hex(0x534AB7), hex(0x3C3489), hex(0x173404), hex(0xF5C4B3)], [0.38, 0.48, 0.55, 0.45]),
            _ => ([hex(0x0b1024), hex(0x0b1024), hex(0x04080f), hex(0xB5D4F4)], [0.35, 0.55, 0.6, 0.3]),
        };
        let m2f = cl(c.mem - 1.0);
        let warm = |col: Rgb| mix(mix(col, YEL, 0.1 * m2f), ORG, hw * 0.3);
        let sb = self.sky_bot;
        let far = warm(mix(sb, tints[0], k[0]));
        let mid = warm(mix(sb, tints[1], k[1]));
        let near = warm(mix(sb, tints[2], k[2]));
        let snow = mix(far, tints[3], k[3]);
        let dl = self.sunx;
        let pk1 = self.peaks(1);
        let pk2 = self.peaks(2);
        let sc = (gy as f32 / 44.0).max(0.45);
        let set = |v: &mut Vec<Option<Rgb>>, x: i32, y: i32, col: Rgb| {
            if x >= 0 && x < w && y >= 0 && y < gy {
                v[(y * w + x) as usize] = Some(col);
            }
        };
        for x in 0..w {
            let xf = x as f32;
            let top = range(xf, &pk1, (gy - 4) as f32, 1.0);
            let hgt = gy - 4 - top;
            let sl = range(xf + 1.0, &pk1, (gy - 4) as f32, 1.0) - range(xf - 1.0, &pk1, (gy - 4) as f32, 1.0);
            let lit = (sl < 0 && dl < xf) || (sl > 0 && dl > xf);
            let big = (12.0 * sc) as i32;
            let bigger = (17.0 * sc) as i32;
            for y in top..gy {
                let mut col = if lit { mix(far, WHITE, 0.07) } else { mix(far, BLACK, 0.04) };
                let cap = (if hgt > bigger { 3 } else { 2 }) - if x % 3 == 0 { 1 } else { 0 };
                if hgt > big && y - top < cap {
                    col = if lit { snow } else { mix(snow, far, 0.3) };
                }
                col = mix(col, sb, cl((y - (gy - 9)) as f32 / 9.0) * 0.35);
                set(&mut self.m1, x, y, col);
            }
        }
        for x in 0..w {
            let xf = x as f32;
            let top = range(xf, &pk2, (gy - 3) as f32, 1.0);
            let sl = range(xf + 1.0, &pk2, (gy - 3) as f32, 1.0) - range(xf - 1.0, &pk2, (gy - 3) as f32, 1.0);
            let lit = (sl < 0 && dl < xf) || (sl > 0 && dl > xf);
            for y in top..gy {
                let col = mix(if lit { mix(mid, WHITE, 0.06) } else { mid }, sb, cl((y - (gy - 6)) as f32 / 6.0) * 0.2);
                set(&mut self.m2, x, y, col);
            }
        }
        for x in 0..w {
            let xf = x as f64;
            let top = jsround((gy - 4) as f32 + 1.2 * s(xf * 0.07 + 2.0) + 0.8 * s(xf * 0.21 + 0.5));
            for y in top..gy {
                set(&mut self.m2, x, y, if y == top { mix(near, WHITE, 0.05) } else { near });
            }
        }
    }

    fn draw_hell(&mut self, cv: &mut Canvas, c: &Ctx, beds: &[Bed], sky_right: i32, dock_right: f32) {
        let (w, gy) = (self.w, self.gy);
        self.hell.resize(w, gy);
        let t = c.t;
        let sc = gy as f32 / 44.0;
        // the eclipse sits in open sky: the widest gap between beds with sprouts, the volcano and
        // the dock left of the tree's crown, so it is never hidden behind the sprites
        let mut ex = (34.0 * w as f32 / 170.0).round();
        let mut ey = (10.0 * sc).round().max(6.0);
        let mut occ: Vec<(f32, f32)> = beds.iter().filter(|b| !b.sprouts.is_empty()).map(|b| (b.x0 as f32 - 9.0, b.x1 as f32 + 9.0)).collect();
        if !occ.is_empty() {
            let vcx = (122.0 * w as f32 / 170.0).round();
            occ.push((vcx - 13.0, vcx + 13.0));
            occ.push((0.0, dock_right)); // the thermometer's corner
            occ.sort_by(|a, b| a.0.total_cmp(&b.0));
            let hi = (sky_right as f32 - 10.0).min(w as f32 - 10.0);
            let (mut cur, mut best) = (10.0f32, (0.0f32, ex));
            for (a, b) in occ {
                let a = a.min(hi);
                if a - cur > best.0 {
                    best = (a - cur, (cur + a) / 2.0);
                }
                cur = cur.max(b);
            }
            if hi - cur > best.0 {
                best = (hi - cur, (cur + hi) / 2.0);
            }
            if best.0 >= 16.0 {
                ex = best.1.round();
            } else {
                ey = 6.0; // no room: as high in the sky as it goes
            }
        }
        // motion: the eclipse glides to a new gap (beds came or went) instead of jumping; it
        // is what things look at once the hell sky is half in
        let (gx, gy_) = self.eclipse.at((ex, ey), t, super::motion::Frame::new(w, gy), 0.0);
        let (ex, ey) = (gx.round(), gy_.round());
        let pul = 0.5 + 0.5 * s(tb(t) * 1.2);
        if c.heat - 2.0 >= 0.5 {
            self.sunx = ex;
            self.suny = ey;
        }
        // backlit ridges
        let pkh: Vec<(f32, f32, f32)> = {
            let base = [(10.0, 7.0, 16.0), (40.0, 9.0, 18.0), (72.0, 6.0, 14.0), (150.0, 8.0, 18.0), (176.0, 7.0, 14.0)];
            let mut v = vec![];
            let mut off = 0.0;
            while off < w as f32 + 30.0 {
                for (a, b, cc) in base {
                    v.push((a + off, b * sc.max(0.5), cc));
                }
                off += 170.0;
            }
            v
        };
        // volcano
        let vc = (122.0 * w as f32 / 170.0).round();
        let vh = 15.0 * sc.max(0.6);
        let volc = |x: f32| -> f32 {
            let d = (x - vc).abs();
            let mut h = (vh - d * 0.62).max(0.0);
            if d < 2.5 {
                h -= 2.0;
            }
            jsround(gy as f32 - h) as f32
        };
        // the static stack (sky rows, eclipse, backlit ridges, volcano) is cached per 4-Hz step;
        // the flame wall and the smoke, drawn between those layers, go on top through the mask
        let key: Vec<u32> = vec![w as u32, gy as u32, tb(t).to_bits() as u32, (tb(t).to_bits() >> 32) as u32, ex.to_bits(), ey.to_bits()];
        let n = (w * gy).max(0) as usize;
        if key != self.bg.hell_key || self.bg.hell.len() != n || bg_cache_off() {
            let hv = &mut self.hell;
            let mut cover = vec![0u8; n];
            for y in 0..gy {
                let k = y as f32 / (gy - 1) as f32;
                let mut col = if k < 0.55 { mix(hex(0x14040c), hex(0x4a0d14), k / 0.55) } else { mix(hex(0x4a0d14), hex(0xc2361f), (k - 0.55) / 0.45) };
                col = mix(col, ORG, 0.07 * k * (0.5 + 0.5 * s(y as f64 * 0.55 - tb(t) * 1.4)));
                hv.row(y, col);
            }
            hv.disc(ex, ey, 11, ORG, 0.05);
            hv.disc(ex, ey, 9, ORG, 0.08 + 0.03 * pul);
            hv.disc(ex, ey, 7, mix(RED, ORG, pul), 0.35);
            hv.disc(ex, ey, 6, mix(ORG, YEL, pul), 1.0);
            hv.disc(ex, ey, 5, hex(0x14040c), 1.0);
            hv.pa(ex - 3.0, ey - 3.0, mix(YEL, WHITE, 0.5), 0.7);
            for x in 0..w {
                let top = range(x as f32, &pkh, (gy - 3) as f32, 0.0);
                for y in top..gy {
                    if y >= 0 && y < gy {
                        cover[(y * w + x) as usize] = 1;
                    }
                    hv.set(
                        x,
                        y,
                        if y == top {
                            hex(0x6a1a18)
                        } else if y == top + 1 {
                            hex(0x3a0c12)
                        } else {
                            hex(0x24070c)
                        },
                    );
                }
            }
            for x in (vc as i32 - 22)..=(vc as i32 + 22) {
                let top = volc(x as f32) as i32;
                for y in top..gy {
                    if y >= 0 && y < gy && x >= 0 && x < w {
                        cover[(y * w + x) as usize] = 2;
                    }
                    hv.set(x, y, if y == top { hex(0x5c1818) } else { hex(0x1a0608) });
                }
            }
            self.bg.hell.clear();
            self.bg.hell.extend_from_slice(&hv.px);
            self.bg.hell_cover = cover;
            self.bg.hell_key = key;
        }
        let hv = &mut self.hell;
        hv.px.copy_from_slice(&self.bg.hell);
        std::mem::swap(&mut hv.mask, &mut self.bg.hell_cover);
        hv.mask_lvl = 1; // behind the ridges and the volcano
        // flame wall
        for x in 0..w {
            let xf = x as f64;
            let hgt = (9.0 + 5.0 * s(xf * 0.19 + t * 0.8) + 3.5 * s(xf * 0.47 - t * 1.2) + 2.0 * s(xf * 1.05 + t * 0.55)) * sc;
            let base = (gy - 5) as f32;
            let mut j = 0.0;
            while j < hgt {
                let fr = j / hgt;
                let mut col = if fr < 0.45 { mix(hex(0x7a1a10), RED, fr / 0.45) } else { mix(RED, ORG, (fr - 0.45) / 0.55) };
                if fr > 0.85 {
                    col = mix(col, YEL, (fr - 0.85) / 0.15);
                }
                hv.pa(x as f32, base - j, col, 0.85 - fr * 0.5);
                j += 1.0;
            }
        }
        hv.mask_lvl = 2; // the smoke rises behind the volcano only
        for k in 0..5 {
            let kf = k as f64;
            let u = frac(t * 0.1 + kf / 5.0);
            let x = vc + u * 16.0 + s(t * 0.4 + kf) * 2.0;
            let y = volc(vc) - 2.0 - u * 24.0 * sc;
            let sz = jsround(1.0 + u * 2.5);
            for a in 0..sz {
                for b in 0..sz {
                    let col = if b == sz - 1 { mix(hex(0x2a1418), hex(0x7a1a10), 0.6 * (1.0 - u)) } else { hex(0x2a1418) };
                    hv.pa(x + a as f32, y + b as f32, col, 0.4 * (1.0 - u));
                }
            }
        }
        hv.mask_lvl = 0;
        std::mem::swap(&mut hv.mask, &mut self.bg.hell_cover);
        let cy = volc(vc);
        for x in (vc as i32 - 2)..=(vc as i32 + 2) {
            hv.p(x as f32, cy + 1.0, mix(RED, YEL, 0.5 + 0.5 * s(t * 2.0 + x as f64)));
        }
        for sgn in [-1.0f32, 1.0] {
            for j in 2..18 {
                let x = vc + sgn * j as f32;
                let y = volc(x);
                hv.pa(x, y, mix(RED, YEL, 0.5 + 0.5 * s(j as f64 * 0.8 - t * 2.6)), cl(1.1 - j as f32 / 18.0));
            }
        }
        for k in 0..4 {
            let u = frac(((t * 0.8 + k as f64 * 0.6) % 2.4) / 2.4);
            let x = vc + (k as f32 - 1.5) * u * 7.0;
            let y = cy - (22.0 * u - 22.0 * u * u) * sc.max(0.6);
            if y < volc(x) {
                hv.pa(x, y, mix(YEL, RED, u), 1.0 - u * 0.5);
            }
        }
        let ne = (14.0 * w as f32 / 170.0) as i32;
        for k in 0..ne {
            let kf = k as f32;
            let u = frac(t * 0.14 + hs(kf, 3.0) as f64);
            let x = hs(kf, 1.0) * w as f32 + s(t * 0.8 + kf as f64) * 2.5;
            let y = (gy - 2) as f32 - u * 40.0 * sc;
            hv.pa(x, y, mix(YEL, ORG, u), (1.0 - u) * 0.85);
        }
        // blend the hell sky over the scene (the same arithmetic as `Canvas::blend`, a row slice
        // at a time)
        let a = cl(c.heat - 2.0);
        let n = (w * gy).max(0) as usize;
        if a > 0.0 && cv.px.len() >= n && hv.px.len() >= n {
            if a >= 1.0 {
                cv.px[..n].copy_from_slice(&hv.px[..n]);
            } else {
                for (d, c) in cv.px[..n].iter_mut().zip(&hv.px[..n]) {
                    d[0] += (c[0] - d[0]) * a;
                    d[1] += (c[1] - d[1]) * a;
                    d[2] += (c[2] - d[2]) * a;
                }
            }
        }
        self.sky_bot = mix(self.sky_bot, hex(0xc2361f), a);
    }

    fn draw_ground(&mut self, cv: &mut Canvas, si: &SceneIn, c: &Ctx) {
        let (w, gy) = (self.w, self.gy);
        let t = c.t;
        let bases = [hex(0x3a2a1c), hex(0x6e5338), hex(0xc4a46c)];
        let m = c.mem.clamp(0.0, 2.0);
        let base = if m <= 1.0 { mix(bases[0], bases[1], m) } else { mix(bases[1], bases[2], m - 1.0) };
        let hh = c.hh;
        let mut lights = vec![];
        let mut wet = vec![];
        for b in si.beds {
            for sp in &b.sprouts {
                if c.ld == 3 && sp.st != St::Done && sp.st != St::Dead {
                    lights.push((sp.x + 5) as f32);
                }
                if sp.st != St::Dead {
                    wet.push((sp.x + 5) as f32);
                }
            }
        }
        let wetk = (1.0 - cl(m * 2.0)) * (1.0 - hh);
        let fl = 0.88 + 0.12 * s(tb(t) * 5.3) * s(tb(t) * 3.1);
        let gp = 0.85 + 0.15 * s(tb(t) * 1.3);
        // the soil rows are cached: rebuilt only when one of their inputs changes (the glow terms
        // step at 4 Hz, and only matter while it is hot)
        // (the glow terms have no effect while it is not hot, so they only key the cache then)
        let hot = hh > 0.0;
        let mut key: Vec<u32> = vec![w as u32, gy as u32, wetk.to_bits(), hh.to_bits(), if hot { fl.to_bits() } else { 0 }, if hot { gp.to_bits() } else { 0 }];
        bits(&mut key, base);
        key.push(wet.len() as u32);
        key.extend(wet.iter().map(|v| v.to_bits()));
        key.push(lights.len() as u32);
        key.extend(lights.iter().map(|v| v.to_bits()));
        let n0 = (gy * w).max(0) as usize;
        if key != self.bg.ground_key || bg_cache_off() {
            self.bg.ground.clear();
            for y in gy..gy + 8 {
                for x in 0..w {
                    let r = hs(x as f32, y as f32);
                    let mut col = base;
                    if r < 0.08 {
                        col = mix(base, BLACK, 0.12);
                    } else if r > 0.94 {
                        col = mix(base, WHITE, 0.06);
                    }
                    if y < gy + 2 && wetk > 0.0 && wet.iter().any(|&wx| (x as f32 - wx).abs() < 6.0) {
                        col = mix(col, BLACK, 0.14 * wetk);
                    }
                    if hh > 0.0 {
                        let o = mix(if r < 0.1 { hex(0x170d10) } else { hex(0x1f1214) }, hex(0x5c1a10), 0.4 * (1.0 - (y - gy) as f32 / 8.0) * gp);
                        col = mix(col, o, hh);
                    }
                    if !lights.is_empty() && y < gy + 4 {
                        let mut g: f32 = 0.0;
                        for &lx in &lights {
                            let d = (x as f32 - lx).abs() + (y - gy) as f32 * 1.6;
                            if d < 10.0 {
                                g = g.max(1.0 - d / 10.0);
                            }
                        }
                        if g > 0.0 {
                            col = mix(col, ORG, 0.38 * g * fl * hh);
                        }
                    }
                    if y == gy {
                        col = mix(col, BLACK, 0.1);
                    }
                    self.bg.ground.push(col);
                }
            }
            self.bg.ground_key = key;
        }
        if cv.px.len() >= n0 + self.bg.ground.len() {
            cv.px[n0..n0 + self.bg.ground.len()].copy_from_slice(&self.bg.ground);
        }
        // sparse pebbles
        for (px_, dy) in [(31.0, 5.0), (88.0, 4.0), (146.0, 3.0)] {
            let x = self.sx(px_).round();
            cv.p(x, gy as f32 + dy, mix(mix(base, hex(0x857262), 0.5), hex(0x2a1a14), hh));
            cv.pa(x + 1.0, gy as f32 + dy - 1.0, mix(mix(base, hex(0xa39282), 0.4), hex(0x3a2414), hh), 0.5);
        }
        // beds
        let wd = mix(hex(0x633806), hex(0x2a1a14), hh);
        let wt = mix(hex(0x854F0B), hex(0x3a2414), hh);
        let gyf = gy as f32;
        let mut tufts = vec![];
        // raised terraces: a soil ledge with a timber edge, over the hills behind the front beds
        for b in si.beds.iter().filter(|b| b.lift > 0) {
            let ty = gy - b.lift;
            for x in (b.x0 - 1)..=(b.x1 + 1) {
                for dy in 0..4 {
                    let r = hs(x as f32, (ty + dy) as f32 + 97.0);
                    let mut col = mix(base, BLACK, 0.18 + 0.05 * dy as f32);
                    if r < 0.1 {
                        col = mix(col, BLACK, 0.12);
                    }
                    if hh > 0.0 {
                        col = mix(col, hex(0x1f1214), hh);
                    }
                    cv.p(x as f32, (ty + dy) as f32, if dy == 0 { mix(col, BLACK, 0.12) } else { col });
                }
                cv.p(x as f32, (ty + 4) as f32, wd);
            }
            for x in [b.x0 - 1, b.x1 + 1] {
                for y in (ty - 2)..(ty + 5) {
                    cv.p(x as f32, y as f32, if y == ty - 2 { wt } else { wd });
                }
            }
        }
        for b in si.beds.iter().filter(|b| b.lift == 0) {
            for x in b.x0..=b.x1 {
                cv.p(x as f32, gyf + 7.0, wd);
            }
            for x in [b.x0, b.x1] {
                for y in (gy - 2)..(gy + 7) {
                    cv.p(x as f32, y as f32, if y == gy - 2 { wt } else { wd });
                }
            }
            tufts.push(b.x0 - 2);
            tufts.push(b.x1 + 1);
            // mushrooms in idle beds, glowing teal at night
            if b.idle && m < 0.5 && hh < 0.5 {
                let a = (1.0 - hh * 2.0) * (1.0 - m * 2.0);
                let span = (b.x1 - b.x0) as f32;
                let spots: Vec<(f32, f32)> =
                    if span >= 22.0 { vec![(8.0, 0.0), (13.0, 1.0), (23.0, 0.0)] } else { vec![(span * 0.35, 1.0), (span * 0.7, 0.0)] };
                for (ox, sz) in spots {
                    let x = (b.x0 as f32 + ox).round();
                    let cap = if c.night { mix(hex(0x5DCAA5), hex(0x9FE1CB), 0.5 + 0.5 * s(t * 1.1 + x as f64)) } else { hex(0xD85A30) };
                    if c.night {
                        cv.disc(x, gyf - 2.0 - sz, 2, hex(0x5DCAA5), 0.1 * a);
                    }
                    cv.pa(x, gyf - 1.0, WHT, a);
                    for d in [-1.0, 0.0, 1.0] {
                        cv.pa(x + d, gyf - 2.0 - sz, cap, a);
                    }
                    if sz > 0.0 {
                        cv.pa(x, gyf - 1.0 - sz, WHT, a);
                    }
                    cv.pa(x, gyf - 3.0 - sz, cap, a);
                    cv.pa(x - 1.0, gyf - 2.0 - sz, if c.night { hex(0xE1F5EE) } else { WHT }, a);
                }
            }
        }
        tufts.push(si.right_x + 6);
        tufts.push(w - 2);
        let gcol = {
            let g0 = if m > 1.5 {
                hex(0xBA7517)
            } else if m > 0.5 {
                hex(0x854F0B)
            } else {
                hex(0x3B6D11)
            };
            mix(mix(g0, hex(0x97C459), if m > 0.5 { 0.0 } else { 0.25 }), hex(0x412402), hh)
        };
        for x in tufts {
            let hb = 1 + (hs(x as f32, 9.0) * 2.0).floor() as i32;
            for j in 1..=hb {
                cv.p(x as f32 + (s(t * 1.3 + x as f64 * 0.7) * 0.5 * (j as f32 / hb as f32)).round(), gyf - j as f32, gcol);
            }
        }
        // tumbleweed (drought and worse), fades with the soil state
        let tw = cl(m);
        if tw > 0.02 {
            let per = (w + 90) as f64;
            let tx = ((t * 4.0) % per) as f32 - 20.0;
            let ty = gyf - 4.0 - (tx * 0.3).sin().abs() * 2.0;
            let frame = ((tx / 1.5).floor() as i64).rem_euclid(2) == 1;
            let tws: [&str; 4] = if frame { [".##.", "#..#", "#..#", ".##."] } else { ["#..#", ".##.", ".##.", "#..#"] };
            for k in 0..4 {
                cv.pa(tx + k as f32, gyf, BLACK, 0.12 * tw);
            }
            for (ry, row) in tws.iter().enumerate() {
                for (rx, ch) in row.bytes().enumerate() {
                    if ch == b'#' {
                        cv.pa(tx + rx as f32, ty + ry as f32, if (rx + ry) % 2 == 1 { hex(0x854F0B) } else { hex(0xBA7517) }, tw);
                    }
                }
            }
        }
    }

    fn flames(&self, cv: &mut Canvas, cx: f32, by: f32, seed: f32, sc: f32, t: f64) {
        let base = [2.0, 4.0, 6.0, 7.0, 6.0, 4.0, 2.0];
        for c in -3..=3 {
            let cf = c as f64;
            let sd = seed as f64;
            let hf = base[(c + 3) as usize] * sc + 1.1 * s(t * 3.2 + cf * 1.7 + sd) + 0.7 * s(t * 5.1 + cf * 0.9 + sd * 2.0);
            let hg = jsround(hf).max(1);
            for j in 0..hg {
                let fr = j as f32 / (hg - 1).max(1) as f32;
                let col = if fr < 0.5 { mix(RED, ORG, fr * 2.0) } else { mix(ORG, YEL, (fr - 0.5) * 2.0) };
                let xo = (s(t * 2.4 + j as f64 * 0.6 + sd) * 0.5 * fr).round();
                cv.p(cx + c as f32 + xo, by - j as f32, if j == hg - 1 && c == 0 { mix(YEL, WHITE, 0.4) } else { col });
            }
        }
    }
    fn smoke(&self, cv: &mut Canvas, cx: f32, by: f32, seed: f32, t: f64) {
        for k in 0..3 {
            let u = frac(t * 0.45 + k as f64 / 3.0 + seed as f64 * 0.13);
            cv.pa(cx + (u * 4.0 + seed).sin() * 1.5, by - u * 10.0, mix(DIM, FAINT, u), 0.45 * (1.0 - u));
        }
    }

    fn draw_weeds(&mut self, cv: &mut Canvas, si: &SceneIn, c: &Ctx) {
        let gy = self.gy as f32;
        let hh = c.hh;
        let t = c.t;
        let maxh = (24.0 * (self.gy as f32 / 44.0)).round().max(8.0) as i32;
        // motion: each weed's height eases toward its reading (≤ 4 px/s): it grows out of the
        // soil, sinks back into it, and never jumps with a tick or a re-ordering
        let gap = !(0.0..super::motion::GAP).contains(&(t - self.weed_h.1));
        let dt = (t - self.weed_h.1).max(0.0) as f32;
        self.weed_h.1 = t;
        for k in 0..3 {
            let want = if si.weeds[k] < 1.0 { 0.0 } else { (si.weeds[k] / 5.0).max(2.0) };
            let h = &mut self.weed_h.0[k];
            *h = if gap { want } else { *h + (want - *h).clamp(-4.0 * dt, 4.0 * dt) };
        }
        for k in 0..3 {
            let cpu = self.weed_h.0[k] * 5.0;
            if cpu < 2.5 {
                continue;
            }
            let x0 = if si.compact { si.right_x + 1 + k as i32 * 3 } else { si.right_x + 5 + k as i32 * 5 } as f32;
            // undergrowth: it stays below the tree's crown
            let room = [-1, 0, 1].iter().filter_map(|d| self.tree.crown_bottom(x0 as i32 + d)).max().map(|b| self.gy - b - 3).unwrap_or(maxh);
            let hg = jsround(cpu / 5.0).clamp(1, maxh.min(room).max(1));
            let sw = s(t * 1.3 + k as f64) * (hg as f32 / 14.0);
            let mut xt = x0;
            for j in 1..=hg {
                let x = x0 + (sw * j as f32 / hg as f32).round() + ((j >> 1) % 2) as f32;
                let y = gy - j as f32;
                xt = x;
                cv.p(x, y, mix(hex(0x27500A), hex(0x2a1010), hh));
                if j % 3 == 0 {
                    let d = if j % 6 == 0 { -1.0 } else { 1.0 };
                    cv.p(x + d, y, mix(hex(0x3B6D11), hex(0x3a1414), hh));
                    cv.p(x + 2.0 * d, y - 1.0, mix(LEAF, hex(0x3a1414), hh));
                }
            }
            if c.ld == 3 {
                self.flames(cv, xt, gy - hg as f32 - 1.0, 20.0 + k as f32, 0.45, t);
            } else {
                cv.p(xt, gy - hg as f32 - 1.0, FAINT);
                cv.p(xt - 1.0, gy - hg as f32 - 2.0, FAINT);
                cv.p(xt + 1.0, gy - hg as f32 - 2.0, FAINT);
            }
        }
    }

    fn draw_bees(&mut self, cv: &mut Canvas, si: &SceneIn, c: &Ctx) {
        let gy = self.gy as f32;
        let t = c.t;
        let topb = gy - 10.0;
        let frame = super::motion::Frame::new(self.w, self.gy);
        // every ordinary bee has an identity (bed, slot): a change of strain, of loop or of
        // flying / resting glides it there (take-off, landing); new bees fly in, gone ones fly
        // up and away (see `motion`)
        let mut life = std::mem::take(&mut self.bees);
        life.begin(t);
        let snapped = life.snapped();
        for b in si.beds {
            let rest_spots = [b.x0 as f32 + 1.0, b.x1 as f32 - 4.0, b.x0 as f32 + 5.0, b.x1 as f32 - 8.0];
            // sessions that commute to the tree's rim (drawn by the tree) leave the bed's own bees
            let com = self.tree_data.sessions.iter().take(3).filter(|s| s.2.map(|x| x >= b.x0 && x <= b.x1).unwrap_or(false)).count() as u32;
            // v2 trails: so do the sessions that fly their work
            let com = com + if b.lift == 0 { self.trails.count_live(&b.name) as u32 } else { 0 };
            let (fly_n, rest_n) = (b.bees_fly.saturating_sub(com), b.bees_rest.saturating_sub(com.saturating_sub(b.bees_fly)));
            let flying = if c.ld == 0 { 0 } else { fly_n };
            let resting = rest_n + (fly_n - flying);
            // v2: sessions that need the user take their bee out of the loop (resting ones first)
            let n_call = b.calls.len() as u32;
            let from_rest = n_call.min(resting.min(4));
            let (resting, flying) = (resting - from_rest, flying.min(3).saturating_sub(n_call - from_rest));
            let cx = (b.x0 + b.x1) as f32 / 2.0;
            let amp = (((b.x1 - b.x0) as f32) / 2.0 - 4.0).clamp(4.0, 34.0);
            let loop_at = |k: u32| -> (f32, f32) {
                let kf = k as f64;
                // speeds are capped at ~11 px/s so motion steps one pixel per 12 fps frame
                let (x, y) = match c.ld {
                    1 => {
                        let f = (0.8f32).min(11.0 / amp) as f64;
                        (cx + s(t * f + kf * 2.1) * amp, self.sk(17.0) + s(t * 0.6 + kf * 1.3) * 3.0 + kf as f32 * 3.0)
                    }
                    2 => {
                        let f = (0.45f32).min(9.0 / amp) as f64;
                        (cx + s(t * f + kf * 2.1) * amp * 0.9, self.sk(23.0) + s(t * 0.5 + kf) * 1.5)
                    }
                    _ => {
                        let f = (1.6f32).min(11.0 / amp) as f64;
                        (cx + s(t * f + kf * 2.1) * amp, self.sk(12.0) + s(t * 0.9 + kf) * 2.0)
                    }
                };
                (x, y.min(topb - 9.0).max(1.0))
            };
            let (mut nw, mut ny) = (0, 0);
            for (i, call) in b.calls.iter().enumerate() {
                let i = i as u32;
                let from = if i < from_rest || c.ld == 0 { (rest_spots[((resting + i) as usize).min(3)], gy - 3.0) } else { loop_at(flying + i - from_rest) };
                let from = self.trails.last_of(&call.sid).unwrap_or(from); // v2 trails
                let k = if call.state == crate::tokens::AgentState::Waiting { &mut nw } else { &mut ny };
                let to = super::bees::spot(call.state, *k, b.x0, b.x1, gy);
                *k += 1;
                let outward = if to.0 < cx { -1.0 } else { 1.0 };
                super::bees::draw(cv, call, super::bees::place(call, from, to, t), outward, t);
            }
            // v2 trails: working bees fly what their session is doing
            if b.lift == 0 {
                let sp = self.trail_spots(b, cv);
                let calls = &b.calls;
                super::trails::draw_bed(cv, &self.trails, &b.name, &sp, t, |sid| calls.iter().any(|c| c.sid == sid));
                super::trails::draw_homing(cv, &self.trails, &b.name, &sp, t);
            }
            // slots 0.. fly, the rest rest; a resting bee keeps its spot whatever flies (slot
            // n-1 sits on spot 0)
            let (fl, rs) = (flying.min(3), resting.min(4));
            let n = fl + rs;
            for j in 0..n {
                let path = if j < fl { loop_at(j) } else { (rest_spots[(n - 1 - j).min(3) as usize], gy - 3.0) };
                let a = life.see(super::motion::key(&[b.name.as_bytes(), &j.to_le_bytes()]), (path.0, path.1, j < fl));
                if a.fresh && !snapped {
                    // a newcomer flies in from above
                    a.glide = super::motion::Glide::start_at((path.0, path.1 - 14.0), t, frame);
                }
                let (x, y) = a.glide.at(path, t, frame, if j < fl { 12.0 } else { 0.0 });
                let settled = a.glide.settled();
                let pr = a.presence();
                self.bee_a(cv, x, y, j < fl || !settled, t, pr);
                if j < fl && settled && c.ld == 3 {
                    let kf = j as f64;
                    cv.pa(x + 1.0, y + 1.0, WATER, pr);
                    let u = frac(t * 0.9 + kf * 0.5);
                    let dy = y + 2.0 + u * 14.0;
                    if dy < topb - 8.0 {
                        cv.pa(x + 1.0, dy, WATER2, pr);
                    } else {
                        cv.pa(x + 1.0, topb - 9.0 - (u - 0.6) * 8.0, WHT, 0.6 * (1.0 - u) * pr);
                    }
                }
            }
        }
        life.end();
        // bees whose session ended (or whose bed is gone) fly up and away
        for a in life.leaving() {
            let (px, py, _) = a.p;
            let (x, y) = a.glide.at((px, py - 14.0), t, frame, 0.0);
            self.bee_a(cv, x, y, true, t, a.presence());
        }
        self.bees = life;
    }

    fn bee_a(&self, cv: &mut Canvas, x: f32, y: f32, fly: bool, t: f64, a: f32) {
        let (x, y) = (x.round(), y.round());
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
    }

    // v2 trails: where a bed's working bees fly to
    fn trail_spots(&self, b: &Bed, cv: &Canvas) -> super::trails::Spots {
        let gy = self.gy as f32;
        let crown = self.tree.library().unwrap_or([(self.tree.crown_x0() + 10.0, gy - 30.0); 3]);
        // the bed's own leaves, nearest the tree first (for a crown too far for quick trips)
        let n = b.sprouts.len();
        let near = |k: usize| match n.checked_sub(1 + k) {
            Some(i) => (b.sprouts[i].x as f32 + 2.0 + 6.0 * (k % 2) as f32, gy - 18.0 - b.lift as f32),
            None => (b.x1 as f32 - 6.0 - 7.0 * k as f32, gy - 16.0),
        };
        let mut sp = super::trails::Spots { gy, x0: b.x0 as f32, x1: b.x1 as f32, leaves: crown, sky_y: (2 * cv.pyr) as f32 + 3.0 };
        sp.leaves = super::trails::pick_leaves(crown, [near(0), near(1), near(2)], sp.zone());
        sp
    }

    // v2 trails: faint silk threads from a session's bed post to the sprouts of the runs it
    // started (drawn under the bees)
    fn draw_silk(&self, cv: &mut Canvas, si: &SceneIn) {
        for (n, (short, key, fy_key)) in self.trails.links.iter().enumerate().take(super::trails::MAX_THREADS) {
            let Some(f) = self.trails.flights.iter().find(|f| super::trails::same_session(&f.sid, short)) else { continue };
            let Some(b) = si.beds.iter().find(|b| b.name == f.project && b.lift == 0) else { continue };
            // tied to the sprout's stem tip (where it was last frame: the silk hangs behind), if
            // that sprout is on show
            if !si.beds.iter().any(|b| b.sprouts.iter().any(|s| &s.key == key)) {
                continue;
            }
            let (Some(&tx), Some(&fy)) = (self.last_bed_x.get(key), self.last_bed_x.get(fy_key)) else { continue };
            let k = self.trails.flights.iter().filter(|g| g.project == f.project).position(|g| g.sid == f.sid).unwrap_or(0);
            let (hx, hy) = self.trail_spots(b, cv).home(k);
            super::trails::silk(cv, (hx + 1.0, hy + 1.0), (tx as f32, fy as f32), f.ph + n as f64 * 0.31, si.t);
        }
    }

    /// `x`: where it stands this frame (it glides or burrows to `sp.x`); `cap`: how far out of
    /// the soil it may be (an exit sinks it, a burrow sinks then raises it)
    #[allow(clippy::too_many_arguments)]
    fn draw_sprout(&mut self, cv: &mut Canvas, sp: &Sprout, c: &Ctx, lift: i32, x: i32, cap: f32) {
        let t = c.t;
        let a = self.anims.get(&sp.key).cloned().unwrap_or_default();
        let vh = if matches!(sp.st, St::Run | St::Stall) { sp.health } else { crate::progress::Health::Unknown };
        let vl = self.vitals.look(&sp.key, vh, t);
        let gy = self.gy - lift; // a terrace sprout stands on its own, higher ground line
        let gyf = gy as f32;
        let i = sp.i;
        let ifl = i as f64;
        let ld = c.ld;
        let mut st = sp.st;
        let mut frac_ = sp.frac;
        let mut bloom = 3;
        // finishing: grow quickly through remaining stages, then unfold the flower
        if let Some((f0, p0)) = a.finish {
            let u = (t - f0) as f32;
            if u < 1.0 {
                st = St::Run;
                frac_ = p0 + (0.999 - p0) * eio(u);
            } else if u < 1.64 {
                bloom = (1 + ((u - 1.08) / 0.56 * 3.0).floor().max(-1.0) as i32).clamp(0, 3);
            }
        }
        let wilt = match (st, a.wilt) {
            (St::Dead, Some(w0)) => ease(((t - w0) / 0.95) as f32),
            (St::Dead, None) => 1.0,
            _ => 0.0,
        };
        let done = st == St::Done;
        let sleep = st == St::Stall;
        let dead = st == St::Dead;
        let hot = ld == 3 && !done && !dead;
        let bx = x as f32;
        let cx = bx + 5.0;
        let tt = gyf - 10.0;
        let hh = c.hh;
        let night = c.night;
        let stage = if done {
            5
        } else if frac_ < 0.05 {
            0
        } else if frac_ < 0.3 {
            1
        } else if frac_ < 0.6 {
            2
        } else if frac_ < 0.9 {
            3
        } else {
            4
        };
        let dl: f32 = if self.sunx < cx { -1.0 } else { 1.0 };
        let ph = self.phase;
        let rim = if night {
            SKYBLUE
        } else if ph == "dusk" || ph == "dawn" {
            YEL
        } else {
            hex(0xFFF4D6)
        };
        let rim_a = (if night {
            0.22
        } else if ph == "day" {
            0.3
        } else {
            0.42
        }) * (1.0 - hh);
        let mut body = BODY;
        let m2 = cl(c.mem - 1.0);
        body = mix(body, hex(0xBA7517), 0.3 * m2);
        if !done && !dead {
            body = mix(body, hex(0xF0997B), c.hw * 0.2 + hh * 0.2);
        }
        if dead {
            body = mix(mix(BODY, DIM, 0.6 * wilt), hex(0xBA7517), 0.1 * wilt);
        }
        // (a wilting sick sprout greys out from its pallor, not from green)
        body = vl.body(body);
        if night {
            body = mix(body, hex(0x26215C), 0.2 * (1.0 - hh));
        }
        let hi = mix(body, WHITE, 0.45);
        let sh = mix(body, MOUTH, 0.28);
        let so = -dl * if ph == "day" { 1.0 } else { 3.0 };

        // rising out of the soil (plant / startup pop-in), hop, breeze impulse
        let mut rise = 1.0f32;
        if let Some(p0) = a.plant {
            let u = (t - p0) as f32;
            if u < 0.56 {
                // seed falling, faster as it goes
                let k = cl(u / 0.56);
                let sy = 2.0 + (gyf - 4.0) * k * k;
                cv.p(cx - 1.0, sy, hex(0x854F0B));
                cv.p(cx, sy, hex(0x854F0B));
                cv.p(cx - 1.0, sy - 1.0, hex(0xBA7517));
                rise = 0.0;
            } else if u < 0.70 {
                rise = 0.0;
                if u < 0.62 && !self.parts.iter().any(|p| matches!(p.kind, PKind::Dust(..)) && (p.x - cx).abs() < 1.0) {
                    for k in [-1.0, 1.0] {
                        for m in [1.0, 2.0] {
                            self.parts.push(Particle { t0: p0 + 0.56, dur: 0.38, x: cx, y: gyf - 1.0, kind: PKind::Dust(k, m) });
                        }
                    }
                }
            } else if u < 1.70 {
                // (out of `DEPTH` px of soil, eased: under a pixel a frame at the burst rate)
                rise = super::motion::ease((u - 0.70) / 1.0);
            }
        }
        if let Some(p0) = a.popin {
            let u = (t - p0) as f32;
            if u < 0.0 {
                rise = 0.0;
            } else if u < POPIN {
                rise = rise.min(super::motion::ease(u / POPIN));
            }
        }
        let mut hop = 0.0;
        if let Some(h0) = a.hop {
            let u = ((t - h0) / 0.28) as f32;
            if (0.0..1.0).contains(&u) {
                hop = (PI * u).sin() * 1.5;
            }
        }
        if let Some((f0, _)) = a.finish {
            let u = ((t - f0 - 1.64) / 0.32) as f32;
            if (0.0..1.0).contains(&u) {
                hop = (PI * u).sin() * 2.0;
            }
        }
        hop = f32::max(hop, vl.hop());
        let mut imp = 0.0;
        if let Some(i0) = a.imp {
            let u = ((t - i0) / 0.52) as f32;
            if (0.0..1.0).contains(&u) {
                imp = (PI * u).sin() * 1.8;
            }
        }
        rise = rise.min(cap);
        if rise <= 0.0 {
            return;
        }
        // (deep enough to bury the whole sprite, leaves and flower too: nothing sticks out of
        // the soil to pop in or out)
        let sink = jsround((1.0 - rise) * DEPTH);
        let yo = -jsround(hop);

        // ground: contact shadow, fallen petals
        if rise >= 1.0 && hop == 0.0 {
            for k in -1..12 {
                cv.pa(bx + k as f32 + so, gyf, BLACK, if !(0..=10).contains(&k) { 0.1 } else { 0.22 });
            }
            for k in 2..9 {
                cv.pa(bx + k as f32 + so, gyf + 1.0, BLACK, 0.09);
            }
        }
        if done && bloom >= 3 {
            cv.pa(bx + 1.0, gyf, PET2, 0.9);
            cv.pa(bx + 10.0, gyf + 1.0, PET, 0.85);
        }

        cv.oy = sink + yo;
        cv.clip_y = gy;
        // outline + body
        for y in -1..10 {
            for x in -1..12 {
                if is_b(x, y) {
                    continue;
                }
                let o = is_b(x - 1, y) || is_b(x + 1, y) || is_b(x, y - 1) || is_b(x, y + 1);
                if o && y < 9 {
                    cv.pa(bx + x as f32, tt + y as f32, hex(0x0a0d08), 0.2 + 0.15 * hh);
                }
            }
        }
        for (ry, row) in BODYMAP.iter().enumerate() {
            for (rx, ch) in row.bytes().enumerate() {
                if ch == b'.' {
                    continue;
                }
                let (rxi, ryi) = (rx as i32, ry as i32);
                let mut col = match ch {
                    b'b' => body,
                    b'w' => hi,
                    b's' => sh,
                    _ => {
                        if dead {
                            mix(STEM, FAINT, wilt)
                        } else {
                            STEM
                        }
                    }
                };
                if ch != b'f' {
                    if !is_b(rxi + dl as i32, ryi) {
                        col = mix(col, rim, rim_a);
                    }
                    if hh > 0.0 {
                        if !is_b(rxi, ryi + 1) || ryi >= 7 {
                            col = mix(col, RED, 0.32 * hh);
                        }
                        if !is_b(rxi, ryi - 1) {
                            col = mix(col, BLACK, 0.15 * hh);
                        }
                    }
                }
                cv.p(bx + rx as f32, tt + ry as f32, col);
            }
        }
        // soft corners
        for y in 0..9 {
            for x in 0..11 {
                if is_b(x, y) {
                    continue;
                }
                if (is_b(x - 1, y) || is_b(x + 1, y)) && (is_b(x, y - 1) || is_b(x, y + 1)) {
                    cv.pa(bx + x as f32, tt + y as f32, body, 0.33);
                }
            }
        }
        // arms
        let arm = |p: &str| -> [(f32, f32); 2] {
            match p {
                "up" => [(-1.0, 4.0), (-2.0, 3.0)],
                "out" => [(-1.0, 5.0), (-2.0, 5.0)],
                "head" => [(-1.0, 2.0), (0.0, 1.0)],
                _ => [(-1.0, 6.0), (-1.0, 7.0)],
            }
        };
        let phs = |per: f64| ((t + ifl * 0.37) / per).floor() as i64 % 2 == 1;
        let (mut pl, mut pr) = ("down", "down");
        if dead || sleep {
        } else if done {
            if (t + ifl * 1.3) % 4.0 < 0.5 {
                pl = "up";
                pr = "up";
            }
        } else if ld == 0 {
            pl = "head";
            pr = "head";
        } else if ld == 1 {
            let a = phs(0.6);
            pl = if a { "out" } else { "down" };
            pr = if a { "down" } else { "out" };
        } else if ld == 2 {
            pr = if phs(0.3) { "up" } else { "out" };
        } else {
            let a = phs(0.25);
            pl = if a { "up" } else { "out" };
            pr = if a { "out" } else { "up" };
        }
        let ac = if dead {
            mix(LEAF, DIM, 0.6)
        } else if hot {
            mix(LEAF, hex(0xBA7517), 0.5)
        } else {
            LEAF
        };
        for (p, sgn) in [(pl, -1.0f32), (pr, 1.0)] {
            for (j, (dx, dy)) in arm(p).iter().enumerate() {
                let x = if sgn < 0.0 { bx + dx } else { bx + 10.0 - dx };
                cv.p(x, tt + dy, if j == 1 { mix(ac, TIP, 0.4) } else { ac });
            }
        }
        // face
        let m = MOUTH;
        let e = |cv: &mut Canvas, x: f32, y: f32, col: Rgb| cv.p(bx + x, tt + y, col);
        let ea = |cv: &mut Canvas, x: f32, y: f32, col: Rgb, al: f32| cv.pa(bx + x, tt + y, col, al);
        let eye3 = |cv: &mut Canvas, x0: f32, rows: &[&str], col: Rgb, col2: Rgb| {
            for (ry, row) in rows.iter().enumerate() {
                for (k, ch) in row.bytes().enumerate() {
                    if ch == b'd' {
                        cv.p(bx + x0 + k as f32, tt + 3.0 + ry as f32, col);
                    } else if ch == b'w' {
                        cv.p(bx + x0 + k as f32, tt + 3.0 + ry as f32, col2);
                    }
                }
            }
        };
        let open_eye = |cv: &mut Canvas, x0: f32, half: bool| {
            if !half {
                cv.p(bx + x0, tt + 3.0, WHT);
                cv.p(bx + x0 + 1.0, tt + 3.0, EYE);
            }
            for ry in 4..6 {
                cv.p(bx + x0, tt + ry as f32, if ry == 4 && half { WHT } else { EYE });
                cv.p(bx + x0 + 1.0, tt + ry as f32, EYE);
            }
        };
        let bp = (t + ifl * 1.7) % 5.3;
        let half = bp < 0.09 || (0.19..0.28).contains(&bp);
        let shut = (0.09..0.19).contains(&bp) || (t - c.change_t < 0.22 && !done && !dead && !sleep);
        if !dead {
            let bl = if done || ld == 0 { BLUSH } else { mix(body, BLUSH, 0.5 + 0.1 * s(t * 1.3 + ifl)) };
            e(cv, 1.0, 6.0, bl);
            e(cv, 9.0, 6.0, bl);
        }
        let look = match self.attn {
            Some((x, until)) if t < until => x,
            _ => self.sunx,
        };
        if dead {
            eye3(cv, 2.0, &["d.d", ".d.", "d.d"], hex(0x444441), WHT);
            eye3(cv, 6.0, &["d.d", ".d.", "d.d"], hex(0x444441), WHT);
            for x in [4.0, 5.0, 6.0] {
                e(cv, x, 7.0, FAINT);
            }
        } else if sleep {
            eye3(cv, 2.0, &["...", "ddd"], EYE, WHT);
            eye3(cv, 6.0, &["...", "ddd"], EYE, WHT);
            e(cv, 5.0, 7.0, m);
            let u = 0.5 + 0.5 * s(t * 1.8 + ifl);
            ea(cv, 6.0, 6.0, SKYBLUE, 0.9);
            if u > 0.5 {
                ea(cv, 7.0, 6.0, SKYBLUE, 0.85);
                ea(cv, 6.0, 5.0, SKYBLUE, 0.85);
                ea(cv, 7.0, 5.0, hex(0xE6F1FB), 0.9);
            }
            // z's float up (text cells, so they step a cell at a time and hold)
            for k in 0..2 {
                let v = frac(t * 0.45 + k as f64 * 0.5);
                let px_x = bx + 11.0 + v * 2.0;
                let px_y = tt - 1.0 - v * 6.0 + cv.oy as f32;
                cv.text_px(px_x, px_y, if k == 0 { "z" } else { "Z" }, SKYBLUE, (1.0 - v) * 0.95);
            }
        } else if done {
            for x in 2..=8 {
                e(cv, x as f32, 1.0, SHADE);
            }
            e(cv, 3.0, 1.0, FAINT);
            e(cv, 7.0, 1.0, FAINT);
            eye3(cv, 2.0, &[".d.", "d.d"], EYE, WHT);
            eye3(cv, 6.0, &[".d.", "d.d"], EYE, WHT);
            for x in [4.0, 5.0, 6.0] {
                e(cv, x, 6.0, m);
            }
            e(cv, 4.0, 7.0, m);
            e(cv, 5.0, 7.0, BLUSH);
            e(cv, 6.0, 7.0, m);
        } else if shut {
            eye3(cv, 2.0, &["...", "ddd"], EYE, WHT);
            eye3(cv, 6.0, &["...", "ddd"], EYE, WHT);
            e(cv, 5.0, 7.0, m);
        } else if vl.face() {
            super::vitals::face(cv, bx, tt, body, &vl, t, ifl);
        } else if ld == 0 {
            for x in 1..=9 {
                e(cv, x as f32, 3.0, SHADE);
            }
            for x in [1, 2, 3, 4, 6, 7, 8, 9] {
                e(cv, x as f32, 4.0, SHADE);
            }
            e(cv, 2.0, 3.0, mix(FAINT, rim, 0.4));
            e(cv, 7.0, 3.0, mix(FAINT, rim, 0.4));
            e(cv, 5.0, 7.0, m);
            e(cv, 6.0, 7.0, m);
            e(cv, 7.0, 6.0, m);
            if (i * 1000.0) as i64 % 3 == 1 {
                let v = frac(t * 0.35);
                if v < 0.8 {
                    let py = tt - 1.0 - v * 7.0 + cv.oy as f32;
                    cv.text_px(bx + 12.0 + v * 2.0, py, "♪", TX, 1.0 - v / 0.8);
                }
            }
        } else if ld == 1 {
            let lo = if look < cx - 8.0 {
                -1.0
            } else if look > cx + 8.0 {
                1.0
            } else {
                0.0
            };
            open_eye(cv, 2.0 + lo, half);
            open_eye(cv, 7.0 + lo, half);
            e(cv, 4.0, 6.0, m);
            e(cv, 5.0, 7.0, m);
            e(cv, 6.0, 6.0, m);
        } else if ld == 2 {
            eye3(cv, 2.0, &["d..", ".d.", "d.."], EYE, WHT);
            eye3(cv, 6.0, &["..d", ".d.", "..d"], EYE, WHT);
            for (x, y) in [(3.0, 7.0), (4.0, 6.0), (5.0, 7.0), (6.0, 6.0), (7.0, 7.0)] {
                e(cv, x, y, m);
            }
            e(cv, 10.0, 0.0, hex(0xE6F1FB));
            e(cv, 10.0, 1.0, SKYBLUE);
            e(cv, 11.0, 1.0, WATER2);
        } else {
            eye3(cv, 2.0, &["www", "wdw", "www"], EYE, WHT);
            eye3(cv, 6.0, &["www", "wdw", "www"], EYE, WHT);
            for (x, y) in [(4.0, 6.0), (5.0, 6.0), (6.0, 6.0), (4.0, 7.0), (6.0, 7.0), (4.0, 8.0), (5.0, 8.0), (6.0, 8.0)] {
                e(cv, x, y, hex(0x501313));
            }
            e(cv, 5.0, 7.0, BLUSH);
            let k = frac(t * 1.6 + ifl * 0.3);
            ea(cv, 3.0, 6.0 + k * 3.0, WATER2, 1.0 - k * 0.5);
            ea(cv, 7.0, 6.0 + k * 3.0, WATER2, 1.0 - k * 0.5);
        }
        if !done && !dead && !sleep {
            super::vitals::marks(cv, bx, tt, body, &vl);
        }
        if ld >= 2 && !done && !dead && !sleep {
            for sg in [-1.0f32, 1.0] {
                let u = frac(t * 1.1 + ifl * 0.3 + if sg > 0.0 { 0.5 } else { 0.0 });
                let x = if sg < 0.0 { -1.0 - u * 3.0 } else { 11.0 + u * 3.0 };
                ea(cv, x, 2.0 - (u * PI).sin() * 2.0 + u * 1.5, WATER2, 1.0 - u);
            }
        }
        // stem, leaves, bud, flower
        let h = HOF[stage as usize];
        if dead {
            let sc = mix(STEM, hex(0x854F0B), wilt);
            let lc = mix(vl.leaves(LEAF, TIP).0, hex(0x854F0B), wilt);
            let fr = if wilt < 0.35 {
                0
            } else if wilt < 0.7 {
                1
            } else {
                2
            };
            let paths: [&[(f32, f32)]; 3] = [
                &[(0.0, -1.0), (0.0, -2.0), (0.0, -3.0)],
                &[(0.0, -1.0), (1.0, -2.0), (1.0, -3.0), (2.0, -3.0)],
                &[(0.0, -1.0), (1.0, -2.0), (2.0, -2.0), (3.0, -1.0)],
            ];
            let pp = paths[fr];
            for (a_, b_) in pp {
                cv.p(cx + a_, tt + b_, sc);
            }
            let (ex, ey) = pp[pp.len() - 1];
            cv.p(cx + ex + 1.0, tt + ey + if fr == 2 { 1.0 } else { 0.0 }, mix(BLUSH, hex(0x854F0B), 0.7));
            if fr == 0 {
                cv.p(cx - 1.0, tt - 3.0, lc);
                cv.p(cx - 2.0, tt - 2.0, lc);
                cv.p(cx + 1.0, tt - 3.0, lc);
                cv.p(cx + 2.0, tt - 2.0, lc);
            }
            cv.oy = 0;
            cv.clip_y = i32::MAX;
            if fr == 2 {
                cv.p(bx - 2.0, gyf - 1.0, hex(0xBA7517));
                cv.p(bx + 12.0, gyf - 1.0, hex(0x854F0B));
            }
            return;
        }
        let sw_at = |tt_: f64| -> f32 {
            match ld {
                0 => s(tt_ * 0.8 + ifl) * 0.6,
                1 => s(tt_ * 1.6 + ifl * 0.8) * 1.1,
                2 => s(tt_ * 1.1 + ifl) * 0.5,
                _ => 0.0,
            }
        };
        let slow = if sleep { 0.3 } else { 1.0 } * vl.sway();
        let sw = sw_at(t) * slow + imp;
        let swl = sw_at(t - 0.28) * slow + imp * 0.7;
        let droop = (ld >= 2 || c.mem >= 0.75 || vl.droop()) && !done;
        let mut lc = mix(LEAF, hex(0xBA7517), 0.45 * m2);
        let mut tc = mix(TIP, YEL, 0.4 * m2);
        if ld == 2 && !done {
            lc = mix(lc, hex(0xBA7517), 0.2);
        }
        // L-BFGS phase: leaves fade to teal
        let mut phx = if sp.lbfgs { 1.0 } else { 0.0 };
        if let Some(p0) = a.phase {
            let u = ((t - p0) / 0.6) as f32;
            if u < 1.0 {
                phx = if sp.lbfgs { eio(u) } else { 1.0 - eio(u) };
            }
        }
        lc = mix(lc, TEAL, phx);
        tc = mix(tc, TEAL2, phx);
        (lc, tc) = vl.leaves(lc, tc);
        if hot {
            lc = hex(0x412402);
            tc = SHADE;
        }
        let stc = if hot { SHADE } else { STEM };
        let hf = h.max(1) as f32;
        let sx_at = |k: i32| cx + (sw * k as f32 / hf).round();
        let sx_l = |k: i32| cx + (swl * k as f32 / hf).round();
        if h == 0 {
            cv.p(cx, tt - 1.0, TIP);
        } else {
            for k in 1..=h {
                cv.p(sx_at(k), tt - k as f32, stc);
            }
            let leaf = |cv: &mut Canvas, k: i32, sg: f32| {
                let x = sx_at(k);
                let xl = sx_l(k);
                let y = tt - k as f32;
                // big leaves; they taper: the lower pair of a tall sprout is a medium 2-px blade
                let big = !(k == 2 && h > 3);
                let under = mix(lc, BLACK, 0.18);
                if big {
                    // big: a 4-px blade, 3 px deep at its widest, light upper edge, darker underside
                    let edge = mix(lc, rim, if sg == dl { rim_a * 0.8 } else { 0.0 });
                    let hi = mix(lc, WHITE, 0.12);
                    if droop {
                        cv.p(x + sg, y, lc);
                        cv.p(x + 2.0 * sg, y, edge);
                        cv.p(x + 3.0 * sg, y, hi);
                        cv.p(x + sg, y + 1.0, under);
                        cv.p(x + 2.0 * sg, y + 1.0, lc);
                        cv.p(x + 3.0 * sg, y + 1.0, lc);
                        cv.p(xl + 4.0 * sg, y + 2.0, tc);
                        cv.p(x + 3.0 * sg, y + 2.0, under);
                    } else {
                        cv.p(x + sg, y, lc);
                        cv.p(x + 2.0 * sg, y, under);
                        cv.p(x + 3.0 * sg, y, under);
                        cv.p(x + sg, y - 1.0, lc);
                        cv.p(x + 2.0 * sg, y - 1.0, lc);
                        cv.p(x + 3.0 * sg, y - 1.0, lc);
                        cv.p(x + 2.0 * sg, y - 2.0, edge);
                        cv.p(x + 3.0 * sg, y - 2.0, hi);
                        cv.p(xl + 4.0 * sg, y - 2.0, tc);
                    }
                } else if droop {
                    cv.p(x + sg, y, lc);
                    cv.p(x + 2.0 * sg, y, lc);
                    cv.p(xl + 3.0 * sg, y + 1.0, tc);
                    cv.p(x + 2.0 * sg, y + 1.0, under);
                } else {
                    cv.p(x + sg, y, lc);
                    cv.p(x + 2.0 * sg, y - 1.0, mix(lc, rim, if sg == dl { rim_a * 0.6 } else { 0.0 }));
                    cv.p(xl + 3.0 * sg, y - 1.0, tc);
                    // a 2-px blade: a darker underside below the upper edge
                    cv.p(x + 2.0 * sg, y, under);
                    cv.p(xl + 3.0 * sg, y, mix(under, tc, 0.35));
                }
            };
            match stage {
                1 => leaf(cv, h, 1.0),
                2 => {
                    leaf(cv, h, -1.0);
                    leaf(cv, h, 1.0)
                }
                _ => {
                    leaf(cv, 2, -1.0);
                    leaf(cv, 2, 1.0);
                    leaf(cv, h, -1.0);
                    leaf(cv, h, 1.0)
                }
            }
            let tx = sx_at(h);
            let fy = tt - h as f32 - 2.0;
            let show_bud = (stage == 4 && !hot) || (stage == 5 && bloom == 0);
            if show_bud {
                cv.p(tx, tt - h as f32 - 1.0, BLUSH);
                cv.p(tx, fy, mix(BLUSH, WHITE, 0.25));
            }
            if stage == 5 && bloom >= 1 {
                cv.p(tx, fy, CTR);
                cv.p(tx, fy - 1.0, PET);
                cv.p(tx, fy + 1.0, PET);
                if bloom >= 2 {
                    cv.p(tx - 1.0, fy, PET);
                    cv.p(tx + 1.0, fy, PET);
                }
                if bloom >= 3 {
                    for (j, (a_, b_)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().enumerate() {
                        cv.pa(tx + a_, fy + b_, PET2, 0.8 + 0.2 * s(t * 2.0 + ifl + j as f64));
                    }
                    // finished: a warm halo behind the bloom and a sparkle that twinkles around it,
                    // so a done sprout reads at a glance on any sky (day, night or the hellscape)
                    let glow = if night { hex(0xFFE9A8) } else { YEL };
                    for (dx, dy) in [
                        (-2.0, 0.0),
                        (2.0, 0.0),
                        (0.0, -2.0),
                        (0.0, 2.0),
                        (-2.0, -1.0),
                        (2.0, -1.0),
                        (-2.0, 1.0),
                        (2.0, 1.0),
                        (-1.0, -2.0),
                        (1.0, -2.0),
                        (-1.0, 2.0),
                        (1.0, 2.0),
                    ] {
                        cv.pa(tx + dx, fy + dy, glow, 0.4 + 0.1 * s(t * 1.6 + ifl));
                    }
                    let per = 2.8;
                    let cyc = ((t + ifl * 0.9) / per).floor();
                    let u = (((t + ifl * 0.9) / per) - cyc) as f32;
                    if u < 0.7 {
                        let k = (u / 0.7 * std::f32::consts::PI).sin(); // 0 → 1 → 0
                        let spots = [(3.0, -3.0), (-3.0, -2.0), (2.0, -5.0), (-2.0, -5.0)];
                        let (ox, oy) = spots[(cyc as i64).rem_euclid(4) as usize];
                        let (px, py) = (tx + ox, fy + oy);
                        cv.pa(px, py, WHITE, 0.55 + 0.45 * k);
                        if k > 0.45 {
                            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                                cv.pa(px + dx, py + dy, glow, 0.85 * k);
                            }
                        }
                    }
                }
            }
            self.last_bed_x.insert(sp.key.clone(), tx as i32);
            self.last_bed_x.insert(format!("{}#fy", sp.key), (fy + cv.oy as f32) as i32);
        }
        if hot {
            self.flames(cv, cx, tt - 1.0, i * 7.0, 1.0, t);
            self.smoke(cv, cx, tt - 10.0, i * 7.0, t);
        }
        cv.oy = 0;
        cv.clip_y = i32::MAX;
    }

    fn draw_particles(&self, cv: &mut Canvas, c: &Ctx) {
        let gy = self.gy as f32;
        for p in &self.parts {
            let u = ((c.t - p.t0) as f32 / p.dur).clamp(0.0, 1.0);
            if c.t < p.t0 {
                continue;
            }
            match p.kind {
                PKind::Dust(k, m) => cv.pa(p.x + k * m * u * 2.4, gy - 1.0 - (PI * u).sin() * m, hex(0x9a7a52), 1.0 - u),
                PKind::Sparkle(k) => cv.pa(p.x + k * (1.0 + u * 3.0), p.y - u * 3.0, TX, 1.0 - u),
                PKind::Petal(k) => cv.pa(
                    p.x + u * (10.0 + k * 3.0) + (u * 8.0 + k).sin() * 1.2,
                    p.y - u * (9.0 + k * 2.0),
                    if k as i32 % 2 == 1 { PET } else { PET2 },
                    1.0 - u * u,
                ),
                // (it settles on the soil and fades there)
                PKind::Leaf => cv.pa(p.x + u * 5.0 + (u * 9.0).sin() * 1.6, p.y + (gy - 1.0 - p.y) * u, hex(0xBA7517), 1.0 - tree_smooth(0.8, 1.0, u)),
            }
        }
    }

    fn draw_butterfly(&mut self, cv: &mut Canvas, si: &SceneIn, c: &Ctx) {
        let t = c.t;
        let Some(bf) = self.bfly.as_mut() else { return };
        if t < bf.t0 {
            return;
        }
        let tx = *self.last_bed_x.get(&bf.key).unwrap_or(&(self.w / 2)) as f32;
        let ty = *self.last_bed_x.get(&format!("{}#fy", bf.key)).unwrap_or(&(self.gy - 20)) as f32 - 2.0;
        let dur = 4.0;
        let u = ((t - bf.t0) / dur) as f32;
        // motion: when its sprout leaves the garden it flies off (up and out to the left)
        if bf.left.is_none() && !si.beds.iter().any(|b| b.sprouts.iter().any(|s| s.key == bf.key)) {
            bf.left = Some((t, tx, ty));
        }
        if let Some((l0, x0, y0)) = bf.left {
            let v = ((t - l0) / 3.2) as f32;
            if v >= 1.0 {
                self.bfly = None;
                return;
            }
            let e = eio(v);
            let (x, y) = (x0 - 46.0 * e, y0 - 16.0 * e + s(t * 6.0) * 0.8);
            let a = 1.0 - tree_smooth(0.6, 1.0, v);
            let open = (t * 5.0).floor() as i64 % 2 == 0;
            let br = hex(0x412402);
            cv.pa(x, y, br, a);
            cv.pa(x, y + 1.0, br, a);
            let wing: &[(f32, f32)] =
                if open { &[(-1.0, 0.0), (-2.0, -1.0), (-2.0, 0.0), (1.0, 0.0), (2.0, -1.0), (2.0, 0.0)] } else { &[(-1.0, -1.0), (1.0, -1.0)] };
            for (dx, dy) in wing {
                cv.pa(x + dx, y + dy, ORG, a);
            }
            return;
        }
        let landed = u >= 1.0;
        let (x, y) = if landed {
            (tx, ty)
        } else {
            let k = eio(u);
            let v = 1.0 - k;
            let x = v * v * v * bf.sx + 3.0 * v * v * k * (bf.sx + 40.0) + 3.0 * v * k * k * (tx - 25.0) + k * k * k * tx;
            let y = v * v * v * bf.sy + 3.0 * v * v * k * 3.0 + 3.0 * v * k * k * 6.0 + k * k * k * ty + s(t * 6.0) * 0.8 * (1.0 - k);
            (x, y)
        };
        let open = if landed { (t % 2.8) > 0.25 } else { (t * 5.0).floor() as i64 % 2 == 0 };
        let br = hex(0x412402);
        cv.p(x, y, br);
        cv.p(x, y + 1.0, br);
        if open {
            for (a, b) in [(-1.0, 0.0), (-2.0, -1.0), (-2.0, 0.0), (1.0, 0.0), (2.0, -1.0), (2.0, 0.0)] {
                cv.p(x + a, y + b, ORG);
            }
            cv.p(x - 1.0, y + 1.0, YEL);
            cv.p(x + 1.0, y + 1.0, YEL);
        } else {
            cv.p(x - 1.0, y - 1.0, ORG);
            cv.p(x + 1.0, y - 1.0, ORG);
        }
    }

    /// The Disk view's panel: the whole Guardian Tree, fitted to the canvas, in front of the
    /// garden's backdrop for the current state, kept quiet: the sky by the hour (stars at
    /// night) with one far mountain range, the warm haze when busy or sweaty, the hell sky,
    /// ridges, flame wall, tall flames, smoke and embers when on fire, and the soil of the
    /// memory state. `heat` and `mem` are the eased values, so a change of level crossfades.
    /// The static layers are cached per state and size; only the flames, embers and stars move.
    #[allow(clippy::too_many_arguments)] // one argument per input of the scene
    pub fn draw_tower_scene(&mut self, cv: &mut Canvas, t: f64, hour: f64, disk: f32, disk_low: f32, heat: f32, mem: f32) {
        let (w, h) = (cv.w, cv.h);
        // the whole tree, fitted to the panel (its own geometry at that size, crown to roots)
        let (gy, ax) = self.closeup.fit(w, h, disk_low > 0.5);
        let (t0, t1, ph) = sky_colors(hour);
        let night = ph == "night";
        let (hh, hw) = (cl(heat - 2.0), cl(heat - 1.0)); // on fire; the warm haze (busy, sweaty)
        let m = mem.clamp(0.0, 2.0);
        let sc = (gy as f32 / 44.0).max(0.45);
        let n = (w * h).max(0) as usize;
        let q = |v: f32, k: f32| (v * k).round() as u32;
        // ---- static layers, cached per state (phase, hour step, heat, memory) and size
        let key = vec![w as u32, h as u32, gy as u32, (hour * 6.0).floor() as u32, q(hh, 20.0), q(hw, 20.0), q(m, 10.0)];
        let bg = &mut self.closeup.bg;
        if bg.key != key || bg.px.len() != n {
            let mut px = vec![[0.0f32; 3]; n];
            let mut cover = vec![0u8; n];
            let m2 = cl(m - 1.0);
            let mut sb = t1;
            for y in 0..gy {
                let k = y as f32 / (gy - 1).max(1) as f32;
                let mut c = mix(t0, t1, k);
                c = mix(c, ORG, 0.38 * hw);
                c = mix(c, YEL, 0.12 * m2);
                let hell = if k < 0.55 { mix(hex(0x14040c), hex(0x4a0d14), k / 0.55) } else { mix(hex(0x4a0d14), hex(0xc2361f), (k - 0.55) / 0.45) };
                c = mix(c, hell, hh);
                px[(y * w) as usize..((y + 1) * w) as usize].fill(c);
                sb = c;
            }
            // one far range, tinted toward the sky so it stays behind the tree; on fire it
            // turns into the backlit ridges the flame wall burns behind
            let (tint, kf, snow) = match ph {
                "day" => (hex(0x378ADD), 0.22, hex(0xffffff)),
                "dawn" => (hex(0x7F77DD), 0.32, hex(0xFBEAF0)),
                "dusk" => (hex(0x534AB7), 0.32, hex(0xF5C4B3)),
                _ => (hex(0x0b1024), 0.3, hex(0xB5D4F4)),
            };
            let far = mix(mix(mix(sb, tint, kf), YEL, 0.1 * m2), ORG, hw * 0.3);
            let tile = 170.0 * sc.max(0.7);
            let mut pk = vec![];
            let mut off = 0.0;
            while off < w as f32 + 30.0 {
                for (c, hgt, wd) in [(12.0, 15.0, 20.0), (50.0, 21.0, 26.0), (90.0, 15.0, 20.0), (131.0, 20.0, 25.0), (168.0, 14.0, 18.0)] {
                    pk.push((off + c * sc.max(0.7), hgt * sc * 0.8, wd * sc.max(0.7)));
                }
                off += tile;
            }
            for x in 0..w {
                let top = range(x as f32, &pk, (gy - 2) as f32, 0.6);
                for y in top.max(0)..gy {
                    let i = (y * w + x) as usize;
                    let mut c = mix(far, sb, cl((y - (gy - 8)) as f32 / 8.0) * 0.35);
                    if y - top < 2 && gy - 2 - top > (12.0 * sc) as i32 {
                        c = mix(c, snow, 0.35 * (1.0 - hw));
                    }
                    let ridge = if y == top {
                        hex(0x6a1a18)
                    } else if y == top + 1 {
                        hex(0x3a0c12)
                    } else {
                        hex(0x24070c)
                    };
                    px[i] = mix(c, ridge, hh);
                    cover[i] = 1;
                }
            }
            // the soil: loam, drought, desert (cracked), charred when on fire
            let bases = [hex(0x3a2a1c), hex(0x6e5338), hex(0xc4a46c)];
            let base = if m <= 1.0 { mix(bases[0], bases[1], m) } else { mix(bases[1], bases[2], m - 1.0) };
            for y in gy..h {
                for x in 0..w {
                    let r = hs(x as f32, y as f32);
                    let mut c = base;
                    if r < 0.08 {
                        c = mix(base, BLACK, 0.12);
                    } else if r > 0.94 {
                        c = mix(base, WHITE, 0.06);
                    }
                    if m2 > 0.0 && y > gy && (x + 2 * y).rem_euclid(5) == 0 && hs((x / 5) as f32, (y / 2) as f32 + 5.0) > 0.78 {
                        c = mix(c, BLACK, 0.14 * m2); // desert cracks
                    }
                    let o = mix(if r < 0.1 { hex(0x170d10) } else { hex(0x1f1214) }, hex(0x5c1a10), 0.4 * (1.0 - (y - gy) as f32 / (h - gy).max(1) as f32));
                    c = mix(c, o, hh);
                    px[(y * w + x) as usize] = if y == gy { mix(c, BLACK, 0.1) } else { c };
                }
            }
            *bg = crate::ui::tree::PanelBg { key, px, cover };
        }
        if cv.px.len() >= n {
            cv.px[..n].copy_from_slice(&bg.px);
        }
        // ---- what moves: stars, the sun, moon or eclipse (only where it clears the crown),
        // the flame wall behind the ridges, tall flames, smoke and embers
        let quiet = (1.0 - hw) * (1.0 - hh);
        if night && quiet > 0.02 {
            let ns = ((w * gy) as f32 / 260.0).clamp(4.0, 40.0) as i32;
            for k in 0..ns {
                let kf = k as f32;
                let (x, y) = ((hs(kf, 1.0) * w as f32).floor(), (hs(kf, 2.0) * (gy as f32 * 0.6)).floor());
                let a = (0.45 + 0.35 * s(t * 1.2 + kf as f64 * 2.3)) * quiet * if hs(kf, 4.0) > 0.8 { 1.0 } else { 0.55 };
                cv.pa(x, y, WHT, a);
            }
        }
        if let Some((x0, x1, top)) = self.closeup.crown_box() {
            let r = 6.0;
            let need = 2.0 * r + 4.0;
            let spot = if x0 >= need {
                Some(((x0 / 2.0).round(), (r + 3.0).min(gy as f32 * 0.3).max(r + 1.0)))
            } else if w as f32 - x1 >= need {
                Some((((x1 + w as f32) / 2.0).round(), (r + 3.0).min(gy as f32 * 0.3).max(r + 1.0)))
            } else if top >= need {
                Some(((x0 + (x1 - x0) * 0.25).round(), (top / 2.0).round()))
            } else {
                None
            };
            if let Some((ex, ey)) = spot {
                if hh < 1.0 {
                    let a = 1.0 - hh;
                    if night {
                        cv.disc(ex, ey, 5, WHT, 0.06 * a);
                        cv.disc(ex, ey, 2, WHT, a);
                    } else {
                        let sc_ = mix(YEL, ORG, hw);
                        cv.disc(ex, ey, 6, YEL, (0.07 + 0.09 * hw) * a);
                        cv.disc(ex, ey, if hw > 0.5 { 4 } else { 3 }, sc_, a);
                    }
                }
                if hh > 0.0 {
                    let pul = 0.5 + 0.5 * s(t * 1.2);
                    cv.disc(ex, ey, 9, ORG, (0.08 + 0.03 * pul) * hh);
                    cv.disc(ex, ey, 7, mix(RED, ORG, pul), 0.35 * hh);
                    cv.disc(ex, ey, 6, mix(ORG, YEL, pul), hh);
                    cv.disc(ex, ey, 5, hex(0x14040c), hh);
                }
            }
        }
        if hh > 0.0 {
            // the flame wall, behind the ridges (the garden's wall, scaled to the panel)
            std::mem::swap(&mut cv.mask, &mut self.closeup.bg.cover);
            cv.mask_lvl = 1;
            for x in 0..w {
                let xf = x as f64;
                let hgt = (9.0 + 5.0 * s(xf * 0.19 + t * 0.8) + 3.5 * s(xf * 0.47 - t * 1.2) + 2.0 * s(xf * 1.05 + t * 0.55)) * sc;
                let base = (gy - 3) as f32;
                let mut j = 0.0;
                while j < hgt {
                    let fr = j / hgt;
                    let mut col = if fr < 0.45 { mix(hex(0x7a1a10), RED, fr / 0.45) } else { mix(RED, ORG, (fr - 0.45) / 0.55) };
                    if fr > 0.85 {
                        col = mix(col, YEL, (fr - 0.85) / 0.15);
                    }
                    cv.pa(x as f32, base - j, col, (0.85 - fr * 0.5) * hh);
                    j += 1.0;
                }
            }
            // tall flames behind the ridges too (only their tips lick over the skyline), with
            // their smoke, toward the panel's edges
            if hh > 0.5 && gy >= 30 {
                let fs = sc * 2.2;
                for (k, fx) in [0.1f32, 0.9].iter().enumerate() {
                    let x = (fx * w as f32).round();
                    self.flames(cv, x, (gy - 1) as f32, k as f32 * 3.7 + 1.0, fs, t);
                    self.smoke(cv, x, (gy - 1) as f32 - 7.5 * fs, k as f32 * 2.1, t);
                }
            }
            cv.mask_lvl = 0;
            std::mem::swap(&mut cv.mask, &mut self.closeup.bg.cover);
            // embers drifting up
            let ne = (14.0 * w as f32 / 170.0).max(4.0) as i32;
            for k in 0..ne {
                let kf = k as f32;
                let u = frac(t * 0.14 + hs(kf, 3.0) as f64);
                let x = hs(kf, 1.0) * w as f32 + s(t * 0.8 + kf as f64) * 2.5;
                let y = (gy - 2) as f32 - u * 40.0 * sc;
                cv.pa(x, y, mix(YEL, ORG, u), (1.0 - u) * 0.85 * hh);
            }
        }
        let md = Mood { night, dusk: matches!(ph, "dusk" | "dawn"), hot: hh > 0.5 };
        let ti = TreeIn { gy, ax, d: &self.tree_data, md, free: disk, low: disk_low > 0.5, t, acts: Acts::default(), duck: 0.0 };
        self.closeup.draw(cv, &ti);
    }
}

fn cloud(cv: &mut Canvas, cx: f32, cy: f32, cc: Rgb, a: f32, small: bool, sky_bot: Rgb) {
    let sh: &[&str] = if small { &[".###.", "#####"] } else { &["...####...", ".########.", "##########"] };
    for (ry, row) in sh.iter().enumerate() {
        for (rx, ch) in row.bytes().enumerate() {
            if ch == b'#' {
                let col = if ry == sh.len() - 1 { mix(cc, sky_bot, 0.25) } else { cc };
                cv.pa(cx + rx as f32, cy + ry as f32, col, a);
            }
        }
    }
}

fn range(x: f32, pk: &[(f32, f32, f32)], base: f32, j: f32) -> i32 {
    let mut h: f32 = 0.0;
    for &(c, hh, w) in pk {
        let d = (x - c).abs() / w;
        if d < 1.0 {
            h = h.max(hh * (1.0 - d).powf(1.15));
        }
    }
    jsround(base - h - j * (0.6 * (x * 0.9).sin() + 0.4 * (x * 2.3).sin()))
}

pub fn phase_of(h: f64) -> &'static str {
    if (5.5..8.0).contains(&h) {
        "dawn"
    } else if (8.0..17.0).contains(&h) {
        "day"
    } else if (17.0..20.0).contains(&h) {
        "dusk"
    } else {
        "night"
    }
}

/// motion: how much of phase `ph` the hour shows, crossfading over the same 20 minutes as the
/// sky colours (`sky_colors`).
fn phase_w(h: f64, ph: &str) -> f32 {
    let bounds = [(5.5, "night", "dawn"), (8.0, "dawn", "day"), (17.0, "day", "dusk"), (20.0, "dusk", "night")];
    for (b, from, to) in bounds {
        let d = h - b;
        if d.abs() < 1.0 / 6.0 {
            let k = ((d + 1.0 / 6.0) / (1.0 / 3.0)) as f32;
            return if ph == from {
                1.0 - k
            } else if ph == to {
                k
            } else {
                0.0
            };
        }
    }
    if phase_of(h) == ph { 1.0 } else { 0.0 }
}

fn tree_smooth(a: f32, b: f32, x: f32) -> f32 {
    super::tree::smooth(a, b, x)
}

fn sky_pair(ph: &str) -> (Rgb, Rgb) {
    match ph {
        "dawn" => (hex(0x7F77DD), hex(0xFAC775)),
        "day" => (hex(0x378ADD), hex(0xB5D4F4)),
        "dusk" => (hex(0x3C3489), hex(0xF0997B)),
        _ => (hex(0x0b1024), hex(0x26215C)),
    }
}

/// Sky colors for the hour; the four phases blend over 20 minutes around each boundary.
fn sky_colors(h: f64) -> (Rgb, Rgb, &'static str) {
    let ph = phase_of(h);
    let bounds = [(5.5, "night", "dawn"), (8.0, "dawn", "day"), (17.0, "day", "dusk"), (20.0, "dusk", "night")];
    let (a0, a1) = sky_pair(ph);
    for (b, from, to) in bounds {
        let d = h - b;
        if d.abs() < 1.0 / 6.0 {
            let k = ((d + 1.0 / 6.0) / (1.0 / 3.0)) as f32;
            let (f0, f1) = sky_pair(from);
            let (g0, g1) = sky_pair(to);
            return (mix(f0, g0, k), mix(f1, g1, k), ph);
        }
    }
    (a0, a1, ph)
}

#[cfg(test)]
#[path = "motion_tests.rs"]
pub(in crate::ui) mod motion_tests;

#[cfg(test)]
mod dock_tests {
    use super::*;

    fn spots(w: f32) -> Vec<(f32, f32)> {
        let mut v = vec![];
        for y in [3.0, 11.0] {
            let mut x = 6.0;
            while x <= w * 0.5 {
                v.push((x, y));
                x += 2.0;
            }
        }
        v
    }

    #[test]
    fn the_sun_drifting_through_its_corner_makes_it_glide_away_and_back_once() {
        let sp = spots(160.0);
        let mut d = Dock::default();
        let avoid = |sx: f32| DockAvoid { small: false, sun: (sx, 8.0, 11.0), pills: (120.0, 0.0, 160.0, 8.0), lane: None };
        // the sun crosses from off the left edge to the middle, slowly (as it does over an hour)
        let (mut last, mut moves, mut prev_to, mut over_sun) = ((0.0, 0.0), 0, (0.0, 0.0), 0);
        let frames = 4000;
        for f in 0..frames {
            let t = f as f64 / 16.0;
            let sx = -30.0 + 110.0 * f as f32 / frames as f32;
            let a = avoid(sx);
            let p = d.step((160, 80, false), &sp, &a, t, false);
            if f > 0 {
                let step = ((p.0 - last.0).powi(2) + (p.1 - last.1).powi(2)).sqrt();
                assert!(step <= 1.0001, "frame {f}: moved {step} px");
                // it may pass in front of the sun while gliding home (it is drawn over it),
                // but never rests on it
                if !d.clear(p, 0.0, &a) {
                    over_sun += 1;
                    assert!(p != d.to, "frame {f}: resting on the sun at {p:?}");
                }
                if d.to != prev_to {
                    moves += 1;
                }
            }
            (last, prev_to) = (p, d.to);
        }
        eprintln!("dock: {moves} moves, {over_sun} frames passing in front of the sun");
        assert_eq!(d.to, sp[0], "home again once the sun has passed");
        assert!(moves <= 3, "it should leave, maybe step once more, and come home: {moves} moves");
        assert!(over_sun <= 48, "the pass in front of the sun takes at most 3 s: {over_sun} frames");
    }

    #[test]
    fn a_new_layout_places_it_at_once_in_the_corner() {
        let sp = spots(200.0);
        let mut d = Dock::default();
        let a = DockAvoid { small: false, sun: (150.0, 10.0, 11.0), pills: (150.0, 0.0, 200.0, 8.0), lane: None };
        assert_eq!(d.step((200, 80, false), &sp, &a, 0.0, false), (6.0, 3.0));
    }

    #[test]
    fn a_sun_resting_at_the_edge_of_its_room_never_makes_it_flip() {
        let sp = spots(160.0);
        let mut d = Dock::default();
        for f in 0..3000 {
            // a sun that wobbles across the edge of the corner's room, standing still overall
            let sx = 28.0 + if f % 40 < 20 { 0.6 } else { -0.6 };
            let a = DockAvoid { small: false, sun: (sx, 8.0, 11.0), pills: (120.0, 0.0, 160.0, 8.0), lane: None };
            d.step((160, 80, false), &sp, &a, f as f64 / 16.0, false);
        }
        let mut targets = vec![d.to];
        for f in 3000..6000 {
            let sx = 28.0 + if f % 40 < 20 { 0.6 } else { -0.6 };
            let a = DockAvoid { small: false, sun: (sx, 8.0, 11.0), pills: (120.0, 0.0, 160.0, 8.0), lane: None };
            d.step((160, 80, false), &sp, &a, f as f64 / 16.0, false);
            if *targets.last().unwrap() != d.to {
                targets.push(d.to);
            }
        }
        assert_eq!(targets.len(), 1, "it settled and stayed: {targets:?}");
    }
}
