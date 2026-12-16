//! The Great Tree: a bough for each project, a blossom for each turn finished today.

use super::art::{Art, Size, hue, sign};
use super::{Frame, Out};
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, WHITE, hex as hx, mix};
use crate::ui::hd::px::{Light, Paint, hs};
use crate::ui::pine::{self, Pad, Part};
use crate::ui::views::Pen;

/// Along a path of (x, y, width): its point and width at `u` (0..1), smoothly.
fn along(q: &[(f32, f32, f32)], u: f32) -> (f32, f32, f32) {
    let n = q.len() - 1;
    let f = (u * n as f32).clamp(0.0, n as f32 - 0.001);
    let (i, v) = (f as usize, f.fract());
    let g = |j: i32| q[(i as i32 + j).clamp(0, n as i32) as usize];
    let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
    let h =
        |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * v + (2.0 * a - 5.0 * b + 4.0 * c - d) * v * v + (3.0 * b - a - 3.0 * c + d) * v * v * v);
    (h(a.0, b.0, c.0, d.0), h(a.1, b.1, c.1, d.1), b.2 + (c.2 - b.2) * v)
}

/// A limb: bark lit from the upper left, grain along it.
fn limb(cv: &mut Canvas, l: &Light, q: &[(f32, f32, f32)], k: f32) {
    let len: f32 = q.windows(2).map(|s| (s[1].0 - s[0].0).hypot(s[1].1 - s[0].1)).sum();
    let n = (len * k * 2.0) as i32;
    for j in 0..=n {
        let u = j as f32 / n as f32;
        let (x, y, w) = along(q, u);
        let (x1, y1, _) = along(q, (u + 0.004).min(1.0));
        let (x0, y0, _) = along(q, (u - 0.004).max(0.0));
        let (dx, dy) = (x1 - x0, y1 - y0);
        let d = dx.hypot(dy).max(1e-4);
        let (nx, ny) = (-dy / d, dx / d);
        let hw = (w * k / 2.0).max(0.8);
        let m = (hw * 2.0).ceil() as i32;
        for i in -m..=m {
            let v = i as f32 / m as f32;
            let (px, py) = ((x * k + nx * hw * v).round() as i32, (y * k + ny * hw * v).round() as i32);
            let nz = (1.0 - v * v).max(0.0).sqrt();
            let diff = (v * (nx * -0.6 + ny * -0.7) + nz * 0.5).clamp(0.0, 1.0);
            let mut alb = hx(0x7a5a40);
            let grain = (v * hw * 0.9 + 1.3 * (u * len * 0.12).sin()).rem_euclid(4.0);
            if hw > 4.0 && grain < 1.0 && v.abs() < 0.85 {
                alb = mix(alb, hx(0x3a2618), 0.5);
            }
            if hw > 8.0 && diff < 0.35 && hs((px / 3) as f32, (py / 4) as f32) < 0.3 {
                alb = mix(alb, hx(0x6a8a4a), 0.4);
            }
            if cv.ok(px, py) {
                cv.set(px, py, l.sh(alb, (diff * 4.0).round() / 4.0));
            }
        }
    }
}

/// What the tree remembers between frames.
#[derive(Default)]
pub struct State {}

pub fn draw(p: &mut Pen, cv: &mut Canvas, f: &Frame, _st: &mut State, out: &mut Out) {
    let (b, l, k) = (f.b, f.l, f.k);
    let kf = k as f32;
    let (w, h) = (p.area.width as f32 * 2.0, f.ground as f32);
    // the old tree goes: the sky beside it, mirrored (a concept's shortcut)
    let seam = (w * 0.815 * kf) as i32;
    for y in 0..((h + 3.0) * kf) as i32 {
        for x in seam..cv.w {
            let c = cv.get((2 * seam - x).max(0), y);
            cv.set(x, y, c);
        }
    }
    let (ux, uy) = (w / 552.0, h / 180.0);
    let at_ = |x: f32, y: f32| (x * w, y * h);
    // the trunk and a bough for each project
    let n = b.plots.len().min(4);
    let homes = [(0.135, 0.36, 50.0, 15.0), (0.335, 0.22, 46.0, 14.0), (0.735, 0.50, 50.0, 15.0), (0.905, 0.30, 42.0, 13.0)];
    let base = 34.0 * uy.min(ux);
    let tp = |x: f32, y: f32, w_: f32| {
        let q = at_(x, y);
        (q.0, q.1, w_ * base / 34.0)
    };
    let boughs: [Vec<(f32, f32, f32)>; 4] = [
        vec![tp(0.498, 0.70, 17.0), tp(0.44, 0.58, 14.0), tp(0.33, 0.53, 10.0), tp(0.22, 0.50, 7.0), tp(0.135, 0.42, 4.0)],
        vec![tp(0.500, 0.48, 13.0), tp(0.45, 0.39, 10.0), tp(0.39, 0.34, 7.0), tp(0.335, 0.27, 4.0)],
        vec![tp(0.503, 0.74, 17.0), tp(0.56, 0.66, 13.0), tp(0.64, 0.63, 9.0), tp(0.735, 0.56, 4.0)],
        vec![tp(0.505, 0.55, 14.0), tp(0.58, 0.46, 11.0), tp(0.70, 0.40, 8.0), tp(0.82, 0.40, 6.0), tp(0.905, 0.35, 4.0)],
    ];
    let foot = h - 3.0;
    for q in boughs.iter().take(n) {
        limb(cv, l, q, kf);
    }
    let trunk = [
        (0.500 * w, foot + 1.0, base * 1.9),
        (0.500 * w, foot - h * 0.045, base * 1.22),
        (0.502 * w, h * 0.80, base),
        (0.494 * w, h * 0.62, base * 0.80),
        (0.504 * w, h * 0.44, base * 0.60),
        (0.512 * w, h * 0.28, base * 0.42),
        (0.508 * w, h * 0.14, base * 0.2),
    ];
    limb(cv, l, &trunk, kf);
    // the grass comes up over its foot
    for j in 0..(base * 2.0) as i32 {
        let x = 0.500 * w - base + j as f32;
        let t = 3.5 * hs(j as f32, 5.0);
        for yy in ((foot - t) * kf) as i32..((foot + 1.0) * kf) as i32 {
            for xx in (x * kf) as i32..((x + 1.0) * kf) as i32 {
                if cv.ok(xx, yy) {
                    cv.set(xx, yy, l.sh(if hs(j as f32, 2.0) < 0.3 { hx(0x7cb850) } else { hx(0x4f8a3c) }, 0.85));
                }
            }
        }
    }
    // the pads: the crown's own, then each project's
    let mut pads: Vec<(Pad, usize)> = vec![];
    let mut tuft = |cx: f32, cy: f32, rx: f32, ry: f32, own: usize| {
        for (dx, dy, fx, fy) in [(0.0, 0.0, 1.0, 1.0), (-0.66, 0.55, 0.52, 0.72), (0.62, 0.50, 0.56, 0.70)] {
            let pad = Pad { cx: (cx + dx * rx) * kf, cy: (cy + dy * ry) * kf, rx: rx * fx * kf, ry: ry * fy * kf };
            pads.push((pad, own));
        }
    };
    tuft(0.512 * w, 0.125 * h, 48.0 * ux, 15.0 * uy, 9);
    tuft(0.585 * w, 0.40 * h, 20.0 * ux, 8.0 * uy, 9);
    tuft(0.435 * w, 0.47 * h, 18.0 * ux, 7.0 * uy, 9);
    for (i, q) in homes.iter().enumerate().take(n) {
        tuft(q.0 * w, q.1 * h, q.2 * ux, q.3 * uy, i);
    }
    let m = &l.m;
    let night = m.night;
    let lv = |c: Rgb| mix(l.sh(c, 0.85), c, 0.55 - 0.25 * night);
    let hi = mix(lv(pine::PINE[4]), mix(m.key, WHITE, 0.3), 0.45);
    let only: Vec<Pad> = pads.iter().map(|q| q.0).collect();
    let cells = pine::cells(&only, 1.15 * kf, k == 1);
    for c in &cells {
        let own = pads[c.pad as usize].1;
        // (a project's pad leans a little to its colour)
        let tint = |q: Rgb| if own < 9 { mix(q, hue(b.plots[own].hue).0, 0.16) } else { q };
        let col = match c.part {
            Part::TopTuft if c.tip && night < 0.5 => hi,
            Part::TopTuft => lv(tint(pine::PINE[3])),
            Part::BotTuft => lv(tint(pine::PINE[0])),
            Part::Body if c.tip && night < 0.5 => hi,
            Part::Body => lv(tint(pine::PINE[c.tone.round().clamp(0.0, 4.0) as usize])),
        };
        let col = if c.rim && night > 0.0 { mix(col, hx(0x8fb4e8), 0.25 * night) } else { col };
        if cv.ok(c.x, c.y) {
            cv.set(c.x, c.y, col);
        }
    }
    // blossoms: more with every finished task, each in the project's colour
    let g = 4 * k;
    for c in &cells {
        let own = pads[c.pad as usize].1;
        if own >= 9 || c.part != Part::Body || c.v > 0.7 || c.x.rem_euclid(g) != 0 || c.y.rem_euclid(g) != 0 {
            continue;
        }
        let dens = (b.plots[own].done as f32 / 24.0).min(1.0).powf(0.8) * 0.72;
        if hs((c.x / g) as f32 * 1.7, (c.y / g) as f32 + 31.0) >= dens {
            continue;
        }
        let (jx, jy) = ((hs(c.x as f32, 3.0) * 3.0 * kf) as i32, (hs(c.y as f32, c.x as f32) * 3.0 * kf) as i32);
        let (x, y) = (c.x + jx, c.y + jy);
        let lit = (0.6 + c.tone * 0.12).min(1.0);
        let (a, d) = (mix(hue(b.plots[own].hue).1, WHITE, 0.30), mix(hue(b.plots[own].hue).0, hue(b.plots[own].hue).1, 0.55));
        let (a, d) = (mix(l.sh(a, lit), a, 0.35), mix(l.sh(d, lit), d, 0.35));
        let mut dot = |x: i32, y: i32, c: Rgb| {
            if cv.ok(x, y) {
                cv.set(x, y, c)
            }
        };
        if k == 2 {
            // (five round petals, shaded below, a pale heart)
            for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    if dx.abs() + dy.abs() <= 3 && !(dx == 0 && dy == 2) {
                        dot(x + dx, y + dy, if dy > 0 || (dx == 2 && dy == 0) { d } else { a });
                    }
                }
            }
            dot(x, y, l.sh(hx(0xfff6d8), 1.0));
            dot(x - 1, y, l.sh(hx(0xfff6d8), 1.0));
        } else {
            for (dx, dy, c) in [(0, 0, l.sh(hx(0xfff6d8), 1.0)), (-1, 0, a), (1, 0, d), (0, -1, a), (0, 1, d)] {
                dot(x + dx, y + dy, c);
            }
        }
    }
    for i in 0..n {
        let q = homes[i];
        let (cx, cy, rx, ry) = (q.0 * w, q.1 * h, q.2 * ux, q.3 * uy);
        // petals drift down while its agents work
        for j in 0..(b.plots[i].work.len() * 5) as i32 {
            let jf = j as f32;
            let u = ((f.t / 7.0 + hs(jf, i as f32 + 2.0) as f64).fract()) as f32;
            let x = cx - rx + 2.0 * rx * hs(jf, 8.0 + i as f32) + 7.0 * (u * 7.0 + jf).sin() + u * 12.0;
            let y = cy + ry + u * h * 0.30;
            let c = l.sh(mix(hue(b.plots[i].hue).1, WHITE, 0.35), 1.0);
            let (x, y) = ((x * kf) as i32, (y * kf) as i32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().take(2 * k as usize) {
                if cv.ok(x + dx, y + dy) {
                    cv.blend(x + dx, y + dy, c, (1.0 - u).min(0.9));
                }
            }
        }
        let sy = ((cy + ry * 1.1 + 11.0) / 4.0).ceil() as i32;
        sign(p, cv, f, i, ((cx / 2.0) as i32, sy), &|_| cy + ry * 0.85, Size::Full, out);
        if !b.plots[i].waiting.is_empty() {
            let mut a = Art { cv: &mut *cv, l, s: kf / 2.0 * 1.4, ox: (cx - rx * 0.92) * kf, oy: (cy + ry * 0.85) * kf, t: f.t, hue: hue(b.plots[i].hue) };
            a.lantern_at(0.0, 0.0);
        }
    }
}
