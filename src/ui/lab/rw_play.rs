// ---- the scene answers you: what a key or a click (`works::play`) has the scene act out, over
// what it does anyway. All of it is only a picture, and all of it eases back.

/// What one worker does, and how long ago it began (seconds; before 0: not yet).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Bit {
    /// the porch bell rang: it looks up and waves
    Wave(f32),
    /// a hand pats its head
    Pat(f32),
    /// put off for a while: it has a cup of something hot and a small moon, so much of them (0..1)
    Cup(f32),
}
/// What a thing in the scene does, and how long ago it began (seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Show {
    /// the porch's big bell swings
    Bell(f32),
    /// the engine's whistle blows: the sound goes round the rooms, each worker hops as it passes
    Whistle(f32),
    /// more wood for core n's kiln
    Stoke(usize, f32),
    /// duck n in the hot spring, since when, how long it still stays
    Duck(i32, f32, f32),
    /// room n's lights: how far out (0..1)
    Dark(usize, f32),
}
/// All that is being acted out this frame. `bare`: how far the boards, the porch's sign and the plates are away
/// (1: a scene without words has none of them).
#[derive(Clone, Default, Debug)]
pub(crate) struct Play { pub who: Vec<(String, Bit)>, pub shows: Vec<Show>, pub bare: f32 }
impl Play {
    pub const WAVE: f32 = 2.4;
    pub const PAT: f32 = 2.2;
    pub const BELL: f32 = 2.6;
    pub const WHISTLE: f32 = 3.2;
    pub const STOKE: f32 = 2.0;
    /// how long after the bell the one who waits in place `n` looks up
    pub fn after_bell(n: usize) -> f32 { 0.25 + 0.11 * n as f32 }
    /// what of it calm mode's still picture depends on
    fn sig(&self, h: &mut impl std::hash::Hasher) { use std::hash::Hash; if self.bare > 0.0 || !(self.who.is_empty() && self.shows.is_empty()) { format!("{self:?}").hash(h); } }
    /// the same, by the workers' places in the scene
    fn cast(&self, ids: &[String], rw: &Rw) -> Acting {
        if self.who.is_empty() && self.shows.is_empty() { return Acting::default(); }
        // (a pat does not take its cup away)
        let (mut bits, mut moons) = (vec![None; ids.len()], vec![None; ids.len()]);
        for (id, b) in &self.who { if let Some(i) = ids.iter().position(|x| x == id) { if let Bit::Cup(v) = b { moons[i] = Some(*v); } else { bits[i] = Some(*b); } } }
        let blow = self.shows.iter().find_map(|s| if let Show::Whistle(u) = s { whistle_at(rw).map(|(x, y)| (x, y, *u)) } else { None });
        Acting { bits, moons, shows: self.shows.clone(), blow }
    }
}
/// [`Play`] as the drawing reads it.
#[derive(Clone, Default)]
struct Acting { bits: Vec<Option<Bit>>, /** who is put off, and how much of its moon is up */ moons: Vec<Option<f32>>, shows: Vec<Show>, /** the whistle: where it is, and how long ago it blew */ blow: Option<(f32, f32, f32)> }

/// how fast the whistle goes through the rooms (std px a second)
const SOUND: f32 = 150.0;
/// up over the first `a` of `n` seconds, down over the last `b`: 0..1..0
fn swell(s: f32, n: f32, a: f32, b: f32) -> f32 { sstep((s / a).clamp(0.0, 1.0)) * sstep(((n - s) / b).clamp(0.0, 1.0)) }
/// the engine's whistle, beside its boiler's pipe (its top)
fn whistle_at(rw: &Rw) -> Option<(f32, f32)> { rw.room(R::Engine).map(|q| { let (cx, top, _) = drum(q); (cx as f32 + 5.5, top as f32 - 5.0) }) }
/// where the porch's bell rings from (its middle); a narrow porch has no big bell, only its beam
fn bell_at(q: &Rm4) -> (f32, f32) { if q.x1 - q.x0 > 80 { (porch_bell_x(q) as f32 + 0.5, q.ceil as f32 + 8.0) } else { (porch_lamps(q)[0] as f32 + 0.5, q.ceil as f32 + 6.0) } }

/// Px by px: a letter a colour, a dot nothing.
type Pixels = &'static [&'static str];
/// a gloved hand reaching down, its fingers a little apart, its sleeve going up to the right
const HAND: [Pixels; 2] = [
    &["......sS", ".....cC.", "..wwwwg.", ".wwwwwg.", "wwgwwwg.", "wg.wgwg.", ".g.g.wg."],
    &["...............ssS", "..............ssSS", ".............ssSS.", "............cccC..", ".......hwwwwwwg...", "....hhwwwwwwwwwg..", "..hwwwwwwwwwwwwg..", ".hwwwwwwwwwwwwwg..", ".wwwdwwwwwwwwwwg..", "hwwdwwwdwwwwwwwg..", "wwgdwwwdwwwdwwg...", ".g.hwwgdwwwdwwg...", "...wwg.dwwg.wwg...", "....g...wg..wg....", ".........g........"],
];
const HEART: [Pixels; 2] = [&["a.a", "aab", ".b."], &[".aa.bb.", "awaabbb", "aaaaabb", ".aaabb.", "..abb..", "...b..."]];
/// the moon of one that is put off, with a star, on a round of night sky
const MOON: [Pixels; 2] = [&["..nnn..", ".nannn.", "naannsn", "naannnn", "naaannn", ".naaab.", "..nnn.."], &["....nnnn....", "..nnnnnnnn..", ".nnaannnnnn.", ".naabnnnnnn.", "nnaannnnsnnn", "naaannnsssnn", "naaabnnnsnnn", "nnaaabnnnnnn", ".naaaabbbnn.", ".nnnaaaabnn.", "..nnnnnnnn..", "....nnnn...."]];
const CUP: [Pixels; 2] = [&["wkw.", "wwwg", "bbb."], &["wkkkkw..", "wwwwwwgg", "wbbbbw.g", "wwwwwwgg", ".wwwwg..", "gggggggg"]];
/// a duck, looking right; what the seventh one wears
const DUCK: [Pixels; 2] = [&["...ll..", "...leo.", "l..ll..", "llllbb.", ".lbblb.", "..bbb.."], &["......llll...", ".....lwllll..", ".....lllell..", ".....lllllooo", ".....llllloO.", ".l....lllb...", ".ll..lllllb..", "llllllllllbb.", "lllbbbblllbb.", ".llbllllblbb.", ".bllbbbbllb..", "..bbbbbbbb..."]];
const CROWN: [Pixels; 2] = [&["y.y", "YYY"], &["y.y.y", "YYYYY"]];

impl Sc {
    fn pixels(&mut self, rows: [Pixels; 2], at: (f32, f32), a: f32, cols: &[(char, Rgb)]) { self.sprite(rows, at, (false, f32::MAX), a, cols); }
    /// ... looking the other way (`flip`), and nothing of it under `low` (std px)
    fn sprite(&mut self, rows: [Pixels; 2], (x, y): (f32, f32), (flip, low): (bool, f32), a: f32, cols: &[(char, Rgb)]) {
        let k = self.k as f32; let (x0, y0) = ((x * k).round() as i32, (y * k).round() as i32);
        for (j, r) in rows[(self.k == 2) as usize].iter().enumerate() { if (y0 + j as i32) as f32 >= low * k { break; } for (i, ch) in r.chars().enumerate() {
            let i = if flip { r.len() - 1 - i } else { i }; if let Some(c) = cols.iter().find(|c| c.0 == ch) { self.cv.blend(x0 + i as i32, y0 + j as i32, c.1, a); } } }
    }
    fn bit(&self, i: usize) -> Option<Bit> { self.play.bits.get(i).copied().flatten() }
    /// whether worker `i` was put off (it was not answered)
    fn put_off(&self, i: usize) -> bool { self.play.moons.get(i).is_some_and(|m| m.is_some()) }

    /// The pose a worker is about to be drawn in, with what it does for you in it. Its feet stay
    /// in their place: it only goes up and down.
    fn played(&self, g: &Sg, mut pz: Pz, dx: f32, mut dy: f32) -> (Pz, f32, f32) {
        // the whistle passes: a hop, its knees bent before and after
        if let Some((x, y, s)) = self.play.blow.filter(|_| !pz.shut) {
            let u = (s - (g.x - x).hypot(g.y - 8.0 - y) / SOUND) / 0.62;
            if (0.0..1.0).contains(&u) { if !(0.16..0.86).contains(&u) { pz.sq = 1; } else { let v = (u - 0.16) / 0.7; dy -= 3.0 * 4.0 * v * (1.0 - v); pz.up = true; pz.mo = 1; } }
        }
        match self.bit(g.i) {
            Some(Bit::Wave(s)) if (0.0..Play::WAVE).contains(&s) => {
                let v = swell(s, Play::WAVE, 0.3, 0.4);
                // (its left arm: the right one has the bell or the letter)
                let to = 270.0 + 24.0 * (s * 9.0).sin(); let la = pz.la as f32 + (to - pz.la as f32) * v; pz.la = (la / 8.0).round() as i16 * 8;
                if v > 0.4 { (pz.up, pz.shut, pz.dn) = (true, false, false); (pz.lid, pz.mo, pz.gaze) = (3, 3, 0); }
                let h = s / 0.42; if h < 1.0 { dy -= 2.0 * 4.0 * h * (1.0 - h); }
            }
            Some(Bit::Pat(s)) if (0.0..Play::PAT).contains(&s) => {
                let down = pat_down(s); if down > 0.55 { pz.sq = 1; }
                if (0.3..Play::PAT - 0.2).contains(&s) { (pz.shut, pz.lid, pz.mo) = (false, 3, 3); (pz.up, pz.dn) = (false, false); if down > 0.5 { pz.tip = 0; } }
                // after the last pat it looks up at whoever that was
                if s > 1.55 { pz.lid = 0; pz.up = true; }
            }
            _ => {}
        }
        (pz, dx, dy)
    }

    /// the top of worker `i`'s head as it stands, sits or lies (std px), and how much it lies
    fn head_at(&self, cx: &Cx, i: usize) -> Option<(f32, f32, f32)> {
        let a = &cx.ats[i]; if a.st == St::Out { return None; }
        let off = a.dact == Act::Work && matches!(cx.ags[i].prob, Prob::Limit(_) | Prob::Compact);
        let (up, lie) = if a.st == St::Parked && !off { let seat = cx.sim.kind(a.room, a.spot); lift_of(seat, loop_of(seat, a.dact, a.dac), a.grip) } else { (0.0, 0.0) };
        Some((a.x, a.y - up - 16.0 + 7.0 * lie, lie))
    }

    /// Behind the workers: a room with its lights out keeps what comes in from outside.
    fn play_back(&mut self, cx: &Cx) {
        for s in self.play.shows.clone() { if let Show::Dark(i, v) = s && let Some(q) = cx.rw.rooms.get(i) {
            let (x0, x1) = (q.x0 as f32 + 2.0, q.x1 as f32 - 2.0);
            self.each((q.x0 + 2, q.ceil + 2, q.x1 - 2, q.fy), |p, x, _, _, _| { let e = ((x - x0).min(x1 - x) / 5.0).clamp(0.0, 1.0); let g = (p[0] + p[1] + p[2]) / 3.0; let n = [g * 0.16 + 5.0, g * 0.20 + 7.0, g * 0.34 + 16.0]; *p = mix(*p, n, v * 0.88 * e); });
        } }
    }
    /// whether a room's lamps are out
    fn lamps_out(&self, q: &Rm4, rw: &Rw) -> bool { self.play.shows.iter().any(|s| matches!(s, Show::Dark(i, v) if *v > 0.5 && rw.rooms.get(*i).is_some_and(|r| r.r == q.r))) }
    /// how far over the porch's bell hangs (std px), when it was you who rang it
    fn bell_swing(&self) -> Option<i32> { self.play.shows.iter().find_map(|s| if let Show::Bell(u) = s { (*u < Play::BELL).then(|| ((u * 6.5).sin() * 2.6 * (1.0 - u / Play::BELL)).round() as i32) } else { None }) }

    /// In front of everyone.
    fn play_front(&mut self, cx: &Cx) {
        for s in self.play.shows.clone() { match s {
            Show::Bell(u) => if let Some(q) = cx.rw.room(R::Front) { let (x, y) = bell_at(q); for j in 0..4 { self.ring_out((x, y), (u - 0.16 * j as f32) * 34.0, 44.0, 0.75, (q.x0 + 2, q.ceil + 2, q.x1 - 2, q.fy), 1.0); } },
            Show::Whistle(u) => self.blast(cx, u),
            Show::Stoke(i, u) => self.stoke(cx, i, u),
            Show::Duck(..) | Show::Dark(..) => {}
        } }
        // (the ducks of the far row first)
        if let Some(q) = cx.rw.room(R::Lounge) { for far in [true, false] { for s in self.play.shows.clone() { if let Show::Duck(n, u, left) = s && duck_place(n).1 == far { self.a_duck(q, n, u, left); } } } }
        for i in 0..self.play.bits.len() { let Some(at) = self.head_at(cx, i) else { continue };
            if let Some(v) = self.play.moons[i] { self.cup_and_moon(cx, i, at, v); }
            if let Some(Bit::Pat(s)) = self.play.bits[i] { self.patted(cx, i, s, at); } }
    }

    /// Sound, going out from a point: a thin broken ring `r` across, gone at `far`.
    fn ring_out(&mut self, (x, y): (f32, f32), r: f32, far: f32, a: f32, (x0, y0, x1, y1): (i32, i32, i32, i32), flat: f32) {
        if r <= 2.0 || r >= far { return; } let a = a * (1.0 - r / far).powf(1.3); if a < 0.02 { return; }
        let n = (r * 6.3 * self.k as f32) as i32;
        for j in 0..n { let (s, c) = (j as f32 / n as f32 * std::f32::consts::TAU).sin_cos(); let (px, py) = (x + c * r, y + s * r * flat);
            if px < x0 as f32 || px >= x1 as f32 || py < y0 as f32 || py >= y1 as f32 || (j * 24 / n) % 3 == 2 { continue; }
            self.fpa(px, py, hx(0xf2ecdc), a); }
    }

    /// The whistle: a jet of steam that spreads under the ceiling, and its note going round.
    fn blast(&mut self, cx: &Cx, s: f32) {
        let Some((x, y)) = whistle_at(cx.rw) else { return }; let Some(q) = cx.rw.room(R::Engine) else { return };
        let (top, bot) = (cx.rw.tiers[0].0, cx.rw.boil.1);
        for j in 0..3 { self.ring_out((x, y), (s - 0.09 * j as f32) * SOUND, 330.0, 0.5 - 0.13 * j as f32, (1, top, cx.rw.w - 1, bot), 1.0); }
        // steam: out of it while it blows, up, along the beam, then thin air
        let k = self.k as f32;
        for j in 0..26 { let born = j as f32 * 0.05; let u = (s - born) / (1.0 + 0.6 * hsh(j, 611)); if !(0.0..1.0).contains(&u) { continue; }
            let side = if hsh(j, 612) > 0.45 { 1.0 } else { -1.0 }; let go = u.powf(0.7) * (12.0 + 24.0 * hsh(j, 613));
            let (px, py) = (x + side * go, (y - 2.0 + 5.0 * u * hsh(j, 614)).max(q.ceil as f32 + 3.0)); let r = 1.2 + 3.4 * u; let a = 0.55 * (1.0 - u) * (u * 8.0).min(1.0);
            for yy in ((py - r) * k) as i32..=((py + r) * k) as i32 { for xx in ((px - r) * k) as i32..=((px + r) * k) as i32 { let (fx, fy) = ((xx as f32 + 0.5) / k, (yy as f32 + 0.5) / k); if fx < (q.x0 + 2) as f32 || fx > (q.x1 - 2) as f32 || fy < (q.ceil + 2) as f32 { continue; }
                let d = (fx - px).hypot(fy - py) / r; if d < 1.0 { self.cv.blend(xx, yy, mix(hx(0xb8c4d4), hx(0xf6f8fa), 0.5 - (fy - py) / r * 0.5), a * (1.0 - d * d)); } } } }
    }

    /// A log goes into core `i`'s kiln: the fire leaps, sparks fly out of its mouth and its neck.
    fn stoke(&mut self, cx: &Cx, i: usize, s: f32) {
        let ks = kilns(cx.rw, cx.m.cores.iter().map(|c| c.0)); let Some(kn) = ks.get(i) else { return };
        let (x, foot, open) = (kn.cx(), kn.foot as f32, kn.open as f32); let one = 1.0 / self.k as f32;
        // the log, end over end from above
        let u = s / 0.5; if u < 1.0 { let (lx, ly) = (x + 7.0 * (1.0 - u), foot - open * 0.4 - 11.0 * (1.0 - u * u)); let up = ((s * 14.0) as i32) % 2 == 0; let (w, h) = if up { (1.0, 3.0) } else { (3.0, 1.0) };
            self.fra(lx - w / 2.0, ly - h / 2.0, lx + w / 2.0, ly + h / 2.0 + one, hx(0x8a6a58), 1.0); self.fra(lx - w / 2.0, ly - h / 2.0, lx + w / 2.0, ly - h / 2.0 + one, hx(0xb89484), 1.0); return; }
        let v = s - 0.5; let leap = swell(v, Play::STOKE - 0.5, 0.12, 1.2);
        self.each((kn.x, kn.foot - kn.open, kn.x + kn.w, kn.foot), |p, px, py, _, _| { if kn.in_mouth(px, py, 0.0) <= 1.0 { let up = (foot - py) / open; let f = leap * (1.15 - up + 0.25 * (px * 2.0 + v * 22.0).sin()).clamp(0.0, 1.0); *p = mix(*p, if f > 0.75 { hx(0xffeee8) } else if f > 0.4 { hx(0xff8a90) } else { hx(0xd03c58) }, f * 0.9); } });
        // (its light on the brick round it, thinning out to nothing)
        let (my, r) = (foot - open * 0.5, 14.0); self.each(((x - r) as i32, (my - r) as i32, (x + r) as i32 + 1, kn.foot), |p, px, py, _, _| { let u = 1.0 - (px - x).hypot(py - my) / r; if u > 0.0 { let a = 0.38 * leap * u * u; *p = [p[0] + 224.0 * a, p[1] + 96.0 * a, p[2] + 122.0 * a].map(|v| v.min(255.0)); } });
        for j in 0..14 { let w = v / (0.7 + 0.6 * hsh(j, 621)); if w >= 1.0 { continue; }
            let (from, vx, vy) = if j % 3 == 0 { (kn.top as f32, (hsh(j, 622) - 0.5) * 8.0, 9.0) } else { (foot - open * 0.6, (hsh(j, 622) - 0.5) * 26.0, 13.0 * hsh(j, 623) + 5.0) };
            let (px, py) = (x + vx * w, from - vy * w * (2.0 - w * 1.3)); self.fpa(px, py, mix(hx(0xfff0ec), hx(0xe0506a), w), 1.0 - w * w); }
    }

    /// Duck `n`: down from the beam, a splash, a long bob; at last it puts its head down and is off.
    fn a_duck(&mut self, q: &Rm4, n: i32, s: f32, left: f32) {
        const COAT: [(u32, u32); 6] = [(0xd8e4ea, 0xf8fcff), (0x5aa8a0, 0x8ad8cc), (0xa888c8, 0xd0b4ec), (0x6a92c8, 0x9cc0f0), (0xd08aa4, 0xf4b8cc), (0x7ab07a, 0xa8dca0)];
        let (x0, x1, f) = (q.x0 as f32 + 8.0, q.x1 as f32 - 12.0, q.fy as f32); let one = 1.0 / self.k as f32; let king = n % 7 == 6;
        let (body, light) = if king { (hx(0x5a4a86), hx(0x8474b8)) } else { let c = COAT[(n % 7) as usize]; (hx(c.0), hx(c.1)) };
        // each in its own stretch of the water, drifting a little; every other one further out
        let (at, far) = duck_place(n); let home = x0 + (x1 - x0) * at; let f = if far { f - 1.5 } else { f };
        let drop = 0.8; let wet = (s - drop).max(0.0); let side = if hsh(n, 631) > 0.5 { 1.0 } else { -1.0 };
        let sway = (wet * 0.22).sin(); let x = (home + side * 0.03 * (x1 - x0) * sway).clamp(x0, x1); let line = f - 1.0;
        let y = if s < drop { let u = s / drop; let a = q.ceil as f32 + 6.0; a + (line - a) * u * u } else { let dip = (-wet * 2.6).exp() * (wet * 9.0).cos() * 1.6; line + dip - if (wet * 1.1 + n as f32).sin() > 0.35 { one } else { 0.0 } };
        let gone = (1.0 - left / 1.1).clamp(0.0, 1.0); let y = y + 6.0 * gone * gone;
        let back = (wet * 0.22).cos() * side < 0.0; let bx = (x / one).floor() * one;
        // (nothing of it shows under the water's line)
        let low = if s < drop { f32::MAX } else { f + WATER.2 as f32 };
        self.sprite(DUCK, (bx, y - 5.0), (back, low), 1.0, &[('l', light), ('b', body), ('w', mix(light, WHITE, 0.6)), ('o', hx(0xe89070)), ('O', hx(0xb86858)), ('e', INK)]);
        if king { let (w, all) = if self.k == 2 { (2.5, 6.5) } else { (3.0, 7.0) }; let at = if self.k == 2 { 3.0 } else { 2.0 }; self.sprite(CROWN, (bx + if back { all - at - w } else { at }, y - if self.k == 2 { 6.0 } else { 7.0 }), (back, low), 1.0, &[('y', hx(0xf4ecc8)), ('Y', hx(0xd8cc98))]); }
        if s < drop { return; }
        let b = (q.x0 + 3, q.x1 - 3, q.fy + WATER.1, q.fy + WATER.2); self.fra(bx - 0.5, line + 1.0, bx + 5.5, line + 1.0 + one, FOAM, 0.6 * (1.0 - gone));
        for j in 0..3 { let u = (wet - 0.14 * j as f32) / 1.1; if (0.0..1.0).contains(&u) { self.rw_ring((x + 2.5, line), 2.0 + 13.0 * u, 0.9 * (1.0 - u), b); } }
        for j in 0..9 { let u = wet / (0.45 + 0.3 * hsh(j, 632)); if u < 1.0 { let vx = (hsh(j, 633) - 0.5) * 15.0; self.fpa(x + 2.5 + vx * u, line - 9.0 * (0.5 + hsh(j, 634)) * 2.0 * u * (1.0 - u), FOAM, 1.0 - u * u); } }
        if gone > 0.0 { self.rw_ring((x + 2.5, line), 2.0 + 8.0 * gone, 0.7 * (1.0 - gone), b); }
    }

    /// A hand comes down and pats worker `i`'s head three times; what it thinks of that floats up.
    fn patted(&mut self, cx: &Cx, i: usize, s: f32, (x, y, lie): (f32, f32, f32)) {
        if !(0.0..Play::PAT).contains(&s) { return; }
        let come = sstep((s / 0.3).clamp(0.0, 1.0)); let go = sstep(((s - 1.5) / 0.5).clamp(0.0, 1.0)); let a = come * (1.0 - go); let hd = self.k == 2;
        let hy = y - 6.5 - 5.0 * (1.0 - come) - 6.0 * go - 2.5 * (1.0 - pat_down(s)) + lie;
        self.pixels(HAND, (x - 3.6, hy), a, &[('w', hx(0xf4f0e4)), ('h', WHITE), ('g', hx(0xc4b8b4)), ('d', hx(0x9a8c94)), ('c', hx(0x8a78a8)), ('C', hx(0x6a5888)), ('s', hx(0x4c5c94)), ('S', hx(0x34406c))]);
        // by who it is: petals, a leaf or two, spores, dew
        let col = match kind_of(cx.ags[i].s.agent) { Kind::Marigold => [hx(0xf0b8c8), hx(0xf8dce0)], Kind::Flytrap => [hx(0x6ab86a), hx(0xa4e08c)], Kind::Mushroom => [hx(0xa890d8), hx(0xdccaf8)], Kind::Sundew => [hx(0x7cc8e0), hx(0xd0f4fc)] };
        for n in 0..3 { let t0 = 0.36 + 0.42 * n as f32; for j in 0..4 { let u = (s - t0) / (0.8 + 0.3 * hsh(j + n * 4, 641)); if !(0.0..1.0).contains(&u) { continue; }
            let d = if j % 2 == 0 { -1.0 } else { 1.0 }; let (px, py) = (x + d * (4.0 + 5.0 * u.powf(0.6) * (0.6 + hsh(j + n * 4, 642))) + (u * 7.0 + j as f32).sin() * 0.7, y + 3.0 - 5.0 * u * (1.6 - u * 2.0)); let c = col[(j as usize + n as usize) % 2];
            self.fpa(px, py, c, 1.0 - u * u); if hd { self.fpa(px + 0.5, py, mix(c, INK, 0.2), 0.9 * (1.0 - u * u)); } } }
        // a heart, beside its head (asleep: it stays asleep, and smiles)
        let u = (s - 0.95) / 1.2; if (0.0..1.0).contains(&u) { let a = (u * 6.0).min(1.0) * (1.0 - u).min(0.35) / 0.35; self.pixels(HEART, (x + 6.0 + (u * 5.0).sin() * 0.8, y + 1.0 - 7.0 * sstep(u)), a, &[('a', hx(0xf090b4)), ('b', hx(0xc45c8c)), ('w', hx(0xffe4ee))]); }
    }

    /// Put off: a moon over its shoulder, `v` of it, and a cup that steams by its side. Neither while it still
    /// stands in the porch's line, where they would be over a neighbour.
    fn cup_and_moon(&mut self, cx: &Cx, i: usize, (x, y, lie): (f32, f32, f32), v: f32) {
        let a = &cx.ats[i]; let t = self.t as f32; let bob = if self.calm { 0.0 } else { (t * 1.1).sin() * 0.5 };
        let v = if a.st == St::Parked && a.room == R::Front { v * (1.0 - a.grip) } else { v }; if v <= 0.0 { return; }
        self.pixels(MOON, (x - 12.5, y - 2.0 + bob), v, &[('a', hx(0xf6f4ea)), ('b', hx(0xb0bae6)), ('n', hx(0x1c2450)), ('s', hx(0xc4d4ff))]);
        if a.st != St::Parked || a.room == R::Front || lie > 0.5 { return; }
        // (in the water the cup floats on its saucer; it has it once it has settled)
        let v = v * a.grip; let (cxx, cy) = (x + 5.0, y + 11.0 - if self.k == 2 { 0.0 } else { 0.5 }); self.pixels(CUP, (cxx, cy), v, &[('w', hx(0xe8ecf4)), ('g', hx(0x98a0b8)), ('b', hx(0x6a8cc8)), ('k', hx(0x4a3840))]);
        for j in 0..3 { let u = if self.calm { 0.2 + 0.25 * j as f32 } else { (t * 0.45 + j as f32 / 3.0).fract() }; self.fpa(cxx + 1.5 + (u * 6.0 + j as f32 * 2.0).sin() * 0.8, cy - 0.5 - 5.0 * u, hx(0xf0f4f8), 0.6 * v * (1.0 - u) * (u * 5.0).min(1.0)); }
    }
}
/// where in the water duck `n` is, from the one wall to the other (0..1), and whether it is in the far row: seven
/// places, so no two are in one
fn duck_place(n: i32) -> (f32, bool) { let i = [3, 5, 1, 4, 2, 6, 0][n.rem_euclid(7) as usize]; (i as f32 / 6.0 * 0.94 + 0.03, i % 2 == 1) }
/// how far down the patting hand is (0 off, 1 on the head): three pats
fn pat_down(s: f32) -> f32 { let u = (s - 0.22) / 0.42; if (0.0..3.0).contains(&u) { (u.fract() * std::f32::consts::PI).sin().powf(0.8) } else { 0.0 } }

// ------------------------------------------------------------ what can be pointed at
/// A thing in the scene that answers a click, or says something when you point at it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Thing {
    Kiln(usize),
    /// the still: an hour's vial; the flask (today)
    Hour(usize),
    Flask,
    /// the memory vein, the swap's cistern, the GPU's crystals
    Vein,
    Cistern,
    Gems,
    Bell,
    Whistle,
    Spring,
    /// a lamp, by its room; a room, by its name on the beam
    Lamp(usize),
    Room(usize),
}
/// std px: x0, y0, x1, y1
pub(crate) type Place = (i32, i32, i32, i32);

impl Live {
    /// Kilns for a machine of these cores, on the line as it is now.
    fn hearths(&mut self, fam: (usize, usize)) {
        self.fam = fam; self.share = self.rw.as_ref().map_or(1, |rw| kiln_share(rw, fam));
        self.cores = kiln_cores(fam, self.share).iter().map(|k| k.0).collect();
    }
    /// The cores kiln `i` burns for: the first and the one past the last, the fast ones first.
    pub fn kiln_cores(&self, i: usize) -> Option<(usize, usize)> { kiln_cores(self.fam, self.share).get(i).map(|k| (k.1, k.2)) }
    /// Everything that can be pointed at and where, the small things first.
    pub fn things(&self) -> Vec<(Thing, Place)> {
        let Some(rw) = self.rw.as_ref() else { return vec![] };
        let mut v = vec![];
        if let Some(q) = rw.room(R::Front).filter(|q| q.x1 - q.x0 > 80) { let x = porch_bell_x(q); v.push((Thing::Bell, (x - 5, q.ceil + 2, x + 6, q.ceil + 13))); }
        if let Some((x, y)) = whistle_at(rw) { let (x, y) = (x as i32, y as i32); v.push((Thing::Whistle, (x - 15, y - 1, x + 6, y + 22))); }
        for (i, q) in rw.rooms.iter().enumerate() {
            for (x, y, _) in lamps(q) { v.push((Thing::Lamp(i), (x - 4, y - 2, x + 5, y + 4))); }
            match q.r { R::Front => for x in porch_lamps(q) { v.push((Thing::Lamp(i), (x - 3, q.ceil + 4, x + 4, q.ceil + 10))); }, R::Engine => for x in engine_lamps(q) { v.push((Thing::Lamp(i), (x - 3, q.ceil + 3, x + 4, q.ceil + 10))); }, R::Lounge => v.push((Thing::Lamp(i), (q.x0 + 5, q.ceil + 8, q.x0 + 12, q.ceil + 16))), _ => {} }
            if let Some((b, _)) = self.ground.boards.iter().find(|b| b.0.r == q.r) { let [x0, y0, x1, y1] = b.rect(); v.push((Thing::Room(i), (x0, y0, x1, y1))); }
            if q.r == R::Lounge { v.push((Thing::Spring, (q.x0 + 3, q.fy + WATER.0, q.x1 - 3, q.fy + WATER.2 + 1))); }
        }
        if rw.mech { for (i, kn) in kilns(rw, self.cores.iter().copied()).iter().enumerate() { v.push((Thing::Kiln(i), (kn.x, kn.top, kn.x + kn.w, kn.foot + 5))); }
        let (x0, x1, y0, y1) = cistern(rw); v.push((Thing::Cistern, (x0 - 2, y0 - 2, x1 + 2, y1 + 6)));
        let (x0, x1) = gem_at(rw); v.push((Thing::Gems, (x0, gem_top(rw), x1, hearth(rw) + 5))); }
        if rw.still { let s = still_at(rw); for h in 0..24 { let x = s.x + h as i32 * s.pitch; v.push((Thing::Hour(h), (x, s.top, x + s.pitch, s.foot + 2))); }
        v.push((Thing::Flask, ((s.f.0 - s.r.0) as i32, (s.f.1 - s.r.1) as i32 - 3, (s.f.0 + s.r.0) as i32 + 1, (s.f.1 + s.r.1) as i32 + 1))); }
        if rw.vein { let y = Sc::vein_y(rw); v.push((Thing::Vein, (4, y - 2, rw.vault.0, y + 6))); }
        v
    }
    /// What is at (x, y) (std px of the scene).
    pub fn thing_at(&self, x: i32, y: i32) -> Option<(Thing, Place)> { self.things().into_iter().find(|(_, r)| x >= r.0 && x < r.2 && y >= r.1 && y < r.3) }
    /// Room `i`: its name, and who is in their place there.
    pub fn room_of(&self, i: usize, t: f64) -> Option<(&'static str, Vec<&str>)> {
        let (q, sim) = (self.rw.as_ref()?.rooms.get(i)?, self.sim.as_ref()?);
        Some((q.name, (0..self.ids.len()).filter(|&j| { let a = sim.at(j, t); a.st == St::Parked && a.room == q.r }).map(|j| self.ids[j].as_str()).collect()))
    }
}

// ------------------------------------------------------------ light on some, night on the rest
/// How lit each std px under the crust is (0 the night, 1 its own colours).
pub(crate) struct Shade { w: i32, y0: i32, h: i32, dark: f32, lit: Vec<f32> }

impl Shade {
    /// `pools`: where light falls (the middle of it, how far it reaches, how strong); `dark`: how
    /// far the rest is let down.
    pub fn new((w, y0, h): (i32, i32, i32), pools: &[(f32, f32, f32, f32)], dark: f32) -> Shade {
        let mut lit = vec![0.0f32; (w * (h - y0).max(0)) as usize];
        for &(x, y, r, a) in pools { for yy in ((y - r) as i32).max(y0)..=((y + r) as i32).min(h - 1) { for xx in ((x - r) as i32).max(0)..=((x + r) as i32).min(w - 1) {
            let d = ((xx as f32 + 0.5 - x) / r).hypot((yy as f32 + 0.5 - y) / r); if d >= 1.0 { continue; }
            let v = &mut lit[((yy - y0) * w + xx) as usize]; *v = v.max(a * sstep(((1.0 - d) / 0.42).min(1.0))); } } }
        Shade { w, y0, h, dark, lit }
    }
    /// How strongly what is at (x, y) shows, 0..1.
    pub fn at(&self, x: i32, y: i32) -> f32 {
        if y < self.y0 || y >= self.h || x < 0 || x >= self.w { return 1.0; }
        1.0 - self.dark * (1.0 - self.lit[((y - self.y0) * self.w + x) as usize])
    }
    /// The night itself: cooler and darker, the edge of each pool of light a few dithered steps.
    pub fn fall(&self, cv: &mut Canvas, k: i32) {
        const B: [[f32; 4]; 4] = [[0.0, 8.0, 2.0, 10.0], [12.0, 4.0, 14.0, 6.0], [3.0, 11.0, 1.0, 9.0], [15.0, 7.0, 13.0, 5.0]];
        // (kept above 0.3: what is in the dark can still be read)
        let night = [0.26f32, 0.30, 0.46]; let cw = cv.w;
        for y in (self.y0 * k).max(0)..(self.h * k).min(cv.h) { let edge = (((y / k - self.y0) as f32 + 1.0) / 8.0).min(1.0) * self.dark;
            let row = &mut cv.px[(y * cw) as usize..((y + 1) * cw) as usize]; let lit = &self.lit[((y / k - self.y0) * self.w) as usize..];
            for x in 0..cw.min(self.w * k) { let l = lit[(x / k) as usize]; if l >= 0.999 { continue; }
                let l = if l <= 0.0 { 0.0 } else { ((l * 5.0 + B[(y & 3) as usize][(x & 3) as usize] / 16.0).floor() / 5.0).min(1.0) }; let a = edge * (1.0 - l); let p = &mut row[x as usize];
                for c in 0..3 { p[c] *= 1.0 - a * (1.0 - night[c]); } } }
    }
}

#[cfg(test)]
mod play_tests {
    use super::*;

    #[test]
    fn patterns_are_whole() {
        for two in [HAND, HEART, MOON, CUP, DUCK, CROWN] { for p in two { assert!(p.iter().all(|r| r.len() == p[0].len()), "{p:?}"); } }
    }

    #[test]
    fn seven_ducks_have_a_place_each() {
        let mut v: Vec<(f32, bool)> = (0..7).map(duck_place).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(v.windows(2).all(|w| w[1].0 - w[0].0 > 0.15 && w[0].1 != w[1].1), "in two rows, none behind another: {v:?}");
    }

    /// Nobody jumps: what the bell, the whistle and a pat add to a pose starts and ends at
    /// nothing, and never goes far in a frame.
    #[test]
    fn what_a_worker_does_for_you_starts_and_ends_at_rest() {
        let mut s = Sc::new(120, 40, 2, false, 10.0);
        let g = Sg { i: 0, kind: Kind::Marigold, look: Look::default(), dye: dye(NO_HUE), glim: Glim::PLAIN, x: 60.0, y: 60.0, t: 10.0, b: 10.0, vig: 0.5, seed: 7, lf: life(7, 10.0, true, false), meet: 0, low: false, alpha: 1.0, grip: 1.0, seat: Seat::Stand, spot: 0, rise: 0, face: 0, pass: 0, hot: false };
        let mut was: Option<f32> = None;
        for (n, len) in [(0, Play::WAVE), (1, Play::PAT), (2, Play::WHISTLE)] {
            for f in 0..=((len + 0.4) * 60.0) as i32 {
                let u = f as f32 / 60.0 - 0.1;
                s.play.bits = vec![match n { 0 => Some(Bit::Wave(u)), 1 => Some(Bit::Pat(u)), _ => None }];
                s.play.blow = (n == 2).then_some((10.0, 60.0, u));
                let (pz, dx, dy) = s.played(&g, STAND, 0.0, 0.0);
                assert_eq!(dx, 0.0, "its feet keep their place");
                assert!((-3.01..=0.0).contains(&dy));
                if let Some(w) = was { assert!((dy - w).abs() <= 1.0, "{n} at {u}: {w} to {dy}"); }
                was = Some(dy);
                if !(0.0..len).contains(&u) { assert!(pz == STAND && dy == 0.0, "{n} at {u}: at rest"); }
            }
        }
    }

    #[test]
    fn the_night_falls_only_where_there_is_no_light() {
        let mut cv = Canvas::new(40, 40); cv.px.fill([100.0, 100.0, 100.0]);
        Shade::new((40, 10, 40), &[(20.0, 26.0, 10.0, 1.0)], 1.0).fall(&mut cv, 1);
        let at = |x: i32, y: i32| cv.px[(y * 40 + x) as usize][0];
        assert_eq!((at(20, 26), at(5, 5)), (100.0, 100.0), "lit, and over the crust");
        assert!((20.0..40.0).contains(&at(2, 38)), "dim, but there: {}", at(2, 38));
    }
}
