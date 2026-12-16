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
    fn tall(&self) -> u16 {
        1 + self.bar.is_some() as u16 + !self.head.is_empty() as u16 + self.rows.len() as u16
    }
    #[cfg(test)]
    pub fn words(&self) -> String {
        let rows = self.rows.iter().map(|r| format!("{} {}", r.name, r.val));
        [format!("{} {}", self.title, self.val), self.head.clone()].into_iter().chain(rows).collect::<Vec<_>>().join("\n")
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

/// The board by a thing at `at` (standard px of the scene): over it, or under it where there is
/// no room over it, with a thin line to what it is about. `u`: how far it is down. Returns the
/// cells it takes (of the picture).
pub fn plaque(p: &mut Pen, px: &mut Px, b: &Plaque, at: rw::Place, u: f32) -> Rect {
    let (w, h, k) = (p.area.width, p.area.height, px.k);
    let tall = b.tall();
    let mid = (at.0 + at.2) / 2;
    let x = (mid / 2 - WIDE as i32 / 2).clamp(1, w as i32 - WIDE as i32 - 1) as u16;
    let above = at.1 / 4 - tall as i32 - 1;
    let y = if above >= 0 { above as u16 } else { ((at.3 + 3) / 4 + 1).min(h as i32 - tall as i32) as u16 };
    let foot = ((y as f32 + tall as f32 * u) * 4.0 * k as f32).round() as i32;
    if above >= 0 && u >= 1.0 {
        px.r(mid, (y + tall) as i32 * 4 + 1, mid + 1, at.1 + 1, draw::LINE);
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
    for q in &b.rows {
        if there(r) {
            if let Some(m) = q.mark {
                wood::mark(px, (l - 1, r, 1), m, foot, 1.0);
            }
            let bar = if q.share > 0.0 { 9 } else { 0 };
            let room = (end - l - 7 - bar) as usize;
            p.over(l + q.mark.is_some() as u16, r, pad(&q.name, room).trim_end(), draw::SEC, false);
            if bar > 0 {
                let x = end - 7 - bar;
                wood::lying_vial(px, (x, r, 8), q.share, q.mark.map_or(COOL, |m| m.1));
            }
            p.over(end - q.val.chars().count() as u16, r, &q.val, draw::TXT, false);
        }
        r += 1;
    }
    Rect { x, y, width: WIDE, height: tall }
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

/// Every key and click, in groups: what is useful, what is asked of the picture, what is for fun.
const KEYS: [&[(&str, &str)]; 2] = [
    &[
        ("", "who and what"),
        ("n", "the next who needs you"),
        ("1-9", "by ticket"),
        ("←↑↓→", "from worker to worker"),
        ("/", "find by task, project or branch"),
        ("s", "put off who waits: 15m, 1h, not at all"),
        ("w", "light only those who need you"),
        ("f", "light one project after another"),
        ("o", "the whole list"),
        ("t", "a tour: everyone, one by one"),
        ("⏎ y", "its own page · copy its resume command"),
        ("", "point at or click a kiln, an hour's vial,"),
        ("", "the memory vein, a room's name"),
    ],
    &[
        ("", "the picture"),
        ("h", "hide the words, and back"),
        ("c C", "save a picture · a short film"),
        (", .", "turn the sky back or on an hour"),
        ("z", "calm: nothing moves"),
        ("", "for fun"),
        ("b", "ring the porch's bell"),
        ("space", "pat the one you picked"),
        ("e", "blow the engine's whistle"),
        ("d", "a duck for the hot spring"),
        ("", "click a lamp, a kiln, the bell,"),
        ("", "the boiler, the spring"),
        ("", ""),
    ],
];

/// The board of keys, `u` of the way down its ropes, over the rooms. Returns its cells.
pub fn legend(p: &mut Pen, px: &mut Px, u: f32, sky: u16) -> Rect {
    let (w, h, k) = (p.area.width, p.area.height, px.k);
    let bw = 100.min(w - 6);
    let tall = KEYS[0].len() as u16 + 2;
    let (x, y) = ((w - bw) / 2, (sky + (h - sky).saturating_sub(tall) / 3).min(h - tall));
    let foot = ((y as f32 + tall as f32 * u) * 4.0 * k as f32).round() as i32;
    let mut looks = vec![(1, Plank { picked: true, ..Default::default() })];
    looks.resize(tall as usize, (1, Plank::default()));
    planks(p, px, (x, y, bw), &looks, foot, 1.0);
    let there = |r: u16| (r as i32 + 1) * 4 * k <= foot + k;
    if there(y) {
        p.over(x + 3, y, "Keys of the Works", draw::TXT, true);
        p.over(x + bw - 15, y, "any key closes", draw::DIM, false);
    }
    for (c, col) in KEYS.iter().enumerate() {
        let x = x + 3 + c as u16 * (bw / 2 + 2);
        for (j, (keys, what)) in col.iter().enumerate() {
            let r = y + 1 + j as u16;
            if !there(r) {
                break;
            }
            let head = keys.is_empty() && (j == 0 || *what == "for fun");
            if keys.is_empty() {
                p.over(if head { x } else { x + 7 }, r, what, if head { COOL } else { draw::DIM }, false);
                continue;
            }
            let mut kx = x;
            // (arrows share a cap; the rest have their own)
            for cap in keys.split(' ') {
                let n = cap.chars().count() as u16;
                keycap(px, (kx, r, n));
                kx = p.over(kx, r, cap, draw::LINE, true) + 2;
            }
            p.over(x + 7, r, what, draw::SEC, false);
        }
    }
    Rect { x, y, width: bw, height: tall }
}

/// A key's cap behind `n` letters: a small raised tile, lit along its top.
fn keycap(px: &mut Px, (x, y, n): (u16, u16, u16)) {
    let k = px.k;
    let (x0, x1) = (x as i32 * 2 * k - k, (x + n) as i32 * 2 * k + k);
    let (y0, y1) = (y as i32 * 4 * k, (y as i32 + 1) * 4 * k - 1);
    for qy in y0..y1 {
        for qx in x0..x1 {
            let corner = (qx == x0 || qx == x1 - 1) && (qy == y0 || qy == y1 - 1);
            if corner {
                continue;
            }
            let c = if qy == y0 {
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

/// The hour the sky was turned to, on a small board: the day as a band of its own light, a bead
/// where the sky is, a notch at the clock's hour.
pub fn sundial(p: &mut Pen, px: &mut Px, (x, y): (u16, u16), hour: f64, clock: f64, u: f32) {
    const W: u16 = 34;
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

/// The picture you took, on its card: it slides in from the left, its colours come up, it goes.
pub fn picture(px: &mut Px, c: &Card, t: f64, calm: bool, sky: u16) {
    let k = px.k;
    let s = if calm { 3.0 } else { (t - c.t0) as f32 };
    let ease = |u: f32| 1.0 - (1.0 - u.clamp(0.0, 1.0)).powi(3);
    let there = ease((s - 0.25) / 0.6) * (1.0 - ease((s - SHOWN as f32 + 0.7) / 0.6));
    if there <= 0.0 {
        return;
    }
    let (w, h) = (c.w, c.px.len() as i32 / c.w.max(1));
    let (rim, low) = (2 * k, 5 * k);
    let full = h + rim + low;
    let top = (6 * 4 * k).min(sky as i32 * 4 * k - full - 4 * k).max(2 * k);
    let x0 = ((-(w + 3 * rim)) as f32 * (1.0 - there)) as i32 + 4 * k;
    let up = ((s - 0.7) / 1.8).clamp(0.0, 1.0);
    for y in 0..full {
        for x in 0..w + 2 * rim {
            let (ix, iy) = (x - rim, y - rim);
            let corner = (x == 0 || x == w + 2 * rim - 1) && (y == 0 || y == full - 1);
            let inside = (0..w).contains(&ix) && (0..h).contains(&iy);
            let q = if inside {
                // a fresh one is a dark violet; it clears from the middle out
                let p = c.px[(iy * w + ix) as usize];
                let grey = (p[0] + p[1] + p[2]) / 3.0;
                mix(mix(hex(0x2a2436), [grey; 3], (up * 2.0).min(1.0)), p, (up * 1.6 - 0.6).max(0.0))
            } else if y == full - 1 || x == w + 2 * rim - 1 {
                hex(0xb8b4c4)
            } else {
                hex(0xf0eef2)
            };
            if !corner {
                px.cv.blend(x0 + x, top + y, q, 1.0);
            }
            // its shadow on the sky
            if (y >= k && x == w + 2 * rim - 1) || (y == full - 1 && x >= k) {
                for j in 1..=k {
                    px.cv.blend(x0 + x + j * (x == w + 2 * rim - 1) as i32, top + y + j * (y == full - 1) as i32, hex(0x05050c), 0.4);
                }
            }
        }
    }
    // a film's card has sprocket holes along its foot
    if c.film {
        for x in (rim..w + rim).step_by(4 * k as usize) {
            for (dx, dy) in (0..2 * k).flat_map(|a| (0..2 * k).map(move |b| (a, b))) {
                px.cv.blend(x0 + x + dx, top + full - low + k + dy, hex(0x3a3448), 1.0);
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
