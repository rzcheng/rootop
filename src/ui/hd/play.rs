//! The Sky Garden's characters and what they do, and why (round 5, "Fun things happening").
//!
//! Every behaviour is a pure function of time (looping paths, eased segments, poses held at
//! least 0.2 s of real time) and of stable hashes of run ids; nothing is random frame to frame.
//! Every speed is in px per second (authored at the default 16 fps, about a pixel a frame there):
//! more frames make a move smoother, never faster, and state steps by the real time elapsed, so
//! the burst frames of a fast data tick (`--hz`) change nothing either.
//!
//!   running   works in its slot; the fidget is the CPU strain (chill, busy, sweaty, on fire)
//!   stalled   naps in its slot (nightcap, breathing, z's); wakes with a stretch, cap off
//!   crashed   sulks under its own raincloud (it gathers, rain starts inside, a puddle forms)
//!   stage 0   peeks out of the soil, glancing left and right
//!   finished  free time: the newest swings, the oldest floats in the pond, a bed's finished
//!             batch stacks into a tower, a pair plays leapfrog; the one that just finished
//!             waves at the Seedwyrm bringing its seed. A run away from its slot leaves a
//!             flower stake there. At night the players sit on the island's edge.
//!   bees      a working session hums along the blossoms with pollen; idle ones play tag.
use super::px::*;
use super::sprites::{self as S, Face, Feet, Pose, Run, State};
use super::world::{K, LEAP_GAP, Layer};
use super::wyrm;
use crate::ui::canvas::Canvas;
use crate::ui::garden::{Garden, HdFrame, SceneIn, St};
use std::collections::HashMap;

/// Tests: a sprout drawn this frame (key, x, feet y, the row it's cut off below, floating in
/// the pond's ring).
#[cfg(test)]
pub type Wet = (String, f32, f32, Option<i32>, bool);

/// The frame rate the speeds were authored at (the default): a speed of `0.8 * PACE_FPS` px/s
/// is 0.8 px a frame there, and smaller steps at a higher frame rate.
pub const PACE_FPS: f32 = 16.0;

/// What a finished run is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// in its slot (finished runs: bloomed idle; small windows: a happy hop)
    Slot,
    /// it just finished: waves at the Seedwyrm bringing its seed
    Wave,
    Swing,
    Pond,
    /// the tower: its place in the stack (0 the base)
    Tower(u8),
    /// leapfrog: 0 or 1
    Leap(u8),
    /// night: a seat on the island's edge
    Sit(u8),
}

impl Role {
    fn roams(self) -> bool {
        !matches!(self, Role::Slot | Role::Wave)
    }
}

#[derive(Clone, Debug)]
enum Mode {
    /// in its slot
    Home,
    /// walking along the ground toward a role's spot (or home)
    /// `y0`: how far below the walking line it set off (getting up from sitting or the pond)
    /// `hot`: the pond was lava when it set off (it leaps over it rather than wading)
    Walk { from: f32, t0: f64, to: Role, dest: f32, y0: f32, hot: bool },
    /// at its spot, since when
    At { role: Role, since: f64 },
}

#[derive(Clone, Debug)]
struct Actor {
    mode: Mode,
    /// where it stands (HD px, its centre), as last drawn
    x: f32,
    /// its home x, eased toward its slot (a re-layout glides it)
    home: f32,
    home_t: f64,
    /// run state history: when it became what it is
    state: St,
    since: f64,
    prev: St,
    stage: u8,
    stage_t: f64,
    born: f64,
    /// when its last nap ended (its cap lifts off from then, whatever it does next)
    woke: f64,
    /// a held direction (walkers face where they go)
    dir: i32,
    /// when it left the scene's data (a cleared run: it sinks where it stands)
    gone: Option<f64>,
    /// where it sinks (where it was last drawn)
    sink: (f32, f32),
    key: String,
    bed: usize,
    lift: f32,
}

#[derive(Default)]
pub struct Play {
    actors: HashMap<String, Actor>,
    /// when each run was first seen finished
    done_since: HashMap<String, f64>,
    /// group behaviours: when the group began (all arrived), and when it was told to stop
    tower: Group,
    /// the tower stands on the pond's near bank (nobody floats in the pond): every other cycle
    /// its top one dives in. Fixed while the tower plays.
    bank: bool,
    leap: Group,
    swing: Group,
    pond: Group,
    /// the strain level drawn and when it changed (the face switch is covered by a blink)
    /// the strain level drawn, when it changed, and the one before
    ld: (i32, f64, i32),
    /// per bed: its mailbox flag (up?) and when it changed
    mail: HashMap<String, Mail>,
    /// the wyrm's anchors per look (seed, tail), built once
    anch: HashMap<(usize, bool), Anchors>,
    t_last: f64,
    drops: Vec<Drop>,
    /// baked sprout poses, and the light they were baked in
    bake: std::cell::RefCell<FxMap<u64, std::rc::Rc<Baked>>>,
    rig_epoch: std::cell::Cell<u64>,
    wyrm_bake: std::cell::RefCell<FxMap<u64, std::rc::Rc<Pixels>>>,
    trails: Vec<TrailRec>,
    /// this flight's seed target (flight key, x)
    drop: std::cell::Cell<Option<(i64, Option<f32>)>>,
    /// where each sprout was drawn this frame (key → x, feet y)
    drawn: std::cell::RefCell<HashMap<String, (f32, f32)>>,
    /// where each sprout was drawn last frame, and whether this frame follows on from it
    last_at: std::cell::RefCell<HashMap<String, (f32, f32)>>,
    slew: std::cell::Cell<bool>,
    size: (i32, i32),
    resized: bool,
    /// each slot sprout's lift last frame (its slew limit)
    dy_last: std::cell::RefCell<HashMap<String, f32>>,
    /// the bees' visibility (they fade out at night and back at dawn)
    bee_vis: f32,
    /// each flying bee's fade (by identity): (opacity, kind, bed, slot)
    bee_fade: HashMap<String, (f32, u8, usize, usize)>,
    /// where each flying bee was drawn (it glides to a moved path at the 1-px rule)
    bee_pos: HashMap<String, (f32, f32)>,
    /// each bee resting on a post (by identity): where it is, and where it's flying
    perch: HashMap<String, Perch>,
    /// the swing's amplitude (px at the seat), eased between day and night
    swing_amp: std::cell::Cell<f32>,
    /// the play spots the groups were placed for (a new layout breaks them up)
    spots_were: Option<super::world::Spots>,
    /// on fire: where the head fires burn this frame (their light on the soil, drawn by the
    /// world next frame), and the flame sprites (per pose and size)
    pub burners: std::cell::RefCell<Vec<(f32, f32)>>,
    flames: std::cell::RefCell<FxMap<FlameKey, std::rc::Rc<Spr>>>,
    /// tests: each lava jumper's clearance over the lake this frame (key, airborne, the gap
    /// between its lowest pixel over the lake and the lake's surface; none when nothing of it is
    /// over the lake)
    #[cfg(test)]
    pub lava_probe: std::cell::RefCell<Vec<(String, bool, Option<i32>)>>,
    /// tests: each head fire this frame (key, flame height)
    #[cfg(test)]
    pub fire_h: std::cell::RefCell<Vec<(String, f32)>>,
    /// tests: how much nightcap each sprout wears this frame (key, 0..1)
    #[cfg(test)]
    pub caps: std::cell::RefCell<Vec<(String, f32)>>,
    /// tests: where each sprout was drawn this frame (key, x, feet y)
    #[cfg(test)]
    pub probe: std::cell::RefCell<Vec<(String, f32, f32)>>,
    /// tests: each sprout drawn this frame (key, x, feet y, the row it's cut off below, floating
    /// in the pond's ring)
    #[cfg(test)]
    pub wet: std::cell::RefCell<Vec<Wet>>,
}

#[derive(Clone, Debug, Default)]
struct Group {
    /// the members (run keys), in role order
    members: Vec<String>,
    start: Option<f64>,
    stop: Option<f64>,
    /// calm mode began while it played (it settles and holds until calm ends)
    calm: Option<f64>,
}

impl Group {
    /// When it began to settle: told to stop, or calm.
    fn halt(&self) -> Option<f64> {
        match (self.stop, self.calm) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}

struct Ctx<'a> {
    t: f64,
    /// the real time since the last frame (0 after a gap: a pause, the first frame, a jump)
    dt: f32,
    night: bool,
    /// the light is going (or coming): headlamps on, fading with the night
    dusk: bool,
    calm: bool,
    small: bool,
    heat: u8,
    /// on fire: the pond is lava (from strain 2.5), and how far the head fires are in (eased
    /// over 2.5 s as the level comes and goes)
    lava: bool,
    burn: f32,
    layer: &'a Layer,
}

impl Play {
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, cv: &mut Canvas, layer: &Layer, l: &Light, si: &SceneIn, fr: &HdFrame, g: &mut Garden, calm: bool) {
        let t = si.t;
        #[cfg(test)]
        self.probe.borrow_mut().clear();
        #[cfg(test)]
        self.wet.borrow_mut().clear();
        let geo = &layer.geo;
        let gy = geo.gy as f32;
        let night = l.m.night();
        let ld = si.heat.round().clamp(0.0, 3.0) as i32;
        if ld != self.ld.0 {
            self.ld = (ld, t, self.ld.0);
        }
        {
            use std::hash::{Hash, Hasher};
            let mut h = FxH::default();
            l.m.key_bits().hash(&mut h);
            let e = h.finish();
            if e != self.rig_epoch.get() {
                self.rig_epoch.set(e);
                self.bake.borrow_mut().clear();
                self.wyrm_bake.borrow_mut().clear();
            }
        }
        // a gap in time (a pause, the first frame, a rewind jump): everyone takes their place
        let gap = !(0.0..2.0).contains(&(t - self.t_last));
        let fdt = if gap { 0.0 } else { (t - self.t_last).min(0.5) as f32 };
        let (lvl, lt, prev) = self.ld;
        let ku = ease(((t - lt) / 2.5) as f32);
        let burn = if lvl == 3 {
            if prev == 3 { 1.0 } else { ku }
        } else if prev == 3 {
            1.0 - ku
        } else {
            0.0
        };
        self.burners.borrow_mut().clear();
        #[cfg(test)]
        self.lava_probe.borrow_mut().clear();
        #[cfg(test)]
        self.fire_h.borrow_mut().clear();
        #[cfg(test)]
        self.caps.borrow_mut().clear();
        let c = Ctx { t, dt: fdt, night, dusk: l.m.night > 0.35, calm, small: geo.small, heat: ld as u8, lava: ld >= 3, burn, layer };
        // a resize (`g`, the window) re-lays the whole scene at once: the beds and the ground
        // move with it, so the sprouts take their new places at once too (no crawl after them)
        let resized = self.size != (cv.w, cv.h);
        self.slew.set(!gap && !resized);
        if gap || resized {
            self.last_at.borrow_mut().clear();
            self.dy_last.borrow_mut().clear();
        }
        self.size = (cv.w, cv.h);
        self.resized = resized;
        let dt = if gap { 10.0 } else { (t - self.t_last) as f32 };
        self.t_last = t;
        let want = if night { 0.0 } else { 1.0 };
        self.bee_vis += (want - self.bee_vis).clamp(-dt / 1.5, dt / 1.5);
        let amp = if night { 3.0 } else { 10.0 };
        let was = if gap { amp } else { self.swing_amp.get() };
        self.swing_amp.set(was + (amp - was).clamp(-dt * 2.0, dt * 2.0));
        self.sync_actors(si, &c, gap);
        let roles = self.assign(si, &c, fr);
        self.advance(&c, &roles, gap);
        // ---- draw, back to front
        self.drawn.borrow_mut().clear();
        let keys: Vec<String> = self.actors.keys().cloned().collect();
        let mut order: Vec<&String> = keys.iter().collect();
        order.sort();
        // a cleared run sinks into the ground where it stands
        for k in &order {
            let a = &self.actors[*k];
            if let Some(g0) = a.gone {
                self.draw_sinking(cv, l, &c, a, g0);
            }
        }
        let live = |a: &Actor| a.gone.is_none();
        // walkers stand behind the beds' front row
        for k in &order {
            let a = &self.actors[*k];
            if let (Mode::Walk { .. }, true) = (&a.mode, live(a)) {
                self.draw_walker(cv, l, &c, a);
            }
        }
        // flower stakes in the slots of runs that are away (they fade in as it steps out)
        for k in &order {
            let a = &self.actors[*k];
            let away = (self.drawn_x(a) - a.home).abs();
            if a.state == St::Done && !c.small {
                // (a cleared run's stake fades away as it sinks)
                let gone = a.gone.map(|g0| 1.0 - ease(((c.t - g0) / 1.2) as f32)).unwrap_or(1.0);
                let away = if a.gone.is_some() { (a.sink.0 - a.home).abs() } else { away };
                let k_in = cl((away - 6.0) / 10.0) * gone;
                if k_in > 0.0 {
                    let pet = S::look_of(&a.key).petal;
                    S::marker_spr(l, a.home.round(), gy - a.lift - 2.0, pet).blit(cv, None, k_in);
                }
            }
        }
        // the beds' posts (drawn in the world layer) stand in front of the runs in their slots:
        // keep their pixels as they are now, and put them back once the runs are drawn
        let posts: Vec<(i32, i32, Rgb)> = c
            .layer
            .geo
            .beds
            .iter()
            .filter(|b| b.lift == 0)
            .flat_map(|b| super::world::post_px(b.x0, b.x1, c.layer.geo.gy))
            .filter(|&(x, y)| cv.ok(x, y))
            .map(|(x, y)| (x, y, Paint::read(cv, x, y)))
            .collect();
        // the mailboxes stand behind the runs (one gliding to a new place passes behind them)
        self.mailboxes(cv, l, &c, si);
        // the runs in their slots
        for k in &order {
            let a = &self.actors[*k];
            if live(a) && (matches!(a.mode, Mode::Home) || matches!(a.mode, Mode::At { role: Role::Wave | Role::Slot, .. })) {
                self.draw_home(cv, l, &c, a, fr, g);
            }
        }
        for &(x, y, col) in &posts {
            cv.pi(x, y, col);
        }
        // bees perched on the posts sit in front of them (and so of the runs beside them)
        self.bees(cv, l, &c, g, si, true);
        // play spots
        self.draw_pond(cv, l, &c);
        self.draw_leap(cv, l, &c);
        self.draw_tower(cv, l, &c);
        self.draw_swing(cv, l, &c);
        for k in &order {
            let a = &self.actors[*k];
            if let (Mode::At { role: Role::Sit(i), since }, true) = (&a.mode, live(a)) {
                self.draw_sitter(cv, l, &c, a, *i, *since);
            }
        }
        // anyone at a spot whose group isn't playing (waiting, or just after it broke up)
        for k in &order {
            let a = &self.actors[*k];
            if live(a) && matches!(a.mode, Mode::At { .. }) && !self.drawn.borrow().contains_key(&a.key) {
                self.stand(cv, l, &c, a);
            }
        }
        #[cfg(test)]
        let pt = std::time::Instant::now();
        self.bees(cv, l, &c, g, si, false);
        #[cfg(test)]
        let pt2 = std::time::Instant::now();
        self.wyrm(cv, l, &c, fr, si);
        #[cfg(test)]
        super::scene::PROF.with(|p| {
            let mut p = p.borrow_mut();
            p.push(("play: bees", pt2.duration_since(pt).as_secs_f64()));
            p.push(("play: wyrm", pt2.elapsed().as_secs_f64()));
        });
        // where each was drawn: the next walk starts from there
        let drawn = self.drawn.borrow().clone();
        for (k, (x, _)) in drawn {
            if let Some(a) = self.actors.get_mut(&k)
                && !matches!(a.mode, Mode::Walk { .. })
            {
                a.x = x;
            }
        }
    }

    /// Tests: an actor's mode, as text.
    #[cfg(test)]
    pub fn debug(&self, key: &str) -> String {
        self.actors.get(key).map(|a| format!("{:?} x={:.1} home={:.1}", a.mode, a.x, a.home)).unwrap_or_default()
    }

    /// How far below the walking line it was last drawn (0 when it stood on the ground).
    fn drawn_y0(&self, a: &Actor, c: &Ctx) -> f32 {
        let x = self.drawn_x(a);
        // (a swimmer turning back mid-pond is already as deep as it should be there)
        let land = c.layer.geo.surf_at(x) - 2.0 - a.lift;
        let line = land + wade(c, a, x, land).map(|w| w.0).unwrap_or(0.0);
        self.drawn.borrow().get(&a.key).map(|p| (p.1 - line).max(0.0)).unwrap_or(0.0)
    }

    fn drawn_x(&self, a: &Actor) -> f32 {
        self.drawn.borrow().get(&a.key).map(|p| p.0).unwrap_or(a.x)
    }

    /// A cleared run sinks into the ground where it stood (1.2 s), as the standard look's do (in
    /// the pond, under the water).
    fn draw_sinking(&self, cv: &mut Canvas, l: &Light, c: &Ctx, a: &Actor, g0: f64) {
        let u = ((c.t - g0) / 1.2).clamp(0.0, 1.0) as f32;
        let (x, gy) = a.sink;
        let mut pose = Pose { emerge: Some(1.0 - ease(u)), face: Some(Face::Happy), ..Default::default() };
        // (on fire a running run takes its head fire down with it, dying down as it goes; a
        // crashed one's raincloud thins away)
        let mut fx = burning_fx(a, c, &mut pose);
        if a.state == St::Dead {
            fx.push((Extra::Rain(1.0 - ease(u), 0.0), c.t));
        }
        // (one cleared while wading goes under the water where it is, never down through it as
        // if it were ground)
        let wet = wade(c, a, x, gy).filter(|w| w.2 > 0.0);
        let clip = wet.map_or(gy, |w| gy.min(w.1 - 1.0));
        let info = self.sprout(cv, l, c, a, x.round(), gy.round(), &pose, &fx, Some(clip.round() as i32), false);
        if let Some((_, wl, deep)) = wet {
            ripples(cv, x.round(), wl, info.rx, deep * (1.0 - u));
        }
    }

    // ------------------------------------------------------------ bookkeeping
    fn sync_actors(&mut self, si: &SceneIn, c: &Ctx, gap: bool) {
        let t = c.t;
        let mut seen = vec![];
        for (bi, b) in si.beds.iter().enumerate() {
            for sp in &b.sprouts {
                seen.push(sp.key.clone());
                let slot = sp.x as f32 * K + 11.0;
                let stage = stage_of(sp.frac);
                let lift = b.lift as f32 * K;
                let a = self.actors.entry(sp.key.clone()).or_insert_with(|| Actor {
                    mode: Mode::Home,
                    x: slot,
                    home: slot,
                    home_t: t,
                    state: sp.st,
                    since: if gap { t - 600.0 } else { t },
                    prev: sp.st,
                    stage,
                    stage_t: t - 10.0,
                    born: if gap { t - 10.0 } else { t },
                    woke: f64::NEG_INFINITY,
                    dir: 1,
                    gone: None,
                    sink: (0.0, 0.0),
                    key: sp.key.clone(),
                    bed: bi,
                    lift,
                });
                a.gone = None;
                a.bed = bi;
                a.lift = lift;
                if a.state != sp.st {
                    if a.state == St::Stall {
                        a.woke = t;
                    }
                    a.prev = a.state;
                    a.state = sp.st;
                    a.since = t;
                }
                if a.stage != stage {
                    a.stage = stage;
                    a.stage_t = t;
                }
                // the home glides to a moved slot (0.8 px a frame at 16 fps)
                let v = 0.8 * PACE_FPS;
                let dt = (t - a.home_t).clamp(0.0, 0.5) as f32;
                a.home_t = t;
                if gap || self.resized {
                    a.home = slot;
                } else {
                    let d = slot - a.home;
                    a.home += d.signum() * d.abs().min(v * dt);
                }
                if matches!(a.mode, Mode::Home) {
                    a.x = a.home;
                }
                if sp.st == St::Done {
                    self.done_since.entry(sp.key.clone()).or_insert(if gap { t - 600.0 } else { t });
                } else {
                    self.done_since.remove(&sp.key);
                }
            }
        }
        for (k, a) in self.actors.iter_mut() {
            if !seen.contains(k) && a.gone.is_none() {
                a.gone = Some(t);
                a.sink = self.drawn.borrow().get(k).copied().unwrap_or((a.x, c.layer.geo.surf_at(a.x) - 2.0 - a.lift));
            }
        }
        // a cleared run sinks into the soil where it stands (1.2 s), then it's gone
        self.actors.retain(|_, a| a.gone.is_none_or(|g0| t - g0 < 1.2 && !gap));
        self.done_since.retain(|k, _| seen.contains(k));
    }

    /// Who does what (a pure function of the data: which runs finished, when, and where).
    fn assign(&mut self, si: &SceneIn, c: &Ctx, fr: &HdFrame) -> HashMap<String, Role> {
        let mut roles = HashMap::new();
        let sp = &c.layer.geo.spots;
        // finished runs, oldest first
        let mut done: Vec<(&String, f64, usize)> = vec![];
        for (bi, b) in si.beds.iter().enumerate() {
            if b.lift > 0 {
                continue; // a terrace stays put
            }
            for s in &b.sprouts {
                if s.st == St::Done
                    && let Some(&d) = self.done_since.get(&s.key)
                {
                    done.push((&s.key, d, bi));
                }
            }
        }
        done.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(b.0)));
        if c.small {
            return roles; // no room to roam: they play in place
        }
        // the run that just finished waves at the Seedwyrm bringing its seed: one per bed (the
        // newest; when a whole batch finishes at once, the others go off to play)
        let seeded: Vec<f32> = fr.flight.as_ref().map(|f| f.4.clone()).unwrap_or_default();
        let mut rest: Vec<(&String, f64, usize)> = vec![];
        let mut waving: Vec<usize> = vec![];
        for d in done.iter().rev() {
            let b = &si.beds[d.2];
            let bed_seeded = seeded.iter().any(|&x| (x as i32) >= b.x0 - 2 && (x as i32) <= b.x1 + 2);
            let fresh = c.t - d.1 < 25.0 || (bed_seeded && c.t - d.1 < 60.0);
            if fresh && !waving.contains(&d.2) {
                waving.push(d.2);
                roles.insert(d.0.clone(), Role::Wave);
            } else {
                rest.push(*d);
            }
        }
        rest.reverse(); // oldest first again
        let take = |rest: &mut Vec<(&String, f64, usize)>, i: usize| -> String { rest.remove(i).0.clone() };
        if c.night {
            if self.tower.start.is_none() {
                self.bank = false;
            }
            if sp.swing.is_some() && !rest.is_empty() {
                let last = rest.len() - 1;
                let k = take(&mut rest, last);
                roles.insert(k, Role::Swing);
            }
            if sp.pond.is_some() && !rest.is_empty() {
                let k = take(&mut rest, 0);
                roles.insert(k, Role::Pond);
            }
            if sp.sit.is_some() {
                for (i, r) in rest.iter().take(5).enumerate() {
                    roles.insert(r.0.clone(), Role::Sit(i as u8));
                }
            }
            return roles;
        }
        if sp.swing.is_some() && !rest.is_empty() {
            let last = rest.len() - 1;
            let k = take(&mut rest, last);
            roles.insert(k, Role::Swing);
        }
        // the bed whose batch is mostly done: its finished runs stack (up to 3)
        let best_of = |rest: &[(&String, f64, usize)]| -> Option<(usize, usize)> {
            let mut best: Option<(usize, usize)> = None;
            for (bi, b) in si.beds.iter().enumerate() {
                let n_done = rest.iter().filter(|r| r.2 == bi).count();
                let all_done = b.sprouts.iter().filter(|s| s.st == St::Done).count();
                if n_done >= 2 && all_done * 2 >= b.sprouts.len() && best.is_none_or(|bb| n_done > bb.1) {
                    best = Some((bi, n_done));
                }
            }
            best
        };
        // a tower on the pond's bank, so its top one can dive in: then nobody floats in the pond
        // (the bank is decided when the tower forms, and kept while it plays)
        if self.tower.start.is_none() {
            // (never on lava: nobody dives into it)
            self.bank = sp.dive.is_some() && best_of(&rest).is_some() && !c.lava;
        }
        let bank = self.bank && sp.dive.is_some();
        if sp.pond.is_some() && !rest.is_empty() && !bank {
            let k = take(&mut rest, 0);
            roles.insert(k, Role::Pond);
        }
        if (sp.tower.is_some() || bank)
            && let Some((bi, _)) = best_of(&rest)
        {
            let mem: Vec<String> = rest.iter().filter(|r| r.2 == bi).take(3).map(|r| r.0.clone()).collect();
            rest.retain(|r| !mem.contains(r.0));
            for (i, k) in mem.into_iter().enumerate() {
                roles.insert(k, Role::Tower(i as u8));
            }
        }
        if sp.leap.is_some() && rest.len() >= 2 {
            for i in 0..2 {
                let k = take(&mut rest, 0);
                roles.insert(k, Role::Leap(i));
            }
        }
        roles
    }

    /// Where a role is played (HD px, ground x).
    fn spot(&self, c: &Ctx, r: Role, a: &Actor) -> f32 {
        let sp = &c.layer.geo.spots;
        match r {
            Role::Slot | Role::Wave => a.home,
            Role::Swing => sp.swing.unwrap_or(a.home),
            Role::Pond => sp.pond.map(|p| p.0 as f32 - 2.0).unwrap_or(a.home),
            Role::Tower(i) if self.bank => sp.dive.map(|x| x + [0.0, -22.0, -44.0][i as usize % 3]).unwrap_or(a.home),
            Role::Tower(i) => sp.tower.map(|x| x + [0.0, -24.0, 24.0][i as usize % 3]).unwrap_or(a.home),
            Role::Leap(i) => sp.leap.map(|x| x + i as f32 * LEAP_GAP).unwrap_or(a.home),
            Role::Sit(i) => sp.sit.map(|(x, p)| x + i as f32 * p).unwrap_or(a.home),
        }
    }

    /// Move every actor toward its role: walk out when free, play, and come back at a safe
    /// point when the data changes.
    fn advance(&mut self, c: &Ctx, roles: &HashMap<String, Role>, gap: bool) {
        let t = c.t;
        // groups: who belongs, when they all arrived, and whether they've been told to stop
        let want = |r: fn(&Role) -> bool| -> Vec<String> {
            let mut v: Vec<(&String, &Role)> = roles.iter().filter(|(_, x)| r(x)).collect();
            v.sort_by_key(|(_, x)| match x {
                Role::Tower(i) | Role::Leap(i) => *i,
                _ => 0,
            });
            v.into_iter().map(|(k, _)| k.clone()).collect()
        };
        let groups: [(&str, Vec<String>); 4] = [
            ("tower", want(|r| matches!(r, Role::Tower(_)))),
            ("leap", want(|r| matches!(r, Role::Leap(_)))),
            ("swing", want(|r| *r == Role::Swing)),
            ("pond", want(|r| *r == Role::Pond)),
        ];
        let mut reformed: Vec<String> = vec![];
        let bank = self.bank;
        // a new layout (a resize, the beds grew): the groups settle and re-form at the new spots
        let spots = c.layer.geo.spots.clone();
        let moved = self.spots_were.as_ref().is_some_and(|w| *w != spots);
        self.spots_were = Some(spots);
        for (name, mem) in groups {
            let grp = match name {
                "tower" => &mut self.tower,
                "leap" => &mut self.leap,
                "swing" => &mut self.swing,
                _ => &mut self.pond,
            };
            if (grp.members != mem || moved) && grp.start.is_some() && grp.stop.is_none() {
                grp.stop = Some(t);
            }
            // calm: settle and hold; afterwards carry on from the pose it settled in
            if c.calm {
                if grp.start.is_some() && grp.calm.is_none() {
                    grp.calm = Some(t);
                }
            } else if let (Some(ct), Some(st)) = (grp.calm, grp.start)
                && grp.stop.is_none()
            {
                grp.start = Some(match name {
                    "leap" => {
                        let d = leap_vault();
                        t - (((ct - st) / d).floor() + 1.0) * d
                    }
                    _ => t,
                });
                grp.calm = None;
            } else if !c.calm {
                grp.calm = None;
            }
            // settled after a stop: the group is over (its members walk on)
            if let (Some(st0), Some(sp)) = (grp.start, grp.stop) {
                let settled = match name {
                    "tower" if bank => dive_settled(st0, sp, t),
                    "tower" => tower_settled(st0, sp, t),
                    "leap" => leap_settled(st0, sp, t),
                    "swing" => t - sp > swing_out(),
                    _ => t - sp > pond_out(),
                };
                if settled {
                    reformed.extend(grp.members.iter().cloned());
                    *grp = Group::default();
                }
            }
            if grp.start.is_none() && grp.members != mem {
                grp.members = mem;
                grp.stop = None;
            }
        }
        let keys: Vec<String> = self.actors.keys().cloned().collect();
        for k in keys {
            let target = *roles.get(&k).unwrap_or(&Role::Slot);
            let a = self.actors.get(&k).cloned().expect("actor");
            let mut a2 = a.clone();
            if gap {
                // take places at once
                a2.x = if target.roams() { self.spot(c, target, &a) } else { a.home };
                a2.mode = if target.roams() { Mode::At { role: target, since: t - 600.0 } } else { Mode::Home };
                if target == Role::Wave {
                    a2.mode = Mode::At { role: Role::Wave, since: t };
                }
                self.actors.insert(k, a2);
                continue;
            }
            match a.mode.clone() {
                Mode::Home => {
                    if target == Role::Wave {
                        a2.mode = Mode::At { role: Role::Wave, since: t };
                    } else if target.roams() && !c.calm && a.gone.is_none() {
                        a2.mode = Mode::Walk { from: self.drawn_x(&a), t0: t, to: target, dest: f32::NAN, y0: self.drawn_y0(&a, c), hot: c.lava };
                    }
                }
                Mode::At { role, since } => {
                    if role == target && reformed.contains(&k) {
                        // its group broke up and re-forms: it enters again (walking to the new
                        // spot first if it moved)
                        a2.mode = if (self.drawn_x(&a) - self.spot(c, role, &a)).abs() > 1.0 {
                            Mode::Walk { from: self.drawn_x(&a), t0: t, to: role, dest: f32::NAN, y0: self.drawn_y0(&a, c), hot: c.lava }
                        } else {
                            Mode::At { role, since: t }
                        };
                    } else if role == target {
                        let grp_idle = match role {
                            Role::Tower(_) => self.tower.start.is_none(),
                            Role::Leap(_) => self.leap.start.is_none(),
                            Role::Swing => self.swing.start.is_none(),
                            Role::Pond => self.pond.start.is_none(),
                            _ => false,
                        };
                        if grp_idle && (self.drawn_x(&a) - self.spot(c, role, &a)).abs() > 1.0 {
                            a2.mode = Mode::Walk { from: self.drawn_x(&a), t0: t, to: role, dest: f32::NAN, y0: self.drawn_y0(&a, c), hot: c.lava };
                        }
                    } else if !role.roams() {
                        a2.mode = if target.roams() && !c.calm {
                            Mode::Walk { from: self.drawn_x(&a), t0: t, to: target, dest: f32::NAN, y0: self.drawn_y0(&a, c), hot: c.lava }
                        } else {
                            Mode::Home
                        };
                        if target == Role::Wave {
                            a2.mode = Mode::At { role: Role::Wave, since };
                        }
                    } else if self.released(c, role, &k) {
                        // its group finished at a safe point: walk to the new role (or home)
                        a2.mode = Mode::Walk { from: self.drawn_x(&a), t0: t, to: target, dest: f32::NAN, y0: self.drawn_y0(&a, c), hot: c.lava };
                    }
                }
                Mode::Walk { from, t0, to, dest: was, y0, hot } => {
                    let dest = if to.roams() { self.spot(c, to, &a) } else { a.home };
                    let (x, arrived, _) = walk_path(c, &a.key, from, dest, t - t0, hot, t0);
                    a2.x = x;
                    a2.dir = if dest >= from { 1 } else { -1 };
                    a2.mode = Mode::Walk { from, t0, to, dest, y0, hot };
                    if !hot && c.lava && crosses(c, a.x, dest) {
                        // the pond turned to lava before it got there: it'll leap it instead
                        a2.mode = Mode::Walk { from: a.x, t0: t, to, dest, y0: 0.0, hot: true };
                        a2.x = a.x;
                    } else if to != target {
                        // turned around on the way: walk on from here
                        a2.mode = Mode::Walk { from: a.x, t0: t, to: target, dest: f32::NAN, y0: self.drawn_y0(&a, c), hot: c.lava };
                        a2.x = a.x;
                    } else if !was.is_nan() && (dest - was).abs() > 0.5 && !arrived {
                        // its spot moved (a re-layout, a resize): head there from here
                        a2.mode = Mode::Walk { from: a.x, t0: t, to, dest, y0: 0.0, hot: c.lava };
                        a2.x = a.x;
                    } else if arrived {
                        a2.mode = if to.roams() { Mode::At { role: to, since: t } } else { Mode::Home };
                        a2.x = dest;
                    }
                }
            }
            self.actors.insert(k, a2);
        }
        // groups begin once everyone has arrived, and end once released
        let at_since = |me: &Play, k: &String, r: Role| -> Option<f64> {
            match me.actors.get(k).map(|a| &a.mode) {
                Some(Mode::At { role, since }) if *role == r => Some(*since),
                _ => None,
            }
        };
        let tw: Vec<Option<f64>> = self.tower.members.iter().enumerate().map(|(i, k)| at_since(self, k, Role::Tower(i as u8))).collect();
        let lp: Vec<Option<f64>> = self.leap.members.iter().enumerate().map(|(i, k)| at_since(self, k, Role::Leap(i as u8))).collect();
        let sw: Vec<Option<f64>> = self.swing.members.iter().map(|k| at_since(self, k, Role::Swing)).collect();
        let pd: Vec<Option<f64>> = self.pond.members.iter().map(|k| at_since(self, k, Role::Pond)).collect();
        for (grp, arr) in [(&mut self.tower, tw), (&mut self.leap, lp), (&mut self.swing, sw), (&mut self.pond, pd)] {
            if grp.start.is_none() && !grp.members.is_empty() && arr.iter().all(|a| a.is_some()) && grp.stop.is_none() {
                grp.start = Some(arr.iter().flatten().fold(f64::MIN, |m, v| m.max(*v)).max(t - 600.0));
            }
            if grp.members.is_empty() {
                grp.start = None;
                grp.stop = None;
            }
        }
    }

    /// Has this group reached the safe point after it was told to stop?
    fn released(&self, c: &Ctx, role: Role, _key: &str) -> bool {
        let g = match role {
            Role::Tower(_) => &self.tower,
            Role::Leap(_) => &self.leap,
            Role::Swing => &self.swing,
            Role::Pond => &self.pond,
            _ => return true,
        };
        let _ = c;
        g.start.is_none()
    }

    // ------------------------------------------------------------ drawing
    #[allow(clippy::too_many_arguments)]
    fn sprout(
        &self,
        cv: &mut Canvas,
        l: &Light,
        c: &Ctx,
        a: &Actor,
        x: f32,
        gy: f32,
        pose: &Pose,
        extras: &[(Extra, f64)],
        clip: Option<i32>,
        shadow: bool,
    ) -> S::Info {
        let run = Run { id: &a.key, stage: a.stage.min(4), state: st_of(a.state), heat: c.heat };
        // the 1-px rule, enforced: whatever its pose does, a sprout never moves more than a pixel
        // a frame at 16 fps or more (a pixel per 1/16 s below that, so it keeps pace); a resize
        // re-places it, then it glides to its new place
        let (x, gy) = {
            let mut m = self.last_at.borrow_mut();
            let r = (PACE_FPS * c.dt).max(1.0);
            let (x, gy) = match m.get(&a.key) {
                Some(&(lx, ly)) if self.slew.get() => (x.clamp(lx - r, lx + r), gy.clamp(ly - r, ly + r)),
                _ => (x, gy),
            };
            m.insert(a.key.clone(), (x, gy));
            (x, gy)
        };
        if shadow {
            let sit = matches!(pose.feet, Feet::Sit | Feet::Dangle);
            S::contact_shadow(cv, l, x, gy, if sit { 8 } else { 9 }, if gy >= c.layer.geo.gy as f32 - 3.0 - a.lift { 1.0 } else { 0.0 });
        }
        let info = self.sprout_baked(cv, l, x, gy, &run, pose, clip, c.layer.ground_c);
        self.drawn.borrow_mut().insert(a.key.clone(), (x, gy));
        #[cfg(test)]
        self.probe.borrow_mut().push((a.key.clone(), x, gy));
        #[cfg(test)]
        self.wet.borrow_mut().push((a.key.clone(), x, gy, clip, matches!(a.mode, Mode::At { role: Role::Pond, .. })));
        #[cfg(test)]
        self.caps.borrow_mut().push((a.key.clone(), if a.state == St::Stall || pose.capped { pose.cap.clamp(0.0, 1.0) } else { 0.0 }));
        // (a run coming up out of the soil grows its head fire with it; one that just finished
        // lets it die down)
        // (and one sinking away lets it die down as it goes)
        let born_k = ease(cl(((c.t - a.born) / 1.0) as f32))
            * if a.state == St::Done { 1.0 - ease(cl(((c.t - a.since) / 0.6) as f32)) } else { 1.0 }
            * a.gone.map_or(1.0, |g0| 1.0 - ease(cl(((c.t - g0) / 1.2) as f32)));
        for &(kind, tt) in extras {
            match kind {
                Extra::Zz(alpha) => {
                    for i in 0..2 {
                        let ph = ((tt * 3.0 + i as f64 * 6.0) % 12.0) as f32;
                        let k = (std::f32::consts::PI * ph / 12.0).sin();
                        S::zz(cv, l, info.cx + 9.0 + ph * 0.5 + (ph * 0.5).sin(), info.head - 2.0 - ph, k * alpha, i == 1);
                    }
                }
                Extra::Rain(gather, rain) => S::raincloud(cv, l, info.cx - 5.0, info.top - 6.0, tt, gather, rain),
                Extra::Sweat => {
                    let ph = ((tt * 6.0) % 10.0) as f32;
                    S::sweat(cv, l, info.cx + 9.0, info.head + 1.0 + ph.floor(), (std::f32::consts::PI * ph / 10.0).sin());
                }
                Extra::Fire => self.head_fire(cv, c, &a.key, &info, tt, gy, false, born_k),
                Extra::Smoulder => self.head_fire(cv, c, &a.key, &info, tt, gy, true, born_k),
                Extra::Lamp => {
                    let k = cl((l.m.night - 0.35) / 0.3);
                    let mut f = super::scene::Faded { cv: &mut *cv, a: k };
                    S::headlamp(&mut f, l, info.cx + 5.0, info.head + 3.0, 1.0);
                }
                Extra::Clear(u) => {
                    // a re-run: the cloud thins and drifts up, and a little sun peeks out
                    let k = 1.0 - ease(u);
                    S::raincloud(cv, l, info.cx - 5.0, info.top - 6.0 - 4.0 * ease(u), tt, k, 0.0);
                    let sun = (std::f32::consts::PI * u).sin();
                    if sun > 0.0 {
                        let (sx, sy) = (info.cx + 6.0, info.top - 9.0);
                        Paint::disc(cv, sx, sy, 2.5, mix(l.m.key, WHITE, 0.6), sun);
                        for (dx, dy) in [(0.0, -4.0), (4.0, 0.0), (3.0, -3.0), (-3.0, -3.0)] {
                            cv.pa(sx + dx, sy + dy, mix(l.m.key, WHITE, 0.4), 0.8 * sun);
                        }
                    }
                }
            }
        }
        // (no soil rim on a wader: the water cuts it off above its feet)
        if a.state == St::Run && a.stage < 3 && clip.is_none_or(|cy| cy as f32 >= gy) {
            S::soil_rim(cv, l, x, gy, 9);
        }
        info
    }

    /// A sprout from the bake cache: its look depends only on the run, its stage, state and
    /// strain, the pose, the light (quantized) and the ground under it, so each pose is painted
    /// once and blitted after (the concept's pre-baked sprites).
    #[allow(clippy::too_many_arguments)]
    fn sprout_baked(&self, cv: &mut Canvas, l: &Light, x: f32, gy: f32, run: &Run, pose: &Pose, clip: Option<i32>, ground: Rgb) -> S::Info {
        use std::hash::{Hash, Hasher};
        let (xr, gyr) = (x.round(), gy.round());
        // the key light's direction, in 8-px buckets relative to the sprout
        let (bx, by) = (((l.sx - xr) / 8.0).round(), ((l.sy - gyr) / 8.0).round());
        let mut h = FxH::default();
        (run.id, run.stage, run.state as u8, run.heat).hash(&mut h);
        let q = |v: f32| (v * 64.0).round() as i32;
        let arms = pose.arms.map(|a| (q(a.0), q(a.1)));
        let look = pose.look.map(|a| (q(a.0), q(a.1)));
        (q(pose.sq), arms, look, pose.blink, pose.feet as u8, pose.step, pose.face.map(|f| f as u8), q(pose.dir), q(pose.lean), q(pose.bend)).hash(&mut h);
        (
            pose.emerge.map(q),
            q(pose.flower_t),
            q(pose.cap),
            q(pose.cap_lag),
            pose.capped,
            q(pose.fire),
            to8(ground),
            bx as i32,
            by as i32,
            self.rig_epoch.get(),
        )
            .hash(&mut h);
        let key = h.finish();
        let hit = self.bake.borrow().get(&key).cloned();
        let b = match hit {
            Some(b) => b,
            None => {
                let mut l0 = *l;
                (l0.sx, l0.sy) = (bx * 8.0, by * 8.0);
                let (sp, info, own) = S::sprout_spr(&l0, 0.0, 0.0, run, pose, Some(ground));
                let mut px: Vec<(i32, i32, Rgb)> = sp.px.iter().map(|(&(x, y), &c)| (x, y, c)).collect();
                px.extend(sp.top.iter().map(|(&(x, y), &c)| (x, y, c)));
                let b = std::rc::Rc::new(Baked { px, info, own });
                let mut m = self.bake.borrow_mut();
                if m.len() > 600 {
                    m.clear();
                }
                m.insert(key, b.clone());
                b
            }
        };
        let (dx, dy) = (xr as i32, gyr as i32);
        let clip = clip.or(b.own.map(|c| c + dy));
        for &(px_, py_, c) in &b.px {
            let (x, y) = (px_ + dx, py_ + dy);
            if clip.is_some_and(|cy| y > cy) {
                continue;
            }
            cv.pi(x, y, c);
        }
        let i = b.info;
        S::Info {
            cx: i.cx + xr,
            cy: i.cy + gyr,
            top: i.top + gyr,
            head: i.head + gyr,
            stem_top: (i.stem_top.0 + xr, i.stem_top.1 + gyr),
            bottom: i.bottom + gyr,
            ..i
        }
    }

    fn draw_home(&self, cv: &mut Canvas, l: &Light, c: &Ctx, a: &Actor, fr: &HdFrame, g: &Garden) {
        let gy = c.layer.geo.gy as f32 - a.lift - 2.0;
        let (mut pose, dy, fx) = slot_pose(a, c, self.ld);
        // a slew limit: a change of pose never lifts or drops it more than a pixel a frame
        let dy = {
            let mut m = self.dy_last.borrow_mut();
            let last = m.get(&a.key).copied().unwrap_or(dy);
            let r = 0.9 * (PACE_FPS * c.dt).max(1.0);
            let v = dy.clamp(last - r, last + r);
            m.insert(a.key.clone(), v);
            v
        };
        // the run that just finished waves at the Seedwyrm (eyes on it while it flies)
        if let Mode::At { role: Role::Wave, since } = a.mode {
            let w = flip(c.t + S::look_of(&a.key).phase, 0.3);
            pose.face = Some(Face::Wow);
            pose.arms = Some((150.0, if w { -70.0 } else { -35.0 }));
            if let Some((wx, _)) = self.wyrm_at(c, fr) {
                pose.look = Some((if wx < a.x { -1.0 } else { 1.0 }, -1.0));
            } else if c.t - since > 6.0 && fr.flight.is_none() {
                // its seed has landed: a small cheer, then bloomed and content
                let k = c.t - since;
                if k < 8.0 {
                    pose.face = Some(Face::Joy);
                    pose.arms = Some(if flip(c.t, 0.4) { (-140.0, -40.0) } else { (-120.0, -60.0) });
                } else {
                    pose.face = None;
                    pose.arms = Some((140.0, 40.0));
                }
            }
            let _ = g;
        }
        // the face switch at a new strain level is covered by a blink
        if a.state == St::Run && (c.t - self.ld.1) < 0.2 {
            pose.blink = true;
        }
        let ex = (a.x).round();
        // a crashed run's puddle: it forms under its raincloud, and dries when it runs again
        let pk = match (a.state, a.prev) {
            (St::Dead, _) => ease(((c.t - a.since - 1.6) / 4.0) as f32),
            (_, St::Dead) => 1.0 - ease(((c.t - a.since) / 2.0) as f32),
            _ => 0.0,
        };
        // gliding to a new slot after a re-layout, it goes through the pond if the pond is in
        // the way (in the water, never on it)
        let wet = wade(c, a, ex, gy);
        let (sink, wl) = wet.map(|w| (w.0, w.1)).unwrap_or((0.0, 0.0));
        if pk > 0.0 && wet.is_none() {
            S::puddle(cv, l, ex, gy, pk);
        }
        let clip = wet.map(|_| (wl - 1.0) as i32);
        let info = self.sprout(cv, l, c, a, ex, gy + dy + sink, &pose, &fx, clip, sink < 1.0);
        if let Some((_, wl, deep)) = wet {
            ripples(cv, ex, wl, info.rx, deep);
        }
    }

    fn draw_walker(&self, cv: &mut Canvas, l: &Light, c: &Ctx, a: &Actor) {
        if let Mode::Walk { from, t0, dest, hot: true, .. } = a.mode
            && !dest.is_nan()
            && let (_, _, Some(j)) = walk_path(c, &a.key, from, dest, c.t - t0, true, t0)
        {
            self.draw_jumper(cv, l, c, a, &j);
            return;
        }
        let mut gy = c.layer.geo.surf_at(a.x) - 2.0;
        if let Mode::Walk { t0, y0, .. } = a.mode {
            // getting up first (from sitting, from the water)
            gy += y0 * (1.0 - ease(((c.t - t0) / 0.6) as f32));
        }
        // across the pond it wades in and swims, chest-deep, cut off at the waterline
        let wet = wade(c, a, a.x, c.layer.geo.surf_at(a.x) - 2.0);
        let (sink, wl, deep) = wet.unwrap_or((0.0, 0.0, 0.0));
        let step = flip(c.t, 0.25);
        let mut pose = Pose { face: Some(Face::Happy), feet: Feet::Step, step: step as u8, arms: Some((140.0, 40.0)), dir: a.dir as f32, ..Default::default() };
        if deep > 0.6 {
            // a doggy paddle: the arms come up out of the water in turn (held, real time)
            let side = flip(c.t + S::look_of(&a.key).phase, 0.3);
            pose.arms = Some(if side { (-150.0, 60.0) } else { (150.0, -60.0) });
        }
        // the step bob on land; in the water a slower bob (the 1-px rule holds either way)
        let bob = if deep > 0.6 {
            if flip(c.t, 0.4) { 1.0 } else { 0.0 }
        } else if step && sink < 1.0 {
            -1.0
        } else {
            0.0
        };
        let clip = wet.map(|_| (wl - 1.0) as i32);
        let (x, y) = (a.x.round(), (gy + sink + bob).round());
        // (on fire a running run keeps its head fire as it walks to a new slot)
        let fx = burning_fx(a, c, &mut pose);
        let info = self.sprout(cv, l, c, a, x, y, &pose, &fx, clip, sink < 1.0);
        if wet.is_some() {
            ripples(cv, x, wl, info.rx, deep);
        }
    }

    /// A sprout leaping the lava lake (`jump_at`), with its smoking bottom.
    fn draw_jumper(&self, cv: &mut Canvas, l: &Light, c: &Ctx, a: &Actor, j: &JumpAt) {
        let ry = 8.6 * S::look_of(&a.key).size;
        if j.rot != 0 {
            // tumbling (a quarter turn about its tucked middle, ry - 1 over its feet); it counts
            // as being where its feet are
            let run = Run { id: &a.key, stage: a.stage.min(4), state: st_of(a.state), heat: c.heat };
            let (sp, info, _) = S::sprout_spr(l, 0.0, 0.0, &run, &j.pose, Some(c.layer.ground_c));
            let (cx, cy) = (info.cx.round() as i32, info.cy.round() as i32);
            let (ox, oy) = (j.x.round() as i32, (j.feet - ry + 1.0).round() as i32);
            for (&(px, py), &col) in sp.px.iter().chain(sp.top.iter()) {
                let (dx, dy) = (px - cx, py - cy);
                let (rx, rz) = if j.rot.rem_euclid(4) == 1 { (-dy, dx) } else { (dy, -dx) };
                cv.pi(ox + rx, oy + rz, col);
            }
            let feet = (j.x.round(), j.feet.round());
            self.last_at.borrow_mut().insert(a.key.clone(), feet);
            self.drawn.borrow_mut().insert(a.key.clone(), feet);
            #[cfg(test)]
            {
                self.probe.borrow_mut().push((a.key.clone(), feet.0, feet.1));
                self.probe.borrow_mut().push((format!("turn:{}", a.key), j.x.round(), (j.feet - ry + 1.0).round()));
                self.wet.borrow_mut().push((a.key.clone(), feet.0, feet.1, None, true));
            }
        } else {
            self.sprout(cv, l, c, a, j.x.round(), j.feet.round(), &j.pose, &[], None, !j.air);
        }
        #[cfg(test)]
        self.probe_lava(l, c, a, j, ry);
        // its bottom: a sooty patch with an ember, a "pff!" ring of little clouds, a trail of wisps
        let d = j.pose.dir;
        let (bx, by) = if j.rot != 0 { (j.x, j.feet) } else { (j.x - d * 5.0, j.feet - 3.0) };
        let cloud = |cv: &mut Canvas, x: f32, y: f32, r: i32, al: f32| {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx * dx + dy * dy <= r * r + r / 2 {
                        let col = if dy < 0 {
                            hx(0xdcd4d8)
                        } else if dy == 0 {
                            hx(0xb0a6ac)
                        } else {
                            hx(0x7e7278)
                        };
                        cv.pa(x + dx as f32, y + dy as f32, col, al);
                    }
                }
            }
        };
        if j.singe > 0.0 {
            for (dx, dy, col) in [
                (0.0, 0.0, hx(0x24160f)),
                (-1.0, 0.0, hx(0x24160f)),
                (1.0, 0.0, hx(0x3a2418)),
                (0.0, -1.0, hx(0x3a2418)),
                (-1.0, -1.0, hx(0x3a2418)),
                (0.0, 1.0, hx(0x3a2418)),
            ] {
                cv.pa(bx + dx * d, by + dy, col, 0.9 * j.singe);
            }
            cv.pa(bx, by, hx(0xff8a2a), 0.9 * j.singe * j.smoke);
        }
        if j.puff > 0.0 && j.puff < 1.0 {
            let r = 2.0 + 5.0 * j.puff;
            for (dx, dy) in [(-1.0, 0.2), (1.0, 0.2), (0.0, -1.0), (-0.75, -0.65), (0.75, -0.65)] {
                cloud(cv, bx + dx * r, by + dy * r, if j.puff < 0.5 { 1 } else { 2 }, 0.95 * (1.0 - j.puff * 0.7));
            }
        }
        if j.smoke > 0.0 && !c.calm {
            for i in 0..3 {
                let k = (((c.t / 0.9 + i as f64 / 3.0) % 1.0) + 1.0) as f32 % 1.0;
                cloud(cv, bx - d * (2.0 + k * 5.0) + (k * 7.0 + i as f32).sin(), by - 1.0 - k * 10.0, if k < 0.35 { 1 } else { 2 }, 0.85 * (1.0 - k) * j.smoke);
            }
        }
    }

    /// tests: how far the jumper's lowest pixel over the lake is above its surface
    #[cfg(test)]
    fn probe_lava(&self, l: &Light, c: &Ctx, a: &Actor, j: &JumpAt, ry: f32) {
        let Some((x0, x1)) = c.layer.geo.spots.pond else { return };
        let surf = c.layer.geo.surf_at((x0 + x1) as f32 / 2.0) as i32 + 1;
        let run = Run { id: &a.key, stage: a.stage.min(4), state: st_of(a.state), heat: c.heat };
        let (sp, _, _) = S::sprout_spr(l, 0.0, 0.0, &run, &j.pose, Some(c.layer.ground_c));
        let (mx, my) = if j.rot != 0 { (j.x.round() as i32, (j.feet - ry + 1.0).round() as i32) } else { (j.x.round() as i32, j.feet.round() as i32) };
        let (pcx, pcy) = if j.rot != 0 {
            let (_, info, _) = S::sprout_spr(l, 0.0, 0.0, &run, &j.pose, Some(c.layer.ground_c));
            (info.cx.round() as i32, info.cy.round() as i32)
        } else {
            (0, 0)
        };
        let mut low: Option<i32> = None;
        for &(px, py) in sp.px.keys().chain(sp.top.keys()) {
            let (dx, dy) = (px - pcx, py - pcy);
            let (rx, rz) = match j.rot.rem_euclid(4) {
                0 => (dx, dy),
                1 => (-dy, dx),
                2 => (-dx, -dy),
                _ => (dy, -dx),
            };
            let (x, y) = (mx + rx, my + rz);
            if x >= x0 && x < x1 {
                let gap = surf - 1 - y;
                low = Some(low.map_or(gap, |g: i32| g.min(gap)));
            }
        }
        self.lava_probe.borrow_mut().push((a.key.clone(), j.air, low));
    }

    fn draw_sitter(&self, cv: &mut Canvas, l: &Light, c: &Ctx, a: &Actor, i: u8, since: f64) {
        // on the island's edge, feet dangling, looking up; one points at a star
        let gy = c.layer.geo.surf_at(a.x) + 1.0;
        let mut pose = Pose {
            feet: Feet::Dangle,
            face: Some(if i.is_multiple_of(2) { Face::Wow } else { Face::Happy }),
            arms: Some((150.0, 30.0)),
            look: Some((0.0, -1.0)),
            ..Default::default()
        };
        if i == 2 {
            pose.arms = Some((150.0, -80.0));
        }
        // settling down: a short hop onto the edge
        let k = ((c.t - since) / 0.9).clamp(0.0, 1.0) as f32;
        let dy = -2.0 * (std::f32::consts::PI * k).sin() - 3.0 * (1.0 - ease(k));
        self.sprout(cv, l, c, a, a.x.round(), (gy + dy).round(), &pose, &[], None, false);
    }

    /// A head fire (its light is baked into the sprite: `Pose::fire`): one flame with three
    /// tongues growing out of the stem top, held 0.25 s a pose, grown in with the level, a soft
    /// glow round it, smoke off its tip and tears; or a napper's smouldering pompom.
    #[allow(clippy::too_many_arguments)]
    fn head_fire(&self, cv: &mut Canvas, c: &Ctx, key: &str, info: &S::Info, tt: f64, gy: f32, nap: bool, grow: f32) {
        let k = c.burn * grow;
        if k <= 0.02 {
            return;
        }
        let seed = hf(key, 5) * 10.0;
        let pi = super::fire::pose_of(tt, seed, c.calm);
        let rx = info.rx;
        let peek = !nap && info.stem_top.1 > info.head - 4.0;
        let (base, h, r) = if nap {
            (((info.cx - 11.0).round(), (info.cy - info.ry + 1.0).round()), rx * 0.95 * k, 2.2)
        } else {
            let hm = if peek { 1.05 } else { 1.5 };
            ((info.stem_top.0.round(), info.stem_top.1.round() + 1.0), rx * hm * k, rx * if peek { 0.3 } else { 0.36 })
        };
        let wk = k * super::fire::FLICK[pi];
        if !nap {
            let (gx, gy0) = (base.0, base.1 - h * 0.35);
            let gr = h * 0.7 + 3.0;
            for yy in (gy0 - gr) as i32..=(gy0 + gr) as i32 {
                for xx in (gx - gr) as i32..=(gx + gr) as i32 {
                    let dd = (xx as f32 - gx).hypot(yy as f32 - gy0) / gr;
                    if dd < 1.0 && (yy as f32) < gy {
                        cv.add(xx as f32, yy as f32, hx(0xff7a2a), 0.2 * (1.0 - dd) * (1.0 - dd) * wk);
                    }
                }
            }
        }
        #[cfg(test)]
        self.fire_h.borrow_mut().push((key.to_string(), h));
        let fkey = (pi, (h * 2.0).round() as i32, (r * 2.0).round() as i32, nap, peek);
        let fs = self.flames.borrow_mut().entry(fkey).or_insert_with(|| std::rc::Rc::new(super::fire::flame_spr(pi, h, r, nap, peek))).clone();
        // (never under the soil: a run still coming up keeps its fire above ground)
        fs.blit_at(cv, base.0 as i32, base.1 as i32, Some(gy.floor() as i32 - 1), 1.0);
        if !c.calm {
            super::fire::smoke(cv, tt, base.0, base.1 - h, k, seed, if nap { 1.4 } else { 1.0 });
        }
        if !nap {
            super::fire::tears(cv, tt, info.cx, info.cy, info.ry, k, gy - 1.0, seed, c.calm);
        }
        self.burners.borrow_mut().push((info.cx, gy));
    }

    /// The pond's floater when the pond turns to lava: it hops out to the bank (2.6 s), backs
    /// away from the heat (36 px at 12 px/s, clear of the jumpers' run-up) and fans itself with
    /// a big leaf there (held 0.2 s a pose), sweating, still in its ring; when the lava cools it
    /// walks back and hops in. True when it drew it.
    #[allow(clippy::too_many_arguments)]
    fn floater_on_lava(&self, cv: &mut Canvas, l: &Light, c: &Ctx, a: &Actor, since: f64, bank: f32, py: f32, cx_mid: f32) -> bool {
        const HOP: f64 = 2.6;
        const BACK: f64 = 3.0;
        let (lvl, lt, prev) = self.ld;
        let t = c.t;
        let (hop_x, stand_x) = (bank - 10.0, bank - 46.0);
        let line = |x: f32| c.layer.geo.surf_at(x) - 2.0;
        let water_x = |tt: f64| cx_mid + 5.0 * ((tt * 0.25) as f32).sin();
        // (where it is: x, its feet, in the water how much 0..1, walking, fanning)
        let (x, feet, wet, walking, fanning) = if lvl == 3 {
            // it arrived on a lake that was already lava: no hop, it just backs off
            let out = since <= lt;
            let u = t - lt.max(since);
            let hop = if out { HOP } else { 0.0 };
            if u < hop {
                let k = (u / HOP) as f32;
                let x = water_x(lt) + (hop_x - water_x(lt)) * ease(k);
                let w = ease(cl(1.0 - k * 2.0));
                (x, (py + 1.0) * w + line(x) * (1.0 - w) - 7.0 * (std::f32::consts::PI * k).sin(), w, false, false)
            } else {
                let from = if out { hop_x } else { bank };
                let k = cl(((u - hop) / BACK) as f32);
                let x = from + (stand_x - from) * k;
                (x, line(x), 0.0, k < 1.0, k >= 1.0)
            }
        } else if prev == 3 && t - lt < BACK + HOP && since <= lt {
            // the lava cools: back to the bank, and in it hops
            let u = t - lt;
            if u < BACK {
                let x = stand_x + (hop_x - stand_x) * cl((u / BACK) as f32);
                (x, line(x), 0.0, true, false)
            } else {
                let k = ((u - BACK) / HOP) as f32;
                let to = water_x(lt + BACK + HOP);
                let x = hop_x + (to - hop_x) * ease(k);
                let w = ease(cl(k * 2.0 - 1.0));
                (x, (py + 1.0) * w + line(x) * (1.0 - w) - 7.0 * (std::f32::consts::PI * k).sin(), w, false, false)
            }
        } else {
            return false;
        };
        let walking_back = lvl != 3;
        let mut pose = Pose { face: Some(Face::Sweaty), dir: if fanning || walking_back { 1.0 } else { -1.0 }, ..Default::default() };
        if wet > 0.0 || !walking && !fanning {
            pose.feet = Feet::Tuck;
            pose.arms = Some((-145.0, -35.0));
        } else if walking {
            pose.feet = Feet::Step;
            pose.step = flip(t, 0.2) as u8;
        } else {
            // fanning itself: the arm on the fan's side flaps (held 0.2 s)
            pose.arms = Some((if !c.calm && flip(t, 0.2) { -125.0 } else { -165.0 }, 40.0));
        }
        let clip = (wet > 0.5).then_some((py + 1.0) as i32);
        let info = self.sprout(cv, l, c, a, x.round(), feet.round(), &pose, &[], clip, wet < 0.5);
        S::swim_ring_spr(l, x.round(), (info.bottom - 3.0).min(py).round()).blit(cv, None, 1.0);
        if fanning {
            leaf_fan(cv, l, &info, -1.0, !c.calm && flip(t, 0.2));
            if !c.calm {
                let ph = ((t * 6.0) % 10.0) as f32;
                S::sweat(cv, l, info.cx + 9.0, info.head + 1.0 + ph.floor(), (std::f32::consts::PI * ph / 10.0).sin());
            }
        }
        true
    }

    /// tests: is the pond lava this frame?
    #[cfg(test)]
    pub fn lava_now(&self) -> bool {
        self.ld.0 >= 3
    }

    fn draw_pond(&self, cv: &mut Canvas, l: &Light, c: &Ctx) {
        let Some(k) = self.pond.members.first() else { return };
        let Some(a) = self.actors.get(k).filter(|a| a.gone.is_none()) else { return };
        let Mode::At { role: Role::Pond, since } = a.mode else { return };
        let Some((x0, x1)) = c.layer.geo.spots.pond else { return };
        let py = c.layer.geo.surf_at((x0 + x1) as f32 / 2.0) + 1.0;
        let t = c.t;
        let cx_mid = (x0 + x1) as f32 / 2.0;
        // in: a hop from the bank into the middle; out: drift back and hop onto the bank
        let bank = x0 as f32 - 2.0;
        let stop = self.pond.stop;
        let u_in = ((t - since) / pond_in()).clamp(0.0, 1.0) as f32;
        let u_out = stop.map(|s| ((t - s) / pond_out()).clamp(0.0, 1.0) as f32).unwrap_or(0.0);
        // it drifts on the water (stilled in calm, easing back after)
        let st = self.pond.start.unwrap_or(since);
        let amp = match self.pond.calm {
            Some(ct) => 1.0 - ease(((t - ct) / 1.5) as f32),
            None => ease(((t - st) / 1.5) as f32).max(if st <= since + 1e-6 { 1.0 } else { 0.0 }),
        };
        let drift = amp * 5.0 * ((t * 0.25) as f32).sin();
        let float_x = cx_mid + drift;
        if self.floater_on_lava(cv, l, c, a, since, bank, py, cx_mid) {
            return;
        }
        let ring_k = ease(u_in * 2.0 - 0.6).min(1.0 - ease(u_out * 2.0 - 0.6)).max(0.0);
        let into = ease(u_in) * (1.0 - ease(u_out));
        let x = bank + (float_x - bank) * into;
        let hop = -6.0 * (std::f32::consts::PI * u_in).sin() * (u_in < 1.0) as i32 as f32
            - 6.0 * (std::f32::consts::PI * u_out).sin() * (u_out > 0.0 && u_out < 1.0) as i32 as f32;
        let bob = if c.calm || !flip(t, 0.7) { 0.0 } else { 1.0 };
        let water = ease(((u_in - 0.5) * 2.0).clamp(0.0, 1.0)) * (1.0 - ease(((u_out) * 2.0).clamp(0.0, 1.0)));
        // (from the bank where it stood, down into the water)
        let y = py + 1.0 + bob * water + hop - (1.0 - water) * 4.0;
        let pose = Pose {
            feet: Feet::Tuck,
            face: Some(if c.night { Face::Sleep } else { Face::Happy }),
            arms: Some(if c.night { (150.0, 30.0) } else { (-145.0, -35.0) }),
            dir: if drift_dir(t) { 1.0 } else { -1.0 },
            ..Default::default()
        };
        let clip = if water > 0.5 { Some((py + 1.0 + bob) as i32) } else { None };
        self.sprout(cv, l, c, a, x.round(), y.round(), &pose, &[], clip, false);
        if ring_k > 0.0 {
            let mut ring = S::swim_ring_spr(l, x.round(), (py + bob * water).round());
            let _ = &mut ring;
            ring.blit(cv, None, ring_k);
            #[cfg(test)]
            self.probe.borrow_mut().push((format!("ring:{k}"), x.round(), (py + bob * water).round()));
        }
        // ripples: rings on the surface line that widen and fade, in colour only
        if water > 0.9 && !c.calm {
            for i in 0..2 {
                let ph = (((t + i as f64 * 2.0) % 4.0) / 4.0) as f32;
                let rr = 15.0 + ph * 10.0;
                for sd in [-1.0, 1.0] {
                    let xx = x + sd * rr;
                    if (x0 + 1) as f32 <= xx && xx <= (x1 - 1) as f32 {
                        // each ring fades in as it opens and out as it widens
                        let k = (std::f32::consts::PI * ph).sin();
                        let p = Paint::get(cv, xx, py);
                        cv.p(xx, py, mix(p, WHITE, 0.7 * k));
                        let p = Paint::get(cv, xx + sd, py);
                        cv.p(xx + sd, py, mix(p, WHITE, 0.4 * k));
                    }
                }
            }
        }
    }

    fn draw_leap(&self, cv: &mut Canvas, l: &Light, c: &Ctx) {
        if self.leap.members.len() < 2 {
            return;
        }
        let (Some(a), Some(b)) =
            (self.actors.get(&self.leap.members[0]).filter(|a| a.gone.is_none()), self.actors.get(&self.leap.members[1]).filter(|a| a.gone.is_none()))
        else {
            return;
        };
        let (Mode::At { role: Role::Leap(_), .. }, Mode::At { role: Role::Leap(_), .. }) = (&a.mode, &b.mode) else {
            // waiting for the partner: stand happily at the spot
            for x in [a, b] {
                if let Mode::At { role: Role::Leap(_), .. } = x.mode {
                    self.stand(cv, l, c, x);
                }
            }
            return;
        };
        let Some(x0) = c.layer.geo.spots.leap else { return };
        let start = self.leap.start.unwrap_or(c.t);
        let out = leapfrog(c.t - start, c.t, x0, self.leap.halt().map(|s| s - start));
        for (who, x, dy, pose) in out {
            let actor = if who == 0 { a } else { b };
            let gy = c.layer.geo.surf_at(x) - 2.0;
            self.sprout(cv, l, c, actor, x.round(), (gy + dy).round(), &pose, &[], None, dy > -0.5);
        }
    }

    fn draw_tower(&self, cv: &mut Canvas, l: &Light, c: &Ctx) {
        let n = self.tower.members.len();
        if n < 2 {
            return;
        }
        let acts: Vec<&Actor> = self.tower.members.iter().filter_map(|k| self.actors.get(k)).filter(|a| a.gone.is_none()).collect();
        let all = acts.len() == n && acts.iter().enumerate().all(|(i, a)| matches!(a.mode, Mode::At { role: Role::Tower(j), .. } if j as usize == i));
        if !all || self.tower.start.is_none() {
            for a in acts {
                if let Mode::At { role: Role::Tower(_), .. } = a.mode {
                    self.stand(cv, l, c, a);
                }
            }
            return;
        }
        let start = self.tower.start.unwrap_or(c.t);
        if self.bank {
            let Some(x) = c.layer.geo.spots.dive else { return };
            let (out, away) = dive_tower(c.t - start, c.t, x, n, self.tower.halt().map(|s| s - start), c.lava);
            for (i, px, dy, pose) in out {
                let gy = c.layer.geo.surf_at(px) - 2.0;
                self.sprout(cv, l, c, acts[i], px.round(), (gy + dy).round(), &pose, &[], None, dy > -0.5);
            }
            if let (Some(sl), Some(a)) = (away, acts.get(2)) {
                self.draw_diver(cv, l, c, a, x, sl);
            }
            return;
        }
        let Some(x) = c.layer.geo.spots.tower else { return };
        let out = tower(c.t - start, c.t, x, n, self.tower.halt().map(|s| s - start));
        for (i, px, dy, pose) in out {
            let gy = c.layer.geo.surf_at(x) - 2.0;
            self.sprout(cv, l, c, acts[i], px.round(), (gy + dy).round(), &pose, &[], None, dy > -0.5);
        }
    }

    /// The diver, `sl` s after it leaves the top of the dive tower at `bx`: a slow-motion arc with
    /// held quarter turns (a tucked forward roll), head first into the pond with a splash; under
    /// a moment (bubbles), up it comes, swims back chest-deep, climbs out on the bank and walks
    /// round to its place left of the tower. Never more than a pixel a frame at 16 fps; nothing
    /// of it is ever drawn below the waterline, and it never stands on the water.
    fn draw_diver(&self, cv: &mut Canvas, l: &Light, c: &Ctx, a: &Actor, bx: f32, sl: f64) {
        let geo = &c.layer.geo;
        let Some((p0, p1)) = geo.spots.pond else { return };
        let (x0, x1) = (p0 as f32, p1 as f32);
        let wl = geo.surf_at((x0 + x1) / 2.0) + 1.0;
        let line = |x: f32| geo.surf_at(x) - 2.0;
        let ry = 8.6 * S::look_of(&a.key).size;
        let d = dive_plan(bx, x0, wl, line(bx), line(x0 + DIVE_IN), ry);
        let sl = sl as f32;
        let (ex, t) = (x0 + DIVE_IN, c.t);
        let hide = Some(i32::MIN / 2);
        if sl < d.fly {
            // the arc: stretched, a tucked forward roll (held quarter turns), head first in
            let u = sl / d.fly;
            let (mx, my) = d.at(u);
            let (rot, pose) = if u < 0.18 {
                (0, Pose { face: Some(Face::Joy), sq: -0.3, arms: Some((-105.0, -75.0)), ..Default::default() })
            } else if u < 0.62 {
                let k = ((u - 0.18) / 0.44 * 3.0).floor() as i32 + 1;
                (k.min(2), Pose { face: Some(Face::Joy), sq: 0.35, feet: Feet::Tuck, arms: Some((60.0, 120.0)), ..Default::default() })
            } else {
                (2, Pose { face: Some(Face::Wow), sq: -0.35, arms: Some((-100.0, -80.0)), ..Default::default() })
            };
            self.sprout_turned(cv, l, c, a, mx, my, &pose, rot, Some(wl as i32 - 1));
        } else if sl < d.fly + d.plunge {
            // in it goes, head first, at the same pace (cut off at the waterline)
            let k = (sl - d.fly) / d.plunge;
            let my = wl + 1.0 + (d.deep - wl - 1.0) * k;
            let pose = Pose { face: Some(Face::Wow), sq: -0.35, arms: Some((-100.0, -80.0)), ..Default::default() };
            self.sprout_turned(cv, l, c, a, ex, my, &pose, 2, Some(wl as i32 - 1));
        } else if sl < d.fly + d.plunge + d.under {
            // under: out of sight, it turns round and comes up under where it went in
            let k = (sl - d.fly - d.plunge) / d.under;
            let feet = d.deep + ry + 2.0 + (d.rise_from - d.deep - ry - 2.0) * k;
            self.sprout(cv, l, c, a, ex, feet.round(), &Pose { face: Some(Face::Wow), ..Default::default() }, &[], hide, false);
        } else if sl < d.fly + d.plunge + d.under + d.rise {
            // up it comes (a wow), until it's chest-deep
            let k = (sl - d.fly - d.plunge - d.under) / d.rise;
            let feet = d.rise_from + (d.chest_feet - d.rise_from) * k;
            self.sprout(cv, l, c, a, ex, feet.round(), &Pose { face: Some(Face::Wow), ..Default::default() }, &[], Some(wl as i32 - 1), false);
        } else {
            // it swims back to the bank, climbs out and walks round to its place
            let s0 = d.fly + d.plunge + d.under + d.rise;
            let bank = x0 - 4.0;
            let (x, walking) = if sl < s0 + d.swim {
                (lerp_e(ex, bank, (sl - s0) / d.swim), false)
            } else {
                (lerp_e(bank, bx - 44.0, ((sl - s0 - d.swim) / d.walk).min(1.0)), true)
            };
            let wet = wade(c, a, x, line(x));
            let (sink, deep) = wet.map(|w| (w.0, w.2)).unwrap_or((0.0, 0.0));
            let home = sl >= s0 + d.swim + d.walk;
            let step = flip(t, 0.25);
            let pose = if home {
                Pose { face: Some(Face::Happy), arms: Some((140.0, 40.0)), ..Default::default() }
            } else {
                Pose { face: Some(Face::Happy), feet: Feet::Step, step: step as u8, dir: -1.0, ..Default::default() }
            };
            let bob = if deep > 0.6 {
                if flip(t, 0.4) { 1.0 } else { 0.0 }
            } else if walking && !home && step && sink < 1.0 {
                -1.0
            } else {
                0.0
            };
            let clip = wet.map(|_| (wl - 1.0) as i32);
            let info = self.sprout(cv, l, c, a, x.round(), (line(x) + sink + bob).round(), &pose, &[], clip, sink < 1.0);
            if wet.is_some() {
                ripples(cv, x.round(), wl, info.rx, deep);
            }
        }
        // the splash: a crown of water rises and falls in held steps, drops fly out and fall back,
        // rings widen on the surface; under, a few bubbles rise
        splash(cv, l, ex, wl, x0, x1, sl - d.fly, c.calm);
        let under = sl - d.fly - d.plunge;
        if (0.0..d.under).contains(&under) {
            let k = (under / 0.3) as i32;
            for j in 0..3 {
                let by = wl + 6.0 - ((k - j * 2) as f32).max(-9.0);
                if by < wl + 6.0 && by > wl {
                    let bxx = ex + [0.0, 2.0, -1.0][j as usize];
                    cv.p(bxx, by.round(), mix(Paint::get(cv, bxx, by), WHITE, 0.6));
                }
            }
        }
    }

    /// A sprout turned by quarter turns (`rot`, clockwise) about its middle at (`mx`, `my`), cut
    /// off below `clip`: the diver in the air. It counts as drawn where its feet would be upright.
    #[allow(clippy::too_many_arguments)]
    fn sprout_turned(&self, cv: &mut Canvas, l: &Light, c: &Ctx, a: &Actor, mx: f32, my: f32, pose: &Pose, rot: i32, clip: Option<i32>) {
        let run = Run { id: &a.key, stage: a.stage.min(4), state: st_of(a.state), heat: c.heat };
        let (sp, info, _) = S::sprout_spr(l, 0.0, 0.0, &run, pose, Some(c.layer.ground_c));
        let (cx, cy) = (info.cx.round() as i32, info.cy.round() as i32);
        let (ox, oy) = (mx.round() as i32, my.round() as i32);
        for (&(px, py), &col) in sp.px.iter().chain(sp.top.iter()) {
            let (dx, dy) = (px - cx, py - cy);
            let (rx, ry) = match rot.rem_euclid(4) {
                0 => (dx, dy),
                1 => (-dy, dx),
                2 => (-dx, -dy),
                _ => (dy, -dx),
            };
            let (x, y) = (ox + rx, oy + ry);
            if clip.is_some_and(|c| y > c) || !cv.ok(x, y) {
                continue;
            }
            cv.pi(x, y, col);
        }
        // where it counts as being: its feet, were it upright and standing (whatever its pose)
        let feet = (mx.round(), (my + 8.6 * S::look_of(&a.key).size + 2.0).round());
        self.last_at.borrow_mut().insert(a.key.clone(), feet);
        self.drawn.borrow_mut().insert(a.key.clone(), feet);
        #[cfg(test)]
        {
            self.probe.borrow_mut().push((a.key.clone(), feet.0, feet.1));
            // (turned, it reaches out every way from its middle)
            self.probe.borrow_mut().push((format!("turn:{}", a.key), mx.round(), my.round()));
            // (turned, it has no feet to stand on anything: the water check skips it; it's cut at
            // the waterline)
            self.wet.borrow_mut().push((a.key.clone(), feet.0, feet.1, clip, true));
        }
    }

    fn draw_swing(&self, cv: &mut Canvas, l: &Light, c: &Ctx) {
        let Some(sg) = c.layer.swing else { return };
        let rider = self.swing.members.first().and_then(|k| self.actors.get(k)).filter(|a| a.gone.is_none());
        let at = rider.and_then(|a| match a.mode {
            Mode::At { role: Role::Swing, since } => Some((a, since)),
            _ => None,
        });
        let Some((a, since)) = at else {
            // nobody on it: it hangs still
            self.swing_ropes(cv, l, &sg, 0.0, true);
            return;
        };
        let (ax, ay, ln) = sg.pivot();
        let ground = c.layer.geo.surf_at(ax);
        let t = c.t;
        // the swing's amplitude eases in and out; it rocks at night and rests level in calm
        // it rocks gently at night (the amplitude eases between day and night)
        let amp_full = self.swing_amp.get();
        let on = 1.4;
        let start = self.swing.start.unwrap_or(since).max(since);
        let k_in = ease(((t - start - on) / 2.0) as f32);
        let k_out = self.swing.halt().map(|s| 1.0 - ease(((t - s) / (swing_out() - on)) as f32)).unwrap_or(1.0);
        let amp = amp_full * k_in * k_out;
        let th = (amp / ln.max(1.0)) * ((2.0 * std::f64::consts::PI * t / 4.4).sin() as f32);
        let (sx, sy) = (ax + ln * th.sin(), ay + ln * th.cos());
        let vel = (2.0 * std::f64::consts::PI * t / 4.4).cos();
        self.swing_ropes(cv, l, &sg, th, true);
        // getting on: a hop up from the ground onto the seat; off again when it's time to go
        let u_on = ((t - since) / on).clamp(0.0, 1.0) as f32;
        let u_off = self.swing.stop.map(|s| ((t - s - (swing_out() - on)) / on).clamp(0.0, 1.0) as f32).unwrap_or(0.0);
        let up = ease(u_on) * (1.0 - ease(u_off));
        let hop =
            -5.0 * ((std::f32::consts::PI * u_on).sin() * (u_on < 1.0) as i32 as f32 + (std::f32::consts::PI * u_off).sin() * (u_off > 0.0) as i32 as f32);
        let ry = (ground - 2.0) + (sy - 1.0 - (ground - 2.0)) * up + hop;
        let rx = ax + (sx - ax) * up;
        let pose = if up > 0.5 {
            Pose {
                feet: Feet::Sit,
                dir: if vel > 0.0 { 1.0 } else { -1.0 },
                face: Some(if c.night { Face::Happy } else { Face::Joy }),
                arms: Some((-110.0, -70.0)),
                ..Default::default()
            }
        } else {
            Pose { face: Some(Face::Happy), arms: Some((140.0, 40.0)), ..Default::default() }
        };
        self.sprout(cv, l, c, a, rx.round(), ry.round(), &pose, &[], None, up < 0.5);
        if up > 0.5 {
            self.swing_ropes(cv, l, &sg, th, false); // the seat in front of the rider
        }
    }

    /// The swing on the pine's bough at angle `th`: ropes wrapped three times round the bough
    /// with knot nubs, parallel down to a plank with knotted ends (`whole`: else just the plank).
    fn swing_ropes(&self, cv: &mut Canvas, l: &Light, sg: &crate::ui::pine::SwingGeo, th: f32, whole: bool) {
        let rope = crate::ui::pine::ROPE.map(|c| l.tone(c, 0.85, Some(0.45)));
        let plank = crate::ui::pine::PLANK.map(|c| l.tone(c, 0.8, Some(0.5)));
        if whole {
            crate::ui::pine::swing(cv, sg, 2, th, rope, plank, true);
        } else {
            crate::ui::pine::plank(cv, sg, 2, th, plank);
        }
    }

    /// A player waiting at its spot for its partners: bloomed, content, now and then a glance.
    fn stand(&self, cv: &mut Canvas, l: &Light, c: &Ctx, a: &Actor) {
        let gy = c.layer.geo.surf_at(a.x) - 2.0;
        let g = flip(c.t + S::look_of(&a.key).phase, 1.4);
        let pose = Pose { face: Some(Face::Happy), arms: Some((140.0, 40.0)), look: Some((if g { 1.0 } else { -1.0 }, 0.0)), ..Default::default() };
        self.sprout(cv, l, c, a, a.x.round(), gy.round(), &pose, &[], None, true);
    }

    /// A mailbox at each bed's end, where there's room for it; its flag is up while one of the
    /// bed's runs finished in the last ten minutes, and rises and falls on a spring. When the bed
    /// grows or shrinks it waits for the beds to settle (`SETTLE`), then glides to its new place
    /// behind the sprouts; losing its room, it fades out (and in where it finds room again).
    fn mailboxes(&mut self, cv: &mut Canvas, l: &Light, c: &Ctx, si: &SceneIn) {
        let gy = c.layer.geo.gy as f32;
        let dt = c.dt;
        let beds: Vec<&crate::ui::garden::Bed> = si.beds.iter().filter(|b| b.lift == 0).collect();
        let mut seen = vec![];
        for (i, b) in beds.iter().enumerate() {
            let x1 = (b.x1 + 1) as f32 * K;
            let next = beds.get(i + 1).map(|n| n.x0 as f32 * K).unwrap_or(f32::MAX);
            let target = if next - x1 >= 18.0 { Some(x1 + 6.0) } else { None };
            let up = b.sprouts.iter().any(|s| self.done_since.get(&s.key).is_some_and(|d| c.t - d < 600.0));
            seen.push(b.name.clone());
            let tx0 = target.unwrap_or(x1 + 6.0);
            let e = self.mail.entry(b.name.clone()).or_insert(Mail { up, flag_t: c.t - 10.0, x: tx0, vis: 0.0, want: tx0, want_t: c.t });
            if e.up != up {
                (e.up, e.flag_t) = (up, c.t);
            }
            match target {
                Some(tx) => {
                    if (tx - e.want).abs() > 0.5 {
                        (e.want, e.want_t) = (tx, c.t);
                    }
                    if e.vis <= 0.0 || self.resized {
                        // not on show (or the window changed): it simply appears there
                        e.x = tx;
                    } else if c.t - e.want_t >= SETTLE {
                        let d = e.want - e.x;
                        let v = MAIL_V * (d.abs() / 8.0).clamp(0.2, 1.0);
                        e.x += d.clamp(-v * dt, v * dt);
                    }
                    e.vis = (e.vis + dt / 0.6).min(1.0);
                }
                None => e.vis = (e.vis - dt / 0.6).max(0.0),
            }
        }
        for (name, e) in self.mail.iter_mut() {
            if !seen.contains(name) {
                e.vis = (e.vis - dt / 0.6).max(0.0);
            }
        }
        self.mail.retain(|_, e| e.vis > 0.0);
        let lamp = if l.m.night() { cl((l.m.night - 0.5) * 2.0) } else { 0.0 };
        let mut names: Vec<&String> = self.mail.keys().collect();
        names.sort();
        for name in names {
            let e = &self.mail[name];
            let u = ((c.t - e.flag_t) / 2.0) as f32;
            let spring = if c.calm { 1.0 } else { back_out(u) };
            let flag = (if e.up { spring } else { 1.0 - spring }).clamp(-0.15, 1.15);
            if e.vis > 0.0 {
                S::mailbox(&mut super::scene::Faded { cv: &mut *cv, a: ease(e.vis) }, l, e.x.round(), gy, flag, lamp);
                #[cfg(test)]
                self.probe.borrow_mut().push((format!("mail:{name}"), e.x.round(), gy));
            }
        }
    }

    /// The project's agent sessions as bees (the bees of sessions that wait for you, or fly
    /// their work, are the standard look's, borrowed): a working session hums over its bed (more
    /// hum along the crown's blossoms with pollen in their agent's colour); idle ones play tag
    /// around the crown in pairs, a leftover one perches on its bed's post. At night the flyers
    /// rest. Each bee fades in and out by identity, so a change of count never pops.
    /// `perched`: this pass draws the bees sitting on the bed posts (behind the sprouts, and it
    /// moves the fades on); the other draws the flyers, over everything.
    fn bees(&mut self, cv: &mut Canvas, l: &Light, c: &Ctx, g: &Garden, si: &SceneIn, perched: bool) {
        let layer = c.layer;
        let o = &layer.owner;
        let (x0, y0, x1, y1) = (o.x0 as f32, o.y0 as f32, (o.x0 + o.w) as f32, (o.y0 + o.h) as f32);
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let t = c.t;
        let gy = layer.geo.gy as f32;
        let fly_k = self.bee_vis;
        // who is where this frame: (identity, kind, bed index, slot)
        let mut want: Vec<(String, u8, usize, usize)> = vec![];
        let mut idle_pool: Vec<(usize, usize)> = vec![];
        for (bi, b) in si.beds.iter().enumerate().filter(|(_, b)| b.lift == 0) {
            let busy = g.trails.count_live(&b.name) as u32;
            let n_call = b.calls.len() as u32;
            let fly = b.bees_fly.saturating_sub(busy).min(3);
            let rest = b.bees_rest.saturating_sub(n_call).min(4);
            for j in 0..fly as usize {
                want.push((format!("{}:fly{j}", b.name), 0, bi, j));
            }
            for j in 0..rest as usize {
                idle_pool.push((bi, j));
            }
        }
        // idle ones pair up for tag (one game at a time); the rest perch on their bed's post
        for (k, &(bi, j)) in idle_pool.iter().enumerate() {
            let name = &si.beds[bi].name;
            if k < 2 && idle_pool.len() >= 2 {
                want.push((format!("tag{k}"), 1, bi, j));
            } else {
                want.push((format!("{name}:rest{j}"), 2, bi, j));
            }
        }
        // perched ones fly in and away (below); flying ones fade in and out (they keep their
        // last place)
        if perched {
            self.perches(cv, l, c, si, &want);
        }
        let dt = if perched { c.dt } else { 0.0 };
        for (id, kind, bi, j) in want.iter().filter(|w| w.1 != 2) {
            let e = self.bee_fade.entry(id.clone()).or_insert((0.0, *kind, *bi, *j));
            (e.1, e.2, e.3) = (*kind, *bi, *j);
            e.0 = (e.0 + dt / 0.8).min(1.0);
        }
        for (id, e) in self.bee_fade.iter_mut() {
            if !want.iter().any(|w| &w.0 == id) {
                e.0 -= dt / 0.8;
            }
        }
        if perched {
            self.bee_fade.retain(|_, e| e.0 > 0.0);
        }
        let tint = |bi: usize| -> Option<Rgb> {
            let b = si.beds.get(bi)?;
            g.tree_data.sessions.iter().find(|s| s.2.is_some_and(|x| x >= b.x0 && x <= b.x1)).map(|s| s.0).or(Some(hx(0xF3ECD9)))
        };
        let tag = bee_tag(t, cx - 10.0, cy + 10.0, (x1 - x0) * 0.56, (y1 - y0) * 0.5, 8.5);
        let mut ids: Vec<&String> = self.bee_fade.keys().collect();
        ids.sort();
        for id in ids {
            let (a, kind, bi, j) = self.bee_fade[id];
            if perched || kind == 2 {
                continue;
            }
            let Some(b) = si.beds.get(bi) else { continue };
            let (bx0, bx1) = (b.x0 as f32 * K, (b.x1 + 1) as f32 * K);
            let (x, y, d, pollen, still, vis) = match kind {
                0 => {
                    if j == 0 {
                        // over its own bed
                        let amp = ((bx1 - bx0) / 2.0 - 10.0).clamp(8.0, 70.0);
                        let f = (0.3f64).min(0.9 * PACE_FPS as f64 / amp as f64);
                        let ph = t * f + bi as f64 * 1.7;
                        (
                            (bx0 + bx1) / 2.0 + amp * ph.sin() as f32,
                            gy - 58.0 + 3.0 * ((t * 1.7 + bi as f64) as f32).sin(),
                            if ph.cos() > 0.0 { 1.0 } else { -1.0 },
                            tint(bi),
                            false,
                            fly_k,
                        )
                    } else {
                        // along the crown's blossoms
                        let per = 40.0;
                        let ph = (t + (bi * 3 + j) as f64 * 13.0) * 2.0 * std::f64::consts::PI / per;
                        (
                            cx + ph.sin() as f32 * (x1 - x0) * 0.32,
                            y0 + 18.0 + 4.0 * ((t * 1.3 + j as f64) as f32).sin(),
                            if ph.cos() > 0.0 { 1.0 } else { -1.0 },
                            tint(bi),
                            false,
                            fly_k,
                        )
                    }
                }
                1 => {
                    let k = if id.ends_with('0') { 0 } else { 1 };
                    let (x, y, d) = tag[k];
                    (x, y, d as f32, None, false, fly_k)
                }
                _ => continue,
            };
            // (its path moves when its bed does, as when the beds are laid out anew: it glides
            // there, at most a pixel a frame, instead of jumping)
            let (x, y) = {
                let p = self.bee_pos.entry(id.clone()).or_insert((x, y));
                let (dx, dy) = (x - p.0, y - p.1);
                let far = dx.abs().max(dy.abs());
                let step = PACE_FPS * c.dt;
                let k = if c.calm || far <= step { 1.0 } else { step / far };
                (p.0, p.1) = (p.0 + dx * k, p.1 + dy * k);
                *p
            };
            let alpha = a * vis;
            if alpha <= 0.01 {
                continue;
            }
            bee_a(cv, l, x, y, if still { 0.1 } else { t + j as f64 * 0.1 }, d, pollen, alpha);
            #[cfg(test)]
            self.probe.borrow_mut().push((format!("bee:{id}"), x, y));
            if kind == 0 && j == 0 && c.burn > 0.5 && !c.calm {
                // on fire the working bee ferries water: a drop carried under it, let go over the
                // fires every 3 s (it falls at 15 px/s from where the bee was), a puff of steam
                // where it lands on them
                let amp = ((bx1 - bx0) / 2.0 - 10.0).clamp(8.0, 70.0);
                let f = (0.3f64).min(0.9 * PACE_FPS as f64 / amp as f64);
                let at = |tt: f64| ((bx0 + bx1) / 2.0 + amp * (tt * f + bi as f64 * 1.7).sin() as f32, gy - 58.0 + 3.0 * ((tt * 1.7 + bi as f64) as f32).sin());
                let a2 = alpha * cl((c.burn - 0.5) * 2.0);
                let per = 3.0;
                let u = (((t + hf(id, 3) as f64 * per) / per).rem_euclid(1.0)) as f32;
                if u < 0.4 {
                    S::sweat(cv, l, x, y + 7.0, a2 * sm(0.0, 0.1, u));
                } else {
                    let t_rel = t - (u as f64 - 0.4) * per;
                    let (rx, ry) = at(t_rel);
                    let land = gy - 30.0;
                    let fy = ry + 7.0 + 15.0 * (u - 0.4) * per as f32;
                    #[cfg(test)]
                    self.probe.borrow_mut().push((format!("drop:{id}"), rx, fy.min(land)));
                    if fy < land {
                        // (it fades as it reaches the fires, as the steam comes up)
                        S::sweat(cv, l, rx, fy, a2 * cl((land - fy) / 5.0));
                    }
                    if fy > land - 5.0 {
                        let v = cl((fy - land + 5.0) / 9.0);
                        for (dx, dy) in [(-2.0, 0.0), (0.0, -1.0), (2.0, 0.0), (-1.0, -2.0), (1.0, -3.0)] {
                            cv.pa(rx + dx * (1.0 + v), land + dy - v * 5.0, mix(WHITE, hx(0xb0a8b0), v), 0.8 * cl(v * 4.0) * (1.0 - v) * a2);
                        }
                    }
                }
            }
        }
        if !perched {
            let fade = &self.bee_fade;
            self.bee_pos.retain(|k, _| fade.contains_key(k));
        }
    }

    /// The bees resting on the posts: they fly in to land, sit with their wings still, fly over
    /// to a post that moved (once the beds have settled), and fly up and away when they leave.
    fn perches(&mut self, cv: &mut Canvas, l: &Light, c: &Ctx, si: &SceneIn, want: &[(String, u8, usize, usize)]) {
        let (t, dt) = (c.t, c.dt);
        let gy = c.layer.geo.gy as f32;
        let snap = self.resized || dt <= 0.0;
        for (id, _, bi, j) in want.iter().filter(|w| w.1 == 2) {
            let Some(b) = si.beds.get(*bi) else { continue };
            let (bx0, bx1) = (b.x0 as f32 * K, (b.x1 + 1) as f32 * K);
            let left = j % 2 == 0;
            let post = if left { bx0 + 1.0 } else { bx1 - 2.0 };
            let p = (post + 1.0, gy - 13.0 - 5.0 * (j / 2) as f32);
            let face = if left { 1.0 } else { -1.0 };
            let e = self.perch.entry(id.clone()).or_insert_with(|| {
                // it comes in from up and out to the side, unless it has nowhere to come from
                let from = if snap { p } else { (p.0 - 34.0 * face, p.1 - 44.0) };
                Perch { pos: from, goal: p, want: p, want_t: t - SETTLE, land: p, born: if snap { t - 1.0 } else { t }, left: None, face }
            });
            e.face = face;
            if e.left.take().is_some() {
                // called back while leaving: it turns round and comes back to its post
                (e.land, e.goal) = (e.want, e.want);
            }
            if (p.0 - e.want.0).abs() > 0.5 || (p.1 - e.want.1).abs() > 0.5 {
                (e.want, e.want_t) = (p, t);
            }
            if snap {
                (e.pos, e.goal, e.land) = (p, p, p);
            } else if t - e.want_t >= SETTLE {
                (e.land, e.goal) = (e.want, e.want);
            } else if (e.want.0 - e.land.0).abs() > 0.5 || (e.want.1 - e.land.1).abs() > 0.5 {
                // its post moved and the beds are still changing: it lifts off and hovers over
                // where it was, clear of the heads, until they settle
                e.goal = (e.land.0, e.land.1 - 22.0);
            }
        }
        for (id, e) in self.perch.iter_mut() {
            if e.left.is_none() && !want.iter().any(|w| &w.0 == id) {
                // it leaves: up and away, the way it faces
                e.left = Some(t);
                e.goal = (e.pos.0 + 46.0 * e.face, e.pos.1 - 70.0);
            }
        }
        self.perch.retain(|_, e| e.left.is_none_or(|lt| t - lt < PERCH_AWAY));
        let mut ids: Vec<&String> = self.perch.keys().collect();
        ids.sort();
        let ids: Vec<String> = ids.into_iter().cloned().collect();
        // the bees sitting on their posts take turns at a little action; a bed whose run just
        // finished cheers (s since the newest finish)
        let sitting: Vec<&String> =
            ids.iter().filter(|id| self.perch.get(*id).is_some_and(|e| e.left.is_none() && (e.goal.0 - e.pos.0).hypot(e.goal.1 - e.pos.1) <= 0.5)).collect();
        let sitting: Vec<String> = sitting.into_iter().cloned().collect();
        let joy: HashMap<&str, f64> = si
            .beds
            .iter()
            .filter_map(|b| {
                let j = b.sprouts.iter().filter_map(|sp| self.done_since.get(&sp.key)).map(|d| t - d).filter(|j| *j >= 0.0).fold(f64::MAX, f64::min);
                (j < 10.0).then_some((b.name.as_str(), j))
            })
            .collect();
        for id in ids {
            let e = self.perch.get_mut(&id).expect("listed");
            let (dx, dy) = (e.goal.0 - e.pos.0, e.goal.1 - e.pos.1);
            let dist = dx.hypot(dy);
            let flying = dist > 0.5;
            if flying {
                // eased into its landing; a pixel a frame at most at 16 fps
                let v = PERCH_V * if e.left.is_some() { 1.0 } else { (dist / 10.0).clamp(0.25, 1.0) };
                let k = (v * dt / dist).min(1.0);
                e.pos = (e.pos.0 + dx * k, e.pos.1 + dy * k);
            } else {
                e.pos = e.goal;
            }
            let a_in = cl(((t - e.born) / 0.8) as f32);
            let a_out = e.left.map(|lt| 1.0 - cl(((t - lt - (PERCH_AWAY - 1.0)) / 1.0) as f32)).unwrap_or(1.0);
            let alpha = a_in * a_out;
            let d = if flying && dx.abs() > 0.3 { dx.signum() } else { e.face };
            let (x, y) = (e.pos.0.round(), e.pos.1.round());
            if flying {
                if alpha > 0.01 {
                    bee_a(cv, l, x, y, t, d, None, alpha);
                }
                #[cfg(test)]
                self.probe.borrow_mut().push((format!("bee:{id}"), x, y));
                continue;
            }
            // sitting: alive (see `bee_life`)
            let k = sitting.iter().position(|s| s == &id).unwrap_or(0);
            let (act, act_kind) = crate::ui::bee_life::turn(t, k, sitting.len());
            let bed = id.split(':').next().unwrap_or("");
            let lc =
                crate::ui::bee_life::Ctx { t, phase: crate::ui::bee_life::phase(&id), night: c.night, calm: c.calm, joy: joy.get(bed).copied(), act, act_kind };
            let (look, heart, zee) = crate::ui::bee_life::look(&lc);
            if alpha > 0.01 {
                S::bee_rest(cv, l, x, y, d, &look, alpha);
                if let Some(h) = heart {
                    S::bee_heart(cv, x + 3.0 * d, (y - 19.0 - h.rise).round(), h.alpha * alpha);
                }
                if let Some(z) = zee {
                    S::bee_zee(cv, (x + (2.0 + z.dx) * d).round(), (y - 14.0 - z.dy).round(), z.alpha * alpha);
                }
            }
            #[cfg(test)]
            {
                self.probe.borrow_mut().push((format!("bee:{id}"), x, y - look.lift.round()));
                if let Some(h) = heart {
                    self.probe.borrow_mut().push((format!("bee:{id}:heart"), x + 3.0 * d, (y - 19.0 - h.rise).round()));
                }
                if let Some(z) = zee {
                    self.probe.borrow_mut().push((format!("bee:{id}:z{}", z.n), (x + (2.0 + z.dx) * d).round(), (y - 14.0 - z.dy).round()));
                }
            }
        }
    }

    fn wyrm_anch(&mut self, look: usize, small: bool) -> Anchors {
        *self.anch.entry((look, small)).or_insert_with(|| {
            let s = wyrm::anchor(look, small, "seed").unwrap_or((0.0, 4.0));
            let tl = wyrm::anchor(look, small, "tail").unwrap_or((16.0, -4.0));
            (s, tl)
        })
    }

    /// Where the Seedwyrm is this frame (for the wave's eyes), if it is flying.
    fn wyrm_at(&self, c: &Ctx, fr: &HdFrame) -> Option<(f32, f32)> {
        let (u, dur, _, _, _) = fr.flight.as_ref()?;
        let p = Flight::new(c, &fr.skel, c.layer.geo.h < wyrm::COMPACT_H);
        let tt = (*u * *dur) as f64;
        Some(p.pos(tt))
    }

    fn wyrm(&mut self, cv: &mut Canvas, l: &Light, c: &Ctx, fr: &HdFrame, si: &SceneIn) {
        let layer = c.layer;
        // it slips out from behind the crown: the crown counts as solid from its lowest leaf up,
        // column by column (as the standard look's `Tree::covers`), so nothing shows through the
        // gaps between its leaves or above them
        let hide = |xx: i32, yy: i32| xx >= 0 && (xx as usize) < layer.leaf_bottom.len() && yy <= layer.leaf_bottom[xx as usize];
        if let Some((u, dur, look, vis, seeds)) = fr.flight.clone() {
            let look = look as usize % wyrm::N_LOOKS;
            // the compact form only on a thin ledge: a garden of a few rows keeps the full one
            let small = c.layer.geo.h < wyrm::COMPACT_H;
            let (seed_a, tail_a) = self.wyrm_anch(look, small);
            let f = Flight::new(c, &fr.skel, small);
            let el = (u * dur) as f64;
            let start = c.t - el;
            // the bed it seeds: beside the run there that just finished (never on its face);
            // fixed when it sets off (a change in the beds mid-flight never moves its seed)
            let fkey = (start * 100.0).round() as i64;
            let target = match self.drop.get() {
                Some((k, tx)) if k == fkey => tx,
                _ => {
                    let tx = seeds.first().and_then(|&bx| {
                        let b = si.beds.iter().find(|b| (b.x0 as f32) <= bx + 2.0 && bx - 2.0 <= b.x1 as f32)?;
                        let newest = b.sprouts.iter().filter(|s| s.st == St::Done).max_by(|a, b| {
                            let da = self.done_since.get(&a.key).copied().unwrap_or(0.0);
                            let db = self.done_since.get(&b.key).copied().unwrap_or(0.0);
                            da.total_cmp(&db)
                        });
                        Some(newest.map(|s| s.x as f32 * K + 11.0 - 14.0).unwrap_or(bx * K))
                    });
                    self.drop.set(Some((fkey, tx)));
                    tx
                }
            };
            let f = Flight { target, ..f };
            // when it lets go: the moment its seed is over the bed
            let t_drop = target.and_then(|tx| {
                if f.x(0.0) + seed_a.0 <= tx || f.x(dur as f64) + seed_a.0 > tx {
                    return None;
                }
                let (mut a, mut b) = (0.0f64, dur as f64);
                for _ in 0..40 {
                    let m = 0.5 * (a + b);
                    if f.x(m) + seed_a.0 > tx {
                        a = m;
                    } else {
                        b = m;
                    }
                }
                Some(b)
            });
            let (x, y) = f.pos(el);
            let pose = wyrm::wing_pose(el, 0.0);
            let carrying = t_drop.is_none_or(|d| el < d);
            let face = match t_drop {
                Some(d) if (0.1..1.6).contains(&(el - d)) => wyrm::Face::Happy,
                _ if (el % 3.4) < 0.27 => wyrm::Face::Blink,
                Some(d) if 0.0 < d - el && d - el < 1.8 => wyrm::Face::Down,
                _ => wyrm::Face::Open,
            };
            // its trail lives on after it leaves (the last motes drift and fade)
            let rec = TrailRec { start, dur: dur as f64, f, look, small, tail: tail_a, vis };
            match self.trails.iter_mut().find(|r| (r.start - start).abs() < 0.01) {
                Some(r) => *r = rec,
                None => self.trails.push(rec),
            }
            if vis > 0.01 {
                // it slips out from behind the crown: everything right of the crown's outer edge
                // (row by row) is hidden, so it slides out a pixel at a time
                // its night glows live, then the baked pose (each pose is painted once)
                wyrm::halos(cv, l, x, y, look, -1, small, carrying, vis);
                let (xr, yr) = (x.round(), y.round());
                let (lx, ly) = l.dir2(xr, yr);
                let lq = ((lx * 16.0).round() / 16.0, (ly * 16.0).round() / 16.0);
                let step = (el / wyrm::HOLD).floor() as i64;
                let key = {
                    use std::hash::{Hash, Hasher};
                    let mut h = FxH::default();
                    (look, small, pose as u8, face as u8, carrying, step, (lq.0 * 16.0) as i32, (lq.1 * 16.0) as i32, self.rig_epoch.get()).hash(&mut h);
                    h.finish()
                };
                let px = {
                    let hit = self.wyrm_bake.borrow().get(&key).cloned();
                    match hit {
                        Some(p) => p,
                        None => {
                            let p = std::rc::Rc::new(wyrm::baked(l, el, look, -1, small, face, carrying, pose, lq));
                            let mut m = self.wyrm_bake.borrow_mut();
                            if m.len() > 96 {
                                m.clear();
                            }
                            m.insert(key, p.clone());
                            p
                        }
                    }
                };
                let (dx, dy) = (xr as i32, (yr - f.lift(el)) as i32);
                for &(px_, py_, c) in px.iter() {
                    let (qx, qy) = (px_ + dx, py_ + dy);
                    if !cv.ok(qx, qy) || hide(qx, qy) {
                        continue;
                    }
                    if vis >= 0.999 {
                        cv.put(qx, qy, c);
                    } else {
                        let p = cv.read(qx, qy);
                        cv.put(qx, qy, mix(p, c, vis));
                    }
                }
                #[cfg(test)]
                self.probe.borrow_mut().push(("wyrm".into(), x, y));
            }
            // the seed lets go once, and falls on its own from then on
            if let (Some(d), Some(tx)) = (t_drop, target)
                && el >= d
                && !self.drops.iter().any(|q| q.key == fkey)
            {
                let (dx, dy) = f.pos(d);
                let dy = dy.round() - f.lift(d);
                let ground = layer.geo.gy as f32 - 9.0;
                let fall = wyrm::Fall::new(dx.round() + seed_a.0 - 1.0, dy + seed_a.1 - 3.0, ground);
                self.drops.push(Drop { key: fkey, t0: start + d, fall, look, small, tx });
            }
        }
        // each flight's trail lives on after it leaves (its last motes drift and fade)
        self.trails.retain(|tr| c.t - tr.start <= tr.dur + 3.5);
        for tr in &self.trails {
            let el = c.t - tr.start;
            let (f, tail, dur) = (tr.f, tr.tail, tr.dur);
            wyrm::trail(
                cv,
                l,
                tr.look,
                &|tk: f64| if (0.5..=dur).contains(&tk) { Some((f.pos(tk).0 + tail.0, f.pos(tk).1 + tail.1)) } else { None },
                el,
                tr.small,
                Some(&hide),
                tr.vis,
            );
        }
        // the seeds on their way down under their parachutes, landing beside the run
        let gyl = layer.geo.gy as f32 - 3.0;
        self.drops.retain(|q| c.t - q.t0 < q.fall.time + 2.0);
        for q in &self.drops {
            let (fx, fy, k, tilt, after) = q.fall.at(c.t - q.t0);
            let fade = 1.0 - sm(0.6, 1.8, after);
            if fade > 0.0 {
                // (landed: the chute stays folded while the seed fades, rather than vanishing)
                let k = if after > 0.0 { k.max(0.3) } else { k };
                wyrm::seed_drop(cv, l, q.look, fx.round(), fy.round(), k, tilt, c.t - q.t0, q.small, fade);
                #[cfg(test)]
                self.probe.borrow_mut().push((format!("seed:{}", q.key), fx, fy));
                wyrm::land_ring(cv, q.tx, gyl, after, 1.0);
            }
        }
    }
}

/// A bed's mailbox: its flag (up, since), where it stands and how visible, and the place it is
/// fading out of (x, opacity, since).
#[derive(Clone, Copy)]
struct Mail {
    up: bool,
    flag_t: f64,
    x: f32,
    vis: f32,
    /// where it's wanted, and since when (it goes there once that has held `SETTLE` s)
    want: f32,
    want_t: f64,
}

/// How long a new place must hold before a mailbox or a perched bee goes there: runs coming
/// and going in quick succession don't send them back and forth.
const SETTLE: f64 = 2.5;
/// How fast a mailbox glides to its new place (px/s; eased at both ends).
const MAIL_V: f32 = 10.0;

/// A bee that rests on a bed's post. It flies in from above to land, flies up and away when it
/// leaves (fading only at the end), and when its post moves (the bed grew or shrank) it waits for
/// the beds to settle, then flies over. Never more than a pixel a frame at 16 fps.
#[derive(Clone, Debug)]
struct Perch {
    /// where it is (HD px)
    pos: (f32, f32),
    /// where it's going: its post, or away
    goal: (f32, f32),
    /// its post as last asked for, and since when (it goes there once that has held `SETTLE` s)
    want: (f32, f32),
    want_t: f64,
    /// the post it's on (or last landed on): while its post is moving it hovers above this
    land: (f32, f32),
    /// when it set off on arriving, and when it left (it fades in and out over these)
    born: f64,
    left: Option<f64>,
    /// the way it faces while perched (toward the bed)
    face: f32,
}

/// How fast a bee flies to or from its post (px/s).
const PERCH_V: f32 = 14.0;
/// How long a leaving bee is seen flying away before it's gone (it fades over the last second).
const PERCH_AWAY: f64 = 4.0;

/// Painted pixels relative to an origin.
type Pixels = Vec<(i32, i32, Rgb)>;
/// The Seedwyrm's anchors: where its seed is carried, and its tail (the trail's emitter).
type Anchors = ((f32, f32), (f32, f32));

/// A baked sprout: its pixels relative to (x, feet y), its geometry, and its own soil clip.
struct Baked {
    px: Vec<(i32, i32, Rgb)>,
    info: S::Info,
    own: Option<i32>,
}

/// A seed on its way down (it outlives the flight that dropped it).
struct Drop {
    key: i64,
    t0: f64,
    fall: wyrm::Fall,
    look: usize,
    small: bool,
    tx: f32,
}

/// The last flight, for its trail (motes drift on after it has gone).
#[derive(Clone, Copy)]
struct TrailRec {
    start: f64,
    dur: f64,
    f: Flight,
    look: usize,
    small: bool,
    tail: (f32, f32),
    vis: f32,
}

/// Ease out with a small overshoot (a spring that settles): 0 → 1.
fn back_out(u: f32) -> f32 {
    let u = cl(u);
    let k = 1.4;
    let v = u - 1.0;
    1.0 + (k + 1.0) * v * v * v + k * v * v
}

/// A bee drawn at `alpha` (its see-through wings, then its body).
#[allow(clippy::too_many_arguments)]
fn bee_a(cv: &mut Canvas, l: &Light, x: f32, y: f32, t: f64, d: f32, pollen: Option<Rgb>, alpha: f32) {
    let b = S::bee_spr(l, x, y, t, d, pollen);
    for &(wx, wy, c, a) in &b.wings {
        cv.pa(wx as f32, wy as f32, c, a * alpha);
    }
    b.body.blit(cv, None, alpha);
}

/// The HD Seedwyrm's cruising speed (px/s): 0.85 px a frame at 16 fps.
pub const FLIGHT_V: f32 = 0.85 * PACE_FPS;

/// The HD Seedwyrm's flight over this layout: it sets off inside the crown and glides down out
/// of it, eases up to `FLIGHT_V`, swoops a little toward the bed it
/// seeds, and leaves over the left edge (`hd5.wyrm_plan`).
#[derive(Clone, Copy)]
struct Flight {
    x0: f32,
    v: f32,
    lane: f32,
    cx0: f32,
    small: bool,
    /// the lowest y its middle may rise to: in a short garden (under `world::SMALL_H`) the full
    /// form keeps its wings and tuft (about 21 px up) below the HUD's two pill rows
    top: f32,
    target: Option<f32>,
}
impl Flight {
    fn new(c: &Ctx, s: &crate::ui::tree::Skeleton, small: bool) -> Flight {
        let (cx0, cx1) = (s.x0 * K, s.x1 * K);
        let hz = c.layer.geo.horizon as f32;
        // the lane runs through the crown's band, so it sets off hidden in the leaves and slips
        // out past the crown's edge (rootop's crowns are shorter than the concept's)
        let o = &c.layer.owner;
        let (ct, cb) = (o.y0 as f32 + 10.0, (o.y0 + o.h) as f32 - 14.0);
        let lane = if small { (hz * 0.36).max(26.0) } else { hz * 0.44 };
        let lane = if cb > ct { lane.clamp((ct + 10.0).min(cb), cb) } else { lane }; // a crown band under 10 px (short HD gardens, view 7) once panicked here
        let top = if c.small && !small { 2.0 * 8.0 + 22.0 } else { f32::MIN };
        Flight { x0: cx0 + if small { 14.0 } else { 0.45 * (cx1 - cx0) }, v: FLIGHT_V, lane, cx0, small, top, target: None }
    }
    fn x(&self, tt: f64) -> f32 {
        let u = tt.max(0.0) as f32;
        let e = 0.9;
        self.x0 - self.v * (u - e * (1.0 - (-u / e).exp()))
    }
    fn pos(&self, tt: f64) -> (f32, f32) {
        let x = self.x(tt);
        let mut y = self.lane + if self.small { 1.0 } else { 2.0 } * ((2.0 * std::f64::consts::PI * tt / 2.6).sin() as f32);
        y -= if self.small { 4.0 } else { 10.0 } * sm(self.cx0 - 20.0, self.cx0 + 30.0, x);
        if let Some(tx) = self.target {
            let d = (x - tx) / 30.0;
            y += if self.small { 2.0 } else { 5.0 } * (-d * d).exp();
        }
        (x, y.max(self.top))
    }
    /// The wingbeat's lift (px, up) at `tt`: a whole pixel with the pose, drawn with the pose
    /// (the path itself stays smooth); the compact form's wings are too small to lift it.
    fn lift(&self, tt: f64) -> f32 {
        if self.small { 0.0 } else { wyrm::bob(wyrm::wing_pose(tt, 0.0)) }
    }
}

/// A big round leaf on a stalk held up beside a sprout's face (`side` -1 left, 1 right): tipped
/// toward it, then away (`up`), fanning.
fn leaf_fan(cv: &mut Canvas, l: &Light, info: &S::Info, side: f32, up: bool) {
    let (bx, by) = (info.cx + side * (info.rx + 2.0), info.cy - 1.0);
    let tip = if up { -0.5 } else { 0.35 };
    let mut s = Spr::new();
    let (lt, md, dk, rib) = (hx(0x9ae06a), hx(0x6ab84a), hx(0x3e7a2a), hx(0xd0f4a8));
    for k in 0..4 {
        s.p(bx, by - k as f32, l.sh(hx(0x7a5a2a), 0.6));
    }
    let (cx, cy) = (bx + side * tip * 5.0, by - 9.0);
    for yy in -5..=5i32 {
        for xx in -4..=4i32 {
            let (fx, fy) = (xx as f32, yy as f32);
            if (fx / 4.3).powi(2) + (fy / 5.4).powi(2) > 1.0 {
                continue;
            }
            let c = if xx == 0 && yy > -4 {
                rib
            } else if fy + fx * 0.3 < -1.0 {
                lt
            } else if fy + fx * 0.3 < 2.0 {
                md
            } else {
                dk
            };
            s.p(cx + fx + (fy * tip * 0.6).round(), cy + fy, c);
        }
    }
    let (lx, ly) = l.dir2(cx, cy);
    s.outline_std(lx, ly);
    s.blit(cv, None, 1.0);
}

/// Getting off the swing: the swing slows, then a hop down (s).
fn swing_out() -> f64 {
    2.0 + 1.4
}
/// Hopping into the pond (to the middle, under 1 px a frame) and out again.
fn pond_in() -> f64 {
    3.6
}
fn pond_out() -> f64 {
    3.6
}

#[derive(Clone, Copy, Debug)]
enum Extra {
    Zz(f32),
    /// on fire, a napper's nightcap smoulders (it sleeps right through it)
    Smoulder,
    Rain(f32, f32),
    Sweat,
    Fire,
    Lamp,
    Clear(f32),
}

fn st_of(s: St) -> State {
    match s {
        St::Run => State::Run,
        St::Done => State::Done,
        St::Stall => State::Stall,
        St::Dead => State::Wilt,
    }
}

pub fn stage_of(p: f32) -> u8 {
    if p < 0.05 {
        0
    } else if p < 0.3 {
        1
    } else if p < 0.6 {
        2
    } else if p < 0.9 {
        3
    } else {
        4
    }
}

fn drift_dir(t: f64) -> bool {
    (t * 0.25).cos() > 0.0
}

/// Crossing the pond: how far a walker at `x` (its feet at `line` on dry ground) has sunk (0 at
/// the bank, chest-deep from 12 px in: the waterline under its mouth), the waterline, and how far
/// in it is (0 to 1). `None` on dry ground. The depth is eased in over 15 px, so it sinks at most
/// about a pixel a frame at walking pace.
fn wade(c: &Ctx, a: &Actor, x: f32, line: f32) -> Option<(f32, f32, f32)> {
    let (x0, x1) = c.layer.geo.spots.pond?;
    let d = (x - x0 as f32).min(x1 as f32 - x);
    // (it steps down off the bank stones, its feet under by 6 px in)
    let u = ((d + 3.0) / 15.0).clamp(0.0, 1.0);
    if u <= 0.0 {
        return None;
    }
    let geo = &c.layer.geo;
    let wl = geo.surf_at((x0 + x1) as f32 / 2.0) + 1.0;
    // walking, its body's middle stands 2 + ry above its feet: the waterline goes a little below
    // that, under its mouth (its face stays dry)
    let ry = 8.6 * S::look_of(&a.key).size;
    let full = (wl + 0.55 * ry + 1.0 - line).max(0.0);
    let k = u * u * (3.0 - 2.0 * u);
    Some((full * k, wl, k))
}

/// A wader's waterline: its lowest row above the water takes on the surface's light (the
/// water laps at it), and a little wake opens on the surface either side, as it wades in.
fn ripples(cv: &mut Canvas, x: f32, wl: f32, rx: f32, deep: f32) {
    let k = cl((deep - 0.2) / 0.4);
    if k <= 0.0 {
        return;
    }
    let half = rx.round();
    for i in -half as i32..=half as i32 {
        let xx = x + i as f32;
        let (p, s) = (Paint::get(cv, xx, wl - 1.0), Paint::get(cv, xx, wl));
        cv.p(xx, wl - 1.0, mix(p, s, 0.45 * k));
    }
    for sd in [-1.0, 1.0] {
        for (o, m) in [(1.0, 0.7), (2.0, 0.35)] {
            let xx = x + sd * (half + o);
            let p = Paint::get(cv, xx, wl);
            cv.p(xx, wl, mix(p, WHITE, m * k));
        }
    }
}

/// Walking from `from` to `to`: eased, at most about 0.8 px a frame; (x, arrived).
fn walk_at(from: f32, to: f32, dt: f64) -> (f32, bool) {
    let d = (to - from).abs();
    if d < 0.5 {
        return (to, true);
    }
    let u = (dt / walk_dur(d)).clamp(0.0, 1.0) as f32;
    (from + (to - from) * ease(u), u >= 1.0)
}

/// How long a walk of `d` px takes (s).
fn walk_dur(d: f32) -> f64 {
    if d < 0.5 { 0.0 } else { (d / (0.7 * PACE_FPS) * 1.25 + 0.3) as f64 }
}

// ---------------------------------------------------------------- the lava jump
/// How a crossing over the lava lake goes: a run-up and a leap (two in three), a tumbling
/// cannonball, or a scared tiptoe to the edge and a sudden leap.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Leap {
    Run,
    Cannonball,
    Tiptoe,
}

/// The lava jump's rise over the straight line from bank to bank (px): a big cartoon leap. Its
/// arc is the dive's (`Arc`, at `DIVE_V`): the same physics.
const JUMP_PEAK: f32 = 22.0;
/// After the leap: landing (a squash, a wobble) and patting out its smoking bottom (s).
const JUMP_LAND: f64 = 1.0;
const JUMP_PAT: f64 = 1.6;

/// Does a walk from `x` to `dest` cross the pond (from bank to bank)?
fn crosses(c: &Ctx, x: f32, dest: f32) -> bool {
    let Some((x0, x1)) = c.layer.geo.spots.pond else { return false };
    let (x0, x1) = (x0 as f32 - 6.0, x1 as f32 + 6.0);
    x < x0 && dest > x1 || x > x1 && dest < x0
}

/// A crossing's plan: which way, where it takes off (on the near bank's stones) and lands
/// (past the far bank), how it goes, its arc, and how long its run-up is before the leap.
struct Crossing {
    dir: f32,
    a: f32,
    b: f32,
    kind: Leap,
    arc: Arc,
    lead: f64,
}

impl Crossing {
    fn new(g: &super::world::Geo, dir: f32, kind: Leap) -> Crossing {
        let (x0, x1) = g.spots.pond.unwrap_or((0, 0));
        // (far enough out that nothing of it, arms included, is over the lava while it's on the
        // ground: it pats its bottom out facing back over the lake)
        let (a, b) = if dir > 0.0 { (x0 as f32 - 16.0, x1 as f32 + 20.0) } else { (x1 as f32 + 15.0, x0 as f32 - 21.0) };
        let line = |x: f32| g.surf_at(x) - 2.0;
        let arc = Arc::new((a, line(a)), (b, line(b)), JUMP_PEAK);
        let lead = if kind == Leap::Tiptoe { 2.9 } else { 3.25 };
        Crossing { dir, a, b, kind, arc, lead }
    }
    /// where the walk up to the edge ends (the tiptoe stops 8 px short)
    fn approach(&self) -> f32 {
        if self.kind == Leap::Tiptoe { self.a - self.dir * 8.0 } else { self.a }
    }
    fn secs(&self) -> f64 {
        self.lead + self.arc.secs() as f64 + JUMP_LAND + JUMP_PAT
    }
}

/// A jumper `u` s after it reached the edge: where (x, its feet), its pose, a quarter-turn
/// tumble, whether it's in the air, how much its bottom smokes, the singed spot, the "pff!".
struct JumpAt {
    x: f32,
    feet: f32,
    pose: Pose,
    rot: i32,
    air: bool,
    smoke: f32,
    singe: f32,
    puff: f32,
}

fn jump_at(g: &super::world::Geo, cr: &Crossing, u: f64) -> JumpAt {
    let line = |x: f32| g.surf_at(x) - 2.0;
    let dir = cr.dir;
    let a = cr.a;
    let steps = |u: f64| flip(u, 0.2) as u8;
    let mut at = JumpAt { x: a, feet: line(a), pose: Pose { dir, ..Default::default() }, rot: 0, air: false, smoke: 0.0, singe: 0.0, puff: 0.0 };
    let walk = |at: &mut JumpAt, from: f32, to: f32, k: f64, u: f64| {
        at.x = from + (to - from) * k.clamp(0.0, 1.0) as f32;
        at.feet = line(at.x);
        at.pose.feet = Feet::Step;
        at.pose.step = steps(u);
    };
    if u < cr.lead {
        if cr.kind == Leap::Tiptoe {
            if u < 2.4 {
                // tiptoe: a pixel a step, a step every 0.3 s, arms up, sweating
                let n = ((u / 0.3).floor() as f32).min(8.0);
                at.x = a - dir * (8.0 - n);
                at.feet = line(at.x);
                at.pose.feet = Feet::Step;
                at.pose.step = (n as i64 % 2) as u8;
                at.pose.arms = Some((-140.0, -40.0));
                at.pose.face = Some(Face::Sweaty);
                at.pose.look = Some((dir, 1.5));
            } else {
                // frozen at the edge... then off it goes
                at.pose.face = Some(Face::Wow);
                at.pose.arms = Some((-150.0, -30.0));
                at.pose.sq = 0.25;
            }
        } else if u < 1.2 {
            // a nervous look down at the lava: lean out, gulp, look back up (0.4 s each)
            match (u / 0.4) as i32 {
                0 => {
                    at.pose.lean = dir * 2.0;
                    at.pose.look = Some((dir, 2.0));
                    at.pose.face = Some(Face::Wow);
                }
                1 => {
                    at.pose.face = Some(Face::Sweaty);
                    at.pose.sq = 0.12;
                }
                _ => {
                    at.pose.look = Some((dir, -1.0));
                    at.pose.face = Some(Face::Strain);
                }
            }
        } else if u < 2.1 {
            // backs up for a run-up (11 px/s), still facing the lake
            walk(&mut at, a, a - dir * 10.0, (u - 1.2) / 0.9, u);
            at.pose.face = Some(Face::Strain);
        } else if u < 2.5 {
            at.x = a - dir * 10.0;
            at.feet = line(at.x);
            at.pose.sq = 0.3;
            at.pose.arms = Some((150.0, 30.0));
            at.pose.face = Some(Face::Strain);
        } else {
            walk(&mut at, a - dir * 10.0, a, (u - 2.5) / 0.75, u);
            at.pose.lean = dir * 1.5;
            at.pose.face = Some(Face::Strain);
        }
        return at;
    }
    let air = cr.arc.secs() as f64;
    let p = ((u - cr.lead) / air) as f32;
    if p < 1.0 {
        // in the air: legs still running (cartoon), arms windmilling; or tucked, tumbling
        (at.x, at.feet) = cr.arc.at(p);
        at.air = true;
        let hot = p >= 0.5;
        if cr.kind == Leap::Cannonball {
            at.pose.feet = Feet::Tuck;
            at.pose.arms = Some((140.0, 40.0));
            at.pose.flower_t = 0.0;
            at.pose.face = Some(if hot { Face::Fire } else { Face::Joy });
            if (0.1..0.9).contains(&p) {
                at.rot = dir as i32 * [0, 1, 0, -1][((u / 0.25).floor() as i64).rem_euclid(4) as usize];
            }
        } else {
            at.pose.feet = Feet::Step;
            at.pose.step = steps(u);
            at.pose.arms = Some(if flip(u, 0.2) { (-150.0, -30.0) } else { (150.0, 30.0) });
            at.pose.lean = dir;
            at.pose.sq = if p < 0.3 {
                -0.25
            } else if p > 0.75 {
                0.1
            } else {
                0.0
            };
            at.pose.face = Some(if hot { Face::Fire } else { Face::Wow });
        }
        // over the middle of the lake the heat catches its bottom: "pff!" (0.3 s), then it smokes
        at.puff = cl((p - 0.5) / (0.3 / air as f32));
        at.smoke = hot as i32 as f32;
        at.singe = at.puff;
        return at;
    }
    let w = u - cr.lead - air;
    at.x = cr.b;
    at.feet = line(cr.b);
    (at.smoke, at.singe, at.puff) = (1.0, 1.0, 1.0);
    at.pose.face = Some(Face::Sweaty);
    if w < JUMP_LAND {
        // the landing: a squash, then a wobble (0.25 s each); a cannonball bounces once
        let k = ((w / 0.25) as usize).min(3);
        if cr.kind == Leap::Cannonball {
            at.feet -= 3.0 * (std::f32::consts::PI * cl((w / 0.7) as f32)).sin();
            at.pose.feet = Feet::Tuck;
        }
        at.pose.sq = [0.35, 0.15, 0.0, 0.0][k];
        at.pose.lean = dir * [0.0, -1.5, 1.5, 0.0][k];
    } else {
        // it turns to look at its smoking bottom and pats it out ("phew")
        let q = ((w - JUMP_LAND) / JUMP_PAT) as f32;
        at.pose.dir = -dir;
        at.pose.look = Some((-dir, 1.5));
        at.pose.arms = Some(if flip(w, 0.2) { (120.0, 60.0) } else { (165.0, 15.0) });
        at.smoke = 1.0 - ease(q);
        at.singe = 1.0 - ease((q - 0.5) * 2.0);
        if q > 0.75 {
            at.pose.face = Some(Face::Joy);
            at.pose.arms = Some((140.0, 40.0));
        }
    }
    at
}

/// A walk's path: as `walk_at`, but when the pond is lava (`hot`) and the walk crosses it, it
/// walks up to the edge, plays the jump (`jump_at`) and walks on from where it landed.
fn walk_path(c: &Ctx, key: &str, from: f32, dest: f32, dt: f64, hot: bool, t0: f64) -> (f32, bool, Option<JumpAt>) {
    if !hot || !crosses(c, from, dest) {
        let (x, arrived) = walk_at(from, dest, dt);
        return (x, arrived, None);
    }
    let dir = if dest > from { 1.0 } else { -1.0 };
    // one crossing in three is a cannonball or a tiptoe (by who and when)
    let v = hs(hf(key, 21) * 97.0, (t0 * 0.37).floor() as f32);
    let kind = if v < 0.17 {
        Leap::Cannonball
    } else if v < 0.34 {
        Leap::Tiptoe
    } else {
        Leap::Run
    };
    let cr = Crossing::new(&c.layer.geo, dir, kind);
    let d1 = walk_dur((cr.approach() - from).abs());
    if dt < d1 {
        let (x, _) = walk_at(from, cr.approach(), dt);
        return (x, false, None);
    }
    let u = dt - d1;
    if u < cr.secs() {
        let j = jump_at(&c.layer.geo, &cr, u);
        return (j.x, false, Some(j));
    }
    let (x, arrived) = walk_at(cr.b, dest, u - cr.secs());
    (x, arrived, None)
}

/// A head fire's light on its sprout, baked with the pose: in quarters as the fire grows in.
fn fire_q(k: f32) -> f32 {
    (k * 4.0).ceil().clamp(0.0, 4.0) / 4.0
}

/// On fire, a running run burns wherever it is (walking to a new slot, sinking away): its head
/// fire, and the fire's light on it.
fn burning_fx(a: &Actor, c: &Ctx, pose: &mut Pose) -> Vec<(Extra, f64)> {
    if a.state != St::Run || c.burn <= 0.0 || c.calm {
        return vec![];
    }
    pose.fire = fire_q(c.burn);
    vec![(Extra::Fire, c.t + S::look_of(&a.key).phase)]
}

/// A run in its slot: its pose, its lift, and its extras (z's, rain, sweat, flames, headlamp).
fn slot_pose(a: &Actor, c: &Ctx, ld: (i32, f64, i32)) -> (Pose, f32, Vec<(Extra, f64)>) {
    let lk = S::look_of(&a.key);
    let tt = c.t + lk.phase;
    let t = c.t;
    let mut p = Pose::default();
    let mut fx = vec![];
    let blink_every = 3.2 + 2.5 * hf(&a.key, 9) as f64;
    if !c.calm && (tt % blink_every) < 0.2 {
        p.blink = true;
    }
    // coming up out of the soil (a new run), and a hop when it reaches a new stage
    let born = ((t - a.born) / 1.0).clamp(0.0, 1.0) as f32;
    if born < 1.0 {
        let e = [0.5, 0.68, 0.86, 1.0, 1.0][a.stage.min(4) as usize];
        p.emerge = Some(e * ease(born));
    }
    let mut dy = 0.0;
    let hop_u = ((t - a.stage_t) / 0.7) as f32;
    if (0.0..1.0).contains(&hop_u) && a.state == St::Run && !c.calm {
        dy -= 2.5 * (std::f32::consts::PI * hop_u).sin();
    }
    match a.state {
        St::Stall => {
            p.sq = if !c.calm && flip(tt, 1.6) { 0.15 } else { 0.0 };
            p.cap_lag = if !c.calm && flip(tt - 0.4, 1.6) { 1.0 } else { 0.0 };
            // dozing off: the cap settles on over 0.8 s (it drops 6 px and fades in)
            if !c.calm {
                p.cap = ease(cl(((t - a.since) / 0.8) as f32));
            }
            fx.push((Extra::Zz(cl(((t - a.since) / 1.0) as f32)), tt));
            // on fire it sleeps right through it: its nightcap smoulders
            if c.burn > 0.0 && !c.calm {
                p.fire = fire_q(c.burn);
                fx.push((Extra::Smoulder, tt));
            }
            return (p, dy, fx);
        }
        St::Dead => {
            p.arms = Some((120.0, 60.0));
            let gather = cl(((t - a.since) / 1.0) as f32);
            let rain = cl(((t - a.since - 0.8) / 0.8) as f32);
            fx.push((Extra::Rain(gather, if c.calm { 0.0 } else { rain }), t));
            return (p, dy, fx);
        }
        St::Done => {
            // finished from a nap (straight, or a moment after waking): the cap comes off as it
            // blooms
            let woke = Some(((t - a.woke) / 1.2) as f32).filter(|u| *u < 1.0);
            if let Some(u) = woke {
                p.cap = 1.0 - ease(u);
                p.capped = true;
            }
            if c.night {
                p.face = Some(Face::Sleep);
                p.arms = Some((140.0, 40.0));
            } else if c.small {
                // no room to play: a happy hop and a cheer in place
                p.face = Some(Face::Joy);
                p.arms = Some(if flip(tt, 0.5) { (-150.0, -30.0) } else { (150.0, 30.0) });
                if !c.calm {
                    dy -= 2.0 * ((t * 1.6 + lk.phase).sin() as f32).abs();
                }
            } else {
                p.face = Some(Face::Happy);
                p.arms = Some((140.0, 40.0));
            }
            // finished while on fire: its head fire dies down over 0.6 s (it doesn't blink out)
            if c.burn > 0.0 && !c.calm && t - a.since < 0.6 {
                fx.push((Extra::Fire, tt));
            }
            // just bloomed: a hop
            let u = ((t - a.since) / 0.7) as f32;
            if (0.0..1.0).contains(&u) && !c.calm {
                dy -= 2.5 * (std::f32::consts::PI * u).sin();
            }
            return (p, dy, fx);
        }
        St::Run => {}
    }
    // a crashed run started again: the raincloud clears with a sun peek
    if a.prev == St::Dead && t - a.since < 1.4 {
        fx.push((Extra::Clear(((t - a.since) / 1.4) as f32), t));
    }
    // (on fire every running run burns, a seedling and one waking up too: its fire never
    // blinks out and back as it changes pose)
    let burns = c.burn > 0.0 && !c.calm;
    // waking up: progress resumed after a nap: a stretch, the cap comes off
    if t - a.woke < 1.2 {
        let u = ((t - a.woke) / 1.2) as f32;
        p.arms = Some((-140.0, -40.0));
        p.cap = 1.0 - ease(u);
        p.capped = true;
        p.face = Some(Face::Joy);
        if burns {
            p.fire = fire_q(c.burn);
            fx.push((Extra::Fire, tt));
        }
        return (p, dy, fx);
    }
    if a.stage == 0 {
        let g = ((hold(tt, 1.4) / 1.4) as i64).rem_euclid(4);
        p.look = Some([(-1.0, 0.0), (0.0, 0.0), (1.0, 0.0), (0.0, 0.0)][g as usize]);
        p.face = Some(Face::Look);
        if burns {
            p.fire = fire_q(c.burn);
            fx.push((Extra::Fire, tt));
        }
        return (p, dy, fx);
    }
    if c.dusk {
        fx.push((Extra::Lamp, 0.0));
    }
    if c.calm {
        p.arms = Some((140.0, 40.0));
        return (p, dy, fx);
    }
    match c.heat {
        0 => {
            p.lean = (tt * 0.9).sin().round() as f32;
            p.arms = Some((-150.0, -30.0));
        }
        1 => {
            let bob = flip(tt, 0.45);
            p.sq = if bob { 0.18 } else { 0.0 };
            let cyc = tt % 7.0;
            if cyc < 1.0 {
                p.arms = Some((-140.0, -40.0));
            } else if cyc < 3.0 {
                p.look = Some((if hf(&a.key, 11) < 0.5 { -1.0 } else { 1.0 }, 0.0));
            } else {
                let ad = if bob { 10.0 } else { 0.0 };
                p.arms = Some((140.0 - ad, 40.0 + ad));
            }
        }
        2 => {
            p.arms = Some((140.0, if flip(tt, 0.25) { -60.0 } else { -20.0 }));
            fx.push((Extra::Sweat, tt));
            // the fire going out (strain back under 2.5): it dies down on a sweaty face
            if c.burn > 0.0 {
                p.fire = fire_q(c.burn);
                fx.push((Extra::Fire, tt));
            }
        }
        _ => {
            let f = flip(tt, 0.25);
            p.arms = Some(if f { (-120.0, -60.0) } else { (-150.0, -30.0) });
            p.fire = fire_q(c.burn);
            fx.push((Extra::Fire, tt));
        }
    }
    // on fire: tiny panicked hops (eased in and out as the level changes, never in calm)
    let (lvl, lt, prev) = ld;
    let u = ease(((t - lt) / 0.6) as f32);
    let amp = if c.calm {
        0.0
    } else if lvl == 3 {
        if prev == 3 { 1.0 } else { u }
    } else if prev == 3 {
        1.0 - u
    } else {
        0.0
    };
    if amp > 0.0 {
        dy -= 2.0 * amp * ((tt * 3.6).sin() as f32).abs();
    }
    (p, dy, fx)
}

// ---------------------------------------------------------------- the group behaviours
/// Three (or two) bloomed sprouts stack into a tower, cheer, and climb back down; a 22 s loop at
/// 16 fps. `u`: seconds since it began; `stop`: when it was told to stop (it climbs down at
/// once, top first, and is settled when all stand on the ground). Returns (member, x, lift,
/// pose), bottom of the stack first.
fn tower(u_real: f64, t: f64, x: f32, n: usize, stop: Option<f64>) -> Vec<(usize, f32, f32, Pose)> {
    let hb = 19.0f32;
    let p = 22.0;
    let u = u_real.min(stop.unwrap_or(f64::MAX)) % p;
    let ez = |v: f64| ease(v as f32);
    // B (index 1): walks in, climbs onto A, stays, climbs down
    let path_b = |u: f64| -> (f32, f32, &'static str) {
        if u < 3.0 {
            (x - 24.0, 0.0, "idle")
        } else if u < 4.0 {
            (x - 24.0 + 10.0 * ez(u - 3.0), 0.0, "walk")
        } else if u < 6.6 {
            let k = ez((u - 4.0) / 2.6);
            (x - 14.0 + 10.0 * k, -hb * k, "climb")
        } else if u < 18.6 {
            (x - 4.0, -hb, if u < 8.5 { "top" } else { "mid" })
        } else if u < 21.2 {
            let k = ez((u - 18.6) / 2.6);
            (x - 4.0 - 20.0 * k, -hb * (1.0 - k), "climb")
        } else {
            (x - 24.0, 0.0, "idle")
        }
    };
    let path_c = |u: f64| -> (f32, f32, &'static str) {
        if u < 7.5 {
            (x + 24.0, 0.0, "idle")
        } else if u < 8.5 {
            (x + 24.0 - 10.0 * ez(u - 7.5), 0.0, "walk")
        } else if u < 12.5 {
            let k = ez((u - 8.5) / 4.0);
            (x + 14.0 - 11.0 * k, -2.0 * hb * k, "climb")
        } else if u < 15.0 {
            (x + 3.0, -2.0 * hb, "top")
        } else if u < 19.0 {
            let k = ez((u - 15.0) / 4.0);
            (x + 3.0 + 21.0 * k, -2.0 * hb * (1.0 - k), "climb")
        } else {
            (x + 24.0, 0.0, "idle")
        }
    };
    let (mut b, mut cc) = (path_b(u), path_c(u));
    if n < 3 {
        cc = (x + 24.0, 0.0, "idle");
        // two: B is the top; it cheers while up
    }
    // told to stop: climb down from wherever they are (top first), eased
    if let Some(st) = stop {
        let u0 = st % p;
        let _ = u0;
        let (b0, c0) = (path_b(u0), if n < 3 { (x + 24.0, 0.0, "idle") } else { path_c(u0) });
        let d = u_real - st;
        let kc = ez((d / 4.0).min(1.0));
        let kb = ez(((d - if c0.1 < -0.5 { 4.0 } else { 0.0 }) / 2.6).clamp(0.0, 1.0));
        cc = (c0.0 + (x + 24.0 - c0.0) * kc, c0.1 * (1.0 - kc), if kc < 1.0 && c0.1 < -0.5 { "climb" } else { "idle" });
        b = (b0.0 + (x - 24.0 - b0.0) * kb, b0.1 * (1.0 - kb), if kb < 1.0 && b0.1 < -0.5 { "climb" } else { "idle" });
    }
    let load = (b.1 <= -hb + 0.5) as i32 + (cc.1 <= -2.0 * hb + 0.5) as i32;
    let cheer = if n >= 3 { (12.5..15.0).contains(&u) } else { (6.6..9.5).contains(&u) } && stop.is_none();
    let w = flip(t, 0.5);
    let mut out = vec![];
    let pa = Pose {
        face: Some(if load >= 1 && !cheer { Face::Strain } else { Face::Happy }),
        arms: Some(if cheer { (-150.0, -30.0) } else { (150.0, 30.0) }),
        sq: 0.12 * load as f32,
        ..Default::default()
    };
    out.push((0usize, x, 0.0, pa));
    for (i, (px_, py_, st)) in [(1usize, b), (2usize, cc)] {
        if i >= n {
            continue;
        }
        let g = flip(t, 0.3);
        let pose = match st {
            "climb" => Pose {
                face: Some(Face::Busy),
                arms: Some(if g { (-120.0, -60.0) } else { (-100.0, -80.0) }),
                feet: Feet::Step,
                step: g as u8,
                ..Default::default()
            },
            "walk" => Pose { face: Some(Face::Happy), feet: Feet::Step, step: flip(t, 0.25) as u8, arms: Some((140.0, 40.0)), ..Default::default() },
            "top" | "mid" => {
                if cheer {
                    Pose { face: Some(Face::Joy), arms: Some(if w { (-140.0, -40.0) } else { (-120.0, -60.0) }), ..Default::default() }
                } else if st == "mid" && cc.1 <= -2.0 * hb + 0.5 {
                    Pose { face: Some(Face::Strain), arms: Some((-160.0, -20.0)), sq: 0.12, ..Default::default() }
                } else {
                    Pose { face: Some(Face::Joy), arms: Some((-150.0, -30.0)), ..Default::default() }
                }
            }
            _ => Pose { face: Some(Face::Happy), arms: Some((140.0, 40.0)), look: Some((if px_ < x { 1.0 } else { -1.0 }, 0.0)), ..Default::default() },
        };
        out.push((i, px_, py_, pose));
    }
    out.sort_by(|a, b| b.2.total_cmp(&a.2));
    out
}

/// A head fire's sprite: (pose, height x2, half width x2, a napper's?, a peeker's?).
type FlameKey = (usize, i32, i32, bool, bool);

/// A group member this frame: (member, x, lift, pose).
type Placed = (usize, f32, f32, Pose);

/// The dive tower plays two cycles in turn: a dive, then a plain stack (s each).
const DIVE_CYCLE: f64 = 34.5;
const STACK_CYCLE: f64 = 23.0;
/// When the top one leaves the stack in a dive cycle (s into it).
const DIVE_LAUNCH: f64 = 15.7;
/// Where the diver goes in: this far into the pond from its near bank (HD px).
const DIVE_IN: f32 = 24.0;
/// The diver's pace in the air and the water (px/s, measured as the 1-px rule measures a step:
/// the larger of the x and y moves): under a pixel a frame at 16 fps.
const DIVE_V: f32 = 15.5;

/// Where the dive tower is `u` s after it began: (a dive cycle?, s into the cycle).
fn dive_phase(u: f64) -> (bool, f64) {
    let k = u.rem_euclid(DIVE_CYCLE + STACK_CYCLE);
    if k < DIVE_CYCLE { (true, k) } else { (false, k - DIVE_CYCLE) }
}

/// A stop (s after it began) from the crouch on waits for the dive to play out: at the cycle's
/// end everyone stands at their places.
fn dive_stop(stop: f64) -> f64 {
    let (dive, d) = dive_phase(stop);
    if dive && d >= DIVE_LAUNCH - 0.9 { stop - d + DIVE_CYCLE } else { stop }
}

/// Has the dive tower settled since it was told to stop?
fn dive_settled(start: f64, stop: f64, t: f64) -> bool {
    t - (start + dive_stop(stop - start)) > 4.5 + 2.6 + 0.3 || t < start
}

/// The dive tower on the pond's bank: A at `x`, B and C waiting 22 and 44 px left of it. B walks
/// in and climbs onto A; C walks in and climbs to the top. In a dive cycle the top one teeters,
/// crouches, stretches and dives (`draw_diver` draws it from then: the second value is the time
/// since it left); in a plain cycle the stack cheers and climbs back down. Returns (member, x,
/// lift, pose) for those on the stack or waiting, bottom first.
fn dive_tower(u_real: f64, t: f64, x: f32, n: usize, stop: Option<f64>, lava: bool) -> (Vec<Placed>, Option<f64>) {
    let hb = 19.0f32;
    let stop = stop.map(dive_stop);
    let u = u_real.min(stop.unwrap_or(f64::MAX));
    let (dive, d) = dive_phase(u);
    // on lava a dive cycle that hasn't reached its crouch plays as a plain stack: the top one
    // cheers and climbs back down (nobody dives into lava)
    let dive = dive && !(lava && d < DIVE_LAUNCH - 0.9);
    let ez = |v: f64| ease(v.clamp(0.0, 1.0) as f32);
    let b_down = if dive { 23.0 } else { 19.8 };
    let path_b = |d: f64| -> (f32, f32, &'static str) {
        if d < 3.0 {
            (x - 22.0, 0.0, "idle")
        } else if d < 4.0 {
            (x - 22.0 + 10.0 * ez(d - 3.0), 0.0, "walk")
        } else if d < 6.6 {
            let k = ez((d - 4.0) / 2.6);
            (x - 12.0 + 8.0 * k, -hb * k, "climb")
        } else if d < b_down {
            (x - 4.0, -hb, "mid")
        } else if d < b_down + 2.6 {
            let k = ez((d - b_down) / 2.6);
            (x - 4.0 - 18.0 * k, -hb * (1.0 - k), "climb")
        } else {
            (x - 22.0, 0.0, "idle")
        }
    };
    let path_c = |d: f64| -> (f32, f32, &'static str) {
        if d < 6.6 {
            (x - 44.0, 0.0, "idle")
        } else if d < 9.6 {
            (x - 44.0 + 30.0 * ez((d - 6.6) / 3.0), 0.0, "walk")
        } else if d < 13.6 {
            let k = ez((d - 9.6) / 4.0);
            (x - 14.0 + 14.0 * k, -2.0 * hb * k, "climb")
        } else if dive {
            if d < 14.8 {
                (x, -2.0 * hb, "teeter")
            } else if d < 15.4 {
                (x, -2.0 * hb, "crouch")
            } else if d < DIVE_LAUNCH {
                (x, -2.0 * hb, "stretch")
            } else {
                (x, -2.0 * hb, "away")
            }
        } else if d < 15.6 {
            (x, -2.0 * hb, "top")
        } else if d < 19.6 {
            let k = ez((d - 15.6) / 4.0);
            (x - 14.0 * k, -2.0 * hb * (1.0 - k), "climb")
        } else if d < 22.6 {
            (x - 14.0 - 30.0 * ez((d - 19.6) / 3.0), 0.0, "back")
        } else {
            (x - 44.0, 0.0, "idle")
        }
    };
    let (mut b, mut cc) = (path_b(d), path_c(d));
    if n < 3 {
        cc = (x - 44.0, 0.0, "idle");
    }
    // told to stop (before the dive): climb down from wherever they are (top first), eased
    if let Some(st) = stop {
        let (sdive, s0) = dive_phase(st);
        let _ = sdive;
        let (b0, c0) = (path_b(s0), if n < 3 { (x - 44.0, 0.0, "idle") } else { path_c(s0) });
        let dd = u_real - st;
        let kc = ez(dd / 4.5);
        let kb = ez((dd - if c0.1 < -0.5 { 4.5 } else { 0.0 }) / 2.6);
        cc = (c0.0 + (x - 44.0 - c0.0) * kc, c0.1 * (1.0 - kc), if kc < 1.0 && c0.1 < -0.5 { "climb" } else { "idle" });
        b = (b0.0 + (x - 22.0 - b0.0) * kb, b0.1 * (1.0 - kb), if kb < 1.0 && b0.1 < -0.5 { "climb" } else { "idle" });
    }
    let away = (cc.2 == "away" && n >= 3).then_some(d - DIVE_LAUNCH);
    let c_up = cc.1 <= -2.0 * hb + 0.5 && away.is_none();
    let load = (b.1 <= -hb + 0.5) as i32 + c_up as i32;
    let cheer = stop.is_none()
        && if dive { (DIVE_LAUNCH + 3.6..DIVE_LAUNCH + 7.0).contains(&d) } else { n >= 3 && (13.6..15.6).contains(&d) || n < 3 && (6.6..9.5).contains(&d) };
    let w = flip(t, 0.5);
    let wob = if dive && (13.6..DIVE_LAUNCH).contains(&d) { if flip(t, 0.3) { 1.0 } else { -1.0 } } else { 0.0 };
    let cheer_pose =
        |ph: f64| Pose { face: Some(Face::Joy), arms: Some(if flip(t + ph, 0.4) { (-140.0, -40.0) } else { (-120.0, -60.0) }), ..Default::default() };
    let mut out = vec![];
    let pa = if cheer {
        cheer_pose(0.0)
    } else {
        Pose { face: Some(if load >= 1 { Face::Strain } else { Face::Happy }), arms: Some((150.0, 30.0)), sq: 0.12 * load as f32, ..Default::default() }
    };
    out.push((0usize, x, 0.0, pa));
    for (i, (px_, py_, st)) in [(1usize, b), (2usize, cc)] {
        if i >= n || st == "away" {
            continue;
        }
        let g = flip(t, 0.3);
        let pose = match st {
            "climb" => Pose {
                face: Some(Face::Busy),
                arms: Some(if g { (-120.0, -60.0) } else { (-100.0, -80.0) }),
                feet: Feet::Step,
                step: g as u8,
                ..Default::default()
            },
            "walk" | "back" => Pose {
                face: Some(Face::Happy),
                feet: Feet::Step,
                step: flip(t, 0.25) as u8,
                arms: Some((140.0, 40.0)),
                dir: if st == "back" { -1.0 } else { 1.0 },
                ..Default::default()
            },
            // it finds its feet up there: arms out, the stack sways under it
            "teeter" => Pose { face: Some(Face::Wow), arms: Some((-170.0, -10.0)), lean: -wob, look: Some((1.0, 0.6)), ..Default::default() },
            // eyes on the water, a deep crouch, arms swung back
            "crouch" => Pose { face: Some(Face::Look), sq: 0.45, arms: Some((125.0, 55.0)), look: Some((1.0, 0.8)), ..Default::default() },
            "stretch" => Pose { face: Some(Face::Joy), sq: -0.35, arms: Some((-105.0, -75.0)), ..Default::default() },
            "top" | "mid" => {
                if cheer {
                    cheer_pose(0.2)
                } else if st == "mid" && c_up {
                    Pose { face: Some(Face::Strain), arms: Some((-160.0, -20.0)), sq: 0.12, lean: wob, ..Default::default() }
                } else {
                    let _ = w;
                    Pose { face: Some(Face::Joy), arms: Some((-150.0, -30.0)), ..Default::default() }
                }
            }
            _ => Pose { face: Some(Face::Happy), arms: Some((140.0, 40.0)), look: Some((if px_ < x { 1.0 } else { -1.0 }, 0.0)), ..Default::default() },
        };
        out.push((i, px_, py_, pose));
    }
    out.sort_by(|a, b| b.2.total_cmp(&a.2));
    (out, away)
}

/// A leap through the air, the dive's and the lava jump's alike (the same physics): from `s` to
/// `e`, out first (its x eased out), rising `peak` px over the straight line between them and
/// down again; its points are spaced by arc length as the 1-px rule measures a step (the larger
/// of the x and y moves), so it runs at an even `DIVE_V` and takes `len / DIVE_V` s.
struct Arc {
    pts: Vec<(f32, f32)>,
    len: f32,
}

impl Arc {
    fn new(s: (f32, f32), e: (f32, f32), peak: f32) -> Arc {
        let (sx, sy, ex, ey) = (s.0, s.1, e.0, e.1);
        let arc0 = |u: f32| -> (f32, f32) { (sx + (ex - sx) * (1.0 - (1.0 - u) * (1.0 - u)), sy + (ey - sy) * u - 4.0 * peak * u * (1.0 - u)) };
        let n = 256;
        let mut cum = vec![0.0f32; n + 1];
        for i in 1..=n {
            let (p, q) = (arc0((i - 1) as f32 / n as f32), arc0(i as f32 / n as f32));
            cum[i] = cum[i - 1] + (q.0 - p.0).abs().max((q.1 - p.1).abs());
        }
        let len = cum[n];
        let m = 96;
        let pts = (0..=m)
            .map(|j| {
                let d = len * j as f32 / m as f32;
                let i = cum.partition_point(|&c| c < d).clamp(1, n);
                let f = (d - cum[i - 1]) / (cum[i] - cum[i - 1]).max(1e-6);
                arc0((i as f32 - 1.0 + f) / n as f32)
            })
            .collect();
        Arc { pts, len }
    }
    /// how long it takes in the air (s)
    fn secs(&self) -> f32 {
        self.len / DIVE_V
    }
    /// where it is `u` (0..1) of the way along
    fn at(&self, u: f32) -> (f32, f32) {
        let n = self.pts.len() - 1;
        let f = u.clamp(0.0, 1.0) * n as f32;
        let i = (f as usize).min(n - 1);
        let k = f - i as f32;
        let (a, b) = (self.pts[i], self.pts[i + 1]);
        (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
    }
}

/// A dive from the top of the stack at `bx` (its feet at `top_line` - 38 there) into the pond:
/// the arc and the times of each part (s), at `DIVE_V`.
struct DivePlan {
    /// the arc (body middles)
    arc: Arc,
    fly: f32,
    plunge: f32,
    under: f32,
    rise: f32,
    swim: f32,
    walk: f32,
    /// the middle's depth when it's all the way in (turned), where its feet start rising from,
    /// and its feet when chest-deep
    deep: f32,
    rise_from: f32,
    chest_feet: f32,
}

impl DivePlan {
    fn at(&self, u: f32) -> (f32, f32) {
        self.arc.at(u)
    }
}

/// The dive's hop over its drop (px): a small one.
const DIVE_PEAK: f32 = 5.0;

fn dive_plan(bx: f32, x0: f32, wl: f32, top_line: f32, in_line: f32, ry: f32) -> DivePlan {
    let hb = 19.0;
    let (sx, sy) = (bx, top_line - 2.0 * hb - ry - 2.0);
    let (ex, ey) = (x0 + DIVE_IN, wl + 1.0);
    // out first (clear of the stack), a small hop, then the drop
    let arc = Arc::new((sx, sy), (ex, ey), DIVE_PEAK);
    let fly = arc.secs();
    // all the way in: its feet (turned, on top) under the waterline
    let deep = wl + ry + 6.0;
    let plunge = (deep - ey) / DIVE_V;
    // it comes up from where nothing of it shows (its flower too) to chest-deep
    let chest_feet = wl + 0.55 * ry + 1.0;
    let rise_from = wl + 2.0 * ry + 24.0;
    let under = ((rise_from - (deep + ry + 2.0)).abs() / DIVE_V).max(1.0);
    let rise = (rise_from - chest_feet) / DIVE_V;
    // swim back to the bank, and walk round to its place (eased: 1.5x the mean at the middle)
    let swim = (ex - (x0 - 4.0)) * 1.5 / DIVE_V;
    let left = (DIVE_CYCLE - DIVE_LAUNCH) as f32 - (fly + plunge + under + rise + swim) - 0.3;
    let walk = ((x0 - 4.0) - (bx - 44.0)) * 1.5 / DIVE_V;
    let _ = in_line;
    DivePlan { arc, fly, plunge, under, rise, swim, walk: walk.max(left.min(walk * 1.6)), deep, rise_from, chest_feet }
}

/// Eased from `a` to `b` (0..1).
fn lerp_e(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * ease(u.clamp(0.0, 1.0))
}

/// The splash where the diver went in (`se` s ago; nothing before or long after): a crown of
/// water with two horns rises and falls in held 0.2 s steps (water blue, a lit top, a dark edge
/// against the sky), drops thrown out fall back and fade, two rings widen on the surface.
#[allow(clippy::too_many_arguments)]
fn splash(cv: &mut Canvas, l: &Light, ex: f32, wl: f32, x0: f32, x1: f32, se: f32, calm: bool) {
    if !(0.0..2.4).contains(&se) {
        return;
    }
    let (body, rim, ink) = (l.sh(hx(0x62c0e0), 0.95), mix(l.sh(hx(0xe8fbff), 1.0), WHITE, 0.5), l.sh(hx(0x24607e), 0.6));
    let crown = [2.0, 5.0, 8.0, 9.0, 7.0, 4.0, 2.0, 0.0];
    let h = crown[((se / 0.2) as usize).min(7)];
    if h > 0.0 {
        let top_of = |dx: i32| -> i32 {
            let ax = dx.abs() as f32;
            let k = if ax < 2.0 {
                0.3
            } else if ax <= 5.0 {
                1.0 - (ax - 4.0).abs() * 0.15
            } else if ax <= 7.0 {
                0.45 - (ax - 6.0) * 0.2
            } else {
                -1.0
            };
            (h * k).round() as i32
        };
        for dx in -8i32..=8 {
            let top = top_of(dx);
            for k in 0..=top {
                let (xx, yy) = (ex + dx as f32, wl - k as f32);
                let edge = k > top_of(dx + dx.signum()) || dx == 0 && k > 0;
                cv.p(
                    xx,
                    yy,
                    if k == top {
                        rim
                    } else if edge {
                        ink
                    } else {
                        body
                    },
                );
            }
            if top >= 0 && dx.abs() <= 7 {
                let yy = wl - top as f32 - 1.0;
                cv.p(ex + dx as f32, yy, mix(Paint::get(cv, ex + dx as f32, yy), ink, 0.55));
            }
        }
    }
    // drops: thrown up and out from the crown's horns, falling back (under 16 px/s)
    for j in 0..14 {
        let side = if j % 2 == 0 { -1.0 } else { 1.0 };
        let ang = std::f32::consts::FRAC_PI_2 - side * (0.25 + 0.9 * (j / 2) as f32 / 6.0);
        let v0 = 13.0 + 3.0 * hs(j as f32, 3.1);
        let s = se - 0.25;
        if s <= 0.0 {
            continue;
        }
        let (dx, dy) = (ang.cos() * v0 * s, -ang.sin() * v0 * s + 10.0 * s * s);
        let (xx, yy) = ((ex + side * 4.0 + dx).round(), (wl - 6.0 + dy).round());
        if yy < wl - 1.0 && s < 2.0 {
            let k = (1.0 - s / 2.0).min(1.0);
            cv.p(xx, yy, mix(Paint::get(cv, xx, yy), rim, k));
            cv.p(xx, yy + 1.0, mix(Paint::get(cv, xx, yy + 1.0), ink, k));
        }
    }
    if calm {
        return;
    }
    for r in 0..2 {
        let ph = (se - r as f32 * 0.5) / 1.6;
        if (0.0..1.0).contains(&ph) {
            let rr = 6.0 + ph * 16.0;
            let k = (std::f32::consts::PI * ph).sin();
            for sd in [-1.0f32, 1.0] {
                let xx = ex + sd * rr;
                if xx > x0 && xx < x1 - 1.0 {
                    cv.p(xx.round(), wl, mix(Paint::get(cv, xx, wl), WHITE, 0.75 * k));
                    cv.p((xx + sd).round(), wl, mix(Paint::get(cv, xx + sd, wl), WHITE, 0.4 * k));
                }
            }
        }
    }
}

/// Has the tower settled (everyone on the ground) since it was told to stop?
fn tower_settled(start: f64, stop: f64, t: f64) -> bool {
    t - stop > 4.0 + 2.6 + 0.3 || t < start
}

/// A pair plays leapfrog: the back one crouches, vaults over the crouched front one, and lands
/// with a squash; two vaults out and two back. The crouch and the landing hold their real time
/// (≥ 0.25 s); the arc scales with the frame rate. Returns (member, x, lift, pose).
fn leapfrog(u_real: f64, t: f64, x0: f32, stop: Option<f64>) -> Vec<(usize, f32, f32, Pose)> {
    let (crouch, arc, land) = (0.4, 3.6, 0.4);
    let d = leap_vault();
    let seq = [(0usize, 0usize, 2usize), (1, 1, 3), (1, 3, 1), (0, 2, 0)];
    // told to stop: finish the vault in progress, then both stand where they landed
    let u = match stop {
        Some(st) => u_real.min(((st / d).floor() + 1.0) * d - 1e-6),
        None => u_real,
    };
    let finished = stop.is_some_and(|st| u_real >= ((st / d).floor() + 1.0) * d);
    let cyc = d * 4.0;
    let uu = u % cyc;
    let k = (uu / d) as usize % 4;
    let v = uu - k as f64 * d;
    let mut pos = [0usize, 1usize];
    for &(who, _, b) in seq.iter().take(k) {
        pos[who] = b;
    }
    let (who, a, b) = seq[k];
    let other = 1 - who;
    let dirn = if b > a { 1 } else { -1 };
    let gap = LEAP_GAP;
    let mut out = vec![];
    if finished {
        // both standing, content (a pleasant still pose)
        let p_end = if finished {
            let mut p2 = pos;
            p2[who] = b;
            p2
        } else {
            pos
        };
        for (w, &pe) in p_end.iter().enumerate() {
            out.push((w, x0 + pe as f32 * gap, 0.0, Pose { face: Some(Face::Happy), arms: Some((140.0, 40.0)), ..Default::default() }));
        }
        return out;
    }
    let xc = x0 + pos[other] as f32 * gap;
    let crouched = v < crouch + arc + land * 0.5;
    out.push((
        other,
        xc,
        0.0,
        Pose { sq: if crouched { 0.55 } else { 0.0 }, face: Some(Face::Happy), arms: Some((110.0, 70.0)), dir: dirn as f32, ..Default::default() },
    ));
    let (xa, xb) = (x0 + a as f32 * gap, x0 + b as f32 * gap);
    if v < crouch {
        out.push((who, xa, 0.0, Pose { sq: 0.35, face: Some(Face::Busy), arms: Some((150.0, 30.0)), dir: dirn as f32, ..Default::default() }));
    } else if v < crouch + arc {
        let sx = ((v - crouch) / arc) as f32;
        let h = 18.0;
        let x = xa + (xb - xa) * sx;
        let y = -h * (std::f32::consts::PI * sx).sin();
        let top = (sx - 0.5).abs() < 0.12;
        out.push((
            who,
            x,
            y,
            Pose {
                sq: if top { 0.0 } else { -0.3 },
                face: Some(Face::Joy),
                arms: Some(if top { (60.0, 120.0) } else { (-60.0, -60.0) }),
                dir: dirn as f32,
                ..Default::default()
            },
        ));
    } else {
        out.push((who, xb, 0.0, Pose { sq: 0.3, face: Some(Face::Joy), arms: Some((-150.0, -30.0)), dir: dirn as f32, ..Default::default() }));
    }
    let _ = t;
    out
}

/// One vault: crouch, arc, landing (s).
fn leap_vault() -> f64 {
    0.4 + 3.6 + 0.4
}

fn leap_settled(start: f64, stop: f64, t: f64) -> bool {
    let d = leap_vault();
    t >= start + (((stop - start) / d).floor() + 1.0) * d + 0.2
}

/// Two idle sessions play tag on one looping path around the crown; the gap between them
/// swells and shrinks, so the chaser catches up and then the other gives chase.
fn bee_tag(t: f64, cx: f32, cy: f32, rx: f32, ry: f32, speed: f32) -> Vec<(f32, f32, i32)> {
    let per = 2.0 * std::f64::consts::PI * (((rx * rx + ry * ry) / 2.0).sqrt() as f64) / speed as f64;
    let mut out = vec![];
    for (i, lag) in [0.0, 1.4 * (2.0 * std::f64::consts::PI * t / 24.0).cos() + 1.6].into_iter().enumerate() {
        let tt = t - lag;
        let a = 2.0 * std::f64::consts::PI * tt / per;
        let x = cx + rx * a.cos() as f32;
        let y = cy + ry * (a.sin() as f32) * 0.6 + 6.0 * ((a * 3.0 + i as f64).sin() as f32);
        let vx = -a.sin();
        out.push((x, y, if vx > 0.0 { 1 } else { -1 }));
    }
    out
}

#[cfg(test)]
mod tests {
    /// The lava jump flies like the dive: one arc (`Arc`) at one pace (`DIVE_V`). For the dive's
    /// own rise and run (and hop) the jump's arc takes the dive's air time; the lava jump's arc
    /// never steps more than a pixel a frame at 16 fps.
    #[test]
    fn the_lava_jump_flies_like_the_dive() {
        let (bx, x0, wl, ry, top_line) = (100.0f32, 116.0f32, 150.0f32, 8.6f32, 148.0f32);
        let d = dive_plan(bx, x0, wl, top_line, top_line, ry);
        let (s, e) = ((bx, top_line - 2.0 * 19.0 - ry - 2.0), (x0 + DIVE_IN, wl + 1.0));
        assert!((Arc::new(s, e, DIVE_PEAK).secs() - d.fly).abs() < 1e-4, "same rise, run and hop: same air time");
        let arc = Arc::new((0.0, 100.0), (70.0, 101.0), JUMP_PEAK);
        assert!((arc.secs() - arc.len / DIVE_V).abs() < 1e-6);
        let n = (arc.secs() * 16.0).ceil() as usize;
        let mut last = arc.at(0.0);
        for i in 1..=n {
            let p = arc.at(i as f32 / n as f32);
            assert!((p.0 - last.0).abs().max((p.1 - last.1).abs()) <= 1.0 + 1e-3, "a step over a pixel at {i}");
            last = p;
        }
        // (it goes high: well over the lake)
        let top = (0..=20).map(|i| arc.at(i as f32 / 20.0).1).fold(f32::MAX, f32::min);
        assert!(top < 100.0 - JUMP_PEAK * 0.8);
    }

    use super::*;

    /// The largest step (px) between frames at `fps` over a minute of `f(t) -> points`.
    fn worst(fps: f32, f: &dyn Fn(f64) -> Vec<(f32, f32)>) -> f32 {
        let mut prev = f(0.0);
        let mut w = 0.0f32;
        for i in 1..(60.0 * fps) as i32 {
            let cur = f(i as f64 / fps as f64);
            for (a, b) in prev.iter().zip(cur.iter()) {
                w = w.max((a.0 - b.0).abs()).max((a.1 - b.1).abs());
            }
            prev = cur;
        }
        w
    }

    #[test]
    fn play_never_moves_more_than_a_pixel_a_frame() {
        for fps in [16.0f32, 30.0, 60.0] {
            let tw = worst(fps, &|t| {
                let mut v = tower(t, t, 100.0, 3, None);
                v.sort_by_key(|o| o.0);
                v.into_iter().map(|o| (o.1, o.2)).collect()
            });
            assert!(tw <= 1.0, "tower {fps}: {tw}");
            let lf = worst(fps, &|t| {
                let mut v = leapfrog(t, t, 100.0, None);
                v.sort_by_key(|o| o.0);
                v.into_iter().map(|o| (o.1, o.2)).collect()
            });
            // a vaulter's slot swaps once a vault: compare each member with itself
            assert!(lf <= 1.0, "leapfrog {fps}: {lf}");
            let bt = worst(fps, &|t| bee_tag(t, 200.0, 80.0, 80.0, 40.0, 8.5).into_iter().map(|o| (o.0, o.1)).collect());
            assert!(bt <= 1.0, "tag {fps}: {bt}");
        }
    }
}
