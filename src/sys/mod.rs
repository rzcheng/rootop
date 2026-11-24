//! Platform layer. Everything here is a direct syscall, `/proc` read or framework call:
//! no subprocesses, no sudo. `macos.rs` and `linux.rs` provide the same functions; the
//! types and the agent-environment parsing below are shared.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
compile_error!("rootop supports macOS and Linux");

use std::ffi::CString;

#[derive(Clone, Copy, Default)]
pub struct Rusage {
    /// user+system CPU time, in units of `timebase()` (numer/denom → ns)
    pub cpu_abs: u64,
    /// memory attributed to the process (macOS: phys footprint, Linux: resident set)
    pub footprint: u64,
    pub disk_r: u64,
    pub disk_w: u64,
    /// process start, in a platform unit; only compared for equality (pid reuse detection)
    pub start_abs: u64,
}

pub struct BsdInfo {
    pub ppid: i32,
    pub start_sec: u64,
    pub comm: String,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Mem {
    pub total: u64,
    pub app: u64,
    pub wired: u64,
    pub compressed: u64,
    pub cached: u64,
    pub free: u64,
    pub swap_used: u64,
    pub pressure: u8, // 0 ok, 1 warn, 2 critical
    /// Cumulative since boot (monotonic); diff between ticks for a rate.
    pub swapin_bytes: u64,
    pub swapout_bytes: u64,
    /// pages compressed (macOS compressor, Linux zswap), cumulative count
    pub compressions: u64,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Fs {
    pub total: u64,
    pub free: u64,
}

/// Capacity of the volume holding `path`; falls back to the home volume when `path` does not
/// exist (e.g. the macOS data volume path on Linux).
pub fn statfs(path: &str) -> Fs {
    fn one(p: &str) -> Option<Fs> {
        let c = CString::new(p).ok()?;
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
            return None;
        }
        let f = s.f_frsize as u64;
        Some(Fs { total: s.f_blocks as u64 * f, free: s.f_bavail as u64 * f })
    }
    one(path).or_else(|| one(&home())).unwrap_or_default()
}

pub fn home() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/".into())
}

// ---------------------------------------------------------------- agent attribution

/// Which AI coding agent session started a process, read from its inherited environment.
/// Agents export their session to every child (shells, scripts, training jobs), so this
/// works even when the process tree is broken (jobs re-parented under an app helper or init).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentTag {
    pub kind: String,    // e.g. "claude-code"
    pub session: String, // agent session id
    pub agent_pid: i32,  // the agent's own pid, 0 if unknown
}

impl AgentTag {
    pub fn short(&self) -> &str {
        let n = self.session.char_indices().nth(6).map(|(i, _)| i).unwrap_or(self.session.len());
        &self.session[..n]
    }
}

/// Environment keys that mark an agent session. Only these are ever looked at; everything
/// else in the environment (tokens, emails, paths) is skipped without being copied.
/// `session`: the key whose value is the session id. `pid`: optional key with the agent's pid.
/// `kind`: the label shown when no `AI_AGENT` value names the agent.
pub struct Marker {
    pub session: String,
    pub pid: Option<String>,
    pub kind: String,
}

/// Built-in markers; more can be added with `[[agent]]` in the config.
pub fn builtin_markers() -> Vec<Marker> {
    vec![Marker { session: "CLAUDE_CODE_SESSION_ID".into(), pid: Some("CLAUDE_PID".into()), kind: "claude-code".into() }]
}

static MARKERS: std::sync::OnceLock<Vec<Marker>> = std::sync::OnceLock::new();

/// Install the markers (built-ins plus config) once at startup.
pub fn set_markers(extra: Vec<Marker>) {
    let mut m = builtin_markers();
    m.extend(extra);
    let _ = MARKERS.set(m);
}

fn markers() -> &'static [Marker] {
    MARKERS.get_or_init(builtin_markers)
}

/// Find an agent tag in a sequence of `KEY=value` environment entries.
/// `AI_AGENT` (a cross-agent convention, e.g. `claude-code_2-1-0_agent`) names the agent when present.
pub fn parse_env<'a>(entries: impl Iterator<Item = &'a [u8]>, markers: &[Marker]) -> Option<AgentTag> {
    let mut found: Vec<(usize, String)> = vec![]; // (marker index, session)
    let mut pids: Vec<(usize, i32)> = vec![];
    let mut ai_agent = None;
    let val = |e: &'a [u8], k: &str| -> Option<&'a [u8]> {
        let kb = k.as_bytes();
        (e.len() > kb.len() && e.starts_with(kb) && e[kb.len()] == b'=').then(|| &e[kb.len() + 1..])
    };
    for e in entries {
        if let Some(v) = val(e, "AI_AGENT") {
            let v = String::from_utf8_lossy(v);
            ai_agent = Some(v.split('_').next().unwrap_or(&v).to_string());
            continue;
        }
        for (i, m) in markers.iter().enumerate() {
            if let Some(v) = val(e, &m.session).filter(|v| !v.is_empty()) {
                found.push((i, String::from_utf8_lossy(v).into_owned()));
            } else if let Some(v) = m.pid.as_deref().and_then(|k| val(e, k)) {
                pids.push((i, std::str::from_utf8(v).ok().and_then(|s| s.parse().ok()).unwrap_or(0)));
            }
        }
    }
    let (i, session) = found.into_iter().min_by_key(|(i, _)| *i)?;
    let agent_pid = pids.iter().find(|(j, _)| *j == i).map(|(_, p)| *p).unwrap_or(0);
    let kind = ai_agent.filter(|k| !k.is_empty()).unwrap_or_else(|| markers[i].kind.clone());
    Some(AgentTag { kind, session, agent_pid })
}

/// Split a NUL-separated block into entries (stops at an empty entry).
#[cfg(any(target_os = "linux", test))]
fn nul_split(b: &[u8]) -> impl Iterator<Item = &[u8]> {
    b.split(|c| *c == 0).take_while(|e| !e.is_empty())
}

/// Parse a macOS KERN_PROCARGS2 buffer: `argc | exec path | NULs | argv[argc] | env…`.
/// Returns argv (at most 16 entries) and the agent tag, if the environment carries one.
#[cfg(any(target_os = "macos", test))]
pub fn parse_procargs(buf: &[u8]) -> (Vec<String>, Option<AgentTag>) {
    parse_procargs_with(buf, markers())
}

#[cfg(any(target_os = "macos", test))]
fn parse_procargs_with(buf: &[u8], markers: &[Marker]) -> (Vec<String>, Option<AgentTag>) {
    if buf.len() < 4 {
        return (vec![], None);
    }
    let argc = i32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]).max(0) as usize;
    let mut i = 4;
    while i < buf.len() && buf[i] != 0 {
        i += 1; // exec path
    }
    while i < buf.len() && buf[i] == 0 {
        i += 1; // padding
    }
    let mut rest = buf[i.min(buf.len())..].split(|c| *c == 0);
    let mut argv = Vec::with_capacity(argc.min(16));
    for _ in 0..argc {
        let Some(a) = rest.next() else { break };
        if argv.len() < 16 {
            argv.push(String::from_utf8_lossy(a).into_owned());
        }
    }
    let tag = parse_env(rest.take_while(|e| !e.is_empty()), markers);
    (argv, tag)
}

/// Parse Linux `/proc/<pid>/cmdline` and `/proc/<pid>/environ`.
#[cfg(any(target_os = "linux", test))]
pub fn parse_cmdline_environ(cmdline: &[u8], environ: &[u8]) -> (Vec<String>, Option<AgentTag>) {
    let argv = nul_split(cmdline).take(16).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
    (argv, parse_env(nul_split(environ), markers()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn procargs(argv: &[&str], env: &[&str]) -> Vec<u8> {
        let mut b = (argv.len() as i32).to_ne_bytes().to_vec();
        b.extend_from_slice(b"/usr/bin/python3\0\0\0");
        for a in argv.iter().chain(env) {
            b.extend_from_slice(a.as_bytes());
            b.push(0);
        }
        b.push(0);
        b
    }

    const ENV: [&str; 6] =
        ["HOME=/home/x", "SECRET_TOKEN=abc", "CLAUDECODE=1", "CLAUDE_CODE_SESSION_ID=0d5e1f2a-9b3c", "CLAUDE_PID=4242", "AI_AGENT=claude-code_2-1-330_agent"];

    #[test]
    fn finds_agent_and_ignores_everything_else() {
        let (argv, tag) = parse_procargs(&procargs(&["python3", "train.py", "--lr", "1e-3"], &ENV));
        assert_eq!(argv, ["python3", "train.py", "--lr", "1e-3"]);
        let t = tag.unwrap();
        assert_eq!((t.kind.as_str(), t.session.as_str(), t.agent_pid, t.short()), ("claude-code", "0d5e1f2a-9b3c", 4242, "0d5e1f"));
    }

    #[test]
    fn linux_proc_files_parse_the_same() {
        let cmd = b"python3\0train.py\0";
        let env: Vec<u8> = ENV.iter().flat_map(|e| e.bytes().chain([0])).collect();
        let (argv, tag) = parse_cmdline_environ(cmd, &env);
        assert_eq!(argv, ["python3", "train.py"]);
        assert_eq!(tag.unwrap().agent_pid, 4242);
    }

    #[test]
    fn no_session_means_no_tag() {
        let (argv, tag) = parse_procargs(&procargs(&["zsh"], &["CLAUDECODE=1", "TERM=xterm"]));
        assert_eq!(argv, ["zsh"]);
        assert!(tag.is_none());
    }

    #[test]
    fn prefix_keys_do_not_match() {
        // CLAUDE_CODE_SESSION_ID_OLD must not be read as CLAUDE_CODE_SESSION_ID
        let env: &[&[u8]] = &[b"CLAUDE_CODE_SESSION_ID_OLD=x"];
        assert!(parse_env(env.iter().copied(), &builtin_markers()).is_none());
    }

    #[test]
    fn custom_markers() {
        let m = vec![Marker { session: "MY_AGENT_RUN".into(), pid: None, kind: "my-agent".into() }];
        let env: &[&[u8]] = &[b"PATH=/bin", b"MY_AGENT_RUN=abcdef123"];
        let t = parse_env(env.iter().copied(), &m).unwrap();
        assert_eq!((t.kind.as_str(), t.short(), t.agent_pid), ("my-agent", "abcdef", 0));
    }

    #[test]
    fn survives_garbage() {
        assert_eq!(parse_procargs(&[]), (vec![], None));
        assert_eq!(parse_procargs(&[255, 255, 255, 127, b'x']).1, None);
        let mut b = procargs(&["a", "b"], &[]);
        b.truncate(b.len() - 3);
        let _ = parse_procargs(&b);
        let _ = parse_cmdline_environ(&[0, 0, 1], &[b'=', 0]);
    }
}
