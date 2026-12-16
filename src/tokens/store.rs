//! Aggregates: day buckets per (agent, project, model), per-session totals for the last week,
//! and the recent rows behind the live rate. Small, and saved with the file table in the cache.
//! The token page's detail (hours, per-session logs) lives in `detail.rs`, fed from here.

use super::detail::{self, Hours, SessLog};
use super::source::{Row, Usage};
use super::util::{Days, project_of};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Agg {
    pub u: Usage,
    pub n: u32,
    /// the part of `u` from requests whose prompt was over the model's long-prompt size (only for
    /// models priced higher there, see `prices::long_over`)
    #[serde(default, skip_serializing_if = "Usage::is_zero")]
    pub long: Usage,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Sess {
    pub agent: u8,
    pub proj: u16,
    pub model: u16,
    pub day: i32,
    pub today: u64, // work tokens on `day`
    pub last_ts: f64,
}

/// A finished turn: an agent worked on your prompt for [`MIN_TURN_S`] or more and ended its turn by
/// itself (stopped ones don't count, nor do sub-agents' own).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fin {
    /// when the turn began and ended (unix secs)
    pub turn: f64,
    pub end: f64,
    pub proj: u16,
    /// its session's id, hashed
    pub sess: u64,
}
/// A shorter turn is an answer, not a piece of work.
pub const MIN_TURN_S: f64 = 20.0;

/// (agent, project, model, local day)
pub type BucketKey = (u8, u16, u16, i32);

#[derive(Default, Serialize, Deserialize)]
pub struct Store {
    pub projects: Vec<String>,
    pub models: Vec<String>,
    #[serde(with = "bucket_list")]
    pub buckets: HashMap<BucketKey, Agg>,
    pub sessions: HashMap<String, Sess>,
    /// rows of the last 5 minutes
    #[serde(skip)]
    pub recent: VecDeque<RecentRow>,
    #[serde(skip)]
    pub days: Option<Days>,
    /// token page: work tokens per local hour (last 5 weeks)
    #[serde(default)]
    pub hours: Hours,
    /// token page: per-session detail (last month, bounded)
    #[serde(default)]
    pub detail: HashMap<String, SessLog>,
    /// day buckets of an older cache, while its logs are read again (see `merge_carry`)
    #[serde(default, with = "bucket_list")]
    pub carry: HashMap<BucketKey, Agg>,
    /// turns finished today (and yesterday), in the order they ended
    #[serde(default)]
    pub fins: Vec<Fin>,
    /// the logs were read once for `fins` (a cache from before them has none)
    #[serde(default)]
    pub fins_read: bool,
    /// per interned model: the prompt size above which it is priced higher (looked up once)
    #[serde(skip)]
    long_at: Vec<Option<Option<u64>>>,
}

/// How long recent rows are kept: the live rate uses the last 5 minutes, the token page's live
/// sparklines the last 10.
pub const RECENT_S: f64 = 600.0;

/// (ts, agent, project, session hash, work tokens)
pub type RecentRow = (f64, u8, u16, u64, u64);

mod bucket_list {
    use super::{Agg, BucketKey};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::HashMap;
    pub fn serialize<S: Serializer>(m: &HashMap<BucketKey, Agg>, s: S) -> Result<S::Ok, S::Error> {
        let v: Vec<(u8, u16, u16, i32, Agg)> = m.iter().map(|(k, a)| (k.0, k.1, k.2, k.3, *a)).collect();
        v.serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<HashMap<BucketKey, Agg>, D::Error> {
        let v: Vec<(u8, u16, u16, i32, Agg)> = Vec::deserialize(d)?;
        Ok(v.into_iter().map(|(a, b, c, e, g)| ((a, b, c, e), g)).collect())
    }
}

fn intern(v: &mut Vec<String>, s: &str) -> u16 {
    if let Some(i) = v.iter().position(|x| x == s) {
        return i as u16;
    }
    v.push(s.to_string());
    (v.len() - 1).min(u16::MAX as usize) as u16
}

impl Store {
    /// Count a row (or, with `n = 0`, the extra tokens of a merged duplicate). `sub`: the row
    /// comes from a sub-agent transcript.
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, agent: u8, row: &Row, u: &Usage, n: u32, roots: &[String], now: f64, sub: bool) {
        let proj = intern(&mut self.projects, &project_of(roots, &row.cwd));
        let model = intern(&mut self.models, &row.model);
        let (day, hour) = self.days.get_or_insert_with(Days::new).day_hour(row.ts);
        let mi = model as usize;
        if self.long_at.len() <= mi {
            self.long_at.resize(mi + 1, None);
        }
        let over = *self.long_at[mi].get_or_insert_with(|| super::prices::long_over(&row.model));
        let f = &row.usage;
        let prompt = f.input + f.cache_read + f.cache_write_5m + f.cache_write_1h;
        let b = self.buckets.entry((agent, proj, model, day)).or_default();
        b.u.add(u);
        b.n += n;
        if over.is_some_and(|o| prompt > o) {
            b.long.add(u);
        }
        let w = u.work();
        if !row.session.is_empty() && now - row.ts < 8.0 * 86400.0 {
            let s = self.sessions.entry(row.session.clone()).or_insert(Sess { agent, proj, model, day, today: 0, last_ts: 0.0 });
            if s.day != day && day > s.day {
                s.day = day;
                s.today = 0;
            }
            if s.day == day {
                s.today += w;
            }
            if row.ts >= s.last_ts {
                s.last_ts = row.ts;
                s.agent = agent;
                s.proj = proj;
                s.model = model;
            }
        }
        if now - row.ts < RECENT_S {
            self.recent.push_back((row.ts, agent, proj, super::util::fnv(row.session.as_bytes()), w));
        }
        // token page
        if now - row.ts < detail::HOUR_DAYS as f64 * 86400.0 && w > 0 {
            self.hours.entry(day).or_insert([0; 24])[hour as usize] += w;
        }
        if !row.session.is_empty() && now - row.ts < detail::SESS_DAYS * 86400.0 {
            let f = detail::Feed { ts: row.ts, agent, proj, model, add: u, n, full: &row.usage, tools: row.tools, window: row.window, sub };
            match self.detail.get_mut(&row.session) {
                Some(s) => s.feed(&f, now),
                None => {
                    let mut s = SessLog::default();
                    s.feed(&f, now);
                    self.detail.insert(row.session.clone(), s);
                }
            }
        }
    }

    /// Count a finished turn, once (a resumed session's log repeats the old ones).
    pub fn finish(&mut self, cwd: &str, roots: &[String], turn: f64, end: f64, session: &str) {
        let proj = intern(&mut self.projects, &project_of(roots, cwd));
        if self.fins.iter().any(|f| f.turn == turn && f.proj == proj) {
            return;
        }
        let i = self.fins.partition_point(|f| f.end <= end);
        self.fins.insert(i, Fin { turn, end, proj, sess: super::util::fnv(session.as_bytes()) });
    }

    /// Indices of a project and a model name (interned).
    pub fn intern_names(&mut self, project: &str, model: &str) -> (u16, u16) {
        (intern(&mut self.projects, project), intern(&mut self.models, model))
    }

    /// After the first full read following a cache upgrade: keep the old days each agent's logs
    /// no longer reach (agents delete old logs, e.g. Claude Code after 30 days), drop the rest
    /// (they were just counted again).
    pub fn merge_carry(&mut self) {
        let mut first: HashMap<u8, i32> = HashMap::new();
        for (a, _, _, d) in self.buckets.keys() {
            let e = first.entry(*a).or_insert(*d);
            *e = (*e).min(*d);
        }
        for ((a, p, m, d), g) in std::mem::take(&mut self.carry) {
            if first.get(&a).is_none_or(|f| d < *f) {
                let b = self.buckets.entry((a, p, m, d)).or_default();
                b.u.add(&g.u);
                b.n += g.n;
                b.long.add(&g.long);
            }
        }
    }

    /// Drop week-old sessions and stale rate rows.
    pub fn prune(&mut self, now: f64) {
        self.sessions.retain(|_, s| now - s.last_ts < 8.0 * 86400.0);
        while self.recent.front().map(|r| now - r.0 > RECENT_S).unwrap_or(false) {
            self.recent.pop_front();
        }
        if self.recent.len() > 20_000 {
            let k = self.recent.len() - 20_000;
            self.recent.drain(..k);
        }
        let today = self.days.get_or_insert_with(Days::new).of(now);
        let days = self.days.as_mut().expect("just set");
        self.fins.retain(|f| days.of(f.end) >= today - 1);
        detail::prune(&mut self.detail, &mut self.hours, now, today);
    }
}
