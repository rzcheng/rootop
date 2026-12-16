//! The den's brush: shapes in standard px (2×4 a cell) given as fractions, painted at the
//! picture's own density, so HD gets a finer edge of the same drawing and not a doubled one.

use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, hex, mix};

/// Nothing painted here yet (a layer's own colour for "see through").
pub const NONE: Rgb = [-1.0; 3];
pub const WHITE: Rgb = [255.0; 3];
/// What shade turns into: never black, never grey.
pub const DEEP: Rgb = hex(0x120e22);

/// Colour `c` times the light `l`.
pub fn times(c: Rgb, l: Rgb) -> Rgb {
    [(c[0] * l[0]).min(255.0), (c[1] * l[1]).min(255.0), (c[2] * l[2]).min(255.0)]
}

pub fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// 0..1 of two whole numbers, always the same.
pub fn rnd(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h % 100_000) as f32 / 100_000.0
}

/// The 4×4 weave a tone changes to the next in (-0.5..0.5).
pub fn weave(x: i32, y: i32) -> f32 {
    const B: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];
    B[((y & 3) * 4 + (x & 3)) as usize] / 16.0 - 0.47
}

/// Six tones of a colour, from its shade (towards blue violet) to its light.
pub fn tones(c: Rgb) -> [Rgb; 6] {
    let d = |k: f32| [c[0] * k, c[1] * k, c[2] * k];
    [
        mix(d(0.36), DEEP, 0.35),
        mix(d(0.58), hex(0x2c2450), 0.22),
        mix(d(0.82), hex(0x40406e), 0.08),
        c,
        mix(c, hex(0xfff4dc), 0.28),
        mix(c, hex(0xfffcf0), 0.62),
    ]
}

/// The tone for a brightness `v` (0..1), with a soft woven edge between two.
pub fn pick(t: &[Rgb; 6], v: f32, x: i32, y: i32, soft: f32) -> Rgb {
    t[((v * 6.0 + weave(x, y) * soft).floor() as i32).clamp(0, 5) as usize]
}

pub struct Pt<'a> {
    pub cv: &'a mut Canvas,
    /// 1 standard, 2 HD
    pub k: i32,
}

impl Pt<'_> {
    /// Paint what `f` says over a box: `f(x, y, px, py)`, the middle of a px in standard px, and
    /// which px it is.
    pub fn fill(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), mut f: impl FnMut(f32, f32, i32, i32) -> Option<Rgb>) {
        let k = self.k as f32;
        let (w, h) = (self.cv.w, self.cv.h);
        for y in ((y0 * k).floor() as i32).max(0)..((y1 * k).ceil() as i32).min(h) {
            for x in ((x0 * k).floor() as i32).max(0)..((x1 * k).ceil() as i32).min(w) {
                if let Some(c) = f((x as f32 + 0.5) / k, (y as f32 + 0.5) / k, x, y) {
                    self.cv.px[(y * w + x) as usize] = c;
                }
            }
        }
    }
    /// Like `fill`, with a share of it: `f` gives the colour and how much.
    pub fn tint(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), mut f: impl FnMut(f32, f32, i32, i32) -> Option<(Rgb, f32)>) {
        let k = self.k as f32;
        let (w, h) = (self.cv.w, self.cv.h);
        for y in ((y0 * k).floor() as i32).max(0)..((y1 * k).ceil() as i32).min(h) {
            for x in ((x0 * k).floor() as i32).max(0)..((x1 * k).ceil() as i32).min(w) {
                if let Some((c, a)) = f((x as f32 + 0.5) / k, (y as f32 + 0.5) / k, x, y) {
                    self.cv.blend(x, y, c, a);
                }
            }
        }
    }
    pub fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb) {
        let k = self.k as f32;
        let r = |v: f32| (v * k).round() as i32;
        let (w, xa, xb) = (self.cv.w, r(x0).clamp(0, self.cv.w), r(x1).clamp(0, self.cv.w));
        if xa >= xb {
            return;
        }
        for y in r(y0).max(0)..r(y1).min(self.cv.h) {
            self.cv.px[(y * w + xa) as usize..(y * w + xb) as usize].fill(c);
        }
    }
    pub fn shade(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, a: f32) {
        self.tint((x0, y0, x1, y1), |x, y, _, _| (x >= x0 && x < x1 && y >= y0 && y < y1).then_some((c, a)));
    }
    /// A ball lit from the upper left: `v(nx, ny)` may add to its brightness.
    pub fn ball(&mut self, (cx, cy, rx, ry): (f32, f32, f32, f32), t: &[Rgb; 6], soft: f32) {
        self.fill((cx - rx, cy - ry, cx + rx, cy + ry), |x, y, px, py| {
            let (nx, ny) = ((x - cx) / rx, (y - cy) / ry);
            let d = nx * nx + ny * ny;
            (d <= 1.0).then(|| pick(t, lit(nx, ny), px, py, soft))
        });
    }
    pub fn ell(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb) {
        self.fill((cx - rx, cy - ry, cx + rx, cy + ry), |x, y, _, _| (((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0).then_some(c));
    }
    /// A round line from `a` to `b`, `r0` thick at one end and `r1` at the other.
    pub fn limb(&mut self, a: (f32, f32), b: (f32, f32), (r0, r1): (f32, f32), mut f: impl FnMut(f32, f32, i32, i32) -> Rgb) {
        let r = r0.max(r1);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = (dx * dx + dy * dy).max(1e-4);
        self.fill((a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r), |x, y, px, py| {
            let u = (((x - a.0) * dx + (y - a.1) * dy) / len2).clamp(0.0, 1.0);
            let (ex, ey) = (x - a.0 - dx * u, y - a.1 - dy * u);
            let w = r0 + (r1 - r0) * u;
            let across = (ex * -dy + ey * dx) / len2.sqrt();
            (ex.hypot(ey) <= w).then(|| f(u, across / w, px, py))
        });
    }
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), r: f32, c: Rgb) {
        self.limb(a, b, (r, r), |_, _, _, _| c);
    }
    /// Soft light, added in steps like the lamps of the Works.
    pub fn glow(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        self.tint((cx - r, cy - r, cx + r, cy + r), |x, y, px, py| {
            let d = 1.0 - (x - cx).hypot(y - cy) / r;
            let s = ((d * 5.0 + weave(px, py) * 0.8).floor() / 5.0).clamp(0.0, 1.0);
            (s > 0.0).then_some((c, a * s * s))
        });
    }
    /// The first px of a shape's dark rim: round everything painted on a layer (see [`NONE`]).
    pub fn rim(&mut self, ink: Rgb, much: f32) {
        let (w, h) = (self.cv.w, self.cv.h);
        let mut out = vec![];
        for y in 0..h {
            for x in 0..w {
                if self.cv.px[(y * w + x) as usize][0] >= 0.0 {
                    continue;
                }
                let near = [(1, 0), (0, 1), (-1, 0), (0, -1)].iter().find_map(|&(dx, dy)| {
                    let (a, b) = (x + dx, y + dy);
                    (a >= 0 && b >= 0 && a < w && b < h).then(|| self.cv.px[(b * w + a) as usize]).filter(|c| c[0] >= 0.0)
                });
                if let Some(c) = near {
                    out.push((y * w + x, mix(c, ink, much)));
                }
            }
        }
        for (i, c) in out {
            self.cv.px[i as usize] = c;
        }
    }
}

/// How bright a ball is at (nx, ny): the lamp hangs up on the left, a little light comes back from
/// the right under side.
pub fn lit(nx: f32, ny: f32) -> f32 {
    let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
    let key = (-0.42 * nx - 0.58 * ny + 0.70 * nz).max(0.0);
    let back = (0.75 * nx + 0.35 * ny - 0.55).max(0.0);
    (0.16 + 0.74 * key + 0.55 * back).clamp(0.0, 0.99)
}

/// An empty layer of `w` × `h` standard px.
pub fn layer(w: i32, h: i32, k: i32) -> Canvas {
    let mut cv = Canvas::new(w * k, h * k);
    cv.px.fill(NONE);
    cv
}

/// Lay layer `l` over `cv` with its corner at (x0, y0) canvas px, down to the row `below`.
pub fn lay(cv: &mut Canvas, l: &Canvas, x0: i32, y0: i32, below: i32) {
    for y in (-y0).max(0)..l.h.min(cv.h - y0).min(below - y0) {
        for x in (-x0).max(0)..l.w.min(cv.w - x0) {
            let c = l.px[(y * l.w + x) as usize];
            if c[0] >= 0.0 {
                cv.px[((y + y0) * cv.w + x + x0) as usize] = c;
            }
        }
    }
}
