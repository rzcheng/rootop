//! Linux backend: everything comes from `/proc` and `/sys` (plain file reads, no subprocesses).
//! Processes of other users are listed but their private files (environ, io, cwd) are not
//! readable without root; those fields simply stay empty, as on macOS.

use super::{BsdInfo, Mem, Rusage};
use std::sync::OnceLock;

fn read(path: &str) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}
fn read_str(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn clk_tck() -> u64 {
    static T: OnceLock<u64> = OnceLock::new();
    *T.get_or_init(|| (unsafe { libc::sysconf(libc::_SC_CLK_TCK) }).max(1) as u64)
}

/// CPU time is reported in nanoseconds (numer/denom = 1/1).
pub fn timebase() -> (u64, u64) {
    (1, 1)
}

pub fn list_pids(buf: &mut Vec<i32>) {
    buf.clear();
    if let Ok(rd) = std::fs::read_dir("/proc") {
        for e in rd.flatten() {
            if let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) {
                buf.push(pid);
            }
        }
    }
}

/// Fields of `/proc/<pid>/stat` after the `(comm)` field, which may itself contain spaces
/// and parentheses. Index 0 here is field 3 (state) in proc(5) numbering.
struct Stat {
    comm: String,
    fields: Vec<u64>,
    state: u8,
}

fn stat(pid: i32) -> Option<Stat> {
    let b = read(&format!("/proc/{pid}/stat"))?;
    let open = b.iter().position(|c| *c == b'(')?;
    let close = b.iter().rposition(|c| *c == b')')?;
    let comm = String::from_utf8_lossy(&b[open + 1..close]).into_owned();
    let rest = std::str::from_utf8(b.get(close + 2..)?).ok()?;
    let mut it = rest.split_ascii_whitespace();
    let state = it.next()?.bytes().next()?;
    let fields = it.map(|x| x.parse::<i64>().unwrap_or(0).max(0) as u64).collect();
    Some(Stat { comm, fields, state })
}

// proc(5) field numbers, minus 4 (fields[0] is field 4, ppid)
const PPID: usize = 0;
const UTIME: usize = 10;
const STIME: usize = 11;
const NUM_THREADS: usize = 16;
const STARTTIME: usize = 18;
const RSS: usize = 20;

pub fn rusage(pid: i32) -> Option<Rusage> {
    let st = stat(pid)?;
    let f = |i: usize| st.fields.get(i).copied().unwrap_or(0);
    let ns = (f(UTIME) + f(STIME)) * 1_000_000_000 / clk_tck();
    let (mut r, mut w) = (0, 0);
    if let Some(io) = read_str(&format!("/proc/{pid}/io")) {
        for l in io.lines() {
            if let Some(v) = l.strip_prefix("read_bytes: ") {
                r = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = l.strip_prefix("write_bytes: ") {
                w = v.trim().parse().unwrap_or(0);
            }
        }
    }
    Some(Rusage { cpu_abs: ns, footprint: f(RSS) * page_size(), disk_r: r, disk_w: w, start_abs: f(STARTTIME) })
}

pub fn bsdinfo(pid: i32) -> Option<BsdInfo> {
    let st = stat(pid)?;
    let f = |i: usize| st.fields.get(i).copied().unwrap_or(0);
    Some(BsdInfo { ppid: f(PPID) as i32, start_sec: boot_time() + f(STARTTIME) / clk_tck(), comm: st.comm })
}

pub fn is_zombie(pid: i32) -> bool {
    stat(pid).map(|s| s.state == b'Z').unwrap_or(false)
}

pub fn threads(pid: i32) -> Option<u32> {
    stat(pid).and_then(|s| s.fields.get(NUM_THREADS).map(|n| *n as u32))
}

fn link(p: String) -> Option<String> {
    let s = std::fs::read_link(p).ok()?.to_string_lossy().into_owned();
    Some(s.trim_end_matches(" (deleted)").to_string()).filter(|s| !s.is_empty())
}

pub fn cwd(pid: i32) -> Option<String> {
    link(format!("/proc/{pid}/cwd"))
}

pub fn path(pid: i32) -> Option<String> {
    link(format!("/proc/{pid}/exe"))
}

/// argv from `cmdline` and the agent tag from `environ` (readable for your own processes).
pub fn procargs(pid: i32) -> (Vec<String>, Option<super::AgentTag>) {
    let cmd = read(&format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let env = read(&format!("/proc/{pid}/environ")).unwrap_or_default();
    super::parse_cmdline_environ(&cmd, &env)
}

pub fn boot_time() -> u64 {
    static B: OnceLock<u64> = OnceLock::new();
    *B.get_or_init(|| read_str("/proc/stat").and_then(|s| s.lines().find_map(|l| l.strip_prefix("btime ").and_then(|v| v.trim().parse().ok()))).unwrap_or(0))
}

/// Which cores are the slow kind, in the order of `core_ticks`. Hybrid x86 parts list theirs in
/// `cpu_atom`, ARM ones tell each core's capacity; elsewhere all are one kind.
pub fn slow_cores(n: usize) -> Vec<bool> {
    // (the cores that are on: their ids have gaps when some are off)
    let on: Vec<usize> = read_str("/proc/stat").unwrap_or_default().lines().filter_map(super::core_id).collect();
    let mut slow = match read_str("/sys/devices/cpu_atom/cpus") {
        Some(s) => {
            let atom = super::cpu_list(&s);
            on.iter().map(|i| atom.contains(i)).collect()
        }
        None => {
            let cap = |i: &usize| read_str(&format!("/sys/devices/system/cpu/cpu{i}/cpu_capacity")).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
            super::slow_by_capacity(&on.iter().map(cap).collect::<Vec<u32>>())
        }
    };
    if slow.iter().all(|&s| s) {
        slow.fill(false);
    }
    slow.resize(n, false);
    slow
}

pub fn core_kinds() -> super::Kinds {
    super::Kinds::default()
}

pub fn page_size() -> u64 {
    static P: OnceLock<u64> = OnceLock::new();
    *P.get_or_init(|| (unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).max(4096) as u64)
}

fn meminfo() -> std::collections::HashMap<String, u64> {
    let mut m = std::collections::HashMap::new();
    if let Some(s) = read_str("/proc/meminfo") {
        for l in s.lines() {
            if let Some((k, v)) = l.split_once(':') {
                let kb: u64 = v.split_ascii_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(0);
                m.insert(k.to_string(), kb * 1024);
            }
        }
    }
    m
}

pub fn mem_total() -> u64 {
    meminfo().get("MemTotal").copied().unwrap_or(0)
}

// ---------------------------------------------------------------- CPU
/// Per-core cumulative ticks (busy, total) from `/proc/stat`.
pub fn core_ticks(out: &mut Vec<(u64, u64)>) {
    out.clear();
    let Some(s) = read_str("/proc/stat") else { return };
    for l in s.lines() {
        let Some(rest) = l.strip_prefix("cpu") else { continue };
        if !rest.starts_with(|c: char| c.is_ascii_digit()) {
            continue; // the aggregate "cpu " line
        }
        let v: Vec<u64> = rest.split_ascii_whitespace().skip(1).map(|x| x.parse().unwrap_or(0)).collect();
        let g = |i: usize| v.get(i).copied().unwrap_or(0);
        // user nice system idle iowait irq softirq steal
        let busy = g(0) + g(1) + g(2) + g(5) + g(6) + g(7);
        let idle = g(3) + g(4);
        out.push((busy, busy + idle));
    }
}

pub fn loadavg() -> f64 {
    read_str("/proc/loadavg").and_then(|s| s.split_ascii_whitespace().next().and_then(|x| x.parse().ok())).unwrap_or(0.0)
}

// ---------------------------------------------------------------- network
/// Bytes received and sent so far on every interface but loopback (`/proc/net/dev`).
pub fn net_bytes() -> (u64, u64) {
    let (mut rx, mut tx) = (0u64, 0u64);
    for l in read_str("/proc/net/dev").unwrap_or_default().lines().skip(2) {
        let Some((name, rest)) = l.split_once(':') else { continue };
        if name.trim() == "lo" {
            continue;
        }
        let f: Vec<u64> = rest.split_ascii_whitespace().filter_map(|x| x.parse().ok()).collect();
        if f.len() >= 9 {
            rx += f[0];
            tx += f[8];
        }
    }
    (rx, tx)
}

// ---------------------------------------------------------------- memory
pub fn memory(total: u64, _page: u64) -> Mem {
    let m = meminfo();
    let g = |k: &str| m.get(k).copied().unwrap_or(0);
    let total = if total > 0 { total } else { g("MemTotal") };
    let cached = (g("Buffers") + g("Cached") + g("SReclaimable")).saturating_sub(g("Shmem"));
    let wired = g("SUnreclaim") + g("KernelStack") + g("PageTables") + g("Unevictable");
    let compressed = g("Zswap");
    let free = g("MemFree");
    let app = total.saturating_sub(free + cached + wired + compressed);
    let avail = g("MemAvailable");
    // pressure: PSI (kernel ≥ 4.20) when present, else how much memory is still available
    let pressure = match read_str("/proc/pressure/memory").and_then(|s| psi_avg10(&s)) {
        Some((some, full)) if full >= 10.0 || some >= 40.0 => 2,
        Some((some, _)) if some >= 10.0 => 1,
        Some(_) => 0,
        None if total > 0 && avail * 20 < total => 2,
        None if total > 0 && avail * 10 < total => 1,
        None => 0,
    };
    let (mut swapin_bytes, mut swapout_bytes, mut compressions) = (0, 0, 0);
    if let Some(vm) = read_str("/proc/vmstat") {
        for l in vm.lines() {
            let mut it = l.split_ascii_whitespace();
            let (Some(k), Some(v)) = (it.next(), it.next().and_then(|v| v.parse::<u64>().ok())) else { continue };
            match k {
                "pswpin" => swapin_bytes = v * page_size(),
                "pswpout" => swapout_bytes = v * page_size(),
                "zswpout" => compressions = v,
                _ => {}
            }
        }
    }
    let swap_used = g("SwapTotal").saturating_sub(g("SwapFree"));
    Mem { total, app, wired, compressed, cached, free, swap_used, pressure, swapin_bytes, swapout_bytes, compressions }
}

/// `some avg10` and `full avg10` from a PSI file.
fn psi_avg10(s: &str) -> Option<(f32, f32)> {
    let get = |line: &str| line.split_ascii_whitespace().find_map(|w| w.strip_prefix("avg10=")).and_then(|v| v.parse::<f32>().ok());
    let some = s.lines().find(|l| l.starts_with("some")).and_then(get)?;
    let full = s.lines().find(|l| l.starts_with("full")).and_then(get).unwrap_or(0.0);
    Some((some, full))
}

// ---------------------------------------------------------------- thermal
/// Thermal throttling from the CPU's throttle counters (x86 `thermal_throttle`): any growth
/// since the previous tick reads as level 2 ("heavy"), which puts the garden On fire.
/// Machines without the counters always report 0.
pub struct Thermal {
    files: Vec<String>,
    last: std::sync::atomic::AtomicU64,
}
impl Thermal {
    pub fn new() -> Self {
        let mut files = vec![];
        if let Ok(rd) = std::fs::read_dir("/sys/devices/system/cpu") {
            for e in rd.flatten() {
                let p = e.path().join("thermal_throttle/package_throttle_count");
                if p.exists() {
                    files.push(p.to_string_lossy().into_owned());
                }
            }
        }
        let t = Thermal { files, last: Default::default() };
        t.last.store(t.count(), std::sync::atomic::Ordering::Relaxed);
        t
    }
    fn count(&self) -> u64 {
        self.files.iter().filter_map(|f| read_str(f).and_then(|s| s.trim().parse::<u64>().ok())).sum()
    }
    /// 0 nominal … 4, as on macOS
    pub fn level(&self) -> u8 {
        let now = self.count();
        let prev = self.last.swap(now, std::sync::atomic::Ordering::Relaxed);
        if now > prev { 2 } else { 0 }
    }
}

// ---------------------------------------------------------------- GPU
/// AMD and Intel (i915/xe) GPUs expose a busy percentage in sysfs; others report nothing.
pub struct Gpu {
    files: Vec<String>,
}
impl Gpu {
    pub fn new() -> Self {
        let mut files = vec![];
        if let Ok(rd) = std::fs::read_dir("/sys/class/drm") {
            for e in rd.flatten() {
                let p = e.path().join("device/gpu_busy_percent");
                if p.exists() {
                    files.push(p.to_string_lossy().into_owned());
                }
            }
        }
        Gpu { files }
    }
    pub fn util(&self) -> Option<f32> {
        self.files.iter().filter_map(|f| read_str(f).and_then(|s| s.trim().parse::<f32>().ok())).fold(None, |a, x| Some(a.unwrap_or(0.0f32).max(x)))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn psi_parses() {
        let s = "some avg10=12.50 avg60=3.00 avg300=1.00 total=1\nfull avg10=0.40 avg60=0.10 avg300=0.00 total=1\n";
        assert_eq!(super::psi_avg10(s), Some((12.5, 0.4)));
    }

    #[test]
    fn own_process_is_readable() {
        let me = std::process::id() as i32;
        let r = super::rusage(me).unwrap();
        assert!(r.footprint > 0 && r.start_abs > 0);
        assert!(super::cwd(me).is_some());
        let mut pids = vec![];
        super::list_pids(&mut pids);
        assert!(pids.contains(&me));
    }
}
