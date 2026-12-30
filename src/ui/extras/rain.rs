//! Queue rain: a local shower under one slate cloud, left of the tree. Its strength is how much
//! work waits for a core: the 1-minute load average divided by the number of cores. (The sky shows
//! CPU, which stops at 100%; the queue behind it doesn't.)
//!
//! One painter for all three looks: the sizes come from a [`Look`]. The cloud and every streak's
//! column are worked out once per window; a frame only moves the streaks down on the shared
//! 8-a-second clock ([`Gate::step`]) and widens the shaft by fading the outer ones in.
use super::{Act, Gate, HdScene, Note, Scene, Tick};
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, cl, hex, mix};
use crate::ui::hd::px::Paint;
use crate::ui::land::{hs, snap256};
use crate::ui::motion::{Fade, ease};

/// Seconds of the demo round at which it must show in the final picture (true) or must not
/// (false): checked against a twin without it in `scenes::the_demo_round_shows_every_extra`.
#[cfg(test)]
pub const SHOWS: &[(f64, bool)] = &[(20.0, false), (37.0, true), (44.0, false), (70.0, true), (90.0, false)];

// ---------------------------------------------------------------- when it rains
/// Load per core at which it starts. (One worker per core and a little background is about 1.03:
/// that copes.)
const START: f64 = 1.25;
const STOP: f64 = 1.0;
/// ... and at which it is a downpour
const FULL: f64 = 2.5;
/// The CPU has to be busy too: start at, stop under. (On Linux the load also counts tasks that
/// wait for the disk, and it lags a minute behind.)
const BUSY: (f32, f32) = (0.50, 0.40);
/// A shower lasts at least this long (s).
const HOLD: f64 = 7.0;
/// Between two footer lines (s), counted from when one was shown.
const SAY: f64 = 600.0;
/// It gathers and clears over this long (s), and its strength follows the load this slowly.
const FADE: f32 = 3.0;
const EASE: f32 = 3.0;
/// The most the strength on show moves in one step of the shared clock: more pops in HD.
const STEP: f32 = 0.02;

#[derive(Default)]
pub struct Rain {
    // the data tick
    on: bool,
    since: f64,
    /// how much of a downpour the load asks for, 0..1
    want: f32,
    /// when the footer last showed the line, and when it was last handed over
    said_at: Option<f64>,
    asked_at: Option<f64>,
    /// this shower still has to be named in the footer
    tell: bool,
    // the frame
    /// a frame has been drawn since the last snap: changes ease from here
    live: bool,
    fade: Fade,
    k: f32,
    t: f64,
    step: i64,
    /// the fade and the strength on show: they follow `fade` and `k` on the shared clock's steps
    /// only, so a shower that grows re-sends no more of the picture than a steady one
    shown: (f32, f32),
    /// calm: no splash, no steam
    still: bool,
    /// the past, the Works' sky, a postcard: strength is followed, nothing is drawn
    hidden: bool,
    place: Option<Place>,
    key: Option<[i32; 4]>,
}

/// The load per core the demo acts (`None`: keep the machine's own reading).
pub fn acted(act: Act) -> Option<f64> {
    match act {
        Act::Real => None,
        Act::Script(p) if (32.0..35.5).contains(&p) => Some(1.5),
        Act::Script(p) if (35.5..39.0).contains(&p) => Some(1.9),
        Act::Script(p) if (58.0..78.0).contains(&p) => Some(2.4),
        Act::Hold(v) => Some(v.parse().ok().filter(|q: &f64| q.is_finite() && *q >= 0.0).unwrap_or(1.9)),
        Act::Script(_) | Act::Rest => Some(0.4),
    }
}

impl Rain {
    pub fn feed(&mut self, i: &Tick) -> Option<Note> {
        let q = if i.cores > 0 && i.load.is_finite() && i.load > 0.0 { i.load / i.cores as f64 } else { 0.0 };
        // (the script's load is made up, so its CPU is taken as busy)
        let acted = matches!(i.act, Act::Script(_) | Act::Hold(_));
        let busy = |min: f32| acted || i.machine >= min;
        let was = self.on;
        if !was {
            self.on = q > START && busy(BUSY.0);
        } else if q < STOP || !busy(BUSY.1) {
            // (a clock that stepped back ends it too)
            self.on = (0.0..HOLD).contains(&(i.t - self.since));
        }
        self.want = ((q - START) / (FULL - START)).clamp(0.0, 1.0) as f32;
        if self.on && !was {
            self.since = i.t;
            let recent = |at: Option<f64>, secs: f64| at.is_some_and(|at| (0.0..secs).contains(&(i.t - at)));
            self.tell = !recent(self.said_at, SAY) && !recent(self.asked_at, super::WAIT);
        }
        if !(self.on && self.tell && i.gate.seen) {
            return None;
        }
        self.tell = false;
        self.asked_at = Some(i.t);
        let s = if i.cores == 1 { "" } else { "s" };
        Some(Note { text: format!("rain: load {:.1} on {} core{s}", i.load, i.cores), secs: 8.0, log: None, passing: false })
    }
    /// Its footer line was shown at `t` (the ten minutes count from here).
    pub fn said(&mut self, t: f64) {
        self.said_at = Some(t);
    }
    /// Once per frame; `gap`: the garden was not on screen, take your place at once.
    pub fn frame(&mut self, g: &Gate, gap: bool) {
        let dt = (g.t - self.t) as f32;
        self.t = g.t;
        if gap || g.calm || !self.live {
            self.fade = Fade::new(self.on, g.t);
            self.k = self.want;
            self.shown = (self.fade.raw(), self.k);
        } else {
            self.fade.step(self.on, g.t, FADE, FADE);
            self.k += (self.want - self.k) * (1.0 - (-dt / EASE).exp());
            let steps = (g.step() - self.step).max(0) as f32;
            if steps > 0.0 {
                let most = STEP * steps;
                self.shown = (self.fade.raw(), self.shown.1 + (self.k - self.shown.1).clamp(-most, most));
            }
        }
        self.live = true;
        self.step = g.step();
        self.still = g.calm;
        self.hidden = g.past.is_some() || g.works || g.still;
        if self.shown.0 <= 0.0 {
            self.key = None; // the next shower looks for its place again
        }
    }
    pub fn snap(&mut self) {
        self.live = false;
    }
    /// How much of a shower is on show, 0..1.
    pub fn presence(&self) -> f32 {
        if self.hidden { 0.0 } else { self.shown.0 }
    }
    /// The same, but 0 where the window has no room for one: what keeps the season's flecks away.
    pub fn falling(&self) -> f32 {
        if self.key.is_some() && self.place.is_none() { 0.0 } else { self.presence() }
    }
    /// Is it raining, by the last data tick?
    pub fn on(&self) -> bool {
        self.on
    }
    /// The columns the shower on show takes, as shares of the width (`None` when dry).
    pub fn span(&self) -> Option<(f32, f32)> {
        let (p, [w, ..]) = (self.place.as_ref()?, self.key?);
        (self.presence() > 0.0).then(|| (p.x0 as f32 / w as f32, (p.x0 + p.w) as f32 / w as f32))
    }
    pub fn draw(&mut self, cv: &mut Canvas, sc: &Scene, _g: &Gate) {
        if self.presence() <= 0.0 {
            return;
        }
        let look = if cv.pyr == 4 { SD } else { HALF };
        self.place(look, cv.w, sc.gy, sc.tree.crown_x0(), cv.pyr, sc.si.compact, &|x| sc.tree.surf(x));
        let beds = sc.si.beds;
        let light = Lit {
            w: crate::ui::hd::rig::weights(sc.si.hour),
            hh: sc.hh,
            flat: sc.flat,
            // (the disc and one pixel round it)
            sun: Some((sc.sun.0, sc.sun.1, if sc.si.heat > 1.5 { 5.0 } else { 4.0 })),
            covered: &|x| beds.iter().any(|b| b.lift == 0 && (b.x0 as f32 - 1.0..=b.x1 as f32 + 1.0).contains(&x)),
        };
        self.paint(cv, &light);
    }
    pub fn draw_hd(&mut self, cv: &mut Canvas, sc: &HdScene, _g: &Gate) {
        if self.presence() <= 0.0 {
            return;
        }
        let geo = &sc.layer.geo;
        self.place(HD, cv.w, geo.gy, geo.cx0, cv.pyr, false, &|x| geo.surf_at(x));
        let light = Lit {
            w: crate::ui::hd::rig::weights(sc.si.hour),
            hh: cl(sc.l.m.heat - 2.0),
            flat: false,
            sun: None,
            covered: &|x| geo.beds.iter().any(|b| b.lift == 0 && (b.x0 as f32 - 2.0..=b.x1 as f32 + 2.0).contains(&x)),
        };
        self.paint(cv, &light);
    }
}

// ---------------------------------------------------------------- where it falls
/// A look's sizes, in its own pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Look {
    /// one drawn pixel
    u: i32,
    /// the cloud, how narrow it may get, and its top (just under the pills)
    w: i32,
    h: i32,
    least: i32,
    top: i32,
    /// kept clear: before the crown, and on the left for the thermometer
    margin: i32,
    left: i32,
    /// the least room between the cloud and the ground
    room: i32,
    /// a streak's length; the shaft's area per streak; how many at least, and at most
    len: i32,
    area: i32,
    few: usize,
    many: usize,
}
const HALF: Look = Look { u: 1, w: 22, h: 6, least: 14, top: 5, margin: 6, left: 10, room: 16, len: 3, area: 13, few: 8, many: 20 };
const SD: Look = Look { u: 1, w: 56, h: 13, least: 34, top: 10, margin: 6, left: 14, room: 4, len: 4, area: 38, few: 8, many: 48 };
// (in half blocks a cloud behind the leaves is a smudge, and HD draws a small raincloud over a run
// that crashed: in both the shower stays clear of the heads. 16 and 44 px are a sprout with its leaves)
const HD: Look = Look { u: 2, w: 112, h: 26, least: 68, top: 20, margin: 12, left: 28, room: 44, len: 12, area: 140, few: 12, many: 60 };

/// The shower in this window: the cloud's box and pixels, and the streaks.
struct Place {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    look: Look,
    streaks: Vec<Streak>,
    /// w * h: 0 none, 1 lit, 2 body, 3 shade, 4 belly
    cloud: Vec<u8>,
}
/// One line of drops: its column never changes, only how far down the drop is.
#[derive(Clone, Copy)]
struct Streak {
    /// its x at the cloud's base
    x: i32,
    /// the strength from which it falls
    ks: f32,
    phase: i32,
    span: i32,
    /// from the cloud's base to the ground
    fall: i32,
}

/// Rain leans this far left per pixel down, away from the tree.
const SLANT: f32 = 0.18;
fn lean(y: i32) -> i32 {
    (y as f32 * SLANT) as i32
}
fn frac(v: f32) -> f32 {
    v - v.floor()
}

/// The cloud's box (x0, y0, w, h) in a window `w` wide whose ground is at `gy`: under the pills,
/// between the middle and the crown. `None`: no room. From the window and the tree only.
fn spot(look: &Look, w: i32, gy: i32, crown_x0: f32, compact: bool) -> Option<(i32, i32, i32, i32)> {
    let x1 = (0.74 * w as f32).min(crown_x0 - look.margin as f32).floor() as i32;
    let mut x0 = ((0.56 * w as f32).ceil() as i32).max(x1 - look.w);
    if x1 - x0 < look.least {
        x0 = x1 - look.least;
    }
    let cw = x1 - x0;
    // (a short garden gets a flatter cloud)
    let h = look.h.min((0.45 * (gy - look.top) as f32).floor() as i32).min(gy - look.top - look.room);
    if compact && look.u == 1 && look.pyr() == 2 {
        // small half blocks: a cloud centred over a head reads as a hat. Where a full bed's
        // sprouts stand is known from the window (12 px in, then 15 or, packed, 13 px apart), so
        // the cloud steps aside for good, by as little as clears them
        let clear = |x0: i32| {
            let mid = x0 as f32 + cw as f32 / 2.0 - 12.0;
            [13.0, 15.0].map(|d| (mid - (mid / d).round() * d).abs()).into_iter().fold(f32::MAX, f32::min)
        };
        let step = (0..=6).find(|d| clear(x0 - d) >= 4.0).unwrap_or(0);
        x0 -= step;
    }
    (x0 >= look.left && h >= 4 * look.u).then_some((x0, look.top, cw, h))
}

impl Look {
    fn pyr(&self) -> i32 {
        if self.w == HALF.w { 2 } else { 4 * self.u }
    }
}

/// The cloud: seven lobes, each over the last, on a flat base with a stepped underside.
fn bake(w: i32, h: i32, u: i32) -> Vec<u8> {
    // (centre, height, radius) as shares of w, h, w: the tall ones behind, the low ones in front
    const LOBES: [(f32, f32, f32); 7] =
        [(0.41, 1.0, 0.17), (0.63, 0.86, 0.17), (0.22, 0.70, 0.14), (0.82, 0.60, 0.13), (0.09, 0.42, 0.09), (0.33, 0.52, 0.12), (0.55, 0.58, 0.15)];
    let mut g = vec![0u8; (w * h) as usize];
    let at = |x: i32, y: i32| (y * w + x) as usize;
    let share = |f: f32, least: i32| ((h as f32 * f).round() as i32).max(least);
    let lit = share(0.10, 1);
    // (a cloud of a few pixels has no room for the front ones)
    for &(c, hf, r) in &LOBES[..if h <= 8 { 5 } else { 7 }] {
        for x in 0..w {
            let d = ((x as f32 + 0.5) / w as f32 - c) / r;
            if d.abs() >= 1.0 {
                continue;
            }
            let p = (h as f32 * hf * (1.0 - d * d).sqrt()).round() as i32;
            // (every lobe is lit on its crest and shaded at its own foot)
            let body = ((p as f32 * 0.45).round() as i32).max(lit + 1);
            for k in 0..p {
                g[at(x, h - p + k)] = if k < lit {
                    1
                } else if k < body {
                    2
                } else {
                    3
                };
            }
        }
    }
    for x in 0..w {
        let c = (x as f32 + 0.5) / w as f32;
        if (0.02..0.98).contains(&c) {
            for y in h - share(0.3, 2)..h {
                if g[at(x, y)] == 0 {
                    g[at(x, y)] = 3;
                }
            }
        }
        // the underside rises in two steps toward the ends
        let end = c.min(1.0 - c);
        let up = if end < 0.07 {
            2 * u
        } else if end < 0.18 {
            u
        } else {
            0
        };
        for y in h - up..h {
            g[at(x, y)] = 0;
        }
        for y in (h - up - share(0.16, 1)).max(0)..h - up {
            if g[at(x, y)] != 0 {
                g[at(x, y)] = 4;
            }
        }
    }
    g
}

/// The streaks under a cloud at `x0`, `w` wide, its base at `base`. The first ones fall whenever
/// it rains, in the middle of the shaft; the others join from the middle out as it gets stronger.
fn streaks(look: &Look, x0: i32, w: i32, base: i32, gy: i32, surf: &dyn Fn(f32) -> f32) -> Vec<Streak> {
    let fall = gy - base;
    let n = ((w * fall / look.area) as usize).clamp(look.few + look.few / 2, look.many);
    let n0 = look.few.max((0.15 * n as f32).round() as usize);
    let lean_all = lean(fall);
    (0..n)
        .map(|i| {
            let (c, ks) = if i < n0 {
                (0.5 + 0.6 * ((i as f32 + 0.5) / n0 as f32 - 0.5), 0.0)
            } else {
                let j = (i - n0) as f32;
                let c = frac(j * 0.618034 + 0.17);
                (c, 0.86 * (((2.0 * c - 1.0).abs() - 0.6) / 0.4).max(0.9 * (j + 1.0) / (n - n0) as f32))
            };
            let x = x0 + lean_all + 1 + (c * (w - lean_all - 3) as f32) as i32;
            let fall = surf((x - lean_all) as f32).round() as i32 - base;
            let span = fall + look.len + 2 * look.u + (hs(i as f32, 7.7) * fall as f32 * 0.15) as i32;
            Streak { x, ks, phase: (frac(i as f32 * 0.5698 + 0.31) * span as f32) as i32, span: span.max(1), fall }
        })
        .collect()
}

impl Rain {
    /// Take a place in this window. Kept while it rains, even if the crown thins out (low disk):
    /// a shower never jumps. Another size lays the whole picture out again, and this with it.
    #[allow(clippy::too_many_arguments)]
    fn place(&mut self, look: Look, w: i32, gy: i32, crown_x0: f32, pyr: i32, compact: bool, surf: &dyn Fn(f32) -> f32) {
        let key = Some([w, gy, look.u, pyr]);
        if self.key == key {
            return;
        }
        self.key = key;
        self.place = spot(&look, w, gy, crown_x0, compact).map(|(x0, y0, w, h)| Place {
            x0,
            y0,
            w,
            h,
            look,
            streaks: streaks(&look, x0, w, y0 + h, gy, surf),
            cloud: bake(w, h, look.u),
        });
    }
}

// ---------------------------------------------------------------- the picture
/// What lights the shower.
struct Lit<'a> {
    /// night, dawn, day, dusk
    w: [f32; 4],
    /// how far the fire is in, 0..1
    hh: f32,
    /// 256 colours
    flat: bool,
    /// the sun's or moon's place and reach: the cloud is thin over it
    sun: Option<(f32, f32, f32)>,
    /// a bed is in front of the ground here: no splash
    covered: &'a dyn Fn(f32) -> bool,
}

/// Lit, body, shade, belly; the streaks.
type Pal = [Rgb; 5];
const fn pal(v: [u32; 5]) -> Pal {
    [hex(v[0]), hex(v[1]), hex(v[2]), hex(v[3]), hex(v[4])]
}
const NIGHT: Pal = pal([0x66728f, 0x4b5673, 0x3b455f, 0x2d354c, 0x8a9bb0]);
const DUSK: Pal = pal([0xc0a39c, 0x8d86a0, 0x6c6a88, 0x514f6e, 0x7f83a0]);
const DAY: Pal = pal([0xa0acbd, 0x8494aa, 0x66768e, 0x4e5c74, 0x5f7796]);
/// (HD's clouds are white: darker streaks)
const DAY_HD: Rgb = hex(0x4f6788);
/// (the belly is lit from below)
const FIRE: Pal = pal([0x7a5a5c, 0x55424c, 0x40323c, 0x5e2c2e, 0x837e8e]);
/// (HD's hills on fire have the colour of that belly: a darker, greyer one)
const FIRE_HD: Rgb = hex(0x3a2a30);
const STEAM: Rgb = hex(0xb8a8a4);
// 256 colours: exact palette entries
const FLAT_DAY: Pal = pal([0xafafaf, 0x878787, 0x767676, 0x5f5f5f, 0x5f87af]);
const FLAT_NIGHT: Pal = pal([0x5f5f87, 0x4e4e4e, 0x3a3a3a, 0x262626, 0x8787af]);
const FLAT_FIRE: Pal = pal([0x5f5f5f, 0x444444, 0x303030, 0x5f0000, 0xafafaf]);

/// The shower's colours for a light.
fn colours(l: &Lit, hd: bool) -> Pal {
    let (night, dusk, mut day, mut fire) = if l.flat { (FLAT_NIGHT, FLAT_DAY, FLAT_DAY, FLAT_FIRE) } else { (NIGHT, DUSK, DAY, FIRE) };
    if hd {
        day[4] = DAY_HD;
        fire[3] = FIRE_HD;
    }
    std::array::from_fn(|i| {
        let low = l.w[1] + l.w[3];
        let c: Rgb = std::array::from_fn(|j| night[i][j] * l.w[0] + dusk[i][j] * low + day[i][j] * l.w[2]);
        let c = mix(c, fire[i], l.hh);
        if l.flat { snap256(c) } else { c }
    })
}

/// How far a streak that joins at strength `ks` is in at strength `k`.
fn joined(ks: f32, k: f32) -> f32 {
    if ks <= 0.0 { 1.0 } else { ease((k - ks) / 0.12) }
}

/// A `u` x `u` dot with its top left corner at (x, y).
fn dot<P: Paint>(cv: &mut P, x: i32, y: i32, u: i32, c: Rgb, a: f32) {
    for (dx, dy) in (0..u).flat_map(|dy| (0..u).map(move |dx| (dx, dy))) {
        blend(cv, x + dx, y + dy, c, a);
    }
}
fn blend<P: Paint>(cv: &mut P, x: i32, y: i32, c: Rgb, a: f32) {
    if a > 0.0 && cv.ok(x, y) {
        let d = cv.read(x, y);
        cv.put(x, y, mix(d, c, a));
    }
}

impl Rain {
    fn paint<P: Paint>(&self, cv: &mut P, light: &Lit) {
        let p = self.presence();
        let Some(pl) = self.place.as_ref().filter(|_| p > 0.0) else { return };
        let u = pl.look.u;
        let pal = colours(light, u == 2);
        // the cloud gathers first, then the rain falls out of it; it goes the other way round
        let (cloud, wet) = (ease(p / 0.6), ease((p - 0.5) / 0.5));
        let base = pl.y0 + pl.h;
        for s in &pl.streaks {
            let a = wet * joined(s.ks, self.shown.1);
            if a > 0.0 {
                self.streak(cv, pl, s, base, a, pal[4], light);
            }
        }
        for y in 0..pl.h {
            for x in 0..pl.w {
                let v = pl.cloud[(y * pl.w + x) as usize];
                if v == 0 {
                    continue;
                }
                let (x, y) = (pl.x0 + x, pl.y0 + y);
                // the sun glows through it
                let thin = light.sun.is_some_and(|(sx, sy, r)| (x as f32 - sx).hypot(y as f32 - sy) <= r);
                let a = if thin { 0.45 + 0.55 * cl(2.0 * light.hh) } else { 1.0 };
                blend(cv, x, y, pal[v as usize - 1], cloud * a);
            }
        }
    }

    /// One streak where the clock has it, and what its last drop does on the ground.
    #[allow(clippy::too_many_arguments)]
    fn streak<P: Paint>(&self, cv: &mut P, pl: &Place, s: &Streak, base: i32, a: f32, c: Rgb, light: &Lit) {
        let Look { u, len, .. } = pl.look;
        // (4 HD px would be the same speed, but popped on the fire)
        let stride = if u == 2 { 3 } else { 2 };
        let head = (self.step * stride + s.phase as i64).rem_euclid(s.span as i64) as i32;
        for j in 0..len {
            let y = head - j;
            if !(0..s.fall).contains(&y) {
                continue;
            }
            // it comes out of the cloud and ends at the ground without a pop
            let near = |d: i32, over: i32| ((d as f32 / u as f32) / over as f32).min(1.0);
            // (HD moves 3 of its px a step: soft at both ends, so the eye joins the steps up)
            let soft = match (u, j.min(len - 1 - j)) {
                (2, 0 | 1) => 0.4,
                (2, 2 | 3) => 0.7,
                (1, _) if j == len - 1 => 0.85,
                _ => 1.0,
            };
            let v = 0.9 * a * near(y + u, 7) * near(s.fall - y, 7) * soft;
            for dx in 0..u {
                blend(cv, s.x - lean(y) + dx, base + y, c, v);
            }
        }
        // since this column's last drop landed, in standard px
        let since = (head - s.fall).rem_euclid(s.span) / u;
        let (fx, ground) = (s.x - lean(s.fall), base + s.fall);
        if self.still || since >= 12 || (light.covered)(fx as f32) {
            return;
        }
        if since < 5 && light.hh < 1.0 {
            let out = if since >= 2 { 2 * u } else { u };
            for x in [fx - out, fx + out] {
                dot(cv, x, ground - u, u, c, 0.5 * a * (1.0 - light.hh));
            }
        }
        if light.hh > 0.0 {
            // on fire it doesn't splash, it turns to steam
            let r = since / 2;
            let v = 0.42 * (1.0 - r as f32 / 6.0) * a * light.hh;
            for (dx, dy) in [(0, 0), (1, 0), (0, -1), (1, -1), (-1, -1)] {
                dot(cv, fx + dx * u, ground - (2 + r) * u + dy * u, u, STEAM, v);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::tests::{data_colours, nearest_data};
    use super::*;

    /// A data tick at `t` with a load of `q` per core (12 cores).
    pub(crate) fn tick(t: f64, q: f64, machine: f32) -> Tick<'static> {
        Tick {
            act: Act::Real,
            now: 0.0,
            t,
            gate: Gate { seen: true, t, ..Default::default() },
            machine,
            load: q * 12.0,
            cores: 12,
            heat: 1.0,
            flying: false,
            page: None,
            oldest: None,
        }
    }
    /// Is it raining after these (time, load per core, CPU)?
    fn after(ticks: &[(f64, f64, f32)]) -> bool {
        let mut r = Rain::default();
        for &(t, q, m) in ticks {
            r.feed(&tick(t, q, m));
        }
        r.on
    }

    #[test]
    fn rain_starts_over_a_quarter_too_much_and_stops_at_one() {
        assert!(!after(&[(0.0, 1.25, 0.9)]) && after(&[(0.0, 1.26, 0.9)]));
        let on = (0.0, 1.5, 0.9);
        assert!(after(&[on, (20.0, 1.01, 0.9)]), "between the two it stays as it was");
        assert!(after(&[on, (6.0, 0.99, 0.9)]) && !after(&[on, (7.1, 0.99, 0.9)]), "a shower lasts 7 s");
        assert!(!after(&[(0.0, 2.0, 0.49)]) && after(&[(0.0, 2.0, 0.50)]), "it needs a busy CPU");
        assert!(after(&[on, (20.0, 1.5, 0.41)]));
        assert!(after(&[on, (6.0, 1.5, 0.39)]) && !after(&[on, (7.1, 1.5, 0.39)]));
        assert!(!after(&[(50.0, 1.5, 0.9), (10.0, 0.5, 0.9)]), "a clock that stepped back holds nothing");
        for load in [0.0, -3.0, f64::NAN, f64::INFINITY] {
            let mut r = Rain::default();
            assert!(r.feed(&Tick { load, ..tick(0.0, 0.0, 0.9) }).is_none() && !r.on, "load {load}");
        }
        let mut r = Rain::default();
        assert!(r.feed(&Tick { cores: 0, load: 9.0, ..tick(0.0, 0.0, 0.9) }).is_none() && !r.on, "no cores");
    }

    #[test]
    fn the_line_is_said_once_in_ten_minutes() {
        let mut r = Rain::default();
        let shower = |r: &mut Rain, t: f64| {
            r.feed(&tick(t - 20.0, 0.1, 0.9));
            r.feed(&Tick { load: 20.4, ..tick(t, 0.0, 0.9) }).map(|n| n.text)
        };
        assert_eq!(shower(&mut r, 100.0).as_deref(), Some("rain: load 20.4 on 12 cores"));
        assert!(r.feed(&tick(101.0, 1.7, 0.9)).is_none(), "once a shower");
        // that one never reached the footer: it doesn't count
        assert!(shower(&mut r, 200.0).is_some());
        r.said(203.0);
        assert!(shower(&mut r, 503.0).is_none());
        assert!(shower(&mut r, 804.0).is_some());
        let mut r = Rain::default();
        assert_eq!(r.feed(&Tick { cores: 1, load: 2.04, ..tick(0.0, 0.0, 0.9) }).unwrap().text, "rain: load 2.0 on 1 core");
        // nobody is looking at the garden: it waits until somebody does
        let mut r = Rain::default();
        assert!(r.feed(&Tick { gate: Gate::default(), ..tick(0.0, 2.0, 0.9) }).is_none());
        assert!(r.feed(&tick(1.0, 2.0, 0.9)).is_some());
    }

    #[test]
    fn the_shower_keeps_its_place() {
        for (look, cell) in [(HALF, 1), (SD, 2), (HD, 4)] {
            for cols in [20, 40, 60, 70, 80, 100, 120, 140, 160, 200, 280, 400] {
                let w = cols * cell;
                for gy in [12, 18, 30, 61, 100, 150] {
                    let gy = gy * look.u;
                    for crown in [0.3, 0.57, 0.72, 0.78] {
                        let crown = crown * w as f32;
                        for compact in [false, true] {
                            let Some((x0, y0, cw, h)) = spot(&look, w, gy, crown, compact) else { continue };
                            let at = format!("{look:?} {w}x{gy} crown {crown}: {x0},{y0} {cw}x{h}");
                            assert!(x0 >= look.left && (x0 + cw + look.margin) as f32 <= crown, "{at}");
                            assert!(y0 > 2 * look.pyr() && y0 + h + look.room <= gy, "{at}");
                            assert!(cw >= look.least && cw <= look.w && h <= look.h, "{at}");
                        }
                    }
                }
            }
        }
        // (width, ground, crown) of the real gardens at 80, 120, 160 and 200 columns
        // (half blocks: the lower two are gardens made bigger with `g`)
        for (look, sizes) in [
            (HALF, [(80, 26, 46.0), (120, 30, 83.0), (160, 28, 119.0), (200, 36, 141.0)]),
            (SD, [(160, 28, 118.0), (240, 51, 170.0), (320, 61, 242.0), (400, 75, 310.0)]),
            // (HD: 80x36, 120x30, 120x36 and 160x30 cells, where the cloud is flatter)
            (HD, [(320, 72, 202.0), (480, 72, 362.0), (480, 86, 350.0), (640, 86, 510.0)]),
        ] {
            for (w, gy, crown) in sizes {
                assert!(spot(&look, w, gy, crown, w < 150).is_some(), "{look:?} at {w}x{gy}");
            }
        }
        // HD: flatter in a short garden, and none where it would hang on the sprouts' heads
        let height = |gy: i32| spot(&HD, 480, gy, 362.0, false).map(|s| s.3);
        assert_eq!([60, 70, 72, 80, 88, 90, 120].map(height), [None, None, Some(8), Some(16), Some(24), Some(26), Some(26)]);
        // half blocks: none where it would hang behind the leaves
        assert!(spot(&HALF, 120, 22, 83.0, true).is_none() && spot(&HALF, 80, 18, 46.0, true).is_none());
        // small half blocks: never centred on a head, packed or not
        for (w, gy, crown) in [(80, 26, 46.0), (120, 30, 83.0)] {
            let (x0, _, cw, _) = spot(&HALF, w, gy, crown, true).unwrap();
            let mid = x0 as f32 + cw as f32 / 2.0;
            for head in (0..8).flat_map(|i| [12 + 13 * i, 12 + 15 * i]) {
                assert!((mid - head as f32).abs() >= 4.0, "{w} columns: the cloud's middle {mid} over the head at {head}");
            }
        }
        // the crown thins out while it rains (low disk): the shower stays; a resize moves it
        let mut r = Rain::default();
        let flat = |_: f32| 61.0;
        r.place(SD, 320, 61, 242.0, 4, false, &flat);
        let x0 = r.place.as_ref().unwrap().x0;
        r.place(SD, 320, 61, 200.0, 4, false, &flat);
        assert_eq!(r.place.as_ref().unwrap().x0, x0);
        r.place(SD, 400, 75, 310.0, 4, false, &|_| 75.0);
        assert_ne!(r.place.as_ref().unwrap().x0, x0);
    }

    /// A shower at full presence and strength `k` in a 200-column garden.
    fn raining(look: Look, k: f32) -> (Rain, i32, i32) {
        let (w, gy, crown) = [(200, 36, 141.0), (400, 75, 310.0), (800, 146, 624.0)][if look == HALF { 0 } else { look.u as usize }];
        let mut r = Rain { on: true, want: k, ..Default::default() };
        r.frame(&Gate::default(), true);
        r.place(look, w, gy, crown, look.pyr(), false, &|_| gy as f32);
        (r, w, gy)
    }

    #[test]
    fn a_longer_queue_is_wider_and_thicker() {
        for look in [HALF, SD, HD] {
            let (mut last, mut seen) = ((0, 0.0), vec![]);
            for i in 0..=50 {
                let k = i as f32 / 50.0;
                let (r, _, _) = raining(look, k);
                let pl = r.place.as_ref().unwrap();
                let xs: Vec<i32> = pl.streaks.iter().filter(|s| joined(s.ks, k) > 0.5).map(|s| s.x).collect();
                let room = pl.w - lean(pl.streaks[0].fall) - 3;
                let wide = (xs.iter().max().unwrap() - xs.iter().min().unwrap() + 1) as f32 / room as f32;
                assert!(xs.len() >= last.0 && wide >= last.1, "{look:?} at {k}: {} streaks over {wide}, after {last:?}", xs.len());
                last = (xs.len(), wide);
                seen.push(last);
            }
            let (thin, full) = (seen[0], last);
            assert!(thin.0 >= look.few && (0.4..0.7).contains(&thin.1), "{look:?} thin: {thin:?}");
            assert!(full.0 >= 2 * thin.0 && full.1 >= 0.9, "{look:?} full: {full:?}");
        }
    }

    #[test]
    fn the_cloud_has_a_flat_stepped_foot() {
        let show =
            |w, h, u| -> Vec<String> { bake(w, h, u).chunks(w as usize).map(|r| r.iter().map(|&v| ['.', '1', '2', '3', '4'][v as usize]).collect()).collect() };
        for (w, h, u) in [(22, 6, 1), (13, 5, 1), (34, 8, 1), (56, 13, 1), (112, 26, 2)] {
            let g = show(w, h, u);
            // (at the tips of a tiny cloud nothing is left under the steps)
            // every column of the foot is there, in the belly's colour, in two steps up at each end
            for (x, end) in (0..w).map(|x| (x, (x.min(w - 1 - x) as f32 + 0.5) / w as f32)).filter(|c| c.1 > if h < 9 { 0.07 } else { 0.025 }) {
                let up = if end < 0.07 {
                    2 * u
                } else if end < 0.18 {
                    u
                } else {
                    0
                };
                let col: Vec<u8> = g.iter().map(|r| r.as_bytes()[x as usize]).collect();
                assert_eq!(col.iter().rposition(|&c| c == b'4'), Some((h - 1 - up) as usize), "{w}x{h} column {x}");
                assert!(col[(h - up) as usize..].iter().all(|&c| c == b'.'));
            }
            assert!(g[0].contains('1'), "it uses its whole height");
        }
        assert_eq!(show(22, 6, 1), HALF_CLOUD);
        assert_eq!(show(56, 13, 1), SD_CLOUD);
    }
    const HALF_CLOUD: [&str; 6] = [
        "........111...........",
        ".......1222.1111......",
        "...1111222212222111...",
        "..122223333233331221..",
        "..443331331333312344..",
        "....44444444444444....",
    ];
    const SD_CLOUD: [&str; 13] = [
        "....................111111..............................",
        "...................12222221.............................",
        ".................112222222211...1111111.................",
        "................1222222222222.1122222221................",
        "..........11111.2222222222222122222222221...............",
        "........1122222112222222222212112222222221..1111........",
        ".......1222222222111333333311122111222222211222211......",
        "......122222222112221133311222222221133221222222221.....",
        "..11111122333112222222131222222222222133122222222221....",
        ".444222213333222233322212223333333322231223333333322444.",
        ".444444444331333333333323333333333333312333333444444444.",
        "....444444444444444444444444444444444444444444444444....",
        "..........444444444444444444444444444444444444..........",
    ];

    /// Counts the pixels written.
    struct Count {
        w: i32,
        h: i32,
        n: usize,
    }
    impl Paint for Count {
        fn w(&self) -> i32 {
            self.w
        }
        fn h(&self) -> i32 {
            self.h
        }
        fn put(&mut self, _: i32, _: i32, _: Rgb) {
            self.n += 1;
        }
        fn read(&self, _: i32, _: i32) -> Rgb {
            [0.0; 3]
        }
    }

    #[test]
    fn rain_touches_few_pixels() {
        for (look, most) in [(HALF, 250), (SD, 900), (HD, 4800)] {
            let (mut r, w, gy) = raining(look, 1.0);
            for hh in [0.0, 0.5, 1.0] {
                for step in 0..200 {
                    r.step = step;
                    let mut c = Count { w, h: gy + 20, n: 0 };
                    let lit = Lit { w: [0.0, 0.0, 1.0, 0.0], hh, flat: false, sun: None, covered: &|_| false };
                    r.paint(&mut c, &lit);
                    assert!((50..=most).contains(&c.n), "{look:?} hh {hh}: {} px", c.n);
                    for hide in
                        [Gate { past: Some(1.0), ..Default::default() }, Gate { works: true, ..Default::default() }, Gate { still: true, ..Default::default() }]
                    {
                        r.frame(&hide, true);
                        assert!(r.presence() == 0.0 && r.span().is_none());
                        c.n = 0;
                        r.paint(&mut c, &lit);
                        assert_eq!(c.n, 0, "hidden");
                    }
                    r.frame(&Gate::default(), true);
                    let (a, b) = r.span().unwrap();
                    assert!(0.5 < a && a < b && b < 0.78);
                }
            }
        }
    }

    /// A flat picture that remembers what was drawn on it.
    struct Sheet(i32, i32, Vec<Rgb>);
    const PAPER: Rgb = [250.0, 10.0, 250.0];
    impl Paint for Sheet {
        fn w(&self) -> i32 {
            self.0
        }
        fn h(&self) -> i32 {
            self.1
        }
        fn put(&mut self, x: i32, y: i32, c: Rgb) {
            self.2[(y * self.0 + x) as usize] = c;
        }
        fn read(&self, x: i32, y: i32) -> Rgb {
            self.2[(y * self.0 + x) as usize]
        }
    }

    /// Splashes by day, steam on fire, and neither in calm or behind a bed.
    #[test]
    fn drops_end_in_a_splash_or_in_steam() {
        for look in [HALF, SD, HD] {
            let (mut r, w, gy) = raining(look, 1.0);
            // per case, over a whole fall: pixels no streak can reach that turned towards the
            // streaks' colour, and towards the steam's
            let mut feet = |still: bool, hh: f32, bed: bool| {
                r.still = still;
                let lit = Lit { w: [0.0, 0.0, 1.0, 0.0], hh, flat: false, sun: None, covered: &|_| bed };
                let toward = |c: Rgb, to: Rgb| {
                    // (c is a mix of the paper and `to`)
                    let a = (c[1] - PAPER[1]) / (to[1] - PAPER[1]);
                    a > 0.01 && (0..3).all(|j| (PAPER[j] + (to[j] - PAPER[j]) * a - c[j]).abs() < 0.5)
                };
                let (drop, mut splash, mut steam) = (colours(&lit, look.u == 2)[4], 0, 0);
                for step in 0..200 {
                    r.step = step;
                    let mut sheet = Sheet(w, gy + 4, vec![PAPER; (w * (gy + 4)) as usize]);
                    r.paint(&mut sheet, &lit);
                    // the same frame without what lands: `still` and the bed both keep it off
                    let mut bare = Sheet(w, gy + 4, vec![PAPER; (w * (gy + 4)) as usize]);
                    let was = std::mem::replace(&mut r.still, true);
                    r.paint(&mut bare, &Lit { covered: &|_| true, ..lit });
                    r.still = was;
                    for (i, (a, b)) in sheet.2.iter().zip(&bare.2).enumerate().filter(|(_, (a, b))| a != b) {
                        assert!(i as i32 / w >= gy - 8 * look.u, "{look:?}: only at the feet");
                        if *b == PAPER {
                            splash += toward(*a, drop) as usize;
                            steam += toward(*a, STEAM) as usize;
                        }
                    }
                }
                (splash, steam)
            };
            let (splash, steam) = feet(false, 0.0, false);
            assert!(splash > 100 && steam == 0, "{look:?} by day: {splash} splash, {steam} steam");
            let (splash, steam) = feet(false, 1.0, false);
            assert!(splash == 0 && steam > 100, "{look:?} on fire: {splash} splash, {steam} steam");
            for hh in [0.0, 1.0] {
                assert_eq!(feet(true, hh, false), (0, 0), "{look:?} hh {hh}: calm");
                assert_eq!(feet(false, hh, true), (0, 0), "{look:?} hh {hh}: behind a bed");
            }
        }
    }

    #[test]
    fn the_cloud_takes_the_light() {
        for look in [HALF, SD, HD] {
            let (r, w, gy) = raining(look, 1.0);
            let shot = |phase: usize, hh: f32, flat: bool, sun: Option<(f32, f32, f32)>| {
                let mut lit = Lit { w: [0.0; 4], hh, flat, sun, covered: &|_| true };
                lit.w[phase] = 1.0;
                let mut sheet = Sheet(w, gy + 4, vec![PAPER; (w * (gy + 4)) as usize]);
                r.paint(&mut sheet, &lit);
                sheet.2
            };
            let pl = r.place.as_ref().unwrap();
            // a pixel of the cloud's middle, and one far from it
            let px = |dx: i32| ((pl.y0 + pl.h - 1) * w + pl.x0 + pl.w / 2 + dx) as usize;
            let (mid, far) = (px(0), px(pl.w / 4));
            let night = shot(0, 0.0, false, None);
            let lights =
                [&night, &shot(1, 0.0, false, None), &shot(2, 0.0, false, None), &shot(2, 1.0, false, None), &shot(2, 0.0, true, None)].map(|s| s[mid]);
            for (i, a) in lights.iter().enumerate() {
                assert!(lights[..i].iter().all(|b| b != a), "{look:?}: light {i} looks like another: {lights:?}");
            }
            // 256 colours: exact palette entries, day, night and on fire
            for (phase, hh) in [(0, 0.0), (2, 0.0), (2, 1.0)] {
                let c = shot(phase, hh, true, None)[mid];
                assert_eq!(snap256(c), c, "{look:?} phase {phase} hh {hh}");
            }
            // the sun glows through, just where it stands, and not on fire
            let at = Some(((mid as i32 % w) as f32, (mid as i32 / w) as f32, 3.0));
            let sun = shot(0, 0.0, false, at);
            let off = |c: Rgb| (0..3).map(|j| (c[j] - PAPER[j]).abs()).sum::<f32>();
            assert!(off(sun[mid]) < 0.6 * off(night[mid]), "{look:?}: thin over the sun");
            assert_eq!(sun[far], night[far]);
            assert_eq!(shot(0, 1.0, false, at)[mid], shot(0, 1.0, false, None)[mid]);
        }
    }

    /// The cloud gathers before the first drop falls; calm and a garden that comes back on
    /// screen take their state at once.
    #[test]
    fn the_cloud_comes_first_and_calm_comes_at_once() {
        let (mut r, w, gy) = raining(SD, 1.0);
        let mut drawn = |p: f32| {
            r.fade = Fade::new(false, 0.0);
            for k in 0..=(p * FADE * 20.0) as i32 {
                r.fade.step(true, k as f64 / 20.0, FADE, FADE);
            }
            r.shown.0 = r.fade.raw();
            let mut c = Sheet(w, gy + 4, vec![PAPER; (w * (gy + 4)) as usize]);
            r.paint(&mut c, &Lit { w: [0.0, 0.0, 1.0, 0.0], hh: 0.0, flat: false, sun: None, covered: &|_| false });
            let pl = r.place.as_ref().unwrap();
            let cut = ((pl.y0 + pl.h) * w) as usize;
            let n = |s: &[Rgb]| s.iter().filter(|c| **c != PAPER).count();
            (r.fade.raw(), n(&c.2[..cut]), n(&c.2[cut..]))
        };
        let (p, cloud, rain) = drawn(0.4);
        assert!((0.3..0.5).contains(&p) && cloud > 300 && rain == 0, "at {p}: cloud {cloud}, rain {rain}");
        let (p, cloud, rain) = drawn(0.9);
        assert!(cloud > 300 && rain > 60, "at {p}: cloud {cloud}, rain {rain}");
        let eased = |g: Gate, gap: bool| {
            let mut r = Rain::default();
            r.frame(&Gate { t: 1.0, ..Default::default() }, false);
            (r.on, r.want) = (true, 1.0);
            r.frame(&Gate { t: 1.1, ..g }, gap);
            r.shown
        };
        assert_eq!(eased(Gate { calm: true, ..Default::default() }, false), (1.0, 1.0), "calm");
        assert_eq!(eased(Gate::default(), true), (1.0, 1.0), "back on screen");
        let (p, k) = eased(Gate::default(), false);
        assert!(p < 0.1 && k < 0.1, "otherwise it eases: {p} {k}");
    }

    /// What is on show moves on the shared clock's steps only, a little at a time, and gets there.
    #[test]
    fn the_strength_moves_with_the_drops() {
        for fps in [12.0, 24.0, 60.0] {
            let mut r = Rain::default();
            r.frame(&Gate::default(), true);
            (r.on, r.want) = (true, 1.0);
            let mut last = (0, r.shown);
            for k in 1..=(20.0 * fps) as i32 {
                let t = k as f64 / fps;
                let g = Gate { t, clock: t, ..Default::default() };
                r.frame(&g, false);
                let steps = (g.step() - last.0) as f32;
                assert!(steps > 0.0 || r.shown == last.1, "{fps} fps: it moved between two steps");
                assert!((r.shown.1 - last.1.1).abs() <= STEP * steps + 1e-6, "{fps} fps: a jump at {t}");
                last = (g.step(), r.shown);
            }
            assert!(r.shown.0 == 1.0 && r.shown.1 > 0.98, "{fps} fps: {:?}", r.shown);
        }
    }

    /// A window without room for a shower has none, and its flecks go on falling.
    #[test]
    fn no_room_is_no_shower() {
        for (look, w, gy, crown) in [(HALF, 120, 22, 83.0), (HD, 480, 60, 362.0)] {
            let mut r = Rain { on: true, want: 1.0, ..Default::default() };
            r.frame(&Gate::default(), true);
            r.place(look, w, gy, crown, look.pyr(), false, &|_| gy as f32);
            assert!(r.presence() == 1.0 && r.span().is_none() && r.falling() == 0.0, "{look:?}");
        }
        assert_eq!(raining(SD, 1.0).0.falling(), 1.0);
    }

    #[test]
    fn rain_never_wears_data_colours() {
        let bell = hex(0x6b5a7e);
        let far = |a: Rgb, b: Rgb| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        for c in [NIGHT, DUSK, DAY, FIRE, FLAT_DAY, FLAT_NIGHT, FLAT_FIRE].concat().into_iter().chain([DAY_HD, FIRE_HD, STEAM]) {
            let (name, d) = nearest_data(c);
            assert!(d >= 30.0, "{c:?} is {d:.0} from {name} (of {})", data_colours().len());
        }
        assert!(far(DAY[4], bell) >= 30.0 && far(DAY_HD, bell) >= 30.0, "the border's bells");
        for c in [FLAT_DAY, FLAT_NIGHT, FLAT_FIRE].concat() {
            assert_eq!(snap256(c), c, "an exact palette colour");
        }
    }

    #[test]
    fn the_demo_acts_a_shower_and_a_downpour() {
        for (p, q) in [(20.0, 0.4), (33.0, 1.5), (37.0, 1.9), (44.0, 0.4), (70.0, 2.4), (80.0, 0.4)] {
            assert_eq!(acted(Act::Script(p)), Some(q));
        }
        assert_eq!([acted(Act::Real), acted(Act::Rest)], [None, Some(0.4)]);
        assert_eq!(["", "2.4", "NaN", "x"].map(|v| acted(Act::Hold(v)).unwrap()), [1.9, 2.4, 1.9, 1.9]);
    }
}
