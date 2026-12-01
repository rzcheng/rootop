//! The soil dive (standard garden). Every so often by day, two or three of a bed's finished runs
//! hop out of their slots to the meadow past the bed and stack up on each other's heads; the top
//! one teeters, crouches (a little "!") and flips head first into the soil: a crown of dirt,
//! flecks thrown out and falling back, a dark dimple that closes. It burrows home (a mound of
//! turned soil runs along the ground, its flower poking up like a periscope) and pops up in its
//! own slot with a few crumbs and a sparkle; the others hop down and home.
//!
//! Motion rules: the whole act is planned when it starts, as segments over real time, so every
//! pose is a pure function of `t` (the same at any frame rate, nothing random). Everything moves
//! under 15 px/s (a pixel a frame at 16 fps, the ambient rate), poses hold at least 0.2 s, and
//! the diver's quarter turns crossfade over 0.35 s so no pose pops. If anything changes mid-act
//! (a run stops being finished or leaves, the bed is laid out again, a resize, night, calm,
//! Rewind) the act is planned again from where everyone is: the diver in the air finishes its
//! dive and burrows home, the others climb down and hop home. A frame gap (nobody watched) snaps
//! everyone home.
//!
//! Cost: the actors are drawn by the garden's own `draw_sprout` (lifted off the ground, or sunk
//! into it) in place of their slot's draw; only the diver's turns go through a scratch canvas
//! (drawn on black and on white to recover its true colour and coverage, then blitted rotated).
use super::*;
use crate::ui::motion as mo;

/// along the ground, climbing and jumping down (px/s; the peak of a segment's speed)
const V: f32 = 13.0;
/// the dive itself (px/s)
const V_DIVE: f32 = 14.0;
/// every segment eases in and out over this (s)
const RAMP: f32 = 0.25;
/// one sprout stands on another's head (px)
const HB: f32 = 10.0;
/// the queue on the meadow (px apart)
const QUEUE: f32 = 9.0;
/// the stack's spot past the bed's end (px)
const XT: f32 = 5.0;
/// how far out from the stack the diver goes in (px)
const EX: f32 = 13.0;
/// flat, free meadow the act needs past the bed (px)
pub(super) const ROOM: i32 = 36;
/// how far a burrowing sprout is sunk: its flower and top leaves poke out (px)
const PERI: f32 = 15.0;
/// fully under the soil, upright, the flower's twinkle too (px)
const BURIED: f32 = 25.0;
/// fully under the soil, head first (px)
const UNDER: f32 = 12.0;
/// the head-first flower meets the soil here (px above the ground line)
const SPLASH_Y: f32 = -6.0;
/// a quarter turn's crossfade (s)
const TURN: f32 = 0.35;
/// an act may start within this long of its cycle's start (s)
const WINDOW: f64 = 6.0;
/// no act in the first seconds (the startup pop-in)
const MIN_T: f64 = 10.0;
/// the scratch canvas: the sprite at x `LX` on ground line `LG`
const LX: i32 = 12;
const LG: i32 = 31;
const SW: i32 = 34;
/// the rotation grid's half size (px)
const RAD: i32 = 19;
const N: usize = 24;

/// A bed's cycle: its length (45..60 s) and phase, from the bed's name.
pub(super) fn cycle(name: &str) -> (f64, f64) {
    let k = mo::key(&[name.as_bytes(), b"soil-dive"]);
    let (h1, h2) = ((k & 0xffff) as f64 / 65535.0, ((k >> 20) & 0xffff) as f64 / 65535.0);
    let p = 45.0 + 15.0 * h1;
    (p, p * h2)
}

/// When this bed's next window to start an act opens (at or after `t`).
#[cfg(test)]
pub(super) fn next_window(name: &str, t: f64) -> f64 {
    let (p, ph) = cycle(name);
    ((t + ph) / p).ceil() * p - ph
}

/// Progress 0..1, `tau` s into a segment of `dur` s: eased in and out over `RAMP`, a steady
/// speed between (its peak: the segment's length / (`dur` - `RAMP`)).
fn trap(tau: f32, dur: f32) -> f32 {
    let a = RAMP.min(dur / 2.0);
    let v = 1.0 / (dur - a).max(1e-3);
    if tau <= 0.0 {
        0.0
    } else if tau < a {
        0.5 * v * tau * tau / a
    } else if tau < dur - a {
        v * (tau - a / 2.0)
    } else if tau < dur {
        1.0 - 0.5 * v * (dur - tau) * (dur - tau) / a
    } else {
        1.0
    }
}

/// Little hops along `l` px of ground (2 px high, at least 6 px long): the height at `s`.
fn hop(l: f32, s: f32) -> f32 {
    let n = (l / 6.0).floor();
    if n >= 1.0 { -2.0 * (PI * n * s).sin().abs() } else { -(l / 3.0) * (PI * s).sin() }
}

fn bez(p: &[(f32, f32); 4], u: f32) -> (f32, f32) {
    let v = 1.0 - u;
    let (a, b, c, d) = (v * v * v, 3.0 * v * v * u, 3.0 * v * u * u, u * u * u);
    (a * p[0].0 + b * p[1].0 + c * p[2].0 + d * p[3].0, a * p[0].1 + b * p[1].1 + c * p[2].1 + d * p[3].1)
}

/// A curve's length along it (`N` steps), for an even speed.
fn lut(p: &[(f32, f32); 4]) -> [f32; N + 1] {
    let mut l = [0.0; N + 1];
    let mut last = p[0];
    for (i, v) in l.iter_mut().enumerate().skip(1) {
        let q = bez(p, i as f32 / N as f32);
        *v = (q.0 - last.0).hypot(q.1 - last.1);
        last = q;
    }
    for i in 1..=N {
        l[i] += l[i - 1];
    }
    l
}

fn along(p: &[(f32, f32); 4], l: &[f32; N + 1], s: f32) -> (f32, f32) {
    let d = s.clamp(0.0, 1.0) * l[N];
    let i = (0..N).find(|&i| d <= l[i + 1]).unwrap_or(N - 1);
    let u = (i as f32 + (d - l[i]) / (l[i + 1] - l[i]).max(1e-6)) / N as f32;
    bez(p, u.clamp(0.0, 1.0))
}

/// The quarter turns of the flip, `tau` s into it: (turn, crossfade toward the next).
fn turn(tau: f32) -> (u8, f32) {
    let (a, b) = (0.25, 0.25 + TURN);
    let (c, d) = (b + 0.3, b + 0.3 + TURN);
    if tau < a {
        (0, 0.0)
    } else if tau < b {
        (0, (tau - a) / TURN)
    } else if tau < c {
        (1, 0.0)
    } else if tau < d {
        (1, (tau - c) / TURN)
    } else {
        (2, 0.0)
    }
}

#[derive(Clone, Debug)]
enum Path {
    Hold(f32, f32),
    /// along the ground (hopping), from x to x
    Ground(f32, f32),
    Curve([(f32, f32); 4], [f32; N + 1]),
    /// under the soil at `PERI`, from x to x
    Burrow(f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Plain,
    /// a 1-px sway (this way), held 0.3 s
    Teeter(f32),
    Crouch,
    Flip,
}

#[derive(Clone, Debug)]
struct Seg {
    t0: f64,
    dur: f32,
    /// when it gives way to the next (its end, or where a re-plan cut it)
    stop: f64,
    path: Path,
    look: Look,
}

/// Where an actor is: x (its sprite's left, as a sprout's `x`), y (its feet above (< 0) or
/// below (> 0) the ground line), its quarter turn and the crossfade toward the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    pub x: f32,
    pub y: f32,
    pub rot: u8,
    pub fade: f32,
}

impl Seg {
    fn at(&self, t: f64) -> Pose {
        let tau = ((t.min(self.stop) - self.t0) as f32).max(0.0);
        let s = trap(tau, self.dur);
        let (mut x, mut y) = match &self.path {
            Path::Hold(x, y) => (*x, *y),
            Path::Ground(x0, x1) => (x0 + (x1 - x0) * s, hop((x1 - x0).abs(), s)),
            Path::Curve(p, l) => along(p, l, s),
            // (a 1-px bob, held 0.35 s)
            Path::Burrow(x0, x1) => (x0 + (x1 - x0) * s, PERI + if s < 1.0 && (tau / 0.35) as i32 % 2 == 1 { 1.0 } else { 0.0 }),
        };
        let (mut rot, mut fade) = (0, 0.0);
        match self.look {
            Look::Teeter(k) if (tau / 0.3) as i32 % 2 == 1 => x += k,
            Look::Crouch => y += 1.0,
            Look::Flip => (rot, fade) = turn(tau),
            _ => {}
        }
        Pose { x, y, rot, fade }
    }
    fn end(&self) -> (f32, f32) {
        match &self.path {
            Path::Hold(x, y) => (*x, *y),
            Path::Ground(_, x1) => (*x1, 0.0),
            Path::Curve(p, _) => p[3],
            Path::Burrow(_, x1) => (*x1, PERI),
        }
    }
}

struct Member {
    key: String,
    /// its sprout as the data has it now (or as it was last seen)
    sp: Sprout,
    /// its slot when the act began, and where home is now (`None`: its run is gone)
    slot: f32,
    target: Option<f32>,
    diver: bool,
    segs: Vec<Seg>,
    /// the plan's cursor: its end time and point
    ct: f64,
    cp: (f32, f32),
    /// where the garden's motion puts its slot this frame (x, how far out of the soil)
    placed: Option<(i32, f32)>,
}

impl Member {
    fn pose(&self, t: f64) -> Pose {
        let i = self.segs.iter().rposition(|s| s.t0 <= t).unwrap_or(0);
        self.segs.get(i).map(|s| s.at(t)).unwrap_or(Pose { x: self.cp.0, y: self.cp.1, rot: 0, fade: 0.0 })
    }
    fn seg(&self, t: f64) -> Option<&Seg> {
        self.segs.iter().rev().find(|s| s.t0 <= t)
    }
    fn end(&self) -> f64 {
        self.segs.last().map(|s| s.stop).unwrap_or(self.ct)
    }
    fn push(&mut self, path: Path, dur: f32, look: Look) {
        let s = Seg { t0: self.ct, dur, stop: self.ct + dur as f64, path, look };
        self.cp = s.end();
        self.ct = s.stop;
        self.segs.push(s);
    }
    fn hold(&mut self, until: f64, look: Look) {
        if until > self.ct + 1e-9 {
            self.push(Path::Hold(self.cp.0, self.cp.1), (until - self.ct) as f32, look);
        }
    }
    /// An open-ended last pose.
    fn park(&mut self) {
        self.push(Path::Hold(self.cp.0, self.cp.1), 0.0, Look::Plain);
    }
    fn ground(&mut self, x1: f32) {
        let l = (x1 - self.cp.0).abs();
        if l > 0.25 {
            self.push(Path::Ground(self.cp.0, x1), l / V + RAMP, Look::Plain);
        }
    }
    fn curve(&mut self, p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), v: f32, look: Look) {
        let p = [self.cp, p1, p2, p3];
        let l = lut(&p);
        let min = if look == Look::Flip { 2.0 } else { 2.0 * RAMP };
        self.push(Path::Curve(p, l), (l[N] / v + RAMP).max(min), look);
    }
    fn line(&mut self, to: (f32, f32)) {
        let (a, b) = (self.cp, to);
        if (a.0 - b.0).abs() + (a.1 - b.1).abs() > 0.25 {
            let at = |k: f32| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
            self.curve(at(1.0 / 3.0), at(2.0 / 3.0), b, V, Look::Plain);
        }
    }
    fn burrow(&mut self, x1: f32) {
        let l = (x1 - self.cp.0).abs();
        self.push(Path::Burrow(self.cp.0, x1), l / V + RAMP, Look::Plain);
    }
    /// Home from under the soil: up to periscope depth, along to its slot, and up out of it
    /// (or, its run gone, down out of sight).
    fn home_under(&mut self) {
        match self.target {
            None => self.line((self.cp.0, BURIED)),
            Some(x) => {
                if (self.cp.0 - x).abs() > 0.25 {
                    self.line((self.cp.0, PERI));
                    self.burrow(x);
                }
                self.line((x, 0.0));
            }
        }
        self.park();
    }
}

struct Act {
    bed: String,
    x1: i32,
    size: (i32, i32),
    /// the members, base of the stack first, the diver last
    ms: Vec<Member>,
    /// the dirt thrown up where the diver went in: when, and where (its centre x)
    splash: Option<(f64, f32)>,
    /// the pop up out of its slot: start, end, and where (its centre x)
    pop: Option<(f64, f64, f32)>,
    /// the "!" over the diver: fades in, fades out
    bang: Option<(f64, f64)>,
    /// what the plan was made for (sizes, homes, quiet): a change plans it again
    sig: u64,
    /// told to wind down (its bed is celebrating)
    stop: bool,
}

/// One act at a time, for the whole garden.
#[derive(Default)]
pub(super) struct Dive {
    act: Option<Act>,
    /// per bed: the last cycle an act started in
    played: HashMap<String, i64>,
    t: f64,
    /// the scratch canvases (black, white) and the diver's sprite (relative to its body's
    /// centre: colour, coverage), and the rotation grid
    scr: Option<(Canvas, Canvas)>,
    spr: Vec<(i32, i32, Rgb, f32)>,
    grid: Vec<(Rgb, f32, Rgb, f32)>,
}

impl Act {
    /// Plan an act from `t0` for these finished sprouts (left to right: the base first).
    fn plan(t0: f64, bed: &Bed, size: (i32, i32), cands: Vec<Sprout>) -> Act {
        let n = cands.len();
        let xt = bed.x1 as f32 + XT;
        let mut ms: Vec<Member> = cands
            .into_iter()
            .enumerate()
            .map(|(i, sp)| Member {
                key: sp.key.clone(),
                slot: sp.x as f32,
                target: Some(sp.x as f32),
                diver: i == n - 1,
                segs: vec![],
                ct: t0,
                cp: (sp.x as f32, 0.0),
                placed: None,
                sp,
            })
            .collect();
        // out to the meadow, in a queue past the stack's spot
        for (i, m) in ms.iter_mut().enumerate() {
            m.hold(t0 + 0.4 * i as f64, Look::Plain);
            m.ground(xt + QUEUE * i as f32);
            m.park();
        }
        // up, one onto the other's head
        let mut ready = ms[0].ct;
        for (i, m) in ms.iter_mut().enumerate().skip(1) {
            m.hold(ready.max(m.ct) + 0.35, Look::Plain);
            let (x0, top) = (m.cp.0, -HB * i as f32);
            m.curve((x0, top - 6.0), (xt, top - 6.0), (xt, top), V, Look::Plain);
            ready = m.ct;
        }
        // the teeter (the top two sway opposite ways), the crouch, the flip
        let (crouch, fly) = (ready + 1.2, ready + 1.8);
        for (i, m) in ms.iter_mut().enumerate().skip(1) {
            let k = if i % 2 == 1 { 1.0 } else { -1.0 };
            m.hold(ready, Look::Plain);
            if m.diver {
                m.hold(crouch, Look::Teeter(k));
                m.hold(fly, Look::Crouch);
            } else {
                m.hold(fly, Look::Teeter(k));
                m.park();
            }
        }
        let d = n - 1;
        let top = -HB * d as f32 + 1.0;
        let m = &mut ms[d];
        m.cp.1 = top; // (from the crouch)
        m.curve((xt + 6.0, top - 7.0), (xt + EX, top - 6.0), (xt + EX, UNDER), V_DIVE, Look::Flip);
        let flight = m.segs.last().expect("the flight").clone();
        let mut hit = flight.stop;
        let mut k = 0.0;
        while k < flight.dur as f64 {
            if flight.at(flight.t0 + k).y >= SPLASH_Y {
                hit = flight.t0 + k;
                break;
            }
            k += 1.0 / 120.0;
        }
        // under: it turns upright out of sight, then burrows home
        m.cp = (xt + EX, BURIED);
        m.hold(m.ct + 0.5, Look::Plain);
        m.home_under();
        let mut act =
            Act { bed: bed.name.clone(), x1: bed.x1, size, ms, splash: Some((hit, xt + EX + 5.0)), pop: None, bang: Some((crouch, fly)), sig: 0, stop: false };
        act.mark_pop();
        // the others climb down and hop home once it's in
        act.replan(hit + 0.5, false);
        act
    }

    /// The diver's way up out of its slot (its last rise from under the soil).
    fn mark_pop(&mut self) {
        // (once the diver is home and back in its slot, its sparkle plays on)
        let Some(d) = self.ms.iter().find(|m| m.diver) else { return };
        self.pop = Some(d).and_then(|m| {
            let x = m.target?;
            let s = m.segs.last().filter(|s| s.dur == 0.0).and_then(|_| m.segs.iter().rev().nth(1))?;
            match s.path {
                Path::Curve(p, _) if p[0].1 > 0.5 && p[3].1.abs() < 0.5 && (p[3].0 - x).abs() < 0.5 => Some((s.t0, s.stop, x + 5.0)),
                _ => None,
            }
        });
    }

    /// Plan everyone home again from where they are at `tc` (`all`: the diver too).
    fn replan(&mut self, tc: f64, all: bool) {
        let n = self.ms.len();
        let poses: Vec<Pose> = self.ms.iter().map(|m| m.pose(tc)).collect();
        let mut land = vec![tc; n];
        let mut aloft = vec![false; n];
        let mut walk = vec![false; n];
        for i in (0..n).rev() {
            let m = &mut self.ms[i];
            if m.diver && !all {
                continue;
            }
            let p = poses[i];
            // the diver in the air finishes its dive (it never stops mid-flip), then burrows home
            if let Some(k) = m.segs.iter().position(|s| s.look == Look::Flip && s.t0 <= tc && tc < s.stop) {
                let f = m.segs[k].clone();
                m.segs.truncate(k + 1);
                m.ct = f.stop;
                m.cp = (f.end().0, BURIED);
                m.hold(m.ct + 0.5, Look::Plain);
                m.home_under();
                continue;
            }
            m.segs.retain(|s| s.t0 < tc);
            if let Some(l) = m.segs.last_mut() {
                l.stop = l.stop.min(tc);
            }
            m.ct = tc;
            m.cp = (p.x, p.y);
            if p.y > 0.5 {
                m.home_under();
                continue;
            }
            // above ground: down first (off the stack to the meadow side, or the end of a hop)
            if p.y < -3.0 {
                aloft[i] = true;
                let d = if p.y < -15.0 { 9.0 } else { 7.0 };
                m.curve((p.x + d * 0.5, p.y - 4.0), (p.x + d, p.y - 2.0), (p.x + d, 0.0), V, Look::Plain);
            } else if p.y < -0.25 {
                let dir = match m.target {
                    Some(x) if x < p.x => -1.0,
                    _ => 1.0,
                };
                m.line((p.x - dir * p.y, 0.0));
            }
            m.cp.1 = 0.0;
            land[i] = m.ct;
            walk[i] = true;
        }
        // then home along the ground, once whoever stood on its head is down
        for i in 0..n {
            if !walk[i] {
                continue;
            }
            let wait = (i + 1..n).filter(|&j| aloft[j]).map(|j| land[j] + 0.15).fold(self.ms[i].ct, f64::max);
            let m = &mut self.ms[i];
            m.hold(wait, Look::Plain);
            match m.target {
                Some(x) => m.ground(x),
                None => m.line((m.cp.0, BURIED)),
            }
            m.park();
        }
        if all {
            // a flip still to come is called off; one under way finishes
            if self.splash.is_some_and(|s| s.0 > tc) && !self.ms.iter().any(|m| m.segs.iter().any(|s| s.look == Look::Flip && s.t0 <= tc)) {
                self.splash = None;
            }
            if let Some(b) = &mut self.bang {
                b.1 = b.1.min(tc);
                if b.0 >= tc {
                    self.bang = None;
                }
            }
            self.mark_pop();
        }
    }

    /// Follow the data: each member's sprout and home now. The signature of what the plan
    /// depends on (a change plans it again).
    fn follow(&mut self, g: &Garden, si: &SceneIn, quiet: bool, w: i32, h: i32) -> u64 {
        let bed = si.beds.iter().find(|b| b.name == self.bed && b.lift == 0);
        let ok = !quiet && !self.stop && (w, h) == self.size && bed.is_some_and(|b| b.x1 == self.x1 && meadow(g, si, b, w));
        let mut sig = mo::key(&[&[ok as u8]]);
        for m in self.ms.iter_mut() {
            match si.beds.iter().filter(|b| b.lift == 0).flat_map(|b| b.sprouts.iter()).find(|s| s.key == m.key) {
                Some(sp) => {
                    m.sp = sp.clone();
                    m.target = Some(sp.x as f32);
                }
                None => m.target = None,
            }
            // (a run no longer finished, or moved, ends the act)
            let fine = m.target == Some(m.slot) && m.sp.st == St::Done;
            sig = (sig ^ mo::key(&[m.key.as_bytes(), &m.target.unwrap_or(-1.0).to_le_bytes(), &[fine as u8]])).wrapping_mul(0x100000001b3);
        }
        sig
    }

    fn fx_end(&self) -> f64 {
        let a = self.splash.map(|s| s.0 + 2.0).unwrap_or(0.0);
        let b = self.pop.map(|p| p.1 + 1.8).unwrap_or(0.0);
        let c = self.bang.map(|b| b.1 + 0.4).unwrap_or(0.0);
        a.max(b).max(c)
    }
}

impl Dive {
    pub(super) fn active(&self) -> bool {
        self.act.is_some()
    }
    /// Is this sprout in the act (the act draws it, not its slot)?
    pub(super) fn owns(&self, key: &str) -> bool {
        self.act.as_ref().is_some_and(|a| a.ms.iter().any(|m| m.key == key))
    }
    /// The garden's motion placed an owned sprout's slot here this frame.
    pub(super) fn placed(&mut self, key: &str, x: i32, cap: f32) {
        if let Some(m) = self.act.as_mut().and_then(|a| a.ms.iter_mut().find(|m| m.key == key)) {
            m.placed = Some((x, cap));
        }
    }
    /// Rewind's crossfade (or a cut of the whole scene): everyone is home at once.
    pub(super) fn snap(&mut self) {
        self.act = None;
    }
    /// The bed is celebrating (batch complete): the act winds down.
    pub(super) fn stop_bed(&mut self, bed: &str) {
        if let Some(a) = self.act.as_mut()
            && a.bed == bed
        {
            a.stop = true;
        }
    }
    /// Tests: each actor's drawn place (rounded) and turn.
    #[cfg(test)]
    pub(super) fn poses(&self, t: f64) -> Vec<(String, Pose)> {
        self.act.iter().flat_map(|a| a.ms.iter().map(move |m| (m.key.clone(), m.pose(t)))).collect()
    }
    #[cfg(test)]
    pub(super) fn splashed(&self, t: f64) -> bool {
        self.act.as_ref().is_some_and(|a| a.splash.is_some_and(|s| t >= s.0))
    }

    /// Once a frame, before the sprouts are drawn: start an act, follow the data (plan again
    /// when it changes), release whoever is home.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn frame(&mut self, g: &Garden, sm: &mut SproutMotion, si: &SceneIn, w: i32, h: i32, pxc: i32, pill_bottom: i32) {
        let t = si.t;
        let gap = !(0.0..mo::GAP).contains(&(t - self.t));
        self.t = t;
        if gap {
            // nobody watched: everyone is home
            self.act = None;
        }
        let quiet = phase_of(si.hour) == "night" || si.heat > 2.0 || g.calm || g.rewound || g.no_dive;
        if let Some(act) = self.act.as_mut() {
            let sig = act.follow(g, si, quiet, w, h);
            if sig != act.sig {
                act.sig = sig;
                act.replan(t, true);
            }
            // a gone sprout's ghost is the act's to sink
            sm.ghosts.retain(|q| !act.ms.iter().any(|m| m.key == q.0.key));
            // home and back in its slot: the garden draws it again
            act.ms.retain(|m| {
                if t < m.end() {
                    return true;
                }
                let p = m.pose(t);
                match m.target {
                    None => p.y < BURIED - 0.5,
                    Some(x) => !((p.x - x).abs() < 0.5 && p.y.abs() < 0.5 && p.rot == 0 && m.placed == Some((x as i32, 1.0))),
                }
            });
            for m in act.ms.iter_mut() {
                m.placed = None;
            }
            // (one fewer in the act is no reason to plan again)
            act.sig = act.follow(g, si, quiet, w, h);
            if act.ms.is_empty() && t >= act.fx_end() {
                self.act = None;
            }
        }
        if self.act.is_some() || quiet || gap || t < MIN_T || g.busy(t) || sm.moving(t) || g.tree.small() {
            return;
        }
        for bed in si.beds.iter().filter(|b| b.lift == 0 && !b.idle) {
            let (p, ph) = cycle(&bed.name);
            let k = ((t + ph) / p).floor();
            if t + ph - k * p >= WINDOW || self.played.get(&bed.name) == Some(&(k as i64)) {
                continue;
            }
            let fly = g.bfly.as_ref().map(|b| b.key.as_str());
            let mut cands: Vec<&Sprout> = bed
                .sprouts
                .iter()
                .filter(|s| {
                    s.st == St::Done
                        && Some(s.key.as_str()) != fly
                        && sm
                            .pos
                            .get(&mo::key(&[s.key.as_bytes()]))
                            .is_some_and(|(gl, b)| b.is_none() && gl.settled() && gl.last().is_some_and(|l| (l.0 - s.x as f32).abs() < 0.5))
                })
                .collect();
            let n = room(g, si, bed, w, pxc, pill_bottom).min(cands.len());
            if n < 2 {
                continue;
            }
            cands.sort_by_key(|s| s.x);
            let cands = cands[cands.len() - n..].iter().map(|s| (*s).clone()).collect();
            self.played.insert(bed.name.clone(), k as i64);
            let mut act = Act::plan(t, bed, (w, h), cands);
            act.sig = act.follow(g, si, quiet, w, h);
            self.act = Some(act);
            break;
        }
    }

    /// Before the beds: the petals under the actors' slots, and whoever is under the soil (the
    /// periscope and its mound, a sprout sinking away or popping up).
    pub(super) fn draw_under(&mut self, g: &mut Garden, cv: &mut Canvas, c: &Ctx) {
        let Some(act) = self.act.as_ref() else { return };
        let t = c.t;
        let gy = g.gy;
        let gyf = gy as f32;
        let soil = cv.get(act.x1 + 20, gy + 4);
        let lit = mix(soil, WHITE, 0.25);
        for m in &act.ms {
            if let Some(x) = m.target
                && m.sp.st == St::Done
            {
                // (as `draw_sprout` drops them: they stay in the slot)
                cv.pa(x + 1.0, gyf, PET2, 0.9);
                cv.pa(x + 10.0, gyf + 1.0, PET, 0.85);
            }
            let p = m.pose(t);
            if p.y <= 0.5 || p.rot != 0 || p.fade > 0.0 {
                continue;
            }
            if let Some(s) = m.seg(t)
                && let Path::Burrow(x0, x1) = s.path
            {
                // a hump of turned soil with a lit top, a crumb behind it
                let x = p.x.round() + 5.0;
                for (dx, dy, col) in [
                    (-2.0, 0.0, soil),
                    (-1.0, 0.0, soil),
                    (0.0, 0.0, soil),
                    (1.0, 0.0, soil),
                    (2.0, 0.0, soil),
                    (-1.0, -1.0, lit),
                    (0.0, -1.0, lit),
                    (1.0, -1.0, lit),
                    (0.0, -2.0, soil),
                ] {
                    cv.p(x + dx, gyf + dy, col);
                }
                let back = if x1 < x0 { 4.0 } else { -4.0 };
                let k = ((t - s.t0) / 0.25) as i64 % 2;
                cv.p(x + back * if k == 0 { 1.0 } else { 1.5 }, gyf - 1.0, soil);
            }
            let sink = p.y.round();
            if sink < BURIED {
                g.bare = true;
                g.draw_sprout(cv, &m.sp, c, -(sink as i32), p.x.round() as i32, 1.0);
                g.bare = false;
            }
        }
    }

    /// After the beds: the actors above ground (the stack, the diver's flip), the "!", the dirt.
    pub(super) fn draw_over(&mut self, g: &mut Garden, cv: &mut Canvas, c: &Ctx) {
        let Some(mut act) = self.act.take() else { return };
        let t = c.t;
        let gy = g.gy;
        for m in &act.ms {
            let p = m.pose(t);
            if p.rot == 0 && p.fade == 0.0 {
                if p.y <= 0.5 {
                    g.bare = true;
                    g.draw_sprout(cv, &m.sp, c, (-p.y).round() as i32, p.x.round() as i32, 1.0);
                    g.bare = false;
                }
                continue;
            }
            // the flip: a scratch sprite, turned about its body's centre, cut at the ground
            self.sprite(g, &m.sp, c, p.x.round() as i32);
            let (cx, cy) = (p.x.round() as i32 + 5, gy + p.y.round() as i32 - 6);
            self.blit(cv, cx, cy, p.rot, p.fade, gy);
        }
        // "!": here goes
        if let (Some((b0, b1)), Some(d)) = (act.bang, act.ms.iter().find(|m| m.diver)) {
            let a = cl(((t - b0) / 0.3) as f32).min(1.0 - cl(((t - b1) / 0.3) as f32));
            if a > 0.0 {
                let p = d.pose(t);
                let (x, tt) = (p.x.round() + 12.0, gy as f32 + p.y.round() - 10.0);
                for dy in [-6.0, -5.0, -4.0, -2.0] {
                    cv.pa(x, tt + dy, WHITE, a);
                    cv.pa(x + 1.0, tt + dy, hex(0x2a1e1e), 0.8 * a);
                }
            }
        }
        self.dirt(cv, &mut act, gy, t);
        self.act = Some(act);
    }

    /// Where the diver went in (a crown of dirt, flecks thrown out and falling back, a dark
    /// dimple that closes up), and where it came up (crumbs, a sparkle).
    fn dirt(&self, cv: &mut Canvas, act: &mut Act, gy: i32, t: f64) {
        let gyf = gy as f32;
        let soil = cv.get(act.x1 + 20, gy + 4);
        let lit = mix(soil, WHITE, 0.25);
        if let Some((s0, sx)) = act.splash {
            let se = (t - s0) as f32;
            if (0.0..2.0).contains(&se) {
                // the crown rises and falls a row at a time, held 0.2 s
                let crown = [1.0, 2.0, 3.0, 2.0, 1.0, 0.0][((se / 0.2) as usize).min(5)];
                for dx in -4i32..=4 {
                    let hh = (crown * (1.0 - (dx.abs() as f32 - 2.5).abs() / 3.0)).round().max(0.0) as i32;
                    for k in 1..=hh {
                        cv.p(sx + dx as f32, gyf - k as f32, if k == hh { lit } else { soil });
                    }
                }
                // flecks (12, under 13 px/s), fading as they fall back in
                for j in 0..12 {
                    let side = if j % 2 == 0 { -1.0 } else { 1.0 };
                    let ang = std::f32::consts::FRAC_PI_2 - side * (0.3 + 0.8 * (j / 2) as f32 / 5.0);
                    let v0 = 9.0 + 3.0 * hs(j as f32, 2.3);
                    let (dx, dy) = (ang.cos() * v0 * se, -ang.sin() * v0 * se + 9.0 * se * se);
                    let (xx, yy) = ((sx + side + dx).round(), (gyf - 1.0 + dy).round());
                    if yy < gyf {
                        let k = cl(2.0 - se) * cl(se / 0.15 + 0.4);
                        cv.pa(xx, yy, if j % 3 == 0 { lit } else { soil }, k);
                    }
                }
                // the hole: a dark dimple that closes up
                if (0.2..1.6).contains(&se) {
                    let k = 0.6 * (1.0 - (se - 0.2) / 1.4);
                    for dx in -2i32..=2 {
                        let w = if dx == 0 {
                            1.0
                        } else if dx.abs() == 1 {
                            0.8
                        } else {
                            0.4
                        };
                        cv.pa(sx + dx as f32, gyf, hex(0x281c14), k * w);
                    }
                }
            }
        }
        if let Some((p0, p1, x)) = act.pop {
            let u = ((t - p0) / 0.9) as f32;
            if (0.0..1.0).contains(&u) {
                // crumbs thrown up as it comes out
                for (dx, k) in [(-5.0, 0.8), (5.0, 0.8), (-3.0, 0.6), (4.0, 0.6)] {
                    let yy = (gyf - 1.0 - (PI * u).sin() * 2.0).round();
                    cv.pa(x + dx, yy, lit, k * (1.0 - u));
                }
            }
            // a sparkle over its flower once it's up: two slow twinkles
            let v = ((t - p1 + 0.2) / 0.8) as f32;
            if (0.0..2.0).contains(&v) {
                let k = (PI * v.fract()).sin();
                let (px, py) = (x + 4.0, gyf - 22.0);
                cv.pa(px, py, WHITE, k);
                for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                    cv.pa(px + dx, py + dy, hex(0xFFDC78), 0.85 * k);
                }
            }
        }
    }

    /// The diver drawn on its own, on black and on white: its true colour and coverage per
    /// pixel, relative to its body's centre (the sun on the same side as in the garden).
    fn sprite(&mut self, g: &mut Garden, sp: &Sprout, c: &Ctx, x: i32) {
        let (k, w) = self.scr.get_or_insert_with(|| (Canvas::new(SW, LG + 1), Canvas::new(SW, LG + 1)));
        let keys = [sp.key.clone(), format!("{}#fy", sp.key)];
        let saved: Vec<Option<i32>> = keys.iter().map(|k| g.last_bed_x.get(k).copied()).collect();
        let (gy0, w0, sun0, attn0, np) = (g.gy, g.w, g.sunx, g.attn, g.parts.len());
        let dx = (LX - x) as f32;
        g.gy = LG;
        g.sunx += dx;
        g.attn = g.attn.map(|(ax, u)| (ax + dx, u));
        g.bare = true;
        for (s, bg) in [(&mut *k, 0.0), (&mut *w, 255.0)] {
            s.px.fill([bg; 3]);
            (s.ox, s.oy, s.clip_y) = (0, 0, i32::MAX);
            g.draw_sprout(s, sp, c, 0, LX, 1.0);
        }
        g.bare = false;
        (g.gy, g.w, g.sunx, g.attn) = (gy0, w0, sun0, attn0);
        g.parts.truncate(np);
        for (key, v) in keys.into_iter().zip(saved) {
            match v {
                Some(v) => g.last_bed_x.insert(key, v),
                None => g.last_bed_x.remove(&key),
            };
        }
        self.spr.clear();
        let (ccx, ccy) = (LX + 5, LG - 6);
        for y in 0..LG {
            for x in 0..SW {
                let (b, wh) = (k.get(x, y), w.get(x, y));
                let a = 1.0 - (0..3).map(|i| (wh[i] - b[i]) / 255.0).sum::<f32>() / 3.0;
                if a > 0.004 {
                    let col = [b[0] / a, b[1] / a, b[2] / a].map(|v| v.clamp(0.0, 255.0));
                    self.spr.push((x - ccx, y - ccy, col, a.min(1.0)));
                }
            }
        }
    }

    /// The sprite turned `rot` quarter turns (clockwise) about (`cx`, `cy`), crossfading by
    /// `fade` into the next turn; nothing at or below the ground line `clip`.
    fn blit(&mut self, cv: &mut Canvas, cx: i32, cy: i32, rot: u8, fade: f32, clip: i32) {
        let turned = |r: u8, dx: i32, dy: i32| match r % 4 {
            0 => (dx, dy),
            1 => (-dy, dx),
            2 => (-dx, -dy),
            _ => (dy, -dx),
        };
        if fade <= 0.0 {
            for &(dx, dy, c, a) in &self.spr {
                let (rx, ry) = turned(rot, dx, dy);
                if cy + ry < clip {
                    cv.blend(cx + rx, cy + ry, c, a);
                }
            }
            return;
        }
        let side = 2 * RAD + 1;
        self.grid.clear();
        self.grid.resize((side * side) as usize, ([0.0; 3], 0.0, [0.0; 3], 0.0));
        for &(dx, dy, c, a) in &self.spr {
            for (k, r) in [rot, rot + 1].into_iter().enumerate() {
                let (rx, ry) = turned(r, dx, dy);
                if rx.abs() <= RAD && ry.abs() <= RAD {
                    let cell = &mut self.grid[((ry + RAD) * side + rx + RAD) as usize];
                    if k == 0 {
                        (cell.0, cell.1) = (c, a);
                    } else {
                        (cell.2, cell.3) = (c, a);
                    }
                }
            }
        }
        for gy in 0..side {
            for gx in 0..side {
                let (c0, a0, c1, a1) = self.grid[(gy * side + gx) as usize];
                let (x, y) = (cx + gx - RAD, cy + gy - RAD);
                if (a0 <= 0.0 && a1 <= 0.0) || y >= clip || x < 0 || y < 0 || x >= cv.w || y >= cv.h {
                    continue;
                }
                let bg = cv.get(x, y);
                cv.set(x, y, mix(mix(bg, c0, a0), mix(bg, c1, a1), fade));
            }
        }
    }
}

/// Flat, free meadow past the bed's end: not the next bed, the tree's knoll or the window's edge.
fn meadow(g: &Garden, si: &SceneIn, bed: &Bed, w: i32) -> bool {
    let x1 = bed.x1;
    let limit = si.beds.iter().filter(|b| b.x0 > x1).map(|b| b.x0 - 2).fold((si.right_x - 3).min(w - 3), i32::min);
    x1 + ROOM <= limit && (x1 + 1..=x1 + ROOM).all(|x| g.tree.surf(x as f32).round() as i32 == g.gy)
}

/// How many of a bed's finished runs can play (0, 2 or 3): flat, free meadow past the bed's end
/// (not the next bed, the tree's knoll or the window's edge), and sky above it for the stack
/// (under the HUD's pills where they are over it).
pub(super) fn room(g: &Garden, si: &SceneIn, bed: &Bed, w: i32, pxc: i32, pill_bottom: i32) -> usize {
    let x1 = bed.x1;
    if !meadow(g, si, bed, w) {
        return 0;
    }
    let pills = match g.hud_right(pill_bottom) {
        Some(x) => (x - 31 * pxc, x),
        None => (w - 31 * pxc, w),
    };
    let top = if pills.0 <= x1 + ROOM && pills.1 >= x1 { pill_bottom + 1 } else { 1 };
    (2..=3).rev().find(|&n| g.gy - 1 - (HB as i32) * (n as i32 - 1) - 23 >= top).unwrap_or(0)
}
