//! The sessions over the Rootworks: the rooms take the whole underground and keep their places
//! whoever is here, so who is in them is shown without taking any of it:
//! - a slim list in the sky, a line per session (those waiting on you first), only as tall as it
//!   needs to be, up to a cap;
//! - over each worker, what it is on, in two or three words ([`super::tags`]).
//!
//! `o`, or a click on "+N more", opens the whole list over the rooms, and closes it again.
//!
//! Anyone can be picked: the arrows go from worker to worker where they stand ([`toward`]), Tab
//! goes down the list while someone is picked, and a click picks whoever is under it.

use super::board::{Agent, Board, Wait};
use super::draw::{self, Px, pad, terse};
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::views::Pen;
use ratatui::layout::Rect;

/// What a click on "+N more" hits (no session has this id).
pub const ALL: usize = usize::MAX;

const PANEL: Rgb = hex(0x120e0a);
const EDGE: Rgb = hex(0x7a6c48);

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
    /// the slim list's height (rows, eased)
    pub tall: f32,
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

/// A dark panel over the picture, `rows` tall (any part of a row): what is behind it shows
/// through a little.
fn panel(p: &mut Pen, px: &mut Px, (x, y, w): (u16, u16, u16), rows: f32, a: f32) {
    let k = px.k;
    let r = Rect { x, y, width: w, height: rows as u16 };
    let (x0, y0, x1, y1) = (x as i32 * 2 * k, y as i32 * 4 * k, (x + w) as i32 * 2 * k, y as i32 * 4 * k + (rows * 4.0 * k as f32).round() as i32);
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
            w - 21
        } else {
            w - 1
        } - bw,
        bw,
    )
}

/// Where the picked one's card goes: in the sky, left of the list, so it hides no room. None: no
/// sky to speak of.
pub fn card_at(w: u16, sky: u16) -> Option<Rect> {
    let (x, _) = list_at(w, sky);
    let cw = 60.min(x.saturating_sub(2));
    (sky >= 8 && cw >= 50).then(|| Rect { x: x - 1 - cw, y: (sky >= 20) as u16, width: cw, height: 8 })
}

/// Draw the sessions over the scene: `p` and `px` are the scene's (its first row is under the
/// view's top line). Returns the hit boxes (absolute cells).
pub fn draw(p: &mut Pen, px: &mut Px, f: &Frame) -> Vec<(Rect, usize)> {
    let mut hits = vec![];
    let w = p.area.width;
    let all = order(f.b);
    if f.open {
        whole(p, px, f, &all, &mut hits);
        return hits;
    }
    // the corner of the sky
    let abs = |r: Rect, p: &Pen| Rect { x: p.area.x + r.x, y: p.area.y + r.y, ..r };
    let n = all.len() as u16;
    let (lx, bw) = list_at(w, f.sky);
    if n == 0 {
        panel(p, px, (lx, 0, bw), 1.0, 0.84);
        p.over(lx + 2, 0, "no agents running: start one and it shows up", draw::DIM, false);
    } else {
        let cap = list_cap(f.sky);
        let shown = if n <= cap { n } else { cap - 1 };
        let r = Rect { x: lx, y: 0, width: bw, height: n.min(cap) };
        panel(p, px, (lx, 0, bw), f.tall, 0.84);
        // (while it grows, the lines it has reached)
        let reached = |k: u16| (k + 1) as f32 <= f.tall + 0.1;
        // (the picked one is always on it: on the last line, if it would be among the "more")
        let mut rows: Vec<_> = all.iter().take(shown as usize).copied().collect();
        if let Some(&q) = all.iter().skip(shown as usize).find(|q| f.sel == Some(q.0)) {
            rows.pop();
            rows.push(q);
        }
        for (k, &(i, num)) in rows.iter().enumerate().filter(|(k, _)| reached(*k as u16)) {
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
        if shown < n && reached(cap - 1) {
            let y = r.y + cap - 1;
            let hid: Vec<_> = all.iter().filter(|q| !rows.contains(q)).collect();
            let wait = hid.iter().filter(|x| x.1.is_some()).count();
            let s = if wait > 0 { format!("+{} more · {wait} waiting", hid.len()) } else { format!("+{} more", hid.len()) };
            p.over(r.x + 6, y, &s, if wait > 0 { draw::AMBER } else { draw::DIM }, false);
            p.over(r.x + bw - 10, y, "o: list", draw::DIM, false);
            hits.push((abs(Rect { y, height: 1, ..r }, p), ALL));
        }
    }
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
    panel(p, px, (r.x, r.y, bw), bh as f32, 0.93);
    p.over(r.x + 2, r.y, &format!("{n} sessions"), draw::TXT, true);
    p.over(r.x + bw - 17, r.y, "o or esc: close", draw::DIM, false);
    for (k, &(i, num)) in all.iter().enumerate().take((per * nc) as usize) {
        let (c, row) = (k as u16 / per, k as u16 % per);
        let (x, y) = (r.x + 1 + c * cw, r.y + 1 + row);
        line(p, f, (x, y, cw - 2), i, num);
        hits.push((Rect { x: p.area.x + x, y: p.area.y + y, width: cw - 1, height: 1 }, i));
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
