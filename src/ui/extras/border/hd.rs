//! The border in HD: small recipes (balls, stems, little bitmaps) worked out once into pixel lists.
//! The foot's centre is (0, 0) and up is negative, as they are drawn; the lists have the foot's row
//! at -1, where the standard maps end.
use super::Px;
use crate::ui::extras::border::art::Map;
use std::collections::HashMap;

/// A crozier's rolled tip: up the stem, over, down and in.
const CURL: Map = &[".gggg.", "ggeegg", "gegggg", "gegeeg", "gegggg", "ge...."];
const BELL: Map = &[".bBb.", ".bBb.", "nbBbb", "nn.nb"];
/// A papery lantern with its ribs.
const POD: Map = &["..q..", ".PPp.", "PPpPp", "PPpPq", "pPpPq", ".pqp.", "..q.."];

#[derive(Default)]
struct Pic {
    /// the silhouette, and what is painted over it after the outline
    px: HashMap<(i8, i8), u8>,
    top: HashMap<(i8, i8), u8>,
}

fn at(x: f32, y: f32) -> (i8, i8) {
    ((x + 0.5).floor() as i8, (y + 0.5).floor() as i8)
}

impl Pic {
    fn p(&mut self, x: f32, y: f32, c: u8) {
        self.px.insert(at(x, y), c);
    }
    fn over(&mut self, x: f32, y: f32, c: u8) {
        self.top.insert(at(x, y), c);
    }
    /// A ball in three tones, lit from the upper left; nothing of it under the ground.
    fn ball(&mut self, (cx, cy): (f32, f32), (rx, ry): (f32, f32), ramp: &[u8; 3]) {
        let (nx, ny) = (rx as i32 + 1, ry as i32 + 1);
        for y in -ny..=ny {
            for x in -nx..=nx {
                let (u, v) = (x as f32 / (rx + 0.4), y as f32 / (ry + 0.4));
                let r2 = u * u + v * v;
                if r2 > 1.0 || cy + y as f32 > 0.0 {
                    continue;
                }
                let d = u * -0.42 + v * -0.62 + (1.0 - r2).sqrt() * 0.66;
                self.p(cx + x as f32, cy + y as f32, ramp[if d < 0.3 { 0 } else { 1 + (d >= 0.74) as usize }]);
            }
        }
    }
    /// A line through `pts`, `w` px wide.
    fn stem(&mut self, pts: &[(i32, i32)], c: u8, w: i32) {
        for s in pts.windows(2) {
            let (a, b) = (s[0], s[1]);
            let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1) * 2;
            for i in 0..=n {
                let k = i as f32 / n as f32;
                let (x, y) = (a.0 as f32 + (b.0 - a.0) as f32 * k, a.1 as f32 + (b.1 - a.1) as f32 * k);
                for o in 0..w {
                    self.p(x + o as f32, y, c);
                }
            }
        }
    }
    fn map(&mut self, x0: i32, y0: i32, rows: Map, mirror: bool) {
        for (j, row) in rows.iter().enumerate() {
            for (i, c) in row.bytes().enumerate().filter(|c| c.1 != b'.') {
                let i = if mirror { row.len() - 1 - i } else { i };
                self.p((x0 + i as i32) as f32, (y0 + j as i32) as f32, c);
            }
        }
    }
    /// One outline round the silhouette (soft toward the light), then the list, in columns.
    fn done(self) -> Vec<Px> {
        let mut out: HashMap<(i8, i8), (u8, u8)> = HashMap::new();
        let mut body: Vec<_> = self.px.iter().map(|(k, c)| (*k, *c)).collect();
        body.sort_unstable();
        for ((x, y), c) in body {
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let q = (x + dx, y + dy);
                if self.px.contains_key(&q) || q.1 > 0 {
                    continue;
                }
                // (the light comes from the upper left; a dark edge wins where both meet)
                let ink = if dx + dy < 0 { 1 } else { 2 };
                if ink == 2 || !out.contains_key(&q) {
                    out.insert(q, (c, ink));
                }
            }
        }
        out.extend(self.px.iter().map(|(q, c)| (*q, (*c, 0))));
        out.extend(self.top.iter().map(|(q, c)| (*q, (*c, 0))));
        let mut v: Vec<Px> = out.into_iter().map(|((dx, dy), (role, ink))| Px { dx, dy: dy - 1, role, ink }).collect();
        v.sort_unstable_by_key(|p| (p.dx, p.dy));
        v
    }
}

pub fn plants() -> Vec<Vec<Px>> {
    vec![moss(), fern(), bell(), pod(), spiral(), moon()]
}

fn moss() -> Vec<Px> {
    let mut s = Pic::default();
    s.ball((-4.0, -1.0), (4.0, 5.0), b"dml");
    s.ball((4.0, 0.0), (4.0, 4.5), b"dml");
    s.ball((0.0, -1.0), (4.0, 3.0), b"dml");
    for (x, y) in [(-5.0, -9.0), (-2.0, -10.0), (4.0, -8.0)] {
        s.over(x, y + 1.0, b'm');
        s.over(x, y + 2.0, b'm');
        s.over(x, y, b'h');
        s.over(x + 1.0, y, b'h');
    }
    s.done()
}

fn fern() -> Vec<Px> {
    let mut s = Pic::default();
    s.stem(&[(0, 0), (1, -5), (2, -10), (2, -14)], b'f', 2);
    s.stem(&[(0, 0), (-2, -4), (-3, -8), (-3, -9)], b'f', 2);
    s.map(2, -19, CURL, false);
    s.map(-8, -14, CURL, true);
    for (d, x, y) in [(1, 3, -7), (1, 3, -10), (-1, -4, -5), (1, 2, -4)] {
        s.stem(&[(x, y), (x + 2 * d, y - 1)], b'g', 1);
    }
    s.stem(&[(1, 0), (4, -3), (7, -3), (8, -1)], b'g', 1);
    s.stem(&[(-1, 0), (-4, -2), (-7, -2), (-8, 0)], b'g', 1);
    s.stem(&[(0, 0), (1, -4)], b'e', 1);
    s.done()
}

fn bell() -> Vec<Px> {
    let mut s = Pic::default();
    s.stem(&[(0, 0), (0, -5), (1, -10), (0, -16), (-2, -18), (-4, -19)], b'm', 2);
    for (x, y) in [(-6, -17), (4, -15), (-5, -10), (6, -7)] {
        s.stem(&[(x, y - 2), (x + if x < 0 { 3 } else { -3 }, y - 3)], b'm', 1);
        s.map(x - 2, y - 1, BELL, false);
    }
    for d in [-1, 1] {
        s.stem(&[(d, 0), (d * 3, -3), (d * 5, -3)], b'l', 1);
    }
    s.done()
}

fn pod() -> Vec<Px> {
    let mut s = Pic::default();
    for (x, y) in [(-6, -9), (6, -8), (0, -13)] {
        s.stem(&[(0, 0), (x / 3, -4), (x, y)], b't', 1);
    }
    s.stem(&[(0, 0), (0, -7)], b'T', 2);
    for (x, y) in [(0, -20), (-6, -15), (6, -14), (-3, -8), (4, -7)] {
        s.map(x - 2, y, POD, false);
    }
    for d in [-1, 1] {
        s.stem(&[(d, 0), (d * 4, -2), (d * 6, -1)], b'm', 1);
    }
    s.done()
}

fn spiral() -> Vec<Px> {
    let mut s = Pic::default();
    // pointed leaves fanned from the foot, the outer ones first
    for a in [-84.0f32, 84.0, -62.0, 62.0, -40.0, 40.0, -18.0, 18.0] {
        let (sn, cs) = a.to_radians().sin_cos();
        let len = if a.abs() < 70.0 { 11.0 } else { 9.0 };
        let n = (3.0 * len) as i32;
        for i in 0..n {
            let k = i as f32 / n as f32;
            let w = 1.7 * (1.0 - k).powf(0.8);
            let (x, y) = (sn * len * k, -1.0 - cs * len * k);
            let c = if k < 0.4 {
                b'd'
            } else if k > 0.7 {
                b'l'
            } else {
                b'm'
            };
            for o in [-w, 0.0, w] {
                s.p(x + cs * o, (y + sn * o).min(0.0), c);
            }
        }
    }
    s.ball((0.0, -5.0), (4.0, 4.0), b"uvv");
    for i in 0..30 {
        let (a, r) = (-2.2 + 0.25 * i as f32, 3.6 * (1.0 - i as f32 / 33.0));
        s.over(a.cos() * r, -5.0 + a.sin() * r, b'V');
    }
    s.done()
}

fn moon() -> Vec<Px> {
    let mut s = Pic::default();
    s.stem(&[(-1, 0), (-1, -4), (1, -8), (0, -13)], b'T', 2);
    s.stem(&[(-2, 0), (-2, -3)], b't', 1);
    s.stem(&[(1, -7), (6, -10)], b'T', 1);
    s.stem(&[(0, -6), (-5, -9)], b'T', 1);
    // four clumps of leaves with sky between them; the low ones are slate, so the crown is
    // pale leaves and not a snowed-on tree
    for (at, r) in [((-5.0, -11.0), (3.0, 2.4)), ((5.0, -12.0), (3.0, 2.4)), ((-2.0, -16.0), (3.6, 2.6)), ((3.0, -17.0), (3.4, 3.0))] {
        s.ball(at, r, if at.1 > -14.0 { b"xxw" } else { b"xwW" });
        let (x, y) = at;
        for (dx, dy) in [(-1.0, r.1 as i32), (0.0, r.1 as i32), (1.0, r.1 as i32), (0.0, 1), (1.0, 1), (2.0, 1), (2.0, 0)] {
            s.p(x + dx, y + dy as f32, b'x');
        }
    }
    s.done()
}

/// The seedling's four steps, 5 to 14 px tall: one leaf pair at the foot, then a closed bud.
pub fn seeds() -> Vec<Vec<Px>> {
    (0..4)
        .map(|k| {
            let mut s = Pic::default();
            s.stem(&[(0, 0), (0, -[1, 5, 6, 8][k])], b'm', 1);
            let r = [2, 3, 3, 4][k];
            for d in [-1, 1] {
                s.stem(&[(d, -1), (d * r, -2 - (k > 0) as i32)], b'l', 1);
            }
            match k {
                0 => s.p(0.0, -2.0, b'l'),
                1 => s.stem(&[(0, -6), (0, -5)], b'l', 1),
                2 => s.map(-1, -9, &[".W.", "WWw", "Www", ".w."], false),
                _ => s.map(-2, -13, &["..W..", ".WWw.", "WWWww", "WWwww", ".www."], false),
            }
            s.done()
        })
        .collect()
}

/// Edging stones at these columns: a light top on a dark foot, half sunk in the lip.
fn stones(xs: &[i8]) -> Vec<Px> {
    let mut v = vec![];
    for &x in xs {
        for o in 0..3 {
            v.push(Px { dx: x + o, dy: 0, role: b'R', ink: 0 });
            v.push(Px { dx: x + o, dy: 1, role: b'r', ink: 0 });
        }
        v.push(Px { dx: x + 1, dy: -1, role: b'R', ink: 0 });
    }
    v
}
pub fn edging() -> Vec<Px> {
    stones(&[-8, -4, 1, 6])
}
pub fn ring() -> Vec<Px> {
    let mut v = stones(&[-9, 7]);
    // a patch of bare soil between them
    for dx in -6..=6 {
        v.push(Px { dx, dy: 0, role: if dx % 4 == 0 { b'T' } else { b't' }, ink: 0 });
        v.push(Px { dx, dy: 1, role: b't', ink: 0 });
    }
    v
}
