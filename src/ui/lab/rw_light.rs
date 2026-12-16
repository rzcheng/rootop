// Light. Every room is painted flat, then lit: a dim light of the room's own colour, darker toward
// its corners; a cone under each lamp, that brightens as an agent comes near it (continuous, so
// nothing pops); a haze in the cone; a rim of light along the tops of its things. What gives light
// itself (bulbs, screens, glow-worms) is painted after. All of it is kept until it changes.
/// A light: where, how far it reaches, its colour and strength, and how wide its cone opens below
/// it (std px across for each one down; 0: a glow on all sides).
#[derive(Clone, Copy)]
struct Lt { x: f32, y: f32, r: f32, c: Rgb, s: f32, cone: f32 }
fn lc(h: u32, s: f32) -> Rgb { let c = hx(h); [c[0] / 255.0 * s, c[1] / 255.0 * s, c[2] / 255.0 * s] }
fn sstep(u: f32) -> f32 { let u = u.clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) }
/// how far below its floor's line a room's light reaches (its floor beam), std px
const LIP: i32 = 3;
/// as bright as light makes anything
const LMAX: f32 = 1.42;
impl Cx<'_> {
    /// how near an agent is to a seat: 1 when it stands there, 0 from 22 px away
    fn near(&self, sx: i32, fy: i32) -> f32 {
        self.ats.iter().filter(|a| a.st != St::Out && (a.y - fy as f32).abs() < 5.0).map(|a| sstep(1.0 - ((a.x - sx as f32).abs() - 2.0) / 20.0)).fold(0.0, f32::max)
    }
}
impl Sc {
    /// the lamp colour of a room's seats, its pendant's shade, and whether it has pendants
    fn seat_light(r: R) -> (Rgb, Rgb, f32) {
        let k = hue(r).key; let key = [k[0] / 255.0, k[1] / 255.0, k[2] / 255.0];
        match r {
            R::Front => (key, hx(0x7c4440), 1.0),
            R::Web => (key, hx(0x3c7c86), 1.0),
            R::Study => (key, hx(0x2f8a58), 1.0),
            R::Press => (key, hx(0xb89aa8), 1.0),
            R::Shop => (key, hx(0x6a86aa), 1.0),
            R::Meet => (key, hx(0x9c8c62), 1.0),
            _ => (key, hx(0x3a3a50), 0.0),
        }
    }
    /// a pendant lamp over a seat (drawn before the agents)
    fn pendant(&mut self, x: i32, c: i32, y: i32, shade: Rgb) {
        self.fra(x as f32 + 0.25, c as f32, x as f32 + 0.75, y as f32 - 1.0, mix(shade, INK, 0.6), 1.0);
        self.r(x - 1, y - 2, x + 2, y - 1, mix(shade, INK, 0.3)); self.r(x - 2, y - 1, x + 3, y, shade); self.r(x - 3, y, x + 4, y + 1, mix(shade, WHITE, 0.18));
        self.r(x - 2, y - 1, x - 1, y, mix(shade, WHITE, 0.4)); self.p1(x + 2, y - 1, mix(shade, INK, 0.25));
    }
    fn rw_room_lamps(&mut self, q: &Rm4) {
        let (_, shade, _) = Sc::seat_light(q.r);
        for (x, y, _) in lamps(q) { self.pendant(x, q.ceil + 2, y, shade); }
    }
    /// A room's light: its rect (std px), its own dim light and its lamps, every strength
    /// quantised (so a cache can tell when it changed: nothing pops, a step is 1/16 of a lamp).
    fn room_light(&self, q: &Rm4, cx: &Cx) -> ((i32, i32, i32, i32), Rgb, Vec<Lt>) {
        let qz = |v: f32| (v * 16.0).round() / 16.0;
        let on = qz(cx.lit(q.r)); let nf = qz(self.nf); let dk = qz(self.dusk) * (1.0 - nf);
        let (key, _, hang) = Sc::seat_light(q.r);
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy); let mid = (x0 + x1) as f32 * 0.5;
        // the room's own light: neutral and full by day, rose at dusk, deep blue at night, and
        // always leaning to the room's colour, so an empty one is dim and still itself
        let own = { let w = hue(q.r).w[3]; let l = 0.3 * w[0] + 0.59 * w[1] + 0.11 * w[2]; mix([1.0; 3], [w[0] / l, w[1] / l, w[2] / l], if q.r == R::Meet { 1.0 } else { 0.55 }) };
        let lean = mix(mix([1.0; 3], key, 0.5), own, nf);
        let sky = { let d = mix([1.12, 1.10, 1.07], [1.10, 0.62, 0.76], dk); mix(d, [0.40, 0.44, 0.62], nf) };
        // (a room with someone in it is brighter all over)
        let lift = 0.72 + 0.28 * on;
        let mut amb = [sky[0] * lean[0] * lift, sky[1] * lean[1] * lift, sky[2] * lean[2] * lift];
        let mut ls: Vec<Lt> = vec![];
        // a lamp over each station, turned low while nobody is at it
        let low = 0.34 - 0.04 * nf;
        for (lx, ly, seats) in lamps(q) {
            let n = seats.iter().map(|&i| qz(cx.near(q.spots[i].0, q.spots[i].1))).fold(0.0, f32::max);
            ls.push(Lt { x: lx as f32 + 0.5, y: (ly + 1) as f32, r: 30.0, c: key, s: low + (0.52 - 0.10 * nf) * n, cone: 0.62 });
        }
        for &(sx, fy) in &q.spots {
            let n = qz(cx.near(sx, fy)); if n == 0.0 { continue; } let (x, y) = (sx as f32 + 0.5, fy as f32);
            match q.r {
                R::Lounge => ls.push(Lt { x, y: y - 4.0, r: 15.0, c: key, s: 0.4 * n, cone: 0.0 }),
                R::Dorm => ls.push(Lt { x, y: y - 8.0, r: 14.0, c: key, s: 0.38 * n, cone: 0.0 }),
                R::Engine => ls.push(Lt { x, y: y - 9.0, r: 17.0, c: key, s: 0.4 * n, cone: 0.0 }),
                R::Web => ls.push(Lt { x, y: y - 8.0, r: 17.0, c: key, s: 0.42 * n, cone: 0.0 }),
                R::Front => {}
                _ => ls.push(Lt { x, y: y - 5.0, r: 12.0, c: key, s: 0.2 * n, cone: 0.0 }),
            }
        }
        match q.r {
            R::Front => { // its lantern, brighter while anyone waits; the sky down the hatch
                let w = qz(cx.sim.wait_lit(self.t));
                for x in porch_lamps(q) { ls.push(Lt { x: x as f32 + 0.5, y: c as f32 + 7.0, r: 34.0, c: key, s: 0.2 + 0.55 * w, cone: 1.0 }); }
                ls.push(Lt { x: cx.rw.hatch as f32 + 0.5, y: c as f32 - 4.0, r: 46.0, c: mix(lc(0xfff4d8, 1.0), lc(0xa8c0ff, 1.0), nf), s: 0.42, cone: 0.28 });
            }
            R::Web => { // the sky, thrown on the glass down the periscope
                let (gx, gy, gr) = eyeglass(q); ls.push(Lt { x: gx, y: gy, r: gr * 2.6, c: mix(mix(lc(0xb4e4ff, 1.0), lc(0xffb0c8, 1.0), dk), lc(0x9ab4ff, 1.0), nf), s: 0.36 + 0.3 * on, cone: 0.0 });
            }
            R::Study => if let Some(x) = desk_lamp(q) { ls.push(Lt { x: x as f32, y: f as f32 - 13.0, r: 22.0, c: lc(0xd8f4b8, 1.0), s: 0.24 + 0.26 * on, cone: 0.9 }); },
            R::Engine => { // the fire in the boiler, rose on the iron; it grows with the CPU
                let h = qz(cx.m.cpu.clamp(0.0, 1.0)); ls.push(Lt { x: x0 as f32 + 18.0, y: f as f32 - 9.0, r: 34.0 + 8.0 * h, c: lc(0xff8890, 1.0), s: 0.42 + 0.1 * nf + 0.45 * h, cone: 0.0 });
                for x in engine_lamps(q) { ls.push(Lt { x: x as f32 + 0.5, y: c as f32 + 6.0, r: 28.0, c: key, s: 0.26 + 0.3 * on, cone: 0.75 }); }
            }
            R::Lounge => { // the water lights the cave from below, the cave mouth from behind
                ls.push(Lt { x: mid, y: f as f32 - 4.0, r: (x1 - x0) as f32 * 0.7, c: key, s: 0.5 + 0.2 * on, cone: 0.0 });
                ls.push(Lt { x: fall_x(q) as f32, y: c as f32 + 13.0, r: 24.0, c: lc(0xc8fff4, 1.0), s: 0.42, cone: 0.0 });
            }
            R::Dorm => { // the glow-worms' light from above, the night light by the wall
                ls.push(Lt { x: mid, y: c as f32 + 4.0, r: (x1 - x0) as f32 * 0.55, c: lc(0x8ce8e0, 1.0), s: 0.55 + 0.1 * nf, cone: 0.0 });
                ls.push(Lt { x: x0 as f32 + 7.0, y: f as f32 - 8.0, r: 20.0, c: lc(0xff9ad0, 1.0), s: 0.45, cone: 0.0 });
            }
            R::Meet => ls.push(Lt { x: x1 as f32 - 13.5, y: f as f32 - 12.0, r: 22.0, c: key, s: 0.3 + 0.25 * on, cone: 0.0 }),
            _ => {}
        }
        // the heat: the bottom tier warms from level 1 to 2 (the kilns under it); on fire every
        // tier, the top one most (the garden burns over it); the porch keeps a cool counter-light
        let h = cx.m.heat; let q24 = |v: f32| (v * 24.0).round() / 24.0;
        let nt = cx.rw.tiers.len(); let ti = cx.rw.tiers.iter().position(|t| t.1 == q.fy).unwrap_or(0);
        let (u2, u3) = (q24((h - 1.0).clamp(0.0, 1.0)), q24((h - 2.0).clamp(0.0, 1.0)));
        let from_bottom = (nt - ti) as f32 / nt as f32;
        let bottom = if ti + 1 == nt { u2 } else { 0.0 };
        amb = [amb[0] + 0.14 * bottom + 0.16 * u3 * from_bottom, amb[1] * (1.0 - 0.10 * u3), amb[2] + 0.04 * bottom + 0.05 * u3 * from_bottom];
        if q.r == R::Front && u3 > 0.0 { ls.push(Lt { x: mid, y: c as f32 + 8.0, r: (x1 - x0) as f32 * 0.6, c: lc(0xa8c0ff, 1.0), s: 0.15 * u3, cone: 0.0 }); }
        ((x0 + 3, c + 2, x1 - 3, f + LIP), amb, ls)
    }
    /// light one room: multiply what is drawn by its light (the mock's way: every px, every
    /// frame; the live scene keeps the light instead, see `light_map`)
    fn rw_light_room(&mut self, q: &Rm4, cx: &Cx, mask: Option<&[Rgb]>) {
        let (r, amb, ls) = self.room_light(q, cx); let (k, w) = (self.k, self.cv.w);
        let mut lm = vec![[1.0f32; 3]; self.cv.px.len()]; let mut hz = vec![[0.0f32; 3]; self.cv.px.len()];
        light_map(&mut lm, &mut hz, w, k, r, amb, &ls);
        for y in r.1 * k..(r.3 * k).min(self.cv.h) { for x in r.0 * k..r.2 * k { let i = (y * w + x) as usize;
            if mask.is_some_and(|m| m[i] == self.cv.px[i]) { continue; } self.cv.px[i] = lit_px(self.cv.px[i], lm[i], hz[i]); } }
    }
    /// bulbs over the seats, drawn after the light (they give light, so they are not lit)
    fn rw_bulbs(&mut self, q: &Rm4, cx: &Cx) {
        if self.lamps_out(q, cx.rw) { return; }
        let (col, _, _) = Sc::seat_light(q.r); let c = [col[0] * 255.0, col[1] * 255.0, col[2] * 255.0];
        for (sx, y, seats) in lamps(q) { let n = seats.iter().map(|&i| cx.near(q.spots[i].0, q.spots[i].1)).fold(0.0, f32::max);
            self.ra(sx - 2, y + 1, sx + 3, y + 2, c, 0.35 + 0.5 * n); self.ra(sx, y + 1, sx + 1, y + 2, WHITE, 0.35 + 0.6 * n);
            if n > 0.05 { self.glow(sx as f32 + 0.5, y as f32 + 1.5, 4.0, c, 0.3 * n); } }
    }
    /// What gives light of its own and never moves, over the lit room: kept with it, and painted
    /// again when the room's light changes. (Inside the room's lit rect only.)
    fn rw_room_glows(&mut self, q: &Rm4, cx: &Cx) {
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy); let (nf, dk, on) = (self.nf, self.dusk * (1.0 - self.nf), cx.lit(q.r)); let p = hue(q.r); let one = 1.0 / self.k as f32;
        match q.r {
            R::Front => for x in porch_lamps(q) { let y = c + 5; let w = cx.sim.wait_lit(self.t);
                self.r(x - 1, y, x + 2, y + 3, mix(hx(0xb89890), hx(0xf8e4d4), 0.25 + 0.65 * w)); self.glow(x as f32 + 0.5, y as f32 + 1.5, 6.0, hx(0xfff0dc), 0.10 + 0.16 * w); },
            R::Web => { // the glass: the hill's own sky, as the periscope sees it
                let (gx, gy, gr) = eyeglass(q); let sky = |v: f32| { let d = mix(hx(0x3f9ce0), hx(0xc8ecf8), v); let e = mix(hx(0x4a3c8c), hx(0xf2a4b4), v); let n = mix(hx(0x101c50), hx(0x3c5c9c), v); mix(mix(d, e, dk), n, nf) };
                self.ell(gx, gy, gr, gr, &|nx, ny, d, gx2, gy2| {
                    let v = (ny * 0.5 + 0.5).clamp(0.0, 1.0); let hill = 0.34 + 0.16 * (nx * 3.0 + 0.6).sin(); let hill2 = 0.58 + 0.14 * (nx * 4.0 + 2.4).cos();
                    let mut col = if ny > hill2 { mix(hx(0x4c9a5c), hx(0x1c3c54), nf.max(dk * 0.6)) } else if ny > hill { mix(hx(0x7cc08c), hx(0x2c4c74), nf.max(dk * 0.6)) } else { sky(v) };
                    let sun = (nx - 0.34).hypot(ny + 0.38); if sun < 0.2 { col = mix(hx(0xfffbe8), hx(0xe8f0ff), nf); } else if sun < 0.34 && ny < hill { col = mix(col, WHITE, 0.25); }
                    if nf > 0.4 && ny < hill && sun > 0.34 && hsh(gx2 * 3, gy2 * 5) > 0.955 { col = WHITE; }
                    if d > 0.88 { col = mix(col, hx(0x0c2430), 0.45); } Some(mix(mix(col, p.w[1], 0.22), col, 0.4 + 0.6 * on)) });
                // the picture's light, in the air between the eyepiece and the glass
                let (ex, ey) = (cx.rw.scope as f32 + 8.0, f as f32 - 11.5); let air = mix(sky(0.6), WHITE, 0.5); let a0 = 0.20 + 0.12 * on + 0.04 * nf;
                self.each((ex as i32, c + 3, (gx + gr) as i32, f - 8), |d, x, y, _, _| { if (x - gx).hypot(y - gy) < gr { return; } let u = (x - ex) / (gx - ex); if u <= 0.0 { return; } let (mid, half) = (ey + (gy - ey) * u, 0.6 + (gr - 1.0) * u); let e = (y - mid).abs() / half; if e < 1.0 { *d = mix(*d, air, a0 * (1.0 - 0.6 * e * e) * (1.1 - 0.5 * u)); } });
                self.thin((gx - gr, gy), (gx + gr, gy), mix(sky(0.5), WHITE, 0.18)); self.thin((gx, gy - gr), (gx, gy + gr), mix(sky(0.3), WHITE, 0.18));
            }
            R::Study => if let Some(x) = desk_lamp(q) { let y = f - 16; let g = 0.45 + 0.55 * on;
                self.r(x - 4, y, x + 4, y + 2, mix(hx(0x1c5a3c), hx(0x58c888), g)); self.r(x - 3, y - 1, x + 3, y, mix(hx(0x1c5a3c), hx(0x8cecac), g)); self.r(x - 3, y + 2, x + 3, y + 3, mix(hx(0x88a880), hx(0xfafce0), g)); self.glow(x as f32, y as f32 + 1.0, 8.0, hx(0xa8f0b8), 0.16 * g); },
            R::Press => {}
            R::Shop => {}
            R::Meet => { // a few cells with light in them, deep in the comb
                let s = 4.0f32; let (w, h) = (s * 1.732, s * 1.5);
                for r in 1..4 { for j in 1..((x1 - x0) as f32 / w) as i32 { if hsh(j * 3 + q.x0 + 1, r * 7 + 9) < 0.80 { continue; } let o = if r % 2 == 1 { 0.5 } else { 0.0 }; let (cx2, cy) = (x0 as f32 + 1.0 + (j as f32 + o) * w, c as f32 - 1.0 + r as f32 * h);
                    if cx2 < x0 as f32 + 43.0 && cx2 > x0 as f32 + 4.0 || cx2 > x1 as f32 - 7.0 || cy > f as f32 - 14.0 || cx2 > x1 as f32 - 26.0 && cy > f as f32 - 24.0 { continue; }
                    self.ell(cx2, cy, 2.3, 2.3, &|_, ny, d, _, _| Some(mix(p.w[3], hx(0xfff6dc), (0.75 - 0.55 * d - 0.15 * ny) * (0.6 + 0.4 * on)))); self.glow(cx2, cy, 6.0, p.key, 0.10 + 0.06 * on); } }
            }
            R::Engine => for x in engine_lamps(q) { let y = c + 4; // caged bulkhead lamps
                self.r(x - 1, y, x + 2, y + 2, mix(hx(0x8498a8), hx(0xf4fbff), 0.35 + 0.65 * on)); self.p1(x, y, WHITE); self.glow(x as f32 + 0.5, y as f32 + 1.0, 6.0, p.key, 0.10 + 0.12 * on); },
            R::Lounge => { // mushrooms with light in them, on the rocks
                for (i, (x, y)) in [(x0 + 5, f - 12), (x0 + 8, f - 10), (x1 - 8, f - 13), (x1 - 6, f - 10)].into_iter().enumerate() { let r = 1.4 + 0.9 * hsh(i as i32, 621); let (a, b) = (x as f32, y as f32);
                    self.fra(a - one, b, a + one, b + 2.5, hx(0xb8e8dc), 1.0); self.ell(a, b, r, r * 0.8, &|nx, ny, _, _, _| if ny > 0.35 { None } else { Some(if nx + ny < -0.5 { hx(0xe4fff4) } else { hx(0x6ce0d0) }) }); self.glow(a, b, 6.0, hx(0x6cf0dc), 0.22); }
            }
            R::Dorm => { // the night light: a mushroom
                let (lx, ly) = (x0 + 6, f - 2); self.r(lx, ly - 4, lx + 2, ly, hx(0xf0e0ec)); self.ell(lx as f32 + 1.0, (ly - 5) as f32, 4.0, 3.0, &|nx, ny, _, _, _| if ny > 0.3 { None } else { Some(if (nx + 0.35).hypot(ny + 0.45) < 0.22 || (nx - 0.4).hypot(ny + 0.2) < 0.16 { hx(0xffeaf6) } else if nx + ny < -0.4 { hx(0xff9cc8) } else { hx(0xd86aa4) }) }); self.glow(lx as f32 + 1.0, (ly - 5) as f32, 8.0, hx(0xff9ac8), 0.2);
                // the glow-worms' beads along their threads, dim (the lowest of each breathes)
                for (x, len, i) in threads(q) { let y0 = c as f32 + roof(q, x); let n = (len / 2.0) as i32; for j in 0..n { let y = y0 + 1.0 + j as f32 * 2.0; self.fpa(x, y, hx(0x9afce4), (0.35 + 0.6 * j as f32 / n as f32) * (0.75 + 0.25 * hsh(i, j))); } }
            }
            R::Out => {}
        }
    }
}

/// Where the porch's lanterns hang (clear of the hatch's ladder and the bell).
fn porch_lamps(q: &Rm4) -> Vec<i32> { let w = q.x1 - q.x0; if w > 80 { vec![q.x0 + 24, q.x0 + 66] } else { vec![q.x0 + 33] } }
/// The periscope room's glass: its middle and radius (std px), between the eyepiece and the tubes.
fn eyeglass(q: &Rm4) -> (f32, f32, f32) { (q.x0 as f32 + 28.0, q.ceil as f32 + 12.5, 8.0) }
/// the study's desk lamp, where the room has a desk
fn desk_lamp(q: &Rm4) -> Option<i32> { (q.x1 - q.x0 >= 90).then_some(q.x1 - 10) }
/// the engine's two bulkhead lamps
fn engine_lamps(q: &Rm4) -> [i32; 2] { [q.x0 + 30, q.x1 - 32] }
/// the dorm's glow-worm threads: where, how long, which
fn threads(q: &Rm4) -> Vec<(f32, f32, i32)> {
    let n = (q.x1 - q.x0) / 3; (0..n).map(|i| (q.x0 as f32 + 5.0 + (i as f32 + hsh(i, 60)) * (q.x1 - q.x0 - 10) as f32 / n as f32, 2.0 + 10.0 * hsh(i, 61) * hsh(i, 63).sqrt(), i)).map(|(x, l, i)| ((x * 2.0).floor() / 2.0, l, i)).collect()
}

impl Sc {
    /// draw one agent, in its own full colour whatever it is doing; one waiting on you a touch richer
    fn rw_agent_toned(&mut self, cx: &Cx, i: usize) {
        if UNSEEN.with(|b| b.get()) { return; }
        let a = cx.ats[i]; let k = self.k; if a.act != Act::Wait || a.st == St::Out { self.rw_agent(cx, i, 0); return; }
        let (bx0, by0, bx1, by1) = ((a.x as i32 - 12) * k, (a.y as i32 - 28) * k, (a.x as i32 + 12) * k, (a.y as i32 + 3) * k);
        let (bx0, by0, bx1, by1) = (bx0.max(0), by0.max(0), bx1.min(self.cv.w), by1.min(self.cv.h)); if bx1 <= bx0 || by1 <= by0 { self.rw_agent(cx, i, 0); return; }
        let w = (bx1 - bx0) as usize; let mut before = Vec::with_capacity(w * (by1 - by0) as usize);
        for y in by0..by1 { let o = (y * self.cv.w + bx0) as usize; before.extend_from_slice(&self.cv.px[o..o + w]); }
        self.rw_agent(cx, i, 0);
        let sat = 1.12;
        for y in by0..by1 { for x in bx0..bx1 { let j = ((y - by0) as usize) * w + (x - bx0) as usize; let i2 = (y * self.cv.w + x) as usize; let p = self.cv.px[i2];
            if p == before[j] { continue; } let l = 0.3 * p[0] + 0.59 * p[1] + 0.11 * p[2];
            self.cv.px[i2] = [(l + (p[0] - l) * sat).clamp(0.0, 255.0), (l + (p[1] - l) * sat).clamp(0.0, 255.0), (l + (p[2] - l) * sat).clamp(0.0, 255.0)]; } }
    }
    /// what an agent handles (bells, books, hammers), over every agent's sprite, in its own colour
    fn rw_agent_props(&mut self, cx: &Cx, i: usize) { if !BARE.with(|b| b.get()) { self.rw_agent(cx, i, 1); } }
    /// what gives light round an agent (sparks, rings, Zzz, bees): over everything in its room
    fn rw_agent_glow(&mut self, cx: &Cx, i: usize) { if !BARE.with(|b| b.get()) { self.rw_agent(cx, i, 2); } }
}
thread_local! { static BARE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Draws the agents bare, without what they handle or what glows round them (for the test that
/// no prop covers a face).
#[cfg(test)]
pub(crate) fn bare_agents(on: bool) { BARE.with(|b| b.set(on)); }
thread_local! { static UNSEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Leaves the agents' bodies out, with what they handle still drawn (for the test that the
/// rooms and their things keep warm colour for waiting: the agents wear their own colours).
#[cfg(test)]
pub(crate) fn unseen_agents(on: bool) { UNSEEN.with(|b| b.set(on)); }

/// A room's lamps, one over each station rather than one per seat: (x, where its shade hangs,
/// the seats it lights; std px). Seats up a ladder or a catwalk, and the press's (under its
/// machine), have none of their own, nor those before the periscope's glass (it lights them);
/// seats closer than a body's width share one. The study's
/// and the hive's hang short (over the slate, over the board).
fn lamps(q: &Rm4) -> Vec<(i32, i32, Vec<usize>)> {
    let (_, _, hang) = Sc::seat_light(q.r);
    if hang == 0.0 || q.r == R::Front { return vec![]; }
    let mut idx: Vec<usize> = (0..q.spots.len()).filter(|&i| q.rise(i) < 8 && q.kinds[i] != Seat::PressBar).collect();
    idx.sort_by_key(|&i| q.spots[i].0);
    let mut out: Vec<(i32, i32, Vec<usize>)> = vec![];
    let mut cur: Vec<usize> = vec![];
    let y = match q.r { R::Meet => q.ceil + 2, R::Study => q.ceil + 5, _ => q.fy - 24 };
    let push = |cur: &Vec<usize>, out: &mut Vec<(i32, i32, Vec<usize>)>| { if cur.is_empty() { return; } let x = cur.iter().map(|&i| q.spots[i].0).sum::<i32>() / cur.len() as i32; if q.r == R::Web && (x as f32 - eyeglass(q).0).abs() < 12.0 { return; } out.push((x, y, cur.clone())); };
    for i in idx { if cur.first().is_some_and(|&a| q.spots[i].0 - q.spots[a].0 > 18) { push(&cur, &mut out); cur.clear(); } cur.push(i); }
    push(&cur, &mut out);
    out
}
/// A light key: what a room's light is computed from (it is recomputed only when this changes).
fn light_key(r: (i32, i32, i32, i32), amb: Rgb, ls: &[Lt]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    r.hash(&mut h);
    for v in amb { v.to_bits().hash(&mut h); }
    for l in ls { for v in [l.x, l.y, l.r, l.s, l.cone, l.c[0], l.c[1], l.c[2]] { v.to_bits().hash(&mut h); } }
    h.finish()
}
/// One px, lit: its colour times the light on it, and the haze before it.
fn lit_px(p: Rgb, l: Rgb, h: Rgb) -> Rgb { [(p[0] * l[0] + h[0]).min(255.0), (p[1] * l[1] + h[1]).min(255.0), (p[2] * l[2] + h[2]).min(255.0)] }
/// Fill `lm` (a multiplier per device px, canvas `w` wide, `k` device px a std px) over a room's
/// rect with its own light and its lamps', and `hz` with the haze that light makes in the air.
fn light_map(lm: &mut [Rgb], hz: &mut [Rgb], w: i32, k: i32, (x0, y0, x1, y1): (i32, i32, i32, i32), amb: Rgb, ls: &[Lt]) {
    let kf = k as f32; let y1 = y1.min(lm.len() as i32 / w / k);
    let (px0, py0, px1, py1) = (x0 * k, y0 * k, x1 * k, y1 * k); let (hw, hh) = ((px1 - px0) as f32 * 0.5, (py1 - py0) as f32);
    // the room's own light, falling off into its corners and up to its ceiling
    let side: Vec<f32> = (px0..px1).map(|x| { let u = ((x - px0) as f32 + 0.5 - hw) / hw; 1.0 - 0.38 * u.abs().powi(4) }).collect();
    for y in py0..py1 { let v = ((y - py0) as f32 + 0.5) / hh; let up = 0.74 + 0.26 * sstep(v * 1.9); let o = (y * w + px0) as usize;
        for ((l, h), s) in lm[o..].iter_mut().zip(&mut hz[o..]).zip(&side) { let a = s * up; *l = [amb[0] * a, amb[1] * a, amb[2] * a]; *h = [0.0; 3]; } }
    for s in ls {
        if s.s <= 0.0 { continue; }
        let (ya, yb, half) = if s.cone > 0.0 { (s.y - 5.0, s.y + s.r * 1.25, 8.0f32.max(3.0 + s.cone * s.r * 1.5)) } else { (s.y - s.r, s.y + s.r, s.r) };
        for y in ((ya * kf).floor() as i32).max(py0)..((yb * kf).ceil() as i32).min(py1) { let dy = (y as f32 + 0.5) / kf - s.y;
            // (as far as it reaches on this row: past that it gives nothing)
            let half = if s.cone > 0.0 { half.min(if dy < 0.0 { 5.0 } else { (1.5 * (2.5 + s.cone * dy)).max(5.0) }) } else { (s.r * s.r - dy * dy * 1.5625).max(0.0).sqrt() + 0.5 };
            for x in (((s.x - half) * kf).floor() as i32).max(px0)..(((s.x + half) * kf).ceil() as i32).min(px1) { let dx = (x as f32 + 0.5) / kf - s.x;
                let (b, air) = if s.cone > 0.0 {
                    // a cone with a soft edge, a hot spot at its lamp, a wide soft spill round it
                    let hot = sstep(1.0 - (dx * dx + dy * dy).sqrt() / 5.0) * 0.45;
                    if dy < 0.0 { (hot, hot) } else { let hw = 2.5 + s.cone * dy; let e = dx.abs() / hw; let fall = (1.0 - dy / (s.r * 1.25)).max(0.0); let fall = 0.35 * fall + 0.65 * fall.sqrt();
                        let core = sstep((1.12 - e) / 0.45); (fall * (0.78 * core + 0.30 * sstep(1.0 - e / 1.5)) + hot, core * fall * (1.0 - 0.6 * e.min(1.0)) + hot) }
                } else { let d = (dx * dx + dy * dy * 1.5625).sqrt() / s.r; if d >= 1.0 { continue; } let u = sstep(1.0 - d); (u, u * 0.6) };
                if b <= 0.0 { continue; }
                // (in steps, as a pixel artist lays light: 12 to a lamp)
                let b = (b * 12.0).round() / 12.0 * s.s; let air = (air * 12.0).round() / 12.0 * s.s * 15.0;
                let i = (y * w + x) as usize; for j in 0..3 { lm[i][j] += s.c[j] * b; hz[i][j] += s.c[j] * air; } } }
    }
    for y in py0..py1 { let o = (y * w) as usize; for l in lm[o + px0 as usize..o + px1 as usize].iter_mut() { for v in l.iter_mut() { *v = v.min(LMAX); } } }
}
