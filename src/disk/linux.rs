//! Linux: `readdir` + `fstatat` directory reads (allocated blocks), idle CPU and I/O priority,
//! and instead of a change feed, a paced re-walk of the top-level folders every 30 minutes.
//! Big recent files (> 500 MB, changed in the last 7 days) are picked up during those walks.
use super::{Pacer, Recent, Shared, now};
use libc::c_int;
use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

pub const APPS: &str = "/opt";
const RESCAN_SECS: f64 = 1800.0;
const BIG: u64 = 500_000_000;
const WEEK: f64 = 7.0 * 86400.0;

/// Big recent files seen by the walks: path → (allocated bytes, mtime).
static BIG_FILES: Mutex<Option<HashMap<String, (u64, f64)>>> = Mutex::new(None);

/// Lower this thread's CPU priority (nice 19) and, when `io`, its I/O class to idle.
pub fn background(io: bool) {
    unsafe {
        let tid = libc::syscall(libc::SYS_gettid) as libc::id_t;
        libc::setpriority(libc::PRIO_PROCESS, tid, 19);
        if io {
            const IOPRIO_WHO_PROCESS: c_int = 1;
            const IOPRIO_CLASS_IDLE: c_int = 3;
            libc::syscall(libc::SYS_ioprio_set, IOPRIO_WHO_PROCESS, tid as c_int, IOPRIO_CLASS_IDLE << 13);
        }
    }
}

/// One directory: allocated bytes of the regular files directly inside, the names of its
/// subfolders (only those on device `dev`, when given), and the number of read batches.
pub fn read_dir(fd: c_int, path: &str, _buf: &mut Vec<u8>, dev: Option<u64>, pacer: &mut Pacer) -> (u64, Vec<String>, u64) {
    let (mut total, mut subs, mut reads) = (0u64, vec![], 1u64);
    // fdopendir takes ownership of its fd, so give it a duplicate (the caller keeps `fd`)
    let dfd = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 0) };
    if dfd < 0 {
        return (0, subs, reads);
    }
    let dir = unsafe { libc::fdopendir(dfd) };
    if dir.is_null() {
        unsafe { libc::close(dfd) };
        return (0, subs, reads);
    }
    let t = now();
    let mut n = 0u32;
    loop {
        let e = unsafe { libc::readdir(dir) };
        if e.is_null() {
            break;
        }
        let name = unsafe { CStr::from_ptr((*e).d_name.as_ptr()) };
        let nb = name.to_bytes();
        if nb == b"." || nb == b".." {
            continue;
        }
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstatat(fd, name.as_ptr(), &mut st, libc::AT_SYMLINK_NOFOLLOW) } != 0 {
            continue;
        }
        match st.st_mode & libc::S_IFMT {
            libc::S_IFREG => {
                let bytes = st.st_blocks as u64 * 512;
                total += bytes;
                let mtime = st.st_mtime as f64;
                if bytes >= BIG && t - mtime < WEEK {
                    let p = format!("{path}/{}", name.to_string_lossy());
                    BIG_FILES.lock().unwrap().get_or_insert_with(HashMap::new).insert(p, (bytes, mtime));
                }
            }
            libc::S_IFDIR if dev.map(|d| d == st.st_dev as u64).unwrap_or(true) => {
                subs.push(name.to_string_lossy().into_owned());
            }
            _ => {}
        }
        n += 1;
        if n.is_multiple_of(64) {
            reads += 1;
            pacer.step();
        }
    }
    unsafe { libc::closedir(dir) };
    pacer.step();
    (total, subs, reads)
}

pub fn watch_status(_g: &Shared) -> String {
    "re-walked every 30 min".into()
}

/// No change feed: every 30 minutes ask the scanner to re-walk each top-level folder (paced,
/// so a rescan is a low steady trickle), and publish the big recent files the walks found.
pub fn watcher(sh: Arc<Mutex<Shared>>, home: String, tx: Sender<Vec<(String, u32)>>) {
    background(false);
    let mut last = now();
    loop {
        std::thread::sleep(std::time::Duration::from_secs(10));
        let t = now();
        // Recently added: drop files that are gone, shrank or aged out
        let list: Vec<(String, u64, f64)> = {
            let mut g = BIG_FILES.lock().unwrap();
            let m = g.get_or_insert_with(HashMap::new);
            m.retain(|p, (sz, mt)| {
                let c = CString::new(p.as_bytes()).unwrap_or_default();
                let mut st: libc::stat = unsafe { std::mem::zeroed() };
                let ok = unsafe { libc::lstat(c.as_ptr(), &mut st) } == 0;
                if ok {
                    *sz = st.st_blocks as u64 * 512;
                    *mt = st.st_mtime as f64;
                }
                ok && *sz >= BIG && t - *mt < WEEK
            });
            let mut v: Vec<_> = m.iter().map(|(p, (s, m))| (p.clone(), *s, *m)).collect();
            v.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
            v
        };
        {
            let mut g = sh.lock().unwrap();
            let prev: HashMap<String, f64> = g.recent.iter().map(|r| (r.path.clone(), r.seen)).collect();
            g.recent = list.into_iter().map(|(path, size, mtime)| Recent { seen: *prev.get(&path).unwrap_or(&t), path, size, mtime }).collect();
        }
        if t - last < RESCAN_SECS || sh.lock().unwrap().scanning {
            continue;
        }
        last = t;
        // flag 0x1 = "walk this tracked folder again" (same as a coalesced FSEvents batch)
        let tops: Vec<(String, u32)> = std::fs::read_dir(&home)
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false))
                    .map(|e| (e.path().to_string_lossy().into_owned(), 0x1))
                    .collect()
            })
            .unwrap_or_default();
        if tx.send(tops).is_err() {
            return;
        }
    }
}
