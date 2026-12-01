//! Each bench's context gauge: a round brass gauge whose needle shows how full the session's
//! context window is (violet, amber past 60%, red past 85%, trembling there), smoke clouds puffing
//! from its relief valve as it nears full, and under it an engraved plate counting the session's
//! compactions in Roman numerals, its metal getting worse as they add up: I gold, II silver,
//! III bronze, IV and on tarnished bronze gone green.
//!
//! Sizes are standard px × k (k = 1 normal, 2 HD).

use super::super::canvas::Canvas;
use super::super::hd::px::{Rgb, Spr, hx, mix};
use super::{BRASS, INK, outline};

const FACE: Rgb = hx(0xEDE6D2);
const NEEDLE: Rgb = hx(0x9a2a1a);

/// The dial's colour at a fill: violet, amber from 60%, red from 85%.
fn zone(f: f32) -> Rgb {
    if f >= 0.85 {
        hx(0xc03a30)
    } else if f >= 0.6 {
        hx(0xd08a20)
    } else {
        hx(0x7a6ad0)
    }
}

/// The plate's metal by compactions: (the engraving, the face, the lit edge).
fn metal(n: u16) -> [Rgb; 3] {
    match n {
        1 => [hx(0x7a5418), hx(0xD8A64A), hx(0xF6DC90)],
        2 => [hx(0x5a6068), hx(0xB4BCC4), hx(0xE8EEF2)],
        3 => [hx(0x5a3418), hx(0xA86A3A), hx(0xD49464)],
        _ => [hx(0x2e3a2c), hx(0x6a6a48), hx(0x8a8a60)],
    }
}

/// `n` in Roman numerals (up to 39).
pub(super) fn roman(n: u16) -> String {
    let mut n = n.min(39);
    let mut s = String::new();
    for (v, r) in [(10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

/// The numerals' letters: 5 rows, 3 or 5 wide in HD (a serif I), 1 or 3 wide normal.
fn glyph(ch: char, hd: bool) -> &'static [&'static str] {
    match (ch, hd) {
        ('I', true) => &["XXX", ".X.", ".X.", ".X.", "XXX"],
        ('V', true) => &["X...X", "X...X", ".X.X.", ".X.X.", "..X.."],
        (_, true) => &["X...X", ".X.X.", "..X..", ".X.X.", "X...X"],
        ('I', false) => &["X", "X", "X", "X", "X"],
        ('V', false) => &["X.X", "X.X", "X.X", ".X.", ".X."],
        (_, false) => &["X.X", "X.X", ".X.", "X.X", "X.X"],
    }
}

/// The engraved plate, centred on `cx` with its top at `y` (nothing for no compactions). The same
/// margin either side of the numerals, so they sit in its middle whatever their width.
pub(super) fn plate(cv: &mut Canvas, k: i32, (cx, y): (i32, i32), n: u16, fade: f32) {
    if n == 0 {
        return;
    }
    let hd = k == 2;
    let gs: Vec<&[&str]> = roman(n).chars().map(|c| glyph(c, hd)).collect();
    let tw: i32 = gs.iter().map(|g| g[0].len() as i32).sum::<i32>() + gs.len() as i32 - 1;
    let pad = k + 1; // the frame and a gap, each side
    let (w, h) = (tw + 2 * pad, 5 + 2 * k);
    let x0 = cx - w / 2;
    let m = metal(n);
    let mut sp = Spr::new();
    for yy in y..y + h {
        for xx in x0..x0 + w {
            let c = if yy == y || xx == x0 {
                m[2]
            } else if yy == y + h - 1 || xx == x0 + w - 1 {
                mix(m[1], m[0], 0.5)
            } else {
                m[1]
            };
            sp.p(xx as f32, yy as f32, c);
        }
    }
    outline(&mut sp);
    let mut gx = x0 + pad;
    for g in &gs {
        for (j, row) in g.iter().enumerate() {
            for (i, b) in row.bytes().enumerate() {
                if b == b'X' {
                    sp.over((gx + i as i32) as f32, (y + k + j as i32) as f32, m[0]);
                }
            }
        }
        gx += g[0].len() as i32 + 1;
    }
    if n >= 4 {
        // verdigris: a few green spots on a plate gone bad
        for (dx, dy) in [(1, h - 2), (w - 2, 1), (w / 2, h - 2)] {
            sp.over((x0 + dx) as f32, (y + dy) as f32, hx(0x5a9a80));
        }
    }
    sp.blit_at(cv, 0, 0, None, fade);
}

/// The gauge centred at (cx, cy), radius `r`, needle on `f`; its relief valve's mouth is returned
/// (for the smoke). `stem`: the bottom of its stand (none when mounted).
pub(super) fn gauge(cv: &mut Canvas, k: i32, (cx, cy, r): (f32, f32, f32), f: f32, stem: Option<i32>, t: f64, fade: f32) -> (f32, f32) {
    let kf = k as f32;
    let mut sp = Spr::new();
    let rect = |sp: &mut Spr, (x0, y0, x1, y1): (i32, i32, i32, i32), c: Rgb| {
        for y in y0..y1 {
            for x in x0..x1 {
                sp.p(x as f32, y as f32, c);
            }
        }
    };
    let (ci, cyi) = (cx as i32, cy as i32);
    if let Some(bot) = stem {
        rect(&mut sp, (ci - (k / 2).max(1), (cy + r) as i32 - 1, ci + (k / 2).max(1) + 1, bot), BRASS[1]);
        rect(&mut sp, (ci - 2 * k, bot - k, ci + 2 * k, bot), BRASS[2]);
    }
    // the relief valve on top, a little right of centre
    let (vx, vy) = ((cx + r * 0.55) as i32, (cy - r) as i32);
    rect(&mut sp, (vx - k / 2, vy - 2 * k, vx + k / 2 + 1, vy + 1), BRASS[1]);
    rect(&mut sp, (vx - k, vy - 2 * k - 1, vx + k + 1, vy - 2 * k + i32::from(k == 2)), BRASS[2]);
    // the case and the face
    for yy in (cy - r) as i32 - 1..(cy + r) as i32 + 2 {
        for xx in (cx - r) as i32 - 1..(cx + r) as i32 + 2 {
            let d = ((xx as f32 + 0.5 - cx).powi(2) + (yy as f32 + 0.5 - cy).powi(2)).sqrt();
            if d <= r {
                sp.p(xx as f32, yy as f32, if d > r - 0.8 * kf { BRASS[2] } else { FACE });
            }
        }
    }
    outline(&mut sp);
    // the dial's band: violet, amber, red
    for a in (0..=100).step_by(2) {
        let u = a as f32 / 100.0;
        let ang = (-215.0 + u * 250.0f32).to_radians();
        sp.over(cx + ang.cos() * (r - 1.4 * kf), cy + ang.sin() * (r - 1.4 * kf), zone(u));
    }
    // the needle: thick at its base, thin at the tip, trembling near full
    let shiver = if f >= 0.85 { (t * 30.0).sin() as f32 * 0.03 } else { 0.0 };
    let ang = (-215.0 + (f + shiver).clamp(0.0, 1.0) * 250.0f32).to_radians();
    let (ca, sa) = (ang.cos(), ang.sin());
    let len = (r * 0.85) as i32;
    for i in 0..len {
        let (x, y) = (cx + ca * i as f32, cy + sa * i as f32);
        sp.over(x, y, NEEDLE);
        if i < len / 2 {
            // the wide half: a second pixel beside it (both sides in HD near the hub)
            sp.over(x - sa, y + ca, NEEDLE);
            if k == 2 && i < len / 4 {
                sp.over(x + sa, y - ca, NEEDLE);
            }
        }
    }
    // the hub
    sp.over(cx, cy, INK);
    if k == 2 {
        for (dx, dy) in [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            sp.over(cx + dx, cy + dy, INK);
        }
    }
    let _ = cyi;
    sp.blit_at(cv, 0, 0, None, fade);
    (vx as f32, (vy - 2 * k - 1) as f32)
}

/// Smoke clouds puffing from the relief valve at (vx, vy): from 75% a cloud now and then, past
/// 85% a steady stream, each rising, swelling, drifting and fading.
pub(super) fn clouds(cv: &mut Canvas, k: i32, (vx, vy): (f32, f32), f: f32, t: f64, fade: f32) {
    if f < 0.75 {
        return;
    }
    let kf = k as f32;
    let (every, life) = if f >= 0.85 { (0.32, 1.6) } else { (0.9, 1.3) };
    let born = (t / every).floor();
    for j in 0..6 {
        let b = born - j as f64;
        let age = ((t - b * every) / life) as f32;
        if !(0.0..1.0).contains(&age) {
            continue;
        }
        let sway = ((b * 1.7).sin() * 0.8) as f32;
        let (x, y) = (vx + (age * 3.0 + sway * age) * kf, vy - age * 9.0 * kf);
        let r = (0.8 + age * 2.2) * kf;
        let a = (1.0 - age).powf(0.8) * 0.85 * fade;
        let c = mix(hx(0xe8ecf0), hx(0x9aa2aa), age);
        for (ox, oy, rr) in [(0.0, 0.0, 1.0), (-0.7, 0.3, 0.7), (0.7, 0.25, 0.75)] {
            cv.disc(x + ox * r, y + oy * r, (rr * r).round().max(1.0) as i32, c, a);
        }
        cv.disc(x - 0.3 * r, y - 0.35 * r, (0.4 * r).round().max(1.0) as i32, hx(0xffffff), a * 0.7);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numerals() {
        assert_eq!(roman(1), "I");
        assert_eq!(roman(4), "IV");
        assert_eq!(roman(9), "IX");
        assert_eq!(roman(14), "XIV");
    }
}
