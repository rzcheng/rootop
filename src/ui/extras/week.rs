//! The week in the garden (`v`): the last seven days, one plot each, in place of the garden.
//!
//! A honey flower is a day's agent tokens (stem length, linear from the soil), the pale stem
//! behind it the same weekday a week before, the bud today. The biggest day wears a ribbon, bare
//! tilled soil is a day without tokens, and an empty stake on grass a day before the first one
//! rootop knows. Tokens only: runs and turns per day are not kept, so no text speaks of them.
//!
//! The facts come from the page of the last finished read (`App::tok_settled`), never from the
//! partial pages an agent's writing causes. The scene is baked: `bg` (sky, land, stakes, last
//! week) and `full` (with everything grown); once `full` is painted, nothing is drawn until the
//! data changes the picture by a pixel. Placing comes from the window only.
mod hd;
#[cfg(test)]
mod tests;

use crate::fmt;
use crate::tokens::page::Page;
use crate::ui::canvas::{Canvas, Overlay, jsround};
use crate::ui::color::*;
use crate::ui::hd::px::hs;
use crate::ui::land::snap256;
use crate::ui::views::{Pen, cpu_col};
use crate::ui::{App, BOTH, WORKS, rewind};
use ratatui::crossterm::event::{KeyCode, KeyModifiers};

/// Seconds of the demo round at which it must show in the final picture (true) or must not
/// (false): checked against a twin without it in `scenes::the_demo_round_shows_every_extra`.
/// (Not after it closes: the bees waited while it stood in for the garden, so they fly on a little
/// behind the twin's. `the_demo_shows_the_week` checks that it is closed at 96.5 s.)
#[cfg(test)]
pub const SHOWS: &[(f64, bool)] = &[(88.0, false), (92.0, true)];

/// When the demo opens it, in seconds of the round (closed 0.5 s before the round wraps, so its
/// fade is over by then).
const DEMO: std::ops::Range<f64> = 88.5..95.5;
/// The demo keeps out of the way for this long after a key.
const HANDS_ON: f64 = 10.0;
/// Rewind's crossfade is 0.4 s; the picture may only rest once it is surely over.
const HOLD: f64 = 0.42;
/// The text fades in over this long, and so does the ribbon.
const FADE: f64 = 0.4;
/// The first stem starts this long after opening, each next one a little later.
const START: f64 = 0.25;
const STAGGER: f64 = 0.06;
/// How long a plant grows, unless that would be faster than `TOP` (scene px a second).
const GROW: f64 = 1.85;
const TOP: f64 = 28.0;
/// The last part of the growth, in which the head opens.
const BLOOM: f64 = 0.3;

// ---------------------------------------------------------------- the facts
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum State {
    /// the token reader is switched off
    #[default]
    Off,
    /// it is on, and no read has finished yet
    Reading,
    NoAgents,
    NoTokens,
    Known,
}
impl State {
    /// Is anything known about single days?
    fn days(self) -> bool {
        matches!(self, State::NoTokens | State::Known)
    }
}

/// What the scene says. All of it is token counts.
#[derive(Clone, Default, PartialEq, Debug)]
struct Facts {
    state: State,
    /// the local day of the page (days since 1970-01-01)
    today: i32,
    /// tokens per day, oldest first, today last (None: before the first day rootop knows)
    days: [Option<u64>; 7],
    /// the same weekdays a week before
    prev: [Option<u64>; 7],
    best: Option<usize>,
    /// percent against the week before, up to the same time of day
    change: Option<i32>,
    /// the project that used most, and its percent
    top: Option<(String, u8)>,
    /// the hour the busiest three-hour window starts
    busy: Option<u8>,
}

/// Where the facts come from.
struct Source<'a> {
    reader: bool,
    agents: bool,
    page: Option<&'a Page>,
    now: f64,
}

fn total(v: &[Option<u64>]) -> u64 {
    v.iter().flatten().fold(0u64, |a, b| a.saturating_add(*b))
}

impl Facts {
    /// Read the page. What is already shown (percent, project, hours) gives way only to a clear
    /// change, so a number on an edge doesn't flip back and forth.
    fn read(&mut self, s: &Source) {
        let page = match (s.reader, s.page) {
            (true, Some(p)) => p,
            (on, _) => return *self = Facts { state: if on { State::Reading } else { State::Off }, ..Default::default() },
        };
        let year = &page.day.year;
        let at = |age: usize| year.len().checked_sub(1 + age).and_then(|i| year[i]);
        self.today = page.today;
        self.days = std::array::from_fn(|k| at(6 - k));
        self.prev = std::array::from_fn(|k| at(13 - k));
        let some = |v: &[Option<u64>]| v.iter().flatten().filter(|v| **v > 0).count();
        self.state = match (some(&self.days) + some(&self.prev), s.agents) {
            (0, false) => State::NoAgents,
            (0, true) => State::NoTokens,
            _ => State::Known,
        };
        if self.state != State::Known {
            (self.best, self.change, self.top, self.busy) = (None, None, None, None);
            return;
        }
        let active = some(&self.days);
        // (`max_by_key` keeps the last of equals: the later day)
        self.best = (0..7).filter(|&k| self.days[k].is_some_and(|v| v > 0)).max_by_key(|&k| self.days[k]).filter(|_| active >= 2);
        self.change = change(self, page, s.now).map(|raw| match self.change {
            Some(c) if (raw - c as f64).abs() <= 0.7 => c,
            _ => raw.round().clamp(-100.0, 1e6) as i32,
        });
        self.read_top(page);
        self.busy = if active >= 2 { busiest(page, self.busy) } else { None };
    }
    fn read_top(&mut self, page: &Page) {
        let all = &page.wins[1].projects;
        let sum = all.iter().fold(0u64, |a, p| a.saturating_add(p.1)) as f64;
        let Some((lead, most)) = all.first().filter(|p| p.1 > 0) else { return self.top = None };
        let pct = |v: u64| (v as f64 / sum * 100.0).round() as u8;
        // the one on show stays until another is ahead by 2% of the week
        if let Some((name, p)) = &mut self.top
            && let Some((_, v)) = all.iter().find(|x| x.0 == *name)
            && (name == lead || (most.saturating_sub(*v)) as f64 <= 0.02 * sum)
        {
            *p = pct(*v);
            return;
        }
        self.top = Some((lead.clone(), pct(*most)));
    }
}

/// This week against the week before, in percent. Today is not over, so the day a week ago counts
/// only up to the same time of day; without that a morning would always look like a drop.
fn change(f: &Facts, page: &Page, now: f64) -> Option<f64> {
    if f.days.iter().chain(&f.prev).any(|d| d.is_none()) {
        return None;
    }
    // (a page from before midnight says nothing about the new day)
    if crate::tokens::util::Days::new().of(now) != page.today {
        return None;
    }
    let (hour, minute) = fmt::local_hm(now);
    let that_day = f.prev[6]? as f64;
    let mut part = 0.0;
    if that_day > 0.0 {
        let h = page.hours.get(page.hours.len().checked_sub(8)?)?;
        let sum: f64 = h.iter().map(|v| *v as f64).sum();
        if sum <= 0.0 {
            return None;
        }
        let hour = hour.min(23) as usize;
        let past: f64 = h[..hour].iter().map(|v| *v as f64).sum::<f64>() + h[hour] as f64 * minute as f64 / 60.0;
        part = that_day * past / sum;
    }
    let before = total(&f.prev[..6]) as f64 + part;
    (before > 0.0).then(|| (total(&f.days) as f64 / before - 1.0) * 100.0)
}

/// The start of the busiest three hours over the last seven days. `old` stays until another
/// window has 5% more.
fn busiest(page: &Page, old: Option<u8>) -> Option<u8> {
    let mut h = [0f64; 24];
    for row in page.hours.iter().rev().take(7) {
        for (a, v) in h.iter_mut().zip(row) {
            *a += *v as f64;
        }
    }
    let win = |s: usize| h[s] + h[s + 1] + h[s + 2];
    let best = (0..22).rev().max_by(|a, b| win(*a).total_cmp(&win(*b)))?;
    if win(best) <= 0.0 {
        return None;
    }
    match old {
        Some(o) if win(best) <= 1.05 * win(o.min(21) as usize) => Some(o),
        _ => Some(best as u8),
    }
}

// ---------------------------------------------------------------- the geometry
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Look {
    Half,
    Std,
    Hd,
}
impl Look {
    fn of(pxc: i32) -> Look {
        match pxc {
            4 => Look::Hd,
            2 => Look::Std,
            _ => Look::Half,
        }
    }
    fn cell(self) -> (i32, i32) {
        match self {
            Look::Half => (1, 2),
            Look::Std => (2, 4),
            Look::Hd => (4, 8),
        }
    }
}

/// Where everything stands: from the window alone, the same for all seven plots.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Geo {
    look: Look,
    cols: i32,
    rows: i32,
    cw: i32,
    ch: i32,
    w: i32,
    h: i32,
    /// cells a plot, cells left of the first, px a plot
    pc: i32,
    margin: i32,
    pitch: i32,
    /// two label rows, and amounts in the second
    two: bool,
    amounts: bool,
    /// depth of the soil, its surface (the zero line), the top of the plants' room
    dep: i32,
    g: i32,
    t: i32,
    /// head radius, longest stem
    r: i32,
    room: i32,
    /// stem and last week's stem from the plot's middle, last week's ring (None: no room for them)
    sx: i32,
    ghost: Option<(i32, i32)>,
    /// half widths of the mound (HD: the island) and of the tilled patch
    hw: i32,
    patch: i32,
}

impl Geo {
    fn new(cols: i32, rows: i32, look: Look) -> Geo {
        let (cw, ch) = look.cell();
        let (w, h) = (cols * cw, rows * ch);
        let pc = (cols / 7).max(1);
        let pitch = pc * cw;
        let two = rows >= if look == Look::Half { 13 } else { 8 };
        let dep = match look {
            Look::Half => 2,
            Look::Std => 4,
            Look::Hd => (h * 11 / 100).clamp(10, 22),
        };
        let g = h - if two { 2 } else { 1 } * ch - dep;
        let (t, r, sx, ghost, hw) = match look {
            Look::Half => {
                let (sx, ghost) = match pitch {
                    22.. => (0, Some((6, 1))),
                    11.. => (-1, Some((4, 1))),
                    _ => (0, None),
                };
                (ch + 1, if pitch >= 11 { 2 } else { 1 }, sx, ghost, pitch * 45 / 100)
            }
            Look::Std => {
                let r = if pitch >= 22 && h >= 48 {
                    3
                } else if h >= 32 {
                    2
                } else {
                    1
                };
                let (sx, ghost) = match pitch {
                    34.. => (0, Some((8, 2))),
                    16.. => (-2, Some((5, 2))),
                    _ => (0, None),
                };
                (ch + 2, r, sx, ghost, pitch * 40 / 100)
            }
            Look::Hd => {
                let (sx, ghost) = match pitch {
                    80.. => (0, Some((16, 4))),
                    32.. => (-4, Some((9, 3))),
                    _ => (0, None),
                };
                (ch + 4, if pitch >= 56 && h >= 112 { 6 } else { 4 }, sx, ghost, (pitch * 44 / 100).min(46))
            }
        };
        let margin = ((cols - 7 * pc) / 2).max(0);
        let room = (g - t - 2 * r - 1).max(1);
        Geo { look, cols, rows, cw, ch, w, h, pc, margin, pitch, two, amounts: two && pc >= 6, dep, g, t, r, room, sx, ghost, hw, patch: pitch * 30 / 100 }
    }
    /// The middle of plot `i` (px).
    fn cx(&self, i: usize) -> i32 {
        (self.margin + i as i32 * self.pc) * self.cw + self.pitch / 2
    }
    /// The column where a text of `n` cells stands centred on plot `i`.
    fn col(&self, i: usize, n: i32) -> i32 {
        self.margin + i as i32 * self.pc + (self.pc - n) / 2
    }
    /// A stem of this length is long enough to carry a ribbon.
    fn ribbon(&self, len: i32) -> bool {
        len >= if self.look == Look::Hd { 10 } else { 5 }
    }
}

/// Is a garden of `rows` rows drawn at all (as in `views::garden_strip`)?
fn fits(app: &App, rows: i32) -> bool {
    rows * app.px_per_cell().1 >= 24
}

/// No plant (a known day without tokens), no data (a stake), nothing claimed yet (grass).
const BARE: i16 = -1;
const UNKNOWN: i16 = -2;
const GRASS: i16 = -3;

/// What the picture depends on: a stem in whole px, so sixteen readings a second bake nothing.
#[derive(PartialEq, Clone, Debug)]
struct Key {
    geo: Geo,
    flat: bool,
    len: [i16; 7],
    prev: [i16; 7],
    /// the plot with the ribbon (7: none)
    best: u8,
}
impl Key {
    fn new(f: &Facts, geo: Geo, flat: bool) -> Key {
        let most = f.days.iter().chain(&f.prev).flatten().copied().max().unwrap_or(0).max(1) as f64;
        let len = |v: &Option<u64>| match v {
            _ if !f.state.days() => GRASS,
            None => UNKNOWN,
            Some(0) => BARE,
            Some(v) => (*v as f64 / most * geo.room as f64).round() as i16,
        };
        let days = f.days.each_ref().map(len);
        let best = f.best.filter(|&b| geo.ribbon(days[b] as i32)).map_or(7, |b| b as u8);
        Key { geo, flat, len: days, prev: f.prev.each_ref().map(len), best }
    }
    /// When plant `i` starts to grow and when it is grown (s after the growth began).
    fn span(&self, i: usize) -> (f64, f64) {
        let a = START + STAGGER * i as f64;
        let way = self.len[i] as f64 + (2 * self.geo.r + 2) as f64;
        let top = TOP * if self.geo.look == Look::Hd { 2.0 } else { 1.0 };
        (a, a + GROW.max(1.25 * way / top))
    }
    /// How far above the soil plant `i` has its pair of leaves: halfway up, or lower where the
    /// head or the ribbon would meet them. None: no room for a pair.
    fn leaves(&self, i: usize) -> Option<i32> {
        let len = self.len[i] as i32;
        // (from the head's foot down to the lower leaf, a px of air included)
        let below = match (self.geo.look, self.best as usize == i) {
            (Look::Half, _) => return None,
            (Look::Std, false) => 5,
            (Look::Std, true) => 9,
            (Look::Hd, false) => 9,
            (Look::Hd, true) => 18,
        };
        let up = (len / 2).min(len - below);
        (len > 8 && up >= 2).then_some(up)
    }
    /// When everything stands, the ribbon too.
    fn grown_at(&self) -> f64 {
        let end = (0..7).filter(|&i| self.len[i] >= 0).map(|i| self.span(i).1).fold(0.0, f64::max);
        if self.best < 7 { end.max(self.span(self.best as usize).1 + FADE) } else { end }
    }
}

/// How far along at `u` 0..1: steady, with soft ends (never faster than 1.25 times the mean).
fn soft(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    if u < 0.2 {
        u * u / 0.32
    } else if u > 0.8 {
        1.0 - (1.0 - u) * (1.0 - u) / 0.32
    } else {
        (u - 0.1) / 0.8
    }
}

// ---------------------------------------------------------------- the art
const SKY: [Rgb; 4] = [hex(0x1E1C45), hex(0x3A3468), hex(0x5E4F80), hex(0x8C6C8E)];
/// The sky in 256 colours, and what else would land on the wrong hue there (greys and olives).
const SKY_FLAT: [Rgb; 4] = [hex(0x00005F), hex(0x5F5F87), hex(0x5F5F87), hex(0x875F87)];
const FLAT: [(Rgb, Rgb); 5] = [(CORE, hex(0x875F00)), (CORE_LIT, hex(0x875F00)), (TILLED, hex(0x875F5F)), (RIDGE, hex(0x4E4E4E)), (HILL, hex(0x303030))];
const RIDGE: Rgb = hex(0x4A4770);
const HILL: Rgb = hex(0x39405A);
const GRASS_LIP: Rgb = hex(0x5F8A48);
const TILLED: Rgb = hex(0x6B4A32);
const FURROW: Rgb = hex(0x573B28);
const SOIL: Rgb = hex(0x4A3326);
const BEDROCK: Rgb = hex(0x241C15);
const PETAL_T: Rgb = hex(0xFAC775);
const PETAL_D: Rgb = hex(0xB8741F);
const CORE: Rgb = hex(0x6B3F1A);
const CORE_LIT: Rgb = hex(0x8A5A2A);
const EDGE: Rgb = hex(0x33220F);
const STEM_C: Rgb = hex(0x4F8038);
const LEAF_C: Rgb = hex(0x77A850);
const CALYX: Rgb = hex(0x5E8A4A);
const STEM_EDGE: Rgb = hex(0x2C4A24);
/// last week
const PALE: Rgb = hex(0xC9CCE0);
const RIBBON: Rgb = hex(0xDDE3EE);
const KNOT: Rgb = hex(0x9AA3B8);
const STAKE: Rgb = hex(0x8E867C);
const PLATE: Rgb = hex(0x6A645E);

const INKS: [(char, Rgb); 12] = [
    ('T', PETAL_T),
    ('H', HONEY),
    ('D', PETAL_D),
    ('C', CORE),
    ('c', CORE_LIT),
    ('G', CALYX),
    ('R', RIBBON),
    ('K', KNOT),
    ('W', STAKE),
    ('S', PLATE),
    ('L', LEAF_C),
    ('E', STEM_EDGE),
];

const HEAD1: &[&str] = &[".T.", "HCH", ".H."];
const HEAD2: &[&str] = &[".HTH.", "THCHT", "HCCCH", "THCHT", ".HTH."];
const HEAD3: &[&str] = &["..HTH..", ".TTHTT.", "HTHCHTH", "THCCCHT", "HTHCHTH", ".TTHTT.", "..HDH.."];
const BUD1: &[&str] = &[".T.", "GHG", ".G."];
const BUD2: &[&str] = &["..T..", ".HTH.", ".HHH.", "GHHHG", ".GGG."];
const BUD3: &[&str] = &["...T...", "..HTH..", ".HHTHH.", ".HHHHH.", "GHHHHHG", ".GGHGG.", "..GGG.."];
const STAKE_ART: &[&str] = &["WWWWW", "WSSSW", "WWWWW", "..W..", "..W..", "..W.."];
const STAKE_HALF: &[&str] = &["WWW", "WWW", ".W.", ".W."];
/// Two loops and a knot (an X would read as crossed out).
const BOW: &[&str] = &["RR...RR", "RRRKRRR", "RR...RR"];
const BOW_HALF: &[&str] = &["RR.RR", "RRKRR", "RR.RR"];

/// The open flower and the closed bud of radius `r`.
fn heads(r: i32) -> (&'static [&'static str], &'static [&'static str]) {
    match r {
        1 => (HEAD1, BUD1),
        2 => (HEAD2, BUD2),
        3 => (HEAD3, BUD3),
        4 => (hd::HEAD4, hd::BUD4),
        _ => (hd::HEAD6, hd::BUD6),
    }
}

/// `c`, or what stands for it in 256 colours.
fn tone(c: Rgb, flat: bool) -> Rgb {
    if !flat {
        return c;
    }
    snap256(FLAT.iter().find(|f| f.0 == c).map_or(c, |f| f.1))
}

fn ink(ch: char) -> Option<Rgb> {
    INKS.iter().find(|i| i.0 == ch).map(|i| i.1)
}

/// One px of a head: its place from the head's middle, its colour and alpha closed and open.
#[derive(Clone, Copy)]
struct Dab {
    x: i32,
    y: i32,
    bud: (Rgb, f32),
    open: (Rgb, f32),
}

/// A head's px as (place, colour, alpha), its outline included.
fn head_px(rows: &[&str], r: i32) -> std::collections::BTreeMap<(i32, i32), (Rgb, f32)> {
    let mut px = std::collections::BTreeMap::new();
    if r >= 4 {
        return hd::head_px(rows, r);
    }
    for (y, row) in (-r..).zip(rows) {
        for (x, ch) in (-r..).zip(row.chars()) {
            if let Some(c) = ink(ch) {
                px.insert((x, y), (c, 1.0));
            }
        }
    }
    if r >= 2 {
        let body: Vec<(i32, i32)> = px.keys().copied().collect();
        for (x, y) in body {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                px.entry((x + dx, y + dy)).or_insert((EDGE, 0.8));
            }
        }
    }
    px
}

/// The bud that opens into the flower, px by px, so the one turns into the other without a seam.
fn opening(r: i32, flat: bool) -> Vec<Dab> {
    let (open, bud) = heads(r);
    let (open, bud) = (head_px(open, r), head_px(bud, r));
    let mut at: Vec<(i32, i32)> = open.keys().chain(bud.keys()).copied().collect();
    at.sort_unstable();
    at.dedup();
    at.into_iter()
        .map(|k| {
            let at = |px: &std::collections::BTreeMap<_, (Rgb, f32)>| px.get(&k).map(|p| (tone(p.0, flat), p.1));
            let (a, b) = (at(&bud), at(&open));
            let c = a.or(b).map_or([0.0; 3], |p| p.0);
            Dab { x: k.0, y: k.1, bud: a.unwrap_or((c, 0.0)), open: b.unwrap_or((c, 0.0)) }
        })
        .collect()
}

/// The canvas, and how it is painted on: in 256 colours every px lands on a flat colour, and
/// nothing dithers. Counts the px, for the cost test.
struct Brush<'a> {
    cv: &'a mut Canvas,
    flat: bool,
    n: usize,
    /// nothing is painted from this row on (a plant rises out of the soil)
    floor: i32,
}
impl<'a> Brush<'a> {
    fn new(cv: &'a mut Canvas, flat: bool) -> Self {
        Brush { cv, flat, n: 0, floor: i32::MAX }
    }
    fn dot(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if a <= 0.0 || x < 0 || y < 0 || x >= self.cv.w || y >= self.cv.h.min(self.floor) {
            return;
        }
        let c = if a < 1.0 { mix(self.cv.get(x, y), c, a) } else { c };
        self.cv.set(x, y, if self.flat { snap256(c) } else { c });
        self.n += 1;
    }
    /// A pattern of rows, `k` px a dot, its top left at (x, y).
    fn pat(&mut self, x: i32, y: i32, rows: &[&str], k: i32, a: f32) {
        for (j, row) in (0..).zip(rows) {
            for (i, ch) in (0..).zip(row.chars()) {
                if let Some(c) = ink(ch) {
                    for q in 0..k * k {
                        self.dot(x + i * k + q % k, y + j * k + q / k, c, a);
                    }
                }
            }
        }
    }
}

/// Sky, two lines of hills, the ground with its seven mounds (half blocks and the standard look).
fn backdrop(b: &mut Brush, key: &Key) {
    let g = &key.geo;
    let (w, high) = (g.w as f32, (g.g - g.t) as f32);
    let line = |x: i32, base: f32, a: f32, f: f32, p: f32| g.g as f32 - high * (base + a * (f * x as f32 / w + p).sin());
    let skyline: Vec<(f32, f32)> =
        (0..g.w).map(|x| (line(x, 0.34, 0.07, 7.0, 1.0) - high * 0.04 * (17.0 * x as f32 / w).sin(), line(x, 0.16, 0.06, 5.0, 4.0))).collect();
    for y in 0..g.g + 2 {
        let v = (y as f32 / (g.g as f32 * 0.72).max(1.0)).min(1.0) * 3.0;
        let sky = if key.flat {
            // (four bands: a dither would be noise behind thin stems)
            SKY_FLAT[((v * 4.0 / 3.0) as usize).min(3)]
        } else {
            let s = (v as usize).min(2);
            mix(SKY[s], SKY[s + 1], v - s as f32)
        };
        for (x, (ridge, hill)) in (0..).zip(&skyline) {
            let c = if y as f32 >= *hill {
                tone(HILL, key.flat)
            } else if y as f32 >= *ridge {
                tone(RIDGE, key.flat)
            } else {
                sky
            };
            b.dot(x, y, c, 1.0);
        }
    }
    // a few still stars, clear of the text row
    let (top, low) = (g.ch + 2, g.t + g.room / 3);
    if !key.flat && low > top {
        for i in 0..(g.w / 9).clamp(14, 40) {
            let x = hs(i as f32, 3.0) * w;
            let y = top as f32 + hs(i as f32, 7.0) * (low - top) as f32;
            // (none where a head or a pale ring may stand: it would stick to it)
            let near = |at: i32, r: i32| (0..7).any(|i| (x as i32 - g.cx(i) - at).abs() <= r + 2);
            if !near(g.sx, g.r) && !g.ghost.is_some_and(|(at, r)| near(at, r)) {
                b.dot(x as i32, y as i32, PALE, 0.35);
            }
        }
    }
    let lip = if g.look == Look::Half { 1 } else { 2 };
    for x in 0..g.w {
        let i = (0..7usize).find(|&i| (x - g.cx(i)).abs() <= g.hw);
        let top = g.g + if i.is_some() { 0 } else { lip };
        let tilled = i.is_some_and(|i| key.len[i] >= BARE && (x - g.cx(i)).abs() <= g.patch);
        for y in top..g.h {
            // (no dark edge in half blocks: it is half a cell, and a cell with a letter has one colour)
            let c = if y == g.h - 1 && g.look != Look::Half {
                BEDROCK
            } else if y - top >= lip {
                SOIL
            } else if !tilled {
                GRASS_LIP
            } else if g.look != Look::Half && (x + y - top).rem_euclid(4) == 0 {
                FURROW
            } else {
                tone(TILLED, key.flat)
            };
            b.dot(x, y, c, 1.0);
        }
    }
}

/// The stakes of days without data, and the week before.
fn behind(b: &mut Brush, key: &Key) {
    let g = &key.geo;
    for i in 0..7 {
        if key.len[i] == UNKNOWN {
            let (art, k) = match g.look {
                Look::Half => (STAKE_HALF, 1),
                Look::Std => (STAKE_ART, 1),
                Look::Hd => (STAKE_ART, 2),
            };
            b.pat(g.cx(i) + g.sx - art[0].len() as i32 * k / 2, g.g - art.len() as i32 * k, art, k, 1.0);
        }
        let (Some((gx, r)), len) = (g.ghost, key.prev[i] as i32) else { continue };
        let x = g.cx(i) + gx;
        if len == BARE as i32 {
            for d in 0..3 {
                b.dot(x - 1 + d, g.g - 1, PALE, 0.55);
            }
        }
        if len < 0 {
            continue;
        }
        let cy = g.g - len - g.r - 1;
        if g.look == Look::Hd {
            hd::pale(b, x, cy, r, g.g);
            continue;
        }
        for y in cy + r + 1..g.g {
            b.dot(x, y, PALE, 0.38);
        }
        for (dx, dy) in (-r..=r).flat_map(|dx| (-r..=r).map(move |dy| (dx, dy))) {
            let ring = if r == 1 { dx.abs() + dy.abs() == 1 } else { (dx.abs() == r) != (dy.abs() == r) };
            if ring {
                b.dot(x + dx, cy + dy, PALE, 0.5);
            }
        }
    }
}

/// The plants, `el` seconds into their growth (infinite: grown).
fn plants(b: &mut Brush, key: &Key, dabs: &[Dab], el: f64) {
    let g = &key.geo;
    let hd = g.look == Look::Hd;
    // where each head is now, and how far its plant is out of the soil
    let at: [Option<(i32, i32, i32)>; 7] = std::array::from_fn(|i| {
        let (t0, t1) = key.span(i);
        let way = (key.len[i] as i32 + 2 * g.r + 2) as f64;
        let up = jsround((way * soft((el - t0) / (t1 - t0))) as f32);
        (key.len[i] >= 0 && up > 0).then(|| (g.cx(i) + g.sx, g.g + g.r + 1 - up, up))
    });
    b.floor = g.g;
    for (x, cy, _) in at.iter().flatten() {
        for y in cy + g.r..g.g {
            if hd {
                for (dx, c) in [(-1, STEM_EDGE), (0, STEM_C), (1, LEAF_C), (2, STEM_EDGE)] {
                    b.dot(x + dx, y, c, 1.0);
                }
            } else {
                b.dot(*x, y, STEM_C, 1.0);
            }
        }
    }
    // a pair of leaves, fading in once the head is past
    for (i, p) in at.iter().enumerate() {
        let (Some((x, _, up)), Some(leaf)) = (p, key.leaves(i)) else { continue };
        let y = g.g - leaf;
        // (over the last px of a short stem, so that a grown plant's leaves are whole)
        let way = (key.len[i] as i32 - leaf).min(if hd { 8 } else { 4 });
        let a = ((up - 2 * g.r - 2 - leaf) as f32 / way as f32).clamp(0.0, 1.0);
        if hd {
            hd::leaves(b, *x, y, a);
        } else {
            for (dx, dy, c) in [(-1, 0, LEAF_C), (-2, -1, LEAF_C), (1, -3, CALYX), (2, -4, CALYX)] {
                b.dot(x + dx, y + dy, c, a);
            }
        }
    }
    for (i, p) in at.iter().enumerate() {
        let Some((x, cy, _)) = p else { continue };
        // today keeps its bud: it is not over
        let open = if i == 6 { 0.0 } else { ((el - key.span(i).1) / BLOOM + 1.0).clamp(0.0, 1.0) as f32 };
        for d in dabs {
            let a = d.bud.1 + (d.open.1 - d.bud.1) * open;
            b.dot(x + d.x, cy + d.y, mix(d.bud.0, d.open.0, open), a);
        }
    }
    if let Some(Some((x, cy, _))) = at.get(key.best as usize) {
        let a = ((el - key.span(key.best as usize).1) / FADE).clamp(0.0, 1.0) as f32;
        let y = cy + g.r;
        match (g.look, g.r) {
            (Look::Hd, _) => hd::bow(b, *x, y + 4, a),
            (Look::Half, 1) => b.pat(x - 1, y + 2, &["RRR"], 1, a),
            _ if g.ghost.is_none() => b.pat(x - 1, y + 2, &["RRR"], 1, a),
            (Look::Half, _) => b.pat(x - 2, y + 2, BOW_HALF, 1, a),
            _ => b.pat(x - 3, y + 2, BOW, 1, a),
        }
    }
    b.floor = i32::MAX;
}

// ---------------------------------------------------------------- the words
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// The weekday of a local day (days since 1970-01-01, a Thursday).
fn weekday(day: i32) -> &'static str {
    WEEKDAYS[(day + 3).rem_euclid(7) as usize]
}

/// Whole parts joined with ` · `, dropped from the end until they fit `room` cells.
fn fitting(parts: &[String], room: usize) -> String {
    let mut s = String::new();
    for p in parts {
        let more = if s.is_empty() { p.chars().count() } else { p.chars().count() + 3 };
        if s.chars().count() + more > room {
            break;
        }
        if !s.is_empty() {
            s.push_str(" · ");
        }
        s.push_str(p);
    }
    s
}

/// The line on top.
fn headline(f: &Facts, cols: i32) -> String {
    match f.state {
        State::Off => return "token reading is off".into(),
        State::Reading => return "still reading the logs".into(),
        State::NoAgents => return "no agent logs found".into(),
        State::NoTokens => return "no agent tokens yet".into(),
        State::Known => {}
    }
    let sum = fmt::count(total(&f.days));
    // (the sum of the days it knows, so it names that many)
    let known = f.days.iter().flatten().count();
    let s = if known == 1 { "" } else { "s" };
    let mut parts = vec![format!("{sum}{} in {known} day{s}", if cols < 44 { "" } else { " tokens" })];
    match f.change {
        Some(0) => parts.push("same as the week before".into()),
        Some(c) if c >= 900 => parts.push(format!("x{} the week before", (c as f64 / 100.0 + 1.0).round())),
        Some(c) => parts.push(format!("{}{}% on the week before", if c > 0 { '+' } else { '−' }, c.abs())),
        None => {}
    }
    match &f.top {
        // (what `util::project_of` calls every folder outside the roots)
        Some((name, p)) if name == "other" => parts.push(format!("outside your projects {p}%")),
        Some((name, p)) if !name.is_empty() => parts.push(format!("{} {p}%", fmt::trunc(name, 18))),
        _ => {}
    }
    if let Some(h) = f.busy {
        parts.push(format!("busiest {h}:00-{}:00", h + 3));
    }
    fitting(&parts, (cols - 4).max(0) as usize)
}

/// The words over the picture: the line on top, weekdays and amounts under the plots.
fn words(cv: &mut Canvas, f: &Facts, g: &Geo, alpha: f32) {
    cv.overlays.clear();
    let mut put = |x: i32, row: i32, text: String, fg: Rgb, bold: bool| {
        cv.overlays.push(Overlay { x, row, text, fg, alpha, pill: 0.0, bold, span: None });
    };
    put(2, 0, headline(f, g.cols), TX, false);
    if !f.state.days() {
        return;
    }
    let row = g.rows - if g.two { 2 } else { 1 };
    for i in 0..7 {
        let name = if i == 6 && g.pc >= 6 { "today" } else { weekday(f.today - 6 + i as i32) };
        if g.pc >= 3 {
            put(g.col(i, name.len() as i32), row, name.into(), if i == 6 { TX } else { SEC }, i == 6);
        }
        if g.amounts {
            let best = f.best == Some(i);
            let (s, fg) = match f.days[i] {
                None => ((if g.pc >= 8 { "no data" } else { "?" }).to_string(), SEC),
                Some(0) => ("-".to_string(), SEC),
                Some(v) => (fmt::count(v), if best { HONEY } else { TX }),
            };
            put(g.col(i, s.chars().count() as i32), row + 1, s, fg, best);
        }
    }
}

// ---------------------------------------------------------------- the state
#[derive(Default)]
pub struct Week {
    on: bool,
    /// the demo opened it (and closes it again); was it the demo's time at the last tick?
    by_demo: bool,
    demo_was: bool,
    /// the last key anyone pressed
    last_key: Option<f64>,
    /// when the growth began, and the text's fade (-inf: long ago)
    grow_t0: f64,
    text_t0: f64,
    /// the last crossfade begun here
    held_t: f64,
    settled: bool,
    facts: Facts,
    /// the words are out of date
    stale: bool,
    /// what `bg` and `full` show
    key: Option<Key>,
    bg: Vec<Rgb>,
    full: Vec<Rgb>,
    dabs: Vec<Dab>,
    #[cfg(test)]
    bakes: u32,
    #[cfg(test)]
    painted: usize,
}

const LONG_AGO: f64 = f64::NEG_INFINITY;

impl Week {
    /// The scene stands in for the garden.
    pub fn on(&self) -> bool {
        self.on
    }
    /// The finished picture is on the canvas: nothing moves until the data does.
    pub fn settled(&self) -> bool {
        self.on && self.settled
    }
    /// Something else drew on the garden's canvas (the Works' sky): the picture must be painted again.
    pub fn unsettle(&mut self) {
        self.settled = false;
    }
    /// Sky, land, stakes and last week into `bg`; `full` waits until everything has grown.
    fn bake(&mut self, key: Key) {
        // (a canvas around the kept buffer: a rebake allocates nothing)
        let g = key.geo;
        let mut cv = Canvas::new(1, 1);
        (cv.w, cv.h, cv.px) = (g.w, g.h, std::mem::take(&mut self.bg));
        cv.px.resize((g.w * g.h) as usize, [0.0; 3]);
        let mut b = Brush::new(&mut cv, key.flat);
        if g.look == Look::Hd {
            hd::backdrop(b.cv, &key);
        } else {
            backdrop(&mut b, &key);
        }
        behind(&mut b, &key);
        self.bg = cv.px;
        self.full.clear();
        self.dabs = opening(g.r, key.flat);
        self.key = Some(key);
        #[cfg(test)]
        {
            self.bakes += 1;
        }
    }
    /// The finished picture, on top of `bg`.
    fn finish(&mut self) {
        let Some(key) = &self.key else { return };
        let mut cv = Canvas::new(1, 1);
        (cv.w, cv.h, cv.px) = (key.geo.w, key.geo.h, std::mem::take(&mut self.full));
        cv.px.clear();
        cv.px.extend_from_slice(&self.bg);
        plants(&mut Brush::new(&mut cv, key.flat), key, &self.dabs, f64::INFINITY);
        self.full = cv.px;
    }
}

/// The facts, now. True: they changed.
fn read(app: &mut App) -> bool {
    let wk = &mut app.garden.extras.week;
    let old = wk.facts.clone();
    wk.facts.read(&Source { reader: app.tokens_on, agents: !app.tok.agents.is_empty(), page: app.tok_settled.as_deref(), now: app.m.snap.when });
    let changed = old != wk.facts;
    wk.stale |= changed;
    changed
}

/// Crossfade from the frame on screen to the next ones.
fn hold(app: &mut App) {
    rewind::hold_frame(app);
    let wk = &mut app.garden.extras.week;
    wk.held_t = if app.calm { LONG_AGO } else { app.t };
    wk.settled = false;
}

/// Open the scene in the garden on screen. `fade`: crossfade from what the canvas shows;
/// `grown`: no growth.
fn open(app: &mut App, by_demo: bool, fade: bool, grown: bool) {
    if app.closeup.on() {
        app.closeup.close(&app.cv, app.t, app.calm);
    }
    rewind::drop_caption(app);
    let (t, grown) = (app.t, grown || app.calm);
    let wk = &mut app.garden.extras.week;
    *wk = Week {
        on: true,
        by_demo,
        demo_was: wk.demo_was,
        last_key: wk.last_key,
        grow_t0: if grown { LONG_AGO } else { t },
        text_t0: if grown { LONG_AGO } else { t },
        held_t: LONG_AGO,
        stale: true,
        ..Default::default()
    };
    if fade {
        hold(app);
    }
    read(app);
}

/// Close it and free its pictures; the garden comes back under a crossfade.
fn close(app: &mut App, fade: bool) {
    if fade {
        rewind::hold_frame(app);
    }
    let wk = &mut app.garden.extras.week;
    *wk = Week { demo_was: wk.demo_was, last_key: wk.last_key, ..Default::default() };
}

// ---------------------------------------------------------------- what the app calls
/// The data tick. `phase`: seconds into the demo's round; `ROOTOP_DEMO_SHOW=week` is `extras.held`.
pub fn tick(app: &mut App, phase: Option<f64>) {
    let ex = &app.garden.extras;
    let held = ex.held.as_ref().filter(|_| phase.is_some()).map(|h| h.who == super::Who::Week);
    // the demo acts on the edges of its time only: who opened the scene by hand keeps it, and who
    // closed it doesn't get it back this round
    let want = held.unwrap_or_else(|| phase.is_some_and(|p| DEMO.contains(&p)));
    let was = std::mem::replace(&mut app.garden.extras.week.demo_was, want);
    let ex = &app.garden.extras;
    if want && !was && !ex.still && !ex.week.on {
        if held == Some(true) {
            open(app, false, false, true);
        } else {
            let hands_on = ex.week.last_key.is_some_and(|k| (0.0..HANDS_ON).contains(&(app.t - k)));
            if ex.gate.seen && !app.calm && !app.paused && !hands_on && fits(app, app.garden_rows) {
                open(app, true, true, false);
            }
        }
    } else if !want && was && ex.week.by_demo {
        close(app, true);
    }
    if !app.garden.extras.week.on {
        return;
    }
    let before = app.garden.extras.week.facts.state;
    if read(app) && before != State::Known && app.garden.extras.week.facts.state == State::Known {
        // the first real data: the plants grow now
        hold(app);
        app.garden.extras.week.grow_t0 = if app.calm { LONG_AGO } else { app.t - START };
    }
}

/// Every key that reaches the app, before anyone acts on it (the demo does not open the scene over someone).
pub fn touched(app: &mut App) {
    app.garden.extras.week.last_key = Some(app.t);
}

/// `v`, and the keys that close the scene first. True: the key is used up.
pub fn key(app: &mut App, code: KeyCode, mods: KeyModifiers) -> bool {
    if !app.garden.extras.on.week || mods.contains(KeyModifiers::CONTROL) {
        return false;
    }
    if app.garden.extras.week.on {
        return match code {
            KeyCode::Char('v') | KeyCode::Esc => {
                close(app, true);
                true
            }
            // they act on the garden: it comes back, and then they do their own job
            // (on the Tokens page `l` turns the window instead, unless a session is open)
            KeyCode::Char('l') if app.shows_tokens() && app.tokv.open.is_none() => false,
            KeyCode::Char('[' | ']' | 'R' | 'l' | '!') => {
                close(app, true);
                false
            }
            _ => false,
        };
    }
    if code != KeyCode::Char('v') || app.garden.extras.still {
        return false;
    }
    let here = app.garden_visible() && app.view != WORKS;
    let rows = if here { app.garden_rows } else { app.garden_rows_for(app.term.1.saturating_sub(2), app.run_need.1 + 2) as i32 };
    if !fits(app, rows) {
        app.flash("the window is too short for the week");
        return true;
    }
    // the week is live data
    rewind::go_live(app);
    if !here {
        app.switch(2);
    }
    // (from another view the canvas is stale: the views' own slide covers the change)
    open(app, false, here, false);
    true
}

/// Another view is coming up: a view without a garden closes the scene, with no fade.
pub fn leaving(app: &mut App, to: usize) {
    if app.garden.extras.week.on && !matches!(to, 1 | 2 | BOTH) {
        close(app, false);
    }
}

/// Draw the scene instead of the garden. False: the garden draws.
pub fn strip(app: &mut App, hd: bool) -> bool {
    if app.rw.on {
        // a replay began by itself (`replay_auto`): the past is never covered
        close(app, false);
        return false;
    }
    rewind::drop_caption(app);
    let look = if hd { Look::Hd } else { Look::of(app.cv.pxc) };
    let geo = Geo::new(app.cv.w / app.cv.pxc.max(1), app.cv.h / app.cv.pyr.max(1), look);
    let flat = app.garden.flat;
    let t = app.t;
    let wk = &app.garden.extras.week;
    let same = wk.key.as_ref().is_some_and(|k| k.geo == geo && k.flat == flat);
    if wk.settled && same && !wk.stale {
        return true;
    }
    if app.calm {
        let wk = &mut app.garden.extras.week;
        (wk.grow_t0, wk.text_t0) = (LONG_AGO, LONG_AGO);
    }
    let wk = &app.garden.extras.week;
    let key = Key::new(&wk.facts, geo, flat);
    if wk.key.as_ref() != Some(&key) {
        // new data in a finished picture: crossfade (while it grows, a px more is just growth)
        if same && t - wk.grow_t0 >= key.grown_at() {
            hold(app);
        }
        let wk = &mut app.garden.extras.week;
        wk.settled = false;
        wk.bake(key);
    }
    let wk = &mut app.garden.extras.week;
    let cv = &mut app.cv;
    let alpha = ((t - wk.text_t0) / FADE).clamp(0.0, 1.0) as f32;
    if !wk.settled {
        let el = t - wk.grow_t0;
        let grown = wk.key.as_ref().is_some_and(|k| el >= k.grown_at());
        if grown {
            if wk.full.is_empty() {
                wk.finish();
            }
            cv.px.copy_from_slice(&wk.full);
        } else if let Some(k) = &wk.key {
            cv.px.copy_from_slice(&wk.bg);
            let mut b = Brush::new(cv, flat);
            plants(&mut b, k, &wk.dabs, el);
            #[cfg(test)]
            {
                wk.painted += b.n;
            }
        }
        // (a crossfade mixes into the canvas, so the picture may rest only once it is over)
        wk.settled = grown && alpha >= 1.0 && t - wk.held_t >= HOLD;
    }
    words(cv, &wk.facts, &geo, alpha);
    wk.stale = false;
    true
}

/// The label row under the strip while the scene is open.
pub fn hint_row(p: &mut Pen, y: u16, app: &App) {
    let w = p.area.width;
    let cpu = format!("cpu {:.0}%", app.cpu_s * 100.0);
    let with_cpu = w >= 60;
    let x = p.put(1, y, "the week", BODY);
    // (only what the picture shows is explained)
    let mut keys = vec!["v or esc back".to_string()];
    if let Some(k) = app.garden.extras.week.key.as_ref().filter(|_| fits(app, app.garden_rows)) {
        for (there, say) in [
            (k.len.iter().any(|l| *l >= 0), "flower: a day's tokens"),
            (k.geo.ghost.is_some() && k.prev.iter().any(|l| *l >= BARE), "pale: a week before"),
            (k.best < 7, "ribbon: the biggest day"),
        ] {
            if there {
                keys.push(say.into());
            }
        }
    }
    let room = (w as usize).saturating_sub(x as usize + 3 + 1 + if with_cpu { 10 } else { 0 });
    let s = fitting(&keys, room);
    if !s.is_empty() {
        p.put(x, y, &format!(" · {s}"), FAINT);
    }
    if with_cpu {
        p.right(w - 1, y, &cpu, cpu_col(app.cpu_s));
    }
}
