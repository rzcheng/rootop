// Short scenes between two workers with nothing to do who sit side by side: a chat, a drink, a
// berry tossed to and fro, a splashing match, a firefly in a jar.
//
// Only the truly idle take part: parked in a seat, resting, with nothing wrong, nothing to do
// and nobody to wait for. The moment either of them is anything else the scene is over: it
// leaves by `level`, in a third of a second, while whoever was called away is already getting up.
// Nobody ever leaves their seat for a scene (they lean, and the lean is scaled by `level`), so
// there is nowhere to come back from, and the new state is shown as soon as it would have been.
//
// Who and when: one scene in a room at a time, two in the whole underground, a rest in between.
// A pair is picked when a scene starts and kept (by id) until it ends, so fresh data never
// reshuffles it; the pair that has played least goes next.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Duet { Chat, Drink, Toss, Splash, Show }
const DUETS: [Duet; 5] = [Duet::Chat, Duet::Drink, Duet::Toss, Duet::Splash, Duet::Show];
impl Duet {
    fn secs(self) -> f64 { match self { Duet::Chat => 8.5, Duet::Drink => 8.4, Duet::Toss => 9.4, Duet::Splash => 8.4, Duet::Show => 9.0 } }
    /// do these two seats hold it? (a splashing match needs somebody in the water and the other by it)
    fn fits(self, a: Seat, b: Seat) -> bool { let by = |s| matches!(s, Seat::Water | Seat::Edge | Seat::Rock); self != Duet::Splash || (by(a) && by(b) && (a == Seat::Water || b == Seat::Water)) }
}

/// A scene under way: who (the one on the left first), where they sit, when it began and when it
/// was cut short or done.
#[derive(Clone, Debug)]
struct Duo { ids: [&'static str; 2], i: [usize; 2], k: Duet, room: R, at: [(f32, f32); 2], seats: [Seat; 2], kinds: [Kind; 2], t0: f64, end: f64 }
impl Duo {
    /// how far into it they are, 0 to 1: it comes in over 0.45 s and goes in 0.35
    /// (from wherever it had got to)
    fn level(&self, t: f64) -> f32 { sstep(((t.min(self.end) - self.t0) / 0.45).clamp(0.0, 1.0) as f32) * (1.0 - sstep(((t - self.end) / DUO_OUT).clamp(0.0, 1.0) as f32)) }
}
const DUO_OUT: f64 = 0.35;

/// What the scenes keep between frames.
#[derive(Default)]
struct Duos { on: Vec<Duo>, /** when each room may have its next */ rest: std::collections::BTreeMap<R, f64>, /** how often each pair has played, and what last */ played: std::collections::HashMap<[&'static str; 2], (u32, Duet)>, count: u32, last: f64 }
impl Duos {
    /// may agent `i` be in a scene?
    fn free(sim: &Sim, ags: &[Ag], ats: &[At], i: usize) -> bool {
        let (Some(a), Some(g)) = (ats.get(i), ags.get(i)) else { return false };
        a.st == St::Parked && a.act == a.dact && a.act.idle() && a.grip >= 1.0 && matches!(g.prob, Prob::No) && !matches!(sim.kind(a.room, a.spot), Seat::Mat | Seat::Bunk(_)) && a.room != R::Out
    }
    /// One frame on: ends what must end, starts what may start.
    fn step(&mut self, rw: &Rw, sim: &Sim, ags: &[Ag], ats: &[At], t: f64, calm: bool) {
        if calm || t < self.last || self.last == 0.0 { self.on.clear(); self.rest.clear(); }
        self.last = t; if calm { return; }
        let find = |id: &str| ags.iter().position(|a| a.s.id == id).unwrap_or(usize::MAX);
        for d in &mut self.on {
            d.i = d.ids.map(find);
            let fine = (0..2).all(|j| Duos::free(sim, ags, ats, d.i[j]) && ats[d.i[j]].room == d.room && (ats[d.i[j]].x, ats[d.i[j]].y) == d.at[j]);
            if !fine { d.end = d.end.min(t); }
        }
        let rest = &mut self.rest;
        self.on.retain(|d| { let go = t < d.end + DUO_OUT; if !go { rest.insert(d.room, t + 4.0 + 8.0 * ah(seed_of(d.ids[0]), (d.t0 * 4.0) as i64) as f64); } go });
        for q in &rw.rooms {
            if self.on.len() >= 2 || self.on.iter().any(|d| d.room == q.r || t - d.t0 < 2.5) { continue; }
            let mut here: Vec<usize> = (0..ags.len()).filter(|&i| ats[i].st == St::Parked && ats[i].room == q.r).collect(); here.sort_by(|&a, &b| ats[a].x.total_cmp(&ats[b].x));
            // neighbours, both free, seated a while, near enough to reach
            let pairs: Vec<[usize; 2]> = here.windows(2).map(|p| [p[0], p[1]]).filter(|p| p.iter().all(|&i| Duos::free(sim, ags, ats, i) && ats[i].arr > 1.5) && { let (a, b) = (&ats[p[0]], &ats[p[1]]); (11.0..19.0).contains(&(b.x - a.x)) && (a.y - b.y).abs() < 6.0 }).collect();
            if pairs.is_empty() { continue; }
            let due = *self.rest.entry(q.r).or_insert(t + 1.5 + 3.0 * ah(seed_of(ags[pairs[0][0]].s.id), 110) as f64); if t < due { continue; }
            let p = *pairs.iter().min_by_key(|p| { let ids = p.map(|i| ags[i].s.id); (self.played.get(&ids).map_or(0, |x| x.0), seed_of(ids[0]) ^ seed_of(ids[1]).rotate_left(7)) }).unwrap();
            let ids = p.map(|i| ags[i].s.id); let seats = p.map(|i| sim.kind(ats[i].room, ats[i].spot)); let had = self.played.get(&ids).copied();
            let can: Vec<Duet> = DUETS.into_iter().filter(|k| k.fits(seats[0], seats[1]) && had.is_none_or(|h| h.1 != *k)).collect();
            let k = can[(ah(seed_of(ids[0]) ^ seed_of(ids[1]), self.count as i64 + 111) * can.len() as f32) as usize % can.len()];
            #[cfg(test)] let k = DUET.with(|d| d.get()).filter(|&j| DUETS[j].fits(seats[0], seats[1])).map_or(k, |j| DUETS[j]);
            self.played.insert(ids, (had.map_or(0, |h| h.0) + 1, k)); self.count += 1;
            self.on.push(Duo { ids, i: p, k, room: q.r, at: p.map(|i| (ats[i].x, ats[i].y)), seats, kinds: p.map(|i| kind_of(ags[i].s.agent)), t0: t, end: t + k.secs() });
        }
    }
}
#[cfg(test)]
thread_local! { static DUET: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) }; }
/// Every scene is number `k` (tests and sheets; None: as they come).
#[cfg(test)]
pub(crate) fn only_duet(k: Option<usize>) { DUET.with(|d| d.set(k)); }

/// where a turn-taking scene is: whose turn (0, 1; 2: both), how far through it (0..1), its number
fn turn_of(w: f32, ends: &[f32]) -> (usize, f32, usize) { let mut a = 0.0; for (n, &b) in ends.iter().enumerate() { if w < b { return (n % 2, (w - a) / (b - a), n); } a = b; } (2, (w - a).min(1.0), ends.len()) }
const SPLASH: [f32; 6] = [1.5, 2.8, 3.9, 4.9, 5.7, 6.5];
const TALK: [f32; 5] = [1.5, 2.9, 4.4, 5.6, 7.0];
const TOSS: f32 = 1.0;

impl Sc {
    /// How `me` (0 the left one, 1 the right) holds itself in scene `d`: the pose, and its lean
    /// (std px, toward the other; up).
    fn duo_pose(&self, d: &Duo, me: usize) -> (Pz, f32, f32) {
        let w = (self.t - d.t0).max(0.0) as f32; let one = 1.0 / self.k as f32; let fast = (w * 8.0) as i32 % 2 == 0; let slow = (w * 4.0) as i32 % 2 == 0;
        // the arm toward the other (0 straight at it, -90 up, 90 down) and the other arm
        let (mut near, mut far, mut pz, mut lean, mut up) = (50.0f32, 120.0f32, STAND, 0.0f32, 0.0f32);
        let laugh = |pz: &mut Pz, up: &mut f32| { pz.lid = 3; pz.mo = 3; pz.sq = if fast { 1 } else { 0 }; *up = if fast { one } else { 0.0 }; };
        match d.k {
            Duet::Chat => { let (who, u, n) = turn_of(w, &TALK);
                if who == 2 { laugh(&mut pz, &mut up); near = 20.0; }
                else if who == me { pz.mo = [1, 0, 2, 1, 0][(w * 7.0) as usize % 5]; near = if slow { -55.0 } else { -15.0 }; far = if n % 3 == 1 && !slow { 190.0 } else { 120.0 }; lean = (u * 6.0).min((1.0 - u) * 6.0).clamp(0.0, 1.0); pz.tip = if slow { 1 } else { -1 }; }
                else { near = 70.0; pz.sq = if (u * 4.0).fract() < 0.3 { 2 } else { 0 }; pz.up = n % 2 == 0; } }
            Duet::Drink => { let sip = (2.0..3.4).contains(&w) || (5.6..7.0).contains(&w); let clink = (0.9..1.7).contains(&w) || (4.5..5.3).contains(&w);
                near = -75.0; if clink { near = -70.0; lean = (((w - if w < 3.0 { 0.9 } else { 4.5 }) / 0.8) * std::f32::consts::PI).sin().max(0.0) * 0.8; up = one; }
                if sip { pz.lid = 3; pz.up = true; pz.sq = 1; near = -90.0; } else if (3.4..4.2).contains(&w) || w > 7.0 { pz.mo = 3; pz.lid = 3; pz.tip = if slow { 1 } else { -1 }; } }
            Duet::Toss => { let n = (w / TOSS) as usize; let u = (w / TOSS).fract(); near = -60.0;
                if n >= 8 { laugh(&mut pz, &mut up); if me == 0 { near = 10.0; pz.lid = 0; } else { pz.lid = 0; pz.up = true; near = -20.0; far = 200.0; } }
                else if n % 2 == me { if u < 0.2 { pz.sq = 2; } else if u < 0.45 { near = -95.0; up = one; pz.mo = 1; } else { pz.up = true; } } else { pz.up = u < 0.8; pz.mo = 1; if u > 0.85 { up = one; } } }
            Duet::Splash => { let (who, u, _) = turn_of(w, &SPLASH);
                if w > SPLASH[5] + 0.9 { laugh(&mut pz, &mut up); near = 10.0; far = 170.0; }
                else { let hit = who == me || who == 2; let u = if who == 2 { (w * 3.0).fract() } else { u };
                    if hit { near = if u < 0.2 { 45.0 } else if u < 0.32 { 5.0 } else if u < 0.6 { -50.0 } else { 20.0 }; far = if who == 2 { 200.0 } else { 120.0 }; lean = if (0.2..0.6).contains(&u) { 1.2 } else { 0.0 }; pz.mo = 1; pz.sq = if u < 0.2 { 2 } else { 0 }; }
                    if who != me && u > 0.45 { pz.shut = true; pz.mo = 1; near = -70.0; far = if fast { 170.0 } else { 190.0 }; lean = -1.0; pz.tip = if fast { 1 } else { -1 }; } } }
            Duet::Show => { let out = (2.2..6.8).contains(&w);
                if me == 0 { near = if w < 0.5 { 30.0 } else { -85.0 }; pz.mo = if out { 1 } else { 0 }; pz.up = w > 0.5; if w > 7.4 { laugh(&mut pz, &mut up); } }
                else { lean = sstep(((w - 0.6) / 0.6).clamp(0.0, 1.0)) * 1.2 * (1.0 - sstep(((w - 2.0) / 0.5).clamp(0.0, 1.0))); pz.mo = 1; pz.up = w > 0.7; near = 40.0;
                    if out { near = if w < 3.2 { -40.0 } else { 30.0 }; } if w > 7.2 { near = if fast { 5.0 } else { 45.0 }; pz.lid = 3; pz.mo = 3; up = if fast { one } else { 0.0 }; } }
                if out { let (bx, _) = self.firefly(d); let dx = bx - d.at[me].0; pz.gaze = if dx < -2.0 { -1 } else if dx > 2.0 { 1 } else { 0 }; } }
        }
        let s = if me == 0 { 1.0 } else { -1.0 }; let (near, far) = (near.round() as i16, far.round() as i16);
        if me == 0 { pz.ra = near; pz.la = far; pz.turn = 1; } else { pz.la = 180 - near; pz.ra = 180 - far; pz.turn = -1; }
        if pz.gaze == 0 && d.k != Duet::Show { pz.gaze = s as i8; }
        pz.sit = matches!(d.seats[me], Seat::Water | Seat::Rock);
        (pz, lean * s, -up)
    }
    /// how far agent `i` leans out of its seat for a scene it is in (std px)
    fn lean(&self, cx: &Cx, i: usize) -> (f32, f32) {
        let a = &cx.ats[i]; if a.st != St::Parked { return (0.0, 0.0); }
        cx.duos.iter().find_map(|d| d.i.iter().position(|&j| j == i).map(|me| { let (_, x, y) = self.duo_pose(d, me); let lv = d.level(self.t) * a.grip; (x * lv, y * lv) })).unwrap_or((0.0, 0.0))
    }
    /// where the near hand of `me` is (std px)
    fn duo_hand(&self, d: &Duo, me: usize, lv: f32) -> (f32, f32) {
        let (pz, dx, dy) = self.duo_pose(d, me); let a = doll(d.kinds[me], pz, Look::default(), self.k); let h = if me == 0 { a.hand } else { a.lhand }; let k = self.k as f32;
        (d.at[me].0 + dx * lv + h.0 as f32 / k, d.at[me].1 + dy * lv + h.1 as f32 / k + if d.seats[me] == Seat::Water { SOAK } else { 0.0 })
    }
    /// The firefly: out of the jar, twice round over both their heads, and back in.
    fn firefly(&self, d: &Duo) -> (f32, f32) {
        let w = (self.t - d.t0) as f32; let jar = (d.at[0].0 + 8.0, d.at[0].1 - if d.seats[0] == Seat::Edge { 16.0 } else { 14.0 });
        let mid = ((d.at[0].0 + d.at[1].0) / 2.0, d.at[0].1.min(d.at[1].1) - 22.0); let u = ((w - 2.2) / 4.6).clamp(0.0, 1.0); let a = u * std::f32::consts::TAU * 2.0 + 1.6; let on = sstep((u * 6.0).min((1.0 - u) * 6.0).clamp(0.0, 1.0));
        let p = (mid.0 + 13.0 * a.cos(), mid.1 + 2.5 * (a * 1.5).sin()); (jar.0 + (p.0 - jar.0) * on, jar.1 + (p.1 - jar.1) * on)
    }

    /// What they handle, over both of them: all of it fades with the scene.
    fn rw_duos(&mut self, cx: &Cx, light: bool) {
        if BARE.with(|b| b.get()) { return; }
        for d in cx.duos { let lv = d.level(self.t); if lv > 0.01 { self.rw_duo(d, lv, light); } }
    }
    fn rw_duo(&mut self, d: &Duo, lv: f32, light: bool) {
        let w = (self.t - d.t0).max(0.0) as f32; let one = 1.0 / self.k as f32; // (the top of a head, its petals with it)
        let top = |j: usize| d.at[j].1 - if d.seats[j] == Seat::Edge { 17.0 } else { 15.0 };
        match (d.k, light) {
            // what is said: little marks (dots, a leaf, a drop, a note, a star) that drift up
            // from between their faces, under their names, from whoever talks toward the other
            (Duet::Chat, true) => { let (who, u, n) = turn_of(w, &TALK); if who == 2 { return; } let s = if who == 0 { 1.0 } else { -1.0 }; let long = TALK[n] - if n == 0 { 0.0 } else { TALK[n - 1] };
                let mid = ((d.at[0].0 + d.at[1].0) / 2.0 + 0.5, (d.at[0].1 + d.at[1].1) / 2.0);
                for j in 0..2 { let v = (u * long - 0.1 - 0.6 * j as f32) / 0.75; if !(0.0..1.0).contains(&v) { continue; } let a = lv * (v * 6.0).min((1.0 - v) * 3.0).clamp(0.0, 1.0);
                    let (bx, by) = (((mid.0 + s * (v - 0.5)) / one).floor() * one, ((mid.1 - 9.0 - 7.0 * v) / one).floor() * one);
                    let (pat, c): (&[(i32, i32)], Rgb) = match (n * 2 + j + seed_of(d.ids[0]) as usize) % 5 { 0 => (&[(-1, 1), (1, 1)], hx(0xeef4f8)), 1 => (&[(0, 0), (1, 0), (-1, 1), (0, 1), (-1, 2)], hx(0xa4e08a)), 2 => (&[(0, 0), (-1, 1), (0, 1), (1, 1), (0, 2)], hx(0x9adcf8)), 3 => (&[(0, 0), (1, 0), (0, 1), (-1, 2), (0, 2)], hx(0xcfc0ff)), _ => (&[(0, 0), (-1, 1), (1, 1), (0, 2)], hx(0xffa8cc)) };
                    for &(x, y) in pat { self.fra(bx + x as f32, by + y as f32, bx + x as f32 + 1.0, by + y as f32 + 1.0, c, a); } } }
            // cups of something hot, their rims meeting; a tray floats between them
            (Duet::Drink, false) => {
                if d.seats.iter().all(|s| *s == Seat::Water) { let (mx, my) = ((d.at[0].0 + d.at[1].0) / 2.0, d.at[0].1 - 2.0 + if (self.t * 1.3).sin() > 0.2 { one } else { 0.0 }); self.fra(mx - 4.0, my, mx + 4.0, my + 1.0, hx(0x7a5a4c), lv); self.fra(mx - 4.0, my, mx + 4.0, my + one, hx(0xa07a68), lv); self.fra(mx - 1.5, my - 2.0, mx + 1.5, my, hx(0x5a9088), lv); self.fra(mx - 1.5, my - 2.0, mx + 0.5, my - 2.0 + one, hx(0x8ac0b4), lv); }
                for j in 0..2 { let (x, y) = self.duo_hand(d, j, lv); let s = if j == 0 { 1.0 } else { -1.0 }; let (x, y) = (x - 0.25 + s * 0.25, y - 2.0); self.fra(x - 1.0, y - 1.5, x + 1.5, y + 1.0, hx(0xbcd8d0), lv); self.fra(x - 1.0, y - 1.5, x + 1.5, y - 1.5 + one, hx(0x6a9a90), lv); self.fra(x + 1.5 - one, y - 1.0, x + 1.5, y + 1.0, hx(0x8ab0a6), lv);
                    let sip = (2.0..3.4).contains(&w) || (5.6..7.0).contains(&w); if !sip { for z in 0..2 { let u = (self.t * 0.8 + z as f64 * 0.5 + j as f64 * 0.3).fract() as f32; self.fpa(x + (u * 6.0 + j as f32).sin() * 0.8, y - 2.0 - u * 4.0, hx(0xe6f2f2), 0.6 * lv * (1.0 - u)); } } } }
            (Duet::Drink, true) => { for c in [1.3f32, 4.9] { let u = (w - c) / 0.35; if (0.0..1.0).contains(&u) { let (a, b) = (self.duo_hand(d, 0, lv), self.duo_hand(d, 1, lv)); let (x, y) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 - 2.5); for j in 0..6 { let (s, c) = (j as f32 * 1.047 + 0.5).sin_cos(); self.fpa(x + c * (1.0 + 3.0 * u), y + s * (1.0 + 2.5 * u), WHITE, lv * (1.0 - u)); } } } }
            // the berry: in the hand, over in an arc, at last onto the other's head
            (Duet::Toss, false) => {
                let n = ((w / TOSS) as usize).min(8); let u = if n == 8 { 1.0 } else { (w / TOSS).fract() }; let hand = |s: &Sc, j: usize, near: f32| { let mut pz = Pz { sit: matches!(d.seats[j], Seat::Water | Seat::Rock), ..STAND }; if j == 0 { pz.ra = near as i16; pz.turn = 1; } else { pz.la = 180 - near as i16; pz.turn = -1; } let a = doll(d.kinds[j], pz, Look::default(), s.k); let h = if j == 0 { a.hand } else { a.lhand }; (d.at[j].0 + h.0 as f32 * one, d.at[j].1 + h.1 as f32 * one - 1.5 + if d.seats[j] == Seat::Water { SOAK } else { 0.0 }) };
                let (from, to) = (n.min(7) % 2, 1 - n.min(7) % 2); let (a, mut b) = (hand(self, from, -60.0), hand(self, to, -60.0)); if n >= 7 { b = (d.at[to].0, top(to) - 1.5); }
                let v = ((u - 0.2) / 0.75).clamp(0.0, 1.0); let rise = if n == 7 { 11.0 } else { 8.0 + (n % 3) as f32 }; let mut p = (a.0 + (b.0 - a.0) * v, a.1 + (b.1 - a.1) * v - rise * 4.0 * v * (1.0 - v));
                if n == 8 { p.1 -= (((w - 8.0) * 9.0).sin().abs() * (1.0 - (w - 8.0) / 0.7).max(0.0)) * 1.5; }
                let (x, y) = ((p.0 / one).round() * one, (p.1 / one).round() * one); self.fra(x - 1.0, y - 1.0, x + 1.0, y + 1.0, hx(0x9a6ad0), lv); self.fra(x - 1.0, y - 1.0, x - 1.0 + one, y - 1.0 + one, hx(0xe0ccff), lv); if self.k == 2 { self.fpa(x + 0.5, y + 0.5, hx(0x6a42a0), lv); } self.fpa(x, y - 1.0 - one, hx(0x6ab04a), lv); }
            // sheets of water, one at a time, then everything at once
            (Duet::Splash, true) => {
                let n0 = turn_of(w, &SPLASH).2; for n in n0.saturating_sub(1)..=n0 { for who in 0..2 { if n < 6 && n % 2 != who { continue; }
                    let (a, b) = if n < 6 { (if n == 0 { 0.0 } else { SPLASH[n - 1] }, SPLASH[n]) } else { (SPLASH[5], SPLASH[5] + 0.33) }; let rounds = if n < 6 { 1 } else { 3 };
                    for r in 0..rounds { let go = a + (b - a) * (r as f32 + 0.28); let age = w - go; if !(0.0..0.75).contains(&age) { continue; } let s = if who == 0 { 1.0 } else { -1.0 }; let (x0, y0) = (d.at[who].0 + s * 6.0, d.at[who].1.max(d.at[1 - who].1) - 4.0);
                        for j in 0..22 { let h = |z: i32| hsh(j + (n * 3 + r) as i32 * 31 + who as i32 * 97, 120 + z); let (vx, vy) = (s * (9.0 + 17.0 * h(0)), -(16.0 + 22.0 * h(1))); let (x, y) = (x0 + vx * age, y0 + vy * age + 44.0 * age * age); if y > y0 + 1.5 || d.at.iter().zip(&d.seats).any(|(p, _)| (x + 0.5 - p.0).abs() < 6.5 && y > p.1 - 13.0 && y < p.1 - 3.0) { continue; } let al = lv * (1.0 - (age / 0.75).powi(3)) * 0.95;
                            if h(2) > 0.55 { self.fra(x, y, x + 1.0, y + 1.0, hx(0xd8f6f2), al); } else { self.fpa(x, y, hx(0xaee6e2), al); } }
                        // where it lands: foam and a ring
                        if age > 0.3 { let v = (age - 0.3) / 0.45; self.rw_ring((d.at[1 - who].0 - s * 5.0, y0 + 2.0), 2.0 + 6.0 * v, lv * 0.9 * (1.0 - v), (0, i32::MAX / 8, (y0 + 1.0) as i32, (y0 + 5.0) as i32)); } } } } }
            // the jar, held up; its light goes out with the firefly and comes back with it
            (Duet::Show, l) => {
                let (hx0, hy0) = self.duo_hand(d, 0, lv); let (x, y) = (hx0 + 0.5, hy0 - 1.0); let (fx, fy) = self.firefly(d); let out = (2.2..6.8).contains(&w); let pulse = 0.7 + 0.3 * (w * 5.0).sin();
                if !l { self.fra(x - 1.5, y - 4.0, x + 2.0, y, hx(0x8ab8b4), 0.65 * lv); self.fra(x - 1.5, y - 4.0, x - 1.5 + one, y, hx(0xd8f0ec), 0.9 * lv); self.fra(x - 1.0, y - 5.0, x + 1.5, y - 4.0, hx(0x8a6a5a), lv * if out { 0.0 } else { 1.0 }); }
                else { let (px, py) = if out { (fx, fy) } else { (x + (w * 3.0).sin() * 0.8, y - 2.0 + (w * 4.1).cos() * 0.8) }; let c = hx(0x9af8c8); self.glow(px, py, if out { 6.0 } else { 7.0 }, c, 0.22 * lv * pulse); self.fra(px - 0.5, py - 0.5, px + 0.5, py + 0.5, hx(0xe8fff0), lv); if self.k == 2 { let f = (w * 14.0) as i32 % 2; self.fpa(px - 1.0, py - 1.0 + f as f32 * 0.5, c, 0.8 * lv); self.fpa(px + 0.5, py - 1.0 + f as f32 * 0.5, c, 0.8 * lv); }
                    if out { for j in 1..7 { let q = Duo { t0: d.t0 + j as f64 * 0.07, ..d.clone() }; let (tx, ty) = self.firefly(&q); self.fpa(tx, ty, c, lv * 0.5 * (1.0 - j as f32 / 7.0)); } } } }
            _ => {}
        }
    }
}
