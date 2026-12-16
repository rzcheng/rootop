//! Small helpers for the token reader: time parsing, hashing, local days.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// FNV-1a 64-bit.
pub fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &c in b {
        h = (h ^ c as u64).wrapping_mul(0x100000001b3);
    }
    h
}

/// Parse an ISO-8601 UTC timestamp ("2026-11-22T10:11:12.345Z", offsets "+01:00" too) to
/// Unix seconds. Returns 0.0 when the string is not a timestamp.
pub fn iso(s: &str) -> f64 {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || (b[10] != b'T' && b[10] != b' ') {
        return 0.0;
    }
    let n = |r: std::ops::Range<usize>| -> i64 { s.get(r).and_then(|v| v.parse().ok()).unwrap_or(-1) };
    let (y, mo, d, h, mi, se) = (n(0..4), n(5..7), n(8..10), n(11..13), n(14..16), n(17..19));
    if y < 1970 || !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h < 0 || mi < 0 || se < 0 {
        return 0.0;
    }
    // days from civil (Howard Hinnant)
    let (yy, mm) = if mo <= 2 { (y - 1, mo + 9) } else { (y, mo - 3) };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * mm + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let mut t = (days * 86400 + h * 3600 + mi * 60 + se) as f64;
    // fraction and offset
    let mut i = 19;
    if i < b.len() && b[i] == b'.' {
        let st = i + 1;
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if let Ok(f) = format!("0.{}", &s[st..i]).parse::<f64>() {
            t += f;
        }
    }
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        let sign = if b[i] == b'+' { 1.0 } else { -1.0 };
        let oh = s.get(i + 1..i + 3).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        let om = s.get(i + 4..i + 6).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        t -= sign * (oh * 3600.0 + om * 60.0);
    }
    t
}

/// Local day number (days since 1970-01-01 in the local time zone). The UTC offset is looked
/// up once per hour of input.
pub struct Days {
    hour: i64,
    off: i64,
}
impl Days {
    pub fn new() -> Self {
        Days { hour: i64::MIN, off: 0 }
    }
    pub fn of(&mut self, ts: f64) -> i32 {
        let t = ts as i64;
        let hr = t.div_euclid(3600);
        if hr != self.hour {
            self.hour = hr;
            self.off = utc_offset(t);
        }
        (t + self.off).div_euclid(86400) as i32
    }
    /// Local day and local hour (0..24) of a timestamp.
    pub fn day_hour(&mut self, ts: f64) -> (i32, u8) {
        let day = self.of(ts);
        let h = ((ts as i64 + self.off).rem_euclid(86400) / 3600) as u8;
        (day, h.min(23))
    }
}

pub fn utc_offset(t: i64) -> i64 {
    let tt = t as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&tt, &mut tm) };
    tm.tm_gmtoff as i64
}

/// When the local day of `t` began (unix secs).
pub fn midnight(t: f64) -> f64 {
    let o = utc_offset(t as i64) as f64;
    ((t + o) / 86400.0).floor() * 86400.0 - o
}

pub fn today() -> i32 {
    Days::new().of(now())
}

/// SHA-256 (hex), used only to match Gemini CLI's per-project hash to a project folder.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
        0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
        0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut m = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend_from_slice(&bits.to_be_bytes());
    for ch in m.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([ch[i * 4], ch[i * 4 + 1], ch[i * 4 + 2], ch[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch_ = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch_).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// Map a working directory to a project: the first folder under one of the project roots
/// (same rule as the process collector). Outside the roots → "other".
pub fn project_of(roots: &[String], cwd: &str) -> String {
    for r in roots {
        if let Some(rest) = cwd.strip_prefix(r.as_str()).and_then(|x| x.strip_prefix('/')) {
            let name = rest.split('/').next().unwrap_or("");
            if !name.is_empty() && !name.starts_with('.') {
                return name.to_string();
            }
        }
    }
    "other".into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn iso_parses() {
        assert_eq!(iso("1970-01-01T00:00:00Z"), 0.0);
        assert_eq!(iso("2000-03-01T00:00:00.500Z"), 951868800.5);
        assert_eq!(iso("2000-03-01T01:00:00+01:00"), 951868800.0);
        assert_eq!(iso("nope"), 0.0);
    }
    #[test]
    fn sha() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    #[test]
    fn projects() {
        let r = vec!["/h/code".to_string()];
        assert_eq!(project_of(&r, "/h/code/app/src"), "app");
        assert_eq!(project_of(&r, "/h/code/.x"), "other");
        assert_eq!(project_of(&r, "/tmp"), "other");
    }
}
