//! 6 · Tokens: "where are my AI tokens going, and how well are they used".
//!
//! One page, drawn from `tokens::page::Page` (built on the reader thread; nothing here
//! aggregates more than a few dozen numbers):
//! - TODAY / 7 DAYS / 30 DAYS (`←` `→`): work and total tokens, their ≈$ value at API prices, the
//!   split into output / input / cache writes, the cache meter, and how the day compares (with
//!   yesterday, your usual day, your best; the streak). Today also has a honey jar (half full is a
//!   usual day, with lines where yesterday and your usual day reached);
//! - NOW: each working session's burn rate over the last 10 minutes, and how full its context is;
//! - PROJECTS / AGENTS / MODELS: where the window's tokens went;
//! - WHEN: tokens by hour of day over the last weeks; beside it the week as seven little jars on
//!   a shelf (today), the per-day trend (7 days) or the year as a growing plot (30 days);
//! - SESSIONS: the heaviest sessions of the window; `↑` `↓` select, `⏎` opens one: its tokens
//!   and context over time, cache use, tool calls, and the runs it started.
//!
//! Layout depends on the window size only (never on the data): every block has its rows at a
//! given size, numbers are padded, lists keep their rows. The page changes on the data tick and
//! on keys; after a publish, numbers, bars and the honey glide to their new values for about
//! 0.7 s (`motion::Values`), then it is still again. The jars are drawn in scene pixels (2×4 a
//! cell, sent as kitty images like the Disk view's tree) in graphics terminals, and as text
//! cells (a lid, glass, honey in eighths) everywhere else.

use super::canvas::Canvas;
use super::color::*;
use super::hd::px::Spr;
use super::lab;
use super::motion::Values;
use super::views::Pen;
use super::{App, bees, tree};
use crate::fmt;
use crate::tokens::AgentState;
use crate::tokens::page::{self, Page, Sess};
use crate::tokens::source::TOOL_KINDS;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use std::cell::RefCell;

/// Where the selection is: the NOW list or the SESSIONS list (a session can be in both).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum List {
    Now,
    Top,
}

/// The page's own state (kept on the App).
#[derive(Default, Debug)]
pub struct View {
    /// 0 today, 1 7 days, 2 30 days
    pub win: usize,
    pub sel: Option<(List, String)>,
    /// the session open in detail
    pub open: Option<String>,
    /// first SESSIONS row shown
    pub off: usize,
    /// what the last frame listed (for the keys): NOW ids, all SESSIONS ids, SESSIONS rows
    shown_now: Vec<String>,
    shown_top: Vec<String>,
    top_cap: usize,
    /// the local day last drawn, and until when the day line reads back yesterday (after
    /// midnight, 5 minutes or until a key)
    seen_day: i32,
    sealed_until: f64,
    /// the jars as pictures (graphics terminals)
    pub art: Art,
    /// the agent lab across the top: drawn this frame, moving (frames needed), its cache
    pub lab_on: bool,
    pub lab_moves: bool,
    pub lab: lab::LabCache,
    /// each lab session's act, the act before it, and when it changed (the frame clock)
    lab_acts: std::collections::HashMap<String, (lab::Act, lab::Act, f64)>,
    /// each live session's gold packets: (how far they have climbed, the clock at the last frame)
    lab_flow: std::collections::HashMap<String, (f64, f64)>,
}

/// The jars as scene-pixel pictures (2×4 per cell) and where they go on screen (absolute cells);
/// the main loop sends them as kitty images. `None`: not drawn this frame.
pub struct Art {
    pub jar: Canvas,
    pub jar_at: Option<Rect>,
    pub shelf: Canvas,
    pub shelf_at: Option<Rect>,
}

impl Default for Art {
    fn default() -> Self {
        let cv = || {
            let mut c = Canvas::new(1, 1);
            c.pxc = 2;
            c.pyr = 4;
            c
        };
        Art { jar: cv(), jar_at: None, shelf: cv(), shelf_at: None }
    }
}

impl std::fmt::Debug for Art {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Art {{ jar_at: {:?}, shelf_at: {:?} }}", self.jar_at, self.shelf_at)
    }
}

// ------------------------------------------------------------------ colours

const C_IN: Rgb = WATER2;
const C_OUT: Rgb = HONEY;
// the honey jars (lit from the top left, like the garden's sprites): a ridged screw lid
const CREAM: Rgb = hex(0xEFE3C8);
const RUST: Rgb = hex(0xC4683E);
const RUST_LO: Rgb = hex(0x8E4528);
const HONEY_TOP: Rgb = hex(0xFAC775);
const HONEY_DEEP: Rgb = hex(0xB8741F);
const WOOD: Rgb = hex(0x7A5232);
const WOOD_LO: Rgb = hex(0x553A24);
const C_WRITE: Rgb = PRO;
const C_READ: Rgb = TEAL2;
const TOOL_COLS: [Rgb; 6] = [SKYBLUE, TIP, ORG, PRO, BLUSH, DIM];
const PROJ_COLS: [Rgb; 4] = [PRO, VIOLET, hex(0x534AB7), hex(0xCECBF6)];
const TRACK_C: Rgb = hex(0x3a3a36);
const SEL_BG: Rgb = hex(0x252e1f);

/// Honey shades that exist exactly in the 256-colour cube (dark gold snaps to mauve otherwise).
const RAMP256: [Rgb; 6] = [hex(0x5f5f00), hex(0x875f00), hex(0xaf8700), hex(0xd7af00), hex(0xffd75f), hex(0xffd787)];

/// The per-day bars' colour (today's bar is honey).
fn honey_dim(truecolor: bool) -> Rgb {
    if truecolor { mix(BG, HONEY, 0.55) } else { RAMP256[1] }
}

fn heat(f: f32, light: bool, truecolor: bool) -> Rgb {
    if !truecolor {
        if f <= 0.0 {
            return if light { hex(0xdadada) } else { hex(0x262626) };
        }
        return RAMP256[((f.clamp(0.0, 1.0).sqrt() * 5.0).round() as usize).min(5)];
    }
    if light {
        // drawn unmapped (see `raw_cell`): paper → honey → amber
        let paper = hex(0xF4F6EF);
        if f <= 0.0 {
            return mix(paper, hex(0xDCE3D2), 0.5);
        }
        let f = f.clamp(0.0, 1.0).sqrt();
        return if f < 0.6 { mix(mix(paper, HONEY, 0.2), HONEY, f / 0.6) } else { mix(HONEY, hex(0xB86E10), (f - 0.6) / 0.4) };
    }
    if f <= 0.0 {
        return mix(BG, FAINT, 0.16);
    }
    let f = f.clamp(0.0, 1.0).sqrt();
    if f < 0.6 { mix(mix(BG, HONEY, 0.22), HONEY, f / 0.6) } else { mix(HONEY, hex(0xFFE3A3), (f - 0.6) / 0.4) }
}

/// A cell in exact colours (no light-theme remapping): the heatmap ramps itself per theme.
fn raw_cell(p: &mut Pen, x: u16, y: u16, sym: &str, fg: Rgb, bg: Rgb) {
    if x >= p.area.width || y >= p.area.height {
        return;
    }
    let st = ratatui::style::Style::default().fg(p.pal.raw(fg)).bg(p.pal.raw(bg));
    if let Some(c) = p.buf.cell_mut((p.area.x + x, p.area.y + y)) {
        c.set_symbol(sym);
        c.set_style(st);
    }
}

fn fill_col(f: f32) -> Rgb {
    if f < 0.6 {
        TEAL2
    } else if f < 0.85 {
        ORG
    } else {
        RED
    }
}

// ------------------------------------------------------------------ inputs

/// Everything the page draws from (built from the App, or by the tests).
pub struct Inputs<'a> {
    pub page: &'a Page,
    pub now: f64,
    pub show_cost: bool,
    pub any: bool,
    /// the reader has published once
    pub ready: bool,
    pub scanning: bool,
    pub pending: usize,
    pub files: usize,
    /// (session short id, run label) of runs started by an agent session
    pub links: Vec<(String, String)>,
    pub portrait: bool,
    /// jars as pictures (a kitty-graphics terminal)
    pub graphics: bool,
    /// HD (beta): the pictures at 4×8 px a cell, as the alchemy bench (a flask and a vial rack)
    pub hd: bool,
    /// numbers glide between publishes (None: draw the targets)
    pub vals: Option<&'a RefCell<Values>>,
    /// the frame clock (seconds), for the lab's motion
    pub t: f64,
}

impl Inputs<'_> {
    /// The value to draw for `key`: it glides toward `v` after each publish.
    fn g(&self, key: &str, v: f64) -> f64 {
        match self.vals {
            Some(r) => r.borrow_mut().get(key, v as f32) as f64,
            None => v,
        }
    }
}

/// Runs each agent session started: a run whose process carries the session's tag; failing that,
/// the running runs of a project whose tagged processes all belong to one session (the rule the
/// garden's silk threads use, without their cap).
fn run_links(app: &App) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let snap = &app.m.snap;
    for (proj, pr) in &app.m.tracker.projects {
        let tagged: Vec<(i32, &str)> =
            snap.projects.iter().filter(|g| &g.name == proj).flat_map(|g| g.procs.iter().filter_map(|p| p.agent.as_deref().map(|a| (p.pid, a)))).collect();
        for r in &pr.runs {
            let by_pid = r.pid.and_then(|pid| tagged.iter().find(|t| t.0 == pid)).map(|t| t.1);
            let sole = (r.pid.is_none() && r.status == crate::progress::Status::Running)
                .then(|| tagged.first().map(|f| f.1).filter(|f| tagged.iter().all(|t| t.1 == *f)))
                .flatten();
            if let Some(s) = by_pid.or(sole) {
                out.push((s.to_string(), r.label.clone()));
            }
        }
    }
    if let Some(d) = app.script.as_ref() {
        let key = d.linked_run();
        let label = app.m.tracker.projects.values().flat_map(|p| p.runs.iter()).find(|r| r.path.to_string_lossy() == key).map(|r| r.label.clone());
        if let Some(l) = label.or_else(|| key.rsplit('/').next().map(|s| s.to_string())) {
            out.push((crate::demo::LINKED_SESSION.to_string(), l));
        }
    }
    out
}

/// The page, in the body area of view 6.
pub fn draw_view(buf: &mut Buffer, area: Rect, app: &mut App, fade: f32) {
    let page = app.tok.page.clone();
    let inp = Inputs {
        page: &page,
        now: app.m.snap.when,
        show_cost: app.tok_value,
        any: app.tok.any(),
        ready: app.tok.ready,
        scanning: app.tok.scanning,
        pending: app.tok.pending,
        files: app.tok.files,
        links: run_links(app),
        portrait: app.portrait(),
        graphics: app.graphics(),
        hd: app.hd(),
        vals: Some(&app.vals),
        t: app.t,
    };
    let mut p = Pen { buf, area, pal: &app.pal, fade };
    draw(&mut p, &inp, &mut app.tokv);
}

// ------------------------------------------------------------------ layout (size only)

/// Rows of each block at a given size (never depends on the data).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// two columns (wide landscape): WHEN on the right
    pub two: bool,
    pub left_w: u16,
    pub gap: u16,
    pub today: u16,
    pub now: u16,
    pub split: u16,
    pub when: u16,
    /// the per-day trend under the heatmap (two-column layout only)
    pub daily: u16,
    /// full screen (wide and tall): rows per group of the breakdown tables under WHEN (projects,
    /// agents, models), then the tools line; 0 = none (the one-line split is shown instead)
    pub tables: u16,
    pub sess: u16,
}

pub fn plan(w: u16, h: u16, portrait: bool) -> Plan {
    if !portrait && w >= 160 && h >= 24 {
        // wide: a top band (TODAY, NOW, the split and PER DAY on the left; WHEN on the right),
        // then SESSIONS across the whole width
        let now = 2 + (h.saturating_sub(30) / 8).min(2);
        let today = if h >= 32 { 6 } else { 5 };
        if h >= 38 {
            // full screen: the left column spaced out (two-row gaps, more of NOW, a taller PER
            // DAY), WHEN and the tools line on the right; under them the split as a strip of three
            // tables across the page (PROJECTS, AGENTS, MODELS, 3 or 4 rows each); SESSIONS below
            let now = (h.saturating_sub(30) / 3).clamp(3, 7);
            let daily = (h / 5).clamp(8, 12);
            let tables = if h >= 44 { 4 } else { 3 };
            let left = today + now + daily + 2 * 2;
            let right = 16 + 2 + TOOLS_ROWS;
            let band = left.max(right) + 1;
            let strip = tables + 1 + 2;
            return Plan { two: true, left_w: w * 56 / 100, gap: 2, today, now, split: 0, when: 16, daily, tables, sess: h.saturating_sub(band + strip + 1) };
        }
        let daily = (h / 6).clamp(5, 9);
        let band = today + now + 3 + daily + 3;
        return Plan { two: true, left_w: w * 56 / 100, gap: 1, today, now, split: 3, when: band.min(16), daily, tables: 0, sess: h.saturating_sub(band + 1) };
    }
    let two = false;
    // TODAY: headline, the split bar with the cache meter, its legend, the day line; narrow
    // windows give the day line's parts a row each
    let narrow = w < 100;
    let mut b = [if narrow && portrait { 7u16 } else { 5 }, 2, 3, 4, 3]; // today, now, split, when, sessions
    let mut gap = 1u16;
    let need = |b: &[u16; 5], gap: u16| b.iter().sum::<u16>() + gap * (b.iter().filter(|v| **v > 0).count() as u16).saturating_sub(1);
    if need(&b, gap) > h {
        gap = 0;
    }
    // too short: shrink in order of least use
    for (i, min) in [(0usize, 5u16), (0, 4), (2, 1), (3, 0), (1, 1), (0, 3), (4, 2), (2, 0), (0, 2)] {
        while need(&b, gap) > h && b[i] > min {
            b[i] -= 1;
            if i == 3 && b[i] < 3 {
                b[i] = 0;
            }
        }
    }
    let mut spare = h.saturating_sub(need(&b, gap));
    // room to spare: a row more for TODAY, so the jar stands taller than the text beside it
    if b[0] == 5 && spare >= 8 {
        b[0] += 1;
        spare -= 1;
    }
    let g = (spare / 6).min(2);
    b[1] += g;
    spare -= g;
    if b[3] > 0 {
        let g = (spare / 2).min(12);
        b[3] += g;
        spare -= g;
    }
    b[4] += spare;
    Plan { two, left_w: w, gap, today: b[0], now: b[1], split: b[2], when: b[3], daily: 0, tables: 0, sess: b[4] }
}

/// Rows of the session detail at a given height: (tokens chart, context chart) heights.
fn detail_plan(h: u16) -> (u16, u16, u16) {
    // title 3 · gap · tokens (+axis) · gap · context · gap · cache · gap · tools
    let gap = u16::from(h >= 16);
    let base = 3 + 1 + 1 + 1 + 1 + 4 * gap;
    let spare = h.saturating_sub(base + 2);
    let tok = (2 + spare * 3 / 5).min(14);
    let ctx = (spare + 2).saturating_sub(tok).clamp(1, 10);
    (tok, ctx, gap)
}

/// Columns that fit a width: (kind, width, drop order: higher goes first). Returns the kept
/// columns with their x (relative), separated by `sep` cells.
fn fit<K: Copy>(cw: u16, cols: &[(K, u16, u8)], sep: u16) -> Vec<(K, u16, u16)> {
    let mut keep: Vec<bool> = vec![true; cols.len()];
    let total = |keep: &[bool]| -> u16 {
        let k: Vec<u16> = cols.iter().zip(keep).filter(|(_, k)| **k).map(|(c, _)| c.1).collect();
        k.iter().sum::<u16>() + sep * (k.len() as u16).saturating_sub(1)
    };
    while total(&keep) > cw {
        let Some(i) = (0..cols.len()).filter(|&i| keep[i] && cols[i].2 > 0).max_by_key(|&i| (cols[i].2, i)) else { break };
        keep[i] = false;
    }
    let mut x = 0;
    let mut out = vec![];
    for (c, k) in cols.iter().zip(&keep) {
        if *k {
            out.push((c.0, x, c.1));
            x += c.1 + sep;
        }
    }
    out
}

// ------------------------------------------------------------------ drawing

const LAB: u16 = 10;

fn pct(f: f32) -> String {
    format!("{:>3.0}%", (f * 100.0).clamp(0.0, 100.0))
}

fn tok(v: u64) -> String {
    format!("{:>5}", fmt::count(v))
}

fn rate(v: f32) -> String {
    if v < 1.0 { format!("{:>9}", "·") } else { format!("{:>5}/min", fmt::count(v as u64)) }
}

fn ago(now: f64, t: f64) -> String {
    let d = now - t;
    if d < 120.0 {
        "now".into()
    } else if d < 3600.0 {
        format!("{}m", (d / 60.0) as u64)
    } else if d < 2.0 * 86400.0 {
        format!("{}h", (d / 3600.0) as u64)
    } else {
        format!("{}d", (d / 86400.0) as u64)
    }
}

fn short_id(id: &str) -> String {
    id.chars().take(6).collect()
}

fn state_col(s: AgentState, rate: f32) -> Rgb {
    match s {
        AgentState::Waiting => bees::AMBER,
        AgentState::YourTurn => bees::MINT,
        AgentState::Working if rate > 0.0 => HONEY,
        AgentState::Working => PRO,
        AgentState::Idle => FAINT,
    }
}

/// A one-row bar of `segs` (value, colour) over `w` cells; every non-zero segment gets at least
/// a cell, the rest is shared by largest remainder (so the cells always add up to `w`).
fn seg_bar(p: &mut Pen, x: u16, y: u16, w: u16, segs: &[(u64, Rgb)]) {
    let tot: u64 = segs.iter().map(|s| s.0).sum();
    let nz = segs.iter().filter(|s| s.0 > 0).count() as u16;
    if tot == 0 || w < nz {
        for k in 0..w {
            p.cell(x + k, y, "░", TRACK_C, BG);
        }
        return;
    }
    let room = (w - nz) as f64;
    let mut n: Vec<u16> = segs.iter().map(|s| if s.0 > 0 { 1 + (s.0 as f64 / tot as f64 * room).floor() as u16 } else { 0 }).collect();
    let mut left = w - n.iter().sum::<u16>();
    let mut order: Vec<usize> = (0..segs.len()).filter(|&i| segs[i].0 > 0).collect();
    order.sort_by(|&a, &b| {
        let fr = |i: usize| (segs[i].0 as f64 / tot as f64 * room).fract();
        fr(b).total_cmp(&fr(a))
    });
    for i in order.iter().cycle() {
        if left == 0 {
            break;
        }
        n[*i] += 1;
        left -= 1;
    }
    let mut cx = x;
    for (k, s) in segs.iter().enumerate() {
        for _ in 0..n[k] {
            p.cell(cx, y, "█", s.1, BG);
            cx += 1;
        }
    }
}

/// A horizontal gauge of `f` (0..1) in eighths.
fn gauge(p: &mut Pen, x: u16, y: u16, w: u16, f: f32, col: Rgb, track: Rgb) {
    let e = (f.clamp(0.0, 1.0) * w as f32 * 8.0).round() as u16;
    let e = if f > 0.0 { e.max(1) } else { 0 };
    for k in 0..w {
        let n = e.saturating_sub(k * 8).min(8) as usize;
        p.cell(x + k, y, ["▏", "▏", "▎", "▍", "▌", "▋", "▊", "▉", "█"][n], if n == 0 { track } else { col }, track);
    }
}

fn spark(v: &[f32], hi: f32) -> String {
    const S: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    v.iter().map(|x| if *x <= 0.0 { " " } else { S[((x / hi.max(1.0)).clamp(0.0, 1.0) * 7.0).round() as usize] }).collect()
}

/// Resample `v` to `n` values (max of the covered samples).
fn resample(v: &[f32], n: usize) -> Vec<f32> {
    if v.is_empty() || n == 0 {
        return vec![0.0; n];
    }
    (0..n)
        .map(|i| {
            let a = i * v.len() / n;
            let b = ((i + 1) * v.len() / n).max(a + 1).min(v.len());
            v[a..b].iter().cloned().fold(0.0, f32::max)
        })
        .collect()
}

/// Vertical bars over `h` rows in eighths, one value per column; `col(i)` per column.
fn vbars(p: &mut Pen, x: u16, y: u16, h: u16, v: &[f32], hi: f32, col: &dyn Fn(usize) -> Rgb) {
    const E: [&str; 9] = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    for (i, &val) in v.iter().enumerate() {
        let e = ((val / hi.max(1e-9)).clamp(0.0, 1.0) * h as f32 * 8.0).round() as u16;
        let e = if val > 0.0 { e.max(1) } else { 0 };
        for r in 0..h {
            let n = e.saturating_sub(r * 8).min(8) as usize;
            let yy = y + h - 1 - r;
            if n > 0 {
                p.cell(x + i as u16, yy, E[n], col(i), BG);
            } else if r == 0 {
                p.cell(x + i as u16, yy, "▁", mix(BG, TRACK_C, 0.7), BG);
            }
        }
    }
}

pub fn draw(p: &mut Pen, inp: &Inputs, v: &mut View) {
    let (w, h) = (p.area.width, p.area.height);
    v.win = v.win.min(2);
    v.art.jar_at = None;
    v.art.shelf_at = None;
    if !inp.ready {
        return; // the first publish follows within a second or two
    }
    if !inp.any {
        p.put(LAB, h / 2, "no agent logs found · Claude Code, Codex and Gemini CLI are read when present", FAINT);
        return;
    }
    // midnight: the day line reads yesterday back for 5 minutes (or until a key); only right
    // after midnight, not on first looking at the page hours later
    if v.seen_day != 0 && inp.page.today > v.seen_day && inp.now - crate::tokens::page::day_start(inp.page.today, inp.now) < 300.0 {
        v.sealed_until = inp.now + 300.0;
    }
    v.seen_day = inp.page.today;
    if let Some(id) = v.open.clone() {
        if let Some(s) = inp.page.sess.iter().find(|s| s.id == id) {
            detail(p, inp, s);
            return;
        }
        v.open = None;
    }
    // the agent lab across the top (graphics terminals with room), the page under it
    let band = lab_rows(w, h, inp);
    v.lab_on = band > 0;
    v.lab_moves = false;
    if band > 0 {
        lab_band(p, inp, v, band);
        let used = band + 3; // the band, its two label rows, a gap
        let area = Rect { x: p.area.x, y: p.area.y + used, width: w, height: h - used };
        let mut q = Pen { buf: &mut *p.buf, area, pal: p.pal, fade: p.fade };
        layout(&mut q, inp, v);
    } else {
        layout(p, inp, v);
    }
}

/// The page's sections, top to bottom, in the pen's area.
fn layout(p: &mut Pen, inp: &Inputs, v: &mut View) {
    let (w, h) = (p.area.width, p.area.height);
    let pl = plan(w, h, inp.portrait);
    let lw = pl.left_w;
    let mut y = 0;
    let next = |rows: u16, y: &mut u16| -> u16 {
        let at = *y;
        if rows > 0 {
            *y += rows + pl.gap;
        }
        at
    };
    let yt = next(pl.today, &mut y);
    today(p, inp, v, 0, yt, lw, pl.today);
    let yn = next(pl.now, &mut y);
    v.shown_now = now_block(p, inp, v, 0, yn, lw, pl.now);
    let ys = next(pl.split, &mut y);
    split(p, inp, v.win, 0, ys, lw, pl.split);
    if pl.two {
        let yd = next(pl.daily, &mut y);
        match v.win {
            0 if !v.lab_on => {
                label(p, 0, yd, "WEEK", FAINT);
                shelf(p, inp, v, LAB, yd, lw.saturating_sub(LAB + 2), pl.daily);
            }
            0 | 1 => daily(p, inp, 0, yd, lw, pl.daily, true),
            _ => {
                label(p, 0, yd, "YEAR", FAINT);
                year(p, inp, LAB, yd, lw.saturating_sub(LAB + 2), pl.daily);
            }
        }
        let x = lw + 2;
        when(p, inp, v, x, 0, w.saturating_sub(x), pl.when, false);
        if pl.tables > 0 {
            // full screen: the tools under WHEN; then, below the taller column, the three tables
            // side by side across the page
            tools(p, inp, v.win, (x, pl.when + 2), w.saturating_sub(x));
            y = y.max(pl.when + 2 + TOOLS_ROWS + 1);
            breakdown(p, inp, v.win, (0, y), w, pl.tables);
            y += pl.tables + 1 + 2;
        }
    } else if pl.when > 0 {
        let yw = next(pl.when, &mut y);
        when(p, inp, v, 0, yw, w, pl.when, true);
    }
    sessions(p, inp, v, 0, y, w, pl.sess);
}

/// Rows of the tools line (its label and bar, then the legend).
const TOOLS_ROWS: u16 = 2;

/// Full screen: PROJECTS, AGENTS and MODELS as tables, `rows` each: the name, a share bar, the work
/// tokens, the share and the ≈$ value (when values are on).
fn breakdown(p: &mut Pen, inp: &Inputs, wi: usize, (x0, y0): (u16, u16), w: u16, rows: u16) {
    let win = &inp.page.wins[wi];
    let groups = [("PROJECTS", &win.projects, 0usize), ("AGENTS", &win.agents, 1), ("MODELS", &win.models, 2)];
    // three tables side by side; in each, the name column fits the longest name shown (up to
    // 40% of the table), the bar takes what is left beside the numbers
    let cw = (w.saturating_sub(4) / 3).max(40);
    let longest = groups.iter().flat_map(|g| g.1.iter().take(rows as usize)).map(|i| i.0.chars().count()).max().unwrap_or(8) as u16;
    let name_w: u16 = (longest + 3).clamp(12, cw * 2 / 5);
    let bar_w: u16 = (cw.saturating_sub(name_w + 25)).clamp(6, 20);
    for (g, (title, items, kind)) in groups.iter().enumerate() {
        let (x0, y) = (x0 + g as u16 * (cw + 2), y0);
        label(p, x0, y, title, FAINT);
        let tot: u64 = items.iter().map(|i| i.1).sum();
        let col = |k: usize, n: &str| match kind {
            0 => PROJ_COLS[k % 4],
            1 => tree::agent_tint(n),
            _ => [SEC, DIM, hex(0x8a8a80), hex(0x6f6e68)][k.min(3)],
        };
        if items.is_empty() {
            p.put(x0 + 2, y + 1, "—", FAINT);
        }
        for (k, (n, val)) in items.iter().take(rows as usize).enumerate() {
            let yy = y + 1 + k as u16;
            let f = *val as f32 / tot.max(1) as f32;
            p.put(x0 + 2, yy, &fmt::trunc(n, (name_w - 3) as usize), col(k, n));
            let bx = x0 + name_w;
            seg_bar(p, bx, yy, bar_w, &[(*val, col(k, n)), (tot.saturating_sub(*val), TRACK_C)]);
            let tx = bx + bar_w + 2;
            p.right(tx + 7, yy, &fmt::count(*val), TX);
            p.right(tx + 13, yy, &format!("{:.0}%", f * 100.0), SEC);
            if inp.show_cost
                && let Some(c) = win.value[*kind].get(n)
            {
                p.put(tx + 15, yy, &money(*c), mix(HONEY, BG, 0.2));
            }
        }
        if items.len() > rows as usize {
            let rest: u64 = items.iter().skip(rows as usize).map(|i| i.1).sum();
            let more = format!("+{} more · {}", items.len() - rows as usize, fmt::count(rest));
            p.put(x0 + (title.len() as u16) + 2, y, &more, FAINT);
        }
    }
}

/// Full screen: what the window's sessions spent their tool calls on (read, edit, run, web,
/// agents, other), as a stacked bar and a legend.
fn tools(p: &mut Pen, inp: &Inputs, wi: usize, (x0, y): (u16, u16), w: u16) {
    let pg = inp.page;
    let mut t = [0u64; 6];
    for &i in &pg.wins[wi].top {
        for (k, n) in pg.sess[i].tools.iter().enumerate() {
            t[k] += *n as u64;
        }
    }
    label(p, x0, y, "TOOLS", FAINT);
    let tot: u64 = t.iter().sum();
    if tot == 0 {
        p.put(x0 + LAB, y, "—", FAINT);
        return;
    }
    let bw = w.saturating_sub(LAB + 2).min(48);
    let segs: Vec<(u64, Rgb)> = t.iter().enumerate().map(|(k, &n)| (n, TOOL_COLS[k])).collect();
    seg_bar(p, x0 + LAB, y, bw, &segs);
    p.put(x0 + LAB + bw + 2, y, &format!("{} calls", fmt::count(tot)), DIM);
    let mut x = x0 + LAB;
    for (k, &n) in t.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let item = format!("{} {:.0}%", TOOL_KINDS[k], n as f32 * 100.0 / tot as f32);
        if x + item.chars().count() as u16 + 2 > x0 + w {
            break;
        }
        p.cell(x, y + 1, "■", TOOL_COLS[k], BG);
        x = p.put(x + 2, y + 1, &item, SEC) + 3;
    }
}

fn label(p: &mut Pen, x: u16, y: u16, s: &str, col: Rgb) {
    p.put(x + 1, y, s, col);
}

/// ≈$ amounts, short: $0.40 · $22 · $156 · $1.2k · $14k.
fn money(v: f64) -> String {
    if v >= 9_999.5 {
        format!("${:.0}k", v / 1000.0)
    } else if v >= 999.5 {
        format!("${:.1}k", v / 1000.0)
    } else if v >= 9.995 {
        format!("${v:.0}")
    } else {
        format!("${v:.2}")
    }
}

/// "1st", "2nd", "3rd", "4th" …
fn ordinal(n: u32) -> String {
    let suf = match (n % 10, n % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suf}")
}

/// A part of a flowing line: its long and short forms, as (text, colour) runs.
struct Seg {
    long: Vec<(String, Rgb)>,
    short: Vec<(String, Rgb)>,
}

fn seg(short: Vec<(String, Rgb)>, more: Vec<(String, Rgb)>) -> Seg {
    let mut long = short.clone();
    long.extend(more);
    Seg { long, short }
}

fn runs_len(r: &[(String, Rgb)]) -> usize {
    r.iter().map(|(t, _)| t.chars().count()).sum()
}

/// Lay `segs` out in at most `rows` rows of `cw` cells, joined by " · ": long forms where they
/// fit (the last parts shorten first), else the last parts dropped. Rows of (segment
/// index, long?).
fn flow(segs: &[Seg], cw: usize, rows: usize) -> Vec<Vec<(usize, bool)>> {
    // the first `k` parts long, the rest short
    let pack = |n: usize, k: usize| -> Option<Vec<Vec<(usize, bool)>>> {
        let mut out: Vec<Vec<(usize, bool)>> = vec![];
        let mut cur: Vec<(usize, bool)> = vec![];
        let mut used = 0usize;
        for (i, sg) in segs.iter().enumerate().take(n) {
            let long = i < k;
            let l = runs_len(if long { &sg.long } else { &sg.short });
            if l > cw {
                return None;
            }
            let need = if cur.is_empty() { l } else { used + 3 + l };
            if need > cw {
                out.push(std::mem::take(&mut cur));
                used = l;
            } else {
                used = need;
            }
            cur.push((i, long));
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        (out.len() <= rows).then_some(out)
    };
    for n in (1..=segs.len()).rev() {
        for k in (0..=n).rev() {
            if let Some(v) = pack(n, k) {
                return v;
            }
        }
    }
    vec![]
}

fn put_runs(p: &mut Pen, x: u16, y: u16, runs: &[(String, Rgb)]) -> u16 {
    let mut x = x;
    for (t, c) in runs {
        x = p.put(x, y, t, *c);
    }
    x
}

/// The day line's parts: how the window compares (with yesterday, your usual day, your best;
/// the streak), or, just after midnight, yesterday read back once.
fn day_segs(inp: &Inputs, wi: usize, work: f64, sealed: bool) -> Vec<Seg> {
    let d = &inp.page.day;
    let win = &inp.page.wins[wi];
    let cost = inp.show_cost;
    let s = |t: &str, c: Rgb| (t.to_string(), c);
    let mut v = vec![];
    let progress = |of: u64| {
        let pc = work / of.max(1) as f64 * 100.0;
        (format!("{pc:.0}%"), if pc >= 99.5 { HONEY } else { TX })
    };
    let detail = |w: u64, c: f64| {
        let mut r = vec![s(&format!(" {}", fmt::count(w)), FAINT)];
        if cost && c > 0.0 {
            r.push(s(&format!(" ≈{}", money(c)), FAINT));
        }
        r
    };
    if sealed {
        let y = &d.yesterday;
        v.push(seg(vec![s("✿ yesterday sealed", PET)], vec![]));
        v.push(seg(vec![s(&fmt::count(y.work()), TX)], if cost && y.cost > 0.0 { vec![s(&format!(" ≈{}", money(y.cost)), HONEY)] } else { vec![] }));
        if d.y_rank > 0 && d.active >= 2 {
            let r = if d.y_rank == 1 { s("its best day yet", HONEY) } else { s(&format!("{} best", ordinal(d.y_rank)), SEC) };
            v.push(seg(vec![r], vec![s(&format!(" of {} days", d.active), DIM)]));
        }
        if cost && y.saved >= 0.005 {
            v.push(seg(vec![s(&format!("cache saved ≈{}", money(y.saved)), mix(BG, C_READ, 0.8))], vec![]));
        }
        return v;
    }
    let streak = |v: &mut Vec<Seg>| {
        if d.streak > 0 {
            let more = if d.streak >= d.best_streak && d.streak > 1 { vec![s(" days in a row, the longest", DIM)] } else { vec![s(" days in a row", DIM)] };
            v.push(Seg {
                long: [vec![s(&format!("✿ {}", d.streak), PET)], more].concat(), short: vec![s(&format!("✿ {}", d.streak), PET), s(" days", DIM)]
            });
        }
    };
    if wi == 0 {
        if d.yesterday.work() > 0 {
            let (t, c) = progress(d.yesterday.work());
            v.push(Seg {
                long: [vec![s(&t, c), s(" of ", DIM), s("yesterday", DIM)], detail(d.yesterday.work(), d.yesterday.cost)].concat(),
                short: vec![s(&t, c), s(" of ", DIM), s("yesterday", DIM)],
            });
        }
        if d.usual > 0 {
            let (t, c) = progress(d.usual);
            v.push(Seg {
                long: [vec![s(&t, c), s(" of ", DIM), s("your usual", USUAL_C)], detail(d.usual, d.usual_cost)].concat(),
                short: vec![s(&t, c), s(" of ", DIM), s("usual", USUAL_C)],
            });
        }
        if d.rank > 0 && d.active >= 2 {
            if d.rank == 1 {
                v.push(seg(vec![s("your best day yet", HONEY)], vec![]));
            } else {
                v.push(seg(vec![s(&format!("{} best", ordinal(d.rank)), SEC)], vec![s(&format!(" of {} days", d.active), DIM)]));
            }
        }
        streak(&mut v);
    } else {
        let days = page::WIN_DAYS[wi];
        if win.prev > 0 {
            let (t, c) = progress(win.prev);
            v.push(Seg {
                long: [vec![s(&t, c), s(&format!(" of the {days} days before"), DIM)], detail(win.prev, win.prev_cost)].concat(),
                short: vec![s(&t, c), s(&format!(" of the {days} before"), DIM)],
            });
        }
        v.push(Seg {
            long: vec![s(&format!("{} of {days}", win.active), TX), s(" days with work", DIM)],
            short: vec![s(&format!("{}/{days}", win.active), TX), s(" days", DIM)],
        });
        streak(&mut v);
    }
    v
}

/// TODAY (or 7 / 30 DAYS): the headline, the split bar with the cache meter, its legend and the
/// day line, in `h` rows; today also gets the honey jar in the label column.
fn today(p: &mut Pen, inp: &Inputs, v: &mut View, x0: u16, y: u16, w: u16, h: u16) {
    let wi = v.win;
    let win = &inp.page.wins[wi];
    label(p, x0, y, ["TODAY", "7 DAYS", "30 DAYS"][wi], FAINT);
    // the window switch, right-aligned: today 7d 30d
    let names = [" today ", " 7d ", " 30d "];
    let sw: u16 = names.iter().map(|n| n.chars().count() as u16).sum();
    let mut sx = (x0 + w).saturating_sub(sw + 1);
    for (k, n) in names.iter().enumerate() {
        sx = if k == wi { p.put_bg(sx, y, n, BODY, mix(BG, BODY, 0.22), true) } else { p.put(sx, y, n, FAINT) };
    }
    let lab = x0 + LAB;
    let room = (x0 + w).saturating_sub(sw + 3);
    if inp.scanning && win.u.work() == 0 {
        let s = format!("reading agent logs… {} of {} files left", inp.pending, inp.files);
        p.put(lab, y, &fmt::trunc(&s, room.saturating_sub(lab) as usize), FAINT);
        return;
    }
    let narrow = w < 100;
    let cw = (x0 + w).saturating_sub(lab + 1);
    // headline: work tokens · total · ≈$ value · responses (numbers glide after a publish)
    let k = |n: &str| format!("tok.{wi}.{n}");
    let u = &win.u;
    let work = inp.g(&k("work"), u.work() as f64);
    let total = inp.g(&k("total"), (u.work() + u.cache_read) as f64);
    let cost = inp.g(&k("cost"), win.cost);
    let mut x = p.bold(lab, y, &fmt::count(work.round() as u64), TX);
    x = p.put(x, y, if narrow { " work" } else { " work tokens" }, DIM);
    let value = if !inp.show_cost {
        String::new()
    } else if win.cost > 0.0 {
        format!("≈{}{}", money(cost), if win.cost_unknown { "+" } else { "" })
    } else {
        "≈$ —".into()
    };
    let parts: Vec<Vec<(String, Rgb)>> = vec![
        if narrow { vec![] } else { vec![(format!("{} total", fmt::count(total.round() as u64)), SEC)] },
        if value.is_empty() { vec![] } else { vec![(value, HONEY), (" value".into(), DIM)] },
        if narrow { vec![] } else { vec![(format!("{} responses", fmt::count(win.n)), DIM)] },
    ];
    for runs in parts {
        if runs.is_empty() || x + 3 + runs_len(&runs) as u16 > room {
            continue;
        }
        x = p.put(x, y, " · ", FAINT);
        x = put_runs(p, x, y, &runs);
    }
    // the honey jar, under the label (today only)
    if wi == 0 && !v.lab_on {
        jar(p, inp, v, x0, y + 1, h.saturating_sub(1).min(5));
    }
    if h < 2 {
        return;
    }
    // which rows show what, by priority: the bar, the day line, then the rest
    let avail = (h - 1) as usize;
    let mut rows: Vec<u16> = vec![]; // 0 bar · 1 legend · 2 totals (narrow) · 3+ day line rows
    rows.push(0);
    let segs = day_segs(inp, wi, work, wi == 0 && inp.now < v.sealed_until);
    let day_rows = if narrow { avail.saturating_sub(1).min(3) } else { avail.saturating_sub(2).clamp(usize::from(avail >= 2), 2) };
    let laid = flow(&segs, cw as usize, day_rows);
    let used_day = laid.len();
    let mut left = avail - 1 - used_day.min(avail - 1);
    if narrow && left > 0 {
        rows.push(2);
        left -= 1;
    }
    if left > 0 {
        rows.push(1);
    }
    rows.sort();
    // bar (+ cache meter beside it when there is room)
    let mut yy = y + 1;
    let hit = inp.g(&k("hit"), win.hit() as f64) as f32;
    let saved = if wi == 0 { inp.page.day.saved } else { win.saved };
    for r in rows {
        match r {
            0 => {
                let meter = !narrow && cw >= 70;
                let bw = if meter { cw.saturating_sub(48).min(56) } else { cw.min(96) };
                let segs = [
                    (inp.g(&k("out"), u.output as f64) as f32, C_OUT),
                    (inp.g(&k("in"), u.input as f64) as f32, C_IN),
                    (inp.g(&k("write"), (u.cache_write_5m + u.cache_write_1h) as f64) as f32, C_WRITE),
                ];
                let tot: f32 = segs.iter().map(|s| s.0).sum();
                super::views::stacked(p, lab, yy, bw, &segs, tot, TRACK_C);
                if meter {
                    let mx = lab + bw + 3;
                    p.put(mx, yy, "cache", DIM);
                    gauge(p, mx + 6, yy, 10, hit, mix(BG, C_READ, 0.75), hex(0x262626));
                    let mut tx = p.put(mx + 17, yy, &format!("{:.1}% reused", hit * 100.0), C_READ);
                    if inp.show_cost && saved >= 0.005 && tx + 18 < x0 + w {
                        tx = p.put(tx, yy, " · ", FAINT);
                        p.put(tx, yy, &format!("saved ≈{}", money(inp.g(&k("saved"), saved))), mix(BG, C_READ, 0.8));
                    }
                }
            }
            1 => {
                let mut lx = lab;
                for (name, val, c) in [
                    ("out", u.output, C_OUT),
                    ("in", u.input, C_IN),
                    ("cache write", u.cache_write_5m + u.cache_write_1h, C_WRITE),
                    ("cache read", u.cache_read, C_READ),
                ] {
                    let item = format!("{name} {}", fmt::count(val));
                    if lx + item.chars().count() as u16 + 2 > x0 + w {
                        break;
                    }
                    p.cell(lx, yy, "■", c, BG);
                    lx = p.put(lx + 2, yy, &item, SEC) + 3;
                }
            }
            _ => {
                let mut tx = p.put(lab, yy, &format!("{} total", fmt::count(total.round() as u64)), SEC);
                tx = p.put(tx, yy, " · ", FAINT);
                tx = p.put(tx, yy, &format!("cache {:.0}%", hit * 100.0), C_READ);
                if inp.show_cost && saved >= 0.005 {
                    p.put(tx, yy, &format!(" · saved ≈{}", money(saved)), mix(BG, C_READ, 0.8));
                }
            }
        }
        yy += 1;
    }
    // the day line, under the rows above, a row apart from the bar and its legend when there
    // is a row to spare (easier to read than one block of text)
    let spare = (y + h).saturating_sub(yy + used_day as u16);
    let dy = if spare >= 1 && used_day > 0 && yy > y + 2 { yy + 1 } else { yy };
    for (r, row) in laid.iter().enumerate() {
        let mut x = lab;
        for (j, &(i, long)) in row.iter().enumerate() {
            if j > 0 {
                x = p.put(x, dy + r as u16, " · ", FAINT);
            }
            x = put_runs(p, x, dy + r as u16, if long { &segs[i].long } else { &segs[i].short });
        }
    }
}

// ------------------------------------------------------------------ the agent lab

/// Rows for the lab band (0: none): graphics terminals with the room for a bench beside the
/// flask, and the height to spare (12 rows, 9 in shorter windows).
fn lab_rows(w: u16, h: u16, inp: &Inputs) -> u16 {
    if !inp.graphics || !inp.any || w < lab::FLASK_COLS + lab::STATION_COLS {
        return 0;
    }
    match h {
        36.. => 12,
        28.. => 9,
        _ => 0,
    }
}

/// The agent's colour in the lab (its vial's band).
fn lab_accent(agent: &str) -> Rgb {
    match agent {
        "codex" => hex(0x3a9a8a),
        "gemini" => hex(0x6a7ae0),
        "chatgpt" => hex(0xB4A2F0),
        _ => hex(0xD97757),
    }
}

/// The live sessions as benches, in the order they started: working ones drip, one blocked on you
/// holds up a card, one whose turn is done plays (a gag chosen by its id) and naps after 5
/// minutes, an unknown one naps. A ChatGPT work chat's sundew has one idle: it dozes at its lectern
/// under a book.
fn lab_stations<'a>(inp: &Inputs<'a>) -> Vec<(lab::Station, &'a page::Live)> {
    let pg = inp.page;
    // the vials' brim glides too, so the others don't jump when the heaviest session comes or goes
    let most = inp.g("lab.most", pg.live.iter().map(|l| pg.sess[l.i].u.work()).max().unwrap_or(0).max(1) as f64 * 1.15);
    pg.live
        .iter()
        .map(|l| {
            let s = &pg.sess[l.i];
            let h = s.id.bytes().fold(0xcbf29ce484222325u64, |a, b| (a ^ b as u64).wrapping_mul(0x100000001b3));
            let since = if l.since > 0.0 { l.since } else { s.last };
            let kind = lab::kind_of(&s.agent);
            let act = match l.state {
                AgentState::Working => lab::Act::Work,
                AgentState::Waiting => lab::Act::Wait,
                _ if kind == lab::Kind::Sundew => lab::Act::Nap,
                // its turn done (or quiet: a log no longer tailed reads idle): it plays for 5
                // minutes, then naps
                AgentState::YourTurn | AgentState::Idle if inp.now - since < 300.0 => match h % 3 {
                    0 => lab::Act::Juggle,
                    1 => lab::Act::Plane,
                    _ => lab::Act::Cube,
                },
                _ => lab::Act::Nap,
            };
            let f = (inp.g(&format!("lab.f.{}", s.id), s.u.work() as f64) / most) as f32;
            let st = lab::Station {
                kind,
                accent: lab_accent(&s.agent),
                act,
                fill: if s.u.work() > 0 { f.max(0.06) } else { 0.0 },
                phase: (h % 1000) as f32 / 1000.0,
                from: act,
                since: 99.0,
                flow: 0.0,
                ctx: s.fill(),
                compactions: s.compactions,
            };
            (st, l)
        })
        .collect()
}

/// The lab band in its `rows`, then two rows of labels under it: each bench's session and what it
/// is doing, and the week's total under the shelf.
fn lab_band(p: &mut Pen, inp: &Inputs, v: &mut View, rows: u16) {
    let pg = inp.page;
    let d = &pg.day;
    let w = p.area.width;
    let mut all = lab_stations(inp);
    // when each session's act changed, so a change hops from the old spot to the new one
    v.lab_acts.retain(|id, _| all.iter().any(|(_, l)| pg.sess[l.i].id == *id));
    for (st, l) in all.iter_mut() {
        let id = &pg.sess[l.i].id;
        let e = v.lab_acts.entry(id.clone()).or_insert((st.act, st.act, inp.t - 99.0));
        if e.0 != st.act {
            *e = (st.act, e.0, inp.t);
        }
        st.from = e.1;
        st.since = (inp.t - e.2).max(0.0) as f32;
        // its gold packets: how far they have climbed, summed at the rate of the moment
        let f = v.lab_flow.entry(id.clone()).or_insert((0.0, inp.t));
        f.0 += lab::packet_speed(l.rate) * (inp.t - f.1).clamp(0.0, 0.5);
        f.1 = inp.t;
        st.flow = f.0;
    }
    v.lab_flow.retain(|id, _| all.iter().any(|(_, l)| pg.sess[l.i].id == *id));
    let n = all.len().max(2) as u16;
    let shelf = lab::stations_x(true) + n * lab::STATION_COLS <= w;
    let st0 = lab::stations_x(shelf);
    let benches = ((w - st0) / lab::STATION_COLS).max(1) as usize;
    // more sessions than benches: the last bench's labels make way for "+N more"
    let fit = if all.len() > benches { (benches - 1).max(1) } else { benches };
    let more = all.len().saturating_sub(fit);
    let shown = &all[..all.len().min(fit)];
    // the sessions' benches, then free benches (lamps off) to the band's end
    let mut st: Vec<lab::Station> = shown.iter().map(|(s, _)| s.clone()).collect();
    let free = lab::Station {
        kind: lab::Kind::Marigold,
        accent: FAINT,
        act: lab::Act::Empty,
        fill: 0.0,
        phase: 0.0,
        from: lab::Act::Empty,
        since: 99.0,
        flow: 0.0,
        ctx: None,
        compactions: 0,
    };
    // up to two free benches past the sessions' (lamps off); the hall runs on past them
    st.resize((st.len() + 2).min(benches).max(st.len()), free);
    // today's flask and the week's vials fill against one brim, the week's (twice your usual day,
    // or the week's biggest when that went past it), so the flask and today's vial agree and the
    // flask only nears the top on the week's biggest day
    let today = pg.wins[0].u.work();
    let most = d.week.iter().map(|t| t.work()).max().unwrap_or(0).max(today);
    let cap = inp.g("tok.wkcap", brim(d.usual, most));
    let flask = (inp.g("lab.flask", today as f64) / cap) as f32;
    let week = shelf.then(|| {
        // calendar order, Sunday first: today sits in its weekday's slot, and the slots after it
        // hold last week's days (the last seven days, each in its weekday's place)
        let now = (weekday(pg.today) + 1) % 7;
        let age = |s: usize| (now as i32 - s as i32).rem_euclid(7) as usize;
        let f = std::array::from_fn(|s| {
            let t = d.week[6 - age(s)].work();
            if t > 0 { ((t as f64 / cap) as f32).max(0.06) } else { 0.0 }
        });
        let best = (d.best > 0 && d.active >= 2 && (0..7).contains(&d.best_age)).then(|| (0..7).find(|&s| age(s) == d.best_age as usize).unwrap_or(now));
        lab::Week { fills: f, best, days: ['S', 'M', 'T', 'W', 'T', 'F', 'S'], today: now }
    });
    let k = if inp.hd { 2 } else { 1 };
    let bg = page_bg(p);
    let cv = &mut v.art.jar;
    (cv.pxc, cv.pyr, cv.density) = (2 * k, 4 * k, k);
    cv.resize(w as i32 * 2 * k, rows as i32 * 4 * k);
    lab::draw(cv, &lab::LabIn { stations: &st, flask, week, t: inp.t, k, bg, fade: p.fade }, &mut v.lab);
    let r = Rect { x: p.area.x, y: p.area.y, width: w, height: rows };
    cv.blit_text(p.buf, r, p.pal);
    v.art.jar_at = Some(r);
    v.lab_moves = lab::moves(&st);
    // the labels
    let ly = rows;
    if shelf {
        let sx = lab::FLASK_COLS + 1;
        let wk: u64 = d.week.iter().map(|t| t.work()).sum();
        let wc: f64 = d.week.iter().map(|t| t.cost).sum();
        p.put(sx, ly, "this week", FAINT);
        let tx = p.put(sx, ly + 1, &fmt::count(wk), SEC);
        if inp.show_cost && wc > 0.0 {
            p.put(tx, ly + 1, &format!(" ≈{}", money(wc)), mix(HONEY, BG, 0.2));
        }
    }
    if shown.is_empty() {
        p.put(st0 + 1, ly, "no agents running", FAINT);
    }
    for (i, (s, l)) in shown.iter().enumerate() {
        let x = st0 + i as u16 * lab::STATION_COLS + 1;
        let sess = &pg.sess[l.i];
        let mut tx = p.put(x, ly, "◆", state_col(l.state, l.rate));
        tx = p.put(tx, ly, &short_id(&sess.id), lab_accent(&sess.agent));
        let since = if l.since > 0.0 { l.since } else { sess.last };
        let (what, c) = match s.act {
            lab::Act::Work => (format!("{}/m", fmt::count(l.rate as u64)), HONEY),
            lab::Act::Wait => (format!("! {}", fmt::dur(inp.now - since)), bees::AMBER),
            _ => (format!("z {}", fmt::dur(inp.now - since)), FAINT),
        };
        p.put(tx + 1, ly, &what, c);
        p.put(x, ly + 1, &fmt::trunc(&sess.project, (lab::STATION_COLS - 2) as usize), DIM);
    }
    if more > 0 {
        let s = format!("+{more} more");
        p.put(w.saturating_sub(s.chars().count() as u16 + 1), ly + 1, &s, DIM);
    }
}

// ------------------------------------------------------------------ the honey jars

/// A jar's brim in work tokens: twice your usual day, or the biggest day it is compared with when
/// that went past it, with a little headroom. So a usual day fills a jar halfway, and the jar
/// only rescales on a big day.
fn brim(usual: u64, most: u64) -> f64 {
    (2 * usual).max(most).max(1) as f64 * 1.08
}

/// The reference mark: your usual day (leaf), as drawn in the jars and named in the day line.
const USUAL_C: Rgb = TIP;

/// Glass, honey and lid colours against the page background `bg`.
struct JarInk {
    bg: Rgb,
    glass: [Rgb; 3],
    inside: Rgb,
    /// the screw lid: its lit top, the band, the shade
    lid: [Rgb; 3],
}

fn ink(bg: Rgb, bright: bool, record: bool) -> JarInk {
    let k = if bright { 0.2 } else { 0.0 };
    JarInk {
        bg,
        glass: [mix(bg, SKYBLUE, 0.55 + k), mix(bg, SKYBLUE, 0.4 + k), mix(bg, SKYBLUE, 0.24 + k)],
        inside: mix(bg, SKYBLUE, 0.13 + k * 0.4),
        lid: if record { [PET2, BLUSH, hex(0x9E5A72)] } else { [mix(RUST, CREAM, 0.45), RUST, RUST_LO] },
    }
}

/// Bubbles in the big jar's honey: (column, rows above the base).
const BUBBLES: [(i32, i32); 5] = [(3, 2), (7, 3), (5, 5), (8, 7), (4, 9)];

/// A jar in scene pixels with its top-left at (x0, y0), `w` px wide (4, 6, 8 or 12) and `h`
/// tall: a ridged screw lid, narrower than the jar, on a glass neck; shoulders on the 8- and
/// 12-px jars; a glass body lit from the left (a glint on the big one) and a base, so it reads
/// as a jar from the lid down rather than a cap on a stalk.
/// Honey fills it to `f` (0..1) from the bottom; the surface row blends, so a gliding fill rises
/// smoothly instead of a pixel at a time, and the big jar's honey has bubbles. `marks`: levels
/// (0..1) drawn as solid lines across the glass, walls and all, like a measuring jug's
/// graduations; the first wins a shared row. `fade` dims it.
fn jar_px(cv: &mut Canvas, (x0, y0, w, h): (i32, i32, i32, i32), f: f32, ink: &JarInk, fade: f32, marks: &[(f32, Rgb)]) {
    let put = |cv: &mut Canvas, x: i32, y: i32, c: Rgb| cv.set(x0 + x, y0 + y, mix(ink.bg, c, fade));
    let soft = |c: Rgb| mix(c, ink.bg, 0.45);
    let [gl, gm, gd] = ink.glass;
    let [l_hi, l_band, l_lo] = ink.lid;
    let r = w - 1; // the right-most column
    let big = w >= 10;
    // the lid: its lit top face, then the band with grip ridges, the right end in shade
    let (top, band) = (0, 1..jar_body0(w) - 1);
    let (lx0, lx1) = (1, r - 1);
    for x in lx0 + i32::from(big)..=lx1 - i32::from(big) {
        let edge = x == lx0 + i32::from(big) || x == lx1 - i32::from(big);
        let c = if x >= lx1 - 1 { l_band } else { l_hi };
        put(cv, x, top, if edge && big { soft(c) } else { c });
    }
    for y in band.clone() {
        for x in lx0..=lx1 {
            let mut c = if (x - lx0) % 2 == 1 && w > 4 { mix(l_band, l_lo, 0.55) } else { l_band };
            if x >= lx1 - 1 || y == band.end - 1 && big {
                c = mix(c, l_lo, 0.5);
            }
            put(cv, x, y, c);
        }
    }
    // the glass neck under the lid
    let ny = band.end;
    let (nx0, nx1) = if w >= 8 { (2, r - 2) } else { (1, r - 1) };
    for x in nx0..=nx1 {
        let c = if nx1 - nx0 < 2 {
            gm
        } else if x == nx0 {
            soft(gl)
        } else if x == nx1 {
            soft(gd)
        } else {
            ink.inside
        };
        put(cv, x, ny, c);
    }
    // honey rows: the shoulder row (not the smallest jars) and the body
    let body0 = jar_body0(w);
    let base = h - 1;
    let n = base - body0; // rows that hold honey
    let level = f.clamp(0.0, 1.0) * n as f32;
    let amount_of = |i: i32| (level - (n - 1 - i) as f32).clamp(0.0, 1.0);
    // the honey's surface: the top row with any honey in it (it catches the light)
    let surface = (0..n).find(|&i| amount_of(i) > 0.0).unwrap_or(n);
    let mark_rows: Vec<(i32, Rgb)> = marks.iter().filter(|m| m.0 > 0.0).map(|&(q, c)| (mark_row(q, w, h), c)).collect();
    for i in 0..n {
        let y = body0 + i;
        let shoulder = (big || w == 8) && i == 0;
        let (lx, rx) = if shoulder { (1, r - 1) } else { (0, r) };
        put(cv, lx, y, if shoulder { soft(gl) } else { gl });
        put(cv, rx, y, if shoulder { soft(gd) } else { gd });
        let amount = amount_of(i);
        let mark = mark_rows.iter().find(|m| m.0 == y).map(|m| m.1);
        for x in lx + 1..rx {
            let mut c = if amount <= 0.0 {
                ink.inside
            } else {
                let honey = if i == surface { HONEY_TOP } else { mix(HONEY, HONEY_DEEP, ((i - surface) as f32 / n as f32 * 1.4).min(1.0)) };
                mix(ink.inside, honey, amount)
            };
            if big && amount >= 1.0 && i > surface + 1 && BUBBLES.contains(&(x, base - y)) {
                c = mix(c, HONEY_TOP, 0.55);
            }
            // roundness: the far side of the honey is darker, a streak of light on the near side
            if w > 4 && x == rx - 1 && amount > 0.0 {
                c = mix(c, HONEY_DEEP, 0.4);
            }
            if x == lx + 1 && !shoulder && i >= 1 && i < n - 1 {
                c = mix(c, WHT, if amount > 0.0 { 0.34 } else { 0.16 });
            }
            if big && x == lx + 2 && (2..4).contains(&i) {
                c = mix(c, WHT, 0.2);
            }
            if let Some(mc) = mark {
                c = mix(c, mc, if amount > 0.0 { 0.8 } else { 0.9 });
            }
            put(cv, x, y, c);
        }
        if let Some(mc) = mark {
            put(cv, lx, y, mix(gl, mc, 0.7));
            put(cv, rx, y, mix(gd, mc, 0.7));
        }
    }
    for x in 1..r {
        put(cv, x, base, if x == 1 || x == r - 1 { soft(gd) } else { gd });
    }
}

/// The first row of a `w`-px jar's body (under the lid and neck): honey fills from there down.
fn jar_body0(w: i32) -> i32 {
    if w >= 10 { 4 } else { 3 }
}

/// Where a mark at level `q` (0..1) falls in a jar `h` px tall and `w` wide.
fn mark_row(q: f32, w: i32, h: i32) -> i32 {
    let (base, n) = (h - 1, h - 1 - jar_body0(w));
    base - ((q.min(1.0) * n as f32).round() as i32).clamp(1, n)
}

/// The page background as drawn (the light theme maps it to paper).
fn page_bg(p: &Pen) -> Rgb {
    p.pal.ui(BG)
}

/// A jar as text cells: a lid row of `▄` (narrower than the glass when it is 4 wide), then glass cells with honey in eighths from the
/// bottom; up to two `marks` as a line just outside the glass, the first on the right and the
/// second on the left (`▔` `─` `▁` by where in the cell the level falls).
fn jar_cells(p: &mut Pen, (x, y, cols, rows): (u16, u16, u16, u16), f: f32, (bright, record): (bool, bool), marks: &[(f32, Rgb)]) {
    if rows < 2 {
        return;
    }
    // a lid narrower than the glass: half-blocks at its ends when there is room
    let ik = ink(BG, bright, record);
    for c in 0..cols {
        let sym = match c {
            0 if cols > 3 => "▗",
            c if c + 1 == cols && cols > 3 => "▖",
            _ => "▄",
        };
        p.cell(x + c, y, sym, if c + 2 >= cols && cols > 2 { ik.lid[2] } else { ik.lid[1] }, BG);
    }
    let glass = mix(BG, SKYBLUE, if bright { 0.3 } else { 0.18 });
    let lit = mix(glass, WHT, 0.12);
    let span = (rows - 1) as f32 * 8.0;
    let e = (f.clamp(0.0, 1.0) * span).round() as u16;
    let e = if f > 0.0 { e.max(1) } else { 0 };
    const E: [&str; 9] = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    for r in 0..rows - 1 {
        let yy = y + rows - 1 - r;
        let k = e.saturating_sub(r * 8).min(8) as usize;
        for c in 0..cols {
            p.cell(x + c, yy, E[k], if c + 1 == cols && cols > 2 { mix(HONEY, HONEY_DEEP, 0.4) } else { HONEY }, if c == 0 && cols > 2 { lit } else { glass });
        }
    }
    for (i, &(q, col)) in marks.iter().enumerate() {
        if q <= 0.0 {
            continue;
        }
        let m = ((q.min(1.0) * span).round() as u16).max(1); // eighths from the bottom
        let r = (m - 1) / 8;
        let sym = match m - r * 8 {
            6.. => "▔",
            3.. => "─",
            _ => "▁",
        };
        // the first mark right of the glass, the second left of it
        p.cell(if i == 0 { x + cols } else { x.saturating_sub(1) }, y + rows - 1 - r, sym, col, BG);
    }
}

// ------------------------------------------------------------------ HD (beta): the alchemy bench

/// Alchemical gold: shadow, mid, light, highlight.
use super::lab::GOLD;
const CORK: [Rgb; 4] = [hex(0x6B4A2B), hex(0x9A6E42), hex(0xC89A62), hex(0xE2C08E)];
/// the best day's cork: pink sealing wax
const WAX: [Rgb; 4] = [hex(0x9E5A72), hex(0xD9728E), hex(0xF09AB0), hex(0xFBD3DF)];
const RACK: [Rgb; 4] = [hex(0x3F2A19), hex(0x553A24), hex(0x7A5232), hex(0x9A6C44)];
/// HD outline ink, and the light's direction (from the top left), as the Sky Garden's sprites
const HD_INK: Rgb = hex(0x0C0F0A);
const HD_LIGHT: (f32, f32) = (-0.6, -0.8);

/// HD glass against the page background: the lit wall, the mid wall, the shaded wall, inside.
fn hd_glass(bg: Rgb, bright: bool) -> [Rgb; 4] {
    let k = if bright { 0.2 } else { 0.0 };
    [mix(bg, mix(SKYBLUE, WHT, 0.35), 0.75 + k), mix(bg, SKYBLUE, 0.45 + k), mix(bg, SKYBLUE, 0.26 + k), mix(bg, SKYBLUE, 0.11 + k * 0.4)]
}

/// A cork (or wax seal) `w` px wide over `rows` rows at (x0, y0): a lit top, the right end in
/// shade, its last row darker.
fn hd_cork(sp: &mut Spr, x0: i32, y0: i32, w: i32, rows: i32, c: &[Rgb; 4]) {
    for y in 0..rows {
        for x in 0..w {
            let mut t = if y == 0 && x < w - 2 {
                3
            } else if x < 3 {
                2
            } else {
                1
            };
            if y == rows - 1 {
                t -= 1;
            }
            sp.p((x0 + x) as f32, (y0 + y) as f32, c[t]);
        }
    }
}

/// The gold at a row: tone by where across the glass `u` (-1 left .. 1 right) falls, the surface
/// row catching the light; mixed into `inside` by how much of the row is filled.
fn hd_gold(inside: Rgb, u: f32, amount: f32, surface: bool, floor: bool) -> Rgb {
    let mut t = if u < -0.72 {
        3
    } else if u < -0.1 {
        2
    } else if u < 0.6 {
        1
    } else {
        0
    };
    if floor && t > 0 {
        t -= 1;
    }
    let g = if surface { mix(GOLD[t], GOLD[3], 0.5) } else { GOLD[t] };
    mix(inside, g, amount)
}

/// HD (beta): today's flask in a `cv` of 4×8 px cells, `h` px tall (36 or more: 4 px of air
/// under the TODAY label, then a cork, a glass lip and neck, and a round bulb), filled with gold
/// to `f` (0..1 by height: a usual day fills the bulb, bigger days climb the neck). `uq`: your
/// usual day, a leaf line across the glass with a tick outside it. Drawn as the Sky Garden's
/// sprites are: one outline round the silhouette, stepped light, glints after the outline.
fn hd_flask(cv: &mut Canvas, h: i32, f: f32, uq: f32, record: bool, bg: Rgb, fade: f32) {
    let top = if h >= 40 { 4 } else { 0 };
    let hh = h - top;
    let [gl, gm, gd, gin] = hd_glass(bg, false);
    let (cx, r) = (12.0f32, if hh >= 36 { 10.6f32 } else { 9.4 });
    let bot = hh - 2; // the last row inside the glass
    let cy = (bot + 1) as f32 - r + 0.3;
    let (n0, n1, ny0) = (9, 15, 5); // the neck's inside columns, its first row
    let span = bot - ny0;
    let level = (bot + 1) as f32 - f.clamp(0.0, 1.0) * (span + 1) as f32;
    let dist = |x: i32, y: i32| (x as f32 - cx).hypot(y as f32 + 0.5 - cy);
    let in_bulb = |x: i32, y: i32| dist(x, y) < r - 1.0 && y <= bot;
    let wall = |x: i32, y: i32| {
        let d = dist(x, y);
        d >= r - 1.0 && d < r + 0.05 && !((n0..=n1).contains(&x) && (y as f32) < cy - r + 2.0)
    };
    let in_neck = |x: i32, y: i32| (n0..=n1).contains(&x) && y >= ny0 && (y as f32) < cy && !wall(x, y) && !in_bulb(x, y);
    let usual = (uq > 0.0).then(|| (bot as f32 - uq.min(1.0) * span as f32).round() as i32);
    let (lx, ly) = HD_LIGHT;
    let mut sp = Spr::new();
    for y in 0..hh {
        for x in 0..cv.w {
            let c = if wall(x, y) {
                let (nx, ny) = ((x as f32 - cx) / r, (y as f32 + 0.5 - cy) / r);
                let d = -(nx * lx + ny * ly);
                if d > 0.35 {
                    gl
                } else if d > -0.3 {
                    gm
                } else {
                    gd
                }
            } else if in_bulb(x, y) || in_neck(x, y) {
                let amount = (y as f32 + 1.0 - level).clamp(0.0, 1.0);
                if amount > 0.0 {
                    let u = if in_bulb(x, y) {
                        let hw = ((r - 1.0).powi(2) - (y as f32 + 0.5 - cy).powi(2)).max(1.0).sqrt();
                        (x as f32 - cx) / hw
                    } else {
                        (x as f32 - (n0 + n1) as f32 / 2.0) / ((n1 - n0) as f32 / 2.0 + 0.5)
                    };
                    hd_gold(gin, u, amount, level.floor() as i32 == y, y >= bot - 1)
                } else {
                    gin
                }
            } else if (x == n0 - 1 || x == n1 + 1) && y >= ny0 && (y as f32) < cy {
                if x == n0 - 1 { gl } else { gd }
            } else {
                continue;
            };
            sp.p(x as f32, (y + top) as f32, c);
        }
    }
    // bubbles rising in the gold
    for (bx, by) in [(8, bot - 3), (14, bot - 6), (11, bot - 9), (16, bot - 2)] {
        if by as f32 > level + 1.0 && in_bulb(bx, by) {
            let c = sp.at(bx, by + top).unwrap_or(GOLD[1]);
            sp.p(bx as f32, (by + top) as f32, mix(c, GOLD[3], 0.6));
        }
    }
    // your usual day: a line across the glass and its walls
    let mut tick = None;
    if let Some(ur) = usual {
        let xs: Vec<i32> =
            (0..cv.w).filter(|&x| in_bulb(x, ur) || wall(x, ur) || in_neck(x, ur) || ((x == n0 - 1 || x == n1 + 1) && (ur as f32) < cy)).collect();
        for &x in &xs {
            let c = sp.at(x, ur + top).unwrap_or(gin);
            sp.p(x as f32, (ur + top) as f32, mix(c, USUAL_C, 0.85));
        }
        tick = xs.last().map(|&x| (x + 2, ur + top));
    }
    // the lip and the cork
    for x in n0 - 2..=n1 + 2 {
        sp.p(x as f32, (ny0 - 1 + top) as f32, if x <= n1 { gl } else { gm });
    }
    hd_cork(&mut sp, n0, top, n1 - n0 + 1, ny0 - 1, if record { &WAX } else { &CORK });
    sp.p((n0 - 1) as f32, top as f32, (if record { WAX } else { CORK })[2]);
    sp.p((n1 + 1) as f32, top as f32, (if record { WAX } else { CORK })[1]);
    sp.outline(lx, ly, HD_INK, 0.85, 0.55);
    // glints, after the outline
    let (gx, gy) = ((cx - r * 0.6) as i32, (cy - r * 0.45) as i32 + top);
    sp.over(gx as f32, gy as f32, mix(WHT, gl, 0.1));
    sp.over(gx as f32, (gy + 1) as f32, mix(WHT, gl, 0.5));
    sp.over((gx + 1) as f32, (gy - 1) as f32, mix(WHT, gl, 0.5));
    sp.over(n0 as f32, (ny0 + 1 + top) as f32, mix(WHT, gl, 0.5));
    sp.over(n0 as f32, (ny0 + 2 + top) as f32, mix(WHT, gl, 0.75));
    sp.blit(cv, None, fade);
    if let Some((tx, ty)) = tick {
        cv.set(tx, ty, mix(bg, USUAL_C, 0.95 * fade));
        cv.set(tx + 1, ty, mix(bg, USUAL_C, 0.55 * fade));
    }
}

/// One vial of the HD rack: its left wall at `x0`, filled to `f`, with your usual day's line at
/// `uq`; today's glass brighter, the best day's cork pink wax. `hh` is the rack's height.
#[allow(clippy::too_many_arguments)]
fn hd_vial(sp: &mut Spr, x0: i32, hh: i32, f: f32, uq: f32, bright: bool, record: bool, bg: Rgb) {
    let [gl, gm, gd, gin] = hd_glass(bg, bright);
    let (rail, bot) = (6, hh - 5);
    let top = rail + 3;
    let span = bot - top;
    let level = (bot + 1) as f32 - f.clamp(0.0, 1.0) * (span + 1) as f32;
    let usual = (uq > 0.0).then(|| (bot as f32 - uq.min(1.0) * span as f32).round() as i32);
    for y in 3..=bot + 1 {
        for x in x0..x0 + 8 {
            let side = x == x0 || x == x0 + 7;
            // a rounded bottom
            if (y == bot + 1 || y == bot) && side {
                continue;
            }
            let is_wall = side || y == bot + 1 || (y == bot && (x == x0 + 1 || x == x0 + 6));
            let mut c = if is_wall {
                if x <= x0 + 1 {
                    gl
                } else if x >= x0 + 6 {
                    gd
                } else {
                    gm
                }
            } else {
                let amount = if y >= top { (y as f32 + 1.0 - level).clamp(0.0, 1.0) } else { 0.0 };
                if amount > 0.0 { hd_gold(gin, ((x - x0) as f32 - 3.5) / 3.0, amount, level.floor() as i32 == y, false) } else { gin }
            };
            if usual == Some(y) {
                c = mix(c, USUAL_C, if is_wall { 0.7 } else { 0.85 });
            }
            sp.p(x as f32, y as f32, c);
        }
    }
    for x in x0 - 1..=x0 + 8 {
        sp.p(x as f32, 3.0, if x < x0 + 6 { gl } else { gm });
    }
    hd_cork(sp, x0 + 1, 0, 6, 3, if record { &WAX } else { &CORK });
}

/// HD (beta): the week as corked vials in a wooden test-tube rack across a `cv` of 4×8 px
/// cells: a front rail at the vials' necks, a base board, posts at the ends. `vials`: (left wall
/// x, fill, today, best day, fade).
fn hd_rack(cv: &mut Canvas, vials: &[(i32, f32, bool, bool, f32)], uq: f32, bg: Rgb, fade: f32) {
    let (w, hh) = (cv.w, cv.h);
    let (lx, ly) = HD_LIGHT;
    let mut rack = Spr::new();
    for x in 1..w - 1 {
        let end = x == 1 || x == w - 2;
        rack.p(x as f32, 6.0, if end { RACK[2] } else { RACK[3] });
        rack.p(x as f32, 7.0, RACK[2]);
        rack.p(x as f32, 8.0, RACK[0]);
        rack.p(x as f32, (hh - 2) as f32, if end { RACK[1] } else { RACK[2] });
        rack.p(x as f32, (hh - 1) as f32, RACK[0]);
    }
    for y in 9..hh - 2 {
        rack.p(2.0, y as f32, RACK[1]);
        rack.p((w - 3) as f32, y as f32, RACK[0]);
    }
    rack.outline(lx, ly, HD_INK, 0.85, 0.55);
    rack.blit(cv, None, fade);
    for &(x0, f, today, best, vf) in vials {
        let mut sp = Spr::new();
        hd_vial(&mut sp, x0, hh, f, uq, today, best, bg);
        sp.outline(lx, ly, HD_INK, 0.85, 0.55);
        sp.over((x0 + 1) as f32, 10.0, mix(WHT, bg, 0.25));
        sp.over((x0 + 1) as f32, 11.0, mix(WHT, bg, 0.55));
        sp.blit(cv, None, fade * vf);
    }
    // the rail runs in front of the vials' necks
    let mut front = Spr::new();
    for x in 1..w - 1 {
        let end = x == 1 || x == w - 2;
        front.p(x as f32, 6.0, if end { RACK[2] } else { RACK[3] });
        front.p(x as f32, 7.0, RACK[2]);
        front.p(x as f32, 8.0, RACK[0]);
    }
    front.blit(cv, None, fade);
}

/// Today's jar in the label column, `rows` tall under the TODAY label. A usual day fills it
/// halfway (see `brim`); a leaf line across the glass marks your usual day, like the shelf's.
/// A pink lid: today is your best day yet.
fn jar(p: &mut Pen, inp: &Inputs, v: &mut View, x0: u16, y: u16, rows: u16) {
    let pg = inp.page;
    let d = &pg.day;
    if rows < 2 {
        return;
    }
    let today = pg.wins[0].u.work();
    let cap = inp.g("tok.jarcap", brim(d.usual, today));
    let f = (inp.g("tok.jarw", today as f64) / cap) as f32;
    let f = if today > 0 { f.max(0.04) } else { f };
    let q = |v: u64| (v as f64 / cap) as f32;
    let record = d.rank == 1 && d.active >= 2;
    if inp.graphics && inp.hd && rows >= 4 {
        // HD (beta): the flask at 4×8 px a cell, in the same 7 cells
        let bg = page_bg(p);
        let cols = 7u16;
        let cv = &mut v.art.jar;
        (cv.pxc, cv.pyr, cv.density) = (4, 8, 2);
        cv.resize(cols as i32 * 4, rows as i32 * 8);
        cv.px.fill(bg);
        hd_flask(cv, rows as i32 * 8, f, q(d.usual), record, bg, p.fade);
        let r = Rect { x: p.area.x + x0 + 2, y: p.area.y + y, width: cols, height: rows };
        cv.blit_text(p.buf, r, p.pal);
        v.art.jar_at = Some(r);
    } else if inp.graphics {
        let bg = page_bg(p);
        let marks = [(q(d.usual), mix(bg, USUAL_C, 0.9))];
        let w = match rows {
            4.. => 12,
            3 => 8,
            _ => 6,
        };
        let h = rows as i32 * 4;
        let cols = (w as u16 + 2) / 2; // the jar and its ticks
        let cv = &mut v.art.jar;
        (cv.pxc, cv.pyr, cv.density) = (2, 4, 1);
        cv.resize(cols as i32 * 2, h);
        for px in cv.px.iter_mut() {
            *px = bg;
        }
        // a little air under the TODAY label when the jar is tall enough to spare it
        let top = if rows >= 5 { 2 } else { 0 };
        jar_px(cv, (0, top, w, h - top), f, &ink(bg, false, record), p.fade, &marks);
        // a tick just outside the glass, carrying the mark
        for &(lv, col) in &marks {
            if lv > 0.0 {
                let yy = top + mark_row(lv, w, h - top);
                cv.set(w, yy, mix(bg, col, p.fade));
                cv.set(w + 1, yy, mix(bg, col, p.fade * 0.5));
            }
        }
        let r = Rect { x: p.area.x + x0 + 2, y: p.area.y + y, width: cols, height: rows };
        cv.blit_text(p.buf, r, p.pal);
        v.art.jar_at = Some(r);
    } else {
        let marks = [(q(d.usual), USUAL_C)];
        jar_cells(p, (x0 + 3, y, 4, rows), f, (false, record), &marks);
    }
}

/// Day initial (Monday first) of local day index `day` (1970-01-01 was a Thursday).
fn weekday(day: i32) -> usize {
    (day + 3).rem_euclid(7) as usize
}

/// The week: seven jars on a shelf (today on the right, brighter), each day's honey against the
/// same brim (a usual day fills one halfway; see `brim`), and your usual day as a leaf line
/// across the shelf. The day's initial under each jar; today's tokens over its jar, and the
/// week's biggest day over its own; the best day remembered has a pink lid. Above them the
/// week's total and ≈$, and what the line is. `rows`: the space (≥ 4). The jars glide one place
/// left at midnight.
fn shelf(p: &mut Pen, inp: &Inputs, v: &mut View, x: u16, y: u16, w: u16, rows: u16) {
    let pg = inp.page;
    let d = &pg.day;
    if rows < 4 || w < 21 {
        return;
    }
    let s: u16 = if w >= 29 { 4 } else { 3 }; // cells a jar takes
    let jr: u16 = if rows >= 7 { 4 } else { 3 }; // the jars' rows (the plank in the last)
    let jy = y + rows - 1 - jr; // jars' top row (the initials sit on the row under them)
    let most = d.week.iter().map(|t| t.work()).max().unwrap_or(0);
    let cap = inp.g("tok.wkcap", brim(d.usual, most));
    let uq = (d.usual as f64 / cap) as f32;
    if jy > y {
        // the week's total, two rows clear above the jars when there is room (the values sit
        // between)
        let ty = if jy >= y + 3 { jy - 3 } else { jy.saturating_sub(2).max(y) };
        let wk: u64 = d.week.iter().map(|t| t.work()).sum();
        let wc: f64 = d.week.iter().map(|t| t.cost).sum();
        let mut tx = p.put(x, ty, "this week ", FAINT);
        tx = p.put(tx, ty, &fmt::count(wk), SEC);
        if inp.show_cost && wc > 0.0 {
            tx = p.put(tx, ty, &format!(" ≈{}", money(wc)), mix(HONEY, BG, 0.2));
        }
        let usual = format!("usual {}", fmt::count(d.usual));
        if inp.graphics && d.usual > 0 && tx + 5 + usual.chars().count() as u16 <= x + w {
            tx = p.put(tx, ty, " · ", FAINT);
            tx = p.put(tx, ty, "─ ", USUAL_C);
            p.put(tx, ty, &usual, DIM);
        }
    }
    const DAYS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
    // ages 7..0: the oldest slides out to the left at midnight
    let jars: Vec<(i32, f32, f32)> = (0..8)
        .rev()
        .map(|age| {
            let day = pg.today - age;
            let work = if age < 7 { d.week[6 - age as usize].work() as f64 } else { 0.0 };
            let slot = inp.g(&format!("tok.wk.{day}"), (6 - age) as f64) as f32;
            let f = (inp.g(&format!("tok.wkf.{day}"), work) / cap) as f32;
            (age, slot, if work > 0.0 { f.max(0.06) } else { f })
        })
        .collect();
    let mid = if s == 4 { 2 } else { u16::from(inp.graphics) }; // a jar's middle cell
    if inp.graphics && inp.hd {
        // HD (beta): corked vials in a test-tube rack, at 4×8 px a cell
        let cv = &mut v.art.shelf;
        let sp = s as i32 * 4; // px a slot
        (cv.pxc, cv.pyr, cv.density) = (4, 8, 2);
        cv.resize(7 * sp, jr as i32 * 8);
        let bg = page_bg(p);
        cv.px.fill(bg);
        let vials: Vec<(i32, f32, bool, bool, f32)> = jars
            .iter()
            .filter(|j| j.1 >= -0.95)
            .map(|&(age, slot, f)| {
                let best = age == d.best_age && d.best > 0 && d.active >= 2;
                ((slot * sp as f32).round() as i32 + (sp - 8) / 2, f, age == 0, best, (1.0 + slot.min(0.0)).clamp(0.0, 1.0))
            })
            .collect();
        hd_rack(cv, &vials, uq, bg, p.fade);
        let r = Rect { x: p.area.x + x, y: p.area.y + jy, width: 7 * s, height: jr };
        cv.blit_text(p.buf, r, p.pal);
        v.art.shelf_at = Some(r);
    } else if inp.graphics {
        let cv = &mut v.art.shelf;
        let (cw, ch) = (7 * s as i32 * 2, jr as i32 * 4);
        let (jw, off, jh) = if s == 4 { (6, 2, ch - 2) } else { (4, 1, ch - 2) };
        (cv.pxc, cv.pyr, cv.density) = (2, 4, 1);
        cv.resize(cw, ch);
        let bg = page_bg(p);
        for px in cv.px.iter_mut() {
            *px = bg;
        }
        // your usual day: a line through each jar's glass at the same height
        let ucol = mix(bg, USUAL_C, 0.85);
        for &(age, slot, f) in &jars {
            if slot < -0.95 {
                continue;
            }
            let record = age == d.best_age && d.best > 0 && d.active >= 2;
            let ik = ink(bg, age == 0, record);
            // leaving at the left edge: fade with the distance travelled past it
            let fade = p.fade * (1.0 + slot.min(0.0)).clamp(0.0, 1.0);
            jar_px(cv, ((slot * s as f32 * 2.0).round() as i32 + off, 0, jw, jh), f, &ik, fade, &[(uq, ucol)]);
        }
        for xx in 0..cw {
            let end = xx == 0 || xx == cw - 1;
            cv.set(xx, jh, mix(bg, if end { mix(WOOD, bg, 0.5) } else { WOOD }, p.fade));
            cv.set(xx, jh + 1, mix(bg, if end { mix(WOOD_LO, bg, 0.5) } else { WOOD_LO }, p.fade));
        }
        let r = Rect { x: p.area.x + x, y: p.area.y + jy, width: 7 * s, height: jr };
        cv.blit_text(p.buf, r, p.pal);
        v.art.shelf_at = Some(r);
    } else {
        for &(age, slot, f) in &jars {
            let c = (slot * s as f32).round();
            if c < 0.0 {
                continue;
            }
            let record = age == d.best_age && d.best > 0 && d.active >= 2;
            let (jx, cols) = if s == 4 { (c as u16 + 1, 3) } else { (c as u16, 2) };
            jar_cells(p, (x + jx, jy, cols, jr), f, (age == 0, record), &[]);
        }
    }
    for &(age, slot, _) in &jars {
        let c = (slot * s as f32).round();
        if c >= 0.0 && age < 7 {
            p.put(x + c as u16 + mid, jy + jr, DAYS[weekday(pg.today - age)], if age == 0 { TX } else { FAINT });
        }
    }
    // how much: today's tokens over its jar, and the week's biggest day over its own
    if s == 4 && jy > y + 1 {
        let at = |age: i32| x + (6 - age) as u16 * s + mid;
        let ly = jy - 1;
        let today = d.week[6].work();
        let mut taken: Option<(u16, u16)> = None;
        if today > 0 {
            let t = fmt::count(today);
            let n = t.chars().count() as u16;
            let lx = (at(0) + 1).saturating_sub(n.div_ceil(2)).min(x + 7 * s - n);
            p.put(lx, ly, &t, TX);
            taken = Some((lx, lx + n));
        }
        if let Some(age) = (1..7).max_by_key(|&a| d.week[6 - a as usize].work()) {
            let wv = d.week[6 - age as usize].work();
            if wv > today && wv > 0 {
                let t = fmt::count(wv);
                let n = t.chars().count() as u16;
                let lx = (at(age) + 1).saturating_sub(n.div_ceil(2)).max(x);
                if taken.is_none_or(|(a, _)| lx + n < a) {
                    p.put(lx, ly, &t, mix(HONEY, BG, 0.2));
                }
            }
        }
    }
}

// ------------------------------------------------------------------ the year garden

/// (year, month 1..12) of local day index `day`.
fn civil(day: i32) -> (i32, u32) {
    let z = day as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((yoe + era * 400 + i64::from(m <= 2)) as i32, m)
}

/// Growth stages of a day in the year garden, least to most, then the bloom of the top days.
const GROW: [Rgb; 5] = [hex(0x5A4330), STEM, LEAF, TIP, PET];
const GROW_NAMES: [&str; 5] = ["seed", "sprout", "leaf", "lush", "bloom"];

/// The year as a garden plot: a column per week (Monday on top), a square per day (half a cell,
/// like the heatmap). A day grows seed → sprout → leaf → lush by where it ranks among your active
/// days; the top 5% bloom; today is honey. Days before rootop's memory are bare. Month names
/// above; the legend and your streak below when there is room.
fn year(p: &mut Pen, inp: &Inputs, x: u16, y: u16, w: u16, rows: u16) {
    let pg = inp.page;
    let d = &pg.day;
    if rows < 4 || w < 12 || d.year.is_empty() {
        return;
    }
    let weeks = (w as usize).min(53);
    let gy = if rows >= 5 { y + 1 } else { y };
    let light = p.pal.light;
    let paper = if light { hex(0xF4F6EF) } else { BG };
    let none = if light { mix(paper, hex(0xDCE3D2), 0.5) } else { mix(BG, FAINT, 0.16) };
    // stage thresholds: quartiles of the active days shown
    let today_pos = (weeks - 1) * 7 + weekday(pg.today);
    let shown: Vec<u64> = d.year.iter().rev().take(today_pos + 1).filter_map(|v| *v).filter(|v| *v > 0).collect();
    let mut sorted = shown.clone();
    sorted.sort_unstable();
    let q = |f: f64| sorted.get(((sorted.len() as f64 - 1.0) * f).round() as usize).copied().unwrap_or(u64::MAX);
    let (q1, q2, q3, bloom) = (q(0.25), q(0.5), q(0.75), q(0.95));
    let before = mix(paper, FAINT, 0.07);
    let colour = |age: usize| -> Rgb {
        match d.year.get(d.year.len().wrapping_sub(1 + age)).copied().flatten() {
            None => before,
            Some(0) => none,
            Some(_) if age == 0 => HONEY,
            Some(v) if v >= bloom && sorted.len() >= 20 => GROW[4],
            Some(v) if v >= q3 => GROW[3],
            Some(v) if v >= q2 => GROW[2],
            Some(v) if v >= q1 => GROW[1],
            Some(_) => GROW[0],
        }
    };
    for c in 0..weeks {
        for r in 0..4usize {
            let px = |k: usize| -> Rgb {
                let pos = c * 7 + k;
                if k >= 7 || pos > today_pos {
                    return paper;
                }
                colour(today_pos - pos)
            };
            raw_cell(p, x + c as u16, gy + r as u16, "▀", px(2 * r), px(2 * r + 1));
        }
    }
    // month names over the column where each month's first Monday falls
    if rows >= 5 {
        let mut last: i32 = -9;
        let mut prev_m = 0;
        for c in 0..weeks {
            let age = today_pos as i32 - (c * 7) as i32;
            let (_, m) = civil(pg.today - age);
            if m != prev_m && c > 0 && c as i32 - last >= 5 && c + 3 <= weeks {
                p.put(x + c as u16, y, ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m as usize - 1], FAINT);
                last = c as i32;
            }
            prev_m = m;
        }
    }
    // legend, then the streak and your best day
    let mut ly = gy + 4;
    if rows >= 6 {
        let mut lx = x;
        for (name, col) in GROW_NAMES.iter().zip(GROW) {
            if lx + name.len() as u16 + 3 > x + w {
                break;
            }
            p.cell(lx, ly, "■", col, BG);
            lx = p.put(lx + 2, ly, name, FAINT) + 2;
        }
        ly += 1;
    }
    if rows >= 7 && ly < y + rows {
        let mut runs = vec![(format!("✿ {} days in a row", d.streak), PET), (" · ".into(), FAINT), (format!("{} days grown", d.active), DIM)];
        if d.best > 0 {
            runs.push((" · ".into(), FAINT));
            runs.push((format!("best {}", fmt::count(d.best)), DIM));
            if inp.show_cost && d.best_cost > 0.0 {
                runs.push((format!(" ≈{}", money(d.best_cost)), DIM));
            }
        }
        if runs_len(&runs) as u16 <= w {
            put_runs(p, x, ly, &runs);
        }
    }
}

fn now_block(p: &mut Pen, inp: &Inputs, v: &View, x0: u16, y: u16, w: u16, h: u16) -> Vec<String> {
    let pg = inp.page;
    let hot = pg.live.iter().any(|l| l.rate > 0.0);
    label(p, x0, y, "NOW", if hot { HONEY } else { FAINT });
    let lab = x0 + LAB;
    let cw = (x0 + w).saturating_sub(lab + 1);
    if pg.live.is_empty() {
        let last = pg.sess.iter().map(|s| s.last).fold(0.0, f64::max);
        let s = if last > 0.0 { format!("no agent is working · the last one stopped {} ago", fmt::dur(inp.now - last)) } else { "no agent is working".into() };
        p.put(lab, y, &fmt::trunc(&s, cw as usize), FAINT);
        return vec![];
    }
    // which to show: the hottest when there are more than rows, in the order they started
    let rows = h as usize;
    let more = pg.live.len() > rows;
    // the last row says how many more; with a single row that is all it shows
    let k = if more { rows.saturating_sub(1) } else { rows };
    // rows keep their sessions: one already shown stays unless another burns twice as fast
    let score = |i: usize| {
        let l = &pg.live[i];
        let shown = v.shown_now.iter().any(|id| *id == pg.sess[l.i].id);
        (l.rate + 1.0) * if shown { 2.0 } else { 1.0 }
    };
    let mut pick: Vec<usize> = (0..pg.live.len()).collect();
    pick.sort_by(|a, b| score(*b).total_cmp(&score(*a)));
    pick.truncate(k);
    pick.sort();
    let top_rate = pg.live.iter().map(|l| l.rate).fold(0.0, f32::max);
    #[derive(Clone, Copy, PartialEq)]
    enum C {
        Id,
        Proj,
        Model,
        Spark,
        Rate,
        Ctx,
        Pct,
        State,
    }
    let spark_w: u16 = if cw >= 100 { 20 } else { 10 };
    let cols = fit(
        cw,
        &[(C::Id, 7, 0), (C::Proj, 12, 4), (C::Model, 11, 6), (C::Spark, spark_w, 3), (C::Rate, 9, 0), (C::Ctx, 8, 2), (C::Pct, 4, 1), (C::State, 12, 5)],
        2,
    );
    let mut ids = vec![];
    for (row, &li) in pick.iter().enumerate() {
        let l = &pg.live[li];
        let s = &pg.sess[l.i];
        let yy = y + row as u16;
        let sel = v.sel.as_ref().is_some_and(|(lst, id)| *lst == List::Now && *id == s.id);
        if sel {
            for xx in lab.saturating_sub(1)..x0 + w {
                p.cell(xx, yy, " ", TX, SEL_BG);
            }
        }
        let bg = if sel { SEL_BG } else { BG };
        for &(c, cx, cwid) in &cols {
            let x = lab + cx;
            match c {
                C::Id => {
                    p.put_bg(x, yy, "◆", state_col(l.state, l.rate), bg, false);
                    p.put_bg(x + 1, yy, &short_id(&s.id), PRO, bg, false);
                }
                C::Proj => {
                    p.put_bg(x, yy, &format!("{:<w$}", fmt::trunc(&s.project, cwid as usize), w = cwid as usize), SEC, bg, false);
                }
                C::Model => {
                    p.put_bg(x, yy, &format!("{:<w$}", fmt::trunc(&s.model, cwid as usize), w = cwid as usize), DIM, bg, false);
                }
                C::Spark => {
                    let hi = l.spark.iter().cloned().fold(top_rate.max(1.0), f32::max);
                    let sp = spark(&resample(&l.spark, cwid as usize), hi);
                    p.put_bg(x, yy, &sp, mix(BG, HONEY, 0.75), bg, false);
                }
                C::Rate => {
                    let hottest = l.rate > 0.0 && l.rate >= top_rate;
                    p.put_bg(x, yy, &rate(l.rate), if hottest { HONEY } else { SEC }, bg, hottest);
                }
                C::Ctx => match s.fill() {
                    Some(f) => gauge(p, x, yy, cwid, f, fill_col(f), mix(BG, TRACK_C, 0.55)),
                    None => {
                        p.put_bg(x, yy, &format!("{:>w$}", fmt::count(s.ctx), w = cwid as usize), DIM, bg, false);
                    }
                },
                C::Pct => {
                    if let Some(f) = s.fill() {
                        p.put_bg(x, yy, &pct(f), fill_col(f), bg, false);
                    }
                }
                C::State => {
                    let st = match l.state {
                        AgentState::Waiting => format!("waiting {}", fmt::dur(inp.now - l.since)),
                        AgentState::YourTurn => "your turn".into(),
                        _ if s.compactions > 0 => format!("compacted {}×", s.compactions),
                        _ => String::new(),
                    };
                    let c = if l.state == AgentState::Working || l.state == AgentState::Idle { FAINT } else { state_col(l.state, l.rate) };
                    p.put_bg(x, yy, &fmt::trunc(&st, cwid as usize), c, bg, false);
                }
            }
        }
        ids.push(s.id.clone());
    }
    if more {
        let n = pg.live.len() - pick.len();
        let s = if pick.is_empty() { format!("{n} working") } else { format!("+{n} more working") };
        p.put(lab, y + h - 1, &s, FAINT);
    }
    ids
}

fn split(p: &mut Pen, inp: &Inputs, wi: usize, x0: u16, y: u16, w: u16, h: u16) {
    let win = &inp.page.wins[wi];
    let lab = x0 + LAB;
    // a short bar, so the names beside it get the room
    let bw: u16 = match w {
        160.. => 20,
        100.. => 16,
        _ => 10,
    };
    let rows = [("PROJECTS", &win.projects, 0usize), ("AGENTS", &win.agents, 1), ("MODELS", &win.models, 2)];
    for (r, (name, items, kind)) in rows.iter().enumerate().take(h as usize) {
        let yy = y + r as u16;
        label(p, x0, yy, name, FAINT);
        let tot: u64 = items.iter().map(|i| i.1).sum();
        let col = |k: usize, n: &str| match kind {
            0 => PROJ_COLS[k % 4],
            1 => tree::agent_tint(n),
            _ => [SEC, DIM, hex(0x8a8a80), hex(0x6f6e68)][k.min(3)],
        };
        let segs: Vec<(u64, Rgb)> = items
            .iter()
            .take(4)
            .enumerate()
            .map(|(k, i)| (i.1, col(k, &i.0)))
            .chain(std::iter::once((items.iter().skip(4).map(|i| i.1).sum(), TRACK_C)))
            .collect();
        seg_bar(p, lab, yy, bw, &segs);
        let mut x = lab + bw + 2;
        let shown: Vec<&(String, u64)> = items.iter().take_while(|i| i.1 as f32 / tot.max(1) as f32 >= 0.005).collect();
        for (k, (n, val)) in shown.iter().enumerate() {
            let f = *val as f32 / tot.max(1) as f32;
            // each share with its ≈$ value (when values are on and the name has a price); a long
            // name is trimmed, and when the rest don't fit the row ends with how many are left
            let usd = win.value[*kind].get(n).copied().filter(|_| inp.show_cost);
            let money_s = usd.map(|c| money(inp.g(&format!("tok.{wi}.v{kind}.{n}"), c))).unwrap_or_default();
            let name = fmt::trunc(n, 18);
            let item = format!("{name} {:.0}% {money_s}", f * 100.0);
            let left = shown.len() - k - 1;
            let tail = if left > 0 { format!("+{left} more").chars().count() as u16 + 2 } else { 0 };
            if x + item.trim_end().chars().count() as u16 + tail > x0 + w {
                p.put(x, yy, &format!("+{} more", shown.len() - k), FAINT);
                break;
            }
            x = p.put(x, yy, &name, col(k, n)) + 1;
            x = p.put(x, yy, &format!("{:.0}%", f * 100.0), TX);
            if !money_s.is_empty() {
                x = p.put(x + 1, yy, &money_s, mix(HONEY, BG, 0.2));
            }
            x += 2;
        }
        if items.is_empty() {
            p.put(lab + bw + 2, yy, "—", FAINT);
        }
    }
}

/// Hour-of-day × day heatmap: x = hour, half-block rows = days (today at the bottom). With
/// `beside`, the per-day trend sits to its right when there is room.
#[allow(clippy::too_many_arguments)]
fn when(p: &mut Pen, inp: &Inputs, v: &mut View, x0: u16, y: u16, w: u16, h: u16, beside: bool) {
    let pg = inp.page;
    label(p, x0, y, "WHEN", FAINT);
    let lab = x0 + LAB;
    let hr = h.saturating_sub(1).max(1);
    let days = ((hr * 2) as usize).min(pg.hours.len());
    let avail = w.saturating_sub(LAB + 1);
    let extra = if beside { 40 } else { 0 };
    let cw: u16 = if avail >= 24 * 3 + extra {
        3
    } else if avail >= 24 * 2 + extra {
        2
    } else {
        1
    };
    let hours = &pg.hours[pg.hours.len() - days..];
    let hi = hours.iter().flat_map(|d| d.iter()).cloned().max().unwrap_or(0).max(1) as f32;
    let hour_now = pg.hour;
    for r in 0..hr {
        // pixel rows 2r (top) and 2r + 1 (bottom); the last pixel is today
        let px = |k: i32| -> Option<&[u64; 24]> {
            let i = k - (2 * hr as i32 - days as i32);
            (i >= 0).then(|| &hours[i as usize])
        };
        let (top, bot) = (px(2 * r as i32), px(2 * r as i32 + 1));
        let (light, tc) = (p.pal.light, p.pal.truecolor);
        let empty = if light { hex(0xF4F6EF) } else { BG };
        for hh in 0..24usize {
            let c = |d: Option<&[u64; 24]>| d.map(|d| heat(d[hh] as f32 / hi, light, tc)).unwrap_or(empty);
            for k in 0..cw {
                raw_cell(p, lab + hh as u16 * cw + k, y + r, "▀", c(top), c(bot));
            }
        }
    }
    if hr >= 2 {
        p.right(lab - 1, y + hr - 1, "today", DIM);
    }
    // hour axis, and where now is
    let ay = y + hr;
    let mark = lab + hour_now as u16 * cw + (cw - 1) / 2;
    for t in [0u16, 6, 12, 18] {
        let (tx, n) = (lab + t * cw, t.to_string().len() as u16);
        if mark + 1 < tx || mark > tx + n {
            p.put(tx, ay, &t.to_string(), FAINT);
        }
    }
    p.cell(mark, ay, "▲", HONEY, BG);
    if hr >= 4 {
        p.right(lab - 1, y + 1, &format!("{days}d"), FAINT);
    }
    if beside {
        // beside the heatmap: the week's jars (today), the per-day trend (7 days) or the year
        // (30 days), clear of the right edge
        let mut dx = lab + 24 * cw + 4;
        if v.win == 0 && (x0 + w).saturating_sub(dx + 2) < 21 {
            dx -= 1; // the shelf is 21 cells: a 3-cell gap from the heatmap rather than none
        }
        let room = (x0 + w).saturating_sub(dx + 2);
        match v.win {
            0 if !v.lab_on => shelf(p, inp, v, dx, y, room, hr + 1),
            1 if dx + 12 < x0 + w => daily(p, inp, dx - LAB, y, (x0 + w).saturating_sub(dx - LAB), h, false),
            2 => year(p, inp, dx, y, room, hr + 1),
            _ => {}
        }
    }
}

/// Work tokens per day over the last 30 days (today in honey).
fn daily(p: &mut Pen, inp: &Inputs, x0: u16, y: u16, w: u16, h: u16, labelled: bool) {
    let pg = inp.page;
    let lab = x0 + LAB;
    if labelled {
        label(p, x0, y, "PER DAY", FAINT);
    }
    let hr = h.saturating_sub(1).max(1);
    let avail = (x0 + w).saturating_sub(lab + 7);
    let n = pg.daily.len();
    let dw: u16 = if avail as usize >= n * 3 {
        3
    } else if avail as usize >= n * 2 {
        2
    } else {
        1
    };
    let shown = (avail / dw).min(n as u16) as usize;
    let vals: Vec<f32> = pg.daily[n - shown..].iter().map(|v| *v as f32).collect();
    let hi = vals.iter().cloned().fold(1.0, f32::max);
    let wide: Vec<f32> = vals.iter().flat_map(|v| std::iter::repeat_n(*v, dw as usize)).collect();
    let last = wide.len().saturating_sub(dw as usize);
    let dim = honey_dim(p.pal.truecolor);
    let cols = |i: usize| if i >= last { HONEY } else { dim };
    // a gap between days when bars are wide
    let wide: Vec<f32> = wide.iter().enumerate().map(|(i, v)| if dw >= 3 && i % dw as usize == dw as usize - 1 { 0.0 } else { *v }).collect();
    vbars(p, lab, y, hr, &wide, hi, &cols);
    p.put(lab + wide.len() as u16 + 1, y, &fmt::count(hi as u64), FAINT);
    let ay = y + hr;
    p.put(lab, ay, &format!("{shown}d"), FAINT);
    p.right(lab + wide.len() as u16, ay, "today", FAINT);
}

/// The heaviest sessions of the window.
fn sessions(p: &mut Pen, inp: &Inputs, v: &mut View, x0: u16, y: u16, w: u16, h: u16) {
    let pg = inp.page;
    let win = &pg.wins[v.win];
    label(p, x0, y, "SESSIONS", FAINT);
    let lab = x0 + LAB;
    let cw = (x0 + w).saturating_sub(lab + 1);
    #[derive(Clone, Copy, PartialEq)]
    enum C {
        Id,
        Proj,
        Model,
        Last,
        Active,
        Work,
        Bar,
        Cache,
        Peak,
        Cost,
        Runs,
    }
    let proj_w = if cw >= 110 {
        20
    } else if cw >= 100 {
        16
    } else {
        12
    };
    let mut spec = vec![
        (C::Id, 7, 0),
        (C::Proj, proj_w, 5),
        (C::Model, 11, 7),
        (C::Last, 5, 6),
        (C::Active, 6, 3),
        (C::Work, 5, 0),
        (C::Bar, 10, 8),
        (C::Cache, 5, 2),
        (C::Peak, 9, 4),
    ];
    if inp.show_cost {
        spec.push((C::Cost, 8, 1));
    }
    spec.push((C::Runs, 8, 2));
    let cols = fit(cw, &spec, 2);
    let head = |c: C| match c {
        C::Id => "session",
        C::Proj => "project",
        C::Model => "model",
        C::Last => " last",
        C::Active => "  span",
        C::Work => " work",
        C::Bar => "",
        C::Cache => "cache",
        C::Peak => " peak/min",
        C::Cost => " ≈ value",
        C::Runs => "runs",
    };
    for &(c, cx, _) in &cols {
        p.put(lab + cx, y, head(c), FAINT);
    }
    let cap = h.saturating_sub(1) as usize;
    v.top_cap = cap;
    v.shown_top = win.top.iter().map(|&i| pg.sess[i].id.clone()).collect();
    // keep the selection in view
    if let Some((List::Top, id)) = &v.sel
        && let Some(k) = v.shown_top.iter().position(|s| s == id)
    {
        if k < v.off {
            v.off = k;
        } else if k >= v.off + cap {
            v.off = k + 1 - cap;
        }
    }
    v.off = v.off.min(v.shown_top.len().saturating_sub(cap));
    if win.top.is_empty() {
        p.put(lab, y + 1, "no sessions in this window", FAINT);
        return;
    }
    if win.top.len() > cap {
        let s = format!("{}–{}/{}", v.off + 1, (v.off + cap).min(win.top.len()), win.top.len());
        p.right(lab - 1, y + 1, &s, FAINT);
    }
    let heaviest = win.top.first().map(|&i| pg.sess[i].u.work()).unwrap_or(1).max(1);
    for (row, &si) in win.top.iter().skip(v.off).take(cap).enumerate() {
        let s = &pg.sess[si];
        let yy = y + 1 + row as u16;
        let sel = v.sel.as_ref().is_some_and(|(l, id)| *l == List::Top && *id == s.id);
        let bg = if sel { SEL_BG } else { BG };
        if sel {
            for xx in lab.saturating_sub(1)..x0 + w {
                p.cell(xx, yy, " ", TX, SEL_BG);
            }
        }
        let live = inp.now - s.last < 120.0;
        let runs = inp.links.iter().filter(|l| s.id.starts_with(&l.0)).count();
        for &(c, cx, cwid) in &cols {
            let x = lab + cx;
            let pad = |t: String| format!("{:<w$}", fmt::trunc(&t, cwid as usize), w = cwid as usize);
            match c {
                C::Id => {
                    p.put_bg(x, yy, "◆", if live { HONEY } else { tree::agent_tint(&s.agent) }, bg, false);
                    p.put_bg(x + 1, yy, &short_id(&s.id), PRO, bg, false);
                }
                C::Proj => {
                    p.put_bg(x, yy, &pad(s.project.clone()), SEC, bg, false);
                }
                C::Model => {
                    p.put_bg(x, yy, &pad(s.model.clone()), DIM, bg, false);
                }
                C::Last => {
                    p.put_bg(x, yy, &format!("{:>5}", ago(inp.now, s.last)), if live { HONEY } else { DIM }, bg, false);
                }
                C::Active => {
                    p.put_bg(x, yy, &format!("{:>6}", fmt::dur(s.last - s.first)), DIM, bg, false);
                }
                C::Work => {
                    p.put_bg(x, yy, &tok(s.u.work()), TX, bg, false);
                }
                C::Bar => {
                    let f = s.u.work() as f32 / heaviest as f32;
                    gauge(p, x, yy, cwid, f, mix(BG, HONEY, 0.8), if sel { SEL_BG } else { BG });
                }
                C::Cache => {
                    p.put_bg(x, yy, &pct(page::cache_hit(&s.u)), C_READ, bg, false);
                }
                C::Peak => {
                    p.put_bg(x, yy, &format!("{:>9}", fmt::count(s.peak as u64)), SEC, bg, false);
                }
                C::Cost => {
                    let t = s.cost.map(|c| format!("{:>8}", money(c))).unwrap_or(format!("{:>8}", "—"));
                    p.put_bg(x, yy, &t, mix(HONEY, BG, 0.15), bg, false);
                }
                C::Runs => {
                    if runs > 0 {
                        p.put_bg(x, yy, &format!("↳ {runs} run{}", if runs == 1 { "" } else { "s" }), TIP, bg, false);
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ session detail

fn clock_or_day(now: f64, t: f64) -> String {
    if now - t < 20.0 * 3600.0 { fmt::clock(t) } else { format!("{} ago", fmt::dur(now - t)) }
}

fn detail(p: &mut Pen, inp: &Inputs, s: &Sess) {
    let (w, h) = (p.area.width, p.area.height);
    let lab = LAB;
    let right = w.saturating_sub(1);
    let (th, ch, gap) = detail_plan(h);
    let mut y = 0;
    // title: who, where, when
    label(p, 0, y, "SESSION", FAINT);
    let live = inp.now - s.last < 120.0;
    let mut x = p.put(lab, y, "◆", if live { HONEY } else { tree::agent_tint(&s.agent) });
    x = p.bold(x, y, &short_id(&s.id), PRO);
    let span = format!("{} → {}", clock_or_day(inp.now, s.first), if live { "now".into() } else { clock_or_day(inp.now, s.last) });
    for (t, c) in [
        (s.project.as_str(), SEC),
        (s.agent.as_str(), tree::agent_tint(&s.agent)),
        (s.model.as_str(), DIM),
        (span.as_str(), DIM),
        (&fmt::dur(s.last - s.first), DIM),
    ] {
        if x + 3 + t.chars().count() as u16 > right {
            break;
        }
        x = p.put(x, y, " · ", FAINT);
        x = p.put(x, y, t, c);
    }
    // totals
    y += 1;
    let u = &s.u;
    let mut x = p.bold(lab, y, &fmt::count(u.work()), TX);
    x = p.put(x, y, " work", DIM);
    let mut items: Vec<(String, Rgb)> = vec![
        (format!("out {}", fmt::count(u.output)), C_OUT),
        (format!("in {}", fmt::count(u.input)), C_IN),
        (format!("cache write {}", fmt::count(u.cache_write_5m + u.cache_write_1h)), C_WRITE),
        (format!("cache read {}", fmt::count(u.cache_read)), C_READ),
        (format!("{} responses", s.n), DIM),
        (format!("peak {}/min", fmt::count(s.peak as u64)), SEC),
    ];
    if inp.show_cost {
        items.push((s.cost.map(|c| format!("≈${c:.2} estimate")).unwrap_or("≈$ —".into()), HONEY));
    }
    for (t, c) in items {
        if x + 3 + t.chars().count() as u16 > right {
            break;
        }
        x = p.put(x, y, " · ", FAINT);
        x = p.put(x, y, &t, c);
    }
    // runs it started
    y += 1;
    let runs: Vec<&str> = inp.links.iter().filter(|l| s.id.starts_with(&l.0)).map(|l| l.1.as_str()).collect();
    if !runs.is_empty() {
        let t = format!("↳ started {}", runs.join(", "));
        p.put(lab, y, &fmt::trunc(&t, right.saturating_sub(lab) as usize), TIP);
    }
    y += 1 + gap;
    let cw = right.saturating_sub(lab + 13); // a 12-cell column of notes on the right
    let tl = &s.tl;
    if tl.s.is_empty() {
        label(p, 0, y, "TOKENS", FAINT);
        p.put(lab, y, "no timeline: older than a week", FAINT);
        return;
    }
    // tokens over time
    label(p, 0, y, "TOKENS", FAINT);
    let work: Vec<f32> = tl.s.iter().map(|s| s.work as f32).collect();
    let mut wv = stretch(&work, cw as usize);
    let hi = wv.iter().cloned().fold(1.0, f32::max);
    // wide slots read as separate bars
    let per = cw as usize / work.len().max(1);
    if per >= 3 {
        for (i, x) in wv.iter_mut().enumerate() {
            if (i + 1) * work.len() / cw as usize != i * work.len() / cw as usize {
                *x = 0.0;
            }
        }
    }
    vbars(p, lab, y, th, &wv, hi, &|_| HONEY);
    p.put(lab + cw + 1, y, &fmt::count((hi as f64 / (tl.w / 60.0).max(1.0)) as u64), FAINT);
    p.put(lab + cw + 1, y + 1, "/min", FAINT);
    let ay = y + th;
    p.put(lab, ay, &clock_or_day(inp.now, tl.t0), FAINT);
    let end = tl.t0 + tl.s.len() as f64 * tl.w;
    p.right(lab + cw, ay, &(if live { "now".to_string() } else { clock_or_day(inp.now, end.min(s.last)) }), FAINT);
    y = ay + 1 + gap;
    // context over time
    label(p, 0, y, "CONTEXT", FAINT);
    let ctx: Vec<f32> = carry_forward(tl.s.iter().map(|s| s.ctx as f32).collect());
    let cv = stretch(&ctx, cw as usize);
    // scale: the window when the session came near it, else a round number above its largest
    let cmax = if s.window > 0 && s.ctx_max * 2 > s.window { s.window } else { nice(s.ctx_max) } as f32;
    let colf = |i: usize| {
        let f = if s.window > 0 { cv.get(i).copied().unwrap_or(0.0) / s.window as f32 } else { 0.0 };
        fill_col(f)
    };
    vbars(p, lab, y, ch, &cv, cmax, &colf);
    let mut note = vec![format!("{:>4} ┐", fmt::count(cmax as u64))];
    match s.fill() {
        Some(f) => note.push(format!("{} of {}", pct(f).trim(), fmt::count(s.window))),
        None => note.push(format!("{} now", fmt::count(s.ctx))),
    }
    note.push(format!("max {}", fmt::count(s.ctx_max)));
    if s.compactions > 0 {
        note.push(format!("compacted {}×", s.compactions));
    }
    for (k, n) in note.iter().enumerate() {
        if (k as u16) < ch.max(1) + 1 {
            p.put(lab + cw + 1, y + k as u16, n, if k == 1 { s.fill().map(fill_col).unwrap_or(DIM) } else { FAINT });
        }
    }
    y += ch.max(1) + gap;
    // cache share over time
    label(p, 0, y, "CACHE", FAINT);
    let hits: Vec<f32> =
        tl.s.iter()
            .map(|sl| {
                let all = sl.read as f32 + sl.work as f32 - sl.out as f32;
                if all <= 0.0 { -1.0 } else { sl.read as f32 / all }
            })
            .collect();
    let hv = stretch(&hits, cw as usize);
    for (i, f) in hv.iter().enumerate() {
        let c = if *f < 0.0 { mix(BG, TRACK_C, 0.6) } else { mix(mix(BG, C_READ, 0.15), C_READ, *f) };
        p.cell(lab + i as u16, y, "▆", c, BG);
    }
    p.put(lab + cw + 1, y, &format!("{} hit", pct(page::cache_hit(u)).trim()), C_READ);
    y += 1 + gap;
    // tool calls
    label(p, 0, y, "TOOLS", FAINT);
    let calls: u32 = s.tools.iter().sum();
    if calls == 0 {
        p.put(lab, y, &format!("no tool calls in {}'s log", s.agent), FAINT);
    } else {
        let bw = 24.min(cw / 3);
        let segs: Vec<(u64, Rgb)> = s.tools.iter().zip(TOOL_COLS).map(|(n, c)| (*n as u64, c)).collect();
        seg_bar(p, lab, y, bw, &segs);
        let mut x = lab + bw + 2;
        for (k, n) in s.tools.iter().enumerate() {
            if *n == 0 {
                continue;
            }
            let t = format!("{} {:.0}%", TOOL_KINDS[k], *n as f32 / calls as f32 * 100.0);
            if x + t.chars().count() as u16 > right {
                break;
            }
            x = p.put(x, y, TOOL_KINDS[k], TOOL_COLS[k]) + 1;
            x = p.put(x, y, &format!("{:.0}%", *n as f32 / calls as f32 * 100.0), TX) + 2;
        }
        if s.sub > 0 && y + 1 < h {
            let t = format!("{} of the tokens in sub-agents · {calls} calls", pct(s.sub as f32 / u.work().max(1) as f32).trim());
            p.put(lab, y + 1, &fmt::trunc(&t, right.saturating_sub(lab) as usize), FAINT);
        }
    }
}

/// A round number (1, 2 or 5 × 10ⁿ) at or above `v`.
fn nice(v: u64) -> u64 {
    let mut m = 1u64;
    loop {
        for k in [1, 2, 5] {
            if k * m >= v.max(1) {
                return k * m;
            }
        }
        m *= 10;
    }
}

/// Stretch `v` over `n` columns (nearest slot).
fn stretch(v: &[f32], n: usize) -> Vec<f32> {
    if v.is_empty() {
        return vec![0.0; n];
    }
    (0..n).map(|i| v[(i * v.len() / n.max(1)).min(v.len() - 1)]).collect()
}

/// Context is a level, not a flow: a slot without a main response keeps the last level.
fn carry_forward(mut v: Vec<f32>) -> Vec<f32> {
    let mut last = 0.0;
    for x in v.iter_mut() {
        if *x > 0.0 {
            last = *x;
        } else {
            *x = last;
        }
    }
    v
}

// ------------------------------------------------------------------ keys

/// Keys of the page. Returns true when the key was used.
pub fn key(v: &mut View, code: KeyCode) -> bool {
    v.sealed_until = 0.0;
    match code {
        KeyCode::Left | KeyCode::Char('h') if v.open.is_none() => {
            v.win = (v.win + 2) % 3;
            v.off = 0;
        }
        KeyCode::Right | KeyCode::Char('l') if v.open.is_none() => {
            v.win = (v.win + 1) % 3;
            v.off = 0;
        }
        KeyCode::Up | KeyCode::Char('k') => step(v, -1),
        KeyCode::Down | KeyCode::Char('j') => step(v, 1),
        KeyCode::Enter => {
            if v.open.is_some() {
                v.open = None;
            } else {
                if v.sel.is_none() {
                    step(v, 1);
                }
                v.open = v.sel.as_ref().map(|s| s.1.clone());
            }
        }
        KeyCode::Esc if v.open.is_some() => v.open = None,
        KeyCode::Esc if v.sel.is_some() => v.sel = None,
        _ => return false,
    }
    true
}

/// Move the selection through NOW then SESSIONS (the open session follows it).
fn step(v: &mut View, d: i32) {
    let all: Vec<(List, &String)> = v.shown_now.iter().map(|s| (List::Now, s)).chain(v.shown_top.iter().map(|s| (List::Top, s))).collect();
    if all.is_empty() {
        return;
    }
    let cur = v.sel.as_ref().and_then(|(l, id)| all.iter().position(|(l2, id2)| l2 == l && *id2 == id));
    let next = match cur {
        None if d > 0 => 0,
        None => all.len() - 1,
        Some(i) => (i as i32 + d).clamp(0, all.len() as i32 - 1) as usize,
    };
    let (l, id) = (all[next].0, all[next].1.clone());
    if v.open.is_some() {
        v.open = Some(id.clone());
    }
    v.sel = Some((l, id));
}

/// Debug snapshots: apply keys spelled as letters (r → next window, d ↓, u ↑, e ⏎).
pub fn script(v: &mut View, keys: &str) {
    for c in keys.chars() {
        let code = match c {
            'r' => KeyCode::Right,
            'd' => KeyCode::Down,
            'u' => KeyCode::Up,
            'e' => KeyCode::Enter,
            _ => continue,
        };
        key(v, code);
    }
}

/// Footer hints for the page.
pub fn hints(v: &View) -> &'static str {
    if v.open.is_some() { "esc back · ↑↓ other sessions · $ value" } else { "←→ today/7d/30d · ↑↓ select · ⏎ session detail · $ value" }
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::page::Live;
    use ratatui::buffer::Buffer;

    fn inputs(page: &Page) -> Inputs<'_> {
        Inputs {
            page,
            now: 1_000_000.0,
            show_cost: false,
            any: true,
            ready: true,
            scanning: false,
            pending: 0,
            files: 9,
            links: vec![],
            portrait: false,
            graphics: false,
            hd: false,
            vals: None,
            t: 0.0,
        }
    }
    fn render(page: &Page, w: u16, h: u16, v: &mut View) -> Buffer {
        let pal = Palette { truecolor: true, light: false };
        let area = Rect { x: 0, y: 0, width: w, height: h };
        let mut buf = Buffer::empty(area);
        let mut inp = inputs(page);
        inp.portrait = h * 2 > w || (w < 100 && h >= 40);
        let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
        draw(&mut p, &inp, v);
        buf
    }
    /// Rows where each section label starts (the label column is the page's skeleton).
    fn skeleton(buf: &Buffer) -> Vec<(u16, String)> {
        let a = buf.area;
        let mut out = vec![];
        for y in 0..a.height {
            for x in [1u16, a.width * 56 / 100 + 3] {
                let s: String = (x..(x + 9).min(a.width)).map(|xx| buf[(xx, y)].symbol().to_string()).collect();
                let s = s.trim().to_string();
                if ["TODAY", "7 DAYS", "30 DAYS", "NOW", "PROJECTS", "AGENTS", "MODELS", "WHEN", "PER DAY", "SESSIONS"].contains(&s.as_str()) {
                    out.push((y, format!("{x}:{s}")));
                }
            }
        }
        out
    }

    #[test]
    fn geometry_is_stable_across_data() {
        // a busy page (two live sessions, a month of history) and a quiet one (nothing live,
        // few sessions): at every size, every section starts on the same row
        let s = crate::tokens::demo_summary(1_000_000.0, 40.0);
        let busy = (*s.page).clone();
        let mut quiet = busy.clone();
        quiet.live.clear();
        for w in quiet.wins.iter_mut() {
            w.top.truncate(1);
        }
        let mut crowded = busy.clone();
        for k in 0..9 {
            crowded.live.push(Live { i: k % crowded.sess.len(), rate: 100.0 * k as f32, ..Default::default() });
        }
        for (w, h) in [(80, 22), (120, 38), (80, 58), (250, 53), (100, 30), (160, 40)] {
            let a = skeleton(&render(&busy, w, h, &mut View::default()));
            assert!(a.len() >= 4, "{w}x{h}: {a:?}");
            assert_eq!(a, skeleton(&render(&quiet, w, h, &mut View::default())), "{w}x{h} quiet");
            assert_eq!(a, skeleton(&render(&crowded, w, h, &mut View::default())), "{w}x{h} crowded");
            for win in 0..3 {
                let mut v = View { win, ..Default::default() };
                let b = skeleton(&render(&busy, w, h, &mut v));
                let strip = |v: &Vec<(u16, String)>| v.iter().filter(|e| !e.1.contains("DAY")).cloned().collect::<Vec<_>>();
                assert_eq!(strip(&a), strip(&b), "{w}x{h} window {win}");
            }
        }
    }

    // ------------------------------------------------------------ golden frames

    const GOLDEN_T: f64 = 1_790_000_000.0; // mid-afternoon UTC: the same local day from UTC−12 to UTC+9

    /// The demo page at a fixed instant, with its clock-dependent parts pinned (hour of day and
    /// the hours heatmap), so frames are the same on every machine.
    fn golden_page() -> Page {
        let s = crate::tokens::demo_summary(GOLDEN_T, 40.0);
        let mut p = (*s.page).clone();
        p.hour = 15;
        let n = p.hours.len();
        for (i, d) in p.hours.iter_mut().enumerate() {
            for (k, v) in d.iter_mut().enumerate() {
                let shape = (-((k as f64 - 11.0) / 3.2).powi(2)).exp() + 0.8 * (-((k as f64 - 16.0) / 2.6).powi(2)).exp();
                *v = if i + 1 == n && k > 15 { 0 } else { (shape * (60_000.0 + 9_000.0 * ((i * 7 + k) % 5) as f64)) as u64 };
            }
        }
        p
    }

    fn fnv(s: &[u8], mut h: u64) -> u64 {
        for b in s {
            h = (h ^ *b as u64).wrapping_mul(0x100000001b3);
        }
        h
    }

    /// The frame as text: each row's symbols, then a digest of its colours; then the pictures.
    fn frame_text(page: &Page, w: u16, h: u16, v: &mut View, (graphics, hd): (bool, bool), truecolor: bool) -> String {
        let pal = Palette { truecolor, light: false };
        let area = Rect { x: 0, y: 0, width: w, height: h };
        let mut buf = Buffer::empty(area);
        let mut inp = inputs(page);
        inp.now = GOLDEN_T;
        inp.show_cost = true;
        inp.graphics = graphics;
        inp.hd = hd;
        inp.portrait = h * 2 > w || (w < 100 && h >= 40);
        let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
        draw(&mut p, &inp, v);
        let mut out = String::new();
        for y in 0..h {
            let text: String = (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect();
            let style: String = (0..w).map(|x| format!("{:?}{:?}{:?}", buf[(x, y)].fg, buf[(x, y)].bg, buf[(x, y)].modifier)).collect();
            out.push_str(&format!("{}  │{:016x}\n", text.trim_end(), fnv(style.as_bytes(), 0xcbf29ce484222325)));
        }
        for (name, cv, at) in [("jar", &v.art.jar, v.art.jar_at), ("shelf", &v.art.shelf, v.art.shelf_at)] {
            if let Some(r) = at {
                let px: Vec<u8> = cv.px.iter().flat_map(|c| c.iter().map(|x| x.clamp(0.0, 255.0) as u8)).collect();
                out.push_str(&format!("{name} {}x{} at {},{} {}x{} cells: {:016x}\n", cv.w, cv.h, r.x, r.y, r.width, r.height, fnv(&px, 0xcbf29ce484222325)));
            }
        }
        out
    }

    /// Golden frames of the page: the today view (jar, day line, week shelf) at four sizes in
    /// text and graphics terminals and in 256 colours, the 7- and 30-day windows (the year
    /// garden), and the midnight read-back. A change shows as a diff of the stored text.
    /// Re-record after an intended change: `GOLDEN_UPDATE=1 cargo test --release tokens_view`.
    #[test]
    fn golden_frames_of_the_page() {
        let page = golden_page();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/tokens");
        let update = std::env::var("GOLDEN_UPDATE").is_ok();
        let cases: [(&str, u16, u16, usize, bool, bool, bool); 13] = [
            ("today-120x40", 120, 40, 0, false, true, false),
            ("today-120x40-graphics", 120, 40, 0, true, true, false),
            ("today-120x40-256", 120, 40, 0, false, false, false),
            ("today-80x24", 80, 24, 0, false, true, false),
            ("today-60x50", 60, 50, 0, false, true, false),
            ("today-60x50-graphics", 60, 50, 0, true, true, false),
            ("today-200x50-graphics", 200, 50, 0, true, true, false),
            ("today-120x40-hd", 120, 40, 0, true, true, false),
            ("today-80x24-hd", 80, 24, 0, true, true, false),
            ("today-120x40-midnight", 120, 40, 0, true, true, true),
            ("7d-120x40", 120, 40, 1, false, true, false),
            ("30d-120x40", 120, 40, 2, false, true, false),
            ("30d-60x50", 60, 50, 2, false, true, false),
        ];
        let mut bad = vec![];
        for (name, w, h, win, graphics, tc, midnight) in cases {
            let mut v = View { win, ..Default::default() };
            if midnight {
                // just after midnight: yesterday read back (the seal itself is tested in
                // midnight_seals_the_day_and_the_shelf_slides)
                v.seen_day = page.today;
                v.sealed_until = GOLDEN_T + 300.0;
            }
            let got = frame_text(&page, w, h, &mut v, (graphics, name.ends_with("-hd")), tc);
            // TOKENS_DUMP=dir: the pictures as PPM files, to look at
            if let Ok(d) = std::env::var("TOKENS_DUMP") {
                for (part, cv, at) in [("jar", &v.art.jar, v.art.jar_at), ("shelf", &v.art.shelf, v.art.shelf_at)] {
                    if at.is_some() {
                        let mut b = format!("P6 {} {} 255\n", cv.w, cv.h).into_bytes();
                        b.extend(cv.px.iter().flat_map(|c| c.iter().map(|x| x.clamp(0.0, 255.0) as u8)));
                        std::fs::write(std::path::Path::new(&d).join(format!("{name}-{part}.ppm")), b).unwrap();
                    }
                }
            }
            let path = dir.join(format!("{name}.txt"));
            if update {
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(&path, &got).unwrap();
                continue;
            }
            let want = std::fs::read_to_string(&path).unwrap_or_default();
            if want != got {
                bad.push(format!("{name}: differs from {} (GOLDEN_UPDATE=1 to re-record)\n{got}", path.display()));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn the_day_line_shortens_its_last_parts_first() {
        let s = |t: &str| vec![(t.to_string(), TX)];
        let segs = vec![
            Seg { long: s("aaaaaaaaaa long"), short: s("aaaaaaaaaa") },
            Seg { long: s("bbbbbbbbbb long"), short: s("bbbbbbbbbb") },
            Seg { long: s("cccccccccc long"), short: s("cccccccccc") },
        ];
        // all long: 15·3 + 6 = 51
        assert_eq!(flow(&segs, 51, 1), vec![vec![(0, true), (1, true), (2, true)]]);
        // one cell less: the last part goes short first
        assert_eq!(flow(&segs, 50, 1), vec![vec![(0, true), (1, true), (2, false)]]);
        // two rows when they are allowed
        assert_eq!(flow(&segs, 33, 2).len(), 2);
        // too narrow for anything but the first part
        assert_eq!(flow(&segs, 12, 1), vec![vec![(0, false)]]);
    }

    #[test]
    fn the_jar_glides_after_a_publish_and_then_rests() {
        let page = golden_page();
        let mut more = page.clone();
        more.wins[0].u.output += more.daily[page::DAYS - 1] / 2; // half again: the honey rises
        let vals = RefCell::new(Values::default());
        let mut v = View::default();
        let pal = Palette { truecolor: true, light: false };
        // 27 rows: too short for the lab band, so the jar is drawn
        let area = Rect { x: 0, y: 0, width: 120, height: 27 };
        let mut fills = vec![];
        for k in 0..60 {
            let pg = if k == 0 { &page } else { &more };
            vals.borrow_mut().frame(1.0 / 16.0, k as f64 / 16.0, false);
            let mut buf = Buffer::empty(area);
            let mut inp = inputs(pg);
            inp.now = GOLDEN_T;
            inp.graphics = true;
            inp.vals = Some(&vals);
            let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
            draw(&mut p, &inp, &mut v);
            // the honey drawn: how many jar pixels are honey-coloured
            let honey = v.art.jar.px.iter().filter(|c| c[0] > 150.0 && c[2] < 120.0 && c[0] - c[2] > 80.0).count();
            fills.push((honey, vals.borrow().moving()));
        }
        assert!(fills.windows(2).all(|w| w[1].0 >= w[0].0), "the honey only rises: {fills:?}");
        assert!(fills[1].0 < fills[59].0, "it rises over frames, not in one: {fills:?}");
        assert!(fills[2].1, "frames keep coming while it moves");
        assert!(!fills[59].1, "and stop once everything has arrived");
    }

    #[test]
    fn midnight_seals_the_day_and_the_shelf_slides() {
        let page = golden_page();
        let mut next = page.clone();
        next.today += 1;
        let vals = RefCell::new(Values::default());
        let mut v = View::default();
        let pal = Palette { truecolor: true, light: false };
        let area = Rect { x: 0, y: 0, width: 120, height: 40 };
        let mut text = String::new();
        // a minute after the midnight that starts `next`
        let just_after = crate::tokens::page::day_start(next.today, GOLDEN_T) + 60.0;
        for (k, pg) in [&page, &page, &next, &next].into_iter().enumerate() {
            vals.borrow_mut().frame(1.0 / 16.0, k as f64 / 16.0, false);
            let mut buf = Buffer::empty(area);
            let mut inp = inputs(pg);
            inp.now = just_after;
            inp.vals = Some(&vals);
            let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
            draw(&mut p, &inp, &mut v);
            text = (0..area.height).flat_map(|y| (0..area.width).map(move |x| (x, y))).map(|c| buf[c].symbol().to_string()).collect();
        }
        assert!(text.contains("yesterday sealed"), "the day line reads yesterday back");
        assert!(v.sealed_until > just_after);
        // the jar that was today is on its way one place left (slot 6 → 5), not there yet
        let slot = vals.borrow_mut().get(&format!("tok.wk.{}", page.today), 5.0);
        assert!(slot > 5.05 && slot < 6.0, "gliding: {slot}");
        key(&mut v, KeyCode::Down);
        assert_eq!(v.sealed_until, 0.0, "a key ends the read-back");
        // first looking at the page hours after midnight: no read-back
        let mut v = View::default();
        for pg in [&page, &next] {
            let mut buf = Buffer::empty(area);
            let mut inp = inputs(pg);
            inp.now = just_after + 9.0 * 3600.0;
            let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
            draw(&mut p, &inp, &mut v);
        }
        assert_eq!(v.sealed_until, 0.0, "a day long begun isn't sealed again on first look");
    }

    /// A page with `n` live working sessions (copies of the golden page's first live one).
    fn busy(n: usize) -> Page {
        let mut page = golden_page();
        let l0 = page.live[0].clone();
        let s0 = page.sess[l0.i].clone();
        page.live.clear();
        for j in 0..n {
            let mut s = s0.clone();
            s.id = format!("{:08x}", 0x1000_0000u32 + j as u32);
            s.project = if j + 1 == n { "a-very-long-project".into() } else { format!("p{j}") };
            page.sess.push(s);
            page.live.push(Live { i: page.sess.len() - 1, ..l0.clone() });
        }
        page
    }
    fn lab_frame(page: &Page, w: u16, h: u16, v: &mut View, t: f64) -> String {
        let pal = Palette { truecolor: true, light: false };
        let area = Rect { x: 0, y: 0, width: w, height: h };
        let mut buf = Buffer::empty(area);
        let mut inp = inputs(page);
        inp.now = GOLDEN_T;
        inp.graphics = true;
        inp.t = t;
        let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
        draw(&mut p, &inp, v);
        (0..h).map(|y| (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>() + "\n").collect()
    }

    #[test]
    fn the_gold_packets_change_pace_not_place_when_the_rate_moves() {
        let mut page = busy(1);
        let mut v = View::default();
        lab_frame(&page, 120, 40, &mut v, 3600.0);
        let before = v.lab_flow.values().next().unwrap().0;
        page.live[0].rate += 100.0;
        lab_frame(&page, 120, 40, &mut v, 3600.125);
        let after = v.lab_flow.values().next().unwrap().0;
        assert!((after - before) > 0.0 && (after - before) < 1.0, "an eighth of a second's climb, not a jump: {before} → {after}");
    }

    #[test]
    fn more_sessions_than_benches_keep_the_last_label_clear_for_the_count() {
        let page = busy(9);
        let text = lab_frame(&page, 120, 40, &mut View::default(), 1.0);
        let row = text.lines().find(|r| r.contains("more")).expect("a +N more");
        assert!(!row.contains("a-very-+"), "the count doesn't overwrite a label: {row}");
        let n: usize = row.split('+').nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
        let shown = row.matches(" p").count() + usize::from(row.contains("a-very"));
        assert_eq!(n + shown, 9, "the benches and the count add up: {row}");
    }

    #[test]
    fn a_single_now_row_with_several_sessions_only_counts_them() {
        let page = busy(3);
        for h in 7..=9 {
            let buf = render(&page, 80, h, &mut View::default());
            let rows: Vec<String> = (0..h).map(|y| (0..80).map(|x| buf[(x, y)].symbol().to_string()).collect()).collect();
            if let Some(r) = rows.iter().find(|r| r.contains(" working")) {
                let tail = r.split(" working").nth(1).unwrap_or("");
                assert!(tail.trim().is_empty(), "the count isn't written over a session row (h {h}): {r}");
            }
        }
    }

    #[test]
    fn long_project_names_fit_their_row_and_say_how_many_are_left() {
        let mut page = golden_page();
        let names = ["a-very-long-research-project-name", "web-app", "another-quite-long-project", "demo-lab", "tools", "x", "y", "z", "w"];
        page.wins[0].projects = names.iter().enumerate().map(|(i, n)| (n.to_string(), 1000 - i as u64 * 90)).collect();
        for w in [80u16, 100, 120] {
            let mut v = View::default();
            let got = frame_text(&page, w, 30, &mut v, (false, false), true);
            let row = got.lines().find(|l| l.trim_start().starts_with("PROJECTS")).expect("a PROJECTS row");
            let text = row.split("  │").next().unwrap_or(row);
            println!("{w}: {text}");
            assert!(text.chars().count() <= w as usize, "{w}: the row stays in the window");
            assert!(text.contains("more"), "{w}: it says how many are left: {text}");
            assert!(!text.contains("a-very-long-research-project-name"), "{w}: a long name is trimmed: {text}");
        }
    }

    #[test]
    fn plan_fits_every_size() {
        for (w, h) in [(80u16, 22u16), (120, 38), (80, 58), (250, 53), (60, 14), (200, 30)] {
            let pl = plan(w, h, h * 2 > w);
            let used = pl.today + pl.now + pl.split + if pl.two { pl.daily } else { pl.when } + pl.sess + 4 * pl.gap;
            assert!(used <= h + pl.gap, "{w}x{h}: {pl:?}");
            assert!(pl.today >= 2 && pl.now >= 1 && pl.sess >= 2, "{w}x{h}: {pl:?}");
        }
    }

    #[test]
    fn keys_select_open_and_follow() {
        let s = crate::tokens::demo_summary(1_000_000.0, 40.0);
        let mut v = View::default();
        render(&s.page, 120, 38, &mut v);
        assert!(key(&mut v, KeyCode::Down));
        assert_eq!(v.sel.as_ref().map(|s| s.0), Some(List::Now));
        key(&mut v, KeyCode::Enter);
        let first = v.open.clone().unwrap();
        render(&s.page, 120, 38, &mut v);
        key(&mut v, KeyCode::Down);
        assert_ne!(v.open.clone().unwrap(), first, "the detail follows the selection");
        key(&mut v, KeyCode::Esc);
        assert!(v.open.is_none());
        key(&mut v, KeyCode::Right);
        assert_eq!(v.win, 1);
        key(&mut v, KeyCode::Left);
        key(&mut v, KeyCode::Left);
        assert_eq!(v.win, 2);
    }

    #[test]
    fn detail_draws_at_small_and_large_sizes() {
        let s = crate::tokens::demo_summary(1_000_000.0, 40.0);
        for (w, h) in [(80, 22), (250, 53), (80, 58)] {
            let mut v = View { open: Some(s.page.sess[0].id.clone()), ..Default::default() };
            let b = render(&s.page, w, h, &mut v);
            let text: String = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|p| b[p].symbol().to_string()).collect();
            for want in ["SESSION", "TOKENS", "CONTEXT", "CACHE", "TOOLS"] {
                assert!(text.contains(want), "{w}x{h} {want}");
            }
        }
    }
}
