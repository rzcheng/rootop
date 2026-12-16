//! A made-up story, to-do list, helpers and processes for the demo crowd (`--demo`, the tests):
//! rich enough that the page looks as it does on a real, busy session. Nothing here is real.

use super::data::Proc;
use crate::tokens::peek::{Fail, Peek};
use crate::tokens::state::Activity;
use crate::tokens::story::{Ask, Beat, File, Helper, Mark, Story, Todo, What};
use crate::tokens::{AgentState, SessTok};
use crate::ui::works::demo::EPOCH;
use std::sync::Arc;

const ASKED: [&str; 6] = [
    "Fix the login redirect: after signing in from a deep link you land on the home page, not the page you came from.",
    "Speed up the search box on slow phones. It should never block typing; measure before and after.",
    "Add request tracing to the API, and make sure a failed call can be followed from the gateway to the database.",
    "Port the eval script to the new runner and check that the scores match the old ones to three decimals.",
    "Paginate the orders query. Keep the old parameters working for the mobile app.",
    "Write the ablation table for the last sweep and note which runs are missing.",
];
const FILES: [[&str; 5]; 3] = [
    ["redirect.ts", "session.ts", "login.test.ts", "routes.tsx", "middleware.ts"],
    ["eval_runner.py", "metrics.py", "test_metrics.py", "config.yaml", "README.md"],
    ["orders.rs", "query.rs", "pagination.rs", "orders_test.rs", "schema.sql"],
];
const RUNS: [[&str; 4]; 3] = [
    ["npm run test -- login", "npm run build", "npx tsc --noEmit", "git diff --stat"],
    ["python -m pytest tests/test_metrics.py -q", "python eval_runner.py --split dev --limit 200", "ruff check .", "git diff --stat"],
    ["cargo test --workspace orders", "cargo clippy --all-targets", "psql demo -f explain.sql", "git log --oneline -5"],
];
const SAYS: [&str; 5] = [
    "Reading the failing test first.",
    "The redirect target is dropped when the session is refreshed. I'll carry it in the signed state instead.",
    "Two files left to update, then the tests.",
    "The numbers match to four decimals on the dev split.",
    "That was the slow path: one query per row. Batching it now.",
];
const DONE: [&str; 3] = [
    "Done. The redirect now survives a session refresh, with a test for deep links. I left the old cookie in place for one release; say if you want it gone now.",
    "Finished: all 214 tests pass and the branch is pushed. One open question: should the old parameters log a warning?",
    "The table is written. Two runs are missing from the sweep (seeds 3 and 7 at the highest rate); I marked them in the table.",
];

/// 0..1 of two whole numbers, always the same.
fn h(a: usize, b: usize) -> f64 {
    let mut h = (a as u64 * 31 + 7).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h % 10_000) as f64 / 10_000.0
}

fn num(id: &str) -> usize {
    id.bytes().fold(7usize, |h, b| (h * 31 + b as usize) % 9973)
}

/// The story of a session in this state. It is told from fixed moments, so it stands still while
/// the clock runs, and its last steps fit what the session does now.
pub fn story(s: &SessTok, now: f64) -> Story {
    let i = num(&s.id);
    let set = match s.project.as_str() {
        "demo-lab" => 1,
        "api-server" => 2,
        _ => 0,
    };
    let (files, runs) = (&FILES[set], &RUNS[set]);
    let mut st = Story { whole: true, ..Default::default() };
    let waits = matches!(s.state, AgentState::Waiting | AgentState::YourTurn);
    // (a working one began this turn a while ago, whatever its step)
    let until = if s.state == AgentState::Working { s.act_since } else { s.state_since };
    let turns = 3 + i % 3;
    let start = until - 60.0 * (34.0 + 30.0 * h(i, 1));
    let mut t = start;
    for k in 0..turns {
        let last = k + 1 == turns;
        let ask = ASKED[(i + k * 5) % ASKED.len()];
        let ask = if k == 0 || last {
            ask
        } else {
            ["Now the same for the settings page.", "Yes, go ahead.", "Keep the old route for now, and add a test."][(i + k) % 3]
        };
        st.beats.push(Beat::new(t, t, What::You, ask));
        st.asked = Some(ask.into());
        let stop = if last { until } else { start + (until - start) * (k as f64 + 0.72 + 0.16 * h(i, k + 40)) / turns as f64 };
        t += 4.0;
        let mut n = 0;
        while t < stop - 3.0 {
            let r = h(i * 7 + k, n);
            let (what, text, len) = match n % 11 {
                0 => (What::Says, SAYS[(i + n + k) % 5], 0.0),
                1..=3 => (What::Read, files[(i + n) % 5], 1.0),
                4 | 7 => (What::Edit, files[(i + n / 2) % 3], 1.5),
                5 | 8 => (What::Run, runs[(n + k) % 4], 8.0 + 70.0 * r),
                6 if i.is_multiple_of(2) => (What::Web, "docs.example.com/guide/routing", 4.0),
                9 if k % 2 == 1 => {
                    (What::Helper, if st.helpers.is_empty() { "Find every caller of the old route" } else { "List the tests that cover it" }, 95.0)
                }
                10 => (What::Edit, files[(i + n) % 5], 1.5),
                _ => (What::Read, files[(i + n * 3) % 5], 1.0),
            };
            let end = (t + len).min(stop - 1.0);
            let mut b = Beat::new(t, end, what, text);
            b.bad = what == What::Run && r > 0.74;
            if what == What::Edit {
                let lines = (1 + (r * 46.0) as u32, (r * 17.0) as u32);
                match st.files.iter_mut().find(|f| f.name == text) {
                    Some(f) => (f.edits, f.added, f.gone, f.at) = (f.edits + 1, f.added + lines.0, f.gone + lines.1, t),
                    None => st.files.push(File { name: text.into(), edits: 1, added: lines.0, gone: lines.1, at: t }),
                }
            }
            if what == What::Helper {
                st.helpers.push(Helper::new(text, "Explore", t, end));
            }
            if what == What::Says {
                st.said = Some(text.into());
            }
            st.beats.push(b);
            t = end + 3.0 + 22.0 * h(i + n, k + 3);
            n += 1;
        }
        if !last {
            let d = DONE[(i + k) % 3];
            st.beats.push(Beat::new(stop, stop, What::Done, d));
            t = start + (until - start) * (k as f64 + 1.0) / turns as f64;
        }
    }
    st.files.sort_by(|a, b| a.at.total_cmp(&b.at));
    // what it is on now
    let open = match s.activity {
        Activity::Running => Some((What::Run, Ask::new("run", runs[i % 4], Some("Check the change against the whole suite"), &[]))),
        Activity::Writing => Some((What::Edit, Ask::new("edit", files[i % 5], Some("18 lines in, 4 out"), &[]))),
        Activity::Reading => Some((What::Read, Ask::new("read", files[(i + 2) % 5], None, &[]))),
        Activity::Web => Some((What::Web, Ask::new("fetch", "docs.example.com/guide/routing", None, &[]))),
        Activity::Delegating => {
            st.helpers.push(Helper::new("Read the migration notes", "general-purpose", until, 0.0));
            st.helpers.push(Helper::new("Find every caller of the old route", "Explore", until + 4.0, 0.0));
            Some((What::Helper, Ask::new("send a helper to", "Find every caller of the old route", None, &[])))
        }
        _ => None,
    };
    match s.state {
        AgentState::Waiting => {
            let (w, ask) = if i.is_multiple_of(3) {
                (
                    What::Asks,
                    Ask::new(
                        "asks",
                        "The old route is still used by two pages in the mobile app. Keep it as an alias, or move them over in this change?",
                        None,
                        &["Keep it as an alias", "Move both pages now", "Leave it out, I'll decide later"],
                    ),
                )
            } else {
                open.unwrap_or((What::Run, Ask::new("run", "git push origin HEAD --force-with-lease", Some("Push the rebased branch"), &[])))
            };
            st.beats.push(Beat::new(until, 0.0, w, &ask.what));
            st.ask = Some(ask);
        }
        AgentState::YourTurn => {
            st.beats.push(Beat::new(until, until, What::Done, DONE[i % 3]));
            st.said = Some(DONE[i % 3].into());
        }
        AgentState::Working => {
            if let Some((w, ask)) = open {
                st.beats.push(Beat::new(until, 0.0, w, &ask.what));
                st.ask = Some(ask);
            }
        }
        AgentState::Idle => {
            let d = DONE[i % 3];
            match s.peek.as_ref().and_then(|p| p.fail.clone()) {
                Some(Fail::Limited(_)) => st.beats.push(Beat::new(until, until, What::Failed, "You've hit your limit, resets 4pm")),
                Some(Fail::Error(_)) => st.beats.push(Beat::new(until, until, What::Failed, "API Error: 529 the service is overloaded")),
                _ => {
                    st.beats.push(Beat::new(until, until, What::Done, d));
                    st.said = Some(d.into());
                }
            }
        }
    }
    let all = [
        "Find where the target is lost",
        "Write a failing test",
        "Carry it in the signed state",
        "Update the two callers",
        "Run the whole suite",
        "Note it in the changelog",
        "Clean up the old cookie",
    ];
    let n = 4 + i % 4;
    let done = if waits { n - 1 } else { (i / 3) % (n - 1) + 1 };
    st.todos = (0..n)
        .map(|j| {
            Todo::new(
                all[j],
                if j < done {
                    Mark::Done
                } else if j == done {
                    Mark::Now
                } else {
                    Mark::Open
                },
            )
        })
        .collect();
    st.parts = [21, 4, 38, 31, if i.is_multiple_of(2) { 9 } else { 0 }, 26];
    let _ = now;
    st
}

/// The processes of a session that has some.
pub fn procs(s: &SessTok, now: f64) -> Vec<Proc> {
    let i = num(&s.id);
    if s.agent != "claude" || s.state == AgentState::Idle {
        return vec![];
    }
    let up = now - EPOCH + 4000.0;
    let wob = |k: f64| (0.5 + 0.5 * ((now / 7.0 + k).sin())) as f32;
    let p = |name: &str, what: &str, cpu: f32, mem: u64, up: f64, run: Option<(&str, f32)>| Proc {
        name: name.into(),
        what: what.into(),
        cpu,
        mem: mem << 20,
        up,
        run: run.map(|r| (r.0.into(), r.1)),
    };
    let mut v = match s.project.as_str() {
        "demo-lab" => vec![
            p("python", "train.py --lr 3e-4 --seed 2", 310.0 + 60.0 * wob(0.0), 2300, up, Some(("lr3e-4 s2", 0.62))),
            p("python", "-m tensorboard.main --logdir runs", 2.0, 310, up + 3000.0, None),
        ],
        "api-server" => {
            vec![p("cargo", "test --workspace orders", 420.0 + 180.0 * wob(1.0), 900, 74.0, None), p("postgres", "-D ./demo-data", 6.0, 120, up, None)]
        }
        _ => vec![p("node", "vite --port 5173", 8.0 + 20.0 * wob(2.0), 260, up, None), p("esbuild", "--service --ping", 1.0, 40, up, None)],
    };
    if s.activity == Activity::Running {
        v.push(p(["npm", "rg", "git"][i % 3], ["run test -- login", "redirectTo src", "push origin HEAD"][i % 3], 92.0, 180, now - s.act_since, None));
    }
    v
}

/// Give session `id` of the made-up crowd its story; `force` (`ROOTOP_DEMO_DEN=codex,run`) first
/// puts it in a state, or makes it another's agent, so any page can be looked at.
pub fn enrich(all: &mut [SessTok], id: &str, force: &str, now: f64) -> Vec<Proc> {
    let Some(s) = all.iter_mut().find(|s| s.id == id) else { return vec![] };
    for w in force.split(',') {
        let mut set = |state: AgentState, a: Activity, ago: f64| {
            s.state = state;
            s.activity = a;
            s.state_since = now - if state == AgentState::Working { 340.0 } else { ago };
            s.act_since = now - ago;
            s.last_ts = if state == AgentState::Working { now - 2.0 } else { s.state_since };
            s.log_ts = s.last_ts;
        };
        match w {
            "claude" | "codex" | "gemini" | "chatgpt" => s.agent = w.into(),
            "ask" => set(AgentState::Waiting, Activity::Running, 254.0),
            "done" => set(AgentState::YourTurn, Activity::Thinking, 95.0),
            "write" => set(AgentState::Working, Activity::Writing, 12.0),
            "read" => set(AgentState::Working, Activity::Reading, 5.0),
            "run" => set(AgentState::Working, Activity::Running, 42.0),
            "think" => set(AgentState::Working, Activity::Thinking, 18.0),
            "web" => set(AgentState::Working, Activity::Web, 9.0),
            "lead" => set(AgentState::Working, Activity::Delegating, 80.0),
            "tinker" => set(AgentState::Working, Activity::None, 30.0),
            "idle" => set(AgentState::Idle, Activity::None, 300.0),
            "nap" => set(AgentState::Idle, Activity::None, 2400.0),
            "stall" => {
                set(AgentState::Working, Activity::Running, 420.0);
                (s.last_ts, s.log_ts) = (now - 420.0, now - 420.0);
            }
            "limit" | "crash" => {
                set(AgentState::Idle, Activity::None, 200.0);
                let mut p = s.peek.as_deref().cloned().unwrap_or_default();
                p.fail = Some(if w == "limit" { Fail::Limited(Some("4pm".into())) } else { Fail::Error(now - 200.0) });
                s.peek = Some(Arc::new(p));
            }
            _ => {}
        }
    }
    let told = story(s, now);
    if let Some(p) = &s.peek {
        let ask = told.ask.as_ref().filter(|_| s.state == AgentState::Waiting).map(|a| format!("{} {}", a.verb, a.what));
        s.peek = Some(Arc::new(Peek { story: Some(Arc::new(told)), ask, ..(**p).clone() }));
    } else if !force.is_empty() {
        s.peek = Some(Arc::new(Peek { story: Some(Arc::new(told)), title: Some("Summarize the run logs".into()), ..Default::default() }));
    }
    procs(s, now)
}
