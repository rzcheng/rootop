//! The Rubik's cube a scientist solves when its turn is done: a little cube held in both hands in
//! front of it, three faces in view (the top, the front, the right; 3×3 stickers in HD, a pixel a
//! sticker at normal size), twisted a layer at a time until it's solved, then tossed up over its
//! head with a sparkle, caught, and scrambled again.
//!
//! The cube is a real one (54 stickers turned in 3-D), so every twist moves the right stickers: a
//! loop scrambles it with a flurry of turns seeded by the loop's number, then undoes them one by
//! one. Each twist shows its layer mid-turn (slid a pixel or two) for a beat before the stickers
//! land. Sizes are standard px × k (k = 1 normal, 2 HD).

use super::super::canvas::Canvas;
use super::super::hd::px::{Rgb, Spr, WHITE, hx, mix};
use super::{INK, Kind, LabCache, Pose, outline};

/// The sticker colours, toned for the dark lab, by the face they start on: right red, left
/// orange, up white, down yellow, front green, back blue.
const STICKERS: [Rgb; 6] = [hx(0xC8443A), hx(0xE88A34), hx(0xE4E0D2), hx(0xE6C23E), hx(0x3EA85A), hx(0x3E6ED0)];
/// The black plastic between the stickers.
const PLASTIC: Rgb = hx(0x1a1a20);

/// The twists a loop scrambles and then undoes.
const TWISTS: usize = 14;
/// The solve's rhythm, a twist at a time (seconds each): it studies the cube, makes a couple of
/// deliberate turns, then rips through a burst at superspeed, pauses to look, and finishes with
/// another burst and a last turn. A twist of `FAST` or less is a superspeed one.
const PACE: [f64; TWISTS] = [0.8, 0.45, 0.4, 0.07, 0.07, 0.07, 0.07, 0.07, 0.6, 0.07, 0.07, 0.07, 0.07, 0.35];
const FAST: f64 = 0.1;
/// The loop, in seconds: the scramble (a flurry of turns), the solve (each twist's last part
/// mid-turn: `TURNING`, or half of a superspeed twist), solved in its hands with a glint, tossed up
/// over its head and caught, and a moment in its hands before the next scramble.
const MIX: f64 = 1.0;
const TURNING: f64 = 0.2;
const HOLD: f64 = 0.7;
const TOSS: f64 = 1.1;
const CATCH: f64 = 0.4;
const fn total(p: &[f64]) -> f64 {
    let (mut s, mut i) = (0.0, 0);
    while i < p.len() {
        s += p[i];
        i += 1;
    }
    s
}
/// The solve, and a whole loop: about 3.2 s and 6.4 s.
const SOLVE: f64 = total(&PACE);
const LOOP: f64 = MIX + SOLVE + HOLD + TOSS + CATCH;

/// A quarter turn of one outer layer: about the x axis (R, L) or the y axis (U, D), which layer
/// (±1), and which way (±1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Twist {
    axis: usize,
    layer: i8,
    dir: i8,
}

impl Twist {
    fn undo(self) -> Twist {
        Twist { dir: -self.dir, ..self }
    }
}

/// A sticker: where it is (-1..1 on each axis: x right, y up, z toward you), the way it faces,
/// and its colour (an index into [`STICKERS`]).
#[derive(Clone, Copy)]
struct Sticker {
    at: [i8; 3],
    n: [i8; 3],
    c: u8,
}

/// A 3×3×3 cube.
#[derive(Clone)]
struct Rubik([Sticker; 54]);

impl Rubik {
    fn solved() -> Rubik {
        let mut s = [Sticker { at: [0; 3], n: [0; 3], c: 0 }; 54];
        let mut i = 0;
        for (c, (axis, sign)) in [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)].into_iter().enumerate() {
            for a in -1..=1 {
                for b in -1..=1 {
                    let mut at = [0i8; 3];
                    at[axis] = sign;
                    at[(axis + 1) % 3] = a;
                    at[(axis + 2) % 3] = b;
                    let mut n = [0i8; 3];
                    n[axis] = sign;
                    s[i] = Sticker { at, n, c: c as u8 };
                    i += 1;
                }
            }
        }
        Rubik(s)
    }

    fn turn(&mut self, t: Twist) {
        let rot = |[x, y, z]: [i8; 3]| match (t.axis, t.dir > 0) {
            (0, true) => [x, -z, y],
            (0, false) => [x, z, -y],
            (_, true) => [z, y, -x],
            (_, false) => [-z, y, x],
        };
        for s in &mut self.0 {
            if s.at[t.axis] == t.layer {
                s.at = rot(s.at);
                s.n = rot(s.n);
            }
        }
    }

    /// The three faces in view, 3×3 each as (row, column): the top (its nearest row first, left
    /// to right), the front (top row first), the right (top row first, its nearest column first).
    fn faces(&self) -> [[[u8; 3]; 3]; 3] {
        let mut f = [[[0u8; 3]; 3]; 3];
        for s in &self.0 {
            let [x, y, z] = s.at.map(|v| (v + 1) as usize);
            match s.n {
                [0, 1, 0] => f[0][2 - z][x] = s.c,
                [0, 0, 1] => f[1][2 - y][x] = s.c,
                [1, 0, 0] => f[2][2 - y][2 - z] = s.c,
                _ => {}
            }
        }
        f
    }
}

/// The twists that scramble loop `n` (no two in a row on the same layer, so none undoes the last).
fn twists(n: i64) -> [Twist; TWISTS] {
    let mut h = (n as u64) ^ 0x5DEE_CE66_D1CE_4E5B;
    let mut next = || {
        // splitmix64
        h = h.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = h;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let mut out = [Twist { axis: 0, layer: 1, dir: 1 }; TWISTS];
    let mut last = None;
    for t in &mut out {
        loop {
            let r = next();
            let tw = Twist { axis: (r & 1) as usize, layer: if r & 2 == 0 { 1 } else { -1 }, dir: if r & 4 == 0 { 1 } else { -1 } };
            if last != Some((tw.axis, tw.layer)) {
                last = Some((tw.axis, tw.layer));
                *t = tw;
                break;
            }
        }
    }
    out
}

/// Where in its loop a scientist is.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Mix,
    /// solving; `true` in a superspeed burst
    Solve(bool),
    Hold,
    /// tossed up, 0..1 of the way
    Toss(f64),
    Catch,
}

/// The cube at `ph` seconds: its stickers, the layer mid-turn (if any) and the stage.
fn beat(ph: f64) -> (Rubik, Option<Twist>, Stage) {
    let n = (ph / LOOP).floor();
    let u = ph - n * LOOP;
    let tw = twists(n as i64);
    let mut cube = Rubik::solved();
    if u < MIX {
        // a flurry of turns, each half spent mid-turn
        let v = u / MIX * TWISTS as f64;
        let i = (v as usize).min(TWISTS - 1);
        for &t in &tw[..i] {
            cube.turn(t);
        }
        return (cube, (v.fract() >= 0.5).then_some(tw[i]), Stage::Mix);
    }
    let v = u - MIX;
    if v < SOLVE {
        // undone one twist at a time, the last first, at the rhythm's pace
        let (mut j, mut at) = (0, 0.0);
        while j < TWISTS - 1 && at + PACE[j] <= v {
            at += PACE[j];
            j += 1;
        }
        for &t in &tw[..TWISTS - j] {
            cube.turn(t);
        }
        let turn = TURNING.min(PACE[j] * 0.5);
        let turning = v - at >= PACE[j] - turn;
        return (cube, turning.then(|| tw[TWISTS - 1 - j].undo()), Stage::Solve(PACE[j] <= FAST));
    }
    let v = v - SOLVE;
    let stage = if v < HOLD {
        Stage::Hold
    } else if v < HOLD + TOSS {
        Stage::Toss((v - HOLD) / TOSS)
    } else {
        Stage::Catch
    };
    (cube, None, stage)
}

/// Whether a sticker of `face` (0 top, 1 front, 2 right) at (row, column) is in the turning layer.
fn in_layer(t: Twist, face: usize, row: usize, col: usize) -> bool {
    match (t.axis, t.layer, face) {
        // U and D: the top face turns whole with U; the front's and right's top or bottom row
        (1, 1, 0) => true,
        (1, _, 0) => false,
        (1, 1, _) => row == 0,
        (1, _, _) => row == 2,
        // R and L: the right face turns whole with R; the top's and front's right or left column
        (_, 1, 2) => true,
        (_, _, 2) => false,
        (_, 1, _) => col == 2,
        _ => col == 0,
    }
}

/// The cube's size (scene px, before its outline): wide and tall, and how far its top face rises
/// over the front's top edge.
fn size(k: i32) -> (i32, i32, i32) {
    if k == 2 { (10, 10, 2) } else { (4, 4, 1) }
}

/// Paints the cube with its front face's top-left at `(x, y)`, the turning layer (if any) slid a
/// pixel or two the way it turns; with its holder's mittens on its sides when `mitts` is given.
fn cube(cv: &mut Canvas, k: i32, (x, y): (i32, i32), faces: &[[[u8; 3]; 3]; 3], turning: Option<Twist>, mitts: Option<(Rgb, Rgb)>, fade: f32) {
    let mut sp = Spr::new();
    // light from the top left: the top face lit, the right one in shade
    let shade = |face: usize, c: Rgb| match face {
        0 => mix(c, WHITE, 0.14),
        1 => c,
        _ => mix(c, INK, 0.3),
    };
    // the turning layer slides k px: sideways for U and D, up or down for R and L
    let off = turning.map_or((0, 0), |t| if t.axis == 1 { (t.dir as i32 * k, 0) } else { (0, t.dir as i32 * k) });
    // (x, y, colour, turning) for every pixel, still ones first
    let mut px: Vec<(i32, i32, Rgb, bool)> = Vec::with_capacity(128);
    let mut put = |face: usize, (row, col): (usize, usize), gap: bool, (px_, py): (i32, i32)| {
        let c = if gap { shade(face, PLASTIC) } else { shade(face, STICKERS[faces[face][row][col] as usize]) };
        px.push((x + px_, y + py, c, turning.is_some_and(|t| in_layer(t, face, row, col))));
    };
    if k == 2 {
        // 2×2 stickers with a pixel of plastic between, the top and right faces foreshortened to
        // a pixel a sticker, sheared back at 45°
        for yy in 0..8 {
            for xx in 0..8 {
                put(1, ((yy / 3) as usize, (xx / 3) as usize), xx % 3 == 2 || yy % 3 == 2, (xx, yy));
            }
        }
        // a pixel of plastic along the edges where the faces meet, then the top's and right's
        // nearest row and column, foreshortened to a pixel
        for d in 1..=2 {
            let edge = d == 1;
            let n = 0;
            for xx in 0..8 {
                put(0, (n, (xx / 3) as usize), edge || xx % 3 == 2, (xx + d, -d));
            }
            for yy in 0..8 {
                put(2, ((yy / 3) as usize, n), edge || yy % 3 == 2, (7 + d, yy - d));
            }
        }
    } else {
        // a pixel a sticker (plastic between would leave only dots): the front whole, the top's
        // and right's nearest row and column
        for yy in 0..3 {
            for xx in 0..3 {
                put(1, (yy as usize, xx as usize), false, (xx, yy));
            }
            put(0, (0, yy as usize), false, (yy + 1, -1));
            put(2, (yy as usize, 0), false, (3, yy - 1));
        }
    }
    px.sort_by_key(|p| p.3);
    for (px_, py, c, moving) in px {
        let (dx, dy) = if moving { off } else { (0, 0) };
        sp.p((px_ + dx) as f32, (py + dy) as f32, c);
    }
    // the mittens: one each side, the hand doing the twist on the turning layer
    if let Some((lt, md)) = mitts {
        // the left on the front's middle row, the right on the right face's (higher: it's sheared)
        let (w, _, _) = size(k);
        let (mut ly, mut ry) = if k == 2 { (y + 3, y) } else { (y + 1, y) };
        let row = if k == 2 { 3 } else { 1 };
        if let Some(t) = turning {
            match (t.axis, t.layer) {
                (1, 1) => ry -= row,
                (1, _) => ry += row,
                (_, 1) => ry += off.1,
                _ => ly += off.1,
            }
        }
        // each hand wraps a side: k wide, a pixel taller than it is wide, and in HD a thumb over
        // the front face's edge
        for (side, (mx, my)) in [(-1, (x - k, ly)), (1, (x + w - k, ry))] {
            for oy in 0..k + 1 {
                for ox in 0..k {
                    sp.p((mx + ox) as f32, (my + oy) as f32, if oy == 0 { lt } else { md });
                }
            }
            if k == 2 && side < 0 {
                sp.p((x) as f32, (my + 1) as f32, lt);
            }
        }
    }
    outline(&mut sp);
    // a glint on the front's top-left sticker
    if k == 2 {
        sp.over(x as f32, y as f32, mix(sp.at(x, y).unwrap_or(WHITE), WHITE, 0.45));
    }
    sp.blit_at(cv, 0, 0, None, fade);
}

/// A four-point sparkle centred on (x, y), `a` its opacity.
fn sparkle(cv: &mut Canvas, k: i32, (x, y): (i32, i32), a: f32) {
    let c = hx(0xFFF6D0);
    cv.pa(x as f32, y as f32, WHITE, a);
    for r in 1..=k {
        let ar = a * if r == 1 { 0.8 } else { 0.45 };
        for (dx, dy) in [(r, 0), (-r, 0), (0, r), (0, -r)] {
            cv.pa((x + dx) as f32, (y + dy) as f32, c, ar);
        }
    }
}

/// A scientist solving its cube, feet at (x, fy): standing in front of its stool, the cube held in
/// both hands under its face; it bobs with each twist. Solved, sparkles twinkle either side of it,
/// then it tosses the cube up over its head (both arms up, sparkles at the top) and catches it.
pub(super) fn play(cv: &mut Canvas, k: i32, (x, fy): (i32, i32), kind: Kind, ph: f64, fade: f32, cache: &mut LabCache) {
    let (rubik, turning, stage) = beat(ph);
    let faces = rubik.faces();
    let (w, h, rise) = size(k);
    // its front face's top-left: held in front of its belly, under its glasses (the mushroom's a
    // touch lower, under its cap), its feet showing below
    let low = if kind == Kind::Mushroom { k / 2 + 1 } else { 0 };
    let (cx, cy) = if k == 2 { (x - 5, fy - 8 + low) } else { (x - 2, fy - 3 + low) };
    if let Stage::Toss(v) = stage {
        let d = cache.pose(kind, Pose::Juggle, k);
        let head = d.head;
        d.spr.blit_at(cv, x, fy, None, fade);
        // from its hands to clear over its head and back down
        let peak = fy + head - 2 * k - (h - rise);
        let lift = ((cy - peak) as f64 * (v * std::f64::consts::PI).sin()).round() as i32;
        let top = cy - lift;
        cube(cv, k, (cx, top), &faces, None, None, fade);
        // sparkles round it near the top of its flight, twinkling in turn
        if (0.25..0.8).contains(&v) {
            let n = ((v - 0.25) / 0.11) as i32;
            let spots = [(-2 * k, -rise - k), (w + k, 2 * k), (w - 2 * k, -rise - 3 * k), (-3 * k, h - rise - k)];
            for (i, &(sx, sy)) in spots.iter().enumerate() {
                if (n + i as i32) % 3 != 2 {
                    sparkle(cv, k, (cx + sx, top + sy), if (n + i as i32) % 3 == 0 { 1.0 } else { 0.6 } * fade);
                }
            }
        }
        return;
    }
    let d = cache.pose(kind, Pose::Cube, k);
    let skin = d.skin;
    // a little bob with each twist (and through the scramble's flurry)
    let bob = i32::from(turning.is_some());
    d.spr.blit_at(cv, x, fy - bob, None, fade);
    cube(cv, k, (cx, cy), &faces, turning, Some(skin), fade);
    if stage == Stage::Solve(true) {
        // superspeed: streaks whipping off both sides of the cube, flickering
        let flick = (ph / 0.06).floor() as i64;
        for (i, (sx, dir)) in [(cx - 2 * k, -1), (cx + w + k, 1)].into_iter().enumerate() {
            for j in 0..3 {
                if (flick + i as i64 + j) % 3 == 0 {
                    continue;
                }
                let yy = cy - rise + 1 + j as i32 * (h / 3);
                for l in 0..2 * k {
                    cv.pa((sx + dir * l) as f32, yy as f32, WHITE, (0.75 - l as f32 * 0.15).max(0.15) * fade);
                }
            }
        }
    }
    if stage == Stage::Hold {
        // solved: sparkles either side of it (clear of its body), twinkling in turn
        let left = (ph / 0.25).floor() as i64 % 2 == 0;
        let at = if left { (cx - 3 * k, cy - k) } else { (cx + w + 2 * k, cy - rise) };
        sparkle(cv, k, at, fade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solved(f: &[[[u8; 3]; 3]; 3]) -> bool {
        f.iter().all(|face| face.iter().flatten().all(|&c| c == face[0][0]))
    }

    #[test]
    fn the_cube_twists_until_solved_then_scrambles_again() {
        // a fresh cube shows white on top, green in front, red on the right
        assert_eq!(Rubik::solved().faces(), [[[2; 3]; 3], [[4; 3]; 3], [[0; 3]; 3]]);
        // a quarter turn four times is no turn at all, and a turn undone is none either
        let mut c = Rubik::solved();
        for t in twists(7) {
            c.turn(t);
        }
        let mixed = c.faces();
        assert!(!solved(&mixed), "fourteen twists scramble it");
        for &t in twists(7).iter().rev() {
            c.turn(t.undo());
        }
        assert!(solved(&c.faces()));
        // through a loop: scrambled while it twists, every twist changing what shows, solved at the end
        let mut last = None;
        let mut changes = 0;
        let mut at = 0.0;
        for (i, &dur) in PACE.iter().enumerate() {
            let ph = 3.0 * LOOP + MIX + at + 0.01;
            let (c, turning, stage) = beat(ph);
            assert_eq!((stage, turning), (Stage::Solve(dur <= FAST), None), "twist {i}");
            assert!(!solved(&c.faces()), "still scrambled at twist {i}");
            let (_, mid, _) = beat(ph + dur - 0.02);
            assert!(mid.is_some(), "a layer mid-turn before each twist lands");
            changes += usize::from(last.is_some_and(|f| f != c.faces()));
            last = Some(c.faces());
            at += dur;
        }
        assert!(PACE.iter().filter(|&&d| d <= FAST).count() >= 6, "bursts at superspeed");
        assert!(changes >= TWISTS - 3, "twists change the faces in view ({changes})");
        let (c, _, stage) = beat(3.0 * LOOP + MIX + SOLVE + 0.1);
        assert_eq!(stage, Stage::Hold);
        assert!(solved(&c.faces()), "solved, then held up");
        assert!(matches!(beat(4.0 * LOOP - CATCH - 0.3).2, Stage::Toss(_)));
        // the next loop scrambles it differently
        assert_ne!(beat(3.0 * LOOP + MIX + 0.1).0.faces(), beat(4.0 * LOOP + MIX + 0.1).0.faces());
    }
}
