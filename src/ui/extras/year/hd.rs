//! The turning year in the Sky Garden: finer litter on the island's grass, and the flecks.
use super::*;
use crate::ui::hd::px::{Light, Paint, cl};
use crate::ui::hd::world::Geo;

/// The deepest drift (px).
pub(super) const DEEP: [i32; 4] = [2, 3, 5, 6];
/// (the seed head's last row is its stalk: it is repeated to the stalk's length. White on the
/// white clouds is lost, so every pale head has a dark side)
const HD: [&[Art]; 3] = [
    &[&[".ggg..", ".g.gg.", ".gdWWd", ".gdWWd", ".gW.Wd", "gg...."], &[".WWd.", "WWWWd", "dWWwd", ".dgd.", "gg.gg", ".ggg."]],
    &[&[".s..", ".sS.", "sSSs", ".sSS", ".Sg.", ".g.."], &[".sS", "sSS", "sSS", ".SS", ".g.", ".g."]],
    &[&[".ca.", "cabb"], &["a.b.", "aabb", ".cb."], &["ca..", ".bba"], &[".ab", "ab."]],
];

/// A litter colour in the scene's light.
fn lit(l: &Light, c: Rgb) -> Rgb {
    let diff = match c {
        SNOW | RUSSET_LT | LILAC => 0.95,
        RUSSET => 0.8,
        SNOW_SH | SEED | STEM => 0.7,
        _ => 0.5,
    };
    if [SNOW, SNOW_SH, SNOW_DP].contains(&c) {
        return l.sh(c, diff);
    }
    // (it keeps much of its own colour, or the moon turns it all black)
    l.tone(c, diff, Some(if l.m.night() { 0.5 } else { 0.55 }))
}
/// The colour `i` px under a drift's top, in one `h` px deep.
fn drift(i: i32, h: i32) -> Rgb {
    if i < (h + 1) / 3 || i == 0 {
        SNOW
    } else if i < h - (h + 1) / 3 {
        SNOW_SH
    } else {
        SNOW_DP
    }
}

/// Litter on the island's grass (layer stage 11, after the beds). `low`: the disk is nearly full.
pub fn litter_hd<P: Paint>(cv: &mut P, l: &Light, g: &Geo, d: Dress, ld: i32, low: bool) {
    // (on fire the island chars what lies on it, and the snow is gone)
    if d.season == Season::Winter && ld >= 3 {
        return;
    }
    let lawn = Lawn::new(d, 2, low, g.cx0, g.tx);
    let kept =
        |x: i32| g.beds.iter().any(|b| b.lift == 0 && (b.x0 - 4..=b.x1 + 4).contains(&x)) || g.spots.pond.is_some_and(|(a, b)| (a - 4..=b + 4).contains(&x));
    let sy = |x: i32| g.surf_at(x as f32).round() as i32;
    if d.season == Season::Winter {
        let deep = DEEP[d.step.min(3) as usize].min(if g.small { 4 } else { 6 });
        for (x, &n) in lawn.drifts(g.w, deep, 2.0, &kept).iter().enumerate() {
            let x = x as i32;
            for i in 0..n {
                cv.pi(x, sy(x) - n + i, lit(l, drift(i, n)));
            }
        }
        return;
    }
    let art = HD[d.season.id() as usize];
    for (j, x) in lawn.spots(g.w) {
        let jf = j as f32;
        let mut rows = art[(hs(jf, 33.0) * art.len() as f32) as usize % art.len()].to_vec();
        if d.season == Season::Summer {
            let tall = if g.small { 6 } else { 9 + (hs(jf, 39.0) * 4.0) as usize };
            let stalk = rows[rows.len() - 1];
            rows.resize(tall.max(rows.len()), stalk);
        }
        let wide = rows[0].len() as i32;
        if (x..x + wide).all(|x| x < g.w && lawn.on(x) && !kept(x)) {
            // (leaves lie in the grass, not on its tips)
            let y = sy(x + wide / 2) - if d.season == Season::Autumn { 0 } else { 1 };
            sprite(&rows, x, y, hs(jf, 34.0) < 0.5, &mut |x, y, c| cv.pi(x, y, lit(l, c)));
        }
    }
}

/// The flecks, `k` of them in (0..1): the standard look's paths at twice the size.
pub(super) fn flecks(cv: &mut Canvas, sc: &HdScene, step: i64, season: Season, k: f32) {
    let g = &sc.layer.geo;
    let Some(area) = Air::new(season, g.cx0 / 2.0, 8.0, g.horizon as f32 / 2.0, g.gy as f32 / 2.0) else { return };
    // (the fire takes them)
    let k = k * (1.0 - cl(sc.si.heat - 2.0));
    for f in (0..area.count(MANY_HD.0, MANY_HD.1)).filter_map(|i| fleck(i, step, &area, season)) {
        let rows: Art = match season {
            Season::Spring => &["wW", "W."],
            Season::Summer => &["s.s", ".s.", ".S."],
            Season::Autumn => &["ab", ".b"],
            Season::Winter if hs(f.i as f32, 43.0) < 0.5 => &["N"],
            Season::Winter => &["NN", "NN"],
        };
        sprite(rows, (f.x * 2.0).round() as i32, (f.y * 2.0).round() as i32, false, &mut |x, y, c| {
            Paint::pa(cv, x as f32, y as f32, lit(sc.l, c), f.a * k);
        });
    }
}
