//! The turning year: what lies on the land is the season, how much is how far through it you are.
//! The source is the local date and nothing else. Litter on the grass and the far trees sit in the
//! garden's cached layers; the flecks in the air are the only moving part.
mod hd;

use super::{Act, Gate, HdScene, Scene, Tick};
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::garden::{Bed, Season};
use crate::ui::land::{self, hs};
use crate::ui::motion;
pub use hd::litter_hd;

/// Seconds of the demo round at which it must show in the final picture (true) or must not
/// (false): checked against a twin without it in `scenes::the_demo_round_shows_every_extra`.
#[cfg(test)]
pub const SHOWS: &[(f64, bool)] = &[(5.0, true), (22.0, true), (35.0, true), (50.0, true)];

// ---- the palette: decoration only, 30 clear of every colour that carries data
/// bells, clover heads, blossom, petals (not cream: that is a token blossom), and their shade
pub const LILAC: Rgb = hex(0xddd7ea);
pub const LILAC_DK: Rgb = hex(0xa8a6b8);
/// the dark side of a pale flower against pale clouds (HD)
const LILAC_DP: Rgb = hex(0x8480a0);
/// stems, clover leaves, grass stalks
const STEM: Rgb = hex(0x6f9a52);
/// seed heads, thistledown
const SEED: Rgb = hex(0xd6ccb0);
const SEED_DK: Rgb = hex(0xa9a27e);
/// fallen leaves, their shade and light; the turned trees
pub const RUSSET: Rgb = hex(0x9c5a42);
pub const RUSSET_DK: Rgb = hex(0x7d4636);
pub const RUSSET_LT: Rgb = hex(0xb07b5c);
/// a drift's top, under it, its foot
pub const SNOW: Rgb = hex(0xf2f6ff);
pub const SNOW_SH: Rgb = hex(0xccd8ee);
const SNOW_DP: Rgb = hex(0xa9badb);
/// HD's far trees in blossom and turned: four leaf tones, dark to light
pub const BLOSSOM_TREE: [Rgb; 4] = [hex(0x8f8ca6), LILAC_DK, hex(0xc6c1d6), LILAC];
pub const RUSSET_TREE: [Rgb; 4] = [hex(0x6e4034), hex(0x85503e), RUSSET, RUSSET_LT];
/// bare twigs
pub const BARK: Rgb = hex(0x5a463a);

/// What the land wears: the season, and how far through it (0 a little .. 3 full).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dress {
    pub season: Season,
    pub step: u8,
}

#[derive(Default)]
pub struct Year {
    /// what the calendar (or the demo) asks for, set on the data tick
    due: Option<Dress>,
    /// what the garden wears; `None` = undressed: the plain garden
    shown: Option<Dress>,
    /// HD: the season whose flecks are in the air, and the one before it with when it left (the
    /// world crossfades, the flecks are live: the old ones fade out, then the new ones in)
    air: Option<Season>,
    was: Option<(Season, f64)>,
    /// when flecks were last drawn, and since when they are back after a pause (calm, another view)
    last: Option<f64>,
    back: Option<f64>,
}

/// How far through its season a date is, 0 to under 1 (`mon0`: 0 = January; the same in both
/// hemispheres). Always a 31st of a month a day: it only goes forward, leap years included.
fn progress(mon0: u32, mday: u32) -> f32 {
    let month = (mon0 + 10) % 3;
    (month as f32 + (mday.clamp(1, 31) - 1) as f32 / 31.0) / 3.0
}
fn step_of(mon0: u32, mday: u32) -> u8 {
    (progress(mon0, mday) * 4.0) as u8
}
/// The date's dress. `ROOTOP_SEASON` replaces the season, and shows it in full: the date's step
/// belongs to another one.
fn calendar(unix: f64) -> Dress {
    if let Some(season) = Season::forced() {
        return Dress { season, step: 3 };
    }
    let (mon0, mday) = land::local_date(unix);
    Dress { season: Season::at(unix), step: step_of(mon0, mday) }
}
/// The demo's year, `p` seconds into its round.
fn demo(p: f64) -> Dress {
    let season = match p {
        p if p < 19.0 => Season::Spring,
        p if p < 28.0 => Season::Summer,
        p if p < 42.0 => Season::Autumn,
        _ => Season::Winter,
    };
    Dress { season, step: 3 }
}
/// `ROOTOP_DEMO_SHOW=year:winter1`: a season, and a step (3 unless given); autumn if unknown.
fn held(v: &str) -> Dress {
    let name = v.trim_end_matches(|c: char| c.is_ascii_digit());
    let step = v[name.len()..].parse().unwrap_or(3u8).min(3);
    let season = match name {
        "spring" => Season::Spring,
        "summer" => Season::Summer,
        "winter" => Season::Winter,
        _ => Season::Autumn,
    };
    Dress { season, step }
}

/// The ground cache being painted (standard looks): rows `top..h` of `w` px, over the grass lip.
pub struct Ground<'a> {
    pub out: &'a mut [Option<Rgb>],
    pub w: i32,
    pub top: i32,
    pub h: i32,
    /// px per cell column (1 = half blocks) and the scene's density
    pub pxc: i32,
    pub k: i32,
    /// how far the fire is in (0..1, in steps); on fire nothing lies here
    pub hq: f32,
    pub hot: bool,
    /// 256 flat colours; the disk nearly full
    pub flat: bool,
    pub low: bool,
    pub crown_x0: f32,
    pub trunk_x: f32,
    pub beds: &'a [Bed],
    pub surf: &'a dyn Fn(f32) -> f32,
    pub grade: &'a land::Grade,
}

// ---------------------------------------------------------------- what lies where
/// The share of the candidate columns that carry something (winter: the share under snow). It
/// rises with the step, so each step keeps what the last one laid.
fn cover(season: Season, step: u8) -> f32 {
    let s = step.min(3) as usize;
    match season {
        Season::Spring => [0.10, 0.22, 0.36, 0.50][s],
        Season::Summer => [0.16, 0.35, 0.58, 0.80][s],
        Season::Autumn => [0.15, 0.35, 0.60, 0.85][s],
        Season::Winter => [0.20, 0.40, 0.60, 0.75][s],
    }
}
/// Has this far tree turned? (`i`: any number that is the tree's own)
pub fn turned(i: usize, step: u8) -> bool {
    hs(i as f32, 35.0) < [0.35, 0.60, 0.85, 1.0][step.min(3) as usize]
}

/// Where litter may lie: left of the tree and right of its trunk, in scene px (`u` px per
/// standard px). Fallen leaves under the crown mean a nearly full disk, so autumn stays well
/// clear of it, and so does every season while the disk is low.
#[derive(Clone, Copy, Debug)]
struct Lawn {
    season: Season,
    step: u8,
    u: i32,
    /// the left part ends here, the right part begins there (both exclusive)
    end: f32,
    right: f32,
}
impl Lawn {
    fn new(d: Dress, u: i32, low: bool, crown_x0: f32, trunk_x: f32) -> Lawn {
        let k = u as f32;
        let near = d.season == Season::Autumn || low;
        Lawn {
            season: d.season,
            step: d.step,
            u,
            end: if near { crown_x0 - 16.0 * k } else { trunk_x - 12.0 * k },
            right: if near { f32::MAX } else { trunk_x + 10.0 * k },
        }
    }
    fn on(&self, x: i32) -> bool {
        let x = x as f32;
        x >= 0.0 && (x < self.end || x > self.right)
    }
    /// The cover at x: autumn thins out over the last 12 px.
    fn cover(&self, x: i32) -> f32 {
        if !self.on(x) {
            return 0.0;
        }
        let thin = if self.season == Season::Autumn { ((self.end - x as f32) / (12.0 * self.u as f32)).clamp(0.0, 1.0) } else { 1.0 };
        cover(self.season, self.step) * thin
    }
    /// The columns something stands on, left to right: (candidate, x). Not in winter.
    fn spots(&self, w: i32) -> impl Iterator<Item = (i32, i32)> {
        let l = *self;
        (0..w / (4 * l.u) + 1).map(move |j| (j, (4 * j + (hs(j as f32, 31.0) * 3.0) as i32) * l.u)).filter(move |&(j, x)| {
            // (summer's grasses stand in groups)
            let group = l.season != Season::Summer || hs((j / 4) as f32, 38.0) < 0.6;
            group && x < w && hs(j as f32, 32.0) < l.cover(x)
        })
    }
    /// Winter: how deep the snow lies in each column (px), `most` at its deepest; `wide`: how
    /// wide the drifts are (1 standard, 2 HD, .6 half blocks). A px a column at most, so every
    /// drift has a foot, also beside what is kept `clear`.
    fn drifts(&self, w: i32, most: i32, wide: f32, clear: &dyn Fn(i32) -> bool) -> Vec<i32> {
        let c = cover(self.season, self.step);
        let mut v: Vec<i32> = (0..w)
            .map(|x| {
                if !self.on(x) || clear(x) {
                    return 0;
                }
                let xf = x as f32 / wide;
                let n = 0.5 + 0.5 * (0.6 * (xf * 0.13 + 1.7).sin() + 0.4 * (xf * 0.31 + 4.1).sin());
                (most as f32 * (n - (1.0 - c)) / c).ceil().max(0.0) as i32
            })
            .collect();
        for i in 1..v.len() {
            v[i] = v[i].min(v[i - 1] + 1);
        }
        for i in (1..v.len()).rev() {
            v[i - 1] = v[i - 1].min(v[i] + 1);
        }
        v
    }
}
/// The deepest drift (px).
const DEEP_BLOCKS: [i32; 4] = [1, 1, 2, 2];
const DEEP_STD: [i32; 4] = [1, 2, 3, 3];
/// The colour `i` px under a drift's top, in one `h` px deep.
fn drift_c(i: i32, h: i32) -> Rgb {
    match i {
        0 => SNOW,
        i if i == h - 1 && h >= 3 => SNOW_DP,
        _ => SNOW_SH,
    }
}
fn paint(ch: u8) -> Option<Rgb> {
    Some(match ch {
        b'W' => LILAC,
        b'w' => LILAC_DK,
        b'd' => LILAC_DP,
        b'g' => STEM,
        b's' => SEED,
        b'S' => SEED_DK,
        b'a' => RUSSET,
        b'b' => RUSSET_DK,
        b'c' => RUSSET_LT,
        b'N' => SNOW,
        _ => return None,
    })
}
/// Small art as rows of letters (`paint`), its bottom row at `y`; ground texture, so no outline.
fn sprite(rows: &[&str], x: i32, y: i32, mirror: bool, put: &mut dyn FnMut(i32, i32, Rgb)) {
    for (k, row) in rows.iter().rev().enumerate() {
        for (i, ch) in row.bytes().enumerate() {
            if let Some(c) = paint(ch) {
                let dx = if mirror { row.len() - 1 - i } else { i };
                put(x + dx as i32, y - k as i32, c);
            }
        }
    }
}
/// A small bright thing up close, in the standard looks' light: at night it keeps a third of its
/// own colour, as the sprouts do, or bells, leaves and snow all go dark alike.
fn near(g: &land::Grade, c: Rgb) -> Rgb {
    mix(g.g(c, 0.0), c, 0.34 * g.night())
}
type Art = &'static [&'static str];
/// Spring's two flowers, summer's seed heads, autumn's leaves.
const BLOCKS: [&[Art]; 3] = [&[&["W", "g"], &["W", "g"]], &[&["s", "g", "g"]], &[&["a"], &["ab"]]];
const STD: [&[Art]; 3] =
    [&[&["gg.", "g.W", "g.."], &[".W.", "gwg"]], &[&["s.s", "sgs", ".g.", ".g.", ".g."], &[".s", "sS", "g.", "g.", "g."]], &[&["ab"], &["a.", ".b"], &["ca"]]];

/// 256 colours: the nearest of a few that belong to the season. Matched freely, snow turns grey
/// at night, and so do leaves and flowers.
fn pin(c: Rgb, season: Season) -> Rgb {
    let d = |p: Rgb| (p[0] - c[0]).powi(2) * 0.3 + (p[1] - c[1]).powi(2) * 0.59 + (p[2] - c[2]).powi(2) * 0.11;
    const SNOWS: &[u32] = &[0xffffff, 0xd7d7ff, 0xafafd7, 0x8787af, 0x5f5f87];
    const BELLS: &[u32] = &[0xd7d7ff, 0xafafd7, 0x8787af, 0x87af5f, 0x5f875f, 0x005f00];
    const HEADS: &[u32] = &[0xd7d7af, 0xafaf87, 0x87875f, 0x87af5f, 0x5f875f, 0x005f00];
    const LEAVES: &[u32] = &[0xaf875f, 0xaf5f5f, 0x875f5f, 0x5f0000];
    let of = match season {
        Season::Winter => SNOWS,
        Season::Spring => BELLS,
        Season::Summer => HEADS,
        Season::Autumn => LEAVES,
    };
    of.iter().map(|&p| hex(p)).min_by(|a, b| d(*a).total_cmp(&d(*b))).unwrap_or(c)
}

// ---------------------------------------------------------------- the flecks
/// A petal, seed, leaf or flake on its way (standard px), and how much of it shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fleck {
    pub x: f32,
    pub y: f32,
    pub a: f32,
    pub i: usize,
}
/// The open air left of the crown they drift in (standard px).
#[derive(Clone, Copy, Debug)]
pub struct Air {
    x1: f32,
    y0: f32,
    y1: f32,
}
impl Air {
    /// `None`: no room for them. (Autumn's keep a wider gap to the crown: a leaf beside it would
    /// look like the crown thinning.)
    fn new(season: Season, crown_x0: f32, pill_bottom: f32, horizon: f32, gy: f32) -> Option<Air> {
        let x1 = crown_x0 - if season == Season::Autumn { 16.0 } else { 8.0 };
        let (y0, y1) = ((pill_bottom + 3.0).max(0.35 * horizon), gy - 2.0);
        (x1 >= 24.0 && y1 - y0 >= 6.0).then_some(Air { x1, y0, y1 })
    }
    /// How many: every fleck sends some of the picture again, so there are few (`MANY_*`).
    fn count(&self, apart: f32, (least, most): (usize, usize)) -> usize {
        ((self.x1 / apart).round() as usize).clamp(least, most)
    }
}
/// How far apart the flecks are (standard px, about) and how few and many there may be: half
/// blocks, the standard graphics, HD.
const MANY_BLOCKS: (f32, (usize, usize)) = (20.0, (3, 10));
const MANY_STD: (f32, (usize, usize)) = (50.0, (2, 3));
const MANY_HD: (f32, (usize, usize)) = (50.0, (2, 4));

/// Fleck `i` at a step of the shared clock (8 a second): it fades in in open air, drifts to the
/// right and fades out before it lands, then rests a few seconds and begins somewhere else.
fn fleck(i: usize, step: i64, area: &Air, season: Season) -> Option<Fleck> {
    let t = step as f64 / 8.0;
    let fi = i as f32;
    let fall = area.y1 - area.y0;
    let (vy, vx) = match season {
        Season::Spring => (5.0, 2.5),
        Season::Summer => (0.8, 5.5),
        Season::Autumn => (5.0, 2.0),
        Season::Winter => (6.0, 1.0),
    };
    let dur = if season == Season::Summer { 6.0 } else { (fall / vy).max(3.0) };
    let period = (dur + 3.0 + 4.0 * hs(fi, 41.0)) as f64;
    let at = t + period * hs(fi, 42.0) as f64;
    let (tau, c) = (at.rem_euclid(period) as f32, at.div_euclid(period).rem_euclid(64.0) as f32);
    if tau > dur {
        return None;
    }
    let vx = f32::min(vx, (area.x1 - 20.0).max(0.0) / dur);
    let x = 4.0 + hs(fi, 50.0 + c) * (area.x1 - 12.0 - vx * dur).max(1.0) + vx * tau + 1.2 * (1.3 * tau + fi).sin();
    let y = if season == Season::Summer {
        // (thistledown floats: it rises and sinks)
        area.y0 + (0.2 + 0.6 * hs(fi, 44.0)) * fall + (3.0 * (0.4 * tau + fi).sin()).clamp(-0.2 * fall, 0.2 * fall)
    } else {
        area.y0 + fall * tau / dur
    };
    let u = (tau.min(dur - tau) / 0.8).clamp(0.0, 1.0);
    let a = (u * u * (3.0 - 2.0 * u) * 4.0).round() / 4.0;
    Some(Fleck { x, y, a, i })
}

/// How much of a season's flecks a shower leaves in the air (`dry`: 1 without one): no snow falls
/// in the rain, which says the machine has more work than cores.
fn falls(season: Season, dry: f32) -> f32 {
    if season == Season::Winter { dry } else { 1.0 }
}

impl Year {
    pub fn feed(&mut self, i: &Tick) {
        let due = match i.act {
            // (the Works' hatch shows the real date, and a postcard is dated)
            _ if i.gate.works || i.gate.still => calendar(i.now),
            Act::Real => calendar(i.now),
            Act::Script(p) => forced(demo(p)),
            Act::Hold(v) => forced(held(v)),
            Act::Rest => forced(demo(0.0)),
        };
        self.due = Some(due);
    }
    /// Is another dress due? The garden strip then crossfades (`rewind::hold_frame`) and calls `turn`.
    pub fn turning(&self) -> bool {
        self.due != self.shown
    }
    pub fn turn(&mut self) {
        self.shown = self.due;
    }
    /// (the dress holds through a rewind; only the flecks forget the season before)
    pub fn snap(&mut self) {
        (self.air, self.was, self.last, self.back) = (None, None, None, None);
    }
    pub fn dress(&self) -> Option<Dress> {
        self.shown
    }
    /// The season to draw in: tint, snow and dress change in the same frame.
    pub fn season(&self, calendar: Season) -> Season {
        self.shown.map_or(calendar, |d| d.season)
    }
    /// The dress as one number for cache keys (0 = undressed).
    pub fn tag(&self) -> u32 {
        self.shown.map_or(0, |d| 1 + d.season.id() * 4 + d.step as u32)
    }
    /// What the ground's cache must know besides `tag` (nothing while undressed).
    pub fn ground_key(&self, key: &mut Vec<u32>, pxc: i32, low: bool, hot: bool, crown_x0: f32, beds: &[Bed]) {
        if self.shown.is_none() {
            return;
        }
        key.extend([pxc as u32, low as u32, hot as u32, crown_x0.to_bits()]);
        for b in beds.iter().filter(|b| b.lift == 0) {
            key.extend([b.x0 as u32, b.x1 as u32]);
        }
    }
    /// Litter on the grass, in the ground's cached build (standard looks).
    pub fn litter(&self, g: &mut Ground) {
        let Some(d) = self.shown.filter(|_| !g.hot) else { return };
        let (w, top, h) = (g.w, g.top, g.h);
        let lawn = Lawn::new(d, g.k, g.low, g.crown_x0, g.trunk_x);
        let tone = |c: Rgb| {
            let c = mix(near(g.grade, c), hex(0x3a1010), g.hq);
            if g.flat { pin(c, d.season) } else { c }
        };
        let blocks = g.pxc == 1;
        let sy = |x: i32| (g.surf)(x as f32).round() as i32;
        let bedded = |x: i32| g.beds.iter().any(|b| b.lift == 0 && (b.x0 - 2..=b.x1 + 2).contains(&x));
        // the ragged row under the lip takes the season's colour, in front of the beds too
        let lip = [LILAC, SEED, RUSSET, SNOW][d.season.id() as usize];
        for x in 0..w {
            if hs(x as f32, 3.0) < 0.5 && hs(x as f32, 35.0) < lawn.cover(x) {
                for y in sy(x) + 2 * g.k..sy(x) + 3 * g.k {
                    if y >= top && y < h {
                        let p = &mut g.out[((y - top) * w + x) as usize];
                        let c = mix(p.unwrap_or(lip), tone(lip), 0.7);
                        *p = Some(if g.flat { tone(lip) } else { c });
                    }
                }
            }
        }
        let mut put = |x: i32, y: i32, c: Rgb| {
            if (0..w).contains(&x) && y >= top && y < h && lawn.on(x) && !bedded(x) {
                g.out[((y - top) * w + x) as usize] = Some(tone(c));
            }
        };
        if d.season == Season::Winter {
            let deep = if blocks { DEEP_BLOCKS } else { DEEP_STD }[d.step.min(3) as usize];
            let v = lawn.drifts(w, deep * g.k, if blocks { 0.6 } else { g.k as f32 }, &bedded);
            for (x, &n) in v.iter().enumerate() {
                for i in 0..n {
                    put(x as i32, sy(x as i32) - n + i, drift_c(i, n));
                }
            }
            return;
        }
        let art = if blocks { BLOCKS } else { STD }[d.season.id() as usize];
        for (j, x) in lawn.spots(w) {
            let rows = art[(hs(j as f32, 33.0) * art.len() as f32) as usize % art.len()];
            let wide = rows[0].len() as i32;
            // (whole or not at all: no half flower at a bed's post)
            if (x..x + wide).all(|x| lawn.on(x) && !bedded(x)) {
                sprite(rows, x, sy(x + wide / 2) - 1, hs(j as f32, 34.0) < 0.5, &mut put);
            }
        }
    }
    /// Petals, seeds, leaves, flakes. `dry`: 1 - how much of a shower is on show.
    pub fn flecks(&mut self, cv: &mut Canvas, sc: &Scene, g: &Gate, dry: f32) {
        let Some(season) = self.shown.map(|d| d.season) else { return };
        let back = self.resume(g.t);
        let Some(area) = Air::new(season, sc.tree.crown_x0(), 2.0 * cv.pyr as f32, sc.land.horizon as f32, sc.gy as f32) else { return };
        let k = back * falls(season, dry);
        let (apart, many) = if cv.pxc == 1 { MANY_BLOCKS } else { MANY_STD };
        let rows: Art = match season {
            Season::Spring => &["W"],
            Season::Summer => &["s"],
            Season::Autumn => &["ab"],
            Season::Winter => &["N"],
        };
        for f in (0..area.count(apart, many)).filter_map(|i| fleck(i, g.step(), &area, season)) {
            // (256 colours: a fade is a step)
            let a = if sc.flat { (f.a * k).round() } else { f.a * k };
            sprite(rows, f.x.round() as i32, f.y.round() as i32, false, &mut |x, y, c| {
                let c = near(&sc.grade, c);
                let c = if sc.flat { pin(c, season) } else { c };
                cv.pa(x as f32, y as f32, c, a);
            });
        }
    }
    /// After a pause the flecks fade in again, and only today's: they are not drawn in calm, and
    /// the season may have turned meanwhile. (A first picture has them all: a snapshot is one.)
    fn resume(&mut self, t: f64) -> f32 {
        if self.last.is_some_and(|l| !(0.0..motion::GAP).contains(&(t - l))) {
            (self.air, self.was, self.back) = (None, None, Some(t));
        }
        self.last = Some(t);
        self.back.map_or(1.0, |b| ((t - b) as f32 / 0.8 * 4.0).round().clamp(0.0, 4.0) / 4.0)
    }
    pub fn flecks_hd(&mut self, cv: &mut Canvas, sc: &HdScene, g: &Gate, dry: f32) {
        let Some(now) = self.shown.map(|d| d.season) else { return };
        let back = self.resume(g.t);
        if self.air != Some(now) {
            self.was = self.air.replace(now).map(|s| (s, g.t));
        }
        // a new season: the old flecks fade out, then the new ones in
        let (season, fade) = match self.was.map(|(s, t0)| (s, (g.t - t0) / 0.75)) {
            Some((s, u)) if (0.0..1.0).contains(&u) => (s, 1.0 - u),
            Some((_, u)) if (1.0..2.0).contains(&u) => (now, u - 1.0),
            _ => (now, 1.0),
        };
        hd::flecks(cv, sc, g.step(), season, (fade as f32 * 4.0).round() / 4.0 * back * falls(season, dry));
    }
    /// Tests: put a dress on at once.
    #[cfg(test)]
    pub fn wear(&mut self, d: Dress) {
        (self.due, self.shown) = (Some(d), Some(d));
    }
}
fn forced(d: Dress) -> Dress {
    Dress { season: Season::forced().unwrap_or(d.season), ..d }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];

    #[test]
    fn the_year_turns_on_its_dates() {
        for first in [2, 5, 8, 11] {
            let mut last = -1.0;
            for (k, days) in [(0, 31), (1, 31), (2, 31)] {
                let m = (first + k) % 12;
                for d in 1..=days {
                    let p = progress(m, d);
                    assert!(p > last && p < 1.0, "month {m} day {d}: {p} after {last}");
                    last = p;
                }
            }
            let m = |k: u32| (first + k) % 12;
            assert_eq!([step_of(m(0), 1), step_of(m(0), 24), step_of(m(0), 25)], [0, 0, 1]);
            assert_eq!([step_of(m(1), 16), step_of(m(1), 17)], [1, 2]);
            assert_eq!([step_of(m(2), 8), step_of(m(2), 9), step_of(m(2), 31)], [2, 3, 3]);
        }
        assert_eq!(step_of(1, 29), 3, "29 February");
        assert_eq!(held("winter1"), Dress { season: Season::Winter, step: 1 });
        assert_eq!(held("spring"), Dress { season: Season::Spring, step: 3 });
        assert_eq!(held("winter9").step, 3);
        assert_eq!([held(""), held("mud")], [Dress { season: Season::Autumn, step: 3 }; 2]);
    }

    #[test]
    fn each_step_keeps_what_the_last_one_laid() {
        for (u, crown, trunk) in [(1, 240.0, 290.0), (2, 480.0, 580.0)] {
            for season in ALL {
                let lawn = |step| Lawn::new(Dress { season, step }, u, false, crown, trunk);
                for step in 0..3 {
                    let (a, b) = (lawn(step), lawn(step + 1));
                    if season == Season::Winter {
                        for (deep, wide) in [(DEEP_BLOCKS, 0.6), (DEEP_STD, 1.0), (hd::DEEP, 2.0)] {
                            let s = step as usize;
                            let clear = |x: i32| (40..90).contains(&x);
                            let (va, vb) = (a.drifts(320 * u, deep[s], wide, &clear), b.drifts(320 * u, deep[s + 1], wide, &clear));
                            assert!(va.iter().zip(&vb).all(|(p, q)| p <= q), "step {step}: snow melts");
                            assert!(vb.windows(2).all(|w| (w[0] - w[1]).abs() <= 1), "a cliff in the snow");
                            assert!(va.iter().any(|&v| v > 0) && vb[40..90].iter().all(|&v| v == 0));
                        }
                    } else {
                        let (va, vb): (Vec<_>, Vec<_>) = (a.spots(320 * u).collect(), b.spots(320 * u).collect());
                        assert!(va.iter().all(|p| vb.contains(p)) && va.len() < vb.len(), "{season:?} {step}: {} then {}", va.len(), vb.len());
                    }
                }
            }
            for i in 0..200 {
                assert!((0..3).all(|s| !turned(i, s) || turned(i, s + 1)) && turned(i, 3));
            }
        }
    }

    /// Few, slow, in the open air left of the crown, and never more changes than the shared clock
    /// has steps: sending the picture again is what a fleck costs.
    #[test]
    fn flecks_are_few_slow_and_stay_left_of_the_crown() {
        for w in [80, 100, 120, 140, 160, 180, 200, 240, 280, 320, 360, 400] {
            for blocks in [true, false] {
                let px = w as f32 * if blocks { 1.0 } else { 2.0 };
                let (apart, many) = if blocks { MANY_BLOCKS } else { MANY_HD };
                for season in ALL {
                    let Some(area) = Air::new(season, px * 0.75, if blocks { 4.0 } else { 8.0 }, 40.0, 80.0) else { continue };
                    let n = area.count(apart, many);
                    assert!(if blocks { (3..=10).contains(&n) } else { (2..=4).contains(&n) }, "{n} flecks");
                    assert!(area.count(MANY_STD.0, MANY_STD.1) <= 3);
                    let mut seen = 0;
                    for i in 0..n {
                        let mut last: Option<Fleck> = None;
                        for step in 0..300 * 8 {
                            let f = fleck(i, step, &area, season);
                            if let Some(f) = f {
                                seen += 1;
                                assert!(f.x >= 0.0 && f.x + 1.5 <= area.x1, "{season:?} {w}: x {} of {}", f.x, area.x1);
                                assert!(f.y >= area.y0 - 0.5 && f.y <= area.y1 + 0.5, "{season:?} {w}: y {}", f.y);
                                if let Some(l) = last {
                                    let d = (f.x - l.x).abs().max((f.y - l.y).abs());
                                    assert!(d <= 1.0 + 1e-3, "{season:?} {w}: a {d} px step");
                                } else {
                                    assert!(f.a <= 0.25 || step == 0, "{season:?}: appears at {}", f.a);
                                }
                            } else if let Some(l) = last {
                                assert!(l.a <= 0.25, "{season:?}: gone at {}", l.a);
                            }
                            last = f;
                        }
                    }
                    assert!(seen > 0, "{season:?} at {w}: none in five minutes");
                }
            }
        }
        // the same steps at every frame rate, and at most eight changes a second
        for fps in [16.0, 24.0, 60.0] {
            let mut ex = crate::ui::extras::Extras::default();
            let mut steps = vec![];
            for k in 0..(10.0 * fps) as i32 {
                ex.frame(k as f64 / fps, 1.0, false);
                steps.push(ex.gate.step());
            }
            steps.dedup();
            assert_eq!(steps, (0..80).collect::<Vec<i64>>(), "{fps} fps");
        }
    }

    #[test]
    fn no_dress_wears_a_data_colour() {
        let own = b"WwdgsSabcN".iter().filter_map(|&c| paint(c));
        for c in own.chain([SNOW_SH, SNOW_DP, BARK]).chain(BLOSSOM_TREE).chain(RUSSET_TREE) {
            let (name, d) = crate::ui::extras::tests::nearest_data(c);
            assert!(d >= 30.0, "{c:?} is {d:.0} from {name}");
        }
    }

    #[test]
    fn autumn_stays_off_the_crown() {
        let (crown, trunk) = (240.0, 290.0);
        for season in ALL {
            for low in [false, true] {
                let l = Lawn::new(Dress { season, step: 3 }, 1, low, crown, trunk);
                let right = (0..320).rev().find(|&x| l.on(x)).unwrap();
                if low || season == Season::Autumn {
                    assert!((right as f32) < crown - 16.0, "{season:?} low {low}: up to {right}");
                } else {
                    assert_eq!(right, 319);
                }
                assert!(l.cover(crown as i32 - 17) <= 0.1 || season != Season::Autumn, "it thins out");
            }
            let a = Air::new(season, crown, 8.0, 40.0, 80.0).unwrap();
            assert!(a.x1 <= crown - if season == Season::Autumn { 16.0 } else { 8.0 });
        }
    }

    fn dress(season: Season, step: u8) -> Dress {
        Dress { season, step }
    }
    fn a_bed(x0: i32, x1: i32) -> Bed {
        Bed { name: "demo-lab".into(), x0, x1, sprouts: vec![], bees_fly: 0, bees_rest: 0, idle: false, hidden: 0, lift: 0, calls: vec![] }
    }

    /// The dress is the date's; the demo's script and hold replace it, but never in the Works or
    /// on a postcard, which show the real date.
    #[test]
    fn the_dress_is_the_dates() {
        let fed = |act: Act, now: f64, gate: Gate| {
            let mut y = Year::default();
            let (machine, load, cores, heat) = (0.5, 1.0, 8, 1.0);
            y.feed(&Tick {
                act,
                now,
                t: 0.0,
                gate,
                machine,
                load,
                cores,
                heat,
                flying: false,
                tokens_on: false,
                agents: false,
                page: None,
                tok_today: 0,
                oldest: None,
            });
            assert!(y.turning() && y.dress().is_none(), "it waits for the crossfade");
            y.turn();
            assert!(!y.turning());
            y.dress().unwrap()
        };
        // noon UTC on 5 January, 20 April, 5 June and 20 November 2026
        let days = [(1_767_614_400.0, 1), (1_776_686_400.0, 2), (1_780_660_800.0, 0), (1_795_176_000.0, 3)];
        let south = Season::at(days[0].0) == Season::Summer;
        let north = [Season::Winter, Season::Spring, Season::Summer, Season::Autumn];
        let (works, still) = (Gate { works: true, ..Gate::default() }, Gate { still: true, ..Gate::default() });
        for (k, (now, step)) in days.into_iter().enumerate() {
            let want = dress(north[(k + if south { 2 } else { 0 }) % 4], step);
            assert_eq!(fed(Act::Real, now, Gate::default()), want);
            for gate in [works, still] {
                for act in [Act::Script(30.0), Act::Hold("summer1"), Act::Rest] {
                    assert_eq!(fed(act, now, gate), want, "{act:?}");
                }
            }
            assert_eq!(fed(Act::Script(30.0), now, Gate::default()), dress(Season::Autumn, 3));
            assert_eq!(fed(Act::Hold("summer1"), now, Gate::default()), dress(Season::Summer, 1));
            assert_eq!(fed(Act::Rest, now, Gate::default()), dress(Season::Spring, 3));
        }
    }

    /// The litter of the standard looks on an empty ground: which pixels it painted.
    fn laid(d: Dress, pxc: i32, hot: bool, low: bool) -> Vec<(i32, i32)> {
        let (w, h, k) = (320, 40, 1);
        let mut out = vec![None; (w * h) as usize];
        let mut y = Year::default();
        y.wear(d);
        let grade = land::Grade { w: [0.0, 1.0, 0.0, 0.0], warm: 0.0, calm: 0.0, desert: 0.0, bot: hex(0xbfe0f4) };
        let beds = [a_bed(60, 110)];
        y.litter(&mut Ground {
            out: &mut out,
            w,
            top: 0,
            h,
            pxc,
            k,
            hq: 0.5,
            hot,
            flat: false,
            low,
            crown_x0: 240.0,
            trunk_x: 290.0,
            beds: &beds,
            surf: &|_| 20.0,
            grade: &grade,
        });
        (0..w * h).filter(|&i| out[i as usize].is_some()).map(|i| (i % w, i / w)).collect()
    }

    #[test]
    fn litter_lies_on_the_grass_and_off_the_beds() {
        for season in ALL {
            for pxc in [1, 2] {
                let on = |step, hot, low| -> (Vec<(i32, i32)>, usize) {
                    let all = laid(dress(season, step), pxc, hot, low);
                    let lip = all.iter().filter(|p| p.1 >= 20).count();
                    (all.into_iter().filter(|p| p.1 < 20).collect(), lip)
                };
                let ((few, few_lip), (full, lip)) = (on(0, false, false), on(3, false, false));
                assert!(!few.is_empty() && full.len() > 2 * few.len(), "{season:?}: {} px, then {}", few.len(), full.len());
                assert!(few_lip > 0 && lip > few_lip, "{season:?}: the lip under the grass, {few_lip} px, then {lip}");
                assert!(!full.iter().any(|p| (58..=112).contains(&p.0)), "{season:?}: on the bed");
                assert_eq!(full.iter().any(|p| p.0 > 224), season != Season::Autumn, "{season:?}: near the crown");
                assert!(on(3, false, true).0.iter().all(|p| p.0 < 224), "{season:?}: near the crown of a full disk");
                assert!(laid(dress(season, 3), pxc, true, false).is_empty(), "{season:?}: lies in the fire");
            }
        }
    }

    #[test]
    fn the_ground_is_laid_again_for_all_that_moves_litter() {
        let key = |pxc, low, hot, crown, x1| {
            let mut y = Year::default();
            y.wear(dress(Season::Autumn, 3));
            let mut k = vec![];
            y.ground_key(&mut k, pxc, low, hot, crown, &[a_bed(4, x1)]);
            k
        };
        let was = key(2, false, false, 240.0, 50);
        assert_eq!(was, key(2, false, false, 240.0, 50));
        for now in [
            key(1, false, false, 240.0, 50),
            key(2, true, false, 240.0, 50),
            key(2, false, true, 240.0, 50),
            key(2, false, false, 241.0, 50),
            key(2, false, false, 240.0, 51),
        ] {
            assert_ne!(was, now);
        }
        let mut bare = vec![];
        Year::default().ground_key(&mut bare, 2, true, true, 1.0, &[]);
        assert!(bare.is_empty(), "undressed, nothing is added");
    }

    /// After calm (or another view) the flecks fade in, and the season of before is forgotten.
    #[test]
    fn flecks_come_back_softly_and_only_todays() {
        let mut y = Year { air: Some(Season::Summer), ..Year::default() };
        assert_eq!([y.resume(100.0), y.resume(100.05)], [1.0, 1.0], "a first picture has them all");
        assert_eq!(y.air, Some(Season::Summer));
        assert_eq!(y.resume(104.0), 0.0);
        assert_eq!((y.air, y.was), (None, None));
        let mut last = 0.0;
        for k in 1..=20 {
            let a = y.resume(104.0 + k as f64 * 0.05);
            assert!(a >= last && a - last <= 0.25, "{last} then {a}");
            last = a;
        }
        assert_eq!(last, 1.0);
    }

    #[test]
    fn no_snow_falls_in_a_shower() {
        assert_eq!([falls(Season::Winter, 0.0), falls(Season::Winter, 1.0)], [0.0, 1.0]);
        assert_eq!(falls(Season::Autumn, 0.0), 1.0);
    }
}
