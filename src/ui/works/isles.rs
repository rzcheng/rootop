//! Concept (off unless ROOTOP_SKY is set): the sky's islands as the projects. Each grows with
//! what got finished there today; balloons bring finished work home.
//! Art is in HD px (`u`); standard draws it at half that.

use super::board::{Agent, Board, Doing, Prob};
use super::draw;
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, hex as hx, mix};
use crate::ui::hd::px::{Light, Paint, hs};
use crate::ui::hd::{rig, world};
use crate::ui::views::Pen;

pub fn mode() -> u8 {
    std::env::var("ROOTOP_SKY").ok().and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Each project's own colour (cool ones: warm stays with waiting).
pub(super) const HUES: [(u32, u32); 6] =
    [(0x2f8f86, 0x57c4b4), (0x6a58b8, 0x9a88e6), (0x3a72c0, 0x6ea8ee), (0xa8508a, 0xd884bc), (0x4c8a3c, 0x86c45e), (0x5a6c88, 0x92a6c4)];

/// the rock's underside at `x`
fn under(w: f32, x: f32) -> f32 {
    let u = x / w;
    let drip = 9.0 * (x * 0.33 + w).sin().max(0.0).powi(3) + 4.0 * (x * 0.9).sin().max(0.0).powi(4);
    (w * 0.62 * (1.0 - u * u).max(0.0).powf(1.3) + drip) * (1.0 - 0.15 * u.abs()) + 1.0
}

pub(super) struct Art<'a> {
    pub cv: &'a mut Canvas,
    pub l: &'a Light,
    pub s: f32,
    /// the ground's middle (canvas px)
    pub ox: f32,
    pub oy: f32,
    pub t: f64,
    pub hue: (Rgb, Rgb),
}

impl Art<'_> {
    pub fn raw(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, a: f32) {
        let (s, ox, oy) = (self.s, self.ox, self.oy);
        let (ax, ay) = ((ox + x0 * s).round() as i32, (oy + y0 * s).round() as i32);
        let (bx, by) = (((ox + x1 * s).round() as i32).max(ax + 1), ((oy + y1 * s).round() as i32).max(ay + 1));
        for y in ay..by {
            for x in ax..bx {
                if self.cv.ok(x, y) {
                    if a >= 1.0 { self.cv.set(x, y, c) } else { self.cv.blend(x, y, c, a) }
                }
            }
        }
    }
    /// a lit box: `d` how much it faces the light
    pub fn b(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: u32, d: f32) {
        let c = self.l.sh(hx(c), d);
        self.raw(x0, y0, x1, y1, c, 1.0);
    }
    pub fn night(&self) -> f32 {
        self.l.m.night
    }
    /// the grass at `x`
    fn gy(&self, w: f32, x: f32) -> f32 {
        -5.0 * (1.0 - (x / w).powi(2))
    }
    pub fn window(&mut self, x: f32, y: f32, w: f32, h: f32) {
        // (lit at night, a pale light: amber is for waiting)
        let c = mix(self.l.sh(hx(0x4a6a8a), 0.8), hx(0xf4f2cc), 0.15 + 0.85 * self.night());
        self.raw(x - 1.0, y - 1.0, x + w + 1.0, y + h + 1.0, self.l.sh(hx(0x5a4030), 0.5), 1.0);
        self.raw(x, y, x + w, y + h, c, 1.0);
        if self.s >= 1.0 {
            self.raw(x + w / 2.0 - 0.5, y, x + w / 2.0 + 0.5, y + h, self.l.sh(hx(0x5a4030), 0.5), 1.0);
        }
        if self.night() > 0.5 {
            for (g, a) in [(3.0, 0.16), (6.0, 0.08)] {
                self.raw(x - g, y - g, x + w + g, y + h + g, hx(0xf0eec0), a);
            }
        }
    }
    pub fn roof(&mut self, x0: f32, x1: f32, y: f32, h: f32) {
        let n = h as i32;
        for j in 0..n {
            let f = j as f32 / h;
            let (a, b) = (x0 + (x1 - x0) * 0.5 * f * 0.86, x1 - (x1 - x0) * 0.5 * f * 0.86);
            let c = if j % 3 == 2 { mix(self.hue.0, [0.0; 3], 0.18) } else { mix(self.hue.0, self.hue.1, 0.35) };
            let (l, r) = (self.l.sh(c, 0.95), self.l.sh(c, 0.5));
            let m = (a + b) / 2.0 + 1.0;
            self.raw(a, y - j as f32 - 1.0, m, y - j as f32, l, 1.0);
            self.raw(m, y - j as f32 - 1.0, b, y - j as f32, r, 1.0);
        }
    }
    pub fn house(&mut self, x: f32, y: f32, w: f32, h: f32, smoke: bool) {
        // (its feet go into the grass)
        self.b(x - w / 2.0 + w * 0.22 - 1.0, y - h - h * 0.8, x - w / 2.0 + w * 0.22 + 3.0, y - h, 0x8a7468, 0.7);
        self.b(x - w / 2.0, y - h, x + 1.0, y + 2.0, 0xe8dcc0, 0.95);
        self.b(x + 1.0, y - h, x + w / 2.0, y + 2.0, 0xe8dcc0, 0.55);
        for q in [x - w / 2.0, x + w / 2.0 - 1.0] {
            self.b(q, y - h, q + 1.0, y + 2.0, 0x7a5638, 0.6);
        }
        self.b(x - 1.5, y - 7.0, x + 3.5, y + 1.0, 0x6a4630, 0.6);
        self.window(x - w / 2.0 + 3.0, y - h + 3.0, 4.0, 4.0);
        if w > 18.0 {
            self.window(x + w / 2.0 - 7.0, y - h + 3.0, 4.0, 4.0);
        }
        self.roof(x - w / 2.0 - 2.5, x + w / 2.0 + 2.5, y - h + 1.0, h * 0.85);
        if smoke {
            for j in 0..4 {
                let u = ((self.t / 3.2 + j as f64 * 0.25 + x as f64 * 0.013).fract()) as f32;
                let (px, py) = (x - w / 2.0 + w * 0.22 + 1.0 + u * 5.0 + (u * 6.0).sin(), y - h * 1.8 - 2.0 - u * 16.0);
                let r = 1.0 + u * 2.0;
                let c = self.l.sh(hx(0xe8eef4), 0.9);
                self.raw(px - r, py - r, px + r, py + r, c, 0.75 * (1.0 - u));
            }
        }
    }
    fn tree(&mut self, x: f32, y: f32, r: f32) {
        self.b(x - 1.0, y - r * 1.2, x + 1.0, y + 1.0, 0x6a4a34, 0.6);
        let greens = [hx(0x5a9e44), hx(0x6cb04c), hx(0x80c056), hx(0x98d066)];
        let s = self.s;
        let (cx, cy, r) = (self.ox + x * s, self.oy + (y - r * 1.7) * s, r * s);
        let bx = (cx - r * 1.5, cy - r, cx + r * 1.5, cy + r);
        for (i, q) in [(cx, cy, r, 1u8), (cx - r * 0.5, cy + r * 0.3, r * 0.7, 1), (cx + r * 0.55, cy + r * 0.25, r * 0.65, 1)].into_iter().enumerate() {
            world::foliage_ball(self.cv, self.l, i, q, bx, &|h, _| greens[((h * 4.0) as usize).min(3)], false, 0.0, None);
        }
    }
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: Rgb) {
        let n = ((b.0 - a.0).hypot(b.1 - a.1) * 1.5).ceil().max(1.0) as i32;
        for j in 0..=n {
            let u = j as f32 / n as f32;
            let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
            self.raw(x - w / 2.0, y - w / 2.0, x + w / 2.0, y + w / 2.0, c, 1.0);
        }
    }
    fn mill(&mut self, x: f32, y: f32) {
        let h = 24.0;
        for j in 0..h as i32 {
            let w = 6.5 - 2.0 * j as f32 / h;
            self.b(x - w, y - j as f32 - 1.0, x + 1.0, y - j as f32 + if j == 0 { 2.0 } else { 0.0 }, 0xd8ccb4, 0.95);
            self.b(x + 1.0, y - j as f32 - 1.0, x + w, y - j as f32 + if j == 0 { 2.0 } else { 0.0 }, 0xd8ccb4, 0.5);
        }
        self.roof(x - 6.0, x + 6.0, y - h + 1.0, 7.0);
        self.window(x - 2.0, y - 12.0, 3.0, 4.0);
        let (cx, cy) = (x - 1.0, y - h + 2.0);
        for q in 0..4 {
            let a = (self.t * 0.7) as f32 + q as f32 * std::f32::consts::FRAC_PI_2 + x;
            let (sa, ca) = a.sin_cos();
            let wood = self.l.sh(hx(0x6a4a34), 0.7);
            let sail = self.l.sh(hx(0xf4efe0), 1.0);
            for j in 4..15 {
                let d = j as f32;
                for o in 0..4 {
                    let o = o as f32;
                    self.raw(cx + ca * d - sa * o - 0.5, cy + sa * d + ca * o - 0.5, cx + ca * d - sa * o + 0.5, cy + sa * d + ca * o + 0.5, sail, 1.0);
                }
            }
            self.line((cx, cy), (cx + ca * 15.0, cy + sa * 15.0), 1.0, wood);
        }
        self.b(cx - 1.0, cy - 1.0, cx + 1.0, cy + 1.0, 0x4a3424, 0.8);
    }
    fn lighthouse(&mut self, x: f32, y: f32) {
        let h = 38.0;
        for j in 0..h as i32 {
            let w = 6.0 - 2.4 * j as f32 / h;
            let c = if (j / 6) % 2 == 0 { hx(0xf0ece2) } else { mix(self.hue.0, self.hue.1, 0.4) };
            let y0 = y - j as f32;
            let (a, b) = (self.l.sh(c, 1.0), self.l.sh(c, 0.5));
            self.raw(x - w, y0 - 1.0, x + 1.0, y0 + if j == 0 { 2.0 } else { 0.0 }, a, 1.0);
            self.raw(x + 1.0, y0 - 1.0, x + w, y0 + if j == 0 { 2.0 } else { 0.0 }, b, 1.0);
        }
        let top = y - h;
        self.b(x - 5.5, top - 1.5, x + 5.5, top, 0x4a4450, 0.8);
        let glass = mix(self.l.sh(hx(0xbfe6ee), 1.0), hx(0xfbfbe0), self.night());
        self.raw(x - 3.0, top - 7.0, x + 3.0, top - 1.5, glass, 1.0);
        self.roof(x - 4.5, x + 4.5, top - 6.0, 5.0);
        if self.night() > 0.5 {
            // two pale beams, turning
            let a = (self.t * 0.5) as f32;
            for side in [-1.0f32, 1.0] {
                let len = 95.0 * (0.35 + 0.65 * a.cos().abs());
                for j in 0..len as i32 {
                    let d = j as f32;
                    let w = 1.0 + d * 0.11;
                    self.raw(x + side * (3.0 + d), top - 4.0 - w, x + side * (3.0 + d) + 1.0, top - 4.0 + w, hx(0xf4f6d8), 0.30 * (1.0 - d / len));
                }
            }
        }
        self.b(x - 1.5, y - 6.0, x + 2.0, y + 1.0, 0x5a4030, 0.6);
    }
    /// the rock, the grass, and what `stage` of growth put on it (0 bare .. 5 the lighthouse)
    fn island(&mut self, w: f32, stage: u8, smoke: bool) {
        let m = self.l.m;
        let dep = 0.10;
        let rt = [self.l.sh(hx(0x5a4e50), 0.2), self.l.sh(hx(0x7a6656), 0.45), self.l.sh(hx(0x94806a), 0.85)].map(|c| mix(c, m.haze, dep));
        let s = self.s;
        let (x0, x1) = ((self.ox - w * s) as i32, (self.ox + w * s) as i32);
        for xx in x0..=x1 {
            let u = (xx as f32 + 0.5 - self.ox) / (w * s);
            if u.abs() >= 1.0 {
                continue;
            }
            let xu = u * w;
            let top = self.gy(w, xu);
            let bot = under(w, xu);
            let fringe = 4.0 + 2.5 * hs((xu / 2.0).floor(), w);
            for yy in (self.oy + top * s) as i32..=(self.oy + bot * s) as i32 {
                let y = (yy as f32 - self.oy) / s;
                let d = y - top;
                let c = if d < 1.6 {
                    self.l.sh(hx(0x8cc85a), 1.0)
                } else if d < fringe {
                    self.l.sh(hx(0x4f8a3c), 0.85)
                } else {
                    let f = d / (bot - top).max(1.0);
                    // (stepped strata, the light from the left: wide facets, a few cracks)
                    let step = (y / 7.0 + hs((xu / 11.0).floor(), w) * 0.9).floor();
                    let j = hs((xu / 11.0).floor() + step * 7.0, w + 2.0);
                    let edge = u + (j - 0.5) * 0.34;
                    let k: i32 = if f > 0.80 {
                        0
                    } else if edge < -0.18 {
                        2
                    } else if edge < 0.42 {
                        1
                    } else {
                        0
                    };
                    let c = rt[k.clamp(0, 2) as usize];
                    if ((y + 3.0 * (xu * 0.08).sin()) / 5.0).floor() as i32 % 3 == 0 { mix(c, rt[0], 0.22) } else { c }
                };
                if self.cv.ok(xx, yy) {
                    self.cv.set(xx, yy, c);
                }
            }
        }
        // grass blades and flowers
        for j in 0..(w * 0.8) as i32 {
            let x = -w * 0.92 + j as f32 * 2.3;
            let h = 1.0 + 2.5 * hs(j as f32, 3.0);
            let y = self.gy(w, x);
            self.b(x, y - h, x + 1.0, y, if j % 2 == 0 { 0x6cb04c } else { 0x98d066 }, 1.0);
            if stage >= 1 && hs(j as f32, 9.0) > 0.72 {
                let c = if j % 3 == 0 { self.hue.1 } else { hx(0xf4f4fa) };
                let c = self.l.sh(c, 1.0);
                self.raw(x - 0.5, y - h - 1.5, x + 1.5, y - h + 0.5, c, 1.0);
            }
        }
        let at = |x: f32| -5.0 * (1.0 - (x / w).powi(2)) + 1.0;
        if stage == 0 {
            self.b(0.0, at(0.0) - 5.0, 1.0, at(0.0), 0x4f8a3c, 0.9);
            self.b(-3.0, at(0.0) - 7.0, 0.5, at(0.0) - 5.0, 0x8cc85a, 1.0);
            self.b(0.5, at(0.0) - 6.0, 4.0, at(0.0) - 4.0, 0x6cb04c, 0.9);
        }
        if stage == 1 {
            self.tree(-4.0, at(-4.0), 6.0);
            self.tree(w * 0.42, at(w * 0.42), 4.0);
        }
        if stage >= 2 {
            self.tree(-w * 0.74, at(-w * 0.74), if stage > 3 { 8.0 } else { 9.0 });
        }
        if stage == 2 {
            // a tent in the project's colour, and a little fire ring
            let (x, y) = (w * 0.12, at(w * 0.12));
            for j in 0..13 {
                let h = 13.0 - j as f32;
                let (a, b) = (self.l.sh(self.hue.1, 0.95), self.l.sh(self.hue.0, 0.6));
                self.raw(x - h * 0.85, y - j as f32 - 1.0, x, y - j as f32, a, 1.0);
                self.raw(x, y - j as f32 - 1.0, x + h * 0.85, y - j as f32, b, 1.0);
            }
            self.b(x - 2.0, y - 6.0, x + 1.5, y, 0x2a2430, 0.5);
            self.tree(w * 0.66, at(w * 0.66), 5.0);
        }
        if stage >= 3 {
            let hx0 = if stage == 3 { 0.0 } else { -w * 0.34 };
            self.house(hx0, at(hx0), 20.0, 12.0, smoke);
            for j in 0..5 {
                let x = hx0 + 14.0 + j as f32 * 4.0;
                self.b(x, at(x) - 4.0, x + 1.0, at(x) + 1.0, 0xd8c8a8, 0.9);
                if j < 4 {
                    self.b(x, at(x) - 3.0, x + 4.0, at(x) - 2.0, 0xd8c8a8, 0.8);
                }
            }
        }
        if stage == 3 {
            self.tree(w * 0.72, at(w * 0.72), 6.0);
        }
        if stage >= 4 {
            let x = if stage == 4 { w * 0.42 } else { w * 0.20 };
            self.mill(x, at(x));
        }
        if stage == 4 {
            self.tree(w * 0.78, at(w * 0.78), 5.0);
        }
        if stage >= 5 {
            self.lighthouse(w * 0.66, at(w * 0.66));
            // bunting from the house to the mill, in the project's colour
            let (a, b) = ((-w * 0.34, at(0.0) - 23.0), (w * 0.20 - 5.0, at(0.0) - 23.0));
            let n = 9;
            for j in 0..n {
                let u = j as f32 / n as f32;
                let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u + 14.0 * u * (1.0 - u));
                let c = if j % 2 == 0 { self.hue.1 } else { hx(0xf4f4fa) };
                let c = self.l.sh(c, 1.0);
                self.raw(x, y, x + 3.0, y + 2.0, c, 1.0);
                self.raw(x + 1.0, y + 2.0, x + 2.0, y + 3.5, c, 1.0);
            }
        }
    }
    /// someone here waits for you: an amber lantern on a post, blinking slowly
    fn lantern(&mut self, w: f32) {
        // (hung under the rim, clear of everything on top)
        let x = -w * 0.84;
        self.lantern_at(x, under(w, x) - 2.0);
    }
    /// (hung from (`x`, `y`))
    pub fn lantern_at(&mut self, x: f32, y: f32) {
        self.b(x - 0.5, y, x + 0.5, y + 10.0, 0x4a3424, 0.7);
        let (x, y) = (x - 4.0, y + 10.0);
        let on = if (self.t * 0.9).fract() < 0.6 { 1.0 } else { 0.55 };
        for (g, a) in [(11.0, 0.09), (7.0, 0.14), (4.0, 0.22)] {
            for yy in -(g as i32)..=g as i32 {
                let hw = (g * g - (yy * yy) as f32).sqrt();
                self.raw(x + 4.0 - hw, y + 5.0 + yy as f32, x + 4.0 + hw, y + 6.0 + yy as f32, draw::AMBER, a * on);
            }
        }
        self.b(x, y, x + 8.0, y + 2.0, 0x5a3a20, 0.8);
        self.raw(x + 0.5, y + 2.0, x + 7.5, y + 9.0, mix(hx(0x7a4a10), draw::AMBER, on), 1.0);
        self.raw(x + 2.5, y + 3.5, x + 5.5, y + 7.5, mix(draw::AMBER, [255.0; 3], 0.6 * on), 1.0);
        self.b(x, y + 9.0, x + 8.0, y + 10.5, 0x5a3a20, 0.6);
    }
    /// a crash here: its own raincloud
    fn rain(&mut self, w: f32) {
        let y = -54.0;
        for j in 0..30 {
            let u = ((self.t * 1.3 + hs(j as f32, 4.0) as f64).fract()) as f32;
            let x = -w * 0.5 + w * hs(j as f32, 8.0);
            self.raw(x - u * 3.0, y + 8.0 + u * 38.0, x - u * 3.0 + 1.0, y + 13.0 + u * 38.0, hx(0x4a62a8), 0.9);
        }
        for (dx, dy, r) in [(-18.0, 3.0, 8.0), (-7.0, -1.0, 11.0), (6.0, 0.0, 10.0), (17.0, 4.0, 7.0)] {
            let r: f32 = r;
            for yy in -(r as i32)..=r as i32 {
                let h = (r * r - (yy * yy) as f32).sqrt();
                if dy + yy as f32 > 8.0 {
                    continue;
                }
                let c = if (yy as f32) < -r * 0.3 {
                    hx(0x8a90a8)
                } else if (yy as f32) < r * 0.4 {
                    hx(0x686e88)
                } else {
                    hx(0x4c5068)
                };
                let c = mix(c, self.l.m.haze, 0.08);
                self.raw(dx - h, y + dy + yy as f32, dx + h, y + dy + yy as f32 + 1.0, c, 1.0);
            }
        }
    }
    /// finished work on its way home, at (0, 0) the basket's middle
    fn balloon(&mut self) {
        let (a, b) = self.hue;
        for yy in -32..=-6 {
            let v = (yy as f32 + 21.0) / 12.0;
            let r = if v < 0.25 { 11.5 * (1.0 - ((v - 0.25) / 1.25).powi(2)).max(0.0).sqrt() } else { 11.5 - (v - 0.25) * 8.2 };
            if r <= 0.5 {
                continue;
            }
            for xx in -(r as i32)..=r as i32 {
                let u = xx as f32 / r;
                let band = ((u.asin() / 0.52).floor() as i32).rem_euclid(2) == 0;
                let c = if band { mix(a, b, 0.45) } else { hx(0xf2eee4) };
                let lit = self.l.sh(c, (0.85 - u * 0.5 - (yy as f32 + 18.0) * 0.012).clamp(0.2, 1.1));
                self.raw(xx as f32, yy as f32, xx as f32 + 1.0, yy as f32 + 1.0, lit, 1.0);
            }
        }
        let rope = self.l.sh(hx(0x8a7458), 0.7);
        self.line((-3.5, -6.0), (-3.0, 0.0), 1.0, rope);
        self.line((3.5, -6.0), (3.0, 0.0), 1.0, rope);
        self.b(-4.0, 0.0, 4.0, 6.0, 0x9a6c42, 0.8);
        self.b(-4.0, 0.0, 4.0, 1.5, 0xc08c58, 1.0);
        self.b(-2.0, -3.0, 2.0, 0.0, 0xf0ead8, 1.0);
        self.raw(-0.5, -3.0, 0.5, 0.0, b, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn plate(p: &mut Pen, cv: &mut Canvas, k: i32, x: i32, y: i32, w: i32, rows: i32, edge: Rgb) {
    let (x0, y0, x1, y1) = (x * 2 * k, y * 4 * k, (x + w) * 2 * k, (y + rows) * 4 * k);
    for yy in y0 - k..y1 + k {
        for xx in x0..x1 {
            let rim = yy < y0 || yy >= y1 || xx < x0 + k || xx >= x1 - k;
            if cv.ok(xx, yy) {
                let c = if rim { mix(hx(0x3a2a1e), edge, 0.45) } else { mix(cv.get(xx, yy), hx(0x1a1410), 0.88) };
                cv.set(xx, yy, c);
            }
        }
    }
    let _ = p;
}

pub struct At {
    pub hour: f64,
    pub t: f64,
    pub k: i32,
    pub sky: i32,
    /// the grass line (std px)
    pub ground: i32,
}

/// The islands over the scene: `p` its cells, `cv` its picture, `right` the column the list and
/// the tree start at.
pub fn scene(p: &mut Pen, cv: &mut Canvas, b: &Board, at: &At, right: i32) {
    let m = mode();
    if m == 0 || m == 3 {
        return;
    }
    if m >= 4 {
        return super::rivals::scene(p, cv, b, at, right, m);
    }
    let (k, s) = (at.k, at.k as f32 / 2.0);
    let w = p.area.width as i32;
    let h = at.sky * 4;
    let light = Light::new(rig::rig(at.hour, 0.0, false), cv.w as f32, (h * k) as f32 * 0.6);
    let env = |n: &str| std::env::var(n).ok();
    let done: Vec<u32> = env("ROOTOP_SKY_DONE").map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or(vec![23, 12, 7, 3, 1, 0]);
    let n = b.groups.len().min(((right - 4) / 34).max(1) as usize);
    let hue = |i: usize| {
        let q = HUES[i % HUES.len()];
        (hx(q.0), hx(q.1))
    };
    let mut homes = vec![];
    for (i, g) in b.groups.iter().take(n).enumerate() {
        // (a big sky gets bigger islands)
        let g_ = if h > 130 && right > 170 {
            1.4
        } else if h > 100 {
            1.0
        } else {
            0.8
        };
        let u54 = 54.0f32;
        let half = u54 * g_ / 2.0;
        let x = (right * 2) as f32 * (i as f32 + 0.5) / n as f32;
        let y = h as f32 * if h > 130 { [0.33, 0.47, 0.30, 0.46][i % 4] } else { [0.40, 0.52][i % 2] };
        let d = done.get(i).copied().unwrap_or(0);
        let stage = match d {
            0 => 0,
            1..=2 => 1,
            3..=5 => 2,
            6..=9 => 3,
            10..=19 => 4,
            _ => 5,
        };
        let of: Vec<&Agent> = b.agents.iter().filter(|a| a.project == g.name).collect();
        let work = of.iter().filter(|a| matches!(a.doing, Doing::Work(_))).count();
        let crash = of.iter().any(|a| matches!(a.prob, Prob::Crashed(_))) || env("ROOTOP_SKY_CRASH").is_some_and(|v| v == i.to_string());
        let bob = ((at.t * 0.5 + i as f64 * 1.7).sin() * 0.9) as f32;
        let mut art = Art { cv: &mut *cv, l: &light, s: s * g_, ox: x * k as f32, oy: ((y + bob) * k as f32).round(), t: at.t, hue: hue(i) };
        art.island(u54, stage, work > 0);
        if g.waiting > 0 {
            art.lantern(u54);
        }
        if crash {
            art.rain(u54);
        }
        homes.push((g.name.clone(), x, y, half));
        // its sign, on two ropes
        let l2 = if g.waiting > 0 { format!("{} need{} you", g.waiting, if g.waiting == 1 { "s" } else { "" }) } else { String::new() };
        let done_s = format!("✓{d} today");
        let cost = g.cost.map_or(String::new(), super::board::money);
        let wc = 24.max(g.name.chars().count() as i32 + cost.len() as i32 + 4);
        let sx = ((x / 2.0).round() as i32 - wc / 2).clamp(1, w - wc - 1);
        let sy = ((y + half * 0.62 + 7.0) / 4.0).ceil() as i32 + 1;
        for q in [sx + 4, sx + wc - 5] {
            let ux = ((q * 2) as f32 - x) * 2.0 / g_;
            let from = y + under(u54, ux) * g_ / 2.0 - 1.0;
            for yy in (from * k as f32) as i32..sy * 4 * k {
                for xx in q * 2 * k..q * 2 * k + (k + 1) / 2 {
                    cv.set(xx, yy, hx(0x5a4636));
                }
            }
        }
        plate(p, cv, k, sx, sy, wc, 2, hue(i).1);
        let (c0, r0) = (sx as u16 + 2, sy as u16);
        p.over(c0, r0, &g.name, mix(hue(i).1, [255.0; 3], 0.35), true);
        p.over((sx + wc - 2 - cost.len() as i32) as u16, r0, &cost, draw::SEC, false);
        let x2 = c0 + {
            let a = format!("{work} at work");
            p.over(c0, r0 + 1, &a, draw::SEC, false);
            a.len() as u16
        };
        if l2.is_empty() {
            p.over((sx + wc - 2 - done_s.chars().count() as i32) as u16, r0 + 1, &done_s, draw::DIM, false);
        } else {
            p.over(x2 + 2, r0 + 1, &l2, draw::AMBER, true);
        }
    }
    if m == 2 {
        // finished work flying home: who, how far along, how long ago
        for (j, (name, pr, u, ago)) in
            [("Empty states", 1usize, 0.86f32, "2m"), ("Health check", 0, 0.62, "6m"), ("Seed handling", 2, 0.40, "now")].into_iter().enumerate()
        {
            let Some(&(_, hx1, hy1, half)) = homes.get(pr) else { continue };
            let side = 1.0;
            let x = hx1 + side * (half + 14.0 + (1.0 - u) * 16.0);
            let y = (h as f32 - 26.0) + (hy1 - 12.0 - (h as f32 - 26.0)) * u + (at.t * 0.8 + j as f64).sin() as f32;
            let mut art = Art { cv: &mut *cv, l: &light, s: s * 1.25, ox: x * k as f32, oy: y * k as f32, t: at.t, hue: hue(pr) };
            art.balloon();
            let txt = format!("✓ {name} · {ago}");
            let wc = txt.chars().count() as i32 + 2;
            let (sx, sy) = (((x / 2.0) as i32 - wc / 2).clamp(1, w - wc - 1), ((y + 5.0) / 4.0).ceil() as i32);
            for yy in sy * 4 * k..(sy + 1) * 4 * k {
                for xx in sx * 2 * k..(sx + wc) * 2 * k {
                    if cv.ok(xx, yy) {
                        cv.set(xx, yy, mix(cv.get(xx, yy), hx(0x1a1410), 0.82));
                    }
                }
            }
            p.over(sx as u16 + 1, sy as u16, &txt, draw::TXT, false);
        }
    }
}

#[cfg(test)]
mod sheet {
    use super::*;
    /// `SKY_OUT=dir cargo test --release isles_sheet -- --ignored`: the stages and the states.
    #[test]
    #[ignore]
    fn isles_sheet() {
        let dir = std::env::var("SKY_OUT").unwrap();
        for (look, k) in [("hd", 2), ("sd", 1)] {
            for (name, hour, cells) in [("stages", 13.0, 6), ("states", 13.0, 4), ("night", 22.5, 1)] {
                let (cw, ch) = (84 * k, 84 * k);
                let mut cv = Canvas::new(cw * cells, ch);
                let m = rig::rig(hour, 0.0, false);
                for y in 0..ch {
                    let u = y as f32 / ch as f32;
                    let c = mix(m.sky[1], m.sky[3], u * 0.8);
                    for x in 0..cw * cells {
                        cv.set(x, y, c);
                    }
                }
                let l = Light::new(m, (cw * cells) as f32, ch as f32 * 0.6);
                for i in 0..cells {
                    let hue = [2, 2, 2, 2, 2, 2][i as usize];
                    let mut a = Art {
                        cv: &mut cv,
                        l: &l,
                        s: k as f32 / 2.0 * 1.4,
                        ox: (cw * i + cw / 2) as f32,
                        oy: ch as f32 * 0.60,
                        t: 4.2,
                        hue: (hx(HUES[hue].0), hx(HUES[hue].1)),
                    };
                    match name {
                        "stages" => a.island(54.0, i as u8, i >= 3),
                        "night" => a.island(54.0, 5, true),
                        _ => {
                            a.island(54.0, 4, i == 0);
                            if i == 1 {
                                a.lantern(54.0);
                            }
                            if i == 2 {
                                a.rain(54.0);
                            }
                            if i == 3 {
                                let (ox, oy) = (a.ox, a.oy);
                                (a.ox, a.oy) = (ox + 6.0 * k as f32, oy - 24.0 * k as f32);
                                a.balloon();
                            }
                        }
                    }
                }
                let up = 8 / k;
                let mut rgb = vec![];
                for y in 0..cv.h * up {
                    for x in 0..cv.w * up {
                        rgb.extend(cv.px[((y / up) * cv.w + x / up) as usize].map(|v| v.clamp(0.0, 255.0) as u8));
                    }
                }
                crate::render::write_png(&format!("{dir}/{name}-{look}.png"), (cv.w * up) as usize, (cv.h * up) as usize, &rgb).unwrap();
            }
        }
    }
}
