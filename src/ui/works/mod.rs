//! 8 · The Rootworks: for someone running 10–30 coding agents at once, "who needs me, about
//! what, and where", at a glance (docs/works.md).
//!
//! In a graphics terminal (the scene, `lab::rw`; from 120x38 all of this, in a smaller window down to
//! 80x14, 51x24 or 40x33 the rooms and little else):
//! - **the top line:** how many need you and the longest wait, how the rest are, the projects by
//!   colour, and today: turns finished, ≈$ and ≈$ per hour;
//! - **the rooms:** as many as fit, always in the same places: every agent is in the room of what
//!   it does, those waiting on you in line on the porch, by ticket number;
//! - **the sessions** ([`rooms`]): a board of planks in the sky, and over each worker what it is on
//!   in two or three words;
//! - **the focus card:** the arrows, `1`–`9`, `n` (the next who needs you) or a click pick an agent:
//!   the branch, what it asks in full or what it does, its last message, context, spend and time.
//!   `⏎` or a second click zooms in on its own page ([`den`]), `y` copies the command that resumes
//!   it ([`resume`]);
//! - **one project:** `f` brings the projects into focus one by one, the others step back;
//! - **while you were away** ([`away`]): back after some minutes, a short note of what changed;
//! - **the scene answers** ([`play`]): `/` finds someone, `s` puts a waiting one off, `w` lights only
//!   those who need you, things say what they are, and some keys are only for fun (`?` lists them).
//!
//! - **the sky** ([`sky`]): an island for each project, or (`i`) the plain Sky Garden.
//!
//! Elsewhere, the board ([`draw`]): the ticket rail (everyone waiting, oldest first) over the
//! cabinet (a drawer per agent, by project: its lamp, its vial of context, its name, what it is
//! doing). Below 120x38, or where no rooms fit, that becomes text ([`text`]). Motion is on the clock; calm mode draws
//! everything still.

mod away;
pub mod board;
pub mod demo;
pub mod den;
mod draw;
pub mod hues;
pub mod layout;
mod plaques;
pub mod play;
pub mod resume;
mod rooms;
pub mod sky;
mod tags;
mod text;
mod wood;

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
/// How long the slim list takes to grow or shrink, in seconds.
const LIST_GROW: f64 = 0.35;
/// How long the card says "copied", in seconds.
const COPIED: f64 = 2.5;
/// The sky shows the projects from this many rows up.
const SKY_MIN: i32 = 12;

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
    /// the Sky Garden shows over the rooms (last frame)
    pub garden_on: bool,
    /// a small window's scene (last frame): the rooms, and little else
    snug: bool,
    /// where its card of the picked one hangs: whose, in what size of window
    slip: Option<(String, (u16, u16), Rect)>,
    /// the whole list is open over the rooms
    pub all: bool,
    /// where each worker stands (last frame), for the arrows
    spots: Vec<rooms::Spot>,
    /// the slim list's height (rows): what it grows from, to, and since when
    list: (f32, f32, f64),
    /// the names over the workers, between frames
    tags: tags::Tags,
    /// the project in focus (`f`)
    focus: Option<String>,
    /// last frame's: the projects here, their places in the top line, each session's agent and
    /// project, the list's rows, the frame's clock
    projects: Vec<String>,
    chips: Vec<(Rect, String)>,
    who: HashMap<String, (String, String)>,
    rows: rooms::Rows,
    t: f64,
    /// whose resume command was copied, and when
    copied: Option<(String, f64)>,
    away: away::Away,
    /// what the sky over the rooms shows
    pub sky: sky::Sky,
    /// what it drew: the floor (std px), the list's place, the signs
    #[cfg(test)]
    pub sky_out: (i32, Rect, sky::Out),
    /// the Rootworks scene, between frames; whether it was drawn last
    live: rw::Live,
    scene: bool,
    /// what you have it do (`play`), since when each waits, and the cells its boards cover
    pub play: play::Play,
    waits: HashMap<String, f64>,
    cover: Vec<Rect>,
    /// the picked agent's own page
    pub den: den::Den,
    /// the bare scene stays in `live.cv` after a frame, for a test that looks at it
    #[cfg(test)]
    keep: bool,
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
            garden_on: false,
            snug: false,
            slip: None,
            all: false,
            spots: vec![],
            list: (0.0, 0.0, f64::NEG_INFINITY),
            tags: tags::Tags::default(),
            focus: None,
            projects: vec![],
            chips: vec![],
            who: HashMap::new(),
            rows: HashMap::new(),
            t: 0.0,
            copied: None,
            away: Default::default(),
            sky: Default::default(),
            #[cfg(test)]
            sky_out: Default::default(),
            live: rw::Live::default(),
            scene: false,
            play: Default::default(),
            waits: HashMap::new(),
            cover: vec![],
            den: Default::default(),
            #[cfg(test)]
            keep: false,
        }
    }
}

impl View {
    /// The project in focus (`f`): whatever draws the others can step them back.
    pub fn in_focus(&self) -> Option<&str> {
        self.focus.as_deref()
    }

    /// Any key or click, on any view, at `wall` (unix secs): you are here.
    pub fn touch(&mut self, wall: f64) {
        self.away.touch(wall);
        self.play.touch();
    }

    fn focus_on(&mut self, project: Option<String>) {
        self.focus = project;
        // (the list is in its new order at once: you asked for it)
        self.rows.clear();
    }

    /// As the app opens it, with the sky chosen last time (`keep`: not in the demo).
    pub fn open(keep: bool) -> View {
        View { sky: sky::Sky::open(keep), ..View::default() }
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
    /// the busiest processes, when a plaque in the scene asks for them
    pub busy: play::Busy,
    /// why nobody is here, when nobody is (see `quiet`)
    pub quiet: &'static str,
}

/// Nobody here, and why: the logs are still being read, none were found where the agents keep
/// them (see docs/works.md, "Nobody shows up"), or no agent was at work in the last hour.
pub fn quiet(tok: &crate::tokens::Summary) -> &'static str {
    if !tok.ready {
        "reading the agents' logs…"
    } else if !tok.any() {
        "no agent logs found: see docs/works.md"
    } else {
        QUIET
    }
}

/// Nobody at work in the last hour.
pub const QUIET: &str = "no agents running: one shows up here";

/// Where the Sky Garden puts its ground line (standard px) in a strip `h` px tall, as the garden
/// itself does: HD keeps about a quarter for the island's underside, standard 15% for the soil.
/// The scene's turf starts there (HD: a px lower, under the grass's own edge).
pub fn garden_ground(h: i32, hd: bool, density: i32) -> i32 {
    if hd { h - ((h as f32 * 0.24).round() as i32).max(8) } else { crate::ui::land::layout(1, h, false, density).gy }
}

use crate::ui::lab::rw;

/// The Rootworks scene's size for a body of `w` × `h` cells (with graphics): None, the board
/// alone. `ground`: how the Sky Garden lays out its ground (HD, density).
fn scene_size(w: u16, h: u16, ground: Option<(bool, i32)>) -> Option<rw::LiveSize> {
    let (hd, d) = ground.unwrap_or((false, 1));
    // (the top line takes a row)
    rw::LiveSize::fit(w as i32, h as i32 - 1, |g| garden_ground(g, hd, d) + hd as i32)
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
                hue: hues::pair(a.hue),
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

/// Today for the still under the rooms: its tokens by the hour, and each project's share of them.
/// The hours' sums are the page's; whose they are comes from the listed sessions' timelines (what
/// nobody listed spent has no owner). `hour`: the local time.
fn live_day(b: &Board, f: &Feed, hour: f64) -> rw::LiveDay {
    let p = f.page;
    let today = crate::tokens::util::Days::new().of(f.now);
    let mut d = rw::LiveDay { now: hour as f32, rate: b.top.rate, ..Default::default() };
    // (the page was built on the last change: past midnight its last day is yesterday)
    let Some(hours) = p.hours.last().filter(|_| p.today == today) else { return d };
    let top = hours.iter().copied().max().unwrap_or(0);
    d.peak = draw::short_tokens(top);
    // what each hour usually has: its mean over the days before that had any work
    let before: Vec<&[u64; 24]> = p.hours[..p.hours.len() - 1].iter().filter(|h| h.iter().any(|&t| t > 0)).collect();
    let often: [f32; 24] = std::array::from_fn(|h| before.iter().map(|d| d[h] as f32).sum::<f32>() / before.len().max(1) as f32);
    let most = often.iter().copied().fold(top.max(1) as f32, f32::max);
    d.usual = p.day.usual as f32 / p.daily.iter().copied().max().unwrap_or(0).max(b.top.tokens).max(1) as f32;
    let mut whose: Vec<(&str, [f32; 24])> = vec![];
    let start = crate::tokens::page::day_start(today, f.now);
    for s in p.sess.iter().filter(|s| s.last >= start) {
        for (i, slot) in s.tl.s.iter().enumerate().filter(|(_, s)| s.work > 0) {
            let h = (s.tl.t0 + (i as f64 + 0.5) * s.tl.w - start) / 3600.0;
            if !(0.0..24.0).contains(&h) {
                continue;
            }
            let k = whose.iter().position(|w| w.0 == s.project).unwrap_or_else(|| {
                whose.push((&s.project, [0.0; 24]));
                whose.len() - 1
            });
            whose[k].1[h as usize] += slot.work as f32;
        }
    }
    let sum = |w: &[f32; 24]| w.iter().sum::<f32>();
    whose.sort_by(|a, b| sum(&b.1).total_cmp(&sum(&a.1)).then(a.0.cmp(b.0)));
    whose.truncate(rw::LiveDay::WHO);
    let total: f32 = hours.iter().map(|&h| h as f32).sum::<f32>().max(1.0);
    for h in 0..24 {
        d.hours[h] = hours[h] as f32 / most;
        d.often[h] = often[h] / most;
    }
    for (name, by) in &whose {
        // a project that is not on the board has the colour it would get there
        let hue = b.groups.iter().find(|g| &g.name == name).map_or_else(|| hues::own(name), |g| g.hue);
        let part: [f32; 24] = std::array::from_fn(|h| (by[h] / (hours[h] as f32).max(1.0)).min(1.0));
        d.who.push(rw::DayOf { name: name.to_string(), hue: hues::pair(hue), tok: draw::short_tokens(sum(by) as u64), all: (sum(by) / total).min(1.0), part });
    }
    d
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
        kinds: s.kinds,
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
    let (np, ne) = crate::demo::cores().unwrap_or((8, 4));
    let cores: Vec<(bool, f32)> =
        (0..np + ne).map(|i| (i < np, (base + (0.06 + 0.2 * (1.0 - base)) * (t * 0.13 + i as f64 * 1.7).sin() as f32).clamp(0.02, 1.0))).collect();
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
        gpu: (0.1 + 0.6 * base + 0.12 * (t * 0.21).sin() as f32).clamp(0.0, 1.0),
        net: 0.6 + 2.0 * base + 0.5 * (t * 0.31).sin() as f32,
        net_in: 1.4 + 5.0 * base + 1.1 * (t * 0.23 + 2.0).sin() as f32,
        press: (h > 2.3) as u8 + (h > 2.85) as u8,
        swapping: (h > 2.3) as u8 as f32,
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
    let mut b = board::build(&inp.feed, &mut v.order);
    let now = inp.feed.now;
    v.away.look(&b, now, inp.t);
    v.waits = b.agents.iter().filter(|a| a.waiting().is_some()).map(|a| (a.id.clone(), a.since)).collect();
    v.play.set_aside(&mut b, now);
    play::step(v, &b, inp);
    let b = b;
    let sel = v.sel.as_ref().and_then(|id| b.find(id));
    if sel.is_none() {
        v.sel = None;
    }
    if v.focus.as_ref().is_some_and(|p| !b.groups.iter().any(|g| &g.name == p)) {
        v.focus = None;
    }
    let focus = v.in_focus().map(String::from);
    let focus = focus.as_deref();
    // zoomed in on one: its own page, nothing of the rest
    if v.den.whose().is_some() && den::draw(p, inp, v, &b) {
        return;
    }
    let copied = sel.is_some_and(|i| v.copied.as_ref().is_some_and(|(id, at)| id == &b.agents[i].id && inp.t - at < COPIED));
    let lamp_cols = lamps(v, &b, now, inp.t, inp.calm);
    let fading = !inp.calm && v.lamps.values().any(|l| inp.t - l.t0 < LAMP_FADE);
    let (w, h) = (p.area.width, p.area.height);
    let mode = layout::mode(w, h);
    let scene = if inp.graphics { scene_size(w, h, inp.ground) } else { None };
    v.scene = scene.is_some();
    let snug = scene.is_some_and(|z| z.is_snug());
    v.snug = snug;
    v.cover.clear();
    let hits = if let Some(z) = scene {
        // one top line across; under it the Rootworks: the Sky Garden, the rooms over the kilns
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
        // (the sky may be turned to another hour: the day is the clock's)
        let clock = (inp.hour - v.play.sky_turn(inp.t)).rem_euclid(24.0);
        m.day = live_day(&b, &inp.feed, clock);
        let ags = live_agents(&b, &inp.feed, now, inp.t);
        let blank;
        let garden = match inp.garden {
            Some(g) => g,
            None => {
                blank = crate::ui::canvas::Canvas::new(1, 1);
                &blank
            }
        };
        v.live.play = v.play.scene(&b, inp.calm);
        rw::live_frame(&mut v.live, z, k, &ags, &m, garden, inp.t, inp.hour, inp.calm);
        let turns = !inp.calm;
        #[cfg(test)]
        let turns = turns && !v.keep;
        if turns && (v.live.cv.w, v.live.cv.h) == (v.art.w, v.art.h) {
            // the scene is drawn whole each frame, so the two canvases take turns (calm: it keeps
            // its picture between changes, and is copied)
            std::mem::swap(&mut v.art.px, &mut v.live.cv.px);
        } else {
            v.art.px.iter_mut().for_each(|c| *c = draw::PAGE_BG);
            let sc = &v.live.cv;
            for y in 0..sc.h.min(v.art.h) {
                let (d, s0) = ((y * v.art.w) as usize, (y * sc.w) as usize);
                let n = sc.w.min(v.art.w) as usize;
                v.art.px[d..d + n].copy_from_slice(&sc.px[s0..s0 + n]);
            }
        }
        // the projects in the sky
        let mut sky_hits = vec![];
        if v.sky.kind != sky::Kind::Garden && z.garden_rows() >= SKY_MIN && !snug {
            let mut sub = Pen { buf: &mut *p.buf, area: pic, pal: p.pal, fade: p.fade };
            let rows = z.garden_rows();
            let l = sky::light(inp.hour, inp.mach.heat, v.art.w, rows * 4 * k);
            let f = sky::Frame {
                b: &b,
                t: if inp.calm { 0.0 } else { inp.t },
                calm: inp.calm,
                show_cost: inp.show_cost,
                focus,
                show: 1.0 - v.live.play.bare,
                k,
                w: w as i32,
                right: if w >= 170 { w as i32 - 48 } else { w as i32 - 34 },
                sky: rows,
                ground: z.crust,
                floor: z.crust - 26,
                list: rooms::list_rect(w, rows as u16, b.agents.len()),
                card: rooms::card_at(w, rows as u16),
                picked: sel.is_some() && !v.all,
                l: &l,
            };
            let mut out = v.sky.draw(&mut sub, &mut v.art, &f);
            sky_hits.append(&mut out.hits);
            #[cfg(test)]
            {
                v.sky_out = (f.floor, f.list, out);
            }
        }
        // a picture of it, if one is being taken; light only on some of it; its words, unless
        // they are away
        v.play.expose(&v.art, inp.hd);
        let shade = play::shade(v, &b, (w as i32 * 2, z.crust, ih as i32 * 4), inp.t);
        if let Some(s) = &shade {
            s.fall(&mut v.art, k);
        }
        let words = v.play.words(inp.t);
        let bare = (words > 0.0 && words < 1.0).then(|| v.art.px.clone());
        // while a name is typed, the one it finds is the picked one
        let found = v.play.find.as_ref().filter(|f| !f.text.trim().is_empty()).and_then(|f| f.hits(&v.play.folk).get(f.at).and_then(|o| b.find(&o.id)));
        let sel = if v.play.typing() { found } else { sel };
        // the picked one: brackets round its sprite, and its card in the sky (or by it, where
        // there is no sky to speak of); the scene's words under the card go
        let sky = z.garden_rows() as u16;
        let unseen = b.agents.iter().filter(|a| v.live.sprite(&a.id, inp.t).is_none()).count();
        let listing = rooms::listing(w, sky, snug, b.agents.len(), unseen, inp.quiet);
        let open = sel.filter(|_| !v.all && words > 0.0);
        if snug && let Some(i) = open {
            // (it keeps its place, unless its own sprite walked under it)
            let id = &b.agents[i].id;
            let body = v.live.body(id, inp.t).map(|(x, y, hw, tall)| [x - hw, y - tall, x + hw, y].map(|q| q.round() as i32));
            let clear = |r: &Rect| body.is_none_or(|a| !plaques::meet(a, plaques::px_of(r)));
            let tall = draw::slip_rows(&b.agents[i], now, rooms::slip_wide(w)).min(ih);
            if !v.slip.as_ref().is_some_and(|(q, z, r)| q == id && *z == (w, ih) && r.height == tall && clear(r)) {
                let mut dear = play::dear(&v.live, &b, inp.t, &[listing], None);
                dear.extend(body.map(|a| (a, 20.0 * plaques::FACE)));
                v.slip = Some((id.clone(), (w, ih), rooms::slip_at((w, ih), tall, &dear)));
            }
        } else {
            v.slip = None;
        }
        let card = open.map(|i| {
            let (cw, ch) = (60i32, 8i32);
            let sprite = v.live.sprite(&b.agents[i].id, inp.t).map(|(sx, sy, top)| (sx as i32, sy as i32, top));
            let slip = v.slip.as_ref().map(|s| s.2);
            let r = rooms::card_at(w, sky).or(slip).unwrap_or_else(|| {
                let (x, y) = match sprite {
                    Some((sx, sy, top)) => {
                        let above = top / 4 - ch - 1;
                        ((sx / 2 - cw / 2).clamp(1, w as i32 - cw - 1), if above >= sky as i32 { above } else { ((sy + 9) / 4).min(ih as i32 - ch) })
                    }
                    None => (1, sky as i32),
                };
                Rect { x: x as u16, y: y as u16, width: cw as u16, height: ch as u16 }
            });
            (i, r, sprite)
        });
        let typing = v.play.typing();
        // (what hangs over the scene, and where: no word is cut in half by it)
        let over: Vec<Rect> = [Some(listing), card.map(|c| c.1), typing.then(|| plaques::find_at(w, ih, sky))].into_iter().flatten().collect();
        play::hang(v, &b, inp, (w, ih), &over);
        let hung = v.play.hung();
        let under_board = |x: i32, y: i32, n: i32| {
            hung.iter().any(|r| (r.y as i32..(r.y + r.height) as i32).contains(&y) && x < (r.x + r.width) as i32 && x + n > r.x as i32)
        };
        let under_card = |x: i32, y: i32, n: i32| {
            !typing
                && card
                    .is_some_and(|(_, r, _)| y >= r.y as i32 - 1 && y <= (r.y + r.height) as i32 && x <= (r.x + r.width) as i32 + 2 && x + n >= r.x as i32 - 1)
        };
        // the scene's words, each on what is drawn for it (a board, a plate, the memory vein): the
        // picture shows round the letters
        for tx in &v.live.tx {
            let n = tx.s.chars().count() as i32;
            if words <= 0.0 || under_card(tx.x, tx.y, n) || under_board(tx.x, tx.y, n) {
                continue;
            }
            if tx.y >= 0 && tx.x >= 0 && tx.y < ih as i32 {
                let near = shade.as_ref().map_or(1.0, |s| 0.45 + 0.55 * s.at(tx.x * 2 + n, tx.y * 4 + 2));
                p.over(tx.x as u16, 1 + tx.y as u16, &tx.s, if near < 1.0 { draw::back([8.0, 9.0, 16.0], tx.c, near) } else { tx.c }, tx.bold);
            }
        }
        // the list grows and shrinks over a third of a second
        let rows = rooms::list_rows(b.agents.len(), sky) as f32;
        let (from, to, t0) = v.list;
        let u = if inp.calm || to == 0.0 { 1.0 } else { ((inp.t - t0) / LIST_GROW).clamp(0.0, 1.0) as f32 };
        let mut tall = if to == 0.0 { rows } else { from + (to - from) * (1.0 - (1.0 - u).powi(3)) };
        if rows != to {
            v.list = (tall, rows, inp.t);
        }
        if inp.calm {
            tall = rows;
        }
        let mut sub = Pen { buf: &mut *p.buf, area: pic, pal: p.pal, fade: p.fade };
        // (the names make way for what hangs over the rooms, in a small window)
        let names_off = match card {
            _ if !snug => vec![],
            _ if typing => vec![plaques::find_at(w, ih, sky)],
            Some((_, r, _)) => vec![listing, r],
            None => vec![listing],
        };
        let f = rooms::Frame {
            b: &b,
            now,
            t: inp.t,
            calm: inp.calm,
            sel,
            lamps: &lamp_cols,
            sky,
            snug,
            unseen,
            over: &names_off,
            open: v.all,
            tall,
            focus,
            play: &v.play,
            quiet: inp.quiet,
        };
        let mut px = draw::Px { cv: &mut v.art, k };
        // (the names first: the list is over them, and the open one instead of them)
        let mut hits = if v.all || words <= 0.0 {
            v.tags.clear();
            vec![]
        } else {
            tags::draw(&mut sub, &mut px, &f, &v.live, &mut v.tags)
        };
        if words > 0.0 {
            hits.extend(rooms::draw(&mut sub, &mut px, &f, &mut v.rows));
        }
        // what changed while you were away: where the card goes, or under it
        if let Some(n) = v.away.note().filter(|_| !v.all && words > 0.0 && !typing).cloned() {
            let at = rooms::card_at(w, sky).map(|r| Rect { height: rooms::note_rows(&n, &b), ..r });
            let at = at.map(|r| card.map_or(r, |(_, c, _)| Rect { y: c.y + c.height + 1, ..r })).filter(|r| r.y + r.height <= sky);
            let at = at.or_else(|| (snug && card.is_none()).then(|| rooms::note_slip(w, listing)));
            if let Some(r) = at {
                let u = v.away.show(inp.t, inp.calm);
                rooms::note(&mut sub, &mut px, &f, &n, r, inp.show_cost, u);
            }
        }
        // (what is drawn over the sky comes first)
        if !v.all {
            hits.append(&mut sky_hits);
        }
        if let Some((i, r, _)) = card {
            // (round its body where it is drawn: up in its berth, not at the bunk's foot)
            if let Some((bx, by, hw, tall)) = v.live.body(&b.agents[i].id, inp.t) {
                let [x0, y0, x1, y1] = [bx - hw, by - tall, bx + hw, by + 1.0].map(|q| q.floor() as i32);
                for (cx0, cy0, dx, dy) in [(x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1)] {
                    px.r(cx0.min(cx0 + 3 * dx), cy0, cx0.max(cx0 + 3 * dx) + 1, cy0 + 1, draw::LINE);
                    px.r(cx0, cy0.min(cy0 + 3 * dy), cx0 + 1, cy0.max(cy0 + 3 * dy) + 1, draw::LINE);
                }
            }
            if !typing {
                let c = draw::Card { b: &b, a: &b.agents[i], now, show_cost: inp.show_cost, copied };
                if r.height < 8 {
                    rooms::slip(&mut sub, &mut px, &c, r)
                } else {
                    rooms::card(&mut sub, &mut px, &c, r)
                }
                v.cover.push(r);
            }
        }
        if let Some(bare) = &bare {
            plaques::hush(&mut sub, &mut px, bare, words);
        }
        let boards = play::boards(&mut sub, &mut px, &v.play, &b, inp, (sky, v.cover.last().copied()));
        v.cover.extend(boards);
        v.cover.iter_mut().for_each(|r| (r.x, r.y) = (r.x + pic.x, r.y + pic.y));
        p.put_bg(0, 0, &" ".repeat(w as usize), draw::TXT, draw::TOPBAND, false);
        v.chips = draw::top_line(p, &b, inp.show_cost, focus, 0, w);
        hits
    } else if mode == Mode::Text {
        v.art_at = None;
        let tf = text::Text {
            b: &b,
            now,
            t: inp.t,
            calm: inp.calm,
            sel,
            lamps: &lamp_cols,
            show_cost: inp.show_cost,
            machine: &inp.machine,
            focus,
            copied,
            graphics: inp.graphics,
            quiet: inp.quiet,
        };
        let hits = text::draw(p, &tf);
        v.chips = draw::top_line_on(p, &b, inp.show_cost, focus, w);
        note_cells(p, v, inp);
        find_cells(p, v);
        hits
    } else {
        let g = layout::geo(w, h, mode);
        let pl = layout::place(&g, &b);
        let fr = draw::Frame { b: &b, g: &g, pl: &pl, now, t: inp.t, calm: inp.calm, sel, lamps: &lamp_cols, show_cost: inp.show_cost, focus, copied };
        let hits = if inp.graphics {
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
        };
        v.chips = draw::top_line(p, &b, inp.show_cost, focus, 0, w);
        note_cells(p, v, inp);
        find_cells(p, v);
        hits
    };
    let asking = b.agents.iter().any(|a| matches!(a.doing, Doing::Wait(_)));
    let bubbles = inp.graphics && mode != Mode::Text && b.agents.iter().any(|a| matches!(a.doing, Doing::Work(_)) && a.ctx.is_some());
    // (with the rooms, the beads and the kilns' flames always move)
    v.moves = !inp.calm && (asking || bubbles || fading || scene.is_some());
    v.hits = hits.into_iter().map(|(r, i)| (r, b.agents.get(i).map_or(String::new(), |a| a.id.clone()))).collect();
    v.tickets = b.tickets.iter().map(|&i| b.agents[i].id.clone()).collect();
    v.cabinet = b.agents.iter().map(|a| a.id.clone()).collect();
    v.projects = b.groups.iter().map(|g| g.name.clone()).collect();
    v.who = b.agents.iter().map(|a| (a.id.clone(), (a.provider.clone(), a.project.clone()))).collect();
    v.t = inp.t;
    v.spots.clear();
    if scene.is_some() || mode == Mode::Text {
        // (Tab goes down the list as it is shown)
        v.cabinet = board::listed(&b, focus).into_iter().map(|(i, _)| b.agents[i].id.clone()).collect();
    }
    if scene.is_some() {
        v.spots = b.agents.iter().filter_map(|a| v.live.sprite(&a.id, inp.t).map(|(x, _, top)| (a.id.clone(), top, x))).collect();
    }
    den::closing(p, inp, v);
}

/// The note of what changed while you were away, where there is no picture: a line under the top one.
fn note_cells(p: &mut Pen, v: &mut View, inp: &Inputs) {
    if let Some(n) = v.away.note().cloned()
        && p.area.height > 1
    {
        v.away.show(inp.t, true);
        draw::note_line(p, &n, inp.show_cost, 1, p.area.width);
    }
}

/// The plank a name is typed on, where there is no picture: the same line.
fn find_cells(p: &mut Pen, v: &View) {
    if let Some(f) = v.play.find.as_ref().filter(|_| p.area.height > 1) {
        plaques::find_line(p, f, &v.play.folk, 1, p.area.width);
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
    if app.script.is_none() {
        app.works.den.mind(&app.tok.sessions, app.m.snap.when);
    }
    let inside = app.works.den.whose().map(String::from);
    // with the rooms, the Sky Garden is drawn first, as wide as the scene, and pasted into it
    let ground = (app.hd(), if app.hd() { 2 } else { app.caps.density().max(1) });
    let z = if app.graphics() && inside.is_none() { scene_size(area.width, area.height, Some(ground)) } else { None };
    app.works.garden_on = z.is_some_and(|z| z.garden_rows() > 0);
    if let Some(z) = z.filter(|z| z.garden_rows() > 0) {
        let (cols, _) = z.cells();
        let rows = z.garden_rows() as u16;
        sky::set_no_islets(rows as i32 >= SKY_MIN && !z.is_snug() && app.works.sky.kind == sky::Kind::Islands);
        crate::ui::views::garden_strip(buf, Rect { y: area.y + 1, height: rows, width: cols as u16, ..area }, app, rows);
        sky::set_no_islets(false);
        app.garden_rect = None;
    }
    // --demo: a made-up crowd of 30 (the summary's own two sessions are too few to show the board);
    // ROOTOP_DEMO_WAITERS=n: exactly n of them wait on you
    let now = if app.script.is_some() { demo_now(app.m.snap.when) } else { app.m.snap.when };
    let clock = crate::ui::skyclock::hour_at(app.m.snap.when.max(1.0));
    let hour = (clock + app.works.play.sky_turn(app.t)).rem_euclid(24.0);
    let mut crowd = app.script.as_ref().map(|_| {
        let mut c = demo::crowd(now);
        if let Some(n) = std::env::var("ROOTOP_DEMO_AGENTS").ok().and_then(|v| v.parse().ok()) {
            demo::set_agents(&mut c, n);
        }
        if let Some(n) = std::env::var("ROOTOP_DEMO_WAITERS").ok().and_then(|v| v.parse().ok()) {
            demo::set_waiters(&mut c.0, n, now);
        }
        let done = std::env::var("ROOTOP_SKY_DONE").ok().map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect());
        demo::set_projects(&mut c, std::env::var("ROOTOP_DEMO_PROJECTS").ok().and_then(|v| v.parse().ok()), done, now);
        demo::day(&mut c.1, &c.3, now, clock as u8);
        c
    });
    if let Some(id) = inside {
        app.works.den.procs = match &mut crowd {
            Some(c) => den::demo::enrich(&mut c.0, &id, &std::env::var("ROOTOP_DEMO_DEN").unwrap_or_default(), now),
            None => den::procs_of(app, &id),
        };
    }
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
        hour,
        ground: z.map(|_| ground),
        busy: match (app.works.play.wants_procs(), crowd.is_some()) {
            (false, _) => Default::default(),
            (_, true) => play::Busy::demo(0.4 + app.heat),
            _ => play::Busy::of(&app.m.snap),
        },
        quiet: if crowd.is_some() { QUIET } else { quiet(tok) },
    };
    app.works.live.life.sky = z.map(|_| crate::ui::lab::rw::Sky {
        season: crate::ui::garden::Season::now(),
        beds: app.beds.iter().map(|b| b.x1).max().unwrap_or(0),
        out: if app.hd() { app.hd.play.out_at() } else { vec![] },
    });
    let pal: &Palette = &app.pal;
    let mut p = Pen { buf, area, pal, fade };
    app.works.away.open(crate::tokens::util::now());
    draw(&mut p, &inp, &mut app.works);
    if let Some(s) = app.works.play.word() {
        app.flash(&s);
    }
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
    /// put this on the clipboard, and say so
    Copy(String, String),
}

/// The next one who needs you, down the tickets from the picked one and round again (the first is
/// who has asked longest); with a project in focus, one of its own.
fn next_need(v: &mut View) -> Key {
    let mine: Vec<&String> = v.tickets.iter().filter(|id| v.focus.is_none() || v.who.get(*id).map(|w| &w.1) == v.focus.as_ref()).collect();
    let at = v.sel.as_ref().and_then(|s| mine.iter().position(|id| *id == s));
    match mine.get(at.map_or(0, |i| (i + 1) % mine.len())) {
        Some(&id) => {
            if at.is_some() && mine.len() == 1 {
                return Key::Flash("no one else needs you".into());
            }
            v.sel = Some(id.clone());
            v.all = false;
            Key::Done
        }
        None => Key::Flash(v.focus.as_ref().map_or("no one needs you".into(), |p| format!("no one in {p} needs you (f: the next project)"))),
    }
}

/// Copy the picked one's resume command.
fn copy(v: &mut View) -> Key {
    let Some((id, (provider, project))) = v.sel.as_ref().and_then(|s| v.who.get_key_value(s)) else {
        return Key::Flash("pick an agent first, then y copies the command that resumes it".into());
    };
    match resume::command(provider, id) {
        Some(cmd) => {
            let say = format!("copied: {cmd} · run it in {project}");
            v.copied = Some((id.clone(), v.t));
            Key::Copy(cmd, say)
        }
        None => Key::Flash(format!("no resume command for {} sessions", if provider.is_empty() { "these" } else { provider })),
    }
}

/// The next project into focus, after the last one none.
fn next_project(v: &mut View) -> Key {
    if v.projects.len() < 2 && v.focus.is_none() {
        return Key::Flash(match v.projects.first() {
            Some(p) => format!("everyone is on {p}"),
            None => "no agents running".into(),
        });
    }
    let i = v.focus.as_ref().and_then(|f| v.projects.iter().position(|p| p == f)).map_or(0, |i| i + 1);
    let next = v.projects.get(i).cloned();
    v.focus_on(next);
    Key::Flash(v.focus.as_ref().map_or("all projects".into(), |p| format!("{p} in focus · f next · esc all")))
}

pub fn key(v: &mut View, code: KeyCode) -> Key {
    if v.den.whose().is_some() {
        return den::key(v, code);
    }
    if let Some(k) = play::key(v, code) {
        return k;
    }
    match code {
        KeyCode::Char('o') if !v.spots.is_empty() || v.all => {
            v.all = !v.all;
            Key::Done
        }
        KeyCode::Esc if v.all => {
            v.all = false;
            Key::Done
        }
        KeyCode::Esc if v.away.showing() => {
            v.away.close();
            Key::Done
        }
        KeyCode::Char('n') => next_need(v),
        KeyCode::Char('y') => copy(v),
        KeyCode::Char('f') => next_project(v),
        // (only where there is a sky over rooms)
        KeyCode::Char('i') if v.snug => Key::Flash("the islands need a bigger window (120x38)".into()),
        KeyCode::Char('i') if v.garden_on => {
            v.sky.turn();
            Key::Flash(format!("the sky: {}", v.sky.kind.title()))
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
        // from worker to worker, where they stand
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
        KeyCode::Tab | KeyCode::BackTab if !v.spots.is_empty() && v.sel.is_some() && !v.cabinet.is_empty() => {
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
        KeyCode::Esc if v.focus.is_some() => {
            v.focus_on(None);
            Key::Done
        }
        KeyCode::Enter => match &v.sel {
            Some(id) => {
                den::enter(v, id.clone());
                Key::Done
            }
            None => Key::Flash("pick an agent first (arrows, 1-9 or a click)".into()),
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
    if v.den.whose().is_some() {
        return den::click(v, col, row);
    }
    if v.play.covers() {
        return play::click(v, col, row);
    }
    // a project in the top line: into focus, or out of it
    if let Some((_, p)) = v.chips.iter().find(|(r, _)| row == r.y && col >= r.x && col < r.x + r.width).cloned() {
        let on = v.focus.as_ref() == Some(&p);
        v.focus_on((!on).then_some(p));
        return true;
    }
    let hit = v.hits.iter().find(|(r, _)| col >= r.x && col < r.x + r.width && row >= r.y && row < r.y + r.height).map(|h| h.1.clone());
    match hit {
        // "+N more"
        Some(id) if id.is_empty() => {
            v.all = true;
            true
        }
        // (out of the open list: to that worker)
        Some(id) => {
            // (a second click on the picked one goes in)
            if v.sel.as_ref() == Some(&id) && !v.all {
                den::enter(v, id);
            } else {
                v.sel = Some(id);
                v.all = false;
            }
            true
        }
        None if v.all => {
            v.all = false;
            true
        }
        // (something in the scene: the bell, a kiln, a lamp)
        None if play::click(v, col, row) => true,
        None => v.sel.take().is_some(),
    }
}

/// The wheel goes through the journal of an agent's page. True when it did.
pub fn wheel(v: &mut View, m: ratatui::crossterm::event::MouseEventKind) -> bool {
    use ratatui::crossterm::event::MouseEventKind::{ScrollDown, ScrollUp};
    let d = match m {
        ScrollDown => 2,
        ScrollUp => -2,
        _ => return false,
    };
    v.den.whose().is_some() && den::scroll(v, d) == Key::Done
}

/// The pointer moved to an absolute cell. True: what is under it has something to say.
pub fn hover(v: &mut View, col: u16, row: u16) -> bool {
    v.den.whose().is_none() && play::hover(v, col, row)
}

/// The footer's keys: the most useful first (a narrow one drops from the end).
pub fn hints(v: &View) -> &'static str {
    if v.den.whose().is_some() {
        den::HINTS
    } else if v.play.typing() {
        "type part of a task, a project or a branch · ↑↓ which · ⏎ go to it · esc close"
    } else if v.cabinet.is_empty() {
        "tab views"
    } else if v.all {
        "↑↓ pick · n next · y copy resume · f project · o or esc close the list"
    } else if v.sel.is_some() {
        if v.spots.is_empty() {
            "n next · y copy resume · ⏎ its page · esc close · ↑↓ pick · f project"
        } else {
            "n next · y copy resume · ⏎ its page · s snooze · ? keys · space pat · esc close · ←↑↓→ move"
        }
    } else if v.spots.is_empty() {
        "n who needs you · ↑↓ pick · 1-9 ticket · f project · tab views"
    } else if v.snug {
        "n who needs you · ? keys · ←↑↓→ pick · / find · o list · f project · tab views"
    } else {
        "n who needs you · ←↑↓→ or click pick · / find · ? all keys · f project · o list · tab views"
    }
}

/// Script keys for snapshots and tests: digits pick tickets, `d` ↓, `u` ↑, `A`: back after 42
/// minutes away, `z`: into the picked one's page (at rest there: no zoom). `:` and a key: that very
/// key (`:d` a duck, not ↓; `:/` then letters, up to `;`, types them); `~1.5;` what comes next began
/// so many seconds ago; `@30,12;` a click on that cell, `^30,12;` the pointer resting on it.
pub fn script(v: &mut View, keys: &str) {
    let mut it = keys.chars();
    while let Some(c) = it.next() {
        match c {
            'A' => {
                v.away.pretend(42.0 * 60.0);
                continue;
            }
            '~' | '@' | '^' => {
                let s: String = it.by_ref().take_while(|c| *c != ';').collect();
                let mut n = s.split(',').filter_map(|x| x.parse::<f64>().ok());
                let (a, b) = (n.next().unwrap_or(0.0), n.next().unwrap_or(0.0) as u16);
                match c {
                    '~' => v.play.ago(a),
                    '@' => _ = click(v, a as u16, b),
                    _ => _ = hover(v, a as u16, b),
                }
                continue;
            }
            ':' => {
                let Some(c) = it.next() else { return };
                let _ = key(v, KeyCode::Char(c));
                if c == '/' {
                    it.by_ref().take_while(|c| *c != ';').for_each(|c| drop(key(v, KeyCode::Char(c))));
                }
                continue;
            }
            _ => {}
        }
        let code = match c {
            'd' => KeyCode::Down,
            'u' => KeyCode::Up,
            'x' => KeyCode::Esc,
            'l' => KeyCode::Left,
            'r' => KeyCode::Right,
            't' => KeyCode::Tab,
            'z' => KeyCode::Enter,
            c => KeyCode::Char(c),
        };
        let _ = key(v, code);
    }
    v.den.settle();
}

#[cfg(test)]
mod tests;
