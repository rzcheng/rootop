//! The story of a live session, for its own page (the Works, `⏎`): what you asked, each step it
//! took and how long, what it changed, its to-do list, its helpers, and what fills its context.
//!
//! Like the [`super::peek`] it is told beside, it is kept in memory only, for sessions written in
//! the last hour, and every text in it is cut short ([`TEXT`]). It is told from the log as it
//! grows: the first time from its last [`FIRST`] bytes, after that only what was added since, at
//! most as often as the peeks. Everything is bounded: [`BEATS`] steps, [`FILES`] files.
//!
//! **The context's parts** are measured, not guessed: each response says how big its prompt was;
//! what it grew by since the one before is what came in between (the agent's own words, then the
//! tool results and your prompts, shared out by their size in the log).

use super::peek::{capital, one_line, prompt_of};
use super::util::{fnv, iso};
use serde::Deserialize;
use serde::de::{Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};

/// Longest kept text, in characters.
pub const TEXT: usize = 300;
/// Steps kept, the latest.
pub const BEATS: usize = 400;
/// Files and helpers kept, the latest.
pub const FILES: usize = 24;
const HELPERS: usize = 12;
/// Bytes read from the end of a log the first time, and the most read at once later (a log that
/// grew by more is told again from its end).
pub const FIRST: u64 = 3 << 20;

/// One step of the story.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    /// your prompt
    You,
    Says,
    Read,
    Edit,
    Run,
    Web,
    Helper,
    /// any other tool
    Tool,
    /// a question to you, or a plan to approve
    Asks,
    /// its turn ended
    Done,
    /// you stopped it
    Stopped,
    /// the turn ended in an API error
    Failed,
    /// its context was compacted
    Compacted,
}

impl What {
    /// A call to a tool (it has a length, and can fail).
    pub fn tool(self) -> bool {
        matches!(self, What::Read | What::Edit | What::Run | What::Web | What::Helper | What::Tool | What::Asks)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    /// when (unix secs), and when it was over (0: not yet)
    pub at: f64,
    pub end: f64,
    pub what: What,
    pub text: String,
    /// it failed, or you said no
    pub bad: bool,
    id: u64,
}

impl Beat {
    pub fn new(at: f64, end: f64, what: What, text: &str) -> Beat {
        Beat { at, end, what, text: one_line(text, TEXT), bad: false, id: 0 }
    }
    pub fn open(&self) -> bool {
        self.what.tool() && self.end == 0.0
    }
}

/// A file it changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    pub name: String,
    pub edits: u32,
    /// lines added and taken out
    pub added: u32,
    pub gone: u32,
    pub at: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mark {
    #[default]
    Open,
    Now,
    Done,
}

/// An item of its own to-do list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Todo {
    pub text: String,
    pub mark: Mark,
    /// the number its tool gave it, once it did
    n: u32,
    id: u64,
}

impl Todo {
    pub fn new(text: &str, mark: Mark) -> Todo {
        Todo { text: one_line(text, TEXT), mark, n: 0, id: 0 }
    }
}

/// A sub-agent it sent out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Helper {
    pub task: String,
    /// "explorer", "general-purpose" …
    pub kind: String,
    pub at: f64,
    /// 0: still out
    pub end: f64,
    id: u64,
}

impl Helper {
    pub fn new(task: &str, kind: &str, at: f64, end: f64) -> Helper {
        Helper { task: one_line(task, TEXT), kind: one_line(kind, 24), at, end, id: 0 }
    }
}

/// The call that waits for you (or still runs), in full.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    /// "run", "edit", "asks" …
    pub verb: String,
    pub what: String,
    /// why, in its words (a command's description), or a question's heading
    pub why: Option<String>,
    /// a question's answers
    pub options: Vec<String>,
    id: u64,
}

impl Ask {
    pub fn new(verb: &str, what: &str, why: Option<&str>, options: &[&str]) -> Ask {
        Ask { verb: verb.into(), what: what.into(), why: why.map(String::from), options: options.iter().map(|s| s.to_string()).collect(), id: 0 }
    }
}

/// How much of a plan's limit is used: (share 0..1, its window in minutes, when it starts over).
pub type Limit = (f32, u64, f64);

/// What fills the context ([`Story::parts`]).
pub const PARTS: [&str; 6] = ["to start with", "your words", "files read", "command output", "web pages", "its own work"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Story {
    /// oldest first
    pub beats: Vec<Beat>,
    /// the latest last
    pub files: Vec<File>,
    pub todos: Vec<Todo>,
    pub helpers: Vec<Helper>,
    /// its newest call, while it has no result
    pub ask: Option<Ask>,
    /// your last prompt, and its last words
    pub asked: Option<String>,
    pub said: Option<String>,
    /// what the context holds, in tokens, by [`PARTS`]: their sum is its size
    pub parts: [u64; 6],
    /// the plan's limits, where the log has them (Codex)
    pub limits: Vec<Limit>,
    /// the log was read from its start
    pub whole: bool,
}

impl Story {
    fn push(&mut self, b: Beat) {
        // (a resumed log repeats its old lines)
        if b.at + 1.0 < self.beats.last().map_or(0.0, |l| l.at) || (b.id != 0 && self.beats.iter().any(|x| x.id == b.id)) {
            return;
        }
        self.beats.push(b);
        if self.beats.len() > BEATS {
            self.beats.drain(..BEATS / 8);
        }
    }

    fn close(&mut self, id: u64, at: f64, bad: bool) -> Option<What> {
        let b = self.beats.iter_mut().rev().find(|b| b.id == id)?;
        if b.end == 0.0 {
            b.end = at.max(b.at);
            b.bad = bad;
        }
        if self.ask.as_ref().is_some_and(|a| a.id == id) {
            self.ask = None;
        }
        Some(b.what)
    }

    /// A turn is over: nothing of it runs on (a helper may).
    fn rest(&mut self, at: f64) {
        for b in self.beats.iter_mut().filter(|b| b.open()) {
            b.end = at.max(b.at);
        }
        self.ask = None;
    }

    fn touch(&mut self, name: &str, (added, gone): (u32, u32), at: f64) {
        let name = name.trim_end_matches('/').rsplit('/').next().unwrap_or(name);
        if name.is_empty() {
            return;
        }
        let mut f = match self.files.iter().position(|f| f.name == name) {
            Some(i) => self.files.remove(i),
            None => File { name: one_line(name, 64), ..Default::default() },
        };
        f.edits += 1;
        f.added += added;
        f.gone += gone;
        f.at = at;
        self.files.push(f);
        if self.files.len() > FILES {
            self.files.remove(0);
        }
    }

    /// A call to tool `name` with `input` (and `raw`, where it is given as plain text).
    fn call(&mut self, name: &str, input: &Value, raw: Option<&str>, id: &str, at: f64) {
        let id = fnv(id.as_bytes());
        if self.beats.iter().any(|b| b.id == id) {
            return;
        }
        match name {
            "TodoWrite" | "update_plan" => return self.plan(input),
            "TaskCreate" => {
                let t = input.get("subject").and_then(|v| v.as_str()).unwrap_or("");
                self.todos.push(Todo { id, ..Todo::new(t, Mark::Open) });
                return;
            }
            "TaskUpdate" => return self.tick(input),
            "TaskList" | "TaskGet" | "ToolSearch" => return,
            _ => {}
        }
        let what = kind_of(name);
        let mut ask = ask_of(name, input, raw);
        ask.id = id;
        match what {
            What::Edit => {
                for (f, n) in changes(name, input, raw) {
                    self.touch(&f, n, at);
                }
            }
            What::Helper => {
                let s = |k: &str| input.get(k).and_then(|v| v.as_str()).unwrap_or("");
                let task = [s("description"), s("task_name"), s("message"), s("prompt")].into_iter().find(|t| !t.is_empty()).unwrap_or("a helper");
                self.helpers.push(Helper { id, ..Helper::new(task, s("subagent_type"), at, 0.0) });
                if self.helpers.len() > HELPERS {
                    self.helpers.remove(0);
                }
            }
            _ => {}
        }
        let text = if ask.what.is_empty() { ask.verb.clone() } else { ask.what.clone() };
        self.push(Beat { id, ..Beat::new(at, 0.0, what, &text) });
        self.ask = Some(ask);
    }

    fn result(&mut self, id: &str, out: &str, bad: bool, at: f64) -> Option<What> {
        let id = fnv(id.as_bytes());
        // ("Task #3 created successfully: …")
        if let Some(t) = self.todos.iter_mut().find(|t| t.id == id && t.n == 0) {
            t.n = out.split('#').nth(1).map_or(0, |s| s.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0));
        }
        // (one sent to work in the background answers at once, and goes on)
        let away = out.starts_with("Async agent launched");
        if let Some(h) = self.helpers.iter_mut().find(|h| h.id == id && h.end == 0.0)
            && !away
        {
            h.end = at.max(h.at);
        }
        self.close(id, at, bad)
    }

    /// A whole new to-do list: Claude's `todos`, Codex's `plan`.
    fn plan(&mut self, input: &Value) {
        let Some(v) = input.get("todos").or_else(|| input.get("plan")).and_then(|v| v.as_array()) else { return };
        let s = |t: &Value, k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        self.todos =
            v.iter().map(|t| Todo::new(&[s(t, "content"), s(t, "step")].concat(), mark_of(&s(t, "status")))).filter(|t| !t.text.is_empty()).take(60).collect();
    }

    fn tick(&mut self, input: &Value) {
        let id = match input.get("taskId") {
            Some(Value::String(s)) => s.parse().unwrap_or(0),
            Some(Value::Number(n)) => n.as_u64().unwrap_or(0) as u32,
            _ => 0,
        };
        let Some(i) = self.todos.iter().position(|t| t.n == id && id > 0) else { return };
        match input.get("status").and_then(|v| v.as_str()) {
            Some("deleted") => {
                self.todos.remove(i);
            }
            Some(s) => self.todos[i].mark = mark_of(s),
            None => {}
        }
    }
}

fn mark_of(s: &str) -> Mark {
    match s {
        "completed" => Mark::Done,
        "in_progress" => Mark::Now,
        _ => Mark::Open,
    }
}

fn kind_of(name: &str) -> What {
    match name {
        "Read" | "Grep" | "Glob" | "LS" | "NotebookRead" | "view_image" | "read_file" | "list_directory" | "search_file_content" | "glob" => What::Read,
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "apply_patch" | "write_file" | "replace" => What::Edit,
        "Bash" | "shell" | "exec_command" | "local_shell" | "shell_command" | "write_stdin" | "run_shell_command" => What::Run,
        "WebFetch" | "WebSearch" | "web_search" | "web_fetch" | "google_web_search" => What::Web,
        "Task" | "Agent" | "spawn_agent" => What::Helper,
        "AskUserQuestion" | "ExitPlanMode" | "request_user_input" => What::Asks,
        _ => What::Tool,
    }
}

/// A call said in full: the whole command, the question and its answers, the file and the change.
fn ask_of(name: &str, input: &Value, raw: Option<&str>) -> Ask {
    let s = |k: &str| input.get(k).and_then(|v| v.as_str()).unwrap_or("");
    let cut = |t: &str| one_line(t, TEXT);
    let why = Some(cut(s("description"))).filter(|w| !w.is_empty());
    let file = |k: &str| s(k).trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
    let ask = |verb: &str, what: String| Ask { verb: verb.into(), what, why: why.clone(), ..Default::default() };
    let lines = |(a, g): (u32, u32)| match (a, g) {
        (0, 0) => None,
        (a, 0) => Some(format!("{a} new line{}", if a == 1 { "" } else { "s" })),
        (a, g) => Some(format!("{a} line{} in, {g} out", if a == 1 { "" } else { "s" })),
    };
    match kind_of(name) {
        What::Run => {
            let cmd = match input.get("command").or_else(|| input.get("cmd")).or_else(|| input.get("chars")) {
                Some(Value::Array(a)) => {
                    // (["bash", "-lc", "the command"])
                    let v: Vec<&str> = a.iter().filter_map(|v| v.as_str()).collect();
                    if v.len() == 3 && v[1].starts_with('-') { v[2].to_string() } else { v.join(" ") }
                }
                Some(Value::String(c)) => c.clone(),
                _ => String::new(),
            };
            ask("run", cut(&cmd))
        }
        What::Edit => {
            let c = changes(name, input, raw);
            let n = c.iter().fold((0, 0), |n, f| (n.0 + f.1.0, n.1 + f.1.1));
            let names = c.iter().map(|f| f.0.trim_end_matches('/').rsplit('/').next().unwrap_or("")).collect::<Vec<_>>().join(", ");
            Ask { why: lines(n), ..ask(if matches!(name, "Write" | "write_file") { "write" } else { "edit" }, cut(&names)) }
        }
        What::Read => match name {
            "Grep" | "Glob" | "glob" | "search_file_content" => ask("search", cut(&format!("for {}", s("pattern")))),
            _ => ask("read", [file("file_path"), file("path"), file("absolute_path")].into_iter().find(|f| !f.is_empty()).unwrap_or_default()),
        },
        What::Web => {
            let (url, q) = (s("url"), s("query"));
            if url.is_empty() { ask("search the web for", cut(q)) } else { ask("fetch", cut(url.split("://").nth(1).unwrap_or(url))) }
        }
        What::Helper => {
            let t = [s("description"), s("task_name"), s("message"), s("prompt")].into_iter().find(|t| !t.is_empty()).unwrap_or("a helper");
            Ask { why: None, ..ask("send a helper to", cut(t)) }
        }
        What::Asks => {
            let q = input.pointer("/questions/0");
            let Some(q) = q else {
                return Ask {
                    verb: "asks".into(),
                    what: "a plan to approve".into(),
                    why: Some(cut(s("plan"))).filter(|p| !p.is_empty()),
                    ..Default::default()
                };
            };
            let g = |k: &str| q.get(k).and_then(|v| v.as_str()).unwrap_or("");
            let options = q
                .get("options")
                .and_then(|v| v.as_array())
                .map_or(vec![], |o| o.iter().filter_map(|o| o.get("label").or(Some(o))?.as_str()).take(4).map(|t| one_line(t, 60)).collect());
            Ask { verb: "asks".into(), what: cut(g("question")), why: None, options, id: 0 }
        }
        _ => ask(&super::peek::describe(name, input), String::new()),
    }
}

/// The files a call changes, and the lines it puts in and takes out of each.
fn changes(name: &str, input: &Value, raw: Option<&str>) -> Vec<(String, (u32, u32))> {
    let s = |v: &Value, k: &str| v.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let n = |t: &str| t.lines().count() as u32;
    if name == "apply_patch" {
        let text = raw.map(String::from).unwrap_or_else(|| s(input, "input"));
        let mut out: Vec<(String, (u32, u32))> = vec![];
        for l in text.lines() {
            if let Some(f) = ["*** Update File: ", "*** Add File: ", "*** Delete File: "].iter().find_map(|p| l.strip_prefix(p)) {
                out.push((f.to_string(), (0, 0)));
            } else if let Some(f) = out.last_mut() {
                f.1.0 += l.starts_with('+') as u32;
                f.1.1 += l.starts_with('-') as u32;
            }
        }
        return out;
    }
    let file = [s(input, "file_path"), s(input, "notebook_path")].concat();
    let one = |e: &Value| {
        // (only the lines that differ: an edit quotes some of what stays)
        let (a, b) = (s(e, "new_string"), s(e, "old_string"));
        let (x, y): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
        let head = x.iter().zip(&y).take_while(|(a, b)| a == b).count();
        let tail = x[head..].iter().rev().zip(y[head..].iter().rev()).take_while(|(a, b)| a == b).count();
        ((x.len() - head - tail) as u32, (y.len() - head - tail) as u32)
    };
    let d = match input.get("edits").and_then(|e| e.as_array()) {
        Some(es) => es.iter().map(one).fold((0, 0), |n, e| (n.0 + e.0, n.1 + e.1)),
        None if matches!(name, "Write" | "write_file") => (n(&s(input, "content")), 0),
        None if name == "NotebookEdit" => (n(&s(input, "new_source")), 0),
        None => one(input),
    };
    if file.is_empty() { vec![] } else { vec![(file, d)] }
}

// ------------------------------------------------------------------ what fills the context

/// The sizes between two responses.
#[derive(Clone, Debug, Default)]
struct Fill {
    /// the last response's prompt and answer (tokens), and which it was
    ctx: u64,
    out: u64,
    resp: u64,
    /// bytes of what came in since, by [`PARTS`]
    came: [u64; 6],
}

/// The part a call's result belongs to.
fn part_of(w: What) -> usize {
    match w {
        What::Read => 2,
        What::Run | What::Tool => 3,
        What::Web => 4,
        What::You | What::Asks => 1,
        _ => 5,
    }
}

impl Fill {
    /// A response with a prompt of `ctx` tokens and an answer of `out`. True: the context was
    /// compacted before it.
    fn response(&mut self, parts: &mut [u64; 6], resp: u64, ctx: u64, out: u64) -> bool {
        if ctx == 0 {
            return false;
        }
        if resp != 0 && resp == self.resp {
            self.out = self.out.max(out); // (a line for each block of one answer)
            return false;
        }
        let mut cut = false;
        if self.ctx == 0 || ctx * 2 < self.ctx {
            cut = self.ctx > 30_000;
            *parts = [ctx, 0, 0, 0, 0, 0];
        } else if ctx < self.ctx {
            // (some of it went: each part a little)
            let sum = parts.iter().sum::<u64>().max(1);
            parts.iter_mut().for_each(|p| *p = (*p as f64 * ctx as f64 / sum as f64) as u64);
            parts[0] += ctx - parts.iter().sum::<u64>().min(ctx);
        } else {
            let grew = ctx - self.ctx;
            let all: u64 = self.came.iter().sum();
            let own = if all == 0 { grew } else { self.out.min(grew) };
            parts[5] += own;
            let mut left = grew - own;
            for i in (0..6).filter(|_| all > 0) {
                let n = ((grew - own) as f64 * self.came[i] as f64 / all as f64) as u64;
                parts[i] += n.min(left);
                left -= n.min(left);
            }
            parts[5] += left;
        }
        *self = Fill { ctx, out, resp, came: [0; 6] };
        cut
    }
}

// ------------------------------------------------------------------ reading a log as it grows

/// A session's story and how far its log was read.
#[derive(Default)]
pub struct Teller {
    pub story: Story,
    at: u64,
    fill: Fill,
}

impl Teller {
    /// Read what `path` (a `Lines` log: "claude" or "codex") has had added since the last time.
    pub fn follow(&mut self, agent: &str, path: &str) {
        let Ok(mut f) = std::fs::File::open(path) else { return };
        let Ok(len) = f.metadata().map(|m| m.len()) else { return };
        if len < self.at || len - self.at > FIRST {
            *self = Teller::default();
        }
        if len == self.at {
            return;
        }
        let fresh = self.at == 0;
        let from = if fresh { len.saturating_sub(FIRST) } else { self.at };
        self.story.whole |= fresh && from == 0;
        let mut b = Vec::with_capacity((len - from) as usize);
        if f.seek(SeekFrom::Start(from)).is_err() || f.take(len - from).read_to_end(&mut b).is_err() {
            return;
        }
        // whole lines only: the rest is read next time
        let start = if fresh && from > 0 { b.iter().position(|&c| c == b'\n').map_or(b.len(), |i| i + 1) } else { 0 };
        let end = b.iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1);
        self.at = from + end as u64;
        for raw in b[start.min(end)..end].split(|&c| c == b'\n') {
            if let Ok(line) = std::str::from_utf8(raw) {
                if agent == "claude" { self.claude(line) } else { self.codex(line) }
            }
        }
    }

    fn claude(&mut self, line: &str) {
        if !line.contains("\"type\":\"user\"") && !line.contains("\"type\":\"assistant\"") {
            return;
        }
        let Ok(l) = serde_json::from_str::<CLine>(line) else { return };
        let (Some(m), false) = (l.message, l.side) else { return };
        let at = iso(&l.timestamp);
        if at <= 0.0 {
            return;
        }
        let st = &mut self.story;
        if l.ty == "user" {
            let size = line.len() as u64;
            let n = m.content.0.iter().filter(|b| b.ty == "tool_result").count().max(1) as u64;
            let mut words = String::new();
            for b in &m.content.0 {
                match &*b.ty {
                    "tool_result" => {
                        let w = st.result(&b.tool_use_id, &b.out.0, b.bad, at);
                        self.fill.came[w.map_or(3, part_of)] += size / n;
                    }
                    _ if words.is_empty() => words = b.text.0.clone(),
                    _ => {}
                }
            }
            if words.is_empty() {
                return;
            }
            self.fill.came[1] += size;
            if words.contains("[Request interrupted by user") {
                st.rest(at);
                st.push(Beat::new(at, at, What::Stopped, "you stopped it"));
                return;
            }
            // (a helper in the background reports back)
            if words.trim_start().starts_with("<task-notification>") {
                let id = words.split("<tool-use-id>").nth(1).and_then(|s| s.split('<').next()).map_or(0, |s| fnv(s.trim().as_bytes()));
                if let Some(h) = st.helpers.iter_mut().find(|h| h.id == id && h.end == 0.0) {
                    h.end = at;
                }
                return;
            }
            if let Some(p) = prompt_of(&Value::String(words), TEXT).filter(|_| !l.meta && !l.compact) {
                st.rest(at);
                st.push(Beat::new(at, at, What::You, &p));
                st.asked = Some(p);
            }
            return;
        }
        let text = m.content.0.iter().find(|b| b.ty == "text").map(|b| one_line(&b.text.0, TEXT)).filter(|t| !t.is_empty());
        if l.api_err {
            st.rest(at);
            st.push(Beat { bad: true, ..Beat::new(at, at, What::Failed, text.as_deref().unwrap_or("an API error")) });
            return;
        }
        if let Some(u) = &m.usage {
            let ctx = u.input_tokens + u.cache_read_input_tokens + u.cache_creation_input_tokens;
            if self.fill.response(&mut st.parts, fnv(m.id.as_bytes()), ctx, u.output_tokens) {
                st.push(Beat::new(at, at, What::Compacted, "its context was cut short"));
            }
        }
        let calls = m.content.0.iter().any(|b| b.ty == "tool_use");
        let done = !calls && matches!(m.stop.as_deref(), Some("end_turn" | "stop_sequence")) && text.is_some();
        if let Some(t) = text {
            if done {
                st.rest(at);
            }
            st.push(Beat::new(at, at, if done { What::Done } else { What::Says }, &t));
            st.said = Some(t);
        }
        for b in m.content.0.iter().filter(|b| b.ty == "tool_use") {
            st.call(&b.name, &b.input, None, &b.id, at);
        }
    }

    fn codex(&mut self, line: &str) {
        let token = line.contains("\"token_count\"");
        if !token && !["\"response_item\"", "\"task_started\"", "\"task_complete\"", "\"turn_aborted\"", "\"compacted\""].iter().any(|k| line.contains(k)) {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { return };
        let Some(p) = v.get("payload") else { return };
        let at = iso(v.get("timestamp").and_then(|t| t.as_str()).unwrap_or(""));
        let s = |k: &str| p.get(k).and_then(|t| t.as_str()).unwrap_or("");
        let st = &mut self.story;
        let size = line.len() as u64;
        match s("type") {
            "token_count" => {
                let n = |k: &str| p.pointer(&format!("/info/last_token_usage/{k}")).and_then(|v| v.as_u64()).unwrap_or(0);
                let total = p.pointer("/info/total_token_usage/total_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
                if self.fill.response(&mut st.parts, total, n("input_tokens"), n("output_tokens")) {
                    st.push(Beat::new(at, at, What::Compacted, "its context was cut short"));
                }
                let l: Vec<Limit> = ["primary", "secondary"].iter().filter_map(|k| limit_of(p.pointer(&format!("/rate_limits/{k}"))?, at)).collect();
                if !l.is_empty() {
                    st.limits = l;
                }
            }
            "task_complete" => {
                st.rest(at);
                let t = st.said.clone().unwrap_or_else(|| "its turn ended".into());
                // (what it said last is how it ended)
                if st.beats.last().is_some_and(|b| b.what == What::Says && b.text == t) {
                    st.beats.pop();
                }
                st.push(Beat::new(at, at, What::Done, &t));
            }
            "turn_aborted" => {
                st.rest(at);
                st.push(Beat::new(at, at, What::Stopped, "you stopped it"));
            }
            "function_call" | "custom_tool_call" | "local_shell_call" => {
                let input = match p.get("arguments").and_then(|a| a.as_str()) {
                    Some(a) => serde_json::from_str::<Value>(a).unwrap_or(Value::Null),
                    None => p.get("action").cloned().unwrap_or(Value::Null),
                };
                let name = if s("name").is_empty() { "local_shell" } else { s("name") };
                st.call(name, &input, p.get("input").and_then(|i| i.as_str()), s("call_id"), at);
            }
            "web_search_call" => {
                let q = p.pointer("/action/query").and_then(|q| q.as_str()).unwrap_or("");
                st.push(Beat::new(at, at, What::Web, q));
            }
            "function_call_output" | "custom_tool_call_output" => {
                let out = match p.get("output") {
                    Some(Value::String(o)) => o.clone(),
                    Some(o) => o.to_string(),
                    None => String::new(),
                };
                let code = ["exited with code ", "\"exit_code\":"].iter().find_map(|k| {
                    let rest = out.split(k).nth(1)?.trim_start();
                    rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<i32>().ok()
                });
                let w = st.result(s("call_id"), &out, code.is_some_and(|c| c != 0), at);
                self.fill.came[w.map_or(3, part_of)] += size;
            }
            "message" => {
                let Some(content) = p.get("content") else { return };
                match s("role") {
                    "user" => {
                        self.fill.came[1] += size;
                        if let Some(t) = prompt_of(content, TEXT) {
                            st.push(Beat::new(at, at, What::You, &t));
                            st.asked = Some(t);
                        }
                    }
                    "assistant" => {
                        let t = content.as_array().and_then(|bs| bs.iter().find_map(|b| b.get("text")?.as_str())).map(|t| one_line(t, TEXT));
                        if let Some(t) = t.filter(|t| !t.is_empty()) {
                            st.push(Beat::new(at, at, What::Says, &t));
                            st.said = Some(t);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn limit_of(v: &Value, at: f64) -> Option<Limit> {
    let n = |k: &str| v.get(k).and_then(|x| x.as_f64());
    let until = n("resets_at").or_else(|| n("resets_in_seconds").map(|s| at + s)).unwrap_or(0.0);
    Some(((n("used_percent")? / 100.0).clamp(0.0, 1.0) as f32, n("window_minutes").unwrap_or(0.0) as u64, until))
}

/// The story of a Gemini chat (one JSON document, written whole each time).
pub fn gemini(doc: &[u8]) -> Option<Story> {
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
        timestamp: String,
        #[serde(default)]
        content: Value,
        #[serde(rename = "toolCalls", default)]
        calls: Vec<Call>,
        tokens: Option<Tokens>,
    }
    #[derive(Deserialize)]
    struct Call {
        #[serde(default)]
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        args: Value,
        #[serde(default)]
        status: String,
        #[serde(default)]
        timestamp: String,
        #[serde(default)]
        result: Value,
    }
    #[derive(Deserialize)]
    struct Tokens {
        #[serde(default)]
        input: u64,
        #[serde(default)]
        output: u64,
    }
    let d: Doc = serde_json::from_slice(doc).ok()?;
    let mut st = Story { whole: true, ..Default::default() };
    let mut fill = Fill::default();
    for (i, m) in d.messages.iter().enumerate() {
        let at = iso(&m.timestamp);
        if m.ty == "user" {
            if let Some(p) = prompt_of(&m.content, TEXT) {
                fill.came[1] += p.len() as u64;
                st.push(Beat::new(at, at, What::You, &p));
                st.asked = Some(p);
            }
            continue;
        }
        if let Some(t) = &m.tokens {
            fill.response(&mut st.parts, i as u64 + 1, t.input, t.output);
        }
        if let Some(t) = m.content.as_str().map(|t| one_line(t, TEXT)).filter(|t| !t.is_empty()) {
            st.push(Beat::new(at, at, What::Says, &t));
            st.said = Some(t);
        }
        for c in &m.calls {
            // (the message's time is when it began, a call's when it was over)
            st.call(&c.name, &c.args, None, &c.id, at);
            fill.came[part_of(kind_of(&c.name))] += c.result.to_string().len() as u64;
            if matches!(c.status.as_str(), "success" | "error" | "cancelled") {
                st.result(&c.id, "", c.status != "success", iso(&c.timestamp).max(at));
            }
        }
    }
    Some(st)
}

// ------------------------------------------------------------------ the line of a Claude Code log

#[derive(Deserialize)]
struct CLine {
    #[serde(rename = "type", default)]
    ty: String,
    #[serde(default)]
    timestamp: String,
    /// a sub-agent's own line
    #[serde(rename = "isSidechain", default)]
    side: bool,
    #[serde(rename = "isMeta", default)]
    meta: bool,
    #[serde(rename = "isCompactSummary", default)]
    compact: bool,
    #[serde(rename = "isApiErrorMessage", default)]
    api_err: bool,
    message: Option<CMsg>,
}
#[derive(Deserialize)]
struct CMsg {
    #[serde(default)]
    id: String,
    #[serde(rename = "stop_reason", default)]
    stop: Option<String>,
    usage: Option<CUse>,
    #[serde(default)]
    content: Blocks,
}
#[derive(Deserialize)]
struct CUse {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
}
#[derive(Deserialize, Default)]
struct CBlock {
    #[serde(rename = "type", default)]
    ty: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    input: Value,
    #[serde(default)]
    tool_use_id: String,
    #[serde(rename = "is_error", default, deserialize_with = "yes")]
    bad: bool,
    #[serde(default)]
    text: Start,
    /// what a result says
    #[serde(rename = "content", default)]
    out: Start,
}

/// (written `null` by some versions)
fn yes<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(Option::<bool>::deserialize(d)?.unwrap_or(false))
}

/// The content of a message: a string (one text) or blocks.
#[derive(Default)]
struct Blocks(Vec<CBlock>);
/// The start of a text, however long it is, and of the first text in a list of blocks.
#[derive(Default)]
struct Start(String);
const START: usize = 4096;

impl<'de> Deserialize<'de> for Blocks {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Blocks;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("string or list")
            }
            fn visit_str<E>(self, s: &str) -> Result<Blocks, E> {
                Ok(Blocks(vec![CBlock { ty: "text".into(), text: Start(s.chars().take(START).collect()), ..Default::default() }]))
            }
            fn visit_unit<E>(self) -> Result<Blocks, E> {
                Ok(Blocks::default())
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Blocks, A::Error> {
                let mut v = vec![];
                while let Some(b) = a.next_element::<CBlock>()? {
                    v.push(b);
                }
                Ok(Blocks(v))
            }
        }
        d.deserialize_any(V)
    }
}
impl<'de> Deserialize<'de> for Start {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Start;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("string or list")
            }
            fn visit_str<E>(self, s: &str) -> Result<Start, E> {
                Ok(Start(s.chars().take(START).collect()))
            }
            fn visit_unit<E>(self) -> Result<Start, E> {
                Ok(Start::default())
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Start, A::Error> {
                #[derive(Deserialize)]
                struct T {
                    #[serde(default)]
                    text: Start,
                }
                let first = a.next_element::<T>()?.map_or(Start::default(), |t| t.text);
                while a.next_element::<IgnoredAny>()?.is_some() {}
                Ok(first)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Start, A::Error> {
                while a.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Start::default())
            }
        }
        d.deserialize_any(V)
    }
}

// ------------------------------------------------------------------ what it adds up to

/// The command that failed most often since your last prompt and has not passed since, if that was
/// twice or more: (the command, how often).
pub fn stuck(st: &Story) -> Option<(&str, usize)> {
    let turn = st.beats.iter().rposition(|b| b.what == What::You).unwrap_or(0);
    let mut v: Vec<(&str, usize)> = vec![];
    for b in st.beats[turn..].iter().filter(|b| b.what == What::Run && !b.open()) {
        let k = v.iter().position(|x| x.0 == b.text).unwrap_or_else(|| {
            v.push((&b.text, 0));
            v.len() - 1
        });
        v[k].1 = if b.bad { v[k].1 + 1 } else { 0 };
    }
    v.into_iter().max_by_key(|x| x.1).filter(|x| x.1 >= 2)
}

/// Is it getting anywhere? What the last minutes say, in a few words, and whether that is good.
pub fn progress(st: &Story, now: f64) -> (String, bool) {
    let calls: Vec<&Beat> = st.beats.iter().filter(|b| b.what.tool() && b.what != What::Asks).collect();
    // the same thing failing over and over
    let failed = calls.iter().rev().filter(|b| !b.open()).take_while(|b| b.bad).count();
    if failed >= 2 {
        return (format!("its last {failed} steps failed"), false);
    }
    if let Some((cmd, n)) = stuck(st) {
        return (format!("failed {n} times this turn: {cmd}"), false);
    }
    let recent = calls.iter().filter(|b| now - b.at.max(b.end) < 300.0).count();
    let files = st.files.iter().filter(|f| now - f.at < 300.0).count();
    let s = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    match (recent, files) {
        (0, _) => ("no steps in 5 minutes".into(), false),
        (n, 0) => (format!("{} in 5 minutes", s(n, "step")), true),
        (n, f) => (format!("{} in 5 minutes, {} changed", s(n, "step"), s(f, "file")), true),
    }
}

/// The tellers of the sessions on the board, by log path.
#[derive(Default)]
pub struct Tellers(HashMap<String, Teller>);

impl Tellers {
    pub fn follow(&mut self, agent: &str, path: &str) -> Story {
        if agent == "gemini" {
            return std::fs::read(path).ok().and_then(|b| gemini(&b)).unwrap_or_default();
        }
        let t = self.0.entry(path.to_string()).or_default();
        t.follow(agent, path);
        t.story.clone()
    }
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.0.retain(|k, _| keep(k));
    }
}

/// "explorer", "general-purpose": a helper's kind as a title ("Explorer").
pub fn title(kind: &str) -> String {
    capital(&kind.replace(['-', '_'], " "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const T: &str = "2026-01-02T03:04:";
    fn ts(s: u32) -> String {
        format!("{T}{s:02}.000Z")
    }
    fn at(s: u32) -> f64 {
        iso(&ts(s))
    }
    fn you(s: u32, text: &str) -> String {
        json!({"type":"user","timestamp":ts(s),"message":{"role":"user","content":text}}).to_string()
    }
    fn call(s: u32, id: &str, name: &str, input: Value) -> String {
        json!({"type":"assistant","timestamp":ts(s),"message":{"id":format!("m{id}"),"content":[{"type":"tool_use","id":id,"name":name,"input":input}]}})
            .to_string()
    }
    fn back(s: u32, id: &str, out: &str, bad: bool) -> String {
        json!({"type":"user","timestamp":ts(s),"message":{"content":[{"type":"tool_result","tool_use_id":id,"content":[{"type":"text","text":out}],"is_error":bad}]}}).to_string()
    }
    fn says(s: u32, text: &str, stop: &str) -> String {
        json!({"type":"assistant","timestamp":ts(s),"message":{"id":format!("w{s}"),"stop_reason":stop,"content":[{"type":"text","text":text}]}}).to_string()
    }
    fn tell(lines: &[String]) -> Story {
        let mut t = Teller::default();
        lines.iter().for_each(|l| t.claude(l));
        t.story
    }
    fn kinds(s: &Story) -> Vec<What> {
        s.beats.iter().map(|b| b.what).collect()
    }

    #[test]
    fn a_turn_is_told_step_by_step() {
        let s = tell(&[
            you(1, "Fix the login redirect\nIt loops."),
            call(2, "a", "Read", json!({"file_path":"/h/x/auth.ts"})),
            back(3, "a", "code", false),
            call(4, "b", "Edit", json!({"file_path":"/h/x/auth.ts","old_string":"a\nb\nc","new_string":"a\nB\nB2\nc"})),
            back(5, "b", "ok", false),
            call(6, "c", "Bash", json!({"command":"npm test","description":"Run the tests"})),
            back(16, "c", "2 failed", true),
            says(20, "One test still fails.", "end_turn"),
        ]);
        assert_eq!(kinds(&s), [What::You, What::Read, What::Edit, What::Run, What::Done]);
        assert_eq!(s.asked.as_deref(), Some("Fix the login redirect It loops."));
        assert_eq!(s.said.as_deref(), Some("One test still fails."));
        let run = &s.beats[3];
        assert_eq!((run.text.as_str(), run.at, run.end, run.bad), ("npm test", at(6), at(16), true));
        assert_eq!(s.files.len(), 1);
        assert_eq!((s.files[0].name.as_str(), s.files[0].added, s.files[0].gone), ("auth.ts", 2, 1));
        assert!(s.ask.is_none());
    }

    #[test]
    fn what_waits_for_you_is_told_in_full() {
        let long = format!("cargo test --workspace {}", "--features a ".repeat(12));
        let s = tell(&[you(1, "go"), call(2, "a", "Bash", json!({"command":long,"description":"Run everything"}))]);
        let a = s.ask.unwrap();
        assert_eq!((a.verb.as_str(), a.why.as_deref()), ("run", Some("Run everything")));
        assert!(a.what.chars().count() > 150, "cut to {}", a.what);
        let q = json!({"questions":[{"question":"Keep the old route?","options":[{"label":"Keep it"},{"label":"Drop it"}]}]});
        let a = tell(&[call(2, "a", "AskUserQuestion", q)]).ask.unwrap();
        assert_eq!((a.what.as_str(), a.options), ("Keep the old route?", vec!["Keep it".to_string(), "Drop it".into()]));
    }

    #[test]
    fn the_to_do_list_follows_both_tools() {
        let s = tell(&[call(1, "a", "TodoWrite", json!({"todos":[{"content":"One","status":"completed"},{"content":"Two","status":"in_progress"}]}))]);
        assert_eq!(s.todos.iter().map(|t| t.mark).collect::<Vec<_>>(), [Mark::Done, Mark::Now]);
        assert!(s.beats.is_empty(), "keeping its list is no step of the work");
        let s = tell(&[
            call(1, "a", "TaskCreate", json!({"subject":"One"})),
            back(1, "a", "Task #7 created successfully: One", false),
            call(2, "b", "TaskCreate", json!({"subject":"Two"})),
            back(2, "b", "Task #8 created successfully: Two", false),
            call(3, "c", "TaskUpdate", json!({"taskId":"8","status":"completed"})),
        ]);
        assert_eq!(s.todos.iter().map(|t| (t.text.as_str(), t.mark)).collect::<Vec<_>>(), [("One", Mark::Open), ("Two", Mark::Done)]);
    }

    #[test]
    fn helpers_go_out_and_come_back() {
        let task = |d: &str| json!({"description":d,"subagent_type":"Explore","prompt":"x"});
        let s = tell(&[
            call(1, "a", "Task", task("Find the callers")),
            call(1, "b", "Task", task("Read the docs")),
            back(9, "a", "found 3", false),
            back(2, "b", "Async agent launched successfully.", false),
        ]);
        assert_eq!(s.helpers.iter().map(|h| h.end).collect::<Vec<_>>(), [at(9), 0.0]);
        let note = "<task-notification>\n<tool-use-id>b</tool-use-id>\n</task-notification>";
        let mut t = Teller { story: s, ..Default::default() };
        t.claude(&you(30, note));
        assert_eq!(t.story.helpers[1].end, at(30));
        assert!(!kinds(&t.story).contains(&What::You), "a note from the app is not your prompt");
    }

    #[test]
    fn the_context_is_split_by_what_came_in() {
        let mut parts = [0; 6];
        let mut f = Fill::default();
        assert!(!f.response(&mut parts, 1, 20_000, 500));
        f.came[2] = 3000;
        f.came[3] = 1000;
        assert!(!f.response(&mut parts, 2, 28_500, 300));
        assert!(!f.response(&mut parts, 2, 28_500, 900), "the next block of the same answer adds nothing");
        assert_eq!(parts, [20_000, 0, 6_000, 2_000, 0, 500]);
        f.came[1] = 10;
        f.response(&mut parts, 3, 60_000, 0);
        assert_eq!(parts.iter().sum::<u64>(), 60_000);
        assert!(f.response(&mut parts, 4, 12_000, 0), "compacted");
        assert_eq!(parts, [12_000, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn a_log_is_read_on_from_where_it_was() {
        let p = std::env::temp_dir().join(format!("rootop-story-{}.jsonl", std::process::id()));
        let path = p.to_string_lossy().into_owned();
        let half = call(4, "b", "Read", json!({"file_path":"/h/b.rs"}));
        std::fs::write(&p, format!("{}\n{}\n{}", you(1, "go"), call(2, "a", "Read", json!({"file_path":"/h/a.rs"})), &half[..40])).unwrap();
        let mut t = Teller::default();
        t.follow("claude", &path);
        assert_eq!(t.story.beats.len(), 2);
        assert!(t.story.whole);
        std::fs::write(&p, format!("{}\n{}\n{half}\n", you(1, "go"), call(2, "a", "Read", json!({"file_path":"/h/a.rs"})))).unwrap();
        t.follow("claude", &path);
        assert_eq!(t.story.beats.iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["go", "a.rs", "b.rs"]);
        // a log started over is told anew
        std::fs::write(&p, format!("{}\n", you(1, "new"))).unwrap();
        t.follow("claude", &path);
        assert_eq!(t.story.beats.len(), 1);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn steps_files_and_text_are_bounded() {
        let mut lines = vec![you(0, &"long ".repeat(500))];
        for i in 0..1000u32 {
            lines.push(call(i / 20, &format!("c{i}"), "Write", json!({"file_path":format!("/h/f{i}.rs"),"content":"a\nb"})));
        }
        let s = tell(&lines);
        assert!(s.beats.len() <= BEATS && s.files.len() <= FILES);
        assert!(s.beats.iter().all(|b| b.text.chars().count() <= TEXT));
        assert_eq!(s.files.last().unwrap().added, 2);
    }

    #[test]
    fn codex_tells_its_turns_plan_and_limits() {
        let item = |s: u32, p: Value| json!({"timestamp":ts(s),"type":"response_item","payload":p}).to_string();
        let ev = |s: u32, p: Value| json!({"timestamp":ts(s),"type":"event_msg","payload":p}).to_string();
        let mut t = Teller::default();
        for l in [
            item(1, json!({"type":"message","role":"user","content":[{"type":"input_text","text":"Port the script"}]})),
            item(2, json!({"type":"function_call","name":"exec_command","call_id":"a","arguments":"{\"cmd\":\"make test\"}"})),
            item(5, json!({"type":"function_call_output","call_id":"a","output":"Process exited with code 2\nno rule"})),
            item(
                6,
                json!({"type":"function_call","name":"update_plan","call_id":"p","arguments":"{\"plan\":[{\"step\":\"Port\",\"status\":\"in_progress\"}]}"}),
            ),
            item(
                7,
                json!({"type":"custom_tool_call","name":"apply_patch","call_id":"b","input":"*** Begin Patch\n*** Update File: src/run.py\n+a\n+b\n-c\n*** End Patch"}),
            ),
            ev(
                8,
                json!({"type":"token_count","info":{"last_token_usage":{"input_tokens":9000,"output_tokens":10},"total_token_usage":{"total_tokens":9010}},"rate_limits":{"primary":{"used_percent":42.0,"window_minutes":300,"resets_in_seconds":600}}}),
            ),
            item(9, json!({"type":"message","role":"assistant","content":[{"type":"output_text","text":"Ported."}]})),
            ev(9, json!({"type":"task_complete"})),
        ] {
            t.codex(&l);
        }
        let s = t.story;
        assert_eq!(kinds(&s), [What::You, What::Run, What::Edit, What::Done]);
        assert!(s.beats[1].bad);
        assert_eq!((s.files[0].name.as_str(), s.files[0].added, s.files[0].gone), ("run.py", 2, 1));
        assert_eq!(s.todos[0].mark, Mark::Now);
        assert_eq!(s.limits, [(0.42, 300, at(8) + 600.0)]);
        assert_eq!(s.parts[0], 9000);
    }

    #[test]
    fn gemini_tells_its_chat() {
        let doc = json!({"messages":[
            {"type":"user","timestamp":ts(1),"content":"Sum up the logs"},
            {"type":"gemini","timestamp":ts(3),"content":"Reading.","tokens":{"input":5000,"output":20},
             "toolCalls":[{"id":"a","name":"read_file","args":{"absolute_path":"/h/run.log"},"status":"success","timestamp":ts(4)}]}]});
        let s = gemini(doc.to_string().as_bytes()).unwrap();
        assert_eq!(kinds(&s), [What::You, What::Says, What::Read]);
        assert_eq!((s.beats[2].text.as_str(), s.beats[2].end), ("run.log", at(4)));
    }

    #[test]
    fn it_says_whether_it_gets_anywhere() {
        let now = at(40);
        let ok = tell(&[call(1, "a", "Write", json!({"file_path":"/h/a","content":"x"})), back(2, "a", "", false)]);
        assert_eq!(progress(&ok, now), ("1 step in 5 minutes, 1 file changed".into(), true));
        assert_eq!(progress(&ok, now + 900.0), ("no steps in 5 minutes".into(), false));
        let mut l = vec![];
        for i in 0..3 {
            l.push(call(i * 2, &format!("{i}"), "Bash", json!({"command":"make"})));
            l.push(back(i * 2 + 1, &format!("{i}"), "", true));
        }
        assert_eq!(progress(&tell(&l), now), ("its last 3 steps failed".into(), false));
        // the same command again and again, with edits between; until it passes
        l.clear();
        for i in 0..3 {
            l.push(call(i * 4, &format!("r{i}"), "Bash", json!({"command":"make"})));
            l.push(back(i * 4 + 1, &format!("r{i}"), "", true));
            l.push(call(i * 4 + 2, &format!("e{i}"), "Write", json!({"file_path":"/h/a","content":"x"})));
            l.push(back(i * 4 + 3, &format!("e{i}"), "", false));
        }
        assert_eq!(progress(&tell(&l), now), ("failed 3 times this turn: make".into(), false));
        l.push(call(20, "z", "Bash", json!({"command":"make"})));
        l.push(back(21, "z", "", false));
        assert!(progress(&tell(&l), now).1);
    }
}
