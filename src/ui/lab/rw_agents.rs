// ================================================================ the Rootworks — the agents: their life, and what each one does
// Every parked agent breathes, blinks, sways its sprout and now and then glances aside or
// fidgets (`Life`), on its own phase (hashed from its id, so a change of seat never brings two
// into step). On top of that each kind of work has its own loop, readable at sprite size, with
// the face always clear of props: what it does is keyed by its activity, and its seat (`Seat`)
// gives it the furniture. An agent is drawn in three passes: its sprite (unlit, toned), the
// things it handles (lit with the room), and what gives light (sparks, rings, Zzz).
const PAPER: Rgb = hx(0xf0ead8);
const PAPER_SH: Rgb = hx(0xc8c0aa);
const INKLINE: Rgb = hx(0x8a8878);
const SPARK: [Rgb; 2] = [hx(0xe8f0ff), hx(0xf8f0c0)];
const FLASH: Rgb = hx(0xc8405a);
const DREAM: Rgb = hx(0xdfe6ff);
const SMOKE: Rgb = hx(0x8a8a90);
const CHECK: Rgb = hx(0x8acb6a);

/// 0..1 from an agent's seed and a number
fn ah(seed: u32, n: i64) -> f32 { hsh(seed as i32, (n as i32).wrapping_mul(7919) ^ 0x2b5) }
/// an agent's seed, from its id (never its index: a new seat never changes it)
pub(crate) fn seed_of(id: &str) -> u32 { id.bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193)) }
/// a loop of `per` seconds on an agent's own phase: (which loop, how far through 0..1)
fn lp(t: f64, per: f64, seed: u32, salt: i64) -> (i64, f32) { let tt = t + ah(seed, salt) as f64 * per; let n = (tt / per).floor(); (n as i64, ((tt - n * per) / per) as f32) }
/// A loop's period for the agent at seat `spot` (its seed jitters it a little): every seat of a
/// room has its own, at least 1½% from any other, so neighbours never lock step (three hammers
/// up at once come round on no fixed beat).
fn jper(base: f64, seed: u32, spot: usize, salt: i64) -> f64 { base * (0.86 + 0.024 * (spot % 12) as f64 + 0.009 * ah(seed, salt + 7000) as f64) }

/// What every parked agent does whatever its work: breath (a squash, `sq` sprite px), blinks,
/// a sprout that sways (`tip`), now and then a glance aside, and a rare fidget (1 a stretch,
/// 2 a scratch of the head, 3 its glasses pushed up; `fu` how far through).
#[derive(Clone, Copy, Default)]
struct Life { sq: i8, tip: i8, blink: bool, glance: bool, fidget: u8, fu: f32 }
fn life(seed: u32, t: f64, hd: bool, nap: bool) -> Life {
    let mut l = Life::default();
    // breath: a squash every 2.6–3.2 s (napping: every 4 s, deeper)
    let per = if nap { 4.0 } else { 2.6 + 0.6 * ah(seed, 1) as f64 };
    let w = (t + ah(seed, 2) as f64 * per).rem_euclid(per); let win = if nap { 1.6 } else { 0.8 };
    if w < win { let u = w / win; l.sq = match (hd, nap) { (true, true) => [1, 2, 3, 3, 2, 1][(u * 6.0) as usize % 6], (true, false) | (false, true) => if u < 0.25 || u >= 0.75 { 1 } else { 2 }, (false, false) => 1 }; }
    if nap { return l; }
    // blinks: at a hashed moment of each 4.2 s, a fifth of them double
    let tt = t + ah(seed, 3) as f64 * 4.2; let n = (tt / 4.2).floor(); let w = tt - n * 4.2; let b = 0.3 + ah(seed, n as i64) as f64 * 3.2;
    l.blink = (w >= b && w < b + 0.25) || (ah(seed, n as i64 + 7777) < 0.2 && w >= b + 0.45 && w < b + 0.7);
    // the sprout follows through, out of phase with the breath
    let v = (std::f64::consts::TAU * (t / 3.3 + ah(seed, 4) as f64)).sin(); l.tip = if v > 0.55 { 1 } else if v < -0.55 { -1 } else { 0 };
    // a glance aside for 1.2 s in every 9
    let (n, u) = lp(t, 9.0, seed, 5); let st = 0.1 + ah(seed, n + 300) * 0.7; l.glance = u >= st && u < st + 1.2 / 9.0;
    // a fidget for half a second in every 27
    let (n, u) = lp(t, 27.0, seed, 6); let st = ah(seed, n + 600) * 0.96;
    if u >= st && u < st + 0.5 / 27.0 { l.fidget = 1 + (ah(seed, n + 900) * 3.0) as u8 % 3; l.fu = (u - st) * 54.0; if l.fidget == 3 && !hd { l.fidget = 2; } }
    l
}

/// one agent being drawn: where its feet are (std px), its clock (wall time), seed and life
struct Sg { i: usize, kind: Kind, /** its own look, its scarf's tones */ look: Look, dye: [Rgb; 5], /** the light it stands in */ glim: Glim, x: f32, y: f32, t: f64, /** its own clock (it runs with how hard it works) and how hard, 0 to 1 */ b: f64, vig: f32, seed: u32, lf: Life, /** the side its neighbour is on, while the two look at each other */ meet: i8, /** its context is all but full */ low: bool, alpha: f32, grip: f32, seat: Seat, /** its seat's number in its room, how high it is, which way the body faces there */ spot: usize, rise: i32, face: i8, pass: u8, /** in the bottom tier with the kilns at level 2 or more: it fans itself */ hot: bool }
/// a loop's period for agent `g` at its seat
fn lper(base: f64, g: &Sg, salt: i64) -> f64 { jper(base, g.seed, g.spot, salt) }

/// On the move, `p` of the way round a pair of steps (0 to 1), facing `d`. Walking is a toddle:
/// short arms held close, small steps, the weight going from foot to foot (the body tips toward
/// the one it stands on and rises over it), the sprout and the scarf coming along behind.
fn going(k: Ek, d: i8, p: f32, hd: bool) -> Pz {
    let w = (p * std::f32::consts::TAU).sin(); let f = ((p * 4.0) as usize) % 4;
    match k {
        Ek::Walk => {
            // a foot swings forward through its half of the round, and is carried back through the other
            let foot = |q: f32| -> (i8, i8) { let q = q.rem_euclid(1.0); let r = if hd { 3.0 } else { 1.0 }; if q < 0.5 { let u = q * 2.0; (((-r + 2.0 * r * sstep(u)) * d as f32).round() as i8, ((u * std::f32::consts::PI).sin() * if hd { 2.0 } else { 1.0 }).round() as i8) } else { (((r - 4.0 * r * (q - 0.5)) * d as f32).round() as i8, 0) } };
            let high = w.abs() > 0.55;
            Pz { gaze: d, turn: d, stub: true, la: if high { 132 } else { 126 }, ra: if high { 48 } else { 54 }, fl: foot(p), fr: foot(p + 0.5),
                sq: if hd { if high { -1 } else if w.abs() < 0.2 { 1 } else { 0 } } else if high { -1 } else { 0 },
                lean: if hd { (w * 1.4).round() as i8 } else { 0 }, tip: if high { -d } else { 0 }, sw: if d == 0 { (w * 1.2).round() as i8 } else { -d * if w > 0.0 { 3 } else { 2 } }, ..STAND } }
        Ek::Climb => Pz { la: if f < 2 { 226 } else { 214 }, ra: if f < 2 { -34 } else { -46 }, fl: (0, 2 * (f < 2) as i8), fr: (0, 2 * (f >= 2) as i8), up: true, stub: true, lean: if !hd { 0 } else if f < 2 { -1 } else { 1 }, sw: if f < 2 { 1 } else { -1 }, ..STAND },
        Ek::Pole => Pz { la: 150, ra: -75, fl: (1, 2), fr: (-1, 1), mo: 1, sw: 1, tip: 1, ..STAND },
        Ek::Zip => Pz { la: 235, ra: -55, ..STAND },
    }
}

impl Sc {
    /// a px at the finest grid the mode has (std px coordinates, halves count in HD)
    fn fpx(&mut self, x: f32, y: f32, c: Rgb) { if self.k == 2 { self.cv.set((x * 2.0).floor() as i32, (y * 2.0).floor() as i32, c); } else { self.cv.set(x.floor() as i32, y.floor() as i32, c); } }
    fn fpa(&mut self, x: f32, y: f32, c: Rgb, a: f32) { if self.k == 2 { self.cv.blend((x * 2.0).floor() as i32, (y * 2.0).floor() as i32, c, a); } else { self.cv.blend(x.floor() as i32, y.floor() as i32, c, a); } }
    /// a dot one std px across, round in HD
    fn dot(&mut self, x: f32, y: f32, c: Rgb) { self.fpx(x, y, c); if self.k == 2 { self.fpx(x + 0.5, y, c); self.fpx(x, y + 0.5, mix(c, INK, 0.25)); self.fpx(x + 0.5, y + 0.5, mix(c, INK, 0.25)); } }

    /// Draws agent `i`: `pass` 0 its sprite, 1 what it handles (lit with the room), 2 what
    /// gives light.
    fn rw_agent(&mut self, cx: &Cx, i: usize, pass: u8) {
        let a = &cx.ats[i]; let ag = &cx.ags[i]; let md = cx.mood(i);
        // (its turn done: paper stars fly up where it was, wherever it has got to)
        if pass == 2 && md.done < 1.6 { self.cheer(md.done_at, md.done, seed_of(ag.s.id), &dye(ag.hue)); }
        if a.st == St::Out { return; }
        let k = self.k; let kf = k as f32; let kind = kind_of(ag.s.agent);
        // up the hatch: into the dark of the shaft
        let gate_y = (cx.rw.crust - 2) as f32; let alpha = ((a.y - gate_y) / 12.0).clamp(0.0, 1.0); if alpha <= 0.01 { return; }
        let seed = seed_of(ag.s.id); let (look, dy5) = (look_by(seed), dye(ag.hue));
        match a.st {
            St::Walk | St::Hold => {
                let (x, mut y) = ((a.x * kf).round() as i32, (a.y * kf).round() as i32);
                let mut pz = if a.st == St::Hold { let d = a.dir as i8; Pz { gaze: d, turn: d.signum(), tip: ((self.t * 2.0 + ah(seed, 12) as f64).sin() * 1.4) as i8, ..STAND } } else {
                    // (a step every so many px: the feet never slide)
                    let (at, round) = if a.dir == 0 { (a.x + a.y, 14.0) } else { (a.x * a.dir as f32, 11.0) };
                    going(a.k, a.dir as i8, (at / round).rem_euclid(1.0), k == 2)
                };
                // a wait that starts away from the porch: a white "!" and the sprout perks up
                let fresh_wait = a.act == Act::Wait && a.since < 0.6 && ag.wk == Wk::Ask;
                if fresh_wait { pz.tip = 0; pz.up = true; pz.mo = 1; }
                // just answered at the porch: a green check over its head for a moment
                let answered = !self.put_off(i) && a.act != Act::Wait && a.since < 0.8 && cx.prev_act(i) == Act::Wait;
                let on_foot = a.k == Ek::Walk;
                if answered && on_foot { pz.lid = 3; pz.mo = 3; }
                // a newcomer waves hello off the ladder; one who leaves waves goodbye on its way
                let off = a.act == Act::Empty;
                if on_foot && (md.hello < 1.8 || off && a.since < 2.4) { pz.ra = if (self.t * 5.0).fract() < 0.5 { -72 } else { -102 }; pz.lid = 3; pz.mo = 3; pz.stub = false; }
                // its turn done: arms up, beaming, for the first few steps
                if on_foot && md.done < 1.0 { let up = (md.done * 9.0) as i32 % 2; (pz.la, pz.ra) = if up == 0 { (246, -66) } else { (234, -54) }; pz.lid = 3; pz.mo = 3; pz.stub = false; y -= (((md.done * 2.2).fract() * std::f32::consts::PI).sin() * (1.0 - md.done) * 2.0 * kf) as i32; }
                if pass == 0 { if on_foot { self.foot_shadow(a.x, a.y, 0.75 * alpha); }
                    self.bundle((a.x, a.y), if a.dir < 0 { -1.0 } else { 1.0 }, a.k != Ek::Walk, md.bag * alpha, &dy5);
                    let l = self.glim(cx, a.x, a.y); doll(kind, pz, look, k).blit(&mut self.cv, x, y, alpha, &dy5, &l); }
                if pass == 2 { let (hx2, hy) = (a.x, a.y - 17.0);
                    if fresh_wait { for j in 0..3 { self.p1(hx2 as i32, hy as i32 - 3 + j, WHITE); } self.p1(hx2 as i32, hy as i32 + 1, WHITE); }
                    if answered { self.check(hx2, hy + 1.0); } }
            }
            St::Pour | St::Out => {}
            St::Parked => {
                let nap = a.dact == Act::Nap;
                let hot = cx.m.heat >= 2.0 && !self.calm && cx.rw.tiers.last().is_some_and(|t| (a.y - t.1 as f32).abs() < 12.0);
                let q = cx.rw.room(a.room).filter(|q| a.spot < q.spots.len());
                let (face, rise) = q.map_or((0, 0), |q| (q.face[a.spot], q.rise(a.spot)));
                // (in a scene with a neighbour: it leans, whatever it is drawn doing, so it never jumps)
                let (ox, oy) = self.lean(cx, i);
                let low = ag.s.ctx.unwrap_or(ag.s.fill) >= 0.9;
                let g = Sg { i, kind, look, dye: dy5, glim: if pass == 0 { self.glim(cx, a.x, a.y) } else { Glim::PLAIN }, x: a.x + ox, y: a.y + oy, t: self.t, b: md.beat, vig: md.vig, seed, lf: life(seed, self.t, k == 2, nap), meet: self.meet_of(cx, i), low, alpha, grip: a.grip, seat: cx.sim.kind(a.room, a.spot), spot: a.spot, rise, face, pass, hot };
                // (a shadow where there is a floor under it: not up a ladder, in bed or in the water)
                let floor = !matches!(g.seat, Seat::Bunk(_) | Seat::Ladder | Seat::Shelf | Seat::Mat) && (g.seat != Seat::Hall || rise == 0) && a.room != R::Lounge;
                if pass == 0 && floor { self.foot_shadow(g.x, a.y, 0.75 * alpha); }
                if pass == 0 && md.bag > 0.0 { self.bundle((a.x, a.y), if face < 0 { -1.0 } else { 1.0 }, false, md.bag * alpha, &g.dye); }
                self.rw_parked(cx, &g);
                // (a full head: a bead of sweat now and then)
                if pass == 2 && low && a.dact == Act::Work && !self.calm { self.sweat(g.x - 6.0, g.y - 12.0 - if g.seat == Seat::Stool { 5.0 } else { 0.0 }, g.t / 3.2 + ah(seed, 47) as f64, 0.3); }
            }
        }
    }
    /// The bundle it came with, or leaves with: a stick over the shoulder, a knotted cloth in its
    /// project's colour at the end of it, behind it (`d`: the way it goes); on a ladder, on its back.
    fn bundle(&mut self, (x, y): (f32, f32), d: f32, climb: bool, a: f32, dye: &[Rgb; 5]) {
        if a <= 0.01 { return; }
        let one = 1.0 / self.k as f32; let sway = (self.t * 6.0).sin() as f32 * 0.5;
        let (sx, sy) = if climb { (x + 6.0, y - 8.0) } else { (x - 8.0 * d + sway, y - 9.0) };
        if !climb { for j in 0..(16 * self.k) { let u = j as f32 / (16 * self.k) as f32; self.fra(x + d * (6.0 - 14.0 * u), y - 5.0 - 7.5 * u, x + d * (6.0 - 14.0 * u) + one, y - 5.0 - 7.5 * u + one * 2.0, if j % 2 == 0 { WOOD[3] } else { WOOD[2] }, a); } }
        for (dy, hw, t) in [(-3.0f32, 1.0f32, 3usize), (-2.0, 0.5, 1), (-1.0, 1.5, 3), (0.0, 2.0, 3), (1.0, 2.5, 2), (2.0, 2.0, 1)] { self.fra(sx - hw, sy + dy, sx + hw, sy + dy + 1.0, dye[t], a); if dy > -2.0 { self.fra(sx + hw - one, sy + dy, sx + hw, sy + dy + 1.0, dye[1], a); } }
        self.fra(sx - 1.0, sy, sx - 1.0 + one, sy + one, dye[4], a); self.fra(sx + 0.5, sy + 1.0, sx + 0.5 + one, sy + 1.0 + one, dye[4], a);
    }
    /// A turn done: a handful of paper stars in its project's colour, up and out from over it, then
    /// drifting down and gone (1.6 s).
    fn cheer(&mut self, (x, y): (f32, f32), w: f32, seed: u32, dye: &[Rgb; 5]) {
        if self.calm { return; }
        let one = 1.0 / self.k as f32;
        for j in 0..14 { let h = |z: i64| ah(seed, j * 7 + z + 500); let dir = (h(0) - 0.5) * 2.0; let w = w - 0.1 * h(3); if w <= 0.0 { continue; }
            // (thrown up, slowed by the air, then they flutter down)
            let u = 1.0 - (-w * 4.5).exp(); let (px, py) = (x + dir * 13.0 * u + (w * 7.0 + j as f32).sin() * 0.9 * u, y - 15.0 - (6.0 + 9.0 * h(1)) * u + 7.0 * w * w);
            let a = ((1.6 - w) * 2.0).clamp(0.0, 1.0); let c = match j % 4 { 0 => dye[4], 1 => dye[3], 2 => WHITE, _ => dye[2] };
            let flat = ((w * 9.0 + j as f32) as i32) % 3 == 0;
            self.fra(px, py, px + 1.0, py + if flat { one } else { 1.0 }, c, a);
        }
    }
    /// a bead of sweat off its brow: for the first `on` of each turn of `u`
    fn sweat(&mut self, x: f32, y: f32, u: f64, on: f32) {
        let u = u.fract() as f32; if u >= on { return; } let v = u / on; let one = 1.0 / self.k as f32; let (px, py) = (x - v * 3.5, y - v * 3.5 + v * v * 7.0); let a = (1.0 - v * v).max(0.0);
        self.fpa(px, py, hx(0xcdeefa), a); self.fpa(px, py + one, hx(0x8ac4e4), a); if self.k == 2 { self.fpa(px + one, py + one, hx(0x8ac4e4), a); }
    }
    /// The side a neighbour is on while the two of them look at each other, 0 when they do not:
    /// both read it from the same clock, so a look is always returned.
    fn meet_of(&self, cx: &Cx, i: usize) -> i8 {
        let me = &cx.ats[i]; if self.calm || me.grip < 1.0 { return 0; } let mine = seed_of(cx.ags[i].s.id);
        let near = |i: usize| { let me = &cx.ats[i]; cx.ats.iter().enumerate().filter(|(j, a)| *j != i && a.st == St::Parked && a.room == me.room && (a.y - me.y).abs() < 9.0 && (6.0..24.0).contains(&(a.x - me.x).abs())).min_by(|p, q| (p.1.x - me.x).abs().total_cmp(&(q.1.x - me.x).abs())).map(|(j, _)| j) };
        let Some(j) = near(i).filter(|&j| near(j) == Some(i)) else { return 0 };
        let both = mine ^ seed_of(cx.ags[j].s.id); let (_, u) = lp(self.t, 13.0, both, 9); let w = u * 13.0; let late = if i < j { 0.0 } else { 0.35 };
        if (late..1.7).contains(&w) { if cx.ats[j].x < me.x { -1 } else { 1 } } else { 0 }
    }

    /// blit a pose at the agent's feet moved by (dx, dy) std px (pass 0 only); returns the pose
    /// and where its right and left hands are (std px)
    fn put(&mut self, g: &Sg, pz: Pz, dx: f32, dy: f32) -> (std::rc::Rc<Doll>, (f32, f32), (f32, f32)) {
        let (pz, dx, dy) = self.played(g, pz, dx, dy);
        let kf = self.k as f32; let (x, y) = (((g.x + dx) * kf).round() as i32, ((g.y + dy) * kf).round() as i32);
        let d = doll(g.kind, pz, g.look, self.k);
        if g.pass == 0 { d.blit(&mut self.cv, x, y, g.alpha, &g.dye, &g.glim); #[cfg(test)] FACES.with(|f| f.borrow_mut().push((x + d.eye.0, y + d.eye.1))); }
        let (rh, lh) = (((x + d.hand.0) as f32 / kf, (y + d.hand.1) as f32 / kf), ((x + d.lhand.0) as f32 / kf, (y + d.lhand.1) as f32 / kf));
        (d, rh, lh)
    }

    /// the line just under a drawn pose's face (std px): what is held in front of the body goes
    /// no higher (the face stays clear)
    fn chin(&self, g: &Sg, d: &Doll, dy: f32) -> f32 { ((g.y + dy) * self.k as f32).round() / self.k as f32 + (d.eye.1 + 4 * self.k) as f32 / self.k as f32 }

    /// The life on top of a pose: breath, blinks (`blink`: may it blink now), the sprout and the
    /// scarf, a glance toward `look` (-1, 1; 0: none), and a fidget when `fidget` allows it.
    fn alive(&self, g: &Sg, mut pz: Pz, blink: bool, look: i8, fidget: bool) -> Pz {
        let l = g.lf;
        // (the body faces the way its seat does, unless the loop turns it)
        if pz.turn == 0 { pz.turn = g.face; }
        if pz.sq == 0 { pz.sq = l.sq; }
        pz.tip = (pz.tip + l.tip).clamp(-2, 2);
        // (the scarf's tail goes with the sprout: one sway, one picture)
        if pz.sw == 0 { pz.sw = pz.tip.signum(); }
        if blink && l.blink && pz.lid != 3 && !self.calm { pz.shut = true; }
        if look != 0 && g.meet != 0 { pz.gaze = g.meet; if pz.mo == 2 { pz.mo = 0; } if self.k == 2 { pz.lean = g.meet; } }
        else if l.glance && look != 0 { pz.gaze = look; }
        // its head all but full: the crown hangs, the lids are heavy for a moment now and then
        if g.low { pz.wilt = true; let (_, u) = lp(g.t, 6.0, g.seed, 7); if u < 0.22 && pz.lid != 3 && !pz.shut { pz.lid = 4; } }
        // too hot: every 6 s a hand fans the face, beside the head (4 frames)
        if g.hot && blink { let (_, u) = lp(g.t, 6.0, g.seed, 8); let w = u * 6.0; if w < 0.5 { pz.ra = if ((w / 0.125) as i32) % 2 == 0 { -80 } else { -62 }; pz.mo = 2; } }
        if fidget { match l.fidget {
            1 => { pz.la = 270; pz.ra = -90; pz.shut = l.fu > 0.3 && l.fu < 0.8; pz.mo = 1; pz.sq = -1; }
            2 => { pz.ra = -80; pz.gaze = 1; pz.lean = (self.k - 1) as i8; }
            3 => { pz.ra = -48; pz.lid = 1; pz.up = true; }
            _ => {}
        } }
        pz
    }

    /// which way agent `i` would glance: at whoever walks by, else toward the porch when anyone
    /// waits there, else at its nearest neighbour
    fn look_of(&self, cx: &Cx, g: &Sg) -> i8 {
        let me = &cx.ats[g.i];
        if let Some(w) = cx.ats.iter().enumerate().filter(|(j, a)| *j != g.i && a.st == St::Walk && (a.y - me.y).abs() < 6.0 && (a.x - me.x).abs() < 12.0).map(|(_, a)| a).next() { return if w.x < me.x { -1 } else { 1 }; }
        if cx.ask + cx.turn > 0 && me.room != R::Front { if let Some(p) = cx.rw.room(R::Front) { let px = (p.x0 + p.x1) as f32 / 2.0; return if px < me.x { -1 } else { 1 }; } }
        cx.ats.iter().enumerate().filter(|(j, a)| *j != g.i && a.st == St::Parked && a.room == me.room && (a.x - me.x).abs() > 1.0)
            .min_by(|x, y| (x.1.x - me.x).abs().total_cmp(&(y.1.x - me.x).abs())).map_or(0, |(_, a)| if a.x < me.x { -1 } else { 1 })
    }

    /// at most one fidget in a room at a time: is anyone before `g` in this room fidgeting?
    fn fidget_ok(&self, cx: &Cx, g: &Sg) -> bool {
        if g.lf.fidget == 0 { return false; }
        let me = &cx.ats[g.i];
        !(0..g.i).any(|j| { let a = &cx.ats[j]; a.st == St::Parked && a.room == me.room && life(seed_of(cx.ags[j].s.id), self.t, self.k == 2, false).fidget != 0 })
    }

    fn rw_parked(&mut self, cx: &Cx, g: &Sg) {
        let a = &cx.ats[g.i]; let ag = &cx.ags[g.i];
        // problems first: quiet ones, never warm
        if a.dact == Act::Work { match ag.prob {
            Prob::Stall(m) => return self.do_stall(cx, g, m),
            Prob::Limit(_) => return self.do_limit(cx, g),
            Prob::Compact => return self.do_compact(cx, g),
            _ => {}
        } }
        match loop_of(g.seat, a.dact, a.dac) {
            Loop::Wait => self.do_wait(cx, g),
            Loop::Scope => self.do_scope(cx, g),
            Loop::Wire => self.do_wire(cx, g),
            Loop::Read => self.do_read(cx, g),
            Loop::Think => self.do_think(cx, g),
            Loop::Write => self.do_write(cx, g),
            Loop::Hammer => self.do_hammer(cx, g),
            Loop::Conduct => self.do_conduct(cx, g),
            Loop::Stoke => self.do_stoke(cx, g),
            Loop::Crank => self.do_crank(cx, g),
            Loop::Shelf => self.do_shelf(cx, g),
            Loop::Ponder => self.do_ponder(cx, g),
            Loop::Press => self.do_press(cx, g),
            Loop::Typeset => self.do_typeset(cx, g),
            Loop::Hang => self.do_hang(cx, g),
            Loop::Tinker => self.do_tinker(cx, g),
            Loop::Sort => self.do_sort(cx, g),
            Loop::File => self.do_file(cx, g),
            Loop::Fetch => self.do_fetch(cx, g),
            Loop::Gauge => self.do_gauge(cx, g),
            Loop::Nap => self.do_nap(cx, g),
            Loop::Rest => self.do_idle(cx, g, a.dact),
            Loop::None => {}
        }
    }

    // ------------------------------------------------------------ waiting on you (the porch)
    /// Asks: rings a hand bell (raise, ring, hold, every 2 s; every 4 s after five minutes, every
    /// 6 s sitting down after ten), its whole body in it. Your turn: holds a letter up over its
    /// head, waving it now and then. Up the hatch's ladder (the line out of the door) it holds on
    /// with its other hand. Young waits hop on their toes and look out at you; old ones lean, then
    /// sit, a cup beside them for every few minutes gone, and nod off for a moment. What it holds is
    /// over its head, between the faces of the row behind: never over a face.
    fn do_wait(&mut self, cx: &Cx, g: &Sg) {
        // (its wait just over: up, and about to go; nothing of it is amber any more)
        let ag = &cx.ags[g.i]; let age = cx.wait_age(g.i); let c = if age.is_nan() { hx(0xb8aea4) } else { age_c(age) }; let age = if age.is_nan() { 90.0 } else { age }; let ask = ag.wk == Wk::Ask; let one = 1.0 / self.k as f32;
        let at_porch = cx.ats[g.i].room == R::Front;
        let climb = at_porch && g.seat == Seat::Hall && g.rise > 0;
        let (per, sit) = if age < 300.0 { (2.0, false) } else if age < 600.0 { (4.0, false) } else { (6.0, !climb) };
        let per = lper(per, g, 10);
        let (n, u) = lp(g.t, per, g.seed, 10); let f = (u as f64 * per * 8.0) as i32;
        let ring = ask && (2..6).contains(&f);
        // (a letter is held up over the head; a bell up beside it, hanging from the fist: over
        // the head it would read as a hat)
        // (the front row rings it low at its side, hanging from the fist, under the faces of
        // the back row behind; the back row and the line by the hatch hold it up high)
        let low = ask && at_porch && g.rise == 0 && g.seat != Seat::Hall;
        let mut pz = Pz { hi: !low, ..STAND }; let (mut dx, mut dy) = (0.0, 0.0);
        let young = age < 60.0;
        // (standard mode's arm rises further for the same angle: lower there)
        if low { pz.ra = if f < 2 { -16 - 6 * f as i16 } else if ring { if f % 2 == 0 { -36 } else { -20 } } else { -28 } + if self.k == 1 { 16 } else { 0 }; }
        else if ask { pz.ra = if f < 2 { -40 - 6 * f as i16 } else if ring { if f % 2 == 0 { -66 } else { -50 } } else { -58 }; }
        else { pz.ra = if (n % 3 == 0) && f < 4 { if f % 2 == 0 { -78 } else { -98 } } else { -88 }; }
        // ringing: a breath in, then the body swings with the bell
        if ask { if f < 2 { pz.sq = -1; pz.tip = 1; } else if ring { pz.mo = if young { 3 } else { 1 }; pz.tip = if f % 2 == 0 { -1 } else { 1 }; if self.k == 2 { pz.lean = if f % 2 == 0 { 1 } else { -1 }; } } }
        if !climb {
            // a hop: down into it, up, and a soft landing
            let hop = if young { if ask { keys(u * per as f32, &[(0.1, 0.0), (0.28, -1.0), (0.45, 0.0)]) } else if n % 2 == 0 { keys(u * per as f32, &[(0.0, 0.0), (0.16, -1.5), (0.34, 0.0), (0.46, -1.0), (0.6, 0.0)]) } else { 0.0 } } else { 0.0 };
            if hop < 0.0 { dy = (hop / one).round() * one; pz.sq = -1; } else if young && !ask && n % 2 == 0 && u * (per as f32) < 0.75 { pz.sq = 1; pz.lid = 3; pz.mo = 3; }
            // (in between, it looks out at you)
            if (300.0..600.0).contains(&age) { pz.gaze = 1; pz.up = true; dx = 1.0; if self.k == 2 { pz.lean = 2; } pz.mo = if ring { 1 } else { 2 }; }
            if sit { pz.sit = true; dy = if g.seat == Seat::Step { 0.0 } else { -3.0 }; pz.tip = 1; if !ring { let nod = keys(u, &[(0.45, 0.0), (0.62, 1.0), (0.86, 1.0), (0.9, 0.0)]); if nod > 0.3 { pz.lid = 4; pz.dn = nod > 0.8; pz.mo = 2; } else { pz.mo = 2; } } }
        } else { pz.la = 228; pz.fl = (0, 2); pz.up = true; }
        let look = self.look_of(cx, g);
        // (no fidget with a bell in the hand: a scratch of the head would ring it in its face)
        pz = self.alive(g, pz, !ring && pz.lid == 0, look, !ring && at_porch && !climb && !ask);
        if !at_porch { pz.up = true; }
        let (_, rh, _) = self.put(g, pz, dx, dy);
        let fade = if at_porch { (g.grip * 2.0).min(1.0) } else { 1.0 };
        let sh = if ring { if f % 2 == 0 { 1 } else { -1 } } else { 0 };
        if g.pass == 1 {
            if sit && g.seat != Seat::Step { self.crate_box(g.x, g.y); }
            if ask { self.hand_bell(rh, sh, c, fade, low); }
            else { let bob = if (g.t * 1.2).fract() < 0.5 { 0.5 } else { 0.0 };
                // (the back row's is held just under the porch's sign, which is in front of everything:
                // standard mode's arm would take it up behind)
                let under = if at_porch && g.rise > 0 && !climb { cx.rw.room(R::Front).map_or(f32::MIN, |q| Self::sign_y(cx.rw, q) as f32 + 10.0) } else { f32::MIN };
                self.letter(if climb { rh.0 } else { g.x + dx }, rh.1.max(under) - bob, c, fade); }
            // (on the front row only: from the bench they would stand on the heads before it)
            // one cup after three minutes, then one more for each three, four at most
            if !climb && at_porch && g.rise == 0 { let m = (age / 180.0) as f32; for j in 0..4 { let a = ((m - 1.0 - j as f32) * 60.0).clamp(0.0, 1.0); if a > 0.0 { self.cup(g.x - 6.5 + (j % 2) as f32 * 0.5, g.y + 1.0 - j as f32 * 2.0, &g.dye, a, j as f32 == (m - 1.0).floor().min(3.0)); } } }
        }
        if g.pass == 2 && ring && f % 2 == 0 {
            // the ring: three amber ticks each side of the bell, on and off
            let (bx, by) = (rh.0 + if low && self.k == 1 { -1.0 } else { 0.5 } + sh as f32 * 0.5, rh.1 + if low { 2.5 } else { -2.5 });
            // (held low at its side, only on the outer side: never over its face)
            for s in if low { &[1.0f32][..] } else { &[-1.0f32, 1.0][..] } { let s = *s; for (ox, oy) in [(3.5, -1.5), (4.5, 0.0), (3.5, 1.5)] { self.fpx(bx + s * ox, by + oy, c); } }
        }
    }
    /// A cup on the floor at `x`, `y` (its foot): pale, a band of its drinker's colour; `warm`: it
    /// still steams.
    fn cup(&mut self, x: f32, y: f32, dye: &[Rgb; 5], a: f32, warm: bool) {
        let one = 1.0 / self.k as f32; let (p, s) = (hx(0xe4ecf4), hx(0x9aa8c0));
        self.fra(x - 1.5, y - 2.0, x + 1.5, y - 1.0, p, a); self.fra(x - 1.0, y - 1.0, x + 1.0, y, dye[3], a); self.fra(x + 1.5 - one, y - 2.0, x + 1.5, y - 1.0, s, a); self.fra(x + 1.0 - one, y - 1.0, x + 1.0, y, dye[1], a);
        if self.k == 2 { self.fra(x + 1.5, y - 1.5, x + 2.0, y - 0.5, s, a); self.fra(x - 1.0, y - 2.0, x + 1.0, y - 1.5, hx(0x5a4048), a); }
        if warm { let u = (self.t * 0.6 + x as f64 * 0.3).fract() as f32; self.fpa(x - 0.5 + (u * 5.0).sin() * 0.6, y - 2.5 - u * 3.0, hx(0xe6f2f8), 0.5 * a * (1.0 - u)); }
    }
    /// a rect at the finest grid the mode has (std px; halves count in HD), faded by `a`
    fn fra(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, a: f32) {
        let k = self.k as f32;
        for y in (y0 * k).round() as i32..(y1 * k).round() as i32 { for x in (x0 * k).round() as i32..(x1 * k).round() as i32 { if a >= 1.0 { self.cv.set(x, y, c); } else { self.cv.blend(x, y, c, a); } } }
    }
    /// A hand bell held up in the fist at `h` (std px), over it: 5 std px wide and 4 tall, a
    /// stub of a handle on its crown, bronze lit from the left; amber only on the rim of its
    /// mouth; the clapper swings `sh` under it. (In HD at device px.)
    fn hand_bell(&mut self, h: (f32, f32), sh: i32, c: Rgb, fade: f32, hang: bool) {
        const BODY: Rgb = hx(0x9a7a44); const DARK: Rgb = hx(0x6a5030); const LIT: Rgb = hx(0xc8a868);
        // (hanging at its side, in close: standard mode's arm reaches further out)
        let bx = (h.0 * 2.0).round() / 2.0 + if hang && self.k == 1 { -1.0 } else { 0.5 } + sh as f32 * 0.5; let top = (h.1 * 2.0).round() / 2.0 + if hang { 0.5 } else { -4.5 };
        self.fra(bx - 0.5, top - 1.0, bx + 0.5, top, DARK, fade);
        for (j, hw) in [1.0f32, 1.5, 2.0, 2.5].iter().enumerate() {
            let y = top + j as f32 * if j == 3 { 1.0 } else { 1.0 };
            let y1 = if j == 3 { y + 0.5 } else { y + 1.0 };
            self.fra(bx - hw, y, bx + hw, y1, BODY, fade);
            self.fra(bx + hw - 0.5, y, bx + hw, y1, DARK, fade);
            if j > 0 { self.fra(bx - hw, y, bx - hw + 0.5, y1, LIT, fade); }
        }
        self.fra(bx - 2.5, top + 3.5, bx + 2.5, top + 4.0, c, fade);
        // the clapper, swinging under the mouth
        let cxp = bx - sh as f32 * 0.5;
        self.fra(cxp - 0.5, top + 4.0, cxp + 0.5, top + 4.5, DARK, fade);
    }
    /// A letter held up over the head in the hand at `h` (std px): an envelope 6 × 4 over the
    /// hand, its flap, an amber wax seal. (In HD at device px.)
    fn letter(&mut self, x: f32, y: f32, c: Rgb, fade: f32) {
        let (lx, ly) = ((x * 2.0).round() / 2.0 - 3.0, (y * 2.0).round() / 2.0 - 4.5);
        self.fra(lx, ly, lx + 6.0, ly + 4.0, PAPER, fade); self.fra(lx, ly + 3.5, lx + 6.0, ly + 4.0, PAPER_SH, fade);
        self.fra(lx + 5.5, ly, lx + 6.0, ly + 4.0, PAPER_SH, fade);
        // the flap: a V down to the seal
        for (dx, dy) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (1.5, 1.5), (4.0, 1.5), (4.5, 1.0), (5.0, 0.5), (5.5, 0.0)] { self.fra(lx + dx, ly + dy, lx + dx + 0.5, ly + dy + 0.5, PAPER_SH, fade); }
        self.fra(lx + 2.0, ly + 1.5, lx + 4.0, ly + 2.5, c, fade);
    }
    /// a crate to sit on
    fn crate_box(&mut self, x: f32, y: f32) { let (x, y) = (x as i32, y as i32); self.r(x - 4, y - 3, x + 5, y, WOOD[1]); self.r(x - 4, y - 3, x + 5, y - 2, WOOD[3]); self.r(x - 4, y - 1, x + 5, y, WOOD[0]); }
    /// a small green check over a head
    fn check(&mut self, x: f32, y: f32) { for (dx, dy) in [(-1.5, 0.0), (-1.0, 0.5), (-0.5, 1.0), (0.0, 0.5), (0.5, 0.0), (1.0, -0.5), (1.5, -1.0)] { self.fpx(x + dx, y + dy, CHECK); if self.k == 1 { break; } } if self.k == 1 { self.p1(x as i32 - 1, y as i32, CHECK); self.p1(x as i32, y as i32 + 1, CHECK); self.p1(x as i32 + 1, y as i32, CHECK); self.p1(x as i32 + 2, y as i32 - 1, CHECK); } }

    /// The ticket numbers, in the wait's colour: at the porch each on the floor under its waiter
    /// (the front row on the floor's beam, the back row on the bench's riser), so a number never
    /// sits on a face and the line counts left to right, row by row; on the way there, over its
    /// head. The line out of the door: one chip, "+N", beside the one highest up the ladder: how
    /// many wait beyond the porch's rows (those past the ladder's rungs are counted, not drawn).
    fn rw_wait_chips(&mut self, cx: &Cx) {
        let tk = tickets(cx);
        let Some(q) = cx.rw.room(R::Front) else { return };
        let mut shown = 0; let mut foot: Option<f32> = None; let mut rest_age = 0.0f64;
        let chip = |x: f32, s: &str| { let w = s.chars().count() as i32; (((x.round() as i32 - w + 1).div_euclid(2)) * 2, w) };
        // how far off the nearest face is (0: over it): a plate makes way for someone walking by, and one on its way
        // for those it passes
        let way = |i: usize, lx: i32, ly: i32, w: i32, all: bool| cx.ats.iter().enumerate().filter(|(j, o)| *j != i && o.st != St::Out && (all || o.st != St::Parked) && ly as f32 + 4.5 > o.y - 17.0 && (ly as f32) < o.y)
            .map(|(_, o)| ((((lx + w) as f32 - o.x).abs() - w as f32 - 6.0) / 5.0).clamp(0.0, 1.0)).fold(1.0, f32::min);
        for (n, &i) in tk.iter().enumerate() {
            let a = &cx.ats[i]; let age = cx.wait_age(i); let s = format!("{}", n + 1);
            if a.st == St::Out { rest_age = rest_age.max(age); continue; }
            if a.st == St::Parked && a.room == R::Front {
                match cx.sim.kind(R::Front, a.spot) {
                    Seat::Hall => { rest_age = rest_age.max(age); if q.rise(a.spot) == 0 { foot = Some(a.x); } }
                    // (the front row's on the floor beam at its feet; the back row's on its owner: at its feet it
                    // would be between two faces of the front row)
                    k => { shown += 1;
                        let ly = if k == Seat::Step { ((q.fy - q.rise(a.spot) + 3).div_euclid(4) - 1) * 4 } else { ((q.fy + 3).div_euclid(4)) * 4 };
                        let (lx, w) = chip(a.x, &s); if !self.clash_n(lx, ly, w) { self.ticket_plate(lx, ly, &s, age_c(age), k != Seat::Step, way(i, lx, ly, w, false)); self.keep.push([lx - 1, ly, lx + 2 * w + 1, ly + 4]); } }
                }
                continue;
            }
            let ly = ((a.y as i32 - 22).div_euclid(4)) * 4; let (lx, w) = chip(a.x, &s);
            let on_sign = self.keep.iter().any(|k| lx - 1 < k[2] && k[0] < lx + 2 * w + 1 && ly < k[3] && k[1] < ly + 4);
            if !on_sign && !self.clash_n(lx, ly, w) { self.ticket_plate(lx, ly, &s, age_c(age), false, way(i, lx, ly, w, true));
                // (no room in the porch: it waits where it is, and its number with it)
                if a.st == St::Parked { self.keep.push([lx - 1, ly, lx + 2 * w + 1, ly + 4]); } }
        }
        // the rest of the line (out by the hatch, up its ladder, beyond): "+N" on the floor
        // with the numbers, under the one at the hatch's foot
        let more = tk.len().saturating_sub(shown);
        if more > 0 {
            let s = format!("+{more}"); let w = s.chars().count() as i32;
            let x = foot.unwrap_or(cx.rw.hatch as f32 - 12.0).max(q.x0 as f32 + w as f32 + 1.0);
            let (lx, _) = chip(x, &s); let ly = ((q.fy + 3).div_euclid(4)) * 4;
            if !self.clash_n(lx, ly, w) { self.ticket_plate(lx, ly, &s, age_c(rest_age), false, 1.0); self.keep.push([lx - 1, ly, lx + 2 * w + 1, ly + 4]); }
        }
    }

    // ------------------------------------------------------------ web: the periscope, the wire
    /// At the eyepiece: hands on the handles, it pans left and right (4 s), its whole body round
    /// with it, peering in; the periscope's head over the garden turns with it.
    fn do_scope(&mut self, cx: &Cx, g: &Sg) {
        let pan = scope_pan(g.seed, g.t); let (n, u) = lp(g.t, 4.0, g.seed, 15);
        let mut pz = Pz { la: 175, ra: 150, gaze: if pan <= 0 { -2 } else { -1 }, lid: 1, mo: 2, lean: if self.k == 2 { -1 - (pan < 0) as i8 } else { 0 }, tip: -pan as i8, ..STAND };
        // (something out there: up on its toes, all eyes)
        if n % 3 == 1 && (0.15..0.42).contains(&u) { pz.lid = 0; pz.mo = 1; pz.sq = -1; }
        if pan != 0 { pz.fl = (0, (u * 8.0).fract().lt(&0.3) as i8); }
        pz = self.alive(g, pz, true, 0, false);
        let (_, _, lh) = self.put(g, pz, pan as f32, 0.0);
        if g.pass == 1 { // the handle in its hand
            self.r(lh.0 as i32 - 1, lh.1 as i32 - 1, lh.0 as i32, lh.1 as i32 + 2, STEEL[2]); }
        let _ = cx;
    }
    /// Under a pneumatic tube: every few seconds (faster the more comes in) a capsule thunks
    /// down; it looks up, catches it, reads the page, and pins it on the board.
    fn do_wire(&mut self, cx: &Cx, g: &Sg) {
        let per = wire_per(cx.m.net_in); let (n, u) = lp(g.t, per, g.seed, 20); let w = u as f64 * per; let e = wire_at(g.seed, n, per);
        let has_tube = g.seat == Seat::Wire;
        let mut pz = STAND; let mut held = 0; // 1 capsule in the hand, 2 a page read, 3 pinned up
        if has_tube && w >= e - 0.5 && w < e { pz.up = true; pz.gaze = 1; }
        else if w >= e && w < e + 0.5 { pz.ra = -70; pz.up = true; pz.gaze = 1; pz.mo = 1; held = 1; }
        else if w >= e + 0.5 && w < e + 2.2 { pz.la = 25; pz.ra = 155; pz.gaze = if ((w - e) * 2.5) as i32 % 2 == 0 { -1 } else { 1 }; held = 2; }
        else if w >= e + 2.2 && w < e + 2.6 { pz.la = 235; pz.gaze = -1; pz.up = true; held = 3; }
        let busy = held != 0;
        let look = self.look_of(cx, g);
        pz = self.alive(g, pz, !busy || held == 2, if busy { 0 } else { look }, !busy && self.fidget_ok(cx, g));
        let (d, rh, lh) = self.put(g, pz, 0.0, 0.0); let chin = self.chin(g, &d, 0.0);
        if g.pass == 1 {
            let mouth = (g.x + 5.0, g.y - 21.0);
            if has_tube && w >= e && w < e + 0.25 { let v = ((w - e) / 0.25) as f32; self.capsule(mouth.0, mouth.1 + v * (rh.1 - mouth.1)); }
            if held == 1 && w >= e + 0.25 { self.capsule(rh.0 - 0.5, rh.1 - 1.0); }
            if held == 2 { let (px, py) = ((rh.0 + lh.0) * 0.5 - 1.5, ((rh.1 + lh.1) * 0.5 - 3.0).max(chin.ceil())); self.r(px as i32, py as i32, px as i32 + 3, py as i32 + 4, PAPER); for j in 0..2 { self.r(px as i32, py as i32 + 1 + j * 2, px as i32 + 2, py as i32 + 2 + j * 2, INKLINE); } }
            if held == 3 { let v = ((w - e - 2.2) / 0.4) as f32; let tgt = cx.rw.room(R::Web).map_or((lh.0, lh.1 - 6.0), |q| ((q.x0 + 27) as f32 + 8.0 * (g.seed % 3) as f32, (q.ceil + 10) as f32)); let (tx, ty) = (lh.0 + (tgt.0 - lh.0) * v, lh.1 + (tgt.1 - lh.1) * v); self.r(tx as i32, ty as i32, tx as i32 + 3, ty as i32 + 3, PAPER); }
        }
    }
    fn capsule(&mut self, x: f32, y: f32) { self.dot(x, y, OLD_BRASS[2]); self.dot(x, y + 1.0, OLD_BRASS[1]); }

    // ------------------------------------------------------------ the study
    /// Reading: in an armchair or at a lectern (or standing, a book in its hands), the eyes run
    /// along the lines, its head after them, a page turns over in an arc; the more it takes in the
    /// faster they go. Now and then it looks up from the book, or nods: so that is how.
    fn do_read(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.b, lper(2.6, g, 30), g.seed, 30); let w = u * 3.0;
        let (sit, dy) = match g.seat { Seat::Chair => (true, -3.0), _ => (false, 0.0) };
        let settle = (g.grip * 2.0).min(1.0); let dy = dy * settle;
        // (two lines a page: along, back, along)
        let eyes = ((w / 2.6 * 2.0).fract() * 3.0) as i8 - 1;
        let mut pz = Pz { la: 25, ra: 155, sit: sit && settle > 0.5, gaze: eyes, dn: true, lean: if self.k == 2 { eyes.min(0) } else { 0 }, ..STAND };
        let up = n % 5 == 0 && w > 1.6; let nod = n % 5 == 2 && (1.2..1.9).contains(&w);
        if up { pz.up = true; pz.dn = false; pz.gaze = 0; pz.mo = 1; pz.lean = 0; } if nod { pz.sq = if ((w - 1.2) * 6.0) as i32 % 2 == 0 { 2 } else { 0 }; pz.lid = 3; }
        if w >= 2.6 { pz.ra = 130; pz.tip = -1; }
        pz = self.alive(g, pz, !nod, 0, false);
        let (d, rh, lh) = self.put(g, pz, 0.0, dy);
        let (bx, by) = (((rh.0.max(g.x + 2.0) + lh.0) * 0.5).round() as i32 - 2, (((rh.1 + lh.1) * 0.5).round() - 2.0).max(self.chin(g, &d, dy).ceil()) as i32);
        if g.pass == 1 { self.book(bx, by, (g.seed % 4) as usize); }
        if g.pass == 2 && w >= 2.6 { let v = (w - 2.6) / 0.4; let a = v * std::f32::consts::PI; let (cx0, cy0) = (bx as f32 + 2.5, by as f32); let one = 1.0 / self.k as f32;
            // the page going over: from the right leaf, up, to the left
            for j in 1..=(3 * self.k) { let r = j as f32 * one; let (px, py) = (cx0 + a.cos() * r, cy0 - a.sin() * r * 0.9); self.fra(px, py, px + one, py + 1.0, if j % 2 == 0 { PAPER } else { WHITE }, 1.0); } }
        let _ = cx;
    }
    /// an open book, its leaves curling up to the edges, its boards one of four colours
    fn book(&mut self, x: i32, y: i32, c: usize) {
        let c = [hx(0x7a3a4a), hx(0x3a5a8a), hx(0x3a6a5a), hx(0x5a4a8a)][c % 4]; let (fx, fy) = (x as f32, y as f32); let one = 1.0 / self.k as f32;
        // (standard: its boards all round it, or the pages are lost on a pale belly)
        if self.k == 1 { self.r(x - 1, y, x + 6, y + 3, c); self.r(x, y, x + 5, y + 2, PAPER); self.r(x + 2, y, x + 3, y + 3, mix(c, PAPER_SH, 0.5)); return; }
        self.fra(fx - 0.5, fy + 0.5, fx + 5.5, fy + 3.0, c, 1.0); self.fra(fx - 0.5, fy + 3.0 - one, fx + 5.5, fy + 3.0, mix(c, INK, 0.35), 1.0);
        self.fra(fx, fy, fx + 2.5, fy + 2.0, PAPER, 1.0); self.fra(fx + 2.5, fy, fx + 5.0, fy + 2.0, mix(PAPER, PAPER_SH, 0.4), 1.0); self.fra(fx + 2.5 - one, fy + one, fx + 2.5, fy + 2.0 + one, PAPER_SH, 1.0);
        if self.k == 2 { for j in 0..2 { let yy = fy + 0.5 + j as f32; self.fra(fx + 0.5, yy, fx + 1.5 + 0.5 * (j == 0) as i32 as f32, yy + one, INKLINE, 0.7); self.fra(fx + 3.0, yy, fx + 4.5 - 0.5 * (j == 0) as i32 as f32, yy + one, INKLINE, 0.7); } }
    }
    /// Thinking: at the slate, hard at work on it (`do_slate`); in a chair it sits back, hand at
    /// its chin, looking up, while dots rise; and every so often it has it: up, beaming, a spark
    /// over its head.
    fn do_think(&mut self, cx: &Cx, g: &Sg) {
        if g.seat == Seat::Board { return self.do_slate(cx, g); }
        let per = lper(7.5, g, 40); let (n, u) = lp(g.b, per, g.seed, 40); let (sit, dy) = if g.seat == Seat::Chair { (true, -3.0) } else { (false, 0.0) };
        let settle = (g.grip * 2.0).min(1.0); let one = 1.0 / self.k as f32;
        let aha = n % 3 == 2 && u > 0.82; let v = (u - 0.82) / 0.18;
        let side: i8 = if u < 0.45 { 1 } else { -1 };
        let mut pz = Pz { ra: if (u * 14.0) as i32 % 7 == 0 { -42 } else { -30 }, la: 48, sit: sit && settle > 0.5, up: true, gaze: side, lean: if self.k == 2 { side } else { 0 }, mo: 2, ..STAND };
        let mut hop = 0.0; if aha { hop = -((v * std::f32::consts::PI).sin() * 1.5 / one).round() * one; pz.ra = -96; pz.la = 120; pz.lid = 3; pz.mo = 3; pz.gaze = 0; pz.lean = 0; pz.sq = -1; }
        let pz = self.alive(g, pz, !aha, 0, false); self.put(g, pz, 0.0, dy * settle + hop);
        if g.pass == 2 { if aha { self.spark_of(g.x, g.y + dy - 18.0, v); } else { self.bubbles(g.x + 5.0, g.y + dy - 12.0, g.t + ah(g.seed, 42) as f64 * 3.0); } }
    }
    /// it has it: a pale star that opens over a head and is gone (`v`: how far through)
    fn spark_of(&mut self, x: f32, y: f32, v: f32) {
        let a = (v * 6.0).min((1.0 - v) * 2.5).clamp(0.0, 1.0); let r = 1.0 + 2.5 * sstep(v * 2.0); let c = hx(0xeaf6ff);
        self.glow(x, y, 6.0, hx(0xbfe0ff), 0.3 * a); self.fra(x - 0.5, y - 0.5, x + 0.5, y + 0.5, WHITE, a);
        for j in 0..8 { let (s, co) = (j as f32 * std::f32::consts::FRAC_PI_4).sin_cos(); let r = if j % 2 == 0 { r } else { r * 0.6 }; self.fpa(x + co * r, y + s * r, c, a); self.fpa(x + co * (r - 0.6), y + s * (r - 0.6), c, a * 0.7); }
    }
    /// thought: three dots up and away from the head, one after another (2 s), then gone
    fn bubbles(&mut self, x: f32, y: f32, t: f64) {
        let u = (t * 0.5).fract() as f32; if u > 0.9 { return; }
        for (j, (dx, dy, r)) in [(0.0, 0.0, 0.5f32), (1.5, -2.0, 0.5), (3.5, -4.5, 1.0)].iter().enumerate() { if u < j as f32 * 0.25 { continue; }
            if *r > 0.6 { self.dot(x + dx, y + dy, DREAM); } else { self.fpx(x + dx, y + dy, DREAM); if self.k == 1 { continue; } self.fpa(x + dx + 0.5, y + dy, DREAM, 0.6); } }
    }

    // ------------------------------------------------------------ the press
    /// Writing: on a tall stool at the desk, at the typewriter, on its own clock. The fists come
    /// down in turn, the body rocking with them, letters flying off the keys; at the line's end the
    /// carriage goes back with a ding and a sheet hops onto the pile, which flies off to the big
    /// press. The more tokens it writes the harder it hammers (higher fists, sweat); a slow one
    /// stops after a line, a hand at its chin, and thinks what comes next.
    fn do_write(&mut self, cx: &Cx, g: &Sg) {
        let stool = g.seat == Seat::Stool; let settle = (g.grip * 2.0).min(1.0); let one = 1.0 / self.k as f32;
        let dy = if stool { -5.0 * settle } else { 0.0 };
        let per = lper(3.4, g, 50); let (n, u) = lp(g.b, per, g.seed, 50);
        // a line of typing, the carriage back, then (the slower the longer) a pause for thought
        let muse = 0.5 * (1.0 - g.vig * 1.7).clamp(0.0, 1.0); let end = 1.0 - muse; let back = end - 0.09;
        let typing = u < back; let ret = !typing && u < end; let v = (u / back).min(1.0);
        let q = (u as f64 * per * 4.6) as f32; let left = q as i32 % 2 == 0; let down = q.fract() < 0.55;
        let reach = 10.0 + 24.0 * g.vig;
        let mut pz = STAND;
        if typing {
            // (one fist on the keys, the other up for the next)
            let (hit, lift) = (48.0, 48.0 - reach); let (a, b) = if down { (hit, lift) } else { (42.0, 42.0 - reach * 0.4) }; let (l, r) = if left { (a, b) } else { (b, a) };
            pz.la = deg(l); pz.ra = 180 - deg(r); pz.dn = true; pz.lid = 1; pz.mo = 4;
            pz.tip = if left { 1 } else { -1 }; if down && g.vig > 0.3 { pz.sq = 1; }
            if self.k == 2 && g.vig > 0.35 { pz.lean = if left { -1 } else { 1 }; }
            if g.vig > 0.75 && n % 2 == 0 { pz.mo = 1; }
        } else if ret { pz.la = 120; pz.ra = -18; pz.gaze = -1; pz.lean = (self.k - 1) as i8; pz.mo = 3; pz.tip = -1; }
        else { let w = (u - end) / muse.max(0.01); pz.la = 36; pz.ra = if (w * 8.0) as i32 % 4 == 3 { -42 } else { -30 }; pz.up = true; pz.gaze = if w < 0.5 { 1 } else { -1 }; pz.lean = if self.k == 2 { 1 } else { 0 }; pz.mo = 2; }
        pz.sit = stool && settle > 0.5;
        if !stool && typing { pz.la = 24; pz.ra = if down { 150 } else { 138 }; pz.sq = 0; }
        let bob = if typing && !down && g.vig > 0.5 { -one } else { 0.0 };
        pz = self.alive(g, pz, !typing, 0, false);
        let (d, rh, _) = self.put(g, pz, 0.0, dy + bob);
        // (the typewriter on the desk, under the typist's chin)
        let (x, f) = (g.x.round(), g.y.round().max(self.chin(g, &d, dy).ceil() + 9.0));
        if g.pass == 1 {
            if stool { self.typewriter(x, f - 5.0, v, if typing && down { Some(left) } else { None });
                // the pile beside it, a sheet more for each line
                let pile = n.rem_euclid(6) as i32 + 1; for j in 0..pile { let y = f - 7.0 - j as f32 * one; let o = if j % 2 == 0 { 0.0 } else { one }; self.fra(x + 5.0 + o, y, x + 8.0 + o, y + one, if j % 2 == 0 { PAPER } else { PAPER_SH }, 1.0); }
            } else { // a board held at its belly and a pen, the lines filling
                // (three px from its chin to the floor: a wide low one)
                let y = self.chin(g, &d, dy); let h = (g.y - y).max(2.5);
                self.fra(x - 4.5, y, x + 2.5, y + h, WOOD[2], 1.0); self.fra(x - 4.0, y + one, x + 2.0, y + h, PAPER, 1.0); self.fra(x - 2.0, y, x, y + one, STEEL[3], 1.0);
                let rows = self.k; for j in 0..rows { let w = (v * rows as f32 - j as f32).clamp(0.0, 1.0) * 4.5; self.fra(x - 3.5, y + 1.0 + j as f32, x - 3.5 + w, y + 1.0 + one + j as f32, INKLINE, 1.0); }
                let q = v * rows as f32; let w = q.fract() * 4.5; self.thin((x - 3.5 + w, y + 1.0 + q.floor().min(rows as f32 - 1.0)), (rh.0.max(x), rh.1.max(y)), g.dye[2]); }
        }
        if g.pass == 2 && stool {
            // letters off the keys, in its colour
            if typing { for j in 0..(2 + (g.vig * 4.0) as i32) { let k0 = q.floor() - j as f32; if k0 < 0.0 { continue; } let age = (q - k0) / 4.6; let w = age / 0.75; if w >= 1.0 { continue; } let h = ah(g.seed, k0 as i64 + n * 31); let s = if k0 as i32 % 2 == 0 { -1.0 } else { 1.0 };
                // (up past the sides of its head, never over its face)
                let (px, py) = (x + s * (5.5 + 4.0 * h * w + 1.5 * w), f - 8.0 - w * (4.0 + 5.0 * h)); self.fpa(px, py, if j % 2 == 0 { g.dye[4] } else { WHITE }, 0.9 * (1.0 - w * w)); if self.k == 2 { self.fpa(px + one, py + if h > 0.5 { one } else { 0.0 }, g.dye[4], 0.7 * (1.0 - w * w)); } } }
            if g.vig > 0.6 && typing && !self.calm { self.sweat(g.x - 6.0, g.y + dy - 10.0, g.t / 0.9 + ah(g.seed, 51) as f64, 0.6); }
            if !typing && !ret { self.bubbles(g.x + 5.0, g.y + dy - 12.0, g.t); }
            if ret { let w = (u - back) / (end - back);
                // the ding, and the sheet hopping from the roller to the pile
                self.fpa(x + 4.0, f - 11.0, WHITE, 1.0 - w); let (px, py) = (x + 5.5 * w, f - 9.0 - (w * std::f32::consts::PI).sin() * 5.0); if px > x + 2.0 { self.fra(px, py, px + 2.5, py + 1.0, PAPER, 1.0); } }
            // a full pile flies off to the big press, sheet after sheet
            if n.rem_euclid(6) == 0 && let Some(q) = cx.rw.room(R::Press) { let (tx, ty) = ((q.x0 + 40) as f32, (q.ceil + 14) as f32);
                for j in 0..4 { let w = (u * per as f32 - 0.12 * j as f32) / 0.9; if !(0.0..1.0).contains(&w) { continue; } let e = sstep(w); let (px, py) = (x + 6.0 + (tx - x - 6.0) * e, f - 8.0 + (ty - f + 8.0) * e - (w * std::f32::consts::PI).sin() * 7.0); let flip = ((w * 10.0) as i32 + j) % 2 == 0; self.fra(px, py, px + 2.0, py + if flip { 1.0 } else { 1.5 }, if flip { PAPER } else { WHITE }, 1.0); } }
        }
    }
    /// The typewriter on the desk, its foot at `y`: a round-shouldered case, two rows of keys (the
    /// one struck, on the left or the right, goes down), the roller with its sheet creeping left
    /// as the line goes (`v`).
    fn typewriter(&mut self, x: f32, y: f32, v: f32, hit: Option<bool>) {
        let one = 1.0 / self.k as f32; let (c, l, d) = (hx(0x3e5a70), hx(0x6a8ca4), hx(0x24364a)); let o = ((2.0 - 4.0 * v) / one).round() * one;
        // the roller and the sheet's edge in it
        self.fra(x - 3.5 + o, y - 3.5, x + 3.5 + o, y - 2.5, STEEL[1], 1.0); self.fra(x - 2.5 + o, y - 3.5 - one, x + 2.5 + o, y - 2.5, PAPER, 1.0); self.fra(x - 3.5 + o, y - 3.5, x - 3.0 + o, y - 2.5, STEEL[3], 1.0); self.fra(x + 3.0 + o, y - 3.5, x + 3.5 + o, y - 2.5, STEEL[3], 1.0);
        self.fra(x - 3.5, y - 2.5, x + 3.5, y - 1.5, c, 1.0); self.fra(x - 4.5, y - 1.5, x + 4.5, y, c, 1.0); self.fra(x - 3.5, y - 2.5, x + 3.5, y - 2.5 + one, l, 1.0); self.fra(x - 4.5, y - one, x + 4.5, y, d, 1.0);
        for j in 0..(4 * self.k) { let kx = x - 3.5 + j as f32 * 2.0 * one; let struck = hit.is_some_and(|h| h == (j < 2 * self.k) && (j as f32 * 3.0 + v * 40.0) as i32 % self.k.max(1) == 0); self.fra(kx, y - 1.5 + if struck { one } else { 0.0 }, kx + one, y - 1.5 + one + if struck { one } else { 0.0 }, if struck { WHITE } else { hx(0xb8ccd8) }, 1.0); }
    }

    // ------------------------------------------------------------ the workshop
    /// Other work: at the anvil, a hammer, on its own clock (1.5 s): a dip, up and back on its
    /// heels, a breath, down with all its weight; it bounces, the sparks fly. Every third blow it
    /// holds the piece up to look at it.
    fn do_hammer(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.b, lper(1.5, g, 60), g.seed, 60); let look = n % 3 == 0 && u > 0.76;
        let ra = keys(u, &[(0.0, 24.0), (0.10, 42.0), (0.40, -76.0), (0.50, -82.0), (0.57, 4.0), (0.63, -10.0), (0.70, 8.0), (1.0, 24.0)]);
        let lean = keys(u, &[(0.0, 0.0), (0.12, 0.6), (0.42, -2.0), (0.50, -2.0), (0.57, 2.0), (0.75, 1.0), (1.0, 0.0)]);
        let hit = (0.56..0.64).contains(&u); let up = (0.2..0.54).contains(&u);
        let mut pz = if look { Pz { la: 230, ra: 42, gaze: -1, up: true, lid: 0, mo: if n % 2 == 0 { 0 } else { 1 }, ..STAND } } else { Pz { ra: deg(ra), la: 108, gaze: 1, dn: !up, lid: 1, mo: if hit || up { 2 } else { 4 }, sq: if hit { 2 } else if up { -1 } else if u < 0.14 { 1 } else { 0 }, tip: if hit { 2 } else if up { -1 } else { 0 }, ..STAND } };
        if self.k == 2 && !look { pz.lean = lean.round() as i8; }
        let lk = self.look_of(cx, g);
        pz = self.alive(g, pz, look, if u > 0.75 && !look { lk } else { 0 }, false);
        let (_, rh, lh) = self.put(g, pz, 0.0, 0.0);
        let (x, f0) = (g.x.round() as i32, g.y.round() as i32); let one = 1.0 / self.k as f32;
        let piece = (ah(g.seed, 61) * 3.0) as i32;
        if g.pass == 1 {
            // the hammer: its handle swings round the fist, a moment behind the arm
            if !look { let a = keys(u, &[(0.0, -20.0), (0.12, 10.0), (0.42, -70.0), (0.52, -82.0), (0.58, 8.0), (0.64, -14.0), (0.72, 0.0), (1.0, -20.0)]).to_radians(); let (sa, ca) = a.sin_cos();
                let (tx, ty) = (rh.0 + ca * 2.5, rh.1 + sa * 2.5); self.ln((rh.0 - ca, rh.1 - sa), (tx, ty), WOOD[3], 0.6);
                for j in -2 * self.k..=2 * self.k { let o = j as f32 * one; let (px, py) = (tx - sa * o, ty + ca * o); self.fra(px - 0.75, py - 0.75, px + 0.75, py + 0.75, if j < 0 { STEEL[3] } else { STEEL[2] }, 1.0); } }
            // the work on the anvil, or held up beside its head
            let (px, py) = if look { (lh.0 as i32 - 2, lh.1 as i32 - 3) } else { (x + 7, f0 - 7 - hit as i32) };
            match piece { 0 => { self.r(px, py, px + 3, py + 2, COPPER[2]); self.p1(px + 1, py, COPPER[3]); }
                1 => { self.r(px, py, px + 3, py + 1, STEEL[3]); self.r(px, py + 1, px + 1, py + 2, STEEL[2]); self.r(px + 2, py + 1, px + 3, py + 2, STEEL[2]); }
                _ => { self.r(px, py, px + 2, py + 2, OLD_BRASS[2]); self.p1(px + 2, py + 1, OLD_BRASS[1]); } }
        }
        if g.pass == 2 && !look && u > 0.56 { let age = (u - 0.56) * 1.5; let (sx, sy) = (x as f32 + 8.5, f0 as f32 - 7.0);
            if hit { self.glow(sx + 2.0, sy - 1.0, 4.5, SPARK[0], 0.4); }
            for j in 0..(5 + (g.vig * 5.0) as i64) { let (p, q) = (ah(g.seed, n * 11 + j), ah(g.seed, n * 13 + j + 50)); let life = 0.25 + 0.3 * q; if age > life { continue; } let (px, py) = (sx + (p - 0.35) * 26.0 * age, sy - (10.0 + 16.0 * q) * age + 46.0 * age * age); if px > g.x + 5.5 { self.fpa(px, py, SPARK[(j % 2) as usize], 1.0 - age / life); } } }
    }

    // ------------------------------------------------------------ the hive
    /// Delegating: it conducts its bees (its helpers) from the map table, both arms beating time in
    /// wide curves, its body swaying with them, eyes on the farthest bee.
    fn do_conduct(&mut self, cx: &Cx, g: &Sg) {
        // (up on the dais behind the map table: it points at the map instead)
        if g.seat == Seat::Table && g.rise > 0 { return self.do_point(cx, g); }
        let (n, u) = lp(g.t, lper(2.0, g, 70), g.seed, 70); let w = (u * std::f32::consts::TAU).sin(); let w2 = (u * std::f32::consts::TAU * 2.0).sin();
        let bees = bees_of(&cx.ags[g.i]); let hive = hive_at(cx.rw);
        let bx = (0..bees).map(|j| bee_at(g, j, bees, hive, g.t).0).fold(g.x, |m, b| if (b - g.x).abs() > (m - g.x).abs() { b } else { m });
        let mut pz = Pz { ra: deg(-32.0 + 30.0 * w2), la: deg(212.0 + 26.0 * w), gaze: if bx < g.x - 2.0 { -1 } else if bx > g.x + 2.0 { 1 } else { 0 }, up: true, lean: if self.k == 2 { (w * 1.6).round() as i8 } else { 0 }, tip: -(w * 1.4).round() as i8, mo: if n % 4 == 0 { 3 } else { 0 }, sq: if w2 < -0.8 { 1 } else { 0 }, ..STAND };
        pz = self.alive(g, pz, true, 0, false);
        let (_, rh, _) = self.put(g, pz, 0.0, 0.0);
        if g.pass == 1 { // the baton, beating time from the right hand (never past half the way to the next seat)
            let hp = cx.rw.room(cx.ats[g.i].room).map_or(7.0, |q| q.spots.iter().map(|p| (p.0 as f32 - g.x).abs()).filter(|d| *d > 0.5).fold(f32::MAX, f32::min) * 0.5).clamp(5.0, 9.0);
            let a = (-58.0 + 34.0 * w2).to_radians(); let (tx, ty) = (rh.0 + a.cos() * 4.0, rh.1 + a.sin() * 4.0);
            let tx = tx.min(g.x + hp);
            self.ln((rh.0, rh.1), (tx, ty), hx(0xf0e8dc), 0.5); self.fpx(rh.0, rh.1, WOOD[1]); if g.vig > 0.0 { self.fpx(tx, ty, WHITE); } }
        if g.pass == 2 { for j in 0..bees { let (x, y) = bee_at(g, j, bees, hive, g.t); self.rw_bee(x, y, g.t + j as f64 * 0.13); } }
    }

    /// Up behind the map table: points down at the map, now here, now there (3 s), and talks it
    /// over (its mouth opens); a bee lands on the map now and then.
    fn do_point(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(3.0, g, 72); let (n, u) = lp(g.t, per, g.seed, 72);
        let mx = cx.rw.room(cx.ats[g.i].room).map_or(g.x, |q| map_table(q).0 as f32);
        let side: i8 = if mx >= g.x { 1 } else { -1 };
        let a = [32i16, 48, 60][(n.rem_euclid(3)) as usize];
        let talk = u > 0.55 && u < 0.8 && n % 2 == 0;
        let (la, ra) = if side > 0 { (120, a) } else { (180 - a, 60) };
        let mut pz = Pz { la, ra, gaze: side, mo: if talk { 1 } else { 0 }, ..STAND };
        if u > 0.85 { pz.gaze = -side; }
        pz = self.alive(g, pz, !talk, 0, false);
        self.put(g, pz, 0.0, 0.0);
        if g.pass == 2 && g.spot % 2 == 0 { let (_, v) = lp(g.t, 3.0, g.seed, 73); if v < 0.45 { let y = cx.rw.room(cx.ats[g.i].room).map_or(g.y, |q| map_table(q).1 as f32) - 2.0; self.rw_bee(mx - 3.0 + (n.rem_euclid(4)) as f32 * 1.5, y, g.t); } }
    }

    // ------------------------------------------------------------ the engine
    /// Commands: feeds the fire, on its own clock (1.5 s): down into the coal, a heave round with
    /// its whole body, and the coal flies in at its firebox door (a crimson flash, a puff of
    /// smoke), the scarf swinging after; past 75% CPU it wipes its brow now and then.
    fn do_stoke(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.b, lper(1.5, g, 80), g.seed, 80);
        let hot = cx.m.cpu > 0.75; let wipe = hot && n % 6 == 0 && u < 0.3;
        // (it faces its firebox: on its right, or mirrored, on its left)
        let fc: f32 = if g.face < 0 { -1.0 } else { 1.0 };
        let la = keys(u, &[(0.0, 138.0), (0.18, 144.0), (0.30, 150.0), (0.48, 40.0), (0.66, 36.0), (1.0, 138.0)]); let ra = keys(u, &[(0.0, 148.0), (0.18, 156.0), (0.30, 150.0), (0.48, 0.0), (0.66, 4.0), (1.0, 148.0)]);
        let lean = keys(u, &[(0.0, -1.0), (0.18, -2.0), (0.30, -2.0), (0.48, 2.0), (0.64, 2.0), (1.0, -1.0)]);
        let digging = !(0.31..0.86).contains(&u); let throw = (0.42..0.66).contains(&u);
        let mut pz = Pz { la: deg(la), ra: deg(ra), gaze: if digging { -1 } else { 1 }, dn: digging, lid: 1, mo: if throw { 1 } else { 2 }, sq: if digging && u > 0.08 && u < 0.3 { 2 } else if throw { -1 } else { 0 }, tip: if digging { 1 } else if throw { -1 } else { 0 }, lean: if self.k == 2 { lean.round() as i8 } else { 0 }, fl: if throw { (-1, 0) } else { (0, 0) }, ..STAND };
        if wipe { pz = Pz { la: -100, ra: 70, shut: true, ..STAND }; }
        if fc < 0.0 { let (la, ra) = (180 - pz.ra, 180 - pz.la); pz.la = la; pz.ra = ra; pz.gaze = -pz.gaze; pz.lean = -pz.lean; pz.tip = -pz.tip; let f = pz.fl; pz.fl = pz.fr; pz.fr = (-f.0, f.1); }
        pz = self.alive(g, pz, !throw, 0, false);
        let (d, rh0, lh0) = self.put(g, pz, 0.0, 0.0); let chin = self.chin(g, &d, 0.0);
        // (the hand toward the firebox leads)
        let (rh, lh) = if fc > 0.0 { (rh0, lh0) } else { (lh0, rh0) };
        let door = (g.x + 7.5 * fc, g.y - 7.0); let one = 1.0 / self.k as f32;
        if g.pass == 1 && !wipe {
            // the shovel: the shaft through both hands, the blade past the leading one, never
            // up across the face; from the coal on one side round to the door on the other
            let m = keys(u, &[(0.0, 0.0), (0.30, 0.0), (0.48, 1.0), (0.68, 1.0), (1.0, 0.0)]);
            let (a, b) = ((g.x + 2.5 * fc, g.y - 5.0), (g.x - 5.5 * fc, g.y - 0.5 - keys(u, &[(0.2, 0.0), (0.32, 1.5)]))); let (c, e) = ((lh.0 - fc, lh.1), (rh.0 + 2.5 * fc, rh.1 - 0.5));
            let l = |p: f32, q: f32| p + (q - p) * m; let (ax, ay, bx, by) = (l(a.0, c.0), l(a.1, c.1).max(chin + 0.5), l(b.0, e.0), l(b.1, e.1).max(chin + 1.0));
            self.ln((ax, ay), (bx, by), WOOD[3], 0.6); self.fra(bx - 1.0, by - 1.0, bx + 1.5, by + 1.0, STEEL[2], 1.0); self.fra(bx - 1.0, by - 1.0, bx + 1.5, by - 1.0 + one, STEEL[3], 1.0);
            if (0.16..0.5).contains(&u) { self.fra(bx - 0.5, by - 2.0, bx + 1.0, by - 1.0, hx(0x2a2a34), 1.0); self.fra(bx, by - 2.0, bx + one, by - 2.0 + one, hx(0x5a5a70), 1.0); }
        }
        if g.pass == 2 {
            // (a firebox only in the engine, its glow short of the stoker's face: elsewhere the coal goes down the bench's chute)
            if (0.48..0.62).contains(&u) { for j in 0..4 { let v = ((u - 0.48) / 0.10 - j as f32 * 0.12).clamp(0.0, 1.0); if v > 0.0 && v < 1.0 { let (px, py) = (rh.0 + 2.0 * fc + v * (door.0 - rh.0 - 2.0 * fc), rh.1 - 1.0 + v * (door.1 - rh.1 + 1.0) - (v * 3.1).sin() * 1.5); self.fra(px, py, px + 1.0, py + 1.0, hx(0x2a2a34), 1.0); } } }
            if (0.56..0.9).contains(&u) && g.seat == Seat::Stoke { let a = keys(u, &[(0.56, 0.0), (0.62, 1.0), (0.9, 0.0)]); let dx = if fc > 0.0 { door.0 as i32 } else { door.0 as i32 - 4 }; self.ra(dx, door.1 as i32 - 3, dx + 4, door.1 as i32 + 3, FLASH, 0.36 * a); self.glow(door.0 + 3.5 * fc, door.1 + 1.0, 5.0, FLASH, 0.4 * a);
                for j in 0..5 { let h = ah(g.seed, n * 7 + j); let w = (u - 0.58) * 3.0 - h * 0.2; if (0.0..0.8).contains(&w) { self.fpa(door.0 + fc * (1.5 - w * 2.5 * h) + (h - 0.5) * 2.0, door.1 - 2.0 - w * 9.0 * (0.5 + h), hx(0xff8a9a), 1.0 - w / 0.8); } } }
            if u >= 0.62 { let v = (u - 0.62) / 0.38; for j in 0..2 { let o = j as f32 * one; self.fpa(door.0 + o, door.1 - 4.0 - o - v * 5.0, SMOKE, 0.5 * (1.0 - v)); } }
            if wipe { self.fpx(g.x - 4.5 * fc, g.y - 8.0 + u * 20.0, hx(0xa8d8f0)); }
            else if g.vig > 0.6 && !self.calm { self.sweat(g.x - 5.5 * fc, g.y - 12.0, g.t / 1.1 + ah(g.seed, 81) as f64, 0.5); }
        }
    }

    /// Commands, away from the engine: a little machine hugged to its belly, its crank going round
    /// and round (on its own clock), its wheel turning, a puff at each turn; it leans into the
    /// push and rides up on the pull.
    fn do_crank(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.b, lper(0.9, g, 84), g.seed, 84); let (sa, ca) = (u * std::f32::consts::TAU).sin_cos(); let one = 1.0 / self.k as f32;
        let rest = n % 9 == 8;
        let mut pz = Pz { la: 60, ra: if rest { -42 } else { deg(22.0 + 24.0 * sa) }, dn: !rest, lid: if rest { 3 } else { 1 }, mo: if rest { 3 } else { 4 }, sq: if rest { 0 } else if sa > 0.6 { 1 } else if sa < -0.6 { -1 } else { 0 }, tip: if ca > 0.3 { 1 } else if ca < -0.3 { -1 } else { 0 }, lean: if self.k == 2 && !rest { (ca * 1.4).round() as i8 } else { 0 }, ..STAND };
        pz = self.alive(g, pz, rest, 0, false);
        let (d, ..) = self.put(g, pz, 0.0, 0.0); let y = self.chin(g, &d, 0.0); let h = (g.y - y).max(2.5); let x = g.x - 4.0; let (cx0, cy0) = (x + 7.5, y + 1.0);
        if g.pass == 1 {
            self.fra(x, y, x + 6.5, y + h, STEEL[1], 1.0); self.fra(x, y, x + 6.5, y + one, STEEL[3], 1.0); self.fra(x, y + h - one, x + 6.5, y + h, STEEL[0], 1.0); self.fra(x - 1.0, y - 1.0, x, y + 1.0, STEEL[2], 1.0);
            // the wheel on its front, a bright tooth going round
            self.ell(x + 3.2, y + h * 0.5, 1.4, 1.4, &|_, _, d, _, _| Some(if d > 0.6 { STEEL[3] } else { g.dye[2] })); let a = if rest { 0.0 } else { u * std::f32::consts::TAU }; self.fpx(x + 3.0 + a.cos(), y + h * 0.5 + a.sin() - 0.2, WHITE);
            let (hx0, hy0) = if rest { (cx0, cy0 + 1.8) } else { (cx0 + ca * 1.8, cy0 + sa * 1.8) }; self.thin((cx0, cy0), (hx0, hy0), STEEL[3]); self.fra(hx0 - 0.5, hy0 - 0.5, hx0 + 0.5, hy0 + 0.5, WOOD[3], 1.0);
        }
        if g.pass == 2 && !rest { for j in 0..2 { let v = (u + j as f32 * 0.5).fract(); self.fpa(x - 0.5 - v * 2.5, y - 1.5 - v * 4.0, SMOKE, 0.6 * (1.0 - v)); } if g.vig > 0.6 && !self.calm { self.sweat(g.x - 6.0, g.y - 11.0, g.t / 1.1 + ah(g.seed, 85) as f64, 0.5); } }
        let _ = cx;
    }
    // ------------------------------------------------------------ stations: one action each
    /// the arm on the side it faces, raised to `a` (degrees, as the left arm's): (la, ra)
    fn reach(face: i8, a: i16) -> (i16, i16) { if face > 0 { (STAND.la, 180 - a) } else { (a, STAND.ra) } }
    /// Up the rolling ladder at the bookcase: reaches up to a shelf, pulls a book down, reads a
    /// page or two, and puts it back (5 s).
    fn do_shelf(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(5.0, g, 31); let (n, u) = lp(g.t, per, g.seed, 31); let w = u * 5.0;
        let fc = if g.face == 0 { -1 } else { g.face };
        let (stage, mut pz) = if w < 1.0 { let (la, ra) = Sc::reach(fc, 250); (0, Pz { la, ra, up: true, gaze: fc, sq: -1, lean: if self.k == 2 { fc } else { 0 }, ..STAND }) }
            else if w < 1.5 { let (la, ra) = Sc::reach(fc, 205); (1, Pz { la, ra, gaze: fc, ..STAND }) }
            else if w < 4.3 { (2, Pz { la: 25, ra: 155, dn: true, gaze: [-1, 0, 1, 0][((w - 1.5) / 0.7) as usize % 4], ..STAND }) }
            else { let (la, ra) = Sc::reach(fc, 248); (3, Pz { la, ra, up: true, gaze: fc, ..STAND }) };
        pz = self.alive(g, pz, stage == 2, 0, false);
        let (d, rh, lh) = self.put(g, pz, 0.0, 0.0); let chin = self.chin(g, &d, 0.0);
        if g.pass == 1 {
            let h = if fc < 0 { lh } else { rh };
            match stage {
                1 | 3 => { let c = [hx(0x7a3a4a), hx(0x3a5a8a), hx(0x3a6a5a)][(n.rem_euclid(3)) as usize]; self.fra(h.0 - 1.0, h.1 - 3.0, h.0 + 0.5, h.1 + 0.5, c, 1.0); self.fra(h.0 - 1.0, h.1 - 3.0, h.0 - 0.5, h.1 + 0.5, mix(c, WHITE, 0.25), 1.0); }
                2 => { let (bx, by) = (((rh.0 + lh.0) * 0.5).round() as i32 - 2, (((rh.1 + lh.1) * 0.5).round() - 2.0).max(chin.ceil()) as i32); self.book(bx, by, n.rem_euclid(3) as usize); }
                _ => {}
            }
        }
        let _ = cx;
    }
    /// On a cushion under the slate: sits looking up at it, a hand at its chin, thoughts rising;
    /// now and then a nod, and a hand up (a question for the one at the slate).
    fn do_ponder(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(9.0, g, 45); let (n, u) = lp(g.t, per, g.seed, 45); let w = u * 9.0;
        let ask = n % 3 == 1 && (6.0..7.4).contains(&w); let nod = (3.0..3.4).contains(&w);
        let mut pz = Pz { sit: true, la: 110, ra: if ask { -82 } else { -30 }, up: !nod, gaze: g.face, mo: if ask { 1 } else { 0 }, ..STAND };
        if nod { pz.sq = 1; pz.gaze = 0; pz.lid = 3; }
        pz = self.alive(g, pz, !ask, 0, false);
        self.put(g, pz, 0.0, -1.0);
        if g.pass == 2 && !ask && !nod { self.bubbles(g.x + 4.0 * if g.face < 0 { -1.0 } else { 1.0 } - if g.face < 0 { 3.0 } else { 0.0 }, g.y - 12.0, g.t + ah(g.seed, 46) as f64 * 3.0); }
        let _ = cx;
    }
    /// At the press: reaches up for its bar and pulls it down (the platen comes down with it),
    /// holds, lets it back up (2.4 s).
    fn do_press(&mut self, cx: &Cx, g: &Sg) {
        let v = press_pull(g.seed, g.spot, g.t);
        let ra = [-100i16, -66, -32, 0, 20][(v * 4.0).round() as usize];
        let mut pz = Pz { ra, la: if v > 0.5 { 100 } else { 130 }, up: v < 0.5, gaze: 1, mo: if v > 0.8 { 2 } else { 0 }, ..STAND };
        if v > 0.7 { pz.sq = 2; pz.lid = 1; pz.mo = 4; }
        if self.k == 2 { pz.lean = (v * 2.0).round() as i8; } pz.tip = if v > 0.7 { 1 } else if v > 0.2 { -1 } else { 0 };
        pz = self.alive(g, pz, v < 0.2, 0, false);
        let (_, rh, _) = self.put(g, pz, 0.0, 0.0);
        if g.pass == 1 { if let Some(q) = cx.rw.room(R::Press) { let (px, py) = press_pivot(q, g.x); self.ln((px, py), (rh.0 + 0.5, rh.1), STEEL[2], 0.6); self.fra(rh.0 - 0.5, rh.1 - 0.5, rh.0 + 1.0, rh.1 + 0.5, STEEL[3], 1.0); } }
    }
    /// At the type case: picks letters from it, a hand at a time; every fourth time holds one up
    /// to its eye (1.8 s).
    fn do_typeset(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(1.8, g, 52); let (n, u) = lp(g.b, per, g.seed, 52); let f = (u * 6.0) as i32;
        let look = n % 4 == 0 && u > 0.5;
        let mut pz = if look { Pz { ra: -62, la: 120, up: true, gaze: 1, ..STAND } } else { Pz { la: if f % 2 == 0 { 28 } else { 44 }, ra: if f % 2 == 1 { 152 } else { 136 }, gaze: if f % 3 == 0 { 0 } else { g.face }, dn: true, mo: 4, tip: if f % 2 == 0 { 1 } else { 0 }, lean: if self.k == 2 { f.rem_euclid(3) as i8 - 1 } else { 0 }, ..STAND } };
        pz = self.alive(g, pz, !look, 0, false);
        let (_, rh, _) = self.put(g, pz, 0.0, 0.0);
        if g.pass == 1 && look { self.fra(rh.0 - 0.5, rh.1 - 1.5, rh.0 + 0.5, rh.1 - 0.5, STEEL[3], 1.0); }
        let _ = cx;
    }
    /// Up on the catwalk by the drying line: takes a sheet from the pile at its feet, lifts it,
    /// pegs it up on the line, looks it over (4 s).
    fn do_hang(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(4.0, g, 54); let (_, u) = lp(g.t, per, g.seed, 54); let w = u * 4.0;
        let (stage, mut pz) = if w < 0.9 { (0, Pz { la: 140, ra: 40, sq: 2, dn: true, gaze: g.face, ..STAND }) }
            else if w < 1.4 { (1, Pz { la: 25, ra: 155, ..STAND }) }
            else if w < 2.6 { (2, Pz { la: 252, ra: -72, up: true, mo: 4, sq: -1, ..STAND }) }
            else { (3, Pz { up: true, gaze: g.face, lid: if w < 3.2 { 3 } else { 0 }, ..STAND }) };
        pz = self.alive(g, pz, stage != 2, 0, false);
        let (d, rh, lh) = self.put(g, pz, 0.0, 0.0); let chin = self.chin(g, &d, 0.0);
        if g.pass == 1 && (stage == 1 || stage == 2) { let (mx, my) = ((rh.0 + lh.0) * 0.5, if stage == 1 { ((rh.1 + lh.1) * 0.5).max(chin + 2.0) } else { (rh.1 + lh.1) * 0.5 }); self.fra(mx - 1.5, my - if stage == 2 { 4.0 } else { 2.0 }, mx + 1.5, my + if stage == 2 { 0.0 } else { 2.0 }, mix(PAPER, PAPER_SH, 0.15), 1.0); }
        let _ = cx;
    }
    /// At the short bench: tinkers with a piece, a screwdriver turning in its hand; every fourth
    /// time holds the piece up to look at it (2.2 s).
    fn do_tinker(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(2.2, g, 62); let (n, u) = lp(g.b, per, g.seed, 62); let f = (u * 8.0) as i32;
        let hold = n % 4 == 2 && u > 0.5;
        let fc = if g.face == 0 { 1 } else { g.face };
        let mut pz = if hold { let (la, ra) = Sc::reach(-fc, 215); Pz { la, ra, up: true, gaze: -fc, mo: 3, lean: if self.k == 2 { -fc } else { 0 }, ..STAND } } else { Pz { la: 30, ra: if f % 2 == 0 { 150 } else { 138 }, gaze: fc, mo: 4, dn: true, lean: if self.k == 2 { fc } else { 0 }, tip: if f % 4 < 2 { 1 } else { 0 }, ..STAND } };
        pz = self.alive(g, pz, !hold, 0, false);
        let (d, rh, lh) = self.put(g, pz, 0.0, 0.0); let chin = self.chin(g, &d, 0.0);
        if g.pass == 1 {
            let piece = (ah(g.seed, 61) * 3.0) as usize; let pc = [COPPER[2], STEEL[3], OLD_BRASS[2]][piece];
            if hold { let h = if fc > 0 { lh } else { rh }; self.fra(h.0 - 1.0, h.1 - 2.0, h.0 + 1.0, h.1, pc, 1.0); }
            else { let (mx, my) = ((rh.0 + lh.0) * 0.5, ((rh.1 + lh.1) * 0.5).max(chin)); self.fra(mx - 1.0, my, mx + 1.0, my + 1.0, pc, 1.0); let ry = rh.1.max(chin); self.thin((rh.0 + 0.5, ry - 1.0), (rh.0 - 1.0, ry + 1.0), if f % 2 == 0 { STEEL[3] } else { STEEL[2] }); self.fpx(rh.0 + 0.5, ry - 1.0, g.dye[2]); }
        }
        let _ = cx;
    }
    /// On a crate, a tray of bolts on its knees: picks one, looks, drops it in the bin beside it
    /// (1.1 s).
    fn do_sort(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(1.1, g, 64); let (n, u) = lp(g.t, per, g.seed, 64);
        let stage = if u < 0.4 { 0 } else if u < 0.7 { 1 } else { 2 };
        let side = if n % 2 == 0 { 1.0 } else { -1.0 };
        let mut pz = match stage { 0 => Pz { la: 40, ra: 140, sit: true, gaze: 0, mo: 2, ..STAND }, 1 => Pz { la: 40, ra: -40, sit: true, up: true, gaze: 1, ..STAND }, _ => if side > 0.0 { Pz { la: 40, ra: 30, sit: true, gaze: 1, ..STAND } } else { Pz { la: 150, ra: 140, sit: true, gaze: -1, ..STAND } } };
        pz = self.alive(g, pz, stage == 0, 0, false);
        let (_, rh, lh) = self.put(g, pz, 0.0, 0.0);
        if g.pass == 1 {
            // the tray on its knees, bolts in it
            let (x, y) = (g.x, g.y - 1.5);
            self.fra(x - 4.0, y - 1.0, x + 4.0, y, WOOD[2], 1.0); self.fra(x - 4.0, y - 1.5, x + 4.0, y - 1.0, WOOD[3], 1.0);
            for j in 0..4 { self.fra(x - 3.0 + j as f32 * 2.0, y - 2.0, x - 2.5 + j as f32 * 2.0, y - 1.5, STEEL[2 + (j % 2) as usize], 1.0); }
            let h = if stage == 2 && side < 0.0 { lh } else { rh };
            if stage >= 1 { self.fra(h.0 - 0.5, h.1 - 1.0, h.0 + 0.5, h.1, STEEL[3], 1.0); }
        }
        let _ = cx;
    }
    /// At the vice: files the piece in its jaws, push and draw (0.9 s); every fifth time blows the
    /// filings off.
    fn do_file(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(0.9, g, 66); let (n, u) = lp(g.b, per, g.seed, 66);
        let fc = if g.face == 0 { 1.0 } else { g.face as f32 };
        let blow = n % 5 == 0 && u > 0.6; let push = u < 0.5;
        let mut pz = if blow { Pz { la: 60, ra: 120, mo: 1, gaze: g.face, ..STAND } } else { Pz { la: if fc > 0.0 { 30 } else { 50 }, ra: if fc > 0.0 { 130 } else { 150 }, gaze: g.face, mo: 4, lid: 1, dn: true, lean: if self.k == 2 { if push { 2 * fc as i8 } else { 0 } } else { 0 }, sq: push as i8, ..STAND } };
        pz = self.alive(g, pz, !blow, 0, false);
        let dx = if blow { 0.0 } else if push { 0.5 * fc } else { -0.5 * fc };
        let (_, rh, lh) = self.put(g, pz, dx, 0.0);
        let (vx, vy) = (g.x + 6.0 * fc, g.y - 10.0);
        if g.pass == 1 && !blow { let far = if fc > 0.0 { rh } else { lh }; let near = if fc > 0.0 { lh } else { rh }; self.thin((near.0, near.1), (far.0 + fc * 2.0, far.1 - 0.5), STEEL[3]); }
        if g.pass == 2 && !blow && push { for j in 0..2 { let a = ah(g.seed, n * 2 + j); self.fpx(vx + (a - 0.5) * 2.0, vy + 2.0 + a * 1.5, SPARK[0]); } }
        if g.pass == 2 && blow { let v = (u - 0.6) / 0.4; for j in 0..3 { self.fpa(vx - fc * (1.0 - v) + j as f32 * 0.5 * fc, vy - 1.0 - v * 2.0 + j as f32 * 0.5, hx(0xc8ccd0), 0.7 * (1.0 - v)); } }
        let _ = cx;
    }
    /// Up the step ladder at the jar shelf: rummages in a jar, takes a part, looks at it, hands it
    /// down (6 s).
    fn do_fetch(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(6.0, g, 68); let (n, u) = lp(g.t, per, g.seed, 68); let w = u * 6.0;
        let fc = if g.face == 0 { -1 } else { g.face };
        let (stage, mut pz) = if w < 2.4 { let (la, ra) = Sc::reach(fc, if ((w * 3.0) as i32) % 2 == 0 { 252 } else { 238 }); (0, Pz { la, ra, up: true, gaze: fc, mo: 4, sq: -1, lean: if self.k == 2 { fc } else { 0 }, ..STAND }) }
            else if w < 3.6 { (1, Pz { la: 25, ra: 155, gaze: 0, mo: 1, ..STAND }) }
            else if w < 4.6 { let (la, ra) = Sc::reach(-fc, 150); (2, Pz { la, ra, gaze: -fc, ..STAND }) }
            else { (3, Pz { up: true, gaze: fc, ..STAND }) };
        pz = self.alive(g, pz, stage == 3, 0, false);
        let (d, rh, lh) = self.put(g, pz, 0.0, 0.0); let chin = self.chin(g, &d, 0.0);
        if g.pass == 1 && (stage == 1 || stage == 2) {
            let h = if stage == 1 { ((rh.0 + lh.0) * 0.5, ((rh.1 + lh.1) * 0.5).max(chin + 1.5)) } else if fc > 0 { lh } else { rh };
            let pc = [COPPER[2], STEEL[3], OLD_BRASS[2]][(n.rem_euclid(3)) as usize]; self.fra(h.0 - 1.0, h.1 - 1.5, h.0 + 0.5, h.1, pc, 1.0);
        }
        let _ = cx;
    }
    /// Up on the catwalk at the gauges: reads them (its eyes from one to the other), writes on its
    /// clipboard, taps a dial now and then (5 s).
    fn do_gauge(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(5.0, g, 82); let (n, u) = lp(g.t, per, g.seed, 82); let w = u * 5.0;
        // (a gauge either side of it: it reads one, then the other, and taps one of them)
        let fc: i8 = if n % 2 == 0 { 1 } else { -1 };
        let (stage, mut pz) = if w < 1.6 { (0, Pz { la: 30, ra: 60, up: true, gaze: if w < 0.8 { -1 } else { 1 }, ..STAND }) }
            else if w < 3.6 { (1, Pz { la: 30, ra: if ((w * 6.0) as i32) % 2 == 0 { 150 } else { 140 }, gaze: 0, dn: true, lid: 1, ..STAND }) }
            else if w < 4.1 && n % 3 != 2 { let (la, ra) = Sc::reach(fc, 215); (2, Pz { la, ra, gaze: fc, up: true, mo: 1, ..STAND }) }
            else { (3, Pz { la: 30, ra: 60, gaze: fc, ..STAND }) };
        pz = self.alive(g, pz, stage != 0, 0, false);
        let (_, rh, lh) = self.put(g, pz, 0.0, 0.0);
        if g.pass == 1 && stage != 2 {
            // the clipboard in the left hand
            // (held low, at its belly: under its face)
            let (bx, by) = (lh.0, lh.1.max(g.y - 4.0)); self.fra(bx - 1.0, by - 1.0, bx + 2.5, by + 2.5, WOOD[2], 1.0); self.fra(bx - 0.5, by - 0.5, bx + 2.0, by + 2.5, PAPER, 1.0);
            if stage == 1 { self.fra(bx, by + 0.5, bx + 1.5, by + 1.0, INKLINE, 1.0); self.fra(rh.0 - 0.5, rh.1 - 1.0, rh.0, rh.1, INK, 1.0); }
        }
        let _ = cx;
    }

    // ------------------------------------------------------------ resting
    /// Idle at the hot spring: soaking (eyes mostly shut, a towel on its head, rings on the
    /// water), at the rim kicking its feet, or on a rock at its pastime: juggling, folding and
    /// throwing paper planes, or twisting a cube.
    fn do_idle(&mut self, cx: &Cx, g: &Sg, act: Act) {
        let towel = g.dye[3];
        // in a scene with a neighbour: its pose while the scene holds, and its own pastime's things
        // faded out (`own`: how much of them is left)
        let duo = cx.duos.iter().find_map(|d| d.i.iter().position(|&j| j == g.i).map(|me| (d, me, d.level(self.t) * g.grip)));
        let own = 1.0 - duo.map_or(0.0, |d| d.2); let play = duo.filter(|d| d.2 >= 0.5).map(|(d, me, _)| self.duo_pose(d, me).0);
        match g.seat {
            Seat::Water => {
                let (n, u) = lp(g.t, 10.0, g.seed, 90); let dunk = n % 3 == 0 && u > 0.8;
                let mut pz = Pz { sit: true, lid: if (g.t * 0.2 + ah(g.seed, 91) as f64).fract() < 0.7 { 3 } else { 0 }, la: 150, ra: 30, ..STAND };
                pz = match play { Some(p) => self.alive(g, p, false, 0, false), None => self.alive(g, pz, false, self.look_of(cx, g), false) };
                // (in up to the chin)
                let deep = SOAK + if dunk { (((u - 0.8) * 5.0) * std::f32::consts::PI).sin() * 2.0 * own } else { 0.0 };
                let (d, _, _) = self.put(g, pz, 0.0, deep);
                let ty = ((g.y + deep) * self.k as f32 + d.head as f32).round() / self.k as f32 + 1.0;
                if g.pass == 1 { let (tx0, ty) = (g.x as i32 - 3, ty as i32); self.r(tx0, ty, tx0 + 7, ty + 2, towel); self.r(tx0 + 1, ty - 1, tx0 + 6, ty, mix(towel, WHITE, 0.3)); }
                if g.pass == 2 && dunk && own >= 1.0 { for j in 0..3 { let v = ((u - 0.8) * 5.0 + j as f32 * 0.33).fract(); self.fpa(g.x - 2.0 + j as f32 * 2.0, g.y - 4.0 - v * 3.0, hx(0xc8f0f0), 1.0 - v); } }
            }
            Seat::Edge => {
                let kick = ((g.t * 2.0 + ah(g.seed, 93) as f64) as i64) % 2 == 0;
                let mut pz = Pz { la: 150, ra: 30, fl: (0, if kick { 1 } else { 0 }), fr: (0, if kick { 0 } else { 1 }), lean: if self.k == 2 { ((g.t * 1.6 + ah(g.seed, 94) as f64 * 6.0).sin() * 1.4).round() as i8 } else { 0 }, ..STAND };
                if let Some(p) = play { pz = Pz { fl: pz.fl, fr: pz.fr, ..p }; }
                pz = if play.is_some() { self.alive(g, pz, true, 0, false) } else { self.alive(g, pz, true, self.look_of(cx, g), self.fidget_ok(cx, g)) };
                self.put(g, pz, 0.0, 0.0);
                let wy = g.y + g.rise as f32 - 4.0;
                if g.pass == 2 { let sx = g.x + if kick { -2.0 } else { 1.0 }; self.fpa(sx, wy, hx(0xc8f0f0), 0.8); self.fpa(sx + 0.5, wy - 0.5, hx(0xc8f0f0), 0.6); }
            }
            Seat::Mat => self.do_nap(cx, g),
            _ => match act {
                Act::Juggle => {
                    // (the balls go up over its head, the hands up beside it: never across the face)
                    let (_, u) = lp(g.t, lper(1.2, g, 94), g.seed, 94); let lft = u < 0.5;
                    let mut pz = Pz { sit: g.seat == Seat::Rock, la: if lft { 246 } else { 234 }, ra: if lft { -54 } else { -66 }, up: true, ..STAND };
                    let top = (0..3).map(|j| ball(u + j as f32 / 3.0)).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap(); pz.gaze = if top.0 < -1.0 { -1 } else if top.0 > 1.0 { 1 } else { 0 };
                    pz = self.alive(g, play.unwrap_or(pz), true, 0, false);
                    self.put(g, pz, 0.0, 0.0);
                    let base = g.y - if pz.sit { 15.0 } else { 17.0 };
                    if g.pass == 2 { for (j, c) in [hx(0xe06a6a), hx(0x6aa0d8), hx(0xe8d070)].iter().enumerate() { let (bx, by) = ball(u + j as f32 / 3.0); self.fra((g.x + bx).floor(), (base + by).floor(), (g.x + bx).floor() + 1.0, (base + by).floor() + 1.0, *c, own); } }
                }
                Act::Plane => {
                    let (n, u) = lp(g.t, lper(6.0, g, 95), g.seed, 95); let w = u * 6.0;
                    let mut pz = if w < 2.0 { Pz { la: 25, ra: 155, mo: 2, ..STAND } } else if w < 2.3 { Pz { ra: -60, mo: 1, ..STAND } } else { Pz { up: true, ..STAND } };
                    pz.sit = g.seat == Seat::Rock;
                    let q = cx.rw.room(cx.ats[g.i].room); let (x0, x1) = q.map_or((g.x - 40.0, g.x + 40.0), |q| (q.x0 as f32 + 6.0, q.x1 as f32 - 6.0));
                    let dir = if (g.x - x0) > (x1 - g.x) { -1.0 } else { 1.0 }; let span = if dir < 0.0 { g.x - x0 - 4.0 } else { x1 - g.x - 4.0 };
                    let v = ((w - 2.3) / 3.0).clamp(0.0, 1.0); let (px, py) = (g.x + dir * (4.0 + span * v), g.y - 12.0 + v * 9.0 + (v * 9.0).sin() * 1.5);
                    if w >= 2.3 { pz.gaze = if dir < 0.0 { -1 } else { 1 }; }
                    pz = self.alive(g, play.unwrap_or(pz), true, 0, false);
                    let dy = 0.0; self.put(g, pz, 0.0, dy);
                    if g.pass == 1 && w < 2.0 { let s = (w / 2.0 * 3.0) as i32 + 1; let (cx0, cy0) = (g.x as i32, (g.y + dy) as i32 - 4); self.ra(cx0 - s / 2, cy0, cx0 - s / 2 + s, cy0 + 1, PAPER, own); }
                    if g.pass == 2 && w >= 2.3 && w < 5.6 && own >= 0.5 { self.plane(px, py, dir); }
                    if g.pass == 2 && w >= 5.3 && w < 6.0 { let r = (w - 5.3) * 4.0; for j in 0..8 { let a = j as f32 / 8.0 * 6.283; self.fpa(px + a.cos() * r, g.y - 4.0 + a.sin() * r * 0.3, hx(0x9ad0c8), 0.6 * own * (1.0 - (w - 5.3) / 0.7)); } }
                    let _ = n;
                }
                _ => {
                    // a cube: four twists, then (now and then) solved, with a little hop
                    let (n, u) = lp(g.t, lper(2.4, g, 96), g.seed, 96); let tw = (u * 4.0) as i32; let solved = n % 4 == 3 && u > 0.75;
                    let mut pz = Pz { la: 25, ra: if tw % 2 == 0 { 155 } else { 145 }, mo: if solved { 3 } else { 4 }, lid: if solved { 3 } else { 0 }, dn: !solved, sit: g.seat == Seat::Rock, ..STAND };
                    pz = self.alive(g, play.unwrap_or(pz), true, 0, false);
                    let dy = -if solved && u > 0.85 { 1.0 } else { 0.0 }; self.put(g, pz, 0.0, dy);
                    if g.pass == 1 { let cols = [hx(0xe06a6a), hx(0x6aa0d8), hx(0xe8d070), hx(0x6ac86a), hx(0xf0f0f0)]; let (cx0, cy0) = (g.x as i32 - 1, (g.y + dy) as i32 - 4);
                        for yy in 0..3 { for xx in 0..3 { let c = if solved { cols[0] } else { cols[((xx + yy * 2 + tw + (n as i32)) % 5) as usize] }; self.pa1(cx0 + xx, cy0 + yy, c, own); } } }
                }
            },
        }
    }
    /// a juggled ball, `u` round its loop: (x, y) from the hands' middle
    /// (a paper plane, flying `dir`)
    fn plane(&mut self, x: f32, y: f32, dir: f32) { for (dx, dy) in [(0.0, 0.0), (-0.5, 0.0), (-1.0, -0.5), (-1.0, 0.0), (-1.5, -0.5), (-1.5, 0.5)] { self.fpx(x + dx * dir * 2.0, y + dy * 2.0, if dy > 0.0 { PAPER_SH } else { PAPER }); } }

    // ------------------------------------------------------------ napping
    /// Napping: in a bunk, tucked in, only its head showing, the blanket rising with its breath
    /// and a roll-over now and then; on a mat (or anywhere else) curled up asleep. Zzz rise.
    fn do_nap(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.t, 45.0, g.seed, 100); let roll = u > 0.97; let side = if n % 2 == 0 { -1 } else { 1 };
        let breath = (lp(g.t, 3.2, g.seed, 101).1) < 0.5;
        if let Seat::Bunk(upper) = g.seat {
            let berth = berth(upper); let settle = g.grip.min(1.0); let dy = -berth * settle + 2.0;
            if settle > 0.95 { self.lie(cx.m.heat >= 2.0 && !self.calm, g, berth, breath, roll); return; }
            let mut pz = Pz { sit: true, shut: true, tip: side, gaze: side, la: 100, ra: 80, ..STAND };
            pz = self.alive(g, pz, false, 0, false);
            if roll { pz.gaze = -side; }
            self.put(g, pz, 0.0, dy);
            if g.pass == 1 { // the blanket over it up to its chin, rising and falling
                let (x, by) = (g.x.round() as i32, (g.y + dy).round() as i32 - 4 - breath as i32 + roll as i32);
                let c = g.dye[2]; let hot = cx.m.heat >= 2.0; let by = by + if hot { 2 } else { 0 };
                self.r(x - 7, by, x + 8, (g.y - berth * settle).round() as i32 + 1, c); self.r(x - 7, by, x + 8, by + 1, mix(c, WHITE, 0.25));
                for j in (x - 6..x + 7).step_by(4) { self.p1(j, by + 2, mix(c, INK, 0.2)); }
                if hot { self.r(x + 5, by - 1, x + 7, by, hx(0xe8d8c0)); }
            }
            if g.pass == 2 { self.zzz(g.x + 4.0, g.y + dy - 9.0, g.t); }
            return;
        }
        let mut pz = Pz { sit: true, shut: true, la: 110, ra: 70, tip: side, sq: if self.k == 2 { 2 } else { 1 }, ..STAND };
        pz = self.alive(g, pz, false, 0, false);
        self.put(g, pz, 0.0, 0.0);
        if g.pass == 2 { self.zzz(g.x + 4.0, g.y - 9.0, g.t); }
    }
    /// A sleeper lying in its berth (`berth` std px over the floor), facing the room: the head on
    /// the pillow at the left with its eyes shut, its kind's crown round it, its scarf at its neck;
    /// the blanket, in its project's colour, a hump over the body from the shoulder to the feet,
    /// rising with each breath (3.2 s). Rolling over, the hump shifts and the head turns away; on a
    /// hot night (level 2 up) the blanket is kicked down to the knees, a foot out.
    fn lie(&mut self, hot: bool, g: &Sg, berth: f32, breath: bool, roll: bool) {
        let yb = (g.y - berth).round(); let x = g.x.round(); let one = 1.0 / self.k as f32;
        let base = skin_of(g.kind, g.look.tint); let sk = flesh(base);
        let (hx0, hy0) = (x - 4.5, yb - 4.0);
        let sh = if roll { 2.0 } else { 0.0 };
        if g.pass == 0 {
            // the body under the blanket, then the head on the pillow
            self.ell(x + 2.0 + sh, yb - 2.2, 6.2, 2.3, &|_, ny, _, _, _| Some(if ny > 0.45 { sk[3] } else { sk[2] }));
            if hot { self.ell(x + 8.6 + sh, yb - 1.4, 1.3, 1.1, &|_, _, _, _, _| Some(mix(base, hx(0x4a3038), 0.55))); }
            // (its crown behind the head, leaning to the pillow's end, the other way while it rolls)
            let cs = if roll { 1.0 } else { -1.0 };
            self.lie_crown(g.kind, (hx0, hy0), cs, false);
            self.ell(hx0, hy0, 3.7, 3.4, &|nx, ny, d, _, _| Some(if d > 0.8 && nx + ny > 0.4 { sk[3] } else if nx + ny > 0.35 { sk[2] } else if nx + ny < -0.75 && d < 0.8 { sk[0] } else { sk[1] }));
            self.lie_crown(g.kind, (hx0, hy0), cs, true);
            for j in 0..3 { self.fra(hx0 + 2.5 + j as f32 * one, hy0 + 0.5, hx0 + 2.5 + (j + 1) as f32 * one, hy0 + 3.5, g.dye[[3, 2, 1][j as usize]], 1.0); }
            if !roll {
                // shut eyes, a small mouth that opens as it breathes out, a blush
                let ey = hy0 - 0.2;
                #[cfg(test)] SLEEPERS.with(|f| f.borrow_mut().push(((hx0 * self.k as f32) as i32, (ey * self.k as f32) as i32)));
                let eye = hx(0x1a1826);
                for ex in [hx0 - 2.0, hx0 + 0.5] { if self.k == 1 { self.fpx(ex.floor(), ey, eye); self.fpx(ex.floor() + 1.0, ey, eye); } else { self.fpx(ex, ey - 0.5, eye); self.fpx(ex + 0.5, ey, eye); self.fpx(ex + 1.0, ey - 0.5, eye); } }
                self.fpa(hx0 - 2.5, ey + 1.0, hx(0xf0808e), 0.5); self.fpa(hx0 + 1.5, ey + 1.0, hx(0xf0808e), 0.5);
                if self.k == 2 { self.fra(hx0 - 0.5, ey + 1.5, hx0 + 0.5, ey + if breath { 2.0 } else { 2.5 }, hx(0x8a3444), 0.9); }
            }
        }
        if g.pass == 1 {
            // the blanket: a rounded hump, 3 std px over the mattress, one more on the in-breath;
            // stripes across it
            let [c0, c1, c2, c3, c4] = g.dye; let top = 4.6 + if breath { 0.5 } else { 0.0 };
            let (b0, b1) = if hot { (x + 2.0 + sh, x + 8.0 + sh) } else { (x - 2.0 + sh, x + 8.5 + sh) };
            let (bc, brx) = ((b0 + b1) / 2.0, (b1 - b0) / 2.0); let k = self.k;
            self.ell(bc, yb - 0.01, brx, top, &|nx, ny, _, gx, _| (ny <= 0.0).then_some(if ny < -0.78 { c3 } else if nx > 0.75 { c1 } else if gx.div_euclid(k).rem_euclid(5) == 0 { c3 } else if ny > -0.2 && nx > 0.0 { mix(c1, c2, 0.4) } else { c2 }));
            // its turned-down edge at the shoulder
            if !hot { self.ell(b0 + 0.6, yb - 1.2, 0.9, 1.9, &|nx, _, _, _, _| Some(if nx < 0.2 { c4 } else { c3 })); }
            let _ = c0;
        }
        if g.pass == 2 { self.zzz(hx0 - 2.0, yb - 6.0, g.t); }
    }
    /// A sleeper's crown, so its kind shows lying down: the marigold's petals and leaves, the
    /// flytrap's toothed lips, the mushroom's spotted cap, the sundew's beaded hairs. `cs`: which
    /// way it leans (-1 the pillow's end); `front`: what lies over the head.
    fn lie_crown(&mut self, kind: Kind, (x, y): (f32, f32), cs: f32, front: bool) {
        let (leaf, leaf_hi) = (hx(0x3c7a2c), hx(0x8ccc58));
        // a point round the head: `deg` from straight up, leaning toward the crown's side
        let at = |deg: f32, rx: f32, ry: f32| { let a = deg.to_radians(); (x + cs * a.sin() * rx, y - a.cos() * ry) };
        match (kind, front) {
            (Kind::Marigold, false) => {
                for (j, deg) in [-62.0, -34.0, -6.0, 22.0, 50.0, 78.0, 106.0, 134.0].into_iter().enumerate() {
                    let (px, py) = at(deg, 3.9, 3.6); let c = if j % 2 == 0 { hx(0xf08c50) } else { hx(0xd8663a) };
                    self.ell(px, py, 1.5, 1.4, &|nx, ny, _, _, _| Some(if nx + ny < -0.4 { hx(0xffc08a) } else if nx + ny > 0.8 { hx(0xa8432e) } else { c }));
                }
            }
            (Kind::Marigold, true) => {
                for deg in [34.0, 74.0] { let (px, py) = at(deg, 5.6, 5.2); let (qx, qy) = at(deg + 8.0, 6.6, 6.2); self.ell(px, py, 1.5, 1.0, &|nx, ny, _, _, _| Some(if nx + ny < 0.1 { leaf_hi } else { leaf })); self.fpx(qx, qy, leaf_hi); }
            }
            (Kind::Flytrap, false) => {
                for (deg, c) in [(8.0, hx(0xec7688)), (52.0, hx(0xffacb0))] { let (px, py) = at(deg, 3.4, 3.5); self.ell(px, py, 2.1, 1.9, &|_, ny, _, _, _| Some(if ny > 0.5 { leaf } else { c })); }
                for deg in [-12.0, 10.0, 32.0, 54.0, 76.0] { let (px, py) = at(deg, 5.4, 5.4); self.fpx(px, py, hx(0xeaf6cc)); }
            }
            (Kind::Mushroom, true) => {
                let (px, py) = at(38.0, 1.7, 1.8); let cap = hx(0x7468dc);
                self.ell(px, py, 4.6, 3.3, &|nx, ny, _, _, _| (ny * 0.9 + nx * cs * -0.5 < 0.12).then_some(if ny < -0.55 { mix(cap, WHITE, 0.35) } else if ny < -0.1 { mix(cap, WHITE, 0.1) } else { mix(cap, hx(0x2a1a70), 0.25) }));
                for (deg, r) in [(0.0, 3.2), (42.0, 3.4), (80.0, 3.6)] { let (px, py) = at(deg, r, r - 0.2); self.fpx(px, py, hx(0xf4f0ff)); self.fpx(px + 0.5, py, hx(0xf4f0ff)); }
            }
            (Kind::Sundew, true) => {
                for deg in [-30.0, 0.0, 30.0, 60.0, 90.0] {
                    for j in 0..3 { let (px, py) = at(deg, 3.4 + j as f32 * 0.7, 3.2 + j as f32 * 0.7); if j == 2 { self.dot(px, py, hx(0xf4a0b0)); } else { self.fpx(px, py, hx(0xd24e58)); } }
                }
            }
            _ => {}
        }
    }
    /// Zzz rising from a sleeper
    fn zzz(&mut self, x: f32, y: f32, t: f64) {
        for j in 0..2 { let u = ((t * 0.35) + j as f64 * 0.5).fract() as f32; let (zx, zy) = (x + u * 4.0, y - u * 7.0); let a = (1.0 - u) * 0.8;
            if self.k == 2 { for (ox, oy) in [(0, 0), (1, 0), (2, 0), (1, 1), (0, 2), (1, 2), (2, 2)] { self.fpa(zx + ox as f32 * 0.5, zy + oy as f32 * 0.5, DREAM, a); } }
            else { self.pa1(zx as i32, zy as i32, DREAM, a); } }
    }

    // ------------------------------------------------------------ quiet problems (never warm)
    /// Stalled (quiet five minutes): slumped at its station, its lids heavy, one foot tapping
    /// slowly, grey dots coming to nothing over it; every 10 s it starts awake for a moment. After
    /// ten minutes there is a cobweb on it, a small spider up and down its thread.
    fn do_stall(&mut self, cx: &Cx, g: &Sg, m: f32) {
        let (n, u) = lp(g.t, 10.0, g.seed, 110); let jerk = u < 0.04; let tap = (g.t * 0.9 + ah(g.seed, 111) as f64).fract() < 0.22;
        let slump = !(0.04..0.10).contains(&u);
        let mut pz = Pz { lid: if jerk { 0 } else { 4 }, dn: !jerk, up: jerk, mo: if jerk { 1 } else { 2 }, la: 114, ra: 66, tip: if n % 2 == 0 { 1 } else { -1 }, lean: if self.k == 2 && slump && !jerk { if n % 2 == 0 { 2 } else { -2 } } else { 0 }, fr: (0, if tap && !jerk { self.k as i8 } else { 0 }), wilt: m >= 10.0, ..STAND };
        // (it breathes as a sleeper does)
        pz.sq = if jerk { -1 } else { life(g.seed, g.t, self.k == 2, true).sq.max(1) };
        if g.lf.blink && !self.calm { pz.shut = true; }
        if g.seat == Seat::Stool || g.seat == Seat::Chair { pz.sit = true; }
        let dy = match g.seat { Seat::Stool => -5.0, Seat::Chair => -3.0, _ => 0.0 }; let one = 1.0 / self.k as f32;
        self.put(g, pz, 0.0, dy);
        if g.pass == 2 && !jerk { for j in 0..3 { let v = ((g.t * 0.5 + ah(g.seed, 112) as f64).fract() * 4.5 - j as f64) as f32; if v > 0.0 { let a = v.min(1.0) * (3.6 - v).clamp(0.0, 1.0); self.fra(g.x + 5.0 + j as f32 * 2.0, g.y + dy - 14.0, g.x + 6.0 + j as f32 * 2.0, g.y + dy - 13.0, hx(0xa8a4b4), 0.85 * a); } } }
        if g.pass == 1 && m >= 10.0 {
            // the web, in the corner between its side and the floor, and the one who made it, on
            // a thread from its crown
            let (x, y, c) = (g.x + 5.0, g.y, hx(0xc4c8d8)); let r1 = 6.5f32;
            for j in 0..(7 * self.k) { for i in 0..(7 * self.k) { let (px, py) = ((i as f32 + 0.5) * one, (j as f32 + 0.5) * one); let (r, a) = (px.hypot(py), py.atan2(px).to_degrees());
                // (four spokes; three rings that sag between them)
                let off = (a / 30.0 - (a / 30.0).round()).abs(); let spoke = off * 30f32.to_radians() * r < one * 0.5; let sag = r * (1.0 + 0.5 * off); let ring = if self.k == 2 { &[2.2f32, 4.2, 6.2][..] } else { &[2.9, 5.9][..] }.iter().any(|q| (sag - q).abs() < one * 0.5); let spoke = spoke && self.k == 2 || self.k == 1 && i == j && i > 2;
                if r < r1 && (spoke || ring) { self.fpa(x + px, y - py, c, if ring { 0.75 } else { 0.5 }); } } }
            let top = y + dy - 11.5; let drop = 2.5 + 2.0 * (g.t * 0.5 + ah(g.seed, 113) as f64 * 6.0).sin() as f32; let (sx, sy) = (x + 2.0, top + drop); if self.k == 2 { self.thin((sx, top), (sx, sy), mix(c, INK, 0.25)); } else { let mut q = top; while q < sy { self.fpa(sx, q, c, 0.35); q += 1.0; } } self.fra(sx - 0.5, sy, sx + 0.5, sy + 1.0, hx(0x2a2634), 1.0); if self.k == 2 { for q in [-1.0f32, 0.5] { self.fpx(sx + q, sy, hx(0x5a5468)); self.fpx(sx + q, sy + 1.0, hx(0x5a5468)); } }
        }
        let _ = cx;
    }
    /// Rate limited: its cup is empty. It turns it over: one drop. It looks in, looks at you, and
    /// waits, a foot tapping (6 s).
    fn do_limit(&mut self, cx: &Cx, g: &Sg) {
        let (_, u) = lp(g.t, 6.0, g.seed, 120); let w = u * 6.0; let one = 1.0 / self.k as f32;
        let tip = keys(w, &[(0.6, 0.0), (1.1, 1.0), (2.3, 1.0), (2.7, 0.0)]); let peer = (2.9..4.0).contains(&w);
        let mut pz = Pz { la: 126, ra: if tip > 0.5 { -12 } else if peer { 138 } else { 24 }, gaze: if tip > 0.3 { 1 } else { 0 }, dn: peer || tip > 0.5, lid: if w > 4.0 { 4 } else { 0 }, mo: 2, lean: if self.k == 2 && (tip > 0.5 || peer) { 1 } else { 0 }, wilt: true, fr: (0, if w > 4.2 && (w * 2.4).fract() < 0.4 { self.k as i8 } else { 0 }), ..STAND };
        pz = self.alive(g, pz, true, 0, false);
        let (d, rh, _) = self.put(g, pz, -1.0, 0.0);
        if g.pass == 1 {
            let (x, y) = if peer { (g.x + 1.0, self.chin(g, &d, 0.0) + 3.0) } else { (rh.0 + 1.0, rh.1 + 1.0) }; let (p, s) = (hx(0xe4ecf4), hx(0x8a98b4));
            if self.k == 1 { self.hollow_cup(x.floor() as i32 - 1, y.floor() as i32, &g.dye, tip > 0.5); }
            else if tip > 0.5 { self.fra(x - 1.0, y - 2.0, x + 1.0, y - 1.0, g.dye[3], 1.0); self.fra(x - 1.5, y - 1.0, x + 1.5, y + 0.5, p, 1.0); self.fra(x + 1.5 - one, y - 1.0, x + 1.5, y + 0.5, s, 1.0); self.fra(x - 1.0, y + 0.5 - one, x + 1.0, y + 0.5, hx(0x3a3a50), 1.0); }
            else { self.fra(x - 1.5, y - 2.5, x + 1.5, y - 1.0, p, 1.0); self.fra(x - 1.0, y - 1.0, x + 1.0, y, g.dye[3], 1.0); self.fra(x + 1.5 - one, y - 2.5, x + 1.5, y - 1.0, s, 1.0); self.fra(x - 1.0, y - 2.5, x + 1.0, y - 2.5 + one, hx(0x3a3a50), 1.0); }
        }
        if g.pass == 2 && (1.5..2.3).contains(&w) { let v = (w - 1.5) / 0.8; let y0 = rh.1 + 1.5; let y = y0 + (g.y - y0) * v * v; self.fpa(rh.0 + 1.0, y, hx(0xa8d8f8), 1.0); self.fpa(rh.0 + 1.0, y + one, hx(0xd8f0ff), 1.0); }
        let _ = cx;
    }
    /// The empty cup in standard mode, its left edge at `x` and its foot on `y`: two walls with
    /// nothing between them, a band of its project's colour under that; turned over when `over`.
    fn hollow_cup(&mut self, x: i32, y: i32, dye: &[Rgb; 5], over: bool) {
        let (p, s, hole) = (hx(0xe4ecf4), hx(0x8a98b4), hx(0x3a3a50));
        for (j, row) in [[p, hole, hole, s], [p, p, p, s], [dye[2], dye[3], dye[3], dye[1]]].iter().enumerate() {
            let ry = if over { y - 1 - j as i32 } else { y - 3 + j as i32 };
            for (i, c) in row.iter().enumerate() { if j < 2 || i == 1 || i == 2 { self.p1(x + i as i32, ry, *c); } }
        }
    }
    /// Compacting: a sheaf of loose papers into one small book. It gathers them, leans on them
    /// with all its weight, again, again, each time they give a little; it snaps shut, and it holds
    /// the book up (4.5 s).
    fn do_compact(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.t, 4.5, g.seed, 130); let w = u * 4.5; let one = 1.0 / self.k as f32;
        // three heaves, then shut
        let heave = (w < 3.0).then(|| (w.fract(), w as i32)); let press = heave.is_some_and(|h| (0.45..0.8).contains(&h.0)); let show = w >= 3.2;
        let thick = keys(w, &[(0.0, 5.0), (0.45, 5.0), (0.6, 3.6), (0.85, 4.2), (1.45, 4.2), (1.6, 2.8), (1.85, 3.3), (2.45, 3.3), (2.6, 1.6)]);
        let mut pz = if show { let hop = keys(w, &[(3.2, 0.0), (3.4, 1.0), (4.2, 1.0), (4.5, 0.0)]) > 0.4; Pz { la: 246, ra: -66, lid: if hop { 3 } else { 0 }, mo: 3, sq: if hop { -1 } else { 0 }, ..STAND } } else { Pz { la: if press { 42 } else { 12 }, ra: if press { 138 } else { 168 }, dn: true, lid: if press { 2 } else { 1 }, mo: 2, sq: if press { 2 } else { -1 }, lean: if self.k == 2 && press { if heave.is_some_and(|h| h.1 % 2 == 0) { 1 } else { -1 } } else { 0 }, tip: if press { 1 } else { 0 }, ..STAND } };
        pz = self.alive(g, pz, !press, 0, false);
        let (d, rh, lh) = self.put(g, pz, 0.0, 0.0); let chin = self.chin(g, &d, 0.0);
        let cover = [hx(0x7a3a6a), hx(0x3a5a8a), hx(0x3a6a5a)][(n.rem_euclid(3)) as usize];
        if g.pass == 1 {
            if show { let (x, y) = ((rh.0 + lh.0) / 2.0, (rh.1 + lh.1) / 2.0 - 6.0); for s in [&lh, &rh] { self.thin((s.0, s.1), (x + (s.0 - x).signum() * 2.5, y + 1.5), PAPER_SH); }
                self.fra(x - 3.0, y - 1.0, x + 3.0, y + 2.5, cover, 1.0); self.fra(x - 3.0, y + 1.5, x + 3.0, y + 2.0, PAPER, 1.0); self.fra(x - 3.0, y - 1.0, x - 2.5, y + 2.5, mix(cover, WHITE, 0.35), 1.0); self.fra(x - 1.0, y, x + 1.5, y + one, mix(cover, WHITE, 0.6), 1.0); }
            else { let y1 = g.y - 0.5; let y0 = (y1 - thick).max(chin + one); self.fra(g.x - 4.0, y1 - 1.0, g.x + 4.0, y1, cover, 1.0);
                // the papers between the boards, some sticking out
                let rows = ((y1 - 1.0 - y0) / one) as i32; for j in 0..rows { let y = y0 + j as f32 * one; let h = ah(g.seed, j as i64 + n * 9); let out = (thick - 1.6) * 0.5; self.fra(g.x - 3.5 - out * h, y, g.x + 3.5 + out * ah(g.seed, j as i64 + 40 + n * 9), y + one, if j % 2 == 0 { PAPER } else { PAPER_SH }, 1.0); }
                self.fra(g.x - 4.0, y0 - one, g.x + 4.0, y0 - one + 1.0, mix(cover, WHITE, 0.12), 1.0); }
        }
        // a puff as each heave lands
        if g.pass == 2 && let Some((h, _)) = heave && (0.5..0.95).contains(&h) { let v = (h - 0.5) / 0.45; for s in [-1.0f32, 1.0] { for j in 0..2 { self.fpa(g.x + s * (5.0 + 3.0 * v + j as f32), g.y - 2.0 - v * 2.0 - j as f32, hx(0xd8dce8), 0.6 * (1.0 - v)); } } }
        let _ = cx;
    }
}

/// How high a bunk's berth is over the floor, where its sleeper's feet are (std px).
fn berth(upper: bool) -> f32 { if upper { 15.0 } else { 4.0 } }
/// How far over its feet (std px) a parked agent is drawn, and how far it has lain down
/// (0 upright, 1 lying): what `do_nap` does with its berth, `do_write` with its stool, `do_read`
/// and `do_think` with the armchair, eased as they ease it.
fn lift_of(seat: Seat, lp: Loop, grip: f32) -> (f32, f32) {
    match (seat, lp) {
        (Seat::Bunk(upper), Loop::Nap) => { let u = grip.min(1.0); (berth(upper) * u, u) }
        (Seat::Stool, Loop::Write) => (5.0 * (grip * 2.0).min(1.0), 0.0),
        (Seat::Chair, Loop::Read | Loop::Think) => (3.0 * (grip * 2.0).min(1.0), 0.0),
        _ => (0.0, 0.0),
    }
}

/// What an agent does where it is parked.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Loop { Wait, Scope, Wire, Read, Think, Write, Hammer, Conduct, Stoke, Crank, Shelf, Ponder, Press, Typeset, Hang, Tinker, Sort, File, Fetch, Gauge, Nap, Rest, None }
/// At work the furniture says what it does (one action per station) when the work is the room's
/// own; where it is not (a merged room of the smaller layout, an overflow) the activity says.
fn loop_of(seat: Seat, act: Act, ac: Ac) -> Loop {
    match act {
        Act::Wait => Loop::Wait,
        Act::Nap => Loop::Nap,
        Act::Empty => Loop::None,
        Act::Work => {
            let own = seat.home().is_some_and(|h| h == room_of(Act::Work, ac));
            match (seat, ac) {
                (Seat::Scope, _) if own => Loop::Scope,
                (Seat::Wire, _) if own => Loop::Wire,
                (Seat::Chair, Ac::Think) | (Seat::Board, _) if own => Loop::Think,
                (Seat::Chair | Seat::Lectern, _) if own => Loop::Read,
                (Seat::Floor, _) if own => Loop::Ponder,
                (Seat::Shelf, _) if own => Loop::Shelf,
                (Seat::Stool, _) if own => Loop::Write,
                (Seat::PressBar, _) if own => Loop::Press,
                (Seat::Case, _) if own => Loop::Typeset,
                (Seat::Line, _) if own => Loop::Hang,
                (Seat::Anvil, _) if own => Loop::Hammer,
                (Seat::Bench, _) if own => Loop::Tinker,
                (Seat::Crate, _) if own => Loop::Sort,
                (Seat::Vice, _) if own => Loop::File,
                (Seat::Ladder, _) if own => Loop::Fetch,
                (Seat::Table, _) if own => Loop::Conduct,
                (Seat::Stoke, _) if own => Loop::Stoke,
                (Seat::Gauge, _) if own => Loop::Gauge,
                (_, Ac::Web) => Loop::Wire,
                (_, Ac::Read) => Loop::Read,
                (_, Ac::Think) => Loop::Think,
                (_, Ac::Write) => Loop::Write,
                // (no firebox here to feed)
                (_, Ac::Run) => Loop::Crank,
                (_, Ac::Deleg) => Loop::Conduct,
                // (away from the anvil, work in the hands: a hammer would swing into a neighbour)
                _ => Loop::Tinker,
            }
        }
        _ => Loop::Rest,
    }
}
/// How far the press's operator has pulled its bar, 0 (up) to 1 (down), on its own 2.4 s loop:
/// down, held, back up, a rest (the platen follows it).
fn press_pull(seed: u32, spot: usize, t: f64) -> f32 {
    let (_, u) = lp(t, jper(2.4, seed, spot, 56), seed, 56);
    if u < 0.3 { sstep(u / 0.3) } else if u < 0.5 { 1.0 } else if u < 0.8 { 1.0 - sstep((u - 0.5) / 0.3) } else { 0.0 }
}
/// the press over the operator at `x`: where its bar pivots (std px)
fn press_pivot(q: &Rm4, x: f32) -> (f32, f32) { (x + 10.5, (q.ceil + 8) as f32) }
/// the hive's map table: its middle and its top (std px), between the pair on the dais
fn map_table(q: &Rm4) -> (i32, i32) {
    let back: Vec<i32> = q.spots.iter().enumerate().filter(|(i, _)| q.rise(*i) > 0).map(|(_, p)| p.0).collect();
    (if back.is_empty() { (q.x0 + q.x1) / 2 } else { back.iter().sum::<i32>() / back.len() as i32 }, q.fy - 7)
}
/// how often a capsule comes down the wire (s): every 8 s on a quiet line, 3 on a busy one
fn wire_per(net_in: f32) -> f64 { 8.0 - 5.0 * ((net_in.ln_1p() / 3.0).clamp(0.0, 1.0)) as f64 }
/// when in loop `n` the capsule comes (s from the loop's start)
fn wire_at(seed: u32, n: i64, per: f64) -> f64 { 0.6 + ah(seed, n + 21) as f64 * (per - 3.4).max(0.1) }
/// the periscope's pan for its operator: -1 left, 0, 1 right (4 s)
fn scope_pan(seed: u32, t: f64) -> i32 { let (_, u) = lp(t, 4.0, seed, 15); match (u * 8.0) as i32 { 0 | 7 => 0, 1..=3 => -1, _ => 1 } }
/// a juggled ball, `u` round its loop: (x, y) from the hands' middle, up is negative
fn ball(u: f32) -> (f32, f32) { let u = u.rem_euclid(1.0); if u < 0.5 { let v = u * 2.0; (-3.0 + 6.0 * v, -6.0 * (1.0 - (2.0 * v - 1.0).powi(2))) } else { let v = (u - 0.5) * 2.0; (3.0 - 6.0 * v, 1.0 - 2.0 * (1.0 - (2.0 * v - 1.0).powi(2))) } }
/// how many bees an agent has out: one per helper (two when the provider does not say)
fn bees_of(ag: &Ag) -> usize { if ag.s.sub > 0 { (ag.s.sub as usize).min(3) } else { 2 } }
/// the hive's door (std px), or the room's top right without a hive
fn hive_at(rw: &Rw) -> (f32, f32) { rw.room(R::Meet).map_or_else(|| rw.room(R::Shop).map_or((0.0, 0.0), |q| ((q.x1 - 10) as f32, (q.ceil + 8) as f32)), |h| ((h.x1 - 14) as f32, (h.fy - 8) as f32)) }
/// bee `j` of `n` flying a figure-eight between the hive and its agent's head (period 3.5 s)
fn bee_at(g: &Sg, j: usize, n: usize, hive: (f32, f32), t: f64) -> (f32, f32) {
    let p = ((t / 3.5) + j as f64 / n as f64 + ah(g.seed, 140) as f64).fract() as f32;
    // (they turn over its head, never across its face)
    let (ax, ay) = (g.x + 2.0, g.y - 20.0); let m = (1.0 - (p * std::f32::consts::TAU).cos()) * 0.5;
    // (up out of the hive first, then across over the heads)
    let my = 1.0 - (1.0 - m).powi(4);
    (hive.0 + (ax - hive.0) * m, hive.1 + (ay - hive.1) * my + (p * std::f32::consts::TAU * 2.0).sin() * 2.0 * my)
}

#[cfg(test)]
thread_local! { static FACES: std::cell::RefCell<Vec<(i32, i32)>> = const { std::cell::RefCell::new(vec![]) }; }
/// Where the parked agents' eyes were drawn since the last call (canvas px), and forgets them.
#[cfg(test)]
pub(crate) fn faces_drawn() -> Vec<(i32, i32)> { FACES.with(|f| std::mem::take(&mut *f.borrow_mut())) }
#[cfg(test)]
thread_local! { static SLEEPERS: std::cell::RefCell<Vec<(i32, i32)>> = const { std::cell::RefCell::new(vec![]) }; }
/// The same for those lying in their bunks (their blankets come up to their chins).
#[cfg(test)]
pub(crate) fn sleepers_drawn() -> Vec<(i32, i32)> { SLEEPERS.with(|f| std::mem::take(&mut *f.borrow_mut())) }

#[cfg(test)]
mod loop_tests {
    use super::*;
    const ACS: [Ac; 7] = [Ac::None, Ac::Think, Ac::Read, Ac::Write, Ac::Run, Ac::Web, Ac::Deleg];

    /// Each work room of the full layout has loops of its own (what its stations are for): no
    /// two rooms share one, each has two at least but the hive (its pair on the dais point, in
    /// the same loop); the study reads and thinks. In the smaller one's merged rooms what an agent
    /// does follows its activity where the furniture is another room's.
    #[test]
    fn rooms_have_their_own_loops() {
        let rw = rw_full(56);
        let own = |r: R| -> &[Ac] { match r { R::Web => &[Ac::Web], R::Study => &[Ac::Read, Ac::Think], R::Press => &[Ac::Write], R::Shop => &[Ac::None], R::Meet => &[Ac::Deleg], R::Engine => &[Ac::Run], _ => &[] } };
        let mut seen: Vec<(R, std::collections::HashSet<Loop>)> = vec![];
        for q in &rw.rooms {
            match q.r {
                R::Front => assert!(q.kinds.iter().all(|k| loop_of(*k, Act::Wait, Ac::None) == Loop::Wait)),
                R::Lounge => assert!(q.kinds.iter().all(|k| loop_of(*k, Act::Juggle, Ac::None) == Loop::Rest)),
                R::Dorm => assert!(q.kinds.iter().all(|k| loop_of(*k, Act::Nap, Ac::None) == Loop::Nap && matches!(k, Seat::Bunk(_)))),
                r => {
                    let ls: std::collections::HashSet<Loop> = q.kinds.iter().flat_map(|k| own(r).iter().map(move |ac| loop_of(*k, Act::Work, *ac))).collect();
                    assert!(ls.len() >= if r == R::Meet { 1 } else { 2 }, "{r:?}: only {ls:?}");
                    if let Some(o) = seen.iter().find(|o| !o.1.is_disjoint(&ls)) { panic!("{r:?} shares {:?} with {:?}", ls.intersection(&o.1).collect::<Vec<_>>(), o.0); }
                    if r == R::Study { assert!(ls.contains(&Loop::Read) && ls.contains(&Loop::Think), "the study reads and thinks"); }
                    seen.push((r, ls));
                }
            }
        }
        assert_eq!(seen.len(), 6);
        // merged rooms: the study's armchair, for one who browses or delegates there, is the
        // wire or the baton; for one who reads or thinks, the chair's own
        let rw = rw_mid(48);
        let st = rw.room(R::Study).unwrap();
        let chair = st.kinds.iter().position(|k| *k == Seat::Chair).expect("the merged study has an armchair");
        for (ac, l) in [(Ac::Web, Loop::Wire), (Ac::Deleg, Loop::Conduct), (Ac::Read, Loop::Read), (Ac::Think, Loop::Think)] { assert_eq!(loop_of(st.kinds[chair], Act::Work, ac), l, "{ac:?}"); }
        for q in &rw.rooms { if matches!(q.r, R::Study | R::Shop) {
            let ls: std::collections::HashSet<Loop> = q.kinds.iter().flat_map(|k| ACS.iter().map(move |ac| loop_of(*k, Act::Work, *ac))).collect();
            assert!(ls.len() >= 4, "{:?}: {ls:?}", q.r); } }
    }

    /// No room is a lineup: every room but the porch (its rows are its order) and the dorm (its
    /// bunks) puts its seats at two heights at least, at most three feet at one height, a body's
    /// width apart there, and two of them face each other; no seat is on a wall or a shaft (the
    /// porch's line up the hatch ladder aside). Both layouts.
    #[test]
    fn no_room_is_a_lineup() {
        for rw in [rw_full(56), rw_mid(48)] {
            for q in &rw.rooms {
                let n = q.spots.len();
                for i in 0..n {
                    let x = q.spots[i].0;
                    if q.kinds[i] == Seat::Hall { continue; }
                    assert!(x >= q.x0 + 8 && x <= q.x1 - 8, "{:?} {:?}: seat {i} at x {x} is on a wall ({}..{})", rw.z, q.r, q.x0, q.x1);
                    for sh in rw.shafts.iter().filter(|sh| sh.top < q.fy && sh.bot >= q.fy) { assert!((x - sh.x).abs() >= 7, "{:?} {:?}: seat {i} at x {x} is on the shaft at {}", rw.z, q.r, sh.x); }
                }
                if matches!(q.r, R::Front | R::Dorm) || n < 2 { continue; }
                let rises: std::collections::BTreeSet<i32> = (0..n).map(|i| q.rise(i)).collect();
                assert!(rises.len() >= 2, "{:?} {:?}: every seat at one height", rw.z, q.r);
                for &r in &rises {
                    let mut xs: Vec<i32> = (0..n).filter(|&i| q.rise(i) == r).map(|i| q.spots[i].0).collect();
                    xs.sort();
                    assert!(xs.len() <= 3, "{:?} {:?}: {} feet at rise {r}", rw.z, q.r, xs.len());
                    assert!(xs.windows(2).all(|w| w[1] - w[0] >= 12), "{:?} {:?}: at rise {r} seats {xs:?} closer than a body", rw.z, q.r);
                }
                let facing = (0..n).any(|i| (0..n).any(|j| q.spots[i].0 < q.spots[j].0 && q.face[i] > 0 && q.face[j] < 0));
                assert!(facing, "{:?} {:?}: nobody faces anybody ({:?})", rw.z, q.r, q.face);
            }
        }
    }

    /// Neighbours do not keep time together: the same loop at two seats runs at periods apart
    /// by more than a step's slack, so no two drift into lock-step.
    #[test]
    fn loops_do_not_lock_step() {
        let seeds = [seed_of("demo-lab-a1"), seed_of("web-app-b2"), seed_of("demo-lab-c3"), seed_of("web-app-d4")];
        for base in [1.4, 2.0, 3.0, 7.5] {
            for &s1 in &seeds { for &s2 in &seeds { for a in 0..6usize { for b in 0..6usize {
                if a == b { continue; }
                let (p, q) = (jper(base, s1, a, 10), jper(base, s2, b, 10));
                assert!((p - q).abs() / base >= 0.014, "base {base}: seats {a} and {b} at {p:.3} and {q:.3}");
            } } } }
        }
    }

    /// A raised arm shows: beside the head, outside the face, it changes the silhouette (it was
    /// drawn behind the body, where no pose read).
    #[test]
    fn arms_show() {
        for (k, need) in [(2, 6), (1, 2)] {
            for kind in [Kind::Marigold, Kind::Flytrap, Kind::Mushroom, Kind::Sundew] {
                let a = doll(kind, STAND, Look::default(), k);
                let b = doll(kind, Pz { ra: -90, ..STAND }, Look::default(), k);
                let m = |p: &Doll| p.px.iter().filter(|q| q.3 & 3 != 2).map(|q| ((q.0 as i16, q.1 as i16), q.2)).collect::<std::collections::HashMap<_, _>>();
                let (ma, mb) = (m(&a), m(&b));
                // the body's centre and the face window (sprite px)
                let (_, ry0, off) = body_px(k); let cy = -off - ry0; let fw: i16 = if k == 2 { 6 } else { 3 };
                let diff = mb.keys().chain(ma.keys()).filter(|p| (p.1 as f32) < cy - 2.0 && p.0.abs() > fw && ma.get(p) != mb.get(p)).collect::<std::collections::HashSet<_>>().len();
                assert!(diff >= need, "k={k} {kind:?}: a raised arm changes only {diff} px");
                // the hand is up beside the head
                assert!((b.hand.1 as f32) < cy - 2.0 && b.hand.0 > fw as i32, "k={k} {kind:?}: the hand at {:?}", b.hand);
            }
        }
    }

    /// Walking is a toddle: the arms stay close (they never reach past the standing ones) and
    /// barely swing, and the hands stay under the face.
    #[test]
    fn walking_keeps_its_arms_in() {
        for k in [2, 1] { for kind in [Kind::Marigold, Kind::Flytrap, Kind::Mushroom, Kind::Sundew] { for d in [-1, 1] {
            let still = doll(kind, STAND, Look::default(), k);
            let at: Vec<_> = (0..8).map(|f| { let a = doll(kind, Pz { sq: 0, lean: 0, ..going(Ek::Walk, d, f as f32 / 8.0, k == 2) }, Look::default(), k); (a.hand, a.lhand, a.eye) }).collect();
            for (r, l, eye) in &at {
                assert!(r.0 <= still.hand.0 && l.0 >= still.lhand.0, "k={k} {kind:?}: a hand reaches out ({r:?}, {l:?})");
                assert!(r.1 > eye.1 && l.1 > eye.1, "k={k} {kind:?}: a hand by the face");
            }
            for h in [|a: &((i32, i32), (i32, i32), (i32, i32))| a.0, |a: &((i32, i32), (i32, i32), (i32, i32))| a.1] {
                let xs = at.iter().map(h); let (lo, hi) = xs.fold((i32::MAX, i32::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
                assert!(hi - lo <= k, "k={k} {kind:?}: the hands swing {} px", hi - lo);
            }
        } } }
    }

    /// Poses to look at (ignored): `WORKS_OUT=dir cargo test --release pose_sheet -- --ignored`
    /// writes every loop's poses for each kind, HD and standard, 4× up.
    #[test]
    #[ignore]
    fn pose_sheet() {
        let Ok(dir) = std::env::var("WORKS_OUT") else { return };
        let poses: Vec<Pz> = vec![STAND, Pz { ra: -80, ..STAND }, Pz { ra: -100, la: 120, ..STAND }, Pz { la: 220, ra: -40, ..STAND }, Pz { la: 200, ra: -20, ..STAND },
            Pz { ra: -110, ..STAND }, Pz { ra: 20, ..STAND }, Pz { la: -90, ra: -90, shut: true, mo: 1, ..STAND }, Pz { la: 30, ra: 150, ..STAND }, Pz { la: 42, ra: 138, ..STAND },
            Pz { la: 140, ra: 150, ..STAND }, Pz { la: 20, ra: -10, ..STAND }, Pz { sit: true, ..STAND }, Pz { la: 60, ra: 120, ..STAND }, going(Ek::Walk, 1, 0.0, true), going(Ek::Walk, 1, 0.25, true), going(Ek::Walk, 1, 0.5, true), going(Ek::Walk, -1, 0.75, true), going(Ek::Climb, 0, 0.0, true), going(Ek::Climb, 0, 0.5, true)];
        for k in [2, 1] {
            let (cw, ch) = (24 * k, 30 * k);
            let mut cv = Canvas::new(cw * poses.len() as i32, ch * 4);
            cv.px.iter_mut().for_each(|p| *p = [60.0, 52.0, 44.0]);
            for (j, kind) in [Kind::Marigold, Kind::Flytrap, Kind::Mushroom, Kind::Sundew].iter().enumerate() {
                for (i, pz) in poses.iter().enumerate() { doll(*kind, *pz, look_by(i as u32 * 7 + j as u32), k).blit(&mut cv, cw * i as i32 + cw / 2, ch * (j as i32 + 1) - 2 * k, 1.0, &dye(crate::ui::works::hues::pair((i + j) as u8)), &Glim::PLAIN); }
            }
            let up = 4;
            let mut rgb = vec![];
            for y in 0..cv.h * up { for x in 0..cv.w * up { let c = cv.px[((y / up) * cv.w + x / up) as usize]; rgb.extend(c.map(|v| v.clamp(0.0, 255.0) as u8)); } }
            crate::render::write_png(&format!("{dir}/poses-{}.png", if k == 2 { "hd" } else { "sd" }), (cv.w * up) as usize, (cv.h * up) as usize, &rgb).unwrap();
        }
    }

    /// an act to look at: its name, the seat, what is done there, what is wrong, how hard at it, how
    /// long it has waited (s)
    type Row = (&'static str, Seat, Act, Ac, Prob, f32, f64);
    fn act_rows() -> Vec<Row> {
        let w = |n, seat, ac, vig| -> Row { (n, seat, Act::Work, ac, Prob::No, vig, 0.0) }; let wait = |n, ask: bool, age| -> Row { (n, Seat::Stand, Act::Wait, if ask { Ac::Run } else { Ac::None }, Prob::No, 0.5, age) }; let prob = |n, p| -> Row { (n, Seat::Stand, Act::Work, Ac::Write, p, 0.5, 0.0) };
        vec![w("write-fast", Seat::Stool, Ac::Write, 1.0), w("write-slow", Seat::Stool, Ac::Write, 0.1), w("write-stand", Seat::Stand, Ac::Write, 0.6), w("hammer", Seat::Anvil, Ac::None, 0.8), w("stoke", Seat::Stoke, Ac::Run, 0.8), w("crank", Seat::Stand, Ac::Run, 0.8), w("read", Seat::Chair, Ac::Read, 0.5), w("think", Seat::Chair, Ac::Think, 0.5), w("conduct", Seat::Table, Ac::Deleg, 0.5), w("wire", Seat::Wire, Ac::Web, 0.5), w("scope", Seat::Scope, Ac::Web, 0.5), w("tinker", Seat::Bench, Ac::None, 0.5), w("file", Seat::Vice, Ac::None, 0.5),
            wait("ask-new", true, 5.0), wait("turn-new", false, 5.0), wait("turn-6m", false, 400.0), wait("turn-14m", false, 850.0), wait("ask-14m", true, 850.0),
            prob("stall", Prob::Stall(6.0)), prob("stall-long", Prob::Stall(14.0)), prob("limit", Prob::Limit("14:05")), prob("compact", Prob::Compact), ("walk", Seat::Stand, Act::Work, Ac::Write, Prob::No, 0.5, 1.0), ("hello", Seat::Stand, Act::Work, Ac::Write, Prob::No, 0.5, 2.0), ("cheer", Seat::Stand, Act::Wait, Ac::None, Prob::No, 0.5, 3.0), ("bye", Seat::Stand, Act::Empty, Ac::None, Prob::No, 0.5, 4.0)]
    }
    /// Act `r` (the `j`th), `el` seconds in, on a plain stage 34 std px square: its sprite, and
    /// (`props`) what it handles and what glows.
    fn act_frame(r: &Row, j: usize, el: f64, k: i32, props: bool) -> Canvas {
        let c = rw_cast("busy", Sz4::Full); let mut rw = rw_full(43); let sim = Sim::new(rw.world(), c.who.clone()); rw.crust = 0;
        let t = 100.0 + el; let mut s = Sc::new(34, 10, k, false, t); s.cv.px.iter_mut().for_each(|p| *p = GROUND);
        s.r(0, 30, 34, 40, WOOD[1]); s.r(0, 30, 34, 31, WOOD[2]);
        let id = j % c.ags.len(); let mut ags: Vec<Ag> = c.ags.clone(); ags[id].prob = r.4; ags[id].wk = if matches!(r.3, Ac::Run) { Wk::Ask } else { Wk::Turn }; ags[id].hue = crate::ui::works::hues::pair(j as u8); ags[id].wt = if r.2 == Act::Wait { 100.0 - r.6 } else { f64::NAN };
        let moving = matches!(r.0, "walk" | "hello" | "cheer" | "bye");
        let mut ats: Vec<At> = (0..ags.len()).map(|i| sim.at(i, t)).collect(); for a in &mut ats { a.x += 4000.0; }
        let a = &mut ats[id]; (a.x, a.y, a.act, a.dact, a.ac, a.dac, a.grip, a.since) = (17.0, 30.0, r.2, r.2, r.3, r.3, 1.0, el + if r.0 == "bye" { 0.0 } else { 9.0 });
        (a.st, a.k, a.dir) = if moving { (St::Walk, Ek::Walk, 1) } else { (St::Parked, Ek::Walk, 0) }; if moving { a.x = 8.0 + (el * 62.0).rem_euclid(20.0) as f32; } if r.2 == Act::Wait { a.room = R::Front; }
        let moods: Vec<Mood> = (0..ags.len()).map(|q| if q != id { Mood { beat: t, ..Mood::PLAIN } } else { Mood { vig: r.5, beat: 100.0 + el * (0.5 + 1.1 * r.5 as f64), done: if r.0 == "cheer" { el as f32 } else { 99.0 }, done_at: (17.0, 30.0), hello: if r.0 == "hello" { el as f32 } else { 99.0 }, bag: if matches!(r.0, "hello" | "bye") { 1.0 } else { 0.0 } } }).collect();
        let cx = Cx { t0: 0.0, rw: &rw, sim: &sim, ags: &ags, ats: &ats, m: &c.m, t, ask: 0, turn: 0, oldest: 0.0, subs: 0, chalk: (0, 0, 0.0), duos: &[], mood: &moods };
        for pass in 0..if props { 3 } else { 1 } { if moving { s.rw_agent(&cx, id, pass); } else { let seed = seed_of(ags[id].s.id); let g = Sg { i: id, kind: KINDS[[0, 0, 1, 2][j % 4]], look: look_by(seed), dye: dye(ags[id].hue), glim: Glim::PLAIN, x: 17.0, y: 30.0, t, b: moods[id].beat, vig: r.5, seed, lf: life(seed, t, k == 2, false), meet: 0, low: false, alpha: 1.0, grip: 1.0, seat: r.1, spot: 0, rise: 0, face: 0, pass, hot: false }; s.rw_parked(&cx, &g); } }
        s.cv
    }
    /// The acting, a row for each act and a column for each moment (ignored):
    /// `WORKS_OUT=dir [WORKS_STEP=s] [WORKS_ACTS=part] cargo test --release acts_sheet -- --ignored`.
    #[test]
    #[ignore]
    fn acts_sheet() {
        let Ok(dir) = std::env::var("WORKS_OUT") else { return };
        let env = |k: &str| std::env::var(k).ok(); let step: f64 = env("WORKS_STEP").and_then(|v| v.parse().ok()).unwrap_or(0.125); let part = env("WORKS_ACTS").unwrap_or_default();
        let rows: Vec<(usize, Row)> = act_rows().into_iter().enumerate().filter(|(_, r)| part.is_empty() || part.split(',').any(|p| r.0.starts_with(p))).collect(); let n = 12;
        for k in [2, 1] {
            let (cw, ch) = (34 * k, 34 * k); let mut sheet = Canvas::new(cw * n, ch * rows.len() as i32);
            for (y0, (j, r)) in rows.iter().enumerate() { for i in 0..n { let cv = act_frame(r, *j, i as f64 * step, k, true); for y in 0..ch { for x in 0..cw { sheet.set(cw * i + x, ch * y0 as i32 + y, cv.get(x, y)); } } } }
            let up = if k == 2 { 2 } else { 4 }; let mut rgb = vec![];
            for y in 0..sheet.h * up { for x in 0..sheet.w * up { rgb.extend(sheet.get(x / up, y / up).map(|v| v.clamp(0.0, 255.0) as u8)); } }
            crate::render::write_png(&format!("{dir}/acts-{}.png", if k == 2 { "hd" } else { "sd" }), (sheet.w * up) as usize, (sheet.h * up) as usize, &rgb).unwrap();
        }
    }
    /// Whatever the act (at work at each kind of station, waiting however long, stalled, limited,
    /// compacting), nothing it handles is over its face, at any moment of it (the walking carry nothing).
    #[test]
    fn no_act_hides_its_own_face() {
        let mut bad = vec![];
        for k in [2, 1] { for (j, r) in act_rows().iter().enumerate() { let mut worst = (0, 0.0); for i in 0..36 {
            let el = i as f64 * 0.17; faces_drawn(); let (bare, full) = (act_frame(r, j, el, k, false), act_frame(r, j, el, k, true)); let faces = faces_drawn();
            let Some(&(ex, ey)) = faces.first() else { assert!(matches!(r.0, "walk" | "hello" | "cheer" | "bye"), "{} draws nobody", r.0); continue };
            let same = (ey - k..ey + 4 * k).flat_map(|y| (ex - 4 * k..ex + 4 * k).map(move |x| (x, y))).filter(|&(x, y)| bare.get(x, y) == full.get(x, y)).count() as i32; let all = 5 * k * 8 * k;
            if same * 10 < all * 9 && all - same > worst.0 { worst = (all - same, el); }
        } if worst.0 > 0 { bad.push(format!("{} k={k} at {:.2} s: {} of {} px of its face are covered", r.0, worst.1, worst.0, 40 * k * k)); } } }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    const KINDS: [Kind; 4] = [Kind::Marigold, Kind::Flytrap, Kind::Mushroom, Kind::Sundew];

    /// The four kinds asleep in a row (rolled over or not), over a plain ground.
    fn sleepers(k: i32, roll: bool, hot: bool) -> Canvas {
        let mut s = Sc::new(40, 6, k, false, 30.0);
        s.cv.px.iter_mut().for_each(|p| *p = GROUND);
        for (j, kind) in KINDS.into_iter().enumerate() {
            let mut g = Sg { i: j, kind, look: Look::default(), dye: dye(NO_HUE), glim: Glim::PLAIN, x: 10.0 + 20.0 * j as f32, y: 20.0, t: 30.0, b: 30.0, vig: 0.5, seed: j as u32, lf: Life::default(), meet: 0, low: false, alpha: 1.0, grip: 1.0, seat: Seat::Stand, spot: 0, rise: 0, face: 0, pass: 0, hot };
            for pass in 0..2 { g.pass = pass; s.lie(hot, &g, 0.0, false, roll); }
        }
        s.cv
    }
    const GROUND: Rgb = [60.0, 52.0, 44.0];

    /// Lying down, each kind still shows its crown: no two sleepers' heads are alike.
    #[test]
    fn a_sleeper_keeps_its_kind() {
        for k in [2, 1] { for roll in [false, true] {
            let cv = sleepers(k, roll, false);
            let head = |j: i32| -> Vec<[u8; 3]> { (0..20 * k).flat_map(|y| (0..10 * k).map(move |x| (x, y))).map(|(x, y)| cv.px[(y * cv.w + x + 20 * k * j) as usize].map(|v| v as u8)).collect() };
            for a in 0..4 { for b in a + 1..4 {
                let n = head(a).iter().zip(&head(b)).filter(|(p, q)| (0..3).map(|c| (p[c] as i32 - q[c] as i32).abs()).sum::<i32>() > 90).count() as i32;
                assert!(n >= 12 * k * k, "k={k} roll={roll}: {:?} and {:?} asleep differ by {n} px", KINDS[a as usize], KINDS[b as usize]);
            } }
        } }
    }

    /// Sleepers to look at (ignored): `WORKS_OUT=dir cargo test --release sleeper_sheet -- --ignored`
    /// writes the four kinds lying down, rolled over and on a hot night, 8 device px to an HD px.
    #[test]
    #[ignore]
    fn sleeper_sheet() {
        let Ok(dir) = std::env::var("WORKS_OUT") else { return };
        for k in [2, 1] {
            let up = 16 / k; let mut rgb = vec![]; let (mut w, mut h) = (0, 0);
            for (roll, hot) in [(false, false), (true, false), (false, true)] {
                let cv = sleepers(k, roll, hot); w = cv.w * up; h += cv.h * up;
                for y in 0..cv.h * up { for x in 0..w { rgb.extend(cv.px[((y / up) * cv.w + x / up) as usize].map(|v| v.clamp(0.0, 255.0) as u8)); } }
            }
            crate::render::write_png(&format!("{dir}/sleepers-{}.png", if k == 2 { "hd" } else { "sd" }), w as usize, h as usize, &rgb).unwrap();
        }
    }

    /// The life layer: breath, blinks, the sprout and glances come round on every agent's own
    /// phase (from its id): two agents are never in step.
    #[test]
    fn life_is_on_each_agents_own_phase() {
        let ids = ["a1b2c3", "a1b2c4", "web-app-7", "demo-lab-2"];
        let tr = |id: &str| (0..160).map(|j| { let l = life(seed_of(id), 100.0 + j as f64 / 8.0, true, false); (l.sq, l.tip, l.blink, l.glance) }).collect::<Vec<_>>();
        for (i, a) in ids.iter().enumerate() {
            let ta = tr(a);
            assert!(ta.iter().any(|x| x.0 > 0) && ta.iter().any(|x| x.2) && ta.iter().any(|x| x.1 != 0), "{a}: breathes, blinks, sways");
            assert!(ta.windows(2).filter(|w| w[0] != w[1]).count() >= 20, "{a}: changes often");
            for b in &ids[i + 1..] { assert_ne!(ta, tr(b), "{a} and {b} in step"); }
        }
        // napping: deeper, slower breath, no blinks
        let n: Vec<Life> = (0..160).map(|j| life(seed_of("a1b2c3"), 100.0 + j as f64 / 8.0, true, true)).collect();
        assert!(n.iter().any(|l| l.sq == 3) && n.iter().all(|l| !l.blink && l.tip == 0));
    }
}
