// ================================================================ the Rootworks — the vault (roster), the machine
fn age_s(a: f64) -> String { if a < 60.0 { format!("{}s", a.max(1.0) as i32) } else if a < 3600.0 { format!("{}m", (a / 60.0) as i32) } else { format!("{}h", (a / 3600.0) as i32) } }
/// a wait warms with age: amber, then orange, then red-orange (0–10 min)
/// the machine's alerts (hot CPU, swapping, memory pressure): rose, cool of the waiting's amber
const ALERT: Rgb = hx(0xe07090);
fn age_c(a: f64) -> Rgb { let u = (a / 600.0).clamp(0.0, 1.0) as f32; if u < 0.5 { mix(AMBER, hx(0xF47A2E), u * 2.0) } else { mix(hx(0xF47A2E), hx(0xF2503A), (u - 0.5) * 2.0) } }
fn liquid(agent: &str) -> [Rgb; 3] { let a = accent(agent); [mix(a, INK, 0.45), a, mix(a, WHITE, 0.35)] }
/// where each jar sits: projects in roster order, each on a new shelf row
fn jar_slots(rw: &Rw, ags: &[Ag]) -> (Vec<(i32, i32)>, Vec<(i32, &'static str, usize)>) {
    let (x0, y0, x1, y1) = rw.vault; let g = vg(rw); let per = ((x1 - x0 - 8) / g.0) as usize; let rows: Vec<i32> = (0..).map(|r| y0 + g.2 + r * g.1).take_while(|b| *b + 6 <= y1).collect();
    let mut out = vec![]; let mut heads = vec![]; let (mut row, mut col) = (0usize, 0usize); let mut last = "";
    for a in ags { if a.s.project != last { if col > 0 && g.3 { row += 1; col = 0; } last = a.s.project; heads.push((row as i32, a.s.project, out.len())); } if col >= per { row += 1; col = 0; }
        let b = *rows.get(row).unwrap_or(&(y1 + 40)); out.push((x0 + 5 + col as i32 * g.0, b)); col += 1; }
    (out, heads)
}
impl Sc {
    fn rw_vault(&mut self, cx: &Cx) {
        let rw = cx.rw; let (x0, y0, x1, y1) = rw.vault; let t = self.t;
        let (slots, heads) = jar_slots(rw, cx.ags); let g = vg(rw); let per = ((x1 - x0 - 8) / g.0) as i32;
        let rows: Vec<i32> = (0..).map(|r| y0 + g.2 + r * g.1).take_while(|b| *b + 6 <= y1).collect();
        // the shelves: roots across the cage, a gutter under each
        for &b in &rows { self.root(&[(x0 as f32 + 1.0, b as f32 + 0.5), ((x0 + x1) as f32 * 0.5, b as f32 + 1.5), (x1 as f32 - 1.0, b as f32 + 0.5)], 2.2, 1.6);
            self.r(x0 + 3, b + 6, x1 - 4, b + 8, ROOT[0]); self.r(x0 + 3, b + 6, x1 - 4, b + 7, mix(ROOT[1], INK, 0.2)); }
        // the collector: down the right side to the flask
        let cxp = x1 - 4; self.r(cxp - 1, rows[0] + 6, cxp + 2, y1 + 4, ROOT[0]); self.r(cxp, rows[0] + 6, cxp + 1, y1 + 4, mix(ROOT[1], INK, 0.2));
        // beads: fixed spacing, fixed speed; only their size says how fast
        let mut total = 0.0f32;
        for (ri, &b) in rows.iter().enumerate() { let rate: f32 = cx.ags.iter().enumerate().filter(|(i, a)| slots[*i].1 == b && cx.ats[*i].act == Act::Work && cx.ats[*i].st != St::Out).map(|(_, a)| a.s.rate).sum(); total += rate;
            if rate > 0.0 { let sz = bead_sz(rate); let lo = slots.iter().enumerate().filter(|(i, s)| s.1 == b && cx.ats[*i].act == Act::Work).map(|(_, s)| s.0).min().unwrap_or(x0);
                let mut x = (lo as f64 + 6.0 + (t * 10.0) % 7.0) as f32; while x < cxp as f32 { self.bead(x, b as f32 + 6.5, sz, true); x += 7.0; } } let _ = ri; }
        if total > 0.0 { let sz = bead_sz(total); let mut y = (rows[0] as f64 + 8.0 + (t * 10.0) % 7.0) as f32; while y < (y1 + 3) as f32 { self.bead(cxp as f32 + 0.5, y, sz, false); y += 7.0; } }
        // the jars
        for (i, a) in cx.ags.iter().enumerate() { let (x, b) = slots[i]; if b > y1 { continue; } self.rw_jar(x, b, a, &cx.ats[i], cx.wait_age(i), i, cx.prev_act(i)); }
        // spare jars: every shelf place nobody holds
        let mut taken: std::collections::HashSet<(i32, i32)> = slots.iter().cloned().collect(); let _ = &mut taken;
        for &b in &rows { for c in 0..per { let x = x0 + 5 + c * g.0; if !taken.contains(&(x, b)) { self.rw_spare(x, b, g.0 - 3); } } }
        // the project names over their rows
        for (row, name, first) in heads { if !g.3 { continue; } let b = rows.get(row as usize).copied().unwrap_or(y1 + 40); if b > y1 { continue; }
            let n = cx.ags.iter().filter(|a| a.s.project == name).count(); let w: usize = cx.ags.iter().enumerate().filter(|(i, a)| a.s.project == name && cx.ats[*i].act == Act::Wait).count();
            let ly = b - 19; let lx = x0 + 4; let s = format!("{name} {n}"); self.tp(lx, ly, &s, SEC, 0.55); if w > 0 { self.tp(lx + 2 * s.chars().count() as i32 + 2, ly, &format!("●{w}"), AMBER, 0.55); } let _ = first; }
    }
    /// one jar: context as its fill (notches at 75 and 90), its state as its lamp
    fn rw_jar(&mut self, x: i32, b: i32, ag: &Ag, a: &At, age: f64, i: usize, prev_act: Act) {
        let t = self.t; let k = self.k; let q = &ag.s; let st = a.act;
        let (top, w) = (b - 12, if rwz_mid() { 5 } else { 7 }); let f = q.ctx.unwrap_or(q.fill).clamp(0.0, 1.0);
        let lq = liquid(q.agent); let nap = st == Act::Nap; let dimq = if nap || st == Act::Empty { 0.55 } else { 0.0 };
        // glass
        self.r(x, top, x + w, b, mix(GLASS_IN, INK, 0.2)); self.r(x, top, x + 1, b, GLASS_MID); self.r(x + w - 1, top, x + w, b, GLASS_DARK); self.r(x, b - 1, x + w, b, GLASS_DARK);
        let lv = (f * 10.0).round() as i32; for y in b - 1 - lv..b - 1 { let c = if y == b - 1 - lv { lq[2] } else if y > b - 4 { lq[0] } else { lq[1] }; self.r(x + 1, y, x + w - 1, y + 1, mix(c, INK, dimq)); }
        if f > 0.9 { self.r(x + 1, b - 1 - lv, x + w - 1, b - lv, hx(0xF2503A)); }
        // the notches: 75 and 90
        for n in [0.75f32, 0.9] { let y = b - 1 - (n * 10.0).round() as i32; self.p1(x + w - 1, y, if f >= n { hx(0xF2A03A) } else { GLASS_LIT }); }
        self.r(x + 1, top + 1, x + 2, top + 4, GLASS_LIT);
        // bubbles while it works
        if st == Act::Work && lv > 2 { for j in 0..2 { let u = ((t * 0.9 + j as f64 * 0.5 + i as f64 * 0.17).fract()) as f32; let y = (b - 2) as f32 - u * (lv - 1) as f32; self.pa1(x + 2 + ((j + i) % 3) as i32, y as i32, lq[2], 0.9); } }
        // the cork and the lamp
        self.r(x + 1, top - 1, x + w - 1, top, WOOD[3]); self.r(x + 2, top - 2, x + w - 2, top - 1, WOOD[2]);
        let lamp = |st: Act| -> (Rgb, f32) { match st {
            Act::Wait => { let c = age_c(age); if ag.wk == Wk::Ask { (c, if (t * 2.0).fract() < 0.55 { 1.0 } else { 0.25 }) } else { (c, 0.7 + 0.3 * (t * 1.4).sin() as f32) } }
            Act::Work => (hx(0x7ad46a), 0.9), Act::Nap => (hx(0x3a3a48), 0.0), Act::Empty => (hx(0x2a2a2a), 0.0), _ => (hx(0x6a9ae0), 0.55) } };
        let shade = |(lc, on): (Rgb, f32)| if on > 0.0 { mix(mix(lc, INK, 0.6), lc, on) } else { lc };
        // a change of state fades over 0.4 s, never in one frame
        let (lc, on) = lamp(st); let u = (a.since / 0.4).clamp(0.0, 1.0) as f32; let pst = prev_act;
        let bc = if u < 1.0 && pst != st { mix(shade(lamp(pst)), shade((lc, on)), u) } else { shade((lc, on)) }; let on = if u < 1.0 && st == Act::Wait { on * u } else { on };
        self.r(x + 2, top - 4, x + w - 2, top - 2, bc); if k == 2 && on > 0.5 { self.cv.set((x + 2) * 2 + 1, (top - 4) * 2, mix(lc, WHITE, 0.6)); }
        if st == Act::Wait { self.glow(x as f32 + 3.5, (top - 3) as f32, 6.0, lc, 0.35 * on); if ag.wk == Wk::Ask { self.r(x + w, top + 2, x + w + 2, top + 5, hx(0xD8402E)); self.p1(x + w, top + 1, hx(0xe8e0d0)); } else { self.r(x + 2, top + 3, x + 5, top + 5, hx(0xf0ead8)); self.p1(x + 3, top + 4, AMBER); } }
        // the drip: a drop that grows with its rate, falls, and comes again
        if st == Act::Work && q.rate > 0.0 { let ph = ((t * 0.8) + i as f64 * 0.23).fract() as f32; let sz = bead_sz(q.rate); self.r(x + w - 1, b - 2, x + w + 1, b - 1, GLASS_MID);
            if ph < 0.6 { self.bead(x as f32 + w as f32 + 0.5, b as f32 - 0.5, sz * (ph / 0.6), false); } else { let u = (ph - 0.6) / 0.4; self.bead(x as f32 + w as f32 + 0.5, b as f32 + u * 6.0, sz, false); } }
        // the id under it
        let c = match st { Act::Wait => age_c(age), Act::Nap | Act::Empty => FAINT, Act::Work => mix(accent(q.agent), WHITE, 0.45), _ => DIM_T };
        if !rwz_mid() { self.tp(x - 1 + (x - 1).rem_euclid(2), b + 1, short(q.id), c, 0.0); }
    }
    /// a spare jar: corked, empty, waiting for a new session
    fn rw_spare(&mut self, x: i32, b: i32, w: i32) {
        let top = b - 12; self.ra(x, top, x + w, b, GLASS_IN, 0.22); self.ra(x, top, x + 1, b, GLASS_MID, 0.35); self.ra(x + w - 1, top, x + w, b, GLASS_MID, 0.2); self.ra(x, b - 1, x + w, b, GLASS_MID, 0.25);
        self.ra(x + 1, top - 1, x + w - 1, top, WOOD[2], 0.4);
    }
    /// a gold bead, `sz` 0..1 (size is the rate)
    fn bead(&mut self, x: f32, y: f32, sz: f32, horiz: bool) {
        if sz <= 0.02 { return; } let k = self.k as f32; let r = (0.45 + sz * 1.05) * k * 0.5 + 0.25; let (cx, cy) = (x * k, y * k);
        let c = mix(GOLD[1], GOLD[3], sz);
        for yy in (cy - r - 1.0) as i32..=(cy + r + 1.0) as i32 { for xx in (cx - r - 1.0) as i32..=(cx + r + 1.0) as i32 { let (dx, dy) = (xx as f32 + 0.5 - cx, yy as f32 + 0.5 - cy); let d = if horiz { (dx * 0.8).hypot(dy) } else { dx.hypot(dy * 0.8) };
            if d <= r { self.cv.set(xx, yy, if dx + dy < -r * 0.3 { mix(c, WHITE, 0.4) } else { c }); } } }
    }
    // ------------------------------------------------------------ memory: sap in the root artery along the top tier's ceiling
    /// a vein, not a ruled bar: it bends gently through the soil
    fn vein_bend(x: i32) -> i32 { ((x as f32 * 0.037).sin() * 0.9 + (x as f32 * 0.083 + 1.3).sin() * 0.4).round() as i32 }
    /// Its bore's top row (std px): the row of words in the soil, so each part says what it is on
    /// its own stretch.
    fn vein_y(rw: &Rw) -> i32 { (rw.crust + 5).div_euclid(4) * 4 }
    /// where the roots cross it
    fn vein_roots(rw: &Rw) -> Vec<i32> { let x1 = rw.vault.0 + 6; let mut v = vec![]; let mut x = 12; while x < x1 - 4 { v.push(x); x += (x1 - 2) / 6 + (hsh(x, 5) * 9.0) as i32; } v }
    /// What of the vein never moves: its wall and glass, and (`roots`) the root threads that hold
    /// it in the soil, over it. Drawn once a layout (`Ground::paint`).
    fn rw_artery_still(&mut self, rw: &Rw, roots: bool) {
        if !rw.vein { return; }
        let y = Self::vein_y(rw); let (x0, x1) = (2, rw.vault.0 + 6); let one = 1.0 / self.k as f32;
        if !roots {
            self.each((x0, y - 3, x1, y + 7), |p, x, py, gx, gy| { let v = py - (y + Self::vein_bend(x as i32)) as f32; if !(-1.0..5.0).contains(&v) { return; }
                // its bark, rough, lit along the top; the glass inside, with the dark of the soil behind
                *p = if v < 0.0 { if v < -1.0 + one && hsh(gx / 3, 7) > 0.3 { ROOT[3] } else { mix(ROOT[1], ROOT[2], hsh(gx, gy)) } } else if v >= 4.0 { mix(ROOT[0], ROOT[1], 0.5 * hsh(gx, gy)) } else if v < one { hx(0x4a6078) } else { mix(hx(0x26384c), hx(0x141e2c), v / 4.0) }; });
            return;
        }
        for bx in Self::vein_roots(rw) { let o = Self::vein_bend(bx) as f32; let (b, yf) = (bx as f32, y as f32 + o); let s = if hsh(bx, 6) > 0.5 { 1.0 } else { -1.0 };
            self.root_tw(&[(b - 2.5 * s, yf - 4.0), (b - 0.8 * s, yf - 1.6), (b + 0.9 * s, yf + 0.6), (b + 1.8 * s, yf + 3.5), (b + 2.6 * s, yf + 6.0)], 1.5, 0.6, 0.0); }
    }
    fn rw_artery(&mut self, cx: &Cx, (bed, roots): (&Stamp, &Stamp)) {
        if !cx.rw.vein { return; }
        let rw = cx.rw; let y = Self::vein_y(rw); let (x0, x1) = (2, rw.vault.0 + 6); let m = cx.m; let len = (x1 - x0) as f32; let one = 1.0 / self.k as f32; let t = ((self.t * 10.0).floor() / 10.0) as f32; let sq = (m.squeeze / 2.0).clamp(0.0, 1.0);
        self.stamp(bed);
        // the sap, from the tree: what apps hold, what the system has wired, what is squeezed small,
        // what is only a cache; then empty glass
        const SAP: [(Rgb, Rgb); 4] = [(hx(0x3c7a34), hx(0x9ad86a)), (hx(0x1f6f74), hx(0x6cd0c8)), (hx(0x5a4596), hx(0xb49cf0)), (hx(0x3c4c66), hx(0x8ca4c8))];
        let mut cut = [x1 as f32; 5]; for j in 0..4 { cut[j + 1] = cut[j] - m.parts[j] / m.mem_tot.max(1.0) * len; } let beat = if self.calm { 0.0 } else { (self.t * 3.0).sin() as f32 };
        self.on_step(SLOT_VEIN, 10.0, (x0, y - 3, x1, y + 7), |s| { let bends: Vec<f32> = (0..=x1).map(|x| (y + Self::vein_bend(x)) as f32).collect(); s.each((cut[4].max(x0 as f32) as i32, y - 2, x1, y + 6), |p, x, py, gx, gy| {
            let v = py - bends[x as usize]; if !(0.0..4.0).contains(&v) { return; } let Some(j) = (0..4).find(|&j| x >= cut[j + 1]) else { return }; let (body, light) = SAP[j];
            // (round in its glass; slow threads run through it, the squeezed part in tight coils)
            let mut c = if v < one { light } else if v < 1.0 + one * 0.5 { mix(body, light, 0.45) } else if v > 4.0 - one * 1.5 { mix(body, hx(0x0a0c14), 0.45) } else { mix(body, hx(0x0a0c14), 0.12 * v / 4.0) };
            let run = if j == 2 { (x * 1.9 + v * 1.6 + t * 1.2).sin() } else { (x * 0.33 + t * 1.4 + (v * 1.3 + x * 0.11).sin()).sin() + 0.35 * (hsh(gx / 3, gy) - 0.5) }; if run > if j == 2 { 0.75 } else { 0.97 } { c = mix(c, light, 0.28); }
            // (under pressure it runs red in surges, away from the tree, and its skin flushes)
            if sq > 0.01 { let w = (0.5 + 0.5 * (x * 0.09 + t * 2.2).sin()).powi(2); c = mix(c, if v < 1.0 { hx(0xff9ab4) } else { hx(0xc83c66) }, sq * (0.2 + 0.45 * w + 0.06 * beat)); }
            // where one part ends and the next begins: a bright skin
            if x - cut[j + 1] < one * 1.01 { c = mix(light, WHITE, 0.4); }
            *p = c; }); });
        if !self.calm { let k = self.k as f32; for i in 0..rw.w / 18 { let per = 9.0 + 6.0 * hsh(i, 481) as f64; let u = (self.t / per + hsh(i, 482) as f64).fract() as f32; let x = x1 as f32 - (hsh(i, 483) * len * 0.9) - u * 14.0; if x <= cut[4] + 1.0 { continue; } let y = (y + Self::vein_bend(x as i32)) as f32 + 1.2 + 1.8 * hsh(i, 484); self.cv.blend((x * k) as i32, (y * k) as i32, hx(0xf0fff0), 0.5 * (u * 6.0).min(1.0) * ((1.0 - u) * 6.0).min(1.0)); } }
        self.stamp(roots);
        // pressure: the valve by the tree hisses when it climbs
        let vx = x1 - 6; self.r(vx, y - 4, vx + 3, y - 1, mix(OLD_BRASS[2], ALERT, sq)); self.r(vx - 1, y - 4, vx + 4, y - 3, mix(OLD_BRASS[3], ALERT, sq * 0.6));
        if sq > 0.1 && !self.calm { for ph in [0.0, 0.5] { self.puffa(vx + 1, y - 5, ph, sq); } }
        self.rw_vein_words(cx, y, &cut);
    }
    /// What each stretch of the vein is, on it, where there is room clear of the pipes; the whole
    /// at the empty end.
    fn rw_vein_words(&mut self, cx: &Cx, y: i32, cut: &[f32; 5]) {
        let (rw, m) = (cx.rw, cx.m);
        // (what crosses it: the hatch, the periscope, the net's tubes and their plate)
        let mut busy = vec![(rw.hatch - 7, rw.hatch + 8)];
        if let Some(q) = rw.room(R::Web) { busy.push((rw.scope - 3, rw.scope + 4)); busy.push((q.x1 - 11, q.x1 - 2)); let n = 2 * net_words(m).chars().count() as i32; busy.push((q.x1 - 14 - n - 4, q.x1 - 11)); }
        let mut cross = busy.clone(); cross.extend(Self::vein_roots(rw).iter().map(|x| (x - 3, x + 4))); cross.sort(); busy.sort();
        // the widest clear stretch between a and b, as cells' std px
        let clear = |busy: &[(i32, i32)], a: i32, b: i32| { let mut best = (0, 0); let mut x = a; for &(p, q) in busy.iter().filter(|w| w.1 > a && w.0 < b).chain([&(b, b)]) { if p - x > best.1 - best.0 { best = (x, p); } x = x.max(q); } ((best.0 + 1).div_euclid(2) * 2, best.1.div_euclid(2) * 2) };
        let g = |v: f32| if v >= 10.0 { format!("{v:.0}G") } else { format!("{v:.1}G") };
        let mut over = vec![];
        for (j, (names, c)) in [(["app", "app"], hx(0xe4ffd4)), (["wired", "wired"], hx(0xb8fff0)), (["compressed", "comp"], hx(0xd8c8ff)), (["cache", "cache"], hx(0xbcd4f8))].into_iter().enumerate() {
            let (p, q) = (cut[j + 1] as i32 + 2, cut[j] as i32 - if j == 0 { 10 } else { 2 }); let v = g(m.parts[j]);
            let all = [format!("{} {v}", names[0]), format!("{} {v}", names[1])]; let n = |s: &String| 2 * s.chars().count() as i32;
            // (clear of the roots too, if it can be)
            let Some((s, (a, b))) = [&cross, &busy].into_iter().map(|w| clear(w, p, q)).flat_map(|g| all.iter().map(move |s| (s, g))).find(|(s, (a, b))| n(s) <= b - a) else { over.push((all[1].clone(), c)); continue };
            self.tp((a + (b - a - n(s)) / 2).div_euclid(2) * 2, y, s, c, 0.0);
        }
        // the whole, at the empty end; with it the parts that had no room of their own
        let (a, b) = clear(&busy, 4, cut[4] as i32 - 2); let c = if m.press > 0 { ALERT } else { SEC }; let mut x = a;
        let mut say = |sc: &mut Sc, s: &str, c: Rgb| { let n = 2 * s.chars().count() as i32; if x + n > b { return false; } sc.tp(x, y, s, c, 0.0); x += n + 4; true };
        if !say(self, &format!("mem {:.1}/{:.0}G", m.mem, m.mem_tot), c) { say(self, &format!("mem {:.0}%", m.mem / m.mem_tot.max(1.0) * 100.0), c); }
        if m.press > 0 { say(self, ["", "under pressure", "high pressure!"][m.press.min(2) as usize], ALERT); }
        for (s, c) in over { say(self, &s, c); }
        say(self, &format!("{} free", g((m.mem_tot - m.mem).max(0.0))), DIM_T);
    }
    // ------------------------------------------------------------ network: capsules up and down the periscope room's two tubes (fixed spacing and speed; size = rate)
    fn rw_net(&mut self, cx: &Cx) {
        let rw = cx.rw; let Some(q) = rw.room(R::Web) else { return }; let (xa, xb) = (q.x1 - 8, q.x1 - 5); let (ytop, ybot) = (rw.crust - 6, q.fy); let k = self.k as f32;
        // (the tubes are the periscope room's: rw_room_static)
        for (x, rate, up) in [(xa, cx.m.net, true), (xb, cx.m.net_in, false)] { if rate < 0.02 { continue; } let br = (rate.ln_1p() / 3.0).clamp(0.2, 1.0); let len = (1.0 + 4.0 * br) * k; let (body, light) = if up { (hx(0xb04a90), hx(0xffb4e4)) } else { (hx(0x2c90b8), hx(0xb4f0ff)) };
            let span = (ybot - ytop) as f64; let mut j = 0.0; while j < span { let u = (j + self.t * 12.0).rem_euclid(span); let y = (if up { ybot as f64 - u } else { ytop as f64 + u }) as f32 * k;
                for i in 0..len as i32 { let head = if up { i == 0 } else { i == len as i32 - 1 }; for w in 0..self.k { let yy = y as i32 + i; if yy < ybot * self.k { self.cv.set(x * self.k + w, yy, if head { light } else if w == 0 { mix(body, light, 0.4) } else { body }); } } } j += 9.0; } }
        if !rw.vein { return; }
        let s = net_words(cx.m); let lx = (xa - 6 - 2 * s.chars().count() as i32) / 2 * 2; self.soil_plate(lx, rw.crust, &s, SEC);
        // (each way in the colour of its capsules)
        let ly = Self::vein_y(rw); let up = format!("↑{:.1}", cx.m.net); self.tp(lx, ly, &up, hx(0xffa8dc), 0.0); self.tp(lx + 2 * up.chars().count() as i32 + 2, ly, &format!("↓{:.1}", cx.m.net_in), hx(0x98e4ff), 0.0);
    }
    /// A label on a riveted plate set in the soil band, on the first text row clear of the turf
    /// below `crust` (never on the grass): returns the row's y.
    fn soil_plate(&mut self, lx: i32, crust: i32, s: &str, c: Rgb) -> i32 {
        let ly = (crust + 2 + 3).div_euclid(4) * 4; let w = 2 * s.chars().count() as i32;
        let (a, b) = (lx - 2, lx + w + 2);
        self.r(a, ly - 1, b, ly + 5, hx(0x2a2622)); self.r(a, ly - 1, b, ly, hx(0x4a443c)); self.r(a, ly + 4, b, ly + 5, hx(0x1a1714));
        for x in [a, b - 1] { self.p1(x, ly + 1, STEEL[2]); }
        self.tp(lx, ly, s, c, 0.0); ly
    }
    // ------------------------------------------------------------ the garden's share: the periscope's head, the vent, the bees
    fn rw_surface(&mut self, cx: &Cx) {
        let rw = cx.rw; let g = rw.crust - 2; let t = self.t;
        if rw.room(R::Web).is_some() { let sx = rw.scope; self.rw_tube_v(sx, g - 12, rw.tiers[0].0, OLD_BRASS); let on = cx.lit(R::Web);
            // it turns as its operator pans (or idly, with nobody at the eyepiece)
            let op = (0..cx.ats.len()).find(|&i| { let a = &cx.ats[i]; a.st == St::Parked && a.room == R::Web && a.dact == Act::Work && cx.sim.kind(R::Web, a.spot) == Seat::Scope });
            let face = match op { Some(i) => if scope_pan(seed_of(cx.ags[i].s.id), t) < 0 { -1 } else { 1 }, None if on > 0.5 => ((cx.clock(R::Web) * 0.15).sin() > 0.0) as i32 * 2 - 1, None => 1 };
            self.r(sx - 3, g - 17, sx + 4, g - 12, OLD_BRASS[2]); self.r(sx - 3, g - 17, sx + 4, g - 16, OLD_BRASS[3]); let lx = if face > 0 { sx + 4 } else { sx - 4 }; self.r(lx, g - 16, lx + 1, g - 13, if on > 0.5 { hx(0xa0e0ff) } else { hx(0x3a5a6a) });
            if on > 0.5 && (t * 0.7).fract() < 0.1 { self.p1(lx + face, g - 15, WHITE); } }
        // the vent from the hive, up through the study's corner and the crust
        if let Some(h) = rw.room(R::Meet) { let vx = h.x1 - 2; if rw.open && !rw.rooms.iter().any(|q| q.fy < h.fy && q.x1 == h.x1) { return; } self.rw_tube_v(vx, g - 4, h.ceil, OLD_BRASS); self.r(vx - 3, g - 6, vx + 4, g - 3, OLD_BRASS[1]); self.r(vx - 3, g - 6, vx + 4, g - 5, OLD_BRASS[3]);
            // bees: one per helper; out of the hive's door, a loop round the hive, up the vent, a loop over the garden, and back
            let n = cx.subs.min(8) as i32; let (hx2, hy) = (h.x1 - 14, h.fy - 11);
            for i in 0..n { let p = ((t / 9.0) + i as f64 / n as f64).fract() as f32; let (x, y, show) = if p < 0.18 { let a = p / 0.18 * 6.283; (hx2 as f32 + a.cos() * 9.0, hy as f32 - 2.0 + a.sin() * 4.0, true) }
                    else if p < 0.3 { (vx as f32, 0.0, false) } else if p < 0.88 { let u = (p - 0.3) / 0.58; let a = u * 6.283; (vx as f32 - 20.0 - (a.sin() * 26.0) - u * 10.0, g as f32 - 14.0 - (a * 2.0).sin().abs() * 16.0 - u * 4.0, true) } else { (vx as f32, 0.0, false) };
                if show { self.rw_bee(x, y, t + i as f64 * 0.13); } } }
    }
}
impl Sc {
    /// a bee: striped body, a wing that beats
    fn rw_bee(&mut self, x: f32, y: f32, t: f64) {
        let (xi, yi) = (x.round() as i32, y.round() as i32); let up = (t * 18.0).sin() > 0.0;
        self.r(xi, yi, xi + 3, yi + 2, hx(0xe8e0a0)); self.p1(xi + 1, yi, INK); self.p1(xi + 1, yi + 1, INK); self.p1(xi + 3, yi, INK);
        if self.k == 2 { let (wx, wy) = (xi * 2 + 1, yi * 2 - if up { 3 } else { 2 }); for (dx, dy) in [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1)] { self.cv.blend(wx + dx, wy + dy, hx(0xe8f4ff), 0.85); } }
        else { self.pa1(xi + 1, yi - 1, hx(0xe8f4ff), if up { 0.85 } else { 0.45 }); }
    }
}
/// the vault's grid: (jar pitch, row pitch, first row's floor below the top, a row per project with names and ids)
fn vg(rw: &Rw) -> (i32, i32, i32, bool) { if rw.z == Sz4::Full { (10, 28, 23, true) } else { (8, 20, 17, false) } }
thread_local! { static RWZ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// whether the machine's part is drawn small (the narrower windows)
fn small(rw: &Rw) -> bool { rw.z == Sz4::Mid && rw.w < WIDE }
fn rwz_mid() -> bool { RWZ.with(|z| z.get()) }
/// the network, in words
fn net_words(m: &Mach) -> String { format!("↑{:.1} ↓{:.1} MB/s", m.net, m.net_in) }
fn bead_sz(rate: f32) -> f32 { (rate / 24000.0).sqrt().clamp(0.15, 1.0) }

impl Sc {
    /// text at std px, returning the std px just after it
    fn pt_px(&mut self, x: i32, y: i32, s: &str, c: Rgb) -> i32 { let x = x + x.rem_euclid(2); self.tp(x, y, s, c, 0.0); x + 2 * s.chars().count() as i32 }
}
