//! Below 120×40: the board's answers as plain text. Who needs you (numbered, with the ask), the
//! quiet problems, everyone as a dot per agent by project, the machine and today's spend.

use super::board::{self, Board, Doing, Prob, Wait};
use super::draw::{self, AMBER, CHALK, CRASH_T, DIM, FAINT, LIMIT_T, PAGE, PROB_T, SEC, TXT, age_c};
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
    draw::top_line(p, &f.b.top, f.show_cost, 0, w);
    let bot = h.saturating_sub(if h >= 14 { 1 } else { 0 });
    let b = f.b;
    let mut y = 2u16.min(bot);
    let label = |p: &mut Pen, y: u16, s: &str, c: Rgb| {
        p.put_bg(1, y, s, c, PAGE, true);
    };
    // what must fit under the tickets: the agents (a row a project) and the focus line
    let tail = b.groups.len() as u16 + 1 + if f.sel.is_some() { 1 } else { 0 };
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
            let (nw, pw) = if w >= 70 { (14usize, 11usize) } else { (12, 0) };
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
                let mut x = p.put_bg(2, y, &format!("{}", n + 1), ac, bg, true) + 1;
                x = p.put_bg(x, y, g, ac, bg, true) + 1;
                x = p.put_bg(x, y, &draw::pad(&a.name, nw), TXT, bg, false) + 1;
                if pw > 0 {
                    x = p.put_bg(x, y, &draw::pad(&a.project, pw), DIM, bg, false) + 1;
                }
                let ages = board::age(age);
                let aw = w.saturating_sub(x + ages.chars().count() as u16 + 2) as usize;
                p.put_bg(x, y, &draw::pad(&line, aw), if ask { CHALK } else { SEC }, bg, false);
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
    // QUIET
    let q = quiet(b);
    if !q.is_empty() && y + 1 + tail < bot {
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
    // AGENTS: a dot per agent, by project
    if y + 1 < bot && !b.groups.is_empty() {
        y += 1;
        label(p, y, "AGENTS", SEC);
        let mut i = 0usize;
        for grp in &b.groups {
            if y >= bot {
                break;
            }
            p.put_bg(LX, y, &draw::pad(&grp.name, 11), DIM, PAGE, false);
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
                let c = mix(mix(c, PAGE, 0.6), c, on);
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
    // the picked one, in a line
    if let Some(i) = f.sel
        && y < bot
    {
        let a = &b.agents[i];
        let ((s, c), _) = draw::status(a, f.now);
        let mut x = p.put_bg(1, y, "▸", CHALK, PAGE, true) + 1;
        x = p.put_bg(x, y, &a.name, TXT, PAGE, true) + 2;
        x = p.put_bg(x, y, &a.project, DIM, PAGE, false) + 2;
        x = p.put_bg(x, y, &s, c, PAGE, false) + 2;
        if let Some(c) = a.ctx {
            let cc = if c >= 0.75 { draw::ctx_c(c) } else { SEC };
            x = p.put_bg(x, y, &format!("ctx {:.0}%", c * 100.0), cc, PAGE, false) + 2;
        }
        let rest = if a.waiting() == Some(Wait::Ask) { board::ask_line(a) } else { a.last_msg.clone().unwrap_or_default() };
        if !rest.is_empty() && x + 4 < w {
            p.put_bg(x, y, &draw::pad(&rest, (w - x - 1) as usize), SEC, PAGE, false);
        }
        y += 1;
    }
    // the machine, then today
    let today = {
        let mut s = format!("{} tokens", fmt_tok(b.top.tokens));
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
    if bot < h {
        p.put_bg(1, h - 1, &draw::pad("make the window bigger for the Rootworks (120x40 or more)", w.saturating_sub(2) as usize), FAINT, PAGE, false);
    }
    hits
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
