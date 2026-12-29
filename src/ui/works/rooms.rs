//! The sessions over the Rootworks: the rooms take the whole underground and keep their places
//! whoever is here, so who is in them is shown without taking any of it:
//! - a notice board hung in the sky, a plank per session: its project's mark, its ticket number,
//!   what it is on, what it asks of you or is at, for how long, and how full its context is. Those
//!   waiting on you come first, then those in trouble, the working, the idle. It is only as tall as
//!   it needs to be, up to a cap;
//! - over each worker, what it is on, in two or three words ([`super::tags`]).
//!
//! `o`, or a click on "+N more", opens the whole list over the rooms, and closes it again.
//!
//! Anyone can be picked: the arrows go from worker to worker where they stand ([`toward`]), Tab
//! goes down the list while someone is picked, and a click picks whoever is under it.

use super::away::Note;
use super::board::{self, Agent, Board, Doing, Prob, Wait};
use super::draw::{self, Px, pad, terse};
use super::hues;
use super::wood::{self, Plank, WOOD};
use crate::ui::color::{Rgb, mix};
use crate::ui::views::Pen;
use ratatui::layout::Rect;
use std::collections::HashMap;

/// What a click on "+N more" hits (no session has this id).
pub const ALL: usize = usize::MAX;
/// A row that came to another place comes up over this long (seconds).
const ROW_EASE: f64 = 0.35;

/// What one frame needs.
pub struct Frame<'a> {
    pub b: &'a Board,
    pub now: f64,
    pub t: f64,
    pub calm: bool,
    pub sel: Option<usize>,
    pub lamps: &'a [Rgb],
    /// the Sky Garden's rows
    pub sky: u16,
    /// a small window: no list in the sky, a line that opens it
    pub snug: bool,
    /// how many are here that no room shows (a small window has fewer seats)
    pub unseen: usize,
    /// a small window: what hangs over the rooms, where no name is written
    pub over: &'a [Rect],
    /// the whole list is open
    pub open: bool,
    /// the slim list's height (rows, eased)
    pub tall: f32,
    /// the project in focus: its rows come first
    pub focus: Option<&'a str>,
    /// how brightly each one is lit: the others' rows and names step back
    pub play: &'a super::play::Play,
    /// why nobody is here (see `super::quiet`)
    pub quiet: &'a str,
}

impl Frame<'_> {
    /// How strongly someone shows: whole, or back from the project in focus.
    pub fn near(&self, a: &Agent) -> f32 {
        0.42 + 0.58 * self.play.level(&a.id)
    }
}

/// Which row of the list each session had, and since when.
pub type Rows = HashMap<String, (u16, f64)>;

/// Where a worker stands this frame: its session, its floor (the top of it), and how far along.
pub type Spot = (String, i32, f32);

/// The worker an arrow goes to from `cur`: ←→ the next one along the floor, and at its end on to
/// the next floor (so → alone visits everyone, as one reads); ↑↓ the nearest on the next floor
/// with anyone on it. None: nobody there.
pub fn toward(spots: &[Spot], cur: &str, (dx, dy): (i32, i32)) -> Option<String> {
    let &(_, f, x) = spots.iter().find(|s| s.0 == cur)?;
    if dx != 0 {
        let mut v: Vec<&Spot> = spots.iter().collect();
        v.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)).then(a.0.cmp(&b.0)));
        let i = v.iter().position(|s| s.0 == cur)? as i32 + dx;
        return v.get(usize::try_from(i).ok()?).map(|s| s.0.clone());
    }
    let floors = spots.iter().map(|s| s.1).filter(|&g| if dy > 0 { g > f } else { g < f });
    let g = if dy > 0 { floors.min() } else { floors.max() }?;
    spots.iter().filter(|s| s.1 == g).min_by(|a, b| (a.2 - x).abs().total_cmp(&(b.2 - x).abs())).map(|s| s.0.clone())
}

/// Planks over cells (x, y, w, rows), one per `tall` rows, hung on their ropes; `foot`: how far they
/// are down (px of the picture). What was written there is gone.
pub(super) fn planks(p: &mut Pen, px: &mut Px, (x, y, w): (u16, u16, u16), looks: &[(u16, Plank)], foot: i32, fade: f32) {
    let mut at = y;
    let mut tops = vec![];
    for &(rows, l) in looks {
        wood::plank(px, (x, at, w, rows), foot, Plank { fade, ..l });
        tops.push(at as i32 * 4 * px.k);
        at += rows;
    }
    let y0 = y as i32 * 4 * px.k;
    wood::ropes(px, (x, w), (y0, foot.min(at as i32 * 4 * px.k)), |py| tops.contains(&py), fade);
    for r in y..at {
        if (r as i32 * 4 * px.k) < foot {
            p.over(x, r, &" ".repeat(w as usize), draw::TXT, false);
        }
    }
}

/// The lantern's light on someone's plank.
fn lit(f: &Frame, a: &Agent) -> f32 {
    match a.waiting() {
        Some(Wait::Ask) => f.near(a),
        Some(Wait::Done) => 0.45 * f.near(a),
        None => 0.0,
    }
}

/// What a row says someone asks or is at: a command as a shell shows it, which leaves more of it.
fn asked(a: &Agent) -> String {
    let s = board::now_at(a);
    match s.strip_prefix("run ").filter(|_| a.waiting().is_some()) {
        Some(cmd) => format!("$ {cmd}"),
        None => s,
    }
}

/// How a list's rows are cut: cells before the words, then the task, what is asked, the rest.
#[derive(Clone, Copy)]
struct Cols {
    /// the project's name (0: none, the mark says it)
    proj: u16,
    /// task and note together
    words: u16,
    /// a waiting row's task (so that what they ask lines up)
    task: u16,
}

/// The mark, the number and a space before the words; the age, the vial and the ropes after them.
const LEAD: u16 = 5;
const TAIL: u16 = 8;

fn cols(f: &Frame, rows: &[(usize, Option<usize>)], w: u16, proj: bool) -> Cols {
    let len = |s: &str| s.chars().count() as u16;
    let proj = if proj { f.b.groups.iter().map(|g| len(&g.name)).max().unwrap_or(0).min(12) } else { 0 };
    let words = w.saturating_sub(LEAD + TAIL + if proj > 0 { proj + 2 } else { 0 });
    let wait = || rows.iter().filter(|r| r.1.is_some()).map(|r| &f.b.agents[r.0]);
    let task = wait().map(|a| len(&terse(&a.name))).max().unwrap_or(0);
    let note = wait().map(|a| len(&asked(a))).max().unwrap_or(0);
    // what they ask gets what it needs, up to two fifths, and whatever the tasks leave
    Cols { proj, words, task: task.min(words - 2 - note.min(words * 2 / 5)) }
}

/// One session on its plank at (x, y): its project's mark, its ticket number (or its lamp), what
/// it is on, what it asks or is at, for how long, and its context.
#[allow(clippy::too_many_arguments)]
fn line(p: &mut Pen, px: &mut Px, f: &Frame, (x, y, w): (u16, u16, u16), c: Cols, (i, num): (usize, Option<usize>), foot: i32, up: f32) {
    let a: &Agent = &f.b.agents[i];
    let picked = f.sel == Some(i);
    let near = if picked { 1.0 } else { f.near(a) } * up;
    let ink = |c: Rgb| draw::back(WOOD, c, near);
    let quiet = matches!(a.doing, Doing::Idle | Doing::Nap) && a.prob == Prob::None;
    wood::mark(px, (x + 1, y, 1), hues::pair(a.hue), foot, near * if quiet { 0.45 } else { 1.0 });
    let lamp = f.lamps.get(i).copied().unwrap_or_else(|| draw::lamp_c(a, f.now));
    let age = board::now_for(a, f.now);
    match num {
        Some(n) => {
            // (a number that asks breathes)
            let on = if f.calm || a.waiting() != Some(Wait::Ask) { 1.0 } else { 0.82 + 0.18 * (f.t * 3.6).sin() as f32 };
            p.over(x + 2, y, &format!("{n:>2}"), ink(mix(WOOD, draw::age_c(age), on)), true);
        }
        None => {
            p.over(x + 3, y, "•", ink(lamp), false);
        }
    }
    let mut tx = x + LEAD;
    if c.proj > 0 {
        p.over(tx, y, pad(&a.project, c.proj as usize).trim_end(), ink(mix(hues::pair(a.hue).1, draw::DIM, 0.45)), false);
        tx += c.proj + 2;
    }
    let end = tx + c.words;
    let note = asked(a);
    let nc = match (&a.prob, a.doing) {
        (_, Doing::Wait(Wait::Ask)) => mix(draw::AMBER, draw::TXT, 0.35),
        (Prob::Crashed(_), _) => draw::CRASH_T,
        (Prob::Limited(_), _) => draw::LIMIT_T,
        (Prob::Compacting, _) => draw::COMP_T,
        (_, Doing::Wait(Wait::Done)) => draw::SEC,
        (Prob::Stalled(_), _) => draw::PROB_T,
        (_, Doing::Work(_)) => mix(draw::WORK_T, draw::DIM, 0.5),
        _ => draw::FAINT,
    };
    // those waiting: what they ask in a column; the rest: what they are at, at the right
    let n = note.chars().count() as u16;
    let (room, nx) = if num.is_some() { (c.task, tx + c.task + 2) } else { (c.words.saturating_sub(n + 2), end - n.min(c.words)) };
    p.over(nx, y, pad(&note, (end - nx) as usize).trim_end(), ink(nc), false);
    let name = if a.name.chars().count() <= room as usize { a.name.clone() } else { terse(&a.name) };
    let tc = if picked {
        draw::LINE
    } else if num.is_some() {
        draw::TXT
    } else if quiet {
        draw::DIM
    } else {
        draw::SEC
    };
    p.over(tx, y, pad(&name, room as usize).trim_end(), ink(tc), picked || num.is_some());
    let ages = board::age(age);
    let ac = if num.is_some() { draw::age_c(age) } else { draw::FAINT };
    p.over(x + w - 4 - ages.chars().count() as u16, y, &ages, ink(ac), false);
    if let Some(q) = a.ctx {
        let dim = if quiet { 0.5 } else { 1.0 };
        wood::vial(px, (x + w - 3, y), q, draw::sap_c(q), foot, near * dim);
    }
}

/// The slim list's most rows: two fifths of the sky (over the tree's crown, not in front of it).
fn list_cap(sky: u16) -> u16 {
    (sky * 2 / 5).clamp(5, 18)
}

/// The slim list's rows for `n` sessions (with nobody here, a line that says so).
pub fn list_rows(n: usize, sky: u16) -> u16 {
    (n as u16).clamp(1, list_cap(sky))
}

/// The slim list's first column and its width (a low sky is all tree on the right: beside it).
fn list_at(w: u16, sky: u16) -> (u16, u16) {
    let bw = if w >= 128 { 48 } else { 40 };
    // (and where there is width for it, beside a tall tree too)
    (
        if w >= 170 {
            w - 48
        } else if sky < 20 {
            w.saturating_sub(21)
        } else {
            w - 1
        }
        .saturating_sub(bw),
        bw,
    )
}

/// The slim list's place in the sky, once grown, for `n` sessions.
pub fn list_rect(w: u16, sky: u16, n: usize) -> Rect {
    let (x, width) = list_at(w, sky);
    Rect { x, y: 0, width, height: list_rows(n, sky) }
}

/// Where the picked one's card goes: in the sky, left of the list, so it hides no room. None: no
/// sky to speak of.
pub fn card_at(w: u16, sky: u16) -> Option<Rect> {
    let (x, _) = list_at(w, sky);
    let cw = 60.min(x.saturating_sub(2));
    (sky >= 8 && cw >= 50).then(|| Rect { x: x - 1 - cw, y: (sky >= 20) as u16, width: cw, height: 8 })
}

/// Whether a small window's garden has room for the list beside its tree.
pub fn roomy(w: u16, sky: u16) -> bool {
    w >= 84 && sky >= 7
}

/// How wide a small window's card is.
pub fn slip_wide(w: u16) -> u16 {
    w.saturating_sub(4).min(58)
}

/// Where the picked one's card goes in a small window, `rows` high: over the rooms, there is no
/// other place, but where it hides the least of what is `dear`; `rows`: what it needs
/// ([`draw::slip_rows`]).
pub fn slip_at((w, h): (u16, u16), rows: u16, dear: &[super::plaques::Dear]) -> Rect {
    super::plaques::least((slip_wide(w), rows.min(h)), (w, h), dear, |x, y| x.abs_diff(w / 2) as f32 * 0.1 + y as f32 * 0.5).1
}

/// The picked one's card in a small window: who it is and since when, what it asks or is at,
/// whose it is and what it has used, the keys.
pub fn slip(p: &mut Pen, px: &mut Px, c: &draw::Card, r: Rect) {
    let glow = match c.a.waiting() {
        Some(Wait::Ask) => 1.0,
        Some(Wait::Done) => 0.45,
        None => 0.0,
    };
    let plain = Plank::default();
    let looks = [(1, Plank { picked: true, ..plain }), (r.height.saturating_sub(3), Plank { glow, ..plain }), (2, plain)];
    planks(p, px, (r.x, r.y, r.width), &looks, (r.y + r.height) as i32 * 4 * px.k, 1.0);
    wood::mark(px, (r.x + 1, r.y, 1), hues::pair(c.a.hue), i32::MAX, 1.0);
    draw::slip_words(p, c, r);
}

/// Its words: how many no room shows (none: nothing), and how many there are.
fn more_words(n: usize, unseen: usize) -> (String, String) {
    (if unseen > 0 { format!("+{unseen} more") } else { String::new() }, format!("all {n}"))
}

/// Where a small window's one plank of the list hangs.
fn line_rect(w: u16, n: usize, unseen: usize, quiet: &str) -> Rect {
    let len = |s: &str| s.chars().count() as u16;
    let (more, all) = more_words(n, unseen);
    let words = if n == 0 { len(quiet).min(w.saturating_sub(6)) } else { 2 + len(&all) + if more.is_empty() { 0 } else { len(&more) + 2 } };
    Rect { x: w.saturating_sub(words + 5), y: 0, width: words + 4, height: 1 }
}

/// Where the list is, closed: in the sky, or a small window's one plank.
pub fn listing(w: u16, sky: u16, snug: bool, n: usize, unseen: usize, quiet: &str) -> Rect {
    if snug && !roomy(w, sky) { line_rect(w, n, unseen, quiet) } else { list_rect(w, sky, n) }
}

/// Where the note of what changed while you were away hangs in a small window: two rows at the
/// top, beside the list's plank `line` or under it.
pub fn note_slip(w: u16, line: Rect) -> Rect {
    let beside = line.x.saturating_sub(2);
    if beside >= 40 { Rect { x: 1, y: 0, width: beside.min(60), height: 2 } } else { Rect { x: 1, y: 1, width: w.saturating_sub(2).min(60), height: 2 } }
}

/// A small window's list: one plank at the top right, which says how many no room shows and opens
/// the whole list; with nobody here, why.
fn line_of_more(p: &mut Pen, px: &mut Px, f: &Frame, n: usize) -> Option<(Rect, usize)> {
    let r = line_rect(p.area.width, n, f.unseen, f.quiet);
    let (more, all) = more_words(n, f.unseen);
    planks(p, px, (r.x, 0, r.width), &[(1, Plank::default())], 4 * px.k, 1.0);
    let x = r.x + 2;
    if n == 0 {
        p.over(x, 0, pad(f.quiet, r.width as usize - 4).trim_end(), draw::DIM, false);
        return None;
    }
    let x = if more.is_empty() { x } else { p.over(x, 0, &more, draw::TXT, false) + 2 };
    let x = p.over(x, 0, "o", draw::SEC, false) + 1;
    p.over(x, 0, &all, draw::DIM, false);
    Some((Rect { x: p.area.x + r.x, y: p.area.y, width: r.width, height: 1 }, ALL))
}

/// Draw the sessions over the scene: `p` and `px` are the scene's (its first row is under the
/// view's top line). Returns the hit boxes (absolute cells).
pub fn draw(p: &mut Pen, px: &mut Px, f: &Frame, was: &mut Rows) -> Vec<(Rect, usize)> {
    let mut hits = vec![];
    let w = p.area.width;
    let all = board::listed(f.b, f.focus);
    if f.open {
        whole(p, px, f, &all, &mut hits);
        return hits;
    }
    if f.snug && !roomy(w, f.sky) {
        // (while a name is typed, its plank is there)
        if f.play.typing() {
            return hits;
        }
        hits.extend(line_of_more(p, px, f, all.len()));
        return hits;
    }
    // the corner of the sky
    let abs = |r: Rect, p: &Pen| Rect { x: p.area.x + r.x, y: p.area.y + r.y, ..r };
    let n = all.len() as u16;
    let (lx, bw) = list_at(w, f.sky);
    if n == 0 {
        planks(p, px, (lx, 0, bw), &[(1, Plank::default())], 4 * px.k, 1.0);
        let room = bw.saturating_sub(3) as usize;
        let why = if f.quiet.chars().count() > room { draw::pad(f.quiet, room) } else { f.quiet.to_string() };
        p.over(lx + 2, 0, &why, draw::DIM, false);
        return hits;
    }
    let cap = list_cap(f.sky);
    let shown = if n <= cap { n } else { cap - 1 };
    let foot = (f.tall * 4.0 * px.k as f32).round() as i32;
    // (while it grows, the lines it has reached)
    let reached = |k: u16| (k + 1) as f32 <= f.tall + 0.1;
    // (the picked one is always on it: on the last line, if it would be among the "more")
    let mut rows: Vec<_> = all.iter().take(shown as usize).copied().collect();
    if let Some(&q) = all.iter().skip(shown as usize).find(|q| f.sel == Some(q.0)) {
        rows.pop();
        rows.push(q);
    }
    let mut looks: Vec<(u16, Plank)> = rows.iter().map(|&(i, _)| (1, Plank { glow: lit(f, &f.b.agents[i]), picked: f.sel == Some(i), fade: 1.0 })).collect();
    let tall = f.tall.ceil() as usize;
    looks.resize(tall.max(1), (1, Plank::default()));
    let asks = f.b.tickets.iter().map(|&i| lit(f, &f.b.agents[i])).fold(0.0, f32::max);
    wood::lantern(px, (((lx + 4) as i32 * 2 + 1) * px.k, foot), asks, f.t, f.calm);
    planks(p, px, (lx, 0, bw), &looks, foot, 1.0);
    // who came to another row comes up in it
    let first = was.is_empty();
    let mut up = vec![1.0f32; rows.len()];
    for (k, &(i, _)) in rows.iter().enumerate() {
        let id = &f.b.agents[i].id;
        let e = was.entry(id.clone()).or_insert((u16::MAX, f64::NEG_INFINITY));
        if e.0 != k as u16 {
            *e = (k as u16, if first { f64::NEG_INFINITY } else { f.t });
        }
        if !f.calm && f.sel != Some(i) {
            up[k] = 0.3 + 0.7 * ((f.t - e.1) / ROW_EASE).clamp(0.0, 1.0) as f32;
        }
    }
    was.retain(|id, _| rows.iter().any(|r| &f.b.agents[r.0].id == id));
    let c = cols(f, &rows, bw, false);
    for (k, &q) in rows.iter().enumerate().filter(|(k, _)| reached(*k as u16)) {
        line(p, px, f, (lx, k as u16, bw), c, q, foot, up[k]);
        hits.push((abs(Rect { x: lx, y: k as u16, width: bw, height: 1 }, p), q.0));
    }
    if shown < n && reached(cap - 1) {
        let y = cap - 1;
        let hid: Vec<_> = all.iter().filter(|q| !rows.contains(q)).collect();
        let wait = hid.iter().filter(|x| x.1.is_some()).count();
        let x = p.over(lx + LEAD, y, &format!("+{} more", hid.len()), draw::DIM, false);
        if wait > 0 {
            p.over(x + 2, y, &format!("{wait} waiting"), draw::AMBER, false);
        }
        let x = p.over(lx + bw - 8, y, "o", draw::SEC, false);
        p.over(x + 1, y, "all", draw::DIM, false);
        hits.push((abs(Rect { x: lx, y, width: bw, height: 1 }, p), ALL));
    }
    hits
}

/// Everyone, over the rooms: columns of planks.
fn whole(p: &mut Pen, px: &mut Px, f: &Frame, all: &[(usize, Option<usize>)], hits: &mut Vec<(Rect, usize)>) {
    let (w, h) = (p.area.width, p.area.height);
    let n = all.len() as u16;
    // (a small window gives it all it has)
    let (rim, least) = if f.snug { (2, 38) } else { (6, 40) };
    let most = h.saturating_sub(if f.snug { 1 } else { 6 }).max(1);
    let nc = n.div_ceil(most.min(16)).clamp(1, (w.saturating_sub(rim) / least).max(1));
    let per = n.div_ceil(nc).min(most).max(1);
    let cw = (w.saturating_sub(rim) / nc).min(if nc == 1 { 72 } else { 64 });
    // (more than there is room for: the page the picked one is on)
    let page = (nc * per) as usize;
    let first = all.iter().position(|q| f.sel == Some(q.0)).unwrap_or(0) / page * page;
    let all = &all[first..];
    let (bw, bh) = (cw * nc, per + 1);
    let y = (f.sky + h.saturating_sub(f.sky).saturating_sub(bh) / 2).min(h - bh);
    let x0 = (w - bw) / 2;
    let foot = h as i32 * 4 * px.k;
    planks(p, px, (x0, y, bw), &[(1, Plank { picked: true, ..Default::default() })], foot, 1.0);
    let x = p.over(x0 + LEAD, y, &format!("{n} sessions"), draw::TXT, true);
    if page < n as usize {
        p.over(x + 2, y, &format!("{}-{}", first + 1, (first + page).min(n as usize)), draw::DIM, false);
    }
    let close = if bw >= 50 { "o or esc: close" } else { "o close" };
    p.over(x0 + bw - 3 - close.len() as u16, y, close, draw::SEC, false);
    for c in 0..nc {
        let mine: Vec<_> = all.iter().skip((c * per) as usize).take(per as usize).copied().collect();
        let mut looks: Vec<(u16, Plank)> =
            mine.iter().map(|&(i, _)| (1, Plank { glow: lit(f, &f.b.agents[i]), picked: f.sel == Some(i), fade: 1.0 })).collect();
        looks.resize(per as usize, (1, Plank::default()));
        let x = x0 + c * cw;
        planks(p, px, (x, y + 1, cw), &looks, foot, 1.0);
        let cut = cols(f, &mine, cw, cw >= 56);
        for (k, &q) in mine.iter().enumerate() {
            let y = y + 1 + k as u16;
            line(p, px, f, (x, y, cw), cut, q, foot, 1.0);
            hits.push((Rect { x: p.area.x + x, y: p.area.y + y, width: cw, height: 1 }, q.0));
        }
    }
}

/// The focus card in `r`, on planks of the same wood: who it is; what it asks or is at (lit while
/// it waits on you); what it said and did; what it has used, and the keys.
pub fn card(p: &mut Pen, px: &mut Px, c: &draw::Card, r: Rect) {
    let glow = match c.a.waiting() {
        Some(Wait::Ask) => 1.0,
        Some(Wait::Done) => 0.45,
        None => 0.0,
    };
    let n = draw::matter_rows(c.a, c.now, r.width);
    let looks =
        [(2, Plank { picked: true, ..Default::default() }), (n, Plank { glow, ..Default::default() }), (4 - n, Plank::default()), (2, Plank::default())];
    planks(p, px, (r.x, r.y, r.width), &looks, (r.y + r.height) as i32 * 4 * px.k, 1.0);
    draw::card_words(p, Some(px), c, r);
}

/// The rows a note needs.
pub fn note_rows(n: &Note, b: &Board) -> u16 {
    2 + !b.tickets.is_empty() as u16 + !n.who.is_empty() as u16
}

/// What changed while you were away, in `r`; `u`: how solid.
pub fn note(p: &mut Pen, px: &mut Px, f: &Frame, n: &Note, r: Rect, show_cost: bool, u: f32) {
    planks(p, px, (r.x, r.y, r.width), &[(r.height, Plank::default())], (r.y + r.height) as i32 * 4 * px.k, u);
    let ink = |c: Rgb| mix(WOOD, c, u);
    let (x0, end) = (r.x + 3, r.x + r.width - 3);
    let x = p.over(x0, r.y, "While you were away", ink(draw::TXT), true);
    let secs = crate::fmt::dur(n.secs);
    if x as usize + secs.len() + 4 + 9 <= end as usize {
        p.over(x + 2, r.y, &secs, ink(draw::DIM), false);
    }
    let x = p.over(end - 9, r.y, "esc", ink(draw::SEC), false);
    p.over(x + 1, r.y, "close", ink(draw::FAINT), false);
    let mut x = x0;
    for (s, c) in draw::note_parts(n, show_cost) {
        if x + s.chars().count() as u16 > end {
            break;
        }
        x = p.over(x, r.y + 1, &s, ink(c), false) + 3;
    }
    let mut y = r.y + 2;
    if let Some(&i) = f.b.tickets.first().filter(|_| y < r.y + r.height) {
        let a = &f.b.agents[i];
        let age = board::age(a.wait_age(f.now));
        p.over(x0, y, "n", ink(draw::SEC), false);
        let room = (end - x0 - 8) as usize;
        let name = terse(&a.name);
        let x = p.over(x0 + 4, y, pad(&name, name.chars().count().min(room * 3 / 5)).trim_end(), ink(draw::TXT), false) + 2;
        let left = (end as usize).saturating_sub(x as usize + 5);
        p.over(x, y, pad(&board::now_at(a), left).trim_end(), ink(mix(draw::AMBER, draw::TXT, 0.35)), false);
        p.over(end - age.chars().count() as u16, y, &age, ink(draw::age_c(a.wait_age(f.now))), false);
        y += 1;
    }
    if !n.who.is_empty() && y < r.y + r.height {
        p.over(x0, y, "✓", ink(draw::CLEAR_T), false);
        p.over(x0 + 4, y, &draw::names_in(&n.who, (end - x0 - 4) as usize), ink(draw::SEC), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gist_is_two_or_three_words() {
        for (s, g) in [
            ("Sweep the learning-rate grid, round 3", "Sweep learning-rate grid"),
            ("Port the eval script to the new runner", "Port eval script"),
            ("Speed up the search box on slow phones", "Speed up search box"),
            ("Migrate to the new router", "Migrate to new router"),
            ("Fix the flaky seed test", "Fix flaky seed test"),
            ("Refactor the auth middleware error handling tests", "Refactor auth middleware"),
            ("Fix the N+1 in reports", "Fix N+1"),
            ("Reply to the review", "Reply to review"),
            ("Dark mode: settings page", "Dark mode"),
            ("Migrate to", "Migrate"),
            ("the", "the"),
            ("", ""),
        ] {
            assert_eq!(draw::gist(s), g, "{s:?}");
        }
    }

    #[test]
    fn arrows_go_where_the_workers_stand() {
        // two on the top floor, none on the next, three on the last
        let s: Vec<Spot> =
            [("a", 10, 20.0), ("b", 10, 200.0), ("c", 84, 30.0), ("d", 84, 120.0), ("e", 84, 190.0)].map(|(i, f, x)| (i.to_string(), f, x)).to_vec();
        let go = |c: &str, d| toward(&s, c, d);
        assert_eq!(go("a", (1, 0)).as_deref(), Some("b"));
        assert_eq!(go("b", (1, 0)).as_deref(), Some("c"), "past the end of a floor: on to the next");
        assert_eq!(go("c", (-1, 0)).as_deref(), Some("b"));
        assert_eq!(go("b", (0, 1)).as_deref(), Some("e"), "the nearest below");
        assert_eq!(go("d", (0, -1)).as_deref(), Some("b"));
        assert_eq!((go("a", (-1, 0)), go("e", (1, 0)), go("a", (0, -1)), go("e", (0, 1))), (None, None, None, None));
        // → alone visits everyone
        let (mut at, mut n) = ("a".to_string(), 1);
        while let Some(x) = go(&at, (1, 0)) {
            (at, n) = (x, n + 1);
        }
        assert_eq!(n, s.len());
    }
}
