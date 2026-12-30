//! Rare visitors: two old giants pass along the horizon, each for one true thing.
//!
//! - **Cloudback**, a whale of cloud with moss on its back: today is the biggest day of agent
//!   tokens rootop remembers.
//! - **The Old Tortoise**, a pine on its shell: a run that is still going began over 24 hours ago.
//!
//! They come when the fact begins and at each full hour while it holds, never by chance; when the
//! fact is not known nobody comes. A pass is 11 s and a pure function of the seconds in it: out of
//! a bank of cloud, along the lane, back into the bank. The maps are in `visitors/art.rs`.
mod art;

use super::{Act, Gate, HdScene, Note, Scene, Tick};
use crate::progress::Run;
use crate::tokens::page::Page;
use crate::tokens::util;
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::garden::{Bed, St};
use crate::ui::{land, motion};

/// Seconds of the demo round at which it must show in the final picture (true) or must not
/// (false): checked against a twin without it in `scenes::the_demo_round_shows_every_extra`.
#[cfg(test)]
pub const SHOWS: &[(f64, bool)] = &[(6.0, true), (14.0, false), (48.0, true)];

/// How long a pass takes, and the quiet after it (s).
pub const DUR: f64 = 11.0;
const REST: f64 = 5.0;
/// How long a visitor waits for a free sky (s): then it does not come.
const PATIENCE: f64 = 600.0;
const DAY: f64 = 86_400.0;
/// A garden drawn this lately (s) is on screen: the slowest frame rate is one a second.
const FRESH: f64 = 1.5;
/// Where `ROOTOP_DEMO_SHOW` holds a pass: up, mid-lane, mist over the whale.
const HOLD: f32 = 5.2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Guest {
    Whale,
    Tortoise,
}
impl Guest {
    const BOTH: [Guest; 2] = [Guest::Whale, Guest::Tortoise];
    pub fn name(self) -> &'static str {
        match self {
            Guest::Whale => "Cloudback",
            Guest::Tortoise => "the Old Tortoise",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Pass {
    guest: Guest,
    /// scene time
    t0: f64,
}

#[derive(Default)]
pub struct Visitors {
    pass: Option<Pass>,
    /// who waits for a free sky, and since when (scene time)
    due: [Option<f64>; 2],
    /// the last known answer to "is today the record?", with its local day
    rec: Option<(i32, bool)>,
    /// the day whose record was already news, and the last run told of: its path, and its start
    /// in whole seconds (a new run may write to the same file)
    whale_day: Option<i32>,
    told_run: (String, i64),
    /// the last full local hour seen, and the last whole second worked out
    last_h: Option<i64>,
    sec: i64,
    days: Option<util::Days>,
    /// the demo: who the script had on stage at the last tick, so each comes once
    acted: Option<Guest>,
    /// `ROOTOP_DEMO_SHOW`
    pub hold: Option<Guest>,
    /// no room for this one in the last frame drawn
    shut: [bool; 2],
    /// when the garden was last drawn (scene time): a strip too short to draw has no room at all
    drawn: Option<f64>,
    /// a shower reaching the lane fades a pass out
    dim: motion::Fade,
    /// the stages of this window
    stages: Option<(Window, [Option<Stage>; 2])>,
    /// the pass they were laid out for (its start): each pass picks its own place
    laid: Option<f64>,
    /// tests: pixels written by the last draw, the visitor's place (x, body top), and its skin's
    /// and outline's colours
    #[cfg(test)]
    pub touched: usize,
    #[cfg(test)]
    pub at: Option<(f32, f32)>,
    #[cfg(test)]
    pub skin: Option<(Rgb, Rgb)>,
}

/// Who the demo has on stage `p` seconds into its round, and for how long already.
fn demo(p: f64) -> Option<(Guest, f64)> {
    [(Guest::Whale, 1.0), (Guest::Tortoise, 43.5)].into_iter().map(|(g, t0)| (g, p - t0)).find(|(_, s)| (0.0..DUR).contains(s))
}

/// The fact in words, the figure first: at 80 columns the footer keeps about 28 letters of a line.
pub fn words(who: Guest, page: Option<&Page>, run: Option<&Run>) -> Option<String> {
    match who {
        // (the page's own figure for today: the one its rank was worked out from)
        Guest::Whale => page.map(|p| format!("record day: {} tokens, best of {} days", crate::fmt::count(p.day.week[6].work()), p.day.active)),
        Guest::Tortoise => run.map(|r| format!("over 24h: {} still running", crate::fmt::trunc(&r.label, 24))),
    }
}

fn passes(words: &str, who: Guest) -> String {
    format!("{words} · {} passes by", who.name())
}

// ---------------------------------------------------------------- when they come
impl Visitors {
    /// Send one now; one that is still on its way stays.
    pub fn act(&mut self, who: Guest, t: f64) {
        if self.on_stage(t).is_none() {
            self.pass = Some(Pass { guest: who, t0: t });
        }
    }
    /// `E` calls one: does it come? (Not in calm, without room, or while one is on its way.)
    pub fn call(&mut self, who: Guest, t: f64, g: &Gate) -> bool {
        let comes = g.seen && g.moves() && self.room(who, t) && self.on_stage(t).is_none();
        if comes {
            self.act(who, t);
        }
        comes
    }
    /// Is there a garden on screen with room for `who`?
    fn room(&self, who: Guest, t: f64) -> bool {
        !self.shut[who as usize] && self.drawn.is_some_and(|d| (0.0..=FRESH).contains(&(t - d)))
    }
    /// Who is on stage at scene time `t`, and for how many seconds.
    pub fn on_stage(&self, t: f64) -> Option<(Guest, f32)> {
        if let Some(g) = self.hold {
            return Some((g, HOLD));
        }
        self.pass.map(|p| (p.guest, t - p.t0)).filter(|(_, s)| (0.0..DUR).contains(s)).map(|(g, s)| (g, s as f32))
    }
    /// A crossfade carries the change (Rewind): a pass under way is over.
    pub fn snap(&mut self) {
        self.pass = None;
    }

    pub fn feed(&mut self, i: &Tick) -> Option<Note> {
        self.hold = None;
        match i.act {
            Act::Rest => None,
            Act::Hold(v) => {
                self.hold = Some(if v == "tortoise" { Guest::Tortoise } else { Guest::Whale });
                None
            }
            Act::Script(p) => self.script(i, p),
            Act::Real => {
                // (the demo ticks 16 times a second; facts this slow are looked at once in one)
                let sec = i.now.floor() as i64;
                if sec == self.sec {
                    return None;
                }
                self.sec = sec;
                self.real(i)
            }
        }
    }

    fn script(&mut self, i: &Tick, p: f64) -> Option<Note> {
        let on = demo(p);
        let was = std::mem::replace(&mut self.acted, on.map(|o| o.0));
        let (who, s) = on.filter(|o| was != Some(o.0))?;
        let words = match who {
            Guest::Whale => "demo: a record day",
            Guest::Tortoise => "demo: lr5 s0 for over 24h",
        };
        let g = &i.gate;
        let up = !g.calm && g.past.is_none() && !g.still && !self.shut[who as usize];
        if up {
            self.act(who, i.t - s);
        }
        let passing = up && g.seen && self.room(who, i.t);
        let text = if passing { passes(words, who) } else { words.to_string() };
        Some(Note { text, secs: 5.0, log: None, passing })
    }

    /// The real facts: news when one begins, and a visit each full hour while it holds.
    fn real(&mut self, i: &Tick) -> Option<Note> {
        let day = self.days.get_or_insert_with(util::Days::new).of(i.now);
        // no page, or yesterday's (it can be 30 s old at midnight): the record is not known
        let page = i.page.filter(|p| p.today == day);
        let record = page.map(|p| p.day.rank == 1 && p.day.active >= 8);
        let long = i.oldest.filter(|(_, r)| r.t0.is_some_and(|t0| (DAY..=366.0 * DAY).contains(&(i.now - t0))));

        let mut news: Option<(Guest, String)> = None;
        if let Some(r) = record {
            match self.rec {
                // already so when rootop started: true, but not news
                None if r => self.whale_day = Some(day),
                Some((d, was)) if r && !(was && d == day) && self.whale_day != Some(day) => {
                    self.whale_day = Some(day);
                    news = Some((Guest::Whale, String::new()));
                }
                _ => {}
            }
            self.rec = Some((day, r));
        }
        // (one at a time: the run's window is two minutes wide, so it can wait for the next second)
        if news.is_none()
            && let Some((project, r)) = long
            && let Some(t0) = r.t0.filter(|t0| i.now - t0 < DAY + 120.0)
            && (*r.path.as_os_str() != *self.told_run.0 || t0 as i64 != self.told_run.1)
        {
            self.told_run = (r.path.to_string_lossy().into_owned(), t0 as i64);
            news = Some((Guest::Tortoise, project.to_string()));
        }

        let holds = [record == Some(true), long.is_some()];
        let full = self.full_hour(i.now as i64 + util::utc_offset(i.now as i64));
        for who in Guest::BOTH {
            let (k, new) = (who as usize, news.as_ref().is_some_and(|n| n.0 == who));
            if (full && holds[k]) || new {
                self.due[k].get_or_insert(i.t);
            }
            // what is no longer true is no longer a reason to come
            self.due[k] = self.due[k].filter(|since| holds[k] && i.t - since <= PATIENCE);
        }

        let words = |who: Guest| words(who, page, long.map(|l| l.1));
        let log = news.as_ref().and_then(|(who, project)| Some((project.clone(), words(*who)?)));
        let next = Guest::BOTH.into_iter().find(|w| self.due[*w as usize].is_some()).filter(|w| self.free(i, *w));
        if let Some(who) = next {
            self.due[who as usize] = None;
            self.act(who, i.t);
            return Some(Note { text: passes(&words(who)?, who), secs: 5.0, log, passing: true });
        }
        // news is told at once, whoever can come; a visit may still follow
        let log = log?;
        Some(Note { text: log.1.clone(), secs: 5.0, log: Some(log), passing: false })
    }

    /// Has a full hour just struck on the wall clock (`local`: unix time with the zone's offset)?
    /// Any other jump (the first look, a sleep, a clock set back) only finds its place again.
    fn full_hour(&mut self, local: i64) -> bool {
        let h = local.div_euclid(3600);
        self.last_h.replace(h) == Some(h - 1)
    }

    /// May `who` set off now?
    fn free(&self, i: &Tick, who: Guest) -> bool {
        let busy = self.pass.is_some_and(|p| (0.0..DUR + REST).contains(&(i.t - p.t0)));
        i.gate.seen && i.gate.moves() && i.t >= 2.0 && i.heat <= 2.0 && !i.flying && !busy && self.room(who, i.t)
    }
}

// ---------------------------------------------------------------- where they pass
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Look {
    Blocks,
    Standard,
    Hd,
}

/// What a stage depends on: the look, the canvas, the ground line, the horizon, the crown's left
/// edge and the pills' height (px).
#[derive(Clone, Copy, PartialEq, Debug)]
struct Window {
    look: Look,
    w: i32,
    h: i32,
    gy: i32,
    horizon: i32,
    crown_x0: i32,
    pill_h: i32,
}

/// Where one visitor passes in this window.
#[derive(Clone, Copy, Debug)]
struct Stage {
    who: Guest,
    look: Look,
    x0: f32,
    travel: f32,
    /// the waterline: the first row its body does not reach
    wl: i32,
    /// rows of the map under it in mid-pass
    sink: i32,
    art: &'static [&'static str],
    /// the bank's scale (0 = none)
    k: f32,
    /// its share of the width (against a shower's), and the rows nothing may leave
    lane: (f32, f32),
    top: i32,
    foot: i32,
    /// the eye's rows on the map
    eye: (i32, i32),
}
impl Stage {
    fn width(&self) -> i32 {
        self.art[0].len() as i32
    }
    /// How far it rises out of the bank: the rows above the waterline in mid-pass.
    fn up(&self) -> i32 {
        self.art.len() as i32 - self.sink
    }
}

/// What stands around the lane, as the top row at a column: the hills, the ranges behind them (HD
/// has neither), and the runs' plants.
struct Around<'a> {
    near: &'a dyn Fn(f32) -> f32,
    far: &'a dyn Fn(f32) -> f32,
    plants: &'a dyn Fn(f32) -> f32,
    /// the sun's or moon's place
    sun: Option<(f32, f32)>,
}

/// The top of the tallest plant at column `x` (`gy`: none), its leaves or flower included.
fn plants_top(beds: &[Bed], gy: i32, x: f32) -> f32 {
    let tops = beds.iter().flat_map(|b| b.sprouts.iter().map(move |s| (s, b.lift))).filter(|(s, _)| (s.x as f32 + 5.0 - x).abs() <= 4.0).map(|(s, lift)| {
        let leaves = if s.st == St::Done { 11.0 } else { 3.0 + 6.0 * s.frac };
        (gy - lift - 10) as f32 - leaves
    });
    tops.fold(gy as f32, f32::min)
}

/// The stage of `who`, or `None` when the window has no room.
fn stage(win: &Window, who: Guest, land: &Around) -> Option<Stage> {
    let whale = who == Guest::Whale;
    let (art, sink, most, k): (&'static [&'static str], i32, f32, f32) = match (win.look, who) {
        (Look::Blocks, Guest::Whale) => (&art::WHALE_HB, 1, 44.0, 0.3),
        (Look::Blocks, Guest::Tortoise) => (&art::TORT_HB, 0, 10.0, 0.0),
        (Look::Standard, Guest::Whale) => (&art::WHALE_SD, 3, 88.0, 0.6),
        (Look::Standard, Guest::Tortoise) => (&art::TORT_SD, 3, 24.0, 0.5),
        (Look::Hd, Guest::Whale) => (&art::WHALE_HD, 5, 150.0, 1.0),
        (Look::Hd, Guest::Tortoise) => (&art::TORT_HD, 5, 48.0, 0.9),
    };
    let hd = win.look == Look::Hd;
    if !hd && win.gy < 28 {
        return None;
    }
    let wf = win.w as f32;
    let (a, b) = (0.18 * wf, (0.52 * wf).min(win.crown_x0 as f32 - 8.0));
    let (lane, bw) = (b - a, art[0].len() as f32);
    let (need, margin) = if hd { (8.0, 4.0) } else { (6.0, 2.0) };
    if lane < bw + need {
        return None;
    }
    let travel = (lane - bw - margin).clamp(0.0, most);
    // (a low HD garden has an islet at 0.40 w: the tortoise would wear its bush as a hat)
    let first = hd && !whale && win.h < crate::ui::hd::world::SMALL_H;
    let x0 = a + if first { margin / 2.0 } else { (lane - bw - travel) / 2.0 };
    let up = art.len() as i32 - sink;
    let fits = |wl: i32| wl - up > win.pill_h;
    let over = |f: &dyn Fn(f32) -> f32, x0: f32, x1: f32| {
        (x0.floor() as i32..=x1.ceil() as i32).map(|x| f(x as f32).round() as i32).fold((i32::MAX, i32::MIN), |m, y| (m.0.min(y), m.1.max(y)))
    };
    let (mut x0, near) = (x0, land.near);
    let wl = match (win.look, who) {
        (Look::Hd, _) => (win.horizon + 7).min(win.gy - 36) - if whale { 0 } else { 6 },
        // in half blocks it walks on the far range: a bank under its feet would be a tray. A plant
        // is nearly as big as it is there, so it takes the place where the plants hide least of it
        (Look::Blocks, Guest::Tortoise) => {
            let hides = |x0: f32, wl: i32| -> f32 {
                // (its head and the front of its shell count most)
                let col = |c: i32| (wl as f32 - 2.0 - (land.plants)(x0 + 0.5 * travel + c as f32)).max(0.0) * if c < 7 { 1.0 } else { 3.0 };
                // (behind the sun's disc its shell and the disc are one lump)
                let lump = |c: &i32| land.sun.is_some_and(|(sx, sy)| sy + 5.0 > (wl - up) as f32 && (x0 + 0.5 * travel + *c as f32 - sx).abs() <= 5.0);
                let cols = 0..art[0].len() as i32;
                cols.clone().map(col).sum::<f32>() + 6.0 * cols.filter(lump).count() as f32
            };
            let (from, n) = (a.ceil() + 1.0, (lane - bw - travel) as i32 - 2);
            let places = (0..=n).map(|k| from + k as f32).map(|x| (x, over(land.far, x, x + travel + bw).1));
            let cost = |p: &(f32, i32)| 100.0 * hides(p.0, p.1) + (p.0 - x0).abs();
            let best = places.filter(|p| fits(p.1)).min_by(|p, q| cost(p).total_cmp(&cost(q)))?;
            x0 = best.0;
            best.1
        }
        _ => {
            let wl = (over(near, a, b).0 + 3).min(win.gy - 17);
            if win.look == Look::Blocks && !fits(wl) { wl + 1 } else { wl }
        }
    };
    if !fits(wl) {
        return None;
    }
    let eyes = || art.iter().enumerate().filter(|(_, r)| r.contains('e')).map(|(y, _)| y as i32);
    let eye = (eyes().min().unwrap_or(-1), eyes().max().unwrap_or(-1));
    Some(Stage { who, look: win.look, x0, travel, wl, sink, art, k, lane: (a / wf, b / wf), top: win.pill_h, foot: win.gy - 1, eye })
}

// ---------------------------------------------------------------- a pass, second by second
/// Where a visitor is `s` seconds into its pass.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Pose {
    s: f32,
    /// its left edge, and the row of its map's top (px)
    x: f32,
    y: f32,
    /// how far it is out of the bank, 0..1
    up: f32,
    /// nose down per column, the tail's lift (at its tip) and the head's dip (px)
    pitch: f32,
    tail: f32,
    head: f32,
    /// how far its eye is shut, 0..1
    blink: f32,
    /// how far the bank has grown, 0..1
    bank: f32,
}

impl Pose {
    /// 1 while it is all the way out of the bank, 0 while it rises and sinks.
    fn rest(&self) -> f32 {
        ((self.up - 0.85) / 0.15).clamp(0.0, 1.0)
    }
}

/// 0..1 over `len` seconds at a steady speed, eased for 0.4 s at both ends.
fn ramp(t: f32, len: f32) -> f32 {
    const E: f32 = 0.4;
    let (t, v) = (t.clamp(0.0, len), 1.0 / (len - E));
    if t < E {
        v * t * t / (2.0 * E)
    } else if t > len - E {
        1.0 - v * (len - t) * (len - t) / (2.0 * E)
    } else {
        v * (t - E / 2.0)
    }
}

fn pose(s: f32, st: &Stage) -> Pose {
    use std::f32::consts::PI;
    let up = st.up() as f32;
    let risen = ramp(s - 0.6, 3.0) - ramp(s - 7.4, 3.0);
    let y = st.wl as f32 + 2.0 - risen * (up + 2.0);
    let bank = motion::ease((s / 0.8).clamp(0.0, 1.0)) * motion::ease(((DUR as f32 - s) / 0.8).clamp(0.0, 1.0));
    let still = Pose { s, x: st.x0, y, up: risen, pitch: 0.0, tail: 0.0, head: 0.0, blink: (1.0 - (s - 5.7).abs() / 0.16).clamp(0.0, 1.0), bank };
    let px = match st.look {
        Look::Blocks => 0.8,
        Look::Standard => 1.2,
        Look::Hd => 3.0,
    };
    match st.who {
        Guest::Whale => {
            let bow = |t: f32| (PI * (t / 3.0).clamp(0.0, 1.0)).sin();
            Pose { x: st.x0 + st.travel * s / DUR as f32, pitch: 0.10 * (bow(s - 7.4) - bow(s - 0.6)), tail: px * (2.0 * PI * s / 2.2).sin(), ..still }
        }
        Guest::Tortoise => {
            // ten steps: 0.77 s on its way, then it holds, and bows its head as it comes to rest
            let (n, u) = ((s / 1.1).floor(), (s / 1.1).fract() * 1.1);
            let since = (u + 0.4) % 1.1;
            let dip = motion::ease((since / 0.25).min(1.0)) * motion::ease(((0.6 - since) / 0.25).clamp(0.0, 1.0));
            let deep = if st.look == Look::Hd { 2.0 } else { 1.0 };
            Pose { x: st.x0 + st.travel * (n + motion::ease((u / 0.77).min(1.0))) / 10.0, head: dip * deep * still.rest(), ..still }
        }
    }
}

// ---------------------------------------------------------------- what they look like
/// The map's colours by day, before any light: (char, colour, how much of the light it faces).
const WHALE: &[(u8, u32, f32)] = &[
    (b'o', 0x34425a, 0.3),
    (b'd', 0x5d6f88, 0.35),
    (b'm', 0x7689a1, 0.6),
    (b'l', 0x98abbf, 0.85),
    (b'h', 0xc6d4df, 1.0),
    (b'b', 0xd8e2ea, 0.7),
    (b's', 0xb4bfc9, 0.5),
    (b'G', 0x8fa865, 0.9),
    (b'g', 0x5c7748, 0.5),
    (b'e', 0x1d2634, -1.0),
    (b'w', 0xf4f7f8, -1.0),
];
const TORTOISE: &[(u8, u32, f32)] = &[
    (b'o', 0x2e2a24, 0.3),
    (b'd', 0x4f4335, 0.35),
    (b'm', 0x6d5c46, 0.6),
    (b'l', 0x8d7d66, 0.85),
    (b'h', 0xae9b78, 1.0),
    (b's', 0x6b7258, 0.5),
    (b'S', 0x8b9270, 0.85),
    (b'G', 0x7f9a58, 0.9),
    (b'g', 0x55713f, 0.5),
    (b't', 0x5b4632, 0.5),
    (b'n', 0x37584a, 0.5),
    (b'N', 0x57806a, 0.8),
    (b'e', 0x1b1d18, -1.0),
    (b'w', 0xf4f7f8, -1.0),
];
/// The bank of cloud in the standard looks: dark, mid, lit.
const BANK: [u32; 3] = [0xbccbdf, 0xdbe5f0, 0xf5f8fc];

/// The standard looks: how much of the horizon's haze a visitor takes, and the moonlight on it.
const HAZE: f32 = 0.18;
const MOON: Rgb = hex(0x9db2f2);

/// One frame's colours, by map char, and the bank's.
struct Tones {
    c: [Rgb; 128],
    bank: [Rgb; 3],
}
impl Tones {
    /// `lit(colour, facing)`; a facing below 0 is the eye, which keeps its own colour.
    fn new(who: Guest, bank: [Rgb; 3], lit: &dyn Fn(Rgb, f32) -> Rgb) -> Tones {
        let mut c = [[0.0; 3]; 128];
        for &(ch, base, face) in if who == Guest::Whale { WHALE } else { TORTOISE } {
            c[ch as usize] = lit(hex(base), face);
        }
        Tones { c, bank }
    }
    fn standard(who: Guest, blocks: bool, sc: &Scene) -> Tones {
        let g = &sc.grade;
        // (so few pixels in half blocks: the tortoise keeps its own dark there, before a pale sky)
        let haze = if who == Guest::Tortoise && blocks { 0.0 } else { HAZE };
        let flat = |c: Rgb| if sc.flat { land::snap256(c) } else { c };
        // (dark lumps on a dark land at night: what faces up catches the moon)
        let moon = |c: Rgb, face: f32| mix(c, MOON, if sc.flat { 0.8 } else { 0.55 } * g.night() * face);
        let bank = [0, 1, 2].map(|k| flat(moon(g.g(hex(BANK[k]), HAZE), 0.4 + 0.4 * k as f32)));
        let bank = if sc.flat { [bank[0], bank[1], flat(g.g([255.0; 3], 0.0))] } else { bank };
        Tones::new(who, bank, &|c, face| flat(if face < 0.0 { g.g(c, 0.0) } else { moon(g.g(c, haze), face * face) }))
    }
    fn hd(who: Guest, sc: &HdScene) -> Tones {
        let (l, m) = (sc.l, &sc.l.m);
        let moon = if who == Guest::Tortoise { 0.3 * m.night } else { 0.0 };
        let bank = [0.35, 0.75, 1.0].map(|k| mix(m.cloud_dark, m.cloud_lit, k));
        Tones::new(who, bank, &|c, face| if face < 0.0 { c } else { mix(l.tone(c, face, Some(0.5)), m.key, moon * face * face) })
    }
}

/// Does the land's mask keep this pixel (`Canvas::pa`)?
fn hidden(cv: &Canvas, x: i32, y: i32) -> bool {
    cv.mask_lvl > 0 && (0..cv.w).contains(&x) && y >= 0 && cv.mask.get((y * cv.w + x) as usize).is_some_and(|m| *m >= cv.mask_lvl)
}

/// Paint a visitor at opacity `a`; the pixels written. All three looks (`cv.pa` keeps the mask).
fn paint(cv: &mut Canvas, st: &Stage, p: &Pose, tones: &Tones, a: f32) -> usize {
    let mut n = 0;
    let (w, h) = (st.width(), st.art.len() as i32);
    let x0 = p.x.round() as i32;
    let skin = tones.c[if st.who == Guest::Whale { b'm' } else { b'S' } as usize];
    mist(cv, st, tones, p.s, a, &mut n);
    // while it rises and sinks, its last rows over the waterline (or over the land before it) are
    // in the mist: a whole row of it never comes or goes in one frame
    let soft = match (st.look, st.who) {
        (Look::Hd, _) => 6.0,
        (Look::Blocks, Guest::Tortoise) => 4.0,
        _ => 3.0,
    };
    let rest = p.rest();
    let lobes = Lobes::new(st, p, x0);
    // where the head begins to dip (all of it in half blocks, or a bow gives it an ear)
    let neck = if st.look == Look::Blocks { 0.65 } else { 0.74 };
    for col in 0..w {
        let c = col as f32;
        let tail = p.tail * (1.0 - c / (0.3 * w as f32)).max(0.0);
        let head = p.head * ((c / w as f32 - neck) / 0.05).clamp(0.0, 1.0);
        let y = p.y + p.pitch * (c - w as f32 / 2.0) + tail + head;
        let top = y.round() as i32;
        // (what hides it from below in this column: the bank's crest, or the land)
        let mut edge = lobes.crest((x0 + col) as f32).map_or(st.wl, |y| st.wl.min(y.ceil() as i32));
        while edge > top && hidden(cv, x0 + col, edge - 1) {
            edge -= 1;
        }
        for row in 0..h.min(st.wl - top) {
            let ch = st.art[row as usize].as_bytes()[col as usize];
            if ch == b'.' || top + row <= st.top {
                continue;
            }
            let mut c = tones.c[ch as usize];
            if p.blink > 0.0 && (ch == b'e' || ch == b'w') {
                c = mix(c, if row == (st.eye.0 + st.eye.1) / 2 { tones.c[b'o' as usize] } else { skin }, p.blink);
            }
            // (`edge`: a row of it comes out of the bank little by little)
            let out = ((edge - top - row) as f32 / soft).clamp(rest, 1.0);
            cv.pa((x0 + col) as f32, (top + row) as f32, c, a * out);
            n += 1;
        }
    }
    bank(cv, st, &lobes, tones, a * p.bank, &mut n);
    n
}

/// The bank of cloud over the waterline: round lobes (x, y, radius), the same for every pass.
struct Lobes {
    l: [(f32, f32, f32); 40],
    n: usize,
}
impl Lobes {
    fn new(st: &Stage, p: &Pose, x0: i32) -> Lobes {
        use crate::ui::hd::px::hs;
        let mut o = Lobes { l: [(0.0, 0.0, 0.0); 40], n: 0 };
        if p.bank <= 0.0 || st.k <= 0.0 {
            return o;
        }
        let k = st.k;
        let all = st.width() as f32 + 4.0 * k;
        let (mut x, mut i) = (k, 0.0);
        while x < all && o.n < o.l.len() {
            let e = (x.min(all - x) / (0.22 * all)).min(1.0);
            let r = k * (2.6 + 5.2 * hs(i, 3.0)) * (0.45 + 0.55 * e);
            // (half blocks: broken, or it is a tray)
            if st.look != Look::Blocks || hs(i, 9.0) >= 0.35 {
                o.l[o.n] = (x0 as f32 + x - 2.0 * k, st.wl as f32 + 0.3 * r + 2.5 * k * hs(i, 5.0) * e, r * p.bank);
                o.n += 1;
            }
            x += r * (0.8 + 0.5 * hs(i, 7.0));
            i += 1.0;
        }
        o
    }
    fn all(&self) -> &[(f32, f32, f32)] {
        &self.l[..self.n]
    }
    /// The bank's top edge at column `x`.
    fn crest(&self, x: f32) -> Option<f32> {
        self.all().iter().filter(|l| (x - l.0).abs() <= l.2).map(|l| l.1 - ((l.2 * l.2 - (x - l.0).powi(2)) / 1.2).sqrt()).min_by(f32::total_cmp)
    }
}

/// Paint the bank, all its lobes in one light.
fn bank(cv: &mut Canvas, st: &Stage, lobes: &Lobes, tones: &Tones, a: f32, n: &mut usize) {
    let blocks = st.look == Look::Blocks;
    let (y0, y1) = if blocks { (st.wl, st.wl + 1) } else { (st.top + 1, st.foot) };
    // each tone is a smaller round further toward the light: (up, left, size) in radii. All dark
    // ones first, so the lobes merge into one bank with a scalloped light
    const TONE: [(f32, f32, f32); 3] = [(0.0, 0.0, 1.0), (0.24, 0.14, 0.86), (0.46, 0.2, 0.54)];
    for (tone, &(up, left, size)) in TONE.iter().enumerate().skip(blocks as usize) {
        for &(lx, ly, lr) in lobes.all() {
            let (up, left, size) = if tone == blocks as usize { TONE[0] } else { (up, left, size) };
            let (cx, cy, r) = (lx - left * lr, ly - up * lr, size * lr);
            for y in ((cy - r).floor() as i32).max(y0)..=((cy + r).ceil() as i32).min(y1) {
                let half = |cy: f32, r: f32| (r * r - 1.2 * (y as f32 - cy).powi(2)).max(-1.0);
                let (h, hl) = (half(cy, r), half(ly, lr));
                if h < 0.0 || hl < 0.0 {
                    continue;
                }
                let (h, hl) = (h.sqrt(), hl.sqrt());
                for x in (cx - h).max(lx - hl).ceil() as i32..=(cx + h).min(lx + hl).floor() as i32 {
                    cv.pa(x as f32, y as f32, tones.bank[tone], a);
                    *n += 1;
                }
            }
        }
    }
}

/// The whale's breath: three puffs that stay where it let them go, and rise.
fn mist(cv: &mut Canvas, st: &Stage, tones: &Tones, s: f32, a: f32, n: &mut usize) {
    if st.who != Guest::Whale {
        return;
    }
    let col = (0.72 * st.width() as f32) as i32;
    let back = st.art.iter().position(|r| r.as_bytes()[col as usize] != b'.').unwrap_or(0) as f32;
    let (rise, k) = match st.look {
        Look::Hd => (8.0, 2.0),
        Look::Standard => (4.0, 1.0),
        Look::Blocks => (4.0, 0.0),
    };
    for t0 in [4.0f32, 4.5, 5.0] {
        let u = s - t0;
        if !(0.0..1.4).contains(&u) {
            continue;
        }
        let fade = (u / 0.2).min((1.4 - u) / 0.5).min(1.0);
        let r = k * (1.0 + 1.5 * u / 1.4);
        let (cx, cy) = (pose(t0, st).x.round() + col as f32, (st.wl - st.up()) as f32 + back - 1.0 - rise * u);
        let ri = r.ceil() as i32;
        for dy in -ri..=ri {
            for dx in -ri..=ri {
                let y = cy.round() as i32 + dy;
                if (dx * dx + dy * dy) as f32 <= r * r + 0.3 && y > st.top {
                    cv.pa(cx + dx as f32, y as f32, tones.bank[2], 0.7 * fade * a);
                    *n += 1;
                }
            }
        }
    }
}

// ---------------------------------------------------------------- the two painters
impl Visitors {
    /// Bookkeeping before a draw: this window's stages, who has room, and who to paint, where and
    /// how strongly. `wet`: the columns a shower takes, as shares of the width.
    fn cue(&mut self, win: Window, t: f64, heat: f32, g: &Gate, wet: Option<(f32, f32)>, land: &Around) -> Option<(Stage, Pose, f32)> {
        #[cfg(test)]
        {
            (self.touched, self.at) = (0, None);
        }
        if g.past.is_some() || g.works || g.still {
            return None;
        }
        if g.calm {
            self.pass = None;
        }
        self.drawn = Some(t);
        let on = self.on_stage(t);
        let began = if on.is_some() { self.pass.map(|p| p.t0) } else { self.laid };
        // (the crown grows with the disk: a pass under way keeps the lane it began in)
        let same = |k: &Window| if on.is_some() { Window { crown_x0: win.crown_x0, ..*k } == win } else { *k == win };
        if began != self.laid || !self.stages.as_ref().is_some_and(|s| same(&s.0)) {
            self.laid = began;
            self.stages = Some((win, Guest::BOTH.map(|who| stage(&win, who, land))));
        }
        let stages = &self.stages.as_ref()?.1;
        let rained = |st: &Stage| wet.is_some_and(|w| w.0 < st.lane.1 && w.1 > st.lane.0);
        for who in Guest::BOTH {
            self.shut[who as usize] = stages[who as usize].as_ref().is_none_or(rained);
        }
        let (who, s) = on?;
        let st = stages[who as usize]?;
        let a = self.dim.step(!rained(&st), t, 0.6, 0.6) * (1.0 - (heat - 2.0).clamp(0.0, 1.0));
        // (16 poses a second at most: at 24 frames a third of them sends nothing new)
        (a > 0.0).then(|| (st, pose((s * 16.0 + 1e-2).floor() / 16.0, &st), a))
    }

    /// The standard looks: in the sky, with the land's mask in (behind the hills).
    pub fn draw(&mut self, cv: &mut Canvas, sc: &Scene, g: &Gate, wet: Option<(f32, f32)>) {
        let look = if cv.pxc == 1 { Look::Blocks } else { Look::Standard };
        let land = sc.land;
        let win = Window { look, w: cv.w, h: cv.h, gy: sc.gy, horizon: land.horizon, crown_x0: sc.tree.crown_x0() as i32, pill_h: 2 * cv.pyr };
        let near = |x: f32| land.hills.iter().map(|h| h.top(x, land.k)).fold(sc.gy as f32, f32::min);
        let far = |x: f32| land.far_top(x).min(land.ridge_top(x));
        let plants = |x: f32| plants_top(sc.si.beds, sc.gy, x);
        let Some((st, p, a)) = self.cue(win, sc.si.t, sc.si.heat, g, wet, &Around { near: &near, far: &far, plants: &plants, sun: Some(sc.sun) }) else {
            return;
        };
        // on the far range: behind the whole land
        let lvl = cv.mask_lvl;
        if look == Look::Blocks && st.who == Guest::Tortoise {
            cv.mask_lvl = 1;
        }
        let tones = Tones::standard(st.who, look == Look::Blocks, sc);
        let _n = paint(cv, &st, &p, &tones, a);
        cv.mask_lvl = lvl;
        #[cfg(test)]
        {
            (self.touched, self.at) = (_n, Some((p.x, p.y)));
            self.skin = Some((tones.c[b'm' as usize], tones.c[b'o' as usize]));
        }
    }

    pub fn draw_hd(&mut self, cv: &mut Canvas, sc: &HdScene, g: &Gate, wet: Option<(f32, f32)>) {
        let geo = &sc.layer.geo;
        let win = Window { look: Look::Hd, w: cv.w, h: cv.h, gy: geo.gy, horizon: geo.horizon, crown_x0: geo.cx0 as i32, pill_h: 2 * cv.pyr };
        let none = |_: f32| 0.0;
        let Some((st, p, a)) = self.cue(win, sc.si.t, sc.si.heat, g, wet, &Around { near: &none, far: &none, plants: &none, sun: None }) else { return };
        let tones = Tones::hd(st.who, sc);
        let _n = paint(cv, &st, &p, &tones, a);
        #[cfg(test)]
        {
            (self.touched, self.at) = (_n, Some((p.x, p.y)));
            self.skin = Some((tones.c[b'm' as usize], tones.c[b'o' as usize]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quiet afternoon with a live garden on screen; tests bend it as they need.
    #[derive(Clone, Copy)]
    struct Sky {
        gate: Gate,
        heat: f32,
        flying: bool,
        /// is the garden being drawn?
        drawn: bool,
    }
    const CLEAR: Gate = Gate { calm: false, past: None, works: false, seen: true, still: false, t: 0.0, clock: 0.0 };
    const SKY: Sky = Sky { gate: CLEAR, heat: 0.0, flying: false, drawn: true };

    /// 14:10 local time on some day: scene time 0.
    fn base() -> f64 {
        util::midnight(1_750_000_000.0) + 14.0 * 3600.0 + 600.0
    }
    fn page(day_of: f64, rank: u32, active: u32) -> Page {
        let mut p = Page { today: util::Days::new().of(day_of), ..Default::default() };
        (p.day.rank, p.day.active) = (rank, active);
        p.day.week[6].u.output = 2_400_000;
        p
    }
    /// One data tick at scene time `t`.
    fn tick(v: &mut Visitors, t: f64, page: Option<&Page>, run: Option<&Run>, sky: Sky) -> Option<Note> {
        v.drawn = if sky.drawn { Some(t - 0.05) } else { v.drawn };
        v.feed(&Tick {
            act: Act::Real,
            now: base() + t,
            t,
            gate: sky.gate,
            machine: 0.2,
            load: 1.0,
            cores: 8,
            heat: sky.heat,
            flying: sky.flying,
            page,
            oldest: run.map(|r| ("demo-lab", r)),
        })
    }
    fn run(t0: f64) -> Run {
        Run::demo("demo-lab/lr5-s2", "lr5-s2", 100.0, t0)
    }

    #[test]
    fn a_record_day_begins_once() {
        let mut v = Visitors::default();
        let (second, first) = (page(base(), 2, 149), page(base(), 1, 149));
        assert!(tick(&mut v, 10.0, None, None, SKY).is_none() && v.rec.is_none());
        // yesterday's page says nothing about today, and leaves no trace
        assert!(tick(&mut v, 11.0, Some(&page(base() - DAY, 1, 149)), None, SKY).is_none());
        assert!(v.rec.is_none() && v.whale_day.is_none());
        assert!(tick(&mut v, 12.0, Some(&second), None, SKY).is_none());
        assert!(tick(&mut v, 13.0, Some(&page(base(), 1, 7)), None, SKY).is_none(), "7 days are no history");
        let n = tick(&mut v, 14.0, Some(&first), None, SKY).expect("news");
        assert_eq!(n.text, "record day: 2.4M tokens, best of 149 days · Cloudback passes by");
        assert_eq!(n.log, Some((String::new(), "record day: 2.4M tokens, best of 149 days".into())));
        assert_eq!(v.on_stage(14.0), Some((Guest::Whale, 0.0)));
        // the rank flaps: once a day is enough
        for k in 0..40 {
            assert!(tick(&mut v, 40.0 + k as f64, Some(if k % 2 == 0 { &second } else { &first }), None, SKY).is_none());
        }
        // a record the next day is news again
        let next = page(base() + DAY, 1, 150);
        assert!(tick(&mut v, DAY, Some(&next), None, SKY).is_some());

        // already the record when rootop starts, and with exactly 8 days
        let mut v = Visitors::default();
        for (t, p) in [(10.0, &first), (11.0, &second), (12.0, &first)] {
            assert!(tick(&mut v, t, Some(p), None, SKY).is_none(), "a start-up is not news");
        }
        let mut v = Visitors::default();
        tick(&mut v, 10.0, Some(&page(base(), 2, 8)), None, SKY);
        assert!(tick(&mut v, 11.0, Some(&page(base(), 1, 8)), None, SKY).is_some());
    }

    #[test]
    fn a_run_begins_at_24_hours() {
        let mut v = Visitors::default();
        let r = run(base() + 100.0 - DAY);
        assert!(tick(&mut v, 99.0, None, Some(&r), SKY).is_none());
        let n = tick(&mut v, 100.0, None, Some(&r), SKY).expect("news");
        assert_eq!(n.text, "over 24h: lr5-s2 still running · the Old Tortoise passes by");
        assert_eq!(n.log, Some(("demo-lab".into(), "over 24h: lr5-s2 still running".into())));
        assert!((101..300).all(|t| tick(&mut v, t as f64, None, Some(&r), SKY).is_none()), "once per run");
        // another run writes to the same file two days later
        let again = run(base() + DAY + 100.0);
        assert!(tick(&mut v, 2.0 * DAY + 99.0, None, Some(&again), SKY).is_none());
        let news = (0..4).filter(|k| tick(&mut v, 2.0 * DAY + 100.0 + *k as f64, None, Some(&again), SKY).is_some_and(|n| n.log.is_some())).count();
        assert_eq!(news, 1);
        // no start, or one that is not a time in seconds; already 30 hours old at start-up
        for t0 in [None, Some(0.0), Some(1000.0 * base()), Some(base() - 1.25 * DAY)] {
            let mut v = Visitors::default();
            let mut r = run(0.0);
            r.t0 = t0;
            assert!((10..200).all(|t| tick(&mut v, t as f64, None, Some(&r), SKY).is_none()), "{t0:?}");
        }
        // (a stalled or a finished run never gets here: `extras::tick` only offers running ones)
    }

    #[test]
    fn it_passes_on_the_hour() {
        let mut v = Visitors::default();
        let r = run(base() - 1.25 * DAY);
        let mut at = vec![];
        for t in 10..11_000 {
            if let Some(n) = tick(&mut v, t as f64, None, Some(&r), SKY) {
                assert!(n.log.is_none(), "only the beginning is a timeline entry");
                at.push(t);
            }
        }
        assert_eq!(at, [3000, 6600, 10_200], "15:00, 16:00, 17:00");
        // a start 400 days ago is a wrong clock, not a run
        let mut v = Visitors::default();
        let old = run(base() - 400.0 * DAY);
        assert!((2990..3010).all(|t| tick(&mut v, t as f64, None, Some(&old), SKY).is_none()));
        // asleep for five hours; a clock set back; each hour strikes once whatever the zone
        for off in [0, 5 * 3600 + 1800, -3 * 3600 - 1800, 20_700] {
            let mut v = Visitors::default();
            let mut h = |t: i64| v.full_hour(t + off);
            let hour = 3600 * 1000 - off;
            assert!(!h(hour - 5) && !h(hour - 1) && h(hour) && !h(hour + 1), "{off}");
            assert!(!h(hour + 5 * 3600) && !h(hour + 3600) && h(hour + 2 * 3600));
        }
        // at midnight the record belongs to a day that is over
        let mut v = Visitors::default();
        let p = page(base(), 1, 149);
        let night = 9.0 * 3600.0 + 3000.0;
        assert!(tick(&mut v, night - 3601.0, Some(&p), None, SKY).is_none());
        assert!(tick(&mut v, night - 3600.0, Some(&p), None, SKY).is_some(), "23:00");
        assert!((-20..60).all(|k| tick(&mut v, night + k as f64, Some(&p), None, SKY).is_none()), "0:00");
    }

    #[test]
    fn one_at_a_time() {
        let r = run(base() - 1.25 * DAY);
        let p = page(base(), 1, 149);
        let mut v = Visitors::default();
        let mut said = vec![];
        for t in 2990..3100 {
            said.extend(tick(&mut v, t as f64, Some(&p), Some(&r), SKY).map(|n| (t, n.text.contains("Cloudback"))));
        }
        assert_eq!(said, [(3000, true), (3016, false)], "the whale, 5 s of sky, the tortoise");

        let shut = |g: Gate| Sky { gate: g, ..SKY };
        let busy = [
            Sky { flying: true, ..SKY },
            Sky { heat: 2.5, ..SKY },
            shut(Gate { calm: true, ..CLEAR }),
            shut(Gate { seen: false, ..CLEAR }),
            shut(Gate { past: Some(1.0), ..CLEAR }),
            // a strip too short to be drawn
            Sky { drawn: false, ..SKY },
        ];
        for sky in busy {
            // an hourly visit waits, silently, and goes after ten minutes
            for (clears, comes) in [(3500, true), (3700, false)] {
                let mut v = Visitors::default();
                assert!((2990..clears).all(|t| tick(&mut v, t as f64, Some(&p), None, sky).is_none()));
                assert_eq!(tick(&mut v, clears as f64, Some(&p), None, SKY).is_some(), comes);
            }
            // news is told at once, whoever can come; the visit follows if the sky clears in time
            for (clears, comes) in [(300, true), (700, false)] {
                let mut v = Visitors::default();
                tick(&mut v, 10.0, Some(&page(base(), 2, 149)), None, sky);
                let n = tick(&mut v, 11.0, Some(&p), None, sky).expect("news");
                assert_eq!(n.text, "record day: 2.4M tokens, best of 149 days");
                assert!(n.log.is_some() && v.on_stage(11.0).is_none());
                assert!((12..clears).all(|t| tick(&mut v, t as f64, Some(&p), None, sky).is_none()));
                let n = tick(&mut v, clears as f64, Some(&p), None, SKY);
                assert_eq!(n.as_ref().is_some_and(|n| n.log.is_none() && n.text.ends_with("Cloudback passes by")), comes);
            }
        }
        // no room in the garden: news without a visitor, and no word on the hour
        let mut v = Visitors { shut: [true; 2], ..Default::default() };
        tick(&mut v, 10.0, Some(&page(base(), 2, 149)), None, SKY);
        assert_eq!(tick(&mut v, 11.0, Some(&p), None, SKY).unwrap().text, "record day: 2.4M tokens, best of 149 days");
        assert!((2990..3010).all(|t| tick(&mut v, t as f64, Some(&p), Some(&r), SKY).is_none()));
        assert!(v.pass.is_none());
        // a garden that was drawn a while ago is not on screen now
        let mut v = Visitors::default();
        tick(&mut v, 2990.0, Some(&p), None, SKY);
        assert!((2991..3010).all(|t| tick(&mut v, t as f64, Some(&p), None, Sky { drawn: false, ..SKY }).is_none()));
        // nothing sets off while the app fades in
        let mut v = Visitors { last_h: Some(((base() + 1.0) as i64 + util::utc_offset(base() as i64)).div_euclid(3600) - 1), ..Default::default() };
        assert!(tick(&mut v, 1.0, Some(&p), None, SKY).is_none());
        assert!(tick(&mut v, 2.0, Some(&p), None, SKY).is_some());
        // a run that ends while its visit waits is no longer a reason to come
        let mut v = Visitors::default();
        assert!((2990..3010).all(|t| tick(&mut v, t as f64, None, Some(&r), busy[0]).is_none()));
        assert!(tick(&mut v, 3010.0, None, None, SKY).is_none() && v.on_stage(3010.0).is_none());

        // `E` changes nothing that is known, and never replaces one on its way
        let mut v = Visitors::default();
        tick(&mut v, 10.0, Some(&page(base(), 2, 149)), None, SKY);
        v.act(Guest::Tortoise, 10.5);
        v.act(Guest::Whale, 11.0);
        assert_eq!(v.on_stage(11.5), Some((Guest::Tortoise, 1.0)));
        assert_eq!((v.rec.map(|r| r.1), v.whale_day, v.told_run.0.as_str()), (Some(false), None, ""));
        // and says whether anyone comes
        let mut v = Visitors { drawn: Some(20.0), ..Default::default() };
        assert!(!v.call(Guest::Whale, 20.0, &Gate { calm: true, ..CLEAR }) && !v.call(Guest::Whale, 30.0, &CLEAR));
        assert!(v.call(Guest::Whale, 20.0, &CLEAR) && !v.call(Guest::Tortoise, 21.0, &CLEAR));
        assert_eq!(v.on_stage(21.0), Some((Guest::Whale, 1.0)));
        let mut v = Visitors { drawn: Some(20.0), shut: [true; 2], ..Default::default() };
        assert!(!v.call(Guest::Whale, 20.0, &CLEAR) && v.pass.is_none());
    }

    #[test]
    fn the_demo_calls_each_of_them_once_a_round() {
        let mut v = Visitors::default();
        let feed = |v: &mut Visitors, t: f64, p: f64, gate: Gate| {
            v.drawn = Some(t);
            let i =
                Tick { act: Act::Script(p), now: base() + t, t, gate, machine: 0.0, load: 0.0, cores: 1, heat: 0.0, flying: true, page: None, oldest: None };
            v.feed(&i).map(|n| n.text)
        };
        let mut said = vec![];
        for k in 0..192 * 16 {
            let t = k as f64 / 16.0;
            said.extend(feed(&mut v, t, t % 96.0, CLEAR).map(|s| (t, s)));
            assert_eq!(v.on_stage(t).map(|o| o.0), demo(t % 96.0).map(|o| o.0), "at {t}");
        }
        assert_eq!(said.iter().map(|s| s.0).collect::<Vec<_>>(), [1.0, 43.5, 97.0, 139.5]);
        assert_eq!(said[0].1, "demo: a record day · Cloudback passes by");
        assert_eq!(said[1].1, "demo: lr5 s0 for over 24h · the Old Tortoise passes by");
        // the words alone: calm, no room
        let mut v = Visitors::default();
        assert_eq!(feed(&mut v, 5.0, 1.0, Gate { calm: true, ..CLEAR }).unwrap(), "demo: a record day");
        let mut v = Visitors { shut: [true; 2], ..Default::default() };
        assert_eq!(feed(&mut v, 5.0, 1.0, CLEAR).unwrap(), "demo: a record day");
        assert!(v.on_stage(5.0).is_none());
        // the past keeps its own sky
        let mut v = Visitors::default();
        assert_eq!(feed(&mut v, 5.0, 1.0, Gate { past: Some(1.0), ..CLEAR }).unwrap(), "demo: a record day");
        assert!(v.on_stage(5.0).is_none());
    }

    /// The window of a `cols` x `rows` garden, as each look lays it out, and its land.
    fn window(look: Look, cols: i32, rows: i32) -> (Window, land::Land) {
        let (cw, ch) = match look {
            Look::Blocks => (1, 2),
            Look::Standard => (2, 4),
            Look::Hd => (4, 8),
        };
        let (w, h) = (cols * cw, rows * ch);
        let land = land::layout(w, h, land::is_portrait(w, h, cw, ch), 1);
        let (gy, horizon) = if look == Look::Hd {
            let gy = 2 * (h / 2 - 8.max((0.24 * (h / 2) as f32).round() as i32));
            (gy, (0.62 * gy as f32) as i32)
        } else {
            (land.gy, land.horizon)
        };
        (Window { look, w, h, gy, horizon, crown_x0: (0.73 * w as f32) as i32, pill_h: 2 * ch }, land)
    }
    fn stage_of(look: Look, cols: i32, rows: i32, who: Guest) -> Option<Stage> {
        let (win, land) = window(look, cols, rows);
        let near = |x: f32| land.hills.iter().map(|h| h.top(x, land.k)).fold(win.gy as f32, f32::min);
        let far = |x: f32| land.far_top(x).min(land.ridge_top(x));
        stage(&win, who, &Around { near: &near, far: &far, plants: &|_| win.gy as f32, sun: None })
    }
    const LOOKS: [Look; 3] = [Look::Blocks, Look::Standard, Look::Hd];

    #[test]
    fn visitors_know_their_room() {
        let mut n = 0;
        for look in LOOKS {
            for cols in (1..300).step_by(7) {
                for rows in (1..90).step_by(7) {
                    let (win, _) = window(look, cols, rows);
                    for who in Guest::BOTH {
                        let Some(st) = stage_of(look, cols, rows, who) else { continue };
                        n += 1;
                        let ctx = format!("{look:?} {cols}x{rows} {st:?}");
                        assert!(st.wl - st.up() > win.pill_h, "over the pills: {ctx}");
                        assert!(st.travel >= 0.0 && st.x0 >= 0.18 * win.w as f32, "{ctx}");
                        let right = st.x0 + st.travel + st.width() as f32;
                        assert!(right <= 0.52 * win.w as f32 && right <= win.crown_x0 as f32 - 8.0, "{ctx}");
                        assert!(st.wl <= win.gy, "{ctx}");
                    }
                }
            }
        }
        assert!(n > 500, "{n} stages");
        // clear of the islet in a low HD garden
        let low = stage_of(Look::Hd, 120, 15, Guest::Tortoise).unwrap();
        assert!(low.x0 < 0.18 * 480.0 + 3.0 && low.travel < 0.34 * 480.0 - 60.0 - 8.0);
        // the garden's rows in an 80x24, a 120x40, a 160x44 and a 200x53 window
        let room = |look, c, r| Guest::BOTH.map(|w| stage_of(look, c, r, w).is_some());
        assert_eq!(room(Look::Blocks, 80, 13), [false; 2]);
        assert_eq!(room(Look::Blocks, 120, 15), [false; 2]);
        assert_eq!(room(Look::Standard, 80, 9), [false; 2]);
        for (look, c, r) in [
            (Look::Blocks, 160, 18),
            (Look::Blocks, 200, 22),
            (Look::Standard, 120, 15),
            (Look::Standard, 160, 18),
            (Look::Hd, 120, 15),
            (Look::Hd, 160, 18),
            (Look::Hd, 200, 24),
        ] {
            assert_eq!(room(look, c, r), [true; 2], "{look:?} {c}x{r}");
        }
    }

    #[test]
    fn the_pose_is_smooth() {
        for (look, cols, rows) in
            [(Look::Blocks, 160, 18), (Look::Blocks, 240, 30), (Look::Standard, 120, 15), (Look::Standard, 200, 22), (Look::Hd, 120, 15), (Look::Hd, 240, 30)]
        {
            for who in Guest::BOTH {
                let st = stage_of(look, cols, rows, who).unwrap();
                let (vx, vy) = if look == Look::Hd { (16.0, 16.0) } else { (8.1, 8.1) };
                let dt = 1.0 / 240.0;
                let mut last = pose(0.0, &st);
                for k in 0..=(DUR * 240.0) as i32 {
                    let p = pose(k as f32 * dt, &st);
                    assert_eq!(p, pose(k as f32 * dt, &st));
                    let ctx = format!("{look:?} {cols}x{rows} {who:?} at {}", p.s);
                    assert!((p.x - last.x).abs() <= vx * dt + 1e-3 && p.x >= last.x, "x: {ctx}");
                    assert!((p.y - last.y).abs() <= vy * dt + 1e-3, "y: {ctx}");
                    assert!((p.tail - last.tail).abs() <= 9.0 * dt && (p.head - last.head).abs() <= 20.0 * dt, "{ctx}");
                    assert!((p.bank - last.bank).abs() <= 2.0 * dt, "{ctx}");
                    last = p;
                }
                for s in [0.0, 0.6, 10.4, 10.99] {
                    assert!(pose(s, &st).y >= st.wl as f32 + 1.9, "down at {s}");
                }
                assert_eq!(pose(5.2, &st).y, (st.wl - st.up()) as f32);
                assert!(pose(5.7, &st).blink > 0.9 && pose(5.2, &st).blink == 0.0, "it blinks once");
                assert!(pose(0.0, &st).bank == 0.0 && pose(HOLD, &st).bank == 1.0 && pose(10.999, &st).bank < 0.01);
            }
        }
    }

    #[test]
    fn a_shower_over_the_lane_fades_a_pass() {
        let (win, _) = window(Look::Hd, 120, 15);
        let f = |_: f32| 0.0;
        let land = Around { near: &f, far: &f, plants: &f, sun: None };
        let mut v = Visitors::default();
        v.act(Guest::Whale, 10.0);
        let mut cue = |t: f64, heat: f32, wet| v.cue(win, t, heat, &CLEAR, wet, &land).map_or(0.0, |c| c.2);
        let mut last = cue(15.0, 0.0, Some((0.56, 0.9)));
        assert_eq!(last, 1.0, "beside the lane it stays");
        for k in 1..=16 {
            let a = cue(15.0 + k as f64 / 16.0, 0.0, Some((0.45, 0.9)));
            assert!(a <= last && last - a < 0.2, "{last} to {a}");
            last = a;
        }
        assert_eq!(last, 0.0);
        assert!(v.shut[0], "and nobody else sets off into it");
        // on fire it fades with the sky
        let mut v = Visitors::default();
        v.act(Guest::Whale, 10.0);
        let mut cue = |t: f64, heat: f32| v.cue(win, t, heat, &CLEAR, None, &land).map_or(0.0, |c| c.2);
        assert_eq!([cue(15.0, 2.0), cue(15.1, 2.5), cue(15.2, 3.0)], [1.0, 0.5, 0.0]);
    }

    /// In half blocks the tortoise takes the place where the plants hide least of it, and keeps
    /// it for its whole pass; the whale, and a crown that grows, change no lane under way.
    #[test]
    fn the_tortoise_steps_out_from_behind_the_plants() {
        let (win, land) = window(Look::Blocks, 160, 18);
        let near = |x: f32| land.hills.iter().map(|h| h.top(x, land.k)).fold(win.gy as f32, f32::min);
        let far = |x: f32| land.far_top(x).min(land.ridge_top(x));
        let free = stage_of(Look::Blocks, 160, 18, Guest::Tortoise).unwrap();
        for at in 28..86 {
            let flower = |x: f32| if (x - at as f32).abs() <= 4.0 { 7.0 } else { win.gy as f32 };
            let st = stage(&win, Guest::Tortoise, &Around { near: &near, far: &far, plants: &flower, sun: None }).unwrap();
            let mid = pose(HOLD, &st).x.round() as i32;
            // (head, neck and most of the shell; the tail end may be behind the flower)
            let hidden = (mid + 7..mid + 20).filter(|x| (x - at).abs() <= 4).count();
            assert!(hidden <= 4, "a flower at {at} hides {hidden} columns of the tortoise at {mid}");
        }
        // nor does it stop before the sun, while there is room beside it
        for at in 30..90 {
            let st = stage(&win, Guest::Tortoise, &Around { near: &near, far: &far, plants: &|_| win.gy as f32, sun: Some((at as f32, 8.0)) }).unwrap();
            let mid = pose(HOLD, &st).x.round() as i32;
            let behind = (mid..mid + st.width()).filter(|x| (x - at).abs() <= 5).count();
            assert!(behind <= 5, "the sun at {at} stands before {behind} columns of the tortoise at {mid}");
        }
        let mut v = Visitors::default();
        let bare = |_: f32| win.gy as f32;
        let flower = |x: f32| if (x - free.x0 - 14.0).abs() <= 4.0 { 7.0 } else { win.gy as f32 };
        let lane = |v: &mut Visitors, t: f64, win: Window, plants: &dyn Fn(f32) -> f32| {
            v.cue(win, t, 0.0, &CLEAR, None, &Around { near: &near, far: &far, plants, sun: None }).map(|c| (c.0.x0, c.0.travel))
        };
        assert_eq!(lane(&mut v, 9.0, win, &bare), None);
        v.act(Guest::Tortoise, 10.0);
        let first = lane(&mut v, 10.0, win, &flower).unwrap();
        assert_ne!(first.0, free.x0, "it looks for its place when it sets off");
        assert_eq!(lane(&mut v, 12.0, win, &bare), Some(first));
        assert_eq!(lane(&mut v, 13.0, Window { crown_x0: win.crown_x0 - 30, ..win }, &bare), Some(first));
    }

    #[test]
    fn the_maps_are_sound() {
        let maps: [(&[&str], usize, usize, Guest); 6] = [
            (&art::WHALE_HB, 24, 8, Guest::Whale),
            (&art::WHALE_SD, 46, 16, Guest::Whale),
            (&art::WHALE_HD, 96, 34, Guest::Whale),
            (&art::TORT_HB, 20, 10, Guest::Tortoise),
            (&art::TORT_SD, 30, 16, Guest::Tortoise),
            (&art::TORT_HD, 60, 32, Guest::Tortoise),
        ];
        for (m, w, h, who) in maps {
            assert_eq!((m.len(), m.iter().all(|r| r.len() == w)), (h, true));
            let known = if who == Guest::Whale { WHALE } else { TORTOISE };
            let mut left: Vec<(i32, i32)> = vec![];
            for (y, r) in m.iter().enumerate() {
                for (x, ch) in r.bytes().enumerate().filter(|c| c.1 != b'.') {
                    assert!(known.iter().any(|k| k.0 == ch), "{:?} in {who:?} {w}x{h}", ch as char);
                    left.push((x as i32, y as i32));
                }
            }
            let mut open = vec![left.pop().unwrap()];
            while let Some(p) = open.pop() {
                let (near, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|q| (q.0 - p.0).abs() <= 1 && (q.1 - p.1).abs() <= 1);
                open.extend(near);
                left = rest;
            }
            assert!(left.is_empty(), "{who:?} {w}x{h} is in pieces: {left:?}");
        }
    }

    #[test]
    fn their_colours_are_not_data() {
        for c in WHALE.iter().chain(TORTOISE).map(|t| t.1).chain(BANK) {
            let (name, d) = crate::ui::extras::tests::nearest_data(hex(c));
            assert!(d >= 30.0, "{c:06x} is {d:.0} from {name}");
        }
    }
}
