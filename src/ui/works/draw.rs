//! Drawing the board: the top line, the ticket rail, the cabinet and the focus card.
//!
//! Words are text cells in every terminal. Under them, in graphics terminals, a picture of the
//! same area (2×4 px a cell, or 4×8 in HD) holds everything that isn't a word: the brass rail and
//! its clips, the tickets' age stripes, the root-wood drawer fronts, each drawer's vial (its
//! context) and lamp (its state), the cobweb on a stalled one. Without graphics the same things
//! are cells: backgrounds, a `●` lamp, a vial in eighth blocks.
//!
//! Light and colour carry the status. Saturated warm colour belongs to waiting only: the rail's
//! age stripes and numbers, a waiting drawer's tint and its lamp, which blinks while the agent
//! asks you something (2 Hz) and breathes while it has finished its turn. Everything else is cool
//! or neutral; the quiet problems are grey and still.

use super::board::{self, Agent, Board, Doing, Prob, Wait};
use super::layout::{Geo, Mode, Place};
use crate::ui::canvas::Canvas;
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::views::Pen;
use ratatui::layout::Rect;

// ------------------------------------------------------------------ palette

pub const PAGE: Rgb = hex(0x110e0a);
const CARCASS: Rgb = hex(0x1a120c);
const FACE: Rgb = hex(0x261b12);
const SPARE: Rgb = hex(0x1d150e);
const HEAD: Rgb = hex(0x2a2014);
const TICKET: Rgb = hex(0x18130d);
const CARD: Rgb = hex(0x0e120e);
pub const TOPBAND: Rgb = hex(0x15110c);
const INK: Rgb = hex(0x0b0907);
const BRASS: [Rgb; 4] = [hex(0x4a4030), hex(0x7a6c48), hex(0xa89a6a), hex(0xd8d0a8)];
const WOOD: [Rgb; 3] = [hex(0x3a2616), hex(0x7a5232), hex(0x9a6c44)];
const GLASS_IN: Rgb = hex(0x0f1412);
const GLASS_MID: Rgb = hex(0x6f93b5);
const GLASS_DARK: Rgb = hex(0x3d5670);
const GLASS_LIT: Rgb = hex(0xb8d4ec);
/// the context's sap: cool green, yellow past 75%, a red top past 90%
pub const SAP: [Rgb; 3] = [hex(0x2f6a4a), hex(0x4f9a6a), hex(0x9ad8a8)];
pub const CTX_HI: Rgb = hex(0xd0c47a);
pub const CTX_FULL: Rgb = hex(0xe07a68);
pub const PROB_T: Rgb = hex(0x9a948a);
pub const CRASH_T: Rgb = hex(0xb08a88);
pub const LIMIT_T: Rgb = hex(0x8aa0c0);
pub const COMP_T: Rgb = hex(0xb0a0d8);
pub const TXT: Rgb = hex(0xefede2);
/// the page behind the scene where it is narrower than the window
pub const PAGE_BG: Rgb = hex(0x151a12);

/// "2.2M", "519k"
pub fn short_tokens(n: u64) -> String {
    match n {
        n if n >= 1_000_000_000 => format!("{:.1}B", n as f64 / 1e9),
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 1_000 => format!("{:.0}k", n as f64 / 1e3),
        n => n.to_string(),
    }
}
pub const CHALK: Rgb = hex(0xe4e8dc);
pub const SEC: Rgb = hex(0xB4B2A9);
pub const DIM: Rgb = hex(0x888780);
pub const FAINT: Rgb = hex(0x5F5E5A);
pub const WORK_T: Rgb = hex(0x7aa070);
pub const IDLE_T: Rgb = hex(0x7a90b0);
pub const CLEAR_T: Rgb = hex(0x7ab070);
pub const LINE: Rgb = hex(0xe8e4d0);
/// the waiting amber (the only saturated warm colour on the board)
pub const AMBER: Rgb = hex(0xF5A83A);

/// A wait's colour: amber, to orange at 5 minutes, to red at 10.
pub fn age_c(secs: f64) -> Rgb {
    let u = (secs / 600.0).clamp(0.0, 1.0) as f32;
    if u < 0.5 { mix(AMBER, hex(0xF47A2E), u * 2.0) } else { mix(hex(0xF47A2E), hex(0xF2503A), (u - 0.5) * 2.0) }
}

/// A lamp's steady colour for what the agent does.
pub fn lamp_c(a: &Agent, now: f64) -> Rgb {
    match a.doing {
        Doing::Wait(_) => age_c(a.wait_age(now)),
        Doing::Work(_) if matches!(a.prob, Prob::Stalled(_)) => hex(0x6a7060),
        Doing::Work(_) => hex(0x5aa85a),
        Doing::Idle => hex(0x4a6a9a),
        Doing::Nap => hex(0x2e2e2c),
    }
}

/// How bright a lamp is at `t`: asking blinks (2 Hz), a finished turn breathes, others are steady.
pub fn lamp_on(a: &Agent, t: f64, calm: bool) -> f32 {
    if calm {
        return 1.0;
    }
    match a.doing {
        Doing::Wait(Wait::Ask) => {
            if (t * 2.0).fract() < 0.55 {
                1.0
            } else {
                0.3
            }
        }
        Doing::Wait(Wait::Done) => 0.75 + 0.25 * (t * 1.4).sin() as f32,
        _ => 1.0,
    }
}

/// A task name for a narrow place: without "the", "a" and "an", which a few letters can't spare.
pub fn terse(s: &str) -> String {
    let w: Vec<&str> = s.split(' ').filter(|w| !matches!(w.to_ascii_lowercase().as_str(), "the" | "a" | "an")).collect();
    if w.is_empty() { s.to_string() } else { w.join(" ") }
}

/// What a session is on, in two or three words, for the name over its worker's head: the start of
/// its title without the articles, up to where the title turns to the where and the how ("on",
/// "in", "for", a comma). No model is asked: it only cuts.
pub fn gist(s: &str) -> String {
    const TURN: [&str; 22] = [
        "on", "to", "in", "for", "with", "from", "of", "at", "by", "and", "via", "into", "after", "so", "that", "when", "using", "as", "or", "vs", "before",
        "without",
    ];
    let mut out: Vec<&str> = vec![];
    for w in s.split_whitespace() {
        let bare = w.trim_end_matches(['.', ',', ':', ';', '!', '?']);
        let low = bare.to_lowercase();
        if matches!(low.as_str(), "the" | "a" | "an" | "my" | "our" | "this" | "some") || !w.chars().any(|c| c.is_alphanumeric()) {
            continue;
        }
        if TURN.contains(&low.as_str()) && (out.len() >= 2 || out.is_empty()) {
            if out.is_empty() {
                continue;
            }
            break;
        }
        out.push(bare);
        if out.len() == 3 || (out.len() == 2 && bare.len() < w.len()) {
            break;
        }
    }
    while out.len() > 1 && out.last().is_some_and(|w| TURN.contains(&w.to_lowercase().as_str())) {
        out.pop();
    }
    if out.is_empty() { s.trim().to_string() } else { out.join(" ") }
}

/// `s` cut or padded to exactly `n` characters (an ellipsis marks a cut).
pub fn pad(s: &str, n: usize) -> String {
    let c = s.chars().count();
    if n == 0 {
        String::new()
    } else if c > n {
        let mut t: String = s.chars().take(n - 1).collect();
        t.push('…');
        t
    } else {
        format!("{s}{}", " ".repeat(n - c))
    }
}

// ------------------------------------------------------------------ the picture

/// The board's picture: scene px drawn in standard px (2×4 a cell) and doubled in HD.
pub struct Px<'a> {
    pub cv: &'a mut Canvas,
    /// 1 standard, 2 HD
    pub k: i32,
}

impl Px<'_> {
    /// Fill standard px x0..x1, y0..y1.
    pub fn r(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb) {
        let k = self.k;
        for y in (y0 * k).max(0)..(y1 * k).min(self.cv.h) {
            for x in (x0 * k).max(0)..(x1 * k).min(self.cv.w) {
                self.cv.px[(y * self.cv.w + x) as usize] = c;
            }
        }
    }
    /// Fill whole cells.
    pub fn cells(&mut self, x0: u16, y0: u16, x1: u16, y1: u16, c: Rgb) {
        self.r(x0 as i32 * 2, y0 as i32 * 4, x1 as i32 * 2, y1 as i32 * 4, c);
    }
    /// One device px (HD detail; in standard it is a whole standard px).
    pub fn dot(&mut self, x: i32, y: i32, c: Rgb) {
        self.cv.set(x, y, c);
    }
    /// A soft round glow centred at standard px (cx, cy).
    pub fn glow(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        let k = self.k as f32;
        let (cx, cy, r) = (cx * k, cy * k, r * k);
        for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
            for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
                let d = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) / r).min(1.0);
                if d < 1.0 {
                    self.cv.blend(x, y, c, a * (1.0 - d) * (1.0 - d));
                }
            }
        }
    }
}

/// Everything one frame of the board needs.
pub struct Frame<'a> {
    pub b: &'a Board,
    pub g: &'a Geo,
    pub pl: &'a Place,
    pub now: f64,
    pub t: f64,
    pub calm: bool,
    pub sel: Option<usize>,
    /// each agent's lamp colour this frame (the fade between states done)
    pub lamps: &'a [Rgb],
    pub show_cost: bool,
    /// draw the top line (off when the rooms share the window: the view draws it across)
    pub top: bool,
    /// draw the picked agent's card on the board (off in the scene: the view puts it in the rooms)
    pub card: bool,
}

/// The board in `p`'s area; `px`: its picture (graphics terminals). Returns the hit boxes
/// (absolute cells → agent index).
pub fn board(p: &mut Pen, mut px: Option<&mut Px>, f: &Frame) -> Vec<(Rect, usize)> {
    let mut hits = vec![];
    let (w, h) = (f.g.w, f.g.h);
    if let Some(px) = px.as_deref_mut() {
        px.cells(0, 0, w, h, PAGE);
        px.cells(0, 0, w, 1, TOPBAND);
    }
    for y in 0..h {
        p.put_bg(0, y, &" ".repeat(w as usize), TXT, PAGE, false);
    }
    if f.top {
        top_line(p, &f.b.top, f.show_cost, 0, w);
    }
    rail(p, px.as_deref_mut(), f, &mut hits);
    cabinet(p, px.as_deref_mut(), f, &mut hits);
    if let Some(i) = f.sel
        && f.card
    {
        card(p, px, f, i);
    }
    hits
}

/// The top line: who needs you, the oldest wait, how many ask, the quiet problems; spend on the right.
pub fn top_line(p: &mut Pen, tp: &board::Top, show_cost: bool, y: u16, w: u16) {
    let bg = TOPBAND;
    let mut left: Vec<(String, Rgb, bool)> = vec![(format!("{} agents", tp.agents), SEC, false)];
    if tp.need > 0 {
        left.push((format!("● {} need you", tp.need), AMBER, true));
        left.push((format!("oldest {}", board::age(tp.oldest)), age_c(tp.oldest), false));
        if tp.asking > 0 {
            left.push((format!("{} asking", tp.asking), SEC, false));
        }
    } else {
        left.push(("● no one waits".into(), CLEAR_T, false));
    }
    for (n, what, c) in [(tp.quiet, "quiet", PROB_T), (tp.crashed, "crashed", CRASH_T), (tp.limited, "limited", LIMIT_T)] {
        if n > 0 {
            left.push((format!("· {n} {what}"), c, false));
        }
    }
    let mut right: Vec<(String, Rgb)> = vec![];
    if show_cost && let Some(c) = tp.cost_today {
        right.push((format!("≈{} today", board::money(c)), SEC));
        if let Some(ph) = tp.per_hour {
            right.push((format!("≈{}/h", board::money(ph)), DIM));
        }
    }
    let lw = |l: &[(String, Rgb, bool)]| l.iter().map(|s| s.0.chars().count() as u16 + 2).sum::<u16>();
    let rw = |r: &[(String, Rgb)]| r.iter().map(|s| s.0.chars().count() as u16 + 3).sum::<u16>();
    // narrow: the per-hour rate goes, then the spend, then the quiet problems, then the count
    while lw(&left) + rw(&right) + 2 > w && !right.is_empty() {
        right.pop();
    }
    while lw(&left) + 2 > w && left.len() > 2 {
        if left.len() > 3 && left.last().is_some_and(|s| s.0.starts_with('·')) {
            left.pop();
        } else {
            left.remove(0);
        }
    }
    let mut x = 1;
    for (s, c, bold) in &left {
        x = p.put_bg(x, y, s, *c, bg, *bold) + 2;
    }
    let mut xr = w.saturating_sub(1);
    for (k, (s, c)) in right.iter().enumerate().rev() {
        let n = s.chars().count() as u16;
        xr = xr.saturating_sub(n);
        p.put_bg(xr, y, s, *c, bg, false);
        if k > 0 {
            xr = xr.saturating_sub(3);
            p.put_bg(xr, y, " · ", FAINT, bg, false);
        }
    }
}

fn rail(p: &mut Pen, mut px: Option<&mut Px>, f: &Frame, hits: &mut Vec<(Rect, usize)>) {
    let g = f.g;
    let (x0, x1) = (1u16, g.w.saturating_sub(1));
    if let Some(px) = px.as_deref_mut() {
        // the brass rail
        let y = g.bar_y as i32 * 4;
        px.r(x0 as i32 * 2, y + 1, x1 as i32 * 2, y + 2, BRASS[2]);
        px.r(x0 as i32 * 2, y + 2, x1 as i32 * 2, y + 3, BRASS[1]);
        px.r(x0 as i32 * 2, y + 3, x1 as i32 * 2, y + 4, BRASS[0]);
        if px.k == 2 {
            for x in (x0 as i32 * 4..x1 as i32 * 4).step_by(24) {
                px.dot(x, y * 2 + 2, BRASS[3]);
            }
        }
    } else {
        p.put_bg(x0, g.bar_y, &"─".repeat((x1 - x0) as usize), mix(PAGE, BRASS[2], 0.55), PAGE, false);
    }
    let tk = &f.b.tickets;
    let nrow = g.rail_rows as usize;
    if tk.is_empty() {
        p.put_bg(x0 + 2, g.rail_y, "● all clear · no one waits", CLEAR_T, PAGE, false);
        return;
    }
    let nrow = nrow / g.th as usize;
    let show = if tk.len() > nrow { nrow - 1 } else { tk.len() };
    for (j, &i) in tk.iter().take(show).enumerate() {
        let y = g.rail_y + j as u16 * g.th;
        let a = &f.b.agents[i];
        let age = a.wait_age(f.now);
        let ac = age_c(age);
        let ask = a.waiting() == Some(Wait::Ask);
        let line = board::ask_line(a);
        let fail = line.contains('✗');
        let picked = f.sel == Some(i);
        let bg = if picked { mix(TICKET, LINE, 0.12) } else { TICKET };
        if let Some(px) = px.as_deref_mut() {
            let (sx0, sx1, sy) = (x0 as i32 * 2, x1 as i32 * 2, y as i32 * 4);
            px.r(sx0, sy, sx1, sy + 4 * g.th as i32, bg);
            px.r(sx0, sy, sx1, sy + 1, mix(bg, hex(0xffe8c0), 0.06));
            px.r(sx0, sy, sx0 + 1, sy + 4 * g.th as i32, ac);
            // its clip, up to the rail (in the cell left of the number)
            let cx = sx0 + 1;
            px.r(cx, g.bar_y as i32 * 4 + 3, cx + 1, sy + 1, BRASS[1]);
            px.r(cx - 1, sy, cx + 2, sy + 1, BRASS[2]);
            if picked {
                frame_px(px, (sx0 - 1, sy - 1, sx1 + 1, sy + 4 * g.th as i32 + 1), LINE);
            }
        }
        p.put_bg(x0, y, &" ".repeat((x1 - x0) as usize), TXT, bg, false);
        let num = format!("{}", j + 1);
        p.put_bg(x0 + 1 + (num.len() < 2) as u16, y, &num, ac, bg, true);
        p.put_bg(
            x0 + 4,
            y,
            if ask {
                "?"
            } else if fail {
                "✗"
            } else {
                "✉"
            },
            ac,
            bg,
            true,
        );
        if g.th > 1 {
            let ages = board::age(age);
            let aw = ages.chars().count() as u16;
            p.put_bg(x0, y + 1, &" ".repeat((x1 - x0) as usize), TXT, bg, false);
            p.put_bg(
                x0 + 6,
                y,
                &pad(
                    &if a.name.chars().count() as u16 + aw + 9 <= x1 - x0 { a.name.clone() } else { terse(&a.name) },
                    (x1 - x0).saturating_sub(aw + 9) as usize,
                ),
                TXT,
                bg,
                true,
            );
            p.put_bg(x1 - 1 - aw, y, &ages, ac, bg, false);
            p.put_bg(x0 + 6, y + 1, &pad(&line, (x1 - x0).saturating_sub(7) as usize), if ask { CHALK } else { SEC }, bg, false);
            hits.push((Rect { x: p.area.x + x0, y: p.area.y + y, width: x1 - x0, height: 2 }, i));
            continue;
        }
        let mut x = x0 + 6;
        x = p.put_bg(x, y, &pad(&terse(&a.name), g.name_w as usize), TXT, bg, ask) + 1;
        if g.proj_w > 0 {
            x = p.put_bg(x, y, &pad(&a.project, g.proj_w as usize), DIM, bg, false) + 1;
        }
        let ages = board::age(age);
        let aw = (x1.saturating_sub(ages.chars().count() as u16 + 2)).saturating_sub(x);
        p.put_bg(x, y, &pad(&line, aw as usize), if ask { CHALK } else { SEC }, bg, false);
        p.put_bg(x1 - 1 - ages.chars().count() as u16, y, &ages, ac, bg, false);
        hits.push((Rect { x: p.area.x + x0, y: p.area.y + y, width: x1 - x0, height: 1 }, i));
    }
    if tk.len() > nrow {
        let y = g.rail_y + nrow as u16 - 1;
        let rest = tk.len() - show;
        let old = tk[show..].iter().map(|&i| f.b.agents[i].wait_age(f.now)).fold(0.0, f64::max);
        if let Some(px) = px {
            px.r(x0 as i32 * 2, y as i32 * 4, x1 as i32 * 2, y as i32 * 4 + 4, TICKET);
        }
        p.put_bg(x0, y, &" ".repeat((x1 - x0) as usize), TXT, TICKET, false);
        p.put_bg(x0 + 4, y, &format!("+{rest} more · oldest {}", board::age(old)), age_c(old), TICKET, false);
    }
}

fn frame_px(px: &mut Px, (x0, y0, x1, y1): (i32, i32, i32, i32), c: Rgb) {
    px.r(x0, y0, x1, y0 + 1, c);
    px.r(x0, y1 - 1, x1, y1, c);
    px.r(x0, y0, x0 + 1, y1, c);
    px.r(x1 - 1, y0, x1, y1, c);
}

fn cabinet(p: &mut Pen, mut px: Option<&mut Px>, f: &Frame, hits: &mut Vec<(Rect, usize)>) {
    let g = f.g;
    if g.cab_y >= g.cab_bot {
        return;
    }
    let dw = g.cw - 1;
    if let Some(px) = px.as_deref_mut() {
        // the carcass: root-wood behind every column, full height, so empty places read as empty drawers
        for &c in &g.cols {
            px.r(c as i32 * 2 - 1, g.cab_y as i32 * 4 - 1, (c + dw) as i32 * 2 + 1, g.cab_bot as i32 * 4, CARCASS);
        }
        if g.fit {
            // the board's foot: it ends here, on the rooms
            px.r(2, g.h as i32 * 4 - 1, g.w as i32 * 2 - 2, g.h as i32 * 4, WOOD[0]);
        }
        let ly = g.cab_y as i32 * 4 - 3;
        px.r(2, ly, g.w as i32 * 2 - 2, ly + 1, WOOD[1]);
        px.r(2, ly + 1, g.w as i32 * 2 - 2, ly + 2, WOOD[0]);
    }
    for &(x, y) in &f.pl.spare {
        if let Some(px) = px.as_deref_mut() {
            spare_px(px, x, y, dw, g.dh);
        }
        for r in 0..g.dh {
            p.put_bg(x, y + r, &" ".repeat(dw as usize), FAINT, SPARE, false);
        }
    }
    if let Some(d) = f.pl.doors {
        doors(p, px.as_deref_mut(), f, d);
    }
    for &(x, y, gi) in &f.pl.heads {
        let grp = &f.b.groups[gi];
        if let Some(px) = px.as_deref_mut() {
            let (sx, sy) = (x as i32 * 2, y as i32 * 4);
            px.r(sx, sy, sx + dw as i32 * 2, sy + 4, HEAD);
            px.r(sx, sy + 3, sx + dw as i32 * 2, sy + 4, BRASS[1]);
        }
        p.put_bg(x, y, &" ".repeat(dw as usize), TXT, HEAD, false);
        // the name gives way (shortened with "…") so the count and the waiting dot always show
        let n = format!(" {}", grp.n);
        let wt = if grp.waiting > 0 { format!(" ●{}", grp.waiting) } else { String::new() };
        let room = (dw.saturating_sub(1) as usize).saturating_sub(n.chars().count() + wt.chars().count()).max(3);
        let mut xx = p.put_bg(x + 1, y, &pad(&grp.name, grp.name.chars().count().min(room)), SEC, HEAD, true);
        xx = p.put_bg(xx, y, &n, SEC, HEAD, true);
        if !wt.is_empty() {
            xx = p.put_bg(xx, y, &wt, AMBER, HEAD, true);
        }
        if f.show_cost
            && let Some(c) = grp.cost
        {
            let m = board::money(c);
            let n = m.chars().count() as u16;
            if xx + 2 + n < x + dw {
                p.put_bg(x + dw - 1 - n, y, &m, DIM, HEAD, false);
            }
        }
    }
    for (i, a) in f.b.agents.iter().enumerate() {
        let Some((x, y)) = f.pl.drawers[i] else { continue };
        drawer(p, px.as_deref_mut(), f, i, a, (x, y));
        hits.push((Rect { x: p.area.x + x, y: p.area.y + y, width: dw, height: g.dh }, i));
    }
    if let Some((x, y, n)) = f.pl.more {
        if let Some(px) = px {
            spare_px(px, x, y, dw, g.dh);
        }
        for r in 0..g.dh {
            p.put_bg(x, y + r, &" ".repeat(dw as usize), FAINT, SPARE, false);
        }
        p.put_bg(x + 4, y, &format!("+{n} more"), DIM, SPARE, false);
    }
}

fn spare_px(px: &mut Px, x: u16, y: u16, dw: u16, dh: u16) {
    let (sx, sy, sw, sh) = (x as i32 * 2, y as i32 * 4, dw as i32 * 2, dh as i32 * 4);
    px.r(sx, sy, sx + sw, sy + sh, SPARE);
    px.r(sx, sy, sx + sw, sy + 1, mix(SPARE, hex(0xffe8c0), 0.05));
    px.r(sx, sy + sh - 1, sx + sw, sy + sh, mix(SPARE, INK, 0.4));
    let (kx, ky) = (sx + sw / 2, sy + sh / 2);
    px.r(kx - 2, ky - 1, kx + 2, ky, hex(0x3a2c1c));
}

/// What no drawer needs: a pair of closed cupboard doors (over an empty board, with a word on
/// what goes there).
fn doors(p: &mut Pen, px: Option<&mut Px>, f: &Frame, (x, y, w, h): (u16, u16, u16, u16)) {
    let face = mix(SPARE, FACE, 0.5);
    for r in 0..h {
        p.put_bg(x, y + r, &" ".repeat(w as usize), FAINT, face, false);
    }
    if let Some(px) = px {
        let (x0, y0, x1, y1) = (x as i32 * 2, y as i32 * 4, (x + w) as i32 * 2, (y + h) as i32 * 4 - 1);
        let (lit, dark) = (mix(face, hex(0xffe8c0), 0.12), mix(face, INK, 0.5));
        px.r(x0, y0, x1, y1 + 1, CARCASS);
        let mid = (x0 + x1) / 2;
        for (a, b) in [(x0, mid), (mid + 1, x1)] {
            px.r(a, y0 + 1, b, y1, face);
            px.r(a, y0 + 1, b, y0 + 2, lit);
            px.r(a, y1 - 1, b, y1, dark);
            // a panel let into each door, planks in it
            let (pa, pb, pt, pu) = (a + 3, b - 3, y0 + 4, y1 - 3);
            if pu > pt + 2 {
                px.r(pa, pt, pb, pu, mix(face, INK, 0.22));
                px.r(pa, pt, pb, pt + 1, dark);
                px.r(pa, pt, pa + 1, pu, dark);
                px.r(pa, pu - 1, pb, pu, lit);
                for gx in (pa + 6..pb - 2).step_by(7) {
                    px.r(gx, pt + 1, gx + 1, pu - 1, mix(face, INK, 0.36));
                }
            }
        }
        // a brass ring on each, at the middle
        let ky = if f.b.agents.is_empty() { y1 - 6 } else { (y0 + y1) / 2 };
        for kx in [mid - 2, mid + 2] {
            px.r(kx, ky - 1, kx + 1, ky + 1, BRASS[2]);
            px.r(kx, ky + 1, kx + 1, ky + 2, BRASS[0]);
        }
    }
    if f.b.agents.is_empty() && h >= 2 {
        let y = y + h / 2 - 1;
        for (k, (s, c)) in [("no agents running", SEC), ("start one and it gets a drawer here", DIM)].iter().enumerate() {
            let n = s.chars().count() as u16;
            if n + 2 <= w {
                p.put_bg(x + (w - n) / 2 - 1, y + k as u16, &format!(" {s} "), *c, CARCASS, false);
            }
        }
    }
}

/// A drawer as wide as the board: the whole name; its project, what it does and its context;
/// then, with the room, what it last said and its branch, model and spend.
fn wide_drawer(p: &mut Pen, px: Option<&mut Px>, f: &Frame, i: usize, a: &Agent, (x, y): (u16, u16)) {
    let g = f.g;
    let dw = g.cw - 1;
    let (wait, age, picked) = (a.waiting().is_some(), a.wait_age(f.now), f.sel == Some(i));
    let face = if wait { mix(FACE, age_c(age), 0.16) } else { FACE };
    let face = if picked { mix(face, LINE, 0.10) } else { face };
    let lamp = f.lamps.get(i).copied().unwrap_or_else(|| lamp_c(a, f.now));
    for r in 0..g.dh {
        p.put_bg(x, y + r, &" ".repeat(dw as usize), TXT, face, false);
    }
    match px {
        Some(px) => drawer_px(px, f, i, a, (x, y), face, lamp, lamp_on(a, f.t, f.calm)),
        None => vial_cells(p, a, (x, y), g.dh, face),
    }
    let (tx, end) = (x + 4, x + dw - 1);
    // a line: words on the left (cut to fit), one thing on the right
    let line = |p: &mut Pen, r: u16, left: &[(String, Rgb, bool)], right: (String, Rgb)| {
        let n = right.0.chars().count() as u16;
        let stop = if n > 0 { end.saturating_sub(n + 1) } else { end };
        let mut xx = tx;
        for (s, c, bold) in left {
            if xx >= stop {
                break;
            }
            xx = p.put_bg(xx, y + r, &pad(s, s.chars().count().min((stop - xx) as usize)), *c, face, *bold);
        }
        p.put_bg(end - n, y + r, &right.0, right.1, face, false);
    };
    let napping = a.doing == Doing::Nap;
    let nc = if matches!(a.prob, Prob::Crashed(_)) {
        FAINT
    } else if napping {
        DIM
    } else {
        TXT
    };
    let ((s2, c2), _) = status(a, f.now);
    let ctx = a.ctx.map_or((String::new(), DIM), |c| (format!("ctx {:.0}%", c * 100.0), ctx_c(c)));
    let fits = a.name.chars().count() + s2.chars().count() < (end - tx) as usize;
    line(p, 0, &[(if fits { a.name.clone() } else { terse(&a.name) }, nc, wait)], (s2, c2));
    line(p, 1, &[(a.project.clone(), SEC, false), (format!(" · {}", a.model), DIM, false)], ctx);
    if g.dh > 2 {
        let said = match a.last_msg.as_deref() {
            Some(m) => format!("\"{m}\""),
            None => format!("{} reports no messages", a.provider),
        };
        line(p, 2, &[(said, DIM, false)], (String::new(), DIM));
    }
    if g.dh > 3 {
        let run = crate::fmt::dur(f.now - a.first);
        let sp = match a.cost {
            Some(c) if f.show_cost => format!("≈{} · {run}", board::money(c)),
            _ => run,
        };
        line(p, 3, &[(a.branch.clone().unwrap_or_default(), FAINT, false)], (sp, DIM));
    }
}

/// A drawer's second word (two-row drawers) and its right-hand tag (one-line drawers).
pub fn status(a: &Agent, now: f64) -> ((String, Rgb), (String, Rgb)) {
    let ctx = a.ctx.map(|c| (format!("{:.0}%", c * 100.0), ctx_c(c)));
    if let Some(w) = a.waiting() {
        let age = a.wait_age(now);
        let s = format!("{} {}", if w == Wait::Ask { "asks" } else { "done" }, board::age(age));
        return ((s, age_c(age)), (board::age(age), age_c(age)));
    }
    let tag_ctx = ctx.clone().unwrap_or_default();
    match &a.prob {
        Prob::Stalled(s) => ((format!("quiet {}", board::age(*s)), PROB_T), (format!("{}…", board::age(*s)), PROB_T)),
        Prob::Crashed(s) => ((format!("✗ crashed {}", board::age(*s)), CRASH_T), ("✗".into(), CRASH_T)),
        Prob::Limited(r) => ((if r.is_empty() { "rate limited".into() } else { format!("limited till {r}") }, LIMIT_T), ("limit".into(), LIMIT_T)),
        Prob::Compacting => (("↻ compacting".into(), COMP_T), ("↻".into(), COMP_T)),
        Prob::None => match a.doing {
            Doing::Work(k) => ((board::verb(k).into(), WORK_T), tag_ctx),
            Doing::Nap => (("nap".into(), FAINT), tag_ctx),
            _ => (("idle".into(), IDLE_T), tag_ctx),
        },
    }
}

pub fn ctx_c(f: f32) -> Rgb {
    if f >= 0.9 {
        CTX_FULL
    } else if f >= 0.75 {
        CTX_HI
    } else {
        DIM
    }
}

fn drawer(p: &mut Pen, px: Option<&mut Px>, f: &Frame, i: usize, a: &Agent, (x, y): (u16, u16)) {
    let g = f.g;
    let dw = g.cw - 1;
    let wait = a.waiting().is_some();
    let age = a.wait_age(f.now);
    if g.wide {
        wide_drawer(p, px, f, i, a, (x, y));
        return;
    }
    let picked = f.sel == Some(i);
    let face = if wait { mix(FACE, age_c(age), 0.16) } else { FACE };
    let face = if picked { mix(face, LINE, 0.10) } else { face };
    let gone = matches!(a.prob, Prob::Crashed(_));
    let napping = a.doing == Doing::Nap;
    let lamp = f.lamps.get(i).copied().unwrap_or_else(|| lamp_c(a, f.now));
    let on = lamp_on(a, f.t, f.calm);
    match px {
        Some(px) => drawer_px(px, f, i, a, (x, y), face, lamp, on),
        None => {
            // cells: the face, a vial in eighth blocks, a ● lamp
            for r in 0..g.dh {
                p.put_bg(x, y + r, &" ".repeat(dw as usize), TXT, face, false);
            }
            vial_cells(p, a, (x, y), g.dh, face);
            let lc = mix(mix(lamp, face, 0.6), lamp, on);
            p.put_bg(x + 2, y, "●", lc, face, false);
            if picked {
                p.put_bg(x + 1, y, "▸", LINE, face, true);
            }
        }
    }
    let tx = x + 4;
    let tw = dw.saturating_sub(4) as usize;
    let name = terse(&a.name);
    let nc = if gone {
        FAINT
    } else if wait || picked {
        TXT
    } else if napping {
        DIM
    } else {
        SEC
    };
    let ((s2, c2), (tag, tc)) = status(a, f.now);
    if g.mode == Mode::Full {
        p.put_bg(tx, y, &pad(&name, tw), nc, face, wait);
        p.put_bg(tx, y + 1, &pad(&s2, tw), c2, face, false);
        if let Some(c) = a.ctx {
            let pc = format!("{:.0}%", c * 100.0);
            let n = pc.chars().count();
            // (the % sits at the drawer's right end: clear of the status by a cell)
            let show = c >= 0.75 && a.prob != Prob::Compacting && !gone && tx as usize + s2.chars().count() + 1 + n < (x + dw) as usize;
            if show {
                p.put_bg(x + dw - 1 - n as u16, y + 1, &pc, ctx_c(c), face, false);
            }
        }
    } else {
        let n = tag.chars().count();
        let nw = tw.saturating_sub(n + 2);
        p.put_bg(tx, y, &pad(&name, nw), if wait { c2 } else { nc }, face, wait);
        if n > 0 {
            p.put_bg(x + dw - 1 - n as u16, y, &tag, tc, face, false);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn drawer_px(px: &mut Px, f: &Frame, i: usize, a: &Agent, (x, y): (u16, u16), face: Rgb, lamp: Rgb, on: f32) {
    let g = f.g;
    let (sx, sy, sw, sh) = (x as i32 * 2, y as i32 * 4, (g.cw - 1) as i32 * 2, g.dh as i32 * 4);
    let k = px.k;
    // the front: root-wood, a lighter top lip, a dark foot
    px.r(sx, sy, sx + sw, sy + sh, face);
    px.r(sx, sy, sx + sw, sy + 1, mix(face, hex(0xffe8c0), 0.10));
    px.r(sx, sy + sh - 1, sx + sw, sy + sh, mix(face, INK, 0.35));
    if k == 2 {
        // HD: grain on the front, a brass pull
        for gx in (sx * 2 + 9..(sx + sw) * 2 - 2).step_by(13) {
            px.dot(gx, sy * 2 + 3 + (gx % 3), mix(face, INK, 0.18));
        }
    }
    // the vial (4 std px wide): a cork, glass, sap at the context level
    let (vx, vt, vb) = (sx + 1, sy + 1, sy + sh - 1);
    let fill = a.ctx.unwrap_or(0.0).clamp(0.0, 1.0);
    let dimmed = matches!(a.doing, Doing::Nap) || matches!(a.prob, Prob::Crashed(_));
    px.r(vx, vt, vx + 4, vb, GLASS_IN);
    // in device px for a smooth level in HD: the inside is the middle two std px
    let (dx0, dx1) = ((vx + 1) * k, (vx + 3) * k);
    let (dtop, dbot) = ((vt + 1) * k, vb * k);
    let lv = (fill * (dbot - dtop) as f32).round() as i32;
    let surface = dbot - lv;
    for dy in surface..dbot {
        let top = dy < surface + k;
        let c = if fill >= 0.9 && top {
            CTX_FULL
        } else if fill >= 0.75 {
            if top { mix(CTX_HI, hex(0xffffff), 0.3) } else { CTX_HI }
        } else if top {
            SAP[2]
        } else {
            SAP[1]
        };
        let c = if dimmed { mix(c, INK, 0.55) } else { c };
        for dx in dx0..dx1 {
            // the right half a shade darker: a round glass
            px.dot(dx, dy, if k == 2 && dx == dx1 - 1 { mix(c, INK, 0.25) } else { c });
        }
    }
    px.r(vx, vt + 1, vx + 1, vb, GLASS_MID);
    px.r(vx + 3, vt + 1, vx + 4, vb, GLASS_DARK);
    px.r(vx, vt, vx + 4, vt + 1, WOOD[1]);
    if k == 2 {
        // HD: the cork's lit top, a glint, the glass foot
        let lit = hex(0x9a8064);
        px.dot(vx * 2 + 2, vt * 2, lit);
        px.dot(vx * 2 + 3, vt * 2, lit);
        px.dot(vx * 2 + 2, (vt + 1) * 2 + 1, GLASS_LIT);
        px.dot(vx * 2 + 2, (vt + 1) * 2 + 2, mix(GLASS_LIT, GLASS_IN, 0.4));
        for dx in vx * 2..(vx + 4) * 2 {
            px.dot(dx, vb * 2 - 1, GLASS_DARK);
        }
    }
    // working: a bubble rises through the sap (still when calm or stalled)
    let working = matches!(a.doing, Doing::Work(_)) && !matches!(a.prob, Prob::Stalled(_));
    if working && !f.calm && lv > 2 * k {
        let u = ((f.t * 0.7 + i as f64 * 0.37).fract()) as f32;
        let by = (dbot - 1) as f32 - u * (lv - k) as f32;
        let bx = dx0 + ((i % 2) as i32) * (dx1 - dx0 - 1).max(0);
        px.cv.blend(bx, by as i32, SAP[2], 0.9);
    }
    if a.prob == Prob::Compacting && !f.calm {
        let ph = ((f.t * 1.5).fract() * 4.0) as usize;
        let (ddx, ddy) = [(0, 0), (1, 1), (0, 2), (-1, 1)][ph % 4];
        px.dot(dx0 + ddx.max(0) * (dx1 - dx0 - 1), dtop + (1 + ddy) * k, COMP_T);
    }
    if matches!(a.prob, Prob::Crashed(_)) {
        for j in 0..3 {
            px.dot(dx0 + (j % 2) * (dx1 - dx0 - 1), dtop + k + j * k, hex(0xd8d0c8));
        }
    }
    // the lamp beside the cork: the state; a glow while it waits
    let (lx, ly) = (sx + 5, sy + 1);
    let lc = mix(mix(lamp, INK, 0.6), lamp, on);
    if k == 2 {
        // a round 4×4 lamp: soft corners, a lit top left, a darker rim at the bottom right
        for ddy in 0..4 {
            for ddx in 0..4 {
                let corner = (ddx == 0 || ddx == 3) && (ddy == 0 || ddy == 3);
                let c = if corner {
                    mix(face, lc, 0.45)
                } else if ddx + ddy >= 4 {
                    mix(lc, INK, 0.2)
                } else {
                    lc
                };
                px.dot(lx * 2 + ddx, ly * 2 + ddy, c);
            }
        }
        px.dot(lx * 2 + 1, ly * 2 + 1, mix(lc, hex(0xffffff), 0.5 * on));
    } else {
        px.r(lx, ly, lx + 2, ly + 2, lc);
    }
    if a.waiting().is_some() {
        px.glow(lx as f32 + 1.0, ly as f32 + 1.0, 5.0, lamp, 0.32 * on);
    }
    // stalled: a cobweb in the top right corner
    if matches!(a.prob, Prob::Stalled(_)) {
        let (cx, cy) = (sx + sw - 1, sy);
        for j in 0..3 {
            px.r(cx - j, cy + j, cx - j + 1, cy + j + 1, hex(0x8a8a84));
        }
        px.r(cx - 2, cy + 1, cx - 1, cy + 2, hex(0x5a5a56));
        px.r(cx - 1, cy + 2, cx, cy + 3, hex(0x5a5a56));
    }
    if f.sel == Some(i) {
        frame_px(px, (sx - 1, sy - 1, sx + sw + 1, sy + sh + 1), LINE);
    }
}

fn vial_cells(p: &mut Pen, a: &Agent, (x, y): (u16, u16), dh: u16, face: Rgb) {
    const EIGHTHS: [&str; 9] = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    let fill = a.ctx.unwrap_or(0.0).clamp(0.0, 1.0);
    let total = (fill * dh as f32 * 8.0).round() as u16;
    let c = if fill >= 0.9 {
        CTX_FULL
    } else if fill >= 0.75 {
        CTX_HI
    } else {
        SAP[1]
    };
    let c = if a.doing == Doing::Nap { mix(c, face, 0.5) } else { c };
    for r in 0..dh {
        let from_bottom = dh - 1 - r;
        let n = total.saturating_sub(from_bottom * 8).min(8) as usize;
        p.put_bg(x, y + r, EIGHTHS[n], c, GLASS_IN, false);
    }
}

/// Where the focus card goes: beside the drawer (right, else left), else under or over it.
pub fn card_rect(g: &Geo, at: Option<(u16, u16)>) -> Rect {
    let cw = 60.min(g.w.saturating_sub(2));
    let ch = 8.min(g.h);
    let Some((dx, dy)) = at else {
        return Rect { x: (g.w - cw) / 2, y: g.cab_y.min(g.h - ch), width: cw, height: ch };
    };
    let y = dy.clamp(g.cab_y.min(g.h - ch), g.h - ch);
    if dx + g.cw + cw <= g.w {
        Rect { x: dx + g.cw, y, width: cw, height: ch }
    } else if dx > cw + 1 {
        Rect { x: dx - cw - 1, y, width: cw, height: ch }
    } else {
        let x = dx.min(g.w - cw);
        let below = dy + g.dh + 1;
        let y = if below + ch <= g.h { below } else { dy.saturating_sub(ch + 1) };
        Rect { x, y, width: cw, height: ch }
    }
}

/// The focus card: name, project, provider and model; branch and context; the ask or what it
/// does; its last message; spend and running time; the keys.
fn card(p: &mut Pen, px: Option<&mut Px>, f: &Frame, i: usize) {
    let r = card_rect(f.g, f.pl.drawers.get(i).copied().flatten());
    card_in(p, px, f, i, r);
}

/// The focus card in `r` (cells of `p`'s area; `px` the picture under them).
pub fn card_in(p: &mut Pen, px: Option<&mut Px>, f: &Frame, i: usize, r: Rect) {
    let a = &f.b.agents[i];
    if r.width < 20 || r.height < 6 {
        return;
    }
    let bg = CARD;
    let cells = px.is_none();
    if let Some(px) = px {
        let (x0, y0, x1, y1) = (r.x as i32 * 2, r.y as i32 * 4, (r.x + r.width) as i32 * 2, (r.y + r.height) as i32 * 4);
        px.r(x0, y0, x1, y1, bg);
        frame_px(px, (x0, y0, x1, y1), mix(LINE, INK, 0.3));
        frame_px(px, (x0 + 1, y0 + 1, x1 - 1, y1 - 1), mix(bg, LINE, 0.08));
    }
    for yy in r.y..r.y + r.height {
        p.put_bg(r.x, yy, &" ".repeat(r.width as usize), TXT, bg, false);
    }
    if cells {
        // cells: a box
        let edge = mix(LINE, bg, 0.35);
        p.put_bg(r.x, r.y, &format!("┌{}┐", "─".repeat(r.width as usize - 2)), edge, bg, false);
        for yy in r.y + 1..r.y + r.height - 1 {
            p.put_bg(r.x, yy, "│", edge, bg, false);
            p.put_bg(r.x + r.width - 1, yy, "│", edge, bg, false);
        }
        p.put_bg(r.x, r.y + r.height - 1, &format!("└{}┘", "─".repeat(r.width as usize - 2)), edge, bg, false);
    }
    let (x0, w) = (r.x + 2, r.width.saturating_sub(4) as usize);
    let lab = 7u16;
    let need = |s: &str| (s.to_string(), FAINT);
    let mut y = r.y + 1;
    // name · project · provider model
    let mut x = p.put_bg(x0, y, &pad(&a.name, a.name.chars().count().min(w)), TXT, bg, true) + 2;
    if (x - x0) as usize + a.project.chars().count() < w {
        x = p.put_bg(x, y, &a.project, SEC, bg, false) + 2;
    }
    let pm = format!("{} {}", a.provider, a.model);
    if ((x - x0) as usize) < w {
        p.put_bg(x, y, &pad(&pm, (w - (x - x0) as usize).min(pm.chars().count())), DIM, bg, false);
    }
    y += 1;
    // branch · ctx
    p.put_bg(x0, y, "branch", FAINT, bg, false);
    let (br, bc) = a.branch.clone().map(|b| (b, SEC)).unwrap_or_else(|| need("needs data"));
    let x = p.put_bg(x0 + lab, y, &pad(&br, br.chars().count().min(w.saturating_sub(18))), bc, bg, false) + 3;
    if let Some(c) = a.ctx {
        let x = p.put_bg(x, y, "ctx", FAINT, bg, false) + 1;
        p.put_bg(x, y, &format!("{:.0}%", c * 100.0), if c >= 0.75 { ctx_c(c) } else { SEC }, bg, false);
    }
    y += 1;
    // the ask, or what it is doing
    let wait = a.waiting();
    let (label, line, lc) = match wait {
        Some(Wait::Ask) => {
            let line = match &a.ask {
                Some(s) => s.clone(),
                None => format!("{} · the ask needs data", board::ask_line(a).trim_start_matches("asks you").trim_start_matches(" · ").trim()),
            };
            ("asks", line.trim_start_matches(" · ").to_string(), age_c(a.wait_age(f.now)))
        }
        Some(Wait::Done) => ("done", format!("your turn · {}", board::age(a.wait_age(f.now))), age_c(a.wait_age(f.now))),
        None => {
            let ((s, c), _) = status(a, f.now);
            ("now", s, c)
        }
    };
    p.put_bg(x0, y, label, FAINT, bg, false);
    p.put_bg(x0 + lab, y, &pad(&line, line.chars().count().min(w - lab as usize)), lc, bg, false);
    y += 1;
    p.put_bg(x0, y, "last", FAINT, bg, false);
    let (lm, lmc) = a.last_msg.clone().map(|m| (format!("\"{m}\""), DIM)).unwrap_or_else(|| need("needs data"));
    p.put_bg(x0 + lab, y, &pad(&lm, lm.chars().count().min(w - lab as usize)), lmc, bg, false);
    y += 1;
    p.put_bg(x0, y, "spend", FAINT, bg, false);
    let run = crate::fmt::dur(f.now - a.first);
    let sp = match a.cost {
        Some(c) if f.show_cost => format!("≈{} · {run} running", board::money(c)),
        _ => format!("{run} running"),
    };
    p.put_bg(x0 + lab, y, &pad(&sp, sp.chars().count().min(w - lab as usize)), SEC, bg, false);
    y += 1;
    if y < r.y + r.height - 1 {
        let x = p.put_bg(x0, y, "⏎", SEC, bg, false) + 1;
        let x = p.put_bg(x, y, "details", FAINT, bg, false) + 3;
        let x = p.put_bg(x, y, "esc", SEC, bg, false) + 1;
        p.put_bg(x, y, "close", FAINT, bg, false);
    }
}
