// ---------------------------------------------------------------- round 3: the Great Pine (F) and the Courtyard (G), at three sizes
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lw { F, G }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sz { Full, Small, Tall }
#[derive(Clone)]
struct Rm { r: R, name: &'static str, x0: i32, x1: i32, fy: i32, ff: i32, h: i32, spots: Vec<(i32, i32)>, front: usize }
#[derive(Clone)]
struct Lay { l: Lw, z: Sz, cols: i32, rows: i32, rooms: Vec<Rm>, w: World }
fn up_of(r: R) -> i32 { match r { R::Study => 4, R::Press => 8, R::Shop => 6, R::Web | R::Front => 2, _ => 0 } }
/// a room: `xs` front spots and `bs` back spots as offsets from its left wall
fn rmk(r: R, name: &'static str, x0: i32, x1: i32, fy: i32, ff: i32, h: i32, xs: &[i32], bs: &[(i32, i32)]) -> Rm {
    let mut spots: Vec<(i32, i32)> = xs.iter().map(|x| (x0 + x, ff - up_of(r))).collect(); let front = spots.len();
    spots.extend(bs.iter().map(|b| (x0 + b.0, ff - b.1))); Rm { r, name, x0, x1, fy, ff, h, spots, front }
}
fn merge(z: Sz, r: R) -> R { match (z, r) { (Sz::Full, r) => r, (_, R::Study) => R::Press, (Sz::Small, R::Web) => R::Engine, (Sz::Small, R::Meet) => R::Shop, (Sz::Tall, R::Web | R::Meet | R::Engine) => R::Shop, (_, r) => r } }
fn lay(l: Lw, z: Sz) -> Lay {
    let bk = |a: i32| vec![(a, 8), (a + 33, 8)];
    match (l, z) {
        (Lw::F, Sz::Full) => {
            let mut w = World::new(29.0); let f = [44, 88, 132, 176];
            let m = |r, n, x0: i32, y: i32, xs: &[i32], bs: &[(i32, i32)]| rmk(r, n, x0, x0 + 96, y, y, 36, xs, bs);
            let mut dorm = rmk(R::Dorm, "DORM · napping", 148, 226, 32, 30, 32, &[12, 39, 66], &[]); dorm.spots.iter_mut().for_each(|p| p.1 = 30);
            let rooms = vec![m(R::Study, "STUDY · think, read", 2, 44, &[16, 48, 80], &[]), m(R::Web, "OBSERVATORY · web", 302, 44, &[16, 47, 78], &[]), m(R::Press, "PRESS ROOM · writing", 2, 88, &[17, 49, 81], &bk(33)), m(R::Meet, "MEETING · delegating", 302, 88, &[14, 84], &[]), m(R::Front, "FRONT DESK · waiting", 2, 132, &[17, 47, 77], &[(32, 9), (62, 9)]), m(R::Lounge, "LOUNGE · idle", 302, 132, &[12, 84, 34, 62], &[]), m(R::Shop, "WORKSHOP · working", 2, 176, &[17, 49, 81], &bk(33)), m(R::Engine, "ENGINE ROOM · running", 302, 176, &[44, 74, 17], &[]), dorm];
            let mut lad = [[0; 4]; 2]; let mut pol = [[0; 4]; 2];
            for s in 0..2 { for i in 0..4 { lad[s][i] = w.node([108, 292][s], f[i]); pol[s][i] = w.node([134, 266][s], f[i]); w.link(lad[s][i], pol[s][i], Ek::Walk); } for i in 0..3 { w.one(lad[s][i + 1], lad[s][i], Ek::Climb); w.one(pol[s][i], pol[s][i + 1], Ek::Pole); } }
            let pl = w.node(160, 132); let pr = w.node(240, 132); w.link(pol[0][2], pl, Ek::Walk); w.link(pl, pr, Ek::Walk); w.link(pr, pol[1][2], Ek::Walk); w.pours = vec![pl, pr];
            w.one(pol[1][0], pol[0][1], Ek::Zip);
            for q in &rooms { if q.r == R::Dorm { let a = w.node(134, 34); w.link(pol[0][0], a, Ek::Climb); w.room(q.r, a, 34, &q.spots); continue; } let i = f.iter().position(|&y| y == q.fy).unwrap(); w.room(q.r, lad[(q.x0 > 200) as usize][i], q.fy, &q.spots); }
            w.gate = w.off(-20, 132); let first = (0..w.n.len()).filter(|&i| w.n[i].1 == 132.0 && w.nk[i] == Nk::Track).min_by(|&a, &b| w.n[a].0.total_cmp(&w.n[b].0)).unwrap(); let g = w.gate; w.link(g, first, Ek::Walk);
            Lay { l, z, cols: 200, rows: 45, rooms, w }
        }
        (Lw::G, Sz::Full) => {
            let mut w = World::new(25.5); let mut rooms = vec![];
            for (i, (r, n)) in [(R::Study, "STUDY · think, read"), (R::Press, "PRESS ROOM · writing"), (R::Web, "OBSERVATORY · web"), (R::Engine, "ENGINE ROOM · running")].into_iter().enumerate() { let x = 2 + i as i32 * 99; rooms.push(rmk(r, n, x, x + 97, 32, 48, 30, if r == R::Engine { &[42, 64, 17] } else { &[16, 42, 68] }, &[])); }
            for (i, (r, n)) in [(R::Lounge, "LOUNGE · idle"), (R::Meet, "MEETING · delegating"), (R::Shop, "WORKSHOP · working")].into_iter().enumerate() { let x = 2 + i as i32 * 133; let mut q = rmk(r, n, x, x + 131, 160, 174, 26, match r { R::Lounge => &[14, 84, 36, 62], R::Meet => &[16, 86], _ => &[18, 52, 86] }, &[]); if r == R::Lounge { for s in 2..4 { q.spots[s].1 = 170; } } rooms.push(q); }
            rooms.push(rmk(R::Dorm, "DORM · napping", 312, 398, 100, 118, 28, &[15, 44, 73], &[])); rooms.push(rmk(R::Front, "FRONT DESK · waiting", 2, 88, 100, 119, 28, &[15, 43, 71], &[(29, 10), (57, 10)]));
            let c = [w.node(104, 68), w.node(104, 103), w.node(104, 134), w.node(296, 68), w.node(296, 103), w.node(296, 134)]; for (a, b) in [(0, 1), (1, 2), (3, 4), (4, 5)] { w.link(c[a], c[b], Ek::Walk); }
            let (mut tops, mut bots) = (vec![(104, c[0]), (296, c[3])], vec![(104, c[2]), (296, c[5])]);
            for q in &rooms { match q.r { R::Dorm => w.room(q.r, c[4], 103, &q.spots), R::Front => w.room(q.r, c[1], 103, &q.spots),
                _ if q.fy < 60 => { let x = q.x0 + 85; let a = w.node(x, 68); let d = w.node(x, 54); w.link(a, d, Ek::Walk); w.room(q.r, d, 41, &q.spots); tops.push((x, a)); }
                _ => { let x = q.x1 - 14; let a = w.node(x, 134); let d = w.node(x, 150); w.link(a, d, Ek::Walk); w.room(q.r, d, 165, &q.spots); bots.push((x, a)); } } }
            w.gate = w.off(-20, 134); let g = w.gate; bots.push((-20, g));
            let (pl, pr) = (w.node(172, 134), w.node(228, 134)); w.pours = vec![pl, pr]; bots.push((172, pl)); bots.push((228, pr));
            for v in [&mut tops, &mut bots] { v.sort(); for p in v.windows(2) { if p[0].0 == p[1].0 { w.link(p[0].1, p[1].1, Ek::Walk); } else { w.link(p[0].1, p[1].1, Ek::Walk); } } }
            Lay { l, z, cols: 200, rows: 45, rooms, w }
        }
        (_, Sz::Small) => {
            let g = l == Lw::G; let mut w = World::new(if g { 25.5 } else { 29.0 });
            let fy = |i: i32| if g { 25 + 40 * i } else { [38, 78, 118][i as usize] }; let ff = |i: i32| if g { 38 + 40 * i } else { fy(i) }; let h = if g { 24 } else { 32 };
            let m = |r, n, x0: i32, i: i32, xs: &[i32], bs: &[(i32, i32)]| rmk(r, n, x0, x0 + 74, fy(i), ff(i), h, xs, bs);
            let rooms = vec![m(R::Press, "STUDY & PRESS", 0, 0, &[13, 37, 61], &[]), m(R::Engine, "ENGINE & WEB", 166, 0, &[37, 61, 14], &[]), m(R::Front, "FRONT DESK · waiting", 0, 1, &[14, 37, 60], &[(25, 9), (49, 9)]), m(R::Lounge, "LOUNGE · idle", 166, 1, &[12, 62, 28, 46], &[]), m(R::Shop, "WORKSHOP & MEETING", 0, 2, &[13, 37, 61], &[(25, 7), (49, 7)]), m(R::Dorm, "DORM · napping", 166, 2, &[14, 37, 60], &[])];
            let mut n = [[0; 3]; 2]; for s in 0..2 { for i in 0..3 { n[s][i] = w.node([88, 152][s], ff(i as i32) - if g { 6 } else { 0 }); } for i in 0..2 { w.link(n[s][i], n[s][i + 1], if g { Ek::Walk } else { Ek::Climb }); } }
            let (cl, cr) = (n[0][1], n[1][1]); if !g { w.link(cl, cr, Ek::Walk); } w.pours = vec![cl, cr]; if g { let (a, b) = (n[0][0], n[1][0]); w.link(a, b, Ek::Walk); }
            for q in &rooms { let i = (0..3).find(|&i| fy(i) == q.fy).unwrap() as usize; let lane = if g { q.ff - 6 } else { q.fy }; w.room(q.r, n[(q.x0 > 100) as usize][i], lane, &q.spots); }
            let yl = if g { ff(1) - 6 } else { 78 }; w.gate = w.off(-20, yl); let first = (0..w.n.len()).filter(|&i| w.n[i].1 as i32 == yl && w.nk[i] == Nk::Track).min_by(|&a, &b| w.n[a].0.total_cmp(&w.n[b].0)).unwrap(); let gt = w.gate; w.link(gt, first, Ek::Walk);
            Lay { l, z, cols: 120, rows: 30, rooms, w }
        }
        (_, Sz::Tall) => {
            let g = l == Lw::G; let mut w = World::new(if g { 25.5 } else { 29.0 });
            let fy = |i: i32| if g { 23 + 36 * i } else { 34 + 36 * i }; let ff = |i: i32| if g { 34 + 36 * i } else { fy(i) }; let h = if g { 22 } else { 31 };
            let m = |r, n, x0: i32, x1: i32, i: i32, xs: &[i32], bs: &[(i32, i32)]| rmk(r, n, x0, x1, fy(i), ff(i), h, xs, bs);
            let rooms = vec![m(R::Press, "STUDY & PRESS · think, read, write", 0, 92, 0, &[15, 45, 75], &[(30, 7), (60, 7)]), m(R::Shop, "WORKSHOP · run, web, meet, work", 0, 92, 1, &[15, 45, 75], &[(30, 7), (60, 7)]), m(R::Dorm, "DORM · nap", 64, 92, 2, &[14], &[]), m(R::Front, "FRONT DESK · waiting", 0, 92, 3, &[16, 45, 74], &[(30, 9), (60, 9)]), m(R::Lounge, "LOUNGE · idle", 0, 92, 4, &[13, 79, 34, 58], &[])];
            let n: Vec<usize> = (0..5).map(|i| w.node(106, ff(i) - if g { 6 } else { 0 })).collect(); for p in n.windows(2) { w.link(p[0], p[1], if g { Ek::Walk } else { Ek::Climb }); }
            w.pours = vec![];
            for q in &rooms { let i = (0..5).find(|&i| fy(i) == q.fy).unwrap() as usize; w.room(q.r, n[i], if g { q.ff - 6 } else { q.fy }, &q.spots); }
            let y = ff(3) - if g { 6 } else { 0 }; w.gate = w.off(140, y); let gt = w.gate; w.link(gt, n[3], Ek::Walk);
            Lay { l, z, cols: 60, rows: 45, rooms, w }
        }
    }
}

fn wall_of(r: R) -> ([Rgb; 3], i32) { match r { R::Study => ([hx(0x2a3a30), hx(0x233228), hx(0x1c2820)], 1), R::Press => ([hx(0x3a2c22), hx(0x30251d), hx(0x271e18)], 2), R::Engine => ([hx(0x3a2420), hx(0x301e1b), hx(0x261816)], 2), R::Web => ([hx(0x202a44), hx(0x1a2238), hx(0x151b2e)], 1), R::Meet => ([hx(0x3a3424), hx(0x302b1e), hx(0x262218)], 1), R::Shop => ([hx(0x1f3436), hx(0x1a2b2d), hx(0x152324)], 0), R::Lounge => ([hx(0x42283a), hx(0x372131), hx(0x2c1a27)], 1), R::Dorm => ([hx(0x2a2648), hx(0x221f3c), hx(0x1b1930)], 1), _ => ([hx(0x382e20), hx(0x2e261b), hx(0x251e16)], 2) } }
fn roof_of(r: R) -> [Rgb; 3] { match r { R::Study | R::Meet => [hx(0x7a5a2c), hx(0xa8803e), hx(0xc8a05a)], R::Web | R::Engine => [hx(0x2c4a6a), hx(0x3c6a94), hx(0x6a9ac0)], R::Press => [hx(0x8a3a32), hx(0xb85a48), hx(0xd88068)], R::Lounge => [hx(0x5a3a78), hx(0x7a54a0), hx(0xa07ac8)], _ => [hx(0x3a6a3a), hx(0x549050), hx(0x7ab46a)] } }
impl Sc {
    fn hut(&mut self, q: &Rm, trunk: i32) {
        let (t, _) = wall_of(q.r); self.room(q.x0, q.fy - q.h, q.x1, q.fy, t, 1); let roof = roof_of(q.r); let y0 = q.fy - q.h;
        for j in 0..7 { let ins = if j < 2 { 10 - j * 4 } else { 2 - j.min(4) }; self.r(q.x0 + ins - 3, y0 - 5 + j, q.x1 - ins + 3, y0 - 4 + j, if j == 0 { roof[2] } else if j < 5 { roof[1] } else { roof[0] }); }
        let mut x = q.x0 - 3; while x < q.x1 + 3 { self.r(x, y0 + 2, x + 2, y0 + 4, roof[0]); self.r(x + 1, y0 - 2, x + 2, y0 + 1, roof[0]); x += 5; }
        self.deck(q.x0 - 4, q.x1 + 4, q.fy); let _ = trunk;
    }
    fn deck(&mut self, a: i32, b: i32, y: i32) { self.r(a, y, b, y + 1, WOOD[3]); self.r(a, y + 1, b, y + 3, WOOD[2]); self.r(a, y + 3, b, y + 4, WOOD[0]); let mut x = a + 3; while x < b { self.r(x, y + 1, x + 1, y + 3, WOOD[1]); x += 9; } }
    fn burrow(&mut self, q: &Rm) {
        let (t, _) = wall_of(q.r); let k = self.k;
        for y in (q.fy - q.h) * k..q.fy * k { for x in q.x0 * k..q.x1 * k { let (u, v) = (((x as f32 / k as f32 - q.x0 as f32) / (q.x1 - q.x0) as f32) * 2.0 - 1.0, (q.fy as f32 - y as f32 / k as f32) / q.h as f32); let lim = 1.0 - (u.abs().powi(8)) * 0.6 + 0.015 * (x as f32 / k as f32 * 0.4).sin(); if v < lim { let c = if v > lim - 0.05 { hx(0x1a120c) } else { mix(t[1], hx(0x2c2016), 0.4) }; self.cv.set(x, y, if hsh(x / k, y / k) > 0.94 { mix(c, WHITE, 0.05) } else { c }); } } }
        self.r(q.x0 - 2, q.fy, q.x1 + 2, q.fy + 1, hx(0x7a5a38)); self.r(q.x0 - 2, q.fy + 1, q.x1 + 2, q.fy + 4, hx(0x4a3624));
    }
    fn ladder(&mut self, x: i32, y0: i32, y1: i32) { for y in y0..y1 { self.r(x - 8, y, x - 6, y + 1, WOOD[2]); self.r(x + 6, y, x + 8, y + 1, WOOD[1]); if y % 5 == 0 { self.r(x - 8, y, x + 8, y + 1, WOOD[3]); } } }
    fn pole(&mut self, x: i32, y0: i32, y1: i32) { self.r(x - 1, y0, x + 2, y1, BRASS[2]); self.r(x - 1, y0, x, y1, BRASS[3]); self.r(x + 1, y0, x + 2, y1, BRASS[0]); self.r(x - 3, y0, x + 4, y0 + 2, BRASS[1]); }
    fn soil(&mut self, y0: i32) {
        let k = self.k; let (w, h) = (self.w(), self.h());
        for y in y0 * k..h * k { for x in 0..w * k { let g = hsh(x / (2 * k), y / (2 * k)); let v = y as f32 / k as f32 - y0 as f32; let mut c = if v < 14.0 { hx(0x46311f) } else if v < 30.0 { hx(0x38281b) } else { hx(0x2e2118) }; if g > 0.97 { c = mix(c, hx(0x8a7a60), 0.3) } else if g < 0.05 { c = mix(c, INK, 0.35) } self.cv.set(x, y, c); } }
        for x in 0..w * k { let hh = (hsh(x / k, 5) * 3.0) as i32 * k; let (a, b) = if self.night { (hx(0x2f5a3a), hx(0x21422e)) } else { (hx(0x7ab84a), hx(0x4f8a34)) }; for y in y0 * k - hh..(y0 + 2) * k { self.cv.set(x, y, if y < y0 * k { a } else { b }); } }
    }
    fn hills(&mut self, y0: i32) { let k = self.k; for x in 0..self.cv.w { let xs = x as f32 / k as f32; let h = 16.0 + 6.0 * (xs * 0.021).sin() + 3.0 * (xs * 0.06).sin(); let c = if self.night { hx(0x14243e) } else { hx(0x86b89a) }; for y in ((y0 as f32 - h) * k as f32) as i32..y0 * k { self.cv.set(x, y, c); } } }
    fn trunk(&mut self, cx: f32, y0: i32, y1: i32, w0: f32, w1: f32) {
        let k = self.k; let kf = k as f32; let bark = [hx(0x3a2818), hx(0x56391f), hx(0x74502e), hx(0x94693f)];
        for y in y0 * k..y1 * k { let v = (y - y0 * k) as f32 / ((y1 - y0) * k) as f32; let hw = (w0 + (w1 - w0) * v + if v > 0.86 { (v - 0.86) * 60.0 } else { 0.0 }) * kf; for x in (cx * kf - hw) as i32..(cx * kf + hw) as i32 { let u = (x as f32 - cx * kf) / hw; let g = ((x as f32 * 0.45 / kf + (y as f32 / kf * 0.12).sin() * 2.0).sin() > 0.6) as i32; let c = if u < -0.7 { bark[3] } else if u < 0.1 { bark[2] } else if u < 0.7 { bark[1] } else { bark[0] }; self.cv.set(x, y, if g == 1 { mix(c, INK, 0.25) } else { c }); } }
    }
    fn crown(&mut self, cx: f32, tiers: &[(f32, f32, f32)]) {
        let k = self.k; let kf = k as f32; let (n1, n2, n3) = if self.night { (hx(0x12301f), hx(0x1b4229), hx(0x285a36)) } else { (hx(0x1f5a30), hx(0x2f7a3e), hx(0x52a054)) };
        for &(cy, hw, hh) in tiers { for x in ((cx - hw) * kf) as i32..((cx + hw) * kf) as i32 { let u = (x as f32 / kf - cx) / hw; let edge = cy + (5.0 * ((x as f32 / kf * 0.42).sin().abs()) + 6.0) * (1.0 - u * u); let top = cy - hh * (1.0 - u.abs()).powf(0.8); for y in (top * kf) as i32..(edge * kf) as i32 { let d = edge - y as f32 / kf; let g = hsh(x / k, y / k); let c = if d < 2.5 { n1 } else if (y as f32 / kf - top) < 2.5 { n3 } else if g > 0.8 { n3 } else if g < 0.2 { n1 } else { n2 }; self.cv.set(x, y, c); } } }
    }
    /// the rope of the zip line from a to b (the trolley's axle path)
    fn rope(&mut self, a: (f32, f32), b: (f32, f32)) {
        let k = self.k; let kf = k as f32; let n = ((b.0 - a.0).abs() * kf) as i32;
        for pass in 0..2 { for i in 0..=n { let u = i as f32 / n as f32; let (x, y) = ((lerp(a.0, b.0, u) * kf) as i32, (lerp(a.1, b.1, u) * kf) as i32); if pass == 0 { for o in -k..=3 * k - 1 { self.cv.set(x, y + o, INK); } } else { let tw = (i / (2 * k)) % 3; for o in 0..2 * k { self.cv.set(x, y + o, if tw == 0 { hx(0xc89a5a) } else if o < k { hx(0xfff0c8) } else { hx(0xe8d0a0) }); } } } }
        // flags: decoration, they show the slope
        for j in 1..6 { let u = j as f32 / 6.0; let (x, y) = (lerp(a.0, b.0, u) as i32, lerp(a.1, b.1, u) as i32); let c = [hx(0xe86a50), hx(0xf0c04a), hx(0x6ab0e0)][j as usize % 3]; for q in 0..6 { self.r(x - 3 + q / 2, y + 2 + q, x + 4 - q / 2, y + 3 + q, if q == 0 { mix(c, WHITE, 0.3) } else { c }); } }
    }
    fn post(&mut self, x: i32, y0: i32, y1: i32) { self.r(x - 2, y0, x + 2, y1, WOOD[2]); self.r(x - 2, y0, x - 1, y1, WOOD[3]); self.r(x + 1, y0, x + 2, y1, WOOD[0]); }
    fn wheel(&mut self, x: f32, y: f32, r: f32) { self.ell(x, y, r, r, &|nx, ny, d, _, _| Some(if d > 0.82 { INK } else if d > 0.55 { if nx + ny < 0.0 { BRASS[3] } else { BRASS[2] } } else if d < 0.2 { BRASS[0] } else { BRASS[1] })); }
    fn lantern(&mut self, x: i32, y: i32, on: f32, c: Rgb) { self.r(x, y - 3, x + 1, y, hx(0x20262a)); self.r(x - 2, y, x + 3, y + 1, BRASS[1]); self.r(x - 2, y + 1, x + 3, y + 6, mix(hx(0x2a2a26), c, on)); self.r(x - 1, y + 2, x + 1, y + 4, mix(hx(0x3a3a34), WHITE, on * 0.8)); self.r(x - 2, y + 6, x + 3, y + 7, BRASS[1]); if on > 0.0 { self.glow(x as f32 + 0.5, y as f32 + 3.0, 9.0, c, 0.2 * on); } }
    /// the plaque with today's numbers: nothing ever passes in front of it
    fn plaque(&mut self, cx: i32, y: i32, d: &Day) { let n = d.today.chars().count() as i32 + 6; let w = n.max(d.value.chars().count() as i32) + 2; let x0 = (cx - w) / 2 * 2; let x0 = x0 + (cx - (x0 + w)) / 2 * 2; let (a, b) = (x0 - 1, x0 + 2 * w + 1); let a = cx - w - 1; let b2 = cx + w + 1; let _ = b;
        self.r(a, y - 1, b2, y + 9, BRASS[1]); self.r(a, y - 1, b2, y, BRASS[3]); self.r(a + 1, y, b2 - 1, y + 8, hx(0x1a1610));
        let tx = (cx - n + 1).div_euclid(2) * 2; self.tb(tx, y, &format!("{} today", d.today), TXT, 0.0); let vn = d.value.chars().count() as i32; self.tb((cx - vn + 1).div_euclid(2) * 2, y + 4, &d.value, hx(0xffe0a0), 0.0); }
    /// one lantern a half million tokens today
    fn mile_lamps(&mut self, d: &Day, pts: &[(i32, i32)]) { let m = d.tok / 0.5; for (i, p) in pts.iter().enumerate() { let on = (m - i as f32).clamp(0.0, 1.0); let on = if on >= 1.0 { 1.0 } else { 0.0 }; self.lantern(p.0, p.1, on, hx(0xffc04a)); } }
    /// the milestone: a ring of light and gold leaves from the flask's neck
    fn party(&mut self, cx: f32, ny: f32, r: f32) { let m = self.mile; if !(0.0..4.0).contains(&m) { return; } let k = self.k as f32; let a = (1.0 - m / 2.0).max(0.0);
        self.glow(cx, ny + 30.0, r + m * 14.0, hx(0xffe9a8), 0.35 * a);
        for j in 0..34 { let (a1, v) = (hsh(j, 201) * 2.4 - 1.2 - 1.57, 26.0 + hsh(j, 202) * 26.0); let d = hsh(j, 203) * 0.9; let t = m - d; if t < 0.0 || t > 2.6 { continue; } let (x, y) = (cx + a1.cos() * v * t * 0.8 + (t * 5.0 + j as f32).sin() * 1.5, ny + a1.sin() * v * t + 13.0 * t * t); let c = [GOLD[2], GOLD[3], hx(0xb0e07a), PETAL][j as usize % 4]; let al = (2.6 - t).min(1.0); let w = if ((t * 6.0) as i32 + j) % 2 == 0 { 2.0 } else { 1.2 }; for yy in 0..(1.6 * k) as i32 { for xx in 0..(w * k) as i32 { self.cv.pa(x * k + xx as f32, y * k + yy as f32, c, al); } } } }
}
#[derive(Clone)]
struct Day { today: String, tok: f32, value: String, f: f32, line: Vec<(String, Rgb)>, line2: Vec<(String, Rgb)>, short: Vec<(String, Rgb)>, note: &'static str }
fn day_full() -> Day { Day { today: "2.2M".into(), tok: 2.2, value: "≈$14.75".into(), f: 0.62, line: vec![("2.2M".into(), TXT), (" work tokens · ".into(), DIM_T), ("24M".into(), TXT), (" total · ".into(), DIM_T), ("≈$14.75".into(), HONEY_T), (" value · ".into(), DIM_T), ("412".into(), SEC), (" responses · ".into(), DIM_T), ("cache ".into(), DIM_T), ("93.8%".into(), MINT), (" reused, saved ".into(), DIM_T), ("≈$71".into(), MINT)], line2: vec![("116%".into(), TXT), (" of yesterday · ".into(), DIM_T), ("118%".into(), HONEY_T), (" of your usual · ".into(), DIM_T), ("19th".into(), SEC), (" best of 133 days · ".into(), DIM_T), ("✿ 41".into(), PETAL), (" in a row".into(), DIM_T)], short: vec![("2.2M".into(), TXT), (" · ".into(), DIM_T), ("≈$14.75".into(), HONEY_T), (" · cache ".into(), DIM_T), ("93.8%".into(), MINT), (" · ".into(), DIM_T), ("116%".into(), TXT), (" of yesterday".into(), DIM_T)], note: "" } }
fn day_one() -> Day { Day { today: "519k".into(), tok: 0.52, value: "≈$5.44".into(), f: 0.16, line: vec![("519k".into(), TXT), (" work tokens · ".into(), DIM_T), ("6.1M".into(), TXT), (" total · ".into(), DIM_T), ("≈$5.44".into(), HONEY_T), (" value · ".into(), DIM_T), ("96".into(), SEC), (" responses · ".into(), DIM_T), ("cache ".into(), DIM_T), ("91.2%".into(), MINT), (" reused, saved ".into(), DIM_T), ("≈$18".into(), MINT)], line2: vec![("27%".into(), TXT), (" of yesterday · ".into(), DIM_T), ("28%".into(), HONEY_T), (" of your usual · ".into(), DIM_T), ("✿ 41".into(), PETAL), (" in a row".into(), DIM_T)], short: vec![("519k".into(), TXT), (" · ".into(), DIM_T), ("≈$5.44".into(), HONEY_T), (" · cache ".into(), DIM_T), ("91.2%".into(), MINT), (" · ".into(), DIM_T), ("27%".into(), TXT), (" of yesterday".into(), DIM_T)], note: "" } }

/// the home slots, numbered as in the strip
fn slots_f(s: &mut Sc, l: &[Ses]) { for i in 0..12 { let (c, r) = (i % 6, i / 6); let q = l.get(i as usize); s.slot(152 + c * 16, 156 + r * 20, 12, q, q.map_or(false, |q| q.act == Act::Work)); } }
impl Sc {
    fn arch_flow(&mut self, cx: f32, cy: f32, r: f32, from: f32, pass: i32, flow: bool, f0: f32, f1: f32) {
        // the two roots: up from the manifold and round to the neck; u 0 at the manifold, 1 at the neck
        for dx in [-1.0f32, 1.0] { for q in (f0 * 420.0) as i32..(f1 * 420.0) as i32 { let u = q as f32 / 420.0; let (x, y) = if u < 0.2 { let v = u / 0.2; ((r + 6.0) - 8.6 * v, from - (from - (cy + r * 0.351)) * v) } else { let th = 1.93 * (1.0 - (u - 0.2) / 0.8); (r * th.sin(), cy - r * th.cos()) }; let x = cx + dx * x;
            if pass == 0 { self.ell(x, y, 3.0, 3.0, &|_, _, _, _, _| Some(hx(0x2a1c10))); } else if pass == 1 { self.ell(x, y, 2.3, 2.3, &|nx, ny, _, _, _| Some(if nx + ny < -0.2 { hx(0xa87a4a) } else { hx(0x7a5430) })); } else if flow && ((u as f64 * 110.0 - self.t * 9.0).rem_euclid(12.0)) < 3.0 { self.ell(x, y, 1.1, 1.1, &|_, _, _, _, _| Some(GOLD[2])); } } }
    }
}
fn bg_f(s: &mut Sc, la: &Lay) {
    let k = s.k;
    match la.z {
        Sz::Full => {
            s.sky(134, (284, 12)); if !s.night { s.cloud(30, 24, 0.9, 0.9); s.cloud(262, 70, 0.7, 0.85); s.cloud(128, 62, 0.6, 0.8); } else { s.cloud(126, 66, 0.6, 0.35); }
            s.hills(134); s.soil(132); s.trunk(200.0, 6, 140, 22.0, 44.0);
            s.crown(200.0, &[(40.0, 92.0, 28.0), (26.0, 80.0, 26.0), (12.0, 62.0, 24.0), (-2.0, 46.0, 20.0)]);
            // the hollow in the crown where the hammocks hang, between two boughs
            s.ell(186.0, 19.0, 48.0, 20.0, &|nx, ny, d, x, y| if d > 0.98 - 0.05 * hsh(x / (2 * k), y / (2 * k)) { None } else { Some(if ny < -0.5 { hx(0x0c1c14) } else { hx(0x10251a) }) });
            for (y, h) in [(4, 4), (34, 4)] { s.r(138, y, 238, y + h, hx(0x56391f)); s.r(138, y, 238, y + 1, hx(0x94693f)); s.r(138, y + h - 1, 238, y + h, hx(0x2a1c10)); }
            for x in [142, 176, 232] { s.ell(x as f32, 5.0, 5.0, 3.0, &|nx, ny, _, _, _| Some(if nx + ny < 0.0 { if k > 0 { hx(0x3f8a4a) } else { WHITE } } else { hx(0x24603a) })); }
            s.lantern(234, 11, 0.6, hx(0xb8c8ff));
            for (i, x) in [172, 200].into_iter().enumerate() { s.r(x, 8, x + 1, 13 + i as i32 * 3, hx(0x5a5a70)); let y = 13 + i as i32 * 3; s.r(x - 1, y, x + 2, y + 1, hx(0xe8dc90)); s.r(x, y - 1, x + 1, y + 2, hx(0xe8dc90)); }
            for q in &la.rooms { if q.r == R::Dorm { continue; } if q.fy <= 132 { s.hut(q, 200); if q.fy < 132 { let left = q.x0 < 200; let (a, b) = if left { (q.x1 - 8, 156) } else { (q.x0 + 8, 244) }; for i in 0..80 { let u = i as f32 / 80.0; let x = a as f32 + (b - a) as f32 * u; let y = q.fy as f32 + 4.0 + 20.0 * u; s.r(x as i32, y as i32, x as i32 + 2, y as i32 + 2, WOOD[1]); s.r(x as i32, y as i32, x as i32 + 2, y as i32 + 1, WOOD[2]); } } } else { s.burrow(q); } }
            // shafts below ground, landings above
            for (a, b) in [(96, 150), (250, 304)] { for y in 138 * k..176 * k { for x in a * k..b * k { s.cv.set(x, y, if hsh(x / k, y / k) > 0.96 { hx(0x2c2118) } else { hx(0x1e1610) }); } } s.r(a, 176, b, 177, hx(0x7a5a38)); s.r(a, 177, b, 180, hx(0x4a3624)); }
            for (a, b) in [(96, 150), (250, 304)] { for y in [44, 88, 132] { s.deck(a, b, y); } for y in [44, 88] { let x0 = if a < 200 { b - 2 } else { a }; s.r(x0, y - 13, x0 + 2, y, WOOD[2]); s.r(x0 - 1, y - 14, x0 + 3, y - 13, WOOD[3]); } }
            for x in [108, 292] { s.ladder(x, 30, 176); } for x in [134, 266] { for (a, b) in [(20, 44), (48, 88), (92, 132), (136, 176)] { if a == 20 { s.pole(x, 26, b); } else { s.pole(x, a, b); } } for y in [44, 88, 132] { s.r(x - 5, y, x + 6, y + 4, hx(0x14100c)); s.pole(x, y, y + 4); } }
            // a rope ladder to the hammocks
            for y in 34..44 { if y % 3 == 0 { s.r(138, y, 148, y + 1, hx(0xc8a878)); } } s.r(138, 34, 139, 44, hx(0x8a6a48)); s.r(147, 34, 148, 44, hx(0x8a6a48)); s.r(128, 33, 140, 35, WOOD[2]);
            for (x, y) in [(152, 88), (247, 44), (247, 88)] { s.lantern(x, y - 24, if s.night { 1.0 } else { 0.0 }, hx(0xffd08a)); }
            // the gate
            s.r(0, 100, 2, 132, WOOD[2]);
        }
        Sz::Small => {
            s.sky(80, (130, 10)); s.hills(80); s.soil(78); s.trunk(120.0, 4, 90, 10.0, 22.0);
            s.crown(120.0, &[(26.0, 46.0, 24.0), (14.0, 38.0, 20.0), (2.0, 28.0, 16.0)]);
            for q in &la.rooms { if q.fy <= 78 { s.hut(q, 120); } else { s.burrow(q); } }
            for (a, b) in [(74, 103), (137, 166)] { for y in 82 * k..118 * k { for x in a * k..b * k { s.cv.set(x, y, hx(0x1e1610)); } } s.r(a, 118, b, 119, hx(0x7a5a38)); s.r(a, 119, b, 120, hx(0x4a3624)); for y in [38, 78] { s.deck(a, b, y); } }
            for x in [88, 152] { s.ladder(x, 26, 118); }
        }
        Sz::Tall => {
            s.sky(143, (100, 10)); s.hills(143); s.soil(142); s.trunk(100.0, 4, 152, 14.0, 22.0); s.crown(98.0, &[(26.0, 40.0, 24.0), (10.0, 34.0, 20.0), (0.0, 24.0, 14.0)]);
            for q in &la.rooms { if q.fy <= 142 { s.hut(q, 100); } else { s.burrow(q); } }
            for y in 146 * k..178 * k { for x in 92 * k..120 * k { s.cv.set(x, y, hx(0x1e1610)); } } s.r(90, 178, 120, 179, hx(0x7a5a38)); s.r(90, 179, 120, 180, hx(0x4a3624));
            for y in [34, 70, 106, 142] { s.deck(92, 120, y); } s.ladder(106, 22, 178);
        }
    }
}
fn hall_f_back(s: &mut Sc, la: &Lay, flow: bool) {
    let k = s.k;
    match la.z {
        Sz::Full => {
            // the hollow trunk: a way through behind the flask
            for y in 100 * k..132 * k { for x in 149 * k..251 * k { let u = (x as f32 / k as f32 - 200.0).abs() / 51.0; let lim = 104.0 + if u > 0.9 { (u - 0.9) * 60.0 } else { 0.0 }; if (y as f32 / k as f32) > lim { s.cv.set(x, y, hx(0x1e1610)); } } }
            s.ell(200.0, 100.0, 36.0, 36.0, &|_, ny, d, _, _| Some(if d > 0.93 { if ny < 0.0 { hx(0xb08050) } else { hx(0x2a1c10) } } else { mix(hx(0x2c2016), hx(0x1a120c), (ny + 1.0) / 2.0) }));
            for y in 108 * k..132 * k { for x in 152 * k..248 * k { s.cv.set(x, y, hx(0x1e1610)); } }
            s.glow(200.0, 104.0, 44.0, hx(0xffc860), 0.14);
            s.deck(148, 252, 132);
            for y in 138 * k..180 * k { for x in 150 * k..250 * k { s.cv.set(x, y, hx(0x1e1610)); } }
            for p in 0..3 { s.arch_flow(200.0, 100.0, 41.0, 140.0, p, flow, 0.0, 1.0); }
        }
        Sz::Small => { s.ell(120.0, 60.0, 21.0, 21.0, &|_, ny, d, _, _| Some(if d > 0.92 { hx(0xb08050) } else { mix(hx(0x2c2016), hx(0x1a120c), (ny + 1.0) / 2.0) })); s.r(103, 64, 137, 78, hx(0x1e1610)); s.glow(120.0, 62.0, 26.0, hx(0xffc860), 0.14); s.deck(100, 140, 78); s.r(103, 82, 137, 119, hx(0x1e1610)); s.main_v(119, 82, 90, 1.0); }
        Sz::Tall => { s.r(0, 74, 63, 106, hx(0x241a12)); s.r(0, 74, 63, 76, hx(0x56391f)); s.glow(17.0, 92.0, 20.0, hx(0xffc860), 0.14); s.deck(0, 64, 106); }
    }
}
fn mini_rack(s: &mut Sc, l: &[Ses], x0: i32, y0: i32, cols: i32, pw: i32, vh: i32) { let k = s.k; for i in 0..12i32 { let (c, r) = (i % cols, i / cols); let q = l.get(i as usize); let (x, yb) = (x0 + c * pw, y0 + vh + r * (vh + 3)); cylinder(&mut s.cv, k, (x * k, yb * k, (pw - 2) * k, vh * k), q.map_or(0.0, |q| q.fill), q.map_or(false, |q| q.act == Act::Work), q.map(|q| accent(q.agent)), if q.is_some() { 1.0 } else { 0.6 }); } for r in 0..(12 + cols - 1) / cols { let y = y0 + vh + r * (vh + 3); s.r(x0 - 1, y, x0 + cols * pw - 1, y + 1, BRASS[1]); } }
fn hall_f_front(s: &mut Sc, la: &Lay, l: &[Ses], d: &Day, flow: bool) {
    match la.z {
        Sz::Full => {
            s.flask(200, 131, 27, 8, d.f, flow);
            for (x, m) in [(171, 1), (228, -1)] { for q in 0..4 { s.r(x - 4 + q, 109 + q, x + 5 - q, 110 + q, if q == 0 { BRASS[3] } else { BRASS[2] }); } s.r(x - 1, 113, x + 2, 119, BRASS[1]); s.r(x - 1, 113, x, 119, BRASS[3]); let (a, b) = if m > 0 { (x - 1, x + 11) } else { (x - 9, x + 2) }; s.r(a, 118, b, 121, BRASS[1]); s.r(a, 118, b, 119, BRASS[3]); }
            s.r(184, 130, 216, 132, hx(0x2a2420)); s.r(184, 130, 216, 131, BRASS[2]);
            s.plaque(200, 116, d);
            for p in 0..3 { s.arch_flow(200.0, 100.0, 41.0, 140.0, p, flow, 0.30, 1.0); }
            s.r(194, 57, 206, 60, BRASS[2]); s.r(194, 57, 206, 58, BRASS[3]); s.main_v(199, 60, 66, if flow { 1.0 } else { 0.0 });
            s.mile_lamps(d, &[(158, 76), (168, 62), (181, 52), (219, 52), (232, 62), (242, 76)]);
            s.main_h(152, 248, 138); if flow { s.flow_h(152, 198, 138, 150, 250, -1.0); s.flow_h(202, 248, 138, 150, 250, 1.0); }
            slots_f(s, l);
            s.party(200.0, 64.0, 34.0);
        }
        Sz::Small => { s.flask(120, 77, 16, 6, d.f, flow); s.plaque_small(120, 64, d); mini_rack(s, l, 104, 92, 6, 5, 10); s.main_h(104, 136, 88); s.party(120.0, 40.0, 18.0); }
        Sz::Tall => { s.flask(17, 105, 13, 4, d.f, flow); s.plaque_small(17, 92, d); mini_rack(s, l, 34, 84, 6, 5, 8); s.main_h(30, 64, 79); s.main_v(16, 79, 84, 1.0); s.party(17.0, 84.0, 14.0); }
    }
}
impl Sc { fn plaque_small(&mut self, cx: i32, y: i32, d: &Day) { let n = d.today.chars().count() as i32; let (a, b) = (cx - n - 1, cx + n + 1); self.r(a, y - 1, b, y + 5, BRASS[1]); self.r(a + 1, y, b - 1, y + 4, hx(0x1a1610)); self.tb((cx - n + 1).div_euclid(2) * 2, y, &d.today, TXT, 0.0); } }

fn bg_g(s: &mut Sc, la: &Lay) {
    let k = s.k; let (w, h) = (s.w(), s.h()); let nt = s.night;
    let path = if nt { hx(0x2c3036) } else { hx(0x9a9280) };
    for y in 0..h * k { for x in 0..w * k { let (xs, ys) = (x / k, y / k); let o = if (ys / 6) % 2 == 0 { 0 } else { 6 }; let m = ((xs + o) % 12 == 0) || (ys % 6 == 0); let g = hsh((xs + o) / 12, ys / 6); let b = if g > 0.86 { mix(path, if nt { hx(0x3a5a48) } else { hx(0xb08a5a) }, 0.35) } else if g < 0.12 { mix(path, INK, 0.12) } else { path }; s.cv.set(x, y, if m { mix(b, INK, 0.25) } else { mix(b, WHITE, g * 0.07) }); } }
    let (gx0, gy0, gx1, gy1) = match la.z { Sz::Full => (116, 69, 284, 121), Sz::Small => (101, 2, 139, 118), Sz::Tall => (2, 74, 62, 106) };
    for y in gy0 * k..gy1 * k { for x in gx0 * k..gx1 * k { let g = hsh(x / k, y / k); let (a, b, c) = if nt { (hx(0x1c3a26), hx(0x234a2e), hx(0x2c5a36)) } else { (hx(0x4f9a3e), hx(0x5fae48), hx(0x78c25a)) }; s.cv.set(x, y, if g > 0.9 { c } else if g > 0.5 { b } else { a }); } }
    // a kerb with a tiled border
    for x in gx0 - 2..gx1 + 2 { for y in [gy0 - 2, gy1] { let c = if (x / 4) % 2 == 0 { hx(0x8a5a44) } else { hx(0xc8b48a) }; let c = if nt { mix(c, hx(0x141a28), 0.55) } else { c }; s.r(x, y, x + 1, y + 2, c); } } for y in gy0 - 2..gy1 + 2 { for x in [gx0 - 2, gx1] { let c = if (y / 4) % 2 == 0 { hx(0x8a5a44) } else { hx(0xc8b48a) }; let c = if nt { mix(c, hx(0x141a28), 0.55) } else { c }; s.r(x, y, x + 2, y + 1, c); } }
    if la.z == Sz::Full {
        for i in 0..40 { let x = 119 + (hsh(i, 91) * 160.0) as i32; let y = 111 + (hsh(i, 92) * 6.0) as i32; if (x - 200).abs() > 40 { let c = [PETAL, hx(0xffd68a), hx(0xb0a0f0), WHITE][i as usize % 4]; s.r(x, y, x + 2, y + 2, if nt { mix(c, hx(0x203048), 0.45) } else { c }); s.r(x, y + 2, x + 1, y + 4, hx(0x3a7a3a)); } }
        // along the paths: benches, planters, lamps, a hopscotch of mats at the doors (decoration)
        for x in [60, 128, 250, 340] { s.r(x, 122, x + 14, 124, WOOD[3]); s.r(x, 124, x + 14, 126, WOOD[1]); s.r(x + 1, 126, x + 3, 129, WOOD[0]); s.r(x + 11, 126, x + 13, 129, WOOD[0]); }
        for (i, x) in [95, 309].into_iter().enumerate() { for y in [72, 128] { s.pot(x, y + 4, i as i32 + y / 40); } }
        for (x, y) in [(112, 60), (288, 60), (112, 122), (288, 122)] { s.r(x, y + 7, x + 1, y + 12, hx(0x2a3430)); s.lantern(x, y, if nt { 1.0 } else { 0.0 }, hx(0xffd08a)); }
        if !nt { for j in 0..3 { let x = 20 + j * 140; s.ra(x, 58, x + 40, 70, hx(0xfff0c0), 0.10); s.ra(x + 20, 124, x + 70, 136, hx(0xfff0c0), 0.10); } }
    }
    for q in &la.rooms { let (t, st) = wall_of(q.r); let bot = q.ff + match la.z { Sz::Full => if q.fy < 60 { 8 } else if q.fy < 130 { 8 } else { 6 }, _ => 2 };
        for y in q.fy * k..bot * k { for x in q.x0 * k..q.x1 * k { let (xs, ys) = (x / k, y / k); let pl = (ys - q.fy) / 5; let m = (ys - q.fy) % 5 == 0 || (xs + pl * 17) % 34 == 0; let b = mix(t[0], hx(0x8a6a48), 0.30); s.cv.set(x, y, if m { mix(b, INK, 0.3) } else { mix(b, WHITE, hsh(pl, (xs + pl * 17) / 34) * 0.06) }); } }
        s.room(q.x0, q.fy - q.h, q.x1, q.fy, t, st);
        s.r(q.x0 - 1, q.fy - q.h - 2, q.x1 + 1, q.fy - q.h + 2, hx(0x46524e)); s.r(q.x0 - 1, q.fy - q.h - 2, q.x1 + 1, q.fy - q.h - 1, hx(0x6a7a74));
        s.r(q.x0 - 1, q.fy - q.h, q.x0 + 1, bot, hx(0x3a4642)); s.r(q.x1 - 1, q.fy - q.h, q.x1 + 1, bot, hx(0x2a3430));
        let cx = (q.x0 + q.x1) / 2; let ry = (q.fy + q.ff) / 2 + 3; let rc = mix(t[0], [hx(0xb85a48), hx(0x4a8a78), hx(0xc8a04a), hx(0x6a6ab0)][(q.x0 / 40) as usize % 4], 0.35); let rw = ((q.x1 - q.x0) as f32 * 0.35).min(34.0); s.ell(cx as f32, ry as f32, rw, 6.0, &|_, _, d, _, _| Some(if d > 0.86 { mix(rc, WHITE, 0.2) } else if d > 0.7 { mix(rc, INK, 0.2) } else { rc }));
        let fl = path;
        if la.z == Sz::Full { if q.fy < 60 { let dx = q.x0 + 85; s.r(q.x0 - 1, 52, q.x1 + 1, 54, hx(0x6a7a74)); s.r(q.x0 - 1, 54, q.x1 + 1, 57, hx(0x2a3430)); s.r(dx - 11, 50, (dx + 12).min(q.x1), 58, mix(t[0], hx(0x8a6a48), 0.30)); s.r(dx - 13, 50, dx - 11, 57, WOOD[2]); s.r(q.x1 - 2, 50, q.x1 + 1, 57, WOOD[2]); s.r(dx - 10, 58, dx + 10, 62, mix(rc, path, 0.4)); }
            else if q.fy > 130 { let dx = q.x1 - 14; s.r(dx - 13, q.fy - q.h, dx + 13, q.fy, WOOD[1]); s.r(dx - 11, q.fy - q.h, dx + 11, q.fy, mix(fl, INK, 0.25)); for y in 0..5 { s.r(dx - 11, q.fy - 4 - y * 5, dx + 11, q.fy - 3 - y * 5, mix(fl, INK, 0.5)); } s.r(dx - 14, q.fy - q.h - 1, dx - 11, q.fy, WOOD[2]); s.r(dx + 11, q.fy - q.h - 1, dx + 14, q.fy, WOOD[2]); }
            else { let x = if q.x0 < 100 { q.x1 - 1 } else { q.x0 - 2 }; s.r(x, q.fy - 8, x + 3, bot - 2, mix(t[0], hx(0x8a6a48), 0.30)); s.r(x, q.fy - 10, x + 3, q.fy - 8, WOOD[3]); } }
        else { let x = if q.x0 < 100 && la.z == Sz::Small || la.z == Sz::Tall { q.x1 - 1 } else { q.x0 - 2 }; s.r(x, q.ff - 18, x + 3, bot - 1, mix(t[0], hx(0x8a6a48), 0.30)); s.r(x, q.ff - 19, x + 3, q.ff - 17, WOOD[3]); }
    }
    if la.z == Sz::Full { s.r(0, 116, 3, 138, WOOD[2]); s.r(0, 114, 8, 116, WOOD[3]); }
}
fn hall_g(s: &mut Sc, la: &Lay, l: &[Ses], d: &Day, flow: bool, part: i32) {
    match (la.z, part) {
        (Sz::Full, 0) => { s.glow(200.0, 94.0, 52.0, hx(0xffc860), 0.14);
            s.main_h(118, 282, 68); if flow { s.flow_h(118, 190, 68, 0, 200, 1.0); s.flow_h(210, 282, 68, 200, 400, -1.0); }
            for i in 0..12 { let sd = i / 6; let (c, r) = ((i % 6) % 3, (i % 6) / 3); let x = if sd == 0 { 119 + c * 16 } else { 235 + c * 16 }; let q = l.get(i as usize); s.slot(x, 84 + r * 20, 13, q, q.map_or(false, |q| q.act == Act::Work)); } }
        (Sz::Full, _) => { s.ell(200.0, 116.0, 33.0, 6.0, &|_, _, d, _, _| Some(if d > 0.85 { hx(0xa8a498) } else if d > 0.7 { hx(0x6a685e) } else { hx(0x2f5a6a) }));
            s.flask(200, 117, 26, 6, d.f, flow); s.main_v(187, 62, 69, if flow { -1.0 } else { 0.0 }); s.main_v(212, 62, 69, if flow { -1.0 } else { 0.0 }); s.r(186, 58, 215, 62, COPPER[1]); s.r(186, 58, 215, 59, COPPER[3]); s.main_v(199, 61, 65, if flow { 1.0 } else { 0.0 });
            for x in [178, 222] { for q in 0..4 { s.r(x - 4 + q, 112 + q, x + 5 - q, 113 + q, if q == 0 { BRASS[3] } else { BRASS[2] }); } s.r(x - 1, 116, x + 2, 120, BRASS[1]); }
            s.plaque(200, 100, d); s.mile_lamps(d, &[(126, 112), (138, 112), (150, 112), (250, 112), (262, 112), (274, 112)]); s.party(200.0, 66.0, 32.0); }
        (Sz::Small, 0) => { s.glow(120.0, 44.0, 26.0, hx(0xffc860), 0.14); s.main_h(102, 138, 84); s.main_v(119, 66, 84, -1.0); mini_rack(s, l, 105, 88, 6, 5, 10); }
        (Sz::Small, _) => { for x in [103, 137] { for q in 0..4 { s.r(x - 4 + q, 58 + q, x + 5 - q, 59 + q, if q == 0 { BRASS[3] } else { BRASS[2] }); } let (a, b) = if x < 120 { (x - 1, x + 5) } else { (x - 4, x + 2) }; s.r(a, 62, b, 64, BRASS[1]); } s.ell(120.0, 65.0, 18.0, 4.0, &|_, _, d, _, _| Some(if d > 0.85 { hx(0xa8a498) } else if d > 0.7 { hx(0x6a685e) } else { hx(0x2f5a6a) })); s.flask(120, 66, 16, 6, d.f, flow); s.plaque_small(120, 52, d); s.party(120.0, 30.0, 18.0); }
        (Sz::Tall, 0) => { s.glow(17.0, 92.0, 20.0, hx(0xffc860), 0.14); mini_rack(s, l, 33, 84, 6, 5, 8); s.main_h(30, 64, 79); }
        (Sz::Tall, _) => { s.flask(17, 105, 13, 4, d.f, flow); s.plaque_small(17, 92, d); s.main_v(16, 79, 84, 1.0); s.party(17.0, 84.0, 14.0); }
    }
}

/// the sessions as they are at t
fn state_at(sim: &Sim, l: &[Ses], t: f64) -> (Vec<At>, Vec<Ses>) {
    let ats: Vec<At> = (0..sim.q.len()).map(|i| sim.at(i, t)).collect(); let mut ls = vec![];
    for (q, a) in sim.q.iter().zip(&ats) { let mut s = l.iter().find(|s| s.id == q.id).unwrap().clone(); s.act = a.act; s.ac = a.ac; if a.act != Act::Work { s.rate = 0.0 } else if s.rate == 0.0 { s.rate = 2400.0 }
        let first = a.since > 900.0; s.since = if a.act == Act::Work { "now" } else if !first { "now" } else if a.act == Act::Nap { "7m" } else { "2m" }; ls.push(s); }
    (ats, ls)
}
fn live(ls: &[Ses]) -> Vec<Ses> { ls.iter().filter(|s| s.act != Act::Empty).cloned().collect() }
fn draw(s: &mut Sc, la: &Lay, sim: &Sim, l: &[Ses], d: &Day, t: f64) -> (Vec<At>, Vec<Ses>) {
    s.t = t; s.crown_names = la.l == Lw::F && la.z == Sz::Full;
    let (ats, ls) = state_at(sim, l, t);
    s.walk = ats.iter().filter(|a| matches!(a.st, St::Walk | St::Hold | St::Pour)).map(|a| (a.x, a.y)).collect();
    let occ = |q: &Rm| { let r = q.r; let mut o = Occ { n: 0, acs: vec![], spots: vec![], grips: vec![], subs: vec![], lit: if r == R::Front { sim.wait_lit(t) } else { sim.lit(r, t) }, rt: sim.on_time(r, t), crown: la.l == Lw::F && la.z == Sz::Full };
        for (a, z) in ats.iter().zip(&ls) { if a.go == r && z.act != Act::Empty && (z.act != Act::Wait || r == R::Front) { o.n += 1; } if a.st == St::Parked && a.room == r { o.spots.push(a.spot); o.grips.push(a.grip); o.acs.push(a.dac); if r == R::Meet { let u = if a.grip < 1.0 && a.arr > 1.5 { a.grip } else { (a.arr as f32 / 0.9).clamp(0.0, 1.0) }; o.subs.push((a.spot, z.sub.max(2), u)); } } } o };
    let homes: Vec<Ses> = ls.clone(); let homes: Vec<Ses> = homes.into_iter().filter(|s| s.act != Act::Empty).collect();
    let flow = ls.iter().any(|s| s.act == Act::Work);
    if la.l == Lw::F { bg_f(s, la) } else { bg_g(s, la) }
    if la.l == Lw::F { hall_f_back(s, la, flow) }
    if la.l == Lw::G { hall_g(s, la, &homes, d, flow, 0) }
    let wait_n = ls.iter().filter(|z| z.act == Act::Wait).count();
    for q in &la.rooms { let o = occ(q); s.furn(q.r, q.x0, if la.l == Lw::G && la.z == Sz::Full && q.fy > 130 { q.x1 - 29 } else { q.x1 }, q.fy, q.h, &o, &q.spots[..q.front.min(if q.r == R::Lounge { 2 } else { 9 })]);
        if !matches!(q.r, R::Dorm | R::Lounge | R::Web | R::Front) { s.lampshade((q.x0 + q.x1) / 2, q.fy - q.h + 6, o.lit > 0.5); } }
    let dims: Vec<(Rm, f32, i32)> = la.rooms.iter().map(|q| { let l = if q.r == R::Front { sim.wait_lit(t).max(sim.lit(q.r, t)) } else { sim.lit(q.r, t) }; let bot = if la.l == Lw::G { q.ff + match la.z { Sz::Full => if q.fy < 60 { 4 } else { 6 }, _ => 2 } } else { q.fy }; (q.clone(), l, bot) }).collect();
    let dim_all = |s: &mut Sc, front: bool| for (q, l, bot) in &dims { if *l < 1.0 && !(la.l == Lw::F && la.z == Sz::Full && q.r == R::Dorm) { let y0 = if front { q.ff - 16 } else { q.fy - q.h }; if !front { let _ = y0; } let a = 0.36 * (1.0 - l); s.ra(q.x0, if front { q.fy - q.h } else { q.fy - q.h }, q.x1, *bot, hx(0x070c16), a); } if *l > 0.0 && q.r != R::Dorm { let c = if q.r == R::Front { AMBER } else { hx(0xffd68a) }; if !front { s.glow(((q.x0 + q.x1) / 2) as f32, (q.fy - q.h / 2) as f32, 44.0, c, if q.r == R::Front { 0.10 } else { 0.05 } * l); } } };
    dim_all(s, false);
    let wl0 = sim.wait_lit(t); if wl0 > 0.0 { if let Some(q) = la.rooms.iter().find(|q| q.r == R::Front) { // the whole eave is lit in amber
        let y = q.fy - q.h - if la.l == Lw::F { 5 } else { 2 }; let p = 0.6 + 0.4 * (t * 3.0).sin() as f32; let mut x = q.x0 + 4; while x < q.x1 - 4 { s.ra(x, y, x + 3, y + 2, mix(hx(0x8a4c08), hx(0xffd070), p), wl0); x += 8; } s.ra(q.x0, q.fy - q.h + 2, q.x1, q.fy - q.h + 3, AMBER, 0.8 * wl0); } }
    let nc = |r: R, n: usize| if n > 0 { if r == R::Front { hx(0xffd080) } else { HONEY_T } } else { DIM_T };
    for q in &la.rooms { let o = occ(q); let mut lb = format!("{} {}", q.name, o.n); if q.r == R::Front { lb = format!("{} {}", q.name, wait_n); if wait_n > o.n { lb = format!("{} · {} at their desks", lb, wait_n - o.n); } } if q.r == R::Lounge { let out = ats.iter().zip(&ls).filter(|(a, z)| a.go == R::Out && z.act.idle()).count(); if out > 0 { lb = format!("{} · {} out for a walk", lb, out); } } if q.r == R::Meet && !o.subs.is_empty() { lb = format!("{} · {} seedlings", lb, o.subs.iter().map(|x| x.1).sum::<u16>()); }
        let (x, y) = if q.r == R::Dorm && s.crown_names { (150, 0) } else { (q.x0 + 2, (q.fy - q.h).div_euclid(4) * 4) }; s.tp(x, y.max(0), &lb, nc(q.r, if q.r == R::Front { wait_n } else { o.n }), 0.66); }
    if la.l == Lw::F {
        let door = match la.z { Sz::Full => (112.0, 288.0), Sz::Small => (84.0, 156.0), Sz::Tall => (98.0, 999.0) };
        let gr = match la.z { Sz::Full => 132.0, Sz::Small => 78.0, Sz::Tall => 106.0 };
        let hall = |a: &At| la.z == Sz::Full && a.y == gr && a.x > 147.0 && a.x < 253.0 || la.z == Sz::Small && a.y == gr && a.x > 96.0 && a.x < 144.0;
        let inroom = |a: &At| a.x < door.0 || a.x > door.1 || (la.z == Sz::Full && a.y > 29.0 && a.y < 35.0);
        for (q, a) in ls.iter().zip(&ats) { if hall(a) && a.st != St::Parked { s.agent(q, a, false); } }
        hall_f_front(s, la, &homes, d, flow);
        for (q, a) in ls.iter().zip(&ats) { if matches!(a.st, St::Walk | St::Hold) && inroom(a) && !hall(a) { s.agent(q, a, false); } }
        // back row first, then the front
        let mut ix: Vec<usize> = (0..ats.len()).filter(|&i| ats[i].st == St::Parked).collect(); ix.sort_by(|&a, &b| ats[a].y.total_cmp(&ats[b].y));
        let backrow = |a: &At| la.rooms.iter().any(|q| q.r == a.room && (a.spot >= q.front || (q.r == R::Lounge && a.spot >= 2)));
        s.low = true; for &i in &ix { if backrow(&ats[i]) { s.agent(&ls[i], &ats[i], false); } } s.low = false;
        for &i in &ix { if !backrow(&ats[i]) { s.agent(&ls[i], &ats[i], true); } }
        for q in &la.rooms { let o = occ(q); s.furn_front(q.r, q.x0, q.x1, q.fy, q.h, &o, &q.spots[..q.front.min(if q.r == R::Lounge { 2 } else { 9 })]); }
        names_back(s, la, &ls, &ats, &ix, &backrow);
        dim_front(s, &dims);
        if la.z == Sz::Full { s.post(272, 8, 44); s.post(126, 48, 88); s.wheel(272.0, 14.0, 5.0); s.wheel(128.0, 60.0, 4.0); s.rope((269.0, 14.0), (129.0, 59.0)); s.r(126, 86, 148, 88, hx(0xc85a48)); s.r(126, 86, 148, 87, hx(0xe8907a));
            if !ats.iter().any(|a| a.st == St::Walk && a.k == Ek::Zip) { s.trolley(264.0, 15.5, 0.0); s.r(258, 19, 271, 20, WOOD[3]); } }
        let mut mv: Vec<usize> = (0..ats.len()).filter(|&i| matches!(ats[i].st, St::Walk | St::Hold | St::Pour) && !inroom(&ats[i]) && !hall(&ats[i])).collect(); mv.sort_by(|&a, &b| ats[a].y.total_cmp(&ats[b].y));
        for i in mv { s.agent(&ls[i], &ats[i], true); }
    } else {
        // from above: everything by how far down the page its feet are
        let backrow = |a: &At| la.rooms.iter().any(|q| q.r == a.room && (a.spot >= q.front || (q.r == R::Lounge && a.spot >= 2)));
        let hally = match la.z { Sz::Full => 117.0, Sz::Small => 66.0, Sz::Tall => 105.0 };
        let mut items: Vec<(f32, i32, usize)> = vec![]; for (i, a) in ats.iter().enumerate() { if a.st != St::Out { items.push((a.y + if a.st == St::Parked { 0.5 } else { 0.0 }, 0, i)); } }
        for (i, q) in la.rooms.iter().enumerate() { let y = q.spots[..q.front].iter().map(|p| p.1).max().unwrap(); items.push((y as f32 + 1.0, 1, i)); }
        items.push((hally, 2, 0)); items.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, kind, i) in &items { match kind {
            0 => { let a = &ats[*i]; let inr = a.x < 92.0 || a.x > 308.0 || la.rooms.iter().any(|q| a.y > (q.fy - 2) as f32 && a.y < (q.ff + 3) as f32 && a.x > q.x0 as f32 && a.x < q.x1 as f32); let lab = match a.st { St::Parked => !backrow(a), St::Walk | St::Hold => !inr || a.y > 60.0 && a.y < 76.0 || a.y == 134.0, _ => true }; s.low = a.st == St::Parked && backrow(a); s.agent(&ls[*i], a, lab); s.low = false; }
            1 => { let q = &la.rooms[*i]; let o = occ(q); s.furn_front(q.r, q.x0, if la.z == Sz::Full && q.fy > 130 { q.x1 - 29 } else { q.x1 }, q.ff, q.h, &o, &q.spots[..q.front.min(if q.r == R::Lounge { 2 } else { 9 })]); dim_front(s, &dims[*i..*i + 1]); }
            _ => hall_g(s, la, &homes, d, flow, 1) } }
        let ix: Vec<usize> = (0..ats.len()).filter(|&i| ats[i].st == St::Parked).collect(); names_back(s, la, &ls, &ats, &ix, &backrow);
    }
    (ats, ls)
}
/// unlit rooms: the furniture in front is dark too
fn dim_front(s: &mut Sc, dims: &[(Rm, f32, i32)]) { for (q, l, bot) in dims { if *l < 1.0 && !(s.crown_names && q.r == R::Dorm) { s.ra(q.x0, q.ff - 20, q.x1, *bot, hx(0x070c16), 0.30 * (1.0 - l)); } } }
/// names of the back row stand between the front row's, on the furniture
fn names_back(s: &mut Sc, la: &Lay, ls: &[Ses], ats: &[At], ix: &[usize], back: &dyn Fn(&At) -> bool) {
    for &i in ix { let a = &ats[i]; if !back(a) { continue; } let q = la.rooms.iter().find(|q| q.r == a.room).unwrap(); let y = if q.r == R::Front { (q.ff - 8) / 4 * 4 } else { (q.ff + 3) / 4 * 4 }; let x = a.x as i32 - 7; let x = x.max(q.x0); let z = &ls[i]; let c = if a.act == Act::Wait { hx(0xffd080) } else { mix(accent(z.agent), WHITE, 0.25) };
        if !s.clash_n(x, y, 7) { s.tp(x, y, &format!("◆{}", z.id), c, 0.6); } }
}
