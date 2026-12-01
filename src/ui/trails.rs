//! v2 trails: bees show the work. A working agent's bee flies what its session is doing (from
//! the kind of its current / last tool call, see `tokens::state::Activity`):
//! - Reading: hovers at a "library" leaf of the tree's crown, bobbing slowly, a page glint;
//! - Writing: shuttles between the crown and its bed, carrying a pollen speck it drops there;
//! - Running: circles low around its bed with a faint motion trail;
//! - Web: flies up to the top of the sky and back;
//! - Delegating: a smaller sister bee hatches and flies alongside until the sub-agent is back;
//! - Thinking: a slow figure-8 over its bed with a soft glow pulse.
//!
//! The pollen basket fills a little with the session's burn rate. Silk threads tie a session's
//! bed post to the sprouts of the runs its processes started (causality).
//!
//! The data tick updates a small memo per session; a frame only evaluates positions (pure
//! functions of time) and draws a few pixels. A change of kind glides from where the bee was
//! drawn last (eased, time-based), so nothing ever jumps.

use super::canvas::Canvas;
use super::color::*;
use crate::tokens::state::Activity;
use crate::tokens::{AgentState, SessTok};
use std::cell::Cell;
use std::f64::consts::TAU;

/// One working (or parked) session's bee.
#[derive(Clone, Debug)]
pub struct Flight {
    pub sid: String,
    pub project: String,
    pub kind: Activity,
    /// scene time the current glide began (a kind change, or coming back to work)
    pub since: f64,
    /// working right now (Waiting / YourTurn sessions are parked: the call bee flies them)
    pub live: bool,
    pub tint: Rgb,
    /// smoothed burn rate, 0..1
    pub burn: f32,
    /// the sister bee: (hatched, gone) in scene time
    pub sister: Option<(f64, Option<f64>)>,
    /// stable phase offset
    pub ph: f64,
    /// where it was drawn last, and where the current glide starts from
    pub last: Cell<(f32, f32)>,
    pub from: Cell<Option<(f32, f32)>>,
    /// the glide's length (s), fixed on its first frame
    pub dur: Cell<f32>,
    /// when the glide's first frame was drawn (a bee handed back by a call bee resumes later)
    pub g0: Cell<f64>,
    /// motion: keeps the drawn point continuous when its path jumps (its slot among the
    /// bed's flights changed, the bed moved, a resize)
    pub glide: Cell<super::motion::Glide>,
}

/// motion: a flight whose session went idle or ended flies home to its bed post and folds away.
#[derive(Clone, Debug)]
pub struct Homing {
    /// the session it flew for (HD draws it as the same bee)
    pub sid: String,
    pub project: String,
    pub tint: Rgb,
    /// its slot (which post), when it left, and its glide (starts where it was drawn last)
    pub k: usize,
    pub t0: f64,
    pub glide: Cell<super::motion::Glide>,
    /// when it reached the post (it then fades)
    pub landed: Cell<Option<f64>>,
}

/// Sessions' flights, plus the silk links (data tick).
#[derive(Default)]
pub struct Trails {
    pub flights: Vec<Flight>,
    /// (session short id, run key, the key of its stem tip in the garden's position memo): a
    /// run whose process carries that session's tag
    pub links: Vec<(String, String, String)>,
    /// the flights' own clock (last scene time, flight time): it runs at 35% while a stage
    /// event plays, like the garden's other ambient motion (speed changes, never position)
    pub clock: Cell<(f64, f64)>,
    /// motion: flights on their way home
    pub homing: Vec<Homing>,
    /// scene time of the last data update (the burn eases per second, whatever the tick)
    upd_t: f64,
}

impl Trails {
    /// Advance the flights' clock to scene time `t` at `rate` (once per frame).
    pub fn advance(&self, t: f64, rate: f32) {
        let (lt, tau) = self.clock.get();
        let tau = if lt == 0.0 && tau == 0.0 { t } else { tau + (t - lt).clamp(0.0, 0.5) * rate as f64 };
        self.clock.set((t, tau));
    }
    /// Flight time at scene time `t` (scene time itself until the clock is advanced).
    fn tau(&self, t: f64) -> f64 {
        let (lt, tau) = self.clock.get();
        if lt == 0.0 && tau == 0.0 { t } else { tau }
    }
}

/// Burn rate (work tokens per minute) that fills the basket.
const BURN_FULL: f32 = 20_000.0;
/// At most this many working bees per bed (the oldest sessions).
pub const MAX_PER_BED: usize = 4;
/// The longest climb of a Web flight (px).
const WEB_CLIMB: f32 = 34.0;
/// A crown farther than this from the bed's work zone is too far for a quick trip: reading
/// and writing use the bed's own leaves instead.
pub const FAR: f32 = 44.0;
const SILK_DARK: Rgb = hex(0x3D3A5C);
const SILK_PALE: Rgb = hex(0xF4F1FF);

/// Where reading bees hover and writing bees fetch from: the crown's near leaves, or the bed's
/// own sprouts' leaves when the crown is too far for a trip of a few seconds.
pub fn pick_leaves(crown: [(f32, f32); 3], near: [(f32, f32); 3], zone: (f32, f32)) -> [(f32, f32); 3] {
    if (crown[0].0 - zone.0).hypot(crown[0].1 - zone.1) > FAR { near } else { crown }
}

/// At most this many silk threads.
pub const MAX_THREADS: usize = 3;

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

/// Does session id `sid` carry short tag `short` (the 6-char prefix processes are tagged with)?
pub fn same_session(sid: &str, short: &str) -> bool {
    !short.is_empty() && sid.starts_with(short)
}

impl Trails {
    /// `when`: unix seconds now; `t`: scene seconds now.
    pub fn update(&mut self, sessions: &[SessTok], when: f64, t: f64) {
        // 35% of the way per second (what one 1 s tick did), at any data rate
        let kb = 1.0 - 0.65f32.powf((t - self.upd_t).clamp(0.0, 1.0) as f32);
        let kb = if self.upd_t == 0.0 { 0.35 } else { kb };
        self.upd_t = t;
        for s in sessions {
            if s.activity == Activity::None {
                continue;
            }
            let alive = matches!(s.state, AgentState::Working | AgentState::Waiting | AgentState::YourTurn);
            let live = s.state == AgentState::Working;
            let target = (s.rate / BURN_FULL).clamp(0.0, 1.0);
            match self.flights.iter_mut().find(|f| f.sid == s.id) {
                Some(f) if alive => {
                    f.burn += (target - f.burn) * kb;
                    f.project.clone_from(&s.project);
                    let back = live && !f.live;
                    if back || (live && f.kind != s.activity) {
                        f.from.set(Some(f.last.get()));
                        f.dur.set(-1.0);
                        f.since = t;
                    }
                    if live {
                        f.kind = s.activity;
                    }
                    f.live = live;
                }
                Some(_) => {}
                None if alive => {
                    let since = t - (when - s.act_since).clamp(0.0, 30.0);
                    // a session that just started leaves its bed post; one we find at
                    // startup is already on its way
                    let fresh = when - s.act_since < 3.0;
                    self.flights.push(Flight {
                        sid: s.id.clone(),
                        project: s.project.clone(),
                        kind: s.activity,
                        since,
                        live,
                        tint: super::tree::agent_tint(&s.agent),
                        burn: target,
                        sister: None,
                        ph: (fnv(&s.id) % 1000) as f64 / 1000.0,
                        last: Cell::new((f32::NAN, f32::NAN)),
                        from: Cell::new(if fresh { Some((f32::INFINITY, 0.0)) } else { None }),
                        dur: Cell::new(-1.0),
                        g0: Cell::new(0.0),
                        glide: Default::default(),
                    });
                }
                None => {}
            }
        }
        let keep = |f: &Flight| sessions.iter().any(|s| s.id == f.sid && matches!(s.state, AgentState::Working | AgentState::Waiting | AgentState::YourTurn));
        // motion: a live bee that is dropped flies home from where it was drawn last
        for f in self.flights.iter().filter(|f| !keep(f) && f.live) {
            let (x, y) = f.last.get();
            if x.is_finite() {
                let k = self.flights.iter().filter(|g| g.project == f.project).position(|g| g.sid == f.sid).unwrap_or(0);
                let g = super::motion::Glide::start_at((x, y), t, f.glide.get().frame());
                self.homing.push(Homing {
                    sid: f.sid.clone(),
                    project: f.project.clone(),
                    tint: f.tint,
                    k,
                    t0: t,
                    glide: Cell::new(g),
                    landed: Cell::new(None),
                });
            }
        }
        self.flights.retain(keep);
        self.homing.retain(|h| t - h.t0 < HOME_MAX && h.landed.get().is_none_or(|l| t - l < HOME_FADE as f64));
        for f in &mut self.flights {
            let out = f.live && f.kind == Activity::Delegating;
            f.sister = match f.sister {
                None if out => Some((t, None)),
                Some((h, None)) if !out => Some((h, Some(t))),
                Some((_, Some(g))) if out && t - g > 0.0 => Some((t, None)),
                Some((_, Some(g))) if t - g > SISTER_FADE as f64 + 0.5 => None,
                x => x,
            };
        }
    }

    /// Live flights of this bed's project.
    pub fn count_live(&self, project: &str) -> usize {
        self.flights.iter().filter(|f| f.project == project).take(MAX_PER_BED).filter(|f| f.live).count()
    }

    /// Where this session's bee was drawn last (the call bees fly out from there).
    pub fn last_of(&self, sid: &str) -> Option<(f32, f32)> {
        self.flights.iter().find(|f| f.sid == sid).map(|f| f.last.get()).filter(|p| p.0.is_finite())
    }
}

/// The places a bed's bees fly to, in scene pixels.
pub struct Spots {
    pub gy: f32,
    pub x0: f32,
    pub x1: f32,
    /// a few of the crown's rim leaves (the "library")
    pub leaves: [(f32, f32); 3],
    /// the top of the open sky (below the HUD pills)
    pub sky_y: f32,
}

impl Spots {
    /// the middle of the bees' work zone: the bed's end nearest the tree (a wide bed's far
    /// end would make every trip to the crown a long one)
    fn cx(&self) -> f32 {
        self.x1 - self.half()
    }
    /// the work zone's centre, a little above the bed
    pub fn zone(&self) -> (f32, f32) {
        (self.cx(), self.gy - 12.0)
    }
    /// half the work zone's width
    fn half(&self) -> f32 {
        ((self.x1 - self.x0) / 2.0).clamp(4.0, 16.0)
    }
    /// bee `k`'s home: the bed's corner post (right, then left)
    pub fn home(&self, k: usize) -> (f32, f32) {
        let x = if k.is_multiple_of(2) { self.x1 - 1.0 } else { self.x0 - 1.0 };
        (x, self.gy - 3.0)
    }
    fn leaf(&self, k: usize) -> (f32, f32) {
        let (x, y) = self.leaves[k % 3];
        (x - 1.0, y - 1.0)
    }
}

fn ease(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}
fn frac(x: f64) -> f64 {
    x - x.floor()
}
fn hs(a: f64) -> f64 {
    frac((a * 12.9898).sin() * 43758.5453)
}

/// The writing shuttle's cycle: (period, phase 0..1, trip number).
fn shuttle(sp: &Spots, k: usize, ph: f64, t: f64) -> (f64, f64, f64) {
    let (lx, ly) = sp.leaf(k);
    let dist = ((lx - sp.cx()).hypot(ly - sp.gy) as f64).max(8.0);
    let period = 2.0 * dist / 5.0 + 2.4;
    let v = t / period + ph;
    (period, frac(v), v.floor())
}
/// Where the shuttle drops its pollen on trip `trip`.
fn drop_at(sp: &Spots, k: usize, trip: f64) -> (f32, f32) {
    let span = (2.0 * sp.half() - 8.0).max(1.0);
    (sp.cx() - sp.half() + 3.0 + (hs(trip + k as f64 * 7.0) as f32 * span).round(), sp.gy - 4.0)
}

/// Bee `k` of a bed doing `kind` at time `t` (left end of its 3-px body). Pure function of time:
/// every kind moves at most ~12 px/s.
pub fn at(kind: Activity, sp: &Spots, k: usize, ph: f64, t: f64) -> (f32, f32) {
    let cx = sp.cx() + (k as f32 - 0.5) * 4.0;
    let tp = t + ph * 11.0;
    match kind {
        Activity::Reading => {
            let (lx, ly) = sp.leaf(k);
            let bob = (tp * TAU / 3.2).sin() as f32;
            let sway = (tp * TAU / 7.5).sin() as f32 * 1.5;
            (lx + sway, ly + 1.0 + bob)
        }
        Activity::Writing => {
            let (_, u, trip) = shuttle(sp, k, ph, t);
            let (lx, ly) = sp.leaf(k);
            let (dx, dy) = drop_at(sp, k, trip);
            let arc = |v: f64| ((std::f64::consts::PI * v).sin() * 4.0) as f32;
            let lerp = |a: (f32, f32), b: (f32, f32), v: f64| (a.0 + (b.0 - a.0) * v as f32, a.1 + (b.1 - a.1) * v as f32 - arc(v));
            if u < 0.12 {
                (lx, ly)
            } else if u < 0.5 {
                lerp((lx, ly), (dx, dy), ease((u - 0.12) / 0.38))
            } else if u < 0.62 {
                (dx, dy)
            } else {
                lerp((dx, dy), (lx, ly), ease((u - 0.62) / 0.38))
            }
        }
        Activity::Running => {
            let rx = (sp.half() - 2.0).clamp(5.0, 14.0);
            let w = (8.0 / rx as f64).min(1.6);
            let a = tp * w + k as f64 * 3.1;
            (sp.cx() - 1.0 + rx * a.cos() as f32, sp.gy - 7.0 + 2.5 * a.sin() as f32)
        }
        Activity::Web => {
            let low = sp.gy - 15.0;
            // up toward the top of the sky, but never a climb longer than a few seconds
            let top = (sp.sky_y.max(low - WEB_CLIMB), cx + 5.0);
            let dist = (low - top.0).max(4.0) as f64;
            let period = 2.0 * dist / 5.0 + 3.0;
            let u = frac(tp / period);
            let y = if u < 0.12 {
                low
            } else if u < 0.5 {
                low + (top.0 - low) * ease((u - 0.12) / 0.38) as f32
            } else if u < 0.62 {
                top.0
            } else {
                top.0 + (low - top.0) * ease((u - 0.62) / 0.38) as f32
            };
            (cx + ((tp * 0.9).sin() as f32) * 1.5, y)
        }
        Activity::Delegating => (cx + (tp * 0.5).sin() as f32 * 5.0, sp.gy - 16.0 + (tp * 1.1).sin() as f32 * 1.5),
        // Thinking (and anything unknown): a slow figure-8 over the bed
        _ => {
            let a = (sp.half() - 3.0).clamp(4.0, 9.0);
            let w = TAU / 9.0;
            (cx - 1.0 + a * (tp * w).sin() as f32, sp.gy - 15.0 + 2.5 * (2.0 * tp * w).sin() as f32)
        }
    }
}

/// Where the flight is now. The glide: the bee rides its new path from the start, with the offset it began at (from
/// where it was drawn last) easing away to nothing, so it moves at most its path's speed plus
/// [`glide_speed`] px/s, so the two together stay under a pixel a frame at 16 fps.
fn place(f: &Flight, sp: &Spots, k: usize, t: f64, tau: f64) -> (f32, f32) {
    let to = at(f.kind, sp, k, f.ph, tau);
    let Some(from) = f.from.get() else { return to };
    if f.dur.get() < 0.0 {
        // first frame of the glide: fix the offset and how long it takes
        let from = if from.0 == f32::INFINITY { sp.home(k) } else { from };
        if !from.0.is_finite() {
            f.from.set(None);
            return to;
        }
        let off = (from.0 - to.0, from.1 - to.1);
        f.from.set(Some(off));
        f.dur.set((off.0.hypot(off.1) / glide_speed(f.kind) + RAMP).clamp(2.0 * RAMP, 30.0));
        // (a glide that began while the bee was hidden, e.g. a call bee flying it back, starts now)
        f.g0.set(t);
    }
    let Some(off) = f.from.get() else { return to };
    let u = ramp((t - f.g0.get()) as f32, f.dur.get());
    if u >= 1.0 {
        f.from.set(None);
        return to;
    }
    (to.0 + off.0 * (1.0 - u), to.1 + off.1 * (1.0 - u))
}
/// Peak extra speed of a glide (px/s).
/// How fast a glide closes the gap (px/s): what the new path's own top speed leaves of 15 px/s.
fn glide_speed(kind: Activity) -> f32 {
    15.0 - match kind {
        Activity::Reading => 2.5,
        Activity::Delegating => 4.5,
        Activity::Running | Activity::Web => 8.5,
        Activity::Writing => 10.5,
        _ => 7.5,
    }
}
/// The glide's ease in and out (s).
const RAMP: f32 = 0.8;
/// Progress 0..1 of a glide `tau` seconds in, lasting `dur`: eased in over `RAMP`, then a
/// steady speed, then eased out over `RAMP` (quicker than a smoothstep at the same top speed).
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

/// motion: a homing bee lands within this (s), then folds away over `HOME_FADE`.
const HOME_MAX: f64 = 10.0;
const HOME_FADE: f32 = 0.8;

const SISTER_HATCH: f32 = 1.6;
const SISTER_FADE: f32 = 1.8;

/// Draw this bed's working bees. `skip(sid)`: a call bee flies this session right now.
pub fn draw_bed(cv: &mut Canvas, tr: &Trails, project: &str, sp: &Spots, t: f64, skip: impl Fn(&str) -> bool) {
    let tau = tr.tau(t);
    for (k, f) in tr.flights.iter().filter(|f| f.project == project).take(MAX_PER_BED).enumerate() {
        if !f.live || skip(&f.sid) {
            continue;
        }
        let frame = super::motion::Frame::new(cv.w, sp.gy as i32);
        let (x, y) = place(f, sp, k, t, tau);
        let mut g = f.glide.get();
        let (x, y) = g.at((x, y), t, frame, super::motion::TOP);
        f.glide.set(g);
        f.last.set((x, y));
        let (x, y) = (x.round(), y.round());
        let settled = f.from.get().is_none();
        if cv.actors.is_some() {
            record_bed(cv, f, sp, k, (x, y), settled, t, tau);
            continue;
        }
        // under the bee, so the bee stays on top
        match f.kind {
            Activity::Running if settled => {
                // a faint motion trail: where it was a moment ago
                for j in 1..=3 {
                    let (px, py) = at(f.kind, sp, k, f.ph, tau - 0.14 * j as f64);
                    cv.pa(px.round() + 1.0, py.round(), WHT, 0.30 - 0.08 * j as f32);
                }
            }
            Activity::Thinking if settled => {
                // a soft glow that breathes (3.6 s), brightness only
                let br = 0.5 + 0.5 * ((t + f.ph * 5.0) * TAU / 3.6).sin() as f32;
                let a = 0.06 + 0.16 * br;
                for (dx, dy) in [(-1.0, 0.0), (3.0, 0.0), (1.0, -2.0), (1.0, 1.0), (0.0, 1.0), (2.0, 1.0)] {
                    cv.pa(x + dx, y + dy, CTR, a);
                }
            }
            Activity::Writing if settled => {
                // the pollen it dropped: falls to the soil, then fades until the next trip
                let (period, u, trip) = shuttle(sp, k, f.ph, tau);
                let (dx, dy) = drop_at(sp, k, trip);
                if u >= 0.5 {
                    let v = ((u - 0.5) / 0.1).min(1.0) as f32;
                    let a = if u < 0.62 { 0.95 } else { 0.95 * (1.0 - ((u - 0.62) / 0.38) as f32) };
                    let soil = sp.gy - 1.0;
                    cv.pa(dx + 1.0, (dy + 1.0 + (soil - dy - 1.0) * v).round(), f.tint, a);
                    let _ = period;
                }
            }
            _ => {}
        }
        // the pollen basket: carried by the writer on its way down; everyone's fills a little
        // with the burn rate
        let carrying = f.kind != Activity::Writing || {
            let (_, u, _) = shuttle(sp, k, f.ph, tau);
            !(0.56..=1.0).contains(&u)
        };
        let basket = if carrying { Some(mix(f.tint, YEL, 0.15 + 0.35 * f.burn)) } else { None };
        super::tree::bee(cv, x, y, true, t, 1.0, basket);
        if carrying && f.burn > 0.45 {
            cv.pa(x + 2.0, y + 1.0, mix(f.tint, HONEY, 0.5), ((f.burn - 0.45) * 1.6).min(0.8));
        }
        if carrying && f.burn > 0.2 {
            // a honey glint on the basket that brightens with the burn (2.8 s breath)
            let g = 0.5 + 0.5 * ((t + f.ph * 3.0) * TAU / 2.8).sin() as f32;
            cv.pa(x + 1.0, y + 1.0, WHITE, 0.25 * f.burn * g);
        }
        match f.kind {
            Activity::Reading if settled => {
                // a page flutter: a tiny glint on the leaf beside it, now and then (every 2.4 s)
                let u = frac((t + f.ph * 7.0) / 2.4);
                if u < 0.35 {
                    let a = (1.0 - (u / 0.35) as f32) * 0.75;
                    let side = if frac((t + f.ph * 7.0) / 4.8) < 0.5 { -1.0 } else { 4.0 };
                    cv.pa(x + side, y - 1.0, WHITE, a);
                }
            }
            Activity::Web if settled => {
                // a twinkle at the top of the sky
                let (lx, ly) = at(f.kind, sp, k, f.ph, tau);
                if (ly - sp.sky_y).abs() < 0.5 {
                    let tw = 0.5 + 0.5 * (t * TAU / 1.2).sin() as f32;
                    cv.pa(lx.round() + 1.0, ly.round() - 2.0, SKYBLUE, 0.4 + 0.4 * tw);
                }
            }
            _ => {}
        }
        // the sister bee: hatches from it, flies alongside, fades once the sub-agent is back
        if let Some((h, gone)) = f.sister {
            let born = ease(((t - h) as f32 / SISTER_HATCH) as f64) as f32;
            let a = born * gone.map(|g| 1.0 - ((t - g) as f32 / SISTER_FADE).clamp(0.0, 1.0)).unwrap_or(1.0);
            if a > 0.0 {
                let (mx, my) = at(Activity::Delegating, sp, k, f.ph, tau - 0.7);
                let (mx, my) = if f.kind == Activity::Delegating { (mx, my) } else { (x, y) };
                let (ox, oy) = (-5.0 * born, -3.0 * born + (t * 1.7).sin() as f32 * 0.8);
                let (sx, sy) = ((mx + ox).round(), (my + oy).round());
                cv.pa(sx, sy, YEL, a);
                cv.pa(sx + 1.0, sy, SHADE, a);
                let flap = (t * 6.0).floor() as i64 % 2 == 0;
                cv.pa(sx + if flap { 0.0 } else { 1.0 }, sy - 1.0, WHT, 0.8 * a);
            }
        }
    }
}

/// HD (beta): a working bee described for the Sky Garden (what `draw_bed` paints, as actors).
#[allow(clippy::too_many_arguments)]
fn record_bed(cv: &mut Canvas, f: &Flight, sp: &Spots, k: usize, (x, y): (f32, f32), settled: bool, t: f64, tau: f64) {
    use super::canvas::Actor;
    let (mut glow, mut glint) = (None, None);
    match f.kind {
        Activity::Running if settled => {
            for j in 1..=3 {
                let (px, py) = at(f.kind, sp, k, f.ph, tau - 0.14 * j as f64);
                cv.record(|| Actor::Speck { x: px.round() + 1.0, y: py.round(), c: WHT, a: 0.30 - 0.08 * j as f32 });
            }
        }
        Activity::Thinking if settled => {
            let br = 0.5 + 0.5 * ((t + f.ph * 5.0) * TAU / 3.6).sin() as f32;
            glow = Some((CTR, 0.06 + 0.16 * br));
        }
        Activity::Writing if settled => {
            let (_, u, trip) = shuttle(sp, k, f.ph, tau);
            let (dx, dy) = drop_at(sp, k, trip);
            if u >= 0.5 {
                let v = ((u - 0.5) / 0.1).min(1.0) as f32;
                let a = if u < 0.62 { 0.95 } else { 0.95 * (1.0 - ((u - 0.62) / 0.38) as f32) };
                let soil = sp.gy - 1.0;
                cv.record(|| Actor::Speck { x: dx + 1.0, y: (dy + 1.0 + (soil - dy - 1.0) * v).round(), c: f.tint, a });
            }
        }
        Activity::Reading if settled => {
            let u = frac((t + f.ph * 7.0) / 2.4);
            if u < 0.35 {
                let side = if frac((t + f.ph * 7.0) / 4.8) < 0.5 { -1.0 } else { 1.0 };
                glint = Some((WHITE, (1.0 - (u / 0.35) as f32) * 0.75, side));
            }
        }
        Activity::Web if settled => {
            let (_, ly) = at(f.kind, sp, k, f.ph, tau);
            if (ly - sp.sky_y).abs() < 0.5 {
                let tw = 0.5 + 0.5 * (t * TAU / 1.2).sin() as f32;
                glint = Some((SKYBLUE, 0.4 + 0.4 * tw, 0.0));
            }
        }
        _ => {}
    }
    let carrying = f.kind != Activity::Writing || {
        let (_, u, _) = shuttle(sp, k, f.ph, tau);
        !(0.56..=1.0).contains(&u)
    };
    let basket = carrying.then(|| mix(f.tint, YEL, 0.15 + 0.35 * f.burn));
    let id = super::motion::key(&[f.sid.as_bytes(), b"bee"]);
    cv.record(|| Actor::Bee { id, x, y, bob: 0.0, face: 0.0, fly: true, small: false, a: 1.0, basket, lamp: None, glint, glow });
    if let Some((h, gone)) = f.sister {
        let born = ease(((t - h) as f32 / SISTER_HATCH) as f64) as f32;
        let a = born * gone.map(|g| 1.0 - ((t - g) as f32 / SISTER_FADE).clamp(0.0, 1.0)).unwrap_or(1.0);
        if a > 0.0 {
            let (mx, my) = at(Activity::Delegating, sp, k, f.ph, tau - 0.7);
            let (mx, my) = if f.kind == Activity::Delegating { (mx, my) } else { (x, y) };
            let (ox, oy) = (-5.0 * born, -3.0 * born + (t * 1.7).sin() as f32 * 0.8);
            let id = super::motion::key(&[f.sid.as_bytes(), b"sister"]);
            cv.record(|| Actor::Bee {
                id,
                x: mx + ox,
                y: my + oy,
                bob: 0.0,
                face: 0.0,
                fly: true,
                small: true,
                a,
                basket: None,
                lamp: None,
                glint: None,
                glow: None,
            });
        }
    }
}

/// motion: this bed's homing bees (call after `draw_bed`).
pub fn draw_homing(cv: &mut Canvas, tr: &Trails, project: &str, sp: &Spots, t: f64) {
    let frame = super::motion::Frame::new(cv.w, sp.gy as i32);
    for h in tr.homing.iter().filter(|h| h.project == project) {
        let mut g = h.glide.get();
        let (x, y) = g.at(sp.home(h.k), t, frame, 0.0);
        h.glide.set(g);
        if g.settled() && h.landed.get().is_none() {
            h.landed.set(Some(t));
        }
        let a = h.landed.get().map(|l| 1.0 - super::motion::ease((t - l) as f32 / HOME_FADE)).unwrap_or(1.0);
        if a > 0.0 {
            let basket = Some(mix(h.tint, YEL, 0.15));
            let id = super::motion::key(&[h.sid.as_bytes(), b"bee"]);
            let fly = h.landed.get().is_none();
            if cv.record(|| super::canvas::Actor::Bee { id, x, y, bob: 0.0, face: 0.0, fly, small: false, a, basket, lamp: None, glint: None, glow: None }) {
                continue;
            }
            super::tree::bee(cv, x.round(), y.round(), fly, t, a, basket);
        }
    }
}

/// One faint silk thread (catenary) from `a` to `b`, catching the light now and then (a glint
/// that slides along it every ~9 s; deterministic). `seed`: a stable per-thread phase.
pub fn silk(cv: &mut Canvas, a: (f32, f32), b: (f32, f32), seed: f64, t: f64) {
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    if len < 3.0 {
        return;
    }
    let sag = 2.0 + len * 0.07;
    let c: f32 = 1.3;
    let ch = c.cosh();
    let n = (len * 1.4) as i32 + 2;
    // the glint's centre along the thread (−0.3..1.3 over 9 s, then off)
    let g = (frac(t / 9.0 + seed) * 2.6 - 0.3) as f32;
    let mut prev = (i32::MIN, i32::MIN);
    for i in 0..=n {
        let s = i as f32 / n as f32;
        let x = a.0 + (b.0 - a.0) * s;
        let lin = a.1 + (b.1 - a.1) * s;
        let dip = (ch - (c * (2.0 * s - 1.0)).cosh()) / (ch - 1.0);
        let y = lin + sag * dip;
        let p = (x.round() as i32, y.round() as i32);
        if p == prev {
            continue;
        }
        prev = p;
        let d = (s - g) / 0.07;
        let shine = 0.5 * (-d * d).exp();
        // a 1-px line in contrast with what is behind it: a shade darker against a bright day
        // sky, a pale strand against the night; the glint is always light
        let bg = cv.get(p.0, p.1);
        let lum = 0.2126 * bg[0] + 0.7152 * bg[1] + 0.0722 * bg[2];
        let line = if lum > 0.42 { mix(bg, SILK_DARK, 0.36) } else { mix(bg, SILK_PALE, 0.38) };
        cv.p(p.0 as f32, p.1 as f32, mix(line, WHITE, shine));
    }
}

/// Which runs each session started: runs whose process (`Run.pid`) carries a session's tag;
/// failing that, the running runs of a project whose tagged processes all belong to one
/// session. At most `MAX_THREADS` links, a session's own run first.
/// `procs`: (pid, session short id) of tagged processes per project; `runs`: (project, run key,
/// pid, running).
pub fn links<'a>(procs: &[(&'a str, i32, &'a str)], runs: &[(&'a str, &'a str, Option<i32>, bool)]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for &(proj, key, pid, _) in runs {
        if let Some(p) = pid
            && let Some(&(_, _, s)) = procs.iter().find(|q| q.0 == proj && q.1 == p)
            && out.len() < MAX_THREADS
        {
            out.push((s.to_string(), key.to_string()));
        }
    }
    for &(proj, key, pid, running) in runs {
        if pid.is_some() || !running || out.len() >= MAX_THREADS || out.iter().any(|l| l.1 == key) {
            continue;
        }
        let mut tags = procs.iter().filter(|q| q.0 == proj).map(|q| q.2);
        if let Some(first) = tags.next()
            && tags.all(|s| s == first)
        {
            out.push((first.to_string(), key.to_string()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sp() -> Spots {
        Spots { gy: 60.0, x0: 10.0, x1: 60.0, leaves: [(140.0, 14.0), (150.0, 12.0), (160.0, 16.0)], sky_y: 6.0 }
    }
    fn sess(id: &str, st: AgentState, a: Activity) -> SessTok {
        SessTok { id: id.into(), project: "demo-lab".into(), agent: "claude".into(), state: st, activity: a, rate: 10_000.0, ..Default::default() }
    }
    #[test]
    fn every_kind_moves_at_most_a_pixel_a_frame() {
        let s = sp();
        for kind in [Activity::Thinking, Activity::Reading, Activity::Writing, Activity::Running, Activity::Web, Activity::Delegating] {
            for k in 0..2 {
                let mut prev = at(kind, &s, k, 0.3, 0.0);
                for i in 1..(16 * 60) {
                    let p = at(kind, &s, k, 0.3, i as f64 / 16.0);
                    let d = (p.0 - prev.0).abs().max((p.1 - prev.1).abs());
                    assert!(d * 16.0 <= 15.5 - glide_speed(kind), "{kind:?} k{k} frame {i}: {d}");
                    prev = p;
                }
            }
        }
    }
    #[test]
    fn kind_changes_glide_without_jumps() {
        let s = sp();
        let mut tr = Trails::default();
        let mut a = sess("a3f9c1d2", AgentState::Working, Activity::Reading);
        tr.update(std::slice::from_ref(&a), 1000.0, 100.0);
        let mut cv = Canvas::new(200, 70);
        let mut prev: Option<(f32, f32)> = None;
        let script = [
            (0, Activity::Reading),
            (40, Activity::Writing),
            (90, Activity::Running),
            (150, Activity::Web),
            (220, Activity::Delegating),
            (300, Activity::Thinking),
            (350, Activity::Reading),
        ];
        for i in 0..(16 * 400) {
            let t = 100.0 + i as f64 / 16.0;
            if i % 16 == 0 {
                let sec = i / 16;
                if let Some(&(_, k)) = script.iter().rev().find(|(at, _)| *at <= sec) {
                    a.activity = k;
                }
                tr.update(std::slice::from_ref(&a), 1000.0 + sec as f64, t);
            }
            draw_bed(&mut cv, &tr, "demo-lab", &s, t, |_| false);
            let p = tr.last_of("a3f9c1d2").unwrap();
            if let Some(q) = prev {
                let d = (p.0 - q.0).abs().max((p.1 - q.1).abs());
                assert!(d <= 1.0, "frame {i}: {d} ({q:?} -> {p:?})");
            }
            prev = Some(p);
        }
    }
    #[test]
    fn far_crown_uses_the_beds_own_leaves_and_web_climbs_are_short() {
        let crown = [(150.0, 4.0), (156.0, 3.0), (162.0, 4.0)];
        let near = [(52.0, 42.0), (40.0, 42.0), (30.0, 42.0)];
        assert_eq!(pick_leaves(crown, near, (50.0, 48.0)), near);
        assert_eq!(pick_leaves(crown, near, (140.0, 20.0)), crown);
        // a tall garden: the web flight turns back well before the sky's top
        let s = Spots { gy: 200.0, x0: 10.0, x1: 60.0, leaves: near.map(|p| (p.0, p.1 + 140.0)), sky_y: 6.0 };
        let top = (0..400).map(|i| at(Activity::Web, &s, 0, 0.0, i as f64 / 16.0).1).fold(f32::MAX, f32::min);
        assert!(top >= 200.0 - 15.0 - WEB_CLIMB - 0.01, "{top}");
        // and with near leaves, a writing trip takes a few seconds
        let (period, _, _) = shuttle(&s, 0, 0.0, 0.0);
        assert!(period < 12.0, "{period}");
    }
    #[test]
    fn ducking_slows_the_flights_without_a_jump() {
        let s = sp();
        let mut tr = Trails::default();
        tr.update(&[sess("a", AgentState::Working, Activity::Running)], 0.0, 0.0);
        let mut cv = Canvas::new(200, 70);
        let mut prev: Option<(f32, f32)> = None;
        for i in 0..(16 * 20) {
            let t = 1.0 + i as f64 / 16.0;
            // a stage event from 5 s to 9 s: the duck ramps in and out over 0.25 s
            let duck = (((t - 5.0) / 0.25).clamp(0.0, 1.0) * ((9.0 - t) / 0.25).clamp(0.0, 1.0)) as f32;
            tr.advance(t, 1.0 - 0.65 * duck);
            draw_bed(&mut cv, &tr, "demo-lab", &s, t, |_| false);
            let p = tr.last_of("a").unwrap();
            if let Some(q) = prev {
                let d = (p.0 - q.0).abs().max((p.1 - q.1).abs());
                assert!(d <= 1.0, "frame {i}: {d}");
                if (6.0..8.0).contains(&t) {
                    assert!(d <= 0.4, "ducked frame {i}: {d}");
                }
            }
            prev = Some(p);
        }
        assert!((tr.tau(21.0) - 21.0).abs() > 2.0);
    }
    #[test]
    fn hands_over_to_the_call_bee_and_back_at_the_same_pixel() {
        let s = sp();
        let mut tr = Trails::default();
        let mut a = sess("a3f9c1d2", AgentState::Working, Activity::Running);
        let mut cv = Canvas::new(200, 70);
        tr.update(std::slice::from_ref(&a), 0.0, 0.0);
        for i in 0..32 {
            draw_bed(&mut cv, &tr, "demo-lab", &s, i as f64 / 16.0, |_| false);
        }
        let parked = tr.last_of("a3f9c1d2").unwrap();
        // waiting: the call bee flies it (not drawn here); it stays where it left off
        a.state = AgentState::Waiting;
        tr.update(std::slice::from_ref(&a), 2.0, 2.0);
        draw_bed(&mut cv, &tr, "demo-lab", &s, 2.5, |_| false);
        assert_eq!(tr.last_of("a3f9c1d2").unwrap(), parked);
        // working again, but the call bee is still flying back for a while
        a.state = AgentState::Working;
        tr.update(std::slice::from_ref(&a), 10.0, 10.0);
        draw_bed(&mut cv, &tr, "demo-lab", &s, 12.0, |_| true);
        assert_eq!(tr.last_of("a3f9c1d2").unwrap(), parked);
        // it takes over exactly where the call bee left it, then glides on
        draw_bed(&mut cv, &tr, "demo-lab", &s, 19.0, |_| false);
        let p = tr.last_of("a3f9c1d2").unwrap();
        assert!((p.0 - parked.0).abs() < 1e-3 && (p.1 - parked.1).abs() < 1e-3, "{p:?} vs {parked:?}");
    }
    #[test]
    fn sister_hatches_and_fades() {
        let mut tr = Trails::default();
        let mut a = sess("s1", AgentState::Working, Activity::Thinking);
        tr.update(std::slice::from_ref(&a), 0.0, 0.0);
        assert!(tr.flights[0].sister.is_none());
        a.activity = Activity::Delegating;
        tr.update(std::slice::from_ref(&a), 1.0, 1.0);
        assert_eq!(tr.flights[0].sister, Some((1.0, None)));
        a.activity = Activity::Writing;
        tr.update(std::slice::from_ref(&a), 9.0, 9.0);
        assert_eq!(tr.flights[0].sister, Some((1.0, Some(9.0))));
        tr.update(std::slice::from_ref(&a), 20.0, 20.0);
        assert!(tr.flights[0].sister.is_none());
        // waiting parks it (not live); idle removes it
        a.state = AgentState::Waiting;
        tr.update(std::slice::from_ref(&a), 21.0, 21.0);
        assert!(!tr.flights[0].live);
        a.state = AgentState::Idle;
        tr.update(std::slice::from_ref(&a), 22.0, 22.0);
        assert!(tr.flights.is_empty());
    }
    #[test]
    fn silk_links_match_pid_then_project() {
        let procs = [("demo-lab", 4242, "a3f9c1"), ("demo-lab", 4243, "a3f9c1"), ("other", 77, "7be204"), ("other", 78, "c0ffee")];
        let runs = [
            ("demo-lab", "demo/lr3 s0", Some(4242), true),
            ("demo-lab", "demo/lr3 s1", Some(999), true),
            ("demo-lab", "demo/lr4 s0", None, true),
            ("demo-lab", "demo/lr4 s1", None, false),
            ("other", "demo/x", None, true),
        ];
        let l = links(&procs, &runs);
        // by pid, then the project's single session for a pid-less running run; never a run
        // with an untagged pid, a finished run, or a project with two sessions' processes
        assert_eq!(l, vec![("a3f9c1".to_string(), "demo/lr3 s0".to_string()), ("a3f9c1".to_string(), "demo/lr4 s0".to_string())]);
        assert!(links(&[], &runs).is_empty());
        assert!(same_session("a3f9c1d2-0000", "a3f9c1") && !same_session("a3f9c1", ""));
        // capped
        let many: Vec<(&str, &str, Option<i32>, bool)> = ["a", "b", "c", "d", "e"].iter().map(|k| ("demo-lab", *k, Some(4242), true)).collect();
        assert_eq!(links(&procs, &many).len(), MAX_THREADS);
    }
}
