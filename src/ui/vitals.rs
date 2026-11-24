//! Vital signs on the sprout: what a run's loss curve says (progress::Health), drawn on the
//! 11×9 character. Plateau: pale, drooping leaves, a slower sway and bored half-lidded eyes.
//! Spike: one startled hop with a small "!" (≤ 0.6 s), then a worried brow while it lasts.
//! NaN: sick: a violet-grey pallor with two soft spots, grey-violet leaves, weary eyes and a
//! fever thermometer. Every look crossfades over 1.5 s; nothing pops.
use super::canvas::Canvas;
use super::color::*;
use crate::progress::Health;
use std::collections::HashMap;

/// seconds for a look to fade fully in or out
const FADE: f32 = 1.5;
/// the startle at the start of a spike
const FLINCH: f64 = 0.6;
const SICK: Rgb = hex(0xA680D8);
const SICK_LEAF: Rgb = hex(0x8A76A6);
const SICK_TIP: Rgb = hex(0xB0A6BE);
const BORED_LEAF: Rgb = hex(0x9DAE52);
const BORED_TIP: Rgb = hex(0xD3D68C);

/// How strongly each health look shows right now (eased 0..1), and the startle's progress.
#[derive(Clone, Copy, Default, Debug)]
pub struct Look {
    pub plateau: f32,
    pub worry: f32,
    pub sick: f32,
    /// 0..1 through the spike's startle, while it plays
    pub flinch: Option<f32>,
}

struct Entry {
    w: [f32; 3],
    t: f64,
    h: Health,
    since: f64,
}

/// Per-sprout fade state (keyed by run key; a handful of entries).
#[derive(Default)]
pub struct Vitals {
    m: HashMap<String, Entry>,
}

fn target(h: Health) -> [f32; 3] {
    [(h == Health::Plateau) as u8 as f32, matches!(h, Health::Spike | Health::Nan) as u8 as f32, (h == Health::Nan) as u8 as f32]
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Vitals {
    /// Advance this sprout's fades to time `t` and return its look.
    pub fn look(&mut self, key: &str, h: Health, t: f64) -> Look {
        if !self.m.contains_key(key) {
            if self.m.len() > 256 {
                self.m.clear();
            }
            // first sight: show the state as it is (no fade, no startle)
            self.m.insert(key.to_string(), Entry { w: target(h), t, h, since: f64::NEG_INFINITY });
        }
        let e = self.m.get_mut(key).expect("inserted above");
        let dt = ((t - e.t) as f32).clamp(0.0, 0.5);
        e.t = t;
        if h != e.h {
            if h == Health::Spike {
                e.since = t;
            }
            e.h = h;
        }
        let tg = target(h);
        for k in 0..3 {
            let step = dt / FADE;
            e.w[k] = if e.w[k] < tg[k] { (e.w[k] + step).min(tg[k]) } else { (e.w[k] - step).max(tg[k]) };
        }
        let u = (t - e.since) / FLINCH;
        Look { plateau: smooth(e.w[0]), worry: smooth(e.w[1]), sick: smooth(e.w[2]), flinch: (0.0..1.0).contains(&u).then_some(u as f32) }
    }
}

impl Look {
    /// the body's colour: a sickly violet-grey pallor
    pub fn body(&self, body: Rgb) -> Rgb {
        mix(body, SICK, 0.8 * self.sick)
    }
    /// leaf and tip colours: pale yellow-green when bored, grey-violet when sick
    pub fn leaves(&self, lc: Rgb, tc: Rgb) -> (Rgb, Rgb) {
        let lc = mix(mix(lc, BORED_LEAF, 0.7 * self.plateau), SICK_LEAF, 0.8 * self.sick);
        let tc = mix(mix(tc, BORED_TIP, 0.7 * self.plateau), SICK_TIP, 0.8 * self.sick);
        (lc, tc)
    }
    /// leaves hang (a pose, switched halfway through the fade)
    pub fn droop(&self) -> bool {
        self.plateau > 0.5 || self.sick > 0.5
    }
    /// sway amplitude factor: a not-learning run barely moves
    pub fn sway(&self) -> f32 {
        1.0 - 0.6 * self.plateau - 0.4 * self.sick
    }
    /// the startle: a quick 2-px hop in the first 0.4 s of a spike
    pub fn hop(&self) -> f32 {
        match self.flinch {
            Some(u) if u < 0.66 => (std::f32::consts::PI * u / 0.66).sin() * 2.0,
            _ => 0.0,
        }
    }
    /// the face is replaced by a health face (bored or sick) past the fade's midpoint
    pub fn face(&self) -> bool {
        self.plateau > 0.5 || self.sick > 0.5
    }
}

/// Draw the bored or sick face (eyes, mouth, cheeks) over sprite origin (bx, tt).
pub fn face(cv: &mut Canvas, bx: f32, tt: f32, body: Rgb, l: &Look, t: f64, ifl: f64) {
    let e = |cv: &mut Canvas, x: f32, y: f32, c: Rgb| cv.p(bx + x, tt + y, c);
    if l.sick > 0.5 {
        // weary eyes: a heavy lid line over violet bags
        let bag = mix(body, VIOLET, 0.35);
        for x0 in [2.0, 7.0] {
            e(cv, x0, 4.0, EYE);
            e(cv, x0 + 1.0, 4.0, EYE);
            e(cv, x0, 5.0, bag);
            e(cv, x0 + 1.0, 5.0, bag);
        }
        // pale cheeks instead of blush
        e(cv, 1.0, 6.0, mix(body, PET, 0.3));
        e(cv, 9.0, 6.0, mix(body, PET, 0.3));
        // a fever thermometer from the corner of the mouth, tilted up; the reading glows red
        e(cv, 4.0, 7.0, MOUTH);
        e(cv, 5.0, 7.0, WHT);
        e(cv, 6.0, 7.0, WHT);
        e(cv, 7.0, 6.0, mix(WHT, RED, 0.35));
        let glow = 0.75 + 0.25 * ((t * 1.4 + ifl) as f32).sin();
        e(cv, 8.0, 6.0, mix(SHADE, RED, glow));
    } else {
        // bored: lids half down, eyes looking at the ground, a flat little mouth
        let lid = mix(body, EYE, 0.55);
        for x0 in [2.0, 7.0] {
            e(cv, x0, 4.0, lid);
            e(cv, x0 + 1.0, 4.0, lid);
            e(cv, x0, 5.0, EYE);
            e(cv, x0 + 1.0, 5.0, EYE);
        }
        for x in [4.0, 5.0, 6.0] {
            e(cv, x, 7.0, MOUTH);
        }
    }
}

/// Marks drawn over any awake face: the worried brow, the sick spots, the startle's "!".
pub fn marks(cv: &mut Canvas, bx: f32, tt: f32, body: Rgb, l: &Look) {
    if l.worry > 0.02 {
        // inner ends raised
        let bc = mix(body, EYE, 0.6);
        for (x, y) in [(2.0, 2.0), (3.0, 1.0), (7.0, 1.0), (8.0, 2.0)] {
            cv.pa(bx + x, tt + y, bc, l.worry);
        }
    }
    if l.sick > 0.02 {
        let sc = mix(body, VIOLET, 0.5);
        for (x, y) in [(8.0, 3.0), (2.0, 7.0)] {
            cv.pa(bx + x, tt + y, sc, 0.8 * l.sick);
        }
    }
    if let Some(u) = l.flinch {
        // a small "!" beside the head: holds, then fades over the last third
        let a = if u < 0.6 { 1.0 } else { 1.0 - (u - 0.6) / 0.4 };
        cv.pa(bx + 12.0, tt - 4.0, ORG, a);
        cv.pa(bx + 12.0, tt - 3.0, ORG, a);
        cv.pa(bx + 12.0, tt - 1.0, ORG, a);
        cv.pa(bx + 11.0, tt - 2.0, YEL, 0.4 * a);
        cv.pa(bx + 13.0, tt - 2.0, YEL, 0.4 * a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossfades_and_flinches_once() {
        let mut v = Vitals::default();
        let l = v.look("a", Health::Good, 0.0);
        assert_eq!(l.sick, 0.0);
        let mut t = 0.0;
        let mut last = 0.0;
        // NaN fades in over 1.5 s, monotonically
        while t < 2.0 {
            t += 1.0 / 12.0;
            let l = v.look("a", Health::Nan, t);
            assert!(l.sick >= last);
            last = l.sick;
        }
        assert!((last - 1.0).abs() < 1e-6);
        let l = v.look("a", Health::Spike, 2.05);
        assert!(l.flinch.is_some() && l.sick > 0.9);
        assert!(v.look("a", Health::Spike, 2.7).flinch.is_none());
        assert!(v.look("a", Health::Spike, 2.75).worry > 0.99);
    }
}
