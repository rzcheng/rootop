const CHAIR: [[Rgb; 3]; 2] = [[hx(0x2c4a3e), hx(0x3c6a58), hx(0x569078)], [hx(0x5a2a2c), hx(0x7e3c3c), hx(0xa85a54)]];
const HAM: [(Rgb, Rgb); 3] = [(hx(0xc86a50), hx(0xe8c890)), (hx(0x4a8a9a), hx(0xd8e0c8)), (hx(0x9a7ac0), hx(0xe8d8f0))];
const ZIP_H: i32 = 31;
// ---------------------------------------------------------------- furniture: each room's back pass and front pass
struct Occ { n: usize, acs: Vec<Ac>, spots: Vec<usize>, grips: Vec<f32>, subs: Vec<(usize, u16, f32)>, lit: f32, rt: f64, crown: bool }
impl Occ { fn g(&self, i: usize) -> f32 { self.spots.iter().position(|&s| s == i).map_or(0.0, |j| self.grips[j]) } fn runs(&self, a: Ac) -> bool { self.acs.contains(&a) } }
fn hwf(sp: &[(i32, i32)]) -> i32 { if sp.len() > 1 { ((sp[1].0 - sp[0].0) / 2 - 1).min(15) } else { 15 } }
fn lerp(a: f32, b: f32, u: f32) -> f32 { a + (b - a) * u }
impl Sc {
    fn dim(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, f: f32) { self.ra(x0, y0, x1, y1, hx(0x05080a), 1.0 - f); }
    fn lampshade(&mut self, x: i32, y: i32, on: bool) {
        let c = if on { [hx(0x3c7a5e), hx(0x5aa680), hx(0xffe9a8)] } else { [hx(0x24443a), hx(0x35604e), hx(0x4a4a40)] };
        self.r(x, y - 4, x + 1, y, hx(0x20262a));
        for j in 0..4 { self.r(x - 2 - j, y + j, x + 3 + j, y + j + 1, if j == 0 { c[1] } else { c[0] }); } self.r(x - 4, y + 4, x + 5, y + 5, c[2]);
        if on { self.glow(x as f32, (y + 14) as f32, 26.0, hx(0xffd68a), 0.10); }
    }
    fn stool(&mut self, x: i32, fy: i32) { self.r(x - 5, fy - 7, x + 6, fy - 5, hx(0x9a4a3a)); self.r(x - 5, fy - 7, x + 6, fy - 6, hx(0xc86a50)); self.r(x - 4, fy - 5, x - 3, fy, STEEL[1]); self.r(x + 4, fy - 5, x + 5, fy, STEEL[1]); self.r(x - 4, fy - 2, x + 5, fy - 1, STEEL[0]); }
    fn armchair(&mut self, x: i32, fy: i32, c: [Rgb; 3]) {
        self.r(x - 14, fy - 22, x + 15, fy - 2, c[0]); self.r(x - 13, fy - 24, x + 14, fy - 22, c[1]); self.r(x - 13, fy - 22, x + 14, fy - 8, c[1]); self.r(x - 13, fy - 24, x + 14, fy - 23, c[2]);
        for (a, b) in [(-5, -18), (5, -18), (0, -14)] { self.r(x + a, fy + b, x + a + 1, fy + b + 1, c[0]); }
        self.r(x - 13, fy - 2, x - 10, fy, WOOD[0]); self.r(x + 11, fy - 2, x + 14, fy, WOOD[0]);
    }
    fn armchair_front(&mut self, x: i32, fy: i32, c: [Rgb; 3]) { for a in [x - 16, x + 12] { self.r(a, fy - 12, a + 5, fy - 2, c[1]); self.r(a, fy - 13, a + 5, fy - 11, c[2]); } self.r(x - 12, fy - 5, x + 12, fy - 2, c[0]); }
    fn books(&mut self, x0: i32, x1: i32, y: i32, h: i32) { let mut x = x0; while x < x1 { let w = 2 + (hsh(x, y) * 2.0) as i32; let hh = h - (hsh(x, y + 1) * 3.0) as i32; let c = [hx(0x7a3a32), hx(0x3a5a7a), hx(0x4a6a3a), hx(0x8a6a2a), hx(0x5a4070), hx(0x2f5a56)][(hsh(x, y + 2) * 6.0) as usize % 6]; if hsh(x, 7) > 0.1 { self.r(x, y - hh, (x + w).min(x1), y, c); self.r(x, y - hh, x + 1, y, mix(c, WHITE, 0.22)); if hh > 4 { self.r(x, y - hh + 2, (x + w).min(x1), y - hh + 3, mix(c, GOLD[2], 0.5)); } } x += w; } }
    fn bookcase(&mut self, x0: i32, x1: i32, fy: i32, h: i32) {
        self.r(x0, fy - h, x1, fy, WOOD[0]); self.r(x0, fy - h, x1, fy - h + 1, WOOD[3]); self.r(x0, fy - h, x0 + 1, fy, WOOD[2]); self.r(x1 - 1, fy - h, x1, fy, hx(0x20150c));
        let mut y = fy - 1; while y > fy - h + 8 { self.books(x0 + 2, x1 - 2, y - 1, 7); self.r(x0 + 1, y - 1, x1 - 1, y, WOOD[2]); y -= 9; }
    }
    fn board(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) { self.r(x0 - 1, y0 - 1, x1 + 1, y1 + 1, WOOD[2]); self.r(x0 - 1, y0 - 1, x1 + 1, y0, WOOD[3]); self.r(x0, y0, x1, y1, hx(0x1c2e28)); self.r(x0 + 2, y1, x1 - 2, y1 + 1, WOOD[3]); }
    fn fwheel(&mut self, cx: f32, cy: f32, r: f32, t: f64) { self.ell(cx, cy, r, r, &|nx, ny, d, _, _| if d > 0.8 { Some(if nx + ny < -0.3 { hx(0xc8664a) } else if nx + ny < 0.6 { hx(0x9a4230) } else { hx(0x64281c) }) } else if d < 0.22 { Some(BRASS[2]) } else { let a = ny.atan2(nx) + t as f32 * 2.4; if (a * 3.0).sin().abs() < 0.2 / d { Some(hx(0x7a3426)) } else { None } }); }
    fn puff(&mut self, x: i32, y: i32, ph: f64) { self.puffa(x, y, ph, 1.0) }
    fn puffa(&mut self, x: i32, y: i32, ph: f64, st: f32) { if st <= 0.02 { return; } for i in 0..3 { let u = ((self.t * 0.5 + ph + i as f64 / 3.0).fract()) as f32; let r = 1.5 + u * 3.0; let (px, py) = (x as f32 + u * 5.0, y as f32 - u * 10.0); let k = self.k as f32; let a = (1.0 - u) * 0.55 * st; for yy in ((py - r) * k) as i32..=((py + r) * k) as i32 { for xx in ((px - r) * k) as i32..=((px + r) * k) as i32 { if ((xx as f32 / k - px) / r).hypot((yy as f32 / k - py) / r) < 1.0 { self.cv.blend(xx, yy, hx(0xc4ccd2), a); } } } } }
    fn globe(&mut self, cx: f32, cy: f32, r: f32, on: bool, rt: f64) { let t = rt as f32 * 0.5; self.ell(cx, cy, r, r, &|nx, ny, d, _, _| if d > 0.88 { Some(BRASS[2]) } else { let land = ((nx * 4.0 + t).sin() + (ny * 4.0 + nx * 2.0).cos()) > 0.55; Some(match (land, on) { (true, true) => hx(0x5aa05a), (true, false) => hx(0x344a38), (false, true) => if nx + ny < -0.3 { hx(0x5aa0d8) } else { hx(0x2f6aa8) }, _ => hx(0x22343f) }) }); }
    fn fairy(&mut self, x0: i32, x1: i32, y: i32) { let mut i = 0; let mut x = x0; while x < x1 { let u = (x - x0) as f32 / (x1 - x0) as f32; let yy = y + ((u * 9.42).sin().abs() * 3.0) as i32; self.r(x, yy, x + 1, yy + 1, hx(0x2c3630)); if i % 6 == 3 { let c = [hx(0xffd68a), hx(0xF09AB0), hx(0x8ad8f0), hx(0xb0e07a)][(i / 6) as usize % 4]; self.r(x, yy + 1, x + 2, yy + 3, c); self.glow(x as f32, yy as f32 + 2.0, 4.0, c, 0.18); } x += 1; i += 1; } }

    /// back pass: what stands behind the agents. (x0..x1) inside of the room, fy the floor, h the headroom
    fn furn(&mut self, r: R, x0: i32, x1: i32, fy: i32, h: i32, o: &Occ, sp: &[(i32, i32)]) {
        let w = x1 - x0; let on = o.lit > 0.5; let cx = (x0 + x1) / 2; let t = o.rt; let k = self.k; let hw = hwf(sp);
        match r {
            R::Study => {
                let mid = x0 + w * 46 / 100;
                self.board(x0 + 3, fy - h + 8, mid - 3, fy - 12);
                for j in 0..4 { let y = fy - h + 11 + j * 4; let mut x = x0 + 6; let mut i = 0; let lim = x0 + 8 + ((t * 5.0 + 22.0) as i32 - j * 9).rem_euclid(60); while x < (mid - 8).min(lim) { if hsh(i, j + 40) > 0.3 { self.r(x, y, x + 1 + (hsh(i, j) * 3.0) as i32, y + 1, hx(0xa8c4b4)); } x += 4; i += 1; } }
                self.bookcase(mid, x1 - 2, fy, h - 6);
                for j in 0..(h - 8) { self.r(x1 - 12 - j / 6, fy - j, x1 - 11 - j / 6, fy - j + 1, BRASS[2]); self.r(x1 - 6 - j / 6, fy - j, x1 - 5 - j / 6, fy - j + 1, BRASS[1]); if j % 5 == 2 { self.r(x1 - 12 - j / 6, fy - j, x1 - 5 - j / 6, fy - j + 1, BRASS[2]); } }
                for (i, p) in sp.iter().enumerate() { self.armchair(p.0, p.1 + 4, CHAIR[(i + 1) / 2 % 2]); }
            }
            R::Press => {
                let y = fy - h + 8; self.r(x0 + 2, y, x1 - 2, y + 1, hx(0x6a5a44));
                let mut x = x0 + 5; let mut i = 0; while x < x1 - 34 { self.r(x, y + 1, x + 8, y + 12, hx(0xe6dcc4)); self.r(x + 7, y + 1, x + 8, y + 12, hx(0xc2b89c)); for j in 0..3 { self.r(x + 1, y + 3 + j * 3, x + 4 + (hsh(i, j) * 3.0) as i32, y + 4 + j * 3, hx(0x8a7a58)); } self.r(x + 3, y - 1, x + 5, y + 2, hx(0xb0503a)); x += 12; i += 1; }
                let px = x1 - 16;
                self.r(px - 13, fy - 6, px + 14, fy, WOOD[1]); self.r(px - 13, fy - 6, px + 14, fy - 5, WOOD[3]);
                self.r(px - 12, fy - h + 10, px - 8, fy - 6, hx(0x2c5446)); self.r(px + 9, fy - h + 10, px + 13, fy - 6, hx(0x24463a)); self.r(px - 14, fy - h + 8, px + 15, fy - h + 13, hx(0x3c6e5a)); self.r(px - 14, fy - h + 8, px + 15, fy - h + 9, hx(0x6aa58a));
                let st = ((t * 1.5).sin() * 2.0 + 2.0) as i32; self.r(px - 1, fy - h + 13, px + 2, fy - 16 + st, STEEL[2]); self.r(px - 8, fy - 16 + st, px + 9, fy - 12 + st, STEEL[2]); self.r(px - 8, fy - 16 + st, px + 9, fy - 15 + st, STEEL[3]);
                self.r(px - 7, fy - 8, px + 8, fy - 6, hx(0xeae2cc)); self.r(px - 12, fy - h + 5, px + 13, fy - h + 7, BRASS[2]);
                for p in sp { self.stool(p.0, p.1 + 8); }
            }
            R::Engine => {
                // wall: a pressure pipe, two dials, hung spanners
                self.r(x0 + 4, fy - h + 9, x1 - 4, fy - h + 11, COPPER[2]); self.r(x0 + 4, fy - h + 9, x1 - 4, fy - h + 10, COPPER[3]); for x in [x0 + 30, x0 + w / 2, x1 - 8] { self.r(x, fy - h + 8, x + 2, fy - h + 12, BRASS[2]); }
                for (i, x) in [x0 + w * 42 / 100, x0 + w * 56 / 100].into_iter().enumerate() { let a = -2.4 + o.lit * (1.6 + (t * 2.0 + i as f64).sin() as f32 * 0.3); self.r(x - 1, fy - h + 11, x + 1, fy - h + 13, BRASS[1]); self.ell(x as f32, (fy - h + 17) as f32, 4.2, 4.2, &|nx, ny, d, _, _| Some(if d > 0.78 { BRASS[2] } else if (nx * a.cos() + ny * a.sin()) > 0.0 && (nx * a.sin() - ny * a.cos()).abs() < 0.2 { hx(0xc03a2c) } else { hx(0xe8e4d0) })); }
                self.r(x0 + 3, fy - 4, x1 - 3, fy, hx(0x24443a)); self.r(x0 + 3, fy - 4, x1 - 3, fy - 3, hx(0x5a9278));
                let r = (h as f32 * 0.42).min(15.0); self.fwheel(x1 as f32 - 4.0 - r, fy as f32 - 3.0 - r, r, t);
                let bx = x0 + 17;
                for x in bx - 13..bx + 14 { let u = (x - bx + 13) as f32 / 27.0; let c = if u < 0.14 { COPPER[2] } else if u < 0.32 { COPPER[3] } else if u < 0.7 { COPPER[2] } else { COPPER[1] }; let cap = ((u - 0.5).abs() * 2.0).powi(4) * 5.0; self.r(x, fy - h + 12 + cap as i32, x + 1, fy - 3, mix(c, hx(0x3a2416), 0.25)); }
                for y in [fy - h + 17, fy - 12] { self.r(bx - 14, y, bx + 15, y + 2, BRASS[1]); self.r(bx - 14, y, bx + 15, y + 1, BRASS[3]); }
                self.r(bx - 2, fy - h + 4, bx + 3, fy - h + 13, STEEL[1]); self.puffa(bx, fy - h + 4, 0.0, o.lit);
                self.r(bx - 6, fy - 10, bx + 7, fy - 3, hx(0x1a1210)); if o.lit > 0.0 { let l = o.lit; self.ra(bx - 5, fy - 8, bx + 6, fy - 3, hx(0xe07030), l); let f = ((self.t * 7.0) as i32 % 3) - 1; self.ra(bx - 3 + f, fy - 6, bx + 3 + f, fy - 3, GOLD[2], l); self.glow(bx as f32, fy as f32 - 6.0, 18.0, hx(0xff9040), 0.2 * l); }
                // a heap of coal
                for (a, b) in [(0, 0), (4, 0), (8, 0), (2, -2), (6, -2), (4, -4)] { self.r(bx + 17 + a, fy - 3 + b, bx + 21 + a, fy + b, hx(0x2a2c30)); self.r(bx + 17 + a, fy - 3 + b, bx + 19 + a, fy - 2 + b, hx(0x565a60)); }
            }
            R::Web => {
                let (a, b) = if self.night { (hx(0x0c1638), hx(0x2a3c70)) } else { (hx(0x5aa8e0), hx(0xc4e4f4)) };
                let (gx0, gx1, gy0, gy1) = (x0 + 4, x1 - 34, fy - h + 6, fy - 14);
                for y in gy0 * k..gy1 * k { let u = (y - gy0 * k) as f32 / ((gy1 - gy0) * k) as f32; for x in gx0 * k..gx1 * k { self.cv.set(x, y, mix(a, b, (u * 4.0).floor() / 4.0)); } }
                if self.night { for i in 0..16 { let (x, y) = (gx0 + (hsh(i, 61) * (gx1 - gx0) as f32) as i32, gy0 + (hsh(i, 62) * (gy1 - gy0) as f32) as i32); let c = if (t * 0.7 + i as f64 * 0.37).fract() < 0.15 { WHITE } else { hx(0x9aa8d8) }; self.cv.set(x * k, y * k, c); } }
                for x in [gx0 - 1, gx0 + (gx1 - gx0) / 3, gx0 + (gx1 - gx0) * 2 / 3, gx1] { self.r(x, gy0 - 1, x + 1, gy1 + 1, BRASS[1]); } self.r(gx0 - 1, gy0 - 1, gx1 + 1, gy0, BRASS[2]); self.r(gx0 - 1, gy1, gx1 + 1, gy1 + 1, BRASS[1]);
                self.globe(x1 as f32 - 17.0, fy as f32 - 16.0, 10.0, on, t); self.r(x1 - 22, fy - 5, x1 - 12, fy, WOOD[1]); self.r(x1 - 18, fy - 8, x1 - 16, fy - 5, BRASS[1]);
                let dx = x1 - 17; self.r(dx - 1, fy - h + 6, dx, fy - 26, STEEL[2]);
                self.ell(dx as f32, (fy - h + 3) as f32, 9.0, 6.0, &|nx, ny, _, _, _| if ny < -0.1 { None } else { Some(if nx < -0.2 { hx(0xd8dee4) } else { hx(0x9aa6b2) }) });
                if o.lit > 0.0 { for j in 0..3 { let a = (t * 1.5 - j as f64 * 0.3).rem_euclid(1.0) as f32; let r = 3.0 + a * 10.0; for q in -5..=5 { let g = -1.57 + q as f32 * 0.13; self.cv.pa((dx as f32 + g.cos() * r) * k as f32, ((fy - h + 3) as f32 + g.sin() * r) * k as f32, hx(0x8ad8f0), (1.0 - a) * 0.8 * o.lit); } } }
            }
            R::Meet => {
                let (bx0, bx1) = (x0 + w * 24 / 100, x1 - w * 24 / 100);
                let lo = if h < 32 { 9 } else { 15 }; self.board(bx0, fy - h + 8, bx1, fy - lo);
                // the board: one gold bar a subagent at the table
                let mut x = bx0 + 4; for (_, n, u) in &o.subs { for i in 0..*n as i32 { let hh = ([5, 8, 6, 7][i as usize % 4] as f32 * u) as i32; if x + 5 > bx1 { break; } self.r(x, fy - lo - 1 - hh, x + 5, fy - lo - 1, GOLD[2]); self.r(x, fy - lo - 1 - hh, x + 1, fy - lo - 1, GOLD[3]); x += 8; } x += 3; }
                // coats and a plant
                self.r(x0 + 4, fy - h + 11, x0 + w * 20 / 100, fy - h + 12, WOOD[3]); for (i, c) in [hx(0x5a4a7a), hx(0x3a6a5a)].into_iter().enumerate() { let x = x0 + 6 + i as i32 * 8; self.r(x, fy - h + 12, x + 5, fy - h + 20, c); self.r(x + 2, fy - h + 11, x + 3, fy - h + 13, BRASS[2]); }
                self.r(x1 - w * 20 / 100, fy - h + 14, x1 - 4, fy - h + 15, WOOD[3]); self.pot(x1 - 12, fy - h + 14, 1);
            }
            R::Shop => {
                self.r(x0 + 4, fy - h + 7, x1 - 4, fy - 18, hx(0x3a3226)); let mut y = fy - h + 9; while y < fy - 19 { let mut x = x0 + 6; while x < x1 - 6 { self.r(x, y, x + 1, y + 1, hx(0x2a241a)); x += 4; } y += 3; }
                let mut x = x0 + 8; let mut i = 0; while x < x1 - 12 { let y = fy - h + 9; match i % 5 { 0 => { self.r(x, y, x + 2, y + 10, WOOD[3]); self.r(x - 2, y, x + 4, y + 3, STEEL[2]); } 1 => { self.ell(x as f32 + 2.0, y as f32 + 5.0, 4.0, 4.0, &|_, _, d, _, _| if d > 0.6 { Some(BRASS[2]) } else { None }); } 2 => { for j in 0..9 { self.r(x + j / 3, y + j, x + j / 3 + 2, y + j + 1, STEEL[3]); } } 3 => { mini_flask(&mut self.cv, k, (((x + 2) * k) as f32, ((y + 5) * k) as f32), hx(0x7ad46a)); self.r(x, y + 8, x + 5, y + 9, WOOD[3]); } _ => { self.r(x, y, x + 5, y + 2, STEEL[2]); self.r(x + 2, y, x + 3, y + 9, STEEL[2]); } } x += 11; i += 1; }
                for p in sp { self.stool(p.0, p.1 + 6); }
            }
            R::Lounge => {
                self.fairy_on(x0 + 2, x1 - 2, fy - h + 4, o.lit);
                // a bar at the back: kettle, cups, books
                let (a, b) = (x0 + 24, x1 - 24); self.r(a, fy - 16, b, fy - 2, WOOD[1]); self.r(a - 1, fy - 17, b + 1, fy - 15, WOOD[3]); let mut x = a + 2; while x < b - 7 { self.r(x, fy - 13, x + 7, fy - 4, WOOD[2]); self.r(x + 5, fy - 10, x + 6, fy - 8, BRASS[2]); x += 10; }
                self.ell(x0 as f32 + 11.0, fy as f32 - h as f32 + 20.5, 5.0, 4.0, &|nx, ny, _, _, _| Some(if nx + ny < -0.4 { hx(0xd87a6a) } else { hx(0xa84a3e) })); self.r(x0 + 15, fy - h + 18, x0 + 18, fy - h + 19, hx(0xa84a3e)); self.r(x0 + 10, fy - h + 15, x0 + 12, fy - h + 17, INK); self.r(x0 + 4, fy - h + 24, x0 + 20, fy - h + 25, WOOD[3]); self.puffa(x0 + 17, fy - h + 18, 0.3, o.lit);
                let ax = cx; let (ay0, ay1) = (fy - h + 9, fy - 19); if ay1 - ay0 > 4 { self.r(ax - 17, ay0 - 1, ax + 18, ay1 + 1, WOOD[1]); self.r(ax - 16, ay0, ax + 17, ay1, hx(0x1e5a6a)); self.r(ax - 16, ay0, ax + 17, ay0 + 1, hx(0x7ac8d8)); for i in 0..5 { let x = ax - 14 + i * 7; self.r(x, ay1 - 2 - i % 2 * 2, x + 1, ay1, hx(0x3a8a4a)); }
                    for i in 0..2 { let u = (self.t * 0.10 + i as f64 * 0.5).fract(); let fx = if u < 0.5 { u * 2.0 } else { 2.0 - u * 2.0 }; let x = ax - 13 + (fx * 24.0) as i32; let yy = ay0 + 2 + i * 3; self.r(x, yy, x + 3, yy + 2, hx(0xf0a040)); self.r(if u < 0.5 { x - 1 } else { x + 3 }, yy, if u < 0.5 { x } else { x + 4 }, yy + 2, hx(0xd87a30)); } }
                self.ell(x1 as f32 - 11.0, (fy - h + 15) as f32, 7.0, 7.0, &|nx, ny, d, _, _| Some(if d > 0.85 { INK } else if d < 0.18 { hx(0xe05040) } else if ((ny.atan2(nx) * 3.2).sin() > 0.0) ^ (d > 0.55) { hx(0xe8dcc0) } else { hx(0x3a6a4a) }));
            }
            R::Dorm if o.crown => for p in sp { // a hammock's far edge, hung from the bough above
                for s in [-1, 1] { for j in 0..14 { let u = j as f32 / 14.0; self.r(p.0 + s * (13 - (u * 1.0) as i32), p.1 - 22 + j, p.0 + s * 13 + 1, p.1 - 21 + j, hx(0xc8a878)); } }
                let c = HAM[(p.0 / 26) as usize % 3]; for x in -13..=13i32 { let y = p.1 - 8 + (4.0 * (1.0 - (x as f32 / 13.0).powi(2))) as i32; self.r(p.0 + x, y - 1, p.0 + x + 1, y + 2, mix(c.0, INK, 0.3)); }
            },
            R::Dorm => {
                let mx = cx; let nt = self.night; self.ell(mx as f32, (fy - h + 13) as f32, 9.0, 9.0, &|nx, ny, d, _, _| Some(if d > 0.86 { WOOD[3] } else if nx.abs() < 0.07 || ny.abs() < 0.07 { WOOD[2] } else if nt && self_night(nx, ny) { hx(0xf0ecd0) } else if nt { hx(0x1a2850) } else { hx(0x8cc4e8) }));
                for i in 0..5 { let x = x0 + 8 + i * (w - 16) / 4; let l = 3 + (i * 7) % 5; self.r(x, fy - h + 3, x + 1, fy - h + 3 + l, hx(0x5a5a70)); let c = [hx(0xe8dc90), hx(0xb0b8f0)][i as usize % 2]; self.r(x - 1, fy - h + 4 + l, x + 2, fy - h + 5 + l, c); self.r(x, fy - h + 3 + l, x + 1, fy - h + 6 + l, c); }
                // quilts on a rail, a shelf of slippers
                for (i, c) in [hx(0x5468b0), hx(0x96587e), hx(0x489a7c)].into_iter().enumerate() { let x = x0 + 8 + i as i32 * 8; self.r(x, fy - 14, x + 6, fy - 5, c); self.r(x, fy - 14, x + 6, fy - 13, mix(c, WHITE, 0.25)); } self.r(x0 + 6, fy - 15, x0 + 32, fy - 14, WOOD[3]);
                for p in sp { self.r(p.0 - hw, p.1 - 18, p.0 + hw + 1, p.1, WOOD[1]); self.r(p.0 - hw, p.1 - 18, p.0 + hw + 1, p.1 - 17, WOOD[3]); self.r(p.0 - hw + 2, p.1 - 15, p.0 + hw - 1, p.1 - 6, WOOD[2]); self.r(p.0 - hw + 3, p.1 - 10, p.0 + hw - 2, p.1 - 4, hx(0xe8e4d8)); self.r(p.0 - hw + 3, p.1 - 10, p.0 + hw - 2, p.1 - 9, WHITE); }
            }
            R::Front => {
                let bx = x1 - 7; let by = fy - h + 12; let l = o.lit; let wait = l > 0.5;
                // pigeonholes, a clock and a coat of keys: dressing
                let (a, b) = (x0 + 4, x0 + w * 24 / 100); self.r(a, fy - h + 9, b, fy - 10, WOOD[1]); self.r(a, fy - h + 9, b, fy - h + 10, WOOD[3]); let mut y = fy - h + 11; while y < fy - 13 { let mut x = a + 2; while x < b - 4 { self.r(x, y, x + 4, y + 4, hx(0x1a1410)); if hsh(x, y) > 0.45 { self.r(x + 1, y + 1, x + 3, y + 4, hx(0xd8ccb0)); } x += 6; } y += 6; }
                let kx = x1 - w * 24 / 100; if kx < bx - 14 { self.r(kx - 2, fy - h + 10, kx + 9, fy - 14, WOOD[2]); for i in 0..3 { for j in 0..2 { self.r(kx + i * 4 - 1, fy - h + 12 + j * 5, kx + i * 4, fy - h + 15 + j * 5, BRASS[3]); } } }
                self.r(bx - 4, by + 6, bx + 5, by + 9, BRASS[1]); self.r(bx - 1, by + 9, bx + 2, fy, BRASS[0]);
                self.ell(bx as f32 + 0.5, by as f32 + 2.0, 5.0, 6.0, &|nx, ny, d, _, _| { let c = if d < 0.5 { hx(0xfff0c0) } else if nx + ny < 0.0 { hx(0xffc04a) } else { AMBER }; let z = if d > 0.8 { hx(0x5a4a2a) } else { hx(0x3a3222) }; Some(mix(z, c, l)) });
                if l > 0.0 { let p = 0.5 + 0.5 * (self.t * 3.0).sin() as f32; self.glow(bx as f32, by as f32 + 2.0, 36.0, AMBER, (0.16 + 0.14 * p) * l); self.glow(bx as f32, by as f32 + 2.0, 16.0, hx(0xffd080), 0.2 * l); }
                let (sx0, sx1) = (cx - 13, cx + 13); let bg = mix(hx(0x26221a), hx(0x8a4c08), l); let rim = mix(hx(0x4a4030), AMBER, l);
                let yc = (fy - h + 10 + 3) / 4 * 4; self.r(sx0, yc - 3, sx1, yc + 7, bg); for y in [yc - 3, yc + 6] { self.r(sx0, y, sx1, y + 1, rim); } for x in [sx0, sx1 - 1] { self.r(x, yc - 3, x + 1, yc + 7, rim); }
                self.tp((cx - 9) / 2 * 2, yc, if o.spots.iter().any(|&s| s >= sp.len()) || self.walk.iter().any(|w| w.0 > cx as f32 - 34.0 && w.0 < cx as f32 + 24.0 && w.1 > yc as f32 && w.1 - 32.0 < yc as f32 + 4.0) { "" } else if wait { "NEEDS YOU" } else { " nobody  " }, if wait { hx(0xffe0a0) } else { DIM_T }, 0.0);
            }
            R::Out => {}
        }
    }
    fn fairy_on(&mut self, x0: i32, x1: i32, y: i32, l: f32) { let mut i = 0; let mut x = x0; while x < x1 { let u = (x - x0) as f32 / (x1 - x0) as f32; let yy = y + ((u * 9.42).sin().abs() * 3.0) as i32; self.r(x, yy, x + 1, yy + 1, hx(0x2c3630)); if i % 6 == 3 { let c = [hx(0xffd68a), hx(0xF09AB0), hx(0x8ad8f0), hx(0xb0e07a)][(i / 6) as usize % 4]; let cc = mix(hx(0x3a3a3c), c, 0.15 + 0.85 * l); self.r(x, yy + 1, x + 2, yy + 3, cc); self.glow(x as f32, yy as f32 + 2.0, 4.0, c, 0.18 * l); } x += 1; i += 1; } }
    /// front pass: what stands before the agents
    fn furn_front(&mut self, r: R, x0: i32, x1: i32, fy: i32, h: i32, o: &Occ, sp: &[(i32, i32)]) {
        let t = o.rt; let k = self.k; let hw = hwf(sp); let w = x1 - x0;
        match r {
            R::Study => for (i, p) in sp.iter().enumerate() { self.armchair_front(p.0, p.1 + 4, CHAIR[(i + 1) / 2 % 2]); },
            R::Press => for (i, p) in sp.iter().enumerate() { let (x, f) = (p.0, p.1 + 8); let on = o.g(i) > 0.5;
                self.r(x - hw, f - 9, x + hw + 1, f - 7, WOOD[3]); self.r(x - hw, f - 7, x + hw + 1, f - 6, WOOD[1]); for a in [x - hw + 1, x + hw - 2] { self.r(a, f - 6, a + 2, f, WOOD[1]); }
                self.r(x - 7, f - 12, x + 8, f - 9, hx(0x2e3a44)); self.r(x - 7, f - 12, x + 8, f - 11, STEEL[2]); self.r(x - 8, f - 13, x + 9, f - 12, INK); let car = if on { ((self.t * 4.0) as i32 % 6) - 3 } else { 0 }; self.r(x - 5 + car, f - 16, x + 6 + car, f - 13, hx(0xf0e8d4)); self.r(x - 3 + car, f - 15, x + 1 + car + (hsh(1, (t * 2.0) as i32) * 4.0) as i32, f - 14, hx(0x9a8a66)); for j in 0..4 { self.r(x - 5 + j * 3, f - 11, x - 4 + j * 3, f - 10, GOLD[2]); }
                if hw > 13 { for j in 0..3 { self.r(x + 10, f - 10 - j, x + 15, f - 9 - j, if j % 2 == 0 { hx(0xf0e8d4) } else { hx(0xd0c6aa) }); } } },
            R::Engine => for (i, p) in sp.iter().enumerate() { if i == 2 { continue; } let a = 0.4 + (((t * 1.6).sin() as f32 * 0.5 - 0.3) - 0.4) * o.g(i); let lx = p.0 as f32 + 13.0; self.r(lx as i32 - 3, fy - 4, lx as i32 + 4, fy - 1, STEEL[1]); for j in 0..12 { let (x, y) = (lx + a * j as f32, fy as f32 - 4.0 - j as f32); self.r(x as i32, y as i32, x as i32 + 2, y as i32 + 1, STEEL[3]); if j == 11 { self.ell(x + 1.0, y, 2.2, 2.2, &|nx, ny, _, _, _| Some(if nx + ny < 0.0 { hx(0xe86a50) } else { hx(0xa83a2c) })); } } },
            R::Web => for (i, p) in sp.iter().enumerate() { let (x, f) = (p.0, p.1 + 2); let on = o.g(i) > 0.5; self.r(x - hw + 1, f - 9, x + hw, f, hx(0x2a3440)); self.r(x - hw + 1, f - 10, x + hw, f - 8, STEEL[2]); self.r(x - hw + 1, f - 10, x + hw, f - 9, STEEL[3]); for j in 0..3 { let c = if on && ((self.t * 2.0) as i32 + j) % 3 != 0 { [hx(0x8ad8f0), hx(0x7ad46a), hx(0xffd68a)][j as usize] } else { hx(0x1a222a) }; self.r(x - 9 + j * 7, f - 6, x - 5 + j * 7, f - 3, c); } },
            R::Meet => { let (a, b) = (sp[0].0 + 15, sp[sp.len() - 1].0.max(sp[0].0 + 60) - if sp.len() > 1 { 15 } else { 0 }); let seats = ((b - a) / 11).max(1); let mut used = 0;
                for (s, n, u) in &o.subs { for i in 0..*n as i32 { if used >= seats { break; } let seat = if *s == 0 { i } else { seats - 1 - i }; used += 1; let x = a + 5 + seat * (b - a - 10) / (seats - 1).max(1); let up = ((self.t * 1.5 + (seat as f64) * 0.6).sin() > 0.75) as i32; let drop = ((1.0 - u) * 11.0) as i32; let (cx0, cy0) = (x, fy - 7 + drop); self.intern(cx0, cy0, Kind::Marigold, up == 1); } }
                self.r(a - 2, fy - 8, b + 2, fy - 6, WOOD[3]); self.r(a - 2, fy - 6, b + 2, fy - 4, WOOD[1]); self.r(a - 1, fy - 4, b + 1, fy, hx(0x2a1c10)); for x in [a + 1, b - 4] { self.r(x, fy - 4, x + 3, fy, WOOD[0]); } }
            R::Shop => for (i, p) in sp.iter().enumerate() { let (x, f) = (p.0, p.1 + 6); let g = o.g(i);
                self.r(x - hw, f - 9, x + hw + 1, f - 7, STEEL[2]); self.r(x - hw, f - 9, x + hw + 1, f - 8, STEEL[3]); self.r(x - hw + 1, f - 7, x + hw, f - 1, STEEL[0]); self.r(x - 2, f - 6, x + hw - 2, f - 3, STEEL[1]); self.r(x + 3, f - 5, x + 7, f - 4, BRASS[2]); if g > 0.5 { self.r(x + hw - 2, f - 5, x + hw - 1, f - 4, hx(0x7adf6a)); }
                let lv = 0.15 + 0.6 * (0.5 - 0.5 * (t * 0.35 + i as f64).cos() as f32); cylinder(&mut self.cv, k, ((x + hw - 6) * k, (f - 9) * k, 4 * k, 9 * k), lv, g > 0.5, None, 1.0);
                for q in 0..3 { self.r(x + hw - 7 + q, f - 21 + q, x + hw - 1 - q, f - 20 + q, STEEL[3]); } },
            R::Lounge => { if sp.len() < 2 { return; } let (a, b) = (sp[0].0 + 12, sp[1].0 - 12); let mid = (a + b) / 2;
                self.r(a, fy - 9, b, fy - 7, hx(0x2f8a62)); self.r(a, fy - 9, b, fy - 8, hx(0x6ac89c)); self.r(a, fy - 9, a + 1, fy - 8, WHITE); self.r(b - 1, fy - 9, b, fy - 8, WHITE); self.r(a, fy - 7, b, fy - 6, hx(0x1c5a40)); self.r(mid, fy - 13, mid + 1, fy - 8, WHITE); for j in 0..2 { self.r(mid - 1, fy - 12 + j * 2, mid + 2, fy - 11 + j * 2, hx(0xd8d8d8)); } for x in [a + 3, b - 5] { self.r(x, fy - 6, x + 2, fy, WOOD[1]); }
                // paddles lie on the table until someone takes them; the ball follows whoever plays
                let (g0, g1) = (o.g(0), o.g(1)); for (g, x) in [(g0, a + 3), (g1, b - 7)] { if g < 0.05 { self.r(x, fy - 10, x + 4, fy - 9, hx(0xe05a48)); } }
                let u = (self.t * 0.9).fract() as f32; let u = if u < 0.5 { u * 2.0 } else { 2.0 - u * 2.0 };
                let pts = [(mid as f32 + 4.0, fy as f32 - 10.0, (1.0 - g0) * (1.0 - g1)), (a as f32, fy as f32 - 11.0 - (self.t as f32 * 3.0).sin().abs() * 9.0, g0 * (1.0 - g1)), (b as f32, fy as f32 - 11.0 - (self.t as f32 * 3.0).sin().abs() * 9.0, g1 * (1.0 - g0)), (lerp(a as f32, b as f32, u), fy as f32 - 10.0 - ((u * 6.28).sin().abs()) * 9.0, g0 * g1)];
                let (bx, by) = (pts.iter().map(|p| p.0 * p.2).sum::<f32>(), pts.iter().map(|p| p.1 * p.2).sum::<f32>()); self.ell(bx, by, 1.6, 1.6, &|_, _, _, _, _| Some(WHITE)); }
            R::Dorm if o.crown => for (i, p) in sp.iter().enumerate() { let g = o.g(i); let c = HAM[(p.0 / 26) as usize % 3]; let br = if g > 0.9 { ((self.t * 1.3 + i as f64).sin() > 0.3) as i32 } else { 0 };
                for x in -13..=13i32 { let y = p.1 - 8 + ((4.0 + 4.0 * g) * (1.0 - (x as f32 / 13.0).powi(2))) as i32; let th = (2.0 + 3.0 * g) as i32 + br; self.r(p.0 + x, y - th + 1, p.0 + x + 1, y + 2, if (x + 13) % 6 < 2 { c.1 } else { c.0 }); self.r(p.0 + x, y + 1, p.0 + x + 1, y + 2, mix(c.0, INK, 0.35)); } },
            R::Dorm => for (i, p) in sp.iter().enumerate() { let g = o.g(i); let c = [[hx(0x3a4a86), hx(0x5468b0)], [hx(0x6a3a5a), hx(0x96587e)], [hx(0x2f6a56), hx(0x489a7c)], [hx(0x7a5a2a), hx(0xa8803e)]][i % 4];
                let b = if g > 0.5 { 2 + ((self.t * 1.4 + i as f64).sin() > 0.3) as i32 } else { 0 }; self.r(p.0 - hw, p.1 - 5 - b, p.0 + hw + 1, p.1, c[0]); self.r(p.0 - hw, p.1 - 5 - b, p.0 + hw + 1, p.1 - 4 - b, c[1]); for j in 0..3 { self.r(p.0 - 10 + j * 8, p.1 - 3, p.0 - 7 + j * 8, p.1 - 1, c[1]); } for x in [p.0 - hw - 1, p.0 + hw] { self.r(x, p.1 - 8, x + 2, p.1, WOOD[3]); } },
            R::Front => { let l = o.lit; let (a, b) = (sp[0].0 - 13, sp[sp.len() - 1].0 + 14); self.r(a, fy - 9, b, fy, WOOD[1]); self.r(a - 1, fy - 10, b + 1, fy - 8, WOOD[3]); let mut x = a + 2; while x < b - 7 { self.r(x, fy - 7, x + 8, fy - 2, WOOD[2]); x += 11; } self.r(a, fy - 1, b, fy, mix(WOOD[0], AMBER, l)); self.r(a, fy - 8, b, fy - 7, mix(WOOD[1], AMBER, l));
                for q in sp.windows(2) { let bx = (q[0].0 + q[1].0) / 2; self.ell(bx as f32, fy as f32 - 10.0, 3.0, 2.8, &|nx, ny, _, _, _| if ny > 0.0 { None } else { Some(if nx < -0.2 { BRASS[3] } else { BRASS[2] }) }); } let _ = w; }
            R::Out => {}
        }
    }
    /// an agent: walking, or doing what its room is for. `up`: how far its feet are above the label's row
    fn agent(&mut self, q: &Ses, a: &At, label: bool) {
        if a.st == St::Out { return; }
        let k = self.k; let kf = k as f32; let kind = kind_of(q.agent); let t = self.t + q.phase as f64 * 3.0;
        let (x, mut y) = ((a.x * kf).round() as i32, (a.y * kf).round() as i32);
        let g = a.grip;
        match a.st {
            St::Walk | St::Hold => {
                let f = if a.st == St::Hold { 0 } else { (((a.x + if a.dir == 0 { a.y } else { 0.0 }) / if a.k == Ek::Walk { 7.75 } else { 5.0 }).floor() as i64).rem_euclid(4) };
                let mut pz = STAND;
                if a.st == St::Hold { pz.gaze = a.dir as i8; } else { match a.k {
                    Ek::Walk => { let d = a.dir as i8; pz.gaze = d * 2; pz.fl = if f == 1 { (d, 2) } else if f == 3 { (-d, 0) } else { (0, 0) }; pz.fr = if f == 3 { (d, 2) } else if f == 1 { (-d, 0) } else { (0, 0) }; pz.la = 120 + [0, 25, 0, -25][f as usize]; pz.ra = 60 + [0, 25, 0, -25][f as usize]; if f % 2 == 1 { y -= k; } }
                    Ek::Climb => { pz.la = if f < 2 { 230 } else { 205 }; pz.ra = if f < 2 { -25 } else { -50 }; pz.fl = (0, if f < 2 { 2 } else { 0 }); pz.fr = (0, if f < 2 { 0 } else { 2 }); }
                    Ek::Pole => { pz.la = 150; pz.ra = -75; pz.fl = (1, 2); pz.fr = (-1, 1); }
                    Ek::Zip => { pz.la = 235; pz.ra = -55; pz.fl = (-1, 1); pz.fr = (-1, 2); pz.gaze = a.dir as i8 * 2; } } }
                let d = actor(kind, pz, k);
                if a.st == St::Walk && a.k == Ek::Zip { // the trolley: a wheel on the rope, straps to the hands
                    let (wx, wy) = (x as f32, y as f32 - ZIP_H as f32 * kf);
                    for h in [d.hand, d.lhand] { let (hx2, hy) = ((x + h.0) as f32, (y + h.1) as f32); let n = 14 * k; for i in 0..=n { let u = i as f32 / n as f32; for o in 0..k { self.cv.set((lerp(wx, hx2, u)) as i32 + o, lerp(wy + 2.0 * kf, hy, u) as i32, hx(0x3a2a1c)); } } }
                    d.spr.blit_at(&mut self.cv, x, y, None, 1.0);
                    self.trolley(wx / kf, wy / kf, a.x);
                } else { d.spr.blit_at(&mut self.cv, x, y, None, 1.0); }
                self.bubble(q, a, x, y + d.head, 1.0);
            }
            St::Pour => {
                let u = a.pour; let lift = (u / 0.2).min((1.0 - u) / 0.15).clamp(0.0, 1.0); let right = a.dir >= 0;
                let ang = lerp(40.0, -50.0, lift) as i16 / 5 * 5; let pz = if right { Pz { ra: ang, la: 130, gaze: 1, ..STAND } } else { Pz { la: 180 - ang, ra: 50, gaze: -1, ..STAND } };
                let d = actor(kind, pz, k); d.spr.blit_at(&mut self.cv, x, y, None, 1.0); let h = if right { d.hand } else { d.lhand };
                let (hx2, hy) = (x + h.0, y + h.1); mini_flask(&mut self.cv, 2 * k, (hx2 as f32, hy as f32 - 2.0 * kf), GOLD[2]);
                let dirf = if right { 1.0 } else { -1.0 };
                if u > 0.2 && u < 0.85 { for j in 0..6 { let v = ((self.t * 2.0 + j as f64 / 6.0).fract()) as f32; let (px, py) = (hx2 as f32 + dirf * (3.0 + v * 4.0) * kf, hy as f32 + (v * v * 11.0 - 2.0) * kf); for yy in 0..2 * k { for xx in 0..2 * k { self.cv.set(px as i32 + xx, py as i32 + yy, GOLD[1 + (j % 3) as usize]); } } } }
            }
            St::Out => {}
            St::Parked => {
                let beat = (t * 4.0).floor() as i64; let ac = a.dac; let wait_here = a.act == Act::Wait && a.room != R::Front && a.go != R::Front;
                let mut pz = match a.room {
                    _ if wait_here => Pz { ra: if beat.rem_euclid(8) < 4 { -95 } else { -75 }, la: 130, ..STAND },
                    R::Study if ac == Ac::Think => Pz { ra: -75, la: 125, gaze: [0, 1, 1, 0][(t * 0.4) as usize % 4], ..STAND },
                    R::Study => Pz { ra: 95, la: 85, ..STAND },
                    R::Press => { let b = beat.rem_euclid(6) < 4; Pz { ra: if b && beat % 2 == 0 { 95 } else { 75 }, la: if b && beat % 2 == 1 { 85 } else { 105 }, ..STAND } }
                    R::Engine if a.spot == 2 => Pz { ra: if beat.rem_euclid(6) < 3 { 30 } else { 70 }, la: if beat.rem_euclid(6) < 3 { 100 } else { 60 }, gaze: -1, ..STAND },
                    R::Engine => Pz { ra: ((t * 1.6).sin() * 20.0) as i16 / 10 * 10 - 10, la: 130, gaze: 1, ..STAND },
                    R::Web => Pz { ra: if (t * 0.8) as i64 % 3 == 0 { -40 } else { 75 }, la: 105, gaze: -1 + (t * 0.5) as i8 % 3, ..STAND },
                    R::Meet if a.spot == 1 => Pz { la: if (t * 0.7) as i64 % 2 == 0 { 215 } else { 190 }, ra: 50, gaze: -1, ..STAND },
                    R::Meet => Pz { ra: if (t * 0.7) as i64 % 2 == 0 { -35 } else { -10 }, la: 130, gaze: 1, ..STAND },
                    R::Shop => { let u = (t * 0.45).fract(); Pz { ra: if u < 0.6 { -40 } else { 30 }, la: 130, gaze: 1, ..STAND } }
                    R::Front => Pz { ra: if beat.rem_euclid(8) < 4 { -95 } else { -75 }, la: 130, ..STAND },
                    R::Dorm => Pz { shut: g > 0.6, sit: true, la: 130, ra: 50, ..STAND },
                    R::Lounge => match a.spot { 0 => Pz { ra: if (self.t * 0.9).fract() < 0.12 || (self.t * 0.9).fract() > 0.9 { -30 } else { 20 }, gaze: 1, ..STAND }, 1 => { let u = (self.t * 0.9 + 0.5).fract(); Pz { la: if u < 0.12 || u > 0.9 { 210 } else { 160 }, gaze: -1, ..STAND } } 2 => Pz { la: 220, ra: -40, ..STAND }, _ => Pz { ra: if (t * 0.3).fract() < 0.2 { -50 } else { 10 }, ..STAND } },
                    R::Out => STAND,
                };
                if g < 0.35 && a.room != R::Dorm { pz = STAND; }
                // a round number: whoever is working hops twice
                if self.mile >= 0.0 && self.mile < 2.0 && a.act == Act::Work { let u = self.mile / 1.0; y -= ((u * std::f32::consts::PI).sin().abs() * 4.0 * kf) as i32; pz.la = 235; pz.ra = -55; }
                let d = actor(kind, pz, k); let (hd, rh, lh) = (d.head, d.hand, d.lhand);
                if a.room == R::Dorm { y -= (2.0 * g) as i32 * k; }
                d.spr.blit_at(&mut self.cv, x, y, None, 1.0);
                let (xs, ys) = (x / k, y / k);
                // a prop travels from where it rests to the hand, and back
                let mv = |from: (f32, f32), to: (f32, f32)| (lerp(from.0, to.0, g), lerp(from.1, to.1, g));
                match a.room {
                    _ if wait_here => { let (hx2, hy) = (x + rh.0 - 3 * k, y + rh.1 - 14 * k); self.glow((hx2 / k) as f32 + 3.0, (hy / k) as f32 + 4.0, 14.0, AMBER, 0.34); card(&mut self.cv, 2 * k, (hx2, hy), AMBER); }
                    R::Study if ac != Ac::Think => { let (bx, by) = mv((xs as f32 + 13.0, ys as f32 - 10.0), (xs as f32, ys as f32 - 10.0)); let (bx, by) = (bx as i32, by as i32); let o = (8.0 * g) as i32;
                        if o < 3 { self.r(bx - 3, by, bx + 4, by + 5, hx(0x7a3a32)); } else { self.r(bx - o, by + 1, bx + o + 1, by + 9, hx(0x7a3a32)); self.r(bx - o + 1, by, bx, by + 8, hx(0xf0e8d4)); self.r(bx + 1, by, bx + o, by + 8, hx(0xe4dac0)); if o > 6 { for j in 0..3 { self.r(bx - 6, by + 2 + j * 2, bx - 2, by + 3 + j * 2, hx(0xb0a080)); self.r(bx + 2, by + 2 + j * 2, bx + 6, by + 3 + j * 2, hx(0xb0a080)); } if (t * 0.5).fract() < 0.12 { self.r(bx, by - 3, bx + 4, by + 5, WHITE); } } } }
                    R::Study => { for (i, r) in [(0, 1.0f32), (1, 1.5)] { if g > 0.4 + i as f32 * 0.3 { self.ell(xs as f32 + 9.0 + i as f32 * 3.0, (y + hd) as f32 / kf + 4.0 - i as f32 * 4.0, r, r, &|_, _, _, _, _| Some(hx(0xdfe6ff))); } } }
                    R::Meet => { let (h, s) = if a.spot == 1 { (lh, -1) } else { (rh, 1) }; let (hx2, hy) = ((x + h.0) / k, (y + h.1) / k); for q in 0..(12.0 * g) as i32 { self.r(hx2 + s * q, hy - q * 2 / 3, hx2 + s * q + 1, hy - q * 2 / 3 + 1, WOOD[3]); } }
                    R::Engine if a.spot == 2 => { let (hx2, hy) = ((x + lh.0) / k, (y + lh.1) / k); for q in 0..(9.0 * g) as i32 { self.r(hx2 + q / 3, hy + q - 3, hx2 + q / 3 + 1, hy + q - 2, WOOD[3]); } }
                    R::Shop => { let u = (t * 0.45).fract() as f32; let (hx2, hy) = mv(((x + 8 * k) as f32, (y - 5 * k) as f32), ((x + rh.0) as f32, (y + rh.1) as f32)); mini_flask(&mut self.cv, 2 * k, (hx2, hy), GOLD[2]); if g > 0.95 && u > 0.2 && u < 0.55 { for j in 0..3 { let v = (u * 8.0 + j as f32 / 3.0).fract(); for yy in 0..k { for xx in 0..k { self.cv.set(hx2 as i32 + 3 * k + xx, hy as i32 + (v * 10.0) as i32 * k + yy, GOLD[2]); } } } } }
                    R::Front => { let (hx2, hy) = mv(if a.act == Act::Wait { ((x + 11 * k) as f32, (y + hd) as f32) } else { ((x + 4 * k) as f32, (y - 12 * k) as f32) }, ((x + rh.0 - 3 * k) as f32, (y + rh.1 - 14 * k) as f32)); let (hx2, hy) = (hx2 as i32, hy as i32); if g > 0.9 { self.r((hx2 + 3 * k) / k, hy / k + 6, (hx2 + 3 * k) / k + 1, hy / k + 14, WOOD[3]); } let p = 0.5 + 0.5 * (self.t * 3.0).sin() as f32; self.glow((hx2 / k) as f32 + 3.0, (hy / k) as f32 + 4.0, 12.0, AMBER, (0.22 + 0.2 * p) * g); card(&mut self.cv, 2 * k, (hx2, hy), AMBER); }
                    R::Dorm => { for j in 0..2 { let u = ((t * 0.35) + j as f64 * 0.5).fract() as f32; let (zx, zy) = ((x + 8 * k) as f32 + u * 6.0 * kf, (y + hd) as f32 + 4.0 - u * 10.0 * kf); let c = hx(0xdfe6ff); for (ox, oy) in [(0, 0), (1, 0), (2, 0), (1, 1), (0, 2), (1, 2), (2, 2)] { for yy in 0..k { for xx in 0..k { self.cv.pa(zx + (ox * k + xx) as f32, zy + (oy * k + yy) as f32, c, (1.0 - u) * 0.9 * g); } } } } }
                    R::Lounge => match a.spot {
                        0 | 1 => { let h = if a.spot == 0 { rh } else { lh }; let rest = if a.spot == 0 { xs as f32 + 17.0 } else { xs as f32 - 17.0 }; let (px, py) = mv((rest, ys as f32 - 10.0), ((x + h.0) as f32 / kf, (y + h.1) as f32 / kf - 2.0)); if g > 0.05 { self.ell(px, py, 2.6, 1.0 + 2.4 * g, &|nx, ny, _, _, _| Some(if nx + ny < 0.0 { hx(0xe05a48) } else { hx(0xa83a30) })); } }
                        2 => { for (j, c) in [hx(0xe06a8a), hx(0x7ad46a), hx(0x6aa0e8)].into_iter().enumerate() { let u = (t / 1.6 + j as f64 / 3.0).rem_euclid(1.0); let fx = (x + rh.0) as f64 + (lh.0 - rh.0) as f64 * u; let fy2 = (y + lh.1) as f64 - (u * std::f64::consts::PI).sin() * 13.0 * k as f64; let rest = ((x + (j as i32 - 1) * 5 * k) as f32, (y - 10 * k) as f32); let p = (lerp(rest.0, fx as f32, g), lerp(rest.1, fy2 as f32, g)); if g > 0.02 { mini_flask(&mut self.cv, 2 * k, p, c); } } }
                        _ => { let (hx2, hy) = mv((xs as f32 + 6.0, ys as f32 - 8.0), ((x + rh.0) as f32 / kf, (y + rh.1) as f32 / kf)); let (hx2, hy) = (hx2 as i32, hy as i32); self.r(hx2 - 1, hy - 4, hx2 + 4, hy + 1, hx(0xe8e0d0)); self.r(hx2 + 4, hy - 3, hx2 + 5, hy - 1, hx(0xe8e0d0)); self.puffa(hx2, hy - 5, 0.1, g); } },
                    _ => {}
                }
                if a.act == Act::Work { self.bubble(q, a, x, y + hd, (a.since / 0.3).min(1.0) as f32); }
                else if a.act == Act::Wait && !wait_here && a.room != R::Front { self.bubble(q, a, x, y + hd, (a.since / 0.3).min(1.0) as f32); }
            }
        }
        if !label { return; }
        let up = if a.st == St::Parked { match a.room { R::Press => 8, R::Shop => 6, R::Study => 4, R::Web | R::Front => 2, _ => 0 } } else { 0 };
        let (lx, ly) = (a.x as i32 - 7, (a.y as i32 + up + 3) / 4 * 4); let c = mix(accent(q.agent), WHITE, 0.25);
        let txt = format!("◆{}", q.id); let wn = if a.act == Act::Wait { 2 } else { 0 };
        let (lx, ly) = if a.st == St::Parked && a.room == R::Dorm && self.crown_names { (a.x as i32 - 6, 32) } else { (lx, ly) };
        let txt = if a.st == St::Parked && a.room == R::Dorm && self.crown_names { q.id.to_string() } else { txt };
        let pill = if txt.len() == 6 { 0.82 } else { 0.5 }; if !self.clash_n(lx, ly, txt.chars().count() as i32 + wn) { self.tp(lx, ly, &txt, c, pill); if wn > 0 { self.tp(lx + 2 * txt.chars().count() as i32, ly, " !", AMBER, 0.5); } }
        else if wn > 0 && !self.clash_n(lx, ly, 7) { self.tp(lx, ly, &txt, AMBER, 0.5); }
    }
    fn trolley(&mut self, x: f32, y: f32, spin: f32) { self.r(x as i32 - 3, y as i32 + 1, x as i32 + 4, y as i32 + 3, BRASS[1]); for dx in [-3.0f32, 3.0] { self.ell(x + dx, y - 0.5, 2.4, 2.4, &|nx, ny, d, _, _| Some(if d > 0.75 { INK } else if (nx * (spin * 0.5).cos() + ny * (spin * 0.5).sin()).abs() < 0.25 { BRASS[3] } else { BRASS[2] })); } }
    fn clash_n(&self, x: i32, y: i32, n: i32) -> bool { let (cx, cy) = (x.div_euclid(2), y.div_euclid(4) + self.top); cx < 0 || cx + n > self.cols || cy >= self.top + self.rows || self.tx.iter().any(|t| t.y == cy && t.x < cx + n + 1 && t.x + t.s.chars().count() as i32 + 1 > cx) }
    fn clash(&self, x: i32, y: i32) -> bool { let (cx, cy) = (x / 2, y / 4 + self.top); self.tx.iter().any(|t| t.y == cy && t.x < cx + 8 && t.x + t.s.chars().count() as i32 > cx) }
    /// the bubble over a head: what it is doing this second (a drop where the agent does not say)
    fn bubble(&mut self, q: &Ses, a: &At, x: i32, yh: i32, gr: f32) {
        let k = self.k; let (bx, by) = (x / k + 9, yh / k - 1 + if self.low { 6 } else { 0 }); let left = false; let bx = bx.min(self.w() - 12);
        if a.act == Act::Wait { self.glow(bx as f32 + 5.0, by as f32 + 4.0, 13.0, AMBER, 0.3); }
        let c = if a.act == Act::Wait { AMBER } else { hx(0xe8ece4) };
        if a.act.idle() || a.act == Act::Nap || a.act == Act::Empty { return; }
        if gr < 0.95 { let n = (gr * 4.0) as i32; self.r(bx - 1, by + 8 - 2 * n, bx + 1 + 2 * n, by + 9, INK); self.r(bx, by + 9 - 2 * n, bx + 2 * n, by + 8, c); return; }
        self.r(bx, by - 1, bx + 10, by + 9, INK); self.r(bx - 1, by, bx + 11, by + 8, INK); self.r(bx, by, bx + 10, by + 8, c); if left { self.r(bx + 8, by + 8, bx + 10, by + 9, c); self.r(bx + 9, by + 9, bx + 11, by + 10, c); } else { self.r(bx, by + 8, bx + 2, by + 9, c); self.r(bx - 1, by + 9, bx + 1, by + 10, c); }
        let d = hx(0x24302a); let (u, v) = (bx + 1, by + 1);
        if a.act == Act::Wait { self.r(u + 3, v, u + 5, v + 4, hx(0x3a2408)); self.r(u + 3, v + 5, u + 5, v + 6, hx(0x3a2408)); return; }
        match a.ac {
            Ac::Think => { let n = (self.t * 2.0) as i32 % 4; for j in 0..3 { self.r(u + j * 3, v + 3, u + j * 3 + 2, v + 5, if j < n { d } else { hx(0xb0b8b0) }); } }
            Ac::Read => { self.r(u, v + 1, u + 4, v + 6, hx(0x3a6aa0)); self.r(u + 4, v + 1, u + 8, v + 6, hx(0x2a4a78)); self.r(u + 1, v + 2, u + 3, v + 5, WHITE); self.r(u + 5, v + 2, u + 7, v + 5, WHITE); }
            Ac::Write => { for j in 0..6 { self.r(u + 1 + j, v + 5 - j, u + 3 + j, v + 6 - j, if j < 1 { d } else { hx(0xd08a2a) }); } }
            Ac::Run => { self.ell(u as f32 + 4.0, v as f32 + 3.0, 3.6, 3.6, &|nx, ny, dd, _, _| if dd < 0.35 { None } else if dd > 0.72 && ((ny.atan2(nx)) * 3.0).sin() < 0.0 { None } else { Some(hx(0x6a4a2a)) }); }
            Ac::Web => { self.ell(u as f32 + 4.0, v as f32 + 3.0, 3.6, 3.6, &|nx, ny, dd, _, _| Some(if dd > 0.8 || nx.abs() < 0.15 || ny.abs() < 0.15 { hx(0x2a5a9a) } else { hx(0x9ad0f0) })); }
            Ac::Deleg => { for j in 0..3 { self.r(u + j * 3, v + 4, u + j * 3 + 2, v + 6, hx(0x4a8a3a)); self.r(u + j * 3, v + 2 - j % 2, u + j * 3 + 1, v + 4, hx(0x7aba4a)); } }
            Ac::None => { self.ell(u as f32 + 4.0, v as f32 + 3.6, 2.6, 2.4, &|nx, _, _, _, _| Some(if nx < 0.0 { GOLD[2] } else { GOLD[1] })); self.r(u + 3, v, u + 5, v + 2, GOLD[1]); }
        }
    }
    fn lily(&mut self, x: i32, y: i32) { self.ell(x as f32, y as f32 + 1.0, 12.0, 2.6, &|nx, ny, d, _, _| if nx > 0.2 && ny.abs() < 0.15 { None } else { Some(if d > 0.8 { hx(0x2f6a36) } else if nx + ny < 0.0 { hx(0x6ab05a) } else { hx(0x4a8a44) }) }); }
    /// a session's home slot: its vial, its context dial, its plate; piped to the flask
    fn slot(&mut self, x: i32, yb: i32, vh: i32, q: Option<&Ses>, on: bool) {
        let k = self.k;
        self.r(x, yb, x + 15, yb + 1, BRASS[1]);
        let Some(q) = q else { cylinder(&mut self.cv, k, ((x + 1) * k, yb * k, 5 * k, vh * k), 0.0, false, None, 0.7); return };
        cylinder(&mut self.cv, k, ((x + 1) * k, yb * k, 5 * k, vh * k), q.fill, on, Some(accent(q.agent)), 1.0);
        if let Some(f) = q.ctx { lab::gauge::gauge(&mut self.cv, k, (((x + 11) * k) as f32, ((yb - 5) * k) as f32, 3.6 * k as f32), f, None, self.t, 1.0); }
        if q.ctx.is_some() { for i in 0..q.comp.min(4) as i32 { self.r(x + 8 + i * 2, yb - 1, x + 9 + i * 2, yb, BRASS[3]); } }
        if let Some(f) = q.ctx { lab::gauge::clouds(&mut self.cv, k, (((x + 11) * k) as f32, ((yb - 11) * k) as f32), f, self.t + q.phase as f64 * 10.0, 0.8); }
        self.tp(x, yb + 1, q.id, mix(accent(q.agent), WHITE, 0.3), 0.55);
    }
}
fn self_night(nx: f32, ny: f32) -> bool { (nx + 0.2).hypot(ny + 0.1) < 0.42 }
trait Idle { fn idle(&self) -> bool; }
impl Idle for Act { fn idle(&self) -> bool { matches!(self, Act::Juggle | Act::Plane | Act::Cube) } }
