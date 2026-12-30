//! Visual scenarios (tests only): every view in the standard garden and the HD Sky Garden,
//! across the moods (day, night, calm, sweaty, on fire), the data (a full or empty disk, many
//! runs, none, a stalled and a finished run, the Tokens page with no data and with a lot), the
//! window shapes (wide, portrait, 80×24, tiny) and the three outputs (kitty graphics, half
//! blocks in truecolor, 256 colours). Built on the golden harness's simulated clock.
//!
//! Fast checks (run with the rest of `cargo test`): every view at every odd size draws without
//! a panic, keeps its pictures inside the window, and paints no NaN.
//!
//! The contact sheet (slow, ignored):
//!   SCENES_OUT=dir cargo test --release scene_sheet -- --ignored --nocapture
//! writes `dir/<scenario>.mvg` frames (real text; `tools/scene-sheet.sh dir` turns them into
//! PNGs and a contact sheet with ImageMagick).

use super::golden::{sim_tick_with, when_at};
use super::*;
use ratatui::backend::TestBackend;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Out {
    /// half blocks, truecolor
    Blocks,
    /// half blocks, 256 colours
    Ansi256,
    /// kitty graphics, standard garden
    Kitty,
    /// kitty graphics on a Retina-sized cell, the HD Sky Garden
    Hd,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Data {
    /// the demo script as it plays
    Demo,
    /// no runs anywhere
    NoRuns,
    /// a second project with many running jobs
    ManyRuns,
    /// the disk 99.5% used
    DiskFull,
    /// the disk 1% used
    DiskEmpty,
    /// the token reader found nothing
    TokNone,
    /// a heavy token day: billions of tokens, dozens of sessions, many live
    TokHeavy,
    /// memory pressure at its worst (the longest HUD pill)
    Swapping,
    /// ... until this many seconds in, then none
    SwappingUntil(f64),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Sc {
    pub cols: u16,
    pub rows: u16,
    pub out: Out,
    /// 1-based, as on the keyboard
    pub view: usize,
    pub hour: f64,
    pub calm: bool,
    /// hold the strain at this level (0 calm .. 3 on fire)
    pub level: Option<i32>,
    /// seconds into the demo when the frame is taken
    pub at: f64,
    pub data: Data,
    /// data ticks a second (`--hz`; 0 = the app's default)
    pub hz: f64,
    /// the wall clock jumps by `.1` seconds at scene time `.0` (sleep and wake, an NTP step)
    pub jump: Option<(f64, f64)>,
    /// the window is resized to (cols, rows) at these scene times
    pub resize: &'static [(f64, u16, u16)],
}

impl Sc {
    pub fn new(cols: u16, rows: u16, out: Out, view: usize) -> Sc {
        Sc { cols, rows, out, view, hour: 13.0, calm: false, level: None, at: 30.0, data: Data::Demo, hz: 0.0, jump: None, resize: &[] }
    }
    pub fn name(&self) -> String {
        let out = match self.out {
            Out::Blocks => "blocks",
            Out::Ansi256 => "256",
            Out::Kitty => "kitty",
            Out::Hd => "hd",
        };
        let lv = self.level.map(|l| ["chill", "busy", "sweaty", "fire"][l.clamp(0, 3) as usize]).unwrap_or("script");
        format!(
            "v{}_{}x{}_{out}_h{:02.0}_{lv}{}{}_{:?}_t{:.0}",
            self.view,
            self.cols,
            self.rows,
            self.hour,
            if self.calm { "_calm" } else { "" },
            if self.resize.is_empty() { "" } else { "_resized" },
            self.data,
            self.at
        )
        .to_lowercase()
    }
}

/// The app and a test terminal set up for a scenario.
pub(super) fn setup(sc: &Sc) -> (App, Terminal<TestBackend>) {
    DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
    let cfg = Config { graphics: "auto".into(), calm: sc.calm, ..Default::default() };
    let mut app = App::new(cfg, Some(sc.view));
    app.view = sc.view - 1;
    app.calm = sc.calm;
    match sc.out {
        Out::Blocks | Out::Ansi256 => {}
        Out::Kitty => app.caps = kitty::Caps { graphics: true, cell_w: 8, cell_h: 17, hd: false },
        Out::Hd => app.caps = kitty::Caps { graphics: true, cell_w: 14, cell_h: 34, hd: true },
    }
    app.pal.truecolor = sc.out != Out::Ansi256;
    app.hd.sync = true;
    if sc.hz > 0.0 {
        app.tick_secs = 1.0 / sc.hz;
    }
    // (the extras then read the scenario's token page, never the demo's)
    app.tok_pinned = matches!(sc.data, Data::TokNone | Data::TokHeavy);
    app.term = (sc.cols, sc.rows);
    let term = Terminal::new(TestBackend::new(sc.cols, sc.rows)).unwrap();
    (app, term)
}

/// The scenario's data overrides, applied right after the demo acts on each data tick.
pub(super) fn act(sc: &Sc, app: &mut App) {
    if let Some(l) = sc.level {
        app.force_level = Some(l);
        app.m.snap.machine = [0.18, 0.55, 0.85, 0.97][l.clamp(0, 3) as usize];
    }
    match sc.data {
        Data::Demo => {}
        Data::NoRuns => {
            app.m.tracker.projects.clear();
            app.m.snap.projects.clear();
            app.m.run_events.clear();
        }
        Data::ManyRuns => {
            let now = app.m.snap.when;
            let pr = app.m.tracker.projects.entry("demo-farm".into()).or_insert_with(|| {
                let mut pr = crate::progress::ProjectRuns::demo("demo-farm", "grid");
                for i in 0..28 {
                    let mut r = crate::progress::Run::demo(&format!("demo-farm/grid/g{i:02}"), &format!("g{i:02}"), 1000.0, now);
                    r.done = 30.0 * i as f64;
                    r.rate = 2.0;
                    pr.runs.push(r);
                }
                pr
            });
            for r in &mut pr.runs {
                r.mtime = now;
                r.done = (r.done + 1.0).min(r.total - 1.0);
            }
        }
        Data::DiskFull => app.fs.free = app.fs.total / 200,
        Data::DiskEmpty => app.fs.free = app.fs.total / 100 * 99,
        Data::Swapping => app.m.snap.mem.pressure = 2,
        Data::SwappingUntil(t) => app.m.snap.mem.pressure = if app.t < t { 2 } else { 0 },
        Data::TokNone | Data::TokHeavy => {}
    }
}

/// The token summary a scenario shows (after the demo's own each tick).
fn tokens(sc: &Sc, app: &mut App) {
    match sc.data {
        Data::TokNone => app.tok = crate::tokens::Summary { ready: true, ..Default::default() },
        Data::TokHeavy => {
            let mut p = (*app.tok.page).clone();
            let k = 4_000u64;
            for d in &mut p.daily {
                *d = d.saturating_mul(k);
            }
            for h in &mut p.hours {
                for v in h.iter_mut() {
                    *v = v.saturating_mul(k);
                }
            }
            for w in &mut p.wins {
                w.u.input = w.u.input.saturating_mul(k);
                w.u.output = w.u.output.saturating_mul(k);
                w.u.cache_read = w.u.cache_read.saturating_mul(k);
                w.u.cache_write_5m = w.u.cache_write_5m.saturating_mul(k);
            }
            let base = p.sess.clone();
            for n in 1..12 {
                for s in &base {
                    let mut s = s.clone();
                    s.id = format!("{}{n:02}", s.id);
                    p.sess.push(s);
                }
            }
            let live = p.live.clone();
            for n in 0..6 {
                for l in &live {
                    let mut l = l.clone();
                    l.i = (l.i + n * base.len()).min(p.sess.len() - 1);
                    p.live.push(l);
                }
            }
            app.tok.page = std::sync::Arc::new(p);
            let base = app.tok.sessions.clone();
            for n in 1..12 {
                for s in &base {
                    let mut s = s.clone();
                    s.id = format!("{}{n:02}", s.id);
                    s.today = s.today.saturating_mul(k);
                    app.tok.sessions.push(s);
                }
            }
        }
        _ => return,
    }
    app.tok_settled = Some(app.tok.page.clone());
}

/// What a frame put on screen: the text buffer and the pictures under it.
pub(super) struct Shot<'a> {
    pub buf: &'a Buffer,
    pub imgs: Vec<(&'a Canvas, Rect)>,
}

/// Play the scenario from the demo's start to `sc.at` at `fps`, calling `look` after every frame.
pub(super) fn play(sc: &Sc, fps: f64, look: &mut dyn FnMut(&App, &Shot, usize)) {
    play_with(sc, fps, &mut |_, _| {}, look)
}

/// `play`, with `pre` acting on the app before each frame is drawn (to send a Seedwyrm, say).
pub(super) fn play_with(sc: &Sc, fps: f64, pre: &mut dyn FnMut(&mut App, usize), look: &mut dyn FnMut(&App, &Shot, usize)) {
    let (mut app, mut term) = setup(sc);
    let base = when_at(sc.hour);
    let n = (sc.at * fps).round() as usize + 1;
    let mut next_tick = 0.0;
    let mut cols = sc.cols;
    let mut resized = 0;
    for k in 0..n {
        app.t = k as f64 / fps;
        // a resize, as the live loop handles it (the next draw picks up the new size)
        while let Some(&(at, c, r)) = sc.resize.get(resized)
            && app.t >= at
        {
            resized += 1;
            cols = c;
            term.backend_mut().resize(c, r);
            app.term = (c, r);
            app.layout(c as i32);
            app.place_lanterns();
        }
        if app.t >= next_tick - 1e-9 {
            let when = base + app.t + sc.jump.filter(|j| app.t >= j.0).map_or(0.0, |j| j.1);
            sim_tick_with(&mut app, cols, when, &mut |a| act(sc, a));
            tokens(sc, &mut app);
            next_tick += if app.m.ticks == 1 { 0.7 } else { app.tick_secs };
        }
        pre(&mut app, k);
        let dt = (1.0 / fps) as f32;
        app.vals.get_mut().frame(dt, app.t, app.calm);
        app.ease(if app.calm { 5.0 } else { dt });
        app.garden_rect = None;
        app.disk.tower_rect = None;
        term.draw(|f| {
            views::draw(f, &mut app);
            if app.view == 4 {
                crate::disk::keep_screen(f.buffer_mut(), &mut app);
            }
        })
        .unwrap();
        let mut imgs: Vec<(&Canvas, Rect)> = vec![];
        if app.graphics() {
            if let Some(r) = app.garden_rect {
                imgs.push((&app.cv, r));
            }
            if let (Some(r), 4) = (app.disk.tower_rect, app.view) {
                imgs.push((&app.disk.tower, r));
            }
            if app.shows_tokens() {
                let art = &app.tokv.art;
                imgs.extend([(&art.jar, art.jar_at), (&art.shelf, art.shelf_at)].into_iter().filter_map(|(c, r)| r.map(|r| (c, r))));
            }
            if let (Some(r), super::WORKS) = (app.works.art_at, app.view) {
                imgs.push((&app.works.art, r));
            }
        }
        look(&app, &Shot { buf: term.backend().buffer(), imgs }, k);
    }
}

/// Problems with a frame that never depend on taste: pictures outside the window, pictures that
/// are empty or whose pixels are not numbers, and text cells left without a symbol.
pub(super) fn faults(sc: &Sc, shot: &Shot) -> Vec<String> {
    let mut bad = vec![];
    let area = shot.buf.area;
    for (cv, r) in &shot.imgs {
        if r.x + r.width > area.width || r.y + r.height > area.height {
            bad.push(format!("a picture at {r:?} reaches past the {}x{} window", area.width, area.height));
        }
        if r.width == 0 || r.height == 0 || cv.w == 0 || cv.h == 0 {
            bad.push(format!("an empty picture at {r:?} ({}x{} px)", cv.w, cv.h));
        }
        if let Some(i) = cv.px.iter().position(|p| !(p[0].is_finite() && p[1].is_finite() && p[2].is_finite())) {
            bad.push(format!("a picture at {r:?} paints NaN at px ({}, {})", i % cv.w.max(1) as usize, i / cv.w.max(1) as usize));
        }
    }
    let _ = sc;
    bad
}

/// The sizes nobody designs for: one cell, a sliver each way, just under and just over the
/// "too small" line, 80×24, and very wide and very tall windows.
const ODD: [(u16, u16); 14] =
    [(1, 1), (2, 40), (200, 2), (39, 8), (40, 7), (40, 8), (41, 9), (52, 12), (64, 16), (80, 24), (60, 50), (40, 120), (160, 20), (300, 90)];

/// Every view at every odd size and in every output draws a few seconds of the demo without a
/// panic, its pictures inside the window and made of numbers.
#[test]
fn every_view_draws_at_every_odd_size() {
    let mut bad = vec![];
    for &(cols, rows) in &ODD {
        for view in 1..=6 {
            for out in [Out::Blocks, Out::Kitty, Out::Hd] {
                // the big ones once per view: they cost the most and add no new shapes
                if cols * rows > 10_000 && out != Out::Kitty {
                    continue;
                }
                let sc = Sc { at: 2.0, ..Sc::new(cols, rows, out, view) };
                play(&sc, 4.0, &mut |_, shot, k| {
                    for f in faults(&sc, shot) {
                        bad.push(format!("{} f{k}: {f}", sc.name()));
                    }
                });
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ... and with nothing to show: no runs, no projects (the beds are laid out even behind the
/// "too small" screen, on every tick and resize).
#[test]
fn an_empty_garden_draws_at_every_odd_size() {
    for &(cols, rows) in &ODD {
        for out in [Out::Blocks, Out::Kitty] {
            let sc = Sc { at: 2.0, data: Data::NoRuns, ..Sc::new(cols, rows, out, 3) };
            play(&sc, 2.0, &mut |_, _, _| {});
        }
    }
}

/// Calm mode, the moods and every data state draw at 80×24 in each garden (the scenario
/// matrix's shapes, a few seconds each).
#[test]
fn every_mood_and_data_state_draws() {
    let mut bad = vec![];
    for data in [Data::NoRuns, Data::ManyRuns, Data::DiskFull, Data::DiskEmpty, Data::TokNone, Data::TokHeavy] {
        for out in [Out::Blocks, Out::Hd] {
            for view in 1..=6 {
                let sc = Sc { at: 2.0, data, level: Some(3), calm: data == Data::NoRuns, ..Sc::new(80, 24, out, view) };
                play(&sc, 4.0, &mut |_, shot, k| {
                    for f in faults(&sc, shot) {
                        bad.push(format!("{} f{k}: {f}", sc.name()));
                    }
                });
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The HUD pills never start left of the window: in a narrow garden under memory pressure the
/// longest pill (42 cells) loses its end, not its first words.
#[test]
fn the_hud_pills_keep_their_first_words_in_a_narrow_garden() {
    for cols in [40u16, 44, 52] {
        let sc = Sc { at: 3.0, data: Data::Swapping, level: Some(3), ..Sc::new(cols, 30, Out::Blocks, 3) };
        let mut top = String::new();
        play(&sc, 2.0, &mut |_, shot, _| {
            top = (0..3).map(|y| (0..cols).map(|x| shot.buf[(x, y)].symbol().to_string()).collect::<String>()).collect::<Vec<_>>().join("\n");
        });
        assert!(top.contains(" memory desert") && top.contains(" cpu "), "{cols} cols:\n{top}");
    }
}

/// The scenario matrix of the contact sheet.
pub(super) fn matrix() -> Vec<Sc> {
    let mut v = vec![];
    // the moods, in the standard garden and the HD Sky Garden, on the Runs view at a common size
    for out in [Out::Kitty, Out::Hd, Out::Blocks] {
        for (hour, level, calm) in
            [(13.0, Some(0), false), (23.0, Some(0), false), (13.0, Some(0), true), (13.0, Some(2), false), (13.0, Some(3), false), (23.0, Some(3), false)]
        {
            v.push(Sc { hour, level, calm, ..Sc::new(120, 40, out, 3) });
        }
    }
    // every view, both gardens and the text outputs, at 120×40
    for out in [Out::Kitty, Out::Hd, Out::Blocks, Out::Ansi256] {
        for view in 1..=7 {
            v.push(Sc { level: Some(1), ..Sc::new(120, 40, out, view) });
        }
    }
    // the data states
    for out in [Out::Kitty, Out::Hd] {
        for (view, data, at) in [
            (5, Data::DiskFull, 30.0),
            (5, Data::DiskEmpty, 30.0),
            (3, Data::DiskFull, 30.0),
            (3, Data::ManyRuns, 30.0),
            (3, Data::NoRuns, 30.0),
            (3, Data::Demo, 38.0), // a run stalled, one finished
            (3, Data::Demo, 88.0), // every run finished, the batch complete
            (6, Data::TokNone, 30.0),
            (6, Data::TokHeavy, 30.0),
        ] {
            v.push(Sc { data, at, level: Some(1), ..Sc::new(120, 40, out, view) });
        }
    }
    // narrow gardens under memory pressure: the longest HUD pill
    for (cols, out) in [(40u16, Out::Blocks), (44, Out::Kitty), (44, Out::Hd)] {
        v.push(Sc { data: Data::Swapping, level: Some(3), ..Sc::new(cols, 30, out, 3) });
    }
    // the window shapes, every garden view and the Tokens page
    for &(cols, rows) in &[(80u16, 24u16), (240, 60), (60, 80), (44, 10)] {
        for out in [Out::Kitty, Out::Hd, Out::Blocks] {
            for view in [1, 3, 5, 6] {
                v.push(Sc { level: Some(1), ..Sc::new(cols, rows, out, view) });
            }
        }
    }
    v
}

/// The contact sheet's frames (see the module docs). `SCENES_ONLY=substr` limits the matrix.
#[test]
#[ignore]
fn scene_sheet() {
    let dir = std::env::var("SCENES_OUT").unwrap_or_else(|_| "target/scenes".into());
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("SCENES_ONLY").ok();
    let font = std::env::var("ROOTOP_FONT").unwrap_or("/System/Library/Fonts/Menlo.ttc".into());
    let mut bad = vec![];
    for sc in matrix() {
        let name = sc.name();
        if only.as_deref().is_some_and(|o| !name.contains(o)) {
            continue;
        }
        let t0 = std::time::Instant::now();
        let last = (sc.at * 8.0).round() as usize;
        play(&sc, 8.0, &mut |_, shot, k| {
            for f in faults(&sc, shot) {
                bad.push(format!("{name} f{k}: {f}"));
            }
            if k == last {
                crate::render::buffer_mvg(&format!("{dir}/{name}.mvg"), shot.buf, &shot.imgs, &font).unwrap();
            }
        });
        eprintln!("{name}: {:.1}s", t0.elapsed().as_secs_f64());
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---------------------------------------------------------------- the whole app's pace

/// What the eye follows at one moment: the eased scene inputs, the displayed run fractions and
/// the garden picture.
struct Moment {
    eased: Vec<(&'static str, f32)>,
    runs: Vec<(String, f32)>,
    cv: Pic,
}

/// A copy of a canvas's pixels.
struct Pic {
    w: i32,
    h: i32,
    px: Vec<color::Rgb>,
}
impl Pic {
    fn of(cv: &Canvas) -> Pic {
        Pic { w: cv.w, h: cv.h, px: cv.px.clone() }
    }
}

fn moments(sc: &Sc, fps: f64, every: f64) -> Vec<(f64, Moment)> {
    let mut out = vec![];
    let step = (every * fps).round() as usize;
    play(sc, fps, &mut |app, _, k| {
        if k > 0 && k % step == 0 {
            let mut runs: Vec<(String, f32)> = app.disp.iter().map(|(k, v)| (k.clone(), *v)).collect();
            runs.sort_by(|a, b| a.0.cmp(&b.0));
            let eased = vec![("cpu", app.cpu_s), ("heat", app.heat), ("memory", app.mem_s), ("disk", app.disk_s), ("disk low", app.disk_low_s)];
            out.push((k as f64 / fps, Moment { eased, runs, cv: Pic::of(&app.cv) }));
        }
    });
    out
}

/// The share of the garden's pixels that differ clearly between two pictures of one moment.
fn differ(a: &Pic, b: &Pic) -> f32 {
    if a.w != b.w || a.h != b.h || a.px.is_empty() {
        return if a.px.len() == b.px.len() { 0.0 } else { 1.0 };
    }
    let n = a.px.iter().zip(&b.px).filter(|(p, q)| (0..3).map(|i| (p[i] - q[i]).abs()).sum::<f32>() > 60.0).count();
    n as f32 / a.px.len() as f32
}

fn same_pace(sc: Sc, tol_px: f32) {
    let every = 0.5;
    let base = moments(&sc, 16.0, every);
    let mut bad = vec![];
    for (what, other) in [("8 fps", Sc { ..sc }), ("30 fps", sc), ("60 fps", sc), ("16 fps at 8 Hz", Sc { hz: 8.0, ..sc })] {
        let fps = match what {
            "8 fps" => 8.0,
            "30 fps" => 30.0,
            "60 fps" => 60.0,
            _ => 16.0,
        };
        let got = moments(&other, fps, every);
        let mut worst = (0.0f32, 0.0);
        for ((t, a), (_, b)) in base.iter().zip(&got) {
            // the first data ticks (0.7 s, then the startup pop-in) land up to a frame apart
            if *t < 3.5 {
                continue;
            }
            for ((name, x), (_, y)) in a.eased.iter().zip(&b.eased) {
                if (x - y).abs() > 0.03 {
                    bad.push(format!("{what} t={t}: {name} eased to {y:.3}, at 16 fps {x:.3}"));
                }
            }
            for ((k, x), (_, y)) in a.runs.iter().zip(&b.runs) {
                if (x - y).abs() > 0.01 {
                    bad.push(format!("{what} t={t}: run {k} shows {y:.3}, at 16 fps {x:.3}"));
                }
            }
            let d = differ(&a.cv, &b.cv);
            if d > worst.0 {
                worst = (d, *t);
            }
        }
        eprintln!("{} {what}: at worst {:.2}% of the garden differs from 16 fps (t={})", sc.name(), worst.0 * 100.0, worst.1);
        if worst.0 > tol_px {
            bad.push(format!("{what}: {:.2}% of the garden differs from 16 fps at t={}", worst.0 * 100.0, worst.1));
        }
    }
    assert!(bad.is_empty(), "{}\n{}", sc.name(), bad.join("\n"));
}

/// The whole app keeps one pace at any frame rate and data rate: twelve seconds of the demo (the
/// strain easing in, runs growing, bees and sprouts moving) at 8, 16, 30 and 60 fps, and at 16
/// fps with an 8-Hz data tick. Every half second the eased gauges and run bars read the same, and
/// the garden looks the same but for a wing pose or a pixel of rounding.
#[test]
fn the_app_keeps_the_same_pace_at_any_frame_rate() {
    same_pace(Sc { at: 12.0, level: Some(2), ..Sc::new(80, 24, Out::Kitty, 3) }, 0.03);
}

/// ... and so does the HD Sky Garden.
#[test]
fn the_hd_garden_keeps_the_same_pace_at_any_frame_rate() {
    same_pace(Sc { at: 8.0, level: Some(2), ..Sc::new(80, 24, Out::Hd, 3) }, 0.03);
}

/// The wall clock jumping (a laptop waking after hours asleep, an NTP step back) neither panics
/// nor paints NaN, and the scene goes on: the frames keep coming and the gauges stay numbers.
#[test]
fn clock_jumps_forward_and_back_keep_the_scene_whole() {
    let mut bad = vec![];
    for jump in [6.0 * 3600.0, 3.0 * 86400.0, -3600.0, -40.0, 1e9] {
        for out in [Out::Blocks, Out::Hd] {
            for view in [1, 3, 5, 6] {
                let sc = Sc { at: 8.0, jump: Some((4.0, jump)), ..Sc::new(100, 30, out, view) };
                play(&sc, 4.0, &mut |app, shot, k| {
                    for f in faults(&sc, shot) {
                        bad.push(format!("{} f{k}: {f}", sc.name()));
                    }
                    for (name, v) in [("cpu", app.cpu_s), ("heat", app.heat), ("memory", app.mem_s), ("disk", app.disk_s)] {
                        if !v.is_finite() {
                            bad.push(format!("{} jump {jump} f{k}: {name} is {v}", sc.name()));
                        }
                    }
                });
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Calm mode draws one frame per data refresh, and on each its gauges have snapped to the data:
/// the strain shown is the strain level, the CPU reading the machine's (no glide is left half
/// way for the next frame, seconds later, to finish).
#[test]
fn calm_mode_snaps_to_the_data_on_each_refresh() {
    for out in [Out::Kitty, Out::Hd, Out::Blocks] {
        let sc = Sc { at: 40.0, calm: true, ..Sc::new(100, 30, out, 3) };
        let mut bad = vec![];
        // the data rate: calm draws a frame per refresh (2 s)
        play(&sc, 0.5, &mut |app, shot, k| {
            for f in faults(&sc, shot) {
                bad.push(format!("f{k}: {f}"));
            }
            if app.m.ticks >= 3 && (app.heat != app.level as f32 || (app.cpu_s - app.m.snap.machine).abs() > 0.01) {
                bad.push(format!("f{k}: heat {:.3} for level {}, cpu {:.3} for {:.3}", app.heat, app.level, app.cpu_s, app.m.snap.machine));
            }
        });
        assert!(bad.is_empty(), "calm {out:?}: {bad:?}");
    }
}

// ---------------------------------------------------------------- frame-by-frame scan

/// A canvas copy the pop detector can read.
fn copy(cv: &Canvas) -> Canvas {
    let mut c = Canvas::new(cv.w, cv.h);
    c.px.copy_from_slice(&cv.px);
    (c.pxc, c.pyr, c.density) = (cv.pxc, cv.pyr, cv.density);
    c
}

/// The pictures a frame shows, by name: the garden (also in half blocks, where it is drawn as
/// cells), the Disk view's tree, the Tokens page's jar and shelf.
fn pictures(app: &App, shot: &Shot) -> Vec<(&'static str, Canvas)> {
    let mut v = vec![];
    if app.garden_rect.is_some() || (app.garden_visible() && !app.graphics() && app.cv.w > 1) {
        v.push(("garden", copy(&app.cv)));
    }
    for (cv, _) in &shot.imgs {
        if std::ptr::eq(*cv, &app.disk.tower) {
            v.push(("tree", copy(cv)));
        } else if std::ptr::eq(*cv, &app.tokv.art.jar) {
            v.push(("jar", copy(cv)));
        } else if std::ptr::eq(*cv, &app.tokv.art.shelf) {
            v.push(("shelf", copy(cv)));
        }
    }
    v
}

fn dist(a: color::Rgb, b: color::Rgb) -> f32 {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).max((a[2] - b[2]).abs())
}

/// Flicker: pixels that change hard and change straight back on the next frame (A, B, A),
/// clustered (8-connected, at least 3 px). Twinkles and sparks do this by design; an actor
/// stepping back and forth, or a layer drawn on alternate frames, does it by mistake.
fn flicker(a: &Canvas, b: &Canvas, c: &Canvas) -> Vec<(usize, (i32, i32))> {
    let mut pts = vec![];
    for y in 0..b.h {
        for x in 0..b.w {
            let (pa, pb, pc) = (a.get(x, y), b.get(x, y), c.get(x, y));
            if dist(pa, pc) < 16.0 && dist(pa, pb) > 70.0 && dist(pb, pc) > 70.0 {
                pts.push((x, y));
            }
        }
    }
    let mut res = vec![];
    while let Some(p) = pts.pop() {
        let (mut st, mut n) = (vec![p], 1);
        while let Some((x, y)) = st.pop() {
            let mut k = 0;
            while k < pts.len() {
                let q = pts[k];
                if (q.0 - x).abs() <= 1 && (q.1 - y).abs() <= 1 {
                    st.push(pts.swap_remove(k));
                    n += 1;
                } else {
                    k += 1;
                }
            }
        }
        if n >= 3 {
            res.push((n, p));
        }
    }
    res
}

/// One finding of the scan: a frame, the picture, how many px, where.
#[derive(Clone, Debug)]
struct Hit {
    k: usize,
    pic: &'static str,
    kind: &'static str,
    n: usize,
    at: (i32, i32),
}

/// Write a strip of five frames (k-2 ..= k+2) of one picture, cropped around `at` and scaled
/// up, as a PPM.
fn strip(path: &str, frames: &[(usize, Canvas)], k: usize, at: (i32, i32)) {
    let (cw, ch, sc) = (72i32, 44i32, 4i32);
    let pick: Vec<&Canvas> = frames.iter().filter(|f| f.0 + 2 >= k && f.0 <= k + 2).map(|f| &f.1).collect();
    if pick.is_empty() {
        return;
    }
    let (w, h) = (cw * sc * pick.len() as i32 + 4 * (pick.len() as i32 - 1), ch * sc);
    let mut img = vec![40u8; (w * h * 3) as usize];
    for (i, cv) in pick.iter().enumerate() {
        let x0 = (at.0 - cw / 2).clamp(0, (cv.w - cw).max(0));
        let y0 = (at.1 - ch / 2).clamp(0, (cv.h - ch).max(0));
        for y in 0..ch * sc {
            for x in 0..cw * sc {
                let c = cv.get(x0 + x / sc, y0 + y / sc);
                let o = ((y * w + i as i32 * (cw * sc + 4) + x) * 3) as usize;
                for j in 0..3 {
                    img[o + j] = c[j].clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    let mut b = format!("P6 {w} {h} 255\n").into_bytes();
    b.extend(img);
    std::fs::write(path, b).unwrap();
}

/// Scan a scenario frame by frame at the app's 16 fps: pops and flicker in every picture.
/// Returns the hits, and writes strips of the worst ones to `dir` when given.
fn scan(sc: &Sc, dir: Option<&str>) -> Vec<Hit> {
    let fps = 16.0;
    let mut hist: std::collections::VecDeque<Vec<(&'static str, Canvas)>> = Default::default();
    let mut hits = vec![];
    // keep the frames of each picture around a hit for its strip
    let mut keep: Vec<(&'static str, Vec<(usize, Canvas)>)> = vec![];
    // the text: each cell's symbol, the last three frames
    let mut text: std::collections::VecDeque<Vec<String>> = Default::default();
    play(sc, fps, &mut |app, shot, k| {
        let cells: Vec<String> = shot.buf.content.iter().map(|c| c.symbol().to_string()).collect();
        if text.len() == 2 && text[0].len() == cells.len() && text[1].len() == cells.len() {
            // a cell that changes and changes straight back (A, B, A): text that jitters
            let w = shot.buf.area.width.max(1) as usize;
            let mut rows: std::collections::BTreeMap<usize, (usize, usize)> = Default::default();
            for (i, c) in cells.iter().enumerate() {
                if *c == text[0][i] && *c != text[1][i] {
                    let e = rows.entry(i / w).or_insert((i % w, 0));
                    e.1 += 1;
                }
            }
            for (y, (x, n)) in rows {
                if n >= 2 {
                    hits.push(Hit { k: k - 1, pic: "text", kind: "flicker", n, at: (x as i32, y as i32) });
                }
            }
        }
        text.push_back(cells);
        if text.len() > 2 {
            text.pop_front();
        }
        let now = pictures(app, shot);
        if let Some(prev) = hist.back() {
            for (name, b) in &now {
                if let Some((_, a)) = prev.iter().find(|p| p.0 == *name && p.1.w == b.w && p.1.h == b.h) {
                    for (n, at) in super::garden::motion_tests::pops(a, b) {
                        hits.push(Hit { k, pic: name, kind: "pop", n, at });
                    }
                }
            }
        }
        if hist.len() >= 2 {
            let (pa, pb) = (&hist[hist.len() - 2], &hist[hist.len() - 1]);
            for (name, c) in &now {
                let a = pa.iter().find(|p| p.0 == *name && p.1.w == c.w && p.1.h == c.h);
                let b = pb.iter().find(|p| p.0 == *name && p.1.w == c.w && p.1.h == c.h);
                if let (Some((_, a)), Some((_, b))) = (a, b) {
                    for (n, at) in flicker(a, b, c) {
                        hits.push(Hit { k: k - 1, pic: name, kind: "flicker", n, at });
                    }
                }
            }
        }
        if dir.is_some() {
            for (name, cv) in &now {
                match keep.iter_mut().find(|e| e.0 == *name) {
                    Some(e) => e.1.push((k, copy(cv))),
                    None => keep.push((name, vec![(k, copy(cv))])),
                }
            }
            // bounded: the last 20 s of each picture
            for e in keep.iter_mut() {
                let n = e.1.len();
                if n > 320 {
                    e.1.drain(..n - 320);
                }
            }
            // strips are written as hits come in (the frames after a hit arrive two frames later)
            let due: Vec<Hit> = hits.iter().filter(|h| h.k + 2 == k).cloned().collect();
            for h in due {
                if let (Some(d), Some(e)) = (dir, keep.iter().find(|e| e.0 == h.pic)) {
                    let path = format!("{d}/{}_{}_{}_f{:04}_{}px.ppm", sc.name(), h.pic, h.kind, h.k, h.n);
                    if h.n >= 4 && !std::path::Path::new(&path).exists() {
                        strip(&path, &e.1, h.k, h.at);
                    }
                }
            }
        }
        hist.push_back(now);
        if hist.len() > 2 {
            hist.pop_front();
        }
    });
    hits
}

/// The scan's scenarios: every view in each garden and output, a whole demo cycle on the Runs
/// view by day and by night, and a garden resized four ways while it plays.
fn scan_matrix() -> Vec<Sc> {
    const RESIZES: &[(f64, u16, u16)] = &[(14.0, 90, 30), (22.0, 160, 45), (30.0, 60, 70), (38.0, 120, 40)];
    let mut v = vec![];
    for out in [Out::Kitty, Out::Hd, Out::Blocks] {
        for hour in [13.0, 23.0] {
            v.push(Sc { at: 96.0, hour, ..Sc::new(120, 40, out, 3) });
        }
        v.push(Sc { at: 40.0, ..Sc::new(120, 40, out, 2) });
        v.push(Sc { at: 46.0, resize: RESIZES, ..Sc::new(120, 40, out, 3) });
        v.push(Sc { at: 70.0, ..Sc::new(60, 80, out, 3) });
        if out != Out::Blocks {
            v.push(Sc { at: 30.0, ..Sc::new(120, 40, out, 5) });
            v.push(Sc { at: 30.0, ..Sc::new(120, 40, out, 6) });
        }
    }
    v
}

/// The frame-by-frame scan (slow, ignored): SCAN_OUT=dir writes a report (dir/scan.txt) and
/// strips of the worst moments; SCENES_ONLY=substr limits it.
///   SCAN_OUT=target/scan cargo test --release scene_scan -- --ignored --nocapture
#[test]
#[ignore]
fn scene_scan() {
    let dir = std::env::var("SCAN_OUT").unwrap_or_else(|_| "target/scan".into());
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("SCENES_ONLY").ok();
    let mut report = String::new();
    for sc in scan_matrix() {
        let name = sc.name();
        if only.as_deref().is_some_and(|o| !name.contains(o)) {
            continue;
        }
        let t0 = std::time::Instant::now();
        let hits = scan(&sc, Some(&dir));
        let (pops, flick): (Vec<&Hit>, Vec<&Hit>) = hits.iter().partition(|h| h.kind == "pop");
        let line = format!(
            "{name}: {} pops ({} px) in {} frames, {} flickers ({} px), {} text flickers [{:.1}s]\n",
            pops.len(),
            pops.iter().map(|h| h.n).sum::<usize>(),
            pops.iter().map(|h| h.k).collect::<std::collections::HashSet<_>>().len(),
            flick.len(),
            flick.iter().filter(|h| h.pic != "text").map(|h| h.n).sum::<usize>(),
            hits.iter().filter(|h| h.pic == "text").count(),
            t0.elapsed().as_secs_f64()
        );
        eprint!("{line}");
        report.push_str(&line);
        let mut worst = hits.clone();
        worst.sort_by_key(|h| std::cmp::Reverse(h.n));
        #[allow(clippy::type_complexity)]
        // the worst picture hits, then every text one (they are rare)
        let (text, pics): (Vec<Hit>, Vec<Hit>) = worst.into_iter().partition(|h| h.pic == "text");
        for h in pics.iter().take(12).chain(text.iter().take(8)) {
            report.push_str(&format!("    f{:04} t={:.2} {} {} {}px at {:?}\n", h.k, h.k as f64 / 16.0, h.pic, h.kind, h.n, h.at));
        }
    }
    std::fs::write(format!("{dir}/scan.txt"), report).unwrap();
}

/// Clips (slow, ignored): CLIP="<scenario substring>" CLIP_FROM=s CLIP_TO=s CLIP_OUT=dir write
/// each frame's pictures in that window as PPMs (dir/<scenario>_<picture>_f0000.ppm) and its
/// text (dir/<scenario>_text_f0000.txt);
/// `magick -delay 6 dir/<prefix>_*.ppm clip.gif` makes a 16 fps clip.
#[test]
#[ignore]
fn scene_clip() {
    let want = std::env::var("CLIP").unwrap_or_default();
    let from: f64 = std::env::var("CLIP_FROM").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let to: f64 = std::env::var("CLIP_TO").ok().and_then(|v| v.parse().ok()).unwrap_or(5.0);
    let dir = std::env::var("CLIP_OUT").unwrap_or_else(|_| "target/clips".into());
    std::fs::create_dir_all(&dir).unwrap();
    for sc in scan_matrix().into_iter().chain(matrix()) {
        let name = sc.name();
        if !name.contains(&want) {
            continue;
        }
        let sc = Sc { at: to.min(sc.at), ..sc };
        play(&sc, 16.0, &mut |app, shot, k| {
            let t = k as f64 / 16.0;
            if t + 1e-9 < from {
                return;
            }
            let w = shot.buf.area.width as usize;
            let rows: Vec<String> = shot.buf.content.chunks(w.max(1)).map(|r| r.iter().map(|c| c.symbol()).collect::<String>()).collect();
            std::fs::write(format!("{dir}/{name}_text_f{k:04}.txt"), rows.join("\n")).unwrap();
            for (pic, cv) in pictures(app, shot) {
                let mut b = format!("P6 {} {} 255\n", cv.w, cv.h).into_bytes();
                b.extend(cv.px.iter().flat_map(|c| c.iter().map(|x| x.clamp(0.0, 255.0) as u8)));
                std::fs::write(format!("{dir}/{name}_{pic}_f{k:04}.ppm"), b).unwrap();
            }
        });
        eprintln!("{name}: clip {from}..{to}");
        return;
    }
    panic!("no scenario matches CLIP={want}");
}

/// The garden goes into the hellscape and out of it, under memory pressure and a nearly full
/// disk, with runs finishing while it burns (the demo from 50 s to 88 s), without a pop: the
/// looks keyed to those switches dissolve (before: the tree's lava, the eclipse and the
/// flames switched in one frame, 48–99 px at once).
#[test]
fn the_garden_switches_its_looks_without_a_pop() {
    for (cols, rows, out) in [(80u16, 24u16, Out::Kitty), (80, 24, Out::Blocks)] {
        let sc = Sc { at: 88.0, ..Sc::new(cols, rows, out, 3) };
        let hits = scan(&sc, None);
        let worst = hits.iter().filter(|h| h.kind == "pop" && h.k >= 50 * 16).max_by_key(|h| h.n);
        assert!(worst.is_none_or(|h| h.n < 20), "{}: {worst:?}", sc.name());
    }
}

/// Beds move once: on the first frame, after a resize, and when a run's status moves it
/// between a terrace and the front row, nothing jumps (before: the terraces were laid out for
/// the previous frame's garden height and laid out again at the next tick, and a sprout moved
/// between rows jumped a row in one frame, 30-98 px).
#[test]
fn beds_move_once_and_sprouts_change_rows_by_burrowing() {
    const RESIZES: &[(f64, u16, u16)] = &[(6.0, 90, 30), (10.0, 60, 70), (14.0, 120, 40)];
    for sc in [Sc { at: 24.0, ..Sc::new(60, 80, Out::Blocks, 3) }, Sc { at: 18.0, resize: RESIZES, ..Sc::new(120, 40, Out::Blocks, 3) }] {
        let hits = scan(&sc, None);
        let worst = hits.iter().filter(|h| h.kind == "pop").max_by_key(|h| h.n);
        assert!(worst.is_none_or(|h| h.n < 20), "{}: {worst:?}", sc.name());
    }
}

/// In image mode the HUD pills' dark backdrops glide when their text changes length: memory
/// pressure easing off ("memory desert · swapping" → "memory ok") shrinks the second pill by 14
/// cells, which uncovered a band of the scene in one frame (245 px in the HD garden). Now the
/// backdrop moves a few px a frame and then sits exactly under the text.
#[test]
fn the_hud_pills_backdrops_glide_when_their_text_changes() {
    let sc = Sc { at: 4.0, data: Data::SwappingUntil(2.0), ..Sc::new(90, 24, Out::Kitty, 3) };
    let mut last: Option<(f32, f32)> = None;
    let mut worst = 0.0f32;
    let mut end = None;
    play(&sc, 16.0, &mut |app, _, k| {
        let o = &app.cv.overlays[app.cv.overlays.len() - 1];
        let Some(span) = o.span else { return };
        if let Some(l) = last
            && k > 16
        {
            worst = worst.max((span.0 - l.0).abs()).max((span.1 - l.1).abs());
        }
        last = Some(span);
        let text = ((o.x * app.cv.pxc) as f32, ((o.x + o.text.chars().count() as i32) * app.cv.pxc) as f32);
        end = Some((span, text, o.text.clone()));
    });
    let (span, text, s) = end.unwrap();
    assert!(s.contains("memory ok"), "{s}");
    assert_eq!(span, text, "it ends exactly under the text");
    assert!(worst > 0.0 && worst <= 8.0, "the backdrop moved {worst} px in a frame (the text shrank by 28 px)");
}

/// The pictures alone (tests only, ignored): each scenario's garden and Disk-view tree panel,
/// written as plain PNGs at 2× (no text), for looking at the tree up close.
///   PICS_OUT=dir cargo test --release picture_sheet -- --ignored --nocapture
/// `PICS_ONLY=substr` keeps only the scenarios whose name has it.
#[test]
#[ignore]
fn picture_sheet() {
    let Ok(dir) = std::env::var("PICS_OUT") else { return };
    let only = std::env::var("PICS_ONLY").unwrap_or_default();
    let at: f64 = std::env::var("PICS_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(30.0);
    std::fs::create_dir_all(&dir).unwrap();
    let mut scs = vec![];
    for out in [Out::Kitty, Out::Hd, Out::Blocks] {
        for &(cols, rows) in &[(120u16, 30u16), (200, 50), (80, 24), (80, 60), (60, 80), (50, 40)] {
            for (hour, level) in [(13.0, 1), (23.0, 1), (13.0, 2), (13.0, 3)] {
                for view in [3, 5] {
                    scs.push(Sc { hour, level: Some(level), at, ..Sc::new(cols, rows, out, view) });
                }
            }
        }
        for data in [Data::DiskFull, Data::DiskEmpty] {
            scs.push(Sc { data, at, level: Some(1), ..Sc::new(120, 40, out, 5) });
            scs.push(Sc { data, at, level: Some(1), ..Sc::new(120, 30, out, 3) });
        }
    }
    let scale = 2usize;
    for sc in scs {
        let name = sc.name();
        if !only.is_empty() && !only.split(',').all(|o| name.contains(o)) {
            continue;
        }
        let n = (sc.at * 4.0).round() as usize;
        play(&sc, 4.0, &mut |_, shot, k| {
            if k != n {
                return;
            }
            for (i, (cv, _)) in shot.imgs.iter().enumerate() {
                let (w, h) = (cv.w as usize * scale, cv.h as usize * scale);
                let mut rgb = vec![0u8; w * h * 3];
                for y in 0..h {
                    for x in 0..w {
                        let p = cv.px[(y / scale) * cv.w as usize + x / scale];
                        for c in 0..3 {
                            rgb[(y * w + x) * 3 + c] = p[c].clamp(0.0, 255.0) as u8;
                        }
                    }
                }
                let _ = crate::render::write_png(&format!("{dir}/{name}_{i}.png"), w, h, &rgb);
            }
        });
    }
}

/// A clip of the pictures alone (tests only, ignored): `CLIP_OUT=dir` writes the Disk view's
/// tree panel (and the garden) every frame of a 12 s stretch at 8 fps, standard and HD, by
/// day and at night, as `dir/<scenario>/f000.png`.
#[test]
#[ignore]
fn picture_clip() {
    let Ok(dir) = std::env::var("CLIP_OUT") else { return };
    // (CLIP_T=t0,secs,fps and CLIP_SIZE=COLSxROWS override the stretch and the window)
    let env = |k: &str| std::env::var(k).ok();
    let tv: Vec<f64> = env("CLIP_T").map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    let (t0, secs, fps) = if tv.len() == 3 { (tv[0], tv[1], tv[2]) } else { (24.0, 12.0, 8.0) };
    let (cols, rows) = env("CLIP_SIZE").and_then(|v| v.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((160, 45));
    for out in [Out::Kitty, Out::Hd] {
        for (view, hour) in [(5, 13.0), (5, 23.0), (3, 13.0)] {
            let sc = Sc { hour, level: Some(1), at: t0 + secs, ..Sc::new(cols, rows, out, view) };
            let sub = format!("{dir}/{}", sc.name());
            std::fs::create_dir_all(&sub).unwrap();
            let first = (t0 * fps) as usize;
            play(&sc, fps, &mut |_, shot, k| {
                if k < first {
                    return;
                }
                if let Some((cv, _)) = shot.imgs.last() {
                    let (w, h) = (cv.w as usize, cv.h as usize);
                    let rgb: Vec<u8> = cv.px.iter().flat_map(|p| p.map(|v| v.clamp(0.0, 255.0) as u8)).collect();
                    let _ = crate::render::write_png(&format!("{sub}/f{:03}.png", k - first), w, h, &rgb);
                }
            });
        }
    }
}

/// The Seedwyrm against the garden (tests only, ignored): sends one (each look in turn) at
/// `WYRM_AT` s (default 20) to the second sprout's bed and writes the garden picture, standard
/// at 4x and HD at 2x (the same size on screen), at `u` 0.4 of the flight, and prints the
/// wyrm's box (what differs from the same garden without it) as a share of the garden height.
///   WYRM_OUT=dir [WYRM_SIZES=150x40,120x40] [WYRM_VIEWS=3,7] [WYRM_U=0.4] cargo test --release wyrm_scale_sheet -- --ignored --nocapture
#[test]
#[ignore]
fn wyrm_scale_sheet() {
    let Ok(dir) = std::env::var("WYRM_OUT") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or(d.into());
    let at: f64 = env("WYRM_AT", "20").parse().unwrap();
    let want_u: f32 = env("WYRM_U", "0.4").parse().unwrap();
    let sizes: Vec<(u16, u16)> =
        env("WYRM_SIZES", "150x40,120x40").split(',').filter_map(|v| v.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).collect();
    let views: Vec<usize> = env("WYRM_VIEWS", "3").split(',').filter_map(|v| v.parse().ok()).collect();
    let looks: Vec<u32> = env("WYRM_LOOKS", "0,1,2,3,4").split(',').filter_map(|v| v.parse().ok()).collect();
    let fps = 16.0;
    for &(cols, rows) in &sizes {
        for &view in &views {
            for out in [Out::Kitty, Out::Hd] {
                for &look in &looks {
                    let sc = Sc { level: Some(1), at: at + 25.0, ..Sc::new(cols, rows, out, view) };
                    let scale = if out == Out::Hd { 2 } else { 4 };
                    // (k, picture) at the wanted moment, then the same frame with no flight
                    let mut got: Option<(usize, i32, i32, Vec<[f32; 3]>)> = None;
                    play_with(
                        &sc,
                        fps,
                        &mut |app, k| {
                            if k == 0 {
                                app.garden.choreo.wyrm_n = look;
                            }
                            if k == (at * fps) as usize {
                                let x = app.beds.iter().flat_map(|b| b.sprouts.iter()).nth(1).map(|s| s.x as f32 + 5.0);
                                app.garden.ev_tree(choreo::Kind::Wyrm, app.t, x);
                            }
                        },
                        &mut |app, shot, k| {
                            let Some((u, dur, ..)) = app.garden.choreo.flight(app.t) else { return };
                            // (only the flight sent here, not one the demo sent)
                            if got.is_some() || u < want_u || app.t - ((u * dur) as f64) < at - 0.1 {
                                return;
                            }
                            if let Some((cv, _)) = shot.imgs.first() {
                                got = Some((k, cv.w, cv.h, cv.px.clone()));
                            }
                        },
                    );
                    // WYRM_CLIP=secs: also every frame from that moment on, as `<name>_look<n>/f000.png`
                    if let Some(secs) = std::env::var("WYRM_CLIP").ok().and_then(|v| v.parse::<f64>().ok())
                        && let Some((k0, ..)) = &got
                    {
                        let (k0, sub) = (*k0, format!("{dir}/{}_look{look}", sc.name()));
                        std::fs::create_dir_all(&sub).unwrap();
                        let k1 = k0 + (secs * fps) as usize;
                        let sc2 = Sc { at: (k1 as f64 / fps).max(sc.at), ..sc };
                        play_with(
                            &sc2,
                            fps,
                            &mut |app, k| {
                                if k == 0 {
                                    app.garden.choreo.wyrm_n = look;
                                }
                                if k == (at * fps) as usize {
                                    let x = app.beds.iter().flat_map(|b| b.sprouts.iter()).nth(1).map(|s| s.x as f32 + 5.0);
                                    app.garden.ev_tree(choreo::Kind::Wyrm, app.t, x);
                                }
                            },
                            &mut |_, shot, k| {
                                if !(k0..k1).contains(&k) {
                                    return;
                                }
                                let Some((cv, _)) = shot.imgs.first() else { return };
                                let (ww, hh) = (cv.w as usize * scale, cv.h as usize * scale);
                                let mut rgb = vec![0u8; ww * hh * 3];
                                for y in 0..hh {
                                    for x in 0..ww {
                                        let p = cv.px[(y / scale) * cv.w as usize + x / scale];
                                        for c in 0..3 {
                                            rgb[(y * ww + x) * 3 + c] = p[c].clamp(0.0, 255.0) as u8;
                                        }
                                    }
                                }
                                let _ = crate::render::write_png(&format!("{sub}/f{:03}.png", k - k0), ww, hh, &rgb);
                            },
                        );
                    }
                    let Some((kk, w, h, px)) = got else {
                        eprintln!("{} look {look}: no flight", sc.name());
                        continue;
                    };
                    let mut base = vec![];
                    play_with(
                        &sc,
                        fps,
                        &mut |app, k| {
                            if k == 0 {
                                app.garden.choreo.wyrm_n = look
                            }
                        },
                        &mut |_, shot, k| {
                            if k == kk
                                && let Some((cv, _)) = shot.imgs.first()
                            {
                                base = cv.px.clone();
                            }
                        },
                    );
                    let (mut x0, mut x1, mut y0, mut y1) = (w, -1, h, -1);
                    // (only above the ground band: the seed and the sprouts' reactions stay out)
                    for y in 0..h {
                        for x in 0..w {
                            let i = (y * w + x) as usize;
                            if base.len() == px.len() && (0..3).any(|c| (px[i][c] - base[i][c]).abs() > 12.0) {
                                x0 = x0.min(x);
                                x1 = x1.max(x);
                                y0 = y0.min(y);
                                y1 = y1.max(y);
                            }
                        }
                    }
                    let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
                    eprintln!(
                        "WYRM {:>22} look {look}: box {bw}x{bh} px of a {w}x{h} garden: {:.3} x {:.3} of the height",
                        sc.name(),
                        bw as f32 / h as f32,
                        bh as f32 / h as f32
                    );
                    let (ww, hh) = (w as usize * scale, h as usize * scale);
                    let mut rgb = vec![0u8; ww * hh * 3];
                    for y in 0..hh {
                        for x in 0..ww {
                            let p = px[(y / scale) * w as usize + x / scale];
                            for c in 0..3 {
                                rgb[(y * ww + x) * 3 + c] = p[c].clamp(0.0, 255.0) as u8;
                            }
                        }
                    }
                    let _ = crate::render::write_png(&format!("{dir}/{}_look{look}.png", sc.name()), ww, hh, &rgb);
                    let _ = std::fs::write(format!("{dir}/{}_look{look}.box", sc.name()), format!("{} {} {} {} {scale}\n", x0, y0, bw, bh));
                }
            }
        }
    }
}

// ---------------------------------------------------------------- the extras in the demo's round

/// One demo round with the data ticking twice a second, drawn only just before each of `at` (s):
/// the garden's final pixels there.
fn demo_round(sc: &Sc, on: extras::On, at: &[f64]) -> Vec<Vec<super::color::Rgb>> {
    let (mut app, mut term) = setup(sc);
    app.garden.extras.on = on;
    let base = when_at(sc.hour);
    let fps = 8.0;
    let mut got = vec![];
    for k in 0..=(at.iter().fold(0.0f64, |a, b| a.max(*b)) * fps) as usize {
        app.t = k as f64 / fps;
        if k % 4 == 0 {
            let when = base + app.t;
            sim_tick_with(&mut app, sc.cols, when, &mut |a| act(sc, a));
        }
        app.ease(1.0 / fps as f32);
        // (long enough for a 0.4 s hold, HD's 1.5 s layer fade and the sprouts' own motion)
        if !at.iter().any(|a| (a - 2.0..=*a).contains(&app.t)) {
            continue;
        }
        term.draw(|f| views::draw(f, &mut app)).unwrap();
        if at.contains(&app.t) {
            got.push(app.cv.px.clone());
        }
    }
    got
}

/// `--demo` really shows each extra, on the screen and at its time, not only in some flag: the
/// final pixels are compared with a twin that has that one switched off (`SHOWS` in each file).
#[test]
fn the_demo_round_shows_every_extra() {
    use extras::{On, Who};
    let all = On { year: true, rain: true, visitors: true, border: true, week: true };
    let checks: Vec<(Who, &[(f64, bool)])> = vec![
        (Who::Year, extras::year::SHOWS),
        (Who::Rain, extras::rain::SHOWS),
        (Who::Visitors, extras::visitors::SHOWS),
        (Who::Border, extras::border::SHOWS),
        (Who::Week, extras::week::SHOWS),
    ];
    for out in [Out::Blocks, Out::Ansi256, Out::Kitty, Out::Hd] {
        // (half blocks at 120x40 have no room for a visitor: it needs 160x44 there)
        let (cols, rows) = if matches!(out, Out::Blocks | Out::Ansi256) { (160, 44) } else { (120, 40) };
        let sc = Sc::new(cols, rows, out, 3);
        for (who, shows) in &checks {
            if shows.is_empty() {
                continue;
            }
            let mut at: Vec<f64> = shows.iter().map(|s| s.0).collect();
            at.sort_by(f64::total_cmp);
            let mut off = all;
            match who {
                Who::Year => off.year = false,
                Who::Rain => off.rain = false,
                Who::Visitors => off.visitors = false,
                Who::Border => off.border = false,
                Who::Week => off.week = false,
            }
            let (a, b) = (demo_round(&sc, all, &at), demo_round(&sc, off, &at));
            for (k, t) in at.iter().enumerate() {
                let n = a[k].iter().zip(&b[k]).filter(|(p, q)| (0..3).any(|i| (p[i] - q[i]).abs() > 8.0)).count();
                let want = shows.iter().any(|s| s.0 == *t && s.1);
                assert_eq!(n >= 8, want, "{who:?} at {t} s in {out:?}: {n} px differ from the twin without it");
            }
        }
    }
}

/// The year in a small half-block window, where there is little grass: it still shows, and its
/// turns are crossfades.
#[test]
fn the_year_shows_and_turns_softly_in_a_small_window() {
    use extras::On;
    let sc = Sc { at: 43.5, ..Sc::new(120, 40, Out::Blocks, 3) };
    let at: Vec<f64> = extras::year::SHOWS.iter().map(|s| s.0).collect();
    let (a, b) = (demo_round(&sc, On { year: true, ..On::default() }, &at), demo_round(&sc, On::default(), &at));
    for (k, t) in at.iter().enumerate() {
        let n = a[k].iter().zip(&b[k]).filter(|(p, q)| dist(**p, **q) > 8.0).count();
        assert!(n >= 20, "at {t} s: only {n} px of it");
    }
    let mut last: Option<Canvas> = None;
    let (mut turns, mut season) = (0, None);
    play(&sc, 16.0, &mut |app, _, k| {
        let t = k as f64 / 16.0;
        let now = app.garden.extras.year.dress().map(|d| d.season);
        turns += (season.is_some() && now != season) as i32;
        season = now;
        if [19.0, 28.0, 42.0].iter().any(|s| (s - 0.2..s + 1.2).contains(&t)) {
            if let Some(l) = &last {
                let worst = super::garden::motion_tests::pops(l, &app.cv).into_iter().max_by_key(|p| p.0);
                assert!(worst.is_none_or(|p| p.0 < 20), "a pop at {t:.2} s: {worst:?}");
            }
            last = Some(copy(&app.cv));
        } else {
            last = None;
        }
    });
    assert_eq!(turns, 3, "summer, autumn, winter");
}

/// The Disk panel draws no garden, so it turns the season itself; and the app has asked whose
/// season it is.
#[test]
fn the_disk_panel_turns_with_the_year() {
    use garden::Season::{Spring, Summer};
    for out in [Out::Blocks, Out::Hd] {
        let sc = Sc { at: 22.0, ..Sc::new(120, 40, out, 5) };
        let mut worn = vec![];
        play(&sc, 2.0, &mut |app, _, k| {
            if [32, 44].contains(&k) {
                worn.extend(app.garden.extras.year.dress().map(|d| d.season));
            }
        });
        assert_eq!(worn, [Spring, Summer]);
    }
    assert!(land::hemisphere_is_set());
}

// ---------------------------------------------------------------- the heirloom border

/// The app on the demo with only the border on, held at `held` days (`None`: the script), drawn
/// for the last 2 s before each of `at`; when the footer first told of a plant, and the footer as
/// it was last drawn.
fn border_round(sc: &Sc, on: bool, held: Option<&str>, at: &[f64], look: &mut dyn FnMut(&App, usize)) -> (Option<f64>, String) {
    let (mut app, mut term) = setup(sc);
    app.garden.extras.on = extras::On { border: on, ..Default::default() };
    app.garden.extras.held = held.map(|v| extras::Held { who: extras::Who::Border, variant: v.into() });
    let (base, mut told) = (when_at(sc.hour), None);
    for k in 0..=(at.iter().fold(0.0f64, |a, b| a.max(*b)) * 8.0) as usize {
        app.t = k as f64 / 8.0;
        if k % 4 == 0 {
            let when = base + app.t;
            sim_tick_with(&mut app, sc.cols, when, &mut |a| act(sc, a));
        }
        if told.is_none() && app.msg.as_ref().is_some_and(|m| m.0.contains("spiral succulent")) {
            told = Some(app.t);
        }
        app.ease(0.125);
        if !at.iter().any(|a| (a - 2.0..=*a).contains(&app.t)) {
            continue;
        }
        term.draw(|f| views::draw(f, &mut app)).unwrap();
        if let Some(i) = at.iter().position(|a| *a == app.t) {
            look(&app, i);
        }
    }
    let buf = term.backend().buffer();
    let foot = (0..sc.cols).map(|x| buf[(x, sc.rows - 1)].symbol()).collect();
    (told, foot)
}

#[test]
fn the_demo_opens_a_border_plant() {
    for (cols, rows, out) in [(120, 40, Out::Blocks), (120, 40, Out::Ansi256), (120, 40, Out::Kitty), (120, 40, Out::Hd), (80, 24, Out::Blocks)] {
        let sc = Sc::new(cols, rows, out, 3);
        let mut px = [vec![], vec![]];
        let mut told = [None; 2];
        for (j, held) in [None, Some("149")].into_iter().enumerate() {
            let foot;
            (told[j], foot) = border_round(&sc, true, held, &[12.0, 18.0], &mut |app, _| px[j].push(app.cv.px.clone()));
            assert_eq!(foot.contains("spiral succulent · 150 days"), j == 0, "{}: the footer says {foot:?}", sc.name());
        }
        assert!(told[0].is_some_and(|t| (12.5..14.0).contains(&t)) && told[1].is_none(), "{}: told at {told:?}", sc.name());
        let n = |i: usize| px[0][i].iter().zip(&px[1][i]).filter(|(p, q)| (0..3).any(|c| (p[c] - q[c]).abs() > 8.0)).count();
        assert!(n(0) == 0 && n(1) >= 8, "{}: {} px differ before the day, {} after", sc.name(), n(0), n(1));
    }
}

/// Every look, once each at another size: an empty border changes nothing, a planted one shows,
/// keeps to its slots and behind the leaves, and the thermometer doesn't mind it.
#[test]
fn the_border_keeps_to_its_place_in_every_look() {
    for (cols, rows, out) in [(80, 24, Out::Blocks), (120, 40, Out::Ansi256), (160, 44, Out::Kitty), (200, 53, Out::Hd)] {
        for (days, level) in [("0", 1), ("149", 1), ("300", 1), ("300", 3)] {
            let sc = Sc { level: Some(level), ..Sc::new(cols, rows, out, 3) };
            let mut bare = (vec![], 0.0);
            border_round(&sc, false, Some(days), &[8.0], &mut |app, _| bare = (app.cv.px.clone(), app.garden.dock_x));
            border_round(&sc, true, Some(days), &[8.0], &mut |app, _| {
                let what = format!("{} at {days} days", sc.name());
                assert_eq!(app.garden.dock_x, bare.1, "{what}: the thermometer");
                let rooms = app.garden.extras.border.rooms(if out == Out::Hd { 2 } else { 1 });
                let mut n = 0;
                for (i, _) in app.cv.px.iter().zip(&bare.0).enumerate().filter(|(_, (a, b))| a != b) {
                    let (x, y) = (i as i32 % app.cv.w, i as i32 / app.cv.w);
                    n += 1;
                    assert!(rooms.iter().any(|r| (r.0..=r.1).contains(&x)), "{what}: a pixel at {x},{y} is in no slot ({rooms:?})");
                    let leaf = match out {
                        Out::Hd => app.hd.layer().is_some_and(|l| y <= l.leaf_bottom[x as usize]),
                        _ => app.garden.tree.covers(x, y),
                    };
                    assert!(!leaf, "{what}: over a leaf at {x},{y}");
                    if out == Out::Ansi256 {
                        let c = app.cv.px[i];
                        assert_eq!(c, land::snap256(c), "{what}: a colour that would speckle at {x},{y}");
                    }
                }
                assert!(if days == "0" { n == 0 } else { n > 8 }, "{what}: {n} px differ");
            });
        }
    }
}

/// While an agent writes, every read of the logs publishes a partial page first: the border waits
/// for the finished one.
#[test]
fn the_border_waits_for_a_finished_read() {
    let (mut app, _) = setup(&Sc::new(120, 40, Out::Blocks, 3));
    app.script = None;
    app.garden.extras.on = extras::On { border: true, ..Default::default() };
    for (days, scanning, want) in
        [(7, true, None), (149, false, Some(149)), (60, true, Some(149)), (150, true, Some(149)), (149, false, Some(149)), (150, false, Some(150))]
    {
        let page = crate::tokens::page::Page { day: crate::tokens::page::Day { active: days, ..Default::default() }, ..Default::default() };
        *app.tokens.sh.lock().unwrap() = crate::tokens::Summary { ready: true, scanning, page: std::sync::Arc::new(page), ..Default::default() };
        app.refresh_tokens();
        extras::tick(&mut app);
        assert_eq!(app.garden.extras.border.known(), want, "{days} days, still reading: {scanning}");
        let told = app.msg.as_ref().is_some_and(|m| m.0.contains("spiral succulent"));
        assert_eq!(told, want == Some(150));
    }
}

/// In HD the pond is there whenever it fits, and a full bed ends in a mailbox: whatever the window,
/// the newest plant has a place clear of both.
#[test]
fn the_newest_plant_shows_in_every_hd_window() {
    for (cols, rows) in [(80, 24), (84, 44), (88, 40), (100, 53), (104, 53), (120, 44), (128, 44), (148, 53), (160, 44)] {
        let sc = Sc { level: Some(1), ..Sc::new(cols, rows, Out::Hd, 3) };
        for days in ["75", "150"] {
            border_round(&sc, true, Some(days), &[4.0], &mut |app, _| {
                let on = app.garden.extras.border.on_show();
                let have = extras::border::DAYS.iter().filter(|d| **d <= days.parse().unwrap()).count();
                assert!(!on.is_empty() && on == (have - on.len()..have).collect::<Vec<_>>(), "{cols}x{rows} at {days} days: only {on:?} show");
                let geo = &app.hd.layer().unwrap().geo;
                let bed = geo.beds.iter().filter(|b| b.lift == 0).map(|b| b.x1).max().unwrap_or(0);
                for (x0, x1) in app.garden.extras.border.rooms(2) {
                    assert!(x0 > bed + 14, "{cols}x{rows}: {x0} is behind the mailbox of a bed to {bed}");
                    assert!(geo.spots.pond.is_none_or(|p| x0 > p.1 + 3 || x1 < p.0 - 3), "{cols}x{rows}: {x0}..{x1} is in the pond");
                }
            });
        }
    }
}

/// Queue rain says something about now, and about this machine's garden: nothing of it shows
/// over the Works or in the rewind, and it is there again when the garden is live.
#[test]
fn rain_stays_out_of_the_works_and_the_rewind() {
    let raining = |app: &App| app.garden.extras.rain.presence() > 0.0;
    let held = |app: &mut App, k: usize| {
        if k == 0 {
            app.garden.extras.held = extras::Held::parse("rain");
        }
    };
    let sc = Sc { at: 4.0, ..Sc::new(120, 40, Out::Kitty, 8) };
    let mut frames = 0;
    play_with(&sc, 8.0, &mut |app, k| held(app, k), &mut |app, _, _| {
        assert!(!raining(app), "rain over the Works");
        frames += 1;
    });
    assert!(frames > 30);
    let sc = Sc { at: 40.0, ..Sc::new(120, 40, Out::Kitty, 3) };
    let (mut live, mut past, mut again) = (0, 0, 0);
    let mut said = String::new();
    play_with(
        &sc,
        8.0,
        &mut |app, k| {
            held(app, k);
            match k {
                200 => _ = rewind::key(app, crossterm::event::KeyCode::Char('[')),
                240 => rewind::go_live(app),
                _ => {}
            }
        },
        &mut |app, _, k| match (app.rw.on, k) {
            (true, _) => {
                assert!(!raining(app), "rain in the past");
                past += 1;
            }
            (_, 0..40) if app.msg.is_some() => said = app.msg.clone().unwrap().0,
            (_, 100..200) => live += raining(app) as i32,
            (_, 245..) => again += raining(app) as i32,
            _ => {}
        },
    );
    // (the footer names it, with the load the demo acts: 1.9 per core)
    assert!(said.starts_with("rain: load ") && said.contains(" on "), "the footer said {said:?}");
    assert!(live == 100 && past >= 30 && again > 50, "live {live}, past {past}, live again {again}");
}

/// A line that waited for the footer still has to be true when it is shown: no rain's line in the
/// rewind, no visitor's once it has passed. And a filter that is being typed is never covered.
#[test]
fn a_footer_line_is_checked_again_when_its_turn_comes() {
    use crossterm::event::KeyCode::Char;
    let foot = |s: &Shot| -> String {
        let w = s.buf.area.width as usize;
        s.buf.content[s.buf.content.len() - w..].iter().map(|c| c.symbol()).collect()
    };
    // the demo's shower begins at 32 s, while the footer is busy; the garden is rewound at 33 s
    let sc = Sc { at: 46.0, ..Sc::new(160, 44, Out::Blocks, 3) };
    let (mut busy, mut past) = (0, 0);
    play_with(
        &sc,
        8.0,
        &mut |app, k| match k {
            0 => app.garden.extras.on = extras::On { rain: true, ..Default::default() },
            254 => app.flash("a key's reply"),
            264 => _ = rewind::key(app, Char('[')),
            _ => {}
        },
        &mut |app, shot, k| {
            let rain = foot(shot).contains("rain: load");
            busy += (k > 256 && k < 264 && foot(shot).contains("a key's reply")) as i32;
            past += app.rw.on as i32;
            assert!(!(app.rw.on && rain), "rain is announced in the past, at {} s", k as f64 / 8.0);
        },
    );
    assert!(busy > 0 && past > 60, "busy {busy}, past {past}");
    // the footer is held for the whole of Cloudback's pass (1 to 12 s)
    let sc = Sc { at: 20.0, ..Sc::new(160, 44, Out::Blocks, 3) };
    play_with(
        &sc,
        8.0,
        &mut |app, k| {
            if k == 0 {
                app.garden.extras.on = extras::On { visitors: true, ..Default::default() };
                app.flash_for("a long reply", 14.0);
            }
        },
        &mut |_, shot, k| assert!(!foot(shot).contains("passes by"), "a line too late, at {} s", k as f64 / 8.0),
    );
    // the rain's line waits behind a key's reply; then a filter is typed in Ops
    let sc = Sc { at: 42.0, ..Sc::new(160, 44, Out::Blocks, 3) };
    let (mut typed, mut after) = (0, 0);
    let none = crossterm::event::KeyModifiers::NONE;
    play_with(
        &sc,
        8.0,
        &mut |app, k| match k {
            0 => app.garden.extras.on = extras::On { rain: true, ..Default::default() },
            254 => app.flash("a key's reply"),
            262 => {
                app.view = 0;
                app.key(Char('/'), none);
                app.key(Char('d'), none);
            }
            300 => _ = app.key(crossterm::event::KeyCode::Enter, none),
            _ => {}
        },
        &mut |app, shot, k| {
            if app.filtering {
                assert!(foot(shot).contains("filter: d"), "at {} s: {}", k as f64 / 8.0, foot(shot));
                assert!(app.msg.as_ref().is_some_and(|m| m.0 == "a key's reply"), "a line nobody saw");
                typed += 1;
            }
            after += (k > 300 && foot(shot).contains("rain: load")) as i32;
        },
    );
    assert!(typed == 38 && after > 0, "typed {typed}, after {after}");
}

/// Where the garden is too low for a visitor the footer tells it alone; with room it says who
/// passes.
#[test]
fn without_room_a_visitor_is_only_told() {
    for (cols, rows, out, view, room) in [
        (80, 24, Out::Blocks, 3, false),
        (120, 40, Out::Blocks, 3, false),
        (160, 44, Out::Blocks, 3, true),
        (120, 40, Out::Hd, 3, true),
        // (both views at once: a strip too short to be drawn at all)
        (120, 30, Out::Blocks, 7, false),
        (120, 18, Out::Kitty, 7, false),
    ] {
        let sc = Sc { at: 3.0, ..Sc::new(cols, rows, out, view) };
        let mut foot = String::new();
        play(&sc, 8.0, &mut |_, shot, _| {
            let b = shot.buf;
            foot = (b.area.height.saturating_sub(3)..b.area.height).flat_map(|y| (0..b.area.width).map(move |x| b[(x, y)].symbol())).collect();
        });
        assert!(foot.contains("demo: a record day"), "{}: {foot}", sc.name());
        assert_eq!(foot.contains("Cloudback passes by"), room, "{}: {foot}", sc.name());
    }
}

/// Rewind entered with a visitor on stage: it goes under the crossfade, so no frame of the way
/// into the past changes more than it does without one.
#[test]
fn a_visitor_leaves_under_the_rewind_crossfade() {
    let (fps, enter) = (16.0, 48.5);
    let hard = |out: Out, on: bool| -> usize {
        let sc = Sc { at: enter + 1.0, ..Sc::new(120, 40, out, 3) };
        let mut prev: Option<Vec<super::color::Rgb>> = None;
        let mut worst = 0;
        play_with(
            &sc,
            fps,
            &mut |app, k| {
                if k == 0 {
                    app.garden.extras.on = extras::On { visitors: on, ..Default::default() };
                }
                // (`play` leaves the journal out: the live loop keeps it on each tick)
                rewind::tick(app);
                if k as f64 == enter * fps {
                    assert_eq!(app.garden.extras.visitors.touched > 0, on, "{out:?}: on stage");
                    rewind::key(app, KeyCode::Char('['));
                    assert!(app.rw.on, "rewound");
                }
            },
            &mut |app, _, k| {
                let t = k as f64 / fps;
                if t >= enter
                    && let Some(a) = prev.as_ref().filter(|a| a.len() == app.cv.px.len())
                {
                    worst = worst.max(a.iter().zip(&app.cv.px).filter(|(p, q)| (0..3).any(|i| (p[i] - q[i]).abs() > 70.0)).count());
                }
                if t > enter - 0.2 {
                    prev = Some(app.cv.px.clone());
                }
                if t > enter {
                    assert_eq!(app.garden.extras.visitors.touched, 0, "nobody passes in the past");
                }
            },
        );
        worst
    };
    for out in [Out::Kitty, Out::Hd] {
        let (with, without) = (hard(out, true), hard(out, false));
        assert!(with <= without + 8, "{out:?}: {with} px changed hard, {without} without a visitor");
    }
}

/// At 80 columns the footer's figures cut a message short: the fact itself comes before the cut.
#[test]
fn the_footer_keeps_the_fact_at_80_columns() {
    let run = crate::progress::Run::demo("demo-lab/lr5-s2", "lr5-s2", 100.0, 1.0);
    let mut page = crate::tokens::page::Page::default();
    (page.day.rank, page.day.active, page.day.week[6].u.output) = (1, 149, 2_400_000);
    for (who, want) in [(extras::visitors::Guest::Whale, "record day: 2.4M tokens"), (extras::visitors::Guest::Tortoise, "over 24h: lr5-s2")] {
        let words = extras::visitors::words(who, Some(&page), Some(&run)).unwrap();
        let mut foot = String::new();
        play_with(&Sc { at: 1.0, ..Sc::new(80, 24, Out::Blocks, 3) }, 8.0, &mut |app, _| app.flash(&words), &mut |_, shot, _| {
            let b = shot.buf;
            foot = (b.area.height.saturating_sub(3)..b.area.height).flat_map(|y| (0..b.area.width).map(move |x| b[(x, y)].symbol())).collect();
        });
        assert!(foot.contains(want), "{foot}");
    }
}

/// `E` names a visitor only when it really comes: not in calm, without room or while one passes.
#[test]
fn a_called_visitor_is_named_only_when_it_comes() {
    let come = [(7, "demo: Cloudback"), (8, "demo: the Old Tortoise can't come now")];
    let none = [(7, "demo: Cloudback can't come now"), (8, "demo: the Old Tortoise can't come now")];
    for (cols, rows, calm, want) in [(160, 44, false, come), (120, 40, false, none), (160, 44, true, none)] {
        let sc = Sc { at: 14.0, calm, ..Sc::new(cols, rows, Out::Blocks, 3) };
        let mut said = vec![];
        play_with(
            &sc,
            8.0,
            &mut |app, k| {
                // (after the script's own whale has gone)
                if let Some(e) = [104, 112].iter().position(|f| *f == k) {
                    app.demo_k = want[e].0;
                    app.demo_event();
                    said.push(app.msg.as_ref().unwrap().0.clone());
                }
            },
            &mut |_, _, _| {},
        );
        assert_eq!(said, want.map(|w| w.1), "{}", sc.name());
    }
}
