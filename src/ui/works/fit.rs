//! Prototype (off unless `ROOTOP_CAB=fit` or `big`): a cabinet that fits what it holds.
//!
//! The board ends on a tier's ceiling, never part-way down a room. With few agents it is short
//! and the rooms carry on under it; as agents arrive it takes another tier. Its drawers are as
//! roomy as the place allows: one wide column (whole names, two to four lines) while that fits,
//! then columns of two-line drawers, then one-line ones. What is left over is one closed
//! cupboard, not rows of empty drawers.

use super::board::Board;
use super::layout::{self, Geo, Mode, Place};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cab {
    /// as it is today
    Now,
    /// short, the rooms carry on under it
    Fit,
    /// today's place, bigger drawers
    Big,
    /// rooms everywhere, a slim list in the sky (`rooms`)
    List,
    /// rooms everywhere, names by the workers (`rooms`)
    Tags,
}

pub fn cab() -> Cab {
    static C: std::sync::OnceLock<Cab> = std::sync::OnceLock::new();
    *C.get_or_init(|| match std::env::var("ROOTOP_CAB").as_deref() {
        Ok("fit") => Cab::Fit,
        Ok("big") => Cab::Big,
        Ok("list") => Cab::List,
        Ok("tags") => Cab::Tags,
        _ => Cab::Now,
    })
}

/// Tickets shown before "+N more".
const RAIL_MAX: usize = 5;
/// A wide drawer's narrowest, in cells.
const WIDE: u16 = 42;

/// The board for these agents: `stages` are the heights it may take (how many tiers it
/// uncovers, rows), shortest first; the last one is today's. `grow`: the most lines a wide
/// drawer takes.
pub fn plan(w: u16, stages: &[(u8, u16)], full: bool, grow: u16, b: &Board) -> (u8, Geo, Place) {
    let n = b.agents.len() as u16;
    let rail_rows = b.tickets.len().clamp(1, RAIL_MAX) as u16;
    let long = b.tickets.iter().map(|&i| super::draw::terse(&b.agents[i].name).chars().count()).max().unwrap_or(0) as u16;
    let (bar_y, rail_y) = (0, 1);
    let cab_y = rail_y + rail_rows + 1;
    let cut = |ncols: u16| {
        let cw = ((w - 1) / ncols).max(1);
        ((0..ncols).map(|c| 1 + c * cw).collect::<Vec<u16>>(), cw)
    };
    let geo = |h: u16, mode: Mode, dh: u16, ncols: u16, wide: bool| {
        let (cols, cw) = cut(ncols);
        Geo {
            mode,
            w,
            h,
            bar_y,
            rail_y,
            rail_rows,
            cab_y,
            cab_bot: h,
            cols,
            cw,
            dh,
            name_w: long.clamp(8, (w.saturating_sub(14) / 2).max(8)),
            proj_w: 0,
            wide,
            fit: true,
            th: 1,
        }
    };
    for &(open, h) in stages {
        let room = h.saturating_sub(cab_y);
        if n == 0 {
            let g = geo(h, Mode::Full, 2, 1, true);
            let doors = Some((1, cab_y, g.cw - 1, room));
            return (open, g, Place { doors, ..Default::default() });
        }
        // one wide column (two or three in a very wide window)
        let nc = (w / WIDE).clamp(1, 3);
        let per = n.div_ceil(nc);
        if per * 2 <= room {
            let mut g = geo(h, Mode::Full, (room / per).min(grow), nc, true);
            // a row to spare for each ticket: the whole name, then the whole ask under it
            let nt = b.tickets.len() as u16;
            if (1..=RAIL_MAX as u16).contains(&nt) && per * 2 + nt <= room {
                g.th = 2;
                g.rail_rows *= 2;
                g.cab_y = rail_y + g.rail_rows + 1;
                g.dh = ((h - g.cab_y) / per).min(grow);
            }
            let cab_y = g.cab_y;
            let mut pl = Place { drawers: (0..n).map(|i| Some((g.cols[(i / per) as usize], cab_y + (i % per) * g.dh))).collect(), ..Default::default() };
            let ends: Vec<u16> = (0..nc).map(|c| cab_y + n.saturating_sub(c * per).min(per) * g.dh).collect();
            shut(&g, &mut pl, &ends);
            return (open, g, pl);
        }
        // columns of two-line drawers, then of one-line ones (those only when the board has
        // nowhere left to grow)
        let nc = (w.saturating_sub(1) / 22).clamp(2, 6);
        for (mode, dh) in [(Mode::Full, 2), (Mode::Mid, 1)] {
            if dh == 1 && open > 0 {
                continue;
            }
            let g = geo(h, mode, dh, nc, false);
            let mut pl = layout::place(&g, b);
            if pl.more.is_none() {
                // the shortest columns that hold them all: even ones, and one space left under them
                for bot in cab_y + 1 + dh..h {
                    let p = layout::place(&Geo { cab_bot: bot, ..g.clone() }, b);
                    if p.more.is_none() && p.drawers.iter().all(|d| d.is_some()) {
                        pl = p;
                        break;
                    }
                }
                pl.spare.clear();
                let ends: Vec<u16> = g
                    .cols
                    .iter()
                    .map(|&cx| {
                        let d = pl.drawers.iter().flatten().filter(|d| d.0 == cx).map(|d| d.1 + g.dh).max().unwrap_or(cab_y);
                        d.max(pl.heads.iter().filter(|h| h.0 == cx).map(|h| h.1 + 1).max().unwrap_or(cab_y))
                    })
                    .collect();
                shut(&g, &mut pl, &ends);
                return (open, g, pl);
            }
        }
    }
    let (_, h) = *stages.last().unwrap();
    let (g, pl) = layout::fit_scene(w, h, full, b);
    (0, g, pl)
}

/// What is left under the drawers: one cupboard across the board when it is three rows or more;
/// beside a longer column, spare drawers.
fn shut(g: &Geo, pl: &mut Place, ends: &[u16]) {
    let end = ends.iter().copied().max().unwrap_or(g.cab_y);
    let doors = g.cab_bot.saturating_sub(end) >= 3;
    let to = if doors { end } else { g.cab_bot };
    for (&x, &e) in g.cols.iter().zip(ends) {
        let dh = g.dh.min(2);
        let mut y = e;
        while y + dh <= to {
            pl.spare.push((x, y));
            y += dh;
        }
    }
    if doors {
        let last = g.cols.last().unwrap() + g.cw - 1;
        pl.doors = Some((g.cols[0], end, last - g.cols[0], g.cab_bot - end));
    }
}
