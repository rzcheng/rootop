//! The board's model: who is on it, in what order, and what each one shows. Pure (no drawing,
//! no clock but `now`), so every rule here is tested on synthetic sessions.
//!
//! - **Who:** every session that is live (working, waiting, your turn) or was seen in the last
//!   hour ([`PRESENT_S`]).
//! - **The cabinet:** one drawer per agent, grouped by project, in the order they first came.
//!   It is never re-sorted: [`Order`] remembers the order across frames, and a newcomer joins the
//!   end of its project's group.
//! - **The rail:** everyone waiting on you: asking first, then finished; oldest first within each.
//! - **The top line:** how many need you, the oldest wait, how many ask, the quiet problems, and
//!   today's ≈$ with its rate per hour.

use crate::tokens::page::{Page, Sess};
use crate::tokens::peek::Fail;
use crate::tokens::state::Activity;
use crate::tokens::{AgentState, ProjTok, SessTok};
use std::collections::HashMap;

/// A session seen this recently (or live) has a drawer.
pub const PRESENT_S: f64 = 3600.0;
/// An idle session quiet this long is napping.
pub const NAP_S: f64 = 1200.0;
/// A working session with no output this long is stalled (quiet).
pub const STALL_S: f64 = 300.0;

/// What the board reads. `now`: unix seconds.
pub struct Feed<'a> {
    pub sessions: &'a [SessTok],
    pub page: &'a Page,
    pub projects: &'a HashMap<String, ProjTok>,
    pub total: &'a ProjTok,
    pub now: f64,
}

/// Why someone is on the rail.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wait {
    /// blocked on you: a permission or a question
    Ask,
    /// finished its turn: the next move is yours
    Done,
}

/// What a drawer's lamp and words say.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Doing {
    Wait(Wait),
    Work(Activity),
    Idle,
    Nap,
}

/// The quiet problems: drawn still and grey (waiting stays the only loud thing).
#[derive(Clone, PartialEq, Debug)]
pub enum Prob {
    None,
    /// working, but no output for this many seconds
    Stalled(f64),
    /// the last turn ended in an error this many seconds ago
    Crashed(f64),
    /// rate-limited; until this clock time ("4pm") when the message says, else ""
    Limited(String),
    /// compacting its context right now
    #[allow(dead_code)] // the logs show a compaction only once it is over
    Compacting,
}

#[derive(Clone, Debug)]
pub struct Agent {
    pub id: String,
    /// "claude", "codex", "gemini" …
    pub provider: String,
    pub project: String,
    /// its project's colour ([`super::hues::pair`])
    pub hue: u8,
    /// short model name ("opus-5.5"), or the family when the page doesn't list the session
    pub model: String,
    /// the task's name; until it is known its project and kind ("web-app Codex 2", see [`stand_in`])
    pub name: String,
    /// `name` is the task's own (not a stand-in)
    pub titled: bool,
    pub doing: Doing,
    /// the kind of its current / last tool call (what a waiting agent's pending call is)
    pub act: Activity,
    /// when that call began (unix secs)
    pub act_since: f64,
    /// when the current state began (unix secs)
    pub since: f64,
    /// context fill 0..1, when known
    pub ctx: Option<f32>,
    /// ≈$ of the session so far, when its model is priced
    pub cost: Option<f64>,
    /// its tool calls so far by kind ([`crate::tokens::source::TOOL_KINDS`])
    pub tools: [u32; 6],
    /// when the session began
    pub first: f64,
    /// the pending tool call ("Bash: rm -rf .cache/auth"), when known
    pub ask: Option<String>,
    pub branch: Option<String>,
    pub last_msg: Option<String>,
    pub prob: Prob,
    /// you put it off: so many seconds more ([`super::play`])
    pub put_off: Option<f64>,
}

impl Agent {
    pub fn waiting(&self) -> Option<Wait> {
        match self.doing {
            Doing::Wait(w) => Some(w),
            _ => None,
        }
    }
    /// Seconds waited (0 when not waiting).
    pub fn wait_age(&self, now: f64) -> f64 {
        if self.waiting().is_some() { (now - self.since).max(0.0) } else { 0.0 }
    }
}

/// One project's group in the cabinet.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    /// its colour ([`super::hues::pair`])
    pub hue: u8,
    pub n: usize,
    pub waiting: usize,
    /// ≈$ today
    pub cost: Option<f64>,
}

/// A project in the sky: its agents here, and what they finished today. It stays for the day, also
/// once nobody is left on it.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)] // (for the sky over the rooms)
pub struct Plot {
    pub name: String,
    /// its colour ([`super::hues::pair`])
    pub hue: u8,
    /// its agents (indices into [`Board::agents`]): all, those at work, those waiting on you (the
    /// longest wait first)
    pub agents: Vec<usize>,
    pub work: Vec<usize>,
    pub waiting: Vec<usize>,
    pub crashed: bool,
    /// ≈$ today
    pub cost: Option<f64>,
    /// turns finished today, and the latest few, newest first
    pub done: u32,
    pub fins: Vec<Fin>,
}

/// A finished turn, and whose it was, while that agent is here.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)] // (for the sky over the rooms)
pub struct Fin {
    /// when it ended (unix secs), how long it took
    pub end: f64,
    pub secs: f64,
    pub who: Option<usize>,
}

/// The top line's numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Top {
    pub agents: usize,
    pub need: usize,
    pub asking: usize,
    /// the longest wait, seconds
    pub oldest: f64,
    /// at work (the quiet ones are counted apart), and with nothing to do
    pub working: usize,
    pub idle: usize,
    pub quiet: usize,
    pub crashed: usize,
    pub limited: usize,
    pub cost_today: Option<f64>,
    pub per_hour: Option<f64>,
    /// work tokens today
    pub tokens: u64,
    /// work tokens a minute (the last 5 minutes)
    pub rate: f32,
    /// turns finished today, over all projects
    pub done: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Board {
    /// cabinet order: grouped by project, never re-sorted
    pub agents: Vec<Agent>,
    pub groups: Vec<Group>,
    /// every project with an agent here or work finished today, in the order they first came
    #[allow(dead_code)] // (for the sky over the rooms)
    pub plots: Vec<Plot>,
    /// the rail: indices into `agents`
    pub tickets: Vec<usize>,
    pub top: Top,
}

impl Board {
    pub fn find(&self, id: &str) -> Option<usize> {
        self.agents.iter().position(|a| a.id == id)
    }
    /// Turns a project finished today.
    pub fn done(&self, project: &str) -> u32 {
        self.plots.iter().find(|p| p.name == project).map_or(0, |p| p.done)
    }
}

/// The cabinet's memory: projects and sessions in the order they first came.
#[derive(Default, Debug, Clone)]
pub struct Order {
    hues: super::hues::Hues,
    projects: Vec<String>,
    ids: Vec<String>,
    /// the sky's projects
    plots: Vec<String>,
    /// the numbers of the sessions with a stand-in for a name: (session, stand-in, number), kept
    /// while it is here
    nums: Vec<(String, String, usize)>,
}

/// What to call a session with no title: its project and whose agent it is ("web-app Codex"),
/// short enough for a label with a number after it. None: nothing is known of it.
fn stand_in(s: &SessTok) -> Option<String> {
    let kind = match s.agent.as_str() {
        "" => return None,
        "chatgpt" => "ChatGPT".to_string(),
        a => crate::tokens::peek::capital(a),
    };
    // (one word: a label takes the first three)
    let project = crate::tokens::peek::one_line(&s.project.split_whitespace().collect::<Vec<_>>().join("-"), 14);
    Some(if project.is_empty() { format!("{kind} session") } else { format!("{project} {kind}") })
}

/// "◆a3f9c1": a session's short id (the app's usual tag).
pub fn short_id(id: &str) -> String {
    format!("◆{}", id.chars().take(6).collect::<String>())
}

fn doing_of(s: &SessTok, now: f64) -> Doing {
    match s.state {
        AgentState::Waiting => Doing::Wait(Wait::Ask),
        AgentState::YourTurn => Doing::Wait(Wait::Done),
        AgentState::Working => Doing::Work(s.activity),
        AgentState::Idle => {
            if now - s.last_ts >= NAP_S {
                Doing::Nap
            } else {
                Doing::Idle
            }
        }
    }
}

/// What is wrong, if anything. A failed turn counts once the session stopped working (a new
/// prompt after it clears it); a working session silent for `STALL_S` is quiet (a sub-agent
/// out is not: its own log carries on).
fn prob_of(s: &SessTok, now: f64) -> Prob {
    let fail = s.peek.as_ref().and_then(|p| p.fail.clone());
    match (s.state, fail) {
        (AgentState::Working, _) => {
            let quiet = now - s.log_ts.max(s.last_ts);
            if quiet >= STALL_S && s.activity != Activity::Delegating { Prob::Stalled(quiet) } else { Prob::None }
        }
        (_, Some(Fail::Limited(r))) => Prob::Limited(r.unwrap_or_default()),
        (_, Some(Fail::Error(at))) => Prob::Crashed((now - at).max(0.0)),
        _ => Prob::None,
    }
}

fn agent_of(s: &SessTok, sess: Option<&Sess>, now: f64) -> Agent {
    let doing = doing_of(s, now);
    let pk = s.peek.as_deref();
    Agent {
        id: s.id.clone(),
        provider: s.agent.clone(),
        project: if s.project.is_empty() { "(no project)".into() } else { s.project.clone() },
        model: sess.map(|x| x.model.clone()).filter(|m| !m.is_empty()).unwrap_or_else(|| s.model.clone()),
        hue: 0,
        titled: pk.is_some_and(|p| p.title.is_some()),
        name: pk.and_then(|p| p.title.clone()).or_else(|| stand_in(s)).unwrap_or_else(|| short_id(&s.id)),
        doing,
        act: s.activity,
        act_since: s.act_since,
        tools: sess.map_or([0; 6], |x| x.tools),
        since: if s.state_since > 0.0 { s.state_since } else { s.last_ts },
        ctx: sess.and_then(|x| x.fill()),
        cost: sess.and_then(|x| x.cost),
        first: sess.map(|x| x.first).filter(|f| *f > 0.0).unwrap_or(s.last_ts),
        ask: pk.and_then(|p| p.ask.clone()),
        branch: pk.and_then(|p| p.branch.clone()),
        last_msg: pk.and_then(|p| p.last_msg.clone()),
        prob: prob_of(s, now),
        put_off: None,
    }
}

/// Work tokens over the last 60 minutes, from the page's local-hour buckets: this hour so far
/// plus the unexpired part of the one before. None when the page has no hours (a demo page).
fn last_hour(p: &Page, now: f64) -> Option<u64> {
    let today = p.hours.last()?;
    let h = p.hour as usize % 24;
    let into = (now as i64 + crate::tokens::util::utc_offset(now as i64)).rem_euclid(3600) as f64 / 3600.0;
    let before = if h > 0 { today[h - 1] } else { p.hours.iter().rev().nth(1).map_or(0, |d| d[23]) };
    Some(today[h] + (before as f64 * (1.0 - into)).round() as u64)
}

/// Build the board from the summary. `order` keeps the cabinet's order across calls.
pub fn build(f: &Feed, order: &mut Order) -> Board {
    let now = f.now;
    let by_id: HashMap<&str, &Sess> = f.page.sess.iter().map(|s| (s.id.as_str(), s)).collect();
    let mut present: Vec<Agent> = f
        .sessions
        .iter()
        .filter(|s| s.state != AgentState::Idle || now - s.last_ts < PRESENT_S)
        .map(|s| agent_of(s, by_id.get(s.id.as_str()).copied(), now))
        .collect();
    // newcomers join in the order they began (a stable first order on the very first call)
    present.sort_by(|a, b| a.first.total_cmp(&b.first).then(a.id.cmp(&b.id)));
    order.ids.retain(|id| present.iter().any(|a| &a.id == id));
    for a in &present {
        if !order.ids.contains(&a.id) {
            order.ids.push(a.id.clone());
        }
    }
    // those with no title, told apart: the second of a kind in a project is "… 2", for as long as it
    // is here
    order.nums.retain(|n| present.iter().any(|a| a.id == n.0 && !a.titled && a.name == n.1));
    for a in present.iter_mut().filter(|a| !a.titled) {
        let k = match order.nums.iter().find(|n| n.0 == a.id) {
            Some(n) => n.2,
            None => {
                let k = (1..).find(|k| !order.nums.iter().any(|n| n.1 == a.name && n.2 == *k)).expect("a free number");
                order.nums.push((a.id.clone(), a.name.clone(), k));
                k
            }
        };
        if k > 1 {
            a.name = format!("{} {k}", a.name);
        }
    }
    order.projects.retain(|p| present.iter().any(|a| &a.project == p));
    for id in &order.ids {
        let p = &present.iter().find(|a| &a.id == id).expect("present").project;
        if !order.projects.contains(p) {
            order.projects.push(p.clone());
        }
    }
    let mut all = order.projects.clone();
    let mut left: Vec<&String> = f.projects.iter().filter(|(p, t)| t.done > 0 && !p.is_empty() && !all.contains(p)).map(|(p, _)| p).collect();
    left.sort();
    all.extend(left.into_iter().cloned());
    order.hues.keep(&all);
    order.plots.retain(|p| all.contains(p));
    order.plots.extend(all.into_iter().filter(|p| !order.plots.contains(p)).collect::<Vec<_>>());
    for a in &mut present {
        a.hue = order.hues.of(&a.project);
    }
    let rank: HashMap<&str, usize> = order.ids.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
    let prank: HashMap<&str, usize> = order.projects.iter().enumerate().map(|(i, p)| (p.as_str(), i)).collect();
    present.sort_by_key(|a| (prank[a.project.as_str()], rank[a.id.as_str()]));
    let groups = order
        .projects
        .iter()
        .map(|p| {
            let mine = present.iter().filter(|a| &a.project == p);
            Group {
                name: p.clone(),
                hue: order.hues.of(p),
                n: mine.clone().count(),
                waiting: mine.filter(|a| a.waiting().is_some()).count(),
                cost: f.projects.get(p).map(|t| t.cost_today).filter(|c| *c > 0.0),
            }
        })
        .collect();
    let mut tickets: Vec<usize> = (0..present.len()).filter(|&i| present[i].waiting().is_some()).collect();
    tickets.sort_by(|&a, &b| {
        let (x, y) = (&present[a], &present[b]);
        (x.waiting() != Some(Wait::Ask)).cmp(&(y.waiting() != Some(Wait::Ask))).then(x.since.total_cmp(&y.since)).then(x.id.cmp(&y.id))
    });
    let plots = plots(f, order, &present, &tickets);
    let cost_today = (f.total.cost_today > 0.0).then_some(f.total.cost_today);
    let work = f.total.today.work();
    // spend over the last hour at today's price per token (the 5-minute rate swings too much)
    let hour = last_hour(f.page, now).map(|t| t as f64).unwrap_or(f.total.rate as f64 * 60.0);
    let per_hour = cost_today.filter(|_| work > 0 && hour > 0.0).map(|c| c / work as f64 * hour);
    let top = Top {
        agents: present.len(),
        need: tickets.len(),
        asking: tickets.iter().filter(|&&i| present[i].waiting() == Some(Wait::Ask)).count(),
        oldest: tickets.iter().map(|&i| present[i].wait_age(now)).fold(0.0, f64::max),
        quiet: present.iter().filter(|a| matches!(a.prob, Prob::Stalled(_))).count(),
        crashed: present.iter().filter(|a| matches!(a.prob, Prob::Crashed(_))).count(),
        limited: present.iter().filter(|a| matches!(a.prob, Prob::Limited(_))).count(),
        cost_today,
        per_hour,
        tokens: work,
        rate: f.total.rate,
        working: present.iter().filter(|a| matches!(a.doing, Doing::Work(_)) && !matches!(a.prob, Prob::Stalled(_))).count(),
        idle: present.iter().filter(|a| matches!(a.doing, Doing::Idle | Doing::Nap) && !matches!(a.prob, Prob::Crashed(_) | Prob::Limited(_))).count(),
        done: plots.iter().map(|p| p.done).sum(),
    };
    Board { agents: present, groups, plots, tickets, top }
}

/// The sky's projects. None changes place while it is there, or its colour.
fn plots(f: &Feed, order: &Order, agents: &[Agent], tickets: &[usize]) -> Vec<Plot> {
    let hash: HashMap<u64, usize> = agents.iter().enumerate().map(|(i, a)| (crate::tokens::util::fnv(a.id.as_bytes()), i)).collect();
    order
        .plots
        .iter()
        .map(|p| {
            let here: Vec<usize> = (0..agents.len()).filter(|&i| &agents[i].project == p).collect();
            let t = f.projects.get(p);
            Plot {
                name: p.clone(),
                hue: order.hues.of(p),
                work: here.iter().copied().filter(|&i| matches!(agents[i].doing, Doing::Work(_))).collect(),
                waiting: tickets.iter().copied().filter(|i| here.contains(i)).collect(),
                crashed: here.iter().any(|&i| matches!(agents[i].prob, Prob::Crashed(_))),
                agents: here,
                cost: t.map(|t| t.cost_today).filter(|c| *c > 0.0),
                done: t.map_or(0, |t| t.done),
                fins: t.map_or(vec![], |t| t.fins.iter().map(|x| Fin { end: x.end, secs: x.secs, who: hash.get(&x.sess).copied() }).collect()),
            }
        })
        .collect()
}

// ------------------------------------------------------------------ words

/// A wait's age, short ("36s", "9m", "2h").
pub fn age(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s < 60 {
        format!("{}s", s.max(1))
    } else if s < 3600 {
        format!("{}m", s / 60)
    } else {
        format!("{}h", s / 3600)
    }
}

/// What a working agent is doing, in one word.
pub fn verb(a: Activity) -> &'static str {
    match a {
        Activity::Writing => "write",
        Activity::Reading => "read",
        Activity::Thinking => "think",
        Activity::Running => "run",
        Activity::Web => "web",
        Activity::Delegating => "helpers",
        Activity::None => "work",
    }
}

/// What a row says someone is at, short: what is asked of you, "your turn", what is wrong, or what
/// it does now.
pub fn now_at(a: &Agent) -> String {
    if let Some(s) = a.put_off {
        return format!("back in {}", age((s / 60.0).ceil() * 60.0));
    }
    match (&a.prob, a.doing) {
        (_, Doing::Wait(Wait::Ask)) => match (&a.ask, ask_verb(a)) {
            (Some(s), _) => s.trim_start_matches("asks: ").to_string(),
            (None, Some(v)) => format!("asks to {v}"),
            _ => "asks you".into(),
        },
        (Prob::Crashed(_), _) => "crashed".into(),
        (Prob::Limited(r), _) if r.is_empty() => "rate limited".into(),
        (Prob::Limited(r), _) => format!("limited till {r}"),
        (Prob::Compacting, _) => "compacting".into(),
        (_, Doing::Wait(Wait::Done)) => "your turn".into(),
        (Prob::Stalled(_), _) => "quiet".into(),
        (_, Doing::Work(k)) => at_work(k).into(),
        (_, Doing::Idle) => "idle".into(),
        (_, Doing::Nap) => "asleep".into(),
    }
}

/// How long a row's state has lasted (seconds).
pub fn now_for(a: &Agent, now: f64) -> f64 {
    match a.prob {
        Prob::Stalled(s) | Prob::Crashed(s) if a.waiting().is_none() => s,
        _ => (now - a.since).max(0.0),
    }
}

/// What a working agent is doing, as a row says it.
fn at_work(a: Activity) -> &'static str {
    match a {
        Activity::Writing => "writing",
        Activity::Reading => "reading",
        Activity::Thinking => "thinking",
        Activity::Running => "running",
        Activity::Web => "on the web",
        Activity::Delegating => "with helpers",
        Activity::None => "working",
    }
}

/// What it has been doing so far: its tool calls by kind, the most first ("42 runs, 18 edits").
/// None: no calls counted.
pub fn so_far(a: &Agent) -> Option<String> {
    const ONE: [&str; 6] = ["read", "edit", "run", "web look", "helper", "other"];
    let mut v: Vec<(u32, &str)> = a.tools.iter().copied().zip(ONE).filter(|t| t.0 > 0).collect();
    v.sort_by_key(|t| std::cmp::Reverse(t.0));
    (!v.is_empty()).then(|| v.iter().take(4).map(|(n, w)| format!("{n} {w}{}", if *n == 1 { "" } else { "s" })).collect::<Vec<_>>().join(" · "))
}

/// The order of a list of everyone: those waiting on you in ticket order, then those in trouble,
/// then the working, the idle, the sleeping, each kind in the board's own order (by project). With
/// a project in focus its own come first. Each with its ticket number.
pub fn listed(b: &Board, focus: Option<&str>) -> Vec<(usize, Option<usize>)> {
    let rank = |a: &Agent| match (&a.prob, a.doing) {
        (_, Doing::Wait(_)) => 0,
        (Prob::Crashed(_) | Prob::Limited(_) | Prob::Stalled(_), _) => 1,
        (_, Doing::Work(_)) => 2,
        (_, Doing::Idle) => 3,
        _ => 4,
    };
    let mut v: Vec<(usize, Option<usize>)> = b.tickets.iter().enumerate().map(|(n, &i)| (i, Some(n + 1))).collect();
    v.extend((0..b.agents.len()).filter(|i| !b.tickets.contains(i)).map(|i| (i, None)));
    v.sort_by_key(|&(i, _)| (focus.is_some_and(|f| f != b.agents[i].project), rank(&b.agents[i])));
    v
}

/// "$7.37", "$14", "$1.2k".
pub fn money(v: f64) -> String {
    if v >= 9_999.5 {
        format!("${:.0}k", v / 1000.0)
    } else if v >= 999.5 {
        format!("${:.1}k", v / 1000.0)
    } else if v >= 99.95 {
        format!("${v:.0}")
    } else {
        format!("${v:.2}")
    }
}

/// The rail's one line for a ticket: the ask, or what finished.
pub fn ask_line(a: &Agent) -> String {
    match (a.waiting(), &a.ask) {
        (Some(Wait::Ask), Some(s)) => s.clone(),
        (Some(Wait::Ask), None) => match ask_verb(a) {
            Some(v) => format!("asks you · {v}"),
            None => "asks you".into(),
        },
        (Some(Wait::Done), _) => match &a.last_msg {
            Some(m) => format!("done · {m}"),
            None => "done · your turn".into(),
        },
        (None, _) => String::new(),
    }
}

/// The kind of tool a waiting agent stopped at, when the log said (its pending call's kind).
fn ask_verb(a: &Agent) -> Option<&'static str> {
    match a.act {
        Activity::None | Activity::Thinking | Activity::Delegating => None,
        k => Some(verb(k)),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sess(id: &str, project: &str, state: AgentState, since_ago: f64, now: f64) -> SessTok {
        SessTok {
            agent: "claude".into(),
            id: id.into(),
            project: project.into(),
            model: "opus".into(),
            today: 10_000,
            rate: 100.0,
            last_ts: now - 5.0,
            state,
            state_since: now - since_ago,
            activity: Activity::Thinking,
            act_since: now - 3.0,
            log_ts: now - 5.0,
            peek: None,
        }
    }

    #[test]
    fn peeks_name_ask_and_flag_problems() {
        use crate::tokens::peek::Peek;
        use std::sync::Arc;
        let now = 1_000_000.0;
        let pk = |title: &str, ask: Option<&str>, fail: Option<Fail>| {
            Some(Arc::new(Peek {
                title: Some(title.into()),
                ask: ask.map(String::from),
                branch: Some("feat/x".into()),
                last_msg: Some("Done.".into()),
                fail,
                story: None,
            }))
        };
        let mut s = vec![
            sess("a", "web-app", AgentState::Waiting, 30.0, now),
            sess("b", "web-app", AgentState::YourTurn, 30.0, now),
            sess("c", "web-app", AgentState::YourTurn, 30.0, now),
            sess("d", "web-app", AgentState::Working, 900.0, now),
            sess("e", "web-app", AgentState::Working, 900.0, now),
            sess("f", "web-app", AgentState::Working, 900.0, now),
        ];
        s[0].peek = pk("Fix the login redirect", Some("run cargo test"), None);
        s[1].peek = pk("Add a billing page", None, Some(Fail::Limited(Some("4pm".into()))));
        s[2].peek = pk("Shrink the bundle", None, Some(Fail::Error(now - 60.0)));
        // d: silent for 6 minutes while working; e: the same, but a sub-agent is out
        s[3].last_ts = now - 360.0;
        s[3].log_ts = now - 360.0;
        s[4].last_ts = now - 360.0;
        s[4].log_ts = now - 360.0;
        s[4].activity = Activity::Delegating;
        // f: working again after a failed turn: the failure no longer counts
        s[5].peek = pk("Retry", None, Some(Fail::Error(now - 600.0)));
        let (p, m, t) = (Page::default(), HashMap::new(), ProjTok::default());
        let b = build(&feed(&s, &p, &m, &t, now), &mut Order::default());
        let ag = |id: &str| &b.agents[b.find(id).unwrap()];
        assert_eq!(ag("a").name, "Fix the login redirect");
        assert_eq!(ask_line(ag("a")), "run cargo test");
        assert_eq!(ag("a").branch.as_deref(), Some("feat/x"));
        assert_eq!(ag("b").prob, Prob::Limited("4pm".into()));
        assert_eq!(ag("c").prob, Prob::Crashed(60.0));
        assert_eq!(ag("d").prob, Prob::Stalled(360.0));
        assert_eq!(ag("e").prob, Prob::None);
        assert_eq!(ag("f").prob, Prob::None);
        assert_eq!((ag("d").name.as_str(), ag("d").titled), ("web-app Claude", false), "no title: its project and kind");
        assert_eq!(b.top.quiet, 1);
    }

    #[test]
    fn a_session_with_no_title_has_a_readable_name_of_its_own() {
        let now = 1_000_000.0;
        let mut s: Vec<SessTok> = [
            ("a", "web-app", "codex"),
            ("b", "web-app", "codex"),
            ("c", "web-app", "gemini"),
            ("d", "", "chatgpt"),
            ("e", "a-project-with-a-long-name", "codex"),
        ]
        .map(|(id, p, agent)| SessTok { agent: agent.into(), ..sess(id, p, AgentState::Idle, 10.0, now) })
        .to_vec();
        let (p, m, t) = (Page::default(), HashMap::new(), ProjTok::default());
        let mut o = Order::default();
        let names = |s: &[SessTok], o: &mut Order| {
            let b = build(&feed(s, &p, &m, &t, now), o);
            s.iter().map(|x| b.agents[b.find(&x.id).unwrap()].name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names(&s, &mut o), ["web-app Codex", "web-app Codex 2", "web-app Gemini", "ChatGPT session", "a-project-wit… Codex"]);
        // (the label over its worker says all of it)
        for n in names(&s, &mut o) {
            assert_eq!(crate::ui::works::draw::gist(&n), n);
        }
        // the first gets its title: the second keeps its name, and the next one in takes the free one
        s[0].peek = Some(std::sync::Arc::new(crate::tokens::peek::Peek { title: Some("Shrink the bundle".into()), ..Default::default() }));
        assert_eq!(names(&s, &mut o)[..2], ["Shrink the bundle", "web-app Codex 2"]);
        s.push(SessTok { agent: "codex".into(), ..sess("f", "web-app", AgentState::Idle, 10.0, now) });
        assert_eq!(names(&s, &mut o)[5], "web-app Codex");
    }

    fn feed<'a>(s: &'a [SessTok], p: &'a Page, m: &'a HashMap<String, ProjTok>, t: &'a ProjTok, now: f64) -> Feed<'a> {
        Feed { sessions: s, page: p, projects: m, total: t, now }
    }

    #[test]
    fn a_plot_stays_for_the_day_in_its_place_and_colour() {
        let now = 1_000_000.0;
        let s = vec![sess("a", "web-app", AgentState::Working, 5.0, now), sess("b", "demo-lab", AgentState::Waiting, 5.0, now)];
        let fin = crate::tokens::Finish { end: now - 60.0, secs: 90.0, sess: crate::tokens::util::fnv(b"a") };
        let of = |done: u32, fins| ProjTok { done, fins, ..Default::default() };
        let mut m: HashMap<String, ProjTok> = [("web-app".to_string(), of(2, vec![fin])), ("docs-site".to_string(), of(1, vec![]))].into();
        let (p, t, mut o) = (Page::default(), ProjTok::default(), Order::default());
        let b = build(&feed(&s, &p, &m, &t, now), &mut o);
        let see = |b: &Board| b.plots.iter().map(|q| (q.name.clone(), q.hue, q.work.len(), q.waiting.len(), q.done)).collect::<Vec<_>>();
        let first = see(&b);
        assert_eq!(first.len(), 3);
        assert_eq!(first[2], ("docs-site".to_string(), first[2].1, 0, 0, 1), "finished work, nobody here");
        let w = b.plots.iter().find(|q| q.name == "web-app").unwrap();
        assert_eq!(b.agents[w.fins[0].who.unwrap()].id, "a");
        // everyone leaves: only those with work done today stay, where they were
        let b = build(&feed(&[], &p, &m, &t, now), &mut o);
        let left: Vec<_> = see(&b).into_iter().map(|q| (q.0, q.1)).collect();
        assert_eq!(left, first.iter().filter(|q| q.4 > 0).map(|q| (q.0.clone(), q.1)).collect::<Vec<_>>());
        // a new day
        m.clear();
        assert!(build(&feed(&[], &p, &m, &t, now), &mut o).plots.is_empty());
    }

    #[test]
    fn the_list_is_waiting_troubled_working_idle_and_a_focus_comes_first() {
        let now = 1_000_000.0;
        use AgentState::*;
        let mut s = vec![
            sess("idle", "web-app", Idle, 60.0, now),
            sess("work", "web-app", Working, 60.0, now),
            sess("quiet", "demo-lab", Working, 900.0, now),
            sess("turn", "demo-lab", YourTurn, 900.0, now),
            sess("asks", "web-app", Waiting, 20.0, now),
            sess("nap", "demo-lab", Idle, 60.0, now),
            sess("work2", "demo-lab", Working, 60.0, now),
        ];
        s[2].last_ts = now - 400.0;
        s[2].log_ts = now - 400.0;
        s[5].last_ts = now - NAP_S - 5.0;
        let (p, m, t) = (Page::default(), HashMap::new(), ProjTok::default());
        let b = build(&feed(&s, &p, &m, &t, now), &mut Order::default());
        let ids = |f: Option<&str>| listed(&b, f).into_iter().map(|(i, n)| (b.agents[i].id.as_str(), n)).collect::<Vec<_>>();
        let all = ids(None);
        assert_eq!(all[..3], [("asks", Some(1)), ("turn", Some(2)), ("quiet", None)]);
        assert_eq!(all[5..], [("idle", None), ("nap", None)]);
        // the numbers stay whoever comes first
        let lab = ids(Some("demo-lab"));
        assert_eq!(lab, [("turn", Some(2)), ("quiet", None), ("work2", None), ("nap", None), ("asks", Some(1)), ("work", None), ("idle", None)]);
        let say = |id: &str| now_at(&b.agents[b.find(id).unwrap()]);
        assert_eq!([say("asks"), say("turn"), say("quiet"), say("work"), say("nap")], ["asks you", "your turn", "quiet", "thinking", "asleep"]);
        assert_eq!(now_for(&b.agents[b.find("quiet").unwrap()], now), 400.0);
        assert_eq!((b.top.working, b.top.idle, b.top.quiet), (2, 2, 1));
    }

    #[test]
    fn the_rail_puts_asking_first_then_finished_oldest_first() {
        let now = 1_000_000.0;
        use AgentState::*;
        let s = vec![
            sess("d1", "web-app", YourTurn, 500.0, now),
            sess("a1", "demo-lab", Waiting, 30.0, now),
            sess("w1", "demo-lab", Working, 10.0, now),
            sess("d2", "web-app", YourTurn, 60.0, now),
            sess("a2", "api-server", Waiting, 400.0, now),
        ];
        let (p, m, t) = (Page::default(), HashMap::new(), ProjTok::default());
        let b = build(&feed(&s, &p, &m, &t, now), &mut Order::default());
        let ids: Vec<&str> = b.tickets.iter().map(|&i| b.agents[i].id.as_str()).collect();
        assert_eq!(ids, ["a2", "a1", "d1", "d2"]);
        assert_eq!((b.top.need, b.top.asking), (4, 2));
        assert_eq!(b.top.oldest, 500.0);
    }

    #[test]
    fn the_cabinet_never_re_sorts_and_newcomers_join_their_project() {
        let now = 1_000_000.0;
        use AgentState::*;
        let mut s = vec![sess("p1", "web-app", Working, 10.0, now), sess("q1", "demo-lab", Working, 10.0, now), sess("p2", "web-app", Idle, 10.0, now)];
        let (p, m, t) = (Page::default(), HashMap::new(), ProjTok::default());
        let mut o = Order::default();
        let b = build(&feed(&s, &p, &m, &t, now), &mut o);
        let ids = |b: &Board| b.agents.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        let first = ids(&b);
        // grouped by project: each project's agents together
        let projs: Vec<&str> = b.agents.iter().map(|a| a.project.as_str()).collect();
        let mut seen: Vec<&str> = vec![];
        for p in &projs {
            if seen.last() != Some(p) {
                assert!(!seen.contains(p), "{p} split in two: {projs:?}");
                seen.push(p);
            }
        }
        // states change, a wait starts: same order
        s[0].state = Waiting;
        s[2].state = Working;
        s.reverse();
        let b = build(&feed(&s, &p, &m, &t, now + 5.0), &mut o);
        assert_eq!(ids(&b), first);
        // a newcomer in web-app joins the end of web-app's group
        s.push(sess("p3", "web-app", Working, 1.0, now));
        let b = build(&feed(&s, &p, &m, &t, now + 6.0), &mut o);
        let i3 = b.find("p3").unwrap();
        assert_eq!(b.agents[i3 - 1].project, "web-app");
        assert!(b.agents.get(i3 + 1).is_none_or(|a| a.project != "web-app"));
        // one leaves: the rest keep their order
        s.retain(|x| x.id != "q1");
        let b = build(&feed(&s, &p, &m, &t, now + 7.0), &mut o);
        let mut want = first.clone();
        want.retain(|x| x != "q1");
        want.insert(want.iter().position(|x| x == "p2").unwrap() + 1, "p3".into());
        assert_eq!(ids(&b), want);
    }

    #[test]
    fn old_idle_sessions_leave_the_board_and_quiet_ones_nap() {
        let now = 1_000_000.0;
        let mut a = sess("a", "x", AgentState::Idle, 10.0, now);
        a.last_ts = now - PRESENT_S - 1.0;
        let mut b = sess("b", "x", AgentState::Idle, 10.0, now);
        b.last_ts = now - NAP_S - 1.0;
        let c = sess("c", "x", AgentState::Idle, 10.0, now);
        let s = vec![a, b, c];
        let (p, m, t) = (Page::default(), HashMap::new(), ProjTok::default());
        let bd = build(&feed(&s, &p, &m, &t, now), &mut Order::default());
        assert!(bd.find("a").is_none());
        assert_eq!(bd.agents[bd.find("b").unwrap()].doing, Doing::Nap);
        assert_eq!(bd.agents[bd.find("c").unwrap()].doing, Doing::Idle);
    }

    #[test]
    fn spend_per_hour_follows_the_last_hour() {
        let now = 1_000_000.0;
        let s = vec![sess("a", "x", AgentState::Working, 10.0, now)];
        let p = Page::default();
        let mut t = ProjTok { cost_today: 10.0, rate: 1000.0, ..Default::default() };
        t.today.output = 100_000;
        let m = HashMap::new();
        let b = build(&feed(&s, &p, &m, &t, now), &mut Order::default());
        // $10 per 100k tokens, 1k tokens a minute: $0.10 a minute, $6 an hour
        assert!((b.top.per_hour.unwrap() - 6.0).abs() < 1e-9);
        // with hour buckets it is the last 60 minutes: all of this hour, the rest of the last
        let mut p = Page { hour: 10, hours: vec![[0; 24]], ..Default::default() };
        p.hours[0][9] = 60_000;
        p.hours[0][10] = 30_000;
        let off = crate::tokens::util::utc_offset(now as i64) as f64;
        let into = (now + off).rem_euclid(3600.0) / 3600.0;
        let b = build(&feed(&s, &p, &m, &t, now), &mut Order::default());
        let want = 10.0 / 100_000.0 * (30_000.0 + (60_000.0 * (1.0 - into)).round());
        assert!((b.top.per_hour.unwrap() - want).abs() < 1e-9);
        assert_eq!(age(36.4), "36s");
        assert_eq!(age(9.0 * 60.0 + 5.0), "9m");
        assert_eq!(money(14.75), "$14.75");
    }
}
