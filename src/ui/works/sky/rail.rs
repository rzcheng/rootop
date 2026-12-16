//! The Sky Railway: a train for each project, a parcel at its station for each turn finished
//! today.

use super::art::{Art, Size, hue, sign};
use super::{Frame, Out};
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, hex as hx, mix};
use crate::ui::hd::px::{Paint, hs};
use crate::ui::views::Pen;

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

/// What the railway remembers between frames.
#[derive(Default)]
pub struct State {}

pub fn draw(p: &mut Pen, cv: &mut Canvas, f: &Frame, _st: &mut State, out: &mut Out) {
    let (b, l, k, right) = (f.b, f.l, f.k, f.right);
    let kf = k as f32;
    let (w, h) = (p.area.width as f32 * 2.0, f.ground as f32);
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
    for &i in order.iter().take(b.plots.len().min(4)) {
        let (li, fx) = spots[i];
        let y = lines[li];
        let g = &b.plots[i];
        let sx = fx * w;
        let gs = 1.5;
        let half = 46.0 * gs / 2.0;
        // (the platform stands on the line's far side)
        let top = y(sx) - 1.5;
        let mut a = Art { cv: &mut *cv, l, s: kf / 2.0 * gs, ox: sx * kf, oy: (top * kf).round(), t: f.t, hue: hue(b.plots[i].hue) };
        a.house(-27.0, -3.0, 24.0, 15.0, false);
        a.b(-46.0, -4.0, 46.0, -2.0, 0xd8ccb4, 1.0);
        a.b(-46.0, -2.0, 46.0, 3.0, 0xa89a86, 0.6);
        // parcels, one for each finished task
        let n = b.plots[i].done.min(26);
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
        sign(p, cv, f, i, ((sx / 2.0) as i32, sy), &|_| top + 4.0, Size::Full, out);
        // the train: a shuttle out along the line and back; it stands at a signal when someone waits
        let cars = g.work.len().clamp(1, 4);
        let stop = !g.waiting.is_empty();
        let span = 46.0;
        let per = 46.0;
        let u = (f.t / per + [0.18, 0.12, 0.0, 0.2][i]).fract() as f32;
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
            let mut a = Art { cv: &mut *cv, l, s: kf / 2.0 * gt, ox: (x * kf).round(), oy: (y(x) * kf).round(), t: f.t, hue: hue(b.plots[i].hue) };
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
            let mut a = Art { cv: &mut *cv, l, s: kf / 2.0 * 1.4, ox: x * kf, oy: y(x) * kf, t: f.t, hue: hue(b.plots[i].hue) };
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
            let mut a = Art { cv: &mut *cv, l, s: kf, ox: (cx - hw + 11.0 + 7.0 * q as f32) * kf, oy: (y(end) + 1.0) * kf, t: f.t, hue: hue(0) };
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
