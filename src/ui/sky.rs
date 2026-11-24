//! SKY channel: the floating CPU thermometer ("the dock") and the sky events.
//!
//! The dock floats in the gap left of the crown (x = crown_x0 − 8, y 1..13, a 1-px bob), or in
//! the top-left corner when the garden is too narrow. Sky events fly a lane that hugs the crown's
//! underside near the tree, passes under the dock and rises to y 7..12 over the beds.
use super::canvas::Canvas;
use super::color::*;
use super::tree::{Mood, NIGHT, frac, honey, lit, smooth};

const LIQ: [(f32, Rgb); 6] =
    [(0.0, hex(0x7fba6e)), (0.30, hex(0x9fbf62)), (0.55, hex(0xe0b04e)), (0.80, hex(0xea7f38)), (0.93, hex(0xe0483f)), (1.0, hex(0xe0483f))];

fn liq_color(cpu: f32) -> Rgb {
    for w in LIQ.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if a <= cpu && cpu <= b {
            return mix(ca, cb, (cpu - a) / (b - a).max(1e-6));
        }
    }
    LIQ[5].1
}

/// chill, busy, sweaty, on fire
pub fn strain(cpu: f32) -> u8 {
    if cpu < 0.30 {
        0
    } else if cpu < 0.75 {
        1
    } else if cpu < 0.92 {
        2
    } else {
        3
    }
}

/// Where the dock floats: (x, y0). `small` = the compact garden's smaller glass.
/// Short gardens have no sky above the sprouts: the dock floats in the top-left corner there.
pub fn dock_at(crown_x0: f32, oy: f32, small: bool, short: bool) -> (f32, f32) {
    let x = (crown_x0 - if small { 6.0 } else { 8.0 }).round();
    if x < 12.0 || short { (4.0, oy + 1.0) } else { (x, oy + 1.0) }
}

/// The floating thermometer: a chunky glass with a dark outline (it reads on any sky), the
/// liquid eased toward the CPU reading, and one animation per strain level.
#[allow(clippy::too_many_arguments)]
pub fn thermo(cv: &mut Canvas, x: f32, y0: f32, cpu: f32, md: Mood, t: f64, small: bool, calm: bool) {
    let (hot, night) = (md.hot, md.night);
    let bob = if calm { 0.0 } else { ((t * 0.9).sin() * 0.7).round() as f32 };
    let y0 = y0 + bob;
    let th = if small { 4 } else { 6 }; // tube rows
    let br: f32 = if small { 1.6 } else { 2.6 }; // bulb radius
    let by = y0 + (th + if small { 2 } else { 3 }) as f32;
    let lc = liq_color(cpu);
    let s = strain(cpu);
    let (mut gl, mut gr) = (hex(0xE4E2DA), hex(0x9a9890));
    if night {
        gl = mix(gl, NIGHT, 0.25);
        gr = mix(gr, NIGHT, 0.3);
    }
    let outline = if hot { hex(0x140606) } else { mix(hex(0x2a2a28), NIGHT, if night { 0.3 } else { 0.0 }) };
    let hw = if small { 1 } else { 2 };
    let (xi, y0i) = (x as i32, y0 as i32);
    // silhouette: tube + bulb
    let mut pts: Vec<(i32, i32)> = vec![];
    for y in y0i..=y0i + th {
        for dx in -hw..=hw {
            pts.push((xi + dx, y));
        }
    }
    for y in (by - br - 1.0) as i32..(by + br + 2.0) as i32 {
        for xx in (x - br - 1.0) as i32..(x + br + 2.0) as i32 {
            let (dx, dy) = (xx as f32 - x, y as f32 - by);
            if dx * dx + dy * dy <= br * br + 0.5 && !pts.contains(&(xx, y)) {
                pts.push((xx, y));
            }
        }
    }
    for &(px, py) in &pts {
        for (ox, oy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let q = (px + ox, py + oy);
            if !pts.contains(&q) {
                cv.pa(q.0 as f32, q.1 as f32, outline, if hot { 0.75 } else { 0.45 });
            }
        }
    }
    let kh = smooth(0.895, 0.945, cpu);
    if kh > 0.0 || hot {
        halo(cv, x, by, br + 3.0, mix(ORG, RED, kh), 0.06 + 0.06 * kh);
    }
    if night {
        halo(cv, x, by, br + 2.5, lc, 0.10);
    }
    for &(px, py) in &pts {
        cv.p(px as f32, py as f32, if px < xi { gl } else { gr });
    }
    // liquid: the bulb is always full, the tube fills to the level
    let n = cpu.clamp(0.0, 1.0) * th as f32;
    let jitter = if s == 3 && !calm && (t * 8.0) as i64 % 2 == 1 { 1.0 } else { 0.0 };
    let inner: Vec<i32> = if small { vec![xi] } else { ((xi - (hw - 1))..(xi + hw)).collect() };
    for y in (y0i + 1)..=(y0i + th) {
        let filled = ((y0i + th + 1 - y) as f32) <= n + jitter;
        for &xx in &inner {
            let mut c = if filled { lc } else { mix(hex(0x1e1a18), gr, 0.15) };
            if filled && xx == inner[0] {
                c = mix(lc, WHITE, 0.25);
            }
            cv.p(xx as f32, y as f32, c);
        }
    }
    let r2 = (br - 0.7) * (br - 0.7) + 0.3;
    for y in (by - br) as i32..=(by + br) as i32 {
        for xx in (x - br) as i32..=(x + br) as i32 {
            let (dx, dy) = (xx as f32 - x, y as f32 - by);
            if dx * dx + dy * dy <= r2 {
                cv.p(xx as f32, y as f32, lc);
            }
        }
    }
    cv.p(x - 1.0, by - 1.0, mix(lc, WHITE, 0.5)); // bulb highlight
    cv.p(x - hw as f32, y0 + 1.0, WHITE); // glass glint
    if !small {
        for f in [0.30, 0.75, 0.92] {
            cv.p(x + hw as f32 + 1.0, y0 + (th + 1) as f32 - (f * th as f32).round(), mix(outline, gr, 0.4));
        }
    }
    if calm {
        return;
    }
    let top_y = y0 + (th + 1) as f32 - n.round();
    // motion: each level's effect fades in across its threshold (the liquid is eased, so the
    // level never switches an effect on in one frame)
    let (k1, k2, k3) = (smooth(0.27, 0.33, cpu), smooth(0.72, 0.78, cpu), smooth(0.895, 0.945, cpu));
    // busy: a bubble rises through the liquid
    if k1 > 0.0 {
        let ph = frac(t / if s <= 1 { 1.4 } else { 0.8 });
        cv.pa(x, by - ph * (by - top_y), WHITE, 0.55 * k1);
    }
    // sweaty: beads of sweat form on the glass and drip off
    if k2 > 0.0 {
        for k in 0..2 {
            let ph = frac(t / 2.2 + k as f64 * 0.5);
            let side = if k == 0 { -(hw as f32) - 1.0 } else { hw as f32 + 1.0 };
            let yy = y0 + 2.0 + k as f32 * 2.0 + ph * 4.0;
            let av = smooth(0.0, 0.3, ph) * (1.0 - smooth(0.85, 1.0, ph));
            cv.pa(x + side, yy, WATER2, 0.9 * av * k2);
            if ph > 0.6 {
                cv.pa(x + side + if k == 1 { 0.5 } else { -0.5 }, yy + (ph - 0.6) * 10.0, WATER2, 0.6 * (1.0 - ph) * k2);
            }
        }
    }
    // on fire: it boils over the top and steams
    if k3 > 0.0 {
        for k in 0..3 {
            let ph = frac(t * 0.7 + k as f64 / 3.0);
            cv.pa(x + (ph * 5.0 + k as f32).sin() * 1.5, y0 - 1.0 - ph * 7.0, mix(WHT, DIM, ph), 0.7 * (1.0 - ph) * k3);
        }
        if (t * 6.0) as i64 % 3 == 0 {
            cv.pa(x + if (t * 3.0) as i64 % 2 == 1 { 1.0 } else { -1.0 }, top_y - 1.0, WHITE, 0.8 * k3);
        }
    }
}

fn halo(cv: &mut Canvas, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
    let ri = r.ceil() as i32 + 1;
    for dy in -ri..=ri {
        for dx in -ri..=ri {
            if (dx * dx + dy * dy) as f32 <= r * r + 0.3 {
                cv.pa(cx + dx as f32, cy + dy as f32, c, a);
            }
        }
    }
}

/// The geometry the lane needs: the tree's right edge, the crown's left edge, the dock and the
/// vertical transform of the 44-px authoring frame.
#[derive(Clone, Copy, Debug)]
pub struct Lane {
    pub right: f32,
    pub crown_x0: f32,
    pub dock_x: f32,
    /// the lane stays level (as under the dock) right of this x: the HUD pills sit above it
    pub flat_x0: f32,
    /// the bottom of the HUD pills (scene px): the lane keeps the wyrm's wings below them
    pub pill_bottom: f32,
    pub oy: f32,
    pub ky: f32,
}

impl Lane {
    /// The lane's height at column x.
    pub fn y(&self, x: f32) -> f32 {
        // under the dock and the pills: low enough that the wings (7 px up) clear the pills
        let flat = (self.oy + 18.5 * self.ky).max(self.pill_bottom + 8.0);
        if x > self.crown_x0 + 2.0 {
            self.oy + (12.0 + (self.right - x) / (self.right - self.crown_x0).max(1.0) * 6.0) * self.ky // behind the crown
        } else if x > self.flat_x0.min(self.dock_x - 7.0) {
            flat
        } else {
            (flat - (self.flat_x0.min(self.dock_x - 7.0) - x) / 50.0 * 11.0 * self.ky).max(self.oy + 10.0 * self.ky)
        }
    }
}

/// a pixel pattern, as offsets
type Px = &'static [(i32, i32)];

// The Seedwyrm's materials: moss, sage and lichen, kept close in value (low internal contrast)
// and softer than the sprouts, then hazed toward the sky behind it so it sits back in the air.
const W_BACK: Rgb = hex(0x56703f);
const W_FLANK: Rgb = hex(0x7a8f58);
const W_BELLY: Rgb = hex(0xb0ad88);
const W_LEAF: Rgb = hex(0x8aa064);
const W_WING: Rgb = hex(0xd6cf9e);
const W_VEIN: Rgb = hex(0x857a50);
const W_BARK: Rgb = hex(0x86705a);
const W_EYE: Rgb = hex(0xf2c25a);
const W_TUFT: Rgb = hex(0xe6e1cf);

/// A pixel sprite: rows of chars, with the row and column of its anchor.
struct Sprite {
    rows: &'static [&'static str],
    ax: i32,
    ay: i32,
}

impl Sprite {
    fn each(&self, mut f: impl FnMut(i32, i32, u8)) {
        for (r, row) in self.rows.iter().enumerate() {
            for (c, ch) in row.bytes().enumerate() {
                if ch != b'.' {
                    f(c as i32 - self.ax, r as i32 - self.ay, ch);
                }
            }
        }
    }
}

/// The head, facing left (anchor `@` = the neck on the body's centre line): a short rounded
/// snout, a mossy brow over the eye (`e`), and a twig antler (`t`) with one leaf bud (`l`) swept
/// back. `K` back, `F` flank, `B` belly.
const HEAD: Sprite = Sprite {
    rows: &[
        "........l.", //
        "......tt.l", //
        "...KKKt...", //
        "..KKFFK...", //
        ".KFeFFFF..", //
        "KFFFFFFF@.", //
        ".BBBBBBBB.", //
        "..BBB.....",
    ],
    ax: 8,
    ay: 5,
};

/// One wing of the maple key (a samara): a seed at the root, a vein along the leading edge and a
/// papery blade widening to a rounded tip on the trailing side. `ang` is its sweep up from
/// straight back (degrees; negative = the downstroke), from a root on the body's top row.
/// `put(dx, dy, kind)`: 0 seed, 1 vein, 2 blade, 3 rim. Clipped to the lane's envelope (7 px
/// above the body centre, 3 below).
fn samara(ang: f32, len: f32, wid: f32, mut put: impl FnMut(i32, i32, u8)) {
    let th = ang.to_radians();
    let a = (th.cos(), -th.sin());
    let n = (th.sin().abs(), if ang >= 0.0 { th.cos() } else { -th.cos() });
    let r = len.ceil() as i32 + 2;
    for dy in -r..=r {
        for dx in -1..=r {
            let (px, py) = (dx as f32, dy as f32);
            let s = px * a.0 + py * a.1;
            let d = px * n.0 + py * n.1;
            if !(-0.5..=len).contains(&s) || dy - 1 < -7 || dy - 1 > 3 {
                continue;
            }
            // the blade: pinched at the seed, widest at 3/4, rounded at the tip
            let k = 0.72 * len;
            let w = if s < k { wid * (s / k).clamp(0.0, 1.0).powf(1.3) } else { wid * (1.0 - ((s - k) / (len - k)).powi(2)).max(0.0).sqrt() };
            if d < -0.5 || d > w + 0.2 {
                continue;
            }
            let kind = if s < 1.2 {
                0
            } else if d < 0.5 {
                1
            } else if d > w - 0.8 && s > 0.45 * len {
                3
            } else {
                2
            };
            put(dx, dy, kind);
        }
    }
}

/// The wing beat as held poses (each ≥ 0.2 s): a long glide, then two slow beats. Returns the
/// sweep angle, length and width (a raised wing is seen foreshortened, edge-on).
fn wing_pose(t: f64) -> (f32, f32, f32) {
    const G: (f32, f32, f32) = (42.0, 9.0, 3.0); // glide
    const H: (f32, f32, f32) = (57.0, 8.0, 2.7); // half raised
    const U: (f32, f32, f32) = (72.0, 7.5, 2.2); // up
    const D: (f32, f32, f32) = (-26.0, 7.0, 2.5); // down
    const SEQ: [((f32, f32, f32), f64); 12] =
        [(G, 0.6), (H, 0.2), (U, 0.3), (H, 0.2), (G, 0.2), (D, 0.3), (G, 0.25), (H, 0.2), (U, 0.3), (H, 0.2), (G, 0.2), (D, 0.3)];
    let total: f64 = SEQ.iter().map(|s| s.1).sum();
    let mut ph = t.rem_euclid(total);
    for (p, d) in SEQ {
        if ph < d {
            return p;
        }
        ph -= d;
    }
    G
}

/// The Seedwyrm (an original creature): a vine-bodied sky serpent of the Guardian Tree, moss
/// on its back and lichen on its belly, leaflets along its spine, a maple-key pair of wings, a
/// twig antler and a dandelion tail that sheds seeds. It is hazed toward the sky it crosses so
/// it stays in the background; the focal points are its amber eye and the glowing seed tucked
/// under its chin. It slips out from behind the crown, passes under the dock, drops a glowing seed on each
/// finished run's bed and leaves over the left edge. `u` 0..1 over its 6 s; `beds` are the x of
/// the beds it seeds. The body is drawn behind the tree (`seeds` false), the falling seeds in
/// front of the sprouts (`seeds` true).
#[allow(clippy::too_many_arguments)]
///
/// `vis` (motion): 1, or falling to 0 when its flight was cut short: it keeps flying and fades
/// into the sky rather than jumping to the end of its path.
pub fn wyrm(cv: &mut Canvas, u: f32, t: f64, md: Mood, lane: &Lane, gy: i32, beds: &[f32], small: bool, seeds: bool, vis: f32) {
    let gone = 1.0 - vis.clamp(0.0, 1.0);
    let hot = md.hot;
    let tint = |c: Rgb| if hot { mix(mix(c, BLACK, 0.55), RED, 0.15) } else { lit(c, md, 0.0) };
    // how far it sits back into the sky (the night already darkens it)
    let haze = if hot {
        0.1
    } else if md.night {
        0.08
    } else {
        0.16
    };
    let start = lane.right + 4.0;
    let sp = start + 60.0;
    let pos = |s: f32| -> (f32, f32) {
        let x = start - sp * s;
        let mut y = lane.y(x);
        if small {
            y = lane.pill_bottom.max(1.0) + 1.5 + (x * 0.16 + 1.0).sin() * 0.8; // just under the pills
        } else if x < lane.dock_x - 7.0 {
            y += (x * 0.16 + 1.0).sin() * 1.3;
        }
        (x, y)
    };
    let head = pos(u);
    if seeds {
        drop_seeds(cv, u, t, gy, beds, start, sp, &pos, small, vis);
        return;
    }
    let (hx, hy) = (head.0.round(), head.1.round());
    // the sprite as (pixel, material, extra haze); later puts win
    let mut buf: Vec<((i32, i32), Rgb, f32)> = vec![];
    let mut put = |x: f32, y: f32, c: Rgb, hz: f32| {
        let k = (x.round() as i32, y.round() as i32);
        if let Some(e) = buf.iter_mut().find(|e| e.0 == k) {
            *e = (k, c, hz);
        } else {
            buf.push((k, c, hz));
        }
    };
    // a longer, more sinuous body where the canvas is denser (graphics mode)
    let n = if small {
        22
    } else if cv.pxc > 1 {
        64
    } else {
        50
    };
    let segs: Vec<(f32, f32)> = (0..n)
        .map(|i| {
            // spaced in scene px (not in u), so it keeps its shape at any canvas density
            let (x, y) = pos(u - i as f32 * if small { 1.0 } else { 0.9 } / sp);
            // the body swims: a slow wave runs down it, still at the shoulders (the wings)
            let f = i as f32 / n as f32;
            let sw = if small { 0.0 } else { (i as f32 * 0.3 - t as f32 * 3.0).sin() * 1.1 * smooth(0.22, 0.5, f) };
            (x.round(), (y + sw).round())
        })
        .collect();
    let (wa, wl, ww) = wing_pose(t);
    let wing_c = |k: u8| match k {
        0 => W_BARK,
        1 => W_VEIN,
        3 => mix(W_WING, WHITE, 0.25),
        _ => W_WING,
    };
    if !small {
        // the far wing of the pair, fanned a little higher, behind the body and deeper in the haze
        let (x, y) = segs[13];
        samara((wa + 14.0).min(72.0), wl - 1.0, ww - 0.4, |ox, oy, k| put(x + ox as f32, y - 1.0 + oy as f32, mix(wing_c(k), W_BACK, 0.25), 0.3));
    }
    for i in (0..n).rev() {
        let (x, y) = segs[i];
        let f = i as f32 / n as f32;
        // a leaf-scale catching the light every 6 segments, two wide so it doesn't shimmer
        let scale = i % 6 < 2 && i > 2;
        if small {
            put(x, y, if scale { W_FLANK } else { W_BACK }, 0.0);
            if f < 0.6 {
                put(x, y + 1.0, W_BELLY, 0.0);
            }
            continue;
        }
        if i < 7 {
            // a slim neck, so the head reads on its own
            put(x, y, W_BACK, 0.0);
            put(x, y + 1.0, W_BELLY, 0.0);
        } else if f < 0.5 {
            put(x, y - 1.0, if scale { W_LEAF } else { W_BACK }, 0.0);
            put(x, y, W_FLANK, 0.0);
            put(x, y + 1.0, W_BELLY, 0.0);
            if (10..18).contains(&i) {
                put(x, y + 2.0, mix(W_BELLY, W_FLANK, 0.35), 0.0); // a deeper chest
            }
        } else if f < 0.74 {
            put(x, y, if scale { W_LEAF } else { W_FLANK }, 0.0);
            put(x, y + 1.0, W_BELLY, 0.0);
        } else {
            put(x, y, W_FLANK, 0.06);
        }
        // leaflets sprout along the spine like a vine's, sweeping back
        if (0.42..0.8).contains(&f) && i % 9 == 4 {
            let d = if f < 0.5 { 1.0 } else { 0.0 };
            put(x, y - 1.0 - d, W_BACK, 0.0);
            put(x + 1.0, y - 2.0 - d, W_LEAF, 0.0);
            put(x + 2.0, y - 2.0 - d, W_LEAF, 0.0);
            put(x + 3.0, y - 3.0 - d, W_LEAF, 0.08);
        }
    }
    if !small {
        HEAD.each(|ox, oy, ch| {
            let c = match ch {
                b'K' => W_BACK,
                b'B' => W_BELLY,
                b't' => W_BARK,
                b'l' => W_LEAF,
                _ => W_FLANK,
            };
            put(hx + ox as f32, hy + oy as f32, c, 0.0);
        });
        // the near wing, in front of the body
        let (x, y) = segs[10];
        samara(wa, wl, ww, |ox, oy, k| put(x + ox as f32, y - 1.0 + oy as f32, wing_c(k), 0.12));
    } else {
        put(hx - 1.0, hy, W_BACK, 0.0);
        put(hx, hy, W_FLANK, 0.0);
        put(hx - 1.0, hy + 1.0, W_BELLY, 0.0);
    }
    // a 1 px dark outline so it reads on any sky (each outline pixel blended once)
    let oc = if hot { hex(0x120606) } else { mix(hex(0x16241a), NIGHT, 0.3) };
    let inside = |q: (i32, i32), b: &[((i32, i32), Rgb, f32)]| b.iter().any(|e| e.0 == q);
    let mut rim: Vec<(i32, i32)> = vec![];
    for &((x, y), _, _) in &buf {
        for (ox, oy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let q = (x + ox, y + oy);
            if !inside(q, &buf) && !rim.contains(&q) {
                rim.push(q);
            }
        }
    }
    for q in rim {
        cv.pa(q.0 as f32, q.1 as f32, oc, 0.55 * vis);
    }
    // the body, lit for the mood (a rim of sky- or moonlight along its top edge, of ember glow
    // along its underside in the heat) and hazed toward the sky behind each pixel
    let (rim_c, rim_a, rim_dy) = if hot {
        (ORG, 0.3, 1)
    } else if md.night {
        (hex(0xaab8dc), 0.2, -1)
    } else {
        (WHITE, 0.14, -1)
    };
    for &((x, y), c, hz) in &buf {
        let sky = cv.get(x, y);
        let mut c = tint(c);
        if !inside((x, y + rim_dy), &buf) {
            c = mix(c, rim_c, rim_a);
        }
        let h = haze + hz;
        cv.p(x as f32, y as f32, mix(c, sky, h + (1.0 - h) * gone));
    }
    let eye = if hot { ORG } else { W_EYE };
    if !small {
        // the eye: an amber glint under the brow, the one bright point on it
        cv.pa(hx - 5.0, hy - 1.0, eye, vis);
        if md.night || hot {
            cv.pa(hx - 6.0, hy - 1.0, eye, 0.3 * vis);
            cv.pa(hx - 5.0, hy, eye, 0.15 * vis);
        }
    } else {
        cv.pa(hx - 1.0, hy, eye, vis);
    }
    // the dandelion tail sheds seeds (firefly-warm at night)
    let (tx, ty) = segs[n - 1];
    let tuft = if md.night { mix(W_TUFT, honey(), 0.35) } else { tint(W_TUFT) };
    let puff: Px = if small { &[(1, 0), (2, 0), (1, 1)] } else { &[(1, -1), (2, 0), (1, 1), (2, -2), (2, 2), (3, -1), (3, 1)] };
    for &(ox, oy) in puff {
        let sky = cv.get((tx + ox as f32) as i32, (ty + oy as f32) as i32);
        cv.pa(tx + ox as f32, ty + oy as f32, mix(tuft, sky, haze * 0.6), 0.85 * vis);
    }
    for k in 0..(if small { 3 } else { 6 }) {
        let ph = frac(t * 0.6 + k as f64 / 6.0);
        let rise = if small { 0.0 } else { (k as f32).sin() * 2.0 - ph * 4.0 - 1.0 };
        let wob = if small { 0.0 } else { (ph * 6.0 + k as f32).sin() * 1.5 };
        cv.pa(tx + 3.0 + ph * 10.0 + wob, ty + rise, tuft, 0.6 * (1.0 - ph) * smooth(0.0, 0.2, ph) * vis);
    }
    // the seed in its jaw, while there are beds left to seed: a small warm glow
    let (jx, jy) = jaw(small);
    if beds.iter().any(|&bx| u < (start - bx - jx) / sp) {
        let hon = honey();
        let (sx, sy) = (hx - jx, hy + jy); // tucked under the chin
        if md.night || hot {
            halo(cv, sx, sy, 1.5, hon, 0.12 * vis);
        }
        cv.pa(sx, sy, hon, vis);
        cv.pa(sx, sy, WHITE, (0.3 + 0.3 * (t * 6.0).sin() as f32) * vis);
        cv.pa(sx + 1.0, sy, hon, 0.3 * vis);
    }
}

/// Where the carried seed sits, relative to the head: it lets go when it is over the bed, so the
/// falling seed starts exactly where it was carried.
fn jaw(small: bool) -> (f32, f32) {
    if small { (2.0, 1.0) } else { (3.0, 2.0) }
}

/// The seeds falling onto each finished run's bed, with a ring where they land.
#[allow(clippy::too_many_arguments)]
fn drop_seeds(cv: &mut Canvas, u: f32, _t: f64, gy: i32, beds: &[f32], start: f32, sp: f32, pos: &dyn Fn(f32) -> (f32, f32), small: bool, vis: f32) {
    let hon = honey();
    // motion: what landed has faded by the end of the act (nothing is cut off when it ends)
    let vis = vis * smooth(0.0, 0.1, 1.0 - u);
    let (jx, jy) = jaw(small);
    for &bx in beds {
        let drop_s = (start - bx - jx) / sp;
        if u < drop_s {
            continue;
        }
        let v = ((u - drop_s) / 0.16).min(1.0);
        let sy0 = pos(drop_s).1.round() + jy;
        let yy = sy0 + ((gy - 2) as f32 - sy0) * v * v;
        if v < 1.0 {
            cv.pa(bx, yy, hon, vis);
            for k in 1..4 {
                cv.pa(bx, yy - k as f32, hon, (0.5 - k as f32 * 0.12) * vis);
            }
        } else {
            let w = ((u - drop_s - 0.16) / 0.12).min(1.0);
            if w < 1.0 {
                let r = 1.0 + w * 6.0;
                for q in 0..18 {
                    let ang = q as f32 / 18.0 * std::f32::consts::TAU;
                    cv.pa(bx + ang.cos() * r, (gy - 2) as f32 + ang.sin() * r * 0.45, hon, 0.7 * (1.0 - w) * vis);
                }
            }
            let a = 0.6 * (1.0 - w * 0.5) * vis;
            cv.pa(bx, (gy - 3) as f32, WHITE, a);
            for (ox, oy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                cv.pa(bx + ox, (gy - 3) as f32 + oy, hon, a * 0.5);
            }
        }
    }
}
