//! The standard look's actors in the Sky Garden: the Lantern, the bees that wait for you (one
//! holds up a lantern, one whose turn it is sits on the post), and the bees that fly their
//! session's work (and the sister bee a sub-agent hatches). The standard code still decides
//! where they are and how they go (it describes them in `Canvas::actors`); this draws each one
//! the HD way (one outline, the light rig's tones, the sprouts' ink) at twice the standard
//! look's px, each moving at most 1 HD px a frame at 16 fps.
use super::play::PACE_FPS;
use super::px::*;
use super::sprites as S;
use crate::ui::canvas::{Actor, Canvas};

/// How long an actor takes to fade in when it first shows, and out when it's gone (s).
const FADE: f32 = 0.4;

/// Where each actor is drawn (HD px) and which way it faces.
#[derive(Default)]
pub struct Cast {
    at: FxMap<u64, Mover>,
    last_t: Option<f64>,
    /// tests: what was drawn this frame (key, HD x, HD y)
    #[cfg(test)]
    pub drawn: Vec<(String, f32, f32)>,
    /// tests: how far each has faded in this frame (key, 0..1)
    #[cfg(test)]
    pub fades: Vec<(String, f32)>,
}

struct Mover {
    x: f32,
    y: f32,
    /// facing (-1 / 1), and how far it has gone the other way since (a turn takes 1.5 px)
    d: f32,
    back: f32,
    seen: bool,
    /// how long it has been on show, and since it was last described (it fades out there)
    age: f32,
    gone: f32,
    last: Option<Actor>,
}

/// The HD point of a standard-look point: the middle of its 2×2 block.
fn hd(x: f32, y: f32) -> (f32, f32) {
    (2.0 * x + 1.0, 2.0 * y + 1.0)
}

impl Cast {
    /// Draw this frame's actors. `calm`: held still (a frame a tick), so they snap to place.
    /// A bee is one bee per session whatever it is doing (working, waiting, flying home), so it
    /// carries on from where it was; one that first shows fades in, and one that's no longer
    /// described fades out where it was.
    pub fn draw(&mut self, cv: &mut Canvas, l: &Light, actors: &[Actor], t: f64, calm: bool) {
        #[cfg(test)]
        self.drawn.clear();
        #[cfg(test)]
        self.fades.clear();
        let dt = self.last_t.map(|p| (t - p).clamp(0.0, 0.25) as f32).unwrap_or(0.0);
        self.last_t = Some(t);
        let step = PACE_FPS * dt;
        for m in self.at.values_mut() {
            m.seen = false;
        }
        // specks under the bees, the bees, then the lanterns in front
        for a in actors {
            if let Actor::Speck { x, y, c, a } = *a {
                let (x, y) = hd(x, y);
                cv.pa(x, y, c, a);
                for (ox, oy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                    cv.pa(x + ox, y + oy, c, 0.3 * a);
                }
            }
        }
        for lanterns in [false, true] {
            for act in actors {
                let (id, x, y, face) = match *act {
                    Actor::Bee { id, x, y, face, .. } if !lanterns => (id, hd(x + 1.0, y).0, hd(x + 1.0, y).1, face),
                    Actor::Lantern { id, x, y, .. } if lanterns => (id, hd(x + 1.0, y).0, hd(x + 1.0, y).1, 1.0),
                    _ => continue,
                };
                // (two described alike in one frame, e.g. a session back at work while its bee
                // is still flying home: the second is its own)
                let mut id = id;
                while self.at.get(&id).is_some_and(|m| m.seen) {
                    id = id.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1);
                }
                let (x, y, d, k) = self.go(id, (x, y), face, step, dt, calm, act);
                draw_one(cv, l, act, x, y, d, k, t);
                #[cfg(test)]
                {
                    let key = if lanterns { format!("lantern:{id}") } else { format!("bee:ld{id}") };
                    self.fades.push((key.clone(), k));
                    self.drawn.push((key, x, y));
                }
            }
            // the ones no longer described fade out where they were
            for (_id, m) in self.at.iter_mut().filter(|(_, m)| !m.seen) {
                let Some(act) = m.last.as_ref() else { continue };
                if matches!(act, Actor::Lantern { .. }) != lanterns {
                    continue;
                }
                m.gone += if calm { FADE } else { dt };
                let k = 1.0 - m.gone / FADE;
                if k > 0.0 {
                    draw_one(cv, l, act, m.x.round(), m.y.round(), m.d, k, t);
                    #[cfg(test)]
                    {
                        let key = if lanterns { format!("lantern:{_id}") } else { format!("bee:ld{_id}") };
                        self.fades.push((key.clone(), k));
                        self.drawn.push((key, m.x.round(), m.y.round()));
                    }
                }
            }
        }
        self.at.retain(|_, m| m.seen || m.gone < FADE);
    }

    /// Where actor `id` is drawn this frame: toward `to` at most `step` px (Chebyshev), from
    /// where it was; a newcomer starts there. Faces `face`, or (0) the way it goes. Also how far
    /// it has faded in (0..1).
    #[allow(clippy::too_many_arguments)]
    fn go(&mut self, id: u64, to: (f32, f32), face: f32, step: f32, dt: f32, calm: bool, act: &Actor) -> (f32, f32, f32, f32) {
        let m = self.at.entry(id).or_insert(Mover { x: to.0, y: to.1, d: 1.0, back: 0.0, seen: false, age: 0.0, gone: 0.0, last: None });
        let (dx, dy) = (to.0 - m.x, to.1 - m.y);
        let far = dx.abs().max(dy.abs());
        let k = if calm || far <= step { 1.0 } else { step / far };
        let mx = dx * k;
        (m.x, m.y) = (m.x + mx, m.y + dy * k);
        if face != 0.0 {
            (m.d, m.back) = (face, 0.0);
        } else if mx * m.d < 0.0 {
            m.back += mx.abs();
            if m.back >= 1.5 {
                (m.d, m.back) = (-m.d, 0.0);
            }
        } else if mx != 0.0 {
            m.back = 0.0;
        }
        m.seen = true;
        m.gone = 0.0;
        m.age = if calm { FADE } else { (m.age + dt).min(FADE) };
        m.last = Some(act.clone());
        (m.x.round(), m.y.round(), m.d, ease(m.age / FADE))
    }
}

/// One actor at (x, y) (HD px), facing `d`, at `k` of its own strength.
#[allow(clippy::too_many_arguments)]
fn draw_one(cv: &mut Canvas, l: &Light, act: &Actor, x: f32, y: f32, d: f32, k: f32, t: f64) {
    match *act {
        Actor::Bee { bob, fly, small, a, basket, lamp, glint, glow, .. } => {
            let a = a * k;
            let y = y + bob.min(1.0);
            if let Some((c, g)) = glow {
                cv.glow(x, y, 13.0, c, (1.6 * g).min(0.45) * k);
            }
            if small {
                sister(cv, l, x, y, t, d, a);
            } else if fly {
                let b = S::bee_spr(l, x, y, t, d, basket);
                for &(wx, wy, c, wa) in &b.wings {
                    cv.pa(wx as f32, wy as f32, c, wa * a);
                }
                b.body.blit(cv, None, a);
            } else {
                S::bee_rest(cv, l, x, y, d, &crate::ui::bee_life::Look::default(), a);
            }
            if let Some((core, la, halo)) = lamp {
                hand_lamp(cv, l, x + 8.0 * d, y + 3.0, core, la * a, halo * a);
            }
            if let Some((c, ga, side)) = glint {
                let (gx, gy) = if side == 0.0 { (x, y - 12.0) } else { (x + 11.0 * side, y - 4.0) };
                sparkle(cv, gx, gy, c, ga * a);
            }
        }
        Actor::Lantern { bob, alert, g, a, night, ring, .. } => lantern(cv, l, x, y + bob.min(1.0), alert, g, a * k, night, ring * k),
        Actor::Speck { .. } => {}
    }
}

/// A sparkle: a bright point and four faint arms.
fn sparkle(cv: &mut Canvas, x: f32, y: f32, c: Rgb, a: f32) {
    cv.pa(x, y, c, a);
    for (ox, oy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        cv.pa(x + ox, y + oy, c, 0.45 * a);
    }
}

/// The sister bee a sub-agent hatches: a little bee (7 px across) with one beating wing, drawn
/// at `a`, facing `d`.
fn sister(cv: &mut Canvas, l: &Light, x: f32, y: f32, t: f64, d: f32, a: f32) {
    let (lx, ly, lz) = l.l3(x, y, 0.9);
    let [sh, md, lt, _] = l.ramp4(hx(0xF8C650));
    let stripe = l.char_shade(hx(0x3a2616), 0.6);
    let mut s = Spr::new();
    for yy in -2..3i32 {
        for xx in -3..4i32 {
            let (u, v) = (xx as f32 / 3.4, yy as f32 / 2.6);
            if u * u + v * v > 1.0 {
                continue;
            }
            let nz = (1.0 - u * u - v * v).max(0.0).sqrt();
            let diff = u * lx * d + v * ly + nz * lz;
            let c = if xx == -1 || xx == -3 {
                stripe
            } else if diff < 0.2 {
                sh
            } else if diff < 0.6 {
                md
            } else {
                lt
            };
            s.p(x + xx as f32 * d, y + yy as f32, c);
        }
    }
    s.p(x + 2.0 * d, y - 3.0, stripe);
    s.outline(lx * d, ly, hx(0x2a1a0c), 0.78, 0.42);
    s.over(x + 2.0 * d, y - 1.0, hx(0x1a1410));
    s.over(x + d, y + 1.0, mix(md, BLUSH, 0.75));
    let wc = mix(WHITE, l.m.sky[3], 0.2);
    let up = ((t / 0.2).floor() as i64).rem_euclid(2) == 0;
    let wing: &[(f32, f32)] =
        if up { &[(-1.0, -3.0), (0.0, -3.0), (-1.0, -4.0), (0.0, -4.0), (-2.0, -4.0)] } else { &[(-1.0, -3.0), (-2.0, -3.0), (-3.0, -3.0), (-2.0, -2.0)] };
    for &(ox, oy) in wing {
        let (wx, wy) = (x + ox * d, y + oy);
        if !s.has(rnd(wx), rnd(wy)) {
            cv.pa(wx, wy, wc, 0.62 * a);
        }
    }
    s.blit(cv, None, a);
}

/// The lantern a waiting bee holds up: a little amber lamp (5 px wide) hanging from a 2-px
/// string at (x, y), its cap and base in the rig's light, its paper glowing `core`; drawn at
/// `a`, in a breathing glow of strength `halo`.
#[allow(clippy::too_many_arguments)]
fn hand_lamp(cv: &mut Canvas, l: &Light, x: f32, y: f32, core: Rgb, a: f32, halo: f32) {
    if a <= 0.0 {
        return;
    }
    let (x, y) = (x.round(), y.round());
    cv.glow(x, y + 6.0, 11.0, hx(0xFFD58A), (1.4 * halo).min(0.5));
    let cap = l.char_shade(hx(0x4a3424), 0.6);
    let side = mix(core, hx(0xC9782A), 0.5);
    let hi = mix(core, WHITE, 0.35);
    let mut s = Spr::new();
    s.p_soft(x, y, cap);
    s.p_soft(x, y + 1.0, cap);
    for ox in -1..2 {
        s.p(x + ox as f32, y + 2.0, cap);
        s.p(x + ox as f32, y + 7.0, cap);
    }
    for (row, half) in [(3, 1i32), (4, 2), (5, 2), (6, 1)] {
        for ox in -half..half + 1 {
            let c = match ox.abs() {
                0 if row < 5 => hi,
                0 | 1 if half == 2 => core,
                _ => side,
            };
            s.p(x + ox as f32, y + row as f32, c);
        }
    }
    let (lx, ly) = l.dir2(x, y);
    s.outline(lx, ly, INK, 0.78, 0.42);
    s.blit(cv, None, a);
}

/// The Lantern: a paper lantern 7 px wide hanging from its thread, its top at (x, y): a dark
/// cap and base in the rig's light, ribbed paper that glows from the middle with its breath `g`,
/// a tassel; one outline in the sprouts' ink; a soft halo, stronger at night; the `!`
/// spotlight's ring of strength `ring`. Mint, or amber when `alert`. Drawn at `a`.
#[allow(clippy::too_many_arguments)]
fn lantern(cv: &mut Canvas, l: &Light, x: f32, y: f32, alert: bool, g: f32, a: f32, night: bool, ring: f32) {
    let (lit, core, side, cap, halo, loud) = if alert {
        (hx(0xF6B54C), hx(0xFFF0C4), hx(0xC9782A), hx(0x6E3C16), hx(0xFFC766), 1.0)
    } else {
        (hx(0x86DDBC), hx(0xE2FFF2), hx(0x3F9C7C), hx(0x2A5A48), hx(0x9BF0D0), 0.8)
    };
    let a = a * loud;
    if a <= 0.0 {
        return;
    }
    let (x, y) = (x.round(), y.round());
    let cy = y + 5.0;
    // the halo behind: stronger at night; by day a pale glow that reads as light on the sky
    let hk = if night { 0.42 } else { 0.28 } * (0.45 + 0.55 * g) * a * if alert { 1.0 } else { 0.7 };
    cv.glow(x, cy, 15.0, if night { halo } else { mix(halo, core, 0.7) }, hk);
    if ring > 0.0 {
        for yy in -13..14i32 {
            for xx in -13..14i32 {
                let r = (xx as f32).hypot(yy as f32);
                if (r - 12.0).abs() < 0.55 {
                    cv.pa(x + xx as f32, cy + yy as f32, halo, ring);
                }
            }
        }
    }
    let capc = l.char_shade(cap, 0.55);
    let c = mix(lit, core, 0.25 + 0.75 * g);
    let mut s = Spr::new();
    // the thread (not part of the silhouette: the outline goes round the cap)
    for k in 0..3 {
        s.p_soft(x, y - 3.0 + k as f32, mix(capc, l.m.key, 0.15));
    }
    for ox in -1..2 {
        s.p(x + ox as f32, y, capc);
    }
    // the paper: rounded, ribbed, lit from the middle
    for (row, half) in [(1, 2i32), (2, 3), (3, 3), (4, 3), (5, 3), (6, 3), (7, 2)] {
        for ox in -half..half + 1 {
            let k = ox.abs();
            let mut p = match k {
                0 => c,
                1 => mix(lit, c, 0.6),
                2 => mix(lit, side, 0.35),
                _ => side,
            };
            if row == 1 || row == 7 {
                p = mix(p, side, 0.3);
            }
            if row == 3 || row == 5 {
                p = mix(p, side, 0.18);
            }
            s.p(x + ox as f32, y + row as f32, p);
        }
    }
    for ox in -1..2 {
        s.p(x + ox as f32, y + 8.0, capc);
    }
    let (lx, ly) = l.dir2(x, cy);
    s.outline(lx, ly, INK, 0.78, 0.42);
    // the tassel, after the outline (a fine line)
    s.over(x, y + 10.0, mix(side, capc, 0.3));
    s.over(x, y + 11.0, mix(side, capc, 0.5));
    s.blit(cv, None, a);
}
