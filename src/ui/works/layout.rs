//! Where the board's parts go. Depends on the size only (never on the data), except for which
//! drawer lands in which slot: the rail keeps its rows, the cabinet its columns, so nothing
//! jumps when someone starts or stops waiting.

use super::board::Board;

/// How much the board shows at a size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// two-row drawers (name, then what it does and the context)
    Full,
    /// one-line drawers (the tag that matters most on the right)
    Mid,
    /// below 120×40: the same answers as plain text
    Text,
}

/// The mode for a body area of `w`×`h` cells (the window less the header and footer).
pub fn mode(w: u16, h: u16) -> Mode {
    if w >= 180 && h >= 50 {
        Mode::Full
    } else if w >= 120 && h >= 38 {
        Mode::Mid
    } else {
        Mode::Text
    }
}

/// The board's geometry, in cells relative to its area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Geo {
    pub mode: Mode,
    pub w: u16,
    pub h: u16,
    /// the brass rail's row (tickets hang below it)
    pub bar_y: u16,
    pub rail_y: u16,
    pub rail_rows: u16,
    /// the cabinet: from `cab_y` to `cab_bot` (exclusive)
    pub cab_y: u16,
    pub cab_bot: u16,
    /// each cabinet column's left edge; drawers are `cw - 1` wide (a cell between columns)
    pub cols: Vec<u16>,
    pub cw: u16,
    /// rows per drawer
    pub dh: u16,
    /// the rail's name and project columns (0 = no project column)
    pub name_w: u16,
    pub proj_w: u16,
    /// one wide column: a drawer says its project itself (no headers)
    pub wide: bool,
    /// the board that fits what it holds (`fit`)
    pub fit: bool,
    /// rows a ticket takes (2: the whole name, then the whole ask)
    pub th: u16,
}

pub fn geo(w: u16, h: u16, mode: Mode) -> Geo {
    let (rail_rows, cw_min, dh, name_w) = match mode {
        Mode::Full => (if h >= 50 { 6 } else { 4 }, 26u16, 2u16, 20u16),
        _ => (4, 24, 1, 16),
    };
    let proj_w = if w >= 100 { 12 } else { 0 };
    let bar_y = 1;
    let rail_y = bar_y + 1;
    let cab_y = (rail_y + rail_rows + 1).min(h);
    let ncols = (w.saturating_sub(1) / cw_min).max(1);
    let cw = (w.saturating_sub(1) / ncols).max(1);
    let cols = (0..ncols).map(|c| 1 + c * cw).collect();
    Geo { mode, w, h, bar_y, rail_y, rail_rows, cab_y, cab_bot: h, cols, cw, dh, name_w, proj_w, wide: false, fit: false, th: 1 }
}

/// The board in the Rootworks' vault, as the design draws it: at full size a four-ticket rail
/// over columns of two-row drawers (three in the design's 54 cells), at the smaller size a
/// three-ticket rail over columns of one-line drawers (two in 44). `w`×`h` is the vault (to the window's right edge).
pub fn geo_scene(w: u16, h: u16, full: bool) -> Geo {
    // drawers about as wide as the design's (17 cells two-row, 21 one-line), at least two columns
    let (mode, rail_rows, dw, dh, name_w) = if full { (Mode::Full, 4u16, 17u16, 2u16, 12u16) } else { (Mode::Mid, 3, 22, 1, 10) };
    let ncols = (w.saturating_sub(1) / dw).clamp(2, 6);
    let name_w = name_w + w.saturating_sub(54) / 6;
    let (bar_y, rail_y) = (0, 1);
    let cab_y = (rail_y + rail_rows + 1).min(h);
    let cw = (w.saturating_sub(1) / ncols).max(1);
    let cols = (0..ncols).map(|c| 1 + c * cw).collect();
    Geo { mode, w, h, bar_y, rail_y, rail_rows, cab_y, cab_bot: h, cols, cw, dh, name_w, proj_w: 0, wide: false, fit: false, th: 1 }
}

/// The scene's board for these agents: as `geo_scene`, but when everyone fits in fewer columns
/// than the width allows, fewer and wider ones (longer titles), so no column stands empty.
pub fn fit_scene(w: u16, h: u16, full: bool, b: &Board) -> (Geo, Place) {
    let g = geo_scene(w, h, full);
    let pl = place(&g, b);
    if pl.more.is_some() {
        return (g, pl);
    }
    let used = |g: &Geo, pl: &Place| g.cols.iter().filter(|&&cx| pl.drawers.iter().flatten().any(|d| d.0 == cx) || pl.heads.iter().any(|h| h.0 == cx)).count();
    let mut best = (g, pl);
    loop {
        let n = best.0.cols.len();
        if n <= 2 || used(&best.0, &best.1) == n {
            return best;
        }
        let mut g2 = best.0.clone();
        let cw = (w.saturating_sub(1) / (n as u16 - 1)).max(1);
        g2.name_w += cw.saturating_sub(g2.cw);
        g2.cw = cw;
        g2.cols = (0..n as u16 - 1).map(|c| 1 + c * cw).collect();
        let p2 = place(&g2, b);
        if p2.more.is_some() || p2.drawers.iter().flatten().count() < best.1.drawers.iter().flatten().count() {
            return best;
        }
        best = (g2, p2);
    }
}

/// Which slot each drawer took.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    /// per agent (cabinet order): its drawer's top-left cell, or None when it didn't fit
    pub drawers: Vec<Option<(u16, u16)>>,
    /// project headers: (x, y, group index); a project carried on into the next column repeats it
    pub heads: Vec<(u16, u16, usize)>,
    /// "+N more", where the last drawer would have been
    pub more: Option<(u16, u16, usize)>,
    /// slots with no one in them (drawn as dark spare drawers)
    pub spare: Vec<(u16, u16)>,
    /// a closed cupboard over what is left (x, y, w, h)
    pub doors: Option<(u16, u16, u16, u16)>,
}

/// Lay the cabinet out: projects in order, top to bottom, column by column. Each project starts
/// a column of its own while there are columns for all the rest; after that they pack, and in
/// two-row mode a project that won't fit in what is left of a column starts the next one. When
/// that leaves drawers out, the projects pack tight instead.
pub fn place(g: &Geo, b: &Board) -> Place {
    let tidy = place_with(g, b, true);
    if tidy.more.is_none() {
        return tidy;
    }
    // it doesn't all fit with each project starting a column: pack them tight instead (a project
    // carries on into the next column under its header again) if that shows more
    let tight = place_with(g, b, false);
    if tight.drawers.iter().flatten().count() > tidy.drawers.iter().flatten().count() { tight } else { tidy }
}

fn place_with(g: &Geo, b: &Board, fresh: bool) -> Place {
    let n = b.agents.len();
    let mut out = Place { drawers: vec![None; n], ..Default::default() };
    if g.cab_y + 1 + g.dh > g.cab_bot {
        return out;
    }
    let ncol = g.cols.len();
    let (mut c, mut y) = (0usize, g.cab_y);
    let mut used: Vec<u16> = vec![g.cab_y; ncol];
    let mut i = 0usize;
    let mut full = false;
    'groups: for (gi, grp) in b.groups.iter().enumerate() {
        let need = 1 + grp.n as u16 * g.dh;
        // a project to a column while there are columns enough for the rest of them
        let spread = ncol - 1 - c >= b.groups.len() - gi;
        if fresh && y > g.cab_y && (spread || (g.mode == Mode::Full && y + need > g.cab_bot && c + 1 < ncol)) {
            c += 1;
            y = g.cab_y;
        }
        if y + 1 + g.dh > g.cab_bot {
            if c + 1 < ncol {
                c += 1;
                y = g.cab_y;
            } else {
                full = true;
                break 'groups;
            }
        }
        out.heads.push((g.cols[c], y, gi));
        y += 1;
        for _ in 0..grp.n {
            if y + g.dh > g.cab_bot {
                if c + 1 < ncol {
                    used[c] = y;
                    c += 1;
                    y = g.cab_y;
                    out.heads.push((g.cols[c], y, gi));
                    y += 1;
                } else {
                    full = true;
                    break 'groups;
                }
            }
            out.drawers[i] = Some((g.cols[c], y));
            y += g.dh;
            i += 1;
        }
        used[c] = y;
    }
    used[c] = y;
    let hidden = if full { n - i } else { 0 };
    if hidden > 0 {
        // the last slot says how many more there are
        if let Some(k) = (0..i).rev().find(|&k| out.drawers[k].is_some()) {
            let (x, yy) = out.drawers[k].take().unwrap();
            out.more = Some((x, yy, hidden + 1));
        }
    }
    for (ci, &x) in g.cols.iter().enumerate() {
        let mut yy = if ci <= c { used[ci] } else { g.cab_y };
        if out.more.is_some_and(|m| m.0 == x) {
            yy = yy.max(out.more.unwrap().1 + g.dh);
        }
        while yy + g.dh <= g.cab_bot {
            out.spare.push((x, yy));
            yy += g.dh;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::board::{Board, Group};
    use super::*;

    fn board(groups: &[usize]) -> Board {
        let mut b = Board::default();
        for (k, &n) in groups.iter().enumerate() {
            b.groups.push(Group { name: format!("p{k}"), n, waiting: 0, cost: None });
            for _ in 0..n {
                b.agents.push(super::super::board::Agent {
                    id: format!("{k}-{}", b.agents.len()),
                    provider: "claude".into(),
                    project: format!("p{k}"),
                    model: String::new(),
                    name: String::new(),
                    doing: super::super::board::Doing::Idle,
                    act: Default::default(),
                    since: 0.0,
                    ctx: None,
                    cost: None,
                    first: 0.0,
                    ask: None,
                    branch: None,
                    last_msg: None,
                    prob: super::super::board::Prob::None,
                });
            }
        }
        b
    }

    #[test]
    fn modes_follow_the_window() {
        assert_eq!(mode(200, 53), Mode::Full);
        assert_eq!(mode(120, 38), Mode::Mid);
        assert_eq!(mode(80, 22), Mode::Text);
        assert_eq!(mode(119, 50), Mode::Text);
    }

    #[test]
    fn drawers_never_overlap_and_stay_inside() {
        let mut gs: Vec<Geo> = [(200u16, 53u16), (120, 38), (150, 45), (300, 88), (121, 38)].iter().map(|&(w, h)| geo(w, h, mode(w, h))).collect();
        gs.extend([geo_scene(54, 32, true), geo_scene(44, 20, false), geo_scene(64, 40, true)]);
        for g in gs {
            let (w, h) = (g.w, g.h);
            for groups in [vec![10, 8, 7, 5], vec![30], vec![1, 1, 1, 1, 1, 1, 1, 1, 1, 1], vec![200, 3], vec![]] {
                let b = board(&groups);
                let p = place(&g, &b);
                let mut cells = std::collections::HashSet::new();
                let mut claim = |x: u16, y: u16, rows: u16, what: &str| {
                    assert!(x + g.cw - 1 <= w && y + rows <= g.cab_bot && y >= g.cab_y, "{what} at {x},{y} outside {w}x{h}");
                    for r in 0..rows {
                        assert!(cells.insert((x, y + r)), "{what} at {x},{} taken twice ({w}x{h} {groups:?})", y + r);
                    }
                };
                for d in p.drawers.iter().flatten() {
                    claim(d.0, d.1, g.dh, "drawer");
                }
                for h in &p.heads {
                    claim(h.0, h.1, 1, "head");
                }
                if let Some(m) = p.more {
                    claim(m.0, m.1, g.dh, "more");
                    assert_eq!(m.2, p.drawers.iter().filter(|d| d.is_none()).count(), "+N counts every hidden drawer");
                } else {
                    assert!(p.drawers.iter().all(|d| d.is_some()), "all shown when nothing is hidden");
                }
                for s in &p.spare {
                    claim(s.0, s.1, g.dh, "spare");
                }
            }
        }
    }

    #[test]
    fn a_project_starts_a_fresh_column_when_it_fits_there() {
        let g = geo(200, 53, Mode::Full);
        // the cabinet holds (53 - 9 - 1) / 2 = 21 drawers a column under its header
        let b = board(&[15, 10]);
        let p = place(&g, &b);
        assert_eq!(p.drawers[15].unwrap().0, g.cols[1], "the second project moves whole to column 2");
        assert_eq!(p.heads.len(), 2);
        // more projects than columns: they pack, and a short one stays under the one before
        let b = board(&[3; 12]);
        let p = place(&g, &b);
        assert_eq!(p.drawers[3].unwrap().0, g.cols[0], "packed");
    }
}
