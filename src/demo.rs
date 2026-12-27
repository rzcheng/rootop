//! `rootop --demo`: a scripted, generic garden that shows every mood, event and strain level.
//! A 96-second cycle of a made-up project ("demo-lab") with six runs; real machine stats are
//! still collected, only the project, its runs and the strain / memory / disk states are acted.
use crate::model::{EvKind, Model};
use crate::progress::{Health, ProjectRuns, Run, RunEvent, Status, push_loss, push_loss_at};

/// `ROOTOP_DEMO_CORES=8P4E` (or `=4`): with `--demo`, another machine's (performance,
/// efficiency) cores, to see how the pictures take them.
pub fn cores() -> Option<(usize, usize)> {
    static C: std::sync::OnceLock<Option<(usize, usize)>> = std::sync::OnceLock::new();
    *C.get_or_init(|| parse_cores(&std::env::var("ROOTOP_DEMO_CORES").ok()?))
}

fn parse_cores(s: &str) -> Option<(usize, usize)> {
    let s = s.trim().to_ascii_uppercase();
    let (p, e) = s.split_once('P').unwrap_or((&s, ""));
    let e = e.trim().trim_end_matches('E');
    let (p, e) = (p.trim().parse().ok()?, if e.is_empty() { 0 } else { e.parse().ok()? });
    (1..=1024).contains(&(p + e)).then_some((p, e))
}

pub const PROJECT: &str = "demo-lab";
const CYCLE: f64 = 96.0;
const LABELS: [&str; 6] = ["lr3 s0", "lr3 s1", "lr4 s0", "lr4 s1", "lr5 s0", "lr5 s1"];
const START: [f64; 6] = [0.62, 0.48, 0.30, 0.86, 0.12, 0.40]; // fraction done at cycle start
const ETA_SLOW: f64 = 120.0; // v2 sky clock: demo ETAs in hours, not seconds
const SPEED: [f64; 6] = [0.010, 0.012, 0.011, 0.009, 0.013, 0.010]; // fraction per second
// vital signs (the runs' loss curves): lr4 s0 stops learning at 13 s (reads as a plateau from
// ~25 s), lr5 s1 goes NaN at 30 s (then crashes: wilts at 52 s), lr5 s0 spikes 38-46 s
const PLATEAU_RUN: usize = 2;
const PLATEAU_AT: f64 = 13.0;
const NAN_RUN: usize = 5;
const NAN_AT: f64 = 30.0;
const SPIKE_RUN: usize = 4;
const SPIKE_AT: f64 = 38.0;
// v2 trails: agent session ◆a3f9c1 started lr5 s0 (a silk thread runs from its bed post)
const LINKED_RUN: usize = 4;
pub const LINKED_SESSION: &str = "a3f9c1";

/// A smooth, deterministic training loss for run `i` at progress `f` (cycle time `t`).
fn demo_loss(i: usize, f: f64, t: f64) -> f32 {
    let floor = [0.09, 0.11, 0.07, 0.10, 0.08, 0.12][i];
    let mut f = f;
    let mut wob = 0.015;
    if i == PLATEAU_RUN && t > PLATEAU_AT {
        f = f.min(START[i] + SPEED[i] * PLATEAU_AT);
        wob = 0.003;
    }
    let mut l = floor + 2.1 * (-4.0 * f).exp();
    l *= 1.0 + wob * (f * 90.0 + i as f64 * 1.3).sin() + wob * 0.6 * (t * 2.3 + i as f64).sin();
    if i == SPIKE_RUN && t >= SPIKE_AT {
        // a sudden jump, held, then easing back down by ~47 s
        let u = ((t - SPIKE_AT - 6.0) / 3.0).clamp(0.0, 1.0);
        l *= 1.0 + 5.0 * (1.0 - u * u * (3.0 - 2.0 * u));
    }
    if i == NAN_RUN && t >= NAN_AT {
        return f32::NAN;
    }
    l as f32
}

pub struct Demo {
    t0: f64,
    round: u32,
    fired: Vec<&'static str>,
}

/// What the demo wants the scene to look like right now.
pub struct Acting {
    pub level: i32,
    pub mem: u8,
    pub disk_free: f32,
    /// scripted paging, added to the real swap counters (bytes since the cycle began)
    pub swap_in: u64,
    pub swap_out: u64,
    /// today's work tokens for the tree's rim (crosses 2M mid-cycle: the milestone)
    pub tokens: u64,
    /// a big file lands this step (the tree's heavy fruit)
    pub big_file: Option<String>,
}

impl Demo {
    pub fn new(now: f64) -> Self {
        Demo { t0: now, round: 0, fired: vec![] }
    }

    /// Seconds into the current cycle (0 before the first step).
    pub fn phase(&self, now: f64) -> f64 {
        if self.t0 == 0.0 { 0.0 } else { (now - self.t0).clamp(0.0, CYCLE) }
    }

    /// v2 trails: the run the demo's first agent session started (a silk thread ties them).
    pub fn linked_run(&self) -> String {
        self.key(LINKED_RUN)
    }

    fn key(&self, i: usize) -> String {
        format!("demo/{}/{}", self.round, LABELS[i])
    }

    /// Advance the script; mutates the model's progress tracker and run events.
    pub fn step(&mut self, m: &mut Model, now: f64) -> Acting {
        if self.t0 == 0.0 {
            self.t0 = now;
        }
        let mut t = now - self.t0;
        // a new round at the end of the cycle, and when the wall clock stepped back past its
        // start (the script would otherwise hold still until the clock caught up)
        if !(0.0..CYCLE).contains(&t) {
            self.t0 = now;
            self.round += 1;
            self.fired.clear();
            t = 0.0;
        }
        let first = !m.tracker.projects.contains_key(PROJECT) || self.fired.is_empty();
        if first {
            let mut pr = ProjectRuns::demo(PROJECT, "sweep a");
            for i in 0..6 {
                let mut r = Run::demo(&self.key(i), LABELS[i], 5000.0, now);
                r.done = START[i] * 5000.0;
                r.rate = SPEED[i] * 5000.0;
                // a past to judge from: the last 40 ticks of its loss curve
                for k in (1..=40).rev() {
                    let f = START[i] - SPEED[i] * k as f64;
                    push_loss(&mut r, demo_loss(i, f, -(k as f64)), START[i]);
                }
                r.loss_t = now;
                // v2 closeup: the whole curve since the run started (at the script's own speed)
                let dur = START[i] / SPEED[i];
                let n = (dur / 1.0).ceil().clamp(2.0, 120.0) as usize;
                r.loss_long.seed((0..n).map(|k| {
                    let ago = dur * (1.0 - k as f64 / n as f64);
                    (now - ago, demo_loss(i, START[i] - SPEED[i] * ago, -ago))
                }));
                pr.runs.push(r);
            }
            pr.batch_start = Some(now - 3600.0);
            m.tracker.projects.insert(PROJECT.into(), pr);
            self.fired.push("init");
            if self.round > 0 {
                for i in 0..6 {
                    m.run_events.push(RunEvent::New(PROJECT.into(), self.key(i)));
                }
            }
        }
        let keys: Vec<String> = (0..6).map(|i| self.key(i)).collect();
        let mut ev: Vec<RunEvent> = vec![];
        let once = |name: &'static str, fired: &mut Vec<&'static str>| -> bool {
            if fired.contains(&name) {
                false
            } else {
                fired.push(name);
                true
            }
        };
        let pr = m.tracker.projects.get_mut(PROJECT).unwrap();
        // progress: running runs advance; crossing 100% finishes them
        for (i, r) in pr.runs.iter_mut().enumerate() {
            if r.status != Status::Running {
                continue;
            }
            let before = r.stage();
            let mut f = START[i] + SPEED[i] * t;
            if i == 3 && t > 34.0 {
                f = f.max(1.0);
            }
            r.done = (f.min(1.0) * r.total).max(r.done);
            r.mtime = now;
            // the reported rate is the script's speed slowed 120x (progress above is scripted): its
            // ETA reads as an hour or two, so the sky clock's marks sit visibly along the sun's arc
            r.rate = SPEED[i] * r.total * (0.95 + 0.1 * ((now * 0.3 + i as f64).sin())) / ETA_SLOW;
            if r.rate_hist.len() == 6 {
                r.rate_hist.pop_front();
            }
            r.rate_hist.push_back(r.rate as f32);
            let old_health = r.health;
            let frac = r.frac();
            push_loss_at(r, demo_loss(i, f, t), frac, now);
            if r.health != old_health && matches!(r.health, Health::Nan | Health::Spike) {
                ev.push(RunEvent::Health(PROJECT.into(), keys[i].clone(), r.health));
            }
            let after = r.stage();
            if r.done >= r.total {
                r.status = Status::Done;
                r.ended_at = Some(now);
                ev.push(RunEvent::Finished(PROJECT.into(), keys[i].clone()));
            } else if after > before {
                ev.push(RunEvent::Stage(PROJECT.into(), keys[i].clone(), after));
            }
        }
        // scripted moments
        if t > 12.0 && once("phase", &mut self.fired) {
            let r = &mut pr.runs[0];
            r.phase = "lbfgs".into();
            ev.push(RunEvent::Phase(PROJECT.into(), keys[0].clone(), "adam".into()));
        }
        if t > 20.0 && once("stall", &mut self.fired) {
            pr.runs[1].status = Status::Stalled;
            ev.push(RunEvent::Stalled(PROJECT.into(), keys[1].clone()));
        }
        if t > 44.0 && once("resume", &mut self.fired) {
            pr.runs[1].status = Status::Running;
            ev.push(RunEvent::Resumed(PROJECT.into(), keys[1].clone()));
        }
        if t > 52.0 && once("wilt", &mut self.fired) {
            pr.runs[5].status = Status::Wilted;
            pr.runs[5].ended_at = Some(now);
            ev.push(RunEvent::Wilted(PROJECT.into(), keys[5].clone()));
        }
        if t > 80.0 && once("finish-all", &mut self.fired) {
            for (i, r) in pr.runs.iter_mut().enumerate() {
                if r.status == Status::Running || r.status == Status::Stalled {
                    r.done = r.total;
                    r.status = Status::Done;
                    r.ended_at = Some(now);
                    ev.push(RunEvent::Finished(PROJECT.into(), keys[i].clone()));
                }
            }
        }
        if t > 84.0 && once("batch", &mut self.fired) {
            pr.batch_done_at = Some(now);
            ev.push(RunEvent::BatchComplete(PROJECT.into(), 3.0 * 3600.0 + 12.0 * 60.0));
        }
        for e in &ev {
            let (kind, text) = match e {
                RunEvent::Finished(_, k) => (EvKind::Finished, format!("{} finished", label_of(k))),
                RunEvent::Wilted(_, k) => (EvKind::Exited, format!("{} exited early", label_of(k))),
                RunEvent::Stalled(_, k) => (EvKind::Warn, format!("{} stalled?", label_of(k))),
                RunEvent::BatchComplete(..) => (EvKind::Finished, "batch complete".to_string()),
                RunEvent::Health(_, k, h) => (EvKind::Warn, crate::model::health_text(label_of(k), *h)),
                _ => (EvKind::Info, String::new()),
            };
            if !text.is_empty() {
                m.log(kind, PROJECT, text);
            }
        }
        m.run_events.extend(ev);
        // strain: chill → busy → sweaty → on fire, 18 s each; memory and disk join in later
        let level = ((t / 18.0) as i32).min(3);
        let mem = if (60.0..72.0).contains(&t) {
            1
        } else if (72.0..84.0).contains(&t) {
            2
        } else {
            0
        };
        let disk_free = if (64.0..84.0).contains(&t) { 0.07 } else { 0.31 };
        // the Guardian Tree's events, one each per cycle (a run finishing at ~16 s sends the
        // Seedwyrm; the memory step at 60 s is the pressure spike):
        //   6 s swap-out burst · 26 s swap-in burst · 40 s a big file lands · 48 s 2M tokens
        let mb = 1_000_000u64;
        let mut swap_in = (t * 1.2e6) as u64; // a resting trickle
        if t > 26.0 {
            swap_in += 30 * mb;
        }
        let mut swap_out = if t > 6.0 { 200 * mb } else { 0 };
        if t > 60.0 {
            swap_out += ((t.min(84.0) - 60.0) * 20e6) as u64; // a steady stream under pressure
        }
        let tokens = 1_520_000 + (t * 10_000.0) as u64;
        let big_file = (t > 40.0 && once("bigfile", &mut self.fired)).then(|| format!("~/Downloads/demo-dataset-{}.tar", self.round));
        Acting { level, mem, disk_free, swap_in, swap_out, tokens, big_file }
    }
}

fn label_of(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_machines_cores() {
        assert_eq!(["8P4E", "8p 16e", "4", "128P", "0P4E"].map(parse_cores), [Some((8, 4)), Some((8, 16)), Some((4, 0)), Some((128, 0)), Some((0, 4))]);
        assert_eq!(["", "P", "0", "many", "4P4X", "9999"].map(parse_cores), [None; 6]);
    }

    use crate::progress::judge;
    use std::collections::VecDeque;

    /// The wall clock stepping back (sleep and wake, an NTP step) starts a new round at once
    /// instead of holding the script still (and its strain below calm) until the clock catches up.
    #[test]
    fn a_clock_stepping_back_starts_a_new_round() {
        let mut m = Model::new(crate::config::Config { roots: vec![], ..Default::default() });
        let t0 = 1_790_000_000.0;
        let mut d = Demo::new(t0);
        for k in 0..60 {
            d.step(&mut m, t0 + k as f64);
        }
        let back = t0 + 59.0 - 3_600.0;
        let a = d.step(&mut m, back);
        assert_eq!((a.level, d.round), (0, 1));
        assert_eq!(d.phase(back + 20.0), 20.0);
        let a = d.step(&mut m, back + 40.0);
        assert_eq!(a.level, 2, "the new round plays on from the clock's new time");
    }

    /// the scripted vital signs land where the demo's story says (one sample per 1 s tick)
    #[test]
    fn demo_health_timeline() {
        for i in 0..6 {
            let mut h: VecDeque<f32> = VecDeque::new();
            let mut hl = Health::Unknown;
            for k in (1..=40).rev() {
                h.push_back(demo_loss(i, START[i] - SPEED[i] * k as f64, -(k as f64)));
                hl = judge(&h, START[i], hl);
            }
            for t in 1..80 {
                let t = t as f64;
                let f = (START[i] + SPEED[i] * t).min(1.0);
                if f >= 1.0 || (i == 3 && t > 34.0) {
                    break;
                }
                if h.len() >= 64 {
                    h.pop_front();
                }
                h.push_back(demo_loss(i, f, t));
                hl = judge(&h, f, hl);
                let want = match i {
                    PLATEAU_RUN if t >= 26.0 => Some(Health::Plateau),
                    PLATEAU_RUN if t < 20.0 => Some(Health::Good),
                    NAN_RUN if t >= NAN_AT => Some(Health::Nan),
                    SPIKE_RUN if (SPIKE_AT..45.0).contains(&t) => Some(Health::Spike),
                    SPIKE_RUN if (36.0..SPIKE_AT).contains(&t) || t >= 48.0 => Some(Health::Good),
                    SPIKE_RUN | NAN_RUN | PLATEAU_RUN => None,
                    _ => Some(Health::Good),
                };
                if let Some(w) = want {
                    assert_eq!(hl, w, "run {i} at {t} s");
                }
            }
        }
    }
}
