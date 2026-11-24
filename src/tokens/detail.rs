//! Per-session and per-hour detail behind the token page, kept with the day buckets.
//!
//! Everything here is fed by the same rows the reader already counts (no extra reads) and stays
//! bounded however long rootop runs:
//! - [`Hours`]: work tokens per local hour for the last [`HOUR_DAYS`] days (24 numbers a day).
//! - [`SessLog`]: one per agent session seen in the last [`SESS_DAYS`] days, at most
//!   [`MAX_SESSIONS`]: totals, tool calls by kind, context size, the busiest minute and a
//!   [`Timeline`] of at most [`SLOTS`] slots (kept only for sessions active in the last
//!   [`TIMELINE_DAYS`] days). About 160 bytes a session plus 16 per timeline slot: 30 days of
//!   heavy use (≈ 1,500 sessions, ≈ 300 of them in the last week) is about 0.5 MB.

use super::source::Usage;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const HOUR_DAYS: i32 = 35;
pub const SESS_DAYS: f64 = 31.0;
pub const TIMELINE_DAYS: f64 = 7.0;
pub const MAX_SESSIONS: usize = 3000;
pub const SLOTS: usize = 48;

/// Local day → work tokens per local hour.
pub type Hours = HashMap<i32, [u64; 24]>;

/// One slot of a session's timeline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    /// work tokens (input + output + cache writes)
    pub work: u32,
    pub out: u32,
    pub read: u32,
    /// the largest prompt (context) of a main-transcript response in the slot
    pub ctx: u32,
}

impl Slot {
    fn merge(&mut self, o: &Slot) {
        self.work = self.work.saturating_add(o.work);
        self.out = self.out.saturating_add(o.out);
        self.read = self.read.saturating_add(o.read);
        self.ctx = self.ctx.max(o.ctx);
    }
}

/// A session's tokens over time in at most [`SLOTS`] equal slots: one minute each to start with,
/// doubling (neighbouring slots merge in pairs) whenever the session outgrows them. Rows may
/// arrive out of order (a sub-agent's file read after the main one): earlier rows extend it to
/// the left.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    /// start of slot 0 (unix secs) and slot width (secs)
    pub t0: f64,
    pub w: f64,
    pub s: Vec<Slot>,
}

impl Timeline {
    fn halve(&mut self) {
        let mut v = Vec::with_capacity(SLOTS);
        for c in self.s.chunks(2) {
            let mut a = c[0];
            if let Some(b) = c.get(1) {
                a.merge(b);
            }
            v.push(a);
        }
        self.s = v;
        self.w *= 2.0;
    }

    /// Add `v` at time `ts`.
    pub fn add(&mut self, ts: f64, v: Slot) {
        if self.s.is_empty() || self.w <= 0.0 {
            self.w = 60.0;
            self.t0 = (ts / 60.0).floor() * 60.0;
            self.s = vec![Slot::default()];
        }
        // earlier than the first slot: shift right, merging until it fits
        while ts < self.t0 {
            let k = ((self.t0 - ts) / self.w).ceil() as usize;
            if self.s.len() + k <= SLOTS {
                let mut v = vec![Slot::default(); k];
                v.append(&mut self.s);
                self.s = v;
                self.t0 -= k as f64 * self.w;
            } else {
                self.halve();
            }
        }
        let mut i = ((ts - self.t0) / self.w) as usize;
        while i >= SLOTS {
            self.halve();
            i = ((ts - self.t0) / self.w) as usize;
        }
        if self.s.len() <= i {
            self.s.resize(i + 1, Slot::default());
        }
        self.s[i].merge(&v);
    }

    /// Work tokens of the busiest slot per minute (exact while slots are one minute wide).
    pub fn peak_per_min(&self) -> f64 {
        let m = self.s.iter().map(|s| s.work).max().unwrap_or(0) as f64;
        m / (self.w / 60.0).max(1.0)
    }
}

/// What the page knows about one agent session.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SessLog {
    pub agent: u8,
    /// project and model of the latest row (interned in the store)
    pub proj: u16,
    pub model: u16,
    pub first: f64,
    pub last: f64,
    pub u: Usage,
    pub n: u32,
    /// work tokens from sub-agent transcripts
    pub sub: u64,
    /// tool calls by kind (`source::TOOL_KINDS`)
    pub tools: [u32; 6],
    /// prompt size of the latest main-transcript response, and when; the largest seen
    pub ctx: u64,
    pub ctx_ts: f64,
    pub ctx_max: u64,
    /// context window stated by the agent's log (0 = use the model's)
    pub window: u64,
    /// the context fell to under half (compaction, /clear) after being over 30k
    pub compactions: u16,
    /// work tokens in the busiest minute seen
    pub peak: u64,
    /// the last few minutes (minute, work tokens): exact per-minute sums while rows arrive in order
    mins: [(i64, u64); 4],
    pub tl: Timeline,
}

/// One counted row, as the detail needs it.
pub struct Feed<'a> {
    pub ts: f64,
    pub agent: u8,
    pub proj: u16,
    pub model: u16,
    /// what this row adds (a merged duplicate adds only what grew)
    pub add: &'a Usage,
    pub n: u32,
    /// the full usage of the response (its prompt size is the context)
    pub full: &'a Usage,
    pub tools: [u8; 6],
    pub window: u64,
    /// from a sub-agent transcript
    pub sub: bool,
}

impl SessLog {
    pub fn feed(&mut self, f: &Feed, now: f64) {
        if self.n == 0 && self.first == 0.0 {
            self.first = f.ts;
        }
        self.first = self.first.min(f.ts);
        if f.ts >= self.last {
            self.last = f.ts;
            self.proj = f.proj;
            self.model = f.model;
            self.agent = f.agent;
        }
        self.u.add(f.add);
        self.n += f.n;
        let w = f.add.work();
        if f.sub {
            self.sub += w;
        }
        for (a, b) in self.tools.iter_mut().zip(f.tools) {
            *a += b as u32;
        }
        if f.window > 0 {
            self.window = f.window;
        }
        // context: the prompt of the main transcript's latest response
        let ctx = f.full.input + f.full.cache_read + f.full.cache_write_5m + f.full.cache_write_1h;
        if !f.sub && f.n > 0 && ctx > 0 && f.ts >= self.ctx_ts {
            if self.ctx > 30_000 && ctx * 2 < self.ctx {
                self.compactions = self.compactions.saturating_add(1);
            }
            self.ctx = ctx;
            self.ctx_ts = f.ts;
            self.ctx_max = self.ctx_max.max(ctx);
        }
        // busiest minute
        let m = (f.ts / 60.0).floor() as i64;
        let slot = match self.mins.iter().position(|e| e.0 == m) {
            Some(i) => i,
            None => {
                let i = (0..4).min_by_key(|&i| self.mins[i].0).unwrap_or(0);
                self.mins[i] = (m, 0);
                i
            }
        };
        self.mins[slot].1 += w;
        self.peak = self.peak.max(self.mins[slot].1);
        if now - f.ts < TIMELINE_DAYS * 86400.0 {
            let c = |v: u64| v.min(u32::MAX as u64) as u32;
            let ctx_main = if f.sub || f.n == 0 { 0 } else { ctx };
            self.tl.add(f.ts, Slot { work: c(w), out: c(f.add.output), read: c(f.add.cache_read), ctx: c(ctx_main) });
        }
    }
}

/// Keep the detail bounded: sessions of the last month (at most [`MAX_SESSIONS`], the latest),
/// timelines of the last week, hours of the last [`HOUR_DAYS`] days.
pub fn prune(sess: &mut HashMap<String, SessLog>, hours: &mut Hours, now: f64, today: i32) {
    sess.retain(|_, s| now - s.last < SESS_DAYS * 86400.0);
    for s in sess.values_mut() {
        if now - s.last > TIMELINE_DAYS * 86400.0 && !s.tl.s.is_empty() {
            s.tl = Timeline::default();
        }
    }
    if sess.len() > MAX_SESSIONS {
        let mut lasts: Vec<f64> = sess.values().map(|s| s.last).collect();
        lasts.sort_by(|a, b| b.total_cmp(a));
        let cut = lasts[MAX_SESSIONS - 1];
        sess.retain(|_, s| s.last >= cut);
    }
    hours.retain(|d, _| today - d < HOUR_DAYS);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn slot(w: u32) -> Slot {
        Slot { work: w, ..Default::default() }
    }
    #[test]
    fn timeline_doubles_and_keeps_totals() {
        let mut t = Timeline::default();
        for k in 0..200 {
            t.add(1_000_020.0 + k as f64 * 60.0, slot(10));
        }
        assert!(t.s.len() <= SLOTS);
        assert_eq!(t.s.iter().map(|s| s.work).sum::<u32>(), 2000);
        assert_eq!(t.w, 480.0, "200 minutes fit in 48 slots of 8 minutes (1 → 2 → 4 → 8)");
        // a row from before the start (a sub-agent file read later) extends it to the left
        t.add(1_000_020.0 - 3600.0, slot(7));
        assert!(t.s.len() <= SLOTS);
        assert_eq!(t.s.iter().map(|s| s.work).sum::<u32>(), 2007);
        assert!(t.t0 <= 1_000_020.0 - 3600.0);
    }
    #[test]
    fn context_compactions_and_peak() {
        let mut s = SessLog::default();
        let mut feed = |ts: f64, ctx: u64, out: u64, sub: bool| {
            let full = Usage { input: 10, cache_read: ctx - 10, output: out, ..Default::default() };
            let add = full;
            s.feed(&Feed { ts, agent: 0, proj: 0, model: 0, add: &add, n: 1, full: &full, tools: [1, 0, 0, 0, 0, 0], window: 0, sub }, ts + 1.0);
        };
        feed(100.0, 40_000, 5, false);
        feed(110.0, 90_000, 5, false);
        feed(115.0, 500_000, 5, true); // a sub-agent's own context doesn't count
        feed(130.0, 20_000, 5, false); // compacted
        feed(200.0, 25_000, 5, false);
        assert_eq!(s.ctx, 25_000);
        assert_eq!(s.ctx_max, 90_000);
        assert_eq!(s.compactions, 1);
        assert_eq!(s.n, 5);
        assert_eq!(s.tools[0], 5);
        assert_eq!(s.sub, 15);
        assert_eq!(s.peak, 45, "three rows in the minute starting at 60 s, 15 work tokens each");
        assert_eq!(s.first, 100.0);
        assert_eq!(s.last, 200.0);
    }
    #[test]
    fn prune_bounds_memory() {
        let now = 100.0 * 86400.0;
        let mut m: HashMap<String, SessLog> = HashMap::new();
        for i in 0..(MAX_SESSIONS + 500) {
            let last = now - (i % 40) as f64 * 86400.0 - i as f64;
            let mut s = SessLog { last, ..Default::default() };
            s.tl.add(last, slot(1));
            m.insert(format!("s{i}"), s);
        }
        let mut h: Hours = (0..100).map(|d| (d, [1u64; 24])).collect();
        prune(&mut m, &mut h, now, 100);
        assert!(m.len() <= MAX_SESSIONS);
        assert!(m.values().all(|s| now - s.last < SESS_DAYS * 86400.0));
        assert!(m.values().all(|s| s.tl.s.is_empty() || now - s.last <= TIMELINE_DAYS * 86400.0));
        assert_eq!(h.len(), HOUR_DAYS as usize - 1, "days 66..=99 kept");
    }
}
