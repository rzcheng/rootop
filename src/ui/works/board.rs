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
    /// when the current state began (unix secs)
    pub since: f64,
    /// context fill 0..1, when known
    pub ctx: Option<f32>,
    /// ≈$ of the session so far, when its model is priced
    pub cost: Option<f64>,
    /// when the session began
    pub first: f64,
    /// the pending tool call ("Bash: rm -rf .cache/auth"), when known
    pub ask: Option<String>,
    pub branch: Option<String>,
    pub last_msg: Option<String>,
    pub prob: Prob,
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
    /// its colour's number: its own for as long as rootop runs
    pub hue: usize,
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
    pub quiet: usize,
    pub crashed: usize,
    pub limited: usize,
    pub cost_today: Option<f64>,
    pub per_hour: Option<f64>,
    /// work tokens today
    pub tokens: u64,
    /// work tokens a minute (the last 5 minutes)
    pub rate: f32,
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
}

/// The cabinet's memory: projects and sessions in the order they first came.
#[derive(Default, Debug, Clone)]
pub struct Order {
    hues: super::hues::Hues,
    projects: Vec<String>,
    ids: Vec<String>,
    /// the sky's projects, with their colours' numbers
    plots: Vec<(String, usize)>,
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
        since: if s.state_since > 0.0 { s.state_since } else { s.last_ts },
        ctx: sess.and_then(|x| x.fill()),
        cost: sess.and_then(|x| x.cost),
        first: sess.map(|x| x.first).filter(|f| *f > 0.0).unwrap_or(s.last_ts),
        ask: pk.and_then(|p| p.ask.clone()),
        branch: pk.and_then(|p| p.branch.clone()),
        last_msg: pk.and_then(|p| p.last_msg.clone()),
        prob: prob_of(s, now),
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
    order.hues.keep(&order.projects);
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
    };
    Board { agents: present, groups, plots, tickets, top }
}

/// How many colours the sky's projects share.
pub const PLOT_HUES: usize = 6;

/// The sky's projects. None changes place while it is there, or its colour.
fn plots(f: &Feed, order: &mut Order, agents: &[Agent], tickets: &[usize]) -> Vec<Plot> {
    let done = |p: &str| f.projects.get(p).map_or(0, |t| t.done);
    order.plots.retain(|(p, _)| done(p) > 0 || agents.iter().any(|a| &a.project == p));
    let mut idle: Vec<&String> = f.projects.iter().filter(|(p, t)| t.done > 0 && !p.is_empty() && !order.projects.contains(p)).map(|(p, _)| p).collect();
    idle.sort();
    for p in order.projects.iter().chain(idle) {
        if !order.plots.iter().any(|q| &q.0 == p) {
            // (a colour nobody has yet, else the one fewest share)
            let hue = (0..PLOT_HUES).min_by_key(|h| order.plots.iter().filter(|q| q.1 == *h).count()).unwrap_or(0);
            order.plots.push((p.clone(), hue));
        }
    }
    let hash: HashMap<u64, usize> = agents.iter().enumerate().map(|(i, a)| (crate::tokens::util::fnv(a.id.as_bytes()), i)).collect();
    order
        .plots
        .iter()
        .map(|(p, hue)| {
            let here: Vec<usize> = (0..agents.len()).filter(|&i| &agents[i].project == p).collect();
            let t = f.projects.get(p);
            Plot {
                name: p.clone(),
                hue: *hue,
                work: here.iter().copied().filter(|&i| matches!(agents[i].doing, Doing::Work(_))).collect(),
                waiting: tickets.iter().copied().filter(|i| here.contains(i)).collect(),
                crashed: here.iter().any(|&i| matches!(agents[i].prob, Prob::Crashed(_))),
                agents: here,
                cost: t.map(|t| t.cost_today).filter(|c| *c > 0.0),
                done: done(p),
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
            Some(Arc::new(Peek { title: Some(title.into()), ask: ask.map(String::from), branch: Some("feat/x".into()), last_msg: Some("Done.".into()), fail }))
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
        assert_eq!(first[2], ("docs-site".to_string(), 2, 0, 0, 1), "finished work, nobody here");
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
