//! What the islands are painted with: a layer with see-through parts (an island drawn once and
//! pasted every frame), and a brush that works on it as on the frame itself. Art is in `u`, about
//! one HD px; the scale says how many px one is here.

use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, hex as hx, mix};
use crate::ui::hd::px::{Light, Paint};
use crate::ui::hd::world;

/// A picture with see-through parts.
#[derive(Default)]
pub struct Layer {
    pub w: i32,
    pub h: i32,
    pub px: Vec<[f32; 4]>,
    /// each row's painted part
    span: Vec<(i32, i32)>,
}

impl Layer {
    pub fn new(w: i32, h: i32) -> Layer {
        Layer { w, h, px: vec![[0.0; 4]; (w.max(0) * h.max(0)) as usize], span: vec![] }
    }
    /// Each px the mean of `n` x `n` of it, the outline kept crisp.
    pub fn small(&self, n: i32) -> Layer {
        let (w, h) = (self.w / n, self.h / n);
        let mut out = Layer::new(w, h);
        for (i, d) in (0..w * h).zip(&mut out.px) {
            let mut sum = [0.0f32; 4];
            for j in 0..n * n {
                let p = self.px[((i / w * n + j / n) * self.w + i % w * n + j % n) as usize];
                (0..3).for_each(|c| sum[c] += p[c] * p[3]);
                sum[3] += p[3];
            }
            if sum[3] > 0.0 {
                let a = sum[3] / (n * n) as f32;
                *d = [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3], ((a - 0.25) / 0.35).clamp(0.0, 1.0)];
            }
        }
        out
    }
    /// Once painted: note where each row has anything.
    pub fn seal(mut self) -> Layer {
        self.span = (0..self.h)
            .map(|y| {
                let r = &self.px[(y * self.w) as usize..((y + 1) * self.w) as usize];
                let a = r.iter().position(|p| p[3] > 0.0);
                a.map_or((0, 0), |a| (a as i32, r.iter().rposition(|p| p[3] > 0.0).unwrap_or(0) as i32 + 1))
            })
            .collect();
        self
    }
    /// Paste it with its point (`ax`, `ay`) at (`x`, `y`), `z` times its size, at strength `a`.
    pub fn paste(&self, cv: &mut Canvas, (ax, ay): (f32, f32), (x, y): (f32, f32), z: f32, a: f32) {
        if a <= 0.004 {
            return;
        }
        if (z - 1.0).abs() < 0.004 {
            let (dx, dy) = ((x - ax).round() as i32, (y - ay).round() as i32);
            for (j, &(s0, s1)) in self.span.iter().enumerate() {
                let yy = j as i32 + dy;
                if yy < 0 || yy >= cv.h {
                    continue;
                }
                for i in s0.max(-dx)..s1.min(cv.w - dx) {
                    let p = self.px[j * self.w as usize + i as usize];
                    over(&mut cv.px[(yy * cv.w + i + dx) as usize], p, a);
                }
            }
            return;
        }
        let (x0, y0) = (x - ax * z, y - ay * z);
        let (x1, y1) = (x0 + self.w as f32 * z, y0 + self.h as f32 * z);
        for yy in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(cv.h) {
            let j = ((yy as f32 + 0.5 - y0) / z).floor() as i32;
            let Some(&(s0, s1)) = self.span.get(j as usize) else { continue };
            for xx in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(cv.w) {
                let i = ((xx as f32 + 0.5 - x0) / z).floor() as i32;
                if i >= s0 && i < s1 {
                    over(&mut cv.px[(yy * cv.w + xx) as usize], self.px[(j * self.w + i) as usize], a);
                }
            }
        }
    }
}

#[inline]
fn over(d: &mut Rgb, p: [f32; 4], a: f32) {
    let a = p[3] * a;
    if a >= 0.996 {
        *d = [p[0], p[1], p[2]];
    } else if a > 0.0 {
        for c in 0..3 {
            d[c] += (p[c] - d[c]) * a;
        }
    }
}

impl Paint for Layer {
    fn w(&self) -> i32 {
        self.w
    }
    fn h(&self) -> i32 {
        self.h
    }
    #[inline]
    fn put(&mut self, x: i32, y: i32, c: Rgb) {
        self.px[(y * self.w + x) as usize] = [c[0], c[1], c[2], 1.0];
    }
    #[inline]
    fn read(&self, x: i32, y: i32) -> Rgb {
        let p = self.px[(y * self.w + x) as usize];
        [p[0], p[1], p[2]]
    }
}

/// Something a [`Brush`] works on.
pub trait Ink: Paint {
    /// lay `c` over (x, y), in bounds, at strength `a`
    fn lay(&mut self, x: i32, y: i32, c: Rgb, a: f32);
}
impl Ink for Canvas {
    #[inline]
    fn lay(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        self.blend(x, y, c, a);
    }
}
impl Ink for Layer {
    #[inline]
    fn lay(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        let d = &mut self.px[(y * self.w + x) as usize];
        let o = a + d[3] * (1.0 - a);
        if o > 0.0 {
            for i in 0..3 {
                d[i] = (c[i] * a + d[i] * d[3] * (1.0 - a)) / o;
            }
            d[3] = o;
        }
    }
}

/// Painting round a point, in `u`.
pub struct Brush<'a, T: Ink> {
    pub cv: &'a mut T,
    pub l: &'a Light,
    /// px in a `u`
    pub s: f32,
    /// where (0, 0) is (px)
    pub ox: f32,
    pub oy: f32,
    /// the clock
    pub t: f64,
    /// the project's colours (body, light)
    pub hue: (Rgb, Rgb),
    /// how far off: the sky's haze over every colour
    pub far: f32,
    /// the strength of everything (fading in and out)
    pub a: f32,
    /// how many lights are on in the windows at night (0..1)
    pub lit: f32,
}

/// A cheap, steady 0..1 for whole numbers.
pub fn h2(a: i32, b: i32) -> f32 {
    let mut x = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    x = (x ^ (x >> 15)).wrapping_mul(0xC2B2_AE3D);
    x = (x ^ (x >> 13)).wrapping_mul(0x27D4_EB2F);
    ((x ^ (x >> 16)) & 0xffff) as f32 / 65536.0
}

/// `c` as the light `l` has it, facing it by `d`.
pub fn sunlit(l: &Light, c: Rgb, d: f32) -> Rgb {
    ember(l.sh(c, d), l.m.heat)
}

/// A colour in the hot light of strain (`heat`: 0 to 3). In it half of an island would be amber,
/// and amber is for waiting: from orange to yellow it is ember red instead.
pub fn ember([r, g, b]: Rgb, heat: f32) -> Rgb {
    let top = r.min(255.0);
    if heat <= 1.5 || g >= top || g < b {
        return [r, g, b];
    }
    let up = |v: f32, from: f32, to: f32| ((v - from) / (to - from)).clamp(0.0, 1.0);
    // (what is pale or dark anyway stays as it is)
    let k = up(heat, 1.5, 2.0) * up((top - b) / top, 0.40, 0.55) * up(top, 89.0, 127.0);
    [r, g + (g.min(b + 0.37 * (top - b)) - g) * k, b]
}

impl<T: Ink> Brush<'_, T> {
    /// The colour `c` as it is out here.
    fn air(&self, c: Rgb) -> Rgb {
        if self.far > 0.0 { mix(c, self.l.m.haze, self.far) } else { c }
    }
    /// (x0, y0)..(x1, y1) in a finished colour, at strength `a`; never thinner than a px.
    pub fn raw(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, a: f32) {
        let (s, ox, oy) = (self.s, self.ox, self.oy);
        let (ax, ay) = ((ox + x0 * s).round() as i32, (oy + y0 * s).round() as i32);
        let (bx, by) = (((ox + x1 * s).round() as i32).max(ax + 1), ((oy + y1 * s).round() as i32).max(ay + 1));
        let (c, a) = (self.air(c), a * self.a);
        for y in ay.max(0)..by.min(self.cv.h()) {
            for x in ax.max(0)..bx.min(self.cv.w()) {
                if a >= 1.0 { self.cv.put(x, y, c) } else { self.cv.lay(x, y, c, a) }
            }
        }
    }
    /// a lit box: `d` how much it faces the light
    pub fn b(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: u32, d: f32) {
        self.bc(x0, y0, x1, y1, hx(c), d);
    }
    pub fn bc(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, d: f32) {
        // (by day short of the glare: white walls keep their colour)
        let c = sunlit(self.l, c, d * (0.80 + 0.20 * self.l.m.night));
        self.raw(x0, y0, x1, y1, c, 1.0);
    }
    /// (a finer detail: only where a `u` is enough of a px)
    pub fn fine(&self) -> bool {
        self.s >= 0.6
    }
    pub fn night(&self) -> f32 {
        self.l.m.night
    }
    /// a disc, squashed by `q`
    pub fn disc(&mut self, x: f32, y: f32, r: f32, q: f32, c: Rgb, a: f32) {
        let (s, ox, oy) = (self.s, self.ox + x * self.s, self.oy + y * self.s);
        let (rx, ry) = ((r * s).max(0.6), (r * q * s).max(0.6));
        let (c, a) = (self.air(c), a * self.a);
        for yy in ((oy - ry).floor() as i32).max(0)..=((oy + ry).ceil() as i32).min(self.cv.h() - 1) {
            let v = (yy as f32 + 0.5 - oy) / ry;
            if v.abs() > 1.0 {
                continue;
            }
            let hw = rx * (1.0 - v * v).sqrt();
            for xx in ((ox - hw).round() as i32).max(0)..((ox + hw).round() as i32).min(self.cv.w()) {
                if a >= 1.0 { self.cv.put(xx, yy, c) } else { self.cv.lay(xx, yy, c, a) }
            }
        }
    }
    /// soft light round a point
    pub fn glow(&mut self, x: f32, y: f32, r: f32, c: Rgb, a: f32) {
        let (ox, oy, r) = (self.ox + x * self.s, self.oy + y * self.s, r * self.s);
        let a = a * self.a;
        for yy in ((oy - r) as i32).max(0)..=((oy + r) as i32).min(self.cv.h() - 1) {
            for xx in ((ox - r) as i32).max(0)..=((ox + r) as i32).min(self.cv.w() - 1) {
                let d2 = ((xx as f32 + 0.5 - ox).powi(2) + (yy as f32 + 0.5 - oy).powi(2)) / (r * r);
                if d2 < 1.0 {
                    self.cv.lay(xx, yy, c, a * (1.0 - d2) * (1.0 - d2));
                }
            }
        }
    }
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: Rgb, k: f32) {
        // (a dot a px, none twice where it shows through)
        let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) * self.s).ceil().max(1.0) as i32;
        for j in 0..=n {
            let u = j as f32 / n as f32;
            let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
            self.raw(x - w / 2.0, y - w / 2.0, x + w / 2.0, y + w / 2.0, c, k);
        }
    }
    /// a rope that sags by `sag` in the middle
    pub fn rope(&mut self, a: (f32, f32), b: (f32, f32), sag: f32, w: f32, c: Rgb, k: f32) {
        let n = ((b.0 - a.0).abs() * self.s).ceil().clamp(1.0, 600.0) as i32;
        let mut last = a;
        for j in 1..=n {
            let u = j as f32 / n as f32;
            let q = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u + sag * 4.0 * u * (1.0 - u));
            self.raw(last.0, last.1.min(q.1), q.0, last.1.max(q.1) + w, c, k);
            last = q;
        }
    }
    pub fn window(&mut self, x: f32, y: f32, w: f32, h: f32) {
        // (lit at night, a pale light: amber is for waiting)
        let on = self.night() * self.lit;
        let c = mix(sunlit(self.l, hx(0x4a6a8a), 0.8), hx(0xf4f2cc), 0.12 * self.lit + 0.88 * on);
        let frame = sunlit(self.l, hx(0x5a4030), 0.5);
        if self.fine() {
            self.raw(x - 1.0, y - 1.0, x + w + 1.0, y + h + 1.0, frame, 1.0);
        }
        self.raw(x, y, x + w, y + h, c, 1.0);
        if self.s >= 1.0 && w >= 4.0 {
            self.raw(x + w / 2.0 - 0.5, y, x + w / 2.0 + 0.5, y + h, frame, 1.0);
        }
        if on > 0.5 {
            self.glow(x + w / 2.0, y + h / 2.0, 9.0, hx(0xf0eec0), 0.30 * on);
        }
    }
    /// a pitched roof in the project's colour, from eave to eave at `y`
    pub fn roof(&mut self, x0: f32, x1: f32, y: f32, h: f32) {
        let st = (1.0 / self.s).max(1.0);
        let mut j = 0.0;
        let m = (x0 + x1) / 2.0 + 1.0;
        while j < h {
            let f = j / h;
            let (a, b) = (x0 + (x1 - x0) * 0.5 * f * 0.86, x1 - (x1 - x0) * 0.5 * f * 0.86);
            let c = if (j as i32) % 3 == 2 { mix(self.hue.0, [0.0; 3], 0.18) } else { mix(self.hue.0, self.hue.1, 0.35) };
            let (l, r) = (sunlit(self.l, c, 1.0), sunlit(self.l, c, 0.5));
            self.raw(a, y - j - st, m, y - j, l, 1.0);
            self.raw(m, y - j - st, b, y - j, r, 1.0);
            j += st;
        }
        if self.fine() {
            // the ridge and the eave
            let c = sunlit(self.l, mix(self.hue.1, [255.0; 3], 0.3), 1.0);
            self.raw(x0 + (x1 - x0) * 0.43, y - h - 1.0, x1 - (x1 - x0) * 0.43, y - h, c, 1.0);
            let c = sunlit(self.l, mix(self.hue.0, [0.0; 3], 0.4), 0.6);
            self.raw(x0, y, x1, y + 1.0, c, 1.0);
        }
    }
    /// a ball of leaves, (x, y) its middle
    pub fn leaves(&mut self, balls: &[(f32, f32, f32)], greens: [u32; 4]) {
        let g = greens.map(hx);
        let (s, ox, oy) = (self.s, self.ox, self.oy);
        let q: Vec<(f32, f32, f32, u8)> = balls.iter().map(|b| (ox + b.0 * s, oy + b.1 * s, (b.2 * s).max(1.0), 1)).collect();
        let f = |i: usize, w: f32| {
            q.iter()
                .map(|b| [b.0 + b.2 * w, b.1 + b.2 * w][i])
                .fold(if w < 0.0 { f32::MAX } else { f32::MIN }, |a, b| if w < 0.0 { a.min(b) } else { a.max(b) })
        };
        let bx = (f(0, -1.0), f(1, -1.0), f(0, 1.0), f(1, 1.0));
        for (i, b) in q.iter().enumerate() {
            world::foliage_ball(self.cv, self.l, i, *b, bx, &|h, _| g[((h * 4.0) as usize).min(3)], false, self.far, None);
        }
    }
}
