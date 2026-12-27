//! The den itself: what stands still in it (walls, window, furniture, boards), painted once for a
//! layout, a species and a mood and then lit; and the few things that move in it.

use super::super::Clock;
use super::super::data::{Mood, Pose};
use super::Geo;
use super::paint::*;
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::garden::Garden;
use crate::ui::lab::Kind;

/// A species' own room.
pub struct Theme {
    /// the wall from its shade to its light
    pub wall: [Rgb; 3],
    pub dado: Rgb,
    pub wood: Rgb,
    pub floor: Rgb,
    /// what grows or glows in it
    pub life: Rgb,
}

pub fn theme(k: Kind) -> Theme {
    match k {
        // a potting shed lined with books: bottle green and plum
        Kind::Marigold => {
            Theme { wall: [hex(0x173a3e), hex(0x1f4d50), hex(0x2f6a66)], dado: hex(0x3c3560), wood: hex(0x6a5068), floor: hex(0x54465e), life: hex(0x62b060) }
        }
        // a glasshouse on the bog at dusk: blue glass, moss
        Kind::Flytrap => {
            Theme { wall: [hex(0x14304c), hex(0x1c4464), hex(0x2c6484)], dado: hex(0x2c4a48), wood: hex(0x4a6468), floor: hex(0x3c5058), life: hex(0x58a860) }
        }
        // inside a hollow log: violet wood, things that glow
        Kind::Mushroom => {
            Theme { wall: [hex(0x2c2258), hex(0x3c3074), hex(0x56469a)], dado: hex(0x3a2a5e), wood: hex(0x6a528c), floor: hex(0x4a3c6c), life: hex(0x58d8c8) }
        }
        // a study hung with threads of dew: deep rose and ink blue
        Kind::Sundew => {
            Theme { wall: [hex(0x44204a), hex(0x5c2c5e), hex(0x7c4076)], dado: hex(0x33305e), wood: hex(0x6a4a6e), floor: hex(0x50405e), life: hex(0x8ac0e8) }
        }
    }
}

/// The calm surfaces words stand on.
pub const SLATE: Rgb = hex(0x12151f);
pub const NICHE: Rgb = hex(0x110f19);
pub const BEAM: Rgb = hex(0x1a1522);
pub const PAPER: Rgb = hex(0xefe5cf);

/// Where the den's things stand, in standard px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// the scene: its left, its right, the ceiling (under the tapestry), the floor's front edge
    pub x0: f32,
    pub x1: f32,
    pub top: f32,
    pub floor: f32,
    /// the agent: its middle, half its body
    pub cx: f32,
    pub r: f32,
    /// the desk's top: back and front edge; and its ends
    pub back: f32,
    pub front: f32,
    pub desk: (f32, f32),
    /// the window (left, top, right, bottom)
    pub win: (f32, f32, f32, f32),
    /// the glass of context (its middle, half its width, its mouth, its foot)
    pub glass: (f32, f32, f32, f32),
    pub lamp: (f32, f32),
    /// its screen (its middle, half its width and height): on the desk or, in a narrow room, on the
    /// wall, where it doesn't hide the glass
    pub screen: (f32, f32, f32, f32),
    pub narrow: bool,
    /// the helpers' table, where there is room for one (its middle, half its width)
    pub table: Option<(f32, f32)>,
}

pub fn place(g: &Geo) -> Place {
    let s = g.scene;
    let (x0, x1) = (s.x as f32 * 2.0, (s.x + s.width) as f32 * 2.0);
    let (top, floor) = (s.y as f32 * 4.0, (s.y + s.height) as f32 * 4.0);
    let (w, h) = (x1 - x0, floor - top);
    let r = (h / 3.86).min(w / 3.55).min(48.0);
    let wide = w > 4.9 * r;
    let cx = x0 + if wide { w * 0.40 } else { w * 0.445 };
    let front = floor - 0.44 * r;
    let back = front - 0.36 * r;
    let gw = (0.26 * r).clamp(5.0, 9.0);
    let gx = if wide { cx + 2.25 * r } else { x1 - gw - 2.5 };
    let tall = h > 5.2 * r;
    let win = if tall {
        (x0 + 8.0, top + 7.0, x0 + (w * 0.66).min(70.0), back - 3.15 * r)
    } else {
        (x0 + 4.0, top + 7.0, (cx - 0.95 * r).max(x0 + 22.0), top + (h * 0.56).min(1.9 * r))
    };
    let table = (wide && x1 - gx - gw > 0.85 * r).then_some(((gx + gw + x1) / 2.0, (x1 - gx - gw) * 0.42));
    Place {
        x0,
        x1,
        top,
        floor,
        cx,
        r,
        back,
        front,
        desk: ((cx - 1.72 * r).max(x0 + 2.0), (cx + 1.74 * r).min(gx - gw - 1.5)),
        win,
        glass: (gx, gw, floor - if wide { 2.6 * r } else { 2.35 * r }, floor - 2.0),
        lamp: (if tall { x0 + w * 0.80 } else { cx + 0.98 * r }, top + if tall { 22.0 } else { 4.0 }),
        screen: if wide { (cx + 1.30 * r, back - 0.36 * r, 0.46 * r, 0.40 * r) } else { (cx + 1.42 * r, floor - 2.83 * r, 0.42 * r, 0.32 * r) },
        narrow: !wide,
        table,
    }
}

// ------------------------------------------------------------------ the room, painted once

fn wall(p: &mut Pt, th: &Theme, kind: Kind, g: &Geo, pl: &Place) {
    let w = g.w as f32 * 2.0;
    let (y0, y1) = (g.head.height as f32 * 4.0, pl.floor);
    let dado = y1 - (0.30 * (y1 - pl.top)).clamp(22.0, 44.0);
    let (lo, mid, hi) = (th.wall[0], th.wall[1], th.wall[2]);
    p.fill((0.0, y0, w, dado), |x, y, px, py| {
        let v = weave(px, py) * 0.06;
        Some(match kind {
            Kind::Marigold => {
                // wallpaper: sprigs in a lattice
                let (gw, gh) = (18.0, 16.0);
                let row = (y / gh).floor();
                let (u, q) = ((x + if row as i32 % 2 == 0 { 0.0 } else { gw / 2.0 }).rem_euclid(gw) - gw / 2.0, y.rem_euclid(gh) - gh / 2.0);
                let stem = u.abs() < 0.5 && (-3.0..5.0).contains(&q);
                let leaf = |dx: f32, dy: f32, up: f32| ((u - dx) * 0.8 + (q - dy) * up).abs() < 1.2 && ((u - dx) * up - (q - dy) * 0.8).abs() < 2.4;
                let bud = u.hypot(q + 4.6) < 1.7;
                let stripe = (x / 9.0).floor() as i32 % 2 == 0;
                let b = if stripe { mix(lo, mid, 0.45 + v) } else { mix(lo, mid, 0.75 + v) };
                if bud {
                    mix(b, hi, 0.95)
                } else if stem || leaf(2.2, 0.4, -0.8) || leaf(-2.2, 2.2, 0.8) {
                    mix(b, hi, 0.62)
                } else {
                    b
                }
            }
            Kind::Flytrap => {
                // panes of old glass in lead, leaves pressed to them from outside
                let (gw, gh) = (16.0, 22.0);
                let (u, q) = (x.rem_euclid(gw), y.rem_euclid(gh));
                let (c, r) = ((x / gw).floor() as i32, (y / gh).floor() as i32);
                if u < 1.2 || q < 1.2 {
                    mix(hi, mid, if u < 0.6 || q < 0.6 { 0.15 } else { 0.7 })
                } else {
                    let far = mix(lo, mid, 0.35 + 0.4 * rnd(c, r) + v);
                    let leaf = ((u - 8.0 + 3.0 * rnd(c, 7)).abs() * 1.6 + (q - gh) * 0.5 + 8.0 * rnd(r, c + 40)) < 0.0 && rnd(c, r + 9) > 0.4;
                    let shine = ((u + q) - 9.0 - 8.0 * rnd(r, c)).abs() < 1.3;
                    if leaf {
                        mix(far, hex(0x2c6a50), 0.55)
                    } else if shine {
                        mix(far, hi, 0.5)
                    } else {
                        far
                    }
                }
            }
            Kind::Mushroom => {
                // the grain of the log, running round knots
                let (kx, ky) = ((x / 46.0).floor(), (y / 52.0).floor());
                let (cx, cy) = (kx * 46.0 + 12.0 + 22.0 * rnd(kx as i32, ky as i32), ky * 52.0 + 14.0 + 24.0 * rnd(ky as i32, kx as i32 + 5));
                let d = (x - cx).hypot((y - cy) * 0.45);
                let near = (1.0 - d / 17.0).max(0.0);
                let g = (x * 0.26 + (y * 0.05 + x * 0.02).sin() * 1.3) * (1.0 - near) + d * 0.75 * near;
                let line = g.rem_euclid(1.0);
                let b = mix(lo, mid, 0.35 + 0.5 * rnd(g.floor() as i32, 3) + v);
                if line < 0.16 {
                    mix(b, DEEP, 0.4)
                } else if line > 0.86 {
                    mix(b, hi, 0.45)
                } else {
                    b
                }
            }
            Kind::Sundew => {
                // threads hung in arcs, a drop where each is lowest
                let gw = 24.0;
                let c = (x / gw).floor() as i32;
                let u = x.rem_euclid(gw) / gw * 2.0 - 1.0;
                let b = mix(lo, mid, 0.5 + 0.18 * (x * 0.07).sin() + v);
                let mut o = b;
                for j in 0..14 {
                    let at = y0 + j as f32 * 15.0 + 5.0 * rnd(c, j) + 7.0 * (1.0 - u * u);
                    if (y - at).abs() < 0.5 {
                        o = mix(b, hi, 0.55);
                    }
                    if (u * gw / 2.0).hypot(y - y0 - j as f32 * 15.0 - 5.0 * rnd(c, j) - 8.4) < 1.5 {
                        o = mix(hi, th.life, 0.55);
                    }
                }
                o
            }
        })
    });
    // the boards under it, and the rail
    let bt = tones(th.dado);
    p.fill((0.0, dado, w, y1), |x, y, px, py| {
        let (c, u) = ((x / 11.0).floor() as i32, x.rem_euclid(11.0));
        if y < dado + 1.0 {
            return Some(bt[5]);
        }
        if y < dado + 3.0 {
            return Some(bt[3]);
        }
        if y < dado + 4.0 {
            return Some(bt[0]);
        }
        let grain = rnd(px / 3, py / 9 + c * 13) < 0.10;
        Some(if u < 1.0 {
            bt[0]
        } else if u < 2.0 {
            bt[3]
        } else {
            pick(&bt, 0.40 + 0.08 * rnd(c, 1) - if grain { 0.12 } else { 0.0 }, px, py, 0.2)
        })
    });
    // the floor: boards that run to the back
    let fy = y1 - 9.0;
    let ft = tones(th.floor);
    p.fill((0.0, fy, w, y1), |x, y, px, py| {
        let d = (y - fy) / 9.0;
        let vx = w * 0.3 + (x - w * 0.3) / (0.86 + 0.14 * d);
        let (c, u) = ((vx / 13.0).floor() as i32, vx.rem_euclid(13.0));
        Some(if y < fy + 1.0 {
            ft[0]
        } else if u < 0.9 {
            ft[1]
        } else {
            pick(&ft, 0.46 + 0.16 * d + 0.10 * rnd(c, 8), px, py, 0.3)
        })
    });
}

/// The window's frame, its sill and curtains; returns the px the sky shows through.
fn window(p: &mut Pt, th: &Theme, kind: Kind, hue: (Rgb, Rgb), pl: &Place) -> Vec<(i32, i32)> {
    let (x0, y0, x1, y1) = pl.win;
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (hw, hh) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
    let wood = tones(mix(th.wood, WHITE, 0.10));
    // (how far inside its edge a point is, in px: each species has its own window)
    let depth = move |x: f32, y: f32| -> f32 {
        match kind {
            // an arch
            Kind::Marigold | Kind::Flytrap => {
                let ay = y0 + hw.min(hh * 1.2);
                if y >= ay { (hw - (x - cx).abs()).min(y1 - y) } else { (1.0 - ((x - cx) / hw).hypot((y - ay) / (ay - y0))) * hw.min(ay - y0) }
            }
            // a round hole in the log
            Kind::Mushroom => (1.0 - ((x - cx) / hw).hypot((y - cy) / hh)) * hw.min(hh),
            // six sides
            Kind::Sundew => {
                let (a, b) = ((x - cx).abs() / hw, (y - cy).abs() / hh);
                (1.0 - b).min(1.0 - a * 0.75 - b * 0.5 + 0.25).min(1.0 - a) * hw.min(hh)
            }
        }
    };
    let mut glass = vec![];
    p.fill((x0 - 1.0, y0 - 1.0, x1 + 1.0, y1 + 1.0), |x, y, px, py| {
        let d = depth(x, y);
        if d < 0.0 {
            return None;
        }
        if d < 3.2 {
            return Some(if d < 0.6 {
                wood[0]
            } else if d < 1.6 {
                wood[if y < cy { 4 } else { 2 }]
            } else if d < 2.7 {
                wood[2]
            } else {
                wood[0]
            });
        }
        // the bars
        let bar = match kind {
            Kind::Mushroom => (x - cx).abs() < 0.8 || (y - cy).abs() < 0.8,
            Kind::Sundew => ((x - cx) * 0.5 - (y - cy)).abs() < 0.7 || ((x - cx) * 0.5 + (y - cy)).abs() < 0.7,
            _ => (x - cx).abs() < 0.8 || (y - (y0 + hh * 1.05)).abs() < 0.8,
        };
        if bar {
            return Some(wood[if py % 2 == 0 { 2 } else { 1 }]);
        }
        glass.push((px, py));
        Some(hex(0x101828))
    });
    // the sill, and a pot on it
    let sy = if kind == Kind::Mushroom { cy + hh } else { y1 };
    p.rect(x0 - 3.0, sy, x1 + 3.0, sy + 3.0, wood[3]);
    p.rect(x0 - 3.0, sy, x1 + 3.0, sy + 1.0, wood[5]);
    p.rect(x0 - 3.0, sy + 3.0, x1 + 3.0, sy + 4.0, wood[0]);
    // curtains in the project's colour, drawn back
    if !matches!(kind, Kind::Mushroom) {
        let ct = tones(hue.0);
        for side in [-1.0f32, 1.0] {
            let edge = cx + side * (hw + 2.0);
            p.fill((x0 - 5.0, y0 - 3.0, x1 + 5.0, sy + 2.0), |x, y, px, py| {
                let v = (y - y0 + 3.0) / (sy - y0 + 5.0);
                // (full at the top, tied at two thirds, loose under it)
                let wide = hw * (0.52 - 0.40 * ease(v / 0.62) + 0.16 * ease((v - 0.64) / 0.3));
                let u = (edge - x) * side;
                if u < -2.5 || u > wide {
                    return None;
                }
                let fold = ((u + 2.5) / (wide + 2.5) * 4.0 * std::f32::consts::PI).cos();
                if (v - 0.64).abs() < 0.025 {
                    return Some(tones(hue.1)[4]);
                }
                Some(pick(&ct, 0.50 + 0.20 * fold - 0.1 * v, px, py, 0.4))
            });
        }
        p.rect(x0 - 8.0, y0 - 5.0, x1 + 8.0, y0 - 3.5, wood[1]);
        p.rect(x0 - 8.0, y0 - 6.0, x1 + 8.0, y0 - 5.0, wood[4]);
        glass.retain(|&(x, y)| p.cv.get(x, y) == hex(0x101828));
    }
    glass
}

fn books(p: &mut Pt, (x0, x1): (f32, f32), y: f32, h: f32, hue: (Rgb, Rgb), seed: i32) {
    let covers = [hue.0, hex(0x3a6a8a), hex(0x6a5a9a), mix(hue.1, DEEP, 0.2), hex(0x4a7a6a), hex(0x8a4a7a), hex(0x8e94b0)];
    let mut x = x0;
    let mut i = 0;
    while x < x1 - 2.0 {
        let n = rnd(seed + i, 3);
        if rnd(seed + i, 17) > 0.88 {
            x += 4.0;
            i += 1;
            continue;
        }
        let w = (2.0 + (n * 3.0).floor()).min(x1 - x);
        let hh = h * (0.68 + 0.30 * rnd(seed + i, 5));
        let t = tones(covers[(rnd(seed + i, 8) * covers.len() as f32) as usize % covers.len()]);
        p.rect(x, y - hh, x + w, y, t[2]);
        p.rect(x, y - hh, x + 1.0, y, t[3]);
        p.rect(x + w - 0.5, y - hh, x + w, y, t[0]);
        p.rect(x, y - hh, x + w, y - hh + 0.5, t[4]);
        p.rect(x, y - hh * 0.75, x + w, y - hh * 0.75 + 1.0, t[4]);
        x += w;
        i += 1;
    }
}

fn shelf(p: &mut Pt, th: &Theme, (x0, x1, y): (f32, f32, f32)) {
    let t = tones(th.wood);
    p.rect(x0, y, x1, y + 2.0, t[3]);
    p.rect(x0, y, x1, y + 0.5, t[5]);
    p.rect(x0, y + 2.0, x1, y + 3.0, t[0]);
    for x in [x0 + 4.0, x1 - 6.0] {
        p.rect(x, y + 3.0, x + 2.0, y + 6.0, t[2]);
        p.rect(x, y + 6.0, x + 1.0, y + 7.0, t[1]);
    }
}

/// A plant in a pot of the species' own room.
fn plant(p: &mut Pt, th: &Theme, kind: Kind, (x, y): (f32, f32), s: f32, hue: (Rgb, Rgb), seed: i32) {
    let pot = tones(mix(hue.0, th.wood, 0.35));
    p.limb((x, y - 0.32 * s), (x, y - 0.12 * s), (0.28 * s, 0.22 * s), |_, e, px, py| pick(&pot, 0.5 + 0.28 * e, px, py, 0.4));
    p.rect(x - 0.32 * s, y - 0.50 * s, x + 0.32 * s, y - 0.40 * s, pot[4]);
    let t = tones(th.life);
    match kind {
        Kind::Mushroom => {
            for (dx, h, w) in [(-0.20f32, 0.50f32, 0.22f32), (0.16, 0.85, 0.30), (0.02, 0.32, 0.14)] {
                p.line((x + dx * s * 0.6, y - 0.45 * s), (x + dx * s, y - (0.45 + h) * s), 0.05 * s, mix(th.life, WHITE, 0.5));
                p.fill((x + (dx - w) * s, y - (0.45 + h + w) * s, x + (dx + w) * s, y - (0.42 + h) * s), |px, py, a, b| {
                    let (u, v) = ((px - x - dx * s) / (w * s), (py - y + (0.45 + h) * s) / (w * s));
                    (u * u + v * v <= 1.0 && v < 0.2).then(|| pick(&t, 0.75 - 0.25 * u + 0.2 * -v, a, b, 0.4))
                });
            }
        }
        _ => {
            for i in 0..7 {
                let a = (-90.0 + (i as f32 - 3.0) * 25.0 + 8.0 * rnd(seed, i)).to_radians();
                let l = s * (0.85 + 0.35 * rnd(seed + 3, i)) * if i == 3 { 1.25 } else { 1.0 };
                let b = (x + a.cos() * l * 0.8, y - 0.45 * s + a.sin() * l);
                p.limb((x, y - 0.45 * s), b, (0.05 * s, 0.13 * s), |u, e, px, py| pick(&t, 0.35 + 0.35 * u - 0.15 * e, px, py, 0.5));
                if kind == Kind::Sundew {
                    p.ell(b.0, b.1 - 0.05 * s, 0.09 * s, 0.09 * s, hex(0xe890a8));
                }
            }
        }
    }
}

fn furniture(p: &mut Pt, th: &Theme, kind: Kind, hue: (Rgb, Rgb), pl: &Place, seed: i32) {
    let r = pl.r;
    // a rug in the project's colour
    let (rx, ry) = (pl.cx + 0.1 * r, pl.floor - 4.0);
    let (rt, rl) = (tones(hue.0), tones(mix(hue.1, WHITE, 0.1)));
    p.fill((rx - 2.1 * r, ry - 4.0, rx + 2.1 * r, ry + 4.0), |x, y, px, py| {
        let d = ((x - rx) / (2.05 * r)).powi(2) + ((y - ry) / 3.8).powi(2);
        (d <= 1.0).then(|| if (0.62..0.80).contains(&d) { rl[3] } else { pick(&rt, 0.55, px, py, 0.5) })
    });
    // shelves on the wall where it is free: over the glass, and beside
    let wide = pl.table.is_some();
    if wide {
        let (a, b) = (pl.cx + 1.95 * r, pl.x1 - 6.0);
        let y = pl.top + 0.95 * r;
        shelf(p, th, (a, b, y));
        books(p, (a + 3.0, a + (b - a) * 0.55), y, 0.46 * r, hue, seed);
        plant(p, th, kind, (a + (b - a) * 0.72, y), 0.52 * r, hue, seed);
        jar(p, (a + (b - a) * 0.90, y), 0.30 * r, th.life);
    } else if pl.win.3 < pl.back - 3.0 * r {
        // (a tall room: a shelf under its lamp, and one more where what the agent holds up, and its
        // screen, don't reach)
        let (a, b, y) = (pl.win.2 + 5.0, pl.x1 - 3.0, pl.top + 54.0);
        let free = |y: f32| b - a > 18.0 && y < pl.floor - 3.45 * r;
        if free(y) {
            shelf(p, th, (a, b, y));
            books(p, (a + 2.0, b - 9.0), y, 14.0, hue, seed);
            jar(p, (b - 5.0, y), 8.0, th.life);
        }
        if free(y + 34.0) {
            plant(p, th, kind, ((a + b) / 2.0, y + 34.0), 14.0, hue, seed);
            shelf(p, th, (a, b, y + 34.0));
        }
    }
    // on the window sill
    if pl.win.2 - pl.win.0 > 24.0 {
        plant(p, th, kind, (pl.win.0 + 7.0, pl.win.3), 11.0, hue, seed + 4);
    }
    // the helpers' table
    if let Some((tx, tw)) = pl.table {
        let t = tones(th.wood);
        let y = pl.floor - 0.62 * r;
        p.rect(tx - tw + 3.0, y, tx - tw + 5.5, pl.floor - 3.0, t[1]);
        p.rect(tx + tw - 5.5, y, tx + tw - 3.0, pl.floor - 3.0, t[1]);
        p.rect(tx - tw, y, tx + tw, y + 4.0, t[3]);
        p.rect(tx - tw, y, tx + tw, y + 1.0, t[5]);
        p.rect(tx - tw, y + 4.0, tx + tw, y + 5.0, t[0]);
    }
    // the desk: a thick top seen a little from above, drawers under it
    let (x0, x1) = pl.desk;
    let t = tones(th.wood);
    let one = 1.0 / p.k as f32;
    p.rect(x0 + 3.0, pl.front, x1 - 3.0, pl.floor - 2.0, t[1]);
    p.fill((x0 + 3.0, pl.front + 3.0, x1 - 3.0, pl.floor - 2.0), |x, y, px, py| {
        let w = (x1 - x0 - 6.0) / 3.0;
        let (c, u) = (((x - x0 - 3.0) / w) as i32, (x - x0 - 3.0).rem_euclid(w));
        let v = (y - pl.front - 3.0) / (pl.floor - 5.0 - pl.front);
        let edge = u < 1.0 || u > w - 1.0 || v < 0.06;
        let knob = (u - w / 2.0).hypot(y - pl.front - 3.0 - 0.45 * (pl.floor - 5.0 - pl.front)) < 1.3 && c != 1;
        Some(if knob {
            hex(0xb8c0d4)
        } else if edge {
            t[0]
        } else {
            pick(&t, 0.36 + 0.05 * c as f32, px, py, 0.2)
        })
    });
    p.fill((x0, pl.back, x1, pl.front), |x, y, px, py| {
        // (the back edge is a little shorter: it lies flat)
        let d = (y - pl.back) / (pl.front - pl.back);
        let inset = 4.0 * (1.0 - d);
        if x < x0 + inset || x > x1 - inset {
            return None;
        }
        let g = ((y * 1.7 + (x * 0.05).sin() * 1.4) * 0.8).rem_euclid(1.0);
        Some(if d < 0.04 { t[2] } else { pick(&t, 0.60 + 0.08 * d - if g < 0.2 { 0.10 } else { 0.0 }, px, py, 0.35) })
    });
    p.rect(x0, pl.front, x1, pl.front + 2.5, t[4]);
    p.rect(x0, pl.front, x1, pl.front + one, t[5]);
    p.rect(x0, pl.front + 2.5, x1, pl.front + 3.5, t[0]);
    // its things: books at one end
    let hb = 0.40 * r;
    if pl.desk.0 < pl.cx - 1.35 * r {
        books(p, (x0 + 4.0, pl.cx - 1.12 * r), pl.back + 2.0, hb, hue, seed + 30);
    }
}

fn jar(p: &mut Pt, (x, y): (f32, f32), s: f32, life: Rgb) {
    p.limb((x, y - 0.75 * s), (x, y - 0.34 * s), (0.34 * s, 0.34 * s), |u, e, _, _| {
        if e.abs() > 0.8 {
            hex(0x8aa4c4)
        } else if u > 0.4 {
            mix(life, DEEP, 0.2)
        } else {
            hex(0x2a3c52)
        }
    });
    p.rect(x - 0.22 * s, y - 1.28 * s, x + 0.22 * s, y - 1.04 * s, hex(0x9a8494));
}

/// How large the lamp is: smaller in a small room.
fn lamp_size(pl: &Place) -> f32 {
    (pl.r / 27.0).clamp(0.7, 1.15)
}

/// The lamp's shade on its cord.
fn lamp(p: &mut Pt, th: &Theme, pl: &Place, on: f32) {
    let ((x, y), s) = (pl.lamp, lamp_size(pl));
    let t = tones(mix(th.wood, hex(0x8a94b8), 0.45));
    p.rect(x - 0.5, pl.top - 2.0, x + 0.5, y, t[0]);
    p.fill((x - 9.0 * s, y, x + 9.0 * s, y + 8.0 * s), |px, py, a, b| {
        let v = (py - y) / (7.0 * s);
        ((px - x).abs() <= (2.2 + 6.2 * v.clamp(0.0, 1.0).powf(0.8)) * s && v <= 1.0).then(|| pick(&t, 0.62 - 0.04 * (px - x) / s, a, b, 0.3))
    });
    p.ell(x, y + 7.6 * s, 3.4 * s, 2.4 * s, mix(hex(0x4a5060), hex(0xfff6e0), on));
}

/// Wood round a calm surface.
pub fn frame(p: &mut Pt, (x0, y0, x1, y1): (f32, f32, f32, f32), wood: Rgb, face: Rgb) {
    let t = tones(wood);
    p.shade(x0 - 1.0, y1 + 2.0, x1 + 3.0, y1 + 4.0, DEEP, 0.45);
    p.shade(x1 + 2.0, y0 + 1.0, x1 + 4.0, y1 + 2.0, DEEP, 0.35);
    p.rect(x0 - 2.0, y0 - 2.0, x1 + 2.0, y1 + 2.0, t[0]);
    p.rect(x0 - 1.5, y0 - 1.5, x1 + 1.5, y1 + 1.5, t[2]);
    p.rect(x0 - 1.5, y0 - 1.5, x1 + 1.5, y0 - 1.0, t[4]);
    p.rect(x0 - 1.5, y0 - 1.5, x0 - 1.0, y1 + 1.5, t[3]);
    p.rect(x0 - 0.5, y0 - 0.5, x1 + 0.5, y1 + 0.5, t[0]);
    p.rect(x0, y0, x1, y1, face);
}

/// What the light of a room is: its ambient, its lamp (colour, how strong).
fn light_of(m: Mood, day: f32) -> (Rgb, Rgb, f32) {
    let day = day * 0.16;
    match m {
        Mood::Warm => ([0.66 + day, 0.56 + day, 0.58 + day], [1.0, 0.74, 0.40], 0.98),
        Mood::Lively => ([0.60 + day, 0.64 + day, 0.76 + day], [1.0, 0.95, 0.84], 0.92),
        Mood::Soft => ([0.52 + day, 0.54 + day, 0.68 + day], [1.0, 0.92, 0.82], 0.46),
        Mood::Moon => ([0.34 + day, 0.40 + day, 0.68 + day], [0.5, 0.62, 1.0], 0.0),
        Mood::Cold => ([0.42 + day, 0.52 + day, 0.68 + day], [0.62, 0.80, 1.0], 0.34),
    }
}

/// How much daylight an hour has (0 at night, 1 at noon).
pub fn daylight(hour: f64) -> f32 {
    ease(((hour - 5.2) / 2.4) as f32).min(ease(((20.4 - hour) / 2.4) as f32))
}

/// The still room: the picture without anyone or anything that moves, and where the sky shows.
pub struct Still {
    pub cv: Canvas,
    pub glass: Vec<(i32, i32)>,
}

#[allow(clippy::too_many_arguments)]
pub fn still(g: &Geo, k: i32, kind: Kind, hue: (Rgb, Rgb), m: Mood, hour: f64, seed: i32) -> Still {
    let mut cv = Canvas::new(g.w as i32 * 2 * k, g.h as i32 * 4 * k);
    let th = theme(kind);
    let pl = place(g);
    let mut p = Pt { cv: &mut cv, k };
    wall(&mut p, &th, kind, g, &pl);
    let glass = window(&mut p, &th, kind, hue, &pl);
    furniture(&mut p, &th, kind, hue, &pl, seed);
    // the light on it
    let day = daylight(hour);
    let (amb, lc, on) = light_of(m, day);
    let w = g.w as f32 * 2.0;
    let (lx, ly) = (pl.lamp.0, pl.lamp.1 + 8.0 * lamp_size(&pl));
    let reach = (pl.floor - ly) * 1.15;
    let (wx0, wy0, wx1, wy1) = pl.win;
    let shaft = if m == Mood::Moon || day < 0.5 { [0.46, 0.60, 1.0] } else { [0.95, 0.96, 0.92] };
    let sun = if m == Mood::Moon { 0.62 } else { 0.10 + 0.26 * day };
    let letter = (m == Mood::Warm).then_some(g.now);
    let light = |x: f32, y: f32, px: i32, py: i32| -> Rgb {
        let wv = weave(px, py);
        // the lamp: a pool under it, in steps
        let (dx, dy) = ((x - lx) / reach, (y - ly) / reach);
        let d = (dx * dx * 0.8 + dy * dy * if dy < 0.0 { 7.0 } else { 0.85 }).sqrt();
        let pool = (((1.0 - d).max(0.0).powf(1.2) * 9.0 + wv).floor() / 9.0).max(0.0) * on;
        // the window's light falls to the right, across the floor
        let fall = (y - wy0) * 0.62;
        let (a, b) = (x - wx0 - fall, wx1 + fall * 0.35 - x);
        let beam = if y > wy0 && a > 0.0 && b > 0.0 {
            let far = 1.0 - (y - wy1).max(0.0) / (pl.floor - wy1 + 30.0);
            ((a.min(b) / 7.0).min(1.0) * far * 4.0 + wv).floor().max(0.0) / 4.0 * sun
        } else {
            0.0
        };
        // what is written to you shines on the wall round it
        let glow = letter.map_or(0.0, |r| {
            let (x0, y0, x1, y1) = cells(r);
            let d = (x0 - x).max(x - x1).max(0.0).hypot((y0 - y).max(y - y1).max(0.0));
            (((1.0 - d / 34.0).max(0.0) * 6.0 + wv).floor() / 6.0).max(0.0) * 0.7
        });
        // (corners go dark)
        let edge = 1.0 - 0.24 * ((x / w * 2.0 - 1.0).abs().powi(4)) - 0.16 * (1.0 - ((y - pl.top) / 30.0).clamp(0.0, 1.0));
        [0, 1, 2].map(|i| amb[i] * edge + lc[i] * pool + shaft[i] * beam + [1.0, 0.68, 0.30][i] * glow)
    };
    let (cw, kf) = (cv.w, k as f32);
    for py in g.head.height as i32 * 4 * k..((pl.floor * kf) as i32).min(cv.h) {
        for px in 0..cw {
            let c = &mut cv.px[(py * cw + px) as usize];
            *c = times(*c, light((px as f32 + 0.5) / kf, (py as f32 + 0.5) / kf, px, py));
        }
    }
    let mut p = Pt { cv: &mut cv, k };
    lamp(&mut p, &th, &pl, if on > 0.5 { 1.0 } else { on });
    if on > 0.0 {
        let c = [lc[0] * 255.0, lc[1] * 255.0, lc[2] * 255.0];
        p.glow(lx, ly, 20.0, c, 0.34 * on);
    }
    boards(&mut p, &th, g, hue, m);
    Still { cv, glass }
}

/// Cells as a box in standard px.
pub fn cells(r: ratatui::layout::Rect) -> (f32, f32, f32, f32) {
    (r.x as f32 * 2.0, r.y as f32 * 4.0, (r.x + r.width) as f32 * 2.0, (r.y + r.height) as f32 * 4.0)
}

/// The beam over the room, the boards on its wall, the cabinet along the front: calm surfaces with
/// wood round them.
fn boards(p: &mut Pt, th: &Theme, g: &Geo, hue: (Rgb, Rgb), m: Mood) {
    let w = g.w as f32 * 2.0;
    let one = 1.0 / p.k as f32;
    // the beam
    let h = g.head.height as f32 * 4.0;
    let t = tones(th.wood);
    p.fill((0.0, 0.0, w, h), |x, y, px, py| {
        let g = ((y * 0.8 + (x * 0.021).sin() * 1.2 + (x * 0.11).sin() * 0.3) * 0.9).rem_euclid(1.0);
        Some(if g < 0.14 {
            mix(BEAM, DEEP, 0.5)
        } else if rnd(px / 7, py) > 0.94 {
            mix(BEAM, t[2], 0.12)
        } else {
            BEAM
        })
    });
    // (a low one has its lip under its last line of words)
    let lip = if g.head.height < 3 { h + 1.0 } else { h };
    p.rect(0.0, lip - 1.0, w, lip, t[3]);
    p.rect(0.0, lip - one, w, lip, t[0]);
    p.shade(0.0, lip, w, lip + 2.0, DEEP, 0.5);
    // what it says now: a letter when it is for you, else the slate
    let wood = match m {
        Mood::Cold => mix(th.wood, hex(0x6a86a8), 0.4),
        Mood::Moon => mix(th.wood, hex(0x3a4a8a), 0.45),
        _ => th.wood,
    };
    frame(p, cells(g.log), wood, SLATE);
    if let Some(r) = g.todo {
        frame(p, cells(r), wood, SLATE);
    }
    let (x0, y0, x1, y1) = cells(g.now);
    if m == Mood::Warm {
        p.shade(x0 + 1.0, y0 + 2.0, x1 + 3.0, y1 + 3.0, DEEP, 0.5);
        p.rect(x0 - 2.0, y0 - 2.0, x1 + 2.0, y1 + 2.0, hex(0xb89a6e));
        p.fill((x0 - 1.5, y0 - 1.5, x1 + 1.5, y1 + 1.5), |x, y, px, py| {
            let edge = (x - x0 + 1.5).min(x1 + 1.5 - x).min(y - y0 + 1.5).min(y1 + 1.5 - y);
            Some(if edge < 1.0 {
                hex(0xfffaec)
            } else if rnd(px / 3, py * 7) > 0.975 {
                mix(PAPER, hex(0xd8c8a4), 0.4)
            } else {
                PAPER
            })
        });
        // held to the wall by two pins, clear of its words
        for x in [x0 + 0.8, x1 - 0.8] {
            p.ell(x, y0 + 0.5, 1.8, 1.8, hex(0x9a4a1a));
            p.ell(x - 0.4, y0, 0.9, 0.9, hex(0xffc060));
        }
    } else {
        frame(p, (x0, y0, x1, y1), wood, SLATE);
    }
    // the cabinet: a lip, then niches
    let y0 = g.base.y as f32 * 4.0;
    let y1 = (g.base.y + g.base.height) as f32 * 4.0;
    let ct = tones(wood);
    p.rect(0.0, y0 - 1.0, w, y1, ct[1]);
    for (_, r) in &g.cubs {
        let (a, b, c, d) = cells(*r);
        p.rect(a - 1.5, b - 0.5, c + 1.5, d + 0.5, ct[0]);
        p.rect(a - 0.5, b, c + 0.5, d, NICHE);
        // (its ceiling is in shade, its floor catches some light)
        p.shade(a - 0.5, b, c + 0.5, b + 1.0, hex(0x06050c), 0.6);
        p.rect(a - 1.5, d + 0.5, c + 1.5, d + 1.0, ct[3]);
    }
    p.rect(0.0, y0 - 3.0, w, y0, ct[4]);
    p.rect(0.0, y0 - 3.0, w, y0 - 3.0 + one, ct[5]);
    p.rect(0.0, y0 - one, w, y0, ct[0]);
    // a ribbon in its project's colour at each end of the beam
    for x in [0.0, w - 3.0] {
        p.rect(x, 0.0, x + 3.0, h - 1.0, hue.0);
        p.rect(x + 1.0, 0.0, x + 2.0, h - 1.0, hue.1);
    }
}

// ------------------------------------------------------------------ what moves in it

/// The real sky of the hour in the window.
pub fn sky(cv: &mut Canvas, k: i32, glass: &[(i32, i32)], pl: &Place, c: &Clock, lit: f32) {
    let hour = c.hour;
    let (a, b, _) = Garden::sky_at(hour);
    let (x0, y0, x1, y1) = pl.win;
    let (w, h) = (x1 - x0, y1 - y0);
    let day = daylight(hour);
    let t = if c.calm { 0.0 } else { c.t };
    // the sun from six to eight in the evening, the moon through the night: an arc across the panes
    let (u, sun) = if (6.0..20.0).contains(&hour) { ((hour - 6.0) / 14.0, true) } else { ((hour + 4.0).rem_euclid(24.0) / 10.0, false) };
    let u = u as f32;
    let (ox, oy) = (x0 + w * (0.14 + 0.72 * u), y0 + h * (0.56 - 0.36 * (u * std::f32::consts::PI).sin()));
    let or = (w * 0.10).clamp(3.0, 6.0);
    let far = mix(mix(a, b, 0.6), hex(0x2c3a66), 0.42 - 0.12 * day);
    let near = mix(mix(a, b, 0.2), hex(0x16283c), 0.62 - 0.14 * day);
    let kf = k as f32;
    let drift = ((t / 2.2) as f32 * kf).floor() / kf;
    for &(px, py) in glass {
        let (x, y) = ((px as f32 + 0.5) / kf, (py as f32 + 0.5) / kf);
        let v = (y - y0) / h;
        let mut c = mix(a, b, (((v * 1.35) * 9.0 + weave(px, py)).floor() / 9.0).clamp(0.0, 1.0));
        if day < 0.5 {
            let (sx, sy) = ((x / 1.0).floor() as i32, (y / 1.0).floor() as i32);
            let s = rnd(sx * 3 + 11, sy * 5 + 2);
            if s > 0.972 && v < 0.72 {
                let tw = 0.65 + 0.35 * ((t * (0.5 + s as f64 * 1.3) + s as f64 * 900.0).sin() as f32);
                c = mix(c, hex(0xeef2ff), (1.0 - day * 2.0) * tw * if s > 0.99 { 1.0 } else { 0.55 });
            }
        }
        let d = (x - ox).hypot(y - oy);
        if d < or {
            let crater = !sun && (x - ox - 1.4).hypot(y - oy + 0.8) < or * 0.28;
            c = if sun {
                hex(0xfff2cc)
            } else if crater {
                hex(0xc4cce4)
            } else {
                hex(0xf0f4ff)
            };
        } else if d < or * 2.6 {
            c = mix(c, if sun { hex(0xffe9b8) } else { hex(0x9ab0ec) }, 0.30 * (1.0 - d / (or * 2.6)));
        }
        // two clouds on their way
        for (i, cy) in [(0, 0.30f32), (1, 0.52)] {
            let span = w + 44.0;
            let cx = x0 - 22.0 + (drift * (1.0 - 0.35 * i as f32) + 37.0 * i as f32).rem_euclid(span);
            let (dx, dy) = ((x - cx) / (11.0 + 3.0 * i as f32), (y - y0 - cy * h) / 3.4);
            let puff = dx * dx + (dy + 0.5 * (dx * 7.0).sin().abs()).powi(2);
            if puff < 1.0 && dy < 0.5 {
                c = mix(c, mix(hex(0x9aa4cc), hex(0xffffff), day), if dy < -0.35 { 0.62 } else { 0.42 });
            }
        }
        let hill = |s: f32, at: f32, amp: f32| y0 + h * (at - amp * ((x * 0.061 + s).sin() * 0.6 + (x * 0.13 + s * 2.0).sin() * 0.4));
        if y > hill(1.2, 0.74, 0.07) {
            c = if y - hill(1.2, 0.74, 0.07) < 1.0 { mix(far, b, 0.35) } else { far };
        }
        if y > hill(4.0, 0.87, 0.05) {
            c = if y - hill(4.0, 0.87, 0.05) < 1.0 { mix(near, hex(0x6aa47a), 0.45) } else { near };
        }
        // (a glint across the panes)
        if ((x - x0) + (y - y0) * 0.8 - w * 0.55).abs() < 1.6 {
            c = mix(c, hex(0xe8f0ff), 0.10);
        }
        cv.px[(py * cv.w + px) as usize] = mix(hex(0x0c1220), c, lit);
    }
}

/// The glass of context: a tall jar, what it holds in layers by what it came from. `fill` 0..1.
pub fn jar_of(p: &mut Pt, pl: &Place, fill: Option<f32>, parts: &[u64; 6], cols: &[Rgb; 6], t: f64, calm: bool) {
    let (cx, hw, y0, y1) = pl.glass;
    let one = 1.0 / p.k as f32;
    let neck = hw * 0.72;
    let wide = move |y: f32| {
        let v = (y - y0) / (2.2 * hw);
        if y < y0 + 2.0 { neck + 1.0 } else { neck + (hw - neck) * ease(v.clamp(0.0, 1.0)) }
    };
    let (in0, in1) = (y0 + 4.0, y1 - 2.0);
    let t = if calm { 0.0 } else { t };
    let level = fill.map_or(in1, |f| in1 - (in1 - in0) * f.clamp(0.0, 1.0));
    let sum = parts.iter().sum::<u64>().max(1) as f32;
    // the layers' tops, from the bottom up
    let mut tops = [0f32; 6];
    let mut acc = 0.0;
    for i in 0..6 {
        acc += parts[i] as f32 / sum;
        tops[i] = in1 - (in1 - level) * acc;
    }
    let told = parts.iter().any(|&n| n > 0);
    p.shade(cx - hw - 3.0, y1 - 1.0, cx + hw + 3.0, y1 + 1.0, DEEP, 0.5);
    p.fill((cx - hw - 1.0, y0 - 1.0, cx + hw + 1.0, y1 + 1.0), |x, y, px, py| {
        let (d, w) = ((x - cx).abs(), wide(y));
        if d > w || y > y1 {
            return None;
        }
        if y < y0 + 1.5 {
            return Some(if y < y0 + one { hex(0xe4eefc) } else { hex(0x8ea8c8) });
        }
        if d > w - one.max(0.6) || y > y1 - 1.2 {
            return Some(if x < cx { hex(0xa4bcdc) } else { hex(0x5a7494) });
        }
        let u = (x - cx) / w;
        let wave = ((x * 0.55 + t as f32 * 1.1).sin() * 0.55 + (x * 0.31 - t as f32 * 0.7).sin() * 0.45) * 0.9;
        let y_s = level + (wave / one).round() * one;
        let inside = if fill.is_some() && y >= y_s && y < in1 + 1.0 {
            let i = if told { (0..6).find(|&i| parts[i] > 0 && y >= tops[i]).unwrap_or(5) } else { 0 };
            let c = if told { cols[i] } else { hex(0x4f9a8a) };
            let tn = tones(c);
            let seam = told && (y - tops[i]).abs() < one && i < 5 && tops[i] > level + 2.0;
            if y < y_s + one.max(0.6) {
                tn[5]
            } else if seam {
                tn[4]
            } else {
                pick(&tn, 0.56 - 0.26 * u, px, py, 0.5)
            }
        } else {
            hex(0x16202e)
        };
        // the shine down its left
        let shine = (-0.72..-0.52).contains(&u) && y > y0 + 3.0;
        Some(if shine {
            mix(inside, WHITE, 0.42)
        } else if u > 0.80 {
            mix(inside, DEEP, 0.25)
        } else {
            inside
        })
    });
    // marks at each quarter
    for q in 1..4 {
        let y = in1 - (in1 - in0) * q as f32 / 4.0;
        p.shade(cx + wide(y) - 3.5, y, cx + wide(y) - 1.0, y + one, WHITE, 0.6);
    }
    // bubbles while there is something in it
    if fill.is_some_and(|f| f > 0.08) && !calm {
        for i in 0..4 {
            let per = 5.0 + 2.0 * rnd(i, 4) as f64;
            let u = ((t / per + rnd(i, 9) as f64).fract()) as f32;
            let y = in1 - 1.0 - (in1 - level - 2.0) * u;
            let x = cx + hw * (0.9 * rnd(i, 2) - 0.45) + (u * 14.0).sin() * 0.7;
            p.tint((x, y, x + one.max(0.8), y + one.max(0.8)), |_, _, _, _| Some((WHITE, 0.55)));
        }
    }
}

/// The screen on the desk: lines that scroll while a command runs, dark and cracked after a crash,
/// one still line while it is quiet.
pub fn screen(p: &mut Pt, pl: &Place, pose: Pose, c: &Clock) {
    let (t, since, calm) = (if c.calm { 0.0 } else { c.t }, c.since, c.calm);
    let r = pl.r;
    let (cx, cy, hw, hh) = pl.screen;
    let case = tones(hex(0x8088a8));
    let m = 0.09 * r;
    if pl.narrow {
        // (its shadow on the wall)
        p.shade(cx - hw - m + 1.0, cy - hh - m + 2.0, cx + hw + m + 2.5, cy + hh + m + 3.5, DEEP, 0.45);
    } else {
        // its foot
        p.rect(cx - 0.22 * r, cy + hh, cx + 0.22 * r, pl.back + 0.12 * r, case[1]);
        p.rect(cx - 0.34 * r, pl.back + 0.06 * r, cx + 0.34 * r, pl.back + 0.14 * r, case[2]);
    }
    p.rect(cx - hw - m - 1.0, cy - hh - m - 1.0, cx + hw + m + 1.0, cy + hh + m + 1.0, hex(0x141220));
    p.fill((cx - hw - m, cy - hh - m, cx + hw + m, cy + hh + m), |x, y, px, py| {
        Some(pick(&case, 0.52 - 0.2 * (x - cx) / hw - 0.16 * (y - cy) / hh, px, py, 0.3))
    });
    let dark = pose == Pose::Crash;
    let line = 0.13 * r;
    let speed = if pose == Pose::Run && !calm { 1.7 } else { 0.0 };
    let off = (since * speed) as f32;
    let one = 1.0 / p.k as f32;
    p.fill((cx - hw, cy - hh, cx + hw, cy + hh), |x, y, _, _| {
        let (u, v) = ((x - cx + hw) / (2.0 * hw), y - cy + hh);
        let bg = if dark { hex(0x10121c) } else { hex(0x0e2a30) };
        if (u - 0.5).abs() * 2.0 * hw > hw - one && (v < one || v > 2.0 * hh - one) {
            return Some(hex(0x141220));
        }
        if dark {
            // a crack
            let d = ((u - 0.62) * 1.4 + (v / hh - 0.8) * 0.5 + 0.08 * (v * 1.3).sin()).abs();
            return Some(if d < 0.035 { hex(0x8a9ab8) } else { bg });
        }
        let row = (v / line + off).floor();
        let on = (v / line + off).fract() > 0.45;
        let len = 0.25 + 0.65 * rnd(row as i32, 2);
        let word = rnd((u * 18.0) as i32, row as i32 * 3) > 0.22;
        let c = match (rnd(row as i32, 6) * 8.0) as i32 {
            0 => hex(0xb8a4ff),
            1 => hex(0xd4e4ea),
            _ => hex(0x58d0b0),
        };
        let quiet = pose == Pose::Stall && v < 2.0 * hh - line * 1.4;
        Some(if on && (0.07..len).contains(&u) && word && !quiet { c } else { bg })
    });
    if !dark {
        let blink = calm || (t * 1.6).fract() < 0.6;
        if blink {
            p.rect(cx - hw + 0.10 * r, cy + hh - 0.12 * r, cx - hw + 0.18 * r, cy + hh - 0.05 * r, hex(0xc8fff0));
        }
        p.glow(cx, cy, 1.5 * r, hex(0x3ab8a8), if pose == Pose::Run { 0.20 } else { 0.10 });
    } else {
        super::folk::steam(p, (cx, cy - hh - m), r, t, hex(0x9098ac));
    }
}

/// Motes of dust in the light of the lamp: a slow few.
pub fn motes(p: &mut Pt, pl: &Place, t: f64, c: Rgb) {
    let one = 1.0 / p.k as f32;
    for i in 0..9 {
        let per = 16.0 + 14.0 * rnd(i, 1) as f64;
        let u = ((t / per + rnd(i, 2) as f64).fract()) as f32;
        let x = pl.x0 + (pl.x1 - pl.x0) * rnd(i, 3) + (u * 6.3 + i as f32).sin() * 4.0;
        let y = pl.lamp.1 + 10.0 + (pl.back - pl.lamp.1) * (0.1 + 0.7 * ((rnd(i, 5) + u * 0.4) % 1.0));
        let a = (u * std::f32::consts::PI).sin() * 0.5;
        p.tint((x, y, x + one, y + one), |_, _, _, _| Some((c, a)));
    }
}
