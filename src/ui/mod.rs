//! Screen, input and frame scheduling.
//! Data refresh every tick (2 s). Ambient frames at `fps` (default 12; `fps_unfocused` while
//! another window has focus) only when a garden is on screen; bursts at up to 30 fps for
//! one-shot event animations, capped at 300 burst frames per minute. Calm mode: one frame per
//! data refresh. All motion follows elapsed time, so the rate changes smoothness, not speed.
pub mod bee_life; // a resting bee's idle life (both looks)
pub mod bees;
pub mod canvas;
pub mod choreo;
mod closeup; // v2 closeup
pub mod color;
pub mod extras; // seasons, rain, rare visitors, the heirloom border, the week scene
pub mod garden;
#[cfg(test)]
mod golden;
pub mod hd; // HD: the Sky Garden
pub mod kitty;
pub mod lab; // the agent lab (Tokens page)
pub mod lantern;
pub mod motion;
#[cfg(test)]
mod scenes; // visual scenarios: every view in both gardens across moods, data and sizes // actor lifecycle + glides (docs/motion.md)
// v2 postcard
pub mod elder; // Elder Moss, on the Disk view's swing (both looks)
pub mod land;
pub mod pine; // the Cloud Pine's shape and light (both looks)
pub mod postcard;
pub mod rewind; // v2 rewind
pub mod sky;
pub mod skyclock;
pub mod tokens_view;
pub mod trails; // v2 trails
pub mod tree;
mod views;
pub mod vitals;
pub mod works; // 8 · the Rootworks: who needs you, about what, where
mod wyrm_art; // the Seedwyrm's five looks

use crate::config::Config;
use crate::model::Model;
use crate::progress::{RunEvent, Status};
use crate::sampler::{Sampler, free_space};
use canvas::Canvas;
use color::Palette;
use garden::{Bed, Garden, Sprout, St};
use ratatui::backend::{ClearType, WindowSize};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::crossterm::{execute, terminal};
use ratatui::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{self, Write};
use std::time::{Duration, Instant};

pub const VIEWS: [&str; 8] = ["ops", "machine", "runs", "timeline", "disk", "tokens", "both", "works"];
/// The token page's index in `VIEWS`.
pub const TOKENS: usize = 5;
/// The Machine view and the Tokens page on one page (`VIEWS`' "both").
pub const BOTH: usize = 6;
/// The Rootworks (`VIEWS`' "works"): the board of who needs you.
pub const WORKS: usize = 7;

/// `rootop --demo`: scripted garden (see demo.rs)
pub static DEMO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static OUT_BYTES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
// v2 postcard: a one-shot headless run starts no disk watcher or token reader (writes no caches)
pub static POSTCARD_QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
// v2 postcard end

/// Counts bytes sent to the terminal so the footer can show real output cost.
pub struct CountingWriter<W: Write> {
    inner: W,
    pub bytes: u64,
}
impl<W: Write> Write for CountingWriter<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(b)?;
        self.bytes += n as u64;
        OUT_BYTES.fetch_add(n as u64, std::sync::atomic::Ordering::Relaxed);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// The terminal, written to through crossterm; only its size is asked for here. crossterm opens
/// `/dev/tty` anew each time it is asked, and the size is checked before every frame and at every
/// data tick: 3% of all the CPU time in the Works.
struct Screen<W: Write>(CrosstermBackend<CountingWriter<W>>);
impl<W: Write> Write for Screen<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        Write::flush(&mut self.0)
    }
}
impl<W: Write> Backend for Screen<W> {
    type Error = io::Error;
    fn draw<'a, I: Iterator<Item = (u16, u16, &'a ratatui::buffer::Cell)>>(&mut self, content: I) -> io::Result<()> {
        self.0.draw(content)
    }
    fn append_lines(&mut self, n: u16) -> io::Result<()> {
        self.0.append_lines(n)
    }
    fn hide_cursor(&mut self) -> io::Result<()> {
        self.0.hide_cursor()
    }
    fn show_cursor(&mut self) -> io::Result<()> {
        self.0.show_cursor()
    }
    fn get_cursor_position(&mut self) -> io::Result<Position> {
        self.0.get_cursor_position()
    }
    fn set_cursor_position<P: Into<Position>>(&mut self, at: P) -> io::Result<()> {
        self.0.set_cursor_position(at)
    }
    fn clear(&mut self) -> io::Result<()> {
        self.0.clear()
    }
    fn clear_region(&mut self, what: ClearType) -> io::Result<()> {
        self.0.clear_region(what)
    }
    fn size(&self) -> io::Result<Size> {
        let mut s: libc::winsize = unsafe { std::mem::zeroed() };
        // SAFETY: `s` is what TIOCGWINSZ fills in
        let ok = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut s) } == 0;
        if ok && s.ws_col > 0 && s.ws_row > 0 { Ok(Size { width: s.ws_col, height: s.ws_row }) } else { self.0.size() }
    }
    fn window_size(&mut self) -> io::Result<WindowSize> {
        self.0.window_size()
    }
    fn flush(&mut self) -> io::Result<()> {
        Backend::flush(&mut self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Cpu,
    Mem,
    Disk,
    Name,
}

pub struct App {
    pub m: Model,
    pub pal: Palette,
    pub view: usize,
    pub prev_view: usize,
    pub view_t0: f64,
    pub paused: bool,
    pub calm: bool,
    pub show_all: bool,
    pub sort: Sort,
    pub filter: String,
    pub filtering: bool,
    pub expanded: HashSet<String>,
    pub collapsed: HashSet<String>,
    pub sel: usize,
    pub tick_secs: f64,
    pub start: Instant,
    pub t: f64,
    // eased scene inputs
    pub cpu_s: f32,
    pub level: i32,
    pub heat: f32,
    pub change_t: f64,
    cur_ld: i32,
    pub mem_s: f32,
    pub disk_s: f32,
    pub disk_low_s: f32,
    /// the Guardian Tree's data feed (model diffs → tree data + event triggers)
    tree_feed: tree::Feed,
    /// `--demo`: today's tokens and the big file the script acts
    demo_tok: Option<u64>,
    pub garden: Garden,
    pub cv: Canvas,
    pub beds: Vec<Bed>,
    pub right_x: i32,
    pub compact: bool,
    /// scene time of the last data tick (the header's live light turns amber when it's late)
    pub tick_at: f64,
    pub bursts: VecDeque<f64>,
    pub burst_until: f64,
    pub focused: bool,
    pub notify: HashSet<String>,
    pub disk: crate::disk::Disk,
    /// AI token usage reader, and the copy the views draw (refreshed on the data tick only)
    pub tokens: crate::tokens::Tokens,
    pub tok: crate::tokens::Summary,
    pub show_cost: bool,
    /// first phase seen per run file: any later phase turns the leaves teal
    pub phase0: HashMap<String, String>,
    pub tl_cursor: Option<usize>,
    pub tl_detail: bool,
    pub msg: Option<(String, f64)>,
    pub fs: crate::sys::Fs,
    pub fs_at: f64,
    pub frames: VecDeque<f64>,
    pub out_bytes: VecDeque<(f64, u64)>,
    pub disp: std::collections::HashMap<String, f32>, // eased run fractions
    pub started_popin: bool,
    /// the garden last drawn in the hellscape (eased heat over 2.5): a change crossfades
    pub garden_hot: bool,
    /// ... and the memory pressure it was drawn with (a step down crossfades)
    pub garden_pressure: u8,
    pub garden_low: bool,
    pub garden_burning: u64,
    /// the HUD pills' backdrops as drawn (scene px from, to; when), gliding to their text
    pub pill_span: [(f32, f32, f64); 2],
    pub ld_now: i32,
    /// kitty graphics: the garden and the water tower are sent as images when available
    pub caps: kitty::Caps,
    pub kitty_garden: kitty::Kitty,
    pub kitty_tower: kitty::Kitty,
    pub garden_rect: Option<Rect>,
    /// `g`: compact garden (default) or expanded
    pub garden_big: bool,
    /// layout memory: geometry only changes on resize, never with per-tick data. The AI row
    /// stays once agents have been seen; the Runs garden keeps room for the most table rows
    /// needed at this window size.
    pub ai_row: bool,
    pub run_need: ((u16, u16), u16),
    /// the most rows the run table has used at this size (what's below it never moves up/down)
    pub run_used: ((u16, u16), u16),
    pub script: Option<crate::demo::Demo>,
    /// terminal size at the last draw (cols, rows)
    pub term: (u16, u16),
    pub garden_rows: i32,
    /// the garden height the beds were last laid out for
    pub layout_rows: i32,
    /// the calendar season (from the local date, on the data tick): it tints the land, and says
    /// what lies on it (`extras::year`)
    pub season: garden::Season,
    pub demo: std::collections::HashMap<String, (St, f64)>,
    demo_k: usize,
    force_level: Option<i32>,
    demo_every: Option<f64>,
    demo_last: f64,
    stats: Option<(std::fs::File, f64, u64)>,
    pub ops_rows: Vec<Option<String>>,
    /// v2: agent sessions out of their bees' loops (waiting for you / your turn)
    pub bee_calls: bees::Memo,
    /// the Lantern: what needs you (data tick), when the pill appeared, the window title sent,
    /// OSC bytes to write after the next frame, OSC 9 merging, the `!` spotlight
    pub attn: crate::attention::Attention,
    pub attn_t0: f64,
    attn_title: String,
    attn_out: Vec<u8>,
    attn_notify: crate::attention::Notifier,
    attn_spot: Option<(String, f64)>,
    /// v2 closeup: `l` looks closer at one run
    pub closeup: closeup::Closeup,
    /// v2 rewind: the journal, and the past on screen while scrubbing / replaying
    pub rw: rewind::Rewind,
    /// 6 · tokens: the page's window, selection and open session
    pub tokv: tokens_view::View,
    /// the token reader runs (or the demo stands in for it)
    pub tokens_on: bool,
    /// the last page of a finished read. While an agent writes, every publish is a partial one
    /// first (`scanning`), so anything that ranks or counts days reads this page, not `tok.page`
    pub tok_settled: Option<std::sync::Arc<crate::tokens::page::Page>>,
    /// tests: the scenario sets `tok_settled` itself
    #[cfg(test)]
    pub tok_pinned: bool,
    /// thread CPU seconds spent in data ticks and in frames, and how many, since the last
    /// `ROOTOP_STATS` line (in-process cost: what the machine's load doesn't change)
    cost: (f64, u32, f64, u32, f64),
    /// the CPU reading at each drawn frame, the last few seconds (the CPU graph's live strip)
    pub live_cpu: VecDeque<(f64, f32)>,
    /// displayed numbers gliding between data ticks (bars, percentages; see `motion::Values`)
    pub vals: std::cell::RefCell<motion::Values>,
    /// HD: the Sky Garden's scene (its cached layer, the characters' play)
    pub hd: hd::Hd,
    /// the Tokens page shows ≈$ value (`[tokens] value`; `$` on that page toggles it)
    pub tok_value: bool,
    /// the Tokens page's jars as kitty images (today's jar, the week's shelf)
    pub kitty_tok: [kitty::Kitty; 2],
    /// after a publish the Tokens page's numbers glide until then (frames run meanwhile)
    pub tok_glide_until: f64,
    /// 8 · the Rootworks: its pick, cabinet order and picture (a kitty image of its own)
    pub works: works::View,
    pub kitty_works: kitty::Kitty,
    /// mouse reports are on (only while the Rootworks is shown: clicks pick drawers there, and
    /// everywhere else the terminal keeps its own text selection)
    pub mouse_on: bool,
}

/// CPU seconds this thread has used.
fn thread_cpu() -> f64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    ts.tv_sec as f64 + ts.tv_nsec as f64 * 1e-9
}

fn state_path() -> std::path::PathBuf {
    crate::config::expand("~/.cache/rootop/view")
}

impl App {
    fn new(mut cfg: Config, view: Option<usize>) -> Self {
        if DEMO.load(std::sync::atomic::Ordering::Relaxed) {
            // demo: no real projects (nothing private on screen); only the scripted one
            cfg.roots = vec![];
            cfg.progress = vec![];
        }
        let mut pal = Palette::detect(&cfg.color);
        pal.light = LIGHT.load(std::sync::atomic::Ordering::Relaxed);
        let tick = cfg.tick_secs;
        let calm = cfg.calm;
        let remembered = std::fs::read_to_string(state_path()).ok().and_then(|s| s.trim().parse::<usize>().ok()).filter(|v| *v < VIEWS.len());
        let view = view.map(|v| v.saturating_sub(1).min(VIEWS.len() - 1)).or(remembered).unwrap_or(2);
        // v2 postcard: `quiet` (POSTCARD_QUIET) takes the no-thread disk stand-in and no token reader
        let quiet = POSTCARD_QUIET.load(std::sync::atomic::Ordering::Relaxed);
        let disk = if DEMO.load(std::sync::atomic::Ordering::Relaxed) || quiet { crate::disk::Disk::demo() } else { crate::disk::Disk::start(&cfg) };
        let caps: kitty::Caps = { *CAPS.lock().unwrap() }; // one short lock (guards drop at statement end)
        let show_cost = cfg.tokens.cost;
        let cfg_tok_value = cfg.tokens.value;
        let demo = DEMO.load(std::sync::atomic::Ordering::Relaxed);
        let tokens_on = demo || !(quiet || !cfg.tokens.enabled || std::env::var("ROOTOP_TOKENS").map(|v| v == "0" || v == "off").unwrap_or(false));
        let mut garden = Garden::new();
        garden.extras.on = extras::On::from_cfg(&cfg.garden);
        garden.extras.held = std::env::var("ROOTOP_DEMO_SHOW").ok().filter(|_| demo).and_then(|v| extras::Held::parse(&v));
        let tokens = if demo {
            crate::tokens::Tokens::demo()
        } else if !tokens_on {
            crate::tokens::Tokens { sh: Default::default() }
        } else {
            crate::tokens::Tokens::start(cfg.roots.iter().map(|r| crate::config::expand(r).to_string_lossy().trim_end_matches('/').to_string()).collect())
        };
        land::set_hemisphere(&cfg.garden.hemisphere);
        App {
            m: Model::new(cfg),
            pal,
            view,
            prev_view: view,
            view_t0: -10.0,
            paused: false,
            calm,
            show_all: false,
            sort: Sort::Cpu,
            filter: String::new(),
            filtering: false,
            expanded: HashSet::new(),
            collapsed: HashSet::new(),
            sel: 0,
            tick_secs: tick,
            start: Instant::now(),
            t: 0.0,
            cpu_s: 0.0,
            level: 1,
            heat: 1.0,
            change_t: -9.0,
            cur_ld: 1,
            mem_s: 0.0,
            disk_s: 0.3,
            disk_low_s: 0.0,
            tree_feed: tree::Feed::default(),
            demo_tok: None,
            garden,
            cv: Canvas::new(1, 1),
            beds: vec![],
            right_x: 0,
            compact: false,
            tick_at: f64::NEG_INFINITY,
            bursts: VecDeque::new(),
            burst_until: 0.0,
            focused: true,
            notify: HashSet::new(),
            disk,
            tokens,
            tok: Default::default(),
            show_cost,
            phase0: HashMap::new(),
            tl_cursor: None,
            tl_detail: false,
            msg: None,
            fs: crate::sys::Fs::default(),
            fs_at: -100.0,
            frames: VecDeque::new(),
            out_bytes: VecDeque::new(),
            disp: Default::default(),
            started_popin: false,
            garden_hot: false,
            garden_pressure: 0,
            garden_low: false,
            garden_burning: 0,
            pill_span: [(0.0, 0.0, -1.0); 2],
            ld_now: 1,
            caps,
            kitty_garden: kitty::Kitty::new(caps, 7310),
            kitty_tower: kitty::Kitty::new(caps, 7311),
            garden_rect: None,
            garden_big: false,
            ai_row: false,
            run_need: ((0, 0), 0),
            run_used: ((0, 0), 0),
            term: (120, 30),
            script: if DEMO.load(std::sync::atomic::Ordering::Relaxed) { Some(crate::demo::Demo::new(0.0)) } else { None },
            garden_rows: 0,
            layout_rows: 0,
            season: garden::Season::now(),
            demo: Default::default(),
            demo_k: 0,
            force_level: std::env::var("ROOTOP_FORCE_LEVEL").ok().and_then(|v| v.parse().ok()),
            demo_every: std::env::var("ROOTOP_DEMO_EVERY").ok().and_then(|v| v.parse().ok()),
            demo_last: 0.0,
            stats: std::env::var("ROOTOP_STATS").ok().and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()).map(|f| (f, 0.0, 0)),
            ops_rows: vec![],
            bee_calls: Default::default(),
            attn: Default::default(),
            attn_t0: -10.0,
            attn_title: String::new(),
            attn_out: vec![],
            attn_notify: Default::default(),
            attn_spot: None,
            closeup: Default::default(),                                              // v2 closeup
            rw: rewind::Rewind::new(DEMO.load(std::sync::atomic::Ordering::Relaxed)), // v2 rewind
            tokv: Default::default(),
            cost: (0.0, 0, 0.0, 0, 0.0),
            live_cpu: VecDeque::with_capacity(160),
            vals: Default::default(),
            hd: hd::Hd::new(),
            tok_value: cfg_tok_value,
            tokens_on,
            tok_settled: None,
            #[cfg(test)]
            tok_pinned: false,
            kitty_tok: [kitty::Kitty::new(caps, 7312), kitty::Kitty::new(caps, 7313)],
            tok_glide_until: 0.0,
            works: works::View::open(!DEMO.load(std::sync::atomic::Ordering::Relaxed)),
            kitty_works: kitty::Kitty::patched(caps, 7314),
            mouse_on: false,
        }
    }

    /// Draw the garden as an image (kitty graphics) instead of half blocks?
    pub fn graphics(&self) -> bool {
        self.caps.graphics
    }
    /// Seconds between data readings: the tick, but in calm mode at most one a second (calm draws
    /// a frame per reading, so a fast `--hz` would undo its stillness).
    pub fn data_tick(&self) -> f64 {
        if self.calm { self.tick_secs.max(1.0) } else { self.tick_secs }
    }

    /// HD: the Sky Garden draws the garden at 4×8 scene px per cell. The layout (beds,
    /// labels, the HUD) stays in standard kitty px (2×4); the scene maps it at 2×.
    pub fn hd(&self) -> bool {
        self.caps.hd_on()
    }
    /// Tall, narrow panel: views stack vertically and the garden gets more height.
    pub fn portrait(&self) -> bool {
        let (c, r) = (self.term.0 as u32, self.term.1 as u32);
        r * 2 > c || (c < 100 && r >= 40)
    }
    /// Scene pixels per cell column / row in the current mode.
    /// The garden's ground line in a `w`×`h` px scene (the land shares the height out).
    pub fn ground_y(&self, w: i32, h: i32) -> i32 {
        let (pxc, pyr) = self.px_per_cell();
        land::layout(w, h, land::is_portrait(w, h, pxc, pyr), self.caps.density()).gy
    }
    pub fn px_per_cell(&self) -> (i32, i32) {
        if self.graphics() { (2, 4) } else { (1, 2) }
    }

    pub fn garden_visible(&self) -> bool {
        self.view == 1 || self.view == 2 || self.view == BOTH || (self.view == WORKS && self.works.garden_on)
    }

    /// The garden needs frames between data ticks (the week scene, once grown, does not).
    pub fn garden_moves(&self) -> bool {
        self.garden_visible() && !(self.view != WORKS && self.garden.extras.week.settled())
    }

    /// The Tokens page is on screen: its own view, or the lower half of "both".
    pub fn shows_tokens(&self) -> bool {
        self.view == TOKENS || self.view == BOTH
    }

    /// Target strain level from machine CPU, with hysteresis; thermal throttling forces On fire.
    fn update_level(&mut self) {
        let c = self.cpu_s;
        let th = [0.30, 0.75, 0.92];
        // (a forced level from the demo or ROOTOP_FORCE_LEVEL may be anything: keep it a level)
        let mut l = self.level.clamp(0, 3);
        let hyst = 0.025;
        while l < 3 && c > th[l as usize] + hyst {
            l += 1;
        }
        while l > 0 && c < th[(l - 1) as usize] - hyst {
            l -= 1;
        }
        if self.m.snap.thermal >= 2 {
            l = 3;
        }
        if let Some(f) = self.force_level {
            l = f.clamp(0, 3);
        }
        if self.rw.on {
            l = self.rw.level.clamp(0, 3); // v2 rewind
        }
        self.level = l;
    }

    /// Per-frame easing (all exponential in real time).
    fn ease(&mut self, dt: f32) {
        self.garden.calm = self.calm;
        self.garden.rewound = self.rw.on;
        self.hd.calm = self.calm;
        // 256 colours in half blocks: the land draws flat colours (graphics are always 24-bit)
        self.garden.flat = !self.pal.truecolor && !self.graphics();
        if self.garden.burst_req > self.burst_until && !self.calm {
            self.burst_until = self.garden.burst_req.min(self.t + 4.5);
        }
        rewind::frame(self); // v2 rewind
        self.garden.extras.gate = extras::gate(self);
        let k = |tau: f32| 1.0 - (-dt / tau).exp();
        let target = if self.rw.on {
            self.rw.cpu // v2 rewind
        } else if self.m.ticks >= 2 {
            self.m.snap.machine
        } else {
            self.cpu_s
        };
        self.cpu_s += (target - self.cpu_s) * k(1.2);
        self.update_level();
        let l = self.level as f32;
        self.heat += (l - self.heat) * k(0.65);
        if (l - self.heat).abs() < 0.01 {
            self.heat = l;
        }
        let ld = self.heat.round() as i32;
        if ld != self.cur_ld {
            self.cur_ld = ld;
            self.change_t = self.t;
        }
        self.ld_now = ld;
        let mt = if self.rw.on { self.rw.mem } else { self.m.snap.mem.pressure } as f32; // v2 rewind
        self.mem_s += (mt - self.mem_s) * k(0.55);
        let df = if self.fs.total > 0 { self.fs.free as f32 / self.fs.total as f32 } else { self.disk_s };
        self.disk_s += (df - self.disk_s) * k(0.6);
        let lowt = if df < 0.10 { 1.0 } else { 0.0 };
        self.disk_low_s += (lowt - self.disk_low_s) * k(0.25);
        for (key, v) in self.disp.iter_mut() {
            let target =
                self.m.tracker.projects.values().flat_map(|p| p.runs.iter()).find(|r| r.path.to_string_lossy() == *key).map(|r| r.frac() as f32).unwrap_or(*v);
            *v += (target - *v) * k(0.5);
        }
    }

    pub fn disp_frac(&self, key: &str, real: f32) -> f32 {
        *self.disp.get(key).unwrap_or(&real)
    }

    /// Lay out beds across the width: runs projects first, then idle beds, then the right strip.
    fn layout(&mut self, w: i32) {
        // (the garden height the terraces are decided for: a frame that finds another one
        // lays the beds out again before drawing them, see `views::garden_strip`)
        self.layout_rows = self.garden_rows;
        let w = w * self.px_per_cell().0; // scene pixels across
        let compact = w < 150;
        let strip = if compact { 26 } else { 36 };
        let right_x = w - strip;
        let avail = right_x - 3;
        struct P {
            name: String,
            runs: Vec<(String, St, f32, bool, String)>,
            sessions: u32,
            active: u32,
            cpu: f32,
        }
        // remember each run's first phase (a change of phase later is shown in teal)
        for pr in self.m.tracker.projects.values() {
            for r in &pr.runs {
                if !r.phase.is_empty() {
                    self.phase0.entry(r.path.to_string_lossy().to_string()).or_insert_with(|| r.phase.clone());
                }
            }
        }
        if self.phase0.len() > 4096 {
            self.phase0.clear();
        }
        let mut ps: Vec<P> = vec![];
        for g in &self.m.snap.projects {
            if g.scratch {
                continue;
            }
            let mut runs: Vec<(String, St, f32, bool, String)> = self
                .m
                .runs_for(&g.name)
                .map(|pr| {
                    pr.runs
                        .iter()
                        .map(|r| {
                            let st = views::garden_st(r.status);
                            (r.path.to_string_lossy().to_string(), st, r.frac() as f32, self.later_phase(r), r.label.clone())
                        })
                        .collect()
                })
                .unwrap_or_default();
            let has_work = g.procs.iter().any(|p| !crate::model::SHELLS.contains(&p.name.as_str()));
            if runs.is_empty() && !has_work && g.cc == 0 && !self.show_all {
                continue;
            }
            // one bee per agent session: sessions running here, or elsewhere but with jobs here
            let sessions = g.cc_sessions.max(g.agents.len() as u32);
            // never an empty garden: busy jobs without progress data get a sprout whose stage follows
            // how long they have run; idle projects with sessions get one or two sleeping seedlings
            if !runs.iter().any(|r| r.1 == St::Run || r.1 == St::Stall) {
                // motion: a job on show stays until it drops well under the bar (hysteresis), so
                // one hovering at it doesn't sink and pop in again and again
                let shown = |k: &str| self.beds.iter().any(|b| b.sprouts.iter().any(|s| s.key == k));
                for j in busy_jobs_kept(g, &shown).into_iter().take(8) {
                    runs.push(j);
                }
                if runs.is_empty() && sessions > 0 {
                    for k in 0..sessions.min(2) {
                        runs.push((format!("seed:{}:{k}", g.name), St::Stall, 0.0, false, "resting".into()));
                    }
                }
            }
            let active = if g.cc_cpu > 1.5 { ((g.cc_cpu / 6.0).ceil() as u32).min(sessions.max(1)) } else { 0 };
            ps.push(P { name: g.name.clone(), runs, sessions, active, cpu: g.cpu });
        }
        // idle projects whose runs are still shown (finished recently)
        for (name, pr) in &self.m.tracker.projects {
            if !ps.iter().any(|p| p.name == *name) && !pr.runs.is_empty() {
                let runs = pr
                    .runs
                    .iter()
                    .map(|r| {
                        let st = views::garden_st(r.status);
                        (r.path.to_string_lossy().to_string(), st, r.frac() as f32, self.later_phase(r), r.label.clone())
                    })
                    .collect();
                ps.push(P { name: name.clone(), runs, sessions: 0, active: 0, cpu: 0.0 });
            }
        }
        // motion: beds keep their order (a CPU flip between two projects never swaps them);
        // only a change in run count, or a new project, moves a bed
        let was = |n: &str| self.beds.iter().position(|b| b.name == n).unwrap_or(usize::MAX);
        ps.sort_by(|a, b| {
            b.runs.len().cmp(&a.runs.len()).then(was(&a.name).cmp(&was(&b.name))).then(b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal))
        });
        let bed_w = |n: usize, dx: i32| if n == 0 { 26 } else { 18 + (n as i32 - 1) * dx };
        let idle_min = 16;
        let mut dx = 15;
        let mut caps: Vec<usize> = ps.iter().map(|p| p.runs.len()).collect();
        let mut keep = ps.len();
        let total =
            |caps: &[usize], keep: usize, dx: i32| -> i32 { caps[..keep].iter().map(|&n| if n == 0 { idle_min } else { bed_w(n, dx) } + 3).sum::<i32>() };
        if total(&caps, keep, dx) > avail {
            dx = 13;
        }
        while keep > 1 && total(&caps, keep, dx) > avail {
            keep -= 1;
        }
        // cap sprouts in the biggest bed
        while keep > 0 && total(&caps, keep, dx) > avail && caps[0] > 1 {
            caps[0] -= 1;
        }
        let extra = (avail - total(&caps, keep, dx)).max(0);
        let n_idle = caps[..keep].iter().filter(|&&n| n == 0).count() as i32;
        let mut beds = vec![];
        let mut x = 3;
        for (pi, p) in ps.iter().take(keep).enumerate() {
            let n = caps[pi];
            let mut wdt = if n == 0 { idle_min } else { bed_w(n, dx) };
            if n == 0 && n_idle > 0 {
                wdt = (wdt + extra / n_idle).min(30);
            }
            // front row first; when there is height to spare, overflow goes on a terrace behind
            let prio = |s: St| match s {
                St::Dead => 0,
                St::Stall => 1,
                St::Run => 2,
                St::Done => 3,
            };
            let order: Vec<&String> = p.runs.iter().map(|r| &r.0).collect();
            let mut ranked: Vec<&(String, St, f32, bool, String)> = p.runs.iter().collect();
            ranked.sort_by_key(|r| (prio(r.1), order.iter().position(|k| *k == &r.0)));
            let scene_h = self.garden_rows.max(1) * self.px_per_cell().1;
            let terrace_ok = n > 0 && self.ground_y(w, scene_h) >= 34;
            let back_n = if terrace_ok { (ranked.len().saturating_sub(n)).min(n.saturating_sub(1).max(1)) } else { 0 };
            let mut front: Vec<&(String, St, f32, bool, String)> = ranked.iter().take(n).cloned().collect();
            let mut back: Vec<&(String, St, f32, bool, String)> = ranked.iter().skip(n).take(back_n).cloned().collect();
            front.sort_by_key(|r| order.iter().position(|k| *k == &r.0));
            back.sort_by_key(|r| order.iter().position(|k| *k == &r.0));
            let t_now = self.t;
            let mk = |r: &(String, St, f32, bool, String), x: i32| Sprout {
                key: r.0.clone(),
                x,
                i: stable_i(&r.0),
                st: self.demo.get(&r.0).filter(|d| t_now < d.1).map(|d| d.0).unwrap_or(r.1),
                frac: self.disp_frac(&r.0, r.2),
                lbfgs: r.3 || self.demo.get(&format!("{}#lbfgs", r.0)).map(|d| t_now < d.1).unwrap_or(false),
                health: self.m.runs_for(&p.name).and_then(|pr| pr.runs.iter().find(|x| x.path.to_string_lossy() == r.0)).map(|x| x.health).unwrap_or_default(),
            };
            let sprouts: Vec<Sprout> = front.iter().enumerate().map(|(i, r)| mk(r, x + 4 + i as i32 * dx)).collect();
            if !back.is_empty() {
                let bs: Vec<Sprout> = back.iter().enumerate().map(|(i, r)| mk(r, x + 4 + dx / 2 + i as i32 * dx)).collect();
                let bx1 = bs.last().map(|s| s.x + 14).unwrap_or(x + wdt - 1).min(x + wdt - 1);
                beds.push(Bed {
                    name: format!("{}#terrace", p.name),
                    x0: x + 1,
                    x1: bx1,
                    sprouts: bs,
                    bees_fly: 0,
                    bees_rest: 0,
                    idle: false,
                    hidden: 0,
                    lift: 14,
                    calls: vec![],
                });
            }
            beds.push(Bed {
                name: p.name.clone(),
                x0: x,
                x1: x + wdt - 1,
                sprouts,
                bees_fly: p.active,
                bees_rest: p.sessions.saturating_sub(p.active),
                idle: n == 0,
                hidden: p.runs.len() - (n + back.len()).min(p.runs.len()),
                lift: 0,
                calls: self.bee_calls.for_bed(&p.name),
            });
            x += wdt + 3;
        }
        self.beds = beds;
        // v2 trails: silk threads from agent sessions to the runs their processes started
        {
            let procs: Vec<(&str, i32, &str)> =
                self.m.snap.projects.iter().flat_map(|g| g.procs.iter().filter_map(move |p| p.agent.as_deref().map(|a| (g.name.as_str(), p.pid, a)))).collect();
            let keys: Vec<(&str, String, Option<i32>, bool)> = self
                .m
                .tracker
                .projects
                .iter()
                .flat_map(|(n, pr)| {
                    pr.runs.iter().map(move |r| (n.as_str(), r.path.to_string_lossy().to_string(), r.pid, r.status == crate::progress::Status::Running))
                })
                .collect();
            let runs: Vec<(&str, &str, Option<i32>, bool)> = keys.iter().map(|k| (k.0, k.1.as_str(), k.2, k.3)).collect();
            let mut links = trails::links(&procs, &runs);
            if let Some(d) = self.script.as_ref() {
                links.push((crate::demo::LINKED_SESSION.into(), d.linked_run()));
            }
            self.garden.trails.links = links
                .into_iter()
                .map(|(s, k)| {
                    let fy = format!("{k}#fy"); // the stem tip's key in the garden's position memo
                    (s, k, fy)
                })
                .collect();
        }
        self.right_x = right_x;
        self.compact = compact;
        // v2 sky clock: the runs' predicted finishes, on the sun's arc
        let feed: Vec<(String, &str, Option<f64>, crate::progress::Status, bool)> = self
            .m
            .tracker
            .projects
            .iter()
            .flat_map(|(n, pr)| pr.runs.iter().map(move |r| (r.path.to_string_lossy().to_string(), n.as_str(), r.eta(), r.status, r)))
            .map(|(k, n, e, s, r)| (k, n, e, s, self.later_phase(r)))
            .collect();
        let feed = feed.iter().map(|f| skyclock::Feed { key: &f.0, proj: f.1, eta: f.2, status: f.3, teal: f.4 });
        self.garden.sky_clock.feed(self.t, self.m.snap.when, feed);
    }

    fn sprout_x(&self, key: &str) -> Option<i32> {
        self.beds.iter().flat_map(|b| b.sprouts.iter()).find(|s| s.key == key).map(|s| s.x)
    }

    fn handle_run_events(&mut self) {
        let evs = self.m.run_events.clone();
        let t = self.t;
        for e in evs {
            let budget_ok = self.burst_ok();
            match &e {
                RunEvent::New(_, k) => {
                    self.disp.insert(k.clone(), 0.0);
                    if let Some(x) = self.sprout_x(k)
                        && budget_ok
                        && self.started_popin
                    {
                        self.garden.ev_plant(k, x, t);
                        self.burst(1.7);
                    }
                }
                RunEvent::Stage(_, k, st) => {
                    if let Some(x) = self.sprout_x(k)
                        && budget_ok
                    {
                        self.garden.ev_stage(k, x, *st, t);
                        self.burst(0.5);
                    }
                }
                RunEvent::Phase(_, k, _) => {
                    if let Some(x) = self.sprout_x(k)
                        && budget_ok
                    {
                        self.garden.ev_phase(k, x, t);
                        self.burst(0.6);
                    }
                }
                RunEvent::Finished(p, k) => {
                    let p0 = self.disp_frac(k, 0.9).min(0.98);
                    if let Some(x) = self.sprout_x(k) {
                        if budget_ok {
                            self.garden.ev_finish(k, x, p0, t);
                            self.burst(1.5);
                        }
                        if !self.calm {
                            // the Seedwyrm carries a seed to this run's bed (choreographed)
                            self.garden.ev_tree(choreo::Kind::Wyrm, t, Some(x as f32 + 5.0));
                        }
                    }
                    if self.m.cfg.notify {
                        notify("rootop", &format!("{p}: a run finished"));
                    }
                }
                RunEvent::Stalled(p, k) => {
                    if let Some(x) = self.sprout_x(k) {
                        self.garden.ev_stall(x, t);
                    }
                    if self.m.cfg.notify {
                        notify("rootop", &format!("{p}: a run looks stalled"));
                    }
                }
                RunEvent::Wilted(_, k) => {
                    if let Some(x) = self.sprout_x(k) {
                        let stage = self.beds.iter().flat_map(|b| b.sprouts.iter()).find(|s| &s.key == k).map(|s| stage_of(s.frac)).unwrap_or(2);
                        if budget_ok {
                            self.garden.ev_wilt(k, x, stage, t);
                            self.burst(1.3);
                        }
                    }
                }
                RunEvent::BatchComplete(p, d) => {
                    let beds = self.beds.clone();
                    self.garden.ev_batch(&beds, p, format!("✿ batch complete · {}", crate::fmt::dur(*d)), t);
                    self.burst(4.5);
                    if self.notify.contains(p) || self.m.cfg.notify {
                        notify("rootop", &format!("{p}: batch complete ({})", crate::fmt::dur(*d)));
                        self.notify.remove(p);
                    }
                }
                RunEvent::Resumed(..) => {}
                RunEvent::Health(_, k, _) => {
                    // the neighbours turn to look (the sprout's own look is drawn from its health)
                    if let Some(x) = self.sprout_x(k) {
                        self.garden.ev_stall(x, t);
                    }
                }
            }
        }
    }

    /// A new data rate (`+` / `-`): the model's history keeps its seconds.
    fn set_tick(&mut self, t: f64) {
        self.tick_secs = t;
        self.m.set_tick(t);
        self.flash(&format!("refresh {}", crate::config::rate_label(t)));
    }

    fn burst_ok(&mut self) -> bool {
        let t = self.t;
        while self.bursts.front().map(|&b| t - b > 60.0).unwrap_or(false) {
            self.bursts.pop_front();
        }
        !self.calm && self.bursts.len() < 300
    }
    fn burst(&mut self, secs: f64) {
        self.burst_until = self.burst_until.max(self.t + secs.min(4.5));
    }

    /// The rest of a data tick once the sample is in and the demo has acted, in the live loop's
    /// order: disk, layout, events, the tree and the Lantern, the startup pop-in. The live loop,
    /// the golden and scenario harnesses and the postcard all tick through here, so they cannot
    /// drift apart.
    pub(crate) fn settle_tick(&mut self, cols: i32) {
        self.disk.poll(self.fs);
        self.layout(cols);
        for b in &self.beds {
            for s in &b.sprouts {
                self.disp.entry(s.key.clone()).or_insert(s.frac);
            }
        }
        rewind::tick(self); // v2 rewind
        self.handle_run_events();
        self.tree_tick();
        self.attention_tick();
        // motion: from the first tick, so the sprouts drawn under the startup fade are the ones
        // that then pop in (not shown, hidden, then risen)
        if self.m.ticks >= 1 {
            self.startup_popin();
        }
    }

    fn startup_popin(&mut self) {
        if self.started_popin || self.beds.is_empty() {
            return;
        }
        self.started_popin = true;
        let mut i = 0;
        let beds = self.beds.clone();
        for b in &beds {
            for s in &b.sprouts {
                if !self.calm {
                    self.garden.ev_popin(&s.key, self.t + 0.6 + i as f64 * 0.12);
                }
                i += 1;
            }
        }
        if !self.calm {
            self.burst(0.6 + i as f64 * 0.12 + 0.5);
        }
    }

    fn key(&mut self, code: KeyCode, mods: KeyModifiers) -> bool {
        self.works.touch(crate::tokens::util::now());
        extras::week::touched(self);
        if self.filtering {
            match code {
                KeyCode::Esc => {
                    self.filtering = false;
                    self.filter.clear();
                }
                KeyCode::Enter => self.filtering = false,
                KeyCode::Backspace => {
                    self.filter.pop();
                }
                KeyCode::Char(c) => self.filter.push(c),
                _ => {}
            }
            return false;
        }
        // 8 · the Rootworks, a name being typed: every letter is part of it
        if self.view == WORKS && self.works.play.typing() && !mods.contains(KeyModifiers::CONTROL) {
            let _ = works::key(&mut self.works, code);
            return false;
        }
        // the week scene: v opens and closes it (before rewind, which it gives way to)
        if extras::week::key(self, code, mods) {
            return false;
        }
        // v2 rewind: [ ] \ R (and Esc while rewound)
        if rewind::key(self, code) {
            return false;
        }
        // 6 · tokens: ←→ window, ↑↓ select, ⏎ / Esc session detail
        if self.shows_tokens() && tokens_view::key(&mut self.tokv, code) {
            return false;
        }
        // 8 · the Rootworks: 1-9 tickets, n next, arrows pick, ⏎ details, y copy, f project, Esc
        // (and the scene's own: ? lists them; ctrl-c is not its `c`)
        if self.view == WORKS && !mods.contains(KeyModifiers::CONTROL) {
            match works::key(&mut self.works, code) {
                works::Key::Pass => {}
                works::Key::Done => return false,
                works::Key::Flash(m) => {
                    self.flash(&m);
                    return false;
                }
                works::Key::Copy(s, say) => {
                    // (the terminal's own clipboard escape, written after the next frame)
                    self.attn_out.extend(works::resume::osc52(&s));
                    self.flash(&say);
                    return false;
                }
                works::Key::Details(id) => {
                    self.tokv.open = Some(id);
                    self.switch(TOKENS);
                    return false;
                }
            }
        }
        match code {
            KeyCode::Char('q') => return true,
            KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => return true,
            KeyCode::Tab => self.switch((self.view + 1) % VIEWS.len()),
            KeyCode::BackTab => self.switch((self.view + VIEWS.len() - 1) % VIEWS.len()),
            KeyCode::Char(c @ '1'..='8') => self.switch(c as usize - '1' as usize),
            KeyCode::Char('p') => {
                self.paused = !self.paused;
                self.flash(if self.paused { "paused" } else { "resumed" });
            }
            KeyCode::Char('+') | KeyCode::Char('=') => {
                // faster: the next step down the ladder (… 2s, 1s, 2hz, 4hz, 8hz, 12hz, 24hz, 30hz, 60hz)
                let t = crate::config::TICKS.iter().rev().find(|&&x| x < self.tick_secs - 1e-9).copied().unwrap_or(crate::config::MIN_TICK);
                self.set_tick(t);
            }
            KeyCode::Char('-') | KeyCode::Char('_') => {
                let t = crate::config::TICKS.iter().find(|&&x| x > self.tick_secs + 1e-9).copied().unwrap_or(10.0);
                self.set_tick(t);
            }
            KeyCode::Char('z') => {
                self.calm = !self.calm;
                self.flash(if self.calm { "calm mode: animations off" } else { "calm mode off" });
            }
            KeyCode::Char('a') => self.show_all = !self.show_all,
            KeyCode::Char('g') => {
                self.garden_big = !self.garden_big;
                self.flash(if self.garden_big { "garden expanded (g to shrink)" } else { "garden compact (g to expand)" });
            }
            KeyCode::Char('$') if self.shows_tokens() => {
                self.tok_value = !self.tok_value;
                self.flash(if self.tok_value { "≈$ value at API list prices on (not a bill: subscriptions don't pay these)" } else { "≈$ value off" });
            }
            KeyCode::Char('$') => {
                self.show_cost = !self.show_cost;
                self.flash(if self.show_cost { "≈$ API-equivalent estimates on (subscriptions don't pay these)" } else { "cost estimates off" });
            }
            KeyCode::Char('E') => self.demo_event(),
            KeyCode::Char('!') => {
                self.jump_to_need();
                self.closeup_on_need(); // v2 closeup
            }
            // v2 closeup: l looks closer, ←/→ step through the runs, esc leaves
            KeyCode::Char('l') => self.closeup_toggle(),
            KeyCode::Left if self.closeup.on() && self.garden_visible() => self.closeup_step(-1),
            KeyCode::Right if self.closeup.on() && self.garden_visible() => self.closeup_step(1),
            KeyCode::Esc if self.garden_visible() && self.closeup_esc() => {}
            // v2 closeup end
            KeyCode::Char('s') if self.view == 0 => {
                self.sort = match self.sort {
                    Sort::Cpu => Sort::Mem,
                    Sort::Mem => Sort::Disk,
                    Sort::Disk => Sort::Name,
                    Sort::Name => Sort::Cpu,
                }
            }
            KeyCode::Char('/') if self.view == 0 => {
                self.filtering = true;
                self.filter.clear();
            }
            KeyCode::Esc => {
                self.filter.clear();
                self.tl_detail = false;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                // Ops: jump between project rows only
                let mut i = self.sel;
                while i > 0 {
                    i -= 1;
                    if self.view != 0 || self.ops_rows.get(i).map(|r| r.is_some()).unwrap_or(false) {
                        self.sel = i;
                        break;
                    }
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let mut i = self.sel;
                while i + 1 < self.ops_rows.len().max(if self.view == 0 { 0 } else { usize::MAX }) {
                    i += 1;
                    if self.view != 0 || self.ops_rows.get(i).map(|r| r.is_some()).unwrap_or(false) {
                        self.sel = i;
                        break;
                    }
                }
            }
            KeyCode::Left if self.view == 3 => {
                let n = self.m.timeline.len();
                let c = self.tl_cursor.unwrap_or(n.saturating_sub(1));
                self.tl_cursor = Some(c.saturating_sub(1));
            }
            KeyCode::Right if self.view == 3 => {
                let n = self.m.timeline.len();
                let c = self.tl_cursor.unwrap_or(n.saturating_sub(1));
                self.tl_cursor = if c + 1 >= n { None } else { Some(c + 1) };
            }
            KeyCode::Enter => match self.view {
                0 => views::ops_toggle(self),
                1 if self.tok.any() => self.switch(TOKENS), // the AI row opens the token page
                3 => self.tl_detail = !self.tl_detail,
                _ => {}
            },
            KeyCode::Char('n') if self.view == 2 => {
                let names: Vec<String> =
                    self.m.tracker.projects.iter().filter(|(_, p)| p.runs.iter().any(|r| r.status != Status::Done)).map(|(k, _)| k.clone()).collect();
                for n in &names {
                    if !self.notify.insert(n.clone()) {
                        self.notify.remove(n);
                    }
                }
                let on = names.iter().any(|n| self.notify.contains(n));
                self.flash(if on { "will notify when the batch finishes" } else { "batch notification off" });
            }
            _ => {}
        }
        false
    }

    /// Debug/acceptance helper: play the next event animation on an on-screen sprout
    /// (visual only; nothing about the real runs changes).
    fn demo_event(&mut self) {
        let sprouts: Vec<Sprout> = self.beds.iter().flat_map(|b| b.sprouts.iter().cloned()).collect();
        if sprouts.is_empty() {
            return;
        }
        let k = self.demo_k;
        self.demo_k += 1;
        let sp = &sprouts[k % sprouts.len()];
        let t = self.t;
        if !self.burst_ok() {
            self.flash("burst budget reached: end state drawn directly");
        }
        let ok = self.burst_ok();
        match k % 9 {
            0 => {
                if ok {
                    self.garden.ev_plant(&sp.key, sp.x, t);
                    self.burst(1.7);
                }
                self.flash("demo: new run (seed drop)");
            }
            1 => {
                if ok {
                    self.garden.ev_stage(&sp.key, sp.x, stage_of(sp.frac), t);
                    self.burst(0.5);
                }
                self.flash("demo: stage crossed");
            }
            2 => {
                if ok {
                    self.garden.ev_phase(&sp.key, sp.x, t);
                    self.burst(0.6);
                }
                self.demo.insert(format!("{}#lbfgs", sp.key), (St::Run, t + 30.0));
                self.flash("demo: phase change");
            }
            3 => {
                if ok {
                    self.garden.ev_finish(&sp.key, sp.x, sp.frac.min(0.98), t);
                    self.burst(1.5);
                }
                self.demo.insert(sp.key.clone(), (St::Done, t + 30.0));
                self.flash("demo: run finished");
            }
            4 => {
                self.garden.ev_stall(sp.x, t);
                self.demo.insert(sp.key.clone(), (St::Stall, t + 30.0));
                self.flash("demo: run stalled");
            }
            5 => {
                if ok {
                    self.garden.ev_wilt(&sp.key, sp.x, stage_of(sp.frac), t);
                    self.burst(1.3);
                }
                self.demo.insert(sp.key.clone(), (St::Dead, t + 30.0));
                self.flash("demo: run wilted");
            }
            v @ (7 | 8) => {
                use extras::visitors::Guest;
                let who = if v == 7 { Guest::Whale } else { Guest::Tortoise };
                let ex = &mut self.garden.extras;
                // (in calm, without room or with one on its way it does not come: say so)
                let line = match (ex.on.visitors, ex.visitors.call(who, t, &ex.gate)) {
                    (false, _) => "demo: rare visitors are switched off".to_string(),
                    (_, true) => format!("demo: {}", who.name()),
                    (_, false) => format!("demo: {} can't come now", who.name()),
                };
                self.flash(&line);
            }
            _ => {
                let beds = self.beds.clone();
                if let Some(b) = beds.first() {
                    for s in &b.sprouts {
                        self.demo.insert(s.key.clone(), (St::Done, t + 30.0));
                    }
                    self.garden.ev_batch(&beds, &b.name, "✿ batch complete · demo".into(), t);
                    self.burst(4.5);
                }
                self.flash("demo: batch complete");
            }
        }
        let w = self.cv.w;
        self.layout(w.max(40));
    }

    /// A run in a later phase than its first (e.g. Adam → L-BFGS, warmup → train): teal leaves.
    /// A phase named like L-BFGS always counts.
    pub fn later_phase(&self, r: &crate::progress::Run) -> bool {
        let p = r.phase.to_lowercase();
        if p.contains("lbfgs") || p.contains("l-bfgs") {
            return true;
        }
        !r.phase.is_empty() && self.phase0.get(r.path.to_string_lossy().as_ref()).map(|f| *f != r.phase).unwrap_or(false)
    }

    /// Data tick: what the Guardian Tree shows, and its events (from model diffs).
    fn tree_tick(&mut self) {
        let now = self.m.snap.when;
        self.season = garden::Season::at(now);
        let (cats, recent) = self.disk.glance(self.fs);
        // per-agent split of today's tokens
        let mut split: Vec<(String, u64)> = vec![];
        for (agent, _, v) in &self.tok.total.models_today {
            match split.iter_mut().find(|s| &s.0 == agent) {
                Some(s) => s.1 += v,
                None => split.push((agent.clone(), *v)),
            }
        }
        let sum: u64 = split.iter().map(|s| s.1).sum::<u64>().max(1);
        let tok_split = split.iter().map(|(a, v)| (tree::agent_tint(a), *v as f32 / sum as f32)).collect();
        // live sessions commute between their bed and the rim
        let sessions = self
            .tok
            .sessions
            .iter()
            .filter(|s| s.rate > 0.0 && now - s.last_ts < 120.0 && !matches!(s.state, crate::tokens::AgentState::Waiting | crate::tokens::AgentState::YourTurn))
            // v2 trails: sessions whose tool calls we can see fly their work instead (trails.rs)
            .filter(|s| s.activity == crate::tokens::state::Activity::None)
            .map(|s| {
                let bed = self.beds.iter().find(|b| b.name == s.project && b.lift == 0).map(|b| (b.x0 + b.x1) / 2);
                (tree::agent_tint(&s.agent), (s.rate / 20_000.0).min(1.0), bed)
            })
            .collect();
        let raw = tree::Raw {
            t: now,
            mem: self.m.snap.mem,
            cats,
            total: self.fs.total,
            recent: recent.iter().map(|r| (r.0.as_str(), r.1, r.2)).collect(),
            tok_today: self.demo_tok.unwrap_or_else(|| self.tok.total.today.work()),
            tok_split,
            sessions,
        };
        let (d, evs) = self.tree_feed.update(raw);
        self.garden.tree_data = d;
        if !self.calm && self.m.ticks >= 2 {
            for k in evs {
                self.garden.ev_tree(k, self.t, None);
            }
        }
        extras::tick(self); // last: it reads the season, the runs and the tokens of this tick
    }

    /// Copy the token summary for drawing (data tick only, so token visuals never add frames).
    pub fn refresh_tokens(&mut self) {
        if self.script.is_some() {
            let when = self.m.snap.when;
            self.tokens.tick_demo(when, self.script.as_ref().map(|d| d.phase(when)).unwrap_or(0.0));
        }
        if let Ok(g) = self.tokens.sh.lock() {
            // the reader replaces the whole summary (with a new page) on each publish, every second
            // or two: between publishes there is nothing new, so the 16 Hz tick copies nothing
            let fresh = !std::sync::Arc::ptr_eq(&self.tok.page, &g.page);
            // a new page on the Tokens view: its numbers and honey glide there (frames run until
            // every value has arrived; the first ones are asked for here)
            if fresh && self.shows_tokens() {
                self.tok_glide_until = self.t + 0.2;
            }
            if fresh || self.tok.ready != g.ready {
                self.tok = g.clone();
            }
        }
        #[cfg(test)]
        let pinned = self.tok_pinned;
        #[cfg(not(test))]
        let pinned = false;
        if self.tok.ready && !self.tok.scanning && !pinned && !self.tok_settled.as_ref().is_some_and(|p| std::sync::Arc::ptr_eq(p, &self.tok.page)) {
            self.tok_settled = Some(self.tok.page.clone());
        }
        self.bee_calls.update(&self.tok.sessions, self.m.snap.when, self.t);
        self.garden.trails.update(&self.tok.sessions, self.m.snap.when, self.t); // v2 trails
    }

    /// `--demo`: advance the script and let it act the strain, memory and disk states.
    fn act_demo(&mut self) {
        let Some(d) = self.script.as_mut() else { return };
        let now = self.m.snap.when;
        let mut a = d.step(&mut self.m, now);
        // ROOTOP_DEMO_LEVEL=0..3 holds one strain level (CPU measurements per level)
        if let Some(l) = std::env::var("ROOTOP_DEMO_LEVEL").ok().and_then(|v| v.parse::<i32>().ok()) {
            a.level = l.clamp(0, 3);
        }
        self.force_level = Some(a.level);
        self.m.snap.mem.pressure = a.mem;
        // act the CPU reading too, so the HUD and thermometer agree with the acted level
        self.m.snap.machine = [0.18, 0.55, 0.85, 0.97][a.level.clamp(0, 3) as usize];
        // a generic cast: the demo project with two agent sessions (bees), and three other apps (weeds)
        let busy = [0.25f32, 0.6, 0.85, 0.97][a.level.clamp(0, 3) as usize];
        self.m.snap.projects = vec![demo_group(now, a.level)];
        self.m.snap.others = ["render", "browser", "editor"]
            .iter()
            .zip([busy * 190.0, 15.0 + busy * 45.0, 4.0 + busy * 40.0])
            .map(|(n, c)| crate::collect::OtherApp { name: n.to_string(), cpu: c, mem: 800_000_000, n: 1 })
            .collect();
        self.fs.total = 500_000_000_000; // a generic 500 GB disk
        self.fs.free = (self.fs.total as f64 * a.disk_free as f64) as u64;
        // the tree's scripted events ride on the real counters
        self.m.snap.mem.swapin_bytes += a.swap_in;
        self.m.snap.mem.swapout_bytes += a.swap_out;
        self.demo_tok = Some(a.tokens);
        if let Some(p) = a.big_file
            && let Ok(mut g) = self.disk.sh.lock()
        {
            g.recent.retain(|r| !r.path.contains("demo-dataset-"));
            g.recent.insert(0, crate::disk::Recent { path: p, size: 3_600_000_000, mtime: now, seen: now });
        }
        extras::act_demo(self);
    }

    fn switch(&mut self, v: usize) {
        if v != self.view {
            extras::week::leaving(self, v);
            self.prev_view = self.view;
            self.view = v;
            self.view_t0 = self.t;
            self.sel = 0;
            crate::disk::DISK_VISIBLE.store(v == 4, std::sync::atomic::Ordering::Relaxed);
            let _ = std::fs::create_dir_all(crate::config::expand("~/.cache/rootop"));
            let _ = std::fs::write(state_path(), v.to_string());
            if !self.calm {
                self.burst(0.2);
            }
        }
    }

    pub fn flash(&mut self, s: &str) {
        self.msg = Some((s.to_string(), self.t));
    }
    /// A footer message that stays `secs` (the footer shows a message for 3 s from its stamp).
    pub fn flash_for(&mut self, s: &str, secs: f64) {
        self.msg = Some((s.to_string(), self.t + (secs - 3.0).max(0.0)));
    }
}

/// `--demo`: the demo project's processes, entirely synthetic. Two agent sessions: ◆a3f9c1 runs
/// the training workers, ◆7be204 a front-end build and the tests. Values drift slowly with the clock.
fn demo_group(now: f64, level: i32) -> crate::collect::ProjectGroup {
    use crate::collect::{AgentUse, ProcRow};
    let base = [0.62f32, 0.74, 0.86, 0.93][level.clamp(0, 3) as usize];
    let wave = |k: f64, per: f64| (0.5 + 0.5 * ((now / per) + k * 1.7).sin()) as f32;
    let mut procs: Vec<ProcRow> = (0..5)
        .map(|i| {
            let kf = i as f64;
            ProcRow {
                pid: 48211 + i * 7,
                name: "python3".into(),
                detail: format!("train.py --lr {} --seed {}", ["3e-4", "3e-4", "1e-4", "1e-4", "3e-5"][i as usize], i % 2),
                cpu: 100.0 * (base + (0.98 - base) * wave(kf, 23.0)),
                mem: 300_000_000 + (300_000_000.0 * wave(kf + 3.0, 41.0)) as u64,
                rd: 40_000.0 * wave(kf, 7.0),
                wr: 1_500_000.0 * wave(kf + 1.0, 11.0),
                cpu_secs: 3.0 * 3600.0 * 0.8,
                up_secs: 3.0 * 3600.0 - kf * 140.0,
                threads: Some(14 + i as u32),
                cwd: String::new(),
                agent: Some("a3f9c1".into()),
            }
        })
        .collect();
    procs.push(ProcRow {
        pid: 51904,
        name: "node".into(),
        detail: "vite build".into(),
        cpu: 30.0 + 18.0 * wave(9.0, 13.0),
        mem: 410_000_000,
        rd: 900_000.0 * wave(2.0, 5.0),
        wr: 300_000.0,
        cpu_secs: 95.0,
        up_secs: 240.0,
        threads: Some(11),
        cwd: String::new(),
        agent: Some("7be204".into()),
    });
    procs.push(ProcRow {
        pid: 51960,
        name: "pytest".into(),
        detail: "-q tests/".into(),
        cpu: 6.0 + 8.0 * wave(5.0, 9.0),
        mem: 150_000_000,
        rd: 20_000.0,
        wr: 4_000.0,
        cpu_secs: 12.0,
        up_secs: 75.0,
        threads: Some(3),
        cwd: String::new(),
        agent: Some("7be204".into()),
    });
    let agent = |id: &str, pid: i32| {
        let mine: Vec<&ProcRow> = procs.iter().filter(|p| p.agent.as_deref() == Some(id)).collect();
        AgentUse {
            kind: "claude-code".into(),
            session: id.into(),
            agent_pid: pid,
            procs: mine.len() as u32,
            cpu: mine.iter().map(|p| p.cpu).sum(),
            mem: mine.iter().map(|p| p.mem).sum(),
        }
    };
    let mut agents = vec![agent("a3f9c1", 40112), agent("7be204", 40388)];
    agents.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
    let cc_cpu = if level >= 1 { 14.0 } else { 0.5 };
    let cc_mem = 620_000_000;
    crate::collect::ProjectGroup {
        name: crate::demo::PROJECT.into(),
        cc: 2,
        cc_sessions: 2,
        cc_cpu,
        cc_mem,
        cpu: procs.iter().map(|p| p.cpu).sum::<f32>() + cc_cpu,
        mem: procs.iter().map(|p| p.mem).sum::<u64>() + cc_mem,
        rd: procs.iter().map(|p| p.rd).sum(),
        wr: procs.iter().map(|p| p.wr).sum(),
        cpu_secs: procs.iter().map(|p| p.cpu_secs).sum(),
        up_secs: 3.0 * 3600.0,
        procs,
        agents,
        ..Default::default()
    }
}

/// Busy processes in a project with no progress data: ≥ 20% CPU, running ≥ 10 s.
/// Returned as garden runs whose growth follows run time (a minute, ten, an hour, four hours).
/// `busy_jobs`, where a job already on show (`shown("job:PID")`) stays down to 8% CPU.
pub fn busy_jobs_kept(g: &crate::collect::ProjectGroup, shown: &dyn Fn(&str) -> bool) -> Vec<(String, St, f32, bool, String)> {
    let me = std::process::id() as i32;
    let bar = |p: &crate::collect::ProcRow| if shown(&format!("job:{}", p.pid)) { 8.0 } else { 20.0 };
    let mut v: Vec<&crate::collect::ProcRow> =
        g.procs.iter().filter(|p| p.pid != me && p.cpu >= bar(p) && p.up_secs >= 10.0 && !crate::model::SHELLS.contains(&p.name.as_str())).collect();
    v.sort_by_key(|p| p.pid);
    v.into_iter()
        .map(|p| {
            let f = if p.up_secs < 60.0 {
                0.02
            } else if p.up_secs < 600.0 {
                0.2
            } else if p.up_secs < 3600.0 {
                0.45
            } else if p.up_secs < 4.0 * 3600.0 {
                0.75
            } else {
                0.95
            };
            (format!("job:{}", p.pid), St::Run, f, false, p.name.clone())
        })
        .collect()
}

fn stage_of(p: f32) -> u8 {
    if p < 0.05 {
        0
    } else if p < 0.3 {
        1
    } else if p < 0.6 {
        2
    } else if p < 0.9 {
        3
    } else {
        4
    }
}

fn stable_i(key: &str) -> f32 {
    let mut h: u32 = 2166136261;
    for b in key.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    (h % 1000) as f32 / 1000.0 * 7.0
}

/// Opt-in macOS notification: one osascript per event, never on a timer.
fn notify(title: &str, body: &str) {
    #[cfg(target_os = "macos")]
    {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!("display notification \"{}\" with title \"{}\"", esc(body), esc(title));
        let _ = std::process::Command::new("osascript").arg("-e").arg(script).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    }
    #[cfg(not(target_os = "macos"))]
    {
        // freedesktop notifications; silently nothing when notify-send isn't installed
        let _ = std::process::Command::new("notify-send").arg(title).arg(body).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    }
}

/// Graphics capabilities found by the startup probe (kitty graphics protocol + cell size).
pub static CAPS: std::sync::Mutex<kitty::Caps> = std::sync::Mutex::new(kitty::Caps { graphics: false, cell_w: 0, cell_h: 0, hd: false });

/// One startup probe on /dev/tty, before crossterm's input reader starts: background colour
/// (OSC 11), kitty graphics support and cell size, terminated by primary device attributes,
/// which every terminal answers. Returns (light background?, graphics caps).
fn probe_terminal(ask_bg: bool) -> (Option<bool>, kitty::Caps) {
    use std::io::Read;
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    let Ok(mut tty) = std::fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NONBLOCK).open("/dev/tty") else {
        return (None, kitty::Caps::default());
    };
    let mut q = String::new();
    if ask_bg {
        q.push_str("\x1b]11;?\x1b\\");
    }
    let (probe, probe_shm) = kitty::probe();
    q.push_str(&probe);
    if tty.write_all(q.as_bytes()).and_then(|_| tty.flush()).is_err() {
        kitty::end_probe(probe_shm);
        return (None, kitty::Caps::default());
    }
    let fd = tty.as_raw_fd();
    let mut buf = Vec::new();
    let t0 = Instant::now();
    // wait for the DA1 reply, which terminals send last: anything left unread would reach the
    // key handler later (a graphics reply contains digits that would switch views)
    // macOS poll() rejects /dev/tty (POLLNVAL), so read non-blocking with short sleeps
    while t0.elapsed() < Duration::from_millis(2500) {
        let mut b = [0u8; 256];
        match tty.read(&mut b) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&b[..n]);
                // the DA1 reply (ESC [ ? … c) comes last
                let s = String::from_utf8_lossy(&buf);
                if let Some(i) = s.rfind("\x1b[?")
                    && s[i..].contains('c')
                {
                    break;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::Interrupted => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => break,
        }
    }
    let _ = fd;
    kitty::end_probe(probe_shm);
    let s = String::from_utf8_lossy(&buf).to_string();
    let caps = kitty::parse_caps(&s);
    let light = s.find("rgb:").and_then(|i| {
        let parts: Vec<f32> =
            s[i + 4..].split(['/', '\x07', '\x1b']).take(3).filter_map(|h| u32::from_str_radix(h.get(..2)?, 16).ok()).map(|v| v as f32 / 255.0).collect();
        if parts.len() < 3 { None } else { Some(0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2] > 0.5) }
    });
    (light, caps)
}

pub fn run(cfg: Config, view: Option<usize>, cfg_err: Option<String>) -> io::Result<()> {
    terminal::enable_raw_mode()?;
    let (bg, mut caps) = probe_terminal(cfg.theme == "auto");
    let light = match cfg.theme.as_str() {
        "light" => true,
        "dark" => false,
        _ => bg.unwrap_or(false),
    };
    if cfg.graphics == "off" || std::env::var("ROOTOP_GRAPHICS").map(|v| v == "0" || v == "off").unwrap_or(false) {
        caps.graphics = false;
    }
    caps.hd = cfg.hd(); // HD (the default): applies only with big enough cells (`hd_on`)
    LIGHT.store(light, std::sync::atomic::Ordering::Relaxed);
    *CAPS.lock().unwrap() = caps;
    let mut out = io::stdout();
    execute!(out, terminal::EnterAlternateScreen, ratatui::crossterm::cursor::Hide, ratatui::crossterm::event::EnableFocusChange)?;
    // save the window title (XTWINOPS push); the Lantern sets its own, restored on every exit
    write!(out, "\x1b[22;0t")?;
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = terminal::disable_raw_mode();
        let _ = write!(io::stdout(), "\x1b[23;0t");
        let _ = execute!(io::stdout(), terminal::LeaveAlternateScreen, ratatui::crossterm::cursor::Show);
        prev(info);
    }));
    let backend = Screen(CrosstermBackend::new(CountingWriter { inner: io::BufWriter::with_capacity(64 * 1024, io::stdout()), bytes: 0 }));
    let mut term = Terminal::new(backend)?;
    let res = main_loop(&mut term, cfg, view, cfg_err);
    if caps.graphics {
        // delete our images (by id) so nothing lingers in the terminal
        let _ = write!(io::stdout(), "\x1b_Ga=d,d=I,i=7310,q=2\x1b\\\x1b_Ga=d,d=I,i=7311,q=2\x1b\\");
        let _ = io::stdout().flush();
    }
    terminal::disable_raw_mode()?;
    let _ = write!(io::stdout(), "\x1b[23;0t");
    execute!(io::stdout(), ratatui::crossterm::event::DisableFocusChange, terminal::LeaveAlternateScreen, ratatui::crossterm::cursor::Show)?;
    res
}

/// How long a data tick waits for its reading before the loop goes on without it: most take well
/// under a millisecond (a full process scan some 10 ms).
const PATIENCE: Duration = Duration::from_millis(2);
/// How soon the loop looks again for a reading on its way, when no frame is due before that.
const LOOK_AGAIN: Duration = Duration::from_millis(5);
/// How long the first frame waits for the first reading. After that the view is drawn without it.
const FIRST_WAIT: Duration = Duration::from_millis(300);

fn main_loop<W: Write>(term: &mut Terminal<Screen<W>>, cfg: Config, view: Option<usize>, cfg_err: Option<String>) -> io::Result<()> {
    let mut app = App::new(cfg, view);
    if let Some(e) = cfg_err {
        app.flash(&e);
    }
    let mut sampler = Sampler::start(&app.m.cfg)?;
    // the longest time between two frames of a moving picture, and the longest reading (ms), since
    // the last line of `ROOTOP_STATS`
    let mut slowest = (0.0f64, 0.0f64);
    let began = Instant::now();
    let mut next_tick = began;
    let mut last_frame = began - Duration::from_secs(1);
    let mut last_ease = Instant::now();
    // did the previous frame run between ticks? (a glide that starts from stillness takes its
    // first step as one frame, not as the whole time since the last tick)
    let mut ran = false;
    let mut dirty = true;
    // a data tick asks for a frame (see below)
    let mut ticked;
    // a data tick seen while the Disk panel animates on its own: the next frame is a full one, so
    // the rest of the view (numbers, lists, footer, flashes) never freezes behind panel-only frames
    let mut tick_pending = false;
    loop {
        let now = Instant::now();
        app.t = now.duration_since(app.start).as_secs_f64();
        // ---- data tick
        ticked = false;
        let mut patience = Duration::ZERO;
        if now >= next_tick {
            if app.paused {
                next_tick = now + Duration::from_secs_f64(app.data_tick());
                ticked = true;
            } else if !sampler.waiting() {
                crate::disk::DISK_VISIBLE.store(app.view == 4, std::sync::atomic::Ordering::Relaxed);
                sampler.ask(app.view == 0);
                patience = PATIENCE;
                if app.m.ticks == 0 {
                    // second sample soon so CPU numbers appear quickly
                    next_tick = now + Duration::from_millis(700);
                } else {
                    next_tick += Duration::from_secs_f64(app.data_tick());
                    if next_tick < now {
                        next_tick = now + Duration::from_secs_f64(app.data_tick());
                    }
                }
            }
        }
        if !app.paused
            && sampler.waiting()
            && let Some(r) = sampler.take(patience)?
        {
            let c0 = thread_cpu();
            slowest.1 = r.took_ms.max(slowest.1);
            let fs = r.fs;
            app.m.take(r);
            app.refresh_tokens();
            if let Some(fs) = fs {
                app.fs = fs;
                if app.fs_at < 0.0 && app.fs.total > 0 {
                    app.disk_s = app.fs.free as f32 / app.fs.total as f32;
                }
                app.fs_at = app.t;
                app.m.disk_free_frac = app.disk_s;
            }
            app.act_demo();
            let size = term.size()?;
            app.settle_tick(size.width as i32);
            if let Some(e) = app.demo_every
                && app.t - app.demo_last >= e
                && app.t > 5.0
            {
                app.demo_last = app.t;
                app.demo_event();
            }
            app.tick_at = app.t;
            let keep: Vec<String> = app.beds.iter().flat_map(|b| b.sprouts.iter().map(|s| s.key.clone())).collect();
            let keep_ref: Vec<&str> = keep.iter().map(|s| s.as_str()).collect();
            app.garden.forget(&keep_ref);
            app.cost.0 += thread_cpu() - c0;
            app.cost.1 += 1;
            app.cost.4 += app.m.snap.cost_ms * 1e3;
            ticked = true;
        }
        // the first frame waits for the first reading (a few ms), but not for ever
        let ready = app.m.ticks > 0 || now.duration_since(began) >= FIRST_WAIT;
        // ---- frame scheduling
        let animating = !app.calm && app.garden_moves();
        // the Disk view's tree panel, while it moves (on fire): frames between data ticks
        // redraw only that panel (`crate::disk::panel_frame`)
        let panel_anim = !app.calm && crate::disk::panel_moves(&app);
        // the Tokens page, just after a publish: its numbers glide (a few frames, then still)
        let tok_glide = !app.calm && app.shows_tokens() && (app.t < app.tok_glide_until || app.vals.borrow().moving());
        // the Tokens page's agent lab, while anyone is at a bench
        let tok_lab = !app.calm && ((app.shows_tokens() && app.tokv.lab_moves) || (app.view == WORKS && app.works.moves));
        while app.bursts.front().map(|&b| app.t - b > 60.0).unwrap_or(false) {
            app.bursts.pop_front();
        }
        // (the garden's events don't show while the week scene stands in for it)
        let garden_busy = app.garden.busy(app.t) && (app.garden_moves() || !app.garden_visible());
        // hard budget: at most 300 burst frames per rolling minute, then ambient rate
        let bursting = app.bursts.len() < 300 && !app.calm && app.t < app.burst_until && app.focused && (garden_busy || app.t - app.view_t0 < 0.25);
        let ambient = if app.focused { app.m.cfg.fps } else { app.m.cfg.fps_unfocused };
        let interval = if bursting {
            Some(Duration::from_secs_f64((1.0 / ambient.max(1.0)).min(1.0 / 30.0)))
        } else if animating || panel_anim || tok_glide || (app.view == WORKS && !app.calm && app.works.den.rushes(app.t)) {
            Some(Duration::from_secs_f64(1.0 / ambient.max(1.0)))
        } else if tok_lab {
            // the lab's drips, packets and gags are slow: 8 frames a second is enough (and so are
            // the Rootworks' lamps and bubbles)
            Some(Duration::from_secs_f64(1.0 / ambient.clamp(1.0, 8.0)))
        } else {
            None
        };
        let frame_due = interval.map(|iv| now.duration_since(last_frame) >= iv).unwrap_or(false);
        // a tick draws a frame at once when nothing animates; while frames run, the next one (at
        // most 1/fps away) carries it, so a fast tick (24 Hz under 16 fps) never adds frames
        if ticked && interval.is_none() {
            dirty = true;
        } else if ticked {
            tick_pending = true;
        }
        if ready && (dirty || frame_due) {
            if ran && interval.is_some() {
                slowest.0 = ((now - last_frame).as_secs_f64() * 1e3).max(slowest.0);
            }
            let c0 = thread_cpu();
            let dt = now.duration_since(last_ease).as_secs_f32().min(0.5);
            last_ease = now;
            // displayed numbers glide only while frames run between ticks; otherwise they snap
            let vdt = if ran { dt } else { dt.min(1.0 / ambient.max(1.0) as f32) };
            app.vals.get_mut().frame(vdt, app.t, app.calm || interval.is_none());
            ran = interval.is_some();
            if app.calm {
                // calm: values snap to their targets on each refresh
                app.ease(5.0);
            } else {
                app.ease(dt);
            }
            if bursting {
                app.bursts.push_back(app.t);
            }
            let panel_only = panel_anim && !dirty && !animating && !tick_pending;
            app.garden_rect = None;
            app.disk.tower_rect = None;
            // synchronized output (DEC mode 2026): the terminal shows each frame whole, so a
            // resize (which clears and repaints everything) never flashes a blank or half frame;
            // terminals without it ignore the two 8-byte markers
            term.backend_mut().write_all(b"\x1b[?2026h")?;
            term.draw(|f| {
                if panel_only {
                    crate::disk::panel_frame(f.buffer_mut(), &mut app);
                } else {
                    views::draw(f, &mut app);
                    if app.view == 4 {
                        crate::disk::keep_screen(f.buffer_mut(), &mut app);
                    }
                }
            })?;
            {
                let mut so = io::stdout().lock();
                if app.graphics() {
                    match app.garden_rect {
                        Some(r) => app.kitty_garden.show(&mut so, &app.cv, r)?,
                        None => app.kitty_garden.hide(&mut so)?,
                    }
                    match app.disk.tower_rect {
                        Some(r) if app.view == 4 => app.kitty_tower.show(&mut so, &app.disk.tower, r)?,
                        _ => app.kitty_tower.hide(&mut so)?,
                    }
                    let art = &app.tokv.art;
                    let on = app.shows_tokens() && !panel_only;
                    for (k, (cv, at)) in [(&art.jar, art.jar_at), (&art.shelf, art.shelf_at)].into_iter().enumerate() {
                        match at {
                            Some(r) if on => app.kitty_tok[k].show(&mut so, cv, r)?,
                            _ => app.kitty_tok[k].hide(&mut so)?,
                        }
                    }
                    match app.works.art_at {
                        Some(r) if app.view == WORKS && !panel_only => app.kitty_works.show(&mut so, &app.works.art, r)?,
                        _ => app.kitty_works.hide(&mut so)?,
                    }
                }
                so.write_all(b"\x1b[?2026l")?;
                // the Lantern's title / notification, between frames, only when they change
                if !app.attn_out.is_empty() {
                    so.write_all(&app.attn_out)?;
                    app.attn_out.clear();
                }
                so.flush()?;
            }
            last_frame = now;
            app.cost.2 += thread_cpu() - c0;
            app.cost.3 += 1;
            app.frames.push_back(app.t);
            while app.frames.front().map(|&x| app.t - x > 60.0).unwrap_or(false) {
                app.frames.pop_front();
            }
            let b = OUT_BYTES.load(std::sync::atomic::Ordering::Relaxed);
            app.out_bytes.push_back((app.t, b));
            while app.out_bytes.front().map(|&(x, _)| app.t - x > 10.0).unwrap_or(false) {
                app.out_bytes.pop_front();
            }
            dirty = false;
            tick_pending = false;
            if let Some((f, last, lastb)) = app.stats.as_mut()
                && app.t - *last >= 10.0
            {
                let b = OUT_BYTES.load(std::sync::atomic::Ordering::Relaxed);
                let fr10 = app.frames.iter().filter(|&&x| app.t - x <= 10.0).count();
                let _ = writeln!(
                    f,
                    "t={:.0} level={} heat={:.2} cpu={:.2} fps10={:.1} frames60={} burst60={} out_Bps={:.0} self_cpu={:.2} calm={} view={} hz={:.3} ticks={} tick_us={:.0} sample_us={:.0} frames={} frame_us={:.0} gap_ms={:.0} sample_ms={:.0}",
                    app.t,
                    app.level,
                    app.heat,
                    app.cpu_s,
                    fr10 as f64 / 10.0,
                    app.frames.len(),
                    app.bursts.len(),
                    (b - *lastb) as f64 / (app.t - *last).max(1.0),
                    app.m.snap.self_cpu,
                    app.calm,
                    app.view,
                    1.0 / app.tick_secs,
                    app.cost.1,
                    app.cost.0 * 1e6 / app.cost.1.max(1) as f64,
                    app.cost.4 / app.cost.1.max(1) as f64,
                    app.cost.3,
                    app.cost.2 * 1e6 / app.cost.3.max(1) as f64,
                    slowest.0,
                    slowest.1,
                );
                slowest = (0.0, 0.0);
                app.cost = (0.0, 0, 0.0, 0, 0.0);
                *last = app.t;
                *lastb = b;
            }
        }
        // ---- wait for input until the next deadline
        let mut wake = match interval {
            // (a reading on its way is taken by the next frame)
            Some(iv) if ready => last_frame + iv,
            _ if sampler.waiting() && !app.paused => Instant::now() + LOOK_AGAIN,
            _ => next_tick,
        };
        if !sampler.waiting() || app.paused {
            wake = wake.min(next_tick);
        }
        let timeout = wake.saturating_duration_since(Instant::now());
        if event::poll(timeout)? {
            loop {
                match event::read()? {
                    Event::Key(k) if k.kind != KeyEventKind::Release => {
                        if app.key(k.code, k.modifiers) {
                            // remove every garden / tower tile image before leaving
                            let mut so = io::stdout().lock();
                            let _ = app.kitty_garden.hide(&mut so);
                            let _ = app.kitty_tower.hide(&mut so);
                            for k in app.kitty_tok.iter_mut() {
                                let _ = k.hide(&mut so);
                            }
                            let _ = app.kitty_works.hide(&mut so);
                            if app.mouse_on {
                                let _ = execute!(so, ratatui::crossterm::event::DisableMouseCapture);
                            }
                            return Ok(());
                        }
                        dirty = true;
                    }
                    Event::Resize(..) => {
                        let size = term.size()?;
                        app.term = (size.width, size.height); // motion: lay out for the new size once, not twice
                        app.layout(size.width as i32);
                        app.place_lanterns();
                        // no explicit clear here: the next draw notices the new size and clears
                        // inside the synchronized frame (a clear now would show a blank screen)
                        app.kitty_garden.invalidate();
                        app.kitty_tower.invalidate();
                        for k in app.kitty_tok.iter_mut() {
                            k.invalidate();
                        }
                        app.kitty_works.invalidate();
                        dirty = true;
                    }
                    // the Rootworks: a click picks a drawer or a ticket
                    Event::Mouse(m) if app.view == WORKS => {
                        if let event::MouseEventKind::Down(_) = m.kind {
                            app.works.touch(crate::tokens::util::now());
                            dirty = true;
                        }
                        // (pointing at something in the scene: it says what it is)
                        if let event::MouseEventKind::Moved = m.kind
                            && works::hover(&mut app.works, m.column, m.row)
                        {
                            dirty = true;
                        }
                        if let event::MouseEventKind::Down(event::MouseButton::Left) = m.kind
                            && works::click(&mut app.works, m.column, m.row)
                        {
                            dirty = true;
                        }
                        dirty |= works::wheel(&mut app.works, m.kind);
                    }
                    Event::FocusLost => {
                        app.focused = false;
                        app.rw.unfocused_at = Some(app.t); // v2 rewind
                    }
                    Event::FocusGained => {
                        app.focused = true;
                        rewind::focus_gained(&mut app); // v2 rewind
                        app.attn_notify.focus();
                        dirty = true;
                    }
                    _ => {}
                }
                if !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
        // mouse reports only while the Rootworks is on screen
        if (app.view == WORKS) != app.mouse_on {
            app.mouse_on = app.view == WORKS;
            let mut so = io::stdout().lock();
            if app.mouse_on {
                execute!(so, ratatui::crossterm::event::EnableMouseCapture)?;
            } else {
                execute!(so, ratatui::crossterm::event::DisableMouseCapture)?;
            }
        }
    }
}

/// Debug: render one frame of a view against live data into a PNG (see render.rs).
pub fn snapshot_png(cfg: Config, view: usize, cols: u16, rows: u16, path: &str) -> io::Result<()> {
    LIGHT.store(cfg.theme == "light", std::sync::atomic::Ordering::Relaxed);
    // ROOTOP_SNAP_GRAPHICS=1: emulate a kitty-graphics terminal (images are composited into the PNG)
    let emulate = std::env::var("ROOTOP_SNAP_GRAPHICS").is_ok();
    if emulate {
        // (=hd: a Retina-sized cell, so the HD looks are on)
        let hd = std::env::var("ROOTOP_SNAP_GRAPHICS").is_ok_and(|v| v == "hd");
        *CAPS.lock().unwrap() = if hd {
            kitty::Caps { graphics: true, cell_w: 14, cell_h: 34, hd: true }
        } else {
            kitty::Caps { graphics: true, cell_w: 8, cell_h: 17, hd: false }
        };
    }
    let mut app = App::new(cfg, Some(view));
    app.view = view.saturating_sub(1).min(VIEWS.len() - 1);
    app.fs = free_space();
    for k in 0..3 {
        app.m.tick();
        app.refresh_tokens();
        app.act_demo();
        if k < 2 {
            std::thread::sleep(Duration::from_millis(600));
        }
    }
    // ROOTOP_SNAP_WAIT=secs: a live capture waits for the token reader's first full publish
    if let Some(secs) = std::env::var("ROOTOP_SNAP_WAIT").ok().and_then(|v| v.parse::<f64>().ok()) {
        let until = Instant::now() + Duration::from_secs_f64(secs.clamp(0.0, 60.0));
        while !(app.tok.ready && !app.tok.scanning && !app.tok.sessions.is_empty()) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(200));
            app.refresh_tokens();
        }
        app.m.tick();
    }
    app.disk_s = app.fs.free as f32 / app.fs.total.max(1) as f32;
    app.disk.poll(app.fs);
    app.layout(cols as i32);
    app.tree_tick();
    app.attention_tick();
    app.started_popin = true;
    // ROOTOP_SNAP_T=secs: the frame clock (30 s unless set: several values make motion frames)
    app.t = std::env::var("ROOTOP_SNAP_T").ok().and_then(|v| v.parse().ok()).unwrap_or(30.0);
    app.cpu_s = app.m.snap.machine;
    for _ in 0..200 {
        app.ease(0.05);
    }
    app.tick_at = app.t;
    if let Ok(v) = std::env::var("ROOTOP_SNAP_BIG") {
        app.garden_big = v == "1";
    }
    // ROOTOP_SNAP_LEVEL=0..3: hold a strain level (e.g. 3 = On fire) for the snapshot
    if let Some(l) = std::env::var("ROOTOP_SNAP_LEVEL").ok().and_then(|v| v.parse::<i32>().ok()) {
        app.force_level = Some(l.clamp(0, 3));
        app.m.snap.machine = [0.18, 0.55, 0.85, 0.97][l.clamp(0, 3) as usize];
        app.cpu_s = app.m.snap.machine;
        for _ in 0..200 {
            app.ease(0.05);
        }
    }
    let mut term = Terminal::new(ratatui::backend::TestBackend::new(cols, rows)).unwrap();
    // warm-up frame (sets size, garden height), then lay out again and draw the real frame
    app.term = (cols, rows);
    term.draw(|f| views::draw(f, &mut app)).unwrap();
    app.layout(cols as i32);
    // ROOTOP_SNAP_TOKV=keys: the token page after these keys (r → window, d ↓, e ⏎)
    if let Ok(k) = std::env::var("ROOTOP_SNAP_TOKV") {
        tokens_view::script(&mut app.tokv, &k);
    }
    // ROOTOP_SNAP_WORKS=keys: the Rootworks after these keys (digits pick tickets, d ↓, u ↑, :b
    // the key b, ~1.5; so long ago, @30,12; a click: see `works::script`)
    if let Ok(k) = std::env::var("ROOTOP_SNAP_WORKS") {
        works::script(&mut app.works, &k);
        term.draw(|f| views::draw(f, &mut app)).unwrap();
        // (the HD sky fades to an hour it is turned to; a still has it there)
        if app.works.play.sky_turn(app.t) != 0.0 {
            app.hd.fresh();
        }
    }
    let audit = std::env::var("ROOTOP_SNAP_AUDIT").is_ok();
    if audit {
        views::audit::start();
    }
    term.draw(|f| views::draw(f, &mut app)).unwrap();
    if audit {
        for i in views::audit::take() {
            eprintln!("{i}");
        }
    }
    let mut imgs: Vec<(&Canvas, Rect)> = vec![];
    if emulate {
        if let Some(r) = app.garden_rect {
            imgs.push((&app.cv, r));
        }
        if let (Some(r), 4) = (app.disk.tower_rect, app.view) {
            imgs.push((&app.disk.tower, r));
        }
        if app.shows_tokens() {
            let art = &app.tokv.art;
            imgs.extend([(&art.jar, art.jar_at), (&art.shelf, art.shelf_at)].into_iter().filter_map(|(c, r)| r.map(|r| (c, r))));
        }
        if let (Some(r), WORKS) = (app.works.art_at, app.view) {
            imgs.push((&app.works.art, r));
        }
    }
    if path.ends_with(".mvg") {
        // terminal-accurate frame with real text: `magick mvg:x.mvg x.png`
        let font = std::env::var("ROOTOP_FONT").unwrap_or("/System/Library/Fonts/Menlo.ttc".into());
        return crate::render::buffer_mvg(path, term.backend().buffer(), &imgs, &font);
    }
    crate::render::buffer_png_with(path, term.backend().buffer(), &imgs)
}

/// Debug: record a view against live data as vector frames (`DIR/f0000.mvg` …) at a fixed
/// frame rate in real time, running the same tick / ease / draw steps as the main loop.
#[allow(clippy::too_many_arguments)] // debug entry point: one argument per CLI flag
pub fn record(cfg: Config, view: usize, cols: u16, rows: u16, secs: f64, fps: f64, skip: f64, hires: bool, dir: &str, font: &str) -> io::Result<()> {
    LIGHT.store(cfg.theme == "light", std::sync::atomic::Ordering::Relaxed);
    std::fs::create_dir_all(dir)?;
    let hd = cfg.hd();
    let mut app = App::new(cfg, Some(view));
    app.caps.hd = hd;
    app.view = view.saturating_sub(1).min(VIEWS.len() - 1);
    if hires {
        // capture the graphics-mode garden (2×4 scene pixels per cell) as exact pixels
        app.caps.graphics = true;
        app.caps.cell_w = 10;
        app.caps.cell_h = 20;
        if app.caps.hd {
            // HD: a Retina-sized cell, so the Sky Garden is on (4×8 scene px per cell)
            (app.caps.cell_w, app.caps.cell_h) = (14, 34);
        }
    }
    app.term = (cols, rows);
    app.garden_big = std::env::var("ROOTOP_GARDEN_BIG").is_ok(); // as if `g` was pressed
    let mut term = Terminal::new(ratatui::backend::TestBackend::new(cols, rows)).unwrap();
    let warm = Instant::now();
    let tick = |app: &mut App| {
        app.m.want_threads = app.view == 0;
        crate::disk::DISK_VISIBLE.store(app.view == 4, std::sync::atomic::Ordering::Relaxed);
        app.m.tick();
        app.refresh_tokens();
        app.fs = free_space();
        app.act_demo();
        app.disk_s = app.fs.free as f32 / app.fs.total.max(1) as f32;
        app.m.disk_free_frac = app.disk_s;
        app.disk.poll(app.fs);
        app.layout(cols as i32);
        for b in &app.beds {
            for s in &b.sprouts {
                app.disp.entry(s.key.clone()).or_insert(s.frac);
            }
        }
        rewind::tick(app); // v2 rewind
        app.handle_run_events();
        app.tree_tick();
        app.attention_tick();
        app.tick_at = app.t;
    };
    // warm up: two samples so CPU deltas and rates exist, values eased in, sprouts popped in
    for _ in 0..2 {
        tick(&mut app);
        std::thread::sleep(Duration::from_millis(700));
    }
    app.started_popin = true;
    app.cpu_s = app.m.snap.machine;
    for _ in 0..200 {
        app.ease(0.05);
    }
    let mut tokv_keys = std::env::var("ROOTOP_SNAP_TOKV").ok(); // as in snapshot_png, once listed
    let t0 = Instant::now();
    let mut next_tick = t0 + Duration::from_secs_f64(app.tick_secs);
    // `skip` seconds run in real time without writing frames (e.g. to reach a moment of --demo)
    let k0 = (skip * fps).round() as usize;
    let n = k0 + (secs * fps).round() as usize;
    for k in 0..n {
        let due = t0 + Duration::from_secs_f64(k as f64 / fps);
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        app.t = warm.elapsed().as_secs_f64();
        if Instant::now() >= next_tick {
            tick(&mut app);
            next_tick += Duration::from_secs_f64(app.tick_secs);
        }
        app.ease((1.0 / fps) as f32);
        // displayed numbers glide frame by frame, as in the live loop
        app.vals.get_mut().frame((1.0 / fps) as f32, app.t, false);
        app.garden_rect = None;
        term.draw(|f| views::draw(f, &mut app)).unwrap();
        if k + 1 >= k0
            && let Some(keys) = tokv_keys.take()
        {
            tokens_view::script(&mut app.tokv, &keys);
            term.draw(|f| views::draw(f, &mut app)).unwrap();
        }
        if k >= k0 {
            let mut imgs: Vec<(&Canvas, Rect)> = app.garden_rect.filter(|_| app.graphics()).map(|r| (&app.cv, r)).into_iter().collect();
            if let (Some(r), 4, true) = (app.disk.tower_rect, app.view, app.graphics()) {
                imgs.push((&app.disk.tower, r));
            }
            if app.shows_tokens() && app.graphics() {
                let art = &app.tokv.art;
                imgs.extend([(&art.jar, art.jar_at), (&art.shelf, art.shelf_at)].into_iter().filter_map(|(c, r)| r.map(|r| (c, r))));
            }
            if let (Some(r), WORKS, true) = (app.works.art_at, app.view, app.graphics()) {
                imgs.push((&app.works.art, r));
            }
            crate::render::buffer_mvg(&format!("{dir}/f{:04}.mvg", k - k0), term.backend().buffer(), &imgs, font)?;
            // ROOTOP_DUMP_CANVAS=1: the exact scene pixels too, the garden's or the Rootworks' (`DIR/c0000.ppm`)
            if std::env::var("ROOTOP_DUMP_CANVAS").is_ok() && (app.garden_rect.is_some() || app.works.art_at.is_some()) {
                let cv = if app.garden_rect.is_some() { &app.cv } else { &app.works.art };
                let mut out = format!("P6\n{} {}\n255\n", cv.w, cv.h).into_bytes();
                out.extend(cv.px.iter().flat_map(|p| p.map(|v| v.clamp(0.0, 255.0) as u8)));
                std::fs::write(format!("{dir}/c{:04}.ppm", k - k0), out)?;
            }
        }
    }
    Ok(())
}
