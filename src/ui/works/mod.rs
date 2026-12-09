//! 8 · The Rootworks: for someone running 10–30 coding agents at once, "who needs me, about
//! what, and where", at a glance (docs/design.md, "The Rootworks").
//!
//! This is the board (round 5's first stage):
//! - **the top line:** how many need you, the oldest wait, how many ask, the quiet problems,
//!   ≈$ today and per hour;
//! - **the ticket rail:** everyone waiting on you, asking first, then finished; oldest first
//!   within each. Each ticket has its number (`1`–`9` picks it), a glyph (`?` asks, `✉`
//!   finished), the task, the project, what it asks, and how long it has waited, amber to red;
//! - **the cabinet:** a drawer per agent, grouped by project and never re-sorted: its lamp (the
//!   state; blinking while it asks you), its vial (the context: sap green, yellow from 75%, a red
//!   top from 90%), its name, what it is doing;
//! - **the focus card:** `↑` `↓` or a click picks an agent: its drawer is outlined and a card
//!   shows the branch, context, the ask or what it does, its last message, spend and running time.
//!   `⏎` opens its details on the Tokens page.
//!
//! At 200×55 drawers are two rows; at 120×40 one line, the tag that matters on the right; below
//! that the board becomes text ([`text`]). Motion is on the clock: the asking lamp's blink, the
//! finished one's breath, a bubble in each working vial, lamps fading 0.4 s between states. Calm
//! mode draws all of them still.

pub mod board;
pub mod demo;
mod draw;
pub mod layout;
pub mod machine;
pub mod rooms;
mod text;

use crate::ui::App;
use crate::ui::canvas::Canvas;
use crate::ui::color::{Palette, Rgb, mix};
use crate::ui::views::Pen;
use board::{Board, Doing, Feed, Order};
use layout::Mode;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use std::collections::HashMap;

/// A lamp fades this long between states.
const LAMP_FADE: f64 = 0.4;

/// The view's own state (kept on the App).
pub struct View {
    /// the picked agent (session id)
    pub sel: Option<String>,
    order: Order,
    /// each agent's lamp
    lamps: HashMap<String, Lamp>,
    /// last frame's hit boxes (absolute cells → session id), ticket ids and cabinet order
    hits: Vec<(Rect, String)>,
    tickets: Vec<String>,
    cabinet: Vec<String>,
    /// the board's picture (graphics terminals) and where it goes (absolute cells)
    pub art: Canvas,
    pub art_at: Option<Rect>,
    /// something on the board moves (frames needed)
    pub moves: bool,
    /// the rooms beside the board (180x50 and up, graphics)
    pub rooms: rooms::Rooms,
    /// the board's own picture when it shares the window with the rooms
    board_art: Canvas,
    /// the Sky Garden shows over the rooms (last frame)
    pub garden_on: bool,
    /// the token rate's recent history (frame clock, tokens a minute), for the bead vein
    rates: Vec<(f64, f32)>,
}

impl Default for View {
    fn default() -> Self {
        let mut art = Canvas::new(1, 1);
        art.pxc = 2;
        art.pyr = 4;
        View {
            sel: None,
            order: Order::default(),
            lamps: HashMap::new(),
            hits: vec![],
            tickets: vec![],
            cabinet: vec![],
            art,
            art_at: None,
            moves: false,
            rooms: rooms::Rooms::default(),
            board_art: Canvas::new(1, 1),
            garden_on: false,
            rates: vec![],
        }
    }
}

impl std::fmt::Debug for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "works::View {{ sel: {:?}, art_at: {:?} }}", self.sel, self.art_at)
    }
}

/// What the board draws from.
pub struct Inputs<'a> {
    pub feed: Feed<'a>,
    /// the frame clock (seconds)
    pub t: f64,
    pub calm: bool,
    pub graphics: bool,
    pub hd: bool,
    pub show_cost: bool,
    /// one line about the machine, for the text board
    pub machine: String,
    /// the machine, for the kilns under the rooms
    pub mach: machine::Mach,
    /// the Sky Garden shows under the top line when the rooms do (`rooms::garden_rows`)
    pub garden: bool,
}

/// A drawer's lamp: the state it shows, since when (frame clock), the colour it fades from, and
/// the colour it showed last frame.
#[derive(Clone, Copy, Debug)]
struct Lamp {
    kind: u8,
    t0: f64,
    from: Rgb,
    shown: Rgb,
}

/// A lamp state's code (a change starts a fade).
fn lamp_kind(a: &board::Agent) -> u8 {
    match a.doing {
        Doing::Wait(board::Wait::Ask) => 1,
        Doing::Wait(board::Wait::Done) => 2,
        Doing::Work(_) if matches!(a.prob, board::Prob::Stalled(_)) => 3,
        Doing::Work(_) => 4,
        Doing::Idle => 5,
        Doing::Nap => 6,
    }
}

/// Each agent's lamp colour this frame, fading 0.4 s from its last state's colour.
fn lamps(v: &mut View, b: &Board, now: f64, t: f64, calm: bool) -> Vec<Rgb> {
    let mut out = Vec::with_capacity(b.agents.len());
    for a in &b.agents {
        let target = draw::lamp_c(a, now);
        let kind = lamp_kind(a);
        let e = v.lamps.entry(a.id.clone()).or_insert(Lamp { kind, t0: f64::NEG_INFINITY, from: target, shown: target });
        if e.kind != kind {
            // fade from what it showed a moment ago
            e.from = e.shown;
            e.kind = kind;
            e.t0 = t;
        }
        let u = if calm { 1.0 } else { ((t - e.t0) / LAMP_FADE).clamp(0.0, 1.0) as f32 };
        e.shown = mix(e.from, target, u);
        out.push(e.shown);
    }
    v.lamps.retain(|id, _| b.agents.iter().any(|a| &a.id == id));
    out
}

/// One frame of the board in `p`'s area.
pub fn draw(p: &mut Pen, inp: &Inputs, v: &mut View) {
    let b = board::build(&inp.feed, &mut v.order);
    let now = inp.feed.now;
    let sel = v.sel.as_ref().and_then(|id| b.find(id));
    if sel.is_none() {
        v.sel = None;
    }
    let lamp_cols = lamps(v, &b, now, inp.t, inp.calm);
    let fading = !inp.calm && v.lamps.values().any(|l| inp.t - l.t0 < LAMP_FADE);
    let (w, h) = (p.area.width, p.area.height);
    let mode = layout::mode(w, h);
    let scene = inp.graphics && rooms::fits(w, h);
    let hits = if scene {
        // one top line across; the Sky Garden under it (drawn by `draw_view` into its own
        // picture); then the rooms over the kilns on the left, the board over the flask on the
        // right, in this view's picture
        let k = if inp.hd { 2 } else { 1 };
        let top = 1 + if inp.garden { rooms::garden_rows(h) } else { 0 };
        let ih = h - top;
        let pic = Rect { y: p.area.y + top, height: ih, ..p.area };
        v.art.pxc = 2 * k;
        v.art.pyr = 4 * k;
        v.art.resize(w as i32 * 2 * k, ih as i32 * 4 * k);
        v.art_at = Some(pic);
        let sw = w - rooms::BOARD_W;
        let bh = ih - machine::FLASK_ROWS;
        let g = layout::geo(rooms::BOARD_W, bh, Mode::Full);
        let pl = layout::place(&g, &b);
        let fr = draw::Frame { b: &b, g: &g, pl: &pl, now, t: inp.t, calm: inp.calm, sel, lamps: &lamp_cols, show_cost: inp.show_cost, top: false };
        v.board_art.resize(rooms::BOARD_W as i32 * 2 * k, bh as i32 * 4 * k);
        let mut sub = Pen { buf: &mut *p.buf, area: Rect { x: p.area.x + sw, y: pic.y, width: rooms::BOARD_W, height: bh }, pal: p.pal, fade: p.fade };
        let hits = draw::board(&mut sub, Some(&mut draw::Px { cv: &mut v.board_art, k }), &fr);
        // the board's picture into the right column
        let (bw, ox) = (v.board_art.w as usize, (sw as i32 * 2 * k) as usize);
        for y in 0..v.art.h.min(v.board_art.h) {
            let (d, s) = (y as usize * v.art.w as usize + ox, y as usize * bw);
            v.art.px[d..d + bw].copy_from_slice(&v.board_art.px[s..s + bw]);
        }
        let sc = rooms::Scene { b: &b, cols: sw, rows: ih - machine::KILN_ROWS, row0: top, k, t: inp.t, now, calm: inp.calm };
        rooms::draw(p, &mut v.art, &sc, &mut v.rooms);
        // the rate's history, as long as a bead takes down the vein (and the value before)
        if v.rates.last().is_none_or(|r| r.1 != b.top.rate) || v.rates.last().is_some_and(|r| inp.t < r.0) {
            if v.rates.last().is_some_and(|r| inp.t < r.0) {
                v.rates.clear(); // the clock went back (tests)
            }
            v.rates.push((inp.t, b.top.rate));
        }
        while v.rates.len() > 1 && v.rates[1].0 < inp.t - 90.0 {
            v.rates.remove(0);
        }
        let band = machine::Band { rates: &v.rates, k, t: inp.t, calm: inp.calm, cols: sw, row0: top, rows: ih, board_x: sw, board_w: rooms::BOARD_W };
        machine::draw(p, &mut v.art, &band, &inp.mach, &b, &inp.feed);
        p.put_bg(0, 0, &" ".repeat(w as usize), draw::TXT, draw::TOPBAND, false);
        draw::top_line(p, &b.top, inp.show_cost, 0, w);
        hits
    } else if mode == Mode::Text {
        v.art_at = None;
        let tf = text::Text { b: &b, now, t: inp.t, calm: inp.calm, sel, lamps: &lamp_cols, show_cost: inp.show_cost, machine: &inp.machine };
        text::draw(p, &tf)
    } else {
        let g = layout::geo(w, h, mode);
        let pl = layout::place(&g, &b);
        let fr = draw::Frame { b: &b, g: &g, pl: &pl, now, t: inp.t, calm: inp.calm, sel, lamps: &lamp_cols, show_cost: inp.show_cost, top: true };
        if inp.graphics {
            let k = if inp.hd { 2 } else { 1 };
            v.art.pxc = 2 * k;
            v.art.pyr = 4 * k;
            v.art.resize(w as i32 * 2 * k, h as i32 * 4 * k);
            v.art_at = Some(p.area);
            let mut px = draw::Px { cv: &mut v.art, k };
            draw::board(p, Some(&mut px), &fr)
        } else {
            v.art_at = None;
            draw::board(p, None, &fr)
        }
    };
    let asking = b.agents.iter().any(|a| matches!(a.doing, Doing::Wait(_)));
    let bubbles = inp.graphics && mode != Mode::Text && b.agents.iter().any(|a| matches!(a.doing, Doing::Work(_)) && a.ctx.is_some());
    // (with the rooms, the beads and the kilns' flames always move)
    v.moves = !inp.calm && (asking || bubbles || fading || scene);
    v.hits = hits.into_iter().map(|(r, i)| (r, b.agents[i].id.clone())).collect();
    v.tickets = b.tickets.iter().map(|&i| b.agents[i].id.clone()).collect();
    v.cabinet = b.agents.iter().map(|a| a.id.clone()).collect();
}

/// "cpu 47% · mem 24.1/36G · swap 1.2G · load 5.2"
fn machine_line(app: &App) -> String {
    let s = &app.m.snap;
    if app.m.ticks == 0 {
        return String::new();
    }
    let g = |b: u64| b as f64 / (1u64 << 30) as f64;
    let used = s.mem.app + s.mem.wired + s.mem.compressed;
    let mut v = vec![format!("cpu {:.0}%", s.machine * 100.0), format!("mem {:.1}/{:.0}G", g(used), g(s.mem.total))];
    if s.mem.swap_used > 0 {
        v.push(format!("swap {:.1}G", g(s.mem.swap_used)));
    }
    if let Some(gpu) = s.gpu {
        v.push(format!("gpu {gpu:.0}%"));
    }
    v.push(format!("load {:.1}", s.load));
    v.join(" · ")
}

/// The page, in the body area of view 8.
pub fn draw_view(buf: &mut Buffer, area: Rect, app: &mut App, fade: f32) {
    // with the rooms, the Sky Garden sits under the top line, in its own picture
    let garden = if app.graphics() && rooms::fits(area.width, area.height) { rooms::garden_rows(area.height) } else { 0 };
    app.works.garden_on = garden > 0;
    if garden > 0 {
        crate::ui::views::garden_strip(buf, Rect { y: area.y + 1, height: garden, ..area }, app, garden);
    }
    let now = app.m.snap.when;
    // --demo: a made-up crowd of 30 (the summary's own two sessions are too few to show the board)
    let crowd = app.script.as_ref().map(|_| demo::crowd(now));
    let tok = &app.tok;
    let feed = match &crowd {
        Some((s, p, m, t)) => Feed { sessions: s, page: p, projects: m, total: t, now },
        None => Feed { sessions: &tok.sessions, page: &tok.page, projects: &tok.projects, total: &tok.total, now },
    };
    let inp = Inputs {
        feed,
        t: app.t,
        calm: app.calm,
        graphics: app.graphics(),
        hd: app.hd(),
        show_cost: app.tok_value,
        machine: machine_line(app),
        mach: if crowd.is_some() && app.m.snap.cores.is_empty() { machine::Mach::demo(app.t) } else { machine::Mach::of(&app.m.snap) },
        garden: garden > 0,
    };
    let pal: &Palette = &app.pal;
    let mut p = Pen { buf, area, pal, fade };
    draw(&mut p, &inp, &mut app.works);
}

/// What a key did on this view.
#[derive(Debug, PartialEq)]
pub enum Key {
    /// not ours: the app's usual keys
    Pass,
    Done,
    /// open this session's details (the Tokens page)
    Details(String),
    Flash(String),
}

pub fn key(v: &mut View, code: KeyCode) -> Key {
    match code {
        KeyCode::Char(c @ '1'..='9') => {
            let n = c as usize - '0' as usize;
            match v.tickets.get(n - 1) {
                Some(id) => {
                    v.sel = Some(id.clone());
                    Key::Done
                }
                None => Key::Flash(if v.tickets.is_empty() { "no one waits".into() } else { format!("no ticket {n} (tab or shift-tab for other views)") }),
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            step(v, 1);
            Key::Done
        }
        KeyCode::Up | KeyCode::Char('k') => {
            step(v, -1);
            Key::Done
        }
        KeyCode::Esc if v.sel.is_some() => {
            v.sel = None;
            Key::Done
        }
        KeyCode::Enter => match &v.sel {
            Some(id) => Key::Details(id.clone()),
            None => Key::Flash("pick an agent first (↑↓, 1-9 or a click)".into()),
        },
        _ => Key::Pass,
    }
}

/// Move the pick through the cabinet's order.
fn step(v: &mut View, d: i32) {
    let n = v.cabinet.len() as i32;
    if n == 0 {
        return;
    }
    let cur = v.sel.as_ref().and_then(|id| v.cabinet.iter().position(|c| c == id));
    let next = match cur {
        Some(i) => (i as i32 + d).clamp(0, n - 1),
        None if d > 0 => 0,
        None => n - 1,
    };
    v.sel = Some(v.cabinet[next as usize].clone());
}

/// A mouse click at an absolute cell: picks what is there (a ticket or a drawer), or clears the
/// pick on empty board. True when it changed something.
pub fn click(v: &mut View, col: u16, row: u16) -> bool {
    let hit = v.hits.iter().find(|(r, _)| col >= r.x && col < r.x + r.width && row >= r.y && row < r.y + r.height).map(|h| h.1.clone());
    match hit {
        Some(id) if v.sel.as_ref() == Some(&id) => false,
        Some(id) => {
            v.sel = Some(id);
            true
        }
        None => v.sel.take().is_some(),
    }
}

pub fn hints(v: &View) -> &'static str {
    if v.sel.is_some() {
        "1-9 ticket · ↑↓ pick · ⏎ details · esc close · tab views"
    } else {
        "1-9 ticket · ↑↓ pick · click a drawer · tab views"
    }
}

/// Script keys for snapshots and tests: digits pick tickets, `d` ↓, `u` ↑, `e` ⏎ is ignored.
pub fn script(v: &mut View, keys: &str) {
    for c in keys.chars() {
        let code = match c {
            'd' => KeyCode::Down,
            'u' => KeyCode::Up,
            'x' => KeyCode::Esc,
            c => KeyCode::Char(c),
        };
        let _ = key(v, code);
    }
}

#[cfg(test)]
mod tests;
