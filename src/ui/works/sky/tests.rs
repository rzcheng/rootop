//! What every sky keeps to, on the made-up crowd only.
use super::*;
use crate::ui::color::Palette;
use crate::ui::works::{Feed, Inputs, View, demo, draw as draw_works};
use ratatui::buffer::Buffer;

const T0: f64 = demo::EPOCH;
const SIZES: [(u16, u16); 6] = [(120, 38), (128, 72), (160, 60), (200, 53), (240, 66), (276, 75)];

/// One frame `t` seconds into the demo: `n` agents over `projects` projects, `wait` of them waiting.
fn frame(v: &mut View, size: (u16, u16), hd: bool, t: f64, crowd: (usize, usize, usize), calm: bool) -> Buffer {
    strained(v, size, hd, t, crowd, calm, 1.0)
}
/// The same with the machine under this much strain (0 to 3).
fn strained(v: &mut View, (w, h): (u16, u16), hd: bool, t: f64, (n, projects, wait): (usize, usize, usize), calm: bool, heat: f32) -> Buffer {
    let now = T0 + t;
    let mut c = demo::crowd(now);
    demo::set_agents(&mut c, n);
    demo::set_waiters(&mut c.0, wait, now);
    demo::set_projects(&mut c, Some(projects), None, now);
    let k = if hd { 2 } else { 1 };
    let z = crate::ui::works::scene_size(w, h, Some((hd, 1))).expect("room for the scene");
    let mut garden = Canvas::new(w as i32 * 2 * k, z.garden_rows() * 4 * k);
    garden.px.iter_mut().for_each(|p| *p = [70.0, 110.0, 170.0]);
    let pal = Palette { truecolor: true, light: false };
    let area = Rect { x: 0, y: 0, width: w, height: h };
    let mut buf = Buffer::empty(area);
    let inp = Inputs {
        feed: Feed { sessions: &c.0, page: &c.1, projects: &c.2, total: &c.3, now },
        t,
        calm,
        graphics: true,
        hd,
        show_cost: true,
        machine: String::new(),
        mach: crate::ui::works::demo_mach(t, heat),
        garden: Some(&garden),
        hour: 13.6,
        ground: Some((hd, 1)),
        busy: crate::ui::works::play::Busy::demo(1.0),
        quiet: crate::ui::works::QUIET,
    };
    let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
    draw_works(&mut p, &inp, v);
    buf
}

fn view(kind: Kind) -> View {
    let mut v = View::default();
    v.sky.kind = kind;
    v
}

/// Every project has a sign, or is counted in "+n more"; signs keep clear of each other, of the
/// list and of the leaflings.
fn signs(kind: Kind) {
    let mut bad = vec![];
    for size in SIZES {
        for hd in [false, true] {
            for (n, projects, wait) in [(1, 1, 0), (14, 4, 2), (14, 5, 3), (30, 8, 4)] {
                let mut v = view(kind);
                for step in 0..6 {
                    frame(&mut v, size, hd, 30.0 + step as f64 * 11.0, (n, projects, wait), false);
                    let (floor, list, out) = &v.sky_out;
                    let at = format!("{kind:?} {size:?} hd {hd} {projects} projects, step {step}");
                    let r: Vec<Rect> = out.signs.iter().map(|s| s.0).collect();
                    if r.len() + out.more != projects {
                        bad.push(format!("{at}: {} signs and {} more", r.len(), out.more));
                    }
                    if size.0 >= 160 && r.len() < projects.min(5) {
                        bad.push(format!("{at}: only {} signs", r.len()));
                    }
                    for (i, a) in r.iter().enumerate() {
                        if r[i + 1..].iter().any(|b| a.intersects(*b)) {
                            bad.push(format!("{at}: signs {i} overlap: {r:?}"));
                        }
                        if a.intersects(*list) {
                            bad.push(format!("{at}: a sign under the list: {a:?} {list:?}"));
                        }
                        if (a.y + a.height) as i32 * 4 > *floor {
                            bad.push(format!("{at}: a sign under the floor ({floor} px): {a:?}"));
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad[..bad.len().min(40)].join("\n"));
}

/// Calm: the picture holds still. Otherwise nothing in the sky jumps: from a frame to the next (an
/// eighth of a second) only a small part of it changes, also as turns finish.
fn steady(kind: Kind) {
    for hd in [false, true] {
        let mut v = view(kind);
        frame(&mut v, (160, 60), hd, 30.0, (14, 4, 2), true);
        let a = v.art.px.clone();
        frame(&mut v, (160, 60), hd, 30.4, (14, 4, 2), true);
        assert!(a == v.art.px, "{kind:?} hd {hd}: calm, and it moves");
        let mut v = view(kind);
        let (mut last, mut worst) = (vec![], (0.0f32, 0.0));
        let rows = (v.sky_out.0.max(60) * if hd { 2 } else { 1 }) as usize;
        for i in 0..480 {
            let t = 30.0 + i as f64 / 8.0;
            frame(&mut v, (160, 60), hd, t, (14, 4, 2), false);
            let sky = &v.art.px[..rows * v.art.w as usize];
            if !last.is_empty() {
                let n = sky.iter().zip(&last).filter(|(a, b): &(&[f32; 3], &[f32; 3])| (0..3).any(|c| (a[c] - b[c]).abs() > 24.0)).count();
                let f = n as f32 / sky.len() as f32;
                if f > worst.0 {
                    worst = (f, t);
                }
            }
            last = sky.to_vec();
        }
        println!("{kind:?} hd {hd}: at most {:.1}% of the sky changes in a frame (at {:.2} s)", worst.0 * 100.0, worst.1);
        assert!(worst.0 < 0.06, "{kind:?} hd {hd}: {:.1}% of the sky changes at once at {:.2} s", worst.0 * 100.0, worst.1);
    }
}

macro_rules! sky_tests {
    ($($m:ident $k:ident),*) => {$(
        mod $m {
            #[test]
            fn signs() { super::signs(super::Kind::$k) }
            #[test]
            fn steady() { super::steady(super::Kind::$k) }
        }
    )*};
}
sky_tests!(islands Islands);

/// While the sky's light goes on changing each island has its turn at it, one a frame.
#[test]
fn no_island_is_left_in_an_old_light() {
    let mut v = view(Kind::Islands);
    for i in 0..40 {
        let t = 30.0 + i as f64 / 16.0;
        strained(&mut v, (200, 53), false, t, (14, 5, 2), false, 1.0 + i as f32 / 20.0);
        assert!(v.sky.isles.behind(t) < 5.5 / 16.0, "frame {i}: one was painted {:.2} s ago", v.sky.isles.behind(t));
    }
}

/// Short of room an island's sign gives up the count, not the name.
#[test]
fn a_sign_keeps_its_name() {
    for hd in [false, true] {
        let mut v = view(Kind::Islands);
        let buf = frame(&mut v, (132, 56), hd, 30.0, (14, 4, 0), false);
        assert_eq!(v.sky_out.2.signs.len(), 4);
        for (r, _) in &v.sky_out.2.signs {
            // (under the top line)
            let words: String = (r.x..r.x + r.width).map(|x| buf[(x, r.y + 1)].symbol()).collect();
            assert!(v.projects.iter().any(|p| words.contains(p.as_str())), "hd {hd}: {words:?}");
        }
    }
}

/// With one project in focus (`f`) the others' islands and signs step back, and come back after it.
#[test]
fn the_others_step_back_for_the_one_in_focus() {
    let mut v = view(Kind::Islands);
    let bright = |v: &View, r: Rect| {
        let (x0, x1) = (r.x as usize * 4, (r.x + r.width) as usize * 4);
        // (a sign's upper rim)
        let row = &v.art.px[(r.y as usize * 8 - 1) * v.art.w as usize..][x0 + 4..x1 - 4];
        row.iter().map(|c| c[0] + c[1] + c[2]).sum::<f32>() / row.len() as f32
    };
    let at = |v: &mut View, t: f64| {
        frame(v, (160, 60), true, t, (14, 4, 0), false);
        v.sky_out.2.signs.iter().map(|s| bright(v, s.0)).collect::<Vec<_>>()
    };
    let all = at(&mut v, 30.0);
    v.focus = Some(v.projects[0].clone());
    at(&mut v, 30.1);
    let one = at(&mut v, 31.0);
    assert_eq!((all.len(), one.len()), (4, 4));
    let dim = one.iter().zip(&all).filter(|(a, b)| **a < **b * 0.75).count();
    assert_eq!(dim, 3, "{all:?} to {one:?}");
    v.focus = None;
    at(&mut v, 31.1);
    let back = at(&mut v, 32.0);
    assert!(back.iter().zip(&all).all(|(a, b)| (a - b).abs() < 6.0), "{all:?} to {back:?}");
}

#[test]
fn the_choice_goes_round() {
    let mut s = Sky::default();
    for k in Kind::ALL {
        assert_eq!(s.kind, k);
        assert_eq!(Kind::of(k.name()), Some(k));
        s.turn();
    }
    assert_eq!(s.kind, Kind::default());
}

/// What each sky adds to a frame (ignored): `cargo test --release sky_bench -- --ignored --nocapture`
#[test]
#[ignore]
fn sky_bench() {
    for size in [(120, 38), (200, 53), (276, 75)] {
        for hd in [false, true] {
            let mut base = 0.0;
            for kind in Kind::ALL {
                let mut v = view(kind);
                let mut ms = vec![];
                for i in 0..120 {
                    let t0 = std::time::Instant::now();
                    frame(&mut v, size, hd, 30.0 + i as f64 / 8.0, (14, 4, 2), false);
                    ms.push(t0.elapsed().as_secs_f64() * 1000.0);
                }
                ms.sort_by(f64::total_cmp);
                let (mid, top) = (ms[60], ms[117]);
                if kind == Kind::Garden {
                    base = mid;
                }
                println!("BENCH {size:?} {} {:8} median {mid:5.2} ms (+{:.2}), 98% {top:5.2}", if hd { "HD " } else { "std" }, kind.name(), mid - base);
            }
        }
    }
}
