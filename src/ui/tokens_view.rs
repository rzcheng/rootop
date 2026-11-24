//! 6 · Tokens: "where are my AI tokens going, and how well are they used".
//!
//! One page, drawn from `tokens::page::Page` (built on the reader thread; nothing here
//! aggregates more than a few dozen numbers):
//! - TODAY / 7 DAYS / 30 DAYS (`←` `→`): work tokens, the share served from the cache, the split
//!   into input / output / cache writes / cache reads, and an optional cost estimate;
//! - NOW: each working session's burn rate over the last 10 minutes, and how full its context is;
//! - PROJECTS / AGENTS / MODELS: where the window's tokens went;
//! - WHEN: tokens by hour of day over the last weeks, and per day;
//! - SESSIONS: the heaviest sessions of the window; `↑` `↓` select, `⏎` opens one: its tokens
//!   and context over time, cache use, tool calls, and the runs it started.
//!
//! Layout depends on the window size only (never on the data): every block has its rows at a
//! given size, numbers are padded, lists keep their rows. The page draws nothing per frame: it
//! changes on the data tick and on keys.

use super::color::*;
use super::views::Pen;
use super::{App, bees, tree};
use crate::fmt;
use crate::tokens::AgentState;
use crate::tokens::page::{self, Page, Sess};
use crate::tokens::source::TOOL_KINDS;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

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
}

// ------------------------------------------------------------------ colours

const C_IN: Rgb = WATER2;
const C_OUT: Rgb = HONEY;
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
        show_cost: app.show_cost,
        any: app.tok.any(),
        ready: app.tok.ready,
        scanning: app.tok.scanning,
        pending: app.tok.pending,
        files: app.tok.files,
        links: run_links(app),
        portrait: app.portrait(),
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
    pub sess: u16,
}

pub fn plan(w: u16, h: u16, portrait: bool) -> Plan {
    if !portrait && w >= 160 && h >= 24 {
        // wide: a top band (TODAY, NOW, the split and PER DAY on the left; WHEN on the right),
        // then SESSIONS across the whole width
        let now = 2 + (h.saturating_sub(30) / 8).min(2);
        let daily = (h / 6).clamp(4, 9);
        let band = 3 + now + 3 + daily + 3;
        return Plan { two: true, left_w: w * 56 / 100, gap: 1, today: 3, now, split: 3, when: band.min(16), daily, sess: h - band - 1 };
    }
    let two = false;
    let mut b = [3u16, 2, 3, 4, 3]; // today, now, split, when, sessions
    let mut gap = 1u16;
    let need = |b: &[u16; 5], gap: u16| b.iter().sum::<u16>() + gap * (b.iter().filter(|v| **v > 0).count() as u16).saturating_sub(1);
    if need(&b, gap) > h {
        gap = 0;
    }
    // too short: shrink in order of least use
    for (i, min) in [(2usize, 1u16), (3, 0), (1, 1), (4, 2), (2, 0), (0, 2)] {
        while need(&b, gap) > h && b[i] > min {
            b[i] -= 1;
            if i == 3 && b[i] < 3 {
                b[i] = 0;
            }
        }
    }
    let mut spare = h.saturating_sub(need(&b, gap));
    let g = (spare / 6).min(2);
    b[1] += g;
    spare -= g;
    if b[3] > 0 {
        let g = (spare / 2).min(12);
        b[3] += g;
        spare -= g;
    }
    b[4] += spare;
    Plan { two, left_w: w, gap, today: b[0], now: b[1], split: b[2], when: b[3], daily: 0, sess: b[4] }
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
    if !inp.ready {
        return; // the first publish follows within a second or two
    }
    if !inp.any {
        p.put(LAB, h / 2, "no agent logs found · Claude Code, Codex and Gemini CLI are read when present", FAINT);
        return;
    }
    if let Some(id) = v.open.clone() {
        if let Some(s) = inp.page.sess.iter().find(|s| s.id == id) {
            detail(p, inp, s);
            return;
        }
        v.open = None;
    }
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
    today(p, inp, v.win, 0, yt, lw, pl.today);
    let yn = next(pl.now, &mut y);
    v.shown_now = now_block(p, inp, v, 0, yn, lw, pl.now);
    let ys = next(pl.split, &mut y);
    split(p, inp, v.win, 0, ys, lw, pl.split);
    if pl.two {
        let yd = next(pl.daily, &mut y);
        daily(p, inp, 0, yd, lw, pl.daily, true);
        let x = lw + 2;
        when(p, inp, x, 0, w.saturating_sub(x), pl.when, false);
    } else if pl.when > 0 {
        let yw = next(pl.when, &mut y);
        when(p, inp, 0, yw, w, pl.when, true);
    }
    sessions(p, inp, v, 0, y, w, pl.sess);
}

fn label(p: &mut Pen, x: u16, y: u16, s: &str, col: Rgb) {
    p.put(x + 1, y, s, col);
}

fn today(p: &mut Pen, inp: &Inputs, wi: usize, x0: u16, y: u16, w: u16, h: u16) {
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
    // headline: work tokens · cache share · responses · ≈$
    let mut x = p.bold(lab, y, &tok(win.u.work()), TX);
    x = p.put(x, y, " work tokens", DIM);
    let parts: Vec<(String, Rgb)> = vec![
        (format!("{} from cache", pct(win.hit())), C_READ),
        (format!("{:<15}", format!("{} responses", fmt::count(win.n))), DIM),
        (if inp.show_cost { if win.cost > 0.0 { format!("≈${:<7.2} estimate", win.cost) } else { "≈$ —".into() } } else { String::new() }, HONEY),
    ];
    for (s, c) in parts {
        if s.is_empty() || x + 3 + s.chars().count() as u16 > room {
            continue;
        }
        x = p.put(x, y, " · ", FAINT);
        x = p.put(x, y, &s, c);
    }
    if h < 2 {
        return;
    }
    // the split: output and input are the work; cache writes are paid once, reads are cheap
    let u = &win.u;
    let bw = (x0 + w).saturating_sub(lab + 1).min(96);
    let segs = [(u.output, C_OUT), (u.input, C_IN), (u.cache_write_5m + u.cache_write_1h, C_WRITE), (u.cache_read, mix(BG, C_READ, 0.5))];
    seg_bar(p, lab, y + 1, bw, &segs);
    if h < 3 {
        return;
    }
    let mut lx = lab;
    for (name, v, c) in
        [("out", u.output, C_OUT), ("in", u.input, C_IN), ("cache write", u.cache_write_5m + u.cache_write_1h, C_WRITE), ("cache read", u.cache_read, C_READ)]
    {
        let item = format!("{name} {}", fmt::count(v));
        if lx + item.chars().count() as u16 + 2 > x0 + w {
            break;
        }
        p.cell(lx, y + 2, "■", c, BG);
        lx = p.put(lx + 2, y + 2, &item, SEC) + 3;
    }
}

/// The NOW rows; returns the session ids shown (top to bottom).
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
    let k = if more { rows.saturating_sub(1).max(1) } else { rows };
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
        p.put(lab, y + h - 1, &format!("+{n} more working"), FAINT);
    }
    ids
}

fn split(p: &mut Pen, inp: &Inputs, wi: usize, x0: u16, y: u16, w: u16, h: u16) {
    let win = &inp.page.wins[wi];
    let lab = x0 + LAB;
    let bw: u16 = if w >= 100 { 24 } else { 12 };
    let rows = [("PROJECTS", &win.projects, 0), ("AGENTS", &win.agents, 1), ("MODELS", &win.models, 2)];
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
        for (k, (n, val)) in items.iter().enumerate() {
            let f = *val as f32 / tot.max(1) as f32;
            if f < 0.005 {
                break;
            }
            let item = format!("{n} {:.0}%", f * 100.0);
            if x + item.chars().count() as u16 > x0 + w {
                break;
            }
            x = p.put(x, yy, n, col(k, n)) + 1;
            x = p.put(x, yy, &format!("{:.0}%", f * 100.0), TX) + 2;
        }
        if items.is_empty() {
            p.put(lab + bw + 2, yy, "—", FAINT);
        }
    }
}

/// Hour-of-day × day heatmap: x = hour, half-block rows = days (today at the bottom). With
/// `beside`, the per-day trend sits to its right when there is room.
fn when(p: &mut Pen, inp: &Inputs, x0: u16, y: u16, w: u16, h: u16, beside: bool) {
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
    let (_, hour_now) = crate::tokens::local_day_hour(inp.now);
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
        let dx = lab + 24 * cw + 4;
        if dx + 12 < x0 + w {
            daily(p, inp, dx - LAB, y, (x0 + w).saturating_sub(dx - LAB), h, false);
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
        C::Cost => "   ≈$ est",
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
                    let t = s.cost.map(|c| format!("{:>8.2}", c)).unwrap_or(format!("{:>8}", "—"));
                    p.put_bg(x, yy, &t, HONEY, bg, false);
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
    if v.open.is_some() {
        "esc back · ↑↓ other sessions · $ cost estimate"
    } else {
        "←→ today/7d/30d · ↑↓ select · ⏎ session detail · $ cost estimate"
    }
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::page::Live;
    use ratatui::buffer::Buffer;

    fn inputs(page: &Page) -> Inputs<'_> {
        Inputs { page, now: 1_000_000.0, show_cost: false, any: true, ready: true, scanning: false, pending: 0, files: 9, links: vec![], portrait: false }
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
