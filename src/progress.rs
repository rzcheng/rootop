//! Training progress from small JSON files (`.rootop.toml` / config `[[progress]]`, or `.rootop/*.json`).
//! Every tick: one readdir per watched directory + one stat per file. A file is only
//! opened when its mtime changes.
use crate::config::{self, ProgressSpec};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Running,
    Stalled,
    Done,
    Wilted,
}

/// v2 "vital signs": what the run's loss curve says (from the `loss` field, if the job writes one).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Health {
    /// no loss reported (or too few samples yet)
    #[default]
    Unknown,
    /// loss falling or steady-noisy: nothing to see
    Good,
    /// no real improvement over the recent window
    Plateau,
    /// a sudden jump far above the recent level (recovers to Good on its own)
    Spike,
    /// NaN or inf: the run is producing garbage
    Nan,
}

#[derive(Clone, Debug)]
pub struct Run {
    pub path: PathBuf,
    pub stem: String,
    pub label: String,
    pub base: String,
    pub phase: String,
    pub done: f64,
    pub total: f64,
    pub t0: Option<f64>,
    pub fnow: f64,
    pub mtime: f64,
    pub first_seen: f64,
    pub interval: f64, // EMA of seconds between updates
    pub rate: f64,     // EMA it/s
    pub rate_hist: VecDeque<f32>,
    pub status: Status,
    pub ended_at: Option<f64>,
    pub extra: Vec<(String, f64)>,
    pub pid: Option<i32>,
    /// explicit "status" written by the job: running | done | failed
    pub file_status: Option<String>,
    pub spec: usize,
    /// v2: recent loss values (one per `LOSS_STEP` seconds of file updates, newest last, at
    /// most LOSS_CAP)
    pub loss_hist: VecDeque<f32>,
    /// when the newest `loss_hist` slot was opened (unix secs; 0 = none yet)
    pub loss_t: f64,
    /// v2: the loss trend's verdict
    pub health: Health,
    // v2 closeup: the whole run's loss curve (up to LONG_CAP points, compacted when full)
    pub loss_long: LossLong,
    mtime_ns: i128,
    updates: u32,
}
impl Run {
    pub fn frac(&self) -> f64 {
        if self.total > 0.0 { (self.done / self.total).clamp(0.0, 1.0) } else { 0.0 }
    }
    pub fn eta(&self) -> Option<f64> {
        if self.rate > 1e-6 && self.status == Status::Running { Some((self.total - self.done).max(0.0) / self.rate) } else { None }
    }
    pub fn took(&self) -> f64 {
        let s = self.t0.unwrap_or(self.first_seen);
        (self.ended_at.unwrap_or(self.mtime) - s).max(0.0)
    }
    pub fn stage(&self) -> u8 {
        if self.status == Status::Done {
            return 5;
        }
        let p = self.frac();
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
}

/// Run lifecycle events. Each carries (project, run key, …); consumers read what they need.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum RunEvent {
    New(String, String), // project, run path key
    Stage(String, String, u8),
    Phase(String, String, String),
    Finished(String, String),
    Stalled(String, String),
    Resumed(String, String),
    Wilted(String, String),
    BatchComplete(String, f64), // project, batch duration
    /// the loss turned NaN/inf or spiked (sent once per transition into that state)
    Health(String, String, Health),
}

struct Source {
    spec: ProgressSpec,
    label_re: Option<regex_lite::Regex>,
    default: bool,
    /// (directory, filename pattern)
    dirs: Vec<(PathBuf, String)>,
    dirs_at: f64,
}

pub struct ProjectRuns {
    pub root: PathBuf,
    sources: Vec<Source>,
    projfile_mtime: Option<SystemTime>,
    pub runs: Vec<Run>,
    pub error: Option<String>,
    pub batch: Option<String>,
    pub batch_start: Option<f64>,
    pub batch_done_at: Option<f64>,
    last_exit: f64,
    had_live: bool,
}

impl ProjectRuns {
    /// What the screen needs of it: all but the files to read.
    pub fn shown(&self) -> ProjectRuns {
        ProjectRuns {
            root: self.root.clone(),
            sources: vec![],
            projfile_mtime: self.projfile_mtime,
            runs: self.runs.clone(),
            error: self.error.clone(),
            batch: self.batch.clone(),
            ..*self
        }
    }
}

pub struct Tracker {
    pub projects: HashMap<String, ProjectRuns>,
    global: Vec<ProgressSpec>,
}

pub struct LiveInfo<'a> {
    pub root: &'a Path,
    pub live_workers: usize,
    pub earliest_start: Option<f64>,
    pub cwds: Vec<String>,
    pub pids: HashSet<i32>,
    pub exited_now: bool,
}

const SKIP_DIRS: &[&str] = &[".git", "node_modules", ".venv", "venv", "__pycache__", "site-packages", ".mypy_cache", "target"];

impl Tracker {
    pub fn new(global: Vec<ProgressSpec>) -> Self {
        Tracker { projects: HashMap::new(), global }
    }

    fn specs_for(&self, root: &Path) -> (Vec<(ProgressSpec, bool)>, Option<String>, Option<SystemTime>) {
        let mut specs = vec![];
        let mut err = None;
        let pf = root.join(".rootop.toml");
        let mt = std::fs::metadata(&pf).and_then(|m| m.modified()).ok();
        match config::load_project_file(root) {
            Some(Ok(f)) => specs.extend(f.progress.into_iter().map(|s| (s, false))),
            Some(Err(e)) => err = Some(format!(".rootop.toml: {e}")),
            None => {}
        }
        for g in &self.global {
            if let Some(p) = &g.project
                && config::expand(p) == root
            {
                specs.push((g.clone(), false));
            }
        }
        // the standard .rootop/ format is always read; [[progress]] mappings are extra sources
        specs.push((ProgressSpec::default_for(root), true));
        (specs, err, mt)
    }

    /// Update one project. Returns events.
    pub fn update(&mut self, name: &str, live: &LiveInfo, wall: f64) -> Vec<RunEvent> {
        let mut ev = vec![];
        // (re)load sources when the project file changes
        let pf_mt = std::fs::metadata(live.root.join(".rootop.toml")).and_then(|m| m.modified()).ok();
        let needs = match self.projects.get(name) {
            None => true,
            Some(p) => p.projfile_mtime != pf_mt,
        };
        if needs {
            let (specs, err, mt) = self.specs_for(live.root);
            let sources = specs
                .into_iter()
                .map(|(spec, default)| Source {
                    label_re: spec.label.as_deref().and_then(|l| regex_lite::Regex::new(l).ok()),
                    spec,
                    default,
                    dirs: vec![],
                    dirs_at: -1e9,
                })
                .collect::<Vec<_>>();
            let batch = sources.iter().find_map(|s| s.spec.batch.clone());
            let entry = self.projects.entry(name.to_string()).or_insert_with(|| ProjectRuns {
                root: live.root.to_path_buf(),
                sources: vec![],
                projfile_mtime: None,
                runs: vec![],
                error: None,
                batch: None,
                batch_start: None,
                batch_done_at: None,
                last_exit: 0.0,
                had_live: false,
            });
            entry.sources = sources;
            entry.projfile_mtime = mt;
            entry.error = err;
            entry.batch = batch;
        }
        let pr = self.projects.get_mut(name).unwrap();
        if live.exited_now {
            pr.last_exit = wall;
        }

        // refresh directory lists (cheap: only every 30s, or for the default, from live cwds)
        for s in pr.sources.iter_mut() {
            if s.default {
                let mut dirs: Vec<(PathBuf, String)> = vec![(live.root.join(".rootop"), "*.json".into())];
                for c in &live.cwds {
                    // the job's working directory and its parents up to the project root
                    let mut cur = PathBuf::from(c);
                    while cur.starts_with(live.root) {
                        let d = cur.join(".rootop");
                        if !dirs.iter().any(|(x, _)| *x == d) {
                            dirs.push((d, "*.json".into()));
                        }
                        if cur.as_path() == live.root || !cur.pop() {
                            break;
                        }
                    }
                }
                // keep dirs where we already found runs
                for r in &pr.runs {
                    if let Some(parent) = r.path.parent()
                        && !dirs.iter().any(|(x, _)| x == parent)
                    {
                        dirs.push((parent.to_path_buf(), "*.json".into()));
                    }
                }
                s.dirs = dirs;
            } else if wall - s.dirs_at > 30.0 {
                s.dirs = expand_glob(live.root, &s.spec.glob);
                s.dirs_at = wall;
            }
        }

        // scan files
        let mut seen: HashSet<PathBuf> = HashSet::new();
        // the first run adopted after the last batch completed (or left) starts a new batch
        let mut new_batch = pr.runs.is_empty() || pr.batch_done_at.is_some();
        let batch_floor = live.earliest_start.map(|s| s - 120.0);
        for (si, s) in pr.sources.iter().enumerate() {
            for (dir, pat) in &s.dirs {
                let Ok(rd) = std::fs::read_dir(dir) else { continue };
                for ent in rd.flatten() {
                    let fname = ent.file_name();
                    let fname = fname.to_string_lossy();
                    if !wild_match(pat, &fname) {
                        continue;
                    }
                    let path = ent.path();
                    let Ok(md) = ent.metadata() else { continue };
                    let mt = md.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok());
                    let Some(mt) = mt else { continue };
                    let mt_ns = mt.as_nanos() as i128;
                    let mtime = mt.as_secs_f64();
                    seen.insert(path.clone());
                    let existing = pr.runs.iter().position(|r| r.path == path);
                    match existing {
                        Some(i) => {
                            if pr.runs[i].mtime_ns != mt_ns {
                                let r = &mut pr.runs[i];
                                r.mtime_ns = mt_ns;
                                if let Some(v) = read_json(&path) {
                                    let old_stage = r.stage();
                                    let old_phase = r.phase.clone();
                                    let old_status = r.status;
                                    let old_health = r.health;
                                    apply(r, &v, &s.spec, mtime);
                                    let key = path.to_string_lossy().to_string();
                                    if r.health != old_health && matches!(r.health, Health::Nan | Health::Spike) {
                                        ev.push(RunEvent::Health(name.into(), key.clone(), r.health));
                                    }
                                    let failed = matches!(r.file_status.as_deref(), Some("failed") | Some("error") | Some("crashed"));
                                    if failed {
                                        if old_status != Status::Wilted {
                                            r.status = Status::Wilted;
                                            r.ended_at = Some(mtime);
                                            ev.push(RunEvent::Wilted(name.into(), key.clone()));
                                        }
                                    } else if (r.done >= r.total && r.total > 0.0) || r.file_status.as_deref() == Some("done") {
                                        if old_status != Status::Done {
                                            r.status = Status::Done;
                                            r.ended_at = Some(mtime);
                                            ev.push(RunEvent::Finished(name.into(), key.clone()));
                                        }
                                    } else {
                                        // (a finished run written again: the same label run again)
                                        if matches!(old_status, Status::Stalled | Status::Wilted | Status::Done) {
                                            r.status = Status::Running;
                                            r.ended_at = None;
                                            ev.push(RunEvent::Resumed(name.into(), key.clone()));
                                        }
                                        let ns = r.stage();
                                        if ns > old_stage && ns < 5 {
                                            ev.push(RunEvent::Stage(name.into(), key.clone(), ns));
                                        }
                                        if !old_phase.is_empty() && r.phase != old_phase {
                                            ev.push(RunEvent::Phase(name.into(), key.clone(), old_phase));
                                        }
                                    }
                                }
                            }
                        }
                        None => {
                            // a mapped file with the stem of a standard one: the standard one
                            // is the run (see below); never adopt this one again
                            let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                            if !s.default && pr.runs.iter().any(|r| r.stem == stem && pr.sources.get(r.spec).is_some_and(|x| x.default)) {
                                continue;
                            }
                            // first sight: only adopt files that belong to the current batch
                            let current = match batch_floor {
                                Some(f) => mtime >= f,
                                None => wall - mtime < 600.0,
                            };
                            if !current && pr.runs.is_empty() && live.live_workers > 0 {
                                // nothing yet; still skip stale files from older batches
                            }
                            if !current {
                                continue;
                            }
                            let mut r = Run {
                                path: path.clone(),
                                label: stem.clone(),
                                base: String::new(),
                                stem,
                                phase: String::new(),
                                done: 0.0,
                                total: 0.0,
                                t0: None,
                                fnow: mtime,
                                mtime,
                                first_seen: wall,
                                interval: 0.0,
                                rate: 0.0,
                                rate_hist: VecDeque::with_capacity(6),
                                status: Status::Running,
                                ended_at: None,
                                extra: vec![],
                                pid: None,
                                file_status: None,
                                spec: si,
                                loss_hist: VecDeque::new(),
                                loss_t: 0.0,
                                health: Health::Unknown,
                                loss_long: LossLong::default(), // v2 closeup
                                mtime_ns: mt_ns,
                                updates: 0,
                            };
                            if s.default && r.pid.is_none() {
                                r.pid = r.stem.parse().ok();
                            }
                            let mut labeled = false;
                            if let Some(v) = read_json(&path) {
                                apply(&mut r, &v, &s.spec, mtime);
                                if let Some(l) = v.get("label").or_else(|| v.get("name")).and_then(|x| x.as_str()) {
                                    r.label = l.to_string();
                                    labeled = true;
                                }
                            }
                            if let Some(re) = &s.label_re {
                                if let Some(c) = re.captures(&r.stem) {
                                    let parts: Vec<&str> = c.iter().skip(1).flatten().map(|m| m.as_str()).collect();
                                    if !parts.is_empty() {
                                        r.label = parts.join(" ");
                                    }
                                }
                            } else if s.default
                                && let Some(p) = r.pid
                                && !labeled
                                && r.label == r.stem
                            {
                                r.label = format!("pid {p}");
                            }
                            r.base = r.label.clone();
                            if matches!(r.file_status.as_deref(), Some("failed") | Some("error") | Some("crashed")) {
                                r.status = Status::Wilted;
                                r.ended_at = Some(mtime);
                            } else if (r.total > 0.0 && r.done >= r.total) || r.file_status.as_deref() == Some("done") {
                                r.status = Status::Done;
                                r.ended_at = Some(mtime);
                            } else {
                                ev.push(RunEvent::New(name.into(), path.to_string_lossy().to_string()));
                            }
                            if std::mem::take(&mut new_batch) {
                                pr.batch_start = None;
                            }
                            if pr.batch_start.is_none() {
                                pr.batch_start = Some(r.t0.unwrap_or(mtime));
                            }
                            pr.batch_start = Some(pr.batch_start.unwrap().min(r.t0.unwrap_or(mtime)));
                            pr.runs.push(r);
                        }
                    }
                }
            }
        }

        // a run reported both ways (mapped legacy file + standard .rootop file with the same name):
        // keep only the standard one
        {
            let std_stems: HashSet<String> =
                pr.runs.iter().filter(|r| pr.sources.get(r.spec).map(|x| x.default).unwrap_or(false)).map(|r| r.stem.clone()).collect();
            if !std_stems.is_empty() {
                pr.runs.retain(|r| pr.sources.get(r.spec).map(|x| x.default).unwrap_or(false) || !std_stems.contains(&r.stem));
                seen.retain(|p| p.file_stem().map(|x| !std_stems.contains(&*x.to_string_lossy())).unwrap_or(true) || pr.runs.iter().any(|r| &r.path == p));
            }
        }
        // status: stalled / wilted / disappeared
        let live_any = live.live_workers > 0;
        for r in pr.runs.iter_mut() {
            let key = r.path.to_string_lossy().to_string();
            let gone = !seen.contains(&r.path);
            if r.status == Status::Done {
                continue;
            }
            let age = wall - r.mtime;
            let thresh = (10.0 * r.interval).max(60.0);
            let pid_dead = r.pid.map(|p| !live.pids.contains(&p)).unwrap_or(false);
            if r.status == Status::Wilted {
                continue;
            }
            if gone {
                // trainers remove their progress file when a run completes successfully
                r.status = Status::Done;
                r.done = r.done.max(r.total);
                r.ended_at = Some(wall.min(r.mtime + 3.0 * r.interval.max(2.0)));
                ev.push(RunEvent::Finished(name.into(), key));
                continue;
            }
            if pid_dead || !live_any {
                // its process exited: finished if complete, else wilted
                if r.total > 0.0 && r.done >= r.total {
                    r.status = Status::Done;
                    r.ended_at = Some(r.mtime);
                    ev.push(RunEvent::Finished(name.into(), key));
                } else if age > 4.0 {
                    r.status = Status::Wilted;
                    r.ended_at = Some(wall);
                    ev.push(RunEvent::Wilted(name.into(), key));
                }
                continue;
            }
            // a worker exited after this run last wrote, and it has gone quiet for a while
            let wilt_thresh = (3.0 * r.interval).max(30.0);
            // (not a run whose own process is known and alive: other workers come and go)
            let pid_alive = r.pid.is_some_and(|p| live.pids.contains(&p));
            if !pid_alive && pr.last_exit > r.mtime && age > wilt_thresh {
                r.status = Status::Wilted;
                r.ended_at = Some(wall);
                ev.push(RunEvent::Wilted(name.into(), key));
                continue;
            }
            if r.status == Status::Running && age > thresh && r.updates > 0 || (r.status == Status::Running && age > thresh.max(300.0)) {
                r.status = Status::Stalled;
                ev.push(RunEvent::Stalled(name.into(), key));
            }
        }

        // drop runs that ended more than 10 min ago once the project is idle
        if !live_any {
            pr.runs.retain(|r| r.ended_at.map(|e| wall - e < 600.0).unwrap_or(true));
        }
        // batch complete: everything done, at least 2 runs, workers gone or all done
        let all_done = !pr.runs.is_empty() && pr.runs.iter().all(|r| r.status == Status::Done);
        if all_done && pr.batch_done_at.is_none() && pr.runs.len() >= 2 && pr.had_live {
            pr.batch_done_at = Some(wall);
            let dur = wall - pr.batch_start.unwrap_or(wall);
            ev.push(RunEvent::BatchComplete(name.into(), dur));
        }
        if !all_done {
            pr.batch_done_at = None;
        }
        pr.had_live = pr.had_live || live_any;
        dedupe_labels(&mut pr.runs);
        // stable order: by first appearance (runs seen together sort by label) so sprouts never jump
        pr.runs.sort_by(|a, b| (a.first_seen.round() as i64).cmp(&(b.first_seen.round() as i64)).then(a.label.cmp(&b.label)));
        ev
    }
}

fn apply(r: &mut Run, v: &serde_json::Value, spec: &ProgressSpec, mtime: f64) {
    let num = |k: &str| v.get(k).and_then(|x| x.as_f64());
    let done = num(&spec.done).unwrap_or(r.done);
    let total: f64 = spec.total.keys().iter().filter_map(|k| num(k)).sum();
    let fnow = num(&spec.now).unwrap_or(mtime);
    if r.updates > 0 || r.fnow < fnow {
        let dtn = fnow - r.fnow;
        if dtn > 0.0 && r.updates > 0 {
            r.interval = if r.interval == 0.0 { dtn } else { r.interval * 0.7 + dtn * 0.3 };
            let inst = (done - r.done) / dtn;
            if inst >= 0.0 {
                r.rate = if r.rate == 0.0 { inst } else { r.rate * 0.6 + inst * 0.4 };
                if r.rate_hist.len() == 6 {
                    r.rate_hist.pop_front();
                }
                r.rate_hist.push_back(inst as f32);
            }
        }
    }
    // first read: estimate rate from t0 if present
    if r.updates == 0
        && let Some(t0) = spec.start.as_deref().and_then(num)
    {
        // done0: where this run started (a resumed run does not start at 0)
        let d0 = num("done0").unwrap_or(0.0);
        if fnow - t0 >= 5.0 && done > d0 {
            r.rate = (done - d0) / (fnow - t0);
            r.rate_hist.push_back(r.rate as f32);
        }
    }
    r.done = done;
    if total > 0.0 {
        r.total = total;
    }
    if let Some(p) = spec.phase.as_deref().and_then(|k| v.get(k)).and_then(|x| x.as_str()) {
        r.phase = p.to_string();
    }
    if let Some(t0) = spec.start.as_deref().and_then(num) {
        r.t0 = Some(t0);
    }
    r.fnow = fnow;
    r.mtime = mtime;
    r.updates += 1;
    r.file_status = v.get("status").and_then(|x| x.as_str()).map(|x| x.to_lowercase());
    if let Some(p) = v.get("pid").and_then(|x| x.as_i64()) {
        r.pid = Some(p as i32);
    }
    // extra numeric fields
    r.extra.clear();
    if let Some(o) = v.as_object() {
        let known: Vec<&str> = [spec.done.as_str(), spec.now.as_str()].into_iter().chain(spec.start.as_deref()).chain(spec.phase.as_deref()).collect();
        let tk = spec.total.keys();
        for (k, x) in o {
            if known.contains(&k.as_str()) || tk.iter().any(|t| t == k) || ["total", "label", "name", "status", "pid", "t0", "done0"].contains(&k.as_str()) {
                continue;
            }
            if let Some(f) = x.as_f64()
                && r.extra.len() < 2
            {
                r.extra.push((k.clone(), f));
            }
        }
    }
    // vital signs: the loss (`loss`, else `train_loss`) as a number, or "nan" / "inf" strings
    if let Some(l) = v.get("loss").or_else(|| v.get("train_loss")).and_then(loss_value) {
        let frac = r.frac();
        push_loss_at(r, l, frac, mtime);
    }
}

fn loss_value(x: &serde_json::Value) -> Option<f32> {
    match x {
        serde_json::Value::Number(n) => n.as_f64().map(|f| f as f32),
        serde_json::Value::String(s) => s.trim().parse::<f32>().ok(),
        _ => None,
    }
}

/// Record a loss reading taken at `t` (unix secs) and re-judge the run's health. Readings
/// closer than `LOSS_STEP` to the newest slot replace it, so the history (and the judge's
/// windows) span the same time whatever the data tick or the job's write rate; a NaN or a
/// spike still shows on the reading that brings it.
pub fn push_loss_at(r: &mut Run, v: f32, frac: f64, t: f64) {
    r.loss_long.push(t, v); // v2 closeup
    if r.loss_t > 0.0 && t - r.loss_t < LOSS_STEP * 0.9 && !r.loss_hist.is_empty() {
        r.loss_hist.pop_back();
        r.loss_hist.push_back(v);
        r.health = judge(&r.loss_hist, frac, r.health);
        return;
    }
    r.loss_t = t;
    push_loss(r, v, frac);
}

/// Record one loss sample (a new slot) and re-judge the run's health.
pub fn push_loss(r: &mut Run, v: f32, frac: f64) {
    if r.loss_hist.len() >= LOSS_CAP {
        r.loss_hist.pop_front();
    }
    r.loss_hist.push_back(v);
    r.health = judge(&r.loss_hist, frac, r.health);
}

/// The loss curve's verdict. `prev` gives the plateau call a little hysteresis.
/// - Nan: the latest value is NaN or ±inf.
/// - Unknown: fewer than 5 samples.
/// - Spike: the latest value is ≥ 3× the lower quartile of the (up to 16) samples before it
///   (positive losses only, i.e. a jump of ln 3 in log space). Clears once it falls back.
/// - Plateau: ≥ 20 samples, past the first 5% of the run, and the best value of the last
///   W = min(n/2, 12) samples beats the best of the W before by < 1% (2% to leave the state).
pub fn judge(h: &VecDeque<f32>, frac: f64, prev: Health) -> Health {
    let n = h.len();
    let Some(&last) = h.back() else { return Health::Unknown };
    if !last.is_finite() {
        return Health::Nan;
    }
    if n < 5 {
        return Health::Unknown;
    }
    // spike: robust median of the recent window before the latest sample
    let mut win: Vec<f32> = h.iter().rev().skip(1).take(16).cloned().filter(|x| x.is_finite()).collect();
    if win.len() >= 4 {
        win.sort_by(|a, b| a.total_cmp(b));
        // the lower quartile: robust to a spike that lasts several samples, and close to the
        // current level while the loss is still falling fast
        let q = win[win.len() / 4];
        if q > 0.0 && last >= 3.0 * q {
            return Health::Spike;
        }
    }
    if n >= 20 && frac >= 0.05 {
        let w = (n / 2).min(12);
        let best = |it: &mut dyn Iterator<Item = &f32>| it.filter(|x| x.is_finite()).fold(f32::INFINITY, |a, &b| a.min(b));
        let cur = best(&mut h.iter().skip(n - w));
        let before = best(&mut h.iter().skip(n - 2 * w).take(w));
        if cur.is_finite() && before.is_finite() {
            let gain = (before - cur) / before.abs().max(1e-12);
            let need = if prev == Health::Plateau { 0.02 } else { 0.01 };
            if gain < need {
                return Health::Plateau;
            }
        }
    }
    Health::Good
}

fn read_json(p: &Path) -> Option<serde_json::Value> {
    let s = std::fs::read(p).ok()?;
    if s.len() > 64 * 1024 {
        return None;
    }
    parse_json(&s)
}

/// Strict JSON, plus Python's `json.dump` spellings of non-finite floats (bare `NaN`,
/// `Infinity`, `-Infinity`), which become the strings "nan" / "inf" / "-inf". The rewrite
/// only runs when the strict parse fails, on files of ~100 bytes.
fn parse_json(s: &[u8]) -> Option<serde_json::Value> {
    // a UTF-8 byte order mark (PowerShell, .NET, Python's "utf-8-sig") is not JSON
    let s = s.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(s);
    if let Ok(v) = serde_json::from_slice(s) {
        return Some(v);
    }
    let txt = std::str::from_utf8(s).ok()?;
    if !txt.contains("NaN") && !txt.contains("Infinity") {
        return None;
    }
    serde_json::from_str(&quote_bare_nonfinite(txt)).ok()
}

/// Quote the bare tokens `NaN`, `Infinity` and `-Infinity` that stand where a value would,
/// outside strings (a label like "NaNs ok" is left alone).
fn quote_bare_nonfinite(txt: &str) -> String {
    let b = txt.as_bytes();
    let mut out = String::with_capacity(txt.len() + 16);
    let (mut i, mut start) = (0, 0);
    let mut in_str = false;
    while i < b.len() {
        let c = b[i];
        if in_str {
            if c == b'\\' {
                i += 2;
                continue;
            }
            in_str = c != b'"';
            i += 1;
            continue;
        }
        if c == b'"' {
            in_str = true;
            i += 1;
            continue;
        }
        // not ASCII: never a token, and not a char boundary to slice at
        if c >= 0x80 {
            i += 1;
            continue;
        }
        let word = |w: &str| txt[i..].starts_with(w) && !b.get(i + w.len()).is_some_and(|n| n.is_ascii_alphanumeric() || *n == b'_');
        let rep = if word("-Infinity") {
            Some(("-Infinity", "\"-inf\""))
        } else if word("Infinity") {
            Some(("Infinity", "\"inf\""))
        } else if word("NaN") {
            Some(("NaN", "\"nan\""))
        } else {
            None
        };
        // a token only where a value starts: after `:`, `[` or `,` (whitespace allowed)
        let at_value = txt[..i].trim_end().ends_with([':', '[', ',']);
        if let (Some((w, q)), true) = (rep, at_value) {
            out.push_str(&txt[start..i]);
            out.push_str(q);
            i += w.len();
            start = i;
            continue;
        }
        i += 1;
    }
    out.push_str(&txt[start..]);
    out
}

/// When two runs get the same label, add the first token of their file stems that differs.
fn dedupe_labels(runs: &mut [Run]) {
    let mut by: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, r) in runs.iter().enumerate() {
        by.entry(r.base.clone()).or_default().push(i);
    }
    for (base, idx) in by {
        if idx.len() < 2 {
            runs[idx[0]].label = base.clone();
            continue;
        }
        let toks: Vec<Vec<&str>> = idx.iter().map(|&i| runs[i].stem.split('_').collect()).collect();
        let n = toks.iter().map(|t| t.len()).min().unwrap_or(0);
        let mut col = None;
        for c in 0..n {
            let first = toks[0][c];
            if toks.iter().any(|t| t[c] != first) && !base.split(' ').any(|b| toks.iter().any(|t| t[c] == b)) {
                col = Some(c);
                break;
            }
        }
        let labels: Vec<String> = idx
            .iter()
            .enumerate()
            .map(|(k, _)| match col {
                Some(c) => format!("{base} {}", toks[k][c]),
                None => format!("{base} #{}", k + 1),
            })
            .collect();
        for (k, &i) in idx.iter().enumerate() {
            runs[i].label = labels[k].clone();
        }
    }
}
// v2 closeup ---------------------------------------------------------------------------
/// how many points the whole-run loss curve keeps
pub const LONG_CAP: usize = 128;

/// The whole run's loss curve for the close-up: (unix secs, loss) points, oldest first. One
/// point per `step` seconds (starting at `LOSS_STEP`); when full, neighbouring pairs merge and
/// the step doubles, so it always spans the run from its first reading to its newest.
#[derive(Clone, Debug, Default)]
pub struct LossLong {
    pub pts: Vec<(f64, f32)>,
    step: f64,
    open: f64,
    /// bumped on every change (the close-up rebuilds its vine when it moves)
    pub version: u64,
}

/// Merge two loss readings: NaN/inf wins, a jump (one ≥ 1.5× the other) keeps the higher so
/// spikes survive, otherwise `calm` (the newest reading, or the pair's geometric mean).
fn merge_loss(a: f32, b: f32, calm: f32) -> f32 {
    if !a.is_finite() {
        return a;
    }
    if !b.is_finite() {
        return b;
    }
    let (lo, hi) = (a.min(b), a.max(b));
    if lo > 0.0 && hi >= 1.5 * lo { hi } else { calm }
}

impl LossLong {
    pub fn push(&mut self, t: f64, v: f32) {
        self.version += 1;
        if self.step <= 0.0 {
            self.step = LOSS_STEP;
        }
        // (the first point stays put: it marks when the run's curve began)
        if self.pts.len() > 1
            && let Some(last) = self.pts.last_mut()
            && t - self.open < self.step * 0.9
        {
            // inside the newest slot: the newest reading, unless the slot holds a NaN or a spike
            *last = (t.max(last.0), merge_loss(last.1, v, v));
            return;
        }
        if self.pts.len() >= LONG_CAP {
            self.compact();
        }
        self.pts.push((t, v));
        self.open = t;
    }
    /// Halve the points: each pair merges (the first keeps the start time, the last the end).
    fn compact(&mut self) {
        let n = self.pts.len();
        let mut out = Vec::with_capacity(n / 2 + 1);
        for (k, c) in self.pts.chunks(2).enumerate() {
            if c.len() == 1 {
                out.push(c[0]);
                continue;
            }
            let (a, b) = (c[0], c[1]);
            let gm = if a.1 > 0.0 && b.1 > 0.0 { (a.1 * b.1).sqrt() } else { (a.1 + b.1) * 0.5 };
            let t = if k == 0 {
                a.0
            } else if 2 * k + 2 >= n {
                b.0
            } else {
                (a.0 + b.0) * 0.5
            };
            out.push((t, merge_loss(a.1, b.1, gm)));
        }
        self.pts = out;
        self.step *= 2.0;
    }
    /// Seed a whole curve at once (demo): points oldest first.
    pub fn seed(&mut self, pts: impl IntoIterator<Item = (f64, f32)>) {
        self.pts.clear();
        self.step = LOSS_STEP;
        for (t, v) in pts {
            self.open = f64::MIN;
            self.push(t, v);
        }
    }
}
// v2 closeup end -------------------------------------------------------------------------

/// how many loss samples a run keeps
pub const LOSS_CAP: usize = 64;
/// seconds per loss sample: the 2 s data tick the judge's windows were tuned on (a 12-sample
/// plateau window is 24 s), kept when the tick is faster
pub const LOSS_STEP: f64 = 2.0;

pub fn wild_match(pat: &str, s: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = s.chars().collect();
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(st) = star {
            pi = st + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Expand the directory part of a glob into concrete directories (supports `*` and `**`).
pub fn expand_glob(root: &Path, glob: &str) -> Vec<(PathBuf, String)> {
    let comps: Vec<&str> = glob.split('/').filter(|c| !c.is_empty()).collect();
    if comps.is_empty() {
        return vec![];
    }
    let file_pat = comps[comps.len() - 1].to_string();
    let mut cur = vec![root.to_path_buf()];
    for c in &comps[..comps.len() - 1] {
        let mut next = vec![];
        if *c == "**" {
            for d in &cur {
                walk_dirs(d, 0, &mut next);
            }
        } else if c.contains('*') || c.contains('?') {
            for d in &cur {
                if let Ok(rd) = std::fs::read_dir(d) {
                    for e in rd.flatten() {
                        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) && wild_match(c, &e.file_name().to_string_lossy()) {
                            next.push(e.path());
                        }
                    }
                }
            }
        } else {
            for d in &cur {
                let p = d.join(c);
                if p.is_dir() {
                    next.push(p);
                }
            }
        }
        cur = next;
        if cur.len() > 256 {
            cur.truncate(256);
        }
    }
    cur.into_iter().map(|d| (d, file_pat.clone())).collect()
}

fn walk_dirs(d: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    out.push(d.to_path_buf());
    if depth >= 6 || out.len() > 2000 {
        return;
    }
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let n = e.file_name();
            let n = n.to_string_lossy();
            if SKIP_DIRS.contains(&n.as_ref()) {
                continue;
            }
            walk_dirs(&e.path(), depth + 1, out);
        }
    }
}

/// Synthetic runs and projects for `rootop --demo` (no files involved).
impl Run {
    pub fn demo(key: &str, label: &str, total: f64, now: f64) -> Run {
        Run {
            path: PathBuf::from(key),
            stem: key.to_string(),
            label: label.to_string(),
            base: label.to_string(),
            phase: "adam".into(),
            done: 0.0,
            total,
            t0: Some(now),
            fnow: now,
            mtime: now,
            first_seen: now,
            interval: 2.0,
            rate: 0.0,
            rate_hist: VecDeque::with_capacity(6),
            status: Status::Running,
            ended_at: None,
            extra: vec![],
            pid: None,
            file_status: None,
            spec: 0,
            loss_hist: VecDeque::new(),
            loss_t: 0.0,
            health: Health::Unknown,
            loss_long: LossLong::default(), // v2 closeup
            mtime_ns: 0,
            updates: 1,
        }
    }
}
impl ProjectRuns {
    pub fn demo(name: &str, batch: &str) -> ProjectRuns {
        let _ = name;
        ProjectRuns {
            root: PathBuf::new(),
            sources: vec![],
            projfile_mtime: None,
            runs: vec![],
            error: None,
            batch: Some(batch.to_string()),
            batch_start: None,
            batch_done_at: None,
            last_exit: 0.0,
            had_live: true,
        }
    }
}

#[cfg(test)]
mod vitals_tests {
    use super::*;

    fn hist(v: &[f32]) -> VecDeque<f32> {
        v.iter().cloned().collect()
    }
    fn decay(n: usize) -> Vec<f32> {
        (0..n).map(|k| 0.1 + 2.0 * (-(k as f32) * 0.08).exp()).collect()
    }

    #[test]
    fn unknown_when_few_samples() {
        assert_eq!(judge(&hist(&[]), 0.5, Health::Unknown), Health::Unknown);
        assert_eq!(judge(&hist(&[1.0, 0.9, 0.8, 0.7]), 0.5, Health::Unknown), Health::Unknown);
    }

    #[test]
    fn good_while_falling() {
        assert_eq!(judge(&hist(&decay(40)), 0.5, Health::Unknown), Health::Good);
        assert_eq!(judge(&hist(&decay(8)), 0.5, Health::Unknown), Health::Good);
    }

    #[test]
    fn nan_and_inf() {
        let mut v = decay(10);
        v.push(f32::NAN);
        assert_eq!(judge(&hist(&v), 0.5, Health::Good), Health::Nan);
        *v.last_mut().unwrap() = f32::INFINITY;
        assert_eq!(judge(&hist(&v), 0.5, Health::Good), Health::Nan);
        // even the very first sample
        assert_eq!(judge(&hist(&[f32::NAN]), 0.5, Health::Unknown), Health::Nan);
    }

    #[test]
    fn spike_then_recovers() {
        let mut v: Vec<f32> = (0..30).map(|k| 0.5 - 0.003 * k as f32).collect();
        let base = *v.last().unwrap();
        v.push(base * 4.0);
        assert_eq!(judge(&hist(&v), 0.5, Health::Good), Health::Spike);
        v.push(base * 0.99);
        assert_eq!(judge(&hist(&v), 0.5, Health::Spike), Health::Good);
        // a mild bump is not a spike
        let mut w: Vec<f32> = (0..30).map(|k| 0.5 - 0.003 * k as f32).collect();
        let b = *w.last().unwrap();
        w.push(b * 1.8);
        assert_ne!(judge(&hist(&w), 0.5, Health::Good), Health::Spike);
    }

    #[test]
    fn plateau_when_flat() {
        let mut v = decay(10);
        let flat = *v.last().unwrap();
        for k in 0..30 {
            v.push(flat * (1.0 + 0.003 * ((k as f32) * 1.7).sin()));
        }
        assert_eq!(judge(&hist(&v), 0.5, Health::Good), Health::Plateau);
        // not in the first 5% of the run, and not with too few samples
        assert_eq!(judge(&hist(&v), 0.02, Health::Good), Health::Good);
        let short: Vec<f32> = vec![1.0; 12];
        assert_eq!(judge(&hist(&short), 0.5, Health::Good), Health::Good);
    }

    #[test]
    fn loss_samples_keep_their_spacing_in_seconds() {
        // a job writing often, read on a 1 s tick or a 2 s tick: one slot per 2 s either way,
        // each holding the newest reading of its 2 s (what a 2 s tick would have read)
        let loss = |t: f64| 1.0 / (1.0 + t as f32 * 0.01);
        let mut fast = Run::demo("k", "k", 100.0, 0.0);
        let mut slow = Run::demo("k", "k", 100.0, 0.0);
        for k in 0..=41 {
            let t = 1000.0 + k as f64;
            push_loss_at(&mut fast, loss(t), 0.5, t);
            if k % 2 == 1 {
                push_loss_at(&mut slow, loss(t), 0.5, t);
            }
        }
        assert_eq!(fast.loss_hist.len(), 21);
        assert_eq!(fast.loss_hist, slow.loss_hist);
        // a NaN between slots shows at once
        push_loss_at(&mut fast, f32::NAN, 0.5, 1041.5);
        assert_eq!(fast.health, Health::Nan);
        assert_eq!(fast.loss_hist.len(), 21);
    }

    #[test]
    fn push_caps_history() {
        let mut r = Run::demo("k", "k", 100.0, 0.0);
        for k in 0..100 {
            push_loss(&mut r, 1.0 / (k + 1) as f32, 0.5);
        }
        assert_eq!(r.loss_hist.len(), LOSS_CAP);
        assert_eq!(r.health, Health::Good);
    }

    // v2 closeup
    #[test]
    fn long_history_compacts_keeping_span_spikes_and_nan() {
        let mut r = Run::demo("k", "k", 100.0, 0.0);
        let t0 = 1000.0;
        // 30 minutes of 1 s readings: a falling loss with one spike at 600 s and NaN at the end
        for k in 0..1800 {
            let t = t0 + k as f64;
            let mut v = 2.0 / (1.0 + k as f32 * 0.01);
            if (600..603).contains(&k) {
                v *= 6.0;
            }
            if k >= 1795 {
                v = f32::NAN;
            }
            push_loss_at(&mut r, v, 0.5, t);
        }
        let p = &r.loss_long.pts;
        assert!(p.len() <= LONG_CAP && p.len() >= LONG_CAP / 2, "{}", p.len());
        // the whole run's span survives compaction
        assert_eq!(p[0].0, t0);
        assert_eq!(p.last().unwrap().0, t0 + 1799.0);
        assert!(p.windows(2).all(|w| w[1].0 > w[0].0));
        // the spike survives: a point near 600 s stands well above its neighbours
        let i = p.iter().position(|q| q.0 >= t0 + 590.0).unwrap();
        let near = &p[i.saturating_sub(1)..(i + 3).min(p.len())];
        let base = 2.0 / (1.0 + 6.0);
        assert!(near.iter().any(|q| q.1 > 3.0 * base), "{near:?}");
        // and so does the NaN at the end
        assert!(p.last().unwrap().1.is_nan());
        assert!(p.iter().filter(|q| q.1.is_nan()).count() <= 2);
    }

    /// A byte order mark, or any non-ASCII text outside a string, never panics the parser (the
    /// file comes from the user's job and is read on the UI thread), and a BOM file still parses.
    #[test]
    fn a_bom_or_non_ascii_outside_strings_parses_without_a_panic() {
        let v = parse_json(b"\xEF\xBB\xBF{\"done\": 1, \"total\": 9, \"loss\": NaN}").unwrap();
        assert_eq!(v["done"], 1);
        assert_eq!(v["loss"], "nan");
        assert_eq!(parse_json(b"\xEF\xBB\xBF{\"done\": 2, \"total\": 9}").unwrap()["done"], 2);
        assert!(parse_json("{\"loss\": NaN} \u{2026}".as_bytes()).is_none());
        assert!(parse_json("{\"\u{e9}t\u{e9}\": 1, \u{e9} \"loss\": NaN}".as_bytes()).is_none());
        assert_eq!(parse_json("{\"label\": \"\u{e9}t\u{e9} \u{1f331}\", \"loss\": NaN}".as_bytes()).unwrap()["label"], "\u{e9}t\u{e9} \u{1f331}");
        for junk in ["NaN\u{e9}", "\u{e9}NaN", "[\u{1f331}, NaN]", "{\"a\": \u{e9}NaN}"] {
            let _ = parse_json(junk.as_bytes());
        }
    }

    #[test]
    fn nan_inside_strings_is_left_alone() {
        let v = parse_json(br#"{"phase": "NaNs ok", "label": "Infinity run", "loss": NaN, "best": -Infinity, "xs": [1, Infinity]}"#).unwrap();
        assert_eq!(v["phase"], "NaNs ok");
        assert_eq!(v["label"], "Infinity run");
        assert_eq!(v["loss"], "nan");
        assert_eq!(v["best"], "-inf");
        assert_eq!(v["xs"][1], "inf");
        // an escaped quote doesn't end the string early
        let v = parse_json(br#"{"label": "say \"NaN\" twice", "loss": NaN}"#).unwrap();
        assert_eq!(v["label"], "say \"NaN\" twice");
        assert_eq!(v["loss"], "nan");
    }

    #[test]
    fn python_nan_tokens_parse() {
        let v = parse_json(br#"{"done": 3, "total": 10, "loss": NaN}"#).unwrap();
        assert!(loss_value(&v["loss"]).unwrap().is_nan());
        let v = parse_json(br#"{"loss": -Infinity}"#).unwrap();
        assert_eq!(loss_value(&v["loss"]), Some(f32::NEG_INFINITY));
        let v = parse_json(br#"{"loss": "inf"}"#).unwrap();
        assert_eq!(loss_value(&v["loss"]), Some(f32::INFINITY));
        let v = parse_json(br#"{"loss": 0.25}"#).unwrap();
        assert_eq!(loss_value(&v["loss"]), Some(0.25));
        assert!(parse_json(b"{oops").is_none());
    }
}

/// `Tracker::update` on real files in a temporary project: what a job's progress files turn
/// into (runs, statuses, events) as they are written, rewritten, removed and go quiet.
#[cfg(test)]
mod tracker_tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    const T0: f64 = 1_790_000_000.0;

    struct Proj {
        root: PathBuf,
        tr: Tracker,
        /// when the project's earliest live worker started
        start: f64,
    }

    impl Proj {
        fn new(tag: &str) -> Proj {
            let root = std::env::temp_dir().join(format!("rootop-tracker-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join(".rootop")).unwrap();
            Proj { root, tr: Tracker::new(vec![]), start: T0 - 60.0 }
        }
        /// Write `rel` with `json`, its mtime at `at` (unix seconds).
        fn write(&self, rel: &str, json: &str, at: f64) {
            let p = self.root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, json).unwrap();
            let f = std::fs::File::options().write(true).open(&p).unwrap();
            f.set_modified(UNIX_EPOCH + Duration::from_secs_f64(at)).unwrap();
        }
        fn remove(&self, rel: &str) {
            std::fs::remove_file(self.root.join(rel)).unwrap();
        }
        /// One update at wall time `wall`, with `workers` live workers whose pids are `pids`.
        fn tick(&mut self, wall: f64, workers: usize, pids: &[i32], exited: bool) -> Vec<RunEvent> {
            let live = LiveInfo {
                root: &self.root,
                live_workers: workers,
                earliest_start: Some(self.start),
                cwds: vec![],
                pids: pids.iter().copied().collect(),
                exited_now: exited,
            };
            self.tr.update("p", &live, wall)
        }
        fn run(&self, stem: &str) -> &Run {
            self.tr.projects["p"].runs.iter().find(|r| r.stem == stem).unwrap_or_else(|| panic!("no run {stem}"))
        }
        fn runs(&self) -> usize {
            self.tr.projects["p"].runs.len()
        }
    }

    impl Drop for Proj {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn kinds(ev: &[RunEvent]) -> Vec<&'static str> {
        ev.iter()
            .map(|e| match e {
                RunEvent::New(..) => "new",
                RunEvent::Stage(..) => "stage",
                RunEvent::Phase(..) => "phase",
                RunEvent::Finished(..) => "finished",
                RunEvent::Stalled(..) => "stalled",
                RunEvent::Resumed(..) => "resumed",
                RunEvent::Wilted(..) => "wilted",
                RunEvent::BatchComplete(..) => "batch",
                RunEvent::Health(..) => "health",
            })
            .collect()
    }

    /// A run is adopted with its label and progress, finishes when it reaches its total, and
    /// a file from an older batch is left alone.
    #[test]
    fn a_run_is_adopted_grows_and_finishes() {
        let mut p = Proj::new("adopt");
        p.write(".rootop/a.json", r#"{"label": "lr3 s1", "done": 10, "total": 100, "now": 1790000000}"#, T0);
        p.write(".rootop/old.json", r#"{"done": 5, "total": 100}"#, T0 - 3600.0);
        assert_eq!(kinds(&p.tick(T0 + 1.0, 1, &[], false)), ["new"]);
        assert_eq!(p.runs(), 1, "the old batch's file is not adopted");
        assert_eq!((p.run("a").label.as_str(), p.run("a").frac()), ("lr3 s1", 0.1));
        p.write(".rootop/a.json", r#"{"label": "lr3 s1", "done": 60, "total": 100, "now": 1790000010}"#, T0 + 10.0);
        p.tick(T0 + 11.0, 1, &[], false);
        assert_eq!(p.run("a").status, Status::Running);
        assert!(p.run("a").rate > 0.0, "a rate from the two writes");
        p.write(".rootop/a.json", r#"{"label": "lr3 s1", "done": 100, "total": 100, "now": 1790000020}"#, T0 + 20.0);
        assert_eq!(kinds(&p.tick(T0 + 21.0, 1, &[], false)), ["finished"]);
        assert_eq!(p.run("a").status, Status::Done);
    }

    /// A file that goes quiet stalls after max(60 s, 10 intervals), and comes back when written.
    #[test]
    fn a_quiet_run_stalls_and_resumes() {
        let mut p = Proj::new("stall");
        p.write(".rootop/a.json", r#"{"done": 1, "total": 100}"#, T0);
        p.tick(T0, 1, &[], false);
        p.write(".rootop/a.json", r#"{"done": 2, "total": 100}"#, T0 + 2.0);
        p.tick(T0 + 2.0, 1, &[], false);
        assert!(p.tick(T0 + 50.0, 1, &[], false).is_empty(), "not yet");
        assert_eq!(kinds(&p.tick(T0 + 70.0, 1, &[], false)), ["stalled"]);
        p.write(".rootop/a.json", r#"{"done": 3, "total": 100}"#, T0 + 80.0);
        assert_eq!(kinds(&p.tick(T0 + 80.0, 1, &[], false)), ["resumed"]);
    }

    /// A job that writes "failed" wilts; one whose workers are all gone wilts unless complete;
    /// a file removed by its trainer counts as finished.
    #[test]
    fn failed_exited_and_removed_runs() {
        let mut p = Proj::new("ends");
        p.write(".rootop/f.json", r#"{"done": 1, "total": 10}"#, T0);
        p.write(".rootop/g.json", r#"{"done": 1, "total": 10}"#, T0);
        p.write(".rootop/h.json", r#"{"done": 1, "total": 10}"#, T0);
        p.tick(T0, 1, &[], false);
        p.write(".rootop/f.json", r#"{"done": 2, "total": 10, "status": "failed"}"#, T0 + 1.0);
        p.remove(".rootop/g.json");
        let ev = p.tick(T0 + 1.0, 1, &[], false);
        assert_eq!((p.run("f").status, p.run("g").status), (Status::Wilted, Status::Done), "{:?}", kinds(&ev));
        // the workers exit: what is still running wilts once it is a few seconds old
        assert_eq!(kinds(&p.tick(T0 + 10.0, 0, &[], true)), ["wilted"]);
        assert_eq!(p.run("h").status, Status::Wilted);
    }

    /// The same run started again after it finished (its file rewritten from the start, as the
    /// helper does for a label run twice) comes back as running, and finishes again.
    #[test]
    fn a_finished_run_written_again_runs_again() {
        let mut p = Proj::new("rerun");
        p.write(".rootop/a.json", r#"{"done": 10, "total": 10}"#, T0);
        p.write(".rootop/b.json", r#"{"done": 1, "total": 10}"#, T0);
        p.tick(T0, 1, &[], false);
        assert_eq!(p.run("a").status, Status::Done);
        p.write(".rootop/a.json", r#"{"done": 1, "total": 10}"#, T0 + 30.0);
        assert_eq!(kinds(&p.tick(T0 + 30.0, 1, &[], false)), ["resumed"]);
        assert_eq!((p.run("a").status, p.run("a").ended_at), (Status::Running, None));
        p.write(".rootop/a.json", r#"{"done": 10, "total": 10}"#, T0 + 40.0);
        assert_eq!(kinds(&p.tick(T0 + 40.0, 1, &[], false)), ["finished"]);
    }

    /// Another worker exiting (a DataLoader worker at the end of an epoch) while a run whose
    /// own process is alive goes quiet for a validation pass does not wilt it; a run without a
    /// known pid still does.
    #[test]
    fn a_run_whose_process_lives_is_not_wilted_by_another_exit() {
        let mut p = Proj::new("pid");
        p.write(".rootop/a.json", r#"{"done": 1, "total": 10, "pid": 4242}"#, T0);
        p.write(".rootop/b.json", r#"{"done": 1, "total": 10}"#, T0);
        p.tick(T0, 2, &[4242], false);
        p.tick(T0 + 5.0, 2, &[4242], true);
        assert_eq!(kinds(&p.tick(T0 + 45.0, 1, &[4242], false)), ["wilted"]);
        assert_eq!((p.run("a").status, p.run("b").status), (Status::Running, Status::Wilted));
    }

    /// A run reported both ways (a `[[progress]]` mapped file and a standard `.rootop/` file
    /// of the same name) is the standard one, once: the mapped file is not adopted again (and
    /// announced as new) on every tick.
    #[test]
    fn a_run_reported_both_ways_is_adopted_once() {
        let mut p = Proj::new("both");
        std::fs::write(p.root.join(".rootop.toml"), "[[progress]]\nglob = \"runs/*.json\"\n").unwrap();
        p.write("runs/a.json", r#"{"done": 1, "total": 10}"#, T0);
        p.write(".rootop/a.json", r#"{"done": 1, "total": 10}"#, T0);
        let first = p.tick(T0, 1, &[], false);
        assert_eq!(p.runs(), 1);
        assert!(kinds(&first).iter().filter(|k| **k == "new").count() <= 2, "{:?}", kinds(&first));
        for k in 1..20 {
            let ev = p.tick(T0 + k as f64, 1, &[], false);
            assert!(ev.is_empty(), "tick {k}: {:?}", kinds(&ev));
        }
        assert_eq!(p.runs(), 1);
        assert!(p.tr.projects["p"].sources[p.run("a").spec].default, "the standard file is the one kept");
    }

    /// The next batch's start is its own: a batch that runs hours after the last one finished
    /// does not report the gap as part of its duration.
    #[test]
    fn a_new_batch_starts_its_own_clock() {
        let mut p = Proj::new("batch");
        p.write(".rootop/a.json", r#"{"done": 5, "total": 10}"#, T0);
        p.write(".rootop/b.json", r#"{"done": 5, "total": 10}"#, T0);
        p.tick(T0, 2, &[], false);
        p.write(".rootop/a.json", r#"{"done": 10, "total": 10}"#, T0 + 60.0);
        p.write(".rootop/b.json", r#"{"done": 10, "total": 10}"#, T0 + 60.0);
        assert!(kinds(&p.tick(T0 + 60.0, 2, &[], false)).contains(&"batch"));
        // idle: the finished runs leave after ten minutes
        p.tick(T0 + 900.0, 0, &[], false);
        assert_eq!(p.runs(), 0);
        let later = T0 + 5.0 * 3600.0;
        p.start = later - 30.0;
        p.write(".rootop/c.json", r#"{"done": 1, "total": 10}"#, later);
        p.write(".rootop/d.json", r#"{"done": 1, "total": 10}"#, later + 1.0);
        p.tick(later + 1.0, 2, &[], false);
        assert_eq!(p.tr.projects["p"].batch_start, Some(later));
        p.write(".rootop/c.json", r#"{"done": 10, "total": 10}"#, later + 600.0);
        p.write(".rootop/d.json", r#"{"done": 10, "total": 10}"#, later + 600.0);
        let ev = p.tick(later + 600.0, 2, &[], false);
        let dur = ev.iter().find_map(|e| if let RunEvent::BatchComplete(_, d) = e { Some(*d) } else { None });
        assert_eq!(dur, Some(600.0));
    }
}
