//! The scribe's lectern: the bench of a ChatGPT work chat (a sundew in glasses).
//!
//! In place of the workbench, a slanted wooden lectern on a turned post, a tray at its far foot and
//! the ink well: the session's token vial in a brass holder. Working, the scribe writes gold lines
//! (the tokens, in ink) on a long sheet whose written part slides over the far edge and folds into
//! the tray. Idle, the sheet is rolled and tied with a lilac ribbon, the quill stands in the ink
//! well, and the scribe dozes under an open book tented over its head.
//!
//! Sizes are standard px × k (k = 1 normal, 2 HD), from the station's left edge `x0` and the
//! floor `fy`, like the rest of the lab.

use super::super::canvas::Canvas;
use super::super::hd::px::{Rgb, Spr, hx};
use super::{BRASS, GOLD, WOOD, outline};

const PAPER: [Rgb; 4] = [hx(0x8a8270), hx(0xc8bea4), hx(0xeae2cc), hx(0xfff8e6)];
/// The ribbon round the rolled sheet.
const RIBBON: Rgb = hx(0xB4A2F0);
/// The book's cover, and its shade.
const COVER: [Rgb; 3] = [hx(0x3a52a0), hx(0x6a8ae0), hx(0x8aa8f0)];

/// The desk's near and far ends, and its top's height at x.
fn desk(k: i32, x0: i32, fy: i32) -> (i32, i32, impl Fn(i32) -> i32) {
    let (lx0, lx1) = (x0 + 11 * k, x0 + 21 * k);
    let (yn, yf) = (fy - 10 * k, fy - 13 * k);
    (lx0, lx1, move |x: i32| yn + ((yf - yn) as f32 * (x - lx0) as f32 / (lx1 - lx0) as f32).round() as i32)
}

/// The ink well (the token vial): its left wall and its bottom.
pub(super) fn vial_at(k: i32, x0: i32, fy: i32) -> (i32, i32) {
    (x0 + 26 * k, fy - 6 * k)
}

fn rect(sp: &mut Spr, (x0, y0, x1, y1): (i32, i32, i32, i32), c: Rgb) {
    for y in y0..y1 {
        for x in x0..x1 {
            sp.p(x as f32, y as f32, c);
        }
    }
}

/// The wooden parts and the brass holder (part of the cached room).
pub(super) fn lectern(cv: &mut Canvas, k: i32, x0: i32, fy: i32) {
    let mut sp = Spr::new();
    let (lx0, lx1, top) = desk(k, x0, fy);
    // the slanted top, a lip at the near edge to hold the sheet
    for x in lx0..lx1 {
        let yt = top(x);
        for j in 0..2 * k {
            sp.p(
                x as f32,
                (yt + j) as f32,
                if j == 0 {
                    WOOD[3]
                } else if j < k + 1 {
                    WOOD[2]
                } else {
                    WOOD[1]
                },
            );
        }
    }
    for j in 0..k {
        sp.p(lx0 as f32, (top(lx0) - 1 - j) as f32, WOOD[3]);
    }
    // a turned post with a bulge, and a wide foot
    let pcx = x0 + 15 * k;
    for y in top(pcx) + 2 * k..fy - k {
        let bulge = i32::from((0..2 * k).contains(&(y - (fy - 6 * k))));
        for j in -bulge..2 * k + bulge {
            sp.p(
                (pcx + j) as f32,
                y as f32,
                if j < 1 {
                    WOOD[3]
                } else if j < k + 1 {
                    WOOD[2]
                } else {
                    WOOD[1]
                },
            );
        }
    }
    for x in x0 + 12 * k..x0 + 20 * k {
        sp.p(x as f32, (fy - k) as f32, WOOD[2]);
        if k == 2 {
            sp.p(x as f32, (fy - 1) as f32, WOOD[1]);
        }
    }
    // the tray at the far foot, for the written sheet
    let (tr0, tr1) = (x0 + 20 * k, x0 + 25 * k);
    for x in tr0..tr1 {
        for j in 0..2 * k {
            sp.p(x as f32, (fy - 2 * k + j) as f32, if j == 0 { WOOD[3] } else { WOOD[1] });
        }
    }
    sp.p(tr0 as f32, (fy - 2 * k - 1) as f32, WOOD[3]);
    sp.p((tr1 - 1) as f32, (fy - 2 * k - 1) as f32, WOOD[3]);
    // the ink well's brass holder: a ring, a stem, a foot
    let (vx, vbot) = vial_at(k, x0, fy);
    rect(&mut sp, (vx - k, vbot, vx + 5 * k, vbot + k), BRASS[2]);
    rect(&mut sp, (vx + k, vbot + k, vx + 2 * k, fy), BRASS[1]);
    rect(&mut sp, (vx - k, fy - k, vx + 4 * k, fy), BRASS[1]);
    outline(&mut sp);
    sp.blit_at(cv, 0, 0, None, 1.0);
}

/// The sheet: writing (spread on the desk, spilling over the far edge into the tray, gold lines
/// on it) or rolled up and tied. `t`: seconds, for the sway of the hanging part.
pub(super) fn sheet(cv: &mut Canvas, k: i32, (x0, fy): (i32, i32), writing: bool, t: f64, fade: f32) {
    let mut sp = Spr::new();
    let (lx0, lx1, top) = desk(k, x0, fy);
    let yf = top(lx1);
    let (tr0, tr1) = (x0 + 20 * k, x0 + 25 * k);
    if writing {
        for x in lx0 + 1..=lx1 {
            sp.p(x as f32, (top(x) - 1) as f32, PAPER[2]);
            if k == 2 {
                sp.p(x as f32, (top(x) - 2) as f32, PAPER[3]);
            }
        }
        // over the far edge, a little wave in it, down to the tray
        for j in 0..fy - 3 * k - (yf - 1) {
            let w0 = if j > 2 * k { ((j as f64 / (1.5 * k as f64) + t * 2.0).sin() * 0.6).round() as i32 } else { 0 };
            for w in 0..k {
                sp.p((lx1 + w + w0) as f32, (yf - 1 + j) as f32, if w == 0 { PAPER[2] } else { PAPER[1] });
            }
        }
        // folds piled in the tray
        for i in 0..if k == 2 { 3 } else { 2 } {
            for x in tr0 + 1..tr1 - 1 {
                sp.p(x as f32, (fy - 2 * k - 1 - i) as f32, if i % 2 == 0 { PAPER[2] } else { PAPER[1] });
            }
        }
    } else {
        // rolled up on the desk, tied with a lilac ribbon
        let rcx = lx0 + 6 * k;
        let (rcy, rr) = (top(rcx) as f32 - 1.5 * k as f32, 1.5 * k as f32);
        for yy in (rcy - rr).floor() as i32 - 1..(rcy + rr).ceil() as i32 + 1 {
            if (yy as f32 + 0.5 - rcy).abs() > rr {
                continue;
            }
            for xx in rcx - 3 * k..rcx + 3 * k {
                sp.p(xx as f32, yy as f32, if (yy as f32) < rcy { PAPER[2] } else { PAPER[1] });
            }
        }
        for yy in (rcy - rr) as i32..(rcy + rr) as i32 {
            sp.over(rcx as f32, yy as f32, RIBBON);
        }
    }
    outline(&mut sp);
    if writing {
        // gold writing: the tokens in ink, brightest by the quill
        for x in lx0 + 2 * k..lx1 - 1 {
            if (x / k) % 4 != 3 {
                sp.over(x as f32, (top(x) - if k == 2 { 2 } else { 1 }) as f32, if x < lx0 + 4 * k { GOLD[3] } else { GOLD[2] });
            }
        }
        let step = if k == 2 { 2 * k } else { 2 };
        let mut j = k;
        while j < fy - 3 * k - (yf - 1) {
            sp.over(lx1 as f32, (yf - 1 + j) as f32, GOLD[1]);
            j += step;
        }
    }
    sp.blit_at(cv, 0, 0, None, fade);
}

/// The quill in the hand at (hx, hy): a gold nib on the page, the white feather standing up out of
/// the hand; `bob` the nib's little scratch.
pub(super) fn quill(cv: &mut Canvas, k: i32, (hx_, hy): (i32, i32), bob: f32, fade: f32) {
    let mut sp = Spr::new();
    let (nx, ny) = (hx_ as f32 + 1.0, hy as f32 + 1.0 + bob);
    let n = 6 * k;
    for i in 0..n {
        let u = i as f32 / n as f32;
        let (x, y) = (nx + i as f32 * 0.25, ny - i as f32);
        sp.p(x, y, if i < k { GOLD[2] } else { PAPER[3] });
        if u > 0.25 {
            sp.p(x + 1.0, y, if u < 0.85 { PAPER[2] } else { PAPER[1] });
        }
        if u > 0.4 && k == 2 {
            sp.p(x - 1.0, y, PAPER[2]);
        }
    }
    outline(&mut sp);
    sp.blit_at(cv, 0, 0, None, fade);
}

/// The quill parked in the ink well, standing out of the vial's mouth at (x, y_top).
pub(super) fn parked_quill(cv: &mut Canvas, k: i32, (x, y): (i32, i32), fade: f32) {
    let mut sp = Spr::new();
    for i in 0..5 * k {
        let (px, py) = (x as f32 - i as f32 * 0.3, (y - i) as f32);
        sp.p(px, py, if i > k { PAPER[3] } else { PAPER[1] });
        if i as f32 > 1.5 * k as f32 {
            sp.p(px + 1.0, py, PAPER[2]);
        }
    }
    outline(&mut sp);
    sp.blit_at(cv, 0, 0, None, fade);
}

/// An open book tented over a dozing head: its spine at (cx, head − 2.5k), the covers sloping down
/// either side, the pages' edges under them.
pub(super) fn book_tent(cv: &mut Canvas, k: i32, (cx, head): (i32, i32), fade: f32) {
    let mut sp = Spr::new();
    let kf = k as f32;
    let (bty, half, drop) = (head as f32 - 2.5 * kf, 4.5 * kf, 3.5 * kf);
    for side in [-1.0f32, 1.0] {
        for i in 0..=half as i32 {
            let y0 = bty + i as f32 * drop / half;
            let x = cx as f32 + side * i as f32;
            for j in 0..=k {
                sp.p(x, y0 + j as f32, if j == 0 { COVER[1] } else { COVER[0] });
            }
            sp.p(x, y0 + kf + 1.0, PAPER[2]);
        }
    }
    sp.p(cx as f32, bty - 1.0, COVER[2]);
    outline(&mut sp);
    sp.blit_at(cv, 0, 0, None, fade);
}
