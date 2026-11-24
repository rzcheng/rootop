//! Offline price table for the optional cost estimate (off by default, `$` toggles it).
//! $ per million tokens, keyed by model-name prefix; the longest matching prefix wins.
//! These are API-equivalent list prices: subscription users don't pay them. Unknown models get
//! no estimate (the UI shows "—"), never a guess. Update at release time from the providers'
//! pricing pages.

use super::source::Usage;

/// (prefix, input, output, cache write 5m, cache write 1h, cache read)
const TABLE: &[(&str, f64, f64, f64, f64, f64)] = &[
    // Claude 5 family (list prices, November 2026; Haiku 5.5 at its ≤ 100k-prompt rate)
    ("claude-fable-5-2", 8.0, 40.0, 10.0, 16.0, 0.2),
    ("claude-fable-5-1", 10.0, 50.0, 12.5, 20.0, 0.25),
    ("claude-fable-5", 10.0, 50.0, 12.5, 20.0, 1.0),
    ("claude-mythos-5-2", 8.0, 40.0, 10.0, 16.0, 0.2),
    ("claude-mythos-5-1", 10.0, 50.0, 12.5, 20.0, 0.25),
    ("claude-opus-5-5", 4.0, 20.0, 5.0, 8.0, 0.2),
    ("claude-opus-5", 5.0, 25.0, 6.25, 10.0, 0.5),
    ("claude-sonnet-5-5", 2.0, 10.0, 2.5, 4.0, 0.1),
    ("claude-sonnet-5", 2.0, 10.0, 2.5, 4.0, 0.2),
    ("claude-haiku-5-5", 0.1, 0.5, 0.125, 0.2, 0.01),
    ("claude-opus-4-8", 5.0, 25.0, 6.25, 10.0, 0.5),
    ("claude-opus-4-7", 5.0, 25.0, 6.25, 10.0, 0.5),
    ("claude-opus-4-6", 5.0, 25.0, 6.25, 10.0, 0.5),
    ("claude-sonnet-4-6", 3.0, 15.0, 3.75, 6.0, 0.3),
    ("claude-opus-4-5", 5.0, 25.0, 6.25, 10.0, 0.5),
    ("claude-opus-4", 15.0, 75.0, 18.75, 30.0, 1.5),
    ("claude-opus", 15.0, 75.0, 18.75, 30.0, 1.5),
    ("claude-sonnet", 3.0, 15.0, 3.75, 6.0, 0.3),
    ("claude-3-5-sonnet", 3.0, 15.0, 3.75, 6.0, 0.3),
    ("claude-3-7-sonnet", 3.0, 15.0, 3.75, 6.0, 0.3),
    ("claude-haiku-4", 1.0, 5.0, 1.25, 2.0, 0.1),
    ("claude-3-5-haiku", 0.8, 4.0, 1.0, 1.6, 0.08),
    ("gpt-5-mini", 0.25, 2.0, 0.0, 0.0, 0.025),
    ("gpt-5-nano", 0.05, 0.4, 0.0, 0.0, 0.005),
    ("gpt-5", 1.25, 10.0, 0.0, 0.0, 0.125),
    ("gemini-2.5-pro", 1.25, 10.0, 0.0, 0.0, 0.31),
    ("gemini-2.5-flash", 0.3, 2.5, 0.0, 0.0, 0.075),
];

/// Estimated cost in USD, or None when the model is not in the table.
pub fn estimate(model: &str, u: &Usage) -> Option<f64> {
    let (_, i, o, w5, w1, r) = TABLE.iter().filter(|e| model.starts_with(e.0)).max_by_key(|e| e.0.len())?;
    let m = 1e-6;
    Some((u.input as f64 * i + u.output as f64 * o + u.cache_write_5m as f64 * w5 + u.cache_write_1h as f64 * w1 + u.cache_read as f64 * r) * m)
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
    }
}
