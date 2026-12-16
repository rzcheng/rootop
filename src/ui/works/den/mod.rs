//! An agent's own page: zoom in on one (`⏎`, or a second click on it) and the window becomes its
//! den, with everything that is going on with it, in the order you need it:
//!
//! 1. **does it need you**, and what exactly does it ask;
//! 2. **what it is on now**, and whether that gets anywhere;
//! 3. **what it did**: its time, and every step (`j` `k` or the wheel go through them);
//! 4. **what is left** of its context and its plan, and what it costs;
//! 5. **what it runs on this Mac**, its files, its helpers; 6. the others on its project.
//!
//! Where a provider's log doesn't say, the page says "not reported".
//!
//! This file has the page's state, its keys and the way in and out. [`data`] works out what there
//! is to say, [`demo`] makes it up for `--demo`. How it all looks is in [`look`], which the rest
//! knows only by a few functions, so that another look can take its place.

pub mod data;
pub mod demo;
mod look;

use super::{Inputs, Key, View, board};
use crate::tokens::story::Story;
use crate::tokens::{AgentState, SessTok};
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, mix};
use crate::ui::views::Pen;
use board::Board;
use data::{Facts, Mood, Pose, Proc, Row};
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

/// The way in, and out.
const ZOOM: f64 = 0.4;
/// From one agent to the next.
const SLIDE: f64 = 0.35;
/// The words come in this fast after a move.
const WORDS: f64 = 0.18;
/// What the Works fade to round the room while the window goes into it.
const DARK: Rgb = [18.0, 14.0, 34.0];

/// What the page shows, whatever it looks like.
pub struct Show<'a> {
    pub f: &'a Facts<'a>,
    pub mood: Mood,
    pub pose: Pose,
    /// the journal, newest first, and the picked line of it (None: it follows the newest)
    pub rows: &'a [Row],
    pub cur: Option<usize>,
    /// its place among everyone here (from 1), how many, and how many of them need you
    pub nth: (usize, usize, usize),
    /// its resume command was copied a moment ago
    pub copied: bool,
}

/// When it is.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    /// the frame clock (seconds), and how long it has been in its pose
    pub t: f64,
    pub since: f64,
    /// the local hour
    pub hour: f64,
    pub calm: bool,
}

/// What a click on the page hits.
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Back,
    Prev,
    Next,
    /// the next one who needs you
    Need,
    /// another agent's page
    Go(String),
    /// a line of the journal
    Line(usize),
}

/// The page between frames.
pub struct Den {
    /// whose page is open, or still closing
    id: Option<String>,
    open: bool,
    /// the zoom: from, to, since (0 the Works, 1 the den)
    zoom: (f32, f32, f64),
    /// where the zoom starts: the agent's room in the Works, in standard px of the window
    from: Option<(f32, f32, f32, f32)>,
    /// the Works' picture the zoom goes through, and the den's as it last was
    back: Canvas,
    last: Canvas,
    /// the page before this one, which way it leaves, and since when
    prev: Option<(Canvas, f32, f64)>,
    /// the picked line of the journal, and how many lines there are
    cur: Option<usize>,
    lines: usize,
    /// what it is seen doing, and since when (for the figure's loops)
    pose: Option<(Pose, f64)>,
    look: look::Look,
    hits: Vec<(Rect, Hit)>,
    /// what it runs on this Mac (set by the view before each frame)
    pub procs: Vec<Proc>,
    /// when the words come in
    words: f64,
    /// the window's row the view begins at
    pub(super) top: u16,
}

impl Default for Den {
    fn default() -> Self {
        Den {
            id: None,
            open: false,
            zoom: (0.0, 0.0, 0.0),
            from: None,
            back: Canvas::new(1, 1),
            last: Canvas::new(1, 1),
            prev: None,
            cur: None,
            lines: 0,
            pose: None,
            look: Default::default(),
            hits: vec![],
            procs: vec![],
            words: 0.0,
            top: 0,
        }
    }
}

impl Den {
    /// Whose page is open. (Nothing of the Works needs drawing then.)
    pub fn whose(&self) -> Option<&str> {
        self.id.as_deref().filter(|_| self.open)
    }

    /// How far in the zoom is at `t`: 0 the Works, 1 the den.
    fn u(&self, t: f64) -> f32 {
        let (a, b, t0) = self.zoom;
        let u = ((t - t0) / (ZOOM * (b - a).abs().max(0.01) as f64)).clamp(0.0, 1.0) as f32;
        a + (b - a) * u
    }

    /// It moves fast just now (the zoom, a turn to the next page, a change of light): frames at
    /// the full rate.
    pub fn rushes(&self, t: f64) -> bool {
        self.id.is_some()
            && (self.u(t) != self.zoom.1 || self.prev.as_ref().is_some_and(|p| t - p.2 < SLIDE) || t - self.words < WORDS + 0.05 || self.look.fading())
    }

    /// Close the page of one that left the board (idle for an hour, or its log gone), before the
    /// frame that would have nobody to show.
    pub fn mind(&mut self, here: &[SessTok], now: f64) {
        let gone = |id: &str| !here.iter().any(|s| s.id == id && (s.state != AgentState::Idle || now - s.last_ts < board::PRESENT_S));
        if self.whose().is_some_and(gone) {
            self.shut();
        }
    }

    fn shut(&mut self) {
        (self.id, self.open, self.prev) = (None, false, None);
        self.zoom = (0.0, 0.0, 0.0);
        self.hits.clear();
    }

    /// An open page at rest, whatever moved. (A picture of one moment shows it so.)
    pub fn settle(&mut self) {
        if self.open {
            self.prev = None;
            self.zoom = (1.0, 1.0, 0.0);
            self.words = f64::NEG_INFINITY;
        }
    }

    fn look_at(&mut self, id: String) {
        self.id = Some(id);
        self.cur = None;
        self.lines = 0;
        self.pose = None;
    }
}

// ------------------------------------------------------------------ the keys

pub const HINTS: &str = "esc back · ←→ next agent · n who needs you · y copy resume · j k its steps · t tokens";

/// Open an agent's page.
pub fn enter(v: &mut View, id: String) {
    let t = v.t;
    // (on its way out already: it turns round where it is)
    let u = if v.den.id.as_ref() == Some(&id) { v.den.u(t) } else { 0.0 };
    if u == 0.0 {
        v.den.look_at(id.clone());
        keep_works(v);
    }
    v.den.open = true;
    v.den.prev = None;
    v.den.zoom = (u, 1.0, t);
    v.den.words = t + ZOOM * (1.0 - u as f64);
    v.den.from = room_of(v, &id, t);
    v.sel = Some(id);
}

fn leave(v: &mut View) -> Key {
    let (t, u) = (v.t, v.den.u(v.t));
    // (on its way in still: [`through`] has kept it)
    if u >= 1.0 && v.art_at.is_some() {
        copy_to(&mut v.den.last, &v.art);
    }
    v.den.zoom = (u, 0.0, t);
    v.den.open = false;
    v.den.prev = None;
    Key::Done
}

/// Where it is in the Works: its room, or else the place round where it stands.
fn room_of(v: &View, id: &str, t: f64) -> Option<(f32, f32, f32, f32)> {
    // (the picture starts a row below the view: the top line)
    const TOP: f32 = 4.0;
    if let Some((x0, y0, x1, y1)) = v.live.inside(id, t) {
        return Some((x0 as f32, y0 as f32 + TOP, x1 as f32, y1 as f32 + TOP));
    }
    v.live.body(id, t).map(|(x, y, hw, tall)| (x - 3.0 * hw, y - 2.0 * tall + TOP, x + 3.0 * hw, y + 0.5 * tall + TOP))
}

/// Turn to another agent's page; `way`: 1 it comes from the right, -1 from the left.
fn turn(v: &mut View, id: String, way: f32) -> Key {
    if v.den.id.as_ref() != Some(&id) {
        let t = v.t;
        v.den.prev = v.art_at.map(|_| {
            let mut was = Canvas::new(v.art.w, v.art.h);
            was.px.copy_from_slice(&v.art.px);
            (was, way, t)
        });
        v.den.words = t + SLIDE;
        v.sel = Some(id.clone());
        v.den.look_at(id);
    }
    Key::Done
}

/// The one before or after it, in the order of the list.
fn step(v: &mut View, d: i32) -> Key {
    let n = v.cabinet.len() as i32;
    if n < 2 {
        return Key::Flash("no one else is here".into());
    }
    let at = v.cabinet.iter().position(|c| Some(c) == v.den.id.as_ref()).map_or(0, |i| i as i32);
    let id = v.cabinet[(at + d).rem_euclid(n) as usize].clone();
    turn(v, id, d as f32)
}

/// The next who needs you, the longest wait first; with nobody else waiting, simply the next.
fn need(v: &mut View) -> Key {
    let at = v.tickets.iter().position(|c| Some(c) == v.den.id.as_ref());
    let next = if v.tickets.is_empty() { None } else { v.tickets.get(at.map_or(0, |i| (i + 1) % v.tickets.len())).cloned() };
    match next {
        Some(id) if v.den.id.as_ref() != Some(&id) => turn(v, id, 1.0),
        _ => step(v, 1),
    }
}

/// Through the journal, `d` lines back in time (before the first: it follows the newest again).
pub fn scroll(v: &mut View, d: i32) -> Key {
    let n = v.den.lines as i32;
    let at = v.den.cur.map_or(-1, |c| c as i32).saturating_add(d);
    v.den.cur = (at >= 0 && n > 0).then(|| at.min(n - 1) as usize);
    Key::Done
}

pub fn key(v: &mut View, code: KeyCode) -> Key {
    match code {
        KeyCode::Esc | KeyCode::Enter | KeyCode::Backspace => leave(v),
        KeyCode::Right | KeyCode::Tab => step(v, 1),
        KeyCode::Left | KeyCode::BackTab => step(v, -1),
        KeyCode::Char('n') => need(v),
        KeyCode::Char('y') => super::copy(v),
        KeyCode::Char('t') => v.den.id.clone().map_or(Key::Done, Key::Details),
        KeyCode::Down | KeyCode::Char('j') => scroll(v, 1),
        KeyCode::Up | KeyCode::Char('k') => scroll(v, -1),
        KeyCode::PageDown => scroll(v, 10),
        KeyCode::PageUp => scroll(v, -10),
        KeyCode::Home => scroll(v, i32::MIN / 2),
        KeyCode::End => scroll(v, i32::MAX / 2),
        KeyCode::Char(c @ '1'..='9') => match v.tickets.get(c as usize - '1' as usize).cloned() {
            Some(id) => turn(v, id, 1.0),
            None => Key::Flash(if v.tickets.is_empty() { "no one waits".into() } else { format!("no ticket {c}") }),
        },
        // (the Works' own keys do nothing in here)
        KeyCode::Char('f' | 'i' | 'o' | 's' | 'w' | 'h' | 'c' | 'C' | 'b' | 'e' | 'd' | '?' | '/' | ',' | '<' | '.' | '>' | ' ') => Key::Done,
        _ => Key::Pass,
    }
}

/// A click at an absolute cell. True when something was there.
pub fn click(v: &mut View, col: u16, row: u16) -> bool {
    let hit = v.den.hits.iter().find(|(r, _)| col >= r.x && col < r.x + r.width && row >= r.y && row < r.y + r.height).map(|h| h.1.clone());
    let Some(hit) = hit else { return false };
    let _ = match hit {
        Hit::Back => leave(v),
        Hit::Prev => step(v, -1),
        Hit::Next => step(v, 1),
        Hit::Need => need(v),
        Hit::Go(id) => turn(v, id, 1.0),
        Hit::Line(i) => {
            v.den.cur = (v.den.cur != Some(i)).then_some(i);
            Key::Done
        }
    };
    true
}

// ------------------------------------------------------------------ a frame

/// One frame of the open page. False: whoever it was is gone, and the Works come back.
pub fn draw(p: &mut Pen, inp: &Inputs, v: &mut View, b: &Board) -> bool {
    let Some(i) = v.den.id.as_ref().and_then(|id| b.find(id)) else {
        v.den.shut();
        return false;
    };
    let (a, now, t) = (&b.agents[i], inp.feed.now, inp.t);
    let (w, h) = (p.area.width, p.area.height);
    // what the keys go by
    v.tickets = b.tickets.iter().map(|&i| b.agents[i].id.clone()).collect();
    v.cabinet = board::listed(b, None).into_iter().map(|(i, _)| b.agents[i].id.clone()).collect();
    v.who = b.agents.iter().map(|a| (a.id.clone(), (a.provider.clone(), a.project.clone()))).collect();
    v.sel = v.den.id.clone();
    (v.t, v.den.top) = (t, p.area.y);
    v.hits.clear();
    v.chips.clear();
    // what there is to show
    let s = inp.feed.sessions.iter().find(|s| s.id == a.id);
    let story: Option<&Story> = s.and_then(|s| s.peek.as_ref()).and_then(|p| p.story.as_deref()).filter(|s| !s.beats.is_empty());
    let procs = std::mem::take(&mut v.den.procs);
    let f = Facts::of(b, i, inp.feed.page, story, &procs, s.map_or(0.0, |s| s.rate), now, inp.show_cost);
    let rows = f.story.map_or(vec![], data::journal);
    v.den.follow(rows.len());
    let pose = data::pose(a);
    let since = match v.den.pose {
        Some((was, t0)) if was == pose => t0,
        _ => {
            v.den.pose = Some((pose, t));
            t
        }
    };
    let show = Show {
        f: &f,
        mood: data::mood(pose),
        pose,
        rows: &rows,
        cur: v.den.cur,
        nth: (v.cabinet.iter().position(|c| c == &a.id).map_or(1, |i| i + 1), b.agents.len(), b.top.need),
        copied: v.copied.as_ref().is_some_and(|(id, at)| id == &a.id && t - at < super::COPIED),
    };
    let clock = Clock { t, since: t - since, hour: inp.hour, calm: inp.calm };
    let pic = inp.graphics && look::fits(w, h);
    if inp.calm || !pic {
        v.den.settle();
    }
    if pic {
        let k = if inp.hd { 2 } else { 1 };
        (v.art.pxc, v.art.pyr) = (2 * k, 4 * k);
        v.art.resize(w as i32 * 2 * k, h as i32 * 4 * k);
        v.art_at = Some(p.area);
        v.den.look.paint(&mut v.art, &show, (w, h), &clock);
        through(&mut v.den, &mut v.art, t);
        bare(p);
    } else {
        v.art_at = None;
        look::ground(p, &show);
    }
    let words = mix01((t - v.den.words) / WORDS);
    v.den.hits = if words > 0.0 { look::words(p, &show, pic, words) } else { vec![] };
    let (x0, y0) = (p.area.x, p.area.y);
    for (r, _) in &mut v.den.hits {
        (r.x, r.y) = (r.x + x0, r.y + y0);
    }
    v.moves = pic && !inp.calm;
    v.den.procs = procs;
    true
}

impl Den {
    /// The journal has `n` lines now: the picked one stays on its step when new ones come.
    fn follow(&mut self, n: usize) {
        if self.lines > 0 && n > self.lines {
            self.cur = self.cur.map(|c| c + n - self.lines);
        }
        self.lines = n;
        self.cur = self.cur.filter(|_| n > 0).map(|c| c.min(n - 1));
    }
}

/// Cells with nothing in them: the picture shows.
fn bare(p: &mut Pen) {
    let line = " ".repeat(p.area.width as usize);
    for y in 0..p.area.height {
        p.over(0, y, &line, super::draw::TXT, false);
    }
}

fn mix01(u: f64) -> f32 {
    let u = u.clamp(0.0, 1.0) as f32;
    u * u * (3.0 - 2.0 * u)
}

// ------------------------------------------------------------------ the way through

/// The Works as they are on the screen, for the zoom to go through.
fn keep_works(v: &mut View) {
    let Some(at) = v.art_at else {
        v.den.back = Canvas::new(1, 1);
        return;
    };
    // (their picture starts a row below the view)
    let top = at.y.saturating_sub(v.den.top) as i32 * v.art.pyr;
    let (w, h) = (v.art.w, v.art.h + top);
    let b = &mut v.den.back;
    b.resize(w, h);
    let on = (top * w) as usize;
    b.px[..on].fill(super::draw::TOPBAND);
    b.px[on..].copy_from_slice(&v.art.px);
}

fn copy_to(to: &mut Canvas, from: &Canvas) {
    to.resize(from.w, from.h);
    to.px.copy_from_slice(&from.px);
}

/// The turn from page to page and the zoom into the den, over its finished picture.
fn through(d: &mut Den, art: &mut Canvas, t: f64) {
    if let Some((was, way, t0)) = &d.prev {
        let u = mix01((t - t0) / SLIDE);
        if u >= 1.0 || was.px.len() != art.px.len() {
            d.prev = None;
        } else {
            slide(art, was, *way, u);
        }
    }
    let u = d.u(t);
    if u < 1.0 {
        copy_to(&mut d.last, art);
        zoom(art, &d.back, &d.last, d.from, u);
    }
}

/// `art` pushes `was` out of the window: `u` of its width is in.
fn slide(art: &mut Canvas, was: &Canvas, way: f32, u: f32) {
    let w = art.w as usize;
    let off = (((1.0 - u) * w as f32) as usize).min(w);
    for y in 0..art.h as usize {
        let row = &mut art.px[y * w..(y + 1) * w];
        let old = &was.px[y * w..(y + 1) * w];
        if way > 0.0 {
            row.copy_within(..w - off, off);
            row[..off].copy_from_slice(&old[w - off..]);
        } else {
            row.copy_within(off.., 0);
            row[w - off..].copy_from_slice(&old[..off]);
        }
    }
}

/// Between the Works (`back`, u 0) and the `den` (u 1): the window goes to the agent's room while
/// that turns into its den.
fn zoom(art: &mut Canvas, back: &Canvas, den: &Canvas, from: Option<(f32, f32, f32, f32)>, u: f32) {
    if [back, den].iter().any(|c| (c.w, c.h) != (art.w, art.h)) {
        return;
    }
    let (w, h, k) = (art.w as f32, art.h as f32, art.pxc as f32 / 2.0);
    let u = mix01(u as f64);
    let (x0, y0, x1, y1) = from.map_or((w * 0.4, h * 0.4, w * 0.6, h * 0.6), |(a, b, c, d)| (a * k, b * k, c * k, d * k));
    // what the window shows of the Works at the end: about the room, in the window's shape
    let rw = (x1 - x0).max((y1 - y0) * w / h).clamp(w * 0.08, w * 0.6);
    let rh = rw * h / w;
    let (rx, ry) = (((x0 + x1 - rw) / 2.0).clamp(0.0, w - rw), ((y0 + y1 - rh) / 2.0).clamp(0.0, h - rh));
    // (the same share of its size each moment, so that it goes in evenly)
    let s = (rw / w).powf(u);
    let g = (1.0 - s) / (1.0 - rw / w);
    let a = mix01((u as f64 - 0.15) / 0.6);
    // where each column of the window is in the Works, and in the den
    let cols: Vec<(usize, Option<usize>)> = (0..art.w)
        .map(|x| {
            let wx = rx * g + (x as f32 + 0.5) * s;
            let dx = (wx - rx) / rw;
            ((wx as usize).min(art.w as usize - 1), (0.0..1.0).contains(&dx).then(|| ((dx * w) as usize).min(art.w as usize - 1)))
        })
        .collect();
    let n = art.w as usize;
    for y in 0..art.h as usize {
        let wy = ry * g + (y as f32 + 0.5) * s;
        let dy = (wy - ry) / rh;
        let old = &back.px[(wy as usize).min(art.h as usize - 1) * n..][..n];
        let new = (0.0..1.0).contains(&dy).then(|| &den.px[((dy * h) as usize).min(art.h as usize - 1) * n..][..n]);
        for (c, &(wx, dx)) in art.px[y * n..(y + 1) * n].iter_mut().zip(&cols) {
            *c = match (new, dx) {
                (Some(new), Some(dx)) => mix(old[wx], new[dx], a),
                _ => mix(old[wx], DARK, 0.5 * u),
            };
        }
    }
}

/// After a frame of the Works while the page still closes: its den over them, on its way back into
/// the room it belongs to. True while it is.
pub fn closing(p: &mut Pen, inp: &Inputs, v: &mut View) -> bool {
    v.den.top = p.area.y;
    let Some(id) = v.den.id.clone().filter(|_| !v.den.open) else { return false };
    let u = v.den.u(inp.t);
    let k = if inp.hd { 2 } else { 1 };
    let size = (p.area.width as i32 * 2 * k, p.area.height as i32 * 4 * k);
    if u <= 0.0 || inp.calm || v.art_at.is_none() || (v.den.last.w, v.den.last.h) != size {
        v.den.shut();
        return false;
    }
    v.den.from = room_of(v, &id, inp.t).or(v.den.from);
    keep_works(v);
    v.art.resize(size.0, size.1);
    v.art_at = Some(p.area);
    zoom(&mut v.art, &v.den.back, &v.den.last, v.den.from, u);
    bare(p);
    v.moves = true;
    true
}

// ------------------------------------------------------------------ what it runs

/// What the machine runs for session `id`, the busiest first: the processes that carry its mark
/// (see docs/agent-attribution.md), with how far each one's run is.
pub fn procs_of(app: &crate::ui::App, id: &str) -> Vec<Proc> {
    let short: String = id.chars().take(6).collect();
    let mut v = vec![];
    for q in &app.m.snap.projects {
        let runs = app.m.runs_for(&q.name).map_or(&[][..], |g| &g.runs[..]);
        for r in q.procs.iter().filter(|r| r.agent.as_deref() == Some(short.as_str())) {
            let run = runs.iter().find(|x| x.pid == Some(r.pid) && x.total > 0.0).map(|x| (x.label.clone(), x.frac() as f32));
            v.push(Proc { name: r.name.clone(), what: r.detail.clone(), cpu: r.cpu, mem: r.mem, up: r.up_secs, run });
        }
    }
    v.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(a.name.cmp(&b.name)));
    v
}

#[cfg(test)]
mod tests;
