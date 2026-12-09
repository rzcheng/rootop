// ================================================================ ROUND 4: the Rootworks — the agents (the band's own size)
impl Sc {
    fn rw_agent(&mut self, cx: &Cx, i: usize) {
        let a = &cx.ats[i]; let ag = &cx.ags[i]; let q = &ag.s; if a.st == St::Out { return; }
        let k = self.k; let kf = k as f32; let kind = kind_of(q.agent); let t = self.t + q.phase as f64 * 3.0;
        let (x, mut y) = ((a.x * kf).round() as i32, (a.y * kf).round() as i32);
        // up the hatch: into the dark of the shaft
        let gate_y = (cx.rw.crust - 2) as f32; let alpha = ((a.y - gate_y) / 12.0).clamp(0.0, 1.0); if alpha <= 0.01 { return; }
        let g = a.grip; let wait = a.act == Act::Wait; let age = if wait { cx.wait_age(i) } else { 0.0 };
        match a.st {
            St::Walk | St::Hold => {
                let f = if a.st == St::Hold { 0 } else { (((a.x + if a.dir == 0 { a.y } else { 0.0 }) / if a.k == Ek::Walk { 4.0 } else { 3.0 }).floor() as i64).rem_euclid(4) };
                let mut pz = STAND;
                if a.st == St::Hold { pz.gaze = a.dir as i8; } else { match a.k {
                    Ek::Walk => { let d = a.dir as i8; pz.gaze = d * 2; pz.fl = if f == 1 { (d, 2) } else if f == 3 { (-d, 0) } else { (0, 0) }; pz.fr = if f == 3 { (d, 2) } else if f == 1 { (-d, 0) } else { (0, 0) }; pz.la = 120 + [0, 25, 0, -25][f as usize]; pz.ra = 60 + [0, 25, 0, -25][f as usize]; if f % 2 == 1 && k == 2 { y -= 1; } }
                    Ek::Climb => { pz.la = if f < 2 { 230 } else { 205 }; pz.ra = if f < 2 { -25 } else { -50 }; pz.fl = (0, if f < 2 { 2 } else { 0 }); pz.fr = (0, if f < 2 { 0 } else { 2 }); }
                    Ek::Pole => { pz.la = 150; pz.ra = -75; pz.fl = (1, 2); pz.fr = (-1, 1); }
                    Ek::Zip => { pz.la = 235; pz.ra = -55; } } }
                let d = actor_s(kind, pz, k); d.spr.blit_at(&mut self.cv, x, y, None, alpha);
                if wait { self.rw_wait_prop(ag, x, y, &d, age, false); }
            }
            St::Pour | St::Out => {}
            St::Parked => {
                let beat = (t * 4.0).floor() as i64; let ac = a.dac; let r = a.room;
                let away = wait && r != R::Front && a.go != R::Front;
                let at_desk = r == R::Front && wait;
                let mut pz = match r {
                    _ if away || at_desk => if ag.wk == Wk::Ask { Pz { ra: if beat.rem_euclid(2) == 0 { -95 } else { -70 }, la: 120, gaze: 1, ..STAND } } else { Pz { ra: -85, la: 125, ..STAND } },
                    R::Study if ac == Ac::Think => Pz { ra: -75, la: 125, gaze: [0, 1, 1, 0][(t * 0.4) as usize % 4], ..STAND },
                    R::Study => Pz { sit: true, ra: 95, la: 85, ..STAND },
                    R::Press => { let b = beat.rem_euclid(6) < 4; Pz { ra: if b && beat % 2 == 0 { 95 } else { 75 }, la: if b && beat % 2 == 1 { 85 } else { 105 }, ..STAND } }
                    R::Engine => { let u = (t * 0.7).fract(); Pz { ra: if u < 0.5 { 20 } else { 70 }, la: if u < 0.5 { 110 } else { 70 }, gaze: 1, ..STAND } }
                    R::Web if a.spot == 0 => Pz { la: 160, ra: 20, gaze: -1, ..STAND },
                    R::Web => Pz { ra: if (t * 0.8) as i64 % 3 == 0 { -40 } else { 75 }, la: 105, gaze: -1 + (t * 0.5) as i8 % 3, ..STAND },
                    R::Meet => Pz { ra: if (t * 0.7) as i64 % 2 == 0 { -35 } else { -10 }, la: 130, gaze: if a.spot < 2 { -1 } else { 1 }, ..STAND },
                    R::Shop => { let u = (t * 0.8).fract(); Pz { ra: if u < 0.5 { -40 } else { 30 }, la: 130, gaze: 1, ..STAND } }
                    R::Front => STAND,
                    R::Dorm => Pz { shut: true, sit: true, la: 130, ra: 50, ..STAND },
                    R::Lounge => Pz { sit: true, shut: (t * 0.2).fract() < 0.7, la: 150, ra: 30, ..STAND },
                    R::Out => STAND,
                };
                if g < 0.35 && r != R::Dorm && r != R::Lounge && !away { pz = STAND; }
                let d = actor_s(kind, pz, k); let (hd, rh, lh) = (d.head, d.hand, d.lhand);
                // the hammock under a sleeper
                if r == R::Dorm { let sw = ((self.t * 0.5 + i as f64).sin() * 0.8) as f32; let (sx, fy) = (a.x, a.y); let cy = fy - 6.0 + sw * 0.3;
                    for (hx2, side) in [(sx - 6.0, -1.0f32), (sx + 6.0, 1.0)] { self.lna((hx2, cx.rw.tiers[2].0 as f32 + 4.0), (sx + side * 4.0 + sw, cy), hx(0xb8a888), 0.5, 0.9); }
                    let hc = HAM[i % 3]; for xx in -5..=5 { let u = xx as f32 / 5.0; let yy = cy + 2.0 * (1.0 - u * u); self.r((sx + sw) as i32 + xx, yy as i32, (sx + sw) as i32 + xx + 1, yy as i32 + 2, if xx % 3 == 0 { hc.1 } else { hc.0 }); }
                    y -= (6.0 * kf) as i32; }
                if r == R::Lounge { y += 0; }
                d.spr.blit_at(&mut self.cv, x + if r == R::Dorm { (((self.t * 0.5 + i as f64).sin() * 0.8) * kf as f64) as i32 } else { 0 }, y, None, alpha);
                if r == R::Dorm { let hc = HAM[i % 3]; for xx in -5i32..=5 { let u = xx as f32 / 5.0; let sw = ((self.t * 0.5 + i as f64).sin() * 0.8) as f32; let yy = a.y - 3.0 + 2.0 * (1.0 - u * u) * 0.5 + sw * 0.3; if xx.abs() < 5 { self.r((a.x + sw) as i32 + xx, yy as i32, (a.x + sw) as i32 + xx + 1, yy as i32 + 1, hc.0); } } }
                let (xs, ys) = (x / k, y / k);
                if away || at_desk { self.rw_wait_prop(ag, x, y, &d, age, true); }
                else { match r {
                    R::Study if ac != Ac::Think => { if g > 0.5 { let (bx, by) = ((x + rh.0) / k - 1, (y + rh.1) / k - 2); self.r(bx - 2, by, bx + 3, by + 3, hx(0x7a3a32)); self.r(bx - 2, by, bx, by + 2, hx(0xf0e8d4)); self.r(bx + 1, by, bx + 3, by + 2, hx(0xe4dac0)); } }
                    R::Study => { for (j, rr) in [(0, 0.8f32), (1, 1.2)] { let u = ((self.t * 0.4 + j as f64 * 0.5 + i as f64 * 0.3).fract()) as f32; self.ell(xs as f32 + 5.0 + j as f32 * 2.0 + u * 2.0, (y + hd) as f32 / kf - 1.0 - j as f32 * 2.0 - u * 3.0, rr, rr, &|_, _, _, _, _| Some(hx(0xdfe6ff))); } }
                    R::Engine => { let u = (t * 0.7).fract() as f32; let (hx2, hy) = ((x + rh.0) / k, (y + rh.1) / k); self.ln((hx2 as f32 - 2.0, hy as f32 - 1.0), (hx2 as f32 + 3.0, hy as f32 + 3.0), WOOD[3], 0.6); self.r(hx2 + 3, hy + 2, hx2 + 6, hy + 4, STEEL[2]);
                        if u > 0.5 { let v = (u - 0.5) / 0.5; self.r(hx2 + 4 + (v * 3.0) as i32, hy + (v * v * 6.0) as i32, hx2 + 6 + (v * 3.0) as i32, hy + 2 + (v * v * 6.0) as i32, hx(0x2a2a2e)); } }
                    R::Shop => { let u = (t * 0.8).fract() as f32; let (hx2, hy) = ((x + rh.0) / k, (y + rh.1) / k); self.r(hx2, hy - 3, hx2 + 1, hy + 1, WOOD[3]); self.r(hx2 - 1, hy - 4, hx2 + 2, hy - 2, STEEL[3]);
                        if u > 0.5 && u < 0.62 { for (dx, dy) in [(3, -1), (4, 1), (2, -3)] { self.p1(hx2 + dx, hy + dy, hx(0xffe080)); } } }
                    R::Web if a.spot > 0 => { let (hx2, hy) = ((x + rh.0) / k, (y + rh.1) / k); self.p1(hx2, hy, hx(0xe8e0d0)); }
                    R::Meet => { let (h, s2) = if a.spot >= 2 { (rh, 1) } else { (lh, -1) }; let (hx2, hy) = ((x + h.0) / k, (y + h.1) / k); for j in 0..3 { self.p1(hx2 + s2 * j, hy - j, WOOD[3]); } }
                    R::Lounge => { let tc = [hx(0xe06a6a), hx(0xe8e0d0), hx(0x6aa0d8)][i % 3]; let (tx0, ty) = (xs - 3, (y + hd) / k + 1); self.r(tx0, ty, tx0 + 7, ty + 2, tc); self.r(tx0 + 1, ty - 1, tx0 + 6, ty, mix(tc, WHITE, 0.3)); }
                    R::Dorm => { for j in 0..2 { let u = ((t * 0.35) + j as f64 * 0.5).fract() as f32; let (zx, zy) = (xs as f32 + 5.0 + u * 4.0, (y + hd) as f32 / kf - 1.0 - u * 7.0); for (ox, oy) in [(0, 0), (1, 0), (2, 0), (1, 1), (0, 2), (1, 2), (2, 2)] { self.pa1((zx + ox as f32 * 0.5) as i32, (zy + oy as f32 * 0.5) as i32, hx(0xdfe6ff), (1.0 - u) * 0.8); } } }
                    _ => {}
                } }
            }
        }
        // waiting: the id and how long, over its head
        if wait && a.st != St::Out { let ly = ((a.y as i32 - 22).div_euclid(4)) * 4; let nth = tickets(cx).iter().position(|&j| j == i).map_or(0, |n| n + 1); let s = if rwz_mid() { format!("{nth}") } else { format!("{nth} {}", age_s(age)) }; let n = s.chars().count() as i32; let lx = ((a.x as i32 - n).div_euclid(2)) * 2;
            if !self.clash_n(lx, ly, n) { self.tp(lx, ly, &s, age_c(age), 0.75); } }
    }
    /// the waiting props: a hand bell that shakes (asks you), or a letter held up (your turn)
    fn rw_wait_prop(&mut self, ag: &Ag, x: i32, y: i32, d: &Act2, age: f64, parked: bool) {
        let k = self.k; let c = age_c(age); let (hx2, hy) = ((x + d.hand.0) / k, (y + d.hand.1) / k); let t = self.t + ag.s.phase as f64;
        if ag.wk == Wk::Ask { let sh = if (t * 4.0).floor() as i64 % 2 == 0 { 1 } else { -1 };
            self.glow(hx2 as f32 + 0.5, hy as f32 - 3.0, 8.0, c, 0.42);
            // the bell: handle, a flared brass cup, the clapper swinging out
            let bx = hx2 + if parked { sh } else { 0 }; self.r(bx, hy - 2, bx + 1, hy + 1, WOOD[3]);
            for (j, w) in [1, 2, 2, 3].iter().enumerate() { let yy = hy - 6 + j as i32; self.r(bx - w + 1, yy, bx + w, yy + 1, if j == 0 { BRASS[3] } else { BRASS[2] }); self.p1(bx + w - 1, yy, BRASS[1]); }
            self.r(bx - 3, hy - 2, bx + 4, hy - 1, BRASS[1]); self.p1(bx - sh, hy - 1, BRASS[0]);
            if parked { for s2 in [-1, 1] { self.p1(bx + s2 * 5, hy - 6, c); self.p1(bx + s2 * 6, hy - 4, c); self.p1(bx + s2 * 5, hy - 2, c); } } }
        else { let bob = if parked && (t * 1.2).fract() < 0.5 { 1 } else { 0 }; self.glow(hx2 as f32 + 0.5, hy as f32 - 4.0, 7.0, c, 0.32);
            let (lx, ly) = (hx2 - 3, hy - 6 - bob); self.r(lx, ly, lx + 7, ly + 5, hx(0xf6f0e0)); self.r(lx, ly + 4, lx + 7, ly + 5, hx(0xd8d0bc));
            for j in 0..3 { self.p1(lx + 1 + j, ly + 1 + j / 2, hx(0xc8bca0)); self.p1(lx + 5 - j, ly + 1 + j / 2, hx(0xc8bca0)); } self.r(lx + 3, ly + 2, lx + 4, ly + 4, c); }
    }
}
