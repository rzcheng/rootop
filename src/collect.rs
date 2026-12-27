//! Process + system sampling and grouping (project / Claude session / other).
use crate::sys;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Project,
    Claude,
    Other,
}

/// Cached, mostly-static info about one process. Keyed by (pid, start).
pub struct ProcEntry {
    pub pid: i32,
    pub start_abs: u64,
    pub start_sec: u64,
    pub ppid: i32,
    pub name: String,
    pub path: String,
    pub cwd: String,
    pub args: Vec<String>,
    pub agent: Option<sys::AgentTag>,
    pub kind: Kind,
    pub project: Option<String>,
    pub app: String,
    // samples
    prev_cpu: u64,
    prev_r: u64,
    prev_w: u64,
    pub cpu: f32, // % of one core
    pub mem: u64,
    pub rd: f32, // bytes/s
    pub wr: f32,
    pub cpu_secs: f64,
    pub threads: Option<u32>,
    seen: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ProcRow {
    pub pid: i32,
    pub name: String,
    pub detail: String,
    pub cpu: f32,
    pub mem: u64,
    pub rd: f32,
    pub wr: f32,
    pub cpu_secs: f64,
    pub up_secs: f64,
    pub threads: Option<u32>,
    pub cwd: String,
    pub agent: Option<String>, // short id of the agent session that started it
}

/// What one AI agent session is running inside a project, from inherited environments.
#[derive(Clone, Debug, Default)]
pub struct AgentUse {
    pub kind: String,
    pub session: String, // short id
    pub agent_pid: i32,
    pub procs: u32,
    pub cpu: f32,
    pub mem: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ProjectGroup {
    pub name: String,
    pub root: PathBuf,
    pub procs: Vec<ProcRow>, // non-claude processes
    pub cc: u32,             // claude CLI process count
    pub cc_sessions: u32,    // ~ sessions (parent processes)
    pub cc_cpu: f32,
    pub cc_mem: u64,
    pub cpu: f32,
    pub mem: u64,
    pub rd: f32,
    pub wr: f32,
    pub cpu_secs: f64,
    pub up_secs: f64,
    pub scratch: bool,
    pub agents: Vec<AgentUse>, // sorted by cpu desc
}

#[derive(Clone, Debug, Default)]
pub struct OtherApp {
    pub name: String,
    pub cpu: f32,
    pub mem: u64,
    pub n: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub when: f64, // unix secs
    pub projects: Vec<ProjectGroup>,
    pub others: Vec<OtherApp>, // sorted by cpu desc
    pub user_cpu: f32,         // sum of all readable procs, % of one core
    pub cores: Vec<f32>,       // 0..1 per core, the slow (efficiency) kind first on every platform
    pub n_e: usize,            // how many of them are the slow kind (0: all cores are one kind)
    pub kinds: sys::Kinds,
    pub machine: f32, // 0..1 of all cores
    pub mem: sys::Mem,
    pub gpu: Option<f32>,
    /// network bytes per second (in, out) on the physical interfaces
    pub net: (f32, f32),
    pub thermal: u8,
    pub load: f64,
    pub nprocs: usize,
    pub uptime: f64,
    pub self_cpu: f32,
    pub self_mem: u64,
    pub exited: Vec<(String, i32, String)>, // (project, pid, name) worker exits this tick
    pub cost_ms: f64,
    /// a light sample: the machine-wide readings are new, the per-process part (projects,
    /// others, exits) is the last full scan's (see `Collector::sample_capped`)
    pub light: bool,
}

pub struct Collector {
    roots: Vec<PathBuf>,
    home: String,
    numer: u64,
    denom: u64,
    procs: HashMap<i32, ProcEntry>,
    pidbuf: Vec<i32>,
    prev_cores: Vec<(u64, u64)>,
    cur_cores: Vec<(u64, u64)>,
    last: Option<Instant>,
    tick: u64,
    page: u64,
    memtotal: u64,
    /// which cores are the slow kind, in the order of `cur_cores`
    slow: Vec<bool>,
    kinds: sys::Kinds,
    thermal: sys::Thermal,
    gpu: sys::Gpu,
    /// the GPU's load as last read, and when
    gpu_prev: Option<(Instant, Option<f32>)>,
    boot: u64,
    me: i32,
    pub want_threads: bool,
    /// the last full scan (its per-process part feeds the light samples) and when it ran
    full: Option<(Instant, Snapshot)>,
    /// the network counters at the last sample, and the rate they gave
    net_prev: Option<(Instant, u64, u64)>,
    net_rate: (f32, f32),
}

/// See `Collector::core_load`: from the counts (busy, all) before and now, core by core.
fn load_of(prev: &[(u64, u64)], cur: &[(u64, u64)], slow: &[bool]) -> (Vec<f32>, usize, f32) {
    let (mut slows, mut fasts) = (vec![], Vec::with_capacity(cur.len()));
    let (mut busy, mut tot) = (0u64, 0u64);
    for (i, c) in cur.iter().enumerate() {
        let p = prev.get(i).copied().unwrap_or((0, 0));
        let (db, dt) = (c.0.saturating_sub(p.0), c.1.saturating_sub(p.1));
        busy += db;
        tot += dt;
        let load = if dt > 0 { db as f32 / dt as f32 } else { 0.0 };
        if slow.get(i) == Some(&true) { slows.push(load) } else { fasts.push(load) }
    }
    let n = slows.len();
    slows.append(&mut fasts);
    (slows, n, if tot > 0 { busy as f32 / tot as f32 } else { 0.0 })
}

fn now_unix() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

impl Collector {
    pub fn new(roots: &[String]) -> Self {
        let (numer, denom) = sys::timebase();
        Collector {
            roots: roots.iter().map(|r| crate::config::expand(r)).collect(),
            home: sys::home(),
            numer,
            denom,
            procs: HashMap::with_capacity(1024),
            pidbuf: Vec::with_capacity(1024),
            prev_cores: vec![],
            cur_cores: vec![],
            last: None,
            tick: 0,
            page: sys::page_size(),
            memtotal: sys::mem_total(),
            slow: vec![],
            kinds: sys::core_kinds(),
            thermal: sys::Thermal::new(),
            gpu: sys::Gpu::new(),
            gpu_prev: None,
            boot: sys::boot_time(),
            me: std::process::id() as i32,
            want_threads: false,
            full: None,
            net_prev: None,
            net_rate: (0.0, 0.0),
        }
    }

    fn classify(&self, e: &mut ProcEntry) {
        let is_claude = e.name == "claude" && (e.path.contains("/claude-code/") || e.path.ends_with("/claude"));
        let proj = self.project_of(&e.cwd).or_else(|| self.project_of(&e.path));
        if is_claude {
            e.kind = Kind::Claude;
            e.project = Some(proj.unwrap_or_else(|| "scratch".into()));
            return;
        }
        if let Some(p) = proj {
            e.kind = Kind::Project;
            e.project = Some(p);
            return;
        }
        e.kind = Kind::Other;
        e.app = app_name(&e.path, &e.name);
    }

    fn project_of(&self, p: &str) -> Option<String> {
        if p.is_empty() {
            return None;
        }
        for r in &self.roots {
            let rs = r.to_string_lossy();
            if let Some(rest) = p.strip_prefix(rs.as_ref())
                && let Some(rest) = rest.strip_prefix('/')
            {
                let name = rest.split('/').next().unwrap_or("");
                if !name.is_empty() && !name.starts_with('.') {
                    return Some(name.to_string());
                }
            }
        }
        None
    }

    /// Project of an agent-started process outside the roots: the project its agent works in.
    fn agent_project(&self, e: &ProcEntry) -> Option<String> {
        let a = self.procs.get(&e.agent.as_ref()?.agent_pid)?;
        if a.kind == Kind::Claude { a.project.clone() } else { None }
    }

    pub fn root_of(&self, project: &str) -> PathBuf {
        for r in &self.roots {
            let p = r.join(project);
            if p.is_dir() {
                return p;
            }
        }
        self.roots.first().cloned().unwrap_or_default().join(project)
    }

    /// A sample, with the full per-process scan at most every `every` seconds: in between, a light
    /// sample reads only the machine-wide counters (cores, memory, GPU, thermal, load: a handful of
    /// calls) and carries the last scan's per-process part. Per-process rates stay exact (their
    /// deltas run between full scans); a fast tick costs little more than a slow one.
    pub fn sample_capped(&mut self, every: f64) -> Snapshot {
        let due = self.full.as_ref().is_none_or(|(at, _)| at.elapsed().as_secs_f64() >= every - 0.01);
        if due {
            let s = self.sample();
            self.full = Some((Instant::now(), Snapshot { exited: vec![], cost_ms: 0.0, ..s.clone() }));
            return s;
        }
        let t0 = Instant::now();
        let (cores, n_e, machine) = self.core_load();
        let (net, gpu) = (self.net(), self.gpu_load());
        let base = &self.full.as_ref().expect("a full scan ran first").1;
        Snapshot {
            when: now_unix(),
            cores,
            n_e,
            machine,
            mem: sys::memory(self.memtotal, self.page),
            gpu,
            net,
            thermal: self.thermal.level(),
            load: sys::loadavg(),
            exited: vec![],
            light: true,
            cost_ms: t0.elapsed().as_secs_f64() * 1000.0,
            ..base.clone()
        }
    }

    /// The GPU's load, read at most four times a second: each reading walks the I/O registry (more
    /// than the rest of a light sample together), and the driver renews it no faster.
    fn gpu_load(&mut self) -> Option<f32> {
        match self.gpu_prev {
            Some((t, v)) if t.elapsed().as_secs_f64() < 0.24 => v,
            _ => {
                let v = self.gpu.util();
                self.gpu_prev = Some((Instant::now(), v));
                v
            }
        }
    }

    /// Network bytes per second since the last call (at least 0.25 s apart, else the last rate).
    fn net(&mut self) -> (f32, f32) {
        let now = Instant::now();
        match self.net_prev {
            Some((t, _, _)) if now.duration_since(t).as_secs_f64() < 0.25 => {}
            prev => {
                let (rx, tx) = sys::net_bytes();
                if let Some((t, prx, ptx)) = prev {
                    let dt = now.duration_since(t).as_secs_f64() as f32;
                    // a counter that went backwards wrapped (or an interface went away): skip the step
                    if rx >= prx && tx >= ptx {
                        self.net_rate = ((rx - prx) as f32 / dt, (tx - ptx) as f32 / dt);
                    }
                }
                self.net_prev = Some((now, rx, tx));
            }
        }
        self.net_rate
    }

    /// Per-core load since the last call (the slow kind first), how many are the slow kind, and
    /// the whole machine's load.
    fn core_load(&mut self) -> (Vec<f32>, usize, f32) {
        std::mem::swap(&mut self.prev_cores, &mut self.cur_cores);
        sys::core_ticks(&mut self.cur_cores);
        if self.cur_cores.len() != self.slow.len() {
            // the first reading, or cores went on or off (the old counts are another core's then)
            if !self.slow.is_empty() {
                self.prev_cores.clone_from(&self.cur_cores);
            }
            self.slow = sys::slow_cores(self.cur_cores.len());
        }
        let r = load_of(&self.prev_cores, &self.cur_cores, &self.slow);
        match crate::demo::cores().filter(|_| crate::ui::DEMO.load(std::sync::atomic::Ordering::Relaxed)) {
            Some((p, e)) => ((0..p + e).map(|i| 0.5 + 0.45 * (i as f32 * 1.7).sin()).collect(), e, r.2),
            None => r,
        }
    }

    pub fn sample(&mut self) -> Snapshot {
        let t0 = Instant::now();
        let now = Instant::now();
        let dt = self.last.map(|l| now.duration_since(l).as_secs_f64()).unwrap_or(0.0);
        self.last = Some(now);
        self.tick += 1;
        let tick = self.tick;
        let wall = now_unix();

        let mut pids = std::mem::take(&mut self.pidbuf);
        sys::list_pids(&mut pids);
        let ratio = self.numer as f64 / self.denom as f64;
        for &pid in &pids {
            if pid <= 0 {
                continue;
            }
            let Some(ru) = sys::rusage(pid) else { continue };
            // a killed worker can linger as a zombie until its parent reaps it: count it as exited
            if let Some(e) = self.procs.get(&pid)
                && e.kind == Kind::Project
                && e.start_abs == ru.start_abs
                && sys::is_zombie(pid)
            {
                continue;
            }
            let fresh = match self.procs.get(&pid) {
                Some(e) => e.start_abs != ru.start_abs,
                None => true,
            };
            if fresh {
                let bi = sys::bsdinfo(pid);
                let (ppid, name, start_sec) = match &bi {
                    Some(b) => (b.ppid, b.comm.clone(), b.start_sec),
                    None => (0, String::new(), 0),
                };
                let path = sys::path(pid).unwrap_or_default();
                let cwd = sys::cwd(pid).unwrap_or_default();
                let mut e = ProcEntry {
                    pid,
                    start_abs: ru.start_abs,
                    start_sec,
                    ppid,
                    name: if name.is_empty() { basename(&path).to_string() } else { name },
                    path,
                    cwd,
                    args: vec![],
                    agent: None,
                    kind: Kind::Other,
                    project: None,
                    app: String::new(),
                    prev_cpu: ru.cpu_abs,
                    prev_r: ru.disk_r,
                    prev_w: ru.disk_w,
                    cpu: 0.0,
                    mem: ru.footprint,
                    rd: 0.0,
                    wr: 0.0,
                    cpu_secs: 0.0,
                    threads: None,
                    seen: tick,
                };
                self.classify(&mut e);
                let (args, agent) = sys::procargs(pid);
                e.agent = agent;
                if e.kind != Kind::Other || e.agent.is_some() {
                    e.args = args;
                } else {
                    // other apps only need their app name: drop the long paths to keep memory small
                    e.path = String::new();
                    e.cwd = String::new();
                    e.app.shrink_to_fit();
                }
                // processes that existed before our first sample still get a first-tick CPU of 0;
                // the next tick has a real delta.
                self.procs.insert(pid, e);
            }
            let e = self.procs.get_mut(&pid).unwrap();
            if !fresh && dt > 0.0 {
                let dc = ru.cpu_abs.saturating_sub(e.prev_cpu) as f64 * ratio / 1e9;
                e.cpu = (dc / dt * 100.0) as f32;
                e.rd = (ru.disk_r.saturating_sub(e.prev_r) as f64 / dt) as f32;
                e.wr = (ru.disk_w.saturating_sub(e.prev_w) as f64 / dt) as f32;
            }
            e.prev_cpu = ru.cpu_abs;
            e.prev_r = ru.disk_r;
            e.prev_w = ru.disk_w;
            e.mem = ru.footprint;
            e.cpu_secs = ru.cpu_abs as f64 * ratio / 1e9;
            e.seen = tick;
        }
        self.pidbuf = pids;

        // exits
        let mut exited = vec![];
        self.procs.retain(|_, e| {
            if e.seen != tick {
                // only real workers: alive ≥ 5 s and using some CPU or memory (not `sleep`, shells, probes)
                let up = if e.start_sec > 0 { wall - e.start_sec as f64 } else { 0.0 };
                if e.kind == Kind::Project && up >= 5.0 && (e.cpu_secs >= 0.5 || e.mem >= 50_000_000) {
                    exited.push((e.project.clone().unwrap_or_default(), e.pid, e.name.clone()));
                }
                false
            } else {
                true
            }
        });

        // threads only when someone looks at them (Ops view)
        if self.want_threads {
            for e in self.procs.values_mut() {
                if e.kind != Kind::Other {
                    e.threads = sys::threads(e.pid);
                }
            }
        }

        // group
        let mut groups: HashMap<String, ProjectGroup> = HashMap::new();
        let mut others: HashMap<String, OtherApp> = HashMap::new();
        let mut user_cpu = 0f32;
        let (mut self_cpu, mut self_mem) = (0f32, 0u64);
        for e in self.procs.values() {
            user_cpu += e.cpu;
            if e.pid == self.me {
                self_cpu = e.cpu;
                self_mem = e.mem;
            }
            let up = if e.start_sec > 0 { (wall - e.start_sec as f64).max(0.0) } else { 0.0 };
            // started by an agent outside the roots: counts toward the project its agent works in
            let agent_proj = if e.kind == Kind::Other { self.agent_project(e) } else { None };
            let kind = if agent_proj.is_some() { Kind::Project } else { e.kind };
            match kind {
                Kind::Other => {
                    let o = others.entry(e.app.clone()).or_insert_with(|| OtherApp { name: e.app.clone(), ..Default::default() });
                    o.cpu += e.cpu;
                    o.mem += e.mem;
                    o.n += 1;
                }
                Kind::Project | Kind::Claude => {
                    let pname = e.project.clone().or(agent_proj).unwrap_or_default();
                    let g =
                        groups.entry(pname.clone()).or_insert_with(|| ProjectGroup { name: pname.clone(), scratch: pname == "scratch", ..Default::default() });
                    g.cpu += e.cpu;
                    g.mem += e.mem;
                    g.rd += e.rd;
                    g.wr += e.wr;
                    g.cpu_secs += e.cpu_secs;
                    g.up_secs = g.up_secs.max(up);
                    if e.kind == Kind::Claude {
                        g.cc += 1;
                        g.cc_cpu += e.cpu;
                        g.cc_mem += e.mem;
                        // a session is a claude process whose parent is not claude
                        let parent_is_claude = self.procs.get(&e.ppid).map(|p| p.kind == Kind::Claude).unwrap_or(false);
                        if !parent_is_claude {
                            g.cc_sessions += 1;
                        }
                    } else {
                        if let Some(a) = &e.agent {
                            match g.agents.iter_mut().find(|u| u.session == a.short()) {
                                Some(u) => {
                                    u.procs += 1;
                                    u.cpu += e.cpu;
                                    u.mem += e.mem;
                                }
                                None => g.agents.push(AgentUse {
                                    kind: a.kind.clone(),
                                    session: a.short().into(),
                                    agent_pid: a.agent_pid,
                                    procs: 1,
                                    cpu: e.cpu,
                                    mem: e.mem,
                                }),
                            }
                        }
                        g.procs.push(ProcRow {
                            pid: e.pid,
                            name: e.name.clone(),
                            detail: short_args(&e.args, &self.home),
                            cpu: e.cpu,
                            mem: e.mem,
                            rd: e.rd,
                            wr: e.wr,
                            cpu_secs: e.cpu_secs,
                            up_secs: up,
                            threads: e.threads,
                            cwd: e.cwd.clone(),
                            agent: e.agent.as_ref().map(|a| a.short().to_string()),
                        });
                    }
                }
            }
        }
        let mut projects: Vec<ProjectGroup> = groups.into_values().collect();
        for g in projects.iter_mut() {
            g.root = if g.scratch { PathBuf::new() } else { self.root_of(&g.name) };
            g.agents.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal).then(a.session.cmp(&b.session)));
            g.procs.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal).then(a.pid.cmp(&b.pid)));
        }
        projects.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal));
        let mut others: Vec<OtherApp> = others.into_values().collect();
        others.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal));
        others.truncate(12);

        // cores
        let (cores, n_e, machine) = self.core_load();

        Snapshot {
            when: wall,
            projects,
            others,
            user_cpu,
            n_e,
            kinds: self.kinds,
            cores,
            machine,
            mem: sys::memory(self.memtotal, self.page),
            gpu: self.gpu_load(),
            net: self.net(),
            thermal: self.thermal.level(),
            load: sys::loadavg(),
            nprocs: self.pidbuf.len(),
            uptime: (wall - self.boot as f64).max(0.0),
            self_cpu,
            self_mem,
            exited,
            cost_ms: t0.elapsed().as_secs_f64() * 1000.0,
            light: false,
        }
    }
}

pub fn basename(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// "Google Chrome Helper (Renderer)" inside Google Chrome.app → "Google Chrome".
fn app_name(path: &str, name: &str) -> String {
    if let Some(i) = path.find(".app/") {
        let before = &path[..i];
        let n = basename(before);
        if !n.is_empty() {
            return n.to_string();
        }
    }
    if name.is_empty() { basename(path).to_string() } else { name.to_string() }
}

fn short_args(args: &[String], home: &str) -> String {
    // drop the interpreter, keep script + first few args
    let mut out = vec![];
    let mut it = args.iter().skip(1).peekable();
    while let Some(a) = it.next() {
        if a == "-c" {
            if let Some(code) = it.next() {
                if code.contains("multiprocessing.spawn") {
                    return "mp worker".into();
                }
                if code.contains("resource_tracker") {
                    return "mp tracker".into();
                }
                out.push("-c …".into());
            }
            continue;
        }
        if a.starts_with('-') && a.len() <= 3 && out.is_empty() {
            continue;
        }
        let s = a.replace(home, "~");
        out.push(basename_if_long(&s));
        if out.len() >= 3 {
            break;
        }
    }
    out.join(" ")
}

fn basename_if_long(s: &str) -> String {
    if s.len() > 24 && s.contains('/') { basename(s).to_string() } else { s.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slow kind comes first whatever order the machine lists its cores in, each with its own
    /// load, and a core that has just come on has no other's counts.
    #[test]
    fn the_slow_cores_come_first() {
        let prev = [(0, 0); 4];
        let cur = [(90, 100), (80, 100), (10, 100), (20, 100)];
        // hybrid x86 lists the fast ones first
        assert_eq!(load_of(&prev, &cur, &[false, false, true, true]), (vec![0.1, 0.2, 0.9, 0.8], 2, 0.5));
        // Apple Silicon the slow ones
        assert_eq!(load_of(&prev, &cur, &[true, true, false, false]), (vec![0.9, 0.8, 0.1, 0.2], 2, 0.5));
        // one kind; nothing has passed since the last reading
        assert_eq!(load_of(&prev, &cur, &[false; 4]), (vec![0.9, 0.8, 0.1, 0.2], 0, 0.5));
        assert_eq!(load_of(&cur, &cur, &[false; 4]), (vec![0.0; 4], 0, 0.0));
    }

    #[test]
    fn this_machines_cores() {
        let mut c = Collector::new(&[]);
        let (cores, n, _) = c.core_load();
        assert!(!cores.is_empty() && n < cores.len());
        assert_eq!(c.slow.iter().filter(|s| **s).count(), n);
    }
}
