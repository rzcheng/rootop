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
struct Sg { i: usize, kind: Kind, x: f32, y: f32, t: f64, seed: u32, lf: Life, alpha: f32, grip: f32, seat: Seat, pass: u8, /** in the bottom tier with the kilns at level 2 or more: it fans itself */ hot: bool }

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
                let f = if a.st == St::Hold { 0 } else { (((a.x + if a.dir == 0 { a.y } else { 0.0 }) / if a.k == Ek::Walk { 4.0 } else { 3.0 }).floor() as i64).rem_euclid(4) };
                let mut pz = STAND;
                if a.st == St::Hold { pz.gaze = a.dir as i8; } else { match a.k {
                    Ek::Walk => { let d = a.dir as i8; pz.gaze = d * 2; pz.tip = -d; pz.fl = if f == 1 { (d, 2) } else if f == 3 { (-d, 0) } else { (0, 0) }; pz.fr = if f == 3 { (d, 2) } else if f == 1 { (-d, 0) } else { (0, 0) }; pz.la = 120 + [0, 25, 0, -25][f as usize]; pz.ra = 60 + [0, 25, 0, -25][f as usize]; if f % 2 == 1 && k == 2 { y -= 1; } }
                    Ek::Climb => { pz.la = if f < 2 { 230 } else { 205 }; pz.ra = if f < 2 { -25 } else { -50 }; pz.fl = (0, if f < 2 { 2 } else { 0 }); pz.fr = (0, if f < 2 { 0 } else { 2 }); pz.up = true; }
                    Ek::Pole => { pz.la = 150; pz.ra = -75; pz.fl = (1, 2); pz.fr = (-1, 1); pz.mo = 1; }
                    Ek::Zip => { pz.la = 235; pz.ra = -55; } } }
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
                let g = Sg { i, kind, x: a.x, y: a.y, t: self.t, seed, lf: life(seed, self.t, k == 2, nap), alpha, grip: a.grip, seat: cx.sim.kind(a.room, a.spot), pass, hot };
                self.rw_parked(cx, &g);
            }
        }
    }

    /// blit a pose at the agent's feet moved by (dx, dy) std px (pass 0 only); returns the pose
    /// and where its right and left hands are (std px)
    fn put(&mut self, g: &Sg, pz: Pz, dx: f32, dy: f32) -> (std::rc::Rc<Act2>, (f32, f32), (f32, f32)) {
        let kf = self.k as f32; let (x, y) = (((g.x + dx) * kf).round() as i32, ((g.y + dy) * kf).round() as i32);
        let d = actor_s(g.kind, pz, self.k);
        if g.pass == 0 { d.blit(&mut self.cv, x, y, g.alpha); }
        let (rh, lh) = (((x + d.hand.0) as f32 / kf, (y + d.hand.1) as f32 / kf), ((x + d.lhand.0) as f32 / kf, (y + d.lhand.1) as f32 / kf));
        (d, rh, lh)
    }

    /// The life on top of a pose: breath, blinks (`blink`: may it blink now), the sprout, a
    /// glance toward `look` (-1, 1; 0: none), and a fidget when `fidget` allows it.
    fn alive(&self, g: &Sg, mut pz: Pz, blink: bool, look: i8, fidget: bool) -> Pz {
        let l = g.lf;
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
            Loop::Nap => self.do_nap(cx, g),
            Loop::Rest => self.do_idle(cx, g, a.dact),
            Loop::None => {}
        }
    }

    // ------------------------------------------------------------ waiting on you (the porch)
    /// Asks: rings a hand bell (raise, ring, hold, every 2 s; every 4 s after five minutes,
    /// every 6 s sitting down after ten). Your turn: holds a letter up beside its head, bobbing,
    /// waving it now and then. Young waits hop on their toes; old ones lean, then sit.
    fn do_wait(&mut self, cx: &Cx, g: &Sg) {
        let ag = &cx.ags[g.i]; let age = cx.wait_age(g.i); let c = age_c(age); let ask = ag.wk == Wk::Ask;
        let at_porch = cx.ats[g.i].room == R::Front;
        let (per, sit) = if age < 300.0 { (2.0, false) } else if age < 600.0 { (4.0, false) } else { (6.0, true) };
        let (n, u) = lp(g.t, per, g.seed, 10); let f = (u as f64 * per * 8.0) as i32;
        let ring = ask && (2..6).contains(&f);
        let mut pz = STAND; let (mut dx, mut dy) = (0.0, 0.0);
        if ask { pz.ra = if f < 2 { -40 - 20 * f as i16 } else if ring { if f % 2 == 0 { -84 } else { -74 } } else { -66 }; if ring { pz.mo = 1; } }
        else { pz.ra = if (n % 3 == 0) && f < 4 { if f % 2 == 0 { -50 } else { -62 } } else { -56 }; }
        if age < 60.0 && ((ask && ring && f % 2 == 0) || (!ask && (n % 2 == 0) && u < 0.15)) { dy = -1.0; }
        if (300.0..600.0).contains(&age) { pz.gaze = 1; pz.up = true; dx = 1.0; }
        if sit { pz.sit = true; dy = -3.0; pz.tip = 1; }
        let look = self.look_of(cx, g);
        pz = self.alive(g, pz, !ring, look, !ring && at_porch);
        if !at_porch { pz.up = true; }
        // just answered: a hop
        let (_, rh, _) = self.put(g, pz, dx, dy);
        let fade = if at_porch { (g.grip * 2.0).min(1.0) } else { 1.0 };
        if g.pass == 1 {
            if sit { self.crate_box(g.x, g.y); }
            // (held up in the raised hand, beside the head: never over a face)
            if ask { self.hand_bell(rh, if ring { if f % 2 == 0 { 1 } else { -1 } } else { 0 }, c, fade); }
            else { let bob = if (g.t * 1.2).fract() < 0.5 { 1.0 } else { 0.0 }; self.letter(rh.0, rh.1 - bob, c, fade); }
        }
        if g.pass == 2 && ring && f % 2 == 0 {
            // the ring: three amber ticks each side of the bell, on and off
            let (bx, by) = (rh.0 + 0.5, rh.1 - 3.0);
            for s in [-1.0f32, 1.0] { for (ox, oy) in [(3.5, -2.0), (4.5, 0.0), (3.5, 2.0)] { self.fpx(bx + s * ox, by + oy, c); } }
        }
    }
    /// A hand bell held up in the hand at `h` (std px): a short wooden handle from the hand, the
    /// bell over it, 5 std px wide and 4 tall, dark bronze, a 1 px amber rim at its mouth and a
    /// clapper that swings `sh`.
    fn hand_bell(&mut self, h: (f32, f32), sh: i32, c: Rgb, fade: f32) {
        const BRONZE: [Rgb; 3] = [hx(0x4a3820), hx(0x6a5030), hx(0x8a6a40)];
        let (x, y) = (h.0.round() as i32, h.1.round() as i32 - 1);
        // the handle, in the fist
        self.ra(x, y - 1, x + 1, y + 1, WOOD[3], fade);
        // the bell, mouth down over the handle: crown, shoulder, waist, the flared mouth
        let b = y - 2; let bx = x + sh;
        for (j, (l, r)) in [(-1, 1), (-2, 2), (-2, 2), (-3, 3)].iter().enumerate() {
            let yy = b - 3 + j as i32;
            self.ra(bx + l, yy, bx + r, yy + 1, BRONZE[1], fade);
            self.ra(bx + l, yy, bx + l + 1, yy + 1, BRONZE[2], fade);
            self.ra(bx + r - 1, yy, bx + r, yy + 1, BRONZE[0], fade);
        }
        self.ra(bx - 3, b + 1, bx + 3, b + 2, c, fade);
        // the clapper, swinging under the mouth
        self.ra(bx - sh, b + 2, bx - sh + 1, b + 3, BRONZE[0], fade);
    }
    /// A letter held up by its corner in the hand at `h` (std px): up and out, so it never covers
    /// a face; an envelope 6 × 4, its flap, an amber wax seal.
    fn letter(&mut self, x: f32, y: f32, c: Rgb, fade: f32) {
        let (lx, ly) = (x.round() as i32, y.round() as i32 - 5);
        self.ra(lx, ly, lx + 6, ly + 4, PAPER, fade); self.ra(lx, ly + 3, lx + 6, ly + 4, PAPER_SH, fade);
        for (dx, dy) in [(0, 0), (1, 1), (4, 1), (5, 0)] { self.ra(lx + dx, ly + dy, lx + dx + 1, ly + dy + 1, PAPER_SH, fade); }
        self.ra(lx + 2, ly + 2, lx + 4, ly + 3, c, fade);
        // (the corner in the fist)
        self.ra(lx, ly + 4, lx + 1, ly + 5, PAPER_SH, fade);
    }
    /// a crate to sit on
    fn crate_box(&mut self, x: f32, y: f32) { let (x, y) = (x as i32, y as i32); self.r(x - 4, y - 3, x + 5, y, WOOD[1]); self.r(x - 4, y - 3, x + 5, y - 2, WOOD[3]); self.r(x - 4, y - 1, x + 5, y, WOOD[0]); }
    /// a small green check over a head
    fn check(&mut self, x: f32, y: f32) { for (dx, dy) in [(-1.5, 0.0), (-1.0, 0.5), (-0.5, 1.0), (0.0, 0.5), (0.5, 0.0), (1.0, -0.5), (1.5, -1.0)] { self.fpx(x + dx, y + dy, CHECK); if self.k == 1 { break; } } if self.k == 1 { self.p1(x as i32 - 1, y as i32, CHECK); self.p1(x as i32, y as i32 + 1, CHECK); self.p1(x as i32 + 1, y as i32, CHECK); self.p1(x as i32 + 2, y as i32 - 1, CHECK); } }

    /// The wait chips: the ticket's number and how long, in the age's colour. At the porch one
    /// rail over the heads (left to right in seat order, a cell apart: an age that would collide
    /// is dropped, the number kept); on the way there, over its head.
    fn rw_wait_chips(&mut self, cx: &Cx) {
        let tk = tickets(cx); let mid = rwz_mid();
        let mut porch: Vec<(f32, usize, f64)> = vec![];
        let mut hall: Vec<(usize, f32, f32, f64)> = vec![];
        for (n, &i) in tk.iter().enumerate() {
            let a = &cx.ats[i]; let age = cx.wait_age(i);
            if a.st == St::Parked && a.room == R::Front {
                if cx.sim.kind(R::Front, a.spot) == Seat::Hall { hall.push((a.spot, a.x, a.y, age)); } else { porch.push((a.x, n + 1, age)); }
                continue;
            }
            let ly = ((a.y as i32 - 22).div_euclid(4)) * 4; let s = format!("{}", n + 1); let w = s.chars().count() as i32; let lx = ((a.x as i32 - w).div_euclid(2)) * 2;
            if !self.clash_n(lx, ly, w) { self.tp(lx, ly, &s, age_c(age), 0.75); }
        }
        let Some(q) = cx.rw.room(R::Front) else { return };
        porch.sort_by(|a, b| a.0.total_cmp(&b.0));
        // the rail: over the back row's sprouts, under the porch's board
        let ly = ((q.fy - 26).div_euclid(4)) * 4;
        // the hall: one chip, how many more wait in line, over the first of them
        if let Some(&(_, x, y, age)) = hall.iter().min_by_key(|h| h.0) {
            let s = format!("+{}", hall.len()); let hy = ((y as i32 - 18).div_euclid(4)) * 4; let lx = ((x as i32 - 2).div_euclid(2)) * 2;
            if !self.clash_n(lx, hy, 2) { self.tp(lx, hy, &s, age_c(age), 0.75); }
        }
        // with the ages where they all fit a cell apart, else the numbers alone (the board has
        // the oldest)
        let chip = |x: f32, s: String| { let w = s.chars().count() as i32; (((x as i32 - w).div_euclid(2)) * 2, w, s) };
        let long: Vec<_> = porch.iter().map(|&(x, n, age)| (chip(x, format!("{n} {}", age_s(age))), age)).collect();
        let fits = !mid && long.windows(2).all(|w| w[0].0.0 / 2 + w[0].0.1 + 1 < w[1].0.0 / 2);
        let rail: Vec<_> = if fits { long } else { porch.iter().map(|&(x, n, age)| (chip(x, format!("{n}")), age)).collect() };
        let mut end = i32::MIN;
        for ((lx, w, s), age) in rail { if lx / 2 <= end || self.clash_n(lx, ly, w) { continue; } self.tp(lx, ly, &s, age_c(age), 0.75); end = lx / 2 + w; }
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
        let (_, rh, lh) = self.put(g, pz, 0.0, 0.0);
        if g.pass == 1 {
            let mouth = (g.x + 5.0, g.y - 21.0);
            if has_tube && w >= e && w < e + 0.25 { let v = ((w - e) / 0.25) as f32; self.capsule(mouth.0, mouth.1 + v * (rh.1 - mouth.1)); }
            if held == 1 && w >= e + 0.25 { self.capsule(rh.0 - 0.5, rh.1 - 1.0); }
            if held == 2 { let (px, py) = ((rh.0 + lh.0) * 0.5 - 1.5, (rh.1 + lh.1) * 0.5 - 3.0); self.r(px as i32, py as i32, px as i32 + 3, py as i32 + 4, PAPER); for j in 0..2 { self.r(px as i32, py as i32 + 1 + j * 2, px as i32 + 2, py as i32 + 2 + j * 2, INKLINE); } }
            if held == 3 { let v = ((w - e - 2.2) / 0.4) as f32; let tgt = cx.rw.room(R::Web).map_or((lh.0, lh.1 - 6.0), |q| ((q.x0 + 27) as f32 + 8.0 * (g.seed % 3) as f32, (q.ceil + 10) as f32)); let (tx, ty) = (lh.0 + (tgt.0 - lh.0) * v, lh.1 + (tgt.1 - lh.1) * v); self.r(tx as i32, ty as i32, tx as i32 + 3, ty as i32 + 3, PAPER); }
        }
    }
    fn capsule(&mut self, x: f32, y: f32) { self.dot(x, y, OLD_BRASS[2]); self.dot(x, y + 1.0, OLD_BRASS[1]); }

    // ------------------------------------------------------------ the study
    /// Reading: in an armchair or at a lectern (or standing, a book in its hands), the eyes run
    /// along the lines (3 s), a page turns, and now and then it looks up from the book.
    fn do_read(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.t, 3.0, g.seed, 30); let w = u * 3.0;
        let (sit, dy) = match g.seat { Seat::Chair => (true, -3.0), _ => (false, 0.0) };
        let settle = (g.grip * 2.0).min(1.0); let dy = dy * settle;
        let mut pz = Pz { la: 25, ra: 155, sit: sit && settle > 0.5, gaze: if w < 0.6 { -1 } else if w < 1.2 { 0 } else if w < 1.8 { 1 } else { 0 }, ..STAND };
        let up = n % 5 == 0 && w > 1.8; if up { pz.up = true; pz.gaze = 0; }
        pz = self.alive(g, pz, true, 0, false);
        let (_, rh, lh) = self.put(g, pz, 0.0, dy);
        let (bx, by) = (((rh.0 + lh.0) * 0.5).round() as i32 - 2, ((rh.1 + lh.1) * 0.5).round() as i32 - 2);
        if g.pass == 1 { self.book(bx, by); }
        if g.pass == 2 && w >= 2.8 { let v = (w - 2.8) / 0.2; let fx = bx as f32 + 4.0 - v * 3.0; self.fpx(fx, by as f32 - 1.0 - (v * 3.14).sin(), WHITE); self.fpx(fx + 0.5, by as f32 - 1.0 - (v * 3.14).sin(), WHITE); }
        let _ = cx;
    }
    /// an open book, two tones, a dark spine
    fn book(&mut self, x: i32, y: i32) { self.r(x, y, x + 5, y + 2, PAPER); self.r(x + 3, y, x + 5, y + 2, PAPER_SH); self.r(x + 2, y, x + 3, y + 2, hx(0x7a3a32)); self.r(x, y + 2, x + 5, y + 3, hx(0x7a3a32)); }
    /// Thinking: at the slate it chalks a mark every 1.5 s, and every 6–9 s turns to you, hand
    /// at its chin, while dots rise; in a chair it sits back, hand at its chin, looking up.
    fn do_think(&mut self, cx: &Cx, g: &Sg) {
        let board = g.seat == Seat::Board;
        let (n, u) = lp(g.t, 7.5, g.seed, 40); let w = u * 7.5; let muse = !board || w > 6.0;
        let (sit, dy) = match g.seat { Seat::Chair => (true, -3.0), _ => (false, 0.0) };
        let settle = (g.grip * 2.0).min(1.0);
        let tick = board && !muse && (g.t * 8.0 / 12.0 + ah(g.seed, 41) as f64 * 12.0) as i64 % 12 < 2;
        let mut pz = if muse { Pz { ra: -30, sit: sit && settle > 0.5, up: true, gaze: 1, ..STAND } } else { Pz { ra: if tick { -100 } else if (g.t * 0.7 + ah(g.seed, 43) as f64).fract() < 0.5 { -80 } else { -60 }, up: true, gaze: 1, ..STAND } };
        if muse && n % 2 == 0 { pz.gaze = 0; pz.up = false; }
        pz = self.alive(g, pz, true, 0, false);
        let (_, rh, _) = self.put(g, pz, 0.0, dy * settle);
        if g.pass == 1 && board && !muse { // the chalk
            self.ln((rh.0, rh.1), (rh.0 + 0.6, rh.1 - 2.5), CHALK, 0.6); }
        if g.pass == 2 && muse { self.bubbles(g.x + 5.0, g.y + dy - 11.0, g.t + ah(g.seed, 42) as f64 * 3.0); }
        if g.pass == 2 && tick && self.k == 2 { self.fpx(rh.0 + 0.5, rh.1 - 3.0, WHITE); }
        let _ = cx;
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
        let dy = if stool { -6.0 * settle } else { 0.0 };
        let key = (g.t * 8.0 + ah(g.seed, 50) as f64 * 24.0) as i64; let col = key.rem_euclid(24); let ret = col >= 22;
        let mut pz = if ret { Pz { la: 120, ra: -30, gaze: -1, sit: stool && settle > 0.5, ..STAND } } else { Pz { la: if key % 2 == 0 { 30 } else { 42 }, ra: if key % 2 == 0 { 138 } else { 150 }, sit: stool && settle > 0.5, ..STAND } };
        if !stool { pz.la = 25; pz.ra = if key % 4 < 2 { 150 } else { 140 }; }
        pz = self.alive(g, pz, true, 0, false);
        self.put(g, pz, 0.0, dy);
        let (x, f) = (g.x.round() as i32, g.y.round() as i32);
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
        let (n, u) = lp(g.t, 1.6, g.seed, 60); let f = (u * 13.0) as i32; let look = n % 3 == 0 && u > 0.55;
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
        let (_, u) = lp(g.t, 2.0, g.seed, 70); let up = u < 0.5;
        let bees = bees_of(&cx.ags[g.i]); let hive = hive_at(cx.rw);
        let bx = (0..bees).map(|j| bee_at(g, j, bees, hive, g.t).0).fold(g.x, |m, b| if (b - g.x).abs() > (m - g.x).abs() { b } else { m });
        let mut pz = Pz { ra: if up { -40 } else { -20 }, la: if up { 200 } else { 220 }, gaze: if bx < g.x - 2.0 { -1 } else if bx > g.x + 2.0 { 1 } else { 0 }, up: true, ..STAND };
        pz = self.alive(g, pz, true, 0, false);
        let (_, rh, _) = self.put(g, pz, 0.0, 0.0);
        if g.pass == 1 { // the baton, beating time from the right hand
            let (tx, ty) = if up { (rh.0 + 2.5, rh.1 - 3.5) } else { (rh.0 + 4.0, rh.1 - 1.5) };
            self.ln((rh.0, rh.1), (tx, ty), hx(0xe8e0d0), 0.5); self.fpx(rh.0, rh.1, WOOD[1]); }
        if g.pass == 2 { for j in 0..bees { let (x, y) = bee_at(g, j, bees, hive, g.t); self.rw_bee(x, y, g.t + j as f64 * 0.13); } }
    }

    // ------------------------------------------------------------ the engine
    /// Commands: stokes the fire (1.4 s): bends to the coal, swings, throws at its firebox door
    /// (a crimson flash, a puff of smoke); past 75% CPU it wipes its brow now and then.
    fn do_stoke(&mut self, cx: &Cx, g: &Sg) {
        let (n, u) = lp(g.t, 1.4, g.seed, 80); let f = (u * 11.0) as i32;
        let hot = cx.m.cpu > 0.75; let wipe = hot && n % 6 == 0 && f < 3;
        let mut pz = match f { 0..=3 => Pz { la: 140, ra: 150, gaze: -1, sq: if self.k == 2 { 2 } else { 1 }, ..STAND }, 4 | 5 => Pz { la: 70, ra: 15, gaze: 1, ..STAND }, 6 | 7 => Pz { la: 20, ra: -10, gaze: 1, mo: 1, ..STAND }, _ => Pz { la: 120, ra: 75, ..STAND } };
        if wipe { pz = Pz { la: -100, ra: 70, shut: true, ..STAND }; }
        pz = self.alive(g, pz, !(6..8).contains(&f), 0, false);
        let (_, rh, lh) = self.put(g, pz, 0.0, 0.0);
        let door = (g.x + 7.5, g.y - 7.0);
        if g.pass == 1 && !wipe {
            // the shovel: the shaft through both hands, the blade past the right one
            let (dx, dy) = (rh.0 - lh.0, rh.1 - lh.1); let l = dx.hypot(dy).max(0.5); let (ux, uy) = (dx / l, dy / l);
            let (ax, ay, bx, by) = if f <= 3 { (rh.0 + 1.0, rh.1 - 1.0, g.x - 4.5, g.y - 1.0) } else { (lh.0 - ux, lh.1 - uy, rh.0 + ux * 2.5, rh.1 + uy * 2.5) };
            self.ln((ax, ay), (bx, by), WOOD[3], 0.6); self.r(bx as i32 - 1, by as i32 - 1, bx as i32 + 1, by as i32 + 1, STEEL[2]);
            if (2..6).contains(&f) { self.p1(bx as i32, by as i32 - 1, hx(0x2a2a2e)); }
        }
        if g.pass == 2 {
            if (6..8).contains(&f) { for j in 0..3 { let v = (f - 6) as f32 * 0.5 + j as f32 * 0.2; self.fpx(rh.0 + 1.0 + v * (door.0 - rh.0 - 1.0), rh.1 + v * (door.1 - rh.1), hx(0x2a2a2e)); } }
            // (a firebox only in the engine: elsewhere the coal goes down the bench's chute)
            if (7..9).contains(&f) && g.seat == Seat::Stoke { self.ra(door.0 as i32 - 2, door.1 as i32 - 3, door.0 as i32 + 3, door.1 as i32 + 3, FLASH, 0.28); }
            if f >= 8 { let v = (f - 8) as f32 / 3.0; self.fpa(door.0, door.1 - 4.0 - v * 4.0, SMOKE, 0.5 * (1.0 - v)); self.fpa(door.0 + 0.5, door.1 - 4.5 - v * 4.0, SMOKE, 0.4 * (1.0 - v)); }
            if wipe { self.fpx(g.x - 4.5, g.y - 8.0 + f as f32, hx(0xa8d8f0)); }
        }
    }

    // ------------------------------------------------------------ resting
    /// Idle at the hot spring: soaking (eyes mostly shut, a towel on its head, rings on the
    /// water), at the rim kicking its feet, or on a rock at its pastime: juggling, folding and
    /// throwing paper planes, or twisting a cube.
    fn do_idle(&mut self, cx: &Cx, g: &Sg, act: Act) {
        let towel = [hx(0xe06a6a), hx(0xe8e0d0), hx(0x6aa0d8)][(g.seed % 3) as usize];
        match g.seat {
            Seat::Water => {
                let (n, u) = lp(g.t, 10.0, g.seed, 90); let dunk = n % 3 == 0 && u > 0.8;
                let mut pz = Pz { sit: true, shut: (g.t * 0.2 + ah(g.seed, 91) as f64).fract() < 0.7, la: 150, ra: 30, ..STAND };
                pz = self.alive(g, pz, false, self.look_of(cx, g), false);
                let (d, _, _) = self.put(g, pz, 0.0, if dunk { 2.0 } else { 1.0 });
                let ty = (g.y * self.k as f32 + d.head as f32) / self.k as f32 + if dunk { 3.0 } else { 2.0 };
                if g.pass == 1 { let (tx0, ty) = (g.x as i32 - 3, ty as i32); self.r(tx0, ty, tx0 + 7, ty + 2, towel); self.r(tx0 + 1, ty - 1, tx0 + 6, ty, mix(towel, WHITE, 0.3)); }
                if g.pass == 2 { let (_, v) = lp(g.t, 3.0, g.seed, 92); let r = 1.5 + v * 2.0; let wy = g.y - 4.0; for j in 0..10 { let a = j as f32 / 10.0 * 6.283; self.fpa(g.x + a.cos() * r, wy + a.sin() * r * 0.3, hx(0x9ad0c8), 0.5 * (1.0 - v)); }
                    if dunk { for j in 0..2 { let v = ((u - 0.8) * 5.0 + j as f32 * 0.4).fract(); self.fpa(g.x + 1.0 + j as f32, wy - v * 3.0, hx(0xc8f0f0), 1.0 - v); } } }
            }
            Seat::Edge => {
                let kick = ((g.t * 2.0 + ah(g.seed, 93) as f64) as i64) % 2 == 0;
                let mut pz = Pz { la: 150, ra: 30, fl: (0, if kick { 1 } else { 0 }), fr: (0, if kick { 0 } else { 1 }), ..STAND };
                pz = self.alive(g, pz, true, self.look_of(cx, g), self.fidget_ok(cx, g));
                self.put(g, pz, 0.0, -3.0);
                if g.pass == 2 { let sx = g.x + if kick { -2.0 } else { 1.0 }; self.fpa(sx, g.y - 4.0, hx(0xc8f0f0), 0.8); self.fpa(sx + 0.5, g.y - 4.5, hx(0xc8f0f0), 0.6); }
            }
            Seat::Mat => self.do_nap(cx, g),
            _ => match act {
                Act::Juggle => {
                    let (_, u) = lp(g.t, 1.2, g.seed, 94); let lft = u < 0.5;
                    let mut pz = Pz { sit: g.seat == Seat::Rock, la: if lft { -10 } else { 15 }, ra: if lft { 165 } else { 190 }, up: true, ..STAND };
                    let top = (0..3).map(|j| ball(u + j as f32 / 3.0)).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap(); pz.gaze = if top.0 < -1.0 { -1 } else if top.0 > 1.0 { 1 } else { 0 };
                    pz = self.alive(g, pz, true, 0, false);
                    let dy = if g.seat == Seat::Rock { -4.0 } else { 0.0 }; self.put(g, pz, 0.0, dy);
                    if g.pass == 2 { for (j, c) in [hx(0xe06a6a), hx(0x6aa0d8), hx(0xe8d070)].iter().enumerate() { let (bx, by) = ball(u + j as f32 / 3.0); self.dot(g.x + bx, g.y + dy - 6.0 + by, *c); } }
                }
                Act::Plane => {
                    let (n, u) = lp(g.t, 6.0, g.seed, 95); let w = u * 6.0;
                    let mut pz = if w < 2.0 { Pz { la: 25, ra: 155, mo: 2, ..STAND } } else if w < 2.3 { Pz { ra: -60, mo: 1, ..STAND } } else { Pz { up: true, ..STAND } };
                    pz.sit = g.seat == Seat::Rock;
                    let q = cx.rw.room(cx.ats[g.i].room); let (x0, x1) = q.map_or((g.x - 40.0, g.x + 40.0), |q| (q.x0 as f32 + 6.0, q.x1 as f32 - 6.0));
                    let dir = if (g.x - x0) > (x1 - g.x) { -1.0 } else { 1.0 }; let span = if dir < 0.0 { g.x - x0 - 4.0 } else { x1 - g.x - 4.0 };
                    let v = ((w - 2.3) / 3.0).clamp(0.0, 1.0); let (px, py) = (g.x + dir * (4.0 + span * v), g.y - 12.0 + v * 9.0 + (v * 9.0).sin() * 1.5);
                    if w >= 2.3 { pz.gaze = if dir < 0.0 { -1 } else { 1 }; }
                    pz = self.alive(g, pz, true, 0, false);
                    let dy = if g.seat == Seat::Rock { -4.0 } else { 0.0 }; self.put(g, pz, 0.0, dy);
                    if g.pass == 1 && w < 2.0 { let s = (w / 2.0 * 3.0) as i32 + 1; let (cx0, cy0) = (g.x as i32, (g.y + dy) as i32 - 4); self.r(cx0 - s / 2, cy0, cx0 - s / 2 + s, cy0 + 1, PAPER); }
                    if g.pass == 2 && w >= 2.3 && w < 5.6 { self.plane(px, py, dir); }
                    if g.pass == 2 && w >= 5.3 && w < 6.0 { let r = (w - 5.3) * 4.0; for j in 0..8 { let a = j as f32 / 8.0 * 6.283; self.fpa(px + a.cos() * r, g.y - 4.0 + a.sin() * r * 0.3, hx(0x9ad0c8), 0.6 * (1.0 - (w - 5.3) / 0.7)); } }
                    let _ = n;
                }
                _ => {
                    // a cube: four twists, then (now and then) solved, with a little hop
                    let (n, u) = lp(g.t, 2.4, g.seed, 96); let tw = (u * 4.0) as i32; let solved = n % 4 == 3 && u > 0.75;
                    let mut pz = Pz { la: 25, ra: if tw % 2 == 0 { 155 } else { 145 }, mo: if solved { 1 } else { 2 }, sit: g.seat == Seat::Rock, ..STAND };
                    pz = self.alive(g, pz, true, 0, false);
                    let dy = if g.seat == Seat::Rock { -4.0 } else { 0.0 } - if solved && u > 0.85 { 1.0 } else { 0.0 }; self.put(g, pz, 0.0, dy);
                    if g.pass == 1 { let cols = [hx(0xe06a6a), hx(0x6aa0d8), hx(0xe8d070), hx(0x6ac86a), hx(0xf0f0f0)]; let (cx0, cy0) = (g.x as i32 - 1, (g.y + dy) as i32 - 4);
                        for yy in 0..3 { for xx in 0..3 { let c = if solved { cols[0] } else { cols[((xx + yy * 2 + tw + (n as i32)) % 5) as usize] }; self.p1(cx0 + xx, cy0 + yy, c); } } }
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
            let berth = if upper { 15.0 } else { 4.0 }; let settle = g.grip.min(1.0); let dy = -berth * settle + 2.0;
            if settle > 0.95 { self.lie(cx, g, berth, breath, roll); return; }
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
    /// the pillow at the left with its eyes shut, its sprout flat along the pillow; the blanket a
    /// hump over the body from the shoulder to the feet, rising with each breath (3.2 s). Rolling over, the hump
    /// shifts and the head turns away; on a hot night (level 2 up) the blanket is kicked down to
    /// the knees, a foot out.
    fn lie(&mut self, cx: &Cx, g: &Sg, berth: f32, breath: bool, roll: bool) {
        let yb = (g.y - berth).round(); let x = g.x.round();
        let (base, ..) = body_of(g.kind);
        let (cap, sprout) = match g.kind { Kind::Marigold => (hx(0xF08A3A), true), Kind::Flytrap => (hx(0xE8707A), true), Kind::Mushroom => (hx(0x7A70E0), false), Kind::Sundew => (hx(0xD85A6A), true) };
        let (hx0, hy0) = (x - 4.5, yb - 4.0);
        let hot = cx.m.heat >= 2.0 && !self.calm; let sh = if roll { 2.0 } else { 0.0 };
        if g.pass == 0 {
            // the body under the blanket, then the head on the pillow
            self.ell(x + 2.0 + sh, yb - 2.2, 6.2, 2.3, &|_, ny, _, _, _| Some(if ny > 0.45 { mix(base, INK, 0.25) } else { base }));
            if hot { self.ell(x + 8.6 + sh, yb - 1.4, 1.3, 1.1, &|_, _, _, _, _| Some(mix(base, INK, 0.15))); }
            self.ell(hx0, hy0, 3.4, 3.1, &|nx, ny, d, _, _| Some(if d > 0.86 && nx + ny > 0.3 { mix(base, INK, 0.35) } else if nx + ny < -0.6 { mix(base, WHITE, 0.25) } else { base }));
            // its crown, lying toward the pillow's end (the other way while it rolls)
            let cs = if roll { 1.0 } else { -1.0 };
            self.ell(hx0 + cs * 2.4, hy0 - 0.4, 1.5, 3.0, &|nx, _, _, _, _| (nx * cs > -0.2).then_some(cap));
            if sprout { let sx = hx0 + cs * 3.6; for j in 0..2 { self.fpx(sx + cs * j as f32 * 0.5, hy0 - 2.6 + j as f32 * 0.5, hx(0x6aa84a)); } self.fpx(sx + cs * 1.0, hy0 - 2.8, hx(0x8acb6a)); }
            if !roll {
                // shut eyes: two short dashes; a blush under them
                let ey = hy0 - 0.2;
                for ex in [hx0 - 1.6, hx0 + 0.9] { self.fpx(ex, ey, INK); self.fpx(ex + 0.5, ey, INK); }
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

/// What an agent does where it is parked.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Loop { Wait, Scope, Wire, Read, Think, Write, Hammer, Conduct, Stoke, Nap, Rest, None }
/// At work the furniture says what it does, then (where a room is shared, as the merged rooms of
/// the smaller layout are) its activity.
fn loop_of(seat: Seat, act: Act, ac: Ac) -> Loop {
    match act {
        Act::Wait => Loop::Wait,
        Act::Nap => Loop::Nap,
        Act::Empty => Loop::None,
        Act::Work => match (seat, ac) {
            (Seat::Scope, _) => Loop::Scope,
            (Seat::Wire, _) => Loop::Wire,
            (Seat::Chair, Ac::Think) | (Seat::Board, _) => Loop::Think,
            (Seat::Chair | Seat::Lectern, _) => Loop::Read,
            (Seat::Stool, _) | (Seat::Bench, Ac::Write) => Loop::Write,
            (Seat::Bench, Ac::Run) => Loop::Stoke,
            (Seat::Bench, Ac::Deleg) => Loop::Conduct,
            (Seat::Bench, _) => Loop::Hammer,
            (Seat::Table, _) => Loop::Conduct,
            (Seat::Stoke, _) => Loop::Stoke,
            (_, Ac::Web) => Loop::Wire,
            (_, Ac::Read) => Loop::Read,
            (_, Ac::Think) => Loop::Think,
            (_, Ac::Write) => Loop::Write,
            (_, Ac::Run) => Loop::Stoke,
            (_, Ac::Deleg) => Loop::Conduct,
            _ => Loop::Hammer,
        },
        _ => Loop::Rest,
    }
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
    let (ax, ay) = (g.x + 2.0, g.y - 13.0); let m = (1.0 - (p * std::f32::consts::TAU).cos()) * 0.5;
    (hive.0 + (ax - hive.0) * m, hive.1 + (ay - hive.1) * m + (p * std::f32::consts::TAU * 2.0).sin() * 3.0)
}

#[cfg(test)]
mod loop_tests {
    use super::*;
    const ACS: [Ac; 7] = [Ac::None, Ac::Think, Ac::Read, Ac::Write, Ac::Run, Ac::Web, Ac::Deleg];

    /// Each work room of the full layout has its own loop (what its furniture is for), the study
    /// two (reading, thinking); the merged rooms of the smaller one still show what each does.
    #[test]
    fn rooms_have_their_own_loops() {
        let rw = rw_full(56);
        let mut home: Vec<(R, Loop)> = vec![];
        for q in &rw.rooms {
            let ls: std::collections::HashSet<Loop> = q.kinds.iter().flat_map(|k| ACS.iter().map(move |ac| loop_of(*k, Act::Work, *ac))).collect();
            match q.r {
                R::Front => assert!(q.kinds.iter().all(|k| loop_of(*k, Act::Wait, Ac::None) == Loop::Wait)),
                R::Lounge => assert!(q.kinds.iter().all(|k| loop_of(*k, Act::Juggle, Ac::None) == Loop::Rest)),
                R::Dorm => assert!(q.kinds.iter().all(|k| loop_of(*k, Act::Nap, Ac::None) == Loop::Nap && matches!(k, Seat::Bunk(_)))),
                R::Study => assert!(ls.contains(&Loop::Read) && ls.contains(&Loop::Think), "the study reads and thinks"),
                _ => {}
            }
            if !matches!(q.r, R::Front | R::Lounge | R::Dorm) {
                let l = loop_of(q.kinds[0], Act::Work, Ac::None);
                assert!(!home.iter().any(|h| h.1 == l), "{:?} shares its loop {l:?} with {:?}", q.r, home.iter().find(|h| h.1 == l));
                home.push((q.r, l));
            }
        }
        assert_eq!(home.len(), 6);
        // merged rooms: what an agent does follows its activity where the furniture is shared
        let rw = rw_mid(48);
        for q in &rw.rooms {
            let ls: std::collections::HashSet<Loop> = q.kinds.iter().flat_map(|k| ACS.iter().map(move |ac| loop_of(*k, Act::Work, *ac))).collect();
            if matches!(q.r, R::Study | R::Shop) { assert!(ls.len() >= 3, "{:?}: {ls:?}", q.r); }
        }
        let st = rw.room(R::Study).unwrap();
        let stand = st.kinds.iter().position(|k| *k == Seat::Stand).expect("the merged study has standing room");
        for (ac, l) in [(Ac::Web, Loop::Wire), (Ac::Deleg, Loop::Conduct), (Ac::Read, Loop::Read), (Ac::Think, Loop::Think)] { assert_eq!(loop_of(st.kinds[stand], Act::Work, ac), l); }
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

    /// Poses to look at (ignored): `WORKS_OUT=dir cargo test --release pose_sheet -- --ignored`
    /// writes every loop's poses for each kind, HD and standard, 4× up.
    #[test]
    #[ignore]
    fn pose_sheet() {
        let Ok(dir) = std::env::var("WORKS_OUT") else { return };
        let poses: Vec<Pz> = vec![STAND, Pz { ra: -80, ..STAND }, Pz { ra: -100, la: 120, ..STAND }, Pz { la: 220, ra: -40, ..STAND }, Pz { la: 200, ra: -20, ..STAND },
            Pz { ra: -110, ..STAND }, Pz { ra: 20, ..STAND }, Pz { la: -90, ra: -90, shut: true, mo: 1, ..STAND }, Pz { la: 30, ra: 150, ..STAND }, Pz { la: 42, ra: 138, ..STAND },
            Pz { la: 140, ra: 150, ..STAND }, Pz { la: 20, ra: -10, ..STAND }, Pz { sit: true, ..STAND }, Pz { la: 60, ra: 120, ..STAND }];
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
