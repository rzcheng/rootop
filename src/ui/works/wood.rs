//! What the session list, the focus card and the notes are made of: planks of dark wood on two
//! ropes, in front of the sky. The sky shows through a little, and in the gaps between planks; a
//! plank someone waits on is lit by the lantern that hangs under the list.

use super::draw::{AMBER, LINE, Px};
use crate::ui::color::{Rgb, hex, mix};

/// Dark walnut, on the plum side of brown (what letters on a plank fade into).
pub const WOOD: Rgb = hex(0x17121d);
/// the light along a plank's top edge: the night's, not a lamp's
const RIM: Rgb = hex(0x635a7c);
const SHADE: Rgb = hex(0x07060c);
const ROPE: [Rgb; 2] = [hex(0x9a9284), hex(0x544c4c)];
const IRON: Rgb = hex(0x2c2a38);
/// an unlit lantern's glass
const GLASS: Rgb = hex(0x4a5f78);

/// How a plank looks this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Plank {
    /// the lantern's light on it (0..1)
    pub glow: f32,
    /// it is the picked one's
    pub picked: bool,
    /// how solid (a note fades in and out); 0 counts as whole
    pub fade: f32,
}

/// A stable 0..1 for a place, for grain and worn ends.
fn h(a: i32, b: i32) -> f32 {
    let x = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    let x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((x ^ (x >> 13)) % 1000) as f32 / 1000.0
}

/// One plank over cells (x, y, w, rows), down to `foot` (px of the picture) at most. Its last px
/// row is the gap under it.
pub fn plank(px: &mut Px, (x, y, w, rows): (u16, u16, u16, u16), foot: i32, l: Plank) {
    let k = px.k;
    let (x0, x1) = (x as i32 * 2 * k, (x + w) as i32 * 2 * k);
    let (y0, y1) = (y as i32 * 4 * k, (y + rows) as i32 * 4 * k);
    let solid = if l.fade > 0.0 { l.fade.min(1.0) } else { 1.0 };
    // (each is cut a little differently)
    let (l0, r0) = (x0 + (h(y0, 3) * 2.2) as i32 * k, x1 - (h(y0, 5) * 2.2) as i32 * k);
    let tone = h(y0, 9) * 0.10;
    let body = mix(WOOD, RIM, tone * 0.6 + if l.picked { 0.30 } else { 0.0 });
    let span = (x1 - x0) as f32;
    for py in y0.max(0)..y1.min(foot).min(px.cv.h) {
        let gap = py == y1 - 1;
        let top = py == y0;
        // long streaks of grain, a px tall
        let streak = h(py, 21);
        for qx in l0.max(0)..r0.min(px.cv.w) {
            let i = (py * px.cv.w + qx) as usize;
            let under = px.cv.px[i];
            if gap {
                px.cv.px[i] = mix(under, SHADE, if k == 2 { 0.66 } else { 0.86 } * solid);
                continue;
            }
            // (its corners are worn)
            if (qx == l0 || qx == r0 - 1) && (top || py == y1 - 2) {
                px.cv.px[i] = mix(under, SHADE, 0.35 * solid);
                continue;
            }
            let mut c = body;
            if top {
                c = mix(c, RIM, if k == 2 { 0.42 } else { 0.12 });
            } else if py == y1 - 2 && k == 2 {
                c = mix(c, SHADE, 0.35);
            } else if streak > 0.55 && h((qx + py * 7) / (17 * k), py) > 0.45 {
                c = mix(c, SHADE, 0.16);
            }
            if l.glow > 0.0 {
                // brightest at the number, gone by the far end
                let u = (qx - x0) as f32 / span;
                c = mix(c, AMBER, l.glow * (0.07 + 0.25 * (1.0 - u).powi(3)) * if top { 1.6 } else { 1.0 });
            }
            px.cv.px[i] = mix(under, c, solid * if top && k == 2 { 0.96 } else { 0.94 });
        }
    }
    if l.picked && k == 2 {
        // a thin bright edge over and under it
        for qx in l0 + k..r0 - k {
            for qy in [y0, y1 - 1] {
                if qy < foot {
                    px.cv.blend(qx, qy, LINE, 0.55);
                }
            }
        }
    }
}

/// The two ropes a board of planks hangs on: down its sides from px `y0` to `y1`, a wrap at the top
/// of every plank (`tops`, px), a short frayed tail under the last.
pub fn ropes(px: &mut Px, (x, w): (u16, u16), (y0, y1): (i32, i32), tops: impl Fn(i32) -> bool, fade: f32) {
    let k = px.k;
    for (side, x0) in [x as i32 * 2 * k + k / 2, (x + w) as i32 * 2 * k - k - k / 2].into_iter().enumerate() {
        let tail = (3 + side as i32) * k;
        for py in y0..y1 + tail {
            let end = (py - y1) as f32 / tail as f32;
            // laid strands: light and dark by turns
            let c = ROPE[((py / k.max(1) + side as i32) % 3 == 0) as usize];
            for j in 0..k {
                let c = if j == 1 { mix(c, ROPE[1], 0.5) } else { c };
                px.cv.blend(x0 + j, py, c, fade * if end > 0.0 { 1.0 - 0.6 * end } else { 0.85 });
            }
            // the wrap round the plank, and the knot at the end
            if tops(py) || (py >= y1 && py < y1 + k) {
                px.cv.blend(x0 - 1, py, ROPE[1], fade);
                px.cv.blend(x0 + k, py, ROPE[1], fade);
            }
        }
    }
}

/// The lantern under the board, hanging at px (cx, y): lit (0..1) while someone waits on you.
pub fn lantern(px: &mut Px, (cx, y): (i32, i32), lit: f32, t: f64, calm: bool) {
    let k = px.k;
    let sway = if calm { 0.0 } else { (t * 0.8).sin() as f32 * 0.9 };
    let breath = if calm { 1.0 } else { 0.9 + 0.1 * (t * 1.7).sin() as f32 };
    // its cord
    for j in 0..3 * k {
        let x = cx + (sway * j as f32 / (8.0 * k as f32)).round() as i32;
        px.cv.blend(x, y + j, ROPE[1], 0.95);
    }
    let x = cx + (sway * 0.6).round() as i32;
    let top = y + 3 * k;
    if lit > 0.02 {
        px.glow((x as f32 + 0.5) / k as f32, (top as f32 + 3.0 * k as f32) / k as f32, 13.0, AMBER, 0.42 * lit * breath);
    }
    // cap, glass, foot (half widths in px of the picture)
    let rows: &[(i32, u8)] = if k == 2 {
        &[(0, 0), (1, 0), (3, 0), (2, 1), (3, 1), (3, 1), (3, 1), (3, 1), (2, 1), (3, 0), (2, 0)]
    } else {
        &[(0, 0), (1, 0), (1, 1), (1, 1), (1, 1), (1, 0)]
    };
    for (j, &(hw, part)) in rows.iter().enumerate() {
        for dx in -hw..=hw {
            let c = if part == 0 {
                mix(IRON, RIM, if dx <= 0 { 0.35 } else { 0.0 })
            } else {
                let core = 1.0 - (dx.abs() as f32 / (hw + 1) as f32);
                let hot = mix(AMBER, hex(0xfff0c8), core * 0.75);
                let cold = mix(mix(GLASS, SHADE, 0.45), GLASS, core);
                // (the cage's bars)
                if k == 2 && dx.abs() == hw { IRON } else { mix(cold, hot, lit * breath) }
            };
            px.cv.blend(x + dx, top + j as i32, c, 1.0);
        }
    }
}

/// A project's painted mark at the left of cell (x, y), `rows` tall.
pub fn mark(px: &mut Px, (x, y, rows): (u16, u16, u16), (body, light): (Rgb, Rgb), foot: i32, a: f32) {
    let k = px.k;
    let (x0, y0, y1) = (x as i32 * 2 * k, y as i32 * 4 * k, (y + rows) as i32 * 4 * k - 1);
    let wide = if k == 2 { 3 } else { 1 };
    for py in y0 + (k == 2) as i32..y1.min(foot) {
        for j in 0..wide {
            let c = if j == 0 || py == y0 + (k == 2) as i32 { light } else { mix(body, light, 0.35) };
            px.cv.blend(x0 + j, py, c, a);
        }
    }
}

/// A standing vial a cell wide in cell (x, y): how full the context is.
pub fn vial(px: &mut Px, (x, y): (u16, u16), fill: f32, sap: Rgb, foot: i32, a: f32) {
    let k = px.k;
    let (x0, y0) = (x as i32 * 2 * k, y as i32 * 4 * k);
    let tall = 4 * k - 2;
    let wide = 2 * k - (k == 2) as i32;
    let lv = (fill.clamp(0.0, 1.0) * tall as f32).round().max(1.0) as i32;
    for j in 0..tall {
        let py = y0 + j + (k == 2) as i32;
        if py >= foot {
            break;
        }
        let full = tall - j <= lv;
        for dx in 0..wide {
            let c = match (full, tall - j == lv) {
                (true, true) => mix(sap, LINE, 0.25),
                (true, _) => mix(sap, SHADE, if dx == wide - 1 { 0.45 } else { 0.22 }),
                _ => mix(WOOD, GLASS, if dx == 0 { 0.65 } else { 0.28 }),
            };
            px.cv.blend(x0 + dx, py, c, a);
        }
    }
}

/// A vial on its side, `w` cells from (x, y): the card's, with a cork at the right end.
pub fn lying_vial(px: &mut Px, (x, y, w): (u16, u16, u16), fill: f32, sap: Rgb) {
    let k = px.k;
    let (x0, x1) = (x as i32 * 2 * k, (x + w) as i32 * 2 * k);
    let (y0, y1) = (y as i32 * 4 * k + k / 2, (y + 1) as i32 * 4 * k - k);
    let at = x0 + k + (fill.clamp(0.0, 1.0) * (x1 - x0 - 2 * k) as f32).round() as i32;
    for py in y0..y1 {
        for qx in x0..x1 {
            let edge = py == y0 || py == y1 - 1;
            let round = (qx == x0 || qx == x1 - 1) && edge;
            if round {
                continue;
            }
            let c = if edge || qx == x0 || qx == x1 - 1 {
                mix(GLASS, WOOD, if py == y0 { 0.1 } else { 0.45 })
            } else if qx < at {
                let u = (py - y0) as f32 / (y1 - y0) as f32;
                let c = mix(mix(sap, LINE, 0.22), mix(sap, SHADE, 0.4), u);
                if qx == at - 1 { mix(c, LINE, 0.35) } else { c }
            } else {
                mix(WOOD, SHADE, 0.45)
            };
            px.cv.blend(qx, py, c, 1.0);
        }
    }
}
