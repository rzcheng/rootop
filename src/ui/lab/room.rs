//! The lab's room: the tank hall of a token refinery behind the benches, the grated walkway, the
//! workstations (bench, stool, lamp) and the gold route (each bench's riser, the windowed main,
//! the downpipe into the flask). Ported from the concept renderer (`factory.py`, direction A, and
//! its build spec in the session notes).
//!
//! Every size is standard px × `k` (1 normal, 2 HD). The backdrop and the props are drawn once into
//! the lab's cached layer; only the gold moves (`main_flow`, `pour`, the riser beads).
//!
//! The backdrop stays dark and low in contrast so the characters, the gold and the glass carry the
//! picture: its tones step two darker below the "calm" line, behind the characters.
use super::super::canvas::Canvas;
use super::super::hd::px::{Rgb, Spr, WHITE, hx, mix};
use super::{BRASS, COPPER, GLASS_DARK, GLASS_IN, GLASS_LIT, GLASS_MID, GOLD, INK, STEEL};

// ------------------------------------------------------------------ palette (all dark, low contrast)

/// the back props' outline
const OL: Rgb = hx(0x0b100f);
/// the plate wall: seam, low band, mid band, high band
const WALL: [Rgb; 4] = [hx(0x0c1110), hx(0x101716), hx(0x131b1b), hx(0x172020)];
/// back steel: deep, shadow, mid, lit, rim (green-slate, apart from the blue glass)
const TANK: [Rgb; 5] = [hx(0x131b1c), hx(0x1a2727), hx(0x223332), hx(0x2c423f), hx(0x3a554f)];
/// dim copper and dim brass (back pipes, the gauge bezel, the cage lamps)
const DCOP: [Rgb; 4] = [hx(0x24160f), hx(0x3e2418), hx(0x5a3422), hx(0x74462c)];
const DBRS: [Rgb; 4] = [hx(0x2e2618), hx(0x4a3e24), hx(0x66562e), hx(0x84703a)];
/// gold seen through a tank's dark sight glass (always below the real gold)
const DGOLD: [Rgb; 3] = [hx(0x4a3414), hx(0x8a6020), hx(0xb8842e)];
const FACE: [Rgb; 2] = [hx(0x4a5450), hx(0x5e6a64)];
const NEEDLE: Rgb = hx(0x9a3a28);
/// the walkway: hazard stripes; grating hole, bar shadow, bar, bar lit, lip
const HAZ: [Rgb; 2] = [hx(0x7a5e28), hx(0x1c1a14)];
const GRATE: [Rgb; 5] = [hx(0x0a0e0e), hx(0x1c2326), hx(0x283034), hx(0x3a444a), hx(0x5a646c)];
/// the lamp's enamel shade (shadow, mid, lit, the cream inner rim), the stool's leather, the cabinet
const ENAMEL: [Rgb; 4] = [hx(0x24443a), hx(0x3c6e5a), hx(0x5a9278), hx(0xd8d0b0)];
const SEAT: [Rgb; 4] = [hx(0x3a1e16), hx(0x6a3424), hx(0x8e4a32), hx(0xb06a48)];
const CAB: [Rgb; 3] = [hx(0x3e4854), hx(0x5a6674), hx(0x8492a2)];
const LED_ON: Rgb = hx(0x7ae07a);
const LED_OFF: Rgb = hx(0x24302a);
const PORT_DARK: Rgb = hx(0x16202a);

fn ol(sp: &mut Spr) {
    sp.outline(-0.6, -0.8, INK, 0.8, 0.45);
}

/// Darkens what is at (x, y) toward `c` by `a`.
fn shade(cv: &mut Canvas, x: i32, y: i32, c: Rgb, a: f32) {
    let d = cv.get(x, y);
    cv.set(x, y, mix(d, c, a));
}

/// A rivet: 1 px lighter (normal); 2×2 lit top left, dark bottom right (HD).
fn rivet(cv: &mut Canvas, k: i32, x: i32, y: i32, base: Rgb) {
    if k == 1 {
        cv.set(x, y, mix(base, WHITE, 0.10));
    } else {
        cv.set(x, y, mix(base, WHITE, 0.14));
        cv.set(x + 1, y, mix(base, WHITE, 0.05));
        cv.set(x, y + 1, mix(base, WHITE, 0.05));
        cv.set(x + 1, y + 1, mix(base, OL, 0.5));
    }
}

/// Calls `f(x, y, nx, ny, d)` for the pixel centres within `r` of (cx, cy).
fn disc_fill(cx: f32, cy: f32, r: f32, mut f: impl FnMut(i32, i32, f32, f32, f32)) {
    for y in (cy - r).floor() as i32 - 1..(cy + r).ceil() as i32 + 1 {
        for x in (cx - r).floor() as i32 - 1..(cx + r).ceil() as i32 + 1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let d = dx.hypot(dy);
            if d <= r {
                f(x, y, dx / r, dy / r, d);
            }
        }
    }
}

/// A 1-px `OL` outline round the shape `inside` within the box.
fn outline_shape(cv: &mut Canvas, inside: impl Fn(i32, i32) -> bool, (x0, y0, x1, y1): (i32, i32, i32, i32)) {
    for y in y0 - 1..y1 + 1 {
        for x in x0 - 1..x1 + 1 {
            if !inside(x, y) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| inside(x + dx, y + dy)) {
                cv.set(x, y, OL);
            }
        }
    }
}

/// A cylinder's tone index across it (u 0 left .. 1 right), lit from the top left.
fn col_tone(u: f32) -> usize {
    if u < 0.07 {
        2
    } else if u < 0.30 {
        3
    } else if u < 0.75 {
        2
    } else {
        1
    }
}

// ------------------------------------------------------------------ the tank hall

/// Riveted steel plates 24k × 10k from y0 to y1, odd rows offset half a plate; the plate tone
/// steps darker down the `bands`; rivets at each plate's top corners above `rivet_above`.
fn plate_wall(cv: &mut Canvas, k: i32, (y0, y1): (i32, i32), bands: &[(i32, Rgb)], rivet_above: i32) {
    let (pw, ph) = (24 * k, 10 * k);
    for y in y0..y1 {
        let base = bands.iter().rev().find(|b| y >= b.0).map(|b| b.1).unwrap_or(bands[0].1);
        let row = (y - y0) / ph;
        let off = if row % 2 == 1 { pw / 2 } else { 0 };
        for x in 0..cv.w {
            let (gx, gy) = ((x + off) % pw, (y - y0) % ph);
            let c = if gy == 0 || gx == 0 {
                WALL[0]
            } else if gy == 1 && k == 2 {
                mix(base, WHITE, 0.03)
            } else {
                base
            };
            cv.set(x, y, c);
        }
    }
    for row in 0..=(y1 - y0) / ph {
        let yy = y0 + row * ph + 2 * k - (k - 1);
        if yy >= rivet_above {
            continue;
        }
        let off = if row % 2 == 1 { pw / 2 } else { 0 };
        let mut x = -off;
        while x < cv.w {
            for xx in [x + 2 * k - (k - 1), x + pw - 2 * k] {
                if (0..cv.w).contains(&xx) {
                    let b = cv.get(xx, yy);
                    rivet(cv, k, xx, yy, b);
                }
            }
            x += pw;
        }
    }
}

/// The roof beam across the top, `3k` tall, rivets every 16k.
fn ibeam(cv: &mut Canvas, k: i32) {
    let h = 3 * k;
    for x in 0..cv.w {
        for j in 0..h {
            let c = if j == h - 1 {
                TANK[3]
            } else if j == 0 || (j == h - 2 && k == 2) {
                TANK[2]
            } else {
                TANK[1]
            };
            cv.set(x, j, c);
        }
        cv.set(x, h, OL);
    }
    let mut x = 4 * k;
    while x < cv.w {
        rivet(cv, k, x, 1, TANK[2]);
        x += 16 * k;
    }
}

/// A vertical back pipe 2k wide (lit left column, mid, shadow right, `OL` both sides), a step
/// darker below `calm`, with a flange (1k + 1 tall, 1 px proud) at `flange`.
fn vpipe(cv: &mut Canvas, k: i32, x: i32, (y0, y1): (i32, i32), mat: [Rgb; 4], flange: i32, calm: i32) {
    let w = 2 * k;
    for y in y0..y1 {
        cv.set(x - 1, y, OL);
        cv.set(x + w, y, OL);
        let d = usize::from(y >= calm);
        for i in 0..w {
            cv.set(
                x + i,
                y,
                if i == 0 {
                    mat[3 - d]
                } else if i == w - 1 {
                    mat[1 - d]
                } else {
                    mat[2 - d]
                },
            );
        }
    }
    for j in 0..=k {
        for i in -1..=w {
            cv.set(
                x + i,
                flange + j,
                if j == 0 {
                    mat[3]
                } else if i < w - 1 {
                    mat[2]
                } else {
                    mat[1]
                },
            );
        }
    }
}

fn gauge(cv: &mut Canvas, k: i32, (cx, cy, r): (f32, f32, f32), ang: f32) {
    disc_fill(cx, cy, r + 0.6, |x, y, nx, ny, d| {
        let c = if d > r - 0.6 {
            OL
        } else if d > r - 0.6 - k as f32 {
            if nx + ny < -0.3 {
                DBRS[3]
            } else if nx + ny < 0.5 {
                DBRS[2]
            } else {
                DBRS[1]
            }
        } else if nx + ny < 0.2 {
            FACE[1]
        } else {
            FACE[0]
        };
        cv.set(x, y, c);
    });
    let a = (ang - 90.0).to_radians();
    for i in 0..(r - k as f32) as i32 {
        cv.p(cx + a.cos() * i as f32 * 0.9 - 0.5, cy + a.sin() * i as f32 * 0.9 - 0.5, NEEDLE);
    }
    cv.p(cx - 0.5, cy - 0.5, OL);
}

fn valve(cv: &mut Canvas, k: i32, (cx, cy, r): (f32, f32, f32)) {
    let kf = k as f32;
    disc_fill(cx, cy, r + 0.5, |x, y, nx, ny, d| {
        let c = if d > r - 0.5 {
            OL
        } else if d > r - 0.5 - kf {
            if nx + ny < -0.2 { DCOP[3] } else { DCOP[2] }
        } else if d < kf {
            DCOP[2]
        } else if (x as f32 + 0.5 - cx).abs() < 0.5 * kf || (y as f32 + 0.5 - cy).abs() < 0.5 * kf {
            DCOP[1]
        } else {
            return;
        };
        cv.set(x, y, c);
    });
}

/// A big riveted storage tank on the floor: a dome, hoops every 10k, a hatch, a ladder, a porthole
/// of stored gold (`fill`), a gauge.
fn tank(cv: &mut Canvas, k: i32, (x0, w, ytop, fy, calm): (i32, i32, i32, i32, i32), dome: i32, gauge_at: (f32, f32, f32), fill: f32) {
    let dome = dome * k;
    let wf = w as f32;
    let cx = x0 as f32 + wf / 2.0;
    let bt = ytop + dome;
    let inside = |x: i32, y: i32| {
        if !(x0..x0 + w).contains(&x) || y >= fy || y < ytop {
            return false;
        }
        if y >= bt {
            return true;
        }
        let ny = (bt as f32 - y as f32 - 0.5) / dome as f32;
        let nx = (x as f32 + 0.5 - cx) / (wf / 2.0);
        nx * nx + ny * ny <= 1.0
    };
    for y in ytop..fy {
        for x in x0..x0 + w {
            if !inside(x, y) {
                continue;
            }
            let u = (x as f32 + 0.5 - x0 as f32) / wf;
            let mut i = if y < bt {
                let ny = (bt as f32 - y as f32 - 0.5) / dome as f32;
                if u < 0.42 && ny > 0.3 {
                    4
                } else if u < 0.62 {
                    3
                } else {
                    2
                }
            } else {
                col_tone(u)
            };
            if y >= calm {
                i = i.saturating_sub(2);
            }
            cv.set(x, y, TANK[i]);
        }
    }
    outline_shape(cv, inside, (x0, ytop, x0 + w, fy));
    // hoops
    let mut hy = bt;
    while hy < fy - 3 * k {
        for x in x0..x0 + w {
            let u = (x as f32 + 0.5 - x0 as f32) / wf;
            let c = match (hy >= calm, u < 0.75) {
                (false, true) => TANK[4],
                (false, false) => TANK[3],
                (true, true) => TANK[2],
                (true, false) => TANK[1],
            };
            cv.set(x, hy, c);
            if k == 2 {
                cv.set(x, hy + 1, TANK[0]);
            }
            shade(cv, x, hy - 1, OL, 0.5);
        }
        if hy < calm {
            let mut x = x0 + 2 * k;
            while x < x0 + w - k {
                cv.set(x, hy - if k == 2 { 2 } else { 1 }, mix(TANK[4], WHITE, 0.08));
                x += 4 * k;
            }
        }
        hy += 10 * k;
    }
    // the hatch on the dome
    let hx0 = x0 + (wf * 0.30) as i32;
    for y in ytop - k..=ytop + k {
        for x in hx0..hx0 + 6 * k {
            let dy = (bt as f32 - y as f32 - 0.5) / dome as f32;
            let nx = (x as f32 + 0.5 - cx) / (wf / 2.0);
            if nx * nx + dy * dy <= 1.0 && y > ytop + k / 2 {
                continue;
            }
            cv.set(x, y, if y == ytop - k { TANK[4] } else { TANK[2] });
        }
    }
    outline_shape(cv, |x, y| (hx0..hx0 + 6 * k).contains(&x) && (ytop - k..=ytop).contains(&y), (hx0, ytop - k, hx0 + 6 * k, ytop + 1));
    // the ladder
    let lx = x0 + (wf * 0.84) as i32;
    for y in bt - k..fy {
        let dim = y >= calm;
        for rx in [lx, lx + 3 * k] {
            cv.set(rx, y, if dim { TANK[1] } else { TANK[4] });
            cv.set(rx + 1, y, OL);
        }
        if (y - bt).rem_euclid(if k == 1 { 3 } else { 4 }) == 0 {
            for x in lx + 1..lx + 3 * k {
                cv.set(x, y, if dim { TANK[0] } else { TANK[3] });
            }
        }
    }
    // the porthole: the stored gold
    let (pcx, pcy, pr) = (x0 as f32 + wf * 0.16, (bt + 4 * k) as f32, 2.6 * k as f32);
    let lvl = pcy + pr - fill * 2.0 * pr;
    disc_fill(pcx, pcy, pr + 0.5, |x, y, nx, ny, d| {
        let c = if d > pr - 0.5 {
            OL
        } else if d > pr - 0.5 - k as f32 {
            if nx + ny < -0.2 { TANK[4] } else { TANK[2] }
        } else if y as f32 + 0.5 > lvl {
            if nx < -0.2 || (y as f32 + 0.5 - lvl).abs() < 1.0 {
                DGOLD[2]
            } else if nx < 0.5 {
                DGOLD[1]
            } else {
                DGOLD[0]
            }
        } else {
            PORT_DARK
        };
        cv.set(x, y, c);
    });
    cv.p(pcx - pr * 0.45, pcy - pr * 0.45, mix(GLASS_LIT, PORT_DARK, 0.4));
    gauge(cv, k, (gauge_at.0, gauge_at.1, 3.2 * k as f32), gauge_at.2);
}

/// A distillation column: a narrow cylinder with a round cap, trays every 5k, stub pipes.
fn column(cv: &mut Canvas, k: i32, (x0, w, ytop, fy, calm): (i32, i32, i32, i32, i32)) {
    let cap = 2 * k;
    let inside = |x: i32, y: i32| {
        if !(x0..x0 + w).contains(&x) || y >= fy || y < ytop {
            return false;
        }
        y >= ytop + cap || (x as f32 + 0.5 - (x0 as f32 + w as f32 / 2.0)).abs() < w as f32 / 2.0 - (ytop + cap - y) as f32 * 0.9
    };
    for y in ytop..fy {
        for x in x0..x0 + w {
            if !inside(x, y) {
                continue;
            }
            let mut i = col_tone((x as f32 + 0.5 - x0 as f32) / w as f32);
            if y < ytop + cap {
                i = (i + 1).min(4);
            }
            if y >= calm {
                i = i.saturating_sub(2);
            }
            cv.set(x, y, TANK[i]);
        }
    }
    outline_shape(cv, inside, (x0, ytop, x0 + w, fy));
    let mut n = 0;
    let mut y = ytop + cap + 3 * k;
    while y < fy - 2 * k {
        for x in x0 - 1..x0 + w + 1 {
            cv.set(x, y, if y < calm { TANK[3] } else { TANK[1] });
            if k == 2 {
                cv.set(x, y + 1, TANK[0]);
            }
        }
        if y < calm && n % 2 == 0 {
            for x in x0 + w + 1..x0 + w + 3 * k {
                cv.set(x, y - 1, OL);
                cv.set(x, y, DCOP[3]);
                if k == 2 {
                    cv.set(x, y + 1, DCOP[1]);
                }
                cv.set(x, y + k, OL);
            }
            for j in -k..2 * k {
                cv.set(x0 + w + 3 * k, y + j, DCOP[2]);
            }
        }
        n += 1;
        y += 5 * k;
    }
}

/// A caged bulkhead light with a stepped wash on the wall.
fn cage_lamp(cv: &mut Canvas, k: i32, cx: f32, y: f32) {
    for (r, a) in [(10.0 * k as f32, 0.04), (6.0 * k as f32, 0.05)] {
        for yy in (y - r) as i32..=(y + r) as i32 {
            for xx in (cx - r) as i32..=(cx + r) as i32 {
                if (xx as f32 + 0.5 - cx).hypot((yy as f32 + 0.5 - y) * 1.3) < r {
                    shade(cv, xx, yy, hx(0xffb060), a);
                }
            }
        }
    }
    let (x0, y0) = ((cx - 1.5 * k as f32) as i32, (y - 1.5 * k as f32) as i32);
    for yy in y0..y0 + 3 * k {
        for xx in x0..x0 + 3 * k {
            let edge = xx == x0 || xx == x0 + 3 * k - 1 || yy == y0 || yy == y0 + 3 * k - 1;
            let mut c = if edge { if xx == x0 || yy == y0 { DBRS[3] } else { DBRS[1] } } else { hx(0xe8a050) };
            if !edge && xx == cx as i32 {
                c = DBRS[1];
            }
            cv.set(xx, yy, c);
        }
    }
    outline_shape(cv, |a, b| (x0..x0 + 3 * k).contains(&a) && (y0..y0 + 3 * k).contains(&b), (x0, y0, x0 + 3 * k, y0 + 3 * k));
}

/// A short catwalk between the tank and the column.
fn gantry(cv: &mut Canvas, k: i32, y: i32, (x0, x1): (i32, i32)) {
    for x in x0..x1 {
        cv.set(x, y - 1, OL);
        cv.set(x, y, TANK[4]);
        for j in 1..2 * k {
            cv.set(x, y + j, if (x - x0) % (3 * k) == 0 { OL } else { TANK[2] });
        }
        cv.set(x, y + 2 * k, OL);
        cv.set(x, y - 4 * k - 1, OL);
        cv.set(x, y - 4 * k, TANK[4]);
        cv.set(x, y - 4 * k + 1, OL);
    }
    let mut posts: Vec<i32> = (x0 + 2 * k..x1 - 3 * k).step_by((7 * k) as usize).collect();
    posts.push(x1 - 2 * k);
    for px in posts {
        for yy in y - 4 * k + 2..y - 1 {
            cv.set(px - 1, yy, OL);
            cv.set(px, yy, TANK[3]);
            cv.set(px + 1, yy, OL);
        }
    }
    for (bx, d) in [(x0, 1), (x1 - 1, -1)] {
        for i in 0..4 * k {
            cv.set(bx + d * i, y + 6 * k - i, TANK[2]);
            cv.set(bx + d * i, y + 6 * k - i + 1, OL);
        }
    }
}

fn kick_plate(cv: &mut Canvas, k: i32, fy: i32) {
    for y in fy - 3 * k..fy {
        for x in 0..cv.w {
            cv.set(x, y, if y > fy - 3 * k { WALL[1] } else { WALL[0] });
        }
    }
    let mut x = 8 * k;
    while x < cv.w {
        rivet(cv, k, x, fy - 2 * k, WALL[2]);
        x += 16 * k;
    }
}

/// The tank hall, in 80k modules from x = 0 (tank, risers and a valve, a distillation column, a
/// caged lamp, a gantry in the 12-row band), under a roof beam, over a kick plate and the walkway.
pub(super) fn tank_hall(cv: &mut Canvas, k: i32, fy: i32, rows: i32) {
    let tall = rows >= 12;
    let calm = if tall { 20 * k } else { 13 * k };
    plate_wall(cv, k, (0, fy), &[(0, WALL[3]), (14 * k, WALL[2]), (calm + 6 * k, WALL[1])], calm);
    let m = 80 * k;
    let mut m0 = 0;
    while m0 < cv.w + m {
        let n = (m0 / m) as usize;
        vpipe(cv, k, m0 + 48 * k, (3 * k, fy), DCOP, 12 * k, calm);
        vpipe(cv, k, m0 + 53 * k, (3 * k, fy), [TANK[1], TANK[2], TANK[3], TANK[4]], 9 * k, calm);
        valve(cv, k, ((m0 + 49 * k) as f32, (if tall { 15 } else { 10 } * k) as f32, 3.0 * k as f32));
        column(cv, k, (m0 + 58 * k, 12 * k, if tall { 9 } else { 8 } * k, fy, calm));
        cage_lamp(cv, k, (m0 + 75 * k) as f32, (if tall { 11 } else { 9 } * k) as f32);
        let gy = if tall { 18 } else { 14 } * k;
        tank(
            cv,
            k,
            (m0 + 4 * k, 40 * k, if tall { 7 } else { 6 } * k, fy, calm),
            if tall { 7 } else { 5 },
            ((m0 + 4 * k) as f32 + 40.0 * k as f32 * 0.66, gy as f32, -60.0 + 45.0 * (n % 3) as f32),
            [0.62, 0.38, 0.8][n % 3],
        );
        if tall {
            gantry(cv, k, 16 * k, (m0 + 44 * k, m0 + 58 * k));
        }
        m0 += m;
    }
    ibeam(cv, k);
    let mut x = 28 * k;
    while x < cv.w {
        for y in 3 * k + 1..4 * k {
            cv.set(x - k, y, TANK[3]);
            if k == 2 {
                cv.set(x - k + 1, y, TANK[1]);
            }
        }
        x += 24 * k;
    }
    kick_plate(cv, k, fy);
    walkway(cv, k, fy);
}

/// The walkway: a lit lip, a slanted hazard band, steel grating, a riveted front beam.
fn walkway(cv: &mut Canvas, k: i32, fy: i32) {
    let h = cv.h;
    for y in fy..h {
        let j = y - fy;
        for x in 0..cv.w {
            let c = if j == 0 {
                GRATE[4]
            } else if j <= k {
                if ((x + j) / (2 * k)) % 2 == 0 { HAZ[0] } else { HAZ[1] }
            } else if j == k + 1 {
                OL
            } else if y >= h - k {
                if y == h - k { GRATE[2] } else { GRATE[1] }
            } else if x % (32 * k) == 0 {
                OL
            } else {
                let g = j - (k + 2);
                let rowi = g / (2 * k);
                let xo = (x + if rowi % 2 == 1 { (1.5 * k as f32) as i32 } else { 0 }) % (3 * k);
                let hole = g % (2 * k) >= k && xo < 2 * k;
                if hole {
                    GRATE[0]
                } else if g % (2 * k) == 0 {
                    GRATE[3]
                } else {
                    GRATE[2]
                }
            };
            cv.set(x, y, c);
        }
    }
    if k == 2 {
        let mut x = 8 * k;
        while x < cv.w {
            rivet(cv, k, x, h - k, GRATE[2]);
            x += 16 * k;
        }
    }
}

// ------------------------------------------------------------------ the workstation

/// A steel bench `x0..x1` with its top at `top`: a slab, a leg and foot plate, a two-drawer cabinet
/// with brass pulls and an LED (lit while its agent works), a stretcher, a plinth.
pub(super) fn workbench(cv: &mut Canvas, k: i32, (x0, x1): (i32, i32), top: i32, fy: i32, on: bool) {
    let mut sp = Spr::new();
    let p = |sp: &mut Spr, x: i32, y: i32, c: Rgb| sp.p(x as f32, y as f32, c);
    for x in x0..x1 {
        p(&mut sp, x, top, if x < x1 - 2 { STEEL[3] } else { STEEL[2] });
        for j in 1..2 * k {
            p(&mut sp, x, top + j, if j < k { STEEL[2] } else { STEEL[1] });
        }
    }
    for y in top + 2 * k..fy - k {
        for i in 0..2 * k {
            p(&mut sp, x0 + k + i, y, if i == 0 { STEEL[2] } else { STEEL[1] });
        }
    }
    for y in fy - k..fy {
        for x in x0..x0 + 4 * k {
            p(&mut sp, x, y, if y == fy - k { STEEL[1] } else { STEEL[0] });
        }
    }
    let (cx0, cx1, cy0, cy1) = (x0 + 7 * k, x1 - k, top + 2 * k, fy - k);
    let mid = (cy0 + cy1) / 2;
    for y in cy0..cy1 {
        for x in cx0..cx1 {
            let c = if y == mid {
                INK
            } else if x == cx1 - 1 {
                CAB[0]
            } else if y == cy0 || y == mid + 1 {
                CAB[2]
            } else {
                CAB[1]
            };
            p(&mut sp, x, y, c);
        }
    }
    for y in cy1..fy {
        for x in cx0 + k..cx1 - k {
            p(&mut sp, x, y, STEEL[0]);
        }
    }
    for x in x0 + 3 * k..cx0 {
        p(&mut sp, x, fy - 3 * k, STEEL[1]);
    }
    ol(&mut sp);
    let hc = (cx0 + cx1) / 2;
    for dy in [(cy0 + mid) / 2 + 1, (mid + cy1) / 2 + 1] {
        for x in hc - k..hc + k {
            sp.over(x as f32, dy as f32, if x < hc + k - 1 { BRASS[2] } else { BRASS[1] });
        }
    }
    for i in 0..k {
        sp.over((cx1 - 2 - i) as f32, (cy0 + 1 + i32::from(k == 2)) as f32, if on { LED_ON } else { LED_OFF });
    }
    sp.blit_at(cv, 0, 0, None, 1.0);
}

/// A swivel stool with a leather seat at `fy - 7k` (the seat row the characters sit on).
pub(super) fn work_stool(cv: &mut Canvas, k: i32, x: i32, fy: i32) {
    let mut sp = Spr::new();
    let p = |sp: &mut Spr, x: i32, y: i32, c: Rgb| sp.p(x as f32, y as f32, c);
    let st = fy - 7 * k;
    let hd = i32::from(k == 2);
    for i in -3 * k..=3 * k {
        p(&mut sp, x + i, st, if i < 2 * k { SEAT[3] } else { SEAT[2] });
        for j in 1..=k {
            p(&mut sp, x + i, st + j, SEAT[1]);
        }
    }
    for y in st + k + 1..fy - 1 {
        p(&mut sp, x, y, STEEL[2]);
        if k == 2 {
            p(&mut sp, x + 1, y, STEEL[1]);
        }
    }
    for i in -2 * k..2 * k + 1 + hd {
        p(&mut sp, x + i, fy - 3 * k, if i < 2 * k { STEEL[3] } else { STEEL[2] });
    }
    for i in -3 * k..3 * k + 1 + hd {
        p(&mut sp, x + i, fy - 1 - hd, STEEL[1]);
    }
    for cx in [x - 3 * k, x + 3 * k + hd] {
        for j in 0..k {
            p(&mut sp, cx, fy - 1 - j, STEEL[0]);
        }
    }
    ol(&mut sp);
    sp.blit_at(cv, 0, 0, None, 1.0);
}

/// An enamel factory pendant hung from the main at x; when on, a stepped cone of light under it
/// down to the bench (two flat tones, no blur).
pub(super) fn work_lamp(cv: &mut Canvas, k: i32, x: i32, y_ceil: i32, on: bool, fy: i32) {
    let cap_y = y_ceil + 2 * k;
    let sy = cap_y + k;
    let bot = sy + 3 * k;
    if on {
        for yy in bot + k..fy - 9 * k {
            let hw = 4 * k + (yy - bot) / 2;
            for xx in x - hw..=x + hw {
                let a = if ((xx - x).abs() as f32) < hw as f32 / 2.0 { 0.07 } else { 0.04 };
                shade(cv, xx, yy, hx(0xffd68a), a);
            }
        }
    }
    let mut sp = Spr::new();
    for yy in y_ceil..cap_y {
        sp.p(x as f32, yy as f32, hx(0x1a1a1a));
    }
    for yy in cap_y..sy {
        for xx in x - k..=x + k {
            sp.p(xx as f32, yy as f32, if xx <= x { BRASS[2] } else { BRASS[1] });
        }
    }
    let kf = k as f32;
    for j in 0..3 * k {
        let hw = 1.5 * kf + j as f32 * (5.0 * kf - 1.5 * kf) / (3 * k - 1) as f32;
        for xx in (x as f32 - hw) as i32..=(x as f32 + hw) as i32 {
            let u = (xx as f32 - (x as f32 - hw)) / (2.0 * hw);
            let mut c = if u < 0.33 {
                ENAMEL[2]
            } else if u < 0.8 {
                ENAMEL[1]
            } else {
                ENAMEL[0]
            };
            if j == 3 * k - 1 && ((xx - x).abs() as f32) < hw - 1.0 {
                c = ENAMEL[3];
            }
            sp.p(xx as f32, (sy + j) as f32, c);
        }
    }
    ol(&mut sp);
    for i in -k + i32::from(k == 2)..k {
        sp.over((x + i) as f32, bot as f32, if on { hx(0xfff2c8) } else { hx(0x5a5a50) });
    }
    sp.blit_at(cv, 0, 0, None, 1.0);
}

// ------------------------------------------------------------------ the gold route

/// The main along the ceiling at y (2k thick) from x0 to x1, in 24k modules: a brass flange,
/// copper, a flange, a 15k glass window (where the gold shows). Returns the windows.
pub(super) fn main_pipe(cv: &mut Canvas, k: i32, (x0, x1): (i32, i32), y: i32) -> Vec<(i32, i32)> {
    for x in x0..x1 + k {
        let loc = (x - x0) % (24 * k);
        let cap = x >= x1;
        let flange = cap || loc < k || (8 * k..9 * k).contains(&loc);
        let glass = loc >= 9 * k && !cap;
        if flange {
            let fl = if cap { x - x1 } else { (x - x0) % k };
            let col = if fl == 0 {
                BRASS[3]
            } else if fl == k - 1 {
                BRASS[1]
            } else {
                BRASS[2]
            };
            for j in -1..=2 * k {
                cv.set(x, y + j, if (0..2 * k).contains(&j) { col } else { mix(col, INK, 0.25) });
            }
            shade(cv, x, y - 2, INK, 0.7);
            shade(cv, x, y + 2 * k + 1, INK, 0.7);
            continue;
        }
        for j in 0..2 * k {
            let c = if glass {
                if k == 2 {
                    if j == 0 {
                        mix(GLASS_LIT, INK, 0.15)
                    } else if j == 2 * k - 1 {
                        GLASS_DARK
                    } else {
                        GLASS_IN
                    }
                } else if j == 0 {
                    GLASS_IN
                } else {
                    GLASS_MID
                }
            } else if j == 0 {
                COPPER[3]
            } else if j < k {
                COPPER[2]
            } else {
                COPPER[1]
            };
            cv.set(x, y + j, c);
        }
        shade(cv, x, y - 1, INK, 0.7);
        shade(cv, x, y + 2 * k, INK, 0.7);
    }
    (x0 + 9 * k..x1).step_by((24 * k) as usize).map(|wx| (wx, (wx + 15 * k).min(x1))).collect()
}

/// Gold slugs in the main's windows, moving left toward the flask: only in windows left of the
/// farthest working bench's junction (`far`), so the pipe shows which benches feed the flask.
pub(super) fn main_flow(cv: &mut Canvas, k: i32, y: i32, wins: &[(i32, i32)], far: i32, t: f64) {
    let rows: &[i32] = if k == 2 { &[1, 2] } else { &[0] };
    for (i, &(wx0, wx1)) in wins.iter().enumerate() {
        if wx0 >= far {
            continue;
        }
        let span = ((wx1 - wx0) + 3 * k) as f64;
        let u = (t * 6.0 * k as f64 + (i as i32 * 7 * k) as f64).rem_euclid(span);
        let sx = (wx1 as f64 - u) as i32;
        for x in sx..sx + 3 * k {
            if !(wx0 <= x && x < wx1.min(far)) {
                continue;
            }
            for &r in rows {
                let c = if k == 2 && r == 2 {
                    GOLD[1]
                } else if x == sx {
                    GOLD[3]
                } else {
                    GOLD[2]
                };
                cv.set(x, y + r, c);
            }
        }
    }
}

/// Where a bench's riser meets the main: a brass saddle.
pub(super) fn junction(cv: &mut Canvas, k: i32, x: i32, y: i32) {
    let mut sp = Spr::new();
    let kf = k as f32;
    for yy in y + 2 * k..=y + 3 * k {
        for xx in x - (1.5 * kf) as i32..=x + (1.5 * kf) as i32 {
            let u = (xx as f32 - (x as f32 - 1.5 * kf)) / (3.0 * kf);
            sp.p(
                xx as f32,
                yy as f32,
                if u < 0.25 {
                    BRASS[3]
                } else if u < 0.7 {
                    BRASS[2]
                } else {
                    BRASS[1]
                },
            );
        }
    }
    ol(&mut sp);
    sp.blit_at(cv, 0, 0, None, 1.0);
}

/// A bench's glass riser from y0 (its side arm) up to y1 (under the main), with a sight bulb at
/// its middle when it is long enough (12k).
pub(super) fn riser(cv: &mut Canvas, k: i32, x: i32, (y0, y1): (i32, i32)) {
    super::tube_v(cv, k, x, (y0, y1));
    if y0 - y1 >= 12 * k {
        let by = (y0 + y1) / 2;
        let r = 1.5 * k as f32 + 0.5;
        disc_fill(x as f32 + 0.5, by as f32 + 0.5, r + 0.6, |xx, yy, nx, ny, d| {
            let c = if d > r - 0.6 {
                INK
            } else if d > r - 1.6 {
                if nx + ny < 0.0 { GLASS_LIT } else { GLASS_DARK }
            } else {
                GLASS_IN
            };
            cv.set(xx, yy, c);
        });
        let (gx, gy) = if k == 2 { (x - k + 1, by - k + 1) } else { (x, by - k) };
        cv.set(gx, gy, mix(WHITE, GLASS_LIT, 0.3));
    }
}

/// The riser's brass clamps every 6k (drawn over the gold beads, so a bead slides behind them).
pub(super) fn clamps(cv: &mut Canvas, k: i32, x: i32, (y0, y1): (i32, i32)) {
    let bulb = y0 - y1 >= 12 * k;
    let by = (y0 + y1) / 2;
    let hw = if k == 2 { 2 } else { 1 };
    let mut cy = y1 + 3 * k;
    while cy < y0 - k {
        if !(bulb && (cy - by).abs() < 2 * k + 1) {
            for xx in x - hw..=x + hw {
                cv.set(xx, cy, if xx < x + hw { BRASS[2] } else { BRASS[1] });
                shade(cv, xx, cy + 1, INK, 0.6);
            }
        }
        cy += 6 * k;
    }
}

/// The main turning down into the flask's neck: copper with brass collars.
pub(super) fn downpipe(cv: &mut Canvas, k: i32, fcx: i32, y: i32, ftop: i32) {
    let x0 = fcx - k;
    for yy in y + 2 * k..ftop - 1 {
        for j in 0..2 * k {
            cv.set(
                x0 + j,
                yy,
                if j == 0 {
                    COPPER[3]
                } else if j < k {
                    COPPER[2]
                } else {
                    COPPER[1]
                },
            );
        }
    }
    for yy in (y + 2 * k..y + 3 * k).chain([ftop - 2]) {
        for j in -1..=2 * k {
            cv.set(
                x0 + j,
                yy,
                if j <= 0 {
                    BRASS[3]
                } else if j < 2 * k {
                    BRASS[2]
                } else {
                    BRASS[1]
                },
            );
        }
    }
}

/// Gold dropping into the flask while anything flows: each piece falls from the downpipe's
/// nozzle as its own droplet, speeding up, and plops into the gold: a little crown splashes up,
/// then a ripple runs out across the surface. One droplet every `1.4 s / working benches` (at
/// least 0.45 s apart). `hw`: the surface's half width at `level`.
/// Seconds between droplets: 1.4 s ÷ the working benches, at least 0.45 s.
pub(super) fn drip_period(working: usize) -> f64 {
    (1.4 / working.max(1) as f64).max(0.45)
}

/// The droplets: `drip` is the drops so far (fractional), `period` the seconds between them now.
pub(super) fn drops(cv: &mut Canvas, k: i32, (fcx, ftop, level, hw): (i32, i32, i32, i32), drip: f64, period: f64) {
    let (fall, splash) = (0.42, 0.4);
    let x = fcx - i32::from(k == 2);
    let y0 = ftop - 1;
    let now = drip.floor();
    for j in 0..3 {
        let age = (drip - (now - j as f64)) * period;
        if age < fall {
            // falling: y grows with the square of time (it speeds up)
            let u = age / fall;
            let y = y0 + ((level - y0) as f64 * u * u) as i32;
            if k == 2 {
                cv.set(x, y - 2, GOLD[3]);
                cv.set(x, y - 1, GOLD[2]);
                cv.set(x + 1, y - 1, GOLD[2]);
                cv.set(x, y, GOLD[1]);
                cv.set(x + 1, y, GOLD[1]);
            } else {
                cv.set(x, y - 1, GOLD[3]);
                cv.set(x, y, GOLD[2]);
            }
        } else if age < fall + splash {
            let s = age - fall;
            if s < 0.14 {
                // the plop: a crown of gold thrown up either side
                let crown: &[(i32, i32)] = if k == 2 { &[(-1, -1), (2, -1), (-2, -2), (3, -2), (-2, -3), (3, -3)] } else { &[(-1, -1), (1, -1)] };
                for &(dx, dy) in crown {
                    cv.set(x + dx, level + dy, if dy == -1 { GOLD[2] } else { GOLD[3] });
                }
            } else {
                // a ripple running out across the surface
                let w = 1 + ((s - 0.14) / (splash - 0.14) * hw as f64) as i32;
                for dx in [-w, w + i32::from(k == 2)] {
                    if dx.abs() <= hw {
                        cv.set(x + dx, level + 1, mix(GOLD[3], WHITE, 0.25));
                    }
                }
            }
        }
    }
}

#[path = "full_concepts.rs"]
#[allow(dead_code, unused, clippy::all)]
pub(crate) mod full_concepts;
