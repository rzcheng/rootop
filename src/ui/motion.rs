//! Motion: the lifecycle every actor goes through (enter → live → exit), and the glide that
//! keeps a drawn position from ever jumping. See docs/motion.md.
//!
//! - [`Glide`] sits between an actor's path (a pure function of time and layout) and the pixel
//!   it is drawn at. When the path's point jumps (its anchor moved, the data re-laid the beds
//!   out, its path switched with the strain level, the window was resized), the glide takes the
//!   jump up as an offset and eases it away while the actor keeps riding its new path, so it
//!   moves at most [`TOP`] px/s in all (one pixel a frame at 16 fps).
//! - [`Life`] keeps a presence level 0..1 per actor key: it rises while the actor is drawn and
//!   falls once it no longer is, so an actor whose subject vanished from the data still finishes
//!   its exit (from its last payload), and one that comes back mid-exit turns around smoothly.
//! - A frame gap longer than [`GAP`] (the garden was off screen, calm mode's one frame a tick,
//!   a pause) means nobody watched the change: everything snaps to where it should be.
//! - A resize rescales what the glides remember (x by width, y by ground height), so in-flight
//!   actors finish their paths in the new coordinates instead of crossing the new canvas.
//!
//! No allocation per frame once the actors exist; a handful of float ops per actor.

/// A frame gap this long (s) means nobody saw the change: snap instead of gliding or fading.
pub const GAP: f64 = 0.75;
/// The most an actor moves in all, its path and a glide together (px/s): 1 px a frame at 16 fps.
pub const TOP: f32 = 15.0;
/// The slowest a glide closes its offset (px/s), however fast the path itself is.
const MIN_GLIDE: f32 = 6.0;
/// A glide's ease in and out (s).
const RAMP: f32 = 0.6;

/// Smoothstep.
pub fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// The canvas a position was measured in: a resize rescales remembered positions.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Frame {
    pub w: f32,
    /// the ground line (scene px from the top)
    pub gy: f32,
}

impl Frame {
    pub fn new(w: i32, gy: i32) -> Self {
        Frame { w: w.max(1) as f32, gy: gy.max(1) as f32 }
    }
    /// `p` (measured in `self`) in frame `to`: x by width, y by the ground line.
    pub fn map(&self, p: (f32, f32), to: &Frame) -> (f32, f32) {
        if self == to || self.w <= 0.0 {
            return p;
        }
        (p.0 * to.w / self.w, p.1 * to.gy / self.gy)
    }
}

/// Progress 0..1 of a glide `tau` seconds in, lasting `dur`: eased in over `RAMP`, a steady
/// speed, eased out over `RAMP`.
fn ramp(tau: f32, dur: f32) -> f32 {
    let (a, dur) = (RAMP, dur.max(2.0 * RAMP));
    let v = 1.0 / (dur - a);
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

/// Keeps one actor's drawn point continuous (see the module docs).
#[derive(Clone, Copy, Debug, Default)]
pub struct Glide {
    /// where it was drawn last, when, and in which frame
    last: Option<(f32, f32)>,
    t: f64,
    frame: Frame,
    /// the offset being eased away, since when, over how long (0: none)
    off: (f32, f32),
    g0: f64,
    dur: f32,
}

impl Glide {
    /// Start from `p` (an entrance: the first point drawn is `p`, then it glides onto its path).
    pub fn start_at(p: (f32, f32), t: f64, frame: Frame) -> Self {
        Glide { last: Some(p), t, frame, ..Default::default() }
    }
    /// The point to draw. `p`: where the actor's path puts it now; `speed`: the most the path
    /// itself moves (px/s), so its own motion is never taken for a jump.
    pub fn at(&mut self, p: (f32, f32), t: f64, frame: Frame, speed: f32) -> (f32, f32) {
        let gliding = self.dur > 0.0;
        let k = if gliding { 1.0 - ramp((t - self.g0) as f32, self.dur) } else { 0.0 };
        if gliding && k <= 0.0 {
            self.dur = 0.0;
        }
        let mut drawn = (p.0 + self.off.0 * k, p.1 + self.off.1 * k);
        if let Some(last) = self.last {
            let dt = t - self.t;
            if !(0.0..GAP).contains(&dt) {
                // nobody watched: snap
                self.dur = 0.0;
                drawn = p;
            } else {
                let last = self.frame.map(last, &frame);
                let glide_v = (TOP - speed).max(MIN_GLIDE);
                let allow = (speed + if gliding { glide_v } else { 0.0 }) * dt as f32 + 0.75;
                let (dx, dy) = (drawn.0 - last.0, drawn.1 - last.1);
                if dx * dx + dy * dy > allow * allow {
                    // the path jumped: take the jump up as an offset and ease it away
                    self.off = (last.0 - p.0, last.1 - p.1);
                    self.g0 = t;
                    self.dur = (self.off.0.hypot(self.off.1) / glide_v + RAMP).clamp(2.0 * RAMP, 20.0);
                    drawn = last;
                }
            }
        }
        (self.last, self.t, self.frame) = (Some(drawn), t, frame);
        drawn
    }
    /// Is it on its path (no offset left to ease)?
    pub fn settled(&self) -> bool {
        self.dur <= 0.0
    }
    /// Where it was drawn last, and when.
    pub fn last(&self) -> Option<(f32, f32)> {
        self.last
    }
    pub fn t(&self) -> f64 {
        self.t
    }
    /// The frame it last drew in.
    pub fn frame(&self) -> Frame {
        self.frame
    }
}

/// A presence level that rises while wanted and falls when not (linear in time, eased on
/// output), so a fade that reverses mid-way turns around without a jump.
#[derive(Clone, Copy, Debug)]
pub struct Fade {
    lvl: f32,
    t: f64,
}

impl Default for Fade {
    /// Out, never stepped: its first step snaps (what is there at the first frame is just there).
    fn default() -> Self {
        Fade { lvl: 0.0, t: f64::NEG_INFINITY }
    }
}

impl Fade {
    /// Already fully in (`true`) or out.
    pub fn new(on: bool, t: f64) -> Self {
        Fade { lvl: if on { 1.0 } else { 0.0 }, t }
    }
    /// Step toward `on` (rising over `din` s, falling over `dout` s); the eased level 0..1.
    pub fn step(&mut self, on: bool, t: f64, din: f32, dout: f32) -> f32 {
        let dt = t - self.t;
        self.t = t;
        if !(0.0..GAP).contains(&dt) {
            self.lvl = if on { 1.0 } else { 0.0 };
        } else if on {
            self.lvl = (self.lvl + dt as f32 / din.max(1e-3)).min(1.0);
        } else {
            self.lvl = (self.lvl - dt as f32 / dout.max(1e-3)).max(0.0);
        }
        ease(self.lvl)
    }
    /// The eased level, without stepping.
    pub fn get(&self) -> f32 {
        ease(self.lvl)
    }
    /// The raw linear level.
    pub fn raw(&self) -> f32 {
        self.lvl
    }
}

/// One actor in a [`Life`].
#[derive(Clone, Debug)]
pub struct Actor<P> {
    pub key: u64,
    pub fade: Fade,
    pub glide: Glide,
    /// drawn this frame (a live actor); false while it exits
    pub seen: bool,
    /// true on the frame it was born
    pub fresh: bool,
    /// what the exit draws from (the last payload it was seen with)
    pub p: P,
}

impl<P> Actor<P> {
    /// Presence 0..1 (eased).
    pub fn presence(&self) -> f32 {
        self.fade.get()
    }
}

/// The actors of one kind, keyed by a stable id. Each frame: [`Life::begin`], then
/// [`Life::see`] per live actor, then [`Life::end`]; the actors still exiting are those with
/// `seen == false` (draw them from their payload with their presence).
#[derive(Clone, Debug)]
pub struct Life<P> {
    pub actors: Vec<Actor<P>>,
    t: f64,
    /// the last frame was long ago (or never): what is there is just there, no entrances
    snap: bool,
    din: f32,
    dout: f32,
}

impl<P> Default for Life<P> {
    fn default() -> Self {
        Life { actors: vec![], t: f64::NEG_INFINITY, snap: true, din: 0.6, dout: 0.6 }
    }
}

impl<P: Clone> Life<P> {
    /// Enter over `din` s, exit over `dout` s.
    pub fn new(din: f32, dout: f32) -> Self {
        Life { din, dout, ..Default::default() }
    }
    pub fn begin(&mut self, t: f64) {
        self.snap = !(0.0..GAP).contains(&(t - self.t));
        if self.snap {
            // nobody saw them leave: gone at once
            self.actors.retain(|a| a.seen);
        }
        self.t = t;
        for a in &mut self.actors {
            a.seen = false;
            a.fresh = false;
        }
    }
    /// This actor is on show this frame (payload `p`). Returns it, stepped (presence rising).
    pub fn see(&mut self, key: u64, p: P) -> &mut Actor<P> {
        let (t, din, dout) = (self.t, self.din, self.dout);
        let i = match self.actors.iter().position(|a| a.key == key) {
            Some(i) => i,
            None => {
                let snap = self.snap;
                self.actors.push(Actor { key, fade: Fade::new(snap, t), glide: Glide::default(), seen: false, fresh: true, p: p.clone() });
                self.actors.len() - 1
            }
        };
        let a = &mut self.actors[i];
        if !a.seen {
            a.fade.step(true, t, din, dout);
        }
        a.seen = true;
        a.p = p;
        a
    }
    /// Close the frame: actors not seen fade out; those fully gone are dropped.
    pub fn end(&mut self) {
        let (t, din, dout) = (self.t, self.din, self.dout);
        for a in self.actors.iter_mut().filter(|a| !a.seen) {
            a.fade.step(false, t, din, dout);
        }
        self.actors.retain(|a| a.seen || a.fade.raw() > 0.0);
    }
    /// The actors exiting this frame.
    pub fn leaving(&mut self) -> impl Iterator<Item = &mut Actor<P>> {
        self.actors.iter_mut().filter(|a| !a.seen)
    }
    /// Was the last `begin` a snap (first frame, or after a gap)?
    pub fn snapped(&self) -> bool {
        self.snap
    }
}

/// A stable key from parts (FNV-1a).
pub fn key(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for p in parts {
        for b in p.iter().chain(std::iter::once(&0xffu8)) {
            h = (h ^ *b as u64).wrapping_mul(0x100000001b3);
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 16.0;

    #[test]
    fn a_jump_becomes_a_glide_at_most_a_pixel_a_frame() {
        let f = Frame::new(170, 44);
        let mut g = Glide::default();
        let mut t = 0.0;
        let mut last = g.at((10.0, 10.0), t, f, 0.0);
        for k in 0..200 {
            t += DT;
            // the path jumps 40 px at frame 10
            let p = if k < 10 { (10.0, 10.0) } else { (50.0, 10.0) };
            let d = g.at(p, t, f, 0.0);
            assert!((d.0 - last.0).abs() <= TOP * DT as f32 + 1e-3, "frame {k}: {last:?} -> {d:?}");
            last = d;
        }
        assert_eq!(last, (50.0, 10.0));
        assert!(g.settled());
    }

    #[test]
    fn its_own_path_is_followed_exactly() {
        let f = Frame::new(170, 44);
        let mut g = Glide::default();
        for k in 0..100 {
            let t = k as f64 * DT;
            let p = ((t * 1.0).sin() as f32 * 8.0, 5.0);
            assert_eq!(g.at(p, t, f, 8.0), p);
        }
    }

    #[test]
    fn a_gap_snaps() {
        let f = Frame::new(170, 44);
        let mut g = Glide::default();
        g.at((0.0, 0.0), 0.0, f, 0.0);
        assert_eq!(g.at((80.0, 0.0), 5.0, f, 0.0), (80.0, 0.0));
    }

    #[test]
    fn a_resize_rescales_what_it_remembers() {
        let mut g = Glide::default();
        g.at((50.0, 40.0), 0.0, Frame::new(100, 44), 0.0);
        // twice as wide: its spot doubles too, so there is nothing to glide
        assert_eq!(g.at((100.0, 40.0), DT, Frame::new(200, 44), 0.0), (100.0, 40.0));
    }

    #[test]
    fn life_fades_in_out_and_turns_around() {
        let mut l: Life<u8> = Life::new(0.5, 0.5);
        let mut t = 0.0;
        // first frame: already there
        l.begin(t);
        assert_eq!(l.see(1, 0).presence(), 1.0);
        l.end();
        // a newcomer fades in
        let mut prev = 0.0;
        for _ in 0..12 {
            t += DT;
            l.begin(t);
            l.see(1, 0);
            let p = l.see(2, 0).presence();
            assert!(p >= prev && p - prev < 0.25);
            prev = p;
            l.end();
        }
        assert_eq!(prev, 1.0);
        // 2 leaves: it keeps being there (unseen), fading
        for _ in 0..4 {
            t += DT;
            l.begin(t);
            l.see(1, 0);
            l.end();
            let p = l.actors.iter().find(|a| a.key == 2).unwrap().presence();
            assert!(p < prev && prev - p < 0.25);
            prev = p;
        }
        // and comes back: no jump
        t += DT;
        l.begin(t);
        let p = l.see(2, 0).presence();
        assert!(p > prev && p - prev < 0.25);
        l.end();
    }
}

/// Displayed numbers (bar lengths, percentages) eased toward each new reading every frame, so a
/// data tick shows as a glide instead of a jump. Keyed by a stable name; entries not drawn for a
/// while are dropped. `snap` (calm mode, or no frames between ticks) shows readings as they are.
#[derive(Default)]
pub struct Values {
    m: std::collections::HashMap<String, (f32, f64)>,
    dt: f32,
    t: f64,
    snap: bool,
    /// some value drawn this frame has not reached its target yet
    moving: bool,
}

impl Values {
    /// Time constant of the glide (s): about 90% of the way in 0.6 s.
    pub const TAU: f32 = 0.25;

    /// Start a frame: `dt` seconds since the last one, `t` the app clock.
    pub fn frame(&mut self, dt: f32, t: f64, snap: bool) {
        self.dt = dt.max(0.0);
        self.t = t;
        self.snap = snap;
        self.moving = false;
        if self.m.len() > 96 {
            self.m.retain(|_, (_, seen)| t - *seen < 10.0);
        }
    }

    /// Did a value drawn in the last frame stop short of its target (so another frame is wanted)?
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// The value to draw for `key` this frame, gliding toward `target`.
    pub fn get(&mut self, key: &str, target: f32) -> f32 {
        if !target.is_finite() {
            return target;
        }
        let (dt, t, snap) = (self.dt, self.t, self.snap);
        match self.m.get_mut(key) {
            Some((v, seen)) => {
                // a value not drawn for a while (another view, a row that left) starts where it is
                if snap || t - *seen > 2.0 || !v.is_finite() {
                    *v = target;
                } else {
                    *v += (target - *v) * (1.0 - (-dt / Self::TAU).exp());
                    if (target - *v).abs() <= 1e-3 * target.abs().max(1.0) {
                        *v = target;
                    } else {
                        self.moving = true;
                    }
                }
                *seen = t;
                *v
            }
            None => {
                self.m.insert(key.to_string(), (target, t));
                target
            }
        }
    }
}

#[cfg(test)]
mod values_tests {
    use super::Values;

    #[test]
    fn values_glide_toward_a_new_reading_and_snap_when_asked() {
        let mut v = Values::default();
        v.frame(1.0 / 16.0, 0.0, false);
        assert_eq!(v.get("cpu", 10.0), 10.0); // first sight: as read
        let mut last = 10.0;
        for k in 1..=16 {
            v.frame(1.0 / 16.0, k as f64 / 16.0, false);
            let x = v.get("cpu", 50.0);
            assert!(x > last && x <= 50.0, "monotone glide: {last} -> {x}");
            last = x;
        }
        assert!(last > 45.0, "nearly there after a second: {last}");
        v.frame(1.0 / 16.0, 1.1, true);
        assert_eq!(v.get("cpu", 20.0), 20.0); // snap
    }
}
