// ================================================================ the Rootworks — data, layout, the walking world
#[derive(Clone, Copy, PartialEq, Debug)]
enum Wk { Ask, Turn }
/// one agent session, as the Rootworks shows it
#[derive(Clone)]
struct Ag { s: Ses, wk: Wk, age0: f64, /** live: waiting since (frame clock), NaN in the mock */ wt: f64, procs: u8, name: &'static str, ask: &'static str, prob: Prob, cost: f32, /** its project's colours (body, light) */ hue: (Rgb, Rgb) }
/// the quiet problems: none of them is loud; waiting on you stays the only loud thing
#[derive(Clone, Copy, PartialEq, Debug)]
enum Prob { No, Stall(f32), Crash(f32), Limit(&'static str), Compact }
/// the machine
#[derive(Clone)]
struct Mach { /** by the kiln: a fast core's (or several's), their load */ cores: Vec<(bool, f32)>, /** all the cores: fast, slow */ n: (usize, usize), kinds: crate::sys::Kinds, cpu: f32, load: f32, mem: f32, mem_tot: f32, parts: [f32; 4], press: u8, swap: f32, swap_tot: f32, swapping: f32, gpu: f32, net: f32, net_in: f32, heat: f32, procs: u32, tok: String, usd: String, tok_f: f32, /** memory pressure, gliding between its steps (0..2) */ squeeze: f32, /** what has dripped from the still so far */ drip: f64, day: LiveDay }
fn mach_lerp(a: &Mach, b: &Mach, u: f32) -> Mach {
    let l = |x: f32, y: f32| x + (y - x) * u; let mut m = a.clone();
    for (c, d) in m.cores.iter_mut().zip(&b.cores) { c.1 = l(c.1, d.1); }
    m.cpu = l(a.cpu, b.cpu); m.load = l(a.load, b.load); m.mem = l(a.mem, b.mem); for j in 0..4 { m.parts[j] = l(a.parts[j], b.parts[j]); }
    m.press = if u > 0.85 { b.press } else if u > 0.5 { a.press.max(1).min(b.press.max(a.press)) } else { a.press }; m.swap = l(a.swap, b.swap); m.swapping = l(a.swapping, b.swapping); m.gpu = l(a.gpu, b.gpu); m.net = l(a.net, b.net); m.net_in = l(a.net_in, b.net_in); m.heat = l(a.heat, b.heat); m.procs = l(a.procs as f32, b.procs as f32) as u32;
    m
}
impl Mach {
    /// the numbers that glide from one reading to the next, the cores' first
    fn glides(&mut self) -> Vec<&mut f32> {
        let mut v: Vec<&mut f32> = self.cores.iter_mut().map(|c| &mut c.1).collect();
        v.extend(self.parts.iter_mut()); v.extend(self.day.hours.iter_mut());
        v.extend([&mut self.swap, &mut self.gpu, &mut self.net, &mut self.net_in, &mut self.tok_f, &mut self.squeeze, &mut self.day.rate]); v
    }
}
fn mach_calm() -> Mach {
    Mach { cores: vec![(true, 0.62), (true, 0.48), (true, 0.71), (true, 0.35), (true, 0.55), (true, 0.22), (true, 0.40), (true, 0.30), (false, 0.18), (false, 0.26), (false, 0.12), (false, 0.20)], n: (8, 4), kinds: Default::default(),
        cpu: 0.47, load: 5.2, mem: 24.1, mem_tot: 36.0, parts: [13.2, 4.1, 3.4, 3.4], press: 0, swap: 1.2, swap_tot: 4.0, swapping: 0.0, gpu: 0.31, net: 1.4, net_in: 3.8, heat: 1.0, procs: 612, tok: "2.2M".into(), usd: "≈$14.75".into(), tok_f: 0.62, squeeze: 0.0, drip: 0.0, day: LiveDay::default() }
}
fn mach_hot() -> Mach {
    Mach { cores: vec![(true, 0.99), (true, 0.97), (true, 1.0), (true, 0.98), (true, 0.96), (true, 0.99), (true, 0.95), (true, 0.98), (false, 0.93), (false, 0.97), (false, 0.91), (false, 0.95)], n: (8, 4), kinds: Default::default(),
        cpu: 0.97, load: 17.8, mem: 33.9, mem_tot: 36.0, parts: [21.0, 5.2, 6.1, 1.6], press: 2, swap: 3.6, swap_tot: 4.0, swapping: 1.0, gpu: 0.88, net: 6.2, net_in: 11.5, heat: 3.0, procs: 811, tok: "3.9M".into(), usd: "≈$26.10".into(), tok_f: 0.9, squeeze: 0.0, drip: 0.0, day: LiveDay::default() }
}
fn mach_idle() -> Mach {
    Mach { cores: vec![(true, 0.06), (true, 0.03), (true, 0.08), (true, 0.02), (true, 0.04), (true, 0.02), (true, 0.05), (true, 0.01), (false, 0.10), (false, 0.07), (false, 0.04), (false, 0.06)], n: (8, 4), kinds: Default::default(),
        cpu: 0.05, load: 0.9, mem: 14.2, mem_tot: 36.0, parts: [6.0, 3.1, 1.2, 3.9], press: 0, swap: 0.3, swap_tot: 4.0, swapping: 0.0, gpu: 0.02, net: 0.05, net_in: 0.1, heat: 0.0, procs: 488, tok: "0".into(), usd: "$0.00".into(), tok_f: 0.0, squeeze: 0.0, drip: 0.0, day: LiveDay::default() }
}

/// the thirty: (id, agent, project, model, ctx, rate, sub, procs)
const ROSTER: [(&str, &str, &str, &str, f32, f32, u16, u8); 30] = [
    ("a3f9c1", "claude", "demo-lab", "opus-5.5", 0.62, 16000.0, 0, 1), ("d06a47", "claude", "demo-lab", "opus-5.5", 0.88, 11000.0, 3, 0),
    ("9e2b55", "gemini", "demo-lab", "gemini-3-pro", 0.22, 0.0, 0, 0), ("3d90ee", "claude", "demo-lab", "sonnet-5.5", 0.41, 7200.0, 0, 2),
    ("1c7f02", "codex", "demo-lab", "gpt-6.1-sol", 0.33, 5400.0, 0, 1), ("88ab13", "claude", "demo-lab", "haiku-5.5", 0.18, 2100.0, 0, 0),
    ("f41e6d", "claude", "demo-lab", "opus-5.5", 0.93, 9800.0, 0, 0), ("27c9b0", "gemini", "demo-lab", "gemini-3-pro", 0.47, 3300.0, 0, 0),
    ("5aa3e1", "claude", "demo-lab", "sonnet-5.5", 0.29, 4100.0, 0, 1), ("c0d3e8", "codex", "demo-lab", "gpt-6.1-sol", 0.56, 6100.0, 0, 0),
    ("01a211", "codex", "web-app", "gpt-6.1-sol", 0.35, 6400.0, 0, 1), ("7be204", "claude", "web-app", "sonnet-5.5", 0.50, 0.0, 0, 0),
    ("e2c063", "claude", "web-app", "sonnet-5.5", 0.55, 4800.0, 0, 0), ("6d19fa", "claude", "web-app", "opus-5.5", 0.77, 8800.0, 2, 0),
    ("b20c77", "gemini", "web-app", "gemini-3-pro", 0.12, 1800.0, 0, 0), ("4e7a90", "chatgpt", "web-app", "gpt-6.1", 0.24, 2600.0, 0, 0),
    ("91f3c2", "claude", "web-app", "haiku-5.5", 0.31, 3000.0, 0, 1), ("0b5e44", "codex", "web-app", "gpt-6.1-sol", 0.66, 5200.0, 0, 2),
    ("4c2e19", "gemini", "api-server", "gemini-3-pro", 0.18, 2100.0, 0, 0), ("5f80aa", "claude", "api-server", "opus-5.5", 0.78, 3300.0, 0, 0),
    ("6fb218", "codex", "api-server", "gpt-6.1-sol", 0.27, 3800.0, 0, 1), ("ad2271", "claude", "api-server", "sonnet-5.5", 0.44, 6900.0, 1, 0),
    ("3b8f5d", "claude", "api-server", "sonnet-5.5", 0.52, 0.0, 0, 0), ("e7c4a0", "gemini", "api-server", "gemini-3-pro", 0.09, 900.0, 0, 0),
    ("72d1e9", "claude", "api-server", "opus-5.5", 0.81, 12500.0, 0, 3), ("c41d07", "claude", "docs-site", "haiku-5.5", 0.30, 0.0, 0, 0),
    ("b7719e", "chatgpt", "docs-site", "gpt-6.1", 0.12, 1200.0, 0, 0), ("19e6b3", "claude", "docs-site", "sonnet-5.5", 0.38, 2700.0, 0, 0),
    ("8f2d4a", "codex", "docs-site", "gpt-6.1-sol", 0.20, 0.0, 0, 0), ("60aa7c", "claude", "docs-site", "haiku-5.5", 0.15, 1500.0, 0, 0),
];
/// what each session is working on (synthetic task names) and what it would say at the porch
const NAMES: [(&str, &str, f32); 30] = [
    ("seed-parser", "Bash: cargo test parser", 1.84), ("fix-flaky-ci", "Edit .ci/test.yml", 2.10), ("docs-tables", "done · 2 files", 0.22), ("cache-layer", "Bash: redis-cli flushdb", 0.95), ("lint-sweep", "done · 41 files", 0.61),
    ("bump-deps", "done · lockfile", 0.18), ("auth-tokens", "Bash: rm -rf .cache/auth", 1.42), ("plot-export", "done · tests ✓", 0.33), ("retry-queue", "done · tests ✓", 0.52), ("perf-bench", "done · 1 file", 0.70),
    ("login-page", "done · 4 files", 0.66), ("dark-mode", "done · tests ✗ 2 failing", 0.39), ("form-errors", "done · 3 files", 0.48), ("cart-totals", "Edit src/cart/sum.ts", 1.20), ("a11y-pass", "done", 0.12),
    ("img-lazy", "done", 0.25), ("nav-refactor", "done · 6 files", 0.29), ("i18n-dates", "done · tests ✓", 0.58), ("rate-limits", "done", 0.16), ("db-migrate", "Bash: psql -f 0042.sql", 0.71),
    ("webhooks", "done · 2 files", 0.44), ("pagination", "Edit api/routes/list.rs", 0.62), ("auth-scopes", "done · tests ✓ · PR ready", 0.81), ("health-chk", "done", 0.07), ("openapi-gen", "done · spec.yml", 1.36),
    ("search-index", "done", 0.10), ("changelog", "done · 1 file", 0.09), ("sidebar-fix", "done · 2 files", 0.31), ("code-tabs", "done", 0.11), ("broken-links", "done · 12 links", 0.14),
];
fn roster(n: usize) -> Vec<Ag> {
    ROSTER.iter().zip(NAMES.iter()).take(n).map(|(r, nm)| Ag { s: ses(r.0, r.1, r.2, r.3, Act::Work, Ac::None, r.5, r.4, "0", r.4, 0, "$0", r.6, "now"), wk: Wk::Turn, age0: 0.0, wt: f64::NAN, procs: r.7, name: nm.0, ask: nm.1, prob: Prob::No, cost: nm.2, hue: (hx(0x2f8f86), hx(0x57c4b4)) }).collect()
}
fn short(id: &str) -> &str { &id[..4] }

// ---------------------------------------------------------------- the cutaway's layout (std px)
/// What a seat is for: the furniture at it, and so how an agent sits or stands there.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Seat {
    /// on its feet, nothing special
    Stand,
    /// the porch: the front row on the floor, the back row on the bench behind (each back face in
    /// the gap between two front heads); in the hall by the hatch (and up its ladder), in line,
    /// when the porch is full
    Counter, Step, Hall,
    /// the periscope's eyepiece; under a pneumatic tube's mouth
    Scope, Wire,
    /// the study: an armchair; at the slate (on a step); at a lectern; on a cushion on the floor;
    /// up the rolling ladder at the bookcase
    Chair, Board, Lectern, Floor, Shelf,
    /// the press: on a tall stool at the partners' desk; at the press's bar; at the type case (on
    /// a step); up on the catwalk by the drying line
    Stool, PressBar, Case, Line,
    /// the workshop: at the short bench; on a crate sorting bolts; at the anvil; at the vice; up
    /// the step ladder at the jar shelf
    Bench, Crate, Anvil, Vice, Ladder,
    /// round the hive's map table
    Table,
    /// at a firebox door with a shovel (the engine); up on the catwalk at the gauges
    Stoke, Gauge,
    /// the hot spring: in the water, on its rim, on a rock; a hammock (or a mat) to nap in
    Water, Edge, Rock, Mat,
    /// a berth in the dorm's bunks: lower or upper
    Bunk(bool),
}
impl Seat {
    /// how well a seat suits what its agent does: 0 best
    fn suits(self, act: Act, ac: Ac) -> u8 {
        let idle = !matches!(act, Act::Work | Act::Wait | Act::Nap | Act::Empty);
        match (self, act, ac) {
            // the study: readers in the armchair or at the lectern, thinkers at the slate or on
            // the cushion under it; the ladder for a reader when those are taken
            (Seat::Chair | Seat::Lectern, Act::Work, Ac::Read) | (Seat::Board | Seat::Floor, Act::Work, Ac::Think) => 0,
            (Seat::Shelf, Act::Work, Ac::Read) | (Seat::Chair, Act::Work, Ac::Think) => 1,
            (Seat::Chair | Seat::Lectern | Seat::Board | Seat::Floor | Seat::Shelf, Act::Work, _) => 2,
            (Seat::Mat | Seat::Bunk(_), Act::Nap, _) => 0,
            (Seat::Water | Seat::Edge | Seat::Rock, _, _) if idle => 0,
            (Seat::Mat, _, _) | (Seat::Water | Seat::Edge | Seat::Rock, Act::Nap, _) => 2,
            _ => 0,
        }
    }
    /// the room whose work this seat's furniture is for (None: any)
    fn home(self) -> Option<R> {
        use Seat::*;
        match self {
            Scope | Wire => Some(R::Web),
            Chair | Board | Lectern | Floor | Shelf => Some(R::Study),
            Stool | PressBar | Case | Line => Some(R::Press),
            Bench | Crate | Anvil | Vice | Ladder => Some(R::Shop),
            Table => Some(R::Meet),
            Stoke | Gauge => Some(R::Engine),
            _ => None,
        }
    }
}
/// a room: its walls (std px), the tier's ceiling and floor, its seats (where an agent's feet
/// go) and what each seat is for
#[derive(Clone)]
struct Rm4 { r: R, name: &'static str, x0: i32, x1: i32, ceil: i32, fy: i32, spots: Vec<(i32, i32)>, kinds: Vec<Seat>, /** which way each seat's body faces: -1 left, 0 out at you, 1 right */ face: Vec<i8> }
#[derive(Clone)]
struct Shaft { x: i32, top: i32, bot: i32, k: Ek }
#[derive(Clone)]
struct Rw { w: i32, h: i32, crust: i32, gy: i32, tiers: Vec<(i32, i32)>, rooms: Vec<Rm4>, vault: (i32, i32, i32, i32), boil: (i32, i32, i32, i32), shafts: Vec<Shaft>, hatch: i32, trunk: i32, vent: i32, scope: i32, z: Sz4, /** the live scene: rooms across the whole underground, no board in it */ open: bool, /** where the boiler line ends and the flask begins */ gx: i32, /** what a small window goes without: the machine under the rooms, its still, the memory vein */ mech: bool, still: bool, vein: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Sz4 { Full, Mid }
fn sp(xs: &[i32], fy: i32) -> Vec<(i32, i32)> { xs.iter().map(|&x| (x, fy)).collect() }
/// a room from its seats: (x, rise above the floor, kind, facing)
fn rm4(r: R, name: &'static str, x0: i32, x1: i32, t: (i32, i32), seats: &[(i32, i32, Seat, i8)]) -> Rm4 {
    Rm4 { r, name, x0, x1, ceil: t.0, fy: t.1, spots: seats.iter().map(|s| (s.0, t.1 - s.1)).collect(), kinds: seats.iter().map(|s| s.2).collect(), face: seats.iter().map(|s| s.3).collect() }
}
impl Rm4 {
    /// how far seat `i` rises over the floor
    fn rise(&self, i: usize) -> i32 { self.fy - self.spots[i].1 }
}
fn rw_full(gy: i32) -> Rw {
    use Seat::*;
    let (a, b, c) = ((62, 98), (103, 139), (144, 180));
    Rw { w: 400, h: 208, crust: 50, gy, tiers: vec![a, b, c],
        rooms: vec![
            // Every room is staged, not lined up: small groups that face each other, two or more
            // heights (stools, steps, ladders, catwalks), at most three feet at one height, and a
            // body's width between two at the same height. The order is the order seats fill in.
            // (the porch: its seats in ticket order, row by row: the front row on the floor, then
            // the back bench, each back face in the gap between two front heads; then the line
            // going out the door: one at the hatch's foot, one up its ladder)
            rm4(R::Front, "bell porch", 0, 104, a, &[(30, 0, Counter, 0), (45, 0, Counter, 0), (60, 0, Counter, 0), (75, 0, Counter, 0), (90, 0, Counter, 0),
                (37, 11, Step, 0), (52, 11, Step, 0), (67, 11, Step, 0), (82, 11, Step, 0), (9, 0, Hall, 1), (22, 16, Hall, 0)]),
            rm4(R::Web, "periscope", 104, 172, a, &[(122, 3, Scope, -1), (140, 0, Wire, 1), (155, 0, Wire, -1)]),
            // (a lesson: the one in the armchair and the one at the slate face the one on the
            // cushion; the reader up the ladder pulls a book)
            rm4(R::Study, "study", 172, 288, a, &[(204, 0, Chair, 1), (220, 7, Board, 1), (268, 0, Lectern, -1), (238, 0, Floor, -1), (186, 9, Shelf, -1)]),
            // (two writers face each other over the partners' desk; the press's operator; the
            // typesetter on a step; the hand on the catwalk hangs the sheets)
            rm4(R::Press, "press", 0, 92, b, &[(18, 0, Stool, 1), (34, 0, Stool, -1), (50, 0, PressBar, 0), (66, 6, Case, -1), (82, 14, Line, -1)]),
            rm4(R::Shop, "workshop", 92, 204, b, &[(158, 0, Anvil, 1), (110, 0, Bench, 1), (126, 4, Bench, -1), (174, 0, Vice, 1), (142, 3, Crate, 0), (188, 10, Ladder, -1)]),
            // (the front pair face each other across the map table; the back pair, up on the dais
            // behind it, point at the map)
            rm4(R::Meet, "hive", 204, 288, b, &[(218, 0, Table, 1), (262, 0, Table, -1), (232, 5, Table, 0), (248, 5, Table, 0)]),
            rm4(R::Engine, "engine", 0, 112, c, &[(24, 0, Stoke, 1), (48, 12, Gauge, 1), (64, 0, Stoke, 1), (84, 0, Stoke, -1)]),
            rm4(R::Lounge, "hot spring", 112, 204, c, &[(156, 4, Rock, 0), (136, 3, Edge, 1), (172, 0, Water, -1), (122, 0, Water, 1), (186, 0, Water, -1)]),
            rm4(R::Dorm, "dorm", 204, 288, c, &[(219, 0, Bunk(false), 0), (246, 0, Bunk(true), 0), (273, 0, Bunk(false), 0), (219, 0, Bunk(true), 0), (246, 0, Bunk(false), 0), (273, 0, Bunk(true), 0)]),
        ],
        vault: (292, 56, 400, 185), boil: (0, 185, 400, 208),
        shafts: vec![Shaft { x: 100, top: a.1, bot: b.1, k: Ek::Climb }, Shaft { x: 282, top: a.1, bot: b.1, k: Ek::Pole }, Shaft { x: 198, top: b.1, bot: c.1, k: Ek::Climb }, Shaft { x: 8, top: b.1, bot: c.1, k: Ek::Pole }],
        hatch: 22, trunk: 364, vent: 246, scope: 111, z: Sz4::Full, open: false, gx: 292, mech: true, still: true, vein: true }
}
/// 120x40: two tiers, the rooms merged
fn rw_mid(gy: i32) -> Rw {
    use Seat::*;
    let (a, b) = ((54, 86), (91, 123));
    Rw { w: 240, h: 148, crust: 44, gy, tiers: vec![a, b],
        rooms: vec![
            rm4(R::Front, "bell porch", 0, 56, a, &[(20, 0, Counter, 0), (34, 0, Counter, 0), (48, 0, Counter, 0), (27, 11, Step, 0), (41, 11, Step, 0), (5, 0, Hall, 1), (12, 14, Hall, 0)]),
            rm4(R::Study, "study", 56, 148, a, &[(78, 0, Chair, 1), (104, 7, Board, 1), (134, 0, Lectern, -1), (120, 0, Floor, -1), (64, 9, Shelf, -1)]),
            rm4(R::Shop, "workshop", 0, 96, b, &[(58, 0, Anvil, 1), (10, 0, Bench, 1), (26, 4, Bench, -1), (72, 0, Vice, 1), (42, 3, Crate, 0), (80, 10, Ladder, -1)]),
            rm4(R::Lounge, "hot spring", 96, 148, b, &[(120, 4, Rock, 0), (106, 3, Edge, 1), (134, 0, Water, -1), (112, 13, Mat, 0)]),
        ],
        vault: (152, 46, 240, 128), boil: (0, 128, 240, 148),
        shafts: vec![Shaft { x: 92, top: a.1, bot: b.1, k: Ek::Climb }, Shaft { x: 144, top: a.1, bot: b.1, k: Ek::Pole }],
        hatch: 12, trunk: 214, vent: 120, scope: 0, z: Sz4::Mid, open: false, gx: 152, mech: true, still: true, vein: true }
}
/// The seats of a room `w` px wide in the open plan, from its left wall: the same
/// stagings as the design's, less what a narrower room has no space for.
fn open_seats(r: R, w: i32, dorm: bool) -> Vec<(i32, i32, Seat, i8)> {
    use Seat::*;
    let mut v = vec![];
    match r {
        R::Front => {
            let end = if w > 80 { w - 22 } else { w - 7 };
            let front: Vec<i32> = (0..5).map(|i| 20 + 14 * i).filter(|&x| x <= end).collect();
            v.extend(front.iter().map(|&x| (x, 0, Counter, 0)));
            v.extend(front.windows(2).map(|p| ((p[0] + p[1]) / 2, 11, Step, 0)));
            v.extend([(5, 0, Hall, 1), (12, 14, Hall, 0)]);
        }
        R::Web => { v.extend([(18, 3, Scope, -1), (34, 0, Wire, 1)]); if w >= 64 { v.push((49, 0, Wire, -1)); } }
        R::Study => { v.extend([(22, 0, Chair, 1), (48, 7, Board, 1)]); if w >= 90 { v.push((w - 14, 0, Lectern, -1)); } v.extend([(64, 0, Floor, -1), (8, 9, Shelf, -1)]); }
        R::Press => { v.extend([(18, 0, Stool, 1), (34, 0, Stool, -1), (50, 0, PressBar, 0), (66, 6, Case, -1)]); if w >= 90 { v.push((w - 10, 14, Line, -1)); } }
        R::Shop => { v.extend([(58, 0, Anvil, 1), (10, 0, Bench, 1), (26, 4, Bench, -1)]); if w >= 84 { v.push((72, 0, Vice, 1)); } v.push((42, 3, Crate, 0)); if w >= 94 { v.push((80, 10, Ladder, -1)); } }
        R::Meet => v.extend([(12, 0, Table, 1), (46, 0, Table, -1), (22, 5, Table, 0), (36, 5, Table, 0)]),
        R::Engine => { v.extend([(24, 0, Stoke, 1), (48, 12, Gauge, 1), (if w >= 100 { 64 } else { 58 }, 0, Stoke, 1)]); if w >= 112 { v.push((w - 28, 0, Stoke, -1)); } }
        R::Lounge => { v.extend([(24, 4, Rock, 0), (10, 3, Edge, 1), (38, 0, Water, -1)]); if w >= 66 { v.push((54, 0, Water, -1)); } if !dorm { v.push((12, 13, Mat, 0)); } }
        R::Dorm => {
            let n = ((w - 2) / 25).clamp(2, 4); let st = (w - 4) / n; let x = |i: i32| 2 + st / 2 + i * st;
            for i in 0..n { v.push((x(i), 0, Bunk(i % 2 == 1), 0)); }
            for i in 0..n { v.push((x(i), 0, Bunk(i % 2 == 0), 0)); }
        }
        R::Out => {}
    }
    v
}
/// From this width (std px; 200 columns) two floors hold all nine rooms.
const WIDE: i32 = 400;
/// Rooms across the whole underground: `n` floors (2 or 3) in a scene `w` × `h` std px, under the
/// turf at `crust`, over a machine `band` px high. Three floors, or two wide ones, hold all nine rooms, each with its own
/// furniture; two narrow ones hold seven. Their places depend on the window alone, never on who
/// is here.
fn rw_open(w: i32, h: i32, crust: i32, n: i32, band: i32) -> Rw {
    const TH: i32 = 32;
    let boil = (0, h - band, w, h);
    let tiers: Vec<(i32, i32)> = (0..n).map(|i| { let f = h - band - 5 - (n - 1 - i) * (TH + 5); (f - TH, f) }).collect();
    let e = w - 240;
    let wide = w >= WIDE && n == 2;
    let (plan, shafts): (Vec<Vec<(R, &'static str, i32)>>, Vec<(i32, Ek)>) = if wide {
        // all nine, five over four
        let x = |v: i32| v * w / 400;
        (vec![vec![(R::Front, "bell porch", x(100)), (R::Web, "periscope", x(166)), (R::Study, "study", x(256)), (R::Meet, "hive", x(322)), (R::Press, "press", w)],
              vec![(R::Shop, "workshop", x(100) - 2), (R::Engine, "engine", x(212)), (R::Lounge, "hot spring", x(294)), (R::Dorm, "dorm", w)]],
         vec![(x(100) - 6, Ek::Climb)])
    } else if n == 3 {
        let (a, b) = (92 + e * 3 / 8, 156 + e / 2);
        (vec![vec![(R::Front, "bell porch", a), (R::Web, "periscope", b), (R::Study, "study", w)],
              vec![(R::Shop, "workshop", a - 2), (R::Meet, "hive", b), (R::Press, "press", w)],
              vec![(R::Engine, "engine", 88 + e / 2), (R::Lounge, "hot spring", b + 14), (R::Dorm, "dorm", w)]],
         vec![(a - 6, Ek::Climb), (b + 7, Ek::Climb)])
    } else {
        let x = |v: i32| v * w / 240;
        (vec![vec![(R::Front, "bell porch", x(56)), (R::Web, "periscope", x(112)), (R::Lounge, "hot spring", x(164)), (R::Study, "study", w)],
              vec![(R::Engine, "engine", x(88)), (R::Shop, "workshop", x(164)), (R::Press, "press", w)]],
         vec![(x(164) - 6, Ek::Climb)])
    };
    let mut rooms = vec![]; let mut scope = 0;
    for (ti, row) in plan.iter().enumerate() { let mut x0 = 0;
        for &(r, name, x1) in row {
            let seats: Vec<_> = open_seats(r, x1 - x0, wide || n == 3).into_iter().map(|s| (s.0 + x0, s.1, s.2, s.3)).collect();
            if r == R::Web { scope = x0 + 7; }
            rooms.push(rm4(r, name, x0, x1, tiers[ti], &seats)); x0 = x1;
        } }
    let shafts = shafts.iter().enumerate().map(|(i, &(x, k))| Shaft { x, top: tiers[i].1, bot: tiers[i + 1].1, k }).collect();
    Rw { w, h, crust, gy: crust + 4, tiers, rooms, vault: (w - 6, crust, w, crust), boil, shafts, hatch: 12, trunk: w - 26, vent: 0, scope, z: Sz4::Mid, open: true, gx: if wide { w * 13 / 20 / 2 * 2 } else { (152 + e / 4) / 2 * 2 }, mech: true, still: true, vein: true }
}
/// where a room's work goes when the layout has merged it
fn rmap(z: Sz4, r: R) -> R { match z { Sz4::Full => r, Sz4::Mid => match r { R::Press | R::Engine | R::Meet | R::Shop => R::Shop, R::Web | R::Study => R::Study, R::Dorm | R::Lounge => R::Lounge, x => x } } }
impl Rw {
    /// how far right the rooms go
    fn rooms_x1(&self) -> i32 { self.rooms.iter().map(|q| q.x1).max().unwrap_or(0).max(self.vault.0) }
    /// the room a kind of work goes to here
    fn map(&self, r: R) -> R { if self.room(r).is_some() { return r; } let m = rmap(self.z, r); if self.room(m).is_none() && m == R::Study { R::Shop } else { m } }
    fn room(&self, r: R) -> Option<&Rm4> { self.rooms.iter().find(|q| q.r == r) }
    fn world(&self) -> World {
        let mut w = World::small(10.0, 10.0);
        let mut lanes: Vec<Vec<(i32, usize)>> = vec![];
        for &(_, fy) in &self.tiers {
            let mut xs: Vec<i32> = vec![];
            for q in self.rooms.iter().filter(|q| q.fy == fy) { xs.extend(q.spots.iter().map(|p| p.0)); xs.push(q.x0 + 4); xs.push(q.x1 - 4); }
            for s in &self.shafts { if s.top == fy || s.bot == fy { xs.push(s.x); } }
            if fy == self.tiers[0].1 { xs.push(self.hatch); }
            xs.sort(); xs.dedup();
            let ln: Vec<(i32, usize)> = xs.iter().map(|&x| (x, w.node(x, fy))).collect();
            for p in ln.windows(2) { w.link(p[0].1, p[1].1, Ek::Walk); }
            lanes.push(ln);
        }
        let at = |lanes: &Vec<Vec<(i32, usize)>>, fy: i32, x: i32| { let t = self.tiers.iter().position(|q| q.1 == fy).unwrap(); lanes[t].iter().find(|l| l.0 == x).unwrap().1 };
        for q in &self.rooms {
            for (i, p) in q.spots.iter().enumerate() { let n = w.node(p.0, p.1); w.nk[n] = Nk::Spot(q.r, i); let l = at(&lanes, q.fy, p.0); w.link(l, n, if q.rise(i) >= 8 { Ek::Climb } else { Ek::Walk }); w.spots.insert((q.r, i), n); w.kinds.insert((q.r, i), q.kinds[i]); }
            w.cap.insert(q.r, q.spots.len());
        }
        for s in &self.shafts { let (a, b) = (at(&lanes, s.top, s.x), at(&lanes, s.bot, s.x)); if s.k == Ek::Pole { w.one(a, b, Ek::Pole); } else { w.link(a, b, Ek::Climb); } }
        // the hatch: up through the crust to the garden
        let h = at(&lanes, self.tiers[0].1, self.hatch); let g = w.off(self.hatch, self.crust - 2); w.link(g, h, Ek::Climb); w.gate = g;
        w
    }
}

/// what the porch shows: a question for one that asks, a summary for one that has finished
const ASKS: [&str; 6] = ["Bash: npm test -- --watch=false", "Edit src/config/env.ts", "Bash: git push --force-with-lease", "WebFetch docs.example.com/api", "Bash: docker compose down", "Write migrations/0043.sql"];
fn line_of(i: usize, ag: &Ag) -> &'static str {
    let done = ag.ask.starts_with("done");
    if ag.wk == Wk::Ask { if done { ASKS[i % ASKS.len()] } else { ag.ask } } else if done { ag.ask } else { "done" }
}
