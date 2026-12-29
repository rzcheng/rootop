//! Where not even a small window's rooms fit, or there are no graphics to draw them with, below
//! 120×38: the board's answers as plain text. Who needs you (numbered, with the ask), then everyone
//! else, a line each (what is wrong or what they do now, for how long, their context), as many as
//! there is height for; where a line would say nothing, the quiet problems and a dot per agent by
//! project; the machine and today.

use super::board::{self, Board, Doing, Prob, Wait};
use super::draw::{self, AMBER, CHALK, CRASH_T, DIM, FAINT, LIMIT_T, PAGE, PROB_T, SEC, TXT, age_c};
use super::hues;
use crate::ui::color::{Rgb, mix};
use crate::ui::views::Pen;
use ratatui::layout::Rect;

/// Most tickets listed before "+N more".
const MAX_TICKETS: usize = 5;
/// The label column.
const LX: u16 = 10;

pub struct Text<'a> {
    pub b: &'a Board,
    pub now: f64,
    pub t: f64,
    pub calm: bool,
    pub sel: Option<usize>,
    pub lamps: &'a [Rgb],
    pub show_cost: bool,
    /// "cpu 47% · mem 24.1/36G · …" (empty: unknown)
    pub machine: &'a str,
    /// the project in focus
    pub focus: Option<&'a str>,
    /// the picked one's resume command was just copied
    pub copied: bool,
    /// a graphics terminal: a little more room shows the rooms
    pub graphics: bool,
    /// why nobody is here (see `super::quiet`)
    pub quiet: &'a str,
}

impl Text<'_> {
    /// A colour on `bg`, further back for those out of focus.
    fn ink(&self, a: &board::Agent, c: Rgb, bg: Rgb) -> Rgb {
        if self.focus.is_some_and(|p| p != a.project) { draw::back(bg, c, 0.42) } else { c }
    }
}

/// The quiet problems as short phrases ("img-lazy limit 14:05").
pub fn quiet(b: &Board) -> Vec<(String, Rgb)> {
    b.agents
        .iter()
        .filter_map(|a| match &a.prob {
            Prob::Stalled(s) => Some((format!("{} quiet {}", a.name, board::age(*s)), PROB_T)),
            Prob::Crashed(s) => Some((format!("{} ✗ crashed {}", a.name, board::age(*s)), CRASH_T)),
            Prob::Limited(r) => Some((format!("{} rate limited {r}", a.name).trim_end().to_string(), LIMIT_T)),
            Prob::Compacting => Some((format!("{} ↻ compacting", a.name), draw::COMP_T)),
            Prob::None => None,
        })
        .collect()
}

pub fn draw(p: &mut Pen, f: &Text) -> Vec<(Rect, usize)> {
    let (w, h) = (p.area.width, p.area.height);
    let mut hits = vec![];
    for y in 0..h {
        p.put_bg(0, y, &" ".repeat(w as usize), TXT, PAGE, false);
    }
    if h == 0 {
        return hits;
    }
    let bot = h.saturating_sub(if h >= 14 { 1 } else { 0 });
    let b = f.b;
    let mut y = 2u16.min(bot);
    let label = |p: &mut Pen, y: u16, s: &str, c: Rgb| {
        p.put_bg(1, y, s, c, PAGE, true);
    };
    // what must fit under the tickets: the agents (a row a project) and the focus line
    let pick = if f.sel.is_some() { 2 } else { 0 };
    let tail = b.groups.len() as u16 + 1 + pick;
    // NEED YOU
    if y < bot {
        if b.tickets.is_empty() {
            label(p, y, "NEED YOU", SEC);
            p.put_bg(LX, y, "● all clear · no one waits", draw::CLEAR_T, PAGE, false);
            y += 1;
        } else {
            label(p, y, "NEED YOU", AMBER);
            y += 1;
            let room = bot.saturating_sub(y + tail + 1) as usize;
            let mut show = b.tickets.len().min(MAX_TICKETS).min(room.max(1));
            let more = b.tickets.len() > show;
            if more && show > 1 && show + 1 > room {
                show -= 1;
            }
            let (nw, pw) = if w >= 70 { (if w >= 96 { 28usize } else { 20 }, 11usize) } else { (16, 0) };
            for (n, &i) in b.tickets.iter().take(show).enumerate() {
                if y >= bot {
                    break;
                }
                let a = &b.agents[i];
                let age = a.wait_age(f.now);
                let ac = age_c(age);
                let ask = a.waiting() == Some(Wait::Ask);
                let line = board::ask_line(a);
                let g = if ask {
                    "?"
                } else if line.contains('✗') {
                    "✗"
                } else {
                    "✉"
                };
                let bg = if f.sel == Some(i) { mix(PAGE, draw::CHALK, 0.10) } else { PAGE };
                p.put_bg(0, y, &" ".repeat(w as usize), TXT, bg, false);
                let [ac, hue, tc, dc] = [ac, hues::pair(a.hue).1, TXT, DIM].map(|c| f.ink(a, c, bg));
                p.put_bg(1, y, "▌", hue, bg, false);
                let mut x = p.put_bg(2, y, &format!("{}", n + 1), ac, bg, true) + 1;
                x = p.put_bg(x, y, g, ac, bg, true) + 1;
                x = p.put_bg(x, y, &draw::pad(&draw::terse(&a.name), nw), tc, bg, true) + 1;
                if pw > 0 {
                    x = p.put_bg(x, y, &draw::pad(&a.project, pw), dc, bg, false) + 1;
                }
                let ages = board::age(age);
                let aw = w.saturating_sub(x + ages.chars().count() as u16 + 2) as usize;
                p.put_bg(x, y, &draw::pad(&line, aw), f.ink(a, if ask { CHALK } else { SEC }, bg), bg, false);
                p.put_bg(w - 1 - ages.chars().count() as u16, y, &ages, ac, bg, false);
                hits.push((Rect { x: p.area.x, y: p.area.y + y, width: w, height: 1 }, i));
                y += 1;
            }
            if more && y < bot {
                let rest = &b.tickets[show..];
                let old = rest.iter().map(|&i| b.agents[i].wait_age(f.now)).fold(0.0, f64::max);
                p.put_bg(2, y, &format!("+{} more · oldest {}", rest.len(), board::age(old)), age_c(old), PAGE, false);
                y += 1;
            }
        }
    }
    // everyone else, a line each: as many as there is height for, the picked one always among them
    let mut rest: Vec<usize> = board::listed(b, f.focus).into_iter().filter(|q| q.1.is_none()).map(|q| q.0).collect();
    let all = y + 2 + rest.len() as u16 + pick + 1 < bot;
    // (under twenty rows the machine and today make way for them)
    let foot = if h >= 20 { 4 } else { 0 };
    let room = if all { rest.len() } else { (bot + (bot < h) as u16).saturating_sub(y + 3 + pick + foot) as usize };
    let lines = w >= 40 && !rest.is_empty() && room >= 1;
    let hid = if lines { rest.len().saturating_sub(room) } else { 0 };
    if hid > 0 {
        let at = rest.iter().position(|&i| f.sel == Some(i)).unwrap_or(0);
        rest.rotate_left((at + 1).saturating_sub(room));
        rest.truncate(room);
    }
    if lines {
        y += 1;
        label(p, y, "AGENTS", SEC);
        y += 1;
        for &i in &rest {
            agent_line(p, f, i, y, w);
            hits.push((Rect { x: p.area.x, y: p.area.y + y, width: w, height: 1 }, i));
            y += 1;
        }
        if hid > 0 {
            p.put_bg(6, y, &format!("+{hid} more · ↑↓"), DIM, PAGE, false);
            y += 1;
        }
    }
    // QUIET
    let q = quiet(b);
    if !lines && !q.is_empty() && y + 1 + tail < bot {
        y += 1;
        label(p, y, "QUIET", PROB_T);
        let mut x = LX;
        for (s, c) in q {
            let n = s.chars().count() as u16;
            if x > LX && x + n + 3 > w {
                if y + 1 + tail >= bot {
                    break;
                }
                y += 1;
                x = LX;
            }
            x = p.put_bg(x, y, &draw::pad(&s, (n as usize).min(w.saturating_sub(x + 1) as usize)), c, PAGE, false) + 3;
        }
        y += 1;
    }
    // AGENTS: a dot per agent, by project; with none, why
    if !lines && y + 1 < bot && b.groups.is_empty() {
        y += 1;
        label(p, y, "AGENTS", SEC);
        p.put_bg(LX, y, &draw::pad(f.quiet, w.saturating_sub(LX + 1) as usize), DIM, PAGE, false);
        y += 1;
    }
    if !lines && y + 1 < bot && !b.groups.is_empty() {
        y += 1;
        label(p, y, "AGENTS", SEC);
        let mut i = 0usize;
        for grp in &b.groups {
            if y >= bot {
                break;
            }
            let near = if f.focus.is_some_and(|p| p != grp.name) { 0.42 } else { 1.0 };
            p.put_bg(LX - 1, y, "▌", mix(PAGE, hues::pair(grp.hue).1, near), PAGE, false);
            p.put_bg(LX, y, &draw::pad(&grp.name, 11), mix(PAGE, DIM, near), PAGE, false);
            let mut x = LX + 12;
            let start = i;
            for _ in 0..grp.n {
                let a = &b.agents[i];
                if x + 4 >= w {
                    let left = grp.n - (i - start);
                    p.put_bg(x, y, &format!("+{left}"), FAINT, PAGE, false);
                    i += left;
                    break;
                }
                let on = draw::lamp_on(a, f.t, f.calm);
                let c = f.lamps.get(i).copied().unwrap_or_else(|| draw::lamp_c(a, f.now));
                let c = f.ink(a, mix(mix(c, PAGE, 0.6), c, on), PAGE);
                let dot = if a.doing == Doing::Nap { "○" } else { "●" };
                let picked = f.sel == Some(i);
                let bg = if picked { mix(PAGE, CHALK, 0.25) } else { PAGE };
                p.put_bg(x, y, dot, c, bg, false);
                hits.push((Rect { x: p.area.x + x, y: p.area.y + y, width: 2, height: 1 }, i));
                x += 2;
                i += 1;
            }
            y += 1;
        }
    }
    // the picked one, in two lines: who and how it is, then what it asks or said last
    if let Some(i) = f.sel
        && y < bot
    {
        let a = &b.agents[i];
        let ((s, c), _) = draw::status(a, f.now);
        let room = (w as usize).saturating_sub(40).max(16);
        let mut x = p.put_bg(1, y, "▸", CHALK, PAGE, true) + 1;
        x = p.put_bg(x, y, draw::pad(&a.name, room).trim_end(), TXT, PAGE, true) + 2;
        x = p.put_bg(x, y, &s, c, PAGE, false) + 2;
        if let Some(c) = a.ctx {
            let cc = if c >= 0.75 { draw::ctx_c(c) } else { SEC };
            x = p.put_bg(x, y, &format!("ctx {:.0}%", c * 100.0), cc, PAGE, false) + 2;
        }
        let mut more = vec![(a.project.clone(), hues::pair(a.hue).1)];
        more.extend(a.cost.filter(|_| f.show_cost).map(|c| (format!("≈{}", board::money(c)), DIM)));
        more.extend(a.branch.clone().map(|b| (b, DIM)));
        for (s, c) in more {
            if x + (s.chars().count() as u16) < w {
                x = p.put_bg(x, y, &s, c, PAGE, false) + 2;
            }
        }
        y += 1;
        let rest = match a.waiting() {
            Some(Wait::Ask) => board::ask_line(a),
            _ => a.last_msg.clone().unwrap_or_default(),
        };
        let keys = if f.copied {
            "y copied"
        } else if super::resume::command(&a.provider, &a.id).is_some() {
            "y copy resume"
        } else {
            ""
        };
        if y < bot {
            let room = (w as usize).saturating_sub(3 + keys.len() + 3);
            p.put_bg(3, y, draw::pad(&rest, room).trim_end(), if a.waiting() == Some(Wait::Ask) { CHALK } else { SEC }, PAGE, false);
            p.put_bg(w.saturating_sub(keys.len() as u16 + 1), y, keys, if f.copied { draw::CLEAR_T } else { FAINT }, PAGE, false);
            y += 1;
        }
    }
    // the machine, then today
    let today = {
        let mut s = if b.top.done > 0 { format!("{} turns done · ", b.top.done) } else { String::new() };
        s.push_str(&format!("{} tokens", fmt_tok(b.top.tokens)));
        if f.show_cost
            && let Some(c) = b.top.cost_today
        {
            s.push_str(&format!(" · ≈{}", board::money(c)));
            if let Some(ph) = b.top.per_hour {
                s.push_str(&format!(" · ≈{}/h", board::money(ph)));
            }
        }
        s
    };
    if y + 2 <= bot && !f.machine.is_empty() {
        y += 1;
        label(p, y, "MACHINE", SEC);
        p.put_bg(LX, y, &draw::pad(f.machine, w.saturating_sub(LX + 1) as usize), TXT, PAGE, false);
        y += 1;
    }
    if y < bot {
        if f.machine.is_empty() {
            y += 1;
        }
        if y < bot {
            label(p, y, "TODAY", SEC);
            p.put_bg(LX, y, &draw::pad(&today, w.saturating_sub(LX + 1) as usize), TXT, PAGE, false);
        }
    }
    if bot < h && y < h - 1 {
        let s = if f.graphics { "rooms from 80x14, 51x24 or 40x33" } else { "make the window bigger for the board (120x38 or more)" };
        p.put_bg(1, h - 1, &draw::pad(s, w.saturating_sub(2) as usize), FAINT, PAGE, false);
    }
    hits
}

/// Someone who isn't waiting, on one line: its project's mark, its lamp, what it is on, what it is
/// at and for how long, its context.
fn agent_line(p: &mut Pen, f: &Text, i: usize, y: u16, w: u16) {
    let a = &f.b.agents[i];
    let bg = if f.sel == Some(i) { mix(PAGE, CHALK, 0.10) } else { PAGE };
    let quiet = matches!(a.doing, Doing::Idle | Doing::Nap) && a.prob == Prob::None;
    let lamp = f.lamps.get(i).copied().unwrap_or_else(|| draw::lamp_c(a, f.now));
    let c = draw::status(a, f.now).0.1;
    let [hue, lamp, tc, dc, fc, c] = [hues::pair(a.hue).1, lamp, if quiet { DIM } else { SEC }, DIM, FAINT, c].map(|c| f.ink(a, c, bg));
    p.put_bg(0, y, &" ".repeat(w as usize), TXT, bg, false);
    p.put_bg(1, y, "▌", hue, bg, false);
    p.put_bg(4, y, "•", lamp, bg, false);
    let (nw, pw) = if w >= 96 { (44usize, 13usize) } else { ((w as usize).saturating_sub(35).clamp(9, 28), 0) };
    let mut x = p.put_bg(6, y, &draw::pad(&draw::terse(&a.name), nw), tc, bg, false) + 1;
    if pw > 0 {
        x = p.put_bg(x, y, &draw::pad(&a.project, pw), dc, bg, false) + 1;
    }
    let ages = board::age(board::now_for(a, f.now));
    let room = w.saturating_sub(x + 9 + ages.chars().count() as u16).min(16);
    p.put_bg(x, y, &draw::pad(&board::now_at(a), room as usize), c, bg, false);
    p.put_bg(w - 8 - ages.chars().count() as u16, y, &ages, fc, bg, false);
    if let Some(q) = a.ctx {
        let s = format!("{:.0}%", q * 100.0);
        p.put_bg(w - 1 - s.len() as u16, y, &s, f.ink(a, if q >= 0.75 { draw::ctx_c(q) } else { FAINT }, bg), bg, false);
    }
}

fn fmt_tok(v: u64) -> String {
    if v >= 1_000_000 {
        format!("{:.1}M", v as f64 / 1e6)
    } else if v >= 1_000 {
        format!("{:.0}k", v as f64 / 1e3)
    } else {
        v.to_string()
    }
}
