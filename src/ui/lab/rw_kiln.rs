// The machine under the rooms: a vaulted cellar the length of the house. From the left: the swap
// cistern, a kiln for each CPU core, the GPU's crystals, then the still that keeps the day's tokens
// (`rw_still.rs`). What never moves (the cellar, the clay, the roots, the staves) is painted once
// with the rest of the ground (`rw_band_still`); a frame adds the fires, the light they throw and
// the water (`rw_boiler`).
//
// The kilns are a bar chart. Every one has the same tall window, and its fire stands in it as
// high as the core's load (the window's top: 100%; a pale stone either side: 50%). The fire's
// colour says it again: embers of violet, then rose, then coral with a white heart; flat out, it
// comes out of the chimney. Which kind of core: a performance core's is a broad bottle of red
// clay with a copper band; an efficiency core's is slim, under a running celadon glaze.

/// red clay, dark to lit (its hue stays under the waiters' amber)
const CLAY: [Rgb; 4] = [hx(0x40241a), hx(0x6b3d2e), hx(0x925843), hx(0xb67a60)];
/// the kilns' clay, cold: plum in the shade, rose in the light, so the fires are the red things
const KCLAY: [Rgb; 4] = [hx(0x2c1a26), hx(0x533040), hx(0x7d4a54), hx(0xa87474)];
/// celadon glaze
const GLAZE: [Rgb; 4] = [hx(0x16282e), hx(0x295055), hx(0x427a7a), hx(0x86b8ae)];
const MOSS: [Rgb; 3] = [hx(0x2f4a20), hx(0x46682c), hx(0x6a8f3e)];
/// the cellar's stone: its joints, its blocks, the lit edge of one
const CELL: [Rgb; 4] = [hx(0x100d1a), hx(0x1c182c), hx(0x262140), hx(0x3a3358)];
/// the fire by how hot it is (0, 0.35, 0.7, 1): its edge, its body, its heart
const FIRE: [[Rgb; 3]; 4] = [[hx(0x3c1c58), hx(0x7a3c9c), hx(0xc894e8)], [hx(0x7a1c58), hx(0xd04488), hx(0xffa8c4)], [hx(0xa01c40), hx(0xf4506a), hx(0xffd0cc)], [hx(0xb8203c), hx(0xff6a70), hx(0xfff2ee)]];
fn fire_c(h: f32) -> [Rgb; 3] {
    let h = h.clamp(0.0, 1.0); let (i, u) = if h < 0.35 { (0, h / 0.35) } else if h < 0.7 { (1, (h - 0.35) / 0.35) } else { (2, (h - 0.7) / 0.3) };
    std::array::from_fn(|j| mix(FIRE[i][j], FIRE[i + 1][j], u))
}

/// One core's kiln, std px: its left, its width, the lip of its chimney, its foot, its window's height.
#[derive(Clone, Copy)]
struct Kiln { x: i32, w: i32, top: i32, foot: i32, open: i32, p: bool }

/// The rows of the machine (std px): where things stand, and its one row of words under them.
fn hearth(rw: &Rw) -> i32 { rw.boil.3 - 5 }
/// where the kilns begin and end: the cistern before them, the GPU's niche after
fn kiln_line(rw: &Rw) -> (i32, i32) { (cistern(rw).1 + 5, gem_at(rw).0 - 2) }
fn kilns(rw: &Rw, cores: impl Iterator<Item = bool>) -> Vec<Kiln> {
    let (y0, foot) = (rw.boil.1, hearth(rw)); let tall = foot - y0; let top = y0 + 2 + tall / 9;
    // (one window height for every core: their fires compare)
    let open = foot - top - if tall < 20 { 4 } else { 6 };
    kiln_spots(rw, cores).into_iter().map(|(x, w, p)| Kiln { x, w, top, foot, open, p }).collect()
}
/// How broad `np` fast and `ne` slow cores' kilns can be on the line, and the gap between them;
/// None: there are too many to stand on it.
fn kiln_size(rw: &Rw, np: i32, ne: i32) -> Option<(i32, i32)> {
    let (x0, x1) = kiln_line(rw);
    (3..=18).rev().flat_map(|p| [(p, 2), (p, 1)]).find(|&(p, g)| kiln_wide(np, ne, p, g) <= x1 - x0 && (g == 2 || p < 12))
}
fn kiln_slim(p: i32) -> i32 { if p >= 9 { p * 3 / 4 } else { (p - 1).max(3) } }
fn kiln_wide(np: i32, ne: i32, p: i32, g: i32) -> i32 { np * (p + g) + ne * (kiln_slim(p) + g) + 2 }
/// How many cores share a kiln: one each as long as they fit, then 2, 4, 8 … (none is left out,
/// and the kilns are broad enough again to read their fires).
fn kiln_share(rw: &Rw, (np, ne): (usize, usize)) -> usize {
    if kiln_size(rw, np as i32, ne as i32).is_some() { return 1; }
    (1..12).map(|i| 1 << i).find(|&s| kiln_size(rw, np.div_ceil(s) as i32, ne.div_ceil(s) as i32).is_some_and(|k| k.0 >= 5)).unwrap_or(1 << 12)
}
/// Which cores each kiln burns for (the fast ones come first): fast?, from, to.
fn kiln_cores((np, ne): (usize, usize), share: usize) -> Vec<(bool, usize, usize)> {
    let of = |p: bool, a: usize, b: usize| (a..b).step_by(share.max(1)).map(move |i| (p, i, (i + share.max(1)).min(b)));
    of(true, 0, np).chain(of(false, np, np + ne)).collect()
}
/// Where each kiln stands along the line: left, width, whether it is a fast core's.
/// They are as broad as the line has room for, however many there are.
fn kiln_spots(rw: &Rw, cores: impl Iterator<Item = bool>) -> Vec<(i32, i32, bool)> {
    let cores: Vec<bool> = cores.collect(); let (x0, x1) = kiln_line(rw); let np = cores.iter().filter(|p| **p).count() as i32; let ne = cores.len() as i32 - np;
    let (w, gap) = kiln_size(rw, np, ne).unwrap_or((3, 0));
    // (a breath of space between the two families; what is left over, at both ends)
    let mut x = x0 + ((x1 - x0 - kiln_wide(np, ne, w, gap)) / 2).max(0); let mut v = vec![]; let mut last = None;
    for p in cores { if last == Some(!p) { x += 2; } last = Some(p); let kw = if p { w } else { kiln_slim(w) }; if x + kw > x1 { break; } v.push((x, kw, p)); x += kw + gap; }
    v
}

impl Kiln {
    fn cx(&self) -> f32 { self.x as f32 + self.w as f32 / 2.0 }
    fn tall(&self) -> f32 { (self.foot - self.top) as f32 }
    /// half as wide as its clay is at `y`; None over the lip or under the foot
    fn girth(&self, y: f32) -> Option<f32> {
        let v = (self.foot as f32 - y) / self.tall(); if !(0.0..1.0).contains(&v) { return None; }
        // a bottle: straight to the window's shoulder, then in to the neck, and out at the lip
        let (full, neck) = (self.w as f32 / 2.0, (self.w as f32 * 0.17).max(1.0)); let sh = (self.open as f32 - 2.0) / self.tall();
        if self.foot as f32 - y > self.tall() - 1.0 { return Some(neck + 1.0); }
        Some(if v < sh { full * if self.p { 0.95 + 0.05 * (v / sh * 3.1).sin() } else { 0.9 + 0.1 * (v / sh * 3.1).sin() } } else { let u = ((v - sh) / (0.93 - sh)).min(1.0); let e = (1.0 - u * u).max(0.0); neck + (full - neck) * e.powf(if self.p { 0.9 } else { 0.6 }) })
    }
    /// is (x, y) on the clay? How far across it (-1..1) and how high (0 the foot, 1 the lip)
    fn clay(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let nx = (x - self.cx()) / self.girth(y)?.max(0.01); (nx.abs() <= 1.0).then_some((nx, (self.foot as f32 - y) / self.tall()))
    }
    /// the window's half width
    fn half(&self) -> f32 { (self.w as f32 / 2.0 - if self.w >= 13 { 2.5 } else if self.w >= 9 { 1.5 } else { 1.0 }).max(0.5) }
    /// how far (x, y) is out from the middle of the window, 1 at its edge (an arch on two posts)
    fn in_mouth(&self, x: f32, y: f32, grow: f32) -> f32 {
        let (hw, h) = (self.half() + grow, self.open as f32 + grow); let up = self.foot as f32 - y; let dx = (x - self.cx()).abs() / hw; let arch = hw.min(4.0); let spring = h - arch;
        if up < 0.0 { 9.0 } else if up <= spring { dx } else { dx.hypot((up - spring) / arch) }
    }
}

impl Sc {
    /// Every scene px of a std rect, with its middle in std px.
    fn each(&mut self, (x0, y0, x1, y1): (i32, i32, i32, i32), mut f: impl FnMut(&mut Rgb, f32, f32, i32, i32)) {
        let (k, w, h) = (self.k, self.cv.w, self.cv.h); let kf = k as f32;
        for y in (y0 * k).max(0)..(y1 * k).min(h) { for x in (x0 * k).max(0)..(x1 * k).min(w) { f(&mut self.cv.px[(y * w + x) as usize], (x as f32 + 0.5) / kf, (y as f32 + 0.5) / kf, x, y); } }
    }

    /// The machine as it stands, cold: for the ground's picture.
    fn rw_band_still(&mut self, rw: &Rw, cores: &[bool]) {
        if !rw.mech { return; }
        self.rw_cellar(rw);
        let foot = hearth(rw); let ks = kilns(rw, cores.iter().copied());
        for (ci, kn) in ks.iter().enumerate() { self.rw_kiln_still(kn, ci as i32); }
        // the roots of the garden hold the line: one along under the floor, rootlets down between
        // the kilns, and what grows on them
        if let (Some(a), Some(b)) = (ks.first(), ks.last()) {
            let y0 = rw.boil.1 as f32; let (ka, kb) = (a.x as f32, (b.x + b.w) as f32); let ry = y0 + 1.4; let mut pts = vec![(ka - 8.0, y0 - 1.0), (ka - 3.0, ry)]; let mut x = ka + 4.0; let mut i = 0;
            while x < kb { pts.push((x, ry + (hsh(i, 411) - 0.5) * 1.4)); x += 9.0 + 5.0 * hsh(i, 412); i += 1; }
            pts.push((kb + 3.0, ry)); pts.push((kb + 8.0, y0 - 1.0)); self.root_tw(&pts, 2.2, 1.2, 0.0);
            for (ci, w) in ks.windows(2).enumerate() { let ci = ci as i32; if hsh(ci, 431) < 0.4 { continue; }
                let gx = (w[0].x + w[0].w + w[1].x) as f32 / 2.0; let s = if hsh(ci, 432) > 0.5 { 1.0 } else { -1.0 }; let end = ry + 3.0 + hsh(ci, 433) * 4.0;
                self.root_tw(&[(gx - 1.6 * s, ry), (gx + 0.3 * s, ry + 1.8), (gx - 0.2 * s, (ry + end) / 2.0), (gx + 0.5 * s, end)], 1.2, 0.5, 0.0);
                if hsh(ci, 434) > 0.45 { self.fine2(gx - 0.8, end - 1.5, MOSS[2]); self.fine2(gx + 0.7, end - 2.5, MOSS[1]); } }
        }
        // the flagstones everything stands on
        let mut sx = 0; let mut i = 0; while sx < rw.w { let w = 4 + (hsh(i, 421) * 5.0) as i32; let c = mix(hx(0x3a3550), hx(0x4c4666), hsh(i, 422)); self.r(sx, foot, sx + w, foot + 1, c); self.p1(sx + w - 1, foot, CELL[0]); sx += w; i += 1; }
        self.rw_gems_still(rw); self.rw_cistern_still(rw); if rw.still { self.rw_still_still(rw); }
    }
    /// The cellar: blue-violet stone in courses, deepest behind the words, in the shade of the
    /// floor over it; here and there a lit block, a mossy one, a root's end.
    fn rw_cellar(&mut self, rw: &Rw) {
        let (x0, y0, _, y1) = rw.boil; let x1 = rw.w; let hd = self.k == 2; let one = 1.0 / self.k as f32; let foot = hearth(rw);
        self.each((x0, y0, x1, y1), |p, x, y, gx, gy| {
            if y > foot as f32 { *p = hx(0x0d0a14); return; }
            let row = ((y - y0 as f32) / 4.0).floor(); let off = if row as i32 % 2 == 0 { 0.0 } else { 3.5 }; let col = ((x + off) / 7.0).floor(); let (u, v) = ((x + off) - col * 7.0, (y - y0 as f32) - row * 4.0);
            let n = hsh(col as i32 + 7, row as i32 * 5 + 3); let mut c = mix(CELL[1], CELL[2], n);
            if u < one || v < one { c = mix(c, CELL[0], if hd { 0.8 } else { 0.5 }); } else if v < 2.0 * one && n > 0.35 { c = mix(c, CELL[3], 0.35 + 0.4 * (n - 0.35)); }
            if n > 0.93 && v > 1.0 { c = mix(c, hx(0x34503c), 0.45); }
            c = mix(c, CELL[0], 0.10 * hsh(gx, gy));
            // (the floor over it keeps the light off)
            let d = y - y0 as f32; if d < 3.0 { c = mix(c, hx(0x07060c), 0.65 * (1.0 - d / 3.0)); }
            *p = c;
        });
    }
    /// a device px at (x, y) std px
    fn fine2(&mut self, x: f32, y: f32, c: Rgb) { let k = self.k as f32; self.cv.set((x * k).floor() as i32, (y * k).floor() as i32, c); }

    fn rw_kiln_still(&mut self, kn: &Kiln, ci: i32) {
        let (c, kf) = (if kn.p { KCLAY } else { GLAZE }, self.k as f32); let hd = self.k == 2; let cx = kn.cx(); let one = 1.0 / kf; let foot = kn.foot as f32; let open = kn.open as f32;
        self.each((kn.x - 1, kn.top, kn.x + kn.w + 1, kn.foot), |p, x, y, gx, gy| {
            let Some((nx, v)) = kn.clay(x, y) else { return }; let up = foot - y;
            if kn.in_mouth(x, y, 0.0) <= 1.0 { // the dark inside: its own back wall, just to be seen
                let b = if hd && ((up * 2.0) as i32 % 4 == 0 || ((x * 2.0) as i32 + (up / 2.0) as i32 * 3) % 6 == 0) { 0.0 } else { 1.0 }; *p = mix(hx(0x0a0610), hx(0x190e1e), b * (0.4 + 0.6 * up / open)); return; }
            // round: lit from the upper left, in four tones; coils the potter left
            let l = -nx * 0.7 + (v - 0.5) * 0.7 + (hsh(gx * 7 + ci, gy * 3) - 0.5) * if hd { 0.22 } else { 0.1 };
            let mut q = if l > 0.5 { c[3] } else if l > 0.02 { c[2] } else if l > -0.42 { c[1] } else { c[0] };
            if hd && kn.p && (up % 2.0) < one && nx.abs() < 0.9 { q = mix(q, c[0], 0.3); }
            // the glaze ran down and stopped short of the foot: bare biscuit under it
            if !kn.p { let run = 2.0 + 1.6 * hsh((x * 0.9) as i32, ci + 455); if up < run { q = mix(hx(0x4a3c48), hx(0x2a2230), (nx + 0.4).clamp(0.0, 1.0)); } else if up < run + one * 1.5 { q = mix(q, c[3], 0.4); } else if l > 0.75 { q = hx(0xd0ece0); } }
            if nx.abs() > 1.0 - 1.4 * one / (kn.w as f32 / 2.0) { q = mix(q, hx(0x0c0812), 0.55); }
            // a performance core's wears a copper band over its window
            if kn.p && (up - open - 1.5).abs() < 0.5 { q = if (gx + gy).rem_euclid(3 * kf as i32) == 0 { hx(0xe0a094) } else if l > 0.1 { hx(0xb06a5a) } else { hx(0x7a4034) }; }
            // half way up, a pale stone either side of the window
            if (up - open / 2.0).abs() < 0.5 && kn.in_mouth(x, y, 1.0) <= 1.0 { q = hx(0xb0a8b8); }
            // the chimney's lip
            if up > kn.tall() - 1.0 { q = if nx < 0.2 { c[3] } else { c[1] }; }
            *p = q;
        });
        // moss on its shoulder, hanging a px or two down the shaded side
        if kn.w < 5 || !kn.p && hsh(ci, 440) > 0.4 { return; }
        let s = if hsh(ci, 441) > 0.4 { -1.0 } else { 1.0 }; let (a, b) = ((open + 0.6) / kn.tall(), 0.9);
        self.each((kn.x - 1, kn.top, kn.x + kn.w + 1, kn.foot), |p, x, y, gx, gy| { let Some((nx, v)) = kn.clay(x, y) else { return }; if kn.in_mouth(x, y, 1.0) <= 1.0 { return; }
            let edge = nx * s; let deep = a - 0.16 * hsh(gx / kf as i32, ci + 443) * edge.max(0.0);
            if v > deep && v < b && edge > 0.0 && hsh(gx + ci * 31, gy) < 0.35 + 0.5 * edge { *p = MOSS[if v > 0.82 { 2 } else if hsh(gy, gx) > 0.5 { 1 } else { 0 }]; } });
    }

    // ------------------------------------------------------------ a frame of it: the water, the heat and the fires
    fn rw_boiler(&mut self, cx: &Cx) {
        let rw = cx.rw; let y1 = rw.boil.3; let m = cx.m;
        if !rw.mech { return; }
        self.rw_cistern(cx);
        self.tp(cistern(rw).0 - 1, y1 - 4, &format!("swap {:.1}/{:.0}G", m.swap, m.swap_tot), if m.swapping > 0.0 { ALERT } else { SEC }, 0.0);
        let ks = kilns(rw, m.cores.iter().map(|c| c.0));
        for (ci, (kn, &(_, load))) in ks.iter().zip(&m.cores).enumerate() { let load = load.clamp(0.0, 1.0); self.on_step(SLOT_KILNS + ci, 12.0, (kn.x - 2, rw.boil.1, kn.x + kn.w + 2, kn.foot + 1), |s| s.rw_kiln(kn, load, ci, rw.boil.1)); }
        if !self.calm { for (ci, (kn, &(_, load))) in ks.iter().zip(&m.cores).enumerate() { self.rw_kiln_smoke(kn, load.clamp(0.0, 1.0), ci, rw.boil.1); } }
        let (fx0, end) = (kiln_line(rw).0 / 2 * 2, gem_at(rw).0);
        let (gpu, long) = (gpu_word(rw, m.gpu).1, format!("cpu {:.0}% · load {:.1} · {} procs", m.cpu * 100.0, m.load, m.procs));
        // (a narrow line says less)
        let cut = |n: usize| long.match_indices(" · ").nth(n).map_or(long.as_str(), |q| &long[..q.0]); let s = [&long, cut(1), cut(0)].into_iter().find(|s| fx0 + 2 * s.chars().count() as i32 + 2 <= gpu).unwrap_or(cut(0)); let c = if m.cpu > 0.75 { ALERT } else { SEC }; self.tp(fx0, y1 - 4, s, c, 0.0);
        // the cores by their kinds, and how many share a kiln where that has room
        let ((np, ne), (f, l)) = (m.n, m.kinds.letters()); let pe = if ne == 0 { format!("{np} cores") } else { format!("{np}{f} {ne}{l}") };
        let share = if m.cores.len() < np + ne { format!(" · {} a kiln", kiln_share(rw, m.n)) } else { String::new() };
        let px = fx0 + 2 * s.chars().count() as i32 + 4; let fits = |s: &str| px + 2 * s.chars().count() as i32 + 4 < end - 6;
        if let Some(s) = [format!("{pe}{share}"), pe].iter().find(|s| fits(s)) { self.tp(px, y1 - 4, s, FAINT, 0.0); }
        self.rw_gems(cx);
    }

    /// One kiln alight: the fire in its window as high as `load`, the clay beside it hot, its
    /// light on the cellar's wall; past 80% the fire comes up out of the chimney.
    fn rw_kiln(&mut self, kn: &Kiln, load: f32, ci: usize, y0: i32) {
        let (cx, foot, open, hw) = (kn.cx(), kn.foot as f32, kn.open as f32, kn.half()); let one = 1.0 / self.k as f32;
        // (flames are drawn on twos, 12 a second, as hand-drawn fire is)
        let t = ((self.t * 12.0).floor() / 12.0) as f32; let c0 = ci as f32 * 1.7; let [edge, body, heart] = fire_c(load); let breath = 0.5 + 0.5 * (t * 1.1 + c0).sin();
        // the tongues lick a little over and under the load; embers never go out
        let top = (load * open).max(1.6); let lick = (0.35 + 0.1 * top).min(top * 0.4).min(1.6); let s = 4.6 / hw.max(1.5);
        let tip = |x: f32| { let d = x - cx; let (a, b) = ((d * s + c0 + t * 5.0).sin(), (d * s * 0.55 - c0 - t * 7.3).sin()); let dx = (d / hw).abs(); top * (1.0 - (0.34 - 0.2 * load) * dx * dx) + lick * (0.65 * a + 0.45 * b) };
        let white = 0.16 + 0.36 * load; let reach = kn.w as f32 * 0.5 + 2.0; let lit = load * load;
        // (a row's girth and a column's tongue are worked out once)
        let gx0 = (kn.x - 2) * self.k; let tips: Vec<f32> = (0..(kn.w + 4) * self.k).map(|i| tip((gx0 + i) as f32 * one + 0.5 * one)).collect(); let mut row = (f32::NAN, None);
        self.each((kn.x - 2, y0 + 2, kn.x + kn.w + 2, kn.foot), |p, x, y, gx, _| {
            if row.0 != y { row = (y, kn.girth(y)); }
            let up = foot - y; let on = row.1.map(|g: f32| (x - cx) / g.max(0.01)).filter(|n| n.abs() <= 1.0);
            let Some(nx) = on else { // its light on the wall
                let (a, b) = ((x - cx).abs() / reach, (up - top).max(0.0) / 7.0); let d = a * a + b * b; if d < 2.56 { *p = mix(*p, body, (0.09 + 0.03 * breath + 0.30 * lit) * (1.0 - d.sqrt() / 1.6)); } return };
            if kn.in_mouth(x, y, 0.0) <= 1.0 {
                let fh = tips[(gx - gx0) as usize]; let dx = (x - cx) / hw; let u = up / fh.max(0.01);
                if up < 1.0 { let g = ((t * 1.3 + gx as f32 * 1.9 + c0).sin() * 0.5 + 0.5) * 0.6 + 0.4 * breath; *p = mix(body, heart, g * (0.35 + 0.65 * load)); }
                else if u < 1.0 { let q = u * 0.75 + dx * dx * 0.5 + 0.07 * ((x - cx) * 2.1 + up * 1.1 - t * 9.0 + c0).sin() * (0.4 + u); *p = if q < white { heart } else if q < 0.66 { body } else { edge }; }
                else { *p = mix(*p, edge, (0.42 + 0.16 * breath) * (1.0 - (up - fh) / (4.5 + 1.5 * breath + 2.0 * load)).max(0.0)); }
                return;
            }
            // the window's stones catch it, the clay glows up to it
            if kn.in_mouth(x, y, 1.0) <= 1.0 { *p = mix(*p, mix(body, heart, 0.35), (0.12 + 0.5 * load) * (1.0 - (up - top).max(0.0) / 3.0).max(0.0)); return; }
            let over = top - up; let a = (over + 1.5).clamp(0.0, 2.5) / 2.5; if a > 0.0 { *p = mix(*p, body, a * (0.10 + 0.42 * load) * (1.0 - 0.4 * nx * nx)); }
            // (a hot neck)
            else if up > open + 2.0 && load > 0.5 { *p = mix(*p, body, (load - 0.5) * 0.9 * ((up - open - 2.0) / 4.0).min(1.0)); }
        });
        // its light on the flags before it
        self.each((kn.x - 1, kn.foot, kn.x + kn.w + 1, kn.foot + 1), |p, x, _, _, _| { let d = 1.0 - ((x - cx) / (kn.w as f32 * 0.6)).powi(2); *p = mix(*p, body, (0.2 + 0.6 * load) * d.max(0.0)); });
        // out of the chimney: a flame when it is flat out (the smoke: `rw_kiln_smoke`)
        let lip = kn.top as f32;
        let hot = ((load - 0.78) / 0.2).clamp(0.0, 1.0);
        if hot > 0.0 { let nw = (kn.w as f32 * 0.17).max(1.0) + 0.5; let h = hot * (lip - y0 as f32 + 0.5) * (0.85 + 0.15 * (t * 8.0 + c0).sin());
            self.each(((cx - nw) as i32 - 1, y0, (cx + nw) as i32 + 2, kn.top), |p, x, y, _, _| { let u = (lip - y) / h.max(0.01); if u > 1.0 { return; } let d = (x - cx - u * 0.8 * (t * 6.0 + c0).sin()).abs() / (nw * (1.0 - 0.75 * u)); if d < 0.5 && u < 0.6 { *p = heart; } else if d < 1.0 { *p = mix(*p, body, 0.9); } }); }
    }
    /// What goes up out of a kiln's chimney: smoke by the load, and sparks.
    fn rw_kiln_smoke(&mut self, kn: &Kiln, load: f32, ci: usize, y0: i32) {
        let (cx, lip, k, c0) = (kn.cx(), kn.top as f32, self.k as f32, ci as f32 * 1.7); let heart = fire_c(load)[2]; let hot = ((load - 0.78) / 0.2).clamp(0.0, 1.0);
        if load > 0.12 { for j in 0..2 { let u = (self.t * 0.45 + j as f64 * 0.5 + ci as f64 * 0.37).fract() as f32; let (sx, sy) = (cx + (u * 5.0 + c0).sin() * (0.4 + u), lip - 0.5 - u * (lip - y0 as f32)); let a = (load * 0.55).min(0.4) * (1.0 - u) * (u * 6.0).min(1.0) * (1.0 - hot); let r = 0.6 + 0.8 * u;
            for yy in ((sy - r) * k) as i32..=((sy + r) * k) as i32 { for xx in ((sx - r) * k) as i32..=((sx + r) * k) as i32 { if ((xx as f32 + 0.5) / k - sx).hypot((yy as f32 + 0.5) / k - sy) <= r && yy >= (y0 * self.k) { self.cv.blend(xx, yy, hx(0xa8a0c8), a); } } } } }
        if load > 0.45 { let n = if load > 0.8 { 3 } else { 1 }; for j in 0..n { let u = (self.t * 0.8 + j as f64 * 0.37 + ci as f64 * 0.21).fract() as f32; let (sx, sy) = (cx + (u * 6.0 + c0 + j as f32 * 2.0).sin() * (0.5 + 1.6 * u), lip - u * (lip - y0 as f32)); self.cv.blend((sx * k) as i32, (sy * k) as i32, heart, (1.0 - u) * ((load - 0.45) * 4.0).min(1.0)); } }
    }

    // ------------------------------------------------------------ the GPU: crystals that fill with light
    /// The cleft its crystals grow in.
    fn rw_gems_still(&mut self, rw: &Rw) {
        let (x0, x1) = gem_at(rw); let foot = hearth(rw); let (cx, hw) = ((x0 + x1) as f32 / 2.0, (x1 - x0) as f32 / 2.0); let top = gem_top(rw);
        self.each((x0 - 1, top - 3, x1 + 1, foot), |p, x, y, gx, gy| { let up = (foot as f32 - y) / (foot - top + 2) as f32; let d = ((x - cx) / hw).hypot((up * 1.04).powi(2)) + 0.1 * (hsh(gx / 2, gy / 2) - 0.5); if d < 1.0 { *p = mix(hx(0x07050f), hx(0x140f28), up); } else if d < 1.16 { *p = mix(CELL[3], CELL[2], hsh(gx, gy)); } });
        self.rw_gem(rw, 0.0, 0.0);
        self.each((x0, foot - 2, x1, foot), |p, x, y, gx, gy| { let h = 0.6 + 1.4 * hsh((x * 0.7) as i32, 461); if foot as f32 - y < h { *p = mix(hx(0x2c2648), hx(0x4a4270), hsh(gx, gy)); } });
    }
    /// The three crystals, lit from the foot up to `v` of the tallest.
    fn rw_gem(&mut self, rw: &Rw, v: f32, t: f32) {
        let (x0, x1) = gem_at(rw); let foot = hearth(rw) as f32; let h = foot - gem_top(rw) as f32; let cx = (x0 + x1) as f32 / 2.0; let s = (x1 - x0) as f32 / 12.0; let lit = v * h; let one = 1.0 / self.k as f32;
        for (j, &(dx, ph, hw, lean)) in [(-3.4f32, 0.62f32, 1.5f32, -0.10f32), (3.3, 0.74, 1.6, 0.10), (0.0, 1.0, 2.1, 0.0)].iter().enumerate() {
            let (gh, hw) = (h * ph, hw * s);
            self.each((x0 - 1, (foot - gh) as i32, x1 + 1, foot as i32), |p, x, y, _, _| {
                let up = foot - y; let d = (x - cx - dx * s - lean * up) / hw; let tip = gh - up; let w = (tip / (hw * 1.5)).min(1.0); if d.abs() > w || tip < 0.0 { return; }
                // three faces: the left lit, the middle broad, the right in shade
                let f = if d < -0.35 * w { 2 } else if d < 0.4 * w { 1 } else { 0 }; let off = [hx(0x1e1a3e), hx(0x2f2a5c), hx(0x4a4488)][f];
                if v <= 0.0 { *p = if d.abs() > w - one / hw && f == 2 { hx(0x6a64a8) } else { off }; return; }
                if up > lit + 0.5 { *p = mix(*p, hx(0x7a68e8), 0.30 * (1.0 - (up - lit) / 6.0).max(0.0)); return; }
                let run = ((up * 0.55 - t * 2.2 + j as f32 * 2.0).sin() * 0.5 + 0.5).powi(3); let c = [hx(0x5a44d0), hx(0x8a78f4), hx(0xc4b8ff)][f];
                *p = if up > lit - 0.6 { hx(0xf0ecff) } else { mix(c, hx(0xe8e2ff), 0.55 * run) }; });
        }
    }
    fn rw_gems(&mut self, cx: &Cx) {
        let (rw, v) = (cx.rw, cx.m.gpu.clamp(0.0, 1.0)); let (x0, x1) = gem_at(rw); let foot = hearth(rw); let mid = (x0 + x1) as f32 / 2.0; let t = ((self.t * 10.0).floor() / 10.0) as f32;
        let r = (x1 - x0) as f32 * 0.8; let h = v * (foot - gem_top(rw)) as f32; let a = 0.05 + 0.2 * v;
        self.on_step(SLOT_GEMS, 10.0, (x0 - 4, gem_top(rw) - 2, x1 + 4, foot + 1), |s| { s.rw_gem(rw, v.max(0.03), t);
        s.each((x0 - 4, gem_top(rw) - 2, x1 + 4, foot + 1), |p, x, y, _, _| { let d = ((x - mid) / r).hypot((foot as f32 - h * 0.5 - y) / (h * 0.6 + 4.0)); if d < 1.0 { *p = mix(*p, hx(0x8070f0), a * (1.0 - d)); } }); });
        let (s, x) = gpu_word(rw, v); self.tp(x, rw.boil.3 - 4, &s, hx(0xa89cf0), 0.0);
    }

    // ------------------------------------------------------------ the swap cistern
    /// Its oak: a tub with copper hoops round a pane of glass, filled from a spout in the wall.
    fn rw_cistern_still(&mut self, rw: &Rw) {
        let (cx0, cx1, ct, cb) = cistern(rw);
        for (a, b) in [(cx0 - 2, cx0), (cx1, cx1 + 2)] { self.r(a, ct - 1, b, cb + 1, hx(0x3c2a38)); self.r(a, ct - 1, a + 1, cb + 1, hx(0x66485a)); for y in [ct + 1, cb - 3] { self.r(a, y, b, y + 1, hx(0x8a5446)); self.p1(a, y, hx(0xc88a7c)); } }
        self.r(cx0 - 2, ct - 2, cx1 + 2, ct - 1, hx(0x7c5a6a)); self.r(cx0 - 2, ct - 1, cx1 + 2, ct, hx(0x3c2a38)); self.r(cx0 - 2, cb, cx1 + 2, cb + 1, hx(0x241a26));
        // the glass: dark, a tick at each quarter
        self.each((cx0, ct, cx1, cb), |p, x, y, _, _| { let v = (cb as f32 - y) / (cb - ct) as f32; *p = mix(hx(0x0c1420), hx(0x1a2a3c), 0.7 * v + 0.3 * ((x - cx0 as f32) / (cx1 - cx0) as f32)); });
        for j in 1..4 { let y = cb - (cb - ct) * j / 4; self.r(cx1 - if j == 2 { 3 } else { 2 }, y, cx1, y + 1, GLASS_DARK); }
        for j in 0..4 { let x = cx0 - 2 + (hsh(j, 451) * (cx1 - cx0) as f32) as i32; self.p1(x, ct - 2, MOSS[1]); self.p1(x + 1, ct - 2, MOSS[2]); if j % 2 == 0 { self.p1(x, ct - 1, MOSS[0]); } }
        // the pump on its rim
        let px = cx1 - 7; self.r(px, ct - 6, px + 3, ct - 2, OLD_BRASS[1]); self.r(px, ct - 6, px + 1, ct - 2, OLD_BRASS[2]); self.r(px - 1, ct - 7, px + 4, ct - 6, OLD_BRASS[2]); self.r(px + 3, ct - 5, px + 5, ct - 4, OLD_BRASS[2]); self.r(px + 4, ct - 4, px + 5, ct - 2, OLD_BRASS[1]);
    }
    /// Swap in use: the water's level, its surface rocking, light playing in it.
    fn rw_cistern(&mut self, cx: &Cx) {
        let (rw, m) = (cx.rw, cx.m); let (cx0, cx1, ct, cb) = cistern(rw); let tall = (cb - ct) as f32; let one = 1.0 / self.k as f32; let busy = m.swapping.clamp(0.0, 1.0);
        // (its ripples step 8 times a second, like the workers)
        let t = ((self.t * 8.0).floor() / 8.0) as f32; let lv = cb as f32 - tall * (m.swap / m.swap_tot.max(0.1)).clamp(0.0, 0.96);
        let col = [hx(0x8ee0ec), hx(0x3fa0c4), hx(0x2a6f9c), hx(0x1f4a78), hx(0x183258)];
        self.on_step(SLOT_CISTERN, 8.0, (cx0, ct, cx1, cb), |s| s.each((cx0, ct, cx1, cb), |p, x, y, gx, gy| {
            let s = lv + ((x * 0.55 + t * 1.6).sin() * 0.6 + (x * 0.23 - t * 1.1).sin() * 0.5) * one * (1.0 + busy); if y < s { return; }
            let d = y - s; let u = d / tall;
            let mut c = if d < one * 1.1 { col[0] } else if d < one * 1.1 + 1.0 { mix(col[1], col[0], 0.25) } else { let l = (u * 4.2 + (hsh(gx / 3, gy / 2) - 0.5) * 0.35).clamp(0.0, 2.99); mix(col[1 + l as usize], col[2 + l as usize], 0.35) };
            // the light through the surface: a slow net of pale threads, fading down
            let v = (x * 0.62 + t * 0.9 + (y * 0.8 + t * 0.6).sin() * 1.3).sin() + (x * 0.37 - t * 0.7 + y * 0.45).sin(); if v > 1.2 && d > 1.0 { c = mix(c, hx(0xa8f0f0), 0.45 * (1.0 - u)); }
            if x < cx0 as f32 + one { c = mix(c, GLASS_LIT, 0.4); } *p = mix(*p, c, 0.94); }));
        for j in 1..4 { let y = cb - (cb - ct) * j / 4; if y as f32 > lv { self.ra(cx1 - if j == 2 { 3 } else { 2 }, y, cx1, y + 1, GLASS_LIT, 0.7); } }
        // a leaf afloat, and a shine down the glass
        let lx = cx0 as f32 + (cx1 - cx0) as f32 * 0.35 + if self.calm { 0.0 } else { (self.t * 0.21).sin() as f32 * 3.0 }; if lv < cb as f32 - 2.0 { let k = self.k as f32; for j in 0..(3.0 * k) as i32 { self.cv.set((lx * k) as i32 + j, (lv * k).round() as i32 - 1, if j == 0 { MOSS[2] } else { hx(0x86c45e) }); } }
        self.veil((cx0 + 2, ct, cx0 + 7, cb), hx(0xd0e8ff), |x, y| if ((x - cx0 as f32) + (y - ct as f32) * 0.3 - 4.0).abs() < 0.6 { 0.14 } else { 0.0 });
        // the pump's handle works, and the spout pours, while it swaps
        let px = cx1 - 7; let pu = 0.3 + busy * if self.calm { 0.0 } else { 0.5 * (self.t * 2.5).sin() as f32 }; let y = (ct - 7) as f32; self.ln((px as f32 + 1.0, y), (px as f32 - 7.0, y + 2.0 - pu * 3.0), hx(0x9a7284), 0.8);
        if busy > 0.1 { let k = self.k; for yy in (ct - 2) * k..(lv * k as f32) as i32 { let s = (yy as f64 * 0.5 - self.t * 9.0).sin() > 0.3; self.cv.blend((px + 4) * k, yy, if s { hx(0xe0f8ff) } else { hx(0x7ac8e0) }, 0.9 * busy); }
            for j in 0..4 { let u = ((self.t * 0.9) + j as f64 / 4.0).fract() as f32; self.cv.blend(((px as f32 + 4.5 + (j as f32 - 1.5) * (0.6 + u)) * k as f32) as i32, ((lv + 0.5 + u * 3.0) * k as f32) as i32, hx(0xd8f8ff), busy * (1.0 - u)); } }
    }
}
/// the cistern's glass, std px: left, right, top, bottom
fn cistern(rw: &Rw) -> (i32, i32, i32, i32) { let f = hearth(rw); let tall = f - rw.boil.1; (4, if small(rw) { 26 } else { 36 }, rw.boil.1 + if tall > 18 { 8 } else { 6 }, f - 1) }
/// the GPU's niche: left, right
fn gem_at(rw: &Rw) -> (i32, i32) { let w = if small(rw) { 11 } else { 14 }; (rw.gx - 4 - w, rw.gx - 4) }
/// what its niche says under it, and where that starts
fn gpu_word(rw: &Rw, v: f32) -> (String, i32) { let (x0, x1) = gem_at(rw); let s = format!("gpu {:.0}%", v.clamp(0.0, 1.0) * 100.0); let n = 2 * s.chars().count() as i32; let x = ((x0 + x1) / 2 - n / 2).min(rw.gx - n) / 2 * 2; (s, x) }
fn gem_top(rw: &Rw) -> i32 { let f = hearth(rw); f - (f - rw.boil.1) * 4 / 5 }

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
