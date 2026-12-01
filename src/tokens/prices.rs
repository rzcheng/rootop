//! Offline price table for the ≈$ value of tokens (API list prices; subscription plans don't
//! pay them). $ per million tokens, keyed by model-name prefix; the longest matching prefix wins.
//! Unknown models get no value (the UI shows "—"), never a guess.
//!
//! - **Where the numbers come from:** the providers' own pricing pages, checked at release time
//!   (Anthropic's models and pricing pages, OpenAI's API pricing page, Google's Gemini API pricing
//!   page). rootop never fetches prices: it reads nothing from the network.
//! - **By date:** a row may start on a day (`since`), so a price change never rewrites the value
//!   of days before it. A day uses the newest row that had started by then.
//! - **Long prompts:** some models charge more for every token of a request whose prompt is over
//!   a size (`long`). The reader counts those requests' tokens apart (`Agg::long`) when a model
//!   has such a tier.
//! - **Overrides:** `[tokens.prices."model-prefix"]` in the config adds or replaces rows (see
//!   `set_overrides`); they win over the built-in rows of the same prefix.

use super::source::Usage;
use std::sync::OnceLock;

/// $ per million tokens.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rates {
    pub input: f64,
    pub output: f64,
    pub write_5m: f64,
    pub write_1h: f64,
    pub read: f64,
}

impl Rates {
    const fn new(input: f64, output: f64, write_5m: f64, write_1h: f64, read: f64) -> Self {
        Rates { input, output, write_5m, write_1h, read }
    }
    /// Anthropic's rule: cache writes cost 1.25× input (5 minutes) and 2× input (1 hour).
    const fn claude(input: f64, output: f64, read: f64) -> Self {
        Rates::new(input, output, input * 1.25, input * 2.0, read)
    }
    /// A provider without cache writes in its logs or prices (writes priced as input).
    const fn plain(input: f64, output: f64, read: f64) -> Self {
        Rates::new(input, output, input, input, read)
    }
    fn of(&self, u: &Usage) -> f64 {
        (u.input as f64 * self.input
            + u.output as f64 * self.output
            + u.cache_write_5m as f64 * self.write_5m
            + u.cache_write_1h as f64 * self.write_1h
            + u.cache_read as f64 * self.read)
            * 1e-6
    }
}

/// One price row.
#[derive(Clone, Debug, PartialEq)]
pub struct Price {
    pub prefix: String,
    /// first local day (days since 1970-01-01) the row applies; i32::MIN = always
    pub since: i32,
    pub base: Rates,
    /// (prompt tokens above which a request is billed at `rates`, rates)
    pub long: Option<(u64, Rates)>,
}

/// The built-in rows: (prefix, since "YYYY-MM-DD" or "", rates, long tier).
#[allow(clippy::type_complexity)]
const TABLE: &[(&str, &str, Rates, Option<(u64, Rates)>)] = &[
    // Anthropic (list prices, November 2026)
    ("claude-fable-5-2", "", Rates::claude(8.0, 40.0, 0.2), None),
    ("claude-fable-5-1", "", Rates::claude(10.0, 50.0, 0.25), None),
    ("claude-fable-5", "", Rates::claude(10.0, 50.0, 1.0), None),
    ("claude-mythos-5-2", "", Rates::claude(8.0, 40.0, 0.2), None),
    ("claude-mythos-5-1", "", Rates::claude(10.0, 50.0, 0.25), None),
    ("claude-mythos-5", "", Rates::claude(10.0, 50.0, 1.0), None),
    ("claude-opus-5-5", "", Rates::claude(4.0, 20.0, 0.2), None),
    ("claude-opus-5", "", Rates::claude(5.0, 25.0, 0.5), None),
    ("claude-sonnet-5-5", "", Rates::claude(2.0, 10.0, 0.1), None),
    ("claude-sonnet-5", "", Rates::claude(2.0, 10.0, 0.2), None),
    ("claude-haiku-5-5", "", Rates::claude(0.1, 0.5, 0.01), Some((100_000, Rates::claude(0.5, 2.5, 0.05)))),
    ("claude-opus-4-8", "", Rates::claude(5.0, 25.0, 0.5), None),
    ("claude-opus-4-7", "", Rates::claude(5.0, 25.0, 0.5), None),
    ("claude-opus-4-6", "", Rates::claude(5.0, 25.0, 0.5), None),
    ("claude-opus-4-5", "", Rates::claude(5.0, 25.0, 0.5), None),
    ("claude-opus-4", "", Rates::claude(15.0, 75.0, 1.5), None),
    ("claude-opus", "", Rates::claude(15.0, 75.0, 1.5), None),
    ("claude-sonnet-4-6", "", Rates::claude(3.0, 15.0, 0.3), None),
    ("claude-sonnet", "", Rates::claude(3.0, 15.0, 0.3), None),
    ("claude-3-5-sonnet", "", Rates::claude(3.0, 15.0, 0.3), None),
    ("claude-3-7-sonnet", "", Rates::claude(3.0, 15.0, 0.3), None),
    ("claude-haiku-4", "", Rates::claude(1.0, 5.0, 0.1), None),
    ("claude-3-5-haiku", "", Rates::claude(0.8, 4.0, 0.08), None),
    // OpenAI (Standard tier; cache writes: 30-minute and 12-hour; long = prompts over 272k)
    ("gpt-6-astra", "", Rates::new(10.0, 50.0, 12.5, 25.0, 1.0), Some((272_000, Rates::new(20.0, 75.0, 25.0, 50.0, 2.0)))),
    ("gpt-6.2-astra", "", Rates::new(8.0, 40.0, 10.0, 20.0, 0.4), Some((272_000, Rates::new(16.0, 60.0, 20.0, 40.0, 0.8)))),
    ("gpt-6.2-sol", "", Rates::new(2.0, 10.0, 2.5, 5.0, 0.1), Some((272_000, Rates::new(4.0, 15.0, 5.0, 10.0, 0.2)))),
    ("gpt-6.1-sol", "", Rates::new(2.0, 10.0, 2.5, 5.0, 0.1), Some((272_000, Rates::new(4.0, 15.0, 5.0, 10.0, 0.2)))),
    ("gpt-6-sol", "", Rates::new(2.0, 10.0, 2.5, 5.0, 0.2), Some((272_000, Rates::new(4.0, 15.0, 5.0, 10.0, 0.4)))),
    ("gpt-6.1-terra", "", Rates::new(1.0, 5.0, 1.25, 2.5, 0.05), Some((272_000, Rates::new(2.0, 7.5, 2.5, 5.0, 0.1)))),
    ("gpt-6-luna", "", Rates::new(0.1, 0.5, 0.125, 0.25, 0.01), Some((272_000, Rates::new(0.2, 0.75, 0.25, 0.5, 0.02)))),
    ("gpt-5.6-sol", "", Rates::new(4.0, 20.0, 5.0, 10.0, 0.4), Some((272_000, Rates::new(8.0, 30.0, 10.0, 20.0, 0.8)))),
    ("gpt-5.6-terra", "", Rates::new(2.0, 12.0, 2.5, 5.0, 0.2), Some((272_000, Rates::new(4.0, 18.0, 5.0, 10.0, 0.4)))),
    ("gpt-5.6-luna", "", Rates::new(0.2, 1.2, 0.25, 0.5, 0.02), Some((272_000, Rates::new(0.4, 1.8, 0.5, 1.0, 0.04)))),
    ("gpt-5.5", "", Rates::plain(5.0, 30.0, 0.5), Some((272_000, Rates::plain(10.0, 45.0, 1.0)))),
    ("gpt-5.4", "", Rates::plain(2.5, 15.0, 0.25), Some((272_000, Rates::plain(5.0, 22.5, 0.5)))),
    ("gpt-5.3-codex", "", Rates::plain(1.75, 14.0, 0.175), None),
    ("gpt-5.2", "", Rates::plain(1.75, 14.0, 0.175), None),
    ("gpt-5.1", "", Rates::plain(1.25, 10.0, 0.125), None),
    ("gpt-5-mini", "", Rates::plain(0.25, 2.0, 0.025), None),
    ("gpt-5-nano", "", Rates::plain(0.05, 0.4, 0.005), None),
    ("gpt-5", "", Rates::plain(1.25, 10.0, 0.125), None),
    // Google (paid tier; long = prompts over 200k)
    ("gemini-4-carbon", "", Rates::plain(2.0, 10.0, 0.1), None),
    ("gemini-4-carbon", "2026-12-01", Rates::plain(4.0, 20.0, 0.2), None),
    ("gemini-4-argon", "", Rates::plain(2.0, 10.0, 0.1), None),
    ("gemini-4-argon", "2026-12-01", Rates::plain(4.0, 20.0, 0.2), None),
    ("gemini-4-neon", "", Rates::plain(3.0, 15.0, 0.15), None),
    ("gemini-4-hydrogen", "", Rates::plain(1.5, 7.5, 0.075), None),
    ("gemini-3.8-flash", "", Rates::plain(0.75, 3.75, 0.075), None),
    ("gemini-3.8-flash", "2027-01-01", Rates::plain(1.5, 7.5, 0.15), None),
    ("gemini-3.6-flash", "", Rates::plain(0.75, 3.75, 0.075), None),
    ("gemini-3.6-flash", "2027-01-01", Rates::plain(1.5, 7.5, 0.15), None),
    ("gemini-3.5-flash-lite", "", Rates::plain(0.3, 2.5, 0.03), None),
    ("gemini-3.1-pro", "", Rates::plain(2.0, 12.0, 0.2), Some((200_000, Rates::plain(4.0, 18.0, 0.4)))),
    ("gemini-3-flash", "", Rates::plain(0.5, 3.0, 0.05), None),
    ("gemini-2.5-pro", "", Rates::plain(1.25, 10.0, 0.125), Some((200_000, Rates::plain(2.5, 15.0, 0.25)))),
    ("gemini-2.5-flash", "", Rates::plain(0.3, 2.5, 0.03), None),
];

/// Days since 1970-01-01 of a "YYYY-MM-DD" date (the same numbering as local day indices).
pub fn day_of(date: &str) -> Option<i32> {
    let mut it = date.trim().splitn(3, '-');
    let (y, m, d): (i64, i64, i64) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // days from civil (Howard Hinnant)
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) as i32)
}

fn builtin() -> Vec<Price> {
    TABLE
        .iter()
        .map(|(p, s, base, long)| Price {
            prefix: p.to_string(),
            since: if s.is_empty() { i32::MIN } else { day_of(s).unwrap_or(i32::MIN) },
            base: *base,
            long: *long,
        })
        .collect()
}

static OVERRIDES: OnceLock<Vec<Price>> = OnceLock::new();

/// Config rows (`[tokens.prices]`), set once at startup; they win over built-in rows.
pub fn set_overrides(rows: Vec<Price>) {
    let _ = OVERRIDES.set(rows);
}

fn table() -> &'static [Price] {
    static T: OnceLock<Vec<Price>> = OnceLock::new();
    T.get_or_init(builtin)
}

/// The row for a model on a day: the longest matching prefix (overrides first among equals),
/// then the newest row that had started by `day`.
pub fn lookup(model: &str, day: i32) -> Option<&'static Price> {
    let over = OVERRIDES.get().map(|v| v.as_slice()).unwrap_or(&[]);
    match (best_row(over, model, day), best_row(table(), model, day)) {
        (Some(o), Some(b)) => Some(if o.prefix.len() >= b.prefix.len() { o } else { b }),
        (o, b) => o.or(b),
    }
}

/// Among rows that had started by `day`, the longest prefix of `model`, then the newest. (A
/// longer prefix whose rows all start later is skipped for a shorter one that applies.)
fn best_row<'a>(rows: &'a [Price], model: &str, day: i32) -> Option<&'a Price> {
    let ok = |r: &&Price| model.starts_with(&r.prefix) && r.since <= day;
    let len = rows.iter().filter(ok).map(|r| r.prefix.len()).max()?;
    rows.iter().filter(ok).filter(|r| r.prefix.len() == len).max_by_key(|r| r.since)
}

/// Prompt size above which this model bills a request at its long rates (None: no such tier).
pub fn long_over(model: &str) -> Option<u64> {
    lookup(model, i32::MAX).and_then(|p| p.long.map(|l| l.0))
}

/// Value in USD of `u` tokens of `model` used on `day`, `long` of which came from requests over
/// the model's long-prompt size. None when the model is not in the table.
pub fn value(model: &str, day: i32, u: &Usage, long: &Usage) -> Option<f64> {
    let p = lookup(model, day)?;
    Some(match p.long {
        Some((_, lr)) if !long.is_zero() => {
            let base = Usage {
                input: u.input.saturating_sub(long.input),
                output: u.output.saturating_sub(long.output),
                cache_read: u.cache_read.saturating_sub(long.cache_read),
                cache_write_5m: u.cache_write_5m.saturating_sub(long.cache_write_5m),
                cache_write_1h: u.cache_write_1h.saturating_sub(long.cache_write_1h),
            };
            p.base.of(&base) + lr.of(long)
        }
        _ => p.base.of(u),
    })
}

/// What the cache saved: the cache reads of `u` at the full input price, less their read price.
pub fn saved(model: &str, day: i32, u: &Usage) -> f64 {
    lookup(model, day).map(|p| u.cache_read as f64 * (p.base.input - p.base.read).max(0.0) * 1e-6).unwrap_or(0.0)
}

/// Value at today's prices with no long-prompt split (per session and live totals).
pub fn estimate(model: &str, u: &Usage) -> Option<f64> {
    value(model, i32::MAX, u, &Usage::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn longest_prefix() {
        let u = Usage { input: 1_000_000, ..Default::default() };
        assert_eq!(estimate("claude-opus-4-5-20251101", &u), Some(5.0));
        assert_eq!(estimate("claude-opus-4-1", &u), Some(15.0));
        assert_eq!(estimate("mystery-model", &u), None);
        assert_eq!(estimate("claude-opus-5-5", &u), Some(4.0));
        assert_eq!(estimate("claude-opus-5", &u), Some(5.0));
        assert_eq!(estimate("gpt-6.1-sol", &u), Some(2.0));
        assert_eq!(estimate("gpt-6-astra", &u), Some(10.0));
        assert_eq!(estimate("codex-auto-review", &u), None);
    }
    #[test]
    fn cache_writes_follow_the_claude_rule() {
        let u = Usage { cache_write_5m: 1_000_000, cache_write_1h: 1_000_000, cache_read: 1_000_000, ..Default::default() };
        // opus 5.5: 5 + 8 + 0.2
        assert!((estimate("claude-opus-5-5", &u).unwrap() - 13.2).abs() < 1e-9);
    }
    #[test]
    fn dates() {
        assert_eq!(day_of("1970-01-01"), Some(0));
        assert_eq!(day_of("2026-11-25"), Some(20_782));
        assert_eq!(day_of("2000-02-29"), Some(11_016));
        assert_eq!(day_of("2026-13-01"), None);
        let u = Usage { input: 1_000_000, ..Default::default() };
        let d = day_of("2026-12-01").unwrap();
        assert_eq!(value("gemini-4-carbon", d - 1, &u, &Usage::default()), Some(2.0), "the day before the change");
        assert_eq!(value("gemini-4-carbon", d, &u, &Usage::default()), Some(4.0), "from the day it starts");
    }
    #[test]
    fn long_prompts_use_their_tier() {
        let u = Usage { input: 2_000_000, output: 1_000_000, ..Default::default() };
        let long = Usage { input: 1_000_000, ..Default::default() };
        // haiku 5.5: 1M input at 0.1 + 1M input at 0.5 + 1M output at 0.5
        assert!((value("claude-haiku-5-5", 0, &u, &long).unwrap() - 1.1).abs() < 1e-9);
        assert_eq!(long_over("claude-haiku-5-5"), Some(100_000));
        assert_eq!(long_over("claude-opus-5-5"), None);
    }
    #[test]
    fn cache_saved() {
        let u = Usage { cache_read: 1_000_000, ..Default::default() };
        assert!((saved("claude-opus-5-5", 0, &u) - 3.8).abs() < 1e-9);
        assert_eq!(saved("mystery", 0, &u), 0.0);
    }

    /// A longer prefix whose rows all start later does not hide a shorter one that applies:
    /// before its date the shorter prefix prices the model.
    #[test]
    fn a_dated_row_that_has_not_started_falls_back_to_a_shorter_prefix() {
        let rate = |i: f64| Rates { input: i, ..Default::default() };
        let rows = vec![
            Price { prefix: "claude".into(), since: i32::MIN, base: rate(1.0), long: None },
            Price { prefix: "claude-opus".into(), since: 20_000, base: rate(5.0), long: None },
            Price { prefix: "claude-opus".into(), since: 21_000, base: rate(4.0), long: None },
        ];
        let at = |day: i32| best_row(&rows, "claude-opus-5", day).map(|p| p.base.input);
        assert_eq!(at(19_999), Some(1.0));
        assert_eq!(at(20_000), Some(5.0));
        assert_eq!(at(21_500), Some(4.0));
        assert_eq!(best_row(&rows, "gpt-5", 21_500), None);
    }
}
