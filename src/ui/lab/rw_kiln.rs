// The boiler line under the rooms: a clay kiln for each CPU core, set into the earth and held by
// the garden's roots, and the swap cistern at its left. What never moves (the earth, the clay,
// the roots, the cistern's staves) is painted once with the rest of the ground
// (`rw_band_still`); a frame adds the fires, the heat in the clay and the water (`rw_boiler`).
//
// A kiln says two things at a glance. Which kind of core: a performance core's is a tall dome of
// red clay with a copper band; an efficiency core's is a squat pot of grey river clay. How busy:
// the clay itself glows from its foot up to the core's load (the top: 100%), and the fire in its
// mouth grows with it.

/// red clay, dark to lit (its hue stays under the waiters' amber)
const CLAY: [Rgb; 4] = [hx(0x40241a), hx(0x6b3d2e), hx(0x925843), hx(0xb67a60)];
/// river clay
const POT: [Rgb; 4] = [hx(0x2b2828), hx(0x47423f), hx(0x625b56), hx(0x837a72)];
const MOSS: [Rgb; 3] = [hx(0x2f4a20), hx(0x46682c), hx(0x6a8f3e)];
/// the heat in the clay, and at its edge
const HOT: [Rgb; 2] = [hx(0xc23a48), hx(0xff8f80)];

/// One core's kiln, std px: its left, its width, its dome's top and foot.
#[derive(Clone, Copy)]
struct Kiln { x: i32, w: i32, top: i32, foot: i32, p: bool }

fn kilns(rw: &Rw, cores: impl Iterator<Item = bool>) -> Vec<Kiln> {
    let (y0, y1) = (rw.boil.1, rw.boil.3);
    kiln_spots(rw, cores).into_iter().map(|(x, w, p)| Kiln { x, w, top: y0 + if p { 3 } else { 6 }, foot: y1 - 5, p }).collect()
}
/// Where each core's kiln stands along the line: left, width, whether it is a performance core's.
fn kiln_spots(rw: &Rw, cores: impl Iterator<Item = bool>) -> Vec<(i32, i32, bool)> {
    let mid = small(rw); let (x0, bx1) = (rw.boil.0, rw.gx - 2);
    let mut x = x0 + if mid { 34 } else { 46 }; let mut v = vec![];
    for p in cores { let w = if mid { if p { 9 } else { 6 } } else if p { 20 } else { 14 }; if x + w > bx1 { break; } v.push((x, w, p)); x += w + if mid { 1 } else { 2 }; }
    v
}

impl Kiln {
    fn cx(&self) -> f32 { self.x as f32 + self.w as f32 / 2.0 }
    fn tall(&self) -> f32 { (self.foot - self.top) as f32 }
    /// is (x, y) on the clay? How far across it (-1..1) and how high (0 the foot, 1 the top)
    fn clay(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let v = (self.foot as f32 - y) / self.tall(); if !(0.0..1.0).contains(&v) { return None; }
        // a beehive: a little in at the foot, full at a third, then round to the top
        let half = self.w as f32 / 2.0 * if v < 0.35 { 0.94 + 0.06 * (v / 0.35) } else { let u = (v - 0.35) / 0.65; (1.0 - u.powf(2.4)).max(0.0).powf(0.5) };
        let nx = (x - self.cx()) / half.max(0.01); (nx.abs() <= 1.0).then_some((nx, v))
    }
    /// the mouth's half width and height
    fn mouth(&self) -> (f32, f32) { match (self.w, self.p) { (..=6, _) => (2.0, 4.0), (..=9, _) => (2.5, 5.0), (_, true) => (5.0, 6.5), _ => (3.5, 5.0) } }
    /// how far (x, y) is out from the middle of the mouth, 1 at its edge (an arch on two posts)
    fn in_mouth(&self, x: f32, y: f32, grow: f32) -> f32 {
        let (hw, h) = self.mouth(); let (hw, h) = (hw + grow, h + grow); let up = self.foot as f32 - y; let dx = (x - self.cx()).abs() / hw; let spring = h * 0.45;
        if up < 0.0 { 9.0 } else if up <= spring { dx } else { dx.hypot((up - spring) / (h - spring)) }
    }
}

impl Sc {
    /// Every scene px of a std rect, with its middle in std px.
    fn each(&mut self, (x0, y0, x1, y1): (i32, i32, i32, i32), mut f: impl FnMut(&mut Rgb, f32, f32, i32, i32)) {
        let (k, w, h) = (self.k, self.cv.w, self.cv.h); let kf = k as f32;
        for y in (y0 * k).max(0)..(y1 * k).min(h) { for x in (x0 * k).max(0)..(x1 * k).min(w) { f(&mut self.cv.px[(y * w + x) as usize], (x as f32 + 0.5) / kf, (y as f32 + 0.5) / kf, x, y); } }
    }

    /// The boiler line as it stands, cold: for the ground's picture.
    fn rw_band_still(&mut self, rw: &Rw, cores: &[bool]) {
        let (x0, y0, _, y1) = rw.boil; let x1 = rw.vault.2.max(rw.boil.2); let mid = small(rw);
        // the earth goes on down here, darker, so the words on it read; darkest along their row
        self.each((x0, y0, x1, y1), |p, _, y, _, _| { let d = (y - y0 as f32) / (y1 - y0) as f32; *p = mix(*p, hx(0x0f0b0a), if y >= (y1 - 5) as f32 { 0.78 } else { 0.5 + 0.2 * d }); });
        let ks = kilns(rw, cores.iter().copied());
        let (Some(a), Some(b)) = (ks.first().copied(), ks.last().copied()) else { return self.rw_cistern_still(rw) };
        let (ka, kb, foot) = (a.x, b.x + b.w, a.foot);
        // the bank of earth they are set in, and the root along it: it comes out of the soil, runs
        // behind every flue, and goes back in
        self.each((ka - 3, y0, kb + 4, foot), |p, x, y, px, py| {
            let e = (x - ka as f32 + 3.0).min(kb as f32 + 4.0 - x); let top = y0 as f32 + 4.0 + (x * 0.21).sin() * 0.9 + (x * 0.067).sin() - (e.min(5.0) - 5.0) * 1.1;
            if y > top { let n = hsh(px * 3 + 1, py * 5 + 7); let c = if y < top + 1.0 { hx(0x4a3426) } else if n > 0.93 { hx(0x4e3a2c) } else if n < 0.1 { hx(0x1e1511) } else { hx(0x2c1f18) }; *p = c; } });
        let ry = y0 as f32 + 2.6; let mut pts = vec![(ka as f32 - 7.0, y0 as f32 + 7.0), (ka as f32 - 3.0, ry + 1.2)]; let mut x = ka as f32 + 4.0; let mut i = 0;
        while x < kb as f32 { pts.push((x, ry + (hsh(i, 411) - 0.5) * 1.8)); x += 9.0 + 5.0 * hsh(i, 412); i += 1; }
        pts.push((kb as f32 + 3.0, ry + 1.0)); pts.push((kb as f32 + 9.0, y0 as f32 + 8.0)); self.root_tw(&pts, 2.6, 1.4, 0.0);
        // the hearth: flat stones the kilns stand on
        let mut sx = ka - 2; let mut i = 0; while sx < kb + 2 { let w = 4 + (hsh(i, 421) * 4.0) as i32; let e = (sx + w).min(kb + 2); let c = mix(hx(0x3a3533), hx(0x4a4340), hsh(i, 422)); self.r(sx, foot, e, foot + 1, c); self.p1(e - 1, foot, hx(0x221e1d)); sx = e; i += 1; }
        for (ci, kn) in ks.iter().enumerate() { self.rw_kiln_still(kn, y0, ci as i32); }
        // rootlets down between them, over their shoulders, and what grows on the line
        for (ci, w) in ks.windows(2).enumerate() { let ci = ci as i32; if hsh(ci, 431) < 0.35 { continue; }
            let gx = (w[0].x + w[0].w) as f32 + if mid { 0.5 } else { 1.0 }; let s = if hsh(ci, 432) > 0.5 { 1.0 } else { -1.0 }; let end = ry + 4.0 + hsh(ci, 433) * 5.0;
            self.root_tw(&[(gx - 1.6 * s, ry), (gx + 0.3 * s, ry + 2.0), (gx - 0.2 * s, (ry + end) / 2.0), (gx + 0.5 * s, end)], 1.3, 0.6, 0.0);
            if hsh(ci, 434) > 0.45 { self.fine2(gx - 0.8, end - 1.5, MOSS[2]); self.fine2(gx + 0.7, end - 2.5, MOSS[1]); } }
        self.rw_cistern_still(rw);
    }
    /// a device px at (x, y) std px
    fn fine2(&mut self, x: f32, y: f32, c: Rgb) { let k = self.k as f32; self.cv.set((x * k).floor() as i32, (y * k).floor() as i32, c); }

    fn rw_kiln_still(&mut self, kn: &Kiln, y0: i32, ci: i32) {
        let (c, kf) = (if kn.p { CLAY } else { POT }, self.k as f32); let hd = self.k == 2; let cx = kn.cx(); let px = 1.0 / kf;
        // the flue: clay pipe up through the floor over it, a collar at each end
        let fw = if kn.p { 1.5 } else { 1.0 };
        self.each((kn.x, y0 - 2, kn.x + kn.w, kn.top + 2), |p, x, y, _, _| { let d = (x - cx) / fw; let coll = (y - y0 as f32 + 1.0).abs() < 0.5 || (y - kn.top as f32 + 0.5).abs() < 0.5;
            let d = if coll { d * fw / (fw + 1.0) } else { d }; if d.abs() < 1.0 { *p = if coll { c[3 - (d > -0.2) as usize - (d > 0.5) as usize] } else if d < -0.35 { c[2] } else if d < 0.4 { c[1] } else { c[0] }; } });
        self.each((kn.x - 1, kn.top, kn.x + kn.w + 1, kn.foot), |p, x, y, gx, gy| {
            let Some((nx, v)) = kn.clay(x, y) else { return };
            let m = kn.in_mouth(x, y, 0.0);
            if m <= 1.0 { *p = mix(hx(0x0c0605), hx(0x1e0d0b), (v * 2.0).min(1.0)); return; }
            // the mouth's rim: stones round the arch
            if kn.in_mouth(x, y, 1.0) <= 1.0 { let a = (y - kn.foot as f32 + kn.mouth().1 * 0.45).atan2(x - cx); let s = ((a * 2.6).floor() as i32).rem_euclid(2); *p = mix(c[2 + s as usize], hx(0x8a8078), 0.45); return; }
            // round: lit from the upper left, in four tones; coils the potter left
            let l = -nx * 0.62 + (v - 0.45) * 0.9 + (hsh(gx * 7 + ci, gy * 3) - 0.5) * if hd { 0.22 } else { 0.12 };
            let mut q = if l > 0.5 { c[3] } else if l > 0.02 { c[2] } else if l > -0.42 { c[1] } else { c[0] };
            let rows = kn.foot as f32 - y; if hd && (rows % 2.0) < px && nx.abs() < 0.9 { q = mix(q, c[0], 0.28); }
            if nx.abs() > 1.0 - 1.4 * px / (kn.w as f32 / 2.0) { q = mix(q, c[0], 0.7); }
            // a performance core's wears a copper band
            if kn.p && (rows - kn.tall() * 0.66).abs() < 0.5 { q = if (gx + gy).rem_euclid(3 * kf as i32) == 0 { hx(0xd0988a) } else if l > 0.1 { hx(0xb06a5a) } else { hx(0x7a4034) }; }
            *p = q;
        });
        // moss on its shoulder, hanging a px or two down the shaded side
        let s = if hsh(ci, 441) > 0.4 { -1.0 } else { 1.0 }; let many = 0.35 + 0.5 * hsh(ci, 442);
        self.each((kn.x - 1, kn.top, kn.x + kn.w + 1, kn.foot), |p, x, y, gx, gy| { let Some((nx, v)) = kn.clay(x, y) else { return }; if kn.in_mouth(x, y, 1.0) <= 1.0 { return; }
            let edge = nx * s; let deep = 0.80 - 0.18 * hsh(gx / kf as i32, ci + 443) - 0.12 * edge.max(0.0);
            if v > deep && edge > -0.35 && hsh(gx + ci * 31, gy) < many + 0.25 * edge { *p = MOSS[if v > 0.9 { 2 } else if hsh(gy, gx) > 0.5 { 1 } else { 0 }]; } });
    }

    /// The swap cistern's oak: a tub with copper hoops round a pane of glass.
    fn rw_cistern_still(&mut self, rw: &Rw) {
        let (cx0, cx1, ct, cb) = cistern(rw);
        for (a, b) in [(cx0 - 2, cx0), (cx1, cx1 + 2)] { self.r(a, ct - 1, b, cb + 1, WOOD[1]); self.r(a, ct - 1, a + 1, cb + 1, WOOD[2]); for y in [ct + 1, cb - 3] { self.r(a, y, b, y + 1, hx(0x8a5446)); self.p1(a, y, hx(0xb87a68)); } }
        self.r(cx0 - 2, ct - 2, cx1 + 2, ct - 1, WOOD[3]); self.r(cx0 - 2, ct - 1, cx1 + 2, ct, WOOD[1]); self.r(cx0 - 2, cb, cx1 + 2, cb + 1, WOOD[0]);
        self.r(cx0, ct, cx1, cb, GLASS_IN);
        for j in 0..3 { let x = cx0 - 2 + (hsh(j, 451) * (cx1 - cx0) as f32) as i32; self.p1(x, ct - 2, MOSS[1]); self.p1(x + 1, ct - 2, MOSS[2]); }
    }

    // ------------------------------------------------------------ a frame of it: the water, the heat and the fires
    fn rw_boiler(&mut self, cx: &Cx) {
        let rw = cx.rw; let (x0, y1) = (rw.boil.0, rw.boil.3); let t = self.t; let m = cx.m;
        // the cistern: swap in use
        let (cx0, cx1, ct, cb) = cistern(rw); let tall = (cb - ct) as f32; let lv = cb as f32 - tall * (m.swap / m.swap_tot).clamp(0.0, 1.0); let one = 1.0 / self.k as f32;
        let slow = (t * 8.0).floor() / 8.0; // (its ripples step 8 times a second, like the workers)
        self.each((cx0, ct, cx1, cb), |p, x, y, _, _| { let s = lv + ((x as f64 * 0.8 + slow * 1.5).sin() * 0.5) as f32 * one; if y < s { if x > cx1 as f32 - 1.0 && (y as i32 - ct) % 3 == 2 { *p = GLASS_MID; } return; }
            let d = (y - s) / tall; *p = if y < s + one * 1.2 { hx(0x9adcec) } else if y < s + 1.0 + one { hx(0x4a9ec0) } else { mix(hx(0x2f7698), hx(0x1d4f6c), (d * 1.6).min(1.0)) };
            if x < cx0 as f32 + 1.0 { *p = mix(*p, GLASS_LIT, 0.25); } if x > cx1 as f32 - 1.0 && (y as i32 - ct) % 3 == 2 { *p = GLASS_LIT; } });
        // the pump: works while it swaps
        let (px, py) = (cx1 - 6, ct - 3); let pu = if m.swapping > 0.0 { ((t * 2.5).sin() * 0.5 + 0.5) as f32 } else { 0.3 };
        self.r(px, py, px + 2, ct - 1, WOOD[2]); self.ln((px as f32 + 1.0, py as f32), (px as f32 - 8.0, py as f32 - 1.0 - pu * 3.0), WOOD[3], 0.8);
        if m.swapping > 0.0 { for j in 0..3 { let u = ((t * 1.5) + j as f64 / 3.0).fract() as f32; self.pa1(px + 1, ct + 1 + (u * (lv - ct as f32)) as i32, hx(0xa8e0f0), 0.9); } }
        self.soil_words(cx0 - 1, y1 - 4, &[("swap", STONE_T), (&format!("{:.1}/{:.0}G", m.swap, m.swap_tot), if m.swapping > 0.0 { ALERT } else { STONE_N })]);
        // the kilns: the heat in the clay is the core's own load; the fire burns at least as the
        // strain says (ember beds at 0, up into the flues on fire)
        let h = m.heat.clamp(0.0, 3.0);
        for (ci, (kn, &(_, load))) in kilns(rw, m.cores.iter().map(|c| c.0)).iter().zip(&m.cores).enumerate() { self.rw_kiln(kn, load.clamp(0.0, 1.0), load.max(0.25 + 0.25 * h), ci); }
        let fx0 = x0 + if small(rw) { 34 } else { 46 };
        let np = m.cores.iter().filter(|c| c.0).count(); let pe = if np == m.cores.len() { format!("{np} cores") } else { format!("{np}P {}E", m.cores.len() - np) };
        self.soil_words(fx0, y1 - 4, &[("cpu", STONE_T), (&format!("{:.0}%", m.cpu * 100.0), if m.cpu > 0.75 { ALERT } else { STONE_N }), ("load", STONE_T), (&format!("{:.1}", m.load), STONE_N), ("procs", STONE_T), (&m.procs.to_string(), STONE_N), (&pe, STONE_T)]);
    }

    /// One kiln alight: the clay hot up to `load`, a fire of `fire` in its mouth.
    fn rw_kiln(&mut self, kn: &Kiln, load: f32, fire: f32, ci: usize) {
        let (cx, foot, tall) = (kn.cx(), kn.foot as f32, kn.tall()); let (hw, mh) = kn.mouth(); let one = 1.0 / self.k as f32; let heat = self.heat;
        // (flames are drawn on twos, 12 a second, as hand-drawn fire is)
        let t = (self.t * 12.0).floor() / 12.0; let c0 = ci as f32 * 1.7;
        // the tongues: ×0.45 of the fire at level 0, ×0.75, ×1, ×1.2 on fire
        let reach = (mh - one) * fire.clamp(0.0, 1.0) * ramp(heat, &[(0.0, 0.6), (1.0, 0.95), (2.0, 1.1), (3.0, 1.2)]);
        let wave = |x: f32| -> f32 { let (a, b) = ((x * 2.3 + c0 + t as f32 * 7.0).sin(), (x * 1.1 - c0 - t as f32 * 4.3).sin()); 0.72 + 0.2 * a + 0.12 * b };
        let hot = load * tall;
        self.each((kn.x - 1, kn.top, kn.x + kn.w + 1, kn.foot), |p, x, y, gx, _| {
            let m = kn.in_mouth(x, y, 0.0); let up = foot - y;
            if m <= 1.0 {
                let dx = ((x - cx) / hw).abs(); let fh = reach * wave(x) * (1.0 - 0.75 * dx.powi(2)); let u = up / fh.max(0.01);
                // the ember bed under the fire never goes dark
                if up < 1.0 { let g = ((t * 1.3 + gx as f64 * 1.9 + ci as f64).sin() * 0.5 + 0.5) as f32; *p = mix(hx(0x7a1426), hx(0xf0606a), g * (0.25 + 0.75 * fire)); }
                if u < 1.0 && up >= one { *p = if u < 0.45 && dx < 0.5 { hx(0xffe4dc) } else if u < 0.72 { hx(0xf2646a) } else { hx(0xa8203e) }; }
                else if up >= 1.0 { *p = mix(*p, hx(0x8a1c30), 0.35 * fire * (1.0 - up / (mh + 1.0)).max(0.0)); }
                return;
            }
            let Some((nx, _)) = kn.clay(x, y) else { return };
            if kn.in_mouth(x, y, 1.0) <= 1.0 { *p = mix(*p, HOT[1], 0.18 + 0.42 * fire * (1.0 - up / (mh + 2.5)).max(0.0)); return; }
            // the clay glows up to the load, hottest low down and in the middle, with a bright edge
            let over = hot - up; if over < -0.5 { return; }
            if over < 1.0 { *p = mix(*p, HOT[1], (if over < 0.0 { 0.28 } else { 0.62 }) * (1.0 - 0.35 * nx * nx)); }
            else { *p = mix(*p, HOT[0], (0.30 + 0.34 * (1.0 - up / tall)) * (1.0 - 0.45 * nx * nx)); }
        });
        // its light on the hearth before it; past 70% it spills up out of the mouth
        self.each((kn.x, kn.foot, kn.x + kn.w, kn.foot + 1), |p, x, _, _, _| { let d = 1.0 - ((x - cx) / (kn.w as f32 * 0.5)).powi(2); *p = mix(*p, HOT[0], (0.2 + 0.5 * fire) * d.max(0.0)); });
        if fire > 0.7 { self.glow(cx, foot - mh, 5.0 + 6.0 * (fire - 0.7) / 0.3, hx(0xc8405a), 0.05 + 0.10 * (fire - 0.7) / 0.3); }
        // sparks up the flue when it is flat out
        if load > 0.9 { for j in 0..2 { let u = ((t * 1.4) + j as f64 * 0.5 + ci as f64 * 0.21).fract() as f32; let (sx, sy) = (cx + (u * 6.0 + c0).sin() * 1.2, kn.top as f32 - u * 4.5); let k = self.k as f32; self.cv.blend((sx * k) as i32, (sy * k) as i32, hx(0xffd0c8), 1.0 - u); } }
    }
}
/// the cistern's glass, std px: left, right, top, bottom
fn cistern(rw: &Rw) -> (i32, i32, i32, i32) { let (x0, y0, _, y1) = rw.boil; (x0 + 4, x0 + if small(rw) { 28 } else { 38 }, y0 + 5, y1 - 5) }

// ------------------------------------------------------------ the engine room's boiler, in the same clay
/// The boiler: where its drum stands (std px): middle, top, foot; it is 22 wide.
fn drum(q: &Rm4) -> (i32, i32, i32) { (q.x0 + 20, q.ceil + 8, q.ceil + 8 + 17) }
impl Sc {
    /// A pot-bellied clay boiler up on a brick foot, two copper bands round it, roots holding it, a
    /// pipe out of its crown into the line and a whistle; a round stove door with the fire behind it.
    fn rw_drum_still(&mut self, q: &Rm4) {
        let (cx, top, foot) = drum(q); let (c, f, kf) = (q.ceil, q.fy, self.k as f32); let hd = self.k == 2; let one = 1.0 / kf; let x = cx as f32 + 0.5;
        // its foot: a brick plinth down to the floor, an ash hole in it
        self.each((cx - 8, foot - 1, cx + 9, f), |p, px, py, gx, gy| { let row = (py - foot as f32).div_euclid(3.0); let m = (py - foot as f32).rem_euclid(3.0) < one || (px + row * 2.5).rem_euclid(5.0) < one; let n = hsh((px + row * 2.5).div_euclid(5.0) as i32 + 40, row as i32 + 9);
            *p = if m { hx(0x1e1614) } else { mix(hx(0x4a3430), hx(0x5e423a), n * 0.8 + 0.2 * hsh(gx, gy)) }; });
        // the pipe from its crown to the ceiling, with a brass collar and the whistle beside it
        self.r(cx - 1, c, cx + 2, top + 1, CLAY[1]); self.r(cx - 1, c, cx, top + 1, CLAY[2]); self.r(cx + 1, c, cx + 2, top + 1, CLAY[0]); self.r(cx - 2, top - 1, cx + 3, top, CLAY[3]); self.r(cx - 2, c + 2, cx + 3, c + 3, OLD_BRASS[2]);
        self.r(cx + 5, top - 4, cx + 6, top + 2, OLD_BRASS[1]); self.r(cx + 4, top - 5, cx + 7, top - 4, OLD_BRASS[2]);
        // the belly
        let (hh, hw) = ((foot - top) as f32 / 2.0, 11.0f32); let my = top as f32 + hh;
        self.each((cx - 12, top, cx + 13, foot), |p, px, py, gx, gy| {
            let (nx, ny) = ((px - x) / hw, (py - my) / hh); let d = (nx.abs().powf(2.4) + ny.abs().powf(2.4)).powf(1.0 / 2.4); if d > 1.0 { return; }
            let l = -nx * 0.65 - ny * 0.6 + (hsh(gx * 7, gy * 3) - 0.5) * if hd { 0.22 } else { 0.12 };
            let mut q = if l > 0.55 { CLAY[3] } else if l > 0.05 { CLAY[2] } else if l > -0.45 { CLAY[1] } else { CLAY[0] };
            if hd && (foot as f32 - py).rem_euclid(2.0) < one && d < 0.9 { q = mix(q, CLAY[0], 0.25); }
            if d > 1.0 - 1.2 * one / hh { q = mix(q, INK, 0.45); }
            for b in [-0.52f32, 0.55] { if (ny - b - nx * nx * 0.06).abs() < 0.5 / hh { q = if (gx).rem_euclid(4 * kf as i32) == 0 { hx(0xd8a08c) } else if l > 0.1 { hx(0xb87462) } else { hx(0x7a463a) }; } }
            *p = q; });
        // the stove door: a ring of iron round a dark mouth (its fire: `rw_drum`)
        self.each((cx - 5, top + 3, cx + 6, foot - 2), |p, px, py, _, _| { let d = (px - x).hypot(py - my - 0.4) / 3.6; if d < 0.72 { *p = hx(0x14090a); } else if d < 1.0 { *p = if px - x + py - my < -1.0 { hx(0x8a8078) } else { hx(0x4a4340) }; } });
        // moss on its shoulder, and a root that came in through the wall and round it
        self.each((cx - 12, top, cx + 1, top + 6), |p, px, py, gx, gy| { let (nx, ny) = ((px - x) / hw, (py - my) / hh); if nx.abs().powf(2.4) + ny.abs().powf(2.4) < 1.0 && ny < -0.62 + 0.2 * hsh(gx / kf as i32, 77) && hsh(gx + 5, gy + 3) < 0.62 { *p = MOSS[if ny < -0.85 { 2 } else { 1 }]; } });
        let (l, t, b) = (q.x0 as f32 + 3.0, top as f32, foot as f32);
        self.root_tw(&[(l, t + 2.0), (l + 3.5, t + 7.0), (l + 5.5, t + 12.0), (x - 4.0, b - 0.5), (x + 5.0, b + 0.2), (x + 10.5, b - 3.0), (x + 12.0, b - 7.0)], 2.2, 0.8, 0.0);
    }
    /// its fire: the engine room's share of the machine's load
    fn rw_drum(&mut self, q: &Rm4, cpu: f32) {
        let (cx, top, foot) = drum(q); let (x, my) = (cx as f32 + 0.5, (top + foot) as f32 / 2.0 + 0.4); let t = (self.t * 12.0).floor() as f32 / 12.0; let cpu = 0.3 + 0.7 * cpu.clamp(0.0, 1.0);
        self.each((cx - 3, top + 3, cx + 4, foot - 2), |p, px, py, _, _| { let d = (px - x).hypot(py - my) / 3.6; if d >= 0.72 { return; }
            let up = (my + 2.6 - py) / 5.2; let fh = cpu * (0.75 + 0.2 * (px * 2.1 + t * 7.0).sin() + 0.12 * (px * 1.2 - t * 4.1).sin()) * (1.0 - 0.1 * (px - x).powi(2)); let u = up / fh.max(0.01);
            *p = if u < 0.4 { hx(0xffe4dc) } else if u < 0.72 { hx(0xf2646a) } else if u < 1.0 { hx(0xa8203e) } else { mix(hx(0x14090a), hx(0x7a1426), 0.5 * cpu) }; });
        self.glow(x, my, 7.0 + 3.0 * cpu, hx(0xc8405a), 0.06 + 0.10 * cpu);
    }
}
