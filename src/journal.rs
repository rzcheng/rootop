//! v2 rewind: rootop remembers. A compact ring of keyframes written on the data tick (every
//! `step` seconds of wall time, never per frame): the sky hour, strain level, machine CPU and
//! memory pressure, and per run / agent session just a few bytes. Run keys and session ids are
//! interned once in a table, so no string is repeated per keyframe. Six hours of keyframes at
//! 10 s with a dozen runs stays under half a megabyte.
use crate::progress::{Health, Status};
use crate::tokens::AgentState;
use std::collections::{HashMap, VecDeque};

/// How far back the journal reaches (seconds).
pub const SPAN: f64 = 6.0 * 3600.0;
/// Seconds of wall time between keyframes.
pub const STEP: f64 = 10.0;

/// One run in one keyframe (8 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunK {
    pub id: u16,
    /// the run's project (its bed), interned like the key
    pub project: u16,
    /// progress fraction × 65535
    pub frac: u16,
    pub st: Status,
    pub health: Health,
}
impl RunK {
    pub fn frac(&self) -> f32 {
        self.frac as f32 / 65535.0
    }
}

/// One agent session in one keyframe (5 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentK {
    pub id: u16,
    pub project: u16,
    pub state: AgentState,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
struct Key {
    t: f64,
    /// absolute index of this keyframe's first run / agent in the pools
    r0: u64,
    a0: u64,
    nr: u16,
    na: u16,
    /// sky hour in minutes of the day
    hour_min: u16,
    cpu: u8,
    level: u8,
    mem: u8,
}

/// The whole-scene part of a keyframe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    pub t: f64,
    pub hour: f64,
    pub cpu: f32,
    pub level: i32,
    pub mem: u8,
}

/// A run's lifecycle moment (the scrubber's coloured marks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Bloom,
    Wilt,
    Nan,
    Stall,
}
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub t: f64,
    pub kind: MarkKind,
    pub id: u16,
}

/// What one data tick hands the journal.
pub struct Sample<'a, R, A>
where
    R: IntoIterator<Item = (&'a str, &'a str, f64, Status, Health)>,
    A: IntoIterator<Item = (&'a str, &'a str, AgentState)>,
{
    pub t: f64,
    pub hour: f64,
    pub cpu: f32,
    pub level: i32,
    pub mem: u8,
    pub runs: R,
    pub agents: A,
}

pub struct Journal {
    step: f64,
    span: f64,
    keys: VecDeque<Key>,
    runs: VecDeque<RunK>,
    agents: VecDeque<AgentK>,
    /// absolute index of runs[0] / agents[0]
    runs_base: u64,
    agents_base: u64,
    names: Vec<String>,
    ids: HashMap<String, u16>,
    pub marks: VecDeque<Mark>,
}

#[allow(dead_code)]
impl Journal {
    pub fn new(step: f64, span: f64) -> Self {
        let cap = (span / step).ceil() as usize + 1;
        Journal {
            step,
            span,
            keys: VecDeque::with_capacity(cap.min(4096)),
            runs: VecDeque::new(),
            agents: VecDeque::new(),
            runs_base: 0,
            agents_base: 0,
            names: vec![],
            ids: HashMap::new(),
            marks: VecDeque::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }
    pub fn first_t(&self) -> Option<f64> {
        self.keys.front().map(|k| k.t)
    }
    pub fn last_t(&self) -> Option<f64> {
        self.keys.back().map(|k| k.t)
    }
    /// Time for a new keyframe?
    pub fn due(&self, now: f64) -> bool {
        self.keys.back().map(|k| now - k.t >= self.step - 0.05).unwrap_or(true)
    }

    /// The id of an interned name (no allocation for names already known).
    pub fn intern(&mut self, s: &str) -> u16 {
        if let Some(&i) = self.ids.get(s) {
            return i;
        }
        if self.names.len() >= u16::MAX as usize {
            self.compact();
        }
        let i = self.names.len().min(u16::MAX as usize - 1) as u16;
        self.names.push(s.to_string());
        self.ids.insert(s.to_string(), i);
        i
    }
    pub fn id(&self, s: &str) -> Option<u16> {
        self.ids.get(s).copied()
    }
    pub fn name(&self, id: u16) -> &str {
        self.names.get(id as usize).map(|s| s.as_str()).unwrap_or("")
    }

    pub fn record<'a, R, A>(&mut self, s: Sample<'a, R, A>)
    where
        R: IntoIterator<Item = (&'a str, &'a str, f64, Status, Health)>,
        A: IntoIterator<Item = (&'a str, &'a str, AgentState)>,
    {
        let r0 = self.runs_base + self.runs.len() as u64;
        let a0 = self.agents_base + self.agents.len() as u64;
        let mut nr = 0u16;
        for (k, proj, f, st, health) in s.runs {
            if nr == u16::MAX {
                break;
            }
            let id = self.intern(k);
            let project = self.intern(proj);
            self.runs.push_back(RunK { id, project, frac: (f.clamp(0.0, 1.0) * 65535.0).round() as u16, st, health });
            nr += 1;
        }
        let mut na = 0u16;
        for (sid, proj, state) in s.agents {
            if na == u16::MAX {
                break;
            }
            let id = self.intern(sid);
            let project = self.intern(proj);
            self.agents.push_back(AgentK { id, project, state });
            na += 1;
        }
        let hour_min = ((s.hour.rem_euclid(24.0) * 60.0).round() as u16).min(24 * 60 - 1);
        self.keys.push_back(Key {
            t: s.t,
            r0,
            a0,
            nr,
            na,
            hour_min,
            cpu: (s.cpu.clamp(0.0, 1.0) * 255.0).round() as u8,
            level: s.level.clamp(0, 3) as u8,
            mem: s.mem,
        });
        // the ring: drop what fell out of the span (and its pool entries)
        while let Some(k) = self.keys.front().copied() {
            if s.t - k.t <= self.span {
                break;
            }
            self.keys.pop_front();
            let next_r = self.keys.front().map(|n| n.r0).unwrap_or(self.runs_base + self.runs.len() as u64);
            let next_a = self.keys.front().map(|n| n.a0).unwrap_or(self.agents_base + self.agents.len() as u64);
            while self.runs_base < next_r && !self.runs.is_empty() {
                self.runs.pop_front();
                self.runs_base += 1;
            }
            while self.agents_base < next_a && !self.agents.is_empty() {
                self.agents.pop_front();
                self.agents_base += 1;
            }
        }
        let t_min = self.first_t().unwrap_or(s.t);
        while self.marks.front().map(|m| m.t < t_min).unwrap_or(false) {
            self.marks.pop_front();
        }
        // a long session keeps meeting new run keys: forget names nothing refers to any more
        if self.names.len() > 4096 && self.names.len() > 4 * (self.runs.len() / self.keys.len().max(1) + 64) {
            self.compact();
        }
    }

    pub fn mark(&mut self, t: f64, kind: MarkKind, key: &str) {
        let id = self.intern(key);
        if self.marks.len() >= 4096 {
            self.marks.pop_front();
        }
        self.marks.push_back(Mark { t, kind, id });
    }

    /// Index of the keyframe in force at time `t` (the newest at or before it).
    fn at_idx(&self, t: f64) -> Option<usize> {
        let n = self.keys.partition_point(|k| k.t <= t);
        if n == 0 { None } else { Some(n - 1) }
    }

    pub fn scene(&self, t: f64) -> Option<Scene> {
        let k = self.keys[self.at_idx(t)?];
        Some(Scene { t: k.t, hour: k.hour_min as f64 / 60.0, cpu: k.cpu as f32 / 255.0, level: k.level as i32, mem: k.mem })
    }

    /// A run at time `t`: `None` before the journal begins, `Some(None)` when the run did not
    /// exist then.
    pub fn run_at(&self, t: f64, key: &str) -> Option<Option<RunK>> {
        let k = self.keys[self.at_idx(t)?];
        let Some(id) = self.id(key) else { return Some(None) };
        let i0 = (k.r0 - self.runs_base) as usize;
        Some(self.runs.range(i0..i0 + k.nr as usize).find(|r| r.id == id).copied())
    }

    /// Every run in the keyframe in force at time `t` (none before the journal begins).
    pub fn runs_at(&self, t: f64) -> impl Iterator<Item = &RunK> {
        let (i0, n) = match self.at_idx(t) {
            Some(i) => {
                let k = self.keys[i];
                ((k.r0 - self.runs_base) as usize, k.nr as usize)
            }
            None => (0, 0),
        };
        self.runs.range(i0..i0 + n)
    }

    /// Agent sessions at time `t`.
    pub fn agents_at(&self, t: f64) -> impl Iterator<Item = &AgentK> {
        let (i0, n) = match self.at_idx(t) {
            Some(i) => {
                let k = self.keys[i];
                ((k.a0 - self.agents_base) as usize, k.na as usize)
            }
            None => (0, 0),
        };
        self.agents.range(i0..i0 + n)
    }

    /// (bloomed, wilted) between two moments: the replay's "while you were away" line.
    pub fn summary(&self, t0: f64, t1: f64) -> (usize, usize) {
        let mut b = 0;
        let mut w = 0;
        for m in self.marks.iter().filter(|m| m.t > t0 && m.t <= t1) {
            match m.kind {
                MarkKind::Bloom => b += 1,
                MarkKind::Wilt => w += 1,
                _ => {}
            }
        }
        (b, w)
    }

    /// Rebuild the name table keeping only ids still referenced (rare: thousands of run keys).
    fn compact(&mut self) {
        let mut used: Vec<u16> = self
            .runs
            .iter()
            .flat_map(|r| [r.id, r.project])
            .chain(self.agents.iter().flat_map(|a| [a.id, a.project]))
            .chain(self.marks.iter().map(|m| m.id))
            .collect();
        used.sort_unstable();
        used.dedup();
        let mut remap: HashMap<u16, u16> = HashMap::with_capacity(used.len());
        let mut names = Vec::with_capacity(used.len());
        for (new, old) in used.iter().enumerate() {
            remap.insert(*old, new as u16);
            names.push(std::mem::take(&mut self.names[*old as usize]));
        }
        for r in self.runs.iter_mut() {
            r.id = remap[&r.id];
            r.project = remap[&r.project];
        }
        for a in self.agents.iter_mut() {
            a.id = remap[&a.id];
            a.project = remap[&a.project];
        }
        for m in self.marks.iter_mut() {
            m.id = remap[&m.id];
        }
        self.ids = names.iter().enumerate().map(|(i, s)| (s.clone(), i as u16)).collect();
        self.names = names;
    }

    /// Rough heap use (bytes), for the memory budget.
    pub fn bytes(&self) -> usize {
        self.keys.capacity() * std::mem::size_of::<Key>()
            + self.runs.capacity() * std::mem::size_of::<RunK>()
            + self.agents.capacity() * std::mem::size_of::<AgentK>()
            + self.marks.capacity() * std::mem::size_of::<Mark>()
            + self.names.iter().map(|s| 2 * (s.capacity() + 24) + 8).sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(j: &mut Journal, t: f64, runs: &[(&str, f64, Status)]) {
        j.record(Sample {
            t,
            hour: 14.25,
            cpu: 0.5,
            level: 1,
            mem: 0,
            runs: runs.iter().map(|(k, f, s)| (*k, "demo-lab", *f, *s, Health::Good)),
            agents: [("sess-a", "demo-lab", AgentState::Working)],
        });
    }

    #[test]
    fn ring_drops_what_falls_out_of_the_span() {
        let mut j = Journal::new(10.0, 100.0);
        for i in 0..50 {
            rec(&mut j, 1000.0 + i as f64 * 10.0, &[("demo-lab/a", i as f64 / 50.0, Status::Running), ("demo-lab/b", 0.5, Status::Running)]);
        }
        assert_eq!(j.len(), 11); // 100 s span at 10 s, both ends included
        assert_eq!(j.first_t(), Some(1390.0));
        // pools hold exactly the live keyframes' entries
        assert_eq!(j.runs.len(), 22);
        assert_eq!(j.agents.len(), 11);
        let r = j.run_at(1405.0, "demo-lab/a").unwrap().unwrap();
        assert!((r.frac() - 40.0 / 50.0).abs() < 1e-3);
    }

    #[test]
    fn keys_are_interned_once() {
        let mut j = Journal::new(10.0, 3600.0);
        for i in 0..100 {
            rec(&mut j, i as f64 * 10.0, &[("demo-lab/runs/lr3 s0.json", 0.1, Status::Running)]);
        }
        // one run key, one session id, one project name
        assert_eq!(j.names.len(), 3);
        assert_eq!(j.id("demo-lab/runs/lr3 s0.json"), Some(0));
        assert_eq!(j.name(0), "demo-lab/runs/lr3 s0.json");
    }

    #[test]
    fn lookup_at_a_time() {
        let mut j = Journal::new(10.0, 3600.0);
        rec(&mut j, 100.0, &[("demo-lab/a", 0.2, Status::Running)]);
        rec(&mut j, 110.0, &[("demo-lab/a", 0.3, Status::Running), ("demo-lab/b", 0.0, Status::Running)]);
        rec(&mut j, 120.0, &[("demo-lab/a", 1.0, Status::Done), ("demo-lab/b", 0.1, Status::Running)]);
        // before the journal begins: unknown
        assert_eq!(j.run_at(99.0, "demo-lab/a"), None);
        assert!(j.scene(99.0).is_none());
        // the newest keyframe at or before the moment
        assert!((j.run_at(115.0, "demo-lab/a").unwrap().unwrap().frac() - 0.3).abs() < 1e-3);
        assert_eq!(j.run_at(125.0, "demo-lab/a").unwrap().unwrap().st, Status::Done);
        // a run that did not exist yet
        assert_eq!(j.run_at(105.0, "demo-lab/b"), Some(None));
        assert_eq!(j.run_at(105.0, "never"), Some(None));
        let s = j.scene(111.0).unwrap();
        assert_eq!(s.t, 110.0);
        assert!((s.hour - 14.25).abs() < 1e-9);
        assert_eq!(j.agents_at(111.0).count(), 1);
    }

    #[test]
    fn replay_summary_counts_marks_in_the_window() {
        let mut j = Journal::new(10.0, 3600.0);
        rec(&mut j, 0.0, &[]);
        j.mark(10.0, MarkKind::Bloom, "demo-lab/a");
        j.mark(20.0, MarkKind::Wilt, "demo-lab/b");
        j.mark(30.0, MarkKind::Bloom, "demo-lab/c");
        j.mark(40.0, MarkKind::Nan, "demo-lab/d");
        j.mark(50.0, MarkKind::Stall, "demo-lab/e");
        assert_eq!(j.summary(0.0, 100.0), (2, 1));
        assert_eq!(j.summary(15.0, 100.0), (1, 1));
        assert_eq!(j.summary(25.0, 29.0), (0, 0));
    }

    #[test]
    fn six_hours_fit_well_under_a_megabyte() {
        let mut j = Journal::new(STEP, SPAN);
        let keys: Vec<String> = (0..12).map(|i| format!("demo-lab/runs/run{i}.json")).collect();
        for i in 0..(SPAN / STEP) as usize + 50 {
            j.record(Sample {
                t: i as f64 * STEP,
                hour: 10.0,
                cpu: 0.3,
                level: 0,
                mem: 0,
                runs: keys.iter().map(|k| (k.as_str(), "demo-lab", 0.5, Status::Running, Health::Good)),
                agents: [("s1", "demo-lab", AgentState::Working), ("s2", "demo-lab", AgentState::Waiting)],
            });
        }
        assert_eq!(j.len(), 2161);
        assert!(j.bytes() < 600_000, "{} bytes", j.bytes());
    }

    #[test]
    fn compaction_keeps_live_names() {
        let mut j = Journal::new(1.0, 10.0);
        for i in 0..6000 {
            let k = format!("demo-lab/{i}");
            rec(&mut j, i as f64, &[(k.as_str(), 0.5, Status::Running)]);
        }
        assert!(j.names.len() < 4200);
        let r = j.run_at(5999.0, "demo-lab/5999").unwrap().unwrap();
        assert_eq!(j.name(r.id), "demo-lab/5999");
    }
}
