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

/// Colour `c` on `bg` as strongly as `near` says (1 whole): what steps back loses its own colour
/// first, so a faint amber isn't a muddy green.
pub fn back(bg: Rgb, c: Rgb, near: f32) -> Rgb {
    if near >= 1.0 { c } else { mix(bg, mix(c, DIM, 0.7 * (1.0 - near)), near) }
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
/// "in", "for", a comma). A fourth word stays if the phrase ends with it ("Fix flaky seed test"),
/// and it never ends on a word that leads on to the next ("Migrate to new"). No model is asked: it
/// only cuts.
pub fn gist(s: &str) -> String {
    const TURN: [&str; 22] = [
        "on", "to", "in", "for", "with", "from", "of", "at", "by", "and", "via", "into", "after", "so", "that", "when", "using", "as", "or", "vs", "before",
        "without",
    ];
    // (these don't count as one of the three)
    const LEADS: [&str; 6] = ["to", "up", "out", "off", "down", "new"];
    let leads = |w: &str| LEADS.contains(&w.to_lowercase().as_str());
    let tells = |v: &[&str]| v.iter().filter(|w| !leads(w)).count();
    let mut out: Vec<&str> = vec![];
    for w in s.split_whitespace() {
        let bare = w.trim_end_matches(['.', ',', ':', ';', '!', '?']);
        let low = bare.to_lowercase();
        if matches!(low.as_str(), "the" | "a" | "an" | "my" | "our" | "this" | "some") || !w.chars().any(|c| c.is_alphanumeric()) {
            continue;
        }
        if TURN.contains(&low.as_str()) && (tells(&out) >= 2 || out.is_empty()) {
            if out.is_empty() {
                continue;
            }
            break;
        }
        out.push(bare);
        if tells(&out) >= 2 && bare.len() < w.len() {
            break;
        }
    }
    if tells(&out) > 4 {
        while tells(&out) > 3 {
            out.pop();
        }
    }
    while out.len() > 1 && out.last().is_some_and(|w| leads(w) || TURN.contains(&w.to_lowercase().as_str())) {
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
    /// the project in focus
    pub focus: Option<&'a str>,
    pub copied: bool,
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
    rail(p, px.as_deref_mut(), f, &mut hits);
    cabinet(p, px.as_deref_mut(), f, &mut hits);
    if let Some(i) = f.sel {
        card(p, px, f, i);
    }
    hits
}

/// The top line in four groups: who needs you; how the rest are; today, at the right; and between
/// them, where they all fit, the projects by colour (a click on one brings it into focus, as `f`
/// does). Returns the projects' places (absolute cells).
pub fn top_line(p: &mut Pen, b: &Board, show_cost: bool, focus: Option<&str>, y: u16, w: u16) -> Vec<(Rect, String)> {
    let (bg, tp) = (TOPBAND, &b.top);
    let mut need: Vec<(String, Rgb, bool)> = vec![];
    if tp.need > 0 {
        need.push((format!("● {}", crate::attention::need_you(tp.need)), AMBER, true));
        need.push((format!("oldest {}", board::age(tp.oldest)), age_c(tp.oldest), false));
        if tp.asking > 0 {
            need.push((format!("{} ask{}", tp.asking, if tp.asking == 1 { "s" } else { "" }), SEC, false));
        }
    } else {
        need.push(("● no one waits".into(), CLEAR_T, false));
    }
    let mut rest: Vec<(String, Rgb, bool)> = vec![];
    for (n, what, c) in [
        (tp.working, "working", WORK_T),
        (tp.quiet, "quiet", PROB_T),
        (tp.crashed, "crashed", CRASH_T),
        (tp.limited, "limited", LIMIT_T),
        (tp.idle, "idle", IDLE_T),
    ] {
        if n > 0 {
            rest.push((format!("{n} {what}"), c, false));
        }
    }
    let mut right: Vec<(String, Rgb, bool)> = vec![];
    if tp.done > 0 {
        right.push((format!("✓ {} done", tp.done), CLEAR_T, false));
    }
    if show_cost && let Some(c) = tp.cost_today {
        right.push((format!("≈{}", board::money(c)), SEC, false));
        if let Some(ph) = tp.per_hour {
            right.push((if ph >= 10.0 { format!("≈${ph:.0}/h") } else { format!("≈{}/h", board::money(ph)) }, DIM, false));
        }
    }
    let wide = |l: &[(String, Rgb, bool)]| l.iter().map(|s| s.0.chars().count() as u16 + 3).sum::<u16>().saturating_sub(3);
    // narrow: the rate goes first, then the idle and so on, then today, then the asking and the wait
    while wide(&need) + wide(&rest) + wide(&right) + 8 > w {
        if right.len() > 1 && right.last().is_some_and(|s| s.0.ends_with("/h")) {
            right.pop();
        } else if rest.len() > 1 || (right.is_empty() && !rest.is_empty()) {
            rest.pop();
        } else if !right.is_empty() {
            right.pop();
        } else if need.len() > 1 {
            need.pop();
        } else {
            break;
        }
    }
    let group = |p: &mut Pen, mut x: u16, l: &[(String, Rgb, bool)]| {
        for (k, (s, c, bold)) in l.iter().enumerate() {
            if k > 0 {
                x = p.put_bg(x, y, " · ", FAINT, bg, false);
            }
            x = p.put_bg(x, y, s, *c, bg, *bold);
        }
        x
    };
    let mut x = group(p, 1, &need);
    if !rest.is_empty() {
        x = group(p, x + 4, &rest);
    }
    let mut xr = w.saturating_sub(wide(&right) + 1);
    group(p, xr, &right);
    if !right.is_empty() && w >= 140 {
        xr -= 7;
        p.put_bg(xr, y, "today", DIM, bg, false);
    }
    // the projects: all of them, by their first words where the names are too long, or only the one
    // in focus, or none
    let room = xr.saturating_sub(x + 8) as usize;
    let on = |g: &board::Group| focus == Some(g.name.as_str());
    let word = |g: &board::Group, short: bool| {
        let name = if short && !on(g) { g.name.split(['-', '_', ' ', '.']).next().unwrap_or("") } else { &g.name };
        (format!("{name} {}", g.n), if g.waiting > 0 { format!(" ●{}", g.waiting) } else { String::new() })
    };
    let len = |v: &[(&board::Group, bool)]| {
        v.iter().map(|&(g, s)| word(g, s)).map(|(a, b)| a.chars().count() + b.chars().count() + 4).sum::<usize>().saturating_sub(3)
    };
    let with = |short: bool| b.groups.iter().map(|g| (g, short)).collect::<Vec<_>>();
    let firsts: std::collections::HashSet<&str> = b.groups.iter().map(|g| g.name.split(['-', '_', ' ', '.']).next().unwrap_or("")).collect();
    let picks = [with(false), if firsts.len() == b.groups.len() { with(true) } else { vec![] }, with(false).into_iter().filter(|q| on(q.0)).collect()];
    let show = picks.into_iter().find(|v| !v.is_empty() && len(v) <= room).unwrap_or_default();
    let mut x = x + 4 + ((room - len(&show).min(room)) / 2) as u16;
    let mut chips = vec![];
    for (g, short) in show {
        let near = if focus.is_some() && !on(g) { 0.4 } else { 1.0 };
        let ink = |c: Rgb| back(bg, c, near);
        let x0 = x;
        let (name, wait) = word(g, short);
        x = p.put_bg(x, y, "▌", ink(super::hues::pair(g.hue).1), bg, false);
        x = p.put_bg(x, y, &name, ink(if on(g) { TXT } else { SEC }), bg, on(g));
        x = p.put_bg(x, y, &wait, ink(AMBER), bg, false);
        chips.push((Rect { x: p.area.x + x0, y: p.area.y + y, width: x - x0, height: 1 }, g.name.clone()));
        x += 3;
    }
    chips
}

/// The top line on a row of its own colour (the text board fills its page first).
pub fn top_line_on(p: &mut Pen, b: &Board, show_cost: bool, focus: Option<&str>, w: u16) -> Vec<(Rect, String)> {
    p.put_bg(0, 0, &" ".repeat(w as usize), TXT, TOPBAND, false);
    top_line(p, b, show_cost, focus, 0, w)
}

/// What changed while you were away, piece by piece.
pub fn note_parts(n: &super::away::Note, show_cost: bool) -> Vec<(String, Rgb)> {
    let mut v = vec![];
    for (k, what, c) in [
        (n.asks, if n.asks == 1 { "asks you" } else { "ask you" }, AMBER),
        (n.finished as usize, "finished", CLEAR_T),
        (n.crashed, "crashed", CRASH_T),
        (n.started, "started", SEC),
    ] {
        if k > 0 {
            v.push((format!("{k} {what}"), c));
        }
    }
    if show_cost && n.spend >= 0.005 {
        v.push((format!("≈{}", board::money(n.spend)), DIM));
    }
    v
}

/// The names that fit in `room`, whole, then how many more.
pub fn names_in(who: &[String], room: usize) -> String {
    let mut s = String::new();
    for (k, n) in who.iter().enumerate() {
        let n = gist(n);
        let next = if k == 0 { pad(&n, n.chars().count().min(room)) } else { format!("{s}, {n}") };
        let more = who.len() - k - 1;
        let tail = if more > 0 { format!(" +{more}").chars().count() } else { 0 };
        if k > 0 && next.chars().count() + tail > room {
            return format!("{s} +{}", who.len() - k);
        }
        s = next;
    }
    s
}

/// The note as one line of cells at row `y` (no picture).
pub fn note_line(p: &mut Pen, n: &super::away::Note, show_cost: bool, y: u16, w: u16) {
    let bg = mix(PAGE, LINE, 0.10);
    p.put_bg(0, y, &" ".repeat(w as usize), TXT, bg, false);
    let mut x = p.put_bg(1, y, &format!("away {}", crate::fmt::dur(n.secs)), TXT, bg, true) + 2;
    for (s, c) in note_parts(n, show_cost) {
        if x + s.chars().count() as u16 + 10 > w {
            break;
        }
        x = p.put_bg(x, y, &s, c, bg, false) + 2;
    }
    p.put_bg(w.saturating_sub(10), y, "esc close", DIM, bg, false);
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
    let show = if tk.len() > nrow { nrow - 1 } else { tk.len() };
    for (j, &i) in tk.iter().take(show).enumerate() {
        let y = g.rail_y + j as u16;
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
            px.r(sx0, sy, sx1, sy + 4, bg);
            px.r(sx0, sy, sx1, sy + 1, mix(bg, hex(0xffe8c0), 0.06));
            px.r(sx0, sy, sx0 + 1, sy + 4, ac);
            // its clip, up to the rail (in the cell left of the number)
            let cx = sx0 + 1;
            px.r(cx, g.bar_y as i32 * 4 + 3, cx + 1, sy + 1, BRASS[1]);
            px.r(cx - 1, sy, cx + 2, sy + 1, BRASS[2]);
            if picked {
                frame_px(px, (sx0 - 1, sy - 1, sx1 + 1, sy + 5), LINE);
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
    for &(x, y, gi) in &f.pl.heads {
        let grp = &f.b.groups[gi];
        if let Some(px) = px.as_deref_mut() {
            let (sx, sy) = (x as i32 * 2, y as i32 * 4);
            px.r(sx, sy, sx + dw as i32 * 2, sy + 4, HEAD);
            px.r(sx, sy + 3, sx + dw as i32 * 2, sy + 4, BRASS[1]);
        }
        p.put_bg(x, y, &" ".repeat(dw as usize), TXT, HEAD, false);
        p.put_bg(x, y, "▌", super::hues::pair(grp.hue).1, HEAD, false);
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

/// The context's sap, by how full it is.
pub fn sap_c(f: f32) -> Rgb {
    if f >= 0.9 {
        CTX_FULL
    } else if f >= 0.75 {
        CTX_HI
    } else {
        SAP[1]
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
    // (back from the project in focus)
    let near = if !picked && f.focus.is_some_and(|p| p != a.project) { 0.4 } else { 1.0 };
    let [nc, c2, tc] = [nc, c2, tc].map(|c| back(face, c, near));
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

/// The focus card over the cabinet.
fn card(p: &mut Pen, px: Option<&mut Px>, f: &Frame, i: usize) {
    let r = card_rect(f.g, f.pl.drawers.get(i).copied().flatten());
    let c = Card { b: f.b, a: &f.b.agents[i], now: f.now, show_cost: f.show_cost, copied: f.copied };
    match px {
        Some(px) => super::rooms::card(p, px, &c, r),
        None => card_words(p, None, &c, r),
    }
}

/// Whose card, and when.
pub struct Card<'a> {
    pub b: &'a Board,
    pub a: &'a Agent,
    pub now: f64,
    pub show_cost: bool,
    /// its resume command was copied a moment ago
    pub copied: bool,
}

/// `s` in lines of at most `n` characters, broken at spaces where it can be, `most` lines: the last
/// ends with "…" when there is more.
pub fn wrap(s: &str, n: usize, most: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut rest: Vec<char> = s.trim().chars().collect();
    while !rest.is_empty() && n > 0 {
        if rest.len() <= n || out.len() + 1 == most {
            out.push(pad(&rest.iter().collect::<String>(), rest.len().min(n)));
            break;
        }
        // (a word longer than half a line is cut where the line ends)
        let at = rest[..=n].iter().rposition(|&c| c == ' ').filter(|&i| i * 2 >= n).unwrap_or(n);
        out.push(rest[..at].iter().collect::<String>().trim_end().to_string());
        rest = rest[at..].iter().copied().skip_while(|&c| c == ' ').collect();
    }
    out
}

/// The card's labels, in cells.
const LABEL: u16 = 8;

fn quote(m: &str) -> String {
    format!("\u{201c}{m}\u{201d}")
}

/// What matters most about someone now: a label, the words, their colour.
fn matters(a: &Agent, now: f64) -> (&'static str, String, Rgb) {
    let age = board::now_for(a, now);
    // (put off: it still says what it will come back for)
    if a.put_off.is_some() {
        return match (&a.ask, &a.last_msg) {
            (Some(s), _) => ("wants", s.clone(), TXT),
            (None, Some(m)) => ("says", quote(m), TXT),
            _ => ("now", "put off by you".into(), SEC),
        };
    }
    match (a.waiting(), &a.prob) {
        (Some(Wait::Ask), _) => ("wants", a.ask.clone().unwrap_or_else(|| format!("{} (it doesn't say what)", board::now_at(a))), mix(AMBER, TXT, 0.45)),
        (_, Prob::Crashed(_)) => ("error", "its last turn ended in an API error".into(), CRASH_T),
        (_, Prob::Limited(r)) => ("limit", if r.is_empty() { "rate limited".into() } else { format!("rate limited till {r}") }, LIMIT_T),
        (Some(Wait::Done), _) => ("says", a.last_msg.as_deref().map_or("finished its turn".into(), quote), TXT),
        (None, Prob::Stalled(s)) => ("now", format!("working, but nothing came for {}", board::age(*s)), PROB_T),
        (None, _) => match a.doing {
            Doing::Work(_) if a.act_since > a.since => {
                ("now", format!("{} for {}, {} into this turn", board::now_at(a), board::age(now - a.act_since), board::age(age)), SEC)
            }
            _ => ("now", format!("{} for {}", board::now_at(a), board::age(age)), SEC),
        },
    }
}

/// How many lines the card gives that in a card `w` cells wide.
pub fn matter_rows(a: &Agent, now: f64, w: u16) -> u16 {
    wrap(&matters(a, now).1, (w - 6 - LABEL) as usize, 2).len() as u16
}

/// The rows a small window's card needs, `w` cells wide.
pub fn slip_rows(a: &Agent, now: f64, w: u16) -> u16 {
    3 + wrap(&matters(a, now).1, w.saturating_sub(6) as usize, 2).len() as u16
}

/// What the card says in a small window, in `r` ([`slip_rows`], or as many as there are): who, and
/// since when; what matters now, on two lines at most; whose it is; the keys.
pub fn slip_words(p: &mut Pen, f: &Card, r: Rect) {
    let a = f.a;
    let (x0, end) = (r.x + 3, r.x + r.width.saturating_sub(3));
    let w = end.saturating_sub(x0) as usize;
    let len = |s: &str| s.chars().count() as u16;
    let last = r.y + r.height;
    let (age, wait) = (board::now_for(a, f.now), a.waiting());
    let state = match wait {
        Some(Wait::Ask) => format!("asks you · {}", board::age(age)),
        Some(Wait::Done) => format!("your turn · {}", board::age(age)),
        None if a.put_off.is_some() => board::now_at(a),
        None => format!("{} · {}", board::now_at(a), board::age(age)),
    };
    let state = pad(&state, (len(&state) as usize).min(w * 3 / 5));
    p.over(x0, r.y, pad(&terse(&a.name), w.saturating_sub(len(&state) as usize + 2)).trim_end(), TXT, true);
    p.over(end - len(&state), r.y, &state, if wait.is_some() { age_c(age) } else { status(a, f.now).0.1 }, false);
    let (_, text, c) = matters(a, f.now);
    let mut y = r.y + 1;
    for l in wrap(&text, w, 2) {
        if y < last {
            p.over(x0, y, &l, c, wait == Some(Wait::Ask));
        }
        y += 1;
    }
    // whose it is and what it has used: whole parts, as many as fit
    let mut parts = vec![(a.project.clone(), super::hues::pair(a.hue).1)];
    parts.extend(a.ctx.map(|c| (format!("ctx {:.0}%", c * 100.0), if c >= 0.75 { ctx_c(c) } else { SEC })));
    parts.extend(a.cost.filter(|_| f.show_cost).map(|c| (format!("≈{}", board::money(c)), DIM)));
    parts.push((if a.model.is_empty() { a.provider.clone() } else { a.model.clone() }, DIM));
    parts.extend(a.branch.clone().map(|b| (format!("on {b}"), DIM)));
    let mut x = x0;
    for (k, (s, c)) in parts.into_iter().enumerate().filter(|_| y < last) {
        let s = if k == 0 { pad(&s, (len(&s) as usize).min(w)) } else { s };
        if x + len(&s) <= end {
            x = p.over(x, y, &s, c, false) + 2;
        }
    }
    y += 1;
    let mut x = x0;
    for (key, what) in [("⏎", "its page"), (if f.copied { "" } else { "y" }, if f.copied { "copied" } else { "copy resume" }), ("n", "next"), ("esc", "close")]
    {
        if y < last && x + len(key) + 1 + len(what) <= end {
            x = p.over(x, y, key, SEC, false) + !key.is_empty() as u16;
            x = p.over(x, y, what, if key.is_empty() { CLEAR_T } else { FAINT }, false) + 3;
        }
    }
}

/// What the focus card says, in `r`: who it is, its project, branch and model; what it asks of you
/// in full, what it answered, or what it is at; its last message and what it has done so far; its
/// context, spend, time, and what its project finished today; the keys. Over the planks in `px`, or
/// on cells of its own.
pub fn card_words(p: &mut Pen, mut px: Option<&mut Px>, f: &Card, r: Rect) {
    let a = f.a;
    if r.width < 40 || r.height < 8 {
        return;
    }
    // (cells: the planks are two tones)
    let wood = super::wood::WOOD;
    let cells = px.is_none();
    let bg = |row: u16| mix(wood, LINE, if (row / 2).is_multiple_of(2) { 0.10 } else { 0.05 });
    if cells {
        for row in 0..r.height {
            p.put_bg(r.x, r.y + row, &" ".repeat(r.width as usize), TXT, bg(row), false);
        }
    }
    let put = |p: &mut Pen, x: u16, row: u16, s: &str, c: Rgb, bold: bool| {
        if cells { p.put_bg(x, r.y + row, s, c, bg(row), bold) } else { p.over(x, r.y + row, s, c, bold) }
    };
    let (x0, end) = (r.x + 3, r.x + r.width - 3);
    let w = (end - x0) as usize;
    let len = |s: &str| s.chars().count() as u16;
    let right = |p: &mut Pen, row: u16, s: &str, c: Rgb| put(p, end - len(s), row, s, c, false);
    let wait = a.waiting();
    let age = board::now_for(a, f.now);

    // who, and since when it is at what it is at
    let state = match wait {
        Some(Wait::Ask) => format!("asks you · {}", board::age(age)),
        Some(Wait::Done) => format!("your turn · {}", board::age(age)),
        // (that is how long already)
        None if a.put_off.is_some() => board::now_at(a),
        None => format!("{} · {}", board::now_at(a), board::age(age)),
    };
    let sc = if wait.is_some() { age_c(age) } else { status(a, f.now).0.1 };
    let room = w.saturating_sub(len(&state) as usize + 2);
    put(p, x0, 0, pad(&a.name, room).trim_end(), TXT, true);
    right(p, 0, &state, sc);
    let hue = super::hues::pair(a.hue);
    match px.as_deref_mut() {
        Some(px) => super::wood::mark(px, (r.x + 1, r.y, 2), hue, i32::MAX, 1.0),
        None => {
            put(p, r.x + 1, 0, "▌", hue.1, false);
            put(p, r.x + 1, 1, "▌", hue.1, false);
        }
    }
    // (with no title of its own, its id tells which it is)
    let who = if a.model.is_empty() { &a.provider } else { &a.model };
    let who = if a.titled { who.clone() } else { format!("{who} {}", board::short_id(&a.id)) };
    right(p, 1, &who, DIM);
    let x = put(p, x0, 1, &pad(&a.project, (len(&a.project) as usize).min(24)), hue.1, false) + 2;
    let room = (end as usize).saturating_sub((x + len(&who) + 2) as usize);
    if let Some(b) = a.branch.as_ref().filter(|_| room > 6) {
        put(p, x, 1, pad(&format!("on {b}"), room).trim_end(), SEC, false);
    }

    // what matters now, on two lines at most
    let lab = LABEL;
    let tw = w - lab as usize;
    let (label, text, c) = matters(a, f.now);
    put(p, x0, 2, label, DIM, false);
    let lines = wrap(&text, tw, 2);
    for (k, l) in lines.iter().enumerate() {
        put(p, x0 + lab, 2 + k as u16, l, c, wait == Some(Wait::Ask));
    }

    // what it said, what it has done
    let mut row = 2 + lines.len() as u16;
    if label != "says"
        && let Some(m) = &a.last_msg
    {
        put(p, x0, row, "last", FAINT, false);
        put(p, x0 + lab, row, pad(&quote(m), tw).trim_end(), SEC, false);
        row += 1;
    }
    if let Some(s) = board::so_far(a) {
        put(p, x0, row, "so far", FAINT, false);
        put(p, x0 + lab, row, pad(&s, tw).trim_end(), DIM, false);
        row += 1;
    }
    let fin = f.b.plots.iter().flat_map(|q| &q.fins).find(|q| q.who.is_some_and(|i| f.b.agents[i].id == a.id));
    if row < 6
        && let Some(q) = fin.filter(|_| wait == Some(Wait::Done))
    {
        put(p, x0, row, "took", FAINT, false);
        put(p, x0 + lab, row, &crate::fmt::dur(q.secs), DIM, false);
    }

    // what it has used
    let mut x = x0;
    if let Some(q) = a.ctx {
        let vw = 7u16;
        match px {
            Some(px) => super::wood::lying_vial(px, (x0, r.y + 6, vw), q, sap_c(q)),
            None => {
                let n = (q * vw as f32 * 2.0).round() as usize;
                let bar = format!("{}{}", "█".repeat(n / 2), if n % 2 == 1 { "▌" } else { "" });
                p.put_bg(x0, r.y + 6, &pad(&bar, vw as usize), sap_c(q), GLASS_IN, false);
            }
        }
        x = put(p, x0 + lab, 6, &format!("{:.0}%", q * 100.0), if q >= 0.75 { ctx_c(q) } else { SEC }, false);
        x = put(p, x + 1, 6, if q >= 0.75 { "context, nearly full" } else { "context" }, DIM, false) + 3;
    }
    let mut more: Vec<(String, Rgb)> = vec![];
    if let Some(c) = a.cost.filter(|_| f.show_cost) {
        more.push((format!("≈{}", board::money(c)), SEC));
    }
    more.push((format!("{} old", crate::fmt::dur(f.now - a.first)), DIM));
    for (s, c) in more {
        if x + len(&s) <= end {
            x = put(p, x, 6, &s, c, false) + 3;
        }
    }
    let done = f.b.done(&a.project);
    let s = format!("✓ {done} today");
    if done > 0 && x + len(&s) <= end {
        right(p, 6, &s, CLEAR_T);
    }
    // the keys
    let mut x = x0;
    let copy = super::resume::command(&a.provider, &a.id).is_some();
    for (k, what, on) in [("⏎", "its page", true), ("y", if f.copied { "copied" } else { "copy resume" }, copy), ("esc", "close", true)] {
        if on {
            let lit = k == "y" && f.copied;
            x = put(p, x, 7, k, if lit { CLEAR_T } else { SEC }, false) + 1;
            x = put(p, x, 7, what, if lit { CLEAR_T } else { FAINT }, false) + 3;
        }
    }
}
