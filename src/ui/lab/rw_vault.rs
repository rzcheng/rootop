// ================================================================ ROUND 4: the Rootworks — the vault (roster), the machine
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
    fn rw_artery(&mut self, cx: &Cx) {
        let rw = cx.rw; let y = rw.crust + 6; let (x0, x1) = (2, rw.vault.0 + 6); let m = cx.m; let len = (x1 - x0) as f32;
        // a vein, not a ruled bar: it bends gently through the soil
        let yo = |x: i32| -> i32 { (((x as f32) * 0.031).sin() * 1.6 + ((x as f32) * 0.083 + 1.3).sin() * 0.7).round() as i32 };
        for x in x0..x1 { let o = yo(x); self.r(x, y - 1 + o, x + 1, y + 4 + o, ROOT[0]); self.r(x, y + o, x + 1, y + 3 + o, mix(GLASS_IN, INK, 0.25)); }
        let cols = [hx(0x7ab84a), hx(0x5ab8a8), hx(0x9a84c8), hx(0x5a6a72)]; let mut xe = x1 as f32;
        for (j, gb) in m.parts.iter().enumerate() { let w = gb / m.mem_tot * len; let xs = xe - w; for x in xs.round() as i32..xe.round() as i32 { let o = yo(x); let lit = ((x as f64 * 0.21 - self.t * 1.1 + j as f64).sin() > 0.96) as i32 as f32; self.r(x, y + 1 + o, x + 1, y + 3 + o, mix(cols[j], WHITE, 0.3 * lit)); self.p1(x, y + o, mix(cols[j], WHITE, 0.3)); } xe = xs; }
        // root threads that hold it in the soil
        let mut bx = x0 + 10; while bx < x1 - 4 { let o = yo(bx) as f32; let (b, yf) = (bx as f32, y as f32 + o); let s = if hsh(bx, 6) > 0.5 { 1.0 } else { -1.0 };
            self.root_tw(&[(b - 2.5 * s, yf - 5.0), (b - 0.8 * s, yf - 2.2), (b + 1.2 * s, yf - 1.6), (b + 2.6 * s, yf + 1.5), (b + 3.2 * s, yf + 5.0)], 1.6, 0.7, 0.0);
            bx += len as i32 / 6 + (hsh(bx, 5) * 9.0) as i32; }
        // pressure: a valve at the cage end, which hisses when it climbs
        let vx = x1 - 10; self.r(vx, y - 3, vx + 3, y - 1, if m.press == 0 { OLD_BRASS[2] } else if m.press == 1 { hx(0xc07090) } else { ALERT });
        if m.press > 0 { self.puffa(vx + 1, y - 4, 0.0, 0.5 * m.press as f32); self.puffa(vx + 1, y - 4, 0.5, 0.5 * m.press as f32); }
        if m.press == 2 { for x in (x0..x1).step_by(2) { self.pa1(x, y + 3, ALERT, 0.5 + 0.3 * (self.t * 3.0).sin() as f32); } }
        let s = format!("mem {:.1}/{:.0}G", m.mem, m.mem_tot); let pc = if m.press == 0 { DIM_T } else { ALERT };
        let lx = (x1 - 2 * s.chars().count() as i32 - 14) / 2 * 2; let ly = self.soil_plate(lx, rw.crust, &s, SEC); if m.press > 0 { self.soil_plate(lx - 20, rw.crust, if m.press == 1 { "squeezed" } else { "pressure!" }, pc); }
        let _ = ly;
    }
    // ------------------------------------------------------------ network: capsules up and down the periscope room's two tubes (fixed spacing and speed; size = rate)
    fn rw_net(&mut self, cx: &Cx) {
        let rw = cx.rw; let Some(q) = rw.room(R::Web) else { return }; let (xa, xb) = (q.x1 - 8, q.x1 - 5); let (ytop, ybot) = (rw.crust - 6, q.fy);
        // (the tubes are the periscope room's: rw_room_static)
        let (o, i) = (cx.m.net, cx.m.net_in);
        for (x, rate, up) in [(xa, o, true), (xb, i, false)] { if rate < 0.02 { continue; } let sz = ((rate.ln_1p() / 3.0).clamp(0.15, 1.0) * 3.0).round() as i32 + 1; let br = (rate.ln_1p() / 3.0).clamp(0.3, 1.0);
            let span = (ybot - ytop) as f64; let mut j = 0.0; while j < span { let u = (j + self.t * 12.0).rem_euclid(span); let y = if up { ybot as f64 - u } else { ytop as f64 + u } as i32;
                self.r(x, y, x + 1, y + sz, mix(COPPER[1], COPPER[3], br)); j += 9.0; } }
        let s = format!("net ↑{:.1} ↓{:.1}MB/s", o, i); let lx = (xa - 6 - 2 * s.chars().count() as i32) / 2 * 2; self.soil_plate(lx, rw.crust, &s, SEC);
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
    // ------------------------------------------------------------ the boiler line: one firebox per core (P big, E small), the swap cistern
    fn rw_boiler(&mut self, cx: &Cx) {
        let rw = cx.rw; let (x0, y0, x1, y1) = rw.boil; let t = self.t; let m = cx.m; let bx1 = rw.gx - if rw.open { 0 } else { 2 };
        for y in y0..y1 { self.r(x0, y, bx1, y + 1, mix(hx(0x1a1512), hx(0x120e0c), (y - y0) as f32 / (y1 - y0) as f32)); }
        // the cistern
        let mid = rwz_mid(); let (cx0, cx1, ct, cb) = (x0 + 3, x0 + if mid { 28 } else { 38 }, y0 + 4, y1 - 5); self.r(cx0 - 1, ct - 1, cx1 + 1, cb + 1, STEEL[1]); self.r(cx0, ct, cx1, cb, GLASS_IN);
        let lv = ((cb - ct) as f32 * (m.swap / m.swap_tot).clamp(0.0, 1.0)).round() as i32;
        for y in cb - lv..cb { let surf = y == cb - lv; for x in cx0..cx1 { let wv = ((x as f64 * 0.8 + t * 1.5).sin() * 0.5 + 0.5) as f32; self.p1(x, y, if surf { if wv > 0.6 { hx(0xa8e0f0) } else { hx(0x5aa8c8) } } else { hx(0x2a6a8a) }); } }
        for y in (ct + 2..cb).step_by(3) { self.p1(cx1 - 1, y, GLASS_LIT); }
        // the pump: works while it swaps
        let (px, py) = (cx1 - 6, ct - 3); let pu = if m.swapping > 0.0 { ((t * 2.5).sin() * 0.5 + 0.5) as f32 } else { 0.3 };
        self.r(px, py, px + 2, ct, STEEL[2]); self.ln((px as f32 + 1.0, py as f32), (px as f32 - 8.0, py as f32 - 1.0 - pu * 3.0), WOOD[3], 0.8);
        if m.swapping > 0.0 { for j in 0..3 { let u = ((t * 1.5) + j as f64 / 3.0).fract() as f32; self.pa1(px + 1, ct + 1 + (u * (cb - ct - lv) as f32) as i32, hx(0xa8e0f0), 0.9); } }
        self.tp(cx0 - 1, y1 - 4, &format!("swap {:.1}/{:.0}G", m.swap, m.swap_tot), if m.swapping > 0.0 { ALERT } else { SEC }, 0.0);
        // fireboxes: each burns at its core's load, and at least as the strain says (the kilns
        // act the level: ember beds at 0, reaching into the flues on fire)
        let fx0 = x0 + if mid { 34 } else { 46 }; let ft = y0 + 3; let fb = y1 - 5; let h = m.heat.clamp(0.0, 3.0);
        // one brick wall the length of the kilns (4×2 bricks, running bond, 1 px mortar)
        let ks = kiln_spots(rw, m);
        if let (Some(&(ka, _)), Some(&(kb, kw))) = (ks.first(), ks.last()) {
            const BR: [Rgb; 3] = [hx(0x4a3a3a), hx(0x523f3f), hx(0x5a4646)];
            for yy in ft - 1..fb + 1 { let row = (yy - ft + 1).div_euclid(3); let off = (row % 2) * 2;
                for xx in ka - 1..kb + kw + 1 { let mortar = (yy - ft + 1).rem_euclid(3) == 2 || (xx - ka + off).rem_euclid(5) == 4;
                    let c = if mortar { hx(0x261e1e) } else { let b = (xx - ka + off).div_euclid(5); let n = hsh(b * 13 + row, row * 7 + 5); BR[(n * 2.99) as usize] };
                    self.p1(xx, yy, c); } }
            self.r(ka - 1, fb, kb + kw + 1, fb + 1, hx(0x1e1818));
        }
        for (ci, ((x, w), &(_, load))) in ks.into_iter().zip(&m.cores).enumerate() {
            // flue up through the engine's floor: a steel pipe with a flange at each end
            let fx = x + w / 2; self.r(fx - 1, y0 - 2, fx + 2, ft, STEEL[1]); self.r(fx - 1, y0 - 2, fx, ft, STEEL[2]); self.r(fx + 1, y0 - 2, fx + 2, ft, STEEL[0]);
            self.r(fx - 2, y0 - 1, fx + 3, y0, STEEL[2]); self.r(fx - 2, ft - 1, fx + 3, ft, STEEL[1]);
            self.rw_kiln(x, ft, fb, w, load.max(0.25 + 0.25 * h), ci, mid);
            self.r(x + 1, fb, x + w - 1, fb + 1, hx(0x3a3430)); }
        let s = format!("cpu {:.0}% · load {:.1} · {} procs", m.cpu * 100.0, m.load, m.procs); let c = if m.cpu > 0.75 { ALERT } else { SEC }; self.tp(fx0, y1 - 4, &s, c, 0.0);
        let np = m.cores.iter().filter(|c| c.0).count(); let pe = if np == m.cores.len() { format!("{np} cores") } else { format!("{np}P {}E", m.cores.len() - np) }; self.tp(fx0 + 2 * s.chars().count() as i32 + 4, y1 - 4, &pe, FAINT, 0.0);
    }
    // ------------------------------------------------------------ the flask: today's tokens, fed by the vault
    fn rw_flask(&mut self, cx: &Cx) {
        let rw = cx.rw; let (x0, y0, x1, y1) = (rw.gx, rw.boil.1, rw.vault.2, rw.boil.3); let m = cx.m;
        for y in y0..y1 { self.r(x0, y, x1, y + 1, mix(hx(0x1e1611), hx(0x140f0c), (y - y0) as f32 / (y1 - y0) as f32)); }
        let (fx, fy, r) = (x1 - 26, y1 - 11, 9.0f32); let neck = (x1 - 4) as f32;
        self.r(fx - 2, y0 - 2, fx + 3, (fy as f32 - r) as i32 + 1, mix(GLASS_IN, INK, 0.1)); self.r(fx - 2, y0 - 2, fx - 1, (fy as f32 - r) as i32 + 1, GLASS_MID);
        self.r(fx - 2, y0 - 3, neck as i32, y0 - 1, ROOT[1]);
        let f = m.tok_f; let lvl = 1.0 - 2.0 * f;
        self.ell(fx as f32 + 0.5, fy as f32, r, r * 0.9, &|nx, ny, d, _, _| Some(if d > 0.86 { GLASS_MID } else if ny > lvl { if nx + ny < -0.4 { hx(0x9ae0bc) } else if ny > 0.55 { hx(0x2a6a5a) } else if ny > 0.15 { hx(0x4a9a7a) } else { hx(0x7ac8a0) } } else if nx < -0.4 && ny < -0.2 { mix(GLASS_IN, WHITE, 0.2) } else { GLASS_IN }));
        if f > 0.0 { self.glow(fx as f32 + 0.5, fy as f32 + 2.0, 14.0, hx(0x7ac8a0), 0.10 + 0.08 * f); }
        // today: the total, then each project's share
        let y_t = ((y0 + 6) / 4) * 4; let mut xx = self.pt_px(x0 + 4, y_t, &m.tok, TXT); xx = self.pt_px(xx + 2, y_t, "tokens", DIM_T); xx = self.pt_px(xx + 2, y_t, &m.usd, SEC); self.pt_px(xx + 2, y_t, "today", FAINT);
        let total: f32 = m.usd.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(0.0);
        let mut projs: Vec<(&str, f32)> = vec![]; for a in cx.ags { if let Some(p) = projs.iter_mut().find(|p| p.0 == a.s.project) { p.1 += a.cost; } else { projs.push((a.s.project, a.cost)); } }
        let sum: f32 = projs.iter().map(|p| p.1).sum();
        let side = if rwz_mid() { 1 } else { 2 }; projs.sort_by(|a, b| if rwz_mid() { b.1.total_cmp(&a.1) } else { std::cmp::Ordering::Equal });
        if sum > 0.0 && total > 0.0 && (!rwz_mid() || OPEN_BOARD.with(|o| o.get())) { for (j, (p, c)) in projs.iter().enumerate().take(2 * side) { let (col, row) = (j % side, j / side); let px = x0 + 4 + col as i32 * 36; let py = y_t + 4 + row as i32 * 4;
            let c = c / sum * total; let v = if c >= 10.0 { format!("${c:.0}") } else { format!("${c:.2}") }; let room = 15usize.saturating_sub(v.chars().count()).max(3); let p: String = if p.chars().count() > room { p.chars().take(room - 1).chain(['…']).collect() } else { p.to_string() };
            let e = self.pt_px(px, py, &p, DIM_T); self.pt_px(e + 2, py, &v, SEC); } }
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
thread_local! { /** the fitted board: today's spend by project in the smaller layout too */ pub(crate) static OPEN_BOARD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
thread_local! { static RWZ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
fn rwz_mid() -> bool { RWZ.with(|z| z.get()) }
/// the kilns' places along the boiler line (x, width; std px): one per core, P wide, E narrow
fn kiln_spots(rw: &Rw, m: &Mach) -> Vec<(i32, i32)> {
    let mid = rw.z == Sz4::Mid; let (x0, bx1) = (rw.boil.0, rw.gx - 2);
    let mut x = x0 + if mid { 34 } else { 46 }; let mut v = vec![];
    for &(p, _) in &m.cores { let w = if mid { if p { 9 } else { 6 } } else if p { 20 } else { 14 }; if x + w > bx1 { break; } v.push((x, w)); x += w + if mid { 1 } else { 2 }; }
    v
}
fn bead_sz(rate: f32) -> f32 { (rate / 24000.0).sqrt().clamp(0.15, 1.0) }

impl Sc {
    /// a kiln mouth per core: a stone arch, an ember bed that never goes dark, flames as tongues whose height is the load
    fn rw_kiln(&mut self, x: i32, ft: i32, fb: i32, w: i32, load: f32, ci: usize, mid: bool) {
        // (the mouth: 10 std px wide for a P core, 6 for an E core, in the brick wall)
        let mw = if mid { w - 4 } else if w >= 18 { 10 } else { 6 };
        let t = self.t; let heat = self.heat; let (mx0, mx1) = (x + (w - mw) / 2, x + (w - mw) / 2 + mw); let (my0, my1) = (ft + 3, fb - 1); let cxm = (mx0 + mx1) as f32 / 2.0;
        // the arch: the mouth is rounded at the top
        let rad = (mx1 - mx0) as f32 / 2.0;
        for yy in my0..my1 { for xx in mx0..mx1 { let dx = (xx as f32 + 0.5 - cxm) / rad; let top = my0 as f32 + rad * 0.7 * (1.0 - (1.0 - dx * dx).max(0.0).sqrt()); if (yy as f32) >= top { self.p1(xx, yy, hx(0x120a06)); } } }
        // (from level 1 the arch takes a crimson rim light)
        let rim = mix(hx(0x5a5048), hx(0xc8405a), sstep(((heat - 0.5) / 0.5).clamp(0.0, 1.0)) * 0.85);
        for xx in mx0 - 1..mx1 + 1 { let dx = (xx as f32 + 0.5 - cxm) / (rad + 1.0); let top = my0 as f32 + (rad + 1.0) * 0.7 * (1.0 - (1.0 - dx * dx).max(0.0).sqrt()); self.p1(xx, top as i32 - 1, rim); }
        // the ember bed
        for xx in mx0..mx1 { let fl = ((t * 1.3 + xx as f64 * 0.9 + ci as f64).sin() * 0.5 + 0.5) as f32; self.p1(xx, my1 - 1, mix(hx(0x5a0e1c), hx(0xb02a3a), fl * (0.4 + 0.6 * load))); if (xx + ci as i32) % 3 == 0 { self.p1(xx, my1 - 2, mix(hx(0x2e0a14), hx(0x7a1a2e), fl * load)); } }
        // the tongues
        // (tongues: ×0.35 of the load at level 0, ×0.7, ×1, ×1.25 on fire, up into the flue)
        let reach = ramp(heat, &[(0.0, 0.35), (1.0, 0.7), (2.0, 1.0), (3.0, 1.25)]);
        let h = ((my1 - my0 - 2) as f32 * load.clamp(0.0, 1.0) * reach).max(0.0); let n = if mid { 1 } else if w > 16 { 3 } else { 2 };
        for j in 0..n { let fx = mx0 as f32 + (mx1 - mx0) as f32 * (j as f32 + 0.5) / n as f32; let fl = ((t * 6.0 + j as f64 * 2.1 + ci as f64 * 0.7).sin() * 0.5 + 0.5) as f32; let hh = h * (0.7 + 0.3 * fl) * if j == n / 2 { 1.0 } else { 0.8 };
            let hw = ((mx1 - mx0) as f32 / n as f32 * 0.5).max(1.0); let sway = ((t * 3.1 + j as f64) .sin() * 0.6) as f32;
            // drawn at the finest pixel the mode has, so HD tongues come to a point
            let kf = self.k as f32; let base = (my1 - 2) as f32 + 1.0;
            for fy in 0..(hh * kf).ceil() as i32 { let u = fy as f32 / (hh * kf).max(1.0); let half = hw * (1.0 - u).powf(0.9) * (0.55 + 0.45 * (u * 3.0).min(1.0)); let x_c = fx + sway * u;
                let py = ((base * kf) - 1.0 - fy as f32) as i32;
                for fxp in ((x_c - half) * kf).floor() as i32..=((x_c + half) * kf).ceil() as i32 { let dx = ((fxp as f32 + 0.5) / kf - x_c).abs(); if dx > half { continue; }
                    let core = dx < half * 0.42 && u < 0.6; let c = if core { hx(0xffe6dc) } else if u < 0.62 { hx(0xe0505a) } else { hx(0x8a1e3a) }; self.cv.set(fxp, py, c); } } }
        // past 70%, the light spills up out of the mouth
        if load > 0.7 { self.glow(cxm, (my0 - 1) as f32, 6.0 + 8.0 * (load - 0.7) / 0.3, hx(0xc8405a), 0.06 + 0.12 * (load - 0.7) / 0.3); }
        if load > 0.05 { self.glow(cxm, (my1 - 3) as f32, 3.0 + 5.0 * load, hx(0xc8405a), 0.08 + 0.12 * load); }
        if load > 0.92 { for j in 0..2 { let u = ((t * 1.4) + j as f64 * 0.5 + ci as f64 * 0.21).fract() as f32; self.pa1((cxm + u * 3.0) as i32, ft - 1 - (u * 3.0) as i32, hx(0xffd8c8), 1.0 - u); } }
        // HD, from level 2: the air over the mouth shimmers (3 rows shift a device px each way)
        let sh = sstep(((heat - 1.5) / 0.7).clamp(0.0, 1.0));
        if self.k == 2 && sh > 0.3 && !self.calm {
            let (xa, xb) = (((mx0 - 1) * 2).max(1), ((mx1 + 1) * 2).min(self.cv.w - 1));
            for y in (my0 - 3) * 2..my0 * 2 { if y < 0 || y >= self.cv.h { continue; } let d = ((y as f64 * 0.9 + t * 6.0).sin() * sh as f64 * 1.4).round() as i32; if d == 0 { continue; }
                let o = (y * self.cv.w) as usize; let row: Vec<Rgb> = self.cv.px[o + xa as usize..o + xb as usize].to_vec();
                for x in xa..xb { let src = (x - d).clamp(xa, xb - 1); self.cv.px[o + x as usize] = row[(src - xa) as usize]; } }
        }
    }
}

impl Sc {
    /// text at std px, returning the std px just after it
    fn pt_px(&mut self, x: i32, y: i32, s: &str, c: Rgb) -> i32 { let x = x + x.rem_euclid(2); self.tp(x, y, s, c, 0.0); x + 2 * s.chars().count() as i32 }
}
