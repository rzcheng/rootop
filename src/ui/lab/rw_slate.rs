// The study's slate and whoever thinks at it: four lines chalked at speed from end to end of a
// long bench, a moment's thought after the second, a look at the whole and a quick wipe, round
// and round (`slate`). Everything, the writer's place, the chalk, what is on the board and what
// falls off it, is read from that one clock, so they always agree.

/// What the writer is doing.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Chalking { /** writing a line, how far along it */ Line(usize, f32), /** hurrying back to the start of a line */ Back(usize, f32), Muse(f32), Look, /** the cloth: which sweep, how far */ Wipe(usize, f32) }
/// The slate at one moment, std px from the room's left and its ceiling.
#[derive(Clone, Copy, Debug)]
struct Slate { /** which boardful */ n: i64, act: Chalking, /** where the chalk (or the cloth) is */ tip: (f32, f32), /** where the writer stands */ x: f32 }
/// a line's first and last px, and its rows (from the room's left and ceiling)
const LINE_X: (f32, f32) = (47.0, 62.0);
const LINE_Y: [f32; 4] = [11.5, 14.5, 17.5, 20.5];
/// (seconds: hurry back, write a line, think, look, one sweep of the cloth)
const CHALK_T: (f64, f64, f64, f64, f64) = (0.3, 1.45, 1.0, 0.45, 0.5);
fn slate(t: f64, seed: u32, spot: usize) -> Slate {
    let (back, line, muse, look, sweep) = CHALK_T; let whole = 4.0 * (back + line) + muse + look + 2.0 * sweep;
    let (n, u) = lp(t, jper(whole, seed, spot, 40), seed, 40); let mut w = u as f64 * whole;
    let (a, b) = LINE_X; let ease = |u: f32| u * u * (3.0 - 2.0 * u);
    // (the writer's chalk is about 8 px to the right of where it stands; 5 for the top line, its arm up over its head)
    let stand = |x: f32, r: f32| (x - if r < 1.0 { 5.0 + 2.5 * r } else { 7.5 }).min(53.0);
    let at = |act, tip: (f32, f32), r: f32| Slate { n, act, tip, x: stand(tip.0, r) };
    for r in 0..4 {
        if w < back { let u = ease((w / back) as f32); let from = if r == 0 { LINE_Y[3] } else { LINE_Y[r - 1] }; let fr = if r == 0 { 1.0 } else { r as f32 - 1.0 };
            return at(Chalking::Back(r, u), (b + (a - b) * u, from + (LINE_Y[r] - from) * u), fr + (r as f32 - fr) * u); }
        w -= back;
        // (in bursts, a word at a time, as hands write)
        if w < line { let u = (w / line) as f32; let v = u + 0.022 * (u * std::f32::consts::TAU * 4.0).sin(); return at(Chalking::Line(r, v), (a + (b - a) * v, LINE_Y[r]), r as f32); }
        w -= line;
        if r == 1 { if w < muse { return at(Chalking::Muse((w / muse) as f32), (b, LINE_Y[1]), 1.0); } w -= muse; }
    }
    if w < look { return at(Chalking::Look, (b, LINE_Y[3]), 3.0); } w -= look;
    // the cloth: right to left over the top two lines, back over the bottom two
    let (hi, lo) = ((LINE_Y[0] + LINE_Y[1]) / 2.0, (LINE_Y[2] + LINE_Y[3]) / 2.0);
    if w < sweep { let u = (w / sweep) as f32; return at(Chalking::Wipe(0, u), (b + (a - b) * ease(u), LINE_Y[3] + (hi - LINE_Y[3]) * (u * 5.0).min(1.0)), 1.0); } w -= sweep;
    let u = (w / sweep).min(1.0) as f32; at(Chalking::Wipe(1, u), (a + (b - a) * ease(u), hi + (lo - hi) * (u * 4.0).min(1.0)), 1.0)
}
impl Slate {
    /// how much of line `r` is there at `x` (0 or 1), and how fresh it is (1: just now)
    fn inked(&self, r: usize, x: f32) -> Option<f32> {
        match self.act {
            Chalking::Line(q, _) => if r < q { Some(0.0) } else if r == q && x <= self.tip.0 { Some((1.0 - (self.tip.0 - x) / 5.0).max(0.0)) } else { None },
            Chalking::Back(q, _) => (r < q).then_some(0.0),
            Chalking::Muse(_) => (r < 2).then_some(0.0),
            Chalking::Look => Some(0.0),
            Chalking::Wipe(0, _) => (r > 1 || x < self.tip.0 - 1.0).then_some(0.0),
            Chalking::Wipe(..) => (r > 1 && x > self.tip.0 + 1.0).then_some(0.0),
        }
    }
}

impl Sc {
    /// a line one scene px wide, from std px to std px
    fn thin(&mut self, a: (f32, f32), b: (f32, f32), c: Rgb) {
        let k = self.k as f32; let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) * k).ceil().max(1.0) as i32;
        for i in 0..=n { let u = i as f32 / n as f32; self.cv.set(((a.0 + (b.0 - a.0) * u) * k).floor() as i32, ((a.1 + (b.1 - a.1) * u) * k).floor() as i32, c); }
    }
    /// What is chalked on it. `on` is how much of it is the writer's (0: nobody is at it, and it
    /// keeps its last full board): it eases, so nobody's coming or going makes the lines jump.
    fn rw_slate(&mut self, q: &Rm4, who: (u32, usize), on: f32) {
        let k = self.k; let kf = k as f32; let (x0, c) = (q.x0, q.ceil); let s = slate(self.t, who.0, who.1);
        // a margin, and a sketch that stays: a seed, its root and two leaves, with a note by it
        let faint = mix(SLATE, CHALK, 0.32); for y in (10..22).step_by(2) { self.p1(x0 + 44, c + y, faint); }
        let (gx, gy, dim) = ((x0 + 69) as f32, (c + 15) as f32, mix(SLATE, CHALK, 0.55));
        for (a, b) in [((0.0, 0.0), (0.0, 5.0)), ((0.0, 2.0), (-3.0, 0.0)), ((0.0, 1.0), (2.5, -2.0)), ((0.0, 5.0), (-2.0, 6.5)), ((0.0, 5.0), (2.0, 6.5))] { self.thin((gx + a.0, gy + a.1), (gx + b.0, gy + b.1), dim); }
        self.p1(x0 + 68, c + 11, dim); self.p1(x0 + 70, c + 11, dim);
        for (r, ly) in LINE_Y.iter().enumerate() {
            for gx in (LINE_X.0 * kf) as i32..(LINE_X.1 * kf) as i32 {
                let x = (gx as f32 + 0.5) / kf; let px = x0 * k + gx; let y0 = ((c as f32 + ly) * kf).floor() as i32;
                let there = s.inked(r, x); let (a, fresh) = ((1.0 - on) + on * there.is_some() as i32 as f32, on * there.unwrap_or(0.0));
                // words of 3–5 px: in HD three px tall, loops and stems; a dash each in standard
                let cell = gx / k; let gap = hsh(cell + r as i32 * 37, (s.n & 63) as i32 + 60) < 0.2 || (cell + r as i32 * 2) % 6 == 5;
                // (what the cloth leaves: a haze, gone as the lines come back over it)
                if a < 1.0 && !gap { self.cv.blend(px, y0, CHALK, 0.07 * on * (1.0 - a)); }
                if a <= 0.02 || gap { continue; }
                let col = mix(CHALK, WHITE, fresh); let a = a * (0.72 + 0.28 * fresh);
                if k == 2 { let h = hsh(gx * 5 + r as i32, (s.n & 63) as i32 + 61); let m: [bool; 3] = if h < 0.25 { [true, true, true] } else if h < 0.45 { [true, false, true] } else if h < 0.65 { [false, true, true] } else if h < 0.85 { [true, true, false] } else { [false, false, true] };
                    for (j, &on) in m.iter().enumerate() { if on { self.cv.blend(px, y0 + j as i32 - 1, col, a); } } }
                else { self.cv.blend(px, y0, col, a); if hsh(gx * 5 + r as i32, (s.n & 63) as i32 + 61) < 0.22 { self.cv.blend(px, y0 - 1, col, a * 0.6); } }
            }
        }
    }

    /// Thinking at the slate: hard at it. The whole arm scrubs back and forth about 9 times a
    /// second, the body bobs and leans into it, the feet shuffle along the bench after the
    /// chalk; up on its toes for the top line, down in a crouch for the last. A stop, chalk to
    /// its chin; a look at the whole; then the cloth, in two big sweeps, and at it again.
    fn do_slate(&mut self, cx: &Cx, g: &Sg) {
        let Some(q) = cx.rw.room(cx.ats[g.i].room) else { return };
        let s = slate(g.t, g.seed, g.spot); let (x0, c) = (q.x0 as f32, q.ceil as f32); let one = 1.0 / self.k as f32;
        let settle = (g.grip * 2.0).min(1.0); let dx = (x0 + s.x - g.x) * settle;
        // (strokes and steps: frames of 1/18 s and 1/9 s, so they read at 25 frames a second)
        let beat = (g.t * 18.0) as i64 % 2 == 0; let bob = (g.t * 9.0) as i64 % 2 == 0;
        let step = |on: bool| if on { ((1, 1), (-1, 0)) } else { ((-1, 0), (1, 1)) };
        let mut pz = Pz { gaze: 1, turn: 1, ..STAND }; let mut dy = 0.0;
        match s.act {
            Chalking::Line(r, _) => {
                pz.up = r < 3; pz.mo = 2; pz.tip = if bob { 1 } else { -1 };
                (pz.ra, dy) = match r { 0 => (if beat { -100 } else { -70 }, -1.0 - one), 1 => (if beat { -110 } else { -50 }, -one), 2 => (if beat { -85 } else { -25 }, 0.0), _ => (if beat { -45 } else { 15 }, 0.0) };
                pz.hi = r == 0; pz.la = if bob { 150 } else { 120 }; pz.sq = if r == 3 { 2 } else if bob { 1 } else { 0 };
                if bob { dy -= one; } let (l, f) = step(bob); (pz.fl, pz.fr) = if r == 0 { ((0, 0), (0, 0)) } else { (l, f) };
            }
            Chalking::Back(..) => { let (l, f) = step((g.t * 14.0) as i64 % 2 == 0); pz.fl = l; pz.fr = f; pz.ra = -30; pz.la = 160; pz.tip = 1; if beat { dy = -one; } }
            Chalking::Muse(u) => { pz.ra = -30; pz.up = true; pz.la = 100; pz.gaze = if u > 0.6 { 1 } else { 0 }; pz.tip = if u > 0.75 { 1 } else { 0 }; if u > 0.8 { pz.mo = 1; dy = -one; } }
            // (the chalk kept up: lowered, it would be in the face of the one on the cushion)
            Chalking::Look => { pz.ra = -48; pz.la = 120; pz.up = true; pz.sq = 1; }
            Chalking::Wipe(n, u) => { pz.mo = 2; pz.ra = [[-95, -60, -30], [-30, -10, -50]][n][((u * 3.0) as usize).min(2)]; pz.la = if n == 0 { 160 } else { 100 }; pz.tip = if n == 0 { 1 } else { -1 }; pz.sq = if bob { 1 } else { 0 }; let (l, f) = step(bob); pz.fl = l; pz.fr = f; }
        }
        let blink = !matches!(s.act, Chalking::Line(..));
        if self.calm { pz.mo = 0; }
        let pz = self.alive(g, pz, blink, 0, false); let (_, rh, _) = self.put(g, pz, dx, dy * settle);
        let tip = (x0 + s.tip.0, c + s.tip.1);
        if g.pass == 1 && settle >= 1.0 { match s.act {
            // the chalk, from the fist to the line
            Chalking::Line(..) => { let d = ((tip.0 - rh.0), (tip.1 - rh.1)); let l = d.0.hypot(d.1).max(0.1); let u = (3.5 / l).min(1.0); self.thin(rh, (rh.0 + d.0 * u, rh.1 + d.1 * u), CHALK); self.fpx(tip.0, tip.1 + if beat { -one } else { one }, WHITE); }
            Chalking::Wipe(..) => { // (clear of its own face)
                let (x, y) = (tip.0, tip.1 - 2.0); self.fra(x, y, x + 3.0, y + 4.0, hx(0x8a9a90), 1.0); self.fra(x, y, x + 3.0, y + one, hx(0xb8c4b8), 1.0); }
            _ => { self.thin(rh, (rh.0 + 0.6, rh.1 - 2.0), CHALK); }
        } }
        if g.pass == 1 && settle >= 1.0 {
            // the dust: grains off the chalk, falling; a cloud behind the cloth
            let (clear, low) = (g.x + dx + 6.0, g.y - 3.0); // (none of it over its own face, or the face of the one on the cushion)
            let (gap, many) = (0.07, 7); let n0 = (g.t / gap).floor();
            for j in 0..many { let born = (n0 - j as f64) * gap; let age = (g.t - born) as f32; let b = slate(born, g.seed, g.spot); let h = |z: i64| ah(g.seed, (n0 as i64 - j) * 5 + z); let (bx, by) = (x0 + b.tip.0, c + b.tip.1);
                match b.act {
                    Chalking::Line(..) => { let (px, py) = (bx + (h(1) - 0.5) * 3.0 + (h(2) - 0.6) * age * 8.0, by + 1.0 + age * 3.0 + age * age * 26.0); if (px > clear || py < g.y - 14.0) && py < low { self.fpa(px, py, CHALK, 0.85 * (1.0 - age / 0.5).max(0.0)); } }
                    Chalking::Wipe(..) => for z in 0..3 { let (px, py) = (bx + (h(z) - 0.5) * 5.0, by + (h(z + 2) - 0.5) * 5.0 + age * 4.0); if px > clear && py + 1.0 < low { self.fra(px, py, px + 1.0, py + 1.0, CHALK, 0.38 * (1.0 - age / 0.5).max(0.0)); } },
                    _ => {}
                } }
        }
        // working: a bead of sweat flies off its brow now and then
        if g.pass == 2 && settle >= 1.0 && matches!(s.act, Chalking::Line(..)) && !self.calm { let u = (g.t / 0.8 + ah(g.seed, 44) as f64).fract() as f32; if u < 0.6 { let v = u / 0.6; let (px, py) = (g.x + dx - 6.0 - v * 4.0, g.y - 13.0 - v * 3.5 + v * v * 6.0); self.fpa(px, py, hx(0xbfe8f4), 1.0 - v * v); self.fpa(px + one, py + one, hx(0x8ac4dc), 0.9 * (1.0 - v * v)); } }
        if g.pass == 2 && matches!(s.act, Chalking::Muse(_)) { self.bubbles(g.x + dx + 5.0, g.y - 13.0, if let Chalking::Muse(u) = s.act { u as f64 * 1.7 } else { 0.0 }); }
    }
}

/// who is at the slate: its seed and seat
fn chalker(rw: &Rw, ags: &[Ag], ats: &[At]) -> Option<(u32, usize)> {
    let q = rw.room(R::Study)?;
    ats.iter().zip(ags).find(|(a, g)| a.st == St::Parked && a.room == R::Study && q.kinds.get(a.spot) == Some(&Seat::Board) && a.grip >= 0.5 && loop_of(Seat::Board, a.dact, a.dac) == Loop::Think && matches!(g.prob, Prob::No)).map(|(a, g)| (seed_of(g.s.id), a.spot))
}
