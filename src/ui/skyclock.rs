//! The sky clock (v2): the sun (or moon) already walks a dial of the day, about 12.5 design px
//! per hour. Each running run's predicted finish is a tiny petal-star on that arc, at the hour it
//! will finish, in the run's colour; a project's last finish (the batch) is a bigger flower-star.
//! As the day goes by the sun travels toward the marks; when it reaches one, that run blooms.
//!
//! Marks are computed on the data tick (finish times in unix hours) and only eased per frame:
//! they glide when an ETA changes (ease-out, never more than ~10 px/s), fade in where they first
//! appear, fly into the sun when their run finishes and fade where they stand when it wilts.
//! Marks past the arc's end (after sunset / sunrise) gather at the horizon as a small cluster.
use super::canvas::Canvas;
use super::color::*;
use crate::progress::Status;
use std::f32::consts::PI;

/// `ROOTOP_HOUR=17.5` pins the local hour of the garden's sky (README shots, checking dusk/night).
pub fn hour_at(unix: f64) -> f64 {
    static H: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    H.get_or_init(|| std::env::var("ROOTOP_HOUR").ok().and_then(|v| v.parse().ok())).unwrap_or_else(|| crate::fmt::local_hour(unix))
}

/// One run, as the data tick sees it.
pub struct Feed<'a> {
    pub key: &'a str,
    pub proj: &'a str,
    pub eta: Option<f64>,
    pub status: Status,
    pub teal: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Run,
    Teal,
    Asleep,
}

struct Mark {
    key: String,
    proj: String,
    /// predicted finish (unix hours): the target, and the eased value drawn
    fin: f64,
    cur: f64,
    look: Look,
    /// last finish of its project (with two or more marks): drawn as the flower
    batch: bool,
    /// scene time it appeared (fade-in), or NaN until first drawn
    born: f64,
    /// (scene time, flies into the sun) once the run finished / wilted / vanished
    gone: Option<(f64, bool)>,
    /// a stable phase for the twinkle
    ph: f32,
    /// eased pale-blue blend (stalled)
    asleep: f32,
}

/// What the scene knows this frame (built by `Garden::draw`).
pub struct Geo {
    pub w: i32,
    pub gy: i32,
    pub hour: f64,
    pub t: f64,
    pub night: bool,
    pub hell: bool,
    pub compact: bool,
    /// scene px per cell column (2 in graphics mode: glyphs are drawn 2x)
    pub pxc: i32,
    /// the HUD pills' box (scene px): x0..x1, above `pill_bottom`
    pub pill_x0: f32,
    pub pill_x1: f32,
    pub pill_bottom: f32,
    pub crown_x0: f32,
    pub crown_oy: f32,
}

#[derive(Default)]
pub struct SkyClock {
    marks: Vec<Mark>,
    /// unix hours at the last data tick
    now_h: f64,
    last_t: f64,
    /// where the thermometer floated last frame (x, y, small)
    pub thermo: Option<(f32, f32, bool)>,
    /// motion: the cluster's presence, glide and last (count) — it fades in and out and glides
    /// when its place moves (to the crown's edge, aside for the thermometer)
    cl_fade: super::motion::Fade,
    cl_glide: super::motion::Glide,
    cl_n: usize,
}

const FADE_IN: f64 = 0.9;
const FLY: f64 = 1.6;
const FADE: f64 = 0.8;

impl SkyClock {
    /// Data tick: update the targets. `t` is the scene time, `when` the snapshot's unix time.
    pub fn feed<'a>(&mut self, t: f64, when: f64, runs: impl Iterator<Item = Feed<'a>>) {
        let now_h = when / 3600.0;
        // the ETA blend is per second, not per tick: 35% per 2 s (the tick it was tuned on)
        let dt = if self.now_h > 0.0 { ((now_h - self.now_h) * 3600.0).clamp(0.0, 10.0) } else { 2.0 };
        let k = 1.0 - 0.65f64.powf(dt / 2.0);
        self.now_h = now_h;
        let mut seen: Vec<usize> = vec![];
        for r in runs {
            let i = self.marks.iter().position(|m| m.key == r.key && m.gone.is_none());
            match (r.status, i) {
                (Status::Running, _) if r.eta.is_some() => {
                    let fin = now_h + r.eta.unwrap_or(0.0) / 3600.0;
                    let look = if r.teal { Look::Teal } else { Look::Run };
                    let i = match i {
                        Some(i) => {
                            let m = &mut self.marks[i];
                            // smoothed on the tick too: a noisy rate does not make the mark wander
                            m.fin = if m.look == Look::Asleep { fin } else { m.fin + (fin - m.fin) * k };
                            m.look = look;
                            i
                        }
                        None => {
                            let ph = r.key.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 628;
                            self.marks.push(Mark {
                                key: r.key.to_string(),
                                proj: r.proj.to_string(),
                                fin,
                                cur: fin,
                                look,
                                batch: false,
                                born: f64::NAN,
                                gone: None,
                                ph: ph as f32 / 100.0,
                                asleep: 0.0,
                            });
                            self.marks.len() - 1
                        }
                    };
                    seen.push(i);
                }
                // asleep: its ETA is unknown; keep the last mark, pale and still
                (Status::Running | Status::Stalled, Some(i)) => {
                    self.marks[i].look = Look::Asleep;
                    seen.push(i);
                }
                (Status::Done, Some(i)) => self.marks[i].gone = Some((t, true)),
                _ => {}
            }
        }
        for (i, m) in self.marks.iter_mut().enumerate() {
            if m.gone.is_none() && !seen.contains(&i) {
                m.gone = Some((t, false)); // wilted or vanished: fade where it stands
            }
        }
        self.marks.retain(|m| m.gone.is_none_or(|(g, fly)| t < g + if fly { FLY } else { FADE } + 0.1));
        // each project's last finish is the batch flower (two or more live marks)
        for m in self.marks.iter_mut() {
            m.batch = false;
        }
        let live = |m: &Mark| m.gone.is_none() && m.look != Look::Asleep;
        let mut projs: Vec<&str> = self.marks.iter().filter(|m| live(m)).map(|m| m.proj.as_str()).collect();
        projs.sort();
        projs.dedup();
        let projs: Vec<String> = projs.into_iter().map(String::from).collect();
        for p in projs {
            let idx: Vec<usize> = (0..self.marks.len()).filter(|&i| live(&self.marks[i]) && self.marks[i].proj == p).collect();
            if idx.len() >= 2
                && let Some(&j) = idx.iter().max_by(|&&a, &&b| self.marks[a].fin.total_cmp(&self.marks[b].fin))
            {
                self.marks[j].batch = true;
            }
        }
    }

    /// Any marks to draw (so the scene can skip the work)?
    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    pub fn draw(&mut self, cv: &mut Canvas, g: &Geo) {
        let dt = if self.last_t > 0.0 { (g.t - self.last_t).clamp(0.0, 0.25) } else { 0.0 };
        self.last_t = g.t;
        if self.marks.is_empty() || g.gy < 8 {
            return;
        }
        let (w, gy) = (g.w as f32, g.gy as f32);
        let sx = |x: f32| x * w / 170.0;
        let sk = |y: f32| y * gy / 44.0;
        // the arc of the body in the sky now (the same as the sun's / moon's in `draw_sky`)
        let raw = if g.night { ((g.hour - 18.0 + 24.0) % 24.0) / 12.0 } else { (g.hour - 6.0) / 12.0 } as f32;
        let arc = |u: f32| -> (f32, f32) {
            let x = sx(10.0 + u * 150.0);
            let y = if g.night { sk(24.0 - (PI * u).sin() * 17.0) } else { sk(30.0 - (PI * u).sin() * 22.0) };
            (x, y)
        };
        let u_sun = raw.clamp(0.0, 1.0);
        let px_u = sx(150.0); // scene px per unit of u (12 h)
        let pxph = px_u as f64 / 12.0;
        let sun_r = if g.night { 2.0 } else { 4.0 };
        // a mark never sits under the sun: at least its rim away
        let u_min = u_sun + (sun_r + 3.0) / px_u;
        // the visible arc ends at the horizon, or where it dips behind the tree's crown: marks
        // further on gather there as a small cluster (they are never hidden behind the crown)
        let mut u_end = 0.97f32;
        for i in 0..=48 {
            let u = u_sun.min(0.9) + (0.97 - u_sun.min(0.9)) * i as f32 / 48.0;
            let (x, y) = arc(u);
            if x > g.crown_x0 - 6.0 && y > g.crown_oy - 3.0 {
                u_end = u;
                break;
            }
        }
        // the next body's arc (moon after the sun, sun after the moon) and where it meets the crown
        let arc2 = |u: f32| -> (f32, f32) {
            let x = sx(10.0 + u * 150.0);
            let y = if g.night { sk(30.0 - (PI * u).sin() * 22.0) } else { sk(24.0 - (PI * u).sin() * 17.0) };
            (x, y)
        };
        let mut u_end2 = 0.97f32;
        for i in 0..=48 {
            let u = 0.97 * i as f32 / 48.0;
            let (x, y) = arc2(u);
            if x > g.crown_x0 - 6.0 && y > g.crown_oy - 3.0 {
                u_end2 = u;
                break;
            }
        }
        let k = if g.pxc > 1 { 2 } else { 1 };
        // ease the drawn finish toward the target: ease-out, at most ~10 scene px per second
        let max_h = 10.0 * dt / pxph.max(0.1);
        let now_h = self.now_h;
        for m in self.marks.iter_mut() {
            let target = match m.gone {
                Some((_, true)) => now_h - 0.2, // into the sun
                _ => m.fin,
            };
            let step = (target - m.cur) * (1.0 - (-dt * 2.2).exp());
            m.cur += step.clamp(-max_h, max_h);
            let want = if m.look == Look::Asleep { 1.0 } else { 0.0 };
            m.asleep += (want - m.asleep) * (1.0 - (-dt * 2.0).exp()) as f32;
            if m.born.is_nan() {
                m.born = g.t;
            }
        }
        // where each mark sits (u along the arc; beyond the end: the cluster)
        let u_of = |m: &Mark| raw + ((m.cur - now_h) / 12.0) as f32;
        let mut beyond = 0usize;
        let mut far_u = u_sun;
        let ember = mix(YEL, ORG, 0.35);
        let occl = |x: f32, y: f32, thermo: Option<(f32, f32, bool)>| -> f32 {
            let mut a = 1.0f32;
            if y < g.pill_bottom + 2.0 && x > g.pill_x0 - 2.0 && x < g.pill_x1 + 2.0 {
                a *= ((y - g.pill_bottom) / 2.0).clamp(0.0, 1.0);
            }
            if let Some((tx, ty, small)) = thermo {
                let (hw, hh) = if small { (5.0, 13.0) } else { (7.0, 18.0) };
                if (x - tx).abs() < hw + 1.0 && y > ty - 4.0 && y < ty + hh {
                    a = 0.0;
                }
            }
            if y > g.crown_oy - 1.0 {
                a *= ((g.crown_x0 - 3.0 - x) / 3.0).clamp(0.0, 1.0);
            }
            if y < 1.0 || y > gy - 2.0 { 0.0 } else { a }
        };
        let thermo = self.thermo;
        for m in &self.marks {
            let mut u = u_of(m);
            let a_in = ((g.t - m.born) / FADE_IN).clamp(0.0, 1.0) as f32;
            let a_out = match m.gone {
                Some((g0, fly)) => 1.0 - ((g.t - g0) / if fly { FLY } else { FADE }).clamp(0.0, 1.0) as f32,
                None => 1.0,
            };
            let mut a = ease(a_in) * a_out * a_out.sqrt();
            if a <= 0.01 {
                continue;
            }
            if u > u_end {
                // past this arc: the sky is a 24 h dial, so it waits on the next body's arc (the
                // moon's after sunset, the sun's after the night) where that body will meet it
                let h_m = (g.hour + (m.cur - now_h)).rem_euclid(24.0);
                let u2 = (((h_m - if g.night { 6.0 } else { 18.0 }).rem_euclid(24.0)) / 12.0) as f32;
                if m.gone.is_none() && (0.04..u_end2).contains(&u2) && (u - u_sun) < 2.0 {
                    let (x, y) = arc2(u2);
                    let a = a * occl(x, y, thermo) * 0.8;
                    if a > 0.01 {
                        let tw = 0.82 + 0.1 * (g.t * 0.9 + m.ph as f64).sin() as f32;
                        let base = if m.look == Look::Teal { TEAL2 } else { PET };
                        let col = if g.hell { ember } else { mix(base, SKYBLUE, 0.25 + 0.5 * m.asleep) };
                        glyph(cv, x, y, col, a * tw, m.batch && !g.compact, g.compact, true, 0.0, k);
                    }
                    continue;
                }
                if m.gone.is_none() {
                    beyond += 1;
                }
                continue;
            }
            if m.gone.is_none() {
                far_u = far_u.max(u);
            }
            u = u.max(if m.gone.is_some_and(|x| x.1) { u_sun } else { u_min });
            let (x, y) = arc(u);
            a *= occl(x, y, thermo);
            if a <= 0.01 {
                continue;
            }
            // twinkle: a soft breathing of brightness (sums of slow sines), never of position
            let tw = 0.82 + 0.1 * (g.t * 0.9 + m.ph as f64).sin() as f32 + 0.08 * (g.t * 0.37 + 2.0 * m.ph as f64).sin() as f32;
            // petal pink (teal for a later phase); by day a deeper tone so it reads on the blue
            let dark = g.night || g.hell;
            let base = match (m.look, dark) {
                (Look::Teal, true) => TEAL2,
                (Look::Teal, false) => TEAL,
                (_, true) => PET,
                (_, false) => BLUSH,
            };
            let mut col = mix(base, if dark { SKYBLUE } else { WATER }, m.asleep);
            if g.hell {
                col = ember;
            }
            let dim = 1.0 - 0.45 * m.asleep;
            let bloom = m.gone.map(|(g0, fly)| if fly { ((g.t - g0) / FLY) as f32 } else { 0.0 }).unwrap_or(0.0);
            glyph(cv, x, y, col, a * tw * dim, m.batch && !g.compact, g.compact, g.night || g.hell, bloom, k);
        }
        // the cluster at the arc's end: what finishes after sunset (or sunrise)
        let cl_vis = self.cl_fade.step(beyond > 0, g.t, 0.6, 0.6);
        if beyond > 0 {
            self.cl_n = beyond;
        }
        if cl_vis > 0.0 {
            let beyond = self.cl_n;
            // the sun itself behind the crown: the cluster waits at the crown's edge, in its height
            let (mut x, y) = if u_end - u_sun < 0.03 { (g.crown_x0 - 5.0, arc(u_sun).1) } else { arc(u_end) };
            // and steps left of the thermometer floating there
            if let Some((tx, ty, small)) = thermo {
                let hw = if small { 5.0 } else { 7.0 };
                if (x - tx).abs() < hw + 4.0 && y > ty - 6.0 && y < ty + 20.0 {
                    x = tx - hw - 5.0;
                }
            }
            let (x, y) = self.cl_glide.at((x, y), g.t, super::motion::Frame::new(g.w, g.gy), 2.0);
            let (x, y) = (x.round(), y.round());
            let a = occl(x, y, thermo) * (0.8 + 0.1 * (g.t * 0.6).sin() as f32) * cl_vis;
            if a > 0.01 {
                let col = if g.hell {
                    ember
                } else if g.night {
                    PET
                } else {
                    BLUSH
                };
                let kk = k as f32;
                for (dx, dy) in [(0.0, 0.0), (-2.0, 1.0), (1.0, -2.0), (2.0, 1.0)].iter().take(beyond.clamp(1, 3) + 1) {
                    cv.pa(x + dx * kk, y + dy * kk, col, a * if *dx == 0.0 { 0.9 } else { 0.55 });
                }
                if beyond >= 2 && !g.compact && u_end - u_sun >= 0.03 && occl(x + 4.0 * kk, y - 5.0 * kk, thermo) > 0.9 {
                    digit(cv, x + 4.0 * kk, y - 5.0 * kk, beyond, mix(col, WHITE, 0.3), a * 0.75, k);
                }
            }
            far_u = far_u.max(u_end);
        }
        // a thin, faint dotted arc from the sun to the furthest mark: the eye connects them
        if !g.hell && far_u > u_min {
            let n = ((far_u - u_sun) * px_u / (4.0 * k as f32)) as i32;
            for i in 1..n {
                let u = u_sun + (far_u - u_sun) * i as f32 / n as f32;
                if (u - u_sun) * px_u < sun_r + 3.0 {
                    continue;
                }
                let (x, y) = arc(u);
                let a = occl(x, y, thermo) * if g.night { 0.16 } else { 0.2 };
                cv.pa(x, y, WHITE, a);
            }
        }
    }
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t) * (1.0 - t)
}

/// A petal-star (3 px across; 1-2 px in compact gardens) or the batch's flower-star (5 px, a warm
/// core). `bloom` 0..1 opens it as it reaches the sun. `k` = 2 draws it at graphics density.
#[allow(clippy::too_many_arguments)]
fn glyph(cv: &mut Canvas, x: f32, y: f32, col: Rgb, a: f32, batch: bool, compact: bool, glow: bool, bloom: f32, k: i32) {
    let kf = k as f32;
    let mut px = |dx: f32, dy: f32, c: Rgb, al: f32| {
        for i in 0..k {
            for j in 0..k {
                cv.pa(x + dx * kf + i as f32, y + dy * kf + j as f32, c, al);
            }
        }
    };
    let core = mix(col, WHITE, 0.45);
    if glow {
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            px(dx, dy, col, a * 0.12);
        }
    }
    if compact {
        px(0.0, 0.0, core, a);
        if batch || bloom > 0.0 {
            px(0.0, -1.0, col, a * 0.5);
        }
        return;
    }
    if batch {
        px(0.0, 0.0, CTR, a);
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            px(dx, dy, col, a);
            px(dx * 2.0, dy * 2.0, col, a * 0.5);
        }
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            px(dx, dy, col, a * 0.28);
        }
        return;
    }
    px(0.0, 0.0, core, a);
    let arm = 0.75 + 0.25 * bloom;
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        px(dx, dy, col, a * arm);
    }
    if bloom > 0.0 {
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            px(dx, dy, col, a * 0.4 * bloom);
        }
    }
}

/// A 3x5 pixel digit (2..9; more shows a plus) for the cluster's count.
fn digit(cv: &mut Canvas, x: f32, y: f32, n: usize, col: Rgb, a: f32, k: i32) {
    const G: [u16; 10] = [0o75557, 0o26227, 0o71747, 0o71717, 0o55711, 0o74717, 0o74757, 0o71111, 0o75757, 0o75717];
    let bits: u16 = if n <= 9 { G[n] } else { 0o02720 };
    let kf = k as f32;
    for row in 0..5 {
        let r = (bits >> ((4 - row) * 3)) & 7;
        for c in 0..3 {
            if r & (4 >> c) != 0 {
                for i in 0..k {
                    for j in 0..k {
                        cv.pa(x + c as f32 * kf + i as f32, y + row as f32 * kf + j as f32, col, a);
                    }
                }
            }
        }
    }
}
