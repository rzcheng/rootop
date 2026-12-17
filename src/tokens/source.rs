//! The pluggable source interface: one small module per coding agent.
//!
//! A source says where its logs live, which files to read and how a file is written
//! (append-only lines, or a whole JSON document rewritten on each update), and turns a line or
//! document into usage rows. Everything else (finding files, tailing, de-duplication, pacing,
//! the cache, the summary) is shared. See docs/tokens.md, "Adding an agent".
//!
//! Privacy: sources parse only counters, model, working directory, timestamps and ids. Message
//! text is never kept, logged or cached.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Token counters for one response, split so nothing is counted twice:
/// `input` excludes cache reads and cache writes; `output` includes reasoning.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write_5m: u64,
    pub cache_write_1h: u64,
}

impl Usage {
    /// The headline number: tokens of actual work (cache reads excluded, they dominate raw volume).
    pub fn work(&self) -> u64 {
        self.input + self.output + self.cache_write_5m + self.cache_write_1h
    }
    pub fn add(&mut self, o: &Usage) {
        self.input += o.input;
        self.output += o.output;
        self.cache_read += o.cache_read;
        self.cache_write_5m += o.cache_write_5m;
        self.cache_write_1h += o.cache_write_1h;
    }
    /// Per-field max of self and o; returns what grew (for merging streamed duplicates).
    pub fn max_delta(&mut self, o: &Usage) -> Usage {
        let d = |a: &mut u64, b: u64| -> u64 {
            let g = b.saturating_sub(*a);
            *a = (*a).max(b);
            g
        };
        Usage {
            input: d(&mut self.input, o.input),
            output: d(&mut self.output, o.output),
            cache_read: d(&mut self.cache_read, o.cache_read),
            cache_write_5m: d(&mut self.cache_write_5m, o.cache_write_5m),
            cache_write_1h: d(&mut self.cache_write_1h, o.cache_write_1h),
        }
    }
    pub fn is_zero(&self) -> bool {
        *self == Usage::default()
    }
}

/// One counted response.
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub ts: f64,
    /// stable id of the response (used to drop streamed duplicates); 0 = none
    pub key: u64,
    pub model: String,
    pub cwd: String,
    pub session: String,
    pub usage: Usage,
    /// tool calls in this line by kind ([`TOOL_KINDS`]); names only, never their inputs
    pub tools: [u8; 6],
    /// the context window the agent's own log states (Codex); 0 = unknown (see [`context_window`])
    pub window: u64,
    /// a ChatGPT work chat (the ChatGPT app runs its work chats through a bundled Codex, which
    /// writes Codex logs): counted under the "chatgpt" agent instead of the file's own
    pub chat: bool,
}

/// Tool-call kinds counted per session: what the agent spent its turns on.
pub const TOOL_KINDS: [&str; 6] = ["read", "edit", "run", "web", "agents", "other"];

/// Index into [`TOOL_KINDS`] of a tool, by name.
pub fn tool_kind(name: &str) -> usize {
    use super::state::Activity::*;
    match super::state::activity_of(name) {
        Some(Reading) => 0,
        Some(Writing) => 1,
        Some(Running) => 2,
        Some(Web) => 3,
        Some(Delegating) => 4,
        _ => 5,
    }
}

/// The context window of a model (tokens), for the context-fill gauge; 0 = unknown. The Claude 5
/// family, Opus 4.6+ and Sonnet 4.6 have 1M; older Claude models 200k; Gemini 2.5 1M. Codex logs
/// its own window, which wins over this table.
pub fn context_window(model: &str) -> u64 {
    let m = model.strip_prefix("claude-").unwrap_or(model);
    if m.contains("[1m]") {
        return 1_000_000;
    }
    let one_m = ["fable", "mythos", "opus-5", "sonnet-5", "haiku-5", "opus-4-6", "opus-4-7", "opus-4-8", "sonnet-4-6"];
    if one_m.iter().any(|p| m.starts_with(p)) {
        return 1_000_000;
    }
    if ["opus", "sonnet", "haiku", "3-"].iter().any(|p| m.starts_with(p)) {
        return 200_000;
    }
    if m.starts_with("gemini-2") || m.starts_with("gemini-3") {
        return 1_048_576;
    }
    0
}

/// Parser state carried across reads of one file (persisted in the cache, so tailing can resume
/// mid-file): values announced once near the top of a log and needed by later lines.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ctx {
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub session: String,
    #[serde(default)]
    pub last_total: u64,
    /// Codex: this log is a ChatGPT work chat (its `session_meta` names the ChatGPT app)
    #[serde(default)]
    pub chat: bool,
    /// v2: the session's live state (Claude Code), from the lines read so far
    #[serde(default)]
    pub tail: super::state::Tail,
    /// set by the reader before each line: the file was written recently (worth parsing the state)
    #[serde(skip)]
    pub live: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    /// append-only JSONL: read new complete lines from a byte offset
    Lines,
    /// one JSON document rewritten whole on every update: re-read on change, size-capped
    Whole,
}

pub trait Source: Send {
    /// short agent name shown in the UI ("claude", "codex", "gemini")
    fn name(&self) -> &'static str;
    /// folders to search (absolute). Missing folders cost nothing: the agent isn't installed.
    fn dirs(&self) -> Vec<String>;
    /// should this file be read?
    fn wants(&self, path: &Path) -> bool;
    fn layout(&self) -> Layout;
    /// identity of a file across moves (e.g. Codex archives sessions by moving them); default: the path
    fn file_key(&self, path: &Path) -> String {
        path.to_string_lossy().into_owned()
    }
    /// Lines: turn one line into rows (most lines give none). Prefilter cheaply before parsing.
    fn line(&self, _line: &str, _ctx: &mut Ctx, _out: &mut Vec<Row>) {}
    /// Whole: turn the document into rows; `roots` and `ctx` help map it to a project.
    fn whole(&self, _doc: &[u8], _path: &Path, _ctx: &mut Ctx, _out: &mut Vec<Row>) {}
}

/// The folders an agent may keep its logs in, each once, in this order: those `var` names (a
/// list split by commas, as `CLAUDE_CONFIG_DIR` may be; `~/` is the home folder), then `homes`.
/// Each gives its `subs` (where the logs are inside it). Two names for one folder (a link, a
/// trailing slash) count once, so no log is read twice.
pub fn log_dirs(home: &str, var: Option<&str>, homes: &[String], subs: &[&str]) -> Vec<String> {
    let named = var.unwrap_or("").split(',').map(str::trim).filter(|s| !s.is_empty());
    let named = named.map(|s| s.strip_prefix("~/").map_or_else(|| s.to_string(), |r| format!("{home}/{r}")));
    let mut seen: Vec<std::path::PathBuf> = vec![];
    let mut out = vec![];
    for base in named.chain(homes.iter().cloned()) {
        let base = base.trim_end_matches('/').to_string();
        if base.is_empty() || !base.starts_with('/') {
            continue; // (a relative path would depend on where rootop was started)
        }
        let id = std::fs::canonicalize(&base).unwrap_or_else(|_| base.clone().into());
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        out.extend(subs.iter().map(|s| format!("{base}/{s}")));
    }
    out
}

/// Where Claude Code writes its logs: `CLAUDE_CONFIG_DIR`, the XDG config folder (newer Claude
/// Code on Linux), `~/.claude`.
pub fn claude_dirs(home: &str, env: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let xdg = env("XDG_CONFIG_HOME").filter(|x| x.starts_with('/')).unwrap_or_else(|| format!("{home}/.config"));
    log_dirs(home, env("CLAUDE_CONFIG_DIR").as_deref(), &[format!("{xdg}/claude"), format!("{home}/.claude")], &["projects"])
}

/// Where Codex writes its logs: `CODEX_HOME`, and `~/.codex` too (the ChatGPT and Codex apps may
/// not see a `CODEX_HOME` set in the shell).
pub fn codex_dirs(home: &str, env: impl Fn(&str) -> Option<String>) -> Vec<String> {
    log_dirs(home, env("CODEX_HOME").as_deref(), &[format!("{home}/.codex")], &["sessions", "archived_sessions"])
}

/// The environment, for the two above.
pub fn env(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

/// All sources that ship with rootop. Add a new agent here.
pub fn all(home: &str, roots: &[String]) -> Vec<Box<dyn Source>> {
    vec![
        Box::new(super::claude::Claude { home: home.into() }),
        Box::new(super::codex::Codex { home: home.into() }),
        Box::new(super::gemini::Gemini::new(home, roots)),
        // no folders of its own: rows from the Codex logs of ChatGPT work chats are counted here
        Box::new(super::codex::Chat),
    ]
}

/// A short, readable model name for the UI ("claude-opus-4-1-20250805" → "opus-4.1").
pub fn short_model(m: &str) -> String {
    let m = m.strip_prefix("claude-").unwrap_or(m);
    // drop a trailing date stamp
    let parts: Vec<&str> = m.split('-').collect();
    let parts: Vec<&str> = parts.into_iter().filter(|p| !(p.len() == 8 && p.chars().all(|c| c.is_ascii_digit()))).collect();
    // claude family: name then version digits → "opus-4.1"
    if let Some(fam) = parts.first().filter(|f| ["opus", "sonnet", "haiku", "fable"].contains(f)) {
        let ver: Vec<&str> = parts[1..].iter().copied().filter(|p| p.chars().all(|c| c.is_ascii_digit())).collect();
        return if ver.is_empty() { fam.to_string() } else { format!("{fam}-{}", ver.join(".")) };
    }
    // older "claude-3-5-sonnet" order
    if let Some(i) = parts.iter().position(|p| ["opus", "sonnet", "haiku"].contains(p)) {
        let ver: Vec<&str> = parts[..i].iter().copied().filter(|p| p.chars().all(|c| c.is_ascii_digit())).collect();
        return if ver.is_empty() { parts[i].to_string() } else { format!("{}-{}", parts[i], ver.join(".")) };
    }
    parts.join("-")
}

/// The model family used for the compact split ("opus", "sonnet", "gpt-5", "gemini-pro" …).
pub fn family(m: &str) -> String {
    let s = short_model(m);
    for f in ["opus", "sonnet", "haiku", "fable"] {
        if s.starts_with(f) {
            return f.into();
        }
    }
    if let Some(r) = s.strip_prefix("gemini-") {
        // gemini-2.5-pro → gemini-pro
        let tail: Vec<&str> = r.split('-').filter(|p| !p.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)).collect();
        return if tail.is_empty() { "gemini".into() } else { format!("gemini-{}", tail.join("-")) };
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!(short_model("claude-opus-4-1-20250805"), "opus-4.1");
        assert_eq!(short_model("claude-3-5-sonnet-20241022"), "sonnet-3.5");
        assert_eq!(short_model("gpt-5-codex"), "gpt-5-codex");
        assert_eq!(family("claude-sonnet-4-5"), "sonnet");
        assert_eq!(family("gemini-2.5-pro"), "gemini-pro");
    }
    #[test]
    fn windows_and_tools() {
        assert_eq!(context_window("claude-opus-5-5"), 1_000_000);
        assert_eq!(context_window("claude-sonnet-4-5-20250929"), 200_000);
        assert_eq!(context_window("claude-haiku-4-5"), 200_000);
        assert_eq!(context_window("gpt-5-codex"), 0);
        assert_eq!(TOOL_KINDS[tool_kind("Grep")], "read");
        assert_eq!(TOOL_KINDS[tool_kind("Task")], "agents");
        assert_eq!(TOOL_KINDS[tool_kind("mcp__x__y")], "other");
    }
    /// Logs kept where the agent was told to keep them are found: `CLAUDE_CONFIG_DIR` (one or a
    /// list), the XDG folder, `CODEX_HOME`, and the default folders after them; a folder reached
    /// by two names is read once.
    #[test]
    fn log_folders() {
        let tmp = std::env::temp_dir().join(format!("rootop-logdirs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let home = tmp.to_string_lossy().to_string();
        for d in [".claude", "work-claude", ".codex", "codex-b"] {
            std::fs::create_dir_all(tmp.join(d)).unwrap();
        }
        std::os::unix::fs::symlink(tmp.join(".claude"), tmp.join("same-claude")).unwrap();
        let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|p| p.0 == k).map(|p| p.1.to_string());
        let rel = |v: Vec<String>| v.into_iter().map(|d| d.replacen(&home, "~", 1)).collect::<Vec<_>>();
        // nothing set: the XDG folder, then ~/.claude
        assert_eq!(rel(claude_dirs(&home, env(&[]))), ["~/.config/claude/projects", "~/.claude/projects"]);
        // a folder of its own, a list, `~/`; a link to ~/.claude and a trailing slash count once
        let set = env(&[("CLAUDE_CONFIG_DIR", "~/work-claude, ~/same-claude/,,relative")]);
        assert_eq!(rel(claude_dirs(&home, set)), ["~/work-claude/projects", "~/same-claude/projects", "~/.config/claude/projects"]);
        let set = env(&[("XDG_CONFIG_HOME", "/x/cfg")]);
        assert_eq!(rel(claude_dirs(&home, set))[0], "/x/cfg/claude/projects");
        // Codex: CODEX_HOME first, ~/.codex as well
        let set = env(&[("CODEX_HOME", "~/codex-b")]);
        assert_eq!(rel(codex_dirs(&home, set)), ["~/codex-b/sessions", "~/codex-b/archived_sessions", "~/.codex/sessions", "~/.codex/archived_sessions"]);
        let set = env(&[("CODEX_HOME", "~/.codex/")]);
        assert_eq!(rel(codex_dirs(&home, set)), ["~/.codex/sessions", "~/.codex/archived_sessions"]);
        let _ = std::fs::remove_dir_all(&tmp);
    }
    #[test]
    fn max_merge() {
        let mut a = Usage { input: 5, output: 10, ..Default::default() };
        let d = a.max_delta(&Usage { input: 5, output: 14, ..Default::default() });
        assert_eq!(d.output, 4);
        assert_eq!(d.input, 0);
        assert_eq!(a.output, 14);
    }
}
