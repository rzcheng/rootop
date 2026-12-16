// ================================================================ ROUND 4: the Rootworks — scenes, frames, checks
/// (act, ac, wait kind, minutes already waiting) for each of the thirty, in the busy afternoon
const BUSY: [(Act, Ac, Wk, f64); 30] = [
    (Act::Work, Ac::Write, Wk::Turn, 0.0), (Act::Work, Ac::Deleg, Wk::Turn, 0.0), (Act::Nap, Ac::None, Wk::Turn, 0.0), (Act::Work, Ac::Run, Wk::Turn, 0.0), (Act::Work, Ac::None, Wk::Turn, 0.0),
    (Act::Work, Ac::Read, Wk::Turn, 0.0), (Act::Wait, Ac::None, Wk::Ask, 6.2), (Act::Work, Ac::None, Wk::Turn, 0.0), (Act::Work, Ac::Run, Wk::Turn, 0.0), (Act::Work, Ac::Write, Wk::Turn, 0.0),
    (Act::Work, Ac::None, Wk::Turn, 0.0), (Act::Wait, Ac::None, Wk::Turn, 2.1), (Act::Work, Ac::Web, Wk::Turn, 0.0), (Act::Work, Ac::Deleg, Wk::Turn, 0.0), (Act::Juggle, Ac::None, Wk::Turn, 0.0),
    (Act::Work, Ac::Web, Wk::Turn, 0.0), (Act::Work, Ac::Think, Wk::Turn, 0.0), (Act::Work, Ac::Run, Wk::Turn, 0.0), (Act::Work, Ac::None, Wk::Turn, 0.0), (Act::Work, Ac::Think, Wk::Turn, 0.0),
    (Act::Work, Ac::None, Wk::Turn, 0.0), (Act::Wait, Ac::None, Wk::Ask, 0.6), (Act::Wait, Ac::None, Wk::Turn, 9.4), (Act::Cube, Ac::None, Wk::Turn, 0.0), (Act::Work, Ac::Write, Wk::Turn, 0.0),
    (Act::Nap, Ac::None, Wk::Turn, 0.0), (Act::Work, Ac::Read, Wk::Turn, 0.0), (Act::Work, Ac::Write, Wk::Turn, 0.0), (Act::Plane, Ac::None, Wk::Turn, 0.0), (Act::Nap, Ac::None, Wk::Turn, 0.0),
];
struct Cast { ags: Vec<Ag>, who: Vec<Who>, m: Mach, hour: f64, runs: usize }
fn sm(u: f64) -> f32 { let u = u.clamp(0.0, 1.0); (u * u * (3.0 - 2.0 * u)) as f32 }
/// the machine at time t: "heat" climbs from calm to on fire and back
fn mach_at(name: &str, c: &Cast, t: f64) -> Mach { if name == "heat" { let u = sm((t - 2.0) / 6.0) * (1.0 - sm((t - 16.0) / 6.0)); mach_lerp(&mach_calm(), &mach_hot(), u) } else { c.m.clone() } }
fn rw_cast(name: &str, z: Sz4) -> Cast {
    let mk = |n: usize, st: &dyn Fn(usize) -> (Act, Ac, Wk, f64)| -> (Vec<Ag>, Vec<Who>) {
        let mut ags = roster(n); let mut who = vec![];
        for (i, a) in ags.iter_mut().enumerate() { let (act, ac, wk, age) = st(i); a.s.act = act; a.s.ac = ac; a.wk = wk; a.age0 = age * 60.0;
            who.push(Who { id: a.s.id, start: ev(-1000.0, rmap(z, room_of(act, ac)), act, ac), evs: vec![] }); }
        (ags, who) };
    match name {
        "busy" | "hot" | "tour" | "heat" | "focus" => { let (ags, mut who) = mk(30, &|i| match i { 27 => (Act::Empty, Ac::None, Wk::Turn, 0.0), 15 => (Act::Juggle, Ac::None, Wk::Turn, 0.0), _ => BUSY[i] });
            if name == "tour" { let mut e = |i: usize, t: f64, act: Act, ac: Ac| who[i].evs.push(Ev { t, room: Some(rmap(z, room_of(act, ac))), pour: false, act, ac });
                e(19, 2.0, Act::Work, Ac::Write); e(11, 3.0, Act::Work, Ac::Run); e(21, 4.0, Act::Work, Ac::Deleg); e(4, 5.0, Act::Wait, Ac::None); e(29, 7.0, Act::Work, Ac::Web);
                e(23, 9.0, Act::Work, Ac::None); e(0, 10.0, Act::Wait, Ac::None); e(28, 11.0, Act::Empty, Ac::None); e(22, 12.5, Act::Work, Ac::Think); e(13, 14.0, Act::Work, Ac::Write); e(14, 15.0, Act::Nap, Ac::None);
                e(4, 19.0, Act::Work, Ac::None); e(6, 20.0, Act::Work, Ac::Read); e(28, 22.0, Act::Work, Ac::Run); }
            let mut ags = ags; if name == "tour" { ags[4].wk = Wk::Ask; ags[0].wk = Wk::Turn; }
            ags[18].prob = Prob::Stall(7.0); ags[1].prob = Prob::Compact; ags[15].prob = Prob::Limit("14:05"); ags[27].prob = Prob::Crash(3.0);
            Cast { ags, who, m: if name == "hot" { mach_hot() } else { mach_calm() }, hour: 13.6, runs: 4 } }
        "one" => { let (ags, who) = mk(1, &|_| (Act::Work, Ac::Write, Wk::Turn, 0.0)); let mut m = mach_calm(); for c in &mut m.cores { c.1 *= 0.35; } m.cpu = 0.16; m.load = 1.8; m.tok = "519k".into(); m.usd = "≈$5.44".into(); m.tok_f = 0.16; Cast { ags, who, m, hour: 10.5, runs: 1 } }
        "waiting" => { let (ags, who) = mk(30, &|i| match i { 0 | 3 | 12 | 24 => (Act::Wait, Ac::None, if i % 2 == 0 { Wk::Turn } else { Wk::Ask }, 1.0 + i as f64 * 0.4), _ => BUSY[i] }); Cast { ags, who, m: mach_calm(), hour: 16.2, runs: 4 } }
        "all-waiting" => { let (ags, who) = mk(12, &|i| (Act::Wait, Ac::None, if i % 3 == 0 { Wk::Ask } else { Wk::Turn }, 0.5 + i as f64 * 1.1)); let mut m = mach_idle(); m.tok = "1.1M".into(); m.usd = "≈$7.20".into(); m.tok_f = 0.3; Cast { ags, who, m, hour: 18.4, runs: 2 } }
        "idle" => { let (ags, who) = mk(12, &|i| match i % 4 { 0 => (Act::Nap, Ac::None, Wk::Turn, 0.0), 1 => (Act::Juggle, Ac::None, Wk::Turn, 0.0), 2 => (Act::Nap, Ac::None, Wk::Turn, 0.0), _ => (Act::Cube, Ac::None, Wk::Turn, 0.0) }); let mut m = mach_idle(); m.tok = "3.0M".into(); m.usd = "≈$19.80".into(); m.tok_f = 0.8; Cast { ags, who, m, hour: 23.2, runs: 3 } }
        _ => Cast { ags: vec![], who: vec![], m: mach_idle(), hour: 7.5, runs: 0 },
    }
}
fn rw_frame(s: &mut Sc, rw: &Rw, sim: &Sim, ags: &[Ag], m: &Mach, gcv: &Canvas, t: f64, t0: f64) -> Vec<At> {
    RWZ.with(|z| z.set(rw.z == Sz4::Mid)); paste(s, gcv, 0);
    s.rw_soil(rw); s.rw_rootlets(rw); s.rw_cage(rw); s.rw_band_still(rw, &m.cores.iter().map(|c| c.0).collect::<Vec<_>>());
    let ats: Vec<At> = (0..ags.len()).map(|i| sim.at(i, t)).collect();
    let (mut ask, mut turn, mut subs) = (0, 0, 0u16);
    for (i, a) in ats.iter().enumerate() { if a.act == Act::Wait && a.st != St::Out { if ags[i].wk == Wk::Ask { ask += 1 } else { turn += 1 } } if a.st == St::Parked && a.room == rmap(rw.z, R::Meet) && a.act == Act::Work { subs += ags[i].s.sub; } }
    let mut cx = Cx { t0, rw, sim, ags, ats: &ats, m, t, ask, turn, oldest: 0.0, subs, chalk: chalker(rw, ags, &ats).map_or((0, 0, 0.0), |w| (w.0, w.1, 1.0)), duos: &[], mood: &[] };
    cx.oldest = (0..ags.len()).filter(|&i| ats[i].act == Act::Wait && ats[i].st != St::Out).map(|i| cx.wait_age(i)).fold(0.0, f64::max);
    for q in &rw.rooms { s.rw_chamber2(q); s.rw_frame2(q); s.rw_room_static(q, rw); s.rw_room_anim(q, &cx); s.rw_room_lamps(q); }
    s.rw_shafts(rw);
    for q in &rw.rooms { s.rw_light_room(q, &cx, None); }
    s.rw_artery_still(rw, false); s.rw_artery(&cx, (&Stamp::default(), &Stamp::default())); s.rw_artery_still(rw, true); s.rw_net(&cx);
    let mut ord: Vec<usize> = (0..ags.len()).collect(); ord.sort_by_key(|&i| (ats[i].st != St::Parked, (ats[i].y * 4.0) as i32, (ats[i].x * 4.0) as i32));
    for &i in &ord { s.rw_agent_toned(&cx, i); }
    for &i in &ord { s.rw_agent_props(&cx, i); }
    let snap = s.cv.px.clone();
    for q in &rw.rooms { s.rw_room_front(q, &cx); }
    for q in &rw.rooms { s.rw_light_room(q, &cx, Some(&snap)); s.rw_bulbs(q, &cx); }
    for &i in &ord { s.rw_agent_glow(&cx, i); }
    s.rw_wait_chips(&cx);
    s.rw_board(&cx); s.rw_boiler(&cx); s.rw_still(&cx); s.rw_surface(&cx);
    let open = ats.iter().filter(|a| a.st == St::Walk && (a.x - rw.hatch as f32).abs() < 2.0 && a.y < rw.tiers[0].0 as f32 + 4.0).count() > 0;
    s.rw_hatch(rw, if open { 1.0 } else { 0.0 }, sim.wait_lit(t));
    // room names, small, on each room's top beam
    for q in &rw.rooms { if q.r == R::Front { continue; } let ly = ((q.ceil + 2 + 3) / 4) * 4; let n = ats.iter().filter(|a| a.st == St::Parked && a.room == q.r).count(); let mut lx = q.x0 + 6 + (q.x0 + 6) % 2; for sh in &rw.shafts { if sh.bot >= q.fy && sh.top < q.fy && sh.x + 5 >= lx && sh.x - 5 <= lx + 2 * q.name.chars().count() as i32 + 4 { lx = (sh.x + 7 + 1) / 2 * 2; } } if s.clash_n(lx, ly, q.name.chars().count() as i32 + 3) { continue; } s.tp(lx, ly, q.name, mix(DIM_T, wall_rw(q.r)[0], 0.15), 0.5); if n > 0 { s.tp(lx + 2 * q.name.chars().count() as i32 + 2, ly, &n.to_string(), SEC, 0.5); } }
    // the porch's board
    s.porch_sign(rw, ask + turn, cx.oldest, (ask + turn > 0) as i32 as f32, &mut Halo::default());
    if let Some(f) = FOCUS.with(|c| c.get()) { if f < ags.len() { s.rw_focus(&cx, f); } }
    // header and legend
    let cols = s.cols; let mut x = s.pt(1, 0, "rootop", LEAF_T) + 2; x = s.pt(x, 0, "lab", MINT) + 3;
    let live = ats.iter().filter(|a| a.act != Act::Empty).count(); let out = ats.iter().filter(|a| a.act != Act::Empty && a.st == St::Out).count(); x = s.pt(x, 0, &format!("{live} agents"), SEC) + 1; if out > 0 { x = s.pt(x, 0, &format!("({out} not shown)"), DIM_T) + 1; } x += 2;
    if ask + turn > 0 { let m = format!("● {} need you", ask + turn); s.tx.push(Tx { x, y: 0, s: m.clone(), c: AMBER, pill: 0.0, bold: true }); x += m.chars().count() as i32 + 2; x = s.pt(x, 0, &format!("oldest {}", age_s(cx.oldest)), age_c(cx.oldest)) + 2; if ask > 0 { x = s.pt(x, 0, &format!("{ask} asking"), SEC) + 2; } }
    else { x = s.pt(x, 0, "all clear", hx(0x8acb6a)) + 2; }
    // the quiet problems, one word each, never loud
    let live_i = |i: usize| ats[i].act != Act::Empty || matches!(ags[i].prob, Prob::Crash(_));
    let stall = (0..ags.len()).filter(|&i| live_i(i) && ats[i].act == Act::Work && matches!(ags[i].prob, Prob::Stall(_))).count();
    let crash = (0..ags.len()).filter(|&i| matches!(ags[i].prob, Prob::Crash(_))).count();
    let lim = (0..ags.len()).filter(|&i| matches!(ags[i].prob, Prob::Limit(_))).count();
    let room = |x: i32, w: &str| x + w.chars().count() as i32 + 1 < cols - 8;
    for (n, w, c) in [(stall, "quiet", PROB_T), (crash, "crashed", CRASH_T), (lim, "limited", LIMIT_T)] { if n == 0 { continue; } let st = format!("· {n} {w}"); if room(x, &st) { x = s.pt(x, 0, &st, c) + 1; } }
    // today's spend, and the rate now
    let usd_h: f32 = (0..ags.len()).filter(|&i| ats[i].act == Act::Work).map(|i| ags[i].s.rate).sum::<f32>() * 60.0 * 1.2e-6;
    if !ags.is_empty() { let sp = if usd_h > 0.005 { format!("{} today · ${:.2}/h", m.usd, usd_h) } else { format!("{} today · resting", m.usd) }; let sx = cols - 9 - sp.chars().count() as i32; if sx > x + 1 { s.pt(sx, 0, &sp, SEC); } else { let sp = format!("{} today", m.usd); let sx = cols - 9 - sp.chars().count() as i32; if sx > x + 1 { s.pt(sx, 0, &sp, SEC); } } }
    let hr = HOUR.with(|h| *h.borrow()); let cl = format!("{:02}:{:02}", hr as i32, ((hr * 60.0) as i32) % 60);
    s.pt(cols - 7, 0, &cl, SEC);
    if s.strip > 0 { let y = s.top + s.rows; let mut x = 1;
        for (dot, c, what) in [("●", AMBER, "needs you"), ("●", hx(0x5aa85a), "working"), ("●", hx(0x4a6a9a), "idle"), ("●", hx(0x6a7060), "quiet")] { x = s.pt(x, y, dot, c) + 1; x = s.pt(x, y, what, DIM_T) + 2; } let _ = x;
        let keys: &[(&str, &str)] = if rw.z == Sz4::Full { &[("1-9", "ticket"), ("↑↓", "pick"), ("⏎", "attach"), ("p", "project"), ("m", "still"), ("?", "keys")] } else { &[("1-9", "ticket"), ("⏎", "attach"), ("?", "keys")] };
        let w: i32 = keys.iter().map(|(k, d)| (k.chars().count() + d.chars().count() + 3) as i32).sum(); let mut kx = cols - w;
        for (k, d) in keys { kx = s.pt(kx, y, k, SEC) + 1; kx = s.pt(kx, y, d, FAINT) + 2; } }
    ats
}
thread_local! { static HOUR: std::cell::RefCell<f64> = const { std::cell::RefCell::new(13.6) }; }
#[cfg(test)]
fn rw_shot(name: &str, k: i32, cols: i32, rows: i32, t: f64, night: Option<f64>) -> Sc {
    let z = if cols >= 180 { Sz4::Full } else { Sz4::Mid };
    let c = rw_cast(name, z); let hour = night.unwrap_or(c.hour); HOUR.with(|h| *h.borrow_mut() = hour);
    let mut g = crate::ui::hd::isle_bg::Garden::new(cols, if z == Sz4::Full { 14 } else { 12 }, hour, c.m.heat, k == 2);
    for i in 0..24 { g.frame(t - 1.5 + i as f64 / 16.0, c.runs); }
    let gy = g.ground() / k; let gcv = g.frame(t, c.runs);
    let rw = if z == Sz4::Full { rw_full(gy) } else { rw_mid(gy) };
    let sim = Sim::new(rw.world(), c.who.clone());
    let mut s = Sc::new(cols, rows - 3, k, hour < 6.0 || hour > 20.0, t); s.top = 1; s.strip = 2;
    rw_frame(&mut s, &rw, &sim, &c.ags, &c.m, &gcv, t, t);
    s
}
#[test]
#[ignore]
fn rw_stills() {
    let only = std::env::var("RW_ONLY").unwrap_or_default();
    for name in ["busy", "one", "waiting", "all-waiting", "idle", "empty", "hot", "focus"] { FOCUS.with(|c| c.set(if name == "focus" { Some(21) } else { None })); if !only.is_empty() && !only.split(',').any(|o| o == name) { continue; }
        for (cols, rows) in [(200, 55), (120, 40)] { if std::env::var("RW_COLS").map_or(false, |c| c != cols.to_string()) { continue; } for k in [1, 2] { let s = rw_shot(name, k, cols, rows, 100.0, None); s.write(&out_dir().join(format!("rw-{name}-{cols}-{}.ppm", if k == 2 { "hd" } else { "std" }))); } } }
}

fn env_or(k: &str, d: &str) -> String { std::env::var(k).unwrap_or(d.to_string()) }
/// frames of a scene: RW_SC, RW_K, RW_COLS, RW_R=a-b (frame numbers at 8 fps), RW_HOUR
#[test]
#[ignore]
fn rw_frames() {
    let name = env_or("RW_SC", "tour"); let k: i32 = env_or("RW_K", "2").parse().unwrap(); let cols: i32 = env_or("RW_COLS", "200").parse().unwrap(); let rows: i32 = env_or("RW_ROWS", if cols >= 180 { "55" } else { "40" }).parse().unwrap();
    let (a, b): (usize, usize) = { let v = env_or("RW_R", "0-8"); let (a, b) = v.split_once('-').unwrap(); (a.parse().unwrap(), b.parse().unwrap()) };
    let z = if cols >= 180 { Sz4::Full } else { Sz4::Mid }; let c = rw_cast(&name, z); let hour: f64 = std::env::var("RW_HOUR").ok().filter(|v| !v.is_empty()).map_or(c.hour, |v| v.parse().unwrap()); HOUR.with(|h| *h.borrow_mut() = hour);
    let mut g = crate::ui::hd::isle_bg::Garden::new(cols, if z == Sz4::Full { 14 } else { 12 }, hour, c.m.heat, k == 2);
    let t_first = a as f64 / 8.0; for i in 0..24 { g.frame(100.0 + t_first - 1.5 + i as f64 / 16.0, c.runs); }
    let gy = g.ground() / k; let rw = if z == Sz4::Full { rw_full(gy) } else { rw_mid(gy) }; let sim = Sim::new(rw.world(), c.who.clone());
    let mut prev: Option<Vec<Rgb>> = None;
    for fr in a..b { let t = fr as f64 / 8.0; g.sc.heat = mach_at(&name, &c, t).heat; g.frame(100.0 + t - 1.0 / 16.0, c.runs); let gcv = g.frame(100.0 + t, c.runs);
        let mut s = Sc::new(cols, rows - 3, k, hour < 6.0 || hour > 20.0, t); s.top = 1; s.strip = 2; let m = mach_at(&name, &c, t); rw_frame(&mut s, &rw, &sim, &c.ags, &m, &gcv, t, 0.0); if std::env::var("RW_NOWRITE").is_err() { s.write(&out_dir().join(format!("{fr:04}.ppm"))); }
        if let Some(p) = &prev { let gh = (56 * k * s.cv.w) as usize; let n = s.cv.px.len() - gh; let ch = s.cv.px[gh..].iter().zip(&p[gh..]).filter(|(a, b)| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs() > 60.0).count(); println!("DIFF {fr} {:.2}", ch as f64 * 100.0 / n as f64); }
        prev = Some(s.cv.px.clone()); }
}
/// overlaps between walkers, jumps, text off the page or over other text
fn rw_check(name: &str, cols: i32, who: Vec<Who>, ags: &[Ag], m: &Mach, t1: f64) {
    let z = if cols >= 180 { Sz4::Full } else { Sz4::Mid }; let rows = if cols >= 180 { 55 } else { 40 };
    let rw = if z == Sz4::Full { rw_full(43) } else { rw_full(43) }; let rw = if z == Sz4::Full { rw } else { rw_mid(43) }; let sim = Sim::new(rw.world(), who); let n = sim.q.len();
    let gcv = Canvas::new(cols * 2, 56); let mut prev: Vec<Option<At>> = vec![None; n]; let (mut over, mut jump, mut txt) = (0, 0, 0); let mut msg = vec![]; let mut t = 0.0;
    while t < t1 { let ats: Vec<At> = (0..n).map(|i| sim.at(i, t)).collect();
        let mv: Vec<usize> = (0..n).filter(|&i| matches!(ats[i].st, St::Walk | St::Hold) && ats[i].y > (rw.crust + 6) as f32).collect();
        for a in 0..mv.len() { for b in 0..a { let (p, q) = (&ats[mv[a]], &ats[mv[b]]); let opp = p.dir != 0 && q.dir == -p.dir && p.st == St::Walk && q.st == St::Walk; if !opp && (p.x - q.x).abs() < 9.0 && (p.y - q.y).abs() < 9.0 { over += 1; if msg.len() < 6 { msg.push(format!("overlap t={t:.2} {} {} ({:.0},{:.0}) ({:.0},{:.0})", sim.q[mv[a]].id, sim.q[mv[b]].id, p.x, p.y, q.x, q.y)); } } } }
        for i in 0..n { if let Some(p) = prev[i] { if p.st != St::Out && ats[i].st != St::Out { let d = (p.x - ats[i].x).hypot(p.y - ats[i].y); if d > 88.0 * 0.125 + 1.5 { jump += 1; msg.push(format!("jump {} t={t:.2} {d:.0}", sim.q[i].id)); } } } prev[i] = Some(ats[i]); }
        if (t * 2.0).fract() == 0.0 { let mut s = Sc::new(cols, rows - 3, 1, false, t); s.top = 1; s.strip = 2; HOUR.with(|h| *h.borrow_mut() = 13.6); rw_frame(&mut s, &rw, &sim, ags, m, &gcv, t, 0.0);
            for a in 0..s.tx.len() { let p = &s.tx[a]; let e = p.x + p.s.chars().count() as i32; if p.x < 0 || e > cols { txt += 1; if msg.len() < 12 { msg.push(format!("cut '{}' t={t:.2}", p.s)); } } for q in &s.tx[..a] { if p.y == q.y && p.x < q.x + q.s.chars().count() as i32 && q.x < e { txt += 1; if msg.len() < 12 { msg.push(format!("text over text '{}' '{}' t={t:.2}", p.s, q.s)); } } } } }
        t += 0.125; }
    println!("CHECK {name}: overlaps {over} jumps {jump} text {txt} | waited {:.1}s late {}", sim.held, sim.late); for m in msg { println!("   {m}"); }
}
/// random afternoons: thirty agents, ten minutes, a change every 10-40 s each
fn rw_fuzz(seed: i32, z: Sz4) -> (Vec<Ag>, Vec<Who>) {
    let mut ags = roster(30); let mut who = vec![];
    for (i, a) in ags.iter_mut().enumerate() { let i = i as i32; let pick = |n: i32| match (hsh(seed * 100 + i, n) * 12.0) as i32 { 0 | 1 => (Act::Work, Ac::Write), 2 => (Act::Work, Ac::Read), 3 => (Act::Work, Ac::Run), 4 => (Act::Work, Ac::Web), 5 => (Act::Work, Ac::Deleg), 6 | 7 => (Act::Work, Ac::None), 8 => (Act::Wait, Ac::None), 9 => (Act::Juggle, Ac::None), 10 => (Act::Work, Ac::Think), _ => (Act::Nap, Ac::None) };
        let p = pick(0); a.s.act = p.0; a.wk = if i % 3 == 0 { Wk::Ask } else { Wk::Turn }; let mut w = Who { id: a.s.id, start: ev(-1000.0, rmap(z, room_of(p.0, p.1)), p.0, p.1), evs: vec![] };
        let mut t = hsh(seed + 1, i) as f64 * 20.0; let mut n = 1; let mut pv = p; while t < 600.0 { let q = pick(n); if q != pv { w.evs.push(Ev { t, room: Some(rmap(z, room_of(q.0, q.1))), pour: false, act: q.0, ac: q.1 }); pv = q; } t += 10.0 + hsh(seed * 7 + i, n) as f64 * 30.0; n += 1; } who.push(w); }
    (ags, who)
}
#[test]
#[ignore]
fn rw_checks() {
    for cols in [200, 120] { let z = if cols >= 180 { Sz4::Full } else { Sz4::Mid };
        let c = rw_cast("tour", z); rw_check(&format!("{cols} tour"), cols, c.who.clone(), &c.ags, &c.m, 30.0);
        for name in ["busy", "all-waiting", "idle", "one"] { let c = rw_cast(name, z); rw_check(&format!("{cols} {name}"), cols, c.who.clone(), &c.ags, &c.m, 4.0); }
        for seed in 1..=3 { let (ags, who) = rw_fuzz(seed, z); rw_check(&format!("{cols} fuzz{seed}"), cols, who, &ags, &mach_calm(), 300.0); } }
}
/// too small for pictures: the same answers as text (80x24)
fn rw_text(name: &str, cols: i32, rows: i32) -> Sc {
    let c = rw_cast(name, Sz4::Full); let rw = rw_full(43); let sim = Sim::new(rw.world(), c.who.clone()); let t = 100.0;
    let ats: Vec<At> = (0..c.ags.len()).map(|i| sim.at(i, t)).collect(); let gcv = Canvas::new(2, 2); let _ = gcv;
    let cx = Cx { t0: t, rw: &rw, sim: &sim, ags: &c.ags, ats: &ats, m: &c.m, t, ask: 0, turn: 0, oldest: 0.0, subs: 0, chalk: (0, 0, 0.0), duos: &[], mood: &[] };
    let mut s = Sc::new(cols, rows - 1, 1, false, t); s.top = 1; s.strip = 0; for p in s.cv.px.iter_mut() { *p = PAGE; }
    let waits: Vec<(usize, f64)> = tickets(&cx).into_iter().map(|i| (i, cx.wait_age(i))).collect();
    let mut x = s.pt(1, 0, "rootop", LEAF_T) + 2; x = s.pt(x, 0, "lab", MINT) + 3; x = s.pt(x, 0, &format!("{} agents", c.ags.len()), SEC) + 3;
    if !waits.is_empty() { s.tx.push(Tx { x, y: 0, s: format!("● {} need you", waits.len()), c: AMBER, pill: 0.0, bold: true }); let old = waits.iter().map(|w| w.1).fold(0.0, f64::max); s.pt(x + 14, 0, &format!("oldest {}", age_s(old)), age_c(old)); }
    let mut y = 2; s.tb_cell(1, y, "NEED YOU", AMBER); y += 1;
    for (n, &(i, a)) in waits.iter().take(5).enumerate() { let q = &c.ags[i]; let line = line_of(i, q); let g = if q.wk == Wk::Ask { "?" } else if line.contains('✗') { "✗" } else { "✉" };
        let mut x = s.pt(2, y, &format!("{}", n + 1), age_c(a)) + 1; x = s.pt(x, y, g, age_c(a)) + 1; x = s.pt(x, y, &pad(q.name, 13), TXT) + 1; x = s.pt(x, y, &pad(q.s.project, 10), DIM_T) + 1;
        let aw = (cols - x - 6).max(4) as usize; s.pt(x, y, &pad(line, aw), if q.wk == Wk::Ask { CHALK } else { SEC }); s.pt(cols - 5, y, &format!("{:>4}", age_s(a)), age_c(a)); y += 1; }
    { let probs: Vec<String> = c.ags.iter().filter_map(|q| match q.prob { Prob::Stall(m) => Some(format!("{} quiet {}m", q.name, m as i32)), Prob::Crash(m) => Some(format!("{} ✗ crashed {}m", q.name, m as i32)), Prob::Limit(r) => Some(format!("{} limit {r}", q.name)), Prob::Compact => Some(format!("{} ↻ compacting", q.name)), Prob::No => None }).collect();
      if !probs.is_empty() { y += 1; s.tb_cell(1, y, "QUIET", PROB_T); let mut x = 10; for p in probs { if x + p.chars().count() as i32 + 3 > cols { y += 1; x = 10; } x = s.pt(x, y, &p, PROB_T) + 3; } y += 1; } }
    if waits.len() > 5 { s.pt(2, y, &format!("+{} more", waits.len() - 5), DIM_T); y += 1; }
    y += 1; s.tb_cell(1, y, "ROOMS", SEC); let mut x = 10; for q in &rw.rooms { if q.r == R::Front { continue; } let n = ats.iter().filter(|a| a.st == St::Parked && a.room == q.r).count(); if n == 0 { continue; } let w = format!("{} {n}", q.name); if x + w.len() as i32 + 3 > cols { y += 1; x = 10; } x = s.pt(x, y, &w, TXT) + 3; } y += 2;
    s.tb_cell(1, y, "JARS", SEC); let mut last = ""; let mut x = 10;
    for (i, q) in c.ags.iter().enumerate() { if q.s.project != last { if !last.is_empty() { y += 1; } last = q.s.project; s.pt(10, y, q.s.project, DIM_T); x = 22; }
        let (g, col) = match ats[i].act { Act::Wait => ("●", age_c(cx.wait_age(i))), Act::Work => ("●", hx(0x7ad46a)), Act::Nap => ("○", FAINT), _ => ("●", hx(0x6a9ae0)) }; x = s.pt(x, y, g, col); x += 1; }
    y += 2; s.tb_cell(1, y, "MACHINE", SEC); let m = &c.m; let mut x = 10; for (v, cc) in [(format!("cpu {:.0}%", m.cpu * 100.0), if m.cpu > 0.75 { AMBER } else { TXT }), (" · ".into(), DIM_T), (format!("mem {:.1}/{:.0}G", m.mem, m.mem_tot), TXT), (" · ".into(), DIM_T), (format!("swap {:.1}G", m.swap), TXT), (" · ".into(), DIM_T), (format!("gpu {:.0}%", m.gpu * 100.0), TXT), (" · ".into(), DIM_T), (format!("net ↑{:.1} ↓{:.1}MB/s", m.net, m.net_in), TXT)] { x = s.pt(x, y, &v, cc); }
    y += 1; s.tb_cell(1, y, "TODAY", SEC); let x = s.pt(10, y, &m.tok, TXT); let x = s.pt(x, y, " tokens · ", DIM_T); s.pt(x, y, &m.usd, HONEY_T);
    s.pt(1, rows - 1, "make the window bigger for the Rootworks (120x40 or more)", FAINT);
    s
}
#[test]
#[ignore]
fn rw_small() { for name in ["busy", "all-waiting"] { rw_text(name, 80, 24).write(&out_dir().join(format!("rw-text-{name}.ppm"))); } }
#[test]
#[ignore]
fn rw_night() { for (cols, rows) in [(200, 55), (120, 40)] { for k in [1, 2] { let s = rw_shot("busy", k, cols, rows, 100.0, Some(22.5)); s.write(&out_dir().join(format!("rw-night-{cols}-{}.ppm", if k == 2 { "hd" } else { "std" }))); } } }
/// how long a frame takes (the scene alone, then with the garden)
#[test]
#[ignore]
fn rw_bench() {
    for (cols, rows) in [(200, 55), (120, 40)] { for k in [1, 2] { let z = if cols >= 180 { Sz4::Full } else { Sz4::Mid }; let c = rw_cast("tour", z);
        let mut g = crate::ui::hd::isle_bg::Garden::new(cols, if z == Sz4::Full { 14 } else { 12 }, c.hour, 1.0, k == 2); let gy = g.ground() / k; let rw = if z == Sz4::Full { rw_full(gy) } else { rw_mid(gy) };
        let t0 = std::time::Instant::now(); let sim = Sim::new(rw.world(), c.who.clone()); let plan = t0.elapsed();
        let (mut scene, mut garden) = (std::time::Duration::ZERO, std::time::Duration::ZERO); let n = 64;
        for f in 0..n { let t = 2.0 + f as f64 / 8.0; let a = std::time::Instant::now(); let gcv = g.frame(100.0 + t, c.runs); garden += a.elapsed(); let mut s = Sc::new(cols, rows - 3, k, false, t); s.top = 1; s.strip = 2;
            let a = std::time::Instant::now(); rw_frame(&mut s, &rw, &sim, &c.ags, &c.m, gcv, t, 0.0); scene += a.elapsed(); }
        println!("BENCH {cols}x{rows} {}: scene {:.2} ms/frame, garden {:.2} ms/frame, planning the 30 agents' tour {:.1} ms", if k == 2 { "HD" } else { "std" }, scene.as_secs_f64() * 1000.0 / n as f64, garden.as_secs_f64() * 1000.0 / n as f64, plan.as_secs_f64() * 1000.0); } }
}
/// the busy afternoon with numbered labels, and what each number means underneath
#[test]
#[ignore]
fn rw_map() {
    for k in [2] { let mut s = rw_shot("busy", k, 200, 55, 100.0, None); let y0 = s.top + s.rows; s.strip = 10;
        // (scene std px x, y, number) — y in std px of the scene
        let marks: [(i32, i32, &str); 15] = [(100, 64, "2"), (32, 36, "3"), (286, 60, "4"), (286, 88, "5"), (392, 96, "6"), (282, 148, "7"), (330, 188, "8"), (130, 188, "9"), (16, 188, "10"), (60, 56, "11"), (150, 108, "12"), (128, 32, "13"), (290, 36, "14"), (170, 40, "15"), (200, 12, "16")];
        for (x, y, n) in marks { s.tb(x, y, n, hx(0x101010), 0.0); }
        let items = ["1 the top line: how many need you, the oldest, quiet problems, spend",
            "2 the bell porch: waiters queue with their ticket number and age",
            "3 the hatch: sessions climb in and out; its flag is up while anyone waits",
            "4 the ticket rail: who needs you, asking first, oldest first, with the ask",
            "5 the cabinet: a drawer per agent, by project, never re-sorted",
            "6 a drawer: lamp = state, vial = context (yellow 75%, red 90%), what it does",
            "7 the sap vein: beads to the flask, fixed spacing, bigger = more tokens/min",
            "8 today: tokens and spend, split by project",
            "9 the kilns: one per core (8 P, 4 E), flame = load, light spills past 70%",
            "10 the cistern: swap; its pump works while the machine swaps",
            "11 the memory vein: by kind; its valve hisses under pressure",
            "12 rooms: what each does; a seat's lamp lights when someone sits",
            "13 the periscope: up while an agent reads the web",
            "14 the hive's vent: one bee per helper agent; 15 net capsules: up out, down in",
            "16 the Sky Garden on top: weather = CPU, sprouts = runs, sun = clock"];
        for (i, t) in items.iter().enumerate() { let (col, row) = (i / 8, i % 8); let x = 2 + col as i32 * 100; let (n, rest) = t.split_once(' ').unwrap(); s.tx.push(Tx { x, y: y0 + 1 + row as i32, s: format!("{n:>2}"), c: AMBER, pill: 0.0, bold: true }); s.pt(x + 3, y0 + 1 + row as i32, rest, SEC); }
        // the markers need a disc behind them: paint them on the canvas
        for (x, y, n) in marks { let w = n.len() as f32; s.ell(x as f32 + w, y as f32 + 2.0, w + 1.6, 3.0, &|_, _, d, _, _| Some(if d > 0.8 { INK } else { AMBER })); }
        s.write(&out_dir().join("rw-map.ppm")); }
}
