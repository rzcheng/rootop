//! v2: what a Claude Code session is doing right now, from the tail of its own log.
//!
//! The reader already sees every appended line; for files touched in the last half hour the
//! Claude source also feeds each `assistant` / `user` line to [`Tail::feed`], which keeps a few
//! numbers per file (never message text): the kind of the last entry, when it was written, when
//! the current turn began and the tool calls still waiting for a result. [`Tail::state`] turns
//! that into an [`AgentState`] at summary time.
//!
//! What the logs show (and don't): nothing is written while a permission prompt or a question is
//! on screen; the decision is only recorded later on the tool result. So "waiting for you" is
//! inferred from a tool call with no result:
//! - AskUserQuestion / ExitPlanMode: waiting at once (they are questions to the user);
//! - tools that finish in well under a second (Read, Edit, Write, Glob, Grep, …): waiting after
//!   `QUICK_S` without a result: that is a permission prompt;
//! - Bash: waiting only once its own timeout (2 min unless set, max 10 min) is over by
//!   `BASH_MARGIN_S`: a command can't still be running then, so the prompt is open;
//! - sub-agents (Task/Agent), monitors, waits: never (their own transcripts carry the state);
//! - anything else (MCP tools, web fetches): after `OTHER_S` without a result.
//!
//! Conservative on purpose: a false "waiting" is worse than a late one.

use super::AgentState;
use serde::{Deserialize, Serialize};

/// No result this long after a quick tool call → a permission prompt is open.
pub const QUICK_S: f64 = 8.0;
/// Bash: its timeout plus this, and the command can't still be running.
pub const BASH_MARGIN_S: f64 = 20.0;
/// Other tools with unknown run times.
pub const OTHER_S: f64 = 180.0;
/// No log activity for this long → idle (working / your turn).
pub const IDLE_S: f64 = 600.0;
/// A question nobody answered for this long is a forgotten session, not a waiting one.
pub const WAIT_MAX_S: f64 = 1800.0;
/// Only lines of files written this recently are parsed for the state.
pub const LIVE_S: f64 = 1800.0;

/// How long a pending tool call may go without a result before it means "waiting for you".
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Wait {
    /// a question to the user: at once
    Now,
    /// after this many seconds
    After(f64),
    /// never (long-running by nature)
    #[default]
    Never,
}

/// Classify a tool by name (and Bash's own timeout, ms).
pub fn wait_rule(name: &str, timeout_ms: Option<f64>) -> Wait {
    match name {
        "AskUserQuestion" | "ExitPlanMode" => Wait::Now,
        "Read" | "Edit" | "MultiEdit" | "Write" | "NotebookEdit" | "Glob" | "Grep" | "LS" | "TodoWrite" => Wait::After(QUICK_S),
        "Bash" => Wait::After((timeout_ms.unwrap_or(120_000.0).clamp(1_000.0, 600_000.0)) / 1000.0 + BASH_MARGIN_S),
        "Task" | "Agent" | "TaskOutput" | "Monitor" | "Workflow" | "Sleep" | "BashOutput" | "KillShell" => Wait::Never,
        n if n.to_ascii_lowercase().contains("wait") => Wait::Never,
        _ => Wait::After(OTHER_S),
    }
}

// v2 trails: what a working session is doing, from the kind of its current / last tool call.

/// What a working agent is doing (drawn as the bee's flight). `None`: no tool data for this
/// agent (Codex, Gemini): the bee keeps its plain commute.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Activity {
    #[default]
    None,
    /// generating, no tool pending
    Thinking,
    /// Read / Grep / Glob / LS
    Reading,
    /// Edit / Write / MultiEdit / NotebookEdit
    Writing,
    /// Bash
    Running,
    /// WebFetch / WebSearch
    Web,
    /// Task / Agent: a sub-agent is out
    Delegating,
}

/// A finished tool keeps its activity this long (the agent is reading its result), so quick
/// tools still read as what they are on a 1 s tick.
pub const LINGER_S: f64 = 12.0;

/// Classify a tool by name; `None` for tools that don't change what the bee does.
pub fn activity_of(name: &str) -> Option<Activity> {
    Some(match name {
        "Read" | "Grep" | "Glob" | "LS" | "NotebookRead" => Activity::Reading,
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => Activity::Writing,
        "Bash" | "BashOutput" => Activity::Running,
        "WebFetch" | "WebSearch" => Activity::Web,
        "Task" | "Agent" => Activity::Delegating,
        _ => return None,
    })
}

/// Kind of the last state-bearing entry.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Last {
    #[default]
    None,
    /// a prompt, a tool result, or a partial assistant response: the agent is on it
    Busy,
    /// the assistant ended its turn
    Done,
    /// the user interrupted the turn
    Stopped,
}

/// Per-file tail state: a few numbers, persisted with the reader's cache.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tail {
    pub last: Last,
    /// time of the last assistant/user entry (unix secs)
    pub ts: f64,
    /// when the current turn began (the user's prompt)
    pub turn: f64,
    /// tool calls without a result yet: (id hash, rule, when called)
    pub pending: Vec<(u64, Wait, f64)>,
    /// v2 trails: the last classified tool call (kind, id hash, when called)
    #[serde(default)]
    pub act: (Activity, u64, f64),
    /// v2 trails: sub-agent calls (Task / Agent) without a result yet: (id hash, when called)
    #[serde(default)]
    pub tasks: Vec<(u64, f64)>,
}

/// One parsed log entry, reduced to what the state needs.
#[derive(Debug, Default)]
pub struct Entry {
    pub assistant: bool,
    pub ts: f64,
    pub end_turn: bool,
    /// user entry that is a real prompt (not a tool result, not meta)
    pub prompt: bool,
    pub interrupted: bool,
    /// (id hash, rule) of tool calls in this entry
    pub calls: Vec<(u64, Wait)>,
    /// id hashes of tool results in this entry
    pub results: Vec<u64>,
    /// v2 trails: (id hash, activity) of the classified tool calls in this entry
    pub acts: Vec<(u64, Activity)>,
}

impl Tail {
    pub fn feed(&mut self, e: &Entry) {
        if e.ts > 0.0 && e.ts + 1.0 < self.ts {
            return; // out-of-order copy of an older entry (resume): ignore
        }
        let ts = if e.ts > 0.0 { e.ts } else { self.ts };
        self.ts = self.ts.max(ts);
        // v2 trails
        for &(id, a) in &e.acts {
            if a == Activity::Delegating {
                if !self.tasks.iter().any(|p| p.0 == id) {
                    self.tasks.push((id, ts));
                }
                if self.tasks.len() > 4 {
                    self.tasks.remove(0);
                }
            }
            self.act = (a, id, ts);
        }
        self.tasks.retain(|p| !e.results.contains(&p.0));
        if e.interrupted || e.prompt || e.end_turn {
            self.tasks.clear();
        }
        if e.assistant {
            for &(id, w) in &e.calls {
                if !self.pending.iter().any(|p| p.0 == id) {
                    self.pending.push((id, w, ts));
                }
            }
            if self.pending.len() > 8 {
                self.pending.remove(0);
            }
            if e.end_turn {
                self.pending.clear();
                self.last = Last::Done;
            } else {
                self.last = Last::Busy;
            }
            return;
        }
        self.pending.retain(|p| !e.results.contains(&p.0));
        if e.interrupted {
            self.pending.clear();
            self.last = Last::Stopped;
        } else if e.prompt {
            self.pending.clear();
            self.turn = ts;
            self.last = Last::Busy;
        } else if !e.results.is_empty() {
            self.last = Last::Busy;
        }
    }

    /// The turn that just ended by itself, given how the tail stood before the last entry:
    /// (began, ended), when it was long enough to count as work.
    pub fn finished(&self, before: Last) -> Option<(f64, f64)> {
        let long = self.turn > 0.0 && self.ts - self.turn >= super::store::MIN_TURN_S;
        (before == Last::Busy && self.last == Last::Done && long).then_some((self.turn, self.ts))
    }

    /// The state at time `now`, and since when.
    pub fn state(&self, now: f64) -> (AgentState, f64) {
        if self.last == Last::None || self.ts <= 0.0 {
            return (AgentState::Idle, 0.0);
        }
        let age = now - self.ts;
        // the oldest pending call that counts as waiting decides
        let mut wait: Option<f64> = None;
        for &(_, w, at) in &self.pending {
            let since = match w {
                Wait::Now => Some(at),
                Wait::After(s) if now - at >= s => Some(at),
                _ => None,
            };
            if let Some(s) = since {
                wait = Some(wait.map_or(s, |x: f64| x.min(s)));
            }
        }
        if let Some(since) = wait {
            if now - since < WAIT_MAX_S && age < WAIT_MAX_S {
                return (AgentState::Waiting, since);
            }
            return (AgentState::Idle, since + WAIT_MAX_S);
        }
        if age >= IDLE_S {
            return (AgentState::Idle, self.ts + IDLE_S);
        }
        match self.last {
            Last::Done | Last::Stopped => (AgentState::YourTurn, self.ts),
            _ => (AgentState::Working, if self.turn > 0.0 { self.turn.min(self.ts) } else { self.ts }),
        }
    }
}

impl Tail {
    /// v2 trails: what the session is doing at `now`, and since when (unix secs). A sub-agent
    /// that is out wins; then a tool call still running or finished in the last `LINGER_S`;
    /// otherwise the agent is thinking (generating).
    pub fn activity(&self, now: f64) -> (Activity, f64) {
        if let Some(&(_, at)) = self.tasks.first() {
            return (Activity::Delegating, at);
        }
        let (a, id, at) = self.act;
        let running = self.pending.iter().any(|p| p.0 == id);
        if a != Activity::None && a != Activity::Delegating && (running || now - at < LINGER_S) {
            return (a, at);
        }
        let since = if at > 0.0 { (at + LINGER_S).min(now).max(self.turn) } else { self.turn };
        (Activity::Thinking, since)
    }
}

/// v2 trails: several files of one session: a sub-agent out wins, else the latest activity.
pub fn merge_act(a: (Activity, f64), b: (Activity, f64)) -> (Activity, f64) {
    match (a.0 == Activity::Delegating, b.0 == Activity::Delegating) {
        (true, false) => a,
        (false, true) => b,
        _ if (a.0 == Activity::Thinking) != (b.0 == Activity::Thinking) => {
            if a.0 == Activity::Thinking {
                b
            } else {
                a
            }
        }
        _ if a.1 >= b.1 => a,
        _ => b,
    }
}

/// Several files of one session (main transcript + sub-agents): the most urgent state wins.
pub fn merge(a: (AgentState, f64), b: (AgentState, f64)) -> (AgentState, f64) {
    let rank = |s: AgentState| match s {
        AgentState::Waiting => 3,
        AgentState::Working => 2,
        AgentState::YourTurn => 1,
        AgentState::Idle => 0,
    };
    match rank(a.0).cmp(&rank(b.0)) {
        std::cmp::Ordering::Greater => a,
        std::cmp::Ordering::Less => b,
        // same state: the earliest start (waiting longest) for waiting, else the latest
        std::cmp::Ordering::Equal => {
            if a.0 == AgentState::Waiting {
                if a.1 <= b.1 { a } else { b }
            } else if a.1 >= b.1 {
                a
            } else {
                b
            }
        }
    }
}

/// Codex / Gemini: no cheap signal beyond recent activity.
pub fn by_activity(last_ts: f64, now: f64) -> (AgentState, f64) {
    if last_ts > 0.0 && now - last_ts < 120.0 { (AgentState::Working, last_ts) } else { (AgentState::Idle, last_ts + 120.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn call(ts: f64, id: u64, w: Wait) -> Entry {
        Entry { assistant: true, ts, calls: vec![(id, w)], ..Default::default() }
    }
    fn result(ts: f64, id: u64) -> Entry {
        Entry { ts, results: vec![id], ..Default::default() }
    }
    fn prompt(ts: f64) -> Entry {
        Entry { ts, prompt: true, ..Default::default() }
    }
    #[test]
    fn rules() {
        assert_eq!(wait_rule("AskUserQuestion", None), Wait::Now);
        assert_eq!(wait_rule("Edit", None), Wait::After(QUICK_S));
        assert_eq!(wait_rule("Bash", None), Wait::After(140.0));
        assert_eq!(wait_rule("Bash", Some(600_000.0)), Wait::After(620.0));
        assert_eq!(wait_rule("Task", None), Wait::Never);
        assert_eq!(wait_rule("mcp__x__y", None), Wait::After(OTHER_S));
    }
    #[test]
    fn turn_cycle() {
        let mut t = Tail::default();
        assert_eq!(t.state(100.0).0, AgentState::Idle);
        t.feed(&prompt(100.0));
        assert_eq!(t.state(101.0), (AgentState::Working, 100.0));
        t.feed(&call(102.0, 1, wait_rule("Read", None)));
        assert_eq!(t.state(104.0).0, AgentState::Working);
        // no result long after a quick call: a permission prompt
        assert_eq!(t.state(115.0), (AgentState::Waiting, 102.0));
        t.feed(&result(130.0, 1));
        assert_eq!(t.state(131.0), (AgentState::Working, 100.0));
        t.feed(&Entry { assistant: true, ts: 140.0, end_turn: true, ..Default::default() });
        assert_eq!(t.state(150.0), (AgentState::YourTurn, 140.0));
        assert_eq!(t.state(140.0 + IDLE_S + 1.0).0, AgentState::Idle);
    }
    #[test]
    fn questions_wait_at_once_and_long_tools_never_alarm() {
        let mut t = Tail::default();
        t.feed(&prompt(0.0));
        t.feed(&call(1.0, 7, wait_rule("AskUserQuestion", None)));
        assert_eq!(t.state(1.5), (AgentState::Waiting, 1.0));
        assert_eq!(t.state(WAIT_MAX_S + 5.0).0, AgentState::Idle);
        let mut t = Tail::default();
        t.feed(&prompt(0.0));
        t.feed(&call(1.0, 8, wait_rule("Bash", None)));
        assert_eq!(t.state(100.0).0, AgentState::Working);
        assert_eq!(t.state(150.0).0, AgentState::Waiting);
        let mut t = Tail::default();
        t.feed(&prompt(0.0));
        t.feed(&call(1.0, 9, wait_rule("Task", None)));
        assert_eq!(t.state(500.0).0, AgentState::Working);
    }
    #[test]
    fn a_turn_counts_once_it_ends_by_itself() {
        let end = |ts: f64| Entry { assistant: true, ts, end_turn: true, ..Default::default() };
        let mut t = Tail::default();
        let mut feed = |e: Entry| {
            let was = t.last;
            t.feed(&e);
            t.finished(was)
        };
        assert_eq!(feed(prompt(100.0)), None);
        assert_eq!(feed(call(102.0, 1, Wait::Never)), None);
        assert_eq!(feed(end(160.0)), Some((100.0, 160.0)));
        // (another block of the same answer)
        assert_eq!(feed(end(161.0)), None);
        // a quick answer, and a stopped turn
        feed(prompt(200.0));
        assert_eq!(feed(end(205.0)), None);
        feed(prompt(300.0));
        assert_eq!(feed(Entry { ts: 400.0, interrupted: true, ..Default::default() }), None);
    }
    #[test]
    fn interrupt_and_new_prompt_clear_pending() {
        let mut t = Tail::default();
        t.feed(&prompt(0.0));
        t.feed(&call(1.0, 3, wait_rule("Edit", None)));
        t.feed(&Entry { ts: 20.0, interrupted: true, ..Default::default() });
        assert_eq!(t.state(30.0), (AgentState::YourTurn, 20.0));
        t.feed(&prompt(40.0));
        assert_eq!(t.state(41.0), (AgentState::Working, 40.0));
    }
    #[test]
    fn merging() {
        let w = (AgentState::Waiting, 5.0);
        assert_eq!(merge((AgentState::Working, 1.0), w), w);
        assert_eq!(merge((AgentState::YourTurn, 9.0), (AgentState::Idle, 9.0)).0, AgentState::YourTurn);
        assert_eq!(merge((AgentState::Waiting, 2.0), w), (AgentState::Waiting, 2.0));
    }
}
