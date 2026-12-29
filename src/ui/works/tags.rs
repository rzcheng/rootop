//! The name tags in the rooms: over each worker, what it is on, in a few words, on a small tag
//! with its project's colour along the edge, tied to it by a string.
//!
//! Where they go is worked out a room at a time ([`solve`]): no tag over another, a sign, a ticket
//! or a face; over the head where there is room, else on the floor's beam under the feet or beside
//! it; a name may lose a plain first word ("Write ablation table", "Ablation table"), no more; where
//! there is no room for all, the least useful goes (a sleeper's before a worker's, never the picked
//! one's while it can be helped). The porch's line is named whole or not at all: they have their
//! numbers.
//!
//! A tag is read as the name of whoever it is nearest to. So one below or beside its worker is
//! nearer their head than anyone else's on that floor (on the beam between two floors, on either),
//! and none hangs over the head of another, unless theirs is plainly elsewhere, below or beside
//! them: sooner no name than one that seems someone else's.
//!
//! It is worked out again only when someone settles or leaves, and then a tag that can stay where
//! it is does. One that goes, comes or moves fades.

use super::board::Agent;
use super::draw::{self, Px};
use super::rooms::Frame;
use super::rw;
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::views::Pen;
use ratatui::layout::Rect;
use std::hash::{Hash, Hasher};

/// A tag fades in, and out, this long (seconds).
const FADE: f64 = 0.22;
/// How far ahead of someone walking a tag makes way for their face (standard px).
const WAY: i32 = 12;

const CARD: Rgb = hex(0x1a1926);
const PAPER: Rgb = hex(0xe6dcc4);
const INK: Rgb = hex(0x241a14);

/// A room's inside (standard px: x0, ceiling, x1, floor).
type Inside = (i32, i32, i32, i32);

/// Which side of its worker a tag is on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Side {
    /// over the head, a string down to it at this standard px
    Over(i32),
    Under,
    Beside,
    /// as near as there is room, for the picked one (it has its brackets)
    Near,
}

/// Where a tag goes: its first cell, its row, its words.
#[derive(Clone, PartialEq, Hash, Debug)]
struct Place {
    x0: i32,
    row: i32,
    words: String,
    side: Side,
    /// the last row its string goes through
    foot: i32,
}

impl Place {
    fn len(&self) -> i32 {
        self.words.chars().count() as i32
    }
    /// The tag's outside (standard px).
    fn rect(&self) -> [i32; 4] {
        [self.x0 * 2 - 2, self.row * 4, (self.x0 + self.len()) * 2 + 1, self.row * 4 + 4]
    }
    /// Its middle (standard px).
    fn mid(&self) -> (i32, i32) {
        (self.x0 * 2 + self.len(), self.row * 4 + 2)
    }
    /// Whether it hangs over its worker's head (else it is below or beside them).
    fn hangs(&self) -> bool {
        matches!(self.side, Side::Over(_))
    }
    /// Whether the two cannot both be there: they touch, or one hangs over the other's string.
    fn bars(&self, o: &Place) -> bool {
        let touch = self.row == o.row && self.x0 < o.x0 + o.len() + 2 && o.x0 < self.x0 + self.len() + 2;
        let over = |a: &Place, b: &Place| match a.side {
            Side::Over(sx) => b.row > a.row && b.row <= a.foot && (b.x0 - 1..=b.x0 + b.len()).contains(&sx.div_euclid(2)),
            _ => false,
        };
        touch || over(self, o) || over(o, self)
    }
}

/// A worker in their place, and the tag they want.
struct Who {
    id: String,
    /// its middle and its foot as drawn, half its width, its height (standard px)
    x: i32,
    y: i32,
    hw: i32,
    tall: i32,
    /// the top of it, with what it holds up
    top: i32,
    room: Inside,
    /// its place in the board's agents
    i: usize,
    /// its name goes with the porch's line, whole or not at all (it waits there, and is not picked)
    line: bool,
    /// it is the picked one, with its ticket under its feet: its name can go under that
    low: bool,
    /// what is lost if it has none
    worth: f32,
    /// its name, then shorter ones; none if it gets no tag
    names: Vec<String>,
}

/// The middle of a worker's face (lying down, of all of it), from its middle, its foot and its
/// height (standard px): what a tag is near to, or over.
fn face_of(x: i32, y: i32, tall: i32) -> (i32, i32) {
    (x, y - tall + if tall < 14 { tall / 2 } else { 7 })
}

/// Whose heads a tag hangs over, of `faces` (those of its room; a bit for each, a room has eleven
/// places at most): in each column the first one down, as with the dorm's bunks.
fn heads_under(p: &Place, faces: &[(i32, i32)]) -> u64 {
    let ([x0, _, x1, _], (_, y)) = (p.rect(), p.mid());
    let below = |f: &(i32, i32)| f.1 > y && x0 < f.0 + 4 && f.0 - 4 < x1;
    let first = |f: &(i32, i32)| !faces.iter().any(|o| below(o) && (o.0 - f.0).abs() < 6 && o.1 < f.1);
    faces.iter().enumerate().filter(|&(_, f)| below(f) && first(f)).fold(0, |m, (j, _)| m | (1u64 << j))
}

/// The cells of the scene no tag may be on, and those it had better not be.
struct Map {
    w: i32,
    h: i32,
    cells: Vec<u8>,
    /// the middle of every face, and the floor it is on (standard px)
    faces: Vec<((i32, i32), i32)>,
}
/// a face, a sign, a ticket, another tag
const NEVER: u8 = 1;
/// a body
const RATHER_NOT: u8 = 2;
/// a window worth seeing
const VIEW: u8 = 8;
/// close over or under another word
const CLOSE: u8 = 4;
/// the cords a board hangs on
const CORDS: u8 = 16;

impl Map {
    fn mark(&mut self, [x0, y0, x1, y1]: [i32; 4], what: u8) {
        for y in y0.div_euclid(4).max(0)..=(y1 - 1).div_euclid(4).min(self.h - 1) {
            for x in x0.div_euclid(2).max(0)..=(x1 - 1).div_euclid(2).min(self.w - 1) {
                self.cells[(y * self.w + x) as usize] |= what;
            }
        }
    }
    fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { NEVER } else { self.cells[(y * self.w + x) as usize] }
    }
    /// What a tag on these cells would cover: None where it may not be.
    fn cost(&self, x0: i32, n: i32, row: i32) -> Option<f32> {
        let mut c = 0.0;
        for x in x0 - 1..=x0 + n {
            let q = self.at(x, row);
            if q & NEVER != 0 {
                return None;
            }
            c += if q & RATHER_NOT != 0 { 2.2 } else { 0.0 }
                + if q & CLOSE != 0 { 0.8 } else { 0.0 }
                + if q & CORDS != 0 { 1.4 } else { 0.0 }
                + if q & VIEW != 0 { 4.0 } else { 0.0 };
        }
        Some(c)
    }
    /// Whether a tag with its middle there is nearer the face at `own`, on `floor`, than any other
    /// it could be taken for: in a room those on its floor, on the beam under it anyone's.
    fn nearest(&self, (x, y): (i32, i32), own: (i32, i32), floor: i32) -> bool {
        let far = |f: (i32, i32)| (f.0 - x).pow(2) + (f.1 - y).pow(2);
        self.faces.iter().all(|&(f, its)| f == own || (y < floor && its != floor) || far(f) > far(own))
    }
}

/// A name, and the shorter one it can go by: "Write ablation table", "Ablation table". Only a plain
/// word of doing may go, with what hangs on it ("Speed up", "Migrate to"), and only while two words
/// or more are left: a last word alone says nothing. (One with no title can go without its project,
/// whose colour it has: "web-app Codex 2", "Codex 2".)
fn cuts(name: &str, titled: bool) -> Vec<String> {
    const PLAIN: &str = "add build change check clean convert create debug design document do draw explore finish fix get handle implement improve \
                         investigate look make migrate move plot port prepare put refactor review run set speed start support sweep test tidy try \
                         update use work write";
    const SMALL: &str = "to up it in on of for out off into with down";
    let is = |set: &str, w: &str| set.split(' ').any(|x| x.eq_ignore_ascii_case(w));
    let w: Vec<&str> = name.split_whitespace().collect();
    let mut v = vec![w.join(" ")];
    let from = match w.first() {
        Some(_) if !titled => 1,
        Some(d) if is(PLAIN, d) => 1 + w[1..].iter().take_while(|x| is(SMALL, x)).count(),
        _ => return v,
    };
    if w.len() >= from + 2 {
        let (first, s) = (w[from], w[from..].join(" "));
        // (it starts the name now; but a very short one may be a tool's, such as "npm")
        let plain = (first.len() > 3 || first == "new") && first.chars().all(|c| c.is_ascii_lowercase() || c == '-');
        v.push(if titled && plain { s[..1].to_uppercase() + &s[1..] } else { s });
    }
    v
}

/// Whether a session has a name to write, not only its short id.
fn has_name(a: &Agent) -> bool {
    !a.name.starts_with('◆')
}

/// What an agent's tag may say, the best first: the picked one's whole title, if it fits.
fn names(a: &Agent, picked: bool) -> Vec<String> {
    let mut v = cuts(&draw::gist(&a.name), a.titled);
    let whole = draw::terse(&a.name);
    if picked && v[0] != whole {
        v.insert(0, whole);
    }
    v
}

/// The row under a worker's feet: the floor's beam.
fn under_row(q: &Who) -> i32 {
    (q.y + if q.tall < 14 { 4 } else { 3 }).div_euclid(4)
}

/// Every place worth trying for `q`, the best first.
fn places(map: &Map, q: &Who, was: Option<&Place>) -> Vec<(f32, Place)> {
    let (rx0, rc, rx1, floor) = q.room;
    let (lo, hi) = ((rx0 + 3).div_euclid(2), (rx1 - 1).div_euclid(2));
    let cx = q.x.div_euclid(2);
    let lies = q.tall < 14;
    let face = face_of(q.x, q.y, q.tall);
    let head = (q.top + 1).div_euclid(4) - 1;
    let first = (rc - 4 + 3).div_euclid(4);
    let mut v: Vec<(f32, Place)> = vec![];
    for (k, s) in q.names.iter().enumerate() {
        let n = s.chars().count() as i32;
        let short = 7.0 * k as f32;
        let mut add = |c: f32, x0: i32, row: i32, side: Side, foot: i32| {
            if x0 < lo || x0 + n > hi {
                return;
            }
            if let Some(over) = map.cost(x0, n, row) {
                let p = Place { x0, row, words: s.clone(), side, foot };
                // (nearer someone else it would be read as theirs; the picked one has its brackets)
                let clear = p.hangs() || map.nearest(p.mid(), face, floor);
                if !clear && q.worth < PICKED {
                    return;
                }
                // (where it was is where it is looked for)
                let stay = if was == Some(&p) { -9.0 } else { 0.0 };
                v.push((c + short + over + stay + if clear { 0.0 } else { MISLEADS }, p));
            }
        };
        // (over or under it: centred, a little along either way, or by one end)
        let mid = cx - n / 2;
        let mut along: Vec<i32> = (-n / 6..=n / 6).map(|d| mid + 3 * d).chain([cx - n + 1, cx, lo, hi - n]).filter(|x| (cx - n + 1..=cx).contains(x)).collect();
        if let Some(p) = was.filter(|p| p.words == *s) {
            along.push(p.x0);
        }
        along.sort_unstable();
        along.dedup();
        let off = |x0: i32| (x0 * 2 + n - q.x).abs() as f32 * 0.3;
        for row in (first..=head).rev() {
            // (a sleeper's is close over it: there is another berth up there)
            if lies && row < head {
                break;
            }
            for &x0 in &along {
                // the string: straight down where nothing is in its way, or a little along
                let hung = |sx: &i32| {
                    let c = sx.div_euclid(2);
                    c >= x0 && c < x0 + n && (row + 1..=head).all(|r| map.at(c, r) & NEVER == 0)
                };
                // (each way it can hang: a neighbour's tag may need the room on one side of it)
                for sx in [q.x, q.x + 4, q.x - 4].into_iter().filter(hung) {
                    add((head - row) as f32 * 2.5 + off(x0) + (sx - q.x).abs() as f32 * 0.5, x0, row, Side::Over(sx), head);
                }
            }
        }
        let under = under_row(q);
        // (one up on something: on the floor's beam below it, too)
        let beam = (floor + 3).div_euclid(4);
        for (row, c) in [(under, 6.0)].into_iter().chain((!lies && beam > under).then_some((beam, 9.0))) {
            for &x0 in &along {
                add(c + off(x0), x0, row, Side::Under, row);
            }
        }
        for row in (q.y - q.tall + if lies { 1 } else { 5 }).div_euclid(4)..=(q.y - if lies { 1 } else { 5 }).div_euclid(4) {
            for x0 in [(q.x + q.hw + 2).div_euclid(2) + 1, (q.x - q.hw - 1).div_euclid(2) - n - 1] {
                add(10.0, x0, row, Side::Beside, row);
            }
        }
        if q.low {
            // (the picked one has its brackets: right under its own ticket will do, out past the
            // porch's wall if it must; anyone else's there would be under two tickets)
            for &x0 in along.iter().chain(&[cx - 1, cx - 2]).filter(|x| **x >= lo) {
                if let Some(over) = map.cost(x0, n, under + 1) {
                    v.push((40.0 + off(x0) + short + over, Place { x0, row: under + 1, words: s.clone(), side: Side::Under, foot: under + 1 }));
                }
            }
        }
    }
    if v.is_empty() && q.worth >= PICKED {
        for s in &q.names {
            let n = s.chars().count() as i32;
            // (a full porch has no room in it: just past its wall, or under its front row's tickets)
            for row in first..=(floor + 3).div_euclid(4) + 1 {
                for x0 in lo..=hi - n + 14 {
                    if let Some(over) = map.cost(x0, n, row) {
                        let d = ((x0 * 2 + n - q.x).abs() + (row * 4 + 2 - q.y + q.tall / 2).abs()) as f32;
                        v.push((over + d, Place { x0, row, words: s.clone(), side: Side::Near, foot: row }));
                    }
                }
            }
        }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    // (enough of either kind: the others may leave it only the one)
    let mut left = [50, 90];
    v.retain(|(_, p)| {
        let n: &mut i32 = &mut left[p.hangs() as usize];
        *n -= 1;
        *n >= 0
    });
    v
}

/// One way to place the first few of a room.
struct Way {
    cost: f32,
    /// which of its places each has
    got: Vec<Option<usize>>,
    /// whose heads another's tag hangs over, and whose own is below or beside them (a bit for each)
    hung: u64,
    own: u64,
}

/// Who gets which place in one room: the cheapest way found to place them all, going through them
/// the most useful first and keeping the best few dozen part-ways. `was`: where each had it;
/// `line`: whether the porch's line is named.
fn solve(map: &Map, who: &[&Who], was: &[Option<&Place>], line: bool) -> Vec<Option<Place>> {
    const WIDE: usize = 64;
    let mut order: Vec<usize> = (0..who.len()).collect();
    order.sort_by(|&a, &b| who[b].worth.total_cmp(&who[a].worth).then(who[a].x.cmp(&who[b].x)).then(who[a].id.cmp(&who[b].id)));
    let opts: Vec<Vec<(f32, Place)>> = order.iter().map(|&i| if who[i].line && !line { vec![] } else { places(map, who[i], was[i]) }).collect();
    // (whose heads each place is over, its own worker's apart)
    let faces: Vec<(i32, i32)> = order.iter().map(|&i| face_of(who[i].x, who[i].y, who[i].tall)).collect();
    let hung: Vec<Vec<u64>> = opts.iter().enumerate().map(|(k, v)| v.iter().map(|(_, p)| heads_under(p, &faces) & !(1u64 << k)).collect()).collect();
    // (those who can have no tag below or beside them: nobody else's may hang over them)
    let never = opts.iter().enumerate().filter(|(_, v)| v.iter().all(|(_, p)| p.hangs())).fold(0, |m, (k, _)| m | (1u64 << k));
    let mut best = vec![Way { cost: 0.0, got: vec![], hung: 0, own: 0 }];
    for (k, &i) in order.iter().enumerate() {
        // (each way on: what it costs, from which of the best, with which place, over whom, its own)
        let mut next: Vec<(f32, usize, Option<usize>, u64, u64)> = vec![];
        for (b, w) in best.iter().enumerate() {
            let with = |o: Option<usize>, cost: f32, hung: u64, own: u64| (w.cost + cost, b, o, w.hung | hung, w.own | own);
            next.push(with(None, who[i].worth, 0, 0));
            let set: Vec<&Place> = w.got.iter().enumerate().filter_map(|(j, o)| o.map(|o| &opts[j][o].1)).collect();
            for (o, (pc, p)) in opts[k].iter().enumerate() {
                if set.iter().any(|q| q.bars(p)) {
                    continue;
                }
                // (a little air between rows, and the more there are the less one more is worth)
                let crowd = 4.0 * set.len() as f32;
                let near = set.iter().filter(|q| (q.row - p.row).abs() == 1 && q.x0 < p.x0 + p.len() && p.x0 < q.x0 + q.len()).count();
                next.push(with(Some(o), pc + crowd + 5.0 * near as f32, hung[k][o], if p.hangs() { 0 } else { 1u64 << k }));
            }
        }
        // (a tag over another's head is wrong once it is known where theirs is: so far, or never)
        let known = never | ((2u64 << k) - 1);
        let all = |w: &(f32, usize, Option<usize>, u64, u64)| w.0 + MISLEADS * (w.3 & !w.4 & known).count_ones() as f32;
        next.sort_by(|a, b| all(a).total_cmp(&all(b)));
        next.truncate(WIDE);
        let on =
            |(cost, b, o, hung, own): (f32, usize, Option<usize>, u64, u64)| Way { cost, got: best[b].got.iter().copied().chain([o]).collect(), hung, own };
        best = next.into_iter().map(on).collect();
    }
    let Way { mut got, mut own, .. } = best.swap_remove(0);
    // (whatever would still be read as another's goes, the least useful first)
    while let Some(k) = (0..got.len()).rev().find(|&k| who[order[k]].worth < PICKED && got[k].is_some_and(|o| hung[k][o] & !own != 0)) {
        got[k] = None;
        own &= !(1u64 << k);
    }
    let mut out = vec![None; who.len()];
    for (k, o) in got.into_iter().enumerate() {
        out[order[k]] = o.map(|o| opts[k][o].1.clone());
    }
    out
}

/// All that [`solve`] goes by in one room: those in it and where their tags were, what is marked
/// on its rows, and the faces near enough to be taken for one of theirs.
fn room_key(map: &Map, here: &[&Who], was: &[Option<&Place>], line: bool) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (map.w, line, was).hash(&mut h);
    here.iter().for_each(|q| (&q.id, q.x, q.y, q.hw, q.tall, q.top, q.room, (q.line, q.low), q.worth.to_bits(), &q.names).hash(&mut h));
    let (rx0, ceil, rx1, floor) = here[0].room;
    let long = here.iter().flat_map(|q| &q.names).map(|n| n.chars().count() as i32).max().unwrap_or(0);
    // (the picked one's may go past the wall, see `places`)
    let past = if here.iter().any(|q| q.worth >= PICKED) { 14 } else { 0 };
    let (x0, x1) = ((rx0.div_euclid(2) - 2).clamp(0, map.w), (rx1.div_euclid(2) + 3 + past).clamp(0, map.w));
    for y in (ceil.div_euclid(4) - 2).clamp(0, map.h)..(floor.div_euclid(4) + 4).clamp(0, map.h) {
        map.cells[(y * map.w + x0) as usize..(y * map.w + x1) as usize].hash(&mut h);
    }
    // (a tag is at most its own length and its worker's height from their face)
    let far = here.iter().map(|q| (long as f32).hypot((floor - q.y + q.tall) as f32) as i32 + 12).max().unwrap_or(0);
    let near = |f: (i32, i32)| (rx0 - far..=rx1 + far).contains(&f.0) && (ceil - far..=floor + far).contains(&f.1);
    map.faces.iter().filter(|f| near(f.0)).for_each(|f| f.hash(&mut h));
    h.finish()
}

/// A tag on the picture.
#[derive(Clone, Debug)]
struct Tag {
    id: String,
    at: Place,
    /// the worker's middle and crown (standard px)
    to: (i32, i32),
    /// since when it is there; since when it is going
    since: f64,
    gone: Option<f64>,
    /// how much of it shows (0 to 1): it makes way for someone walking by
    way: f32,
}

/// What the tags keep between frames.
#[derive(Default, Debug)]
pub struct Tags {
    on: Vec<Tag>,
    key: u64,
    /// each room's places, and what they came from (see [`room_key`])
    rooms: Vec<(u64, Vec<Option<Place>>)>,
    t: Option<f64>,
    /// last frame's words and where they were (cells: first, row, how many), for the tests
    #[cfg(test)]
    pub drawn: Vec<(String, String, i32, i32, i32)>,
}

impl Tags {
    /// Nobody is shown (the open list): start again after it.
    pub fn clear(&mut self) {
        *self = Tags::default();
    }
}

const PICKED: f32 = 2000.0;
/// What a tag that would be read as another's costs: more than any name is worth but the picked one's.
const MISLEADS: f32 = 400.0;

/// What a worker's tag is worth, against a longer string or a shorter name.
fn worth(a: &Agent, picked: bool) -> f32 {
    use super::board::{Doing, Prob};
    match a.doing {
        _ if picked => PICKED,
        Doing::Wait(_) => 300.0,
        _ if !matches!(a.prob, Prob::None) => 70.0,
        Doing::Work(_) => 50.0,
        Doing::Idle => 34.0,
        Doing::Nap => 26.0,
    }
}

/// Whether two boxes meet.
fn meet(a: [i32; 4], b: [i32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The tags over the scene; `p` and `px` are the scene's. Returns what a click picks (absolute
/// cells): the tags, then the workers themselves.
pub fn draw(p: &mut Pen, px: &mut Px, f: &Frame, live: &rw::Live, tags: &mut Tags) -> Vec<(Rect, usize)> {
    let mut lap = rw::Lap::start();
    let (w, h) = (p.area.width as i32, p.area.height as i32);
    let mut hits = vec![];
    let mut bodies = vec![];
    let mut who: Vec<Who> = vec![];
    let mut walkers: Vec<[i32; 4]> = vec![];
    // (the picked one, on its way somewhere: its tag goes along)
    let mut along = None;
    let mut seen = vec![];
    for (i, a) in f.b.agents.iter().enumerate() {
        let Some(b) = live.body(&a.id, f.t) else { continue };
        let [x, y, hw, tall] = [b.0, b.1, b.2, b.3].map(|q| q.round() as i32);
        let lies = tall < 14;
        let (bx, by) = ((x - hw + 2).max(0) / 2, (y - tall).max(0) / 4);
        let (bw, bh) = if lies { (hw - 1, (y - 1) / 4 - by + 1) } else { (6, 5) };
        bodies.push((Rect { x: p.area.x + bx as u16, y: p.area.y + by as u16, width: bw as u16, height: bh as u16 }, i));
        let picked = f.sel == Some(i);
        let room = live.inside(&a.id, f.t).filter(|_| live.settled(&a.id, f.t));
        let Some(room) = room else {
            walkers.push([x - 8 - WAY, y - tall, x + 8 + WAY, y]);
            if picked {
                along = Some((i, x, y - tall));
            }
            continue;
        };
        // (one that waits holds up a letter or a bell)
        let porch = a.waiting().is_some() && live.in_porch(&a.id, f.t);
        let top = y - tall - if porch { 3 } else { 0 };
        seen.push((x, y, hw, tall, top));
        who.push(Who {
            line: porch && !picked && has_name(a),
            low: porch && picked && y >= room.3 - 2,
            id: a.id.clone(),
            x,
            y,
            hw,
            tall,
            top,
            room,
            worth: worth(a, picked),
            i,
            names: vec![],
        });
    }

    // work the places out again when anything they come from has changed
    let mut key = std::collections::hash_map::DefaultHasher::new();
    (w, h, &live.keep, &seen, f.over).hash(&mut key);
    who.iter().for_each(|q| (&q.id, q.x, q.y, q.room, q.worth.to_bits(), &f.b.agents[q.i].name).hash(&mut key));
    let key = key.finish() | 1;
    let dt = tags.t.map_or(f64::INFINITY, |t| f.t - t);
    // (the first frame, or a long time since the last: no fading)
    let fresh = f.calm || f.play.skewed() || !(0.0..2.0).contains(&dt);
    tags.t = Some(f.t);
    if key != tags.key {
        tags.key = key;
        for q in &mut who {
            let (a, picked) = (&f.b.agents[q.i], q.worth >= PICKED);
            // (an id alone is only written if it is picked: else it is a head no other's may hang over)
            // (a small window's card says it already)
            if if picked { !f.snug } else { has_name(a) } {
                q.names = names(a, picked);
            }
        }
        let faces = who.iter().map(|q| (face_of(q.x, q.y, q.tall), q.room.3)).collect();
        let mut map = Map { w, h, cells: vec![0; (w * h) as usize], faces };
        for &[x0, y0, x1, y1] in &live.keep {
            // (down to its foot: a board's pips are there)
            map.mark([x0 + 1, y0 + 1, x1 - 1, y1], NEVER);
            map.mark([x0 + 1, y0 - 3, x1 - 1, y0], CORDS);
        }
        live.glass.iter().for_each(|g| map.mark(*g, VIEW));
        f.over.iter().for_each(|r| map.mark(super::plaques::px_of(r), NEVER));
        for &(x, y, hw, tall, top) in &seen {
            // the face (lying down, all of it), and what is held up
            let lies = tall < 14;
            map.mark([x - hw + 1, y - tall + 1, x + hw, y], RATHER_NOT);
            map.mark([x - hw + 2, y - tall + 3, x + hw - 1, y - if lies { 0 } else { 1 }], NEVER);
            if top < y - tall {
                map.mark([x - hw, top + 1, x + hw + 1, y], NEVER);
            }
        }
        let was: Vec<Tag> = std::mem::take(&mut tags.on);
        let old = |id: &str| was.iter().find(|g| g.id == id && g.gone.is_none());
        let mut rooms: Vec<Inside> = who.iter().map(|q| q.room).collect();
        // (top down: a tag under someone's feet is close over the room below)
        rooms.sort_by_key(|r| (r.1, r.0));
        rooms.dedup();
        // (a room nothing has changed in keeps its places: mostly one of them does change)
        let solved = std::mem::take(&mut tags.rooms);
        for r in rooms {
            let here: Vec<&Who> = who.iter().filter(|q| q.room == r).collect();
            let was: Vec<Option<&Place>> = here.iter().map(|q| old(&q.id).map(|g| &g.at)).collect();
            let mut place = |line: bool| {
                let key = room_key(&map, &here, &was, line);
                let got = solved.iter().find(|s| s.0 == key).map_or_else(|| solve(&map, &here, &was, line), |s| s.1.clone());
                debug_assert_eq!(got, solve(&map, &here, &was, line), "a room's key misses something");
                tags.rooms.push((key, got.clone()));
                got
            };
            let mut got = place(true);
            // (the line at the porch is named whole or not at all: each has its number, and the list
            // says whose it is; two names of six would only look like a choice)
            if here.iter().zip(&got).any(|(q, at)| q.line && at.is_none()) {
                got = place(false);
            }
            for (q, at) in here.iter().zip(got) {
                let Some(at) = at else { continue };
                let r = at.rect();
                map.mark(r, NEVER);
                map.mark([r[0], r[1] - 4, r[2], r[3] + 4], CLOSE);
                let stays = old(&q.id).filter(|g| g.at == at);
                // (the picked one's is there at once, also if it was still coming: it answers a key)
                let since = if fresh || q.worth >= PICKED { f64::NEG_INFINITY } else { stays.map_or(f.t + FADE, |g| g.since) };
                tags.on.push(Tag { id: q.id.clone(), at, to: (q.x, q.top), since, gone: None, way: stays.map_or(1.0, |g| g.way) });
            }
        }
        // (those not there any more fade before the new ones come)
        if !fresh {
            let left = was.into_iter().filter(|g| !tags.on.iter().any(|n| n.id == g.id && n.at == g.at)).map(|g| Tag { gone: g.gone.or(Some(f.t)), ..g });
            let left: Vec<Tag> = left.filter(|g| g.since <= f.t).collect();
            tags.on.extend(left);
        }
    }
    tags.on.retain(|g| g.gone.is_none_or(|t0| f.t - t0 < FADE && !fresh));

    #[cfg(test)]
    tags.drawn.clear();
    // the picked one's own, as it walks
    if let Some((i, x, top)) = along {
        let names = names(&f.b.agents[i], true);
        let head = (top + 1).div_euclid(4) - 1;
        let free = |r: [i32; 4]| r[0] >= 0 && r[2] <= w * 2 && !live.keep.iter().any(|k| meet(*k, r));
        let tries = names.iter().flat_map(|s| [head, head - 1, head + 1].map(|row| (s, row)));
        let put = tries
            .map(|(s, row)| {
                let n = s.chars().count() as i32;
                Place { x0: (x.div_euclid(2) - n / 2).clamp(1, (w - n - 1).max(1)), row, words: s.clone(), side: Side::Over(x), foot: head }
            })
            .find(|q| free(q.rect()));
        if let Some(at) = put {
            let r = at.rect();
            walkers.push(r);
            let g = Tag { id: f.b.agents[i].id.clone(), at, to: (x, top), since: f64::NEG_INFINITY, gone: None, way: 1.0 };
            paint(p, px, f, i, &g, (1.0, live.night));
            hits.push((cell_rect(p, &g.at), i));
            #[cfg(test)]
            tags.drawn.push((g.id.clone(), g.at.words.clone(), g.at.x0, g.at.row, g.at.len()));
        }
    }
    // (and a board that hangs there, or a hand that pats someone)
    walkers.extend(f.play.ways(live, f.t));
    // (the tickets of those walking to the porch, too)
    walkers.extend(live.tx.iter().map(|t| [t.x * 2, t.y * 4, (t.x + t.s.chars().count() as i32) * 2, t.y * 4 + 4]));
    for g in &mut tags.on {
        let Some(i) = f.b.agents.iter().position(|a| a.id == g.id) else { continue };
        let on = !walkers.iter().any(|b| meet(*b, g.at.rect()));
        let step = if fresh { 1.0 } else { (dt / FADE) as f32 };
        g.way = (g.way + if on { step } else { -step }).clamp(0.0, 1.0);
        let come = ((f.t - g.since) / FADE).clamp(0.0, 1.0) as f32;
        let go = g.gone.map_or(1.0, |t0| 1.0 - ((f.t - t0) / FADE).clamp(0.0, 1.0) as f32);
        let shown = g.way * come * go;
        if shown <= 0.02 {
            continue;
        }
        paint(p, px, f, i, g, (shown, live.night));
        if shown > 0.5 {
            hits.push((cell_rect(p, &g.at), i));
            #[cfg(test)]
            tags.drawn.push((g.id.clone(), g.at.words.clone(), g.at.x0, g.at.row, g.at.len()));
        }
    }
    hits.extend(bodies);
    lap.at("tags");
    hits
}

fn cell_rect(p: &Pen, at: &Place) -> Rect {
    Rect { x: p.area.x + at.x0 as u16, y: p.area.y + at.row as u16, width: at.len() as u16, height: 1 }
}

/// One tag, `a` of it showing, `night` how far into the night it is: a dark card with a lit tab and
/// a thin edge in its project's colour; one that waits on you, and the picked one, on paper.
fn paint(p: &mut Pen, px: &mut Px, f: &Frame, i: usize, g: &Tag, (a, night): (f32, f32)) {
    let ag = &f.b.agents[i];
    let (body, light) = super::hues::pair(ag.hue);
    let picked = f.sel == Some(i);
    let wait = ag.waiting().is_some();
    let paper = picked || wait;
    // (those of other projects step back while one is in focus)
    let near = if picked { 1.0 } else { f.near(ag) };
    let a = a * (0.55 + 0.45 * near);
    let k = px.k;
    let (w, h) = (px.cv.w, px.cv.h);
    // (device px)
    let mut fill = |x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb, a: f32| {
        for y in y0.max(0)..y1.min(h) {
            for q in &mut px.cv.px[(y * w + x0.clamp(0, w)) as usize..(y * w + x1.clamp(0, w)) as usize] {
                *q = mix(*q, c, a);
            }
        }
    };
    let [x0, y0, x1, y1] = g.at.rect().map(|v| v * k);
    // (they dim with the rooms by night, paper less; what they say does not)
    let lit = 1.0 - night * if paper { 0.26 } else { 0.42 };
    let dim = |c: Rgb| c.map(|v| v * lit);
    let edge = if wait { draw::age_c(ag.wait_age(f.now)) } else { dim(light) };
    // the string (it ties a name to its worker: by night it dims less than the card)
    let (tx, top) = g.to;
    let line = mix(light, CARD, 0.12).map(|v| v * (1.0 - night * 0.2));
    match g.at.side {
        Side::Over(sx) => fill(sx * k, y1, sx * k + 1, (top + 2) * k, line, 0.85 * a),
        Side::Under => fill(tx * k - 1, y0 - k, tx * k + k, y0, light, a),
        Side::Near => {}
        Side::Beside => {
            let y = (y0 + y1) / 2;
            let (l, r) = if x0 > tx * k { ((tx + 6) * k, x0) } else { (x1, (tx - 5) * k) };
            fill(l, y, r, y + 1, line, 0.85 * a)
        }
    }
    let card = dim(if paper { PAPER } else { mix(CARD, body, 0.26) });
    let (body, pale) = (dim(body), dim(light));
    let half = k - 1;
    fill(x0, y0 - half, x1 - half, y1 + half, card, a * if paper { 1.0 } else { 0.88 });
    if half > 0 {
        // (its right corners cut)
        fill(x1 - 1, y0, x1, y1, card, a * if paper { 1.0 } else { 0.88 });
        fill(x0, y0 - 1, x1 - 1, y0, mix(card, pale, if paper { 0.0 } else { 0.4 }), a);
        fill(x0, y1, x1 - 1, y1 + 1, if paper { body } else { mix(body, pale, 0.3) }, a);
    }
    fill(x0, y0 - half, x0 + k, y1 + half, edge, a);
    if a > 0.45 {
        let ink = if paper {
            INK
        } else if matches!(ag.doing, super::board::Doing::Work(_)) {
            mix(mix(light, [255.0; 3], 0.66), card, 0.06)
        } else {
            mix(mix(light, [255.0; 3], 0.4), card, 0.22)
        };
        p.over(g.at.x0 as u16, g.at.row as u16, &g.at.words, mix(card, draw::back(card, ink, near), ((a - 0.45) / 0.55 / (0.2 + 0.8 * near)).min(1.0)), paper);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_loses_a_plain_first_word_or_none() {
        for (title, says) in [
            ("Write the ablation table", "Write ablation table | Ablation table"),
            ("Rate-limit the upload API", "Rate-limit upload API"),
            ("Migrate to the new router", "Migrate to new router | New router"),
            ("Speed up the search box on slow phones", "Speed up search box | Search box"),
            ("Fix the flaky seed test", "Fix flaky seed test | Flaky seed test"),
            ("Fix npm audit warnings", "Fix npm audit warnings | npm audit warnings"),
            ("Fix the N+1 in reports", "Fix N+1"),
            ("Write the changelog", "Write changelog"),
            ("Dark mode toggle", "Dark mode toggle"),
            ("Fix", "Fix"),
            ("", ""),
        ] {
            assert_eq!(cuts(&draw::gist(title), true).join(" | "), says, "{title:?}");
        }
        assert_eq!(cuts("web-app Codex 2", false), ["web-app Codex 2", "Codex 2"]);
        assert_eq!(cuts("docs-site Gemini", false), ["docs-site Gemini"]);
    }
}
