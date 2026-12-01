//! Small formatting helpers shared by --once and the views.

pub fn bytes(b: f64) -> String {
    let b = b.max(0.0);
    // the smallest unit whose rounded value stays under 1000 (999.6 MB reads 1.0G, not 1000M)
    if b >= 99.95e12 {
        format!("{:.0}T", b / 1e12)
    } else if b >= 999.95e9 {
        format!("{:.1}T", b / 1e12)
    } else if b >= 999.5e6 {
        format!("{:.1}G", b / 1e9)
    } else if b >= 999.5e3 {
        format!("{:.0}M", b / 1e6)
    } else if b >= 999.5 {
        format!("{:.0}K", b / 1e3)
    } else {
        format!("{:.0}", b)
    }
}

pub fn rate(b: f32) -> String {
    if b < 1.0 { "0".into() } else { format!("{}/s", bytes(b as f64)) }
}

pub fn dur(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m", s / 60)
    } else if s < 86400 * 2 {
        format!("{}h{:02}m", s / 3600, (s % 3600) / 60)
    } else {
        format!("{}d", s / 86400)
    }
}

/// "1h44m" style for ETAs
pub fn eta(s: f64) -> String {
    let m = (s.max(0.0) / 60.0).round() as u64;
    if m < 60 { format!("{m}m") } else { format!("{}h{:02}m", m / 60, m % 60) }
}

pub fn clock(unix: f64) -> String {
    let (h, m) = local_hm(unix);
    format!("{:02}:{:02}", h, m)
}

pub fn local_hm(unix: f64) -> (u32, u32) {
    let t = unix as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    (tm.tm_hour as u32, tm.tm_min as u32)
}

/// local hour as a float (13.5 = 13:30)
pub fn local_hour(unix: f64) -> f64 {
    let t = unix as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm.tm_hour as f64 + tm.tm_min as f64 / 60.0 + tm.tm_sec as f64 / 3600.0
}

pub fn trunc(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else if n == 0 {
        String::new()
    } else {
        let mut o: String = s.chars().take(n - 1).collect();
        o.push('…');
        o
    }
}

/// Compact count: 940, 12k, 1.2M, 3.4B. Never "1000k" or "10.0M": a value that rounds up to
/// the next form is shown in it.
pub fn count(n: u64) -> String {
    let f = n as f64;
    if f < 999.5 {
        return format!("{n}");
    }
    for (scale, unit) in [(1e3, "k"), (1e6, "M")] {
        let v = f / scale;
        if v < 9.95 {
            return format!("{v:.1}{unit}");
        }
        if v < 999.5 {
            return format!("{v:.0}{unit}");
        }
    }
    let v = f / 1e9;
    if v < 99.95 {
        format!("{v:.1}B")
    } else if v < 999.5 {
        format!("{v:.0}B")
    } else if f < 9.95e12 {
        format!("{:.1}T", f / 1e12)
    } else {
        format!("{:.0}T", f / 1e12)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every size from 0 to 1 PB, on a fine log scale and at each unit's rounding edge.
    fn sweep() -> Vec<f64> {
        let mut v: Vec<f64> = (0..=375).map(|i| 10f64.powf(i as f64 / 25.0)).collect();
        for e in [3, 4, 6, 7, 9, 10, 12] {
            let p = 10f64.powi(e);
            v.extend([p - 1.0, p * 0.9995, p * 0.99995, p * 0.9999995, p, p + 1.0]);
        }
        v.extend([0.0, 0.4, 0.6, 999.4, 999.6, -5.0, f64::NAN]);
        v
    }

    /// Sizes stay short (they sit in fixed columns) and never read "1000" of a unit.
    #[test]
    fn bytes_and_counts_fit_their_columns() {
        for b in sweep() {
            let s = bytes(b);
            assert!(s.chars().count() <= 6, "bytes({b}) = {s}");
            assert!(!s.starts_with("1000") || b >= 999.5e12, "bytes({b}) = {s}: one of the next unit");
            let n = if b.is_finite() { b.max(0.0) as u64 } else { 0 };
            let c = count(n);
            assert!(c.chars().count() <= 5, "count({n}) = {c}");
            assert!(
                (!c.starts_with("1000") || n >= 999_500_000_000_000) && !c.starts_with("10.0k") && !c.starts_with("10.0M"),
                "count({n}) = {c}: rounds into the next format"
            );
        }
        assert_eq!(bytes(1_234_567_890.0), "1.2G");
        assert_eq!(bytes(512.0), "512");
        assert_eq!(count(940), "940");
        assert_eq!(count(12_345), "12k");
        assert_eq!(count(1_234_567), "1.2M");
        assert_eq!(count(3_400_000_000), "3.4B");
    }

    #[test]
    fn durations_and_etas() {
        assert_eq!(dur(-3.0), "0s");
        assert_eq!(dur(f64::NAN), "0s");
        assert_eq!(dur(59.9), "59s");
        assert_eq!(dur(3599.0), "59m");
        assert_eq!(dur(3600.0 * 47.0 + 120.0), "47h02m");
        assert_eq!(dur(86400.0 * 9.0), "9d");
        assert_eq!(eta(0.0), "0m");
        assert_eq!(eta(29.0), "0m");
        assert_eq!(eta(3599.0), "1h00m");
        assert!(!eta(f64::INFINITY).is_empty());
        assert_eq!(rate(0.5), "0");
        assert_eq!(rate(2048.0), "2K/s");
    }

    #[test]
    fn trunc_counts_characters_not_bytes() {
        assert_eq!(trunc("héllo wörld", 5), "héll…");
        assert_eq!(trunc("◆a3f9c1", 7), "◆a3f9c1");
        assert_eq!(trunc("abc", 0), "");
        assert_eq!(trunc("abc", 1), "…");
    }

    #[test]
    fn local_time_is_a_clock() {
        for t in [0.0, 1_790_000_000.0, 1_790_000_000.0 + 86_399.0] {
            let (h, m) = local_hm(t);
            assert!(h < 24 && m < 60);
            let hh = local_hour(t);
            assert!((0.0..24.0).contains(&hh));
            assert_eq!(clock(t).len(), 5);
        }
    }
}
