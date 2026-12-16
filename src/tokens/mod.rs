//! AI token usage per project, read from coding agents' local logs (Claude Code, Codex CLI,
//! Gemini CLI). Read-only, offline, no subprocesses. See docs/tokens.md.
//!
//! A background thread finds the agents' log files, reads only what was appended since last time
//! (byte offset + a fingerprint of the file's start), drops repeated and copied rows, and keeps
//! day buckets per (agent, project, model). The first scan is paced (≤ 4 ms slices, ~15% of one
//! core); afterwards it stats the recently active files every 2 s, re-reads changed folders every
//! 10 s and stats everything every 5 min. State is cached in ~/.cache/rootop/tokens-v3.json (0600):
//! numbers, project names and log file paths only, never message text (the board's `peek` keeps
//! a few short lines of live sessions in memory only).

mod claude;
mod codex;
pub mod detail;
mod gemini;
pub mod page;
pub mod peek;
pub mod prices;
pub mod source;
pub mod state;
mod store;
pub mod story;
pub(crate) mod util;

use serde::{Deserialize, Serialize};
use source::{Ctx, Layout, Row, Source, Usage};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use store::Store;
use util::now;

// ------------------------------------------------------------------ published summary

#[derive(Clone, Debug, Default)]
pub struct ProjTok {
    pub today: Usage,
    /// work tokens per local day, 6 days ago … today
    pub week: [u64; 7],
    pub all: u64,
    /// work tokens per minute over the last 5 minutes
    pub rate: f32,
    /// rows in the last 2 minutes
    pub live: bool,
    /// (agent, model family, work tokens) today and over 7 days, biggest first
    pub models_today: Vec<(String, String, u64)>,
    pub models_week: Vec<(String, String, u64)>,
    /// estimated USD today (known models only); `cost_unknown` = some tokens had no price
    pub cost_today: f64,
    pub cost_unknown: bool,
    /// turns its agents finished today (see `store::Fin`), and the latest few, newest first
    pub done: u32,
    pub fins: Vec<Finish>,
}

/// A turn an agent finished: when it ended and how long it took (seconds), and whose it was (the
/// session's id, hashed with `util::fnv`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Finish {
    pub end: f64,
    pub secs: f64,
    pub sess: u64,
}
/// How many of the latest ones a project keeps.
pub const FINS: usize = 8;

/// v2: what an agent session is doing right now, from the tail of its own log.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AgentState {
    /// not seen recently / unknown
    #[default]
    Idle,
    /// generating or running a tool
    Working,
    /// blocked on the user: a tool call waiting for approval, or a question to answer
    Waiting,
    /// finished its turn; the next move is the user's
    YourTurn,
}

#[derive(Clone, Debug, Default)]
pub struct SessTok {
    pub agent: String,
    pub id: String,
    pub project: String,
    pub model: String,
    pub today: u64,
    pub rate: f32,
    pub last_ts: f64,
    /// v2: live state, and since when (unix seconds)
    pub state: AgentState,
    pub state_since: f64,
    // v2 trails: what a working session is doing (its current / last tool kind), since when
    pub activity: state::Activity,
    pub act_since: f64,
    /// the newest log entry of any kind (a tool result counts): how long a working session has
    /// been silent
    pub log_ts: f64,
    /// sessions on the board: title, ask, branch, last message (memory only, see `peek.rs`)
    pub peek: Option<Arc<peek::Peek>>,
}

#[derive(Clone, Debug, Default)]
pub struct Summary {
    /// agents whose log folders exist
    pub agents: Vec<String>,
    pub scanning: bool,
    pub files: usize,
    pub pending: usize,
    pub projects: HashMap<String, ProjTok>,
    pub total: ProjTok,
    pub sessions: Vec<SessTok>,
    /// the token page (built by the reader; shared, so copying the summary stays cheap)
    pub page: Arc<page::Page>,
    /// the reader has published at least once (until then "no logs" would be a guess)
    pub ready: bool,
}
impl Summary {
    pub fn any(&self) -> bool {
        !self.agents.is_empty()
    }
}

pub struct Tokens {
    pub sh: Arc<Mutex<Summary>>,
}

impl Tokens {
    /// Start the background reader. `roots`: the project roots (absolute).
    pub fn start(roots: Vec<String>) -> Self {
        let sh = Arc::new(Mutex::new(Summary::default()));
        let sh2 = sh.clone();
        let _ = std::thread::Builder::new().name("rootop-tokens".into()).spawn(move || {
            set_background();
            let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
            let srcs = source::all(&home, &roots);
            let mut sc = Scanner::new(srcs, roots, sh2);
            sc.run();
        });
        Tokens { sh }
    }

    /// Synthetic numbers for `--demo` (made-up project and sessions).
    pub fn demo() -> Self {
        Tokens { sh: Arc::new(Mutex::new(demo_summary(now(), 0.0))) }
    }

    /// `phase`: seconds into the demo's 96 s cycle (scripts the sessions' live states).
    pub fn tick_demo(&self, t: f64, phase: f64) {
        if let Ok(mut g) = self.sh.lock() {
            *g = demo_summary(t, phase);
        }
    }
}

/// The demo sessions' scripted states: ◆a3f9c1 waits for a permission from 30 s to 50 s,
/// ◆7be204 asks a question from 38 s to 50 s and ends its turn at 76 s (your turn).
fn demo_state(t: f64, phase: f64, script: &[(f64, AgentState)]) -> (AgentState, f64) {
    let mut cur = (AgentState::Working, t - phase);
    for &(at, s) in script {
        if phase >= at {
            cur = (s, t - (phase - at));
        }
    }
    cur
}

// v2 trails: the demo sessions' tool sequences over the 96 s cycle (the waits above take
// precedence while they last). All six flights play in the calm first half minute:
// ◆a3f9c1 thinks 0-8 s, runs 8-18 s, edits 18-30 s (then waits; delegates 50-66 s, reads,
// edits, browses); ◆7be204 browses 0-8 s, delegates 8-20 s (sister bee), reads 20-28 s,
// edits 28-38 s, then runs, thinks and reads until its turn ends at 76 s.
fn demo_act(t: f64, phase: f64, script: &[(f64, state::Activity)]) -> (state::Activity, f64) {
    let mut cur = (state::Activity::Thinking, t - phase);
    for &(at, a) in script {
        if phase >= at {
            cur = (a, t - (phase - at));
        }
    }
    cur
}
// v2 trails
const DEMO_ACT_A: [(f64, state::Activity); 7] = {
    use state::Activity::*;
    [(0.0, Thinking), (8.0, Running), (18.0, Writing), (50.0, Delegating), (66.0, Reading), (76.0, Writing), (86.0, Web)]
};
const DEMO_ACT_B: [(f64, state::Activity); 7] = {
    use state::Activity::*;
    [(0.0, Web), (8.0, Delegating), (20.0, Reading), (28.0, Writing), (50.0, Running), (62.0, Thinking), (70.0, Reading)]
};

pub(crate) fn demo_summary(t: f64, phase: f64) -> Summary {
    let wave = (0.5 + 0.5 * (t * 0.05).sin()) as f32;
    let today = 1_200_000 + ((t % 600.0) * 900.0) as u64;
    let mk = |today: u64, week: [u64; 7], rate: f32, live: bool, models: Vec<(&str, &str, u64)>| {
        let mt: Vec<(String, String, u64)> = models.iter().map(|(a, m, v)| (a.to_string(), m.to_string(), *v)).collect();
        ProjTok {
            today: Usage { input: today / 10, output: today / 5, cache_read: today * 12, cache_write_5m: today * 7 / 10, cache_write_1h: 0 },
            week,
            all: week.iter().sum::<u64>() * 5,
            rate,
            live,
            models_week: mt.clone(),
            models_today: mt,
            cost_today: today as f64 * 6e-6,
            cost_unknown: false,
            ..Default::default()
        }
    };
    let lab = mk(
        today,
        [700_000, 1_900_000, 400_000, 2_300_000, 1_100_000, 1_500_000, today],
        9_000.0 + 14_000.0 * wave,
        true,
        vec![("claude", "opus", today * 8 / 10), ("claude", "sonnet", today * 15 / 100), ("codex", "gpt-5", today * 5 / 100)],
    );
    let web =
        mk(340_000, [200_000, 0, 600_000, 150_000, 0, 900_000, 340_000], 0.0, false, vec![("claude", "sonnet", 300_000), ("gemini", "gemini-pro", 40_000)]);
    let mut total = lab.clone();
    total.today.add(&web.today);
    for i in 0..7 {
        total.week[i] += web.week[i];
    }
    total.all += web.all;
    total.models_today = vec![
        ("claude".into(), "opus".into(), today * 8 / 10),
        ("claude".into(), "sonnet".into(), today * 15 / 100 + 300_000),
        ("codex".into(), "gpt-5".into(), today * 5 / 100),
        ("gemini".into(), "gemini-pro".into(), 40_000),
    ];
    total.models_week = total.models_today.clone();
    total.cost_today = lab.cost_today + web.cost_today;
    let mut projects = HashMap::new();
    projects.insert("demo-lab".to_string(), lab);
    use AgentState::*;
    let s1 = demo_state(t, phase, &[(30.0, Waiting), (50.0, Working)]);
    let s2 = demo_state(t, phase, &[(38.0, Waiting), (50.0, Working), (76.0, YourTurn)]);
    projects.insert("web-app".to_string(), web);
    let (a1, a2) = (demo_act(t, phase, &DEMO_ACT_A), demo_act(t, phase, &DEMO_ACT_B)); // v2 trails
    let mut s = Summary {
        agents: vec!["claude".into(), "codex".into(), "gemini".into()],
        scanning: false,
        files: 42,
        pending: 0,
        projects,
        total,
        sessions: vec![
            SessTok {
                agent: "claude".into(),
                id: "a3f9c1d2".into(),
                project: "demo-lab".into(),
                model: "opus".into(),
                today: today * 6 / 10,
                rate: 7_000.0 + 9_000.0 * wave,
                last_ts: t - 5.0,
                state: s1.0,
                state_since: s1.1,
                activity: a1.0, // v2 trails
                act_since: a1.1,
                log_ts: t - 5.0,
                peek: None,
            },
            SessTok {
                agent: "claude".into(),
                id: "7be20419".into(),
                project: "demo-lab".into(),
                model: "sonnet".into(),
                today: today * 3 / 10,
                rate: 2_000.0 * wave,
                last_ts: t - 40.0,
                state: s2.0,
                state_since: s2.1,
                activity: a2.0, // v2 trails
                act_since: a2.1,
                log_ts: t - 40.0,
                peek: None,
            },
        ],
        page: Default::default(),
        ready: true,
    };
    s.page = Arc::new(page::demo(t, &s.sessions, &s.total, &s.projects));
    s
}

#[cfg(target_os = "macos")]
fn set_background() {
    unsafe extern "C" {
        fn pthread_set_qos_class_self_np(qos: u32, rel: libc::c_int) -> libc::c_int;
    }
    unsafe {
        // utility, not background: background QoS throttles file reads so hard that the first
        // scan crawls; the pacer already caps CPU at ~15% of one core
        pthread_set_qos_class_self_np(0x11 /* QOS_CLASS_UTILITY */, 0);
    }
}
#[cfg(not(target_os = "macos"))]
fn set_background() {
    unsafe {
        libc::nice(10);
    }
}

fn thread_cpu() -> f64 {
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    ts.tv_sec as f64 + ts.tv_nsec as f64 * 1e-9
}

/// Keeps a busy loop at `duty` of one core: after ≥ 4 ms of CPU, sleep in proportion.
struct Pacer {
    duty: f64,
    start: f64,
}
impl Pacer {
    fn step(&mut self) {
        let busy = thread_cpu() - self.start;
        if busy >= 0.004 {
            std::thread::sleep(Duration::from_secs_f64(busy * (1.0 / self.duty - 1.0)));
            self.start = thread_cpu();
        }
    }
}

// ------------------------------------------------------------------ per-file state

const LINE_CAP: usize = 1 << 20; // longer lines are skipped without buffering
const CHUNK: usize = 256 << 10;
const FP_LEN: u64 = 4096;
const WHOLE_CAP: u64 = 16 << 20;
const CACHE_VERSION: u32 = 3;
/// The v2 cache (`tokens.json`) had no hourly or per-session detail. It is left as it is (older
/// builds keep using it); on the first start without a v3 cache the logs are read again, and the
/// v2 day buckets fill in only the days the logs no longer reach (`Store::carry`).
const CACHE_V2: u32 = 2;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct FileState {
    path: String,
    agent: u8,
    birth: f64,
    size: u64,
    mtime: f64,
    offset: u64,
    fp: u64,
    fp_len: u64,
    last_ts: f64,
    /// rewrite rule: after a file was rewritten, only rows newer than this count
    floor: f64,
    /// recent response keys and what was counted for them (streamed duplicates)
    ring: Vec<(u64, Usage)>,
    /// Whole files: messages of the last 10 minutes and what was counted
    #[serde(default)]
    seen: Vec<(u64, f64, Usage)>,
    ctx: Ctx,
    kept: u32,
    dropped: u32,
    no_birth: bool,
    #[serde(default)]
    gone: bool,
    /// `offset` sits inside an oversized line that is being skipped up to its newline
    #[serde(default)]
    skipping: bool,
}

#[derive(Serialize, Deserialize)]
struct Cache {
    version: u32,
    roots: Vec<String>,
    files: HashMap<u64, FileState>,
    store: Store,
}

fn cache_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
    PathBuf::from(format!("{home}/.cache/rootop/tokens-v3.json"))
}

/// The v2 cache, read once to carry its history over.
fn cache_path_v2() -> PathBuf {
    cache_path().with_file_name("tokens.json")
}

fn secs(t: std::io::Result<std::time::SystemTime>) -> f64 {
    t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

fn fingerprint(path: &str, len: u64) -> Option<u64> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut b = vec![0u8; len as usize];
    f.read_exact(&mut b).ok()?;
    Some(util::fnv(&b))
}

// ------------------------------------------------------------------ scanner

struct Scanner {
    srcs: Vec<Box<dyn Source>>,
    roots: Vec<String>,
    /// keyed by a hash of the source's file key (the path, or the file name for Codex)
    files: HashMap<u64, FileState>,
    /// folder → (agent, mtime)
    dirs: HashMap<String, (u8, f64)>,
    store: Store,
    sh: Arc<Mutex<Summary>>,
    buf: Vec<u8>,
    line: Vec<u8>,
    rows: Vec<Row>,
    dirty: bool,
    pacer: Pacer,
    /// the "chatgpt" agent's index: rows of ChatGPT work chats (see `Row::chat`) count there
    chat: u8,
    /// present sessions' peeks by log path: (size when peeked, when, the peek); memory only
    peeks: HashMap<String, (u64, f64, Arc<peek::Peek>)>,
    /// Codex's own names for its threads
    names: peek::Names,
    /// the present sessions' stories, told on as their logs grow; memory only
    tellers: story::Tellers,
}

/// The "chatgpt" agent's index among the sources.
fn chat_index(srcs: &[Box<dyn Source>]) -> u8 {
    srcs.iter().position(|s| s.name() == "chatgpt").unwrap_or(0) as u8
}

impl Scanner {
    fn new(srcs: Vec<Box<dyn Source>>, roots: Vec<String>, sh: Arc<Mutex<Summary>>) -> Self {
        let chat = chat_index(&srcs);
        let mut s = Scanner {
            chat,
            srcs,
            roots,
            files: HashMap::new(),
            dirs: HashMap::new(),
            store: Store::default(),
            sh,
            buf: Vec::new(),
            line: Vec::new(),
            rows: Vec::new(),
            dirty: false,
            pacer: Pacer { duty: 0.15, start: thread_cpu() },
            peeks: HashMap::new(),
            names: Default::default(),
            tellers: Default::default(),
        };
        let load = |p: PathBuf| -> Option<Cache> {
            let f = std::fs::File::open(p).ok()?;
            serde_json::from_reader::<_, Cache>(std::io::BufReader::with_capacity(32 << 10, f)).ok()
        };
        if let Some(c) = load(cache_path()).or_else(|| load(cache_path_v2()))
            && c.roots == s.roots
        {
            if c.version == CACHE_VERSION {
                s.files = c.files;
                s.store = c.store;
                s.forget_quiet();
            } else if c.version == CACHE_V2 {
                let old = c.store;
                for ((a, p, m, d), g) in old.buckets {
                    let name = |v: &Vec<String>, i: u16| v.get(i as usize).cloned().unwrap_or_default();
                    let (p, m) = s.store.intern_names(&name(&old.projects, p), &name(&old.models, m));
                    s.store.carry.insert((a, p, m, d), g);
                }
            }
        }
        s
    }

    /// Drop the duplicate-detection state of files quiet for an hour (streamed copies of a
    /// response arrive within seconds), keeping the per-file table small.
    fn forget_quiet(&mut self) {
        let t = now();
        for st in self.files.values_mut() {
            if t - st.mtime > 3600.0 {
                st.ring = Vec::new();
                st.seen = Vec::new();
            }
        }
    }

    fn save(&mut self) {
        let c = Cache { version: CACHE_VERSION, roots: self.roots.clone(), files: std::mem::take(&mut self.files), store: std::mem::take(&mut self.store) };
        let p = cache_path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        // streamed straight to the file (no in-memory copy of the whole cache)
        let tmp = p.with_extension("json.tmp");
        use std::os::unix::fs::OpenOptionsExt;
        if let Ok(f) = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp) {
            use std::io::Write;
            let mut w = std::io::BufWriter::with_capacity(32 << 10, f);
            if serde_json::to_writer(&mut w, &c).is_ok() && w.flush().is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
        self.files = c.files;
        self.store = c.store;
        self.dirty = false;
    }

    /// Walk a folder tree, registering folders and wanted files (paced).
    fn walk(&mut self, agent: u8, dir: &str) {
        let Ok(md) = std::fs::metadata(dir) else { return };
        self.dirs.insert(dir.to_string(), (agent, secs(md.modified())));
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut subdirs = vec![];
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let p = e.path();
            if ft.is_dir() {
                let ps = p.to_string_lossy().into_owned();
                if !self.dirs.contains_key(&ps) {
                    subdirs.push(ps);
                }
            } else if ft.is_file() && self.srcs[agent as usize].wants(&p) {
                self.register(agent, &p);
            }
        }
        self.pacer.step();
        for d in subdirs {
            self.walk(agent, &d);
        }
    }

    fn register(&mut self, agent: u8, p: &Path) {
        let key = util::fnv(self.srcs[agent as usize].file_key(p).as_bytes());
        let ps = p.to_string_lossy().into_owned();
        let st = self.files.entry(key).or_insert_with(|| FileState { path: ps.clone(), agent, ..Default::default() });
        if st.path != ps {
            // moved (e.g. archived): same content, new place
            st.path = ps;
        }
        st.gone = false;
    }

    /// Re-read folders whose mtime changed (new files or sub-folders).
    /// `all = false`: only folders changed in the last week plus the agents' top two levels
    /// (where new projects and sessions appear); `all = true`: every known folder.
    fn check_dirs(&mut self, all: bool) {
        let t = now();
        let tops: Vec<String> = self.srcs.iter().flat_map(|s| s.dirs()).collect();
        let mut changed = vec![];
        for (d, (agent, mt)) in self.dirs.iter() {
            let shallow = tops.iter().any(|r| d.strip_prefix(r.as_str()).map(|rest| rest.matches('/').count() <= 1).unwrap_or(false));
            if !all && !shallow && t - *mt > 7.0 * 86400.0 {
                continue;
            }
            match std::fs::metadata(d) {
                Ok(md) if secs(md.modified()) != *mt => changed.push((d.clone(), *agent)),
                Err(_) => changed.push((d.clone(), *agent)),
                _ => {}
            }
        }
        for (d, agent) in changed {
            self.dirs.remove(&d);
            self.walk(agent, &d);
        }
        // agents installed after start
        for (i, s) in self.srcs.iter().enumerate() {
            for d in s.dirs() {
                if !self.dirs.contains_key(&d) && Path::new(&d).is_dir() {
                    self.dirs.insert(d.clone(), (i as u8, -1.0));
                }
            }
        }
    }

    /// Keys of files whose size or mtime differs from what was read. `hot_only`: just the files
    /// touched in the last 10 minutes.
    fn changed(&mut self, hot_only: bool) -> Vec<u64> {
        let t = now();
        let mut out: Vec<(f64, u64)> = vec![];
        for (k, st) in self.files.iter_mut() {
            if st.gone || (hot_only && t - st.mtime > 600.0 && st.size != 0) {
                continue;
            }
            match std::fs::metadata(&st.path) {
                Ok(md) => {
                    let (sz, mt) = (md.len(), secs(md.modified()));
                    if sz != st.size || mt != st.mtime {
                        out.push((mt, *k));
                    }
                }
                Err(_) => st.gone = true,
            }
        }
        out.sort_by(|a, b| b.0.total_cmp(&a.0)); // newest first: today fills in first
        out.into_iter().map(|x| x.1).collect()
    }

    fn run(&mut self) {
        // initial discovery
        for i in 0..self.srcs.len() {
            for d in self.srcs[i].dirs() {
                if Path::new(&d).is_dir() {
                    self.walk(i as u8, &d);
                }
            }
        }
        let mut queue = self.changed(false);
        let (mut next_dirs, mut next_full, mut last_pub, mut last_save) = (now() + 10.0, now() + 300.0, 0.0, now());
        let mut dir_round = 0u32;
        loop {
            let scanning = queue.len() > 8;
            let read_any = !queue.is_empty();
            // work through the queue in paced slices, publishing progress every second
            while let Some(&k) = queue.first() {
                let more = self.process(k);
                if !more {
                    queue.remove(0);
                }
                self.pacer.step();
                if now() - last_pub > 1.0 {
                    self.publish(true, queue.len());
                    last_pub = now();
                }
                // keep progress across restarts during a long first scan
                if now() - last_save > 60.0 {
                    self.save();
                    last_save = now();
                }
            }
            if !self.store.fins_read {
                self.read_fins();
            }
            if !self.store.carry.is_empty() {
                // first pass after an upgrade is complete: keep the old days the logs no longer cover
                self.store.merge_carry();
                self.dirty = true;
            }
            let t = now();
            // publish when something was read, or every 30 s (rates decay, the day turns)
            if read_any || scanning || t - last_pub >= 30.0 {
                self.store.prune(t);
                self.publish(false, 0);
                last_pub = t;
            }
            if scanning {
                // the first scan is done: free its buffers and per-file state it no longer needs
                self.buf = Vec::new();
                self.line = Vec::new();
                self.forget_quiet();
            }
            if scanning || (self.dirty && t - last_save > 300.0) {
                self.save();
                last_save = t;
            }
            std::thread::sleep(Duration::from_secs(2));
            let t = now();
            if t >= next_dirs {
                dir_round += 1;
                self.check_dirs(dir_round.is_multiple_of(30));
                next_dirs = t + 10.0;
            }
            if t >= next_full {
                queue = self.changed(false);
                next_full = t + 300.0;
                self.forget_quiet();
            } else {
                queue = self.changed(true);
            }
        }
    }

    /// Read what's new in one file. Returns true when more remains (budget reached).
    fn process(&mut self, key: u64) -> bool {
        let Some(mut st) = self.files.remove(&key) else { return false };
        let more = self.process_file(&mut st);
        self.files.insert(key, st);
        self.dirty = true;
        more
    }

    fn process_file(&mut self, st: &mut FileState) -> bool {
        let Ok(md) = std::fs::metadata(&st.path) else {
            st.gone = true;
            return false;
        };
        let (size, mtime) = (md.len(), secs(md.modified()));
        if st.birth == 0.0 {
            st.birth = secs(md.created());
        }
        let src_layout = self.srcs[st.agent as usize].layout();
        if src_layout == Layout::Whole {
            self.read_whole(st, size, mtime);
            return false;
        }
        // rewritten in place (resume, compaction)? start over, counting only newer rows
        let rewritten = size < st.offset || (st.fp_len > 0 && fingerprint(&st.path, st.fp_len) != Some(st.fp));
        if rewritten {
            st.offset = 0;
            st.skipping = false;
            st.fp_len = 0;
            st.floor = st.last_ts;
            st.ctx = Ctx::default();
        }
        let first_pass = st.offset == 0;
        // (today's are read too: their finished turns count)
        st.ctx.live = now() - mtime < state::LIVE_S || mtime >= util::midnight(now());
        let Ok(mut f) = std::fs::File::open(&st.path) else { return false };
        if f.seek(SeekFrom::Start(st.offset)).is_err() {
            return false;
        }
        let want = CHUNK.min((size.saturating_sub(st.offset) as usize).next_power_of_two().max(16 << 10));
        if self.buf.len() < want {
            self.buf.resize(want, 0);
        }
        self.line.clear();
        let mut too_long = st.skipping;
        let mut pos = st.offset;
        let budget_end = st.offset + (8 << 20); // ≤ 8 MB per call, then yield to the queue
        let mut more = false;
        'read: while pos < size {
            if pos >= budget_end {
                more = true;
                if too_long {
                    // inside an oversized line: remember to skip the rest of it, so the next
                    // call makes progress instead of re-reading it
                    st.offset = pos;
                    st.skipping = true;
                }
                break;
            }
            let want = self.buf.len().min((size - pos) as usize);
            let n = match f.read(&mut self.buf[..want]) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            let mut s = 0;
            while s < n {
                match self.buf[s..n].iter().position(|&c| c == b'\n') {
                    Some(i) => {
                        if !too_long && self.line.len() + i <= LINE_CAP {
                            self.line.extend_from_slice(&self.buf[s..s + i]);
                            let line = std::mem::take(&mut self.line);
                            self.handle_line(st, &line, mtime);
                            self.line = line;
                        }
                        self.line.clear();
                        too_long = false;
                        st.skipping = false;
                        s += i + 1;
                        st.offset = pos + s as u64; // at a line start (or inside a skipped line)
                    }
                    None => {
                        if self.line.len() + (n - s) > LINE_CAP {
                            too_long = true;
                            self.line.clear();
                        } else if !too_long {
                            self.line.extend_from_slice(&self.buf[s..n]);
                        }
                        s = n;
                    }
                }
            }
            pos += n as u64;
            if self.pacer_due() {
                self.pacer.step();
            }
            if pos >= size {
                break 'read;
            }
        }
        if !more && too_long && pos > st.offset {
            // the file ends inside an oversized line (still being written): skip what's there
            st.offset = pos;
            st.skipping = true;
        }
        self.line.clear();
        if self.line.capacity() > LINE_CAP + 4096 {
            self.line = Vec::new();
        }
        // fingerprint the start of the file once enough of it was read
        if st.fp_len < FP_LEN && st.offset > st.fp_len {
            let l = st.offset.min(FP_LEN);
            if let Some(fp) = fingerprint(&st.path, l) {
                st.fp = fp;
                st.fp_len = l;
            }
        }
        if !more {
            st.size = size;
            st.mtime = mtime;
            // safety net for the birth rule: a restored file (modified before it was created)
            // whose rows were all treated as copies is counted after all
            if first_pass && st.kept == 0 && st.dropped > 0 && !st.no_birth && st.mtime < st.birth - 60.0 {
                st.no_birth = true;
                st.offset = 0;
                st.fp_len = 0;
                st.size = 0;
                st.dropped = 0;
                st.ctx = Ctx::default();
            }
        }
        more
    }

    /// A cache from before finished turns were counted: read today's logs once more for them.
    fn read_fins(&mut self) {
        use std::io::BufRead;
        let from = util::midnight(now());
        let files: Vec<(String, u8)> =
            self.files.values().filter(|f| !f.gone && f.mtime >= from && !f.path.contains("/subagents/")).map(|f| (f.path.clone(), f.agent)).collect();
        for (path, agent) in files {
            if self.srcs[agent as usize].layout() != Layout::Lines {
                continue;
            }
            let Ok(f) = std::fs::File::open(&path) else { continue };
            let mut r = std::io::BufReader::with_capacity(64 << 10, f);
            let (mut ctx, mut line, mut rows) = (Ctx { live: true, ..Default::default() }, vec![], vec![]);
            while matches!(r.read_until(b'\n', &mut line), Ok(n) if n > 0) {
                if line.len() <= LINE_CAP
                    && let Ok(s) = std::str::from_utf8(&line)
                {
                    let was = ctx.tail.last;
                    self.srcs[agent as usize].line(s.trim_end(), &mut ctx, &mut rows);
                    rows.clear();
                    if let Some((turn, end)) = ctx.tail.finished(was).filter(|t| t.1 >= from) {
                        self.store.finish(&ctx.cwd, &self.roots, turn, end, &ctx.session);
                    }
                }
                line.clear();
                self.pacer.step();
            }
        }
        self.store.fins_read = true;
        self.dirty = true;
    }

    fn pacer_due(&self) -> bool {
        thread_cpu() - self.pacer.start >= 0.004
    }

    fn handle_line(&mut self, st: &mut FileState, line: &[u8], mtime: f64) {
        let Ok(s) = std::str::from_utf8(line) else { return };
        self.rows.clear();
        let mut rows = std::mem::take(&mut self.rows);
        let was = st.ctx.tail.last;
        self.srcs[st.agent as usize].line(s, &mut st.ctx, &mut rows);
        let t = now();
        let sub = st.path.contains("/subagents/");
        if !sub && let Some((turn, end)) = st.ctx.tail.finished(was).filter(|x| t - x.1 < 2.0 * 86400.0) {
            self.store.finish(&st.ctx.cwd, &self.roots, turn, end, &st.ctx.session);
        }
        for mut r in rows.drain(..) {
            if r.ts == 0.0 {
                r.ts = mtime;
            }
            if r.ts <= st.floor {
                continue;
            }
            // history copied into a resumed session: rows older than the file itself
            if !st.no_birth && st.birth > 0.0 && r.ts < st.birth - 60.0 {
                st.dropped += 1;
                continue;
            }
            if r.key != 0 {
                if let Some(e) = st.ring.iter_mut().find(|e| e.0 == r.key) {
                    // another block of a streamed response: only what grew (and its tool calls)
                    let d = e.1.max_delta(&r.usage);
                    if !d.is_zero() || r.tools != [0; 6] {
                        self.store.add(if r.chat { self.chat } else { st.agent }, &r, &d, 0, &self.roots, t, sub);
                    }
                    continue;
                }
                st.ring.push((r.key, r.usage));
                if st.ring.len() > 4 {
                    st.ring.remove(0);
                }
            }
            self.store.add(if r.chat { self.chat } else { st.agent }, &r, &r.usage, 1, &self.roots, t, sub);
            st.kept += 1;
            st.last_ts = st.last_ts.max(r.ts);
        }
        self.rows = rows;
    }

    fn read_whole(&mut self, st: &mut FileState, size: u64, mtime: f64) {
        st.size = size;
        st.mtime = mtime;
        if size > WHOLE_CAP {
            return;
        }
        let Ok(doc) = std::fs::read(&st.path) else { return };
        let mut rows = std::mem::take(&mut self.rows);
        rows.clear();
        let path = PathBuf::from(&st.path);
        self.srcs[st.agent as usize].whole(&doc, &path, &mut st.ctx, &mut rows);
        let t = now();
        let horizon = st.last_ts - 600.0;
        let mut newest = st.last_ts;
        for mut r in rows.drain(..) {
            if r.ts == 0.0 {
                r.ts = mtime;
            }
            if r.ts <= horizon {
                continue;
            }
            if let Some(e) = st.seen.iter_mut().find(|e| e.0 == r.key) {
                let d = e.2.max_delta(&r.usage);
                if !d.is_zero() {
                    self.store.add(if r.chat { self.chat } else { st.agent }, &r, &d, 0, &self.roots, t, false);
                }
                continue;
            }
            if r.ts <= st.last_ts && st.last_ts > 0.0 && st.seen.is_empty() {
                continue; // counted before the seen-list existed
            }
            st.seen.push((r.key, r.ts, r.usage));
            self.store.add(if r.chat { self.chat } else { st.agent }, &r, &r.usage, 1, &self.roots, t, false);
            newest = newest.max(r.ts);
        }
        st.last_ts = newest;
        let h = st.last_ts - 600.0;
        st.seen.retain(|e| e.1 > h);
        self.rows = rows;
    }

    /// Peek at the logs of the sessions written in the last hour (the board's present ones):
    /// again only when a log grew, at most every `peek::EVERY_S`. Returns session → peek.
    fn peek_present(&mut self) -> HashMap<String, Arc<peek::Peek>> {
        let t = now();
        let mut out = HashMap::new();
        let mut keep = std::collections::HashSet::new();
        for f in self.files.values() {
            let src = self.srcs.get(f.agent as usize).map(|s| s.name());
            if f.ctx.session.is_empty() || t - f.mtime > 3600.0 || !matches!(src, Some("claude" | "codex" | "gemini")) {
                continue;
            }
            // Claude: the main transcript (sub-agents write `agent-*.jsonl` beside it)
            if src == Some("claude") && Path::new(&f.path).file_stem().and_then(|s| s.to_str()) != Some(f.ctx.session.as_str()) {
                continue;
            }
            keep.insert(f.path.clone());
            // (Codex names a thread some time after it began, or you do: no log grows for it)
            let name = if src == Some("codex") {
                self.names.refresh(&f.path);
                self.names.of(&f.ctx.session)
            } else {
                None
            };
            let last = self.peeks.get(&f.path);
            let fresh = last.is_some_and(|(size, at, p)| (*size == f.size || t - at < peek::EVERY_S) && (name.is_none() || name == p.title.as_ref()));
            if !fresh {
                let seen = last.map(|(size, _, p)| (*size, &**p));
                let mut p = match src {
                    Some("claude") => peek::claude(&f.path, seen),
                    Some("codex") => peek::codex(&f.path, name, seen),
                    _ if f.size <= WHOLE_CAP => peek::gemini(&f.path, seen),
                    _ => Default::default(),
                };
                if f.size <= WHOLE_CAP || src != Some("gemini") {
                    p.story = Some(Arc::new(self.tellers.follow(src.unwrap_or(""), &f.path)));
                }
                self.peeks.insert(f.path.clone(), (f.size, t, Arc::new(p)));
            }
            if let Some((_, _, p)) = self.peeks.get(&f.path) {
                out.insert(f.ctx.session.clone(), p.clone());
            }
        }
        self.peeks.retain(|k, _| keep.contains(k));
        self.tellers.retain(|k| keep.contains(k));
        out
    }

    fn publish(&mut self, scanning: bool, pending: usize) {
        let peeks = if scanning { HashMap::new() } else { self.peek_present() };
        let s = summarize(&self.store, &self.srcs, &self.files, &peeks, scanning, pending);
        if let Ok(mut g) = self.sh.lock() {
            *g = s;
        }
    }
}

fn summarize(
    store: &Store,
    srcs: &[Box<dyn Source>],
    files: &HashMap<u64, FileState>,
    peeks: &HashMap<String, Arc<peek::Peek>>,
    scanning: bool,
    pending: usize,
) -> Summary {
    let t = now();
    let today = util::today();
    let mut out = Summary {
        agents: srcs.iter().filter(|s| s.dirs().iter().any(|d| Path::new(d).is_dir())).map(|s| s.name().to_string()).collect(),
        scanning,
        files: files.len(),
        pending,
        ready: true,
        ..Default::default()
    };
    let agent = |a: u8| srcs.get(a as usize).map(|s| s.name()).unwrap_or("?").to_string();
    let mut mt: HashMap<(String, String, String), (u64, u64)> = HashMap::new(); // (project, agent, family) → (today, week)
    for ((a, p, m, day), g) in &store.buckets {
        let pn = store.projects.get(*p as usize).cloned().unwrap_or_default();
        let model = store.models.get(*m as usize).map(|s| s.as_str()).unwrap_or("");
        let w = g.u.work();
        let age = today - day;
        let apply = |e: &mut ProjTok| {
            e.all += w;
            if (0..7).contains(&age) {
                e.week[(6 - age) as usize] += w;
            }
            if age == 0 {
                e.today.add(&g.u);
                match prices::value(model, *day, &g.u, &g.long) {
                    Some(c) => e.cost_today += c,
                    None => e.cost_unknown = true,
                }
            }
        };
        apply(out.projects.entry(pn.clone()).or_default());
        apply(&mut out.total);
        if (0..7).contains(&age) {
            let fam = source::family(model);
            for pk in [pn.clone(), String::new()] {
                let v = mt.entry((pk, agent(*a), fam.clone())).or_default();
                if age == 0 {
                    v.0 += w;
                }
                v.1 += w;
            }
        }
    }
    for ((pk, ag, fam), (td, wk)) in mt {
        let e = if pk.is_empty() { &mut out.total } else { out.projects.entry(pk).or_default() };
        if td > 0 {
            e.models_today.push((ag.clone(), fam.clone(), td));
        }
        e.models_week.push((ag, fam, wk));
    }
    for e in out.projects.values_mut().chain(std::iter::once(&mut out.total)) {
        e.models_today.sort_by_key(|m| std::cmp::Reverse(m.2));
        e.models_week.sort_by_key(|m| std::cmp::Reverse(m.2));
    }
    // finished turns: today's, the latest first
    let from = util::midnight(t);
    for f in store.fins.iter().rev().filter(|f| f.end >= from) {
        let e = out.projects.entry(store.projects.get(f.proj as usize).cloned().unwrap_or_default()).or_default();
        for e in [e, &mut out.total] {
            e.done += 1;
            if e.fins.len() < FINS {
                e.fins.push(Finish { end: f.end, secs: f.end - f.turn, sess: f.sess });
            }
        }
    }
    // live rate
    let mut srate: HashMap<u64, f32> = HashMap::new();
    for (ts, _a, p, sh, w) in &store.recent {
        if t - ts > 300.0 {
            continue;
        }
        let pn = store.projects.get(*p as usize).cloned().unwrap_or_default();
        let r = *w as f32 / 5.0;
        let e = out.projects.entry(pn).or_default();
        e.rate += r;
        out.total.rate += r;
        if t - ts < 120.0 {
            e.live = true;
            out.total.live = true;
        }
        *srate.entry(*sh).or_default() += r;
    }
    // v2: live state per Claude Code session (main transcript and sub-agents merged)
    let mut states: HashMap<&str, (AgentState, f64)> = HashMap::new();
    let mut acts: HashMap<&str, (state::Activity, f64)> = HashMap::new(); // v2 trails
    let mut log_ts: HashMap<&str, f64> = HashMap::new();
    for f in files.values() {
        // Claude Code and Codex logs (ChatGPT work chats included) carry a live state
        if f.ctx.tail.last == state::Last::None || f.ctx.session.is_empty() || !matches!(srcs.get(f.agent as usize).map(|s| s.name()), Some("claude" | "codex"))
        {
            continue;
        }
        let st = f.ctx.tail.state(t);
        let e = log_ts.entry(f.ctx.session.as_str()).or_insert(0.0);
        *e = e.max(f.ctx.tail.ts);
        let e = states.entry(f.ctx.session.as_str()).or_insert(st);
        *e = state::merge(*e, st);
        // v2 trails
        let a = f.ctx.tail.activity(t);
        let e = acts.entry(f.ctx.session.as_str()).or_insert(a);
        *e = state::merge_act(*e, a);
    }
    for (id, s) in &store.sessions {
        if t - s.last_ts > 7.0 * 86400.0 {
            continue;
        }
        let ag = agent(s.agent);
        let (state, state_since) = match states.get(id.as_str()) {
            Some(&x) => x,
            None if ag == "claude" => (AgentState::Idle, s.last_ts),
            None => state::by_activity(s.last_ts, t),
        };
        out.sessions.push(SessTok {
            agent: ag,
            id: id.clone(),
            project: store.projects.get(s.proj as usize).cloned().unwrap_or_default(),
            model: source::family(store.models.get(s.model as usize).map(|x| x.as_str()).unwrap_or("")),
            today: if s.day == today { s.today } else { 0 },
            rate: srate.get(&util::fnv(id.as_bytes())).copied().unwrap_or(0.0),
            last_ts: s.last_ts,
            state,
            state_since,
            // v2 trails
            activity: acts.get(id.as_str()).map(|a| a.0).unwrap_or_default(),
            act_since: acts.get(id.as_str()).map(|a| a.1).unwrap_or(0.0),
            log_ts: log_ts.get(id.as_str()).copied().unwrap_or(s.last_ts).max(s.last_ts),
            peek: peeks.get(id.as_str()).cloned(),
        });
    }
    out.sessions.sort_by(|a, b| b.last_ts.total_cmp(&a.last_ts));
    out.page = Arc::new(page::build(store, &agent, &out.sessions, t));
    out
}

// ------------------------------------------------------------------ tests (synthetic files)

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn line(id: &str, req: &str, ts: &str, out: u64) -> String {
        format!(
            r#"{{"type":"assistant","timestamp":"{ts}","cwd":"/h/code/app","sessionId":"s1","requestId":"{req}","message":{{"id":"{id}","model":"claude-sonnet-4-5","usage":{{"input_tokens":1,"output_tokens":{out},"cache_read_input_tokens":0,"cache_creation_input_tokens":0}}}}}}"#
        )
    }
    fn scanner() -> Scanner {
        let sh = Arc::new(Mutex::new(Summary::default()));
        let mut s = Scanner::new(vec![Box::new(claude::Claude { home: "/nonexistent".into() })], vec!["/h/code".into()], sh);
        s.files.clear();
        s.store = Store::default();
        s
    }
    fn total(s: &Scanner) -> u64 {
        s.store.buckets.values().map(|a| a.u.output).sum()
    }
    fn tmpfile(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rootop-tok-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_file(&d);
        d
    }
    fn now_iso(off: f64) -> String {
        let t = (now() + off) as i64;
        let (d, s) = (t.div_euclid(86400), t.rem_euclid(86400));
        // civil from days
        let z = d + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let dd = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = if m <= 2 { y + 1 } else { y };
        format!("{y:04}-{m:02}-{dd:02}T{:02}:{:02}:{:02}Z", s / 3600, s % 3600 / 60, s % 60)
    }

    // v2 trails: every flight plays, with the session working, in the demo's calm first half
    // minute
    #[test]
    fn demo_plays_every_flight_early() {
        use state::Activity::*;
        let mut seen = vec![];
        for p in 0..30 {
            for s in demo_summary(1000.0 + p as f64, p as f64).sessions {
                if s.state == AgentState::Working && !seen.contains(&s.activity) {
                    seen.push(s.activity);
                }
            }
        }
        for k in [Thinking, Reading, Writing, Running, Web, Delegating] {
            assert!(seen.contains(&k), "{k:?}");
        }
        assert!(demo_summary(0.0, 0.0).sessions.iter().any(|s| s.id.starts_with(crate::demo::LINKED_SESSION)));
    }

    #[test]
    fn tail_dedup_partial_and_rewrite() {
        let p = tmpfile("a.jsonl");
        let ts = now_iso(5.0);
        let mut f = std::fs::File::create(&p).unwrap();
        // two streamed copies of one response (second has more output), one other response,
        // a non-usage line, an oversized line, and a partial last line
        writeln!(f, "{}", line("m1", "r1", &ts, 10)).unwrap();
        writeln!(f, "{}", line("m1", "r1", &ts, 12)).unwrap();
        writeln!(f, r#"{{"type":"user","message":{{"content":"made-up"}}}}"#).unwrap();
        writeln!(f, "{}", "x".repeat(LINE_CAP + 10)).unwrap();
        writeln!(f, "{}", line("m2", "r2", &ts, 5)).unwrap();
        write!(f, "{}", &line("m3", "r3", &ts, 100)[..40]).unwrap();
        drop(f);
        let mut s = scanner();
        s.register(0, &p);
        let k = *s.files.keys().next().unwrap();
        while s.process(k) {}
        assert_eq!(total(&s), 17, "max-merged duplicate + second row, partial line not counted");
        // finish the partial line
        let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
        writeln!(f, "{}", &line("m3", "r3", &ts, 100)[40..]).unwrap();
        drop(f);
        while s.process(k) {}
        assert_eq!(total(&s), 117);
        // rewrite in place with the same history plus one new row: only the new row counts
        let ts2 = now_iso(30.0);
        let mut f = std::fs::File::create(&p).unwrap();
        writeln!(f, "{}", line("m2", "r2", &ts, 5)).unwrap();
        writeln!(f, "{}", line("m4", "r4", &ts2, 1000)).unwrap();
        drop(f);
        while s.process(k) {}
        assert_eq!(total(&s), 1117, "totals never go down, nothing counted twice");
        let _ = std::fs::remove_file(&p);
    }

    /// A finished turn counts for its project, once, also when its history is copied into another
    /// log, and whether it was read as it came or in one go for an older cache.
    #[test]
    fn finished_turns_count_once_per_project() {
        let turn = |id: &str, from: f64, to: f64| {
            format!(
                "{{\"type\":\"user\",\"timestamp\":\"{}\",\"cwd\":\"/h/code/app\",\"sessionId\":\"{id}\",\"message\":{{\"role\":\"user\",\"content\":\"made-up\"}}}}\n{{\"type\":\"assistant\",\"timestamp\":\"{}\",\"cwd\":\"/h/code/app\",\"sessionId\":\"{id}\",\"message\":{{\"stop_reason\":\"end_turn\",\"content\":[{{\"type\":\"text\",\"text\":\"made-up\"}}]}}}}\n",
                now_iso(from),
                now_iso(to)
            )
        };
        // (just after midnight, some of these are yesterday's)
        let today = |v: &[f64]| v.iter().filter(|&&x| now() + x >= util::midnight(now()) + 1.0).count() as u32;
        let (a, b) = (tmpfile("fin-a.jsonl"), tmpfile("fin-b.jsonl"));
        std::fs::write(&a, turn("s1", -300.0, -200.0) + &turn("s1", -100.0, -95.0)).unwrap();
        std::fs::write(&b, turn("s2", -300.0, -200.0) + &turn("s2", -90.0, -30.0)).unwrap();
        let mut s = scanner();
        for p in [&a, &b] {
            s.register(0, p);
        }
        for k in s.changed(false) {
            s.process(k);
        }
        let read = |s: &Scanner| summarize(&s.store, &s.srcs, &s.files, &HashMap::new(), false, 0).total;
        let want = today(&[-200.0, -30.0]);
        assert_eq!((read(&s).done, s.store.fins.len()), (want, 2));
        s.store.fins.clear();
        s.read_fins();
        let t = read(&s);
        assert_eq!(t.done, want);
        if want == 2 {
            assert_eq!(t.fins[0].sess, util::fnv(b"s2"), "the latest first");
        }
        for p in [a, b] {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn a_chatgpt_work_chat_counts_as_chatgpt_and_shows_working() {
        let p = tmpfile("rollout-w.jsonl");
        let (t0, t1) = (now_iso(-20.0), now_iso(-10.0));
        let mut f = std::fs::File::create(&p).unwrap();
        writeln!(f, r#"{{"timestamp":"{t0}","type":"session_meta","payload":{{"id":"w1","cwd":"/h/code/web-app","originator":"codex_work_desktop"}}}}"#)
            .unwrap();
        writeln!(f, r#"{{"timestamp":"{t0}","type":"event_msg","payload":{{"type":"task_started"}}}}"#).unwrap();
        writeln!(f, r#"{{"timestamp":"{t1}","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"total_tokens":50}},"last_token_usage":{{"input_tokens":40,"output_tokens":10,"total_tokens":50}}}}}}}}"#).unwrap();
        drop(f);
        let sh = Arc::new(Mutex::new(Summary::default()));
        let mut s = Scanner::new(source::all("/nonexistent", &["/h/code".into()]), vec!["/h/code".into()], sh);
        s.files.clear();
        s.store = Store::default();
        let codex = s.srcs.iter().position(|x| x.name() == "codex").unwrap() as u8;
        s.register(codex, &p);
        let k = *s.files.keys().next().unwrap();
        while s.process(k) {}
        let out = summarize(&s.store, &s.srcs, &s.files, &HashMap::new(), false, 0);
        let w = out.sessions.iter().find(|x| x.id == "w1").expect("the work chat's session");
        assert_eq!(w.agent, "chatgpt");
        assert_eq!(w.state, AgentState::Working, "its turn started and hasn't ended");
        assert!(s.store.buckets.keys().all(|b| b.0 == s.chat), "its tokens count under chatgpt");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn line_longer_than_read_budget_makes_progress() {
        let p = tmpfile("c.jsonl");
        let ts = now_iso(5.0);
        let mut f = std::fs::File::create(&p).unwrap();
        writeln!(f, "{}", "y".repeat(9 << 20)).unwrap(); // > the 8 MB per-call budget
        writeln!(f, "{}", line("m9", "r9", &ts, 3)).unwrap();
        drop(f);
        let mut s = scanner();
        s.register(0, &p);
        let k = *s.files.keys().next().unwrap();
        let mut calls = 0;
        while s.process(k) {
            calls += 1;
            assert!(calls < 10, "stuck re-reading the oversized line");
        }
        assert_eq!(total(&s), 3);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn copied_history_is_dropped() {
        let p = tmpfile("b.jsonl");
        let old = now_iso(-86400.0);
        let new = now_iso(5.0);
        let mut f = std::fs::File::create(&p).unwrap();
        writeln!(f, "{}", line("o1", "r1", &old, 50)).unwrap();
        writeln!(f, "{}", line("n1", "r9", &new, 7)).unwrap();
        drop(f);
        let mut s = scanner();
        s.register(0, &p);
        let k = *s.files.keys().next().unwrap();
        while s.process(k) {}
        // birth time may be unavailable on some filesystems; then nothing is dropped
        let birth = secs(std::fs::metadata(&p).unwrap().created());
        assert_eq!(total(&s), if birth > 0.0 { 7 } else { 57 });
        let _ = std::fs::remove_file(&p);
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    /// Unpaced full scan of this machine's agent logs; prints timings and counts only.
    /// `cargo test --release tokens::bench -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn full_scan() {
        let home = std::env::var("HOME").unwrap();
        let roots = vec![format!("{home}/code")];
        let sh = Arc::new(Mutex::new(Summary::default()));
        let srcs = source::all(&home, &roots);
        let mut s = Scanner {
            chat: chat_index(&srcs),
            srcs,
            roots,
            files: HashMap::new(),
            dirs: HashMap::new(),
            store: Store::default(),
            sh,
            buf: vec![],
            line: vec![],
            rows: vec![],
            dirty: false,
            pacer: Pacer { duty: 1.0, start: thread_cpu() },
            peeks: HashMap::new(),
            names: Default::default(),
            tellers: Default::default(),
        };
        let t0 = std::time::Instant::now();
        let c0 = thread_cpu();
        for i in 0..s.srcs.len() {
            for d in s.srcs[i].dirs() {
                if Path::new(&d).is_dir() {
                    s.walk(i as u8, &d);
                }
            }
        }
        println!("walk: {} files, {:.3}s cpu", s.files.len(), thread_cpu() - c0);
        let q = s.changed(false);
        let c1 = thread_cpu();
        let mut calls = 0;
        for &k in &q {
            while s.process(k) {
                calls += 1;
            }
            calls += 1;
        }
        let bytes: u64 = s.files.values().map(|f| f.offset).sum();
        println!(
            "scan: {} files, {} calls, {:.1} MB, {:.3}s cpu, {:.3}s wall",
            q.len(),
            calls,
            bytes as f64 / 1e6,
            thread_cpu() - c1,
            t0.elapsed().as_secs_f64()
        );
        let rows: u32 = s.store.buckets.values().map(|a| a.n).sum();
        println!("rows {rows}, buckets {}", s.store.buckets.len());
    }

    /// Steady-state cost breakdown over 30 ticks, starting from the saved cache.
    /// `cargo test --release tokens::bench::steady -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn steady() {
        let home = std::env::var("HOME").unwrap();
        let roots: Vec<String> =
            crate::config::Config::default().roots.iter().map(|r| crate::config::expand(r).to_string_lossy().trim_end_matches('/').to_string()).collect();
        let sh = Arc::new(Mutex::new(Summary::default()));
        let mut s = Scanner::new(source::all(&home, &roots), roots, sh);
        s.pacer.duty = 1.0;
        for i in 0..s.srcs.len() {
            for d in s.srcs[i].dirs() {
                if Path::new(&d).is_dir() {
                    s.walk(i as u8, &d);
                }
            }
        }
        for k in s.changed(false) {
            while s.process(k) {}
        }
        println!("dirs {} files {}", s.dirs.len(), s.files.len());
        // the board's peeks: first (cold) and again with nothing grown (cached)
        let c = thread_cpu();
        let n = s.peek_present().len();
        let cold = thread_cpu() - c;
        for (sz, at, _) in s.peeks.values_mut() {
            *at = 0.0; // as if every log grew: the worst steady tick
            *sz += 1;
        }
        let c = thread_cpu();
        s.peek_present();
        let grown = thread_cpu() - c;
        let c = thread_cpu();
        s.peek_present();
        println!("peek: {n} sessions, {:.2} ms cold, {:.2} ms all grown, {:.3} ms cached", cold * 1e3, grown * 1e3, (thread_cpu() - c) * 1e3);
        // the last hour's share of today's tokens (the board's $/h)
        let sum = summarize(&s.store, &s.srcs, &s.files, &HashMap::new(), false, 0);
        if let Some(today) = sum.page.hours.last() {
            let h = sum.page.hour as usize;
            println!("hours today: {:?} (now {h}), work today {}", today, sum.total.today.work());
        }
        let mut acc = [0.0f64; 5];
        let mut nproc = 0;
        for tick in 0..30 {
            std::thread::sleep(Duration::from_secs(2));
            let c = thread_cpu();
            let q = s.changed(true);
            let c1 = thread_cpu();
            nproc += q.len();
            for &k in &q {
                while s.process(k) {}
            }
            let c2 = thread_cpu();
            if !q.is_empty() || tick % 15 == 0 {
                s.store.prune(now());
                s.publish(false, 0);
            }
            let c3 = thread_cpu();
            if tick % 5 == 0 {
                s.check_dirs(tick % 30 == 0);
            }
            let c4 = thread_cpu();
            let c5 = c4; // (saving is every 5 min and would overwrite the app's cache here)
            for (i, d) in [c1 - c, c2 - c1, c3 - c2, c4 - c3, c5 - c4].iter().enumerate() {
                acc[i] += d;
            }
        }
        println!(
            "over 60 s (ms): hot-stat {:.1}  read {:.1} ({} file reads)  publish {:.1}  dirs {:.1}  save {:.1}",
            acc[0] * 1e3,
            acc[1] * 1e3,
            nproc,
            acc[2] * 1e3,
            acc[3] * 1e3,
            acc[4] * 1e3
        );
        println!("= {:.3}% of one core", acc.iter().sum::<f64>() / 60.0 * 100.0);
    }
}
