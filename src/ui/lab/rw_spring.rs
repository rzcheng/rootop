// The hot spring in the lounge. A basin in the rock, its water seen a little from above: pale
// and bright far off, deeper and greener toward the stones at the front, where it closes over
// whoever soaks. The spring falls between mossy rocks at the back into a patch of foam and rings
// run out from there; everyone in the water has rings of their own. The water's light plays on
// the rock over it, and steam lies on it and rises, more of it as the machine heats.
//
// The water moves in steps, 10 a second, as hand-drawn water does: whole glints come and go, and
// only they are sent to the terminal, not every px of the pool every frame.

const POOL: [Rgb; 5] = [hx(0x9ae6d4), hx(0x52bcb0), hx(0x2c9696), hx(0x1c707e), hx(0x145264)];
const FOAM: Rgb = hx(0xeefaf6);
/// where the fall comes down (its middle, std px): between the two in the water, or by the far
/// wall of a narrow room
fn fall_x(q: &Rm4) -> i32 { q.x0 + 46.min(q.x1 - q.x0 - 11) }
/// how far down into it a soaker sits
const SOAK: f32 = -1.0;
/// the water's far edge, the line it closes over a body at, and its near edge (over the floor)
const WATER: (i32, i32, i32) = (-8, -4, 1);

impl Sc {
    /// Lays `c` over a std rect, as much of it as `f` says at each std px (its middle).
    fn veil(&mut self, (x0, y0, x1, y1): (i32, i32, i32, i32), c: Rgb, f: impl Fn(f32, f32) -> f32) {
        for y in y0..y1 {
            for x in x0..x1 {
                let a = f(x as f32 + 0.5, y as f32 + 0.5);
                if a > 0.004 {
                    self.ra(x, y, x + 1, y + 1, c, a);
                }
            }
        }
    }
    /// The basin, the rocks and what hangs about: painted once.
    fn rw_spring_still(&mut self, q: &Rm4) {
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy); let k = self.k;
        // a lantern, a shelf with two folded towels
        self.r(x0 + 8, c + 3, x0 + 9, c + 9, STEEL[1]); self.r(x0 + 6, c + 9, x0 + 11, c + 15, hx(0xb8a888)); self.r(x0 + 7, c + 10, x0 + 10, c + 14, hx(0xfff0d0)); self.glow(x0 as f32 + 8.5, c as f32 + 12.0, 16.0, hx(0xfff0d8), 0.16);
        let (sx, sy) = (x0 + 16, c + 12); self.r(sx, sy, sx + 14, sy + 1, WOOD[3]); self.r(sx + 1, sy + 1, sx + 2, sy + 3, WOOD[1]); self.r(sx + 12, sy + 1, sx + 13, sy + 3, WOOD[1]);
        for (i, tc) in [hx(0xc87a7a), hx(0x7aa0c8)].iter().enumerate() { let px = sx + 1 + i as i32 * 6; self.r(px, sy - 3, px + 5, sy, *tc); self.r(px, sy - 3, px + 5, sy - 2, mix(*tc, WHITE, 0.3)); self.r(px, sy - 1, px + 5, sy, mix(*tc, INK, 0.25)); }
        // the cleft the spring falls down: wet black rock, with boulders piled either side
        let wx = fall_x(q); let (wt, wb) = (c + 3, f + WATER.0);
        self.each((wx - 4, wt, wx + 4, wb + 1), |p, x, y, gx, gy| { let d = (x - wx as f32).abs() / 4.0 + (hsh(gy / 3, 71) - 0.5) * 0.3; if d < 1.0 { *p = mix(hx(0x101a1c), hx(0x1e2c2e), hsh(gx, gy / 4) * 0.7 + 0.3 * ((y * 0.5).sin() * 0.5 + 0.5)); } });
        let tall = (wb - wt) as f32;
        for (j, &(dx, v, rx, ry)) in [(-5.5, 0.08, 3.6, 3.0), (5.5, 0.12, 3.8, 3.2), (-6.0, 0.36, 4.2, 3.4), (6.2, 0.42, 4.0, 3.6), (-6.4, 0.68, 4.8, 3.8), (6.6, 0.74, 4.6, 3.8), (-8.5, 0.96, 5.4, 3.6), (8.8, 1.0, 5.4, 3.4)].iter().enumerate() {
            let (bx, by) = (wx as f32 + dx, wt as f32 + v * tall); let moss = hsh(j as i32, 72);
            self.ell(bx, by, rx, ry, &|nx, ny, d, gx, gy| { if gx >= (x1 - 3) * k { return None; } let l = -nx * 0.6 - ny * 0.8 + (hsh(gx, gy) - 0.5) * 0.3;
                Some(if ny < -0.45 - 0.2 * nx.abs() + 0.2 * moss && hsh(gx / k, j as i32 + 73) > 0.25 { if ny < -0.75 { hx(0x5c8a48) } else { hx(0x3c6238) } } else if d > 0.9 && ny > 0.0 { hx(0x1c2224) } else if l > 0.55 { hx(0x8a9490) } else if l > 0.1 { hx(0x66706e) } else if l > -0.45 { hx(0x49524f) } else { hx(0x313a39) }) });
        }
        // the far bank: stones of all sizes along the water, reeds between them
        let mut x = x0 + 5; let mut i = 0; while x < x1 - 6 { let w = 3.0 + hsh(i, 74) * 3.5; let h = 1.6 + hsh(i, 75) * 1.6; let (bx, by) = (x as f32 + w * 0.5, (f + WATER.0) as f32 + 0.6 - h * 0.35);
            if (bx - wx as f32).abs() > 5.0 { let t = hsh(i, 76); self.ell(bx, by, w * 0.62, h, &|nx, ny, _, gx, gy| { let l = -nx * 0.5 - ny * 0.9 + (hsh(gx, gy) - 0.5) * 0.25; Some(mix(if l > 0.5 { hx(0x828e8a) } else if l > 0.0 { hx(0x5c6765) } else { hx(0x3a4443) }, hx(0x4a6a48), 0.35 * (t > 0.6) as i32 as f32)) });
                if t > 0.72 { for (o, h2) in [(0.0, 5.0f32), (1.2, 3.5), (-1.0, 3.0)] { self.thin((bx + o, by - 1.0), (bx + o * 1.8, by - 1.0 - h2), if o == 0.0 { hx(0x6a9a52) } else { hx(0x4a7440) }); } } }
            x += w as i32 + 1; i += 1; }
        // the water, still
        let (wy0, wy1) = ((f + WATER.0) as f32, (f + WATER.2) as f32);
        self.each((x0 + 3, f + WATER.0, x1 - 3, f + WATER.2), |p, _, y, _, _| *p = mix(POOL[2], POOL[4], ((y - wy0) / (wy1 - wy0)).clamp(0.0, 1.0)));
        // the rock one sits on, the ledge one kicks its feet from
        for (p, kd) in q.spots.iter().zip(&q.kinds) { let (sx, sy) = *p;
            match kd { Seat::Rock => self.ell(sx as f32 + 0.5, sy as f32 + 2.0, 6.5, 3.0, &|nx, ny, _, gx, gy| { let l = -nx * 0.5 - ny * 0.8 + (hsh(gx, gy) - 0.5) * 0.25; Some(if ny < -0.6 && nx > 0.2 { hx(0x4a6e40) } else if l > 0.5 { hx(0x8a9490) } else if l > 0.0 { hx(0x66706e) } else { hx(0x3e4846) }) }),
                Seat::Edge => { self.r(sx - 5, sy, sx + 6, f, hx(0x525e5e)); self.r(sx - 5, sy, sx + 6, sy + 1, hx(0x8a9696)); self.p1(sx - 1, sy + 1, hx(0x3e4848)); self.p1(sx + 3, sy + 2, hx(0x3e4848)); }
                Seat::Mat => { // a hammock, strung across a corner
                    let (a, b) = (sx - 8, sx + 8); for xx in a..=b { let u = (xx - a) as f32 / (b - a) as f32; let sag = (u * std::f32::consts::PI).sin() * 3.0; self.r(xx, sy + sag as i32, xx + 1, sy + sag as i32 + 1, hx(0x8a7a9a)); }
                    self.p1(a, sy - 1, WOOD[3]); self.p1(b, sy - 1, WOOD[3]); }
                _ => {} } }
        self.rw_rim(q);
    }

    /// The near edge (over the feet of whoever is in the water).
    fn rw_rim(&mut self, q: &Rm4) {
        let (x0, x1, f, k) = (q.x0, q.x1, q.fy, self.k);
        // the near edge: a low wall of river stones, wet along the top
        let mut x = x0 + 2; let mut i = 0; while x < x1 - 2 { let w = 4 + (hsh(i, 78) * 4.0) as i32; let e = (x + w).min(x1 - 2); let t = hsh(i, 79); let (b, l) = (mix(hx(0x56625f), hx(0x6c7672), t), if t > 0.75 { hx(0x6a9058) } else { hx(0xa2b2ac) });
            self.r(x, f + 1, e, f + 4, b); self.r(x, f + 1, e, f + 2, l); self.r(x, f + 3, e, f + 4, mix(b, INK, 0.35)); self.r(e - 1, f + 1, e, f + 4, hx(0x2c3433)); if k == 2 { self.fine(x * 2, (f + 1) * 2, hx(0x2c3433)); self.fine(x * 2, (f + 3) * 2 + 1, hx(0x2c3433)); } x = e; i += 1; }
    }
    /// The water's surface over rows `y0..y1` (std px): `a` how much of what is under it it hides,
    /// at the top and at the bottom of them.
    fn rw_water(&mut self, slot: usize, q: &Rm4, (y0, y1): (i32, i32), a: (f32, f32)) {
        // (its colours are kept from step to step; what lies under it shows through a little)
        let (k, w) = (self.k, self.cv.w); let (x0, n) = ((q.x0 + 3) * k, ((q.x1 - q.x0 - 6) * k) as usize);
        if self.steps.len() <= slot { self.steps.resize_with(slot + 1, Step::default); }
        let mut st = std::mem::take(&mut self.steps[slot]);
        let at = Some((((self.t * 10.0).floor() as i64) << 32 | self.nf.to_bits() as i64, [x0, y0 * k, x0 + n as i32, y1 * k]));
        if st.at != at { st.at = at; st.out.clear(); self.rw_water_step(q, (y0, y1), &mut st.out); }
        for (gy, row) in (y0 * k..y1 * k).zip(st.out.chunks(n)) {
            let y = (gy as f32 + 0.5) / k as f32; let al = a.0 + (a.1 - a.0) * ((y - y0 as f32) / (y1 - y0) as f32);
            let o = (gy * w + x0) as usize; for (p, c) in self.cv.px[o..o + n].iter_mut().zip(row) { *p = mix(*p, *c, al); }
        }
        self.steps[slot] = st;
    }
    fn rw_water_step(&self, q: &Rm4, (y0, y1): (i32, i32), out: &mut Vec<Rgb>) {
        let (x0, x1, f) = (q.x0 + 3, q.x1 - 3, q.fy); let k = self.k; let kf = k as f32; let t = ((self.t * 10.0).floor() / 10.0) as f32;
        let (far, near) = ((f + WATER.0) as f32, (f + WATER.2) as f32); let (lamp, fall) = (q.x0 as f32 + 8.5, fall_x(q) as f32); let nf = self.nf;
        for gy in y0 * k..y1 * k {
            let y = (gy as f32 + 0.5) / kf; let d = ((y - far) / (near - far)).clamp(0.0, 1.0);
            // (nearer water: longer waves; each row has its own phase, so they lie in streaks)
            let (fa, fb) = (1.05 - 0.45 * d, 0.41 - 0.17 * d); let ry = gy - f * k; let (pa, pb) = (t * 1.5 + hsh(ry, 86) * 6.3, -t * 1.0 + hsh(ry, 87) * 6.3); let base = d * 3.2 + 0.6;
            for gx in x0 * k..x1 * k {
                let x = (gx as f32 + 0.5) / kf; let v = (x * fa + pa).sin() + (x * fb + pb).sin();
                // the lamp's light lies on it in a broken column; by the fall it is all broken up
                let lit = (1.0 - (x - lamp).abs() / (2.5 + 4.0 * d)).max(0.0); let wild = (1.0 - (x - fall).abs() / (6.0 + 5.0 * d)).max(0.0) * (1.0 - 0.6 * d);
                let g = v + 0.9 * lit + 0.9 * wild * (hsh(gx + (t * 10.0) as i32 * 7, gy) - 0.2);
                let lvl = base - if v > 1.0 { 1.0 } else if v < -1.1 { -0.7 } else { 0.0 }; let lvl = lvl.clamp(0.0, 4.0);
                let c = if g > 1.78 { if lit > 0.2 { hx(0xfff4e4) } else { FOAM } } else { let i = (lvl as usize).min(3); mix(POOL[i], POOL[i + 1], lvl - i as f32) };
                // (at night it keeps a little light of its own)
                let c = if nf > 0.0 { mix(c, hx(0x7af0e4), 0.14 * nf) } else { c };
                out.push(c);
            }
        }
    }
    /// a ring on the water, `r` std px across its long way, as far as `(y0, y1)` goes
    fn rw_ring(&mut self, (cx, cy): (f32, f32), r: f32, a: f32, (x0, x1, y0, y1): (i32, i32, i32, i32)) {
        if a <= 0.03 { return; } let kf = self.k as f32; let n = (r * 5.0 * kf.sqrt()) as i32 + 6;
        for j in 0..n { let (s, c) = (j as f32 / n as f32 * std::f32::consts::TAU).sin_cos(); let (x, y) = (cx + c * r, cy + s * r * 0.27); if x < x0 as f32 || x >= x1 as f32 || y < y0 as f32 || y >= y1 as f32 { continue; } self.fpa(x, y, if s < 0.0 { FOAM } else { hx(0xb8e8e0) }, a * if s < 0.0 { 1.0 } else { 0.7 }); }
    }

    /// Behind the soakers: the far water, the fall, its light on the rock.
    fn rw_spring_back(&mut self, q: &Rm4) {
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy); let t = self.t; let one = 1.0 / self.k as f32; let wx = fall_x(q) as f32; let (top, foot) = (c + 4, f + WATER.0 + 2);
        // the water's light on the rock over it: a slow net of pale streaks
        let ts = ((t * 5.0).floor() / 5.0) as f32;
        // (low on the far bank, and thrown up on the ceiling between the stalactites)
        for (y0, y1, a) in [(f - 13, f + WATER.0, 0.18f32), (c + 4, c + 11, 0.30)] {
            self.veil((x0 + 4, y0, x1 - 4, y1), hx(0x9afce8), |x, y| {
                let v = (x * 0.45 + ts * 0.8 + (y * 0.7 + ts * 0.5).sin() * 1.2).sin() + (x * 0.27 - ts * 0.6 + y * 0.35).sin();
                if v > 1.15 { a * (1.0 - ((y - y0 as f32) / (y1 - y0) as f32 - 0.3).abs()) } else { 0.0 }
            });
        }
        self.rw_water(SLOT_POOL, q, (f + WATER.0, f + WATER.1), (0.95, 0.95));
        // the fall: a ribbon that widens as it drops and frays at its edges, with strands that
        // run down it, faster the lower they are
        let tall = (foot - top) as f32;
        self.each((fall_x(q) - 4, top, fall_x(q) + 4, foot), |p, x, y, gx, _| {
            let v = (y - top as f32) / tall; let half = 1.6 + 1.2 * v + 0.25 * ((y * 1.3 - t as f32 * 9.0).sin()); let d = (x - wx - 0.3 * (y * 0.35).sin()).abs() / half; if d > 1.0 { return; }
            // (how long ago this water left the lip: falling, it stretches out)
            let age = (v * 0.9 + 0.05).sqrt(); let s = (age * 7.5 - t as f32 * 4.2 + hsh(gx, 81) * 3.0).rem_euclid(1.0);
            let (c, a) = if d > 0.72 { (FOAM, 0.55) } else if s < 0.28 { (FOAM, 0.9) } else if s < 0.55 { (hx(0xa8dcd6), 0.85) } else { (hx(0x5aa8a8), 0.75) };
            *p = mix(*p, c, a * (0.55 + 0.45 * (v * 5.0).min(1.0)));
        });
        // its foot: foam that churns, drops thrown out of it, mist
        let fy = foot as f32 - 0.5; let n = (t * 10.0) as i32;
        for j in 0..18 { let (a, b) = (hsh(j + n / 2 * 19, 82), hsh(j + n / 2 * 19, 83)); let r = 4.6 * (a * 2.0 - 1.0); let h = (1.0 - (r / 4.8).powi(2)).max(0.0).sqrt(); self.fpa(wx + r, fy + 0.6 - b * 2.2 * h, FOAM, 0.9); self.fpa(wx + r + one, fy + 0.6 - b * 2.0 * h, hx(0xcdeee8), 0.7); }
        for j in 0..6 { let u = (t * 1.7 + j as f64 / 6.0).fract() as f32; let w = hsh(j + ((t * 1.7 + j as f64 / 6.0).floor() as i32) * 6, 84) * 2.0 - 1.0; let (dx, dy) = (w * 7.0 * u, -(6.5 * u - 8.5 * u * u) * (0.5 + 0.5 * w.abs())); self.fpa(wx + dx, fy - 1.0 + dy, FOAM, 0.95 * (1.0 - u * 0.6)); }
        self.glow(wx, fy - 1.0, 7.0, hx(0xd8f4f0), 0.10);
        for j in 0..3 { let u = (t * 0.7 + j as f64 / 3.0).fract() as f32; self.rw_ring((wx, fy + 0.5), 3.5 + 11.0 * u, 0.75 * (1.0 - u), (x0 + 3, x1 - 3, f + WATER.0, f + WATER.1)); }
    }

    /// In front of them: the near water over their laps, the rings round them, the duck, steam.
    fn rw_spring_front(&mut self, q: &Rm4, cx: &Cx) {
        let (x0, x1, f) = (q.x0, q.x1, q.fy); let t = self.t; let one = 1.0 / self.k as f32; let box_ = (x0 + 3, x1 - 3, f + WATER.1, f + WATER.2);
        self.rw_water(SLOT_SHORE, q, (f + WATER.1, f + WATER.2), (0.62, 0.93));
        // whoever is in it: a bright line where the water meets them, and rings (a wake, walking)
        for (i, a) in cx.ats.iter().enumerate() {
            if a.st == St::Out || a.x < x0 as f32 || a.x > x1 as f32 || (a.y - f as f32).abs() > 2.5 { continue; }
            let parked = a.st == St::Parked; if parked && q.kinds.get(a.spot) != Some(&Seat::Water) { continue; }
            let wy = (f + WATER.1) as f32; let seed = seed_of(cx.ags[i].s.id);
            let b = ((t * 2.0 + ah(seed, 92) as f64 * 6.0).sin() * 0.5 + 0.5) as f32;
            for j in 0..(13 * self.k) { let x = a.x - 6.5 + (j as f32 + 0.5) * one; let e = ((x - a.x) / 6.5).abs(); let lift = if e > 0.82 { 0.0 } else { one }; self.fpa(x, wy + lift, FOAM, (0.55 + 0.3 * b * (1.0 - e)) * if self.k == 1 { 0.6 } else { 1.0 }); }
            let n = if parked { 2 } else { 3 }; for j in 0..n { let u = ((t * if parked { 0.42 } else { 1.2 }) + ah(seed, 93) as f64 + j as f64 / n as f64).fract() as f32; self.rw_ring((a.x, wy + 1.0), 6.0 + 7.0 * u, 0.7 * (1.0 - u) * (u * 6.0).min(1.0), box_); }
        }
        // the sitting rock stands up out of it, before its sitter's lap
        for (p, _) in q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Rock) { let sx = p.0 as f32 + 0.5;
            self.ell(sx, f as f32 - 1.6, 8.0, 2.6, &|nx, ny, _, gx, gy| { let l = -nx * 0.5 - ny * 0.8 + (hsh(gx, gy) - 0.5) * 0.3; Some(if ny < -0.45 && nx > 0.35 { hx(0x4a6e40) } else if l > 0.5 { hx(0x7c8884) } else if l > 0.0 { hx(0x5a6664) } else { hx(0x3a4644) }) });
            for j in 0..(18 * self.k) { let x = sx - 9.0 + (j as f32 + 0.5) * one; let e = ((x - sx) / 8.6).abs(); if e < 1.0 { let y = f as f32 - 0.9 + 1.3 * (1.0 - e * e).sqrt(); let on = ((x * 1.1 + t as f32 * 1.4).sin() + (x * 0.5 - t as f32).sin()) > -0.3; if on { self.fpa(x, y.min(f as f32 + 0.9), FOAM, 0.6); } } } }
        let wx = fall_x(q) as f32; for j in 0..3 { let u = (t * 0.7 + j as f64 / 3.0).fract() as f32; self.rw_ring((wx, (f + WATER.0) as f32 + 2.0), 3.5 + 11.0 * u, 0.6 * (1.0 - u), box_); }
        self.rw_rim(q);
        // a rubber duck that drifts, bobbing, its wake behind it
        let drift = (t * 0.05).sin(); let dx = x0 as f32 + 12.0 + (drift * 0.5 + 0.5) as f32 * (x1 - x0 - 26) as f32; let bob = if (t * 0.9).sin() > 0.3 { one } else { 0.0 }; let back = if (t * 0.05).cos() > 0.0 { -1.0 } else { 1.0 };
        let (bx, by) = ((dx / one).floor() * one, f as f32 - 1.0 - bob); let left = back > 0.0; let h = if left { bx } else { bx + 2.0 };
        self.fra(bx, by - 1.0, bx + 4.0, by + 1.0, hx(0xe8bc38), 1.0); self.fra(bx + 0.5, by - 1.0, bx + 3.5, by - 1.0 + one, hx(0xf6d45c), 1.0); self.fra(h, by - 3.0, h + 2.0, by - 1.0, hx(0xf6d45c), 1.0);
        self.fra(if left { h - 1.0 } else { h + 2.0 }, by - 2.0, if left { h } else { h + 3.0 }, by - 2.0 + one, hx(0xe07020), 1.0); if self.k == 2 { self.fpx(if left { h + 0.5 } else { h + 1.0 }, by - 2.5, INK); }
        self.fra(bx - 0.5, by + 1.0, bx + 4.5, by + 1.0 + one, FOAM, 0.6);
        // steam: a low haze on the water, and soft puffs that rise, curl and thin out
        self.veil((x0 + 4, f - 12, x1 - 4, f - 5), hx(0xdcecec), |x, y| {
            let v = ((x * 0.13 + t as f32 * 0.35).sin() + (x * 0.07 - t as f32 * 0.22 + y * 0.2).sin()) * 0.25 + 0.5;
            0.17 * v * (1.0 - (f as f32 - 5.0 - y) / 7.0)
        });
        let n = 4 + (cx.m.heat.clamp(0.0, 3.0) * 5.0 / 3.0).round() as i32; let sp = (x1 - x0 - 16) as f32 / n as f32;
        for j in 0..n { let v = t * 0.16 + j as f64 / n as f64 + hsh(j, 77) as f64 * 0.4; let u = v.fract() as f32; let h = hsh(j + v.floor() as i32 * 11, 85); let a = 0.26 * (u * 6.0).min(1.0) * (1.0 - u);
            let px = x0 as f32 + 8.0 + (j as f32 + h) * sp + (u * 5.0 + h * 6.0).sin() * 2.2; let py = f as f32 - 6.0 - u * 19.0; let r = 1.6 + 2.6 * u;
            for (ox, oy, rr) in [(0.0, 0.0, 1.0f32), (r * 0.8, r * 0.5, 0.7), (-r * 0.6, r * 0.8, 0.6)] { let rr = rr * r; let k = self.k as f32; let (cx2, cy2, rk) = ((px + ox) * k, (py + oy) * k, rr * k);
                for yy in (cy2 - rk * 0.8) as i32..=(cy2 + rk * 0.8) as i32 { for xx in (cx2 - rk) as i32..=(cx2 + rk) as i32 { let d = ((xx as f32 + 0.5 - cx2) / rk).powi(2) + ((yy as f32 + 0.5 - cy2) / (rk * 0.8)).powi(2); if d < 1.0 { self.cv.blend(xx, yy, hx(0xe6f2f2), a * if d < 0.4 { 1.0 } else { 0.55 }); } } } } }
    }
}
