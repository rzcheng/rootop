//! The garden's extras: five features that each say one true thing and that can each be switched
//! off (`[garden]` in the config). One file per feature; this file is the only place the rest of
//! the app talks to, and the only place that knows about calm, rewind, the postcard, the Works'
//! sky, the demo and the order they are painted in.
//!
//! - data goes in once per data tick, through one struct ([`Tick`], built by [`tick`]);
//! - each frame [`Extras::frame`] moves the shared clock, then the painters run at fixed depths:
//!   visitors, season flecks, rain, border, and then the characters (both looks);
//! - footer lines go through one queue ([`tick`]), so they never overwrite each other or a key's reply.
pub mod border;
pub mod rain;
pub mod visitors;
pub mod week;
pub mod year;

use super::canvas::Canvas;
use super::garden::SceneIn;
use super::{App, WORKS, land, motion, tree};
use crate::progress::Run;
use crate::tokens::page::Page;

/// Which feature (also the names `ROOTOP_DEMO_SHOW` takes).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    Year,
    Rain,
    Visitors,
    Border,
    Week,
}
impl Who {
    pub const ALL: [Who; 5] = [Who::Year, Who::Rain, Who::Visitors, Who::Border, Who::Week];
    pub fn slug(self) -> &'static str {
        match self {
            Who::Year => "year",
            Who::Rain => "rain",
            Who::Visitors => "visitors",
            Who::Border => "border",
            Who::Week => "week",
        }
    }
    /// Who speaks first when several have a footer line (lower first).
    fn rank(self) -> u8 {
        match self {
            Who::Border => 0,
            Who::Visitors => 1,
            _ => 2,
        }
    }
}

/// `ROOTOP_DEMO_SHOW=slug[:variant]`: `--demo` holds that feature at its best moment, the others rest.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Held {
    pub who: Who,
    /// what comes after the colon ("winter", "tortoise", "110"); empty = the feature's own choice
    pub variant: String,
}
impl Held {
    pub fn parse(s: &str) -> Option<Held> {
        let (slug, variant) = s.trim().split_once(':').unwrap_or((s.trim(), ""));
        let who = Who::ALL.into_iter().find(|w| w.slug() == slug)?;
        Some(Held { who, variant: variant.to_string() })
    }
}

/// What a feature should go by on this tick.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act<'a> {
    /// the data
    Real,
    /// `--demo`: seconds into the 96 s round
    Script(f64),
    /// `ROOTOP_DEMO_SHOW` names this feature: its best moment, held still; the variant
    Hold(&'a str),
    /// `ROOTOP_DEMO_SHOW` names another one: nothing to show
    Rest,
}

/// Which features are on. All off by default: only `App::new` turns them on (from the config), so
/// `--scene`, the close-up and tests with a bare `Garden` draw what they always drew.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct On {
    pub year: bool,
    pub rain: bool,
    pub visitors: bool,
    pub border: bool,
    pub week: bool,
}
impl On {
    pub fn from_cfg(c: &crate::config::GardenCfg) -> On {
        // tests: GOLDEN_PLAIN=1 proves that with all five off nothing else in the picture moved
        if cfg!(test) && std::env::var("GOLDEN_PLAIN").is_ok() {
            return On::default();
        }
        On { year: c.seasons, rain: c.rain, visitors: c.visitors, border: c.border, week: c.week }
    }
}

/// The states every feature has to respect, in one place. `App::ease` and the data tick refresh it.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Gate {
    /// calm mode: nothing moves, nothing begins
    pub calm: bool,
    /// Rewind is showing this moment (unix time)
    pub past: Option<f64>,
    /// the garden is the Works' sky
    pub works: bool,
    /// a live garden is on screen and nothing covers it: news may be acted out
    pub seen: bool,
    /// a postcard: no moving part, so its loop closes
    pub still: bool,
    /// scene time, and the shared clock of rain and flecks (it stops in calm, slows under events)
    pub t: f64,
    pub clock: f64,
}
impl Gate {
    /// May something move here (flecks, rain, a visitor's pass, motes)?
    pub fn moves(&self) -> bool {
        !self.calm && self.past.is_none() && !self.works && !self.still
    }
    /// The step of the shared clock, 8 a second: rain and flecks move on the same frames, so they
    /// re-send the same tiles. (The epsilon keeps summed frame times off the edge of a step.)
    pub fn step(&self) -> i64 {
        (self.clock * 8.0 + 1e-6).floor() as i64
    }
}

/// Everything the features read, once per data tick.
pub struct Tick<'a> {
    pub act: Act<'a>,
    /// unix time of the snapshot, and scene time
    pub now: f64,
    pub t: f64,
    pub gate: Gate,
    /// machine CPU 0..1, the 1-minute load average, the number of cores
    pub machine: f32,
    pub load: f64,
    pub cores: usize,
    /// the eased strain, and is a Seedwyrm in the air
    pub heat: f32,
    pub flying: bool,
    /// the last page of a finished read (`App::tok_settled`)
    pub page: Option<&'a Page>,
    /// the oldest run still going that says when it started: its project, and the run
    pub oldest: Option<(&'a str, &'a Run)>,
}

/// A footer line from a feature, and what it adds to the timeline.
pub struct Note {
    pub text: String,
    /// how long the footer keeps it (s)
    pub secs: f64,
    /// also a timeline entry: the project ("" = none) and its text; written at once, even if the
    /// footer is busy
    pub log: Option<(String, String)>,
    /// it says that a visitor passes by: only while one does
    pub passing: bool,
}

/// How long a footer line waits for a free footer (s).
const WAIT: f64 = 60.0;

/// The standard looks' view of the garden for a painter (half blocks when `cv.pxc == 1`).
pub struct Scene<'a> {
    pub si: &'a SceneIn<'a>,
    pub tree: &'a tree::Tree,
    pub land: &'a land::Land,
    pub grade: land::Grade,
    pub gy: i32,
    /// how far the hellscape is in, 0..1
    pub hh: f32,
    /// 256 colours in half blocks: flat colours only (`land::snap256`)
    pub flat: bool,
    /// the sun's (moon's) place
    pub sun: (f32, f32),
}

/// The HD look's view of the garden for a painter.
pub struct HdScene<'a> {
    pub si: &'a SceneIn<'a>,
    pub layer: &'a super::hd::world::Layer,
    pub l: &'a super::hd::px::Light,
}

/// The five features and what they share. One field on `Garden`: `garden.extras`.
#[derive(Default)]
pub struct Extras {
    pub year: year::Year,
    pub rain: rain::Rain,
    pub visitors: visitors::Visitors,
    pub border: border::Border,
    pub week: week::Week,
    pub on: On,
    pub held: Option<Held>,
    /// set by the postcard, before its first tick
    pub still: bool,
    pub gate: Gate,
    /// footer lines waiting for a free footer, with when they came
    notes: Vec<(Who, f64, Note)>,
}

impl Extras {
    /// Once per frame, before anything is painted (`pace`: big events slow the small motions).
    /// `calm` and `past` come from the garden, so tests that drive a bare `Garden` work too.
    pub fn frame(&mut self, t: f64, pace: f32, calm: bool) {
        let dt = t - self.gate.t;
        // the first frame, a view that was hidden, a clock that stepped back
        let gap = !(0.0..motion::GAP).contains(&dt);
        self.gate.t = t;
        self.gate.calm = calm;
        if !calm {
            self.gate.clock = if gap { t } else { self.gate.clock + dt * pace as f64 };
        }
        if self.on.rain {
            self.rain.frame(&self.gate, gap);
        }
    }
    /// A crossfade carries the next change (Rewind): everything takes its place at once.
    pub fn snap(&mut self) {
        self.year.snap();
        self.rain.snap();
        self.visitors.snap();
        self.border.snap();
    }

    // ---- the standard looks, back to front
    /// In `draw_sky`, after the clouds, with the land's mask still in (`mask_lvl` 2 = behind the hills).
    pub fn sky_back(&mut self, cv: &mut Canvas, sc: &Scene) {
        if self.on.visitors {
            let wet = if self.on.rain { self.rain.span() } else { None };
            self.visitors.draw(cv, sc, &self.gate, wet);
        }
    }
    /// The end of `draw_sky`: over the hills, under the hell sky.
    pub fn sky_front(&mut self, cv: &mut Canvas, sc: &Scene) {
        if self.on.year && self.gate.moves() {
            let dry = 1.0 - if self.on.rain { self.rain.falling() } else { 0.0 };
            self.year.flecks(cv, sc, &self.gate, dry);
        }
    }
    /// After the hell sky, before the sky clock's marks and the thermometer's probe.
    pub fn air(&mut self, cv: &mut Canvas, sc: &Scene) {
        if self.on.rain {
            self.rain.draw(cv, sc, &self.gate);
        }
    }
    /// After the tree, before silk threads and characters.
    pub fn plants(&mut self, cv: &mut Canvas, sc: &Scene) {
        if self.on.border {
            self.border.draw(cv, sc, &self.gate);
        }
    }

    // ---- HD: one slot, between the world and the characters
    pub fn hd_behind(&mut self, cv: &mut Canvas, sc: &HdScene) {
        if self.on.visitors {
            let wet = if self.on.rain { self.rain.span() } else { None };
            self.visitors.draw_hd(cv, sc, &self.gate, wet);
        }
        if self.on.year && self.gate.moves() {
            let dry = 1.0 - if self.on.rain { self.rain.falling() } else { 0.0 };
            self.year.flecks_hd(cv, sc, &self.gate, dry);
        }
        if self.on.rain {
            self.rain.draw_hd(cv, sc, &self.gate);
        }
        if self.on.border {
            self.border.draw_hd(cv, sc, &self.gate);
        }
    }
}

/// What `who` goes by, `phase` seconds into a demo round (`None`: no demo).
fn act_of(held: Option<&Held>, still: bool, who: Who, phase: Option<f64>) -> Act<'_> {
    match (phase, held) {
        (None, _) => Act::Real,
        // a postcard keeps the opening of the script: nothing begins in its loop
        (Some(_), _) if still => Act::Script(0.0),
        (Some(_), Some(h)) if h.who == who => Act::Hold(&h.variant),
        (Some(_), Some(_)) => Act::Rest,
        (Some(p), None) => Act::Script(p),
    }
}

/// The states the features respect, from the app.
pub fn gate(app: &App) -> Gate {
    let past = app.rw.on.then(|| app.rw.at());
    let works = app.view == WORKS;
    let old = app.garden.extras.gate;
    Gate {
        calm: app.calm,
        past,
        works,
        seen: app.garden_visible() && !works && past.is_none() && !app.closeup.on() && !app.garden.extras.week.on(),
        still: app.garden.extras.still,
        ..old
    }
}

/// `--demo`: the readings the script acts for the features (after `demo::Demo::step`).
pub fn act_demo(app: &mut App) {
    let phase = app.script.as_ref().map(|d| d.phase(app.m.snap.when));
    let ex = &app.garden.extras;
    if ex.on.rain
        && let Some(q) = rain::acted(act_of(ex.held.as_ref(), ex.still, Who::Rain, phase))
    {
        app.m.snap.load = q * app.m.snap.cores.len() as f64;
    }
}

/// The data tick: the last thing `App::tree_tick` does (the live loop, `--png`, `--record`, the
/// postcard and the tests all go through it).
pub fn tick(app: &mut App) {
    let g = gate(app);
    let ex = &mut app.garden.extras;
    ex.gate = g;
    let on = ex.on;
    let now = app.m.snap.when;
    let phase = app.script.as_ref().map(|d| d.phase(now));
    let held = ex.held.take();
    // (borrowed, not cloned: this runs up to 16 times a second)
    let going = |r: &&Run| r.status == crate::progress::Status::Running && r.t0.is_some_and(|t0| (1e9..=now).contains(&t0));
    let oldest = app
        .m
        .tracker
        .projects
        .iter()
        .flat_map(|(p, pr)| pr.runs.iter().filter(going).map(move |r| (p.as_str(), r)))
        .min_by(|a, b| a.1.t0.unwrap_or(now).total_cmp(&b.1.t0.unwrap_or(now)).then_with(|| a.1.path.cmp(&b.1.path)));
    let flying = app.garden.choreo.flight(app.t).is_some();
    let i = |who: Who| Tick {
        act: act_of(held.as_ref(), g.still, who, phase),
        now,
        t: app.t,
        gate: g,
        machine: app.m.snap.machine,
        load: app.m.snap.load,
        cores: app.m.snap.cores.len(),
        heat: app.heat,
        flying,
        page: app.tok_settled.as_deref(),
        oldest,
    };
    let ex = &mut app.garden.extras;
    let mut said: [Option<Note>; 5] = Default::default();
    if on.year {
        ex.year.feed(&i(Who::Year));
    }
    if on.rain {
        said[0] = ex.rain.feed(&i(Who::Rain));
    }
    if on.visitors {
        said[1] = ex.visitors.feed(&i(Who::Visitors));
    }
    if on.border {
        said[2] = ex.border.feed(&i(Who::Border));
    }
    for (who, n) in [Who::Rain, Who::Visitors, Who::Border].into_iter().zip(said) {
        if let Some(mut n) = n {
            if let Some((project, text)) = n.log.take() {
                app.m.log(crate::model::EvKind::Info, &project, text);
            }
            app.garden.extras.notes.push((who, app.t, n));
        }
    }
    app.garden.extras.held = held;
    if on.week {
        week::tick(app, phase);
    }
    say(app);
}

/// One footer line at a time, and only when the footer is free (a key's reply is never wiped, nor
/// a filter that is being typed). A line is checked again when its turn comes: it says "now".
fn say(app: &mut App) {
    // (the footer shows a message until 3 s past its stamp: `App::flash_for`)
    let busy = app.msg.as_ref().is_some_and(|m| app.t - m.1 < 3.0) || app.filtering;
    let ex = &mut app.garden.extras;
    let (wet, passing) = (ex.rain.on(), ex.visitors.on_stage(app.t).is_some());
    ex.notes.retain(|(who, _, n)| (*who != Who::Rain || wet) && (!n.passing || passing));
    // (the rain's line waits for the live garden, like the rain)
    let dry = ex.gate.past.is_some() || ex.gate.works;
    if let Some((who, n)) = next_line(&mut ex.notes, app.t, busy, dry) {
        if who == Who::Rain {
            ex.rain.said(app.t);
        }
        app.flash_for(&n.text, n.secs);
    }
}

/// The line to show now: none while the footer is `busy`; the border's before a visitor's before
/// the rain's, which stays in the queue while it is `dry`; one that waited `WAIT` is dropped.
fn next_line(notes: &mut Vec<(Who, f64, Note)>, t: f64, busy: bool, dry: bool) -> Option<(Who, Note)> {
    notes.retain(|n| (0.0..WAIT).contains(&(t - n.1)));
    if busy {
        return None;
    }
    let k = (0..notes.len()).filter(|&k| !dry || notes[k].0 != Who::Rain).min_by_key(|&k| notes[k].0.rank())?;
    let (who, _, n) = notes.remove(k);
    Some((who, n))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ui::color::*;

    /// The colours that carry data in the garden: a feature's own palette keeps 30 (RGB distance)
    /// clear of each. (The crown's near-greys, the agents' tints and rust's darks are left out:
    /// they are told apart by place, inside the crown.)
    pub(crate) fn data_colours() -> Vec<(&'static str, Rgb)> {
        let c = crate::ui::tree::CATS;
        let r = crate::ui::pine::RUST;
        vec![
            ("sprout", BODY),
            ("leaf", LEAF),
            ("tip", TIP),
            ("blush", BLUSH),
            ("petal", PET),
            ("honey", HONEY),
            ("token blossom", crate::ui::tree::BLOSSOM),
            ("yellow", YEL),
            ("amber", crate::ui::bees::AMBER),
            ("orange", ORG),
            ("red", RED),
            ("teal", TEAL),
            ("mint", TEAL2),
            ("water", WATER),
            ("water light", WATER2),
            ("violet", VIOLET),
            ("disk 3", c[3]),
            ("disk 4", c[4]),
            ("rust 3", r[3]),
            ("rust 4", r[4]),
        ]
    }
    /// The nearest data colour to `c`, and how far it is (RGB distance).
    pub(crate) fn nearest_data(c: Rgb) -> (&'static str, f32) {
        let d = |p: Rgb| ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2)).sqrt();
        data_colours().into_iter().map(|(n, p)| (n, d(p))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
    }

    #[test]
    fn a_data_colour_is_its_own_nearest() {
        assert_eq!(nearest_data(HONEY), ("honey", 0.0));
    }

    #[test]
    fn a_held_feature_is_named_by_its_slug() {
        assert_eq!(Held::parse("year:winter"), Some(Held { who: Who::Year, variant: "winter".into() }));
        assert_eq!(Held::parse(" week "), Some(Held { who: Who::Week, variant: String::new() }));
        assert_eq!(Held::parse("snow"), None);
        let held = Held::parse("rain");
        let act = |who, still, phase| act_of(held.as_ref(), still, who, phase);
        assert_eq!(act(Who::Rain, false, Some(5.0)), Act::Hold(""));
        assert_eq!(act(Who::Year, false, Some(5.0)), Act::Rest);
        // only the demo holds a pose, and a postcard never does
        assert_eq!(act(Who::Rain, false, None), Act::Real);
        assert_eq!(act(Who::Rain, true, Some(60.0)), Act::Script(0.0));
        assert_eq!(act_of(None, false, Who::Border, Some(60.0)), Act::Script(60.0));
    }

    #[test]
    fn the_shared_clock_steps_alike_at_every_rate_and_stops_in_calm() {
        for fps in [12.0, 16.0, 24.0, 30.0, 60.0] {
            let mut ex = Extras::default();
            let n = (20.0 * fps) as i32;
            for k in 0..=n {
                ex.frame(k as f64 / fps, 1.0, false);
            }
            assert_eq!(ex.gate.step(), 160, "{fps} fps");
            let c = ex.gate.clock;
            for k in 1..5 {
                ex.frame(20.0 + k as f64, 1.0, true);
            }
            assert_eq!(ex.gate.clock, c, "calm holds the clock");
            ex.frame(24.0 + 1.0 / fps, 1.0, false);
            assert!((ex.gate.clock - c - 1.0 / fps).abs() < 1e-9, "it goes on from where it stood");
        }
    }

    #[test]
    fn footer_lines_wait_their_turn() {
        let note = |s: &str| Note { text: s.into(), secs: 5.0, log: None, passing: false };
        let mut q = vec![(Who::Rain, 0.0, note("rain")), (Who::Border, 1.0, note("border")), (Who::Visitors, 1.0, note("visitor"))];
        assert!(next_line(&mut q, 2.0, true, false).is_none(), "a key's reply stays");
        assert_eq!(next_line(&mut q, 5.0, false, false).unwrap().1.text, "border");
        assert_eq!(next_line(&mut q, 10.0, false, true).unwrap().1.text, "visitor");
        assert!(next_line(&mut q, 20.0, false, true).is_none() && q.len() == 1, "no rain in the past: its line waits");
        assert!(next_line(&mut q, 60.0, false, false).is_none(), "nobody hears old news");
        assert!(q.is_empty());
    }

    #[test]
    fn everything_is_off_in_a_bare_garden() {
        assert_eq!(super::super::garden::Garden::new().extras.on, On::default());
    }
}
