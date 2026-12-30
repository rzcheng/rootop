//! Golden-frame harness (tests only): drives `--demo` on a simulated clock with a fixed synthetic
//! machine snapshot, draws every frame exactly like the live loop, and hashes what reaches the
//! terminal: the text buffer (half blocks, labels, pills) and, in graphics mode, the scene as the
//! 8-bit RGB the kitty path upscales. Two runs of unchanged code give identical hashes, so a
//! drawing optimisation is accepted only if every frame of every case still matches.
//!
//! Record a baseline, change the code, then compare:
//!   GOLDEN_OUT=/tmp/base.txt cargo test --release golden -- --ignored --nocapture
//!   GOLDEN_OUT=/tmp/new.txt  cargo test --release golden -- --ignored --nocapture
//!   diff /tmp/base.txt /tmp/new.txt   (empty = pixel-identical)
//! `GOLDEN_PNG=DIR` also writes a PNG of each case's frames listed in `GOLDEN_FRAMES` (e.g. "0,600").

use super::*;
use crate::collect::Snapshot;
use std::hash::{Hash, Hasher};

const FPS: f64 = 12.0;
const SECS: f64 = 100.0; // a full 96 s demo cycle: every strain level, memory and disk state, events

pub(super) fn snapshot(when: f64) -> Snapshot {
    Snapshot {
        when,
        cores: vec![0.35, 0.4, 0.3, 0.45, 0.8, 0.85, 0.7, 0.9, 0.75, 0.6, 0.65, 0.95],
        n_e: 4,
        machine: 0.55,
        user_cpu: 600.0,
        mem: crate::sys::Mem {
            total: 24 << 30,
            app: 6 << 30,
            wired: 3 << 30,
            compressed: 10 << 30,
            cached: 3 << 30,
            free: 700 << 20,
            swap_used: 6 << 30,
            pressure: 0,
            swapin_bytes: 10 << 30,
            swapout_bytes: 19 << 30,
            compressions: 495_000_000,
        },
        gpu: Some(14.0),
        net: (3.8e6, 1.4e6),
        thermal: 1,
        load: 9.5,
        nprocs: 620,
        uptime: 76_000.0,
        ..Default::default()
    }
}

/// A fixed instant at the given local hour (so day and night phases are both covered).
pub(super) fn when_at(hour: f64) -> f64 {
    let base = 1_790_000_000.0;
    let h = crate::fmt::local_hour(base);
    base - h * 3600.0 + hour * 3600.0
}

fn fnv(bytes: &[u8], mut h: u64) -> u64 {
    for c in bytes.chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(w)).wrapping_mul(0x100000001b3).rotate_left(29);
    }
    h
}

/// The scene exactly as the kitty path quantises it.
fn scene_hash(cv: &Canvas) -> u64 {
    let mut b = Vec::with_capacity(cv.px.len() * 3);
    for p in &cv.px {
        b.push(p[0].clamp(0.0, 255.0) as u8);
        b.push(p[1].clamp(0.0, 255.0) as u8);
        b.push(p[2].clamp(0.0, 255.0) as u8);
    }
    fnv(&b, 0xcbf29ce484222325 ^ ((cv.w as u64) << 32 | cv.h as u64))
}

/// One data tick, in the live loop's order, on the synthetic snapshot.
pub(super) fn sim_tick(app: &mut App, cols: u16, when: f64) {
    sim_tick_with(app, cols, when, &mut |_| {});
}

/// [`sim_tick`] with `act` run right after the demo acts (a scenario's data overrides).
pub(super) fn sim_tick_with(app: &mut App, cols: u16, when: f64, act: &mut dyn FnMut(&mut App)) {
    app.m.tick_with(snapshot(when));
    app.refresh_tokens();
    if app.fs_at < 0.0 {
        app.fs = crate::sys::Fs { total: 500_000_000_000, free: 155_000_000_000 };
        app.disk_s = app.fs.free as f32 / app.fs.total as f32;
        app.fs_at = app.t;
        app.m.disk_free_frac = app.disk_s;
    }
    app.act_demo();
    act(app);
    app.settle_tick(cols as i32);
    app.tick_at = app.t;
    let keep: Vec<String> = app.beds.iter().flat_map(|b| b.sprouts.iter().map(|s| s.key.clone())).collect();
    let keep_ref: Vec<&str> = keep.iter().map(|s| s.as_str()).collect();
    app.garden.forget(&keep_ref);
}

fn run_case(cols: u16, rows: u16, graphics: bool, view: usize, hour: f64, out: &mut String, png: Option<(&str, &[usize])>) {
    run_case_hd(cols, rows, graphics, false, view, hour, out, png);
}

/// HD: a case drawn as the Sky Garden (a Retina-sized cell, `garden_density = "hd"`).
#[allow(clippy::too_many_arguments)]
fn run_case_hd(cols: u16, rows: u16, graphics: bool, hd: bool, view: usize, hour: f64, out: &mut String, png: Option<(&str, &[usize])>) {
    DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
    let cfg = Config { graphics: "auto".into(), ..Default::default() };
    let mut app = App::new(cfg, Some(view));
    app.view = view - 1;
    if graphics {
        app.caps = if hd {
            kitty::Caps { graphics: true, cell_w: 14, cell_h: 34, hd: true }
        } else {
            kitty::Caps { graphics: true, cell_w: 8, cell_h: 17, hd: false }
        };
    }
    app.hd.sync = true; // (layers are built at once: every frame is deterministic)
    // (the week scene stands still: it would hide what the garden's frames cost and draw)
    app.garden.extras.on.week = false;
    app.term = (cols, rows);
    let mut term = Terminal::new(ratatui::backend::TestBackend::new(cols, rows)).unwrap();
    let base = when_at(hour);
    let name = format!("{cols}x{rows} {}{} v{view} h{hour:.0}", if graphics { "kitty" } else { "blocks" }, if hd { " HD" } else { "" });
    let n = (SECS * FPS) as usize;
    let mut next_tick = 0.0;
    let mut agg = 0xcbf29ce484222325u64;
    for k in 0..n {
        app.t = k as f64 / FPS;
        if app.t >= next_tick - 1e-9 {
            let when = base + app.t;
            sim_tick(&mut app, cols, when);
            next_tick += if app.m.ticks == 1 { 0.7 } else { app.tick_secs };
        }
        app.ease((1.0 / FPS) as f32);
        app.vals.get_mut().frame((1.0 / FPS) as f32, app.t, false);
        app.garden_rect = None;
        app.disk.tower_rect = None;
        term.draw(|f| views::draw(f, &mut app)).unwrap();
        let mut h = std::hash::DefaultHasher::new();
        term.backend().buffer().hash(&mut h);
        let bh = h.finish();
        if hd && std::env::var("GOLDEN_BEDS").is_ok_and(|v| v.parse::<usize>().ok() == Some(k)) {
            for b in &app.beds {
                eprintln!("bed {} x0={} x1={} lift={} n={}", b.name.len(), b.x0, b.x1, b.lift, b.sprouts.len());
            }
        }
        let mut sh = if graphics && app.garden_rect.is_some() { scene_hash(&app.cv) } else { 0 };
        if view == 6 {
            // the token page's jars (graphics: the pictures the kitty path sends)
            let art = &app.tokv.art;
            for (cv, at) in [(&art.jar, art.jar_at), (&art.shelf, art.shelf_at)] {
                if at.is_some() {
                    sh = fnv(&scene_hash(cv).to_le_bytes(), sh);
                }
            }
        }
        agg = fnv(&[bh.to_le_bytes(), sh.to_le_bytes()].concat(), agg);
        out.push_str(&format!("{name} f{k:04} {bh:016x} {sh:016x}\n"));
        if let Some((dir, frames)) = png
            && frames.contains(&k)
        {
            let imgs: Vec<(&Canvas, Rect)> = app.garden_rect.filter(|_| graphics).map(|r| (&app.cv, r)).into_iter().collect();
            let path = format!("{dir}/{}_f{k:04}.png", name.replace(' ', "_"));
            let _ = crate::render::buffer_png_with(&path, term.backend().buffer(), &imgs);
        }
    }
    eprintln!("{name}: {n} frames, digest {agg:016x}");
}

/// HD: the Disk view's tree panel is the Sky Garden's Guardian at 4×8 px a cell (the
/// standard look keeps its own close-up): it draws, fills the panel, keeps its world apart from
/// the garden strip's, and reads at every hour and strain. `DISK_PNG=dir` writes the views.
#[test]
fn hd_the_disk_view_draws_its_tree_in_hd() {
    for (cols, rows, hd) in [(160u16, 50u16, true), (160, 50, false), (90, 70, true)] {
        DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
        let cfg = Config { graphics: "auto".into(), ..Default::default() };
        let mut app = App::new(cfg, Some(5));
        app.view = 4;
        app.caps = kitty::Caps { graphics: true, cell_w: 14, cell_h: 34, hd };
        app.disk.hd.sync = true;
        app.term = (cols, rows);
        let mut term = Terminal::new(ratatui::backend::TestBackend::new(cols, rows)).unwrap();
        let base = when_at(13.0);
        let mut next_tick = 0.0;
        for k in 0..24 {
            app.t = k as f64 / FPS;
            if app.t >= next_tick - 1e-9 {
                let when = base + app.t;
                sim_tick(&mut app, cols, when);
                next_tick += if app.m.ticks == 1 { 0.7 } else { app.tick_secs };
            }
            app.ease((1.0 / FPS) as f32);
            app.garden_rect = None;
            app.disk.tower_rect = None;
            term.draw(|f| views::draw(f, &mut app)).unwrap();
        }
        let r = app.disk.tower_rect.expect("the tree panel is drawn");
        let cv = &app.disk.tower;
        let (pxc, pyr) = if hd { (4, 8) } else { (2, 4) };
        assert_eq!((cv.w, cv.h), (r.width as i32 * pxc, r.height as i32 * pyr), "{cols}x{rows} hd={hd}: the panel's scene fills it");
        // something of a tree: plenty of distinct colours, not one flat fill
        let mut cols_seen = std::collections::HashSet::new();
        for p in &cv.px {
            cols_seen.insert(p.map(|v| v.clamp(0.0, 255.0) as u8));
        }
        assert!(cols_seen.len() > 200, "{cols}x{rows} hd={hd}: only {} colours", cols_seen.len());
        if hd {
            // its own world, apart from the garden strip's (the strip isn't drawn on this view)
            assert!(app.disk.hd.layer().is_some(), "the panel built its own layer");
        }
        if let Ok(dir) = std::env::var("DISK_PNG") {
            let imgs: Vec<(&Canvas, Rect)> = vec![(&app.disk.tower, r)];
            let _ = crate::render::buffer_png_with(&format!("{dir}/disk_{cols}x{rows}_{}.png", if hd { "hd" } else { "std" }), term.backend().buffer(), &imgs);
        }
    }
}

#[test]
#[ignore]
fn golden_frames() {
    let png_dir = std::env::var("GOLDEN_PNG").ok();
    let frames: Vec<usize> = std::env::var("GOLDEN_FRAMES").ok().map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    let mut out = String::new();
    let t0 = std::time::Instant::now();
    for &(cols, rows) in &[(80u16, 24u16), (120, 40), (80, 60), (200, 60)] {
        for graphics in [false, true] {
            for hour in [13.0, 23.0] {
                run_case(cols, rows, graphics, 3, hour, &mut out, png_dir.as_deref().map(|d| (d, frames.as_slice())));
            }
        }
    }
    // the land filled at every size (A2): a big kitty landscape and a big portrait
    run_case(240, 60, true, 3, 13.0, &mut out, png_dir.as_deref().map(|d| (d, frames.as_slice())));
    for graphics in [false, true] {
        run_case(100, 70, graphics, 3, 13.0, &mut out, png_dir.as_deref().map(|d| (d, frames.as_slice())));
    }
    // HD: the Sky Garden at 240×60 on a Retina-sized cell, by day, at dusk and at night
    for hour in [13.0, 18.4, 23.0] {
        run_case_hd(240, 60, true, true, 3, hour, &mut out, png_dir.as_deref().map(|d| (d, frames.as_slice())));
    }
    // the garden over the other two garden views
    for view in [1, 2] {
        for graphics in [false, true] {
            run_case(120, 40, graphics, view, 19.0, &mut out, None);
        }
    }
    // the token page (its numbers glide after each publish; jars as pictures in graphics mode)
    for &(cols, rows) in &[(120u16, 40u16), (60, 50)] {
        for graphics in [false, true] {
            run_case(cols, rows, graphics, 6, 13.0, &mut out, None);
        }
    }
    eprintln!("golden: {:.1}s", t0.elapsed().as_secs_f64());
    if let Ok(p) = std::env::var("GOLDEN_OUT") {
        std::fs::write(&p, out).unwrap();
    }
}

// ---------------------------------------------------------------- motion: rewind enter / exit

/// Entering Rewind and leaving it crossfade: no frame changes more than a few pixels hard
/// against the one before it (a snap to the past, or back, changes hundreds), and on the way back
/// the eased strain is already live. (Clusters are not used here: a crossfade over a sprout's
/// glance blends two poses, which reads as unmatched colours without being a jump.)
#[test]
fn rewind_enter_and_exit_crossfade() {
    DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
    let (cols, rows) = (120u16, 40u16);
    let mut app = App::new(Config::default(), Some(3));
    app.view = 2;
    app.term = (cols, rows);
    // (its limit is the ambient change before it: no shower, no season's turn in there)
    app.garden.extras.on = Default::default();
    let mut term = Terminal::new(ratatui::backend::TestBackend::new(cols, rows)).unwrap();
    let base = when_at(13.0);
    let mut next_tick = 0.0;
    let mut prev: Option<Canvas> = None;
    let (enter, exit) = (30.0, 33.0);
    // the app's ambient rate (the harness's 12 fps steps a 0.4 s crossfade too coarsely)
    let fps = 16.0;
    let (mut checked, mut worst, mut ambient) = (0, 0, 0);
    for k in 0..(35.0 * fps) as usize {
        app.t = k as f64 / fps;
        if app.t >= next_tick - 1e-9 {
            let when = base + app.t;
            sim_tick(&mut app, cols, when);
            rewind::tick(&mut app); // (the live loop's journal step)
            next_tick += if app.m.ticks == 1 { 0.7 } else { app.tick_secs };
        }
        if (app.t - enter).abs() < 1e-6 {
            rewind::key(&mut app, KeyCode::Char('['));
            assert!(app.rw.on, "rewound");
        }
        if (app.t - exit).abs() < 1e-6 {
            rewind::key(&mut app, KeyCode::Char('\\'));
            assert!(!app.rw.on);
            assert_eq!(app.heat, app.level as f32, "the strain is live under the fade back");
        }
        app.ease((1.0 / fps) as f32);
        app.garden_rect = None;
        term.draw(|f| views::draw(f, &mut app)).unwrap();
        let near = |t0: f64| (t0 - 1.0 / fps..t0 + 1.0).contains(&app.t);
        if let Some(a) = &prev
            && a.w == app.cv.w
            && a.h == app.cv.h
        {
            let hard = a.px.iter().zip(&app.cv.px).filter(|(p, q)| (0..3).any(|i| (p[i] - q[i]).abs() > 70.0)).count();
            if (20.0..enter - 0.2).contains(&app.t) {
                ambient = ambient.max(hard); // the live garden's own motion (bees' wings, blinks)
            } else if near(enter) || near(exit) {
                worst = worst.max(hard);
                assert!(
                    hard <= ambient + 8,
                    "rewind {}: {hard} px changed hard at t={:.2} (ambient {ambient})",
                    if app.t < exit { "enter" } else { "exit" },
                    app.t
                );
                checked += 1;
            }
        }
        let mut c = Canvas::new(app.cv.w, app.cv.h);
        c.px.copy_from_slice(&app.cv.px);
        prev = Some(c);
    }
    assert!(checked >= 20, "checked {checked} frames");
    eprintln!("rewind enter/exit: at most {worst} px changed hard in a frame (live motion alone: {ambient})");
}

// ---------------------------------------------------------------- stage profiler (tests only)

thread_local! {
    static STAGES: std::cell::RefCell<Vec<(&'static str, f64, u64)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Accumulates wall time per named stage of a frame (`Garden::draw` marks its stages).
pub struct Prof(std::time::Instant);
impl Prof {
    pub fn start() -> Self {
        Prof(std::time::Instant::now())
    }
    pub fn mark(&mut self, name: &'static str) {
        let now = std::time::Instant::now();
        let dt = now.duration_since(self.0).as_secs_f64();
        self.0 = now;
        add(name, dt);
    }
}
fn add(name: &'static str, dt: f64) {
    STAGES.with(|s| {
        let mut s = s.borrow_mut();
        match s.iter_mut().find(|e| e.0 == name) {
            Some(e) => {
                e.1 += dt;
                e.2 += 1;
            }
            None => s.push((name, dt, 1)),
        }
    });
}

/// Per-stage frame cost for the live loop's whole frame: garden stages, the rest of the view,
/// and the kitty path (8-bit conversion + tile hash, upscale + shared memory).
/// `cargo test --release golden::profile -- --ignored --nocapture`
#[test]
#[ignore]
fn profile() {
    // (HD: 240×60 on a Retina-sized cell, standard and HD paired)
    for &(cols, rows, graphics, hd) in &[
        (80u16, 24u16, false, false),
        (120, 40, false, false),
        (120, 40, true, false),
        (80, 60, true, false),
        (200, 55, true, false),
        (240, 60, true, false),
        (240, 60, true, true),
    ] {
        STAGES.with(|s| s.borrow_mut().clear());
        DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
        let mut app = App::new(Config::default(), Some(3));
        app.view = 2;
        app.garden.extras.on.week = false; // (a still scene would flatter the average)
        if graphics {
            app.caps = if cols >= 240 {
                kitty::Caps { graphics: true, cell_w: 14, cell_h: 34, hd }
            } else {
                kitty::Caps { graphics: true, cell_w: 8, cell_h: 17, hd: false }
            };
        }
        app.term = (cols, rows);
        let mut term = Terminal::new(ratatui::backend::TestBackend::new(cols, rows)).unwrap();
        let mut kg = kitty::Kitty::new(app.caps, 7390);
        let base = when_at(13.0);
        let n = (SECS * FPS) as usize;
        let mut next_tick = 0.0;
        let mut sink: Vec<u8> = Vec::new();
        for k in 0..n {
            app.t = k as f64 / FPS;
            if app.t >= next_tick - 1e-9 {
                let when = base + app.t;
                sim_tick(&mut app, cols, when);
                next_tick += if app.m.ticks == 1 { 0.7 } else { app.tick_secs };
            }
            let t0 = std::time::Instant::now();
            app.ease((1.0 / FPS) as f32);
            app.garden_rect = None;
            add("ease", t0.elapsed().as_secs_f64());
            let t1 = std::time::Instant::now();
            let mut fr = None;
            term.draw(|f| {
                views::draw(f, &mut app);
                fr = Some(t1.elapsed().as_secs_f64());
            })
            .unwrap();
            add("view (incl. garden)", fr.unwrap());
            add("ratatui diff+flush", t1.elapsed().as_secs_f64() - fr.unwrap());
            if let Some(r) = app.garden_rect.filter(|_| graphics) {
                let t2 = std::time::Instant::now();
                sink.clear();
                kg.show(&mut sink, &app.cv, r).unwrap();
                add("kitty send", t2.elapsed().as_secs_f64());
                unlink_sent(&sink);
            }
        }
        let mut rows_out: Vec<(&'static str, f64, u64)> = STAGES.with(|s| s.borrow().clone());
        let garden: f64 = rows_out
            .iter()
            .filter(|r| {
                !["ease", "view (incl. garden)", "kitty send", "ratatui diff+flush"].contains(&r.0) && !r.0.starts_with("strip") && !r.0.starts_with("kitty:")
            })
            .map(|r| r.1)
            .sum();
        rows_out.push(("= garden total", garden, n as u64));
        eprintln!("\n{cols}x{rows} {}{} — µs per frame over {n} frames:", if graphics { "kitty" } else { "half-block" }, if hd { " HD" } else { "" });
        for (name, t, _) in rows_out {
            eprintln!("  {name:<22} {:>8.1}", t / n as f64 * 1e6);
        }
        if hd {
            let p = super::hd::scene::PROF.with(|p| std::mem::take(&mut *p.borrow_mut()));
            let mut counts: Vec<(&str, usize)> = vec![];
            let mut sums: Vec<(&str, f64)> = vec![];
            for (k, v) in &p {
                if k.starts_with("rebuild") || *k == "first" {
                    match counts.iter_mut().find(|c| c.0 == *k) {
                        Some(c) => c.1 += 1,
                        None => counts.push((k, 1)),
                    }
                } else {
                    match sums.iter_mut().find(|c| c.0 == *k) {
                        Some(c) => c.1 += v,
                        None => sums.push((k, *v)),
                    }
                }
            }
            for (k, v) in sums {
                eprintln!("  hd {k:<19} {:>8.1}", v / n as f64 * 1e6);
            }
            eprintln!("  hd layer builds: {counts:?}");
        }
    }
}

/// What the Works sends (ignored): for each size and look the cells that change a frame, the cells
/// sent for them and in how many images, and a map of how often each cell changes (0 to 9: tenths
/// of the frames; a dot: never). `WORKS_HOUR=h` sets the hour, `WORKS_SECS=s` how long.
/// `cargo test --release golden::works_churn -- --ignored --nocapture`
#[test]
#[ignore]
fn works_churn() {
    let num = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (hour, secs) = (num("WORKS_HOUR", 13.0), num("WORKS_SECS", 20.0));
    for (cols, rows, hd) in [(200u16, 53u16, true), (200, 53, false), (120, 38, true)] {
        DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
        let mut app = App::new(Config::default(), Some(8));
        app.view = WORKS;
        app.caps = kitty::Caps { graphics: true, cell_w: 14, cell_h: 34, hd };
        app.term = (cols, rows);
        let mut term = Terminal::new(ratatui::backend::TestBackend::new(cols, rows)).unwrap();
        let mut kg = kitty::Kitty::patched(app.caps, 7391);
        let (base, fps, warm) = (when_at(hour), 24.0, 8.0);
        let (mut next_tick, mut n) = (0.0, 0usize);
        let (mut dirty, mut sent, mut imgs, mut whole, mut up) = (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut often = vec![0u32; cols as usize * rows as usize];
        let (mut cpu, mut kcpu) = (0.0, 0.0);
        for k in 0..((secs + warm) * fps) as usize {
            app.t = k as f64 / fps;
            if app.t >= next_tick - 1e-9 {
                let when = base + app.t;
                sim_tick(&mut app, cols, when);
                next_tick += if app.m.ticks == 1 { 0.7 } else { app.tick_secs };
            }
            app.ease((1.0 / fps) as f32);
            app.garden_rect = None;
            let c0 = thread_cpu();
            term.draw(|f| views::draw(f, &mut app)).unwrap();
            let c1 = thread_cpu();
            let r = app.works.art_at.expect("the scene");
            let mut sink = vec![];
            kg.show(&mut sink, &app.works.art, r).unwrap();
            let c2 = thread_cpu();
            unlink_sent(&sink);
            if app.t < warm {
                continue;
            }
            up += kg.up();
            (n, cpu, kcpu) = (n + 1, cpu + c1 - c0, kcpu + c2 - c1);
            for (o, d) in often.iter_mut().zip(kg.changed()) {
                *o += *d as u32;
                dirty += *d as usize;
            }
            let s = String::from_utf8_lossy(&sink).to_string();
            for p in s.split("a=T,").skip(1) {
                let f = |k: &str| p.split([',', ';']).find_map(|f| f.strip_prefix(k)).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
                let cells = f("c=") * f("r=");
                sent += cells;
                imgs += 1;
                whole += (cells == r.width as usize * r.height as usize) as usize;
            }
        }
        let f = n as f64;
        println!(
            "CHURN {cols}x{rows} {} {hour} h: changed {:.0} cells a frame, sent {:.0} in {:.1} images ({whole} whole in {n} frames), {:.0} up, term {:.1} ms; draw {:.2} ms, send {:.2} ms",
            if hd { "HD" } else { "std" },
            dirty as f64 / f,
            sent as f64 / f,
            imgs as f64 / f,
            up as f64 / f,
            1.9 + (0.03 * up as f64 + 0.05 * imgs as f64 + 0.0015 * sent as f64) / f,
            cpu / f * 1e3,
            kcpu / f * 1e3
        );
        for row in often.chunks(cols as usize).take(rows as usize - 1) {
            println!("{}", row.iter().map(|&c| if c == 0 { '.' } else { char::from(b'0' + (c as usize * 10 / n).min(9) as u8) }).collect::<String>());
        }
    }
}

/// Remove the shared-memory objects named in kitty output (no terminal reads them in tests).
fn unlink_sent(out: &[u8]) {
    const T: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let s = String::from_utf8_lossy(out);
    for part in s.split("t=s,").skip(1) {
        let Some(b) = part.split(';').nth(1).and_then(|x| x.split('\x1b').next()) else { continue };
        let mut bytes = vec![];
        for q in b.as_bytes().chunks(4) {
            let d: Vec<u32> = q.iter().filter_map(|&c| T.find(c as char).map(|i| i as u32)).collect();
            let x = d.iter().enumerate().fold(0u32, |a, (i, &e)| a | e << (18 - 6 * i));
            bytes.extend_from_slice(&[(x >> 16) as u8, (x >> 8) as u8, x as u8][..d.len().saturating_sub(1)]);
        }
        if let Ok(c) = std::ffi::CString::new(bytes) {
            unsafe {
                libc::shm_unlink(c.as_ptr());
            }
        }
    }
}

/// How much of the scene changes from one frame to the next, and where (rows/columns of
/// 8×8-pixel blocks that changed in more than half the frames).
/// `cargo test --release golden::churn -- --ignored --nocapture`
#[test]
#[ignore]
fn churn() {
    for &(hour, label) in &[(13.0, "day"), (23.0, "night")] {
        DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
        let (cols, rows) = (120u16, 40u16);
        let mut app = App::new(Config::default(), Some(3));
        app.view = 2;
        app.caps = kitty::Caps { graphics: true, cell_w: 8, cell_h: 17, hd: false };
        app.term = (cols, rows);
        let mut term = Terminal::new(ratatui::backend::TestBackend::new(cols, rows)).unwrap();
        let base = when_at(hour);
        let n = (SECS * FPS) as usize;
        let mut next_tick = 0.0;
        let mut prev: Vec<[u8; 3]> = vec![];
        let mut counts: Vec<u32> = vec![];
        let (mut bw, mut bh) = (0, 0);
        let mut frac_sum = 0.0;
        for k in 0..n {
            app.t = k as f64 / FPS;
            if app.t >= next_tick - 1e-9 {
                let when = base + app.t;
                sim_tick(&mut app, cols, when);
                next_tick += if app.m.ticks == 1 { 0.7 } else { app.tick_secs };
            }
            app.ease((1.0 / FPS) as f32);
            term.draw(|f| views::draw(f, &mut app)).unwrap();
            let cur: Vec<[u8; 3]> =
                app.cv.px.iter().map(|p| [p[0].clamp(0.0, 255.0) as u8, p[1].clamp(0.0, 255.0) as u8, p[2].clamp(0.0, 255.0) as u8]).collect();
            if prev.len() == cur.len() && k > 24 {
                let (w, h) = (app.cv.w as usize, app.cv.h as usize);
                bw = w.div_ceil(8);
                bh = h.div_ceil(8);
                if counts.len() != bw * bh {
                    counts = vec![0; bw * bh];
                }
                let mut changed = 0;
                let mut blocks = vec![false; bw * bh];
                for i in 0..cur.len() {
                    if cur[i] != prev[i] {
                        changed += 1;
                        blocks[(i / w / 8) * bw + (i % w) / 8] = true;
                    }
                }
                for (c, b) in counts.iter_mut().zip(blocks) {
                    *c += b as u32;
                }
                frac_sum += changed as f64 / cur.len() as f64;
            }
            prev = cur;
        }
        let m = (n - 25) as u32;
        eprintln!(
            "\n{label}: scene {}x{} px, mean changed pixels per frame {:.1}%; 8x8 blocks changing in >50% of frames:",
            app.cv.w,
            app.cv.h,
            frac_sum / m as f64 * 100.0
        );
        for by in 0..bh {
            let row: String = (0..bw)
                .map(|bx| {
                    let c = counts[by * bw + bx];
                    if c * 2 > m {
                        '#'
                    } else if c * 10 > m {
                        '+'
                    } else {
                        '.'
                    }
                })
                .collect();
            eprintln!("  {row}");
        }
    }
}

/// The kitty send measured the way the live loop runs it: one call every 83 ms (12 fps), so
/// caches and clocks are cold, as opposed to back-to-back frames.
/// `cargo test --release golden::kitty_cold -- --ignored --nocapture`
#[test]
#[ignore]
fn kitty_cold() {
    let thread_cpu = || {
        let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
        unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
        ts.tv_sec as f64 + ts.tv_nsec as f64 * 1e-9
    };
    for &(cols, rows, gap_ms) in &[(120u16, 12u16, 0u64), (120, 12, 83), (120, 12, 50)] {
        let caps = kitty::Caps { graphics: true, cell_w: 8, cell_h: 17, hd: false };
        let area = Rect { x: 0, y: 1, width: cols, height: rows };
        let mut cv = Canvas::new(cols as i32 * 2, rows as i32 * 4);
        let mut k = kitty::Kitty::new(caps, 7391);
        let mut sink = vec![];
        let (mut cpu, mut wall) = (0.0, 0.0);
        let n = 150;
        for f in 0..n {
            for (i, p) in cv.px.iter_mut().enumerate() {
                *p = [((i + f) % 251) as f32, 90.0, 140.0]; // every frame differs
            }
            if gap_ms > 0 {
                std::thread::sleep(std::time::Duration::from_millis(gap_ms));
            }
            sink.clear();
            let (c0, w0) = (thread_cpu(), std::time::Instant::now());
            k.show(&mut sink, &cv, area).unwrap();
            cpu += thread_cpu() - c0;
            wall += w0.elapsed().as_secs_f64();
            unlink_sent(&sink);
        }
        eprintln!("kitty send {cols}x{rows} cells, gap {gap_ms} ms: {:.0} µs cpu, {:.0} µs wall per frame", cpu / n as f64 * 1e6, wall / n as f64 * 1e6);
    }
}

/// The cost of one live data tick on this machine (collection over all processes, progress,
/// tokens copy, layout, events), as the main loop runs it, at 1 s and 2 s spacing.
/// `cargo test --release golden::tick_cost -- --ignored --nocapture`
#[test]
#[ignore]
fn tick_cost() {
    let thread_cpu = || {
        let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
        unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
        ts.tv_sec as f64 + ts.tv_nsec as f64 * 1e-9
    };
    DEMO.store(false, std::sync::atomic::Ordering::Relaxed);
    let mut app = App::new(Config::default(), Some(3));
    app.view = 2;
    for gap in [2.0f64, 1.0] {
        let (mut sample, mut rest, mut n) = (0.0, 0.0, 0);
        let mut worst: f64 = 0.0;
        for k in 0..25 {
            std::thread::sleep(std::time::Duration::from_secs_f64(gap));
            let c0 = thread_cpu();
            app.m.want_threads = false;
            app.m.tick();
            let c1 = thread_cpu();
            app.refresh_tokens();
            app.disk.poll(app.fs);
            app.layout(120);
            app.handle_run_events();
            app.tree_tick();
            let c2 = thread_cpu();
            if k >= 3 {
                sample += c1 - c0;
                rest += c2 - c1;
                worst = worst.max(c2 - c0);
                n += 1;
            }
        }
        let per = (sample + rest) / n as f64;
        eprintln!(
            "tick every {gap} s: collect+model {:.2} ms, tokens/layout/events {:.2} ms, worst {:.2} ms → {:.3}% of one core",
            sample / n as f64 * 1e3,
            rest / n as f64 * 1e3,
            worst * 1e3,
            per / gap * 100.0
        );
    }
}

/// 1 s ticks blend each reading halfway towards the previous one; 2 s ticks are used as read.
#[test]
fn tick_smoothing() {
    let mut m = App::new(Config::default(), Some(3)).m;
    let t0 = when_at(13.0);
    m.tick_with(snapshot(t0));
    m.tick_with(snapshot(t0 + 1.0));
    m.tick_with(snapshot(t0 + 2.0));
    assert_eq!(m.snap.machine, 0.55, "a steady reading stays exact");
    m.tick_with(Snapshot { machine: 0.95, ..snapshot(t0 + 3.0) });
    assert!((m.snap.machine - 0.75).abs() < 1e-6, "1 s step blends halfway: {}", m.snap.machine);
    m.tick_with(Snapshot { machine: 0.15, ..snapshot(t0 + 5.0) });
    assert_eq!(m.snap.machine, 0.15, "2 s ticks are not blended");
}

/// Each landmark label and where it sits (column, row of its first match), if drawn.
type Marks = Vec<(String, Option<(u16, u16)>)>;

/// Where landmark labels sit in a drawn buffer.
fn landmarks(buf: &Buffer, labels: &[&str]) -> Marks {
    let area = buf.area;
    let rows: Vec<String> = (0..area.height).map(|y| (0..area.width).map(|x| buf[(x, y)].symbol().chars().next().unwrap_or(' ')).collect()).collect();
    labels
        .iter()
        .map(|l| {
            let at = rows.iter().enumerate().find_map(|(y, r)| r.find(l).map(|b| (r[..b].chars().count() as u16, y as u16)));
            (l.to_string(), at)
        })
        .collect()
}

/// Geometry only changes on resize: the Machine and Runs views keep every landmark (section
/// labels, the graph's last line, the status fields, table columns, the footer stats) in place
/// while the data that used to move them changes: how many processes are busy, how many events
/// there are, the swap / thermal / pressure strings, the self-cost digits and whether runs
/// report a loss.
#[test]
fn layout_holds_while_data_changes() {
    DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
    let cases: [(u16, u16, usize, &[&str]); 4] = [
        (250, 55, 2, &["CPU 10m", "load avg", "TOP", "PRESSURE", "SWAP", "THERMAL", "GPU", "MEMORY", "self "]),
        (120, 40, 2, &["CPU 10m", "load avg", "TOP", "PRESSURE", "SWAP", "GPU", "MEMORY", "self "]),
        (250, 55, 3, &["progress", "loss", "eta", "recent", "self "]),
        (120, 40, 3, &["progress", "loss", "eta", "self "]),
    ];
    for (cols, rows, view, labels) in cases {
        let mut app = App::new(Config::default(), Some(view));
        app.view = view - 1;
        app.term = (cols, rows);
        let mut term = Terminal::new(ratatui::backend::TestBackend::new(cols, rows)).unwrap();
        let base = when_at(13.0);
        // settle: a few ticks so the demo's runs, beds and histories exist
        for k in 0..6 {
            app.t = k as f64;
            let when = base + app.t;
            sim_tick(&mut app, cols, when);
            app.ease(1.0);
        }
        let mut seen: Option<Marks> = None;
        for v in 0..24usize {
            app.t = 6.0 + v as f64;
            let when = base + app.t;
            sim_tick(&mut app, cols, when);
            // vary everything that used to feed back into the layout
            let s = &mut app.m.snap;
            s.others = (0..(v * 7) % 19).map(|i| crate::collect::OtherApp { name: format!("proc{i}"), cpu: 3.0 + i as f32, mem: 100 << 20, n: 1 }).collect();
            s.mem.swap_used = [0u64, 300 << 20, 9 << 30, 120 << 30][v % 4];
            s.mem.pressure = (v % 3) as u8;
            s.thermal = (v % 5) as u8;
            s.self_cpu = [0.4f32, 5.1, 12.7, 99.0][v % 4];
            s.self_mem = [9u64 << 20, 28 << 20, 130 << 20, 2 << 30][(v / 2) % 4];
            s.gpu = [None, Some(3.0), Some(100.0)][v % 3];
            for _ in 0..(v % 4) * 3 {
                app.m.log(crate::model::EvKind::Info, "demo-lab", format!("event {v}"));
            }
            if v % 2 == 1 {
                for pr in app.m.tracker.projects.values_mut() {
                    for r in pr.runs.iter_mut() {
                        r.loss_hist.clear();
                    }
                }
            }
            app.ease(1.0);
            term.draw(|f| views::draw(f, &mut app)).unwrap();
            let got = landmarks(term.backend().buffer(), labels);
            for (l, at) in &got {
                assert!(at.is_some(), "{cols}x{rows} view {view}: '{l}' not drawn (variation {v})");
            }
            match &seen {
                None => seen = Some(got),
                Some(first) => assert_eq!(first, &got, "{cols}x{rows} view {view}: landmarks moved at variation {v}"),
            }
        }
    }
}

/// The header's live light: green while ticks arrive, amber once they are late, hollow grey when
/// paused; and never a blink (its colour moves only a little from frame to frame at any rate).
#[test]
fn the_live_light_says_live_late_or_paused() {
    DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut app = App::new(Config::default(), Some(3));
    app.view = 2;
    app.pal.truecolor = true;
    app.tick_secs = 1.0 / 60.0;
    app.t = 100.0;
    app.tick_at = 100.0;
    let (d, live) = views::live_light(&app);
    assert_eq!(d, "●");
    assert!(live[1] > live[0], "green: {live:?}");
    // 60 Hz ticks for a second at 16 fps: the colour moves at most a little per frame
    let mut last = live;
    for k in 1..16 {
        app.t = 100.0 + k as f64 / 16.0;
        app.tick_at = app.t;
        let c = views::live_light(&app).1;
        assert!((0..3).all(|i| (c[i] - last[i]).abs() < 12.0), "{last:?} → {c:?}");
        last = c;
    }
    // late: 3 s without a tick
    app.t += 3.5;
    let (d, late) = views::live_light(&app);
    assert_eq!(d, "●");
    assert!(late[0] > late[1] * 0.9 && late[0] > 180.0, "amber: {late:?}");
    app.paused = true;
    assert_eq!(views::live_light(&app).0, "○");
}

// ---------------------------------------------------------------- Seedwyrm contact frames

/// Dev tool (ignored): drives `--demo` like the golden harness, sends a Seedwyrm to a visible
/// sprout's bed at 14 s, and writes a PNG of the whole terminal at four moments of its flight:
/// `in` (leaving the crown), `mid` (halfway to the bed), `drop` (the seed falling), `out`. Each
/// PNG gets a `.at` sidecar: the garden's cell box, px per cell, and the wyrm's middle less 12 px.
///   WYRM_SHEET=DIR WYRM_LOOKS=mochi,kite WYRM_CASES="120x40:k:13:0,80x24:b:23:3" \
///     cargo test --release wyrm_sheet -- --ignored
/// A case is COLSxROWS:(k kitty | b half-block | c 256 colours):HOUR:STRAIN LEVEL.
#[test]
#[ignore]
fn wyrm_sheet() {
    let dir = std::env::var("WYRM_SHEET").unwrap_or_else(|_| std::env::temp_dir().join("wyrm").display().to_string());
    std::fs::create_dir_all(&dir).unwrap();
    let cases = std::env::var("WYRM_CASES").unwrap_or("120x40:k:13:0".into());
    let looks = std::env::var("WYRM_LOOKS").unwrap_or("mochi".into());
    for look in looks.split(',') {
        let li = super::wyrm_art::LOOKS.iter().position(|a| a.name == look).map(|i| i as i32).unwrap_or(-1);
        super::sky::LOOK.store(li, std::sync::atomic::Ordering::Relaxed);
        for case in cases.split(',') {
            wyrm_case(&dir, look, case);
        }
    }
    super::sky::LOOK.store(-2, std::sync::atomic::Ordering::Relaxed);
}

fn wyrm_case(dir: &str, look: &str, case: &str) {
    let p: Vec<&str> = case.split(':').collect();
    let (cols, rows) = p[0].split_once('x').map(|(a, b)| (a.parse::<u16>().unwrap(), b.parse::<u16>().unwrap())).unwrap();
    let (mode, hour, level): (&str, f64, i32) = (p[1], p[2].parse().unwrap(), p[3].parse().unwrap());
    // SAFETY: a dev tool run on its own (`--ignored`): nothing else reads the environment meanwhile
    unsafe { std::env::set_var("ROOTOP_DEMO_LEVEL", level.to_string()) };
    DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
    let cfg = Config { graphics: "auto".into(), color: if mode == "c" { "256".into() } else { "truecolor".into() }, ..Default::default() };
    let mut app = App::new(cfg, Some(3));
    app.view = 2;
    let graphics = mode == "k";
    if graphics {
        app.caps = kitty::Caps { graphics: true, cell_w: 8, cell_h: 17, hd: false };
    }
    app.term = (cols, rows);
    let mut term = Terminal::new(ratatui::backend::TestBackend::new(cols, rows)).unwrap();
    let base = when_at(hour);
    let fps = 60.0;
    let mut next_tick = 0.0;
    let mut shot: Vec<&str> = vec![];
    for k in 0..(100.0 * fps) as usize {
        app.t = k as f64 / fps;
        if app.t >= next_tick - 1e-9 {
            let when = base + app.t;
            sim_tick(&mut app, cols, when);
            next_tick += if app.m.ticks == 1 { 0.7 } else { app.tick_secs };
        }
        app.ease((1.0 / fps) as f32);
        app.garden_rect = None;
        term.draw(|f| views::draw(f, &mut app)).unwrap();
        if k == (14.0 * fps) as usize {
            // (the demo's finishing run may not be on screen in a small window)
            let x = app.beds.iter().flat_map(|b| b.sprouts.iter()).nth(1).map(|s| s.x as f32 + 5.0);
            app.garden.ev_tree(choreo::Kind::Wyrm, app.t, x);
        }
        let Some((u, dur, _, _, args)) = app.garden.choreo.flight(app.t) else {
            if !shot.is_empty() {
                break;
            }
            continue;
        };
        let bx = args.first().copied().unwrap_or(0.0);
        let (hx, hy) = super::sky::AT.with(|a| a.get());
        let fall = super::sky::FALL.with(|a| a.get());
        let xm = (app.garden.tree.crown_x0() + bx) * 0.5;
        for (name, hit) in [("in", u * dur >= 1.4), ("mid", hx + 12.0 <= xm), ("drop", fall >= 0.45), ("out", hx + 12.0 <= 22.0)] {
            if hit && !shot.contains(&name) {
                shot.push(name);
                let imgs: Vec<(&Canvas, Rect)> = app.garden_rect.filter(|_| graphics).map(|r| (&app.cv, r)).into_iter().collect();
                let path = format!("{dir}/{look}_{cols}x{rows}_{mode}_h{hour:.0}_l{level}_{name}.png");
                crate::render::buffer_png_with(&path, term.backend().buffer(), &imgs).unwrap();
                let r = app.garden_rect.unwrap_or(Rect::new(0, 1, app.cv.w as u16, (app.cv.h / 2) as u16));
                std::fs::write(format!("{path}.at"), format!("{} {} {} {} {} {} {hx} {hy}\n", r.x, r.y, r.width, r.height, app.cv.pxc, app.cv.pyr)).unwrap();
            }
        }
    }
    // SAFETY: as above
    unsafe { std::env::remove_var("ROOTOP_DEMO_LEVEL") };
    eprintln!("{look} {case}: {} frames", shot.len());
}

/// What the garden's extras cost over the plain garden: drawing, sending, the share of the picture
/// sent again, and the bytes of half blocks. Each case and a twin with all of them off are drawn
/// frame by frame in turn, and the times are the trimmed mean of the paired differences, so a
/// machine that gets slower doesn't count ("off" shows the noise). Alone on the machine:
/// `cargo test --release extras_cost -- --ignored --nocapture`
#[test]
#[ignore]
fn extras_cost() {
    use extras::{Held, On};
    struct Count(std::rc::Rc<std::cell::Cell<u64>>);
    impl std::io::Write for Count {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.set(self.0.get() + b.len() as u64);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let off = On::default();
    let all = On { year: true, rain: true, visitors: true, border: true, week: true };
    let (year, rain, visitors) = (On { year: true, ..off }, On { rain: true, ..off }, On { visitors: true, ..off });
    // (name, what is on, `ROOTOP_DEMO_SHOW`, seconds of the round, a load that changes every 5 s)
    let cases = [
        ("off", off, "", 8.0, 38.0, false),
        ("year:spring", year, "year:spring", 8.0, 38.0, false),
        ("year:autumn", year, "year:autumn", 8.0, 38.0, false),
        ("year:winter", year, "year:winter", 8.0, 38.0, false),
        ("rain, steady load", rain, "rain", 8.0, 38.0, false),
        ("rain, changing load", rain, "rain", 8.0, 38.0, true),
        ("  and autumn", On { rain: true, ..year }, "", 29.0, 41.0, true),
        ("the shower", rain, "", 32.0, 42.0, false),
        ("the downpour", rain, "", 58.0, 81.0, false),
        ("the whale", visitors, "", 1.0, 12.0, false),
        ("the tortoise", visitors, "", 43.5, 54.5, false),
        ("border", On { border: true, ..off }, "border", 8.0, 38.0, false),
        ("all, by the script", all, "", 1.0, 88.0, false),
    ];
    let fps = 24.0;
    for (cols, rows, look) in [(160u16, 44u16, "half"), (160, 44, "std"), (160, 44, "hd"), (200, 53, "half"), (200, 53, "std"), (200, 53, "hd")] {
        for (name, on, held, from, to, changing) in cases {
            DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
            // [off, on]: the app, its terminal and pictures, the bytes out, the next tick, then per
            // frame the time to draw and to send (us), and the share of the picture sent
            let mut two = [(off, ""), (on, held)].map(|(on, held)| {
                let mut app = App::new(Config::default(), Some(3));
                (app.view, app.pal.truecolor, app.hd.sync, app.term) = (2, true, true, (cols, rows));
                if look != "half" {
                    app.caps = kitty::Caps { graphics: true, cell_w: 14, cell_h: 34, hd: look == "hd" };
                }
                (app.garden.extras.on, app.garden.extras.held) = (on, Held::parse(held));
                let bytes = std::rc::Rc::new(std::cell::Cell::new(0u64));
                let view = ratatui::TerminalOptions { viewport: ratatui::Viewport::Fixed(Rect::new(0, 0, cols, rows)) };
                let term = Terminal::with_options(ratatui::backend::CrosstermBackend::new(Count(bytes.clone())), view).unwrap();
                let kg = kitty::Kitty::new(app.caps, 7390);
                (app, term, kg, bytes, 0.0, [vec![], vec![], vec![], vec![]])
            });
            let base = when_at(11.0);
            for k in 0..(to * fps) as usize {
                // (who goes first takes turns too)
                for w in [k % 2, 1 - k % 2] {
                    let (app, term, kg, bytes, next_tick, out) = &mut two[w];
                    app.t = k as f64 / fps;
                    if app.t >= *next_tick - 1e-9 {
                        sim_tick_with(app, cols, base + app.t, &mut |a| {
                            a.force_level = Some(1);
                            a.m.snap.machine = 0.55;
                            if changing {
                                a.m.snap.load = (1.9 + 0.25 * ((a.t / 5.0).floor() * 1.7).sin()) * a.m.snap.cores.len() as f64;
                            }
                        });
                        *next_tick += if app.m.ticks == 1 { 0.7 } else { app.tick_secs };
                    }
                    app.ease((1.0 / fps) as f32);
                    app.garden_rect = None;
                    let b0 = bytes.get();
                    let t0 = std::time::Instant::now();
                    term.draw(|f| views::draw(f, app)).unwrap();
                    let (draw, mut send, mut sent) = (t0.elapsed().as_secs_f64() * 1e6, 0.0, 0.0);
                    if let Some(r) = app.garden_rect.filter(|_| look != "half") {
                        let mut sink = vec![];
                        let t0 = std::time::Instant::now();
                        kg.show(&mut sink, &app.cv, r).unwrap();
                        send = t0.elapsed().as_secs_f64() * 1e6;
                        unlink_sent(&sink);
                        for p in String::from_utf8_lossy(&sink).split("t=s,s=").skip(1) {
                            let mut it = p.split([',', '=']);
                            let (w, h) = (it.next(), it.nth(1));
                            let area = w.zip(h).and_then(|(w, h)| Some(w.parse::<f64>().ok()? * h.parse::<f64>().ok()?)).unwrap_or(0.0);
                            sent += area / (r.width as f64 * 14.0 * r.height as f64 * 34.0) * 100.0;
                        }
                    }
                    if app.t >= from {
                        for (v, x) in out.iter_mut().zip([draw, send, sent, (bytes.get() - b0) as f64]) {
                            v.push(x);
                        }
                    }
                }
            }
            let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len() as f64;
            let trimmed = |mut x: Vec<f64>| {
                x.sort_by(f64::total_cmp);
                let cut = x.len() / 100 + 1;
                mean(&x[cut..x.len() - cut])
            };
            let (a, b) = (&two[0].5, &two[1].5);
            let more = |i: usize| trimmed(b[i].iter().zip(&a[i]).map(|(b, a)| b - a).collect());
            let plain = trimmed(a[0].clone()) + trimmed(a[1].clone());
            eprintln!(
                "{cols}x{rows} {look:<4} {name:<20} draw {:+4.0} send {:+4.0} us on {plain:5.0}: {:+5.1}%; sent {:+5.2} points of the picture; bytes {:+5.1}%",
                more(0),
                more(1),
                (more(0) + more(1)) / plain * 100.0,
                mean(&b[2]) - mean(&a[2]),
                mean(&b[3]) / mean(&a[3]) * 100.0 - 100.0
            );
        }
    }
}
