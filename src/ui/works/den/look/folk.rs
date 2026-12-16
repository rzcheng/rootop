//! The agent itself, large: drawn for this size (not the small one enlarged), behind its desk and
//! at what it is doing. Its body is painted once for each of a few sways and kept; its face, arms
//! and what it handles are drawn each frame.
//!
//! Everything is measured in `r`, half its body's width, from the middle of its body.

use super::super::data::Pose;
use super::paint::*;
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::lab::Kind;

const EYE: Rgb = hex(0x1c1a24);
const INK: Rgb = hex(0x17101e);
const WIRE: [Rgb; 3] = [hex(0x8a6424), hex(0xd8a64a), hex(0xf8dc96)];
const PAPER: [Rgb; 3] = [hex(0x9c96a8), hex(0xdcd6cc), hex(0xf6f1e2)];
const LEAF: Rgb = hex(0x6fae44);
const STEEL: Rgb = hex(0x7c8aa4);

/// Who it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Who {
    pub kind: Kind,
    pub hue: (Rgb, Rgb),
    pub seed: u32,
}

/// Its body's sways, left to right (each a px from the next at most).
const SWAYS: i32 = 9;

type Key = (Kind, [u32; 2], u32, i32, i32);

/// The painted bodies.
#[derive(Default)]
pub struct Folk {
    key: Option<Key>,
    sways: Vec<Option<Canvas>>,
}

fn base(kind: Kind) -> Rgb {
    match kind {
        Kind::Marigold => hex(0xf2cfa2),
        Kind::Flytrap => hex(0x86be5e),
        Kind::Mushroom => hex(0xe8dac4),
        Kind::Sundew => hex(0xb0c474),
    }
}

fn packed(c: Rgb) -> u32 {
    (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}

/// A petal or leaf: from `at` along `ang` (degrees), `len` long and `w` to each side.
#[allow(clippy::too_many_arguments)]
fn blade(p: &mut Pt, at: (f32, f32), ang: f32, (len, w): (f32, f32), t: &[Rgb; 6], bright: f32, sharp: bool) {
    let (s, c) = ang.to_radians().sin_cos();
    // (the lamp is up on the left)
    let face = (-0.5 * c - 0.75 * s) * 0.16;
    let r = len + w;
    p.fill((at.0 - r, at.1 - r, at.0 + r, at.1 + r), |x, y, px, py| {
        let (dx, dy) = (x - at.0, y - at.1);
        let (a, b) = ((dx * c + dy * s) / len, (-dx * s + dy * c) / w);
        if !(0.0..=1.0).contains(&a) {
            return None;
        }
        let wide = if sharp {
            (a * 3.2).min(1.0).powf(0.7) * (1.0 - a).powf(0.75) * 1.25
        } else {
            (a * 1.5).min(1.0).powf(0.6) * (1.0 - ((a - 0.66) / 0.34).max(0.0).powi(2)).max(0.0).sqrt()
        };
        let e = b.abs() / wide.max(0.001);
        if e > 1.0 || (!sharp && a > 0.93 && b.abs() < 0.16) {
            return None;
        }
        let vein = if b.abs() < 0.10 && a < 0.86 { -0.17 } else { 0.0 };
        let v = bright + face + 0.34 * a - 0.17 * e * e - if b > 0.0 { 0.07 } else { 0.0 } + vein;
        Some(pick(t, v.clamp(0.02, 0.98), px, py, 0.5))
    });
}

/// Its body in one sway, on a layer of 4r × 4r with the body's middle at (2r, 2.45r).
fn body(w: &Who, r: f32, k: i32, sway: f32) -> Canvas {
    let n = (4.0 * r).ceil() as i32;
    let mut cv = layer(n, n, k);
    let mut p = Pt { cv: &mut cv, k };
    let (cx, cy) = (2.0 * r, 2.45 * r);
    let t = tones(base(w.kind));
    let green = tones(LEAF);
    // a leaning top: px to the side, by how far up it is
    let lean = |y: f32| sway * ((cy - 0.7 * r - y) / r).max(0.0).powf(1.2);
    match w.kind {
        Kind::Marigold => {
            let (far, near) = (tones(hex(0xc4572e)), tones(hex(0xec8a44)));
            for (ring, n, len, wd, t) in [(0, 15, 0.86, 0.27, &far), (1, 13, 0.70, 0.25, &near)] {
                for i in 0..n {
                    let a = -206.0 + (i as f32 + 0.5 * ring as f32) * 232.0 / (n as f32 - 1.0 + 0.5 * ring as f32);
                    let (s, c) = a.to_radians().sin_cos();
                    let l = len + 0.07 * (rnd(i, w.seed as i32 + ring) - 0.5);
                    let up = (-s).max(0.0);
                    blade(&mut p, (cx + c * 0.62 * r, cy - 0.06 * r + s * 0.60 * r), a + sway / r * 9.0 * up, (l * r, wd * r), t, 0.34, false);
                }
            }
        }
        Kind::Flytrap => {
            for (i, a) in [-168.0f32, -150.0, -30.0, -12.0, 8.0, 172.0].into_iter().enumerate() {
                let (s, c) = a.to_radians().sin_cos();
                blade(
                    &mut p,
                    (cx + c * 0.72 * r, cy + 0.08 * r + s * 0.55 * r),
                    a + if i % 2 == 0 { -6.0 } else { 8.0 },
                    (0.82 * r, 0.22 * r),
                    &tones(hex(0x4c8e46)),
                    0.36,
                    true,
                );
            }
        }
        Kind::Sundew => {
            let (stalk, dew) = (tones(hex(0xc8463e)), tones(hex(0xe86a78)));
            for i in 0..13 {
                let a = (-196.0 + i as f32 * 212.0 / 12.0f32).to_radians();
                let (s, c) = a.sin_cos();
                let len = (0.72 + 0.22 * (i % 2) as f32) * r;
                let mut at = (cx + c * 0.86 * r, cy + s * 0.84 * r);
                let curl = 0.5 * c.signum() * (0.6 + 0.4 * rnd(i, 3));
                for j in 0..7 {
                    let u = j as f32 / 6.0;
                    let b = a - curl * u * u * 1.4;
                    let next = (at.0 + b.cos() * len / 7.0 + sway * 0.16 * (-s).max(0.0), at.1 + b.sin() * len / 7.0);
                    p.limb(at, next, (0.07 * r * (1.2 - 0.5 * u), 0.07 * r * (1.1 - 0.5 * u)), |_, e, x, y| pick(&stalk, 0.5 - 0.3 * e + 0.15 * u, x, y, 0.4));
                    at = next;
                }
                p.ball((at.0, at.1, 0.12 * r, 0.12 * r), &dew, 0.3);
                p.ell(at.0 - 0.035 * r, at.1 - 0.045 * r, 0.035 * r, 0.035 * r, hex(0xfff0f4));
            }
        }
        Kind::Mushroom => {}
    }
    // the body, a little pear shaped
    let (rx, ry) = (r, 0.96 * r);
    p.fill((cx - rx * 1.06, cy - ry, cx + rx * 1.06, cy + ry), |x, y, px, py| {
        let ny = (y - cy) / ry;
        let nx = (x - cx) / (rx * (1.0 + 0.05 * ny));
        if nx * nx + ny * ny > 1.0 {
            return None;
        }
        let mut v = lit(nx, ny);
        // speckles of its own, off the face
        let spot = rnd((nx * 9.0).floor() as i32 + w.seed as i32 % 91, (ny * 9.0).floor() as i32);
        if spot > 0.93 && (ny < -0.45 || nx.abs() > 0.78) {
            v -= 0.12;
        }
        if w.kind == Kind::Flytrap && ((nx * 5.0 + 0.5 * (ny * 4.0).sin()).rem_euclid(1.0) < 0.16) && nx.abs() > 0.5 {
            v -= 0.13;
        }
        Some(pick(&t, v, px, py, 0.55))
    });
    // the scarf, in its project's colour: round its middle, an end over the front
    let (da, db) = (tones(w.hue.0), tones(w.hue.1));
    let knit = |nx: f32, v: f32, px: i32, py: i32| {
        // (ribs, and a light stripe along it)
        let rib = ((px + py) / k.max(1)) % 3 == 0;
        let stripe = (v - 0.5).abs() < 0.17;
        let b = 0.66 - 0.30 * nx.abs().powi(2) - 0.14 * nx - 0.16 * v - if rib { 0.15 } else { 0.0 };
        pick(if stripe { &db } else { &da }, b.clamp(0.05, 0.95), px, py, 0.3)
    };
    p.limb((cx + 0.40 * r, cy + 0.55 * r), (cx + 0.50 * r, cy + 1.02 * r), (0.15 * r, 0.18 * r), |u, e, px, py| knit(e * 0.6, u * 0.9, px, py));
    p.fill((cx - 1.1 * r, cy + 0.3 * r, cx + 1.1 * r, cy + 0.95 * r), |x, y, px, py| {
        let nx = (x - cx) / (1.0 * r);
        if nx.abs() > 1.0 {
            return None;
        }
        let arc = cy + (0.36 + 0.22 * (1.0 - nx * nx).sqrt()) * r;
        let v = (y - arc) / (0.27 * r);
        (0.0..1.0).contains(&v).then(|| knit(nx, v, px, py))
    });
    // what grows on top
    let top = cy - ry;
    match w.kind {
        Kind::Marigold => {
            let tip = (cx + lean(top - 0.36 * r), top - 0.30 * r);
            p.limb((cx, top + 0.06 * r), tip, (0.06 * r, 0.05 * r), |_, e, x, y| pick(&green, 0.5 - 0.3 * e, x, y, 0.3));
            let a = sway / r * 12.0;
            blade(&mut p, tip, -148.0 + a, (0.56 * r, 0.20 * r), &green, 0.40, true);
            blade(&mut p, tip, -38.0 + a, (0.68 * r, 0.22 * r), &green, 0.46, true);
            blade(&mut p, tip, -94.0 + a, (0.40 * r, 0.13 * r), &green, 0.52, true);
        }
        Kind::Flytrap => {
            // two lobes that never quite shut, pink inside, a comb of teeth on each rim
            let (pink, teeth) = (tones(hex(0xe0687c)), hex(0xeaf4cc));
            let at = (cx + lean(top - 0.3 * r) * 0.5, top + 0.10 * r);
            let open = 40.0 + sway / r * 60.0;
            for side in [-1.0f32, 1.0] {
                let a = -90.0 + side * open;
                let (s, c) = a.to_radians().sin_cos();
                for j in 0..6 {
                    let u = (j as f32 + 0.8) / 6.6;
                    let wide = 0.40 * r * (u * 1.7).min(1.0).powf(0.6) * (1.0 - ((u - 0.6) / 0.4).max(0.0).powi(2)).sqrt();
                    let root = (at.0 + c * u * 0.98 * r + side * s * wide * 0.95, at.1 + s * u * 0.98 * r - side * c * wide * 0.95);
                    let out = (a - side * 72.0).to_radians();
                    p.limb(root, (root.0 + out.cos() * 0.24 * r, root.1 + out.sin() * 0.24 * r), (0.045 * r, 0.02 * r), |_, _, _, _| teeth);
                }
                let reach = 1.1 * r;
                p.fill((at.0 - reach, at.1 - reach, at.0 + reach, at.1 + 0.4 * r), |x, y, px, py| {
                    let (dx, dy) = (x - at.0, y - at.1);
                    let (u, b) = ((dx * c + dy * s) / (0.98 * r), (-dx * s + dy * c) * side);
                    if !(0.0..=1.0).contains(&u) {
                        return None;
                    }
                    let wide = 0.40 * r * (u * 1.7).min(1.0).powf(0.6) * (1.0 - ((u - 0.6) / 0.4).max(0.0).powi(2)).max(0.0).sqrt();
                    let e = b / wide.max(0.01);
                    if e.abs() > 1.0 {
                        return None;
                    }
                    // (inside on the side that faces the other lobe)
                    Some(if e < 0.42 && u > 0.1 && e > -0.92 {
                        let hair = (u * 7.0).fract() < 0.22 && (e * 4.0).rem_euclid(1.0) < 0.3;
                        pick(&pink, 0.66 - 0.35 * (1.0 - u) + 0.16 * e.abs() - if hair { 0.22 } else { 0.0 }, px, py, 0.5)
                    } else {
                        pick(&tones(hex(0x6cb04c)), 0.62 - 0.2 * side - 0.2 * (1.0 - u), px, py, 0.4)
                    })
                });
            }
        }
        Kind::Mushroom => {
            let (cap, gill) = (tones(hex(0x6a62d0)), tones(hex(0xb8a6b4)));
            let (x0, y0, cr, ch) = (cx + lean(top) * 0.5, cy - 0.30 * r, 1.62 * r, 1.16 * r);
            // the gills under the rim
            p.fill((x0 - cr, y0 - 0.1 * r, x0 + cr, y0 + 0.26 * r), |x, y, px, py| {
                let (nx, ny) = ((x - x0) / (cr * 0.94), (y - y0) / (0.24 * r));
                (nx * nx + ny * ny <= 1.0).then(|| {
                    let rib = (nx * 17.0).rem_euclid(1.0) < 0.34;
                    pick(&gill, 0.42 - 0.22 * nx.abs() - if rib { 0.16 } else { 0.0 } - 0.1 * (1.0 - ny), px, py, 0.4)
                })
            });
            p.fill((x0 - cr, y0 - ch, x0 + cr, y0 + 0.22 * r), |x, y, px, py| {
                let nx = (x - x0) / cr;
                if nx.abs() > 1.0 {
                    return None;
                }
                // (its lower edge hangs a little lower in the middle)
                let rim = y0 + 0.11 * r * (1.0 - nx * nx);
                let ny = (y - y0) / ch;
                if y > rim || nx * nx + ny.min(0.0).powi(2) > 1.0 {
                    return None;
                }
                let mut v = lit(nx * 0.95, (ny - 0.1).min(0.0)) + 0.02;
                if rim - y < 0.07 * r {
                    v += 0.16;
                }
                Some(pick(&cap, v.min(0.8), px, py, 0.55))
            });
            for (i, (sx, sy, sr)) in [
                (-0.62f32, -0.50f32, 0.15f32),
                (0.02, -0.78, 0.18),
                (0.60, -0.46, 0.13),
                (-0.18, -0.36, 0.10),
                (-1.05, -0.22, 0.10),
                (1.06, -0.20, 0.11),
                (0.34, -0.22, 0.07),
            ]
            .into_iter()
            .enumerate()
            {
                let c = tones(hex(0xe4def8));
                let sq = 1.0 - 0.3 * (sx / 1.62).powi(2);
                p.fill((x0 + (sx - sr) * r, y0 + (sy - sr) * r, x0 + (sx + sr) * r, y0 + (sy + sr) * r), |x, y, px, py| {
                    let (a, b) = ((x - x0 - sx * r) / (sr * r * sq), (y - y0 - sy * r) / (sr * r));
                    (a * a + b * b <= 1.0).then(|| pick(&c, 0.62 - 0.3 * a - 0.2 * b - 0.03 * i as f32, px, py, 0.4))
                });
            }
        }
        Kind::Sundew => {}
    }
    p.rim(INK, 0.8);
    cv
}

/// An own period for an own habit, so two neighbours never blink together.
fn beat(t: f64, seed: u32, salt: i32, per: f64) -> (i64, f64) {
    let at = t + rnd(seed as i32, salt) as f64 * per;
    ((at / per).floor() as i64, at.rem_euclid(per))
}

/// What it looks at and how: gaze (-1..1 each way), eyes shut (0..1), mouth.
struct Look {
    gaze: (f32, f32),
    shut: f32,
    /// 0 a smile, 1 open, 2 flat, 3 a small round one
    mouth: u8,
}

fn look(pose: Pose, seed: u32, t: f64, at: &At, calm: bool) -> Look {
    let s = |per: f64| (t * std::f64::consts::TAU / per).sin() as f32;
    // along a line (0..1) and back to the next one's start
    let along = |per: f64| {
        let u = if calm { 0.4 } else { (at.since / per).fract() as f32 };
        if u < 0.84 { u / 0.84 } else { 1.0 - ease((u - 0.84) / 0.16) }
    };
    let (gaze, mouth) = match pose {
        Pose::Ask => ((0.0, -0.1), 1),
        Pose::Done => ((0.0, 0.0), 0),
        Pose::Write => ((-0.5 + 0.8 * along(3.2), 0.9), 2),
        Pose::Read => ((-0.6 + 1.2 * along(2.6), 0.95), 2),
        // (to its screen)
        Pose::Run => ((0.85, if at.narrow { -0.5 } else { 0.25 } + 0.2 * s(3.0)), 2),
        Pose::Think => ((0.55, -0.85), 2),
        Pose::Web => ((0.9, 0.35), 3),
        Pose::Lead => ((0.8 + 0.2 * s(4.0), 0.0), 0),
        Pose::Tinker => ((0.2, 0.8), 2),
        Pose::Idle => ((0.5 * s(11.0), 0.1), 0),
        Pose::Nap => ((0.0, 0.5), 3),
        Pose::Stall => ((0.0, 0.3), 2),
        Pose::Limit => ((-0.9, 0.3), 2),
        Pose::Crash => ((0.0, 0.2), 2),
    };
    // a blink every four seconds or so, shut for a moment
    let (n, at) = beat(t, seed, 11, 4.1);
    let blink = if calm || n % 3 == 2 { 0.0 } else { 1.0 - ((at - 0.1).abs() / 0.11).min(1.0) as f32 };
    let lid = match pose {
        Pose::Nap => 1.0,
        Pose::Stall => 0.45,
        Pose::Crash => 0.25,
        Pose::Idle => 0.12,
        _ => 0.0,
    };
    Look { gaze, shut: blink.max(lid), mouth }
}

fn face(p: &mut Pt, (cx, cy): (f32, f32), r: f32, l: &Look, warm: Rgb) {
    let one = 1.0 / p.k as f32;
    let wire = (0.052 * r).max(one);
    let turn = l.gaze.0 * 0.045 * r;
    for side in [-1.0f32, 1.0] {
        let (ex, ey) = (cx + side * 0.375 * r + turn, cy);
        // the glass: a breath of light on it, then the eye behind it
        let ring = 0.315 * r;
        p.tint((ex - ring, ey - ring, ex + ring, ey + ring), |x, y, _, _| ((x - ex).hypot(y - ey) <= ring).then_some((warm, 0.22)));
        let (gx, gy) = (ex + l.gaze.0 * 0.065 * r, ey + l.gaze.1 * 0.055 * r);
        let (rx, ry) = (0.155 * r, 0.215 * r);
        if l.shut > 0.8 {
            // (a shut eye: the curve of its lid)
            p.tint((ex - rx * 1.2, ey - ry, ex + rx * 1.2, ey + ry), |x, y, _, _| {
                let nx = (x - ex) / (rx * 1.2);
                let at = ey + 0.07 * r * (1.0 - nx * nx);
                (nx.abs() <= 1.0 && (y - at).abs() <= (0.035 * r).max(one * 0.5)).then_some((EYE, 1.0))
            });
        } else {
            let lid = gy - ry + 2.0 * ry * l.shut;
            p.fill((gx - rx, gy - ry, gx + rx, gy + ry), |x, y, _, _| {
                let (nx, ny) = ((x - gx) / rx, (y - gy) / ry);
                let d = nx * nx + ny * ny;
                if d > 1.0 || y < lid {
                    return None;
                }
                let iris = ny > 0.15 && d < 0.72;
                Some(if y - lid < one && l.shut > 0.1 {
                    mix(EYE, INK, 0.5)
                } else if iris {
                    mix(EYE, hex(0x6a5a86), 0.35 + 0.35 * ny)
                } else {
                    EYE
                })
            });
            if l.shut < 0.5 {
                p.ell(gx - 0.055 * r, gy - 0.085 * r, (0.055 * r).max(one * 0.6), (0.062 * r).max(one * 0.6), WHITE);
                p.ell(gx + 0.06 * r, gy + 0.085 * r, (0.028 * r).max(one * 0.5), (0.028 * r).max(one * 0.5), hex(0xc8d4ee));
            }
        }
        // round wire glasses
        p.fill((ex - ring - wire, ey - ring - wire, ex + ring + wire, ey + ring + wire), |x, y, _, _| {
            let d = (x - ex).hypot(y - ey);
            (d > ring - wire * 0.5 && d <= ring + wire * 0.5).then(|| {
                WIRE[if (y - ey) + (x - ex) * 0.6 < -0.16 * r {
                    2
                } else if y < ey + 0.12 * r {
                    1
                } else {
                    0
                }]
            })
        });
        let (tx, ty) = (ex + side * ring, ey - 0.05 * r);
        p.line((tx, ty), (tx + side * 0.16 * r, ty - 0.02 * r), wire * 0.5, WIRE[0]);
        // the lamp on the glass
        p.line((ex - 0.20 * r, ey - 0.10 * r), (ex - 0.12 * r, ey - 0.20 * r), (wire * 0.45).max(one * 0.4), hex(0xfff8ea));
        // blush
        let (bx, by) = (cx + side * 0.70 * r + turn * 0.5, cy + 0.30 * r);
        p.tint((bx - 0.14 * r, by - 0.08 * r, bx + 0.14 * r, by + 0.08 * r), |x, y, px, py| {
            let d = ((x - bx) / (0.14 * r)).powi(2) + ((y - by) / (0.08 * r)).powi(2);
            (d + weave(px, py) * 0.5 <= 0.8).then_some((hex(0xf08aa4), 0.5))
        });
    }
    p.limb((cx - 0.07 * r + turn, cy - 0.05 * r), (cx + 0.07 * r + turn, cy - 0.05 * r), (wire * 0.55, wire * 0.55), |_, _, _, _| WIRE[1]);
    let (mx, my) = (cx + turn * 1.3, cy + 0.36 * r);
    let pen = (0.032 * r).max(one * 0.5);
    match l.mouth {
        1 => {
            p.ell(mx, my + 0.02 * r, 0.105 * r, 0.10 * r, EYE);
            p.ell(mx, my + 0.06 * r, 0.065 * r, 0.05 * r, hex(0xc45a68));
        }
        3 => p.ell(mx, my + 0.01 * r, 0.05 * r, 0.05 * r, EYE),
        2 => p.line((mx - 0.07 * r, my), (mx + 0.07 * r, my), pen, EYE),
        _ => p.tint((mx - 0.13 * r, my - 0.06 * r, mx + 0.13 * r, my + 0.12 * r), |x, y, _, _| {
            let nx = (x - mx) / (0.12 * r);
            (nx.abs() <= 1.0 && (y - my - 0.06 * r * (1.0 - nx * nx)).abs() <= pen).then_some((EYE, 1.0))
        }),
    }
}

/// An arm from its side to where its hand is.
fn arm(p: &mut Pt, from: (f32, f32), to: (f32, f32), r: f32, t: &[Rgb; 6], side: f32) {
    let one = 1.0 / p.k as f32;
    let mid = ((from.0 + to.0) / 2.0 + side * 0.13 * r, (from.1 + to.1) / 2.0 + 0.12 * r);
    let (a, b, h) = (0.15 * r, 0.125 * r, 0.175 * r);
    for (u, v, w) in [(from, mid, (a, b)), (mid, to, (b, b))] {
        p.limb(u, v, (w.0 + one, w.1 + one), |_, _, _, _| mix(t[0], INK, 0.6));
    }
    p.ell(to.0, to.1, h + one, h + one, mix(t[0], INK, 0.6));
    for (u, v, w) in [(from, mid, (a, b)), (mid, to, (b, b))] {
        p.limb(u, v, w, |_, e, x, y| pick(t, 0.56 - 0.26 * e * (v.0 - u.0).signum(), x, y, 0.4));
    }
    p.ball((to.0, to.1, h, h), t, 0.4);
}

/// A shape with a dark edge: drawn a px larger in ink first.
fn inked(p: &mut Pt, f: impl Fn(&mut Pt, f32, bool)) {
    let one = 1.0 / p.k as f32;
    f(p, one, true);
    f(p, 0.0, false);
}

fn page(p: &mut Pt, (cx, y0, y1): (f32, f32, f32), (w0, w1): (f32, f32), c: &[Rgb; 3], mut mark: impl FnMut(f32, f32) -> Option<Rgb>) {
    let one = 1.0 / p.k as f32;
    let wide = move |y: f32| w0 + (w1 - w0) * ((y - y0) / (y1 - y0)).clamp(0.0, 1.0);
    p.fill((cx - w1 - one, y0 - one, cx + w1 + one, y1 + 2.0 * one), |x, y, _, _| {
        let (u, v) = ((x - cx) / wide(y), (y - y0) / (y1 - y0));
        if u.abs() <= 1.0 && (0.0..1.0).contains(&v) {
            return Some(mark(u, v).unwrap_or(if u > 0.8 { c[1] } else { c[2] }));
        }
        ((x - cx).abs() <= wide(y) + one).then_some(if v >= 1.0 { c[0] } else { INK })
    });
}

/// Where things are while it is drawn: the middle of its body, the back and front edge of the
/// desk's top, and the light on it all.
pub struct At {
    pub cx: f32,
    pub back: f32,
    pub front: f32,
    pub r: f32,
    /// the desk's left end, and where the room ends at the right
    pub ends: (f32, f32),
    /// little room at its right: the glass stands close, its screen hangs on the wall
    pub narrow: bool,
    /// how far into this pose (seconds): what it does starts over with it
    pub since: f64,
}

impl Folk {
    /// Draw it behind (and what it handles on) the desk.
    pub fn draw(&mut self, p: &mut Pt, w: &Who, at: &At, pose: Pose, t: f64, calm: bool) {
        let (r, k) = (at.r, p.k);
        let key = (w.kind, [packed(w.hue.0), packed(w.hue.1)], w.seed, (r * 64.0) as i32, k);
        if self.key != Some(key) {
            self.key = Some(key);
            self.sways = (0..SWAYS).map(|_| None).collect();
        }
        let t = if calm { 0.0 } else { t };
        let one = 1.0 / k as f32;
        let wave = |per: f64, ph: f64| ((t / per + ph) * std::f64::consts::TAU).sin() as f32;
        // it breathes: up and down a px
        let breath = if calm { 0.0 } else { (wave(if pose == Pose::Nap { 5.2 } else { 3.4 }, rnd(w.seed as i32, 1) as f64) * 0.5 + 0.5).round() * one };
        let sink = match pose {
            Pose::Nap => 0.26 * r,
            Pose::Stall => 0.06 * r,
            Pose::Ask => -0.05 * r,
            _ => 0.0,
        };
        let cy = ((at.back - 0.70 * r + sink) * k as f32).round() / k as f32 + breath;
        let n = ((wave(6.3, rnd(w.seed as i32, 2) as f64) * 0.5 + 0.5) * (SWAYS - 1) as f32).round() as i32;
        let n = if calm { SWAYS / 2 } else { n };
        let lean = (n - SWAYS / 2) as f32 * one * 0.8;
        let spr = self.sways[n as usize].get_or_insert_with(|| body(w, r, k, lean));
        let (ox, oy) = (((at.cx - 2.0 * r) * k as f32).round() as i32, ((cy - 2.45 * r) * k as f32).round() as i32);
        lay(p.cv, spr, ox, oy, (at.back * k as f32).round() as i32);
        let cx = (ox as f32) / k as f32 + 2.0 * r;
        // the face
        let l = look(pose, w.seed, t, at, calm);
        let fy = cy - if w.kind == Kind::Mushroom { -0.10 * r } else { 0.16 * r };
        face(p, (cx, fy), r, &l, mix(base(w.kind), WHITE, 0.6));
        if pose == Pose::Crash {
            // a plaster on its brow
            let (bx, by) = (cx + 0.46 * r, fy - 0.42 * r);
            p.limb((bx - 0.14 * r, by + 0.06 * r), (bx + 0.14 * r, by - 0.06 * r), (0.085 * r, 0.085 * r), |u, _, _, _| {
                if (u - 0.5).abs() < 0.2 { hex(0xe8d8d0) } else { hex(0xc8aca4) }
            });
        }
        self.hands(p, w, at, (cx, cy), pose, t, calm);
    }

    #[allow(clippy::too_many_arguments)]
    fn hands(&self, p: &mut Pt, w: &Who, at: &At, (cx, cy): (f32, f32), pose: Pose, t: f64, calm: bool) {
        let (r, one) = (at.r, 1.0 / p.k as f32);
        let sn = |per: f64, ph: f64| ((t / per + ph) * std::f64::consts::TAU).sin() as f32;
        let desk = (at.back + at.front) / 2.0;
        let skin = tones(match w.kind {
            Kind::Mushroom => hex(0xe8dac4),
            k => mix(base(k), hex(0x5a4a5a), 0.06),
        });
        let (ls, rs) = ((cx - 0.84 * r, cy + 0.34 * r), (cx + 0.84 * r, cy + 0.34 * r));
        let rest_l = (cx - 0.62 * r, desk);
        let rest_r = (cx + 0.62 * r, desk);
        let depth = at.front - at.back;
        match pose {
            Pose::Write => {
                // a sheet that fills line by line, a quill over it
                let (pw, y0, y1) = (0.60 * r, at.back + 0.14 * depth, at.front - 0.06 * depth);
                let px = cx - 0.05 * r;
                let rows = 5.0;
                let per = 3.2;
                let line = if calm { 2.6 } else { (at.since / per % (rows as f64 + 1.0)) as f32 };
                let ink = hex(0x4a4668);
                page(p, (px, y0, y1), (pw * 0.86, pw), &PAPER, |u, v| {
                    let row = (v * (rows + 1.0)).floor();
                    let on = (v * (rows + 1.0)).fract();
                    let end = 0.72 - 0.35 * rnd(row as i32, 5);
                    let u = (u + 0.84) / 1.68;
                    let written = row < line.floor() || (row == line.floor() && u < line.fract());
                    (row < rows && (0.0..end + 0.25).contains(&u) && on > 0.45 && written && rnd((u * 22.0) as i32, row as i32) > 0.18).then_some(ink)
                });
                let row = line.floor().min(rows - 1.0);
                let u = if line >= rows { 0.0 } else { line.fract() };
                let wide = pw * (0.86 + 0.14 * (row / rows));
                let tip = (px - 0.84 * wide + 1.68 * wide * u, y0 + (row + 0.75) / (rows + 1.0) * (y1 - y0));
                arm(p, ls, (px - 0.72 * r, desk + 0.02 * r), r, &skin, -1.0);
                // the quill: one straight line from its nib through the hand, and low enough to pass
                // under the face
                let ang = if w.kind == Kind::Mushroom { -13.0f32 } else { -33.0 };
                let (dy, dx) = ang.to_radians().sin_cos();
                let hand = (tip.0 + 0.27 * r * dx, tip.1 + 0.27 * r * dy + 0.02 * r * sn(0.35, 0.0));
                arm(p, rs, hand, r, &skin, 1.0);
                p.line(tip, hand, one * 0.9, hex(0x3a3448));
                let f = tones(mix(w.hue.1, WHITE, 0.45));
                let (root, size) = ((hand.0 + 0.04 * r * dx, hand.1 + 0.04 * r * dy), (0.88 * r, 0.16 * r));
                for (x, y) in [(one, 0.0), (-one, 0.0), (0.0, one), (0.0, -one)] {
                    blade(p, (root.0 + x, root.1 + y), ang, size, &[mix(f[0], INK, 0.6); 6], 0.5, true);
                }
                blade(p, root, ang, size, &f, 0.50, true);
                // (its thumb on it)
                let (tx, ty, th) = (hand.0 - 0.03 * r, hand.1 + 0.02 * r, 0.12 * r);
                p.ell(tx, ty, th + one, th + one, mix(skin[0], INK, 0.6));
                p.ball((tx, ty, th, th), &skin, 0.4);
            }
            Pose::Read => {
                let (y0, y1) = (at.back + 0.02 * depth, at.front - 0.06 * depth);
                // the cover, then two pages, one of them turning now and then
                let bw = 0.80 * r;
                page(p, (cx, y0 - one, y1 + 1.5 * one), (bw * 0.90, bw * 1.05), &[mix(w.hue.0, DEEP, 0.4), w.hue.0, w.hue.0], |_, _| None);
                let turn = if calm { 1.0 } else { ((at.since % 5.2) / 0.7).min(1.0) as f32 };
                let leafs = (at.since / 5.2) as i32;
                page(p, (cx, y0, y1), (bw * 0.86, bw), &PAPER, |u, v| {
                    if u.abs() < 0.035 {
                        return Some(PAPER[0]);
                    }
                    let side = (u > 0.0) as i32;
                    let on = (v * 7.0).fract() > 0.5 && (0.1..0.92).contains(&v);
                    let x = u.abs();
                    let word = rnd((x * 16.0) as i32, (v * 7.0) as i32 * 3 + side + leafs * 7) > 0.2;
                    (on && (0.12..0.88).contains(&x) && word).then_some(hex(0x8a84a0))
                });
                if turn < 1.0 {
                    let a = std::f32::consts::PI * ease(turn);
                    let (ex, lift) = (cx + a.cos() * bw * 0.92, a.sin() * 0.5 * r);
                    p.limb((cx, (y0 + y1) / 2.0), (ex, (y0 + y1) / 2.0 - lift), ((y1 - y0) * 0.42, (y1 - y0) * 0.42), |u, _, _, _| {
                        mix(PAPER[2], PAPER[1], u * 0.6)
                    });
                }
                arm(p, ls, (cx - bw * 0.98, desk + 0.04 * r), r, &skin, -1.0);
                arm(p, rs, (cx + bw * 0.98, desk + 0.04 * r), r, &skin, 1.0);
            }
            Pose::Run | Pose::Crash | Pose::Stall => {
                // a keyboard; its screen stands on the desk (see the room)
                let (kw, y0, y1) = (0.62 * r, at.back + 0.30 * depth, at.front - 0.10 * depth);
                let (a, b) = (hex(0x2a3044), hex(0x56627e));
                page(p, (cx, y0, y1), (kw * 0.9, kw), &[hex(0x141824), a, a], |u, v| {
                    let key = (u * 9.0).rem_euclid(1.0) > 0.28 && (v * 3.0).rem_euclid(1.0) > 0.34;
                    (key && u.abs() < 0.93).then_some(b)
                });
                let tap = |ph: f64| if pose == Pose::Run && !calm { (sn(0.46, ph).max(0.0) * 1.6).round() * one } else { 0.0 };
                let go = |ph: f64| if pose == Pose::Run { 0.14 * r * sn(2.3, ph) } else { 0.0 };
                let (hl, hr) = if pose == Pose::Run { (0.30, 0.30) } else { (0.66, 0.66) };
                arm(p, ls, (cx - hl * r + go(0.0), y0 + 0.03 * r - tap(0.0)), r, &skin, -1.0);
                arm(p, rs, (cx + hr * r + go(0.4), y0 + 0.03 * r - tap(0.5)), r, &skin, 1.0);
            }
            Pose::Think => {
                arm(p, rs, rest_r, r, &skin, 1.0);
                // chin on its hand
                arm(p, (ls.0, ls.1 + 0.1 * r), (cx - 0.40 * r, cy + 0.36 * r + 0.02 * r * sn(4.0, 0.0)), r, &skin, -1.0);
                // a thought: a small constellation that turns over its head
                let (ox, oy) = ((cx + 1.80 * r).min(at.ends.1 - 0.58 * r), cy - 1.35 * r);
                let pts: Vec<(f32, f32)> = (0..5)
                    .map(|i| {
                        let a = t as f32 * 0.22 + i as f32 * 1.2566 + 0.5 * rnd(i, w.seed as i32);
                        let d = (0.30 + 0.16 * rnd(i, 9)) * r;
                        (ox + a.cos() * d * 1.15, oy + a.sin() * d * 0.8)
                    })
                    .collect();
                let lit = hex(0xd6e2ff);
                for i in 0..5 {
                    let j = [2, 3, 4, 0, 1][i];
                    let (a, b) = (pts[i], pts[j]);
                    let n = ((a.0 - b.0).hypot(a.1 - b.1) / (2.0 * one)) as i32;
                    for s in 0..n {
                        let u = s as f32 / n as f32;
                        p.shade(a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u, a.0 + (b.0 - a.0) * u + one, a.1 + (b.1 - a.1) * u + one, lit, 0.45);
                    }
                }
                for (i, q) in pts.iter().enumerate() {
                    p.glow(q.0, q.1, 0.2 * r, hex(0x8aa8ff), 0.5);
                    let s = (0.045 + 0.02 * (i % 2) as f32) * r;
                    p.ell(q.0, q.1, s.max(one), s.max(one), hex(0xf4f8ff));
                }
                for (i, d) in [(0, 0.45f32), (1, 0.72)] {
                    p.ell(
                        cx + (0.75 + d * 0.35) * r,
                        cy - (0.62 + d * 0.5) * r,
                        (0.04 + 0.02 * i as f32) * r,
                        (0.04 + 0.02 * i as f32) * r,
                        mix(lit, hex(0x4a5a9a), 0.35),
                    );
                }
            }
            Pose::Web => {
                // a globe on its stand: turning, a hand on it
                let (gx, gr) = if at.narrow { (cx + r, 0.36 * r) } else { (cx + 1.22 * r, 0.50 * r) };
                let gy = at.back + 0.14 * r - gr;
                let (sea, land) = (tones(hex(0x2f7ab8)), tones(hex(0x58a85a)));
                inked(p, |p, o, ink| {
                    let c = if ink { INK } else { STEEL };
                    p.limb((gx, gy + gr), (gx, desk - 0.02 * r), (0.06 * r + o, 0.06 * r + o), |_, _, _, _| c);
                    p.ell(gx, desk, 0.60 * gr + o, 0.08 * r + o, c);
                });
                let turn = t as f32 * 0.35;
                p.ell(gx, gy, gr + one, gr + one, INK);
                p.fill((gx - gr, gy - gr, gx + gr, gy + gr), |x, y, px, py| {
                    let (nx, ny) = ((x - gx) / gr, (y - gy) / gr);
                    let d = nx * nx + ny * ny;
                    if d > 1.0 {
                        return None;
                    }
                    let lon = nx.atan2((1.0 - d).sqrt()) + turn;
                    let isle = (lon * 2.0).sin() * 0.6 + (lon * 3.0 + ny * 4.0).cos() * 0.5 + (ny * 5.0 + lon).sin() * 0.4;
                    let ice = ny.abs() > 0.86;
                    let t = if isle > 0.42 { &land } else { &sea };
                    Some(if ice { pick(&tones(hex(0xdce8f4)), lit(nx, ny), px, py, 0.4) } else { pick(t, lit(nx, ny), px, py, 0.5) })
                });
                arm(p, ls, rest_l, r, &skin, -1.0);
                arm(p, rs, (gx - 0.92 * gr, gy + 0.16 * gr), r, &skin, 1.0);
            }
            Pose::Lead => {
                // a letter folded into a plane goes off to the helpers every few seconds
                let up = 0.10 * r * sn(1.7, 0.0);
                arm(p, ls, rest_l, r, &skin, -1.0);
                let hand = (cx + 1.22 * r, cy - 0.10 * r + up);
                arm(p, rs, hand, r, &skin, 1.0);
                let u = if calm { 0.35 } else { ((at.since % 3.4) / 2.4).min(1.0) as f32 };
                if u < 1.0 {
                    let (x, y) = (hand.0 + 0.2 * r + u * 2.4 * r, hand.1 - 0.3 * r - (u * std::f32::consts::PI).sin() * 0.45 * r + u * 0.7 * r);
                    let a = 1.0 - ((u - 0.8) / 0.2).clamp(0.0, 1.0);
                    let s = 0.26 * r;
                    p.tint((x - s, y - s, x + s, y + s), |px, py, _, _| {
                        let (dx, dy) = ((px - x) / s, (py - y) / s);
                        // (out of the room behind the boards)
                        (px < at.ends.1 - 2.0 && dx.abs() < 1.0 && dy > -0.45 + 0.45 * dx && dy < 0.30 - 0.18 * dx && dx > -0.8 - dy)
                            .then_some((if dy < 0.0 { PAPER[2] } else { PAPER[0] }, a))
                    });
                }
            }
            Pose::Tinker => {
                // two gears it has apart on the desk
                for (gx, gr, way) in [(cx - 0.20 * r, 0.30 * r, 1.0f32), (cx + 0.30 * r, 0.22 * r, -1.36)] {
                    let (gy, a0) = (desk - 0.08 * r, t as f32 * 0.8 * way);
                    let c = tones(mix(STEEL, w.hue.1, 0.2));
                    p.fill((gx - gr * 1.3, gy - gr * 1.3, gx + gr * 1.3, gy + gr * 1.3), |x, y, px, py| {
                        let (dx, dy) = (x - gx, (y - gy) / 0.82);
                        let (d, a) = (dx.hypot(dy) / gr, dy.atan2(dx) + a0);
                        let tooth = (a * 8.0 / std::f32::consts::TAU).rem_euclid(1.0) < 0.5;
                        let rim = if tooth { 1.22 } else { 1.0 };
                        (d <= rim && d > 0.28).then(|| if d > rim - 0.12 { c[1] } else { pick(&c, 0.62 - 0.22 * dx / gr - 0.2 * dy / gr, px, py, 0.3) })
                    });
                }
                arm(p, ls, (cx - 0.62 * r, desk - 0.02 * r), r, &skin, -1.0);
                arm(p, rs, (cx + 0.62 * r, desk - 0.06 * r + 0.05 * r * sn(1.9, 0.0)), r, &skin, 1.0);
            }
            Pose::Ask => {
                arm(p, ls, (cx - 0.55 * r, desk), r, &skin, -1.0);
                // it rings: three swings, then holds it up
                let u = at.since % 2.8;
                let loud = if calm || u > 1.4 { 0.0 } else { 1.0 - u as f32 / 1.4 };
                let swing = (u * std::f64::consts::TAU / 0.7).sin() as f32 * loud;
                let hand = (cx + 1.12 * r, cy - 0.54 * r);
                bell(p, hand, 14.0 + 22.0 * swing, r, 0.35 + 0.55 * loud, at.ends.1);
                arm(p, rs, hand, r, &skin, 1.0);
            }
            Pose::Done => {
                // what it wrote, sealed, held out to you
                // (one whose face sits low holds it lower)
                let up = if w.kind == Kind::Mushroom { 0.0 } else { 0.16 * r };
                let (ex, ey) = (cx, desk - up + 0.02 * r * sn(3.4, 0.2));
                let (ew, eh) = (0.46 * r, 0.30 * r);
                arm(p, ls, (ex - ew * 1.08, ey + 0.10 * r), r, &skin, -1.0);
                arm(p, rs, (ex + ew * 1.08, ey + 0.10 * r), r, &skin, 1.0);
                p.rect(ex - ew - one, ey - eh - one, ex + ew + one, ey + eh + one, INK);
                p.fill((ex - ew, ey - eh, ex + ew, ey + eh), |x, y, _, _| {
                    let (u, v) = ((x - ex).abs() / ew, (y - ey) / eh);
                    let fold = (v - (0.15 - 0.95 * u)).abs() < 0.10;
                    Some(if fold {
                        PAPER[0]
                    } else if v < 0.15 - 0.95 * u {
                        PAPER[2]
                    } else {
                        mix(PAPER[2], PAPER[1], 0.5)
                    })
                });
                p.ball((ex, ey + 0.04 * r, 0.10 * r, 0.10 * r), &tones(hex(0xd88a3a)), 0.3);
            }
            Pose::Idle => {
                // a mug in both hands, steam over it
                let (mx, my, mw) = (cx, desk - 0.10 * r, 0.20 * r);
                let c = tones(w.hue.0);
                p.rect(mx - mw - one, my - 0.22 * r - one, mx + mw + one, my + 0.22 * r + one, INK);
                p.fill((mx - mw, my - 0.22 * r, mx + mw, my + 0.22 * r), |x, y, px, py| {
                    Some(if y < my - 0.15 * r { hex(0x4a3428) } else { pick(&c, 0.62 - 0.35 * (x - mx) / mw, px, py, 0.4) })
                });
                arm(p, ls, (mx - 0.30 * r, my + 0.06 * r), r, &skin, -1.0);
                arm(p, rs, (mx + 0.30 * r, my + 0.06 * r), r, &skin, 1.0);
                steam(p, (mx, my - 0.26 * r), r, t, hex(0xdfe6f4));
            }
            Pose::Nap => {
                // its head on its arms
                arm(p, (ls.0 - 0.05 * r, ls.1 - 0.1 * r), (cx - 0.10 * r, at.back + 0.42 * depth), r, &skin, -1.0);
                arm(p, (rs.0 + 0.05 * r, rs.1 - 0.1 * r), (cx + 0.16 * r, at.back + 0.52 * depth), r, &skin, 1.0);
                for i in 0..3 {
                    // (three letters a third of the way apart, each smaller than that third)
                    let u = if calm { 0.15 + 0.33 * i as f32 } else { ((t / 5.4 + i as f64 / 3.0).fract()) as f32 };
                    let s = (0.11 + 0.05 * u) * r;
                    let (x, y) = (cx + (1.28 + 0.34 * u + 0.08 * (u * 9.0).sin()) * r, cy - (0.98 + 1.15 * u) * r);
                    let a = (u * 6.0).min(1.0) * ((1.0 - u) * 3.0).min(1.0) * 0.9;
                    let c = hex(0xcdd8ff);
                    let z = (one * 0.5).max(0.028 * r);
                    for (a0, b0) in [((-1.0, -1.0), (1.0, -1.0)), ((1.0, -1.0), (-1.0, 1.0)), ((-1.0, 1.0), (1.0, 1.0f32))] {
                        let (f, g): ((f32, f32), (f32, f32)) = (a0, b0);
                        let (f, g) = ((x + f.0 * s, y + f.1 * s), (x + g.0 * s, y + g.1 * s));
                        let d = (g.0 - f.0, g.1 - f.1);
                        let l2 = d.0 * d.0 + d.1 * d.1;
                        p.tint((f.0.min(g.0) - z, f.1.min(g.1) - z, f.0.max(g.0) + z, f.1.max(g.1) + z), |x, y, _, _| {
                            let v = (((x - f.0) * d.0 + (y - f.1) * d.1) / l2).clamp(0.0, 1.0);
                            ((x - f.0 - d.0 * v).hypot(y - f.1 - d.1 * v) <= z).then_some((c, a))
                        });
                    }
                }
            }
            Pose::Limit => {
                arm(p, ls, rest_l, r, &skin, -1.0);
                arm(p, rs, rest_r, r, &skin, 1.0);
                hourglass(p, ((cx - 1.34 * r).max(at.ends.0 + 0.26 * r + 3.0), desk + 0.02 * r), r, t, calm);
            }
        }
    }
}

/// Steam: three wisps that rise and fade.
pub fn steam(p: &mut Pt, (x0, y0): (f32, f32), r: f32, t: f64, c: Rgb) {
    let one = 1.0 / p.k as f32;
    for i in 0..3 {
        for j in 0..9 {
            let u = ((t / 4.2 + i as f64 * 0.31 + j as f64 * 0.018).fract()) as f32;
            let x = x0 + (i as f32 - 1.0) * 0.11 * r + (u * 7.0 + i as f32 * 2.0).sin() * 0.07 * r;
            let y = y0 - u * 0.75 * r;
            p.tint((x, y, x + one * 1.6, y + one * 1.6), |_, _, _, _| Some((c, 0.34 * (1.0 - u) * (u * 5.0).min(1.0))));
        }
    }
}

/// A hand bell, held by its handle with its mouth up: `lean` degrees to the right; `ring`: how
/// clear the rings beside its lip are (0..1), and none of them goes past `end`.
fn bell(p: &mut Pt, hand: (f32, f32), lean: f32, r: f32, ring: f32, end: f32) {
    let one = 1.0 / p.k as f32;
    let (gold, brass, wood) = (tones(hex(0xf0a83a)), tones(hex(0xc88a3a)), tones(hex(0x8a5a44)));
    // along it, from the hand to its mouth, and across it
    let (s, c) = lean.to_radians().sin_cos();
    let (ax, ay, nx, ny) = (s, -c, c, s);
    let (crown, long, deep) = (0.28 * r, 0.74 * r, 0.14 * r);
    let at = |d: f32, e: f32| (hand.0 + ax * d + nx * e, hand.1 + ay * d + ny * e);
    // half its width from the crown (0) to the lip (1): a round shoulder, a waist, a flare
    let wide = |u: f32| {
        if u < 0.16 {
            0.22 * r * (1.0 - ((0.16 - u) / 0.16).powi(2)).max(0.0).sqrt()
        } else {
            (0.20 + 0.10 * u + 0.17 * ((u - 0.58) / 0.42).max(0.0).powf(1.7)) * r
        }
    };
    let lip = wide(1.0);
    // (how far along and across, and whether that is in its open mouth, `o` larger)
    let spot = |x: f32, y: f32| {
        let (dx, dy) = (x - hand.0, y - hand.1);
        ((dx * ax + dy * ay - crown) / long, dx * nx + dy * ny)
    };
    let mouth = |u: f32, e: f32, o: f32| (e / (lip + o)).powi(2) + ((u - 1.0) * long / (deep + o)).powi(2) <= 1.0;
    // the handle
    let top = at(crown + 0.05 * r, 0.0);
    p.line(hand, top, 0.06 * r + one, INK);
    p.limb(hand, top, (0.06 * r, 0.05 * r), |_, e, x, y| pick(&wood, 0.5 - 0.25 * e, x, y, 0.3));
    let far = crown + long + lip;
    let all = (hand.0 - far, hand.1 - far, hand.0 + far, hand.1 + far);
    p.fill(all, |x, y, _, _| {
        let (u, e) = spot(x, y);
        (mouth(u, e, one) || ((-one / long..=1.0).contains(&u) && e.abs() <= wide(u.max(0.0)) + one)).then_some(INK)
    });
    p.fill(all, |x, y, px, py| {
        let (u, e) = spot(x, y);
        if mouth(u, e, 0.0) {
            // its lip, and the dark inside
            let v = (u - 1.0) * long / deep;
            return Some(if (e / (0.80 * lip)).powi(2) + (v / 0.66).powi(2) > 1.0 {
                gold[if u >= 1.0 || e < 0.0 { 5 } else { 4 }]
            } else if v < 0.2 {
                hex(0x3c1f16)
            } else {
                hex(0x6a3818)
            });
        }
        if !(0.0..=1.0).contains(&u) || e.abs() > wide(u) {
            return None;
        }
        let q = e / wide(u).max(0.01);
        let mut v = 0.55 - 0.34 * q;
        // a shine down its left, two bands round it, a light rim
        if (-0.66..-0.38).contains(&q) && (0.12..0.86).contains(&u) {
            v += 0.26;
        }
        if (0.60..0.68).contains(&u) || (0.20..0.25).contains(&u) {
            v -= 0.20;
        }
        if u > 0.86 {
            v += 0.12;
        }
        Some(pick(&gold, v.clamp(0.05, 0.97), px, py, 0.4))
    });
    // its clapper, over the lip; the knob on its crown
    for ((x, y), d, t) in [(at(crown + long + 0.06 * r, 0.10 * r), 0.095 * r, &brass), (at(crown, 0.0), 0.08 * r, &gold)] {
        p.ell(x, y, d + one, d + one, INK);
        p.ball((x, y, d, d), t, 0.3);
    }
    // the ring of it, at both ends of the lip
    let (m, thin) = (at(crown + long, 0.0), (0.026 * r).max(0.5 * one));
    for (d, much) in [(0.62 * r, 1.0), (0.76 * r, 0.65)] {
        p.tint((m.0 - d - 1.0, m.1 - d - 1.0, m.0 + d + 1.0, m.1 + d + 1.0), |x, y, _, _| {
            let (dx, dy) = (x - m.0, y - m.1);
            let h = dx.hypot(dy);
            let side = ((dx * nx + dy * ny) / h.max(0.01)).abs() > 0.96;
            (side && (h - d).abs() <= thin && x < end).then_some((hex(0xffd890), ring * much))
        });
    }
}

/// An hourglass with pale blue sand.
fn hourglass(p: &mut Pt, (x, y): (f32, f32), r: f32, t: f64, calm: bool) {
    let one = 1.0 / p.k as f32;
    let (w, h) = (0.26 * r, 0.45 * r);
    let cy = y - h;
    let wide = |v: f32| 0.07 * r + (w - 0.07 * r) * v.abs().powf(0.7);
    let (sand, glass) = (hex(0x9cc4f0), hex(0x31445e));
    let run = if calm { 0.4 } else { ((t / 24.0).fract()) as f32 };
    p.fill((x - w - one, cy - h, x + w + one, cy + h), |px, py, _, _| {
        let v = (py - cy) / h;
        let e = (px - x).abs();
        if e > wide(v) + one {
            return None;
        }
        if e > wide(v) - one * 0.5 {
            return Some(hex(0x8ea6c4));
        }
        let top = v < 0.0 && v > -0.86 + 0.80 * run;
        let heap = v > 0.88 - 0.62 * run + 0.5 * (e / w).powi(2) * 0.6;
        let fall = v >= 0.0 && e < one && !calm;
        Some(if top || heap || fall {
            sand
        } else if px < x - wide(v) * 0.4 {
            mix(glass, WHITE, 0.16)
        } else {
            glass
        })
    });
    for yy in [cy - h - 0.09 * r, cy + h] {
        p.rect(x - w - 2.0 * one, yy - one, x + w + 2.0 * one, yy + 0.09 * r + one, INK);
        p.rect(x - w - one, yy, x + w + one, yy + 0.09 * r, STEEL);
    }
}

/// A helper at the small table: a little one of its kind, `s` half its width, its foot at `at`.
pub fn helper(p: &mut Pt, kind: Kind, hue: (Rgb, Rgb), (x, y): (f32, f32), s: f32, t: f64, calm: bool) {
    let one = 1.0 / p.k as f32;
    let bob = if calm { 0.0 } else { ((t * 1.9).sin() as f32 * 0.5 + 0.5).round() * one };
    let cy = y - 0.8 * s + bob;
    let c = tones(base(kind));
    match kind {
        Kind::Marigold => {
            for i in 0..9 {
                let a = (-200.0 + i as f32 * 27.5f32).to_radians();
                p.ball((x + a.cos() * 1.0 * s, cy + a.sin() * 0.95 * s, 0.36 * s, 0.36 * s), &tones(hex(0xe08040)), 0.3);
            }
        }
        Kind::Sundew => {
            for i in 0..7 {
                let a = (-190.0 + i as f32 * 33.0f32).to_radians();
                let b = (x + a.cos() * 1.5 * s, cy + a.sin() * 1.45 * s);
                p.line((x, cy), b, 0.07 * s, hex(0xb04040));
                p.ell(b.0, b.1, 0.17 * s, 0.17 * s, hex(0xf0a0b0));
            }
        }
        _ => {}
    }
    p.ell(x, cy, s + one, 0.95 * s + one, INK);
    p.ball((x, cy, s, 0.95 * s), &c, 0.4);
    let d = tones(hue.0);
    p.fill((x - s, cy + 0.3 * s, x + s, cy + 0.75 * s), |px, py, a, b| {
        let (nx, ny) = ((px - x) / s, (py - cy) / (0.95 * s));
        (nx * nx + ny * ny <= 1.0).then(|| pick(&d, 0.62 - 0.2 * nx, a, b, 0.3))
    });
    match kind {
        Kind::Mushroom => {
            let t = tones(hex(0x6a62d0));
            p.fill((x - 1.5 * s, cy - 1.5 * s, x + 1.5 * s, cy - 0.15 * s), |px, py, a, b| {
                let (nx, ny) = ((px - x) / (1.45 * s), (py - cy + 0.2 * s) / (1.2 * s));
                (nx * nx + ny * ny <= 1.0 && ny <= 0.0).then(|| pick(&t, lit(nx, ny), a, b, 0.4))
            });
        }
        Kind::Flytrap => {
            for side in [-1.0f32, 1.0] {
                p.limb(
                    (x, cy - 0.85 * s),
                    (x + side * 0.55 * s, cy - 1.6 * s),
                    (0.18 * s, 0.30 * s),
                    |u, _, _, _| if u > 0.3 { hex(0xd8607a) } else { hex(0x6cb04c) },
                );
            }
        }
        _ => {
            for side in [-1.0f32, 1.0] {
                p.limb((x, cy - 0.9 * s), (x + side * 0.6 * s, cy - 1.5 * s), (0.08 * s, 0.2 * s), |_, _, _, _| LEAF);
            }
        }
    }
    let shut = !calm && (t / 3.7).fract() < 0.04;
    for side in [-1.0f32, 1.0] {
        p.ell(x + side * 0.38 * s, cy - 0.05 * s, (0.15 * s).max(one * 0.6), if shut { one * 0.5 } else { (0.21 * s).max(one * 0.6) }, EYE);
    }
    // the sheet it reads
    p.rect(x - 0.6 * s, y - 0.12 * s, x + 0.6 * s, y + one, PAPER[2]);
}
