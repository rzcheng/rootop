// ================================================================ ROUND 5: the ticket rail and the seed cabinet
// The right column is the board: the rail (who needs you, sorted) over the cabinet (everyone, never re-sorted).
const SAP: [Rgb; 3] = [hx(0x2f6a4a), hx(0x4f9a6a), hx(0x9ad8a8)];
const CTX_HI: Rgb = hx(0xd8c060);
const CTX_FULL: Rgb = hx(0xe07a68);
const PROB_T: Rgb = hx(0x9a948a);
const CRASH_T: Rgb = hx(0xb08a88);
const LIMIT_T: Rgb = hx(0x8aa0c0);
const COMP_T: Rgb = hx(0xb0a0d8);
/// the porch's order: asking first, then finished; oldest first within each
fn tickets(cx: &Cx) -> Vec<usize> {
    // (every one waiting counts, drawn or not: a line longer than the porch's places waits
    // beyond them, counted)
    let mut v: Vec<usize> = (0..cx.ags.len()).filter(|&i| cx.ats[i].act == Act::Wait).collect();
    v.sort_by(|&a, &b| (cx.ags[a].wk != Wk::Ask).cmp(&(cx.ags[b].wk != Wk::Ask)).then(cx.wait_age(b).total_cmp(&cx.wait_age(a))));
    v
}
fn verb(ac: Ac) -> &'static str { match ac { Ac::Write => "write", Ac::Read => "read", Ac::Think => "think", Ac::Run => "run", Ac::Web => "web", Ac::Deleg => "helpers", Ac::None => "work" } }
fn pad(s: &str, n: usize) -> String { let c = s.chars().count(); if c > n { let mut t: String = s.chars().take(n - 1).collect(); t.push('…'); t } else { format!("{s}{}", " ".repeat(n - c)) } }
/// the rail's place and the cabinet's columns (std px)
struct Board { x0: i32, x1: i32, rail: Vec<i32>, top: i32, bot: i32, cols: Vec<i32>, cw: i32, dh: i32, name_w: usize }
fn board(rw: &Rw) -> Board {
    let (x0, y0, x1, y1) = rw.vault;
    if rw.z == Sz4::Full { Board { x0: x0 + 2, x1: x1 - 2, rail: vec![y0 + 4, y0 + 8, y0 + 12, y0 + 16], top: y0 + 24, bot: y1 - 1, cols: vec![x0 + 2, x0 + 38, x0 + 74], cw: 34, dh: 8, name_w: 12 } }
    else { Board { x0: x0 + 2, x1: x1 - 2, rail: vec![y0 + 2, y0 + 6, y0 + 10], top: y0 + 14, bot: y1 - 1, cols: vec![x0 + 2, x0 + 46], cw: 42, dh: 4, name_w: 10 } }
}
/// where each drawer goes: projects in roster order, a whole project to a column when it fits
fn drawers(b: &Board, ags: &[Ag]) -> (Vec<(i32, i32)>, Vec<(i32, i32, &'static str)>) {
    let mut out = vec![]; let mut heads = vec![]; let (mut c, mut y) = (0usize, b.top); let mut i = 0;
    while i < ags.len() { let p = ags[i].s.project; let n = ags[i..].iter().take_while(|a| a.s.project == p).count() as i32;
        let need = 4 + n * b.dh; if b.dh > 4 && y > b.top && y + need > b.bot && c + 1 < b.cols.len() { c += 1; y = b.top; }
        if y + 4 + b.dh > b.bot { if c + 1 < b.cols.len() { c += 1; y = b.top; } else { while out.len() < ags.len() { out.push((b.cols[c], 10_000)); } break; } }
        heads.push((b.cols[c], y, p)); y += 4;
        for _ in 0..n { if y + b.dh > b.bot { if c + 1 < b.cols.len() { c += 1; y = b.top; if b.dh <= 4 { heads.push((b.cols[c], y, p)); y += 4; } } else { out.push((b.cols[c], 10_000)); i += 1; continue; } } out.push((b.cols[c], y)); y += b.dh; i += 1; }
        y += 0; }
    (out, heads)
}
impl Sc {
    fn rw_board(&mut self, cx: &Cx) {
        let b = board(cx.rw); let t = self.t;
        // ---- the rail: a brass bar, tickets hanging on clips
        let ry = b.rail[0] - 3; self.r(b.x0, ry, b.x1, ry + 1, OLD_BRASS[1]); self.r(b.x0, ry + 1, b.x1, ry + 2, OLD_BRASS[3]);
        let tk = tickets(cx); let nrow = b.rail.len();
        let show = if tk.len() > nrow { nrow - 1 } else { tk.len() };
        for (j, &i) in tk.iter().take(show).enumerate() { let y = b.rail[j]; let ag = &cx.ags[i]; let age = cx.wait_age(i); let ac = age_c(age);
            // a fresh ticket swings in on its clip, then hangs still
            let since = cx.ats[i].since; let sw = if since < 1.2 { ((since * 9.0).sin() * (1.0 - since / 1.2) * 2.0) as i32 } else { 0 };
            self.r(b.x0, y, b.x1, y + 4, hx(0x17130e)); self.r(b.x0, y, b.x1, y + 1, hx(0x241c14));
            self.r(b.x0, y, b.x0 + 1, y + 4, ac); self.r(b.x0 + 5 + sw, ry + 2, b.x0 + 6 + sw, y, OLD_BRASS[2]);
            let ask = ag.wk == Wk::Ask; let line = line_of(i, ag); let fail = line.contains('✗');
            self.tb(b.x0 + 2, y, &format!("{}", j + 1), ac, 0.0);
            self.tb(b.x0 + 6, y, if ask { "?" } else if fail { "✗" } else { "✉" }, ac, 0.0);
            let nw = b.name_w; let txt_w = ((b.x1 - b.x0) / 2) as usize; let aw = txt_w.saturating_sub(5 + nw + 1 + 5);
            self.tp(b.x0 + 10, y, &pad(ag.name, nw), TXT, 0.0);
            self.tp(b.x0 + 10 + 2 * (nw as i32 + 1), y, &pad(line, aw), if ask { CHALK } else { SEC }, 0.0);
            let a = age_s(age); self.tp(b.x1 - 2 * a.chars().count() as i32 - 2, y, &a, ac, 0.0); }
        if tk.len() > nrow { let y = b.rail[nrow - 1]; let rest = tk.len() - show; let old = tk[show..].iter().map(|&i| cx.wait_age(i)).fold(0.0, f64::max);
            self.r(b.x0, y, b.x1, y + 4, hx(0x17130e)); self.tp(b.x0 + 4, y, &format!("+{rest} more · oldest {}", age_s(old)), age_c(old), 0.0); }
        if tk.is_empty() { let y = b.rail[0]; self.r(b.x0, y, b.x1, y + 4, hx(0x121510)); self.tp(b.x0 + 4, y, "● all clear · no one waits", hx(0x7ab070), 0.0); }
        let _ = t;
        // ---- the cabinet
        let (ds, heads) = drawers(&b, cx.ags);
        // the carcass: root-wood behind every column, full height, so empty places read as empty drawers
        for &c in &b.cols { self.r(c - 1, b.top - 1, c + b.cw + 1, b.bot + 1, hx(0x1a120c)); }
        let used: std::collections::HashSet<(i32, i32)> = ds.iter().cloned().collect();
        for &c in &b.cols { let mut y = b.top; while y + b.dh <= b.bot { if !used.contains(&(c, y)) && !heads.iter().any(|h| h.0 == c && h.1 == y) { self.rw_drawer_empty(c, y, b.cw, b.dh); } y += 4; } }
        for (c, y, p) in &heads { let n = cx.ags.iter().filter(|a| a.s.project == *p).count(); let w = cx.ags.iter().enumerate().filter(|(i, a)| a.s.project == *p && cx.ats[*i].act == Act::Wait).count();
            self.r(*c, *y, c + b.cw, y + 4, hx(0x2a2014)); self.r(*c, y + 3, c + b.cw, y + 4, OLD_BRASS[3]);
            let s = format!("{p} {n}"); self.tb(*c + 2, *y, &s, SEC, 0.0); if w > 0 { self.tb(*c + 2 + 2 * (s.chars().count() as i32 + 1), *y, &format!("●{w}"), AMBER, 0.0); } }
        let tk_of = |i: usize| tk.iter().position(|&j| j == i);
        let mut hidden = 0; let mut last = (b.cols[0], b.top);
        for (i, ag) in cx.ags.iter().enumerate() { let (x, y) = ds[i]; if y + b.dh > b.bot + 1 { hidden += 1; continue; } last = (x, y); self.rw_drawer(cx, &b, x, y, i, ag, tk_of(i)); }
        if hidden > 0 { let (x, y) = last; let y = y + b.dh; if y + 4 <= b.bot + 1 { self.r(x, y, x + b.cw, y + 4, hx(0x1f160f)); self.tp(x + 2, y, &format!("+{hidden} more"), DIM_T, 0.0); } }
    }
    fn rw_drawer_empty(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let h = if h > 4 { h } else { 4 }; let _ = h;
        self.r(x, y, x + w, y + 4, hx(0x1f160f)); self.r(x, y, x + w, y + 1, hx(0x2a1f15));
        self.r(x + w / 2 - 2, y + 2, x + w / 2 + 2, y + 3, hx(0x3a2c1c));
    }
    fn rw_drawer(&mut self, cx: &Cx, b: &Board, x: i32, y: i32, i: usize, ag: &Ag, tk: Option<usize>) {
        let t = self.t; let a = &cx.ats[i]; let st = a.act; let h = b.dh; let w = b.cw;
        let f = ag.s.ctx.unwrap_or(ag.s.fill).clamp(0.0, 1.0);
        let wait = st == Act::Wait && a.st != St::Out; let age = if wait { cx.wait_age(i) } else { 0.0 };
        let gone = st == Act::Empty; let crash = matches!(ag.prob, Prob::Crash(_));
        // the drawer front: root-wood, a lighter top lip
        let face = if wait { mix(hx(0x2e2116), age_c(age), 0.16) } else { hx(0x261b12) };
        self.r(x, y, x + w, y + h, face); self.r(x, y, x + w, y + 1, mix(face, hx(0xffe8c0), 0.10)); self.r(x, y + h - 1, x + w, y + h, mix(face, INK, 0.35));
        // the vial: cork, glass, sap at its context level
        let (vx, vt, vb) = (x + 1, y + 1, y + h - 1); let vh = vb - vt - 1;
        self.r(vx, vt + 1, vx + 4, vb, hx(0x0f1412)); self.r(vx, vt, vx + 4, vt + 1, WOOD[2]);
        let lv = ((f * vh as f32).round() as i32).clamp(0, vh);
        let sap = |yy: i32| -> Rgb { if f >= 0.9 && yy == vb - lv { CTX_FULL } else if f >= 0.75 { if yy == vb - lv { mix(CTX_HI, WHITE, 0.3) } else { CTX_HI } } else if yy == vb - lv { SAP[2] } else { SAP[1] } };
        for yy in vb - lv..vb { self.r(vx + 1, yy, vx + 3, yy + 1, mix(sap(yy), INK, if gone || st == Act::Nap { 0.55 } else { 0.0 })); }
        self.r(vx, vt + 1, vx + 1, vb, GLASS_MID); self.r(vx + 3, vt + 1, vx + 4, vb, GLASS_DARK);
        if self.k == 2 { self.cv.set(vx * 2 + 2, (vt + 1) * 2 + 1, GLASS_LIT); }
        // working: a bubble rises through the sap
        if st == Act::Work && lv > 2 && !matches!(ag.prob, Prob::Stall(_)) { let u = ((t * 0.7 + i as f64 * 0.37).fract()) as f32; let yy = vb as f32 - 1.0 - u * (lv - 1) as f32; self.pa1(vx + 1 + (i % 2) as i32, yy as i32, SAP[2], 0.9); }
        if crash { for k in 0..3 { self.p1(vx + 1 + k % 2, vt + 2 + k * 2, hx(0xd8d0c8)); } }
        if ag.prob == Prob::Compact { let ph = ((t * 1.5).fract() * 4.0) as i32; let sw = [(1, 0), (2, 1), (1, 2), (0, 1)]; let (dx, dy) = sw[ph as usize % 4]; self.p1(vx + 1 + dx.min(1), vt + 1 + dy, COMP_T); }
        // the lamp, beside the cork: the state, faded over 0.4 s
        let lamp = |st: Act| -> Rgb { match st { Act::Wait => age_c(age), Act::Work => if matches!(ag.prob, Prob::Stall(_)) { hx(0x6a7060) } else { hx(0x5aa85a) }, Act::Nap | Act::Empty => hx(0x2a2a2a), _ => hx(0x4a6a9a) } };
        let u = (a.since / 0.4).clamp(0.0, 1.0) as f32; let lc = if u < 1.0 && cx.prev_act(i) != st { mix(lamp(cx.prev_act(i)), lamp(st), u) } else { lamp(st) };
        let blink = if wait && ag.wk == Wk::Ask { if (t * 2.0).fract() < 0.55 { 1.0 } else { 0.35 } } else if wait { 0.75 + 0.25 * (t * 1.4).sin() as f32 } else { 1.0 };
        self.r(x + 5, y + 1, x + 7, y + 3, mix(mix(lc, INK, 0.6), lc, blink)); if wait { self.glow(x as f32 + 6.0, y as f32 + 2.0, 5.0, lc, 0.3 * blink); }
        // stalled: a cobweb in the corner
        if matches!(ag.prob, Prob::Stall(_)) { for k in 0..3 { self.p1(x + w - 1 - k, y + k, hx(0x8a8a84)); } self.p1(x + w - 3, y + 1, hx(0x5a5a56)); self.p1(x + w - 2, y + 2, hx(0x5a5a56)); }
        // the words
        let row2 = h >= 8; let tx = x + 8; let tw = ((w - 8) / 2) as usize;
        let nc = if gone && !crash { FAINT } else if wait { TXT } else if st == Act::Nap { DIM_T } else { SEC };
        let (s2, c2): (String, Rgb) = if wait { (format!("{} {}", if ag.wk == Wk::Ask { "asks" } else { "done" }, age_s(age)), age_c(age)) }
            else { match ag.prob { Prob::Stall(m) => (format!("quiet {}m", m as i32), PROB_T), Prob::Crash(m) => (format!("✗ crashed {}m", m as i32), CRASH_T), Prob::Limit(r) => (format!("limit {r}"), LIMIT_T), Prob::Compact => ("↻ compacting".into(), COMP_T),
                Prob::No => match st { Act::Work => (verb(ag.s.ac).into(), hx(0x7aa070)), Act::Nap => ("nap".into(), FAINT), Act::Empty => ("ended".into(), FAINT), _ => ("idle".into(), hx(0x7a90b0)) } } };
        let pc = format!("{:.0}%", f * 100.0); let pcc = if f >= 0.9 { CTX_FULL } else if f >= 0.75 { CTX_HI } else { DIM_T };
        let _ = tk; let ps = pc.chars().count() as i32; let show_pc = f >= 0.75 && ag.prob != Prob::Compact && !gone && tx + 2 * (s2.chars().count() as i32 + 1) <= x + w - 2 * ps;
        if row2 { self.tp(tx, y, &pad(ag.name, tw), nc, 0.0); self.tp(tx, y + 4, &s2, c2, 0.0); if show_pc { self.tp(x + w - 2 * ps, y + 4, &pc, pcc, 0.0); } }
        else { let nw = tw.saturating_sub(6); let s = pad(ag.name, nw); self.tp(tx, y, &s, if wait { c2 } else { nc }, 0.0);
            // one row: the tag that matters most takes the right-hand place
            let (tg, tc): (String, Rgb) = if wait { (age_s(age), c2) } else { match ag.prob { Prob::Stall(m) => (format!("{}m…", m as i32), PROB_T), Prob::Crash(_) => ("✗".into(), CRASH_T), Prob::Limit(_) => ("limit".into(), LIMIT_T), Prob::Compact => ("↻".into(), COMP_T), Prob::No => (pc.clone(), pcc) } };
            let ps = tg.chars().count() as i32; self.tp(x + w - 2 * ps, y, &tg, tc, 0.0); }
    }
}
thread_local! { static FOCUS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) }; }
impl Sc {
    /// the picked agent: its drawer outlined, a leader line to its sprite, brackets round the sprite, a card with the detail
    fn rw_focus(&mut self, cx: &Cx, i: usize) {
        let b = board(cx.rw); let (ds, _) = drawers(&b, cx.ags); let (dx, dy) = ds[i]; let a = cx.ats[i]; let ag = &cx.ags[i]; let lc = hx(0xe8e4d0);
        // the drawer: a bright frame
        self.r(dx - 1, dy - 1, dx + b.cw + 1, dy, lc); self.r(dx - 1, dy + b.dh, dx + b.cw + 1, dy + b.dh + 1, lc); self.r(dx - 1, dy - 1, dx, dy + b.dh + 1, lc); self.r(dx + b.cw, dy - 1, dx + b.cw + 1, dy + b.dh + 1, lc);
        if a.st == St::Out { return; }
        // the sprite: corner brackets
        let (sx, sy) = (a.x as i32, a.y as i32); let (x0, y0, x1, y1) = (sx - 8, sy - 17, sx + 8, sy + 1);
        for (cx0, cy0, ddx, ddy) in [(x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1)] { self.r(cx0.min(cx0 + 3 * ddx), cy0, cx0.max(cx0 + 3 * ddx) + 1, cy0 + 1, lc); self.r(cx0, cy0.min(cy0 + 3 * ddy), cx0 + 1, cy0.max(cy0 + 3 * ddy) + 1, lc); }
        // the leader: from the drawer, along a dotted run, to the bracket (like a radar label's leader)
        let (ax, ay) = ((dx - 2) as f32, (dy + b.dh / 2) as f32); let (bx, by) = ((x1 + 1) as f32, (y0 + 4) as f32); let n = (ax - bx).abs().max((ay - by).abs()) as i32;
        for j in 0..=n { if (j / 2) % 2 == 1 { continue; } let u = j as f32 / n.max(1) as f32; self.p1((ax + (bx - ax) * u).round() as i32, (ay + (by - ay) * u).round() as i32, lc); }
        // the card
        let tier_top = cx.rw.tiers.iter().find(|t| a.y as i32 <= t.1 + 1).map_or(sy - 36, |t| t.0);
        let (cw, ch) = (96, 28); let cxx = ((sx - cw / 2).clamp(4, cx.rw.vault.0 - cw - 6) / 2) * 2; let cyy = if tier_top - ch - 2 > cx.rw.crust + 4 { ((tier_top - ch - 2) / 4) * 4 } else { ((sy + 8) / 4) * 4 };
        // nothing else's words show through the card
        let (c0, c1, r0, r1) = ((cxx - 2).div_euclid(2), (cxx + cw + 2).div_euclid(2), (cyy - 2).div_euclid(4) + self.top, (cyy + ch + 2).div_euclid(4) + self.top);
        self.tx.retain(|t| !(t.y >= r0 && t.y <= r1 && t.x < c1 && t.x + t.s.chars().count() as i32 > c0));
        self.r(cxx - 2, cyy - 2, cxx + cw + 2, cyy + ch + 2, mix(lc, INK, 0.3)); self.r(cxx - 1, cyy - 1, cxx + cw + 1, cyy + ch + 1, hx(0x0e120e));
        let f = ag.s.ctx.unwrap_or(ag.s.fill); let wait = a.act == Act::Wait;
        let st = if wait { format!("{} {}", if ag.wk == Wk::Ask { "asks you" } else { "your turn" }, age_s(cx.wait_age(i))) } else { verb(ag.s.ac).to_string() };
        let mut x = self.pt_px(cxx, cyy, ag.name, TXT); x = self.pt_px(x + 2, cyy, ag.s.project, SEC); self.pt_px(x + 2, cyy, &format!("{} {}", ag.s.agent, ag.s.model), DIM_T);
        let x = self.pt_px(cxx, cyy + 4, "branch", FAINT); let x = self.pt_px(x + 2, cyy + 4, &format!("feat/{}", ag.name), SEC); let x = self.pt_px(x + 4, cyy + 4, "ctx", FAINT); self.pt_px(x + 2, cyy + 4, &format!("{:.0}%", f * 100.0), if f >= 0.9 { CTX_FULL } else if f >= 0.75 { CTX_HI } else { SEC });
        let x = self.pt_px(cxx, cyy + 8, if wait { "asks  " } else { "now   " }, FAINT); self.pt_px(x + 2, cyy + 8, &if wait { line_of(i, ag).to_string() } else { st.clone() }, if wait { age_c(cx.wait_age(i)) } else { SEC });
        let x = self.pt_px(cxx, cyy + 12, "last  ", FAINT); self.pt_px(x + 2, cyy + 12, "\"Switching the list routes to cursors…\"", DIM_T);
        let x = self.pt_px(cxx, cyy + 16, "spend ", FAINT); self.pt_px(x + 2, cyy + 16, &format!("${:.2} today · 38m running", ag.cost), SEC);
        let x = self.pt_px(cxx, cyy + 24, "⏎", SEC); let x = self.pt_px(x + 2, cyy + 24, "attach", FAINT); let x = self.pt_px(x + 4, cyy + 24, "esc", SEC); self.pt_px(x + 2, cyy + 24, "close", FAINT);
    }
}

impl Sc {
    fn rw_vein(&mut self, cx: &Cx) {
        // the sap vein: down the cabinet's side and along to the flask; fixed spacing and speed, only size says how fast
        { let b = board(cx.rw); let vx = if cx.rw.open { cx.rw.gx } else if cx.rw.rooms_x1() > cx.rw.vault.0 { 149 } else { cx.rw.vault.0 }; let (vy0, vy1) = (if cx.rw.open { cx.rw.boil.1 } else if vx == 149 { cx.rw.vault.3 } else { b.top }, cx.rw.boil.1 + 1); let fx = cx.rw.vault.2 - 26;
          self.r(vx - 1, vy0, vx + 2, vy1 + 2, ROOT[0]); self.r(vx, vy0, vx + 1, vy1 + 1, mix(GLASS_IN, INK, 0.3)); self.r(vx - 1, vy1 - 1, fx + 2, vy1 + 2, ROOT[0]); self.r(vx, vy1, fx + 1, vy1 + 1, mix(GLASS_IN, INK, 0.3));
          let rate: f32 = cx.ags.iter().enumerate().filter(|(i, _)| cx.ats[*i].act == Act::Work && cx.ats[*i].st != St::Out).map(|(_, a)| a.s.rate).sum();
          if rate > 0.0 { let sz = bead_sz(rate / 8.0); let (l1, l2) = ((vy1 - vy0) as f64, (fx - vx) as f64); let l = l1 + l2; let mut j = 0.0;
            while j < l { let u = (j + self.t * 9.0).rem_euclid(l); let (px, py) = if u < l1 { (vx as f32 + 0.5, (vy0 as f64 + u) as f32) } else { ((vx as f64 + u - l1) as f32, vy1 as f32 + 0.5) };
              let k = self.k as f32; let r = (0.35 + sz * 0.9) * k * 0.5; let c = mix(hx(0x4a9a7a), hx(0x9ae0bc), sz); for yy in ((py * k) - r - 1.0) as i32..=((py * k) + r + 1.0) as i32 { for xx in ((px * k) - r - 1.0) as i32..=((px * k) + r + 1.0) as i32 { if (xx as f32 + 0.5 - px * k).hypot(yy as f32 + 0.5 - py * k) <= r.max(0.5) { self.cv.set(xx, yy, mix(c, INK, 0.25)); } } }
              j += 8.0; } } }
    }
}
