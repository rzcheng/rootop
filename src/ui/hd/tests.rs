//! HD motion-test scenarios: one per behaviour. Each drives the real Sky Garden scene
//! (`Hd` over a `Garden`) through a script of bed states at 16, 24, 30 and 60 fps and checks:
//! - no sprout steps more than 1 HD px a frame (every drawn position, frame to frame);
//! - nothing pops: no cluster of pixels appears or vanishes with nothing alike within 2 px
//!   (the same rule as tools/popscan.py), outside the soil line where sprouts rise and sink.
//!
//! `HD_DUMP=dir` writes every frame as a PPM (`dir/<scenario>-<fps>/f0000.ppm`) for clips.
use super::Hd;
use super::px::Rgb;
use crate::ui::canvas::Canvas;
use crate::ui::garden::{Bed, Garden, SceneIn, Season, Sprout, St};

const T_HARD: f32 = 70.0;
const T_ALIKE: f32 = 56.0;

fn d(a: Rgb, b: Rgb) -> f32 {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).max((a[2] - b[2]).abs())
}

fn orphans(a: &Canvas, b: &Canvas) -> Vec<(i32, i32)> {
    let mut out = vec![];
    for y in 0..b.h {
        for x in 0..b.w {
            let c = b.get(x, y);
            if d(c, a.get(x, y)) <= T_HARD {
                continue;
            }
            let alike = (-2..=2).any(|dy| {
                (-2..=2).any(|dx| {
                    let (xx, yy) = (x + dx, y + dy);
                    xx >= 0 && yy >= 0 && xx < a.w && yy < a.h && d(c, a.get(xx, yy)) < T_ALIKE
                })
            });
            if !alike {
                out.push((x, y));
            }
        }
    }
    out
}

/// Where a character was drawn: changes inside it are its poses (a blink, a wing beat, an arm
/// swap), not pops; that it stays on screen is checked separately.
type Box4 = (i32, i32, i32, i32);
fn boxes(probe: &[(String, f32, f32)]) -> Vec<Box4> {
    probe
        .iter()
        .map(|(k, x, y)| {
            let (x, y) = (*x as i32, *y as i32);
            if k.starts_with("bee") {
                (x - 14, y - 14, x + 14, y + 12)
            } else if k.starts_with("seed") {
                (x - 12, y - 14, x + 12, y + 8)
            } else if k.starts_with("turn") {
                // a sprout turned on its side or upside down (the diver): around its middle
                (x - 32, y - 32, x + 32, y + 32)
            } else if k.starts_with("ring") {
                // the floater's swim ring (it bobs on the water while the floater hops in)
                (x - 18, y - 6, x + 18, y + 6)
            } else if k == "wyrm" {
                (x - 46, y - 26, x + 46, y + 24)
            } else if k == "visitor" {
                // a rare visitor: its breath over it, its bank under it
                (x - 8, y - 20, x + 104, y + 46)
            } else if k == "hud:thermo" {
                // the thermometer: its flame flickers in held poses over its top
                (x - 12, y - 18, x + 22, y + 40)
            } else if k.starts_with("lantern") {
                // the Lantern: its thread, cap, paper and tassel round its top (its halo breathes)
                (x - 16, y - 18, x + 16, y + 24)
            } else if k.starts_with("drop") {
                // a bee's water drop falling to the fires, and its steam
                (x - 8, y - 10, x + 8, y + 8)
            } else {
                // the sprout, and what floats with it (z's, sweat, its raincloud, a headlamp beam)
                (x - 16, y - 64, x + 30, y + 6)
            }
        })
        .collect()
}

/// Clusters (8-connected, ≥ 2 px) that appeared or vanished, away from the soil band and
/// outside the characters.
fn pops(a: &Canvas, b: &Canvas, soil: (i32, i32), skip: &[Box4]) -> Vec<(usize, (i32, i32))> {
    let mut res = vec![];
    let inside = |p: &(i32, i32)| skip.iter().any(|q| q.0 <= p.0 && p.0 <= q.2 && q.1 <= p.1 && p.1 <= q.3);
    for mut s in [orphans(a, b), orphans(b, a)] {
        s.retain(|p| !inside(p));
        while let Some(p) = s.pop() {
            let (mut st, mut n) = (vec![p], 1);
            while let Some((x, y)) = st.pop() {
                let mut k = 0;
                while k < s.len() {
                    let q = s[k];
                    if (q.0 - x).abs() <= 1 && (q.1 - y).abs() <= 1 {
                        st.push(s.swap_remove(k));
                        n += 1;
                    } else {
                        k += 1;
                    }
                }
            }
            if n >= 2 && !(soil.0..=soil.1).contains(&p.1) {
                res.push((n, p));
            }
        }
    }
    res
}

pub fn sprout(key: &str, x: i32, st: St, frac: f32) -> Sprout {
    Sprout { key: key.into(), x, i: x as f32 * 0.37, st, frac, lbfgs: false, health: Default::default() }
}

/// Beds laid out as the app does (`App::layout`): 3 px apart, sprouts 15 px apart.
/// A bed's name and its runs (key, state, progress).
type BedSpec<'a> = (&'a str, Vec<(&'a str, St, f32)>);

pub fn beds(spec: &[BedSpec]) -> Vec<Bed> {
    let mut x = 3;
    let mut out = vec![];
    for (name, runs) in spec {
        let n = runs.len() as i32;
        let w = if n == 0 { 26 } else { 18 + (n - 1) * 15 };
        let sprouts = runs.iter().enumerate().map(|(i, (k, st, f))| sprout(k, x + 4 + i as i32 * 15, *st, *f)).collect();
        out.push(Bed { name: name.to_string(), x0: x, x1: x + w - 1, sprouts, bees_fly: 0, bees_rest: 0, idle: false, hidden: 0, lift: 0, calls: vec![] });
        x += w + 3;
    }
    out
}

pub struct Sc {
    pub g: Garden,
    pub hd: Hd,
    pub cv: Canvas,
    pub cols: i32,
    pub rows: i32,
    pub hour: f64,
    pub fps: f32,
    pub heat: f32,
    pub calm: bool,
    /// the eased low-disk flag (the crown thins and turns)
    pub disk_low: f32,
    pub name: String,
    dump: Option<String>,
    n: usize,
    prev: Option<Canvas>,
    pos: std::collections::HashMap<String, (f32, f32)>,
    pub worst_step: f32,
    pub worst_who: String,
    pub pop_list: Vec<(f64, usize, (i32, i32))>,
    boxes_prev: Vec<Box4>,
    movers_prev: Vec<Box4>,
    /// golden frames (time, digest)
    pub golden: Vec<(f64, u64)>,
    /// sprouts drawn over the pond with their feet on the water (time, key, x, feet y)
    pub on_water: Vec<(f64, String, f32, f32)>,
    /// frames a sprout spent crossing the pond (wading, swimming or hopping)
    pub crossed: usize,
    /// on fire: sprouts in or on the lava lake, or touching it in the air (time, key, what)
    pub on_lava: Vec<(f64, String, String)>,
    /// on fire: frames a sprout spent in the air over the lava lake
    pub leapt: usize,
}

impl Sc {
    pub fn new(name: &str, cols: i32, rows: i32, hour: f64, fps: f32) -> Sc {
        let mut g = Garden::new();
        g.tree_data = crate::ui::tree::TreeData::mock(0.4, 0.0);
        let mut hd = Hd::new();
        hd.sync = true;
        let mut cv = Canvas::new(cols * 4, rows * 8);
        (cv.pxc, cv.pyr, cv.density) = (4, 8, 2);
        let dump = std::env::var("HD_DUMP").ok().map(|d| format!("{d}/{name}-{}", fps as i32));
        if let Some(dir) = &dump {
            let _ = std::fs::remove_dir_all(dir);
            std::fs::create_dir_all(dir).unwrap();
        }
        Sc {
            g,
            hd,
            cv,
            cols,
            rows,
            hour,
            fps,
            heat: 1.0,
            calm: false,
            disk_low: 0.0,
            name: name.into(),
            dump,
            n: 0,
            prev: None,
            pos: Default::default(),
            worst_step: 0.0,
            worst_who: String::new(),
            pop_list: vec![],
            boxes_prev: vec![],
            movers_prev: vec![],
            golden: vec![],
            on_water: vec![],
            crossed: 0,
            on_lava: vec![],
            leapt: 0,
        }
    }

    pub fn resize(&mut self, cols: i32, rows: i32) {
        (self.cols, self.rows) = (cols, rows);
        self.cv.resize(cols * 4, rows * 8);
        self.prev = None;
    }

    /// Draw a frame at `t`; record steps and pops against the last frame.
    pub fn frame(&mut self, beds: &[Bed], t: f64) {
        let lw = self.cols * 2;
        let right_x = lw - if lw < 150 { 26 } else { 36 };
        let si = SceneIn {
            t,
            hour: self.hour,
            heat: self.heat,
            change_t: -9.0,
            mem: 0.5,
            disk: 0.4,
            disk_low: self.disk_low,
            cpu: [0.2, 0.55, 0.85, 0.97][self.heat.round().clamp(0.0, 3.0) as usize],
            beds,
            weeds: [0.0; 3],
            right_x,
            compact: lw < 150,
            fade: 1.0,
            season: self.g.extras.year.season(Season::Summer),
        };
        (self.hd.calm, self.g.calm) = (self.calm, self.calm);
        self.hd.draw(&mut self.cv, &si, &mut self.g);
        // steps: every drawn sprout against where it was last frame
        let mut probe = self.hd.play.probe.borrow().clone();
        probe.extend(self.g.extras.visitors.at.map(|(x, y)| ("visitor".to_string(), x, y)));
        // every sprout drawn last frame is drawn again (it can only leave by sinking: then its
        // key leaves the beds' data)
        if self.prev.is_some() {
            for k in self.pos.keys() {
                let still = beds.iter().any(|b| b.sprouts.iter().any(|s| &s.key == k));
                if still && !k.starts_with("bee") && !k.starts_with("seed") && k != "wyrm" {
                    assert!(probe.iter().any(|p| &p.0 == k), "{} @{}fps t={t:.2}: {k} vanished", self.name, self.fps);
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        for (k, x, y) in probe.clone() {
            assert!(seen.insert(k.clone()), "{}: {k} drawn twice in one frame", self.name);
            if let Some(&(px, py)) = self.pos.get(&k)
                && self.prev.is_some()
            {
                let s = (x - px).abs().max((y - py).abs());
                if s > self.worst_step {
                    self.worst_step = s;
                    self.worst_who = format!("{k} at t={t:.2} ({px},{py})→({x},{y})");
                }
            }
            self.pos.insert(k, (x, y));
        }
        // nobody walks on water: over the pond a sprout is either in it (cut off at the waterline,
        // a few rows of it under) or clear above it (hopping); the floater rides its ring
        if let Some(l) = self.hd.layer()
            && let Some((x0, x1)) = l.geo.spots.pond
        {
            let wl = l.geo.surf_at((x0 + x1) as f32 / 2.0) as i32 + 1;
            for (k, x, y, clip, float) in self.hd.play.wet.borrow().iter() {
                if *float || *x < (x0 + 6) as f32 || *x > (x1 - 6) as f32 {
                    continue;
                }
                let gy = y.round() as i32;
                // near the banks its feet are under (wading); from 16 px in, its lower body too
                let mid = *x >= (x0 + 16) as f32 && *x <= (x1 - 16) as f32;
                let under = clip.is_some_and(|cy| cy <= wl && cy < gy) && gy > wl + if mid { 3 } else { 0 };
                let above = gy <= wl - 6;
                if under || above {
                    self.crossed += 1;
                } else {
                    self.on_water.push((t, k.clone(), *x, *y));
                }
                // nobody wades in lava (the floater's ring is the floater, on the bank by then)
                if under && self.hd.play.lava_now() {
                    self.on_lava.push((t, k.clone(), format!("in the lava at x {x}")));
                }
            }
        }
        // the lava jumpers: nothing of them over the lake unless they're in the air, and then
        // clear of its surface
        for (k, air, low) in self.hd.play.lava_probe.borrow().iter() {
            match (air, low) {
                (true, Some(g)) if *g < 1 => self.on_lava.push((t, k.clone(), format!("{g} px over the lava in the air"))),
                (false, Some(g)) => self.on_lava.push((t, k.clone(), format!("over the lava on the ground ({g} px)"))),
                (true, _) => self.leapt += 1,
                _ => {}
            }
        }
        // what wasn't drawn this frame isn't compared when it comes back
        self.pos.retain(|k, _| seen.contains(k));
        let gy = self.hd.layer().map(|l| l.geo.gy).unwrap_or(0);
        // (the volcano's plume and bombs move like characters)
        let movers: Vec<Box4> = super::fire::MOVERS
            .with(|m| m.borrow_mut().drain(..).map(|(x, y, r)| ((x - r) as i32 - 2, (y - r) as i32 - 2, (x + r) as i32 + 2, (y + r) as i32 + 2)).collect());
        if let Some(p) = &self.prev
            && p.w == self.cv.w
            && p.h == self.cv.h
        {
            let mut skip = boxes(&probe);
            skip.extend(movers.iter().copied());
            skip.extend(self.movers_prev.iter().copied());
            skip.extend(self.boxes_prev.iter().copied());
            for (n, at) in pops(p, &self.cv, (gy - 6, gy + 2), &skip) {
                self.pop_list.push((t, n, at));
            }
        }
        if let Some(dir) = &self.dump {
            let mut out = format!("P6\n{} {}\n255\n", self.cv.w, self.cv.h).into_bytes();
            out.extend(self.cv.px.iter().flat_map(|p| p.map(|v| v.clamp(0.0, 255.0) as u8)));
            std::fs::write(format!("{dir}/f{:04}.ppm", self.n), out).unwrap();
        }
        if self.fps == 16.0 && self.n.is_multiple_of(64) {
            // a golden frame: FNV over the scene's 8-bit pixels
            let mut h: u64 = 0xcbf29ce484222325;
            for p in &self.cv.px {
                for v in p {
                    h = (h ^ v.clamp(0.0, 255.0) as u64).wrapping_mul(0x100000001b3);
                }
            }
            self.golden.push((t, h));
        }
        self.n += 1;
        self.boxes_prev = boxes(&probe);
        self.movers_prev = movers;
        self.prev = Some(Canvas { px: self.cv.px.clone(), overlays: vec![], mask: vec![], ..Canvas::new(self.cv.w, self.cv.h) });
    }

    pub fn check(&self) {
        assert!(self.worst_step <= 1.0 + 1e-3, "{} @{}fps: a {:.2} px step: {}", self.name, self.fps, self.worst_step, self.worst_who);
        assert!(self.on_water.is_empty(), "{} @{}fps: walking on water {:?}", self.name, self.fps, &self.on_water[..self.on_water.len().min(8)]);
        assert!(self.pop_list.is_empty(), "{} @{}fps: pops {:?}", self.name, self.fps, &self.pop_list[..self.pop_list.len().min(8)]);
        assert!(self.on_lava.is_empty(), "{} @{}fps: touching lava {:?}", self.name, self.fps, &self.on_lava[..self.on_lava.len().min(8)]);
    }
}

/// A script step: the beds, the strain level, the hour (None keeps it), and calm.
pub struct Step {
    pub beds: Vec<Bed>,
    pub heat: f32,
    pub hour: Option<f64>,
    pub calm: bool,
    /// a window size (cols, rows) to change to
    pub size: Option<(i32, i32)>,
}
impl Step {
    pub fn of(beds: Vec<Bed>) -> Step {
        Step { beds, heat: 1.0, hour: None, calm: false, size: None }
    }
}

impl Sc {
    /// Run a script: `script(t, garden)` gives the step for each frame (and may fire events).
    pub fn play(&mut self, t0: f64, secs: f64, script: &dyn Fn(f64, &mut Garden) -> Step) {
        let n = (secs * self.fps as f64) as usize;
        for i in 0..n {
            let t = t0 + i as f64 / self.fps as f64;
            let st = script(t, &mut self.g);
            // the app eases the strain level (it never steps)
            self.heat += (st.heat - self.heat) * (1.0 - (-1.0 / (self.fps * 0.5)).exp());
            self.calm = st.calm;
            if let Some(h) = st.hour {
                self.hour = h;
            }
            if let Some((c, r)) = st.size
                && (c, r) != (self.cols, self.rows)
            {
                // a resize: the frames either side aren't compared pixel for pixel, but every
                // sprout still glides (its steps are checked in scene px, mapped to the new size)
                self.resize(c, r);
                self.pos.clear();
            }
            self.frame(&st.beds, t);
        }
    }
}

/// Run a scenario at 16, 24 (the default), 30 and 60 fps and check each. Its golden frames (a digest of the
/// 16-fps frame every 4 s) go to `HD_GOLDEN_OUT` when set, to compare against a baseline.
fn at_rates(name: &str, cols: i32, rows: i32, hour: f64, secs: f64, script: &dyn Fn(f64, &mut Garden) -> Step) {
    for fps in [16.0, 24.0, 30.0, 60.0] {
        let mut sc = Sc::new(name, cols, rows, hour, fps);
        sc.play(100.0, secs, script);
        sc.check();
        if fps == 16.0
            && let Ok(p) = std::env::var("HD_GOLDEN_OUT")
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(p).unwrap();
            for (t, h) in &sc.golden {
                writeln!(f, "{name} t{t:.0} {h:016x}").unwrap();
            }
        }
    }
}

use St::{Dead, Done, Run, Stall};

/// A run that finishes at `at` (running before, at progress `f`).
fn fin(t: f64, at: f64, f: f32) -> (St, f32) {
    if t >= at { (Done, 1.0) } else { (Run, f) }
}

#[test]
fn hd_play_showcase() {
    // a garden with plenty of finished runs: the swing, the pond, the tower and leapfrog
    at_rates("showcase", 200, 24, 15.0, 30.0, &|_t, _g| {
        Step::of(beds(&[
            ("demo-lab", vec![("a1", Run, 0.5), ("a2", Done, 1.0), ("a3", Done, 1.0), ("a4", Run, 0.2), ("a5", Done, 1.0)]),
            ("web-app", vec![("b1", Done, 1.0), ("b2", Done, 1.0), ("b3", Done, 1.0), ("b4", Run, 0.7)]),
        ]))
    });
}

/// Runs finish one by one: each walks out to its play (the swing for the newest, the pond for
/// the oldest, a tower once its bed's batch is mostly done, leapfrog for a pair) and leaves a
/// flower stake in its slot; a newer finish takes over the swing and the swinger walks on.
#[test]
fn hd_roam_out_and_back() {
    at_rates("roam", 200, 24, 15.0, 70.0, &roam(160.0));
}

/// The roam script: four runs finish in turn and go out to play; the batch is cleared at
/// `clear` (the players finish their pose and come home, then sink).
fn roam(clear: f64) -> impl Fn(f64, &mut Garden) -> Step {
    move |t, g| {
        let f = |k: &str, at: f64, p: f32| {
            let (s, fr) = fin(t, at, p);
            (k.to_string(), s, fr)
        };
        let runs = [f("a1", 104.0, 0.6), f("a2", 112.0, 0.7), f("a3", 122.0, 0.8), f("a4", 134.0, 0.5), ("a5".to_string(), Run, 0.3)];
        // the app sends the Seedwyrm to the bed as each one finishes
        for at in [104.0, 112.0, 122.0, 134.0] {
            if (t - at).abs() < 0.5 / 60.0 + 1e-9 || (t >= at && t - at < 1.0 / 16.0 - 1e-9 && ((t - at) * 60.0).fract() < 1e-6) {
                g.ev_tree(crate::ui::choreo::Kind::Wyrm, t, Some(10.0));
            }
        }
        let v: Vec<(&str, St, f32)> = runs.iter().map(|(k, s, p)| (k.as_str(), *s, *p)).collect();
        if t >= clear {
            return Step::of(beds(&[("demo-lab", vec![("a5", Run, 0.4)])]));
        }
        Step::of(beds(&[("demo-lab", v)]))
    }
}

/// A run cleared while it wades through the pond goes under the water where it is (it used to
/// sink on the surface as if the pond were ground: whether one is in the pond when the batch
/// clears hangs on timing, such as where the swing hangs).
#[test]
fn hd_a_run_cleared_in_the_pond_goes_under() {
    // a moment one of the batch wades mid-pond (played through, never cleared)
    let mut sc = Sc::new("pond_clear", 200, 24, 15.0, 16.0);
    let never = roam(f64::INFINITY);
    let mut when = None;
    for i in 0..(80 * 16) {
        let t = 100.0 + i as f64 / 16.0;
        let st = never(t, &mut sc.g);
        sc.frame(&st.beds, t);
        let Some((x0, x1)) = sc.hd.layer().and_then(|l| l.geo.spots.pond) else { continue };
        let wading = sc
            .hd
            .play
            .wet
            .borrow()
            .iter()
            .any(|(k, x, _, clip, float)| k != "a5" && !float && clip.is_some() && *x > (x0 + 16) as f32 && *x < (x1 - 16) as f32);
        if wading {
            when = Some(t);
            break;
        }
    }
    let t1 = when.expect("one of the batch wades through the pond");
    // the batch cleared right then: it goes under, never standing on the water
    for fps in [16.0, 30.0] {
        let mut sc = Sc::new("pond_clear", 200, 24, 15.0, fps);
        sc.play(100.0, t1 - 100.0 + 3.0, &roam(t1));
        sc.check();
    }
}

/// Moods: the strain level climbs calm → busy → sweaty → on fire and back; every running
/// sprout's fidget follows, the face switch covered by a blink.
#[test]
fn hd_moods() {
    at_rates("moods", 160, 20, 13.0, 24.0, &|t, _g| {
        let heat = [0.0, 1.0, 2.0, 3.0, 2.0, 1.0][(((t - 100.0) / 4.0) as usize).min(5)];
        Step { heat, ..Step::of(beds(&[("demo-lab", vec![("m1", Run, 0.2), ("m2", Run, 0.45), ("m3", Run, 0.7), ("m4", Run, 0.95)])])) }
    });
}

/// Naps, rain and peeking: a run stalls (cap and z's), wakes when progress resumes; one crashes
/// (its raincloud gathers, rain starts inside it, a puddle forms) and is re-run (it clears with
/// a sun peek); a new run peeks out of the soil and pops up a stage.
#[test]
fn hd_naps_rain_and_peeking() {
    at_rates("states", 160, 20, 10.0, 30.0, &|t, _g| {
        let nap = if (104.0..116.0).contains(&t) { (Stall, 0.4) } else { (Run, 0.45) };
        let crash = if t < 106.0 {
            (Run, 0.5)
        } else if t < 120.0 {
            (Dead, 0.5)
        } else {
            (Run, 0.02)
        };
        let mut runs = vec![("n1", nap.0, nap.1), ("c1", crash.0, crash.1)];
        if t >= 102.0 {
            runs.push(("p1", Run, if t < 112.0 { 0.0 } else { 0.1 }));
        }
        Step::of(beds(&[("demo-lab", runs)]))
    });
}

/// Night: as the light goes the players walk to the island's edge and sit, the swinger rocks
/// gently, the floater sleeps, finished runs in their slots sleep, running ones put on headlamps;
/// at dawn they go back to play. (The clock runs fast here: 20 minutes in 30 s.)
fn night_beds() -> Vec<Bed> {
    beds(&[
        ("demo-lab", vec![("a1", Run, 0.5), ("a2", Done, 1.0), ("a3", Done, 1.0), ("a4", Done, 1.0), ("a5", Done, 1.0)]),
        ("web-app", vec![("b1", Done, 1.0), ("b2", Done, 1.0)]),
    ])
}

#[test]
fn hd_dusk_to_night() {
    at_rates("dusk", 200, 24, 19.7, 45.0, &|t, _g| Step { hour: Some(19.75 + (t - 100.0) / 30.0 * 0.34), ..Step::of(night_beds()) });
}

#[test]
fn hd_night_to_dawn() {
    at_rates("dawn", 200, 24, 5.2, 45.0, &|t, _g| Step { hour: Some(5.25 + (t - 100.0) / 30.0 * 0.34), ..Step::of(night_beds()) });
}

/// Calm mode (`z`) freezes everyone on a pleasant pose (never mid-air), and lets go again.
#[test]
fn hd_calm() {
    at_rates("calm", 200, 24, 15.0, 30.0, &|t, _g| Step {
        calm: (108.0..120.0).contains(&t),
        ..Step::of(beds(&[
            ("demo-lab", vec![("a1", Run, 0.5), ("a2", Done, 1.0), ("a3", Done, 1.0), ("a5", Done, 1.0)]),
            ("web-app", vec![("b1", Done, 1.0), ("b2", Done, 1.0), ("b3", Done, 1.0)]),
        ]))
    });
}

/// A sky that is turned to another hour is painted for that hour at once, while its light is still
/// on the way there: nothing is left to build when it arrives.
#[test]
fn hd_a_turned_sky_is_painted_ahead() {
    let mut sc = Sc::new("ahead", 128, 24, 12.0, 30.0);
    let b = beds(&[("demo-lab", vec![("a1", Run, 0.5)])]);
    let rig = |sc: &Sc| sc.hd.layer().unwrap().inp.rig.clone();
    sc.frame(&b, 100.0);
    let noon = rig(&sc);
    sc.hd.ahead = Some(21.0);
    sc.frame(&b, 100.1);
    let night = rig(&sc);
    assert!(night != noon);
    (sc.hour, sc.hd.ahead) = (21.0, None);
    sc.frame(&b, 101.0);
    assert!(rig(&sc) == night);
}

/// Resizing: the layout is re-picked, the cached layer rebuilds (stretched old one meanwhile,
/// then a crossfade), roaming sprouts glide to the new spots, and the small-window fallback
/// switches both ways (players walk home and play in place; then walk out again).
#[test]
fn hd_resize_and_small_window() {
    at_rates("resize", 200, 24, 15.0, 40.0, &|t, _g| {
        let size = if t < 108.0 {
            (200, 24)
        } else if t < 118.0 {
            (170, 22)
        } else if t < 128.0 {
            (150, 14)
        } else {
            (200, 24)
        };
        Step {
            size: Some(size),
            ..Step::of(beds(&[
                ("demo-lab", vec![("a1", Run, 0.5), ("a2", Done, 1.0), ("a3", Done, 1.0), ("a5", Done, 1.0)]),
                ("web-app", vec![("b1", Done, 1.0), ("b2", Done, 1.0), ("b3", Done, 1.0)]),
            ]))
        }
    });
}

#[test]
#[ignore]
fn hd_trace() {
    // HD_TRACE=scenario:key:t0:t1 prints where a sprout was drawn, frame by frame
    let spec = std::env::var("HD_TRACE").unwrap_or_default();
    let p: Vec<&str> = spec.split(':').collect();
    let (name, key, t0, t1) = (p[0], p[1], p[2].parse::<f64>().unwrap(), p[3].parse::<f64>().unwrap());
    let mut sc = Sc::new(name, 200, 24, 15.0, 16.0);
    let roam = |t: f64, g: &mut Garden| {
        let f = |k: &str, at: f64, p: f32| {
            let (s, fr) = fin(t, at, p);
            (k.to_string(), s, fr)
        };
        let runs = [f("a1", 104.0, 0.6), f("a2", 112.0, 0.7), f("a3", 122.0, 0.8), f("a4", 134.0, 0.5), ("a5".to_string(), Run, 0.3)];
        let _ = g;
        let v: Vec<(&str, St, f32)> = runs.iter().map(|(k, s, p)| (k.as_str(), *s, *p)).collect();
        if t >= 160.0 {
            return Step::of(beds(&[("demo-lab", vec![("a5", Run, 0.4)])]));
        }
        Step::of(beds(&[("demo-lab", v)]))
    };
    let resize = |t: f64, _g: &mut Garden| {
        let size = if t < 108.0 {
            (200, 24)
        } else if t < 118.0 {
            (170, 22)
        } else if t < 128.0 {
            (150, 14)
        } else {
            (200, 24)
        };
        Step {
            size: Some(size),
            ..Step::of(beds(&[
                ("demo-lab", vec![("a1", Run, 0.5), ("a2", Done, 1.0), ("a3", Done, 1.0), ("a5", Done, 1.0)]),
                ("web-app", vec![("b1", Done, 1.0), ("b2", Done, 1.0), ("b3", Done, 1.0)]),
            ]))
        }
    };
    let n = ((t1 - 100.0) * 16.0) as usize;
    for i in 0..n {
        let t = 100.0 + i as f64 / 16.0;
        let st = if name == "roam" { roam(t, &mut sc.g) } else { resize(t, &mut sc.g) };
        if let Some((c, r)) = st.size
            && (c, r) != (sc.cols, sc.rows)
        {
            sc.resize(c, r);
        }
        sc.frame(&st.beds, t);
        if t >= t0 {
            let pr = sc.hd.play.probe.borrow().iter().find(|q| q.0 == key).cloned();
            eprintln!("t={t:.3} {key} {:?} {}", pr.map(|q| (q.1, q.2)), sc.hd.play.debug(key));
        }
    }
}

/// `cargo test --release hd_bench -- --ignored --nocapture`: per-frame cost of the HD scene.
#[test]
#[ignore]
fn hd_bench() {
    let mut sc = Sc::new("bench", 240, 24, 15.0, 16.0);
    let b = beds(&[
        ("demo-lab", vec![("a1", Run, 0.5), ("a2", Done, 1.0), ("a3", Done, 1.0), ("a4", Run, 0.2), ("a5", Done, 1.0)]),
        ("web-app", vec![("b1", Done, 1.0), ("b2", Done, 1.0), ("b3", Done, 1.0), ("b4", Run, 0.7)]),
    ]);
    sc.frame(&b, 100.0);
    let n = 320;
    let t0 = std::time::Instant::now();
    for i in 1..n {
        let t = 100.0 + i as f64 / 16.0;
        let si_beds = &b;
        let lw = sc.cols * 2;
        let si = SceneIn {
            t,
            hour: sc.hour,
            heat: 1.0,
            change_t: -9.0,
            mem: 0.5,
            disk: 0.4,
            disk_low: 0.0,
            cpu: 0.5,
            beds: si_beds,
            weeds: [0.0; 3],
            right_x: lw - 36,
            compact: false,
            fade: 1.0,
            season: Season::Summer,
        };
        sc.hd.draw(&mut sc.cv, &si, &mut sc.g);
    }
    let per = t0.elapsed().as_secs_f64() * 1000.0 / n as f64;
    eprintln!("HD scene: {per:.3} ms a frame ({}x{} px)", sc.cv.w, sc.cv.h);
    let p = super::scene::PROF.with(|p| p.borrow().clone());
    for (k, v) in p {
        eprintln!("  {k}: {:.3} ms", v * 1000.0 / n as f64);
    }
}

/// Bees: working sessions hum over their bed and along the crown's blossoms, idle ones play tag
/// around the crown (the chase gap breathes), a leftover one perches on the bed post; sessions
/// come and go (each bee fades in and out), and the flyers rest as night falls.
#[test]
fn hd_bees() {
    at_rates("bees", 200, 24, 15.0, 36.0, &|t, _g| {
        let mut b = beds(&[("demo-lab", vec![("a1", Run, 0.5), ("a2", Run, 0.3)]), ("web-app", vec![("b1", Run, 0.6)])]);
        let (fly, rest) = if t < 110.0 {
            (2, 3)
        } else if t < 122.0 {
            (0, 1)
        } else {
            (3, 2)
        };
        b[0].bees_fly = fly;
        b[0].bees_rest = rest;
        b[1].bees_rest = 1;
        Step { hour: Some(if t < 128.0 { 15.0 } else { 19.9 + (t - 128.0) / 8.0 * 0.3 }), ..Step::of(b) }
    });
}

/// `HD_STILLS=dir cargo test --release hd_stills -- --ignored`: stills of the Sky Garden in each
/// weather, time of day and size (PPM), for review and the golden pictures.
#[test]
#[ignore]
fn hd_stills() {
    let dir = std::env::var("HD_STILLS").unwrap_or("/tmp/hd-stills".into());
    std::fs::create_dir_all(&dir).unwrap();
    let garden = || {
        let mut b = beds(&[
            ("demo-lab", vec![("a1", Run, 0.5), ("a2", Done, 1.0), ("a3", Stall, 0.4), ("a4", Run, 0.02), ("a5", Done, 1.0), ("a6", Dead, 0.6)]),
            ("web-app", vec![("b1", Done, 1.0), ("b2", Done, 1.0), ("b3", Done, 1.0), ("b4", Run, 0.7)]),
        ]);
        b[0].bees_fly = 1;
        b[0].bees_rest = 2;
        b
    };
    let cases: &[(&str, i32, i32, f64, f32)] = &[
        ("dusk-calm", 240, 24, 18.4, 0.0),
        ("day-busy", 240, 24, 13.0, 1.0),
        ("day-sweaty", 240, 24, 13.0, 2.0),
        ("day-fire", 240, 24, 13.0, 3.0),
        ("dawn", 240, 24, 6.6, 1.0),
        ("night", 240, 24, 23.0, 1.0),
        ("small", 180, 14, 18.4, 1.0),
        ("portrait", 100, 26, 13.0, 1.0),
    ];
    // the user's own state: disk 5% free (the crown thins, autumn), 16M tokens today, memory
    // pressure warn, at night; stalled runs at every stage
    {
        let mut sc = Sc::new("lowdisk-night", 250, 24, 4.4, 16.0);
        sc.g.tree_data = crate::ui::tree::TreeData::mock(0.05, 1.0);
        sc.g.tree_data.tok_m = 16.0;
        sc.disk_low = 1.0;
        let b = || {
            let mut v = beds(&[
                (
                    "demo-lab",
                    vec![("d1", Done, 1.0), ("d2", Done, 1.0), ("d3", Done, 1.0), ("d4", Done, 1.0), ("r1", Run, 0.7), ("r2", Run, 0.5), ("r3", Run, 0.8)],
                ),
                ("web-app", vec![("s0", Stall, 0.02), ("s1", Stall, 0.2), ("s2", Stall, 0.45), ("s3", Stall, 0.75), ("s4", Stall, 0.95), ("s5", Stall, 0.35)]),
            ]);
            v[1].bees_rest = 2;
            v
        };
        for i in 0..48 {
            sc.frame(&b(), 100.0 + i as f64 / 16.0);
        }
        let mut out = format!("P6\n{} {}\n255\n", sc.cv.w, sc.cv.h).into_bytes();
        out.extend(sc.cv.px.iter().flat_map(|p| p.map(|v| v.clamp(0.0, 255.0) as u8)));
        std::fs::write(format!("{dir}/lowdisk-night.ppm"), out).unwrap();
    }
    for &(name, cols, rows, hour, heat) in cases {
        let mut sc = Sc::new(name, cols, rows, hour, 16.0);
        sc.heat = heat;
        for i in 0..48 {
            let b = garden();
            let t = 100.0 + i as f64 / 16.0;
            sc.heat = heat;
            sc.frame(&b, t);
        }
        let mut out = format!("P6\n{} {}\n255\n", sc.cv.w, sc.cv.h).into_bytes();
        out.extend(sc.cv.px.iter().flat_map(|p| p.map(|v| v.clamp(0.0, 255.0) as u8)));
        std::fs::write(format!("{dir}/{name}.ppm"), out).unwrap();
    }
}

/// `g` (or the window) changes the garden's height: the ground line moves with it, and every
/// sprout in a slot stands on the new line at once (it never crawls after it, half in the soil).
#[test]
fn hd_garden_size_toggle_keeps_sprouts_on_the_ground() {
    let b = beds(&[("demo-lab", vec![("a1", Run, 0.5), ("a2", Stall, 0.3), ("a3", Run, 0.8)])]);
    let mut sc = Sc::new("g", 200, 24, 13.0, 16.0);
    for i in 0..32 {
        sc.frame(&b, 100.0 + i as f64 / 16.0);
    }
    for (k, rows) in [(0, 16), (1, 24), (2, 18)] {
        sc.resize(200, rows);
        let t = 102.0 + k as f64;
        sc.frame(&b, t);
        let gy = sc.hd.layer().unwrap().geo.gy as f32;
        for (key, _, y) in sc.hd.play.probe.borrow().iter().filter(|p| !p.0.contains(':')) {
            assert!((y - (gy - 2.0)).abs() <= 2.0, "{rows} rows: {key} drawn at {y}, the ground is {gy}");
        }
    }
}

/// Perched bees share their posts' depth: the beds' posts stand in front of the runs in their
/// slots, so a bee sitting on one is drawn after every run in a slot (flyers still last). And
/// no run covers any of a perched bee: its whole footprint shows, whether or not runs stand
/// beside its post (the right post of one bed and the left post of the next sit between runs).
#[test]
fn hd_perched_bees_share_their_posts_depth() {
    for hour in [13.0, 23.0] {
        let mut b = beds(&[("demo-lab", vec![("a1", Run, 0.5), ("a2", Stall, 0.3), ("a3", Run, 0.8)]), ("web-app", vec![("b1", Run, 0.6)])]);
        b[0].bees_rest = 3; // two play tag, one perches
        b[0].bees_fly = 1;
        b[1].bees_rest = 1;
        let mut sc = Sc::new("perch", 200, 24, hour, 16.0);
        for i in 0..40 {
            sc.frame(&b, 100.0 + i as f64 / 16.0);
        }
        let probe = sc.hd.play.probe.borrow().clone();
        let last_sprout = probe.iter().rposition(|p| !p.0.contains(':')).expect("sprouts drawn");
        let perched: Vec<usize> = probe.iter().enumerate().filter(|(_, p)| p.0.contains(":rest")).map(|(i, _)| i).collect();
        assert!(!perched.is_empty(), "a bee perches at {hour}");
        assert!(perched.iter().all(|&i| i > last_sprout), "perched bees drawn before a run in its slot at {hour}: {probe:?}");
        if hour < 20.0 {
            let flyers: Vec<usize> =
                probe.iter().enumerate().filter(|(_, p)| p.0.starts_with("bee:") && !p.0.contains(":rest") && !p.0.contains(":fly")).map(|(i, _)| i).collect();
            assert!(flyers.iter().all(|&i| i > *perched.last().unwrap()), "flyers drawn last: {probe:?}");
        }
    }
    // the footprint: the same beds with and without their runs, with and without bees resting
    // (bed 0's two play tag; bed 1's two perch on its posts: the left one sits by bed 0's last run)
    let frame = |runs: bool, bees: bool| -> (Canvas, Vec<(String, f32, f32)>) {
        let mut b = beds(&[("demo-lab", vec![("a1", Run, 0.5), ("a2", Run, 0.3), ("a3", Run, 0.8)]), ("web-app", vec![("b1", Run, 0.6), ("b2", Run, 0.4)])]);
        if !runs {
            for bed in b.iter_mut() {
                bed.sprouts.clear();
            }
        }
        (b[0].bees_rest, b[1].bees_rest) = if bees { (2, 2) } else { (0, 0) };
        let mut sc = Sc::new("perch-fp", 200, 24, 13.0, 16.0);
        sc.calm = true; // (the tag game holds still: only the perched bees differ)
        for i in 0..8 {
            sc.frame(&b, 100.0 + i as f64 / 16.0);
        }
        let probe = sc.hd.play.probe.borrow().clone();
        (Canvas { px: sc.cv.px.clone(), overlays: vec![], mask: vec![], ..Canvas::new(sc.cv.w, sc.cv.h) }, probe)
    };
    let footprint = |runs: bool, x: f32, y: f32| -> usize {
        let ((a, _), (b, _)) = (frame(runs, true), frame(runs, false));
        let mut n = 0;
        for yy in (y as i32 - 10)..=(y as i32 + 8) {
            for xx in (x as i32 - 9)..=(x as i32 + 9) {
                let (p, q) = (a.get(xx, yy), b.get(xx, yy));
                if (0..3).any(|k| (p[k] - q[k]).abs() > 6.0) {
                    n += 1;
                }
            }
        }
        n
    };
    let (_, probe) = frame(true, true);
    let perched: Vec<(f32, f32)> = probe.iter().filter(|p| p.0.starts_with("bee:web-app:rest")).map(|p| (p.1, p.2)).collect();
    assert_eq!(perched.len(), 2, "two bees perch on the second bed's posts: {probe:?}");
    for (x, y) in perched {
        let (busy, clear) = (footprint(true, x, y), footprint(false, x, y));
        assert!(clear > 20 && busy >= clear * 95 / 100, "the bee on the post at ({x}, {y}) shows {busy} px beside the runs, {clear} px alone");
    }
}

/// Nobody walks on water: finished runs heading out past the pond (to leapfrog, the tower, the
/// night seats) and back wade in and swim across, at a wide, a narrow and a portrait size.
#[test]
fn hd_walkers_cross_the_pond_in_it_not_on_it() {
    for (cols, rows) in [(200, 24), (150, 30), (100, 40)] {
        for fps in [16.0, 60.0] {
            let mut sc = Sc::new(&format!("pond-{cols}x{rows}"), cols, rows, 15.0, fps);
            sc.play(100.0, 40.0, &|t, _g| {
                let done = |at: f64| if t >= at { (Done, 1.0) } else { (Run, 0.6) };
                let r = |k: &'static str, at: f64| {
                    let (s, f) = done(at);
                    (k, s, f)
                };
                // they all walk out to play; at 130 the night falls and they walk to the seats
                let hour = if t < 124.0 { 15.0 } else { 19.75 + (t - 124.0) / 16.0 * 0.4 };
                Step {
                    hour: Some(hour),
                    ..Step::of(beds(&[
                        ("demo-lab", vec![r("w1", 101.0), r("w2", 102.0), r("w3", 103.0), r("w4", 104.0)]),
                        ("web-app", vec![r("v1", 101.5), r("v2", 102.5), r("v3", 103.5)]),
                    ]))
                }
            });
            sc.check();
            let pond = sc.hd.layer().and_then(|l| l.geo.spots.pond);
            if pond.is_some() {
                assert!(sc.crossed > 0, "{} @{fps}fps: nobody crossed the pond (the test proves nothing)", sc.name);
            }
            eprintln!("{} @{fps}: pond {pond:?}, {} frames in the water", sc.name, sc.crossed);
        }
    }
}

/// The pace is the same at any frame rate and data rate: every mover (walkers, the swing, the
/// pond, the tower and leapfrog, bees, the Seedwyrm and its seed) is sampled every half second
/// over a minute at 8, 16, 30 and 60 fps, and at 16 fps with the extra frames of an 8-Hz data
/// tick between; each covers the same distance and is in the same place as at 16 fps.
#[test]
fn hd_movers_keep_the_same_pace_at_any_frame_rate() {
    type Track = std::collections::BTreeMap<String, Vec<(f32, f32)>>;
    let script = |t: f64, g: &mut Garden| -> Step {
        let f = |k: &'static str, at: f64| if t >= at { (k, Done, 1.0) } else { (k, Run, 0.6) };
        for at in [104.0, 120.0, 136.0] {
            // (every frame grid here lands on these times)
            if (t - at).abs() < 1e-6 {
                g.ev_tree(crate::ui::choreo::Kind::Wyrm, t, Some(10.0));
            }
        }
        let mut b = beds(&[
            ("demo-lab", vec![f("a1", 102.0), f("a2", 104.0), f("a3", 120.0), f("a4", 136.0), ("a5", Run, 0.3)]),
            ("web-app", vec![f("b1", 101.0), f("b2", 103.0), ("b3", Run, 0.6)]),
        ]);
        (b[0].bees_fly, b[0].bees_rest, b[1].bees_rest) = (2, 1, 1);
        Step::of(b)
    };
    // frames at `times`; positions recorded at the frames on the half-second grid
    let run = |fps: f32, times: Vec<f64>| -> Track {
        let mut sc = Sc::new(&format!("pace-{fps}"), 200, 24, 15.0, fps);
        let mut tr = Track::new();
        for t in times {
            let st = script(t, &mut sc.g);
            sc.frame(&st.beds, t);
            let k = (t - 100.0) * 2.0;
            if (k - k.round()).abs() < 1e-6 {
                for (key, x, y) in sc.hd.play.probe.borrow().iter() {
                    let v = tr.entry(key.clone()).or_default();
                    v.resize(k.round() as usize, (f32::NAN, f32::NAN));
                    v.push((*x, *y));
                }
            }
        }
        if fps >= 16.0 {
            sc.check();
        }
        tr
    };
    let grid = |fps: f32| -> Vec<f64> { (0..(60.0 * fps) as usize).map(|i| 100.0 + i as f64 / fps as f64).collect() };
    let base = run(16.0, grid(16.0));
    // an 8-Hz data tick at 16 fps: a burst frame lands between the regular ones
    let mut hz8: Vec<f64> = grid(16.0);
    hz8.extend((0..480).map(|i| 100.031 + i as f64 / 8.0));
    hz8.sort_by(f64::total_cmp);
    let dist = |v: &[(f32, f32)]| -> f32 {
        v.windows(2).filter(|w| !w[0].0.is_nan() && !w[1].0.is_nan()).map(|w| (w[1].0 - w[0].0).abs() + (w[1].1 - w[0].1).abs()).sum()
    };
    let movers: Vec<&String> = base.keys().filter(|k| dist(&base[*k]) > 20.0).collect();
    assert!(movers.iter().any(|k| k.starts_with("bee")) && movers.iter().any(|k| *k == "wyrm") && movers.len() >= 6, "movers {movers:?}");
    for (name, tr) in [("8 fps", run(8.0, grid(8.0))), ("30 fps", run(30.0, grid(30.0))), ("60 fps", run(60.0, grid(60.0))), ("16 fps + 8 Hz", run(16.0, hz8))]
    {
        for k in &movers {
            let (a, b) = (&base[*k], tr.get(*k).map(|v| v.as_slice()).unwrap_or(&[]));
            let (da, db) = (dist(a), dist(b));
            eprintln!("{name:>14} {k:>14}: {da:7.1} px vs {db:7.1} px a minute");
            assert!((db - da).abs() <= 0.03 * da + 4.0, "{name}: {k} covers {db:.1} px a minute, {da:.1} at 16 fps");
            // and it's in the same place at the same moment (a pixel or two of rounding)
            let n = a.len().min(b.len());
            let off: Vec<f32> =
                (0..n).filter(|&i| !a[i].0.is_nan() && !b[i].0.is_nan()).map(|i| (a[i].0 - b[i].0).abs().max((a[i].1 - b[i].1).abs())).collect();
            let mean = off.iter().sum::<f32>() / off.len().max(1) as f32;
            assert!(mean <= 1.5, "{name}: {k} is {mean:.2} px from where it is at 16 fps, on average");
        }
    }
}

/// The pond stays put: it's dug with room for two more runs, so a run more or less (or any
/// fewer) doesn't move it or the play spots past it; it moves only when the beds reach it or
/// there's no room for it where it is.
#[test]
fn hd_the_pond_stays_put_as_runs_come_and_go() {
    use super::scene::spots;
    use super::world::BedGeo;
    let sk = crate::ui::tree::Skeleton::default();
    // one bed of `n` runs (30 HD px a run), as the app lays them out
    let bed = |n: i32| vec![BedGeo { x0: 6, x1: 6 + 36 + (n - 1) * 30, slots: vec![], lift: 0 }];
    let (w, h, right_x) = (800, 192, 380);
    let first = spots(w, h, &bed(4), right_x, &sk, None);
    let p0 = first.pond.expect("a pond");
    let mut was = Some(p0);
    for n in [5, 6, 5, 4, 3, 2, 3, 4] {
        let sp = spots(w, h, &bed(n), right_x, &sk, was);
        assert_eq!(sp.pond, Some(p0), "{n} runs: the pond moved");
        assert_eq!((sp.leap, sp.tower), (first.leap, first.tower), "{n} runs: the play spots moved");
        was = sp.pond;
    }
    // the beds grow into it: it moves (once, with room again)
    let grown = spots(w, h, &bed(7), right_x, &sk, was).pond.expect("a pond");
    assert!(grown.0 > p0.0, "it moves right of the grown bed");
    assert_eq!(spots(w, h, &bed(8), right_x, &sk, Some(grown)).pond, Some(grown), "and stays again");
    // the beds shrink away from it: it stays (nobody's home is dug up)
    assert_eq!(spots(w, h, &bed(1), right_x, &sk, Some(grown)).pond, Some(grown));
    // no room where it is (a narrow window): dug where it fits, or not at all
    let narrow = spots(500, h, &bed(4), 200, &sk, Some(grown));
    assert!(narrow.pond.is_none_or(|p| p.1 as f32 <= 200.0 * 2.0 - 4.0), "{narrow:?}");
}

/// Runs come and go a second apart, then settle; bees leave their posts and come back. The
/// mailbox and the perched bees hold their places while the beds keep changing and glide once
/// they settle (never over a pixel a frame); a bee that leaves flies up and away before it's
/// gone, and one that comes flies in from away to land.
#[test]
fn hd_mailboxes_and_perched_bees_settle_then_glide_and_bees_fly_in_and_away() {
    for fps in [16.0f32, 60.0] {
        let mut sc = Sc::new("settle", 200, 24, 15.0, fps);
        let mut track: std::collections::BTreeMap<String, Vec<(f64, f32, f32)>> = Default::default();
        sc.play(100.0, 0.0, &|_t, _g| Step::of(vec![]));
        let n = (34.0 * fps) as usize;
        for i in 0..n {
            let t = 100.0 + i as f64 / fps as f64;
            // a run arrives every second from 102 to 105 (the bed grows), then nothing changes
            let k = ((t - 101.0).floor() as i32).clamp(0, 4) as usize;
            let mut runs = vec![("s0", St::Run, 0.4), ("s1", St::Run, 0.5)];
            runs.extend([("s2", St::Run, 0.3), ("s3", St::Run, 0.6), ("s4", St::Run, 0.2), ("s5", St::Run, 0.7)].into_iter().take(k));
            // (the growing bed is the last one: only it has room for a mailbox at its end)
            let mut b = beds(&[("web-app", vec![("w0", St::Run, 0.5)]), ("demo-lab", runs)]);
            // four bees rest: the first two play tag, two perch on the posts (rest2 on the left
            // post, rest3 on the right one, which moves as the bed grows); both perched ones
            // leave at 116; one comes back at 122
            b[1].bees_rest = if t < 116.0 {
                4
            } else if t < 122.0 {
                2
            } else {
                3
            };
            sc.frame(&b, t);
            for (key, x, y) in sc.hd.play.probe.borrow().iter() {
                if key.starts_with("mail:") || key.contains(":rest") {
                    track.entry(key.clone()).or_default().push((t, *x, *y));
                }
            }
        }
        sc.check();
        let mail = &track["mail:demo-lab"];
        let at = |v: &[(f64, f32, f32)], t: f64| v.iter().rev().find(|p| p.0 <= t + 1e-9).map(|p| (p.1, p.2)).unwrap();
        // while the bed keeps growing (a run a second) the mailbox stays put
        assert_eq!(at(mail, 101.0).0, at(mail, 104.9).0, "@{fps}: the mailbox moved while the beds were still changing");
        // it goes once they've settled, and gets there
        let (m0, m1) = (at(mail, 105.0).0, at(mail, 133.0).0);
        assert!(m1 > m0 + 60.0, "@{fps}: the mailbox went from {m0} to {m1}");
        // the perched bee whose post moves: lifts off and hovers over its old place while the beds
        // keep changing (it doesn't chase the post), then flies over and lands once they settle
        let r1 = &track["bee:demo-lab:rest3"];
        let (p0, hov) = (at(r1, 101.9), at(r1, 104.9));
        assert!((hov.0 - p0.0).abs() <= 1.0 && p0.1 - hov.1 > 15.0, "@{fps}: it hovers over its old place: {p0:?} → {hov:?}");
        let sat = at(r1, 115.9);
        assert!(sat.0 > p0.0 + 60.0 && (sat.1 - p0.1).abs() <= 1.0, "@{fps}: it lands on its moved post: {p0:?} → {sat:?}");
        // it leaves at 116: up and away, still seen for a few seconds, then gone
        let gone = r1.last().unwrap();
        assert!(gone.0 > 118.0 && gone.0 < 121.0, "@{fps}: it was seen until {}", gone.0);
        assert!(at(r1, 116.0).1 - gone.2 > 30.0, "@{fps}: it flew up from {:?} to {:?}", at(r1, 116.0), (gone.1, gone.2));
        // one comes back at 122: it starts away from the post and lands on it
        let back = track["bee:demo-lab:rest2"].iter().filter(|p| p.0 >= 122.0).cloned().collect::<Vec<_>>();
        let (first, last) = (back.first().unwrap(), back.last().unwrap());
        assert!((first.1 - last.1).hypot(first.2 - last.2) > 30.0, "@{fps}: it arrived from {first:?} to {last:?}");
        // (sitting, it breathes: a pixel up and down)
        let landed = back.iter().rev().take_while(|p| p.1 == last.1 && (p.2 - last.2).abs() <= 2.0).count();
        assert!(landed as f32 > fps * 3.0, "@{fps}: it landed and sat");
    }
}

/// Stack and dive: a bed's finished batch stacks on the pond's bank while nobody floats in it;
/// every other cycle the top one teeters, crouches and dives in (an arc with held quarter turns,
/// head first, a splash), comes up chest-deep, swims back and walks round to its place; between
/// dives the stack cheers and climbs down. No pops, no step over a pixel a frame, nobody on
/// the water, and the diver really goes in.
#[test]
fn hd_stack_and_dive() {
    let script = |_t: f64, _g: &mut Garden| {
        Step::of(beds(&[("demo-lab", vec![("k1", Done, 1.0), ("k2", Done, 1.0), ("k3", Done, 1.0), ("k4", Done, 1.0), ("k5", Run, 0.4)])]))
    };
    for fps in [16.0f32, 24.0, 30.0, 60.0] {
        let mut sc = Sc::new("dive", 200, 24, 14.0, fps);
        let mut deepest: std::collections::HashMap<String, f32> = Default::default();
        let n = (100.0 * fps) as usize;
        let mut wl = 0.0;
        for i in 0..n {
            let t = 100.0 + i as f64 / fps as f64;
            let st = script(t, &mut sc.g);
            sc.frame(&st.beds, t);
            if let Some(l) = sc.hd.layer()
                && let Some((x0, x1)) = l.geo.spots.pond
            {
                wl = l.geo.surf_at((x0 + x1) as f32 / 2.0) + 1.0;
                for (k, x, y) in sc.hd.play.probe.borrow().iter() {
                    if !k.contains(':') && *x > x0 as f32 && *x < x1 as f32 {
                        let e = deepest.entry(k.clone()).or_insert(f32::MIN);
                        *e = e.max(*y);
                    }
                }
            }
        }
        sc.check();
        assert!(sc.hd.layer().is_some_and(|l| l.geo.spots.dive.is_some()), "@{fps}: room for the dive tower");
        let divers: Vec<_> = deepest.iter().filter(|(_, y)| **y > wl + 20.0).collect();
        assert!(!divers.is_empty(), "@{fps}: nobody dived in ({deepest:?}, waterline {wl})");
    }
}

/// Perched bees are alive: by day the bee on a post keeps changing (a breath, blinks, a flutter,
/// a turn at a little action), the same at the same moment at 16 and 30 fps; in calm it holds
/// still; by night it sleeps with z's drifting up; when a run in its bed finishes, a heart.
#[test]
fn hd_perched_bees_are_alive() {
    type Crops = Vec<(f64, u64)>;
    let run = |hour: f64, fps: f32, calm: bool, finish: bool| -> (Crops, Vec<String>) {
        let mut sc = Sc::new(&format!("alive-h{hour}{}{}", if calm { "-calm" } else { "" }, if finish { "-finish" } else { "" }), 200, 24, hour, fps);
        let mut crops = vec![];
        let mut keys = vec![];
        let n = (14.0 * fps) as usize;
        for i in 0..n {
            let t = 100.0 + i as f64 / fps as f64;
            let st = if finish && t >= 106.0 { (Done, 1.0) } else { (Run, 0.5) };
            let mut b = beds(&[("demo-lab", vec![("a1", Run, 0.5), ("a2", st.0, st.1)]), ("web-app", vec![("b1", Run, 0.6)])]);
            (b[0].bees_rest, b[1].bees_rest) = (3, 1); // two play tag; demo-lab's rest2 and web-app's rest0 perch
            sc.calm = calm;
            sc.frame(&b, t);
            let probe = sc.hd.play.probe.borrow().clone();
            keys.extend(probe.iter().filter(|p| p.0.starts_with("bee:web-app:rest0:") || p.0.starts_with("bee:demo-lab:rest2:")).map(|p| p.0.clone()));
            let k = (t - 100.0) * 2.0;
            if (k - k.round()).abs() < 1e-6
                && let Some(p) = probe.iter().find(|p| p.0 == "bee:web-app:rest0")
            {
                let (x, y) = (p.1 as i32, p.2 as i32);
                let mut h: u64 = 1469598103934665603;
                for yy in y - 12..y + 8 {
                    for xx in x - 10..x + 10 {
                        for v in sc.cv.get(xx, yy) {
                            h = (h ^ v.clamp(0.0, 255.0) as u64).wrapping_mul(1099511628211);
                        }
                    }
                }
                crops.push((t, h));
            }
        }
        sc.check();
        (crops, keys)
    };
    let (day16, _) = run(13.0, 16.0, false, false);
    let (day30, _) = run(13.0, 30.0, false, false);
    let distinct: std::collections::HashSet<u64> = day16.iter().map(|c| c.1).collect();
    assert!(distinct.len() >= 4, "a perched bee by day looks the same all the time ({} looks)", distinct.len());
    assert_eq!(day16, day30, "a perched bee's look follows the clock, not the frame rate");
    let (calm, _) = run(13.0, 16.0, true, false);
    let still: std::collections::HashSet<u64> = calm.iter().skip(2).map(|c| c.1).collect();
    assert_eq!(still.len(), 1, "in calm a perched bee holds still");
    let (_, night) = run(23.2, 16.0, false, false);
    assert!(night.iter().any(|k| k.contains(":z")), "a perched bee sleeps at night (z's)");
    let (_, joy) = run(13.0, 16.0, false, true);
    assert!(joy.iter().any(|k| k == "bee:demo-lab:rest2:heart"), "a heart when a run in its bed finishes");
}

/// `cargo test --release hd_fire_bench -- --ignored --nocapture`: the HD scene's frame time at
/// full fire, at 220x26 cells and at 240x60 cells (median of 5 runs of 160
/// frames, after the fire layer is built and faded in).
#[test]
#[ignore]
fn hd_fire_bench() {
    let mut b = beds(&[
        ("demo-lab", vec![("d1", Done, 1.0), ("d2", Done, 1.0), ("d3", Done, 1.0), ("p1", Run, 0.02), ("p2", Run, 0.03), ("r1", Run, 0.2), ("r2", Run, 0.45)]),
        ("web-app", vec![("r3", Run, 0.7), ("s1", Stall, 0.4), ("s2", Stall, 0.6), ("r4", Run, 0.92)]),
    ]);
    for x in b.iter_mut() {
        x.bees_fly = 1;
    }
    for (cols, rows) in [(220, 26), (240, 60)] {
        let mut sc = Sc::new("firebench", cols, rows, 15.0, 16.0);
        sc.heat = 3.0;
        for i in 0..96 {
            sc.frame(&b, 100.0 + i as f64 / 16.0);
        }
        let lw = sc.cols * 2;
        let mut runs = vec![];
        let mut t = 106.0;
        for _ in 0..5 {
            let n = 160;
            let t0 = std::time::Instant::now();
            for _ in 0..n {
                t += 1.0 / 16.0;
                let si = SceneIn {
                    t,
                    hour: sc.hour,
                    heat: 3.0,
                    change_t: -9.0,
                    mem: 0.5,
                    disk: 0.4,
                    disk_low: 0.0,
                    cpu: 0.99,
                    beds: &b,
                    weeds: [0.0; 3],
                    right_x: lw - if lw < 150 { 26 } else { 36 },
                    compact: lw < 150,
                    fade: 1.0,
                    season: Season::Summer,
                };
                sc.hd.draw(&mut sc.cv, &si, &mut sc.g);
            }
            runs.push(t0.elapsed().as_secs_f64() * 1000.0 / n as f64);
        }
        runs.sort_by(|a, b| a.total_cmp(b));
        eprintln!(
            "HD at full fire, {cols}x{rows} cells ({}x{} px): median {:.3} ms a frame (runs {:?})",
            sc.cv.w,
            sc.cv.h,
            runs[2],
            runs.iter().map(|v| (v * 1000.0).round() / 1000.0).collect::<Vec<_>>()
        );
    }
}

/// The garden on fire (beds with finished runs, a peeker, nappers and runners, a working bee).
fn fire_beds() -> Vec<Bed> {
    let mut b = beds(&[
        ("demo-lab", vec![("d1", Done, 1.0), ("d2", Done, 1.0), ("d3", Done, 1.0), ("p1", Run, 0.02), ("r1", Run, 0.2), ("r2", Run, 0.45)]),
        ("web-app", vec![("r3", Run, 0.7), ("s1", Stall, 0.4), ("r4", Run, 0.92)]),
    ]);
    b[0].bees_fly = 1;
    b
}

/// On fire and back: sweaty, the pond simmering, then the fire layer comes in (the volcano
/// with it, and wakes), the pond turns to lava (its floater hops out and fans itself), the
/// heads burn, the bees ferry water; then it dies down and the floater hops back in. Nothing
/// steps over a pixel, pops or vanishes; nobody is in the lava.
#[test]
fn hd_fire_ramp_up_and_down() {
    at_rates("fire", 220, 26, 15.0, 40.0, &|t, _g| {
        let heat = if t < 104.0 {
            2.0
        } else if t < 106.0 {
            2.35
        } else if t < 126.0 {
            3.0
        } else {
            2.0
        };
        Step { heat, ..Step::of(fire_beds()) }
    });
}

/// On fire in a small window (the thin ledge: the volcano scales with the sky, no pond) and a
/// portrait one.
#[test]
fn hd_fire_small_and_portrait() {
    at_rates("fire-small", 160, 14, 15.0, 12.0, &|t, _g| Step { heat: if t < 102.0 { 2.0 } else { 3.0 }, ..Step::of(fire_beds()) });
    at_rates("fire-portrait", 96, 44, 15.0, 12.0, &|t, _g| Step { heat: if t < 102.0 { 2.0 } else { 3.0 }, ..Step::of(fire_beds()) });
}

/// The fire layer: the volcano stands in the sky clear of the black sun, the cloud sea is lit
/// from below with glowing seams, and the island and the Guardian char.
#[test]
fn hd_the_fire_layer_has_its_volcano_sea_and_char() {
    for (cols, rows) in [(220, 26), (160, 14), (96, 44)] {
        let mut sc = Sc::new("fire-layer", cols, rows, 15.0, 16.0);
        sc.heat = 3.0;
        for i in 0..4 {
            sc.frame(&fire_beds(), 100.0 + i as f64 / 16.0);
        }
        let l = sc.hd.layer().expect("layer");
        let f = l.fire.as_ref().expect("the fire layer keeps its fire");
        let v = f.volc.as_ref().expect("a volcano");
        let hz = l.geo.horizon as f32;
        assert!(v.hgt >= 0.6 * hz, "{cols}x{rows}: a big volcano ({} of {hz})", v.hgt);
        if let Some((sx, sy)) = f.sun {
            // (the sun's disc is never part of the cone)
            let w = l.geo.w;
            let near = (-9..=9).flat_map(|dy| (-9..=9).map(move |dx| (dx, dy))).filter(|(dx, dy)| dx * dx + dy * dy <= 64);
            for (dx, dy) in near {
                let (x, y) = (sx.round() as i32 + dx, sy.round() as i32 + dy);
                if x >= 0 && y >= 0 && x < w {
                    assert_ne!(f.cls[(y * w + x) as usize], super::fire::C_VOLC, "{cols}x{rows}: the volcano covers the sun");
                }
            }
        }
        assert!(!f.seams.is_empty() && !f.cracks.is_empty(), "{cols}x{rows}: seams and cracks");
        // the cloud sea reaches the bottom of the window under the island (no empty band)
        let row = l.geo.h - 1;
        let sea = (0..l.geo.w).filter(|&x| f.cls[(row * l.geo.w + x) as usize] == super::fire::C_SEA).count();
        assert!(sea > 0 || l.geo.small, "{cols}x{rows}: the sea under the island");
    }
}

/// The lava jump: finished runs walking out to play cross the pond while it's lava. They leap
/// it (in the air, never touching it; nothing of them over it on the ground), at most a pixel
/// a frame, at any frame rate.
#[test]
fn hd_lava_jumpers_leap_the_lake_never_touch_it() {
    for (cols, rows) in [(200, 24), (150, 30)] {
        for fps in [16.0, 60.0] {
            let mut sc = Sc::new(&format!("lava-{cols}x{rows}"), cols, rows, 15.0, fps);
            sc.heat = 3.0;
            sc.play(100.0, 46.0, &|t, _g| {
                let r = |k: &'static str, at: f64| if t >= at { (k, Done, 1.0) } else { (k, Run, 0.6) };
                Step {
                    heat: 3.0,
                    ..Step::of(beds(&[
                        ("demo-lab", vec![r("w1", 101.0), r("w2", 102.0), r("w3", 103.0), r("w4", 104.0)]),
                        ("web-app", vec![r("v1", 101.5), r("v2", 102.5), r("v3", 103.5)]),
                    ]))
                }
            });
            sc.check();
            let pond = sc.hd.layer().and_then(|l| l.geo.spots.pond);
            if pond.is_some() {
                assert!(sc.leapt > 0, "{} @{fps}fps: nobody leapt the lake (the test proves nothing)", sc.name);
            }
            eprintln!("{} @{fps}: pond {pond:?}, {} frames in the air over the lava", sc.name, sc.leapt);
        }
    }
}

/// When the pond turns to lava its floater hops out to the bank, backs away from the heat and
/// fans itself there; when it cools it walks back and hops in.
#[test]
fn hd_the_floater_hops_out_of_the_lava() {
    let mut sc = Sc::new("floater", 220, 26, 15.0, 16.0);
    sc.heat = 2.0;
    let mut on_bank = false;
    let mut back_in = false;
    let n = (32.0 * 16.0) as usize;
    for i in 0..n {
        let t = 100.0 + i as f64 / 16.0;
        let target = if (104.0..118.0).contains(&t) { 3.0 } else { 2.0 };
        sc.heat += (target - sc.heat) * (1.0 - (-1.0f32 / 8.0).exp());
        // (one finished run per bed: no tower on the bank, one floats in the pond)
        let b = beds(&[
            ("demo-lab", vec![("d1", Done, 1.0), ("p1", Run, 0.02), ("r1", Run, 0.2), ("r2", Run, 0.45)]),
            ("web-app", vec![("d2", Done, 1.0), ("r3", Run, 0.7), ("s1", Stall, 0.4)]),
        ]);
        sc.frame(&b, t);
        let Some((x0, x1)) = sc.hd.layer().and_then(|l| l.geo.spots.pond) else { return };
        let probe = sc.hd.play.probe.borrow().clone();
        let stand = x0 as f32 - 48.0;
        if (114.0..118.0).contains(&t) {
            // on the bank, 46 px back from it, fanning
            on_bank |= probe.iter().any(|p| !p.0.contains(':') && (p.1 - stand).abs() < 1.5);
        }
        if t > 131.0 {
            back_in |= probe.iter().any(|p| !p.0.contains(':') && p.1 > x0 as f32 + 8.0 && p.1 < x1 as f32 - 8.0);
        }
    }
    sc.check();
    assert!(on_bank, "the floater fans itself on the bank");
    assert!(back_in, "and is back in the water once it cools");
}

/// The thermometer's stages in both gardens: cool and warm plain; sweaty a hairline crack; on
/// fire (from 2.5) the cap off, the crack down the tube and a flame on its top.
#[test]
fn the_thermometer_cracks_spurts_and_catches_fire() {
    use super::px::{Light, Paint, hx};
    let bright = |c: Rgb| c[0] > 230.0 && c[1] > 150.0 && c[2] < 130.0;
    // HD
    let draw = |heat: f32| {
        let mut cv = Canvas::new(40, 50);
        cv.px.fill([200.0, 200.0, 210.0]);
        let l = Light::new(super::rig::rig(15.0, heat, false), 40.0, 30.0);
        super::sprites::thermo(&mut cv, &l, 12.0, 12.0, [0.2, 0.55, 0.85, 0.99][heat as usize], heat, 0.3, true);
        cv
    };
    let flame = |cv: &Canvas| (0..12).flat_map(|y| (8..24).map(move |x| (x, y))).any(|(x, y)| bright(Paint::read(cv, x, y)));
    let white = |c: Rgb| c[0] > 225.0 && c[1] > 225.0 && c[2] > 225.0;
    let crack = |cv: &Canvas| white(Paint::read(cv, 17, 13)) || white(Paint::read(cv, 17, 14));
    let (c0, c2, c3) = (draw(0.0), draw(2.0), draw(3.0));
    assert!(!flame(&c0) && !flame(&c2) && flame(&c3), "HD: the flame only on fire");
    assert!(!crack(&c0) && crack(&c2), "HD: the hairline crack from sweaty");
    let cap = |cv: &Canvas| Paint::read(cv, 15, 12);
    assert!(lum(cap(&c0)) < 0.2 && lum(cap(&c3)) > 0.2, "HD: the cap blows off on fire");
    // the standard garden
    let std = |heat: f32| {
        let mut cv = Canvas::new(20, 24);
        cv.px.fill([200.0, 200.0, 210.0]);
        let md = crate::ui::tree::Mood { night: false, dusk: false, hot: heat > 2.5, sweaty: false };
        crate::ui::sky::thermo(&mut cv, 10.0, 8.0, [0.2, 0.55, 0.85, 0.99][heat as usize], heat, md, 0.3, false, true);
        cv
    };
    let sflame = |cv: &Canvas| (0..8).flat_map(|y| (6..15).map(move |x| (x, y))).any(|(x, y)| bright(cv.px[(y * 20 + x) as usize]));
    let scrack = |cv: &Canvas| [(11, 9), (10, 10)].iter().any(|&(x, y)| white(cv.px[(y * 20 + x) as usize]));
    let (s0, s2, s3) = (std(0.0), std(2.0), std(3.0));
    assert!(!sflame(&s0) && !sflame(&s2) && sflame(&s3), "standard: the flame only on fire");
    assert!(!scrack(&s0) && scrack(&s2), "standard: the hairline crack from sweaty");
    let _ = hx(0);
    fn lum(c: Rgb) -> f32 {
        (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]) / 255.0
    }
}

/// `FIRE_OUT=dir cargo test --release hd_fire_renders -- --ignored`: frames of the garden on
/// fire for review (PPM, 16 fps): `full/{hd,std}` (220x26 on fire; the standard garden at 2x),
/// `ramp/{hd,std}` (sweaty, the pond simmering at 2.35 from 3 s, on fire from 5 s), `small`,
/// `portrait`, `jump` (finished runs crossing the lava lake), `dive` (the dive tower, no fire).
#[test]
#[ignore]
fn hd_fire_renders() {
    let Ok(out) = std::env::var("FIRE_OUT") else { return };
    let write = |dir: &str, n: usize, cv: &Canvas| {
        std::fs::create_dir_all(dir).unwrap();
        let mut b = format!("P6\n{} {}\n255\n", cv.w, cv.h).into_bytes();
        b.extend(cv.px.iter().flat_map(|p| p.map(|v| v.clamp(0.0, 255.0) as u8)));
        std::fs::write(format!("{dir}/f{n:04}.ppm"), b).unwrap();
    };
    // the standard garden at kitty density, drawn as the app draws it, shown at 2x
    struct Std {
        g: Garden,
        cv: Canvas,
    }
    impl Std {
        fn new(cols: i32, rows: i32) -> Std {
            let mut g = Garden::new();
            g.tree_data = crate::ui::tree::TreeData::mock(0.4, 0.0);
            let mut cv = Canvas::new(cols * 2, rows * 4);
            (cv.pxc, cv.pyr, cv.density) = (2, 4, 1);
            Std { g, cv }
        }
        fn frame(&mut self, b: &[Bed], t: f64, heat: f32, cpu: f32) -> Canvas {
            let lw = self.cv.w;
            let si = SceneIn {
                t,
                hour: 15.0,
                heat,
                change_t: -9.0,
                mem: 0.5,
                disk: 0.4,
                disk_low: 0.0,
                cpu,
                beds: b,
                weeds: [0.0; 3],
                right_x: lw - if lw < 150 { 26 } else { 36 },
                compact: lw < 150,
                fade: 1.0,
                season: Season::Summer,
            };
            self.g.draw(&mut self.cv, &si);
            let mut o = Canvas::new(self.cv.w * 2, self.cv.h * 2);
            for y in 0..o.h {
                for x in 0..o.w {
                    o.px[(y * o.w + x) as usize] = self.cv.px[((y / 2) * self.cv.w + x / 2) as usize];
                }
            }
            o
        }
    }
    let cpu_of = |heat: f32| {
        let t = [0.2, 0.55, 0.85, 0.99];
        let i = (heat.floor() as usize).min(2);
        t[i] + (t[i + 1] - t[i]) * (heat - i as f32).clamp(0.0, 1.0)
    };
    let run = |case: &str, cols: i32, rows: i32, secs: f64, rec: f64, heat0: f32, target: &dyn Fn(f64) -> f32, b: &dyn Fn(f64) -> Vec<Bed>, std_too: bool| {
        let mut sc = Sc::new(case, cols, rows, 15.0, 16.0);
        let mut sd = Std::new(cols, rows);
        sc.heat = heat0;
        let mut f = 0;
        for i in 0..(secs * 16.0) as usize {
            let tt = i as f64 / 16.0;
            let t = 100.0 + tt;
            sc.heat += (target(tt) - sc.heat) * (1.0 - (-1.0f32 / 8.0).exp());
            let beds = b(t);
            sc.frame(&beds, t);
            // (when someone is in the air: a diver turned, a jumper over the lava)
            let air = sc.hd.play.lava_probe.borrow().iter().any(|p| p.1) || sc.hd.play.probe.borrow().iter().any(|p| p.0.starts_with("turn:"));
            if air && i % 4 == 0 {
                eprintln!("{case}: in the air at {tt:.2} s (frame {})", f);
            }
            if tt + 1e-9 >= rec {
                write(&format!("{out}/{case}/hd"), f, &sc.cv);
                if std_too {
                    let s = sd.frame(&beds, t, sc.heat, cpu_of(sc.heat));
                    write(&format!("{out}/{case}/std"), f, &s);
                }
                f += 1;
            }
        }
    };
    let fb = |_t: f64| fire_beds();
    run("full", 220, 26, 30.0, 29.0, 3.0, &|_| 3.0, &fb, true);
    run(
        "ramp",
        220,
        26,
        16.0,
        1.0,
        2.0,
        &|t| {
            if t < 3.0 {
                2.0
            } else if t < 5.0 {
                2.35
            } else {
                3.0
            }
        },
        &fb,
        true,
    );
    run("small", 160, 14, 6.0, 5.0, 3.0, &|_| 3.0, &fb, true);
    run("portrait", 96, 44, 6.0, 5.0, 3.0, &|_| 3.0, &fb, true);
    let walkers = |t: f64| {
        let r = |k: &'static str, at: f64| if t >= at { (k, Done, 1.0) } else { (k, Run, 0.6) };
        beds(&[
            ("demo-lab", vec![r("w1", 101.0), r("w2", 102.0), r("w3", 103.0), r("w4", 104.0)]),
            ("web-app", vec![r("v1", 101.5), r("v2", 102.5), r("v3", 103.5)]),
        ])
    };
    run("jump", 220, 26, 46.0, 0.0, 3.0, &|_| 3.0, &walkers, false);
    // (four finished: the newest swings, three stack on the pond's bank and the top one dives)
    let divers = |_t: f64| beds(&[("demo-lab", vec![("a1", Done, 1.0), ("a2", Done, 1.0), ("a3", Done, 1.0), ("a4", Done, 1.0), ("a5", Run, 0.5)])]);
    let dive_at: f64 = std::env::var("DIVE_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(100.0);
    run("dive", 220, 26, (dive_at + 8.0).min(100.0), dive_at, 1.0, &|_| 1.0, &divers, false);
    // the thermometer at each strain level (both gardens), and the sea under the island calm
    for h in 0..4 {
        run(&format!("thermo{h}"), 110, 22, 3.0, 2.9, h as f32, &move |_| h as f32, &fb, true);
    }
    run("under", 220, 26, 2.0, 1.9, 0.0, &|_| 0.0, &fb, false);
    for case in ["jump", "dive"] {
        let mut sc = Sc::new(case, 220, 26, 15.0, 16.0);
        sc.frame(&if case == "jump" { walkers(100.0) } else { divers(100.0) }, 100.0);
        eprintln!("{case}: pond {:?}, dive spot {:?}", sc.hd.layer().and_then(|l| l.geo.spots.pond), sc.hd.layer().and_then(|l| l.geo.spots.dive));
    }
}

// ---------------------------------------------------------------- the standard look's actors
/// Every actor the standard look used to lend the Sky Garden: the Lantern over a stalled run and
/// over a bed that waits, a call bee waiting with its lantern and one whose turn it is, and
/// working bees at each kind of work (with a sister bee out), at `hour`.
fn ld_actors_scene(name: &str, hour: f64, fps: f32) -> (Sc, Vec<Bed>, Vec<crate::tokens::SessTok>) {
    use crate::tokens::{AgentState, state::Activity};
    let mut sc = Sc::new(name, 220, 30, hour, fps);
    sc.heat = 0.6;
    let mut b = beds(&[
        ("alpha", vec![("a1", St::Done, 1.0), ("a2", St::Run, 0.5), ("a3", St::Stall, 0.4)]),
        ("beta", vec![("b1", St::Run, 0.7), ("b2", St::Done, 1.0)]),
        ("gamma", vec![("c1", St::Run, 0.3), ("c2", St::Run, 0.8)]),
    ]);
    b[0].calls = vec![crate::ui::bees::Call { state: AgentState::Waiting, since: 0.0, left: None, sid: "w1".into() }];
    b[1].calls = vec![crate::ui::bees::Call { state: AgentState::YourTurn, since: 0.0, left: None, sid: "y1".into() }];
    for bd in &mut b {
        (bd.bees_fly, bd.bees_rest) = (3, 2);
    }
    let a3 = b[0].sprouts[2].x as f32;
    sc.g.lanterns = vec![
        crate::ui::lantern::Lantern { id: "stall".into(), x: a3 + 5.0, top: 20, side_x: a3 + 11.0, side_h: 7, alert: false, spot_until: 0.0 },
        crate::ui::lantern::Lantern {
            id: "wait".into(),
            x: b[2].x0 as f32 + 2.0,
            top: 15,
            side_x: b[2].x0 as f32 + 2.0,
            side_h: 12,
            alert: true,
            spot_until: 0.0,
        },
    ];
    let s = |id: &str, project: &str, state: AgentState, activity: Activity| crate::tokens::SessTok {
        id: id.into(),
        project: project.into(),
        agent: "claude".into(),
        rate: 0.6,
        state,
        state_since: 0.0,
        activity,
        act_since: 0.0,
        ..Default::default()
    };
    let sess = vec![
        s("r1", "alpha", AgentState::Working, Activity::Reading),
        s("w2", "alpha", AgentState::Working, Activity::Writing),
        s("w1", "alpha", AgentState::Waiting, Activity::Reading),
        s("n1", "beta", AgentState::Working, Activity::Running),
        s("y1", "beta", AgentState::YourTurn, Activity::Thinking),
        s("k1", "beta", AgentState::Working, Activity::Thinking),
        s("e1", "gamma", AgentState::Working, Activity::Web),
        s("d1", "gamma", AgentState::Working, Activity::Delegating),
    ];
    (sc, b, sess)
}

/// `LD_OUT=dir cargo test --release hd_ld_actors_renders -- --ignored`: frames of the actors
/// scene by night and by day (PPM), for before / after crops.
#[test]
#[ignore]
fn hd_ld_actors_renders() {
    let Ok(out) = std::env::var("LD_OUT") else { return };
    for (case, hour) in [("night", 23.0), ("day", 13.0)] {
        let (mut sc, b, sess) = ld_actors_scene(case, hour, 16.0);
        let dir = format!("{out}/{case}");
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..(14.0 * 16.0) as usize {
            let t = i as f64 / 16.0;
            if i % 16 == 0 {
                sc.g.trails.update(&sess, 1000.0 + t, t);
            }
            sc.frame(&b, t);
            if i >= 8 * 16 && i % 4 == 0 {
                let mut o = format!("P6\n{} {}\n255\n", sc.cv.w, sc.cv.h).into_bytes();
                o.extend(sc.cv.px.iter().flat_map(|p| p.map(|v| v.clamp(0.0, 255.0) as u8)));
                std::fs::write(format!("{dir}/f{i:04}.ppm"), o).unwrap();
            }
        }
    }
}

/// The standard look's actors are drawn the HD way: while the Sky Garden collects them, not one
/// standard-look pixel is painted (a 1× sprite shown at 2×), by night and by day, at 16 and 30
/// fps; the HD bees and lanterns move at most 1 HD px a frame and nothing pops, through a call
/// bee flying back, a session going idle (its bee flies home) and a lantern fading out.
#[test]
fn hd_borrowed_actors_are_hd() {
    use crate::tokens::AgentState;
    for (case, hour) in [("ld_night", 23.0), ("ld_day", 13.0)] {
        for fps in [16.0, 24.0, 30.0] {
            let (mut sc, mut b, mut sess) = ld_actors_scene(case, hour, fps);
            let (mut bees, mut lanterns) = (0, 0);
            // each session's bee is one bee, whatever it's doing: r1 works, then flies home; w1
            // waits with its lantern, then goes back to work
            let bee_of = |sid: &str| format!("bee:ld{}", crate::ui::motion::key(&[sid.as_bytes(), b"bee"]));
            let (r1, w1) = (bee_of("r1"), bee_of("w1"));
            let mut fades: std::collections::HashMap<String, f32> = Default::default();
            for i in 0..(18.0 * fps) as usize {
                let t = i as f64 / fps as f64;
                if t >= 9.0 && b[0].calls[0].left.is_none() {
                    // the waiting session goes back to work: its call bee flies back
                    b[0].calls[0].left = Some(t);
                    sess.iter_mut().find(|s| s.id == "w1").unwrap().state = AgentState::Working;
                }
                if t >= 11.0 {
                    // a session ends: its bee flies home; the stalled run's lantern fades out
                    sess.retain(|s| s.id != "r1");
                    sc.g.lanterns.retain(|l| l.id != "stall");
                }
                if i.is_multiple_of(fps as usize) {
                    sc.g.trails.update(&sess, 1000.0 + t, t);
                }
                sc.frame(&b, t);
                let p = sc.hd.play.probe.borrow();
                if (4.0..12.0).contains(&t) {
                    assert!(p.iter().any(|q| q.0 == r1), "{case} @{fps}fps t={t:.2}: r1's bee is on show (working, then flying home)");
                }
                if (4.0..14.0).contains(&t) {
                    assert!(p.iter().any(|q| q.0 == w1), "{case} @{fps}fps t={t:.2}: w1's bee is on show (waiting, then working)");
                }
                // nothing appears or goes in one frame: each fades in and out over 0.4 s
                let now: std::collections::HashMap<String, f32> = sc.hd.cast_fades().into_iter().collect();
                for (k, f) in &now {
                    let was = fades.get(k).copied().unwrap_or(0.0);
                    assert!((f - was).abs() <= 0.3, "{case} @{fps}fps t={t:.2}: {k} faded {was:.2} -> {f:.2} in a frame");
                }
                for (k, was) in &fades {
                    assert!(now.contains_key(k) || *was <= 0.3, "{case} @{fps}fps t={t:.2}: {k} went at {was:.2}");
                }
                fades = now;
                bees += p.iter().filter(|q| q.0.starts_with("bee:ld")).count();
                lanterns += p.iter().filter(|q| q.0.starts_with("lantern:")).count();
            }
            assert_eq!(sc.hd.ld_px, 0, "{case} @{fps}fps: standard-look pixels painted at density 2");
            assert!(bees > 0 && lanterns > 0, "{case} @{fps}fps: the HD bees ({bees}) and lanterns ({lanterns}) were drawn");
            sc.check();
        }
    }
}

/// Shrinking (or growing) the window while the garden is on fire, with the layer built in
/// slices as the app builds it (`sync` off): the new size's layer is built at once and nothing
/// is ever drawn from a layer of another size (it used to index past the new canvas), and the
/// sprouts are on show in every frame after the resize.
#[test]
fn hd_resize_on_fire_builds_the_new_layer_at_once() {
    for (to_c, to_r) in [(120, 30), (200, 30), (240, 50)] {
        let mut sc = Sc::new("resize_fire", 200, 40, 15.0, 16.0);
        sc.heat = 3.0;
        let b = beds(&[("alpha", vec![("a1", St::Run, 0.6), ("a2", St::Done, 1.0)]), ("beta", vec![("b1", St::Run, 0.4)])]);
        for i in 0..(8.0 * 16.0) as usize {
            sc.frame(&b, i as f64 / 16.0);
        }
        assert!(sc.hd.play.lava_now(), "the fire is in before the resize");
        sc.hd.sync = false;
        sc.resize(to_c, to_r);
        for i in 0..32 {
            sc.frame(&b, 8.0 + i as f64 / 16.0);
            let p = sc.hd.play.probe.borrow();
            assert!(p.iter().any(|q| q.0 == "a1"), "{to_c}x{to_r}: the sprouts are on show {i} frames after the resize");
            let l = sc.hd.layer().expect("a layer");
            assert_eq!((l.img.w, l.img.h), (sc.cv.w, sc.cv.h), "{to_c}x{to_r}: the layer is the canvas's size");
        }
    }
}

/// A run that comes up out of the soil while the garden is on fire grows its head fire with it
/// (it used to show full-size flames over a body still under the soil).
#[test]
fn hd_a_new_run_on_fire_grows_its_fire() {
    let mut sc = Sc::new("fire_born", 200, 40, 15.0, 16.0);
    sc.heat = 3.0;
    let old = beds(&[("alpha", vec![("a1", St::Run, 0.6)])]);
    for i in 0..(8.0 * 16.0) as usize {
        sc.frame(&old, i as f64 / 16.0);
    }
    let new = beds(&[("alpha", vec![("a1", St::Run, 0.6), ("a2", St::Run, 0.6)])]);
    let full = 'f: {
        let mut hs = vec![];
        for i in 0..40 {
            sc.frame(&new, 8.0 + i as f64 / 16.0);
            let h = sc.hd.play.fire_h.borrow().iter().find(|f| f.0 == "a2").map(|f| f.1).unwrap_or(0.0);
            hs.push(h);
        }
        break 'f hs;
    };
    let top = full.iter().cloned().fold(0.0, f32::max);
    assert!(top > 6.0, "its fire comes in: {full:?}");
    assert!(full[0] <= 0.25 * top, "it starts small: {full:?}");
    for w in full.windows(2) {
        assert!(w[1] - w[0] <= 0.25 * top, "it grows, not jumps: {full:?}");
    }
}

/// The nightcap: a run waking up (or finishing straight from a nap) still wears it on its first
/// frame (it lifts off from there), and a run dozing off has none on its first frame (it
/// settles on), keeping its hat or bow until the cap covers it.
#[test]
fn hd_the_nightcap_never_blinks() {
    use super::sprites::{Pose, Run, State, sprout_spr};
    let l = super::px::Light::new(super::rig::day(), 400.0, 80.0);
    let cap_px = |state: State, pose: &Pose| {
        let run = Run { id: "lr0-s1", stage: 3, state, heat: 0 };
        let (s, _, _) = sprout_spr(&l, 100.0, 80.0, &run, pose, None);
        s.px.values().filter(|c| (c[2] - c[0]) > 60.0).count()
    };
    let napping = cap_px(State::Stall, &Pose::default());
    assert!(napping > 20, "a napping run wears its cap ({napping} px)");
    let waking = cap_px(State::Run, &Pose { capped: true, cap: 1.0, ..Pose::default() });
    assert!(waking + 4 >= napping, "the first frame of waking still wears it ({waking} of {napping} px)");
    let blooming = cap_px(State::Done, &Pose { capped: true, cap: 1.0, ..Pose::default() });
    assert!(blooming + 4 >= napping, "the first frame of finishing from a nap still wears it ({blooming} of {napping} px)");
    let dozing = cap_px(State::Stall, &Pose { cap: 0.0, ..Pose::default() });
    let half = cap_px(State::Stall, &Pose { cap: 0.5, ..Pose::default() });
    assert!(dozing < half && half < napping, "dozing off it settles on ({dozing}, {half}, {napping} px)");
    // a run with a hat or bow keeps it on the first frame of dozing off
    let id = ["lr0-s1", "build-18", "lr6-s2", "e2e-5", "lr3-s1", "docs-2", "api-11", "x", "a1", "b2", "c3", "d4"]
        .into_iter()
        .find(|id| matches!(super::sprites::look_of(id).extra, super::sprites::Extra::Acorn | super::sprites::Extra::Bow))
        .expect("an id with a hat or bow");
    let px_of = |state: State, pose: &Pose| {
        let run = Run { id, stage: 3, state, heat: 0 };
        sprout_spr(&l, 100.0, 80.0, &run, pose, None).0.px.len()
    };
    let running = px_of(State::Run, &Pose::default());
    let dozing_px = px_of(State::Stall, &Pose { cap: 0.0, ..Pose::default() });
    assert!(dozing_px + 6 >= running, "its hat or bow stays on as it dozes off ({dozing_px} of {running} px)");
}

/// A run that finishes while the garden is on fire lets its head fire die down (it used to
/// blink out in one frame as the flower came).
#[test]
fn hd_a_run_finishing_on_fire_lets_its_fire_die_down() {
    let mut sc = Sc::new("fire_done", 200, 40, 15.0, 16.0);
    sc.heat = 3.0;
    let run = beds(&[("alpha", vec![("a1", St::Run, 0.6), ("a2", St::Run, 0.9)])]);
    for i in 0..(8.0 * 16.0) as usize {
        sc.frame(&run, i as f64 / 16.0);
    }
    let h_of = |sc: &Sc| sc.hd.play.fire_h.borrow().iter().find(|f| f.0 == "a2").map(|f| f.1).unwrap_or(0.0);
    let before = h_of(&sc);
    assert!(before > 6.0, "it burns before it finishes ({before})");
    let done = beds(&[("alpha", vec![("a1", St::Run, 0.6), ("a2", St::Done, 1.0)])]);
    let mut hs = vec![before];
    for i in 0..16 {
        sc.frame(&done, 8.0 + i as f64 / 16.0);
        hs.push(h_of(&sc));
    }
    for w in hs.windows(2) {
        assert!(w[0] - w[1] <= 0.3 * before, "it dies down, not out: {hs:?}");
    }
    assert_eq!(*hs.last().unwrap(), 0.0, "and is out by then: {hs:?}");
}

/// On fire, a run keeps its head fire through a change of pose: dropping back to a seedling
/// (the demo starting over with the same runs) or waking from a nap (it used to blink out).
#[test]
fn hd_a_run_keeps_its_fire_through_a_change_of_pose() {
    for (name, before, after) in [("seedling", (St::Run, 0.6), (St::Run, 0.01)), ("waking", (St::Stall, 0.6), (St::Run, 0.62))] {
        // (the run's other states keep theirs too: see `hd_a_cleared_run_on_fire_takes_its_fire_down`)
        let mut sc = Sc::new("fire_pose", 200, 40, 15.0, 16.0);
        sc.heat = 3.0;
        let b0 = beds(&[("alpha", vec![("a1", St::Run, 0.6), ("a2", before.0, before.1)])]);
        for i in 0..(8.0 * 16.0) as usize {
            sc.frame(&b0, i as f64 / 16.0);
        }
        let b1 = beds(&[("alpha", vec![("a1", St::Run, 0.6), ("a2", after.0, after.1)])]);
        for i in 0..24 {
            sc.frame(&b1, 8.0 + i as f64 / 16.0);
            let h = sc.hd.play.fire_h.borrow().iter().find(|f| f.0 == "a2").map(|f| f.1).unwrap_or(0.0);
            assert!(h > 3.0, "{name}: a2 still burns {i} frames after ({h})");
        }
    }
}

/// On fire, a running run that's cleared sinks into the soil with its head fire dying down as it
/// goes (the demo's loop clears its runs on fire: their fires went out in one frame).
#[test]
fn hd_a_cleared_run_on_fire_takes_its_fire_down() {
    let mut sc = Sc::new("fire_sink", 200, 40, 15.0, 16.0);
    sc.heat = 3.0;
    let b0 = beds(&[("alpha", vec![("a1", St::Run, 0.6), ("a2", St::Run, 0.6)])]);
    for i in 0..(8.0 * 16.0) as usize {
        sc.frame(&b0, i as f64 / 16.0);
    }
    let h_of = |sc: &Sc| sc.hd.play.fire_h.borrow().iter().find(|f| f.0 == "a2").map(|f| f.1).unwrap_or(0.0);
    let before = h_of(&sc);
    assert!(before > 6.0, "it burns ({before})");
    let b1 = beds(&[("alpha", vec![("a1", St::Run, 0.6)])]);
    let mut hs = vec![before];
    for i in 0..24 {
        sc.frame(&b1, 8.0 + i as f64 / 16.0);
        hs.push(h_of(&sc));
    }
    for w in hs.windows(2) {
        assert!(w[0] - w[1] <= 0.3 * before, "it dies down as it sinks, not out: {hs:?}");
    }
    assert_eq!(*hs.last().unwrap(), 0.0, "and is gone with it: {hs:?}");
}

/// A napper that wakes and finishes a moment later (or straight away) takes its nightcap off
/// over 1.2 s whatever it does next (it vanished as the flower came).
#[test]
fn hd_a_napper_that_finishes_takes_its_cap_off() {
    for wake_frames in [0usize, 1, 3] {
        let mut sc = Sc::new("cap_done", 200, 40, 13.0, 16.0);
        let nap = beds(&[("alpha", vec![("a1", St::Run, 0.6), ("a2", St::Stall, 0.6)])]);
        for i in 0..(6.0 * 16.0) as usize {
            sc.frame(&nap, i as f64 / 16.0);
        }
        let cap_of = |sc: &Sc| sc.hd.play.caps.borrow().iter().find(|c| c.0 == "a2").map(|c| c.1).unwrap_or(0.0);
        let mut cs = vec![cap_of(&sc)];
        assert!(cs[0] > 0.9, "it naps in its cap ({})", cs[0]);
        let run = beds(&[("alpha", vec![("a1", St::Run, 0.6), ("a2", St::Run, 0.99)])]);
        let done = beds(&[("alpha", vec![("a1", St::Run, 0.6), ("a2", St::Done, 1.0)])]);
        for i in 0..30 {
            sc.frame(if i < wake_frames { &run } else { &done }, 6.0 + i as f64 / 16.0);
            cs.push(cap_of(&sc));
        }
        for w in cs.windows(2) {
            assert!(w[0] - w[1] <= 0.3, "awake for {wake_frames} frames: its cap comes off, not in a frame: {cs:?}");
        }
        assert_eq!(*cs.last().unwrap(), 0.0, "and is off by then: {cs:?}");
    }
}

/// A season turns: one new layer that fades in, the old season's flecks out before the new ones
/// come, and the fire takes what is left. Calm mode has no flecks at all.
#[test]
fn hd_year() {
    use crate::ui::extras::year::Dress;
    let turn = |t: f64, g: &mut Garden| {
        g.extras.on.year = true;
        g.extras.year.wear(Dress { season: if t < 103.0 { Season::Summer } else { Season::Autumn }, step: 3 });
        Step { heat: if t < 107.0 { 1.0 } else { 3.0 }, ..Step::of(beds(&[("demo-lab", vec![("a1", Run, 0.5), ("a2", Stall, 0.4)])])) }
    };
    at_rates("year", 200, 24, 15.0, 11.0, &turn);
    at_rates("year_small", 120, 15, 23.0, 6.0, &turn);

    let mut sc = Sc::new("year_builds", 160, 24, 15.0, 16.0);
    sc.play(100.0, 2.0, &turn);
    let builds = || super::scene::PROF.with(|p| p.borrow_mut().drain(..).map(|e| e.0).filter(|k| k.starts_with("rebuild")).collect::<Vec<_>>());
    builds();
    sc.play(102.0, 2.5, &turn);
    assert_eq!(builds(), ["rebuild: year"], "one new layer for the turn");

    // calm: the same picture as with the air left out, wherever the shared clock stands
    let flecks = |calm: bool| {
        let run = |on: bool| {
            let mut sc = Sc::new("year_calm", 160, 24, 15.0, 16.0);
            sc.play(98.0, 3.0, &|t, g| Step { calm: calm && t >= 99.0, ..turn(t, g) });
            sc.g.extras.on.year = on;
            sc.frame(&turn(101.0, &mut Garden::new()).beds, 101.0);
            sc.cv.px
        };
        run(true).iter().zip(&run(false)).filter(|(a, b)| a != b).count()
    };
    assert!(flecks(false) > 0, "seeds in the air");
    assert_eq!(flecks(true), 0, "none in calm");
}

/// Litter in the Sky Garden, on an empty canvas: more with each step, never on a bed, in the pond
/// or, in autumn, near the crown; and no snow in the fire.
#[test]
fn hd_litter_lies_on_the_grass() {
    use super::px::Light;
    use crate::ui::extras::year::{Dress, litter_hd};
    let mut sc = Sc::new("year_litter", 200, 24, 11.0, 16.0);
    sc.frame(&beds(&[("demo-lab", vec![("a1", Run, 0.5)])]), 100.0);
    let g = &sc.hd.layer().unwrap().geo;
    let l = Light::new(super::rig::rig(11.0, 1.0, false), g.w as f32, g.horizon as f32);
    let pond = g.spots.pond.expect("a pond at this size");
    for season in [Season::Spring, Season::Summer, Season::Autumn, Season::Winter] {
        let laid = |step: u8, ld: i32, low: bool| -> Vec<i32> {
            let mut cv = Canvas::new(g.w, g.h);
            cv.px.fill([-1.0; 3]);
            litter_hd(&mut cv, &l, g, Dress { season, step }, ld, low);
            (0..cv.px.len()).filter(|&i| cv.px[i] != [-1.0; 3]).map(|i| i as i32 % g.w).collect()
        };
        let (few, full) = (laid(0, 1, false), laid(3, 1, false));
        assert!(!few.is_empty() && full.len() > 2 * few.len(), "{season:?}: {} px, then {}", few.len(), full.len());
        let b = &g.beds[0];
        assert!(!full.iter().any(|x| (b.x0 - 4..=b.x1 + 4).contains(x)), "{season:?}: on the bed");
        assert!(!full.iter().any(|x| (pond.0 - 4..=pond.1 + 4).contains(x)), "{season:?}: in the pond");
        let clear = |v: &[i32]| v.iter().all(|&x| (x as f32) < g.cx0 - 32.0);
        assert_eq!(clear(&full), season == Season::Autumn, "{season:?}: near the crown");
        assert!(clear(&laid(3, 1, true)), "{season:?}: near the crown of a full disk");
        assert_eq!(laid(3, 3, false).is_empty(), season == Season::Winter, "{season:?} on fire");
    }
}

/// The far islets wear the season, and blossom is pale by day, not slate; no fleck in the Works,
/// the past, on a postcard or in the fire.
#[test]
fn hd_the_islets_and_the_air_wear_the_season() {
    use crate::ui::extras::year::Dress;
    let shot = |season: Season, step: u8, flies: bool, hot: bool, set: &dyn Fn(&mut Garden)| {
        let mut sc = Sc::new("year_islets", 160, 24, 11.0, 16.0);
        sc.g.extras.year.wear(Dress { season, step });
        sc.g.extras.on.year = flies;
        sc.heat = if hot { 3.0 } else { 1.0 };
        set(&mut sc.g);
        sc.frame(&[], 101.0);
        let gy = sc.hd.layer().unwrap().geo.gy;
        sc.cv.px[..((gy - 24) * sc.cv.w) as usize].to_vec()
    };
    let far = |season, step| shot(season, step, false, false, &|_| ());
    let summer = far(Season::Summer, 3);
    for season in [Season::Spring, Season::Autumn, Season::Winter] {
        let (few, full) = (far(season, 0), far(season, 3));
        let new: Vec<Rgb> = full.iter().zip(&summer).filter(|(a, b)| a != b).map(|(a, _)| *a).collect();
        assert!(new.len() > 200, "{season:?}: {} px of islet", new.len());
        assert!(few.iter().zip(&full).any(|(a, b)| a != b), "{season:?}: no tree turns");
        if season == Season::Spring {
            let mean = new.iter().map(|c| c[0] * 0.3 + c[1] * 0.55 + c[2] * 0.15).sum::<f32>() / new.len() as f32;
            assert!(mean > 160.0, "slate grey blossom, luma {mean:.0}");
        }
    }
    let seen = |hot: bool, set: &dyn Fn(&mut Garden)| {
        let at = |on| shot(Season::Autumn, 3, on, hot, set);
        at(true).iter().zip(&at(false)).filter(|(a, b)| a != b).count()
    };
    assert!(seen(false, &|_| ()) > 0, "leaves in the air");
    assert_eq!(seen(true, &|_| ()), 0, "leaves in the fire");
    assert_eq!(seen(false, &|g| g.extras.gate.works = true), 0, "in the Works");
    assert_eq!(seen(false, &|g| g.extras.gate.still = true), 0, "on a postcard");
    assert_eq!(seen(false, &|g| g.extras.gate.past = Some(1.79e9)), 0, "in the past");
}

/// In a dressed winter the grass over the roots is frosted like the rest of the lawn.
#[test]
fn hd_no_summer_grass_in_the_snow() {
    use crate::ui::extras::year::Dress;
    let green = |season: Season| {
        let mut sc = Sc::new("year_foot", 160, 24, 11.0, 16.0);
        sc.g.extras.year.wear(Dress { season, step: 3 });
        sc.frame(&[], 101.0);
        let g = &sc.hd.layer().unwrap().geo;
        let (tx, w) = (g.tx as i32, sc.cv.w);
        let at = (g.gy - 14..g.gy).flat_map(|y| (tx - 50..tx + 50).filter(move |x| (0..w).contains(x)).map(move |x| (y * w + x) as usize));
        at.filter(|&i| sc.cv.px[i][1] > sc.cv.px[i][0] + 45.0 && sc.cv.px[i][1] > sc.cv.px[i][2] + 45.0).count()
    };
    let (summer, winter) = (green(Season::Summer), green(Season::Winter));
    assert!(summer > 30 && winter == 0, "{summer} px of green in summer, {winter} in winter");
}

/// The heirloom border: a plant opens in every strain and in calm, on the big island and the small.
#[test]
fn hd_border() {
    let script = |t: f64, g: &mut Garden| {
        g.extras.on.border = true;
        g.extras.border.settle(if (101.0..107.5).contains(&t) { 150 } else { 149 }, t, t, true);
        Step {
            heat: if t < 104.0 {
                0.0
            } else if t < 106.0 {
                2.0
            } else {
                3.0
            },
            calm: (108.6..109.4).contains(&t),
            ..Step::of(beds(&[("demo-lab", vec![("a1", Run, 0.5), ("a2", Stall, 0.4)])]))
        }
    };
    at_rates("border", 200, 24, 15.0, 10.0, &script);
    at_rates("border_small", 80, 15, 23.0, 10.0, &script);
    // its cost: a bounded number of pixels, and colours worked out once for a light that holds
    let mut sc = Sc::new("border_cost", 200, 24, 15.0, 16.0);
    let b = beds(&[("demo-lab", vec![("a1", Run, 0.5)])]);
    sc.g.extras.on.border = true;
    sc.g.extras.border.settle(300, 0.0, 0.0, false);
    sc.frame(&b, 10.0);
    let luts = sc.g.extras.border.luts;
    for i in 1..=100 {
        sc.frame(&b, 10.0 + i as f64 / 16.0);
        let n = sc.g.extras.border.touched;
        assert!((600..=1900).contains(&n), "{n} px written");
    }
    assert!(sc.g.extras.border.luts <= luts + 1);
}

/// In HD too a first count that comes late fades in, and the colours follow the light.
#[test]
fn hd_border_comes_late_and_follows_the_light() {
    let b = beds(&[("demo-lab", vec![("a1", Run, 0.5)])]);
    let mk = |on: bool| {
        let mut s = Sc::new("border_late", 120, 24, 15.0, 24.0);
        s.g.extras.on.border = on;
        s
    };
    let (mut s, mut base) = (mk(true), mk(false));
    let mut v = vec![];
    for k in 0..48 {
        let t = 10.0 + k as f64 / 24.0;
        if k == 12 {
            s.g.extras.border.settle(150, t, t, true);
        }
        s.frame(&b, t);
        base.frame(&b, t);
        v.push(s.cv.px.iter().zip(&base.cv.px).map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs()).sum::<f32>()).sum::<f32>());
    }
    let full = v[47];
    assert!(v[..12].iter().all(|i| *i == 0.0) && full > 1000.0);
    assert!(v.windows(2).all(|p| p[1] - p[0] < 0.2 * full), "it came in one go: {v:?}");
    let mut lum = vec![];
    for (i, (hour, heat)) in [(15.0, 0.0), (23.0, 0.0), (23.0, 3.0), (15.0, 0.0)].into_iter().enumerate() {
        let mut new = mk(true);
        new.g.extras.border.settle(150, 0.0, 0.0, false);
        for g in [&mut s, &mut new] {
            (g.hour, g.heat) = (hour, heat);
            g.frame(&b, 20.0 + 10.0 * i as f64);
        }
        for role in *b"mVpW" {
            assert_eq!(s.g.extras.border.tone(role), new.g.extras.border.tone(role), "at {hour} h, strain {heat}");
        }
        lum.push(s.g.extras.border.tone(b'W').iter().sum::<f32>());
    }
    assert!(lum[1] < 0.9 * lum[0] && lum[2] < 0.6 * lum[1] && lum[3] == lum[0], "day, night, fire, day: {lum:?}");
}

/// Queue rain in HD: it gathers at 101 s, gets stronger, the garden catches fire under it (the
/// drops turn to steam), it clears at 112 s. Its drops aren't probed: any pop is the rain's.
#[test]
fn hd_rain() {
    use crate::ui::extras::rain::tests::tick;
    for ((cols, rows), fps) in [((160, 18), 16.0), ((160, 18), 30.0), ((120, 15), 24.0), ((120, 15), 60.0), ((120, 12), 24.0)] {
        let mut sc = Sc::new("rain", cols, rows, 22.0, fps);
        sc.play(100.0, 16.0, &|t, g| {
            g.extras.on.rain = true;
            let q = if (101.0..112.0).contains(&t) { if t < 104.0 { 1.4 } else { 2.6 } } else { 0.3 };
            g.extras.rain.feed(&tick(t, q, 0.9));
            // (it is drawn: `span` is known only once it has a place)
            if (102.0..112.0).contains(&t) {
                assert!(g.extras.rain.span().is_some(), "no rain at {t}");
            }
            Step { heat: if t < 106.0 { 1.0 } else { 3.0 }, ..Step::of(beds(&[("demo-lab", vec![("a1", Run, 0.5), ("a2", Stall, 0.4)])])) }
        });
        // (one row of a 2-px drop over a thin bright line of lava is no pop; two rows are)
        sc.pop_list.retain(|p| p.1 > 2);
        sc.check();
    }
}

/// Both visitors' passes in HD, at four frame rates, by day and night, small and large.
#[test]
fn hd_visitors() {
    use crate::ui::extras::visitors::Guest;
    for (cols, rows, hour, who) in
        [(200, 24, 13.0, Guest::Whale), (200, 24, 23.0, Guest::Tortoise), (120, 15, 13.0, Guest::Tortoise), (120, 15, 23.0, Guest::Whale)]
    {
        at_rates("visitors", cols, rows, hour, 13.0, &|t, g| {
            g.extras.on.visitors = true;
            if (101.0..102.0).contains(&t) {
                g.extras.visitors.act(who, 101.0);
            }
            Step { heat: 0.0, ..Step::of(beds(&[("demo-lab", vec![("a1", Run, 0.5), ("a2", Stall, 0.4)])])) }
        });
    }
}

/// In HD a visitor changes nothing outside its own box, nothing pops inside it, and it leaves the
/// garden as it was; the past, a postcard, the Works and calm have none.
#[test]
fn hd_visitors_against_a_garden_without() {
    use crate::ui::extras::visitors::Guest;
    let b = beds(&[("demo-lab", vec![("a1", Run, 0.5)])]);
    let lum = |c: Rgb| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    for (cols, rows, hour) in [(160, 18, 13.0), (160, 18, 22.0), (240, 30, 22.0)] {
        for who in [Guest::Whale, Guest::Tortoise] {
            let mk = |on: bool| {
                let mut s = Sc::new("twin", cols, rows, hour, 16.0);
                s.g.extras.on.visitors = on;
                s.heat = 0.0;
                s
            };
            let (mut s, mut twin) = (mk(true), mk(false));
            let what = format!("{who:?} {cols}x{rows} {hour} h");
            let (mut last, mut shown): (Option<(Canvas, Canvas)>, _) = (None, 0);
            for k in 0..13 * 16 {
                let t = 100.0 + k as f64 / 16.0;
                if k == 8 {
                    s.g.extras.visitors.act(who, t);
                }
                s.frame(&b, t);
                twin.frame(&b, t);
                let at = s.g.extras.visitors.at;
                let bx = at.map(|(x, y)| boxes(&[("visitor".into(), x, y)])[0]);
                let mut n = 0;
                for y in 0..s.cv.h {
                    for x in 0..s.cv.w {
                        if d(s.cv.get(x, y), twin.cv.get(x, y)) > 0.0 {
                            n += 1;
                            assert!(bx.is_some_and(|q| q.0 <= x && x <= q.2 && q.1 <= y && y <= q.3), "{what}: ({x}, {y}) at {t}");
                        }
                    }
                }
                shown += (n > 300) as usize;
                assert!(s.g.extras.visitors.touched <= 6000, "{what}: {} px", s.g.extras.visitors.touched);
                if let Some((m, o)) = s.g.extras.visitors.skin {
                    assert!(lum(m) - lum(o) >= 14.0, "{what}: {m:?} on {o:?}");
                }
                if let Some((a, ta)) = &last {
                    // (only what the visitor drew, where the garden itself held still; a cluster of
                    // two, as everywhere)
                    let still = |p: &(i32, i32)| d(ta.get(p.0, p.1), twin.cv.get(p.0, p.1)) <= T_HARD;
                    let mut new = orphans(a, &s.cv);
                    new.retain(|p| d(s.cv.get(p.0, p.1), twin.cv.get(p.0, p.1)) > T_HARD && still(p));
                    let mut gone = orphans(&s.cv, a);
                    gone.retain(|p| d(a.get(p.0, p.1), ta.get(p.0, p.1)) > T_HARD && still(p));
                    for v in [new, gone] {
                        let pair = |p: &&(i32, i32)| v.iter().any(|q| q != *p && (q.0 - p.0).abs() <= 1 && (q.1 - p.1).abs() <= 1);
                        assert_eq!(v.iter().find(pair), None, "{what} pops at {t}: {v:?}");
                    }
                }
                let copy = |c: &Canvas| Canvas { px: c.px.clone(), overlays: vec![], mask: vec![], ..Canvas::new(c.w, c.h) };
                last = Some((copy(&s.cv), copy(&twin.cv)));
            }
            assert!(shown > 9 * 16, "{what}: on show in {shown} frames");
            assert_eq!(s.g.extras.visitors.touched, 0);
        }
    }
    type Set = fn(&mut Sc);
    let off: [Set; 4] = [|s| s.g.extras.gate.past = Some(1.0), |s| s.g.extras.gate.still = true, |s| s.g.extras.gate.works = true, |s| s.calm = true];
    for set in off {
        let mut s = Sc::new("off", 160, 18, 13.0, 16.0);
        s.g.extras.on.visitors = true;
        s.frame(&b, 100.0);
        s.g.extras.visitors.act(Guest::Whale, 100.0);
        s.frame(&b, 103.9);
        assert!(s.g.extras.visitors.touched > 0);
        set(&mut s);
        s.frame(&b, 104.0);
        assert_eq!(s.g.extras.visitors.touched, 0);
    }
}
