//! Disk view: one paced background scan of ~ (blocks actually used, low CPU and I/O priority),
//! cached in ~/.cache/rootop/disk.json. Afterwards only changed folders are re-read: macOS names
//! them through FSEvents and lists big recent files with a live Spotlight query; Linux re-walks
//! the top-level folders every 30 minutes and finds big recent files during the walks. A full
//! recheck walks ~ again once a week (or within a day if the totals outgrow the disk).
//! rootop never deletes anything.

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod plat;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod plat;
use crate::config::{Config, expand};
use crate::fmt;
use crate::sys;
use crate::ui::App;
use crate::ui::color::*;
use libc::{c_int, c_void};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::CString;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

type Candidate = (String, u64, i64, Option<(i64, f64)>);

/// Set by the UI while the Disk view is on screen.
pub static DISK_VISIBLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The capacity bar's free part, and its legend swatch (dark, but visible on the panel).
const FREE_BAR: Rgb = hex(0x37412f);
const DEPTH: usize = 3; // folder sizes are kept for ~/a/b/c and above

#[derive(Serialize, Deserialize, Default, Clone)]
struct Cache {
    version: u32,
    scanned_at: f64,
    sizes: HashMap<String, u64>,
    /// first size seen today, for "growth today"
    day: i64,
    baseline: HashMap<String, u64>,
    free_hist: Vec<(f64, u64)>,
    apps: u64,
}

#[derive(Clone, Default)]
pub struct Recent {
    pub path: String,
    pub size: u64,
    pub mtime: f64,
    pub seen: f64,
}

#[derive(Default)]
pub struct Shared {
    sizes: HashMap<String, u64>,
    /// sparse: first size seen today, only for folders whose size changed since (keyed by path hash)
    baseline: HashMap<u64, u64>,
    day: i64,
    pub recent: Vec<Recent>,
    pub scanning: bool,
    pub scanned_dirs: u64,
    pub scanned_at: f64,
    pub reads: VecDeque<(f64, u64)>, // directory reads (rolling minute)
    pub watching: bool,
    pub spotlight: bool,
    pub apps: u64,
    hist: VecDeque<(f64, HashMap<u64, u64>)>, // size snapshots (depth ≤ 2, by path hash) for "+X in 20m"
    dirty: bool,
    pub cache_loaded: bool,
    free_hist: Vec<(f64, u64)>,
    big_at: f64,
    pub scan_cpu_10m: f64,
}

pub struct Disk {
    pub sh: Arc<Mutex<Shared>>,
    pub free_hist: VecDeque<(f64, u64)>,
    last_hist: f64,
    home: String,
    roots: Vec<String>,
    skip: Vec<String>,
    _tx: Option<Sender<Vec<(String, u32)>>>,
    pub new_rows: HashMap<String, f64>,
    glanced: Option<Glance>,
    /// the tree close-up (drawn by `draw_view`; shown as an image in graphics terminals)
    pub tower: crate::ui::canvas::Canvas,
    pub tower_rect: Option<Rect>,
    /// HD: the tree panel's own Sky Garden (its world layer is cached apart from the
    /// garden strip's)
    pub hd: Box<crate::ui::hd::Hd>,
    /// the tree panel's interior and the whole screen from the last full draw of this view:
    /// while the panel moves (flames, embers), frames in between redraw only the panel
    panel: Option<Rect>,
    screen: Buffer,
}

/// What the Guardian Tree needs each data tick: the usage split (see `categories_of`) and the
/// recent big files (path, bytes, modified).
pub type Glance = ([u64; 6], Vec<(String, u64, f64)>);

fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}
fn cache_path() -> PathBuf {
    expand("~/.cache/rootop/disk.json")
}
fn today() -> i64 {
    let t = now() as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    (tm.tm_year as i64) * 400 + tm.tm_yday as i64
}

impl Shared {
    /// Remember today's first size of `k` before it changes.
    fn note_base(&mut self, k: &str) {
        let h = fnv(k);
        if !self.baseline.contains_key(&h) {
            let old = self.sizes.get(k).copied().unwrap_or(0);
            self.baseline.insert(h, old);
        }
    }
    /// Add `d` bytes to folder `p` if tracked, and to every tracked ancestor up to `home`.
    fn add_up(&mut self, home: &str, p: &str, d: i64) {
        let mut anc = p.to_string();
        loop {
            if self.sizes.contains_key(&anc) {
                self.note_base(&anc);
                let v = self.sizes.get_mut(&anc).unwrap();
                *v = (*v as i64 + d).max(0) as u64;
            }
            match anc.rfind('/') {
                Some(i) if i >= home.len() => anc.truncate(i),
                _ => break,
            }
        }
    }
    fn set_size(&mut self, k: String, v: u64) {
        if self.sizes.get(&k) != Some(&v) {
            self.note_base(&k);
        }
        self.sizes.insert(k, v);
    }
    /// Swap in the sizes of a full recheck. A recheck corrects drift, it is not growth: today's
    /// baselines move by the same amount, and the recent-growth history starts over.
    fn replace_sizes(&mut self, fresh: HashMap<String, u64>) {
        for (k, new) in &fresh {
            if let (Some(b), Some(old)) = (self.baseline.get_mut(&fnv(k)), self.sizes.get(k)) {
                *b = (*b as i64 + *new as i64 - *old as i64).max(0) as u64;
            }
        }
        self.sizes = fresh;
        self.hist.clear();
    }
    fn snapshot(&self, home: &str) -> HashMap<u64, u64> {
        self.sizes.iter().filter(|(k, _)| depth_of(home, k) <= 2).map(|(k, v)| (fnv(k), *v)).collect()
    }
    pub fn size_of(&self, p: &str) -> Option<u64> {
        self.sizes.get(p).copied()
    }
    pub fn sizes_len(&self) -> usize {
        self.sizes.len()
    }
}

impl Disk {
    /// `--demo`: made-up folder sizes and big files (no scan, no watcher threads).
    pub fn demo() -> Self {
        let home = sys::home();
        let h = |s: &str| format!("{home}/{s}");
        let sh = Arc::new(Mutex::new(Shared::default()));
        {
            let mut g = sh.lock().unwrap();
            let gb = |x: f64| (x * 1e9) as u64;
            for (k, v) in [
                ("code", 64.0),
                ("code/demo-lab", 41.2),
                ("code/web-app", 12.1),
                ("code/notebooks", 6.3),
                ("Downloads", 26.2),
                ("Library", 61.0),
                ("Library/Caches", 11.8),
                ("Library/Application Support", 22.4),
                ("Library/Application Support/Editor", 9.1),
                ("Documents", 6.8),
                ("Movies", 14.5),
                (".cache", 9.4),
                (".cache/huggingface", 7.6),
                ("Library/Developer/Xcode/DerivedData", 6.1),
                ("code/demo-lab/.venv", 3.2),
                ("Library/Containers", 5.4),
                ("Library/Application Support/Browser", 4.8),
                ("Pictures", 4.1),
                ("Library/Mail", 2.6),
                (".docker", 2.2),
                ("Music", 1.9),
                ("Library/Application Support/Chat", 1.7),
                (".npm", 1.3),
                ("Desktop", 1.1),
                ("Library/Logs", 0.8),
                (".rustup", 0.7),
                ("code/demo-lab/data", 18.0),
                ("code/demo-lab/checkpoints", 14.6),
                ("Library/Group Containers", 3.9),
                (".ollama", 3.6),
                ("Library/Application Support/Music", 1.5),
                (".conda", 2.9),
                (".gradle", 1.2),
                ("Library/Photos", 2.4),
                (".vscode", 0.9),
                ("Library/Messages", 1.0),
                (".local", 0.6),
                ("Public", 0.55),
                ("Library/Fonts", 0.52),
            ] {
                g.sizes.insert(h(k), gb(v));
            }
            g.sizes.insert(home.clone(), gb(204.0));
            g.baseline.insert(fnv(&h("code/demo-lab")), gb(40.0));
            g.apps = gb(26.9);
            g.scanned_at = now() - 7200.0;
            g.watching = true;
            g.spotlight = true;
            let t = now();
            g.recent = vec![
                Recent { path: h("Downloads/dataset-shards.tar"), size: gb(4.2), mtime: t - 600.0, seen: 0.0 },
                Recent { path: h("code/demo-lab/checkpoints/epoch-40.pt"), size: gb(1.8), mtime: t - 90_000.0, seen: 0.0 },
                Recent { path: h("Movies/screen-recording.mov"), size: gb(0.9), mtime: t - 200_000.0, seen: 0.0 },
                Recent { path: h("code/web-app/node_modules/.cache/build.pack"), size: gb(0.7), mtime: t - 260_000.0, seen: 0.0 },
                Recent { path: h("Downloads/installer.dmg"), size: gb(0.6), mtime: t - 400_000.0, seen: 0.0 },
            ];
            g.cache_loaded = true;
        }
        let free_hist = (0..24).map(|i| (now() - (24 - i) as f64 * 3600.0, (150e9 - i as f64 * 0.23e9) as u64)).collect();
        Disk {
            sh,
            free_hist,
            last_hist: now(),
            home: home.clone(),
            roots: vec![h("code")],
            skip: vec![],
            _tx: None,
            new_rows: HashMap::new(),
            glanced: None,
            tower: crate::ui::canvas::Canvas::new(1, 1),
            tower_rect: None,
            hd: Box::default(),
            panel: None,
            screen: Buffer::empty(Rect::default()),
        }
    }

    pub fn start(cfg: &Config) -> Self {
        let home = sys::home();
        let roots: Vec<String> = cfg.roots.iter().map(|r| expand(r).to_string_lossy().to_string()).collect();
        let mut skip: Vec<String> = cfg.disk_skip.iter().map(|r| expand(r).to_string_lossy().to_string()).collect();
        skip.push(expand("~/Library/CloudStorage").to_string_lossy().to_string());
        skip.push(expand("~/Library/Mobile Documents").to_string_lossy().to_string());
        skip.push(expand("~/.cache/rootop").to_string_lossy().to_string());
        let sh = Arc::new(Mutex::new(Shared::default()));
        let mut free_hist = VecDeque::new();
        // load cache: sizes show immediately on restart
        let mut need_scan = true;
        if let Ok(s) = std::fs::read(cache_path())
            && let Ok(c) = serde_json::from_slice::<Cache>(&s)
            && c.version == 2
        {
            let mut g = sh.lock().unwrap();
            let abs = |k: String| if k.is_empty() { home.clone() } else { format!("{home}/{k}") };
            g.sizes = c.sizes.into_iter().map(|(k, v)| (abs(k), v)).collect();
            g.scanned_at = c.scanned_at;
            g.apps = c.apps;
            g.day = today();
            if c.day == today() {
                for (k, v) in c.baseline {
                    g.baseline.insert(fnv(&abs(k)), v);
                }
            }
            g.cache_loaded = true;
            free_hist = c.free_hist.into_iter().filter(|(t, _)| now() - t < 86400.0).collect();
            need_scan = g.sizes.is_empty();
        }
        if need_scan {
            sh.lock().unwrap().scanning = true;
        }
        let (tx, rx) = channel::<Vec<(String, u32)>>();
        {
            let sh2 = sh.clone();
            let home2 = home.clone();
            let skip2 = skip.clone();
            std::thread::Builder::new().name("rootop-scan".into()).stack_size(256 * 1024).spawn(move || scanner(sh2, home2, skip2, rx, need_scan)).ok();
        }
        {
            let sh2 = sh.clone();
            let home2 = home.clone();
            let tx2 = tx.clone();
            std::thread::Builder::new().name("rootop-watch".into()).stack_size(256 * 1024).spawn(move || plat::watcher(sh2, home2, tx2)).ok();
        }
        Disk {
            sh,
            free_hist,
            last_hist: 0.0,
            home,
            roots,
            skip,
            _tx: Some(tx),
            new_rows: HashMap::new(),
            glanced: None,
            tower: crate::ui::canvas::Canvas::new(1, 1),
            tower_rect: None,
            hd: Box::default(),
            panel: None,
            screen: Buffer::empty(Rect::default()),
        }
    }

    /// Called every data tick (cheap: no disk access, and it never waits for the scanner, which
    /// runs at the lowest priority and may hold the lock for a while on a busy machine).
    pub fn poll(&mut self, fs: sys::Fs) {
        let t = now();
        if fs.total > 0 && t - self.last_hist >= 300.0 {
            self.free_hist.push_back((t, fs.free));
            while self.free_hist.front().map(|(x, _)| t - x > 86400.0).unwrap_or(false) {
                self.free_hist.pop_front();
            }
            self.last_hist = t;
        }
        let Ok(mut g) = self.sh.try_lock() else { return };
        for r in &g.recent {
            if !self.new_rows.contains_key(&r.path) {
                self.new_rows.insert(r.path.clone(), if g.cache_loaded || t - r.seen > 5.0 { 0.0 } else { r.seen });
            }
        }
        // the scanner thread persists disk.json and dirs.bin together; it needs the free history
        if g.free_hist.len() != self.free_hist.len() {
            g.free_hist = self.free_hist.iter().cloned().collect();
        }
    }
}

/// Cache on disk: paths relative to ~, and the day's baseline only where it differs (≈200 KB).
fn cache_of(g: &Shared, free_hist: &[(f64, u64)], home: &str) -> Cache {
    let rel = |k: &String| k.strip_prefix(home).map(|r| r.trim_start_matches('/').to_string()).unwrap_or_else(|| k.clone());
    let sizes: HashMap<String, u64> = g.sizes.iter().map(|(k, v)| (rel(k), *v)).collect();
    let baseline: HashMap<String, u64> = g.sizes.iter().filter_map(|(k, v)| g.baseline.get(&fnv(k)).filter(|b| *b != v).map(|b| (rel(k), *b))).collect();
    Cache { version: 2, scanned_at: g.scanned_at, sizes, day: today(), baseline, free_hist: free_hist.to_vec(), apps: g.apps }
}

fn save(c: &Cache) {
    let p = cache_path();
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    if let Ok(s) = serde_json::to_vec(c) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(tmp, p);
        }
    }
}

// ------------------------------------------------------------------ scanning
/// Per-folder "own bytes" (files directly inside), keyed by path hash. Sorted parallel arrays
/// (12 bytes per folder, KiB precision is exact for 4 KiB blocks) plus a small overlay for new folders.
/// CPU time of the calling thread (seconds).
fn thread_cpu() -> f64 {
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    ts.tv_sec as f64 + ts.tv_nsec as f64 / 1e9
}

/// Keeps the scanner's CPU use smooth: work in slices of ≤4 ms, then sleep so the average
/// duty cycle stays at `duty` (no spikes in `top`, just a low steady trickle while it works).
struct Pacer {
    duty: f64,
    slice_start: f64,
}
impl Pacer {
    fn new(duty: f64) -> Self {
        Pacer { duty, slice_start: thread_cpu() }
    }
    fn step(&mut self) {
        let busy = thread_cpu() - self.slice_start;
        if busy >= 0.004 {
            std::thread::sleep(std::time::Duration::from_secs_f64(busy * (1.0 / self.duty - 1.0)));
            self.slice_start = thread_cpu();
        }
    }
}

struct Scan<'a> {
    sizes: &'a mut HashMap<String, u64>,
    skip: &'a [String],
    dev: u64,
    dirs: u64,
    buf: Vec<u8>,
    reads: u64,
    pacer: &'a mut Pacer,
    own: &'a mut Vec<(u64, u32)>,
}

impl<'a> Scan<'a> {
    /// Allocated bytes under `path` (recursively). Records sizes for dirs at depth ≤ DEPTH.
    fn dir(&mut self, fd: c_int, path: &str, depth: usize) -> u64 {
        let (mut total, subdirs, reads) = plat::read_dir(fd, path, &mut self.buf, Some(self.dev), self.pacer);
        self.reads += reads;
        self.dirs += 1;
        self.own.push((fnv(path), kib(total)));
        for name in subdirs {
            let child = format!("{path}/{name}");
            if self.skip.contains(&child) {
                continue;
            }
            let c = CString::new(name.as_bytes()).unwrap_or_default();
            let cfd = unsafe { libc::openat(fd, c.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
            if cfd < 0 {
                continue;
            }
            let s = self.dir(cfd, &child, depth + 1);
            unsafe { libc::close(cfd) };
            total += s;
        }
        if depth <= DEPTH {
            self.sizes.insert(path.to_string(), total);
        }
        total
    }
}

fn scan_path(path: &str, skip: &[String], depth: usize, out: &mut HashMap<String, u64>, pacer: &mut Pacer, own: &mut Vec<(u64, u32)>) -> (u64, u64, u64) {
    let c = CString::new(path).unwrap_or_default();
    let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC) };
    if fd < 0 {
        return (0, 0, 0);
    }
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    unsafe { libc::fstat(fd, &mut st) };
    let mut s = Scan { sizes: out, skip, dev: st.st_dev as u64, dirs: 0, buf: vec![0u8; 32 * 1024], reads: 0, pacer, own };
    let total = s.dir(fd, path, depth);
    unsafe { libc::close(fd) };
    (total, s.dirs, s.reads)
}

/// Where a re-walked folder's change in size is added up from: its parent when the walk set
/// the folder's own size already (it always does when the folder could be opened), else itself.
fn rescan_delta_at(home: &str, p: &str, walk_set_it: bool) -> String {
    match p.rfind('/') {
        Some(i) if walk_set_it && i >= home.len() => p[..i].to_string(),
        _ => p.to_string(),
    }
}

fn depth_of(home: &str, p: &str) -> usize {
    p.strip_prefix(home).map(|r| r.split('/').filter(|x| !x.is_empty()).count()).unwrap_or(99)
}

pub fn fnv(p: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in p.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
/// Bytes → KiB (exact for 4 KiB allocation blocks), clamped below the tombstone value.
fn kib(b: u64) -> u32 {
    b.div_ceil(1024).min(GONE as u64 - 1) as u32
}
const GONE: u32 = u32::MAX;

/// Per-folder "own bytes" (files directly inside), keyed by path hash: a sorted array of
/// 12-byte records in ~/.cache/rootop/dirs.bin, memory-mapped read-only. Updates are written
/// in place with pwrite, so the table lives in the OS file cache, not in rootop's footprint.
/// Folders not in the file yet go to a small in-memory overlay that is merged on compaction.
/// The file's size follows the number of folders in ~ (≈1.6 MB here) and never accumulates.
struct OwnFile {
    path: PathBuf,
    fd: c_int,
    map: *const u8,
    n: usize,
    extra: HashMap<u64, u32>,
    /// updates to folders already in the file; written in place by `flush` together with disk.json
    pending: HashMap<u64, u32>,
}
unsafe impl Send for OwnFile {}
fn own_path() -> PathBuf {
    expand("~/.cache/rootop/dirs.bin")
}
impl OwnFile {
    fn open_at(path: &std::path::Path) -> Option<OwnFile> {
        let c = CString::new(path.to_string_lossy().as_bytes()).ok()?;
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) };
        if fd < 0 {
            return None;
        }
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        unsafe { libc::fstat(fd, &mut st) };
        let len = st.st_size as usize;
        if len == 0 || !len.is_multiple_of(12) {
            unsafe { libc::close(fd) };
            return None;
        }
        let map = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_SHARED, fd, 0) };
        if map == libc::MAP_FAILED {
            unsafe { libc::close(fd) };
            return None;
        }
        Some(OwnFile { path: path.to_path_buf(), fd, map: map as *const u8, n: len / 12, extra: HashMap::new(), pending: HashMap::new() })
    }
    /// Write a fresh file at `p` from records (sorted, deduped), then map it.
    fn create_at(p: &std::path::Path, mut recs: Vec<(u64, u32)>) -> Option<OwnFile> {
        recs.sort_by_key(|r| r.0); // stable: for duplicate keys the first record wins
        recs.dedup_by_key(|r| r.0);
        let mut v = Vec::with_capacity(recs.len() * 12);
        for (k, x) in recs.iter().filter(|r| r.1 != GONE) {
            v.extend_from_slice(&k.to_le_bytes());
            v.extend_from_slice(&x.to_le_bytes());
        }
        drop(recs);
        let _ = std::fs::create_dir_all(p.parent()?);
        let tmp = p.with_extension("bin.tmp");
        std::fs::write(&tmp, &v).ok()?;
        std::fs::rename(&tmp, p).ok()?;
        OwnFile::open_at(p)
    }
    fn key_at(&self, i: usize) -> u64 {
        let mut b = [0u8; 8];
        unsafe { std::ptr::copy_nonoverlapping(self.map.add(i * 12), b.as_mut_ptr(), 8) };
        u64::from_le_bytes(b)
    }
    fn val_at(&self, i: usize) -> u32 {
        let mut b = [0u8; 4];
        unsafe { std::ptr::copy_nonoverlapping(self.map.add(i * 12 + 8), b.as_mut_ptr(), 4) };
        u32::from_le_bytes(b)
    }
    fn find(&self, k: u64) -> Option<usize> {
        let (mut lo, mut hi) = (0usize, self.n);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let km = self.key_at(mid);
            if km == k {
                return Some(mid);
            }
            if km < k { lo = mid + 1 } else { hi = mid }
        }
        None
    }
    fn get(&self, k: u64) -> Option<u64> {
        let v = match self.extra.get(&k).or_else(|| self.pending.get(&k)) {
            Some(v) => *v,
            None => self.val_at(self.find(k)?),
        };
        if v == GONE { None } else { Some(v as u64 * 1024) }
    }
    fn set_raw(&mut self, k: u64, v: u32) {
        match self.find(k) {
            Some(_) => {
                self.pending.insert(k, v);
                self.extra.remove(&k);
            }
            None => {
                if v == GONE {
                    self.extra.remove(&k);
                } else {
                    self.extra.insert(k, v);
                }
            }
        }
    }
    fn set(&mut self, k: u64, bytes: u64) {
        self.set_raw(k, kib(bytes));
    }
    fn remove(&mut self, k: u64) -> Option<u64> {
        let old = self.get(k);
        self.set_raw(k, GONE);
        old
    }
    /// Write buffered in-place updates (called right after disk.json is saved, so both agree).
    fn flush(&mut self) {
        let pend: Vec<(u64, u32)> = self.pending.drain().collect();
        for (k, v) in pend {
            let mut lo = 0usize;
            let mut hi = self.n;
            let mut at = None;
            while lo < hi {
                let mid = (lo + hi) / 2;
                let km = self.key_at(mid);
                if km == k {
                    at = Some(mid);
                    break;
                }
                if km < k { lo = mid + 1 } else { hi = mid }
            }
            if let Some(i) = at {
                let b = v.to_le_bytes();
                unsafe { libc::pwrite(self.fd, b.as_ptr() as *const c_void, 4, (i * 12 + 8) as libc::off_t) };
            }
        }
    }
    fn needs_compact(&self) -> bool {
        self.extra.len() >= 4096
    }
    /// Merge the overlay into the file (rewrites ≈1.6 MB, rarely; done at a persist point).
    fn compact(self) -> OwnFile {
        let mut recs: Vec<(u64, u32)> = (0..self.n)
            .map(|i| {
                let k = self.key_at(i);
                (k, *self.pending.get(&k).unwrap_or(&self.val_at(i)))
            })
            .collect();
        recs.extend(self.extra.iter().map(|(k, v)| (*k, *v)));
        // overlay wins: put it last and dedup keeping the last
        recs.reverse();
        recs.sort_by_key(|r| r.0);
        let path = self.path.clone();
        drop(self);
        OwnFile::create_at(&path, recs).unwrap_or(OwnFile { path, fd: -1, map: std::ptr::null(), n: 0, extra: HashMap::new(), pending: HashMap::new() })
    }
}
impl Drop for OwnFile {
    fn drop(&mut self) {
        if !self.map.is_null() {
            unsafe { libc::munmap(self.map as *mut c_void, self.n * 12) };
        }
        if self.fd >= 0 {
            unsafe { libc::close(self.fd) };
        }
    }
}

/// One directory read: bytes of the files directly inside `path`, and its subfolder names.
fn scan_own(path: &str, buf: &mut Vec<u8>, pacer: &mut Pacer) -> Option<(u64, Vec<String>, u64)> {
    let c = CString::new(path).ok()?;
    let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC) };
    if fd < 0 {
        return None;
    }
    let r = plat::read_dir(fd, path, buf, None, pacer);
    unsafe { libc::close(fd) };
    Some(r)
}

fn apply_part(sh: &Arc<Mutex<Shared>>, part: HashMap<String, u64>) {
    let mut g = sh.lock().unwrap();
    for (k, v) in part {
        g.set_size(k, v);
    }
}

/// A full recheck re-walks the whole home folder this often, so sizes can never drift for long.
const RECHECK_EVERY: f64 = 7.0 * 86400.0;

/// One paced walk of every folder in `home`. The first scan fills sizes in as it goes (≈15% of
/// one core, once); a recheck (≈5%) builds fresh sizes aside and swaps them in at the end, so the
/// view never shows a half-walked total. Writes a fresh folder table at `table_path`.
fn full_scan(sh: &Arc<Mutex<Shared>>, home: &str, skip: &[String], first: bool, table_path: &std::path::Path) -> Option<OwnFile> {
    let mut pacer = Pacer::new(if first { 0.15 } else { 0.05 });
    if first {
        sh.lock().unwrap().scanning = true;
    }
    let mut recs: Vec<(u64, u32)> = Vec::new();
    let mut tops: Vec<String> = std::fs::read_dir(home)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false))
                .map(|e| e.path().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    tops.sort();
    let mut fresh: HashMap<String, u64> = HashMap::new();
    let mut home_total = 0u64;
    for top in tops {
        if skip.contains(&top) {
            continue;
        }
        let mut part = HashMap::new();
        let (tot, dirs, reads) = scan_path(&top, skip, 1, &mut part, &mut pacer, &mut recs);
        home_total += tot;
        let mut g = sh.lock().unwrap();
        if first {
            g.scanned_dirs += dirs;
        }
        g.reads.push_back((now(), reads));
        if first {
            for (k, v) in part {
                g.sizes.insert(k, v);
            }
        } else {
            fresh.extend(part);
        }
    }
    let atot = if cfg!(test) { 0 } else { scan_path(plat::APPS, &[], 99, &mut HashMap::new(), &mut pacer, &mut Vec::new()).0 };
    let table = OwnFile::create_at(table_path, recs);
    let mut g = sh.lock().unwrap();
    if first {
        g.sizes.insert(home.to_string(), home_total);
    } else {
        fresh.insert(home.to_string(), home_total);
        g.replace_sizes(fresh);
    }
    g.apps = atot;
    g.scanning = false;
    g.scanned_at = now();
    g.dirty = true;
    let snap = g.snapshot(home);
    g.hist.push_back((now(), snap));
    table
}

/// Bytes the volume holding `p` can hold (0 if unknown).
fn volume_bytes(p: &str) -> u64 {
    let Ok(c) = CString::new(p) else { return 0 };
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return 0;
    }
    st.f_blocks as u64 * st.f_frsize as u64
}

fn is_dir(p: &str) -> bool {
    std::fs::symlink_metadata(p).map(|m| m.is_dir()).unwrap_or(false)
}

/// `p` cut back to `depth` folders below `home`.
fn ancestor_at(home: &str, p: &str, depth: usize) -> String {
    let rest = p.strip_prefix(home).unwrap_or("");
    let parts: Vec<&str> = rest.split('/').filter(|x| !x.is_empty()).take(depth).collect();
    format!("{home}/{}", parts.join("/"))
}

/// The incremental side of the scanner: turns FSEvents folders into size changes.
struct Inc {
    home: String,
    skip: Vec<String>,
    table: OwnFile,
    pacer: Pacer,
    buf: Vec<u8>,
    next_ok: HashMap<u64, f64>,
    deferred: HashMap<String, u32>,
    dlog: bool,
}

/// What one batch did: directory reads, whether any size changed, whether a change was big.
#[derive(Default)]
struct BatchOut {
    reads: u64,
    changed: bool,
    big: bool,
}

impl Inc {
    /// Where an event is handled. A removal is handled at the topmost folder that is gone (the
    /// one whose parent is still there): when that is deeper than the tracked depth, or the event
    /// was coalesced there, its tracked ancestor is walked again; subtracting only the reported
    /// folder's own files left everything below it counted forever (how a deleted worktree's
    /// `target/` stayed in the totals). A folder under a tracked folder with no size yet (just
    /// made, or made again) is handled by walking the topmost such folder whole, so stale records
    /// of what used to be there are never trusted.
    fn target(&mut self, sh: &Arc<Mutex<Shared>>, p: String, flags: u32) -> (String, u32, bool) {
        let home_len = self.home.len();
        let parent = |q: &str| q.rfind('/').map(|i| q[..i].to_string()).unwrap_or_default();
        if !is_dir(&p) {
            let mut q = p;
            self.table.remove(fnv(&q));
            loop {
                let up = parent(&q);
                if up.len() <= home_len || is_dir(&up) {
                    break;
                }
                q = up;
                self.table.remove(fnv(&q));
            }
            if depth_of(&self.home, &q) > DEPTH {
                return (ancestor_at(&self.home, &q, DEPTH), 0x1, false);
            }
            return (q, flags, true);
        }
        let depth = depth_of(&self.home, &p);
        {
            let g = sh.lock().unwrap();
            for i in 1..=depth.min(DEPTH) {
                let a = ancestor_at(&self.home, &p, i);
                if !g.sizes.contains_key(&a) {
                    return (a, 0x1, false);
                }
            }
        }
        if depth > DEPTH && flags & 0x7 != 0 {
            return (ancestor_at(&self.home, &p, DEPTH), 0x1, false);
        }
        (p, flags, false)
    }

    /// A tracked folder is gone: take its whole size off its ancestors (or, untracked, its own
    /// files). Its table record goes too, so a later event for it subtracts nothing twice.
    fn forget(&mut self, sh: &Arc<Mutex<Shared>>, p: &str, out: &mut BatchOut) {
        let own = self.table.remove(fnv(p)).unwrap_or(0);
        let mut g = sh.lock().unwrap();
        let prefix = format!("{p}/");
        let (from, d) = match g.sizes.remove(p) {
            Some(w) => (p.rfind('/').map(|i| p[..i].to_string()).unwrap_or_default(), -(w as i64)),
            None => (p.to_string(), -(own as i64)),
        };
        g.sizes.retain(|k, _| !k.starts_with(&prefix));
        if d != 0 {
            g.add_up(&self.home, &from, d);
            out.changed = true;
            out.big |= d.abs() > 400_000_000;
        }
    }

    /// Walk tracked folder `p` again: its new size replaces the old and its ancestors move by the difference.
    fn rewalk(&mut self, sh: &Arc<Mutex<Shared>>, p: &str, out: &mut BatchOut) {
        // what the totals hold for `p` now; with no size of its own yet (just made), that is its
        // own files plus the tracked subfolders already counted, which the walk replaces
        let old = {
            let g = sh.lock().unwrap();
            g.sizes.get(p).copied().unwrap_or_else(|| {
                let prefix = format!("{p}/");
                let subs: u64 = g.sizes.iter().filter(|(k, _)| k.strip_prefix(&prefix).map(|r| !r.contains('/')).unwrap_or(false)).map(|(_, v)| *v).sum();
                self.table.get(fnv(p)).unwrap_or(0) + subs
            })
        };
        let mut part = HashMap::new();
        let mut recs = Vec::new();
        let (tot, _, r) = scan_path(p, &self.skip, depth_of(&self.home, p), &mut part, &mut self.pacer, &mut recs);
        out.reads += r;
        for (k, v) in recs {
            self.table.set_raw(k, v);
        }
        let mut g = sh.lock().unwrap();
        let prefix = format!("{p}/");
        g.sizes.retain(|k, _| !k.starts_with(&prefix));
        // the walk set this folder's own size: its change goes to the ancestors only
        let at = rescan_delta_at(&self.home, p, part.contains_key(p));
        for (k, v) in part {
            g.set_size(k, v);
        }
        let d = tot as i64 - old as i64;
        if d != 0 {
            g.add_up(&self.home, &at, d);
            out.changed = true;
            out.big |= d.abs() > 400_000_000;
        }
    }

    /// One read of folder `p`: the change in its own files, plus any subfolder never seen before
    /// (walked whole) and any tracked subfolder that is no longer there (forgotten whole).
    fn reread(&mut self, sh: &Arc<Mutex<Shared>>, p: &str, out: &mut BatchOut) {
        let key = fnv(p);
        let old_own = self.table.get(key).unwrap_or(0);
        let Some((new_own, subs, r)) = scan_own(p, &mut self.buf, &mut self.pacer) else {
            self.forget(sh, p, out);
            return;
        };
        out.reads += r;
        let mut d = new_own as i64 - old_own as i64;
        self.table.set(key, new_own);
        let depth = depth_of(&self.home, p);
        for sub in &subs {
            let cp = format!("{p}/{sub}");
            let known = self.table.get(fnv(&cp)).is_some() && (depth + 1 > DEPTH || sh.lock().unwrap().sizes.contains_key(&cp));
            if known || self.skip.contains(&cp) {
                continue;
            }
            let mut part = HashMap::new();
            let mut recs = Vec::new();
            let (tot, _, r) = scan_path(&cp, &self.skip, depth + 1, &mut part, &mut self.pacer, &mut recs);
            out.reads += r;
            for (k, v) in recs {
                self.table.set_raw(k, v);
            }
            apply_part(sh, part);
            d += tot as i64;
        }
        if d != 0 {
            sh.lock().unwrap().add_up(&self.home, p, d);
            out.changed = true;
            out.big |= d.abs() > 400_000_000;
        }
        if depth < DEPTH {
            let prefix = format!("{p}/");
            let vanished: Vec<String> = {
                let g = sh.lock().unwrap();
                g.sizes.keys().filter(|k| k.strip_prefix(&prefix).map(|r| !r.contains('/') && !subs.iter().any(|s| s == r)).unwrap_or(false)).cloned().collect()
            };
            for c in vanished {
                self.forget(sh, &c, out);
            }
        }
    }

    /// Handle one batch of FSEvents folders. Each change is applied at once, so a re-walk later
    /// in the batch starts from sizes that already include it (nothing is counted twice).
    fn batch(&mut self, sh: &Arc<Mutex<Shared>>, events: Vec<(String, u32)>, tnow: f64) -> BatchOut {
        let mut out = BatchOut::default();
        let mut seen: HashSet<String> = HashSet::new();
        for (p, flags) in events {
            if !p.starts_with(&self.home) || p.len() <= self.home.len() || self.skip.iter().any(|s| p == *s || p.starts_with(&format!("{s}/"))) {
                continue;
            }
            let (p, flags, gone) = self.target(sh, p, flags);
            if !seen.insert(p.clone()) {
                continue;
            }
            let key = fnv(&p);
            if self.next_ok.get(&key).map(|t| *t > tnow).unwrap_or(false) {
                *self.deferred.entry(p.clone()).or_insert(0) |= flags;
                continue;
            }
            let c0 = thread_cpu();
            if gone {
                self.forget(sh, &p, &mut out);
            } else if flags & 0x7 != 0 && depth_of(&self.home, &p) <= DEPTH {
                // FSEvents coalesced (MustScanSubDirs / dropped): walk this tracked folder again
                self.rewalk(sh, &p, &mut out);
            } else {
                self.reread(sh, &p, &mut out);
            }
            let cost_ms = (thread_cpu() - c0) * 1000.0;
            if cost_ms > 5.0 {
                self.next_ok.insert(key, tnow + cost_ms.min(1800.0));
            } else {
                self.next_ok.remove(&key);
            }
            if self.dlog && cost_ms > 2.0 {
                eprintln!("[disk] {p}: {cost_ms:.1} ms cpu");
            }
        }
        out
    }
}

fn scanner(sh: Arc<Mutex<Shared>>, home: String, skip: Vec<String>, rx: Receiver<Vec<(String, u32)>>, full: bool) {
    plat::background(true);
    let mut table = if full { None } else { OwnFile::open_at(&own_path()) };
    if table.is_none() {
        table = full_scan(&sh, &home, &skip, true, &own_path());
        let g = sh.lock().unwrap();
        let c = cache_of(&g, &[], &home);
        drop(g);
        save(&c);
    }
    let Some(table) = table else { return };
    // incremental: each FSEvents folder = one paced directory read; the change in that folder's own
    // bytes is added to its tracked ancestors. Never-seen subfolders (moved in, unpacked) are walked
    // once. A folder whose read cost N ms waits N s before its next read (≈0.1% of a core at most).
    let mut inc = Inc {
        home: home.clone(),
        skip: skip.clone(),
        table,
        pacer: Pacer::new(0.02),
        buf: vec![0u8; 32 * 1024],
        next_ok: HashMap::new(),
        deferred: HashMap::new(),
        dlog: std::env::var("ROOTOP_DISKLOG").is_ok(),
    };
    let mut last_batch = now();
    let mut last_persist = now();
    let mut last_recheck = 0.0;
    let mut spent: VecDeque<(f64, f64)> = VecDeque::new();
    loop {
        match rx.recv_timeout(std::time::Duration::from_secs(15)) {
            Ok(e) => {
                if std::env::var("ROOTOP_DISKLOG").map(|v| v == "2").unwrap_or(false) {
                    for (p, f) in &e {
                        eprintln!("[fsevent] {p} flags={f:#x}");
                    }
                }
                for (p, f) in e {
                    *inc.deferred.entry(p).or_insert(0) |= f;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => break,
        }
        let tnow = now();
        // Only gather what the screen needs: live while the Disk view is open, otherwise one
        // paced batch every 5 minutes (changed folders are just remembered until then).
        let visible = DISK_VISIBLE.load(std::sync::atomic::Ordering::Relaxed);
        // persist both files together every 5 minutes (consistent if rootop is killed)
        if tnow - last_persist >= 300.0 {
            last_persist = tnow;
            if inc.table.needs_compact() {
                let t = std::mem::replace(
                    &mut inc.table,
                    OwnFile { path: own_path(), fd: -1, map: std::ptr::null(), n: 0, extra: HashMap::new(), pending: HashMap::new() },
                );
                inc.table = t.compact();
            }
            let mut g = sh.lock().unwrap();
            if g.dirty {
                g.dirty = false;
                let fh = g.free_hist.clone();
                let c = cache_of(&g, &fh, &home);
                drop(g);
                save(&c);
                inc.table.flush();
            }
        }
        // Recheck: a full walk once a week, or at most daily while the totals claim more than
        // the disk can hold (they drifted). It replaces the sizes and the folder table outright.
        let due = {
            let cap = volume_bytes(&home); // (asks the disk: not while holding the lock)
            let g = sh.lock().unwrap();
            let over = cap > 0 && g.sizes.get(&home).copied().unwrap_or(0) > cap && tnow - last_recheck > 86400.0;
            g.scanned_at > 0.0 && (tnow - g.scanned_at > RECHECK_EVERY || over)
        };
        if due {
            last_recheck = tnow;
            if inc.dlog {
                eprintln!("[disk] full recheck");
            }
            if let Some(t) = full_scan(&sh, &home, &skip, false, &own_path()) {
                inc.table = t;
            }
            // the walk saw everything that happened before it; events after it are still queued
            inc.deferred.clear();
            inc.next_ok.clear();
            let g = sh.lock().unwrap();
            let fh = g.free_hist.clone();
            let c = cache_of(&g, &fh, &home);
            drop(g);
            save(&c);
            continue;
        }
        if !visible && tnow - last_batch < 300.0 {
            continue;
        }
        // hard budget: scanner CPU ≤ 0.3% of a core over 10 minutes (1% while the Disk view is
        // open). Past it, sizes just update later; the cost never grows with file churn.
        while spent.front().map(|(x, _)| tnow - x > 600.0).unwrap_or(false) {
            spent.pop_front();
        }
        let used: f64 = spent.iter().map(|x| x.1).sum();
        sh.lock().unwrap().scan_cpu_10m = used;
        if used > if visible { 6.0 } else { 1.8 } {
            continue;
        }
        last_batch = tnow;
        let batch_c0 = thread_cpu();
        {
            let mut g = sh.lock().unwrap();
            if g.day != today() {
                g.day = today();
                g.baseline.clear();
            }
        }
        let mut events: Vec<(String, u32)> = vec![];
        let due: Vec<String> = inc.deferred.keys().filter(|p| inc.next_ok.get(&fnv(p)).map(|t| *t <= tnow).unwrap_or(true)).cloned().collect();
        for p in due {
            let f = inc.deferred.remove(&p).unwrap_or(0);
            events.push((p, f));
        }
        if events.is_empty() {
            continue;
        }
        let out = inc.batch(&sh, events, tnow);
        let mut g = sh.lock().unwrap();
        if out.reads > 0 {
            g.reads.push_back((now(), out.reads));
        }
        if out.changed {
            g.dirty = true;
        }
        if out.big {
            g.big_at = now(); // something big appeared or vanished: refresh Recently added
        }
        spent.push_back((tnow, thread_cpu() - batch_c0));
        let t = now();
        if g.hist.back().map(|(x, _)| t - x >= 300.0).unwrap_or(true) {
            let snap = g.snapshot(&home);
            g.hist.push_back((t, snap));
        }
        while g.hist.front().map(|(x, _)| t - x > 3600.0).unwrap_or(false) {
            g.hist.pop_front();
        }
        drop(g);
        if inc.next_ok.len() > 4000 {
            inc.next_ok.retain(|_, x| *x > t);
        }
    }
}

// ------------------------------------------------------------------ view
struct Cat {
    name: &'static str,
    bytes: u64,
    col: Rgb,
}

/// Small drawing kit for the Disk view: text, cells and rounded panels in the garden palette.
struct Ink<'a> {
    buf: &'a mut Buffer,
    pal: &'a crate::ui::color::Palette,
    fade: f32,
}
impl<'a> Ink<'a> {
    fn style(&self, fg: Rgb, bold: bool) -> ratatui::style::Style {
        let mut st = ratatui::style::Style::default().fg(self.pal.solid(crate::ui::color::mix(BG, fg, self.fade))).bg(self.pal.solid(BG));
        if bold {
            st = st.add_modifier(ratatui::style::Modifier::BOLD);
        }
        st
    }
    /// Text at absolute (x, y), clipped to `max_x`; returns the x after it.
    fn text(&mut self, x: u16, y: u16, s: &str, fg: Rgb, max_x: u16) -> u16 {
        self.text_b(x, y, s, fg, max_x, false)
    }
    fn text_b(&mut self, x: u16, y: u16, s: &str, fg: Rgb, max_x: u16, bold: bool) -> u16 {
        let st = self.style(fg, bold);
        let mut cx = x;
        for ch in s.chars() {
            if cx >= max_x {
                break;
            }
            if let Some(c) = self.buf.cell_mut((cx, y)) {
                let mut tmp = [0u8; 4];
                c.set_symbol(ch.encode_utf8(&mut tmp));
                c.set_style(st);
            }
            cx += 1;
        }
        cx
    }
    fn right(&mut self, xr: u16, y: u16, s: &str, fg: Rgb) {
        let n = s.chars().count() as u16;
        self.text(xr.saturating_sub(n), y, s, fg, xr);
    }
    fn cell(&mut self, x: u16, y: u16, sym: &str, fg: Rgb) {
        let st = self.style(fg, false);
        if let Some(c) = self.buf.cell_mut((x, y)) {
            c.set_symbol(sym);
            c.set_style(st);
        }
    }
    /// Rounded panel with a title in the top border; returns the inner rect.
    fn panel(&mut self, r: Rect, title: &str, note: &str) -> Rect {
        if r.width < 4 || r.height < 2 {
            return Rect::default();
        }
        let edge = hex(0x3a4433);
        let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.width - 1, r.y + r.height - 1);
        for x in x0 + 1..x1 {
            self.cell(x, y0, "─", edge);
            self.cell(x, y1, "─", edge);
        }
        for y in y0 + 1..y1 {
            self.cell(x0, y, "│", edge);
            self.cell(x1, y, "│", edge);
        }
        self.cell(x0, y0, "╭", edge);
        self.cell(x1, y0, "╮", edge);
        self.cell(x0, y1, "╰", edge);
        self.cell(x1, y1, "╯", edge);
        if !title.is_empty() {
            let x = self.text(x0 + 2, y0, " ", BODY, x1);
            let x = self.text_b(x, y0, title, BODY, x1, true);
            let x = if note.is_empty() { x } else { self.text(x, y0, &format!(" · {note}"), FAINT, x1) };
            self.text(x, y0, " ", BODY, x1);
        }
        Rect { x: x0 + 2, y: y0 + 1, width: r.width.saturating_sub(4), height: r.height.saturating_sub(2) }
    }
}

/// "~/Library/Application Support/Some/Thing" → "~/Library/…/Some/Thing" within n chars.
fn trunc_mid(s: &str, n: usize) -> String {
    let len = s.chars().count();
    if len <= n || n < 8 {
        return fmt::trunc(s, n);
    }
    let parts: Vec<&str> = s.split('/').collect();
    // keep the head component and as many tail components as fit
    if parts.len() >= 3 {
        let head = parts[0];
        let mut tail = String::new();
        for p in parts[1..].iter().rev() {
            let cand = if tail.is_empty() { p.to_string() } else { format!("{p}/{tail}") };
            if head.chars().count() + 3 + cand.chars().count() > n {
                break;
            }
            tail = cand;
        }
        if !tail.is_empty() {
            return format!("{head}/…/{tail}");
        }
    }
    let keep = n - 1;
    let a = keep / 2;
    let b = keep - a;
    let chars: Vec<char> = s.chars().collect();
    format!("{}…{}", chars[..a].iter().collect::<String>(), chars[len - b..].iter().collect::<String>())
}

/// Disk usage split, in fill order [system, apps, other, VMs, projects, caches] (bytes).
/// From the shared state only: no disk access.
fn categories_of(g: &Shared, home: &str, roots: &[String], fs: sys::Fs) -> [u64; 6] {
    let size = |p: &str| g.sizes.get(p).copied().unwrap_or(0);
    let hp = |s: &str| format!("{home}/{s}");
    let projects: u64 = roots.iter().map(|r| size(r)).sum();
    let caches = size(&hp("Library/Caches")) + size(&hp(".cache")) + size(&hp("Library/Developer/Xcode/DerivedData"));
    let vms = size(&hp("Parallels"))
        + size(&hp("VirtualBox VMs"))
        + size(&hp(".docker"))
        + size(&hp(".colima"))
        + size(&hp(".orbstack"))
        + size(&hp(".local/share/containers"));
    let home_total = size(home);
    let used = fs.total.saturating_sub(fs.free);
    let other = home_total.saturating_sub(projects + caches + vms);
    let system = used.saturating_sub(home_total + g.apps);
    [system, g.apps, other, vms, projects, caches]
}

impl Disk {
    /// The usage split, in fill order [system, apps, other, VMs, projects, caches] (bytes), and the
    /// recent big files: no disk access, so cheap enough for every data tick. While the scanner
    /// holds the lock, the last answer again (only the very first is waited for).
    pub fn glance(&mut self, fs: sys::Fs) -> Glance {
        let g = if self.glanced.is_none() { self.sh.lock().ok() } else { self.sh.try_lock().ok() };
        if let Some(g) = g {
            let recent = g.recent.iter().map(|r| (r.path.clone(), r.size, r.mtime)).collect();
            self.glanced = Some((categories_of(&g, &self.home, &self.roots, fs), recent));
        }
        self.glanced.clone().unwrap_or_default()
    }
}

/// The Disk view: tree anchor + capacity panel on top, three list panels below.
/// The tree panel's scene, drawn into its interior `ti` (and kept for the kitty image).
fn tree_scene(buf: &mut Buffer, ti: Rect, app: &mut App) {
    let graphics = app.graphics();
    // HD: the Sky Garden's Guardian at 4×8 px a cell, as the garden strip draws it
    let hd = app.hd();
    let (pxc, pyr) = if hd {
        (4, 8)
    } else if graphics {
        (2, 4)
    } else {
        (1, 2)
    };
    let hour = fmt::local_hour(app.m.snap.when.max(1.0));
    let cw = (ti.width as i32 + 2) * pxc; // the scene fills the panel interior incl. side padding
    let ch = ti.height as i32 * pyr;
    app.disk.tower.pxc = pxc;
    app.disk.tower.pyr = pyr;
    if hd {
        app.disk.tower.density = 2;
    } else if app.disk.tower.density == 2 {
        app.disk.tower.density = app.caps.density();
    }
    app.disk.tower.resize(cw, ch);
    // (the panel wears what the garden wears, and turns with it: no garden is drawn meanwhile. The
    // past keeps its own)
    if app.garden.extras.year.dress().is_none() || app.garden.extras.year.turning() && !app.rw.on {
        app.garden.extras.year.turn();
    }
    let mut cv = std::mem::replace(&mut app.disk.tower, crate::ui::canvas::Canvas::new(1, 1));
    cv.overlays.clear();
    if hd {
        let si = crate::ui::garden::SceneIn {
            t: app.t,
            hour,
            heat: app.heat,
            change_t: app.change_t,
            mem: app.mem_s,
            disk: app.disk_s,
            disk_low: app.disk_low_s,
            cpu: app.cpu_s,
            beds: &[],
            weeds: [0.0; 3],
            right_x: cw / 4,
            compact: false,
            fade: 1.0,
            season: app.garden.extras.year.season(app.season),
        };
        app.disk.hd.calm = app.calm;
        app.disk.hd.draw_tree_panel(&mut cv, &si, &mut app.garden);
    } else {
        app.garden.draw_tower_scene(&mut cv, app.t, hour, app.disk_s, app.disk_low_s, app.heat, app.mem_s);
    }
    let r = Rect { x: ti.x - 1, y: ti.y, width: ti.width + 2, height: ti.height };
    if graphics {
        cv.blit_text(buf, r, &app.pal);
    } else {
        cv.blit(buf, r, 0, &app.pal);
    }
    app.disk.tower = cv;
    app.disk.tower_rect = Some(r);
}

/// Does the Disk view's tree panel move between data ticks (flames, smoke and embers while
/// it is on fire, and as that fades)? Then the frame loop redraws just the panel at the
/// ambient rate (`panel_frame`); a still panel stays on data ticks and costs nothing.
pub fn panel_moves(app: &App) -> bool {
    // (HD's world always moves: water, sap, clouds)
    app.view == 4 && app.disk.panel.is_some() && (app.heat > 2.0 || app.hd())
}

/// Keep the screen of a full draw of this view (call after `views::draw` on view 5).
pub fn keep_screen(buf: &Buffer, app: &mut App) {
    app.disk.screen.clone_from(buf);
}

/// A frame between data ticks: the last full screen, with only the tree panel redrawn.
pub fn panel_frame(buf: &mut Buffer, app: &mut App) {
    if buf.area == app.disk.screen.area {
        buf.content.clone_from_slice(&app.disk.screen.content);
    }
    if let Some(ti) = app.disk.panel.filter(|ti| buf.area.contains(ti.as_position())) {
        tree_scene(buf, ti, app);
    }
}

pub fn draw_view(buf: &mut Buffer, area: Rect, app: &mut App, fade: f32) {
    let t = now();
    let fs = app.fs;
    let home = app.disk.home.clone();
    let graphics = app.graphics();
    // ---- data (no disk access: everything comes from the shared state)
    let (cats, cands, recent, recl, status, reads_min, scanning) = {
        let g = app.disk.sh.lock().unwrap();
        let size = |p: &str| g.sizes.get(p).copied().unwrap_or(0);
        let hp = |s: &str| format!("{home}/{s}");
        let [system, apps, other, vms, projects, caches] = categories_of(&g, &home, &app.disk.roots, fs);
        let cats = vec![
            Cat { name: "projects", bytes: projects, col: VIOLET },
            Cat { name: "apps", bytes: apps, col: TEAL2 },
            Cat { name: "caches", bytes: caches, col: ORG },
            Cat { name: "VMs", bytes: vms, col: BLUSH },
            Cat { name: "other", bytes: other, col: hex(0x8a8a80) },
            Cat { name: "system", bytes: system, col: FAINT },
        ];
        // biggest folders: depth-1 folders, with ~/Library and project roots opened one level
        let expand_set: Vec<String> = app.disk.roots.iter().cloned().chain([hp("Library"), hp("Library/Application Support")]).collect();
        // (path, bytes, growth since today's baseline, (growth, seconds) if it grew > 2 GB in the last 30 min)
        let mut cands: Vec<Candidate> = vec![];
        for (k, v) in g.sizes.iter() {
            let d = depth_of(&home, k);
            let parent = k.rsplit_once('/').map(|(p, _)| p.to_string()).unwrap_or_default();
            let ok = (d == 1 && !expand_set.contains(k)) || (d >= 2 && expand_set.contains(&parent) && !expand_set.contains(k));
            if ok && !app.disk.skip.contains(k) {
                let base = g.baseline.get(&fnv(k)).copied().unwrap_or(*v);
                let past = g.hist.iter().find(|(x, _)| t - x <= 1800.0).and_then(|(x, m)| m.get(&fnv(k)).map(|s| (*v as i64 - *s as i64, t - x)));
                cands.push((k.clone(), *v, *v as i64 - base as i64, past.filter(|(d, _)| *d > 2_000_000_000)));
            }
        }
        cands.sort_by_key(|c| std::cmp::Reverse(c.1));
        cands.truncate(80); // enough to fill a tall portrait list
        let recent: Vec<Recent> = g.recent.iter().take(8).cloned().collect();
        let venvs: u64 = g.sizes.iter().filter(|(k, _)| k.ends_with("/.venv") || k.ends_with("/venv")).map(|(_, v)| *v).sum();
        let recl: Vec<(&'static str, u64)> = vec![
            ("~/Library/Caches", size(&hp("Library/Caches"))),
            ("pip · uv · Hugging Face", size(&hp(".cache/pip")) + size(&hp(".cache/uv")) + size(&hp(".cache/huggingface")) + size(&hp("Library/Caches/pip"))),
            ("Xcode DerivedData", size(&hp("Library/Developer/Xcode/DerivedData"))),
            ("project virtualenvs", venvs),
        ]
        .into_iter()
        .filter(|(_, v)| *v >= 50_000_000)
        .collect();
        let reads_min: u64 = g.reads.iter().filter(|x| t - x.0 < 60.0).map(|x| x.1).sum();
        let status = if g.scanning {
            format!("first scan · {} folders so far · sizes fill in as they arrive", g.scanned_dirs)
        } else {
            let ago = if g.scanned_at > 0.0 { format!("full scan {} ago", fmt::dur(t - g.scanned_at)) } else { "no scan yet".into() };
            format!("{ago} · {}", plat::watch_status(&g))
        };
        (cats, cands, recent, recl, status, reads_min, g.scanning)
    };
    {
        let mut g = app.disk.sh.lock().unwrap();
        while g.reads.front().map(|x| t - x.0 > 60.0).unwrap_or(false) {
            g.reads.pop_front();
        }
    }
    let free_frac = fs.free as f32 / fs.total.max(1) as f32;
    let drop30 = app.disk.free_hist.iter().find(|(x, _)| t - x <= 1800.0).map(|(_, f)| *f as i64 - fs.free as i64).unwrap_or(0);
    let alarm = drop30 > 10_000_000_000 || free_frac < 0.10;

    // ---- layout: landscape = tree + capacity on top, lists below side by side;
    //      portrait = capacity, then tree beside the biggest folders, then the two short lists
    let portrait = app.portrait();
    let (pxc, pyr) = if graphics { (2, 4) } else { (1, 2) };
    // rows a tree panel `w` cells wide needs to show the whole tree at that width (the tree
    // and its soil are about 80 × 58 scene px), borders included
    let tree_rows = |w: u16| ((w as i32 + 2) * pxc * 58 / 80 / pyr) as u16 + 2;
    let (tower_box, cap_box, big_box, rec_box, recl_box);
    if portrait {
        // tall panel: the capacity on top; then the tree (half the width, as tall as the whole
        // tree needs plus a little sky: at most 1.3× its width and 40% of the view) beside the
        // two short lists; then the biggest folders, full width, taking every row left over
        let cap_h: u16 = 10.min(area.height / 3).max(7);
        cap_box = Rect { height: cap_h, ..area };
        let rest = area.height.saturating_sub(cap_h);
        let tw: u16 = (area.width / 2).clamp(16, 56);
        let my = area.y + cap_h;
        let rec_need = recent.len().clamp(1, 8) as u16 + 2;
        let recl_need = recl.len().max(1) as u16 + 2;
        let tall_cap = ((tw as i32 + 2) * pxc * 13 / 10 / pyr) as u16 + 2;
        let th = (tree_rows(tw) + 2).min(tall_cap).min(area.height * 2 / 5).min(rest.saturating_sub(8)).max(8);
        if rest >= th + 8 {
            let (rx, rw) = (area.x + tw + 1, area.width.saturating_sub(tw + 1));
            let rec_h = rec_need.min(th.saturating_sub(3));
            tower_box = Rect { x: area.x, y: my, width: tw, height: th };
            rec_box = Rect { x: rx, y: my, width: rw, height: rec_h };
            recl_box = Rect { x: rx, y: my + rec_h, width: rw, height: th - rec_h };
            big_box = Rect { x: area.x, y: my + th, width: area.width, height: rest - th };
        } else {
            // short for a portrait panel: the lists go full width under the tree and folders
            let rec_h = rec_need.min(rest / 4).max(3);
            let recl_h = recl_need.min(rest / 4).max(3);
            let mid_h = rest.saturating_sub(rec_h + recl_h).max(8);
            tower_box = Rect { x: area.x, y: my, width: tw, height: mid_h };
            big_box = Rect { x: area.x + tw + 1, y: my, width: area.width.saturating_sub(tw + 1), height: mid_h };
            rec_box = Rect { x: area.x, y: my + mid_h, width: area.width, height: rec_h };
            recl_box = Rect { x: area.x, y: my + mid_h + rec_h, width: area.width, height: recl_h };
        }
    } else {
        // the tree takes about a third of the width (up to 84 cells) and the height the whole
        // tree needs there; the capacity panel beside it gets the same height (its legend
        // spreads out) and the lists below always keep 8 rows
        let tower_w: u16 = ((area.width as f32 * 0.34) as u16).clamp(22, 84).min(area.width / 2);
        let band_h: u16 = tree_rows(tower_w).max(11).min(area.height.saturating_sub(8)).max(8);
        let top = Rect { y: area.y, height: band_h, ..area };
        tower_box = Rect { width: tower_w, ..top };
        cap_box = Rect { x: area.x + tower_w + 1, width: area.width.saturating_sub(tower_w + 1), ..top };
        let low = Rect { y: area.y + band_h, height: area.height.saturating_sub(band_h), ..area };
        let left_w = (low.width as f32 * 0.56) as u16;
        big_box = Rect { width: left_w, ..low };
        let right = Rect { x: low.x + left_w + 1, width: low.width.saturating_sub(left_w + 1), ..low };
        let rec_h = ((recent.len().max(1) as u16) + 2).min(right.height.saturating_sub(4)).max(3);
        rec_box = Rect { height: rec_h, ..right };
        recl_box = Rect { y: right.y + rec_h, height: right.height.saturating_sub(rec_h), ..right };
    }

    // ---- tree panel (its scene borrows the app mutably, so its frame's ink is a short one)
    let ti = Ink { buf: &mut *buf, pal: &app.pal, fade }.panel(tower_box, "tree", &format!("{:.0}% free", free_frac * 100.0));
    tree_scene(buf, ti, app);
    app.disk.panel = Some(ti);
    let mut ink = Ink { buf, pal: &app.pal, fade };
    // ---- capacity panel
    let (name, kind) = if cfg!(target_os = "macos") { ("Macintosh HD", "APFS data volume") } else { ("disk", "home volume") };
    let ci = ink.panel(cap_box, name, kind);
    if ci.width > 10 && ci.height >= 5 {
        let xr = ci.x + ci.width;
        let free_s = format!("{} free", fmt::bytes(fs.free as f64));
        let of_s = format!(" of {}", fmt::bytes(fs.total as f64));
        let used = fs.total.saturating_sub(fs.free);
        let x = ink.text_b(ci.x, ci.y, &free_s, if alarm { ORG } else { TIP }, xr, true);
        ink.text(x, ci.y, &of_s, DIM, xr);
        ink.right(xr, ci.y, &format!("{:.0}% used", used as f64 / fs.total.max(1) as f64 * 100.0), DIM);
        // capacity bar: one consistent segmented bar, 1/8-cell precise at each segment end
        let by = ci.y + 2;
        let bw = ci.width as f64;
        let total = fs.total.max(1) as f64;
        let mut acc = 0f64;
        let mut x = 0u16;
        for c in &cats {
            // every category that holds anything shows at least one cell (it has a legend entry)
            let mut end = ((acc + c.bytes as f64) / total * bw).round() as u16;
            if c.bytes > 0 {
                end = end.max(x + 1);
            }
            while x < end.min(ci.width) {
                ink.cell(ci.x + x, by, "█", c.col);
                x += 1;
            }
            acc += c.bytes as f64;
        }
        while x < ci.width {
            ink.cell(ci.x + x, by, "█", FREE_BAR);
            x += 1;
        }
        // legend: one entry per segment the bar can show (the categories that hold anything,
        // then the free space), each in its segment's colour. As few columns as the rows
        // allow (one per row reads best), as many as the width allows; never clipped: if even
        // that doesn't fit, the sizes go, then the 24 h line and the status line give way.
        let mut ent: Vec<(&str, u64, Rgb)> = cats.iter().filter(|c| c.bytes > 0).map(|c| (c.name, c.bytes, c.col)).collect();
        ent.push(("free", fs.free, FREE_BAR));
        let n = ent.len() as u16;
        let ly0 = by + 2;
        let room = (ci.y + ci.height).saturating_sub(ly0); // rows from the legend to the bottom
        let fit_cols = |colw: u16| (ci.width / colw).clamp(1, n);
        let (mut cols, mut sizes) = (fit_cols(20), true);
        if n.div_ceil(cols) > room {
            (cols, sizes) = (fit_cols(12), false);
        }
        // fewer columns while the rows (plus a gap, the 24 h line and the status) still fit
        while cols > 1 && n.div_ceil(cols - 1) + 3 <= room {
            cols -= 1;
        }
        let rows = n.div_ceil(cols);
        let colw = ci.width / cols;
        for (k, (name, bytes, col)) in ent.iter().enumerate() {
            let (cx, cy) = (k as u16 / rows, k as u16 % rows);
            let (lx, ly) = (ci.x + cx * colw, ly0 + cy);
            if ly >= ci.y + ci.height {
                continue;
            }
            let end = (lx + colw - 1).min(xr);
            ink.cell(lx, ly, "■", *col);
            ink.text(lx + 2, ly, name, SEC, end);
            if sizes {
                ink.right(end, ly, &fmt::bytes(*bytes as f64), TX);
            }
        }
        // free space over the last 24 h
        let sy = ly0 + rows + 1;
        if sy + 1 < ci.y + ci.height {
            let x = ink.text(ci.x, sy, "free · 24h  ", DIM, xr);
            let hist: Vec<f32> = app.disk.free_hist.iter().map(|(_, f)| *f as f32).chain(std::iter::once(fs.free as f32)).collect();
            let room = (xr.saturating_sub(x + 14)) as usize;
            let n = hist.len().min(room).min(48);
            let tail = &hist[hist.len() - n..];
            let lo = tail.iter().cloned().fold(f32::MAX, f32::min);
            let hi = tail.iter().cloned().fold(0.0, f32::max);
            const SP: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
            for (i, v) in tail.iter().enumerate() {
                let k = if hi > lo { ((v - lo) / (hi - lo) * 7.0).round() as usize } else { 3 };
                ink.cell(x + i as u16, sy, SP[k], if alarm && i + 3 >= n { ORG } else { TEAL2 });
            }
            let d24 = app.disk.free_hist.front().map(|(_, f)| fs.free as i64 - *f as i64).unwrap_or(0);
            let ds = format!("{}{}", if d24 < 0 { "−" } else { "+" }, fmt::bytes(d24.unsigned_abs() as f64));
            ink.text(x + n as u16 + 2, sy, &ds, if alarm { ORG } else { DIM }, xr);
        }
        // status line at the bottom of the panel
        let st_y = ci.y + ci.height - 1;
        if st_y > sy.max(ly0 + rows - 1) {
            let rm = format!("{reads_min} dir reads/min");
            ink.text(ci.x, st_y, &fmt::trunc(&status, (ci.width as usize).saturating_sub(rm.len() + 2)), FAINT, xr);
            ink.right(xr, st_y, &rm, FAINT);
        }
    }
    // ---- biggest folders
    let bi = ink.panel(big_box, "Biggest folders", "space on disk");
    if bi.width > 20 {
        let xr = bi.x + bi.width;
        let compact = bi.width < 60;
        let bar_w: u16 = if compact { 6 } else { 10 };
        let col_today: u16 = if compact { 6 } else { 14 };
        let col_size: u16 = 7;
        let name_w = bi.width.saturating_sub(bar_w + col_today + col_size + 3) as usize;
        let maxv = cands.first().map(|c| c.1).unwrap_or(1).max(1);
        if cands.is_empty() {
            ink.text(bi.x, bi.y, if scanning { "scanning… sizes fill in as they arrive" } else { "no sizes yet" }, FAINT, xr);
        }
        for (i, (p, v, grow, fast)) in cands.iter().take(bi.height as usize).enumerate() {
            let y = bi.y + i as u16;
            let disp = p.replacen(&home, "~", 1);
            let is_proj = app.disk.roots.iter().any(|r| p.starts_with(&format!("{r}/")));
            let col = if is_proj {
                PRO
            } else if p.contains("Cache") || p.contains(".cache") {
                ORG
            } else {
                TX
            };
            ink.text(bi.x, y, &trunc_mid(&disp, name_w), col, bi.x + name_w as u16);
            let sx = bi.x + name_w as u16 + 1;
            ink.right(sx + col_size, y, &fmt::bytes(*v as f64), TX);
            let bx = sx + col_size + 1;
            let f = *v as f64 / maxv as f64 * bar_w as f64;
            for k in 0..bar_w {
                let fr = (f - k as f64).clamp(0.0, 1.0);
                let bar_col = if is_proj {
                    VIOLET
                } else if col == ORG {
                    ORG
                } else {
                    hex(0x8a8a80)
                };
                if fr >= 1.0 {
                    ink.cell(bx + k, y, "█", bar_col);
                } else if fr > 0.0 {
                    const E: [&str; 9] = [" ", "▏", "▎", "▍", "▌", "▋", "▊", "▉", "█"];
                    ink.cell(bx + k, y, E[(fr * 8.0).round().clamp(1.0, 8.0) as usize], bar_col);
                } else {
                    ink.cell(bx + k, y, "·", hex(0x3a4433));
                }
            }
            let today = if compact { "" } else { " today" };
            if let Some((d, secs)) = fast {
                let s = if compact { format!("+{}", fmt::bytes(*d as f64)) } else { format!("+{} in {}", fmt::bytes(*d as f64), fmt::dur(*secs)) };
                ink.right(xr, y, &s, ORG);
            } else if *grow > 100_000_000 {
                ink.right(xr, y, &format!("+{}{today}", fmt::bytes(*grow as f64)), TIP);
            } else if *grow < -100_000_000 {
                ink.right(xr, y, &format!("−{}{today}", fmt::bytes(grow.unsigned_abs() as f64)), DIM);
            }
        }
    }
    // ---- recently added
    let ri = ink.panel(rec_box, "Recently added", "over 500 MB · 7 days");
    if ri.width > 16 {
        let xr = ri.x + ri.width;
        if recent.is_empty() {
            ink.text(ri.x, ri.y, "nothing new over 500 MB", FAINT, xr);
        }
        for (i, r) in recent.iter().take(ri.height as usize).enumerate() {
            let y = ri.y + i as u16;
            let born = app.disk.new_rows.get(&r.path).copied().unwrap_or(0.0);
            let k = if born > 0.0 { ((t - born) / 0.7).clamp(0.0, 1.0) as f32 } else { 1.0 };
            let age = t - r.mtime;
            let ages = if age < 3600.0 {
                "now".to_string()
            } else if age < 86400.0 {
                "today".into()
            } else {
                format!("{}d", (age / 86400.0) as u64)
            };
            ink.right(ri.x + 6, y, &fmt::bytes(r.size as f64), mix(PRO, ORG, k));
            let disp = r.path.replacen(&home, "~", 1);
            let nw = ri.width.saturating_sub(14) as usize;
            ink.text(ri.x + 8, y, &trunc_mid(&disp, nw), mix(PRO, TX, k), xr.saturating_sub(6));
            ink.right(xr, y, &ages, FAINT);
        }
    }
    // ---- reclaimable
    let ci2 = ink.panel(recl_box, "Reclaimable", "rootop never deletes");
    if ci2.width > 16 {
        let xr = ci2.x + ci2.width;
        if recl.is_empty() {
            ink.text(ci2.x, ci2.y, "nothing sizeable", FAINT, xr);
        }
        for (i, (name, v)) in recl.iter().take(ci2.height as usize).enumerate() {
            let y = ci2.y + i as u16;
            ink.text(ci2.x, y, name, TX, xr.saturating_sub(14));
            ink.right(xr.saturating_sub(6), y, &fmt::bytes(*v as f64), ORG);
            ink.right(xr, y, "safe", FAINT);
        }
    }
}

#[cfg(test)]
mod tests {
    /// A data tick goes on while the scanner holds the lock, with what it last saw.
    #[test]
    fn a_held_lock_holds_no_tick_up() {
        let mut d = super::Disk::demo();
        let fs = crate::sys::Fs { total: 500_000_000_000, free: 200_000_000_000 };
        let seen = d.glance(fs);
        assert!(seen.0.iter().sum::<u64>() > 0);
        let sh = d.sh.clone();
        let _held = sh.lock().unwrap();
        d.poll(fs); // (a lock waited for here would never come)
        assert_eq!(d.glance(fs), seen);
    }

    /// `PANEL_OUT=dir cargo test --release panel_states -- --ignored`: the Disk view's tree
    /// panel in each state (calm day and night, busy, sweaty, on fire, memory desert) at the
    /// panel sizes of 80×24, 120×40, 80×60 and 250×55, in half blocks and kitty pixels.
    #[test]
    #[ignore]
    fn panel_states() {
        use crate::ui::canvas::Canvas;
        use crate::ui::garden::Garden;
        use crate::ui::tree::TreeData;
        let out = std::env::var("PANEL_OUT").unwrap_or("/tmp/panel".into());
        std::fs::create_dir_all(&out).unwrap();
        // (name, hour, heat, mem)
        let states = [
            ("calm-day", 13.0, 0.0, 0.0),
            ("calm-night", 23.0, 0.0, 0.0),
            ("busy", 14.0, 1.0, 0.0),
            ("sweaty", 15.0, 2.0, 1.0),
            ("onfire", 14.0, 3.0, 1.0),
            ("desert", 12.0, 1.0, 2.0),
        ];
        // panel interiors (cells) at each window size: landscape, and the capped portrait panel
        let panels = [("80x24", 29, 10), ("120x40", 42, 16), ("80x60", 42, 17), ("250x55", 86, 25)];
        for (gfx, (pxc, pyr)) in [("halfblock", (1, 2)), ("kitty", (2, 4))] {
            for (pn, cw, ch) in panels {
                for (sn, hour, heat, mem) in states {
                    let (w, h) = (cw * pxc, ch * pyr);
                    let mut cv = Canvas::new(w, h);
                    let mut g = Garden::new();
                    g.tree_data = TreeData::mock(0.24, mem);
                    g.draw_tower_scene(&mut cv, 7.3, hour, 0.24, 0.0, heat, mem);
                    let sx = if pxc == 1 { 8 } else { 4 };
                    let (iw, ih) = (w as usize * sx, h as usize * sx);
                    let mut img = vec![0u8; iw * ih * 3];
                    for y in 0..ih {
                        for x in 0..iw {
                            let c = cv.get((x / sx) as i32, (y / sx) as i32);
                            let i = (y * iw + x) * 3;
                            for k in 0..3 {
                                img[i + k] = c[k].clamp(0.0, 255.0) as u8;
                            }
                        }
                    }
                    crate::render::write_png(&format!("{out}/{gfx}_{pn}_{sn}.png"), iw, ih, &img).unwrap();
                    if gfx == "kitty" && pn == "120x40" && sn == "onfire" {
                        // 32 frames 1/16 s apart, as the frame loop draws them (motion check)
                        for k in 0..32 {
                            g.draw_tower_scene(&mut cv, 7.3 + k as f64 / 16.0, hour, 0.24, 0.0, heat, mem);
                            let raw: Vec<u8> =
                                (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| cv.get(x, y).map(|c| c.clamp(0.0, 255.0) as u8)).collect();
                            crate::render::write_png(&format!("{out}/frame_{k:02}.png"), w as usize, h as usize, &raw).unwrap();
                        }
                    }
                    if gfx == "kitty" && pn == "250x55" {
                        // the cost of a redraw once the static layers are cached
                        let t0 = std::time::Instant::now();
                        for k in 0..200 {
                            g.draw_tower_scene(&mut cv, 7.3 + k as f64 / 16.0, hour, 0.24, 0.0, heat, mem);
                        }
                        eprintln!("{sn}: {:.0} µs a redraw at {w}×{h} px", t0.elapsed().as_secs_f64() / 200.0 * 1e6);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod rescan_tests {
    use super::*;

    /// A folder walked again after FSEvents coalesced its events is counted once: its new size
    /// replaces the old one and its ancestors move by the difference (it was 2·new − old).
    #[test]
    fn a_rewalked_folder_is_counted_once() {
        let home = "/h";
        let mut g = Shared::default();
        for (k, v) in [("/h", 100u64), ("/h/code", 60), ("/h/code/app", 40), ("/h/code/app/node_modules", 10)] {
            g.sizes.insert(k.into(), v);
        }
        // the walk: app is now 50 (node_modules 20)
        let p = "/h/code/app";
        let old = g.sizes[p];
        let part: HashMap<String, u64> = [(p.to_string(), 50), ("/h/code/app/node_modules".to_string(), 20)].into();
        let at = rescan_delta_at(home, p, part.contains_key(p));
        for (k, v) in part {
            g.set_size(k, v);
        }
        g.add_up(home, &at, 50 - old as i64);
        assert_eq!([g.sizes["/h"], g.sizes["/h/code"], g.sizes[p], g.sizes["/h/code/app/node_modules"]], [110, 70, 50, 20]);
        // a folder the walk could not open keeps the change on itself
        assert_eq!(rescan_delta_at(home, p, false), p);
        assert_eq!(rescan_delta_at(home, "/h/x", true), "/h");
    }

    /// A change deep down reaches every tracked ancestor and never takes a size below zero.
    #[test]
    fn changes_add_up_to_home_and_stay_positive() {
        let mut g = Shared::default();
        for (k, v) in [("/h", 100u64), ("/h/a", 30), ("/h/a/b/c", 5)] {
            g.sizes.insert(k.into(), v);
        }
        g.add_up("/h", "/h/a/b/c/d", 7);
        assert_eq!([g.sizes["/h"], g.sizes["/h/a"], g.sizes["/h/a/b/c"]], [107, 37, 12]);
        g.add_up("/h", "/h/a", -1000);
        assert_eq!([g.sizes["/h"], g.sizes["/h/a"]], [0, 0]);
    }
}

#[cfg(test)]
mod drift_tests {
    use super::*;
    use std::io::Write;

    /// A scratch home folder with a lab of files, a folder table of its own and a full scan.
    struct Lab {
        home: String,
        sh: Arc<Mutex<Shared>>,
        inc: Inc,
        t: f64,
    }

    fn file(p: &str, kib: usize) {
        std::fs::create_dir_all(std::path::Path::new(p).parent().unwrap()).unwrap();
        let mut f = std::fs::File::create(p).unwrap();
        f.write_all(&vec![7u8; kib * 1024]).unwrap();
        f.sync_all().unwrap();
    }

    impl Lab {
        fn new(name: &str) -> Lab {
            let root = std::env::temp_dir().join(format!("rootop-drift-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let home = root.join("home").to_string_lossy().to_string();
            for (p, k) in [
                ("p/proj/src/main.rs", 16),
                ("p/proj/.claude/worktrees/wt1/src/lib.rs", 12),
                ("p/proj/.claude/worktrees/wt1/target/debug/deps/a.rlib", 96),
                ("p/proj/.claude/worktrees/wt1/target/debug/deps/b.rlib", 64),
                ("p/proj/.claude/worktrees/wt1/target/debug/incremental/s-1/q.bin", 40),
                ("p/proj/.claude/worktrees/wt2/target/debug/c.rlib", 48),
                ("a/b/notes.txt", 24),
                ("a/b/c/d/deep.bin", 32),
                ("a/top.txt", 8),
            ] {
                file(&format!("{home}/{p}"), k);
            }
            let sh = Arc::new(Mutex::new(Shared::default()));
            let table = full_scan(&sh, &home, &[], true, &root.join("dirs.bin")).unwrap();
            let inc = Inc {
                home: home.clone(),
                skip: vec![],
                table,
                pacer: Pacer::new(1.0),
                buf: vec![0u8; 32 * 1024],
                next_ok: HashMap::new(),
                deferred: HashMap::new(),
                dlog: false,
            };
            Lab { home, sh, inc, t: 1e9 }
        }
        fn at(&self, rel: &str) -> String {
            if rel.is_empty() { self.home.clone() } else { format!("{}/{rel}", self.home) }
        }
        /// Feed one batch of FSEvents folders (paths relative to home).
        fn events(&mut self, ev: &[(&str, u32)]) {
            self.t += 10_000.0;
            let ev = ev.iter().map(|(p, f)| (self.at(p), *f)).collect();
            self.inc.batch(&self.sh, ev, self.t);
        }
        fn rm(&self, rel: &str) {
            std::fs::remove_dir_all(self.at(rel)).unwrap();
        }
        /// The sizes after the events must be what a fresh full walk finds now.
        fn check(&self, what: &str) {
            let truth = Arc::new(Mutex::new(Shared::default()));
            let tp = std::path::Path::new(&self.home).with_file_name(format!("truth-{}.bin", self.t));
            full_scan(&truth, &self.home, &[], true, &tp).unwrap();
            let got = &self.sh.lock().unwrap().sizes;
            let want = &truth.lock().unwrap().sizes;
            let mut keys: Vec<&String> = got.keys().chain(want.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                assert_eq!(got.get(k), want.get(k), "{what}: {k}");
            }
        }
    }
    impl Drop for Lab {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(std::path::Path::new(&self.home).parent().unwrap());
        }
    }

    /// A deleted worktree comes off the totals whole, however FSEvents reports it: one event per
    /// removed folder, only the deepest ones, or one coalesced event further up.
    #[test]
    fn a_deleted_worktree_leaves_no_size_behind() {
        let wt = "p/proj/.claude/worktrees/wt1";
        let every = [
            "p/proj/.claude/worktrees/wt1/target/debug/deps",
            "p/proj/.claude/worktrees/wt1/target/debug/incremental/s-1",
            "p/proj/.claude/worktrees/wt1/target/debug/incremental",
            "p/proj/.claude/worktrees/wt1/target/debug",
            "p/proj/.claude/worktrees/wt1/target",
            "p/proj/.claude/worktrees/wt1/src",
            "p/proj/.claude/worktrees/wt1",
            "p/proj/.claude/worktrees",
        ];
        let cases: Vec<(&str, Vec<(&str, u32)>)> = vec![
            ("every folder", every.iter().map(|p| (*p, 0)).collect()),
            ("every folder, top first", every.iter().rev().map(|p| (*p, 0)).collect()),
            ("the removed folder alone", vec![(wt, 0)]),
            ("one deep folder alone", vec![(every[0], 0)]),
            ("coalesced on the parent", vec![("p/proj/.claude/worktrees", 0x1)]),
            ("dropped events", vec![("p/proj/.claude", 0x2)]),
        ];
        for (what, ev) in cases {
            let mut lab = Lab::new("wt");
            lab.rm(wt);
            lab.events(&ev);
            lab.check(what);
        }
    }

    /// A tracked folder removed and made again (a rebuilt `target/`) is counted once.
    #[test]
    fn a_removed_and_rebuilt_folder_is_counted_once() {
        for order in [["a/b/c", "a/b", "a"], ["a", "a/b", "a/b/c"]] {
            let mut lab = Lab::new("rebuild");
            lab.rm("a");
            lab.events(&order.map(|p| (p, 0)));
            lab.check("removed");
            file(&lab.at("a/b/c/d/new.bin"), 20);
            file(&lab.at("a/b/fresh.txt"), 12);
            lab.events(&["a/b/c/d", "a/b/c", "a/b", "a"].map(|p| (p, 0)));
            lab.check("rebuilt");
            lab.events(&order.map(|p| (p, 0)));
            lab.check("rebuilt, events again");
        }
    }

    /// Build churn deep inside: folders come and go many times, sizes keep matching the disk.
    #[test]
    fn churn_deep_inside_target_does_not_drift() {
        let mut lab = Lab::new("churn");
        let inc = "p/proj/.claude/worktrees/wt2/target/debug/incremental";
        for round in 0..6 {
            file(&lab.at(&format!("{inc}/s-{round}/work/x.bin")), 16 + round);
            lab.events(&[(&format!("{inc}/s-{round}/work"), 0), (&format!("{inc}/s-{round}"), 0), (inc, 0)]);
            if round > 0 {
                lab.rm(&format!("{inc}/s-{}", round - 1));
                lab.events(&[(&format!("{inc}/s-{}/work", round - 1), 0), (inc, 0)]);
            }
            lab.check(&format!("round {round}"));
        }
        // the same name made again after it was removed
        file(&lab.at(&format!("{inc}/s-0/work/again.bin")), 28);
        lab.events(&[(&format!("{inc}/s-0/work"), 0), (&format!("{inc}/s-0"), 0), (inc, 0)]);
        lab.check("a name used again");
    }

    /// A tracked subfolder that vanished without an event of its own still comes off.
    #[test]
    fn a_vanished_subfolder_is_noticed_from_its_parent() {
        let mut lab = Lab::new("vanish");
        lab.rm("a/b");
        lab.events(&[("a", 0)]);
        lab.check("parent event only");
    }

    /// The weekly recheck puts drifted totals (a home folder bigger than its disk) right.
    #[test]
    fn a_recheck_repairs_drifted_totals() {
        let lab = Lab::new("recheck");
        {
            let mut g = lab.sh.lock().unwrap();
            let h = lab.home.clone();
            *g.sizes.get_mut(&h).unwrap() += 236 << 30;
            g.sizes.insert(lab.at("p/proj/.claude"), 217 << 30);
            g.sizes.insert(lab.at("p/gone-long-ago"), 5 << 30);
        }
        let tp = std::path::Path::new(&lab.home).with_file_name("recheck.bin");
        full_scan(&lab.sh, &lab.home, &[], false, &tp).unwrap();
        lab.check("after the recheck");
    }

    /// A full recheck replaces drifted sizes without reporting the correction as growth today.
    #[test]
    fn a_recheck_is_not_growth() {
        let mut g = Shared::default();
        g.sizes.insert("/h".into(), 900);
        g.sizes.insert("/h/a".into(), 700);
        g.baseline.insert(fnv("/h/a"), 650); // grew 50 today
        g.replace_sizes([("/h".to_string(), 300), ("/h/a".to_string(), 100)].into());
        assert_eq!(g.sizes["/h/a"], 100);
        assert_eq!(100 - g.baseline[&fnv("/h/a")] as i64, 50);
    }
}
