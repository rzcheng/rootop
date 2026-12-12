// Round 5: light. Every room is drawn flat, then lit: a dark cool ambient, and a warm pool from a lamp over
// each seat that brightens as an agent comes near it (continuous, so nothing pops). Lamps, fire and screens are
// emissive and drawn after the light pass.
#[derive(Clone, Copy)]
struct Lt { x: f32, y: f32, r: f32, c: Rgb, s: f32 }
const LAMB: Rgb = [0.38, 0.40, 0.50];
/// the rooms' ambient at night (it lerps from LAMB over dusk)
const LAMB_N: Rgb = [0.10, 0.12, 0.24];
fn lc(h: u32, s: f32) -> Rgb { let c = hx(h); [c[0] / 255.0 * s, c[1] / 255.0 * s, c[2] / 255.0 * s] }
fn sstep(u: f32) -> f32 { let u = u.clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) }
impl Cx<'_> {
    /// how near an agent is to a seat: 1 when it stands there, 0 from 22 px away
    fn near(&self, sx: i32, fy: i32) -> f32 {
        self.ats.iter().filter(|a| a.st != St::Out && (a.y - fy as f32).abs() < 5.0).map(|a| sstep(1.0 - ((a.x - sx as f32).abs() - 2.0) / 20.0)).fold(0.0, f32::max)
    }
}
impl Sc {
    /// the lamp colour of a room's seats, and its pendant's shade
    fn seat_light(r: R) -> (Rgb, Rgb, f32) {
        match r {
            R::Front => (lc(0xffe2b8, 0.9), hx(0x8a5a2a), 1.0),
            R::Web => (lc(0xa8d8ff, 0.95), hx(0x3a5a6a), 1.0),
            R::Study => (lc(0xffd890, 1.05), hx(0x2f5a3a), 1.0),
            R::Press => (lc(0xfff0c8, 0.95), hx(0x4a4a50), 1.0),
            R::Shop => (lc(0xffcf88, 1.0), hx(0x5a4a3a), 1.0),
            R::Meet => (lc(0xffdca8, 1.1), hx(0x5a5040), 1.0),
            R::Engine => (lc(0xff9a50, 1.05), hx(0x3a3a40), 0.0),
            R::Lounge => (lc(0x80e8d8, 0.9), hx(0x2a5a5a), 0.0),
            _ => (lc(0xa898f0, 0.55), hx(0x3a3050), 0.0),
        }
    }
    /// a pendant lamp over a seat (drawn before the agents)
    fn pendant(&mut self, x: i32, c: i32, y: i32, shade: Rgb) {
        self.r(x, c, x + 1, y - 1, mix(shade, INK, 0.5));
        self.r(x - 2, y - 1, x + 3, y, shade); self.r(x - 3, y, x + 4, y + 1, mix(shade, hx(0xffffff), 0.12));
    }
    fn rw_room_lamps(&mut self, q: &Rm4) {
        let (_, shade, _) = Sc::seat_light(q.r);
        for (x, y, _) in lamps(q) { self.pendant(x, q.ceil + 2, y, shade); }
    }
    /// A room's light: its rect (std px), the ambient and the lamps' pools, every strength
    /// quantised (so a cache can tell when it changed: nothing pops, a step is 1/12 of a lamp).
    fn room_light(&self, q: &Rm4, cx: &Cx) -> ((i32, i32, i32, i32), Rgb, Vec<Lt>) {
        let qz = |v: f32| (v * 12.0).round() / 12.0;
        let on = qz(cx.lit(q.r));
        let (col, _, hang) = Sc::seat_light(q.r);
        let mut ls: Vec<Lt> = vec![];
        // a lamp over each station: its pool as bright as the nearest of its seats is taken; at
        // night a lamp over empty seats goes out and the pools draw in (the lamps are the key)
        let nq = qz(self.nf);
        for (lx, ly, seats) in lamps(q) {
            let n = seats.iter().map(|&i| qz(cx.near(q.spots[i].0, q.spots[i].1))).fold(0.0, f32::max);
            ls.push(Lt { x: lx as f32 + 0.5, y: (ly + 3) as f32, r: 26.0 - 10.0 * nq, c: col, s: (if cx.rw.open { 0.55 } else if q.r == R::Press && cx.rw.z == Sz4::Mid { 0.45 } else { 0.2 }) * (1.0 - nq) + (0.85 * n) });
        }
        for &(sx, fy) in &q.spots {
            let n = qz(cx.near(sx, fy));
            if hang > 0.0 && q.r != R::Front { ls.push(Lt { x: sx as f32 + 0.5, y: (fy - 1) as f32, r: 9.0, c: col, s: 0.45 * n }); }
            else if q.r == R::Lounge { ls.push(Lt { x: sx as f32 + 0.5, y: (fy - 1) as f32, r: 16.0, c: col, s: 0.35 + 0.5 * n }); }
            else if q.r == R::Dorm { ls.push(Lt { x: sx as f32 + 0.5, y: (fy - 14) as f32, r: 12.0, c: col, s: 0.6 * n }); }
        }
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy);
        match q.r {
            R::Front => { let w = qz(cx.sim.wait_lit(self.t)); ls.push(Lt { x: x0 as f32 + 12.5, y: c as f32 + 11.0, r: 44.0, c: col, s: 0.35 + 0.65 * w });
                for &(sx, fy) in &q.spots { let n = qz(cx.near(sx, fy)); ls.push(Lt { x: sx as f32 + 0.5, y: (fy - 12) as f32, r: 14.0, c: col, s: 0.5 * n * w }); }
                // daylight (moonlight) down the hatch
                let hx0 = cx.rw.hatch as f32 + 2.0; let nf = qz(self.nf); ls.push(Lt { x: hx0, y: c as f32, r: (f - c) as f32 * 1.1, c: mix(lc(0xfff2c8, 1.0), lc(0xb8c8ff, 1.0), nf), s: 0.16 - 0.06 * nf }); }
            R::Engine => { let h = qz(cx.m.cpu.clamp(0.0, 1.0)); let hot = qz((cx.m.heat - 1.0).clamp(0.0, 1.0)); ls.push(Lt { x: x0 as f32 + 18.0, y: (f - 10) as f32, r: 34.0 + 10.0 * h, c: mix(lc(0xff8040, 1.0), lc(0xc8405a, 1.1), hot), s: 0.45 + 0.55 * h }); }
            R::Lounge => { ls.push(Lt { x: (x0 + x1) as f32 / 2.0, y: (f - 3) as f32, r: (x1 - x0) as f32 * 0.55, c: col, s: 0.35 }); }
            R::Dorm => { ls.push(Lt { x: (x0 + x1) as f32 / 2.0 + 20.0, y: c as f32 + 6.0, r: 40.0, c: lc(0x9ab0ff, 0.6), s: 0.6 }); }
            R::Web => { let sx = cx.rw.scope as f32; ls.push(Lt { x: sx + 8.0, y: (f - 11) as f32, r: 18.0, c: lc(0xa0e0ff, 1.0), s: 0.7 * on }); }
            R::Meet => { ls.push(Lt { x: x1 as f32 - 22.0, y: (f - 12) as f32, r: 30.0, c: lc(0xffb030, 1.0), s: 0.5 + 0.3 * on }); }
            _ => {}
        }
        // at night the soil is darker and the lamps count for more: the underground glows under a dark garden
        // (all of it eased over dusk and dawn, in twelfths, as the garden's sky turns)
        // (at night the walls fall into blue shadow and the lamps' pools become the key light)
        // (lamps hold their strength into the night, a little warmer; the ambient falls away
        // under them, so the pools are the picture)
        let nf = qz(self.nf); for l in ls.iter_mut() { l.s *= 0.85 + 0.1 * nf; }
        let la = mix(LAMB, LAMB_N, nf);
        // (dusk and dawn tint the rooms rose, as they do the soil)
        let dk = qz(self.dusk) * (1.0 - nf);
        let la = [la[0] + 0.06 * dk, la[1] - 0.01 * dk, la[2] - 0.03 * dk];
        let mut amb = [la[0] + 0.10 * on, la[1] + 0.09 * on, la[2] + 0.05 * on];
        // (prototype: an empty room is lit enough to know it by, by day)
        if cx.rw.open { let u = 0.28 * (1.0 - 0.6 * nf); amb = [amb[0] + u, amb[1] + u, amb[2] + u]; }
        // the heat: the bottom tier warms from level 1 to 2 (the kilns under it); on fire every
        // tier, the top one most (the garden burns over it); the porch keeps a cool counter-light
        let h = cx.m.heat; let q24 = |v: f32| (v * 24.0).round() / 24.0;
        let nt = cx.rw.tiers.len(); let ti = cx.rw.tiers.iter().position(|t| t.1 == q.fy).unwrap_or(0);
        let (u2, u3) = (q24(((h - 1.0).clamp(0.0, 1.0))), q24((h - 2.0).clamp(0.0, 1.0)));
        let from_bottom = (nt - ti) as f32 / nt as f32;
        let bottom = if ti + 1 == nt { u2 } else { 0.0 };
        amb = [amb[0] + 0.10 * bottom + 0.12 * u3 * from_bottom, amb[1], amb[2] + 0.04 * bottom + 0.05 * u3 * from_bottom];
        if q.r == R::Front && u3 > 0.0 { ls.push(Lt { x: (x0 + x1) as f32 * 0.5, y: c as f32 + 8.0, r: (x1 - x0) as f32 * 0.6, c: lc(0xa8c0ff, 1.0), s: 0.15 * u3 }); }
        ((x0 + 3, c + 3, x1 - 3, f), amb, ls)
    }
    /// light one room: multiply what is drawn by ambient + the lamps' pools (the mock's way: every
    /// pixel, every frame; the live scene caches the light instead, see `light_map`)
    fn rw_light_room(&mut self, q: &Rm4, cx: &Cx, mask: Option<&[Rgb]>) {
        let ((x0, y0, x1, y1), amb, ls) = self.room_light(q, cx);
        self.light_rect(x0, y0, x1, y1, amb, &ls, mask);
    }
    fn light_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, amb: Rgb, ls: &[Lt], mask: Option<&[Rgb]>) {
        let k = self.k; let kf = k as f32;
        for y in y0 * k..y1 * k { let fy = (y as f32 + 0.5) / kf;
            for x in x0 * k..x1 * k { let fx = (x as f32 + 0.5) / kf;
                if let Some(m) = mask { let i = (y * self.cv.w + x) as usize; if i < m.len() && m[i] == self.cv.px[i] { continue; } }
                let mut l = amb;
                // a cone: light falls away fast above the lamp and spreads below it
                for s in ls { let dy = fy - s.y; let d = (fx - s.x).hypot(if dy < 0.0 { dy * 2.6 } else { dy * 0.75 }) / s.r; if d < 1.0 {
                    // four bands, like a pixel artist's pool of light
                    let u = sstep(1.0 - d); let b = ((u * 4.0).ceil() / 4.0) * s.s;
                    for i in 0..3 { l[i] += s.c[i] * b * 1.05; } } }
                for v in l.iter_mut() { *v = v.min(1.22); }
                let p = self.cv.get(x, y);
                self.cv.set(x, y, [(p[0] * l[0]).min(255.0), (p[1] * l[1]).min(255.0), (p[2] * l[2]).min(255.0)]);
            } }
    }
    /// bulbs over the seats, drawn after the light (they give light, so they are not lit)
    fn rw_bulbs(&mut self, q: &Rm4, cx: &Cx) {
        let (col, _, _) = Sc::seat_light(q.r);
        for (sx, y, seats) in lamps(q) { let n = seats.iter().map(|&i| cx.near(q.spots[i].0, q.spots[i].1)).fold(0.0, f32::max);
            let c = [col[0] * 255.0, col[1] * 255.0, col[2] * 255.0].map(|v| v.min(255.0));
            // (out at night over empty seats: the bulb dark glass)
            let o = 1.0 - self.nf; self.ra(sx - 1, y + 1, sx + 2, y + 2, c, 0.3 * o + 0.7 * n); self.ra(sx, y + 1, sx + 1, y + 2, hx(0xfff8e8), 0.2 * o + 0.8 * n); if n > 0.05 { self.glow(sx as f32 + 0.5, y as f32 + 1.5, 4.0, c, 0.35 * n); } }
    }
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
/// machine), have none of their own; seats closer than a body's width share one. The study's
/// and the hive's hang short (over the slate, over the board).
fn lamps(q: &Rm4) -> Vec<(i32, i32, Vec<usize>)> {
    let (_, _, hang) = Sc::seat_light(q.r);
    if hang == 0.0 || q.r == R::Front { return vec![]; }
    let mut idx: Vec<usize> = (0..q.spots.len()).filter(|&i| q.rise(i) < 8 && q.kinds[i] != Seat::PressBar).collect();
    idx.sort_by_key(|&i| q.spots[i].0);
    let mut out: Vec<(i32, i32, Vec<usize>)> = vec![];
    let mut cur: Vec<usize> = vec![];
    let y = match q.r { R::Meet => q.ceil + 2, R::Study => q.ceil + 5, _ => q.fy - 24 };
    let push = |cur: &Vec<usize>, out: &mut Vec<(i32, i32, Vec<usize>)>| { if cur.is_empty() { return; } let x = cur.iter().map(|&i| q.spots[i].0).sum::<i32>() / cur.len() as i32; out.push((x, y, cur.clone())); };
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
    for l in ls { for v in [l.x, l.y, l.r, l.s, l.c[0], l.c[1], l.c[2]] { v.to_bits().hash(&mut h); } }
    h.finish()
}
/// Fill `lm` (a multiplier per device px, canvas `w` wide, `k` device px a std px) over a room's
/// rect with its ambient and lamps, as `light_rect` lights: each lamp only over its own reach.
fn light_map(lm: &mut [Rgb], w: i32, k: i32, (x0, y0, x1, y1): (i32, i32, i32, i32), amb: Rgb, ls: &[Lt]) {
    let kf = k as f32;
    let (px0, py0, px1, py1) = (x0 * k, y0 * k, x1 * k, y1 * k);
    for y in py0..py1 { let o = (y * w) as usize; lm[o + px0 as usize..o + px1 as usize].iter_mut().for_each(|v| *v = amb); }
    for s in ls {
        if s.s <= 0.0 { continue; }
        // a cone: light falls away fast above the lamp and spreads below it
        let (ya, yb) = (((s.y - s.r / 2.6) * kf).floor() as i32, ((s.y + s.r / 0.75) * kf).ceil() as i32);
        let (xa, xb) = (((s.x - s.r) * kf).floor() as i32, ((s.x + s.r) * kf).ceil() as i32);
        for y in ya.max(py0)..yb.min(py1) { let fy = (y as f32 + 0.5) / kf; let dy = fy - s.y; let dy = if dy < 0.0 { dy * 2.6 } else { dy * 0.75 };
            for x in xa.max(px0)..xb.min(px1) { let fx = (x as f32 + 0.5) / kf;
                let d = (fx - s.x).hypot(dy) / s.r; if d >= 1.0 { continue; }
                // four bands, like a pixel artist's pool of light
                let u = sstep(1.0 - d); let b = ((u * 4.0).ceil() / 4.0) * s.s * 1.05;
                let l = &mut lm[(y * w + x) as usize]; for i in 0..3 { l[i] += s.c[i] * b; } } }
    }
    for y in py0..py1 { let o = (y * w) as usize; for l in lm[o + px0 as usize..o + px1 as usize].iter_mut() { for v in l.iter_mut() { *v = v.min(1.22); } } }
}
