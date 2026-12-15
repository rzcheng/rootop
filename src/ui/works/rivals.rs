//! Concept (off unless ROOTOP_SKY is 4 or 5): the islands' two rivals. 4: the Great Tree, a
//! bough for each project, a blossom for each finished task. 5: the Sky Railway, a train for
//! each project, a parcel at its station for each finished task.

use super::board::{Agent, Board, Doing, Group};
use super::draw;
use super::isles::{Art, At, HUES, plate};
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, WHITE, hex as hx, mix};
use crate::ui::hd::px::{Light, Paint, hs};
use crate::ui::hd::rig;
use crate::ui::pine::{self, Pad, Part};
use crate::ui::views::Pen;

fn hue(i: usize) -> (Rgb, Rgb) {
    let q = HUES[i % HUES.len()];
    (hx(q.0), hx(q.1))
}

fn done(i: usize) -> u32 {
    let v: Vec<u32> = std::env::var("ROOTOP_SKY_DONE").ok().map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or(vec![23, 12, 7, 3, 1, 0]);
    v.get(i).copied().unwrap_or(0)
}

fn at_work(b: &Board, g: &Group) -> usize {
    let of: Vec<&Agent> = b.agents.iter().filter(|a| a.project == g.name).collect();
    of.iter().filter(|a| matches!(a.doing, Doing::Work(_))).count()
}

/// A project's sign, its middle at column `cx`, its first row `sy`, on two ropes from `from(x)`
/// (std px).
#[allow(clippy::too_many_arguments)]
fn sign(p: &mut Pen, cv: &mut Canvas, k: i32, b: &Board, i: usize, cx: i32, sy: i32, from: &dyn Fn(f32) -> f32) {
    let g = &b.groups[i];
    let w = p.area.width as i32;
    let cost = g.cost.map_or(String::new(), super::board::money);
    let wc = 24.max(g.name.chars().count() as i32 + cost.len() as i32 + 4);
    let sx = (cx - wc / 2).clamp(1, w - wc - 1);
    for q in [sx + 4, sx + wc - 5] {
        for yy in (from((q * 2) as f32) * k as f32) as i32..sy * 4 * k {
            for xx in q * 2 * k..q * 2 * k + (k + 1) / 2 {
                cv.set(xx, yy, hx(0x5a4636));
            }
        }
    }
    plate(p, cv, k, sx, sy, wc, 2, hue(i).1);
    let (c0, r0) = (sx as u16 + 2, sy as u16);
    p.over(c0, r0, &g.name, mix(hue(i).1, WHITE, 0.35), true);
    p.over((sx + wc - 2 - cost.len() as i32) as u16, r0, &cost, draw::SEC, false);
    let a = format!("{} at work", at_work(b, g));
    p.over(c0, r0 + 1, &a, draw::SEC, false);
    if g.waiting > 0 {
        let s = format!("{} need{} you", g.waiting, if g.waiting == 1 { "s" } else { "" });
        p.over(c0 + a.len() as u16 + 2, r0 + 1, &s, draw::AMBER, true);
    } else {
        let s = format!("✓{} today", done(i));
        p.over((sx + wc - 2 - s.chars().count() as i32) as u16, r0 + 1, &s, draw::DIM, false);
    }
}

pub fn scene(p: &mut Pen, cv: &mut Canvas, b: &Board, at: &At, right: i32, m: u8) {
    let light = Light::new(rig::rig(at.hour, 0.0, false), cv.w as f32, (at.sky * 4 * at.k) as f32 * 0.6);
    if m == 4 { tree(p, cv, b, at, &light) } else { railway(p, cv, b, at, right, &light) }
}

// ---------------------------------------------------------------- the Great Tree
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

fn tree(p: &mut Pen, cv: &mut Canvas, b: &Board, at: &At, l: &Light) {
    let k = at.k;
    let kf = k as f32;
    let (w, h) = (p.area.width as f32 * 2.0, at.ground as f32);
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
    let n = b.groups.len().min(4);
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
        let tint = |q: Rgb| if own < 9 { mix(q, hue(own).0, 0.16) } else { q };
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
        let dens = (done(own) as f32 / 24.0).min(1.0).powf(0.8) * 0.72;
        if hs((c.x / g) as f32 * 1.7, (c.y / g) as f32 + 31.0) >= dens {
            continue;
        }
        let (jx, jy) = ((hs(c.x as f32, 3.0) * 3.0 * kf) as i32, (hs(c.y as f32, c.x as f32) * 3.0 * kf) as i32);
        let (x, y) = (c.x + jx, c.y + jy);
        let lit = (0.6 + c.tone * 0.12).min(1.0);
        let (a, d) = (mix(hue(own).1, WHITE, 0.30), mix(hue(own).0, hue(own).1, 0.55));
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
        for j in 0..(at_work(b, &b.groups[i]) * 5) as i32 {
            let jf = j as f32;
            let u = ((at.t / 7.0 + hs(jf, i as f32 + 2.0) as f64).fract()) as f32;
            let x = cx - rx + 2.0 * rx * hs(jf, 8.0 + i as f32) + 7.0 * (u * 7.0 + jf).sin() + u * 12.0;
            let y = cy + ry + u * h * 0.30;
            let c = l.sh(mix(hue(i).1, WHITE, 0.35), 1.0);
            let (x, y) = ((x * kf) as i32, (y * kf) as i32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().take(2 * k as usize) {
                if cv.ok(x + dx, y + dy) {
                    cv.blend(x + dx, y + dy, c, (1.0 - u).min(0.9));
                }
            }
        }
        let sy = ((cy + ry * 1.1 + 11.0) / 4.0).ceil() as i32;
        sign(p, cv, k, b, i, (cx / 2.0) as i32, sy, &|_| cy + ry * 0.85);
        if b.groups[i].waiting > 0 {
            let mut a = Art { cv: &mut *cv, l, s: kf / 2.0 * 1.4, ox: (cx - rx * 0.92) * kf, oy: (cy + ry * 0.85) * kf, t: at.t, hue: hue(i) };
            a.lantern_at(0.0, 0.0);
        }
    }
}

// ---------------------------------------------------------------- the Sky Railway
fn wheels(a: &mut Art, xs: &[f32], r: f32, turn: f32) {
    for &x in xs {
        for yy in -(r as i32)..=r as i32 {
            let hw = (r * r - (yy * yy) as f32).max(0.0).sqrt();
            a.b(x - hw, yy as f32 - r, x + hw, yy as f32 - r + 1.0, 0x3a3440, 0.7);
        }
        let (s, c) = turn.sin_cos();
        a.b(x + c * r * 0.5 - 0.7, -r + s * r * 0.5 - 0.7, x + c * r * 0.5 + 0.7, -r + s * r * 0.5 + 0.7, 0xb8b0a8, 1.0);
    }
}

/// The engine, nose to the right (`d` 1) or the left (-1).
fn engine(a: &mut Art, d: f32, run: bool) {
    let f = |a: &mut Art, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, li: f32| {
        let (p, q) = if d > 0.0 { (x0, x1) } else { (-x1, -x0) };
        let c = a.l.sh(c, li);
        a.raw(p, y0, q, y1, c, 1.0);
    };
    let (dk, lt) = a.hue;
    let body = mix(dk, lt, 0.5);
    f(a, -15.0, -7.0, 15.0, -4.5, hx(0x4a4450), 0.8);
    for j in 0..10 {
        let y = -16.0 + j as f32;
        f(a, -4.0, y, 13.0, y + 1.0, body, 1.05 - j as f32 * 0.075);
    }
    f(a, 12.0, -15.0, 15.0, -8.0, hx(0x54505c), 0.9);
    f(a, 2.0, -16.0, 3.0, -6.0, hx(0xf0ece2), 0.9);
    f(a, 8.0, -16.0, 9.0, -6.0, hx(0xf0ece2), 0.9);
    // the cab, its roof, the chimney and the dome
    f(a, -14.0, -22.0, -4.0, -6.0, body, 0.75);
    f(a, -16.0, -24.5, -2.0, -22.0, dk, 0.9);
    f(a, 7.0, -23.0, 11.0, -16.0, hx(0x54505c), 0.8);
    f(a, 6.0, -24.5, 12.0, -22.5, hx(0x6a6470), 0.95);
    f(a, 0.0, -18.5, 5.0, -16.0, hx(0xd8c8a0), 1.0);
    f(a, 14.0, -5.5, 18.0, -2.5, hx(0x6a6470), 0.8);
    let x = if d > 0.0 { -12.0 } else { 7.0 };
    a.window(x, -19.0, 5.0, 5.0);
    let turn = if run { (a.t * 3.0) as f32 * d } else { 0.6 };
    wheels(a, &[-10.0, 1.0, 9.0], 3.4, turn);
    let n = if run { 6 } else { 2 };
    for j in 0..n {
        let u = ((a.t / 3.4 + j as f64 / n as f64).fract()) as f32;
        let (x, y) = (9.0 * d - d * u * if run { 30.0 } else { 4.0 }, -27.0 - u * 15.0 + (u * 8.0).sin());
        let r = 1.8 + u * 4.0;
        let c = a.l.sh(hx(0xf2f5fa), 0.95);
        for yy in -(r as i32)..=r as i32 {
            let hw = (r * r - (yy * yy) as f32).max(0.0).sqrt();
            a.raw(x - hw, y + yy as f32, x + hw, y + yy as f32 + 1.0, c, 0.85 * (1.0 - u * 0.8));
        }
    }
}

/// One carriage, a little sprout at its window.
fn carriage(a: &mut Art, i: usize, run: bool, d: f32) {
    let (dk, lt) = a.hue;
    let (c0, c1) = (a.l.sh(mix(dk, lt, 0.35), 0.85), a.l.sh(hx(0xeee4cc), 0.95));
    a.b(-12.0, -6.5, 12.0, -4.5, 0x4a4450, 0.8);
    a.raw(-11.0, -11.0, 11.0, -6.0, c0, 1.0);
    a.raw(-11.0, -19.0, 11.0, -11.0, c1, 1.0);
    let r = a.l.sh(dk, 0.95);
    a.raw(-12.5, -21.0, 12.5, -19.0, r, 1.0);
    a.raw(-10.0, -22.0, 10.0, -21.0, r, 1.0);
    a.window(-8.5, -17.5, 5.5, 5.5);
    a.window(3.0, -17.5, 5.5, 5.5);
    // (its passenger: an agent at work)
    let x = if i & 1 == 0 { -8.0 } else { 3.5 };
    let hop = ((a.t * 2.0 + i as f64).sin() * 0.5) as f32;
    a.b(x + 0.5, -15.5 + hop, x + 4.0, -12.0, 0xa8d860, 1.0);
    a.b(x + 1.0, -14.5 + hop, x + 1.8, -13.5 + hop, 0x2a3020, 0.9);
    a.b(x + 2.8, -14.5 + hop, x + 3.6, -13.5 + hop, 0x2a3020, 0.9);
    a.b(x + 1.8, -17.0 + hop, x + 2.6, -15.5 + hop, 0x4f9a3c, 1.0);
    a.b(-16.0, -5.5, -12.0, -4.5, 0x6a6470, 0.7);
    a.b(12.0, -5.5, 14.0, -4.5, 0x6a6470, 0.7);
    let turn = if run { (a.t * 3.0) as f32 * d } else { 0.6 };
    wheels(a, &[-7.0, 7.0], 2.6, turn);
}

fn railway(p: &mut Pen, cv: &mut Canvas, b: &Board, at: &At, right: i32, l: &Light) {
    let k = at.k;
    let kf = k as f32;
    let (w, h) = (p.area.width as f32 * 2.0, at.ground as f32);
    let end = (right * 2) as f32 - 44.0;
    let sm = |a: f32, b: f32, x: f32| {
        let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    // two lines, both into the tunnel at the right
    let up = move |x: f32| h * (0.27 + 0.10 * sm(0.17 * w, 0.34 * w, x) + 0.11 * sm(0.50 * w, 0.62 * w, x));
    let low = move |x: f32| h * (0.62 + 0.15 * sm(0.28 * w, 0.46 * w, x));
    let lines: [&dyn Fn(f32) -> f32; 2] = [&up, &low];
    for (j, y) in lines.iter().enumerate() {
        // the trestles, fading into the clouds
        let mut x = 14.0 + j as f32 * 13.0;
        while x < end - 8.0 {
            let (y0, deep) = (y(x) + 3.0, if j == 0 { 40.0 } else { 30.0 });
            for yy in (y0 * kf) as i32..((y0 + deep) * kf) as i32 {
                let u = (yy as f32 / kf - y0) / deep;
                let a = 1.0 - u * u;
                for side in [-1.0f32, 1.0] {
                    let xx = ((x + side * (2.5 + u * 5.0)) * kf) as i32;
                    for dx in 0..(3 * k) / 2 {
                        if cv.ok(xx + dx, yy) {
                            cv.blend(xx + dx, yy, l.sh(hx(0x8a6444), if side < 0.0 { 0.85 } else { 0.5 }), a);
                        }
                    }
                }
                // (braces)
                let v = ((yy as f32 / kf - y0) / 10.0).fract();
                let hw = 2.5 + u * 5.0;
                for q in [-hw + 2.0 * hw * v, hw - 2.0 * hw * v] {
                    let xx = ((x + q) * kf) as i32;
                    if cv.ok(xx, yy) {
                        cv.blend(xx, yy, l.sh(hx(0x7a5638), 0.5), a * 0.8);
                    }
                }
            }
            x += 34.0;
        }
        // the deck: rail, sleepers, beam
        for xx in 0..(end * kf) as i32 {
            let x = xx as f32 / kf;
            let y0 = (y(x) * kf).round() as i32;
            for dy in 0..4 * k {
                let c = if dy < k {
                    l.sh(hx(0xb4b0b8), 1.0)
                } else if dy < 2 * k {
                    if (x / 2.0) as i32 % 2 == 0 { l.sh(hx(0x6a4a34), 0.7) } else { l.sh(hx(0x9a7450), 0.9) }
                } else {
                    l.sh(hx(0x8a6040), if dy < 3 * k { 0.75 } else { 0.4 })
                };
                if cv.ok(xx, y0 + dy) {
                    cv.set(xx, y0 + dy, c);
                }
            }
        }
    }
    // a station for each project, its parcels, its train
    let spots = [(0usize, 0.085f32), (0, 0.415), (1, 0.20), (1, 0.535)];
    let order = [0usize, 1, 2, 3];
    for &i in order.iter().take(b.groups.len().min(4)) {
        let (li, fx) = spots[i];
        let y = lines[li];
        let g = &b.groups[i];
        let sx = fx * w;
        let gs = 1.5;
        let half = 46.0 * gs / 2.0;
        // (the platform stands on the line's far side)
        let top = y(sx) - 1.5;
        let mut a = Art { cv: &mut *cv, l, s: kf / 2.0 * gs, ox: sx * kf, oy: (top * kf).round(), t: at.t, hue: hue(i) };
        a.house(-27.0, -3.0, 24.0, 15.0, false);
        a.b(-46.0, -4.0, 46.0, -2.0, 0xd8ccb4, 1.0);
        a.b(-46.0, -2.0, 46.0, 3.0, 0xa89a86, 0.6);
        // parcels, one for each finished task
        let n = done(i).min(26);
        let (mut left, mut row) = (n, 0);
        while left > 0 && row < 6 {
            let fit = (8 - row).min(left);
            for j in 0..fit {
                let (x, yy) = (-9.0 + row as f32 * 3.3 + j as f32 * 6.6, -4.0 - row as f32 * 5.6);
                a.b(x, yy - 5.2, x + 6.0, yy, if (j + row) % 3 == 0 { 0x8e6234 } else { 0xa87640 }, 0.95);
                a.b(x, yy - 0.8, x + 6.0, yy, 0x6a4624, 0.7);
                let rb = a.l.sh(a.hue.0, 0.95);
                a.raw(x + 2.4, yy - 5.2, x + 3.6, yy, rb, 1.0);
            }
            left -= fit;
            row += 1;
        }
        let sy = ((top + 9.0) / 4.0).ceil() as i32 + 1;
        sign(p, cv, k, b, i, (sx / 2.0) as i32, sy, &|_| top + 4.0);
        // the train: a shuttle out along the line and back; it stands at a signal when someone waits
        let cars = at_work(b, g).clamp(1, 4);
        let stop = g.waiting > 0;
        let span = 46.0;
        let per = 46.0;
        let u = (at.t / per + [0.18, 0.12, 0.0, 0.2][i]).fract() as f32;
        let (go, d): (f32, f32) = if u < 0.5 { (sm(0.0, 1.0, u * 2.0), 1.0) } else { (1.0 - sm(0.0, 1.0, u * 2.0 - 1.0), -1.0) };
        let (go, d) = if stop { (0.08, 1.0) } else { (go, d) };
        let gt = 1.3;
        let len = (cars as f32 * 27.0 + 34.0) * gt / 2.0;
        let tail = sx + half + 6.0 + go * span;
        let mut cx = tail + 12.0 * gt / 2.0;
        for j in 0..=cars {
            // (the engine leads on the way out, and pushes on the way back)
            let eng = j == cars;
            let x = if eng { tail + len - 17.0 * gt / 2.0 } else { cx };
            let mut a = Art { cv: &mut *cv, l, s: kf / 2.0 * gt, ox: (x * kf).round(), oy: (y(x) * kf).round(), t: at.t, hue: hue(i) };
            if eng {
                engine(&mut a, 1.0, !stop)
            } else {
                carriage(&mut a, j, !stop, d)
            }
            cx += 27.0 * gt / 2.0;
        }
        if stop {
            // the amber signal at its nose
            let x = tail + len + 9.0;
            let mut a = Art { cv: &mut *cv, l, s: kf / 2.0 * 1.4, ox: x * kf, oy: y(x) * kf, t: at.t, hue: hue(i) };
            a.b(-1.0, -34.0, 1.0, 0.0, 0x6a6470, 0.8);
            a.b(-1.0, -35.0, 9.0, -33.5, 0x6a6470, 0.8);
            a.lantern_at(6.0, -34.0);
        }
    }
    // the mountain at the end, a tunnel for each line
    {
        let (cx, top, bot, hw) = (end + 16.0, h * 0.345, h * 0.985, 35.0);
        for yy in (top * kf) as i32..(bot * kf) as i32 {
            for xx in ((cx - hw) * kf) as i32..((cx + hw) * kf) as i32 {
                let (x, y) = (xx as f32 / kf - cx, yy as f32 / kf);
                let v = ((y - top) / (bot - top)).max(0.0);
                let half = hw * if v < 0.16 { (v / 0.16).sqrt() * 0.97 } else { 1.0 - ((v - 0.16) / 0.84).powf(2.4) };
                let jag = 4.0 * hs((y / 4.0).floor(), if x < 0.0 { 1.0 } else { 2.0 }) * v + 5.0 * (x * 0.55).sin().max(0.0) * v * v;
                if x.abs() > half - jag || !cv.ok(xx, yy) {
                    continue;
                }
                let edge = x / hw + (hs((x / 6.0).floor() + ((y + x * 0.3) / 4.5).floor() * 5.0, 7.0) - 0.5) * 0.34;
                let grass = v < 0.13 + 0.05 * hs((x / 1.5).floor(), 4.0);
                let c = if grass {
                    l.sh(if hs((x / 2.0).floor(), (y / 2.0).floor()) < 0.35 { hx(0x8cc85a) } else { hx(0x5f9e48) }, if x < 4.0 { 1.0 } else { 0.7 })
                } else if edge < -0.15 {
                    l.sh(hx(0x94806a), 0.85)
                } else if edge < 0.4 {
                    l.sh(hx(0x7a6656), 0.5)
                } else {
                    l.sh(hx(0x5a4e50), 0.25)
                };
                cv.set(xx, yy, mix(c, l.m.haze, 0.08));
            }
        }
        for (q, y) in lines.iter().enumerate() {
            let mut a = Art { cv: &mut *cv, l, s: kf, ox: (cx - hw + 11.0 + 7.0 * q as f32) * kf, oy: (y(end) + 1.0) * kf, t: at.t, hue: hue(0) };
            for j in 0..22 {
                let v = j as f32 / 22.0;
                let r = (1.0 - (v - 0.35).max(0.0).powi(2) / 0.43).max(0.0).sqrt();
                a.b(-12.0 * r, -(j as f32) - 1.0, 12.0 * r, -(j as f32), 0xb0a494, 0.85);
                if j < 18 {
                    let v = j as f32 / 18.0;
                    let r = (1.0 - (v - 0.35).max(0.0).powi(2) / 0.43).max(0.0).sqrt();
                    a.b(-8.5 * r, -(j as f32) - 1.0, 8.5 * r, -(j as f32), 0x1c1820, 0.5);
                }
            }
        }
    }
}
