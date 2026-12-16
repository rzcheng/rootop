//! How an agent's page looks: where everything is, its picture, its words. The page itself
//! ([`super`]) uses only what is `pub` in this file, so that another look can take its place:
//! [`fits`], [`Look`] (the picture), [`ground`] (no picture) and [`words()`].
//!
//! This look is the agent's den: the character, large, at its desk; over it the session's time as a
//! tapestry ([`tape`]); at the right the boards with what it says, what it did and its list; along
//! the front a cabinet of niches. Each species has a room of its own ([`room`]), in the light of
//! its state.
//!
//! The still room is painted once for a layout, a species and a mood; what changes with the data is
//! laid over a copy of it when the data changes; each frame adds only what moves.

mod folk;
mod paint;
mod room;
mod tape;
mod words;

use super::data::{self, Mood, Pose};
use super::{Clock, Hit, Show};
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::lab::Kind;
use crate::ui::views::Pen;
use crate::ui::works::hues;
use paint::*;
use ratatui::layout::Rect;

/// The light goes from one state's to the next this slowly, the figure from one thing to the next
/// this fast.
const DUSK: f64 = 0.6;
const TURN: f64 = 0.28;

/// The picture needs this many cells; in less the page is words on plain grounds.
const MIN: (u16, u16) = (118, 34);

/// There is room for the picture.
pub fn fits(w: u16, h: u16) -> bool {
    w >= MIN.0 && h >= MIN.1
}

// ------------------------------------------------------------------ where everything is

/// A niche of the cabinet along the front.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cub {
    /// context, limits, cost
    Room,
    Files,
    Machines,
    Helpers,
    Near,
    /// helpers and neighbours in one
    With,
}

/// Where everything is, in cells: the window's size decides it, and how much the niches hold.
#[derive(Clone, Debug, PartialEq)]
struct Geo {
    w: u16,
    h: u16,
    head: Rect,
    tape: Rect,
    scene: Rect,
    now: Rect,
    log: Rect,
    todo: Option<Rect>,
    base: Rect,
    cubs: Vec<(Cub, Rect)>,
}

/// A page and where its parts go.
struct Sheet<'a> {
    show: &'a Show<'a>,
    g: &'a Geo,
}

impl<'a> std::ops::Deref for Sheet<'a> {
    type Target = Show<'a>;
    fn deref(&self) -> &Show<'a> {
        self.show
    }
}

fn rect(x: u16, y: u16, width: u16, height: u16) -> Rect {
    Rect { x, y, width, height }
}

/// The heights of the cabinet's lines of niches: one, or two where the window is narrow and tall.
type Lines = [u16; 2];

/// The most a window has for them.
fn most(w: u16, h: u16) -> Lines {
    match h {
        58.. if w < 150 => [9, 9],
        62.. => [13, 0],
        54.. => [12, 0],
        47.. => [10, 0],
        _ => [8, 0],
    }
}

/// As tall as what is in them needs, and no taller: the rest of the rows goes to the room and the
/// journal. In steps of two, so that one more file or process seldom moves the page.
fn lines(w: u16, h: u16, f: &data::Facts) -> Lines {
    let most = most(w, h);
    let mut need: Lines = [8, 5];
    let g = geo(w, h, most);
    for (c, r) in &g.cubs {
        let i = (r.y > g.base.y) as usize;
        need[i] = need[i].max(words::need(*c, r.width, f));
    }
    [need[0].next_multiple_of(2).min(most[0]), (need[1] | 1).min(most[1])]
}

fn geo(w: u16, h: u16, [first, second]: Lines) -> Geo {
    let head = if h < 44 { 2 } else { 3 };
    let tape = rect(3, head + 1, w - 6, 6);
    let top = tape.y + 7 + (h >= 44) as u16;
    // the cabinet
    let two = second > 0;
    let foot = (h >= 50) as u16;
    let base_h = if two { first + 1 + second } else { first } + foot;
    let base = rect(0, h - base_h, w, base_h);
    let mut cubs = vec![];
    let mut line = |y: u16, each: u16, list: &[(Cub, f32)]| {
        let sum: f32 = list.iter().map(|c| c.1).sum();
        let wide = (w - 4 - 2 * (list.len() as u16 - 1)) as f32;
        let mut x = 2.0f32;
        for (c, s) in list {
            let n = wide * s / sum;
            let (a, b) = (x.round(), (x + n).round());
            cubs.push((*c, rect(a as u16, y, (b - a) as u16, each)));
            x += n + 2.0;
        }
    };
    if two {
        line(base.y, first, &[(Cub::Room, 1.1), (Cub::Files, 0.85), (Cub::Machines, 1.0)]);
        line(base.y + first + 1, second, &[(Cub::Helpers, 1.0), (Cub::Near, 1.0)]);
    } else if w >= 150 {
        line(base.y, first, &[(Cub::Room, 1.25), (Cub::Files, 0.95), (Cub::Machines, 1.2), (Cub::Helpers, 1.0), (Cub::Near, 1.15)]);
    } else {
        line(base.y, first, &[(Cub::Room, 1.15), (Cub::Files, 0.9), (Cub::Machines, 1.05), (Cub::With, 1.05)]);
    }
    let bot = base.y - 1;
    let scene_w = ((w as f32 * 0.44).round() as u16).clamp(50, 106);
    let scene = rect(0, top, scene_w, base.y - top);
    let (x, wide) = (scene_w + 2, w - scene_w - 5);
    let now_h = match bot - top {
        ..20 => 7,
        20..25 => 8,
        25..29 => 9,
        29..36 => 10,
        _ => 12,
    };
    let y = top + now_h + 1;
    let mut log = rect(x, y, wide, bot - y);
    let mut todo = None;
    if wide >= 92 {
        let n = (wide * 32 / 100).clamp(30, 44);
        log.width -= n + 2;
        todo = Some(rect(x + wide - n, y, n, log.height));
    } else if log.height >= 32 {
        todo = Some(rect(x, y, wide, 8));
        log = rect(x, y + 9, wide, log.height - 9);
    }
    Geo { w, h, head: rect(0, 0, w, head), tape, scene, now: rect(x, top, wide, now_h), log, todo, base, cubs }
}

/// The page without its picture: the same parts as plain blocks, what needs you first; parts that
/// don't fit go, from the last.
fn geo_text(w: u16, h: u16) -> Geo {
    let none = rect(0, 0, 0, 0);
    let head = rect(0, 0, w, 2.min(h));
    let airy = (h >= 20) as u16;
    let mut y = head.height + airy;
    let left = |y: u16| h.saturating_sub(y);
    let now = rect(0, y, w, (h / 4).clamp(4, 10).min(left(y)));
    y += now.height + airy;
    let tape = if h >= 34 && w >= 70 { rect(1, y, w - 2, 6) } else { none };
    y += tape.height + (tape.height > 0) as u16;
    let mut g = Geo { w, h, head, tape, scene: none, now, log: none, todo: None, base: none, cubs: vec![] };
    if w >= 100 && left(y) >= 10 {
        // the journal at the left, the rest beside it
        let side = (w * 2 / 5).max(40);
        g.log = rect(0, y, w - side - 1, left(y));
        let mut y = y;
        for (c, n) in [(Cub::Room, 7), (Cub::Files, 6), (Cub::Machines, 5), (Cub::Helpers, 4), (Cub::Near, 6)] {
            let n = n.min(left(y));
            if n >= 3 {
                g.cubs.push((c, rect(w - side, y, side, n)));
                y += n + 1;
            }
        }
    } else {
        let low = if left(y) >= 24 && w >= 60 { 14 } else { 0 };
        g.log = rect(0, y, w, left(y) - low);
        if low > 0 {
            let y = y + g.log.height + 1;
            let half = w / 2;
            g.cubs = vec![
                (Cub::Room, rect(0, y, half - 1, 7)),
                (Cub::Files, rect(half, y, w - half, 7)),
                (Cub::Machines, rect(0, y + 8, half - 1, 5)),
                (Cub::Near, rect(half, y + 8, w - half, 5)),
            ];
        }
    }
    g
}

// ------------------------------------------------------------------ the words

/// The page's words: over its picture (`pic`), or on the plain grounds; `a`: how far they are in
/// (0..1). Returns what a click hits (cells of the view).
pub fn words(p: &mut Pen, show: &Show, pic: bool, a: f32) -> Vec<(Rect, Hit)> {
    let (w, h) = (p.area.width, p.area.height);
    let g = if pic { geo(w, h, lines(w, h, show.f)) } else { geo_text(w, h) };
    words::all(&mut words::Ink { p, flat: !pic, on: room::SLATE, a }, &Sheet { show, g: &g })
}

/// The plain grounds of the page of words.
pub fn ground(p: &mut Pen, show: &Show) {
    let g = geo_text(p.area.width, p.area.height);
    let mut fill = |r: Rect, c: Rgb| {
        for y in r.y..r.y + r.height {
            p.put_bg(r.x, y, &" ".repeat(r.width as usize), words::TXT, c, false);
        }
    };
    fill(rect(0, 0, g.w, g.h), room::NICHE);
    fill(g.head, room::BEAM);
    fill(g.tape, mix(hues::pair(show.f.a.hue).0, DEEP, 0.75));
    fill(g.now, if show.mood == Mood::Warm { room::PAPER } else { room::SLATE });
    fill(g.log, room::SLATE);
}

// ------------------------------------------------------------------ the picture

/// What the still room is painted for: the size, the niches' heights, the density, the species, the
/// project's colour, the light, the daylight (in steps of ten minutes) and whose it is.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Still {
    size: (u16, u16),
    lines: Lines,
    k: i32,
    kind: Kind,
    hue: u8,
    mood: Mood,
    hour: i32,
    seed: u32,
}

/// The picture between frames.
pub struct Look {
    still: Option<(Still, room::Still)>,
    /// the room with what changes with the data
    base: Canvas,
    sig: u64,
    /// the light it comes from, and since when
    dusk: Option<(Canvas, f64)>,
    folk: folk::Folk,
    /// what the figure does; what it did before, how long it had, and when it changed
    pose: Option<Pose>,
    was: Option<(Pose, f64, f64)>,
    since: f64,
}

impl Default for Look {
    fn default() -> Self {
        Look { still: None, base: Canvas::new(1, 1), sig: 0, dusk: None, folk: Default::default(), pose: None, was: None, since: 0.0 }
    }
}

/// A number that changes when one of `parts` does.
fn sign(parts: impl IntoIterator<Item = u64>) -> u64 {
    parts.into_iter().fold(0xcbf2_9ce4_8422_2325, |h, p| (h ^ p).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(17))
}

impl Look {
    /// The light or the figure is on its way from one thing to the next.
    pub fn fading(&self) -> bool {
        self.dusk.is_some() || self.was.is_some()
    }

    /// The page's picture at this moment, over all of `art` (a page of `size` cells).
    pub fn paint(&mut self, art: &mut Canvas, show: &Show, size: (u16, u16), c: &Clock) {
        let lines = lines(size.0, size.1, show.f);
        let g = geo(size.0, size.1, lines);
        let s = &Sheet { show, g: &g };
        let (k, a) = (art.pxc / 2, show.f.a);
        let seed = a.id.bytes().fold(17u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 997;
        let key = Still { size, lines, k, kind: crate::ui::lab::kind_of(&a.provider), hue: a.hue, mood: show.mood, hour: (c.hour * 6.0) as i32, seed };
        self.lay_still(key, s, c);
        let span = show.f.story.map(|st| data::span(st, show.f.now));
        let scale = span.map(|sp| tape::Scale::of(g.tape, sp));
        self.lay_base(key, s, scale.as_ref(), (art.w, art.h));
        art.px.copy_from_slice(&self.base.px);
        self.dusk_over(art, c.t);
        // what moves
        let pl = room::place(&g);
        let Some((_, still)) = &self.still else { return };
        room::sky(art, k, &still.glass, &pl, c, if show.mood == Mood::Cold { 0.8 } else { 1.0 });
        self.alive(art, s, &pl, key, c);
        let mut p = Pt { cv: art, k };
        words::wheels(&mut p, s, c.t, c.calm);
        // the needle: where the picked line is in time, else now
        if let Some(q) = scale {
            let at = show.cur.and_then(|c| show.rows.get(c)).map_or(show.f.now, |r| r.at);
            tape::needle(&mut p, g.tape, q.x(at), if show.cur.is_some() { hues::pair(a.hue).1 } else { hex(0xf4f1e8) });
        }
    }

    /// The still room, painted again when something of [`Still`] changed. When only the light or the
    /// niches' heights did, it goes over slowly.
    fn lay_still(&mut self, key: Still, s: &Sheet, c: &Clock) {
        if self.still.as_ref().is_some_and(|q| q.0 == key) {
            return;
        }
        let same = self.still.as_ref().is_some_and(|q| Still { mood: key.mood, hour: key.hour, lines: key.lines, ..q.0 } == key);
        if !same {
            (self.dusk, self.was, self.pose) = (None, None, None);
        } else if !c.calm && self.base.px.len() > 1 {
            self.dusk = Some((std::mem::replace(&mut self.base, Canvas::new(1, 1)), c.t));
        }
        let still = room::still(s.g, key.k, key.kind, hues::pair(key.hue), key.mood, key.hour as f64 / 6.0, key.seed as i32);
        self.still = Some((key, still));
        self.sig = 0;
    }

    /// What changes with the data, laid over the still room when it did.
    fn lay_base(&mut self, key: Still, s: &Sheet, scale: Option<&tape::Scale>, (w, h): (i32, i32)) {
        let f = s.f;
        let steps = f.story.map_or(0, |st| sign(st.beats.iter().map(|b| b.at.to_bits() ^ b.end.to_bits().rotate_left(9) ^ b.bad as u64)));
        let files = f.story.map_or(0, |st| sign(st.files.iter().map(|f| (f.added as u64) << 32 | f.gone as u64)));
        let parts = f.story.map_or(0, |st| sign(st.parts));
        let sig = sign([
            steps,
            files,
            parts,
            s.cur.map_or(0, |c| c as u64 + 1),
            f.a.ctx.map_or(0, |c| (c * 2000.0) as u64 + 1),
            // (the cloth moves on a px at a time)
            scale.map_or(0, |q| (f.now / q.per_px() * key.k as f64) as u64),
        ])
        .max(1);
        if sig == self.sig && (self.base.w, self.base.h) == (w, h) {
            return;
        }
        let Some((_, still)) = &self.still else { return };
        self.sig = sig;
        self.base.resize(w, h);
        self.base.px.copy_from_slice(&still.cv.px);
        let mut p = Pt { cv: &mut self.base, k: key.k };
        tape::weave_it(&mut p, s.g.tape, f, hues::pair(key.hue), room::theme(key.kind).wood);
        words::under(&mut p, s);
    }

    /// The light goes from one state's to the next.
    fn dusk_over(&mut self, art: &mut Canvas, t: f64) {
        let Some((was, t0)) = &self.dusk else { return };
        let u = ease(((t - t0) / DUSK) as f32);
        if u >= 1.0 || was.px.len() != art.px.len() {
            self.dusk = None;
            return;
        }
        for (c, w) in art.px.iter_mut().zip(&was.px) {
            *c = mix(*w, *c, u);
        }
    }

    /// The figure at its desk and what is round it; from one thing to the next it goes over in a
    /// moment.
    fn alive(&mut self, art: &mut Canvas, s: &Sheet, pl: &room::Place, key: Still, c: &Clock) {
        if self.pose != Some(s.pose) {
            self.was = self.pose.filter(|_| !c.calm).map(|p| (p, self.since, c.t));
            self.pose = Some(s.pose);
        }
        self.since = c.since;
        let u = self.was.map_or(1.0, |(_, _, t0)| ease(((c.t - t0) / TURN) as f32));
        if u >= 1.0 {
            self.was = None;
        }
        let Some((old, since, t0)) = self.was else {
            return self.figure(art, s, pl, key, s.pose, c);
        };
        // both, one over the other: only the rows of the scene
        let (w, k) = (art.w as usize, key.k as usize);
        let rows = s.g.scene.y as usize * 4 * k * w..(s.g.scene.y + s.g.scene.height) as usize * 4 * k * w;
        let empty = art.px[rows.clone()].to_vec();
        self.figure(art, s, pl, key, old, &Clock { since: since + c.t - t0, ..*c });
        let before = art.px[rows.clone()].to_vec();
        art.px[rows.clone()].copy_from_slice(&empty);
        self.figure(art, s, pl, key, s.pose, c);
        for (c, w) in art.px[rows].iter_mut().zip(&before) {
            *c = mix(*w, *c, u);
        }
    }

    fn figure(&mut self, art: &mut Canvas, s: &Sheet, pl: &room::Place, key: Still, pose: Pose, c: &Clock) {
        let hue = hues::pair(key.hue);
        let p = &mut Pt { cv: art, k: key.k };
        room::jar_of(p, pl, s.f.a.ctx, &s.f.story.map_or([0; 6], |s| s.parts), &data::FILL, c.t, c.calm);
        if matches!(pose, Pose::Run | Pose::Crash | Pose::Stall) {
            room::screen(p, pl, pose, c);
        }
        let at = folk::At { cx: pl.cx, back: pl.back, front: pl.front, r: pl.r, ends: (pl.desk.0, pl.x1), narrow: pl.narrow, since: c.since };
        self.folk.draw(p, &folk::Who { kind: key.kind, hue, seed: key.seed }, &at, pose, c.t, c.calm);
        if let Some((tx, tw)) = pl.table {
            let out = s.f.helpers().iter().filter(|h| h.end == 0.0).count().min(3);
            let y = pl.floor - 0.62 * pl.r;
            for i in 0..out {
                let x = tx + tw * if out == 2 { [-0.46, 0.46, 0.0][i] } else { [0.0, -0.62, 0.62][i] };
                folk::helper(p, key.kind, hue, (x, y), (0.30 * pl.r).min(tw * 0.42), c.t + i as f64 * 1.3, c.calm);
            }
        }
        if !c.calm && matches!(s.mood, Mood::Warm | Mood::Lively) {
            room::motes(p, pl, c.t, hex(0xfff0d8));
        }
    }
}

#[cfg(test)]
mod tests;
