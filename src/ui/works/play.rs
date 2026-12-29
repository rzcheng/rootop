//! The scene answers you: keys, clicks and pointing that do something inside the Rootworks.
//!
//! - **find** (`/`): a few letters of a task, a project or a branch; who matches stays lit;
//! - **snooze** (`s`): someone who waits on you is put off a while: it leaves the porch and the
//!   count, has a cup of something at the spring, and comes back by itself;
//! - **light** (`w`, and `f`'s project): only those who need you stay lit;
//! - **plaques** ([`plaques`]): point at a kiln, a vial, the memory vein or a room's name and a
//!   small board says what is behind it; a click pins it;
//! - **the tour** (`t`), **the picture** (`c`, `C`), **no words** (`h`), **the hour** (`,` `.`);
//! - and what is only for fun: the porch's bell, a pat, the whistle, ducks, the lamps.
//!
//! Nothing here touches the machine or an agent: it is a picture, or an image file you asked for.
//! Everything is on the frame clock and can be left at any moment: levels ease from where they are
//! ([`Glide`]), short acts play out. Calm mode shows each act as one still picture.

use super::board::{self, Board, Doing, Wait};
use super::draw::Px;
use super::plaques::{self, Dear, Plaque};
use super::{Inputs, Key, View, hues, rw};
use crate::ui::views::Pen;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use rw::{Bit, Show, Thing};
use std::collections::HashMap;

/// A level eases to another over about this long (seconds).
const EASE: f64 = 0.45;
/// The first and the second snooze (seconds).
const SNOOZE: [f64; 2] = [15.0 * 60.0, 60.0 * 60.0];
/// A thing says what it is after the pointer has been on it this long.
const DWELL: f64 = 0.25;
/// The tour stays this long with each, and waits this long after you touched anything.
const VISIT: f64 = 7.0;
const QUIET: f64 = 45.0;
/// The sky stays at the hour you turned it to this long, then goes back.
const SKY_STAY: f64 = 8.0;
/// The lamps of a room come back on by themselves.
const LAMPS_OUT: f64 = 5.0;
/// How long a duck stays.
const DUCK: f64 = 48.0;
/// The film: frames a second, and how many.
const FILM: (f64, usize) = (10.0, 36);

/// A level that eases from where it is to where it should be. Something that began "now" begins
/// with the next frame (`t0` is not a number until then): between two frames the clock stands.
#[derive(Clone, Copy, Debug)]
pub(super) struct Glide {
    from: f32,
    to: f32,
    t0: f64,
    over: f64,
}

impl Glide {
    const fn at_rest(v: f32) -> Glide {
        Glide { from: v, to: v, t0: f64::NEG_INFINITY, over: EASE }
    }
    fn at(&self, t: f64) -> f32 {
        if self.t0.is_nan() {
            return self.from;
        }
        let u = ((t - self.t0) / self.over).clamp(0.0, 1.0) as f32;
        // (there: that very number, whatever the sum would round to)
        if u >= 1.0 { self.to } else { self.from + (self.to - self.from) * u * u * (3.0 - 2.0 * u) }
    }
    /// From where it is at `t` (the last frame) to `to`.
    fn go(&mut self, to: f32, t: f64, over: f64) {
        if self.to != to {
            *self = Glide { from: self.at(t), to, t0: f64::NAN, over };
        }
    }
}

/// Something short that plays out: what, and when it began.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Bell,
    Whistle,
    Stoke(usize),
    Pat(String),
    Duck(i32),
}

impl Act {
    /// How long it goes on; and the moment calm mode shows of it.
    fn len(&self) -> (f64, f64) {
        match self {
            Act::Bell => (rw::Play::WAVE as f64 + 1.6, 0.9),
            Act::Whistle => (rw::Play::WHISTLE as f64, 0.5),
            Act::Stoke(_) => (rw::Play::STOKE as f64, 0.8),
            Act::Pat(_) => (rw::Play::PAT as f64, 1.2),
            Act::Duck(_) => (DUCK, 8.0),
        }
    }
}

/// Someone put off: until when (unix secs), for the how-manieth time, and which wait it was.
#[derive(Clone, Debug)]
struct Snooze {
    id: String,
    until: f64,
    n: usize,
    since: f64,
}

/// What finding looks through.
#[derive(Clone, Debug)]
pub(super) struct One {
    pub id: String,
    hay: String,
    name: String,
    waits: bool,
}

/// Typing a few letters to find someone.
#[derive(Clone, Debug, Default)]
pub(super) struct Find {
    pub text: String,
    /// which of the matches
    pub at: usize,
}

/// A picture being taken: the scene without its words.
struct Film {
    /// one picture, or a film of so many
    n: usize,
    /// when the next one is due, and how long one lasted (seconds)
    next: f64,
    each: f64,
    size: (i32, i32),
    hd: bool,
    frames: Vec<Vec<u16>>,
}

/// The last picture, small, on its white card (`at`: its cells, once it has a place).
pub(super) struct Card {
    pub t0: f64,
    pub at: Option<Rect>,
    pub w: i32,
    pub px: Vec<[f32; 3]>,
    pub film: bool,
}

/// The plaque that is up: what it is about and since when, what it says, and where it hangs.
struct Up {
    what: Thing,
    at: rw::Place,
    t0: f64,
    says: Plaque,
    spot: plaques::Spot,
}

/// What is under way (kept on the [`View`]).
pub struct Play {
    /// the last frame's clocks: the frame's, the wall's
    t: f64,
    now: f64,
    calm: bool,
    /// (snapshots) what begins next began so long before
    skew: f64,
    acts: Vec<(Act, f64)>,
    ducks: i32,
    /// rooms whose lamps were flicked: how far out, and when they come back on
    dark_rooms: Vec<(usize, Glide, f64)>,
    asleep: Vec<Snooze>,
    /// their cups and moons: how much of them is there
    moons: Vec<(String, Glide)>,
    /// everyone on the last frame, as the list has them
    pub(super) folk: Vec<One>,
    pub(super) find: Option<Find>,
    /// only those who need you are lit
    need: bool,
    /// each one's light, and how dark the rest is
    levels: HashMap<String, Glide>,
    night: Glide,
    /// the keys' board; the words over the picture
    pub(super) legend: Glide,
    /// where it hangs, and the plaque; in a picture of so many cells
    legend_at: Option<Rect>,
    up: Option<Up>,
    size: (u16, u16),
    words: Glide,
    /// the scene's boards: away while a picture is taken
    boards: Glide,
    /// the hour's turn, and when it goes back
    sky: Glide,
    sky_back: f64,
    /// what the pointer is on, since when; what was clicked
    over: Option<(Thing, rw::Place, f64)>,
    pinned: Option<(Thing, rw::Place, f64)>,
    tour: Option<(Option<String>, f64)>,
    touched: f64,
    film: Option<Film>,
    pub(super) flash: f64,
    pub(super) card: Option<Card>,
    /// what is to be said in the footer: from here, and from the film's own thread
    say: Option<String>,
    done: Option<std::sync::mpsc::Receiver<String>>,
}

impl Default for Play {
    fn default() -> Self {
        let past = f64::NEG_INFINITY;
        Play {
            t: 0.0,
            now: 0.0,
            calm: false,
            skew: 0.0,
            acts: vec![],
            ducks: 0,
            dark_rooms: vec![],
            asleep: vec![],
            moons: vec![],
            folk: vec![],
            find: None,
            need: false,
            levels: HashMap::new(),
            night: Glide::at_rest(0.0),
            legend: Glide::at_rest(0.0),
            legend_at: None,
            up: None,
            size: (0, 0),
            words: Glide::at_rest(1.0),
            boards: Glide::at_rest(1.0),
            sky: Glide::at_rest(0.0),
            sky_back: past,
            over: None,
            pinned: None,
            tour: None,
            touched: past,
            film: None,
            flash: past,
            card: None,
            say: None,
            done: None,
        }
    }
}

impl Find {
    /// Who matches: every word typed is somewhere in its task, project, agent or branch.
    pub(super) fn hits<'a>(&self, folk: &'a [One]) -> Vec<&'a One> {
        let want: Vec<String> = self.text.to_lowercase().split_whitespace().map(String::from).collect();
        folk.iter().filter(|o| want.iter().all(|w| o.hay.contains(w.as_str()))).collect()
    }
}

impl Play {
    /// You pressed or clicked something: the tour waits.
    pub(super) fn touch(&mut self) {
        self.touched = f64::NAN;
    }
    /// Every letter typed is part of a name to find.
    pub fn typing(&self) -> bool {
        self.find.is_some()
    }
    fn begin(&mut self, a: Act) {
        self.acts.push((a, f64::NAN));
    }
    /// How long ago `a` began, if it is under way.
    fn since(&self, is: impl Fn(&Act) -> bool) -> Option<f64> {
        self.acts.iter().rev().find(|a| is(&a.0)).map(|a| if a.1.is_nan() { 0.0 } else { self.t - a.1 })
    }
    /// How far the sky is turned from the clock's hour now (hours).
    pub fn sky_turn(&self, t: f64) -> f64 {
        self.sky.at(t) as f64
    }
    /// The turn it is on its way to, while it is not the clock's hour: its light goes there
    /// gradually, what is painted of it (the HD look's) is made for that hour at once.
    pub fn sky_to(&self, t: f64) -> Option<f64> {
        (self.sky.to != 0.0 || self.sky.at(t) != 0.0).then_some(self.sky.to as f64)
    }
    /// How much of the words is there (1 all).
    pub(super) fn words(&self, t: f64) -> f32 {
        self.words.at(t)
    }
    pub(super) fn hushed(&self) -> bool {
        self.words.to == 0.0
    }
    /// (a snapshot) What begins now began `secs` ago.
    pub(super) fn ago(&mut self, secs: f64) {
        self.skew = secs;
    }
    /// ... so long that what makes way for it has.
    pub(super) fn skewed(&self) -> bool {
        self.skew > 0.3
    }
    /// How brightly `id` is lit, 0..1.
    pub(super) fn level(&self, id: &str) -> f32 {
        self.levels.get(id).map_or(1.0, |g| g.at(self.t))
    }
    pub(super) fn dark(&self) -> f32 {
        self.night.at(self.t)
    }
    /// The board of keys is up, or the words are away: a click is for that.
    pub(super) fn covers(&self) -> bool {
        self.legend.to > 0.0 || self.hushed()
    }
    /// The seconds still left of `id`'s snooze.
    #[cfg(test)]
    pub(super) fn left(&self, id: &str) -> Option<f64> {
        self.asleep.iter().find(|s| s.id == id).map(|s| s.until - self.now)
    }
    /// The cells of what hangs over the scene: the plaque, the board of keys, the last picture.
    pub(super) fn hung(&self) -> Vec<Rect> {
        self.up.iter().map(|u| u.spot.rect(u.says.tall())).chain(self.legend_at).chain(self.card.as_ref().and_then(|c| c.at)).collect()
    }
    /// Where the workers' names make way (standard px): for a board that hangs there, for the hand
    /// that pats one of them.
    pub(super) fn ways(&self, live: &rw::Live, t: f64) -> Vec<[i32; 4]> {
        let mut v: Vec<[i32; 4]> = self.hung().iter().map(plaques::px_of).collect();
        for (a, _) in &self.acts {
            if let Act::Pat(id) = a
                && let Some((x, y, _, tall)) = live.body(id, t)
            {
                let (x, top) = (x as i32, (y - tall) as i32);
                v.push([x - 6, top - 14, x + 12, top + 2]);
            }
        }
        v
    }
    /// What has its plaque up: the pinned thing, else what the pointer rests on; and since when.
    fn asked(&self) -> Option<(Thing, rw::Place, f64)> {
        let over = self.over.filter(|o| self.t - o.2 >= DWELL && !matches!(o.0, Thing::Bell | Thing::Whistle | Thing::Spring | Thing::Lamp(_)));
        self.pinned.or(over.map(|o| (o.0, o.1, o.2 + DWELL)))
    }
    /// A plaque that needs the machine's busiest processes is up (or about to be).
    pub(super) fn wants_procs(&self) -> bool {
        self.pinned.iter().chain(&self.over).any(|o| matches!(o.0, Thing::Kiln(_) | Thing::Vein | Thing::Cistern))
    }
    /// What to say in the footer, once.
    pub(super) fn word(&mut self) -> Option<String> {
        if let Some(Ok(s)) = self.done.as_ref().map(|d| d.try_recv()) {
            self.done = None;
            return Some(s);
        }
        self.say.take()
    }

    /// Those put off step out of the line: no ticket, no count; they are idle until their time is
    /// up, or until something new comes of them.
    pub(super) fn set_aside(&mut self, b: &mut Board, now: f64) {
        self.asleep.retain_mut(|s| {
            // (still the same wait: a made-up crowd's begins a little later every frame)
            let same = b.agents.iter().find(|a| a.id == s.id && a.waiting().is_some() && (a.since - s.since).abs() < 2.0);
            same.is_some_and(|a| {
                s.since = a.since;
                now < s.until
            })
        });
        for s in &self.asleep {
            let Some(i) = b.find(&s.id) else { continue };
            let a = &mut b.agents[i];
            let ask = a.waiting() == Some(Wait::Ask);
            a.doing = Doing::Idle;
            a.put_off = Some(s.until - now);
            let project = a.project.clone();
            b.tickets.retain(|&t| t != i);
            b.top.need = b.top.need.saturating_sub(1);
            b.top.asking = b.top.asking.saturating_sub(ask as _);
            b.top.idle += 1;
            for n in b.groups.iter_mut().filter(|g| g.name == project).map(|g| &mut g.waiting) {
                *n = n.saturating_sub(1);
            }
            b.plots.iter_mut().filter(|g| g.name == project).for_each(|g| g.waiting.retain(|&w| w != i));
        }
        if !self.asleep.is_empty() {
            b.top.oldest = b.tickets.iter().map(|&i| b.agents[i].wait_age(now)).fold(0.0, f64::max);
        }
    }

    /// What the scene acts out this frame.
    pub(super) fn scene(&self, b: &Board, calm: bool) -> rw::Play {
        let mut p = rw::Play { bare: 1.0 - self.words.at(self.t) * self.boards.at(self.t), ..Default::default() };
        p.who.extend(self.moons.iter().map(|(id, g)| (id.clone(), Bit::Cup(g.at(self.t)))));
        for (a, t0) in &self.acts {
            let (len, still) = a.len();
            let s = if calm { still } else { self.t - t0 } as f32;
            match a {
                Act::Bell => {
                    p.shows.push(Show::Bell(s));
                    for (n, &i) in b.tickets.iter().enumerate() {
                        let s = if calm { s } else { s - rw::Play::after_bell(n.min(12)) };
                        p.who.push((b.agents[i].id.clone(), Bit::Wave(s)));
                    }
                }
                Act::Whistle => p.shows.push(Show::Whistle(s)),
                Act::Stoke(i) => p.shows.push(Show::Stoke(*i, s)),
                Act::Pat(id) => p.who.push((id.clone(), Bit::Pat(s))),
                Act::Duck(n) => p.shows.push(Show::Duck(*n, s, if calm { 9.0 } else { (t0 + len - self.t) as f32 })),
            }
        }
        for (i, g, _) in &self.dark_rooms {
            let v = g.at(self.t);
            p.shows.push(Show::Dark(*i, if calm { (v * 2.0).round() / 2.0 } else { v }));
        }
        p
    }

    /// The scene without its words goes by (`px`, `w` x `h`): keep it, if a picture is being taken.
    pub(super) fn expose(&mut self, cv: &crate::ui::canvas::Canvas, hd: bool) {
        let Some(f) = self.film.as_mut().filter(|f| f.next.is_nan() || self.t >= f.next) else { return };
        if f.frames.is_empty() {
            (f.size, f.hd) = ((cv.w, cv.h), hd);
            f.next = self.t;
            f.each = self.t;
            self.flash = self.t - self.skew;
            self.card = Some(Card { t0: self.t - self.skew, film: f.n > 1, ..small(cv, if hd { 64 } else { 32 }) });
        }
        if f.size != (cv.w, cv.h) {
            // (the window changed under it: what there is of it is the film)
            f.n = f.frames.len().max(1);
        } else {
            f.next += 1.0 / FILM.0;
            f.frames.push(cv.px.iter().map(|p| pack(*p)).collect());
        }
        if f.frames.len() < f.n {
            return;
        }
        let mut f = self.film.take().unwrap();
        self.boards.go(1.0, self.t, EASE);
        // (a frame lasts as long as they came apart)
        f.each = (self.t - f.each) / (f.frames.len().max(2) - 1) as f64;
        let (tx, rx) = std::sync::mpsc::channel();
        self.done = Some(rx);
        let when = self.now;
        std::thread::spawn(move || {
            let _ = tx.send(develop(&f, when).unwrap_or_else(|e| format!("couldn't save the picture: {e}")));
        });
    }

    /// Turn the sky by `by` hours from where it is going.
    fn turn_sky(&mut self, by: f32) {
        let to = (self.sky.to + by).clamp(-12.0, 12.0);
        self.sky.go(to, self.t, 1.1);
        self.sky_back = f64::NAN;
    }
}

/// The picture `wide` px across or a little more (each px the mean of what it stands for).
fn small(cv: &crate::ui::canvas::Canvas, wide: i32) -> Card {
    let d = (cv.w / wide).max(1);
    let mean = |x: i32, y: i32| {
        let mut s = [0.0; 3];
        (0..d * d).for_each(|i| cv.get(x * d + i % d, y * d + i / d).iter().zip(&mut s).for_each(|(c, s)| *s += c / (d * d) as f32));
        s
    };
    let w = cv.w / d;
    Card { t0: 0.0, at: None, w, px: (0..cv.h / d * w).map(|i| mean(i % w, i / w)).collect(), film: false }
}

/// A colour in 16 bits: a film of the scene is held in little memory.
fn pack(p: [f32; 3]) -> u16 {
    let q = |v: f32, n: u32| (v.clamp(0.0, 255.0) * ((1 << n) - 1) as f32 / 255.0).round() as u16;
    (q(p[0], 5) << 11) | (q(p[1], 6) << 5) | q(p[2], 5)
}
fn unpack(v: u16) -> [u8; 3] {
    let q = |v: u16, n: u32| (v as u32 * 255 / ((1 << n) - 1)) as u8;
    [q(v >> 11, 5), q((v >> 5) & 63, 6), q(v & 31, 5)]
}

/// Where pictures go: `ROOTOP_PICTURES`, else your Pictures folder, else here.
fn album() -> std::path::PathBuf {
    let dir = std::env::var_os("ROOTOP_PICTURES").map(std::path::PathBuf::from);
    let home = || std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join("Pictures"));
    dir.or_else(home).filter(|d| d.is_dir()).unwrap_or_default()
}

/// What a picture or a film taken at `when` is called, by the clock here.
fn file_name(when: f64, film: bool) -> String {
    let (y, mo, d, h, mi) = crate::postcard::local_date(when);
    format!("rootworks-{y}-{:02}-{d:02}-{h:02}{mi:02}{:02}.{}", mo + 1, when as u64 % 60, if film { "gif" } else { "png" })
}

/// Write the picture (PNG) or the film (GIF); what to say about it.
fn develop(f: &Film, when: f64) -> std::io::Result<String> {
    let name = file_name(when, f.n > 1);
    let path = album().join(&name);
    develop_to(f, &path)?;
    let dir = path.parent().and_then(|p| p.file_name()).map_or("this folder".into(), |d| d.to_string_lossy().to_string());
    Ok(format!("saved {name} in {dir}"))
}

/// Px are doubled (more where they are large), so it looks as sharp as on the screen.
fn develop_to(f: &Film, path: &std::path::Path) -> std::io::Result<()> {
    let (w, hh) = (f.size.0 as usize, f.size.1 as usize);
    let z = if f.n > 1 { 1 + !f.hd as usize } else { 2 + 2 * !f.hd as usize };
    let grow = |px: &[u16], out: &mut dyn FnMut(u16)| {
        for y in 0..hh * z {
            for x in 0..w * z {
                out(px[y / z * w + x / z]);
            }
        }
    };
    if f.n > 1 {
        let film: Vec<Vec<_>> = f
            .frames
            .iter()
            .map(|p| {
                let mut v = Vec::with_capacity(w * hh * z * z);
                grow(p, &mut |c| v.push(Some(unpack(c))));
                v
            })
            .collect();
        let gif = crate::postcard::gif::encode((w * z) as u16, (hh * z) as u16, &film, &vec![(100.0 * f.each).round().max(2.0) as u16; film.len()], &[]);
        std::fs::write(path, gif)
    } else {
        let mut v = Vec::with_capacity(w * hh * z * z * 3);
        grow(&f.frames[0], &mut |c| v.extend(unpack(c)));
        crate::render::write_png(&path.to_string_lossy(), w * z, hh * z, &v)
    }
}

/// Before a frame: what began since the last one begins now, what is over goes, and every level
/// heads for where it should be.
pub(super) fn step(v: &mut View, b: &Board, inp: &Inputs) {
    let (t, focus) = (inp.t, v.focus.clone());
    tour(v, b, t);
    let p = &mut v.play;
    let begin = t - p.skew;
    let listed = board::listed(b, focus.as_deref());
    let folk = listed
        .iter()
        .map(|&(i, _)| {
            let a = &b.agents[i];
            let hay = format!("{} {} {} {} {}", a.name, a.project, a.provider, a.model, a.branch.as_deref().unwrap_or("")).to_lowercase();
            One { id: a.id.clone(), hay, name: a.name.clone(), waits: a.waiting().is_some() }
        })
        .collect();
    let before: Vec<One> = std::mem::replace(&mut p.folk, folk);
    // someone new asks while the words are away: they come back
    let waited = |o: &One| before.iter().any(|x| x.waits && x.id == o.id);
    if p.hushed() && !before.is_empty() && p.folk.iter().any(|o| o.waits && !waited(o)) {
        p.words.go(1.0, p.t, EASE);
    }
    p.now = inp.feed.now;
    // who is lit
    let found: Option<Vec<String>> = p.find.as_ref().filter(|f| !f.text.trim().is_empty()).map(|f| f.hits(&p.folk).iter().map(|o| o.id.clone()).collect());
    let visited = p.tour.as_ref().and_then(|x| x.0.clone()).filter(|id| v.sel.as_ref() == Some(id));
    type Lit = Box<dyn Fn(&board::Agent) -> f32>;
    let (night, lit): (f32, Lit) = if let Some(f) = found {
        (0.8, Box::new(move |a| f.contains(&a.id) as i32 as f32))
    } else if let Some(id) = visited {
        (0.5, Box::new(move |a| if a.id == id { 1.0 } else { 0.45 }))
    } else if p.need {
        (0.86, Box::new(|a| a.waiting().is_some() as i32 as f32))
    } else if let Some(f) = focus {
        (0.7, Box::new(move |a| (a.project == f) as i32 as f32))
    } else {
        (0.0, Box::new(|_| 1.0))
    };
    let was = p.t;
    p.night.go(night, was, EASE);
    for a in &b.agents {
        let to = lit(a);
        p.levels.entry(a.id.clone()).or_insert(Glide::at_rest(to)).go(to, was, EASE);
    }
    p.levels.retain(|id, _| b.agents.iter().any(|a| &a.id == id));
    // a moon comes up for whoever is put off, and goes down again when they are back
    for s in &p.asleep {
        if !p.moons.iter().any(|m| m.0 == s.id) {
            p.moons.push((s.id.clone(), Glide::at_rest(0.0)));
        }
    }
    for (id, g) in &mut p.moons {
        g.go(p.asleep.iter().any(|s| s.id == *id) as i32 as f32, was, EASE);
    }
    // what goes back by itself
    if p.sky_back.is_nan() {
        p.sky_back = begin + SKY_STAY;
    }
    if p.sky.to != 0.0 && t > p.sky_back {
        p.sky.go(0.0, was, 2.6);
    }
    for (_, g, back) in &mut p.dark_rooms {
        if back.is_nan() {
            *back = begin + LAMPS_OUT;
        }
        if t > *back {
            g.go(0.0, was, 0.9);
        }
    }
    // the clock of what just began
    let starts = [&mut p.night, &mut p.legend, &mut p.words, &mut p.boards, &mut p.sky].into_iter().chain(p.levels.values_mut());
    let starts = starts.chain(p.dark_rooms.iter_mut().map(|r| &mut r.1)).chain(p.moons.iter_mut().map(|m| &mut m.1));
    for g in starts.filter(|g| g.t0.is_nan()) {
        // (calm: there at once)
        g.t0 = if inp.calm { f64::NEG_INFINITY } else { begin };
    }
    for a in p.acts.iter_mut().filter(|a| a.1.is_nan()) {
        a.1 = begin;
    }
    for o in p.over.iter_mut().chain(&mut p.pinned).filter(|o| o.2.is_nan()) {
        o.2 = begin;
    }
    if p.touched.is_nan() {
        p.touched = t;
    }
    p.acts.retain(|(a, t0)| t - t0 < a.len().0);
    p.moons.retain(|(_, g)| g.to > 0.0 || g.at(t) > 0.0);
    p.dark_rooms.retain(|(_, g, back)| t <= *back || g.at(t) > 0.0);
    if p.card.as_ref().is_some_and(|c| t - c.t0 > plaques::SHOWN) {
        p.card = None;
    }
    (p.t, p.calm) = (t, inp.calm);
}

/// The tour: who it is with, and on to the next when their time is up. Those who need you first,
/// then the rest as the list has them; while you are doing something yourself it waits.
fn tour(v: &mut View, b: &Board, t: f64) {
    let Some((at, t0)) = v.play.tour.clone() else { return };
    // (and while one's own page is open)
    if v.den.whose().is_some() || v.play.find.is_some() || v.play.touched.is_nan() && at.is_some() || t - v.play.touched < QUIET && at.is_some() {
        // (and goes on from whoever you left picked)
        v.play.tour = Some((v.sel.clone().or(at), t - VISIT));
        return;
    }
    if at.is_some() && t - t0 < VISIT {
        return;
    }
    let all: Vec<&str> = board::listed(b, v.focus.as_deref()).iter().map(|q| b.agents[q.0].id.as_str()).collect();
    let i = at.and_then(|id| all.iter().position(|x| **x == id)).map_or(0, |i| i + 1);
    let next = (!all.is_empty()).then(|| all[i % all.len()].to_string());
    v.sel = next.clone();
    // (the key that began it is not a reason to wait)
    v.play.touched = f64::NEG_INFINITY;
    v.play.tour = Some((next, t));
}

/// "15m", "1h"
fn span(secs: f64) -> String {
    if secs >= 3600.0 { format!("{:.0}h", secs / 3600.0) } else { format!("{:.0}m", (secs / 60.0).ceil()) }
}

/// Put the picked one off: 15 minutes, then an hour, then not at all.
fn snooze(v: &mut View) -> Key {
    let Some(id) = v.sel.clone() else { return Key::Flash("pick someone who waits on you first (n), then s puts them off 15m".into()) };
    let p = &mut v.play;
    let Some(one) = p.folk.iter().find(|o| o.id == id) else { return Key::Done };
    let name = one.name.clone();
    if let Some(i) = p.asleep.iter().position(|s| s.id == id) {
        let s = &mut p.asleep[i];
        s.n += 1;
        if let Some(d) = SNOOZE.get(s.n) {
            s.until = p.now + d;
            return Key::Flash(format!("{name}: back in {} · s again brings them back", span(*d)));
        }
        p.asleep.remove(i);
        return Key::Flash(format!("{name} is back in line"));
    }
    if !one.waits {
        return Key::Flash("only someone who waits on you can be put off".into());
    }
    let since = v.waits.get(&id).copied().unwrap_or(p.now);
    p.asleep.push(Snooze { id, until: p.now + SNOOZE[0], n: 0, since });
    Key::Flash(format!("{name}: back in {} · s again for an hour", span(SNOOZE[0])))
}

/// The keys while a name is being typed.
fn type_key(v: &mut View, code: KeyCode) -> Key {
    let p = &mut v.play;
    let f = p.find.as_mut().unwrap();
    let hits: Vec<String> = f.hits(&p.folk).iter().map(|o| o.id.clone()).collect();
    let n = hits.len().max(1);
    f.at = f.at.min(n - 1);
    match code {
        KeyCode::Char(c) => {
            f.text.push(c);
            f.at = 0;
        }
        KeyCode::Backspace if f.text.is_empty() => p.find = None,
        KeyCode::Backspace => {
            f.text.pop();
            f.at = 0;
        }
        KeyCode::Tab | KeyCode::Down | KeyCode::Right => f.at = (f.at + 1) % n,
        KeyCode::BackTab | KeyCode::Up | KeyCode::Left => f.at = (f.at + n - 1) % n,
        KeyCode::Enter => {
            let Some(id) = hits.get(f.at) else { return Key::Done };
            v.sel = Some(id.clone());
            p.find = None;
        }
        KeyCode::Esc => p.find = None,
        _ => {}
    }
    Key::Done
}

/// The scene's own keys (None: not one of them). Before the view's, which have the rest.
pub(super) fn key(v: &mut View, code: KeyCode) -> Option<Key> {
    if v.play.typing() {
        return Some(type_key(v, code));
    }
    let scene = !v.spots.is_empty() || v.scene;
    let p = &mut v.play;
    let t = p.t;
    // (any key closes the board of keys, and does what it does)
    if p.legend.to > 0.0 {
        p.legend.go(0.0, t, 0.3);
        if matches!(code, KeyCode::Char('?') | KeyCode::Esc) {
            return Some(Key::Done);
        }
    }
    // anything that needs words has them back
    if p.hushed() && !matches!(code, KeyCode::Char('h' | 'c' | 'C' | 'b' | 'e' | 'd' | 'w' | ',' | '.' | '<' | '>')) {
        p.words.go(1.0, t, EASE);
        if code == KeyCode::Esc {
            return Some(Key::Done);
        }
    }
    // (the board without a picture has the two that need none)
    match code {
        KeyCode::Char('/') => {
            p.find = Some(Find::default());
            v.all = false;
            return Some(Key::Done);
        }
        KeyCode::Char('s') => return Some(snooze(v)),
        KeyCode::Char('w') => {
            p.need = !p.need;
            let n = p.folk.iter().filter(|o| o.waits).count();
            return Some(Key::Flash(match (p.need, n) {
                (false, _) => "everyone in the light again".into(),
                (true, 0) => "no one needs you: all is dark and quiet · w again".into(),
                (true, n) => format!("only the {n} who need you · w again for everyone"),
            }));
        }
        KeyCode::Esc if p.pinned.is_some() => {
            p.pinned = None;
            return Some(Key::Done);
        }
        KeyCode::Esc if p.tour.is_some() => {
            p.tour = None;
            v.sel = None;
            return Some(Key::Flash("the tour is over".into()));
        }
        KeyCode::Esc if p.need => {
            p.need = false;
            return Some(Key::Done);
        }
        KeyCode::Esc if p.sky.to != 0.0 => {
            p.sky.go(0.0, t, 1.6);
            return Some(Key::Done);
        }
        _ if !scene => return None,
        _ => {}
    }
    Some(match code {
        KeyCode::Char('?') => {
            p.legend.go(1.0, t, 0.4);
            Key::Done
        }
        KeyCode::Char('h') => {
            let on = p.hushed();
            p.words.go(on as i32 as f32, t, 0.6);
            p.pinned = None;
            if on { Key::Done } else { Key::Flash("just the picture · h brings the words back".into()) }
        }
        KeyCode::Char('t') => {
            let on = p.tour.is_none();
            p.tour = on.then_some((None, f64::NAN));
            if !on {
                v.sel = None;
            }
            v.all = false;
            Key::Flash(if on { "a tour of everyone: it waits while you do something · t ends it" } else { "the tour is over" }.into())
        }
        KeyCode::Char(c @ ('c' | 'C')) => {
            if p.film.is_some() || p.done.is_some() {
                return Some(Key::Flash("one picture at a time".into()));
            }
            if c == 'C' && p.calm {
                return Some(Key::Flash("nothing moves in calm mode: c takes a picture".into()));
            }
            let n = if c == 'C' { FILM.1 } else { 1 };
            p.boards = Glide::at_rest(0.0);
            p.film = Some(Film { n, next: f64::NAN, each: 0.0, size: (0, 0), hd: false, frames: vec![] });
            if n > 1 { Key::Flash(format!("filming {:.0} seconds …", n as f64 / FILM.0)) } else { Key::Done }
        }
        KeyCode::Char(',' | '<') => {
            p.turn_sky(-1.0);
            Key::Done
        }
        KeyCode::Char('.' | '>') => {
            p.turn_sky(1.0);
            Key::Done
        }
        KeyCode::Char('b') => ring(p),
        KeyCode::Char('e') => whistle(p),
        KeyCode::Char('d') => duck(p),
        KeyCode::Char(' ') => {
            let Some(id) = v.sel.clone() else { return Some(Key::Flash("pick someone first, then space pats them".into())) };
            if p.since(|a| matches!(a, Act::Pat(x) if *x == id)).is_none() {
                p.begin(Act::Pat(id));
            }
            Key::Done
        }
        _ => return None,
    })
}

/// Ring the porch's bell.
fn ring(p: &mut Play) -> Key {
    if p.since(|a| *a == Act::Bell).is_none() {
        p.begin(Act::Bell);
    }
    match p.folk.iter().filter(|o| o.waits).count() {
        0 => Key::Flash("the porch is empty: no one needs you".into()),
        _ => Key::Done,
    }
}

fn whistle(p: &mut Play) -> Key {
    if p.since(|a| *a == Act::Whistle).is_none() {
        p.begin(Act::Whistle);
    }
    Key::Done
}

/// One more duck for the hot spring, up to seven.
fn duck(p: &mut Play) -> Key {
    if p.acts.iter().filter(|a| matches!(a.0, Act::Duck(_))).count() >= 7 {
        return Key::Flash("seven ducks: the spring is full".into());
    }
    p.begin(Act::Duck(p.ducks));
    p.ducks += 1;
    if p.ducks % 7 == 0 { Key::Flash("her majesty".into()) } else { Key::Done }
}

/// The thing in the scene at an absolute cell: not under a board, not outside the picture.
fn thing(v: &View, col: u16, row: u16) -> Option<(Thing, rw::Place)> {
    let r = v.art_at.filter(|_| v.scene && !v.all)?;
    let within = |r: &Rect| col >= r.x && col < r.x + r.width && row >= r.y && row < r.y + r.height;
    if !within(&r) || v.cover.iter().any(within) {
        return None;
    }
    let x = (col - r.x) as i32 * 2;
    let (what, mut at) = v.live.thing_at(x + 1, (row - r.y) as i32 * 4 + 2)?;
    // (the vein runs from wall to wall: what it says hangs by where you point)
    if what == Thing::Vein {
        (at.0, at.2) = ((x - 3).max(at.0), (x + 5).min(at.2));
    }
    Some((what, at))
}

/// The pointer moved to an absolute cell. True: something else of the scene is under it now.
pub(super) fn hover(v: &mut View, col: u16, row: u16) -> bool {
    // (a worker is in front of what is behind it)
    let who = v.hits.iter().any(|(r, id)| !id.is_empty() && col >= r.x && col < r.x + r.width && row >= r.y && row < r.y + r.height);
    let what = if who { None } else { thing(v, col, row) };
    let new = v.play.over.map(|o| o.0) != what.map(|w| w.0);
    if new {
        v.play.over = what.map(|(w, r)| (w, r, f64::NAN));
    }
    new
}

/// A click at an absolute cell where no one stands. True: it was for something in the scene.
pub(super) fn click(v: &mut View, col: u16, row: u16) -> bool {
    if v.play.legend.to > 0.0 {
        v.play.legend.go(0.0, v.play.t, 0.3);
        return true;
    }
    if v.play.hushed() {
        v.play.words.go(1.0, v.play.t, EASE);
        return true;
    }
    let what = thing(v, col, row);
    let p = &mut v.play;
    let was = p.pinned.take();
    let Some((w, at)) = what else { return was.is_some() };
    // (a click says what its key says)
    let said = match w {
        Thing::Bell => ring(p),
        Thing::Whistle => whistle(p),
        Thing::Spring => duck(p),
        Thing::Lamp(i) => {
            flick(p, i);
            Key::Done
        }
        _ => {
            if let Thing::Kiln(i) = w
                && p.since(|a| *a == Act::Stoke(i)).is_none()
            {
                p.begin(Act::Stoke(i));
            }
            // (a second click on it takes its plaque down)
            if was.is_none_or(|o| o.0 != w) {
                p.pinned = Some((w, at, f64::NAN));
            }
            Key::Done
        }
    };
    if let Key::Flash(s) = said {
        p.say = Some(s);
    }
    true
}

/// Room `i`'s lamps: out, or on again if they are out.
fn flick(p: &mut Play, i: usize) {
    let r = match p.dark_rooms.iter().position(|r| r.0 == i) {
        Some(at) => &mut p.dark_rooms[at],
        None => {
            p.dark_rooms.push((i, Glide::at_rest(0.0), f64::NAN));
            p.dark_rooms.last_mut().unwrap()
        }
    };
    if r.1.to > 0.0 {
        r.2 = f64::NEG_INFINITY;
    } else {
        r.1.go(1.0, p.t, 0.4);
        r.2 = f64::NAN;
    }
}

/// The machine's busiest processes, by CPU (cores) and by memory (bytes): names only.
#[derive(Clone, Default, Debug)]
pub struct Busy {
    pub cpu: Vec<(String, f32)>,
    pub mem: Vec<(String, u64)>,
}

impl Busy {
    const TOP: usize = 4;
    pub fn of(s: &crate::collect::Snapshot) -> Busy {
        let mut all: HashMap<&str, (f32, u64)> = HashMap::new();
        let rows = s.projects.iter().flat_map(|g| g.procs.iter().map(|p| (p.name.as_str(), p.cpu, p.mem)));
        for (name, cpu, mem) in rows.chain(s.others.iter().map(|o| (o.name.as_str(), o.cpu, o.mem))) {
            let e = all.entry(name).or_default();
            *e = (e.0 + cpu / 100.0, e.1 + mem);
        }
        let mut cpu: Vec<_> = all.iter().map(|(n, v)| (n.to_string(), v.0)).collect();
        let mut mem: Vec<_> = all.iter().map(|(n, v)| (n.to_string(), v.1)).collect();
        cpu.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        mem.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        cpu.truncate(Self::TOP);
        mem.truncate(Self::TOP);
        Busy { cpu, mem }
    }
    /// A made-up machine's.
    pub fn demo(load: f32) -> Busy {
        let g = |v: f32| (v * (1u64 << 30) as f32) as u64;
        Busy {
            cpu: [("python3.12", 2.6), ("rustc", 1.9), ("node", 0.8), ("WindowServer", 0.2)].map(|(n, c)| (n.to_string(), c * load)).to_vec(),
            mem: [("python3.12", 6.4), ("node", 3.1), ("Browser", 2.2), ("rust-analyzer", 1.6)].map(|(n, m)| (n.to_string(), g(m))).to_vec(),
        }
    }
}

/// What the plaque at `w` says.
fn says(play: &Play, live: &rw::Live, w: Thing, b: &Board, inp: &Inputs) -> Option<Plaque> {
    use super::draw::{self, short_tokens};
    let m = &inp.mach;
    let pct = |u: f32| format!("{:.0}%", u * 100.0);
    let gb = |u: f32| if u >= 9.95 { format!("{u:.0}G") } else { format!("{u:.1}G") };
    let bytes = |u: u64| gb(u as f32 / (1u64 << 30) as f32);
    Some(match w {
        Thing::Kiln(i) => {
            let (a, b) = live.kiln_cores(i)?;
            let (of, p) = (m.cores.get(a..b)?, m.cores.get(a)?.0);
            let load = of.iter().map(|c| c.1).sum::<f32>() / of.len() as f32;
            // (numbered within its kind, which is only told where there are two)
            let first = m.cores[..a].iter().filter(|c| c.0 == p).count() + 1;
            let two = m.cores.iter().any(|c| c.0 != p);
            let kind = if !two { String::new() } else { format!("{} ", if p { m.kinds.fast } else { m.kinds.slow }) };
            let which = if b - a == 1 { format!("core {first}") } else { format!("cores {first}–{}", first + b - a - 1) };
            let mut s = Plaque::new(format!("{kind}{which}"), pct(load));
            s.bar = Some(load);
            s.head = format!("busiest now, on all {} cores", m.cores.len());
            let most = inp.busy.cpu.first().map_or(1.0, |c| c.1.max(0.01));
            for (n, c) in inp.busy.cpu.iter().filter(|c| c.1 >= 0.005) {
                s.row(None, n, if *c >= 0.995 { format!("{c:.1} cores") } else { pct(*c) }, c / most);
            }
            s
        }
        Thing::Hour(h) => {
            let now = (inp.hour - play.sky_turn(inp.t)).rem_euclid(24.0);
            let day = super::live_day(b, &inp.feed, now);
            let all = inp.feed.page.hours.last().map_or(0, |d| d[h]);
            let mut s =
                Plaque::new(format!("{h:02}:00 to {:02}:00", (h + 1) % 24), if all > 0 { format!("{} tokens", short_tokens(all)) } else { String::new() });
            if all == 0 {
                s.head = if h as f64 > now { "still to come".into() } else { "nothing was spent".into() };
                return Some(s);
            }
            let mut left = 1.0;
            for d in day.who.iter().filter(|d| d.part[h] > 0.004) {
                s.row(Some(d.hue), &d.name, pct(d.part[h]), d.part[h]);
                left -= d.part[h];
            }
            if left > 0.02 {
                s.row(None, "others", pct(left), left);
            }
            s
        }
        Thing::Flask => {
            let day = super::live_day(b, &inp.feed, (inp.hour - play.sky_turn(inp.t)).rem_euclid(24.0));
            let mut s = Plaque::new("today".into(), format!("{} tokens", short_tokens(b.top.tokens)));
            if let Some(c) = b.top.cost_today.filter(|_| inp.show_cost) {
                s.head = format!("≈{} at list prices", board::money(c));
            }
            for d in &day.who {
                s.row(Some(d.hue), &d.name, d.tok.clone(), d.all);
            }
            s
        }
        Thing::Vein => {
            let mut s = Plaque::new("memory".into(), format!("{} of {}", gb(m.mem), gb(m.mem_tot)));
            s.bar = Some(m.mem / m.mem_tot.max(0.1));
            s.head = ["plenty left", "getting tight", "nearly out"][(m.press as usize).min(2)].into();
            let most = inp.busy.mem.first().map_or(1, |c| c.1.max(1)) as f32;
            for (n, c) in &inp.busy.mem {
                s.row(None, n, bytes(*c), *c as f32 / most);
            }
            s
        }
        Thing::Cistern => {
            let mut s = Plaque::new("swap".into(), format!("{} of {}", gb(m.swap), gb(m.swap_tot)));
            s.bar = Some(m.swap / m.swap_tot.max(0.1));
            s.head = if m.swapping > 0.0 { "memory is being moved to the disk now" } else { "memory kept on the disk" }.into();
            s
        }
        Thing::Gems => {
            let mut s = Plaque::new("graphics".into(), pct(m.gpu));
            s.bar = Some(m.gpu);
            s
        }
        Thing::Room(i) => {
            let (name, ids) = live.room_of(i, inp.t)?;
            let mut s = Plaque::new(
                name.into(),
                match ids.len() {
                    0 => "empty".into(),
                    1 => "1 here".into(),
                    n => format!("{n} here"),
                },
            );
            for id in ids {
                let Some(a) = b.find(id).map(|i| &b.agents[i]) else { continue };
                s.row(Some(hues::pair(a.hue)), &draw::terse(&a.name), board::age(board::now_for(a, inp.feed.now)), 0.0);
            }
            s
        }
        Thing::Bell | Thing::Whistle | Thing::Spring | Thing::Lamp(_) => return None,
    })
}

/// What no board should hide, and how dear it is: who waits on you, then everyone's face, the signs,
/// the list and the card (`over`, cells of the scene), what is written, the leaflings on their
/// bench, and whatever else than `what` can be pointed at.
pub(super) fn dear(live: &rw::Live, b: &Board, t: f64, over: &[Rect], what: Option<Thing>) -> Vec<Dear> {
    // (the list, with the ends of its ropes)
    let mut v: Vec<Dear> = over.iter().map(|r| (plaques::px_of(&Rect { height: r.height + 1, ..*r }), 300.0)).collect();
    for a in &b.agents {
        let Some((x, y, hw, tall)) = live.body(&a.id, t) else { continue };
        let [x0, y0, x1, y1] = [x - hw, y - tall, x + hw, y].map(|q| q.round() as i32);
        // (its face, with what it has on its head or holds up; its feet matter less)
        let (face, up) = if a.waiting().is_some() { (2.5 * plaques::FACE, 8) } else { (plaques::FACE, 3) };
        v.extend([([x0, y0 - up, x1, y1 - 3], face), ([x0, y1 - 3, x1, y1], 12.0)]);
    }
    // (the porch's sign is 8 px tall, a ticket 4, a room's board between)
    let sign = |r: &[i32; 4]| match r[3] - r[1] {
        8.. => 1.5 * plaques::FACE,
        ..=4 => 150.0,
        _ => 40.0,
    };
    v.extend(live.keep.iter().map(|r| (*r, sign(r))));
    v.extend(live.tx.iter().map(|x| ([x.x * 2, x.y * 4, (x.x + x.s.chars().count() as i32) * 2, x.y * 4 + 4], 25.0)));
    if let Some(s) = &live.life.sky {
        let y = live.crust_y();
        v.push(([0, y - 26, s.beds, y - 2], 140.0));
    }
    v.extend(live.things().into_iter().filter(|q| Some(q.0) != what).map(|(_, r)| ([r.0, r.1, r.2, r.3], 12.0)));
    v
}

/// What hangs over the scene this frame and where, worked out before its words are written so that
/// none is cut in half. Each keeps its place while it is up.
pub(super) fn hang(v: &mut View, b: &Board, inp: &Inputs, size: (u16, u16), over: &[Rect]) {
    let (t, all) = (inp.t, v.all);
    let (p, live) = (&mut v.play, &v.live);
    if p.size != size {
        (p.size, p.up, p.legend_at) = (size, None, None);
        p.card.iter_mut().for_each(|c| c.at = None);
    }
    let was = p.up.take();
    if let Some((what, at, t0)) = p.asked().filter(|_| !all && p.words(t) >= 1.0)
        && let Some(says) = says(p, live, what, b, inp)
    {
        let was = was.filter(|u| (u.what, u.at) == (what, at));
        let spot = match &was {
            Some(u) if u.says.tall() == says.tall() => u.spot,
            _ => plaques::spot(at, says.tall(), size, &dear(live, b, t, over, Some(what)), was.as_ref().map(|u| u.spot)),
        };
        p.up = Some(Up { what, at, t0, says, spot });
    }
    if p.legend.to == 0.0 && p.legend.at(t) <= 0.01 {
        p.legend_at = None;
    } else if p.legend_at.is_none() {
        p.legend_at = Some(plaques::legend_at(size, &dear(live, b, t, over, None)));
    }
    if let Some(c) = p.card.as_mut().filter(|c| c.at.is_none()) {
        c.at = Some(plaques::picture_at(c, 1 + inp.hd as i32, size, &dear(live, b, t, over, None)));
    }
}

/// The boards that are up over the scene, the pictures and the flash, in the scene's area `p`.
/// Returns the cells they cover.
pub(super) fn boards(p: &mut Pen, px: &mut Px, play: &Play, b: &Board, inp: &Inputs, (sky, card): (u16, Option<Rect>)) -> Vec<Rect> {
    let (t, w, h) = (inp.t, p.area.width, p.area.height);
    let mut cover = vec![];
    // (what is written there already makes way: an island's sign shows through no picture)
    for r in play.hung() {
        (r.y..r.y + r.height).for_each(|y| {
            p.over(r.x, y, &" ".repeat(r.width as usize), super::draw::TXT, false);
        });
    }
    if let Some(u) = &play.up {
        cover.push(plaques::plaque(p, px, &u.says, u.at, u.spot, plaques::plaque_at(t, u.t0, inp.calm)));
    }
    if let Some(f) = &play.find {
        cover.push(plaques::find(p, px, f, &play.folk, b, (inp.feed.now, t, inp.calm), plaques::find_at(w, h, sky)));
    }
    let turn = play.sky_turn(t);
    if turn.abs() > 0.02 {
        // (beside the thermometer; the picked one's card keeps its place)
        let y = card.map_or(0, |r| r.y + r.height + 1);
        plaques::sundial(
            p,
            px,
            (8.min(w.saturating_sub(plaques::DIAL + 1)), if y + 2 > h { 0 } else { y }),
            inp.hour,
            inp.hour - turn,
            (turn.abs() as f32 * 2.5).min(1.0),
        );
    }
    if let Some(c) = &play.card {
        plaques::picture(px, c, t, inp.calm);
    }
    let open = play.legend.at(t);
    if let Some(r) = play.legend_at.filter(|_| open > 0.01) {
        plaques::legend(p, px, open, r);
        cover.push(r);
    }
    if !inp.calm {
        plaques::flash(px, t - play.flash);
    }
    cover
}

/// The scene's light where not everyone is in it: a pool round each one that is.
pub(super) fn shade(v: &View, b: &Board, (w, y0, h): (i32, i32, i32), t: f64) -> Option<rw::Shade> {
    let dark = v.play.dark();
    if dark < 0.004 {
        return None;
    }
    let n = v.play.levels.values().filter(|g| g.to > 0.5).count();
    let r = if n <= 4 { 24.0 } else { 18.0 };
    let mut pools: Vec<(f32, f32, f32, f32)> = b
        .agents
        .iter()
        .filter_map(|a| {
            let l = v.play.level(&a.id);
            let (x, y, _, tall) = v.live.body(&a.id, t).filter(|_| l > 0.01)?;
            Some((x, y - tall * 0.6, r, l))
        })
        .collect();
    // (the porch's sign is lit with those who wait under it)
    let wait = b.agents.iter().filter(|a| a.waiting().is_some()).map(|a| v.play.level(&a.id)).fold(0.0, f32::max);
    if let Some(s) = v.live.keep.iter().find(|s| s[3] - s[1] >= 8).filter(|_| wait > 0.01) {
        pools.extend((s[0] + 4..s[2]).step_by(8).map(|x| (x as f32, (s[1] + s[3]) as f32 / 2.0, 14.0, wait)));
    }
    Some(rw::Shade::new((w, y0, h), &pools, dark))
}

#[cfg(test)]
#[path = "play_tests.rs"]
mod tests;
