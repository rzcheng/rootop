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
    clusters([orphans(a, b), orphans(b, a)], b)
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
    clusters([appear, vanish], b)
}

fn clusters(sets: [Vec<(i32, i32)>; 2], cv: &Canvas) -> Vec<(usize, (i32, i32))> {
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
            // (the ground line of this canvas: portrait gardens have deeper soil)
            let portrait = crate::ui::land::is_portrait(cv.w, cv.h, cv.pxc, cv.pyr);
            let gy = crate::ui::land::layout(cv.w, cv.h, portrait, 1).gy;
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
            season: self.g.extras.year.season(Default::default()),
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

/// The pace is the same at any frame rate and data rate: a minute of the garden (sprouts,
/// working and resting bees, the Seedwyrm's flights and seeds) drawn at 8, 16, 30 and 60 fps,
/// and at 16 fps with the extra frames of an 8-Hz data tick between. Every half second the
/// Seedwyrm is where it is at 16 fps and its seed has fallen as far, and the whole garden looks
/// the same but for a wing pose or a pixel of rounding: nothing moves faster with more frames.
#[test]
fn the_garden_keeps_the_same_pace_at_any_frame_rate() {
    use crate::ui::sky::{AT, FALL};
    let beds = [
        bed("demo-lab", 4, 90, vec![sprout("a", 8), sprout("b", 23), sprout("c", 38), sprout("d", 53)], 2, 1),
        bed("web-app", 94, 140, vec![sprout("e", 98), sprout("f", 113)], 1, 2),
    ];
    // per half second: the frame, and the Seedwyrm's place and its seed's fall while it flies
    type Sample = (Vec<[f32; 3]>, Option<(f32, f32, f32)>);
    let run = |times: Vec<f64>| -> Vec<Sample> {
        let mut s = Scene::sized(240, 52, 13.0);
        let mut out = vec![];
        for t in times {
            // a Seedwyrm sets off every 16 s from 11 s, to the first bed (every frame grid here
            // lands on these times)
            if t >= 11.0 && ((t - 11.0) / 16.0).fract().abs() < 1e-9 && t < 60.0 {
                s.g.ev_tree(Kind::Wyrm, t, Some(28.0));
            }
            AT.with(|a| a.set((f32::NAN, f32::NAN)));
            s.frame(&beds, t, 1.0);
            let k = (t - 10.0) * 2.0;
            if (k - k.round()).abs() < 1e-6 {
                let (x, y) = AT.with(|a| a.get());
                let w = (!x.is_nan()).then(|| (x, y, FALL.with(|f| f.get())));
                out.push((s.cv.px.clone(), w));
            }
        }
        out
    };
    let grid = |fps: f64| -> Vec<f64> { (0..(60.0 * fps) as usize).map(|i| 10.0 + i as f64 / fps).collect() };
    let base = run(grid(16.0));
    let flying = base.iter().filter(|s| s.1.is_some()).count();
    assert!(flying >= 20, "the Seedwyrm flew ({flying} samples)");
    let mut hz8 = grid(16.0);
    hz8.extend((0..480).map(|i| 10.031 + i as f64 / 8.0));
    hz8.sort_by(f64::total_cmp);
    for (name, samples) in [("8 fps", run(grid(8.0))), ("30 fps", run(grid(30.0))), ("60 fps", run(grid(60.0))), ("16 fps + 8 Hz", run(hz8))] {
        assert_eq!(samples.len(), base.len(), "{name}");
        let mut worst = 0.0f32;
        for (i, (a, b)) in base.iter().zip(samples.iter()).enumerate() {
            let at = 10.0 + i as f64 / 2.0;
            match (a.1, b.1) {
                (Some(p), Some(q)) => {
                    assert!((p.0 - q.0).abs() <= 1.0 && (p.1 - q.1).abs() <= 1.0, "{name} t={at}: the Seedwyrm at {q:?}, at 16 fps {p:?}");
                    assert!((p.2 - q.2).abs() <= 0.05, "{name} t={at}: its seed has fallen {:.2}, at 16 fps {:.2}", q.2, p.2);
                }
                (None, None) => {}
                _ => panic!("{name} t={at}: the Seedwyrm flies at one frame rate and not the other"),
            }
            let n = a.0.iter().zip(b.0.iter()).filter(|(p, q)| (0..3).any(|c| (p[c] - q[c]).abs() > 24.0)).count();
            worst = worst.max(n as f32 / a.0.len() as f32);
        }
        eprintln!("{name:>14}: at worst {:.2}% of the garden differs from 16 fps at the same moment", worst * 100.0);
        assert!(worst <= 0.02, "{name}: {:.2}% of the garden differs from 16 fps at the same moment", worst * 100.0);
    }
}

// ------------------------------------------------------------------ the soil dive

fn done(key: &str, x: i32) -> Sprout {
    Sprout { st: St::Done, frac: 1.0, ..sprout(key, x) }
}

/// The dive's bed: two still running, three finished at the bed's right end, room past it.
fn dive_bed(x0: i32) -> Vec<Bed> {
    let s = |k: i32| x0 + 4 + 15 * k;
    vec![bed("demo-lab", x0, x0 + 72, vec![sprout("r1", s(0)), sprout("r2", s(1)), done("a", s(2)), done("b", s(3)), done("c", s(4))], 0, 0)]
}

/// Hidden from sight: upright and buried, or head first and in.
fn hidden(p: &dive::Pose) -> bool {
    (p.rot == 0 && p.fade == 0.0 && p.y >= 24.5) || (p.rot == 2 && p.y >= 10.5)
}

/// The dive's motion, frame by frame: no pops, and no actor steps more than a pixel since the
/// frame before (where it is in sight).
struct DiveCheck {
    last: Vec<(String, dive::Pose)>,
    /// the last frame, with the act and without it
    wa: Option<(Canvas, Canvas)>,
    played: bool,
    splashed: bool,
    turned: bool,
}

impl DiveCheck {
    fn new() -> Self {
        DiveCheck { last: vec![], wa: None, played: false, splashed: false, turned: false }
    }
    /// `base`: the same garden without the act (only what the act drew counts, as for the
    /// Seedwyrm); `check`: pops are checked on this frame.
    fn step(&mut self, s: &Scene, base: &Scene, beds: &[Bed], what: &str, t: f64, check: bool) {
        let copy = |c: &Canvas| {
            let mut k = Canvas::new(c.w, c.h);
            k.px.copy_from_slice(&c.px);
            k
        };
        let p = match &self.wa {
            Some((wa, ta)) if check && wa.w == s.cv.w && wa.h == s.cv.h && ta.w == base.cv.w => actor_pops(wa, &s.cv, ta, &base.cv),
            _ => vec![],
        };
        self.wa = Some((copy(&s.cv), copy(&base.cv)));
        let now = s.g.dive.poses(t);
        // (a finished sprout's cheer swaps its arms, a held pose, and its flower's sparkle
        // twinkles: neither is a pop. Where they are: by each sprout's sides and around its
        // flower, for the actors where they stand)
        let gy = s.g.ground_y();
        let mut at: Vec<(i32, i32)> = beds.iter().flat_map(|b| b.sprouts.iter().map(|sp| (sp.x, gy - 10))).collect();
        for (_, q) in now.iter().chain(self.last.iter()) {
            if q.rot == 0 && q.fade == 0.0 {
                at.push((q.x.round() as i32, gy + q.y.round() as i32 - 10));
            }
        }
        let own = |x: i32, y: i32| {
            at.iter().any(|&(bx, tt)| {
                ((tt..=tt + 8).contains(&y) && ((bx - 3..=bx).contains(&x) || (bx + 10..=bx + 13).contains(&x)))
                    || ((tt - 15..=tt - 4).contains(&y) && (bx..=bx + 10).contains(&x))
            })
        };
        let p: Vec<_> = p.iter().filter(|&&(n, (x, y))| !(n <= 4 && own(x, y))).cloned().collect();
        assert_smooth(what, t, &p);
        for (k, q) in &now {
            if let Some((_, l)) = self.last.iter().find(|(kk, _)| kk == k)
                && !hidden(l)
                && !hidden(q)
            {
                let (dx, dy) = ((q.x.round() - l.x.round()).abs(), (q.y.round() - l.y.round()).abs());
                assert!(dx <= 1.0 && dy <= 1.0, "{what}: {k} stepped ({dx}, {dy}) px at t={t:.3}: {l:?} → {q:?}");
            }
            self.turned |= q.rot > 0;
        }
        self.played |= !now.is_empty();
        self.splashed |= s.g.dive.splashed(t);
        self.last = now;
    }
}

/// A whole act, start to end, at 16 and 30 fps, in half blocks (1×2 px a cell) and graphics
/// (2×4), and in a portrait garden: they hop out, stack, the top one flips into the soil and
/// burrows home, the others hop home, and the garden ends exactly as it would have without it.
#[test]
fn the_soil_dive_plays_start_to_end_without_a_pop() {
    for (w, h, cell, fps, n) in
        [(170, 52, (1, 2), 16.0, 2), (170, 52, (1, 2), 30.0, 2), (240, 64, (2, 4), 16.0, 3), (240, 64, (2, 4), 30.0, 3), (120, 160, (2, 4), 16.0, 2)]
    {
        let what = format!("{w}x{h} {cell:?} {fps} fps");
        let beds = if w < 150 { vec![bed("demo-lab", 4, 44, vec![sprout("r1", 8), done("b", 21), done("c", 34)], 0, 0)] } else { dive_bed(20) };
        let mk = || {
            let mut s = Scene::sized(w, h, 13.0);
            (s.cv.pxc, s.cv.pyr) = cell;
            s.tag = format!("-{w}x{h}-{fps}");
            s
        };
        let (mut s, mut base) = (mk(), mk());
        base.g.no_dive = true;
        base.tag = format!("-base{}", base.tag);
        let dt = 1.0 / fps;
        let mut t = dive::next_window("demo-lab", 12.0) - 1.0;
        let mut chk = DiveCheck::new();
        let mut most = 0;
        let end = t + 60.0;
        // (what the act costs: the same frames with and without it)
        let (mut with, mut without, mut frames) = (0.0, 0.0, 0);
        while t < end {
            let k = std::time::Instant::now();
            s.frame(&beds, t, 1.0);
            let a = k.elapsed().as_secs_f64();
            let k = std::time::Instant::now();
            base.frame(&beds, t, 1.0);
            if s.g.dive.active() {
                (with, without, frames) = (with + a, without + k.elapsed().as_secs_f64(), frames + 1);
            }
            chk.step(&s, &base, &beds, &what, t, true);
            most = most.max(s.g.dive.poses(t).len());
            if chk.played && !s.g.dive.active() {
                break;
            }
            t += dt;
        }
        assert!(chk.played && chk.splashed && chk.turned, "{what}: the act played ({} {} {})", chk.played, chk.splashed, chk.turned);
        assert_eq!(most, n, "{what}: {n} in the stack");
        eprintln!(
            "{what}: {frames} frames of the act, {:+.1} µs a frame (frame and pop scan {:.0} µs)",
            (with - without) / frames as f64 * 1e6,
            without / frames as f64 * 1e6
        );
        assert!(!s.g.dive.active(), "{what}: the act ended by {t:.1}");
        // everyone is home: the garden is the one that never played (bar rounding)
        for _ in 0..4 {
            t += dt;
            s.frame(&beds, t, 1.0);
            base.frame(&beds, t, 1.0);
        }
        let diff = s.cv.px.iter().zip(base.cv.px.iter()).filter(|(a, b)| d(**a, **b) > 2.0).count();
        assert!(diff == 0, "{what}: {diff} px differ from the garden without the act");
    }
}

/// Cut mid-flip, mid-stack or mid-burrow (the diver's run stops being finished, a run leaves, the
/// bed is laid out again, a resize, night, calm): everyone eases home without a pop, the diver
/// in the air finishing its dive first.
#[test]
fn a_soil_dive_cut_short_ends_without_a_pop() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Cut {
        Unfinished,
        Gone,
        Relayout,
        Resize,
        Night,
        Calm,
    }
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum When {
        Flip,
        Stack,
        Burrow,
    }
    for cut in [Cut::Unfinished, Cut::Gone, Cut::Relayout, Cut::Resize, Cut::Night, Cut::Calm] {
        for when in [When::Flip, When::Stack, When::Burrow] {
            let what = format!("{cut:?} at the {when:?}");
            let mk = || {
                let mut s = Scene::sized(240, 64, 13.0);
                (s.cv.pxc, s.cv.pyr) = (2, 4);
                s
            };
            let (mut s, mut base) = (mk(), mk());
            s.tag = format!("-{cut:?}-{when:?}");
            base.tag = format!("-base-{cut:?}-{when:?}");
            base.g.no_dive = true;
            let dt = 1.0 / 16.0;
            let mut t = dive::next_window("demo-lab", 12.0) - 1.0;
            let mut beds = dive_bed(20);
            let mut chk = DiveCheck::new();
            let mut cut_at = None;
            let mut ticks = 0;
            while t < 200.0 {
                let poses = s.g.dive.poses(t);
                let now = match when {
                    When::Flip => poses.iter().any(|(_, p)| p.rot > 0 || p.fade > 0.0),
                    When::Stack => poses.iter().any(|(_, p)| p.y < -15.0),
                    When::Burrow => poses.iter().any(|(_, p)| p.rot == 0 && p.y > 14.5 && p.y < 16.5 && p.x < 100.0),
                };
                if cut_at.is_none() && now {
                    cut_at = Some(t);
                    match cut {
                        Cut::Unfinished => beds[0].sprouts[4].st = St::Run,
                        Cut::Gone => {
                            beds[0].sprouts.remove(3);
                        }
                        Cut::Relayout => {
                            // a new run at the front: everyone moves along one slot
                            let mut v = vec![sprout("n", 24)];
                            for (i, sp) in beds[0].sprouts.iter().enumerate() {
                                v.push(Sprout { x: 24 + 15 * (i as i32 + 1), ..sp.clone() });
                            }
                            beds[0].sprouts = v;
                            beds[0].x1 += 15;
                        }
                        Cut::Resize => {
                            for s in [&mut s, &mut base] {
                                s.cv = Canvas::new(280, 64);
                                (s.cv.pxc, s.cv.pyr) = (2, 4);
                            }
                        }
                        Cut::Night => (s.hour, base.hour) = (21.5, 21.5),
                        Cut::Calm => (s.g.calm, base.g.calm) = (true, true),
                    }
                }
                s.frame(&beds, t, 1.0);
                base.frame(&beds, t, 1.0);
                // (the frame the data changes: night falls on the sky at once in this harness, a
                // run turned back from finished changes its look at once, here as anywhere)
                let check = cut_at != Some(t);
                if cut == Cut::Calm && cut_at.is_some() {
                    // calm draws once a tick: nobody watched the change, so everyone is home
                    ticks += 1;
                    if ticks == 2 {
                        assert!(!s.g.dive.active(), "{what}: calm's next frame has them home");
                        chk.step(&s, &base, &beds, &what, t, false);
                        break;
                    }
                    chk.step(&s, &base, &beds, &what, t, check);
                    t += 1.0;
                    continue;
                }
                chk.step(&s, &base, &beds, &what, t, check);
                if cut_at.is_some() && !s.g.dive.active() {
                    break;
                }
                t += dt;
            }
            let c = cut_at.unwrap_or_else(|| panic!("{what}: the act got there"));
            assert!(!s.g.dive.active(), "{what}: the act ended (cut at {c:.1}, now {t:.1})");
            assert!(t - c < 30.0, "{what}: home within 30 s of the cut ({:.1})", t - c);
            // and the garden goes on without a pop
            (s.g.calm, base.g.calm) = (false, false);
            for _ in 0..16 {
                t += dt;
                s.frame(&beds, t, 1.0);
                base.frame(&beds, t, 1.0);
                chk.step(&s, &base, &beds, &format!("{what}, after"), t, true);
            }
        }
    }
}

/// No act at night, in calm, in Rewind, on fire, without room past the bed (the window's edge,
/// the next bed), with only one finished run, or in a garden too short for the stack.
#[test]
fn no_soil_dive_at_night_in_calm_or_without_room() {
    let two = |x1: i32| vec![bed("demo-lab", 4, x1, vec![sprout("r1", 8), done("a", 23), done("b", 38)], 0, 0)];
    let one = vec![bed("demo-lab", 4, 60, vec![sprout("r1", 8), sprout("r2", 23), done("a", 38)], 0, 0)];
    // (what, size, hour, heat, beds, 1: calm / 2: Rewind)
    type Case = (&'static str, i32, i32, f64, f32, Vec<Bed>, u8);
    let cases: Vec<Case> = vec![
        ("night", 170, 52, 23.0, 1.0, two(56), 0),
        ("calm", 170, 52, 13.0, 1.0, two(56), 1),
        ("rewind", 170, 52, 13.0, 1.0, two(56), 2),
        ("on fire", 170, 52, 13.0, 3.0, two(56), 0),
        ("no room", 170, 52, 13.0, 1.0, two(110), 0),
        ("next bed in the way", 170, 52, 13.0, 1.0, [two(56), vec![bed("web-app", 80, 110, vec![sprout("e", 84)], 0, 0)]].concat(), 0),
        ("one finished", 170, 52, 13.0, 1.0, one, 0),
        ("short garden", 170, 34, 13.0, 1.0, two(56), 0),
        ("thin ledge", 120, 26, 13.0, 1.0, two(40), 0),
    ];
    for (what, w, h, hour, heat, beds, flag) in cases {
        let mut s = Scene::sized(w, h, hour);
        s.g.calm = flag == 1;
        s.g.rewound = flag == 2;
        let mut t = dive::next_window("demo-lab", 12.0) - 1.0;
        let end = t + 8.0;
        while t < end {
            s.frame(&beds, t, heat);
            assert!(!s.g.dive.active(), "{what}: no act (t={t:.2})");
            t += 1.0 / 16.0;
        }
    }
    // (the same garden by day, with room, plays)
    let mut s = Scene::sized(170, 52, 13.0);
    let mut t = dive::next_window("demo-lab", 12.0) - 1.0;
    let mut played = false;
    while t < dive::next_window("demo-lab", 12.0) + 8.0 {
        s.frame(&two(56), t, 1.0);
        played |= s.g.dive.active();
        t += 1.0 / 16.0;
    }
    assert!(played, "by day with room it plays");
}

/// Resting bees share their posts' depth in the standard garden too: the beds' rails and posts
/// stand in front of the runs' feet and the bees are drawn after the runs, so none of a resting
/// bee is ever covered: its whole footprint shows whether or not runs stand beside its post.
#[test]
fn resting_bees_on_the_posts_are_never_covered_by_a_run() {
    let frame = |runs: bool, rest: u32| -> (Canvas, i32) {
        let sp = |v: Vec<Sprout>| if runs { v } else { vec![] };
        let beds = [
            bed("demo-lab", 4, 50, sp(vec![sprout("a", 8), sprout("b", 23), sprout("c", 38)]), 0, 0),
            bed("web-app", 54, 85, sp(vec![sprout("e", 58), sprout("f", 73)]), 0, rest),
        ];
        let mut s = Scene::sized(120, 40, 14.0);
        for i in 0..64 {
            s.frame(&beds, 10.0 + i as f64 / 16.0, 0.0);
        }
        let gy = s.g.ground_y();
        (Canvas { px: s.cv.px.clone(), overlays: vec![], mask: vec![], ..Canvas::new(s.cv.w, s.cv.h) }, gy)
    };
    // the spots resting bees take on the second bed: its left post, its right post
    for (x, rest) in [(55, 1), (81, 2)] {
        let footprint = |runs: bool| -> usize {
            let ((a, gy), (b, _)) = (frame(runs, rest), frame(runs, rest - 1));
            let mut n = 0;
            for yy in gy - 8..=gy {
                for xx in x - 4..=x + 4 {
                    let (p, q) = (a.get(xx, yy), b.get(xx, yy));
                    if (0..3).any(|k| (p[k] - q[k]).abs() > 6.0) {
                        n += 1;
                    }
                }
            }
            n
        };
        let (busy, clear) = (footprint(true), footprint(false));
        assert!(clear >= 3 && busy >= clear, "the bee resting at x={x} shows {busy} px beside the runs, {clear} px alone");
    }
}

/// Resting bees are alive in the standard garden too: by day a resting bee keeps changing,
/// the same at the same moment at 16 and 30 fps; in calm it holds still; at night it sleeps.
#[test]
fn resting_bees_are_alive() {
    let crops = |fps: f64, calm: bool, hour: f64| -> Vec<u64> {
        let beds = [
            bed("demo-lab", 4, 50, vec![sprout("a", 8), sprout("b", 23), sprout("c", 38)], 0, 0),
            bed("web-app", 54, 85, vec![sprout("e", 58), sprout("f", 73)], 0, 1),
        ];
        let mut s = Scene::sized(120, 40, hour);
        s.g.calm = calm;
        s.tag = format!("-{fps}-{calm}");
        let mut out = vec![];
        for i in 0..(14.0 * fps) as usize {
            let t = 10.0 + i as f64 / fps;
            s.frame(&beds, t, 0.0);
            let k = (t - 10.0) * 2.0;
            if (k - k.round()).abs() < 1e-6 && t > 12.0 {
                let gy = s.g.ground_y();
                let mut h: u64 = 1469598103934665603;
                // (the bee on the second bed's left post: its tail, body and wing, clear of the
                // run beside it)
                for yy in gy - 6..gy - 1 {
                    for xx in 52..57 {
                        for v in s.cv.get(xx, yy) {
                            h = (h ^ v.clamp(0.0, 255.0) as u64).wrapping_mul(1099511628211);
                        }
                    }
                }
                out.push(h);
            }
        }
        out
    };
    let (d16, d30) = (crops(16.0, false, 14.0), crops(30.0, false, 14.0));
    let distinct: std::collections::HashSet<u64> = d16.iter().copied().collect();
    assert!(distinct.len() >= 4, "a resting bee by day looks the same all the time ({} looks)", distinct.len());
    assert_eq!(d16, d30, "a resting bee's look follows the clock, not the frame rate");
    let calm: std::collections::HashSet<u64> = crops(16.0, true, 14.0).into_iter().collect();
    assert_eq!(calm.len(), 1, "in calm a resting bee holds still");
}

// ---------------------------------------------------------------- the turning year
use crate::ui::extras::year::Dress;
const SEASONS: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];

fn year_scene(w: i32, h: i32, cell: (i32, i32), hour: f64, dress: Option<Dress>) -> Scene {
    let mut s = Scene::sized(w, h, hour);
    (s.cv.pxc, s.cv.pyr) = cell;
    s.g.extras.on.year = dress.is_some();
    if let Some(d) = dress {
        s.g.extras.year.wear(d);
    }
    s
}

/// Petals, seeds, leaves and flakes fade in and out and never jump: against a twin with the same
/// ground whose air is empty.
#[test]
fn the_season_never_pops() {
    let copy = |c: &Canvas| Canvas { px: c.px.clone(), ..Canvas::new(c.w, c.h) };
    let beds = [bed("demo-lab", 4, 50, vec![sprout("a", 8)], 0, 0)];
    for (w, h, cell) in [(170, 52, (1, 2)), (320, 96, (2, 4))] {
        for hour in [13.0, 23.0] {
            for season in SEASONS {
                let d = Some(Dress { season, step: 3 });
                let (mut s, mut base) = (year_scene(w, h, cell, hour, d), year_scene(w, h, cell, hour, d));
                base.g.extras.on.year = false; // (dressed, but nothing flies)
                let mut last: Option<(Canvas, Canvas)> = None;
                let mut drew = 0;
                for k in 0..12 * 16 {
                    let t = 10.0 + k as f64 / 16.0;
                    s.frame(&beds, t, 1.0);
                    base.frame(&beds, t, 1.0);
                    drew += s.cv.px.iter().zip(&base.cv.px).filter(|(a, b)| d_any(**a, **b)).count();
                    if let Some((a, ta)) = &last {
                        assert_smooth(&format!("{season:?} {w}x{h} {hour}h"), t, &actor_pops(a, &s.cv, ta, &base.cv));
                    }
                    last = Some((copy(&s.cv), copy(&base.cv)));
                }
                assert!(drew > 0, "{season:?} {w}x{h} {hour}h: nothing flew");
            }
        }
    }
}
fn d_any(a: Rgb, b: Rgb) -> bool {
    d(a, b) > 2.0
}

/// The tree caches finished colours, its shadow over the grass among them: after a turn and a
/// repaint nothing of the old season is left in the picture.
#[test]
fn a_turned_tree_keeps_no_old_grass() {
    let beds = [bed("demo-lab", 4, 50, vec![], 0, 0)];
    for season in [Season::Autumn, Season::Winter] {
        let d = Dress { season, step: 3 };
        let mut s = year_scene(320, 96, (2, 4), 13.0, Some(Dress { season: Season::Summer, step: 3 }));
        for k in 0..32 {
            s.frame(&beds, 10.0 + k as f64 / 16.0, 1.0);
        }
        s.g.extras.year.wear(d);
        s.frame(&beds, 12.0, 1.0);
        let mut fresh = year_scene(320, 96, (2, 4), 13.0, Some(d));
        fresh.frame(&beds, 12.0, 1.0);
        for sc in [&mut s, &mut fresh] {
            sc.g.tree_data.mem += 0.2;
            // (long enough apart that every ease has snapped)
            sc.frame(&beds, 20.0, 1.0);
            sc.frame(&beds, 30.0, 1.0);
        }
        let n = s.cv.px.iter().zip(&fresh.cv.px).filter(|(a, b)| a != b).count();
        assert_eq!(n, 0, "{season:?}: {n} px of the old season");
    }
}

#[test]
fn the_ground_is_laid_again_only_when_the_year_or_a_bed_moves() {
    let mut s = year_scene(320, 96, (2, 4), 13.0, Some(Dress { season: Season::Autumn, step: 1 }));
    let mark = Some([1.0, 2.0, 3.0]);
    let mut t = 10.0;
    // (a mark left in the cache is gone once it is built again)
    let mut built = |s: &mut Scene, x1: i32| {
        if let Some(p) = s.g.bg.ground.first_mut() {
            *p = mark;
        }
        t += 0.05;
        s.frame(&[bed("demo-lab", 4, x1, vec![], 0, 0)], t, 1.0);
        s.g.bg.ground[0] != mark
    };
    assert!(built(&mut s, 50));
    assert!(!built(&mut s, 50), "nothing changed");
    s.g.extras.year.wear(Dress { season: Season::Autumn, step: 2 });
    assert!(built(&mut s, 50), "a new step");
    assert!(!built(&mut s, 50));
    assert!(built(&mut s, 60), "the bed grew over the litter");
    assert!(!built(&mut s, 60));
}

/// Calm, Rewind, the Works and a postcard: the same picture as with nothing in the air.
#[test]
fn nothing_flies_where_nothing_may_move() {
    let d = Some(Dress { season: Season::Autumn, step: 3 });
    for (w, h, cell) in [(170, 52, (1, 2)), (320, 96, (2, 4))] {
        for state in ["live", "calm", "past", "works", "postcard"] {
            let run = |on: bool| {
                let mut s = year_scene(w, h, cell, 13.0, d);
                let ex = &mut s.g.extras;
                ex.on.year = on;
                ex.gate.past = (state == "past").then_some(1.79e9);
                (ex.gate.works, ex.gate.still) = (state == "works", state == "postcard");
                s.g.calm = state == "calm";
                // (over a few seconds, wherever the leaves are)
                (0..24)
                    .flat_map(|k| {
                        s.frame(&[], 10.0 + k as f64 / 4.0, 1.0);
                        s.cv.px.clone()
                    })
                    .collect::<Vec<_>>()
            };
            let n = run(true).iter().zip(&run(false)).filter(|(a, b)| a != b).count();
            assert_eq!(n > 0, state == "live", "{state} {w}x{h}: {n} px");
        }
    }
}

/// Litter goes when the crossfade into the fire begins (heat 2.5), not a frame before it.
#[test]
fn litter_burns_with_the_crossfade_and_not_before() {
    let grass = |heat: f32, step: u8| {
        let mut s = year_scene(320, 96, (2, 4), 13.0, Some(Dress { season: Season::Winter, step }));
        s.g.calm = true;
        s.frame(&[], 10.0, heat);
        s.g.bg.ground.clone()
    };
    for (heat, lies) in [(2.4, true), (2.48, true), (2.5, true), (2.51, false), (3.0, false)] {
        assert_eq!(grass(heat, 0) != grass(heat, 3), lies, "at heat {heat}");
    }
}

// ---------------------------------------------------------------- the heirloom border

/// Its twin: the same garden whose border never got the 150th day.
fn border_garden(w: i32, h: i32, cell: (i32, i32), hour: f64, on: bool) -> Scene {
    let mut s = Scene::sized(w, h, hour);
    (s.cv.pxc, s.cv.pyr) = cell;
    s.g.extras.on.border = on;
    s.g.extras.border.settle(149, 0.0, 0.0, false);
    s
}
fn copy_of(c: &Canvas) -> Canvas {
    Canvas { px: c.px.clone(), overlays: vec![], mask: vec![], ..Canvas::new(c.w, c.h) }
}
fn differ(a: &Canvas, b: &Canvas) -> usize {
    a.px.iter().zip(&b.px).filter(|(a, b)| d(**a, **b) > 2.0).count()
}

/// The 150th day, seen live: the plant rises, a bed cuts it short, the bed leaves again, and the
/// count falls back. Nothing pops, and it ends as the garden that never had that day.
#[test]
fn a_border_plant_opens_and_goes_without_a_pop() {
    let runs = [
        (200, 52, (1, 2), 16.0, 13.0),
        (200, 52, (1, 2), 30.0, 23.0),
        (320, 72, (2, 4), 24.0, 23.0),
        (320, 72, (2, 4), 30.0, 13.0),
        (320, 72, (2, 4), 16.0, 13.0),
    ];
    for (w, h, cell, fps, hour) in runs {
        for cut in [false, true] {
            let mk = |on: bool| {
                let mut s = border_garden(w, h, cell, hour, true);
                s.tag = format!("-{on}-{w}x{h}-{fps}-{cut}");
                s
            };
            let (mut s, mut base) = (mk(true), mk(false));
            let mut last: Option<(Canvas, Canvas)> = None;
            let mut most = 0;
            for k in 0..(12.0 * fps) as usize {
                let t = 10.0 + k as f64 / fps;
                s.g.extras.border.settle(if (11.0..18.5).contains(&t) { 150 } else { 149 }, t, t, true);
                // (a bed that reaches every slot for a while, in both gardens)
                let x1 = if cut && (12.6..14.6).contains(&t) { w - 40 } else { 40 };
                let beds = [bed("demo-lab", 4, x1, vec![sprout("a", 8)], 0, 0)];
                s.frame(&beds, t, 1.0);
                base.frame(&beds, t, 1.0);
                most = most.max(differ(&s.cv, &base.cv));
                if let Some((a, ta)) = &last {
                    assert_smooth(&format!("{w}x{h} {fps} fps at {hour} h, cut {cut}"), t, &actor_pops(a, &s.cv, ta, &base.cv));
                }
                last = Some((copy_of(&s.cv), copy_of(&base.cv)));
            }
            assert!(most > 12, "it was on show at all: {most} px");
            assert_eq!(differ(&s.cv, &base.cv), 0, "gone again: the garden is the one that never had that day");
        }
    }
}

/// Calm: the border stands, holds still, and starts no act. And its cost is bounded.
#[test]
fn the_border_is_still_in_calm_and_cheap_always() {
    for (w, h, cell, most) in [(200, 52, (1, 2), 180), (320, 72, (2, 4), 400)] {
        let (mut s, mut base) = (border_garden(w, h, cell, 13.0, true), border_garden(w, h, cell, 13.0, false));
        let beds = [bed("demo-lab", 4, 40, vec![sprout("a", 8)], 0, 0)];
        (s.g.calm, base.g.calm) = (true, true);
        let mut seen: Vec<Vec<(usize, Rgb)>> = vec![];
        for k in 0..4 {
            let t = 10.0 + k as f64;
            s.frame(&beds, t, 1.0);
            base.frame(&beds, t, 1.0);
            seen.push(s.cv.px.iter().zip(&base.cv.px).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, _))| (i, *a)).collect());
        }
        assert!(seen[0].len() > 60, "{} px", seen[0].len());
        assert!(seen.windows(2).all(|w| w[0] == w[1]), "{w}x{h}: calm frames differ");
        // out of calm, all six: a bounded number of pixels, and colours worked out once
        s.g.calm = false;
        s.g.extras.border.settle(300, 20.0, 20.0, true);
        s.frame(&beds, 20.0, 1.0);
        let luts = s.g.extras.border.luts;
        for k in 1..=100 {
            s.frame(&beds, 20.0 + k as f64 / 16.0, 1.0);
            let n = s.g.extras.border.touched;
            assert!((60..=most).contains(&n), "{w}x{h}: {n} px written");
        }
        assert!(s.g.extras.border.luts <= luts + 1, "the light held still");
    }
}

/// A first count that comes while the garden is on screen fades in, and the colours follow the
/// light: a garden that went from day to night and into the fire wears what a new one would.
#[test]
fn a_border_that_comes_late_fades_in_and_follows_the_light() {
    for (w, h, cell) in [(200, 52, (1, 2)), (320, 72, (2, 4))] {
        let mk = |on: bool| {
            let mut s = Scene::sized(w, h, 13.0);
            (s.cv.pxc, s.cv.pyr) = cell;
            s.g.extras.on.border = on;
            s
        };
        let (mut s, mut base) = (mk(true), mk(false));
        let beds = [bed("demo-lab", 4, 40, vec![sprout("a", 8)], 0, 0)];
        let ink = |a: &Canvas, b: &Canvas| a.px.iter().zip(&b.px).map(|(a, b)| d(*a, *b)).sum::<f32>();
        let mut v = vec![];
        for k in 0..48 {
            let t = 10.0 + k as f64 / 24.0;
            if k == 12 {
                s.g.extras.border.settle(150, t, t, true);
            }
            s.frame(&beds, t, 0.0);
            base.frame(&beds, t, 0.0);
            v.push(ink(&s.cv, &base.cv));
        }
        let full = v[47];
        assert!(v[..12].iter().all(|i| *i == 0.0) && full > 100.0);
        assert!(v.windows(2).all(|p| p[1] - p[0] < 0.2 * full), "{w}x{h}: it came in one go: {v:?}");
        let mut lum = vec![];
        for (i, (hour, heat)) in [(13.0, 0.0), (23.0, 0.0), (23.0, 3.0), (13.0, 0.0)].into_iter().enumerate() {
            let t = 20.0 + 10.0 * i as f64;
            let mut new = mk(true);
            new.g.extras.border.settle(150, 0.0, 0.0, false);
            for g in [&mut s, &mut new] {
                g.hour = hour;
                g.frame(&beds, t, heat);
            }
            for role in *b"mVpW" {
                assert_eq!(s.g.extras.border.tone(role), new.g.extras.border.tone(role), "{w}x{h} at {hour} h, strain {heat}");
            }
            lum.push(s.g.extras.border.tone(b'W').iter().sum::<f32>());
        }
        assert!(lum[1] < 0.9 * lum[0] && lum[2] < 0.6 * lum[1] && lum[3] == lum[0], "{w}x{h}: day, night, fire, day: {lum:?}");
    }
}

// ---------------------------------------------------------------- queue rain
use crate::ui::extras::rain::tests::tick as rain_tick;

/// A garden with one bed, and rain switched on or off.
fn rain_scene(w: i32, h: i32, cell: (i32, i32), hour: f64, on: bool) -> Scene {
    let mut s = Scene::sized(w, h, hour);
    (s.cv.pxc, s.cv.pyr) = cell;
    s.g.extras.on.rain = on;
    s.tag = format!("-{w}x{h}-{hour}-{on}");
    s
}
fn rain_bed() -> [Bed; 1] {
    [bed("demo-lab", 4, 40, vec![sprout("a", 8), sprout("b", 23)], 0, 0)]
}
/// The pixels the rain drew: where the picture differs from its twin's, and what it shows there.
fn rain_px(a: &Canvas, b: &Canvas) -> Vec<(usize, Rgb)> {
    (0..a.px.len()).filter(|&i| d(a.px[i], b.px[i]) > 0.5).map(|i| (i, a.px[i])).collect()
}

/// A shower gathers, gets stronger, clears, is called back half way and goes: nothing pops, and
/// afterwards the garden is the one that never had it, also where the tree repainted meanwhile.
#[test]
fn rain_comes_and_goes_without_a_pop() {
    let (half, std) = ((170, 52, (1, 2)), (240, 64, (2, 4)));
    for ((w, h, cell), fps, hour, heat) in [
        (half, 16.0, 13.0, 1.0),
        (half, 24.0, 23.0, 1.0),
        (half, 30.0, 13.0, 3.0),
        (half, 24.0, 23.0, 3.0),
        (std, 16.0, 13.0, 1.0),
        (std, 24.0, 23.0, 1.0),
        (std, 30.0, 23.0, 3.0),
        (std, 24.0, 13.0, 3.0),
    ] {
        let mk = |on: bool| rain_scene(w, h, cell, hour, on);
        let copy = |c: &Canvas| Canvas { px: c.px.clone(), overlays: vec![], mask: vec![], ..Canvas::new(c.w, c.h) };
        let (mut s, mut twin) = (mk(true), mk(false));
        let mut last: Option<(Canvas, Canvas)> = None;
        let what = format!("{w}x{h} {fps} fps {hour} h heat {heat}");
        let mut drew = 0;
        for k in 0..(23.0 * fps) as usize {
            let t = 10.0 + k as f64 / fps;
            let q = match t {
                11.0..14.0 => 1.4,
                14.0..19.0 => 2.6,
                20.5..28.0 => 2.0,
                _ => 0.3,
            };
            s.g.extras.rain.feed(&rain_tick(t, q, 0.9));
            if t >= 16.0 {
                s.g.tree_data.mem = 0.8;
                twin.g.tree_data.mem = 0.8;
            }
            s.frame(&rain_bed(), t, heat);
            twin.frame(&rain_bed(), t, heat);
            if (17.0..18.0).contains(&t) {
                drew = drew.max(rain_px(&s.cv, &twin.cv).len());
            }
            if let Some((a, ta)) = &last {
                // (2 px may come out from behind a bee; a whole drop is 3 and more)
                let pops: Vec<_> = actor_pops(a, &s.cv, ta, &twin.cv).into_iter().filter(|p| p.0 > 2).collect();
                assert_smooth(&what, t, &pops);
            }
            last = Some((copy(&s.cv), copy(&twin.cv)));
        }
        assert!(drew > 60, "{what}: a full shower draws {drew} px");
        assert_eq!(rain_px(&s.cv, &twin.cv).len(), 0, "{what}: something of the shower stayed");
    }
}

/// The thermometer glides away from whatever moves behind it: the shower must not be that.
#[test]
fn rain_leaves_the_thermometer_alone() {
    for (w, h, cell) in [(80, 36, (1, 2)), (120, 40, (1, 2)), (170, 52, (1, 2)), (160, 36, (2, 4)), (240, 60, (2, 4))] {
        let (mut s, mut twin) = (rain_scene(w, h, cell, 13.0, true), rain_scene(w, h, cell, 13.0, false));
        for k in 0..160 {
            let t = 10.0 + k as f64 / 16.0;
            s.g.extras.rain.feed(&rain_tick(t, if t > 11.0 { 2.5 } else { 0.3 }, 0.9));
            s.frame(&rain_bed(), t, 1.0);
            twin.frame(&rain_bed(), t, 1.0);
            assert_eq!(s.g.dock_x, twin.g.dock_x, "{w}x{h} at {t}");
        }
        assert!(!rain_px(&s.cv, &twin.cv).is_empty(), "{w}x{h}: it rained");
    }
}

/// Calm holds the drops where they were, one frame a second or many. (Above the
/// ground: that no splash is drawn is tested in `extras::rain`.)
#[test]
fn calm_rain_is_still() {
    let shower = |s: &mut Scene, twin: &mut Scene, t: f64| {
        s.g.extras.rain.feed(&rain_tick(t, 2.5, 0.9));
        s.frame(&rain_bed(), t, 0.0);
        twin.frame(&rain_bed(), t, 0.0);
        // (where only: the light behind the drops may change by a shade)
        let gy = s.g.ground_y();
        let (w, px) = (s.cv.w as usize, rain_px(&s.cv, &twin.cv));
        px.into_iter().map(|p| p.0).filter(|i| (i / w) < gy as usize - 1).collect::<Vec<_>>()
    };
    for (w, h, cell) in [(170, 52, (1, 2)), (240, 64, (2, 4))] {
        let (mut s, mut twin) = (rain_scene(w, h, cell, 13.0, true), rain_scene(w, h, cell, 13.0, false));
        let mut before = vec![];
        for k in 0..100 {
            before = shower(&mut s, &mut twin, 10.0 + k as f64 / 24.0);
        }
        (s.g.calm, twin.g.calm) = (true, true);
        let t0 = 10.0 + 99.0 / 24.0;
        let held = shower(&mut s, &mut twin, t0 + 1.0 / 24.0);
        // (a mote or a wing passing the rain may differ by a px or two; one step moves far more)
        let moved =
            |a: &[usize], b: &[usize]| a.iter().filter(|i| b.binary_search(i).is_err()).count() + b.iter().filter(|i| a.binary_search(i).is_err()).count();
        assert!(moved(&before, &held) < 6, "{w}x{h}: turning calm on moves {} px of it", moved(&before, &held));
        for k in 1..6 {
            let now = shower(&mut s, &mut twin, t0 + k as f64);
            assert!(moved(&now, &held) < 6, "{w}x{h}: calm, {k} s on: {} px moved", moved(&now, &held));
        }
    }
}

/// The same rain at every frame rate, in 8 steps a second.
#[test]
fn rain_falls_at_one_speed() {
    let at5 = |fps: f64| {
        let (mut s, mut twin) = (rain_scene(240, 64, (2, 4), 13.0, true), rain_scene(240, 64, (2, 4), 13.0, false));
        let (mut last, mut steps): (Vec<usize>, i32) = (vec![], 0);
        for k in 0..=(5.0 * fps) as usize {
            let t = 10.0 + k as f64 / fps;
            s.g.extras.rain.feed(&rain_tick(t, 2.5, 0.9));
            s.frame(&rain_bed(), t, 1.0);
            twin.frame(&rain_bed(), t, 1.0);
            let px: Vec<usize> = rain_px(&s.cv, &twin.cv).into_iter().map(|p| p.0).collect();
            // (over the last second; a mote or a leaf that passes the rain moves a few px of it)
            let moved = px.iter().filter(|i: &&usize| last.binary_search(*i).is_err()).count();
            steps += (k > (4.0 * fps) as usize && moved > 30) as i32;
            last = px;
        }
        (last, steps)
    };
    let (a, n) = at5(24.0);
    assert!((6..=8).contains(&n), "{n} changes a second");
    for fps in [16.0, 60.0] {
        assert_eq!(at5(fps).0, a, "{fps} fps against 24");
    }
}

/// The finish marks on the sun's path are data: the shower's cloud passes behind them.
#[test]
fn finish_marks_stay_in_front_of_the_cloud() {
    let shot = |mark: bool| {
        let mut s = rain_scene(320, 72, (2, 4), 13.0, true);
        for k in 0..48 {
            let t = 10.0 + k as f64 / 24.0;
            s.g.extras.rain.feed(&rain_tick(t, 1.4, 0.9));
            if mark {
                // (a run that ends at about two: on the arc, behind the shower's column)
                let run =
                    super::super::skyclock::Feed { key: "a", proj: "demo-lab", status: crate::progress::Status::Running, eta: Some(1.2 * 3600.0), teal: false };
                s.g.sky_clock.feed(t, 1e9, [run].into_iter());
            }
            s.frame(&rain_bed(), t, 1.0);
        }
        s
    };
    let (a, b) = (shot(true), shot(false));
    let (x0, x1) = b.g.extras.rain.span().unwrap();
    let (x0, x1) = ((x0 * 320.0) as i32, (x1 * 320.0) as i32);
    let over = (10..23).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| d(a.cv.get(x, y), b.cv.get(x, y)) > 30.0).count();
    assert!(over >= 4, "only {over} px of the mark show on the cloud");
}

// ---------------------------------------------------------------- rare visitors
use crate::ui::extras::visitors::{DUR, Guest};

/// Gardens with room for a visitor: (w, h, px per cell).
const VISIT: [(i32, i32, (i32, i32)); 2] = [(160, 36, (1, 2)), (320, 72, (2, 4))];

fn visit(w: i32, h: i32, cell: (i32, i32), hour: f64, on: bool) -> Scene {
    let mut s = Scene::sized(w, h, hour);
    (s.cv.pxc, s.cv.pyr) = cell;
    s.g.extras.on.visitors = on;
    s.tag = format!("-{on}-{w}-{hour}");
    s
}
fn differ_any(a: &Canvas, b: &Canvas) -> usize {
    a.px.iter().zip(&b.px).filter(|(a, b)| d(**a, **b) > 0.0).count()
}
fn copied(c: &Canvas) -> Canvas {
    Canvas { px: c.px.clone(), overlays: vec![], mask: vec![], ..Canvas::new(c.w, c.h) }
}

/// Both visitors, a whole pass by day and at night at three frame rates, against a garden without
/// them: nothing pops, the thermometer stays put, and afterwards the garden is the one that never
/// had a visitor. The fire takes the last one mid-pass; the tree repaints during each.
#[test]
fn visitors_never_pop() {
    let beds = [bed("demo-lab", 4, 40, vec![sprout("a", 8), sprout("b", 23)], 0, 0)];
    for (w, h, cell) in VISIT {
        for (who, hour, fps, fire) in [
            (Guest::Whale, 13.0, 16.0, false),
            (Guest::Whale, 23.0, 24.0, false),
            (Guest::Whale, 13.0, 30.0, true),
            (Guest::Tortoise, 13.0, 24.0, false),
            (Guest::Tortoise, 23.0, 16.0, false),
            (Guest::Tortoise, 13.0, 30.0, true),
        ] {
            let what = format!("{who:?} {w}x{h} {hour} h {fps} fps");
            let (mut s, mut twin) = (visit(w, h, cell, hour, true), visit(w, h, cell, hour, false));
            let (mut last, mut drew, mut heat): (Option<(Canvas, Canvas)>, _, _) = (None, 0, 0.0f32);
            for k in 0..((DUR + 1.5) * fps) as usize {
                let t = 10.0 + k as f64 / fps;
                if k == fps as usize / 2 {
                    s.g.extras.visitors.act(who, t);
                }
                if fire && t > 15.5 {
                    heat += (3.0 - heat) * (1.0 - (-1.0 / (fps as f32 * 0.65)).exp());
                }
                if k == (4.0 * fps) as usize {
                    (s.g.tree_data.mem, twin.g.tree_data.mem) = (0.7, 0.7);
                }
                s.frame(&beds, t, heat);
                twin.frame(&beds, t, heat);
                assert_eq!(s.g.dock_x, twin.g.dock_x, "{what}: the thermometer moved at {t}");
                drew += (differ_any(&s.cv, &twin.cv) > 40) as usize;
                if let Some((a, ta)) = &last {
                    assert_smooth(&what, t, &actor_pops(a, &s.cv, ta, &twin.cv));
                }
                last = Some((copied(&s.cv), copied(&twin.cv)));
            }
            assert!(drew > (if fire { 3.0 } else { 5.0 } * fps) as usize, "{what}: on show in {drew} frames");
            assert_eq!(differ_any(&s.cv, &twin.cv), 0, "{what}: gone without a trace");
            assert_eq!(s.g.extras.visitors.touched, 0);
        }
    }
}

/// With nothing to say, in the past, on a postcard, as the Works' sky and in calm the garden is
/// the garden without them. Held for a picture in calm it stands still.
#[test]
fn visitors_off_is_the_same_picture() {
    let beds = [bed("demo-lab", 4, 40, vec![sprout("a", 8)], 0, 0)];
    for (w, h, cell) in VISIT {
        type Set = fn(&mut Garden);
        let cases: [(&str, Set, bool); 6] = [
            ("no fact", |_| {}, false),
            ("past", |g| g.extras.gate.past = Some(1.0), true),
            ("postcard", |g| g.extras.gate.still = true, true),
            ("the Works", |g| g.extras.gate.works = true, true),
            ("calm", |g| g.calm = true, true),
            ("snapped", |g| g.extras.snap(), true),
        ];
        for (what, set, act) in cases {
            let (mut s, mut twin) = (visit(w, h, cell, 13.0, true), visit(w, h, cell, 13.0, false));
            if act {
                s.g.extras.visitors.act(Guest::Whale, 10.0);
            }
            for t in [14.0, 14.1] {
                set(&mut s.g);
                set(&mut twin.g);
                s.frame(&beds, t, 0.0);
                twin.frame(&beds, t, 0.0);
                assert_eq!(differ_any(&s.cv, &twin.cv), 0, "{what} {w}x{h}");
            }
        }
        for who in [Guest::Whale, Guest::Tortoise] {
            let (mut s, mut twin) = (visit(w, h, cell, 13.0, true), visit(w, h, cell, 13.0, false));
            s.g.extras.visitors.hold = Some(who);
            (s.g.calm, twin.g.calm) = (true, true);
            let mut shots = vec![];
            for t in [14.0, 19.0] {
                s.frame(&beds, t, 0.0);
                twin.frame(&beds, t, 0.0);
                assert!(differ_any(&s.cv, &twin.cv) > 100, "{who:?} is held on show");
                shots.push((copied(&s.cv), copied(&twin.cv)));
            }
            let ((a, ta), (b, tb)) = (&shots[0], &shots[1]);
            for i in 0..a.px.len() {
                assert!(d(a.px[i], b.px[i]) == 0.0 || d(ta.px[i], tb.px[i]) > 0.0, "{who:?} moved in calm");
            }
        }
    }
}

/// The room in a small and a large garden, how many pixels a visitor writes, and that both can be
/// told from the night behind them.
#[test]
fn visitors_stay_cheap_and_show_at_night() {
    let beds = [bed("demo-lab", 4, 40, vec![], 0, 0)];
    let lum = |c: Rgb| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    for (w, h, cell, most) in
        [(160, 36, (1, 2), 400), (240, 48, (1, 2), 400), (320, 72, (2, 4), 1700), (480, 96, (2, 4), 1700), (80, 26, (1, 2), 0), (120, 30, (1, 2), 0)]
    {
        for who in [Guest::Whale, Guest::Tortoise] {
            for flat in [false, true] {
                let mut s = visit(w, h, cell, 22.0, true);
                s.g.flat = flat && cell == (1, 2);
                let mut worst = 0;
                s.g.extras.visitors.act(who, 10.0);
                for k in 0..44 {
                    s.frame(&beds, 10.0 + k as f64 / 4.0, 0.0);
                    worst = worst.max(s.g.extras.visitors.touched);
                }
                assert!(worst <= most && (worst > 100) == (most > 0), "{who:?} {w}x{h}: {worst} px");
                if let Some((m, o)) = s.g.extras.visitors.skin {
                    let sky = s.g.sky_bot;
                    assert!(lum(m) - lum(o) >= 14.0, "{who:?} {w}x{h} flat {flat}: {m:?} on {o:?}");
                    assert!((lum(m) - lum(sky)).abs() >= 14.0, "{who:?} {w}x{h} flat {flat}: {m:?} before {sky:?}");
                }
            }
        }
    }
}

/// In half blocks the tortoise walks behind the far range: it paints nothing over the land.
#[test]
fn the_half_block_tortoise_stays_behind_the_land() {
    let beds = [bed("demo-lab", 4, 40, vec![], 0, 0)];
    for (w, h) in [(160, 36), (240, 60)] {
        let (mut s, mut twin) = (visit(w, h, (1, 2), 13.0, true), visit(w, h, (1, 2), 13.0, false));
        let land = crate::ui::land::layout(w, h, false, 1);
        s.g.extras.visitors.act(Guest::Tortoise, 10.0);
        let mut drew = 0;
        for k in 0..22 {
            let t = 10.0 + k as f64 / 2.0;
            s.frame(&beds, t, 0.0);
            twin.frame(&beds, t, 0.0);
            for y in 0..h {
                for x in 0..w {
                    if d(s.cv.get(x, y), twin.cv.get(x, y)) > 0.0 {
                        drew += 1;
                        assert!((y as f32) < land.far_top(x as f32).round(), "({x}, {y}) of {w}x{h} at {t}");
                    }
                }
            }
        }
        assert!(drew > 500);
    }
}
