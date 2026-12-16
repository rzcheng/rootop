//! SKY channel: the floating CPU thermometer ("the dock") and the sky events.
//!
//! The dock floats in the gap left of the crown (x = crown_x0 − 8, y 1..13, a 1-px bob), or in
//! the top-left corner when the garden is too narrow. Sky events fly a lane that hugs the crown's
//! underside near the tree, passes under the dock and rises to y 7..12 over the beds.
use super::canvas::Canvas;
use super::color::*;
use super::tree::{Mood, NIGHT, frac, honey, smooth};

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
/// liquid eased toward the CPU reading, and one animation per strain level. With the eased
/// strain level `heat` the glass gives: sweaty, a hairline crack near the top; on fire (from
/// 2.5, in step with the garden) the cap blows off, the crack runs down and glows, the column
/// spurts out of the top and seeps from the crack, and the top catches fire.
#[allow(clippy::too_many_arguments)]
pub fn thermo(cv: &mut Canvas, x: f32, y0: f32, cpu: f32, heat: f32, md: Mood, t: f64, small: bool, calm: bool) {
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
    let (sweat_k, fire_k) = (smooth(1.5, 2.0, heat), smooth(2.5, 2.9, heat));
    for &(px, py) in &pts {
        for (ox, oy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let q = (px + ox, py + oy);
            if !pts.contains(&q) {
                // (the cap over the tube blows off on fire)
                let cap = q.1 < y0i && (q.0 - xi).abs() < hw;
                cv.pa(q.0 as f32, q.1 as f32, outline, if hot { 0.75 } else { 0.45 } * if cap { 1.0 - fire_k } else { 1.0 });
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
    // the crack: a hairline near the top when sweaty; on fire it runs down, glowing on the column
    let top_y = y0 + (th + 1) as f32 - n.round();
    for (i, (dx, dy)) in [(1.0f32, 1.0f32), (0.0, 2.0), (-1.0, 3.0), (0.0, 4.0), (1.0, 5.0)].into_iter().enumerate() {
        let a = if i < 2 { sweat_k } else { fire_k };
        if a > 0.0 && (!small || i < 2) {
            let c = if fire_k > 0.5 && y0 + dy >= top_y { hex(0xffd070) } else { hex(0xf4f8ff) };
            cv.pa(x + dx.min(hw as f32 - 1.0), y0 + dy, c, a);
        }
    }
    if fire_k > 0.0 {
        // and the top catches fire: a small flame (it grows in), held 0.25 s a pose
        let pose = crate::ui::hd::fire::pose_of(t, 1.7, calm);
        let m = crate::ui::hd::fire::fire_tones(pose, (if small { 4.0 } else { 5.5 }) * fire_k, 1.5, Some([(-1.2, 1.0), (1.2, 1.0)]), 1.8, 0.9, false);
        for &(fx, fy) in m.keys() {
            for (ox, oy) in [(1, 0), (-1, 0), (0, -1)] {
                if !m.contains_key(&(fx + ox, fy + oy)) {
                    cv.pa(x + (fx + ox) as f32, y0 - 1.0 + (fy + oy) as f32, hex(0x2c0806), 0.38);
                }
            }
        }
        for (&(fx, fy), &tn) in &m {
            cv.p(x + fx as f32, y0 - 1.0 + fy as f32, crate::ui::hd::fire::FL[(tn as usize + 1).min(4)]);
        }
    }
    if calm {
        return;
    }
    // motion: each level's effect fades in across its threshold (the liquid is eased, so the
    // level never switches an effect on in one frame)
    let (k1, k2) = (smooth(0.27, 0.33, cpu), smooth(0.72, 0.78, cpu));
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
    // on fire: the column spurts out of the open top in arcs both ways, and seeps from the crack
    if fire_k > 0.0 {
        for i in 0..4 {
            let u = frac(t + i as f64 / 4.0);
            let sd = if i % 2 == 0 { -1.0 } else { 1.0 };
            let (dx, dy) = (sd * (0.5 + u * 4.0), -3.0 * (u * PI).sin() + u * u * 6.0);
            cv.pa(x + dx, y0 - 2.0 + dy, lc, fire_k * smooth(0.0, 0.1, u) * (1.0 - smooth(0.7, 1.0, u)));
        }
        let u = frac(t / 1.6);
        cv.pa(x + hw as f32 + 1.0, y0 + 4.0 + u * 5.0, lc, fire_k * smooth(0.0, 0.15, u) * (1.0 - u));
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
    /// the sun (or moon, or eclipse): x, y, radius (0 = none); the wyrm dips under its disc
    pub sun: (f32, f32, f32),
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

// ---------------------------------------------------------------- the Seedwyrm

use super::wyrm_art::LOOKS;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicI32, Ordering};

/// `ROOTOP_WYRM=mochi|noodle|acorn|kite|puff`: wear one look on every flight (renders, checks).
/// -2 unread, -1 none.
pub static LOOK: AtomicI32 = AtomicI32::new(-2);

/// The look forced by `ROOTOP_WYRM`, if any.
pub fn forced_look() -> Option<u8> {
    let mut i = LOOK.load(Ordering::Relaxed);
    if i == -2 {
        i = std::env::var("ROOTOP_WYRM").ok().and_then(|n| LOOKS.iter().position(|l| l.name == n)).map(|i| i as i32).unwrap_or(-1);
        LOOK.store(i, Ordering::Relaxed);
    }
    (i >= 0).then_some(i as u8)
}

/// Gardens under this many px tall fly the compact form (HD's `wyrm::COMPACT_H`, in standard px:
/// a standard px is two HD px tall), so the Seedwyrm keeps the same share of the garden in both.
pub const COMPACT_H: i32 = crate::ui::hd::wyrm::COMPACT_H / 2;

/// How many looks the Seedwyrm takes turns with.
pub const N_LOOKS: u8 = LOOKS.len() as u8;

/// The eased start of a flight (s): it slips out of the crown and picks up speed.
const EASE: f32 = 0.9;
/// full speed, px/s: 0.85 px a frame at the default 16 fps (smaller steps at a higher frame
/// rate; the same speed at any)
const PACE: f32 = 0.85 * 16.0;
/// px past the head that must clear the left edge before the flight ends (the longest tail)
const TAIL: f32 = 52.0;

/// A flight's path in x: from inside the crown to past the left edge, eased out of the crown,
/// then a steady glide. Time-based; `dur` is fixed when the flight starts, the rest follows the
/// layout (after a resize it finishes its path in the new coordinates).
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub x0: f32,
    pub len: f32,
    pub dur: f32,
}

impl Flight {
    /// The flight over this layout (the same speed at any frame rate).
    pub fn plan(crown: (f32, f32), short: bool) -> Flight {
        let (cx0, cx1) = crown;
        // it starts hidden: well inside the crown (a short garden's crown is only a head)
        let x0 = if short { cx0 + 12.0 } else { cx0 + 0.4 * (cx1 - cx0).max(20.0) };
        let len = x0 + TAIL;
        Flight { x0, len, dur: len / PACE + EASE }
    }
    fn d(t: f32) -> f32 {
        t - EASE * (1.0 - (-t / EASE).exp())
    }
    /// The head's x at progress `u` (0..1 of `dur`).
    pub fn x(&self, u: f32) -> f32 {
        self.x0 - self.len * Self::d(u.clamp(0.0, 1.0) * self.dur) / Self::d(self.dur)
    }
    /// The progress at which the head reaches `x` (the path only moves left).
    fn u_at(&self, x: f32) -> f32 {
        let (mut a, mut b) = (0.0f32, 1.0f32);
        for _ in 0..24 {
            let m = 0.5 * (a + b);
            if self.x(m) > x { a = m } else { b = m }
        }
        b
    }
}

/// A look's static body, ready to draw (parsed from its rows once): each cell relative to the
/// carried seed's top-left, the attach points, its box and where the lane puts it.
struct Body {
    px: Vec<(i8, i8, u8)>,
    at: [(f32, f32); 2],
    y0: i8,
    y1: i8,
    x0: i8,
    x1: i8,
    /// the body's middle row, relative to the seed (see `jaw`)
    mid: f32,
}

fn bodies() -> &'static [[Body; 2]; LOOKS.len()] {
    static B: std::sync::OnceLock<[[Body; 2]; LOOKS.len()]> = std::sync::OnceLock::new();
    B.get_or_init(|| {
        std::array::from_fn(|i| {
            std::array::from_fn(|s| {
                let (rows, at) = if s == 0 { (LOOKS[i].large, LOOKS[i].at_l) } else { (LOOKS[i].small, LOOKS[i].at_s) };
                let cells = rows.iter().enumerate().flat_map(|(y, r)| r.bytes().enumerate().filter(|c| c.1 != b'.').map(move |(x, c)| (x as i32, y as i32, c)));
                let (ax, ay) = cells.clone().filter(|c| c.2 == b'y').map(|c| (c.0, c.1)).min_by_key(|c| (c.1, c.0)).unwrap_or((0, 0));
                let px: Vec<(i8, i8, u8)> = cells.map(|(x, y, c)| ((x - ax) as i8, (y - ay) as i8, c)).collect();
                let (y0, y1) = (px.iter().map(|p| p.1).min().unwrap_or(0), px.iter().map(|p| p.1).max().unwrap_or(0));
                let (x0, x1) = (px.iter().map(|p| p.0).min().unwrap_or(0), px.iter().map(|p| p.0).max().unwrap_or(0));
                let mid = (y0 as f32 + y1 as f32) * 0.5;
                let at = at.map(|(x, y)| (x - ax as f32, y - ay as f32));
                Body { px, at, y0, y1, x0, x1, mid }
            })
        })
    })
}

/// Where the carried seed sits relative to the head point (x left, y down): it lets go when it is
/// over the bed, so the falling seed starts exactly where it was carried. The body's middle rides
/// a row above the lane, or (a short garden's) two rows below it, just under the pills.
fn jaw(look: u8, compact: bool, short: bool) -> (f32, f32) {
    (3.0, ((if short { 2.0 } else { -1.0 }) - bodies()[look as usize][compact as usize].mid).round())
}

/// What a flight needs to know this frame.
pub struct WyrmIn<'a> {
    pub u: f32,
    pub dur: f32,
    pub look: u8,
    pub t: f64,
    pub md: Mood,
    pub gy: i32,
    pub beds: &'a [f32],
    /// a short garden: flying just under the pills and in front of the sprouts
    pub small: bool,
    /// the 6-px form: a short garden's, and any garden under `COMPACT_H` px (where HD flies its
    /// compact form too, so the Seedwyrm keeps the same share of the garden in both)
    pub compact: bool,
    /// 1, or falling to 0 when a storm cut its flight short (it fades into the sky)
    pub vis: f32,
}

#[cfg(test)]
thread_local! {
    /// where the wyrm was last drawn (its middle, less 12 px), and how far its first seed has
    /// fallen (-1: not yet): the contact-sheet harness picks its frames by these
    pub static AT: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
    pub static FALL: std::cell::Cell<f32> = const { std::cell::Cell::new(-1.0) };
    /// fly without drawing (a twin scene that keeps the same timing, for comparisons)
    pub static GHOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The Seedwyrm, an original creature of the Guardian Tree that wears one of five looks per
/// flight (Mochi, Noodle, Acornling, Ginkgo Kite, Puffwisp; see `wyrm_art`). It slips out from
/// behind the crown, glides the lane (under the pills and the dock, dipping under the sun),
/// glances down as it nears each finished run's bed, lets its glowing seed fall exactly on it
/// with a happy squint, and leaves over the left edge. Draw the body with `seeds` false (behind
/// the tree; a short garden's flies in front of the sprouts, so it is drawn on the later pass
/// and hidden where the crown is), the falling seeds with `seeds` true (over the sprouts).
pub fn wyrm(cv: &mut Canvas, w: &WyrmIn, lane: &Lane, f: &Flight, seeds: bool, hide: &dyn Fn(i32, i32) -> bool) {
    #[cfg(test)]
    if GHOST.with(|g| g.get()) {
        return;
    }
    let (small, compact, look) = (w.small, w.compact, w.look.min(N_LOOKS - 1));
    let (jx, jy) = jaw(look, compact, small);
    let el = w.u * w.dur;
    let pos = |u: f32| -> (f32, f32) {
        let x = f.x(u);
        // (the scene time at `u`: the bob is where it was then, so a seed lets go from it)
        let lift = if compact { 0.0 } else { bob(look, w.t - (el - u * w.dur) as f64) };
        let mut y = if small {
            lane.pill_bottom.max(1.0) + 1.5 + (x * 0.16 + 1.0).sin() * 0.8
        } else if x < lane.dock_x - 7.0 {
            lane.y(x) + (x * 0.16 + 1.0).sin() * 1.3
        } else {
            // it sets off from up in the leaves and glides down out of the crown
            lane.y(x) - 6.0 * lane.ky * smooth(lane.crown_x0 - 4.0, lane.crown_x0 + 22.0, x)
        };
        y += lift;
        // a little swoop down over each bed it seeds
        for &bx in w.beds {
            let d = (x - jx - bx) / 9.0;
            y += 1.6 * (-d * d).exp();
        }
        // under the sun (or moon): dip below its disc rather than cross it (a short garden has
        // no sky under it: there the wyrm passes behind the disc)
        let b = &bodies()[look as usize][compact as usize];
        let (sx, sy, sr) = lane.sun;
        if sr > 0.0 && !small {
            let top = y + jy + b.y0 as f32;
            let bot = y + jy + b.y1 as f32;
            let cx = x - jx + (b.x0 as f32 + b.x1 as f32) * 0.5;
            let near = 1.0 - smooth(sr + 4.0, sr + 16.0, (cx - sx).abs());
            if near > 0.0 && bot > sy - sr - 2.0 {
                y += ((sy + sr + 4.0 - top).clamp(0.0, 7.0)) * near;
            }
        }
        (x, y)
    };
    let (hx, hy) = pos(w.u);
    let (hx, hy) = (hx.round(), hy.round());
    // when each bed's seed lets go (s into the flight)
    let drop_el = |bx: f32| f.u_at(bx + jx) * w.dur;
    // the body: behind the tree, or (a short garden's) on the front pass under its seeds,
    // behind the crown and the sun's disc
    if seeds == small {
        let (sx, sy, sr) = lane.sun;
        let behind = |x: i32, y: i32| hide(x, y) || (small && sr > 0.0 && (x as f32 - sx).powi(2) + (y as f32 - sy).powi(2) <= (sr + 0.5).powi(2));
        draw_body(cv, w, lane, look, (hx, hy), &drop_el, &behind);
    }
    if seeds {
        #[cfg(test)]
        if let Some(&bx) = w.beds.first() {
            let (ed, sy0) = (drop_el(bx), pos(drop_el(bx) / w.dur).1.round() + jy);
            FALL.with(|c| c.set(if el >= ed { (el - ed) / Fall::new(w, sy0, look).time } else { -1.0 }));
        }
        for &bx in w.beds {
            let ed = drop_el(bx);
            if el >= ed {
                drop_seed(cv, w, bx, pos(ed / w.dur).1.round() + jy, el - ed, look);
            }
        }
    }
}

/// The wyrm itself this frame: its face, how visible it is, and where.
fn draw_body(cv: &mut Canvas, w: &WyrmIn, lane: &Lane, look: u8, (hx, hy): (f32, f32), drop_el: &dyn Fn(f32) -> f32, hide: &dyn Fn(i32, i32) -> bool) {
    let compact = w.compact;
    let (jx, jy) = jaw(look, compact, w.small);
    let el = w.u * w.dur;
    let carrying = w.beds.iter().any(|&bx| el < drop_el(bx));
    // the face: a glance down at the bed it is about to seed, a happy squint once it has, a
    // blink now and then; in the heat it squints
    let ahead = w.beds.iter().map(|&bx| hx - jx - bx).filter(|d| *d > 0.0).fold(f32::MAX, f32::min);
    let since = w.beds.iter().map(|&bx| el - drop_el(bx)).filter(|d| *d >= 0.0).fold(f32::MAX, f32::min);
    let face = if (0.12..1.2).contains(&since) {
        Face::Happy
    } else if ((el + look as f32 * 0.7) % 3.4) < 0.14 {
        Face::Blink
    } else if ahead < 26.0 || w.md.hot {
        Face::Down
    } else {
        Face::Open
    };
    // it slips out of the crown, fading in as its head clears the crown's edge (so nothing pops
    // where the leaves end)
    let lead = hx - jx + bodies()[look as usize][compact as usize].x0 as f32;
    let vis = w.vis.clamp(0.0, 1.0) * smooth(0.0, 0.7, el) * smooth(lane.crown_x0 + 6.0, lane.crown_x0 - 12.0, lead);
    // behind the tree it is deeper in the haze: parts still behind it are faint, so nothing
    // flickers through the gaps between its limbs and hanging vines
    let cx = lane.crown_x0;
    let depth = |x: f32| smooth(cx + 8.0, cx - 6.0, x);
    // motion: the eyes open softly after a blink or the happy squint (the whites fade in over
    // a few frames instead of switching on against whatever lies behind)
    let ph = (el + look as f32 * 0.7) % 3.4;
    // (and fading out before a blink and before it glances down at a bed, back in after)
    let past = w.beds.iter().map(|&bx| bx - (hx - jx)).filter(|d| *d >= 0.0).fold(f32::MAX, f32::min);
    let glint = if matches!(face, Face::Open | Face::Down) {
        smooth(0.14, 0.7, ph).min(1.0 - smooth(2.95, 3.4, ph)).min(smooth(1.2, 1.76, since)).min(smooth(0.0, 10.0, past)).min(smooth(26.0, 36.0, ahead))
    } else {
        1.0
    };
    draw_look(cv, look, compact, (hx - jx, hy + jy), w.t, w.md, (face, glint), carrying, vis, hide, &depth);
}

#[derive(Clone, Copy, PartialEq)]
enum Face {
    Open,
    Down,
    Blink,
    Happy,
}

/// a cell left by the released seed: not drawn, but not empty either (no outline around it)
const HOLE: u8 = 1;
const GW: i32 = 76;
const GH: i32 = 38;
/// the seed's cell in the sprite grid
const OX: i32 = 22;
const OY: i32 = 28;

/// The sprite under construction: one material per cell, on the stack (nothing allocated).
struct Grid {
    c: [u8; (GW * GH) as usize],
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
}

impl Grid {
    fn new() -> Self {
        Grid { c: [0; (GW * GH) as usize], x0: GW, x1: 0, y0: GH, y1: 0 }
    }
    /// Set the cell at (x, y) relative to the seed.
    fn put(&mut self, x: i32, y: i32, ch: u8) {
        let (gx, gy) = (x + OX, y + OY);
        if (0..GW).contains(&gx) && (0..GH).contains(&gy) {
            self.c[(gy * GW + gx) as usize] = ch;
            self.x0 = self.x0.min(gx);
            self.x1 = self.x1.max(gx);
            self.y0 = self.y0.min(gy);
            self.y1 = self.y1.max(gy);
        }
    }
    fn at(&self, gx: i32, gy: i32) -> u8 {
        if (0..GW).contains(&gx) && (0..GH).contains(&gy) { self.c[(gy * GW + gx) as usize] } else { 0 }
    }
}

/// A leaf wing at `ang` degrees (0 = straight back, up positive) from its root: a midrib, a
/// pointed blade and a lit leading edge.
fn leaf(g: &mut Grid, root: (f32, f32), ang: f32, len: f32, wid: f32, ch: [u8; 3]) {
    let th = ang.to_radians();
    let (a, n) = ((th.cos(), -th.sin()), (th.sin(), th.cos()));
    let r = len.ceil() as i32 + 1;
    let (rx, ry) = (root.0.round() as i32, root.1.round() as i32);
    for dy in -r..=r {
        for dx in -1..=r {
            let (px, py) = (dx as f32, dy as f32);
            let s = px * a.0 + py * a.1;
            let d = px * n.0 + py * n.1;
            if !(-0.4..=len).contains(&s) {
                continue;
            }
            let w = wid * (PI * (s / len).clamp(0.0, 1.0)).sin().powf(0.7);
            if d.abs() > w + 0.3 {
                continue;
            }
            let c = if d.abs() < 0.5 {
                ch[0]
            } else if d < 0.0 && d < -(w - 1.0) && s > 0.3 * len {
                ch[2]
            } else {
                ch[1]
            };
            g.put(rx + dx, ry + dy, c);
        }
    }
}

/// A maple-key wing (a samara) at `ang` degrees: a seed knot at the root, a vein along the
/// leading edge and a papery blade widening to a rounded tip. `ch`: knot, vein, blade.
fn samara(g: &mut Grid, root: (f32, f32), ang: f32, len: f32, wid: f32, ch: [u8; 3]) {
    let th = ang.to_radians();
    let a = (th.cos(), -th.sin());
    // the blade stays on the trailing side through the whole beat (no flip at level)
    let n = (th.sin(), th.cos());
    let r = len.ceil() as i32 + 2;
    let (rx, ry) = (root.0.round() as i32, root.1.round() as i32);
    for dy in -r..=r {
        for dx in -1..=r {
            let (px, py) = (dx as f32, dy as f32);
            let s = px * a.0 + py * a.1;
            let d = px * n.0 + py * n.1;
            if !(-0.5..=len).contains(&s) {
                continue;
            }
            // (the blade starts past the knot: a sliver thinner than a pixel would flicker)
            let (k, k0) = (0.72 * len, 0.3 * len);
            let w = if s < k0 {
                0.0
            } else if s < k {
                (wid * ((s - k0) / (k - k0)).powf(0.8)).max(1.0)
            } else {
                wid * (1.0 - ((s - k) / (len - k)).powi(2)).max(0.0).sqrt()
            };
            if d < -0.5 || d > w + 0.2 {
                continue;
            }
            let c = if s < 1.2 {
                ch[0]
            } else if d < 0.5 {
                ch[1]
            } else {
                ch[2]
            };
            g.put(rx + dx, ry + dy, c);
        }
    }
}

/// The wing beat: four beats of 0.9 s, then a short glide (a continuous angle; the tip moves
/// under two pixels a frame at 16 fps). -1 the wings down, 1 up. The compact form's tiny wings
/// beat twice, slowly (1.3 s), then glide: a faster stroke would jump them a pixel at a time.
fn beat(t: f64, small: bool) -> f32 {
    let (n, p, glide) = if small { (2.0, 1.3, 0.9) } else { (4.0, 0.9, 0.6) };
    let ph = (t as f32).rem_euclid(n * p + glide);
    if ph < n * p { (TAU * ph / p).sin() } else { 0.0 }
}

/// How far the body sits below its lane this moment (px): the winged looks lift on each
/// downstroke; the others ride a slow swell (the kite on the wind, the noodle and the wisp
/// on their own undulation). The compact form only floats along its lane.
fn bob(look: u8, t: f64) -> f32 {
    match LOOKS[look as usize].name {
        "mochi" | "acorn" => 0.8 * beat(t, false),
        _ => 0.7 * (TAU * (t as f32 / 1.7).fract()).sin(),
    }
}

/// A ribbon body from `at` trailing right, a slow wave running down it (the Noodle).
fn ribbon(g: &mut Grid, at: (f32, f32), t: f64, small: bool) {
    let (n, amp, k) = if small { (11, 0.7, 0.45) } else { (20, 1.2, TAU / 13.0) };
    let ph = t as f32 * 2.4;
    let cy = |i: i32| at.1 + amp * (i as f32 / if small { 3.0 } else { 6.0 }).min(1.0) * (i as f32 * k - ph).sin();
    let x0 = at.0.round() as i32;
    for i in 0..n {
        let f = i as f32 / n as f32;
        let th = if small {
            if f < 0.6 { 2 } else { 1 }
        } else if f < 0.4 {
            3
        } else if f < 0.85 {
            2
        } else {
            1
        };
        let top = (cy(i) - th as f32 / 2.0).round() as i32 + if small { 1 } else { 0 };
        for r in 0..th {
            let mut ch = if r < (th + 1) / 2 { b'b' } else { b'l' };
            if th >= 3 && r == th - 1 {
                ch = b'l';
            }
            if r == 0 && th >= 2 && !small && i % 5 == 1 && f < 0.75 {
                ch = b'h';
            }
            if ch == b'l' && i % 3 == 0 && !small {
                ch = b'L';
            }
            g.put(x0 + i, top + r, ch);
        }
        // leaf fins along the back, sweeping back
        if !small && i % 6 == 3 && (0.1..0.8).contains(&f) {
            g.put(x0 + i, top - 1, b'g');
            g.put(x0 + i + 1, top - 2, b'i');
            g.put(x0 + i + 1, top - 1, b'G');
        }
    }
    // the tail leaf
    let (x, y) = (x0 + n, cy(n).round() as i32 + if small { 1 } else { 0 });
    let tip: &[(i32, i32, u8)] = if small { &[(0, 0, b'g'), (1, -1, b'g')] } else { &[(0, 0, b'G'), (1, -1, b'g'), (1, 0, b'g'), (2, -1, b'i')] };
    for &(dx, dy, ch) in tip {
        g.put(x + dx, y + dy, ch);
    }
}

/// The kite's string body with its leaf bows, and its whisker streamer.
fn kite_tail(g: &mut Grid, at: [(f32, f32); 2], t: f64, small: bool) {
    let ph = t as f32 * 2.2;
    let (sx, sy) = at[0];
    let n = if small { 9 } else { 16 };
    let y = |i: i32| -> i32 {
        let i = i as f32;
        if small {
            (sy + 0.7 * (i * 0.45 - ph).sin() * (i / 3.0).min(1.0)).round() as i32
        } else {
            (sy + i * 0.08 + 1.1 * (i * 0.5 - ph).sin() * (i / 3.0).min(1.0)).round() as i32
        }
    };
    let x0 = sx.round() as i32;
    for i in 0..n {
        g.put(x0 + i, y(i), b'j');
    }
    if small {
        g.put(x0 + n, y(n), b'Y');
        g.put(x0 + n + 1, y(n) - 1, b'Y');
        return;
    }
    for (k, big) in [(5, true), (10, false), (14, false)] {
        let (x, yy) = (x0 + k, y(k));
        let cells: &[(i32, i32, u8)] = if big {
            &[(0, -1, b'Y'), (-1, -2, b'd'), (0, -2, b'Y'), (1, -2, b'Y'), (1, -1, b'd'), (-1, -1, b'd'), (0, 1, b'd'), (1, 1, b'o'), (-1, 1, b'o')]
        } else {
            &[(0, -1, b'Y'), (1, -1, b'd'), (0, 1, b'd')]
        };
        for &(dx, dy, ch) in cells {
            g.put(x + dx, yy + dy, ch);
        }
    }
    let (x, yy) = (x0 + n, y(n));
    for &(dx, dy, ch) in &[(0, 0, b'd'), (0, -1, b'Y'), (1, -1, b'Y'), (1, 0, b'd')] {
        g.put(x + dx, yy + dy, ch);
    }
    // the whisker streams back from the kite's top corner
    let (wx, wy) = at[1];
    for i in 0..6 {
        let fi = i as f32;
        g.put(wx.round() as i32 + i, (wy + fi * 0.3 + 0.7 * (fi * 0.8 - ph - 1.0).sin() * (fi / 2.0).min(1.0)).round() as i32, b'x');
    }
}

/// The wisp's feathery tail, tapering, a ripple running down it. Each column keeps its
/// thickness and only shifts whole pixels (a sub-pixel edge would flicker).
fn plume(g: &mut Grid, at: (f32, f32), t: f64, small: bool) {
    let ph = t as f32 * 2.0;
    let (n, r0) = if small { (6, 1.3) } else { (10, 2.4) };
    let x0 = at.0.round() as i32;
    for i in 0..n {
        let fi = i as f32;
        let r = (r0 * (1.0 - fi / n as f32).powf(0.8) + 0.4).round().max(if i + 3 < n { 1.0 } else { 0.0 }) as i32;
        let cy = at.1 + if small { 0.5 * (fi * 0.6 - ph).sin() } else { 1.0 * (fi * 0.45 - ph).sin() * (fi / 4.0).min(1.0) - fi * 0.12 };
        let c = cy.round() as i32;
        for dy in -r..=r {
            // a feathery fringe: every other column is a pixel shorter at the edge
            if !small && r >= 2 && dy.abs() == r && i % 2 == 1 {
                continue;
            }
            let ch = if dy * 3 < -r {
                b'f'
            } else if dy * 2 < r {
                b'F'
            } else {
                b'G'
            };
            g.put(x0 + i, c + dy, ch);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_look(
    cv: &mut Canvas,
    li: u8,
    small: bool,
    at: (f32, f32),
    t: f64,
    md: Mood,
    (face, glint): (Face, f32),
    carrying: bool,
    vis: f32,
    hide: &dyn Fn(i32, i32) -> bool,
    depth: &dyn Fn(f32) -> f32,
) {
    let mut g = Grid::new();
    let (lk, b) = (&LOOKS[li as usize], &bodies()[li as usize][small as usize]);
    let a = b.at;
    let hot = md.hot;
    // behind the body: the far wing, the ribbon, the string, the plume
    match lk.name {
        "mochi" if !small => leaf(&mut g, a[1], 30.0 + 40.0 * beat(t + 0.08, false), 5.5, 1.6, *b"Qqq"),
        "acorn" if !small => samara(&mut g, a[1], 40.0 + 34.0 * beat(t + 0.08, false), 5.5, 1.9, *b"KVR"),
        "noodle" => ribbon(&mut g, a[0], t, small),
        "kite" => kite_tail(&mut g, a, t, small),
        "puff" => plume(&mut g, a[0], t, small),
        _ => {}
    }
    let lid = lk.lid;
    for &(x, y, ch) in &b.px {
        if matches!(ch, b'y' | b'z') {
            // the seed is drawn on its own (the same way it falls), so letting go changes
            // nothing but its motion; its cells stay part of the body (no outline at the gap)
            g.put(x as i32, y as i32, HOLE);
            continue;
        }
        let ch = match (face, ch) {
            (Face::Down, b'w' | b'W') => lid,
            (Face::Blink, b'w' | b'W' | b'E') => lid,
            (Face::Happy, b'w' | b'W' | b'e') => lid,
            (Face::Blink, b'e') if small => lid,
            _ => ch,
        };
        g.put(x as i32, y as i32, ch);
    }
    // in front: the near wing
    match lk.name {
        "mochi" => {
            let (len, wid) = if small { (4.0, 1.1) } else { (6.0, 2.0) };
            leaf(&mut g, a[0], 20.0 + 40.0 * beat(t, small), len, wid, *b"Ggi");
        }
        "acorn" => {
            let (len, wid) = if small { (4.0, 1.2) } else { (6.0, 2.2) };
            samara(&mut g, a[0], 28.0 + 34.0 * beat(t, small), len, wid, *b"kvr");
        }
        _ => {}
    }
    // the palette, lit for the mood (eyes, blush and the seed keep their colour)
    let mut pal = [WHITE; 128];
    for &(ch, c) in lk.pal {
        pal[ch as usize & 127] = hex(c);
    }
    let mood_c = |c: Rgb| {
        if hot {
            mix(mix(c, BLACK, 0.30), RED, 0.10)
        } else {
            let mut c = c;
            if md.dusk {
                c = mix(c, hex(0x4a3570), 0.15);
            }
            if md.night {
                c = mix(c, NIGHT, 0.30);
            }
            c
        }
    };
    // the kite's paper glows from within at night, like a lantern; the wisp holds moonlight
    let lantern = lk.name == "kite" && md.night && !hot;
    let moonlit = lk.name == "puff" && md.night && !hot;
    let (ax, ay) = (at.0 - OX as f32, at.1 - OY as f32);
    if (lantern || moonlit) && g.x1 >= g.x0 {
        let (cx, cy) = (at.0 + (b.x0 as f32 + b.x1 as f32) * 0.5, at.1 + (b.y0 as f32 + b.y1 as f32) * 0.5);
        let c = if lantern { hex(0xF5B84E) } else { hex(0xC8D4F0) };
        halo(cv, cx, cy, if small { 4.0 } else { 6.5 }, c, 0.07 * vis * depth(cx));
        halo(cv, cx, cy, if small { 2.5 } else { 4.5 }, c, 0.07 * vis * depth(cx));
    }
    let keep = |ch: u8| matches!(ch, b'y' | b'z' | b'w' | b'c');
    let glow = |ch: u8| (lantern && matches!(ch, b'Y' | b'd' | b'o' | b'c' | b'm')) || (moonlit && matches!(ch, b'F' | b'f' | b'G'));
    let oc = if hot { hex(0x120606) } else { mix(hex(0x141820), NIGHT, if md.night { 0.3 } else { 0.0 }) };
    for gy in g.y0 - 1..=g.y1 + 1 {
        for gx in g.x0 - 1..=g.x1 + 1 {
            let (px, py) = (ax + gx as f32, ay + gy as f32);
            if hide(px as i32, py as i32) {
                continue;
            }
            let vis = vis * depth(px);
            if vis <= 0.0 {
                continue;
            }
            let ch = g.at(gx, gy);
            if ch == HOLE {
                continue;
            }
            if ch == 0 {
                // a dark outline, tinted by what it borders, so it reads on any sky
                let n = [g.at(gx + 1, gy), g.at(gx - 1, gy), g.at(gx, gy + 1), g.at(gx, gy - 1)];
                if let Some(&src) = n.iter().find(|&&c| c > HOLE) {
                    cv.pa(px, py, mix(pal[src as usize & 127], oc, 0.72), 0.9 * vis);
                }
                continue;
            }
            let base = pal[ch as usize & 127];
            let mut c = if keep(ch) {
                if md.night && ch == b'w' { mix(base, NIGHT, 0.15) } else { base }
            } else if glow(ch) {
                mix(base, NIGHT, if lantern { 0.0 } else { 0.12 })
            } else {
                mood_c(base)
            };
            if glint < 1.0 && matches!(ch, b'w' | b'W') {
                c = mix(mood_c(pal[lk.lid as usize & 127]), c, glint);
            }
            // sky- or moonlight along its top, ember glow along its underside in the heat
            if !hot && g.at(gx, gy - 1) == 0 {
                c = mix(c, if md.night { hex(0xaab8dc) } else { WHITE }, if md.night { 0.22 } else { 0.15 });
            }
            if hot && g.at(gx, gy + 1) == 0 {
                c = mix(c, ORG, 0.35);
            }
            let sky = cv.get(px as i32, py as i32);
            cv.p(px, py, mix(c, sky, 1.0 - vis));
        }
    }
    #[cfg(test)]
    AT.with(|c| c.set((at.0 + (b.x0 as f32 + b.x1 as f32) * 0.5 - 12.0, at.1 + (b.y0 as f32 + b.y1 as f32) * 0.5)));
    if carrying {
        let a = vis * depth(at.0);
        if md.night || hot {
            halo(cv, at.0 + 0.5, at.1 + 0.5, 2.0, honey(), 0.12 * a);
        }
        seed_px(cv, li, small, at.0, at.1, a, SEED_LINE, md, hide);
    }
    // the heat: a bead of sweat forms at its brow and runs down (eased in and out)
    if hot {
        let ph = frac(t / 1.6);
        let k = smooth(0.0, 0.25, ph) * (1.0 - smooth(0.75, 1.0, ph));
        let (sx, sy) = (at.0 + b.x0 as f32 - 1.0, at.1 + b.y0 as f32 + (b.y1 - b.y0) as f32 * 0.3 + (ph * 3.0).floor());
        if !hide(sx as i32, sy as i32) {
            cv.pa(sx, sy, WATER2, 0.85 * k * vis * depth(sx));
        }
    }
    // the wisp sheds fluff that drifts off behind it
    if lk.name == "puff" && !small {
        let (tx, ty) = (at.0 + a[0].0 + 11.0, at.1 + a[0].1 - 2.0);
        for k in 0..3 {
            let ph = frac(t * 0.3 + k as f64 / 3.0);
            let al = smooth(0.0, 0.2, ph) * (1.0 - smooth(0.6, 1.0, ph)) * vis * depth(tx);
            let (fx, fy) = (tx + ph * 12.0, ty + (ph * 6.0 + k as f32 * 2.0).sin() * 1.2 - ph * 2.5);
            let fl = if md.night { mix(WHITE, hex(0xC8D4F0), 0.3) } else { mood_c(WHITE) };
            // (faint wisps: never a hard change against any sky)
            for (dx, dy, aa) in [(0.0, 0.0, 0.32), (-1.0, -1.0, 0.24), (1.0, -1.0, 0.24)] {
                cv.pa(fx + dx, fy + dy, fl, aa * al);
            }
            cv.pa(fx, fy + 1.0, mood_c(hex(0xC8A060)), 0.28 * al);
        }
    }
}

/// A seed's fall: it picks up speed to a terminal one under a pixel a frame (a seed drifts
/// rather than drops) and lands on the ground line. The wisp's floats down on a parachute.
struct Fall {
    sy0: f32,
    ground: f32,
    time: f32,
    chute: bool,
}

const FALL_EASE: f32 = 0.35;

impl Fall {
    fn new(w: &WyrmIn, sy0: f32, look: u8) -> Fall {
        let chute = LOOKS[look as usize].name == "puff";
        // px/s: under a pixel a frame at the default 16 fps, the same speed at any frame rate
        let v = 16.0 * if chute { 0.45 } else { 0.85 };
        let ground = (w.gy - 3) as f32;
        let dist = (ground - sy0).max(0.0);
        Fall { sy0, ground, time: dist / v + FALL_EASE, chute }
    }
    /// How far down it is `dt` s after letting go (lands at `time`).
    fn y(&self, dt: f32) -> f32 {
        let d = |t: f32| t - FALL_EASE * (1.0 - (-t / FALL_EASE).exp());
        let k = (d(dt.min(self.time)) / d(self.time).max(1e-3)).min(1.0);
        self.sy0 + (self.ground - self.sy0) * k
    }
}

/// how strong the seed's own outline is (carried, falling and landed alike)
const SEED_LINE: f32 = 1.0;

/// The carried seed's pixels (the same shape falls and lands), with a soft outline.
#[allow(clippy::too_many_arguments)]
fn seed_px(cv: &mut Canvas, look: u8, small: bool, x: f32, y: f32, a: f32, line: f32, md: Mood, hide: &dyn Fn(i32, i32) -> bool) {
    let lk = &LOOKS[look as usize];
    let body = &bodies()[look as usize][small as usize].px;
    let col = |ch: u8| lk.pal.iter().find(|p| p.0 == ch).map(|p| hex(p.1)).unwrap_or(WHITE);
    let has = |dx: i8, dy: i8| body.iter().any(|p| (p.0, p.1) == (dx, dy) && matches!(p.2, b'y' | b'z'));
    let oc = if md.hot { hex(0x120606) } else { hex(0x141820) };
    for &(dx, dy, ch) in body.iter().filter(|p| matches!(p.2, b'y' | b'z')) {
        for (ox, oy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (px, py) = (x + (dx + ox) as f32, y + (dy + oy) as f32);
            if !has(dx + ox, dy + oy) && !hide(px as i32, py as i32) {
                cv.pa(px, py, mix(col(b'y'), oc, 0.72), 0.9 * a * line);
            }
        }
        let _ = ch;
    }
    for &(dx, dy, ch) in body.iter().filter(|p| matches!(p.2, b'y' | b'z')) {
        let (px, py) = (x + dx as f32, y + dy as f32);
        if !hide(px as i32, py as i32) {
            cv.pa(px, py, col(ch), a);
        }
    }
}

/// A seed let go `dt` s ago from (bx, sy0): it falls onto the bed, a ring opens where it lands,
/// and it fades into the soil well before the flight ends.
fn drop_seed(cv: &mut Canvas, w: &WyrmIn, bx: f32, sy0: f32, dt: f32, look: u8) {
    let hon = honey();
    let vis = w.vis.clamp(0.0, 1.0) * smooth(0.0, 0.3, (1.0 - w.u) * w.dur);
    let f = Fall::new(w, sy0, look);
    let y = f.y(dt).round();
    let after = dt - f.time;
    // on the parachute it sways, less and less, and lands exactly on the bed
    let x = if f.chute { bx + ((dt / f.time).min(1.0) * TAU * 1.5).sin() * (1.0 - dt / f.time).max(0.0) * 1.2 } else { bx };
    let x = x.round();
    let a = vis * (1.0 - smooth(0.4, 1.6, after));
    if a <= 0.0 {
        return;
    }
    if w.md.night || w.md.hot {
        halo(cv, x + 0.5, y + 0.5, 2.0, hon, 0.12 * a);
    }
    if f.chute {
        // the parachute opens as it lets go and folds as it lands
        let pa = a * smooth(0.0, 0.5, dt) * (1.0 - smooth(-0.3, 0.0, after));
        let pc = if w.md.night { mix(WHITE, hex(0xC8D4F0), 0.3) } else { WHITE };
        cv.pa(x, y - 1.0, pc, 0.7 * pa);
        for (dx, k) in [(-1.0, 0.8), (0.0, 0.9), (1.0, 0.8)] {
            cv.pa(x + dx, y - 2.0, pc, k * pa);
        }
    }
    seed_px(cv, look, w.compact, x, y, a, SEED_LINE, w.md, &|_, _| false);
    if after >= 0.0 {
        let wr = (after / 0.7).min(1.0);
        if wr < 1.0 {
            let r = 1.5 + wr * 6.0;
            for q in 0..18 {
                let ang = q as f32 / 18.0 * TAU;
                cv.pa(bx + 0.5 + ang.cos() * r, f.ground + 0.5 + ang.sin() * r * 0.45, hon, 0.55 * (1.0 - wr) * vis);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The glide never steps more than a pixel a frame from the default 16 fps up, at any
    /// width, and it starts inside the crown and ends with the longest tail past the left edge.
    #[test]
    fn the_flight_moves_under_a_pixel_a_frame() {
        for fps in [16.0f32, 30.0, 60.0] {
            for (cx0, cx1, short) in [(60.0, 110.0, true), (130.0, 236.0, false), (420.0, 496.0, false)] {
                let f = Flight::plan((cx0, cx1), short);
                let n = (f.dur * fps).ceil() as i32;
                let mut last = f.x(0.0);
                for k in 1..=n {
                    let x = f.x(k as f32 / n as f32);
                    assert!(last - x <= 1.0 && x <= last, "fps {fps} crown {cx0}: {last} → {x}");
                    last = x;
                }
                assert!(f.x(0.0) > cx0 && f.x(1.0) <= -TAIL + 0.5, "{} .. {}", f.x(0.0), f.x(1.0));
            }
        }
    }

    /// Each look's seed is where the lane carries it, and lets go exactly over the bed.
    #[test]
    fn every_look_carries_its_seed_and_drops_it_on_the_bed() {
        for (i, l) in LOOKS.iter().enumerate() {
            for b in &bodies()[i] {
                assert!(b.px.iter().any(|p| (p.0, p.1) == (0, 0) && p.2 == b'y'), "{}: the seed is the anchor", l.name);
            }
            assert!(bodies()[i][0].px.iter().any(|p| p.2 == b'z'), "{}: a two-tone seed at full size", l.name);
            let f = Flight::plan((130.0, 236.0), false);
            let (jx, _) = jaw(i as u8, false, false);
            let u = f.u_at(28.0 + jx);
            assert!((f.x(u) - jx - 28.0).abs() < 0.01);
        }
    }
}
