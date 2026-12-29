//! v2 postcard: runs the garden headless on a simulated clock (like the golden harness) and
//! hands back the scene canvas pixels only (no text cells, so no names), plus counts for the
//! caption. `--demo` is fully synthetic and deterministic; otherwise two real data ticks are
//! taken and the garden then plays on from that moment.
use super::*;
use crate::collect::Snapshot;

pub struct Capture {
    pub w: usize,
    pub h: usize,
    /// 8-bit RGB scene frames at `fps`
    pub frames: Vec<Vec<[u8; 3]>>,
    pub when: f64,
    pub runs: usize,
    pub agents: usize,
    /// batch finish time (latest of the projects still running), if any run is moving
    pub batch_eta: Option<f64>,
    pub all_done: bool,
    pub labels: Vec<String>,
}

/// The strain level the demo card is held at: "working", so the bees are out.
const DEMO_LEVEL: Option<i32> = Some(1);

/// The demo's data ticks run until here (s into its script): through `lr4 s1` finishing at
/// ~15.7 s, and stopping short of the stall scripted at 20 s.
pub const DEMO_DATA_UNTIL: f64 = 19.5;

/// The fixed instant the demo postcard is dated (a late afternoon, local time).
pub fn demo_when() -> f64 {
    let base = 1_795_400_000.0; // late November 2026
    let h = crate::fmt::local_hour(base);
    // ROOTOP_POSTCARD_HOUR=21.5: another (still fixed) hour of the demo day
    let hour = std::env::var("ROOTOP_POSTCARD_HOUR").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(18.25);
    base - h * 3600.0 + hour.clamp(0.0, 23.99) * 3600.0
}

/// The golden harness's synthetic machine (demo only: nothing about this Mac).
fn demo_snapshot(when: f64) -> Snapshot {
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
        thermal: 0,
        load: 3.5,
        nprocs: 620,
        uptime: 76_000.0,
        ..Default::default()
    }
}

/// One data tick in the live loop's order. `snap`: a synthetic snapshot, or `None` to collect.
fn tick(app: &mut App, cols: i32, snap: Option<Snapshot>) {
    match snap {
        Some(s) => app.m.tick_with(s),
        None => app.m.tick(),
    }
    app.refresh_tokens();
    if app.fs_at < 0.0 {
        app.fs =
            if app.script.is_some() { crate::sys::Fs { total: 500_000_000_000, free: 155_000_000_000 } } else { crate::sys::statfs("/System/Volumes/Data") };
        app.disk_s = app.fs.free as f32 / app.fs.total.max(1) as f32;
        app.fs_at = app.t;
    }
    app.act_demo();
    if let Some(l) = DEMO_LEVEL
        && app.script.is_some()
    {
        // the demo card holds the "working" strain level: bees out on their loops
        app.force_level = Some(l);
        app.m.snap.machine = [0.18, 0.55, 0.85, 0.97][l.clamp(0, 3) as usize];
    }
    app.m.disk_free_frac = app.fs.free as f32 / app.fs.total.max(1) as f32;
    app.settle_tick(cols);
    app.tick_at = app.t;
    let keep: Vec<String> = app.beds.iter().flat_map(|b| b.sprouts.iter().map(|s| s.key.clone())).collect();
    let keep_ref: Vec<&str> = keep.iter().map(|s| s.as_str()).collect();
    app.garden.forget(&keep_ref);
}

/// The garden strip's scene without its text: what the kitty path would send.
fn draw_scene(app: &mut App, cols: i32, rows: i32) {
    let (pxc, pyr) = (2, 4);
    let (w, h) = (cols * pxc, rows * pyr);
    app.garden_rows = rows;
    app.cv.pxc = pxc;
    app.cv.pyr = pyr;
    app.cv.resize(w, h);
    app.cv.overlays.clear();
    let mut weeds = [0f32; 3];
    for (k, o) in app.m.snap.others.iter().take(3).enumerate() {
        weeds[k] = o.cpu;
    }
    if app.garden.extras.year.turning() {
        app.garden.extras.year.turn();
    }
    let si = garden::SceneIn {
        t: app.t,
        hour: skyclock::hour_at(app.m.snap.when.max(1.0)),
        heat: app.heat,
        change_t: app.change_t,
        mem: app.mem_s,
        disk: app.disk_s,
        disk_low: app.disk_low_s,
        cpu: app.cpu_s,
        beds: &app.beds,
        weeds,
        right_x: app.right_x,
        compact: app.compact,
        fade: ((app.t / 0.6) as f32).clamp(0.0, 1.0),
        season: app.garden.extras.year.season(app.season),
    };
    app.garden.draw(&mut app.cv, &si);
    for x in 0..w {
        let c = app.cv.get(x, h - 1);
        app.cv.set(x, h - 1, color::mix(c, color::BG, 0.65));
    }
}

fn rgb8(cv: &Canvas) -> Vec<[u8; 3]> {
    cv.px.iter().map(|p| [p[0].clamp(0.0, 255.0) as u8, p[1].clamp(0.0, 255.0) as u8, p[2].clamp(0.0, 255.0) as u8]).collect()
}

/// Run the garden at `cols`×`rows` cells (2×4 scene pixels each): `warm` seconds of settling,
/// then `n` frames at `fps`.
pub fn capture(cfg: Config, demo: bool, cols: u16, rows: u16, warm: f64, n: usize, fps: f64) -> Capture {
    DEMO.store(demo, std::sync::atomic::Ordering::Relaxed);
    POSTCARD_QUIET.store(true, std::sync::atomic::Ordering::Relaxed);
    let cfg = if demo { Config { graphics: "auto".into(), ..Default::default() } } else { cfg };
    let mut app = App::new(cfg, Some(3));
    app.view = 2;
    app.caps = kitty::Caps { graphics: true, cell_w: 8, cell_h: 17, hd: false };
    app.term = (cols, rows);
    app.calm = false;
    app.garden_rows = rows as i32;
    // a 12-fps GIF of ~9.5 s: the Seedwyrm crosses in 6 s, so the loop closes once it is gone
    app.garden.wyrm_secs = Some(6.0);
    // (the soil dive runs ~25 s: it would break the loop)
    app.garden.no_dive = true;
    // (and no extra begins or moves)
    app.garden.extras.still = true;
    if !demo && let Ok(mut g) = app.disk.sh.lock() {
        g.recent.clear(); // the quiet disk stand-in has made-up files: none on a real card
    }
    let (c, r) = (cols as i32, rows as i32);
    let base = if demo { demo_when() } else { 0.0 };
    // data: demo ticks on the simulated clock through the warm-up (the script stays in its calm
    // opening); live, two real samples 0.7 s apart. Then the data holds still and only the
    // garden's own motion plays, so the loop can close.
    let mut next_tick = 0.0;
    let total = (warm * fps).round() as usize + n;
    let mut frames = Vec::with_capacity(n);
    let k0 = total - n;
    for k in 0..total {
        app.t = k as f64 / fps;
        if app.t >= next_tick - 1e-9 && if demo { app.t < DEMO_DATA_UNTIL } else { app.m.ticks < 3 } {
            if demo {
                let snap = demo_snapshot(base + app.t);
                tick(&mut app, c, Some(snap));
            } else {
                if app.m.ticks >= 1 {
                    std::thread::sleep(Duration::from_millis(700));
                }
                tick(&mut app, c, None);
            }
            next_tick += if app.m.ticks == 1 { 0.7 } else { app.tick_secs };
        }
        app.ease((1.0 / fps) as f32);
        draw_scene(&mut app, c, r);
        if k >= k0 {
            frames.push(rgb8(&app.cv));
        }
    }
    // caption counts (never names, unless the caller asks for the labels)
    let s = &app.m.snap;
    let shown: Vec<&crate::collect::ProjectGroup> = s.projects.iter().filter(|g| !g.scratch).collect();
    let agents = shown.iter().map(|g| g.agents.len().max(g.cc_sessions as usize)).sum();
    let (mut runs, mut labels, mut batch_eta, mut live) = (0, vec![], None::<f64>, 0);
    for pr in app.m.tracker.projects.values() {
        runs += pr.runs.len();
        labels.extend(pr.runs.iter().map(|r| r.label.clone()));
        let open: Vec<_> = pr.runs.iter().filter(|r| r.status != Status::Done && r.status != Status::Wilted).collect();
        live += open.len();
        let rate: f64 = open.iter().filter(|r| r.status == Status::Running).map(|r| r.rate).sum();
        let rem: f64 = open.iter().map(|r| (r.total - r.done).max(0.0)).sum();
        if rate > 0.0 {
            let eta = s.when + rem / rate;
            batch_eta = Some(batch_eta.map_or(eta, |b| b.max(eta)));
        }
    }
    labels.sort();
    Capture { w: app.cv.w as usize, h: app.cv.h as usize, frames, when: s.when, runs, agents, batch_eta, all_done: runs > 0 && live == 0, labels }
}
