//! The heirloom border: six perennials along the grass beside the tree, one for each milestone in
//! days with agent tokens that rootop remembers (`DAYS`), and a seedling in its own ring of stones
//! that shows how near the next one is.
//!
//! The count is the Tokens page's "days grown". Nothing else is read and nothing is kept on disk:
//! if the token cache is made anew, the border shows what is left. The plants are scenery. They
//! hold still, stand behind the characters and give way to a bed that needs their place. They are
//! painted each frame from pixel lists worked out once; colours are worked out only when the light
//! changes (`light`).
mod art;
mod hd;

use super::{Act, Gate, HdScene, Note, Scene, Tick};
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::hd::{px, rig};
use crate::ui::land;
use crate::ui::motion::{Fade, GAP, ease, key};
use std::sync::OnceLock;

/// Seconds of the demo round at which it must show in the final picture (true) or must not
/// (false): checked against a twin without it in `scenes::the_demo_round_shows_every_extra`.
#[cfg(test)]
pub const SHOWS: &[(f64, bool)] = &[(10.0, true), (18.0, true)];

/// The days each plant stands for.
pub const DAYS: [u32; 6] = [3, 10, 30, 75, 150, 300];
const NAMES: [&str; 6] = ["moss cushion", "curl fern", "bell stalk", "papery pod bush", "spiral succulent", "moon tree"];

/// An unlock seen live: the plant rises for `RISE` s; its motes start at `MOTES` s, `MOTE_GAP`
/// apart, and live `MOTE` s.
const RISE: f64 = 3.0;
const MOTES: f64 = 2.2;
const MOTE_GAP: f64 = 0.2;
const MOTE: f64 = 2.0;
const N_MOTES: usize = 5;
/// Presence (s): a plant or a seedling step fades in, gives way to a bed, is taken over, and goes
/// with a lower count.
const IN: f32 = 0.6;
const GIVE_WAY: f32 = 0.6;
const HAND_OVER: f32 = 1.0;
const FEWER: f32 = 2.0;
/// How far a bed's mailbox reaches past the bed, its flag included (HD px).
const MAILBOX: i32 = 16;
/// The demo's plant opens this many seconds into its round.
const DEMO_OPENS: f64 = 12.5;

/// One pixel of a sprite, from its foot (`dy` -1 stands on the grass). `ink`: 0 its colour, 1 the
/// outline's lit side, 2 its dark side.
#[derive(Clone, Copy, Debug)]
struct Px {
    dx: i8,
    dy: i8,
    role: u8,
    ink: u8,
}

/// A look's sprites, each sorted by column.
struct Sheet {
    plants: Vec<Vec<Px>>,
    seeds: Vec<Vec<Px>>,
    /// a plant's edging stones, and the seedling's own ring
    edging: Vec<Px>,
    ring: Vec<Px>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Look {
    Blocks,
    Std,
    Hd,
}

fn from_map(m: art::Map, foot: i8) -> Vec<Px> {
    let mut v = vec![];
    for (j, row) in m.iter().enumerate() {
        for (i, c) in row.bytes().enumerate().filter(|c| c.1 != b'.') {
            v.push(Px { dx: i as i8 - row.len() as i8 / 2, dy: foot + j as i8 - m.len() as i8, role: c, ink: 0 });
        }
    }
    v.sort_unstable_by_key(|p| (p.dx, p.dy));
    v
}

fn sheet(look: Look) -> &'static Sheet {
    static SHEETS: [OnceLock<Sheet>; 3] = [const { OnceLock::new() }; 3];
    let maps = |m: &[art::Map]| m.iter().map(|m| from_map(m, 0)).collect();
    SHEETS[look as usize].get_or_init(|| match look {
        Look::Blocks => {
            Sheet { plants: maps(&art::BLOCKS), seeds: maps(&art::SEED_BLOCKS), edging: from_map(art::STONES_BLOCKS, 1), ring: from_map(art::RING_BLOCKS, 1) }
        }
        Look::Std => Sheet { plants: maps(&art::STD), seeds: maps(&art::SEED_STD), edging: from_map(art::STONES_STD, 1), ring: from_map(art::RING_STD, 1) },
        Look::Hd => Sheet { plants: hd::plants(), seeds: hd::seeds(), edging: hd::edging(), ring: hd::ring() },
    })
}

/// Where the border stands, in standard scene px. It follows the window, never the data.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Slots {
    /// the left slots, nearest the tree first, and how many there are
    left: [i32; 6],
    n: usize,
    /// right of the trunk: the seedling, or (without left slots) the newest plant
    right: Option<i32>,
    /// half a plant's room
    hw: i32,
}

impl Slots {
    /// The slot plant `i` stands in, for good: the row fills toward the tree, and a later plant
    /// takes over the place of the one `n` before it.
    fn of(&self, i: usize) -> Option<usize> {
        (self.n > 0).then(|| self.n - 1 - i % self.n)
    }
    /// Is plant `i` on show in the row, with the first `have` planted?
    fn stands(&self, i: usize, have: usize) -> bool {
        self.n > 0 && i < have && i + self.n >= have
    }
}

/// `pond`: the last column of HD's pond. It is there whenever it fits, so the row is what is left
/// between it and the tree: the newest plants must not stand in a place that never comes free.
fn slots(w: i32, crown_x0: f32, trunk_x: f32, compact: bool, look: Look, pond: Option<i32>) -> Slots {
    // (half blocks: the first plant stands under the crown's rim, clear of the leaves above it and of
    // the weeds by the trunk, or a 160-column window would hold only two)
    let (hw, pitch, inset, rim) = if look == Look::Blocks { (4, 8, 4, 2) } else { (5, 10, 6, -6) };
    let mut s = Slots { hw, ..Default::default() };
    // (97: where a full bed of six ends in a narrow window; HD's has a mailbox at its end)
    let bed = 97 + if look == Look::Hd { MAILBOX / 2 } else { 0 };
    let floor = (w / 2).max(bed + hw + 1).max(pond.map_or(0, |x| x + 2 + hw + 1));
    if !compact {
        // (the first weed, a heavy app, grows at `w - 31`)
        let first = (crown_x0.round() as i32 + rim).min(w - 33 - hw);
        for k in 0..6 {
            let x = first - k * pitch;
            if x < floor {
                break;
            }
            s.left[k as usize] = x;
            s.n += 1;
        }
    }
    let x = w - inset;
    s.right = (x >= hw && (x - hw) as f32 >= trunk_x + 6.0).then_some(x);
    s
}

/// How many plants `n` days have opened.
fn planted(n: u32) -> usize {
    DAYS.iter().filter(|d| n >= **d).count()
}

/// The next plant and the seedling's step toward it (0..=3); none once all six stand.
fn step_of(n: u32) -> Option<(usize, usize)> {
    let next = planted(n);
    let goal = *DAYS.get(next)?;
    let prev = if next == 0 { 0 } else { DAYS[next - 1] };
    Some((next, (4 * (n - prev) / (goal - prev)).min(3) as usize))
}

fn news(p: usize) -> String {
    let next = DAYS.get(p + 1).map(|d| format!(" · next at {d}")).unwrap_or_default();
    // (the plant and its days fit the footer of 80 columns; what follows may be cut)
    format!("{} · {} days remembered{next}", NAMES[p], DAYS[p])
}

/// The count to go by on this tick (`None`: nothing settled yet).
fn days(i: &Tick) -> Option<u32> {
    match i.act {
        Act::Real => i.page.map(|p| p.day.active),
        Act::Script(p) => Some(if p >= DEMO_OPENS { 150 } else { 149 }),
        Act::Hold(v) => Some(v.parse().unwrap_or(300)),
        Act::Rest => Some(149),
    }
}

#[derive(Default)]
pub struct Border {
    /// the last settled count
    days: Option<u32>,
    /// (unix time, count) at each change since the start, newest last, at most 8 (for Rewind)
    log: Vec<(f64, u32)>,
    /// the plant opening, and the scene time it began
    open: Option<(usize, f64)>,
    /// presence: the plants in the row; in the right slot the 6 plants, then the 4 seedling steps
    left: [Fade; 6],
    right: [Fade; 10],
    /// which plant's colours each seedling step's bud wears (kept while it fades out)
    bud: [u8; 4],
    slots: Slots,
    /// where each plant of the row is drawn: when its slot moves (HD's pond was dug elsewhere) it
    /// fades out here first, then in there
    at: [Option<i32>; 6],
    /// the window (canvas px) of the last frame
    size: (i32, i32),
    /// left slots a bed needs
    taken: [bool; 6],
    last_t: f64,
    /// colours by role: body, lit edge, dark edge; and the light they were worked out for
    lut: Vec<[Rgb; 3]>,
    lut_key: u64,
    #[cfg(test)]
    pub touched: usize,
    #[cfg(test)]
    pub luts: usize,
}

/// What the painter needs of a look's garden, in its own px.
struct Ground<'a> {
    look: Look,
    /// the first row of soil at a column, and the crown's lowest leaf there
    surf: &'a dyn Fn(i32) -> i32,
    leaf: &'a dyn Fn(i32) -> i32,
}

/// A sprite where it stands.
struct Put<'a> {
    x: i32,
    sy: i32,
    /// how much of it is still in the soil (px)
    down: i32,
    alpha: f32,
    bud: Option<u8>,
    px: &'a [Px],
}

impl Border {
    pub fn feed(&mut self, i: &Tick) -> Option<Note> {
        let live = i.gate.seen && !i.gate.calm && !i.gate.still;
        let p = self.count(days(i), i.now, i.t, live)?;
        Some(Note { text: news(p), secs: 6.0, log: None, passing: false })
    }

    /// Take the settled count in. Some(plant): a day that was lived through opened it.
    fn count(&mut self, days: Option<u32>, when: f64, t: f64, live: bool) -> Option<usize> {
        let n = days?; // (not settled: keep what was known)
        let old = self.days.replace(n);
        if old == Some(n) {
            return None;
        }
        if self.log.len() >= 8 {
            self.log.remove(0);
        }
        self.log.push((when, n));
        let old = old?; // the first count: the plants are simply there
        if n < old {
            return None; // (one that is still rising fades where it is: `paint`)
        }
        let p = (0..6).rev().find(|&i| old < DAYS[i] && DAYS[i] <= n)?;
        if n - old > 1 {
            return None; // days found in old logs: they fade in, and are no news
        }
        let held = self.slots.of(p).is_some_and(|k| self.taken[k]);
        if live && !held && self.open.is_none_or(|o| o.0 != p) {
            // (it is all there from the start: rising out of the soil is its entrance)
            self.open = Some((p, t));
            if self.slots.n > 0 {
                self.left[p] = Fade::new(true, t);
            } else {
                self.right[p] = Fade::new(true, t);
            }
        }
        Some(p)
    }

    /// The count to show: now, or at the moment Rewind is at (it never goes back before the start).
    fn shown(&self, past: Option<f64>) -> u32 {
        let Some(t) = past else { return self.days.unwrap_or(0) };
        self.log.iter().rev().find(|l| l.0 <= t).or(self.log.first()).map_or(0, |l| l.1)
    }

    pub fn snap(&mut self) {
        // (a fade that was never stepped takes its end at the next frame)
        self.left = Default::default();
        self.right = Default::default();
        self.open = None;
    }

    /// (Before the first count there is nothing to show, but the fades are stepped all the same, so
    /// a count that comes late, after a long first read, fades in.)
    pub fn draw(&mut self, cv: &mut Canvas, sc: &Scene, g: &Gate) {
        let blocks = cv.pxc == 1;
        let look = if blocks { Look::Blocks } else { Look::Std };
        self.place(slots(cv.w, sc.tree.crown_x0(), sc.tree.trunk_x(), sc.si.compact, look, None), sc.si.t, &|x, reach| {
            sc.si.beds.iter().any(|b| x + reach >= (b.x0 - 1) as f32 && x - reach <= (b.x1 + 1) as f32)
        });
        let (gr, heat) = (&sc.grade, sc.si.heat);
        let q = |v: f32, k: f32| (v * k).round() as i32;
        let [a, b, c, d] = gr.w.map(|v| q(v, 100.0));
        let k = [look as i32, sc.flat as i32, (sc.si.hour * 6.0) as i32, q(heat, 20.0), q(sc.si.mem, 25.0), a, b, c, d];
        self.light(light_key(&k), |role, c| {
            let mut o = gr.g(c, 0.0);
            // (a breath of their own colour by night, and the moon tree is the palest thing there)
            o = mix(o, c, own(role) * gr.night());
            o = charred(o, heat);
            [if sc.flat { land::snap256(o) } else { o }; 3]
        });
        let ground = Ground { look, surf: &|x| sc.tree.surf(x as f32).round() as i32, leaf: &|x| sc.tree.crown_bottom(x).unwrap_or(-1) };
        self.paint(cv, &ground, sc.si.t, g);
    }

    pub fn draw_hd(&mut self, cv: &mut Canvas, sc: &HdScene, g: &Gate) {
        let (geo, l) = (&sc.layer.geo, sc.l);
        // (the beds and the pond of the layer on show, so they and the plants change together)
        let pond = geo.spots.pond.map(|q| q.1 / 2);
        self.place(slots(cv.w / 2, geo.cx0 / 2.0, geo.tx / 2.0, sc.si.compact, Look::Hd, pond), sc.si.t, &|x, reach| {
            let (a, b) = ((x - reach) * 2.0, (x + reach) * 2.0);
            geo.beds.iter().any(|q| b >= (q.x0 - 2) as f32 && a <= (q.x1 + if q.lift == 0 { MAILBOX } else { 2 }) as f32)
        });
        let heat = sc.si.heat;
        let k = [Look::Hd as i32, (sc.si.hour * 30.0).round() as i32, (heat * 20.0).round() as i32, (l.m.snow * 8.0) as i32];
        self.light(light_key(&k), |role, c| {
            // a step darker than a sprout, then the dusk's grade as the layer takes it
            let mut o = l.tone(c, 0.62, Some(0.5));
            o = mix(o, rig::grade_at(&l.m.grade, px::lum(o)), l.m.grade_k);
            if b"xwW".contains(&role) {
                o = mix(o, c, own(role) * l.m.night);
            }
            o = charred(o, heat);
            [o, mix(o, px::INK, 0.42), mix(o, px::INK, 0.60)]
        });
        let leaf = &sc.layer.leaf_bottom;
        let ground = Ground {
            look: Look::Hd,
            surf: &|x| geo.surf_at(x as f32).round() as i32,
            leaf: &|x| if x >= 0 { leaf.get(x as usize).copied().unwrap_or(-1) } else { -1 },
        };
        self.paint(cv, &ground, sc.si.t, g);
    }

    /// This frame's slots, and which of them `hit(x, reach)` says a bed needs. One that was taken
    /// is free again only 2 px clear of it, so an edge that wobbles doesn't make a plant blink.
    fn place(&mut self, s: Slots, t: f64, hit: &dyn Fn(f32, f32) -> bool) {
        let fresh = s != self.slots || !(0.0..GAP).contains(&(t - self.last_t));
        self.slots = s;
        for k in 0..6 {
            let was = self.taken[k] && !fresh;
            self.taken[k] = k < s.n && hit(s.left[k] as f32, s.hw as f32 + if was { 2.0 } else { 0.0 });
        }
    }

    /// The colours for this light, worked out only when its key changes.
    fn light(&mut self, key: u64, lit: impl Fn(u8, Rgb) -> [Rgb; 3]) {
        if self.lut_key == key && !self.lut.is_empty() {
            return;
        }
        self.lut_key = key;
        self.lut.resize(128, [[0.0; 3]; 3]);
        for (role, c) in art::PAL {
            self.lut[role as usize] = if role == b'*' { [hex(c), hex(c), hex(art::MOTE_RIM)] } else { lit(role, hex(c)) };
        }
        #[cfg(test)]
        {
            self.luts += 1;
        }
    }

    fn paint(&mut self, cv: &mut Canvas, gr: &Ground, t: f64, g: &Gate) {
        #[cfg(test)]
        {
            self.touched = 0;
        }
        let gap = !(0.0..GAP).contains(&(t - self.last_t));
        if !g.moves() || self.open.is_some_and(|(_, t0)| t < t0 || t - t0 > MOTES + MOTE_GAP * N_MOTES as f64 + MOTE || (gap && self.last_t >= t0)) {
            self.open = None;
        }
        let snap = gap || g.calm || self.size != (cv.w, cv.h);
        (self.last_t, self.size) = (t, (cv.w, cv.h));
        let n = self.shown(g.past);
        let (have, s) = (planted(n), self.slots);
        let fade = |f: &mut Fade, on: bool, dout: f32| {
            if g.calm {
                *f = Fade::new(on, t);
            }
            f.step(on, t, IN, dout)
        };
        let k = if gr.look == Look::Hd { 2 } else { 1 };
        let sheet = sheet(gr.look);
        let open = self.open;
        let mut todo: [Option<(Put, &[Px])>; 16] = [const { None }; 16];
        let put = |i: Option<usize>, x: i32, a: f32, px: &'static [Px], bud: Option<u8>| {
            let sy = (gr.surf)(x * k);
            let tall = -px.iter().map(|p| p.dy as i32).min().unwrap_or(0);
            let u = open.filter(|o| Some(o.0) == i).map_or(1.0, |o| ease(((t - o.1) / RISE) as f32));
            let stones = if bud.is_some() { &sheet.ring } else { &sheet.edging };
            (Put { x: x * k, sy, down: ((1.0 - u) * tall as f32).round() as i32, alpha: a, bud, px }, stones.as_slice(), u)
        };
        let mut stones_a = [0.0f32; 16];
        for i in 0..6 {
            let slot = s.of(i);
            let x = slot.map(|k| s.left[k]);
            if snap || self.at[i].is_none() || self.left[i].raw() <= 0.0 {
                self.at[i] = x;
            }
            let moves = self.at[i] != x;
            let taken = slot.is_some_and(|k| self.taken[k]);
            let on = s.stands(i, have) && !taken && !moves;
            let dout = if i >= have {
                FEWER
            } else if taken || moves {
                GIVE_WAY
            } else {
                HAND_OVER
            };
            let a = fade(&mut self.left[i], on, dout);
            if a > 0.0
                && let Some(x) = self.at[i]
            {
                let (p, st, u) = put(Some(i), x, a, &sheet.plants[i], None);
                (todo[i], stones_a[i]) = (Some((p, st)), a * u);
            }
        }
        let step = step_of(n).filter(|_| s.n > 0 && n > 0);
        if let Some((next, k)) = step {
            self.bud[k] = next as u8;
        }
        for i in 0..10 {
            let on = s.right.is_some() && if i < 6 { s.n == 0 && i + 1 == have } else { step.is_some_and(|q| q.1 == i - 6) };
            let dout = if i < 6 && i >= have { FEWER } else { HAND_OVER };
            let a = fade(&mut self.right[i], on, dout);
            if a > 0.0
                && let Some(x) = s.right
            {
                let (px, bud) = if i < 6 { (&sheet.plants[i], None) } else { (&sheet.seeds[i - 6], Some(self.bud[i - 6])) };
                let (p, st, u) = put((i < 6).then_some(i), x, a, px, bud);
                (todo[6 + i], stones_a[6 + i]) = (Some((p, st)), a * u);
            }
        }
        for (j, (p, stones)) in todo.iter().enumerate().filter_map(|(j, p)| p.as_ref().map(|p| (j, p))) {
            self.sprite(cv, gr, p);
            // (each stone lies on the lip at its own column: the knoll slopes)
            self.stones(cv, gr, p.x, stones, stones_a[j]);
        }
        if let Some((p, t0)) = open {
            if p >= have {
                // the count fell: it fades as high as it had risen, without motes
                if self.left[p].raw() <= 0.0 && self.right[p].raw() <= 0.0 {
                    self.open = None;
                }
                return;
            }
            let x = if s.n > 0 { self.at[p] } else { s.right };
            let a = if s.n > 0 { self.left[p].get() } else { self.right[p].get() };
            if let Some(x) = x {
                let tall = -sheet.plants[p].iter().map(|p| p.dy as i32).min().unwrap_or(0);
                self.motes(cv, (x * k) as f32, ((gr.surf)(x * k) - tall) as f32, k, t - t0, a);
            }
        }
    }

    fn dot(&mut self, cv: &mut Canvas, x: i32, y: i32, c: Rgb, a: f32) {
        cv.blend(x, y, c, a);
        #[cfg(test)]
        {
            self.touched += 1;
        }
    }

    fn sprite(&mut self, cv: &mut Canvas, gr: &Ground, s: &Put) {
        let (mut col, mut leaf) = (i32::MIN, -1);
        for p in s.px {
            let (x, y) = (s.x + p.dx as i32, s.sy + p.dy as i32 + s.down);
            if x != col {
                (col, leaf) = (x, (gr.leaf)(x)); // (once a column: the standard tree looks it up)
            }
            if y <= leaf || (s.down > 0 && y >= s.sy) {
                continue;
            }
            let role = match (s.bud, p.role) {
                (Some(b), b'W') => art::BUD[b as usize].0,
                (Some(b), b'w') => art::BUD[b as usize].1,
                (_, r) => r,
            };
            let c = self.lut[role as usize][p.ink as usize];
            self.dot(cv, x, y, c, s.alpha);
        }
    }

    fn stones(&mut self, cv: &mut Canvas, gr: &Ground, cx: i32, stones: &[Px], a: f32) {
        for p in stones {
            let x = cx + p.dx as i32;
            let c = self.lut[p.role as usize][0];
            self.dot(cv, x, (gr.surf)(x) + p.dy as i32, c, a);
        }
    }

    /// A few pale motes off a plant that just opened: `u` s in, from (x, top), at scale `k`.
    fn motes(&mut self, cv: &mut Canvas, x: f32, top: f32, k: i32, u: f64, a: f32) {
        let kf = k as f32;
        // (one after another is not side by side, or they would hang together as a chain)
        const PLACE: [f32; N_MOTES] = [0.0, -2.0, 1.0, -1.0, 2.0];
        for (j, place) in PLACE.into_iter().enumerate() {
            let v = (u - MOTES - MOTE_GAP * j as f64) as f32;
            if !(0.0..MOTE as f32).contains(&v) {
                continue;
            }
            let al = 0.8 * a * (v / 0.3).min(1.0) * ((MOTE as f32 - v) / 0.8).min(1.0);
            let sway = 1.5 * (1.7 * v + j as f32).sin();
            let mx = (x + kf * (place * 2.0 + sway)).round() as i32;
            let my = (top - kf * 5.0 * v).round() as i32;
            let [c, _, rim] = self.lut[b'*' as usize];
            if k == 1 {
                self.dot(cv, mx, my, c, al);
                continue;
            }
            // (HD's are 2x2 with a jade rim: its day sky is as pale as they are)
            for (dx, dy) in (0..16).map(|o| (o % 4, o / 4)) {
                let (ex, ey) = (dx % 3 == 0, dy % 3 == 0);
                if !(ex && ey) {
                    self.dot(cv, mx + dx - 1, my + dy - 1, if ex || ey { rim } else { c }, al);
                }
            }
        }
    }
}

/// A light's key (no allocation: it is asked for every frame).
fn light_key(parts: &[i32]) -> u64 {
    parts.iter().fold(0, |h, v| key(&[&u64::to_le_bytes(h), &v.to_le_bytes()]))
}

/// How much of its own colour a role keeps by night: more for the light ones, so a dark plant
/// keeps a lit edge against the dark hills.
fn own(role: u8) -> f32 {
    if b"lhgBPVxwW".contains(&role) { 0.5 } else { 0.2 }
}

/// On fire the border chars, as the land does (it carries no flames: those are the runs').
fn charred(c: Rgb, heat: f32) -> Rgb {
    let l = px::lum(c);
    let to = hex(if l < 0.3 {
        0x171111
    } else if l < 0.6 {
        0x302422
    } else {
        0x4a3c38
    });
    mix(c, to, px::sm(2.2, 2.9, heat))
}

#[cfg(test)]
impl Border {
    /// Tests: this many days, settled at unix time `when` and scene time `t`. `live`: someone is
    /// watching, so a plant acts its opening.
    pub fn settle(&mut self, days: u32, when: f64, t: f64, live: bool) -> Option<usize> {
        self.count(Some(days), when, t, live)
    }
    pub fn known(&self) -> Option<u32> {
        self.days
    }
    /// The plants on show at all, and the worked-out body colour of a role.
    pub fn on_show(&self) -> Vec<usize> {
        (0..6).filter(|&i| self.left[i].raw() > 0.0 || self.right[i].raw() > 0.0).collect()
    }
    pub fn tone(&self, role: u8) -> Rgb {
        self.lut[role as usize][0]
    }
    /// The columns the slots may paint in (first, last), at `k` px to a standard one.
    pub fn rooms(&self, k: i32) -> Vec<(i32, i32)> {
        let s = &self.slots;
        s.left[..s.n].iter().copied().chain(s.right).map(|x| ((x - s.hw) * k, (x + s.hw) * k)).collect()
    }
}

#[cfg(test)]
mod tests;
