//! `rootop --postcard [out.gif]`: an animated GIF postcard of the garden right now.
//! The scene comes from the real engine (headless, graphics density, see `ui::postcard`),
//! upscaled 2× nearest-neighbour onto a cream card with a scalloped edge, a stamp, a postmark
//! with the date and time, and a caption of counts only (no names unless `--names`).
pub mod font;
pub mod gif;

use gif::Px;

type C = [u8; 3];
const CREAM: C = [243, 234, 211];
const RIM: C = [221, 205, 171];
const FIBRE: C = [233, 222, 194];
const SHADOW: C = [44, 40, 34];
const FRAME: C = [118, 98, 70];
const CORNER: C = [146, 116, 79];
const CORNER_HI: C = [186, 156, 112];
const INK: C = [58, 72, 110];
const PAPER: C = [255, 251, 241];
const PAPER_SH: C = [205, 189, 156];
const STAMP_RED: C = [199, 86, 62];
const TITLE: C = [201, 90, 62];
const TITLE_SH: C = [139, 62, 44];
const TEXT: C = [117, 92, 63];
const WORD: C = [92, 138, 58];
const LEAF: C = [141, 196, 84];
const SKY_A: C = [150, 207, 230];
const SKY_B: C = [206, 236, 220];
const SUN: C = [247, 200, 72];
const HILL: C = [120, 184, 90];
const HILL_D: C = [93, 152, 69];
const STEM: C = [62, 120, 52];
const LEAF_A: C = [139, 206, 104];
const LEAF_B: C = [184, 228, 140];

const FIXED: [C; 23] = [
    CREAM, RIM, FIBRE, SHADOW, FRAME, CORNER, CORNER_HI, INK, PAPER, PAPER_SH, STAMP_RED, TITLE, TITLE_SH, TEXT, WORD, LEAF, SKY_A, SKY_B, SUN, HILL, HILL_D,
    STEM, LEAF_A,
];

// card layout, in scene pixels (the whole card is upscaled 2× at the end)
const ML: i32 = 10; // left / right margin
const MT: i32 = 36; // header: title, stamp, postmark
const MB: i32 = 16; // caption
const SH: i32 = 2; // drop shadow offset
const FPS: f64 = 12.0;
const XFADE: usize = 6; // frames crossfaded at the loop seam (0.5 s)

/// When to capture and how long a loop may be: (warm-up s, shortest loop s, longest loop s).
/// Live: the garden as it is, its loop the best match within 3.5-8.5 s (flying bees come round
/// in ~8 s). Demo: from 15 s into the script, which keeps ticking through `lr4 s1` finishing
/// (~15.7 s): the run blooms, petals drift, the tree sends its Seedwyrm across the sky; the data
/// holds still from 19.5 s (before the scripted stall) and the loop closes once the wyrm is gone.
fn plan(demo: bool) -> (f64, f64, f64) {
    if demo { (15.0, 9.2, 9.8) } else { (4.0, 3.5, 8.5) }
}

/// A 1×-resolution layer: `None` = untouched.
struct Layer {
    w: i32,
    h: i32,
    px: Vec<Px>,
}
impl Layer {
    fn new(w: i32, h: i32) -> Self {
        Layer { w, h, px: vec![None; (w * h) as usize] }
    }
    fn set(&mut self, x: i32, y: i32, c: C) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = Some(c);
        }
    }
    fn text(&mut self, s: &str, x: i32, y: i32, c: C) {
        font::draw(s, x, y, |a, b| self.set(a, b, c));
    }
    /// The 3×5 font at 2× (each font pixel a 2×2 block), with a 1-px drop shadow.
    fn title(&mut self, s: &str, x: i32, y: i32, c: C, sh: C) {
        let mut dots = vec![];
        font::draw(s, 0, 0, |a, b| dots.push((a, b)));
        for &(a, b) in &dots {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                self.set(x + a * 2 + dx + 1, y + b * 2 + dy + 1, sh);
            }
        }
        for &(a, b) in &dots {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                self.set(x + a * 2 + dx, y + b * 2 + dy, c);
            }
        }
    }
}

/// Deterministic per-pixel noise (worn ink, deckle).
fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0xC2B2_AE3D);
    h ^ (h >> 13)
}

/// Is (x, y) on the card? A scalloped edge: one-pixel bites every 6 px, rounded corners.
fn on_card(x: i32, y: i32, w: i32, h: i32) -> bool {
    if x < 0 || y < 0 || x >= w || y >= h {
        return false;
    }
    let (ex, ey) = (x.min(w - 1 - x), y.min(h - 1 - y));
    if ex + ey < 2 {
        return false; // corners
    }
    let bite = |i: i32| matches!(i.rem_euclid(6), 0 | 5);
    !((ey == 0 && bite(x)) || (ex == 0 && bite(y)))
}

/// The "rootop" wordmark, lowercase, the t sprouting a leaf ('w' = green, 'l' = leaf),
/// letter by letter (rows 0-1 ascender, 2-5 x-height, 6 descender).
const WORD_R: [&str; 7] = ["....", "....", "w.ww", "ww..", "w...", "w...", "...."];
const WORD_O: [&str; 7] = ["....", "....", ".ww.", "w..w", "w..w", ".ww.", "...."];
const WORD_T: [&str; 7] = [".wll", ".wl.", "www.", ".w..", ".w..", "..ww", "...."];
const WORD_P: [&str; 7] = ["....", "....", "www.", "w..w", "w..w", "www.", "w..."];
const WORDMARK: [[&str; 7]; 6] = [WORD_R, WORD_O, WORD_O, WORD_T, WORD_O, WORD_P];

fn wordmark_width() -> i32 {
    WORDMARK.iter().map(|g| g[0].len() as i32 + 1).sum::<i32>() - 1
}

fn wordmark(l: &mut Layer, x: i32, y: i32) {
    let mut cx = x;
    for g in WORDMARK {
        for (r, row) in g.iter().enumerate() {
            for (c, ch) in row.chars().enumerate() {
                match ch {
                    'w' => l.set(cx + c as i32, y + r as i32, WORD),
                    'l' => l.set(cx + c as i32, y + r as i32, LEAF),
                    _ => {}
                }
            }
        }
        cx += g[0].len() as i32 + 1;
    }
}

/// The stamp: perforated paper, a red frame, and a sprout on a hill under a small sun.
fn stamp(l: &mut Layer, x0: i32, y0: i32) {
    let (w, h) = (26, 30);
    let perf = |i: i32| i % 3 == 1;
    for y in 0..h {
        for x in 0..w {
            let edge_x = x == 0 || x == w - 1;
            let edge_y = y == 0 || y == h - 1;
            if (edge_y && perf(x)) || (edge_x && perf(y)) || ((edge_x || edge_y) && (x == 0 || x == w - 1) && (y == 0 || y == h - 1)) {
                continue;
            }
            l.set(x0 + x, y0 + y, PAPER);
        }
    }
    // a lifted edge: shadow along the right and bottom
    for y in 1..=h {
        if !perf(y - 1) {
            l.set(x0 + w, y0 + y, PAPER_SH);
        }
    }
    for x in 1..=w {
        if !perf(x - 1) {
            l.set(x0 + x, y0 + h, PAPER_SH);
        }
    }
    // red frame, then the picture inside
    let (fx0, fy0, fx1, fy1) = (x0 + 3, y0 + 3, x0 + w - 4, y0 + h - 4);
    for x in fx0..=fx1 {
        l.set(x, fy0, STAMP_RED);
        l.set(x, fy1, STAMP_RED);
    }
    for y in fy0..=fy1 {
        l.set(fx0, y, STAMP_RED);
        l.set(fx1, y, STAMP_RED);
    }
    let (ix0, iy0, ix1, iy1) = (fx0 + 1, fy0 + 1, fx1 - 1, fy1 - 1);
    for y in iy0..=iy1 {
        let k = (y - iy0) as f32 / (iy1 - iy0) as f32;
        let band = if k < 0.4 { SKY_A } else { SKY_B };
        for x in ix0..=ix1 {
            l.set(x, y, band);
        }
    }
    // the sun, top left
    let (sx, sy) = (ix0 + 4, iy0 + 4);
    for dy in -2i32..=2 {
        for dx in -2i32..=2 {
            if dx * dx + dy * dy <= 5 {
                l.set(sx + dx, sy + dy, SUN);
            }
        }
    }
    // a soft hill across the bottom
    let cx = (ix0 + ix1) / 2;
    for x in ix0..=ix1 {
        let top = iy1 - 6 + ((x - cx) * (x - cx)) / 18;
        for y in top.max(iy0)..=iy1 {
            l.set(
                x,
                y,
                if y == top {
                    HILL
                } else if y > top + 2 {
                    HILL_D
                } else {
                    HILL
                },
            );
        }
    }
    // the sprout
    let base = iy1 - 6;
    for y in base - 7..base {
        l.set(cx, y, STEM);
    }
    for (dx, dy, c) in [
        (-1, -4, LEAF_A),
        (-2, -4, LEAF_A),
        (-3, -5, LEAF_A),
        (-2, -5, LEAF_B),
        (-4, -5, LEAF_A),
        (-3, -6, LEAF_B),
        (1, -6, LEAF_A),
        (2, -6, LEAF_A),
        (3, -7, LEAF_A),
        (2, -7, LEAF_B),
        (4, -7, LEAF_A),
        (3, -8, LEAF_B),
        (0, -8, LEAF_A),
        (0, -9, LEAF_B),
    ] {
        l.set(cx + dx, base + dy, c);
    }
}

/// The postmark: a worn double ring with the date and time, and wavy cancel lines across
/// the stamp to its right.
fn postmark(l: &mut Layer, cx: i32, cy: i32, lines: [&str; 3], waves_to: i32) {
    let worn = |x: i32, y: i32| hash(x, y).is_multiple_of(11);
    for y in cy - 17..=cy + 17 {
        for x in cx - 17..=cx + 17 {
            let d = (((x - cx) * (x - cx) + (y - cy) * (y - cy)) as f32).sqrt();
            if (15.2..16.4).contains(&d) && !worn(x, y) {
                l.set(x, y, INK);
            }
        }
    }
    let tops = [cy - 8, cy - 2, cy + 4];
    for (s, y) in lines.iter().zip(tops) {
        let x = cx - (font::width(s) + 1) / 2;
        font::draw(s, x, y, |a, b| l.set(a, b, INK)); // the date stays legible: no wear
    }
    for k in [-5, 1, 7] {
        for x in cx + 18..=waves_to {
            let y = cy + k + (((x - cx) as f32 * 0.5).sin() * 1.3).round() as i32;
            if !worn(x, y) {
                l.set(x, y, INK);
            }
        }
    }
}

/// Year, month (January is 0), day, hour and minute, by the clock here.
pub(crate) fn local_date(unix: f64) -> (i32, u32, u32, u32, u32) {
    let t = unix as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    (tm.tm_year + 1900, tm.tm_mon as u32, tm.tm_mday as u32, tm.tm_hour as u32, tm.tm_min as u32)
}

/// The caption: counts only (`names`: then the run labels, nothing else).
fn caption(cap: &crate::ui::postcard::Capture) -> String {
    let n = |k: usize, one: &str| format!("{k} {one}{}", if k == 1 { "" } else { "s" });
    let mut parts = vec![];
    if cap.runs > 0 {
        parts.push(n(cap.runs, "run"));
    }
    if cap.agents > 0 {
        parts.push(n(cap.agents, "agent"));
    }
    if let Some(e) = cap.batch_eta {
        parts.push(format!("batch done ~{}", crate::fmt::clock(e)));
    } else if cap.all_done {
        parts.push("all runs done".into());
    }
    if parts.is_empty() { "a quiet garden".into() } else { parts.join(" · ") }
}

/// The card around a `sw`×`sh` scene: `under` (drawn below the scene) and `over` (above it).
fn card(sw: i32, sh: i32, when: f64, caption: &str, names: Option<&str>) -> (Layer, Layer, i32, i32) {
    let mb = MB + if names.is_some() { 7 } else { 0 };
    let (cw, ch) = (sw + 2 * ML, sh + MT + mb);
    let (w, h) = (cw + SH, ch + SH);
    let mut under = Layer::new(w, h);
    let mut over = Layer::new(w, h);
    for y in 0..h {
        for x in 0..w {
            if on_card(x, y, cw, ch) {
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| !on_card(x + dx, y + dy, cw, ch));
                // paper: a few darker fibres, deterministic
                let fibre = hash(x, y).is_multiple_of(31) || (hash(x - 1, y).is_multiple_of(31) && hash(x, y).is_multiple_of(3));
                under.set(
                    x,
                    y,
                    if edge {
                        RIM
                    } else if fibre {
                        FIBRE
                    } else {
                        CREAM
                    },
                );
            } else if x >= SH && y >= SH && (x - SH).min(cw - 1 - (x - SH)) + (y - SH).min(ch - 1 - (y - SH)) >= 2 {
                under.set(x, y, SHADOW);
            }
        }
    }
    // a frame line around the picture
    let (px, py) = (ML, MT);
    for x in px - 1..=px + sw {
        under.set(x, py - 1, FRAME);
        under.set(x, py + sh, FRAME);
    }
    for y in py - 1..=py + sh {
        under.set(px - 1, y, FRAME);
        under.set(px + sw, y, FRAME);
    }
    // album photo corners, over the picture's corners
    for (ox, oy, sx, sy) in [(px - 2, py - 2, 1, 1), (px + sw + 1, py - 2, -1, 1), (px - 2, py + sh + 1, 1, -1), (px + sw + 1, py + sh + 1, -1, -1)] {
        for i in 0..6 {
            for j in 0..6 - i {
                let c = if i + j == 5 { CORNER_HI } else { CORNER };
                over.set(ox + sx * i, oy + sy * j, c);
            }
        }
    }
    // header: title on the left, stamp and postmark on the right
    under.title("GREETINGS", px, 7, TITLE, TITLE_SH);
    under.text("FROM THE GARDEN", px, 22, TEXT);
    let (stx, sty) = (cw - ML - 26, 3);
    stamp(&mut under, stx, sty);
    const MON: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
    let (yr, mo, d, hh, mm) = local_date(when);
    let (l1, l2, l3) = (format!("{d} {}", MON[mo as usize % 12]), format!("{yr}"), format!("{hh:02}:{mm:02}"));
    postmark(&mut under, stx - 13, sty + 15, [&l1, &l2, &l3], stx + 26 + 2);
    // caption and wordmark
    let cy = py + sh + 5;
    let wx = px + sw - wordmark_width();
    wordmark(&mut under, wx, cy - 2);
    let room = wx - px - 8;
    under.text(&fit(caption, room), px, cy, TEXT);
    if let Some(n) = names {
        under.text(&fit(n, sw), px, cy + 7, TEXT);
    }
    (under, over, px, py)
}

/// Upper-case `s` and fit it to `room` pixels: whole " · " parts are dropped from the end
/// first ("..." marks the cut), and only a single part too long on its own is cut mid-word.
fn fit(s: &str, room: i32) -> String {
    let up = s.to_uppercase();
    if font::width(&up) <= room {
        return up;
    }
    let parts: Vec<&str> = up.split(" · ").collect();
    for k in (1..parts.len()).rev() {
        let o = format!("{} ..", parts[..k].join(" · "));
        if font::width(&o) <= room {
            return o;
        }
    }
    let mut o = parts[0].to_string();
    while !o.is_empty() && font::width(&format!("{o}..")) > room {
        o.pop();
        o = o.trim_end().to_string();
    }
    format!("{o}..")
}

fn diff(a: &[C], b: &[C]) -> u64 {
    a.iter().zip(b).map(|(p, q)| (0..3).map(|k| (p[k] as i32 - q[k] as i32).unsigned_abs() as u64).sum::<u64>()).sum()
}

/// Choose the loop length (3.5–4.5 s) whose end best matches the start, and crossfade the
/// last `XFADE` frames into the first ones so the seam doesn't jump.
fn make_loop(c: &[Vec<C>], min: usize, max: usize) -> Vec<Vec<C>> {
    let max = max.min(c.len() - XFADE);
    let n = (min..=max).min_by_key(|&n| (diff(&c[n], &c[0]) + diff(&c[n + 1], &c[1]), n)).unwrap_or(max);
    if std::env::var("ROOTOP_POSTCARD_DEBUG").is_ok() {
        for k in min..=max {
            eprintln!("loop {k}: seam {}", diff(&c[k], &c[0]) + diff(&c[k + 1], &c[1]));
        }
    }
    let mut out: Vec<Vec<C>> = c[..n].to_vec();
    for (k, o) in out.iter_mut().enumerate().take(XFADE) {
        let wgt = (k + 1) as f32 / (XFADE + 1) as f32; // share of the opening frame
        for (i, p) in o.iter_mut().enumerate() {
            let q = c[n + k][i];
            if q != *p {
                for ch in 0..3 {
                    p[ch] = (q[ch] as f32 + (p[ch] as f32 - q[ch] as f32) * wgt).round() as u8;
                }
            }
        }
    }
    out
}

/// The frames of the postcard (2× upscaled), its size, and the delays.
pub fn render(cap: &crate::ui::postcard::Capture, names: bool, demo: bool) -> (u16, u16, Vec<Vec<Px>>, Vec<u16>) {
    let (_, lo, hi) = plan(demo);
    let frames = make_loop(&cap.frames, (lo * FPS) as usize, (hi * FPS) as usize);
    let labels = names.then(|| cap.labels.join(" · "));
    let (under, over, px, py) = card(cap.w as i32, cap.h as i32, cap.when, &caption(cap), labels.as_deref());
    let (w, h) = (under.w, under.h);
    let (ow, oh) = (w * 2, h * 2);
    let mut out = vec![];
    for f in &frames {
        let mut one: Vec<Px> = under.px.clone();
        for y in 0..cap.h {
            let row = (py as usize + y) * w as usize + px as usize;
            for x in 0..cap.w {
                one[row + x] = Some(f[y * cap.w + x]);
            }
        }
        for (i, p) in over.px.iter().enumerate() {
            if p.is_some() {
                one[i] = *p;
            }
        }
        let mut big = vec![None; (ow * oh) as usize];
        for y in 0..oh {
            for x in 0..ow {
                big[(y * ow + x) as usize] = one[((y / 2) * w + x / 2) as usize];
            }
        }
        out.push(big);
    }
    // 12 fps in centiseconds: 8, 8, 9 (exactly 0.25 s per three frames)
    let delays = (0..out.len()).map(|k| if k % 3 == 2 { 9 } else { 8 }).collect();
    (ow as u16, oh as u16, out, delays)
}

/// `rootop --postcard [out.gif] [--demo] [--size CxR] [--names]`
pub fn run(cfg: crate::config::Config, out: &str, cols: u16, rows: u16, names: bool, demo: bool) -> std::io::Result<()> {
    let (warm, _, hi) = plan(demo);
    let n = (hi * FPS) as usize + XFADE + 2;
    let cap = crate::ui::postcard::capture(cfg, demo, cols, rows, warm, n, FPS);
    let (w, h, frames, delays) = render(&cap, names, demo);
    let bytes = gif::encode(w, h, &frames, &delays, &FIXED);
    std::fs::write(out, &bytes)?;
    println!("rootop: wrote {out} ({w}×{h}, {} frames at 12 fps, {})", frames.len(), crate::fmt::bytes(bytes.len() as f64));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_edge_and_caption() {
        assert!(!on_card(0, 0, 100, 60));
        assert!(on_card(50, 30, 100, 60));
        assert_eq!(fit("6 runs · 2 agents", 1000), "6 RUNS · 2 AGENTS");
        assert!(font::width(&fit("a very long caption that will not fit", 40)) <= 40);
        assert_eq!(fit("6 runs · 2 agents · batch done ~18:25", 120), "6 RUNS · 2 AGENTS ..");
    }

    /// The demo postcard end to end: a valid looping GIF89a whose frames decode back to the
    /// rendered card exactly, the same bytes on every run, and no names in the caption.
    #[test]
    fn demo_postcard_round_trip() {
        let make = || {
            let (warm, _, hi) = plan(true);
            let cap = crate::ui::postcard::capture(crate::config::Config::default(), true, 72, 16, warm, (hi * FPS) as usize + XFADE + 2, FPS);
            assert_eq!((cap.w, cap.h), (144, 64));
            assert_eq!((cap.runs, cap.agents), (6, 2));
            assert!(cap.batch_eta.is_some());
            assert!(!caption(&cap).to_lowercase().contains("lr"), "no run labels by default");
            let (w, h, frames, delays) = render(&cap, false, true);
            let bytes = gif::encode(w, h, &frames, &delays, &FIXED);
            (w, h, frames, delays, bytes)
        };
        let (w, h, frames, delays, bytes) = make();
        assert_eq!(make().4, bytes, "deterministic");
        let (dw, dh, pal, dframes, ddelays, looping) = gif::tests::decode(&bytes);
        assert_eq!((dw, dh), (w as usize, h as usize));
        assert!(looping);
        assert_eq!(ddelays, delays);
        assert_eq!(dframes.len(), frames.len());
        assert!((110..=118).contains(&frames.len()), "a 9.2-9.8 s loop");
        // every decoded pixel is its frame's colour after quantising (exact for the card colours)
        for (f, d) in frames.iter().zip(&dframes) {
            for (p, &i) in f.iter().zip(d) {
                match p {
                    None => assert_eq!(i, gif::TRANSPARENT),
                    Some(c) if FIXED.contains(c) => assert_eq!(pal[i as usize], *c),
                    Some(_) => assert_ne!(i, gif::TRANSPARENT),
                }
            }
        }
    }

    #[test]
    fn loop_seam_crossfades_into_the_start() {
        // a pixel that drifts steadily: the seam frames blend the end back to the start
        let frames: Vec<Vec<C>> = (0..70).map(|k| vec![[k as u8 * 3, 0, 0]; 4]).collect();
        let l = make_loop(&frames, 42, 54);
        assert!((42..=54).contains(&l.len()));
        let n = l.len();
        // first frame is mostly the frame after the last one (continuity across the wrap)
        let a = l[0][0][0] as i32;
        assert!((a - (n as i32 * 3)).abs() <= (n as i32 * 3) / 7 + 4, "{a}");
        assert_eq!(l[XFADE], frames[XFADE]);
    }
}
