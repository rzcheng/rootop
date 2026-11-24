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
    let mut res = vec![];
    for mut s in [orphans(a, b), orphans(b, a)] {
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
            let soil = (b.h - 8 - 2..=b.h - 8).contains(&p.1);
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
}

impl Scene {
    fn new(w: i32) -> Self {
        let mut g = Garden::new();
        g.tree_data = super::super::tree::TreeData::mock(0.4, 0.0);
        Scene { g, cv: Canvas::new(w, 52), prev: None }
    }
    /// Draw one frame; returns the pops against the previous frame (same size only).
    fn frame(&mut self, beds: &[Bed], t: f64, heat: f32) -> Vec<(usize, (i32, i32))> {
        let si = SceneIn {
            t,
            hour: 13.0,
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
        };
        self.g.draw(&mut self.cv, &si);
        dump(&self.cv, &format!("{}-{:.4}", std::thread::current().name().unwrap_or("x").rsplit("::").next().unwrap_or("x"), t));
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
    while t < 10.0 + 7.0 {
        t += dt;
        let p = s.frame(&beds, t, 1.0);
        let playing = !s.g.choreo.active(t).0.is_empty();
        let was = !s.g.choreo.active(t - dt).0.is_empty();
        if was && !playing {
            assert_smooth("wyrm end", t, &p);
        }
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
