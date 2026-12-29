mod attention;
mod collect;
mod config;
mod demo;
mod disk;
mod fmt;
mod journal; // v2 rewind
mod model;
// v2 postcard
mod postcard;
mod progress;
mod render;
mod sampler;
mod sys;
mod tokens;
mod ui;

use model::Model;
use progress::Status;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (mut cfg, cfg_err) = config::load();
    tokens::prices::set_overrides(cfg.tokens.price_rows());
    sys::set_markers(
        cfg.agent
            .iter()
            .map(|a| sys::Marker { session: a.session.clone(), pid: a.pid.clone(), kind: a.name.clone().unwrap_or_else(|| "agent".into()) })
            .collect(),
    );
    if let Some(e) = &cfg_err {
        eprintln!("rootop: {e} (using defaults)");
    }
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "rootop — a garden-themed monitor for your project jobs\n\nusage: rootop [--once] [--demo] [--calm] [--256] [--truecolor] [--view N] [--hz N] [--fps N] [--sd]\n       rootop --postcard [out.gif] [--demo] [--size 120x34] [--names]   (an animated GIF of the garden)\n\n  --hz N    data updates per second: 16 = a reading every 63 ms (default), 1 = every second (0.1–60)\n  --fps N   animation frames per second (4–60, default 24)\n            both override the config; env: ROOTOP_HZ, ROOTOP_FPS\n  --sd      the standard look, lighter on CPU (also --lowres, --standard); HD (the Sky Garden,\n            graphics terminals with big cells) is the default, --hd picks it over the config\n\nkeys: tab/1-8 views (7: machine and tokens together, 8: the Rootworks agent board; there 1-9 pick tickets, n the next who needs you, y copies the resume command, / find, s snooze, w light who needs you, f one project, i an island for each project or the plain garden, o everyone, ? all its keys, enter opens an agent's own page: there arrows go to the next agent, j k through its steps, t to its tokens, esc back) · ! go to what needs you · l look closer · v the last seven days · [ ] rewind · R replay · q quit · p pause · +/- refresh (10s … 1s … 60hz) · z calm · g garden size · a all projects · n notify · $ cost estimates"
        );
        return;
    }
    if args.iter().any(|a| a == "--calm") || std::env::var("ROOTOP_CALM").is_ok() {
        cfg.calm = true;
    }
    // ROOTOP_FPS=24 / ROOTOP_FPS_UNFOCUSED=6: try another animation rate without editing the config
    if let Some(f) = std::env::var("ROOTOP_FPS").ok().and_then(|v| v.parse::<f64>().ok()).filter(|f| f.is_finite()) {
        cfg.fps = f.clamp(4.0, 60.0);
        cfg.fps_unfocused = cfg.fps_unfocused.min(cfg.fps);
    }
    if let Some(f) = std::env::var("ROOTOP_FPS_UNFOCUSED").ok().and_then(|v| v.parse::<f64>().ok()).filter(|f| f.is_finite()) {
        cfg.fps_unfocused = f.clamp(2.0, cfg.fps);
    }
    // --hz N / ROOTOP_HZ=N: data updates per second; --fps N: frames per second (the flags win
    // over the environment, which wins over the config)
    // a value that isn't a number stops with a message; one out of range is clamped, and says so
    let mut adjusted = false;
    let mut rate = |name: &str, raw: Option<String>, lo: f64, hi: f64| -> Option<f64> {
        let raw = raw?;
        match raw.trim().parse::<f64>() {
            Ok(v) if v.is_finite() => {
                let c = v.clamp(lo, hi);
                if c != v {
                    eprintln!("rootop: {name} {raw} is outside {lo}–{hi}; using {c}");
                    adjusted = true;
                }
                Some(c)
            }
            _ => {
                eprintln!("rootop: {name} needs a number from {lo} to {hi} (got '{raw}')");
                std::process::exit(2);
            }
        }
    };
    let flag = |name: &str| args.iter().position(|a| a == name).map(|i| args.get(i + 1).cloned().unwrap_or_default());
    let hz_raw = flag("--hz").map(|v| ("--hz", v)).or_else(|| std::env::var("ROOTOP_HZ").ok().map(|v| ("ROOTOP_HZ", v)));
    if let Some((name, v)) = hz_raw
        && let Some(hz) = rate(name, Some(v), 0.1, 60.0)
    {
        cfg.tick_secs = config::tick_of_hz(hz);
    }
    if let Some(f) = rate("--fps", flag("--fps"), 4.0, 60.0) {
        cfg.fps = f;
        cfg.fps_unfocused = cfg.fps_unfocused.min(cfg.fps);
    }
    if adjusted && !args.iter().any(|a| a == "--once") {
        // let the note be read before the full-screen view covers it
        std::thread::sleep(std::time::Duration::from_millis(1500));
    }
    if args.iter().any(|a| a == "--demo") {
        ui::DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if args.iter().any(|a| a == "--hd") {
        cfg.garden_density = "hd".into(); // HD: the Sky Garden (the default)
    }
    if let Some(a) = args.iter().find(|a| a.strip_prefix("--").is_some_and(|n| config::SD_NAMES.contains(&n))) {
        cfg.garden_density = a.trim_start_matches('-').into(); // the standard look, lighter on CPU
    }
    if args.iter().any(|a| a == "--256") {
        cfg.color = "256".into();
    }
    if args.iter().any(|a| a == "--light") {
        cfg.theme = "light".into();
    }
    if args.iter().any(|a| a == "--truecolor") {
        cfg.color = "truecolor".into();
    }
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    if let Some(out) = arg("--scene") {
        let f = |k: &str, d: f64| arg(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(d);
        render::mock_scene(
            &out,
            f("--w", 170.0) as i32,
            f("--rows", 26.0) as i32,
            f("--hour", 13.0),
            f("--level", 1.0) as f32,
            f("--mem", 0.0) as f32,
            f("--disk", 0.3) as f32,
            f("--t", 3.0),
            f("--scale", 4.0) as usize,
            arg("--event").as_deref().map(|e| (e, f("--at", 0.5))),
        )
        .unwrap();
        return;
    }
    if let Some(secs) = arg("--disk-watch").and_then(|v| v.parse::<u64>().ok()) {
        // debug: run only the disk watcher (set ROOTOP_DISKLOG=1 to log FSEvents batches)
        let d = disk::Disk::start(&cfg);
        disk::DISK_VISIBLE.store(std::env::var("ROOTOP_DISK_HIDDEN").is_err(), std::sync::atomic::Ordering::Relaxed);
        let c0 = self_cpu();
        std::thread::sleep(std::time::Duration::from_secs(secs));
        {
            let g = d.sh.lock().unwrap();
            if let Ok(w) = std::env::var("ROOTOP_DISK_SHOW") {
                println!("{w}: {}", g.size_of(&config::expand(&w).to_string_lossy()).map(|b| fmt::bytes(b as f64)).unwrap_or("?".into()));
            }
            for r in g.recent.iter().take(5) {
                println!("recent: {} {}", fmt::bytes(r.size as f64), r.path);
            }
        }
        println!("disk watcher: {:.2}s cpu over {secs}s ({:.2}% of one core)", self_cpu() - c0, (self_cpu() - c0) / secs as f64 * 100.0);
        return;
    }
    if args.iter().any(|a| a == "--disk-scan") {
        let _ = std::fs::remove_file(config::expand("~/.cache/rootop/disk.json"));
        let _ = std::fs::remove_file(config::expand("~/.cache/rootop/dirs.bin"));
        let t0 = std::time::Instant::now();
        let c0 = self_cpu();
        let d = disk::Disk::start(&cfg);
        loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if !d.sh.lock().unwrap().scanning {
                break;
            }
        }
        let g = d.sh.lock().unwrap();
        println!(
            "full scan: {:.1}s wall, {:.1}s cpu, {} dirs, {} sizes kept, spotlight {} ({} big recent files)",
            t0.elapsed().as_secs_f64(),
            self_cpu() - c0,
            g.scanned_dirs,
            g.sizes_len(),
            g.spotlight,
            g.recent.len()
        );
        for r in &g.recent {
            println!("  {} {}", fmt::bytes(r.size as f64), r.path);
        }
        return;
    }
    // v2 postcard: rootop --postcard [out.gif] [--demo] [--size CxR] [--names]
    if let Some(i) = args.iter().position(|a| a == "--postcard") {
        let out = args.get(i + 1).filter(|a| !a.starts_with("--")).cloned().unwrap_or("rootop-postcard.gif".into());
        let size = arg("--size").unwrap_or("120x34".into());
        let (c, r) = size.split_once('x').map(|(a, b)| (a.parse().unwrap_or(120), b.parse().unwrap_or(34))).unwrap_or((120, 34));
        let demo = args.iter().any(|a| a == "--demo");
        if let Err(e) = postcard::run(cfg, &out, c.clamp(72, 400), r.clamp(12, 120), args.iter().any(|a| a == "--names"), demo) {
            eprintln!("rootop: postcard: {e}");
            std::process::exit(1);
        }
        return;
    }
    // v2 postcard end
    if let Some(dir) = arg("--record") {
        // debug: rootop --record DIR [--view N] [--size 120x30] [--secs 4] [--fps (config)] [--font PATH]
        let size = arg("--size").unwrap_or("120x30".into());
        let (c, r) = size.split_once('x').map(|(a, b)| (a.parse().unwrap_or(120), b.parse().unwrap_or(30))).unwrap_or((120, 30));
        let f = |k: &str, d: f64| arg(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(d);
        let font = arg("--font").unwrap_or("/System/Library/Fonts/Menlo.ttc".into());
        let fps = f("--fps", cfg.fps);
        ui::record(cfg, f("--view", 3.0) as usize, c, r, f("--secs", 4.0), fps, f("--skip", 0.0), args.iter().any(|a| a == "--hires"), &dir, &font).unwrap();
        return;
    }
    if let Some(out) = arg("--png") {
        let size = arg("--size").unwrap_or("120x30".into());
        let (c, r) = size.split_once('x').map(|(a, b)| (a.parse().unwrap_or(120), b.parse().unwrap_or(30))).unwrap_or((120, 30));
        let v = arg("--view").and_then(|v| v.parse::<usize>().ok()).unwrap_or(3);
        ui::snapshot_png(cfg, v, c, r, &out).unwrap();
        return;
    }
    if let Some(secs) = arg("--events").and_then(|v| v.parse::<f64>().ok()) {
        // acceptance helper: print event-log lines as they happen
        let mut m = Model::new(cfg);
        let t0 = std::time::Instant::now();
        let mut shown = 0;
        while t0.elapsed().as_secs_f64() < secs {
            let tk = std::time::Instant::now();
            m.tick();
            for e in m.events.iter().skip(shown) {
                println!("{:>5.1}s  {} {} {} {}", t0.elapsed().as_secs_f64(), e.kind.glyph(), fmt::clock(e.t), e.project, e.text);
            }
            shown = m.events.len();
            std::thread::sleep(std::time::Duration::from_secs_f64((m.cfg.tick_secs - tk.elapsed().as_secs_f64()).max(0.0)));
        }
        return;
    }
    if let Some(pid) = arg("--zombie").and_then(|v| v.parse::<i32>().ok()) {
        println!("pid {pid} zombie={}", sys::is_zombie(pid));
        return;
    }
    if args.iter().any(|a| a == "--once") {
        once(cfg, args.iter().any(|a| a == "--all"));
        return;
    }
    let view = args.iter().position(|a| a == "--view").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<usize>().ok());
    if let Err(e) = ui::run(cfg, view, cfg_err) {
        eprintln!("rootop: {e}");
        std::process::exit(1);
    }
}

fn once(cfg: config::Config, all: bool) {
    let t0 = std::time::Instant::now();
    let cpu0 = self_cpu();
    let mut m = Model::new(cfg);
    m.tick();
    std::thread::sleep(std::time::Duration::from_millis(1000));
    m.tick();
    let s = &m.snap;
    let cores = s.cores.len();
    println!(
        "rootop · {} · cpu {:.0}% of {} cores · mem {} used / {} · pressure {} · swap {} · thermal {} · gpu {}",
        fmt::clock(s.when),
        s.machine * 100.0,
        cores,
        fmt::bytes((s.mem.app + s.mem.wired + s.mem.compressed) as f64),
        fmt::bytes(s.mem.total as f64),
        ["ok", "warn", "critical"][s.mem.pressure as usize],
        fmt::bytes(s.mem.swap_used as f64),
        model::thermal_name(s.thermal),
        s.gpu.map(|g| format!("{g:.0}%")).unwrap_or("n/a".into())
    );
    println!();
    println!("{:<34} {:>6} {:>7} {:>11}  {:>8} {:>6}", "PROJECT / PROCESS", "CPU", "MEM", "DISK r/w", "CPU-TIME", "UP");
    for g in &s.projects {
        let runs = m.runs_for(&g.name);
        let has_work = g.procs.iter().any(|p| !model::SHELLS.contains(&p.name.as_str()));
        if !all && !has_work && g.cpu < 1.0 && runs.map(|r| r.runs.is_empty()).unwrap_or(true) {
            continue;
        }
        println!(
            "▾ {:<32} {:>5.0}% {:>7} {:>11}  {:>8} {:>6}",
            fmt::trunc(&g.name, 32),
            g.cpu,
            fmt::bytes(g.mem as f64),
            format!("{} / {}", fmt::rate(g.rd), fmt::rate(g.wr)),
            fmt::dur(g.cpu_secs),
            fmt::dur(g.up_secs)
        );
        for p in &g.procs {
            let tag = p.agent.as_ref().map(|a| format!("◆{a} ")).unwrap_or_default();
            let label = format!("{} {tag}{} {}", p.pid, p.name, p.detail);
            println!(
                "    {:<30} {:>5.0}% {:>7} {:>11}  {:>8} {:>6}",
                fmt::trunc(&label, 30),
                p.cpu,
                fmt::bytes(p.mem as f64),
                format!("{} / {}", fmt::rate(p.rd), fmt::rate(p.wr)),
                fmt::dur(p.cpu_secs),
                fmt::dur(p.up_secs)
            );
        }
        if g.cc > 0 {
            println!("    {:<30} {:>5.0}% {:>7}", format!("cc ×{} (claude, {} procs)", g.cc_sessions.max(1), g.cc), g.cc_cpu, fmt::bytes(g.cc_mem as f64));
        }
        for a in &g.agents {
            println!(
                "    {:<30} {:>5.0}% {:>7}",
                format!("◆{} {} (pid {}) · {} procs", a.session, a.kind, a.agent_pid, a.procs),
                a.cpu,
                fmt::bytes(a.mem as f64)
            );
        }
        match runs {
            Some(pr) if !pr.runs.is_empty() => {
                let live: Vec<_> = pr.runs.iter().filter(|r| r.status != Status::Done).collect();
                let rate: f64 = live.iter().filter(|r| r.status == Status::Running).map(|r| r.rate).sum();
                let rem: f64 = live.iter().map(|r| (r.total - r.done).max(0.0)).sum();
                let beta = if rate > 0.0 { format!("batch eta ≈ {} ({})", fmt::clock(s.when + rem / rate), fmt::eta(rem / rate)) } else { String::new() };
                println!("    progress: {} runs  {}", pr.runs.len(), beta);
                for r in &pr.runs {
                    let st = match r.status {
                        Status::Running => r.eta().map(|e| format!("eta {}", fmt::eta(e))).unwrap_or("…".into()),
                        Status::Stalled => format!("stalled? {}", fmt::dur(s.when - r.mtime)),
                        Status::Done => format!("✓ finished after {}", fmt::dur(r.took())),
                        Status::Wilted => format!("✗ exited at {:.0}%", r.frac() * 100.0),
                    };
                    println!(
                        "      {:<14} {:<6} {:>5.1}%  {:>6.0}/{:<6.0} {:>6.2} it/s  {}  (upd {} ago)",
                        fmt::trunc(&r.label, 14),
                        r.phase,
                        r.frac() * 100.0,
                        r.done,
                        r.total,
                        r.rate,
                        st,
                        fmt::dur(s.when - r.mtime)
                    );
                }
            }
            Some(pr) if pr.error.is_some() => println!("    progress: {}", pr.error.as_ref().unwrap()),
            _ if !g.scratch => println!("    progress: no progress data"),
            _ => {}
        }
    }
    let others: Vec<String> = s.others.iter().take(3).map(|o| format!("{} {:.0}%", o.name, o.cpu)).collect();
    let sys_other = (s.machine * 100.0 * cores as f32 - s.user_cpu).max(0.0);
    println!();
    println!("OTHER  {}   · system/other users ≈{:.0}%", others.join("  "), sys_other);
    let cost = self_cpu() - cpu0;
    println!(
        "self: sample {:.2} ms/tick · total {:.0} ms cpu over {:.2}s wall · {} procs scanned",
        s.cost_ms,
        cost * 1000.0,
        t0.elapsed().as_secs_f64(),
        s.nprocs
    );
}

fn self_cpu() -> f64 {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    ru.ru_utime.tv_sec as f64 + ru.ru_utime.tv_usec as f64 / 1e6 + ru.ru_stime.tv_sec as f64 + ru.ru_stime.tv_usec as f64 / 1e6
}
