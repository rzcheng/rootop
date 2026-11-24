//! macOS: getattrlistbulk directory reads, background QoS with throttled I/O, FSEvents for
//! changed folders and a live Spotlight query for big recent files.
#![allow(non_upper_case_globals, non_snake_case)]
use super::{Pacer, Recent, Shared, now};
use crate::sys::cfstr;
use libc::{c_char, c_int, c_void};
use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

pub const APPS: &str = "/Applications";

const ATTR_CMN_RETURNED_ATTRS: u32 = 0x8000_0000;
const ATTR_CMN_NAME: u32 = 0x0000_0001;
const ATTR_CMN_DEVID: u32 = 0x0000_0002;
const ATTR_CMN_OBJTYPE: u32 = 0x0000_0008;
const ATTR_FILE_ALLOCSIZE: u32 = 0x0000_0004;
const FSOPT_PACK_INVAL_ATTRS: u64 = 0x0000_0008;
const VREG: u32 = 1;
const VDIR: u32 = 2;

unsafe extern "C" {
    fn setiopolicy_np(iotype: c_int, scope: c_int, policy: c_int) -> c_int;
    fn pthread_set_qos_class_self_np(qos: u32, rel: c_int) -> c_int;
}

/// Lower this thread's CPU and I/O priority (background QoS; disk I/O throttled when `io`).
pub fn background(io: bool) {
    unsafe {
        pthread_set_qos_class_self_np(0x09 /* QOS_CLASS_BACKGROUND */, 0);
        if io {
            setiopolicy_np(0 /* IOPOL_TYPE_DISK */, 1 /* IOPOL_SCOPE_THREAD */, 3 /* IOPOL_THROTTLE */);
        }
    }
}

/// One directory: allocated bytes of the regular files directly inside, the names of its
/// subfolders (only those on device `dev`, when given), and the number of read calls.
pub fn read_dir(fd: c_int, _path: &str, buf: &mut Vec<u8>, dev: Option<u64>, pacer: &mut Pacer) -> (u64, Vec<String>, u64) {
    let mut al: libc::attrlist = unsafe { std::mem::zeroed() };
    al.bitmapcount = libc::ATTR_BIT_MAP_COUNT;
    al.commonattr = ATTR_CMN_RETURNED_ATTRS | ATTR_CMN_NAME | ATTR_CMN_DEVID | ATTR_CMN_OBJTYPE;
    al.fileattr = ATTR_FILE_ALLOCSIZE;
    let (mut total, mut subs, mut reads) = (0u64, vec![], 0u64);
    loop {
        let n = unsafe { libc::getattrlistbulk(fd, &mut al as *mut _ as *mut c_void, buf.as_mut_ptr() as *mut c_void, buf.len(), FSOPT_PACK_INVAL_ATTRS) };
        reads += 1;
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        for _ in 0..n {
            let b = &buf[off..];
            let len = u32::from_ne_bytes([b[0], b[1], b[2], b[3]]) as usize;
            let rd = |o: usize| u32::from_ne_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
            // returned attribute_set_t: 5 × u32 at 4..24; then name ref, devid, objtype, allocsize
            let ret_file = rd(4 + 12);
            let devid = rd(32) as i32 as u64;
            let objtype = rd(36);
            if objtype == VREG && ret_file & ATTR_FILE_ALLOCSIZE != 0 {
                let mut a = [0u8; 8];
                a.copy_from_slice(&b[40..48]);
                total += i64::from_ne_bytes(a).max(0) as u64;
            } else if objtype == VDIR && dev.map(|d| d == devid).unwrap_or(true) {
                let name_off = i32::from_ne_bytes([b[24], b[25], b[26], b[27]]) as isize;
                let name_ptr = unsafe { b.as_ptr().add(24).offset(name_off) } as *const c_char;
                subs.push(unsafe { CStr::from_ptr(name_ptr) }.to_string_lossy().to_string());
            }
            off += len;
        }
        pacer.step();
    }
    (total, subs, reads)
}

pub fn watch_status(g: &Shared) -> String {
    format!("{} · Spotlight {}", if g.watching { "watching for changes" } else { "FSEvents off" }, if g.spotlight { "on" } else { "off" })
}

// ------------------------------------------------------------------ FSEvents + Spotlight (CoreServices)
type CFRef = *const c_void;
#[repr(C)]
struct CFArrayCallBacks {
    _p: [usize; 5],
}
#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn FSEventStreamCreate(
        alloc: CFRef,
        cb: extern "C" fn(CFRef, *mut c_void, usize, *mut c_void, *const u32, *const u64),
        ctx: *const FSEventStreamContext,
        paths: CFRef,
        since: u64,
        latency: f64,
        flags: u32,
    ) -> CFRef;
    fn FSEventStreamScheduleWithRunLoop(s: CFRef, rl: CFRef, mode: CFRef);
    fn FSEventStreamStart(s: CFRef) -> bool;
    fn MDQueryCreate(alloc: CFRef, q: CFRef, vals: CFRef, sort: CFRef) -> CFRef;
    fn MDQuerySetSearchScope(q: CFRef, scope: CFRef, opts: u32);
    fn MDQueryExecute(q: CFRef, opts: usize) -> bool;
    fn MDQueryStop(q: CFRef);
    fn MDQueryGetResultCount(q: CFRef) -> isize;
    fn MDQueryGetResultAtIndex(q: CFRef, i: isize) -> CFRef;
    fn MDQueryDisableUpdates(q: CFRef);
    fn MDQueryEnableUpdates(q: CFRef);
    fn MDItemCopyAttribute(item: CFRef, name: CFRef) -> CFRef;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: CFRef;
    static kCFTypeArrayCallBacks: CFArrayCallBacks;
    fn CFRunLoopGetCurrent() -> CFRef;
    fn CFRunLoopRunInMode(mode: CFRef, secs: f64, ret: bool) -> i32;
    fn CFArrayCreate(alloc: CFRef, vals: *const CFRef, n: isize, cb: *const CFArrayCallBacks) -> CFRef;
    fn CFStringGetCString(s: CFRef, buf: *mut c_char, len: isize, enc: u32) -> bool;
    fn CFDateGetAbsoluteTime(d: CFRef) -> f64;
    fn CFRelease(r: CFRef);
}
#[repr(C)]
struct FSEventStreamContext {
    version: isize,
    info: *mut c_void,
    retain: *const c_void,
    release: *const c_void,
    desc: *const c_void,
}

struct WatchCtx {
    tx: Sender<Vec<(String, u32)>>,
}

extern "C" fn fs_cb(_s: CFRef, info: *mut c_void, n: usize, paths: *mut c_void, flags: *const u32, _ids: *const u64) {
    let ctx = unsafe { &*(info as *const WatchCtx) };
    let arr = paths as *const *const c_char;
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let p = unsafe { CStr::from_ptr(*arr.add(i)) }.to_string_lossy().trim_end_matches('/').to_string();
        v.push((p, unsafe { *flags.add(i) }));
    }
    let _ = ctx.tx.send(v);
}

fn cfstring(s: CFRef) -> String {
    let mut buf = vec![0 as c_char; 4096];
    unsafe {
        if CFStringGetCString(s, buf.as_mut_ptr(), 4096, 0x0800_0100) { CStr::from_ptr(buf.as_ptr()).to_string_lossy().to_string() } else { String::new() }
    }
}

pub fn watcher(sh: Arc<Mutex<Shared>>, home: String, tx: Sender<Vec<(String, u32)>>) {
    background(false);
    unsafe {
        let home_cf = cfstr(&home);
        let arr = CFArrayCreate(std::ptr::null(), &home_cf, 1, &kCFTypeArrayCallBacks);
        let ctx = Box::leak(Box::new(WatchCtx { tx }));
        let c = FSEventStreamContext {
            version: 0,
            info: ctx as *mut _ as *mut c_void,
            retain: std::ptr::null(),
            release: std::ptr::null(),
            desc: std::ptr::null(),
        };
        // latency 30 s, IgnoreSelf (0x8) so our own cache writes never wake us
        let stream = FSEventStreamCreate(std::ptr::null(), fs_cb, &c, arr, u64::MAX, 30.0, 0x8);
        if !stream.is_null() {
            FSEventStreamScheduleWithRunLoop(stream, CFRunLoopGetCurrent(), kCFRunLoopDefaultMode);
            sh.lock().unwrap().watching = FSEventStreamStart(stream);
        }
        // Spotlight query: files over 500 MB changed in the last 7 days (≈0.2 s, run synchronously
        // on this background thread). A stopped MDQuery can't run again, so re-runs build a new one.
        let k_path = cfstr("kMDItemPath");
        let k_date = cfstr("kMDItemFSContentChangeDate");
        let qstr = cfstr("kMDItemFSSize > 500000000 && kMDItemFSContentChangeDate >= $time.today(-7)");
        let make_query = || -> CFRef {
            let q = MDQueryCreate(std::ptr::null(), qstr, std::ptr::null(), std::ptr::null());
            if !q.is_null() {
                MDQuerySetSearchScope(q, arr, 0);
                if !MDQueryExecute(q, 1 | 4) {
                    CFRelease(q);
                    return std::ptr::null();
                }
            }
            q
        };
        let mut q = make_query();
        sh.lock().unwrap().spotlight = !q.is_null();
        let mut known: HashMap<String, (u64, f64)> = HashMap::new();
        let mut seen_big = 0.0f64;
        let mut reruns: Vec<f64> = vec![];
        let mut last_run = now();
        loop {
            // Spotlight's live updates never reached us on macOS 15, so the query is re-run when
            // FSEvents sizes show something big appeared (Spotlight indexes size/date with a lag:
            // retry at +20 s, +60 s, +120 s), and otherwise every 30 minutes.
            if !q.is_null() {
                let t = now();
                let big = sh.lock().unwrap().big_at;
                if big > seen_big {
                    seen_big = big;
                    reruns = vec![big + 20.0, big + 60.0, big + 120.0];
                }
                let due = reruns.iter().any(|x| *x <= t) || t - last_run > 1800.0;
                if due {
                    reruns.retain(|x| *x > t);
                    last_run = t;
                    MDQueryStop(q);
                    CFRelease(q);
                    q = make_query();
                    if q.is_null() {
                        sh.lock().unwrap().spotlight = false;
                    }
                }
            }
            if !q.is_null() {
                MDQueryDisableUpdates(q);
                let n = MDQueryGetResultCount(q);
                if std::env::var("ROOTOP_DISKLOG").map(|v| v == "2").unwrap_or(false) {
                    eprintln!("[mdquery] {n} results");
                }
                let mut out = vec![];
                let t = now();
                for i in 0..n.min(200) {
                    let item = MDQueryGetResultAtIndex(q, i);
                    if item.is_null() {
                        continue;
                    }
                    let p = MDItemCopyAttribute(item, k_path);
                    if p.is_null() {
                        continue;
                    }
                    let path = cfstring(p);
                    CFRelease(p);
                    let d = MDItemCopyAttribute(item, k_date);
                    let mtime = if d.is_null() {
                        0.0
                    } else {
                        let x = CFDateGetAbsoluteTime(d) + 978_307_200.0;
                        CFRelease(d);
                        x
                    };
                    // blocks actually used (sparse files like Docker.raw are tiny on disk)
                    let size = match known.get(&path) {
                        Some((sz, mt)) if *mt == mtime => *sz,
                        _ => {
                            let c = CString::new(path.as_bytes()).unwrap_or_default();
                            let mut st: libc::stat = std::mem::zeroed();
                            let sz = if libc::lstat(c.as_ptr(), &mut st) == 0 { st.st_blocks as u64 * 512 } else { 0 };
                            known.insert(path.clone(), (sz, mtime));
                            sz
                        }
                    };
                    if size >= 500_000_000 {
                        out.push((path, size, mtime));
                    }
                }
                MDQueryEnableUpdates(q);
                out.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
                let mut g = sh.lock().unwrap();
                let prev: HashMap<String, f64> = g.recent.iter().map(|r| (r.path.clone(), r.seen)).collect();
                g.recent = out.into_iter().map(|(path, size, mtime)| Recent { seen: *prev.get(&path).unwrap_or(&t), path, size, mtime }).collect();
            }
            // wake for FSEvents callbacks and Spotlight updates; re-read results every 10 s
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, 10.0, false);
        }
    }
}
