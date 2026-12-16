//! An island at rest: the rock, the grass, and what stands on it by how many turns got finished
//! there today. Which house, which landmarks, which trees, and which way round it lies is the
//! project's own.

use super::brush::{Brush, Ink, h2, sunlit};
use crate::ui::color::{Rgb, hex as hx, mix};
use crate::ui::hd::px::WHITE;

/// How high things reach over the grass, and how far out of the rock (u): what a place allows for.
pub const TOP: f32 = 52.0;
pub const TOP_MINI: f32 = 42.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Flowers,
    Tree,
    Tent,
    House,
    Garden,
    Bush,
    Mill,
    Pier,
    Bunting,
    Annex,
    Pond,
    Stall,
    Tower,
    Islet,
    Nook,
    Lamps,
    Fountain,
    Grove,
    Airship,
    Banner,
}
use What::*;

/// Something an island gets: from how many turns, where (across, -1..1; from the far edge of the
/// grass to the near one, 0..1), and where on a small island, if it has it.
pub struct Thing {
    pub what: What,
    pub from: u32,
    pub x: f32,
    pub z: f32,
    pub mini: Option<f32>,
}
const fn th(what: What, from: u32, x: f32, z: f32, mini: Option<f32>) -> Thing {
    Thing { what, from, x, z, mini }
}

/// In the order they come.
pub const N: usize = 20;
pub const THINGS: [Thing; N] = [
    th(Flowers, 1, 0.0, 0.5, Some(0.0)),
    th(Tree, 2, -0.74, 0.15, Some(-0.72)),
    th(Tent, 3, -0.20, 0.8, Some(0.02)),
    th(House, 5, -0.43, 0.2, Some(-0.30)),
    th(Garden, 7, -0.58, 0.85, None),
    th(Bush, 9, 0.22, 0.0, Some(0.80)),
    th(Mill, 12, 0.0, 0.2, Some(0.32)),
    th(Pier, 15, 1.0, 0.4, None),
    th(Bunting, 18, 0.0, 0.1, Some(0.0)),
    th(Annex, 22, 0.43, 0.2, None),
    th(Pond, 26, 0.62, 0.8, None),
    th(Stall, 30, 0.38, 0.85, None),
    th(Tower, 35, 0.76, 0.2, Some(0.74)),
    th(Islet, 41, 1.02, 0.5, None),
    th(Nook, 48, 1.02, 0.5, None),
    th(Lamps, 56, 0.0, 1.0, None),
    th(Fountain, 64, -0.02, 0.95, None),
    th(Grove, 73, -0.62, 0.0, None),
    th(Airship, 85, -0.12, 0.0, None),
    th(Banner, 100, 0.0, 0.0, Some(0.0)),
];

/// How many things `done` finished turns have brought.
pub fn level(done: u32) -> usize {
    THINGS.iter().filter(|t| t.from <= done).count()
}
/// The parcels on the grass: what came since the last thing (they go into the next).
pub fn parcels(done: u32) -> u32 {
    done - THINGS.iter().rev().find(|t| t.from <= done).map_or(0, |t| t.from)
}

/// Where the small rock under the rim hangs.
pub fn islet_y(f: &Form) -> f32 {
    7.0 + f.d * 0.62
}

/// An island's shape and its own ways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    /// half its width, its rock's depth (u)
    pub w: f32,
    pub d: f32,
    /// the project's own number: its colour's, so no two here are alike
    pub own: i32,
    pub mini: bool,
}

impl Form {
    /// which way round it lies
    pub fn flip(&self) -> f32 {
        if self.own % 2 == 0 { 1.0 } else { -1.0 }
    }
    /// the grass's far and near edge
    pub fn back(&self, x: f32) -> f32 {
        -6.5 * (1.0 - (x / self.w).powi(2)).max(0.0)
    }
    pub fn front(&self, x: f32) -> f32 {
        3.5 * (1.0 - (x / self.w).powi(2)).max(0.0).sqrt()
    }
    /// the grass at `x`, so far to the front
    pub fn gy(&self, x: f32, z: f32) -> f32 {
        self.back(x) * (1.0 - z) + self.front(x) * z
    }
    /// the rock's underside at `x`
    pub fn under(&self, x: f32) -> f32 {
        let u = x / self.w;
        if u.abs() >= 1.0 {
            return 0.0;
        }
        // (its lowest point a little off the middle, two or three teeth)
        let o = (h2(self.own, 5) - 0.5) * 0.5;
        let v = if u < o { (u - o) / (1.0 + o) } else { (u - o) / (1.0 - o) };
        let mut d = (1.0 - v.abs().powf(1.35)).max(0.0);
        for j in 0..4 {
            let c = -0.75 + 0.5 * j as f32 + 0.3 * (h2(self.own, 11 + j) - 0.5);
            let q = 1.0 - ((u - c) / 0.17).abs();
            d += 0.30 * h2(self.own, 31 + j) * q.max(0.0).powf(0.8);
        }
        let nick = 1.6 * ((x * 0.55 + self.own as f32).sin().max(0.0).powi(3) + (x * 1.1).sin().max(0.0).powi(4));
        self.front(x) + 1.5 + d * self.d + nick
    }
    /// where a thing stands
    pub fn at(&self, t: &Thing) -> Option<(f32, f32)> {
        let x = if self.mini { t.mini? } else { t.x } * self.w * self.flip();
        let z = if self.mini { t.z * 0.7 } else { t.z };
        Some((x, self.gy(x, z)))
    }
    pub fn place(&self, w: What) -> Option<(f32, f32)> {
        THINGS.iter().find(|t| t.what == w).and_then(|t| self.at(t))
    }
    /// where parcels are set down
    pub fn landing(&self) -> (f32, f32) {
        let x = if self.mini { 0.52 } else { 0.16 } * self.w * self.flip();
        (x, self.gy(x, if self.mini { 0.6 } else { 0.9 }))
    }
    pub fn mill(&self) -> i32 {
        self.own % 4
    }
    pub fn tower(&self) -> i32 {
        (self.own + self.own / 4) % 3
    }
    pub fn house(&self) -> i32 {
        (self.own * 3 + self.own / 4 + 1) % 4
    }
    pub fn tree(&self) -> i32 {
        (self.own + 1) % 4
    }
}

const GREENS: [u32; 4] = [0x4a8e40, 0x62a848, 0x7cbc52, 0x98d066];
const TEALS: [u32; 4] = [0x2f7466, 0x3f8c74, 0x55a484, 0x74bc98];
const BLOSSOM: [u32; 4] = [0xb48ac8, 0xcca6da, 0xe0c2ea, 0xf2e0f8];

impl<T: Ink> Brush<'_, T> {
    /// Paint something at its own (0, 0), `g` its full size.
    pub fn sub(&mut self, (x, y): (f32, f32), g: f32, f: impl FnOnce(&mut Brush<T>)) {
        if g <= 0.02 {
            return;
        }
        let (ox, oy, s) = (self.ox + x * self.s, self.oy + y * self.s, self.s * g);
        f(&mut Brush { cv: &mut *self.cv, l: self.l, s, ox, oy, t: self.t, hue: self.hue, far: self.far, a: self.a, lit: self.lit })
    }

    /// Everything of an island that keeps still; `grown`: how far each of [`THINGS`] is.
    pub fn isle(&mut self, f: &Form, grown: &[f32; N]) {
        let g = |w: What| grown[w as usize];
        let put = |w: What| f.place(w).filter(|_| g(w) > 0.0);
        if let Some((x, _)) = put(Islet) {
            self.islet(f, x, g(Islet), g(Nook));
        }
        if put(Pier).is_some() {
            self.pier(f, g(Pier));
        }
        self.rock(f);
        self.grass(f, g(Flowers));
        if grown.iter().all(|g| *g <= 0.0) {
            // (a bare rock: one sprig)
            self.b(-0.5, f.gy(0.0, 0.5) - 5.0, 0.5, f.gy(0.0, 0.5), 0x4f8a3c, 0.9);
            self.b(-4.0, f.gy(0.0, 0.5) - 7.0, 0.0, f.gy(0.0, 0.5) - 5.0, 0x8cc85a, 1.0);
            self.b(0.0, f.gy(0.0, 0.5) - 6.0, 3.5, f.gy(0.0, 0.5) - 4.0, 0x6cb04c, 0.9);
        }
        if let Some((x, _)) = put(Grove) {
            for (q, r) in [(0.0, 6.0), (0.36, 5.0), (1.18, 5.5)] {
                let x = x + q * f.w * f.flip();
                self.sub((x, f.gy(x, 0.0)), g(Grove), |b| b.blossom(r));
            }
        }
        if let Some(p) = put(Bush) {
            self.sub(p, g(Bush), |b| if f.mini { b.tree(f.tree() + 1, 5.0) } else { b.tree(f.tree() + 1, 5.5) });
        }
        if let Some(p) = put(Tree) {
            let r = if g(House) > 0.5 { 7.5 } else { 8.5 };
            self.sub(p, g(Tree), |b| b.tree(f.tree(), r));
        }
        if let Some(p) = put(Tower) {
            self.sub(p, g(Tower), |b| b.tower(f.tower()));
        }
        if let Some(p) = put(Annex) {
            self.sub(p, g(Annex) * 0.86, |b| b.home((f.house() + 1) % 4));
        }
        if let Some(p) = put(House) {
            self.sub(p, g(House), |b| b.home(f.house()));
        }
        if let Some(p) = put(Mill) {
            self.sub(p, g(Mill), |b| b.mill(f.mill()));
        }
        if put(Bunting).is_some() {
            self.bunting(f, g(Bunting), g(Tower) > 0.5 && !f.mini);
        }
        if let Some(p) = put(Pond) {
            self.sub(p, g(Pond), |b| b.pond());
        }
        if let Some(p) = put(Garden) {
            self.sub(p, g(Garden), |b| b.garden());
        }
        if let Some(p) = put(Tent) {
            self.sub(p, g(Tent) * if f.mini && g(House) > 0.5 { 0.8 } else { 1.0 }, |b| b.tent());
        }
        if let Some(p) = put(Stall) {
            self.sub(p, g(Stall), |b| b.stall());
        }
        if put(Lamps).is_some() {
            for q in [-0.80, -0.36, 0.28, 0.86] {
                let x = q * f.w * f.flip();
                self.sub((x, f.gy(x, 1.0)), g(Lamps), |b| b.lamp());
            }
        }
        if let Some(p) = put(Fountain) {
            self.sub(p, g(Fountain), |b| b.fountain());
        }
    }

    /// The rock: crisp plates, light from the side the light is on; roots and a few crystals in
    /// the project's colour under it.
    pub fn rock(&mut self, f: &Form) {
        let lx = self.l.dir2(self.ox, self.oy).0;
        let own = self.hue.0;
        let tone = |c: u32, d: f32| sunlit(self.l, mix(hx(c), own, 0.10), d);
        let rt = [tone(0x5a4e54, 0.20), tone(0x6e5e56, 0.40), tone(0x86725f, 0.62), tone(0xa08c76, 0.86)];
        let dark = tone(0x40383e, 0.10);
        let s = self.s;
        // (the plates keep a size one can see)
        let q = (7.0 * s).max(3.5);
        let (w, h) = (self.cv.w(), self.cv.h());
        for xx in ((self.ox - f.w * s) as i32).max(0)..=((self.ox + f.w * s) as i32).min(w - 1) {
            let x = (xx as f32 + 0.5 - self.ox) / s;
            if x.abs() >= f.w {
                continue;
            }
            let (top, bot) = (f.front(x), f.under(x));
            for yy in ((self.oy + top * s) as i32).max(0)..=((self.oy + bot * s) as i32).min(h - 1) {
                let (px, py) = (xx as f32 - self.ox, yy as f32 - self.oy);
                let (cx, cy) = ((px / q).floor() as i32, (py / (q * 0.8)).floor() as i32);
                let (mut best, mut next, mut id) = (f32::MAX, f32::MAX, (0, 0));
                for j in -1..=1 {
                    for i in -1..=1 {
                        let (gx, gy) = (cx + i, cy + j);
                        let (a, b) = (gx as f32 + h2(gx + f.own * 77, gy), gy as f32 + h2(gy + 131, gx + f.own * 77));
                        let d = (px / q - a).powi(2) + ((py / (q * 0.8) - b) * 1.15).powi(2);
                        if d < best {
                            (next, best, id) = (best, d, (gx, gy));
                        } else if d < next {
                            next = d;
                        }
                    }
                }
                let u = id.0 as f32 * q / (f.w * s);
                let dep = (py / s - top) / (bot - top).max(1.0);
                // how much this plate faces the light: its side of the rock, its height, its own tilt
                let k = 0.62 + u * lx.signum() * 0.42 * lx.abs().clamp(0.4, 1.0) - dep * 0.40 + (h2(id.0 + 9, id.1 + f.own) - 0.5) * 0.5;
                let tone = rt[((k * 4.0) as i32).clamp(0, 3) as usize];
                let edge = next.sqrt() - best.sqrt() < 0.10;
                let c = if edge { mix(tone, dark, 0.30) } else { tone };
                let c = if py / s - top < 5.0 { mix(c, dark, 0.5 * (1.0 - (py / s - top) / 5.0)) } else { c };
                self.raw(px / s, py / s, (px + 1.0) / s, (py + 1.0) / s, c, 1.0);
            }
        }
        // roots
        for j in 0..7 {
            let x = (-0.82 + 0.27 * j as f32 + 0.12 * h2(f.own, 50 + j)) * f.w;
            let n = (3.0 + 10.0 * h2(f.own, 60 + j)).min(f.under(x) * 0.8) as i32;
            for i in 0..n {
                let sway = ((i as f32 * 0.5 + j as f32).sin() * 0.8).round();
                let c = if i % 3 == 2 { 0x6cb04c } else { 0x4a7e3c };
                self.b(x + sway, f.front(x) + 2.0 + i as f32, x + sway + 1.0 + (i % 3 == 2) as i32 as f32, f.front(x) + 3.0 + i as f32, c, 0.8);
            }
        }
        if f.d > 12.0 {
            for j in 0..3 {
                let x = (-0.42 + 0.40 * j as f32 + 0.2 * (h2(f.own, 70 + j) - 0.5)) * f.w;
                let y = f.under(x) * 0.62;
                let lit = 0.25 + 0.5 * self.night();
                for (dx, h) in [(-2.0, 3.0), (0.0, 5.0), (2.0, 2.5)] {
                    let (c, d) = (mix(sunlit(self.l, self.hue.1, 1.0), self.hue.1, lit), mix(sunlit(self.l, self.hue.0, 0.7), self.hue.0, lit));
                    self.raw(x + dx - 1.0, y, x + dx, y + h, c, 1.0);
                    self.raw(x + dx, y, x + dx + 1.0, y + h * 0.8, d, 1.0);
                    self.raw(x + dx - 0.5, y, x + dx + 0.5, y + h + 1.0, d, 1.0);
                }
                if self.night() > 0.5 {
                    self.glow(x, y + 2.0, 10.0, self.hue.1, 0.22);
                }
            }
        }
    }

    /// The grass: its top seen a little from above, a bright rim, a fringe over the rock, blades
    /// and (`bloom`) flowers.
    fn grass(&mut self, f: &Form, bloom: f32) {
        let s = self.s;
        for xx in (-f.w * s) as i32..=(f.w * s) as i32 {
            let x = (xx as f32 + 0.5) / s;
            if x.abs() >= f.w {
                continue;
            }
            let (a, z) = (f.back(x), f.front(x));
            let n = ((z - a) * s).round().max(1.0) as i32;
            for j in 0..n {
                let v = j as f32 / n as f32;
                let tuft = h2((x / 3.0).floor() as i32 + f.own, (j as f32 / s / 1.5) as i32 + 7);
                let c = if j as f32 / s < 1.2 {
                    0xa2d872
                } else if tuft > 0.80 {
                    0x8cc45c
                } else if v < 0.5 {
                    0x78b650
                } else {
                    0x69a848
                };
                let (y0, x0) = (a + j as f32 / s, xx as f32 / s);
                self.b(x0, y0, x0 + 1.0 / s, y0 + 1.0 / s, c, 0.98);
            }
            let fringe = 2.0 + 2.6 * h2((x / 2.0).floor() as i32, f.own);
            self.b(xx as f32 / s, z, (xx + 1) as f32 / s, z + 1.2, 0x8ecb58, 1.0);
            self.b(xx as f32 / s, z + 1.2, (xx + 1) as f32 / s, z + 1.2 + fringe, 0x4f8a3c, 0.85);
        }
        let st = (2.3f32).max(1.6 / s);
        for j in 0..(f.w * 1.9 / st) as i32 {
            let x = -f.w * 0.95 + j as f32 * st;
            let (h, y) = (1.0 + 2.2 * h2(j, f.own + 3), f.back(x));
            self.b(x, y - h, x + 1.0, y + 0.5, if j % 2 == 0 { 0x6cb04c } else { 0x98d066 }, 1.0);
        }
        if bloom > 0.0 {
            for j in 0..(f.w * 0.42) as i32 {
                if h2(j, 91) > bloom {
                    continue;
                }
                let x = (h2(j, f.own + 40) * 1.8 - 0.9) * f.w;
                let y = f.gy(x, 0.15 + 0.8 * h2(j, f.own + 41));
                let c = if j % 3 == 0 { hx(0xf4f4fa) } else { self.hue.1 };
                self.b(x, y - 1.5, x + 1.0, y, 0x4f8a3c, 0.9);
                self.bc(x - 0.5, y - 3.0, x + 1.5, y - 1.2, c, 1.0);
            }
        }
    }

    fn tree(&mut self, kind: i32, r: f32) {
        match kind % 4 {
            1 => {
                // a fir
                self.b(-1.0, -4.0, 1.0, 1.0, 0x6a4a34, 0.6);
                let h = r * 2.9;
                for (i, c) in [0x2f6a58, 0x3c7e62, 0x4c946c].into_iter().enumerate() {
                    let i = i as f32;
                    let (y, w, n) = (-3.0 - i * h * 0.27, r * (0.95 - i * 0.22), h * 0.44);
                    let mut j = 0.0;
                    while j < n {
                        let q = w * (1.0 - j / n);
                        self.b(-q, y - j - 1.0, 0.0, y - j, c, 1.0);
                        self.b(0.0, y - j - 1.0, q, y - j, c, 0.55);
                        j += 1.0;
                    }
                }
            }
            2 => {
                // two slim ones
                for (x, q) in [(-r * 0.35, 1.0f32), (r * 0.45, 0.78)] {
                    self.b(x - 0.5, -r * 1.2 * q, x + 1.0, 1.0, 0xd8d4c8, 0.8);
                    self.leaves(&[(x, -r * 2.0 * q, r * 0.50 * q), (x, -r * 1.35 * q, r * 0.58 * q)], TEALS);
                }
            }
            _ => {
                self.b(-1.0, -r * 1.2, 1.0, 1.0, 0x6a4a34, 0.6);
                self.leaves(&[(0.0, -r * 1.7, r), (-r * 0.5, -r * 1.4, r * 0.7), (r * 0.55, -r * 1.45, r * 0.65)], GREENS);
            }
        }
    }
    fn blossom(&mut self, r: f32) {
        self.b(-1.0, -r * 1.2, 1.0, 1.0, 0x5a4648, 0.6);
        self.leaves(&[(0.0, -r * 1.7, r), (-r * 0.5, -r * 1.4, r * 0.7), (r * 0.55, -r * 1.45, r * 0.65)], BLOSSOM);
    }
    fn tent(&mut self) {
        let h = 11.0;
        let mut j = 0.0;
        while j < h {
            let q = (h - j) * 0.75;
            let (a, b) = (sunlit(self.l, self.hue.1, 1.0), sunlit(self.l, self.hue.0, 0.65));
            self.raw(-q, -j - 1.0, 0.5, -j, a, 1.0);
            self.raw(0.5, -j - 1.0, q, -j, b, 1.0);
            j += 1.0;
        }
        self.b(-0.5, -h - 2.0, 0.5, -h + 1.0, 0x6a4a34, 0.8);
        let c = mix(sunlit(self.l, hx(0x2a2430), 0.5), hx(0xf0eec0), self.night() * self.lit * 0.7);
        self.raw(-2.0, -4.0, 2.5, 0.0, c, 1.0);
        self.raw(-1.0, -6.0, 1.5, -4.0, c, 1.0);
    }
    /// Walls `c`, the light side and the shaded one.
    fn walls(&mut self, w: f32, h: f32, c: u32) {
        self.b(-w / 2.0, -h, 1.0, 1.0, c, 0.98);
        self.b(1.0, -h, w / 2.0, 1.0, c, 0.55);
        if self.fine() {
            for q in [-w / 2.0, w / 2.0 - 1.0] {
                self.b(q, -h, q + 1.0, 1.0, 0x7a5638, 0.6);
            }
            self.b(-w / 2.0, 0.0, w / 2.0, 1.0, 0x8a7c74, 0.6);
        }
    }
    fn door(&mut self, x: f32, h: f32) {
        self.b(x - 2.0, -h, x + 2.0, 1.0, 0x6a4630, 0.6);
        if self.s >= 1.0 {
            self.b(x + 0.6, -h / 2.0, x + 1.4, -h / 2.0 + 1.0, 0xd8d8d0, 0.9);
        }
    }
    /// Where a house's smoke comes out.
    pub fn flue(kind: i32) -> (f32, f32) {
        [(-5.0, -22.0), (4.0, -17.0), (-4.0, -27.0), (4.5, -20.0)][(kind % 4) as usize]
    }
    fn home(&mut self, kind: i32) {
        let (fx, fy) = Self::flue(kind);
        match kind % 4 {
            0 => {
                // the cottage
                self.b(fx - 2.0, fy, fx + 2.0, -12.0, 0x8a7468, 0.7);
                self.walls(20.0, 12.0, 0xf0e6d0);
                self.door(1.0, 7.0);
                self.window(-7.0, -9.0, 4.0, 4.0);
                self.window(4.5, -9.0, 4.0, 4.0);
                self.roof(-12.5, 12.5, -11.0, 10.0);
            }
            1 => {
                // a mushroom one lives in: the cap in the project's colour, pale spots
                self.b(fx - 1.5, fy, fx + 1.5, -10.0, 0x8a7468, 0.7);
                self.walls(13.0, 10.0, 0xf2ead8);
                self.door(0.0, 6.0);
                self.window(-5.2, -7.5, 3.0, 3.0);
                self.window(2.8, -7.5, 3.0, 3.0);
                let mut j = 0.0;
                while j < 10.0 {
                    let q = 12.0 * (1.0 - (j / 10.0f32).powi(2)).sqrt();
                    let c = mix(self.hue.0, self.hue.1, 0.2 + j * 0.06);
                    self.bc(-q, -9.0 - j, q * 0.2, -8.0 - j, c, 1.0);
                    self.bc(q * 0.2, -9.0 - j, q, -8.0 - j, c, 0.6);
                    j += 1.0;
                }
                for (x, y, r) in [(-6.0, -12.0, 1.8), (0.5, -15.5, 2.2), (6.0, -11.5, 1.6), (-1.5, -10.5, 1.2)] {
                    let c = sunlit(self.l, hx(0xf4f4fa), 0.95);
                    self.disc(x, y, r, 0.8, c, 1.0);
                }
            }
            2 => {
                // a narrow town house, its gable to the front
                self.b(fx - 1.5, fy, fx + 1.5, -16.0, 0x8a7468, 0.7);
                self.walls(13.0, 18.0, 0xdfe4ea);
                self.door(0.0, 6.5);
                for (x, y) in [(-4.8, -15.5), (1.8, -15.5), (-5.0, -8.5), (2.6, -8.5)] {
                    self.window(x, y, 2.6, 3.4);
                }
                self.roof(-8.5, 8.5, -17.0, 9.0);
            }
            _ => {
                // a roof down to the grass, a round window
                self.b(fx - 1.5, fy, fx + 1.5, -10.0, 0x8a7468, 0.7);
                let h = 20.0;
                let mut j = 0.0;
                while j < h {
                    let q = 11.0 * (1.0 - j / h);
                    let c = if j as i32 % 4 == 3 { mix(self.hue.0, [0.0; 3], 0.15) } else { mix(self.hue.0, self.hue.1, 0.4) };
                    self.bc(-q, -j - 1.0, 0.0, -j, c, 1.0);
                    self.bc(0.0, -j - 1.0, q, -j, c, 0.55);
                    let q = q - 3.0;
                    if q > 0.0 && j < 13.0 {
                        self.b(-q, -j - 1.0, 0.0, -j, 0xf0e6d0, 0.95);
                        self.b(0.0, -j - 1.0, q, -j, 0xf0e6d0, 0.6);
                    }
                    j += 1.0;
                }
                self.door(0.0, 6.0);
                let on = self.night() * self.lit;
                let c = mix(sunlit(self.l, hx(0x4a6a8a), 0.8), hx(0xf4f2cc), 0.12 + 0.88 * on);
                self.disc(0.0, -9.5, 2.0, 1.0, c, 1.0);
                if on > 0.5 {
                    self.glow(0.0, -9.5, 9.0, hx(0xf0eec0), 0.3);
                }
            }
        }
    }
    /// A round tower: half width `a` at the foot, `b` at the top.
    fn round(&mut self, a: f32, b: f32, h: f32, c: &dyn Fn(i32) -> Rgb) {
        let mut j = 0.0;
        while j < h {
            let w = a + (b - a) * j / h;
            let y0 = -j + if j == 0.0 { 1.0 } else { 0.0 };
            let c = c(j as i32);
            self.bc(-w, -j - 1.0, -w * 0.2, y0, c, 1.0);
            self.bc(-w * 0.2, -j - 1.0, w * 0.5, y0, c, 0.78);
            self.bc(w * 0.5, -j - 1.0, w, y0, c, 0.45);
            j += 1.0;
        }
    }
    /// The first landmark (a mill's sails are drawn live).
    fn mill(&mut self, kind: i32) {
        match kind {
            0 => {
                self.round(6.5, 4.5, 24.0, &|_| hx(0xe4dac4));
                self.roof(-6.5, 6.5, -23.0, 7.0);
                self.window(-2.0, -12.0, 3.0, 4.0);
                self.door(0.0, 6.0);
            }
            1 => {
                // an observatory
                self.round(8.5, 8.0, 13.0, &|_| hx(0xe6eaf0));
                self.b(-9.5, -14.0, 9.5, -12.5, 0x6a7080, 0.8);
                let mut j = 0.0;
                while j < 10.0 {
                    let q = 9.0 * (1.0 - (j / 10.0f32).powi(2)).sqrt();
                    let c = mix(self.hue.0, self.hue.1, 0.25 + j * 0.05);
                    self.bc(-q, -15.0 - j, q * 0.3, -14.0 - j, c, 1.0);
                    self.bc(q * 0.3, -15.0 - j, q, -14.0 - j, c, 0.55);
                    j += 1.0;
                }
                // the slit, and the telescope out of it
                self.b(1.0, -23.0, 3.5, -15.0, 0x202634, 0.8);
                for j in 0..10 {
                    let j = j as f32;
                    self.b(1.5 + j * 0.9, -20.0 - j * 0.9, 4.0 + j * 0.9, -18.0 - j * 0.9, if j as i32 % 4 == 3 { 0xd0d8e2 } else { 0x8a94a8 }, 0.95);
                }
                self.window(-5.0, -9.0, 3.0, 4.0);
                self.door(2.0, 6.5);
            }
            2 => {
                // a pagoda
                for (i, (w, y)) in [(8.0, 0.0), (6.5, -11.0), (5.0, -21.0)].into_iter().enumerate() {
                    self.b(-w, y - 7.0, 1.0, y + if i == 0 { 1.0 } else { 0.0 }, 0xe8e2d4, 0.95);
                    self.b(1.0, y - 7.0, w, y + if i == 0 { 1.0 } else { 0.0 }, 0xe8e2d4, 0.55);
                    self.window(-1.5, y - 5.5, 3.0, 3.5);
                    let e = w + 4.0;
                    for j in 0..4 {
                        let q = e - j as f32 * 1.6;
                        let c = mix(self.hue.0, self.hue.1, 0.15 + j as f32 * 0.15);
                        self.bc(-q, y - 8.0 - j as f32, 0.0, y - 7.0 - j as f32, c, 1.0);
                        self.bc(0.0, y - 8.0 - j as f32, q, y - 7.0 - j as f32, c, 0.6);
                    }
                    // (the eaves turn up)
                    self.bc(-e - 1.0, y - 9.5, -e + 1.0, y - 7.5, self.hue.1, 1.0);
                    self.bc(e - 1.0, y - 9.5, e + 1.0, y - 7.5, self.hue.1, 0.7);
                }
                self.b(-0.5, -38.0, 0.8, -32.0, 0xd0d8e2, 0.9);
            }
            _ => {
                // a glasshouse
                let lit = self.night();
                let glass = mix(sunlit(self.l, hx(0xbfe6ee), 0.95), hx(0xd8f4d8), lit * 0.75);
                let mut j = 0.0;
                while j < 17.0 {
                    let q = 12.0 * (1.0 - (j / 17.0f32).powf(2.2)).max(0.0).sqrt();
                    self.raw(-q, -j - 1.0, q, -j, glass, if j < 2.0 { 1.0 } else { 0.82 });
                    self.raw(q * 0.45, -j - 1.0, q, -j, sunlit(self.l, hx(0x7ab0c4), 0.6), 0.45);
                    j += 1.0;
                }
                for (x, r) in [(-6.5, 3.2), (0.0, 4.4), (6.0, 3.0)] {
                    self.leaves(&[(x, -r - 0.5, r)], TEALS);
                }
                self.bc(-4.5, -4.5, -3.0, -3.0, self.hue.1, 1.0);
                self.bc(2.5, -6.0, 4.0, -4.5, self.hue.1, 1.0);
                let c = sunlit(self.l, hx(0xf2f6fa), 0.95);
                for q in [-12.0, -6.0, 0.0, 6.0, 11.2] {
                    let h = 17.0 * (1.0 - (q / 12.2f32).powi(2)).max(0.0).powf(0.45);
                    self.raw(q, -h, q + 0.8, 1.0, c, 0.9);
                }
                self.raw(-11.5, -8.0, 11.5, -7.2, c, 0.8);
                self.bc(-13.0, -1.0, 13.0, 1.5, self.hue.0, 0.8);
                self.bc(-1.0, -20.0, 1.5, -16.5, self.hue.1, 1.0);
                if lit > 0.5 {
                    self.glow(0.0, -8.0, 22.0, hx(0xd0f0d0), 0.25);
                }
            }
        }
    }
    /// How high a landmark is, for what is strung to it.
    fn mill_top(kind: i32) -> f32 {
        [-21.0, -15.0, -28.0, -17.0][(kind % 4) as usize]
    }
    fn house_top(kind: i32) -> f32 {
        [-20.0, -17.0, -25.0, -19.0][(kind % 4) as usize]
    }
    /// The lantern room of the lighthouse, its middle.
    pub const LAMP: (f32, f32) = (0.0, -36.5);
    /// The second landmark (the lighthouse's beam and the clock's hands are drawn live).
    fn tower(&mut self, kind: i32) {
        match kind {
            0 => {
                let (a, b) = self.hue;
                self.round(6.0, 3.6, 33.0, &|j| if (j / 6) % 2 == 0 { hx(0xf4f0e8) } else { mix(a, b, 0.35) });
                self.door(0.0, 6.0);
                self.b(-5.5, -34.5, 5.5, -33.0, 0x4a4450, 0.8);
                let glass = mix(sunlit(self.l, hx(0xbfe6ee), 1.0), hx(0xfbfbe0), self.night());
                self.raw(-3.0, -39.5, 3.0, -34.5, glass, 1.0);
                self.roof(-4.8, 4.8, -39.0, 5.0);
                if self.night() > 0.5 {
                    self.glow(0.0, -37.0, 14.0, hx(0xf4f6d8), 0.5);
                }
            }
            1 => {
                // a clock tower
                self.b(-5.5, -28.0, 0.5, 1.0, 0xc8ced8, 0.95);
                self.b(0.5, -28.0, 5.5, 1.0, 0xc8ced8, 0.52);
                for y in [-11.0, -18.0] {
                    self.b(-6.0, y, 6.0, y + 1.0, 0x8a92a0, 0.8);
                }
                self.door(0.0, 6.5);
                self.window(-1.5, -16.0, 3.0, 4.0);
                let c = mix(sunlit(self.l, hx(0xfafaf4), 1.0), hx(0xf4f2d4), self.night());
                self.disc(0.0, -23.0, 4.2, 1.0, sunlit(self.l, hx(0x4a4c5a), 0.7), 1.0);
                self.disc(0.0, -23.0, 3.3, 1.0, c, 1.0);
                self.roof(-7.5, 7.5, -27.0, 12.0);
                if self.night() > 0.5 {
                    self.glow(0.0, -23.0, 12.0, hx(0xf0eec0), 0.35);
                }
            }
            _ => {
                // a very old tree, a little house in its branches
                self.b(-2.5, -17.0, 0.5, 1.0, 0x7a5a40, 0.9);
                self.b(0.5, -17.0, 2.5, 1.0, 0x7a5a40, 0.5);
                self.b(-4.0, -1.0, 4.0, 1.0, 0x7a5a40, 0.7);
                self.leaves(&[(-6.0, -24.0, 7.0), (6.0, -25.0, 7.0), (0.0, -31.0, 8.0)], TEALS);
                self.sub((0.5, -14.5), 0.62, |b| {
                    b.b(-9.0, 0.0, 9.0, 2.0, 0x6a4a34, 0.8);
                    b.walls(13.0, 9.0, 0xe8dcc0);
                    b.window(-2.0, -7.0, 4.0, 4.5);
                    b.roof(-9.0, 9.0, -8.0, 8.0);
                });
                for y in 0..6 {
                    self.b(3.5, -12.0 + 2.2 * y as f32, 6.5, -11.0 + 2.2 * y as f32, 0xa88458, 0.9);
                }
            }
        }
    }
    fn garden(&mut self) {
        // beds in rows, the crops coming up, a low fence behind
        for j in 0..4 {
            let x = -8.0 + j as f32 * 5.0;
            self.b(x, -6.0, x + 1.0, -2.0, 0xe4dcc8, 0.9);
        }
        self.b(-9.0, -5.0, 9.0, -4.2, 0xe4dcc8, 0.8);
        for r in 0..2 {
            let y = -2.0 + r as f32 * 2.6;
            self.b(-8.0 + r as f32, y, 7.0 + r as f32, y + 1.4, 0x5e4434, 0.7);
            for j in 0..5 {
                let x = -7.0 + r as f32 + j as f32 * 3.0;
                let c = if (j + r) % 3 == 0 { self.hue.1 } else { hx(0x8cd060) };
                self.bc(x, y - 1.6, x + 1.6, y + 0.4, c, 1.0);
            }
        }
    }
    fn stall(&mut self) {
        // a market stall: a striped awning, a counter
        self.b(-6.5, -9.0, -5.7, 1.0, 0x7a5a40, 0.8);
        self.b(5.7, -9.0, 6.5, 1.0, 0x7a5a40, 0.6);
        self.b(-6.0, -4.0, 6.0, 1.0, 0xa07a54, 0.8);
        self.b(-6.5, -4.6, 6.5, -3.6, 0xd0ac80, 1.0);
        for (j, c) in [0x8cd060, 0xd8c8f0, 0x8ad0e0, 0x8cd060].into_iter().enumerate() {
            let x = -4.8 + j as f32 * 2.6;
            self.b(x, -6.2, x + 1.8, -4.6, c, 0.95);
        }
        for j in 0..6 {
            let x = -7.5 + j as f32 * 2.5;
            let c = if j % 2 == 0 { mix(self.hue.0, self.hue.1, 0.6) } else { hx(0xf6f4fa) };
            self.bc(x + 0.5, -12.0, x + 2.5, -10.0, c, 1.0);
            self.bc(x, -10.0, x + 2.5, -8.4, c, 0.9);
            self.bc(x + 0.5, -8.4, x + 2.0, -7.6, c, 0.7);
        }
    }
    fn lamp(&mut self) {
        self.b(-0.5, -8.0, 0.5, 0.0, 0x3c4250, 0.8);
        let c = mix(sunlit(self.l, hx(0xdfeaf0), 0.9), hx(0xfafae4), self.night());
        self.raw(-1.2, -10.5, 1.2, -8.0, c, 1.0);
        self.b(-1.8, -11.3, 1.8, -10.5, 0x3c4250, 0.9);
        if self.night() > 0.5 {
            self.glow(0.0, -9.0, 8.0, hx(0xf2f2d0), 0.4);
        }
    }
    fn fountain(&mut self) {
        self.b(-5.5, -2.5, 5.5, 0.5, 0xc4ccd6, 0.8);
        self.b(-4.8, -3.0, 4.8, -1.6, 0x6ab8dc, 1.0);
        self.b(-0.8, -7.0, 0.8, -2.0, 0xd8dee6, 0.95);
        self.b(-2.6, -7.6, 2.6, -6.6, 0xd8dee6, 1.0);
    }
    fn pond(&mut self) {
        // (its fall over the edge is drawn live)
        let (a, b, c) = (sunlit(self.l, hx(0x9a9288), 0.8), sunlit(self.l, hx(0x4a9cc8), 0.95), sunlit(self.l, hx(0xa8e0f4), 1.0));
        self.disc(0.0, -0.6, 7.2, 0.36, a, 1.0);
        self.disc(0.0, -0.5, 6.0, 0.30, b, 1.0);
        self.raw(-3.5, -1.2, 0.5, -0.6, c, 1.0);
    }
    /// The jetty over the rim (its boat is drawn live).
    fn pier(&mut self, f: &Form, g: f32) {
        let d = f.flip();
        let (x0, x1) = (f.w * 0.86, f.w * 0.86 + 19.0 * g);
        let y = 1.0;
        let mut r = |a: f32, b: f32, y0: f32, y1: f32, c: u32, k: f32| self.b((a * d).min(b * d), y0, (a * d).max(b * d), y1, c, k);
        r(x0, x1, y, y + 1.6, 0xb08a60, 0.95);
        r(x0, x1, y + 1.6, y + 2.4, 0x6a4a34, 0.5);
        for j in 0..3 {
            let x = x0 + 4.0 + j as f32 * 6.0;
            if x < x1 {
                r(x, x + 1.0, y - 3.5, y + 5.0, 0x7a5a40, 0.7);
            }
        }
        let (c, (a, b)) = (sunlit(self.l, hx(0x7a5a40), 0.6), (x0 - 6.0, x0 + 11.0 * g));
        self.line((a * d, y + 9.0), (b * d, y + 2.0), 1.0, c, 1.0);
    }
    /// Where the jetty ends.
    pub fn berth(f: &Form) -> (f32, f32) {
        (f.flip() * (f.w * 0.86 + 19.0), 1.0)
    }
    /// A small rock under the rim, a rope ladder up to it, and later a tree and a bench on it.
    fn islet(&mut self, f: &Form, x: f32, g: f32, nook: f32) {
        let y = islet_y(f);
        let small = Form { w: 13.0, d: 10.0, own: f.own + 3, mini: true };
        let rope = sunlit(self.l, hx(0x8a7458), 0.7);
        let (a, b) = ((f.w * 0.90 * f.flip(), 2.0), (x - 5.0 * f.flip(), y - 2.0));
        self.line(a, (a.0 + (b.0 - a.0) * g, a.1 + (b.1 - a.1) * g), 0.8, rope, 1.0);
        let off = 4.0;
        self.line((a.0 + off, a.1), (a.0 + off + (b.0 - a.0) * g, a.1 + (b.1 - a.1) * g), 0.8, rope, 1.0);
        for j in 1..8 {
            let u = j as f32 / 8.0 * g;
            let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
            self.b(x, y, x + off, y + 0.8, 0xc0a078, 0.9);
        }
        self.sub((x, y), g, |q| {
            q.rock(&small);
            q.grass(&small, 0.6);
        });
        self.sub((x + 4.0 * f.flip(), y - 3.0), nook, |q| q.tree(f.tree() + 3, 5.5));
        self.sub((x - 5.0 * f.flip(), y - 0.5), nook, |q| {
            q.b(-3.0, -2.6, 3.0, -1.6, 0xb08a60, 1.0);
            q.b(-3.0, -5.0, 3.0, -4.0, 0xb08a60, 0.9);
            q.b(-2.5, -5.0, -1.7, 0.0, 0x6a4a34, 0.7);
            q.b(1.7, -5.0, 2.5, 0.0, 0x6a4a34, 0.7);
        });
    }
    /// Little flags in the project's colour, from the house to the landmark (and on to the tower).
    fn bunting(&mut self, f: &Form, g: f32, far: bool) {
        let (Some(h), Some(m)) = (f.place(House), f.place(Mill)) else { return };
        let mut pts = vec![(h.0, h.1 + Self::house_top(f.house())), (m.0, m.1 + Self::mill_top(f.mill()))];
        if far && let Some(t) = f.place(Tower) {
            pts.push((t.0, t.1 - 28.0));
        }
        let rope = sunlit(self.l, hx(0xe8e4dc), 0.8);
        for q in pts.windows(2) {
            let (a, b) = (q[0], q[1]);
            let d = (b.0 - a.0).abs();
            let sag = d * 0.16;
            self.rope(a, (a.0 + (b.0 - a.0) * g, a.1 + (b.1 - a.1) * g), sag * g, 0.6, rope, 0.8);
            let n = (d / 4.2).max(3.0) as i32;
            for j in 1..n {
                let u = j as f32 / n as f32;
                if u > g {
                    break;
                }
                let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u + sag * 4.0 * u * (1.0 - u));
                let c = if j % 2 == 0 { self.hue.1 } else { mix(self.hue.0, WHITE, 0.85) };
                self.bc(x - 1.2, y + 0.6, x + 1.4, y + 2.0, c, 1.0);
                self.bc(x - 0.5, y + 2.0, x + 0.7, y + 3.4, c, 0.9);
            }
        }
    }
}
