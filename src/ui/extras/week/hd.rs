//! The week scene in HD: seven small islands over the sea of clouds, at a dusk of its own.
use super::{Brush, INKS, Key, PALE, SKY, UNKNOWN};
use crate::ui::color::*;
use crate::ui::hd::px::{INK, Light, Paint, Spr};
use crate::ui::hd::{rig, world};
use std::collections::BTreeMap;

pub const HEAD4: &[&str] = &["...TTT...", ".HTTTTTH.", ".TDHHHDT.", "TTHCCCHTT", "TTHCcCHTT", "HTHCCCHTH", ".HDHHHDH.", ".DHHHHHD.", "...DDD..."];
pub const HEAD6: &[&str] = &[
    ".....TTT.....",
    "...HTTTTTH...",
    "..HHDTTTDHH..",
    ".HHHHDHDHHHH.",
    ".TTDHHCHHDTT.",
    "TTTHHCCCHHTTT",
    "TTTDCCcCCDTTT",
    "DTTHHCCCHHTTD",
    ".DDDHHCHHDDD.",
    ".HHHHDHDHHHH.",
    "..HHDHHHDHH..",
    "...DHHHHHD...",
    ".....DDD.....",
];
pub const BUD4: &[&str] = &["....T....", "...HTH...", "..HHTHH..", "..HHTHH..", ".GHHTHHG.", ".GHHHHHG.", ".GGHHHGG.", "..GGHGG..", "...GGG..."];
pub const BUD6: &[&str] = &[
    "......T......",
    ".....HTH.....",
    "....HHTHH....",
    "...HHHTHHH...",
    "...HHHTHHH...",
    "..HHHHTHHHH..",
    "..GHHHTHHHG..",
    "..GHHHHHHHG..",
    "..GGHHHHHGG..",
    "..GGGHHHGGG..",
    "...GGGHGGG...",
    "....GGGGG....",
    "......G......",
];
const BOW: &[&str] = &["RRR......RRR", "RRRRR..RRRRR", "RRRRRKKRRRRR", "RRRRRKKRRRRR", "RRRRR..RRRRR", "RRR......RRR"];
const LEAF: &[&str] = &["LLL...", "LLLLL.", ".EELLL"];

/// A head as a sprite with the characters' outline, as px round its middle.
pub fn head_px(rows: &[&str], r: i32) -> BTreeMap<(i32, i32), (Rgb, f32)> {
    let mut s = Spr::new();
    s.pat(-r, -r, rows, &INKS, false);
    s.outline(-0.6, -0.8, INK, 0.78, 0.42);
    s.px.iter().map(|(k, c)| (*k, (*c, 1.0))).collect()
}

/// The sky, the clouds and the seven islands; the label rows' px are darkened for the words.
pub fn backdrop<P: Paint>(cv: &mut P, key: &Key) {
    let g = &key.geo;
    // the usual dusk ends in peach, which honey is lost on: a quieter one, the same every time
    let mut m = rig::rig(18.9, 0.0, false);
    m.sky = SKY;
    m.bloom = 0.15;
    m.mist = 0.0;
    m.grade_k = 0.0;
    let horizon = g.g * 72 / 100;
    m.key = hex(0xE0C0B0);
    m.key_k = 1.1;
    let l = Light::new(m, g.w as f32, horizon as f32);
    // the clouds stay close together in tone: the pale stems stand on them
    let mut dim = m;
    dim.haze = hex(0x5E4F80);
    dim.cloud_lit = hex(0x5A5584);
    dim.cloud_dark = hex(0x40436A);
    // (a cloud's rim is halfway from the key light to white: this key makes it the lit tone, for a
    // light rim here would be one more pale line)
    dim.key = dim.cloud_lit.map(|v| 2.0 * v - 255.0);
    world::week_backdrop(cv, &l, &Light::new(dim, g.w as f32, horizon as f32), horizon, g.g as f32 * 0.68);
    let rock = [l.sh(hex(0x5A4E50), 0.25), l.sh(hex(0x7A6656), 0.38), l.sh(hex(0x94806A), 0.5)];
    let grass = [l.sh(hex(0x78A050), 0.8), l.sh(hex(0x4F7A3C), 0.7)];
    let soil = [l.sh(hex(0x5A3E2C), 0.7), l.sh(hex(0x7A583C), 0.7)];
    for (i, len) in key.len.iter().enumerate() {
        let cx = g.cx(i);
        let side = if l.sx > cx as f32 { 1.0 } else { -1.0 };
        for x in cx - g.hw..=cx + g.hw {
            let u = (x - cx) as f32 / g.hw.max(1) as f32;
            // (the underside is worn in lumps, never below its own round)
            let worn = 0.86 + 0.14 * ((x - cx) as f32 * 0.42 + i as f32 * 2.1).sin();
            let deep = 3.0 + (g.dep - 4) as f32 * (1.0 - u * u).max(0.0).powf(0.7) * worn;
            let tilled = *len > UNKNOWN && (x - cx).abs() <= g.patch;
            for k in 0..=deep as i32 {
                let f = k as f32 / deep;
                let c = if tilled && k < 3 {
                    soil[usize::from((x + k).rem_euclid(5) == 0)]
                } else if k < 4 {
                    grass[(k / 2) as usize]
                } else if f + 0.12 * (x as f32 * 0.55).sin() > 0.74 || k as f32 > deep - 2.0 {
                    rock[0]
                } else if f + 0.12 * (x as f32 * 0.31 + i as f32).sin() < 0.36 + 0.14 * u * side {
                    rock[2]
                } else {
                    rock[1]
                };
                cv.pi(x, g.g + k, c);
            }
        }
    }
    let first = g.h - if g.two { 2 } else { 1 } * g.ch;
    // (from nothing to full over the first row and a little above it: an edge would read as a bar)
    let ramp = first - 4;
    for y in ramp.max(0)..g.h {
        let u = ((y - ramp + 1) as f32 / 12.0).min(1.0);
        let a = 0.6 * u * u * (3.0 - 2.0 * u);
        for x in 0..g.w {
            cv.pa(x as f32, y as f32, hex(0x1B1830), a);
        }
    }
}

/// The week before: two thin lines and a ring.
pub fn pale(b: &mut Brush, x: i32, cy: i32, r: i32, ground: i32) {
    for y in cy + r + 1..ground {
        b.dot(x, y, PALE, 0.5);
        b.dot(x + 2, y, PALE, 0.5);
    }
    for (dx, dy) in (-r..=r).flat_map(|dx| (-r..=r).map(move |dy| (dx, dy))) {
        let d = dx * dx + dy * dy;
        if (r * r - r..=r * r + r * 4 / 5).contains(&d) {
            b.dot(x + 1 + dx, cy + dy, PALE, 0.7);
        }
    }
}

/// A pair of leaves on a stem at `x`.
pub fn leaves(b: &mut Brush, x: i32, y: i32, a: f32) {
    let right: Vec<String> = LEAF.iter().map(|r| r.chars().rev().collect()).collect();
    b.pat(x - 7, y - 2, LEAF, 1, a);
    b.pat(x + 3, y - 8, &right.iter().map(|s| s.as_str()).collect::<Vec<_>>(), 1, a);
}

/// The biggest day's ribbon, round the stem at `x`, its top row at `y`.
pub fn bow(b: &mut Brush, x: i32, y: i32, a: f32) {
    b.pat(x - 5, y, BOW, 1, a);
}
