//! What the scene says when you ask it ([`super::play`]), on planks of the list's own wood: a
//! small board by the thing you point at, the board of keys (`?`), the plank you type a name on
//! (`/`), the hour the sky was turned to, and the picture you took, on its white card.

use super::board::{self, Agent};
use super::draw::{self, Px, pad, terse};
use super::play::{Card, Find, One};
use super::rooms::{self, planks};
use super::wood::{self, Plank, WOOD};
use super::{hues, rw};
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::views::Pen;
use ratatui::layout::Rect;

/// A picture stays up this long (seconds).
pub const SHOWN: f64 = 6.5;
/// the moon's and the water's blue: what is measured
const COOL: Rgb = hex(0x7ea6d8);
/// a key's cap
const CAP: Rgb = hex(0x3d3550);
const CAP_LIT: Rgb = hex(0x8a80a8);

/// What the board by a thing says.
#[derive(Clone, Debug, Default)]
pub struct Plaque {
    pub title: String,
    pub val: String,
    /// how full the thing is
    pub bar: Option<f32>,
    /// what the lines are, or a word about it
    pub head: String,
    rows: Vec<Line>,
}

#[derive(Clone, Debug)]
struct Line {
    mark: Option<(Rgb, Rgb)>,
    name: String,
    val: String,
    share: f32,
}

impl Plaque {
    pub fn new(title: String, val: String) -> Plaque {
        Plaque { title, val, ..Default::default() }
    }
    /// One line: a project's colour, a name, a number, and its share of the largest (0: none).
    pub fn row(&mut self, mark: Option<(Rgb, Rgb)>, name: &str, val: String, share: f32) {
        self.rows.push(Line { mark, name: name.into(), val, share });
    }
    pub fn tall(&self) -> u16 {
        1 + self.bar.is_some() as u16 + !self.head.is_empty() as u16 + self.rows.len() as u16
    }
}

const WIDE: u16 = 38;
/// A board comes down its ropes over this long (seconds).
const DOWN: f64 = 0.28;

/// How far down its ropes something is that came at `t0`.
fn down(t: f64, t0: f64, calm: bool) -> f32 {
    let u = if calm { 1.0 } else { ((t - t0) / DOWN).clamp(0.0, 1.0) as f32 };
    1.0 - (1.0 - u).powi(3)
}

/// Where a plaque hangs: its first column, and the row it ends over (`Over`) or begins at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spot {
    x: u16,
    row: u16,
    side: Side,
}

/// The side of the thing it is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Over,
    Under,
    /// beside it, or further off: the thing has brackets, not a line to it
    Off,
}

impl Spot {
    /// The cells of a plaque of `tall` rows that hangs there.
    pub fn rect(&self, tall: u16) -> Rect {
        let y = if self.side == Side::Over { self.row.saturating_sub(tall) } else { self.row };
        Rect { x: self.x, y, width: WIDE, height: tall }
    }
}

/// What no board should hide: where it is (standard px of the scene), and how dear it is, in px
/// of the way round it.
pub type Dear = ([i32; 4], f32);
/// as dear as someone's face: more than any way round it
pub const FACE: f32 = 2000.0;

/// Whether two places (standard px) overlap.
pub fn meet(a: [i32; 4], r: [i32; 4]) -> bool {
    a[0] < r[2] && r[0] < a[2] && a[1] < r[3] && r[1] < a[3]
}

/// What a board on `r` (standard px) would hide.
fn hides(dear: &[Dear], r: [i32; 4]) -> f32 {
    dear.iter().filter(|(a, _)| meet(*a, r)).map(|a| a.1).sum()
}

/// The standard px of some cells of the scene.
pub fn px_of(r: &Rect) -> [i32; 4] {
    [r.x, r.y * 2, r.x + r.width, (r.y + r.height) * 2].map(|v| v as i32 * 2)
}

/// Where a board of `bw` x `bh` cells hides the least of what is `dear`, in a picture of `w` x `h`;
/// `far`: how far a place is from where it would rather be. With what that costs.
pub(super) fn least((bw, bh): (u16, u16), (w, h): (u16, u16), dear: &[Dear], far: impl Fn(u16, u16) -> f32) -> (f32, Rect) {
    let mut best = (f32::INFINITY, Rect { x: 0, y: 0, width: bw.min(w), height: bh.min(h) });
    for y in 0..=h.saturating_sub(bh) {
        for x in 1..w.saturating_sub(bw) {
            let r = Rect { x, y, width: bw, height: bh };
            let cost = hides(dear, px_of(&r)) + far(x, y);
            if cost < best.0 {
                best = (cost, r);
            }
        }
    }
    best
}

/// Where the plaque of the thing at `at` (standard px) goes, `tall` rows of it, in a picture of
/// `w` x `h` cells: over it, under it or beside it, as near as it can be without hiding what is
/// `dear`. `was`: where it hangs now; it stays there unless it would hide someone.
pub fn spot(at: rw::Place, tall: u16, (w, h): (u16, u16), dear: &[Dear], was: Option<Spot>) -> Spot {
    if let Some(s) = was {
        let r = s.rect(tall);
        if (s.side != Side::Over || s.row >= tall) && r.y + tall <= h && hides(dear, px_of(&r)) < FACE {
            return s;
        }
    }
    let (wide, rows) = (WIDE as i32, tall as i32);
    let mid = (at.0 + at.2) / 2;
    let home = (mid / 2 - wide / 2).clamp(1, (w as i32 - wide - 1).max(1));
    // (a row is left free between the two, for the line from one to the other)
    let (over, under) = ((at.1 + 1).div_euclid(4) - 1, (at.3 + 3).div_euclid(4) + 1);
    let mut best = (f32::INFINITY, Spot { x: home as u16, row: 0, side: Side::Off });
    let mut look = |x: i32, top: i32, side: Side, far: f32| {
        if x < 1 || x + wide >= w as i32 || top < 0 || top + rows > h as i32 {
            return;
        }
        let row = if side == Side::Over { top + rows } else { top };
        let s = Spot { x: x as u16, row: row as u16, side };
        let [x0, y0, x1, y1] = px_of(&s.rect(tall));
        let mut cost = far + hides(dear, [x0, y0, x1, y1]);
        // (its line goes along and round the corner, over nothing that matters)
        if side != Side::Off && !(x0 + 2..x1 - 2).contains(&mid) {
            let (y, end) = (if side == Side::Over { y1 } else { y0 - 4 }, if mid < x0 { x0 } else { x1 });
            cost += 10.0 + 0.5 * hides(dear, [mid.min(end), y, mid.max(end), y + 4]);
        }
        if cost < best.0 {
            best = (cost, s);
        }
    };
    for x in 1..w as i32 - wide {
        let far = (x - home).abs() as f32 * 2.0;
        for d in 0..3 {
            look(x, over - d - rows, Side::Over, far + 6.0 * d as f32);
            look(x, under + d, Side::Under, far + 6.0 * d as f32 + 3.0);
        }
    }
    for x in [(at.2 + 1).div_euclid(2) + 1, at.0.div_euclid(2) - wide - 1] {
        for top in [(at.1 + 1).div_euclid(4), (at.3 - 1).div_euclid(4) - rows + 1] {
            look(x, top, Side::Off, 8.0);
        }
    }
    // (no room by it that hides nothing much: where there is some, as near as that is)
    if best.0 >= 150.0 {
        let gap = |a0: i32, a1: i32, b0: i32, b1: i32| (b0 - a1).max(a0 - b1).max(-1) + 1;
        let (cost, r) = least((WIDE, tall), (w, h), dear, |x, y| {
            let [x0, y0, x1, y1] = px_of(&Rect { x, y, width: WIDE, height: tall });
            let (dx, dy) = (gap(at.0, at.2, x0, x1), gap(at.1, at.3, y0, y1));
            14.0 + dx as f32 + 1.5 * dy as f32 + if dx + dy == 0 { FACE } else { 0.0 }
        });
        if cost < best.0 {
            return Spot { x: r.x, row: r.y, side: Side::Off };
        }
    }
    best.1
}

/// The board by a thing at `at` (standard px of the scene), hung at `s`, with a thin line to what
/// it is about. `u`: how far it is down. Returns the cells it takes (of the picture).
pub fn plaque(p: &mut Pen, px: &mut Px, b: &Plaque, at: rw::Place, s: Spot, u: f32) -> Rect {
    let k = px.k;
    let tall = b.tall();
    let r = s.rect(tall);
    let (x, y) = (r.x, r.y);
    let foot = ((y as f32 + tall as f32 * u) * 4.0 * k as f32).round() as i32;
    let [x0, y0, x1, y1] = px_of(&r);
    if u >= 1.0 && s.side == Side::Off {
        // (not over the words along the foot)
        let low = px.cv.h / k - 6;
        corners(px, [at.0 - 1, at.1 - 1, at.2, at.3.min(low)]);
    } else if u >= 1.0 {
        // (straight to it, or along and round the corner)
        let mid = (at.0 + at.2) / 2;
        let end = mid.clamp(x0 + 2, x1 - 3);
        let bar = if s.side == Side::Over { y1 + 1 } else { y0 - 2 };
        let (from, to) = if s.side == Side::Over { (bar, at.1 + 1) } else { (at.3, bar) };
        px.r(mid, from, mid + 1, to, draw::LINE);
        px.r(mid.min(end), bar, mid.max(end) + 1, bar + 1, draw::LINE);
        px.r(end, y1.min(bar), end + 1, y0.max(bar), draw::LINE);
    }
    let mut looks = vec![(1, Plank { picked: true, ..Default::default() })];
    looks.resize(tall as usize, (1, Plank::default()));
    planks(p, px, (x, y, WIDE), &looks, foot, 1.0);
    let there = |r: u16| (r as i32 + 1) * 4 * k <= foot + k;
    let (l, end) = (x + 3, x + WIDE - 3);
    let mut r = y;
    if there(r) {
        p.over(l, r, pad(&b.title, (WIDE - 8) as usize).trim_end(), draw::TXT, true);
        p.over(end - b.val.chars().count() as u16, r, &b.val, draw::LINE, true);
    }
    r += 1;
    if let Some(f) = b.bar {
        if there(r) {
            wood::lying_vial(px, (l, r, end - l), f, COOL);
        }
        r += 1;
    }
    if !b.head.is_empty() {
        if there(r) {
            p.over(l, r, &b.head, draw::DIM, false);
        }
        r += 1;
    }
    // (the numbers in a column of their own, the bars before them)
    let nums = b.rows.iter().map(|q| q.val.chars().count() as u16).max().unwrap_or(0) + 1;
    for q in &b.rows {
        if there(r) {
            if let Some(m) = q.mark {
                wood::mark(px, (l - 1, r, 1), m, foot, 1.0);
            }
            let (lead, bar) = (q.mark.is_some() as u16, if q.share > 0.0 { 9 } else { 0 });
            let room = (end - l - lead - nums - bar) as usize;
            p.over(l + lead, r, pad(&q.name, room).trim_end(), draw::SEC, false);
            if bar > 0 {
                wood::lying_vial(px, (end - nums - 8, r, 8), q.share, q.mark.map_or(COOL, |m| m.1));
            }
            p.over(end - q.val.chars().count() as u16, r, &q.val, draw::TXT, false);
        }
        r += 1;
    }
    s.rect(tall)
}

/// Brackets at the corners of `x0..=x1`, `y0..=y1` (standard px).
fn corners(px: &mut Px, [x0, y0, x1, y1]: [i32; 4]) {
    let (w, h) = (((x1 - x0) / 3).clamp(1, 3), ((y1 - y0) / 3).clamp(1, 3));
    for (x, a, b) in [(x0, x0, x0 + w), (x1, x1 - w, x1)] {
        for (y, c, d) in [(y0, y0, y0 + h), (y1, y1 - h, y1)] {
            px.r(a, y, b + 1, y + 1, draw::LINE);
            px.r(x, c, x + 1, d + 1, draw::LINE);
        }
    }
}

/// How far a plaque that came at `t0` is down.
pub fn plaque_at(t: f64, t0: f64, calm: bool) -> f32 {
    down(t, t0, calm)
}

/// The most matches the finding plank lists.
const FOUND: usize = 6;

/// The plank a name is typed on, in `r`: the letters, who matches, the keys.
/// (`now`: the wall's clock, `t`: the frame's.)
pub fn find(p: &mut Pen, px: &mut Px, f: &Find, folk: &[One], b: &board::Board, (now, t, calm): (f64, f64, bool), r: Rect) -> Rect {
    let hits = f.hits(folk);
    let n = hits.len();
    let shown = n.min(FOUND).min(r.height.saturating_sub(2) as usize);
    let first = f.at.saturating_sub(shown.saturating_sub(1)).min(n - shown);
    let tall = 2 + shown.max(1) as u16;
    let r = Rect { height: tall, ..r };
    let mut looks = vec![(1, Plank { picked: true, ..Default::default() })];
    looks.extend((0..shown).map(|i| (1, Plank { picked: first + i == f.at, ..Default::default() })));
    looks.resize(tall as usize, (1, Plank::default()));
    planks(p, px, (r.x, r.y, r.width), &looks, (r.y + tall) as i32 * 4 * px.k, 1.0);
    let (l, end) = (r.x + 3, r.x + r.width - 3);
    p.over(l, r.y, "/", draw::DIM, true);
    let x = p.over(l + 2, r.y, &f.text, draw::LINE, true);
    // the caret
    if calm || (t * 1.6).fract() < 0.6 {
        px.r(x as i32 * 2, r.y as i32 * 4 + 1, x as i32 * 2 + 1, r.y as i32 * 4 + 3, draw::LINE);
    }
    if f.text.is_empty() {
        p.over(l + 4, r.y, "a task, a project, a branch", draw::FAINT, false);
    }
    let say = if f.text.trim().is_empty() {
        format!("{n} here")
    } else if n == 0 {
        "no one".into()
    } else {
        format!("{} of {n}", f.at.min(n - 1) + 1)
    };
    p.over(end - say.chars().count() as u16, r.y, &say, draw::SEC, false);
    for (j, one) in hits.iter().enumerate().skip(first).take(shown) {
        let y = r.y + 1 + (j - first) as u16;
        let Some(a) = b.find(&one.id).map(|i| &b.agents[i]) else { continue };
        found_row(p, px, a, now, (l, y, end), j == f.at);
    }
    let y = r.y + tall - 1;
    if n == 0 {
        p.over(l, y - 1, "nothing here by that name", draw::DIM, false);
    }
    let mut x = l;
    for (key, what) in [("↑↓", "which"), ("⏎", "go to it"), ("esc", "close")] {
        if x as usize + key.chars().count() + 1 + what.len() > end as usize {
            break;
        }
        x = p.over(x, y, key, draw::SEC, false) + 1;
        x = p.over(x, y, what, draw::FAINT, false) + 3;
    }
    r
}

/// One who matches: whose it is, what it is on, what it is at.
fn found_row(p: &mut Pen, px: &mut Px, a: &Agent, now: f64, (l, y, end): (u16, u16, u16), on: bool) {
    wood::mark(px, (l - 1, y, 1), hues::pair(a.hue), i32::MAX, 1.0);
    let at = board::now_at(a);
    let at = pad(&at, at.chars().count().min(18));
    let wait = a.waiting().is_some();
    let room = (end - l) as usize - at.chars().count() - 3;
    let x = p.over(l + 1, y, pad(&terse(&a.name), room).trim_end(), if on { draw::LINE } else { draw::SEC }, on) + 2;
    if x + a.project.chars().count() as u16 + 2 < end - at.chars().count() as u16 {
        p.over(x, y, &a.project, mix(hues::pair(a.hue).1, draw::DIM, 0.45), false);
    }
    p.over(end - at.chars().count() as u16, y, &at, if wait { draw::age_c(a.wait_age(now)) } else { draw::DIM }, false);
}

/// The plank as a line of cells, where there is no picture.
pub fn find_line(p: &mut Pen, f: &Find, folk: &[One], y: u16, w: u16) {
    let bg = mix(draw::PAGE, draw::LINE, 0.10);
    p.put_bg(0, y, &" ".repeat(w as usize), draw::TXT, bg, false);
    let x = p.put_bg(1, y, &format!("/ {}▏", f.text), draw::LINE, bg, true);
    let hits = f.hits(folk);
    let say =
        if hits.is_empty() { "no one".into() } else { format!("{} of {} · ↑↓ which · ⏎ go to it · esc", f.at.min(hits.len() - 1) + 1, hits.len()) };
    if x + 2 + (say.chars().count() as u16) < w {
        p.put_bg(x + 2, y, &say, draw::DIM, bg, false);
    }
}

/// Every key and click, in three columns: who and what, the picture, what is for fun.
const KEYS: [(&str, [(&str, &str); 8]); 3] = [
    (
        "who and what",
        [
            ("n", "the next who needs you"),
            ("1-9", "by ticket"),
            ("←↑↓→", "from worker to worker"),
            ("/", "find a task or a project"),
            ("⏎", "its own page"),
            ("y", "copy its resume command"),
            ("s", "put off who waits: 15m, 1h"),
            ("t", "a tour: everyone in turn"),
        ],
    ),
    (
        "the picture",
        [
            ("w", "light only who needs you"),
            ("f", "light one project at a time"),
            ("o", "the whole list"),
            ("i", "islands, or the garden"),
            ("h", "hide the words, and back"),
            (", .", "turn the sky by an hour"),
            ("c C", "save a picture · a film"),
            ("z", "calm: nothing moves"),
        ],
    ),
    (
        "for fun",
        [
            ("b", "ring the porch's bell"),
            ("e", "blow the engine's whistle"),
            ("d", "a duck for the hot spring"),
            ("space", "pat the one you picked"),
            ("", "point at a kiln, an hour's vial,"),
            ("", "the memory vein, a room's name"),
            ("", "click the bell, a lamp, a kiln,"),
            ("", "the boiler, the spring"),
        ],
    ),
];
/// A column of it: the key, what it does, a gap (cells).
const COLUMN: u16 = 37;

/// How many columns of keys fit in a picture of `w` x `h` cells, and the board's rows: under three
/// columns the groups follow each other, as many of them as there is height for.
fn columns((w, h): (u16, u16)) -> (u16, u16) {
    let nc = if w >= 3 * COLUMN + 7 { 3 } else { (w.saturating_sub(5) / COLUMN).clamp(1, 2) };
    let rows = KEYS[0].1.len() as u16 + 1;
    (nc, if nc == 3 { rows } else { (rows * 3).div_ceil(nc).min(h) })
}

/// The board of keys where three columns don't fit: group after group, down one column and on
/// into the next; what there is no height for is left out, the last (for fun) first.
fn short_legend(p: &mut Pen, px: &mut Px, r: Rect, there: impl Fn(u16) -> bool) {
    let per = r.height as usize;
    let lines = KEYS.iter().flat_map(|(head, col)| std::iter::once((None, *head)).chain(col.iter().map(|&(k, w)| (Some(k), w))));
    for (n, (keys, what)) in lines.enumerate().take(per * (r.width / COLUMN).max(1) as usize) {
        let (x, y) = (r.x + 3 + (n / per) as u16 * COLUMN, r.y + (n % per) as u16);
        if !there(y) {
            continue;
        }
        let room = (r.x + r.width).saturating_sub(x + 1) as usize;
        match keys {
            None => _ = p.over(x, y, what, draw::TXT, true),
            Some("") => _ = p.over(x, y, pad(what, room).trim_end(), draw::DIM, false),
            Some(keys) => {
                keycaps(p, px, (x, y), keys);
                p.over(x + 7, y, pad(what, room.saturating_sub(7)).trim_end(), draw::SEC, false);
            }
        }
    }
}

/// The keys of one line, each on its cap.
fn keycaps(p: &mut Pen, px: &mut Px, (x, y): (u16, u16), keys: &str) {
    let mut kx = x;
    // (arrows share a cap; the rest have their own)
    for cap in keys.split(' ') {
        keycap(px, (kx, y, cap.chars().count() as u16));
        kx = p.over(kx, y, cap, draw::LINE, true) + 2;
    }
}

/// Where the board of keys hangs in a picture of `w` x `h` cells: where it hides the least of what
/// is `dear`, up in the sky if it can.
pub fn legend_at((w, h): (u16, u16), dear: &[Dear]) -> Rect {
    let (nc, rows) = columns((w, h));
    let (bw, bh) = ((nc * COLUMN + if nc < 3 { 3 } else { 5 }).min(w.saturating_sub(2)), rows);
    let mid = (w - bw) / 2;
    least((bw, bh), (w, h), dear, |x, y| y as f32 * 0.5 + x.abs_diff(mid) as f32 * 0.2).1
}

/// The board of keys on `r`, `u` of the way down its ropes.
pub fn legend(p: &mut Pen, px: &mut Px, u: f32, r: Rect) {
    let k = px.k;
    let foot = ((r.y as f32 + r.height as f32 * u) * 4.0 * k as f32).round() as i32;
    let mut looks = vec![(1, Plank { picked: true, ..Default::default() })];
    looks.resize(r.height as usize, (1, Plank::default()));
    planks(p, px, (r.x, r.y, r.width), &looks, foot, 1.0);
    let there = |r: u16| (r as i32 + 1) * 4 * k <= foot + k;
    if r.width < 3 * COLUMN {
        return short_legend(p, px, r, there);
    }
    for (c, (head, col)) in KEYS.iter().enumerate() {
        let x = r.x + 3 + c as u16 * COLUMN;
        if there(r.y) {
            p.over(x, r.y, head, draw::TXT, true);
        }
        for (y, (keys, what)) in (r.y + 1..).zip(col).filter(|q| there(q.0)) {
            if keys.is_empty() {
                p.over(x, y, what, draw::DIM, false);
                continue;
            }
            keycaps(p, px, (x, y), keys);
            p.over(x + 7, y, what, draw::SEC, false);
        }
    }
    if there(r.y) {
        p.over(r.x + r.width - 17, r.y, "any key closes", draw::DIM, false);
    }
}

/// A key's cap behind `n` letters: a small raised tile, lit along its top (a flat one where the px
/// are large).
fn keycap(px: &mut Px, (x, y, n): (u16, u16, u16)) {
    let k = px.k;
    let (x0, x1) = (x as i32 * 2 * k - k, (x + n) as i32 * 2 * k + k);
    let (y0, y1) = (y as i32 * 4 * k, (y as i32 + 1) * 4 * k - 1);
    for qy in y0..y1 {
        for qx in x0..x1 {
            let corner = (qx == x0 || qx == x1 - 1) && (qy == y0 || qy == y1 - 1);
            if corner && k > 1 {
                continue;
            }
            let c = if k == 1 {
                CAP
            } else if qy == y0 {
                mix(CAP, CAP_LIT, 0.7)
            } else if qy == y1 - 1 {
                mix(CAP, WOOD, 0.6)
            } else {
                CAP
            };
            px.cv.blend(qx, qy, c, 1.0);
        }
    }
}

/// How wide the sundial is (cells).
pub const DIAL: u16 = 34;

/// The hour the sky was turned to, on a small board: the day as a band of its own light, a bead
/// where the sky is, a notch at the clock's hour.
pub fn sundial(p: &mut Pen, px: &mut Px, (x, y): (u16, u16), hour: f64, clock: f64, u: f32) {
    const W: u16 = DIAL;
    let k = px.k;
    planks(p, px, (x, y, W), &[(2, Plank { picked: true, ..Default::default() })], (y + 2) as i32 * 4 * k, u);
    let (x0, x1) = ((x as i32 + 3) * 2 * k, ((x + W) as i32 - 3) * 2 * k);
    let sky = |h: f64| {
        let w = crate::ui::hd::rig::weights(h);
        let c = [hex(0x2c3a7c), hex(0xd89ab8), hex(0xa8dcf4), hex(0xb080c8)];
        (0..3).map(|i| w.iter().zip(&c).map(|(w, c)| w * c[i]).sum::<f32>()).collect::<Vec<_>>()
    };
    let top = y as i32 * 4 * k + k;
    let to = |h: f64| x0 + (h.rem_euclid(24.0) / 24.0 * (x1 - x0) as f64) as i32;
    for qx in x0..x1 {
        let c = sky((qx - x0) as f64 / (x1 - x0) as f64 * 24.0);
        for qy in top..top + 2 * k {
            px.cv.blend(qx, qy, mix([c[0], c[1], c[2]], WOOD, if qy == top + 2 * k - 1 { 0.35 } else { 0.1 }), u);
        }
    }
    let (at, real) = (to(hour), to(clock));
    for qy in top - k / 2..top + 3 * k {
        px.cv.blend(real, qy, draw::DIM, u);
    }
    let r = 1.5 * k as f32;
    let mid = (at as f32 + 0.5, top as f32 + k as f32);
    for qy in (mid.1 - r) as i32 - 1..=(mid.1 + r) as i32 + 1 {
        for qx in (mid.0 - r) as i32 - 1..=(mid.0 + r) as i32 + 1 {
            let d = (qx as f32 + 0.5 - mid.0).hypot(qy as f32 + 0.5 - mid.1);
            if d <= r + 0.2 {
                px.cv.blend(qx, qy, if d > r - 0.8 * k as f32 { draw::LINE } else { hex(0xffffff) }, u);
            }
        }
    }
    let ink = |c: Rgb| mix(WOOD, c, u);
    let h = hour.rem_euclid(24.0);
    let e = p.over(x + 3, y + 1, &format!("{:02}:{:02}", h as u32, (h.fract() * 60.0) as u32), ink(draw::TXT), true);
    p.over(e + 2, y + 1, ", . turn · it goes back", ink(draw::DIM), false);
}

/// The card round the picture you took (px): a rim, and more of it along the foot.
fn framed(c: &Card, k: i32) -> (i32, i32) {
    (c.w + 4 * k, c.px.len() as i32 / c.w.max(1) + 7 * k)
}

/// Where it goes in a scene of `size` cells: up on the left, or wherever it hides the least of what
/// is `dear`.
pub fn picture_at(c: &Card, k: i32, size: (u16, u16), dear: &[Dear]) -> Rect {
    let (w, h) = framed(c, k);
    let cells = ((w / (2 * k)) as u16 + 1, (h / (4 * k)) as u16 + 1);
    least(cells, size, dear, |x, y| 0.3 * x.abs_diff(2) as f32 + 0.5 * y.abs_diff(6) as f32).1
}

/// The picture you took, on its card: it slides in, its colours come up, it goes.
pub fn picture(px: &mut Px, c: &Card, t: f64, calm: bool) {
    let Some(at) = c.at else { return };
    let k = px.k;
    let s = if calm { 3.0 } else { (t - c.t0) as f32 };
    let ease = |u: f32| 1.0 - (1.0 - u.clamp(0.0, 1.0)).powi(3);
    let there = ease((s - 0.25) / 0.6) * (1.0 - ease((s - SHOWN as f32 + 0.7) / 0.6));
    if there <= 0.0 {
        return;
    }
    let (w, h) = (c.w, c.px.len() as i32 / c.w.max(1));
    let (rim, low) = (2 * k, 5 * k);
    let (wide, full) = framed(c, k);
    let (x1, top) = (at.x as i32 * 2 * k, at.y as i32 * 4 * k);
    // (from the side it is nearer to)
    let side = if 2 * x1 + wide > px.cv.w { 1.0 } else { -1.0 };
    let x0 = x1 + (side * wide as f32 * (1.0 - there)).round() as i32;
    let up = ((s - 0.7) / 1.8).clamp(0.0, 1.0);
    for y in 0..full {
        for x in 0..wide {
            let (ix, iy) = (x - rim, y - rim);
            let corner = (x == 0 || x == wide - 1) && (y == 0 || y == full - 1);
            let inside = (0..w).contains(&ix) && (0..h).contains(&iy);
            let q = if inside {
                // a fresh one is a dark violet; it clears from the middle out
                let p = c.px[(iy * w + ix) as usize];
                let grey = (p[0] + p[1] + p[2]) / 3.0;
                mix(mix(hex(0x2a2436), [grey; 3], (up * 2.0).min(1.0)), p, (up * 1.6 - 0.6).max(0.0))
            } else if y == full - 1 || x == wide - 1 {
                hex(0xb8b4c4)
            } else {
                hex(0xf0eef2)
            };
            if !corner {
                px.cv.blend(x0 + x, top + y, q, there);
            }
            // its shadow on what is behind it
            if (y >= k && x == wide - 1) || (y == full - 1 && x >= k) {
                for j in 1..=k {
                    px.cv.blend(x0 + x + j * (x == wide - 1) as i32, top + y + j * (y == full - 1) as i32, hex(0x05050c), 0.4 * there);
                }
            }
        }
    }
    // a film's card has sprocket holes along its foot
    if c.film {
        for x in (rim..w + rim).step_by(4 * k as usize) {
            for (dx, dy) in (0..2 * k).flat_map(|a| (0..2 * k).map(move |b| (a, b))) {
                px.cv.blend(x0 + x + dx, top + full - low + k + dy, hex(0x3a3448), there);
            }
        }
    }
}

/// The camera's flash, `s` seconds ago.
pub fn flash(px: &mut Px, s: f64) {
    let a = if s < 0.0 { 0.0 } else { (0.55 * (1.0 - s / 0.5)).clamp(0.0, 1.0) as f32 };
    if a > 0.01 {
        px.cv.px.iter_mut().for_each(|p| *p = mix(*p, [244.0, 246.0, 255.0], a * a * 1.6));
    }
}

/// The words step back: the picture and the cells, `u` of the way from the bare scene (`clean`)
/// to all that is written over it.
pub fn hush(p: &mut Pen, px: &mut Px, clean: &[Rgb], u: f32) {
    use ratatui::style::Color;
    let (cw, k) = (px.cv.w, px.k);
    for (d, c) in px.cv.px.iter_mut().zip(clean) {
        if d != c {
            *d = mix(*c, *d, u);
        }
    }
    for y in 0..p.area.height {
        for x in 0..p.area.width {
            let Some(cell) = p.buf.cell_mut((p.area.x + x, p.area.y + y)) else { continue };
            if cell.symbol() == " " {
                continue;
            }
            match cell.fg {
                Color::Rgb(r, g, b) => {
                    let under = px.cv.px[((y as i32 * 4 + 2) * k * cw + (x as i32 * 2 + 1) * k) as usize];
                    let c = mix(under, [r as f32, g as f32, b as f32], u);
                    cell.fg = Color::Rgb(c[0] as u8, c[1] as u8, c[2] as u8);
                }
                // (fewer colours: there, or not)
                _ if u < 0.5 => {
                    cell.set_symbol(" ");
                }
                _ => {}
            }
        }
    }
}

/// Where the finding plank goes: where the card does, or over the rooms where there is no sky.
pub fn find_at(w: u16, h: u16, sky: u16) -> Rect {
    let r = rooms::card_at(w, sky).unwrap_or(Rect { x: (w - 64.min(w - 4)) / 2, y: sky.min(h - 8), width: 64.min(w - 4), height: 8 });
    Rect { height: 8, ..r }
}
