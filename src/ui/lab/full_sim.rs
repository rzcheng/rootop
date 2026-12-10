// ---------------------------------------------------------------- round 3: the world, and who walks where when
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ek { Walk, Climb, Pole, Zip }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
enum R { Front, Study, Press, Engine, Web, Meet, Shop, Lounge, Dorm, Out }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Nk { Track, Spot(R, usize), Off }
#[derive(Clone, Default)]
struct World { n: Vec<(f32, f32)>, nk: Vec<Nk>, e: Vec<(usize, usize, Ek, bool)>, spots: std::collections::HashMap<(R, usize), usize>, /** what each seat is for (Stand where not said) */ kinds: std::collections::HashMap<(R, usize), Seat>, cap: std::collections::HashMap<R, usize>, pours: Vec<usize>, gate: usize, bh: f32, bw: f32, pass: bool }
impl Default for Nk { fn default() -> Nk { Nk::Track } }
const BW: f32 = 25.5;
impl World {
    fn new(bh: f32) -> World { World { bh, bw: BW, ..Default::default() } }
    /// small walkers who may pass one another going opposite ways
    fn small(bw: f32, bh: f32) -> World { World { bh, bw, pass: true, ..Default::default() } }
    fn node(&mut self, x: i32, y: i32) -> usize { self.n.push((x as f32, y as f32)); self.nk.push(Nk::Track); self.n.len() - 1 }
    fn off(&mut self, x: i32, y: i32) -> usize { let i = self.node(x, y); self.nk[i] = Nk::Off; i }
    fn link(&mut self, a: usize, b: usize, k: Ek) { self.e.push((a, b, k, false)); }
    fn one(&mut self, a: usize, b: usize, k: Ek) { self.e.push((a, b, k, true)); }
    /// a room: its lane runs along `lane` from the door; each spot steps off the lane
    fn room(&mut self, r: R, door: usize, lane: i32, spots: &[(i32, i32)]) {
        let mut xs: Vec<i32> = spots.iter().map(|p| p.0).collect(); xs.sort(); xs.dedup();
        let dx = self.n[door].0 as i32; let mut ln: Vec<(i32, usize)> = xs.iter().map(|&x| (x, self.node(x, lane))).collect();
        ln.push((dx, if self.n[door].1 as i32 == lane { door } else { let q = self.node(dx, lane); self.link(door, q, Ek::Walk); q })); ln.sort();
        for w in ln.windows(2) { self.link(w[0].1, w[1].1, Ek::Walk); }
        for (i, p) in spots.iter().enumerate() { let n = self.node(p.0, p.1); self.nk[n] = Nk::Spot(r, i); let l = ln.iter().find(|l| l.0 == p.0).unwrap().1; self.link(l, n, Ek::Walk); self.spots.insert((r, i), n); }
        self.cap.insert(r, spots.len());
    }
    fn speed(k: Ek) -> f32 { match k { Ek::Walk => 62.0, Ek::Climb => 50.0, Ek::Pole => 76.0, Ek::Zip => 88.0 } }
    fn dur(&self, a: usize, b: usize, k: Ek) -> u32 { let d = (self.n[a].0 - self.n[b].0).hypot(self.n[a].1 - self.n[b].1) / World::speed(k); ((d * 16.0 - 0.01).ceil() as u32).max(1) }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Wh { Go, Hold, Put, Pour }
#[derive(Clone, Copy, Debug)]
struct Leg { t0: f64, t1: f64, a: usize, b: usize, k: Ek, w: Wh }
/// one recorded state change. `room`: None = only what it is doing changed, it stays put
#[derive(Clone, Copy, Debug)]
struct Ev { t: f64, room: Option<R>, pour: bool, act: Act, ac: Ac }
#[derive(Clone)]
struct Who { id: &'static str, start: Ev, evs: Vec<Ev> }
fn ev(t: f64, r: R, act: Act, ac: Ac) -> Ev { Ev { t, room: Some(r), pour: false, act, ac } }
#[derive(Clone, Copy, PartialEq, Debug)]
enum St { Parked, Walk, Hold, Pour, Out }
#[derive(Clone, Copy, Debug)]
struct At { x: f32, y: f32, k: Ek, dir: i32, st: St, room: R, spot: usize, act: Act, ac: Ac, dact: Act, dac: Ac, grip: f32, arr: f64, since: f64, pour: f32, go: R, leg: f32 }
struct Sim { w: World, q: Vec<Who>, legs: Vec<Vec<Leg>>, /// assigned home room after each event: (t, room, spot)
    asg: Vec<Vec<(f64, R, usize)>>, held: f64, late: usize }

const DT: f64 = 1.0 / 16.0;
const HORIZON: usize = 16 * 45;
impl Sim {
    fn start_node(w: &World, r: R, s: usize) -> usize { if r == R::Out { w.gate } else { w.spots[&(r, s)] } }
    fn pos(w: &World, ls: &[Leg], home: usize, t: f64) -> (f32, f32, bool) {
        let mut cur = home;
        for l in ls { if t < l.t0 { break; } if t < l.t1 { if l.w != Wh::Go { let n = w.n[l.a]; return (n.0, n.1, w.nk[l.a] == Nk::Track); } let u = ((t - l.t0) / (l.t1 - l.t0)) as f32; let (a, b) = (w.n[l.a], w.n[l.b]); let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u); return (x, y, true); } cur = l.b; }
        (w.n[cur].0, w.n[cur].1, w.nk[cur] == Nk::Track)
    }
    fn node_at(ls: &[Leg], home: usize, t: f64) -> usize { let mut c = home; for l in ls { if l.t0 <= t + 1e-9 { c = if t >= l.t1 - 1e-9 { l.b } else { l.a }; } } c }
    /// plan a walk that never touches anyone already walking; None if there is none within the horizon
    fn plan(w: &World, from: usize, t0: f64, to: usize, pour: bool, put: bool, occ: &[Vec<(f32, f32, i8)>]) -> Option<Vec<Leg>> {
        use std::{cmp::Reverse, collections::{BinaryHeap, HashMap}};
        let hit = |x: f32, y: f32, s: usize, d: i8| s >= occ.len() || occ[s].iter().any(|o| (o.0 - x).abs() < w.bw && (o.1 - y).abs() < w.bh && !(w.pass && d != 0 && o.2 == -d));
        let seg = |a: usize, b: usize, s0: usize, d: usize| -> bool { if a == b && w.nk[a] != Nk::Track { return true; } for s in 0..=d { let u = s as f32 / d as f32; if (s == 0 && w.nk[a] != Nk::Track) || (s == d && w.nk[b] != Nk::Track) { continue; } let (p, q) = (w.n[a], w.n[b]); let (x, y) = (p.0 + (q.0 - p.0) * u, p.1 + (q.1 - p.1) * u); if x < -13.0 { continue; } let d = if (q.1 - p.1).abs() > 0.5 { 0 } else { (q.0 - p.0).signum() as i8 * ((q.0 - p.0).abs() > 0.5) as i8 }; if hit(x, y, s0 + s, d) { return false; } } true };
        type K = (usize, usize, bool);
        let mut best: HashMap<K, u32> = HashMap::new(); let mut prev: HashMap<K, (K, Ek, Wh)> = HashMap::new(); let mut h = BinaryHeap::new();
        let s0: K = (from, if put { 6 } else { 0 }, !pour); best.insert(s0, 0); h.push(Reverse((0u32, s0)));
        while let Some(Reverse((c, u))) = h.pop() {
            if best[&u] < c { continue; }
            if u.0 == to && u.2 { let mut legs = vec![]; let mut k = u; while k != s0 { let (p, e, wh) = prev[&k]; legs.push(Leg { t0: t0 + p.1 as f64 * DT, t1: t0 + k.1 as f64 * DT, a: p.0, b: k.0, k: e, w: wh }); k = p; } if put { legs.push(Leg { t0, t1: t0 + 6.0 * DT, a: from, b: from, k: Ek::Walk, w: Wh::Put }); } legs.reverse(); return Some(legs); }
            if u.1 + 40 >= HORIZON { continue; }
            let mut go = |v: K, cost: u32, e: Ek, wh: Wh, best: &mut HashMap<K, u32>, prev: &mut HashMap<K, (K, Ek, Wh)>| { let nc = c + cost; if best.get(&v).map_or(true, |&b| nc < b) { best.insert(v, nc); prev.insert(v, (u, e, wh)); h.push(Reverse((nc, v))); } };
            // hold: free at a spot, a little dearer on the way
            let free = w.nk[u.0] != Nk::Track; if seg(u.0, u.0, u.1, 2) { go((u.0, u.1 + 2, u.2), if free { 2 } else { 3 }, Ek::Walk, Wh::Hold, &mut best, &mut prev); }
            if !u.2 && w.pours.contains(&u.0) && seg(u.0, u.0, u.1, 30) { go((u.0, u.1 + 30, true), 30, Ek::Walk, Wh::Pour, &mut best, &mut prev); }
            for &(a, b, k, one) in &w.e { for (f, g) in [(a, b), (b, a)] { if f != u.0 || (one && f == b) { continue; } if w.nk[g] != Nk::Track && g != to { continue; } let d = w.dur(f, g, k) as usize; if seg(f, g, u.1, d) { go((g, u.1 + d, u.2), d as u32, k, Wh::Go, &mut best, &mut prev); } } }
        }
        if std::env::var("LAB_DBG").is_ok() { let mut near: Vec<((i32, i32), usize)> = vec![]; for k in best.keys() { let p = (w.n[k.0].0 as i32, w.n[k.0].1 as i32); if let Some(q) = near.iter_mut().find(|q| q.0 == p) { q.1 = q.1.max(k.1) } else { near.push((p, k.1)) } } println!("   reached {near:?}"); for s in (0..700).step_by(60) { println!("   occ {s}: {:?}", occ.get(s)); } }
        None
    }
    fn occ(&self, me: usize, t0: f64) -> Vec<Vec<(f32, f32, i8)>> {
        (0..HORIZON).map(|s| { let t = t0 + s as f64 * DT; let mut v = vec![]; for (i, ls) in self.legs.iter().enumerate() { if i == me { continue; } let (x, y, on) = Sim::pos(&self.w, ls, self.home(i), t); if on && x > -13.0 { let x2 = Sim::pos(&self.w, ls, self.home(i), t + DT).0; let d = if (x2 - x).abs() > 0.3 { (x2 - x).signum() as i8 } else { 0 }; v.push((x, y, d)); } } v }).collect()
    }
    fn home(&self, i: usize) -> usize { Sim::start_node(&self.w, self.asg[i][0].1, self.asg[i][0].2) }
    /// what seat `s` of room `r` is for
    fn kind(&self, r: R, s: usize) -> Seat { self.w.kinds.get(&(r, s)).copied().unwrap_or(Seat::Stand) }
    /// a free seat in `r`, the one that suits `act`/`ac` best (then the room's own order)
    fn free_for(&self, me: usize, r: R, t: f64, act: Act, ac: Ac) -> Option<usize> {
        if r == R::Out { return Some(0); }
        (0..*self.w.cap.get(&r).unwrap_or(&0)).filter(|&s| self.free_spot_is(me, r, s, t)).min_by_key(|&s| (self.kind(r, s).suits(act, ac), s))
    }
    fn free_spot_is(&self, me: usize, r: R, s: usize, t: f64) -> bool { self.free_spot_at(me, r, t, Some(s)).is_some() }
    fn free_spot(&self, me: usize, r: R, t: f64) -> Option<usize> { self.free_spot_at(me, r, t, None) }
    fn free_spot_at(&self, me: usize, r: R, t: f64, only: Option<usize>) -> Option<usize> {
        if r == R::Out { return Some(0); }
        (0..*self.w.cap.get(&r).unwrap_or(&0)).filter(|&s| only.is_none_or(|o| o == s)).find(|&s| { let n = self.w.spots[&(r, s)]; (0..self.q.len()).all(|i| { if i == me { return true; } let a = self.asg[i].last().unwrap(); if (a.1, a.2) == (r, s) { return false; } Sim::node_at(&self.legs[i], self.home(i), t) != n && !self.legs[i].iter().any(|l| l.t1 > t && (l.a == n || l.b == n)) }) })
    }
    fn assign(&self, me: usize, r: R, act: Act, ac: Ac, t: f64) -> Option<(R, usize)> {
        let order: Vec<R> = match r { R::Front => vec![R::Front], R::Lounge => vec![R::Lounge, R::Dorm, R::Out], R::Dorm => vec![R::Dorm, R::Lounge, R::Out], R::Out => vec![R::Out], x => { let mut v = vec![x]; for q in [R::Shop, R::Press, R::Study, R::Engine, R::Web, R::Meet] { if q != x { v.push(q); } } v } };
        for q in order { if let Some(s) = self.free_for(me, q, t, act, ac) { return Some((q, s)); } } None
    }
    fn new(w: World, q: Vec<Who>) -> Sim {
        let n = q.len(); let mut s = Sim { w, legs: vec![vec![]; n], asg: vec![], q, held: 0.0, late: 0 };
        for i in 0..n { s.asg.push(vec![]); }
        for i in 0..n { // the starting places
            let st = s.q[i].start; let r = st.room.unwrap(); let mut done = None;
            let order = match r { R::Front => vec![R::Front, R::Out], R::Lounge => vec![R::Lounge, R::Dorm, R::Out], R::Dorm => vec![R::Dorm, R::Lounge, R::Out], R::Out => vec![R::Out], x => vec![x, R::Shop, R::Press, R::Study, R::Engine, R::Web, R::Meet, R::Out] };
            for q in order { if q == R::Out { done = Some((q, 0)); break; } let free = (0..*s.w.cap.get(&q).unwrap_or(&0)).filter(|&k| !s.asg[..i].iter().any(|a| (a[0].1, a[0].2) == (q, k))).min_by_key(|&k| (s.kind(q, k).suits(st.act, st.ac), k)); if let Some(k) = free { done = Some((q, k)); break; } }
            let (r, k) = done.expect("a place to start"); s.asg[i].push((f64::MIN, r, k));
        }
        let mut evs: Vec<(f64, usize, Ev)> = vec![]; for (i, q) in s.q.iter().enumerate() { for e in &q.evs { evs.push((e.t, i, *e)); } } evs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (t, i, e) in evs { s.apply(i, t, e); }
        s
    }
    fn apply(&mut self, i: usize, t: f64, e: Ev) {
        let (t_at, cr, cs) = *self.asg[i].last().unwrap();
        let (room, re) = match e.room { Some(r) if r != cr => (r, false), _ => (cr, true) };
        let (r, sp) = if re {
            // the same room: to a seat that suits the new work better (a short walk, from the
            // chair to the slate), if one is free and it has sat a while
            if cr == R::Out || t - t_at < 8.0 { return; }
            let now = self.kind(cr, cs).suits(e.act, e.ac);
            match self.free_for(i, cr, t, e.act, e.ac) { Some(s) if self.kind(cr, s).suits(e.act, e.ac) < now => (cr, s), _ => return }
        } else { let Some(x) = self.assign(i, room, e.act, e.ac, t) else { self.late += 1; return }; x };
        self.move_to(i, t, r, sp, e.pour);
    }
    /// Agent `i` walks to seat `sp` of room `r` from `t` (whoever else holds it is leaving it).
    fn move_to(&mut self, i: usize, t: f64, r: R, sp: usize, pour: bool) {
        let (_, cr, cs) = *self.asg[i].last().unwrap();
        if (r, sp) == (cr, cs) { return; }
        let to = Sim::start_node(&self.w, r, sp);
        let old = self.legs[i].clone();
        // finish the leg under way, forget the rest
        let cut = old.iter().position(|l| l.t1 > t + 1e-9).map_or(old.len(), |j| if old[j].t0 > t { j } else { j + 1 });
        let kept: Vec<Leg> = old[..cut].to_vec();
        let (from, t0) = match kept.last() { Some(l) if l.t1 > t => (l.b, l.t1), Some(l) => (l.b, (t * 16.0).ceil() * DT), None => (self.home(i), (t * 16.0).ceil() * DT) };
        let put = matches!(self.w.nk[from], Nk::Spot(..));
        self.legs[i] = kept.clone();
        let occ = self.occ(i, t0);
        if let Some(p) = Sim::plan(&self.w, from, t0, to, pour && !self.w.pours.is_empty(), put, &occ) { self.held += p.iter().filter(|l| l.w == Wh::Hold).map(|l| l.t1 - l.t0).sum::<f64>(); self.legs[i].extend(p); }
        else { // no safe way to turn round: finish the old walk first
            self.legs[i] = old; if std::env::var("LAB_DBG").is_ok() { println!("NOPLAN t={t:.1} {} from {:?} {:?} to {:?} ({r:?},{sp}) pour {pour}; on track: {:?}", self.q[i].id, self.w.n[from], self.w.nk[from], self.w.n[to], &occ[0]); } let Some(&l) = self.legs[i].last() else { self.late += 1; return }; let t0 = l.t1; let occ = self.occ(i, t0); self.late += 1;
            if let Some(p) = Sim::plan(&self.w, l.b, t0, to, pour && !self.w.pours.is_empty(), true, &occ) { self.legs[i].extend(p); } else { return; }
        }
        self.asg[i].push((t, r, sp));
    }
    fn at(&self, i: usize, t: f64) -> At {
        let q = &self.q[i]; let mut st = q.start; let mut pv = q.start;
        for e in &q.evs { if e.t <= t { pv = st; st = *e; } } let _ = pv;
        let asg = self.asg[i].iter().rev().find(|a| a.0 <= t).unwrap();
        let mut o = At { x: 0.0, y: 0.0, k: Ek::Walk, dir: 0, st: St::Parked, room: asg.1, spot: asg.2, act: st.act, ac: st.ac, dact: st.act, dac: st.ac, grip: 1.0, arr: 99.0, since: t - st.t, pour: 0.0, go: asg.1, leg: 0.0 };
        let mut cur = self.home(i); let mut arr = f64::MIN; let mut lg: Option<&Leg> = None; let mut dir = 0; let mut ek = Ek::Walk;
        for l in &self.legs[i] { if l.t0 > t { break; } if l.w == Wh::Go { let d = self.w.n[l.b].0 - self.w.n[l.a].0; if d.abs() > 0.5 { dir = d.signum() as i32; } ek = l.k; } if t < l.t1 { lg = Some(l); } else { cur = l.b; if l.w == Wh::Go { arr = l.t1; } } }
        if let Some(l) = lg {
            let u = ((t - l.t0) / (l.t1 - l.t0)) as f32; let (a, b) = (self.w.n[l.a], self.w.n[l.b]);
            match l.w {
                Wh::Go => { o.x = a.0 + (b.0 - a.0) * u; o.y = a.1 + (b.1 - a.1) * u; o.st = St::Walk; o.k = l.k; o.dir = if (b.0 - a.0).abs() > 0.5 { dir } else { 0 }; o.leg = u; }
                Wh::Pour => { o.x = a.0; o.y = a.1; o.st = St::Pour; o.pour = u; o.dir = if a.0 < 200.0 { 1 } else { -1 }; }
                Wh::Hold | Wh::Put => { o.x = a.0; o.y = a.1; o.st = St::Hold; o.dir = dir; if let Nk::Spot(r, s) = self.w.nk[l.a] { o.st = St::Parked; o.room = r; o.spot = s; o.arr = t - arr; // still at the old place: what it was doing there
                        let t_in = self.asg[i].iter().rev().find(|a| a.1 == r && a.2 == s && a.0 <= t).map_or(f64::MIN, |a| a.0); let t_out = self.asg[i].iter().find(|a| a.0 > t_in).map_or(t, |a| a.0); let mut d = q.start; for e in &q.evs { if e.t < t_out { d = *e; } } o.dact = d.act; o.dac = d.ac;
                        o.grip = if l.w == Wh::Put { 1.0 - u } else { 1.0 }; if l.w == Wh::Hold { o.grip = if self.legs[i].iter().any(|z| z.w == Wh::Put && z.t1 <= l.t0 + 1e-6 && z.t1 > arr) { 0.0 } else { 1.0 }; } } }
            }
        } else { let n = self.w.n[cur]; o.x = n.0; o.y = n.1; match self.w.nk[cur] { Nk::Spot(r, s) => { o.room = r; o.spot = s; o.arr = t - arr; o.grip = ((t - arr) / 0.5).clamp(0.0, 1.0) as f32; } _ => { o.st = St::Out; } } }
        if o.x < -13.5 { o.st = St::Out; }
        let _ = ek; o
    }
    /// the spans of time a room has someone in it
    fn spans(&self, r: R) -> Vec<(f64, f64)> {
        let mut v = vec![];
        for i in 0..self.q.len() { let mut cur = self.home(i); let mut since = f64::MIN;
            for l in &self.legs[i] { if l.w == Wh::Go { if let Nk::Spot(q, _) = self.w.nk[l.a] { if q == r { v.push((since, l.t0)); } } cur = l.b; since = l.t1; } }
            if let Nk::Spot(q, _) = self.w.nk[cur] { if q == r { v.push((since, f64::MAX)); } } }
        v
    }
    fn lit(&self, r: R, t: f64) -> f32 { self.spans(r).iter().map(|s| { let a = if s.0 == f64::MIN { 1.0 } else { ((t - s.0 + 1.2) / 0.5).clamp(0.0, 1.0) }; let b = if s.1 == f64::MAX { 1.0 } else { 1.0 - ((t - s.1 - 1.5) / 0.75).clamp(0.0, 1.0) }; a.min(b) as f32 }).fold(0.0, f32::max) }
    /// how lit the front desk is: up when someone starts waiting, down when they are answered, never in one frame
    fn wait_lit(&self, t: f64) -> f32 { let mut m = 0.0f32; for q in &self.q { let mut on: Option<f64> = if q.start.act == Act::Wait { Some(f64::MIN) } else { None }; for e in &q.evs { match (e.act == Act::Wait, on) { (true, None) => on = Some(e.t), (false, Some(a)) => { m = m.max(wl(a, e.t, t)); on = None; } _ => {} } } if let Some(a) = on { m = m.max(wl(a, f64::MAX, t)); } } m }
    /// how long the room has been in use: its machines run on this clock, so they stop and start where they were
    fn on_time(&self, r: R, t: f64) -> f64 { let mut v: Vec<(f64, f64)> = self.spans(r).iter().map(|s| (s.0.max(-60.0), s.1.min(t))).filter(|s| s.1 > s.0).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0)); let (mut tot, mut end) = (0.0, f64::MIN); for (a, b) in v { let a = a.max(end); if b > a { tot += b - a; end = b; } } tot }
}
fn wl(a: f64, b: f64, t: f64) -> f32 { let u = if a == f64::MIN { 1.0 } else { ((t - a) / 0.375).clamp(0.0, 1.0) }; let d = if b == f64::MAX { 1.0 } else { 1.0 - ((t - b) / 0.75).clamp(0.0, 1.0) }; u.min(d) as f32 }
/// the pacing rules, from raw activity (changes every few seconds) to moves
fn room_of(act: Act, ac: Ac) -> R { match act { Act::Wait => R::Front, Act::Nap => R::Dorm, Act::Work => match ac { Ac::Think | Ac::Read => R::Study, Ac::Write => R::Press, Ac::Run => R::Engine, Ac::Web => R::Web, Ac::Deleg => R::Meet, Ac::None => R::Shop }, Act::Empty => R::Out, _ => R::Lounge } }
fn paced(id: &'static str, raw: &[(f64, Act, Ac)]) -> Who {
    let start = ev(raw[0].0, room_of(raw[0].1, raw[0].2), raw[0].1, raw[0].2);
    let mut evs: Vec<Ev> = vec![]; let mut room = start.room.unwrap(); let mut last_move = f64::MIN; let mut prev = raw[0].1; let mut work_from = raw[0].0; let mut prev_ac = raw[0].2;
    let end = raw.last().unwrap().0 + 40.0; let mut t = raw[0].0; let mut j = 0;
    while t < end {
        while j + 1 < raw.len() && raw[j + 1].0 <= t + 1e-9 { j += 1; }
        let (_, act, ac) = raw[j];
        if act != prev { let r = room_of(act, ac); if act == Act::Work { work_from = t; } evs.push(Ev { t, room: if r != room { Some(r) } else { None }, pour: act.idle() && prev == Act::Work, act, ac }); if r != room { room = r; last_move = t; } prev = act; prev_ac = ac; }
        else if act == Act::Work {
            if ac != prev_ac { evs.push(Ev { t, room: None, pour: false, act, ac }); prev_ac = ac; }
            if (t - t.round()).abs() < 0.01 && t - last_move >= 12.0 { // the room it used most in the last 30 s
                let a = (t - 30.0).max(work_from); let mut tot: std::collections::BTreeMap<R, f64> = Default::default();
                for (n, q) in raw.iter().enumerate() { if q.0 >= t { break; } let b = raw.get(n + 1).map_or(t, |z| z.0).min(t); let s = q.0.max(a); if b > s && q.1 == Act::Work { *tot.entry(room_of(q.1, q.2)).or_default() += b - s; } }
                if let Some((&r, &v)) = tot.iter().max_by(|x, y| x.1.total_cmp(y.1)) { if r != room && v > tot.get(&room).copied().unwrap_or(0.0) + 2.0 { evs.push(Ev { t, room: Some(r), pour: false, act, ac }); room = r; last_move = t; } } } }
        t += 0.125;
    }
    Who { id, start, evs }
}
