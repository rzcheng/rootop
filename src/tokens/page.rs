//! The token page's data: built on the reader thread whenever it publishes (every 2 s while
//! agents write, every 30 s otherwise), shared with the UI behind an `Arc`, so the data tick's
//! copy of the summary stays cheap and nothing is aggregated per frame.

use super::detail::{SessLog, Slot, Timeline};
use super::source::{self, Usage};
use super::store::Store;
use super::{AgentState, SessTok, prices, util};
use std::collections::HashMap;

/// The page's three windows: today, the last 7 and the last 30 local days.
pub const WIN_DAYS: [i32; 3] = [1, 7, 30];
/// Days of history in the heatmap and the daily trend.
pub const DAYS: usize = 30;
/// Sessions listed per window, heaviest first.
pub const TOP: usize = 30;
/// Live sparklines: 20 bins of 30 s (the last 10 minutes).
pub const SPARK: usize = 20;
pub const SPARK_S: f64 = 30.0;

#[derive(Clone, Debug, Default)]
pub struct Win {
    pub u: Usage,
    /// responses
    pub n: u64,
    /// the window before this one (the 7 or 30 days before), to compare with: work, ≈$
    pub prev: u64,
    pub prev_cost: f64,
    /// days with any work in the window
    pub active: u32,
    /// what the cache saved in the window (≈$)
    pub saved: f64,
    /// ≈$ value by project, agent and model name (known models only)
    pub value: [HashMap<String, f64>; 3],
    /// estimated USD (known models only); `cost_unknown`: some tokens had no price
    pub cost: f64,
    pub cost_unknown: bool,
    /// work tokens by project, agent and model, biggest first
    pub projects: Vec<(String, u64)>,
    pub agents: Vec<(String, u64)>,
    pub models: Vec<(String, u64)>,
    /// sessions active in the window (indices into `Page::sess`), heaviest first
    pub top: Vec<usize>,
}

impl Win {
    /// Share of prompt tokens served from the cache (reads ÷ everything sent as input).
    pub fn hit(&self) -> f32 {
        cache_hit(&self.u)
    }
}

pub fn cache_hit(u: &Usage) -> f32 {
    let all = u.input + u.cache_read + u.cache_write_5m + u.cache_write_1h;
    if all == 0 { 0.0 } else { u.cache_read as f32 / all as f32 }
}

/// One session, as the page lists and details it.
#[derive(Clone, Debug, Default)]
pub struct Sess {
    pub id: String,
    pub agent: String,
    pub project: String,
    /// short model name ("opus-5.5")
    pub model: String,
    pub first: f64,
    pub last: f64,
    pub u: Usage,
    pub n: u32,
    pub sub: u64,
    pub tools: [u32; 6],
    pub ctx: u64,
    pub ctx_max: u64,
    /// context window (0 = unknown)
    pub window: u64,
    pub compactions: u16,
    /// work tokens in the busiest minute
    pub peak: f64,
    pub tl: Timeline,
    pub cost: Option<f64>,
}

impl Sess {
    /// Context fill (0..1), when the window is known.
    pub fn fill(&self) -> Option<f32> {
        (self.window > 0 && self.ctx > 0).then(|| (self.ctx as f64 / self.window as f64).min(1.0) as f32)
    }
}

/// A session working right now.
#[derive(Clone, Debug, Default)]
pub struct Live {
    /// index into `Page::sess`
    pub i: usize,
    /// work tokens per minute over the last 5 minutes
    pub rate: f32,
    /// work tokens per minute in 30 s bins over the last 10 minutes, oldest first
    pub spark: [f32; SPARK],
    pub state: AgentState,
    pub since: f64,
}

/// One local day's totals.
#[derive(Clone, Copy, Debug, Default)]
pub struct DayTot {
    pub u: Usage,
    /// ≈$ value (known models only) and what the cache saved
    pub cost: f64,
    pub saved: f64,
}

impl DayTot {
    pub fn work(&self) -> u64 {
        self.u.work()
    }
}

/// Days in the year grid: 53 weeks.
pub const YEAR: usize = 371;

/// How today compares, and the history behind the jar, the week shelf and the year grid.
#[derive(Clone, Debug, Default)]
pub struct Day {
    pub yesterday: DayTot,
    /// the median of the last 30 active days before today (work, ≈$); 0 = no history yet
    pub usual: u64,
    pub usual_cost: f64,
    /// the best day remembered (today included): work, ≈$, how many days ago
    pub best: u64,
    pub best_cost: f64,
    pub best_age: i32,
    /// today's place among the active days remembered (1 = the best), and how many there are;
    /// `y_rank`: yesterday's place
    pub rank: u32,
    pub y_rank: u32,
    pub active: u32,
    /// days in a row with work, up to today (or yesterday, while today has none yet), and the
    /// longest run remembered
    pub streak: u32,
    pub best_streak: u32,
    /// what the cache saved today: cache reads at the full input price, less their read price
    pub saved: f64,
    /// the last 7 days (oldest first, today last)
    pub week: [DayTot; 7],
    /// work per day for the last `YEAR` days (oldest first, today last); None before the first
    /// day rootop remembers
    pub year: Vec<Option<u64>>,
}

/// Day stats from per-day totals keyed by age (0 = today, 1 = yesterday …).
pub fn day_stats(by_age: &HashMap<i32, DayTot>) -> Day {
    let get = |a: i32| by_age.get(&a).copied().unwrap_or_default();
    let today = get(0);
    let oldest = by_age.iter().filter(|(a, d)| **a >= 0 && d.work() > 0).map(|(a, _)| *a).max().unwrap_or(0);
    let mut d = Day { yesterday: get(1), saved: today.saved, ..Default::default() };
    for (k, t) in d.week.iter_mut().enumerate() {
        *t = get(6 - k as i32);
    }
    d.year = (0..YEAR as i32).rev().map(|a| (a <= oldest).then(|| get(a).work())).collect();
    // active days, best, rank
    let mut active: Vec<(i32, DayTot)> = by_age.iter().filter(|(a, t)| **a >= 0 && t.work() > 0).map(|(a, t)| (*a, *t)).collect();
    active.sort_by_key(|e| e.0);
    d.active = active.len() as u32;
    if let Some((a, t)) = active.iter().max_by(|x, y| x.1.work().cmp(&y.1.work()).then(y.0.cmp(&x.0))) {
        d.best = t.work();
        d.best_cost = t.cost;
        d.best_age = *a;
    }
    if today.work() > 0 {
        d.rank = 1 + active.iter().filter(|(a, t)| *a > 0 && t.work() > today.work()).count() as u32;
    }
    if d.yesterday.work() > 0 {
        d.y_rank = 1 + active.iter().filter(|(a, t)| *a != 1 && t.work() > d.yesterday.work()).count() as u32;
    }
    // your usual: the median of the last 30 active days before today
    let recent: Vec<&(i32, DayTot)> = active.iter().filter(|e| e.0 > 0).take(30).collect();
    if !recent.is_empty() {
        let med = |mut v: Vec<f64>| -> f64 {
            v.sort_by(|a, b| a.total_cmp(b));
            let n = v.len();
            if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
        };
        d.usual = med(recent.iter().map(|e| e.1.work() as f64).collect()) as u64;
        d.usual_cost = med(recent.iter().map(|e| e.1.cost).collect());
    }
    // streaks
    let on = |a: i32| get(a).work() > 0;
    let start = if on(0) { 0 } else { 1 };
    d.streak = (start..).take_while(|a| on(*a)).count() as u32;
    let (mut run, mut best) = (0u32, 0u32);
    for a in (0..=oldest).rev() {
        run = if on(a) { run + 1 } else { 0 };
        best = best.max(run);
    }
    d.best_streak = best.max(d.streak);
    d
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    /// the local day this page was built for (days since 1970-01-01), and the local hour
    pub today: i32,
    pub hour: u8,
    pub day: Day,
    pub wins: [Win; 3],
    /// work tokens per local day, oldest first, today last
    pub daily: Vec<u64>,
    /// work tokens per local hour of each of those days
    pub hours: Vec<[u64; 24]>,
    pub sess: Vec<Sess>,
    /// sessions working right now, in the order they started
    pub live: Vec<Live>,
}

fn sorted(m: HashMap<String, u64>) -> Vec<(String, u64)> {
    let mut v: Vec<(String, u64)> = m.into_iter().filter(|e| e.1 > 0).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

/// Unix time of the start of local day `d` (close enough for window edges: the offset of now).
pub fn day_start(d: i32, now: f64) -> f64 {
    d as f64 * 86400.0 - util::utc_offset(now as i64) as f64
}

/// Build the page from the store (reader thread, on publish). `agent`: agent names by index;
/// `states`: the summary's sessions (live state per session).
pub fn build(store: &Store, agent: &dyn Fn(u8) -> String, states: &[SessTok], now: f64) -> Page {
    let (today, hour) = util::Days::new().day_hour(now);
    let mut p = Page { today, hour, ..Default::default() };
    let name = |v: &Vec<String>, i: u16| v.get(i as usize).cloned().unwrap_or_default();
    // windows, the daily trend and per-day totals, from the day buckets
    let mut daily = vec![0u64; DAYS];
    let mut maps: [[HashMap<String, u64>; 3]; 3] = Default::default();
    let mut by_age: HashMap<i32, DayTot> = HashMap::new();
    let mut active: [std::collections::HashSet<i32>; 3] = Default::default();
    for ((a, pj, m, day), g) in &store.buckets {
        let age = today - day;
        if age < 0 {
            continue;
        }
        let model = name(&store.models, *m);
        let value = prices::value(&model, *day, &g.u, &g.long);
        let t = by_age.entry(age).or_default();
        t.u.add(&g.u);
        t.cost += value.unwrap_or(0.0);
        t.saved += prices::saved(&model, *day, &g.u);
        if age >= 2 * DAYS as i32 {
            continue;
        }
        let w = g.u.work();
        for (k, win) in p.wins.iter_mut().enumerate() {
            if age >= WIN_DAYS[k] {
                if age < 2 * WIN_DAYS[k] {
                    win.prev += w;
                    win.prev_cost += value.unwrap_or(0.0);
                }
                continue;
            }
            win.u.add(&g.u);
            win.n += g.n as u64;
            win.saved += prices::saved(&model, *day, &g.u);
            if w > 0 {
                active[k].insert(age);
            }
            match value {
                Some(c) => win.cost += c,
                None => win.cost_unknown |= !g.u.is_zero(),
            }
            let names = [name(&store.projects, *pj), agent(*a), source::short_model(&model)];
            for (j, n) in names.into_iter().enumerate() {
                if let Some(c) = value {
                    *win.value[j].entry(n.clone()).or_default() += c;
                }
                *maps[k][j].entry(n).or_default() += w;
            }
        }
        if age < DAYS as i32 {
            daily[DAYS - 1 - age as usize] += w;
        }
    }
    for ((win, [pm, am, mm]), act) in p.wins.iter_mut().zip(maps).zip(&active) {
        win.projects = sorted(pm);
        win.agents = sorted(am);
        win.models = sorted(mm);
        win.active = act.len() as u32;
    }
    p.day = day_stats(&by_age);
    p.daily = daily;
    p.hours = (0..DAYS).map(|i| store.hours.get(&(today - (DAYS - 1 - i) as i32)).copied().unwrap_or([0; 24])).collect();
    // sessions: the heaviest of each window, and the live ones
    let live_ids: Vec<&SessTok> = states.iter().filter(|s| now - s.last_ts < 600.0 || matches!(s.state, AgentState::Working | AgentState::Waiting)).collect();
    let mut by_work: Vec<(&String, &SessLog)> = store.detail.iter().collect();
    by_work.sort_by(|a, b| b.1.u.work().cmp(&a.1.u.work()).then(a.0.cmp(b.0)));
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut take = |id: &String, s: &SessLog, p: &mut Page| -> usize {
        *index.entry(id.clone()).or_insert_with(|| {
            let full = name(&store.models, s.model);
            let window = if s.window > 0 { s.window } else { source::context_window(&full) };
            p.sess.push(Sess {
                id: id.clone(),
                agent: agent(s.agent),
                project: name(&store.projects, s.proj),
                model: source::short_model(&full),
                first: s.first,
                last: s.last,
                u: s.u,
                n: s.n,
                sub: s.sub,
                tools: s.tools,
                ctx: s.ctx,
                ctx_max: s.ctx_max,
                window,
                compactions: s.compactions,
                peak: (s.peak as f64).max(s.tl.peak_per_min()),
                tl: s.tl.clone(),
                cost: prices::estimate(&full, &s.u),
            });
            p.sess.len() - 1
        })
    };
    for k in 0..3 {
        let from = day_start(today - WIN_DAYS[k] + 1, now);
        let ids: Vec<(&String, &SessLog)> = by_work.iter().filter(|(_, s)| s.last >= from).take(TOP).copied().collect();
        for (id, s) in ids {
            let i = take(id, s, &mut p);
            p.wins[k].top.push(i);
        }
    }
    // live: rate and sparkline from the recent rows
    let mut bins: HashMap<u64, [f32; SPARK]> = HashMap::new();
    for &(ts, _, _, sh, w) in &store.recent {
        let age = now - ts;
        if (0.0..SPARK as f64 * SPARK_S).contains(&age) {
            let b = SPARK - 1 - (age / SPARK_S) as usize;
            bins.entry(sh).or_insert([0.0; SPARK])[b] += w as f32 * (60.0 / SPARK_S) as f32;
        }
    }
    for st in live_ids {
        let Some(s) = store.detail.get(&st.id) else { continue };
        let i = take(&st.id, s, &mut p);
        let spark = bins.get(&util::fnv(st.id.as_bytes())).copied().unwrap_or([0.0; SPARK]);
        p.live.push(Live { i, rate: st.rate, spark, state: st.state, since: st.state_since });
    }
    p.live.sort_by(|a, b| p.sess[a.i].first.total_cmp(&p.sess[b.i].first).then(p.sess[a.i].id.cmp(&p.sess[b.i].id)));
    p
}

// ------------------------------------------------------------------ demo (synthetic)

/// A stable pseudo-random number in 0..1 from a seed (demo data only).
fn h01(seed: u64) -> f64 {
    (util::fnv(&seed.to_le_bytes()) % 10_000) as f64 / 10_000.0
}

/// A made-up session's timeline: `mins` minutes of work ending at `end`, busy in waves, with the
/// context growing and dropping at a compaction.
fn demo_timeline(seed: u64, end: f64, mins: usize, per_min: f64, compact_at: Option<f64>) -> Timeline {
    let mut t = Timeline::default();
    let mut ctx = 18_000.0;
    for k in 0..mins {
        let ts = end - (mins - k) as f64 * 60.0 + 30.0;
        let x = k as f64 / mins.max(1) as f64;
        let wave = 0.45 + 0.35 * (k as f64 * 0.21 + seed as f64).sin() + 0.2 * (k as f64 * 0.047).cos();
        let quiet = h01(seed * 977 + k as u64) < 0.12;
        let w = if quiet { 0.0 } else { per_min * wave.max(0.05) };
        ctx += w * 0.55;
        if compact_at.is_some_and(|c| (x - c).abs() < 0.5 / mins as f64) {
            ctx *= 0.18;
        }
        let hit = 6.0 + 9.0 * h01(seed * 31 + 7) + 3.0 * (k as f64 * 0.13).sin();
        t.add(ts, Slot { work: w as u32, out: (w * 0.28) as u32, read: (w * hit) as u32, ctx: ctx as u32 });
    }
    t
}

/// The `--demo` page: the demo's two live sessions (◆a3f9c1, ◆7be204) and a month of made-up
/// history for `demo-lab` and `web-app`. `states`: the demo summary's sessions; `total`: its
/// totals (today's numbers agree with the Machine and Ops views).
pub fn demo(t: f64, states: &[SessTok], total: &super::ProjTok, projects: &HashMap<String, super::ProjTok>) -> Page {
    let today = util::Days::new().of(t);
    let mut p = Page { today, ..Default::default() };
    // daily: the summary's week, and a made-up month before it
    let mut daily = vec![0u64; DAYS];
    for (i, d) in daily.iter_mut().enumerate() {
        let day = today - (DAYS - 1 - i) as i32;
        let weekend = (day + 4).rem_euclid(7) >= 5;
        let base = 900_000.0 + 1_400_000.0 * h01((day as u64).wrapping_mul(31));
        *d = (base * if weekend { 0.25 } else { 1.0 }) as u64;
    }
    for k in 0..7 {
        daily[DAYS - 7 + k] = total.week[k];
    }
    p.daily = daily.clone();
    // per-day totals for the day stats: the month above, and made-up months before it, back to the
    // 150th day with work (the garden's heirloom border opens a plant there); every day's usage is
    // today's mix scaled to its work
    let per_tok = |f: f64| f / total.today.work().max(1) as f64;
    let (cost_k, saved_k) = (per_tok(total.cost_today), per_tok(total.today.cache_read as f64 * 3.8e-6));
    let mut by_age: HashMap<i32, DayTot> = HashMap::new();
    let mut worked = 0;
    for age in 0..400i32 {
        if worked == 150 {
            break;
        }
        let day = today - age;
        let w = if age < DAYS as i32 {
            daily[DAYS - 1 - age as usize]
        } else {
            let weekend = (day + 4).rem_euclid(7) >= 5;
            let gap = h01((day as u64).wrapping_mul(17)) < 0.12;
            if gap { 0 } else { ((600_000.0 + 1_500_000.0 * h01((day as u64).wrapping_mul(31))) * if weekend { 0.3 } else { 1.0 }) as u64 }
        };
        worked += (w > 0) as u32;
        let f = w as f64 / total.today.work().max(1) as f64;
        let u = &total.today;
        let sc = |v: u64| (v as f64 * f) as u64;
        let us = Usage {
            input: sc(u.input),
            output: sc(u.output),
            cache_read: sc(u.cache_read),
            cache_write_5m: sc(u.cache_write_5m),
            cache_write_1h: w.saturating_sub(sc(u.input) + sc(u.output) + sc(u.cache_write_5m)),
        };
        by_age.insert(age, DayTot { u: us, cost: w as f64 * cost_k, saved: w as f64 * saved_k });
    }
    p.day = day_stats(&by_age);
    // hours: a working day's shape, scaled to each day's total
    let (_, hour_now) = util::Days::new().day_hour(t);
    p.hour = hour_now;
    p.hours = (0..DAYS)
        .map(|i| {
            let day = today - (DAYS - 1 - i) as i32;
            let mut h = [0f64; 24];
            for (k, v) in h.iter_mut().enumerate() {
                let kf = k as f64;
                let work = (-((kf - 11.0) / 3.2).powi(2)).exp() + 0.8 * (-((kf - 16.0) / 2.6).powi(2)).exp() + 0.35 * (-((kf - 22.0) / 1.6).powi(2)).exp();
                *v = work * (0.7 + 0.3 * h01((day as u64).wrapping_mul(131).wrapping_add(k as u64))) * (0.6 + 0.4 * h01((day as u64).wrapping_mul(7))) + 0.01;
            }
            if i == DAYS - 1 {
                for v in h.iter_mut().skip(hour_now as usize + 1) {
                    *v = 0.0;
                }
            }
            let s: f64 = h.iter().sum::<f64>().max(1e-9);
            let mut out = [0u64; 24];
            for k in 0..24 {
                out[k] = (h[k] / s * daily[i] as f64) as u64;
            }
            out
        })
        .collect();
    // sessions: the two live ones plus made-up history
    let mk = |id: &str, agent: &str, project: &str, model: &str, mins: usize, ago: f64, per_min: f64, seed: u64, window: u64| {
        let end = t - ago;
        let compact = if mins > 90 { Some(0.62) } else { None };
        let tl = demo_timeline(seed, end, mins, per_min, compact);
        let work: u64 = tl.s.iter().map(|s| s.work as u64).sum();
        let out: u64 = tl.s.iter().map(|s| s.out as u64).sum();
        let read: u64 = tl.s.iter().map(|s| s.read as u64).sum();
        let input = work / 9;
        let u = Usage { input, output: out, cache_read: read, cache_write_5m: work.saturating_sub(input + out), cache_write_1h: 0 };
        let ctx = tl.s.last().map(|s| s.ctx as u64).unwrap_or(0);
        let ctx_max = tl.s.iter().map(|s| s.ctx as u64).max().unwrap_or(0);
        let n = (mins * 6) as u32;
        let tools = [
            (n as f64 * 0.34) as u32,
            (n as f64 * 0.17) as u32,
            (n as f64 * 0.27) as u32,
            (n as f64 * 0.04) as u32,
            (n as f64 * 0.06) as u32,
            (n as f64 * 0.03) as u32,
        ];
        let full = match model {
            "opus-5.5" => "claude-opus-5-5",
            "sonnet-5.5" => "claude-sonnet-5-5",
            "gpt-6.1-sol" => "gpt-6.1-sol",
            _ => "gemini-2.5-pro",
        };
        Sess {
            id: id.into(),
            agent: agent.into(),
            project: project.into(),
            model: model.into(),
            first: end - mins as f64 * 60.0,
            last: end,
            u,
            n,
            sub: work * 22 / 100,
            tools: if agent == "claude" { tools } else { [0; 6] },
            ctx,
            ctx_max,
            window,
            compactions: u16::from(compact.is_some()),
            peak: tl.peak_per_min() * 1.6,
            tl,
            cost: prices::estimate(full, &u),
        }
    };
    let s1 = states.iter().find(|s| s.id.starts_with("a3f9c1"));
    let s2 = states.iter().find(|s| s.id.starts_with("7be204"));
    p.sess = vec![
        mk(s1.map(|s| s.id.as_str()).unwrap_or("a3f9c1d2"), "claude", "demo-lab", "opus-5.5", 134, 5.0, 9_000.0, 1, 1_000_000),
        mk(s2.map(|s| s.id.as_str()).unwrap_or("7be20419"), "claude", "demo-lab", "sonnet-5.5", 52, 40.0, 4_000.0, 2, 1_000_000),
        mk("c41d07e6", "claude", "web-app", "sonnet-5.5", 71, 5.4 * 3600.0, 4_500.0, 3, 1_000_000),
        mk("9e2b5531", "codex", "demo-lab", "gpt-6.1-sol", 38, 7.2 * 3600.0, 2_600.0, 4, 258_400),
        mk("d0a8f3b2", "claude", "demo-lab", "opus-5.5", 212, 26.0 * 3600.0, 8_000.0, 5, 1_000_000),
        mk("5f61aa90", "gemini", "web-app", "gemini-2.5-pro", 24, 50.0 * 3600.0, 2_000.0, 6, 1_048_576),
        mk("e7c2049d", "claude", "demo-lab", "opus-5.5", 160, 4.3 * 86400.0, 7_000.0, 7, 1_000_000),
        mk("2b9f6c13", "claude", "web-app", "sonnet-5.5", 95, 12.0 * 86400.0, 5_000.0, 8, 1_000_000),
        mk("81d4e0aa", "codex", "demo-lab", "gpt-6.1-sol", 61, 19.0 * 86400.0, 2_400.0, 9, 258_400),
    ];
    // the live ones follow the demo summary's live numbers
    let mut live = vec![];
    for (i, st) in [s1, s2].into_iter().enumerate() {
        let Some(st) = st else { continue };
        let mut spark = [0f32; SPARK];
        for (k, v) in spark.iter_mut().enumerate() {
            let ph = t / SPARK_S - (SPARK - 1 - k) as f64;
            *v = (st.rate as f64 * (0.55 + 0.45 * (ph * 0.7 + i as f64 * 2.0).sin().abs())) as f32;
        }
        spark[SPARK - 1] = st.rate;
        live.push(Live { i, rate: st.rate, spark, state: st.state, since: st.state_since });
    }
    p.live = live;
    // windows: today from the summary; the week and the month from the daily trend
    let wk: u64 = daily[DAYS - 7..].iter().sum();
    let mo: u64 = daily.iter().sum();
    for (k, tot) in [total.today.work(), wk, mo].into_iter().enumerate() {
        let f = tot as f64 / total.today.work().max(1) as f64;
        let sc = |v: u64| (v as f64 * f) as u64;
        let u = &total.today;
        let mut w = Win {
            u: Usage {
                input: sc(u.input),
                output: sc(u.output),
                cache_read: sc(u.cache_read),
                cache_write_5m: sc(u.cache_write_5m),
                cache_write_1h: sc(u.cache_write_1h),
            },
            n: (tot / 4_000).max(1),
            cost: total.cost_today * f,
            cost_unknown: false,
            ..Default::default()
        };
        let span = WIN_DAYS[k];
        let (mut prev, mut active) = (0u64, 0u32);
        for age in 0..2 * span {
            let wk = by_age.get(&age).map(|d| d.work()).unwrap_or(0);
            if age < span {
                active += u32::from(wk > 0);
            } else {
                prev += wk;
            }
        }
        w.prev = prev;
        w.prev_cost = prev as f64 * cost_k;
        w.saved = tot as f64 * saved_k;
        w.active = active;
        let lab = projects.get("demo-lab").map(|p| p.today.work()).unwrap_or(0) as f64;
        let web = projects.get("web-app").map(|p| p.today.work()).unwrap_or(0) as f64;
        let share = lab / (lab + web).max(1.0) - 0.05 * k as f64;
        w.projects = vec![("demo-lab".into(), (tot as f64 * share) as u64), ("web-app".into(), (tot as f64 * (1.0 - share)) as u64)];
        w.agents = vec![("claude".into(), tot * 91 / 100), ("codex".into(), tot * 7 / 100), ("gemini".into(), tot * 2 / 100)];
        w.models = vec![
            ("opus-5.5".into(), tot * 62 / 100),
            ("sonnet-5.5".into(), tot * 29 / 100),
            ("gpt-6.1-sol".into(), tot * 7 / 100),
            ("gemini-2.5-pro".into(), tot * 2 / 100),
        ];
        // ≈$ by name: shares of the window's value, models weighted by their price
        let wcost = w.cost;
        for (j, list) in [&w.projects, &w.agents].into_iter().enumerate() {
            let sum: u64 = list.iter().map(|e| e.1).sum::<u64>().max(1);
            w.value[j] = list.iter().map(|(n, v)| (n.clone(), wcost * *v as f64 / sum as f64)).collect();
        }
        let weight = |m: &str| match m {
            "opus-5.5" => 1.0,
            "sonnet-5.5" => 0.5,
            "gpt-6.1-sol" => 0.55,
            _ => 0.3,
        };
        let wsum: f64 = w.models.iter().map(|(n, v)| *v as f64 * weight(n)).sum::<f64>().max(1.0);
        w.value[2] = w.models.iter().map(|(n, v)| (n.clone(), wcost * *v as f64 * weight(n) / wsum)).collect();
        let from = day_start(today - WIN_DAYS[k] + 1, t);
        let mut top: Vec<usize> = (0..p.sess.len()).filter(|&i| p.sess[i].last >= from).collect();
        top.sort_by(|a, b| p.sess[*b].u.work().cmp(&p.sess[*a].u.work()));
        w.top = top;
        p.wins[k] = w;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::source::Row;
    fn row(ts: f64, session: &str, project: &str, out: u64, read: u64) -> Row {
        Row {
            ts,
            key: 0,
            model: "claude-opus-5-5".into(),
            cwd: format!("/h/code/{project}"),
            session: session.into(),
            usage: Usage { input: 10, output: out, cache_read: read, cache_write_5m: 0, cache_write_1h: 0 },
            tools: [1, 0, 0, 0, 0, 0],
            window: 0,
            chat: false,
        }
    }
    #[test]
    fn windows_cache_share_and_top_sessions() {
        let now = util::now();
        let roots = vec!["/h/code".to_string()];
        let mut st = Store::default();
        // today: two sessions; 10 days ago: a heavy one; 40 days ago: outside every window
        for k in 0..10 {
            let r = row(now - k as f64 - 5.0, "aa", "app", 90, 900);
            st.add(0, &r, &r.usage, 1, &roots, now, false);
        }
        let r = row(now - 30.0, "bb", "site", 40, 0);
        st.add(0, &r, &r.usage, 1, &roots, now, false);
        let old = row(now - 10.0 * 86400.0, "cc", "app", 5_000, 0);
        st.add(0, &old, &old.usage, 1, &roots, now, false);
        let ancient = row(now - 40.0 * 86400.0, "dd", "app", 9_999, 0);
        st.add(0, &ancient, &ancient.usage, 1, &roots, now, false);
        st.prune(now);
        let ag = |_: u8| "claude".to_string();
        let p = build(&st, &ag, &[], now);
        let (d, w, m) = (&p.wins[0], &p.wins[1], &p.wins[2]);
        // today may also hold `old` only if it is today, which it is not
        assert_eq!(d.u.work(), 10 * 100 + 50);
        assert_eq!(w.u.work(), d.u.work());
        assert_eq!(m.u.work(), d.u.work() + 5_010, "30 days: today plus 10 days ago, not 40");
        assert_eq!(d.projects[0], ("app".to_string(), 1000));
        assert!((d.hit() - 9000.0 / 9110.0).abs() < 1e-4, "cache reads ÷ all input-side tokens");
        assert_eq!(p.sess[d.top[0]].id, "aa");
        assert_eq!(d.top.len(), 2);
        assert_eq!(p.sess[m.top[0]].id, "cc");
        assert!(!st.detail.contains_key("dd"), "older than a month: no detail kept");
        assert_eq!(p.daily.len(), DAYS);
        assert_eq!(p.daily[DAYS - 1], d.u.work());
        assert_eq!(p.hours[DAYS - 1].iter().sum::<u64>(), d.u.work());
        assert_eq!(p.sess[d.top[0]].tools[0], 10);
        assert_eq!(p.sess[d.top[0]].window, 1_000_000);
    }
    #[test]
    fn duplicates_count_once_in_detail() {
        let now = util::now();
        let roots = vec!["/h/code".to_string()];
        let mut st = Store::default();
        let r = row(now - 5.0, "aa", "app", 90, 0);
        st.add(0, &r, &r.usage, 1, &roots, now, false);
        // a streamed copy of the same response: only what grew, and its tool call
        let d = Usage { output: 10, ..Default::default() };
        st.add(0, &r, &d, 0, &roots, now, false);
        let s = &st.detail["aa"];
        assert_eq!(s.n, 1);
        assert_eq!(s.u.output, 100);
        assert_eq!(s.tools[0], 2);
    }
    #[test]
    fn day_stats_compare_rank_and_streak() {
        let d = |w: u64, c: f64| DayTot { u: Usage { output: w, ..Default::default() }, cost: c, saved: 0.0 };
        let mut m: HashMap<i32, DayTot> = HashMap::new();
        // today 50, yesterday 80, then 10 20 30 40 (ages 2..5), a gap at 6, 100 at 7 (the best)
        for (a, w) in [(0, 50), (1, 80), (2, 10), (3, 20), (4, 30), (5, 40), (7, 100)] {
            m.insert(a, d(w, w as f64 / 10.0));
        }
        let s = day_stats(&m);
        assert_eq!(s.yesterday.work(), 80);
        assert_eq!((s.best, s.best_age), (100, 7));
        assert_eq!(s.rank, 3, "after 100 and 80");
        assert_eq!(s.active, 7);
        assert_eq!(s.usual, 35, "median of 80 10 20 30 40 100");
        assert!((s.usual_cost - 3.5).abs() < 1e-9);
        assert_eq!(s.streak, 6, "today back to age 5; age 6 had nothing");
        assert_eq!(s.best_streak, 6);
        assert_eq!(s.week.map(|t| t.work()), [0, 40, 30, 20, 10, 80, 50]);
        assert_eq!(s.year.len(), YEAR);
        assert_eq!(s.year[YEAR - 1], Some(50));
        assert_eq!(s.year[YEAR - 9], None, "before the first day remembered");
        assert_eq!(s.year[YEAR - 7], Some(0), "a quiet day inside the memory");
        // no work yet today: the streak still counts up to yesterday, and there is no rank
        m.remove(&0);
        let s = day_stats(&m);
        assert_eq!((s.streak, s.rank), (5, 0));
    }
    #[test]
    fn windows_compare_with_the_window_before() {
        let now = util::now();
        let roots = vec!["/h/code".to_string()];
        let mut st = Store::default();
        let r = row(now - 30.0, "aa", "app", 90, 0);
        st.add(0, &r, &r.usage, 1, &roots, now, false);
        let r = row(now - 8.0 * 86400.0, "bb", "app", 40, 0);
        st.add(0, &r, &r.usage, 1, &roots, now, false);
        let p = build(&st, &|_| "claude".to_string(), &[], now);
        assert_eq!(p.wins[1].prev, 50, "8 days ago is in the 7 days before this week");
        assert_eq!(p.wins[0].active, 1);
        assert!(p.wins[0].value[2]["opus-5.5"] > 0.0);
        assert_eq!(p.day.yesterday.work(), 0);
    }
    #[test]
    fn demo_page_is_synthetic_and_full() {
        let s = crate::tokens::demo_summary(1_000_000.0, 10.0);
        let p = &s.page;
        assert!(p.wins.iter().all(|w| w.u.work() > 0 && !w.top.is_empty()));
        assert_eq!(p.live.len(), 2);
        assert!(p.sess.iter().all(|s| s.project == "demo-lab" || s.project == "web-app"));
        assert_eq!(p.hours.len(), DAYS);
        assert!(p.sess.iter().any(|s| s.compactions > 0));
        assert!(p.day.streak > 0 && p.day.best > 0 && p.day.usual > 0 && p.day.rank > 0);
        assert!(p.day.year.iter().filter(|d| d.is_some()).count() >= 100);
        assert_eq!(p.day.active, 150, "the day the demo's garden opens a plant for");
        assert!(p.wins.iter().all(|w| w.value[2].len() == w.models.len()));
    }
}
