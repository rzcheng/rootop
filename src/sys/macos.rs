//! macOS backend: libproc, Mach, sysctl, IOKit and notify.
#![allow(non_camel_case_types, deprecated)]

use super::{BsdInfo, Mem, Rusage};
use libc::{c_char, c_int, c_void};
use std::ffi::{CStr, CString};
use std::mem::{size_of, zeroed};

// ---------------------------------------------------------------- time base
pub fn timebase() -> (u64, u64) {
    unsafe {
        let mut tb: libc::mach_timebase_info = zeroed();
        libc::mach_timebase_info(&mut tb);
        (tb.numer as u64, tb.denom as u64)
    }
}

// ---------------------------------------------------------------- processes
pub fn list_pids(buf: &mut Vec<i32>) {
    unsafe {
        let n = libc::proc_listallpids(std::ptr::null_mut(), 0);
        let cap = (n.max(256) as usize) + 256;
        buf.clear();
        buf.resize(cap, 0);
        let got = libc::proc_listallpids(buf.as_mut_ptr() as *mut c_void, (cap * 4) as c_int);
        buf.truncate(got.max(0) as usize);
    }
}

pub fn rusage(pid: i32) -> Option<Rusage> {
    unsafe {
        let mut ru: libc::rusage_info_v4 = zeroed();
        let r = libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, &mut ru as *mut _ as *mut _);
        if r != 0 {
            return None;
        }
        Some(Rusage {
            cpu_abs: ru.ri_user_time + ru.ri_system_time,
            footprint: ru.ri_phys_footprint,
            disk_r: ru.ri_diskio_bytesread,
            disk_w: ru.ri_diskio_byteswritten,
            start_abs: ru.ri_proc_start_abstime,
        })
    }
}

pub fn bsdinfo(pid: i32) -> Option<BsdInfo> {
    unsafe {
        let mut bi: libc::proc_bsdinfo = zeroed();
        let r = libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, &mut bi as *mut _ as *mut c_void, size_of::<libc::proc_bsdinfo>() as c_int);
        if r <= 0 {
            return None;
        }
        let name = CStr::from_ptr(bi.pbi_name.as_ptr()).to_string_lossy().to_string();
        let comm = if name.is_empty() { CStr::from_ptr(bi.pbi_comm.as_ptr()).to_string_lossy().to_string() } else { name };
        Some(BsdInfo { ppid: bi.pbi_ppid as i32, start_sec: bi.pbi_start_tvsec, comm })
    }
}

/// True when the process has exited but not been reaped yet (SZOMB). Read from
/// sysctl KERN_PROC_PID: `kinfo_proc.kp_proc.p_stat` sits at byte 36 of `extern_proc`.
pub fn is_zombie(pid: i32) -> bool {
    unsafe {
        let mut mib = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_PID, pid];
        let mut buf = [0u8; 1024];
        let mut sz: libc::size_t = buf.len();
        if libc::sysctl(mib.as_mut_ptr(), 4, buf.as_mut_ptr() as *mut c_void, &mut sz, std::ptr::null_mut(), 0) != 0 || sz < 40 {
            return false;
        }
        buf[36] == 5
    }
}

pub fn threads(pid: i32) -> Option<u32> {
    unsafe {
        let mut ti: libc::proc_taskinfo = zeroed();
        let r = libc::proc_pidinfo(pid, libc::PROC_PIDTASKINFO, 0, &mut ti as *mut _ as *mut c_void, size_of::<libc::proc_taskinfo>() as c_int);
        if r <= 0 {
            return None;
        }
        Some(ti.pti_threadnum as u32)
    }
}

pub fn cwd(pid: i32) -> Option<String> {
    unsafe {
        let mut vp: libc::proc_vnodepathinfo = zeroed();
        let r = libc::proc_pidinfo(pid, libc::PROC_PIDVNODEPATHINFO, 0, &mut vp as *mut _ as *mut c_void, size_of::<libc::proc_vnodepathinfo>() as c_int);
        if r <= 0 {
            return None;
        }
        let s = CStr::from_ptr(vp.pvi_cdir.vip_path.as_ptr() as *const c_char).to_string_lossy().to_string();
        if s.is_empty() { None } else { Some(s) }
    }
}

pub fn path(pid: i32) -> Option<String> {
    unsafe {
        let mut buf = [0u8; 4096];
        let r = libc::proc_pidpath(pid, buf.as_mut_ptr() as *mut c_void, 4096);
        if r <= 0 {
            return None;
        }
        Some(String::from_utf8_lossy(&buf[..r as usize]).to_string())
    }
}

/// argv and agent tag via KERN_PROCARGS2. Only called once per new process.
pub fn procargs(pid: i32) -> (Vec<String>, Option<super::AgentTag>) {
    unsafe {
        let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
        let mut size: libc::size_t = 0;
        if libc::sysctl(mib.as_mut_ptr(), 3, std::ptr::null_mut(), &mut size, std::ptr::null_mut(), 0) != 0 {
            return (vec![], None);
        }
        let mut buf = vec![0u8; size];
        if libc::sysctl(mib.as_mut_ptr(), 3, buf.as_mut_ptr() as *mut c_void, &mut size, std::ptr::null_mut(), 0) != 0 {
            return (vec![], None);
        }
        buf.truncate(size);
        super::parse_procargs(&buf)
    }
}

// ---------------------------------------------------------------- sysctl helpers
fn sysctl_i32(name: &str) -> Option<i32> {
    let c = CString::new(name).ok()?;
    unsafe {
        let mut v: i32 = 0;
        let mut sz = size_of::<i32>();
        if libc::sysctlbyname(c.as_ptr(), &mut v as *mut _ as *mut c_void, &mut sz, std::ptr::null_mut(), 0) == 0 { Some(v) } else { None }
    }
}
fn sysctl_str(name: &str) -> Option<String> {
    let c = CString::new(name).ok()?;
    let mut b = [0u8; 64];
    let mut sz = b.len();
    let ok = unsafe { libc::sysctlbyname(c.as_ptr(), b.as_mut_ptr() as *mut c_void, &mut sz, std::ptr::null_mut(), 0) } == 0;
    ok.then(|| String::from_utf8_lossy(b[..sz.min(b.len())].split(|&x| x == 0).next().unwrap_or(&[])).into_owned())
}
fn sysctl_u64(name: &str) -> Option<u64> {
    let c = CString::new(name).ok()?;
    unsafe {
        let mut v: u64 = 0;
        let mut sz = size_of::<u64>();
        if libc::sysctlbyname(c.as_ptr(), &mut v as *mut _ as *mut c_void, &mut sz, std::ptr::null_mut(), 0) == 0 { Some(v) } else { None }
    }
}

pub fn boot_time() -> u64 {
    unsafe {
        let mut tv: libc::timeval = zeroed();
        let mut sz = size_of::<libc::timeval>();
        let mut mib = [libc::CTL_KERN, libc::KERN_BOOTTIME];
        libc::sysctl(mib.as_mut_ptr(), 2, &mut tv as *mut _ as *mut c_void, &mut sz, std::ptr::null_mut(), 0);
        tv.tv_sec as u64
    }
}

/// Which cores are the slow kind, in the order of `core_ticks`: Apple Silicon has two levels
/// (`hw.perflevel1` is the slower), Intel Macs one.
pub fn slow_cores(n: usize) -> Vec<bool> {
    let slow = sysctl_i32("hw.perflevel1.logicalcpu").unwrap_or(0).max(0) as usize;
    if slow == 0 || slow >= n {
        return vec![false; n];
    }
    super::slow_by_cluster(n, slow, &clusters())
}

/// What macOS calls its two kinds of core.
pub fn core_kinds() -> super::Kinds {
    let name = |k: &str| sysctl_str(k).map(|s| s.to_ascii_lowercase()).filter(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()));
    match (name("hw.perflevel0.name"), name("hw.perflevel1.name")) {
        (Some(f), Some(s)) if f != s => super::Kinds { fast: f.leak(), slow: s.leak() },
        _ => super::Kinds::default(),
    }
}

/// Each core's id and its cluster's letter, from the device tree (empty: not there).
fn clusters() -> Vec<(usize, u8)> {
    let mut v = vec![];
    unsafe {
        let (k_id, k_type) = (cfstr("logical-cpu-id"), cfstr("cluster-type"));
        let mut it = 0u32;
        if IOServiceGetMatchingServices(0, IOServiceMatching(c"IOPlatformDevice".as_ptr()), &mut it) == 0 {
            loop {
                let e = IOIteratorNext(it);
                if e == 0 {
                    break;
                }
                let t = IORegistryEntryCreateCFProperty(e, k_type, std::ptr::null(), 0);
                if !t.is_null() {
                    let id = IORegistryEntryCreateCFProperty(e, k_id, std::ptr::null(), 0);
                    if !id.is_null() {
                        let mut x: i64 = -1;
                        if CFGetTypeID(t) == CFDataGetTypeID()
                            && CFDataGetLength(t) > 0
                            && CFGetTypeID(id) == CFNumberGetTypeID()
                            && CFNumberGetValue(id, 4 /* SInt64 */, &mut x as *mut _ as *mut c_void)
                            && x >= 0
                        {
                            v.push((x as usize, *CFDataGetBytePtr(t)));
                        }
                        CFRelease(id);
                    }
                    CFRelease(t);
                }
                IOObjectRelease(e);
            }
            IOObjectRelease(it);
        }
        CFRelease(k_id);
        CFRelease(k_type);
    }
    v
}

pub fn page_size() -> u64 {
    sysctl_u64("hw.pagesize").unwrap_or(16384)
}
pub fn mem_total() -> u64 {
    sysctl_u64("hw.memsize").unwrap_or(0)
}

// ---------------------------------------------------------------- CPU
/// Per-core cumulative ticks (user+sys+nice, total).
pub fn core_ticks(out: &mut Vec<(u64, u64)>) {
    unsafe {
        let mut ncpu: libc::natural_t = 0;
        let mut info: libc::processor_info_array_t = std::ptr::null_mut();
        let mut cnt: libc::mach_msg_type_number_t = 0;
        let r = libc::host_processor_info(libc::mach_host_self(), libc::PROCESSOR_CPU_LOAD_INFO, &mut ncpu, &mut info, &mut cnt);
        out.clear();
        if r != 0 {
            return;
        }
        let p = info as *const u32;
        for i in 0..ncpu as usize {
            let u = *p.add(i * 4) as u64;
            let s = *p.add(i * 4 + 1) as u64;
            let idle = *p.add(i * 4 + 2) as u64;
            let n = *p.add(i * 4 + 3) as u64;
            out.push((u + s + n, u + s + n + idle));
        }
        libc::vm_deallocate(libc::mach_task_self(), info as libc::vm_address_t, (cnt as usize * 4) as libc::vm_size_t);
    }
}

pub fn loadavg() -> f64 {
    let mut l = [0f64; 3];
    unsafe { libc::getloadavg(l.as_mut_ptr(), 3) };
    l[0]
}

// ---------------------------------------------------------------- network
/// Bytes received and sent so far on the physical interfaces (Ethernet, Wi-Fi, cellular), from
/// `getifaddrs` (one call). The counters are 32-bit and wrap; the caller drops a step that goes
/// backwards.
pub fn net_bytes() -> (u64, u64) {
    let (mut rx, mut tx) = (0u64, 0u64);
    unsafe {
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return (0, 0);
        }
        let mut p = head;
        while !p.is_null() {
            let a = &*p;
            if !a.ifa_addr.is_null()
                && (*a.ifa_addr).sa_family as c_int == libc::AF_LINK
                && !a.ifa_data.is_null()
                && a.ifa_flags & libc::IFF_LOOPBACK as u32 == 0
            {
                let name = CStr::from_ptr(a.ifa_name).to_bytes();
                if name.starts_with(b"en") || name.starts_with(b"pdp_ip") {
                    let d = &*(a.ifa_data as *const libc::if_data);
                    rx += d.ifi_ibytes as u64;
                    tx += d.ifi_obytes as u64;
                }
            }
            p = a.ifa_next;
        }
        libc::freeifaddrs(head);
    }
    (rx, tx)
}

// ---------------------------------------------------------------- memory
pub fn memory(total: u64, page: u64) -> Mem {
    let mut m = Mem { total, ..Default::default() };
    unsafe {
        let mut vs: libc::vm_statistics64 = zeroed();
        let mut cnt = libc::HOST_VM_INFO64_COUNT;
        if libc::host_statistics64(libc::mach_host_self(), libc::HOST_VM_INFO64, &mut vs as *mut _ as *mut i32, &mut cnt) == 0 {
            let internal = vs.internal_page_count as u64;
            let purge = vs.purgeable_count as u64;
            m.app = internal.saturating_sub(purge) * page;
            m.wired = vs.wire_count as u64 * page;
            m.compressed = vs.compressor_page_count as u64 * page;
            m.cached = (vs.external_page_count as u64 + purge) * page;
            m.free = total.saturating_sub(m.app + m.wired + m.compressed + m.cached);
            m.swapin_bytes = vs.swapins * page;
            m.swapout_bytes = vs.swapouts * page;
            m.compressions = vs.compressions;
        }
        let mut xs: libc::xsw_usage = zeroed();
        let mut sz = size_of::<libc::xsw_usage>();
        let name = b"vm.swapusage\0";
        if libc::sysctlbyname(name.as_ptr() as *const c_char, &mut xs as *mut _ as *mut c_void, &mut sz, std::ptr::null_mut(), 0) == 0 {
            m.swap_used = xs.xsu_used;
        }
    }
    m.pressure = match sysctl_i32("kern.memorystatus_vm_pressure_level") {
        Some(4) => 2,
        Some(2) => 1,
        _ => 0,
    };
    m
}

// ---------------------------------------------------------------- thermal (notify)
unsafe extern "C" {
    fn notify_register_check(name: *const c_char, token: *mut c_int) -> u32;
    fn notify_get_state(token: c_int, state: *mut u64) -> u32;
}
pub struct Thermal(c_int);
impl Thermal {
    pub fn new() -> Self {
        let mut tok = -1;
        unsafe { notify_register_check(c"com.apple.system.thermalpressurelevel".as_ptr(), &mut tok) };
        Thermal(tok)
    }
    /// 0 nominal, 1 moderate, 2 heavy, 3 trapping, 4 sleeping
    pub fn level(&self) -> u8 {
        if self.0 < 0 {
            return 0;
        }
        let mut s = 0u64;
        unsafe { notify_get_state(self.0, &mut s) };
        s.min(4) as u8
    }
}

// ---------------------------------------------------------------- IOKit GPU
type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type CFDictionaryRef = *const c_void;
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(alloc: CFTypeRef, s: *const c_char, enc: u32) -> CFStringRef;
    fn CFDictionaryGetValue(d: CFDictionaryRef, k: CFTypeRef) -> CFTypeRef;
    fn CFNumberGetValue(n: CFTypeRef, ty: c_int, out: *mut c_void) -> bool;
    fn CFRelease(r: CFTypeRef);
    fn CFGetTypeID(r: CFTypeRef) -> usize;
    fn CFDictionaryGetTypeID() -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFDataGetTypeID() -> usize;
    fn CFDataGetLength(d: CFTypeRef) -> isize;
    fn CFDataGetBytePtr(d: CFTypeRef) -> *const u8;
}
#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(name: *const c_char) -> CFDictionaryRef;
    fn IOServiceGetMatchingServices(port: u32, matching: CFDictionaryRef, it: *mut u32) -> c_int;
    fn IOIteratorNext(it: u32) -> u32;
    fn IOObjectRelease(o: u32) -> c_int;
    fn IORegistryEntryCreateCFProperty(e: u32, key: CFStringRef, alloc: CFTypeRef, opts: u32) -> CFTypeRef;
}
pub(crate) fn cfstr(s: &str) -> CFStringRef {
    let c = CString::new(s).unwrap();
    unsafe { CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), 0x0800_0100) }
}
pub struct Gpu {
    k_perf: CFStringRef,
    k_util: CFStringRef,
}
unsafe impl Send for Gpu {}
impl Gpu {
    pub fn new() -> Self {
        Gpu { k_perf: cfstr("PerformanceStatistics"), k_util: cfstr("Device Utilization %") }
    }
    pub fn util(&self) -> Option<f32> {
        unsafe {
            let m = IOServiceMatching(c"IOAccelerator".as_ptr());
            let mut it = 0u32;
            if IOServiceGetMatchingServices(0, m, &mut it) != 0 {
                return None;
            }
            let mut best: Option<f32> = None;
            loop {
                let e = IOIteratorNext(it);
                if e == 0 {
                    break;
                }
                let d = IORegistryEntryCreateCFProperty(e, self.k_perf, std::ptr::null(), 0);
                if !d.is_null() {
                    if CFGetTypeID(d) == CFDictionaryGetTypeID() {
                        let v = CFDictionaryGetValue(d, self.k_util);
                        if !v.is_null() {
                            let mut x: i64 = 0;
                            if CFNumberGetValue(v, 4 /* SInt64 */, &mut x as *mut _ as *mut c_void) {
                                best = Some(best.unwrap_or(0.0).max(x as f32));
                            }
                        }
                    }
                    CFRelease(d);
                }
                IOObjectRelease(e);
            }
            IOObjectRelease(it);
            best
        }
    }
}
