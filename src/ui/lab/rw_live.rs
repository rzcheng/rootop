// ================================================================ LIVE: the Rootworks on real sessions (view 8)
// The scene (its cutaway, rooms, light, kilns and walking world) fed by the token reader
// and the collector: each change in what an agent does becomes an event in the walking world,
// paced as in the mock (a move at once when what it does changes room; while working, a move to
// the room it used most in the last 30 s, at most every 12 s).

/// An agent, as the live scene needs it.
#[derive(Clone, Debug, Default)]
pub(crate) struct LiveAg {
    pub id: String,
    pub provider: String,
    pub project: String,
    /// its project's colours (body, light)
    pub hue: (Rgb, Rgb),
    pub model: String,
    /// working, on what (None: not working)
    pub work: Option<crate::tokens::state::Activity>,
    /// waiting on you: (asking, rather than finished; since, frame clock)
    pub wait: Option<(bool, f64)>,
    pub nap: bool,
    /// crashed: off the scene
    pub gone: bool,
    pub stall_m: Option<f32>,
    pub crash_m: Option<f32>,
    pub limited: bool,
    pub compacting: bool,
    pub rate: f32,
    pub ctx: Option<f32>,
    pub sub: u16,
    pub procs: u8,
    /// spent today ($)
    pub cost: f32,
}

/// The machine, as the live scene needs it.
#[derive(Clone, Debug, Default)]
pub(crate) struct LiveMach {
    /// (one of the fast kind?, load 0..1), the fast ones first
    pub cores: Vec<(bool, f32)>,
    pub kinds: crate::sys::Kinds,
    pub cpu: f32,
    pub load: f32,
    pub mem: f32,
    pub mem_tot: f32,
    pub parts: [f32; 4],
    pub press: u8,
    pub swap: f32,
    pub swap_tot: f32,
    pub swapping: f32,
    pub gpu: f32,
    pub net: f32,
    pub net_in: f32,
    pub heat: f32,
    pub procs: u32,
    pub tok: String,
    pub usd: String,
    /// today's tokens against the busiest recent day
    pub tok_f: f32,
    /// today by the hour and the project, for the still
    pub day: LiveDay,
}

/// A word over the scene (cells, from the scene's top left).
#[derive(Clone, Debug)]
pub(crate) struct LiveTx {
    pub x: i32,
    pub y: i32,
    pub s: String,
    pub c: Rgb,
    pub bold: bool,
}

/// The scene's size: the Sky Garden over rooms that take the whole underground, on as many floors
/// as fit. Every room keeps its height; extra rows go to the sky, extra columns to the rooms.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct LiveSize {
    cols: i32,
    rows: i32,
    /// the floors: three (all nine rooms), or two (all nine from 200 columns, else seven)
    floors: i32,
    /// the Sky Garden's rows
    sky: i32,
    /// where the crust starts (standard px), under the ground the Sky Garden drew
    pub crust: i32,
    /// how high the machine under the rooms is (standard px): taller where the sky has rows to spare
    band: i32,
    /// a small window's rooms (`rw_snug`), how many; 0: the layouts of 120x38 and up
    snug: usize,
}

impl LiveSize {
    /// the smallest scene: a 120x38 terminal, less the tab bar, the view's top line and its keys
    const MIN: (i32, i32) = (120, 35);
    /// The scene for `cols` × `rows` cells, if they hold one: three floors where they leave a
    /// dozen rows of sky, else two (wide windows: two, which hold all nine rooms there). The
    /// garden's ground comes down to meet them; `ground(h)`: its ground line (standard px) in a
    /// strip `h` px tall.
    pub fn fit(cols: i32, rows: i32, ground: impl Fn(i32) -> i32) -> Option<LiveSize> {
        if cols < Self::MIN.0 || rows < Self::MIN.1 {
            return Self::snug(cols, rows, ground);
        }
        // the soil over the rooms (the memory pipe), the floors, the boiler line
        let sky = |n: i32, band: i32| (1..rows).rev().find(|&g| ground(g * 4) + 12 + n * 37 + band <= rows * 4).unwrap_or(1);
        let floors = if cols * 2 < WIDE && sky(3, 20) >= 12 { 3 } else { 2 };
        let band = 20 + 4 * ((sky(floors, 20) - 16) / 3).clamp(0, 3);
        let sky = sky(floors, band);
        Some(LiveSize { cols, rows, floors, sky, crust: ground(sky * 4), band, snug: 0 })
    }
    /// The scene in a smaller window: as many rooms as fit; then, with what is left, the machine
    /// under them; then the garden, or a strip of sky where there is no height for one. None: too
    /// small for rooms that say anything.
    fn snug(cols: i32, rows: i32, ground: impl Fn(i32) -> i32) -> Option<LiveSize> {
        let (n, floors) = snug_fit(cols * 2, rows * 4)?;
        let left = rows * 4 - floors * FLOOR;
        let band = if left >= BAND + SOIL { BAND } else { 0 };
        let left = left - band;
        // (the garden needs six rows, and soil under it for its roots)
        let sky = (6..rows).rev().find(|&g| ground(g * 4) + 12 <= left).unwrap_or(0);
        let crust = if sky > 0 { ground(sky * 4) } else { Some(left - 12).filter(|&c| c >= 4).unwrap_or(0) };
        Some(LiveSize { cols, rows, floors, sky, crust, band, snug: n })
    }
    /// Whether this is a small window's scene, where only the rooms are sure of their place.
    pub fn is_snug(self) -> bool {
        self.snug > 0
    }
    /// The scene's size in cells.
    pub fn cells(self) -> (i32, i32) {
        (self.cols, self.rows)
    }
    /// The Sky Garden's rows at the top of the scene.
    pub fn garden_rows(self) -> i32 {
        self.sky
    }
    /// The first row of the rooms (their top floor's ceiling), and the boiler line's, in cells.
    #[cfg(test)]
    pub fn rooms_rows(self) -> (i32, i32) {
        let rw = rw_of(self);
        (rw.tiers[0].0 / 4, rw.boil.1 / 4)
    }
    /// How many rooms it shows.
    #[cfg(test)]
    pub fn rooms(self) -> usize {
        rw_of(self).rooms.len()
    }
    /// The kilns of `p` fast and `e` slow cores: how many cores each burns for, how many stand
    /// clear of the GPU's niche, and the narrowest's width.
    #[cfg(test)]
    pub fn kilns(self, p: usize, e: usize) -> (Vec<usize>, usize, i32) {
        let rw = rw_of(self);
        let of = kiln_cores((p, e), kiln_share(&rw, (p, e)));
        let v = kiln_spots(&rw, of.iter().map(|k| k.0));
        let clear = v.iter().filter(|k| k.0 + k.1 <= gem_at(&rw).0).count();
        (of.iter().map(|k| k.2 - k.1).collect(), clear, v.iter().map(|k| k.1).min().unwrap_or(0))
    }
    /// Where the crust starts (standard px).
    #[cfg(test)]
    pub fn crust(self) -> i32 {
        rw_of(self).crust
    }
}

fn rw_of(z: LiveSize) -> Rw {
    let (w, h) = (z.cols * 2, z.rows * 4);
    if z.snug > 0 {
        return rw_snug(w, h, z.crust, z.snug, z.floors, z.band);
    }
    let top = h - z.band - z.floors * 37;
    rw_open(w, h, z.crust.min(top - 10), z.floors, z.band)
}

#[derive(Clone, Debug)]
struct Pace {
    act: Act,
    ac: Ac,
    room: R,
    last_move: f64,
    work_from: f64,
    /// what it did lately: (since, act, ac)
    hist: Vec<(f64, Act, Ac)>,
}

/// What the live scene keeps between frames.
pub(crate) struct Live {
    /// what moves in steps, as drawn at its last one
    steps: Vec<Step>,
    z: Option<LiveSize>,
    k: i32,
    rw: Option<Rw>,
    sim: Option<Sim>,
    ids: Vec<String>,
    /// the kinds of core the ground was painted for (true: performance)
    cores: Vec<bool>,
    /// how many fast and slow cores the machine has, and how many of them share a kiln
    fam: (usize, usize),
    share: usize,
    /// the machine's numbers as the scene shows them, eased (see `Mach::glides`), and when they
    /// last were
    glide: Vec<f32>,
    glide_t: f64,
    /// drops the still has let fall (its drip quickens with the burn rate without a jump)
    drip: f64,
    /// who the slate's lines follow (seed, seat) and how far, 0 to 1; when that was last eased
    chalk: (u32, usize, f32),
    chalk_t: f64,
    /// the scenes between idle workers
    duos: Duos,
    /// how each worker is: how hard at it, what it has just done
    folk: Folk,
    /// the small creatures, and the sky's season (`rw_life`)
    pub life: Wild,
    #[cfg(test)]
    feet: Vec<Option<(f32, f32)>>,
    ags: Vec<Ag>,
    pace: Vec<Pace>,
    tidy_t: f64,
    /// the still picture under the agents, painted once per layout and lit per room
    ground: Ground,
    /// the CPU strain level, eased (up 2.5 s, down 6 s), and when it was last eased
    heat: (f32, f64),
    /// the last cooling beat: when the eased strain fell through 2.5 or 1.5 (frame clock)
    cool: f64,
    /// the engine's flywheel: its turns so far, and when it last turned (it speeds up with the
    /// CPU without a jump)
    wheel: (f64, f64),
    /// calm: what the last frame showed (it is drawn again only when that changes)
    calm_sig: u64,
    /// calm: what each one at work is shown doing, and since when (see [`Live::hold`])
    held: (f64, std::collections::HashMap<String, crate::tokens::state::Activity>),
    /// what it acts out because you asked (set before each frame)
    pub play: Play,
    /// the frame: the picture, and the words over it
    pub cv: Canvas,
    pub tx: Vec<LiveTx>,
    /// the signs and plates they are on (standard px, x0 y0 x1 y1): no other word may cover them
    pub keep: Vec<[i32; 4]>,
    /// the periscope's round glass, which a name had better not cover (std px)
    pub glass: Option<[i32; 4]>,
    /// how far into the night it is (0 to 1)
    pub night: f32,
    /// someone walks (the view needs frames)
    pub moving: bool,
}

/// Calm mode: how often (seconds) it is looked at anew who is at work in which room, everyone at
/// once: a still picture, not one where someone or other is elsewhere every second.
const CALM_MOVES: f64 = 10.0;
/// Calm mode: the one moment of all that sways, breathes or flows, so that a new reading is drawn
/// without anybody moving.
const CALM_AT: f64 = 2.0;

impl Default for Live {
    fn default() -> Live {
        Live { steps: vec![], z: None, k: 0, rw: None, sim: None, ids: vec![], cores: vec![], fam: (0, 0), share: 1, glide: vec![], glide_t: f64::NAN, drip: 0.0, chalk: (0, 0, 0.0), chalk_t: f64::NAN, duos: Duos::default(), folk: Folk::default(), life: Wild::default(), #[cfg(test)] feet: vec![], ags: vec![], pace: vec![], tidy_t: 0.0, ground: Ground::default(), heat: (0.0, f64::NAN), cool: f64::NEG_INFINITY, wheel: (0.0, f64::NAN), calm_sig: 0, held: (f64::NAN, Default::default()), play: Play::default(), cv: Canvas::new(1, 1), tx: vec![], keep: vec![], glass: None, night: 0.0, moving: false }
    }
}

/// Names that last as long as the program (agent ids, providers, projects, models: a few
/// hundred a day at most).
fn intern(s: &str) -> &'static str {
    use std::sync::{Mutex, OnceLock};
    static SET: OnceLock<Mutex<std::collections::HashSet<&'static str>>> = OnceLock::new();
    let mut set = SET.get_or_init(Default::default).lock().unwrap();
    if let Some(&x) = set.get(s) {
        return x;
    }
    let x: &'static str = Box::leak(s.to_string().into_boxed_str());
    set.insert(x);
    x
}

fn ac_of(a: crate::tokens::state::Activity) -> Ac {
    use crate::tokens::state::Activity as A;
    match a {
        A::Thinking => Ac::Think,
        A::Reading => Ac::Read,
        A::Writing => Ac::Write,
        A::Running => Ac::Run,
        A::Web => Ac::Web,
        A::Delegating => Ac::Deleg,
        _ => Ac::None,
    }
}

fn act_of(a: &LiveAg) -> (Act, Ac) {
    if a.gone {
        return (Act::Empty, Ac::None);
    }
    if a.wait.is_some() {
        return (Act::Wait, Ac::None);
    }
    if let Some(w) = a.work {
        return (Act::Work, ac_of(w));
    }
    if a.nap {
        return (Act::Nap, Ac::None);
    }
    // resting: each agent has its own pastime
    let h = a.id.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    ([Act::Juggle, Act::Plane, Act::Cube][(h % 3) as usize], Ac::None)
}

fn ag_of(a: &LiveAg) -> Ag {
    let (act, ac) = act_of(a);
    let id = intern(&a.id);
    let ctx = a.ctx.unwrap_or(0.0);
    let s = ses(id, intern(&a.provider), intern(&a.project), intern(&a.model), act, ac, a.rate, ctx, "0", ctx, 0, "", a.sub, "");
    let prob = if let Some(m) = a.crash_m {
        Prob::Crash(m)
    } else if a.limited {
        Prob::Limit("")
    } else if a.compacting {
        Prob::Compact
    } else if let Some(m) = a.stall_m {
        Prob::Stall(m)
    } else {
        Prob::No
    };
    let (wk, wt) = match a.wait {
        Some((ask, since)) => (if ask { Wk::Ask } else { Wk::Turn }, since),
        None => (Wk::Turn, f64::NAN),
    };
    Ag { s, wk, age0: 0.0, wt, procs: a.procs, name: "", ask: "", prob, cost: a.cost, hue: a.hue }
}

fn mach_of(m: &LiveMach, share: usize) -> Mach {
    let n = families(m);
    // (a kiln several cores share burns with their mean)
    let mean = |c: &[(bool, f32)]| c.iter().map(|c| c.1).sum::<f32>() / c.len().max(1) as f32;
    Mach {
        cores: kiln_cores(n, share).into_iter().map(|(p, a, b)| (p, mean(&m.cores[a..b]))).collect(),
        n,
        kinds: m.kinds,
        cpu: m.cpu,
        load: m.load,
        mem: m.mem,
        mem_tot: m.mem_tot,
        parts: m.parts,
        press: m.press,
        swap: m.swap,
        swap_tot: m.swap_tot,
        swapping: m.swapping,
        gpu: m.gpu,
        net: m.net,
        net_in: m.net_in,
        heat: m.heat,
        procs: m.procs,
        tok: m.tok.clone(),
        usd: m.usd.clone(),
        tok_f: m.tok_f,
        squeeze: m.press as f32,
        drip: 0.0,
        day: m.day.clone(),
    }
}

/// How many fast and slow cores the machine has.
fn families(m: &LiveMach) -> (usize, usize) {
    let np = m.cores.iter().filter(|c| c.0).count();
    (np, m.cores.len() - np)
}

impl Live {
    /// Where agent `id` sits at work (its feet, standard px), None unless it is parked working
    #[cfg(test)]
    pub fn at_work(&self, id: &str, t: f64) -> Option<(f32, f32)> {
        let i = self.ids.iter().position(|x| x == id)?;
        let a = self.sim.as_ref()?.at(i, t);
        (a.st == St::Parked && a.act == Act::Work).then_some((a.x, a.y))
    }
    /// Where agent `id`'s feet were last drawn (std px, its lean with them)
    #[cfg(test)]
    pub fn drawn_at(&self, id: &str) -> Option<(f32, f32)> {
        let i = self.ids.iter().position(|x| x == id)?;
        self.feet.get(i).copied().flatten()
    }
    /// What agent `id` is shown doing at `t`
    #[cfg(test)]
    pub fn doing(&self, id: &str, t: f64) -> Option<&'static str> {
        let i = self.ids.iter().position(|x| x == id)?;
        Some(match self.sim.as_ref()?.at(i, t).act { Act::Wait => "wait", Act::Work => "work", Act::Nap => "nap", Act::Empty => "gone", _ => "idle" })
    }
    /// The scenes under way between idle workers: who, which, since when, whether it is being
    /// left, and how far into it they are (0 to 1)
    #[cfg(test)]
    pub fn duets(&self, t: f64) -> Vec<([String; 2], &'static str, f64, bool, f32)> {
        let name = |k| match k { Duet::Chat => "chat", Duet::Drink => "drink", Duet::Toss => "toss", Duet::Splash => "splash", Duet::Show => "show" };
        self.duos.on.iter().map(|d| (d.ids.map(String::from), name(d.k), d.t0, t >= d.end, d.level(t))).collect()
    }
    /// Each room's inside (std px: x0, ceiling, x1, floor) and which tier it is in, top first
    #[cfg(test)]
    pub fn rooms(&self) -> Vec<(usize, &'static str, (i32, i32, i32, i32))> {
        let Some(rw) = self.rw.as_ref() else { return vec![] };
        rw.rooms.iter().map(|q| (rw.tiers.iter().position(|t| t.1 == q.fy).unwrap_or(0), q.name, (q.x0 + 3, q.ceil + 3, q.x1 - 3, q.fy))).collect()
    }
    /// Where agent `id` stands (standard px of the scene: its feet) and the top of the tier it
    /// stands in; None when it is out of sight (up the hatch, or not drawn yet).
    pub fn sprite(&self, id: &str, t: f64) -> Option<(f32, f32, i32)> {
        let i = self.ids.iter().position(|x| x == id)?;
        let a = self.sim.as_ref()?.at(i, t);
        let rw = self.rw.as_ref()?;
        if a.st == St::Out || a.y < rw.crust as f32 {
            return None;
        }
        let top = rw.tiers.iter().find(|q| a.y as i32 <= q.1 + 1).map_or(rw.crust, |q| q.0);
        Some((a.x, a.y, top))
    }
    /// Whether agent `id` is in its place and has settled there.
    pub fn settled(&self, id: &str, t: f64) -> bool {
        let Some(i) = self.ids.iter().position(|x| x == id) else { return false };
        self.sim.as_ref().is_some_and(|s| { let a = s.at(i, t); a.st == St::Parked && a.grip >= 1.0 })
    }
    /// Agent `id`'s body where it is drawn (standard px): its middle, its lowest line (its feet,
    /// or the berth, stool or chair it is up on), half its width and its height. Lying down it is
    /// wide and low; it goes from one to the other as it settles in.
    pub fn body(&self, id: &str, t: f64) -> Option<(f32, f32, f32, f32)> {
        let (x, y, _) = self.sprite(id, t)?;
        let sim = self.sim.as_ref()?;
        let i = self.ids.iter().position(|x| x == id)?;
        let a = sim.at(i, t);
        // (rate limited or compacting, it stands beside its seat)
        let off = a.dact == Act::Work && matches!(self.ags[i].prob, Prob::Limit(_) | Prob::Compact);
        let (up, lie) = if a.st == St::Parked && !off { let seat = sim.kind(a.room, a.spot); lift_of(seat, loop_of(seat, a.dact, a.dac), a.grip) } else { (0.0, 0.0) };
        Some((x, y - up, 8.0 + 3.0 * lie, 17.0 - 6.0 * lie))
    }
    /// Whether agent `id` is in an upper berth (true) or a lower one; None: not in a bunk.
    #[cfg(test)]
    pub fn berth_up(&self, id: &str, t: f64) -> Option<bool> {
        let sim = self.sim.as_ref()?;
        let a = sim.at(self.ids.iter().position(|x| x == id)?, t);
        match sim.kind(a.room, a.spot) { Seat::Bunk(up) if a.st == St::Parked => Some(up), _ => None }
    }
    /// Where the soil starts (standard px of the scene).
    pub fn crust_y(&self) -> i32 { self.rw.as_ref().map_or(0, |r| r.crust) }
    /// Whether `id` is in its place in the porch.
    pub fn in_porch(&self, id: &str, t: f64) -> bool {
        let Some(i) = self.ids.iter().position(|x| x == id) else { return false };
        self.sim.as_ref().is_some_and(|s| { let a = s.at(i, t); a.st == St::Parked && a.room == R::Front })
    }
    /// The room agent `id` is in: its inside (standard px: x0, ceiling, x1, floor).
    pub fn inside(&self, id: &str, t: f64) -> Option<(i32, i32, i32, i32)> {
        let (x, y, _) = self.sprite(id, t)?;
        let q = self.rw.as_ref()?.rooms.iter().find(|q| x as i32 >= q.x0 && (x as i32) < q.x1 && y as i32 > q.ceil && y as i32 <= q.fy + 1)?;
        Some((q.x0 + 3, q.ceil + 3, q.x1 - 3, q.fy))
    }
    /// Start the walking world over, everyone in their place (where they already are, if they
    /// were placed before: nobody jumps; `snap`, calm: where they belong by now, and the porch
    /// straight into ticket order).
    fn rebuild(&mut self, t: f64, snap: bool) {
        let rw = self.rw.as_ref().unwrap();
        let old = self.sim.take();
        let mut q = vec![];
        let mut keep: Vec<Option<(R, usize)>> = vec![];
        for (i, p) in self.pace.iter().enumerate() {
            let room = rw.map(p.room);
            q.push(Who { id: intern(&self.ids[i]), start: Ev { t: t - 1000.0, room: Some(room), pour: false, act: p.act, ac: p.ac }, evs: vec![] });
            keep.push(old.as_ref().and_then(|s| {
                let a = s.at(i, t);
                let stays = !snap || a.room == room || s.q[i].start.room == Some(room);
                (a.st == St::Parked && stays).then_some((a.room, a.spot))
            }));
        }
        let mut sim = Sim::new(rw.world(), q);
        // the places they had (Sim::new seats in order; put them back where they were)
        for (i, k) in keep.iter().enumerate() {
            if let Some((r, s)) = *k {
                if r != R::Out && sim.w.spots.contains_key(&(r, s)) && !(0..i).any(|j| keep[j] == Some((r, s))) {
                    sim.asg[i] = vec![(f64::MIN, r, s)];
                }
            }
        }
        // anyone pushed out of a place someone kept: a free one in the same room, or in the next
        // it would go to (not up the hatch while there is one)
        for i in 0..sim.q.len() {
            let mine = (sim.asg[i][0].1, sim.asg[i][0].2);
            if keep[i] == Some(mine) {
                continue;
            }
            let clash = (0..sim.q.len()).any(|j| j != i && (sim.asg[j][0].1, sim.asg[j][0].2) == mine);
            if clash {
                let st = sim.q[i].start;
                let (r, s) = sim.assign(i, mine.0, st.act, st.ac, t).unwrap_or((R::Out, 0));
                sim.asg[i] = vec![(f64::MIN, r, s)];
            }
        }
        // the porch in ticket order, straight away for whoever had no place yet
        let order = self.porch_rank();
        for (r, &i) in order.iter().enumerate() {
            // (a waiter the porch had no room for when it was seated in order waits outside:
            // it may take a place its ticket earns)
            if (keep[i].is_some() && !snap) || !matches!(sim.asg[i][0].1, R::Front | R::Out) || r >= *sim.w.cap.get(&R::Front).unwrap_or(&0) {
                continue;
            }
            if let Some(j) = (0..sim.q.len()).find(|&j| j != i && (sim.asg[j][0].1, sim.asg[j][0].2) == (R::Front, r)) {
                if (keep[j].is_some() && !snap) || !order.contains(&j) {
                    continue;
                }
                // (a swap: the other is placed by rank as well)
                (sim.asg[j][0].1, sim.asg[j][0].2) = (sim.asg[i][0].1, sim.asg[i][0].2);
            }
            (sim.asg[i][0].1, sim.asg[i][0].2) = (R::Front, r);
        }
        self.sim = Some(sim);
    }

    /// Who waits at the porch (or is on the way there), in ticket order: asking first, then the
    /// oldest wait.
    fn porch_rank(&self) -> Vec<usize> {
        let at_porch = |i: usize| self.sim.as_ref().is_none_or(|s| s.asg[i].last().is_some_and(|a| a.1 == R::Front));
        let mut w: Vec<usize> = (0..self.ids.len()).filter(|&i| self.pace[i].act == Act::Wait && at_porch(i)).collect();
        w.sort_by(|&a, &b| (self.ags[a].wk != Wk::Ask).cmp(&(self.ags[b].wk != Wk::Ask)).then(self.ags[a].wt.total_cmp(&self.ags[b].wt)).then(self.ids[a].cmp(&self.ids[b])));
        w
    }

    /// The porch keeps ticket order: seat n holds ticket n (the counter and the step in turn,
    /// left to right, then the hall). When the order changes (someone answered, someone new
    /// asks), each one out of place walks to its seat, those going furthest left first, 0.15 s
    /// apart.
    fn porch_order(&mut self, t: f64) {
        let order = self.porch_rank();
        let sim = self.sim.as_mut().unwrap();
        let cap = *sim.w.cap.get(&R::Front).unwrap_or(&0);
        let mut moves: Vec<(i32, usize, usize)> = vec![];
        for (r, &i) in order.iter().enumerate().take(cap) {
            let a = *sim.asg[i].last().unwrap();
            if a.2 != r {
                moves.push((sim.w.n[sim.w.spots[&(R::Front, r)]].0 as i32, i, r));
            }
        }
        moves.sort();
        for (j, &(_, i, r)) in moves.iter().enumerate() {
            sim.move_to(i, t + 0.15 * j as f64, R::Front, r, false);
        }
    }

    /// One change for agent `i` at `t`: it does `act`/`ac` now, and goes to `room` (None: stays).
    fn event(&mut self, i: usize, t: f64, room: Option<R>, pour: bool, act: Act, ac: Ac) {
        let rw = self.rw.as_ref().unwrap();
        let e = Ev { t, room: room.map(|r| rw.map(r)), pour, act, ac };
        let sim = self.sim.as_mut().unwrap();
        sim.q[i].evs.push(e);
        sim.apply(i, t, e);
    }

    /// The pacing rules, live: what each agent does now, from what it did lately.
    fn pace(&mut self, i: usize, t: f64, act: Act, ac: Ac) {
        let p = self.pace[i].clone();
        if p.hist.last().is_none_or(|h| (h.1, h.2) != (act, ac)) {
            self.pace[i].hist.push((t, act, ac));
        }
        self.pace[i].hist.retain(|h| h.0 >= t - 40.0);
        if act != p.act {
            let r = room_of(act, ac);
            let pour = act.idle() && p.act == Act::Work;
            let moves = r != p.room;
            self.event(i, t, moves.then_some(r), pour, act, ac);
            let q = &mut self.pace[i];
            if act == Act::Work {
                q.work_from = t;
            }
            if moves {
                q.room = r;
                q.last_move = t;
            }
            (q.act, q.ac) = (act, ac);
        } else if act == Act::Work {
            if ac != p.ac {
                self.event(i, t, None, false, act, ac);
                self.pace[i].ac = ac;
            }
            if t - p.last_move >= 12.0 {
                // the room it used most in the last 30 s
                let a = (t - 30.0).max(p.work_from);
                let mut tot: std::collections::BTreeMap<R, f64> = Default::default();
                let h = &self.pace[i].hist;
                for (n, q) in h.iter().enumerate() {
                    let b = h.get(n + 1).map_or(t, |z| z.0).min(t);
                    let s = q.0.max(a);
                    if b > s && q.1 == Act::Work {
                        *tot.entry(room_of(q.1, q.2)).or_default() += b - s;
                    }
                }
                let room = self.pace[i].room;
                if let Some((&r, &v)) = tot.iter().max_by(|x, y| x.1.total_cmp(y.1)) {
                    if r != room && v > tot.get(&room).copied().unwrap_or(0.0) + 2.0 {
                        self.event(i, t, Some(r), false, act, ac);
                        self.pace[i].room = r;
                        self.pace[i].last_move = t;
                    }
                }
            }
        }
    }
}

impl Live {
    /// Calm: the agents as the still picture has them. Those at work stay in their rooms until all
    /// are looked at anew (who starts to wait, rests, comes or goes shows at once); the waits are
    /// counted back from `CALM_AT`, in steps of a quarter of a minute.
    fn hold(&mut self, agents: &[LiveAg], t: f64) -> Vec<LiveAg> {
        if !(0.0..CALM_MOVES).contains(&(t - self.held.0)) {
            self.held = (t, Default::default());
        }
        let held = &mut self.held.1;
        let hold = |mut a: LiveAg| {
            match a.work {
                Some(w) => a.work = Some(*held.entry(a.id.clone()).or_insert(w)),
                None => _ = held.remove(&a.id),
            }
            a.wait = a.wait.map(|(ask, since)| (ask, CALM_AT - ((t - since) / 15.0).floor() * 15.0));
            a
        };
        agents.iter().cloned().map(hold).collect()
    }
}

/// Draws the live scene into `l.cv` (and its words into `l.tx`): the garden canvas `garden` is
/// pasted at the top (its own pixels: the Sky Garden as drawn for this frame).
#[allow(clippy::too_many_arguments)]
pub(crate) fn live_frame(l: &mut Live, z: LiveSize, k: i32, agents: &[LiveAg], m: &LiveMach, garden: &Canvas, t: f64, hour: f64, calm: bool) {
    let mut lap = Lap::start();
    // calm: still between changes (the same picture until what it shows changes), and what changes
    // moves nobody: it is always the same moment
    let (clock, oldest) = (t, agents.iter().filter(|a| !a.gone).filter_map(|a| a.wait).map(|w| t - w.1).fold(0.0, f64::max));
    let held = if calm { l.hold(agents, t) } else { vec![] };
    let (agents, t) = if calm { (&held[..], CALM_AT) } else { (agents, t) };
    if calm {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (z, k, (night_of(hour) * 16.0) as i32, (soil_tint(hour)[2] * 16.0) as i32).hash(&mut h);
        for a in agents {
            let (act, ac) = act_of(a);
            (&a.id, act as u8, ac as u8, a.wait.map(|w| (w.0, w.1 as i64)), a.gone, a.limited, a.compacting, a.stall_m.is_some()).hash(&mut h);
        }
        age_s(oldest).hash(&mut h);
        for c in &m.cores {
            ((c.1 * 20.0) as i32).hash(&mut h);
        }
        ((m.mem * 10.0) as i32, (m.swap * 10.0) as i32, &m.tok, &m.usd, (m.heat * 4.0) as i32, (m.gpu * 20.0) as i32, m.day.now as i32).hash(&mut h);
        l.play.sig(&mut h);
        let sig = h.finish() | 1;
        if sig == l.calm_sig && l.z == Some(z) && l.k == k {
            return;
        }
        l.calm_sig = sig;
    } else {
        l.calm_sig = 0;
    }
    // the layout (and the walking world) for this size
    let fam = families(m);
    if l.fam != fam && l.z == Some(z) && l.k == k {
        l.hearths(fam);
        l.ground = Ground::paint(l.rw.as_ref().unwrap(), z, k, &l.cores);
    }
    if l.z != Some(z) || l.k != k {
        l.z = Some(z);
        l.k = k;
        let rw = rw_of(z);
        // (the same set of rooms, only moved: everyone keeps their seat, carried with the rooms;
        // a different set starts the world over)
        let carry = l.sim.is_some() && l.rw.as_ref().is_some_and(|o| o.z == rw.z && o.open == rw.open && o.rooms.iter().map(|q| q.r).eq(rw.rooms.iter().map(|q| q.r)));
        l.rw = Some(rw);
        l.hearths(fam);
        l.ground = Ground::paint(l.rw.as_ref().unwrap(), z, k, &l.cores);
        if carry {
            l.rebuild(t, calm);
        } else {
            l.sim = None;
        }
    }
    // who is here: new agents come in by the hatch, gone ones leave by it
    let fresh = l.sim.is_none();
    let mut seen = vec![false; l.ids.len()];
    for a in agents {
        let (act, ac) = act_of(a);
        let i = match l.ids.iter().position(|x| *x == a.id) {
            Some(i) => i,
            None => {
                l.ids.push(a.id.clone());
                l.ags.push(ag_of(a));
                seen.push(false);
                let (act0, room0) = if fresh { (act, room_of(act, ac)) } else { (Act::Empty, R::Out) };
                l.pace.push(Pace { act: act0, ac: if fresh { ac } else { Ac::None }, room: room0, last_move: f64::MIN, work_from: t, hist: vec![] });
                if let Some(sim) = l.sim.as_mut() {
                    let w = Who { id: intern(&a.id), start: Ev { t: t - 1000.0, room: Some(R::Out), pour: false, act: Act::Empty, ac: Ac::None }, evs: vec![] };
                    sim.q.push(w);
                    sim.legs.push(vec![]);
                    sim.asg.push(vec![(f64::MIN, R::Out, 0)]);
                }
                l.ids.len() - 1
            }
        };
        seen[i] = true;
        l.ags[i] = ag_of(a);
    }
    if l.sim.is_none() || calm {
        // calm: everyone where they belong, no walking
        if calm {
            for (i, a) in agents.iter().enumerate() {
                let _ = i;
                if let Some(j) = l.ids.iter().position(|x| *x == a.id) {
                    let (act, ac) = act_of(a);
                    l.pace[j] = Pace { act, ac, room: room_of(act, ac), last_move: f64::MIN, work_from: t, hist: vec![] };
                }
            }
            for (j, s) in seen.iter().enumerate() {
                if !s {
                    l.pace[j].act = Act::Empty;
                    l.pace[j].room = R::Out;
                }
            }
        }
        l.rebuild(t, calm);
    } else {
        for a in agents {
            let i = l.ids.iter().position(|x| *x == a.id).unwrap();
            let (act, ac) = act_of(a);
            l.pace(i, t, act, ac);
        }
        for i in 0..l.ids.len() {
            if !seen[i] && l.pace[i].act != Act::Empty {
                l.pace(i, t, Act::Empty, Ac::None);
                l.ags[i].s.act = Act::Empty;
            }
        }
        l.porch_order(t);
    }
    // now and then: forget the gone, start the world over from where everyone sits
    let sim = l.sim.as_ref().unwrap();
    let still = (0..sim.q.len()).all(|i| sim.legs[i].last().is_none_or(|g| g.t1 < t - 1.0));
    if still && clock - l.tidy_t > 30.0 {
        l.tidy_t = clock;
        let keep: Vec<bool> = (0..l.ids.len()).map(|i| l.pace[i].act != Act::Empty || l.ags[i].s.act != Act::Empty).collect();
        if keep.iter().any(|k| !k) {
            let mut j = 0;
            l.ids.retain(|_| (keep[j], j += 1).0);
            j = 0;
            l.ags.retain(|_| (keep[j], j += 1).0);
            j = 0;
            l.pace.retain(|_| (keep[j], j += 1).0);
        }
        if l.ids.len() != l.sim.as_ref().unwrap().q.len() || l.sim.as_ref().unwrap().legs.iter().any(|g| !g.is_empty()) {
            l.rebuild(t, calm);
        }
    }
    lap.at("pre");
    // the frame (as the mock's rw_frame, but the garden is the real one and the board is drawn
    // by the view)
    let rw = l.rw.as_ref().unwrap();
    let sim = l.sim.as_ref().unwrap();
    let ags = &l.ags;
    let (cols, rows) = z.cells();
    let nf = night_of(hour);
    let mut s = Sc::new(1, 1, k, nf > 0.5, t);
    s.nf = nf;
    s.dusk = { let w = crate::ui::hd::rig::weights(hour); w[1] + w[3] };
    // the strain level, eased as the garden's fire is (never a step)
    // (it rises over 2.5 s and falls over 6: the garden clears first, then the ground cools)
    let h0 = l.heat.0;
    let tau = if m.heat > h0 { 2.5 } else { 6.0 };
    l.heat.0 = if l.heat.1.is_nan() || calm { m.heat } else { h0 + (m.heat - h0) * (1.0 - (-((t - l.heat.1).clamp(0.0, 1.0)) as f32 / tau).exp()) };
    l.heat.1 = t;
    if !calm && [2.5f32, 1.5].iter().any(|&x| h0 > x && l.heat.0 <= x) {
        l.cool = t;
    }
    (s.heat, s.cool, s.calm) = (l.heat.0, l.cool, calm);
    s.play = l.play.cast(&l.ids, rw);
    // (0.2 turns a second idle, 1 at full CPU; calm: still)
    if !calm { l.wheel.0 += if l.wheel.1.is_nan() { 0.0 } else { (t - l.wheel.1).clamp(0.0, 0.5) * (0.2 + 0.8 * m.cpu.clamp(0.0, 1.0) as f64) }; }
    l.wheel.1 = t; s.wheel = l.wheel.0;
    // (the last frame's canvas, drawn over: no new 4 MB a frame)
    let (cw, ch) = (cols * 2 * k, rows * 4 * k);
    s.steps = std::mem::take(&mut l.steps);
    s.cv = std::mem::replace(&mut l.cv, Canvas::new(1, 1));
    if (s.cv.w, s.cv.h) != (cw, ch) {
        s.cv = Canvas::new(cw, ch);
    }
    (s.cols, s.rows) = (cols, rows);
    s.top = 0;
    s.strip = 0;
    RWZ.with(|zz| zz.set(small(rw)));
    // the garden at the top (black under it, where it does not reach), then the ground, lit
    let w = s.cv.w as usize;
    let crust = (rw.crust * k) as usize;
    s.cv.px[(garden.h.max(0) as usize).min(crust) * w..crust * w].iter_mut().for_each(|p| *p = [0.0; 3]);
    if z.sky > 0 {
        paste(&mut s, garden, 0);
    } else {
        bare_sky(&mut s.cv, rw.crust * k, hour, l.heat.0);
    }
    let ats: Vec<At> = (0..ags.len()).map(|i| sim.at(i, t)).collect();
    let (mut ask, mut turn, mut subs) = (0, 0, 0u16);
    for (i, a) in ats.iter().enumerate() {
        // (every one waiting counts, whether the porch has a place to draw it or not)
        if a.act == Act::Wait {
            if ags[i].wk == Wk::Ask {
                ask += 1
            } else {
                turn += 1
            }
        }
        if a.st == St::Parked && a.room == rw.map(R::Meet) && a.act == Act::Work {
            subs += ags[i].s.sub;
        }
    }
    let mut mach = mach_of(m, l.share);
    mach.heat = l.heat.0;
    // (every number glides: the fires, the sap and the water climb and fall and never jump; the
    // cores the quickest)
    let (nc, dt) = (mach.cores.len(), (t - l.glide_t).clamp(0.0, 1.0));
    let mut now = mach.glides();
    if calm || l.glide.len() != now.len() || l.glide_t.is_nan() {
        l.glide = now.iter().map(|v| **v).collect();
    } else {
        for (i, (e, v)) in l.glide.iter_mut().zip(&mut now).enumerate() {
            *e += (**v - *e) * (1.0 - (-dt as f32 / if i < nc { 0.35 } else { 0.8 }).exp());
            **v = *e;
        }
        l.drip += dt * mach.day.drops();
    }
    mach.drip = l.drip;
    l.glide_t = t;
    // the slate keeps its last full board while nobody is at it, and eases to its writer's
    let who = chalker(rw, ags, &ats);
    let (seed, spot, on) = &mut l.chalk;
    let here = who == Some((*seed, *spot));
    let du = (t - l.chalk_t).clamp(0.0, 0.4) as f32 / 0.4;
    *on = if calm || l.chalk_t.is_nan() { here as i32 as f32 } else { (*on + if here { du } else { -du }).clamp(0.0, 1.0) };
    if let Some(w) = who.filter(|_| *on <= 0.0) {
        (*seed, *spot) = w;
        *on = if calm || l.chalk_t.is_nan() { 1.0 } else { 0.0 };
    }
    l.chalk_t = t;
    l.duos.step(rw, sim, ags, &ats, t, calm);
    let mood = l.folk.step(ags, &ats, t, calm);
    let mut cx = Cx { t0: t, rw, sim, ags, ats: &ats, m: &mach, t, ask, turn, oldest: 0.0, subs, chalk: l.chalk, duos: &l.duos.on, mood: &mood };
    cx.oldest = if calm { oldest } else { (0..ags.len()).filter(|&i| ats[i].act == Act::Wait).map(|i| cx.wait_age(i)).fold(0.0, f64::max) };
    lap.at("soil");
    let g = &mut l.ground;
    g.relight(&s, &cx);
    lap.at("relight");
    // the cage's roots poke up into the garden; from the crust down, whole rows
    for y in (rw.crust - 10).max(0) as usize * k as usize..crust {
        for x in 0..w {
            let c = g.lit[y * w + x];
            if c[0] >= 0.0 {
                s.cv.px[y * w + x] = c;
            }
        }
    }
    s.cv.px[crust * w..].copy_from_slice(&g.lit[crust * w..]);
    g.env(&mut s.cv, garden, crust, hour);
    lap.at("copy");
    // what moves behind the agents: drawn flat, then given the HD finish and the room's light
    // (the cached light, only where it drew)
    for q in &rw.rooms {
        s.rw_room_anim(q, &cx);
    }
    let (rx0, ry0, rx1, ry1) = (0, rw.tiers[0].0, rw.rooms_x1(), rw.boil.1);
    drawn(&mut g.drew, &s.cv, (&g.lit, 0), (ry0 * k, ry1 * k));
    if k == 2 {
        hd_finish(&mut s.cv, (rx0, ry0, rx1, ry1), Some((&g.lit, 0, &g.drew)));
    }
    g.light(&mut s.cv, rw, (&g.lit, 0), false);
    s.rw_hatch_beam(rw);
    s.rw_artery(&cx, (&g.vein.0, &g.vein.1));
    s.play_back(&cx);
    lap.at("anim");
    s.rw_life(&cx, &g.lmap, &mut l.life);
    lap.at("life");
    #[cfg(test)]
    {
        l.feet = ats.iter().enumerate().map(|(i, a)| (a.st != St::Out).then(|| { let o = s.lean(&cx, i); (a.x + o.0, a.y + o.1) })).collect();
    }
    // the agents (not lit: they are the brightest things in their rooms)
    let mut ord: Vec<usize> = (0..ags.len()).collect();
    ord.sort_by_key(|&i| (ats[i].st != St::Parked, (ats[i].y * 4.0) as i32, (ats[i].x * 4.0) as i32));
    for &i in &ord {
        s.rw_agent_toned(&cx, i);
    }
    for &i in &ord {
        s.rw_agent_props(&cx, i);
    }
    s.rw_duos(&cx, false);
    lap.at("agents");
    // what stands in front of them, finished and lit the same way (where it drew over the rooms
    // as they were before it)
    let (a0, a1) = ((ry0 * k * s.cv.w) as usize, (ry1 * k * s.cv.w) as usize);
    g.snap.clear();
    g.snap.extend_from_slice(&s.cv.px[a0..a1]);
    for q in &rw.rooms {
        s.rw_room_front(q, &cx);
    }
    drawn(&mut g.drew, &s.cv, (&g.snap, a0), (ry0 * k, ry1 * k));
    if k == 2 {
        hd_finish(&mut s.cv, (rx0, ry0, rx1, ry1), Some((&g.snap, a0, &g.drew)));
    }
    g.light(&mut s.cv, rw, (&g.snap, a0), true);
    for &i in &ord {
        s.rw_agent_glow(&cx, i);
    }
    s.rw_duos(&cx, true);
    lap.at("front+light");
    for q in &rw.rooms {
        s.rw_bulbs(q, &cx);
    }
    s.rw_net(&cx);
    s.rw_heat(&cx);
    s.rw_boiler(&cx);
    lap.at("boiler");
    s.rw_still(&cx);
    s.rw_surface(&cx);
    s.life_mole(&cx, garden, &mut l.life);
    s.play_front(&cx);
    // the sky and the fire on the ground between the rooms, then what glows through it
    let w4 = crate::ui::hd::rig::weights(hour);
    let tint = soil_tint(hour);
    let vio = sstep(((l.heat.0 - 2.0) / 0.9).clamp(0.0, 1.0));
    let tint = [tint[0] * (1.0 - 0.14 * vio), tint[1] * (1.0 - 0.26 * vio), tint[2] * (1.0 - 0.02 * vio)];
    l.ground.shade(&mut s.cv, tint, 0.25 * (w4[1] + w4[3]));
    s.rw_fire_down(&cx, &l.ground.cracks);
    lap.at("flaskvein");
    let open = ats.iter().any(|a| a.st == St::Walk && (a.x - rw.hatch as f32).abs() < 2.0 && a.y < rw.tiers[0].0 as f32 + 4.0);
    s.rw_hatch(rw, if open { 1.0 } else { 0.0 }, sim.wait_lit(t));
    lap.at("rest");
    // the words: each room's name on its board, the porch's lit sign in front of everyone (they go
    // and come with the words: `Play::bare`)
    let bare = l.play.bare;
    let under = (bare > 0.0 && bare < 1.0).then(|| s.cv.px.clone());
    if bare < 1.0 {
        s.rw_boards(&cx, &l.ground.boards);
        // (every one waiting counts, drawn or not)
        s.porch_sign(rw, ask + turn, cx.oldest, if calm { (ask + turn > 0) as i32 as f32 } else { sim.wait_lit(t) }, &mut l.ground.halo);
        s.rw_wait_chips(&cx);
    }
    if let Some(u) = under {
        s.cv.px.iter_mut().zip(&u).for_each(|(p, u)| *p = mix(*p, *u, bare));
    }
    lap.at("signs");
    l.moving = ats.iter().any(|a| a.st != St::Parked && a.st != St::Out);
    l.tx = s.tx.drain(..).map(|x| LiveTx { x: x.x, y: x.y, s: x.s, c: x.c, bold: x.bold }).collect();
    l.night = nf;
    l.glass = rw.room(R::Web).map(|q| { let (x, y, r) = eyeglass(q); [x - r, y - r, x + r, y + r].map(|v| v as i32) });
    l.keep = s.keep;
    l.cv = s.cv;
    l.steps = s.steps;
}

/// a piecewise-linear ramp through (x, y) points (flat past the ends)
fn ramp(x: f32, pts: &[(f32, f32)]) -> f32 {
    if x <= pts[0].0 { return pts[0].1; }
    for w in pts.windows(2) { if x <= w[1].0 { let u = (x - w[0].0) / (w[1].0 - w[0].0).max(1e-6); return w[0].1 + (w[1].1 - w[0].1) * u; } }
    pts[pts.len() - 1].1
}

impl Sc {
    /// Heat comes up from the kilns (the eased strain, 0..3): a crimson underglow over the
    /// boiler band and the bottom tier's floor from level 1 (alpha 0.14), up to the bottom tier's
    /// mid-height by level 2 (0.22 at the floor, falling off as (1-d)²), to its ceiling on fire.
    fn rw_heat(&mut self, cx: &Cx) {
        let (rw, k, h) = (cx.rw, self.k, cx.m.heat);
        let a0 = ramp(h, &[(0.5, 0.0), (1.0, 0.14), (2.0, 0.22), (3.0, 0.26)]);
        if a0 < 0.004 || self.cv.px.is_empty() { return; }
        let &(c, f) = rw.tiers.last().unwrap();
        let reach = ramp(h, &[(1.0, 0.5), (2.0, (f - c) as f32 * 0.5), (3.0, (f - c) as f32)]);
        let col = hx(0xc8405a); let kf = k as f32;
        let x1 = (rw.vault.0 * k).min(self.cv.w);
        let ytop = ((f as f32 - reach) * kf) as i32;
        for y in ytop.max(0)..(rw.boil.3 * k).min(self.cv.h) {
            let ys = (y as f32 + 0.5) / kf;
            let a = if ys >= f as f32 { a0 * if ys >= rw.boil.1 as f32 { 0.35 } else { 1.0 } } else { let d = (f as f32 - ys) / reach.max(0.01); a0 * (1.0 - d).max(0.0).powi(2) };
            if a < 0.004 { continue; }
            let o = (y * self.cv.w) as usize;
            for p in &mut self.cv.px[o..o + x1 as usize] { *p = [p[0] + (col[0] - p[0]) * a * 0.6 + col[0] * a * 0.25, p[1] + (col[1] - p[1]) * a * 0.6, p[2] + (col[2] - p[2]) * a * 0.6]; }
        }
    }

    /// The burning garden comes down through the soil (from level 2½): glowing cracks from the
    /// turf to the top tier's ceiling, breathing (never on and off), fading left to right as it
    /// cools; embers sifting down; and at each cooling beat, white steam off every kiln's flue
    /// and the hot spring. Calm: the cracks alone, still.
    fn rw_fire_down(&mut self, cx: &Cx, cracks: &[Vec<(f32, f32)>]) {
        let (rw, k, h, t) = (cx.rw, self.k, cx.m.heat, self.t);
        let on = sstep(((h - 2.2) / 0.8).clamp(0.0, 1.0));
        let kf = k as f32;
        // (the memory vein's own band: the cracks pass behind it)
        let vein = |x: f32, y: f32| { let y0 = (Self::vein_y(rw) + Self::vein_bend(x as i32)) as f32; y >= y0 - 1.0 && y < y0 + 5.0 && x < (rw.vault.0 + 6) as f32 };
        if on > 0.01 {
            let breath = if self.calm { 1.0 } else { 0.8 + 0.2 * (t * std::f64::consts::TAU * 0.25).sin() as f32 };
            let since = t - self.cool; let wave = if since >= 0.0 && since < 3.0 && h < 2.6 { since as f32 / 3.0 } else { -1.0 };
            let crack = hx(0xc8405a); let core = hx(0xff8a90);
            for (ci, c) in cracks.iter().enumerate() {
                let x0 = c[0].0 / rw.vault.0 as f32;
                let fade = if wave >= 0.0 { (1.0 - (wave * 1.4 - x0) * 4.0).clamp(0.0, 1.0) } else { 1.0 };
                let a = 0.7 * on * breath * fade * (0.8 + 0.2 * hsh(ci as i32, 77));
                if a < 0.01 { continue; }
                for w in c.windows(2) {
                    let n = (((w[1].0 - w[0].0).abs().max((w[1].1 - w[0].1).abs())) * kf * 1.5).ceil().max(1.0) as i32;
                    for j in 0..=n { let u = j as f32 / n as f32; let (x, y) = (w[0].0 + (w[1].0 - w[0].0) * u, w[0].1 + (w[1].1 - w[0].1) * u);
                        if vein(x, y) { continue; }
                        let (px, py) = ((x * kf) as i32, (y * kf) as i32);
                        self.cv.blend(px, py, if k == 2 { core } else { crack }, a);
                        if k == 2 { self.cv.blend(px + 1, py, crack, a * 0.6); self.cv.blend(px - 1, py, crack, a * 0.25); } }
                }
            }
        }
        if self.calm { return; }
        // embers: ash with a crimson heart, a faint glow, 4–6 s down through the soil
        if h > 2.2 {
            let n = 6 + ((h - 2.2) * 2.6) as i32; let (y0, y1) = (rw.crust as f32 + 2.0, rw.tiers[0].0 as f32 - 1.0);
            for i in 0..n.min(8) {
                let per = 4.0 + 2.0 * hsh(i, 901) as f64; let u = ((t / per) + hsh(i, 902) as f64).fract() as f32;
                let x = 8.0 + hsh(i, 903 + ((t / per + hsh(i, 902) as f64).floor() as i32 % 50)) * (rw.vault.0 as f32 - 16.0) + (u * 9.0).sin() * 1.5;
                let y = y0 + (y1 - y0) * u; let a = (1.0 - u).min(u * 6.0).min(1.0) * ((h - 2.2) / 0.8).min(1.0);
                self.glow(x + 0.5, y + 0.5, 3.0, hx(0xe0505a), 0.2 * a);
                self.ra(x as i32, y as i32, x as i32 + 2, y as i32 + 2, hx(0x8a8488), a);
                if k == 2 { self.cv.blend((x * 2.0) as i32 + 1, (y * 2.0) as i32 + 1, hx(0xe0505a), a); } else { self.cv.blend(x as i32, y as i32, hx(0xe0505a), a * 0.8); }
            }
        }
        // the cooling beat: three puffs of white steam off each flue and the spring, 1.2 s
        let since = t - self.cool;
        if (0.0..1.7).contains(&since) {
            let mut src: Vec<(f32, f32)> = kiln_spots(rw, cx.m.cores.iter().map(|c| c.0)).iter().map(|&(x, w, _)| ((x + w / 2) as f32, rw.boil.1 as f32 - 1.0)).collect();
            if let Some(q) = rw.room(R::Lounge) { for j in 0..3 { src.push((q.x0 as f32 + 20.0 + j as f32 * 22.0, q.fy as f32 - 6.0)); } }
            for (si, (sx, sy)) in src.into_iter().enumerate() {
                for j in 0..3 { let u = ((since - j as f64 * 0.2) / 1.2) as f32; if !(0.0..1.0).contains(&u) { continue; }
                    let (px, py) = (sx + (u * 5.0 + si as f32).sin() * 1.2, sy - u * 7.0); let r = 1.0 + 2.0 * u;
                    for yy in ((py - r) * kf) as i32..=((py + r) * kf) as i32 { for xx in ((px - r) * kf) as i32..=((px + r) * kf) as i32 {
                        let d = ((xx as f32 + 0.5) / kf - px).hypot((yy as f32 + 0.5) / kf - py) / r; if d < 1.0 { self.cv.blend(xx, yy, hx(0xf0f4f8), 0.55 * (1.0 - u) * (1.0 - d * d)); } } }
                }
            }
        }
    }

    /// The light down the hatch: a cool moon beam at night, faint warm daylight by day, from the
    /// crust down the ladder to the porch floor.
    fn rw_hatch_beam(&mut self, rw: &Rw) {
        let nf = self.nf; let (x, y0, y1) = (rw.hatch as f32 + 0.5, rw.crust as f32, rw.tiers[0].1 as f32);
        // (by night the moon comes down it, a brighter core, and lies on the porch floor)
        let (c, a) = (mix(hx(0xfff4dc), hx(0xb8c8ff), nf), 0.17 + 0.13 * nf);
        let k = self.k; let kf = k as f32;
        for y in (y0 * kf) as i32..(y1 * kf) as i32 { let u = ((y as f32 / kf) - y0) / (y1 - y0); let hw = 3.0 + 4.0 * u;
            for xx in ((x - hw) * kf) as i32..((x + hw) * kf) as i32 { let fx = (xx as f32 + 0.5) / kf - x; let d = (fx / hw).abs(); let core = if fx.abs() < 1.0 { 1.0 + 0.6 * nf } else { 1.0 }; self.cv.blend(xx, y, c, (a * core * (1.0 - d * d) * (1.0 - 0.4 * u)).min(0.6)); } }
        if nf > 0.02 { let fy = y1 - 1.0; for yy in ((fy - 1.0) * kf) as i32..((fy + 1.0) * kf) as i32 { for xx in ((x - 7.0) * kf) as i32..((x + 7.0) * kf) as i32 {
            let (dx, dy) = (((xx as f32 + 0.5) / kf - x) / 7.0, ((yy as f32 + 0.5) / kf - fy) / 1.0); let d = dx * dx + dy * dy; if d < 1.0 { self.cv.blend(xx, yy, hx(0xb8c8ff), 0.30 * nf * (1.0 - d)); } } } }
    }
}

/// How far into the night the garden's sky is, 0..1: its phases weighed as it crossfades them
/// (night 1, dusk ½, dawn 0.4, day 0), so lamps and ambient follow the sky with no step.
fn night_of(hour: f64) -> f32 { let w = crate::ui::hd::rig::weights(hour); w[0] + 0.4 * w[1] + 0.5 * w[3] }
/// The sky's tint on the top of the soil (a multiply): neutral by day, rose at dawn and dusk,
/// blue at night.
fn soil_tint(hour: f64) -> Rgb {
    let w = crate::ui::hd::rig::weights(hour);
    let ph = [[0.64, 0.70, 0.92], [0.98, 0.86, 0.90], [1.0, 1.0, 1.0], [0.96, 0.84, 0.90]];
    let mut t = [0.0; 3];
    for (p, wi) in ph.iter().zip(w) { for c in 0..3 { t[c] += p[c] * wi; } }
    t
}

/// Something that is drawn the same in every frame, kept as its px: (first, colours) runs.
#[derive(Default)]
struct Stamp(Vec<(u32, Vec<Rgb>)>);

impl Stamp {
    /// What `draw` sets on a bare canvas of this size (opaque px only: there is nothing under it
    /// to blend with).
    fn of(cols: i32, rows: i32, k: i32, draw: impl FnOnce(&mut Sc)) -> Stamp {
        const BARE: Rgb = [-9.0; 3];
        let mut s = Sc::new(cols, rows, k, false, 0.0);
        s.top = 0;
        s.cv.px.fill(BARE);
        draw(&mut s);
        let w = s.cv.w as usize;
        let mut runs: Vec<(u32, Vec<Rgb>)> = vec![];
        for (i, &p) in s.cv.px.iter().enumerate().filter(|(_, p)| **p != BARE) {
            match runs.last_mut() {
                Some((a, v)) if *a as usize + v.len() == i && !i.is_multiple_of(w) => v.push(p),
                _ => runs.push((i as u32, vec![p])),
            }
        }
        Stamp(runs)
    }
}

impl Sc {
    /// A stamp put on with `l` of its light (1: as it is).
    fn stamp_lit(&mut self, st: &Stamp, l: f32) {
        for (i, v) in &st.0 {
            self.cv.px[*i as usize..*i as usize + v.len()].iter_mut().zip(v).for_each(|(p, c)| *p = c.map(|x| x * l));
        }
    }
    fn stamp(&mut self, st: &Stamp) {
        for (i, v) in &st.0 {
            self.cv.px[*i as usize..*i as usize + v.len()].copy_from_slice(v);
        }
    }
}

/// What `Sc::on_step` keeps of one thing: the step it was drawn at, the px under it then, and those
/// px with it on them.
#[derive(Default)]
struct Step {
    at: Option<(i64, [i32; 4])>,
    under: Vec<Rgb>,
    out: Vec<Rgb>,
}

impl Sc {
    /// Something hand-drawn, that moves `fps` times a second and not in every frame: `draw` paints
    /// it inside `x0..x1`, `y0..y1` (std px), and until its next step the same px are put back, as
    /// long as what lies under it is the same too. What else it goes by (a load, a level) is read
    /// at each step. `slot`: which one it is (see `SLOT_*`); calm mode draws no frame twice.
    fn on_step(&mut self, slot: usize, fps: f64, (x0, y0, x1, y1): (i32, i32, i32, i32), draw: impl FnOnce(&mut Sc)) {
        let (k, w, h) = (self.k, self.cv.w, self.cv.h);
        let r @ [x0, y0, x1, y1] = [(x0 * k).clamp(0, w), (y0 * k).clamp(0, h), (x1 * k).clamp(0, w), (y1 * k).clamp(0, h)];
        if self.calm || x1 <= x0 || y1 <= y0 {
            return draw(self);
        }
        if self.steps.len() <= slot {
            self.steps.resize_with(slot + 1, Step::default);
        }
        let n = (x1 - x0) as usize;
        let rows = move || (y0..y1).map(move |y| (y * w + x0) as usize).map(move |o| o..o + n);
        let mut st = std::mem::take(&mut self.steps[slot]);
        let at = Some(((self.t * fps).floor() as i64, r));
        if st.at == at && rows().zip(st.under.chunks(n)).all(|(o, u)| same_px(&self.cv.px[o], u)) {
            for (o, v) in rows().zip(st.out.chunks(n)) {
                self.cv.px[o].copy_from_slice(v);
            }
        } else {
            let grab = |v: &mut Vec<Rgb>, px: &[Rgb]| {
                v.clear();
                rows().for_each(|o| v.extend_from_slice(&px[o]));
            };
            st.at = at;
            grab(&mut st.under, &self.cv.px);
            draw(self);
            grab(&mut st.out, &self.cv.px);
        }
        self.steps[slot] = st;
    }
}
#[cfg(test)]
impl Live {
    pub(crate) fn forget_steps(&mut self) {
        self.steps.clear();
    }
}
const SLOT_VEIN: usize = 0;
const SLOT_CISTERN: usize = 1;
const SLOT_GEMS: usize = 2;
const SLOT_FLASK: usize = 3;
const SLOT_POOL: usize = 4;
const SLOT_SHORE: usize = 5;
/// (and one for each kiln after it)
const SLOT_KILNS: usize = 6;

/// Whether two rows of px are the same, bit for bit.
fn same_px(a: &[Rgb], b: &[Rgb]) -> bool {
    // SAFETY: both are read as the plain floats they are, as many bytes as both have
    a.len() == b.len() && unsafe { libc::memcmp(a.as_ptr().cast(), b.as_ptr().cast(), std::mem::size_of_val(a)) } == 0
}

/// The still picture under the agents: the soil, each room's walls and still things, the shafts,
/// painted once per layout; each room's light, kept as a multiplier per device px and computed
/// again only when what it comes from changes (see `room_light`).
#[derive(Default)]
struct Ground {
    /// unlit (-1: nothing here, the garden shows)
    flat: Vec<Rgb>,
    /// the light: a multiplier per device px (1 outside the rooms)
    lmap: Vec<Rgb>,
    /// the haze that light makes in the air, added over it
    haze: Vec<Rgb>,
    /// each room's things' lit edges (a px, how much of the room's light it catches)
    rims: Vec<Vec<(u32, f32)>>,
    /// flat × lmap + haze, and what gives light itself
    lit: Vec<Rgb>,
    /// each room's light key, and when it was last lit
    keys: Vec<u64>,
    lit_at: Vec<f64>,
    /// the rooms as they were before the things in front of the agents (a frame's scratch)
    snap: Vec<Rgb>,
    /// which blocks of the rooms the last layer drew in (see `drawn`)
    drew: Vec<bool>,
    /// the turf's px (index, and its shade against the turf's mean)
    turf: Vec<(u32, f32)>,
    /// the ground between the rooms, in runs of px (first, how many, how much of the sky's tint:
    /// 1 under the turf, 0.55 at the kilns); the top tier's beams' top edge (first, how many)
    shade: Vec<(u32, u32, f32)>,
    rim: Vec<(u32, u32)>,
    /// glowing cracks in the soil band when the garden burns (std px polylines)
    cracks: Vec<Vec<(f32, f32)>>,
    /// the memory vein's bed, and the roots over it
    vein: (Stamp, Stamp),
    /// the rooms' name boards, and where each hangs
    boards: Vec<(NameBoard, Stamp)>,
    /// the light round the porch's sign
    halo: Halo,
    w: i32,
    k: i32,
}

impl Ground {
    /// The sky's share of the ground, over the copied picture: the turf takes the colour of the
    /// garden's grass above it (60%, keeping its own shading: dawn, dusk, night and fire come
    /// down with it), and the top 12 px of soil take the sky's tint, fading with depth.
    fn env(&self, cv: &mut Canvas, garden: &Canvas, crust: usize, hour: f64) {
        let (w, k) = (cv.w as usize, self.k as usize);
        let gy = crust.saturating_sub(1);
        if !self.turf.is_empty() && garden.w as usize == w && (gy as i32) < garden.h {
            // the grass row, smoothed over 7 px (a flower or an agent's foot does not tint it)
            let row = &garden.px[gy * w..gy * w + w];
            let mut acc = vec![[0.0f32; 3]; w + 1];
            for x in 0..w { for c in 0..3 { acc[x + 1][c] = acc[x][c] + row[x][c]; } }
            let grass = |x: usize| { let (a, b) = (x.saturating_sub(3), (x + 4).min(w)); let n = (b - a) as f32; [(acc[b][0] - acc[a][0]) / n, (acc[b][1] - acc[a][1]) / n, (acc[b][2] - acc[a][2]) / n] };
            let mut col = usize::MAX; let mut gc = [0.0; 3];
            for &(i, shade) in &self.turf {
                let x = i as usize % w; if x != col { col = x; gc = grass(x); }
                let p = &mut cv.px[i as usize]; let t = [gc[0] * shade, gc[1] * shade, gc[2] * shade];
                *p = [p[0] + (t[0] - p[0]) * 0.6, p[1] + (t[1] - p[1]) * 0.6, p[2] + (t[2] - p[2]) * 0.6];
            }
        } else {
            // (no garden over it: its own green, by the light of the hour)
            let t = soil_tint(hour);
            for &(i, _) in &self.turf {
                let p = &mut cv.px[i as usize];
                *p = [p[0] * t[0], p[1] * t[1], p[2] * t[2]];
            }
        }
        let _ = k;
    }
    /// The sky and the fire on the ground between the rooms (the soil band, the frames, beams and
    /// shafts), at the end of the frame, over the pipes and roots: `tint` multiplied in, fading
    /// with depth (full under the turf, 55% at the kilns); `rim`, a rose light on the top tier's
    /// beams at dusk and dawn.
    fn shade(&self, cv: &mut Canvas, tint: Rgb, rim: f32) {
        if tint != [1.0; 3] {
            for &(i0, n, fade) in &self.shade {
                let m = [1.0 + (tint[0] - 1.0) * fade, 1.0 + (tint[1] - 1.0) * fade, 1.0 + (tint[2] - 1.0) * fade];
                for p in &mut cv.px[i0 as usize..(i0 + n) as usize] { *p = [p[0] * m[0], p[1] * m[1], p[2] * m[2]]; }
            }
        }
        if rim > 0.004 {
            for &(i0, n) in &self.rim { for p in &mut cv.px[i0 as usize..(i0 + n) as usize] { *p = mix(*p, hx(0xe8a0b0), rim); } }
        }
    }
    fn paint(rw: &Rw, z: LiveSize, k: i32, cores: &[bool]) -> Ground {
        let (cols, rows) = z.cells();
        let mut s = Sc::new(cols, rows, k, false, 0.0);
        s.top = 0;
        s.cv.px.iter_mut().for_each(|p| *p = [-1.0; 3]);
        s.rw_soil(rw);
        s.rw_cage(rw);
        s.rw_rootlets(rw);
        if k == 2 {
            hd_finish(&mut s.cv, (0, rw.crust, rw.w, rw.h), None);
        }
        // the turf (green, just under the crust): it takes the garden's grass colour each frame
        let w = s.cv.w as usize;
        let lum = |c: Rgb| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        let rows = (rw.crust * k) as usize..((rw.crust + 9) * k) as usize;
        let green: Vec<u32> = rows.flat_map(|y| (0..w).map(move |x| (y * w + x) as u32)).filter(|&i| { let c = s.cv.px[i as usize]; c[0] >= 0.0 && c[1] > c[0] * 1.08 && c[1] > c[2] * 1.15 }).collect();
        let mean = if green.is_empty() { 1.0 } else { green.iter().map(|&i| lum(s.cv.px[i as usize])).sum::<f32>() / green.len() as f32 };
        let turf: Vec<(u32, f32)> = green.iter().map(|&i| (i, lum(s.cv.px[i as usize]) / mean.max(1.0))).collect();
        for q in &rw.rooms {
            s.rw_chamber2(q);
            s.rw_frame2(q);
        }
        let bare = s.cv.px.clone();
        for q in &rw.rooms {
            s.rw_room_static(q, rw);
            s.rw_room_lamps(q);
            s.rw_fringe(q);
        }
        s.rw_shafts(rw);
        let things: Vec<bool> = s.cv.px.iter().zip(&bare).map(|(a, b)| a != b).collect();
        if k == 2 {
            hd_finish(&mut s.cv, (0, rw.tiers[0].0, rw.rooms_x1(), rw.boil.1), None);
        }
        let rims = rw.rooms.iter().map(|q| stand_out(&mut s.cv, &things, k, (q.x0 + 3, q.ceil + 2, q.x1 - 3, q.fy))).collect();
        s.rw_band_still(rw, cores);
        let n = s.cv.px.len();
        for p in s.cv.px.iter_mut() {
            *p = tame(*p);
        }
        // the ground between the rooms: runs of px outside every room's lit inside, off the turf
        let wi = s.cv.w;
        let turf_at: std::collections::HashSet<u32> = turf.iter().map(|t: &(u32, f32)| t.0).collect();
        let mut shade = vec![];
        let (y0, y1) = (rw.crust * k, rw.boil.1 * k);
        for y in y0..y1 {
            let ys = y / k;
            let fade = 1.0 - 0.45 * (ys - rw.crust) as f32 / (rw.boil.1 - rw.crust).max(1) as f32;
            let xe = if ys < rw.vault.1 || (ys >= rw.vault.3 && rw.rooms_x1() > rw.vault.0) { wi } else { (rw.vault.0 * k).min(wi) };
            let inside = |x: i32| rw.rooms.iter().any(|q| ys >= q.ceil + 2 && ys < q.fy + LIP && x / k >= q.x0 + 3 && x / k < q.x1 - 3);
            let mut x = 0;
            while x < xe {
                let i = (y * wi + x) as u32;
                if inside(x) || turf_at.contains(&i) || s.cv.px[i as usize][0] < 0.0 { x += 1; continue; }
                let mut e = x + 1;
                while e < xe && !inside(e) && !turf_at.contains(&((y * wi + e) as u32)) && s.cv.px[(y * wi + e) as usize][0] >= 0.0 { e += 1; }
                shade.push((i, (e - x) as u32, fade));
                x = e;
            }
        }
        let rim = rw.rooms.iter().filter(|q| q.fy == rw.tiers[0].1).map(|q| (((q.ceil * k) * wi + q.x0 * k) as u32, ((q.x1 - q.x0) * k) as u32)).collect();
        // the cracks: 6–10, from under the turf down to the top tier's ceiling, zigzagging
        let (ca, cb) = (rw.crust as f32 + 3.0, rw.tiers[0].0 as f32);
        let nc = (rw.vault.0 / 28).clamp(6, 10);
        let cracks = (0..nc).map(|i| {
            let mut x = (i as f32 + 0.3 + 0.4 * hsh(i, 301)) * rw.vault.0 as f32 / nc as f32;
            let mut y = ca; let mut pts = vec![(x, y)];
            while y < cb { y = (y + 1.2 + hsh(i, 302 + y as i32) * 1.6).min(cb); x += (hsh(i, 340 + y as i32) - 0.5) * 2.6; pts.push((x, y)); }
            pts
        }).collect();
        let (cols, rows) = z.cells();
        let vein = (Stamp::of(cols, rows, k, |s| s.rw_artery_still(rw, false)), Stamp::of(cols, rows, k, |s| s.rw_artery_still(rw, true)));
        let boards = name_boards(rw).into_iter().map(|b| (b, Stamp::of(cols, rows, k, |s| s.rw_board_still(&b, rw)))).collect();
        Ground { vein, boards, halo: Halo::default(), rims, haze: vec![[0.0; 3]; n], lit: s.cv.px.clone(), flat: s.cv.px, lmap: vec![[1.0; 3]; n], keys: vec![u64::MAX; rw.rooms.len()], lit_at: vec![0.0; rw.rooms.len()], snap: vec![], drew: vec![], turf, shade, rim, cracks, w: s.cv.w, k }
    }
    /// Each room's light, again where it changed (on twos, as the fires are: a lamp that comes up
    /// as someone walks by takes a dozen steps, and each lights and sends the whole room anew).
    fn relight(&mut self, s: &Sc, cx: &Cx) {
        let (w, k) = (self.w, self.k);
        for (ri, q) in cx.rw.rooms.iter().enumerate() {
            let (r, amb, ls) = s.room_light(q, cx);
            let key = light_key(r, amb, &ls);
            let soon = !s.calm && self.keys[ri] != u64::MAX && (0.0..0.06).contains(&(s.t - self.lit_at[ri]));
            if key == self.keys[ri] || soon {
                continue;
            }
            (self.keys[ri], self.lit_at[ri]) = (key, s.t);
            light_map(&mut self.lmap, &mut self.haze, w, k, r, amb, &ls);
            for y in r.1 * k..r.3 * k {
                let o = (y * w) as usize;
                for i in o + (r.0 * k) as usize..o + (r.2 * k) as usize {
                    self.lit[i] = tame(lit_px(self.flat[i], self.lmap[i], self.haze[i]));
                }
            }
            // the rims: the light above each thing's edge, over its own colour
            let key = hue(q.r).key;
            let rim = 0.12 + 0.08 * cx.lit(q.r);
            for &(i, a) in &self.rims[ri] {
                let (p, l) = (&mut self.lit[i as usize], self.lmap[i as usize]);
                *p = tame([p[0] + key[0] * l[0] * a * rim, p[1] + key[1] * l[1] * a * rim, p[2] + key[2] * l[2] * a * rim]);
            }
            let mut e = Sc::new(1, 1, k, false, s.t);
            (e.nf, e.dusk) = (s.nf, s.dusk);
            (e.cv.w, e.cv.h) = (w, self.lit.len() as i32 / w);
            e.cv.px = std::mem::take(&mut self.lit);
            // (past the room's own rect nothing is painted anew, so a glow there would add up)
            e.clip = [r.0 * k, r.1 * k, r.2 * k, r.3 * k];
            e.rw_room_glows(q, cx);
            self.lit = e.cv.px;
        }
    }
    /// Light what was drawn in the rooms this frame: where it differs from `under` (what was
    /// there before it was drawn; its first px is px `off` of the canvas).
    /// (`keep_warm`: the porch keeps its amber, the waiters' bells and letters; every other
    /// room's colours are held under the warm budget)
    fn light(&self, cv: &mut Canvas, rw: &Rw, (under, off): (&[Rgb], usize), keep_warm: bool) {
        let (w, k) = (self.w as usize, self.k);
        let per = w.div_ceil(DREW_W);
        for q in &rw.rooms {
            let (x0, y0, x1, y1) = (((q.x0 + 3) * k) as usize, ((q.ceil + 2) * k) as usize, ((q.x1 - 3) * k) as usize, ((q.fy + LIP) * k) as usize);
            for y in y0..y1 {
                for b in x0 / DREW_W..x1.div_ceil(DREW_W) {
                    if !self.drew[y / DREW_H * per + b] {
                        continue;
                    }
                    let run = y * w + (b * DREW_W).max(x0)..y * w + ((b + 1) * DREW_W).min(x1);
                    if same_px(&cv.px[run.clone()], &under[run.start - off..run.end - off]) {
                        continue;
                    }
                    for i in run {
                        let p = cv.px[i];
                        if p != under[i - off] {
                            let c = lit_px(p, self.lmap[i], self.haze[i]);
                            cv.px[i] = if keep_warm && q.r == R::Front { c } else { tame(c) };
                        }
                    }
                }
            }
        }
    }
}

/// Sets a room's things off from its wall (`things`: the px they were drawn on): a shadow of each
/// on what is behind it, down and to the right, and its upper edges, for the light to catch.
/// `x0..x1`, `y0..y1`: std px.
fn stand_out(cv: &mut Canvas, things: &[bool], k: i32, (x0, y0, x1, y1): (i32, i32, i32, i32)) -> Vec<(u32, f32)> {
    let w = cv.w;
    let at = |x: i32, y: i32| x >= x0 * k && y >= y0 * k && things[(y * w + x) as usize];
    let mut rims = vec![];
    for y in y0 * k..y1 * k {
        for x in x0 * k..x1 * k {
            let i = (y * w + x) as usize;
            if !things[i] {
                let a = if at(x - k / 2, y - k) { 0.42 } else if at(x - k, y - 2 * k) { 0.26 } else { 0.0 };
                if a > 0.0 {
                    cv.px[i] = mix(cv.px[i], [4.0, 3.0, 12.0], a);
                }
            } else if !at(x, y - 1) {
                rims.push((i as u32, 1.0));
            } else if !at(x - 1, y) {
                rims.push((i as u32, 0.5));
            }
        }
    }
    rims
}

/// The warm budget: amber and gold (hue 22°–58°) are the waiters' alone, so the rooms' own
/// colours, lit, are held under saturation 0.5 there (hue and value kept).
fn tame(p: Rgb) -> Rgb {
    let mx = p[0].max(p[1]).max(p[2]);
    let mn = p[0].min(p[1]).min(p[2]);
    if mx < 110.0 || mx - mn <= 0.5 * mx || p[0] != mx || p[2] != mn {
        return p;
    }
    let h = 60.0 * (p[1] - p[2]) / (mx - mn);
    if !(22.0..=58.0).contains(&h) {
        return p;
    }
    // (scale the distance from the top down so that saturation is 0.5)
    let f = 0.5 * mx / (mx - mn);
    [mx - (mx - p[0]) * f, mx - (mx - p[1]) * f, mx - (mx - p[2]) * f]
}

/// Where a layer drew, in blocks of `DREW_W` by `DREW_H` px: most of the rooms is still in any
/// frame, so what follows a layer (its finish, its light) only looks at the blocks it changed.
/// `under`: the picture before it (its first px is the canvas's px `.1`); rows `y0..y1`.
fn drawn(mask: &mut Vec<bool>, cv: &Canvas, (under, off): (&[Rgb], usize), (y0, y1): (i32, i32)) {
    let w = cv.w as usize;
    let per = w.div_ceil(DREW_W);
    mask.clear();
    mask.resize(per * (cv.h as usize).div_ceil(DREW_H), false);
    for y in y0.max(0) as usize..y1.min(cv.h) as usize {
        let (a, b) = (&cv.px[y * w..(y + 1) * w], &under[y * w - off..(y + 1) * w - off]);
        for ((m, a), b) in mask[y / DREW_H * per..].iter_mut().zip(a.chunks(DREW_W)).zip(b.chunks(DREW_W)) {
            *m = *m || !same_px(a, b);
        }
    }
}
const DREW_W: usize = 16;
const DREW_H: usize = 8;

/// HD finish for art drawn on the standard grid (each standard px a flat 2×2 block): a rim one
/// device px wide where a shape meets what is behind it (light on its top and left edges, a
/// contact shadow on what lies under it) and a fine grain on flat surfaces, so the rooms read at
/// the garden's resolution. Blocks that are not flat (drawn at device px already: glows, agents,
/// light pools) are left alone. `x0..x1`, `y0..y1`: standard px; `only`: blocks to touch (those
/// a layer changed: where they differ from this picture, whose first px is the canvas's px
/// `.1`), else all
/// (and the blocks `drawn` found, so the rest is not looked at).
fn hd_finish(cv: &mut Canvas, (x0, y0, x1, y1): (i32, i32, i32, i32), only: Option<(&[Rgb], usize, &[bool])>) {
    let w = cv.w as usize;
    let lum = |c: Rgb| c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114;
    let (x0, y0) = (x0.max(1), y0.max(1));
    let (x1, y1) = (x1.min(cv.w / 2 - 1), y1.min(cv.h / 2 - 1));
    let px = &mut cv.px;
    const HI: Rgb = [255.0, 244.0, 220.0];
    const E: f32 = 10.0;
    // bottom-up, right to left: the block above and the one to the left are still as drawn when
    // a block looks at them (only a block's own four px change)
    const B: i32 = DREW_W as i32 / 2;
    let per = w.div_ceil(DREW_W);
    for by in (y0..y1).rev() {
        for bx in (x0 / B..(x1 + B - 1) / B).rev().filter(|b| only.is_none_or(|o| o.2[by as usize * 2 / DREW_H * per + *b as usize])).flat_map(|b| ((b * B).max(x0)..((b + 1) * B).min(x1)).rev()) {
            let (i, j) = ((by * 2) as usize * w + (bx * 2) as usize, (by * 2 + 1) as usize * w + (bx * 2) as usize);
            let c = px[i];
            if px[i + 1] != c || px[j] != c || px[j + 1] != c || only.is_some_and(|(m, o, _)| m[i - o] == c) {
                continue;
            }
            let (l, up, left) = (lum(c), lum(px[i - w]), lum(px[i - 1]));
            // grain: a faint per-device-px texture on flat colour
            let h = (bx as u32).wrapping_mul(0x9E37_79B1) ^ (by as u32).wrapping_mul(0x85EB_CA77);
            let h = h ^ (h >> 15);
            let g = |s: u32| 1.0 + 0.11 * (((h >> s) & 0xff) as f32 / 255.0 - 0.5);
            let sc = |c: Rgb, v: f32| [c[0] * v, c[1] * v, c[2] * v];
            let (mut a, mut b, mut cc, d) = (sc(c, g(0)), sc(c, g(8)), sc(c, g(16)), sc(c, g(24)));
            if l > up + E {
                // a lit top edge
                a = mix(c, HI, 0.30);
                b = a;
            } else if up > l + E {
                // in the shadow of what is above
                a = mix(c, [0.0; 3], 0.35);
                b = a;
            }
            if l > left + E {
                cc = mix(c, HI, 0.15);
                if l <= up + E {
                    a = cc;
                }
            }
            (px[i], px[i + 1], px[j], px[j + 1]) = (a, b, cc, d);
        }
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::tokens::state::Activity as A;

    fn ag(id: &str, work: Option<A>, wait: Option<f64>) -> LiveAg {
        LiveAg { id: id.into(), provider: "claude".into(), project: "demo-lab".into(), model: "opus-5.5".into(), work, wait: wait.map(|s| (true, s)), ..Default::default() }
    }

    /// A minute of a made-up afternoon at 8 fps: agents change what they do, one arrives, one
    /// leaves, one starts waiting. Nobody moves further in a frame than the fastest way of
    /// getting about allows; the newcomer comes down the hatch; the leaver goes up it.
    #[test]
    fn live_agents_walk_without_jumps() {
        let mut l = Live::default();
        let garden = Canvas::new(1, 1);
        let m = LiveMach::default();
        let ids = ["a1", "b2", "c3", "d4", "e5", "f6"];
        let mut last: std::collections::HashMap<String, (f32, f32)> = Default::default();
        let mut arrived = false;
        let mut left_by_hatch = false;
        for f in 0..480 {
            let t = 100.0 + f as f64 / 8.0;
            let s = f as f64 / 8.0;
            let mut ags: Vec<LiveAg> = vec![
                ag(ids[0], Some(if s < 20.0 { A::Writing } else { A::Running }), None),
                ag(ids[1], Some(A::Reading), if s > 10.0 { Some(100.0 + 10.0) } else { None }),
                ag(ids[2], if s < 30.0 { Some(A::Web) } else { None }, None),
                ag(ids[3], Some(if (s as i32 / 5) % 2 == 0 { A::Thinking } else { A::Delegating }), None),
            ];
            if s < 25.0 {
                ags.push(ag(ids[4], Some(A::Writing), None));
            }
            if s > 15.0 {
                ags.push(ag(ids[5], Some(A::Running), None));
            }
            live_frame(&mut l, LiveSize::fit(200, 52, |h| h - 8).unwrap(), 1, &ags, &m, &garden, t, 13.0, false);
            let sim = l.sim.as_ref().unwrap();
            let rw = l.rw.as_ref().unwrap();
            for (i, id) in l.ids.iter().enumerate() {
                let a = sim.at(i, t);
                if a.st == St::Out {
                    last.remove(id);
                    continue;
                }
                if let Some(&(x, y)) = last.get(id) {
                    let d = (a.x - x).abs() + (a.y - y).abs();
                    assert!(d <= 12.0, "{id} jumped {d:.1} px at {s:.2}s: ({x},{y}) → ({},{})", a.x, a.y);
                } else if s > 1.0 {
                    // (re)appearing: only at the hatch, up in the crust
                    assert!((a.x - rw.hatch as f32).abs() < 1.0 && a.y < rw.tiers[0].1 as f32, "{id} appeared at ({},{}) at {s:.2}s", a.x, a.y);
                    arrived |= *id == ids[5];
                }
                if *id == ids[4] && s > 25.0 && a.st == St::Walk && (a.x - rw.hatch as f32).abs() < 1.0 {
                    left_by_hatch = true;
                }
                last.insert(id.clone(), (a.x, a.y));
            }
        }
        assert!(arrived, "the newcomer came in by the hatch");
        assert!(left_by_hatch, "the one who left went by the hatch");
    }
}

/// Where a frame's time goes (tests only: `works_bench` prints it): the thread's CPU time, which
/// what else the machine is doing doesn't change much.
pub(crate) struct Lap {
    #[cfg(test)]
    t: f64,
}

impl Lap {
    pub(crate) fn start() -> Lap {
        Lap {
            #[cfg(test)]
            t: crate::ui::thread_cpu(),
        }
    }
    #[allow(unused_variables)]
    pub(crate) fn at(&mut self, stage: &'static str) {
        #[cfg(test)]
        {
            let now = crate::ui::thread_cpu();
            let e = now - std::mem::replace(&mut self.t, now);
            PROF.with(|p| {
                let mut p = p.borrow_mut();
                match p.iter_mut().find(|x| x.0 == stage) {
                    Some(x) => (x.1, x.2) = (x.1 + e, x.2 + 1),
                    None => p.push((stage, e, 1)),
                }
            });
        }
    }
}

#[cfg(test)]
thread_local! { static PROF: std::cell::RefCell<Vec<(&'static str, f64, u32)>> = Default::default(); }

/// Prints (and forgets) where the frames' time went, by stage.
#[cfg(test)]
pub(crate) fn prof_dump() {
    let (n, px) = dolls_stat();
    println!("  {:>12} {n} poses, {} KB", "sprites", px * 16 / 1024);
    PROF.with(|p| {
        for x in p.borrow_mut().drain(..) {
            println!("  {:>12} {:.3} ms", x.0, x.1 * 1000.0 / x.2 as f64);
        }
    });
}

#[cfg(test)]
mod env_tests {
    use super::*;
    /// A room's light stays in the room: after a long dusk with the strain going up and down, the
    /// walls between the rooms are as they were painted.
    #[test]
    fn light_adds_up_nowhere() {
        let garden = Canvas::new(1, 1);
        let z = LiveSize::fit(132, 56, |h| h - 8).unwrap();
        for k in [1, 2] {
            let mut l = Live::default();
            for f in 0..40 {
                let (m, t) = (LiveMach { heat: (f % 4) as f32, ..LiveMach::default() }, f as f64 * 2.0);
                live_frame(&mut l, z, k, &[], &m, &garden, 100.0 + t, 18.0 + t / 20.0, false);
            }
            let (g, rw) = (&l.ground, l.rw.as_ref().unwrap());
            assert!(g.lit != g.flat);
            for (i, (lit, flat)) in g.lit.iter().zip(&g.flat).enumerate() {
                let (x, y) = (i as i32 % g.w / k, i as i32 / g.w / k);
                let inside = rw.rooms.iter().any(|q| x >= q.x0 + 3 && x < q.x1 - 3 && y >= q.ceil + 2 && y < q.fy + LIP);
                assert!(inside || lit == flat, "k{k}, {x},{y}: {flat:?} -> {lit:?}");
            }
        }
    }
    /// Night comes down over dusk (and lifts over dawn) in small steps that only go one way: the
    /// rooms' lamps and ambient and the soil's tint follow the garden's sky with no jump.
    #[test]
    fn night_comes_down_smoothly() {
        for (a, b, down) in [(19.0, 21.0, true), (5.0, 8.5, false)] {
            let mut h = a;
            let (mut n0, mut t0) = (night_of(h), soil_tint(h));
            while h < b {
                h += 0.02;
                let (n, t) = (night_of(h), soil_tint(h));
                assert!(if down { n >= n0 } else { n <= n0 }, "{h:.2}: night {n0} -> {n}");
                assert!((n - n0).abs() < 0.06, "{h:.2}: night jumps {n0} -> {n}");
                for c in 0..3 {
                    // (a soil of about 90 at the top of the band: under 2/255 a step)
                    assert!((t[c] - t0[c]).abs() * 90.0 < 2.0, "{h:.2}: the soil's tint jumps {t0:?} -> {t:?}");
                }
                (n0, t0) = (n, t);
            }
        }
        assert_eq!(night_of(13.0), 0.0);
        assert_eq!(night_of(23.0), 1.0);
    }
}

#[cfg(test)]
mod open_tests {
    use super::*;
    /// Rooms across the whole underground at every window: nine rooms on three floors (or on two
    /// wide ones), seven on two, side by side with no gap, every seat inside its room, no two at
    /// one height in each other's way, and a way from the hatch to each.
    #[test]
    fn open_rooms_hold_at_every_size() {
        for hd in [false, true] {
            for cols in (120..200).chain((200..420).step_by(7)) {
                for rows in 35..100 {
                    let ground = |h: i32| crate::ui::works::garden_ground(h, hd, 1) + hd as i32;
                    let z = LiveSize::fit(cols, rows, ground).unwrap();
                    let rw = rw_of(z);
                    let at = format!("{cols}x{rows} hd={hd}");
                    assert_eq!(rw.rooms.len(), if z.floors == 3 || cols >= 200 { 9 } else { 7 }, "{at}");
                    assert!(rw.tiers[0].0 - rw.crust >= 8, "{at}: no soil over the rooms");
                    for t in &rw.tiers {
                        let mut x = 0;
                        for q in rw.rooms.iter().filter(|q| q.fy == t.1) {
                            assert_eq!(q.x0, x, "{at}: a gap before the {}", q.name);
                            x = q.x1;
                            for (i, s) in q.spots.iter().enumerate() {
                                assert!(s.0 >= q.x0 + 5 && s.0 <= q.x1 - 5, "{at}: {} seat {i} at {} in {}..{}", q.name, s.0, q.x0, q.x1);
                                for (j, o) in q.spots.iter().enumerate().skip(i + 1) {
                                    let bunks = matches!(q.kinds[i], Seat::Bunk(_)) && q.kinds[i] != q.kinds[j];
                                    let hall = q.kinds[i] == Seat::Hall || q.kinds[j] == Seat::Hall;
                                    assert!(bunks || hall || s.1 != o.1 || (s.0 - o.0).abs() >= 12, "{at}: {} seats {i} and {j}", q.name);
                                }
                            }
                        }
                        assert_eq!(x, rw.w, "{at}: the floor stops short");
                    }
                    let w = rw.world();
                    let mut seen = vec![w.gate];
                    let mut k = 0;
                    while k < seen.len() {
                        let a = seen[k];
                        // (an edge one way only: from its first end)
                        for e in &w.e {
                            let to = if e.0 == a { e.1 } else if e.1 == a && !e.3 { e.0 } else { continue };
                            if !seen.contains(&to) {
                                seen.push(to);
                            }
                        }
                        k += 1;
                    }
                    assert!(w.spots.values().all(|n| seen.contains(n)), "{at}: a seat no one can walk to");
                }
            }
        }
    }

    /// A small window's rooms: at every size under 120x35, side by side with no gap and as many as
    /// a smaller window has; each at least as wide as its furniture, every seat inside it and clear
    /// of its neighbours; a way from the hatch to each; and soil over them.
    #[test]
    fn small_rooms_hold_at_every_size() {
        let ground = |h: i32| crate::ui::works::garden_ground(h, true, 1) + 1;
        let fit = |c, r| LiveSize::fit(c, r, ground);
        for cols in 28..=200 {
            for rows in 4..100 {
                let Some(z) = fit(cols, rows) else {
                    assert!(cols < 79 || rows < 11, "{cols}x{rows}: no rooms");
                    continue;
                };
                if !z.is_snug() {
                    assert!(cols >= 120 && rows >= 35, "{cols}x{rows}");
                    continue;
                }
                let at = format!("{cols}x{rows}");
                for less in [fit(cols - 1, rows), fit(cols, rows - 1)].into_iter().flatten() {
                    assert!(less.snug <= z.snug, "{at}: fewer rooms than in a smaller window");
                }
                let rw = rw_of(z);
                assert_eq!(rw.rooms.len(), z.snug, "{at}");
                assert_eq!(rw.rooms[0].r, R::Front, "{at}: the porch is top left");
                assert!(rw.tiers[0].0 - rw.crust >= 5, "{at}: no soil over the rooms");
                for t in &rw.tiers {
                    let mut x = 0;
                    for q in rw.rooms.iter().filter(|q| q.fy == t.1) {
                        assert_eq!(q.x0, x, "{at}: a gap before the {}", q.name);
                        x = q.x1;
                        assert!(q.x1 - q.x0 >= snug_wide(q.r).0, "{at}: the {} is {} px wide", q.name, q.x1 - q.x0);
                        for (i, s) in q.spots.iter().enumerate() {
                            assert!(s.0 >= q.x0 + 5 && s.0 <= q.x1 - 5, "{at}: {} seat {i} at {} in {}..{}", q.name, s.0, q.x0, q.x1);
                            for (j, o) in q.spots.iter().enumerate().skip(i + 1) {
                                let bunks = matches!(q.kinds[i], Seat::Bunk(_)) && q.kinds[i] != q.kinds[j];
                                let hall = q.kinds[i] == Seat::Hall || q.kinds[j] == Seat::Hall;
                                assert!(bunks || hall || s.1 != o.1 || (s.0 - o.0).abs() >= 12, "{at}: {} seats {i} and {j}", q.name);
                            }
                        }
                    }
                    assert_eq!(x, rw.w, "{at}: the floor stops short");
                }
                assert_eq!(rw.shafts.len() + 1, rw.tiers.len(), "{at}: a ladder between every two floors");
                let w = rw.world();
                let mut seen = vec![w.gate];
                let mut k = 0;
                while k < seen.len() {
                    let a = seen[k];
                    for e in &w.e {
                        let to = if e.0 == a { e.1 } else if e.1 == a && !e.3 { e.0 } else { continue };
                        if !seen.contains(&to) {
                            seen.push(to);
                        }
                    }
                    k += 1;
                }
                assert!(w.spots.values().all(|n| seen.contains(n)), "{at}: a seat no one can walk to");
            }
        }
    }
}
