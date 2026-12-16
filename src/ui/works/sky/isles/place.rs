//! Where the islands float: as big as the sky has room for, in one row or several (the far ones a
//! little smaller, in the haze), clear of the agents' list; in a very low sky, a row of flat rocks
//! with the name on the rock. It goes by the window and by how many projects there are, never by
//! what they do: nothing changes place because someone is busy.

use super::build::{TOP, TOP_MINI};

/// The sky there is (std px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// the list's left edge, and how far right the sky goes under it
    pub list: f32,
    pub right: f32,
    /// the foot of what hangs there: the list as long as it gets, and some air
    pub foot: f32,
    /// nothing under this
    pub floor: f32,
    /// canvas px to a std px
    pub k: i32,
}

/// How much its sign says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Say {
    /// two rows: the name, today's cost, who works, what got done (or who needs you)
    Full,
    /// one row: the name, what got done (or who needs you)
    Slim,
    /// the name on the rock itself
    Rock,
}

/// One island's place: the middle of its grass (std px), its scale (std px to 2 u), half its width
/// when it has everything and its rock's depth (u), the haze over it, and its sign (`cols` at most).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub x: f32,
    pub y: f32,
    pub g: f32,
    pub w: f32,
    pub d: f32,
    pub far: f32,
    pub mini: bool,
    pub say: Say,
    pub cols: i32,
}

impl Slot {
    /// Half its width and how high it reaches over its grass (std px), lanterns and all.
    pub fn span(&self) -> (f32, f32) {
        ((self.w + 16.0) * self.g / 2.0, if self.mini { TOP_MINI } else { TOP } * self.g / 2.0)
    }
}

/// A whole island, and a small one: half its width, and all it takes with its jetty and its
/// lanterns (u).
const FULL: (f32, f32) = (50.0, 125.0);
const MINI: (f32, f32) = (34.0, 92.0);
/// The thermometer's corner (std px).
const CORNER: (f32, f32) = (11.0, 38.0);

/// How far an island reaches under its grass (u).
pub fn below(d: f32) -> f32 {
    d * 1.22 + 6.0
}

/// Too low for an island over its sign.
fn low(r: &Room) -> bool {
    r.floor < 31.0
}

/// The places for `n` islands; fewer, where there is no room for all.
pub fn place(n: usize, r: &Room) -> Vec<Slot> {
    if n == 0 {
        return vec![];
    }
    if low(r) {
        return rocks(n, r);
    }
    let mut best: Option<(f32, Vec<Slot>)> = None;
    for rows in 1..=3.min(n) {
        for (mini, (w, all)) in [(false, FULL), (true, MINI)] {
            let Some((g, v)) = rows_of(n, rows, mini, w, all, r) else { continue };
            // a whole island where its px can be told apart, else a small one, drawn larger
            let s = g * r.k as f32 / 2.0;
            if !mini && s < 0.60 {
                continue;
            }
            // (how big they look, and whole ones are worth more)
            let score = g * all * if mini { 0.8 } else { 1.0 };
            if best.as_ref().is_none_or(|b| score > b.0 * 1.04) {
                best = Some((score, v));
            }
        }
    }
    best.map_or_else(|| rocks(n, r), |b| b.1)
}

fn rows_of(n: usize, rows: usize, mini: bool, w: f32, all: f32, r: &Room) -> Option<(f32, Vec<Slot>)> {
    let top = if mini { TOP_MINI } else { TOP };
    let h = (r.floor - 1.0) / rows as f32;
    // each row's width: under the list it goes on to the right
    let ext = |q: usize| {
        let y0 = 1.0 + q as f32 * h;
        (if y0 < CORNER.1 { CORNER.0 } else { 3.0 }, if y0 > r.foot + 2.0 { r.right - 3.0 } else { r.list - 3.0 })
    };
    let mut cnt = vec![0usize; rows];
    for _ in 0..n {
        let q = (0..rows).max_by(|&a, &b| {
            let f = |q: usize| (ext(q).1 - ext(q).0) / (cnt[q] + 1) as f32;
            f(a).total_cmp(&f(b)).then(a.cmp(&b))
        })?;
        cnt[q] += 1;
    }
    let col = (0..rows).map(|q| (ext(q).1 - ext(q).0) / cnt[q].max(1) as f32).fold(f32::MAX, f32::min);
    // (a sign needs its columns)
    let cols = (col / 2.0) as i32 - 1;
    if cols < 9 {
        return None;
    }
    let say = if cols >= 23 && h >= 34.0 { Say::Full } else { Say::Slim };
    let sign = if say == Say::Full { 11.0 } else { 7.0 };
    let most = if mini && r.k == 1 { 2.2 } else { 1.5 };
    let g = ((col - 2.0) * 2.0 / all).min((h - sign - 1.0) * 2.0 / (top + below(if mini { 12.0 } else { 19.0 }))).min(most);
    if g < 0.34 {
        return None;
    }
    // the rock takes what height is left, up to a point; what then is left staggers them
    let d = (((h - sign) * 2.0 / g - top - 6.0) / 1.22).clamp(10.0, if mini { 22.0 } else { 34.0 });
    let spare = (h - sign - (top + below(d)) * g / 2.0).max(0.0);
    let amp = spare.min(if rows == 1 { 42.0 } else { 12.0 });
    const STEP: [f32; 8] = [0.35, 1.0, 0.0, 0.72, 0.25, 0.9, 0.1, 0.6];
    let mut out = vec![];
    for (q, &c) in cnt.iter().enumerate() {
        let (a, b) = ext(q);
        let back = (rows - 1 - q) as f32;
        for j in 0..c {
            let wide = (b - a) / c as f32;
            let o = STEP[(j + q * 3) % 8];
            // (alone, a little left of the middle)
            let at = if c == 1 && q == 0 && rows == 1 { 0.44 } else { 0.5 };
            // (rows a little aside of each other)
            let room = (wide - all * g / 2.0).max(0.0) * 0.5;
            let aside = if rows > 1 { room * if (rows - q).is_multiple_of(2) { -0.8 } else { 0.8 } } else { 0.0 };
            let x = a + wide * (j as f32 + at) + aside;
            let z = if back > 0.0 { 0.92 } else { 1.0 };
            let y = 1.0 + q as f32 * h + (spare - amp) * 0.55 + amp * if c == 1 && rows == 1 { 0.5 } else { o } + top * g / 2.0;
            out.push(Slot {
                x,
                y,
                g: g * z,
                w,
                d,
                far: 0.11 * back + if rows == 1 { 0.05 * (1.0 - o) } else { 0.0 },
                mini,
                say,
                cols: (wide / 2.0) as i32 - 1,
            });
        }
    }
    Some((g, out))
}

/// In a very low sky: one row of flat rocks, the name on each.
fn rocks(n: usize, r: &Room) -> Vec<Slot> {
    let (a, b) = (13.0, r.list - 1.0);
    let row = ((r.floor / 4.0).floor() - 1.0).max(1.0);
    let n = n.min(((b - a) / 2.0 / 11.0) as usize).max(1);
    let wide = (b - a) / n as f32;
    let cols = ((wide / 2.0) as i32 - 1).min(24);
    let y = row * 4.0;
    let g = (y * 2.0 / 30.0).clamp(0.4, 0.8);
    let w = (cols as f32 + 0.6) * 2.0 / g;
    let d = (((r.floor + 1.0 - y) * 2.0 / g - 6.0) / 1.22).clamp(6.0, 20.0);
    (0..n).map(|j| Slot { x: ((a + wide * (j as f32 + 0.5)) / 2.0).round() * 2.0, y, g, w, d, far: 0.0, mini: true, say: Say::Rock, cols }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_island_has_a_place_of_its_own() {
        for (name, r, all) in [
            ("276x75", Room { list: 360.0, right: 456.0, foot: 88.0, floor: 151.0, k: 2 }, 8),
            ("200x53", Room { list: 208.0, right: 304.0, foot: 60.0, floor: 63.0, k: 2 }, 8),
            ("160x60", Room { list: 222.0, right: 252.0, foot: 56.0, floor: 54.0, k: 1 }, 8),
            ("128x72", Room { list: 158.0, right: 188.0, foot: 80.0, floor: 103.0, k: 2 }, 8),
            ("120x40", Room { list: 118.0, right: 172.0, foot: 36.0, floor: 15.0, k: 2 }, 4),
        ] {
            for n in 1..=8 {
                let v = place(n, &r);
                println!("{name} {n}: {:?}", v.iter().map(|s| (s.x as i32, s.y as i32, (s.g * 100.0) as i32, s.mini, s.say, s.cols)).collect::<Vec<_>>());
                assert!(v.len() >= n.min(all), "{name}: {} of {n}", v.len());
                for s in &v {
                    assert!(s.y + below(s.d) * s.g / 2.0 < r.floor + 3.0, "{name} {n}: under the floor: {s:?}");
                }
            }
        }
    }
}
