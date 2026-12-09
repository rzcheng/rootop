//! The rooms beside the board (graphics, 180x50 and up): a cutaway carved from the earth, three
//! tiers of three rooms, where each present agent sits in the room for what it is doing.
//!
//! - **Who goes where:** waiting (asking or done) on the bell porch, in ticket order; web work in
//!   the periscope, reading in the study, writing at the press, commands in the engine room,
//!   helpers out in the hive, thinking in the workshop; idle at the hot spring, napping in the
//!   dorm. A crashed agent is gone. A seat is kept while the agent stays in its room.
//! - **Light is status:** the rooms are painted once (`base`), then lit (`lit`): a cool, dark
//!   ambient; a lamp over every taken seat throwing a pool onto the floor; an empty room darker
//!   still; the porch amber while anyone waits. The lit layer is rebuilt only when the seats'
//!   occupancy changes, so a frame is a copy plus the figures.
//! - **Agents are never dimmed** by the light; they are drawn after it. Everyone but the waiters
//!   is desaturated (resting more, napping most), so waiting stays the only warm, saturated thing.
//! - **No pops:** an agent that changes seats crossfades out of the old one and into the new one
//!   over [`FADE_S`] (walking comes later).

use super::board::{Agent, Board, Doing, Prob, Wait};
use super::draw::{AMBER, age_c};
use crate::tokens::state::Activity;
use crate::ui::canvas::Canvas;
use crate::ui::hd::px::{Rgb, Spr, hx, mix};
use crate::ui::lab::{self, Figure, Kind};
use crate::ui::views::Pen;
use std::collections::HashMap;

/// The board's column beside the rooms.
pub const BOARD_W: u16 = 60;
/// A seat change crossfades over this long.
pub const FADE_S: f64 = 0.5;
/// Rooms show from this size (with graphics).
pub fn fits(w: u16, h: u16) -> bool {
    w >= 180 && h >= 50
}

/// The Sky Garden's rows over the rooms (from the view's row 1) in a body `h` rows tall.
pub fn garden_rows(h: u16) -> u16 {
    (h / 5).clamp(8, 12)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Room {
    Porch,
    Scope,
    Study,
    Press,
    Shop,
    Hive,
    Engine,
    Spring,
    Dorm,
}

impl Room {
    fn name(self) -> &'static str {
        match self {
            Room::Porch => "bell porch",
            Room::Scope => "periscope",
            Room::Study => "study",
            Room::Press => "press",
            Room::Shop => "workshop",
            Room::Hive => "hive",
            Room::Engine => "engine",
            Room::Spring => "hot spring",
            Room::Dorm => "dorm",
        }
    }
    /// the room's own colour: its earth is tinted a little toward it
    fn tint(self) -> Rgb {
        hx(match self {
            Room::Porch => 0x7a6648,
            Room::Scope => 0x4a5a6c,
            Room::Study => 0x5c4c6c,
            Room::Press => 0x5c5c5c,
            Room::Shop => 0x5a6a4a,
            Room::Hive => 0x6a6244,
            Room::Engine => 0x6a4c3c,
            Room::Spring => 0x3c5c5c,
            Room::Dorm => 0x3c3c5c,
        })
    }
    /// sitters sit on stools; the others stand or lie down
    fn stools(self) -> bool {
        !matches!(self, Room::Spring | Room::Dorm)
    }
}

/// The room for what an agent is doing; None: it is gone (crashed).
pub fn room_of(a: &Agent) -> Option<Room> {
    if matches!(a.prob, Prob::Crashed(_)) {
        return None;
    }
    Some(match a.doing {
        Doing::Wait(_) => Room::Porch,
        Doing::Work(Activity::Web) => Room::Scope,
        Doing::Work(Activity::Reading) => Room::Study,
        Doing::Work(Activity::Writing) => Room::Press,
        Doing::Work(Activity::Running) => Room::Engine,
        Doing::Work(Activity::Delegating) => Room::Hive,
        Doing::Work(_) => Room::Shop,
        Doing::Idle => Room::Spring,
        Doing::Nap => Room::Dorm,
    })
}

fn figure_of(a: &Agent) -> (Figure, u8) {
    match a.doing {
        Doing::Wait(_) => (Figure::Ask, 0),
        Doing::Work(_) if matches!(a.prob, Prob::Stalled(_)) => (Figure::Work, 2),
        Doing::Work(_) => (Figure::Work, 1),
        Doing::Idle => (Figure::Idle, 2),
        Doing::Nap => (Figure::Nap, 3),
    }
}

/// Desaturation by step: waiting none, working some, resting more, napping most.
const DESAT: [f32; 4] = [0.0, 0.45, 0.6, 0.75];

/// One room, in scene std px (the scene's top-left is 0,0).
#[derive(Clone, Debug)]
pub struct Rm {
    pub room: Room,
    pub x0: i32,
    pub x1: i32,
    pub ceil: i32,
    /// the floor's top
    pub fy: i32,
    /// the seats' x
    pub seats: Vec<i32>,
}

/// The cutaway, in scene std px.
#[derive(Clone, Debug)]
pub struct Lay {
    pub rooms: Vec<Rm>,
}

const TIERS: [[(Room, f32); 3]; 3] = [
    [(Room::Porch, 0.30), (Room::Scope, 0.22), (Room::Study, 0.48)],
    [(Room::Press, 0.30), (Room::Shop, 0.40), (Room::Hive, 0.30)],
    [(Room::Engine, 0.32), (Room::Spring, 0.36), (Room::Dorm, 0.32)],
];
/// a seat's width (std px)
const SEAT: i32 = 17;
/// the posts between rooms (std px)
const POST: i32 = 4;
/// the ladder shafts at both ends of every tier (std px wide); the left one goes on up through
/// the hatch to the garden
const SHAFT: i32 = 10;
/// walking and climbing speeds (std px a second), and the longest a move may take (seconds)
const WALK: f32 = 40.0;
const CLIMB: f32 = 28.0;
pub const MOVE_MAX: f32 = 5.0;
/// where a figure starts and ends above the hatch (std px, above the picture)
const SKY: f32 = -16.0;
/// the lamps' crossfade (seconds)
const LIGHT_S: f64 = 0.6;
/// the most bees in the hive
const BEES: usize = 12;

/// The ladder shafts' centres (std px) in a scene `w` std px wide: left (under the hatch), right.
pub fn shafts(w: i32) -> [i32; 2] {
    [POST + SHAFT / 2, w - POST - SHAFT / 2]
}

/// The cutaway for a scene of `w` × `h` std px.
/// the soil over the top tier (std px)
const CRUST: i32 = 12;

pub fn lay(w: i32, h: i32) -> Lay {
    let crust = CRUST;
    let th = ((h - crust - 2) / 3).max(20);
    let mut rooms = vec![];
    for (ti, tier) in TIERS.iter().enumerate() {
        let ceil = crust + ti as i32 * th + 2;
        let fy = crust + (ti as i32 + 1) * th - 3;
        let inner = w - POST * 4;
        let mut x = POST;
        for (j, &(room, f)) in tier.iter().enumerate() {
            let rw = if j == 2 { w - POST - x } else { (inner as f32 * f).round() as i32 };
            let (x0, x1) = (x, x + rw);
            // the porch packs its waiters closer (they queue)
            let seat = if room == Room::Porch { SEAT - 3 } else { SEAT };
            // the end rooms leave their outer edge to the ladder
            let (sx0, sx1) = (x0 + if j == 0 { SHAFT } else { 0 }, x1 - if j == 2 { SHAFT } else { 0 });
            let n = ((sx1 - sx0 - 6) / seat).clamp(1, 8);
            let sp = (sx1 - sx0) as f32 / n as f32;
            let seats = (0..n).map(|s| sx0 + (sp * (s as f32 + 0.5)).round() as i32).collect();
            rooms.push(Rm { room, x0, x1, ceil, fy, seats });
            x = x1 + POST;
        }
    }
    Lay { rooms }
}

/// A parked agent this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Parked {
    pub agent: usize,
    pub room: usize,
    pub seat: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    room: Room,
    seat: usize,
    since: f64,
}

/// A cached figure: (species, figure, density, desaturation step).
type FigKey = (Kind, Figure, i32, u8);
/// The sprite, the top of its head and its right hand.
type Fig = (Spr, i32, (i32, i32));

/// A figure on the move (std px, feet): along the floors, up and down the ladders, in and out
/// of the hatch. Where it is comes from the wall clock alone.
#[derive(Clone, Debug)]
pub struct Walk {
    kind: Kind,
    desat: u8,
    pts: Vec<(f32, f32)>,
    /// seconds from `t0` at each point
    ts: Vec<f32>,
    t0: f64,
    /// leaving through the hatch: gone when it gets there
    leaving: bool,
}

impl Walk {
    fn new(kind: Kind, desat: u8, pts: Vec<(f32, f32)>, t0: f64, leaving: bool) -> Walk {
        let mut ts = vec![0.0];
        for w in pts.windows(2) {
            let (dx, dy) = ((w[1].0 - w[0].0).abs(), (w[1].1 - w[0].1).abs());
            ts.push(ts.last().unwrap() + dx / WALK + dy / CLIMB);
        }
        let end = *ts.last().unwrap();
        if end > MOVE_MAX {
            ts.iter_mut().for_each(|t| *t *= MOVE_MAX / end);
        }
        Walk { kind, desat, pts, ts, t0, leaving }
    }
    pub fn end(&self) -> f64 {
        self.t0 + *self.ts.last().unwrap() as f64
    }
    /// Where it is at `t`, and how it moves there: (x, y), climbing, heading left.
    pub fn at(&self, t: f64) -> ((f32, f32), bool, bool) {
        let u = (t - self.t0).max(0.0) as f32;
        for (i, w) in self.pts.windows(2).enumerate() {
            let (ta, tb) = (self.ts[i], self.ts[i + 1]);
            if u < tb || i + 2 == self.pts.len() {
                let f = if tb > ta { ((u - ta) / (tb - ta)).clamp(0.0, 1.0) } else { 1.0 };
                let p = (w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f);
                return (p, w[0].0 == w[1].0 && w[0].1 != w[1].1, w[1].0 < w[0].0);
            }
        }
        (self.pts[0], false, false)
    }
}

/// A place a walk starts or ends: a point, and the floor under it (none: on a ladder or above
/// the hatch).
#[derive(Clone, Copy, Debug)]
struct End {
    x: f32,
    y: f32,
    floor: Option<f32>,
}

/// The way from `a` to `b`: off the stool, along the floor, up or down a ladder, along the
/// other floor, onto the stool. On a ladder (or at the hatch) it keeps to that shaft.
fn route(w: i32, a: End, b: End) -> Vec<(f32, f32)> {
    let [sl, sr] = shafts(w).map(|x| x as f32);
    let mut v = vec![(a.x, a.y)];
    let push = |v: &mut Vec<(f32, f32)>, p: (f32, f32)| {
        if v.last() != Some(&p) {
            v.push(p);
        }
    };
    if let Some(fa) = a.floor {
        push(&mut v, (a.x, fa));
    }
    // on another floor (or the ladder, or the hatch): by a shaft
    if a.floor.is_none() || a.floor != b.floor {
        // the shaft: the one it is on, the hatch's, or the shorter way round
        let s = match (a.floor, b.floor) {
            (None, _) => a.x,
            (_, None) => sl,
            _ if (a.x - sl).abs() + (b.x - sl).abs() <= (a.x - sr).abs() + (b.x - sr).abs() => sl,
            _ => sr,
        };
        if let Some(fa) = a.floor {
            push(&mut v, (s, fa));
        }
        push(&mut v, (s, b.floor.unwrap_or(b.y)));
    }
    if let Some(fb) = b.floor {
        push(&mut v, (b.x, fb));
    }
    push(&mut v, (b.x, b.y));
    v
}

/// What the rooms keep between frames.
#[derive(Default)]
pub struct Rooms {
    key: (i32, i32, i32),
    lay: Option<Lay>,
    base: Vec<Rgb>,
    lit: Vec<Rgb>,
    lit_sig: u64,
    spots: HashMap<String, Spot>,
    walks: HashMap<String, Walk>,
    /// the lit layer before the last change (it fades into the new one)
    lit_prev: Vec<Rgb>,
    lit_t0: f64,
    /// the hatch's opening 0..1, and the bees' presence (eased), at `last_t`
    hatch: f32,
    bees: [f32; BEES],
    last_t: f64,
    figs: HashMap<FigKey, Fig>,
    /// something moves or fades (the view needs frames)
    pub fading: bool,
    /// lit-layer rebuilds so far (tests)
    pub rebuilds: u32,
}

impl std::fmt::Debug for Rooms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Rooms {{ spots: {} }}", self.spots.len())
    }
}

/// Seat everyone: keep a seat while its agent stays in the room; waiters take the porch in
/// ticket order. Returns the parked and each room's overflow.
pub fn park(b: &Board, ly: &Lay, spots: &mut HashMap<String, Spot>, t: f64) -> (Vec<Parked>, Vec<usize>) {
    let ri = |r: Room| ly.rooms.iter().position(|q| q.room == r);
    let mut taken: Vec<Vec<bool>> = ly.rooms.iter().map(|q| vec![false; q.seats.len()]).collect();
    let mut over = vec![0usize; ly.rooms.len()];
    let mut out = vec![];
    let mut want: Vec<(usize, usize)> = vec![]; // (agent, room index) still to seat
    // the porch: in ticket order
    if let Some(p) = ri(Room::Porch) {
        for (j, &i) in b.tickets.iter().enumerate() {
            if room_of(&b.agents[i]) != Some(Room::Porch) {
                continue;
            }
            if j < taken[p].len() {
                taken[p][j] = true;
                out.push(Parked { agent: i, room: p, seat: j });
            } else {
                over[p] += 1;
            }
        }
    }
    // the rest: keep the seat they had
    for (i, a) in b.agents.iter().enumerate() {
        let Some(r) = room_of(a).filter(|r| *r != Room::Porch) else { continue };
        let Some(q) = ri(r) else { continue };
        match spots.get(&a.id) {
            Some(s) if s.room == r && s.seat < taken[q].len() && !taken[q][s.seat] => {
                taken[q][s.seat] = true;
                out.push(Parked { agent: i, room: q, seat: s.seat });
            }
            _ => want.push((i, q)),
        }
    }
    for (i, q) in want {
        match taken[q].iter().position(|x| !x) {
            Some(s) => {
                taken[q][s] = true;
                out.push(Parked { agent: i, room: q, seat: s });
            }
            None => over[q] += 1,
        }
    }
    // remember (a new seat starts its fade now)
    let first = spots.is_empty();
    let mut next = HashMap::new();
    for p in &out {
        let a = &b.agents[p.agent];
        let room = ly.rooms[p.room].room;
        let since = match spots.get(&a.id) {
            Some(s) if s.room == room && s.seat == p.seat => s.since,
            _ if first => t - FADE_S,
            _ => t,
        };
        next.insert(a.id.clone(), Spot { room, seat: p.seat, since });
    }
    *spots = next;
    (out, over)
}

// ---------------------------------------------------------------- painting

fn n2(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xffff) as f32 / 65535.0
}

const SOIL: Rgb = hx(0x2b1d13);
const SOIL_D: Rgb = hx(0x20160e);
const SOIL_L: Rgb = hx(0x3a281b);
const EARTH: Rgb = hx(0x56412f);
const BARK: Rgb = hx(0x5b4434);
const BARK_D: Rgb = hx(0x3c2c20);
const BARK_L: Rgb = hx(0x7a604a);
const FLOOR: Rgb = hx(0x4a3828);
const FLOOR_L: Rgb = hx(0x6c5640);
const ROOTLET: Rgb = hx(0x6a5444);
const TURF: Rgb = hx(0x3a5230);
const STEEL: Rgb = hx(0x56606c);
const STEEL_D: Rgb = hx(0x343a42);
const WOOD: Rgb = hx(0x5e4632);
const WOOD_L: Rgb = hx(0x7e644a);

/// A painter over a device-px buffer, in std px (`k` device px each).
struct Pt<'a> {
    px: &'a mut [Rgb],
    w: i32,
    h: i32,
    k: i32,
}

impl Pt<'_> {
    fn d(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }
    fn r(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb) {
        let k = self.k;
        for y in (y0 * k).max(0)..(y1 * k).min(self.h) {
            for x in (x0 * k).max(0)..(x1 * k).min(self.w) {
                self.px[(y * self.w + x) as usize] = c;
            }
        }
    }
    /// one std px
    fn s(&mut self, x: i32, y: i32, c: Rgb) {
        self.r(x, y, x + 1, y + 1, c);
    }
}

fn paint_base(px: &mut [Rgb], w: i32, h: i32, k: i32, ly: &Lay) {
    let mut p = Pt { px, w, h, k };
    // the soil: speckled, a turf line on top
    for y in 0..h / k {
        for x in 0..w / k {
            let n = n2(x, y, 1);
            p.s(
                x,
                y,
                if n < 0.08 {
                    SOIL_D
                } else if n > 0.93 {
                    SOIL_L
                } else {
                    SOIL
                },
            );
        }
    }
    p.r(0, 0, w / k, 2, TURF);
    for x in 0..w / k {
        if n2(x, 0, 2) < 0.4 {
            p.s(x, 2, mix(TURF, SOIL, 0.5));
        }
    }
    for q in &ly.rooms {
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy);
        let wall = mix(EARTH, q.room.tint(), 0.22);
        // packed earth: darker toward the ceiling, faint strata, speckles
        for y in c..f {
            let u = (y - c) as f32 / (f - c).max(1) as f32;
            let row = mix(mix(wall, SOIL, 0.35), wall, u.powf(0.6));
            let strata = (y - c) % 7 == 3;
            for x in x0..x1 {
                let n = n2(x, y, 3);
                let cc = if strata && n < 0.7 {
                    mix(row, SOIL, 0.18)
                } else if n < 0.05 {
                    mix(row, SOIL, 0.3)
                } else if n > 0.96 {
                    mix(row, hx(0x9a8670), 0.18)
                } else {
                    row
                };
                p.s(x, y, cc);
            }
        }
        // rounded corners of the soil lip
        for (cx, dx) in [(x0, 1), (x1 - 1, -1)] {
            p.s(cx, c, SOIL);
            p.s(cx + dx, c, SOIL);
            p.s(cx, c + 1, SOIL);
        }
        // rootlets from the ceiling
        let mut x = x0 + 3;
        while x < x1 - 3 {
            let n = n2(x, c, 4);
            if n < 0.55 {
                let len = 2 + (n2(x, c, 5) * 5.0) as i32;
                for dy in 0..len * k {
                    let a = 1.0 - dy as f32 / (len * k) as f32;
                    let dxp = ((dy as f32 * 0.25).sin() * 0.6) as i32;
                    p.d(x * k + dxp, c * k + dy, mix(wall, ROOTLET, 0.4 + 0.6 * a));
                }
            }
            x += 2 + (n2(x, c, 6) * 4.0) as i32;
        }
        // the floor: packed, a lighter top edge
        p.r(x0, f, x1, f + 3, FLOOR);
        p.r(x0, f, x1, f + 1, FLOOR_L);
        props(&mut p, q);
        // lamps over the seats: a cord and a shade (the bulb is lit later)
        for &sx in &q.seats {
            let cord = (q.fy - q.ceil) / 4;
            for dy in 0..cord * k {
                p.d(sx * k, c * k + dy, STEEL_D);
            }
            p.r(sx - 1, c + cord, sx + 2, c + cord + 1, STEEL);
            if q.room.stools() {
                // a stool: seat 2 px, legs to the floor
                p.r(sx - 3, f - 5, sx + 4, f - 4, WOOD_L);
                p.r(sx - 3, f - 4, sx - 2, f, WOOD);
                p.r(sx + 3, f - 4, sx + 4, f, WOOD);
            }
        }
    }
    // root posts between and around the rooms
    let mut posts: Vec<(i32, i32, i32)> = vec![];
    for q in &ly.rooms {
        posts.push((q.x0 - POST, q.ceil - 2, q.fy + 3));
        posts.push((q.x1, q.ceil - 2, q.fy + 3));
    }
    for (x, y0, y1) in posts {
        for y in y0..y1 {
            let wob = ((y as f32 * 0.31 + x as f32).sin() * 0.6) as i32;
            for dx in 0..POST {
                let c = if dx == 0 {
                    BARK_D
                } else if dx == POST - 1 {
                    BARK_L
                } else {
                    BARK
                };
                let n = n2(x + dx, y, 7);
                p.s(x + dx + wob.min(0), y, if n < 0.12 { mix(c, BARK_D, 0.5) } else { c });
            }
        }
    }
    shafts_paint(&mut p, ly);
}

/// The ladder shafts: both ends of every tier, through the floors between; the left one up
/// through the crust to the hatch.
fn shafts_paint(p: &mut Pt, ly: &Lay) {
    let w = p.w / p.k;
    let tiers: Vec<&Rm> = ly.rooms.iter().step_by(3).collect();
    let (top, bottom) = (tiers[0].ceil, tiers[tiers.len() - 1].fy);
    for (si, x) in shafts(w).into_iter().enumerate() {
        let y0 = if si == 0 { 0 } else { top };
        // the holes through the floors and the crust: dark earth
        for (ti, q) in tiers.iter().enumerate() {
            if ti + 1 < tiers.len() {
                p.r(x - 4, q.fy, x + 5, tiers[ti + 1].ceil, SOIL_D);
            }
        }
        if si == 0 {
            p.r(x - 4, 0, x + 5, top, SOIL_D);
        }
        // the ladder: two rails, a rung every 4 px
        p.r(x - 3, y0, x - 2, bottom, WOOD);
        p.r(x + 3, y0, x + 4, bottom, WOOD);
        for y in (y0 + 2..bottom).step_by(4) {
            p.r(x - 2, y, x + 3, y + 1, WOOD_L);
        }
    }
}

/// Each room's furniture, kept low-key: the light does the talking.
fn props(p: &mut Pt, q: &Rm) {
    let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy);
    let mid = (c + f) / 2;
    match q.room {
        Room::Porch => {
            // the bell, by the right post
            let bx = x1 - 5;
            p.r(bx, c, bx + 1, c + 5, STEEL_D);
            p.r(bx - 2, c + 5, bx + 3, c + 8, hx(0x8a7a50));
            p.r(bx - 3, c + 8, bx + 4, c + 9, hx(0x6a5e40));
        }
        Room::Scope => {
            // the periscope's tube, up through the ceiling
            let tx = (x0 + x1) / 2;
            p.r(tx - 1, 0, tx + 2, mid, STEEL);
            p.r(tx - 1, 0, tx, mid, STEEL_D);
            p.r(tx - 3, mid, tx + 4, mid + 3, STEEL);
        }
        Room::Study => {
            // a bookshelf panel
            let (sx0, sx1) = (x0 + 6, (x0 + 6 + (x1 - x0) / 2).min(x1 - 6));
            for row in 0..3 {
                let y = c + 6 + row * 7;
                if y + 6 > f - 8 {
                    break;
                }
                p.r(sx0, y + 6, sx1, y + 7, WOOD);
                let mut x = sx0;
                while x < sx1 - 1 {
                    let n = n2(x, y, 9);
                    let col = [hx(0x5a4a6a), hx(0x4a5a5a), hx(0x6a5a44), hx(0x4a4a5a)][(n * 4.0) as usize % 4];
                    let ht = 4 + (n * 2.0) as i32;
                    p.r(x, y + 6 - ht, x + 1, y + 6, col);
                    x += 1 + (n2(x, y, 10) * 1.5) as i32;
                }
            }
        }
        Room::Press => {
            // a press block and its wheel
            let px0 = x0 + 6;
            p.r(px0, c + 6, px0 + 14, c + 9, STEEL);
            p.r(px0 + 6, c + 9, px0 + 8, f - 10, STEEL_D);
            let (wx, wy, r) = (x1 - 10, c + 10, 4);
            for a in 0..24 {
                let ang = a as f32 / 24.0 * std::f32::consts::TAU;
                p.s(wx + (ang.cos() * r as f32).round() as i32, wy + (ang.sin() * r as f32).round() as i32, hx(0x6a5a50));
            }
            p.s(wx, wy, STEEL);
        }
        Room::Shop => {
            // a pegboard panel with a few tools
            let (bx0, bx1, by0, by1) = (x0 + 6, x1 - 6, c + 5, (c + 5 + (f - c) / 3).min(f - 12));
            p.r(bx0, by0, bx1, by1, hx(0x5a4e3c));
            for y in (by0 + 1..by1).step_by(2) {
                for x in (bx0 + 1..bx1).step_by(2) {
                    p.s(x, y, hx(0x3e3428));
                }
            }
            for (j, x) in (bx0 + 4..bx1 - 2).step_by(9).enumerate() {
                p.r(x, by0 + 1, x + 1, by0 + 4 + (j as i32 % 3), STEEL);
            }
        }
        Room::Hive => {
            // a comb panel (muted: the hive's gold stays dim)
            let (bx0, bx1, by0, by1) = (x0 + 8, x1 - 8, c + 5, (c + 5 + (f - c) / 3).min(f - 12));
            for y in by0..by1 {
                for x in bx0..bx1 {
                    let o = if ((y - by0) / 2) % 2 == 0 { 0 } else { 1 };
                    let cell = (x + o) % 3 == 0 || (y - by0) % 2 == 0;
                    p.s(x, y, if cell { hx(0x5a5034) } else { hx(0x6e6240) });
                }
            }
        }
        Room::Engine => {
            // a fieldstone wall and a boiler
            let mut y = c + 3;
            while y < f - 2 {
                let mut x = x0 + 1 + ((y / 4) % 2) * 3;
                while x < x1 - 2 {
                    let wv = 4 + (n2(x, y, 11) * 3.0) as i32;
                    let col = mix(hx(0x5a5048), hx(0x6e6458), n2(x, y, 12));
                    p.r(x + 1, y + 1, (x + wv).min(x1 - 1), y + 3, col);
                    x += wv + 1;
                }
                y += 4;
            }
            // the boiler: a riveted iron drum on its feet, a pipe up into the soil
            let (bx, top) = (x0 + (x1 - x0) / 3, mid - 2);
            let (iron, band, rivet) = (hx(0x34302c), hx(0x4e4842), hx(0x6a625a));
            p.r(bx + 2, top, bx + 14, f - 2, iron);
            p.r(bx + 1, top + 2, bx + 15, f - 4, iron);
            p.r(bx + 3, top - 1, bx + 13, top, iron);
            for y in [top + 3, (top + f) / 2, f - 6] {
                p.r(bx + 1, y, bx + 15, y + 1, band);
                for x in (bx + 2..bx + 15).step_by(3) {
                    p.s(x, y, rivet);
                }
            }
            p.r(bx + 3, f - 2, bx + 5, f, band);
            p.r(bx + 11, f - 2, bx + 13, f, band);
            p.r(bx + 7, c, bx + 9, top - 1, STEEL_D);
        }
        Room::Spring => {
            // a rock pool
            let (wx0, wx1) = (x0 + 4, x1 - 4);
            p.r(wx0, f - 4, wx1, f, hx(0x2a4a52));
            p.r(wx0, f - 4, wx1, f - 3, hx(0x3e6a72));
            for x in (wx0..wx1).step_by(5) {
                p.r(x, f - 5, x + 3, f - 3, hx(0x4e4a46));
            }
        }
        Room::Dorm => {
            // glow-worm threads (the worms are lit later)
            let mut x = x0 + 5;
            while x < x1 - 4 {
                let len = 4 + (n2(x, c, 13) * 10.0) as i32;
                for y in c + 1..c + len {
                    p.d(x * p.k, y * p.k, hx(0x4a4a50));
                }
                x += 4 + (n2(x, c, 14) * 5.0) as i32;
            }
        }
    }
}

/// The lit layer: the base under a cool ambient, a pool under every taken seat's lamp, the porch
/// amber while anyone waits; then what glows on its own (bulbs, glow-worms, the pool's sheen).
#[allow(clippy::too_many_arguments)]
fn light(base: &[Rgb], lit: &mut Vec<Rgb>, w: i32, h: i32, k: i32, ly: &Lay, taken: &[Vec<bool>], waiting: bool) {
    let mut l: Vec<[f32; 3]> = vec![[0.42, 0.44, 0.54]; (w * h) as usize];
    let kf = k as f32;
    for (qi, q) in ly.rooms.iter().enumerate() {
        let any = taken[qi].iter().any(|x| *x);
        let amb = if any { [0.52, 0.54, 0.64] } else { [0.36, 0.38, 0.48] };
        for y in (q.ceil * k).max(0)..((q.fy + 3) * k).min(h) {
            for x in (q.x0 * k).max(0)..(q.x1 * k).min(w) {
                l[(y * w + x) as usize] = amb;
            }
        }
        for (s, &sx) in q.seats.iter().enumerate() {
            if !taken[qi][s] {
                continue;
            }
            let (cx, cy) = (sx as f32 * kf, (q.ceil + (q.fy - q.ceil) / 4 + 2) as f32 * kf);
            let r = (q.fy - q.ceil) as f32 * 0.85 * kf;
            add_pool(&mut l, w, h, (cx, cy + r * 0.35), r, [0.62, 0.55, 0.42], (q.x0 * k, q.x1 * k));
        }
        if q.room == Room::Porch && waiting {
            let (cx, cy) = ((q.x1 - 5) as f32 * kf, (q.ceil + 8) as f32 * kf);
            let r = (q.x1 - q.x0) as f32 * 0.9 * kf;
            add_pool(&mut l, w, h, (cx, cy), r, [0.75, 0.42, 0.12], (q.x0 * k, q.x1 * k));
        }
    }
    lit.clear();
    lit.extend(base.iter().zip(&l).map(|(c, m)| [(c[0] * m[0] * 1.25).min(255.0), (c[1] * m[1] * 1.25).min(255.0), (c[2] * m[2] * 1.25).min(255.0)]));
    // the warm budget belongs to waiting: lamplight never makes a saturated warm
    let porch = ly.rooms.iter().find(|q| q.room == Room::Porch).map(|q| (q.x0 * k, q.x1 * k, q.ceil * k, (q.fy + 3) * k));
    for (i, c) in lit.iter_mut().enumerate() {
        let (x, y) = (i as i32 % w, i as i32 / w);
        if waiting && porch.is_some_and(|(a, b, t, bt)| x >= a && x < b && y >= t && y < bt) {
            continue;
        }
        *c = tame(*c);
    }
    // what glows on its own
    let mut p = Pt { px: lit, w, h, k };
    for (qi, q) in ly.rooms.iter().enumerate() {
        for (s, &sx) in q.seats.iter().enumerate() {
            let by = q.ceil + (q.fy - q.ceil) / 4 + 1;
            p.r(sx - 1, by, sx + 2, by + 1, if taken[qi][s] { hx(0xf4ead8) } else { hx(0x4a4844) });
        }
        if q.room == Room::Dorm {
            let mut x = q.x0 + 5;
            while x < q.x1 - 4 {
                let len = 4 + (n2(x, q.ceil, 13) * 10.0) as i32;
                p.s(x, q.ceil + len, hx(0x8ae0b0));
                x += 4 + (n2(x, q.ceil, 14) * 5.0) as i32;
            }
        }
        if q.room == Room::Spring {
            for x in (q.x0 + 6..q.x1 - 6).step_by(7) {
                p.s(x, q.fy - 4, hx(0x7ab8c0));
            }
        }
    }
}

/// Saturated warm (amber, orange, red) is kept for waiting: pull it toward grey.
pub fn tame(c: Rgb) -> Rgb {
    let (r, g, b) = (c[0], c[1], c[2]);
    let mx = r.max(g).max(b);
    if r < mx || mx <= 130.0 || g >= r * 0.8 {
        return c;
    }
    let sat = (mx - r.min(g).min(b)) / mx;
    if sat <= 0.5 {
        return c;
    }
    // the mix toward grey that leaves exactly half saturation
    let (mn, grey) = (r.min(g).min(b), 0.3 * r + 0.59 * g + 0.11 * b);
    let u = (0.5 * mx - mn) / ((mx - mn) + 0.5 * (grey - mx));
    mix(c, [grey, grey, grey], u.clamp(0.0, 1.0) + 0.002)
}

fn add_pool(l: &mut [[f32; 3]], w: i32, h: i32, (cx, cy): (f32, f32), r: f32, c: [f32; 3], (xa, xb): (i32, i32)) {
    for y in ((cy - r).floor() as i32).max(0)..((cy + r).ceil() as i32).min(h) {
        for x in ((cx - r).floor() as i32).max(xa)..((cx + r).ceil() as i32).min(xb).min(w) {
            let d = ((x as f32 - cx).powi(2) + ((y as f32 - cy) * 1.4).powi(2)).sqrt() / r;
            if d < 1.0 {
                let f = (1.0 - d) * (1.0 - d);
                let m = &mut l[(y * w + x) as usize];
                for j in 0..3 {
                    m[j] += c[j] * f;
                }
            }
        }
    }
}

fn desat(mut s: Spr, a: f32) -> Spr {
    if a <= 0.0 {
        return s;
    }
    let f = |c: &mut Rgb| {
        let g = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        *c = mix(*c, [g, g, g], a);
    };
    s.px.values_mut().for_each(f);
    s.top.values_mut().for_each(f);
    s
}

/// What a frame of the rooms needs.
pub struct Scene<'a> {
    pub b: &'a Board,
    /// the scene's size in cells (it starts at the view's row 1)
    pub cols: u16,
    pub rows: u16,
    /// the view row the picture (`cv`) starts at: its words go there and below
    pub row0: u16,
    pub k: i32,
    pub t: f64,
    pub now: f64,
    pub calm: bool,
}

/// Draws the rooms into the top of `cv` (the view's picture), and their words into `p`.
pub fn draw(p: &mut Pen, cv: &mut Canvas, s: &Scene, r: &mut Rooms) {
    let k = s.k;
    let (w, h) = (s.cols as i32 * 2 * k, s.rows as i32 * 4 * k);
    let y0 = 0; // the picture's top
    if r.key != (w, h, k) || r.lay.is_none() {
        let ly = lay(w / k, h / k);
        r.base = vec![[0.0; 3]; (w * h) as usize];
        paint_base(&mut r.base, w, h, k, &ly);
        r.lay = Some(ly);
        r.key = (w, h, k);
        r.lit_sig = 0;
        r.figs.clear();
    }
    let ly = r.lay.take().unwrap();
    // who sits where (someone who changes seat walks there; someone new comes down through
    // the hatch; someone gone climbs out)
    let before = r.spots.clone();
    let (parked, over) = park(s.b, &ly, &mut r.spots, s.t);
    let seat_end = |q: &Rm, seat: usize, fig: Figure| {
        let x = q.seats[seat] as f32;
        let up = matches!(fig, Figure::Work | Figure::Ask) && q.room.stools();
        End { x, y: if up { (q.fy - 5) as f32 } else { q.fy as f32 }, floor: Some(q.fy as f32) }
    };
    let seat_xy = |q: &Rm, seat: usize, fig: Figure| {
        let e = seat_end(q, seat, fig);
        (e.x as i32 * k, e.y as i32 * k)
    };
    let floors: Vec<f32> = ly.rooms.iter().map(|q| q.fy as f32).collect();
    // where someone is now: on the move, or in the seat they had
    let now_at = |walks: &HashMap<String, Walk>, id: &str, old: Option<End>| -> Option<End> {
        match walks.get(id) {
            Some(wk) if s.t < wk.end() => {
                let ((x, y), _, _) = wk.at(s.t);
                let on = floors.iter().copied().find(|f| (y - f).abs() < 0.01);
                Some(End { x, y, floor: on })
            }
            _ => old,
        }
    };
    let sw = w / k;
    let hatch = End { x: shafts(sw)[0] as f32, y: SKY, floor: None };
    let fig_of_room = |room: Room| match room {
        Room::Porch => (Figure::Ask, 0),
        Room::Spring => (Figure::Idle, 2),
        Room::Dorm => (Figure::Nap, 3),
        _ => (Figure::Work, 1),
    };
    if s.calm {
        r.walks.clear();
    } else if !before.is_empty() {
        let end_of = |sp: &Spot| {
            let q = ly.rooms.iter().find(|q| q.room == sp.room)?;
            (sp.seat < q.seats.len()).then(|| seat_end(q, sp.seat, fig_of_room(sp.room).0))
        };
        for pk in &parked {
            let a = &s.b.agents[pk.agent];
            let q = &ly.rooms[pk.room];
            let old = before.get(&a.id);
            if old.is_some_and(|o| o.room == q.room && o.seat == pk.seat) {
                continue;
            }
            let from = match old {
                Some(o) => now_at(&r.walks, &a.id, end_of(o)),
                None => Some(hatch),
            };
            let Some(from) = from else { continue };
            let (fg, ds) = figure_of(a);
            let to = seat_end(q, pk.seat, fg);
            let wk = Walk::new(lab::kind_of(&a.provider), ds, route(sw, from, to), s.t, false);
            r.walks.insert(a.id.clone(), wk);
            // it arrives on foot, not by fading in
            if let Some(sp) = r.spots.get_mut(&a.id) {
                sp.since = s.t - FADE_S;
            }
        }
        for (id, o) in &before {
            if r.spots.contains_key(id) || r.walks.get(id).is_some_and(|w| w.leaving) {
                continue;
            }
            let Some(from) = now_at(&r.walks, id, end_of(o)) else { continue };
            let kind = s.b.find(id).map_or(Kind::Marigold, |i| lab::kind_of(&s.b.agents[i].provider));
            let wk = Walk::new(kind, fig_of_room(o.room).1.max(1), route(sw, from, hatch), s.t, true);
            r.walks.insert(id.clone(), wk);
        }
    }
    // someone who sits again, or left, is done walking (a leaver stays while it climbs)
    r.walks.retain(|id, wk| s.t < wk.end() && (wk.leaving || r.spots.contains_key(id)));
    let dt = if r.last_t > 0.0 { (s.t - r.last_t).clamp(0.0, 0.5) as f32 } else { 1.0 };
    r.last_t = s.t;
    // the light: rebuilt only when the seats taken (or the porch's waiting) change
    let mut taken: Vec<Vec<bool>> = ly.rooms.iter().map(|q| vec![false; q.seats.len()]).collect();
    for pk in &parked {
        taken[pk.room][pk.seat] = true;
    }
    let waiting = !s.b.tickets.is_empty();
    let mut sig: u64 = 0xcbf2_9ce4_8422_2325 ^ waiting as u64;
    for row in &taken {
        for &x in row {
            sig = (sig ^ x as u64).wrapping_mul(0x100_0000_01b3);
        }
        sig = sig.wrapping_mul(0x100_0000_01b3) ^ 0x55;
    }
    let lit_u = ((s.t - r.lit_t0) / LIGHT_S).clamp(0.0, 1.0) as f32;
    if sig != r.lit_sig {
        // the lamps fade between the two lights (from what is on screen now)
        if r.lit_sig != 0 && !s.calm && r.lit.len() == (w * h) as usize {
            if lit_u >= 1.0 || r.lit_prev.len() != r.lit.len() {
                std::mem::swap(&mut r.lit_prev, &mut r.lit);
            } else {
                for (p, l) in r.lit_prev.iter_mut().zip(&r.lit) {
                    *p = mix(*p, *l, lit_u);
                }
            }
            r.lit_t0 = s.t;
        } else {
            r.lit_t0 = s.t - LIGHT_S;
        }
        light(&r.base, &mut r.lit, w, h, k, &ly, &taken, waiting);
        r.lit_sig = sig;
        r.rebuilds += 1;
    }
    let lit_u = ((s.t - r.lit_t0) / LIGHT_S).clamp(0.0, 1.0) as f32;
    // copy the lit layer in (mid-fade: a mix of the two)
    for y in 0..h.min(cv.h - y0) {
        let dst = ((y + y0) * cv.w) as usize;
        let src = (y * w) as usize;
        let n = w.min(cv.w) as usize;
        if lit_u < 1.0 {
            for i in 0..n {
                cv.px[dst + i] = mix(r.lit_prev[src + i], r.lit[src + i], lit_u);
            }
        } else {
            cv.px[dst..dst + n].copy_from_slice(&r.lit[src..src + n]);
        }
    }
    // the hatch: open while someone is in the shaft over the top floor
    let ceil0 = ly.rooms[0].ceil as f32;
    let want = r.walks.values().any(|wk| {
        let ((x, y), _, _) = wk.at(s.t + 0.3);
        let ((x0, y0p), _, _) = wk.at(s.t - 0.3);
        (x == hatch.x && y < ceil0) || (x0 == hatch.x && y0p < ceil0)
    });
    r.hatch = if s.calm { 0.0 } else { r.hatch + ((want as u8 as f32) - r.hatch) * (dt * 5.0).min(1.0) };
    hatch_lid(cv, k, shafts(sw)[0], r.hatch);
    // the bees: out of the comb while anyone works with helpers, back in after
    if let Some(q) = ly.rooms.iter().find(|q| q.room == Room::Hive) {
        let n = parked.iter().filter(|pk| ly.rooms[pk.room].room == Room::Hive).count();
        let out = (n * 4).min(BEES);
        for (i, b) in r.bees.iter_mut().enumerate() {
            let want = (i < out) as u8 as f32;
            *b = if s.calm { want } else { *b + (want - *b) * (dt * 1.5).min(1.0) };
            if *b > 0.01 {
                bee(cv, k, q, i, *b, if s.calm { 0.0 } else { s.t });
            }
        }
    }
    // the walkers (standing, carrying their work), then the seated
    for wk in r.walks.values() {
        let ((x, y), climbing, left) = wk.at(s.t);
        let f = fig(&mut r.figs, wk.kind, Figure::Idle, k, wk.desat);
        // a step every quarter second: a bob on the floor, a sway on the ladder
        let step = crate::ui::hd::px::flip(s.t, 0.25);
        let (bx, by) = if climbing { (if step { k / 2 } else { -(k / 2) }, 0) } else { (0, if step { -1 } else { 0 }) };
        let (dx, dy) = ((x * k as f32).round() as i32 + bx, (y * k as f32).round() as i32 + by + y0);
        // the top of the picture is the hatch's mouth: nothing shows above it
        if left {
            for (&(px, py), &c) in f.0.px.iter().chain(f.0.top.iter()) {
                if cv_ok(cv, dx - px, dy + py) {
                    cv.px[((dy + py) * cv.w + dx - px) as usize] = c;
                }
            }
        } else {
            f.0.blit_at(cv, dx, dy, None, 1.0);
        }
    }
    let mut fading = !r.walks.is_empty() || lit_u < 1.0 || r.hatch > 0.01 || r.bees.iter().any(|b| *b > 0.01 && *b < 0.99);
    for pk in &parked {
        let a = &s.b.agents[pk.agent];
        if r.walks.contains_key(&a.id) {
            continue;
        }
        let q = &ly.rooms[pk.room];
        let (fg, ds) = figure_of(a);
        let kind = lab::kind_of(&a.provider);
        let (x, y) = seat_xy(q, pk.seat, fg);
        let since = r.spots.get(&a.id).map_or(0.0, |s| s.since);
        // (the first frame seats everyone at once; after that they walk in)
        let alpha = if s.calm { 1.0 } else { ((s.t - since) / FADE_S).clamp(0.0, 1.0) as f32 };
        fading |= alpha < 1.0;
        let f = fig(&mut r.figs, kind, fg, k, ds);
        f.0.blit_at(cv, x, y + y0, None, alpha);
        let (head, hand) = (f.1, f.2);
        // the waiters hold up a card: amber when asking, a pale letter when done
        if let Doing::Wait(wk) = a.doing {
            let (cx, cy) = (x + hand.0, y + y0 + hand.1 - 3 * k);
            let (card, mark) = if wk == Wait::Ask { (AMBER, hx(0x3a2410)) } else { (hx(0xe8e0d0), hx(0x8a8070)) };
            for dy in 0..3 * k {
                for dx in -k..2 * k {
                    if cv_ok(cv, cx + dx, cy + dy) {
                        let i = ((cy + dy) * cv.w + cx + dx) as usize;
                        cv.px[i] = mix(cv.px[i], card, alpha);
                    }
                }
            }
            if cv_ok(cv, cx, cy + k) {
                let i = ((cy + k) * cv.w + cx) as usize;
                cv.px[i] = mark;
            }
            // its ticket number and wait over its head
            let n = s.b.tickets.iter().position(|&t| t == pk.agent).map_or(0, |j| j + 1);
            let label = format!("{n} {}", super::board::age(a.wait_age(s.now)));
            let ty = s.row0 + ((y + head) / (4 * k) - 1).max(0) as u16;
            let tx = ((x / (2 * k)) as u16).saturating_sub(label.chars().count() as u16 / 2);
            p.put_bg(tx, ty, &label, age_c(a.wait_age(s.now)), hx(0x1a140e), true);
        }
    }
    // the plaques: the room's name and how many are in it (and how many don't fit)
    for (qi, q) in ly.rooms.iter().enumerate() {
        let n = taken[qi].iter().filter(|x| **x).count() + over[qi];
        let mut label = format!("{} {n}", q.room.name());
        if over[qi] > 0 {
            label.push_str(&format!(" (+{} more)", over[qi]));
        }
        let (tx, ty) = ((q.x0 / 2 + 1) as u16, s.row0 + (q.ceil / 4 + 1) as u16);
        let c = if n > 0 { hx(0xa89c8c) } else { hx(0x6a6258) };
        p.put_bg(tx, ty, &label, c, hx(0x1a140e), false);
    }
    r.fading = fading;
    r.lay = Some(ly);
}

/// The hatch's lid at the top of the left shaft: shut across it, or swung down against its side.
fn hatch_lid(cv: &mut Canvas, k: i32, x: i32, open: f32) {
    let th = open.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    let kf = k as f32;
    let (hx0, hy0) = ((x + SHAFT / 2 - 1) as f32 * kf, kf);
    let len = (SHAFT - 1) as f32 * kf;
    let n = (len * 2.0) as i32;
    for i in 0..=n {
        let u = i as f32 / n as f32 * len;
        for j in 0..2 * k {
            // along the lid, and across its thickness
            let (px, py) = (hx0 - u * th.cos() - j as f32 * th.sin(), hy0 + u * th.sin() - j as f32 * th.cos() + kf);
            if cv_ok(cv, px as i32, py as i32) {
                cv.px[(py as i32 * cv.w + px as i32) as usize] = if j == 0 { WOOD_L } else { WOOD };
            }
        }
    }
}

/// Bee `i` round the hive's comb, `out` of the way from the comb's middle (0 in, 1 out).
fn bee(cv: &mut Canvas, k: i32, q: &Rm, i: usize, out: f32, t: f64) {
    let (c, f) = (q.ceil, q.fy);
    let (cx, cy) = ((q.x0 + q.x1) as f32 * 0.5, (c + 5) as f32 + ((f - c) / 3).min(f - 12 - c - 5) as f32 * 0.5);
    let (ax, ay) = (((q.x1 - q.x0) as f32 * 0.5 - 8.0).max(4.0), ((f - c) as f32 * 0.42).max(3.0));
    let fi = i as f64;
    let x = cx + ax * out * (t * (0.55 + 0.07 * fi) + fi * 2.1).sin() as f32;
    let y = cy + ay * out * (t * (0.9 + 0.05 * fi) + fi * 1.3).sin() as f32 * 0.8 + ay * 0.2 * out;
    let (dx, dy) = ((x * k as f32) as i32, (y * k as f32) as i32);
    let body = [(0, 0, hx(0xd8c060)), (k, 0, hx(0x2a2418))];
    for (ox, oy, col) in body {
        for yy in 0..k {
            for xx in 0..k {
                if cv_ok(cv, dx + ox + xx, dy + oy + yy) {
                    cv.px[((dy + oy + yy) * cv.w + dx + ox + xx) as usize] = col;
                }
            }
        }
    }
    // the wings flicker
    if crate::ui::hd::px::flip(t + fi * 0.03, 0.05) && cv_ok(cv, dx, dy - 1) {
        let i = ((dy - 1) * cv.w + dx) as usize;
        cv.px[i] = mix(cv.px[i], hx(0xdce4ec), 0.7);
    }
}

fn cv_ok(cv: &Canvas, x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < cv.w && y < cv.h
}

fn fig(cache: &mut HashMap<FigKey, Fig>, kind: Kind, f: Figure, k: i32, d: u8) -> &Fig {
    cache.entry((kind, f, k, d)).or_insert_with(|| {
        let (s, head, hand) = lab::figure(kind, f, k);
        (desat(s, DESAT[d as usize % 4]), head, hand)
    })
}

/// `route` for the tests: ((x, y), the floor under it, if any) to the same.
#[cfg(test)]
pub fn route_for_tests(w: i32, a: ((f32, f32), Option<f32>), b: ((f32, f32), Option<f32>)) -> Vec<(f32, f32)> {
    let e = |p: ((f32, f32), Option<f32>)| End { x: p.0.0, y: p.0.1, floor: p.1 };
    route(w, e(a), e(b))
}

#[cfg(test)]
impl Walk {
    pub fn for_tests(pts: Vec<(f32, f32)>, t0: f64) -> Walk {
        Walk::new(Kind::Marigold, 1, pts, t0, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_tile_the_scene_without_overlap() {
        for (w, h) in [(280, 212), (400, 260), (240, 196)] {
            let ly = lay(w, h);
            assert_eq!(ly.rooms.len(), 9);
            for (i, a) in ly.rooms.iter().enumerate() {
                assert!(a.x0 >= 0 && a.x1 <= w && a.ceil >= CRUST && a.fy + 3 <= h, "{a:?} in {w}x{h}");
                assert!(!a.seats.is_empty());
                for s in a.seats.windows(2) {
                    let min = if a.room == Room::Porch { SEAT - 4 } else { SEAT - 1 };
                    assert!(s[1] - s[0] >= min, "seats too close in {:?}", a.room);
                }
                for b in &ly.rooms[i + 1..] {
                    let apart = a.x1 <= b.x0 || b.x1 <= a.x0 || a.fy < b.ceil || b.fy < a.ceil;
                    assert!(apart, "{:?} overlaps {:?}", a.room, b.room);
                }
            }
        }
    }

    #[test]
    fn lamplight_is_never_saturated_warm() {
        for c in [[230.0, 120.0, 40.0], [200.0, 150.0, 80.0], [120.0, 60.0, 20.0]] {
            let t = tame(c);
            let (mx, mn) = (t[0].max(t[1]).max(t[2]), t[0].min(t[1]).min(t[2]));
            assert!(mx <= 130.0 || (mx - mn) / mx <= 0.501 || t[1] >= t[0] * 0.8, "{c:?} → {t:?}");
        }
        assert_eq!(tame([90.0, 140.0, 200.0]), [90.0, 140.0, 200.0]);
    }
}
