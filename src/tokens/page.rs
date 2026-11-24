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

#[derive(Clone, Debug, Default)]
pub struct Page {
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
fn day_start(d: i32, now: f64) -> f64 {
    d as f64 * 86400.0 - util::utc_offset(now as i64) as f64
}

/// Build the page from the store (reader thread, on publish). `agent`: agent names by index;
/// `states`: the summary's sessions (live state per session).
pub fn build(store: &Store, agent: &dyn Fn(u8) -> String, states: &[SessTok], now: f64) -> Page {
    let today = util::Days::new().of(now);
    let mut p = Page::default();
    let name = |v: &Vec<String>, i: u16| v.get(i as usize).cloned().unwrap_or_default();
    // windows and the daily trend, from the day buckets
    let mut daily = vec![0u64; DAYS];
    let mut maps: [[HashMap<String, u64>; 3]; 3] = Default::default();
    for ((a, pj, m, day), g) in &store.buckets {
        let age = today - day;
        if !(0..DAYS as i32).contains(&age) {
            continue;
        }
        let w = g.u.work();
        daily[DAYS - 1 - age as usize] += w;
        let model = name(&store.models, *m);
        for (k, win) in p.wins.iter_mut().enumerate() {
            if age >= WIN_DAYS[k] {
                continue;
            }
            win.u.add(&g.u);
            win.n += g.n as u64;
            match prices::estimate(&model, &g.u) {
                Some(c) => win.cost += c,
                None => win.cost_unknown |= !g.u.is_zero(),
            }
            *maps[k][0].entry(name(&store.projects, *pj)).or_default() += w;
            *maps[k][1].entry(agent(*a)).or_default() += w;
            *maps[k][2].entry(source::short_model(&model)).or_default() += w;
        }
    }
    for (win, [pm, am, mm]) in p.wins.iter_mut().zip(maps) {
        win.projects = sorted(pm);
        win.agents = sorted(am);
        win.models = sorted(mm);
    }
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
    let mut p = Page::default();
    let today = util::Days::new().of(t);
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
    // hours: a working day's shape, scaled to each day's total
    let (_, hour_now) = util::Days::new().day_hour(t);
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
            "gpt-5-codex" => "gpt-5-codex",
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
        mk("9e2b5531", "codex", "demo-lab", "gpt-5-codex", 38, 7.2 * 3600.0, 2_600.0, 4, 258_400),
        mk("d0a8f3b2", "claude", "demo-lab", "opus-5.5", 212, 26.0 * 3600.0, 8_000.0, 5, 1_000_000),
        mk("5f61aa90", "gemini", "web-app", "gemini-2.5-pro", 24, 50.0 * 3600.0, 2_000.0, 6, 1_048_576),
        mk("e7c2049d", "claude", "demo-lab", "opus-5.5", 160, 4.3 * 86400.0, 7_000.0, 7, 1_000_000),
        mk("2b9f6c13", "claude", "web-app", "sonnet-5.5", 95, 12.0 * 86400.0, 5_000.0, 8, 1_000_000),
        mk("81d4e0aa", "codex", "demo-lab", "gpt-5-codex", 61, 19.0 * 86400.0, 2_400.0, 9, 258_400),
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
        let lab = projects.get("demo-lab").map(|p| p.today.work()).unwrap_or(0) as f64;
        let web = projects.get("web-app").map(|p| p.today.work()).unwrap_or(0) as f64;
        let share = lab / (lab + web).max(1.0) - 0.05 * k as f64;
        w.projects = vec![("demo-lab".into(), (tot as f64 * share) as u64), ("web-app".into(), (tot as f64 * (1.0 - share)) as u64)];
        w.agents = vec![("claude".into(), tot * 91 / 100), ("codex".into(), tot * 7 / 100), ("gemini".into(), tot * 2 / 100)];
        w.models = vec![
            ("opus-5.5".into(), tot * 62 / 100),
            ("sonnet-5.5".into(), tot * 29 / 100),
            ("gpt-5-codex".into(), tot * 7 / 100),
            ("gemini-2.5-pro".into(), tot * 2 / 100),
        ];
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
    fn demo_page_is_synthetic_and_full() {
        let s = crate::tokens::demo_summary(1_000_000.0, 10.0);
        let p = &s.page;
        assert!(p.wins.iter().all(|w| w.u.work() > 0 && !w.top.is_empty()));
        assert_eq!(p.live.len(), 2);
        assert!(p.sess.iter().all(|s| s.project == "demo-lab" || s.project == "web-app"));
        assert_eq!(p.hours.len(), DAYS);
        assert!(p.sess.iter().any(|s| s.compactions > 0));
    }
}
