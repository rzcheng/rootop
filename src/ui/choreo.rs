//! The choreographer: turns raw tree/sky triggers into what actually plays, so the garden never
//! looks messy when several things happen at once.
//!
//! 1. STAGE: at most one tier-A event at a time, with a 0.3 s breath between them. Waiting A events
//!    queue by priority, then age. A second trigger of a waiting kind merges into it (count + 1).
//! 2. Alarms (storms) preempt a running non-alarm A event (it fast-forwards to its end state over
//!    `CUT` s, continuously; the Seedwyrm instead keeps flying and fades into the sky) and hold
//!    new B events while they play.
//! 3. CHANNELS: a tier-B event plays at once if its channel is free, the stage event isn't using
//!    that channel and fewer than 2 B events are running; otherwise it waits (merging).
//! 4. COOLDOWN: a trigger inside its kind's cooldown is absorbed: the end state just appears.
//! 5. DOWNGRADE: anything still waiting after 4 s drops to its end state, so the picture never
//!    lags the data by more than 4 s.
//! 6. DUCK: while a stage event plays, ambient motion elsewhere runs at 35%.
//! 7. BUDGET: 30-fps plays are counted; past 300 burst frames in a rolling minute, new plays run
//!    at the app's ambient frame rate (`fps` in the config) instead (none are dropped).
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    StormMem,
    StormDisk,
    Pressure,
    Wyrm,
    Freed,
    Milestone,
    SwapOut,
    SwapIn,
    BigFile,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane {
    Sky,
    Crown,
    Rim,
    Trunk,
    Roots,
}

pub struct Spec {
    pub stage: bool,
    pub lanes: &'static [Lane],
    pub dur: f64,
    pub cooldown: f64,
    pub prio: u8,
    /// 30 (a burst) or `AMBIENT`
    pub fps: u8,
}

/// Plays at the app's ambient frame rate (`fps` in the config), not as a 30-fps burst. Also
/// the `fps` of a play that never ran (absorbed or downgraded).
pub const AMBIENT: u8 = 0;

impl Kind {
    pub const ALL: [Kind; 9] =
        [Kind::StormMem, Kind::StormDisk, Kind::Pressure, Kind::Wyrm, Kind::Freed, Kind::Milestone, Kind::SwapOut, Kind::SwapIn, Kind::BigFile];
    pub fn spec(self) -> Spec {
        use Lane::*;
        let (stage, lanes, dur, cooldown, prio, fps): (bool, &'static [Lane], f64, f64, u8, u8) = match self {
            Kind::StormMem => (true, &[Sky, Roots], 2.0, 60.0, 1, 30),
            Kind::StormDisk => (true, &[Sky, Crown], 2.0, 120.0, 2, 30),
            Kind::Pressure => (true, &[Roots], 1.5, 30.0, 3, 30),
            Kind::Wyrm => (true, &[Sky], 6.0, 90.0, 4, AMBIENT),
            Kind::Freed => (true, &[Crown], 1.5, 60.0, 5, 30),
            Kind::Milestone => (true, &[Rim], 1.5, 20.0, 6, 30),
            Kind::SwapOut | Kind::SwapIn => (false, &[Trunk], 1.2, 20.0, 8, 30),
            Kind::BigFile => (false, &[Crown], 1.0, 30.0, 9, 30),
        };
        Spec { stage, lanes, dur, cooldown, prio, fps }
    }
    /// The event names used by `--scene --event` and the docs.
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "storm_mem" => Kind::StormMem,
            "storm_disk" => Kind::StormDisk,
            "pressure" => Kind::Pressure,
            "wyrm" => Kind::Wyrm,
            "freed" => Kind::Freed,
            "milestone" => Kind::Milestone,
            "swap_out" => Kind::SwapOut,
            "swap_in" => Kind::SwapIn,
            "bigfile" => Kind::BigFile,
            _ => return None,
        })
    }
    fn idx(self) -> usize {
        Kind::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }
    fn storm(self) -> bool {
        matches!(self, Kind::StormMem | Kind::StormDisk)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fate {
    Played,
    Queued,
    Cut,
    Absorbed,
    Downgraded,
}

/// One scheduled event. `args` carries merged payloads (e.g. the bed x of each finished run).
#[derive(Clone, Debug)]
pub struct Play {
    pub kind: Kind,
    pub start: f64,
    pub end: f64,
    pub fate: Fate,
    #[cfg_attr(not(test), allow(dead_code))]
    pub count: u32,
    pub fps: u8,
    pub args: Vec<f32>,
    /// motion: when it was cut, and its progress then (it eases on to its end from there)
    pub cut: Option<(f64, f32)>,
    /// the Seedwyrm's look for this flight (it takes turns)
    pub look: u8,
    /// when it stops holding the stage (the Seedwyrm's long glide frees it early)
    pub release: f64,
}

/// (kind, progress 0..1, payloads) of an event playing this frame
pub type Playing<'a> = (Kind, f32, &'a [f32]);

#[derive(Clone, Debug)]
struct Wait {
    kind: Kind,
    trig: f64,
    count: u32,
    args: Vec<f32>,
}

const GAP: f64 = 0.3;
/// motion: how long a cut act takes to reach its end state (s)
pub const CUT: f64 = 0.5;
const WAIT_MAX: f64 = 4.0;
const BUDGET: f32 = 300.0;
/// how long the Seedwyrm holds the stage (s): its exit from the crown
pub const RELEASE: f64 = 2.5;

#[derive(Default)]
pub struct Choreo {
    pending: Vec<(f64, Kind, Option<f32>)>,
    wait_a: Vec<Wait>,
    wait_b: Vec<Wait>,
    last: [Option<f64>; 9],
    stage: Option<Play>,
    stage_free_at: f64,
    running_b: Vec<Play>,
    burst: VecDeque<(f64, f32)>,
    /// every play and its fate (tests); trimmed to the last minute when live
    pub log: Vec<Play>,
    keep_log: bool,
    /// Seedwyrm flights that have left the stage and glide on
    after: Vec<Play>,
    /// how long the next Seedwyrm flight takes (the garden sets it from the layout; 6 s if unset)
    pub wyrm_dur: Option<f64>,
    /// flights so far: each wears the next look
    pub wyrm_n: u32,
}

impl Choreo {
    pub fn new() -> Self {
        Self::default()
    }
    #[cfg(test)]
    /// A recording choreographer (unit tests, renders): keeps every play in `log`.
    pub fn recording() -> Self {
        Choreo { keep_log: true, ..Default::default() }
    }
    pub fn trigger(&mut self, kind: Kind, t: f64, arg: Option<f32>) {
        // nothing draws while the garden is off screen: old triggers would only downgrade
        self.pending.retain(|p| t - p.0 < 10.0);
        self.pending.push((t, kind, arg));
    }
    fn fps_for(&mut self, k: Kind, t: f64) -> u8 {
        let sp = k.spec();
        if sp.fps != 30 {
            self.burst.push_back((t, 0.0));
            return sp.fps;
        }
        let frames = (sp.dur * 30.0) as f32;
        let used: f32 = self.burst.iter().filter(|(b, _)| t - b < 60.0).map(|x| x.1).sum();
        if used + frames > BUDGET {
            self.burst.push_back((t, 0.0));
            AMBIENT
        } else {
            self.burst.push_back((t, frames));
            30
        }
    }

    /// Advance to time `t`. Returns the seconds of 30-fps motion each newly started play needs.
    pub fn step(&mut self, t: f64) -> Vec<f64> {
        let mut started = vec![];
        while self.burst.front().map(|b| t - b.0 > 60.0).unwrap_or(false) {
            self.burst.pop_front();
        }
        // arrivals
        self.pending.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut i = 0;
        while i < self.pending.len() {
            if self.pending[i].0 > t + 1e-9 {
                i += 1;
                continue;
            }
            let (tt, k, arg) = self.pending.remove(i);
            let sp = k.spec();
            if let Some(l) = self.last[k.idx()]
                && tt - l < sp.cooldown
            {
                self.record(Play {
                    kind: k,
                    start: tt,
                    end: tt,
                    fate: Fate::Absorbed,
                    count: 1,
                    fps: AMBIENT,
                    args: arg.into_iter().collect(),
                    cut: None,
                    look: 0,
                    release: tt,
                });
                continue;
            }
            let q = if sp.stage { &mut self.wait_a } else { &mut self.wait_b };
            if let Some(w) = q.iter_mut().find(|w| w.kind == k) {
                w.count += 1;
                w.args.extend(arg);
                continue;
            }
            q.push(Wait { kind: k, trig: tt, count: 1, args: arg.into_iter().collect() });
            if k.storm()
                && let Some(st) = self.stage.as_mut()
                && !st.kind.storm()
            {
                let u = (((t - st.start) / (st.end - st.start).max(1e-6)) as f32).clamp(0.0, 1.0);
                st.cut = Some((t, u));
                st.end = t + CUT;
                st.fate = Fate::Cut;
                self.stage_free_at = st.end;
            }
            if k.storm() {
                for p in self.after.iter_mut().filter(|p| p.cut.is_none()) {
                    p.cut = Some((t, (((t - p.start) / (p.end - p.start).max(1e-6)) as f32).clamp(0.0, 1.0)));
                    p.end = t + CUT;
                }
            }
        }
        // retire (a Seedwyrm past its release leaves the stage and glides on)
        if let Some(st) = &self.stage
            && t >= st.end - 1e-9
        {
            self.stage_free_at = st.end + GAP;
            self.stage = None;
        } else if let Some(st) = &self.stage
            && t >= st.release - 1e-9
        {
            self.stage_free_at = t + GAP;
            if let Some(p) = self.stage.take() {
                self.after.push(p);
            }
        }
        self.after.retain(|p| p.end > t + 1e-9);
        self.running_b.retain(|p| p.end > t + 1e-9);
        // downgrade stale waits
        let mut stale = vec![];
        for q in [&mut self.wait_a, &mut self.wait_b] {
            q.retain(|w| {
                if t - w.trig > WAIT_MAX + 1e-9 {
                    stale.push(w.clone());
                    false
                } else {
                    true
                }
            });
        }
        for w in stale {
            self.record(Play {
                kind: w.kind,
                start: t,
                end: t,
                fate: Fate::Downgraded,
                count: w.count,
                fps: AMBIENT,
                args: w.args,
                cut: None,
                look: 0,
                release: t,
            });
        }
        // start the stage
        if self.stage.is_none() && !self.wait_a.is_empty() && t >= self.stage_free_at - 1e-9 {
            self.wait_a.sort_by(|a, b| a.kind.spec().prio.cmp(&b.kind.spec().prio).then(a.trig.total_cmp(&b.trig)));
            let w = self.wait_a.remove(0);
            let fps = self.fps_for(w.kind, t);
            let mut dur = w.kind.spec().dur;
            let (mut look, mut release) = (0, t + dur);
            if w.kind == Kind::Wyrm {
                // its glide takes as long as the sky is wide (under a pixel a frame); it holds
                // the stage only while it slips out of the crown, then glides on alongside
                dur = self.wyrm_dur.unwrap_or(dur);
                look = crate::ui::sky::forced_look().unwrap_or((self.wyrm_n % crate::ui::sky::N_LOOKS as u32) as u8);
                self.wyrm_n = self.wyrm_n.wrapping_add(1);
                release = t + RELEASE.min(dur);
            }
            let p = Play {
                kind: w.kind,
                start: t,
                end: t + dur,
                fate: if w.trig >= t - 1e-9 { Fate::Played } else { Fate::Queued },
                count: w.count,
                fps,
                args: w.args,
                cut: None,
                look,
                release,
            };
            if fps == 30 {
                started.push(dur);
            }
            self.last[w.kind.idx()] = Some(t);
            self.stage = Some(p);
        }
        // start channel events
        let alarm = self.stage.as_ref().map(|s| s.kind.storm()).unwrap_or(false);
        let mut k = 0;
        while k < self.wait_b.len() {
            let kind = self.wait_b[k].kind;
            let lane = kind.spec().lanes[0];
            let busy = alarm
                || self.running_b.len() >= 2
                || self.running_b.iter().any(|p| p.kind.spec().lanes.contains(&lane))
                || self.stage.as_ref().map(|s| s.kind.spec().lanes.contains(&lane)).unwrap_or(false);
            if busy {
                k += 1;
                continue;
            }
            let w = self.wait_b.remove(k);
            let fps = self.fps_for(kind, t);
            let dur = kind.spec().dur;
            let p = Play {
                kind,
                start: t,
                end: t + dur,
                fate: if w.trig >= t - 1e-9 { Fate::Played } else { Fate::Queued },
                count: w.count,
                fps,
                args: w.args,
                cut: None,
                look: 0,
                release: t + dur,
            };
            if fps == 30 {
                started.push(dur);
            }
            self.last[kind.idx()] = Some(t);
            self.running_b.push(p);
        }
        if self.keep_log {
            if let Some(s) = &self.stage
                && !self.log.iter().any(|p| p.kind == s.kind && p.start == s.start)
            {
                self.log.push(s.clone());
            }
            for p in &self.running_b {
                if !self.log.iter().any(|q| q.kind == p.kind && q.start == p.start) {
                    self.log.push(p.clone());
                }
            }
            // a cut stage keeps its shortened end
            if let Some(s) = &self.stage
                && let Some(q) = self.log.iter_mut().find(|q| q.kind == s.kind && q.start == s.start)
            {
                q.end = s.end;
                q.fate = s.fate;
            }
        }
        started
    }

    fn record(&mut self, p: Play) {
        if self.keep_log {
            self.log.push(p);
        }
    }

    /// Everything playing at `t`: (kind, progress 0..1, payloads), plus the duck level 0..1.
    pub fn active(&self, t: f64) -> (Vec<Playing<'_>>, f32) {
        let mut out = vec![];
        let mut duck = 0.0f32;
        for p in self.stage.iter().chain(self.running_b.iter()).chain(self.after.iter()) {
            if p.start <= t && t < p.end {
                let dur = if p.kind == Kind::Wyrm { planned(p) } else { p.kind.spec().dur };
                let mut u = (((t - p.start) / dur) as f32).min(1.0);
                if let Some((c0, cu)) = p.cut
                    && p.kind != Kind::Wyrm
                {
                    // fast-forward to the end state, continuously
                    let k = smooth_in((t - c0) * 0.25 / CUT);
                    u = cu + (1.0 - cu) * k;
                }
                out.push((p.kind, u, p.args.as_slice()));
                if p.kind.spec().stage && t < p.release {
                    duck = duck.max(smooth_in(t - p.start) * smooth_in(p.end - t));
                }
            }
        }
        (out, duck)
    }

    /// motion: how visible a cut play still is (1 until cut, then down to 0 over `CUT`): the
    /// Seedwyrm fades into the sky instead of jumping to the end of its flight.
    pub fn vis(&self, k: Kind, t: f64) -> f32 {
        self.stage
            .iter()
            .chain(self.running_b.iter())
            .chain(self.after.iter())
            .find(|p| p.kind == k && p.start <= t && t < p.end)
            .and_then(|p| p.cut)
            .map(|(c0, _)| 1.0 - smooth_in((t - c0) * 0.25 / CUT))
            .unwrap_or(1.0)
    }

    /// Is a 30-fps play running (the app keeps burst frames on while it is)?
    pub fn bursting(&self, t: f64) -> bool {
        self.stage.iter().chain(self.running_b.iter()).any(|p| p.fps == 30 && p.start <= t && t < p.end)
    }

    /// The Seedwyrm in flight at `t`: (progress 0..1, flight length s, look, how visible, the
    /// bed x of each seed it carries).
    pub fn flight(&self, t: f64) -> Option<(f32, f32, u8, f32, &[f32])> {
        let p = self.stage.iter().chain(self.after.iter()).find(|p| p.kind == Kind::Wyrm && p.start <= t && t < p.end)?;
        let dur = planned(p);
        Some((((t - p.start) / dur) as f32, dur as f32, p.look, self.vis(Kind::Wyrm, t), p.args.as_slice()))
    }
}

/// A Seedwyrm flight's planned length: a cut flight keeps its pace (it flies on while it fades).
fn planned(p: &Play) -> f64 {
    match p.cut {
        Some((c0, cu)) => ((c0 - p.start) / cu.max(1e-3) as f64).max(1e-3),
        None => p.end - p.start,
    }
}

fn smooth_in(x: f64) -> f32 {
    let k = (x / 0.25).clamp(0.0, 1.0) as f32;
    k * k * (3.0 - 2.0 * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(trigs: &[(f64, Kind)], t_end: f64) -> Choreo {
        let mut c = Choreo::recording();
        for &(t, k) in trigs {
            c.trigger(k, t, None);
        }
        let mut t = 0.0;
        while t <= t_end + 1e-9 {
            c.step(t);
            t = ((t + 0.05) * 1e4).round() / 1e4;
        }
        c
    }
    fn find(c: &Choreo, k: Kind, n: usize) -> &Play {
        c.log.iter().filter(|p| p.kind == k).nth(n).expect("play")
    }
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    /// The worked example (choreography.png): five triggers inside 3 s, plus a second big file.
    #[test]
    fn five_triggers_in_three_seconds() {
        let c =
            run(&[(0.0, Kind::SwapOut), (0.5, Kind::Milestone), (1.1, Kind::BigFile), (1.6, Kind::Pressure), (2.4, Kind::Wyrm), (2.8, Kind::BigFile)], 12.0);
        let so = find(&c, Kind::SwapOut, 0);
        assert!(near(so.start, 0.0) && so.fate == Fate::Played);
        let ms = find(&c, Kind::Milestone, 0);
        assert!(near(ms.start, 0.5) && near(ms.end, 2.0));
        let bf = find(&c, Kind::BigFile, 0);
        assert!(near(bf.start, 1.1) && bf.fate == Fate::Played);
        let pr = find(&c, Kind::Pressure, 0);
        assert!(near(pr.start, 2.3), "pressure waits for the 0.3 s breath: {}", pr.start);
        assert_eq!(pr.fate, Fate::Queued);
        let wy = find(&c, Kind::Wyrm, 0);
        assert!(near(wy.start, 4.1), "wyrm after pressure + breath: {}", wy.start);
        assert!(near(wy.end, 10.1));
        assert_eq!(wy.fps, AMBIENT);
        let bf2 = find(&c, Kind::BigFile, 1);
        assert_eq!(bf2.fate, Fate::Absorbed);
        // never two stage events at once
        let stages: Vec<&Play> = c.log.iter().filter(|p| p.kind.spec().stage && p.end > p.start).collect();
        for a in &stages {
            for b in &stages {
                if a.start < b.start {
                    assert!(a.end + GAP - 1e-6 <= b.start);
                }
            }
        }
        // burst frames: milestone 45 + pressure 45 + swap 36 + big file 30 = 156, the wyrm at the ambient rate
        let used: f32 = c.burst.iter().map(|b| b.1).sum();
        assert_eq!(used, 156.0);
    }

    #[test]
    fn stale_waits_downgrade_and_alarms_preempt() {
        // a storm, a pressure spike and space freed hold the stage for over 4 s: the milestone
        // waiting behind them drops to its end state
        let c = run(&[(0.0, Kind::StormDisk), (0.05, Kind::Pressure), (0.1, Kind::Freed), (0.2, Kind::Milestone)], 8.0);
        assert_eq!(find(&c, Kind::Milestone, 0).fate, Fate::Downgraded);
        // the Seedwyrm holds the stage only while it leaves the crown: a milestone plays after
        let c = run(&[(0.0, Kind::Wyrm), (0.5, Kind::Milestone)], 8.0);
        let ms = find(&c, Kind::Milestone, 0);
        assert_eq!(ms.fate, Fate::Queued);
        assert!(near(ms.start, RELEASE + GAP), "milestone at {}", ms.start);
        // a storm cuts the running wyrm
        let c = run(&[(0.0, Kind::Wyrm), (1.0, Kind::StormMem)], 5.0);
        let wy = find(&c, Kind::Wyrm, 0);
        assert_eq!(wy.fate, Fate::Cut);
        assert!(near(wy.end, 1.0 + CUT));
        assert!(near(find(&c, Kind::StormMem, 0).start, 1.0 + CUT + GAP));
    }

    #[test]
    fn the_seedwyrm_takes_its_looks_in_turn_and_glides_on_past_the_stage() {
        let mut c = Choreo::recording();
        c.wyrm_dur = Some(20.0);
        let mut t: f64 = 0.0;
        while t < 560.0 {
            if (t % 100.0).abs() < 1e-6 {
                c.trigger(Kind::Wyrm, t, Some(10.0));
            }
            c.step(t);
            if (5.0..19.0).contains(&t) {
                // off the stage, still flying
                assert!(c.flight(t).is_some() && c.stage.is_none(), "t {t}");
            }
            t = ((t + 0.05) * 1e4).round() / 1e4;
        }
        let looks: Vec<u8> = c.log.iter().filter(|p| p.kind == Kind::Wyrm).map(|p| p.look).collect();
        assert_eq!(looks, vec![0, 1, 2, 3, 4, 0]);
        assert!(c.log.iter().filter(|p| p.kind == Kind::Wyrm).all(|p| near(p.end - p.start, 20.0)));
    }

    #[test]
    fn same_kind_merges_while_waiting() {
        let mut c = Choreo::recording();
        c.trigger(Kind::Milestone, 0.0, None);
        c.trigger(Kind::Wyrm, 0.1, Some(10.0));
        c.trigger(Kind::Wyrm, 0.2, Some(40.0));
        let mut t = 0.0;
        while t < 3.0 {
            c.step(t);
            t += 0.05;
        }
        let wy = find(&c, Kind::Wyrm, 0);
        assert_eq!(wy.count, 2);
        assert_eq!(wy.args, vec![10.0, 40.0]);
    }
}
