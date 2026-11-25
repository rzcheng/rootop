//! motion: continuity tests on the real scene. A "pop" is a cluster of pixels that appears (or
//! vanishes) between two frames with nothing alike within 2 px in the other frame: smooth
//! motion moves at most a pixel or two a frame and a fade changes colour a little at a time,
//! so neither is one (the same rule as tools/popscan.py, which checks recordings).
use super::*;
use crate::ui::motion;

const T_HARD: f32 = 70.0;
/// (a little wider than popscan.py's 45: a half-transparent outline over a background that
/// moves under it, e.g. a sprout gliding behind a sinking one, shifts by ~50)
const T_ALIKE: f32 = 56.0;
const R: i32 = 2;

fn d(a: Rgb, b: Rgb) -> f32 {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).max((a[2] - b[2]).abs())
}

/// Pixels of `b` that changed hard and have nothing alike within `R` px in `a`.
fn orphans(a: &Canvas, b: &Canvas) -> Vec<(i32, i32)> {
    let mut out = vec![];
    for y in 0..b.h {
        for x in 0..b.w {
            let c = b.get(x, y);
            if d(c, a.get(x, y)) <= T_HARD {
                continue;
            }
            let alike = (-R..=R).any(|dy| {
                (-R..=R).any(|dx| {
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

/// Clusters (8-connected) of at least 2 px among pixels that appeared or vanished.
pub fn pops(a: &Canvas, b: &Canvas) -> Vec<(usize, (i32, i32))> {
    clusters([orphans(a, b), orphans(b, a)], b.h)
}

/// The pops of one actor: pixels it drew (they differ from `ta` / `tb`, the same frames without
/// it) that appeared or vanished with nothing alike within 2 px, where the garden itself held
/// still. Background it covers or uncovers as it moves is not its pop, nor is a bee crossing it.
fn actor_pops(a: &Canvas, b: &Canvas, ta: &Canvas, tb: &Canvas) -> Vec<(usize, (i32, i32))> {
    let still = |x: i32, y: i32| (-1..=1).all(|dy| (-1..=1).all(|dx| d(ta.get(x + dx, y + dy), tb.get(x + dx, y + dy)) <= T_HARD));
    let mut appear = orphans(a, b);
    appear.retain(|&(x, y)| d(b.get(x, y), tb.get(x, y)) > T_HARD && still(x, y));
    let mut vanish = orphans(b, a);
    vanish.retain(|&(x, y)| d(a.get(x, y), ta.get(x, y)) > T_HARD && still(x, y));
    clusters([appear, vanish], b.h)
}

fn clusters(sets: [Vec<(i32, i32)>; 2], h: i32) -> Vec<(usize, (i32, i32))> {
    let mut res = vec![];
    for mut s in sets {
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
            // (through the soil line is the way sprouts leave and arrive: sinking into it, or
            // rising out of it, is the exit and the entrance, not a pop)
            let gy = crate::ui::land::layout(1000, h, false, 1).gy;
            let soil = (gy - 2..=gy).contains(&p.1);
            if n >= 2 && !soil {
                res.push((n, p));
            }
        }
    }
    res
}

fn sprout(key: &str, x: i32) -> Sprout {
    Sprout { key: key.into(), x, i: x as f32 * 0.37, st: St::Run, frac: 0.5, lbfgs: false, health: Default::default() }
}

fn bed(name: &str, x0: i32, x1: i32, sprouts: Vec<Sprout>, fly: u32, rest: u32) -> Bed {
    Bed { name: name.into(), x0, x1, sprouts, bees_fly: fly, bees_rest: rest, idle: false, hidden: 0, lift: 0, calls: vec![] }
}

struct Scene {
    g: Garden,
    cv: Canvas,
    prev: Option<Canvas>,
    hour: f64,
    /// names its frames in MOTION_DUMP
    tag: String,
}

impl Scene {
    fn new(w: i32) -> Self {
        let mut g = Garden::new();
        g.tree_data = super::super::tree::TreeData::mock(0.4, 0.0);
        Scene { g, cv: Canvas::new(w, 52), prev: None, hour: 13.0, tag: String::new() }
    }
    fn sized(w: i32, h: i32, hour: f64) -> Self {
        Scene { cv: Canvas::new(w, h), hour, ..Scene::new(w) }
    }
    /// Draw one frame; returns the pops against the previous frame (same size only).
    fn frame(&mut self, beds: &[Bed], t: f64, heat: f32) -> Vec<(usize, (i32, i32))> {
        let si = SceneIn {
            t,
            hour: self.hour,
            heat,
            change_t: -9.0,
            mem: 0.0,
            disk: 0.4,
            disk_low: 0.0,
            cpu: 0.5,
            beds,
            weeds: [0.0; 3],
            right_x: self.cv.w - 36,
            compact: false,
            fade: 1.0,
            season: Default::default(),
        };
        self.g.draw(&mut self.cv, &si);
        dump(&self.cv, &format!("{}{}-{:.4}", std::thread::current().name().unwrap_or("x").rsplit("::").next().unwrap_or("x"), self.tag, t));
        let p = match &self.prev {
            Some(a) if a.w == self.cv.w && a.h == self.cv.h => pops(a, &self.cv),
            _ => vec![],
        };
        let mut c = Canvas::new(self.cv.w, self.cv.h);
        c.px.copy_from_slice(&self.cv.px);
        self.prev = Some(c);
        p
    }
}

/// Debug: MOTION_DUMP=dir writes each frame as a PPM.
fn dump(cv: &Canvas, name: &str) {
    if let Ok(dir) = std::env::var("MOTION_DUMP") {
        let mut b = format!("P6 {} {} 255\n", cv.w, cv.h).into_bytes();
        for p in &cv.px {
            b.extend([p[0].clamp(0.0, 255.0) as u8, p[1].clamp(0.0, 255.0) as u8, p[2].clamp(0.0, 255.0) as u8]);
        }
        let _ = std::fs::write(format!("{dir}/{name}.ppm"), b);
    }
}

fn assert_smooth(what: &str, t: f64, p: &[(usize, (i32, i32))]) {
    assert!(p.is_empty(), "{what}: pops at t={t:.3}: {p:?}");
}

#[test]
fn bees_come_and_go_and_change_loops_without_a_pop() {
    let mut s = Scene::new(170);
    let dt = 1.0 / 16.0;
    let mut t = 10.0;
    let mut heat = 1.0f32;
    while t < 17.0 {
        let u = t - 10.0;
        // a session leaves at 1 s, the strain eases 1 → 2 at 2.5 s (the loops change at 1.5),
        // a resting bee arrives at 4.5 s
        let fly = if u < 1.0 { 2 } else { 1 };
        let rest = if u < 4.5 { 1 } else { 2 };
        if u > 2.5 {
            heat += (2.0 - heat) * (1.0 - (-(dt as f32) / 0.65).exp());
        }
        let beds = [bed("demo-lab", 4, 70, vec![], fly, rest)];
        let p = s.frame(&beds, t, heat);
        assert_smooth("bees", t, &p);
        t += dt;
    }
}

#[test]
fn sprouts_leave_by_sinking_and_relayouts_glide_or_burrow() {
    let mut s = Scene::new(170);
    let dt = 1.0 / 16.0;
    let mut t = 10.0;
    while t < 16.0 {
        let u = t - 10.0;
        let sprouts = if u < 1.0 {
            vec![sprout("a", 8), sprout("b", 23), sprout("c", 38)]
        } else if u < 3.0 {
            // b's run is gone; c re-lays out next to a (15 px: a glide)
            vec![sprout("a", 8), sprout("c", 23)]
        } else {
            // a new run at the front: everyone moves 45 px (a burrow), and it pops in
            vec![sprout("n", 8), sprout("a", 53), sprout("c", 68)]
        };
        let beds = [bed("demo-lab", 4, 90, sprouts, 0, 0)];
        let p = s.frame(&beds, t, 1.0);
        assert_smooth("sprouts", t, &p);
        // the app's rate: burst frames while something is moving fast, else ambient
        t += if s.g.busy(t) { 1.0 / 30.0 } else { dt };
    }
}

#[test]
fn the_seedwyrm_cut_by_a_storm_fades_and_its_act_ends_softly() {
    // cut by a storm mid-flight
    let mut s = Scene::new(170);
    let dt = 1.0 / 30.0;
    let beds = [bed("demo-lab", 4, 90, vec![sprout("a", 8), sprout("b", 23)], 0, 0)];
    let mut t = 10.0;
    s.frame(&beds, t, 1.0);
    s.g.ev_tree(Kind::Wyrm, t, Some(28.0));
    while t < 10.0 + 2.2 {
        t += dt;
        s.frame(&beds, t, 1.0);
    }
    s.g.ev_tree(Kind::StormMem, t, None);
    let end = t + 1.2;
    while t < end {
        t += dt;
        let p = s.frame(&beds, t, 1.0);
        assert_smooth("wyrm cut", t, &p);
    }
    // a whole flight: its seed lands, glows and fades before the act ends
    let mut s = Scene::new(170);
    let mut t = 10.0;
    s.frame(&beds, t, 1.0);
    s.g.ev_tree(Kind::Wyrm, t, Some(28.0));
    while t < 10.0 + 40.0 {
        t += dt;
        let p = s.frame(&beds, t, 1.0);
        let playing = !s.g.choreo.active(t).0.is_empty();
        let was = !s.g.choreo.active(t - dt).0.is_empty();
        if was && !playing {
            assert_smooth("wyrm end", t, &p);
        }
    }
}

/// Every look, a whole flight at the app's 16 fps, frame by frame: out of the crown, wings,
/// ribbons and tails, the face, the seed's fall and landing, and out over the left edge. By day,
/// at night in the hellscape, and in a short garden (the 6-px form in front of the sprouts).
#[test]
fn every_seedwyrm_look_flies_a_whole_flight_without_a_pop() {
    let beds = [bed("demo-lab", 4, 90, vec![sprout("a", 8), sprout("b", 23)], 0, 0)];
    for (w, h, hour, heat) in [
        (170, 52, 13.0, 1.0),
        (170, 52, 23.0, 1.0),
        (170, 52, 23.0, 3.0),
        (120, 26, 13.0, 1.0),
        (120, 26, 23.0, 3.0),
        (240, 70, 19.0, 2.0),
        (80, 40, 23.0, 1.0),
    ] {
        for look in 0..crate::ui::sky::N_LOOKS as u32 {
            let mut s = Scene::sized(w, h, hour);
            s.tag = format!("-l{look}-{w}x{h}-h{hour}");
            s.g.choreo.wyrm_n = look;
            // the same garden with the same flight, not drawn: only what the wyrm drew counts
            // (bees, the sprouts' flame hats and the crown's flicker on fire are the garden's)
            let mut base = Scene::sized(w, h, hour);
            let dt = 1.0 / 16.0;
            let mut t = 10.0;
            for _ in 0..8 {
                s.frame(&beds, t, heat); // settle (the bees, the eased heat)
                base.frame(&beds, t, heat);
                t += dt;
            }
            s.g.ev_tree(Kind::Wyrm, t, Some(28.0));
            base.g.ev_tree(Kind::Wyrm, t, Some(28.0));
            let (mut flew, mut px) = (0, None::<f32>);
            let copy = |c: &Canvas| {
                let mut k = Canvas::new(c.w, c.h);
                k.px.copy_from_slice(&c.px);
                k
            };
            let (mut wa, mut ta) = (copy(&s.cv), copy(&base.cv));
            loop {
                s.frame(&beds, t, heat);
                crate::ui::sky::GHOST.with(|g| g.set(true));
                base.frame(&beds, t, heat);
                crate::ui::sky::GHOST.with(|g| g.set(false));
                let mut p = actor_pops(&wa, &s.cv, &ta, &base.cv);
                (wa, ta) = (copy(&s.cv), copy(&base.cv));
                // (passing behind the thermometer's glass, the sun in a short garden, and out past
                // the left edge, is occlusion, not a pop: features slip behind an edge; nothing
                // else is excused)
                let small = s.g.tree.small();
                let (x0, y0, x1, y1) = Dock::bbox(s.g.dock.pos.0.round(), s.g.dock.pos.1.round(), small);
                // (and, in a short garden, behind the sun's disc)
                let (sx, sy) = (s.g.sunx, s.g.suny);
                let short = s.g.tree.short();
                let sun = |x: i32, y: i32| short && (x as f32 - sx).powi(2) + (y as f32 - sy).powi(2) <= 12.0f32.powi(2);
                p.retain(|&(_, (x, y))| !((x0 - 3.0..=x1 + 3.0).contains(&(x as f32)) && (y0 - 3.0..=y1 + 3.0).contains(&(y as f32))) && x > 2 && !sun(x, y));
                if std::env::var("WYRM_ALL").is_ok() {
                    if !p.is_empty() {
                        eprintln!("POP look {look} {w}x{h} h{hour} heat {heat} t={t:.4}: {p:?}");
                    }
                } else {
                    assert_smooth(&format!("look {look} {w}x{h} h{hour} heat {heat}"), t, &p);
                }
                match s.g.choreo.flight(t) {
                    Some((u, dur, _, _, _)) => {
                        flew += 1;
                        // under a pixel a frame along its path
                        let x = s.g.choreo.wyrm_dur.map(|_| u * dur).unwrap_or(0.0);
                        if let Some(l) = px {
                            assert!(x >= l, "time runs on");
                        }
                        px = Some(x);
                    }
                    None if flew > 0 => break,
                    None => {}
                }
                t += dt;
                assert!(t < 120.0, "the flight ends");
            }
            assert!(flew > 16 * 6, "look {look}: flew {flew} frames");
        }
    }
}

/// A resize mid-flight: the wyrm finishes its path in the new layout from where it was (mapped
/// by width, like every actor), without restarting, and its seed still lands on the bed.
#[test]
fn the_seedwyrm_keeps_flying_through_a_resize() {
    let beds = [bed("demo-lab", 4, 90, vec![sprout("a", 8), sprout("b", 23)], 0, 0)];
    let mut s = Scene::new(170);
    let dt = 1.0 / 16.0;
    let mut t = 10.0;
    s.frame(&beds, t, 1.0);
    s.g.ev_tree(Kind::Wyrm, t, Some(28.0));
    let mut last: Option<(f32, f32)> = None;
    for k in 0..(16 * 40) {
        if k == 16 * 4 {
            s.cv = Canvas::new(200, 52); // the window widens mid-flight
        }
        s.frame(&beds, t, 1.0);
        let Some((u, dur, ..)) = s.g.choreo.flight(t) else { break };
        let (x, _) = crate::ui::sky::AT.with(|a| a.get());
        if let Some((lu, lx)) = last {
            assert!(u > lu, "it never restarts");
            // mapped by width: at most the 30 px the window grew, once; else under 2 px a frame
            let step = (x - lx).abs();
            assert!(step < 2.0 || (k == 16 * 4 && step <= 31.0), "jumped {step} px at {t:.3} (u {u} of {dur} s)");
        }
        last = Some((u, x));
        t += dt;
    }
}

#[test]
fn tree_acts_start_and_end_without_a_pop() {
    // across the start (the frame before it plays vs its first frame) and the end (its last
    // frame vs the first one without it); mid-act motion is the act's own
    let beds = [bed("demo-lab", 4, 60, vec![sprout("a", 8)], 0, 0)];
    for k in [Kind::Milestone, Kind::BigFile, Kind::SwapOut, Kind::SwapIn, Kind::Pressure, Kind::Freed, Kind::StormMem, Kind::StormDisk] {
        // the data crosses on the tick that fires the act (as `tree::Feed` does)
        let mut s = Scene::new(170);
        s.g.tree_data.tok_m = 0.95;
        s.g.tree_data.big_fruit = 0;
        let dt = 1.0 / 30.0;
        let mut t = 10.0;
        s.frame(&beds, t, 1.0);
        if k == Kind::Milestone {
            s.g.tree_data.tok_m = 1.02;
        }
        if k == Kind::BigFile {
            s.g.tree_data.big_fruit = 1;
        }
        if k == Kind::Pressure {
            s.g.tree_data.pressure = 1;
        }
        s.g.ev_tree(k, t, None);
        let dur = k.spec().dur;
        let mut first = true;
        while t < 10.0 + dur + 0.3 {
            t += dt;
            let p = s.frame(&beds, t, 1.0);
            let playing = !s.g.choreo.active(t).0.is_empty();
            let was = !s.g.choreo.active(t - dt).0.is_empty();
            if (playing && first) || (was && !playing) {
                assert_smooth(&format!("{k:?} {}", if first { "start" } else { "end" }), t, &p);
            }
            first &= !playing;
        }
    }
}

#[test]
fn a_resize_keeps_every_actor_on_its_way() {
    let mut s = Scene::new(170);
    let dt = 1.0 / 16.0;
    let mut t = 10.0;
    let beds = |w: i32| [bed("demo-lab", 4, w / 2, vec![sprout("a", 8), sprout("b", 23)], 2, 1)];
    while t < 12.0 {
        s.frame(&beds(170), t, 1.0);
        t += dt;
    }
    let before: Vec<(u64, (f32, f32))> = s.g.bees.actors.iter().map(|a| (a.key, a.glide.last().unwrap())).collect();
    let dock = s.g.dock.pos;
    // 170 → 230 px wide: beds and bees' paths stretch with it
    s.cv.resize(230, 52);
    s.frame(&beds(230), t, 1.0);
    for (k, p) in before {
        let a = s.g.bees.actors.iter().find(|a| a.key == k).expect("the bee is still there");
        let q = a.glide.last().unwrap();
        let want = motion::Frame::new(170, 44).map(p, &motion::Frame::new(230, 44));
        assert!((q.0 - want.0).abs() <= 2.0 && (q.1 - want.1).abs() <= 2.0, "bee {k}: {p:?} → {q:?} (expected near {want:?})");
        assert!(a.presence() > 0.99, "no re-entrance after a resize");
    }
    // the thermometer keeps its place (spots are measured from the top-left)
    let d = s.g.dock.pos;
    assert!((d.0 - dock.0).abs() <= 1.0 && (d.1 - dock.1).abs() <= 1.0, "dock {dock:?} → {d:?}");
    // and nothing restarts: a few more frames are smooth
    for _ in 0..24 {
        t += dt;
        let p = s.frame(&beds(230), t, 1.0);
        assert_smooth("after resize", t, &p);
    }
}

/// A2 land: every resize (narrower, wider, taller as `g` expands the garden, portrait, and
/// back) lays the land out again for the new size at once: the soil, horizon and hills follow
/// `land::layout`, the knoll stays clear of the beds, every cache rebuilds in that same frame, and
/// nothing changes afterwards (the frames after it hold still apart from the garden's own motion).
#[test]
fn the_land_follows_every_resize_and_settles_at_once() {
    let mut s = Scene::new(170);
    let dt = 1.0 / 16.0;
    let mut t = 10.0;
    let sizes = [(170, 52), (120, 26), (240, 70), (240, 140), (170, 96), (160, 272), (80, 40), (170, 52)];
    for (w, h) in sizes {
        s.cv = Canvas::new(w, h);
        s.prev = None;
        let x1 = (w - 40).min(90);
        let beds = [bed("demo-lab", 4, x1, vec![sprout("a", 8)], 1, 1)];
        s.frame(&beds, t, 1.0);
        let land = crate::ui::land::layout(w, h, crate::ui::land::is_portrait(w, h, 1, 2), 1);
        assert_eq!((s.g.gy, s.g.land.horizon, s.g.land.hills.len()), (land.gy, land.horizon, land.hills.len()), "{w}x{h}: the land's layout");
        for x in 0..=x1 + 2 {
            assert_eq!(s.g.tree.surf(x as f32).round() as i32, land.gy, "{w}x{h}: the beds stay flat at x {x}");
        }
        for _ in 0..24 {
            t += dt;
            let mut p = s.frame(&beds, t, 1.0);
            // (slipping out past the canvas edge is occlusion, as in the Seedwyrm's test)
            p.retain(|&(_, (x, _))| x > 1 && x < w - 2);
            assert_smooth(&format!("{w}x{h} after the resize"), t, &p);
        }
    }
}

#[test]
fn a_cut_play_eases_to_its_end_and_reports_the_wyrm_fading() {
    let mut c = Choreo::new();
    c.trigger(Kind::Pressure, 0.0, None);
    let mut last = None;
    for f in 0..60 {
        let t = f as f64 / 30.0;
        if f == 18 {
            c.trigger(Kind::StormMem, t, None);
        }
        c.step(t);
        let (a, _) = c.active(t);
        if let Some(&(_, u, _)) = a.iter().find(|p| p.0 == Kind::Pressure) {
            if let Some(l) = last {
                assert!(u - l < 0.2 && u >= l, "u jumped {l} → {u} at {t}");
            }
            last = Some(u);
        }
    }
    // the cut Seedwyrm reports itself fading, never jumping
    let mut c = Choreo::new();
    c.trigger(Kind::Wyrm, 0.0, None);
    let mut lv = 1.0;
    for f in 0..90 {
        let t = f as f64 / 30.0;
        if f == 30 {
            c.trigger(Kind::StormMem, t, None);
        }
        c.step(t);
        let v = c.vis(Kind::Wyrm, t);
        assert!(lv - v < 0.2, "wyrm vis jumped {lv} → {v} at {t}");
        lv = v;
    }
}
