//! The Cloud Pine's shape and light, shared by the standard garden (`tree.rs`) and the HD Sky
//! Garden (`hd/world.rs`): a windswept pine on a twisting trunk, six flat cloud pads in tiers
//! and one long sweeping bough low on the left that carries the swing.
//!
//! The shape is authored in tree units (the tree is about 100 units tall, x grows right, y up is
//! negative, the trunk's foot at 0, 0). Each renderer maps the units to its own pixels and asks
//! for the pads' cells at its own detail: the standard garden in art blocks (`half`), HD at 1 px.
//!
//! The pads are lit as volumes (the sun is up and to the left): a bumpy top of needle tufts that
//! catches the sun on its upper-left tips, a body of short needle strokes in five tones, a
//! flatter underside in shade with a bounce rim from the ground, the shadows the higher pads
//! cast down and to the right onto the lower ones (and onto the trunk and boughs), and a touch of
//! sky haze on the high, far pads. All of it is worked out once per geometry; a renderer turns
//! the cells into colours for the mood.
//!
//! Ported from the concept's `docs/concepts/tree-wizard/src/tree.py` (`crown_pads`,
//! `pad_span`, `shadowed`, `wood_shadow`, `swing`).
use super::canvas::Canvas;
use super::color::Rgb;

/// The trunk's centre line, foot first: (x, y, width) in units.
pub const TRUNK: [(f32, f32, f32); 7] =
    [(0.0, 0.0, 17.0), (4.0, -12.0, 13.0), (0.0, -26.0, 11.0), (-7.0, -40.0, 9.0), (-6.0, -56.0, 7.0), (-1.0, -72.0, 5.0), (-3.0, -86.0, 3.5)];
/// A limb: its points, its widths at the trunk and the tip (units).
pub type Limb = (&'static [(f32, f32)], f32, f32);
/// The limbs: 0 the long sweeping bough (the swing hangs from it), then the tiers' boughs.
pub const LIMBS: [Limb; 5] = [
    (&[(-6.0, -36.0), (-22.0, -38.0), (-40.0, -40.0), (-58.0, -43.0), (-72.0, -48.0), (-84.0, -51.0)], 5.6, 2.2),
    (&[(-6.0, -58.0), (-22.0, -64.0), (-40.0, -69.0)], 4.0, 2.0),
    (&[(-2.0, -62.0), (12.0, -64.0), (28.0, -68.0)], 3.8, 2.0),
    (&[(-3.0, -46.0), (8.0, -50.0)], 3.2, 2.0),
    (&[(-4.0, -74.0), (-30.0, -82.0), (-56.0, -86.0)], 2.8, 1.4),
];
/// The cloud pads: (cx, cy, rx, ry) in units. 0 the small high one on the left, 1 the head,
/// 2 the left tier, 3 the right tier, 4 the low far-left pad over the bough's tip, 5 the low
/// pad by the trunk.
pub const PADS: [(f32, f32, f32, f32); 6] = [
    (-58.0, -88.0, 13.0, 5.5),
    (-4.0, -91.0, 29.0, 9.5),
    (-38.0, -73.0, 26.0, 8.5),
    (22.0, -71.0, 22.0, 8.0),
    (-72.0, -57.0, 22.0, 7.5),
    (6.0, -53.0, 17.0, 6.5),
];
/// The swing: the limb it hangs from and the two ropes' x (units); the seat's height (units
/// above the ground, negative up).
pub const SWING: (usize, f32, f32) = (0, -30.0, -41.0);
pub const SEAT: f32 = -8.0;
/// The sap gauge's window: centre x, bottom y, top y, width (units).
pub const GAUGE: (f32, f32, f32, f32) = (1.5, -13.0, -31.0, 5.6);

/// The concept's hash (so the needle texture matches the mockups).
#[inline]
pub fn hs(x: f32, y: f32) -> f32 {
    let v = ((x as f64) * 12.9898 + (y as f64) * 78.233).sin() * 43758.5453;
    (v - v.floor()) as f32
}

/// The light's direction (up and to the left, a little toward the viewer).
const L: (f32, f32, f32) = (-0.5, -0.72, 0.48);

/// A pad in a renderer's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    pub cx: f32,
    pub cy: f32,
    pub rx: f32,
    pub ry: f32,
}

/// (top, bottom) of pad `i` at column `x`, or None. Tops are bumpy needle tufts (`cell`: the
/// bumps' width in px); bottoms flatter, like a cloud pine's pads.
pub fn span(p: &Pad, i: usize, x: f32, bumpy: bool, cell: f32) -> Option<(f32, f32)> {
    let u = (x + 0.5 - p.cx) / p.rx;
    if u.abs() >= 1.0 {
        return None;
    }
    let body = (1.0 - u * u).sqrt();
    let bump = if bumpy { (0.16 * (u * 9.0 + i as f32 * 1.7).sin() + 0.12 * (hs((x / cell).floor(), i as f32) - 0.5)) * body } else { 0.0 };
    let top = p.cy - p.ry * body.powf(0.8) * (1.0 + bump);
    let bot = p.cy + p.ry * 0.62 * body.powf(0.6);
    Some((top, bot))
}

/// Is (x, y) inside a pad (skipping `skip`, and counting only pads higher than `above_of`)?
pub fn in_pad(pads: &[Pad], x: f32, y: f32, skip: Option<usize>, above_of: Option<f32>) -> bool {
    pads.iter()
        .enumerate()
        .any(|(i, p)| Some(i) != skip && above_of.is_none_or(|a| p.cy < a) && span(p, i, x, false, 1.0).is_some_and(|(t, b)| t <= y + 0.5 && y + 0.5 <= b))
}

/// How far up toward the sun (up and to the left) the nearest pad above (x, y) lies, or 0 when
/// it sees the sun. `reach`: how far to look; `step`: the detail (px a step).
pub fn shadowed(pads: &[Pad], x: f32, y: f32, skip: Option<usize>, above_of: Option<f32>, reach: i32, step: i32) -> i32 {
    let mut dd = step.max(2);
    while dd < reach {
        if in_pad(pads, x - 0.55 * dd as f32, y - dd as f32, skip, above_of) {
            return dd;
        }
        dd += step.max(1);
    }
    0
}

/// What a crown cell is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Body,
    /// a needle tuft poking up from a pad's top
    TopTuft,
    /// a tuft hanging under a pad
    BotTuft,
}

/// One cell of the crown, as worked out from the geometry (the mood colours it).
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub x: i32,
    pub y: i32,
    pub pad: u8,
    pub part: Part,
    /// the tone on the 5-step ramp (0 dark .. 4 light), before rounding
    pub tone: f32,
    /// down the pad (-1 top .. 1 bottom)
    pub v: f32,
    /// a sunlit needle tip (top edge, upper left, not in a shadow)
    pub tip: bool,
    /// the underside's rim (the bounce light from the ground)
    pub bounce: bool,
    /// the top edge on the right (the moon's rim at night)
    pub rim: bool,
    /// sky haze (the high, far pads)
    pub haze: f32,
}

/// The crown's cells for `pads` (in a renderer's grid px; `unit` grid px per tree unit).
/// `half`: the standard garden's art blocks (one cell a block, the needle texture coarser);
/// otherwise HD's 1-px detail with `step` px needle strokes. Later cells overwrite earlier ones
/// (lower pads stand in front); the cells come back in paint order.
pub fn cells(pads: &[Pad], unit: f32, half: bool) -> Vec<Cell> {
    let step: i32 = if half { 1 } else { 2 };
    let mut order: Vec<usize> = (0..pads.len()).collect();
    order.sort_by(|a, b| pads[*a].cy.total_cmp(&pads[*b].cy));
    let n = pads.len();
    let bump_cell = (2.0 * unit).round().max(1.0);
    let reach = (14.0 * unit) as i32;
    let mut out = vec![];
    for (rank, &i) in order.iter().enumerate() {
        let p = pads[i];
        let haze = 0.12 * (1.0 - rank as f32 / (n.max(2) - 1) as f32);
        for xi in (p.cx - p.rx) as i32..=(p.cx + p.rx) as i32 {
            let x = xi as f32;
            let Some((top, bot)) = span(&p, i, x, true, bump_cell) else { continue };
            let u = (x + 0.5 - p.cx) / p.rx;
            for yi in top.floor() as i32..=bot.ceil() as i32 {
                let y = yi as f32;
                let v = (y + 0.5 - (top + bot) / 2.0) / ((bot - top) / 2.0).max(0.5);
                let (nx, ny) = (u * 0.85, v * 0.9);
                let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
                let diff = (nx * L.0 + ny * L.1 + nz * L.2).max(0.0);
                // needle texture: short horizontal strokes of slightly different tone
                let stroke = hs(xi.div_euclid(3 * step) as f32 + yi.div_euclid(step) as f32 * 7.0, i as f32);
                let mut tone = 0.6 + diff * 4.0 + (stroke - 0.5) * if half { 0.6 } else { 1.0 };
                if v > 0.35 {
                    tone -= 1.2 + (v - 0.35) * 2.0; // the underside falls into shade
                }
                let sh = shadowed(pads, x, y, Some(i), Some(p.cy), reach, 1);
                if sh > 0 {
                    tone -= if (sh as f32) < 6.0 * unit { 1.4 } else { 0.9 }; // cast shadow from the pads above
                }
                let edge_top = y <= top + if half { 0.5 } else { step as f32 };
                out.push(Cell {
                    x: xi,
                    y: yi,
                    pad: i as u8,
                    part: Part::Body,
                    tone,
                    v,
                    tip: edge_top && u < 0.45 && diff > 0.35 && sh == 0,
                    bounce: v > 0.82,
                    rim: y <= top + 0.5 * step as f32 && u > 0.1,
                    haze,
                });
            }
            // needle tufts poking up from the top edge, and hanging under the bottom
            let tufts = if half { 1 } else { step };
            if hs(xi.div_euclid(step) as f32, i as f32 * 3.0) < 0.4 {
                for j in 1..=tufts {
                    let tx = if half { xi } else { (x - j as f32 * 0.5).floor() as i32 };
                    let c = Cell {
                        x: tx,
                        y: (top - j as f32).floor() as i32,
                        pad: i as u8,
                        part: Part::TopTuft,
                        tone: 3.0,
                        v: -1.0,
                        tip: u < 0.3,
                        bounce: false,
                        rim: u > 0.1,
                        haze,
                    };
                    out.push(c);
                }
            }
            if hs(xi.div_euclid(step) as f32, i as f32 * 5.0) < 0.3 {
                for j in 1..=tufts {
                    out.push(Cell {
                        x: xi,
                        y: (bot + j as f32).floor() as i32,
                        pad: i as u8,
                        part: Part::BotTuft,
                        tone: 0.0,
                        v: 1.0,
                        tip: false,
                        bounce: false,
                        rim: false,
                        haze,
                    });
                }
            }
        }
    }
    out
}

/// The pads' ramps, dark to light: the pine, and charred.
pub const PINE: [Rgb; 5] =
    [super::color::hex(0x0F2A2A), super::color::hex(0x1A4438), super::color::hex(0x2A6448), super::color::hex(0x468656), super::color::hex(0x86BC78)];
pub const DRY: [Rgb; 5] =
    [super::color::hex(0x2E2614), super::color::hex(0x4A4020), super::color::hex(0x6E6430), super::color::hex(0x988A44), super::color::hex(0xC8B868)];
pub const CHAR: [Rgb; 5] =
    [super::color::hex(0x0E0A0A), super::color::hex(0x1A1312), super::color::hex(0x2A201D), super::color::hex(0x3C2D28), super::color::hex(0x524038)];
/// Low disk: the needles rust at their lit tips (a dry pine), the shade stays green.
pub const RUST: [Rgb; 5] =
    [super::color::hex(0x0F2A2A), super::color::hex(0x2A4232), super::color::hex(0x5A6440), super::color::hex(0x9A7A44), super::color::hex(0xD8A860)];
pub const ROPE: [Rgb; 3] = [super::color::hex(0x8A7052), super::color::hex(0xC8B080), super::color::hex(0xE8D8A8)];
pub const PLANK: [Rgb; 3] = [super::color::hex(0x4A3020), super::color::hex(0x8A5C36), super::color::hex(0xB88450)];

/// The swing's anchors on its bough, in a renderer's px: each rope's x and the bough's top and
/// bottom there; the seat's rest height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SwingGeo {
    pub ax: [f32; 2],
    pub top: [f32; 2],
    pub bot: [f32; 2],
    pub seat_y: f32,
}

impl SwingGeo {
    /// The pivot (between the knots) and the ropes' length.
    pub fn pivot(&self) -> (f32, f32, f32) {
        let ay = (self.bot[0] + self.bot[1]) / 2.0;
        ((self.ax[0] + self.ax[1]) / 2.0, ay, self.seat_y - ay)
    }
    /// The seat's centre at angle `theta` (radians, a pendulum about the knots).
    pub fn seat(&self, theta: f32) -> (f32, f32) {
        let (cx, ay, ln) = self.pivot();
        (cx + ln * theta.sin(), ay + ln * theta.cos())
    }
}

/// The swing: each rope wraps the bough (2× standard, 3× HD: `k` 1 or 2) and ends in a knot
/// nub; the ropes run parallel to a plank with a lit top, a dark underside and knotted rope
/// ends, the seat at angle `theta`. `rope` / `plank` are already lit for the mood. Returns the
/// seat's centre. `wraps`: draw the wraps and knots (they don't move; a cached layer may hold
/// them and draw only what swings).
pub fn swing(cv: &mut Canvas, sg: &SwingGeo, k: i32, theta: f32, rope: [Rgb; 3], plank: [Rgb; 3], wraps: bool) -> (f32, f32) {
    let kf = k as f32;
    // (rounded: the seat's turning points land on whole pixels, see `elder::swing_theta`)
    let p = |cv: &mut Canvas, x: f32, y: f32, c: Rgb| cv.set(super::canvas::jsround(x), super::canvas::jsround(y), c);
    let (scx, scy) = sg.seat(theta);
    let half = (sg.ax[1] - sg.ax[0]) / 2.0;
    let ends = [(scx - half, scy), (scx + half, scy)];
    for (r, &(ex, ey)) in ends.iter().enumerate() {
        let (ax, t_, b_) = (sg.ax[r], sg.top[r], sg.bot[r]);
        if wraps {
            // each turn a slanted band across the bough, lit where it crosses the top
            let turns = if k == 1 { 2 } else { 3 };
            let hgt = b_ - t_;
            let (lead, n) = if k == 1 { (0.0, hgt.ceil() as i32) } else { (1.0, hgt.ceil() as i32 + 2) };
            for j in 0..turns {
                let off = (j * 2 - (turns - 1)) as f32;
                for q in 0..n {
                    let yy = t_ - lead + q as f32;
                    let xx = ax + off * 0.9 + (q as f32 / (n as f32).max(1.0) - 0.5) * 1.6 * kf;
                    p(cv, xx, yy, if q < k { rope[2] } else { rope[1] });
                }
            }
            let nub: &[(i32, i32)] = if k == 1 { &[(0, 1), (-1, 1), (0, 2)] } else { &[(0, 1), (-1, 1), (1, 1), (0, 2), (-1, 2), (0, 3), (1, 4)] };
            for &(dx, dy) in nub {
                p(cv, ax + dx as f32, b_ + dy as f32, if dy < 3 { rope[1] } else { rope[0] });
            }
        }
        let n = (ey - b_).abs().max((ex - ax).abs()) as i32 + 1;
        for q in (2 * k)..n {
            let f = q as f32 / n as f32;
            let (x, y) = (ax + (ex - ax) * f, b_ + (ey - b_) * f);
            p(cv, x, y, rope[1]);
            if k > 1 {
                p(cv, x + 1.0, y, rope[0]);
                if q % 6 == 0 {
                    p(cv, x, y, rope[2]);
                }
            }
        }
    }
    let w = (2.0 * half + 5.0 * kf).round() as i32;
    for i in 0..w {
        let x = scx - w as f32 / 2.0 + i as f32;
        p(cv, x, scy, plank[2]);
        for j in 1..=k {
            p(cv, x, scy + j as f32, plank[1]);
        }
        p(cv, x, scy + kf + 1.0, plank[0]);
    }
    for &(ex, ey) in &ends {
        p(cv, ex, ey + kf + 2.0, rope[1]);
        if k > 1 {
            p(cv, ex - 1.0, ey + kf + 3.0, rope[0]);
            p(cv, ex, ey + kf + 3.0, rope[1]);
        }
    }
    (scx, scy)
}

/// Just the swing's plank (drawn again in front of a rider).
pub fn plank(cv: &mut Canvas, sg: &SwingGeo, k: i32, theta: f32, plank: [Rgb; 3]) {
    let kf = k as f32;
    let (scx, scy) = sg.seat(theta);
    let half = (sg.ax[1] - sg.ax[0]) / 2.0;
    let w = (2.0 * half + 5.0 * kf).round() as i32;
    let r = super::canvas::jsround;
    for i in 0..w {
        let x = r(scx - w as f32 / 2.0 + i as f32);
        cv.set(x, r(scy), plank[2]);
        for j in 1..=k {
            cv.set(x, r(scy + j as f32), plank[1]);
        }
        cv.set(x, r(scy + kf + 1.0), plank[0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pads stand where they are authored, the higher ones shade the lower ones, and some
    /// needle tips catch the sun.
    #[test]
    fn the_pads_are_lit_as_volumes() {
        let u = 0.5;
        let pads: Vec<Pad> = PADS.iter().map(|&(x, y, rx, ry)| Pad { cx: 100.0 + x * u, cy: 60.0 + y * u, rx: rx * u, ry: ry * u }).collect();
        let c = cells(&pads, u, true);
        assert!(c.iter().any(|c| c.tip), "sunlit tips");
        assert!(c.iter().any(|c| c.tone < 0.0 && c.part == Part::Body), "cast shadows and shaded undersides");
        assert!(c.iter().any(|c| c.bounce), "a bounce rim");
        // the low pad by the trunk (5) sits partly in the head's shadow: it's darker on average
        let mean = |p: u8| {
            let v: Vec<f32> = c.iter().filter(|c| c.pad == p && c.part == Part::Body).map(|c| c.tone).collect();
            v.iter().sum::<f32>() / v.len().max(1) as f32
        };
        assert!(mean(5) < mean(1), "the low pad is shaded by the head");
    }

    #[test]
    fn the_swing_hangs_level_at_rest() {
        let sg = SwingGeo { ax: [40.0, 50.0], top: [20.0, 20.0], bot: [23.0, 23.0], seat_y: 50.0 };
        let (x, y) = sg.seat(0.0);
        assert_eq!((x, y), (45.0, 50.0));
        let (x2, _) = sg.seat(0.2);
        assert!(x2 > x);
    }
}
