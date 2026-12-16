//! A made-up crowd for `--demo` and the tests: 30 agents across four made-up projects
//! (`demo-lab`, `web-app`, `api-server`, `docs-site`), scripted on the clock so people start and
//! stop waiting, napping and working. Nothing here is real.

use crate::tokens::detail::Slot;
use crate::tokens::page::{Live, Page, Sess, day_start};
use crate::tokens::peek::{Fail, Peek};
use crate::tokens::state::Activity;
use crate::tokens::util;
use crate::tokens::{AgentState, ProjTok, SessTok};
use std::collections::HashMap;
use std::sync::Arc;

/// (project, provider, model family, short model)
const ROSTER: [(&str, &str, &str, &str); 30] = [
    ("demo-lab", "claude", "opus", "opus-5.5"),
    ("demo-lab", "claude", "opus", "opus-5.5"),
    ("demo-lab", "claude", "sonnet", "sonnet-5.5"),
    ("demo-lab", "codex", "gpt-6", "gpt-6.1"),
    ("demo-lab", "claude", "opus", "opus-5.5"),
    ("demo-lab", "claude", "sonnet", "sonnet-5.5"),
    ("demo-lab", "claude", "opus", "opus-5.5"),
    ("demo-lab", "claude", "opus", "opus-5.5"),
    ("demo-lab", "gemini", "gemini-pro", "gemini-2.5-pro"),
    ("demo-lab", "claude", "sonnet", "sonnet-5.5"),
    ("web-app", "claude", "opus", "opus-5.5"),
    ("web-app", "claude", "sonnet", "sonnet-5.5"),
    ("web-app", "claude", "opus", "opus-5.5"),
    ("web-app", "codex", "gpt-6", "gpt-6.1"),
    ("web-app", "claude", "opus", "opus-5.5"),
    ("web-app", "claude", "sonnet", "sonnet-5.5"),
    ("web-app", "claude", "opus", "opus-5.5"),
    ("web-app", "claude", "haiku", "haiku-5.5"),
    ("api-server", "claude", "opus", "opus-5.5"),
    ("api-server", "claude", "opus", "opus-5.5"),
    ("api-server", "claude", "sonnet", "sonnet-5.5"),
    ("api-server", "claude", "sonnet", "sonnet-5.5"),
    ("api-server", "codex", "gpt-6", "gpt-6.1"),
    ("api-server", "claude", "opus", "opus-5.5"),
    ("api-server", "claude", "opus", "opus-5.5"),
    ("docs-site", "claude", "haiku", "haiku-5.5"),
    ("docs-site", "claude", "sonnet", "sonnet-5.5"),
    ("docs-site", "gemini", "gemini-pro", "gemini-2.5-pro"),
    ("docs-site", "claude", "sonnet", "sonnet-5.5"),
    ("docs-site", "claude", "opus", "opus-5.5"),
];

/// Made-up task names, one per agent.
const TASKS: [&str; 30] = [
    "Sweep the learning-rate grid",
    "Plot the loss curves",
    "Tidy the data loader",
    "Port the eval script",
    "Fix the flaky seed test",
    "Write the ablation table",
    "Cache the tokenizer",
    "Profile the training step",
    "Summarize the run logs",
    "Add checkpoint resume",
    "Fix the login redirect",
    "Dark mode for settings",
    "Speed up the search box",
    "Migrate to the new router",
    "Add a billing page",
    "Shrink the bundle",
    "Write the onboarding tour",
    "Fix date formatting",
    "Add a health endpoint",
    "Rate-limit the upload API",
    "Paginate the orders query",
    "Retry failed webhooks",
    "Add request tracing",
    "Split the user service",
    "Fix the N+1 in reports",
    "Proofread the guides",
    "Add API reference pages",
    "Fix broken links",
    "Write the changelog",
    "Add a search index",
];

/// What agent `i` asks when it waits on you, by what it was doing.
fn ask(i: usize, act: Activity) -> String {
    match act {
        Activity::Running => ["run cargo test --workspace", "run npm run build", "run python train.py --lr 3e-4", "run git push origin HEAD"][i % 4].into(),
        Activity::Writing => ["edit layout.rs", "write migrations/0042.sql", "edit settings.tsx", "edit loader.py"][i % 4].into(),
        Activity::Web => "fetch docs.example.com".into(),
        _ => ["asks: Which chart style?", "a plan to approve", "asks: Keep the old route?"][i % 3].into(),
    }
}

/// The demo's peek for agent `i`: Gemini reports none (its fields say "needs data"); one agent
/// is rate-limited and one hit an API error.
fn peek(i: usize, agent: &str, state: AgentState, act: Activity, t: f64) -> Option<Arc<Peek>> {
    if agent == "gemini" {
        return None;
    }
    let task = TASKS[i];
    let slug: String = task.to_lowercase().split_whitespace().take(3).collect::<Vec<_>>().join("-");
    let last = match state {
        AgentState::YourTurn => ["Done: all tests pass.", "Pushed the branch; ready for review.", "Finished, with one open question."][i % 3],
        AgentState::Waiting => "I need your go-ahead for the next step.",
        _ => ["Reading the failing test first.", "Two files left to update.", "The numbers look right now."][i % 3],
    };
    let fail = match i {
        17 => Some(Fail::Limited(Some("4pm".into()))),
        26 => Some(Fail::Error(t - 140.0)),
        _ => None,
    };
    Some(Arc::new(Peek {
        title: Some(task.into()),
        ask: (state == AgentState::Waiting).then(|| ask(i, act)),
        branch: Some(format!("{}/{slug}", if i.is_multiple_of(3) { "fix" } else { "feat" })),
        last_msg: Some(last.into()),
        fail,
        story: None,
    }))
}

/// A stable 0..1 from a seed.
fn h01(seed: u64) -> f64 {
    let mut h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xcbf2_9ce4_8422_2325;
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    (h % 10_000) as f64 / 10_000.0
}

/// A made-up session id ("a3f9c1d2"-like hex), unique per agent: the hash is an f32, so its
/// low 7 bits are zero and two agents can share it; the index goes in those bits.
pub fn id(i: usize) -> String {
    format!("{:08x}", ((h01(i as u64 * 7 + 3) * 4.0e9) as u64 ^ 0x5a17_0000) ^ (i as u64 & 0x7f))
}

/// Agent `i`'s state at `t`: each works in cycles of its own length and, near the end of a
/// cycle, asks you something or finishes its turn. A few sit idle or nap the whole time.
fn script(i: usize, t: f64) -> (AgentState, f64, Activity, f64) {
    use Activity::*;
    match i {
        // napping and idle the whole time
        // (each wakes for a moment every half hour / quarter hour: the quiet times stay in range)
        2 | 25 => {
            let since = (t / 1800.0).floor() * 1800.0 - 1300.0 - i as f64 * 7.0;
            return (AgentState::Idle, since, None, since);
        }
        17 | 26 => {
            let since = (t / 900.0).floor() * 900.0 - 120.0 - i as f64 * 3.0;
            return (AgentState::Idle, since, None, since);
        }
        _ => {}
    }
    let per = 140.0 + 260.0 * h01(i as u64 * 13 + 1);
    let off = per * h01(i as u64 * 31 + 5);
    let k = ((t + off) / per).floor();
    let u = (t + off) / per - k;
    let start = t - u * per;
    // the last part of a cycle is a wait: asking for most, a finished turn for some
    let wait_from = 0.80 - 0.10 * h01(i as u64 * 17 + k as u64);
    if u >= wait_from {
        let ask = h01(i as u64 * 41 + k as u64) < 0.6;
        let s = if ask { AgentState::Waiting } else { AgentState::YourTurn };
        let since = start + wait_from * per;
        let act = if ask { [Running, Writing, Running, Web][i % 4] } else { Thinking };
        return (s, since, act, since);
    }
    let acts = [Thinking, Reading, Writing, Running, Thinking, Writing, Delegating, Web];
    let step = wait_from / acts.len() as f64;
    let j = ((u / step) as usize + i) % acts.len();
    let a_since = start + (u / step).floor() * step * per;
    (AgentState::Working, start, acts[j], a_since)
}

/// The crowd at unix time `t`: sessions (as the summary lists them), the page's session details,
/// per-project totals and the grand total.
pub fn crowd(t: f64) -> (Vec<SessTok>, Page, HashMap<String, ProjTok>, ProjTok) {
    let mut sessions = vec![];
    let mut page = Page::default();
    let mut projects: HashMap<String, ProjTok> = HashMap::new();
    let mut total = ProjTok::default();
    for (i, &(project, agent, family, model)) in ROSTER.iter().enumerate() {
        let (state, since, act, act_since) = script(i, t);
        let working = state == AgentState::Working;
        let rate = if working { (1_500.0 + 14_000.0 * h01(i as u64 * 3 + 9)) as f32 } else { 0.0 };
        let last_ts = match state {
            AgentState::Idle => since,
            // agent 5 has gone quiet: working, nothing logged for six minutes
            AgentState::Working if i == 5 => t - 370.0,
            AgentState::Working => t - 2.0 - 6.0 * h01(i as u64),
            _ => since,
        };
        let today = (90_000.0 + 900_000.0 * h01(i as u64 * 5 + 2)) as u64;
        let cost = today as f64 * if family == "opus" { 9e-6 } else { 3e-6 };
        let first = t - 600.0 - 5400.0 * h01(i as u64 * 11 + 4);
        let id = id(i);
        sessions.push(SessTok {
            agent: agent.into(),
            id: id.clone(),
            project: project.into(),
            model: family.into(),
            today,
            rate,
            last_ts,
            state,
            state_since: since,
            activity: if agent == "claude" || state != AgentState::Working { act } else { Activity::None },
            act_since,
            log_ts: last_ts,
            peek: peek(i, agent, state, act, t),
        });
        // context: grows through the cycle, a few near full
        let fill = match i {
            11 | 19 => 0.93,
            1 | 23 => 0.78,
            _ => 0.10 + 0.6 * h01(i as u64 * 19 + 7) + 0.1 * ((t / 97.0 + i as f64).sin() * 0.5 + 0.5),
        };
        let window = 200_000u64;
        page.sess.push(Sess {
            id: id.clone(),
            agent: agent.into(),
            project: project.into(),
            model: model.into(),
            first,
            last: last_ts,
            ctx: (fill * window as f64) as u64,
            window,
            cost: Some(cost),
            tools: [64, 22, 41, 5, 3, 2].map(|n: u32| (n as f64 * h01(i as u64 * 23 + n as u64) * 1.4) as u32),
            ..Default::default()
        });
        if state != AgentState::Idle {
            page.live.push(Live { i, rate, state, since, ..Default::default() });
        }
        let pt = projects.entry(project.into()).or_default();
        for e in [pt, &mut total] {
            e.today.output += today / 5;
            e.today.input += today - today / 5;
            e.rate += rate;
            e.cost_today += cost;
            e.live |= working;
        }
    }
    (sessions, page, projects, total)
}

/// The day behind the crowd's total, for the still under the rooms: a busy morning, a lunch, an
/// afternoon, up to the hour it is, and each project's share of every hour in its sessions'
/// timelines. A quieter fortnight before it. `t`: now, `hour`: its hour here.
pub fn day(page: &mut Page, total: &ProjTok, t: f64, hour: u8) {
    let today = util::Days::new().of(t);
    (page.today, page.hour) = (today, hour);
    let work = total.today.work() as f64;
    let hump = |h: f64, at: f64, w: f64| (-((h - at) / w).powi(2)).exp();
    let mut w = [0f64; 24];
    for (h, v) in w.iter_mut().enumerate() {
        let hf = h as f64;
        *v = (hump(hf, 10.5, 2.2) + 0.85 * hump(hf, 15.5, 2.4) + 0.55 * hump(hf, 21.0, 1.6) + 0.12 * hump(hf, 1.0, 1.4))
            * (0.65 + 0.35 * h01(h as u64 * 13 + 5))
            + 0.004;
    }
    // (a day before it: the same shape, smoother, not today's accidents)
    let usual: [u64; 24] = std::array::from_fn(|h| ((w[h] * 0.5 + (w[(h + 23) % 24] + w[(h + 1) % 24]) * 0.25) * 0.075 * work) as u64);
    w[hour as usize + 1..].fill(0.0);
    let sum: f64 = w.iter().sum();
    let hours: [u64; 24] = std::array::from_fn(|h| (w[h] / sum * work) as u64);
    page.hours = vec![usual, hours];
    page.daily = (0..14).map(|d| (work * (0.45 + 0.7 * h01(d * 29 + 3))) as u64).chain([work as u64]).collect();
    page.day.usual = (work * 0.8) as u64;
    let start = day_start(today, t);
    // (each project has its own hours of the day)
    let lean = |s: &Sess, h: usize| 0.15 + (0.5 + 0.5 * (h as f64 * 0.7 + 2.1 * s.project.len() as f64).sin()) * (0.3 + s.cost.unwrap_or(0.0));
    for (h, &n) in hours.iter().enumerate() {
        let all: f64 = page.sess.iter().map(|s| lean(s, h)).sum();
        for s in &mut page.sess {
            let v = (n as f64 * lean(s, h) / all) as u32;
            s.tl.t0 = start;
            s.tl.w = 3600.0;
            s.tl.s.resize(hour as usize + 1, Slot::default());
            if let Some(x) = s.tl.s.get_mut(h) {
                x.work = v;
            }
        }
    }
}

/// A fixed instant for reproducible demo renders (`ROOTOP_DEMO_AT` counts from here) and the
/// tests: a weekday afternoon.
pub const EPOCH: f64 = 1_790_000_000.0;

/// Only `n` of the crowd (`ROOTOP_DEMO_AGENTS`), from two projects at first, then the rest; the
/// first few have longer names, as real ones do.
pub fn set_agents(c: &mut (Vec<SessTok>, Page, HashMap<String, ProjTok>, ProjTok), n: usize) {
    if n >= ROSTER.len() {
        return;
    }
    const FIRST: [usize; 14] = [0, 12, 3, 19, 6, 14, 27, 1, 20, 10, 23, 8, 28, 15];
    let keep: Vec<String> = FIRST.iter().copied().chain((0..ROSTER.len()).filter(|i| !FIRST.contains(i))).take(n).map(id).collect();
    for (k, name) in
        [(0, "Sweep the learning-rate grid, round 3"), (12, "Speed up the search box on slow phones"), (3, "Port the eval script to the new runner")]
    {
        if let Some(p) = c.0.iter_mut().find(|s| s.id == id(k)).and_then(|s| s.peek.as_mut()) {
            let mut q = (**p).clone();
            q.title = Some(name.into());
            *p = Arc::new(q);
        }
    }
    c.0.retain(|s| keep.contains(&s.id));
    c.1.sess.retain(|s| keep.contains(&s.id));
    c.1.live.clear();
}

/// How many turns each made-up project has finished by the time the demo starts, and how often one
/// more is (seconds): the sky has something to show.
const DONE: [u32; 8] = [23, 12, 7, 3, 0, 1, 16, 5];
const FIN_EVERY: f64 = 25.0;
const NAMES: [&str; 8] = ["demo-lab", "web-app", "api-server", "docs-site", "mobile-app", "design-kit", "data-pipeline", "infra"];

/// The crowd spread over `n` projects (`ROOTOP_DEMO_PROJECTS`), and the turns they finished
/// (`ROOTOP_SKY_DONE=23,12,7,3`: how many each had). One more every [`FIN_EVERY`] seconds, for half
/// an hour, then over again.
pub fn set_projects(c: &mut (Vec<SessTok>, Page, HashMap<String, ProjTok>, ProjTok), n: Option<usize>, done: Option<Vec<u32>>, t: f64) {
    if let Some(n) = n {
        let n = n.clamp(1, NAMES.len());
        let old = c.2.get(NAMES[0]).cloned().unwrap_or_default();
        c.2.clear();
        for (i, s) in c.0.iter_mut().enumerate() {
            s.project = NAMES[i % n].into();
            c.2.entry(s.project.clone()).or_insert_with(|| ProjTok { cost_today: old.cost_today / (2 + i) as f64, ..old.clone() });
            if let Some(q) = c.1.sess.iter_mut().find(|q| q.id == s.id) {
                q.project = s.project.clone();
            }
        }
    }
    let done = done.unwrap_or(DONE.to_vec());
    let names: Vec<&str> = NAMES.iter().copied().filter(|p| c.2.contains_key(*p)).collect();
    if names.is_empty() {
        return;
    }
    let at = t.rem_euclid(1800.0);
    for (pi, p) in names.iter().enumerate() {
        let ids: Vec<u64> = c.0.iter().filter(|s| s.project == *p).map(|s| crate::tokens::util::fnv(s.id.as_bytes())).collect();
        let e = c.2.get_mut(*p).expect("there");
        e.done = done.get(pi).copied().unwrap_or(0);
        e.fins.clear();
        for k in 0..=(at / FIN_EVERY) as usize {
            // (the busier a project, the more often)
            let mine = [0usize, 1, 0, 2, 0, 1, 3, 4, 6, 1, 2, 5, 7][k % 13] % names.len() == pi;
            if mine && let Some(&sess) = ids.get(k / 2 % ids.len().max(1)) {
                e.done += 1;
                e.fins.insert(0, crate::tokens::Finish { end: t - at + k as f64 * FIN_EVERY, secs: 60.0 + 700.0 * h01(k as u64 * 3 + 1), sess });
            }
        }
        e.fins.truncate(crate::tokens::FINS);
    }
}

/// Exactly `n` agents waiting on you, for checks (`ROOTOP_DEMO_WAITERS`, the tests): everyone
/// who waited goes back to work, then `n` of the working agents, spread over the roster, wait,
/// asking and finished turns alternating, the first the oldest.
pub fn set_waiters(s: &mut [SessTok], n: usize, t: f64) {
    for (i, x) in s.iter_mut().enumerate() {
        if matches!(x.state, AgentState::Waiting | AgentState::YourTurn) {
            x.state = AgentState::Working;
            x.state_since = t - 90.0;
            // back to what it was doing before it waited (its script's last working step), not
            // all to thinking: the rooms keep their mix
            let before = (1..120).map(|k| script(i, t - 5.0 * k as f64)).find(|w| w.0 == AgentState::Working).map_or(Activity::Thinking, |w| w.2);
            x.activity = if x.agent == "claude" { before } else { Activity::None };
            x.last_ts = t - 3.0;
            x.log_ts = x.last_ts;
        }
    }
    // (working, not the quiet one: it stays quiet)
    let cand: Vec<usize> = (0..s.len()).filter(|&i| s[i].state == AgentState::Working && i != 5).collect();
    if cand.is_empty() {
        return;
    }
    let n = n.min(cand.len());
    // spread over the roster: every 7th, wrapping
    let mut order: Vec<usize> = (0..cand.len()).collect();
    order.sort_by_key(|&k| ((k * 7) % cand.len(), k));
    let pick: Vec<usize> = order.iter().take(n).map(|&k| cand[k]).collect();
    for (k, &i) in pick.iter().enumerate() {
        let ask = k % 2 == 0;
        let x = &mut s[i];
        x.state = if ask { AgentState::Waiting } else { AgentState::YourTurn };
        x.state_since = t - 20.0 - 45.0 * (n - k) as f64;
        x.last_ts = x.state_since;
        x.log_ts = x.last_ts;
        x.rate = 0.0;
        let act = if ask { [Activity::Running, Activity::Writing, Activity::Web][k % 3] } else { Activity::Thinking };
        x.activity = act;
        if let Some(p) = &x.peek {
            let mut q = (**p).clone();
            q.ask = ask.then(|| self::ask(i, act));
            q.fail = None;
            x.peek = Some(Arc::new(q));
        }
    }
    // the engine is never cold for want of a stoker: two running, at least
    let run = |s: &[SessTok]| s.iter().filter(|x| x.state == AgentState::Working && x.activity == Activity::Running).count();
    for i in (0..s.len()).rev() {
        if run(s) >= 2 {
            break;
        }
        let x = &mut s[i];
        if x.state == AgentState::Working && x.agent == "claude" && i != 5 && x.activity == Activity::Thinking {
            x.activity = Activity::Running;
        }
    }
}

/// The first `n` of the crowd who work have nothing to do instead, for a minute (`t`: now).
#[cfg(test)]
pub fn set_idle(s: &mut [SessTok], n: usize, t: f64) {
    for x in s.iter_mut().filter(|x| matches!(x.state, AgentState::Idle)) {
        x.state_since = t - 3000.0;
        x.last_ts = t - 3000.0;
        x.log_ts = x.last_ts;
    }
    for x in s.iter_mut().filter(|x| x.state == AgentState::Working).take(n) {
        x.state = AgentState::Idle;
        x.state_since = t - 60.0;
        (x.last_ts, x.log_ts) = (x.state_since, x.state_since);
        x.activity = Activity::None;
        x.rate = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crowd_always_has_someone_waiting_and_someone_working() {
        for k in 0..200 {
            let t = 1_790_000_000.0 + k as f64 * 7.3;
            let (s, ..) = crowd(t);
            assert_eq!(s.len(), 30);
            let n = |st: AgentState| s.iter().filter(|x| x.state == st).count();
            assert!(n(AgentState::Working) >= 10, "at {k}: {} working", n(AgentState::Working));
            assert!(n(AgentState::Waiting) + n(AgentState::YourTurn) >= 1, "at {k}: no one waits");
        }
    }

    #[test]
    fn states_hold_between_changes() {
        // a state's start never moves while the state lasts (no jumps in the wait ages)
        let t0 = 1_790_000_000.0;
        for i in 0..30 {
            let mut last = script(i, t0);
            for k in 1..400 {
                let now = script(i, t0 + k as f64 * 0.5);
                if now.0 == last.0 && now.0 != AgentState::Idle {
                    assert!((now.1 - last.1).abs() < 1e-6, "agent {i}: since moved {} → {}", last.1, now.1);
                }
                last = now;
            }
        }
    }
}

#[cfg(test)]
#[test]
fn ids_are_unique() {
    let v: std::collections::HashSet<String> = (0..120).map(id).collect();
    assert_eq!(v.len(), 120);
}
