//! What a live session is about: its title, the call it waits on, its git branch, its last
//! message and whether its last turn failed. For the Rootworks board.
//!
//! The reader never keeps message text (see `state.rs`). This is the one exception, and it is
//! kept narrow: a few short strings per *present* session, read on demand from the head and tail
//! of the session's own log, held in memory only (never written to the cache), and dropped when
//! the session leaves. Each string is one line, at most [`MAX`] characters.
//!
//! Cost: a file is peeked only when it grew, at most every [`EVERY_S`]; a peek reads the last
//! [`TAIL`] bytes, parsing only the lines it needs, newest first, and stops once it has
//! everything. A title the tail does not have is looked for once from the start, up to the first
//! typed prompt (at most [`HEAD`] bytes), and then kept ([`Seen`]).
//!
//! Codex keeps its threads' names beside its logs, in `session_index.jsonl` ([`Names`]); a
//! sub-agent's log opens with the name of its task.

use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Read, Seek, SeekFrom};
use std::sync::Arc;

/// Longest kept string, in characters.
pub const MAX: usize = 96;
/// Bytes read from the end of a log.
pub const TAIL: u64 = 192 << 10;
/// Most bytes read from the start of a log, for its title or first prompt. (The instructions
/// before a Codex log's first prompt alone take 100 to 200 KB, and a pasted picture more.)
pub const HEAD: u64 = 1 << 20;
/// A growing file is peeked at most this often.
pub const EVERY_S: f64 = 2.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Peek {
    /// the session's title, else its first prompt
    pub title: Option<String>,
    /// the newest tool call still without a result: `run cargo test`, `edit board.rs`, …
    pub ask: Option<String>,
    pub branch: Option<String>,
    /// the first line of the newest assistant text
    pub last_msg: Option<String>,
    /// the newest turn ended in an API error
    pub fail: Option<Fail>,
    /// its steps, files, to-dos: for its own page (see `story.rs`)
    pub story: Option<Arc<super::story::Story>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// rate-limited; when it resets, if the message says ("3pm")
    Limited(Option<String>),
    /// another API error, at this time (unix secs)
    Error(f64),
}

/// What the last peek at a log found: its size then, and the peek. What was at its start is there
/// still.
pub type Seen<'a> = Option<(u64, &'a Peek)>;

/// The title from the start of a log: the one known from the last peek, else `find`'s first
/// answer over its lines. Not looked for again once the whole head has been read in vain.
fn head_title(path: &str, seen: Seen, find: impl Fn(&str) -> Option<String>) -> Option<String> {
    if let Some((size, p)) = seen
        && (p.title.is_some() || size >= HEAD)
    {
        return p.title.clone();
    }
    let mut r = std::io::BufReader::with_capacity(64 << 10, std::fs::File::open(path).ok()?.take(HEAD));
    let mut raw = vec![];
    while r.read_until(b'\n', &mut raw).ok()? > 0 {
        if let Some(t) = std::str::from_utf8(&raw).ok().and_then(&find) {
            return Some(t);
        }
        raw.clear();
    }
    None
}

/// One line, whitespace collapsed, cut to `n` characters with an ellipsis.
pub fn one_line(s: &str, n: usize) -> String {
    let out = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.chars().count() <= n {
        return out;
    }
    let mut cut: String = out.chars().take(n.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

/// The text up to its first line break (a title or a message's opening line).
fn first_line(s: &str) -> &str {
    s.trim().lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim()
}

fn base(p: &str) -> &str {
    p.trim_end_matches('/').rsplit('/').next().unwrap_or(p)
}

/// A tool call as the board says it: a verb and the short input.
pub fn describe(name: &str, input: &Value) -> String {
    let s = |k: &str| input.get(k).and_then(|v| v.as_str()).unwrap_or("");
    let cut = |x: &str| one_line(first_line(x), 60);
    let joined = |verb: &str, what: String| if what.is_empty() { verb.to_string() } else { format!("{verb} {what}") };
    match name {
        "Bash" | "shell" | "exec_command" | "local_shell" => {
            let cmd = match input.get("command").or_else(|| input.get("cmd")) {
                Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(" "),
                Some(Value::String(c)) => c.clone(),
                _ => String::new(),
            };
            joined("run", cut(&cmd))
        }
        "Edit" | "MultiEdit" => joined("edit", base(s("file_path")).to_string()),
        "Write" => joined("write", base(s("file_path")).to_string()),
        "NotebookEdit" => joined("edit", base(s("notebook_path")).to_string()),
        "Read" => joined("read", base(s("file_path")).to_string()),
        "Glob" | "Grep" => joined("search", cut(s("pattern"))),
        "WebFetch" => {
            let u = s("url");
            let host = u.split("://").nth(1).unwrap_or(u).split('/').next().unwrap_or("");
            joined("fetch", host.to_string())
        }
        "WebSearch" => joined("search the web for", cut(s("query"))),
        "AskUserQuestion" => {
            let q = input.pointer("/questions/0/question").and_then(|v| v.as_str()).unwrap_or("");
            joined("asks:", cut(q))
        }
        "ExitPlanMode" => "a plan to approve".into(),
        "apply_patch" => "apply a patch".into(),
        n if n.starts_with("mcp__") => {
            let mut it = n.trim_start_matches("mcp__").splitn(2, "__");
            let (server, tool) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
            let server = server.rsplit(['-', '_']).next().filter(|s| !s.is_empty()).unwrap_or(server);
            if tool.is_empty() { n.to_string() } else { format!("{} ({server})", tool.replace('_', " ")) }
        }
        n => n.to_string(),
    }
}

/// The reset time in a rate-limit message ("… resets 3pm (Europe/…)") if it has one.
fn resets(text: &str) -> Option<String> {
    let i = text.find("resets ")?;
    let rest = &text[i + 7..];
    let end = rest.find(['(', '\n', '·', '.', ',']).unwrap_or(rest.len());
    let t = rest[..end].trim().trim_start_matches("at ").trim();
    (!t.is_empty() && t.chars().count() <= 16).then(|| t.to_string())
}

/// The tail of a file (from the start of its first whole line).
fn read_tail(path: &str, n: u64) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let from = len.saturating_sub(n);
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut b = Vec::with_capacity((len - from) as usize);
    f.take(n).read_to_end(&mut b).ok()?;
    if from > 0 {
        let cut = b.iter().position(|&c| c == b'\n').map_or(b.len(), |i| i + 1);
        b.drain(..cut);
    }
    Some(b)
}

// ---------------------------------------------------------------- Claude Code

#[derive(Deserialize)]
struct CLine {
    #[serde(rename = "type", default)]
    ty: String,
    /// the name you gave it (`custom-title`), or the one Claude Code made up (`ai-title`)
    #[serde(rename = "customTitle", alias = "aiTitle", default)]
    title: Option<String>,
    #[serde(rename = "gitBranch", default)]
    branch: Option<String>,
    #[serde(rename = "isApiErrorMessage", default)]
    api_err: bool,
    #[serde(default)]
    error: Option<Value>,
    #[serde(rename = "isMeta", default)]
    meta: bool,
    #[serde(rename = "isCompactSummary", default)]
    compact: bool,
    #[serde(default)]
    timestamp: String,
    #[serde(default)]
    message: Option<CMsg>,
}
#[derive(Deserialize)]
struct CMsg {
    #[serde(default)]
    content: Value,
}

/// A typed prompt worth naming the session by: not a command echo, a hook note, a caveat or the
/// project's instructions.
fn is_prompt(text: &str) -> bool {
    let t = text.trim_start();
    !t.is_empty() && !["<", "Caveat:", "[Request interrupted", "# AGENTS.md instructions"].iter().any(|p| t.starts_with(p))
}

/// The opening line of the first typed prompt in a message's content (with a `most` above [`MAX`]:
/// all of it, cut at that): a string, or blocks (those that only carry instructions are passed
/// over). Codex lists attached files before the request.
pub(super) fn prompt_of(content: &Value, most: usize) -> Option<String> {
    let texts: Vec<&str> = match content {
        Value::String(s) => vec![s],
        Value::Array(bs) => bs.iter().filter_map(|b| b.get("text")?.as_str()).collect(),
        _ => vec![],
    };
    let t = texts.into_iter().find(|t| is_prompt(t))?;
    let t = t.split_once("\n## My request:\n").map_or(t, |s| s.1);
    Some(one_line(if most > MAX { t } else { first_line(t) }, most)).filter(|t| !t.is_empty())
}

/// The session's title or first real prompt, if this line of a Claude log is one.
fn claude_first_prompt(line: &str) -> Option<String> {
    if let Some(t) = claude_title(line, YOURS).or_else(|| claude_title(line, MADE_UP)) {
        return Some(t);
    }
    if !line.contains("\"type\":\"user\"") {
        return None;
    }
    let l = serde_json::from_str::<CLine>(line).ok().filter(|l| !l.meta && !l.compact)?;
    prompt_of(&l.message?.content, MAX)
}

const YOURS: &str = "\"type\":\"custom-title\"";
const MADE_UP: &str = "\"type\":\"ai-title\"";

fn claude_title(line: &str, ty: &str) -> Option<String> {
    if !line.contains(ty) {
        return None;
    }
    let l = serde_json::from_str::<CLine>(line).ok()?;
    l.title.map(|t| one_line(first_line(&t), MAX)).filter(|t| !t.is_empty())
}

/// Peek at a Claude Code transcript.
pub fn claude(path: &str, seen: Seen) -> Peek {
    let mut p = Peek::default();
    let Some(tail) = read_tail(path, TAIL) else { return p };
    // (yours wins over the made-up one, whichever is newer)
    let mut made_up = None;
    // newest first; what is found first is the newest of its kind
    let mut results: HashSet<String> = HashSet::new();
    let (mut seen_call, mut seen_assistant) = (false, false);
    for raw in tail.rsplit(|&c| c == b'\n') {
        if p.title.is_some() && p.branch.is_some() && p.last_msg.is_some() && seen_call && seen_assistant {
            break;
        }
        let Ok(line) = std::str::from_utf8(raw) else { continue };
        if line.is_empty() {
            continue;
        }
        if p.title.is_none()
            && let Some(t) = claude_title(line, YOURS)
        {
            p.title = Some(t);
            continue;
        }
        if made_up.is_none() {
            made_up = claude_title(line, MADE_UP);
        }
        let user = line.contains("\"type\":\"user\"");
        let assistant = !user && line.contains("\"type\":\"assistant\"");
        if !user && !assistant {
            continue;
        }
        let Ok(l) = serde_json::from_str::<CLine>(line) else { continue };
        if p.branch.is_none()
            && let Some(b) = l.branch.as_deref().filter(|b| !b.is_empty() && *b != "HEAD")
        {
            p.branch = Some(one_line(b, MAX));
        }
        let blocks = match l.message.as_ref().map(|m| &m.content) {
            Some(Value::Array(bs)) => bs.as_slice(),
            _ => &[],
        };
        if user {
            for b in blocks {
                if b.get("type").and_then(|t| t.as_str()) == Some("tool_result")
                    && let Some(id) = b.get("tool_use_id").and_then(|v| v.as_str())
                {
                    results.insert(id.to_string());
                }
            }
            continue;
        }
        if l.ty != "assistant" {
            continue;
        }
        let text = blocks.iter().find(|b| b.get("type").and_then(|t| t.as_str()) == Some("text")).and_then(|b| b.get("text")?.as_str());
        if !seen_assistant {
            seen_assistant = true;
            if l.api_err {
                let rate = l.error.as_ref().and_then(|e| e.as_str()) == Some("rate_limit");
                p.fail = Some(if rate { Fail::Limited(text.and_then(resets)) } else { Fail::Error(super::util::iso(&l.timestamp)) });
            }
        }
        if l.api_err {
            continue;
        }
        if !seen_call {
            for b in blocks.iter().rev() {
                if b.get("type").and_then(|t| t.as_str()) != Some("tool_use") {
                    continue;
                }
                seen_call = true;
                let id = b.get("id").and_then(|v| v.as_str()).unwrap_or("");
                if !results.contains(id) {
                    let name = b.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    p.ask = Some(one_line(&describe(name, b.get("input").unwrap_or(&Value::Null)), MAX));
                    break;
                }
            }
        }
        if p.last_msg.is_none()
            && let Some(t) = text.map(first_line).filter(|t| !t.is_empty())
        {
            p.last_msg = Some(one_line(t, MAX));
        }
    }
    p.title = p.title.or(made_up).or_else(|| head_title(path, seen, claude_first_prompt));
    p
}

// ---------------------------------------------------------------- Codex

/// The names Codex gives its threads, from the `session_index.jsonl` beside its logs (a line each
/// time one is named; the last one counts). Read again only when it changed; in memory only.
#[derive(Default)]
pub struct Names {
    stamp: Option<(u64, std::time::SystemTime)>,
    by_id: HashMap<String, String>,
}

impl Names {
    /// Read the index of the Codex folder `log` is in, if it changed.
    pub fn refresh(&mut self, log: &str) {
        let Some(i) = log.rfind("/sessions/").or_else(|| log.rfind("/archived_sessions/")) else { return };
        let path = format!("{}/session_index.jsonl", &log[..i]);
        let stamp = std::fs::metadata(&path).ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
        if stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        self.by_id.clear();
        #[derive(Deserialize)]
        struct Named {
            id: String,
            thread_name: String,
        }
        // (a few hundred bytes a thread: the newest 4 MB are plenty)
        for raw in read_tail(&path, 4 << 20).unwrap_or_default().split(|&c| c == b'\n') {
            if let Ok(n) = serde_json::from_slice::<Named>(raw)
                && !n.thread_name.trim().is_empty()
            {
                self.by_id.insert(n.id, one_line(first_line(&n.thread_name), MAX));
            }
        }
    }
    pub fn of(&self, id: &str) -> Option<&String> {
        self.by_id.get(id)
    }
}

/// The first typed prompt, if this line of a Codex log is one (the environment notes come first,
/// in <tags>).
fn codex_first_prompt(line: &str) -> Option<String> {
    if !line.contains("\"role\":\"user\"") {
        return None;
    }
    let v = serde_json::from_str::<Value>(line).ok()?;
    (*v.get("type")? == "response_item").then(|| prompt_of(v.pointer("/payload/content")?, MAX))?
}

/// Peek at a Codex rollout: the branch from its `session_meta`, the last agent message, the
/// newest call without output, and its title: the thread's `name` when it has one, else its task
/// (a sub-agent's log opens with a copy of its parent's prompts), else the first typed prompt.
pub fn codex(path: &str, name: Option<&String>, seen: Seen) -> Peek {
    let mut p = Peek { title: name.cloned(), ..Default::default() };
    // the first line (session_meta) can be large (it carries the instructions): read it alone
    if let Ok(f) = std::fs::File::open(path) {
        let mut r = std::io::BufReader::new(f.take(1 << 20));
        let mut first = String::new();
        if r.read_line(&mut first).is_ok()
            && let Ok(v) = serde_json::from_str::<Value>(&first)
        {
            p.branch = v.pointer("/payload/git/branch").and_then(|b| b.as_str()).filter(|b| !b.is_empty()).map(|b| one_line(b, MAX));
            // ("/root/fix_the_login_test")
            let task = v.pointer("/payload/source/subagent/thread_spawn/agent_path").and_then(|b| b.as_str()).map(|b| base(b).replace('_', " "));
            p.title = p.title.or(task.filter(|t| !t.trim().is_empty()).map(|t| one_line(&capital(&t), MAX)));
        }
    }
    let Some(tail) = read_tail(path, TAIL) else { return p };
    let mut outputs: HashSet<String> = HashSet::new();
    let mut seen_call = false;
    for raw in tail.rsplit(|&c| c == b'\n') {
        if p.last_msg.is_some() && seen_call {
            break;
        }
        let Ok(line) = std::str::from_utf8(raw) else { continue };
        if !line.contains("\"response_item\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let Some(pl) = v.get("payload") else { continue };
        let ty = pl.get("type").and_then(|t| t.as_str()).unwrap_or("");
        let call_id = pl.get("call_id").and_then(|t| t.as_str()).unwrap_or("");
        match ty {
            "function_call_output" | "custom_tool_call_output" => {
                outputs.insert(call_id.to_string());
            }
            "function_call" | "custom_tool_call" if !seen_call => {
                seen_call = true;
                if !outputs.contains(call_id) {
                    let name = pl.get("name").and_then(|t| t.as_str()).unwrap_or("");
                    // function_call arguments are a JSON string; custom calls carry raw input
                    let input = match pl.get("arguments").and_then(|a| a.as_str()) {
                        Some(a) => serde_json::from_str::<Value>(a).unwrap_or(Value::Null),
                        None => Value::Null,
                    };
                    p.ask = Some(one_line(&describe(name, &input), MAX));
                }
            }
            "message" if p.last_msg.is_none() && pl.get("role").and_then(|r| r.as_str()) == Some("assistant") => {
                let text = pl.get("content").and_then(|c| c.as_array()).and_then(|bs| bs.iter().find_map(|b| b.get("text")?.as_str()));
                p.last_msg = text.map(first_line).filter(|t| !t.is_empty()).map(|t| one_line(t, MAX));
            }
            _ => {}
        }
    }
    p.title = p.title.or_else(|| head_title(path, seen, codex_first_prompt));
    p
}

/// With its first letter in upper case.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

// ---------------------------------------------------------------- Gemini CLI

/// Peek at a Gemini chat (one JSON document, written whole each time): its first typed prompt.
pub fn gemini(path: &str, seen: Seen) -> Peek {
    #[derive(Deserialize)]
    struct Doc {
        #[serde(default)]
        messages: Vec<Msg>,
    }
    #[derive(Deserialize)]
    struct Msg {
        #[serde(rename = "type", default)]
        ty: String,
        #[serde(default)]
        content: Value,
    }
    if let Some((_, p)) = seen.filter(|s| s.1.title.is_some()) {
        return p.clone();
    }
    let doc = std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<Doc>(&b).ok());
    Peek { title: doc.and_then(|d| d.messages.iter().filter(|m| m.ty == "user").find_map(|m| prompt_of(&m.content, MAX))), ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tmp(name: &str, lines: &[String]) -> String {
        let p = std::env::temp_dir().join(format!("rootop-peek-{}-{name}.jsonl", std::process::id()));
        std::fs::write(&p, lines.join("\n") + "\n").unwrap();
        p.to_string_lossy().into_owned()
    }
    fn user(text: &str) -> String {
        json!({"type":"user","timestamp":"2026-01-02T03:04:05.000Z","sessionId":"s1","gitBranch":"main","message":{"role":"user","content":text}}).to_string()
    }
    fn said(text: &str, branch: &str) -> String {
        json!({"type":"assistant","timestamp":"2026-01-02T03:04:06.000Z","sessionId":"s1","gitBranch":branch,"message":{"content":[{"type":"text","text":text}]}}).to_string()
    }
    fn call(id: &str, name: &str, input: Value) -> String {
        json!({"type":"assistant","timestamp":"2026-01-02T03:04:07.000Z","sessionId":"s1","gitBranch":"feat/x","message":{"content":[{"type":"tool_use","id":id,"name":name,"input":input}]}}).to_string()
    }
    fn result(id: &str) -> String {
        json!({"type":"user","timestamp":"2026-01-02T03:04:08.000Z","sessionId":"s1","message":{"content":[{"type":"tool_result","tool_use_id":id,"content":"ok"}]}}).to_string()
    }

    #[test]
    fn lines_are_cut_cleanly() {
        assert_eq!(one_line("  fix   the\n login  bug ", 40), "fix the login bug");
        assert_eq!(one_line("abcdefghij", 5), "abcd…");
        assert_eq!(one_line("ab cd", 5), "ab cd");
        assert_eq!(one_line("ab cdef", 5), "ab c…");
        assert_eq!(one_line("日本語のテキスト", 4).chars().count(), 4);
    }

    #[test]
    fn calls_are_described_briefly() {
        assert_eq!(describe("Bash", &json!({"command":"cargo test --release\necho done"})), "run cargo test --release");
        assert_eq!(describe("Edit", &json!({"file_path":"/h/code/web-app/src/board.rs"})), "edit board.rs");
        assert_eq!(describe("WebFetch", &json!({"url":"https://example.com/a/b"})), "fetch example.com");
        assert_eq!(describe("AskUserQuestion", &json!({"questions":[{"question":"Which layout?"}]})), "asks: Which layout?");
        assert_eq!(describe("mcp__demo-lab__list_items", &json!({})), "list items (lab)");
        assert_eq!(describe("shell", &json!({"command":["bash","-lc","ls"]})), "run bash -lc ls");
        assert_eq!(resets("You've hit your limit · resets 3pm (UTC)").as_deref(), Some("3pm"));
    }

    #[test]
    fn claude_title_ask_branch_and_last_message() {
        let p = tmp(
            "c1",
            &[
                user("<command-name>/clear</command-name>"),
                user("Fix the flaky login test\nand tidy up"),
                said("Looking at the test now.", "main"),
                call("t1", "Read", json!({"file_path":"/h/code/web-app/login.rs"})),
                result("t1"),
                said("Found it: a race on the session cookie.\nMore detail.", "fix/login"),
                call("t2", "Bash", json!({"command":"cargo test login"})),
            ],
        );
        let k = claude(&p, None);
        assert_eq!(k.title.as_deref(), Some("Fix the flaky login test"));
        assert_eq!(k.ask.as_deref(), Some("run cargo test login"));
        assert_eq!(k.branch.as_deref(), Some("feat/x"));
        assert_eq!(k.last_msg.as_deref(), Some("Found it: a race on the session cookie."));
        assert_eq!(k.fail, None);
        // once the call has its result, nothing is asked
        let mut lines: Vec<String> = std::fs::read_to_string(&p).unwrap().lines().map(String::from).collect();
        lines.push(result("t2"));
        lines.push(json!({"type":"custom-title","customTitle":"Login test fix","sessionId":"s1"}).to_string());
        let p = tmp("c2", &lines);
        let k = claude(&p, None);
        assert_eq!(k.ask, None);
        assert_eq!(k.title.as_deref(), Some("Login test fix"));
    }

    #[test]
    fn claude_failures() {
        let limit = json!({"type":"assistant","timestamp":"2026-01-02T03:05:00.000Z","sessionId":"s1","isApiErrorMessage":true,"error":"rate_limit","message":{"content":[{"type":"text","text":"Limit reached · resets 4pm"}]}}).to_string();
        let k = claude(&tmp("f1", &[user("go"), said("ok", "main"), limit]), None);
        assert_eq!(k.fail, Some(Fail::Limited(Some("4pm".into()))));
        assert_eq!(k.last_msg.as_deref(), Some("ok"), "an error is not the last message");
        let crash = json!({"type":"assistant","timestamp":"2026-01-02T03:05:00.000Z","sessionId":"s1","isApiErrorMessage":true,"error":{"message":"Connection error."},"message":{"content":[{"type":"text","text":"API Error"}]}}).to_string();
        let k = claude(&tmp("f2", &[user("go"), crash]), None);
        assert!(matches!(k.fail, Some(Fail::Error(t)) if t > 0.0));
        // a later good turn clears it
        let k = claude(
            &tmp(
                "f3",
                &[
                    user("go"),
                    json!({"type":"assistant","isApiErrorMessage":true,"error":"rate_limit","message":{"content":[]}}).to_string(),
                    said("back", "main"),
                ],
            ),
            None,
        );
        assert_eq!(k.fail, None);
    }

    #[test]
    fn claude_title_from_the_head_of_a_long_log() {
        let mut lines = vec![user("Build the demo-lab dashboard")];
        let pad = "x".repeat(1000);
        for i in 0..(TAIL as usize / 900) {
            lines.push(said(&format!("step {i} {pad}"), "main"));
        }
        let k = claude(&tmp("h1", &lines), None);
        assert_eq!(k.title.as_deref(), Some("Build the demo-lab dashboard"));
        assert!(k.last_msg.unwrap().starts_with("step "));
    }

    #[test]
    fn codex_branch_prompt_and_pending_call() {
        let lines = [
            json!({"type":"session_meta","payload":{"id":"x","cwd":"/h/code/api-server","git":{"branch":"main","commit_hash":"abc"}}}).to_string(),
            json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>…</environment_context>"}]}}).to_string(),
            json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Add a health endpoint"}]}}).to_string(),
            json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Adding /health now."}]}}).to_string(),
            json!({"type":"response_item","payload":{"type":"function_call","name":"shell","call_id":"c1","arguments":"{\"command\":[\"cargo\",\"build\"]}"}}).to_string(),
        ];
        let k = codex(&tmp("x1", &lines), None, None);
        assert_eq!(k.branch.as_deref(), Some("main"));
        assert_eq!(k.title.as_deref(), Some("Add a health endpoint"));
        assert_eq!(k.last_msg.as_deref(), Some("Adding /health now."));
        assert_eq!(k.ask.as_deref(), Some("run cargo build"));
    }

    /// What names a Codex thread: its own name in the index beside the logs, its task (a
    /// sub-agent), or its first typed prompt, however much comes before it.
    #[test]
    fn codex_titles_past_the_instructions() {
        let msg = |role: &str, texts: &[&str]| {
            let blocks: Vec<Value> = texts.iter().map(|t| json!({"type":"input_text","text":t})).collect();
            json!({"type":"response_item","payload":{"type":"message","role":role,"content":blocks}}).to_string()
        };
        let meta = |source: Value| json!({"type":"session_meta","payload":{"id":"t1","cwd":"/h/code/demo-lab","source":source}}).to_string();
        let long = "instructions ".repeat(12_000);
        let head = [meta(json!("cli")), msg("developer", &[&long]), msg("user", &["# AGENTS.md instructions for /h/code/demo-lab", "<environment_context/>"])];
        let typed = msg("user", &["\n# Files mentioned by the user:\n\n## plot.png\n\n## My request:\nRedraw the loss plot\nin blue"]);
        let mut lines = head.to_vec();
        let k = codex(&tmp("t1", &lines), None, None);
        assert_eq!(k.title, None, "instructions are not a title");
        lines.push(typed.clone());
        let k = codex(&tmp("t2", &lines), None, Some((9, &k)));
        assert_eq!(k.title.as_deref(), Some("Redraw the loss plot"));
        // once known it is not looked for again, and the thread's own name wins over it
        let none = tmp("t3", &head);
        assert_eq!(codex(&none, None, Some((9, &k))).title, k.title);
        assert_eq!(codex(&none, Some(&"Loss plot".into()), Some((9, &k))).title.as_deref(), Some("Loss plot"));
        // a sub-agent: its task, not its parent's prompt
        lines[0] = meta(json!({"subagent":{"thread_spawn":{"parent_thread_id":"t0","agent_path":"/root/check_the_axes"}}}));
        assert_eq!(codex(&tmp("t4", &lines), None, None).title.as_deref(), Some("Check the axes"));
    }

    #[test]
    fn codex_names_follow_the_index() {
        let dir = std::env::temp_dir().join(format!("rootop-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = format!("{}/sessions/2026/01/02/rollout-x.jsonl", dir.display());
        let mut n = Names::default();
        n.refresh(&log);
        assert_eq!(n.of("t1"), None, "no index");
        let line = |id: &str, name: &str| json!({"id":id,"thread_name":name,"updated_at":"2026-01-02T03:04:05Z"}).to_string() + "\n";
        let index = dir.join("session_index.jsonl");
        std::fs::write(&index, line("t1", "Loss plot") + &line("t2", "  ")).unwrap();
        n.refresh(&log);
        assert_eq!((n.of("t1").map(|s| s.as_str()), n.of("t2")), (Some("Loss plot"), None));
        std::fs::write(&index, line("t1", "Loss plot") + &line("t1", "Loss plot in blue")).unwrap();
        n.refresh(&log);
        assert_eq!(n.of("t1").map(|s| s.as_str()), Some("Loss plot in blue"), "renamed");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn claude_titles_yours_made_up_or_kept() {
        let ai = json!({"type":"ai-title","aiTitle":"Tidy the demo-lab plots","sessionId":"s1"}).to_string();
        let yours = json!({"type":"custom-title","customTitle":"Plots","sessionId":"s1"}).to_string();
        let k = claude(&tmp("a1", &[user("go"), ai.clone()]), None);
        assert_eq!(k.title.as_deref(), Some("Tidy the demo-lab plots"));
        assert_eq!(claude(&tmp("a2", &[user("go"), yours, ai]), None).title.as_deref(), Some("Plots"));
        // one that scrolled out of the tail is kept
        assert_eq!(claude(&tmp("a3", &[user("go")]), Some((9, &k))).title, k.title);
    }

    #[test]
    fn gemini_first_prompt() {
        let doc = |content: Value| {
            json!({"sessionId":"g1","messages":[{"id":"i","type":"info","content":"hi"},{"id":"a","type":"user","content":content}]}).to_string()
        };
        for c in [json!("Draw the demo-lab map\nplease"), json!([{"text":"Draw the demo-lab map"}])] {
            assert_eq!(gemini(&tmp("g1", &[doc(c)]), None).title.as_deref(), Some("Draw the demo-lab map"));
        }
    }
}
