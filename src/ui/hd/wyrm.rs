//! HD (beta) Seedwyrm: the five looks (round 6), ported from `wyrm5.py`.
//!
//! Mochi, Noodle, Acornling, Ginkgo Kite and Puffwisp, each in a full and a compact form, drawn the
//! way the sprouts are: a builder paints the look from simple volumes (ellipsoids, tapered tubes,
//! leaves) in the look's own frame (facing left, y down); each pixel keeps a material, a surface
//! normal and a tag; a shading pass lights it from the rig in `ramp4` steps (shadow, mid, light,
//! highlight) with a key-coloured rim; ONE `Spr::outline` goes round the whole silhouette; the face is
//! painted last with `Spr::over`, never outside the silhouette.
//!
//! Everything is a pure function of its inputs (time, look, pose): no randomness, no clocks.
//! Geometry runs in `f64`, like the Python original, so every pixel lands where it did there.
//!
//! API: [`wyrm`] draws one frame, [`anchor`] says where a look carries its seed or sheds its trail,
//! [`seed_drop`] + [`Fall`] + [`land_ring`] are the dropped seed, [`trail`] its motes, [`halo`] the
//! stepped night glow.
use super::px::{BLACK, BLUSH, FxMap, HONEY, INK, Light, Paint, Rgb, Spr, WHITE, hold, hx, mix};
use std::f64::consts::PI;

pub const N_LOOKS: usize = 5;
/// look indices: 0 mochi, 1 noodle, 2 acorn, 3 kite, 4 puff
pub const MOCHI: usize = 0;
pub const NOODLE: usize = 1;
pub const ACORN: usize = 2;
pub const KITE: usize = 3;
pub const PUFF: usize = 4;
pub const FIREFLY: Rgb = hx(0xD8F06A);

// ---------------------------------------------------------------- the wing beat
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Open,
    Blink,
    Down,
    Happy,
}
/// The ribbons', streamers' and plumes' waves step this often (s).
pub const HOLD: f64 = 1.0 / 24.0;
/// Gardens under this many px tall fly the compact form (a thin ledge); taller ones the full one.
pub const COMPACT_H: i32 = 96;

/// Its bouts of flight: (beats, seconds a beat, seconds of glide after them). No two in a row are
/// alike, so it never ticks like a clock; it works its wings about four fifths of the time.
const BOUTS: [(f64, f64, f64); 4] = [(4.0, 0.92, 1.0), (3.0, 1.0, 1.5), (5.0, 0.88, 0.9), (3.0, 0.96, 1.25)];
/// The downstroke's share of a beat: quick and strong; the recovery takes the rest.
const DOWN: f64 = 0.37;
/// Where in a beat a bout begins and ends: the wings level, on their way up.
const LEVEL: f64 = DOWN + (1.0 - DOWN) * 0.5;

/// Where it is in its stroke at `t` s: (the beat's phase, 0 at the top; how full the stroke is,
/// 0 in a glide to 1). It eases into a bout and out of it.
fn stroke(t: f64) -> (f64, f64) {
    let whole: f64 = BOUTS.iter().map(|b| b.0 * b.1 + b.2).sum();
    let mut c = t.rem_euclid(whole);
    for (n, p, glide) in BOUTS {
        if c < n * p {
            return ((LEVEL + c / p).fract(), smooth(0.0, 0.4, c) * (1.0 - smooth(n * p - 0.55, n * p, c)));
        }
        c -= n * p;
        if c < glide {
            return (LEVEL, 0.0);
        }
        c -= glide;
    }
    (LEVEL, 0.0)
}
/// How high the wings are at a phase: 1 at the top, -1 at the bottom.
fn flap(ph: f64) -> f64 {
    let ph = ph.rem_euclid(1.0);
    if ph < DOWN { (PI * ph / DOWN).cos() } else { -(PI * (ph - DOWN) / (1.0 - DOWN)).cos() }
}
/// A moment in the middle of a glide (the anchors are measured there).
const GLIDE: f64 = 4.0 * 0.92 + 0.5;
/// How far the body rides above its line (px): thrown up by the downstroke, it goes on rising a
/// little after it, then sinks as the wings recover; a glide loses a little height.
pub fn heave(t: f64) -> f64 {
    let (ph, k) = stroke(t);
    -2.0 * k * (2.0 * PI * (ph - 0.09)).cos() - 0.5 * (1.0 - k)
}

/// The moment of flight a look is drawn at.
#[derive(Clone, Copy, Debug, Default)]
pub struct Air {
    /// seconds into its flight
    pub t: f64,
    /// nose down (+) or up, as a slope: the body lines up with its path
    pub pitch: f64,
    /// banked into a turn (degrees): the near wing dips, the far one rises
    pub roll: f64,
}
/// A wing at one moment, degrees: how high its arm and its hand are, how far each is swept
/// back; how open the blade is (1: full).
#[derive(Clone, Copy, Debug)]
struct Wing {
    arm: f64,
    hand: f64,
    arm_sw: f64,
    hand_sw: f64,
    open: f64,
}
impl Air {
    pub fn at(t: f64) -> Air {
        Air { t, pitch: 0.0, roll: 0.0 }
    }
    /// The wings follow the arm: the hand comes late, so the tip trails up on the way down and
    /// droops on the way up, when the wrist folds and the blade closes to slip through the air.
    fn wing(&self, near: bool) -> Wing {
        // (the far wing a breath behind: they never move as one card)
        let (ph, k) = stroke(self.t - if near { 0.0 } else { 0.03 });
        let up = |p: f64| 16.0 + 68.0 * flap(p);
        let back = ((ph - DOWN) / (1.0 - DOWN)).max(0.0);
        let fold = (PI * back).sin().powi(2);
        let press = if ph < DOWN { (PI * ph / DOWN).sin() } else { 0.0 };
        let sway = 2.0 * (self.t * 2.1).sin();
        let gl = 38.0 + sway;
        let mixk = |g: f64, f: f64| g + (f - g) * k;
        let tilt = if near { -self.roll } else { self.roll };
        Wing {
            arm: mixk(gl, up(ph)) + tilt,
            hand: mixk(gl + 2.0 + sway, up(ph - 0.11) - 24.0 * fold) + tilt * 1.2,
            arm_sw: mixk(14.0, 8.0 + 24.0 * fold - 6.0 * press),
            hand_sw: mixk(24.0, 14.0 + 58.0 * fold - 4.0 * press),
            open: mixk(0.96, 1.0 - 0.34 * fold),
        }
    }
    /// the wings' height alone, for the looks whose wings are stiff keys (and the compact forms)
    fn ang(&self, top: f64, bottom: f64, glide: f64) -> f64 {
        let (ph, k) = stroke(self.t);
        glide + ((top + bottom) / 2.0 + (top - bottom) / 2.0 * flap(ph) - glide) * k
    }
    fn wide(&self) -> f64 {
        let (ph, k) = stroke(self.t);
        0.96 - 0.2 * k * (1.0 - flap(ph).abs())
    }
}
/// A travelling wave's phase, stepped every `HOLD` s (each step moves a point well under a pixel).
pub fn wave(t: f64, rate: f64) -> f64 {
    hold(t, HOLD) * rate
}
/// `floor(t / step) % 2 == 1`: a two-pose toggle held `step` s
fn tog(t: f64, step: f64) -> bool {
    ((t / step).floor() as i64).rem_euclid(2) == 1
}

// ---------------------------------------------------------------- the buffer and its volumes
type Mn = [f64; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tag {
    N,
    Seam,
    Dark,
    Knot,
    Hi,
    Lt,
    Sh,
    Rib,
    Vein,
    Spar,
    Edge,
    Skip,
}
/// the materials of all five looks (a look uses its own handful)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
enum Mk {
    Seed,
    Leaf,
    Leafd,
    Twig,
    Body,
    Back,
    Belly,
    Wing,
    Wingf,
    Horn,
    Tuft,
    Spine,
    Mane,
    Fin,
    Whisk,
    Cap,
    Capd,
    Stem,
    Lamp,
    Paper,
    Paperd,
    Spar,
    Str,
    Bow,
    Tail,
    Tail2,
    Fluff,
    Fluffd,
    Stalk,
    Pap,
    Petal,
}
const NM: usize = 31;

/// a tag function's answer: a tag, or a material override and a tag
#[derive(Clone, Copy)]
struct Tg(Option<Mk>, Tag);
const NT: Tg = Tg(None, Tag::N);
const fn tg(t: Tag) -> Tg {
    Tg(None, t)
}
const fn mt(m: Mk, t: Tag) -> Tg {
    Tg(Some(m), t)
}

/// what a face pixel holds
#[derive(Clone, Copy)]
enum Fv {
    Col(Rgb),
    W,
    W2,
    Blush(f32),
    Tint(Rgb, f32),
}

/// a sprite under construction, in the look's own frame (facing left, y down)
#[derive(Default)]
struct Buf {
    c: FxMap<(i32, i32), (Mk, Mn, Tag)>,
    face: FxMap<(i32, i32), Fv>,
    anch: Vec<(&'static str, (f64, f64))>,
    /// where its lantern glows at night (the kite's paper, the wisp's moonlight)
    glow: Option<(f64, f64, f64)>,
}
impl Buf {
    fn put(&mut self, x: f64, y: f64, mat: Mk, n: Mn, tag: Tag) {
        self.c.insert((x.floor() as i32, y.floor() as i32), (mat, n, tag));
    }
    fn puti(&mut self, x: i32, y: i32, mat: Mk, n: Mn, tag: Tag) {
        self.c.insert((x, y), (mat, n, tag));
    }
    fn set_anch(&mut self, name: &'static str, p: (f64, f64)) {
        if let Some(a) = self.anch.iter_mut().find(|a| a.0 == name) {
            a.1 = p;
        } else {
            self.anch.push((name, p));
        }
    }
}

const FRONT: Mn = [0.0, 0.0, 1.0];

fn nrm(x: f64, y: f64, z: f64) -> Mn {
    let d = (x * x + y * y + z * z).sqrt();
    let d = if d == 0.0 { 1.0 } else { d };
    [x / d, y / d, z / d]
}
fn c01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}
fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = if b != a {
        c01((x - a) / (b - a))
    } else if x >= a {
        1.0
    } else {
        0.0
    };
    t * t * (3.0 - 2.0 * t)
}
/// Python's `round` (ties to even) to an integer
fn pyround(v: f64) -> i64 {
    v.round_ties_even() as i64
}
/// the concept's position hash in f64 (the trail's motes are keyed on it)
fn hs64(a: f64, b: f64) -> f64 {
    let x = (a * 12.9898 + b * 78.233).sin() * 43758.5453;
    x - x.floor()
}

/// an ellipsoid; `tag(u, v)` gets the point in the ellipse's unit frame
fn ell(b: &mut Buf, cx: f64, cy: f64, rx: f64, ry: f64, mat: Mk, tag: impl Fn(f64, f64) -> Tg) {
    let r = rx.max(ry);
    for yi in ((cy - r).floor() as i32 - 1)..((cy + r).ceil() as i32 + 1) {
        for xi in ((cx - r).floor() as i32 - 1)..((cx + r).ceil() as i32 + 1) {
            let (px_, py_) = (xi as f64 + 0.5 - cx, yi as f64 + 0.5 - cy);
            let (u, v) = (px_ / rx, py_ / ry);
            let r2 = u * u + v * v;
            if r2 > 1.0 {
                continue;
            }
            let n = nrm(u, v, (1.0 - r2).sqrt() * 1.15);
            let Tg(m, t) = tag(u, v);
            if t == Tag::Skip {
                continue;
            }
            b.puti(xi, yi, m.unwrap_or(mat), n, t);
        }
    }
}

/// a tapered tube through (x, y, r) points; `tag(s, ox, oy)`: s along it (0..1), (ox, oy) the unit offset
fn tube(b: &mut Buf, pts: &[(f64, f64, f64)], mat: Mk, tag: impl Fn(f64, f64, f64) -> Tg) {
    type Seg = ((f64, f64, f64), (f64, f64, f64), f64, f64);
    let mut segs: Vec<Seg> = Vec::with_capacity(pts.len());
    let mut tot = 0.0;
    for w in pts.windows(2) {
        let (a, bb) = (w[0], w[1]);
        let ln = (bb.0 - a.0).hypot(bb.1 - a.1);
        let ln = if ln == 0.0 { 1e-6 } else { ln };
        segs.push((a, bb, ln, tot));
        tot += ln;
    }
    let rmax = pts.iter().map(|p| p.2).fold(f64::MIN, f64::max);
    let x0 = pts.iter().map(|p| p.0).fold(f64::MAX, f64::min) - rmax - 1.0;
    let x1 = pts.iter().map(|p| p.0).fold(f64::MIN, f64::max) + rmax + 1.0;
    let y0 = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min) - rmax - 1.0;
    let y1 = pts.iter().map(|p| p.1).fold(f64::MIN, f64::max) + rmax + 1.0;
    for yi in (y0.floor() as i32)..=(y1.ceil() as i32) {
        for xi in (x0.floor() as i32)..=(x1.ceil() as i32) {
            let (px_, py_) = (xi as f64 + 0.5, yi as f64 + 0.5);
            let mut best: Option<(f64, f64, f64, f64, f64)> = None;
            for &(a, bb, ln, s0) in &segs {
                let (dx, dy) = (bb.0 - a.0, bb.1 - a.1);
                let tt = c01(((px_ - a.0) * dx + (py_ - a.1) * dy) / (ln * ln));
                let (qx, qy) = (a.0 + dx * tt, a.1 + dy * tt);
                let rr = a.2 + (bb.2 - a.2) * tt;
                let dist = (px_ - qx).hypot(py_ - qy);
                if dist <= rr {
                    let sc = dist / rr.max(1e-3);
                    if best.is_none_or(|b0| sc < b0.0) {
                        best = Some((sc, (px_ - qx) / dist.max(1e-6), (py_ - qy) / dist.max(1e-6), (s0 + tt * ln) / tot, dist));
                    }
                }
            }
            let Some((sc, mut ox, mut oy, s, dist)) = best else { continue };
            if dist < 1e-4 {
                ox = 0.0;
                oy = 0.0;
            }
            let n = nrm(ox * sc, oy * sc, (1.0 - sc * sc).max(0.0).sqrt() * 1.1);
            let Tg(m, t) = tag(s, ox * sc, oy * sc);
            if t == Tag::Skip {
                continue;
            }
            b.puti(xi, yi, m.unwrap_or(mat), n, t);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Leaf,
    Samara,
    Round,
}

/// A flat leaf (or wing blade) from (ox, oy) at `ang` degrees (0 = back, 90 = up), lit as two halves
/// either side of its midrib, with pinnate side veins.
#[allow(clippy::too_many_arguments)]
fn leaf(b: &mut Buf, ox: f64, oy: f64, ang: f64, ln: f64, wd: f64, mat: Mk, shape: Shape, veins: i32, rib: bool) {
    const CUP: f64 = 0.55;
    const VEIN_K: f64 = 0.9;
    let a = ang.to_radians();
    let (ax, ay) = (a.cos(), -a.sin());
    let (pxv, pyv) = (-ay, ax); // across the blade
    let r = ln + wd;
    for yi in ((oy - r).floor() as i32 - 1)..((oy + r).ceil() as i32 + 2) {
        for xi in ((ox - r).floor() as i32 - 1)..((ox + r).ceil() as i32 + 2) {
            let (dx, dy) = (xi as f64 + 0.5 - ox, yi as f64 + 0.5 - oy);
            let u = dx * ax + dy * ay;
            let v = dx * pxv + dy * pyv;
            if u < -0.4 || u > ln {
                continue;
            }
            let t = c01(u / ln);
            let hw = match shape {
                Shape::Leaf => 0.5 * wd * (PI * t).sin().powf(0.72),
                Shape::Round => 0.5 * wd * (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt().powf(0.8),
                Shape::Samara => {
                    // a knot at the root, then a papery blade widening to a round tip
                    let (k, k0) = (0.68, 0.24);
                    let hw = if t < k0 {
                        1.6 * (PI * (t / k0 * 0.9 + 0.1).min(1.0)).sin() + 0.4
                    } else if t < k {
                        (wd * ((t - k0) / (k - k0)).powf(0.8)).max(1.0)
                    } else {
                        wd * (1.0 - ((t - k) / (1.0 - k)).powi(2)).max(0.0).sqrt()
                    };
                    // the samara's blade is all on the trailing side of its vein
                    if (t >= k0 && (v < -0.6 || v > hw + 0.2)) || (t < k0 && (v - 0.4).abs() > hw) {
                        continue;
                    }
                    let mut tgv = if t < k0 {
                        Tag::Knot
                    } else if v < 0.55 {
                        Tag::Rib
                    } else {
                        Tag::N
                    };
                    if tgv == Tag::N && veins > 0 && v > 1.3 && v < hw - 0.7 && (v + 0.18 * u).rem_euclid(2.4) < 0.75 {
                        tgv = Tag::Vein;
                    }
                    if tgv == Tag::N && v > hw - 0.9 {
                        tgv = Tag::Edge;
                    }
                    let side = c01(v / hw.max(1.0));
                    let n = nrm(pxv * (side - 0.3) * CUP, pyv * (side - 0.3) * CUP, 0.85);
                    b.puti(xi, yi, mat, n, tgv);
                    continue;
                }
            };
            if v.abs() > hw {
                continue;
            }
            let mut tgv = Tag::N;
            if rib && v.abs() < 0.5 && t < 0.9 {
                tgv = Tag::Rib;
            } else if veins > 0 && v.abs() < hw - 0.7 {
                for k in 0..veins {
                    let uk = ln * (0.12 + 0.72 * (k as f64 + 0.5) / veins as f64);
                    if (u - uk - v.abs() * VEIN_K).abs() < 0.5 {
                        tgv = Tag::Vein;
                        break;
                    }
                }
            }
            if tgv == Tag::N && v.abs() > hw - 0.9 && t > 0.08 {
                tgv = Tag::Edge;
            }
            let side = (v / hw.max(0.6)).clamp(-1.0, 1.0);
            let n = nrm(pxv * side * CUP, pyv * side * CUP, 0.85);
            b.puti(xi, yi, mat, n, tgv);
        }
    }
}

/// A wing: a leaf whose spine bends at the wrist. `pts`: its root, wrist and tip; `wd`: how wide.
/// The same veins and edge as `leaf`, laid along the bent spine.
fn blade(b: &mut Buf, pts: [(f64, f64); 3], wd: f64, mat: Mk, veins: i32) {
    const N: usize = 12;
    let [r, w, t] = pts;
    // (a curve that passes through the wrist)
    let c = (2.0 * w.0 - 0.5 * (r.0 + t.0), 2.0 * w.1 - 0.5 * (r.1 + t.1));
    let sp: [(f64, f64); N + 1] = std::array::from_fn(|i| {
        let u = i as f64 / N as f64;
        let (p, q, s) = ((1.0 - u) * (1.0 - u), 2.0 * u * (1.0 - u), u * u);
        (p * r.0 + q * c.0 + s * t.0, p * r.1 + q * c.1 + s * t.1)
    });
    let mut at = [0.0; N + 1];
    for i in 0..N {
        at[i + 1] = at[i] + (sp[i + 1].0 - sp[i].0).hypot(sp[i + 1].1 - sp[i].1).max(1e-6);
    }
    let ln = at[N];
    // (fewer veins where it is foreshortened: they would run together)
    let veins = veins.min((ln / 3.6) as i32);
    let (x0, x1) = sp.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (y0, y1) = sp.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    for yi in (y0 - wd).floor() as i32..=(y1 + wd).ceil() as i32 {
        for xi in (x0 - wd).floor() as i32..=(x1 + wd).ceil() as i32 {
            let (px_, py_) = (xi as f64 + 0.5, yi as f64 + 0.5);
            // the nearest point of the spine: how far along, how far across (signed), which way it runs
            let mut best = (f64::MAX, 0.0, 0.0, (1.0, 0.0));
            for i in 0..N {
                let (a, e) = (sp[i], sp[i + 1]);
                let l = at[i + 1] - at[i];
                let d = ((e.0 - a.0) / l, (e.1 - a.1) / l);
                let along = ((px_ - a.0) * d.0 + (py_ - a.1) * d.1).clamp(0.0, l);
                let (ex, ey) = (px_ - a.0 - d.0 * along, py_ - a.1 - d.1 * along);
                let q = ex.hypot(ey);
                if q < best.0 {
                    best = (q, at[i] + along, ex * -d.1 + ey * d.0, d);
                }
            }
            let (_, u, v, d) = best;
            let f = c01(u / ln);
            let hw = 0.5 * wd * (PI * f).sin().max(0.0).powf(0.72);
            if v.abs() > hw || best.0 > v.abs() + 0.4 {
                continue;
            }
            let mut tgv = Tag::N;
            if v.abs() < 0.5 && f < 0.9 {
                tgv = Tag::Rib;
            } else if v.abs() < hw - 0.7 && (0..veins).any(|k| (u - ln * (0.12 + 0.72 * (k as f64 + 0.5) / veins as f64) - v.abs() * 0.9).abs() < 0.5) {
                tgv = Tag::Vein;
            } else if v.abs() > hw - 0.9 && f > 0.08 {
                tgv = Tag::Edge;
            }
            let side = (v / hw.max(0.6)).clamp(-1.0, 1.0);
            b.puti(xi, yi, mat, nrm(-d.1 * side * 0.55, d.0 * side * 0.55, 0.85), tgv);
        }
    }
}

/// Where a wing's wrist and tip are on screen. It is seen from a little above and a little ahead,
/// so a spread wing reaches back and toward you, the far one back and away.
fn wing_pts(root: (f64, f64), w: &Wing, ln: f64, near: bool) -> [(f64, f64); 3] {
    let (lat_x, lat_y) = if near { (0.70, 0.30) } else { (0.34, -0.30) };
    let limb = |el: f64, sw: f64, l: f64| {
        let (el, sw) = (el.to_radians(), sw.to_radians());
        let (back, up, out) = (sw.sin(), sw.cos() * el.sin(), sw.cos() * el.cos());
        (l * (back + out * lat_x), l * (-up * 0.95 + out * lat_y))
    };
    let (a, h) = (limb(w.arm, w.arm_sw, ln * 0.46), limb(w.hand, w.hand_sw, ln * 0.54));
    [root, (root.0 + a.0, root.1 + a.1), (root.0 + a.0 + h.0, root.1 + a.1 + h.1)]
}

fn dot(b: &mut Buf, pts: &[(f64, f64)], mat: Mk, tag: Tag, n: Mn) {
    for &(x, y) in pts {
        b.put(x, y, mat, n, tag);
    }
}

/// a custom shape: `f(px, py)` -> None or (material, normal, tag) for each pixel centre in the box
fn field(b: &mut Buf, x0: f64, y0: f64, x1: f64, y1: f64, f: impl Fn(f64, f64) -> Option<(Mk, Mn, Tag)>) {
    for yi in (y0.floor() as i32)..=(y1.ceil() as i32) {
        for xi in (x0.floor() as i32)..=(x1.ceil() as i32) {
            if let Some((m, n, t)) = f(xi as f64 + 0.5, yi as f64 + 0.5) {
                b.puti(xi, yi, m, n, t);
            }
        }
    }
}

/// a 1-px line through points (whole-pixel steps, no gaps)
fn line(b: &mut Buf, pts: &[(f64, f64)], mat: Mk) {
    for w in pts.windows(2) {
        let (a, bb) = (w[0], w[1]);
        let k = ((bb.0 - a.0).abs().max((bb.1 - a.1).abs()) as i32 + 1) as f64;
        for i in 0..=(k as i32) {
            let f = i as f64 / k;
            b.puti(pyround(a.0 + (bb.0 - a.0) * f) as i32, pyround(a.1 + (bb.1 - a.1) * f) as i32, mat, [0.0, -0.3, 1.0], Tag::N);
        }
    }
}

// ---------------------------------------------------------------- materials
#[derive(Clone, Copy)]
struct Mat {
    base: Rgb,
    trans: f32,
    glow: Option<Rgb>,
    glow_k: f32,
    flat: bool,
    rim: bool,
}
impl Mat {
    const fn new(base: Rgb) -> Mat {
        Mat { base, trans: 0.0, glow: None, glow_k: 0.0, flat: false, rim: true }
    }
    const fn tr(mut self, t: f32) -> Mat {
        self.trans = t;
        self
    }
    const fn glow(mut self, c: Rgb, k: f32) -> Mat {
        self.glow = Some(c);
        self.glow_k = k;
        self
    }
    const fn flat(mut self) -> Mat {
        self.flat = true;
        self
    }
    const fn norim(mut self) -> Mat {
        self.rim = false;
        self
    }
}

fn mats_for(look: usize) -> [Mat; NM] {
    let mut m = [Mat::new(hx(0x808080)); NM];
    let mut s = |k: Mk, v: Mat| m[k as usize] = v;
    s(Mk::Seed, Mat::new(hx(0xE8B04B)).glow(hx(0xE8B04B), 0.5));
    s(Mk::Leaf, Mat::new(hx(0x6FAE34)).tr(0.8));
    s(Mk::Leafd, Mat::new(hx(0x4E8A2E)).tr(0.6));
    s(Mk::Twig, Mat::new(hx(0x8A6A4A)));
    s(Mk::Petal, Mat::new(hx(0xF8C8D4)).tr(0.8).glow(hx(0xFFE0E8), 0.3));
    match look {
        MOCHI => {
            s(Mk::Body, Mat::new(hx(0x88CA98)));
            s(Mk::Belly, Mat::new(hx(0xF3EBC8)));
            s(Mk::Wing, Mat::new(hx(0x7CBF46)).tr(1.0));
            s(Mk::Wingf, Mat::new(hx(0x4E8A2E)).tr(0.7));
            s(Mk::Horn, Mat::new(hx(0x8A6A4A)));
            s(Mk::Tuft, Mat::new(hx(0x8CC152)).tr(0.8));
            s(Mk::Spine, Mat::new(hx(0x8CC152)).tr(0.6));
        }
        NOODLE => {
            s(Mk::Body, Mat::new(hx(0xF2B49A)));
            s(Mk::Back, Mat::new(hx(0xE09A82)));
            s(Mk::Belly, Mat::new(hx(0xFBEFD8)));
            s(Mk::Horn, Mat::new(hx(0x8A6A4A)));
            s(Mk::Mane, Mat::new(hx(0xE8708A)));
            s(Mk::Fin, Mat::new(hx(0x8CC152)).tr(0.8));
            s(Mk::Whisk, Mat::new(hx(0xB86A58)).norim());
        }
        ACORN => {
            s(Mk::Body, Mat::new(hx(0xD9A66E)));
            s(Mk::Belly, Mat::new(hx(0xF2D2A2)));
            s(Mk::Cap, Mat::new(hx(0x8E6640)));
            s(Mk::Capd, Mat::new(hx(0x6A4A2C)));
            s(Mk::Stem, Mat::new(hx(0x5A4028)));
            s(Mk::Wing, Mat::new(hx(0xE0905A)).tr(1.0));
            s(Mk::Wingf, Mat::new(hx(0xB86A44)).tr(0.7));
            s(Mk::Lamp, Mat::new(hx(0xF6C453)).glow(hx(0xF6C453), 0.5).norim());
        }
        KITE => {
            s(Mk::Paper, Mat::new(hx(0xF5CE4E)).tr(0.9).glow(hx(0xF5CE4E), 0.75).flat());
            s(Mk::Paperd, Mat::new(hx(0xE0A830)).tr(0.7).glow(hx(0xE0A830), 0.75));
            s(Mk::Spar, Mat::new(hx(0xA8865A)));
            s(Mk::Str, Mat::new(hx(0xC8B89A)).norim());
            s(Mk::Bow, Mat::new(hx(0xE8B830)).tr(0.8).glow(hx(0xE8B830), 0.6));
            s(Mk::Tail, Mat::new(hx(0xE86A4A)).tr(0.6));
            s(Mk::Tail2, Mat::new(hx(0xC9502E)).tr(0.5));
        }
        _ => {
            s(Mk::Fluff, Mat::new(hx(0xF4F0E4)).glow(hx(0xE8ECF6), 0.55));
            s(Mk::Fluffd, Mat::new(hx(0xD8D2E4)).glow(hx(0xC8CCE0), 0.5));
            s(Mk::Stalk, Mat::new(hx(0xC8A060)));
            s(Mk::Pap, Mat::new(hx(0xFFFDF6)).norim().glow(hx(0xF4F4FA), 0.5));
        }
    }
    m
}

// ---------------------------------------------------------------- faces
fn pat(b: &mut Buf, x0: i32, y0: i32, rows: &[&str], cmap: &[(char, Fv)]) {
    for (j, row) in rows.iter().enumerate() {
        for (i, ch) in row.chars().enumerate() {
            if let Some((_, v)) = cmap.iter().find(|(k, _)| *k == ch) {
                b.face.insert((x0 + i as i32, y0 + j as i32), *v);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sz {
    Big,
    Mid,
    Small,
}

/// eyes at pts (top-left of each); size big (4x5), mid (3x4) or small (2x3)
fn eyes(b: &mut Buf, pts: &[(i32, i32)], e: Rgb, iris: Rgb, size: Sz, face: Face) {
    for (i, &(ex, ey)) in pts.iter().enumerate() {
        let far = i == 1;
        match face {
            Face::Blink => {
                let (rows, oy): (&[&str], i32) = match size {
                    Sz::Big => (&["EEEE"], 3),
                    Sz::Mid => (&["EEE"], 2),
                    Sz::Small => (&["EE"], 1),
                };
                pat(b, ex, ey + oy, rows, &[('E', Fv::Col(e))]);
                continue;
            }
            Face::Happy => {
                let rows: &[&str] = match size {
                    Sz::Big => &[".EE.", "E..E"],
                    Sz::Mid => &[".E.", "E.E"],
                    Sz::Small => &["EE"],
                };
                pat(b, ex, ey + if size == Sz::Big { 2 } else { 1 }, rows, &[('E', Fv::Col(e))]);
                continue;
            }
            _ => {}
        }
        let down = face == Face::Down;
        let rows: &[&str] = match (size, far, down) {
            (Sz::Big, false, false) => &[".EE.", "EwEE", "EEEE", "EEiE", ".ii."],
            (Sz::Big, false, true) => &["....", ".EE.", "EEEE", "EwiE", ".ii."],
            (Sz::Big, true, false) => &[".EE", "wEE", "EEE", "EiE", ".i."],
            (Sz::Big, true, true) => &["...", ".EE", "EEE", "wiE", ".i."],
            (Sz::Mid, false, false) => &["EE.", "wEE", "EiE", ".i."],
            (Sz::Mid, true, false) => &["EE", "wE", "Ei"],
            (Sz::Mid, false, true) => &["...", "EEE", "wiE", ".i."],
            (Sz::Mid, true, true) => &["..", "EE", "wi"],
            (Sz::Small, false, false) => &["wE", "Ei"],
            (Sz::Small, false, true) => &["..", "wE"],
            (Sz::Small, true, false) => &["E", "E"],
            (Sz::Small, true, true) => &[".", "E"],
        };
        pat(b, ex, ey, rows, &[('E', Fv::Col(e)), ('w', Fv::W), ('i', Fv::Col(iris)), ('c', Fv::W2)]);
    }
}

fn blush(b: &mut Buf, pts: &[(i32, i32)], k: f32) {
    for &(x, y) in pts {
        for ox in 0..3 {
            b.face.insert((x + ox, y), Fv::Blush(if ox == 1 { k } else { k * 0.7 }));
        }
    }
}

// ---------------------------------------------------------------- the seed it carries
/// the golden seed (x, y: its top-left), with a highlight cluster and a seam; it glows at night
fn seed_into(b: &mut Buf, x: f64, y: f64, small: bool) {
    if small {
        ell(b, x + 1.5, y + 1.6, 1.6, 1.7, Mk::Seed, |u, v| if u < 0.0 && v < -0.1 { tg(Tag::Hi) } else { NT });
        b.set_anch("seed", (x + 1.0, y + 1.0));
        return;
    }
    ell(b, x + 2.5, y + 3.0, 2.6, 3.1, Mk::Seed, |u, v| {
        if -0.8 < u && u < -0.1 && -0.85 < v && v < -0.3 {
            tg(Tag::Hi)
        } else if (u - 0.25).abs() < 0.2 && v > -0.2 {
            tg(Tag::Seam)
        } else {
            NT
        }
    });
    dot(b, &[((x + 2.0).trunc(), (y - 1.0).trunc()), ((x + 3.0).trunc(), (y - 2.0).trunc())], Mk::Leaf, Tag::N, FRONT);
    b.set_anch("seed", (x + 2.0, y + 3.0));
}

const EYE_MOCHI: Rgb = hx(0x153014);
#[allow(clippy::too_many_arguments)]
fn mouth(b: &mut Buf, face: Face, x_open: i32, y_open: i32, rows_open: &[&str], c_open: Rgb, x_shut: i32, y_shut: i32, c_shut: Rgb) {
    if matches!(face, Face::Open | Face::Down) {
        pat(b, x_open, y_open, rows_open, &[('E', Fv::Col(c_open))]);
    } else {
        pat(b, x_shut, y_shut, &["E...E", ".EEE."], &[('E', Fv::Col(c_shut))]);
    }
}

// ---------------------------------------------------------------- the five looks
// ---- Mochi: a chubby leaf-green wyrm, cream belly, a sprout tuft between brown horn nubs, two leaf wings,
// a curled leaf-tipped tail; belly plates, little leaf spines down its back, veined wings.
fn mochi(b: &mut Buf, air: &Air, face: Face, carry: bool, small: bool) {
    if small {
        return mochi_small(b, air, face, carry);
    }
    let t = air.t;
    // Its head holds steady (it is what you look at) while the body rides the stroke behind it:
    // `at(x, y, late)` carries a point of the body with it, tipped with the path, `late` s behind.
    let at = |x: f64, y: f64, late: f64| (x, y - heave(t - late) * smooth(-9.0, 1.0, x) - air.pitch * (x + 8.0).max(0.0));
    let flow = |late: f64| (heave(t - late + 0.05) - heave(t - late - 0.05)) / 0.1; // px/s, up
    // far wing, behind everything
    let (near, far) = (air.wing(true), air.wing(false));
    blade(b, wing_pts(at(3.6, -5.0, 0.0), &far, 16.5, false), 8.0 * far.open, Mk::Wingf, 3);
    // tail: a tapering curl that ends in a leaf; each joint follows the one before it
    let tail: Vec<(f64, f64, f64)> = [(7.0, 2.0, 4.4), (12.0, 4.6, 3.4), (16.5, 4.6, 2.6), (20.0, 2.6, 1.9), (21.6, -0.4, 1.4), (21.0, -2.8, 1.0)]
        .into_iter()
        .enumerate()
        .map(|(i, (x, y, r))| {
            let i = i as f64;
            let p = at(x, y, 0.07 * i);
            let swim = 0.22 * i * (t * 2.2 - 0.6 * i).sin();
            (p.0 - 0.25 * swim, p.1 + swim - 0.035 * i * flow(0.07 * i), r)
        })
        .collect();
    tube(b, &tail, Mk::Body, |_, _, _| NT); // (the python's bare "belly" tag here is inert)
    let tip = tail[5];
    leaf(b, tip.0 - 0.2, tip.1 + 0.2, (74.0 - 2.6 * flow(0.42) + 6.0 * (t * 2.2 - 3.4).sin()).clamp(40.0, 112.0), 6.5, 4.6, Mk::Leaf, Shape::Leaf, 2, true);
    // hind foot, trailing
    let (f0, f1) = (at(4.0, 6.0, 0.0), at(5.4 + 0.05 * flow(0.1), 8.4, 0.14));
    tube(b, &[(f0.0, f0.1, 1.8), (f1.0, f1.1, 1.5)], Mk::Body, |_, _, _| NT);
    // body: a chubby bean, with a cream belly in soft plates that follow its curve
    let c = at(1.0, 1.4, 0.0);
    ell(b, c.0, c.1, 8.6, 6.6, Mk::Body, |u, v| {
        if v > 0.12 - 0.35 * u && u < 0.8 {
            let q = (v * 7.0 + 2.2 * u * u) / 2.6;
            mt(Mk::Belly, if q.rem_euclid(1.0) < 0.34 && 0.2 < v && v < 0.9 { Tag::Seam } else { Tag::N })
        } else {
            NT
        }
    });
    // a leafy mane at the nape, ruffled by the air
    for (i, (sx, sy, a, ln)) in [(-3.0, -9.6, 40.0, 4.0), (0.2, -7.8, 28.0, 3.8), (3.2, -6.0, 18.0, 3.2)].into_iter().enumerate() {
        let p = at(sx, sy, 0.0);
        leaf(b, p.0, p.1, a - 1.2 * flow(0.1) + 5.0 * (t * 3.1 - i as f64 * 0.9).sin(), ln, 2.8, Mk::Spine, Shape::Leaf, 0, false);
    }
    // head: big and round as a mochi, the face on its front
    ell(b, -8.6, -4.6, 7.6, 6.9, Mk::Body, |_, _| NT);
    // horn nubs and the sprout tuft (the same leaves as the garden's sprouts)
    tube(b, &[(-4.6, -10.0, 1.3), (-3.8, -12.2, 0.8)], Mk::Horn, |_, _, _| NT);
    tube(b, &[(-12.0, -10.2, 1.2), (-12.6, -12.2, 0.75)], Mk::Horn, |_, _, _| NT);
    dot(b, &[(-9.0, -11.0), (-9.0, -12.0), (-9.0, -13.0)], Mk::Twig, Tag::N, [0.3, 0.0, 1.0]);
    // (the tuft leans back on the wind and nods after each stroke, the rear leaf a little later)
    let nod = |late: f64| -5.0 - 1.6 * flow(0.12 + late) + 4.0 * ((t - late) * 2.6).sin();
    leaf(b, -8.4, -13.6, 152.0 + nod(0.0), 5.8, 4.0, Mk::Tuft, Shape::Leaf, 1, true);
    leaf(b, -8.2, -13.6, 30.0 + nod(0.1), 5.8, 4.0, Mk::Tuft, Shape::Leaf, 1, true);
    // the seed, hugged under its chin
    let arm = at(-5.2, 2.6, 0.0);
    tube(b, &[(arm.0, arm.1, 1.8), (-8.0, 5.4, 1.4)], Mk::Body, |_, _, _| NT);
    if carry {
        seed_into(b, -12.6, 2.6, false);
    }
    dot(b, &[(-9.0, 5.0), (-9.0, 6.0), (-8.0, 6.0)], Mk::Body, Tag::N, FRONT);
    // near wing, in front
    blade(b, wing_pts(at(0.5, -4.6, 0.0), &near, 18.5, true), 9.4 * near.open, Mk::Wing, 3);
    for (k, p) in [("mouth", (-13.0, 1.0)), ("tail", (23.0, -5.0)), ("wing", (0.0, -5.0)), ("centre", (1.0, 0.0))] {
        b.set_anch(k, p);
    }
    // face
    let (e, iris) = (EYE_MOCHI, hx(0x2f6a3c));
    eyes(b, &[(-11, -7), (-16, -7)], e, iris, Sz::Big, face);
    mouth(b, face, -14, -1, &["E.E", ".E."], mix(e, hx(0x6FAE84), 0.25), -15, -1, e);
    if !matches!(face, Face::Open | Face::Down) {
        b.face.insert((-13, 0), Fv::Col(hx(0xe0707e)));
    }
    blush(b, &[(-10, -1), (-17, -1)], 0.62);
}

fn mochi_small(b: &mut Buf, air: &Air, face: Face, carry: bool) {
    let t = air.t;
    let at = |x: f64, y: f64, late: f64| (x, y - 0.5 * heave(t - late) * smooth(-5.0, 1.0, x) - 0.7 * air.pitch * (x + 4.0).max(0.0));
    let tail: Vec<(f64, f64, f64)> = [(4.0, 1.0, 2.6), (7.5, 2.0, 1.8), (10.5, 0.5, 1.1), (11.2, -1.5, 0.8)]
        .into_iter()
        .enumerate()
        .map(|(i, (x, y, r))| {
            let p = at(x, y, 0.1 * i as f64);
            (p.0, p.1 + 0.15 * i as f64 * (t * 2.2 - 0.8 * i as f64).sin(), r)
        })
        .collect();
    tube(b, &tail, Mk::Body, |_, _, _| NT);
    leaf(b, tail[3].0 - 0.4, tail[3].1 + 0.3, 70.0 + 14.0 * (t * 2.2 - 3.0).sin(), 3.6, 2.8, Mk::Leaf, Shape::Leaf, 0, true);
    let c = at(1.2, 0.8, 0.0);
    ell(b, c.0, c.1, 5.2, 3.8, Mk::Body, |_, _| NT);
    if carry {
        seed_into(b, -3.4, 3.6, true);
    }
    ell(b, -4.2, -2.4, 4.2, 3.9, Mk::Body, |_, _| NT);
    dot(b, &[(-4.0, -6.0)], Mk::Twig, Tag::N, FRONT);
    let nod = 7.0 * (t * 2.6).sin();
    leaf(b, -3.8, -6.6, 150.0 + nod, 3.2, 2.2, Mk::Tuft, Shape::Leaf, 0, false);
    leaf(b, -3.8, -6.6, 30.0 + nod, 3.2, 2.2, Mk::Tuft, Shape::Leaf, 0, false);
    let w = air.wing(true);
    blade(b, wing_pts(at(0.5, -2.5, 0.0), &w, 9.2, true), 5.0 * w.open, Mk::Wing, 2);
    let (e, iris) = (EYE_MOCHI, hx(0x2f6a3c));
    eyes(b, &[(-6, -4)], e, iris, Sz::Small, face);
    b.face.insert((-8, -4), if !matches!(face, Face::Blink | Face::Happy) { Fv::Col(e) } else { Fv::Tint(e, 0.0) });
    blush(b, &[(-6, -1)], 0.5);
    for (k, p) in [("mouth", (-7.0, 0.0)), ("tail", (11.0, -4.0)), ("wing", (0.0, -3.0)), ("centre", (1.0, 0.0))] {
        b.set_anch(k, p);
    }
}

// ---- Noodle: a peach ribbon dragon with twig antlers, leaf fins down its back and a leaf tuft at its tail;
// a cream belly in plates, a darker scaled back, whiskers that stream, little paws holding the seed.
fn noodle(b: &mut Buf, face: Face, carry: bool, small: bool, t: f64) {
    if small {
        return noodle_small(b, face, carry, t);
    }
    let ph = wave(t, 1.5); // each held step moves the ribbon under a pixel
    let n_len = 40.0;
    let amp = 2.4;
    // the ribbon's centre line, s px along it: a slow wave on a gentle arc
    let cy = |s: f64| 0.8 + amp * (s / 12.0).min(1.0) * (s * 0.2 - ph).sin() + 2.2 * (PI * s / n_len).sin() - 0.06 * s;
    let rad = |s: f64| 4.3 - 3.1 * (s / n_len).powf(0.9);
    let pts: Vec<(f64, f64, f64)> = (0..13)
        .map(|i| {
            let s = n_len * i as f64 / 12.0;
            (-1.0 + s, cy(s), rad(s))
        })
        .collect();
    let rib = |s: f64, _ox: f64, oy: f64| {
        let sl = s * n_len;
        if oy > 0.38 {
            mt(Mk::Belly, if sl.rem_euclid(4.0) < 1.0 { Tag::Seam } else { Tag::N })
        } else if oy < -0.5 {
            mt(Mk::Back, if (sl + if oy < -0.8 { 1.6 } else { 0.0 }).rem_euclid(3.2) < 0.9 { Tag::Seam } else { Tag::N })
        } else {
            NT
        }
    };
    // far antler, behind the head
    tube(b, &[(-3.0, -7.5, 1.0), (-1.2, -10.5, 0.8), (0.8, -12.0, 0.6)], Mk::Horn, |_, _, _| NT);
    // the ribbon, its leaf fins and its tail tuft
    for (k, s) in [6.0, 17.0, 28.0].into_iter().enumerate() {
        let k = k as f64;
        let yy = cy(s) - rad(s) + 0.8;
        let slope = (-(cy(s + 1.0) - cy(s - 1.0)) / 2.0).atan2(1.0).to_degrees();
        leaf(b, -1.0 + s - 1.0, yy, 38.0 + slope, 6.2 - 0.8 * k, 4.2 - 0.5 * k, Mk::Fin, Shape::Leaf, 1, true);
    }
    tube(b, &pts, Mk::Body, rib);
    let te = -1.0 + n_len;
    leaf(b, te - 0.5, cy(n_len) - 0.5, 26.0 + 18.0 * ph.sin(), 6.0, 3.8, Mk::Fin, Shape::Leaf, 1, true);
    leaf(b, te - 0.5, cy(n_len) + 0.2, -16.0 + 18.0 * ph.sin(), 5.0, 3.2, Mk::Fin, Shape::Leaf, 1, true);
    // hind paws
    tube(b, &[(15.0, cy(16.0) + 2.4, 1.2), (14.6, cy(16.0) + 4.4, 0.9)], Mk::Body, |_, _, _| NT);
    // whiskers stream back from under the muzzle (the head covers their roots, so only the free ends show)
    let wp: Vec<(f64, f64)> = (0..9)
        .map(|i| {
            let i = i as f64;
            (-13.0 + i * 1.4, 1.6 + i * 0.55 + 1.0 * (i * 0.6 - ph * 1.2).sin() * (i / 3.0).min(1.0))
        })
        .collect();
    line(b, &wp, Mk::Whisk);
    // head: a rounded muzzle, cream chin (inert "belly" tags)
    ell(b, -6.4, -3.0, 7.2, 6.3, Mk::Body, |_, _| NT);
    ell(b, -12.6, -1.0, 3.9, 3.1, Mk::Body, |_, _| NT);
    dot(b, &[(-16.0, -2.0)], Mk::Body, Tag::Dark, FRONT);
    // near antler: a twig with a fork and a leaf bud
    tube(b, &[(-6.4, -8.4, 1.2), (-4.8, -11.4, 0.9), (-2.8, -13.6, 0.7)], Mk::Horn, |_, _, _| NT);
    tube(b, &[(-5.2, -10.8, 0.7), (-7.6, -12.8, 0.6)], Mk::Horn, |_, _, _| NT);
    leaf(b, -3.0, -13.4, 40.0, 3.8, 2.8, Mk::Fin, Shape::Leaf, 0, false);
    // front paws, holding the seed out in front
    tube(b, &[(-3.0, 2.8, 1.5), (-5.6, 5.2, 1.2)], Mk::Body, |_, _, _| NT);
    if carry {
        seed_into(b, -10.0, 3.4, false);
    }
    dot(b, &[(-6.0, 5.0), (-7.0, 5.0), (-7.0, 6.0)], Mk::Body, Tag::N, FRONT);
    for (k, p) in [("mouth", (-12.0, 3.0)), ("tail", (te + 4.0, cy(n_len) - 3.0)), ("wing", (6.0, -3.0)), ("centre", (4.0, 0.0))] {
        b.set_anch(k, p);
    }
    let (e, iris) = (hx(0x2A1408), hx(0x6a3424));
    eyes(b, &[(-11, -7)], e, iris, Sz::Big, face);
    if face == Face::Happy {
        pat(b, -14, 1, &["E.E", ".E."], &[('E', Fv::Col(e))]);
    }
    blush(b, &[(-9, -1)], 0.6);
}

fn noodle_small(b: &mut Buf, face: Face, carry: bool, t: f64) {
    let ph = wave(t, 1.5);
    let n_len = 18.0;
    let cy = |s: f64| 0.5 + 1.0 * (s / 6.0).min(1.0) * (s * 0.35 - ph).sin();
    let pts: Vec<(f64, f64, f64)> = (0..9)
        .map(|i| {
            let s = n_len * i as f64 / 8.0;
            (-1.0 + s, cy(s), 2.5 - 1.8 * i as f64 / 8.0)
        })
        .collect();
    leaf(b, 5.0, cy(6.0) - 2.2, 36.0, 2.8, 2.0, Mk::Fin, Shape::Leaf, 0, false);
    leaf(b, 11.0, cy(12.0) - 1.8, 36.0, 2.4, 1.8, Mk::Fin, Shape::Leaf, 0, false);
    tube(b, &pts, Mk::Body, |_, _, _| NT);
    leaf(b, -1.0 + n_len - 0.5, cy(n_len) - 0.4, 30.0 + 15.0 * ph.sin(), 3.6, 2.6, Mk::Fin, Shape::Leaf, 0, false);
    ell(b, -3.6, -1.6, 3.8, 3.3, Mk::Body, |_, _| NT);
    ell(b, -7.2, -0.6, 2.2, 1.8, Mk::Body, |_, _| NT);
    line(b, &[(-3.0, -4.0), (-2.0, -6.0), (-1.0, -7.0)], Mk::Horn);
    if carry {
        seed_into(b, -7.0, 1.5, true);
    }
    let (e, iris) = (hx(0x2A1408), hx(0x6a3424));
    eyes(b, &[(-6, -3)], e, iris, Sz::Small, face);
    blush(b, &[(-5, 0)], 0.5);
    for (k, p) in [("mouth", (-7.0, 2.0)), ("tail", (n_len + 1.0, cy(n_len) - 2.0)), ("wing", (3.0, -2.0)), ("centre", (3.0, 0.0))] {
        b.set_anch(k, p);
    }
}

// ---- Acornling: a glossy acorn with a scaled cap and a curled stem, flying on two maple-key wings; the cap's
// woven cupule scales and scalloped lip, a gloss streak, papery veined samaras, a glow-berry on its stem.
fn acorn(b: &mut Buf, air: &Air, face: Face, carry: bool, small: bool) {
    if small {
        return acorn_small(b, air, face, carry);
    }
    // (maple keys sweep further back than leaf wings)
    let (ang, wk) = (air.ang(78.0, -48.0, 48.0), air.wide());
    // far samara, behind
    leaf(b, 5.5, -3.0, ang + 18.0, 12.0, 3.6 * wk + 0.6, Mk::Wingf, Shape::Samara, 1, true);
    // the nut's pointed tip curls into a little tail that holds the seed
    tube(b, &[(4.5, 6.0, 2.4), (8.0, 8.0, 1.4), (10.6, 7.6, 1.0), (11.6, 5.8, 0.8)], Mk::Body, |_, _, _| NT);
    if carry {
        seed_into(b, 9.4, 6.6, false);
        dot(b, &[(12.0, 6.0), (12.0, 7.0)], Mk::Body, Tag::N, FRONT);
    }
    // feet
    tube(b, &[(-3.0, 7.6, 1.4), (-3.6, 9.4, 1.1)], Mk::Body, |_, _, _| NT);
    tube(b, &[(1.6, 8.0, 1.3), (1.6, 9.6, 1.0)], Mk::Body, |_, _, _| NT);
    // the nut: glossy, a cream face
    ell(b, 0.0, 1.6, 8.2, 7.4, Mk::Body, |u, v| {
        if u < -0.15 && -0.35 < v && v < 0.75 && (u + 0.15).powi(2) / 0.7 + (v - 0.2).powi(2) / 0.35 < 1.0 {
            return mt(Mk::Belly, Tag::N);
        }
        if 0.25 < u && u < 0.55 && -0.15 < v && v < 0.25 && (u - 0.4 - v * 0.5).abs() < 0.09 {
            return tg(Tag::Hi);
        }
        NT
    });
    // the cap: woven cupule scales, a scalloped lip
    ell(b, 0.2, -3.4, 9.8, 5.6, Mk::Cap, |u, v| {
        let (x, y) = (u * 9.8, v * 5.6);
        let lip = 0.12 * (x * 1.3).cos();
        if v > 0.42 + lip {
            return if v > 0.62 + lip { tg(Tag::Skip) } else { mt(Mk::Capd, Tag::N) };
        }
        let (rx, ry) = (pyround(x), pyround(y));
        if (rx + ry).rem_euclid(3) == 0 && (rx - ry).rem_euclid(3) != 0 {
            return tg(Tag::Seam);
        }
        NT
    });
    // stem that curls forward, and the glow-berry that hangs from it like a little lantern
    tube(b, &[(0.4, -8.4, 1.2), (-0.2, -11.0, 0.9), (-2.4, -12.8, 0.8), (-4.6, -12.4, 0.7)], Mk::Stem, |_, _, _| NT);
    line(b, &[(-5.0, -12.0), (-5.0, -11.0)], Mk::Stem);
    ell(b, -5.0, -9.2, 1.5, 1.7, Mk::Lamp, |u, v| if u < -0.2 && v < -0.2 { tg(Tag::Hi) } else { NT });
    // near samara, in front
    leaf(b, 4.5, -2.0, ang, 14.0, 4.4 * wk + 0.6, Mk::Wing, Shape::Samara, 1, true);
    let (e, iris) = (hx(0x2A1408), hx(0x7a4a28));
    eyes(b, &[(-5, -2), (-9, -2)], e, iris, Sz::Big, face);
    mouth(b, face, -7, 4, &["E.E", ".E."], mix(e, hx(0xA8774A), 0.3), -8, 4, e);
    blush(b, &[(-4, 3), (-10, 3)], 0.62);
    for (k, p) in [("mouth", (-7.0, 5.0)), ("tail", (12.0, 3.0)), ("wing", (4.0, -2.0)), ("centre", (0.0, 0.0))] {
        b.set_anch(k, p);
    }
}

fn acorn_small(b: &mut Buf, air: &Air, face: Face, carry: bool) {
    // (maple keys sweep further back than leaf wings)
    let (ang, wk) = (air.ang(78.0, -48.0, 48.0), air.wide());
    tube(b, &[(2.5, 3.0, 1.5), (5.0, 4.4, 0.9)], Mk::Body, |_, _, _| NT);
    if carry {
        seed_into(b, 4.6, 3.4, true);
    }
    ell(b, 0.0, 1.0, 4.6, 4.0, Mk::Body, |u, v| if u < -0.2 && v > -0.3 { mt(Mk::Belly, Tag::N) } else { NT });
    ell(b, 0.2, -1.8, 5.4, 3.2, Mk::Cap, |u, v| {
        if v > 0.6 {
            tg(Tag::Skip)
        } else if v > 0.3 {
            mt(Mk::Capd, Tag::N)
        } else if (pyround(u * 5.4) + pyround(v * 3.2)).rem_euclid(3) == 0 {
            tg(Tag::Seam)
        } else {
            NT
        }
    });
    line(b, &[(0.0, -5.0), (1.0, -6.0), (2.0, -6.0)], Mk::Stem);
    leaf(b, 2.5, -1.0, ang, 7.5, 2.4 * wk + 0.4, Mk::Wing, Shape::Samara, 0, true);
    let (e, iris) = (hx(0x2A1408), hx(0x7a4a28));
    eyes(b, &[(-3, 0)], e, iris, Sz::Small, face);
    let on = |f: &[Face]| if f.contains(&face) { Fv::Tint(e, 0.0) } else { Fv::Col(e) };
    b.face.insert((-5, 0), on(&[Face::Blink, Face::Happy]));
    b.face.insert((-5, 1), on(&[Face::Blink, Face::Happy, Face::Down]));
    blush(b, &[(-3, 3)], 0.5);
    for (k, p) in [("mouth", (-4.0, 3.0)), ("tail", (6.0, 1.0)), ("wing", (2.0, -1.0)), ("centre", (0.0, 0.0))] {
        b.set_anch(k, p);
    }
}

// ---- Ginkgo Kite: a paper kite cut as a ginkgo leaf, a face on its fan, a string tail with leaf bows and a red
// streamer; forking veins, a scalloped edge, spars showing through the paper. At night the paper glows from within.
fn kite(b: &mut Buf, face: Face, carry: bool, small: bool, t: f64) {
    if small {
        return kite_small(b, face, carry, t);
    }
    let ph = wave(t, 2.2);
    let tilt = if tog(t, 0.8) { 1.0 } else { 0.0 }; // it rocks between two poses, held 0.8 s
    // the streamer, from the top corner, behind
    let sp: Vec<(f64, f64)> = (0..14)
        .map(|i| {
            let i = i as f64;
            (9.0 + i * 1.5, -0.5 - i * 0.12 + 1.4 * (i * 0.55 - ph - 1.0).sin() * (i / 3.0).min(1.0))
        })
        .collect();
    for (i, &(sx, sy)) in sp.iter().enumerate() {
        let m = if (i / 2) % 2 == 0 { Mk::Tail } else { Mk::Tail2 };
        b.put(sx, sy, m, [0.0, -0.4, 1.0], Tag::N);
        b.put(sx, sy + 1.0, m, [0.0, 0.6, 1.0], if m == Mk::Tail { Tag::Sh } else { Tag::N });
        if i < sp.len() - 1 {
            let (mx, my) = ((sx + sp[i + 1].0) / 2.0, (sy + sp[i + 1].1) / 2.0);
            b.put(mx, my, m, [0.0, -0.4, 1.0], Tag::N);
            b.put(mx, my + 1.0, m, [0.0, 0.6, 1.0], Tag::N);
        }
    }
    // the string tail, with three leaf bows
    let st: Vec<(f64, f64)> = (0..20)
        .map(|i| {
            let i = i as f64;
            (1.0 + i * 1.6, 11.5 + i * 0.14 + 1.6 * (i * 0.38 - ph).sin() * (i / 4.0).min(1.0))
        })
        .collect();
    line(b, &st, Mk::Str);
    for (i, sz) in [(6usize, 1.0), (12, 1.0), (19, 0.8)] {
        let (bx, by) = st[i];
        leaf(b, bx, by, 100.0, 3.6 * sz, 3.4 * sz, Mk::Bow, Shape::Leaf, 0, false);
        leaf(b, bx, by, -80.0, 2.6 * sz, 3.0 * sz, Mk::Bow, Shape::Leaf, 0, false);
    }
    // the fan: a ginkgo leaf, notched at the top, scalloped, forked veins, spars behind the paper
    let (bx0, by0) = (0.0, 9.5);
    let r0 = 13.2;
    let rot = -4.0 + 6.0 * tilt;
    field(b, -15.0, -6.0, 15.0, 10.0, |px_, py_| {
        let (dx, dy) = (px_ - bx0, py_ - by0);
        let r = dx.hypot(dy);
        let th = dx.atan2(-dy).to_degrees() - rot;
        if th.abs() > 64.0 || r < 0.5 {
            return None;
        }
        let rr = r0 * (1.0 - 0.2 * (-(th / 7.0).powi(2)).exp()) * (1.0 + 0.03 * (th.to_radians() * 26.0).sin()) * (0.94 + 0.06 * (th.to_radians() * 1.4).cos());
        if r > rr {
            return None;
        }
        let n = nrm(th.to_radians().sin() * 0.32, -0.2 - 0.25 * (r / rr), 0.9);
        let mut tag = Tag::N;
        if r > rr - 1.1 {
            return Some((Mk::Paperd, n, Tag::Edge));
        }
        let vk = th / 6.5;
        let rv = pyround(vk);
        if (vk - rv as f64).abs() * 6.5 * 1.0f64.to_radians() * r < 0.4 && r > (if rv.rem_euclid(2) == 0 { 4.0 } else { 8.5 }) && r < rr - 2.0 {
            tag = Tag::Vein;
        }
        if ((px_ - bx0).abs() < 0.6 && r > 2.0) || ((py_ - (by0 - 9.0)).abs() < 0.6 && r > 3.0) {
            tag = Tag::Spar;
        }
        Some((Mk::Paper, n, tag))
    });
    // the petiole and the hanging seed
    line(b, &[(0.0, 10.0), (0.0, 12.0)], Mk::Spar);
    if carry {
        line(b, &[(0.0, 12.0), (0.0, 14.0)], Mk::Str);
        seed_into(b, -1.5, 14.0, false);
    }
    let (e, iris) = (hx(0x3A2208), hx(0x8a5a18));
    eyes(b, &[(-5, -1), (2, -1)], e, iris, Sz::Mid, face);
    mouth(b, face, -2, 4, &["E.E", ".E."], hx(0x8A4A18), -3, 4, e);
    blush(b, &[(-7, 3), (2, 3)], 0.62);
    for (k, p) in [("mouth", (-1.0, 6.0)), ("tail", (31.0, 13.0)), ("wing", (0.0, -6.0)), ("centre", (0.0, 0.0))] {
        b.set_anch(k, p);
    }
    b.glow = Some((0.0, 0.0, 8.0));
}

fn kite_small(b: &mut Buf, face: Face, carry: bool, t: f64) {
    let ph = wave(t, 2.2);
    let st: Vec<(f64, f64)> = (0..9)
        .map(|i| {
            let i = i as f64;
            (1.0 + i * 1.5, 6.0 + 0.8 * (i * 0.5 - ph).sin() * (i / 3.0).min(1.0))
        })
        .collect();
    line(b, &st, Mk::Str);
    leaf(b, st[5].0, st[5].1, 100.0, 2.4, 2.4, Mk::Bow, Shape::Leaf, 0, false);
    leaf(b, st[8].0, st[8].1, 100.0, 2.0, 2.2, Mk::Bow, Shape::Leaf, 0, false);
    field(b, -8.0, -3.0, 8.0, 6.0, |px_, py_| {
        let (dx, dy) = (px_, py_ - 5.0);
        let r = dx.hypot(dy);
        let th = dx.atan2(-dy).to_degrees();
        if th.abs() > 62.0 || r < 0.5 {
            return None;
        }
        let rr = 7.4 * (1.0 - 0.2 * (-(th / 9.0).powi(2)).exp());
        if r > rr {
            return None;
        }
        let n = nrm(th.to_radians().sin() * 0.3, -0.3, 0.9);
        Some((if r > rr - 1.0 { Mk::Paperd } else { Mk::Paper }, n, Tag::N))
    });
    if carry {
        line(b, &[(0.0, 6.0), (0.0, 7.0)], Mk::Str);
        seed_into(b, -1.0, 7.5, true);
    }
    let (e, iris) = (hx(0x3A2208), hx(0x8a5a18));
    eyes(b, &[(-3, 0), (1, 0)], e, iris, Sz::Small, face);
    blush(b, &[(-4, 2)], 0.45);
    for (k, p) in [("mouth", (-1.0, 3.0)), ("tail", (14.0, 6.0)), ("wing", (0.0, -3.0)), ("centre", (0.0, 0.0))] {
        b.set_anch(k, p);
    }
    b.glow = Some((0.0, 0.0, 5.0));
}

// ---- Puffwisp: a dandelion puff with golden feelers tipped in seed-umbrellas, and a feathery plume tail; a
// fluffy edge of tufts, seed-hairs radiating from its crown, barbs on the plume. At night it holds moonlight.
fn puff(b: &mut Buf, face: Face, carry: bool, small: bool, t: f64) {
    if small {
        return puff_small(b, face, carry, t);
    }
    let ph = wave(t, 2.0);
    // the plume, behind: tapering, rippling, barbed
    let pts: Vec<(f64, f64, f64)> = (0..12)
        .map(|i| {
            let f = i as f64 / 11.0;
            let i = i as f64;
            (
                5.0 + i * 1.5,
                -0.5 + 1.2 * (i * 0.55 - ph).sin() * (i / 3.0).min(1.0) - 4.5 * f.powf(2.2),
                (3.9 * (1.0 - f).powf(0.7) + 0.6) * (1.0 + 0.14 * (i * 1.9).sin()),
            )
        })
        .collect();
    tube(b, &pts, Mk::Fluff, |s, _ox, oy| {
        let sl = s * 20.0;
        if oy.abs() > 0.5 && (sl + oy.abs() * 3.0).rem_euclid(2.6) < 0.9 {
            return tg(if oy < 0.0 { Tag::Lt } else { Tag::Seam });
        }
        if oy > 0.55 { mt(Mk::Fluffd, Tag::N) } else { NT }
    });
    // feelers with seed-umbrellas, behind the head's top
    let sw = if tog(t, 0.6) { 1.0 } else { 0.0 };
    for (x0, x1, lean) in [(-4.0, -6.5, -1.0), (1.0, 2.5 + sw, 1.0)] {
        let ty = -12.0 - if lean > 0.0 { 1.0 } else { 0.0 };
        line(b, &[(x0, -7.0), (x0 + lean * 0.5, -10.0), (x1, ty)], Mk::Stalk);
        let tx = x1;
        for (ax, ay) in [(-2.0, -2.0), (-1.0, -2.0), (0.0, -3.0), (1.0, -2.0), (2.0, -2.0), (-1.0, -1.0), (1.0, -1.0), (0.0, -2.0)] {
            b.put(tx + ax, ty + ay, Mk::Pap, [ax * 0.4, -1.0, 0.6], if ay == -3.0 { Tag::Hi } else { Tag::N });
        }
    }
    // the puff: a ball with a lobed, fluffy edge and creases between its tufts
    field(b, -11.0, -10.0, 11.0, 10.0, |px_, py_| {
        let (dx, dy) = (px_, py_);
        let th = dy.atan2(dx);
        let r = (dx / 8.6).hypot(dy / 7.6);
        let lob = 0.09 * (7.0 * th + 0.5).sin() + 0.05 * (12.0 * th + 2.0).sin();
        let rr_ = 1.0 + lob;
        if r > rr_ {
            return None;
        }
        let rr = r / rr_;
        let n = nrm(dx / 8.6, dy / 7.6, (1.0 - rr * rr).max(0.0).sqrt() * 1.1);
        let mut tag = Tag::N;
        if rr > 0.55 && (7.0 * th + 0.5).sin() < -0.75 {
            tag = Tag::Seam;
        }
        if rr < 0.62 && dx < 2.5 && dy > -3.0 {
            return Some((Mk::Fluff, n, tag));
        }
        if (7.0 * th + 0.5).sin() > 0.6 && rr > 0.7 && dy < 0.0 {
            tag = Tag::Lt;
        }
        Some((Mk::Fluff, n, tag))
    });
    // seed-hairs radiating from its crown (no outline: they are finer than a line)
    for k in [-2.0, -1.0, 1.0, 2.0] {
        let a = (-90.0 + k * 26.0f64).to_radians();
        let r0 = 7.6 + 0.9;
        for j in 0..2 {
            let rr = r0 + j as f64 * 0.95;
            b.put(a.cos() * rr * 1.1, a.sin() * rr, Mk::Pap, [a.cos(), a.sin(), 0.5], if j == 1 { Tag::Hi } else { Tag::N });
        }
    }
    if carry {
        line(b, &[(-1.0, 7.0), (-1.0, 9.0)], Mk::Stalk);
        seed_into(b, -2.6, 9.0, false);
    }
    let (e, iris) = (hx(0x2A2440), hx(0x5a5088));
    eyes(b, &[(-4, -3), (-8, -3)], e, iris, Sz::Big, face);
    mouth(b, face, -6, 3, &["E.E", ".E."], hx(0x6A5070), -7, 3, e);
    blush(b, &[(-3, 2), (-9, 2)], 0.62);
    for (k, p) in [("mouth", (-6.0, 4.0)), ("tail", (24.0, -2.0)), ("wing", (0.0, -8.0)), ("centre", (0.0, 0.0))] {
        b.set_anch(k, p);
    }
    b.glow = Some((0.0, 0.0, 8.0));
}

fn puff_small(b: &mut Buf, face: Face, carry: bool, t: f64) {
    let ph = wave(t, 2.0);
    let pts: Vec<(f64, f64, f64)> = (0..7)
        .map(|i| {
            let i = i as f64;
            (3.0 + i * 1.4, 0.6 * (i * 0.6 - ph).sin() - i * 0.1, 2.0 * (1.0 - i / 7.0) + 0.4)
        })
        .collect();
    tube(b, &pts, Mk::Fluff, |_, _, oy| if oy > 0.4 { mt(Mk::Fluffd, Tag::N) } else { NT });
    line(b, &[(-2.0, -4.0), (-3.0, -6.0)], Mk::Stalk);
    line(b, &[(1.0, -4.0), (2.0, -6.0)], Mk::Stalk);
    for tx in [-3.0, 2.0] {
        for ax in [-1.0, 0.0, 1.0] {
            b.put(tx + ax, -7.0, Mk::Pap, [0.0, -1.0, 0.5], Tag::N);
        }
    }
    field(b, -6.0, -6.0, 6.0, 6.0, |px_, py_| {
        let th = py_.atan2(px_);
        let r = (px_ / 4.8).hypot(py_ / 4.2);
        let rr_ = 1.0 + 0.1 * (6.0 * th + 0.5).sin();
        if r > rr_ {
            return None;
        }
        let rr = r / rr_;
        Some((Mk::Fluff, nrm(px_ / 4.8, py_ / 4.2, (1.0 - rr * rr).max(0.0).sqrt() * 1.1), Tag::N))
    });
    if carry {
        seed_into(b, -1.5, 4.5, true);
    }
    let (e, iris) = (hx(0x2A2440), hx(0x5a5088));
    eyes(b, &[(-3, -1)], e, iris, Sz::Small, face);
    let on = |f: &[Face]| if f.contains(&face) { Fv::Tint(e, 0.0) } else { Fv::Col(e) };
    b.face.insert((-5, -1), on(&[Face::Blink, Face::Happy]));
    b.face.insert((-5, 0), on(&[Face::Blink, Face::Happy, Face::Down]));
    blush(b, &[(-3, 2)], 0.45);
    for (k, p) in [("mouth", (-4.0, 2.0)), ("tail", (12.0, -1.0)), ("wing", (0.0, -5.0)), ("centre", (0.0, 0.0))] {
        b.set_anch(k, p);
    }
    b.glow = Some((0.0, 0.0, 5.0));
}

fn build(look: usize, air: &Air, face: Face, carry: bool, small: bool) -> Buf {
    let mut b = Buf::default();
    let t = air.t;
    match look {
        MOCHI => mochi(&mut b, air, face, carry, small),
        NOODLE => noodle(&mut b, face, carry, small, t),
        ACORN => acorn(&mut b, air, face, carry, small),
        KITE => kite(&mut b, face, carry, small, t),
        _ => puff(&mut b, face, carry, small, t),
    }
    b
}

/// Where a look carries a named point, relative to its body centre (the look's own frame: facing left, so
/// x grows toward the tail). Names: "seed" (where the carried seed hangs), "tail" (where the trail is shed),
/// "mouth", "wing", "centre". Measured in a glide with the seed carried (what the scene uses).
pub fn anchor(look: usize, small: bool, name: &str) -> Option<(f32, f32)> {
    let b = build(look.min(N_LOOKS - 1), &Air::at(GLIDE), Face::Open, true, small);
    b.anch.iter().find(|a| a.0 == name).map(|a| (a.1.0 as f32, a.1.1 as f32))
}

// ---------------------------------------------------------------- shading, outline, face, blit: the sprouts' path
/// the same frontal light as sprout5 (`_l3(L, x, y, 0.95)`)
const LZ: f32 = 0.95;

/// Where a drawn look landed: its origin on screen, and whether it was mirrored.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // (where it was drawn, as the concept returns it; the scene places it itself)
pub struct Placed {
    pub x: i32,
    pub y: i32,
    pub flip: bool,
}
#[allow(dead_code)]
impl Placed {
    /// a point in the look's own frame, on the screen
    pub fn to_screen(self, lx: f32, ly: f32) -> (f32, f32) {
        if self.flip { ((self.x as f32) - lx - 1.0, self.y as f32 + ly) } else { (self.x as f32 + lx, self.y as f32 + ly) }
    }
}

/// Light and draw buffer `b` with its origin at (x, y); `d` = -1 faces left (as built), 1 mirrors it.
/// Exactly the sprouts' path: `ramp4` tones with the same thresholds, the same rim rule, one `Spr::outline`
/// with the same ink, k_dark and k_lit, then the face painted over. No extra glow, AA or inner lines.
#[allow(clippy::too_many_arguments)]
fn render<P: Paint + ?Sized>(
    b: &Buf,
    cv: &mut P,
    l: &Light,
    x: f32,
    y: f32,
    d: i32,
    mats: &[Mat; NM],
    hide: Option<&dyn Fn(i32, i32) -> bool>,
    alpha: f32,
    light: Option<(f32, f32)>,
) -> Placed {
    let (xi, yi) = (pyround(x as f64) as i32, pyround(y as f64) as i32);
    let flip = d > 0;
    let m = &l.m;
    let (lx, ly) = light.unwrap_or_else(|| l.dir2(xi as f32, yi as f32));
    let n3 = {
        let nn = (lx * lx + ly * ly + LZ * LZ).sqrt();
        [(lx / nn) as f64, (ly / nn) as f64, (LZ / nn) as f64]
    };
    // the screen light, and in the look's own frame
    let lxl = if flip { -n3[0] } else { n3[0] };
    let l3 = [lxl, n3[1], n3[2]];
    let night = m.night();
    // ramps and accents only for the materials this look uses
    let mut used = 0u64;
    for &(mk, _, _) in b.c.values() {
        used |= 1 << (mk as u8);
    }
    #[derive(Clone, Copy)]
    struct Ramp {
        r: [Rgb; 4],
        rib: Rgb,
        rim: Rgb,
        deep: Rgb,
    }
    let blank = Ramp { r: [BLACK; 4], rib: BLACK, rim: BLACK, deep: BLACK };
    let mut ramps = [blank; NM];
    let rim_mix = mix(m.key, WHITE, 0.45);
    for k in 0..NM {
        if used & (1 << k) == 0 {
            continue;
        }
        let mt_ = &mats[k];
        let r = l.ramp4(mt_.base);
        // a leaf's midrib and veins: the sprout leaf's rib tone
        let rib = l.tone(if mt_.trans != 0.0 { mix(mt_.base, hx(0x3B6D11), 0.6) } else { mix(mt_.base, BLACK, 0.36) }, 0.5, None);
        let rim = mix(r[2], rim_mix, if !night { 0.55 } else { 0.3 });
        let deep = mix(r[0], INK, 0.35); // the one deeper accent tone inside the shapes
        ramps[k] = Ramp { r, rib, rim, deep };
    }
    let mut col: FxMap<(i32, i32), (Rgb, u8)> = FxMap::default();
    col.reserve(b.c.len());
    for (&(px_, py_), &(mk, n, tag)) in b.c.iter() {
        let mm = &mats[mk as usize];
        let rp = &ramps[mk as usize];
        let [sh, md, lt, hi] = rp.r;
        let mut diff = n[0] * l3[0] + n[1] * l3[1] + n[2] * l3[2];
        if mm.flat {
            diff = 0.62 + 0.3 * diff;
        }
        let mut idx: usize = if mm.trans != 0.0 {
            if diff >= 0.5 { 2 } else { 1 } // leaves are two-tone, like the sprouts' leaves
        } else if diff < 0.18 {
            0
        } else if diff < 0.6 {
            1
        } else {
            2
        };
        if matches!(tag, Tag::Seam | Tag::Dark | Tag::Knot) {
            idx = idx.saturating_sub(1);
        }
        let mut c = [sh, md, lt][idx];
        if tag == Tag::Seam {
            // plates, scales, the cap's weave, tufts: a touch deeper than a plain step
            c = mix(c, rp.deep, 0.2);
        }
        match tag {
            Tag::Hi => c = hi,
            Tag::Lt => c = lt,
            Tag::Sh => c = sh,
            Tag::Rib | Tag::Vein => c = rp.rib,
            Tag::Spar => c = mix(c, sh, 0.5), // the kite's frame, seen through the paper
            _ => {}
        }
        // the sprouts' backlit leaf tips: the low sun glows through the edge of a leaf that faces it
        if mm.trans != 0.0 && tag == Tag::Edge && m.backlit > 0.3 {
            let fac = (n[0] * l3[0] + n[1] * l3[1] + 0.3).clamp(0.0, 1.0) as f32;
            c = mix(c, mix(lt, m.key, 0.5), 0.4 * fac * m.backlit);
        }
        // a lantern part (as at 1x: the kite's paper, the wisp's moonlight)
        if night
            && let Some(g) = mm.glow
            && mm.glow_k != 0.0
        {
            c = mix(c, g, mm.glow_k);
        }
        col.insert((px_, py_), (c, idx as u8));
    }
    // the rim: sprout5's rule, on the silhouette's light side, over mid and light tones
    let sx_ = if lxl > 0.0 { 1 } else { -1 };
    let keys: Vec<(i32, i32)> = col.keys().copied().collect();
    for k in keys {
        let (mk, _, tag) = b.c[&k];
        if !mats[mk as usize].rim || b.c.contains_key(&(k.0 + sx_, k.1)) {
            continue;
        }
        let e = col.get_mut(&k).expect("key from col");
        if e.1 >= 1 && !matches!(tag, Tag::Hi | Tag::Rib | Tag::Vein) {
            e.0 = ramps[mk as usize].rim;
        }
    }
    // to screen, as a sprite: one outline round the whole silhouette, the face over it
    let mut s = Spr::new();
    s.px.reserve(col.len() * 2);
    s.solid.reserve(col.len() * 2);
    let tx = |x: i32| if flip { xi - x - 1 } else { xi + x };
    for (&(x, y), &(c, _)) in col.iter() {
        s.p(tx(x) as f32, (yi + y) as f32, c); // every part is solid: one outline round the whole silhouette
    }
    s.outline(n3[0] as f32, n3[1] as f32, INK, 0.78, 0.42);
    let catch = mix(WHITE, m.sky[3], 0.2); // sprout5's catchlight
    for (&(x, y), v) in b.face.iter() {
        let Some(&(under, _)) = col.get(&(x, y)) else { continue }; // the face lives inside the silhouette
        let c = match *v {
            Fv::W => catch,
            Fv::W2 => mix(catch, m.sky[1], 0.45),
            Fv::Blush(k) => mix(under, mix(BLUSH, m.key, 0.1), k),
            Fv::Tint(c, k) => mix(under, c, k),
            Fv::Col(c) => mix(c, m.amb, 0.1), // sprout5: E = mix(EYE, M.amb, 0.1)
        };
        s.over(tx(x) as f32, (yi + y) as f32, c);
    }
    match hide {
        Some(h) => s.blit_hidden(cv, 0, 0, alpha, h),
        None => s.blit_at(cv, 0, 0, None, alpha),
    }
    Placed { x: xi, y: yi, flip }
}

/// A stepped glow: three crisp rings of light (no blur), like the crown's fruit at night.
pub fn halo<P: Paint + ?Sized>(cv: &mut P, x: f32, y: f32, r: f32, c: Rgb, a: f32) {
    for yy in ((y - r) as i32 - 1)..((y + r) as i32 + 2) {
        for xx in ((x - r) as i32 - 1)..((x + r) as i32 + 2) {
            let dd = (xx as f32 + 0.5 - x).hypot((yy as f32 + 0.5 - y) * 1.1) / r;
            if dd < 1.0 {
                let k = if dd < 0.4 {
                    1.0
                } else if dd < 0.7 {
                    0.6
                } else {
                    0.3
                };
                cv.pa(xx as f32, yy as f32, c, a * k);
            }
        }
    }
}

// ---------------------------------------------------------------- one frame of the wyrm
/// Draw look `look` at (x, y) (its body's centre) at the moment `air`. `d` = -1 faces left (as built), 1
/// mirrors it. `hide(x, y)` hides screen pixels (behind
/// the crown). Returns where it landed. At night: the carried seed's honey halo, the kite's paper lantern and
/// the Puffwisp's moonlight, nothing else; no glow by day.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(not(test), allow(dead_code))] // (the scene draws baked poses: `baked`, `halos`)
pub fn wyrm<P: Paint + ?Sized>(
    cv: &mut P,
    l: &Light,
    x: f32,
    y: f32,
    air: &Air,
    look: usize,
    d: i32,
    small: bool,
    face: Face,
    carry: bool,
    hide: Option<&dyn Fn(i32, i32) -> bool>,
    alpha: f32,
) -> Placed {
    wyrm_lit(cv, l, x, y, air, look, d, small, face, carry, hide, alpha, None)
}

/// `wyrm` with the light direction overridden (a unit screen vector toward the key light), as the
/// concept's sheets do; otherwise the direction is the rig's at (x, y).
#[allow(clippy::too_many_arguments)]
#[cfg_attr(not(test), allow(dead_code))]
pub fn wyrm_lit<P: Paint + ?Sized>(
    cv: &mut P,
    l: &Light,
    x: f32,
    y: f32,
    air: &Air,
    look: usize,
    d: i32,
    small: bool,
    face: Face,
    carry: bool,
    hide: Option<&dyn Fn(i32, i32) -> bool>,
    alpha: f32,
    light: Option<(f32, f32)>,
) -> Placed {
    let look = look.min(N_LOOKS - 1);
    let b = build(look, air, face, carry, small);
    let mats = mats_for(look);
    if l.m.night() {
        // no glow of its own beyond what carries meaning, at rootop's 1x strength: the carried seed's honey halo,
        // and the kite's lantern paper and the wisp's moonlight. The sprouts get nothing more.
        if carry && let Some(&(_, sa)) = b.anch.iter().find(|a| a.0 == "seed") {
            let (sax, say) = (sa.0 as f32, sa.1 as f32);
            halo(cv, (if d > 0 { x - sax - 1.0 } else { x + sax }) + 0.5, y + say + 0.5, 4.0, HONEY, 0.12 * alpha);
        }
        if (look == KITE || look == PUFF)
            && let Some((gx, gy, r)) = b.glow
        {
            let c = if look == KITE { hx(0xF5B84E) } else { hx(0xC8D4F0) };
            let (gx, gy, r) = (gx as f32, gy as f32, r as f32);
            for (rr, a) in [(r * 1.7, 0.07), (r * 1.15, 0.07)] {
                halo(cv, if d > 0 { x - gx } else { x + gx }, y + gy, rr, c, a * alpha);
            }
        }
    }
    render(&b, cv, l, x, y, d, &mats, hide, alpha, light)
}

// ---------------------------------------------------------------- the seed drop: each look's own parachute
/// The parachute above a seed at (0, 0): `k` = how far it has opened (0 folded .. 1 open), `tilt` -1/0/1 (a held
/// pose that leans with the sway). Each look lets its seed go its own way.
fn chute_into(b: &mut Buf, look: usize, k: f64, tilt: i32, t: f64, small: bool) {
    let s = if small { 0.6 } else { 1.0 };
    if k <= 0.05 {
        return;
    }
    let tl = tilt as f64;
    match look {
        MOCHI => {
            // the seed's two leaves open into a canopy, like a sprout's first pair
            let sp = 18.0 + 62.0 * k;
            line(b, &[(0.0, -1.0), (0.0, -3.0)], Mk::Twig);
            leaf(b, 0.2, -3.2, 90.0 + sp + 8.0 * tl, 6.0 * s, 4.0 * s, Mk::Leaf, Shape::Leaf, 1, true);
            leaf(b, 0.8, -3.2, 90.0 - sp + 8.0 * tl, 6.0 * s, 4.0 * s, Mk::Leaf, Shape::Leaf, 1, true);
        }
        NOODLE => {
            // a cherry petal held by a thread
            let sp = 18.0 + 58.0 * k;
            line(b, &[(0.0, -1.0), (0.0, -3.0)], Mk::Whisk);
            leaf(b, 0.2, -3.2, 90.0 + sp + 8.0 * tl, 5.4 * s, 4.6 * s, Mk::Petal, Shape::Round, 0, false);
            leaf(b, 0.8, -3.2, 90.0 - sp + 8.0 * tl, 5.4 * s, 4.6 * s, Mk::Petal, Shape::Round, 0, false);
        }
        ACORN => {
            // a maple key that spins: its wing sweeps through poses held 0.27 s
            let ph = ((t / 0.27).floor() as i64).rem_euclid(4) as usize;
            let ang = [60.0, 90.0, 120.0, 90.0][ph];
            let wd = [3.4, 1.6, 3.4, 1.6][ph];
            leaf(b, 0.5, -0.5, ang, 9.0 * s * (0.5 + 0.5 * k), wd * s, Mk::Wing, Shape::Samara, 0, true);
        }
        KITE => {
            // a little ginkgo leaf for a canopy, on a short string
            line(b, &[(0.0, -1.0), (0.0, -3.0)], Mk::Str);
            field(b, -8.0, -10.0, 9.0, -2.0, |px_, py_| {
                let (dx, dy) = (px_ - 0.5, py_ + 2.6);
                let r = dx.hypot(dy);
                let th = dx.atan2(-dy).to_degrees() - 10.0 * tl;
                let rr = (3.0 + 3.6 * k) * s * (1.0 - 0.22 * (-(th / 8.0).powi(2)).exp());
                if th.abs() > 62.0 || r > rr || r < 0.5 {
                    return None;
                }
                Some((if r > rr - 1.0 { Mk::Paperd } else { Mk::Paper }, nrm(th.to_radians().sin() * 0.3, -0.3, 0.9), Tag::N))
            });
        }
        _ => {
            // a dandelion's own umbrella of seed-hairs
            line(b, &[(0.0, -1.0), (0.0, -4.0)], Mk::Stalk);
            let n = 7;
            for i in 0..n {
                let a = (-90.0 + (i as f64 - (n - 1) as f64 / 2.0) * (12.0 + 14.0 * k) + 6.0 * tl).to_radians();
                for j in 1..=((2.0 + 3.0 * k * s) as i32) {
                    let j = j as f64;
                    b.put(0.5 + a.cos() * j, -4.5 + a.sin() * j, Mk::Pap, [0.0, -1.0, 0.6], if j > 2.0 { Tag::Hi } else { Tag::N });
                }
            }
        }
    }
}

/// The dropped seed at (x, y) (its top-left) under its parachute, opened `k` (0..1); `tilt` -1/0/1, `t` the
/// seconds since it let go (the maple key's spin). At night: the seed's honey halo.
#[allow(clippy::too_many_arguments)]
pub fn seed_drop<P: Paint + ?Sized>(cv: &mut P, l: &Light, look: usize, x: f32, y: f32, k: f32, tilt: i32, t: f64, small: bool, alpha: f32) -> Placed {
    let look = look.min(N_LOOKS - 1);
    let mut b = Buf::default();
    chute_into(&mut b, look, k as f64, tilt, t, small);
    seed_into(&mut b, if small { -0.5 } else { -1.0 }, 0.0, small);
    let mats = mats_for(look);
    if l.m.night() {
        // the seed's honey glow, as at 1x
        halo(cv, x + 1.0, y + 3.0, 4.0, HONEY, 0.12 * alpha);
    }
    render(&b, cv, l, x, y, -1, &mats, None, alpha, None)
}

/// A seed's fall: it picks up speed to a terminal one under a pixel a frame (it drifts rather than drops),
/// sways on its chute less and less, lands on the ground line, and the chute folds.
#[derive(Clone, Copy, Debug)]
pub struct Fall {
    pub x0: f32,
    pub y0: f32,
    pub ground: f32,
    /// seconds from letting go to touching the ground
    pub time: f64,
}
impl Fall {
    const EASE: f64 = 0.6;
    /// A fall at 9.6 px/s (0.6 px a frame at 16 fps; smaller steps at a higher frame rate).
    pub fn new(x0: f32, y0: f32, ground: f32) -> Fall {
        Fall::with_speed(x0, y0, ground, 9.6)
    }
    pub fn with_speed(x0: f32, y0: f32, ground: f32, v: f32) -> Fall {
        let v = v as f64;
        Fall { x0, y0, ground, time: ((ground - y0) as f64).max(0.0) / v + Self::EASE }
    }
    fn d(&self, t: f64) -> f64 {
        t - Self::EASE * (1.0 - (-t / Self::EASE).exp())
    }
    /// `(x, y, chute open, tilt pose, landed for)` at `dt` s after letting go. The tilt (-1, 0, 1) is a pose held
    /// for a good part of the 2.8 s sway; "landed for" is negative while it is still falling.
    pub fn at(&self, dt: f64) -> (f32, f32, f32, i32, f32) {
        let k = (self.d(dt.min(self.time)) / self.d(self.time).max(1e-3)).min(1.0);
        let y = self.y0 as f64 + (self.ground - self.y0) as f64 * k;
        let left = (1.0 - dt / self.time).max(0.0);
        let sway = (dt * 2.0 * PI / 2.8).sin() * 2.2 * left;
        let cv_ = (dt * 2.0 * PI / 2.8).cos();
        // the chute leans against its swing: three poses, each held for a good part of the 2.8 s sway
        let tilt = if left < 0.15 || cv_.abs() < 0.4 {
            0
        } else if cv_ > 0.0 {
            -1
        } else {
            1
        };
        let after = dt - self.time;
        let opened = smooth(0.0, 0.5, dt) * (1.0 - smooth(0.0, 0.45, after));
        (self.x0 + sway as f32, y as f32, opened as f32, tilt, after as f32)
    }
}

/// Where it lands: a ring of light opens and fades in 0.7 s (colour only, nothing moves fast).
pub fn land_ring<P: Paint + ?Sized>(cv: &mut P, x: f32, y: f32, after: f32, alpha: f32) {
    let wr = after / 0.7;
    if !(0.0..1.0).contains(&wr) {
        return;
    }
    let r = 1.5 + wr * 6.0;
    for q in 0..16 {
        let a = q as f32 / 16.0 * std::f32::consts::TAU;
        cv.pa(x + 0.5 + a.cos() * r, y + 0.5 + a.sin() * r * 0.45, HONEY, 0.55 * (1.0 - wr) * alpha);
    }
}

// ---------------------------------------------------------------- the trail: motes that drift off behind it
/// day colours (light, dark), night colour, size
struct TrailLook {
    light: Rgb,
    dark: Rgb,
    night: Rgb,
    kind: u8, // 0 fleck, 1 petal, 2 fluff
}
fn trail_look(look: usize) -> TrailLook {
    let (light, dark, night, kind) = match look {
        MOCHI => (hx(0xD8EE8A), hx(0x8CC152), FIREFLY, 0),
        NOODLE => (hx(0xFBD6E0), hx(0xE8A0B4), hx(0xFFD0DC), 1),
        ACORN => (hx(0xE8A060), hx(0xB8683A), HONEY, 0),
        KITE => (hx(0xFAD860), hx(0xE0A830), hx(0xFFD06A), 0),
        _ => (hx(0xFFFDF6), hx(0xD8D2E4), hx(0xD8E2FF), 2),
    };
    TrailLook { light, dark, night, kind }
}
pub const TRAIL_PERIOD: f64 = 0.32;
pub const TRAIL_LIFE: f64 = 3.0;

/// `trail_with` at the default clock: a mote every 0.32 s, living 3 s.
#[allow(clippy::too_many_arguments)]
pub fn trail<P: Paint + ?Sized>(
    cv: &mut P,
    l: &Light,
    look: usize,
    path: &dyn Fn(f64) -> Option<(f32, f32)>,
    t: f64,
    small: bool,
    hide: Option<&dyn Fn(i32, i32) -> bool>,
    alpha: f32,
) {
    trail_with(cv, l, look, path, t, TRAIL_PERIOD, TRAIL_LIFE, small, hide, alpha)
}

/// Motes spawned on a fixed clock at the emitter's place on the flight path (`path(t)` -> (x, y) or None); each
/// drifts down and back under a few px a second, fades in over 0.35 s and out over its last half. Variety comes
/// from a hash of the mote's index, so nothing is random from frame to frame.
#[allow(clippy::too_many_arguments)]
pub fn trail_with<P: Paint + ?Sized>(
    cv: &mut P,
    l: &Light,
    look: usize,
    path: &dyn Fn(f64) -> Option<(f32, f32)>,
    t: f64,
    period: f64,
    life: f64,
    small: bool,
    hide: Option<&dyn Fn(i32, i32) -> bool>,
    alpha: f32,
) {
    let tl = trail_look(look.min(N_LOOKS - 1));
    let life = if small { life * 0.7 } else { life };
    let k1 = (t / period).floor() as i64;
    let k0 = ((t - life) / period).floor() as i64;
    let night = l.m.night();
    for k in k0..=k1 {
        let tk = k as f64 * period;
        let age = t - tk;
        if !(0.0..=life).contains(&age) {
            continue;
        }
        let Some(p0) = path(tk) else { continue };
        let kf = k as f64;
        let (h1, h2, h3) = (hs64(kf, 1.3), hs64(kf, 2.7), hs64(kf, 4.1));
        if h3 < 0.35 {
            continue; // not every tick drops a mote: an uneven, natural spacing
        }
        let u = age / life;
        let x = p0.0 as f64 + (h1 - 0.5) * 5.0 + 3.0 * age + 1.4 * (age * 1.7 + h2 * 6.0).sin();
        let y = p0.1 as f64 + (h2 - 0.3) * 4.0 + 4.2 * age;
        let a = smooth(0.0, 0.35, age) * (1.0 - smooth(0.45, 1.0, u)) * alpha as f64 * if !small { 0.8 } else { 0.65 };
        if a <= 0.01 {
            continue;
        }
        let (x, y) = (pyround(x) as i32, pyround(y) as i32);
        if hide.is_some_and(|h| h(x, y)) {
            continue;
        }
        let a = a as f32;
        if night {
            cv.pa(x as f32, y as f32, tl.night, a * 0.8);
            continue;
        }
        let lt = mix(l.shade(tl.light, 0.95, 1.0, 1.0), tl.light, 0.5);
        let dk = mix(l.shade(tl.dark, 0.5, 1.0, 1.0), tl.dark, 0.5);
        let flip = ((age + h2) / 0.4).floor() as i64 % 2 == 1; // it tumbles between two poses held 0.4 s
        let pts: &[(i32, i32, Rgb)] = match tl.kind {
            1 => {
                if flip {
                    &[(0, 0, lt), (1, 0, dk)]
                } else {
                    &[(0, 0, lt), (0, 1, dk)]
                }
            }
            2 => &[(0, 0, lt), (-1, -1, lt), (1, -1, lt), (0, 1, dk)],
            _ => {
                if h1 > 0.5 {
                    &[(0, 0, lt), (1, 1, dk)]
                } else {
                    &[(0, 0, lt)]
                }
            }
        };
        for &(ox, oy, c) in pts {
            let k = if tl.kind == 2 && (ox != 0 || oy < 0) { 0.7 } else { 1.0 };
            cv.pa((x + ox) as f32, (y + oy) as f32, c, a * k);
        }
    }
}

// ---------------------------------------------------------------- baking (the scene's per-frame path)
/// A paint target that records what is painted (opaque pixels only), for baking a pose.
struct Rec(Vec<(i32, i32, Rgb)>);
impl Paint for Rec {
    fn w(&self) -> i32 {
        i32::MAX / 4
    }
    fn h(&self) -> i32 {
        i32::MAX / 4
    }
    fn ok(&self, _x: i32, _y: i32) -> bool {
        true
    }
    fn put(&mut self, x: i32, y: i32, c: Rgb) {
        self.0.push((x, y, c));
    }
    fn read(&self, _x: i32, _y: i32) -> Rgb {
        [0.0; 3]
    }
}

/// One pose of the wyrm as pixels relative to its origin (as `wyrm` paints it at (0, 0)), lit
/// from `light` (the key light's direction). The night halos are not in it: see `halos`.
#[allow(clippy::too_many_arguments)]
pub fn baked(l: &Light, air: &Air, look: usize, d: i32, small: bool, face: Face, carry: bool, light: (f32, f32)) -> Vec<(i32, i32, Rgb)> {
    let look = look.min(N_LOOKS - 1);
    let b = build(look, air, face, carry, small);
    let mats = mats_for(look);
    let mut rec = Rec(vec![]);
    render(&b, &mut rec, l, 0.0, 0.0, d, &mats, None, 1.0, Some(light));
    rec.0
}

/// The night glows that carry meaning (the carried seed's halo, the kite's paper, the wisp's
/// moonlight), drawn live over what is behind (`wyrm` draws these itself).
#[allow(clippy::too_many_arguments)]
pub fn halos<P: Paint + ?Sized>(cv: &mut P, l: &Light, x: f32, y: f32, look: usize, d: i32, small: bool, carry: bool, alpha: f32) {
    if !l.m.night() {
        return;
    }
    let look = look.min(N_LOOKS - 1);
    let b = build(look, &Air::at(GLIDE), Face::Open, carry, small);
    if carry && let Some(&(_, sa)) = b.anch.iter().find(|a| a.0 == "seed") {
        let (sax, say) = (sa.0 as f32, sa.1 as f32);
        halo(cv, (if d > 0 { x - sax - 1.0 } else { x + sax }) + 0.5, y + say + 0.5, 4.0, HONEY, 0.12 * alpha);
    }
    if (look == KITE || look == PUFF)
        && let Some((gx, gy, r)) = b.glow
    {
        let c = if look == KITE { hx(0xF5B84E) } else { hx(0xC8D4F0) };
        let (gx, gy, r) = (gx as f32, gy as f32, r as f32);
        for (rr, a) in [(r * 1.7, 0.07), (r * 1.15, 0.07)] {
            halo(cv, if d > 0 { x - gx } else { x + gx }, y + gy, rr, c, a * alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::px::{BufF, Mood};
    use super::*;

    /// the three rigs of the concept sheets: golden hour (`LOOKS5["island"]`), noon (`"island_day"`), night
    pub(super) fn rig(which: usize) -> Mood {
        let g = |v: u32| hx(v);
        let none = [BLACK; 5];
        match which {
            0 => Mood {
                sky: [g(0x283a7c), g(0x6458a8), g(0xe48c9c), g(0xffd2a4)],
                key: g(0xffc890),
                key_k: 1.35,
                amb: g(0x6a70c4),
                amb_k: 0.62,
                haze: g(0xf6c4b4),
                sun: (0.26, 0.8),
                bloom: 0.55,
                rays: 0.1,
                backlit: 0.9,
                mist: 0.0,
                night: 0.0,
                cloud_lit: g(0xffe0c4),
                cloud_dark: g(0x9a8ac8),
                grade: [g(0x1e1c50), g(0x4a2e72), g(0xb4587a), g(0xf2a070), g(0xffdca6)],
                grade_k: 0.3,
                heat: 0.0,
                snow: 0.0,
            },
            1 => Mood {
                sky: [g(0x2f6fd0), g(0x5a98e2), g(0x9cc8f0), g(0xdff0fb)],
                key: g(0xfff1d6),
                key_k: 1.15,
                amb: g(0x86a8e0),
                amb_k: 0.62,
                haze: g(0xd2e6f6),
                sun: (0.3, 0.3),
                bloom: 0.18,
                rays: 0.0,
                backlit: 0.3,
                mist: 0.0,
                night: 0.0,
                cloud_lit: g(0xffffff),
                cloud_dark: g(0xa8bce0),
                grade: none,
                grade_k: 0.0,
                heat: 0.0,
                snow: 0.0,
            },
            _ => Mood {
                sky: [g(0x050818), g(0x0e1838), g(0x1c2c5c), g(0x30406e)],
                key: g(0xa6bcff),
                key_k: 0.5,
                amb: g(0x23325e),
                amb_k: 0.62,
                haze: g(0x2c3e6c),
                sun: (0.22, 0.28),
                bloom: 0.22,
                rays: 0.02,
                backlit: 0.35,
                mist: 0.0,
                night: 1.0,
                cloud_lit: g(0x7a8ac4),
                cloud_dark: g(0x222c58),
                grade: none,
                grade_k: 0.0,
                heat: 0.0,
                snow: 0.0,
            },
        }
    }

    enum Cell {
        Body { t: f64, face: Face, carry: bool, small: bool },
        Seed { k: f32, tilt: i32, t: f64, small: bool },
    }
    fn cells() -> Vec<Cell> {
        use Cell::*;
        let b = |t, face, carry, small| Body { t, face, carry, small };
        // a whole beat, then the glide after it
        let mut v: Vec<Cell> = (0..8).map(|i| b(0.92 * i as f64 / 8.0 + 0.92, Face::Open, true, false)).collect();
        v.push(b(GLIDE, Face::Down, true, false));
        v.push(b(GLIDE, Face::Happy, false, false));
        v.push(b(1.2, Face::Open, true, true));
        v.push(b(GLIDE, Face::Open, true, true));
        v.push(Seed { k: 0.2, tilt: 0, t: 0.0, small: false });
        v.push(Seed { k: 1.0, tilt: -1, t: 0.2, small: false });
        v.push(Seed { k: 1.0, tilt: 1, t: 0.4, small: false });
        v.push(Seed { k: 0.6, tilt: 0, t: 0.6, small: false });
        v.push(Seed { k: 1.0, tilt: 1, t: 0.4, small: true });
        v
    }
    const CW: i32 = 72;
    const CH: i32 = 56;
    const OFF: [(f32, f32); 5] = [(-3.0, 1.0), (-14.0, 2.0), (-1.0, 0.0), (-12.0, -2.0), (-7.0, 0.0)];
    const SOFF: [(f32, f32); 5] = [(-2.0, 1.0), (-6.0, 0.0), (0.0, 0.0), (-4.0, -1.0), (-3.0, 0.0)];

    /// the contact sheet: three rigs x five looks, one row each, 17 cells a row
    pub(super) fn sheet() -> BufF {
        let cs = cells();
        let mut cv = BufF::new(CW * cs.len() as i32, CH * 15);
        for mood in 0..3 {
            let m = rig(mood);
            let l = Light::new(m, 960.0, 300.0);
            let light = l.dir2(430.0, 100.0);
            let bg = mix(m.sky[1], m.sky[2], 0.5);
            for look in 0..N_LOOKS {
                let row = (mood * N_LOOKS + look) as i32;
                for (i, c) in cs.iter().enumerate() {
                    let (x0, y0) = (i as i32 * CW, row * CH);
                    for y in 0..CH {
                        for x in 0..CW {
                            cv.put(x0 + x, y0 + y, bg);
                        }
                    }
                    let (cx, cy) = ((x0 + CW / 2) as f32, (y0 + CH / 2) as f32);
                    // a clipped sub-canvas keeps a cell's glow out of its neighbours
                    let mut sub = BufF::new(CW, CH);
                    for y in 0..CH {
                        for x in 0..CW {
                            sub.put(x, y, bg);
                        }
                    }
                    let (lx, ly) = (cx - x0 as f32, cy - y0 as f32);
                    match *c {
                        Cell::Body { t, face, carry, small } => {
                            let (ox, oy) = if small { SOFF[look] } else { OFF[look] };
                            wyrm_lit(&mut sub, &l, lx + ox, ly + oy, &Air::at(t), look, -1, small, face, carry, None, 1.0, Some(light));
                        }
                        Cell::Seed { k, tilt, t, small } => {
                            seed_drop(&mut sub, &l, look, (lx - 1.0).round(), (ly + 2.0).round(), k, tilt, t, small, 1.0);
                        }
                    }
                    for y in 0..CH {
                        for x in 0..CW {
                            cv.put(x0 + x, y0 + y, sub.read(x, y));
                        }
                    }
                }
            }
        }
        cv
    }

    /// the concept's motion check: at 16, 30 and 60 fps the seed steps at most 1 px a frame, a mote's drift is
    /// well under 1 px
    #[test]
    fn motion_is_smooth_at_every_frame_rate() {
        for fps in [16.0f64, 30.0, 60.0] {
            for ground in [140.0f32, 300.0] {
                let f = Fall::new(400.0, 100.0, ground);
                let n = (60.0 * fps) as usize;
                let mut worst = 0.0f32;
                for i in 1..n {
                    let (t, t0) = (i as f64 / fps, (i - 1) as f64 / fps);
                    let (a, b) = (f.at(t), f.at(t0));
                    let (ax, ay, bx, by) = (rnd_i(a.0), rnd_i(a.1), rnd_i(b.0), rnd_i(b.1));
                    worst = worst.max(((ax - bx).abs()).max((ay - by).abs()) as f32);
                }
                assert!(worst <= 1.0, "seed steps {worst} px at {fps} fps");
            }
            let mote = |a: f64| (3.0 * a + 1.4 * (a * 1.7).sin(), 4.2 * a);
            let mut worst = 0.0f64;
            for i in 0..(60.0 * fps) as usize {
                let t = i as f64 / fps;
                let (age, age0) = (t % 3.0, ((t % 3.0) - 1.0 / fps).max(0.0));
                worst = worst.max((mote(age).0 - mote(age0).0).abs()).max((mote(age).1 - mote(age0).1).abs());
            }
            assert!(worst < 0.6, "mote drift {worst} at {fps} fps");
        }
    }
    fn rnd_i(v: f32) -> i32 {
        (v as f64).round_ties_even() as i32
    }

    /// The flight is one continuous motion: at 16 fps no more than a pixel a frame for the body,
    /// and the wings sweep, also into and out of every glide (the downstroke is quicker than the
    /// recovery).
    #[test]
    fn the_stroke_never_jumps() {
        let dt = 1.0 / 16.0;
        let (mut body, mut arm) = (0.0f64, 0.0f64);
        let (mut down, mut up) = (0, 0);
        for i in 0..(40.0 / dt) as usize {
            let (a, b) = (i as f64 * dt, (i + 1) as f64 * dt);
            body = body.max((heave(b) - heave(a)).abs());
            let (p, q) = (Air::at(a).wing(true), Air::at(b).wing(true));
            arm = arm.max((p.arm - q.arm).abs()).max((p.hand_sw - q.hand_sw).abs());
            if (q.arm - p.arm).abs() > 4.0 {
                if q.arm < p.arm { down += 1 } else { up += 1 }
            }
        }
        assert!(body <= 1.0, "the body steps {body:.2} px");
        assert!(arm <= 45.0, "a wing steps {arm:.0} degrees");
        assert!(up > down * 5 / 4, "the recovery ({up} frames) is slower than the downstroke ({down})");
    }

    #[test]
    fn pure_inside_silhouette_and_anchored() {
        for look in 0..N_LOOKS {
            for small in [false, true] {
                let l = Light::new(rig(0), 960.0, 300.0);
                let draw = || {
                    let mut cv = BufF::new(80, 60);
                    wyrm(&mut cv, &l, 40.0, 30.0, &Air::at(1.3), look, -1, small, Face::Happy, true, None, 1.0);
                    cv.px
                };
                assert_eq!(draw(), draw(), "look {look} is not a pure function");
                assert!(anchor(look, small, "seed").is_some() && anchor(look, small, "tail").is_some());
            }
        }
    }

    #[test]
    fn trail_is_pure_and_hides() {
        let l = Light::new(rig(0), 960.0, 300.0);
        let path = |t: f64| Some((200.0 - 20.0 * t as f32, 50.0));
        let draw = |hide: Option<&dyn Fn(i32, i32) -> bool>| {
            let mut cv = BufF::new(400, 120);
            trail(&mut cv, &l, 0, &path, 6.0, false, hide, 1.0);
            cv.px
        };
        assert_eq!(draw(None), draw(None));
        assert!(draw(None) != BufF::new(400, 120).px);
        assert!(draw(Some(&|_, _| true)) == BufF::new(400, 120).px);
    }

    /// The Mochi's flight as a filmstrip (ignored): `WYRM_SHEET_DIR=dir [WYRM_FROM=s WYRM_STEP=s
    /// WYRM_PITCH=p WYRM_ROLL=deg] cargo test --release wyrm_strip -- --ignored`
    #[test]
    #[ignore]
    fn wyrm_strip() {
        let num = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        let (n, per) = (48, 12);
        let mut cv = BufF::new(64 * per, 56 * (n / per));
        let l = Light::new(rig(num("WYRM_RIG", 1.0) as usize), 960.0, 300.0);
        let bg = mix(l.m.sky[1], l.m.sky[2], 0.5);
        cv.px.fill(bg);
        for i in 0..n {
            let air = Air { t: num("WYRM_FROM", 0.0) + i as f64 * num("WYRM_STEP", 1.0 / 16.0), pitch: num("WYRM_PITCH", 0.0), roll: num("WYRM_ROLL", 0.0) };
            let (x, y) = ((i % per * 64 + 28) as f32, (i / per * 56 + 30) as f32);
            wyrm_lit(&mut cv, &l, x, y, &air, MOCHI, -1, false, Face::Open, true, None, 1.0, Some((-0.5, -0.8)));
        }
        let mut out = format!("P6\n{} {}\n255\n", cv.w, cv.h).into_bytes();
        out.extend(cv.px.iter().flat_map(|p| p.map(|c| c.clamp(0.0, 255.0).round() as u8)));
        let dir = std::env::var("WYRM_SHEET_DIR").unwrap_or_else(|_| "/tmp".into());
        std::fs::write(format!("{dir}/wyrm_strip.ppm"), out).unwrap();
    }

    #[test]
    #[ignore]
    fn contact_sheet() {
        let cv = sheet();
        let mut out = format!("P6\n{} {}\n255\n", cv.w, cv.h).into_bytes();
        for p in &cv.px {
            for c in p {
                out.push(c.clamp(0.0, 255.0).round() as u8);
            }
        }
        let dir = std::env::var("WYRM_SHEET_DIR").unwrap_or_else(|_| "/tmp".into());
        std::fs::write(format!("{dir}/wyrm_rust.ppm"), out).unwrap();
    }
}
