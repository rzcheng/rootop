//! The machine under the garden (the Rootworks with rooms): what the Mac is doing, drawn into
//! the earth around the rooms.
//!
//! - **The memory vein** bends through the soil over the rooms, held by root threads: one length
//!   per kind of memory (apps, wired, compressed, cached, free), its label at the right end.
//!   Under pressure the free part turns thin and the vein reddens at the valve.
//! - **The kilns:** one stone arch per core under the rooms (performance cores wider), flames of
//!   two or three tongues as tall as the core is busy. An idle core is a banked ember bed, not a
//!   dead one; past 70% the light spills from the mouth onto the stones, past 92% sparks rise.
//!   Flames are yellow over a dim red bed, never orange: saturated warm belongs to waiting.
//! - **The cistern** at the left: swap, as water in a stone tank.
//! - **The flask** under the board: today's tokens and spend, and the spend by project; its fill
//!   is today against the busiest recent day (a square-root scale).

use super::board::{Board, Feed};
use crate::ui::canvas::Canvas;
use crate::ui::hd::px::{Rgb, hx, mix};
use crate::ui::views::Pen;

/// Rows of the kiln band under the rooms (the last is its words).
pub const KILN_ROWS: u16 = 8;
/// Rows of the flask under the board.
pub const FLASK_ROWS: u16 = 7;

/// What the machine band shows (a few numbers from the collector's snapshot).
#[derive(Clone, Debug, Default)]
pub struct Mach {
    /// 0..1 per core, efficiency cores first
    pub cores: Vec<f32>,
    pub n_e: usize,
    pub cpu: f32,
    pub load: f64,
    pub procs: usize,
    /// GB: apps, wired, compressed, cached
    pub mem: [f32; 4],
    pub mem_total: f32,
    pub swap: f32,
    pub pressure: u8,
}

impl Mach {
    pub fn of(s: &crate::collect::Snapshot) -> Mach {
        let g = |b: u64| b as f32 / (1u64 << 30) as f32;
        let m = &s.mem;
        Mach {
            cores: s.cores.clone(),
            n_e: s.n_e,
            cpu: s.machine,
            load: s.load,
            procs: s.nprocs,
            mem: [g(m.app), g(m.wired), g(m.compressed), g(m.cached)],
            mem_total: g(m.total),
            swap: g(m.swap_used),
            pressure: m.pressure,
        }
    }

    /// A made-up machine for the tests and sheets: 8 performance and 4 efficiency cores.
    pub fn demo(t: f64) -> Mach {
        let cores: Vec<f32> = (0..12)
            .map(|i| if i == 6 { 0.95 + 0.04 * (t * 0.3).sin() as f32 } else { (0.35 + 0.33 * (t * 0.13 + i as f64 * 1.7).sin() as f32).clamp(0.02, 1.0) })
            .collect();
        let cpu = cores.iter().sum::<f32>() / cores.len() as f32;
        Mach { cores, n_e: 4, cpu, load: 5.2, procs: 612, mem: [13.2, 4.1, 3.4, 3.4], mem_total: 36.0, swap: 1.2, pressure: 0 }
    }
}

fn n2(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xffff) as f32 / 65535.0
}

/// Fill std px (k device px each), clipped.
fn r(cv: &mut Canvas, k: i32, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb) {
    for y in (y0 * k).max(0)..(y1 * k).min(cv.h) {
        for x in (x0 * k).max(0)..(x1 * k).min(cv.w) {
            cv.px[(y * cv.w + x) as usize] = c;
        }
    }
}
fn dot(cv: &mut Canvas, x: i32, y: i32, c: Rgb, a: f32) {
    if x >= 0 && y >= 0 && x < cv.w && y < cv.h {
        let i = (y * cv.w + x) as usize;
        cv.px[i] = mix(cv.px[i], c, a);
    }
}

const SOIL: Rgb = hx(0x24180f);
const STONE: [Rgb; 3] = [hx(0x3e3832), hx(0x585048), hx(0x726a60)];
const MOUTH: Rgb = hx(0x120c08);
const EMBER: Rgb = hx(0x96301a);
const FLAME: Rgb = hx(0xe8c070);
const CORE: Rgb = hx(0xfaf0cc);
const WATER: [Rgb; 2] = [hx(0x24485a), hx(0x3c7088)];
const MEM: [Rgb; 5] = [hx(0x6aa060), hx(0x6a7ab0), hx(0x9a7ab0), hx(0x56687a), hx(0x2e2822)];
const LABEL: Rgb = hx(0xa89c8c);
const DIM: Rgb = hx(0x6a6258);
const GOLD: [Rgb; 3] = [hx(0x8a7440), hx(0xc8a860), hx(0xe8d498)];
const GLASS: Rgb = hx(0x8a9aa8);

/// Where the machine goes, in cells of the view.
pub struct Band<'a> {
    /// the token rate's recent history (frame clock, tokens a minute), oldest first
    pub rates: &'a [(f64, f32)],
    pub k: i32,
    pub t: f64,
    pub calm: bool,
    /// the rooms' width (cells): the vein and the kilns span it
    pub cols: u16,
    /// the view row the picture starts at
    pub row0: u16,
    /// the picture's rows: the kiln band is its last `KILN_ROWS` on the left
    pub rows: u16,
    /// the board column (cells): the flask is its last `FLASK_ROWS`
    pub board_x: u16,
    pub board_w: u16,
}

pub fn draw(p: &mut Pen, cv: &mut Canvas, bd: &Band, m: &Mach, b: &Board, f: &Feed) {
    vein(p, cv, bd, m);
    kilns(p, cv, bd, m);
    flask(p, cv, bd, b, f);
    beads(cv, bd);
}

/// The bead vein: tokens on their way from the rooms to the flask. The beads keep one spacing
/// and one speed; a bead's size is the token rate when it set off, so a change in rate travels
/// down the vein instead of every bead changing at once.
const BEAD_GAP: f32 = 8.0;
const BEAD_V: f32 = 12.0;

/// The vein's way (std px): under the rooms, down beside the board, along under it to the
/// flask's neck.
pub fn bead_path(bd: &Band) -> Vec<(f32, f32)> {
    let yk = ((bd.rows - KILN_ROWS) * 4 + 2) as f32;
    let yf = ((bd.rows - FLASK_ROWS) * 4 + 2) as f32;
    let xr = (bd.cols * 2) as f32 - 3.0;
    let (cx, _, _) = flask_geo(bd);
    vec![(0.0, yk), (xr, yk), (xr, yf), (cx, yf), (cx, yf + 3.0)]
}

/// A bead's radius (std px) for a rate (tokens a minute): none when nothing flows.
pub fn bead_r(rate: f32) -> f32 {
    if rate < 50.0 { 0.0 } else { (0.6 + 0.35 * (1.0 + rate / 1500.0).ln()).min(1.6) }
}

/// The rate at frame time `t` (what the history said then).
fn rate_at(h: &[(f64, f32)], t: f64) -> f32 {
    match h.iter().rposition(|s| s.0 <= t) {
        Some(i) => h[i].1,
        None => h.first().map_or(0.0, |s| s.1),
    }
}

/// The beads now: (distance along the vein, radius).
pub fn bead_list(bd: &Band, len: f32) -> Vec<(f32, f32)> {
    // calm: still, evenly spaced
    let off = if bd.calm { 0.0 } else { ((bd.t as f32 * BEAD_V) % BEAD_GAP + BEAD_GAP) % BEAD_GAP };
    let mut v = vec![];
    let mut d = off;
    while d < len {
        let set_off = bd.t - (d / BEAD_V) as f64;
        v.push((d, bead_r(rate_at(bd.rates, if bd.calm { bd.t } else { set_off }))));
        d += BEAD_GAP;
    }
    v
}

fn beads(cv: &mut Canvas, bd: &Band) {
    let k = bd.k;
    let kf = k as f32;
    let path = bead_path(bd);
    // the vein: a dark tube two px across, a wall either side (walls first, so corners join)
    for pass in 0..2 {
        for w in path.windows(2) {
            let ((x0, y0), (x1, y1)) = (w[0], w[1]);
            let (xa, xb, ya, yb) = (x0.min(x1) as i32, x0.max(x1) as i32, y0.min(y1) as i32, y0.max(y1) as i32);
            if pass == 0 {
                r(cv, k, xa - 1, ya - 1, xb + 3, yb + 3, hx(0x4a3a2a));
            } else {
                r(cv, k, xa, ya, xb + 2, yb + 2, hx(0x140f0a));
            }
        }
    }
    let mut segs = vec![];
    let mut len = 0.0;
    for w in path.windows(2) {
        let l = (w[1].0 - w[0].0).abs() + (w[1].1 - w[0].1).abs();
        segs.push((w[0], w[1], len, l));
        len += l;
    }
    for (d, rad) in bead_list(bd, len) {
        if rad <= 0.0 {
            continue;
        }
        let Some(&(a, b, l0, l)) = segs.iter().find(|s| d < s.2 + s.3) else { continue };
        let u = (d - l0) / l.max(0.01);
        let (x, y) = ((a.0 + (b.0 - a.0) * u + 1.0) * kf, (a.1 + (b.1 - a.1) * u + 1.0) * kf);
        let rr = rad * kf;
        for yy in (y - rr).floor() as i32..=(y + rr).ceil() as i32 {
            for xx in (x - rr).floor() as i32..=(x + rr).ceil() as i32 {
                let dd = (xx as f32 + 0.5 - x).hypot(yy as f32 + 0.5 - y);
                if dd <= rr {
                    let hi = (xx as f32 + 0.5 - x) + (yy as f32 + 0.5 - y) < -rr * 0.3;
                    dot(cv, xx, yy, if hi { GOLD[2] } else { GOLD[1] }, 1.0);
                }
            }
        }
    }
}

/// The flask's centre and radius (std px).
fn flask_geo(bd: &Band) -> (f32, f32, f32) {
    let (x0, w) = (bd.board_x as i32 * 2, bd.board_w as i32 * 2);
    let (y0, y1) = ((bd.rows - FLASK_ROWS) as i32 * 4, bd.rows as i32 * 4);
    let rad = ((y1 - y0) as f32 * 0.36).min(11.0);
    ((x0 + w) as f32 - rad - 4.0, y1 as f32 - rad - 3.0, rad)
}

/// The memory vein through the crust over the rooms (std px rows 3..11 of the picture).
fn vein(p: &mut Pen, cv: &mut Canvas, bd: &Band, m: &Mach) {
    let k = bd.k;
    let w = bd.cols as i32 * 2;
    let label = format!("mem {:.1}/{:.0}G", m.mem.iter().sum::<f32>() - m.mem[3], m.mem_total);
    let lw = label.chars().count() as i32 * 2 + 4;
    // (from past the hatch)
    let (x0, x1) = (16, (w - lw - 2).max(24));
    let total = m.mem_total.max(0.1);
    let free = (total - m.mem.iter().sum::<f32>()).max(0.0);
    let parts = [m.mem[0], m.mem[1], m.mem[2], m.mem[3], free];
    let mut edges = vec![x0 as f32];
    for v in parts {
        let last = *edges.last().unwrap();
        edges.push(last + v / total * (x1 - x0) as f32);
    }
    // root threads holding it to the turf
    for x in (x0 + 6..x1).step_by(23) {
        let yc = 6.0 + 1.5 * (x as f32 * 0.045).sin();
        for y in 3 * k..(yc as i32 - 1) * k {
            dot(cv, x * k + (y % 3 == 0) as i32, y, hx(0x4e3c2c), 1.0);
        }
    }
    for x in x0 * k..x1 * k {
        let xs = x as f32 / k as f32;
        let yc = 6.0 + 1.5 * (xs * 0.045).sin();
        let seg = edges.windows(2).position(|e| xs >= e[0] && xs < e[1]).unwrap_or(4);
        let mut c = MEM[seg];
        if seg == 4 && m.pressure >= 1 {
            c = mix(c, hx(0x5a2a2a), 0.4 * m.pressure as f32);
        }
        let thick = if seg == 4 && m.pressure >= 1 { 2.0 } else { 3.0 };
        let (top, bot) = (((yc - thick * 0.5) * k as f32) as i32, ((yc + thick * 0.5) * k as f32) as i32);
        for y in top - 1..=bot {
            let edge = y == top - 1 || y == bot;
            dot(
                cv,
                x,
                y,
                if edge {
                    mix(c, SOIL, 0.55)
                } else if y == top {
                    mix(c, hx(0xffffff), 0.18)
                } else {
                    c
                },
                1.0,
            );
        }
    }
    p.put_bg(((x1 + 3) / 2) as u16, bd.row0 + 1, &label, LABEL, SOIL, false);
}

/// The kilns, one per core, and the cistern, along the bottom of the rooms' side.
fn kilns(p: &mut Pen, cv: &mut Canvas, bd: &Band, m: &Mach) {
    let k = bd.k;
    let w = bd.cols as i32 * 2;
    let y0 = (bd.rows - KILN_ROWS) as i32 * 4;
    let y1 = (bd.rows as i32 - 1) * 4; // the last row is words
    r(cv, k, 0, y0, w, y1 + 4, SOIL);
    for y in y0..y1 + 4 {
        for x in 0..w {
            if n2(x, y, 21) < 0.06 {
                r(cv, k, x, y, x + 1, y + 1, hx(0x30221a));
            }
        }
    }
    // the cistern: swap
    let (cx0, cx1, ct, cb) = (3, 27, y0 + 6, y1 - 1);
    r(cv, k, cx0, ct, cx1, cb, STONE[1]);
    r(cv, k, cx0 + 2, ct + 2, cx1 - 2, cb - 2, hx(0x101418));
    let lvl = (m.swap / (m.mem_total * 0.25).max(1.0)).clamp(0.0, 1.0);
    let wt = cb - 2 - ((cb - ct - 4) as f32 * lvl).round() as i32;
    r(cv, k, cx0 + 2, wt, cx1 - 2, cb - 2, WATER[0]);
    if wt < cb - 2 {
        r(cv, k, cx0 + 2, wt, cx1 - 2, wt + 1, WATER[1]);
    }
    // the kilns: performance cores (after the efficiency ones) a quarter wider
    let n = m.cores.len().max(1);
    let (kx0, kx1) = (cx1 + 5, w - 2);
    let gap = 3;
    let weight = |i: usize| if i >= m.n_e { 1.25 } else { 1.0 };
    let wsum: f32 = (0..n).map(weight).sum();
    let unit = ((kx1 - kx0) - gap * (n as i32 - 1)) as f32 / wsum;
    // performance cores first, from the left
    let order: Vec<usize> = (m.n_e..n).chain(0..m.n_e.min(n)).collect();
    let mut x = kx0 as f32;
    for &i in &order {
        let kw = (unit * weight(i)).floor() as i32;
        kiln(cv, k, x.round() as i32, y0 + 5, kw.min(30), y1 - (y0 + 5), m.cores.get(i).copied().unwrap_or(0.0), bd, i);
        x += unit * weight(i) + gap as f32;
    }
    let ne = m.n_e.min(n);
    let words = format!("swap {:.1}G    cpu {:.0}% · load {:.1} · {} procs   {}P {}E", m.swap, m.cpu * 100.0, m.load, m.procs, n - ne, ne);
    p.put_bg(1, bd.row0 + bd.rows - 1, &words, LABEL, SOIL, false);
}

#[allow(clippy::too_many_arguments)]
fn kiln(cv: &mut Canvas, k: i32, x0: i32, top: i32, w: i32, h: i32, load: f32, bd: &Band, i: usize) {
    let kf = k as f32;
    let (dx0, dw, dtop, dh) = (x0 * k, w * k, top * k, h * k);
    let rad = (dw as f32 * 0.5).min(dh as f32 * 0.6);
    let cxf = dx0 as f32 + dw as f32 * 0.5;
    let inside = |x: i32, y: i32, inset: f32| {
        let (xf, yf) = (x as f32 + 0.5, y as f32 + 0.5);
        if xf < dx0 as f32 + inset || xf > (dx0 + dw) as f32 - inset || yf > (dtop + dh) as f32 - inset * 0.3 {
            return false;
        }
        let arch_y = dtop as f32 + rad;
        if yf >= arch_y {
            return true;
        }
        ((xf - cxf) / (rad - inset).max(1.0)).powi(2) + ((yf - arch_y) / (rad - inset).max(1.0)).powi(2) <= 1.0
    };
    let wall = 2.0 * kf;
    for y in dtop..dtop + dh {
        for x in dx0..dx0 + dw {
            if !inside(x, y, 0.0) {
                continue;
            }
            let c = if inside(x, y, wall) {
                MOUTH
            } else {
                // stones: blocks with dark joints
                let (sx, sy) = ((x / k) as f32, (y / k) as f32);
                let joint = (sy as i32 % 3 == 0) || ((sx as i32 + (sy as i32 / 3) * 2) % 5 == 0);
                if joint { STONE[0] } else { STONE[1 + (n2(sx as i32, sy as i32, 30) > 0.6) as usize] }
            };
            dot(cv, x, y, c, 1.0);
        }
    }
    // the ember bed: always glowing a little
    let bed = dtop + dh - (2.0 * kf) as i32;
    for x in dx0 + (wall as i32)..dx0 + dw - wall as i32 {
        let n = n2(x, i as i32, 31);
        let pulse = if bd.calm { 0.0 } else { 0.15 * ((bd.t * 2.0 + n as f64 * 6.0).sin() as f32) };
        dot(cv, x, bed, mix(hx(0x401410), EMBER, (0.45 + 0.4 * load + pulse).clamp(0.0, 1.0)), 1.0);
        dot(cv, x, bed + 1, mix(hx(0x301008), EMBER, 0.3 + 0.3 * load), 1.0);
    }
    // the flames: two or three tongues, as tall as the core is busy
    let tongues = if w >= 14 { 3 } else { 2 };
    let mouth_w = dw as f32 - 2.0 * wall;
    let mouth_h = (bed - dtop) as f32 - wall;
    for j in 0..tongues {
        let u = (j as f32 + 0.5) / tongues as f32;
        let fx = dx0 as f32 + wall + mouth_w * u;
        let flick = if bd.calm { 0.0 } else { 0.08 * ((bd.t * 7.0 + (i * 3 + j) as f64 * 1.9).sin() as f32) };
        let ht = (mouth_h * (0.12 + 0.78 * load) * (1.0 + flick) * if j == tongues / 2 { 1.0 } else { 0.8 }).max(kf);
        let hw = (mouth_w / tongues as f32 * 0.62).max(kf);
        // a teardrop: round at the bed, widest a quarter up, drawn to a point; it sways a little
        let sway = if bd.calm { 0.0 } else { (bd.t * 3.1 + (i * 5 + j) as f64).sin() as f32 * 0.6 * kf };
        for dy in 0..ht as i32 {
            let v = dy as f32 / ht; // 0 at the bed, 1 at the tip
            let half = hw * (1.0 - v).powf(0.9) * (0.55 + 0.45 * (v * 4.0).min(1.0));
            let fx = fx + sway * v * v;
            let y = bed - 1 - dy;
            for x in (fx - half).floor() as i32..=(fx + half).ceil() as i32 {
                let d = ((x as f32 + 0.5 - fx).abs() / half.max(0.5)).min(1.0);
                if d >= 1.0 {
                    continue;
                }
                let c = if d < 0.35 && v < 0.6 {
                    CORE
                } else if d < 0.8 {
                    FLAME
                } else {
                    mix(FLAME, MOUTH, 0.45)
                };
                dot(cv, x, y, c, (1.0 - v * 0.35).min(1.0));
            }
        }
    }
    // past 70%: the light spills onto the stones round the mouth
    if load > 0.7 {
        let a = ((load - 0.7) / 0.3).min(1.0) * 0.35;
        let (gx, gy, gr) = (cxf, bed as f32 - mouth_h * 0.4, rad * 1.4);
        for y in (gy - gr) as i32..(gy + gr) as i32 {
            for x in (gx - gr) as i32..(gx + gr) as i32 {
                if inside(x, y, wall) || !inside(x, y, 0.0) {
                    continue;
                }
                let d = ((x as f32 - gx).hypot(y as f32 - gy) / gr).min(1.0);
                dot(cv, x, y, FLAME, a * (1.0 - d));
            }
        }
    }
    // past 92%: sparks rise from the arch
    if load > 0.92 && !bd.calm {
        for s in 0..3 {
            let ph = ((bd.t * 0.8 + s as f64 * 0.37 + i as f64 * 0.21).fract()) as f32;
            let sx = cxf + (n2(i as i32, s, 32) - 0.5) * rad + (ph * 9.0).sin() * kf;
            let sy = dtop as f32 - ph * 6.0 * kf;
            dot(cv, sx as i32, sy as i32, CORE, 1.0 - ph);
        }
    }
}

fn short(n: u64) -> String {
    match n {
        n if n >= 1_000_000_000 => format!("{:.1}B", n as f64 / 1e9),
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 1_000 => format!("{:.0}k", n as f64 / 1e3),
        n => n.to_string(),
    }
}

/// The flask under the board: today's tokens and spend, the spend by project, and the glass.
fn flask(p: &mut Pen, cv: &mut Canvas, bd: &Band, b: &Board, f: &Feed) {
    let k = bd.k;
    let (x0, w) = (bd.board_x as i32 * 2, bd.board_w as i32 * 2);
    let y0 = (bd.rows - FLASK_ROWS) as i32 * 4;
    let y1 = bd.rows as i32 * 4;
    let bg = hx(0x16110c);
    r(cv, k, x0, y0, x0 + w, y1, bg);
    // the glass: a round flask at the right, its fill today against the busiest recent day
    let daily = &f.page.daily;
    let today = daily.last().copied().unwrap_or(b.top.tokens);
    let most = daily.iter().copied().max().unwrap_or(0).max(today).max(1);
    // (a square root: a light day next to a heavy one still reads as some gold)
    let fill = (today as f32 / most as f32).clamp(0.0, 1.0).sqrt();
    let (cx, cy, rad) = flask_geo(bd);
    let kf = k as f32;
    let level = cy + rad - fill * 2.0 * rad;
    for y in ((cy - rad - 6.0) * kf) as i32..((cy + rad + 1.0) * kf) as i32 {
        for x in ((cx - rad - 1.0) * kf) as i32..((cx + rad + 1.0) * kf) as i32 {
            let (xs, ys) = ((x as f32 + 0.5) / kf, (y as f32 + 0.5) / kf);
            let d = (xs - cx).hypot(ys - cy);
            let neck = (xs - cx).abs() < rad * 0.3 && ys < cy - rad * 0.7 && ys > (y0 + 4) as f32;
            if d > rad && !neck {
                continue;
            }
            let rim = (d > rad - 1.0 / kf * 1.5 && !neck) || (neck && (xs - cx).abs() > rad * 0.3 - 1.2 / kf);
            let c = if rim {
                GLASS
            } else if ys >= level && !neck {
                let u = ((xs - cx) / rad).clamp(-1.0, 1.0);
                if u < -0.4 {
                    GOLD[2]
                } else if u > 0.5 {
                    GOLD[0]
                } else {
                    GOLD[1]
                }
            } else {
                mix(bg, GLASS, 0.18)
            };
            dot(cv, x, y, c, 1.0);
        }
    }
    // the words: today, then the spend by project (two a line)
    let row = bd.row0 + bd.rows - FLASK_ROWS + 1;
    let tx = bd.board_x + 1;
    let cost = b.top.cost_today.map(|c| format!("  ≈{} today", super::board::money(c))).unwrap_or_default();
    p.put_bg(tx, row, &format!("{} tokens{cost}", short(b.top.tokens)), LABEL, bg, false);
    let mut spend: Vec<(&str, f64)> = b.groups.iter().filter_map(|g| g.cost.map(|c| (g.name.as_str(), c))).collect();
    spend.sort_by(|a, c| c.1.total_cmp(&a.1));
    let colw = ((bd.board_w as i32 - (2.0 * rad) as i32 / 2 - 6) / 2).max(12) as usize;
    for (j, pair) in spend.chunks(2).take(FLASK_ROWS as usize - 3).enumerate() {
        for (c_i, (name, c)) in pair.iter().enumerate() {
            let m = super::board::money(*c);
            let nw = colw.saturating_sub(m.chars().count() + 1);
            let nm: String = if name.chars().count() > nw { name.chars().take(nw.saturating_sub(1)).chain(['…']).collect() } else { name.to_string() };
            let x = tx + c_i as u16 * (colw as u16 + 2);
            let x = p.put_bg(x, row + 1 + j as u16, &nm, DIM, bg, false);
            p.put_bg(x + 1, row + 1 + j as u16, &m, LABEL, bg, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flames_and_light_stay_out_of_the_warm_budget() {
        let warm = |c: Rgb| {
            let mx = c[0].max(c[1]).max(c[2]);
            c[0] == mx && c[1] < c[0] * 0.8 && (mx - c[0].min(c[1]).min(c[2])) / mx > 0.55 && mx > 150.0
        };
        for c in [EMBER, FLAME, CORE, GOLD[0], GOLD[1], GOLD[2], mix(FLAME, MOUTH, 0.45), mix(STONE[1], FLAME, 0.35), mix(MOUTH, FLAME, 0.7)] {
            assert!(!warm(c), "{c:?}");
        }
    }

    #[test]
    fn demo_machine_has_cores_of_both_kinds() {
        let m = Mach::demo(10.0);
        assert_eq!(m.cores.len(), 12);
        assert!(m.cores.iter().all(|c| (0.0..=1.0).contains(c)));
        assert!(m.cores.iter().any(|c| *c > 0.92), "one core runs hot (sparks)");
        assert_eq!(short(2_200_000), "2.2M");
    }
}
