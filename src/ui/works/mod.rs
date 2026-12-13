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
mod fit;
pub mod layout;
mod rooms;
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
    /// the board's own picture when it shares the window with the rooms
    board_art: Canvas,
    /// the Sky Garden shows over the rooms (last frame)
    pub garden_on: bool,
    /// (prototype) the whole list is open over the rooms
    pub all: bool,
    /// (prototype) where each worker stands (last frame), for the arrows
    spots: Vec<rooms::Spot>,
    /// the Rootworks scene, between frames
    live: rw::Live,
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
            board_art: Canvas::new(1, 1),
            garden_on: false,
            all: false,
            spots: vec![],
            live: rw::Live::default(),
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
    pub mach: rw::LiveMach,
    /// the Sky Garden as drawn this frame (with the rooms): pasted at the top of the scene
    pub garden: Option<&'a crate::ui::canvas::Canvas>,
    /// the local hour (the scene's night)
    pub hour: f64,
    /// how the Sky Garden over the scene lays out its ground: (HD, density); None: no garden
    pub ground: Option<(bool, i32)>,
}

/// Where the Sky Garden puts its ground line (standard px) in a strip `h` px tall, as the garden
/// itself does: HD keeps about a quarter for the island's underside, standard 15% for the soil.
/// The scene's turf starts there (HD: a px lower, under the grass's own edge).
pub fn garden_ground(h: i32, hd: bool, density: i32) -> i32 {
    if hd { h - ((h as f32 * 0.24).round() as i32).max(8) } else { crate::ui::land::layout(1, h, false, density).gy }
}

use crate::ui::lab::rw;

/// The Rootworks scene's size for a body of `w` × `h` cells (with graphics): None, the board alone.
pub fn scene_size(w: u16, h: u16) -> Option<rw::LiveSize> {
    // (the top line takes a row)
    rw::LiveSize::fit(w as i32, h as i32 - 1)
}

/// (prototype) The same, with rooms across the whole underground when that is on: `ground`, how
/// the Sky Garden lays out its ground (HD, density).
fn scene_open(w: u16, h: u16, ground: Option<(bool, i32)>) -> Option<rw::LiveSize> {
    let z = scene_size(w, h)?;
    Some(match ground {
        Some((hd, d)) if rooms::on() => z.opened(|h| garden_ground(h, hd, d) + hd as i32),
        _ => z,
    })
}

/// The agents as the scene needs them.
fn live_agents(b: &Board, f: &Feed, now: f64, t: f64) -> Vec<rw::LiveAg> {
    b.agents
        .iter()
        .map(|a| {
            let rate = f.sessions.iter().find(|s| s.id == a.id).map_or(0.0, |s| s.rate);
            rw::LiveAg {
                id: a.id.clone(),
                provider: a.provider.clone(),
                project: a.project.clone(),
                model: a.model.clone(),
                work: match a.doing {
                    Doing::Work(x) => Some(x),
                    _ => None,
                },
                wait: match a.doing {
                    Doing::Wait(w) => Some((w == board::Wait::Ask, t - a.wait_age(now))),
                    _ => None,
                },
                nap: matches!(a.doing, Doing::Nap),
                gone: matches!(a.prob, board::Prob::Crashed(_)),
                stall_m: match a.prob {
                    board::Prob::Stalled(q) => Some((q / 60.0) as f32),
                    _ => None,
                },
                crash_m: match a.prob {
                    board::Prob::Crashed(q) => Some((q / 60.0) as f32),
                    _ => None,
                },
                limited: matches!(a.prob, board::Prob::Limited(_)),
                compacting: matches!(a.prob, board::Prob::Compacting),
                rate,
                ctx: a.ctx,
                sub: 0,
                procs: 0,
                cost: a.cost.unwrap_or(0.0) as f32,
            }
        })
        .collect()
}

/// The machine as the scene needs it (today's tokens and spend come from the board).
pub fn live_mach(s: &crate::collect::Snapshot, heat: f32) -> rw::LiveMach {
    let g = |b: u64| b as f32 / (1u64 << 30) as f32;
    let m = &s.mem;
    let ne = s.n_e.min(s.cores.len());
    let cores = s.cores[ne..].iter().map(|&c| (true, c)).chain(s.cores[..ne].iter().map(|&c| (false, c))).collect();
    let parts = [g(m.app), g(m.wired), g(m.compressed), g(m.cached)];
    let swap = g(m.swap_used);
    rw::LiveMach {
        cores,
        cpu: s.machine,
        load: s.load as f32,
        mem: parts.iter().sum(),
        mem_tot: g(m.total),
        parts,
        press: m.pressure,
        swap,
        swap_tot: ((swap / 2.0).ceil() * 2.0).max(2.0),
        swapping: 0.0,
        gpu: s.gpu.unwrap_or(0.0) / 100.0,
        net: s.net.1 / 1e6,
        net_in: s.net.0 / 1e6,
        heat,
        procs: s.nprocs as u32,
        ..Default::default()
    }
}

/// A made-up machine (tests, sheets and the demo), acting the strain `heat` (0..3, eased): the
/// cores' load follows the level (18%, 55%, 85%, 97%) with a jitter of their own.
pub fn demo_mach(t: f64, heat: f32) -> rw::LiveMach {
    let h = heat.clamp(0.0, 3.0);
    let lv = [0.18f32, 0.55, 0.85, 0.97];
    let (i, u) = ((h.floor() as usize).min(2), h - h.floor().min(2.0));
    let base = lv[i] + (lv[i + 1] - lv[i]) * u;
    let cores: Vec<(bool, f32)> =
        (0..12).map(|i| (i < 8, (base + (0.06 + 0.2 * (1.0 - base)) * (t * 0.13 + i as f64 * 1.7).sin() as f32).clamp(0.02, 1.0))).collect();
    let cpu = cores.iter().map(|c| c.1).sum::<f32>() / cores.len() as f32;
    rw::LiveMach {
        cores,
        cpu,
        load: 1.0 + 16.0 * base,
        mem: 18.0 + 12.0 * base,
        mem_tot: 36.0,
        parts: [9.0 + 9.0 * base, 4.1, 3.4, 1.5 + 1.0 * base],
        swap: 0.6 + 2.0 * base,
        swap_tot: 4.0,
        gpu: 0.1 + 0.6 * base,
        heat: h,
        procs: 480 + (300.0 * base) as u32,
        ..Default::default()
    }
}

/// `--demo`: the instant the made-up crowd is drawn at: the clock, or with `ROOTOP_DEMO_AT=secs`
/// a fixed one (the demo's epoch and so many seconds), so renders repeat.
fn demo_now(clock: f64) -> f64 {
    static AT: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    AT.get_or_init(|| std::env::var("ROOTOP_DEMO_AT").ok().and_then(|v| v.parse().ok())).map_or(clock, |a| demo::EPOCH + a)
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
    let scene = if inp.graphics {
        scene_open(w, h, inp.ground).map(|z| z.with_crust(inp.ground.map(|(hd, d)| z.crust_under(|h| garden_ground(h, hd, d) + hd as i32))))
    } else {
        None
    };
    // (prototype) the board that fits: which tiers it leaves to the rooms
    let mut fitted = None;
    let scene = scene.map(|z| {
        rw::OPEN_BOARD.with(|o| o.set(fit::cab() == fit::Cab::Fit));
        let rows = |open: u8| {
            let v = z.with_open(open).vault();
            (v.3 - v.1).max(0) as u16
        };
        let bw = w - z.vault().0 as u16;
        let (stages, grow): (Vec<(u8, u16)>, u16) = match fit::cab() {
            _ if z.floors > 0 => return z,
            fit::Cab::Now | fit::Cab::List | fit::Cab::Tags => return z,
            fit::Cab::Big => (vec![(0, rows(0))], 8),
            fit::Cab::Fit if z.full => (vec![(0, rows(0))], 4),
            fit::Cab::Fit => ([2u8, 1, 0].iter().map(|&o| (o, rows(o))).filter(|s| s.1 >= 8).collect(), 4),
        };
        let (open, g, pl) = fit::plan(bw, &stages, z.full, grow, &b);
        fitted = Some((g, pl));
        z.with_open(open)
    });
    let hits = if let Some(z) = scene {
        // one top line across; under it the Rootworks: the Sky Garden, the rooms over the kilns,
        // and the board in the scene's vault on the right
        let k = if inp.hd { 2 } else { 1 };
        let ih = h - 1;
        let pic = Rect { y: p.area.y + 1, height: ih, ..p.area };
        v.art.pxc = 2 * k;
        v.art.pyr = 4 * k;
        v.art.resize(w as i32 * 2 * k, ih as i32 * 4 * k);
        v.art_at = Some(pic);
        // the scene
        let mut m = inp.mach.clone();
        m.tok = draw::short_tokens(b.top.tokens);
        m.usd = b.top.cost_today.map_or(String::new(), board::money);
        let most = inp.feed.page.daily.iter().copied().max().unwrap_or(0).max(b.top.tokens).max(1);
        m.tok_f = (b.top.tokens as f32 / most as f32).clamp(0.0, 1.0);
        let ags = live_agents(&b, &inp.feed, now, inp.t);
        let blank;
        let garden = match inp.garden {
            Some(g) => g,
            None => {
                blank = crate::ui::canvas::Canvas::new(1, 1);
                &blank
            }
        };
        rw::live_frame(&mut v.live, z, k, &ags, &m, garden, inp.t, inp.hour, inp.calm);
        v.art.px.iter_mut().for_each(|c| *c = draw::PAGE_BG);
        let sc = &v.live.cv;
        for y in 0..sc.h.min(v.art.h) {
            let (d, s0) = ((y * v.art.w) as usize, (y * sc.w) as usize);
            let n = sc.w.min(v.art.w) as usize;
            v.art.px[d..d + n].copy_from_slice(&sc.px[s0..s0 + n]);
        }
        // the board, in the vault (and on to the right edge)
        let open = z.floors > 0;
        let (vx0, vy0, _, vy1) = if open { (w as i32, 0, 0, 20) } else { z.vault() };
        let (bx, by, bw, bh) = (vx0 as u16, vy0 as u16, if open { 44 } else { w - vx0 as u16 }, (vy1 - vy0) as u16);
        let (g, pl) = fitted.take().unwrap_or_else(|| layout::fit_scene(bw, bh, z.full, &b));
        let fr =
            draw::Frame { b: &b, g: &g, pl: &pl, now, t: inp.t, calm: inp.calm, sel, lamps: &lamp_cols, show_cost: inp.show_cost, top: false, card: false };
        v.board_art.resize(bw as i32 * 2 * k, bh as i32 * 4 * k);
        let mut sub = Pen { buf: &mut *p.buf, area: Rect { x: p.area.x + bx, y: pic.y + by, width: bw, height: bh }, pal: p.pal, fade: p.fade };
        let mut hits = if open { vec![] } else { draw::board(&mut sub, Some(&mut draw::Px { cv: &mut v.board_art, k }), &fr) };
        let (ox, oy, bpw) = ((bx as i32 * 2 * k) as usize, by as i32 * 4 * k, v.board_art.w as usize);
        for y in 0..if open { 0 } else { v.board_art.h.min(v.art.h - oy) } {
            let (d, s0) = ((y + oy) as usize * v.art.w as usize + ox, y as usize * bpw);
            v.art.px[d..d + bpw].copy_from_slice(&v.board_art.px[s0..s0 + bpw]);
        }
        // the picked agent: brackets round its sprite, a dotted leader from its drawer, the card
        // in the rooms beside it (as the design has it); the scene's words under the card go
        let focus = sel.map(|i| {
            let (cw, ch) = (60i32, 8i32);
            let gtop = z.garden_rows();
            let drawer = pl.drawers[i].filter(|_| !open).map(|(x, y)| ((bx + x) as i32, (by + y) as i32));
            let sprite = v.live.sprite(&b.agents[i].id, inp.t).map(|(sx, sy, top)| (sx as i32, sy as i32, top));
            let (x, y) = match (sprite, drawer) {
                (Some((sx, sy, top)), _) => {
                    let above = top / 4 - ch - 1;
                    ((sx / 2 - cw / 2).clamp(1, (vx0 - cw - 2).max(1)), if above >= gtop { above } else { ((sy + 9) / 4).min(ih as i32 - ch) })
                }
                // out of sight: beside its drawer
                (None, Some((_, dy))) => ((vx0 - cw - 2).max(1), (dy - ch / 2).clamp(gtop, ih as i32 - ch)),
                (None, None) => ((vx0 - cw - 2).max(1), gtop),
            };
            let r = Rect { x: x as u16, y: y as u16, width: cw as u16, height: ch as u16 };
            (i, rooms::card_at(w, gtop as u16).filter(|_| open).unwrap_or(r), sprite, drawer)
        });
        let under_card = |x: i32, y: i32, n: i32| {
            focus.is_some_and(|(_, r, _, _)| y >= r.y as i32 - 1 && y <= (r.y + r.height) as i32 && x <= (r.x + r.width) as i32 + 2 && x + n >= r.x as i32 - 1)
        };
        // the scene's words: a dark pill under those that ask for one, the picture showing round
        // the letters
        for tx in &v.live.tx {
            let n = tx.s.chars().count() as i32;
            if under_card(tx.x, tx.y, n) {
                continue;
            }
            if tx.pill > 0.0 {
                for py in tx.y * 4 * k..(tx.y + 1) * 4 * k {
                    for px in tx.x * 2 * k - k..(tx.x + n) * 2 * k + k {
                        if px >= 0 && py >= 0 && px < v.art.w && py < v.art.h {
                            let i = (py * v.art.w + px) as usize;
                            v.art.px[i] = mix(v.art.px[i], [10.0, 14.0, 8.0], tx.pill);
                        }
                    }
                }
            }
            if tx.y >= 0 && tx.x >= 0 && tx.y < ih as i32 {
                p.over(tx.x as u16, 1 + tx.y as u16, &tx.s, tx.c, tx.bold);
            }
        }
        if open {
            let mut sub = Pen { buf: &mut *p.buf, area: pic, pal: p.pal, fade: p.fade };
            let f = rooms::Frame { b: &b, now, t: inp.t, calm: inp.calm, sel, lamps: &lamp_cols, sky: z.garden_rows() as u16, open: v.all };
            hits = rooms::draw(&mut sub, &mut draw::Px { cv: &mut v.art, k }, &f, &v.live);
        }
        if let Some((i, r, sprite, drawer)) = focus.filter(|_| !(open && v.all)) {
            let mut px = draw::Px { cv: &mut v.art, k };
            if let Some((sx, sy, _)) = sprite {
                let (x0, y0, x1, y1) = (sx - 8, sy - 17, sx + 8, sy + 1);
                for (cx0, cy0, dx, dy) in [(x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1)] {
                    px.r(cx0.min(cx0 + 3 * dx), cy0, cx0.max(cx0 + 3 * dx) + 1, cy0 + 1, draw::LINE);
                    px.r(cx0, cy0.min(cy0 + 3 * dy), cx0 + 1, cy0.max(cy0 + 3 * dy) + 1, draw::LINE);
                }
                if let Some((dx, dy)) = drawer {
                    // dotted, in device px: two on, two off
                    let (ax, ay) = ((dx * 2 - 2) * k, (dy * 4 + g.dh as i32 * 2) * k);
                    let (ex, ey) = ((x1 + 2) * k, (y0 + 4) * k);
                    let n = (ax - ex).abs().max((ay - ey).abs()).max(1);
                    for j in (0..=n).filter(|j| (j / (2 * k)) % 2 == 0) {
                        let u = j as f32 / n as f32;
                        let (x, y) = ((ax as f32 + (ex - ax) as f32 * u).round() as i32, (ay as f32 + (ey - ay) as f32 * u).round() as i32);
                        for t in 0..k {
                            px.dot(x, y + t, draw::LINE);
                        }
                    }
                }
            }
            let mut sub = Pen { buf: &mut *p.buf, area: pic, pal: p.pal, fade: p.fade };
            draw::card_in(&mut sub, Some(&mut px), &fr, i, r);
        }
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
        let fr = draw::Frame { b: &b, g: &g, pl: &pl, now, t: inp.t, calm: inp.calm, sel, lamps: &lamp_cols, show_cost: inp.show_cost, top: true, card: true };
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
    v.moves = !inp.calm && (asking || bubbles || fading || scene.is_some());
    v.hits = hits.into_iter().map(|(r, i)| (r, b.agents.get(i).map_or(String::new(), |a| a.id.clone()))).collect();
    v.tickets = b.tickets.iter().map(|&i| b.agents[i].id.clone()).collect();
    v.cabinet = b.agents.iter().map(|a| a.id.clone()).collect();
    v.spots.clear();
    if scene.is_some_and(|z| z.floors > 0) {
        // (Tab goes down the list as it is shown)
        v.cabinet = rooms::order(&b).into_iter().map(|(i, _)| b.agents[i].id.clone()).collect();
        v.spots = b.agents.iter().filter_map(|a| v.live.sprite(&a.id, inp.t).map(|(x, _, top)| (a.id.clone(), top, x))).collect();
    }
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
    // with the rooms, the Sky Garden is drawn first, as wide as the scene, and pasted into it
    let z = if app.graphics() { scene_open(area.width, area.height, Some((app.hd(), if app.hd() { 2 } else { app.caps.density().max(1) }))) } else { None };
    app.works.garden_on = z.is_some();
    if let Some(z) = z {
        let (cols, _) = z.cells();
        let rows = z.garden_rows() as u16;
        crate::ui::views::garden_strip(buf, Rect { y: area.y + 1, height: rows, width: cols as u16, ..area }, app, rows);
        app.garden_rect = None;
    }
    // --demo: a made-up crowd of 30 (the summary's own two sessions are too few to show the board);
    // ROOTOP_DEMO_WAITERS=n: exactly n of them wait on you
    let now = if app.script.is_some() { demo_now(app.m.snap.when) } else { app.m.snap.when };
    let crowd = app.script.as_ref().map(|_| {
        let mut c = demo::crowd(now);
        if let Some(n) = std::env::var("ROOTOP_DEMO_AGENTS").ok().and_then(|v| v.parse().ok()) {
            demo::set_agents(&mut c, n);
        }
        if let Some(n) = std::env::var("ROOTOP_DEMO_WAITERS").ok().and_then(|v| v.parse().ok()) {
            demo::set_waiters(&mut c.0, n, now);
        }
        c
    });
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
        // (the demo acts its machine from the strain level, never the real one's)
        mach: if crowd.is_some() { demo_mach(app.t, app.heat) } else { live_mach(&app.m.snap, app.heat) },
        garden: z.map(|_| &app.cv),
        hour: crate::ui::skyclock::hour_at(app.m.snap.when.max(1.0)),
        ground: z.map(|_| (app.hd(), app.cv.density.max(1))),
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
        KeyCode::Char('o') if rooms::on() => {
            v.all = !v.all;
            Key::Done
        }
        KeyCode::Esc if v.all => {
            v.all = false;
            Key::Done
        }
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
        // (prototype) from worker to worker, where they stand
        KeyCode::Left | KeyCode::Right | KeyCode::Up | KeyCode::Down if !v.all && !v.spots.is_empty() => {
            let d = match code {
                KeyCode::Left => (-1, 0),
                KeyCode::Right => (1, 0),
                KeyCode::Up => (0, -1),
                _ => (0, 1),
            };
            match v.sel.clone() {
                Some(cur) if v.spots.iter().any(|s| s.0 == cur) => {
                    if let Some(id) = rooms::toward(&v.spots, &cur, d) {
                        v.sel = Some(id);
                    }
                }
                // nobody yet (or someone out of sight): whoever has waited longest, else the first
                _ => v.sel = v.cabinet.iter().find(|id| v.spots.iter().any(|s| &s.0 == *id)).cloned(),
            }
            Key::Done
        }
        // (with nobody picked, Tab is the next view, as everywhere)
        KeyCode::Tab | KeyCode::BackTab if rooms::on() && v.sel.is_some() && !v.cabinet.is_empty() => {
            let n = v.cabinet.len();
            let i = v.cabinet.iter().position(|c| Some(c) == v.sel.as_ref()).unwrap_or(0);
            v.sel = Some(v.cabinet[(i + if code == KeyCode::Tab { 1 } else { n - 1 }) % n].clone());
            Key::Done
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
        // "+N more"
        Some(id) if id.is_empty() => {
            v.all = true;
            true
        }
        Some(id) if v.sel.as_ref() == Some(&id) => false,
        Some(id) => {
            v.sel = Some(id);
            true
        }
        None => v.sel.take().is_some(),
    }
}

pub fn hints(v: &View) -> &'static str {
    if v.all {
        "1-9 ticket · ↑↓ pick · o or esc close the list"
    } else if rooms::on() {
        if v.sel.is_some() {
            "←↑↓→ move · tab next · ⏎ details · esc let go · o list"
        } else {
            "←↑↓→ or click: focus a worker · 1-9 ticket · o list · tab views"
        }
    } else if v.sel.is_some() {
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
            'l' => KeyCode::Left,
            'r' => KeyCode::Right,
            't' => KeyCode::Tab,
            c => KeyCode::Char(c),
        };
        let _ = key(v, code);
    }
}

#[cfg(test)]
mod tests;
