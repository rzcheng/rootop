// ================================================================ ROUND 4: the Rootworks — the cutaway and its rooms
/// what a frame needs to know
struct Cx<'a> { t0: f64, rw: &'a Rw, sim: &'a Sim, ags: &'a [Ag], ats: &'a [At], m: &'a Mach, t: f64, ask: usize, turn: usize, oldest: f64, subs: u16 }
impl<'a> Cx<'a> {
    fn lit(&self, r: R) -> f32 { self.sim.lit(r, self.t) }
    fn clock(&self, r: R) -> f64 { self.sim.on_time(r, self.t) }
    fn wait_age(&self, i: usize) -> f64 { if !self.ags[i].wt.is_nan() { return self.t - self.ags[i].wt; } let q = &self.sim.q[i]; let mut since = if q.start.act == Act::Wait { self.t0 - self.ags[i].age0 } else { f64::NAN }; for e in &q.evs { if e.t > self.t { break; } if e.act == Act::Wait && !(since == since) { since = e.t; } else if e.act != Act::Wait { since = f64::NAN; } } self.t - since }
    /// what it was doing before its latest change
    fn prev_act(&self, i: usize) -> Act { let q = &self.sim.q[i]; let mut p = q.start.act; let mut c = q.start.act; for e in &q.evs { if e.t > self.t { break; } p = c; c = e.act; } p }
    /// who is parked in a room (index, spot)
    fn in_room(&self, r: R) -> Vec<(usize, usize)> { self.ats.iter().enumerate().filter(|(_, a)| a.st == St::Parked && a.room == r).map(|(i, a)| (i, a.spot)).collect() }
}
const SOIL: [Rgb; 4] = [hx(0x3b2a1e), hx(0x31231a), hx(0x281d16), hx(0x1f1812)];
const ROOT: [Rgb; 4] = [hx(0x2e1f14), hx(0x4a3220), hx(0x6a4a2e), hx(0x8a6640)];
const CHALK: Rgb = hx(0xe4e8dc);
const SLATE: Rgb = hx(0x1e2622);
const HONEY: [Rgb; 3] = [hx(0x6a5a3a), hx(0x9a8a5a), hx(0xcfc49a)];
fn wall_rw(r: R) -> [Rgb; 3] {
    match r {
        R::Front => [hx(0x4a3628), hx(0x412f22), hx(0x37281d)], R::Web => [hx(0x1f3638), hx(0x1a2e30), hx(0x152628)],
        R::Study => [hx(0x2f3b27), hx(0x293421), hx(0x222c1c)], R::Press => [hx(0x402c21), hx(0x37261c), hx(0x2e2018)],
        R::Shop => [hx(0x28323c), hx(0x222b34), hx(0x1c242c)], R::Meet => [hx(0x4a3818), hx(0x413114), hx(0x372a11)],
        R::Engine => [hx(0x272725), hx(0x21211f), hx(0x1b1b19)], R::Lounge => [hx(0x2c3b3c), hx(0x263335), hx(0x202b2d)],
        R::Dorm => [hx(0x30263a), hx(0x292032), hx(0x221b2a)], R::Out => [hx(0x202020); 3],
    }
}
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
    /// soft drips over the soil; dark humus full of fine roots; a warmer loam with a line of
    /// gravel; then cooler, stonier subsoil. Boundaries wave and dither, pixel-art fashion.
    fn rw_soil(&mut self, rw: &Rw) {
        let k = self.k; let kf = k as f32; let (w, h) = (rw.w * k, rw.h * k); let c = rw.crust as f32;
        // the layers (std px under the crust), each a pair of tones
        const HUM: [Rgb; 2] = [hx(0x2c1f16), hx(0x34251a)];
        const LOAM: [Rgb; 2] = [hx(0x4a3424), hx(0x3f2c1f)];
        const SUB: [Rgb; 2] = [hx(0x33261c), hx(0x261d16)];
        let bayer = |x: i32, y: i32| [0.0, 0.5, 0.75, 0.25][((x & 1) + 2 * (y & 1)) as usize];
        for y in rw.crust * k..h { let ys = (y as f32 + 0.5) / kf; for x in 0..w { let xs = (x as f32 + 0.5) / kf;
            let wave = 1.4 * (xs * 0.045 + 0.3).sin() + 0.8 * (xs * 0.16 + 1.1).sin();
            let d = ys - c + wave * 0.6; let dd = d + (bayer(x, y) - 0.5) * 1.6;
            let deep = (rw.h as f32 - c - 30.0).max(1.0);
            let mut col = if dd < 9.0 { mix(HUM[0], HUM[1], (d / 9.0).clamp(0.0, 1.0) * 0.9) }
                else if dd < 26.0 { mix(LOAM[0], LOAM[1], ((d - 9.0) / 17.0).clamp(0.0, 1.0)) }
                else { mix(SUB[0], SUB[1], ((d - 26.0) / deep).clamp(0.0, 1.0)) };
            // flecks, a std px each: lighter grit and darker crumbs
            let n = hsh(x + 3, y * 7 + 1);
            if n > 0.95 { col = mix(col, hx(0x6a5038), 0.4); } else if n < 0.04 { col = mix(col, INK, 0.28); }
            self.cv.set(x, y, col);
        } }
        // a line of gravel along the top of the loam
        let mut gx = 2.0; let mut i = 0;
        while gx < rw.w as f32 { let wave = 1.4 * (gx * 0.045 + 0.3).sin() + 0.8 * (gx * 0.16 + 1.1).sin();
            let gy = c + 9.5 - wave * 0.6 + (hsh(i, 21) - 0.5) * 2.0; let r = 0.6 + hsh(i, 22) * 0.7;
            self.stone(gx, gy, r * 1.3, r, i); gx += 2.5 + hsh(i, 23) * 5.0; i += 1; }
        // stones, bigger deeper down
        for i in 0..rw.w * (rw.h - rw.crust) / 230 { let y = c + 12.0 + hsh(i, 32) * (rw.h as f32 - c - 12.0); let x = hsh(i, 31) * rw.w as f32;
            let r = 0.9 + hsh(i, 33) * (1.0 + ((y - c) / 40.0).min(1.2)); self.stone(x, y, r * (1.15 + hsh(i, 35) * 0.5), r, i + 500); }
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
        const STONE: [Rgb; 5] = [hx(0x6a5e52), hx(0x5a524c), hx(0x7a6450), hx(0x56606a), hx(0x665848)];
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
    // ------------------------------------------------------------ a chamber: back wall, frame, floor
    fn rw_chamber(&mut self, q: &Rm4) {
        let t = wall_rw(q.r); let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy);
        match q.r {
            R::Press => self.bricks(x0, c, x1, f, t, mix(t[2], INK, 0.4)),
            R::Engine | R::Web => self.plates(x0, c, x1, f, t, mix(t[2], INK, 0.45), (14, 9), true),
            R::Lounge => self.plates(x0, c, x1, f, t, mix(t[2], INK, 0.3), (6, 6), false),
            _ => { for y in c..f { let u = (y - c) as f32 / (f - c) as f32; let b = t[if u < 0.3 { 0 } else if u < 0.65 { 1 } else { 2 }]; self.r(x0, y, x1, y + 1, b); } }
        }
        match q.r {
            R::Front => { // wallpaper diamonds over a wainscot
                for y in (c + 3..f - 12).step_by(5) { for x in (x0 + 2..x1).step_by(6) { let o = if (y - c) / 5 % 2 == 1 { 3 } else { 0 }; self.p1(x + o, y, mix(t[0], hx(0xd8a860), 0.22)); } }
                self.planks(x0, f - 12, x1, f, [hx(0x5a3c26), hx(0x4e3420), hx(0x432c1b)], hx(0x2a1c12), 5); self.r(x0, f - 13, x1, f - 12, WOOD[3]); }
            R::Study => { for x in (x0 + 3..x1).step_by(8) { self.r(x, c, x + 1, f, mix(t[1], hx(0xc8d890), 0.08)); self.r(x + 3, c, x + 4, f, mix(t[1], INK, 0.12)); } }
            R::Shop => { for y in (c + 4..f - 6).step_by(4) { for x in (x0 + 2..x1).step_by(4) { self.p1(x, y, mix(t[2], INK, 0.5)); } } }
            R::Meet => { for y in (c..f).step_by(6) { for x in (x0..x1).step_by(8) { let o = if (y - c) / 6 % 2 == 1 { 4 } else { 0 }; let (hx2, hy) = (x + o, y);
                for (dx, dy) in [(1, 0), (2, 0), (0, 1), (3, 1), (0, 2), (3, 2), (1, 3), (2, 3)] { self.p1(hx2 + dx, hy + dy, mix(t[1], HONEY[1], 0.25)); } } } }
            R::Dorm => { for i in 0..((x1 - x0) * (f - c) / 70) { let (x, y) = (x0 + (hsh(i, 60) * (x1 - x0) as f32) as i32, c + 3 + (hsh(i, 61) * (f - c - 16) as f32) as i32); let a = 0.25 + 0.3 * ((self.t * 0.6 + i as f64).sin() * 0.5 + 0.5) as f32; self.pa1(x, y, hx(0xe8e0ff), a); } }
            _ => {}
        }
        // the frame: posts, a beam with brackets
        for (px, d) in [(x0, 1), (x1 - 3, -1)] { self.r(px, c, px + 3, f, WOOD[1]); self.r(px + if d > 0 { 0 } else { 2 }, c, px + if d > 0 { 1 } else { 3 }, f, WOOD[3]); self.r(px + if d > 0 { 2 } else { 0 }, c, px + if d > 0 { 3 } else { 1 }, f, WOOD[0]);
            for j in 0..4 { self.r(px + if d > 0 { 3 + j } else { -1 - j }, c + 2 + j, px + if d > 0 { 4 + j } else { -j }, c + 3 + j, WOOD[2]); } }
        self.r(x0, c, x1, c + 2, WOOD[2]); self.r(x0, c, x1, c + 1, WOOD[3]); self.r(x0, c + 2, x1, c + 3, mix(WOOD[0], INK, 0.3));
        // the floor: planks on a beam
        self.r(x0, f, x1, f + 1, WOOD[3]); self.r(x0, f + 1, x1, f + 3, WOOD[2]); self.r(x0, f + 3, x1, f + 5, WOOD[0]);
        let mut x = x0 + 3; while x < x1 { self.r(x, f + 1, x + 1, f + 3, WOOD[1]); x += 9 + (hsh(x, f) * 4.0) as i32; }
        // contact shadow along the floor
        self.ra(x0 + 3, f - 2, x1 - 3, f, INK, 0.18);
    }
    /// ladders and poles, through the floor slabs
    fn rw_shafts(&mut self, rw: &Rw) {
        for s in &rw.shafts { let (x, a, b) = (s.x, s.top, s.bot);
            self.r(x - 4, a, x + 5, a + 5, hx(0x120d09)); self.r(x - 4, a, x + 5, a + 1, WOOD[3]);
            if s.k == Ek::Climb { for rx in [x - 3, x + 3] { self.r(rx, a - 14, rx + 1, b, WOOD[2]); self.p1(rx, a - 14, WOOD[3]); } let mut y = a - 12; while y < b - 1 { self.r(x - 3, y, x + 4, y + 1, WOOD[3]); y += 4; } }
            else { self.r(x, a - 20, x + 1, b, OLD_BRASS[3]); if self.k == 2 { self.r(x + 1, a - 20, x + 2, b, OLD_BRASS[1]); } self.r(x - 2, a - 21, x + 3, a - 20, OLD_BRASS[1]); } }
        // the hatch ladder, up through the crust
        let (x, a, b) = (rw.hatch, rw.crust - 2, rw.tiers[0].1);
        self.r(x - 5, a, x + 6, rw.tiers[0].0 + 3, hx(0x130e0a)); self.r(x - 6, a, x - 5, rw.tiers[0].0 + 3, WOOD[1]); self.r(x + 6, a, x + 7, rw.tiers[0].0 + 3, WOOD[1]);
        for rx in [x - 3, x + 3] { self.r(rx, a, rx + 1, b, WOOD[2]); } let mut y = a + 2; while y < b - 1 { self.r(x - 3, y, x + 4, y + 1, WOOD[3]); y += 4; }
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
    /// A room's back wall and its still things, drawn once per layout (cached, then lit).
    fn rw_room_static(&mut self, q: &Rm4, rw: &Rw) {
        self.rw_chamber2(q); self.rw_frame2(q);
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy);
        match q.r {
            R::Front => {
                // pigeonholes with letters
                let wide = x1 - x0 > 80; let (px, py) = (x0 + 30, c + 4); if wide { self.r(px - 1, py - 1, px + 26, py + 12, WOOD[1]); }
                if wide { for j in 0..2 { for i in 0..5 { let (cx2, cy) = (px + i * 5, py + j * 6); self.r(cx2, cy, cx2 + 4, cy + 5, hx(0x1e140c)); if hsh(i, j + 70) > 0.4 { self.r(cx2 + 1, cy + 2, cx2 + 3, cy + 5, hx(0xe8dcc0)); if hsh(i, j + 71) > 0.6 { self.p1(cx2 + 2, cy + 3, hx(0xc0402a)); } } } } }
                // (the porch's count is on its top beam: "N need you", over number 1)
                // the big bell's bracket, off the top beam, at the porch's far end
                if wide { let bx = porch_bell_x(q); self.r(bx - 3, c + 2, bx + 3, c + 3, WOOD[0]); self.r(bx, c + 2, bx + 1, c + 4, STEEL[1]); }
                // the bench the back row waits on, along the back wall: its plank, and a riser
                // under it where the back row's numbers go
                let back: Vec<usize> = (0..q.spots.len()).filter(|&i| q.kinds[i] == Seat::Step).collect();
                if let (Some(a), Some(b)) = (back.iter().map(|&i| q.spots[i].0).min(), back.iter().map(|&i| q.spots[i].0).max()) {
                    let (sx0, sx1, top) = (a - 9, b + 9, f - q.rise(back[0]));
                    self.r(sx0, top + 2, sx1, f, mix(WOOD[0], INK, 0.25)); for j in (sx0 + 3..sx1).step_by(8) { self.r(j, top + 2, j + 1, f, mix(WOOD[0], INK, 0.45)); }
                    self.r(sx0 - 1, top, sx1 + 1, top + 2, WOOD[1]); self.r(sx0 - 1, top, sx1 + 1, top + 1, WOOD[3]);
                }
                // the lamp
                self.r(x0 + 12, c + 3, x0 + 13, c + 8, STEEL[1]); self.ell(x0 as f32 + 12.5, c as f32 + 10.0, 3.0, 2.2, &|nx, ny, _, _, _| Some(if ny < 0.0 { OLD_BRASS[1] } else if nx < 0.0 { OLD_BRASS[3] } else { OLD_BRASS[2] }));
            }
            R::Web => {
                // a pneumatic tube's mouth over each catcher (capsules thunk down them)
                for (p, _) in q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Wire) { let mx = p.0 + 5; self.rw_tube_v(mx, c - 2, f - 22, OLD_BRASS); self.r(mx - 2, f - 22, mx + 3, f - 21, OLD_BRASS[2]); self.r(mx - 2, f - 21, mx + 3, f - 20, OLD_BRASS[1]); self.p1(mx, f - 21, INK); }
                // pages pinned to the wall
                for i in 0..3 { let (px, py) = (x0 + 26 + i * 8, c + 5 + (i % 2) * 3); self.r(px, py, px + 6, py + 8, hx(0xd8d4c4)); self.r(px, py, px + 6, py + 1, hx(0x6a9ad0)); for j in 0..3 { self.r(px + 1, py + 3 + j * 2, px + 5 - (j % 2), py + 4 + j * 2, hx(0x8a8878)); } self.p1(px + 3, py - 1, hx(0xc0402a)); }
                // the periscope: down from the ceiling, an elbow, the eyepiece
                let sx = rw.scope;
                // (at its operator's eye: it stands on a crate)
                self.rw_tube_v(sx, c - 2, f - 14, OLD_BRASS); self.r(sx - 3, f - 15, sx + 4, f - 9, OLD_BRASS[1]); self.r(sx - 2, f - 15, sx + 3, f - 14, OLD_BRASS[3]);
                self.r(sx + 3, f - 12, sx + 8, f - 10, OLD_BRASS[2]); self.r(sx + 3, f - 12, sx + 8, f - 11, OLD_BRASS[3]);
                for hx2 in [sx - 3, sx + 4] { self.r(hx2, f - 9, hx2 + 1, f - 6, STEEL[2]); self.p1(hx2, f - 6, STEEL[3]); }
                if let Some(op) = q.kinds.iter().position(|k| *k == Seat::Scope) { let ox = q.spots[op].0; self.r(ox - 5, f - 3, ox + 6, f, WOOD[1]); self.r(ox - 5, f - 3, ox + 6, f - 2, WOOD[3]); self.p1(ox - 3, f - 1, WOOD[0]); self.p1(ox + 3, f - 1, WOOD[0]); }
                // a map table (the globe on it turns)
                let tx0 = x0 + 36; if x1 - x0 < 64 { self.rw_net_tubes(q, rw); return; } if x1 - x0 >= 68 {
                self.r(tx0, f - 8, tx0 + 26, f - 7, WOOD[3]); self.r(tx0 + 1, f - 7, tx0 + 25, f - 6, WOOD[1]); for lx in [tx0 + 2, tx0 + 23] { self.r(lx, f - 6, lx + 1, f, WOOD[1]); }
                self.r(tx0 + 2, f - 9, tx0 + 13, f - 8, hx(0xd8c8a0)); self.r(tx0 + 4, f - 9, tx0 + 7, f - 8, hx(0x5a8a5a)); self.r(tx0 + 19, f - 9, tx0 + 22, f - 8, OLD_BRASS[1]); }
                self.rw_net_tubes(q, rw);
            }
            R::Study => {
                // bookcase in a root niche
                let (bx0, bx1) = (x0 + 4, x0 + 24); self.r(bx0 - 1, c + 3, bx1 + 1, f, WOOD[0]);
                for sy in [c + 9, c + 16, c + 23, c + 30] { if sy > f - 2 { break; } self.books(bx0, bx1, sy, 5); self.r(bx0 - 1, sy, bx1 + 1, sy + 1, WOOD[3]); }
                // a pendulum clock (the pendulum swings)
                let (kx, ky) = (x0 + 30, c + 5); self.r(kx - 3, ky, kx + 4, ky + 16, WOOD[1]); self.ell(kx as f32 + 0.5, ky as f32 + 3.5, 2.6, 2.6, &|_, _, d, _, _| Some(if d > 0.7 { OLD_BRASS[2] } else { hx(0xe8e0c8) }));
                // the slate (chalked by whoever thinks)
                let (sx0, sx1, sy0, sy1) = (x0 + 40, x0 + 74, c + 8, c + 23); self.r(sx0 - 1, sy0 - 1, sx1 + 1, sy1 + 1, WOOD[2]); self.r(sx0, sy0, sx1, sy1, SLATE); self.r(sx0, sy1, sx1, sy1 + 1, WOOD[3]);
                // the rolling ladder against the bookcase (its reader stands on a rung)
                for (p, _) in q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Shelf) { let lx = p.0;
                    for (rx, top) in [(lx - 4, c + 5), (lx + 3, c + 7)] { self.r(rx, top, rx + 1, f, WOOD[3]); self.p1(rx, top, OLD_BRASS[1]); }
                    let mut y = f - 3; while y > c + 7 { self.r(lx - 3, y, lx + 3, y + 1, WOOD[2]); y -= 3; }
                    self.r(lx - 5, f - 1, lx - 3, f, STEEL[1]); self.r(lx + 2, f - 1, lx + 4, f, STEEL[1]); }
                // a two-step stool under the slate; a cushion on the floor before it
                for (p, k) in q.spots.iter().zip(&q.kinds) { let (sx, sy) = *p;
                    if *k == Seat::Board && sy < f { self.r(sx - 5, sy, sx + 5, f, WOOD[1]); self.r(sx - 5, sy, sx + 5, sy + 1, WOOD[3]); self.r(sx + 5, (sy + f) / 2, sx + 9, f, WOOD[1]); self.r(sx + 5, (sy + f) / 2, sx + 9, (sy + f) / 2 + 1, WOOD[3]); self.p1(sx - 4, f - 1, WOOD[0]); }
                    if *k == Seat::Floor { self.ell(sx as f32 + 0.5, (f - 1) as f32, 5.5, 1.6, &|_, ny, _, _, _| Some(if ny < -0.3 { hx(0x8a5a6a) } else { hx(0x6a4252) })); } }
                // armchairs behind the readers
                for (p, _) in q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Chair) { let ax = p.0; self.r(ax - 6, f - 14, ax + 7, f - 3, hx(0x3c6a58)); self.r(ax - 6, f - 14, ax + 7, f - 13, hx(0x569078)); self.r(ax - 7, f - 8, ax - 5, f - 2, hx(0x2e5446)); self.r(ax + 6, f - 8, ax + 8, f - 2, hx(0x2e5446)); self.r(ax - 7, f - 8, ax - 5, f - 7, hx(0x569078)); self.r(ax + 6, f - 8, ax + 8, f - 7, hx(0x569078)); self.r(ax - 5, f - 2, ax - 4, f, WOOD[0]); self.r(ax + 5, f - 2, ax + 6, f, WOOD[0]); }
                // the desk and its green lamp
                let (dx0, dx1) = (x0 + 70, x1 - 6); if dx1 - dx0 < 14 { return; } self.r(dx0, f - 9, dx1, f - 8, WOOD[3]); self.r(dx0, f - 8, dx1, f - 7, WOOD[1]);
                let lx = dx1 - 4; self.r(lx, f - 14, lx + 1, f - 9, OLD_BRASS[1]); self.r(lx - 3, f - 16, lx + 3, f - 14, hx(0x2a7a4a)); self.r(lx - 3, f - 16, lx + 3, f - 15, hx(0x4aa070));
                self.books(dx0 + 2, dx0 + 9, f - 9, 3);
            }
            R::Press => {
                // the press, on the wall over its operator: a crossbar, two posts, the bed with a
                // sheet on it (its platen moves with the bar), a handwheel on the left post
                if let Some(px) = q.kinds.iter().position(|k| *k == Seat::PressBar).map(|i| q.spots[i].0) {
                    let (mx0, mx1) = (px - 10, px + 12);
                    self.r(mx0, c + 4, mx1, c + 6, STEEL[2]); self.r(mx0, c + 4, mx1, c + 5, STEEL[3]);
                    for pxx in [mx0, mx1 - 2] { self.r(pxx, c + 6, pxx + 2, c + 17, STEEL[1]); self.r(pxx, c + 6, pxx + 1, c + 17, STEEL[2]); }
                    self.r(mx0 + 2, c + 15, mx1 - 2, c + 17, STEEL[0]); self.r(mx0 + 4, c + 14, mx1 - 4, c + 15, PAPER_SH);
                    self.r(px - 2, c + 6, px + 4, c + 8, STEEL[1]);
                }
                // the drying line by the catwalk, its sheets pegged up; the catwalk, a pile of
                // sheets on it
                for (p, k) in q.spots.iter().zip(&q.kinds) { let (lx, ly) = *p;
                    if *k == Seat::Line {
                        let (a, b) = (lx - 20, (x1 - 4).min(lx + 8)); self.r(a, c + 6, b, c + 7, hx(0x6a6458)); self.p1(a, c + 5, STEEL[2]); self.p1(b - 1, c + 5, STEEL[2]);
                        for (j, sx) in (a + 2..b - 3).step_by(6).enumerate() { if sx > lx - 4 && sx < lx + 3 { continue; } let sc = mix(PAPER_SH, hx(0x2e2018), 0.15 * (j % 2) as f32); self.r(sx, c + 7, sx + 3, c + 11, sc); self.r(sx, c + 7, sx + 3, c + 8, mix(sc, WHITE, 0.15)); self.p1(sx + 1, c + 6, WOOD[3]); for yy in [c + 8, c + 10] { self.p1(sx + 1, yy, INKLINE); } }
                        self.r(lx - 8, ly, x1 - 3, ly + 2, WOOD[1]); self.r(lx - 8, ly, x1 - 3, ly + 1, WOOD[3]);
                        for sx in [lx - 7, x1 - 6] { self.r(sx, ly + 2, sx + 1, f, WOOD[0]); }
                        self.r(lx - 7, ly + 6, x1 - 6, ly + 7, WOOD[0]);
                        self.r(lx + 4, ly - 1, lx + 8, ly, PAPER); self.r(lx + 4, ly - 2, lx + 7, ly - 1, PAPER_SH);
                    }
                    // the typesetter's step
                    if *k == Seat::Case && ly < f { self.r(lx - 5, ly, lx + 5, f, WOOD[1]); self.r(lx - 5, ly, lx + 5, ly + 1, WOOD[3]); }
                    // a tall stool under each writer
                    if *k == Seat::Stool { self.r(lx - 3, f - 6, lx + 4, f - 5, WOOD[3]); self.r(lx - 3, f - 5, lx - 2, f, WOOD[1]); self.r(lx + 3, f - 5, lx + 4, f, WOOD[1]); self.r(lx - 2, f - 2, lx + 3, f - 1, WOOD[0]); }
                }
                // ink pots on a shelf
                self.r(x0 + 4, c + 8, x0 + 20, c + 9, WOOD[3]); for (i, ic) in [hx(0x2a3a6a), hx(0x6a2a2a), INK].iter().enumerate() { let px = x0 + 6 + i as i32 * 5; self.r(px, c + 5, px + 3, c + 8, *ic); self.p1(px + 1, c + 4, hx(0xd8d0b0)); }
            }
            R::Shop => {
                // tools on the pegboard (under the room's name)
                let tl = [(x0 + 8, 0), (x0 + 16, 1), (x0 + 24, 2), (x0 + 34, 0), (x0 + 42, 3)];
                for (tx0, ty) in tl { let y = c + 8; match ty { 0 => { self.r(tx0, y, tx0 + 1, y + 7, STEEL[2]); self.r(tx0 - 1, y, tx0 + 2, y + 2, STEEL[3]); }
                    1 => { self.r(tx0, y + 3, tx0 + 1, y + 9, WOOD[2]); self.r(tx0 - 2, y + 2, tx0 + 3, y + 4, STEEL[2]); }
                    2 => { self.r(tx0, y, tx0 + 5, y + 2, STEEL[3]); for i in 0..5 { self.p1(tx0 + i, y + 2, STEEL[1]); } self.r(tx0 + 5, y, tx0 + 7, y + 3, WOOD[2]); }
                    _ => { self.ell(tx0 as f32, y as f32 + 3.0, 2.5, 2.5, &|_, _, d, _, _| if d > 0.5 { Some(COPPER[2]) } else { None }); } } }
                // the short bench between its pair (behind them: their faces stay clear)
                let bn: Vec<i32> = q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Bench).map(|(p, _)| p.0).collect();
                if let (Some(&a), Some(&b)) = (bn.iter().min(), bn.iter().max()) { let (bx0, bx1) = (a + 1, (b).max(a + 10));
                    self.r(bx0, f - 6, bx1, f - 5, WOOD[3]); self.r(bx0, f - 5, bx1, f - 4, WOOD[1]); for lx in [bx0 + 1, bx1 - 2] { self.r(lx, f - 4, lx + 1, f, WOOD[0]); } self.r(bx0 + 1, f - 2, bx1 - 1, f - 1, WOOD[0]); }
                // a crate to sort on, its bin beside it; the step ladder up to the jars; the stool
                // the bench's second worker stands on
                for (i, (p, k)) in q.spots.iter().zip(&q.kinds).enumerate() { let (sx, sy) = *p;
                    match k {
                        Seat::Crate => { self.r(sx - 5, sy, sx + 5, f, WOOD[1]); self.r(sx - 5, sy, sx + 5, sy + 1, WOOD[3]); self.r(sx - 5, f - 1, sx + 5, f, WOOD[0]); self.p1(sx - 3, sy + 1, WOOD[0]); self.p1(sx + 3, sy + 1, WOOD[0]);
                            self.r(sx + 6, f - 4, sx + 10, f, STEEL[1]); self.r(sx + 6, f - 4, sx + 10, f - 3, STEEL[2]); self.p1(sx + 7, f - 5, STEEL[3]); }
                        Seat::Ladder => { for (ax, bx) in [(sx - 6, sx - 3), (sx + 6, sx + 3)] { self.ln((ax as f32 + 0.5, f as f32), (bx as f32 + 0.5, sy as f32 + 1.0), WOOD[2], 0.8); }
                            self.r(sx - 4, sy, sx + 4, sy + 1, WOOD[3]); self.r(sx - 4, sy + 1, sx + 4, sy + 2, WOOD[1]); for y in [sy + 4, sy + 7] { let w = 3 + (y - sy) / 3; self.r(sx - w, y, sx + w + 1, y + 1, WOOD[2]); } }
                        Seat::Bench if q.rise(i) > 0 => { self.r(sx - 4, sy, sx + 4, f, WOOD[1]); self.r(sx - 4, sy, sx + 4, sy + 1, WOOD[3]); }
                        _ => {}
                    } }
                // shelf with jars of screws
                if x1 - x0 < 94 { return; }
                self.r(x0 + 84, c + 10, x1 - 6, c + 11, WOOD[3]); for i in 0..4 { let px = x0 + 86 + i * 5; self.r(px, c + 6, px + 4, c + 10, mix(GLASS_MID, INK, 0.3)); self.r(px + 1, c + 8, px + 3, c + 10, [COPPER[2], STEEL[2], OLD_BRASS[2], COPPER[1]][i as usize]); }
            }
            R::Meet => {
                // the delegation board
                let (bx0, bx1, by0, by1) = (x0 + 6, x0 + 40, c + 4, c + 19); self.r(bx0 - 1, by0 - 1, bx1 + 1, by1 + 1, WOOD[2]); self.r(bx0, by0, bx1, by1, SLATE);
                // (the job's tree is chalked on it as it runs: the parent at the top)
                let rx = (bx0 + bx1) / 2; self.r(rx - 1, by0 + 2, rx + 2, by0 + 4, mix(SLATE, CHALK, 0.85));
                // the dais behind the map table, where the back pair stand
                let back: Vec<i32> = q.spots.iter().enumerate().filter(|(i, _)| q.rise(*i) > 0).map(|(_, p)| p.0).collect();
                if let (Some(a), Some(b)) = (back.iter().min(), back.iter().max()) { let top = f - q.spots.iter().enumerate().filter(|(i, _)| q.rise(*i) > 0).map(|(i, _)| q.rise(i)).max().unwrap_or(5);
                    self.r(a - 8, top, b + 8, f, WOOD[1]); self.r(a - 8, top, b + 8, top + 1, WOOD[3]); for j in (a - 6..b + 8).step_by(7) { self.p1(j, top + 2, WOOD[0]); } }
                // the hive on its stand, the vent up the wall
                let (hx2, hy) = (x1 - 14, f - 11); self.r(hx2 - 1, hy + 6, hx2 + 1, f, WOOD[1]); self.r(hx2 - 6, hy + 5, hx2 + 7, hy + 6, WOOD[3]);
                for j in 0..5 { let w = [3, 5, 6, 6, 5][j as usize]; self.r(hx2 - w, hy - 4 + j * 2, hx2 + w + 1, hy - 2 + j * 2, if j % 2 == 0 { HONEY[1] } else { HONEY[0] }); self.r(hx2 - w, hy - 4 + j * 2, hx2 + w + 1, hy - 3 + j * 2, HONEY[2]); }
                self.r(hx2 - 1, hy + 3, hx2 + 2, hy + 5, hx(0x2a1a08));
                self.rw_tube_v(x1 - 2, c - 2, hy - 2, OLD_BRASS); self.r(hx2 + 1, hy - 4, x1 - 1, hy - 2, OLD_BRASS[2]);
            }
            R::Engine => {
                // the boiler drum and its whistle pipe
                let (bx0, by0) = (x0 + 6, c + 6); self.ell(bx0 as f32 + 14.0, by0 as f32 + 9.0, 13.0, 8.0, &|nx, ny, d, _, _| Some(if d > 0.9 { INK } else if ny < -0.5 { COPPER[3] } else if ny < 0.1 { COPPER[2] } else { COPPER[1] }));
                for i in 0..5 { self.p1(bx0 + 4 + i * 5, by0 + 9, COPPER[0]); }
                self.r(bx0 + 14, c, bx0 + 15, by0, STEEL[2]); self.r(bx0 + 13, c + 2, bx0 + 16, c + 4, OLD_BRASS[2]);
                // pipes and valves
                self.r(x0 + 4, f - 22, x1 - 22, f - 20, STEEL[1]); self.r(x0 + 4, f - 22, x1 - 22, f - 21, STEEL[2]); for vx in [x0 + 40, x0 + 66] { self.r(vx - 2, f - 25, vx + 3, f - 24, hx(0x8a4a4a)); self.r(vx, f - 24, vx + 1, f - 22, STEEL[2]); }
                // the flywheel's pedestal, its belt pulley on the line shaft under the ceiling
                let (wx, wy) = flywheel(q); self.r(wx - 4, wy + 2, wx + 5, f, hx(0x3a3430)); self.r(wx - 6, f - 2, wx + 7, f, hx(0x2a2622)); self.r(wx - 4, wy + 2, wx + 5, wy + 3, hx(0x5a5048));
                self.r(x0 + 4, c + 3, x1 - 3, c + 4, STEEL[1]); self.ell(wx as f32 + 0.5, (c + 3) as f32 + 0.5, 2.5, 2.5, &|nx, ny, _, _, _| Some(if nx + ny < -0.3 { STEEL[3] } else { STEEL[2] }));
                // the coal pile
                self.ell((x0 + 10) as f32, (f - 1) as f32, 7.0, 4.0, &|nx, ny, _, x, y| Some(if hsh(x, y) > 0.7 { hx(0x4a4a50) } else if nx + ny < -0.3 { hx(0x2a2a2e) } else { hx(0x18181a) }));
                // a firebox for each stoker, on the side it faces: an iron face, a door, a crimson
                // slit of fire; a scuttle of coal behind it. The catwalk up to the gauges.
                for (i, (s, k)) in q.spots.iter().zip(&q.kinds).enumerate() { let fc = if q.face[i] < 0 { -1 } else { 1 };
                    if *k == Seat::Stoke { let dx = if fc > 0 { s.0 + 6 } else { s.0 - 10 };
                        self.r(dx - 1, f - 12, dx + 5, f - 1, hx(0x2a2622)); self.r(dx - 1, f - 12, dx + 5, f - 11, STEEL[1]); self.r(dx, f - 10, dx + 4, f - 4, hx(0x3a3430)); self.r(dx, f - 10, dx + 4, f - 9, hx(0x4a443e)); self.p1(dx + 3, f - 7, OLD_BRASS[2]);
                        self.r(dx, f - 3, dx + 4, f - 2, hx(0x8a2a1a)); self.r(dx + 1, f - 3, dx + 3, f - 2, hx(0xc8402a));
                        let cxs = s.0 - 7 * fc; if cxs > x0 + 18 { self.r(cxs - 2, f - 3, cxs + 3, f, STEEL[0]); self.r(cxs - 2, f - 3, cxs + 3, f - 2, hx(0x18181a)); self.p1(cxs, f - 4, hx(0x2a2a2e)); } }
                    if *k == Seat::Gauge { let top = s.1;
                        self.r(s.0 - 9, top, s.0 + 10, top + 2, STEEL[1]); self.r(s.0 - 9, top, s.0 + 10, top + 1, STEEL[2]);
                        for sx in [s.0 - 8, s.0 + 8] { self.r(sx, top + 2, sx + 1, f, STEEL[0]); }
                        self.r(s.0 - 9, top - 5, s.0 + 10, top - 4, STEEL[1]); for sx in [s.0 - 9, s.0 + 9] { self.r(sx, top - 5, sx + 1, top, STEEL[1]); } }
                }
            }
            R::Lounge => {
                // a lantern, a towel rack, the spring's spout in the ceiling
                self.r(x0 + 8, c + 3, x0 + 9, c + 9, STEEL[1]); self.r(x0 + 6, c + 9, x0 + 11, c + 15, hx(0xb8a888)); self.r(x0 + 7, c + 10, x0 + 10, c + 14, hx(0xfff0d0)); self.glow(x0 as f32 + 8.5, c as f32 + 12.0, 16.0, hx(0xfff0d8), 0.16);
                // a shelf with two folded towels
                let (sx, sy) = (x0 + 16, c + 12); self.r(sx, sy, sx + 14, sy + 1, WOOD[3]); self.r(sx + 1, sy + 1, sx + 2, sy + 3, WOOD[1]); self.r(sx + 12, sy + 1, sx + 13, sy + 3, WOOD[1]);
                for (i, tc) in [hx(0xc87a7a), hx(0x7aa0c8)].iter().enumerate() { let px = sx + 1 + i as i32 * 6; self.r(px, sy - 3, px + 5, sy, *tc); self.r(px, sy - 3, px + 5, sy - 2, mix(*tc, WHITE, 0.3)); self.r(px, sy - 1, px + 5, sy, mix(*tc, INK, 0.25)); }
                // the rocks the spring falls from, down the back wall (clear of the ladder), moss on them
                let (wx, wt) = (x0 + 40, c + 5);
                for (j, &(dx, dy, rx, ry)) in [(0.0, 0.0, 5.0, 3.0), (2.5, 5.0, 4.0, 3.0), (-1.0, 10.0, 4.5, 3.5), (2.0, 16.0, 4.0, 3.0), (0.0, f as f32 - wt as f32 - 9.0, 5.0, 3.0)].iter().enumerate() {
                    if wt as f32 + dy + ry > (f - 6) as f32 { continue; }
                    self.ell(wx as f32 + 4.0 + dx, wt as f32 + dy, rx, ry, &|nx, ny, _, _, _| Some(if nx + ny < -0.5 { hx(0x6a6e6a) } else if ny > 0.4 { hx(0x3a3c3a) } else { hx(0x4e524e) }));
                    let mx = wx + 2 + dx as i32 + (j as i32 % 2) * 3; self.r(mx, wt + dy as i32 - 3, mx + 3, wt + dy as i32 - 2, hx(0x3a5a3a)); self.p1(mx + 1, wt + dy as i32 - 4, hx(0x4a6e46));
                }
                // the pool's back rim
                self.r(x0 + 6, f - 6, x1 - 6, f - 5, hx(0x6a7a7a));
                // the rock one sits on, the ledge one kicks its feet from
                for (p, k) in q.spots.iter().zip(&q.kinds) { let (sx, sy) = *p;
                    match k { Seat::Rock => self.ell(sx as f32 + 0.5, sy as f32 + 2.0, 6.0, 3.0, &|nx, ny, _, _, _| Some(if nx + ny < -0.5 { hx(0x7a7e7a) } else if ny > 0.4 { hx(0x3a3c3a) } else { hx(0x5a5e5a) })),
                        Seat::Edge => { self.r(sx - 5, sy, sx + 6, f, hx(0x5a6464)); self.r(sx - 5, sy, sx + 6, sy + 1, hx(0x8a9696)); }
                        Seat::Mat => { // a hammock, strung across a corner
                            let (a, b) = (sx - 8, sx + 8); for xx in a..=b { let u = (xx - a) as f32 / (b - a) as f32; let sag = (u * std::f32::consts::PI).sin() * 3.0; self.r(xx, sy + sag as i32, xx + 1, sy + sag as i32 + 1, hx(0x8a7a9a)); }
                            for (ax, d) in [(a, -1), (b, 1)] { self.ln((ax as f32, sy as f32), ((ax + d * 3) as f32, (sy - 5) as f32), hx(0xb0a890), 0.4); } }
                        _ => {} } }
            }
            R::Dorm => {
                // bunks, two berths each (the sleepers bring their blankets), a mushroom night light
                let mut xs: Vec<i32> = q.spots.iter().zip(&q.kinds).filter(|(_, k)| matches!(k, Seat::Bunk(_))).map(|(p, _)| p.0).collect(); xs.dedup();
                for bx in xs { for px in [bx - 9, bx + 9] { self.r(px, f - 26, px + 2, f, WOOD[1]); self.r(px, f - 26, px + 1, f, WOOD[2]); self.r(px, f - 27, px + 2, f - 26, WOOD[3]); }
                    for by in [f - 4, f - 15] { self.r(bx - 8, by, bx + 9, by + 2, hx(0xd8d0c0)); self.r(bx - 8, by + 2, bx + 9, by + 3, WOOD[1]); self.r(bx - 8, by - 1, bx - 4, by, hx(0xe8e4dc)); }
                    for ry in (f - 14..f - 4).step_by(3) { self.p1(bx + 9, ry, WOOD[3]); } }
                let (lx, ly) = (x0 + 6, f - 2); self.r(lx, ly - 4, lx + 2, ly, hx(0xe8e0d0)); self.ell(lx as f32 + 1.0, (ly - 6) as f32, 3.5, 2.5, &|_, ny, _, _, _| Some(if ny < 0.0 { hx(0xe06a8a) } else { hx(0xb04a6a) }));
            }
            R::Out => {}
        }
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
                if x1 - x0 > 80 { self.porch_bell(porch_bell_x(q), c + 4, if cx.ask > 0 { ((t * 4.0).sin() * 1.4).round() as i32 } else { 0 }, ring); }
            }
            R::Web => {
                let sx = cx.rw.scope; let on = cx.lit(R::Web);
                self.p1(sx + 8, f - 11, if on > 0.5 { hx(0xa0e0ff) } else { hx(0x3a5a6a) });
                let tx0 = x0 + 36; if x1 - x0 >= 68 { self.globe((tx0 + 20) as f32, (f - 13) as f32, 4.0, on > 0.5, cx.clock(R::Web)); }
            }
            R::Study => {
                let (kx, ky) = (x0 + 30, c + 5);
                let a = (t * 1.6).sin() as f32 * 0.35; self.ln((kx as f32 + 0.5, ky as f32 + 6.0), (kx as f32 + 0.5 + a * 8.0, ky as f32 + 13.0), OLD_BRASS[1], 0.6); self.p1(kx + (a * 8.0).round() as i32, ky + 13, OLD_BRASS[3]);
                let (sx0, sy0) = (x0 + 40, c + 8);
                let think = cx.in_room(R::Study).iter().filter(|(i, _)| cx.ats[*i].dac == Ac::Think).count(); let n = if think > 0 { (cx.clock(R::Study) * 0.8) as i32 % 26 + 4 } else { 14 };
                for i in 0..n.min(28) { let (lx, ly) = (sx0 + 2 + (i % 7) * 4 + (i / 7 % 2), sy0 + 2 + (i / 7) * 3); let w = 1 + (hsh(i, 80) * 3.0) as i32; self.r(lx, ly, lx + w, ly + 1, mix(SLATE, CHALK, 0.7)); }
                self.ln(((sx0 + 20) as f32, (sy0 + 9) as f32), ((sx0 + 28) as f32, (sy0 + 5) as f32), mix(SLATE, CHALK, 0.5), 0.5);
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
                    let (ty, by) = (by0 + 4, by1 - 6); self.ln((rx as f32 + 0.5, ty as f32), (rx as f32 + 0.5, (ty + by) as f32 / 2.0), mix(SLATE, CHALK, 0.45), 0.4);
                    self.ln((rx as f32 + 0.5, (ty + by) as f32 / 2.0), (x as f32 + 0.5, (ty + by) as f32 / 2.0), mix(SLATE, CHALK, 0.45), 0.4); self.ln((x as f32 + 0.5, (ty + by) as f32 / 2.0), (x as f32 + 0.5, by as f32), mix(SLATE, CHALK, 0.45), 0.4);
                    self.r(x - 1, by, x + 2, by + 2, if lit { HONEY[2] } else { mix(SLATE, CHALK, 0.5) }); }
            }
            R::Engine => {
                let (bx0, by0) = (x0 + 6, c + 6); let _ = by0;
                // the gauges either side of the catwalk (the one on it reads them)
                self.gauge((x0 + 37) as f32, (c + 9) as f32, 4.5, cx.m.load / cx.m.cores.len().max(1) as f32); self.gauge((x0 + 59) as f32, (c + 9) as f32, 4.5, cx.m.cpu);
                if cx.m.cpu > 0.75 { self.puffa(bx0 + 15, c + 3, 0.0, 0.8); self.puffa(bx0 + 15, c + 3, 0.33, 0.8); }
                // the flywheel runs on the machine (faster with the CPU), with or without anyone
                // here: a steel rim, six spokes, its hub lilac with the GPU; the belt up to the
                // line shaft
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
            R::Lounge => {
                // the spring falls down the rocks: a 3 px column of dashes, 6 px/s, a ring at its foot
                let (wx, wt) = (x0 + 43, c + 4); let len = f - 4 - wt;
                for x in wx..wx + 3 { for j in 0..(len / 4 + 1) { let y = (wt as f64 + (j * 4) as f64 + t * 6.0 + (x - wx) as f64 * 1.3).rem_euclid(len as f64) as i32 + wt; self.p1(x, y, if (j + x) % 3 == 0 { hx(0xcfeae6) } else { hx(0x8ac8c0) }); self.pa1(x, y + 1, hx(0x8ac8c0), 0.45); } }
                // steam off the pool, always: three wisps rising over 4 s (heat doubles them)
                let n = if cx.m.heat > 1.0 { 6 } else { 3 };
                for j in 0..n { let v = ((t / 4.0) + j as f64 / n as f64).fract() as f32; let sx = x0 as f32 + 18.0 + (j as f32 * 37.0) % (x1 - x0 - 30) as f32 + (v * 6.0).sin() * 1.5; self.fpa(sx, (f - 6) as f32 - v * 14.0, hx(0xd8e4e4), 0.15 * (1.0 - v) * 2.0); self.fpa(sx + 0.5, (f - 6) as f32 - v * 14.0 - 0.5, hx(0xd8e4e4), 0.10 * (1.0 - v) * 2.0); }
                let u = (t * 1.2).fract() as f32; let r = 2.0 + u * 4.0;
                for dx in [-1.0f32, 1.0] { self.pa1((wx as f32 + 1.0 + dx * r) as i32, f - 5, hx(0xcfeae6), 0.8 * (1.0 - u)); }
            }
            R::Dorm => {
                let (lx, ly) = (x0 + 6, f - 2);
                let pulse = 0.75 + 0.25 * (t * 0.5).sin() as f32; self.glow(lx as f32 + 1.0, (ly - 6) as f32, 12.0, hx(0xff9ac0), 0.18 * pulse);
                // glow-worms on their threads
                for i in 0..((x1 - x0) / 5) { let gx = x0 + 4 + (hsh(i, 60) * (x1 - x0 - 8) as f32) as i32; let len = 2 + (hsh(i, 61) * 9.0) as i32; let a = (0.45 + 0.45 * ((t * 0.5 + hsh(i, 62) as f64 * 9.0).sin() * 0.5 + 0.5) as f32) * (0.4 + 0.8 * self.nf).min(1.0);
                    self.pa1(gx, c + 2 + len, hx(0x9af0d8), a); }
                // a string of paper lanterns across the top, dim lavender, breathing slowly
                let (sx0, sx1) = (x0 + 16, x1 - 6); let br = 0.75 + 0.25 * (t * std::f64::consts::TAU * 0.2).sin() as f32;
                for x in sx0..sx1 { let u = (x - sx0) as f32 / (sx1 - sx0) as f32; let sag = ((u * std::f32::consts::PI * 2.0).sin().abs() * 2.5) as i32; self.pa1(x, c + 5 + sag, hx(0x4a4458), 0.5); }
                for j in 0..6 { let u = (j as f32 + 0.5) / 6.0; let x = sx0 + (u * (sx1 - sx0) as f32) as i32; let y = c + 6 + ((u * std::f32::consts::PI * 2.0).sin().abs() * 2.5) as i32;
                    let lc2 = mix(hx(0x6a5a88), hx(0xb8a8e0), br * (0.5 + 0.5 * self.nf)); self.r(x, y, x + 2, y + 2, lc2); self.fpx(x as f32 + 0.5, y as f32 + 0.5, mix(lc2, WHITE, 0.25)); }
            }
            R::Out => {}
        }
    }
    /// the room's things in front of the agents
    fn rw_room_front(&mut self, q: &Rm4, cx: &Cx) {
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy); let t = self.t;
        match q.r {
            R::Front => { // the counter's front panel, low enough to see who stands behind
                let _ = (c, t); }
            R::Press => {
                // the partners' desk between the two writers (each brings its typewriter); the
                // type case before the typesetter, under its face
                let st: Vec<i32> = q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Stool).map(|(p, _)| p.0).collect();
                if let (Some(&a), Some(&b)) = (st.iter().min(), st.iter().max()) { let (dx0, dx1) = (a + 2, b - 1).min((a + 2, a + 14)); let dx1 = dx1.max(dx0 + 8);
                    self.r(dx0, f - 7, dx1, f - 6, WOOD[3]); self.r(dx0, f - 6, dx1, f - 5, WOOD[1]); self.r(dx0 + 1, f - 5, dx1 - 1, f - 1, mix(WOOD[0], INK, 0.15)); self.r(dx0 + 1, f - 5, dx1 - 1, f - 4, WOOD[0]); self.p1((dx0 + dx1) / 2, f - 3, OLD_BRASS[1]); }
                for (p, k) in q.spots.iter().zip(&q.kinds) { if *k != Seat::Case { continue; } let cx0 = p.0;
                    self.r(cx0 - 7, f - 10, cx0 + 8, f - 7, mix(WOOD[1], INK, 0.1)); self.r(cx0 - 7, f - 10, cx0 + 8, f - 9, WOOD[3]); for j in 0..5 { self.p1(cx0 - 5 + j * 3, f - 8, mix(WOOD[0], INK, 0.4)); }
                    for lx in [cx0 - 6, cx0 + 6] { self.r(lx, f - 7, lx + 1, f, WOOD[0]); } }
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
            R::Lounge => { // water over the soakers
                let (px0, px1) = (x0 + 6, x1 - 6);
                for y in f - 4..f + 3 { for x in px0..px1 { let surf = y == f - 4; let wv = ((x as f64 * 0.7 + t * 1.8).sin() * 0.5 + 0.5) as f32;
                    if surf { if self.k == 2 { self.ra(x, y, x + 1, y + 1, hx(0x2f7a7a), 0.8); self.fine(x * 2, y * 2, if wv > 0.85 { hx(0xeaf8f4) } else { hx(0x8ac8c0) }); self.fine(x * 2 + 1, y * 2, if wv > 0.85 { hx(0xeaf8f4) } else { hx(0x8ac8c0) }); } else { self.pa1(x, y, if wv > 0.85 { hx(0xeaf8f4) } else { hx(0x8ac8c0) }, 0.9); } } else { self.pa1(x, y, hx(0x2f7a7a), 0.8); } } }
                self.r(px0 - 2, f - 6, px0, f + 3, hx(0x7a8a8a)); self.r(px1, f - 6, px1 + 2, f + 3, hx(0x7a8a8a));
                // steam wisps, slow
                // (more of it as the machine heats: 2 wisps calm, 6 on fire)
                let n = 2 + (cx.m.heat.clamp(0.0, 3.0) * 4.0 / 3.0).round() as i32; let sp = (px1 - px0 - 20) as f32 / n as f32;
                for j in 0..n { let u = ((t * 0.18) + j as f64 / n as f64 + hsh(j, 77) as f64 * 0.3).fract() as f32; let x = px0 as f32 + 10.0 + j as f32 * sp + (u * 6.0).sin() * 2.0; let y = (f - 6) as f32 - u * 16.0; self.lna((x, y), (x + 1.0, y - 2.0), hx(0xe0f0f4), 0.8, 0.3 * (1.0 - u)); }
                // a rubber duck that drifts
                let dx = px0 as f32 + 4.0 + ((t * 0.05).sin() * 0.5 + 0.5) as f32 * (px1 - px0 - 10) as f32; self.r(dx as i32, f - 7, dx as i32 + 3, f - 5, hx(0xf0c840)); self.p1(dx as i32 + 2, f - 8, hx(0xf0c840)); self.p1(dx as i32 + 3, f - 8, hx(0xe07020)); }
            R::Engine => { let _ = c; }
            R::Meet => { // the round map table, before the pair on the dais: their faces clear over it
                let (tc, top) = map_table(q);
                self.ell(tc as f32 + 0.5, top as f32 + 0.5, 9.0, 1.6, &|_, ny, _, _, _| Some(if ny < -0.2 { WOOD[3] } else { WOOD[2] }));
                self.r(tc - 1, top + 2, tc + 2, f, WOOD[0]); self.r(tc - 4, f - 1, tc + 5, f, WOOD[0]);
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
        let v = v.clamp(0.0, 1.0); self.ell(cx, cy, r, r, &|nx, ny, d, _, _| Some(if d > 0.8 { OLD_BRASS[2] } else if ny < 0.2 && nx > 0.55 && d > 0.55 { hx(0xc04030) } else { hx(0xe8e4d4) }));
        let ang = std::f32::consts::PI * (1.0 + v); self.ln((cx, cy), (cx + ang.cos() * r * 0.75, cy + ang.sin() * r * 0.75), INK, 0.5);
    }
    /// a brass pipe, vertical
    fn rw_tube_v(&mut self, x: i32, y0: i32, y1: i32, m: [Rgb; 4]) { self.r(x - 1, y0, x + 2, y1, m[2]); self.r(x - 1, y0, x, y1, m[3]); self.r(x + 1, y0, x + 2, y1, m[1]); let mut y = y0 + 3; while y < y1 - 1 { self.r(x - 2, y, x + 3, y + 1, m[1]); y += 9; } }
}
fn rw_hx(rw: &Rw) -> i32 { rw.hatch }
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
