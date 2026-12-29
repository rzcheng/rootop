// ================================================================ the Rootworks — the cutaway and its rooms
/// what a frame needs to know
struct Cx<'a> { t0: f64, rw: &'a Rw, sim: &'a Sim, ags: &'a [Ag], ats: &'a [At], m: &'a Mach, t: f64, ask: usize, turn: usize, oldest: f64, subs: u16, /** whose lines are on the slate (seed, seat) and how far, 0 to 1 */ chalk: (u32, usize, f32), /** scenes between two idle workers */ duos: &'a [Duo], /** how each worker is (the live scene's; none in the mock) */ mood: &'a [Mood] }
impl<'a> Cx<'a> {
    fn lit(&self, r: R) -> f32 { self.sim.lit(r, self.t) }
    fn clock(&self, r: R) -> f64 { self.sim.on_time(r, self.t) }
    fn wait_age(&self, i: usize) -> f64 { if !self.ags[i].wt.is_nan() { return self.t - self.ags[i].wt; } let q = &self.sim.q[i]; let mut since = if q.start.act == Act::Wait { self.t0 - self.ags[i].age0 } else { f64::NAN }; for e in &q.evs { if e.t > self.t { break; } if e.act == Act::Wait && !(since == since) { since = e.t; } else if e.act != Act::Wait { since = f64::NAN; } } self.t - since }
    /// what it was doing before its latest change
    fn prev_act(&self, i: usize) -> Act { let q = &self.sim.q[i]; let mut p = q.start.act; let mut c = q.start.act; for e in &q.evs { if e.t > self.t { break; } p = c; c = e.act; } p }
    /// who is parked in a room (index, spot)
    fn in_room(&self, r: R) -> Vec<(usize, usize)> { self.ats.iter().enumerate().filter(|(_, a)| a.st == St::Parked && a.room == r).map(|(i, a)| (i, a.spot)).collect() }
}
const ROOT: [Rgb; 4] = [hx(0x281a1c), hx(0x442e2a), hx(0x684840), hx(0x92705e)];
/// the ladders: pale ash, so a way down reads in any room
const RUNG: [Rgb; 4] = [hx(0x3a2a2a), hx(0x5c4640), hx(0x846a5c), hx(0xb49a84)];
const CHALK: Rgb = hx(0xe4e8dc);
const SLATE: Rgb = hx(0x1e2622);
const HONEY: [Rgb; 3] = [hx(0x6a5a3a), hx(0x9a8a5a), hx(0xcfc49a)];
/// a room's wall, its middle tones
fn wall_rw(r: R) -> [Rgb; 3] { let w = hue(r).w; [w[3], w[2], w[1]] }
impl Sc {
    fn p1(&mut self, x: i32, y: i32, c: Rgb) { self.r(x, y, x + 1, y + 1, c); }
    fn pa1(&mut self, x: i32, y: i32, c: Rgb, a: f32) { self.ra(x, y, x + 1, y + 1, c, a); }
    /// a fine pixel: scene px in HD, the std px under it otherwise
    fn fine(&mut self, x2: i32, y2: i32, c: Rgb) { if self.k == 2 { self.cv.set(x2, y2, c); } else { self.cv.set(x2.div_euclid(2), y2.div_euclid(2), c); } }
    /// a line in std px, `w` std px thick, drawn at scene resolution
    fn ln(&mut self, a: (f32, f32), b: (f32, f32), c: Rgb, w: f32) {
        let k = self.k as f32; let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) * k * 1.5).ceil().max(1.0) as i32; let r = (w * k * 0.5).max(0.5);
        for i in 0..=n { let u = i as f32 / n as f32; let (x, y) = ((a.0 + (b.0 - a.0) * u) * k, (a.1 + (b.1 - a.1) * u) * k);
            for yy in (y - r).floor() as i32..(y + r).ceil() as i32 { for xx in (x - r).floor() as i32..(x + r).ceil() as i32 { self.cv.set(xx, yy, c); } } }
    }
    fn lna(&mut self, a: (f32, f32), b: (f32, f32), c: Rgb, w: f32, al: f32) {
        let k = self.k as f32; let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) * k).ceil().max(1.0) as i32; let r = (w * k * 0.5).max(0.5);
        let mut seen = std::collections::HashSet::new();
        for i in 0..=n { let u = i as f32 / n as f32; let (x, y) = ((a.0 + (b.0 - a.0) * u) * k, (a.1 + (b.1 - a.1) * u) * k);
            for yy in (y - r).floor() as i32..(y + r).ceil() as i32 { for xx in (x - r).floor() as i32..(x + r).ceil() as i32 { if seen.insert((xx, yy)) { self.cv.blend(xx, yy, c, al); } } } }
    }
    /// a root: a tapering curve through points, lit on its upper-left
    fn root(&mut self, pts: &[(f32, f32)], w0: f32, w1: f32) {
        let k = self.k as f32; let segs = pts.len() - 1; let total = segs as f32;
        for pass in 0..2 { for s in 0..segs { let (a, b) = (pts[s], pts[s + 1]); let n = (((b.0 - a.0).hypot(b.1 - a.1)) * k * 1.2).ceil() as i32;
            for i in 0..=n { let u = i as f32 / n as f32; let g = (s as f32 + u) / total; let w = w0 + (w1 - w0) * g; let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
                let r = w * 0.5 * k; let (dx, dy) = (b.0 - a.0, b.1 - a.1); let l = dx.hypot(dy).max(0.01); let (nx, ny) = (-dy / l, dx / l);
                for yy in ((y * k) - r - 1.0) as i32..=((y * k) + r + 1.0) as i32 { for xx in ((x * k) - r - 1.0) as i32..=((x * k) + r + 1.0) as i32 {
                    let (px, py) = (xx as f32 + 0.5 - x * k, yy as f32 + 0.5 - y * k); let d = px.hypot(py);
                    if pass == 0 && d <= r + 0.8 { self.cv.set(xx, yy, ROOT[0]); }
                    if pass == 1 && d <= r - 0.2 { let side = (px * nx + py * ny) / r.max(0.5); let lit = if nx * -0.6 + ny * -0.8 > 0.0 { -side } else { side };
                        let c = if lit > 0.45 { ROOT[3] } else if lit > -0.2 { ROOT[2] } else { ROOT[1] };
                        let gr = hsh(((x * 3.0) as i32) / 2, (side * 3.0) as i32) > 0.86; self.cv.set(xx, yy, if gr { ROOT[1] } else { c }); } } } } } }
    }
    // ------------------------------------------------------------ the earth
    /// The ground under the garden, in layers as a cutaway shows them: the turf's side, hanging in
    /// soft drips over the soil; dark humus full of fine roots; a rosy loam with a line of gravel;
    /// blue clay down to the rooms, with crystals and old shells in it; then shale in thin bands.
    fn rw_soil(&mut self, rw: &Rw) {
        let k = self.k; let kf = k as f32; let (w, h) = (rw.w * k, rw.h * k); let c = rw.crust as f32;
        // the layers (std px under the crust), each a pair of tones
        const HUM: [Rgb; 2] = [hx(0x23161e), hx(0x362329)];
        const LOAM: [Rgb; 2] = [hx(0x5c3b36), hx(0x482e34)];
        const CLAY2: [Rgb; 2] = [hx(0x3a3a52), hx(0x2a2a42)];
        const SHALE: [Rgb; 3] = [hx(0x241c34), hx(0x2e2440), hx(0x1e2438)];
        let bayer = |x: i32, y: i32| [0.0, 0.5, 0.75, 0.25][((x & 1) + 2 * (y & 1)) as usize];
        // (how deep the rooms start: the first three layers share what is over them)
        let deep = (rw.tiers[0].0 as f32 - c).max(8.0); let (la, lb) = ((deep * 0.42).min(9.0), (deep * 0.80).min(22.0));
        let wave = |x: f32| 1.4 * (x * 0.045 + 0.3).sin() + 0.8 * (x * 0.16 + 1.1).sin();
        for y in rw.crust * k..h { let ys = (y as f32 + 0.5) / kf; for x in 0..w { let xs = (x as f32 + 0.5) / kf;
            let d = ys - c + wave(xs) * 0.6; let dd = d + (bayer(x, y) - 0.5) * 1.2;
            let mut col = if dd < la { mix(HUM[0], HUM[1], d / la) }
                else if dd < lb { mix(LOAM[0], LOAM[1], (d - la) / (lb - la)) }
                else if dd < deep + 6.0 { mix(CLAY2[0], CLAY2[1], (d - lb) / (deep + 6.0 - lb)) }
                else { SHALE[((d + 1.6 * (xs * 0.03 + 2.0).sin() + vn(xs * 0.06, 3.0, 4) * 4.0) / 2.6).floor() as i32 as usize % 3] };
            // (each layer lies on the next with a pale line)
            if (dd - lb).abs() < 0.5 { col = mix(col, hx(0xa08084), 0.35); }
            // flecks, a std px each: lighter grit and darker crumbs
            let n = hsh(x + 3, y * 7 + 1);
            if n > 0.95 { col = mix(col, hx(0x9a7c78), 0.32); } else if n < 0.05 { col = mix(col, INK, 0.28); }
            self.cv.set(x, y, col);
        } }
        // a line of gravel along the top of the loam
        let mut gx = 2.0; let mut i = 0;
        while gx < rw.w as f32 { let gy = c + la + 0.5 - wave(gx) * 0.6 + (hsh(i, 21) - 0.5) * 2.0; let r = 0.6 + hsh(i, 22) * 0.7;
            self.stone(gx, gy, r * 1.3, r, i); gx += 2.5 + hsh(i, 23) * 5.0; i += 1; }
        // stones, bigger deeper down
        for i in 0..rw.w * (rw.h - rw.crust) / 260 { let y = c + 12.0 + hsh(i, 32) * (rw.h as f32 - c - 12.0); let x = hsh(i, 31) * rw.w as f32;
            let r = 0.9 + hsh(i, 33) * (1.0 + ((y - c) / 40.0).min(1.2)); self.stone(x, y, r * (1.15 + hsh(i, 35) * 0.5), r, i + 500); }
        // what is buried in the clay, all along it: crystals, shells, a bone
        let (ya, mut x, mut i) = (rw.tiers[0].0 as f32 - 2.2, 14.0f32, 0);
        while x < rw.w as f32 - 8.0 { match (hsh(i, 241) * 10.0) as i32 {
                0..=4 => self.crystals(x, ya + 1.6, 1.0 + 0.5 * hsh(i, 242), i), 5..=6 => self.shell(x, ya - 0.6, 2.4), 7 => self.bone(x, ya), _ => {} }
            x += 11.0 + 13.0 * hsh(i, 243); i += 1; }
        // and deeper, beyond the kilns: a great shell, a fish that swam here once, a seam of crystal
        let (bx, by) = (rw.gx as f32, rw.boil.1 as f32); let far = rw.w as f32 - bx;
        self.shell(bx + far * 0.47, by + 12.0, 5.5); self.fish(bx + far * 0.12, by + 12.0); for j in 0..3 { self.crystals(bx + far * 0.66 + j as f32 * 5.0, by + 17.0, 1.8 - 0.3 * j as f32, 90 + j); }
        // the turf's side: a green band hanging in soft scallops, a dark line under it, its shadow on the soil
        const TURF: [Rgb; 4] = [hx(0x1c2a14), hx(0x2f4a20), hx(0x41652a), hx(0x557e33)];
        for x in 0..w { let xs = (x as f32 + 0.5) / kf;
            let seg = (xs / 5.0).floor(); let u = xs / 5.0 - seg; let amp = 0.4 + hsh(seg as i32, 71) * 1.8;
            let drip = amp * (1.0 - (2.0 * u - 1.0).powi(2)).max(0.0).sqrt();
            let bot = c + 1.4 + drip + 0.4 * (xs * 1.7).sin().abs();
            let (yt, yb) = ((c * kf) as i32, (bot * kf).round() as i32);
            for y in yt..yb { let t = (y - yt) as f32 / (yb - yt).max(1) as f32;
                let col = if y == yt { TURF[3] } else if t < 0.45 { TURF[2] } else { TURF[1] };
                // a few blades of lighter grass in the side
                let col = if hsh(x / k, y / k + 50) > 0.9 && t < 0.7 { mix(col, TURF[3], 0.6) } else { col };
                self.cv.set(x, y, col); }
            self.cv.set(x, yb, TURF[0]);
            for y in yb + 1..yb + 1 + k { self.cv.blend(x, y, INK, 0.35); }
            for y in yb + 1 + k..yb + 1 + 2 * k { self.cv.blend(x, y, INK, 0.15); }
        }
    }
    /// a stone set in the soil: a contact shadow, a dark rim, light on its upper left
    fn stone(&mut self, x: f32, y: f32, rx: f32, ry: f32, i: i32) {
        const STONE: [Rgb; 5] = [hx(0x6c606c), hx(0x585464), hx(0x80686a), hx(0x566480), hx(0x705c64)];
        let base = STONE[(hsh(i, 34) * 5.0) as usize % 5];
        let k = self.k as f32; let (sx, sy) = (x * k + 0.6 * k, y * k + 0.8 * k);
        for yy in (sy - ry * k) as i32..=(sy + ry * k) as i32 + 1 { for xx in (sx - rx * k) as i32..=(sx + rx * k) as i32 + 1 {
            let (nx, ny) = ((xx as f32 + 0.5 - sx) / (rx * k), (yy as f32 + 0.5 - sy) / (ry * k)); if nx * nx + ny * ny <= 1.0 { self.cv.blend(xx, yy, INK, 0.3); } } }
        self.ell(x, y, rx, ry, &|nx, ny, d, _, _| Some(
            if d > 0.86 { mix(base, INK, 0.5) }
            else if nx + ny < -0.75 && d > 0.3 { mix(base, WHITE, 0.3) }
            else if nx + ny < -0.2 { mix(base, WHITE, 0.1) }
            else if nx + ny > 0.8 { mix(base, INK, 0.22) } else { base }));
    }
    /// a cluster of crystals growing up from (`x`, `y`), `s` times as big as the smallest
    fn crystals(&mut self, x: f32, y: f32, s: f32, i: i32) {
        const C: [[Rgb; 3]; 3] = [[hx(0x2a6c84), hx(0x56b4c8), hx(0xc4f4f8)], [hx(0x54408c), hx(0x9070d0), hx(0xdcccff)], [hx(0x7c3c74), hx(0xc470a8), hx(0xffd4ec)]];
        let c = C[(hsh(i, 251) * 3.0) as usize % 3]; let one = 1.0 / self.k as f32;
        for (dx, l, lean) in [(-1.6f32, 1.9f32, -0.35f32), (1.5, 2.3, 0.35), (0.0, 3.4, 0.05)] { let (l, w) = (l * s, 0.75 * s); let mut v = 0.0; while v < l { let half = if v > l - w { (l - v).max(one * 0.5) } else { w }; let (cx, yy) = (x + dx * s + lean * v, y - v);
            self.fra(cx - half, yy - one, cx, yy, c[if v > l - w { 2 } else { 1 }], 1.0); self.fra(cx, yy - one, cx + half, yy, c[0], 1.0); v += one; } self.fpx(x + dx * s + lean * l, y - l, c[2]); }
    }
    /// a coiled shell turned to stone, `r` std px across its half
    fn shell(&mut self, x: f32, y: f32, r: f32) {
        self.ell(x, y, r, r, &|nx, ny, d, _, _| { let a = ny.atan2(nx); let t = (d * r / 1.5 - a / std::f32::consts::TAU).rem_euclid(1.0); let rib = (a * r * 2.2).sin() > 0.55 && d > 0.45;
            Some(if d > 0.93 || t < 0.24 { hx(0x3c2c34) } else if rib { hx(0x8c7470) } else if nx + ny < -0.2 { hx(0xd4c0b4) } else { hx(0xb09a92) }) });
    }
    fn bone(&mut self, x: f32, y: f32) { let c = hx(0xc8b8b0); self.ln((x - 3.0, y + 0.5), (x + 3.0, y - 0.5), c, 0.9); for (dx, dy) in [(-3.4, 0.0), (-3.2, 1.3), (3.2, -1.2), (3.4, 0.2)] { self.ell(x + dx, y + dy, 0.9, 0.8, &|_, _, _, _, _| Some(c)); } }
    /// the bones of a fish, its head to the left at (`x`, `y`)
    fn fish(&mut self, x: f32, y: f32) {
        let c = hx(0xc0aeaa); let dk = hx(0x8a7676); self.ell(x + 2.0, y, 2.6, 2.0, &|nx, ny, d, _, _| Some(if (nx + 0.2).hypot(ny + 0.2) < 0.3 { hx(0x241c34) } else if d > 0.75 && ny > 0.0 { dk } else { c }));
        let spine = |v: f32| y + (v * 0.35).sin() * 0.8; for j in 0..14 { let v = j as f32; self.ln((x + 4.0 + v, spine(v)), (x + 5.0 + v, spine(v + 1.0)), c, 0.5); if j % 2 == 0 && j < 12 { let l = 3.2 * (1.0 - v / 15.0); self.thin((x + 5.0 + v, spine(v)), (x + 6.4 + v, spine(v) - l), dk); self.thin((x + 5.0 + v, spine(v)), (x + 6.4 + v, spine(v) + l), dk); } }
        self.ln((x + 18.0, spine(14.0)), (x + 21.0, y - 2.0), c, 0.6); self.ln((x + 18.0, spine(14.0)), (x + 21.0, y + 3.0), c, 0.6);
    }
    /// a hair root: a thin curve (a quadratic through `m`), faint, at the finest pixel
    fn hair(&mut self, a: (f32, f32), m: (f32, f32), b: (f32, f32), col: Rgb, al: f32) {
        let k = self.k as f32; let n = (((b.0 - a.0).abs() + (b.1 - a.1).abs() + 2.0) * k * 1.5) as i32;
        let mut last = (i32::MIN, i32::MIN);
        for j in 0..=n { let t = j as f32 / n as f32; let (u, v) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t));
            let (x, y) = (u * a.0 + v * m.0 + t * t * b.0, u * a.1 + v * m.1 + t * t * b.1); let p = ((x * k) as i32, (y * k) as i32);
            if p != last { self.cv.blend(p.0, p.1, col, al * (1.0 - 0.6 * t)); last = p; } }
    }
    /// the garden's roots under the turf: grass fibres everywhere, and longer forked roots under
    /// the plants, pale and fine
    fn rw_rootlets(&mut self, rw: &Rw) {
        let c = rw.crust as f32; let lim = rw.vault.0 as f32 - 4.0;
        let col = hx(0xc0a67e);
        let mut x = 1.0; let mut i = 0;
        while x < lim { let len = 1.5 + hsh(i, 44) * 3.0; let b = (hsh(i, 45) - 0.5) * 2.0;
            self.hair((x, c + 2.5), (x + b * 0.3, c + 2.5 + len * 0.6), (x + b, c + 2.5 + len), col, 0.22); x += 2.5 + hsh(i, 46) * 4.0; i += 1; }
        for i in 0..rw.w / 9 { let x = (i * 9) as f32 + hsh(i, 40) * 6.0; if x > lim - 4.0 { break; }
            let len = 5.0 + hsh(i, 41) * 7.0; let bend = (hsh(i, 42) - 0.5) * 6.0; let top = (x, c + 2.5);
            let mid = (x + bend * 0.2, c + 2.5 + len * 0.55); let end = (x + bend, c + 2.5 + len);
            self.hair(top, mid, end, col, 0.6);
            // a fork or two off the main root, and the tip's lighter end
            for f in 0..1 + (hsh(i, 47) * 2.0) as i32 { let t = 0.35 + 0.3 * f as f32; let s = if (i + f) % 2 == 0 { 1.0 } else { -1.0 };
                let p = (x + bend * t * t, c + 2.5 + len * t); let fl = 2.0 + hsh(i + f, 48) * 3.0;
                self.hair(p, (p.0 + s * fl * 0.6, p.1 + fl * 0.2), (p.0 + s * fl, p.1 + fl * 0.8), col, 0.45); }
            self.fine(((end.0) * self.k as f32) as i32, ((end.1) * self.k as f32) as i32, mix(col, WHITE, 0.3)); }
    }
    /// a root: a smooth tapering curve through `pts`, of two strands twisted round each other
    /// where it is thick enough, a dark rim, bark streaks along it, lit from the upper left
    fn root_tw(&mut self, pts: &[(f32, f32)], w0: f32, w1: f32, twist: f32) {
        let k = self.k as f32; let sp = spline(pts, 0.3 / k);
        let mut len = vec![0.0f32; sp.len()]; for i in 1..sp.len() { len[i] = len[i - 1] + (sp[i].0 - sp[i - 1].0).hypot(sp[i].1 - sp[i - 1].1); }
        let total = len.last().copied().unwrap_or(1.0).max(0.01);
        // a depth per pixel inside this root, so the front strand covers the back one
        let (bx0, by0) = (sp.iter().map(|p| p.0).fold(f32::MAX, f32::min) - w0, sp.iter().map(|p| p.1).fold(f32::MAX, f32::min) - w0);
        let (bx1, by1) = (sp.iter().map(|p| p.0).fold(f32::MIN, f32::max) + w0, sp.iter().map(|p| p.1).fold(f32::MIN, f32::max) + w0);
        let (ox, oy) = ((bx0 * k).floor() as i32, (by0 * k).floor() as i32); let (zw, zh) = (((bx1 - bx0) * k) as i32 + 3, ((by1 - by0) * k) as i32 + 3);
        let mut zb = vec![f32::MIN; (zw * zh).max(1) as usize];
        for (i, &(x, y)) in sp.iter().enumerate() {
            let u = len[i] / total; let w = w0 + (w1 - w0) * u.powf(0.7);
            let (a, b) = (sp[i.saturating_sub(1)], sp[(i + 1).min(sp.len() - 1)]); let (tx, ty) = (b.0 - a.0, b.1 - a.1); let tl = tx.hypot(ty).max(1e-4); let (nx, ny) = (-ty / tl, tx / tl);
            let two = twist > 0.0 && w * k >= 5.0; let ph = len[i] * twist;
            for st in 0..if two { 2 } else { 1 } {
                let (off, rad, z) = if two { let s = if st == 0 { 1.0 } else { -1.0 }; (s * 0.22 * w * ph.sin(), 0.34 * w, s * ph.cos()) } else { (0.0, 0.5 * w, 0.0) };
                let (cx, cy) = ((x + nx * off) * k, (y + ny * off) * k); let r = (rad * k).max(0.5);
                for yy in (cy - r - 1.0) as i32..=(cy + r + 1.0) as i32 { for xx in (cx - r - 1.0) as i32..=(cx + r + 1.0) as i32 {
                    let (zx, zy) = (xx - ox, yy - oy); if zx < 0 || zy < 0 || zx >= zw || zy >= zh { continue; } let zi = (zy * zw + zx) as usize;
                    let (px, py) = (xx as f32 + 0.5 - cx, yy as f32 + 0.5 - cy); let d = px.hypot(py);
                    if d <= r + 0.75 && d > r - 0.25 { if z - 0.01 > zb[zi] { zb[zi] = z - 0.01; self.cv.set(xx, yy, hx(0x1a110b)); } }
                    else if d <= r - 0.25 && z >= zb[zi] { zb[zi] = z;
                        let lit = (px * -0.55 + py * -0.83) / r; let across = (px * nx + py * ny) / r;
                        let mut c = if lit > 0.55 { ROOT[3] } else if lit > 0.0 { ROOT[2] } else if lit > -0.55 { ROOT[1] } else { mix(ROOT[0], ROOT[1], 0.4) };
                        // bark streaks: lengthwise, broken
                        if hsh(((across + 1.0) * 2.5) as i32 + st * 9, (len[i] / 2.5) as i32) > 0.8 { c = mix(c, ROOT[0], 0.55); }
                        if two && z < 0.0 { c = mix(c, INK, 0.25 * -z); }
                        self.cv.set(xx, yy, c); }
                } } } }
    }
    /// the hollow behind the board, with a faint glow at the back (the Cloud Pine's own roots are
    /// left to the garden)
    fn rw_cage(&mut self, rw: &Rw) {
        let (x0, y0, x1, y1) = rw.vault;
        if y1 <= y0 { return; }
        // the hollow behind the jars, darker than the soil, with a faint glow at the back
        // (it starts under the board's top rail: above that is soil)
        let y0 = y0 + 10;
        for y in y0..y1 { for x in x0..x1 { let nx = (x - (x0 + x1) / 2) as f32 / ((x1 - x0) as f32 * 0.5); let ny = (y - (y0 + y1) / 2) as f32 / ((y1 - y0) as f32 * 0.5);
            let d = nx.hypot(ny * 0.9); if d < 1.08 { let c = mix(hx(0x1a1410), hx(0x2a2016), (1.0 - d).clamp(0.0, 1.0) * 0.6); self.p1(x, y, c); } } }
        for i in 0..40 { let (x, y) = (x0 + 4 + (hsh(i, 50) * (x1 - x0 - 8) as f32) as i32, y0 + 4 + (hsh(i, 51) * (y1 - y0 - 8) as f32) as i32); let a = 0.2 + 0.25 * ((self.t * 0.7 + hsh(i, 52) as f64 * 6.0).sin() * 0.5 + 0.5) as f32; self.pa1(x, y, hx(0x7ad0a0), a); }
    }
    /// ladders and poles, through the floor slabs
    fn rw_shafts(&mut self, rw: &Rw) {
        for s in &rw.shafts { let (x, a, b) = (s.x, s.top, s.bot);
            self.r(x - 4, a, x + 5, a + 5, DUG[0]); self.r(x - 4, a, x + 5, a + 1, RUNG[3]);
            if s.k == Ek::Climb { for rx in [x - 3, x + 3] { self.r(rx, a - 14, rx + 1, b, RUNG[2]); self.p1(rx, a - 14, RUNG[3]); } let mut y = a - 12; while y < b - 1 { self.r(x - 3, y, x + 4, y + 1, RUNG[3]); y += 4; } }
            else { self.r(x, a - 20, x + 1, b, OLD_BRASS[3]); if self.k == 2 { self.r(x + 1, a - 20, x + 2, b, OLD_BRASS[1]); } self.r(x - 2, a - 21, x + 3, a - 20, OLD_BRASS[1]); } }
        // the hatch ladder, up through the crust
        let (x, a, b) = (rw.hatch, rw.crust - 2, rw.tiers[0].1);
        self.r(x - 5, a, x + 6, rw.tiers[0].0 + 3, hx(0x0c0a14)); self.r(x - 6, a, x - 5, rw.tiers[0].0 + 3, RUNG[1]); self.r(x + 6, a, x + 7, rw.tiers[0].0 + 3, RUNG[1]);
        for rx in [x - 3, x + 3] { self.r(rx, a, rx + 1, b, RUNG[2]); } let mut y = a + 2; while y < b - 1 { self.r(x - 3, y, x + 4, y + 1, RUNG[3]); y += 4; }
    }
    /// the hatch door on the grass; open while someone is near it; a flag when anyone waits
    fn rw_hatch(&mut self, rw: &Rw, open: f32, wait: f32) {
        let (x, g) = (rw.hatch, rw.crust - 2);
        if open < 0.5 { self.r(x - 6, g - 1, x + 7, g + 1, WOOD[2]); self.r(x - 6, g - 1, x + 7, g, WOOD[3]); self.p1(x, g, OLD_BRASS[3]); }
        else { self.r(x - 7, g - 11, x - 5, g + 1, WOOD[2]); self.r(x - 7, g - 11, x - 6, g + 1, WOOD[3]); self.r(x - 5, g, x + 7, g + 1, hx(0x130e0a)); }
        // the flag: up when anyone waits (the garden's needs-you, here at the door)
        let pole = (x + 9, g - 14); self.r(pole.0, pole.1, pole.0 + 1, g + 1, STEEL[2]);
        let lift = (wait * 9.0) as i32; let fy = g - 4 - lift; let wv = ((self.t * 4.0).sin() * wait as f64) as f32;
        for j in 0..4 { let len = 6 - (j as f32 * 0.5) as i32; for i in 0..len { let dy = (wv * (i as f32 / 6.0)).round() as i32; self.p1(pole.0 + 1 + i, fy + j + dy, if wait > 0.05 { if j == 0 { hx(0xffc060) } else { AMBER } } else { hx(0x6a6050) }); } }
    }
    // ------------------------------------------------------------ the rooms
    /// A room's still things, over its wall: drawn once per layout (cached, then lit).
    fn rw_room_static(&mut self, q: &Rm4, rw: &Rw) {
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy); let p = hue(q.r); let wood = p.wood; let one = 1.0 / self.k as f32;
        match q.r {
            R::Front => {
                // pigeonholes with letters, framed, a little cornice on top
                let wide = x1 - x0 > 80; let (px, py) = (x0 + 33, c + 5); if wide { self.r(px - 2, py - 2, px + 27, py - 1, wood[3]); self.r(px - 1, py - 1, px + 26, py + 12, wood[2]); self.r(px - 1, py + 11, px + 26, py + 12, wood[1]); }
                if wide { for j in 0..2 { for i in 0..5 { let (cx2, cy) = (px + i * 5, py + j * 6); self.r(cx2, cy, cx2 + 4, cy + 5, hx(0x1c0e16)); if hsh(i, j + 70) > 0.4 { self.r(cx2 + 1, cy + 2, cx2 + 3, cy + 5, hx(0xf0dcd4)); self.fra(cx2 as f32 + 1.0, cy as f32 + 2.0, cx2 as f32 + 3.0, cy as f32 + 2.0 + one, WHITE, 1.0); if hsh(i, j + 71) > 0.6 { self.p1(cx2 + 2, cy + 3, hx(0xc04a5a)); } } } } }
                // the big bell's bracket, off the top beam, at the porch's far end
                if wide { let bx = porch_bell_x(q); self.r(bx - 3, c + 2, bx + 3, c + 3, wood[0]); self.r(bx, c + 2, bx + 1, c + 4, STEEL[1]); }
                // the bench the back row waits on, along the back wall: its plank, and a riser
                // under it where the back row's numbers go
                let back: Vec<usize> = (0..q.spots.len()).filter(|&i| q.kinds[i] == Seat::Step).collect();
                if let (Some(a), Some(b)) = (back.iter().map(|&i| q.spots[i].0).min(), back.iter().map(|&i| q.spots[i].0).max()) {
                    let (sx0, sx1, top) = (a - 9, b + 9, f - q.rise(back[0]));
                    self.r(sx0, top + 2, sx1, f, mix(wood[0], INK, 0.1)); for j in (sx0 + 3..sx1).step_by(8) { self.r(j, top + 2, j + 1, f, mix(wood[0], INK, 0.45)); self.r(j + 1, top + 3, j + 2, f - 1, wood[1]); }
                    self.r(sx0 - 1, top, sx1 + 1, top + 2, wood[1]); self.r(sx0 - 1, top, sx1 + 1, top + 1, wood[3]);
                }
                // the lanterns' chains and caps (their light: `rw_room_glows`)
                for x in porch_lamps(q) { self.fra(x as f32 + 0.25, c as f32 + 2.0, x as f32 + 0.75, c as f32 + 4.0, STEEL[1], 1.0); self.r(x - 2, c + 4, x + 3, c + 5, OLD_BRASS[1]); self.r(x - 1, c + 3, x + 2, c + 4, OLD_BRASS[2]); self.r(x - 1, c + 5, x + 2, c + 8, hx(0xb89890)); self.r(x - 2, c + 8, x + 3, c + 9, OLD_BRASS[1]); }
            }
            R::Web => {
                // a pneumatic tube's mouth over each catcher (capsules thunk down them)
                for (p, _) in q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Wire) { let mx = p.0 + 5; self.rw_tube_v(mx, c - 2, f - 22, OLD_BRASS); self.r(mx - 2, f - 22, mx + 3, f - 21, OLD_BRASS[3]); self.r(mx - 3, f - 21, mx + 4, f - 20, OLD_BRASS[1]); self.r(mx - 1, f - 21, mx + 2, f - 20, INK); }
                // the glass the periscope throws its picture on: a brass ring on the wall, with a
                // graduated rim and a bracket (its picture: `rw_room_glows`)
                let (gx, gy, gr) = eyeglass(q);
                self.ell(gx, gy, gr + 1.8, gr + 1.8, &|nx, ny, d, _, _| { let a = ny.atan2(nx); Some(if d > 0.95 { OLD_BRASS[0] } else if (a * 12.0 / std::f32::consts::PI).rem_euclid(1.0) < 0.2 && d > 0.88 { OLD_BRASS[0] } else if nx + ny < -0.35 { OLD_BRASS[3] } else if nx + ny > 0.5 { OLD_BRASS[1] } else { OLD_BRASS[2] }) });
                self.ell(gx, gy, gr, gr, &|_, _, _, _, _| Some(p.w[2]));
                self.r(gx as i32 - 1, (gy + gr) as i32 + 1, gx as i32 + 1, f - 8, OLD_BRASS[1]); self.r(gx as i32 - 3, f - 9, gx as i32 + 3, f - 8, OLD_BRASS[2]);
                // the periscope: down from the ceiling, an elbow, the eyepiece
                let sx = rw.scope;
                // (at its operator's eye: it stands on a crate)
                self.rw_tube_v(sx, c - 2, f - 14, OLD_BRASS); self.r(sx - 3, f - 16, sx + 4, f - 8, OLD_BRASS[1]); self.r(sx - 3, f - 16, sx + 4, f - 15, OLD_BRASS[3]); self.r(sx - 3, f - 15, sx - 2, f - 8, OLD_BRASS[2]); self.r(sx - 3, f - 9, sx + 4, f - 8, OLD_BRASS[0]); self.p1(sx, f - 12, OLD_BRASS[3]); self.p1(sx, f - 11, OLD_BRASS[0]);
                self.r(sx + 4, f - 13, sx + 8, f - 10, OLD_BRASS[2]); self.r(sx + 4, f - 13, sx + 8, f - 12, OLD_BRASS[3]); self.r(sx + 4, f - 11, sx + 8, f - 10, OLD_BRASS[1]); self.r(sx + 7, f - 14, sx + 8, f - 9, OLD_BRASS[0]);
                for hx2 in [sx - 4, sx + 4] { self.r(hx2, f - 9, hx2 + 1, f - 6, STEEL[2]); self.p1(hx2, f - 6, STEEL[3]); }
                if let Some(op) = q.kinds.iter().position(|k| *k == Seat::Scope) { let ox = q.spots[op].0; self.r(ox - 5, f - 3, ox + 6, f, wood[1]); self.r(ox - 5, f - 3, ox + 6, f - 2, wood[3]); self.r(ox - 5, f - 1, ox + 6, f, wood[0]); self.p1(ox - 3, f - 2, wood[0]); self.p1(ox + 3, f - 2, wood[0]); }
                // a map table (the globe on it turns)
                let tx0 = x0 + 36; if x1 - x0 >= 68 {
                self.r(tx0, f - 8, tx0 + 26, f - 7, wood[3]); self.r(tx0 + 1, f - 7, tx0 + 25, f - 6, wood[1]); for lx in [tx0 + 2, tx0 + 23] { self.r(lx, f - 6, lx + 1, f, wood[1]); }
                self.r(tx0 + 2, f - 9, tx0 + 13, f - 8, hx(0xd8d4c0)); self.r(tx0 + 4, f - 9, tx0 + 7, f - 8, hx(0x5a8a7a)); self.r(tx0 + 19, f - 9, tx0 + 22, f - 8, OLD_BRASS[1]); }
                self.rw_net_tubes(q, rw);
            }
            R::Study => {
                // the near bookcase, its spines bright; the far shelves are the wall
                let (bx0, bx1) = (x0 + 4, x0 + 24); self.r(bx0 - 1, c + 3, bx1 + 1, f, wood[0]); self.r(bx0 - 1, c + 2, bx1 + 2, c + 3, wood[3]); self.r(bx1, c + 3, bx1 + 1, f, wood[2]); self.r(bx0 - 1, c + 3, bx0, f, wood[1]);
                for (i, sy) in [c + 9, c + 16, c + 23, c + 30].into_iter().enumerate() { if sy > f - 2 { break; } self.volumes(bx0, bx1, sy, 5, i as i32); self.r(bx0 - 1, sy, bx1 + 1, sy + 1, wood[3]); }
                // a pendulum clock (the pendulum swings)
                let (kx, ky) = (x0 + 30, c + 5); self.r(kx - 3, ky + 1, kx + 4, ky + 16, wood[1]); self.r(kx - 3, ky + 1, kx - 2, ky + 16, wood[2]); self.r(kx - 1, ky + 7, kx + 2, ky + 15, mix(wood[0], INK, 0.4)); self.r(kx - 2, ky, kx + 3, ky + 1, wood[3]); self.r(kx - 4, ky + 16, kx + 5, ky + 17, wood[2]);
                self.ell(kx as f32 + 0.5, ky as f32 + 3.8, 2.8, 2.8, &|_, _, d, _, _| Some(if d > 0.74 { OLD_BRASS[2] } else { hx(0xeeecd8) })); self.thin((kx as f32 + 0.5, ky as f32 + 3.8), (kx as f32 + 0.5, ky as f32 + 2.3), INK); self.thin((kx as f32 + 0.5, ky as f32 + 3.8), (kx as f32 + 1.6, ky as f32 + 4.2), INK);
                // the slate (chalked by whoever thinks), in a moulded frame, a ledge for the chalk
                let (sx0, sx1, sy0, sy1) = (x0 + 40, x0 + 74, c + 8, c + 23); if sx1 + 2 <= x1 { self.r(sx0 - 2, sy0 - 2, sx1 + 2, sy1 + 1, wood[1]); self.r(sx0 - 2, sy0 - 2, sx1 + 2, sy0 - 1, wood[3]); self.r(sx0 - 2, sy0 - 2, sx0 - 1, sy1 + 1, wood[2]); self.r(sx0 - 1, sy0 - 1, sx1 + 1, sy0, wood[0]); self.r(sx0, sy0, sx1, sy1, SLATE); self.r(sx0 - 1, sy1, sx1 + 1, sy1 + 1, wood[3]); self.r(sx0 + 26, sy1 - 1, sx0 + 29, sy1, CHALK); }
                // the rolling ladder against the bookcase (its reader stands on a rung)
                for (p, _) in q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Shelf) { let lx = p.0;
                    for (rx, top) in [(lx - 4, c + 5), (lx + 3, c + 7)] { self.r(rx, top, rx + 1, f, wood[3]); self.p1(rx, top, OLD_BRASS[2]); }
                    let mut y = f - 3; while y > c + 7 { self.r(lx - 3, y, lx + 3, y + 1, wood[2]); y -= 3; }
                    self.r(lx - 5, f - 1, lx - 3, f, STEEL[1]); self.r(lx + 2, f - 1, lx + 4, f, STEEL[1]); }
                // a long bench under the slate, to run along; a cushion on the floor before it
                for (p, k) in q.spots.iter().zip(&q.kinds) { let (sx, sy) = *p;
                    if *k == Seat::Board && sy < f { let (a, b) = (sx - 14, sx + 10); for lx in [a + 1, (a + b) / 2, b - 2] { self.r(lx, sy + 2, lx + 1, f, wood[2]); self.r(lx + 1, sy + 2, lx + 2, f, wood[0]); } self.r(a + 1, f - 3, b, f - 2, wood[1]); self.r(a, sy, b, sy + 1, wood[3]); self.r(a, sy + 1, b, sy + 2, wood[1]); }
                    if *k == Seat::Floor { self.ell(sx as f32 + 0.5, (f - 1) as f32, 7.0, 1.6, &|_, ny, _, _, _| Some(if ny < -0.3 { hx(0xa8687c) } else { hx(0x74465c) })); } }
                // armchairs behind the readers: deep, buttoned, rolled arms
                for (p, _) in q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Chair) { let ax = p.0 as f32 + 0.5; const CH: [Rgb; 3] = [hx(0x1f4c44), hx(0x2f7060), hx(0x5aa88c)];
                    self.ell(ax, f as f32 - 9.0, 7.5, 7.0, &|nx, ny, d, _, _| Some(if ny > 0.75 { CH[0] } else if d > 0.82 && nx + ny < -0.4 { CH[2] } else { CH[1] })); self.fra(ax - 7.5, f as f32 - 9.0, ax + 7.5, f as f32 - 2.0, CH[1], 1.0);
                    for (bx, by) in [(-3.0f32, -12.5f32), (0.0, -13.0), (3.0, -12.5), (-1.5, -10.5), (1.5, -10.5)] { self.fpx(ax + bx, f as f32 + by, CH[0]); }
                    for s in [-1.0f32, 1.0] { let cx2 = ax + s * 7.0; self.ell(cx2, f as f32 - 7.0, 1.9, 1.7, &|nx, ny, _, _, _| Some(if nx + ny < -0.2 { CH[2] } else { CH[1] })); self.fra(cx2 - 1.5, f as f32 - 6.5, cx2 + 1.5, f as f32 - 1.5, CH[0], 1.0); self.fra(cx2 - 1.0, f as f32 - 1.5, cx2, f as f32, wood[2], 1.0); } }
                // the desk and its green lamp (its glass: `rw_room_glows`)
                let (dx0, dx1) = (x0 + 70, x1 - 5); let Some(lx) = desk_lamp(q) else { return }; self.r(dx0, f - 9, dx1, f - 8, wood[3]); self.r(dx0, f - 8, dx1, f - 7, wood[1]); self.r(dx1 - 8, f - 7, dx1 - 1, f, wood[1]); self.r(dx1 - 7, f - 6, dx1 - 2, f - 4, wood[2]); self.p1(dx1 - 5, f - 5, OLD_BRASS[2]); self.r(dx1 - 7, f - 3, dx1 - 2, f - 1, wood[2]); self.p1(dx1 - 5, f - 2, OLD_BRASS[2]);
                self.r(lx, f - 13, lx + 1, f - 10, OLD_BRASS[2]); self.r(lx - 2, f - 10, lx + 3, f - 9, OLD_BRASS[1]); self.r(lx - 4, f - 16, lx + 4, f - 14, hx(0x1c5a3c));
                self.volumes(dx0 + 2, dx0 + 8, f - 9, 3, 9);
            }
            R::Press => {
                // the press, on the wall over its operator: a crown and two iron columns, the bed
                // with a sheet on it (its platen moves with the bar), a handwheel on the left post
                const IRON: [Rgb; 4] = [hx(0x2c2438), hx(0x4c4460), hx(0x786e8c), hx(0xbcb2cc)];
                if let Some(px) = q.kinds.iter().position(|k| *k == Seat::PressBar).map(|i| q.spots[i].0) {
                    let (mx0, mx1) = (px - 10, px + 12);
                    self.r(mx0 + 2, c + 6, mx1 - 2, c + 15, mix(p.w[0], INK, 0.2));
                    self.r(mx0 - 1, c + 3, mx1 + 1, c + 6, IRON[1]); self.r(mx0 - 1, c + 3, mx1 + 1, c + 4, IRON[3]); self.r(mx0 + 1, c + 2, mx1 - 1, c + 3, IRON[2]); self.r(mx0 - 1, c + 5, mx1 + 1, c + 6, IRON[0]); self.p1(mx0 + 1, c + 4, IRON[3]); self.p1(mx1 - 2, c + 4, IRON[3]);
                    for pxx in [mx0, mx1 - 3] { self.r(pxx, c + 6, pxx + 3, c + 18, IRON[1]); self.r(pxx, c + 6, pxx + 1, c + 18, IRON[3]); self.r(pxx + 2, c + 6, pxx + 3, c + 18, IRON[0]); }
                    self.r(mx0 - 1, c + 15, mx1 + 1, c + 18, IRON[1]); self.r(mx0 - 1, c + 15, mx1 + 1, c + 16, IRON[2]); self.r(mx0 + 4, c + 14, mx1 - 4, c + 15, PAPER);
                    self.r(px - 2, c + 6, px + 4, c + 8, IRON[2]);
                }
                // lines of drying sheets across the room, behind everything: what it makes
                let n = (x1 - x0 - 12) / 8; for j in 0..n { let sx = x0 + 7 + j * 8 + (hsh(j, 801) * 2.0) as i32; let busy = q.kinds.iter().position(|k| *k == Seat::PressBar).is_some_and(|i| (-21..15).contains(&(sx - q.spots[i].0))); if busy || sx < x0 + 22 || lamps(q).iter().any(|l| (sx + 2 - l.0).abs() < 6) { continue; }
                    let u = ((sx - x0) as f32 / (x1 - x0) as f32 * 9.0).sin().abs(); let y = c as f32 + 5.0 + u; let h = 6.0 + (hsh(j, 802) * 3.0).floor(); self.fra(sx as f32, y, sx as f32 + 5.0, y + h, hx(0xdcc8c4), 1.0); self.fra(sx as f32, y, sx as f32 + 5.0, y + one, WHITE, 1.0); self.fra(sx as f32 + 5.0 - one, y, sx as f32 + 5.0, y + h, hx(0xa88c94), 1.0); self.fra(sx as f32 + 2.0, y - 1.0, sx as f32 + 3.0, y + 0.5, p.w[3], 1.0);
                    match j % 3 { 0 => { for l in 0..3 { self.fra(sx as f32 + 1.0, y + 2.0 + l as f32 * 1.5, sx as f32 + 4.0 - (l == 2) as i32 as f32, y + 2.0 + l as f32 * 1.5 + one, hx(0x6a4a68), 1.0); } } 1 => { self.ell(sx as f32 + 2.5, y + 3.2, 1.4, 1.4, &|_, _, _, _, _| Some(hx(0xb05a8c))); self.fra(sx as f32 + 1.0, y + 5.2, sx as f32 + 4.0, y + 5.2 + one, hx(0x6a4a68), 1.0); } _ => { self.fra(sx as f32 + 1.0, y + 1.5, sx as f32 + 4.0, y + 4.0, hx(0x5c5090), 1.0); self.fra(sx as f32 + 1.0, y + 5.0, sx as f32 + 3.5, y + 5.0 + one, hx(0x6a4a68), 1.0); } } }
                self.thin((x0 as f32 + 22.0, c as f32 + 4.5), (x1 as f32 - 4.0, c as f32 + 4.5), mix(p.w[4], p.w[2], 0.4));
                for (pt, k) in q.spots.iter().zip(&q.kinds) { let (lx, ly) = *pt;
                    if *k == Seat::Line { // the catwalk, a pile of sheets on it
                        self.r(lx - 8, ly, x1 - 3, ly + 2, wood[1]); self.r(lx - 8, ly, x1 - 3, ly + 1, wood[3]);
                        for sx in [lx - 7, x1 - 6] { self.r(sx, ly + 2, sx + 1, f, wood[2]); self.r(sx + 1, ly + 2, sx + 2, f, wood[0]); }
                        self.r(lx - 7, ly + 6, x1 - 6, ly + 7, wood[1]); self.ln((lx as f32 - 6.0, f as f32 - 1.0), (x1 as f32 - 6.0, ly as f32 + 7.0), wood[1], 0.6);
                        self.r(lx + 4, ly - 1, lx + 8, ly, PAPER); self.r(lx + 4, ly - 2, lx + 7, ly - 1, PAPER_SH);
                    }
                    // the typesetter's step
                    if *k == Seat::Case && ly < f { self.r(lx - 5, ly, lx + 5, f, wood[1]); self.r(lx - 5, ly, lx + 5, ly + 1, wood[3]); self.r(lx - 4, ly + 2, lx + 4, f - 1, wood[0]); }
                    // a tall stool under each writer
                    if *k == Seat::Stool { self.r(lx - 3, f - 6, lx + 4, f - 5, wood[3]); self.r(lx - 3, f - 5, lx - 2, f, wood[2]); self.r(lx + 3, f - 5, lx + 4, f, wood[1]); self.r(lx - 2, f - 2, lx + 3, f - 1, wood[1]); }
                }
                // ink in bottles on a shelf
                self.r(x0 + 4, c + 11, x0 + 21, c + 12, wood[3]); self.r(x0 + 4, c + 12, x0 + 21, c + 13, wood[0]); for (i, ic) in [hx(0x3c50a0), hx(0xa83c64), hx(0x2c8c80), hx(0x241c38)].iter().enumerate() { let px = x0 + 5 + i as i32 * 4; self.r(px, c + 8, px + 3, c + 11, *ic); self.fra(px as f32, c as f32 + 8.0, px as f32 + one, c as f32 + 11.0, mix(*ic, WHITE, 0.5), 1.0); self.p1(px + 1, c + 7, hx(0xd8c8b8)); }
            }
            R::Shop => {
                // the tool board: steel-framed, each tool's outline painted under it
                let (bx0, bx1, by0, by1) = (x0 + 7, x1 - 9, c + 7, f - 13); self.r(bx0 - 1, by0 - 1, bx1 + 1, by1 + 1, STEEL[0]); self.r(bx0 - 1, by0 - 1, bx1 + 1, by0, STEEL[2]); self.r(bx0, by0, bx1, by1, hx(0x2c456c));
                self.each((bx0, by0, bx1, by1), |d, x, y, _, _| if (x - bx0 as f32).rem_euclid(2.0) < one && (y - by0 as f32).rem_euclid(2.0) < one { *d = hx(0x1c2c4c); });
                let tl = [(x0 + 11, 0), (x0 + 18, 1), (x0 + 27, 2), (x0 + 39, 0), (x0 + 47, 3), (x0 + 55, 1), (x0 + 64, 4), (x0 + 72, 2)];
                for (tx0, ty) in tl { if tx0 > bx1 - 8 { break; } let y = by0 + 2; let dk = hx(0x1a2a48);
                    match ty { 0 => { self.r(tx0 + 1, y + 1, tx0 + 2, y + 9, dk); self.r(tx0, y, tx0 + 1, y + 8, STEEL[2]); self.r(tx0 - 1, y, tx0 + 2, y + 2, STEEL[3]); self.p1(tx0, y, STEEL[0]); self.r(tx0 - 1, y + 7, tx0 + 2, y + 9, STEEL[2]); }
                    1 => { self.r(tx0 + 1, y + 2, tx0 + 2, y + 10, dk); self.r(tx0, y + 2, tx0 + 1, y + 9, hx(0xa06a5c)); self.r(tx0 - 2, y, tx0 + 3, y + 2, STEEL[2]); self.r(tx0 - 2, y, tx0 + 3, y + 1, STEEL[3]); }
                    2 => { self.r(tx0, y + 1, tx0 + 7, y + 3, STEEL[3]); for i in 0..7 { self.p1(tx0 + i, y + 3, if i % 2 == 0 { STEEL[2] } else { dk }); } self.r(tx0 + 7, y, tx0 + 10, y + 4, hx(0x8a5a64)); self.p1(tx0 + 8, y + 1, dk); }
                    3 => self.ell(tx0 as f32, y as f32 + 4.0, 3.2, 3.2, &|nx, ny, d, _, _| if d > 0.42 { Some(if nx + ny < -0.3 { hx(0xd8a090) } else { hx(0x94584c) }) } else { None }),
                    _ => { self.ln((tx0 as f32, y as f32), (tx0 as f32 + 3.0, y as f32 + 8.0), STEEL[2], 0.8); self.ln((tx0 as f32 + 4.0, y as f32), (tx0 as f32 + 1.0, y as f32 + 8.0), STEEL[3], 0.8); self.p1(tx0 + 2, y + 4, STEEL[0]); } } }
                // the short bench between its pair (behind them: their faces stay clear)
                let bn: Vec<i32> = q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Bench).map(|(p, _)| p.0).collect();
                if let (Some(&a), Some(&b)) = (bn.iter().min(), bn.iter().max()) { let (bx0, bx1) = (a + 1, (b).max(a + 10));
                    self.r(bx0, f - 6, bx1, f - 5, wood[3]); self.r(bx0, f - 5, bx1, f - 4, wood[1]); for lx in [bx0 + 1, bx1 - 2] { self.r(lx, f - 4, lx + 1, f, wood[1]); } self.r(bx0 + 1, f - 2, bx1 - 1, f - 1, wood[0]); }
                // a crate to sort on, its bin beside it; the step ladder up to the jars; the stool
                // the bench's second worker stands on
                for (i, (p, k)) in q.spots.iter().zip(&q.kinds).enumerate() { let (sx, sy) = *p;
                    match k {
                        Seat::Crate => { self.r(sx - 5, sy, sx + 5, f, wood[1]); self.r(sx - 5, sy, sx + 5, sy + 1, wood[3]); self.r(sx - 5, f - 1, sx + 5, f, wood[0]); self.p1(sx - 3, sy + 1, wood[0]); self.p1(sx + 3, sy + 1, wood[0]);
                            self.r(sx + 6, f - 4, sx + 10, f, STEEL[1]); self.r(sx + 6, f - 4, sx + 10, f - 3, STEEL[2]); self.p1(sx + 7, f - 5, STEEL[3]); }
                        Seat::Ladder => { for (ax, bx) in [(sx - 6, sx - 3), (sx + 6, sx + 3)] { self.ln((ax as f32 + 0.5, f as f32), (bx as f32 + 0.5, sy as f32 + 1.0), wood[2], 0.8); }
                            self.r(sx - 4, sy, sx + 4, sy + 1, wood[3]); self.r(sx - 4, sy + 1, sx + 4, sy + 2, wood[1]); for y in [sy + 4, sy + 7] { let w = 3 + (y - sy) / 3; self.r(sx - w, y, sx + w + 1, y + 1, wood[2]); } }
                        Seat::Bench if q.rise(i) > 0 => { self.r(sx - 4, sy, sx + 4, f, wood[1]); self.r(sx - 4, sy, sx + 4, sy + 1, wood[3]); self.r(sx - 3, sy + 2, sx + 3, f - 1, wood[0]); }
                        _ => {}
                    } }
                // shelf with jars of screws
                if x1 - x0 < 94 { return; }
                self.r(x1 - 22, c + 14, x1 - 4, c + 15, wood[3]); self.r(x1 - 22, c + 15, x1 - 4, c + 16, wood[0]); for i in 0..4 { let px = x1 - 21 + i * 4; let jc = [hx(0xc88a7c), STEEL[3], OLD_BRASS[2], hx(0x7cb4c8)][i as usize]; self.r(px, c + 10, px + 3, c + 14, mix(GLASS_MID, hx(0x2c456c), 0.4)); self.r(px, c + 12, px + 3, c + 14, jc); self.r(px, c + 9, px + 3, c + 10, STEEL[1]); self.fra(px as f32, c as f32 + 10.0, px as f32 + one, c as f32 + 14.0, hx(0xd4ecff), 0.7); }
            }
            R::Meet => {
                // the delegation board, in a frame of wax-rubbed wood
                let (bx0, bx1, by0, by1) = (x0 + 6, x0 + 40, c + 4, c + 19); self.r(bx0 - 2, by0 - 1, bx1 + 2, by1 + 2, wood[1]); self.r(bx0 - 2, by0 - 1, bx1 + 2, by0, wood[3]); self.r(bx0 - 2, by0 - 1, bx0 - 1, by1 + 2, wood[2]); self.r(bx0, by0, bx1, by1, hx(0x232a2e));
                // (the job's tree is chalked on it as it runs: the parent at the top)
                let rx = (bx0 + bx1) / 2; self.r(rx - 1, by0 + 2, rx + 2, by0 + 4, mix(SLATE, CHALK, 0.85));
                // the dais behind the map table, where the back pair stand
                let back: Vec<i32> = q.spots.iter().enumerate().filter(|(i, _)| q.rise(*i) > 0).map(|(_, p)| p.0).collect();
                if let (Some(a), Some(b)) = (back.iter().min(), back.iter().max()) { let top = f - q.spots.iter().enumerate().filter(|(i, _)| q.rise(*i) > 0).map(|(i, _)| q.rise(i)).max().unwrap_or(5);
                    self.r(a - 8, top, b + 8, f, wood[1]); self.r(a - 8, top, b + 8, top + 1, wood[3]); self.r(a - 8, f - 1, b + 8, f, wood[0]); for j in (a - 6..b + 6).step_by(7) { self.r(j, top + 2, j + 5, f - 1, wood[0]); } }
                // wax, dripping from the vault
                for i in 0..(x1 - x0) / 11 { let x = x0 as f32 + 8.0 + hsh(i, 811) * (x1 - x0 - 16) as f32; let t = c as f32 + roof(q, x) - 0.5; let l = 1.5 + 3.0 * hsh(i, 812); self.fra(x.floor(), t, x.floor() + 1.0, t + l, p.w[3], 1.0); self.fra(x.floor(), t, x.floor() + one, t + l, p.w[4], 1.0); self.fpx(x.floor() + 0.5, t + l, p.w[4]); }
                // the hive on its stand: a skep of coiled straw, round; the vent up the wall
                let (hx2, hy) = (x1 - 14, f - 11); self.r(hx2 - 5, hy + 6, hx2 - 4, f, wood[2]); self.r(hx2 + 5, hy + 6, hx2 + 6, f, wood[1]); self.r(hx2 - 7, hy + 5, hx2 + 8, hy + 6, wood[3]);
                self.each((hx2 - 8, hy - 8, hx2 + 9, hy + 5), |d, x, y, _, _| { let v = (hy as f32 + 5.0 - y) / 13.0; let half = 7.2 * (1.0 - v.powf(2.6)).max(0.0).sqrt(); let u = (x - hx2 as f32 - 0.5) / half.max(0.01); if u.abs() > 1.0 { return; }
                    let coil = (hy as f32 + 5.0 - y + u * u * 0.6).rem_euclid(2.0); let l = -u * 0.8 + 0.2; *d = if coil < one { HONEY[0] } else if l > 0.6 { HONEY[2] } else if l > -0.15 { mix(HONEY[1], HONEY[2], 0.35) } else { mix(HONEY[0], HONEY[1], 0.6) }; });
                self.ell(hx2 as f32 + 0.5, hy as f32 + 4.6, 1.8, 2.2, &|_, _, _, _, _| Some(hx(0x1c140c)));
                self.rw_tube_v(x1 - 2, c - 2, hy - 2, OLD_BRASS); self.r(hx2 + 1, hy - 9, x1 - 1, hy - 8, OLD_BRASS[1]); self.r(hx2 + 1, hy - 10, x1 - 1, hy - 9, OLD_BRASS[3]);
            }
            R::Engine => {
                // a big duct under the ceiling, pipes and valves (from the boiler's side to the wheel)
                self.r(x0 + 24, c + 5, x1 - 3, c + 6, STEEL[0]);
                for (y, h, lo) in [(f - 22, 2, x0 + 30), (f - 18, 1, x0 + 30)] { self.r(lo, y, x1 - 22, y + h, STEEL[1]); self.fra(lo as f32, y as f32, x1 as f32 - 22.0, y as f32 + one, STEEL[3], 1.0); let mut x = lo + 6; while x < x1 - 24 { self.r(x, y - 1, x + 2, y + h + 1, STEEL[2]); self.p1(x, y - 1, STEEL[3]); self.p1(x + 1, y + h, STEEL[0]); x += 17; } }
                for vx in [x0 + 44, x0 + 70] { if vx > x1 - 28 { break; } self.r(vx, f - 24, vx + 1, f - 22, STEEL[2]); self.ell(vx as f32 + 0.5, f as f32 - 25.0, 2.6, 1.6, &|nx, ny, d, _, _| if d > 0.45 { Some(if nx + ny < -0.2 { hx(0xc86a78) } else { hx(0x84404e) }) } else { None }); }
                // the flywheel's pedestal, its belt pulley on the line shaft under the ceiling
                let (wx, wy) = flywheel(q); if has_wheel(q) { self.ell(wx as f32 + 0.5, wy as f32 + 0.5, 11.0, 11.0, &|_, _, d, _, _| Some(if d > 0.93 { p.w[0] } else { mix(p.w[0], p.w[1], 0.45) })); self.r(wx - 4, wy + 2, wx + 5, f, STEEL[0]); self.r(wx - 4, wy + 2, wx - 3, f, STEEL[1]); self.r(wx - 6, f - 2, wx + 7, f, hx(0x20262e)); self.r(wx - 6, f - 2, wx + 7, f - 1, STEEL[1]); }
                self.r(x0 + 4, c + 3, x1 - 3, c + 4, STEEL[1]); if has_wheel(q) { self.ell(wx as f32 + 0.5, (c + 3) as f32 + 0.5, 2.5, 2.5, &|nx, ny, _, _, _| Some(if nx + ny < -0.3 { STEEL[3] } else { STEEL[2] })); }
                self.rw_drum_still(q);
                // the coal: a heap with blue lights on its faces, a few lumps rolled off it
                self.ell((x0 + 10) as f32, (f - 1) as f32, 7.5, 4.5, &|nx, ny, d, x, y| { if d > 0.8 && hsh(x, y * 3) > 0.5 { return None; } let h = hsh(x / 2, y / 2); Some(if h > 0.86 { hx(0x6c84a8) } else if h > 0.6 { hx(0x38465c) } else if nx + ny < -0.3 { hx(0x242c3a) } else { hx(0x12161e) }) }); self.r(x0 + 3, f - 1, x0 + 18, f, hx(0x12161e)); self.p1(x0 + 20, f - 1, hx(0x242c3a));
                // a firebox for each stoker, on the side it faces: an iron face, a door, a rose
                // slit of fire; a scuttle of coal behind it. The catwalk up to the gauges.
                for (i, (s, k)) in q.spots.iter().zip(&q.kinds).enumerate() { let fc = if q.face[i] < 0 { -1 } else { 1 };
                    if *k == Seat::Stoke { let dx = if fc > 0 { s.0 + 6 } else { s.0 - 10 };
                        self.r(dx - 1, f - 12, dx + 5, f, hx(0x262e38)); self.r(dx - 2, f - 13, dx + 6, f - 12, STEEL[2]); self.r(dx - 1, f - 12, dx, f, STEEL[1]); self.r(dx, f - 10, dx + 4, f - 4, STEEL[0]); self.r(dx, f - 10, dx + 4, f - 9, STEEL[1]); self.p1(dx + 3, f - 7, OLD_BRASS[2]); self.r(dx + 1, f - 8, dx + 3, f - 7, hx(0xd86078)); self.r(dx + 1, f - 6, dx + 3, f - 5, hx(0x9c3450));
                        self.r(dx, f - 3, dx + 4, f - 2, hx(0xa83450)); self.r(dx + 1, f - 3, dx + 3, f - 2, hx(0xffa4a8));
                        let cxs = s.0 - 7 * fc; if cxs > x0 + 18 { self.r(cxs - 2, f - 3, cxs + 3, f, STEEL[1]); self.r(cxs - 2, f - 3, cxs + 3, f - 2, hx(0x12161e)); self.p1(cxs, f - 4, hx(0x38465c)); } }
                    if *k == Seat::Gauge { let top = s.1;
                        self.r(s.0 - 9, top, s.0 + 10, top + 2, STEEL[1]); self.r(s.0 - 9, top, s.0 + 10, top + 1, STEEL[2]);
                        for sx in [s.0 - 8, s.0 + 8] { self.r(sx, top + 2, sx + 1, f, STEEL[1]); self.r(sx + 1, top + 2, sx + 2, f, STEEL[0]); } self.ln((s.0 as f32 - 7.0, f as f32 - 1.0), (s.0 as f32 + 8.0, top as f32 + 3.0), STEEL[0], 0.7); self.ln((s.0 as f32 + 8.0, f as f32 - 1.0), (s.0 as f32 - 7.0, top as f32 + 3.0), STEEL[0], 0.7);
                        self.r(s.0 - 9, top - 5, s.0 + 10, top - 4, STEEL[2]); for sx in [s.0 - 9, s.0 + 9] { self.r(sx, top - 5, sx + 1, top, STEEL[2]); } }
                }
                for x in engine_lamps(q) { self.r(x - 2, c + 3, x + 3, c + 4, STEEL[2]); }
            }
            R::Lounge => self.rw_spring_still(q),
            R::Dorm => {
                // a round-topped berth cut in the rock for each pair of bunks, a star over it
                let xs = bunk_xs(q);
                for &bx in &xs { let mx = bx as f32 + 1.0; let hw = 9.0;
                    self.each((bx - 10, f - 32, bx + 13, f), |d, x, y, gx, gy| { let up = f as f32 - 22.0 - y; let e = if up < 0.0 { (x - mx).abs() / hw } else { ((x - mx) / hw).hypot(up / 5.5) }; if e > 1.12 { return; }
                        *d = if e > 1.0 { if x < mx { p.w[3] } else { p.w[2] } } else if (1.0 - e) * hw < 1.0 { mix(p.w[0], INK, 0.3) } else { let n = hsh(gx * 3, gy * 7); if n > 0.988 { p.w[3] } else { tone(&p.w, 0.5 + 0.5 * (y - f as f32 + 28.0) / 28.0, gx, gy) } }; });
                    // the bunks: turned posts, two mattresses, pillows, a patched blanket folded at the foot
                    for px in [bx - 9, bx + 9] { self.r(px, f - 26, px + 2, f, wood[1]); self.r(px, f - 26, px + 1, f, wood[3]); self.ell(px as f32 + 1.0, f as f32 - 27.0, 1.4, 1.4, &|nx, ny, _, _, _| Some(if nx + ny < 0.0 { mix(wood[3], WHITE, 0.3) } else { wood[2] })); }
                    for (bi, by) in [f - 4, f - 15].into_iter().enumerate() { self.r(bx - 8, by, bx + 9, by + 2, hx(0xc4bce0)); self.r(bx - 8, by + 1, bx + 9, by + 2, hx(0x8c84b4)); self.r(bx - 7, by + 2, bx + 9, by + 4, wood[1]); self.r(bx - 7, by + 2, bx + 9, by + 3, wood[2]); self.r(bx - 7, by - 1, bx - 3, by, hx(0xeeeaff));
                        let bl = [[hx(0x6c8cc8), hx(0x4c68a4)], [hx(0xa878b8), hx(0x7c5494)], [hx(0x58a8a4), hx(0x3c7c80)]][((bi as i32 + bx / 7) % 3) as usize]; self.r(bx + 4, by - 1, bx + 9, by + 1, bl[0]); self.r(bx + 4, by + 1, bx + 9, by + 2, bl[1]); }
                    for ry in (f - 13..f - 4).step_by(3) { self.r(bx + 8, ry, bx + 9, ry + 1, wood[3]); } }
                // the glow-worms' threads, behind everything (their beads: `rw_room_glows`)
                for (x, len, _) in threads(q) { let y = c as f32 + roof(q, x); self.fra(x, y, x + one, y + len, mix(p.w[3], p.w[4], 0.3), 0.7); }
            }
            R::Out => {}
        }
    }
    /// A row of books on a shelf at `y`, spines up to `h` tall: bound in the study's colours.
    fn volumes(&mut self, x0: i32, x1: i32, y: i32, h: i32, seed: i32) {
        const C: [Rgb; 7] = [hx(0x3c7a5c), hx(0x8c4456), hx(0x3c6488), hx(0xb0a488), hx(0x6a5090), hx(0x70904c), hx(0x2c5a64)];
        let one = 1.0 / self.k as f32; let mut x = x0; let mut i = 0;
        while x < x1 { let w = (2 + (hsh(i, seed + 821) * 1.6) as i32).min(x1 - x); let t = h - (hsh(i, seed + 822) * 2.4) as i32; let c = C[(hsh(i, seed + 823) * 70.0) as usize % 7];
            if hsh(i, seed + 824) > 0.08 { self.r(x, y - t, x + w, y, c); self.fra(x as f32, (y - t) as f32, x as f32 + one, y as f32, mix(c, WHITE, 0.35), 1.0); self.fra((x + w) as f32 - one, (y - t) as f32, (x + w) as f32, y as f32, mix(c, INK, 0.45), 1.0); if t > 3 { self.fra(x as f32 + one, (y - t) as f32 + 1.0, (x + w) as f32 - one, (y - t) as f32 + 1.0 + one, hx(0xe4dcbc), 0.8); } }
            x += w; i += 1; }
    }
    /// the net's two tubes, down the periscope room's right wall
    fn rw_net_tubes(&mut self, q: &Rm4, rw: &Rw) {
        let (x1, f) = (q.x1, q.fy);
                // the net's two tubes, down the right wall (capsules ride them)
                let (xa, xb) = (x1 - 8, x1 - 5); let (ytop, ybot) = (rw.crust - 6, f);
                for x in [xa, xb] { self.r(x - 1, ytop, x + 2, ybot, mix(GLASS_IN, INK, 0.1)); self.r(x - 1, ytop, x, ybot, GLASS_MID); self.r(x + 1, ytop, x + 2, ybot, GLASS_DARK); let mut y = ytop + 4; while y < ybot { self.r(x - 2, y, x + 3, y + 1, OLD_BRASS[1]); y += 11; } }
                self.r(xa - 3, ytop - 3, xb + 4, ytop, OLD_BRASS[2]); self.r(xa - 3, ytop - 3, xb + 4, ytop - 2, OLD_BRASS[3]);
    }
    /// A room's moving things behind the agents, drawn every frame (then lit as the room is).
    fn rw_room_anim(&mut self, q: &Rm4, cx: &Cx) {
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy); let t = self.t;
        match q.r {
            R::Front => {
                // the bell: rings while anyone asks
                let ring = cx.ask > 0 && (t * 2.0).fract() < 0.6;
                if x1 - x0 > 80 { self.porch_bell(porch_bell_x(q), c + 4, if let Some(o) = self.bell_swing() { o } else if cx.ask > 0 { ((t * 4.0).sin() * 1.4).round() as i32 } else { 0 }, ring); }
            }
            R::Web => {
                let sx = cx.rw.scope; let on = cx.lit(R::Web);
                self.p1(sx + 8, f - 11, if on > 0.5 { hx(0xa0e0ff) } else { hx(0x3a5a6a) });
                let tx0 = x0 + 36; if x1 - x0 >= 68 { self.globe((tx0 + 20) as f32, (f - 13) as f32, 4.0, on > 0.5, cx.clock(R::Web)); }
            }
            R::Study => {
                let (kx, ky) = (x0 + 30, c + 5);
                let a = (t * 1.6).sin() as f32 * 0.35; self.ln((kx as f32 + 0.5, ky as f32 + 6.0), (kx as f32 + 0.5 + a * 8.0, ky as f32 + 13.0), OLD_BRASS[1], 0.6); self.p1(kx + (a * 8.0).round() as i32, ky + 13, OLD_BRASS[3]);
                if x1 - x0 >= 76 { self.rw_slate(q, (cx.chalk.0, cx.chalk.1), cx.chalk.2); }
                let lx = x1 - 10; if cx.lit(R::Study) > 0.3 && x1 - x0 >= 90 { self.glow(lx as f32, (f - 10) as f32, 14.0, hx(0xfff0b0), 0.18 * cx.lit(R::Study)); }
            }
            R::Press => {
                // the platen comes down as the operator pulls the bar (still when nobody does);
                // the handwheel on the left post turns with it
                if let Some(si) = q.kinds.iter().position(|k| *k == Seat::PressBar) {
                    let px = q.spots[si].0; let (mx0, mx1) = (px - 10, px + 12);
                    let v = cx.in_room(R::Press).iter().find(|(i, s)| *s == si && cx.ats[*i].dact == Act::Work).map_or(0.0, |&(i, _)| press_pull(seed_of(cx.ags[i].s.id), si, t));
                    let pl = (v * 5.0).round() as i32;
                    self.r(px, c + 8, px + 2, c + 9 + pl, STEEL[2]); self.r(mx0 + 3, c + 9 + pl, mx1 - 3, c + 11 + pl, STEEL[3]); self.r(mx0 + 3, c + 11 + pl, mx1 - 3, c + 12 + pl, STEEL[1]);
                    self.gear((mx0 - 3) as f32, (c + 9) as f32, 2.5, 5, v as f64 * 2.5);
                }
            }
            R::Shop => {
                // a gear train, turning with the machine's load
                // (three meshing gears, 8, 6 and 5 teeth: each turns one tooth for its neighbour's
                // one, so the train turns at the room's work, never blurring)
                let rev = 0.3; let (gx, gy) = shop_gears(q);
                let tau = std::f64::consts::TAU; let th = cx.clock(R::Shop) * rev * tau;
                self.gear(gx, gy, 6.0, 8, th);
                self.gear(gx + 9.5, gy - 5.5, 4.0, 6, -th * 8.0 / 6.0 + tau / 12.0);
                self.gear(gx + 16.5, gy - 0.5, 3.0, 5, th * 8.0 / 5.0);
            }
            R::Meet => {
                let (bx0, bx1, by0, by1) = (x0 + 6, x0 + 40, c + 4, c + 19);
                // the job's tree: the parent at the top, a line down to each helper (one dot each),
                // a helper's dot lit while its bee is out
                let n = cx.subs.min(6) as i32; let rx = (bx0 + bx1) / 2;
                let step = ((bx1 - bx0 - 6) / n.max(1)).min(6); let w0 = rx - step * (n.max(1) - 1) / 2;
                for i in 0..n.max(1) { let x = w0 + i * step; let lit = n > 0 && ((cx.clock(R::Meet) * 0.5 + i as f64 * 0.37).fract() < 0.7);
                    let (ty, by) = (by0 + 4, by1 - 6); self.thin((rx as f32 + 0.5, ty as f32), (rx as f32 + 0.5, (ty + by) as f32 / 2.0), mix(SLATE, CHALK, 0.45));
                    self.thin((rx as f32 + 0.5, (ty + by) as f32 / 2.0), (x as f32 + 0.5, (ty + by) as f32 / 2.0), mix(SLATE, CHALK, 0.45)); self.thin((x as f32 + 0.5, (ty + by) as f32 / 2.0), (x as f32 + 0.5, by as f32), mix(SLATE, CHALK, 0.45));
                    self.r(x - 1, by, x + 2, by + 2, if lit { HONEY[2] } else { mix(SLATE, CHALK, 0.5) }); }
            }
            R::Engine => {
                let bx0 = x0 + 6; self.rw_drum(q, cx.m.cpu);
                // the gauges either side of the catwalk (the one on it reads them)
                self.gauge((x0 + 37) as f32, (c + 9) as f32, 4.5, cx.m.load / (cx.m.n.0 + cx.m.n.1).max(1) as f32); if x1 - x0 >= 68 { self.gauge((x0 + 59) as f32, (c + 9) as f32, 4.5, cx.m.cpu); }
                if cx.m.cpu > 0.75 { self.puffa(bx0 + 15, c + 3, 0.0, 0.8); self.puffa(bx0 + 15, c + 3, 0.33, 0.8); }
                // the flywheel runs on the machine (faster with the CPU), with or without anyone
                // here: a steel rim, six spokes, its hub lilac with the GPU; the belt up to the
                // line shaft
                if !has_wheel(q) { return; }
                let (wx, wy) = flywheel(q); let a = (self.wheel * std::f64::consts::TAU) as f32; let g = cx.m.gpu;
                let (fx, fy) = (wx as f32 + 0.5, wy as f32 + 0.5);
                for s in [-1.0f32, 1.0] { self.ln((fx + s * 8.5, fy), (fx + s * 2.0, (c + 3) as f32 + 0.5), hx(0x5a5048), 0.6); }
                // (the belt's seam runs up it)
                let v = (self.wheel * 3.0).fract() as f32; self.fpx(fx - 8.5 + v * 6.5, fy - v * (fy - c as f32 - 3.5), hx(0x6a6058));
                self.ell(fx, fy, 9.0, 9.0, &|nx, ny, d, _, _| {
                    if d > 0.8 { return Some(if d > 0.95 { hx(0x2a3038) } else if nx + ny < -0.3 { hx(0xb0bcc8) } else { hx(0x7a8692) }); }
                    if d < 0.22 { return Some(mix(hx(0x5a6470), hx(0xc8a8f0), g)); }
                    let ang = ny.atan2(nx) - a; if (ang * 3.0).sin().abs() < 0.16 / d { Some(if nx + ny < 0.0 { hx(0x8a96a2) } else { hx(0x5a6470) }) } else { None } });
                if g > 0.1 { self.glow(fx, fy, 3.0 + 4.0 * g, hx(0xc8a0ff), 0.08 + 0.2 * g); }
                // the boiler's whistle lets off a wisp of steam every 5 s
                let (_, u) = lp(t, 5.0, 7, 3); if u < 0.4 { let v = u / 0.4; self.fpa(bx0 as f32 + 14.5 + v * 2.0, (c + 1) as f32 - v * 3.0 + 3.0, hx(0xc4ccd2), 0.5 * (1.0 - v)); self.fpa(bx0 as f32 + 15.0 + v * 2.5, (c + 1) as f32 - v * 3.0 + 2.5, hx(0xc4ccd2), 0.35 * (1.0 - v)); }
            }
            R::Lounge => self.rw_spring_back(q),
            R::Dorm => {
                let (lx, ly) = (x0 + 6, f - 2);
                let pulse = 0.75 + 0.25 * (t * 0.5).sin() as f32; self.glow(lx as f32 + 1.0, (ly - 6) as f32, 12.0, hx(0xff9ac0), 0.18 * pulse);
                // the lowest bead on each glow-worm's thread breathes, a little light round it
                for (x, len, i) in threads(q) { let y = c as f32 + roof(q, x) + len; let a = 0.35 + 0.65 * ((t * 0.5 + hsh(i, 62) as f64 * 9.0).sin() * 0.5 + 0.5) as f32;
                    if i % 3 == 0 { self.glow(x + 0.25, y + 0.25, 2.5, hx(0x6cf0dc), 0.22 * a); } self.fpa(x, y, hx(0xd4fff4), a); if self.k == 2 { self.fpa(x, y - 0.5, hx(0x8cf8e4), a * 0.8); } }
            }
            R::Out => {}
        }
    }
    /// the room's things in front of the agents
    fn rw_room_front(&mut self, q: &Rm4, cx: &Cx) {
        let f = q.fy; let t = self.t; let wood = hue(q.r).wood;
        match q.r {
            R::Press => {
                // the partners' desk between the two writers (each brings its typewriter); the
                // type case before the typesetter, under its face
                let st: Vec<i32> = q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Stool).map(|(p, _)| p.0).collect();
                if let (Some(&a), Some(&b)) = (st.iter().min(), st.iter().max()) { let (dx0, dx1) = (a + 2, b - 1).min((a + 2, a + 14)); let dx1 = dx1.max(dx0 + 8);
                    self.r(dx0, f - 7, dx1, f - 6, wood[3]); self.r(dx0, f - 6, dx1, f - 5, wood[1]); self.r(dx0 + 1, f - 5, dx1 - 1, f - 1, mix(wood[0], INK, 0.15)); self.r(dx0 + 1, f - 5, dx1 - 1, f - 4, wood[0]); self.p1((dx0 + dx1) / 2, f - 3, OLD_BRASS[1]); }
                for (p, k) in q.spots.iter().zip(&q.kinds) { if *k != Seat::Case { continue; } let cx0 = p.0;
                    self.r(cx0 - 7, f - 10, cx0 + 8, f - 7, mix(wood[1], INK, 0.1)); self.r(cx0 - 7, f - 10, cx0 + 8, f - 9, wood[3]); for j in 0..5 { self.p1(cx0 - 5 + j * 3, f - 8, mix(wood[0], INK, 0.4)); }
                    for lx in [cx0 - 6, cx0 + 6] { self.r(lx, f - 7, lx + 1, f, wood[0]); } }
            }
            R::Shop => { // the short bench between its pair, the anvil, the vice on its post, the boilers of those who spawned processes
                for (i, (p, k)) in q.spots.iter().zip(&q.kinds).enumerate() { let fc = if q.face[i] < 0 { -1 } else { 1 }; let sx = p.0;
                    match k {
                        Seat::Anvil => { let ax = sx + 7 * fc; self.r(ax - 3, f - 5, ax + 4, f - 4, STEEL[3]); self.r(ax - 3, f - 4, ax + 4, f - 3, STEEL[2]); if fc > 0 { self.r(ax + 4, f - 5, ax + 6, f - 4, STEEL[2]); } else { self.r(ax - 5, f - 5, ax - 3, f - 4, STEEL[2]); } self.r(ax - 1, f - 3, ax + 2, f - 1, STEEL[1]); self.r(ax - 3, f - 1, ax + 4, f, STEEL[0]); }
                        Seat::Vice => { let vx = sx + 7 * fc; self.r(vx, f - 9, vx + 1, f, STEEL[0]); self.r(vx - 2, f - 11, vx + 3, f - 9, STEEL[2]); self.r(vx - 2, f - 11, vx + 3, f - 10, STEEL[3]); self.r(vx - 3, f - 1, vx + 4, f, STEEL[0]); self.p1(vx + 3, f - 10, STEEL[1]); }
                        _ => {}
                    } }
                for (i, sp2) in cx.in_room(R::Shop) { let n = cx.ags[i].procs; let sx = q.spots[sp2].0; if q.rise(sp2) > 0 || !matches!(q.kinds[sp2], Seat::Bench | Seat::Anvil) { continue; } for b in 0..n.min(2) as i32 { let bx = sx - 7 - b * 4; self.r(bx, f - 6, bx + 3, f - 3, COPPER[2]); self.p1(bx + 1, f - 7, COPPER[1]); let u = ((t * 0.6 + b as f64 * 0.41 + i as f64 * 0.13).fract()) as f32; self.lna((bx as f32 + 1.5 + (u * 5.0).sin(), (f - 8) as f32 - u * 6.0), (bx as f32 + 2.0 + (u * 5.0).sin(), (f - 9) as f32 - u * 6.0), hx(0xd8e0e4), 0.7, 0.5 * (1.0 - u)); } }
            }
            R::Lounge => self.rw_spring_front(q, cx),
            R::Meet => { // the round map table, before the pair on the dais: their faces clear over it
                let (tc, top) = map_table(q);
                self.ell(tc as f32 + 0.5, top as f32 + 0.5, 9.0, 1.6, &|_, ny, _, _, _| Some(if ny < -0.2 { wood[3] } else { wood[2] }));
                self.r(tc - 1, top + 2, tc + 2, f, wood[0]); self.r(tc - 4, f - 1, tc + 5, f, wood[0]);
                self.r(tc - 5, top - 1, tc + 5, top, hx(0xe8dcc0)); self.r(tc - 2, top - 1, tc, top, hx(0x6a8a5a)); self.p1(tc + 2, top - 1, hx(0x8a5a4a));
            }
            _ => {}
        }
    }
    /// The porch's big bell, hung from its bracket at (`x`, `y`): dark bronze, swinging `sw` std
    /// px at its mouth while anyone asks; amber only on its rim and the ring's ticks, a small glow
    /// as it rings.
    fn porch_bell(&mut self, x: i32, y: i32, sw: i32, ring: bool) {
        const BRONZE: [Rgb; 4] = [hx(0x3a2c1a), hx(0x5a4428), hx(0x7a5e38), hx(0x9a7c50)];
        let rows = [1, 2, 2, 3, 3, 4];
        for (j, w) in rows.iter().enumerate() {
            let yy = y + j as i32; let o = (sw * j as i32) / 5;
            self.r(x - w + o, yy, x + w + 1 + o, yy + 1, BRONZE[1]); self.r(x - w + o, yy, x - w + 1 + o, yy + 1, BRONZE[3]); self.r(x - w + 1 + o, yy, x - w + 2 + o, yy + 1, BRONZE[2]); self.r(x + w + o, yy, x + w + 1 + o, yy + 1, BRONZE[0]);
        }
        let (my, o) = (y + rows.len() as i32, sw);
        self.r(x - 4 + o, my, x + 5 + o, my + 1, if ring { AMBER } else { mix(BRONZE[2], AMBER, 0.35) });
        self.r(x - o.signum() + o, my + 1, x + 1 - o.signum() + o, my + 2, BRONZE[0]);
        if ring {
            self.glow(x as f32 + 0.5 + o as f32, my as f32, 6.0, AMBER, 0.15);
            for s in [-1, 1] { for (dx, dy) in [(6, -3), (7, -1), (6, 1)] { self.p1(x + o + s * dx + if s < 0 { 1 } else { 0 }, my + dy, AMBER); } }
        }
    }
    /// A steel gear of radius `r` (std px) with `n` square teeth 1 px deep, turned to angle `a`
    /// (radians): the teeth move, the body does not blur. A top-left rim light, a dark hub with
    /// an axle dot.
    fn gear(&mut self, cx: f32, cy: f32, r: f32, n: u32, a: f64) {
        const ST: [Rgb; 4] = [hx(0x2a3038), hx(0x3e4650), hx(0x5a6470), hx(0x8a96a2)];
        let (a, ro, nf) = (a as f32, r + 1.0, n as f32);
        self.ell(cx, cy, ro, ro, &|nx, ny, d, _, _| {
            let rr = d * ro; let ang = ny.atan2(nx) - a;
            let cell = (ang / std::f32::consts::TAU * nf).rem_euclid(1.0);
            if rr > r { return (cell < 0.45).then_some(if nx + ny < -0.2 { ST[3] } else { ST[1] }); }
            Some(if rr < 0.8 { ST[3] } else if rr < r * 0.38 { ST[0] } else if rr > r - 1.0 { if nx + ny < -0.3 { ST[3] } else if nx + ny > 0.5 { ST[1] } else { ST[2] } } else { ST[2] })
        });
    }
    /// a dial: 0..1 sweeps the needle from left to right; red past 0.9
    fn gauge(&mut self, cx: f32, cy: f32, r: f32, v: f32) {
        let v = v.clamp(0.0, 1.0); self.ell(cx, cy, r, r, &|nx, ny, d, _, _| Some(if d > 0.8 { OLD_BRASS[2] } else if ny < 0.2 && nx > 0.55 && d > 0.55 { hx(0xb84450) } else { hx(0xc0bcc8) }));
        let ang = std::f32::consts::PI * (1.0 + v); self.thin((cx, cy), (cx + ang.cos() * r * 0.75, cy + ang.sin() * r * 0.75), INK);
    }
    /// a brass pipe, vertical
    fn rw_tube_v(&mut self, x: i32, y0: i32, y1: i32, m: [Rgb; 4]) { self.r(x - 1, y0, x + 2, y1, m[2]); self.r(x - 1, y0, x, y1, m[3]); self.r(x + 1, y0, x + 2, y1, m[1]); let mut y = y0 + 3; while y < y1 - 1 { self.r(x - 2, y, x + 3, y + 1, m[1]); y += 9; } }
}
fn rw_hx(rw: &Rw) -> i32 { rw.hatch }
/// whether the engine room is wide enough for its flywheel
fn has_wheel(q: &Rm4) -> bool { q.x1 - q.x0 >= 88 }
/// the engine's flywheel: its middle (std px), by the right wall
fn flywheel(q: &Rm4) -> (i32, i32) { (q.x1 - 14, q.fy - 12) }
/// where the porch's big bell hangs: at its far end, clear of the back row's bells
fn porch_bell_x(q: &Rm4) -> i32 { q.x1 - 9 }
/// the workshop's gear train: in the top left, under the room's name, between its lamps
fn shop_gears(q: &Rm4) -> (f32, f32) {
    let ls = lamps(q); let (a, b) = (q.x0 + 14, ls.first().map_or(q.x0 + 60, |l| l.0));
    let gx = if b - a > 34 { (a + 8) as f32 } else { ls.windows(2).map(|w| (w[0].0, w[1].0)).max_by_key(|w| w.1 - w.0).map_or(a + 8, |w| (w.0 + w.1) / 2 - 8) as f32 };
    (gx, (q.ceil + 12) as f32)
}
/// where the porch's count starts on its top beam (std px): right of the hatch, over number 1
fn porch_line_x(rw: &Rw, q: &Rm4) -> i32 { let x = (rw.hatch + 8).max(q.x0 + 6); x + x % 2 }

/// a Catmull-Rom curve through `pts`, a point every `step` std px or so
fn spline(pts: &[(f32, f32)], step: f32) -> Vec<(f32, f32)> {
    let n = pts.len(); if n < 2 { return pts.to_vec(); }
    let mut out = vec![];
    for i in 0..n - 1 { let (p0, p1, p2, p3) = (pts[i.saturating_sub(1)], pts[i], pts[i + 1], pts[(i + 2).min(n - 1)]);
        let m = (((p2.0 - p1.0).hypot(p2.1 - p1.1)) / step).ceil().max(1.0) as i32;
        for j in 0..m { let t = j as f32 / m as f32; let (t2, t3) = (t * t, t * t * t);
            let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3);
            out.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1))); } }
    out.push(pts[n - 1]); out
}
