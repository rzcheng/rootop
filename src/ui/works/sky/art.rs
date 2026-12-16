//! What the skies share: a project's colours, lit boxes in HD px, a house, a tree, the amber
//! lantern of someone who waits, and a project's sign.

use super::{Frame, Out};
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, WHITE, hex as hx, mix};
use crate::ui::hd::px::{Light, Paint};
use crate::ui::hd::world;
use crate::ui::views::Pen;
use crate::ui::works::draw;
use ratatui::layout::Rect;

/// The colours, dark and light, of a [`Plot`](crate::ui::works::board::Plot)'s `hue`: its agents
/// have the same.
pub fn hue(i: u8) -> (Rgb, Rgb) {
    crate::ui::works::hues::pair(i)
}

/// Drawing in HD px (`u`) round a point; standard draws it at half that.
pub struct Art<'a> {
    pub cv: &'a mut Canvas,
    pub l: &'a Light,
    /// canvas px in a `u`
    pub s: f32,
    /// where (0, 0) is (canvas px)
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
    pub fn tree(&mut self, x: f32, y: f32, r: f32) {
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
}

/// How much a sign says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    /// two rows: the name and today's \u{2248}$, who works and what got finished (or who needs you)
    Full,
    /// one row: the name, and what got finished or who needs you
    #[allow(dead_code)] // (for a sky short of room)
    Slim,
}

impl Size {
    pub fn rows(self) -> i32 {
        if self == Size::Full { 2 } else { 1 }
    }
}

fn need(n: usize) -> String {
    format!("{n} need{} you", if n == 1 { "s" } else { "" })
}

/// The columns [`sign`] takes for plot `i`.
pub fn sign_w(f: &Frame, i: usize, size: Size) -> i32 {
    let g = &f.b.plots[i];
    let n = |s: &str| s.chars().count() as i32;
    let name = n(&g.name);
    let w = if size == Size::Full {
        24.max(name + n(&cost(f, i)) + 5)
    } else {
        name.min(16) + 5 + if g.waiting.is_empty() { n(&g.done.to_string()) + 1 } else { n(&need(g.waiting.len())) }
    };
    w.min(f.w - 2)
}

fn cost(f: &Frame, i: usize) -> String {
    f.b.plots[i].cost.filter(|_| f.show_cost).map_or(String::new(), crate::ui::works::board::money)
}

/// A project's sign: its middle at column `cx`, its first row `y` (moved sideways to stay in the
/// window), on two ropes from `from(x)` (std px; x too). A click on it picks who waits there
/// longest, else its first agent.
#[allow(clippy::too_many_arguments)]
pub fn sign(p: &mut Pen, cv: &mut Canvas, f: &Frame, i: usize, (cx, y): (i32, i32), from: &dyn Fn(f32) -> f32, size: Size, out: &mut Out) {
    let (g, k) = (&f.b.plots[i], f.k);
    let tint = hue(g.hue).1;
    let n = |s: &str| s.chars().count() as i32;
    let (wc, rows) = (sign_w(f, i, size), size.rows());
    let x = (cx - wc / 2).clamp(1, (f.w - wc - 1).max(1));
    for q in [x + 3, x + wc - 4] {
        for yy in (from((q * 2) as f32) * k as f32) as i32..y * 4 * k {
            for xx in q * 2 * k..q * 2 * k + (k + 1) / 2 {
                if cv.ok(xx, yy) {
                    cv.set(xx, yy, hx(0x5a4636));
                }
            }
        }
    }
    let (x0, y0, x1, y1) = (x * 2 * k, y * 4 * k, (x + wc) * 2 * k, (y + rows) * 4 * k);
    for yy in y0 - k..y1 + k {
        for xx in x0..x1 {
            if cv.ok(xx, yy) {
                let rim = yy < y0 || yy >= y1 || xx < x0 + k || xx >= x1 - k;
                let c = if rim { mix(hx(0x3a2a1e), tint, 0.45) } else { mix(cv.get(xx, yy), hx(0x1a1410), 0.88) };
                cv.set(xx, yy, c);
            }
        }
    }
    if y < 0 || y + rows > f.sky {
        return;
    }
    let (c0, r0, end) = (x as u16 + 2, y as u16, x + wc - 2);
    let name = |room: i32| crate::tokens::peek::one_line(&g.name, room.max(1) as usize);
    let ink = mix(tint, WHITE, 0.35);
    if size == Size::Full {
        let cost = cost(f, i);
        p.over(c0, r0, &name(wc - n(&cost) - 5), ink, true);
        p.over((end - n(&cost)) as u16, r0, &cost, draw::SEC, false);
        let a = format!("{} at work", g.work.len());
        p.over(c0, r0 + 1, &a, draw::SEC, false);
        if g.waiting.is_empty() {
            let s = format!("\u{2713}{} today", g.done);
            p.over((end - n(&s)) as u16, r0 + 1, &s, draw::DIM, false);
        } else {
            p.over(c0 + n(&a) as u16 + 2, r0 + 1, &need(g.waiting.len()), draw::AMBER, true);
        }
    } else {
        p.over(c0, r0, &name(g.name.chars().count().min(16) as i32), ink, true);
        let (s, c) = if g.waiting.is_empty() { (format!("\u{2713}{}", g.done), draw::SEC) } else { (need(g.waiting.len()), draw::AMBER) };
        p.over((end - n(&s)) as u16, r0, &s, c, !g.waiting.is_empty());
    }
    out.signs.push((Rect { x: x as u16, y: r0, width: wc as u16, height: rows as u16 }, i));
    if let Some(&who) = g.waiting.first().or(g.agents.first()) {
        out.hits.push((Rect { x: p.area.x + x as u16, y: p.area.y + r0, width: wc as u16, height: rows as u16 }, who));
    }
}
