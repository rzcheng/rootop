//! Prototype (off unless `ROOTOP_CAB=list` or `tags`): rooms first. The rooms take the whole
//! underground and keep their places whoever is here; the sessions are shown without taking any
//! of it:
//! - `list`: a slim board in the corner of the sky, a line per session (those waiting on you
//!   first), only as tall as it needs to be, up to a cap; over each worker, what it is on in two
//!   or three words;
//! - `tags`: no standing list: a name by each worker, and a line in the sky per ticket.
//!
//! `o`, or a click on "+N more", opens the whole list over the rooms, and closes it again.
//!
//! Anyone can be picked: the arrows go from worker to worker where they stand ([`toward`]), Tab
//! goes down the list while someone is picked, and a click picks whoever is under it.

use super::board::{self, Agent, Board, Wait};
use super::draw::{self, Px, pad, terse};
use super::fit::{self, Cab};
use super::rw;
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::views::Pen;
use ratatui::layout::Rect;

/// What a click on "+N more" hits (no session has this id).
pub const ALL: usize = usize::MAX;

const PANEL: Rgb = hex(0x120e0a);
const EDGE: Rgb = hex(0x7a6c48);

pub fn on() -> bool {
    matches!(fit::cab(), Cab::List | Cab::Tags)
}

/// A room's inside (standard px: x0, ceiling, x1, floor).
type Inside = (i32, i32, i32, i32);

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
    /// the whole list is open
    pub open: bool,
}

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

/// Everyone, those waiting first in ticket order, then the rest in the board's own order.
pub fn order(b: &Board) -> Vec<(usize, Option<usize>)> {
    let mut v: Vec<(usize, Option<usize>)> = b.tickets.iter().enumerate().map(|(n, &i)| (i, Some(n + 1))).collect();
    v.extend((0..b.agents.len()).filter(|i| !b.tickets.contains(i)).map(|i| (i, None)));
    v
}

/// A dark panel over the picture: what is behind it shows through a little.
fn panel(p: &mut Pen, px: &mut Px, r: Rect, a: f32) {
    let k = px.k;
    let (x0, y0, x1, y1) = (r.x as i32 * 2 * k, r.y as i32 * 4 * k, (r.x + r.width) as i32 * 2 * k, (r.y + r.height) as i32 * 4 * k);
    // (the edge at the foot is just under the last line's letters)
    let y1 = y1 + k;
    for y in y0..y1.min(px.cv.h) {
        for x in x0..x1.min(px.cv.w) {
            // (it hangs from the top line: no edge up there)
            let edge = x < x0 + k || x >= x1 - k || y >= y1 - k || (r.y > 0 && y < y0 + k);
            let i = (y * px.cv.w + x) as usize;
            px.cv.px[i] = if edge { mix(PANEL, EDGE, 0.55) } else { mix(px.cv.px[i], PANEL, a) };
        }
    }
    for y in 0..r.height {
        p.over(r.x, r.y + y, &" ".repeat(r.width as usize), draw::TXT, false);
    }
}

/// One session on one line: its ticket number and glyph (or its lamp), its name, and how long it
/// has waited (or its context).
fn line(p: &mut Pen, f: &Frame, (x, y, w): (u16, u16, u16), i: usize, num: Option<usize>) {
    let a: &Agent = &f.b.agents[i];
    let lamp = f.lamps.get(i).copied().unwrap_or_else(|| draw::lamp_c(a, f.now));
    let lc = mix(mix(lamp, PANEL, 0.6), lamp, draw::lamp_on(a, f.t, f.calm));
    let (_, (tag, tc)) = draw::status(a, f.now);
    let end = x + w;
    let tn = tag.chars().count() as u16;
    match num {
        Some(n) => {
            p.over(x, y, &format!("{n:>2}"), draw::age_c(a.wait_age(f.now)), true);
            p.over(x + 3, y, if a.waiting() == Some(Wait::Ask) { "?" } else { "✉" }, lc, true);
        }
        None => {
            p.over(x + 3, y, "●", lc, false);
        }
    }
    let room = (w - 5).saturating_sub(tn + 1) as usize;
    let name = if a.name.chars().count() <= room { a.name.clone() } else { terse(&a.name) };
    let c = if f.sel == Some(i) {
        draw::LINE
    } else if num.is_some() {
        draw::TXT
    } else {
        draw::SEC
    };
    p.over(x + 5, y, pad(&name, room).trim_end(), c, f.sel == Some(i) || num.is_some());
    p.over(end - tn, y, &tag, tc, false);
}

/// The slim list's first column and its width (a low sky is all tree on the right: beside it).
fn list_at(w: u16, sky: u16) -> (u16, u16) {
    let bw = if w >= 128 { 48 } else { 40 };
    (if sky < 20 { w - 21 } else { w - 1 } - bw, bw)
}

/// Where the picked one's card goes: in the sky, left of the list, so it hides no room. None: not
/// this layout, or no sky to speak of.
pub fn card_at(w: u16, sky: u16) -> Option<Rect> {
    let (x, _) = list_at(w, sky);
    let cw = 60.min(x.saturating_sub(2));
    (fit::cab() == Cab::List && sky >= 8 && cw >= 50).then(|| Rect { x: x - 1 - cw, y: (sky >= 20) as u16, width: cw, height: 8 })
}

/// Draw the sessions over the scene: `p` and `px` are the scene's (its first row is under the
/// view's top line). Returns the hit boxes (absolute cells).
pub fn draw(p: &mut Pen, px: &mut Px, f: &Frame, live: &rw::Live) -> Vec<(Rect, usize)> {
    let mut hits = vec![];
    let (w, h) = (p.area.width, p.area.height);
    let all = order(f.b);
    if f.open {
        whole(p, px, f, &all, &mut hits);
        return hits;
    }
    tags(p, px, f, live, &mut hits);
    // the corner of the sky
    let abs = |r: Rect, p: &Pen| Rect { x: p.area.x + r.x, y: p.area.y + r.y, ..r };
    let n = all.len() as u16;
    let (lx, bw) = list_at(w, f.sky);
    let right = lx + bw;
    if fit::cab() == Cab::List && n > 0 {
        // (two fifths of the sky at most: over the tree's crown, not in front of it)
        let cap = (f.sky * 2 / 5).clamp(5, 18);
        let shown = if n <= cap { n } else { cap - 1 };
        let r = Rect { x: right - bw, y: 0, width: bw, height: n.min(cap) };
        panel(p, px, r, 0.84);
        // (the picked one is always on it: on the last line, if it would be among the "more")
        let mut rows: Vec<_> = all.iter().take(shown as usize).copied().collect();
        if let Some(&q) = all.iter().skip(shown as usize).find(|q| f.sel == Some(q.0)) {
            rows.pop();
            rows.push(q);
        }
        for (k, &(i, num)) in rows.iter().enumerate() {
            if f.sel == Some(i) {
                let (d, y) = (px.k, (r.y as i32 + k as i32) * 4 * px.k);
                for qy in y..y + 4 * d {
                    for qx in (r.x as i32 * 2 + 1) * d..((r.x + bw) as i32 * 2 - 1) * d {
                        let j = (qy * px.cv.w + qx) as usize;
                        px.cv.px[j] = mix(PANEL, draw::LINE, 0.24);
                    }
                }
            }
            line(p, f, (r.x + 1, r.y + k as u16, bw - 2), i, num);
            hits.push((abs(Rect { y: r.y + k as u16, height: 1, ..r }, p), i));
        }
        if shown < n {
            let y = r.y + cap - 1;
            let hid: Vec<_> = all.iter().filter(|q| !rows.contains(q)).collect();
            let wait = hid.iter().filter(|x| x.1.is_some()).count();
            let s = if wait > 0 { format!("+{} more · {wait} waiting", hid.len()) } else { format!("+{} more", hid.len()) };
            p.over(r.x + 6, y, &s, if wait > 0 { draw::AMBER } else { draw::DIM }, false);
            p.over(r.x + bw - 10, y, "o: list", draw::DIM, false);
            hits.push((abs(Rect { y, height: 1, ..r }, p), ALL));
        }
    } else if fit::cab() == Cab::Tags && !f.b.tickets.is_empty() {
        // a line per ticket: who, what they ask, how long
        let t = &f.b.tickets;
        let cap = if f.sky >= 20 { 5 } else { 3 };
        let bw = (w * 9 / 16).clamp(56, 84);
        let shown = if t.len() <= cap { t.len() } else { cap - 1 };
        let r = Rect { x: right - bw, y: 0, width: bw, height: t.len().min(cap) as u16 };
        panel(p, px, r, 0.84);
        for (k, &i) in t.iter().take(shown).enumerate() {
            let (a, y) = (&f.b.agents[i], r.y + k as u16);
            let age = a.wait_age(f.now);
            let (c, s) = (draw::age_c(age), board::age(age));
            p.over(r.x + 1, y, &format!("{}", k + 1), c, true);
            let lamp = f.lamps.get(i).copied().unwrap_or(c);
            p.over(r.x + 3, y, if a.waiting() == Some(Wait::Ask) { "?" } else { "✉" }, mix(mix(lamp, PANEL, 0.6), lamp, draw::lamp_on(a, f.t, f.calm)), true);
            let end = r.x + bw - 1 - s.chars().count() as u16;
            let ask = a.ask.clone().unwrap_or_else(|| if a.waiting() == Some(Wait::Ask) { "asks you something" } else { "finished its turn" }.into());
            let free = (end - 1 - (r.x + 5) - 2) as usize;
            let nw = free.saturating_sub(ask.chars().count()).max(free / 2);
            let name = if a.name.chars().count() <= nw { a.name.clone() } else { terse(&a.name) };
            let x = p.over(r.x + 5, y, pad(&name, nw).trim_end(), draw::TXT, true);
            let x = x + 2;
            p.over(x, y, pad(&ask, (end - 1 - x) as usize).trim_end(), draw::SEC, false);
            p.over(end, y, &s, c, false);
            hits.push((abs(Rect { y, height: 1, ..r }, p), i));
        }
        if shown < t.len() {
            let y = r.y + cap as u16 - 1;
            p.over(r.x + 5, y, &format!("+{} more waiting", t.len() - shown), draw::AMBER, false);
            p.over(r.x + bw - 9, y, "o: list", draw::DIM, false);
            hits.push((abs(Rect { y, height: 1, ..r }, p), ALL));
        }
    }
    let _ = h;
    hits
}

/// Everyone, over the rooms: columns of one-line sessions on a dark board.
fn whole(p: &mut Pen, px: &mut Px, f: &Frame, all: &[(usize, Option<usize>)], hits: &mut Vec<(Rect, usize)>) {
    let (w, h) = (p.area.width, p.area.height);
    let n = all.len() as u16;
    let most = h.saturating_sub(6).max(1);
    let nc = n.div_ceil(most.min(16)).clamp(1, (w - 6) / 40);
    let per = n.div_ceil(nc).min(most);
    let cw = ((w - 6) / nc).min(58);
    let (bw, bh) = (cw * nc + 2, per + 2);
    let y = (f.sky + (h - f.sky).saturating_sub(bh) / 2).min(h - bh);
    let r = Rect { x: (w - bw) / 2, y, width: bw, height: bh };
    panel(p, px, r, 0.93);
    p.over(r.x + 2, r.y, &format!("{n} sessions"), draw::TXT, true);
    p.over(r.x + bw - 17, r.y, "o or esc: close", draw::DIM, false);
    for (k, &(i, num)) in all.iter().enumerate().take((per * nc) as usize) {
        let (c, row) = (k as u16 / per, k as u16 % per);
        let (x, y) = (r.x + 1 + c * cw, r.y + 1 + row);
        line(p, f, (x, y, cw - 2), i, num);
        hits.push((Rect { x: p.area.x + x, y: p.area.y + y, width: cw - 1, height: 1 }, i));
    }
}

/// A name by each worker you can see: over its head, whole where there is room, shorter or a row
/// higher where a neighbour's is in the way, never over a face.
fn tags(p: &mut Pen, px: &mut Px, f: &Frame, live: &rw::Live, hits: &mut Vec<(Rect, usize)>) {
    let (w, h) = (p.area.width as i32, p.area.height as i32);
    // (with the list in the sky: two or three words, whole or not at all)
    let brief = fit::cab() == Cab::List;
    let mut taken = vec![false; (w * h) as usize];
    let mark = |t: &mut Vec<bool>, x0: i32, y: i32, x1: i32| {
        (x0.max(0)..x1.min(w)).for_each(|x| {
            if y >= 0 && y < h {
                t[(y * w + x) as usize] = true
            }
        })
    };
    for tx in &live.tx {
        mark(&mut taken, tx.x - 1, tx.y, tx.x + tx.s.chars().count() as i32 + 1);
    }
    // (who, its feet, its room's inside)
    let mut who: Vec<(usize, i32, i32, Inside)> = vec![];
    for (i, a) in f.b.agents.iter().enumerate() {
        let (Some((x, y, _)), Some(r)) = (live.sprite(&a.id, f.t), live.inside(&a.id, f.t)) else { continue };
        let (x, y) = (x.round() as i32, y.round() as i32);
        // its face and crown
        for cy in (y - 14).div_euclid(4)..=(y - 5).div_euclid(4) {
            mark(&mut taken, (x - 6).div_euclid(2), cy, (x + 8).div_euclid(2));
        }
        // (in the porch they have their numbers, and the lines in the sky say who they are)
        let seated = a.waiting().is_some() && live.in_porch(&a.id, f.t);
        if !seated || f.sel == Some(i) {
            who.push((i, x, y, r));
        }
        // (the worker itself can be clicked)
        hits.push((Rect { x: p.area.x + ((x - 6).max(0) / 2) as u16, y: p.area.y + ((y - 17).max(0) / 4) as u16, width: 7, height: 5 }, i));
    }
    // those waiting first, then left to right
    who.sort_by_key(|q| (f.sel != Some(q.0), f.b.agents[q.0].waiting().is_none(), q.3.1, q.1));
    // the labels so far (first column, row, columns), and the stems from them to their workers
    let mut put_at: Vec<(i32, i32, i32)> = vec![];
    let mut stems: Vec<(i32, i32, i32)> = vec![];
    let busy: Vec<usize> = who.iter().map(|q| who.iter().filter(|o| o.3 == q.3).count()).collect();
    for ((i, x, y, (rx0, rc, rx1, rf)), busy) in who.into_iter().zip(busy) {
        let a = &f.b.agents[i];
        let picked = f.sel == Some(i);
        if brief && !picked && (busy > 3 || a.name.starts_with('◆')) {
            continue;
        }
        let name = if brief && !picked { draw::gist(&a.name) } else { terse(&a.name) };
        let len = name.chars().count();
        let head = (y - 18).div_euclid(4) - 1;
        let (lo, hi) = ((rx0 + 1).div_euclid(2) + 1, rx1.div_euclid(2) - 1);
        let rows = [head + 1, head, head - 1, head - 2, (rf + 3).div_euclid(4)];
        let mut put = None;
        'fit: for n in [24usize, 18, 14, 11, 8, 6].into_iter().filter(|&n| if brief { picked || n >= len.min(18) } else { busy < 3 || n <= 14 }) {
            let s = pad(&name, n.min(len));
            let m = s.chars().count() as i32;
            for &r in &rows {
                // (on the floor's edge only for one who stands on the floor)
                if r * 4 < rc - 4 || (r * 4 >= y && (brief || r != rows[4] || y < rf - 4)) {
                    continue;
                }
                // centred, or slid along so it stays near its worker
                for dx in [0, -1, 1, -2, 2, -3, 3, -5, 5] {
                    let x0 = ((x.div_euclid(2)) - m / 2).clamp(lo, (hi - m).max(lo)) + dx;
                    if x0 < lo || x0 + m > hi || (x0 - 1..x0 + m + 1).any(|c| c < 0 || c >= w || taken[(r * w + c) as usize]) {
                        continue;
                    }
                    // (over its own worker, and nothing between the two)
                    let free = |sx: &i32| {
                        let c = sx.div_euclid(2);
                        c >= x0 && c < x0 + m && !put_at.iter().any(|q| q.1 > r && q.1 <= head + 1 && c >= q.0 - 1 && c <= q.0 + q.2)
                    };
                    let stem = [x, x + 2, x - 2, x + 4, x - 4].into_iter().find(free);
                    let over = |q: &(i32, i32, i32)| q.0 >= x0 - 1 && q.0 <= x0 + m && r > q.1 && r <= q.2;
                    if brief && r < y.div_euclid(4) && (stem.is_none() || stems.iter().any(over)) {
                        continue;
                    }
                    put = Some((x0, r, s, m, stem.unwrap_or(x)));
                    break 'fit;
                }
            }
        }
        let Some((x0, r, s, m, sx)) = put else { continue };
        mark(&mut taken, x0 - 1, r, x0 + m + 1);
        let k = px.k;
        put_at.push((x0, r, m));
        if brief && r <= head {
            // a thin stem down to its crown
            stems.push((sx.div_euclid(2), r, head + 1));
            px.r(sx, (r + 1) * 4, sx + 1, y - 13, draw::LINE);
        }
        for py in r * 4 * k..(r + 1) * 4 * k {
            for qx in (x0 * 2 - 1) * k..((x0 + m) * 2 + 1) * k {
                if qx >= 0 && py >= 0 && qx < px.cv.w && py < px.cv.h {
                    let j = (py * px.cv.w + qx) as usize;
                    // (the picked one's name is a light plate)
                    px.cv.px[j] = if picked { draw::LINE } else { mix(px.cv.px[j], [10.0, 12.0, 8.0], 0.68) };
                }
            }
        }
        let wait = a.waiting().is_some();
        let c = if picked {
            PANEL
        } else if wait {
            draw::age_c(a.wait_age(f.now))
        } else {
            draw::TXT
        };
        p.over(x0 as u16, r as u16, &s, c, wait || f.sel == Some(i));
        hits.push((Rect { x: p.area.x + x0 as u16, y: p.area.y + r as u16, width: m as u16, height: 1 }, i));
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
            ("Speed up the search box on slow phones", "Speed up search"),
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
