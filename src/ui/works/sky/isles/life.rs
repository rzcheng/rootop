//! What moves on the islands, drawn every frame: who works there, smoke, sails, boats, water, the
//! lighthouse's beam; the lanterns of who waits, a crash's raincloud, and the balloons.

use super::brush::{Brush, Ink, ember, h2, sunlit};
use super::build::{Form, N, What};
use crate::ui::color::{Rgb, hex as hx, mix};
use crate::ui::hd::px::{WHITE, ease};
use crate::ui::works::draw::AMBER;
use std::f32::consts::{FRAC_PI_2, TAU};

/// What an island is up to (each eased, 0..1).
pub struct Now<'a> {
    pub grown: &'a [f32; N],
    /// someone works here
    pub work: f32,
    /// how far the mill has turned
    pub turn: f32,
    /// so many parcels on the grass
    pub parcels: f32,
    /// when the last one came (seconds ago)
    pub landed: f32,
}

/// What a sprout does all day.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job {
    Hammer,
    Water,
    Carry,
    Fish,
    Sweep,
    Read,
    /// waits for you
    Wave,
}
pub const JOBS: [Job; 6] = [Job::Carry, Job::Hammer, Job::Water, Job::Fish, Job::Sweep, Job::Read];

impl<T: Ink> Brush<'_, T> {
    fn dim(&self, c: u32, d: f32) -> Rgb {
        sunlit(self.l, hx(c), d)
    }
    /// Behind the island: the lighthouse's beams.
    pub fn beams(&mut self, f: &Form, n: &Now) {
        let g = n.grown[What::Tower as usize];
        if f.tower() != 0 || g < 0.9 || self.night() < 0.3 {
            return;
        }
        let Some((x, y)) = f.place(What::Tower) else { return };
        let a = self.t * 0.45;
        let y = y + Self::LAMP.1;
        for side in [0.0, std::f64::consts::PI] {
            let c = (a + side).cos() as f32;
            let len = 110.0 * c.abs();
            let st = (1.5 / self.s).max(1.0);
            let mut d = 3.0;
            while d < len {
                let w = 1.0 + d * 0.10;
                let x0 = x + c.signum() * d;
                self.raw(x0.min(x0 + st * c.signum()), y - w, x0.max(x0 + st * c.signum()), y + w, hx(0xf4f6d8), 0.34 * self.night() * (1.0 - d / len));
                d += st;
            }
        }
    }
    /// Over the island.
    pub fn alive(&mut self, f: &Form, n: &Now) {
        let t = self.t;
        let on = |w: What| f.place(w).filter(|_| n.grown[w as usize] > 0.9);
        if let Some((x, y)) = on(What::Pond) {
            self.fall(x, f.front(x).max(y), 30.0);
        }
        if let Some((x, y)) = on(What::Tree).zip(on(What::House)).filter(|_| on(What::Garden).is_some()).map(|(a, b)| ((a.0 + b.0) / 2.0 - 1.0, a.1)) {
            self.laundry(x, y);
        }
        for (w, kind, g) in [(What::House, f.house(), 1.0), (What::Annex, (f.house() + 1) % 4, 0.86)] {
            if let Some((x, y)) = on(w).filter(|_| n.work > 0.02) {
                let (a, b) = Self::flue(kind);
                self.smoke(x + a * g, y + b * g, n.work * if w == What::House { 1.0 } else { 0.7 });
            }
        }
        if let Some(p) = on(What::Mill).filter(|_| f.mill() == 0) {
            self.sub((p.0 - 1.0, p.1 - 22.0), 1.0, |b| b.sails(n.turn));
        }
        if let Some((x, y)) = on(What::Tower).filter(|_| f.tower() == 1) {
            let c = self.dim(0x2a2c3a, 0.6);
            for (a, len) in [(t * 0.10, 2.8), (t * 0.10 / 12.0 + 2.0, 1.9)] {
                let (s, q) = (a as f32).sin_cos();
                self.line((x, y - 23.0), (x + s * len, y - 23.0 - q * len), 0.7, c, 1.0);
            }
        }
        if on(What::Pier).is_some() {
            let (x, y) = Self::berth(f);
            let bob = ((t * 0.9).sin() * 1.1) as f32;
            self.sub((x - 5.0 * f.flip(), y + 5.0 + bob), 1.0, |b| b.boat(f.flip()));
        }
        if let Some((x, y)) = on(What::Fountain) {
            for j in 0..9 {
                let u = (t * 0.9 + j as f64 / 9.0).fract() as f32;
                let d = if j % 2 == 0 { 1.0 } else { -1.0 };
                let c = self.dim(0xc8ecfa, 1.1);
                self.raw(x + d * u * 4.5, y - 8.0 - 12.0 * u * (1.0 - u), x + d * u * 4.5 + 1.0, y - 7.0 - 12.0 * u * (1.0 - u), c, 0.9);
            }
        }
        if let Some((_, y)) = on(What::Airship) {
            let x = -0.50 * f.w * f.flip() + (t * 0.21).sin() as f32 * 3.0;
            let y = y - 42.0 + (t * 0.5).sin() as f32;
            let c = self.dim(0x8a7458, 0.7);
            self.line((x, y + 8.0), (-0.28 * f.w * f.flip(), f.back(0.28 * f.w)), 0.6, c, 0.8);
            self.sub((x, y), 1.0, |b| b.airship(f.flip()));
        }
        if on(What::Banner).is_some() {
            let x = if f.mini { 0.56 } else { 0.24 } * f.w * f.flip();
            let y = f.gy(x, 0.1);
            self.b(x - 0.5, y - 44.0, x + 0.7, y, 0xd8dee6, 0.8);
            for j in 0..20 {
                let u = j as f32 / 20.0;
                let w = (self.t * 2.2) as f32 - j as f32 * 0.42;
                let dy = w.sin() * 1.6 * u;
                let h = 6.0 * (1.0 - u * 0.75);
                let c = mix(self.hue.1, self.hue.0, 0.35 + 0.35 * w.cos());
                let q = if f.mini { 0.7 } else { 1.0 };
                self.bc(
                    x + j as f32 * f.flip() * q,
                    y - 43.0 + dy + (6.0 - h) / 2.0,
                    x + j as f32 * f.flip() * q + 1.0,
                    y - 43.0 + dy + (6.0 + h) / 2.0,
                    c,
                    1.0,
                );
            }
        }
        if n.parcels > 0.0 {
            self.pile(f.landing(), n.parcels);
        }
        if n.landed < 1.3 {
            let (x, y) = f.landing();
            let u = n.landed / 1.3;
            for j in 0..10 {
                let a = j as f32 / 10.0 * TAU + 0.3;
                let r = 4.0 + 15.0 * (1.0 - (1.0 - u).powi(2));
                let (px, py) = (x + a.cos() * r, y - 5.0 + a.sin() * r * 0.7 + 8.0 * u * u);
                let c = if j % 2 == 0 { self.hue.1 } else { WHITE };
                self.raw(px - 0.8, py - 0.8, px + 0.8, py + 0.8, c, 1.0 - u);
            }
        }
    }
    /// The parcels that wait to become something: a small pyramid.
    fn pile(&mut self, (x, y): (f32, f32), n: f32) {
        let all = n.ceil().min(10.0) as i32;
        let (mut row, mut at, mut left) = (0, 0, 4);
        for j in 0..all {
            let g = (n - j as f32).clamp(0.0, 1.0);
            let px = x + (at as f32 - (left - 1) as f32 / 2.0) * 4.4;
            let py = y - row as f32 * 3.6;
            // (each comes down its last bit)
            let drop = (1.0 - g) * 3.0;
            self.sub((px, py - drop), 0.4 + 0.6 * g, |b| b.parcel());
            at += 1;
            if at == left {
                (row, at, left) = (row + 1, 0, left - 1);
            }
        }
    }
    /// a parcel, its foot at (0, 0)
    fn parcel(&mut self) {
        self.b(-2.0, -3.6, 0.4, 0.0, 0xd8bc92, 0.95);
        self.b(0.4, -3.6, 2.0, 0.0, 0xd8bc92, 0.6);
        self.bc(-0.6, -3.6, 0.5, 0.0, self.hue.0, 1.0);
        if self.fine() {
            self.bc(-1.4, -4.4, 1.3, -3.4, self.hue.1, 1.0);
        }
    }
    fn smoke(&mut self, x: f32, y: f32, a: f32) {
        let c = self.dim(0xe8eef4, 0.9);
        for j in 0..4 {
            let u = ((self.t / 3.6 + j as f64 * 0.25 + x as f64 * 0.013).rem_euclid(1.0)) as f32;
            let (px, py) = (x + u * 6.0 + (u * 6.0).sin(), y - 1.0 - u * 15.0);
            self.disc(px, py, 1.1 + u * 2.4, 0.9, c, 0.75 * (1.0 - u) * a * (u * 8.0).min(1.0));
        }
    }
    fn sails(&mut self, turn: f32) {
        let (wood, sail) = (self.dim(0x6a4a34, 0.7), self.dim(0xf6f2e8, 1.0));
        for q in 0..4 {
            let (sa, ca) = (turn + q as f32 * FRAC_PI_2).sin_cos();
            let st = (0.9 / self.s).min(1.0);
            let mut d = 4.0;
            while d < 14.5 {
                let mut o = 0.0;
                while o < 4.0 {
                    let (x, y) = (ca * d - sa * o, sa * d + ca * o);
                    self.raw(x - 0.5, y - 0.5, x + 0.5, y + 0.5, sail, 1.0);
                    o += st;
                }
                d += st;
            }
            self.line((0.0, 0.0), (ca * 15.0, sa * 15.0), 1.0, wood, 1.0);
        }
        self.b(-1.0, -1.0, 1.0, 1.0, 0x4a3424, 0.8);
    }
    /// Water over the rim.
    fn fall(&mut self, x: f32, y: f32, h: f32) {
        let (a, b) = (self.dim(0x9adcf4, 1.05), self.dim(0xe8f8ff, 1.1));
        let st = (1.0 / self.s).max(1.0);
        let mut d = -1.0;
        while d < h {
            let u = (d / h).max(0.0);
            let w = 2.2 + u * 1.2;
            self.raw(x - w, y + d, x + w, y + d + st, a, 0.85 * (1.0 - u).powf(0.7));
            for q in [-1.2, 0.6] {
                if (d * 0.16 + q * 2.0 - self.t as f32 * 2.6).rem_euclid(1.6) < 0.7 {
                    self.raw(x + q, y + d, x + q + 0.9, y + d + st, b, 0.9 * (1.0 - u));
                }
            }
            d += st;
        }
        let m = self.dim(0xe8f4fc, 1.0);
        self.disc(x, y + h, 4.0 + (self.t * 1.7).sin() as f32 * 0.6, 0.5, m, 0.22);
    }
    fn laundry(&mut self, x: f32, y: f32) {
        let rope = self.dim(0xe8e4dc, 0.8);
        for q in [-6.5, 6.5] {
            self.b(x + q - 0.4, y - 8.0, x + q + 0.5, y + 1.0, 0x7a5a40, 0.7);
        }
        self.rope((x - 6.5, y - 8.0), (x + 6.5, y - 8.0), 0.7, 0.5, rope, 0.9);
        for (j, c) in [self.hue.1, hx(0xf4f4fa), self.hue.0].into_iter().enumerate() {
            let w = ((self.t * 1.7 + j as f64 * 0.9).sin() * 0.8) as f32;
            let q = x - 5.2 + j as f32 * 3.7;
            self.bc(q, y - 7.4, q + 2.8, y - 5.4, c, 1.0);
            self.bc(q + w * 0.5, y - 5.4, q + 2.8 + w * 0.5, y - 4.0, c, 0.9);
            self.bc(q + w, y - 4.0, q + 2.8 + w, y - 3.0, c, 0.8);
        }
    }
    /// A little ship of the air, tied up.
    fn boat(&mut self, d: f32) {
        for (w, y) in [(8.0, -2.0), (7.0, -1.0), (5.5, 0.0), (3.5, 1.0)] {
            self.b(-w, y, 0.0, y + 1.1, 0x8a5e40, 0.95);
            self.b(0.0, y, w, y + 1.1, 0x8a5e40, 0.6);
        }
        self.bc(-8.0, -2.6, 8.0, -1.8, self.hue.1, 1.0);
        self.b(-0.5, -15.0, 0.5, -2.0, 0x6a4a34, 0.8);
        let puff = (self.t * 0.8).sin() as f32 * 0.6;
        for j in 0..10 {
            let w = 1.5 + 5.5 * ((j as f32 + 1.0) / 11.0).sqrt() + puff * (j as f32 / 10.0);
            let c = if j == 6 || j == 7 { self.hue.0 } else { hx(0xf6f4ee) };
            let x = (0.5 * d, (0.5 + w) * d);
            self.bc(x.0.min(x.1), -14.5 + j as f32, x.0.max(x.1), -13.4 + j as f32, c, 0.95);
        }
        self.bc((0.5 * d).min(-3.0 * d), -16.5, (0.5 * d).max(-3.0 * d), -15.0, self.hue.1, 1.0);
    }
    fn airship(&mut self, d: f32) {
        for j in -5..=5 {
            let y = j as f32;
            let w = 13.0 * (1.0 - (y / 5.6).powi(2)).max(0.0).sqrt();
            let c = if (-1..=0).contains(&j) { hx(0xf4f2fa) } else { mix(self.hue.0, self.hue.1, 0.5) };
            self.bc(-w, y, w, y + 1.0, c, 0.95 - (y + 5.0) * 0.05);
        }
        let x = -13.0 * d;
        self.bc(x.min(x - 4.0 * d), -4.0, x.max(x - 4.0 * d), -0.5, self.hue.0, 0.9);
        self.bc(x.min(x - 4.0 * d), 1.0, x.max(x - 4.0 * d), 4.0, self.hue.0, 0.6);
        self.b(-4.0, 6.5, 4.0, 9.0, 0x8a5e40, 0.8);
        self.window(-2.5, 7.0, 1.5, 1.2);
        self.window(1.0, 7.0, 1.5, 1.2);
    }

    /// A sprout, its feet at (0, 0), about 10 u tall, `d` the way it faces.
    pub fn sprout(&mut self, job: Job, d: f32, seed: i32) {
        let t = self.t + h2(seed, 1) as f64 * 9.0;
        let hop = match job {
            Job::Carry => ((t * 5.0).sin().abs() * 1.1) as f32,
            Job::Wave => ((t * 4.4).sin().max(0.0) * 2.4) as f32,
            _ => 0.0,
        };
        let breath = if (t * 0.35).fract() < 0.5 { 0.0 } else { 0.5 };
        let (skin, dark) = (0xdcee9c, self.dim(0x2a3a20, 0.5));
        let y = -hop;
        // a round body, a soft rim so it stands out from the grass
        let tone = |c: u32, d: f32| ember(self.l.tone(hx(c), d, None), self.l.m.heat);
        let (rim, lit, low) = (self.dim(0x4a6a3c, 0.5), tone(skin, 0.8), tone(0xa8c474, 0.5));
        // (too small for a face: just a body, else there is more rim and eye than anything)
        let tiny = self.s < 0.75;
        if !tiny {
            self.disc(0.0, y - 3.2 + breath * 0.5, 4.0, 0.96 - breath * 0.08, rim, 1.0);
        }
        self.disc(0.0, y - 3.2 + breath * 0.5, 3.3, 0.96 - breath * 0.08, low, 1.0);
        self.disc(-0.5, y - 3.8 + breath * 0.5, 2.8, 0.92, lit, 1.0);
        // its scarf: the project's
        self.bc(-2.8, y - 2.2, 2.8, y - 1.2, self.hue.0, 1.0);
        self.bc(-2.6 * d - 0.6, y - 1.6, -2.6 * d + 0.7, y + 0.2, self.hue.0, 0.8);
        let blink = (t * 0.23).fract() < 0.03;
        if !blink && !tiny {
            for q in [-1.5, 1.1] {
                self.raw(q + d * 0.6 - 0.35, y - 4.3, q + d * 0.6 + 0.35, y - 3.2, dark, 1.0);
            }
        }
        let sway = ((t * 1.3).sin() * 0.7) as f32;
        self.b(-0.4, y - 8.2, 0.5, y - 6.0, 0x5a9e44, 0.9);
        let (la, lb) = (self.dim(0x86c85c, 0.9), self.dim(0x62a848, 0.8));
        self.disc(-1.9 + sway, y - 8.6, 2.0, 0.55, la, 1.0);
        self.disc(2.0 + sway, y - 9.0, 1.9, 0.55, lb, 1.0);
        let skin2 = self.dim(skin, 0.85);
        match job {
            Job::Hammer => {
                let u = (t * 1.5).fract() as f32;
                let a = if u < 0.55 { 1.2 - u * 0.3 } else { (1.2 - (u - 0.55) * 7.0).max(-0.35) };
                let (s, c) = a.sin_cos();
                let (hx0, hy) = (2.6 * d, -3.0);
                self.line((hx0, hy), (hx0 + c * 4.5 * d, hy - s * 4.5), 0.9, skin2, 1.0);
                self.b(hx0 + c * 5.0 * d - 1.3, hy - s * 5.0 - 1.3, hx0 + c * 5.0 * d + 1.3, hy - s * 5.0 + 1.0, 0x8a94a8, 1.0);
                self.b((5.0 * d).min(9.0 * d), -2.0, (5.0 * d).max(9.0 * d), 0.3, 0xb08a60, 0.9);
            }
            Job::Water => {
                self.b((2.5 * d).min(6.0 * d), -4.2, (2.5 * d).max(6.0 * d), -1.8, 0x8ab0c8, 0.95);
                for j in 0..4 {
                    let u = (t * 1.6 + j as f64 * 0.25).fract() as f32;
                    let c = self.dim(0xa8e0f4, 1.1);
                    self.raw((6.5 + u * 2.5) * d, -3.5 + u * 4.5, (6.5 + u * 2.5) * d + 0.8, -2.6 + u * 4.5, c, 0.9);
                }
            }
            Job::Carry => self.sub((0.0, y - 6.8), 1.1, |b| b.parcel()),
            Job::Fish => {
                let (a, b) = ((2.5 * d, -3.0), (11.0 * d, -8.0));
                let c = self.dim(0x8a6a48, 0.9);
                self.line(a, b, 0.8, c, 1.0);
                let dip = ((t * 0.7).sin() * 1.5) as f32;
                let c = self.dim(0xf0f0f0, 0.9);
                self.line(b, (b.0, b.1 + 17.0 + dip), 0.3, c, 0.5);
                self.bc(b.0 - 1.0, b.1 + 17.0 + dip, b.0 + 1.0, b.1 + 19.0 + dip, self.hue.1, 1.0);
            }
            Job::Sweep => {
                let q = ((t * 3.0).sin() * 2.0) as f32;
                let c = self.dim(0x8a6a48, 0.9);
                self.line((2.0 * d, -4.5), (5.0 * d + q, -0.5), 0.8, c, 1.0);
                self.b(5.0 * d + q - 1.5, -1.0, 5.0 * d + q + 1.5, 0.8, 0xd8cc98, 0.9);
            }
            Job::Read => {
                self.bc((1.8 * d).min(5.2 * d), -3.6, (1.8 * d).max(5.2 * d), -1.2, self.hue.1, 1.0);
                self.b((2.2 * d).min(4.8 * d), -3.2, (2.2 * d).max(4.8 * d), -1.6, 0xf6f6fa, 1.0);
            }
            Job::Wave => {
                let a = ((t * 6.0).sin() * 0.5 + 1.2) as f32;
                let (s, c) = a.sin_cos();
                self.line((2.6 * d, y - 3.4), (2.6 * d + c * 4.6 * d, y - 3.4 - s * 4.6), 1.1, skin2, 1.0);
            }
        }
    }

    /// Who waits for you: amber paper lanterns off a tall crook at the rim, one each (three at
    /// most), blinking slowly. `n`: how many (eased); `room`: how far up there is.
    pub fn lanterns(&mut self, f: &Form, n: f32, room: f32, calm: bool) {
        if n <= 0.01 {
            return;
        }
        let d = -f.flip();
        let up = n.min(1.0);
        let x0 = d * f.w * 0.95;
        let y0 = f.gy(x0, 0.5);
        let top = y0 - 33.0f32.min(room + y0) * up;
        // (by night in the light of its own lantern, or that would hang there on nothing)
        let c = mix(self.dim(0x4a3424, 0.7), hx(0x8a6a50), self.night() * 0.75);
        self.line((x0, y0), (x0, top + 3.0), 1.6, c, 1.0);
        let mut last = (x0, top + 3.0);
        for j in 1..=6 {
            let a = j as f32 / 6.0 * 2.2;
            let q = (x0 + d * (1.0 - a.cos()) * 5.0, top + 3.0 - a.sin() * 5.0);
            self.line(last, q, 1.4, c, 1.0);
            last = q;
        }
        // (on for most of a second and a half, then dimmer for a while; each island in its own time)
        let u = (self.t * 0.68 + f.own as f64 * 0.31).fract() as f32;
        let side = |v: f32| ease(v / 0.18);
        let on = if calm { 1.0 } else { 1.0 - 0.6 * side(u - 0.55) * side(1.0 - u) };
        for j in 0..3 {
            let g = (n - j as f32).clamp(0.0, 1.0);
            if g <= 0.01 {
                break;
            }
            let q = if j == 0 { 0.86 } else { 0.64 };
            let y = last.1 + [0.0, 16.5, 28.5][j as usize];
            self.line((last.0, y), (last.0, y + 3.0), 0.8, c, g);
            self.sub((last.0, y + 3.0), g * q, |b| b.lantern(on));
        }
    }
    /// a paper lantern hung from (0, 0), 14 wide
    pub fn lantern(&mut self, on: f32) {
        let y = 7.5;
        let halo = 0.6 + 0.4 * on;
        self.glow(0.0, y, 27.0, AMBER, 0.56 * halo);
        self.glow(0.0, y, 14.0, AMBER, 0.75 * halo);
        let dark = self.dim(0x5a3210, 0.6);
        self.disc(0.0, y, 8.2, 0.94, dark, 1.0);
        let body = mix(hx(0xb86a08), AMBER, on);
        self.disc(0.0, y, 7.2, 0.94, body, 1.0);
        self.disc(0.0, y, 4.6, 1.2, mix(body, hx(0xffc860), on), 1.0);
        self.disc(0.0, y, 2.4, 1.6, mix(body, hx(0xfff4d0), on * 0.9), 1.0);
        self.raw(-4.0, -0.6, 4.0, 1.2, dark, 1.0);
        self.raw(-4.0, 13.6, 4.0, 15.4, dark, 1.0);
        self.raw(-0.5, 15.4, 0.5, 18.5, mix(dark, AMBER, 0.6), 1.0);
    }

    /// A crash here: a small raincloud of its own, over the house.
    pub fn rain(&mut self, f: &Form, a: f32, high: f32) {
        if a <= 0.01 {
            return;
        }
        let keep = self.a;
        self.a *= a;
        let x = -f.w * 0.34 * f.flip() + (self.t * 0.4).sin() as f32 * 1.5;
        let y = -high + 11.0 - (1.0 - a) * 8.0;
        let drop = -y - 4.0;
        let c = hx(0x5a74b8);
        for j in 0..14 {
            let u = ((self.t * 1.1 + h2(j, 4) as f64).fract()) as f32;
            let px = x - 12.0 + 25.0 * h2(j, 8);
            self.raw(px - u * 3.0, y + 4.0 + u * drop, px - u * 3.0 + 0.9, y + 8.0 + u * drop, c, 0.75 * (1.0 - u * 0.5));
        }
        let m = self.l.m.haze;
        for (k, (c, up)) in [(0x545a74, 0.0), (0x70778f, 1.6), (0x949cb2, 3.4)].into_iter().enumerate() {
            let c = mix(sunlit(self.l, hx(c), 0.7), hx(c), 0.45);
            let c = mix(c, m, 0.06);
            let r = k as f32 * 1.5;
            for (dx, dy, q) in [(-11.0, 1.5, 5.5), (-4.0, -1.5, 7.5), (5.0, -0.5, 6.8), (12.0, 2.2, 4.6)] {
                self.disc(x + dx - r * 0.5, y + dy - up * 0.6, (q - r).max(1.0), 0.78, c, 1.0);
            }
        }
        self.a = keep;
    }

    /// Finished work on its way home: (0, 0) where the parcel's rope starts, the parcel `rope`
    /// under it (`held`: still there), the flame's breath `puff`.
    pub fn balloon(&mut self, rope: f32, held: bool) {
        let (a, b) = self.hue;
        let st = (1.0 / self.s).min(1.0);
        let dark = sunlit(self.l, mix(a, [0.0; 3], 0.5), 0.6);
        // (a dark rim, then the cloth)
        for pass in 0..2 {
            let grow = if pass == 0 { 0.9 } else { 0.0 };
            let mut y = -38.0f32 - grow;
            while y < -11.0 {
                let v = (y + 25.5) / 12.5;
                let r = if v < 0.25 { 12.0 * (1.0 - ((v - 0.25) / 1.25).powi(2)).max(0.0).sqrt() } else { 12.0 - (v - 0.25) * 8.6 };
                let r = r + grow;
                if r > 0.8 {
                    if pass == 0 {
                        self.raw(-r, y, r, y + st, dark, 1.0);
                    } else {
                        let mut x = -r;
                        while x < r {
                            let u = ((x + st / 2.0) / r).clamp(-1.0, 1.0);
                            let band = ((u.asin() / 0.52).floor() as i32).rem_euclid(2) == 0;
                            let c = if band { mix(a, b, 0.5) } else { hx(0xf6f2ec) };
                            let c = sunlit(self.l, c, (0.95 - u * 0.45 - (y + 22.0) * 0.012).clamp(0.25, 1.1));
                            self.raw(x, y, x + st, y + st, c, 1.0);
                            x += st;
                        }
                    }
                }
                y += st;
            }
        }
        let c = self.dim(0x6a5840, 0.7);
        self.line((-3.5, -11.0), (-3.0, -5.0), 0.7, c, 1.0);
        self.line((3.5, -11.0), (3.0, -5.0), 0.7, c, 1.0);
        self.b(-4.0, -5.0, 0.5, 0.0, 0xa87c50, 0.95);
        self.b(0.5, -5.0, 4.0, 0.0, 0xa87c50, 0.6);
        self.b(-4.5, -5.4, 4.5, -4.2, 0xd0a878, 1.0);
        if held {
            self.line((0.0, 0.0), (0.0, rope), 0.7, c, 1.0);
            self.sub((0.0, rope + 6.8), 1.9, |b| b.parcel());
        }
    }

    /// A whale of the clouds, its middle at (0, 0), about 60 u long, going to the right.
    pub fn whale(&mut self) {
        let t = self.t * 0.9;
        let (back, side, belly, dark) = (self.dim(0x4c6a98, 0.85), self.dim(0x6488b8, 0.85), self.dim(0xe4ecf6, 0.85), self.dim(0x2c3c5c, 0.6));
        let st = (1.0 / self.s).max(0.5);
        let mut x = -30.0f32;
        while x < 26.0 {
            // thick at the head, thin at the tail, the tail beating
            let u = (x + 30.0) / 56.0;
            let th = 10.5 * (u * 1.25).min(1.0).powf(1.4) * (1.0 - ((u - 0.72).max(0.0) / 0.28).powi(3)).max(0.0).sqrt() + 1.0;
            let cy = (t as f32 - (1.0 - u) * 1.4).sin() * 5.0 * (1.0 - u).powi(2) - (1.0 - u).powi(2) * 2.0;
            let mut y = -th;
            while y < th * 0.82 {
                let v = y / th;
                let c = if v < -0.45 {
                    back
                } else if v < 0.28 {
                    side
                } else if (x * 0.5).rem_euclid(2.0) < 0.6 && u > 0.5 {
                    mix(belly, side, 0.45)
                } else {
                    belly
                };
                self.raw(x, cy + y, x + st, cy + y + st, c, 1.0);
                y += st;
            }
            x += st;
        }
        // flukes, a fin, an eye that blinks, a mouth; a sprig on its back
        let cy = (t as f32 - 1.4).sin() * 5.0 - 2.0;
        let beat = (t as f32 - 1.9).sin() * 2.5;
        for j in 0..9 {
            let j = j as f32;
            self.raw(-31.0 - j * 0.9, cy - j * 0.8 + beat * j / 9.0, -27.5 - j * 0.8, cy - j * 0.8 + 2.4 + beat * j / 9.0, back, 1.0);
            self.raw(-31.0 - j * 0.7, cy + j * 0.4 + beat * j / 9.0, -27.5 - j * 0.7, cy + j * 0.4 + 1.8 + beat * j / 9.0, side, 1.0);
        }
        let flap = (t as f32 * 0.8).sin() * 2.0;
        for j in 0..9 {
            let j = j as f32;
            self.raw(7.0 - j * 1.2, 4.0 + j * (0.9 + flap * 0.12), 12.0 - j * 1.0, 5.4 + j * (0.9 + flap * 0.12), back, 1.0);
        }
        if (self.t * 0.21).fract() > 0.04 {
            self.raw(17.0, -1.6, 18.6, 0.4, dark, 1.0);
            self.raw(17.0, -1.6, 17.7, -0.9, belly, 1.0);
        }
        self.line((19.5, 3.0), (25.0, 2.0), 0.7, dark, 0.8);
        self.b(2.5, -13.5, 3.5, -10.0, 0x5a9e44, 0.9);
        let (la, lb) = (self.dim(0x86c85c, 0.9), self.dim(0x62a848, 0.8));
        self.disc(0.8, -14.0, 2.6, 0.5, la, 1.0);
        self.disc(5.3, -14.6, 2.5, 0.5, lb, 1.0);
        // now and then it blows
        let u = (self.t / 11.0).fract() as f32 * 6.0;
        if u < 1.0 {
            let c = self.dim(0xe8f8ff, 1.0);
            for j in 0..7 {
                let d = (j as f32 - 3.0) * 1.5 * u;
                self.raw(12.0 + d, -11.0 - 11.0 * u * (1.6 - u) + d.abs() * u, 13.2 + d, -9.8 - 11.0 * u * (1.6 - u) + d.abs() * u, c, 0.9 * (1.0 - u));
            }
        }
    }

    /// a far bird, its wings at `flap` (-1..1)
    pub fn bird(&mut self, flap: f32) {
        let c = mix(self.dim(0x3a4660, 0.7), self.l.m.haze, 0.25);
        self.line((-3.5, -flap * 1.8), (0.0, 0.0), 0.9, c, 0.9);
        self.line((3.5, -flap * 1.8), (0.0, 0.0), 0.9, c, 0.9);
    }
}
