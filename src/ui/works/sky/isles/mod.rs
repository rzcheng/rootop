//! Project Islands: one for each project, floating over the rooms. It grows with the turns
//! finished there today ([`build`]): a balloon brings each one home, and what it makes comes up
//! when its parcel is down. Those who work there are out on the grass ([`life`]); whoever waits
//! for you has an amber lantern out at the rim. Where they float: [`place`].
//!
//! What keeps still is drawn once into a layer per island and pasted every frame; only what moves
//! is drawn live. Art is in `u` (an HD px at scale 1).

mod brush;
mod build;
mod life;
mod place;
#[cfg(test)]
mod show;

use super::{Frame, Out};
use crate::tokens::util::fnv;
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, WHITE, hex as hx, mix};
use crate::ui::hd::px::{Light, Paint};
use crate::ui::views::Pen;
use crate::ui::works::board::{Plot, money};
use crate::ui::works::draw::{self, AMBER};
use crate::ui::works::hues::pair as hue;
use brush::{Brush, Layer, ember, h2, sunlit};
use build::{Form, N, THINGS, level, parcels};
use life::{JOBS, Job, Now};
use place::{Room, Say, Slot, below};
use ratatui::layout::Rect;

/// Seconds: to a new place, in from afar (or off), a new thing coming up, a state's change, and
/// one drawing turning into another.
const GLIDE: f64 = 4.0;
const DRIFT: f64 = 7.0;
const GROW: f64 = 1.5;
const TURN: f64 = 0.9;
const FADE: f64 = 0.7;
/// A balloon's way, in parts of its time: over the island, the parcel down, gone.
const OVER: f32 = 0.78;
const DOWN: f32 = 0.90;
const GONE: f32 = 1.22;
/// A second balloon waits so long after the last, and so long after the last to the same island.
const NEXT: f64 = 3.5;
const SAME: f64 = 11.0;
/// no balloon waits longer than this for its turn
const WAIT: f64 = 60.0;
/// Rows kept free under the agents' list, for what hangs there.
const SPARE: i32 = 4;
/// A whale comes by so often.
const WHALE: f64 = 260.0;

/// Something on its way from one value to another, by the clock.
#[derive(Clone, Copy, Debug)]
struct Ease {
    from: f32,
    to: f32,
    t0: f64,
    dur: f64,
}
impl Ease {
    fn at(v: f32) -> Ease {
        Ease { from: v, to: v, t0: f64::NEG_INFINITY, dur: 1.0 }
    }
    fn u(&self, t: f64) -> f32 {
        if self.t0 == f64::NEG_INFINITY { 1.0 } else { ((t - self.t0) / self.dur).clamp(0.0, 1.0) as f32 }
    }
    fn get(&self, t: f64) -> f32 {
        let u = self.u(t);
        self.from + (self.to - self.from) * u * u * (3.0 - 2.0 * u)
    }
    /// up past its size a little and back (down: plainly)
    fn pop(&self, t: f64) -> f32 {
        if self.to < self.from {
            return self.get(t);
        }
        let q = self.u(t) - 1.0;
        self.from + (self.to - self.from) * (1.0 + 2.4 * q * q * q + 1.4 * q * q)
    }
    fn moves(&self, t: f64) -> bool {
        self.u(t) < 1.0
    }
    fn go(&mut self, to: f32, t: f64, dur: f64) {
        if (to - self.to).abs() > 1e-4 {
            *self = Ease { from: self.get(t), to, t0: t, dur };
        }
    }
    fn set(&mut self, v: f32) {
        *self = Ease::at(v);
    }
}

/// An island as drawn, and what it was drawn from.
struct Picture {
    ink: Layer,
    ax: f32,
    ay: f32,
    form: Form,
    s: f32,
    far: f32,
    light: u64,
    grown: [f32; N],
    /// its windows lit (someone is at work)
    lit: bool,
    /// when it was painted
    at: f64,
}

/// Someone on an island: at work there, or waiting for you.
struct Folk {
    id: String,
    work: Ease,
    wait: Ease,
}

struct Isle {
    name: String,
    hue: u8,
    slot: Slot,
    x: Ease,
    y: Ease,
    g: Ease,
    /// its rock's depth, for what hangs from it
    d: Ease,
    /// here (0 in the far haze, coming or going)
    here: Ease,
    gone: bool,
    /// half its width now
    w: Ease,
    grown: [Ease; N],
    heap: Ease,
    landed: f64,
    work: Ease,
    /// how many wait for you
    need: Ease,
    crash: Ease,
    turn: f64,
    folk: Vec<Folk>,
    /// the turns that are home, and the newest one seen
    home: u32,
    seen: f64,
    pic: Option<Picture>,
    was: Option<(Picture, f64)>,
    /// where its sign was drawn last
    plate: Option<Rect>,
    /// its sign is there (1), or steps back while another glides past it (0)
    shown: Ease,
    /// how far it steps back while another project is in focus (`f`)
    back: Ease,
}

/// Finished work on its way.
struct Flight {
    to: String,
    t0: f64,
    dur: f64,
    says: String,
    label: Ease,
    home: bool,
}

/// What the islands remember between frames.
#[derive(Default)]
pub struct State {
    isles: Vec<Isle>,
    flights: Vec<Flight>,
    /// when it was last drawn, and how big
    last: Option<f64>,
    size: (i32, i32, i32),
}

#[cfg(test)]
impl State {
    /// How long ago the island in the oldest light was painted.
    pub fn behind(&self, t: f64) -> f64 {
        self.isles.iter().filter_map(|s| s.pic.as_ref()).map(|q| t - q.at).fold(0.0, f64::max)
    }
}

/// What an island's light is, as a number.
fn light_key(l: &Light) -> u64 {
    let m = &l.m;
    let v = [m.key[0], m.key[1], m.key[2], m.key_k, m.amb[0], m.amb[1], m.amb[2], m.amb_k, m.haze[0], m.haze[2], m.night];
    fnv(&v.iter().flat_map(|x| x.to_bits().to_le_bytes()).collect::<Vec<u8>>())
}

/// How wide it is with so many things on it (of what it can be).
fn wide(slot: &Slot, done: u32) -> f32 {
    if slot.say == Say::Rock { slot.w } else { slot.w * (0.62 + 0.38 * (level(done) as f32 / 13.0).min(1.0).sqrt()) }
}

/// How far what is at `x0..x1`, its top at `y` (std px), can rise: not into the agents' list, nor
/// what hangs under it.
fn rise(f: &Frame, x0: f32, x1: f32, y: f32) -> f32 {
    let l = &f.list;
    let beside = x1 < l.x as f32 * 2.0 - 4.0 || x0 > (l.x + l.width) as f32 * 2.0 + 4.0;
    if beside { f32::MAX } else { (y - ((l.y + l.height) as i32 + SPARE) as f32 * 4.0).max(0.0) }
}

impl Isle {
    fn new(g: &Plot, slot: Slot) -> Isle {
        let mut s = Isle {
            name: g.name.clone(),
            hue: g.hue,
            slot,
            x: Ease::at(slot.x),
            y: Ease::at(slot.y),
            g: Ease::at(slot.g),
            d: Ease::at(slot.d),
            here: Ease::at(1.0),
            gone: false,
            w: Ease::at(wide(&slot, g.done)),
            grown: [Ease::at(0.0); N],
            heap: Ease::at(parcels(g.done) as f32),
            landed: f64::NEG_INFINITY,
            work: Ease::at(!g.work.is_empty() as i32 as f32),
            need: Ease::at(g.waiting.len() as f32),
            crash: Ease::at(g.crashed as i32 as f32),
            turn: 0.5 + g.hue as f64,
            folk: vec![],
            home: g.done,
            seen: g.fins.first().map_or(0.0, |f| f.end),
            pic: None,
            was: None,
            plate: None,
            shown: Ease::at(1.0),
            back: Ease::at(0.0),
        };
        for (e, t) in s.grown.iter_mut().zip(&THINGS) {
            e.set((t.from <= g.done) as i32 as f32);
        }
        s
    }
    /// So many turns are home: what they bring comes up (or, at midnight, goes).
    fn bring(&mut self, done: u32, t: f64, snap: bool) {
        if done == self.home && !snap {
            return;
        }
        let up = done > self.home;
        self.home = done;
        let mut wait = 0.0;
        for (e, th) in self.grown.iter_mut().zip(&THINGS) {
            let to = (th.from <= done) as i32 as f32;
            if snap {
                e.set(to);
            } else if to != e.to {
                e.go(to, t + wait, GROW);
                wait += if up { 0.35 } else { 0.12 };
            }
        }
        let (w, n) = (wide(&self.slot, done), parcels(done) as f32);
        if snap {
            self.w.set(w);
            self.heap.set(n);
        } else {
            self.w.go(w, t, GROW * 1.4);
            self.heap.go(n, t, if n > self.heap.to { 0.45 } else { GROW * 0.7 });
            if up {
                self.landed = t;
            }
        }
    }
    fn to(&mut self, slot: Slot, t: f64, snap: bool) {
        if snap {
            for (e, v) in [(&mut self.x, slot.x), (&mut self.y, slot.y), (&mut self.g, slot.g), (&mut self.d, slot.d)] {
                e.set(v);
            }
            self.was = None;
        } else if self.slot != slot {
            for (e, v) in [(&mut self.x, slot.x), (&mut self.y, slot.y), (&mut self.g, slot.g), (&mut self.d, slot.d)] {
                e.go(v, t, GLIDE);
            }
        }
        if self.slot.w != slot.w || self.slot.say != slot.say || snap {
            self.w.set(wide(&slot, self.home));
        }
        self.slot = slot;
    }
    fn form(&self, t: f64) -> Form {
        Form { w: self.w.get(t), d: self.slot.d, own: self.hue as i32, mini: self.slot.mini }
    }
    /// Lights in the windows: while someone is here (by day nobody can tell).
    fn lit(&self, l: &Light) -> bool {
        self.work.to > 0.0 || self.need.to > 0.0 || l.m.night < 0.3
    }
    /// How high and low its picture reaches (u).
    fn reach(f: &Form) -> (f32, f32, f32) {
        (f.w * 1.04 + 34.0, build::TOP + 8.0, (f.d * 1.5 + 16.0).max(build::islet_y(f) + 30.0))
    }
    fn paint(&self, f: &Frame, t: f64, light: u64) -> Picture {
        let (form, s) = (self.form(t), self.slot.g * f.k as f32 / 2.0);
        let (hw, up, down) = Self::reach(&form);
        let (ax, ay) = ((hw * s).round(), (up * s).round());
        // (the standard look: painted bigger, then each px the mean; a detail is a px at least, and at
        // its own size they are all specks)
        let n = if f.k > 1 || s >= 0.7 { 1 } else { 2 + (s < 0.35) as i32 };
        let m = n as f32;
        let mut ink = Layer::new(ax as i32 * 2 * n, (ay as i32 + (down * s) as i32) * n);
        // (the light as it falls at its place)
        let mut l = *f.l;
        (l.sx, l.sy) = ((l.sx - (self.slot.x * f.k as f32 - ax)) * m, (l.sy - (self.slot.y * f.k as f32 - ay)) * m);
        let grown = self.grown.map(|e| e.pop(t).max(0.0));
        let lit = self.lit(f.l);
        Brush { cv: &mut ink, l: &l, s: s * m, ox: ax * m, oy: ay * m, t, hue: hue(self.hue), far: self.slot.far, a: 1.0, lit: if lit { 1.0 } else { 0.1 } }
            .isle(&form, &grown);
        let mut ink = if n > 1 { ink.small(n) } else { ink };
        // (a bush, or the mean of two colours, may still be amber)
        ink.px.iter_mut().for_each(|p| [p[0], p[1], p[2]] = ember([p[0], p[1], p[2]], l.m.heat));
        Picture { ink: ink.seal(), ax, ay, form, s, far: self.slot.far, light, grown, lit, at: t }
    }
}

pub fn draw(p: &mut Pen, cv: &mut Canvas, f: &Frame, st: &mut State, out: &mut Out) {
    let t = f.t;
    let size = (f.w, f.sky, f.k);
    // (the first frame, calm, or back after a while on another page: as things are)
    let fresh = st.last.is_none_or(|l| (t - l).abs() > 4.0);
    let snap = f.calm || fresh || st.size.2 != f.k;
    let dt = st.last.map_or(0.0, |l| (t - l).clamp(0.0, 0.25));
    (st.last, st.size) = (Some(t), size);
    let room = Room {
        list: (f.list.x * 2) as f32,
        right: (f.right * 2) as f32,
        foot: ((f.list.height as i32).max((f.sky * 2 / 5).clamp(5, 18)) + SPARE) as f32 * 4.0,
        floor: f.floor as f32,
        k: f.k,
    };
    settle(f, st, &room, snap, out);
    update(f, st, snap, dt);
    // ---------- the pictures: all that are missing, and of those in an old light one a frame (the
    // one painted longest ago, so each has its turn while the sky goes on changing)
    let light = light_key(f.l);
    let old = |s: &Isle| s.pic.as_ref().filter(|q| q.light != light).map(|q| q.at);
    let turn = (0..st.isles.len()).filter(|&i| old(&st.isles[i]).is_some()).min_by(|&a, &b| old(&st.isles[a]).partial_cmp(&old(&st.isles[b])).unwrap());
    for (i, s) in st.isles.iter_mut().enumerate() {
        let form = s.form(t);
        let sc = s.slot.g * f.k as f32 / 2.0;
        let grown = s.grown.map(|e| e.pop(t).max(0.0));
        let stale = match &s.pic {
            None => true,
            Some(q) if (q.s, q.far, q.form.d, q.form.mini, q.lit) != (sc, s.slot.far, form.d, form.mini, s.lit(f.l)) => {
                if !snap && let Some(q) = s.pic.take() {
                    s.was = Some((q, t));
                }
                true
            }
            Some(q) => q.form != form || q.grown != grown || (q.light != light && (snap || turn == Some(i))),
        };
        if stale {
            s.pic = Some(s.paint(f, t, light));
        }
        if s.was.as_ref().is_some_and(|w| t - w.1 > FADE || snap) {
            s.was = None;
        }
    }
    // ---------- draw: the far ones first
    traffic(cv, f);
    let mut order: Vec<usize> = (0..st.isles.len()).collect();
    order.sort_by(|&a, &b| st.isles[b].slot.far.total_cmp(&st.isles[a].slot.far));
    for &i in &order {
        island(cv, f, &st.isles[i], i);
    }
    let mut words = balloons(cv, f, st);
    let mut taken: Vec<Rect> = vec![Rect { height: f.list.height + SPARE as u16, ..f.list }];
    if f.picked
        && let Some(c) = f.card
    {
        taken.push(c);
    }
    for s in st.isles.iter().filter(|s| s.gone) {
        if let Some(r) = s.plate {
            plaque(cv, f.k, r, mix(hx(0x3a2a1e), hue(s.hue).1, 0.5), (s.here.get(t) * 1.6 - 0.6).max(0.0) * f.show);
        }
    }
    // (those that wait first: where two signs glide over each other, the later one steps back)
    let mut turn: Vec<usize> = (0..f.b.plots.len()).collect();
    turn.sort_by_key(|&i| f.b.plots[i].waiting.is_empty());
    for pi in turn {
        if let Some(s) = st.isles.iter_mut().find(|s| s.name == f.b.plots[pi].name && !s.gone) {
            sign(p, cv, f, s, pi, out);
        }
    }
    taken.extend(out.signs.iter().map(|s| s.0));
    if out.more > 0 && f.show > 0.5 {
        let s = format!("+{} more", out.more);
        let x = f.list.x as i32 - s.chars().count() as i32 - 1;
        pill(cv, f.k, (x - 1, 0, s.chars().count() as i32 + 2), [10.0, 14.0, 18.0], 0.55);
        p.over(x.max(0) as u16, 0, &s, draw::SEC, false);
    }
    labels(p, cv, f, st, &mut words, &mut taken);
}

/// Who has an island, and where it goes.
fn settle(f: &Frame, st: &mut State, room: &Room, snap: bool, out: &mut Out) {
    let (t, plots) = (f.t, &f.b.plots);
    let slots = place::place(plots.len(), room);
    // no room for all: those who wait for you first, then as they came
    let mut show: Vec<usize> = (0..plots.len()).collect();
    if slots.len() < plots.len() {
        show.sort_by_key(|&i| (plots[i].waiting.is_empty(), i));
        show.truncate(slots.len());
        show.sort_unstable();
        out.more = plots.len() - slots.len();
    }
    for s in &mut st.isles {
        if !s.gone && !show.iter().any(|&i| plots[i].name == s.name) {
            s.gone = true;
            s.here.go(0.0, t, DRIFT * 0.6);
            let (hw, top) = s.slot.span();
            let up = rise(f, s.x.to - hw - 26.0, s.x.to + hw, s.y.to - top);
            s.x.go(s.x.to - 26.0, t, DRIFT);
            s.y.go(s.y.to - up.min(30.0), t, DRIFT);
        }
    }
    st.isles.retain(|s| !s.gone || (!snap && s.here.moves(t)));
    for (&i, slot) in show.iter().zip(&slots) {
        let g = &plots[i];
        if let Some(s) = st.isles.iter_mut().find(|s| s.name == g.name) {
            if s.gone {
                s.gone = false;
                s.here.go(1.0, t, TURN);
                s.x.go(slot.x, t, GLIDE);
                s.y.go(slot.y, t, GLIDE);
            }
            s.to(*slot, t, snap);
            s.hue = g.hue;
        } else {
            let mut s = Isle::new(g, *slot);
            if !snap {
                // in from afar, a little from above and the right (but not through the list)
                let (hw, top) = slot.span();
                let up = rise(f, slot.x - hw, slot.x + hw, slot.y - top).min(22.0);
                let free = rise(f, slot.x - hw, slot.x + hw + 34.0, slot.y - top - up);
                let dx = if free > 0.0 { 34.0 } else { (f.list.x as f32 * 2.0 - 4.0 - slot.x - hw).clamp(0.0, 34.0) };
                s.here = Ease { from: 0.0, to: 1.0, t0: t, dur: DRIFT * 0.5 };
                s.x = Ease { from: slot.x + dx, to: slot.x, t0: t, dur: DRIFT };
                s.y = Ease { from: slot.y - up, to: slot.y, t0: t, dur: DRIFT };
            }
            st.isles.push(s);
        }
    }
}

/// What changed on them since the last frame.
fn update(f: &Frame, st: &mut State, snap: bool, dt: f64) {
    let t = f.t;
    if snap {
        st.flights.clear();
    }
    for s in &mut st.isles {
        let Some(g) = f.b.plots.iter().find(|g| g.name == s.name).filter(|_| !s.gone) else { continue };
        // a turn that ended since: its balloon
        let new: Vec<_> = g.fins.iter().take_while(|x| x.end > s.seen + 1e-3).take(4).collect();
        s.seen = g.fins.first().map_or(s.seen, |x| x.end.max(s.seen));
        if !snap {
            for x in new.into_iter().rev() {
                let last = st.flights.iter().map(|q| q.t0).fold(f64::NEG_INFINITY, f64::max);
                let same = st.flights.iter().filter(|q| q.to == s.name).map(|q| q.t0).fold(f64::NEG_INFINITY, f64::max);
                let t0 = t.max(last + NEXT).max(same + SAME);
                // (on a very busy day the last of a long queue just counts)
                if t0 > t + WAIT {
                    continue;
                }
                let who = x.who.map_or("a finished turn", |i| f.b.agents[i].name.as_str());
                st.flights.push(Flight {
                    to: s.name.clone(),
                    t0,
                    dur: (17.0 + f.ground as f64 * 0.09).min(36.0),
                    says: format!("\u{2713} {}", crate::tokens::peek::one_line(who, 26)),
                    label: Ease::at(0.0),
                    home: false,
                });
            }
        }
        for q in st.flights.iter_mut().filter(|q| q.to == s.name && !q.home) {
            q.home = (t - q.t0) / q.dur >= DOWN as f64;
        }
        let air = st.flights.iter().filter(|q| q.to == s.name && !q.home).count() as u32;
        // (more came at once than fly, or midnight: as the count says)
        s.bring(g.done.saturating_sub(air), t, snap);
        for (e, to) in [(&mut s.work, !g.work.is_empty() as i32 as f32), (&mut s.need, g.waiting.len() as f32), (&mut s.crash, g.crashed as i32 as f32)] {
            if snap { e.set(to) } else { e.go(to, t, if to > e.to { TURN } else { TURN * 1.6 }) }
        }
        let back = f.focus.is_some_and(|p| p != s.name) as i32 as f32;
        if snap {
            s.back.set(back)
        } else {
            s.back.go(back, t, TURN * 0.5)
        }
        s.turn += dt * 0.75 * s.work.get(t) as f64;
        // who is out on the grass
        for &i in &g.agents {
            let id = &f.b.agents[i].id;
            if !s.folk.iter().any(|q| &q.id == id) {
                s.folk.push(Folk { id: id.clone(), work: Ease::at(0.0), wait: Ease::at(0.0) });
            }
        }
        for q in &mut s.folk {
            let is = |v: &[usize]| v.iter().any(|&i| f.b.agents[i].id == q.id) as i32 as f32;
            let (a, b) = (is(&g.work), is(&g.waiting));
            if snap {
                q.work.set(a);
                q.wait.set(b);
            } else {
                q.work.go(a, t, TURN * 0.7);
                q.wait.go(b, t, TURN * 0.7);
            }
        }
        s.folk.retain(|q| q.work.to > 0.0 || q.wait.to > 0.0 || q.work.moves(t) || q.wait.moves(t));
    }
    st.flights.retain(|q| t - q.t0 < q.dur * GONE as f64);
}

/// One island and all that lives on it.
fn island(cv: &mut Canvas, f: &Frame, s: &Isle, i: usize) {
    let t = f.t;
    let a = s.here.get(t) * (1.0 - 0.5 * s.back.get(t));
    let k = f.k as f32;
    let (x, y, g) = (s.x.get(t), s.y.get(t), s.g.get(t));
    // (up and down by an HD px or two, each at its own time; a whole standard px would be a jolt)
    let turn = (i % 4) as f64 + i as f64 / f.b.plots.len().max(1) as f64;
    let still = f.calm || f.k == 1 || s.slot.say == Say::Rock;
    let bob = if still { 0.0 } else { ((t * 0.5 + turn * std::f64::consts::FRAC_PI_2).sin() * 1.06) as f32 };
    let (ox, oy) = ((x * k).round(), (y * k).round() + (bob * k).round());
    let sc = g * k / 2.0;
    let form = s.form(t);
    let grown = s.grown.map(|e| e.pop(t).max(0.0));
    let now = Now { grown: &grown, work: s.work.get(t), turn: s.turn as f32, parcels: s.heap.get(t), landed: (t - s.landed) as f32 };
    let mut b = Brush { cv: &mut *cv, l: f.l, s: sc, ox, oy, t, hue: hue(s.hue), far: s.slot.far, a, lit: 1.0 };
    b.beams(&form, &now);
    let Some(pic) = &s.pic else { return };
    if let Some((was, t0)) = &s.was {
        let u = ((t - t0) / FADE) as f32;
        was.ink.paste(b.cv, (was.ax, was.ay), (ox, oy), sc / was.s, a * (2.0 - 2.0 * u).min(1.0));
        pic.ink.paste(b.cv, (pic.ax, pic.ay), (ox, oy), sc / pic.s, a * (2.0 * u).min(1.0));
    } else {
        pic.ink.paste(b.cv, (pic.ax, pic.ay), (ox, oy), sc / pic.s, a);
    }
    b.alive(&form, &now);
    folk(&mut b, &form, s, t);
    let high = if form.mini { build::TOP_MINI } else { build::TOP }.min(oy / sc - 2.0);
    b.rain(&form, s.crash.get(t), high);
    let (n, room) = if s.slot.say == Say::Rock { (1.0, oy / sc - 1.0) } else { (3.0, 99.0) };
    b.lanterns(&form, s.need.get(t).min(n), room, f.calm);
}

/// Those at work on it, each at its own place and its own thing; whoever waits for you, by the
/// lantern.
fn folk(b: &mut Brush<Canvas>, form: &Form, s: &Isle, t: f64) {
    let d = form.flip();
    // (big enough to be someone)
    let size = (0.95 / b.s).clamp(1.0, 1.6);
    let mut free = if form.mini { vec![Job::Carry, Job::Hammer, Job::Read] } else { JOBS.to_vec() };
    if s.slot.say == Say::Rock {
        free.truncate(2);
    }
    let mut waits = 0;
    for q in &s.folk {
        let seed = (fnv(q.id.as_bytes()) % 9973) as i32;
        let (a, w) = (q.work.pop(t), q.wait.pop(t));
        if a > 0.02 && !free.is_empty() {
            let job = free.remove(seed as usize % free.len());
            let (x, z, face) = match job {
                Job::Carry => {
                    // to and fro along the front, a rest at each end
                    let per = 17.0 + h2(seed, 3) as f64 * 5.0;
                    let u = (t / per + h2(seed, 2) as f64).rem_euclid(1.0) as f32;
                    let way = |v: f32| ((v - 0.06) / 0.38).clamp(0.0, 1.0);
                    let (v, face) = if u < 0.5 { (way(u), 1.0) } else { (1.0 - way(u - 0.5), -1.0) };
                    (-0.48 + 1.0 * v, 0.97, face)
                }
                Job::Hammer => (if form.mini { 0.12 } else { 0.30 }, 0.75, -1.0),
                Job::Water => (-0.76, 0.9, 1.0),
                Job::Fish => (0.93, 0.8, 1.0),
                Job::Sweep => (-0.24, 0.45, -1.0),
                Job::Read => (0.58, 0.65, -1.0),
                Job::Wave => (0.0, 1.0, 1.0),
            };
            let x = x * form.w * d;
            b.sub((x, form.gy(x, z)), a * size, |b| b.sprout(job, face * d, seed));
        }
        if w > 0.02 && waits < 3 {
            let x = (-0.90 * form.w + 8.4 * size * waits as f32) * d;
            waits += 1;
            b.sub((x, form.gy(x, 0.9)), w * size, |b| b.sprout(Job::Wave, -d, seed));
        }
    }
}

/// Far behind the islands: a few birds by day, and every few minutes a whale.
fn traffic(cv: &mut Canvas, f: &Frame) {
    if f.floor < 44 || f.l.m.heat > 2.0 {
        return;
    }
    let k = f.k as f32;
    let u = (f.t / WHALE + 0.35).rem_euclid(1.0) * WHALE;
    let z = (f.floor as f32 / 80.0).clamp(0.6, 1.3);
    let long = (f.w * 2) as f32 + 90.0 * z;
    let x = u as f32 * 5.5 - 45.0 * z;
    if x < long && !f.calm {
        let y = f.floor as f32 * 0.52 + (f.t * 0.23).sin() as f32 * 4.0;
        Brush { cv: &mut *cv, l: f.l, s: k / 2.0 * z, ox: x * k, oy: y * k, t: f.t, hue: hue(0), far: 0.30, a: 1.0, lit: 1.0 }.whale();
    }
    if f.l.m.night > 0.5 {
        return;
    }
    let wide = (f.w * 2) as f64 + 80.0;
    let x = (f.t * 5.0 + 260.0).rem_euclid(wide) as f32 - 40.0;
    let y = f.floor as f32 * 0.16 + (f.t * 0.11).sin() as f32 * 5.0;
    for j in 0..5 {
        let q = j as f32 - 2.0;
        let (bx, by) = (x - q.abs() * 6.0 + (f.t * 0.4 + j as f64).sin() as f32, y + q * 3.4);
        let flap = (f.t * 3.2 + j as f64 * 1.3).sin() as f32;
        Brush { cv: &mut *cv, l: f.l, s: k / 2.0, ox: bx * k, oy: by * k, t: f.t, hue: hue(0), far: 0.0, a: 0.8, lit: 1.0 }.bird(flap);
    }
}

/// Cells (x, y, width) darkened for a line of text.
fn pill(cv: &mut Canvas, k: i32, (x, y, w): (i32, i32, i32), c: Rgb, a: f32) {
    for yy in y * 4 * k..(y + 1) * 4 * k {
        for xx in x * 2 * k..(x + w) * 2 * k {
            if cv.ok(xx, yy) {
                cv.blend(xx, yy, c, a);
            }
        }
    }
}

fn len(s: &str) -> i32 {
    s.chars().count() as i32
}

/// A dark board over the cells `r`, its rim in `rim`, its corners off.
fn plaque(cv: &mut Canvas, k: i32, r: Rect, rim: Rgb, a: f32) {
    let (x0, y0) = (r.x as i32 * 2 * k, r.y as i32 * 4 * k);
    let (x1, y1) = (x0 + r.width as i32 * 2 * k, y0 + r.height as i32 * 4 * k);
    for yy in y0 - k..y1 + k {
        for xx in x0..x1 {
            if cv.ok(xx, yy) {
                let edge = yy < y0 || yy >= y1 || xx < x0 + k || xx >= x1 - k;
                // (its corners off)
                if edge && (xx < x0 + k || xx >= x1 - k) && (yy < y0 || yy >= y1) {
                    continue;
                }
                if edge { cv.blend(xx, yy, rim, a) } else { cv.blend(xx, yy, hx(0x171310), 0.90 * a) }
            }
        }
    }
}

/// The steps a sign's rim breathes in, either way of its middle: at most 8 of 255 levels each.
const RIM_STEPS: f32 = 5.0;

/// A project's sign under its island, on two ropes (in a low sky: on the rock). A click on it
/// picks who waits there longest, else its first agent.
fn sign(p: &mut Pen, cv: &mut Canvas, f: &Frame, s: &mut Isle, pi: usize, out: &mut Out) {
    let (g, k, t) = (&f.b.plots[pi], f.k, f.t);
    let tint = hue(g.hue).1;
    let (cx, cy, gs) = (s.x.get(t), s.y.get(t), s.g.get(t));
    let a = s.here.get(t);
    let say = s.slot.say;
    let need = g.waiting.len();
    let waits = |room: i32| {
        let all = [crate::attention::need_you(need), format!("{need} wait{}", if need == 1 { "s" } else { "" }), format!("\u{25cf}{need}")];
        all.iter().find(|s| len(s) <= room).unwrap_or(&all[2]).clone()
    };
    let cost = g.cost.filter(|_| f.show_cost).map_or(String::new(), money);
    let own = len(&g.name);
    // the words: the name, then the rest by the room there is
    let (wc, rows, right) = match say {
        Say::Full => (26.max(own + len(&cost) + 5).min(s.slot.cols.max(23)), 2, String::new()),
        Say::Slim | Say::Rock => {
            // (short of room: closer to the rim, then without the count; the name comes first)
            let mut pad = if say == Say::Rock { 3 } else { 5 };
            let mut r = if need > 0 { waits(s.slot.cols - pad - own.min(12)) } else { format!("\u{2713}{}", g.done) };
            if own + len(&r) + pad > s.slot.cols {
                pad = 3;
            }
            if need == 0 && own + len(&r) + pad > s.slot.cols {
                (pad, r) = (2, String::new());
            }
            let w = own + len(&r) + pad;
            (if say == Say::Rock { s.slot.cols } else { w.min(s.slot.cols) }, 1, r)
        }
    };
    let form = Form { d: s.d.get(t), ..s.form(t) };
    let y = match say {
        Say::Rock => (cy / 4.0).round() as i32,
        _ => ((cy + below(form.d) * gs / 2.0 + 2.5) / 4.0).ceil() as i32,
    };
    let y = y.min(f.floor / 4 - rows).max(0);
    let x = ((cx / 2.0 - wc as f32 / 2.0).round() as i32).clamp(1, (f.w - wc - 1).max(1));
    // (who waits: the rim breathes amber, in steps too small to see: it runs round every sign, and
    // each change of it is sent to the terminal)
    let w = s.need.get(t).min(1.0);
    let beat = if f.calm { 1.0 } else { 0.72 + 0.28 * ((t * 2.6).sin() as f32 * RIM_STEPS).round() / RIM_STEPS };
    // (another project is in focus: its words and its rim let down)
    let back = 0.6 * s.back.get(t);
    let rim = mix(mix(mix(hx(0x3a2a1e), tint, 0.5), AMBER, w * beat), hx(0x171310), back);
    let r = Rect { x: x as u16, y: y as u16, width: wc as u16, height: rows as u16 };
    let clear = !out.signs.iter().any(|q| q.0.intersects(r));
    if f.calm {
        s.shown.set(clear as i32 as f32)
    } else {
        s.shown.go(clear as i32 as f32, t, if clear { 0.5 } else { 0.3 })
    }
    let a = a * s.shown.get(t) * f.show;
    let y0 = y * 4 * k;
    if say != Say::Rock {
        // (from the rock, not past it)
        let hw = form.w * gs / 2.0;
        let rope = sunlit(f.l, hx(0x6a5644), 0.7);
        for q in [x + 3, x + wc - 4] {
            let to = ((q * 2) as f32 + 0.5).clamp(cx - hw, cx + hw);
            let from = to.clamp(cx - hw * 0.72, cx + hw * 0.72);
            let top = cy + form.under((from - cx) * 2.0 / gs) * gs / 2.0 - 1.5;
            let (r0, r1) = ((top * k as f32) as i32, y0);
            let mut last = (from * k as f32).round() as i32;
            for yy in r0..r1 {
                let u = (yy - r0 + 1) as f32 / (r1 - r0).max(1) as f32;
                let xx = ((from + (to - from) * u) * k as f32).round() as i32;
                for xx in last.min(xx)..=last.max(xx) {
                    cv.blend(xx, yy, rope, a);
                }
                last = xx;
            }
        }
    }
    plaque(cv, k, r, rim, a);
    s.plate = Some(r);
    if !clear {
        return;
    }
    out.signs.push((r, pi));
    let abs = Rect { x: p.area.x + r.x, y: p.area.y + r.y, ..r };
    if let Some(&who) = g.waiting.first().or(g.agents.first()) {
        out.hits.push((abs, who));
        // (the island itself too)
        let hw = (form.w * gs / 4.0) as i32;
        let (c0, c1) = (((cx / 2.0) as i32 - hw).max(0), ((cx / 2.0) as i32 + hw).min(f.w - 1));
        let r0 = ((cy - 24.0 * gs) / 4.0).max(0.0) as i32;
        if c1 > c0 && y > r0 {
            out.hits.push((Rect { x: p.area.x + c0 as u16, y: p.area.y + r0 as u16, width: (c1 - c0) as u16, height: (y - r0) as u16 }, who));
        }
    }
    if a < 0.35 {
        return;
    }
    let ink = |c: Rgb| mix(hx(0x171310), c, ((a - 0.35) / 0.65).clamp(0.0, 1.0) * (1.0 - back));
    let gap = !right.is_empty() as i32;
    let side = if say == Say::Rock || (say == Say::Full && wc < 26) || (say == Say::Slim && wc < own + len(&right) + 4 + gap) { 1 } else { 2 };
    let (c0, end) = ((x + side) as u16, x + wc - side);
    let name = |room: i32| crate::tokens::peek::one_line(&g.name, room.max(1) as usize);
    let title = ink(mix(tint, WHITE, 0.35));
    if say == Say::Full {
        let room = wc - side * 2 - len(&cost) - 1;
        p.over(c0, r.y, &name(room), title, true);
        p.over((end - len(&cost)) as u16, r.y, &cost, ink(draw::SEC), false);
        let at = match (g.work.len(), g.agents.len()) {
            (0, 0) => "nobody here".to_string(),
            (0, _) if need > 0 => "at a halt".to_string(),
            (0, _) => "resting".to_string(),
            (n, _) => format!("{n} at work"),
        };
        let inner = wc - side * 2;
        let (s, c) = if need == 0 { (format!("\u{2713}{} today", g.done), draw::SEC) } else { (waits(inner - len(&at) - 1), AMBER) };
        if len(&at) + len(&s) < inner {
            p.over(c0, r.y + 1, &at, ink(draw::SEC), false);
        }
        p.over((end - len(&s)) as u16, r.y + 1, &s, ink(c), need > 0);
    } else {
        p.over(c0, r.y, &name(wc - side * 2 - len(&right) - gap), title, true);
        p.over((end - len(&right)) as u16, r.y, &right, ink(if need == 0 { draw::SEC } else { AMBER }), need > 0);
    }
}

/// Where a balloon's label goes: whose flight, the middle column and the row, and its colour.
struct Word {
    flight: usize,
    cx: i32,
    row: i32,
    hue: u8,
    /// far enough off the ground, and not there yet
    up: bool,
}

/// Finished work on its way home.
fn balloons(cv: &mut Canvas, f: &Frame, st: &State) -> Vec<Word> {
    let (t, k) = (f.t, f.k as f32);
    let mut words = vec![];
    for (i, q) in st.flights.iter().enumerate() {
        let u = ((t - q.t0) / q.dur) as f32;
        let Some(s) = st.isles.iter().find(|s| s.name == q.to).filter(|_| u > 0.0) else { continue };
        let form = s.form(t);
        let (ix, iy, g) = (s.x.get(t), s.y.get(t), s.g.get(t));
        // (it can be told from afar, whatever the island's size)
        let z = (g * 0.9).clamp(0.62, 1.25);
        let up = z / 2.0;
        let land = form.landing();
        let (lx, ly) = (ix + land.0 * g / 2.0, iy + land.1 * g / 2.0);
        // from the meadow beside the leaflings, lying there as the islands do, so no two cross
        let (m0, m1) = (112.0f32.min(f.w as f32), (f.right * 2 - 8) as f32);
        let x0 = m0 + (m1 - m0) * (ix / (f.right * 2) as f32).clamp(0.0, 1.0);
        // up beside its island (on the side with more sky, nearer to where it starts), then in over it
        let out = form.w * g / 2.0 + 15.0 * up;
        let side = if ix + out > (f.list.x * 2) as f32 - 8.0 && iy < ((f.list.height as i32 + SPARE) * 4) as f32 + 20.0 {
            -1.0
        } else if ix - out < 14.0 || x0 > ix {
            1.0
        } else {
            -1.0
        };
        let by = ix + side * out;
        let (rope0, low) = (6.0, 16.0);
        let over = ly - (rope0 + 6.8 + low) * up;
        let smooth = |u: f32| u * u * (3.0 - 2.0 * u);
        let v = (u / OVER).clamp(0.0, 1.0);
        let y0 = f.ground as f32 - 8.0 * up;
        let v1 = (v / 0.72).min(1.0);
        let mut x = x0 + (by - x0) * smooth(v1) + (lx - by) * smooth(((v - 0.62) / 0.38).clamp(0.0, 1.0));
        let mut y = y0 + (over - y0) * (0.6 * v + 0.4 * smooth(v)).min(1.0).powf(0.92);
        let mut rope = rope0 + low * smooth(((u - OVER) / (DOWN - OVER)).clamp(0.0, 1.0));
        let (tx, mut a) = (x, smooth((u / 0.05).clamp(0.0, 1.0)));
        if u > DOWN {
            // lighter now: up and away
            let v = (u - DOWN) / (GONE - DOWN);
            let (hw, high) = (14.0 * up, y - 34.0 * up);
            let to = if rise(f, x - hw, x + hw + 34.0, high - 48.0) > 0.0 { form.flip() } else { -1.0 };
            let climb = rise(f, x - hw + to.min(0.0) * 34.0, x + hw, high).min(48.0);
            x += 34.0 * v * v * to;
            y -= climb * (v * v * 11.0 + v) / 12.0;
            a = 1.0 - smooth(((v - 0.45) / 0.55).clamp(0.0, 1.0));
            rope = rope0;
        }
        // it sways on the way, and is still over the grass
        let way = if u > DOWN { ((u - DOWN) * 6.0).min(1.0) } else { (v * 8.0).min(1.0) * ((OVER - u) * 7.0).clamp(0.0, 1.0) };
        x += ((t * 0.7 + q.t0).sin() as f32) * 2.5 * smooth(way);
        let grow = 0.35 + 0.65 * smooth((u / 0.05).clamp(0.0, 1.0));
        Brush { cv: &mut *cv, l: f.l, s: up * k * grow, ox: x * k, oy: y * k, t, hue: hue(s.hue), far: 0.0, a, lit: 1.0 }.balloon(rope, u < DOWN);
        words.push(Word {
            flight: i,
            cx: (tx / 2.0).round() as i32,
            row: ((y + (rope0 + 8.0) * up) / 4.0).ceil() as i32,
            hue: s.hue,
            up: u > 0.07 && u < OVER - 0.05,
        });
    }
    words
}

/// Whose work each balloon carries, under its parcel, where nothing else is written (by the cell,
/// so it keeps off the sway).
fn labels(p: &mut Pen, cv: &mut Canvas, f: &Frame, st: &mut State, words: &mut [Word], taken: &mut Vec<Rect>) {
    for o in words {
        let q = &mut st.flights[o.flight];
        let w = len(&q.says) + 2;
        let cx = (o.cx - w / 2).clamp(0, f.w - w);
        let r = Rect { x: cx as u16, y: o.row.max(0) as u16, width: w as u16, height: 1 };
        // (it starts to go a row before it would touch something, so it can fade)
        let wide = Rect { y: r.y.saturating_sub(1), height: 3, ..r };
        let clear = o.row >= 0 && (o.row + 1) * 4 <= f.ground - 4 && !taken.iter().any(|o| o.intersects(r));
        let free = o.up && clear && !taken.iter().any(|o| o.intersects(wide));
        q.label.go(free as i32 as f32, f.t, if free { 0.5 } else { 0.25 });
        let b = q.label.get(f.t) * f.show;
        if clear && b > 0.02 {
            pill(cv, f.k, (cx, o.row, w), [14.0, 18.0, 24.0], 0.72 * b);
            if b > 0.4 {
                p.over(cx as u16 + 1, o.row as u16, &q.says, mix([60.0, 66.0, 74.0], mix(hue(o.hue).1, WHITE, 0.55), (b - 0.4) / 0.6), false);
            }
            taken.push(r);
        }
    }
}
