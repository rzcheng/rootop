//! The page's words, and the bars and bands that go under them. The same words stand on the den's
//! boards and, where there is no picture, on plain grounds ([`super::ground`]).

use super::super::Hit;
use super::super::data::{self, BAD, FILL, Facts, LANES, Mood, Pose, Row};
use super::paint::*;
use super::room::{BEAM, NICHE, PAPER, SLATE, cells};
use super::{Cub, Geo, Sheet, tape};
use crate::tokens::story::{Mark, PARTS, What, progress};
use crate::ui::color::{Rgb, hex, mix};
use crate::ui::views::Pen;
use crate::ui::works::board::{self, Doing, Prob};
use crate::ui::works::draw::{AMBER, CLEAR_T, CRASH_T, LIMIT_T, age_c, ctx_c, lamp_c, pad, short_tokens, wrap};
use crate::ui::works::resume;
use ratatui::layout::Rect;

const HI: Rgb = hex(0xf4f1e8);
/// the page's plain text
pub const TXT: Rgb = hex(0xd6d8e0);
const SOFT: Rgb = hex(0x9ba0b2);
const FAINT: Rgb = hex(0x6c7186);
/// on paper
const INK: Rgb = hex(0x2a1f2e);
const INK2: Rgb = hex(0x6b5860);
const SEAL: Rgb = hex(0x9a4410);

/// What puts words down: over the picture, or on a ground of their own.
pub struct Ink<'a, 'b> {
    pub p: &'a mut Pen<'b>,
    /// no picture: words bring their ground
    pub flat: bool,
    /// the colour of the surface in hand, and how far the words are in (0..1)
    pub on: Rgb,
    pub a: f32,
}

impl Ink<'_, '_> {
    pub fn say(&mut self, x: u16, y: u16, s: &str, c: Rgb, bold: bool) -> u16 {
        let c = if self.a < 1.0 { mix(self.on, c, self.a) } else { c };
        if self.flat { self.p.put_bg(x, y, s, c, self.on, bold) } else { self.p.over(x, y, s, c, bold) }
    }
    /// Its right end at `x`; returns where it begins.
    fn right(&mut self, x: u16, y: u16, s: &str, c: Rgb, bold: bool) -> u16 {
        let at = x.saturating_sub(len(s));
        self.say(at, y, s, c, bold);
        at
    }
}

fn len(s: &str) -> u16 {
    s.chars().count() as u16
}

/// `s` in at most `n` cells.
fn cut(s: &str, n: u16) -> String {
    if len(s) > n { pad(s, n as usize) } else { s.to_string() }
}

pub fn lamp(a: &board::Agent, now: f64) -> Rgb {
    match &a.prob {
        _ if a.waiting().is_some() => lamp_c(a, now),
        Prob::Crashed(_) => BAD,
        Prob::Limited(_) => LIMIT_T,
        _ if a.doing == Doing::Nap => hex(0x56608a),
        _ => lamp_c(a, now),
    }
}

fn short_state(a: &board::Agent, now: f64) -> (String, Rgb) {
    let age = board::age(board::now_for(a, now));
    if a.waiting().is_some() {
        let ask = a.waiting() == Some(board::Wait::Ask);
        return (format!("{} {age}", if ask { "asks" } else { "done" }), age_c(a.wait_age(now)));
    }
    match &a.prob {
        _ if a.put_off.is_some() => (board::now_at(a), SOFT),
        Prob::Crashed(_) => (format!("crashed {age}"), CRASH_T),
        Prob::Limited(_) => ("limited".into(), LIMIT_T),
        Prob::Stalled(_) => (format!("quiet {age}"), SOFT),
        _ => (format!("{} {age}", board::now_at(a)), if matches!(a.doing, Doing::Work(_)) { hex(0x84b48a) } else { FAINT }),
    }
}

pub fn all(k: &mut Ink, s: &Sheet) -> Vec<(Rect, Hit)> {
    let mut hits = vec![];
    head(k, s, &mut hits);
    if s.g.tape.height > 0 {
        cloth(k, s);
        if k.flat {
            flat_cloth(k, s);
        }
    }
    now(k, s);
    journal(k, s, &mut hits);
    if let Some(r) = s.g.todo {
        todo(k, s, r);
    }
    for (c, r) in &s.g.cubs {
        k.on = NICHE;
        match c {
            Cub::Room => context(k, s, *r),
            Cub::Files => files(k, s, *r),
            Cub::Machines => machines(k, s, *r),
            Cub::Helpers => {
                helpers(k, s, *r);
            }
            Cub::Near => near(k, s, *r, &mut hits),
            Cub::With => {
                let n = if s.f.helpers().is_empty() { 0 } else { (s.f.helpers().len() as u16 + 2).min(r.height / 2) };
                if n > 0 {
                    helpers(k, s, Rect { height: n, ..*r });
                }
                near(k, s, Rect { y: r.y + n, height: r.height - n, ..*r }, &mut hits);
            }
        }
    }
    hits
}

// ------------------------------------------------------------------ the beam

fn head(k: &mut Ink, s: &Sheet, hits: &mut Vec<(Rect, Hit)>) {
    let (f, a, w) = (s.f, s.f.a, s.g.w);
    k.on = BEAM;
    // who, and where it stands among the others
    let (i, n, need) = s.nth;
    let at = k.right(w - 4, 0, &format!("‹ {i} of {n} ›"), SOFT, false);
    hits.push((Rect { x: at, y: 0, width: 2, height: 1 }, Hit::Prev));
    hits.push((Rect { x: w - 6, y: 0, width: 2, height: 1 }, Hit::Next));
    let others = need.saturating_sub(a.waiting().is_some() as usize);
    if others > 0 {
        let s = format!("● {others} other{} need{} you", if others == 1 { "" } else { "s" }, if others == 1 { "s" } else { "" });
        let x = k.right(at - 3, 0, &s, AMBER, false);
        hits.push((Rect { x, y: 0, width: len(&s), height: 1 }, Hit::Need));
    }
    hits.push((Rect { x: 0, y: 0, width: 7, height: 1 }, Hit::Back));
    k.say(3, 0, "‹", FAINT, false);
    k.say(5, 0, &cut(&a.name, w.saturating_sub(48)), HI, true);
    // what it is
    let hue = crate::ui::works::hues::pair(a.hue);
    let mut x = k.say(5, 1, &a.project, mix(hue.1, HI, 0.25), true);
    let mut bit = |k: &mut Ink, s: &str, c: Rgb| {
        if x + len(s) + 3 < w - 4 {
            x = k.say(x, 1, "  ·  ", hex(0x4a4658), false);
            x = k.say(x, 1, s, c, false);
        }
    };
    match &a.branch {
        Some(b) => bit(k, &cut(b, 36), TXT),
        None => bit(k, "branch not reported", FAINT),
    }
    bit(k, &format!("{} · {}", data::brand(&a.provider), a.model), SOFT);
    if a.first > 0.0 {
        bit(k, &format!("here since {}, {}", data::clock(a.first), data::long(f.now - a.first)), SOFT);
    }
    if f.show_cost
        && let Some(c) = a.cost
    {
        bit(k, &format!("≈{} so far", board::money(c)), SOFT);
    }
    bit(k, &board::short_id(&a.id), FAINT);
}

// ------------------------------------------------------------------ the tapestry

fn cloth(k: &mut Ink, s: &Sheet) {
    let (r, f) = (s.g.tape, s.f);
    let hue = crate::ui::works::hues::pair(f.a.hue);
    k.on = mix(hue.0, DEEP, 0.75);
    for (i, (name, c)) in LANES.iter().enumerate() {
        k.say(r.x + 1, r.y + i as u16, name, mix(*c, HI, 0.25), false);
    }
    let Some(st) = f.story.filter(|s| !s.beats.is_empty()) else {
        k.say(
            r.x + tape::NAMES + 2,
            r.y + 2,
            if f.a.provider == "gemini" { "its steps are not reported yet" } else { "nothing told yet: its log has no steps" },
            SOFT,
            false,
        );
        return;
    };
    let sc = tape::Scale::of(r, data::span(st, f.now));
    k.say(r.x + 1, r.y + 5, "time", FAINT, false);
    let end = r.x + r.width - 5;
    let mut free = r.x + tape::NAMES;
    for m in tape::marks(&sc) {
        let x = (sc.x(m) / 2.0) as u16;
        if x >= free && x + 7 < end {
            free = k.say(x, r.y + 5, &data::clock(m), SOFT, false) + 2;
        }
    }
    k.say(end, r.y + 5, "now", HI, true);
}

/// The cloth's bars under no picture: a lane's steps as blocks.
fn flat_cloth(k: &mut Ink, s: &Sheet) {
    let (r, f) = (s.g.tape, s.f);
    let Some(st) = f.story.filter(|s| !s.beats.is_empty()) else { return };
    let sc = tape::Scale::of(r, data::span(st, f.now));
    let cell = |t: f64| (sc.x(t) / 2.0) as u16;
    for b in &st.beats {
        let end = if b.open() { f.now } else { b.end.max(b.at) };
        if end < sc.from {
            continue;
        }
        if let Some(l) = data::lane(b.what) {
            for x in cell(b.at)..=cell(end).min(r.x + r.width - 2) {
                k.say(x, r.y + l as u16, "■", if b.bad { BAD } else { LANES[l].1 }, false);
            }
        }
    }
}

// ------------------------------------------------------------------ now

/// A row of bars for its last ten minutes (30 s each).
fn spark(v: &[f32]) -> String {
    let top = v.iter().copied().fold(1.0, f32::max);
    v.iter().map(|&x| if x <= 0.0 { '▁' } else { ['▁', '▂', '▃', '▄', '▅', '▆', '▇'][((x / top * 6.0).round() as usize).min(6)] }).collect()
}

fn now(k: &mut Ink, s: &Sheet) {
    let (r, f, a) = (s.g.now, s.f, s.f.a);
    let warm = s.mood == Mood::Warm;
    let (hi, txt, soft) = if warm { (INK, INK, INK2) } else { (HI, TXT, SOFT) };
    k.on = if warm { PAPER } else { SLATE };
    let (x, w, h) = (r.x + 2, r.width.saturating_sub(4), r.height);
    if w < 12 || h < 2 {
        return;
    }
    let airy = h >= 8;
    let (what, age) = data::headline(f);
    let c = match s.mood {
        Mood::Warm => SEAL,
        Mood::Cold if matches!(a.prob, Prob::Limited(_)) => LIMIT_T,
        Mood::Cold => hex(0xe890a0),
        Mood::Lively => hex(0x9ad8a8),
        Mood::Moon => hex(0x9aa8e0),
        Mood::Soft => hex(0xb8c0d8),
    };
    let x1 = k.say(x, r.y, "● ", c, true);
    let x1 = k.say(x1, r.y, &cut(&capital(&what), w.saturating_sub(18)), hi, true);
    k.say(x1 + 1, r.y, &format!("for {age}"), if warm { SEAL } else { soft }, warm);
    let m = data::matter(f);
    let mut y = r.y + 1 + airy as u16;
    // the last line: what helps now
    let last = r.y + h - 1;
    let foot = foot(k, s, (x, last, w), warm);
    let end = if foot { last } else { last + 1 };
    // the rest shares what is left: the matter first, then its answers, why, and what you asked
    let asked = f.story.and_then(|s| s.asked.as_deref()).filter(|_| !matches!(s.pose, Pose::Nap));
    let left = end.saturating_sub(y);
    let opts = (m.options.len() as u16).min(left.saturating_sub(1));
    let why = (m.why.is_some() && left > opts + 1) as u16;
    let ask = if asked.is_some() && left >= opts + why + 3 { 1 + (left >= opts + why + 6) as u16 + airy as u16 } else { 0 };
    let room = left.saturating_sub(opts + why + ask).max(1);
    let verb = if m.verb.is_empty() || what.to_lowercase().starts_with(&m.verb) { String::new() } else { format!("{} ", m.verb) };
    for (i, l) in wrap(&format!("{verb}{}", m.what), w as usize, room as usize).iter().enumerate() {
        let on = if i == 0 && !verb.is_empty() { k.say(x, y, &verb, soft, false) } else { x };
        let rest: String = if i == 0 { l.chars().skip(verb.chars().count()).collect() } else { l.clone() };
        k.say(on, y, &rest, if warm { INK } else { hi }, !warm || !m.options.is_empty() || m.why.is_some());
        y += 1;
    }
    if let Some(l) = m.why.as_ref().filter(|_| why > 0 && y < end) {
        k.say(x, y, &cut(l, w), soft, false);
        y += 1;
    }
    for (i, o) in m.options.iter().enumerate().take(opts as usize) {
        if y < end {
            let x1 = k.say(x, y, &format!("{} ", i + 1), c, true);
            k.say(x1, y, &cut(o, w - 2), txt, false);
            y += 1;
        }
    }
    if let Some(q) = asked.filter(|_| ask > 0 && y < end) {
        if airy && y + 1 < end {
            y += 1;
        }
        let when = f.turn().map_or(String::new(), |t| format!("you asked {} ago  ", board::age(f.now - t)));
        let n = end - y;
        for (i, l) in wrap(&format!("{when}{q}"), w as usize, n.min(2) as usize).iter().enumerate() {
            let cutat = if i == 0 { when.chars().count() } else { 0 };
            let on = if i == 0 { k.say(x, y, &when, if warm { INK2 } else { FAINT }, false) } else { x };
            k.say(on, y, &l.chars().skip(cutat).collect::<String>(), soft, false);
            y += 1;
        }
    }
}

/// The last line of the "now" board; false when there is nothing to say.
fn foot(k: &mut Ink, s: &Sheet, (x, y, w): (u16, u16, u16), warm: bool) -> bool {
    let (f, a) = (s.f, s.f.a);
    let cmd = resume::command(&a.provider, &a.id);
    if s.copied {
        k.say(x, y, &cut("copied: paste it in a shell of its project", w), if warm { SEAL } else { CLEAR_T }, true);
        return true;
    }
    if warm || matches!(a.prob, Prob::Crashed(_) | Prob::Limited(_)) {
        let Some(c) = cmd else {
            k.say(x, y, &cut("answer it in its own app", w), if warm { INK2 } else { SOFT }, false);
            return true;
        };
        let x1 = k.say(x, y, "y", if warm { SEAL } else { HI }, true);
        k.say(x1, y, &cut(&format!(" copies  {c}"), w - 1), if warm { INK2 } else { SOFT }, false);
        return true;
    }
    if !matches!(a.doing, Doing::Work(_)) {
        return false;
    }
    let mut left = w;
    if !f.spark.is_empty() && w >= 64 {
        let words = format!(" {} tokens a minute", short_tokens(f.rate.max(0.0) as u64));
        let n = len(&words) + f.spark.len() as u16;
        let at = x + w - n;
        k.say(at, y, &spark(f.spark), hex(0x6ac0a0), false);
        k.say(at + f.spark.len() as u16, y, &words, SOFT, false);
        left = w - n - 2;
    }
    match f.story {
        Some(st) => {
            let (l, good) = progress(st, f.now);
            let x1 = k.say(x, y, if good { "▲ " } else { "▽ " }, if good { CLEAR_T } else { hex(0xd88a9a) }, false);
            k.say(x1, y, &cut(&l, left - 2), if good { TXT } else { hex(0xd8a0ac) }, false);
        }
        None => {
            k.say(x, y, &cut("its steps are not reported", left), FAINT, false);
        }
    }
    true
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

// ------------------------------------------------------------------ the journal

/// Which of its lines show, and where: (the row on the board, which entry, how many rows it has).
pub fn page(g: &Geo, rows: &[Row], cur: Option<usize>) -> Vec<(u16, usize, u16)> {
    let r = g.log;
    let (h, w) = (r.height.saturating_sub(1), text_w(g));
    let tall = |i: usize| if cur == Some(i) { wrap(&rows[i].text, w as usize, 5).len().max(1) as u16 } else { 1 };
    // the picked one stays in the upper half
    let top = cur.map_or(0, |c| c.saturating_sub((h / 3) as usize)).min(rows.len().saturating_sub(h as usize));
    let mut v = vec![];
    let mut y = 0;
    for i in top..rows.len() {
        let n = tall(i).min(h.saturating_sub(y));
        if n == 0 {
            break;
        }
        v.push((r.y + 1 + y, i, n));
        y += n;
    }
    v
}

/// How wide the journal's own words are: after the clock and the verb, before the length.
fn text_w(g: &Geo) -> u16 {
    g.log.width.saturating_sub(16 + 10)
}

fn journal(k: &mut Ink, s: &Sheet, hits: &mut Vec<(Rect, Hit)>) {
    let (r, f) = (s.g.log, s.f);
    k.on = SLATE;
    let (x, x1) = (r.x + 2, r.x + r.width - 2);
    if r.width < 30 || r.height < 2 {
        return;
    }
    k.say(x, r.y, "What it did", SOFT, true);
    let Some(st) = f.story else {
        k.say(
            x,
            r.y + 1,
            &cut(if f.a.provider == "chatgpt" { "a ChatGPT chat's log isn't on this Mac" } else { "not reported: its log has no steps" }, r.width - 4),
            FAINT,
            false,
        );
        if let Some(n) = board::so_far(f.a).filter(|_| r.height > 3) {
            k.say(x, r.y + 3, &cut(&n, r.width - 4), TXT, false);
        }
        return;
    };
    // (what matters most comes first, and as many as there is room for)
    let mut sum = vec![];
    let count = |w: What| st.beats.iter().filter(|b| b.what == w).count();
    let some = |n: usize, w: &str| (n > 0).then(|| format!("{n} {w}{}", if n == 1 { "" } else { "s" }));
    if s.g.todo.is_none() {
        sum.extend(data::tasks(st).map(|(d, n, _)| format!("to do {d} of {n}")));
    }
    let bad = st.beats.iter().filter(|b| b.bad).count();
    sum.extend((bad > 0).then(|| format!("{bad} failed")));
    sum.extend(some(count(What::Edit), "edit"));
    sum.extend(some(count(What::Run), "run"));
    sum.extend(some(count(What::You), "prompt"));
    let room = r.width - 18;
    while sum.len() > 1 && len(&sum.join(" · ")) > room {
        sum.pop();
    }
    k.right(x1, r.y, &cut(&sum.join(" · "), room), FAINT, false);
    let w = text_w(s.g);
    let shown = page(s.g, s.rows, s.cur);
    for &(y, i, n) in &shown {
        let e = &s.rows[i];
        let on = s.cur == Some(i);
        hits.push((Rect { x: r.x, y, width: r.width, height: n }, Hit::Line(i)));
        let you = e.what == Some(What::You);
        let c = match e.what {
            None => FAINT,
            Some(What::Done) => CLEAR_T,
            Some(What::Says) => SOFT,
            Some(What::Stopped | What::Compacted) => SOFT,
            Some(w) => mix(data::colour(w), HI, 0.15),
        };
        k.say(x, y, &data::clock(e.at), if on { SOFT } else { FAINT }, false);
        k.say(x + 7, y, e.verb(), if e.bad { BAD } else { c }, you);
        let tc = if e.what.is_none() {
            FAINT
        } else if you || on {
            HI
        } else if matches!(e.what, Some(What::Says)) {
            SOFT
        } else {
            TXT
        };
        let lines = if on { wrap(&e.text, w as usize, n as usize) } else { vec![cut(&e.text, w)] };
        for (j, l) in lines.iter().enumerate().take(n as usize) {
            k.say(x + 15, y + j as u16, l, tc, you);
        }
        // how long, how many, or that it failed
        let took = e.end - e.at;
        let open = e.what.is_some_and(What::tool) && e.end == 0.0;
        let tag = if open {
            (format!("{}…", board::age(f.now - e.at)), HI)
        } else if e.bad {
            ("failed".into(), BAD)
        } else if e.n > 1 {
            (format!("×{}", e.n), SOFT)
        } else if took >= 3.0 {
            (data::long(took), FAINT)
        } else {
            (String::new(), FAINT)
        };
        k.right(x1, y, &tag.0, tag.1, false);
    }
    if shown.is_empty() {
        k.say(x, r.y + 1, "nothing yet", FAINT, false);
    }
}

fn todo(k: &mut Ink, s: &Sheet, r: Rect) {
    k.on = SLATE;
    let (x, w) = (r.x + 2, r.width.saturating_sub(4));
    k.say(x, r.y, "To do", SOFT, true);
    let list = s.f.story.map_or(&[][..], |s| &s.todos[..]);
    let Some((done, n, _)) = s.f.story.and_then(data::tasks) else {
        k.say(x, r.y + 1, &cut("it keeps no list", w), FAINT, false);
        return;
    };
    k.right(x + w, r.y, &format!("{done} of {n}"), if done == n { CLEAR_T } else { TXT }, false);
    // (a long list: from just before the one it is on)
    let h = r.height.saturating_sub(1) as usize;
    let on = list.iter().position(|t| t.mark != Mark::Done).unwrap_or(n);
    let top = on.saturating_sub(h / 3).min(n.saturating_sub(h));
    let mut y = r.y + 1;
    for t in &list[top..] {
        let (g, c, gc) = match t.mark {
            Mark::Done => ("✓", FAINT, CLEAR_T),
            Mark::Now => ("▸", HI, hex(0x9ad8a8)),
            Mark::Open => ("○", TXT, FAINT),
        };
        let most = if t.mark == Mark::Now { 2 } else { 1 };
        for (j, l) in wrap(&t.text, w as usize - 2, most).iter().enumerate() {
            if y >= r.y + r.height {
                return;
            }
            if j == 0 {
                k.say(x, y, g, gc, false);
            }
            k.say(x + 2, y, l, c, t.mark == Mark::Now);
            y += 1;
        }
    }
}

// ------------------------------------------------------------------ the cabinet

/// From this width on, what fills the context stands in two columns.
const TWO: u16 = 34;

/// How many rows a niche this wide needs for all it has to say.
pub fn need(c: Cub, wide: u16, f: &Facts) -> u16 {
    let (helpers, near) = (f.helpers().len().max(1) as u16, f.near().len().max(1) as u16);
    match c {
        // (its title, the count, the bar; what fills it; the plan's limits; what it cost)
        Cub::Room if f.a.ctx.is_none() => 3,
        Cub::Room => {
            let n = parts(f).len();
            let rows = if wide >= TWO { n.div_ceil(2) } else { n };
            (3 + rows + f.story.map_or(0, |s| s.limits.len()).clamp(1, 2) + 1) as u16
        }
        Cub::Files => 1 + f.story.map_or(0, |s| s.files.len()).max(1) as u16,
        // (why there are none takes two)
        Cub::Machines => 1 + f.procs.len().max(2) as u16,
        Cub::Helpers => 1 + helpers,
        Cub::Near => 1 + near,
        Cub::With => helpers + near + 3,
    }
}

fn title(k: &mut Ink, r: Rect, s: &str, right: &str, c: Rgb) -> u16 {
    k.say(r.x + 1, r.y, s, SOFT, true);
    k.right(r.x + r.width - 1, r.y, &cut(right, r.width.saturating_sub(len(s) + 3)), c, false);
    r.y + 1
}

/// The parts of the context that are there, the most first: (which, share of it).
pub fn parts(f: &Facts) -> Vec<(usize, f32)> {
    let Some(st) = f.story else { return vec![] };
    let sum = st.parts.iter().sum::<u64>();
    let mut v: Vec<(usize, f32)> = (0..6).filter(|&i| st.parts[i] > 0).map(|i| (i, st.parts[i] as f32 / sum.max(1) as f32)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

/// What the context's bar is made of: its parts, or one piece where the log tells none.
fn layers(f: &Facts) -> Vec<(usize, f32)> {
    let v = parts(f);
    if v.is_empty() { vec![(1, 1.0)] } else { v }
}

/// The row of the context's bar in its niche.
fn bar_row(r: Rect) -> u16 {
    r.y + 1 + (r.height >= 8) as u16
}

fn context(k: &mut Ink, s: &Sheet, r: Rect) {
    let f = s.f;
    let (x, x1, end) = (r.x + 1, r.x + r.width - 1, r.y + r.height);
    let fill = f.a.ctx;
    title(k, r, "Room left", "", FAINT);
    let Some(c) = fill else {
        k.say(x, r.y + 1, &cut("context not reported", r.width - 2), FAINT, false);
        costs(k, s, r, end - 1);
        return;
    };
    let cc = if c >= 0.75 { ctx_c(c) } else { HI };
    k.right(x1, r.y, &format!("{:.0}% full", c * 100.0), cc, true);
    if r.height >= 8
        && let Some(q) = f.sess
    {
        k.say(
            x,
            r.y + 1,
            &cut(&format!("{} of {} · {} left", short_tokens(q.ctx), short_tokens(q.window), short_tokens(q.window.saturating_sub(q.ctx))), r.width - 2),
            TXT,
            false,
        );
    }
    let y = bar_row(r);
    if k.flat {
        let w = r.width - 2;
        let mut at = 0.0;
        let mut x = x;
        for (i, share) in layers(f) {
            at += share * c * w as f32;
            while (x as f32) < r.x as f32 + 1.0 + at.round() {
                x = k.say(x, y, "█", FILL[i], false);
            }
        }
        while x < x1 {
            x = k.say(x, y, "░", FAINT, false);
        }
    }
    // what fills it
    let mut y = y + 1;
    let list = parts(f);
    let two = r.width >= TWO;
    let col = if two { (r.width - 2) / 2 } else { r.width - 2 };
    let limits = f.story.map_or(0, |s| s.limits.len()).min(2) as u16;
    let room = end.saturating_sub(y + 1 + limits.max((r.height >= 9) as u16)) as usize;
    for (n, (i, share)) in list.iter().enumerate().take(room * (1 + two as usize)) {
        let (cx, cy) = if two { (x + (n as u16 % 2) * col, y + n as u16 / 2) } else { (x, y + n as u16) };
        let x2 = k.say(cx, cy, "■ ", FILL[*i], false);
        let x2 = k.say(x2, cy, &format!("{:>2.0}% ", share * 100.0), TXT, false);
        k.say(x2, cy, &cut(PARTS[*i], col.saturating_sub(7)), SOFT, false);
    }
    let rows = if two { list.len().div_ceil(2) } else { list.len() };
    y += rows.min(room) as u16;
    for &(used, win, resets) in f.story.map_or(&[][..], |s| &s.limits[..]).iter().take(2) {
        if y >= end - 1 {
            break;
        }
        let span = if win >= 1440 { format!("{}-day", win / 1440) } else { format!("{}h", win / 60) };
        let c = if used >= 0.75 { ctx_c(used) } else { TXT };
        let x2 = k.say(x, y, &format!("{span} limit {:.0}% used", used * 100.0), c, false);
        let back = if resets > f.now { format!(" · again at {}", data::clock(resets)) } else { String::new() };
        k.say(x2, y, &cut(&back, x1.saturating_sub(x2)), SOFT, false);
        y += 1;
    }
    if limits == 0 && r.height >= 8 && y < end - 1 {
        k.say(x, y, &cut("no plan limits in its log", r.width - 2), FAINT, false);
    }
    costs(k, s, r, end - 1);
}

fn costs(k: &mut Ink, s: &Sheet, r: Rect, y: u16) {
    let f = s.f;
    let Some(q) = f.sess else { return };
    let mut v = vec![];
    if f.show_cost {
        match q.cost {
            Some(c) => {
                v.push(format!("≈{}", board::money(c)));
                let hours = (q.last - q.first) / 3600.0;
                if hours > 0.25 {
                    v.push(format!("≈{} an hour", board::money(c / hours)));
                }
            }
            None => v.push("no price known for this model".into()),
        }
    }
    if q.compactions > 0 {
        v.push(format!("compacted {}×", q.compactions));
    }
    if q.sub > 0 {
        v.push(format!("helpers {}", short_tokens(q.sub)));
    }
    k.say(r.x + 1, y, &cut(&v.join(" · "), r.width - 2), TXT, false);
}

/// The files' rows: which file is on which, the latest first.
fn file_rows<'a>(f: &Facts<'a>, r: Rect) -> Vec<(u16, &'a crate::tokens::story::File)> {
    let Some(st) = f.story else { return vec![] };
    (r.y + 1..r.y + r.height).zip(st.files.iter().rev()).collect()
}

fn files(k: &mut Ink, s: &Sheet, r: Rect) {
    let all = s.f.story.map_or(&[][..], |s| &s.files[..]);
    title(k, r, "Files changed", &if all.is_empty() { String::new() } else { format!("{}", all.len()) }, TXT);
    if all.is_empty() {
        k.say(r.x + 1, r.y + 1, if s.f.story.is_none() { "not reported" } else { "none yet" }, FAINT, false);
        return;
    }
    let rows = file_rows(s.f, r);
    let more = all.len() > rows.len();
    let n = rows.len();
    for (i, (y, e)) in rows.into_iter().enumerate() {
        if more && i + 1 == n {
            k.say(r.x + 1, y, &format!("and {} more", all.len() - i), FAINT, false);
            break;
        }
        let x1 = r.x + r.width - 1;
        let at = k.right(x1, y, &format!("{:>4}", format!("−{}", e.gone)), if e.gone > 0 { hex(0xd88aa0) } else { FAINT }, false);
        let at = k.right(at, y, &format!("{:>5}", format!("+{}", e.added)), hex(0x8ccc7c), false);
        k.say(r.x + 1, y, &cut(&e.name, at.saturating_sub(r.x + 2)), if i == 0 { HI } else { TXT }, false);
    }
}

/// The processes' rows, and where each one's little engine goes.
pub fn engines(f: &Facts, r: Rect) -> Vec<(u16, usize)> {
    (r.y + 1..r.y + r.height).zip(0..f.procs.len()).collect()
}

fn machines(k: &mut Ink, s: &Sheet, r: Rect) {
    let f = s.f;
    title(k, r, "Running here", &if f.procs.is_empty() { String::new() } else { format!("{:.0}% cpu", f.procs.iter().map(|p| p.cpu).sum::<f32>()) }, TXT);
    if f.procs.is_empty() {
        let l = if f.tagged() { "nothing of its own right now" } else { "not reported: only Claude Code marks what it starts" };
        for (i, l) in wrap(l, r.width as usize - 2, 2).iter().enumerate() {
            k.say(r.x + 1, r.y + 1 + i as u16, l, FAINT, false);
        }
        return;
    }
    let x1 = r.x + r.width - 1;
    for (y, i) in engines(f, r) {
        let q = &f.procs[i];
        let mut at = k.right(x1, y, &format!("{:>5}", data::bytes(q.mem)), SOFT, false);
        at = k.right(at, y, &format!("{:>5}", format!("{:.0}%", q.cpu)), if q.cpu >= 50.0 { HI } else { TXT }, false);
        if r.width >= 40 {
            at = k.right(at, y, &format!("{:>5}", board::age(q.up)), FAINT, false);
        }
        let x = r.x + 4;
        let x = k.say(x, y, &cut(&q.name, at.saturating_sub(x)), HI, false);
        let what = match &q.run {
            Some((l, u)) => format!("{l} {:.0}%", u * 100.0),
            None => q.what.clone(),
        };
        if at > x + 4 {
            k.say(x + 1, y, &cut(&what, at - x - 2), SOFT, false);
        }
    }
}

fn helpers(k: &mut Ink, s: &Sheet, r: Rect) {
    let f = s.f;
    let v = f.helpers();
    let out = v.iter().filter(|h| h.end == 0.0).count();
    let right = if v.is_empty() {
        String::new()
    } else if out > 0 {
        format!("{out} out")
    } else {
        format!("{} back", v.len())
    };
    title(k, r, "Helpers", &right, if out > 0 { HI } else { FAINT });
    if v.is_empty() {
        k.say(r.x + 1, r.y + 1, &cut(if f.story.is_none() { "not reported" } else { "none sent out" }, r.width - 2), FAINT, false);
    }
    for (y, h) in (r.y + 1..r.y + r.height).zip(&v) {
        let on = h.end == 0.0;
        let at = k.right(
            r.x + r.width - 1,
            y,
            &if on { format!("{}…", board::age(f.now - h.at)) } else { data::long(h.end - h.at) },
            if on { HI } else { FAINT },
            false,
        );
        let x = k.say(r.x + 1, y, if on { "● " } else { "✓ " }, if on { LANES[4].1 } else { mix(CLEAR_T, NICHE, 0.4) }, false);
        k.say(x, y, &cut(&h.task, at.saturating_sub(x + 1)), if on { TXT } else { SOFT }, false);
    }
}

fn near(k: &mut Ink, s: &Sheet, r: Rect, hits: &mut Vec<(Rect, Hit)>) {
    let f = s.f;
    let v = f.near();
    title(k, r, &cut(&format!("Also on {}", f.a.project), r.width.saturating_sub(6)), &if v.is_empty() { String::new() } else { v.len().to_string() }, TXT);
    if v.is_empty() {
        k.say(r.x + 1, r.y + 1, &cut("no one else", r.width - 2), FAINT, false);
    }
    for (y, &j) in (r.y + 1..r.y + r.height).zip(&v) {
        let a = &f.b.agents[j];
        let (st, c) = short_state(a, f.now);
        let st = cut(&st, r.width / 2);
        let at = k.right(r.x + r.width - 1, y, &st, c, false);
        let x = k.say(r.x + 1, y, "● ", lamp(a, f.now), false);
        k.say(x, y, &cut(&a.name, at.saturating_sub(x + 1)), TXT, false);
        hits.push((Rect { x: r.x, y, width: r.width, height: 1 }, Hit::Go(a.id.clone())));
    }
}

// ------------------------------------------------------------------ what is painted under the words

/// The bands and bars under the words (they change with the data, not with the clock).
pub fn under(p: &mut Pt, s: &Sheet) {
    let f = s.f;
    let hue = crate::ui::works::hues::pair(f.a.hue);
    // your prompts are bands in the journal, the picked line a lit one
    let (x0, _, x1, _) = cells(s.g.log);
    for (y, i, n) in page(s.g, s.rows, s.cur) {
        let (a, b) = (y as f32 * 4.0, (y + n) as f32 * 4.0);
        if s.cur == Some(i) {
            p.rect(x0, a, x1, b, mix(SLATE, hue.1, 0.22));
            p.rect(x0, a, x0 + 1.5, b, hue.1);
        } else if s.rows[i].what == Some(What::You) {
            p.rect(x0, a, x1, b, mix(SLATE, hue.0, 0.22));
        }
        if let Some(w) = s.rows[i].what.filter(|w| w.tool()) {
            // (a stitch of its colour before the verb)
            let c = if s.rows[i].bad { BAD } else { data::colour(w) };
            p.rect(x0 + 16.0, a + 0.5, x0 + 17.0, a + 3.5, c);
        }
    }
    // where the journal stands
    let shown = page(s.g, s.rows, s.cur);
    if shown.len() < s.rows.len() && !shown.is_empty() {
        let (_, y0, _, y1) = cells(s.g.log);
        let (y0, n) = (y0 + 5.0, s.rows.len() as f32);
        let at = |i: f32| y0 + (y1 - 1.0 - y0) * i / n;
        p.rect(x1 - 1.0, y0, x1 - 0.5, y1 - 1.0, mix(SLATE, hue.1, 0.15));
        p.rect(x1 - 1.5, at(shown[0].1 as f32), x1, at((shown[shown.len() - 1].1 + 1) as f32).max(at(shown[0].1 as f32) + 3.0), mix(SLATE, hue.1, 0.6));
    }
    for (c, r) in &s.g.cubs {
        match c {
            Cub::Room => {
                if let Some(c) = f.a.ctx {
                    let y = bar_row(*r) as f32 * 4.0;
                    let (a, b) = (r.x as f32 * 2.0 + 2.0, (r.x + r.width) as f32 * 2.0 - 2.0);
                    p.rect(a - 0.5, y, b + 0.5, y + 3.5, hex(0x2a2c3e));
                    p.rect(a, y + 0.5, b, y + 3.0, hex(0x191b28));
                    let mut x = a;
                    for (i, share) in layers(f) {
                        let z = x + (b - a) * c * share;
                        let t = tones(FILL[i]);
                        p.rect(x, y + 0.5, z, y + 3.0, t[3]);
                        p.rect(x, y + 0.5, z, y + 1.0, t[4]);
                        p.rect(x, y + 2.5, z, y + 3.0, t[2]);
                        p.rect(z - 0.5, y + 0.5, z, y + 3.0, t[1]);
                        x = z;
                    }
                }
            }
            Cub::Files => {
                // (how much of it changed, as a faint bar along the row's foot)
                let rows = file_rows(f, *r);
                let top = rows.iter().map(|e| e.1.added + e.1.gone).max().unwrap_or(1).max(1) as f32;
                let (a, b) = (r.x as f32 * 2.0 + 2.0, (r.x + r.width) as f32 * 2.0 - 2.0);
                let more = f.story.is_some_and(|s| s.files.len() > rows.len());
                let n = rows.len() - (more && !rows.is_empty()) as usize;
                for (y, e) in rows.into_iter().take(n) {
                    let y = y as f32 * 4.0 + 3.5;
                    let z = a + (b - a) * e.added as f32 / top;
                    p.rect(a, y, z, y + 0.5, hex(0x4a8a4c));
                    p.rect(z, y, z + (b - a) * e.gone as f32 / top, y + 0.5, hex(0x9a4a66));
                }
            }
            _ => {}
        }
    }
}

/// The little engines before the processes: a wheel each, that turns as fast as it works.
pub fn wheels(p: &mut Pt, s: &Sheet, t: f64, calm: bool) {
    let Some((_, r)) = s.g.cubs.iter().find(|c| c.0 == Cub::Machines) else { return };
    for (y, i) in engines(s.f, *r) {
        let q = &s.f.procs[i];
        let (cx, cy) = (r.x as f32 * 2.0 + 4.0, y as f32 * 4.0 + 2.0);
        let busy = (q.cpu / 100.0).clamp(0.0, 1.0);
        let turn = if calm { 0.4 } else { (t * (0.25 + 0.9 * busy as f64) + i as f64 * 0.3) as f32 };
        let c = tones(mix(hex(0x5a6a94), hex(0x52c4ae), busy.max(0.15)));
        p.fill((cx - 2.0, cy - 2.0, cx + 2.0, cy + 2.0), |x, y, _, _| {
            let (dx, dy) = (x - cx, y - cy);
            let d = dx.hypot(dy);
            let spoke = ((dy.atan2(dx) + turn) * 3.0 / std::f32::consts::TAU).rem_euclid(1.0) < 0.45;
            (d <= 2.0).then(|| {
                if d < 0.5 {
                    c[5]
                } else if spoke {
                    c[4]
                } else if d > 1.5 {
                    c[2]
                } else {
                    c[1]
                }
            })
        });
    }
}
