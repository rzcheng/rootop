// The still: today's tokens, at the right of the cellar. What the rooms spend comes down a copper
// pipe and drips, at the pace it is spent, into this hour's vial: 24 in a rack, one an hour, each
// as full as its hour was busy (a scratch on the glass: what that hour usually has) and layered by
// project, in the projects' own colours. The past ones are corked, this hour's bubbles, the rest wait empty. The same pipe ends
// in a round flask over a spirit flame: the whole day, against the busiest day of the last month
// (the tick on its glass: a usual day), in the same layers, with the day's count on it.
//
// The rack, the glass and the bench are painted once (`rw_still_still`); a frame adds what is in
// them.

/// Today, by the hour and by the project.
#[derive(Clone, Debug, Default)]
pub(crate) struct LiveDay {
    /// each hour's tokens, and what it usually has, against the busiest hour of either; and the
    /// count of today's busiest
    pub hours: [f32; 24],
    pub often: [f32; 24],
    pub peak: String,
    /// the local time, in hours
    pub now: f32,
    /// tokens a minute, now
    pub rate: f32,
    /// a usual day, on the flask's scale (0: not known)
    pub usual: f32,
    /// whose they are, the biggest first
    pub who: Vec<DayOf>,
}
/// One project's part of the day.
#[derive(Clone, Debug, Default)]
pub(crate) struct DayOf {
    pub name: String,
    pub hue: (Rgb, Rgb),
    pub tok: String,
    /// its share of the day, and of each hour
    pub all: f32,
    pub part: [f32; 24],
}
impl LiveDay {
    /// how many projects the still tells apart (the rest is clear spirit)
    pub const WHO: usize = 6;
    /// drops a second, from the tokens a minute: one every two seconds at 1k, three a second at 500k
    fn drops(&self) -> f64 { if self.rate < 1.0 { 0.0 } else { (0.5 + 0.93 * (self.rate as f64 / 1000.0).max(1.0).log10()).min(3.5) } }
    /// Whose the liquid is at `v` (0 the bottom, 1 the top) of hour `h`, or of the day.
    fn layer(&self, h: Option<usize>, v: f32) -> (Rgb, Rgb) {
        let mut a = 0.0; for w in &self.who { a += h.map_or(w.all, |h| w.part[h]); if v < a { return w.hue; } }
        SPIRIT
    }
}
/// the liquid of no project in particular (body, light)
const SPIRIT: (Rgb, Rgb) = (hx(0x6c6a90), hx(0xb4b4d6));
const PIPE: [Rgb; 4] = [hx(0x3a1c28), hx(0x7c4240), hx(0xb06e62), hx(0xe4b8a8)];

/// Where the still's parts stand (std px).
struct StillAt { /** the rack: its left, a vial's pitch, the vials' mouths and feet, the bench's top */ x: i32, pitch: i32, top: i32, foot: i32, /** the list's left */ list: Option<i32>, /** the flask: its middle and radii */ f: (f32, f32), r: (f32, f32), /** the pipe's row */ pipe: i32 }
fn still_at(rw: &Rw) -> StillAt {
    let (y0, hy) = (rw.boil.1, hearth(rw)); let tall = hy - y0; let x = rw.gx / 2 * 2 + 2; let x1 = rw.w - 1;
    let big = tall >= 20; let ry = if big { (tall - 7) as f32 / 2.0 } else { 4.6 }; let rx = (ry * 1.16).min(12.5);
    let fx = x1 as f32 - rx - 0.5; let room = (fx - rx) as i32 - x - 2;
    let pitch = ((room - 36) / 24).clamp(3, 5); let list = x + 24 * pitch + 5;
    // (the bench's front carries the hours, where it is high enough for a row of words)
    let foot = if big { hy - 4 } else { hy };
    StillAt { x, pitch, top: y0 + if big { 7 } else { 5 }, foot, list: ((fx - rx) as i32 - list >= 28).then_some((list + 1) / 2 * 2), f: (fx, hy as f32 - ry - 2.6), r: (rx, ry), pipe: y0 + 1 }
}

/// Numerals cut in glass, 3 × 5 (an M is 5 wide, a point 1): rows from the top, the left px the highest bit.
fn cut(c: char) -> (i32, [u8; 5]) {
    match c {
        '0' => (3, [7, 5, 5, 5, 7]), '1' => (3, [2, 6, 2, 2, 7]), '2' => (3, [7, 1, 7, 4, 7]), '3' => (3, [7, 1, 3, 1, 7]), '4' => (3, [5, 5, 7, 1, 1]),
        '5' => (3, [7, 4, 7, 1, 7]), '6' => (3, [7, 4, 7, 5, 7]), '7' => (3, [7, 1, 2, 2, 2]), '8' => (3, [7, 5, 7, 5, 7]), '9' => (3, [7, 5, 7, 1, 7]),
        '.' => (1, [0, 0, 0, 0, 1]), 'k' => (3, [4, 5, 6, 5, 5]), 'M' => (5, [17, 27, 21, 17, 17]), 'B' => (3, [6, 5, 6, 5, 6]), _ => (2, [0; 5]),
    }
}

impl Sc {
    fn rw_still_still(&mut self, rw: &Rw) {
        let s = still_at(rw); let hy = hearth(rw); let x1 = s.x + 24 * s.pitch; let (y0, one) = (rw.boil.1, 1.0 / self.k as f32);
        // the bench: a thick board on a panelled front, the hours painted on it
        if s.foot < hy { self.r(s.x - 2, s.foot, x1 + 2, hy, hx(0x1c1526)); self.r(s.x - 2, s.foot, x1 + 2, s.foot + 1, hx(0x3e2f46)); for x in [s.x - 2, x1 + 1] { self.r(x, s.foot, x + 1, hy, hx(0x34283e)); } }
        // the rack: two posts, a rail behind the vials
        let mid = s.foot - (s.foot - s.top) * 2 / 5;
        for x in [s.x - 2, x1] { self.r(x, s.top + 1, x + 2, s.foot, hx(0x3c2a3c)); self.r(x, s.top + 1, x + 1, s.foot, hx(0x5c4458)); self.r(x, s.top, x + 2, s.top + 1, hx(0x7c6074)); }
        self.r(s.x, mid, x1, mid + 1, hx(0x4c3850)); self.r(s.x, s.foot - 1, x1, s.foot, hx(0x2c2034));
        // a post of the rack every six hours
        for h in [6, 12, 18] { let x = s.x + h * s.pitch - 1; self.r(x, s.foot, x + 1, s.foot + 1, hx(0x8a7494)); }
        // the vials, empty
        for h in 0..24 { let (a, b) = vial(&s, h, one); let w = b - a as f32;
            self.each((a, s.top, b.ceil() as i32, s.foot), |p, x, y, _, _| { if x > b { return; } let (u, v) = (x - a as f32, y - s.top as f32); let low = s.foot as f32 - y; if low < one && (u < one || u > w - one) { return; }
                let wall = u < one || u > w - one || low < one; *p = if v < one { hx(0x8ca4c4) } else if wall { mix(*p, hx(0x5c7494), if self_hd(one) { 0.75 } else { 0.30 }) } else { mix(*p, hx(0x16203a), 0.72) }; }); }
        // the copper pipe from the rooms' floor, along over the rack, down into the flask's neck
        let nx = s.f.0 as i32; let px = s.x - 1;
        for (a, b, c, d) in [(px - 1, y0, px + 1, s.pipe + 2), (px - 1, s.pipe, nx + 1, s.pipe + 2), (nx - 1, s.pipe, nx + 1, s.pipe + 3)] { self.r(a, b, c, d, PIPE[1]); if d - b > 2 { self.r(a, b, a + 1, d, PIPE[2]); } }
        self.each((px, s.pipe, nx, s.pipe + 2), |p, _, y, _, _| { let v = y - s.pipe as f32; *p = if v < one { PIPE[3] } else if v < 1.0 { PIPE[2] } else if v < 2.0 - one || !self_hd(one) { PIPE[1] } else { PIPE[0] }; });
        let mut x = px + 8; while x < nx - 3 { self.r(x, s.pipe - 1, x + 2, s.pipe + 3, PIPE[2]); self.r(x, s.pipe - 1, x + 1, s.pipe + 3, PIPE[3]); self.r(x, s.pipe + 2, x + 2, s.pipe + 3, PIPE[0]); x += 17; }
        // the flask: its stand, its neck, dark glass
        let ((fx, fy), (rx, ry)) = (s.f, s.r); let (l, r) = ((fx - rx * 0.72) as i32, (fx + rx * 0.72) as i32);
        self.r(l, hy - 2, r + 1, hy - 1, OLD_BRASS[1]); for x in [l, r] { self.r(x, hy - 2, x + 1, hy, OLD_BRASS[1]); } self.fine2(l as f32, hy as f32 - 2.0, OLD_BRASS[3]);
        self.r(nx - 2, hy - 1, nx + 2, hy, hx(0x3c4468));
        let nt = s.pipe + 2; self.r(nx - 3, nt, nx + 3, nt + 1, GLASS_MID); self.each((nx - 2, nt + 1, nx + 2, (fy - ry) as i32 + 2), |p, x, _, _, _| { let u = x - nx as f32 + 2.0; *p = if u < one || u > 4.0 - one { GLASS_MID } else { mix(*p, hx(0x1a2640), 0.7) }; });
        self.ell(fx, fy, rx, ry, &|nx, ny, d, _, _| Some(if d > 1.0 - 1.0 / rx.max(ry) * (0.5 + one * 0.5) { if nx + ny < -0.5 { GLASS_LIT } else if nx + ny < 0.6 { GLASS_MID } else { GLASS_DARK } } else { mix(hx(0x0d1426), hx(0x1e2c48), (0.5 - ny * 0.5) * (1.0 - d * 0.4)) }));
        self.rw_shelf(rw, &s);
    }
    /// What stands about where there is room: nothing a number needs.
    fn rw_shelf(&mut self, rw: &Rw, s: &StillAt) {
        let hy = hearth(rw); let (a, b) = (s.x + 24 * s.pitch + 3, (s.f.0 - s.r.0) as i32 - 2); if s.list.is_some() || b - a < 12 { return; }
        // a spare jar, a book, a mortar
        let y = hy; let m = (a + b) / 2; self.r(m - 6, y - 3, m + 2, y, hx(0x3a4a86)); self.r(m - 6, y - 3, m + 2, y - 2, hx(0x6a80c0)); self.r(m - 5, y - 2, m + 1, y - 1, hx(0xd8d4e0));
        self.r(m + 3, y - 5, m + 8, y, hx(0x24405a)); self.r(m + 3, y - 5, m + 4, y, GLASS_MID); self.r(m + 4, y - 3, m + 7, y - 1, hx(0x57c4b4)); self.r(m + 4, y - 6, m + 7, y - 5, hx(0x7c6074));
    }

    // ------------------------------------------------------------ a frame of it
    fn rw_still(&mut self, cx: &Cx) {
        if !cx.rw.still { return; }
        let (rw, m) = (cx.rw, cx.m); let s = still_at(rw); let d = &m.day; let one = 1.0 / self.k as f32; let y1 = rw.boil.3; let h = d.now as usize % 24;
        let t = ((self.t * 10.0).floor() / 10.0) as f32;
        // what runs in the pipe: beads of it at an even pace, bigger the more is spent
        if d.rate > 1.0 && !self.calm { let sz = (0.5 + 0.13 * (d.rate / 1000.0).max(1.0).log10() * 2.0).min(1.0); let (x0, x1) = (s.x as f32, s.f.0); let mut j = ((self.t * 9.0) % 9.0) as f32; while x0 + j < x1 { let k = self.k as f32; let w = (1.0 + 1.5 * sz) * k; for i in 0..w as i32 { self.cv.blend(((x0 + j) * k) as i32 + i, ((s.pipe as f32 + 1.0 - one) * k) as i32, hx(0xd8fff0), 0.85); } j += 9.0; } }
        for i in 0..24 { self.rw_vial(&s, d, i, h, t, one); }
        // this hour's: the spout over it, the drops, the light it gives
        let vx = { let (a, b) = vial(&s, h, one); (a as f32 + b) / 2.0 }; let level = self.vial_level(&s, d, h); let (_, lc) = d.layer(Some(h), 0.999);
        self.r(vx as i32 - 1, s.pipe + 2, vx as i32 + 1, s.pipe + 3, PIPE[2]); self.r(vx as i32 - 1, s.pipe + 3, vx as i32 + 1, s.pipe + 4, PIPE[3]);
        let sf = s.foot as f32; let deep = (sf - level) * 0.5 + 4.0; let a0 = 0.16 + 0.06 * if self.calm { 0.0 } else { (self.t * 1.7).sin() as f32 };
        self.each((vx as i32 - 9, s.top - 2, vx as i32 + 9, s.foot), |p, x, y, _, _| { let q = ((x - vx) / 8.0).hypot((y - sf + deep * 0.8) / (deep + 3.0)); if q < 1.0 { *p = mix(*p, lc, a0 * (1.0 - q) * 1.6); } });
        self.drops(vx, (s.pipe + 4) as f32, level, m.drip, d.drops(), lc);
        // the flask, filling by the same drops, half a beat behind
        let fl = self.rw_flask(&s, m, t, one); self.drops(s.f.0, (s.pipe + 3) as f32, fl, m.drip + 0.5, d.drops(), hx(0xe0fff4));
        self.rw_still_words(rw, m, &s, h, y1);
    }
    /// Drops from a spout at `y0` down to the surface at `y1`: `drip` have fallen so far, `f` a second.
    fn drops(&mut self, x: f32, y0: f32, y1: f32, drip: f64, f: f64, c: Rgb) {
        if f <= 0.0 || self.calm { return; } let fall = ((y1 - y0).max(1.0) / 11.0) as f64; let k = self.k as f32; let n = drip.floor();
        for j in 0..7 { let age = (drip - n + j as f64) / f; if age > fall + 0.45 { break; }
            if age < fall { let u = (age / fall) as f32; let y = y0 + (y1 - y0) * u.powf(1.3); for (dx, dy, a) in [(0, 0, 1.0), (0, -1, 0.8), (-1, 0, 0.8), (-1, -1, 0.5), (0, -2, 0.35)] { if self.k == 1 && (dx != 0 || dy < -1) { continue; } self.cv.blend((x * k) as i32 + dx, (y * k) as i32 + dy, mix(c, WHITE, 0.5), a); } }
            else { let u = ((age - fall) / 0.45) as f32; for dx in [-1.0, 1.0] { self.cv.blend(((x + dx * (0.4 + 1.0 * u)) * k).floor() as i32, ((y1 - 1.2 * (u * 3.14).sin()) * k) as i32, mix(c, WHITE, 0.6), 0.9 * (1.0 - u)); } } }
    }
    fn vial_level(&self, s: &StillAt, d: &LiveDay, h: usize) -> f32 { let tall = (s.foot - s.top) as f32 - 1.5; s.foot as f32 - if d.hours[h] > 0.0 { (d.hours[h] * tall).max(1.0) } else { 0.0 } }
    fn rw_vial(&mut self, s: &StillAt, d: &LiveDay, i: usize, now: usize, t: f32, one: f32) {
        let (a, b) = vial(s, i, one); let w = b - a as f32; let b1 = b.ceil() as i32; let lv = self.vial_level(s, d, i); let foot = s.foot as f32; let full = foot - lv; let hd = self.k == 2; let live = i == now;
        if full > 0.0 { self.each((a, lv as i32 - 1, b1, s.foot), |p, x, y, gx, gy| { if x > b { return; } let up = foot - y; let u = x - a as f32; if up > full + if live { 0.35 * one * (x * 4.0 + t * 5.0).sin() } else { 0.0 } || hd && (up < one || u < one || u > w - one) { return; }
            let (body, light) = d.layer(Some(i), (up / full).min(0.999)); let top = full - up;
            let mut c = if u < w * 0.45 { mix(body, light, 0.5) } else { body }; if hd && u > w - 2.0 * one { c = mix(c, hx(0x0c0a1c), 0.25); }
            if top < one * 1.01 { c = mix(light, WHITE, 0.35); } else if live { c = mix(c, light, 0.3); let q = hsh(gx, ((gy as f32 + t * 9.0) as i32) / 2); if q > 0.86 { c = mix(light, WHITE, 0.45); } }
            *p = c; }); }
        // what this hour usually has, scratched on the glass
        if d.often[i] > 0.02 { let y = foot - d.often[i] * ((s.foot - s.top) as f32 - 1.5); self.each((a, y as i32 - 1, b1, y as i32 + 1), |p, x, py, _, _| { if x < b && py <= y && py > y - one { *p = mix(*p, hx(0xe4e8ff), if y < lv { 0.42 } else { 0.5 }); } }); }
        // corked when its hour is over
        if i < now { let m = (a as f32 + b) / 2.0; let hw = if hd { w / 2.0 - one } else { w / 2.0 }; self.each((a, s.top - 1, b1, s.top), |p, x, y, _, _| { if (x - m).abs() < hw { *p = if y < s.top as f32 - 0.5 && hd { hx(0xa08490) } else { hx(0x785c6c) }; } }); }
    }
    /// The flask: returns where its surface is (std px).
    fn rw_flask(&mut self, s: &StillAt, m: &Mach, t: f32, one: f32) -> f32 {
        let d = &m.day; let ((fx, fy), (rx, ry)) = (s.f, s.r); let hd = self.k == 2; let f = m.tok_f.clamp(0.0, 1.0); let lv = fy + ry * 0.92 - f * ry * 1.62; let bot = fy + ry; let busy = (d.drops() / 3.0) as f32; let wall = 1.0 - 1.0 / rx.max(ry) * (0.5 + one * 0.5);
        self.on_step(SLOT_FLASK, 10.0, ((fx - rx) as i32 - 2, (fy - ry) as i32 - 2, (fx + rx) as i32 + 3, (fy + ry) as i32 + 3), |sc| sc.ell(fx, fy, rx, ry, &|nx, ny, q, gx, gy| { if q > wall { return None; } let (x, y) = (nx * rx, fy + ny * ry);
            let s = lv + ((x * 0.7 + t * 2.0).sin() * 0.5 + (x * 0.33 - t * 1.3).sin() * 0.4) * one * 1.2; if y < s { return if f > 0.0 && (nx + 0.45).hypot(ny + 0.5) < 0.16 { Some(hx(0x9cb8dc)) } else { None }; }
            // the layers lie in it, their edges rocking; the light gathers low on the far side
            let v = (bot - y + 0.5 * (x * 0.5 + t * 0.8).sin() * one) / (bot - lv).max(0.1); let (body, light) = d.layer(None, v.clamp(0.0, 0.999));
            let l = -nx * 0.5 + 0.25 * ny + 1.15 * (1.0 - ((nx - 0.35) / 0.55).hypot((ny - 0.55) / 0.35)).max(0.0); let mut c = if l > 0.42 { light } else if l > 0.0 { mix(body, light, 0.45) } else if l > -0.4 { body } else { mix(body, hx(0x0c0a1c), 0.3) };
            let d0 = y - s; if d0 < one * 1.1 { c = mix(light, WHITE, 0.6); } else if d0 < 1.0 + one { c = mix(c, light, 0.6); }
            let z = (x * 0.8 + t * 1.1 + (y * 0.9 - t * 0.7).sin()).sin() + (x * 0.43 - t * 0.8).sin(); if z > 1.45 { c = mix(c, WHITE, 0.22); }
            if hd && q > wall - 0.09 { c = mix(c, hx(0x0c0a1c), 0.22); } let _ = (gx, gy); Some(c) }));
        if !self.calm && f > 0.02 { let k = self.k as f32; for j in 0..5 + (busy * 5.0) as i32 { let per = 1.5 + 1.2 * hsh(j, 471) as f64; let u = (self.t / per + hsh(j, 472) as f64).fract() as f32; let y = bot - 1.5 - u * (bot - lv - 1.5); if rx >= 10.5 && (y - fy - 0.5).abs() < 3.5 { continue; } // (behind the count)
            let hw = rx * (1.0 - ((y - fy) / ry).powi(2)).max(0.0).sqrt() - 2.0; let x = fx + (hsh(j, 473) * 2.0 - 1.0) * hw.max(0.0) * 0.8 + (u * 9.0 + j as f32).sin() * 0.5;
            self.cv.blend((x * k) as i32, (y * k) as i32, hx(0xf0fffa), 0.75 * (u * 5.0).min(1.0) * ((1.0 - u) * 5.0).min(1.0)); } }
        // the shine on its glass, a usual day's tick, its light on the wall
        let k = self.k as f32; for j in 0..(ry * k) as i32 { let a = 3.5 + 0.9 * j as f32 / (ry * k); self.cv.blend(((fx + a.cos() * (rx - 1.8)) * k) as i32, ((fy + a.sin() * (ry - 1.8)) * k) as i32, WHITE, 0.4); }
        if d.usual > 0.0 { let y = fy + ry * 0.92 - d.usual.min(1.0) * ry * 1.62; let hw = rx * (1.0 - ((y - fy) / ry).powi(2)).max(0.0).sqrt(); for j in 0..(2.5 * k) as i32 { self.cv.blend(((fx - hw) * k) as i32 + j, (y * k) as i32, hx(0xf4f0ff), 0.9); } }
        let (_, lc) = d.layer(None, 0.6); self.each(((fx - rx * 1.5) as i32, (fy - ry) as i32, (fx + rx * 1.5) as i32, bot as i32 + 3), |p, x, y, _, _| { let q = ((x - fx) / rx).hypot((y - fy) / ry); if q > 1.0 && q < 1.5 { *p = mix(*p, lc, (0.07 + 0.16 * f) * (1.5 - q) * 2.0); } });
        // the spirit flame under it
        let h = 1.6 + 0.9 * busy + if self.calm { 0.0 } else { 0.25 * (t * 9.0).sin() }; let base = bot + 2.0; self.each((fx as i32 - 2, (bot - 0.5) as i32, fx as i32 + 2, base as i32), |p, x, y, _, _| { let u = (base - y) / h; let q = (x - fx.floor()).abs() / (1.6 * (1.0 - 0.6 * u)).max(0.1); if q < 1.0 && u < 1.0 { *p = if q < 0.45 && u < 0.6 { hx(0xe8fcff) } else { hx(0x58b8f0) }; } });
        // the day's count, cut in the glass
        if rx >= 10.5 { self.cut_words(&m.tok, fx, fy + 0.5, WHITE); }
        lv.min(bot - 1.0)
    }
    /// Numerals in the glass, their middle at (x, y), each edged with dark so any liquid carries them.
    fn cut_words(&mut self, s: &str, x: f32, y: f32, c: Rgb) {
        let w: i32 = s.chars().map(|c| cut(c).0 + 1).sum::<i32>() - 1; let (x0, y0) = ((x - w as f32 / 2.0).round() as i32, y.round() as i32 - 2);
        for ink in [false, true] { let mut x = x0; for ch in s.chars() { let (cw, rows) = cut(ch); for (j, row) in rows.iter().enumerate() { for i in 0..cw { if row >> (cw - 1 - i) & 1 == 0 { continue; } let (px, py) = (x + i, y0 + j as i32);
            if ink { self.p1(px, py, mix(c, hx(0xb8c8e8), j as f32 / 8.0)); } else { let k = self.k; for yy in py * k - 1..=py * k + k { for xx in px * k - 1..=px * k + k { self.cv.blend(xx, yy, hx(0x0a0a1e), 0.55); } } } } } x += cw + 1; } }
    }
    fn rw_still_words(&mut self, rw: &Rw, m: &Mach, s: &StillAt, h: usize, y1: i32) {
        let d = &m.day; let end = (s.f.0 - s.r.0) as i32;
        // the hours on the bench: the quarters, and this one
        if s.foot < hearth(rw) { let at = |h: usize| (s.x + h as i32 * s.pitch) / 2 * 2; let n = |h: usize| h.to_string().len() as i32 * 2;
            for q in [0usize, 6, 12, 18] { if q != h && (at(q) + n(q) + 2 <= at(h) || at(h) + n(h) + 2 <= at(q)) { self.tp(at(q), y1 - 8, &q.to_string(), DIM_T, 0.0); } }
            self.tb(at(h), y1 - 8, &h.to_string(), TXT, 0.0); }
        // the count (in words where the flask is too small to carry it), the pace, the best hour
        let rate = if d.rate >= 1.0 { format!("{}/min", short_n(d.rate)) } else { "resting".into() };
        let x = if s.foot < hearth(rw) { self.pt_px(s.x, y1 - 4, "tokens by the hour", DIM_T) } else { let x = self.pt_px(s.x, y1 - 4, &m.tok, TXT); self.pt_px(x + 2, y1 - 4, "tokens today", DIM_T) };
        let x = self.pt_px(x + 2, y1 - 4, &rate, SEC); let best = format!("peak {}", d.peak); if !d.peak.is_empty() && x + 2 + 2 * best.chars().count() as i32 <= end - 12 { self.pt_px(x + 2, y1 - 4, &best, FAINT); }
        // the money under the flask
        let u = format!("{} today", m.usd); let u = if m.usd.is_empty() { "today" } else if 2 * u.chars().count() as i32 <= rw.w - end { &u } else { &m.usd }; let n = 2 * u.chars().count() as i32;
        self.tb(((s.f.0 as i32 - n / 2).min(rw.w - n)) / 2 * 2, y1 - 4, u, TXT, 0.0);
        // whose: the biggest by name, in their own colours
        if let Some(x) = s.list { let rows = ((y1 - 5 - s.pipe) / 4).min(5); let n = rows.min(d.who.len() as i32); let y0 = y1 - 8 - 4 * (n - 1).max(0) - if n < rows { 4 } else { 0 }; let room = ((end - x - 2) / 2) as usize;
            for (j, w) in d.who.iter().take(rows as usize).enumerate() { let y = y0 + 4 * j as i32; let long = room.saturating_sub(w.tok.chars().count() + 1).min(14); let name: String = if w.name.chars().count() > long { w.name.chars().take(long.saturating_sub(1)).chain(['…']).collect() } else { w.name.clone() };
                let e = self.pt_px(x, y, &name, mix(w.hue.1, WHITE, 0.15)); self.pt_px(e + 2, y, &w.tok, SEC); } }
    }
}
/// a vial's left and right, std px
fn vial(s: &StillAt, h: usize, one: f32) -> (i32, f32) { let x = s.x + h as i32 * s.pitch; (x, (x + s.pitch) as f32 - one) }
fn self_hd(one: f32) -> bool { one < 1.0 }
/// a count, short ("52k", "1.3M")
fn short_n(v: f32) -> String { if v >= 1e6 { format!("{:.1}M", v / 1e6) } else if v >= 1e3 { format!("{:.0}k", v / 1e3) } else { format!("{v:.0}") } }
