//! Everything rootop knows: latest snapshot, progress, in-memory history and the event log.
use crate::collect::{Collector, Snapshot};
use crate::config::Config;
use crate::progress::{RunEvent, Tracker};
use crate::sampler::Reading;
use std::collections::{HashMap, HashSet, VecDeque};

pub const SHELLS: &[&str] = &["zsh", "-zsh", "bash", "-bash", "sh", "fish", "tee", "login", "tmux", "screen", "caffeinate"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EvKind {
    Finished,
    Exited,
    Warn,
    Info,
}
impl EvKind {
    pub fn glyph(self) -> &'static str {
        match self {
            EvKind::Finished => "✓",
            EvKind::Exited => "✗",
            EvKind::Warn => "⚠",
            EvKind::Info => "·",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Event {
    pub t: f64,
    pub kind: EvKind,
    pub project: String,
    pub text: String,
}

pub struct Ring {
    pub v: VecDeque<f32>,
    cap: usize,
}
impl Ring {
    pub fn new(cap: usize) -> Self {
        Ring { v: VecDeque::with_capacity(cap), cap }
    }
    pub fn push(&mut self, x: f32) {
        if self.v.len() == self.cap {
            self.v.pop_front();
        }
        self.v.push_back(x);
    }
    /// how many samples the full window holds
    pub fn cap(&self) -> usize {
        self.cap
    }
    /// A new window size; the newest samples are kept.
    pub fn set_cap(&mut self, cap: usize) {
        self.cap = cap.max(1);
        while self.v.len() > self.cap {
            self.v.pop_front();
        }
    }
}

/// 12h at one sample per minute, u8 intensity per lane.
pub struct Timeline {
    pub lanes: Vec<(String, VecDeque<u8>)>,
    pub pressure: VecDeque<u8>,
    acc: HashMap<String, (f32, u32)>,
    acc_p: (f32, u32),
    cur_min: i64,
}
pub const TL_LEN: usize = 720;

impl Timeline {
    fn new(now: f64) -> Self {
        let m = (now / 60.0).floor() as i64;
        Timeline { lanes: vec![], pressure: VecDeque::new(), acc: HashMap::new(), acc_p: (0.0, 0), cur_min: m }
    }
    fn add(&mut self, now: f64, vals: &[(String, f32)], pressure: f32) {
        let m = (now / 60.0).floor() as i64;
        if m != self.cur_min {
            self.flush();
            self.cur_min = m;
        }
        for (k, v) in vals {
            let e = self.acc.entry(k.clone()).or_insert((0.0, 0));
            e.0 += *v;
            e.1 += 1;
        }
        self.acc_p.0 += pressure;
        self.acc_p.1 += 1;
    }
    fn flush(&mut self) {
        // every lane gets exactly one sample per minute
        let n = self.pressure.len();
        for (name, (s, c)) in self.acc.drain() {
            if !self.lanes.iter().any(|(k, _)| *k == name) {
                let mut q = VecDeque::new();
                q.resize(n, 0u8);
                self.lanes.push((name.clone(), q));
            }
            let lane = &mut self.lanes.iter_mut().find(|(k, _)| *k == name).unwrap().1;
            let avg = s / c.max(1) as f32; // % of one core
            lane.push_back((avg.clamp(0.0, 1200.0) / 1200.0 * 255.0).max(if avg > 0.5 { 1.0 } else { 0.0 }) as u8);
        }
        for (_, lane) in self.lanes.iter_mut() {
            while lane.len() < n + 1 {
                lane.push_back(0);
            }
            while lane.len() > TL_LEN {
                lane.pop_front();
            }
        }
        let p = if self.acc_p.1 > 0 { self.acc_p.0 / self.acc_p.1 as f32 } else { 0.0 };
        self.pressure.push_back((p * 127.0) as u8);
        while self.pressure.len() > TL_LEN {
            self.pressure.pop_front();
        }
        self.acc_p = (0.0, 0);
    }
    /// Lane values including the partial current minute.
    pub fn lane(&self, name: &str) -> Vec<u8> {
        let mut v: Vec<u8> = self.lanes.iter().find(|(k, _)| k == name).map(|(_, q)| q.iter().copied().collect()).unwrap_or_default();
        v.resize(self.pressure.len(), 0);
        if let Some((s, c)) = self.acc.get(name) {
            v.push((s / (*c).max(1) as f32 / 1200.0 * 255.0) as u8);
        } else {
            v.push(0);
        }
        v
    }
    pub fn len(&self) -> usize {
        self.pressure.len() + 1
    }
}

pub struct Model {
    pub cfg: Config,
    /// this side's own collector, when it samples for itself (see `tick`)
    col: Option<Collector>,
    /// the view shows thread counts
    pub want_threads: bool,
    pub tracker: Tracker,
    pub snap: Snapshot,
    pub cpu_hist: Ring,                   // machine 0..1, one per tick (10 min)
    pub proj_hist: HashMap<String, Ring>, // project cpu %
    pub pressure_hist: Ring,
    pub swap_hist: Ring,
    pub timeline: Timeline,
    pub events: VecDeque<Event>,
    pub run_events: Vec<RunEvent>,
    pub ticks: u64,
    prev_pressure: u8,
    prev_thermal: u8,
    pub disk_free_frac: f32,
    pub other_tl: HashSet<String>,
    /// when history last took a sample
    hist_at: f64,
}

/// History samples that span `history_mins` at one sample per `max(tick, 1 s)` (at least 60).
fn hist_len_for(cfg: &Config) -> usize {
    (((cfg.history_mins as f64 * 60.0) / cfg.tick_secs.max(1.0)).ceil() as usize).max(60)
}

/// The fastest the per-process scan and the progress files are read (s).
pub const FULL_EVERY: f64 = 0.5;

impl Model {
    pub fn new(cfg: Config) -> Self {
        let tracker = Tracker::new(cfg.progress.clone());
        let hist_len = hist_len_for(&cfg);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
        Model {
            cfg,
            col: None,
            want_threads: false,
            tracker,
            snap: Snapshot::default(),
            cpu_hist: Ring::new(hist_len),
            proj_hist: HashMap::new(),
            pressure_hist: Ring::new(hist_len),
            swap_hist: Ring::new(hist_len),
            timeline: Timeline::new(now),
            events: VecDeque::with_capacity(500),
            run_events: vec![],
            ticks: 0,
            prev_pressure: 0,
            prev_thermal: 0,
            disk_free_frac: 1.0,
            other_tl: HashSet::new(),
            hist_at: f64::NEG_INFINITY,
        }
    }

    /// Seconds per history sample: the tick, but never under a second.
    pub fn hist_step(&self) -> f64 {
        self.cfg.tick_secs.max(1.0)
    }

    /// A new data rate (`+` / `-`): the history rings resize so they keep spanning
    /// `history_mins` at the new sample spacing (the newest samples are kept).
    pub fn set_tick(&mut self, t: f64) {
        self.cfg.tick_secs = t;
        let n = hist_len_for(&self.cfg);
        self.cpu_hist.set_cap(n);
        self.pressure_hist.set_cap(n);
        self.swap_hist.set_cap(n);
        for r in self.proj_hist.values_mut() {
            r.set_cap(n);
        }
    }

    pub fn log(&mut self, kind: EvKind, project: &str, text: String) {
        if self.events.len() >= 500 {
            self.events.pop_front();
        }
        self.events.push_back(Event { t: self.snap.when, kind, project: project.to_string(), text });
    }

    /// Sample and tick in one go (the one-shot paths; the live loop's samples come from their own
    /// thread, see `sampler.rs`).
    pub fn tick(&mut self) {
        // the per-process scan (and the progress files) at most twice a second: a faster tick
        // refreshes the machine-wide readings only in between (see `Collector::sample_capped`)
        let col = self.col.get_or_insert_with(|| Collector::new(&self.cfg.roots));
        col.want_threads = self.want_threads;
        let snap = col.sample_capped(FULL_EVERY);
        self.tick_with(snap);
    }

    /// One tick on a given snapshot (the golden-frame harness feeds a fixed synthetic one, so
    /// drawing can be compared byte for byte).
    pub fn tick_with(&mut self, snap: Snapshot) {
        let ev = track(&mut self.tracker, &snap, self.ticks == 0);
        self.settle(snap, ev);
    }

    /// One tick on what the sampler's thread read.
    pub fn take(&mut self, r: Reading) {
        let ev = r.runs.map(|(mut projects, ev)| {
            // (a synthetic demo project has no root folder: it is this side's own)
            projects.extend(self.tracker.projects.drain().filter(|(_, p)| p.root.as_os_str().is_empty()));
            self.tracker.projects = projects;
            ev
        });
        self.settle(r.snap, ev.unwrap_or_default());
    }

    fn settle(&mut self, snap: Snapshot, run_events: Vec<RunEvent>) {
        let prev = std::mem::replace(&mut self.snap, snap);
        // ticks faster than 2 s: rates over short windows are noisier, so blend each reading
        // with the previous tick's (see `blend_k`; at 2 s nothing is blended)
        let dt = self.snap.when - prev.when;
        if self.ticks > 1 && dt > 0.0 && dt < 1.5 {
            smooth(&mut self.snap, &prev, blend_k(dt));
        }
        self.ticks += 1;
        let wall = self.snap.when;

        // process exits → events (skip shells and the transient helpers)
        for (proj, pid, name) in &std::mem::take(&mut self.snap.exited) {
            if !SHELLS.contains(&name.as_str()) && self.ticks > 1 {
                self.log(EvKind::Exited, proj, format!("{name} {pid} exited ({proj})"));
            }
        }
        for e in &run_events {
            self.log_run_event(e);
        }
        self.run_events = run_events;

        // memory pressure / thermal transitions
        let p = self.snap.mem.pressure;
        if p != self.prev_pressure && self.ticks > 1 {
            let txt = ["memory pressure back to ok", "memory pressure warn", "memory pressure critical"][p as usize];
            self.log(if p > 0 { EvKind::Warn } else { EvKind::Info }, "", txt.into());
        }
        self.prev_pressure = p;
        let th = self.snap.thermal;
        if th != self.prev_thermal && self.ticks > 1 {
            let txt = if th >= 2 { "thermal throttling".to_string() } else { format!("thermal {}", thermal_name(th)) };
            self.log(if th >= 2 { EvKind::Warn } else { EvKind::Info }, "", txt);
        }
        self.prev_thermal = th;

        // history: one sample per `hist_step` seconds whatever the tick (the readings are already
        // smoothed over ~2 s at sub-second ticks, see `smooth`)
        if self.ticks > 1 && wall - self.hist_at >= self.hist_step() - 0.02 {
            self.hist_at = wall;
            self.cpu_hist.push(self.snap.machine);
            self.pressure_hist.push(p as f32);
            self.swap_hist.push(self.snap.mem.swap_used as f32);
            let cap = self.cpu_hist.cap();
            for g in &self.snap.projects {
                self.proj_hist.entry(g.name.clone()).or_insert_with(|| Ring::new(cap)).push(g.cpu);
            }
            let mut vals: Vec<(String, f32)> = self.snap.projects.iter().filter(|g| !g.scratch).map(|g| (g.name.clone(), g.cpu)).collect();
            for o in self.snap.others.iter().take(3) {
                if o.cpu > 20.0 {
                    self.other_tl.insert(o.name.clone());
                }
            }
            for o in &self.snap.others {
                if self.other_tl.contains(&o.name) {
                    vals.push((format!("\u{1}{}", o.name), o.cpu));
                }
            }
            self.timeline.add(wall, &vals, p as f32 / 2.0);
        }
    }

    fn run_label(&self, project: &str, key: &str) -> (String, f64, f64) {
        self.tracker
            .projects
            .get(project)
            .and_then(|p| p.runs.iter().find(|r| r.path.to_string_lossy() == key))
            .map(|r| (r.label.clone(), r.frac(), r.took()))
            .unwrap_or_default()
    }

    fn log_run_event(&mut self, e: &RunEvent) {
        if self.ticks <= 1 {
            return;
        }
        match e {
            RunEvent::Finished(p, k) => {
                let (l, _, took) = self.run_label(p, k);
                self.log(EvKind::Finished, p, format!("{l} finished after {}", crate::fmt::dur(took)));
            }
            RunEvent::Wilted(p, k) => {
                let (l, f, _) = self.run_label(p, k);
                self.log(EvKind::Exited, p, format!("{l} exited at {:.0}%", f * 100.0));
            }
            RunEvent::Stalled(p, k) => {
                let (l, _, _) = self.run_label(p, k);
                self.log(EvKind::Warn, p, format!("{l} stalled?"));
            }
            RunEvent::New(p, k) => {
                let (l, _, _) = self.run_label(p, k);
                self.log(EvKind::Info, p, format!("{l} started"));
            }
            RunEvent::BatchComplete(p, d) => {
                self.log(EvKind::Finished, p, format!("batch complete · {}", crate::fmt::dur(*d)));
            }
            RunEvent::Phase(p, k, _) => {
                let (l, _, _) = self.run_label(p, k);
                self.log(EvKind::Info, p, format!("{l} phase change"));
            }
            RunEvent::Health(p, k, h) => {
                let (l, _, _) = self.run_label(p, k);
                self.log(EvKind::Warn, p, health_text(&l, *h));
            }
            _ => {}
        }
    }

    pub fn runs_for(&self, project: &str) -> Option<&crate::progress::ProjectRuns> {
        self.tracker.projects.get(project)
    }
}

/// The progress of every project in a full sample: reads the progress files, returns what
/// happened to the runs. (A light sample has no new processes to judge runs by: nothing is read.)
pub fn track(tracker: &mut Tracker, snap: &Snapshot, first: bool) -> Vec<RunEvent> {
    let mut events = vec![];
    if snap.light {
        return events;
    }
    let wall = snap.when;
    let exited: HashSet<&str> = snap.exited.iter().filter(|(_, _, name)| !first && !SHELLS.contains(&name.as_str())).map(|(proj, ..)| proj.as_str()).collect();
    let mut seen = HashSet::new();
    for g in snap.projects.iter().filter(|g| !g.scratch) {
        let workers: Vec<_> = g.procs.iter().filter(|p| !SHELLS.contains(&p.name.as_str())).collect();
        let mut cwds: Vec<String> = workers.iter().map(|p| p.cwd.clone()).filter(|c| !c.is_empty()).collect();
        cwds.sort();
        cwds.dedup();
        let live = crate::progress::LiveInfo {
            root: &g.root,
            live_workers: workers.len(),
            earliest_start: workers.iter().map(|p| wall - p.up_secs).reduce(f64::min),
            cwds,
            pids: g.procs.iter().map(|p| p.pid).collect(),
            exited_now: exited.contains(g.name.as_str()),
        };
        seen.insert(g.name.as_str());
        events.extend(tracker.update(&g.name, &live, wall));
    }
    // projects that went idle still get updated so runs can finish / wilt
    // (synthetic demo projects have no root folder and are driven by demo.rs instead)
    let idle: Vec<(String, std::path::PathBuf)> = tracker
        .projects
        .iter()
        .filter(|(k, p)| !seen.contains(k.as_str()) && !p.root.as_os_str().is_empty())
        .map(|(k, p)| (k.clone(), p.root.clone()))
        .collect();
    for (name, root) in idle {
        let live = crate::progress::LiveInfo {
            root: &root,
            live_workers: 0,
            earliest_start: None,
            cwds: vec![],
            pids: HashSet::new(),
            exited_now: exited.contains(name.as_str()),
        };
        events.extend(tracker.update(&name, &live, wall));
    }
    events
}

/// The event-log line for a run whose loss turned bad: `lr4 s1 loss NaN`.
pub fn health_text(label: &str, h: crate::progress::Health) -> String {
    use crate::progress::Health;
    match h {
        Health::Nan => format!("{label} loss NaN"),
        Health::Spike => format!("{label} loss spike"),
        Health::Plateau => format!("{label} loss plateau"),
        _ => format!("{label} loss ok"),
    }
}

pub fn thermal_name(t: u8) -> &'static str {
    ["nominal", "moderate", "heavy", "trapping", "sleeping"][t.min(4) as usize]
}

/// Blend this tick's rates with the previous tick's: `x = prev + (x - prev) * k`, matched by
/// project name, process id and app name (new entries keep their own reading).
/// How far a reading moves toward a new one `dt` seconds later: halfway at a 1 s tick (the
/// steadiness of a 2 s window, as always), and an exponential average over about half a second
/// at fast ticks, so 8–60 Hz readings follow the machine within a second without jitter.
fn blend_k(dt: f64) -> f32 {
    let tau = (2.0 * dt).clamp(0.5, 2.0);
    (dt / tau).min(1.0) as f32
}

fn smooth(s: &mut Snapshot, prev: &Snapshot, k: f32) {
    let b = |x: &mut f32, p: f32| *x = p + (*x - p) * k;
    b(&mut s.machine, prev.machine);
    b(&mut s.user_cpu, prev.user_cpu);
    if s.cores.len() == prev.cores.len() {
        for (c, p) in s.cores.iter_mut().zip(&prev.cores) {
            b(c, *p);
        }
    }
    for g in s.projects.iter_mut() {
        let Some(pg) = prev.projects.iter().find(|p| p.name == g.name) else { continue };
        b(&mut g.cpu, pg.cpu);
        b(&mut g.cc_cpu, pg.cc_cpu);
        b(&mut g.rd, pg.rd);
        b(&mut g.wr, pg.wr);
        for r in g.procs.iter_mut() {
            if let Some(pr) = pg.procs.iter().find(|p| p.pid == r.pid) {
                b(&mut r.cpu, pr.cpu);
                b(&mut r.rd, pr.rd);
                b(&mut r.wr, pr.wr);
            }
        }
        for a in g.agents.iter_mut() {
            if let Some(pa) = pg.agents.iter().find(|p| p.session == a.session) {
                b(&mut a.cpu, pa.cpu);
            }
        }
    }
    for o in s.others.iter_mut() {
        if let Some(po) = prev.others.iter().find(|p| p.name == o.name) {
            b(&mut o.cpu, po.cpu);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collect::{ProcRow, ProjectGroup};

    #[test]
    fn one_second_rates_blend_with_the_previous_tick() {
        let snap = |cpu: f32, pid_cpu: f32| Snapshot {
            machine: cpu / 100.0,
            cores: vec![cpu / 100.0; 2],
            projects: vec![ProjectGroup {
                name: "demo-lab".into(),
                cpu,
                procs: vec![ProcRow { pid: 7, cpu: pid_cpu, ..Default::default() }],
                ..Default::default()
            }],
            ..Default::default()
        };
        // at a 1 s tick each reading moves halfway (k = dt / 2) toward the new one
        let mut s = snap(80.0, 40.0);
        smooth(&mut s, &snap(20.0, 10.0), 0.5);
        assert!((s.projects[0].cpu - 50.0).abs() < 1e-4);
        assert!((s.projects[0].procs[0].cpu - 25.0).abs() < 1e-4);
        assert!((s.machine - 0.5).abs() < 1e-6 && (s.cores[1] - 0.5).abs() < 1e-6);
        // a process the previous tick did not have keeps its own reading
        let mut s = snap(80.0, 40.0);
        let mut prev = snap(20.0, 10.0);
        prev.projects[0].procs[0].pid = 8;
        smooth(&mut s, &prev, 0.5);
        assert_eq!(s.projects[0].procs[0].cpu, 40.0);
    }

    #[test]
    fn fast_ticks_average_over_about_half_a_second() {
        assert_eq!(blend_k(1.0), 0.5); // the 1 s tick, as before
        assert_eq!(blend_k(0.5), 0.5);
        assert_eq!(blend_k(0.125), 0.25);
        // at 60 Hz, a step change is 63% there after half a second (30 ticks)
        let k = blend_k(1.0 / 60.0) as f64;
        let after = 1.0 - (1.0 - k).powi(30);
        assert!((after - 0.63).abs() < 0.03, "{after}");
    }
}
