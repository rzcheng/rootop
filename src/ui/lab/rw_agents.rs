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
const BLANKET: [Rgb; 6] = [hx(0x5a6aa0), hx(0x8a5a7a), hx(0x4a7a6a), hx(0x7a6a9a), hx(0x9a6a4a), hx(0x4a6a8a)];

/// 0..1 from an agent's seed and a number
fn ah(seed: u32, n: i64) -> f32 { hsh(seed as i32, (n as i32).wrapping_mul(7919) ^ 0x2b5) }
/// an agent's seed, from its id (never its index: a new seat never changes it)
fn seed_of(id: &str) -> u32 { id.bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193)) }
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
struct Sg { i: usize, kind: Kind, x: f32, y: f32, t: f64, seed: u32, lf: Life, alpha: f32, grip: f32, seat: Seat, /** its seat's number in its room, how high it is, which way the body faces there */ spot: usize, rise: i32, face: i8, pass: u8, /** in the bottom tier with the kilns at level 2 or more: it fans itself */ hot: bool }
/// a loop's period for agent `g` at its seat
fn lper(base: f64, g: &Sg, salt: i64) -> f64 { jper(base, g.seed, g.spot, salt) }

/// On the move, frame `f` of 4, facing `d`. Walking is a toddle: short arms held close, small
/// steps, a soft bounce (a squash as a foot lands) and the sprout bobbing behind.
fn going(k: Ek, d: i8, f: usize) -> Pz {
    let up = f % 2 == 1;
    match k {
        Ek::Walk => Pz { gaze: d * 2, turn: d, tip: if up { -d } else { 0 }, sq: if up { 0 } else { 1 }, stub: true,
            la: [126, 120, 126, 132][f], ra: [54, 48, 54, 60][f],
            fl: if f == 1 { (d, 1) } else { (0, 0) }, fr: if f == 3 { (d, 1) } else { (0, 0) }, ..STAND },
        Ek::Climb => Pz { la: if f < 2 { 226 } else { 214 }, ra: if f < 2 { -34 } else { -46 }, fl: (0, (f < 2) as i8), fr: (0, (f >= 2) as i8), up: true, stub: true, ..STAND },
        Ek::Pole => Pz { la: 150, ra: -75, fl: (1, 2), fr: (-1, 1), mo: 1, ..STAND },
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
        let a = &cx.ats[i]; let ag = &cx.ags[i]; if a.st == St::Out { return; }
        let k = self.k; let kf = k as f32; let kind = kind_of(ag.s.agent);
        // up the hatch: into the dark of the shaft
        let gate_y = (cx.rw.crust - 2) as f32; let alpha = ((a.y - gate_y) / 12.0).clamp(0.0, 1.0); if alpha <= 0.01 { return; }
        let seed = seed_of(ag.s.id);
        match a.st {
            St::Walk | St::Hold => {
                let (x, mut y) = ((a.x * kf).round() as i32, (a.y * kf).round() as i32);
                let mut pz = if a.st == St::Hold { let d = a.dir as i8; Pz { gaze: d, turn: d.signum(), ..STAND } } else {
                    // (a step every so many px: the feet never slide)
                    let (at, step) = if a.dir == 0 { (a.x + a.y, 4.5) } else { (a.x, 6.0) };
                    let f = ((at / step).floor() as i64).rem_euclid(4) as usize;
                    if a.k == Ek::Walk && f % 2 == 1 && k == 2 { y -= 1; }
                    // (standard: no squash, a whole px would flatten the petals)
                    let pz = going(a.k, a.dir as i8, f); if k == 2 { pz } else { Pz { sq: 0, ..pz } }
                };
                // a wait that starts away from the porch: a white "!" and the sprout perks up
                let fresh_wait = a.act == Act::Wait && a.since < 0.6;
                if fresh_wait { pz.tip = 0; pz.up = true; pz.mo = 1; }
                // just answered at the porch: a green check over its head for a moment
                let answered = a.act != Act::Wait && a.since < 0.8 && cx.prev_act(i) == Act::Wait;
                if pass == 0 { actor_s(kind, pz, k).blit(&mut self.cv, x, y, alpha); }
                if pass == 2 { let (hx2, hy) = (a.x, a.y - 15.0);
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
                let g = Sg { i, kind, x: a.x + ox, y: a.y + oy, t: self.t, seed, lf: life(seed, self.t, k == 2, nap), alpha, grip: a.grip, seat: cx.sim.kind(a.room, a.spot), spot: a.spot, rise, face, pass, hot };
                self.rw_parked(cx, &g);
            }
        }
    }

    /// blit a pose at the agent's feet moved by (dx, dy) std px (pass 0 only); returns the pose
    /// and where its right and left hands are (std px)
    fn put(&mut self, g: &Sg, pz: Pz, dx: f32, dy: f32) -> (std::rc::Rc<Act2>, (f32, f32), (f32, f32)) {
        let kf = self.k as f32; let (x, y) = (((g.x + dx) * kf).round() as i32, ((g.y + dy) * kf).round() as i32);
        let d = actor_s(g.kind, pz, self.k);
        if g.pass == 0 { d.blit(&mut self.cv, x, y, g.alpha); #[cfg(test)] FACES.with(|f| f.borrow_mut().push((x + d.eye.0, y + d.eye.1))); }
        let (rh, lh) = (((x + d.hand.0) as f32 / kf, (y + d.hand.1) as f32 / kf), ((x + d.lhand.0) as f32 / kf, (y + d.lhand.1) as f32 / kf));
        (d, rh, lh)
    }

    /// the line just under a drawn pose's face (std px): what is held in front of the body goes
    /// no higher (the face stays clear)
    fn chin(&self, g: &Sg, d: &Act2, dy: f32) -> f32 { ((g.y + dy) * self.k as f32).round() / self.k as f32 + (d.eye.1 + 4 * self.k) as f32 / self.k as f32 }

    /// The life on top of a pose: breath, blinks (`blink`: may it blink now), the sprout, a
    /// glance toward `look` (-1, 1; 0: none), and a fidget when `fidget` allows it.
    fn alive(&self, g: &Sg, mut pz: Pz, blink: bool, look: i8, fidget: bool) -> Pz {
        let l = g.lf;
        // (the body faces the way its seat does, unless the loop turns it)
        if pz.turn == 0 { pz.turn = g.face; }
        if pz.sq == 0 { pz.sq = l.sq; }
        pz.tip = (pz.tip + l.tip).clamp(-1, 1);
        if blink && l.blink { pz.shut = true; }
        if l.glance && look != 0 { pz.gaze = look; }
        // too hot: every 6 s a hand fans the face, beside the head (4 frames)
        if g.hot && blink { let (_, u) = lp(g.t, 6.0, g.seed, 8); let w = u * 6.0; if w < 0.5 { pz.ra = if ((w / 0.125) as i32) % 2 == 0 { -80 } else { -62 }; pz.mo = 2; } }
        if fidget { match l.fidget {
            1 => { pz.la = 270; pz.ra = -90; pz.shut = l.fu > 0.3 && l.fu < 0.8; pz.mo = 1; }
            2 => { pz.ra = -80; pz.gaze = 1; }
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
    /// Asks: rings a hand bell held up over its head (raise, ring, hold, every 2 s; every 4 s
    /// after five minutes, every 6 s sitting down after ten). Your turn: holds a letter up over
    /// its head, waving it now and then. Up the hatch's ladder (the line out of the door) it holds
    /// on with its other hand. Young waits hop on their toes; old ones lean, then sit. What it
    /// holds is over its head, between the faces of the row behind: never over a face.
    fn do_wait(&mut self, cx: &Cx, g: &Sg) {
        let ag = &cx.ags[g.i]; let age = cx.wait_age(g.i); let c = age_c(age); let ask = ag.wk == Wk::Ask;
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
        // (standard mode's arm rises further for the same angle: lower there)
        if low { pz.ra = if f < 2 { -16 - 6 * f as i16 } else if ring { if f % 2 == 0 { -36 } else { -20 } } else { -28 } + if self.k == 1 { 16 } else { 0 }; if ring { pz.mo = 1; } }
        else if ask { pz.ra = if f < 2 { -40 - 6 * f as i16 } else if ring { if f % 2 == 0 { -66 } else { -50 } } else { -58 }; if ring { pz.mo = 1; } }
        else { pz.ra = if (n % 3 == 0) && f < 4 { if f % 2 == 0 { -78 } else { -98 } } else { -88 }; }
        if !climb {
            if age < 60.0 && ((ask && ring && f % 2 == 0) || (!ask && (n % 2 == 0) && u < 0.15)) { dy = -1.0; }
            if (300.0..600.0).contains(&age) { pz.gaze = 1; pz.up = true; dx = 1.0; }
            if sit { pz.sit = true; dy = if g.seat == Seat::Step { 0.0 } else { -3.0 }; pz.tip = 1; }
        } else { pz.la = 228; pz.fl = (0, 2); pz.up = true; }
        let look = self.look_of(cx, g);
        // (no fidget with a bell in the hand: a scratch of the head would ring it in its face)
        pz = self.alive(g, pz, !ring, look, !ring && at_porch && !climb && !ask);
        if !at_porch { pz.up = true; }
        let (_, rh, _) = self.put(g, pz, dx, dy);
        let fade = if at_porch { (g.grip * 2.0).min(1.0) } else { 1.0 };
        let sh = if ring { if f % 2 == 0 { 1 } else { -1 } } else { 0 };
        if g.pass == 1 {
            if sit && g.seat != Seat::Step { self.crate_box(g.x, g.y); }
            if ask { self.hand_bell(rh, sh, c, fade, low); }
            else { let bob = if (g.t * 1.2).fract() < 0.5 { 0.5 } else { 0.0 }; self.letter(rh.0, rh.1 - bob, c, fade); }
        }
        if g.pass == 2 && ring && f % 2 == 0 {
            // the ring: three amber ticks each side of the bell, on and off
            let (bx, by) = (rh.0 + if low && self.k == 1 { -1.0 } else { 0.5 } + sh as f32 * 0.5, rh.1 + if low { 2.5 } else { -2.5 });
            // (held low at its side, only on the outer side: never over its face)
            for s in if low { &[1.0f32][..] } else { &[-1.0f32, 1.0][..] } { let s = *s; for (ox, oy) in [(3.5, -1.5), (4.5, 0.0), (3.5, 1.5)] { self.fpx(bx + s * ox, by + oy, c); } }
        }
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
    /// At the eyepiece: hands on the handles, it pans left and right (4 s), peering in; the
    /// periscope's head over the garden turns with it.
    fn do_scope(&mut self, cx: &Cx, g: &Sg) {
        let pan = scope_pan(g.seed, g.t);
        let mut pz = Pz { la: 175, ra: 150, gaze: if pan <= 0 { -2 } else { -1 }, ..STAND };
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
    /// along the lines (3 s), a page turns, and now and then it looks up from the book.
    fn do_read(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.t, lper(3.0, g, 30), g.seed, 30); let w = u * 3.0;
        let (sit, dy) = match g.seat { Seat::Chair => (true, -3.0), _ => (false, 0.0) };
        let settle = (g.grip * 2.0).min(1.0); let dy = dy * settle;
        let mut pz = Pz { la: 25, ra: 155, sit: sit && settle > 0.5, gaze: if w < 0.6 { -1 } else if w < 1.2 { 0 } else if w < 1.8 { 1 } else { 0 }, ..STAND };
        let up = n % 5 == 0 && w > 1.8; if up { pz.up = true; pz.gaze = 0; }
        pz = self.alive(g, pz, true, 0, false);
        let (d, rh, lh) = self.put(g, pz, 0.0, dy);
        let (bx, by) = (((rh.0 + lh.0) * 0.5).round() as i32 - 2, (((rh.1 + lh.1) * 0.5).round() - 2.0).max(self.chin(g, &d, dy).ceil()) as i32);
        if g.pass == 1 { self.book(bx, by); }
        if g.pass == 2 && w >= 2.8 { let v = (w - 2.8) / 0.2; let fx = bx as f32 + 4.0 - v * 3.0; self.fpx(fx, by as f32 - 1.0 - (v * 3.14).sin(), WHITE); self.fpx(fx + 0.5, by as f32 - 1.0 - (v * 3.14).sin(), WHITE); }
        let _ = cx;
    }
    /// an open book, two tones, a dark spine
    fn book(&mut self, x: i32, y: i32) { self.r(x, y, x + 5, y + 2, PAPER); self.r(x + 3, y, x + 5, y + 2, PAPER_SH); self.r(x + 2, y, x + 3, y + 2, hx(0x7a3a32)); self.r(x, y + 2, x + 5, y + 3, hx(0x7a3a32)); }
    /// Thinking: at the slate, hard at work on it (`do_slate`); in a chair it sits back, hand at
    /// its chin, looking up, while dots rise.
    fn do_think(&mut self, cx: &Cx, g: &Sg) {
        if g.seat == Seat::Board { return self.do_slate(cx, g); }
        let (n, _) = lp(g.t, lper(7.5, g, 40), g.seed, 40); let (sit, dy) = if g.seat == Seat::Chair { (true, -3.0) } else { (false, 0.0) };
        let settle = (g.grip * 2.0).min(1.0);
        let mut pz = Pz { ra: -30, sit: sit && settle > 0.5, up: true, gaze: 1, ..STAND }; if n % 2 == 0 { pz.gaze = 0; pz.up = false; }
        let pz = self.alive(g, pz, true, 0, false); self.put(g, pz, 0.0, dy * settle);
        if g.pass == 2 { self.bubbles(g.x + 5.0, g.y + dy - 11.0, g.t + ah(g.seed, 42) as f64 * 3.0); }
    }
    /// thought: three dots up and away from the head, one after another (2 s), then gone
    fn bubbles(&mut self, x: f32, y: f32, t: f64) {
        let u = (t * 0.5).fract() as f32; if u > 0.9 { return; }
        for (j, (dx, dy, r)) in [(0.0, 0.0, 0.5f32), (1.5, -2.0, 0.5), (3.5, -4.5, 1.0)].iter().enumerate() { if u < j as f32 * 0.25 { continue; }
            if *r > 0.6 { self.dot(x + dx, y + dy, DREAM); } else { self.fpx(x + dx, y + dy, DREAM); if self.k == 1 { continue; } self.fpa(x + dx + 0.5, y + dy, DREAM, 0.6); } }
    }

    // ------------------------------------------------------------ the press
    /// Writing: on a tall stool at the desk, typing (the arms alternate every 125 ms), the
    /// carriage creeping right and coming back with a ding about every 3 s; the sheet grows
    /// beside its head and every 12 s flies off to the big press.
    fn do_write(&mut self, cx: &Cx, g: &Sg) {
        let stool = g.seat == Seat::Stool; let settle = (g.grip * 2.0).min(1.0);
        let dy = if stool { -5.0 * settle } else { 0.0 };
        let key = (g.t * 8.0 / lper(1.0, g, 50) + ah(g.seed, 50) as f64 * 24.0) as i64; let col = key.rem_euclid(24); let ret = col >= 22;
        let mut pz = if ret { Pz { la: 120, ra: -30, gaze: -1, sit: stool && settle > 0.5, ..STAND } } else { Pz { la: if key % 2 == 0 { 30 } else { 42 }, ra: if key % 2 == 0 { 138 } else { 150 }, sit: stool && settle > 0.5, ..STAND } };
        if !stool { pz.la = 25; pz.ra = if key % 4 < 2 { 150 } else { 140 }; }
        pz = self.alive(g, pz, true, 0, false);
        let (d, _, _) = self.put(g, pz, 0.0, dy);
        // (the typewriter on the desk, under the typist's chin)
        let (x, f) = (g.x.round() as i32, (g.y.round() as i32).max(self.chin(g, &d, dy).ceil() as i32 + 9));
        let sheet = ((key.rem_euclid(96)) as f32 / 96.0 * 6.0) as i32 + 1;
        if g.pass == 1 {
            if stool {
                // the typewriter: base, keys, the carriage (it creeps right), the sheet in it
                let cr = (col / 4) as i32;
                self.r(x - 4, f - 8, x + 4, f - 6, STEEL[1]); self.r(x - 4, f - 8, x + 4, f - 7, STEEL[2]); for kx in (x - 3..x + 3).step_by(2) { self.p1(kx, f - 7, STEEL[3]); }
                self.r(x - 3 + cr, f - 9, x + 2 + cr, f - 8, STEEL[0]);
                self.r(x + 5, f - 8 - sheet, x + 8, f - 8, PAPER); for j in (1..sheet).step_by(2) { self.r(x + 5, f - 8 - j, x + 7, f - 7 - j, INKLINE); }
            } else { // a clipboard
                self.r(x - 4, f - 6, x, f - 1, WOOD[2]); self.r(x - 3, f - 5, x - 1, f - 1, PAPER); }
        }
        if g.pass == 2 && stool {
            if col == 23 { self.fpx(x as f32 + 4.5, f as f32 - 10.0, SPARK[0]); }
            // a finished sheet flies off to the big press
            let fl = key.rem_euclid(96) as f32 / 8.0; if fl < 0.6 && cx.rw.room(R::Press).is_some() { let v = fl / 0.6; let q = cx.rw.room(R::Press).unwrap(); let (tx, ty) = ((q.x0 + 40) as f32, (q.ceil + 14) as f32);
                let (sx, sy) = (x as f32 + 5.0 + (tx - x as f32 - 5.0) * v, (f - 12) as f32 + (ty - (f - 12) as f32) * v - (v * 3.14).sin() * 8.0); self.fpx(sx, sy, PAPER); self.fpx(sx + 0.5, sy, PAPER); self.fpx(sx, sy + 0.5, PAPER_SH); }
        }
    }

    // ------------------------------------------------------------ the workshop
    /// Other work: at the bench, a hammer (up, up, up, down: 1.6 s), sparks off the work on
    /// each blow; every third blow it holds the piece up to look at it.
    fn do_hammer(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.t, lper(1.6, g, 60), g.seed, 60); let f = (u * 13.0) as i32; let look = n % 3 == 0 && u > 0.55;
        let hit = f == 4;
        let mut pz = if look { Pz { la: 230, ra: 40, gaze: -1, up: true, ..STAND } } else if f == 0 { Pz { ra: -50, la: 105, gaze: 1, ..STAND } } else if (1..4).contains(&f) { Pz { ra: -110, la: 105, gaze: 1, ..STAND } } else { Pz { ra: 20, la: 105, gaze: 1, ..STAND } };
        if hit { pz.mo = 2; }
        let lk = self.look_of(cx, g);
        pz = self.alive(g, pz, !hit, if look { 0 } else { lk }, false);
        let (_, rh, lh) = self.put(g, pz, 0.0, 0.0);
        let (x, f0) = (g.x.round() as i32, g.y.round() as i32);
        let piece = (ah(g.seed, 61) * 3.0) as i32;
        if g.pass == 1 {
            // the hammer: a handle from the hand, a steel head
            let (hx2, hy) = (rh.0, rh.1); let up = (0..4).contains(&f) && !look;
            // (raised: the head up behind the hand; down: on the work)
            if up { self.ln((hx2, hy), (hx2 + 0.5, hy - 3.0), WOOD[3], 0.6); self.r(hx2 as i32 - 1, hy as i32 - 5, hx2 as i32 + 3, hy as i32 - 3, STEEL[2]); self.p1(hx2 as i32 - 1, hy as i32 - 5, STEEL[3]); }
            else if !look { self.ln((hx2, hy), (hx2 + 2.5, hy - 0.5), WOOD[3], 0.6); self.r(hx2 as i32 + 2, hy as i32 - 3, hx2 as i32 + 4, hy as i32 + 1, STEEL[2]); self.p1(hx2 as i32 + 2, hy as i32 - 3, STEEL[3]); }
            // the work on the bench, or held up beside its head
            let (px, py) = if look { (lh.0 as i32 - 2, lh.1 as i32 - 3) } else { (rh.0 as i32 + 3, (f0 - 5).max(rh.1 as i32 + 1) - hit as i32) };
            match piece { 0 => { self.r(px, py, px + 3, py + 2, COPPER[2]); self.p1(px + 1, py, COPPER[3]); }
                1 => { self.r(px, py, px + 3, py + 1, STEEL[3]); self.r(px, py + 1, px + 1, py + 2, STEEL[2]); self.r(px + 2, py + 1, px + 3, py + 2, STEEL[2]); }
                _ => { self.r(px, py, px + 2, py + 2, OLD_BRASS[2]); self.p1(px + 2, py + 1, OLD_BRASS[1]); } }
        }
        if g.pass == 2 && hit { let (sx, sy) = (rh.0 + 4.0, rh.1 - 1.0); for j in 0..3 { let a = ah(g.seed, n * 3 + j) * 3.0; self.fpx(sx + a - 1.0, sy - 1.0 - ah(g.seed, n * 5 + j) * 2.0, SPARK[(j % 2) as usize]); } }
    }

    // ------------------------------------------------------------ the hive
    /// Delegating: it conducts its bees (its helpers) from the map table, arms waving on a 2 s
    /// beat, eyes on the nearest bee.
    fn do_conduct(&mut self, cx: &Cx, g: &Sg) {
        // (up on the dais behind the map table: it points at the map instead)
        if g.seat == Seat::Table && g.rise > 0 { return self.do_point(cx, g); }
        let (_, u) = lp(g.t, lper(2.0, g, 70), g.seed, 70); let up = u < 0.5;
        let bees = bees_of(&cx.ags[g.i]); let hive = hive_at(cx.rw);
        let bx = (0..bees).map(|j| bee_at(g, j, bees, hive, g.t).0).fold(g.x, |m, b| if (b - g.x).abs() > (m - g.x).abs() { b } else { m });
        let mut pz = Pz { ra: if up { -40 } else { -20 }, la: if up { 200 } else { 220 }, gaze: if bx < g.x - 2.0 { -1 } else if bx > g.x + 2.0 { 1 } else { 0 }, up: true, ..STAND };
        pz = self.alive(g, pz, true, 0, false);
        let (_, rh, _) = self.put(g, pz, 0.0, 0.0);
        if g.pass == 1 { // the baton, beating time from the right hand (never past half the way to the next seat)
            let hp = cx.rw.room(cx.ats[g.i].room).map_or(7.0, |q| q.spots.iter().map(|p| (p.0 as f32 - g.x).abs()).filter(|d| *d > 0.5).fold(f32::MAX, f32::min) * 0.5).clamp(5.0, 9.0);
            let (tx, ty) = if up { (rh.0 + 2.5, rh.1 - 3.5) } else { (rh.0 + 4.0, rh.1 - 1.5) };
            let tx = tx.min(g.x + hp);
            self.ln((rh.0, rh.1), (tx, ty), hx(0xe8e0d0), 0.5); self.fpx(rh.0, rh.1, WOOD[1]); }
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
    /// Commands: stokes the fire (1.4 s): bends to the coal, swings, throws at its firebox door
    /// (a crimson flash, a puff of smoke); past 75% CPU it wipes its brow now and then.
    fn do_stoke(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.t, lper(1.4, g, 80), g.seed, 80); let f = (u * 11.0) as i32;
        let hot = cx.m.cpu > 0.75; let wipe = hot && n % 6 == 0 && f < 3;
        // (it faces its firebox: on its right, or mirrored, on its left)
        let fc: f32 = if g.face < 0 { -1.0 } else { 1.0 };
        let mut pz = match f { 0..=3 => Pz { la: 140, ra: 150, gaze: -1, sq: if self.k == 2 { 2 } else { 1 }, ..STAND }, 4 | 5 => Pz { la: 70, ra: 25, gaze: 1, ..STAND }, 6 | 7 => Pz { la: 40, ra: 5, gaze: 1, mo: 1, ..STAND }, _ => Pz { la: 120, ra: 75, ..STAND } };
        if wipe { pz = Pz { la: -100, ra: 70, shut: true, ..STAND }; }
        if fc < 0.0 { let (la, ra) = (180 - pz.ra, 180 - pz.la); pz.la = la; pz.ra = ra; pz.gaze = -pz.gaze; }
        pz = self.alive(g, pz, !(6..8).contains(&f), 0, false);
        let (d, rh0, lh0) = self.put(g, pz, 0.0, 0.0); let chin = self.chin(g, &d, 0.0);
        // (the hand toward the firebox leads)
        let (rh, lh) = if fc > 0.0 { (rh0, lh0) } else { (lh0, rh0) };
        let door = (g.x + 7.5 * fc, g.y - 7.0);
        if g.pass == 1 && !wipe {
            // the shovel: the shaft through both hands, the blade past the leading one, never
            // up across the face
            let (dx, dy) = (rh.0 - lh.0, rh.1 - lh.1); let l = dx.hypot(dy).max(0.5); let (ux, uy) = (dx / l, dy / l);
            let (ax, ay, bx, by) = if f <= 3 { (rh.0 + fc, rh.1 - 1.0, g.x - 4.5 * fc, g.y - 1.0) } else { (lh.0 - ux, lh.1 - uy, rh.0 + ux * 2.5, rh.1 + uy * 2.5) };
            let (ay, by) = (ay.max(chin + 0.5), by.max(chin + 1.0));
            self.ln((ax, ay), (bx, by), WOOD[3], 0.6); self.r(bx as i32 - 1, by as i32 - 1, bx as i32 + 1, by as i32 + 1, STEEL[2]);
            if (2..6).contains(&f) { self.p1(bx as i32, by as i32 - 1, hx(0x2a2a2e)); }
        }
        if g.pass == 2 {
            if (6..8).contains(&f) { for j in 0..3 { let v = (f - 6) as f32 * 0.5 + j as f32 * 0.2; self.fpx(rh.0 + fc + v * (door.0 - rh.0 - fc), rh.1 + v * (door.1 - rh.1), hx(0x2a2a2e)); } }
            // (a firebox only in the engine: elsewhere the coal goes down the bench's chute)
            if (7..9).contains(&f) && g.seat == Seat::Stoke { self.ra(door.0 as i32 - 2, door.1 as i32 - 3, door.0 as i32 + 3, door.1 as i32 + 3, FLASH, 0.28); }
            if f >= 8 { let v = (f - 8) as f32 / 3.0; self.fpa(door.0, door.1 - 4.0 - v * 4.0, SMOKE, 0.5 * (1.0 - v)); self.fpa(door.0 + 0.5, door.1 - 4.5 - v * 4.0, SMOKE, 0.4 * (1.0 - v)); }
            if wipe { self.fpx(g.x - 4.5 * fc, g.y - 8.0 + f as f32, hx(0xa8d8f0)); }
        }
    }

    // ------------------------------------------------------------ stations: one action each
    /// the arm on the side it faces, raised to `a` (degrees, as the left arm's): (la, ra)
    fn reach(face: i8, a: i16) -> (i16, i16) { if face > 0 { (STAND.la, 180 - a) } else { (a, STAND.ra) } }
    /// Up the rolling ladder at the bookcase: reaches up to a shelf, pulls a book down, reads a
    /// page or two, and puts it back (5 s).
    fn do_shelf(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(5.0, g, 31); let (n, u) = lp(g.t, per, g.seed, 31); let w = u * 5.0;
        let fc = if g.face == 0 { -1 } else { g.face };
        let (stage, mut pz) = if w < 1.0 { let (la, ra) = Sc::reach(fc, 250); (0, Pz { la, ra, up: true, gaze: fc, ..STAND }) }
            else if w < 1.5 { let (la, ra) = Sc::reach(fc, 205); (1, Pz { la, ra, gaze: fc, ..STAND }) }
            else if w < 4.3 { (2, Pz { la: 25, ra: 155, gaze: [-1, 0, 1, 0][((w - 1.5) / 0.7) as usize % 4], ..STAND }) }
            else { let (la, ra) = Sc::reach(fc, 248); (3, Pz { la, ra, up: true, gaze: fc, ..STAND }) };
        pz = self.alive(g, pz, stage == 2, 0, false);
        let (d, rh, lh) = self.put(g, pz, 0.0, 0.0); let chin = self.chin(g, &d, 0.0);
        if g.pass == 1 {
            let h = if fc < 0 { lh } else { rh };
            match stage {
                1 | 3 => { let c = [hx(0x7a3a32), hx(0x3a5a7a), hx(0x4a6a3a)][(n.rem_euclid(3)) as usize]; self.fra(h.0 - 1.0, h.1 - 3.0, h.0 + 0.5, h.1 + 0.5, c, 1.0); self.fra(h.0 - 1.0, h.1 - 3.0, h.0 - 0.5, h.1 + 0.5, mix(c, WHITE, 0.25), 1.0); }
                2 => { let (bx, by) = (((rh.0 + lh.0) * 0.5).round() as i32 - 2, (((rh.1 + lh.1) * 0.5).round() - 2.0).max(chin.ceil()) as i32); self.book(bx, by); }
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
        if nod { pz.sq = 1; pz.gaze = 0; }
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
        if v > 0.7 { pz.sq = 1; }
        pz = self.alive(g, pz, v < 0.2, 0, false);
        let (_, rh, _) = self.put(g, pz, 0.0, 0.0);
        if g.pass == 1 { if let Some(q) = cx.rw.room(R::Press) { let (px, py) = press_pivot(q, g.x); self.ln((px, py), (rh.0 + 0.5, rh.1), STEEL[2], 0.6); self.fra(rh.0 - 0.5, rh.1 - 0.5, rh.0 + 1.0, rh.1 + 0.5, STEEL[3], 1.0); } }
    }
    /// At the type case: picks letters from it, a hand at a time; every fourth time holds one up
    /// to its eye (1.8 s).
    fn do_typeset(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(1.8, g, 52); let (n, u) = lp(g.t, per, g.seed, 52); let f = (u * 6.0) as i32;
        let look = n % 4 == 0 && u > 0.5;
        let mut pz = if look { Pz { ra: -62, la: 120, up: true, gaze: 1, ..STAND } } else { Pz { la: if f % 2 == 0 { 28 } else { 44 }, ra: if f % 2 == 1 { 152 } else { 136 }, gaze: g.face, ..STAND } };
        pz = self.alive(g, pz, !look, 0, false);
        let (_, rh, _) = self.put(g, pz, 0.0, 0.0);
        if g.pass == 1 && look { self.fra(rh.0 - 0.5, rh.1 - 1.5, rh.0 + 0.5, rh.1 - 0.5, STEEL[3], 1.0); }
        let _ = cx;
    }
    /// Up on the catwalk by the drying line: takes a sheet from the pile at its feet, lifts it,
    /// pegs it up on the line, looks it over (4 s).
    fn do_hang(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(4.0, g, 54); let (_, u) = lp(g.t, per, g.seed, 54); let w = u * 4.0;
        let (stage, mut pz) = if w < 0.9 { (0, Pz { la: 140, ra: 40, sq: 1, gaze: g.face, ..STAND }) }
            else if w < 1.4 { (1, Pz { la: 25, ra: 155, ..STAND }) }
            else if w < 2.6 { (2, Pz { la: 252, ra: -72, up: true, mo: 2, ..STAND }) }
            else { (3, Pz { up: true, gaze: g.face, ..STAND }) };
        pz = self.alive(g, pz, stage != 2, 0, false);
        let (d, rh, lh) = self.put(g, pz, 0.0, 0.0); let chin = self.chin(g, &d, 0.0);
        if g.pass == 1 && (stage == 1 || stage == 2) { let (mx, my) = ((rh.0 + lh.0) * 0.5, if stage == 1 { ((rh.1 + lh.1) * 0.5).max(chin + 2.0) } else { (rh.1 + lh.1) * 0.5 }); self.fra(mx - 1.5, my - if stage == 2 { 4.0 } else { 2.0 }, mx + 1.5, my + if stage == 2 { 0.0 } else { 2.0 }, mix(PAPER, PAPER_SH, 0.15), 1.0); }
        let _ = cx;
    }
    /// At the short bench: tinkers with a piece, a screwdriver turning in its hand; every fourth
    /// time holds the piece up to look at it (2.2 s).
    fn do_tinker(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(2.2, g, 62); let (n, u) = lp(g.t, per, g.seed, 62); let f = (u * 8.0) as i32;
        let hold = n % 4 == 2 && u > 0.5;
        let fc = if g.face == 0 { 1 } else { g.face };
        let mut pz = if hold { let (la, ra) = Sc::reach(-fc, 215); Pz { la, ra, up: true, gaze: -fc, ..STAND } } else { Pz { la: 30, ra: if f % 2 == 0 { 150 } else { 138 }, gaze: fc, mo: 2, ..STAND } };
        pz = self.alive(g, pz, !hold, 0, false);
        let (d, rh, lh) = self.put(g, pz, 0.0, 0.0); let chin = self.chin(g, &d, 0.0);
        if g.pass == 1 {
            let piece = (ah(g.seed, 61) * 3.0) as usize; let pc = [COPPER[2], STEEL[3], OLD_BRASS[2]][piece];
            if hold { let h = if fc > 0 { lh } else { rh }; self.fra(h.0 - 1.0, h.1 - 2.0, h.0 + 1.0, h.1, pc, 1.0); }
            else { let (mx, my) = ((rh.0 + lh.0) * 0.5, ((rh.1 + lh.1) * 0.5).max(chin)); self.fra(mx - 1.0, my, mx + 1.0, my + 1.0, pc, 1.0); let ry = rh.1.max(chin); self.ln((rh.0, ry), (rh.0 + if f % 2 == 0 { -1.0 } else { -0.5 }, ry + 2.0), STEEL[3], 0.5); }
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
        let per = lper(0.9, g, 66); let (n, u) = lp(g.t, per, g.seed, 66);
        let fc = if g.face == 0 { 1.0 } else { g.face as f32 };
        let blow = n % 5 == 0 && u > 0.6; let push = u < 0.5;
        let mut pz = if blow { Pz { la: 60, ra: 120, mo: 1, gaze: g.face, ..STAND } } else { Pz { la: if fc > 0.0 { 30 } else { 50 }, ra: if fc > 0.0 { 130 } else { 150 }, gaze: g.face, mo: 2, ..STAND } };
        pz = self.alive(g, pz, !blow, 0, false);
        let dx = if blow { 0.0 } else if push { 0.5 * fc } else { -0.5 * fc };
        let (_, rh, lh) = self.put(g, pz, dx, 0.0);
        let (vx, vy) = (g.x + 6.0 * fc, g.y - 10.0);
        if g.pass == 1 && !blow { let far = if fc > 0.0 { rh } else { lh }; let near = if fc > 0.0 { lh } else { rh }; self.ln((near.0, near.1), (far.0 + fc * 2.0, far.1 - 0.5), STEEL[2], 0.5); }
        if g.pass == 2 && !blow && push { for j in 0..2 { let a = ah(g.seed, n * 2 + j); self.fpx(vx + (a - 0.5) * 2.0, vy + 2.0 + a * 1.5, SPARK[0]); } }
        if g.pass == 2 && blow { let v = (u - 0.6) / 0.4; for j in 0..3 { self.fpa(vx - fc * (1.0 - v) + j as f32 * 0.5 * fc, vy - 1.0 - v * 2.0 + j as f32 * 0.5, hx(0xc8ccd0), 0.7 * (1.0 - v)); } }
        let _ = cx;
    }
    /// Up the step ladder at the jar shelf: rummages in a jar, takes a part, looks at it, hands it
    /// down (6 s).
    fn do_fetch(&mut self, cx: &Cx, g: &Sg) {
        let per = lper(6.0, g, 68); let (n, u) = lp(g.t, per, g.seed, 68); let w = u * 6.0;
        let fc = if g.face == 0 { -1 } else { g.face };
        let (stage, mut pz) = if w < 2.4 { let (la, ra) = Sc::reach(fc, if ((w * 3.0) as i32) % 2 == 0 { 252 } else { 238 }); (0, Pz { la, ra, up: true, gaze: fc, ..STAND }) }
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
            else if w < 3.6 { (1, Pz { la: 30, ra: if ((w * 6.0) as i32) % 2 == 0 { 150 } else { 140 }, gaze: 0, ..STAND }) }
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
        let towel = [hx(0xe06a6a), hx(0xe8e0d0), hx(0x6aa0d8)][(g.seed % 3) as usize];
        // in a scene with a neighbour: its pose while the scene holds, and its own pastime's things
        // faded out (`own`: how much of them is left)
        let duo = cx.duos.iter().find_map(|d| d.i.iter().position(|&j| j == g.i).map(|me| (d, me, d.level(self.t) * g.grip)));
        let own = 1.0 - duo.map_or(0.0, |d| d.2); let play = duo.filter(|d| d.2 >= 0.5).map(|(d, me, _)| self.duo_pose(d, me).0);
        match g.seat {
            Seat::Water => {
                let (n, u) = lp(g.t, 10.0, g.seed, 90); let dunk = n % 3 == 0 && u > 0.8;
                let mut pz = Pz { sit: true, shut: (g.t * 0.2 + ah(g.seed, 91) as f64).fract() < 0.7, la: 150, ra: 30, ..STAND };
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
                let mut pz = Pz { la: 150, ra: 30, fl: (0, if kick { 1 } else { 0 }), fr: (0, if kick { 0 } else { 1 }), ..STAND };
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
                    let mut pz = Pz { la: 25, ra: if tw % 2 == 0 { 155 } else { 145 }, mo: if solved { 1 } else { 2 }, sit: g.seat == Seat::Rock, ..STAND };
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
                let c = BLANKET[(g.seed % 6) as usize]; let hot = cx.m.heat >= 2.0; let by = by + if hot { 2 } else { 0 };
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
    /// the pillow at the left with its eyes shut, its kind's crown round it; the blanket a
    /// hump over the body from the shoulder to the feet, rising with each breath (3.2 s). Rolling over, the hump
    /// shifts and the head turns away; on a hot night (level 2 up) the blanket is kicked down to
    /// the knees, a foot out.
    fn lie(&mut self, hot: bool, g: &Sg, berth: f32, breath: bool, roll: bool) {
        let yb = (g.y - berth).round(); let x = g.x.round();
        let (base, ..) = body_of(g.kind);
        let cap = match g.kind { Kind::Marigold => hx(0xF08A3A), Kind::Flytrap => hx(0xE8707A), Kind::Mushroom => hx(0x7A70E0), Kind::Sundew => hx(0xD85A6A) };
        let (hx0, hy0) = (x - 4.5, yb - 4.0);
        let sh = if roll { 2.0 } else { 0.0 };
        if g.pass == 0 {
            // the body under the blanket, then the head on the pillow
            self.ell(x + 2.0 + sh, yb - 2.2, 6.2, 2.3, &|_, ny, _, _, _| Some(if ny > 0.45 { mix(base, INK, 0.25) } else { base }));
            if hot { self.ell(x + 8.6 + sh, yb - 1.4, 1.3, 1.1, &|_, _, _, _, _| Some(mix(base, INK, 0.15))); }
            // (its crown behind the head, leaning to the pillow's end, the other way while it rolls)
            let cs = if roll { 1.0 } else { -1.0 };
            self.lie_crown(g.kind, (hx0, hy0), cs, cap, false);
            self.ell(hx0, hy0, 3.4, 3.1, &|nx, ny, d, _, _| Some(if d > 0.86 && nx + ny > 0.3 { mix(base, INK, 0.35) } else if nx + ny < -0.6 { mix(base, WHITE, 0.25) } else { base }));
            self.lie_crown(g.kind, (hx0, hy0), cs, cap, true);
            if !roll {
                // shut eyes: two short dashes; a blush under them
                let ey = hy0 - 0.2;
                #[cfg(test)] SLEEPERS.with(|f| f.borrow_mut().push(((hx0 * self.k as f32) as i32, (ey * self.k as f32) as i32)));
                for ex in [hx0 - 1.6, hx0 + 0.9] { let ex = if self.k == 1 { ex.floor() } else { ex }; self.fpx(ex, ey, INK); self.fpx(ex + 0.5, ey, INK); }
                self.fpa(hx0 + 1.6, ey + 1.2, hx(0xf0a0a8), 0.7);
            }
        }
        if g.pass == 1 {
            // the blanket: a rounded hump, 3 std px over the mattress, one more on the in-breath
            let c = BLANKET[(g.seed % 6) as usize]; let top = 4.6 + if breath { 0.5 } else { 0.0 };
            let (b0, b1) = if hot { (x + 2.0 + sh, x + 8.0 + sh) } else { (x - 2.0 + sh, x + 8.5 + sh) };
            let (bc, brx) = ((b0 + b1) / 2.0, (b1 - b0) / 2.0);
            self.ell(bc, yb - 0.01, brx, top, &|nx, ny, _, _, _| (ny <= 0.0).then_some(if ny < -0.7 { mix(c, WHITE, 0.25) } else if nx < -0.8 { mix(c, INK, 0.15) } else { c }));
            // its turned-down edge at the shoulder
            if !hot { self.ell(b0 + 0.6, yb - 1.2, 0.8, 1.6, &|_, _, _, _, _| Some(mix(c, WHITE, 0.4))); }
        }
        if g.pass == 2 { self.zzz(hx0 - 2.0, yb - 6.0, g.t); }
    }
    /// A sleeper's crown, so its kind shows lying down: the marigold's ragged petals and leafy
    /// strands, the flytrap's toothed lips, the mushroom's spotted cap, the sundew's beaded
    /// hairs. `cs`: which way it leans (-1 the pillow's end); `front`: what lies over the head.
    fn lie_crown(&mut self, kind: Kind, (x, y): (f32, f32), cs: f32, cap: Rgb, front: bool) {
        let (leaf, leaf_hi) = (hx(0x5f9e3c), hx(0x9ad860));
        // a point round the head: `deg` from straight up, leaning toward the crown's side
        let at = |deg: f32, rx: f32, ry: f32| { let a = deg.to_radians(); (x + cs * a.sin() * rx, y - a.cos() * ry) };
        match (kind, front) {
            (Kind::Marigold, false) => {
                for (j, deg) in [-62.0, -34.0, -6.0, 22.0, 50.0, 78.0, 106.0, 134.0].into_iter().enumerate() {
                    let (px, py) = at(deg, 3.5, 3.3); let c = if j % 2 == 0 { cap } else { mix(cap, INK, 0.22) };
                    self.ell(px, py, 1.25, 1.15, &|nx, ny, _, _, _| Some(if nx + ny < -0.5 { mix(c, WHITE, 0.2) } else { c }));
                }
            }
            (Kind::Marigold, true) => {
                for (deg, len) in [(8.0, 3), (40.0, 5), (72.0, 4)] {
                    for j in 0..len { let (px, py) = at(deg + j as f32 * 5.0, 3.2 + j as f32 * 0.6, 3.0 + j as f32 * 0.45); self.fpx(px, py, if j + 1 == len { leaf_hi } else { leaf }); }
                }
            }
            (Kind::Flytrap, false) => {
                for (deg, c) in [(8.0, cap), (52.0, mix(cap, WHITE, 0.18))] { let (px, py) = at(deg, 3.2, 3.3); self.ell(px, py, 1.9, 1.7, &|_, ny, _, _, _| Some(if ny > 0.5 { leaf } else { c })); }
                for deg in [-12.0, 10.0, 32.0, 54.0, 76.0] { let (px, py) = at(deg, 5.0, 5.0); self.fpx(px, py, hx(0xe8f0d0)); }
            }
            (Kind::Mushroom, true) => {
                let (px, py) = at(38.0, 1.6, 1.7);
                self.ell(px, py, 4.3, 2.9, &|nx, ny, _, _, _| (ny * 0.9 + nx * cs * -0.5 < 0.12).then_some(if ny < -0.55 { mix(cap, WHITE, 0.22) } else { cap }));
                for (deg, r) in [(0.0, 3.2), (42.0, 3.4), (80.0, 3.6)] { let (px, py) = at(deg, r, r - 0.2); self.fpx(px, py, hx(0xf0ecff)); self.fpx(px + 0.5, py, hx(0xf0ecff)); }
            }
            (Kind::Sundew, true) => {
                for deg in [-30.0, 0.0, 30.0, 60.0, 90.0] {
                    for j in 0..3 { let (px, py) = at(deg, 3.1 + j as f32 * 0.6, 2.9 + j as f32 * 0.6); self.fpx(px, py, if j == 2 { mix(cap, WHITE, 0.35) } else { cap }); }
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
    /// Stalled (quiet five minutes): dozes at its station, grey dots instead of Zzz, and every
    /// 10 s jerks awake for a moment; after ten minutes a cobweb.
    fn do_stall(&mut self, cx: &Cx, g: &Sg, m: f32) {
        let (_, u) = lp(g.t, 10.0, g.seed, 110); let jerk = u < 0.025;
        let mut pz = Pz { shut: !jerk, up: jerk, mo: if jerk { 1 } else { 2 }, la: 110, ra: 70, tip: 1, ..STAND };
        // (it breathes as a sleeper does)
        pz.sq = if jerk { 0 } else { life(g.seed, g.t, self.k == 2, true).sq.max(1) };
        if g.seat == Seat::Stool || g.seat == Seat::Chair { pz.sit = true; }
        let dy = match g.seat { Seat::Stool => -6.0, Seat::Chair => -3.0, _ => 0.0 } + if jerk { -1.0 } else { 0.0 };
        self.put(g, pz, 0.0, dy);
        if g.pass == 2 && !jerk { for j in 0..3 { let u = ((g.t * 0.3) + j as f64 / 3.0).fract() as f32; self.fpa(g.x + 4.0 + j as f32, g.y + dy - 10.0 - u * 3.0, hx(0x9a948a), 1.0 - u); } }
        if g.pass == 1 && m >= 10.0 { let (x, y) = (g.x as i32 + 5, (g.y + dy) as i32 - 9); for j in 0..3 { self.p1(x + j, y + j, hx(0x8a8a84)); } self.p1(x + 1, y + 2, hx(0x5a5a56)); }
        let _ = cx;
    }
    /// Rate limited: waits beside its station, an hourglass of pale blue sand that flips every
    /// 4 s, tapping a foot.
    fn do_limit(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.t, 4.0, g.seed, 120); let tap = (g.t * 4.0) as i64 % 2 == 0;
        let mut pz = Pz { la: 130, ra: 60, gaze: 1, fr: (0, if tap { 1 } else { 0 }), ..STAND };
        pz = self.alive(g, pz, true, 0, false);
        self.put(g, pz, -2.0, 0.0);
        if g.pass == 1 { let (x, y) = (g.x as i32 + 4, g.y as i32 - 5); let flip = n % 2 == 1; let s = (u * 3.0) as i32;
            self.r(x, y, x + 3, y + 1, WOOD[3]); self.r(x, y + 5, x + 3, y + 6, WOOD[3]); self.r(x + 1, y + 1, x + 2, y + 5, GLASS_MID);
            let sand = hx(0xa8c8e8); let (top, bot) = if flip { (s, 2 - s) } else { (2 - s, s) }; if top > 0 { self.r(x + 1, y + 1, x + 2, y + 1 + top.min(2), sand); } if bot > 0 { self.r(x + 1, y + 5 - bot.min(2), x + 2, y + 5, sand); } }
        let _ = cx;
    }
    /// Compacting: crumples a sheet into a ball (4 px down to 2 over 1.5 s) and tosses it.
    fn do_compact(&mut self, cx: &Cx, g: &Sg) {
        let (_, u) = lp(g.t, 2.0, g.seed, 130); let w = u * 2.0;
        let mut pz = if w < 1.5 { Pz { la: 25, ra: 155, mo: 2, ..STAND } } else { Pz { ra: -40, gaze: 1, ..STAND } };
        pz = self.alive(g, pz, w < 1.5, 0, false);
        let (_, rh, _) = self.put(g, pz, 0.0, 0.0);
        if g.pass == 1 { if w < 1.5 { let s = 4 - (w / 1.5 * 2.0) as i32; let (x, y) = (g.x as i32 - s / 2, g.y as i32 - 3 - s / 2); self.r(x, y, x + s, y + s, PAPER); self.p1(x + 1, y + 1, PAPER_SH); }
            else { let v = (w - 1.5) / 0.5; self.dot(rh.0 + v * 4.0, rh.1 - (v * 3.14).sin() * 3.0 + v * 6.0, PAPER); } }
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
enum Loop { Wait, Scope, Wire, Read, Think, Write, Hammer, Conduct, Stoke, Shelf, Ponder, Press, Typeset, Hang, Tinker, Sort, File, Fetch, Gauge, Nap, Rest, None }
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
                (_, Ac::Run) => Loop::Stoke,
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
                let a = actor_s(kind, STAND, k);
                let b = actor_s(kind, Pz { ra: -90, ..STAND }, k);
                let m = |p: &Act2| p.pix.iter().map(|q| ((q.0, q.1), q.2)).collect::<std::collections::HashMap<_, _>>();
                let (ma, mb) = (m(&a), m(&b));
                // the body's centre and the face window (sprite px)
                let s = k as f32 * 0.5; let (_, _, ry0, _) = body_of(kind);
                let cy = -2.0 * s - ry0 * s; let fw: i16 = if k == 2 { 6 } else { 3 };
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
            let still = actor_s(kind, STAND, k);
            let at: Vec<_> = (0..4).map(|f| { let a = actor_s(kind, Pz { sq: 0, ..going(Ek::Walk, d, f) }, k); (a.hand, a.lhand, a.eye) }).collect();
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
            Pz { la: 140, ra: 150, ..STAND }, Pz { la: 20, ra: -10, ..STAND }, Pz { sit: true, ..STAND }, Pz { la: 60, ra: 120, ..STAND }, going(Ek::Walk, 1, 0), going(Ek::Walk, 1, 1), going(Ek::Walk, 1, 2), going(Ek::Walk, 1, 3), going(Ek::Climb, 0, 0), going(Ek::Climb, 0, 2)];
        for k in [2, 1] {
            let (cw, ch) = (24 * k, 30 * k);
            let mut cv = Canvas::new(cw * poses.len() as i32, ch * 4);
            cv.px.iter_mut().for_each(|p| *p = [60.0, 52.0, 44.0]);
            for (j, kind) in [Kind::Marigold, Kind::Flytrap, Kind::Mushroom, Kind::Sundew].iter().enumerate() {
                for (i, pz) in poses.iter().enumerate() { actor_s(*kind, *pz, k).blit(&mut cv, cw * i as i32 + cw / 2, ch * (j as i32 + 1) - 2 * k, 1.0); }
            }
            let up = 4;
            let mut rgb = vec![];
            for y in 0..cv.h * up { for x in 0..cv.w * up { let c = cv.px[((y / up) * cv.w + x / up) as usize]; rgb.extend(c.map(|v| v.clamp(0.0, 255.0) as u8)); } }
            crate::render::write_png(&format!("{dir}/poses-{}.png", if k == 2 { "hd" } else { "sd" }), (cv.w * up) as usize, (cv.h * up) as usize, &rgb).unwrap();
        }
    }

    const KINDS: [Kind; 4] = [Kind::Marigold, Kind::Flytrap, Kind::Mushroom, Kind::Sundew];

    /// The four kinds asleep in a row (rolled over or not), over a plain ground.
    fn sleepers(k: i32, roll: bool, hot: bool) -> Canvas {
        let mut s = Sc::new(40, 6, k, false, 30.0);
        s.cv.px.iter_mut().for_each(|p| *p = GROUND);
        for (j, kind) in KINDS.into_iter().enumerate() {
            let mut g = Sg { i: j, kind, x: 10.0 + 20.0 * j as f32, y: 20.0, t: 30.0, seed: j as u32, lf: Life::default(), alpha: 1.0, grip: 1.0, seat: Seat::Stand, spot: 0, rise: 0, face: 0, pass: 0, hot };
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
