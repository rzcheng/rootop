//! CONCEPT ONLY (not wired into the app): stack-and-dive mockups. While nobody is in the pond,
//! a finished batch stacks into a tower on the bank and the top one dives in.
//!
//! `CONCEPT_OUT=dir cargo test --release concept_ -- --ignored` writes the HD frames
//! (`dir/hd/fNNNN.ppm`) and the standard garden's version, the soil dive
//! (`dir/std/fNNNN.ppm`), at 16 fps.
use super::px::*;
use super::sprites::{self as S, Face, Feet, Pose, Run, State};
use super::tests::{Sc, Step, beds};
use crate::ui::canvas::Canvas;
use crate::ui::garden::St;

const FPS: f64 = 16.0;
/// the authored pace: never more than a pixel a frame at 16 fps (as all of HD play)
const V: f32 = 15.5;

fn write(dir: &str, n: usize, cv: &Canvas) {
    let mut out = format!("P6\n{} {}\n255\n", cv.w, cv.h).into_bytes();
    out.extend(cv.px.iter().flat_map(|p| p.map(|v| v.clamp(0.0, 255.0) as u8)));
    std::fs::write(format!("{dir}/f{n:04}.ppm"), out).unwrap();
}

/// A sprout drawn with a quarter-turn rotation `rot` (0..3) about its middle, cut off below
/// `clip` (the waterline) when given.
#[allow(clippy::too_many_arguments)]
fn sprout(cv: &mut Canvas, l: &Light, key: &str, x: f32, gy: f32, pose: &Pose, rot: i32, clip: Option<i32>, ground: Rgb) {
    let run = Run { id: key, stage: 4, state: State::Done, heat: 1 };
    let (sp, info, _) = S::sprout_spr(l, x.round(), gy.round(), &run, pose, Some(ground));
    let (cx, cy) = (info.cx.round() as i32, info.cy.round() as i32);
    for (&(px, py), &c) in sp.px.iter().chain(sp.top.iter()) {
        let (dx, dy) = (px - cx, py - cy);
        let (rx, ry) = match rot.rem_euclid(4) {
            0 => (dx, dy),
            1 => (-dy, dx),
            2 => (-dx, -dy),
            _ => (dy, -dx),
        };
        let (xx, yy) = (cx + rx, cy + ry);
        if clip.is_some_and(|c| yy > c) || xx < 0 || yy < 0 || xx >= cv.w || yy >= cv.h {
            continue;
        }
        cv.p(xx as f32, yy as f32, c);
    }
}

fn lerp(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

/// The water a swimmer at `x` has waded into (as play's `wade`): its sink below the walking
/// line, 0 on the bank.
fn wade(x: f32, x0: f32, x1: f32, full: f32) -> f32 {
    let d = (x - x0).min(x1 - x);
    let u = ((d + 3.0) / 15.0).clamp(0.0, 1.0);
    full * u * u * (3.0 - 2.0 * u)
}

#[test]
#[ignore]
fn concept_stack_and_dive_hd() {
    let Ok(out) = std::env::var("CONCEPT_OUT") else { return };
    let dir = format!("{out}/hd");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut sc = Sc::new("concept", 160, 24, 15.2, FPS as f32);
    let script = |_t: f64| Step::of(beds(&[("demo-lab", vec![("r1", St::Run, 0.4), ("r2", St::Run, 0.7)]), ("web-app", vec![("r3", St::Run, 0.55)])]));
    // warm up so the layer is built
    for i in 0..8 {
        let t = 90.0 + i as f64 / FPS;
        sc.frame(&script(t).beds, t);
    }
    let lay = sc.hd.layer().expect("a layer");
    let geo = lay.geo.clone();
    let ground = lay.ground_c;
    let (px0, px1) = geo.spots.pond.expect("a pond");
    let (x0, x1) = (px0 as f32, px1 as f32);
    let wl = geo.surf_at((x0 + x1) / 2.0) + 1.0;
    let xb = x0 - 16.0; // the tower's base, on the bank
    let line = |x: f32| geo.surf_at(x) - 2.0;
    let hb = 19.0; // a sprout's height in the stack
    let mood = super::rig::rig(15.2, 1.0, false);
    let l = Light::new(mood, geo.w as f32, geo.horizon as f32);
    let (a, b, c) = ("dive-a", "dive-b", "dive-c");
    let wobble = |t: f64| if flip(t, 0.3) { 1.0 } else { -1.0 };

    // the timeline (s)
    let climb_b = (0.8, 2.6);
    let walk_c = (2.6, 4.0);
    let climb_c = (4.0, 5.8);
    let teeter = (5.8, 7.0);
    let crouch = (7.0, 7.6);
    let launch = (7.6, 7.9);
    // the arc: off the top, a little hop up and over to the entry point, at the authored pace
    // (about 3.5 s: the drop is most of it)
    let (sx, sy) = (xb, line(xb) - 2.0 * hb);
    let (ex, ey) = (x0 + 24.0, wl + 1.0);
    let peak = 5.0;
    // out first (clear of the tower), then the drop: x eases out, y is a parabola
    let arc0 = |u: f32| -> (f32, f32) { (lerp(sx, ex, 1.0 - (1.0 - u) * (1.0 - u)), lerp(sy, ey, u) - 4.0 * peak * u * (1.0 - u)) };
    // walked at a steady pace: progress by arc length, measured as the 1-px rule measures a step
    // (the larger of the x and y moves)
    let cum: Vec<f32> = (0..=256)
        .scan(0.0f32, |acc, i| {
            if i > 0 {
                let (p, q) = (arc0((i - 1) as f32 / 256.0), arc0(i as f32 / 256.0));
                *acc += (q.0 - p.0).abs().max((q.1 - p.1).abs());
            }
            Some(*acc)
        })
        .collect();
    let len = cum[256];
    let arc = |s: f32| -> (f32, f32) {
        let d = s * len;
        let i = cum.partition_point(|&c| c < d).clamp(1, 256);
        let f = (d - cum[i - 1]) / (cum[i] - cum[i - 1]).max(1e-6);
        arc0((i as f32 - 1.0 + f) / 256.0)
    };
    let fly = (launch.1, launch.1 + (len / V) as f64);
    let under = (fly.1, fly.1 + 1.2);
    let surface = (under.1, under.1 + 1.0);
    let cheer = (fly.1 + 0.2, fly.1 + 3.4);
    let back = (surface.1, surface.1 + ((ex + 6.0 - (x0 - 4.0)).abs() / 11.0) as f64);
    let rest = (back.1, back.1 + 2.5);
    let end = rest.1;
    let ry = 8.6 * S::look_of(c).size;
    let chest = wl + 0.55 * ry + 1.0 - line(ex);
    let n = (end * FPS) as usize;
    eprintln!("HD dive: {n} frames ({end:.1} s); arc {len:.0} px over {:.1} s", fly.1 - fly.0);
    for i in 0..n {
        let tt = i as f64 / FPS;
        let t = 100.0 + tt;
        sc.frame(&script(t).beds, t);
        let cv = &mut sc.cv;
        let u_of = |r: (f64, f64)| ((tt - r.0) / (r.1 - r.0)).clamp(0.0, 1.0) as f32;
        let happy = Pose { face: Some(Face::Happy), ..Default::default() };
        let cheering = tt >= cheer.0 && tt < cheer.1;
        let cheer_pose =
            |ph: f64| Pose { face: Some(Face::Joy), arms: Some(if flip(t + ph, 0.4) { (-140.0, -40.0) } else { (-120.0, -60.0) }), ..Default::default() };
        // A: the base, on the bank
        let a_pose = if cheering {
            cheer_pose(0.0)
        } else if tt >= climb_b.0 && tt < fly.0 {
            Pose { face: Some(Face::Strain), sq: 0.15, arms: Some((150.0, 30.0)), ..Default::default() }
        } else {
            happy
        };
        S::contact_shadow(cv, &l, xb, line(xb), 9, 1.0);
        sprout(cv, &l, a, xb, line(xb), &a_pose, 0, None, ground);
        // B: hops up onto A
        let ub = ease(u_of(climb_b));
        let bx = lerp(xb - 26.0, xb, ub);
        let lean_b = if tt >= teeter.0 && tt < crouch.1 { wobble(t) } else { 0.0 };
        let by = line(bx) - hb * ub - 3.0 * (std::f32::consts::PI * ub).sin();
        let b_pose = if cheering {
            cheer_pose(0.2)
        } else if ub > 0.0 && ub < 1.0 {
            Pose { face: Some(Face::Wow), arms: Some((-120.0, -60.0)), dir: 1.0, ..Default::default() }
        } else if tt >= teeter.0 && tt < fly.0 {
            Pose { face: Some(Face::Wow), lean: lean_b, arms: Some((150.0, 30.0)), ..Default::default() }
        } else {
            happy
        };
        if ub <= 0.0 {
            S::contact_shadow(cv, &l, bx, line(bx), 9, 1.0);
        }
        sprout(cv, &l, b, bx, by, &b_pose, 0, None, ground);
        // C: walks in, climbs to the top, teeters, crouches, dives
        let wc = ease(u_of(walk_c));
        let uc = ease(u_of(climb_c));
        let cx_stack = lerp(lerp(xb - 60.0, xb - 26.0, wc), xb, uc) + if tt >= teeter.0 && tt < crouch.0 { -wobble(t) } else { 0.0 };
        if tt < fly.0 {
            let cy = line(cx_stack) - 2.0 * hb * uc - 3.0 * (std::f32::consts::PI * uc).sin();
            let pose = if tt < walk_c.1 && wc > 0.0 && wc < 1.0 {
                Pose { face: Some(Face::Happy), feet: Feet::Step, step: flip(t, 0.25) as u8, ..Default::default() }
            } else if uc > 0.0 && uc < 1.0 {
                Pose { face: Some(Face::Joy), arms: Some((-120.0, -60.0)), ..Default::default() }
            } else if tt >= teeter.0 && tt < crouch.0 {
                // it finds its feet up there: arms out, the tower sways under it
                Pose { face: Some(Face::Wow), arms: Some((-170.0, -10.0)), lean: -lean_b, look: Some((1.0, 0.6)), ..Default::default() }
            } else if tt >= crouch.0 && tt < launch.0 {
                // eyes on the water, a deep crouch, arms swung back
                Pose { face: Some(Face::Look), sq: 0.45, arms: Some((125.0, 55.0)), look: Some((1.0, 0.8)), ..Default::default() }
            } else if tt >= launch.0 {
                Pose { face: Some(Face::Joy), sq: -0.35, arms: Some((-105.0, -75.0)), ..Default::default() }
            } else {
                happy
            };
            if uc <= 0.0 {
                S::contact_shadow(cv, &l, cx_stack, line(cx_stack), 9, 1.0);
            }
            sprout(cv, &l, c, cx_stack, cy, &pose, 0, None, ground);
        } else if tt < fly.1 {
            // the arc: stretched, a tucked forward roll (held quarter turns), head first in
            let u = u_of(fly);
            let (x, y) = arc(u);
            let (rot, pose) = if u < 0.18 {
                (0, Pose { face: Some(Face::Joy), sq: -0.3, arms: Some((-105.0, -75.0)), ..Default::default() })
            } else if u < 0.62 {
                let k = ((u - 0.18) / 0.44 * 3.0).floor() as i32 + 1;
                (k.min(2), Pose { face: Some(Face::Joy), sq: 0.35, feet: Feet::Tuck, arms: Some((60.0, 120.0)), ..Default::default() })
            } else {
                (2, Pose { face: Some(Face::Wow), sq: -0.35, arms: Some((-100.0, -80.0)), ..Default::default() })
            };
            // (the body's middle rides the arc: its feet are ry + 2 below)
            sprout(cv, &l, c, x, y + ry + 2.0, &pose, rot, if y > wl - 10.0 { Some(wl as i32 - 1) } else { None }, ground);
        } else if tt < surface.0 {
            // under: a few bubbles rise where it went in
            let k = ((tt - under.0) / 0.3) as i32;
            for j in 0..3 {
                let by = wl + 6.0 - ((k - j * 2) as f32).max(-9.0) * 1.0;
                if by < wl + 6.0 && by > wl {
                    cv.p(ex + [0.0, 2.0, -1.0][j as usize], by.round(), mix(Paint::get(cv, ex, by), WHITE, 0.6));
                }
            }
        } else {
            // up it comes (chest-deep, a wow), swims back to the bank and climbs out
            let us = u_of(surface);
            let ub2 = ease(u_of(back));
            let x = lerp(ex + 6.0, x0 - 4.0, ub2);
            let deep = if tt < back.0 { chest + 8.0 * (1.0 - ease(us)) } else { wade(x, x0, x1, chest) };
            let pose = if tt < back.0 {
                Pose { face: Some(Face::Wow), ..Default::default() }
            } else if tt < back.1 {
                Pose { face: Some(Face::Happy), dir: -1.0, ..Default::default() }
            } else {
                Pose { face: Some(Face::Joy), arms: Some((-140.0, -40.0)), ..Default::default() }
            };
            let bob = if tt < back.1 && flip(t, 0.4) { 1.0 } else { 0.0 };
            let clip = (deep > 0.5).then_some(wl as i32 - 1);
            sprout(cv, &l, c, x, line(x) + deep + bob, &pose, 0, clip, ground);
            if deep > 2.0 {
                for sd in [-1.0f32, 1.0] {
                    let xx = x + sd * 11.0;
                    cv.p(xx.round(), wl, mix(Paint::get(cv, xx, wl), WHITE, 0.7));
                }
            }
        }
        // the splash: a crown of water rises and falls (held steps), drops arc out and fade,
        // rings widen on the surface
        let se = tt - fly.1;
        if (0.0..2.4).contains(&se) {
            // the crown: two horns of water either side of the hole, rising and falling in held
            // steps (0.2 s each), a lit edge on top
            let crown = [2.0, 5.0, 8.0, 9.0, 7.0, 4.0, 2.0, 0.0];
            let h = crown[((se / 0.2) as usize).min(7)];
            let (body, rim, ink) = (l.sh(hx(0x62c0e0), 0.95), mix(l.sh(hx(0xe8fbff), 1.0), WHITE, 0.5), l.sh(hx(0x24607e), 0.6));
            if h > 0.0 {
                let top_of = |dx: i32| -> i32 {
                    let ax = dx.abs() as f32;
                    // a U: low in the middle (the hole), tall at |dx| 3..5, tapering out
                    let k = if ax < 2.0 {
                        0.3
                    } else if ax <= 5.0 {
                        1.0 - (ax - 4.0).abs() * 0.15
                    } else if ax <= 7.0 {
                        0.45 - (ax - 6.0) * 0.2
                    } else {
                        -1.0
                    };
                    (h * k).round() as i32
                };
                for dx in -8i32..=8 {
                    let top = top_of(dx);
                    for k in 0..=top {
                        let (xx, yy) = (ex + dx as f32, wl - k as f32);
                        // a dark edge where it meets the sky (the side away from the hole), the lit top
                        let edge = k > top_of(dx + dx.signum()) || dx == 0 && k > 0;
                        let c = if k == top {
                            rim
                        } else if edge {
                            ink
                        } else {
                            body
                        };
                        cv.p(xx, yy, c);
                    }
                    if top >= 0 && dx.abs() <= 7 {
                        cv.p(ex + dx as f32, wl - top as f32 - 1.0, mix(Paint::get(cv, ex + dx as f32, wl - top as f32 - 1.0), ink, 0.55));
                    }
                }
            }
            // drops: thrown up and out from the crown's horns, falling back (under 16 px/s)
            for j in 0..14 {
                let side = if j % 2 == 0 { -1.0 } else { 1.0 };
                let ang = std::f32::consts::FRAC_PI_2 - side * (0.25 + 0.9 * (j / 2) as f32 / 6.0);
                let v0 = 13.0 + 3.0 * hs(j as f32, 3.1);
                let s = se as f32 - 0.25;
                if s <= 0.0 {
                    continue;
                }
                let (dx, dy) = (ang.cos() * v0 * s, -ang.sin() * v0 * s + 10.0 * s * s);
                let (xx, yy) = (ex + side * 4.0 + dx, wl - 6.0 + dy);
                if yy < wl - 1.0 && s < 2.0 {
                    // a drop: a lit pixel over a blue one, fading as it falls
                    let k = (1.0 - s / 2.0).min(1.0);
                    let (xr, yr) = (xx.round(), yy.round());
                    cv.p(xr, yr, mix(Paint::get(cv, xr, yr), rim, k));
                    cv.p(xr, yr + 1.0, mix(Paint::get(cv, xr, yr + 1.0), ink, k));
                }
            }
            for r in 0..2 {
                let ph = ((se - r as f64 * 0.5) / 1.6) as f32;
                if (0.0..1.0).contains(&ph) {
                    let rr = 6.0 + ph * 16.0;
                    let k = (std::f32::consts::PI * ph).sin();
                    for sd in [-1.0f32, 1.0] {
                        let xx = ex + sd * rr;
                        if xx > x0 && xx < x1 - 1.0 {
                            cv.p(xx.round(), wl, mix(Paint::get(cv, xx, wl), WHITE, 0.75 * k));
                            cv.p((xx + sd).round(), wl, mix(Paint::get(cv, xx + sd, wl), WHITE, 0.4 * k));
                        }
                    }
                }
            }
        }
        write(&dir, i, cv);
    }
}

// ------------------------------------------------------------------ the standard garden's version
/// The standard garden has no pond and its runs don't roam: its version is the soil dive. A
/// finished batch hops out of its slots to the meadow past the bed and stacks; the top one
/// teeters, flips head first into the soil with a puff of dirt, burrows back under the ground
/// (a little mound runs along the soil) and pops up in its own slot. Drawn with the standard
/// garden's own sprouts at its own density (kitty px: 2×4 a cell).
#[test]
#[ignore]
fn concept_stack_and_dive_std() {
    use crate::ui::garden::{Bed, Garden, SceneIn, Sprout};
    let Ok(out) = std::env::var("CONCEPT_OUT") else { return };
    let dir = format!("{out}/std");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (w, h) = (240, 64);
    let mut g = Garden::new();
    g.tree_data = crate::ui::tree::TreeData::mock(0.4, 0.0);
    let mut cv = Canvas::new(w, h);
    let sp = |k: &str, x: i32, st: St| Sprout {
        key: k.into(),
        x,
        i: x as f32 * 0.37,
        st,
        frac: if st == St::Done { 1.0 } else { 0.5 },
        lbfgs: false,
        health: Default::default(),
    };
    // the bed: two still running; the three finished ones' slots (38, 53, 68) are where they live
    let bed = Bed {
        name: "demo-lab".into(),
        x0: 4,
        x1: 76,
        sprouts: vec![sp("r1", 8, St::Run), sp("r2", 23, St::Run)],
        bees_fly: 1,
        bees_rest: 1,
        idle: false,
        hidden: 0,
        lift: 0,
        calls: vec![],
    };
    let beds = [bed];
    let hour = 15.2;
    let draw_scene = |g: &mut Garden, cv: &mut Canvas, t: f64| {
        let si = SceneIn {
            t,
            hour,
            heat: 1.0,
            change_t: -9.0,
            mem: 0.4,
            disk: 0.4,
            disk_low: 0.0,
            cpu: 0.5,
            beds: &beds,
            weeds: [0.0; 3],
            right_x: w - 36,
            compact: false,
            fade: 1.0,
            season: Default::default(),
        };
        g.draw(cv, &si);
    };
    draw_scene(&mut g, &mut cv, 90.0);
    let gy = g.ground_y();
    // a sprout drawn on its own, on black and on white: its colour and coverage (the garden
    // blends its edges), relative to (x, ground)
    let sprite = |g: &mut Garden, key: &str, t: f64| -> Vec<(i32, i32, [f32; 3], f32)> {
        let on = |g: &mut Garden, bg: f32| {
            let mut s = Canvas::new(40, 40);
            for p in s.px.iter_mut() {
                *p = [bg; 3];
            }
            // (off duty and happy: drawn at no strain)
            g.draw_sprout_alone(&mut s, &sp(key, 15, St::Done), 34, t, hour, 0.0, 0.4, false);
            s
        };
        let (k, w_) = (on(g, 0.0), on(g, 255.0));
        let mut v = vec![];
        for y in 0..40 {
            for x in 0..40 {
                let (b, wh) = (k.get(x, y), w_.get(x, y));
                let a = 1.0 - (0..3).map(|c| (wh[c] - b[c]) / 255.0).sum::<f32>() / 3.0;
                if a > 0.02 {
                    let c = [b[0] / a, b[1] / a, b[2] / a].map(|v| v.min(255.0));
                    v.push((x - 15, y - 34, c, a.min(1.0)));
                }
            }
        }
        v
    };
    let probe = sprite(&mut g, "dive-a", 90.0);
    let (top, bot) = (probe.iter().map(|p| p.1).min().unwrap(), probe.iter().map(|p| p.1).max().unwrap());
    let (left, right) = (probe.iter().map(|p| p.0).min().unwrap(), probe.iter().map(|p| p.0).max().unwrap());
    // the body's height (its stem and flower rise above: the next one stands on the head)
    let hb = ((bot - top) as f32 * 0.55).round();
    let mid_x = (left + right) as f32 / 2.0;
    eprintln!("std: ground {gy}, sprite {}x{} (step {hb})", right - left + 1, bot - top + 1);
    let soil = cv.get(150, gy + 1);
    let soil_lit = mix(soil, WHITE, 0.25);
    let blit = |cv: &mut Canvas, px: &[(i32, i32, [f32; 3], f32)], x: f32, y: f32, rot: i32, clip: Option<i32>| {
        let cy = (top + bot) as f32 / 2.0;
        for &(dx, dy, c, a) in px {
            let (fx, fy) = (dx as f32 - mid_x, dy as f32 - cy);
            let (rx, ry) = match rot.rem_euclid(4) {
                0 => (fx, fy),
                1 => (-fy, fx),
                2 => (-fx, -fy),
                _ => (fy, -fx),
            };
            let (xx, yy) = ((x + mid_x + rx).round() as i32, (y + cy + ry).round() as i32);
            if clip.is_some_and(|c| yy > c) || xx < 0 || yy < 0 || xx >= cv.w || yy >= cv.h {
                continue;
            }
            let d = cv.get(xx, yy);
            cv.p(xx as f32, yy as f32, mix(d, c, a));
        }
    };
    let xt = 96.0; // the stack, on the meadow past the bed
    let slot = [38.0f32, 53.0, 68.0];
    let hop = |from: f32, to: f32, u: f32| -> (f32, f32) {
        // little hops along the ground (2 px high, one per 6 px)
        let x = lerp(from, to, ease(u));
        let n = ((to - from).abs() / 6.0).max(1.0);
        (x, -2.0 * ((ease(u) * n * std::f32::consts::PI).sin()).abs())
    };
    let pace = |d: f32| (d.abs() / 12.0) as f64;
    // the timeline (s)
    let out_a = (0.0, pace(xt - slot[0]));
    let out_b = (0.4, 0.4 + pace(xt - 10.0 - slot[1]));
    let up_b = (out_b.1, out_b.1 + 1.2);
    let out_c = (0.8, 0.8 + pace(xt - 20.0 - slot[2]));
    let up_c = (up_b.1 + 0.3, up_b.1 + 0.3 + 1.6);
    let teeter = (up_c.1, up_c.1 + 1.2);
    let crouch = (teeter.1, teeter.1 + 0.6);
    let (ex, sy) = (xt + 22.0, gy as f32 - 2.0 * hb);
    let arc = |u: f32| -> (f32, f32) { (lerp(xt, ex, 1.0 - (1.0 - u) * (1.0 - u)), lerp(sy, gy as f32 + 6.0, u) - 4.0 * 8.0 * u * (1.0 - u)) };
    let fly = (crouch.1 + 0.2, crouch.1 + 0.2 + 3.0);
    let burrow = (fly.1 + 0.6, fly.1 + 0.6 + pace(ex - slot[2]));
    let pop = (burrow.1, burrow.1 + 0.8);
    let home_ab = (fly.1 + 1.6, fly.1 + 1.6 + pace(xt - slot[0]));
    let end = pop.1.max(home_ab.1) + 2.0;
    let n = (end * FPS) as usize;
    eprintln!("std dive: {n} frames ({end:.1} s)");
    for i in 0..n {
        let tt = i as f64 / FPS;
        let t = 100.0 + tt;
        draw_scene(&mut g, &mut cv, t);
        let u_of = |r: (f64, f64)| ((tt - r.0) / (r.1 - r.0)).clamp(0.0, 1.0) as f32;
        let a_px = sprite(&mut g, "dive-a", t);
        let b_px = sprite(&mut g, "dive-b", t);
        let c_px = sprite(&mut g, "dive-c", t);
        let ground = gy as f32;
        // A: hops out to the spot, holds the stack, hops home after the dive
        let (ax, ady) = if tt < home_ab.0 { hop(slot[0], xt, u_of(out_a)) } else { hop(xt, slot[0], u_of(home_ab)) };
        blit(&mut cv, &a_px, ax, ground + ady, 0, None);
        // B: hops out, climbs onto A, hops down and home after
        let (bx, bdy) = if tt < up_b.0 {
            hop(slot[1], xt - 10.0, u_of(out_b))
        } else if tt < home_ab.0 {
            let u = ease(u_of(up_b));
            let wob = if tt >= teeter.0 && tt < crouch.1 && flip(t, 0.3) { 1.0 } else { 0.0 };
            (lerp(xt - 10.0, xt, u) + wob, -hb * u - 2.0 * (std::f32::consts::PI * u).sin())
        } else {
            let u = u_of(home_ab);
            let (x, dy) = hop(xt, slot[1], u);
            (x, dy - hb * (1.0 - ease((u * 4.0).min(1.0))))
        };
        blit(&mut cv, &b_px, bx, ground + bdy, 0, None);
        // C: hops out, climbs to the top, teeters, crouches, flips in head first, burrows home
        if tt < fly.0 {
            let (cx, cdy) = if tt < up_c.0 {
                hop(slot[2], xt - 20.0, u_of(out_c))
            } else {
                let u = ease(u_of(up_c));
                let wob = if tt >= teeter.0 && tt < crouch.0 && !flip(t, 0.3) { 1.0 } else { 0.0 };
                let squat = if tt >= crouch.0 { 1.0 } else { 0.0 };
                (lerp(xt - 20.0, xt, u) - wob, -2.0 * hb * u - 3.0 * (std::f32::consts::PI * u).sin() + squat)
            };
            blit(&mut cv, &c_px, cx, ground + cdy, 0, None);
            if tt >= crouch.0 {
                // a little "!" over its head: here goes
                let (ex_, ey_) = (cx.round(), ground + cdy + top as f32 - 3.0);
                let ink = [40.0, 30.0, 30.0];
                for (dy, c) in [(-3.0, WHITE), (-2.0, WHITE), (0.0, WHITE)] {
                    cv.p(ex_, ey_ + dy, c);
                    cv.p(ex_ + 1.0, ey_ + dy, ink);
                }
            }
        } else if tt < fly.1 {
            let u = u_of(fly);
            let (x, y) = arc(u);
            let rot = if u < 0.2 { 0 } else { ((u - 0.2) / 0.5 * 2.0).floor().min(1.0) as i32 + 1 };
            let rot = if u > 0.7 { 2 } else { rot };
            blit(&mut cv, &c_px, x, y, rot, Some(gy));
        } else if tt >= burrow.0 && tt < burrow.1 {
            // the mound runs home along the soil, its flower poking up like a periscope
            let x = lerp(ex, slot[2], ease(u_of(burrow))).round();
            let peek = 5.0 + if flip(t, 0.35) { 1.0 } else { 0.0 };
            blit(&mut cv, &c_px, x, ground - peek - top as f32, 0, Some(gy - 1));
            // (a 5-px hump of turned soil with a lit top, a crumb or two behind it)
            for (dx, dy, c) in [
                (-2.0, 0.0, soil),
                (-1.0, -1.0, soil_lit),
                (0.0, -1.0, soil_lit),
                (1.0, -1.0, soil_lit),
                (2.0, 0.0, soil),
                (-1.0, 0.0, soil),
                (0.0, 0.0, soil),
                (1.0, 0.0, soil),
                (0.0, -2.0, soil),
            ] {
                cv.p(x + dx, ground + dy, c);
            }
            let back = if ex > slot[2] { 4.0 } else { -4.0 };
            if flip(t, 0.25) {
                cv.p(x + back, ground - 1.0, soil);
            }
        } else if tt >= pop.0 {
            // it pops up in its own slot, a happy wiggle
            let u = ease(u_of(pop));
            let rise = (1.0 - u) * (bot - top) as f32;
            blit(&mut cv, &c_px, slot[2], ground + rise, 0, Some(gy));
            // a sparkle over its head once it's up: ta-da
            let since = tt - pop.1 + 0.3;
            if (0.0..1.2).contains(&since) && flip(since, 0.3) {
                let (sx_, sy_) = (slot[2] + 5.0, ground + top as f32 - 2.0);
                for (dx, dy, c) in [
                    (0.0, 0.0, WHITE),
                    (-1.0, 0.0, [255.0, 220.0, 120.0]),
                    (1.0, 0.0, [255.0, 220.0, 120.0]),
                    (0.0, -1.0, [255.0, 220.0, 120.0]),
                    (0.0, 1.0, [255.0, 220.0, 120.0]),
                ] {
                    cv.p(sx_ + dx, sy_ + dy, c);
                }
            }
            if u < 1.0 {
                for (dx, k) in [(-5.0, 0.8), (5.0, 0.8), (-3.0, 0.6), (4.0, 0.6)] {
                    let yy = ground - 1.0 - (std::f32::consts::PI * u).sin() * 2.0;
                    cv.p(slot[2] + dx, yy.round(), mix(cv.get((slot[2] + dx) as i32, yy.round() as i32), soil_lit, k * (1.0 - u)));
                }
            }
        }
        // the puff of dirt where it went in: flecks thrown up and out, falling back
        let se = (tt - fly.1) as f32;
        if (0.0..1.6).contains(&se) {
            // a little crown of soil first (held steps), then the flecks
            let crown = [2.0, 4.0, 3.0, 1.0, 0.0][((se / 0.2) as usize).min(4)];
            for dx in -4i32..=4 {
                let hh = (crown * (1.0 - (dx.abs() as f32 - 2.5).abs() / 3.0)).round().max(0.0) as i32;
                for k in 1..=hh {
                    cv.p(ex + dx as f32, ground - k as f32, if k == hh { soil_lit } else { soil });
                }
            }
            for j in 0..12 {
                let side = if j % 2 == 0 { -1.0 } else { 1.0 };
                let ang = std::f32::consts::FRAC_PI_2 - side * (0.3 + 0.8 * (j / 2) as f32 / 5.0);
                let v0 = 10.0 + 3.0 * hs(j as f32, 2.3);
                let (dx, dy) = (ang.cos() * v0 * se, -ang.sin() * v0 * se + 9.0 * se * se);
                let (xx, yy) = ((ex + side + dx).round(), (ground - 1.0 + dy).round());
                if yy <= ground {
                    let k = (1.6 - se).min(1.0);
                    cv.p(xx, yy, mix(cv.get(xx as i32, yy as i32), if j % 3 == 0 { soil_lit } else { soil }, k));
                }
            }
            // the hole, a dark dimple that closes up
            if se < 1.2 {
                for dx in -2..=2 {
                    cv.p(ex + dx as f32, ground, mix(cv.get(ex as i32 + dx, gy), [40.0, 28.0, 20.0], 0.6 * (1.0 - se / 1.2)));
                }
            }
        }
        write(&dir, i, &cv);
    }
}

// ------------------------------------------------------------------ perched bees with some life
// CONCEPT ONLY: what a bee resting on a bed's post does while it sits there. Four options, each
// an 10 s loop of two bees on one bed's posts, HD and standard. `CONCEPT_OUT=dir cargo test
// --release concept_bee_idle -- --ignored` writes `dir/bee-hd/oN/` and `dir/bee-std/oN/`.

/// How a perched bee looks this frame.
#[derive(Clone, Copy, Default)]
struct BeeLook {
    /// 0 folded back, 1 up, 2 down (a flutter alternates 1 and 2)
    wings: u8,
    /// 0 open, 1 blink, 2 happy squint (^), 3 asleep (a low curve)
    eyes: u8,
    /// where the eye's glint sits: 0 ahead, 1 up, -1 down
    look: i8,
    /// 0 a small smile, 1 an "o"
    mouth: u8,
    /// px up (a breath, a hop)
    lift: f32,
    /// the antenna tips flick forward a pixel
    twitch: bool,
    /// a foreleg rubs its face (0 none, 1 and 2 the two poses)
    clean: u8,
}

/// An HD bee as `sprites::bee_spr` draws it, with a face and wings that can change.
fn idle_bee(cv: &mut Canvas, l: &Light, x: f32, y: f32, d: f32, b: BeeLook) {
    let y = y - b.lift;
    let (lx, ly, lz) = l.l3(x, y, 0.9);
    let mut s = Spr::new();
    let (x, y) = (x.round(), y.round());
    let body = hx(0xF8C650);
    let [sh, md, lt, _hi] = l.ramp4(body);
    let stripe = l.tone(hx(0x3a2616), 0.6, Some(0.7));
    for yy in -5..6i32 {
        for xx in -6..7i32 {
            let (dxn, dyn_) = (xx as f32 / 6.4, yy as f32 / 5.4);
            if dxn * dxn + dyn_ * dyn_ <= 1.0 {
                let nz = (1.0 - dxn * dxn - dyn_ * dyn_).max(0.0).sqrt();
                let diff = dxn * lx * d + dyn_ * ly + nz * lz;
                let mut c = if diff < 0.2 {
                    sh
                } else if diff < 0.6 {
                    md
                } else {
                    lt
                };
                if (xx == -4 || xx == -3 || xx == 0) && !(xx == 0 && yy.abs() > 3) {
                    c = if xx != 0 { stripe } else { mix(stripe, c, 0.2) };
                }
                s.p(x + xx as f32 * d, y + yy as f32, c);
            }
        }
    }
    s.p(x - 7.0 * d, y + 1.0, stripe);
    s.p(x - 8.0 * d, y + 1.0, stripe);
    let tw = if b.twitch { 1 } else { 0 };
    for (ox, oy) in [
        (3, -6),
        (4, -7),
        (4, -8),
        (5 + tw, -9),
        (6 + tw, -9),
        (5 + tw, -10),
        (6 + tw, -10),
        (1, -6),
        (1, -7),
        (0, -8),
        (0, -9),
        (-1 + tw, -9),
        (tw, -10),
        (-1 + tw, -10),
    ] {
        s.p(x + ox as f32 * d, y + oy as f32, stripe);
    }
    s.outline(lx * d, ly, hx(0x2a1a0c), 0.78, 0.42);
    // wings: folded back along the body, or up or down
    let wc = mix(WHITE, l.m.sky[3], 0.2);
    let wo = mix(wc, hx(0x5a6a8a), 0.7);
    let mut w = Spr::new();
    let (cxw, cyw, rw, rh) = match b.wings {
        1 => (-2.0f32, -8.0f32, 3.6f32, 2.6f32),
        2 => (-5.0, -6.0, 3.8, 2.2),
        _ => (-4.0, -7.0, 3.4, 1.8),
    };
    for yy in -4..5i32 {
        for xx in -5..6i32 {
            if (xx as f32 / rw).powi(2) + (yy as f32 / rh).powi(2) <= 1.0 {
                w.p(x + (cxw + xx as f32) * d, y + cyw + yy as f32, wc);
            }
        }
    }
    w.outline(0.0, -1.0, wo, 1.0, 1.0);
    // the face
    let e = hx(0x1a1410);
    match b.eyes {
        1 => {
            for ox in [3, 4] {
                s.over(x + ox as f32 * d, y - 1.0, e);
            }
        }
        2 => {
            for (ox, oy) in [(2, -1), (3, -2), (4, -2), (5, -1)] {
                s.over(x + ox as f32 * d, y + oy as f32, e);
            }
        }
        3 => {
            for (ox, oy) in [(2, -1), (3, 0), (4, 0), (5, -1)] {
                s.over(x + ox as f32 * d, y + oy as f32, e);
            }
        }
        _ => {
            for (ox, oy) in [(3, -2), (4, -2), (3, -1), (4, -1), (3, 0), (4, 0)] {
                s.over(x + ox as f32 * d, y + oy as f32, e);
            }
            let gy = match b.look {
                1 => -2.0,
                -1 => 0.0,
                _ => -1.0,
            };
            s.over(x + 4.0 * d, y + gy, WHITE);
        }
    }
    if b.mouth == 1 {
        for (ox, oy) in [(4, 2), (5, 2), (4, 3), (5, 3)] {
            s.over(x + ox as f32 * d, y + oy as f32, e);
        }
    } else {
        s.over(x + 4.0 * d, y + 2.0, e);
        s.over(x + 5.0 * d, y + 2.0, e);
    }
    let bl = mix(md, BLUSH, 0.75);
    s.over(x + 2.0 * d, y + 1.0, bl);
    s.over(x + d, y + 1.0, bl);
    // a foreleg up at its face
    if b.clean > 0 {
        let ly_ = if b.clean == 1 { 1.0 } else { 0.0 };
        for (ox, oy) in [(6.0, 2.0 + ly_), (7.0, 1.0 + ly_), (7.0, ly_)] {
            s.over(x + ox * d, y + oy, stripe);
        }
    }
    for (&(px, py), &c) in &w.px {
        if !s.px.contains_key(&(px, py)) {
            let a = if c != wc { 0.8 } else { 0.62 };
            let dst = Paint::read(cv, px, py);
            cv.pi(px, py, mix(dst, c, a));
        }
    }
    s.blit(cv, None, 1.0);
}

/// A tiny pink heart (HD px) over (x, y), `a` its opacity.
fn heart(cv: &mut Canvas, x: f32, y: f32, a: f32, px: f32) {
    let pink = [240.0, 110.0, 150.0];
    for (ox, oy) in [(-1i32, 0), (1, 0), (-2, 1), (-1, 1), (0, 1), (1, 1), (2, 1), (-1, 2), (0, 2), (1, 2), (0, 3), (-2, 0), (2, 0)] {
        if ox.abs() == 2 && oy == 0 {
            continue;
        }
        let (xx, yy) = (x + ox as f32 * px, y + oy as f32 * px);
        for i in 0..px as i32 {
            for j in 0..px as i32 {
                let (a1, b1) = (xx + i as f32, yy + j as f32);
                let dst = cv.get(a1 as i32, b1 as i32);
                cv.p(a1, b1, mix(dst, pink, a));
            }
        }
    }
}

/// A little "z" (HD: 3×3 px; standard: 1 px), drifting up and fading.
fn zee(cv: &mut Canvas, x: f32, y: f32, a: f32, big: bool) {
    let c = [240.0, 240.0, 255.0];
    let pts: &[(i32, i32)] = if big { &[(0, 0), (1, 0), (2, 0), (1, 1), (0, 2), (1, 2), (2, 2)] } else { &[(0, 0)] };
    for &(ox, oy) in pts {
        let (xx, yy) = (x + ox as f32, y + oy as f32);
        let dst = cv.get(xx as i32, yy as i32);
        cv.p(xx, yy, mix(dst, c, a));
    }
}

/// What option `o` does at `t` s for a bee with phase `ph` (s): its look, and any extra
/// (a heart, a z) to draw: (look, heart alpha, z (dx, dy, alpha)).
fn idle_plan(o: usize, t: f64, ph: f64, night: bool) -> (BeeLook, f32, Option<(f32, f32, f32)>) {
    let tt = t + ph;
    let mut b = BeeLook::default();
    let in_ = |p: f64, a: f64, b_: f64| (tt % p) >= a && (tt % p) < b_;
    if o == 4 || night {
        // asleep: eyes closed, a slow breath (a pixel, 2 s each way), z's drifting up
        b.eyes = 3;
        b.lift = if in_(4.0, 0.0, 2.0) { 1.0 } else { 0.0 };
        let zt = (tt % 3.0) as f32;
        let z = (zt < 2.4).then(|| (4.0 + zt * 2.5, -12.0 - zt * 6.0, (1.0 - zt / 2.4).min(zt * 3.0).min(1.0)));
        return (b, 0.0, z);
    }
    // 1: alive at rest: a breath (a pixel up and down every 1.6 s, held), a blink every 3.4 s,
    // an antenna flick every 5.2 s, a short flutter (2 beats) every 6.4 s
    b.lift = if in_(1.6, 0.0, 0.8) { 1.0 } else { 0.0 };
    b.eyes = if in_(3.4, 0.0, 0.2) { 1 } else { 0 };
    b.twitch = in_(5.2, 1.0, 1.3);
    if in_(6.4, 3.0, 3.8) {
        b.wings = if in_(0.4, 0.0, 0.2) { 1 } else { 2 };
    }
    let mut heart_a = 0.0;
    if o == 2 {
        // 2: curious: it watches the sprout beside it (glint toward it), and when that one
        // cheers (here every 10 s) a happy squint, a hop of joy, and a tiny heart floats up
        b.look = if in_(10.0, 0.0, 5.0) { -1 } else { 1 };
        if in_(10.0, 6.0, 8.0) {
            b.eyes = 2;
            b.mouth = 1;
            b.lift = if in_(10.0, 6.2, 6.6) { 2.0 } else { 0.0 };
            let k = ((tt % 10.0) - 6.0) as f32 / 2.0;
            heart_a = (k * 4.0).min(1.0) * (1.0 - k).min(0.5) * 2.0;
        }
    }
    if o == 3 {
        // 3: little actions in turn, one every few seconds (here all three in 12 s): a hop and
        // resettle; cleaning its face (a foreleg rubs, held steps); a big wing stretch
        let u = tt.rem_euclid(12.0);
        let k = if u < 3.5 {
            0
        } else if u < 8.0 {
            1
        } else {
            2
        };
        let u = u - [0.0, 0.5, 3.5][k];
        match k {
            0 if (1.0..2.2).contains(&u) => {
                let v = ((u - 1.0) / 1.2) as f32;
                b.lift = 4.0 * (std::f32::consts::PI * v).sin();
                b.wings = if v > 0.1 && v < 0.9 { if in_(0.4, 0.0, 0.2) { 1 } else { 2 } } else { 0 };
                b.eyes = if v > 0.8 { 2 } else { b.eyes };
            }
            1 if (1.5..3.9).contains(&u) => {
                b.clean = if in_(0.5, 0.0, 0.25) { 1 } else { 2 };
                b.eyes = 2;
            }
            2 if (5.0..6.6).contains(&u) => {
                b.wings = 1;
                b.mouth = 1;
                b.eyes = if (5.4..6.2).contains(&u) { 2 } else { 0 };
                b.lift = 1.0;
            }
            _ => {}
        }
    }
    (b, heart_a, None)
}

#[test]
#[ignore]
fn concept_bee_idle_hd() {
    let Ok(out) = std::env::var("CONCEPT_OUT") else { return };
    for (o, hour) in [(1usize, 14.0f64), (2, 14.0), (3, 14.0), (4, 23.2)] {
        let dir = format!("{out}/bee-hd/o{o}");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut sc = Sc::new("bee", 120, 24, hour, FPS as f32);
        let b = beds(&[("demo-lab", vec![("r1", St::Done, 1.0), ("r2", St::Run, 0.5)]), ("web-app", vec![("w1", St::Run, 0.6), ("w2", St::Done, 1.0)])]);
        for i in 0..8 {
            sc.frame(&b, 90.0 + i as f64 / FPS);
        }
        let lay = sc.hd.layer().expect("a layer");
        let geo = lay.geo.clone();
        let bed = geo.beds[1].clone();
        let gy = geo.gy as f32;
        let posts = [(bed.x0 as f32 + 2.0, 1.0f32, 0.0f64), (bed.x1 as f32 - 1.0, -1.0, 1.7)];
        let mood = super::rig::rig(hour, 1.0, false);
        let l = Light::new(mood, geo.w as f32, geo.horizon as f32);
        for i in 0..(12.0 * FPS) as usize {
            let t = 100.0 + i as f64 / FPS;
            sc.frame(&b, t);
            for &(px, d, ph) in &posts {
                let (look, heart_a, z) = idle_plan(o, t, ph, hour > 20.0);
                idle_bee(&mut sc.cv, &l, px, gy - 13.0, d, look);
                if heart_a > 0.0 {
                    let k = (((t + ph) % 10.0) - 6.0) as f32;
                    heart(&mut sc.cv, px + 3.0 * d, gy - 26.0 - 3.0 * k, heart_a, 1.0);
                }
                if let Some((dx, dy, a)) = z {
                    zee(&mut sc.cv, (px + dx * d).round(), (gy - 13.0 + dy).round(), a, true);
                }
            }
            write(&dir, i, &sc.cv);
        }
    }
}

#[test]
#[ignore]
fn concept_bee_idle_std() {
    use crate::ui::color::{BLUSH, SHADE, WHT, YEL};
    use crate::ui::garden::{Bed, Garden, SceneIn, Sprout};
    let Ok(out) = std::env::var("CONCEPT_OUT") else { return };
    for (o, hour) in [(1usize, 14.0f64), (2, 14.0), (3, 14.0), (4, 23.2)] {
        let dir = format!("{out}/bee-std/o{o}");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (w, h) = (160, 48);
        let mut g = Garden::new();
        g.tree_data = crate::ui::tree::TreeData::mock(0.4, 0.0);
        let mut cv = Canvas::new(w, h);
        let sp = |k: &str, x: i32, st: St| Sprout {
            key: k.into(),
            x,
            i: x as f32 * 0.37,
            st,
            frac: if st == St::Done { 1.0 } else { 0.5 },
            lbfgs: false,
            health: Default::default(),
        };
        let bed =
            |name: &str, x0, x1, s| Bed { name: name.into(), x0, x1, sprouts: s, bees_fly: 0, bees_rest: 0, idle: false, hidden: 0, lift: 0, calls: vec![] };
        let beds = [
            bed("demo-lab", 4, 35, vec![sp("r1", 8, St::Done), sp("r2", 23, St::Run)]),
            bed("web-app", 39, 70, vec![sp("w1", 43, St::Run), sp("w2", 58, St::Done)]),
        ];
        let si = |t: f64| SceneIn {
            t,
            hour,
            heat: 1.0,
            change_t: -9.0,
            mem: 0.4,
            disk: 0.4,
            disk_low: 0.0,
            cpu: 0.5,
            beds: &beds,
            weeds: [0.0; 3],
            right_x: w - 36,
            compact: false,
            fade: 1.0,
            season: Default::default(),
        };
        g.draw(&mut cv, &si(90.0));
        let gy = g.ground_y() as f32;
        // the second bed's two resting spots: on its left post, by its right post
        let spots = [(40.0f32, 1.0f32, 0.0f64), (66.0, -1.0, 1.7)];
        for i in 0..(12.0 * FPS) as usize {
            let t = 100.0 + i as f64 / FPS;
            g.draw(&mut cv, &si(t));
            for &(x, d, ph) in &spots {
                let (b, heart_a, z) = idle_plan(o, t, ph, hour > 20.0);
                // a resting bee, a little rounder than today's three pixels (5×3): a folded wing on
                // its back, a striped body and an eye at its front (a blink, a squint)
                let y = (gy - 3.0 - b.lift.min(3.0)).round();
                let fx = |k: f32| x + 2.0 + (k - 2.0) * d; // k: 0 tail .. 4 head
                let dk = mix(YEL, SHADE, 0.35);
                for (k, dy, c) in
                    [(0.0, 0.0, YEL), (1.0, 0.0, SHADE), (2.0, 0.0, YEL), (3.0, 0.0, YEL), (4.0, 0.0, YEL), (1.0, 1.0, dk), (2.0, 1.0, SHADE), (3.0, 1.0, dk)]
                {
                    cv.p(fx(k), y + dy, c);
                }
                let eye = match b.eyes {
                    1 | 3 => mix(YEL, SHADE, 0.45),
                    2 => mix(YEL, SHADE, 0.7),
                    _ => SHADE,
                };
                cv.p(fx(3.0), y, eye);
                if b.eyes == 2 || b.mouth == 1 {
                    cv.p(fx(4.0), y + 1.0, BLUSH);
                }
                // the wing: folded on its back (pale), up for a flick or a stretch
                let (wk, wy, wa) = match b.wings {
                    1 => (1.0, -2.0, 0.9),
                    2 => (0.5, -1.0, 0.9),
                    _ => (1.5, -1.0, 0.6),
                };
                for k in [wk, wk + 1.0] {
                    let (wx, wyy) = (fx(k).round(), y + wy);
                    let dst = cv.get(wx as i32, wyy as i32);
                    cv.p(wx, wyy, mix(dst, WHT, wa));
                }
                let (head, _) = (fx(4.0), fx(0.0));
                if b.clean > 0 {
                    cv.p(head + d, y - (b.clean as f32 - 1.0), SHADE);
                }
                if heart_a > 0.0 {
                    let k = (((t + ph) % 10.0) - 6.0) as f32;
                    let hy = (y - 4.0 - 2.0 * k).round();
                    for (ox, oy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
                        let dst = cv.get((x + 1.0 + ox) as i32, (hy + oy) as i32);
                        cv.p(x + 1.0 + ox, hy + oy, mix(dst, BLUSH, heart_a));
                    }
                }
                if let Some((dx, dy, a)) = z {
                    zee(&mut cv, (x + 1.0 + dx * 0.4 * d).round(), (y + dy * 0.35).round(), a, false);
                }
            }
            write(&dir, i, &cv);
        }
    }
}
