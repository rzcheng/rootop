// ---------------------------------------------------------------- the page around the scene, the scenes, the checks
impl Sc {
    fn page(&mut self, la: &Lay, list: &[Ses], d: &Day, note: &str) {
        let cols = self.cols; let tall = la.z == Sz::Tall; let full = la.z == Sz::Full;
        let mut x = self.pt(1, 0, "rootop", LEAF_T) + if full { 3 } else { 2 };
        let names: &[&str] = if full { &["1 ops", "2 machine", "3 runs", "4 timeline", "5 disk", "6 tokens", "7 both"] } else if tall { &["1", "2", "3", "4", "5", "6 tokens", "7"] } else { &["1 ops", "2 mach", "3 runs", "4 time", "5 disk", "6 tokens", "7 both"] };
        for (i, v) in names.iter().enumerate() { let on = i == 5; self.tx.push(Tx { x, y: 0, s: if on { format!(" {v} ") } else { v.to_string() }, c: if on { LEAF_T } else { SEC }, pill: 0.0, bold: on }); x += v.len() as i32 + if on { 4 } else if tall { 1 } else { 2 }; }
        self.pt(x + 1, 0, "lab", MINT);
        let cl = if self.night { "21:00" } else { "13:40" }; if !tall { self.pt(cols - 11, 0, "●", hx(0x8acb6a)); self.pt(cols - 9, 0, "1s", SEC); } self.pt(cols - 6, 0, cl, SEC);
        let y = self.top + self.rows;
        let wr = |s: &mut Sc, mut x: i32, y: i32, v: &[(String, Rgb)]| { for (t, c) in v { x = s.pt(x, y, t, *c); } };
        self.pt(1, y, "TODAY", DIM_T); if full { wr(self, 10, y, &d.line); wr(self, 112, y, &d.line2); } else { wr(self, 10, y, &d.short); }
        let st_of = |s: &Ses| match s.act { Act::Work => (ac_name(s.ac).to_string(), HONEY_T), Act::Wait => (format!("! waiting {}", s.since), AMBER), Act::Nap => (format!("napping {}", s.since), DIM_T), _ => (format!("idle {}", s.since), DIM_T) };
        let ctxc = |f: f32| if f >= 0.85 { hx(0xe86a50) } else if f >= 0.6 { hx(0xe0a040) } else { hx(0xa89af0) };
        if !tall { self.pt(1, y + 1, "SEATS", DIM_T); }
        if list.is_empty() { self.pt(10, y + 1, "no live sessions · the last one ended 43m ago", SEC); }
        let (half, per) = if full { (2, 6) } else if tall { (1, 12) } else { (1, 6) };
        let shown = (half * per) as usize; let over = list.len() > shown; 
        for (i, s) in list.iter().enumerate() {
            let per = if full { ((list.len() as i32 + 1) / 2).clamp(5, 6) } else { per };
            let (cx, ry) = (if tall { 1 } else { 10 + (i as i32 / per) * ((cols - 10) / half) }, y + 1 + i as i32 % per); if i as i32 / per >= half { break; }
            if over && i == shown - 1 { self.pt(cx, ry, &format!("+{} more · ↓", list.len() - i), DIM_T); break; }
            let st = st_of(s); let idc = mix(accent(s.agent), WHITE, 0.2);
            if tall { self.pt(cx, ry, &format!("◆{}", s.id), idc); self.pt(cx + 8, ry, s.project, SEC); let w = match s.act { Act::Wait => "! waiting".to_string(), Act::Nap => "napping".into(), Act::Work => st.0.clone(), _ => "idle".into() }; self.pt(cx + 19, ry, &w, st.1);
                if s.act == Act::Work { let r = rate_s(s.rate); self.pt(cx + 37 - r.len() as i32, ry, &r, HONEY_T); } if let Some(f) = s.ctx { let p = format!("{:.0}%", f * 100.0); self.pt(cx + 42 - p.len() as i32, ry, &p, ctxc(f)); } self.pt(cx + 48 - s.work.len() as i32, ry, s.work, TXT); self.pt(cx + 55 - s.cost.len() as i32, ry, s.cost, HONEY_T); continue; }
            self.pt(cx, ry, &format!("◆{}", s.id), idc); self.pt(cx + 9, ry, s.project, SEC); self.pt(cx + 21, ry, s.model, DIM_T); self.pt(cx + 35, ry, &st.0, st.1);
            if s.act == Act::Work { let r = rate_s(s.rate); self.pt(cx + 55 - r.len() as i32, ry, &r, HONEY_T); }
            if let Some(f) = s.ctx { let p = format!("{:.0}%", f * 100.0); self.pt(cx + 62 - p.len() as i32, ry, &p, ctxc(f)); self.pt(cx + 63, ry, "ctx", FAINT); }
            self.pt(cx + 73 - s.work.len() as i32, ry, s.work, TXT); self.pt(cx + 81 - s.cost.len() as i32, ry, s.cost, HONEY_T); if s.comp > 0 { self.pt(cx + 83, ry, &lab::gauge::roman(s.comp), DIM_T); }
        }
        let y2 = self.top + self.rows + self.strip - 1;
        if tall { self.pt(1, y2, "↑↓ seat · ⏎ open · esc back", FAINT); self.pt(cols - note.chars().count() as i32 - 1, y2, note, FAINT); }
        else { self.pt(1, y2, "←→ ", SEC); self.pt(4, y2, "select a seat · ⏎ open · esc back · $ value · z calm", FAINT); self.pt(cols - note.chars().count() as i32 - 1, y2, note, FAINT); }
    }
}
fn remap(z: Sz, q: Vec<Who>) -> Vec<Who> { q.into_iter().map(|mut w| { w.start.room = w.start.room.map(|r| merge(z, r)); for e in &mut w.evs { e.room = e.room.map(|r| merge(z, r)); } w }).collect() }
fn who(id: &'static str, r: R, act: Act, ac: Ac) -> Who { Who { id, start: ev(-1000.0, r, act, ac), evs: vec![] } }
fn scene_cast(name: &str) -> (Vec<Who>, f64, Day) {
    use Ac::*; let (w, n, j) = (Act::Work, Act::Nap, Act::Juggle);
    match name {
        "one-agent" => (vec![who("a3f9c1", R::Press, w, Write)], 1.2, day_one()),
        "empty" => (vec![], 1.2, day_full()),
        "all-idle" => (vec![who("a3f9c1", R::Lounge, j, None), who("d06a47", R::Lounge, j, None), who("9e2b55", R::Dorm, n, None), who("01a211", R::Lounge, j, None), who("7be204", R::Lounge, j, None), who("e2c063", R::Dorm, n, None), who("4c2e19", R::Dorm, n, None), who("5f80aa", R::Out, j, None)], 1.7, day_full()),
        "one-waiting" => (vec![who("a3f9c1", R::Press, w, Write), who("d06a47", R::Engine, w, Run), who("9e2b55", R::Dorm, n, None), who("01a211", R::Shop, w, None), who("7be204", R::Front, Act::Wait, None), who("4c2e19", R::Lounge, j, None)], 1.6, day_full()),
        "all-waiting" => { let mut v: Vec<Who> = ["a3f9c1", "d06a47", "7be204", "e2c063", "5f80aa", "3d90ee"].into_iter().map(|i| who(i, R::Front, Act::Wait, None)).collect(); v.push(who("c41d07", R::Press, Act::Wait, None)); v.push(who("01a211", R::Shop, Act::Wait, None)); (v, 1.6, day_full()) }
        _ => { let mut v = vec![who("a3f9c1", R::Press, w, Write), who("d06a47", R::Meet, w, Deleg), who("9e2b55", R::Dorm, n, None), who("01a211", R::Shop, w, None), who("7be204", R::Front, Act::Wait, None), who("e2c063", R::Web, w, Web), who("4c2e19", R::Lounge, j, None), who("5f80aa", R::Study, w, Think), who("c41d07", R::Lounge, j, None), who("3d90ee", R::Engine, w, Run), who("6fb218", R::Web, w, None), who("b7719e", R::Out, w, None)];
            v[10].start.ac = Read; v[10] = who("6fb218", R::Web, w, None); v[10].evs.push(ev(0.2, R::Shop, w, None)); v[11].evs.push(ev(0.0, R::Shop, w, None)); (v, 2.9, day_full()) }
    }
}
const SCN: [&str; 6] = ["busy", "one-agent", "one-waiting", "all-waiting", "all-idle", "empty"];
fn shot(l: Lw, z: Sz, k: i32, night: bool, scene: &str, t: Option<f64>) -> Sc {
    let la = lay(l, z); let (c, t0, d) = scene_cast(scene); let sim = Sim::new(la.w.clone(), remap(z, c));
    let mut s = Sc::new(la.cols, la.rows, k, night, 0.0); if z == Sz::Tall { s.strip = 16; }
    let (_, ls) = draw(&mut s, &la, &sim, &busy(), &d, t.unwrap_or(t0)); s.page(&la, &live(&ls), &d, "mockup · synthetic data"); s
}
fn out_dir() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("LAB_OUT").unwrap()) }
#[test]
#[ignore]
fn show_stills() {
    let only = std::env::var("LAB_ONLY").unwrap_or_default();
    for (l, ln) in [(Lw::F, "f"), (Lw::G, "g")] { for (z, zn) in [(Sz::Full, "200x55"), (Sz::Small, "120x40"), (Sz::Tall, "60x62")] { for sc in SCN { for k in [1, 2] { for night in [true, false] {
        if z != Sz::Full && sc != "busy" && sc != "one-waiting" { continue; }
        let n = format!("{ln}-{zn}-{sc}-{}-{}", if k == 2 { "hd" } else { "std" }, if night { "night" } else { "day" }); if !only.is_empty() && !only.split(',').all(|o| n.contains(o)) { continue; }
        shot(l, z, k, night, sc, None).write(&out_dir().join(format!("{n}.ppm")));
    } } } } }
}
/// the tour: every moment once
fn tour() -> Vec<Who> {
    use Ac::*; let (w, n, j) = (Act::Work, Act::Nap, Act::Juggle); let mut v = vec![who("a3f9c1", R::Press, w, Write), who("d06a47", R::Press, w, Write), who("9e2b55", R::Dorm, n, None), who("01a211", R::Shop, w, None), who("7be204", R::Study, w, Read), who("e2c063", R::Web, w, Web), who("4c2e19", R::Lounge, j, None), who("5f80aa", R::Study, w, Think), who("c41d07", R::Lounge, j, None), who("3d90ee", R::Engine, w, Run), who("b7719e", R::Out, w, None)];
    v[10].evs.push(ev(0.5, R::Shop, w, None));
    v[4].evs.push(ev(5.0, R::Front, Act::Wait, None)); v[4].evs.push(ev(14.0, R::Press, w, Write));
    v[1].evs.push(ev(9.0, R::Meet, w, Deleg));
    v[5].evs.push(ev(18.0, R::Study, w, Read));
    v[0].evs.push(Ev { t: 24.0, room: Some(R::Lounge), pour: true, act: j, ac: None });
    v[6].evs.push(ev(27.0, R::Dorm, n, None));
    v
}
const TOUR_MILE: f64 = 37.0;
fn tour_day(t: f64) -> Day { let mut d = day_full(); let v = 2.46 + (t * 0.04 / TOUR_MILE) as f32; let v = if t >= TOUR_MILE { v.max(2.5) } else { v.min(2.499) }; d.tok = v; let s = format!("{v:.2}M"); d.today = s.clone(); d.f = v / 3.55 ; d.line[0].0 = s.clone(); d.short[0].0 = s; d.value = "≈$16.20".into(); d.line[4].0 = "≈$16.20".into(); d }
/// raw activity that flickers as real sessions do; the pacing rules decide who moves
fn pace_cast() -> Vec<Who> {
    use Ac::*; let w = Act::Work; let j = Act::Juggle;
    let mk = |id, seed: i32, main: [Ac; 3]| { let mut v = vec![(-60.0, w, main[0])]; let mut t = -60.0f64; let mut i = 0; while t < 75.0 { t += 2.0 + hsh(seed, i) as f64 * 5.0; let r = hsh(seed + 7, i); let phase = ((t + 60.0) / 45.0) as usize % 3; let a = if r < 0.62 { main[phase] } else if r < 0.8 { Read } else { Run }; v.push((t, w, a)); i += 1; } paced(id, &v) };
    vec![mk("a3f9c1", 11, [Write, Run, Write]), mk("d06a47", 23, [Read, Write, Deleg]), paced("9e2b55", &[(-900.0, Act::Nap, None)]), paced("01a211", &[(-60.0, w, None)]),
        paced("7be204", &[(-60.0, w, Write), (16.0, Act::Wait, None), (41.0, w, Write)]), mk("e2c063", 31, [Web, Read, Web]), paced("4c2e19", &[(-100.0, j, None), (52.0, Act::Nap, None)]), mk("5f80aa", 47, [Think, Think, Write]), paced("c41d07", &[(-60.0, w, Think), (30.0, j, None)]), paced("b7719e", &[(-200.0, Act::Empty, None), (6.0, w, None)])]
}
fn scen(name: &str) -> Vec<Who> { match name { "tour" => tour(), "pace" => pace_cast(), _ => scene_cast("busy").0 } }
#[test]
#[ignore]
fn show_frames() {
    let l = if std::env::var("LAB_L").unwrap() == "f" { Lw::F } else { Lw::G }; let k: i32 = std::env::var("LAB_K").unwrap().parse().unwrap(); let sc = std::env::var("LAB_SC").unwrap(); let (a, b): (usize, usize) = { let v = std::env::var("LAB_R").unwrap(); let (a, b) = v.split_once('-').unwrap(); (a.parse().unwrap(), b.parse().unwrap()) }; let st: usize = std::env::var("LAB_STEP").map_or(1, |v| v.parse().unwrap()); let night = std::env::var("LAB_DAY").is_err();
    let la = lay(l, Sz::Full); let sim = Sim::new(la.w.clone(), scen(&sc));
    for fr in (a..b).step_by(st) { let t = fr as f64 / 8.0; let mut s = Sc::new(la.cols, la.rows, k, night, 0.0); let d = if sc == "tour" { s.mile = (t - TOUR_MILE) as f32; tour_day(t) } else { day_full() }; let (_, ls) = draw(&mut s, &la, &sim, &busy(), &d, t); s.page(&la, &live(&ls), &d, if sc == "pace" { "real pacing rules · synthetic data" } else { "mockup · synthetic data" }); s.write(&out_dir().join(format!("{fr:04}.ppm"))); }
}
/// random days: 12 agents, ten minutes, a change every few seconds
fn fuzz(seed: i32) -> Vec<Who> { let ids = ["a3f9c1", "d06a47", "9e2b55", "01a211", "7be204", "e2c063", "4c2e19", "5f80aa", "c41d07", "3d90ee", "6fb218", "b7719e"];
    ids.into_iter().enumerate().map(|(i, id)| { let i = i as i32; let pick = |n: i32| match (hsh(seed * 100 + i, n) * 10.0) as i32 { 0 | 1 => (Act::Work, Ac::Write), 2 => (Act::Work, Ac::Read), 3 => (Act::Work, Ac::Run), 4 => (Act::Work, Ac::Web), 5 => (Act::Work, Ac::Deleg), 6 => (Act::Work, Ac::None), 7 => (Act::Wait, Ac::None), 8 => (Act::Juggle, Ac::None), _ => (Act::Nap, Ac::None) };
        let p = pick(0); let mut w = who(id, room_of(p.0, p.1), p.0, p.1); let mut t = hsh(seed + 1, i) as f64 * 20.0; let mut n = 1; let mut pv = p; while t < 600.0 { let q = pick(n); if q != pv { w.evs.push(Ev { t, room: Some(room_of(q.0, q.1)), pour: q.0.idle() && pv.0 == Act::Work, act: q.0, ac: q.1 }); pv = q; } t += 12.0 + hsh(seed * 7 + i, n) as f64 * 30.0; n += 1; } w }).collect() }
fn check(name: &str, la: &Lay, sim: &Sim, t1: f64, text: bool) {
    let n = sim.q.len(); let mut prev: Vec<Option<At>> = vec![None; n]; let (mut over, mut jump, mut txt, mut cov) = (0, 0, 0, 0); let mut most = 0; let mut msg = vec![];
    let mut t = 0.0; while t < t1 { let ats: Vec<At> = (0..n).map(|i| sim.at(i, t)).collect();
        let mv: Vec<usize> = (0..n).filter(|&i| matches!(ats[i].st, St::Walk | St::Hold | St::Pour) && ats[i].x > -13.0 && ats[i].x < (la.cols * 2 + 13) as f32 && !(0..sim.w.n.len()).any(|j| sim.w.nk[j] != Nk::Track && (sim.w.n[j].0 - ats[i].x).abs() < 0.1 && (sim.w.n[j].1 - ats[i].y).abs() < 0.1)).collect(); most = most.max(mv.iter().filter(|&&i| ats[i].st == St::Walk).count());
        for a in 0..mv.len() { for b in 0..a { let (p, q) = (&ats[mv[a]], &ats[mv[b]]); if (p.x - q.x).abs() < BW - 1.0 && (p.y - q.y).abs() < la.w.bh - 1.0 { over += 1; if msg.len() < 4 { msg.push(format!("overlap t={t:.2} {} {} at ({:.0},{:.0}) ({:.0},{:.0})", sim.q[mv[a]].id, sim.q[mv[b]].id, p.x, p.y, q.x, q.y)); } } } }
        for i in 0..n { if let Some(p) = prev[i] { if p.st != St::Out && ats[i].st != St::Out { let d = (p.x - ats[i].x).hypot(p.y - ats[i].y); if d > 88.0 * 0.125 + 1.5 { jump += 1; msg.push(format!("jump {} t={t:.2} {d:.0}", sim.q[i].id)); } } } prev[i] = Some(ats[i]); }
        // nobody in front of the plaque or a home slot
        if la.z == Sz::Full { for &i in &mv { let a = &ats[i]; let (x0, x1, y0, y1) = (a.x - 12.0, a.x + 12.0, a.y - 26.0, a.y); let rects: &[(f32, f32, f32, f32)] = if la.l == Lw::F { if a.y == 132.0 && a.x > 147.0 && a.x < 253.0 { &[] } else { &[(184.0, 216.0, 116.0, 124.0), (152.0, 248.0, 140.0, 180.0)] } } else if a.y < 110.0 && a.y > 60.0 && a.x > 110.0 && a.x < 290.0 { &[(118.0, 167.0, 70.0, 108.0), (234.0, 282.0, 70.0, 108.0)] } else { &[(184.0, 216.0, 100.0, 108.0), (118.0, 166.0, 70.0, 108.0), (235.0, 282.0, 70.0, 108.0)] };
            for r in rects { if x0 < r.1 && x1 > r.0 && y0 < r.3 && y1 > r.2 { cov += 1; if msg.len() < 8 { msg.push(format!("covers {r:?} {} t={t:.2} ({:.0},{:.0})", sim.q[i].id, a.x, a.y)); } } } } }
        if text { let mut s = Sc::new(la.cols, la.rows, 1, true, 0.0); if la.z == Sz::Tall { s.strip = 16; } let d = day_full(); let (_, ls) = draw(&mut s, la, sim, &busy(), &d, t); s.page(la, &live(&ls), &d, ""); for a in 0..s.tx.len() { let p = &s.tx[a]; let e = p.x + p.s.chars().count() as i32; if p.x < 0 || e > la.cols { txt += 1; if msg.len() < 12 { msg.push(format!("cut '{}' t={t:.2}", p.s)); } } for q in &s.tx[..a] { if p.y == q.y && p.x < q.x + q.s.chars().count() as i32 && q.x < e { txt += 1; if msg.len() < 12 { msg.push(format!("text '{}' x '{}' t={t:.2}", p.s, q.s)); } } } } }
        t += 0.125; }
    let walks: Vec<f64> = { let mut v = vec![]; for ls in &sim.legs { let mut st: Option<f64> = None; let mut end = 0.0; for l in ls { if l.t0 > end + 0.05 { if let Some(a) = st { v.push(end - a); st = None; } } if l.w == Wh::Put || (st.is_none() && l.w != Wh::Put) { if let Some(a) = st { if l.w == Wh::Put { v.push(end - a); } } if l.w == Wh::Put { st = Some(l.t0); } else if st.is_none() { st = Some(l.t0); } } end = l.t1; } if let Some(a) = st { v.push(end - a); } } v };
    let mx = walks.iter().cloned().fold(0.0, f64::max); let av = walks.iter().sum::<f64>() / walks.len().max(1) as f64;
    println!("CHECK {name}: overlaps {over} jumps {jump} text {txt} covered {cov} | walks {} avg {av:.1}s max {mx:.1}s, waited {:.1}s, late {}, most at once {most}", walks.len(), sim.held, sim.late); for m in msg { println!("   {m}"); }
}
#[test]
#[ignore]
fn show_check() {
    for (l, ln) in [(Lw::F, "f"), (Lw::G, "g")] { for z in [Sz::Full, Sz::Small, Sz::Tall] { let la = lay(l, z);
        // the longest walk with nobody else about
        let mut mx = (0.0, String::new()); if z == Sz::Full { let mut all: Vec<_> = la.w.spots.keys().cloned().collect(); all.sort(); for &a in &all { for &b in &all { if a.0 == b.0 { continue; } if let Some(p) = Sim::plan(&la.w, la.w.spots[&a], 0.0, la.w.spots[&b], false, true, &vec![vec![]; HORIZON]) { let d = p.last().unwrap().t1; if d > mx.0 { mx = (d, format!("{a:?} to {b:?}")); } } } } println!("LONGEST {ln} {:.1}s {}", mx.0, mx.1); }
        for sc in ["busy", "tour", "pace"] { let sim = Sim::new(la.w.clone(), remap(z, scen(sc))); check(&format!("{ln} {z:?} {sc}"), &la, &sim, if sc == "busy" { 12.0 } else if sc == "tour" { 44.0 } else { 75.0 }, true); }
        for seed in 1..=3 { let sim = Sim::new(la.w.clone(), remap(z, fuzz(seed))); check(&format!("{ln} {z:?} fuzz{seed}"), &la, &sim, 600.0, false); } } }
}

// ---------------------------------------------------------------- the fallbacks
impl Sc {
    fn tbox(&mut self, x: i32, y: i32, w: i32, h: i32, title: &str, c: Rgb, tc: Rgb) {
        let bar: String = std::iter::repeat('─').take((w - 2) as usize).collect(); self.pt(x, y, &format!("╭{bar}╮"), c); self.pt(x, y + h - 1, &format!("╰{bar}╯"), c); for j in 1..h - 1 { self.pt(x, y + j, "│", c); self.pt(x + w - 1, y + j, "│", c); }
        let t = format!(" {title} "); self.tx.retain(|q| !(q.y == y && q.x == x && q.s.starts_with('╭'))); let n = t.chars().count() as i32; let rest: String = std::iter::repeat('─').take((w - 3 - n).max(0) as usize).collect(); self.pt(x, y, "╭─", c); self.pt(x + 2, y, &t, tc); self.pt(x + 2 + n, y, &format!("{rest}╮"), c);
    }
    fn tbar(&mut self, x: i32, y: i32, w: i32, f: f32, c: Rgb) { let n = (f * w as f32 * 8.0).round() as i32; let mut s = String::new(); for i in 0..w { let v = (n - i * 8).clamp(0, 8); s.push([' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'][v as usize]); } self.pt(x, y, &s, c); }
    fn troom(&mut self, x: i32, y: i32, w: i32, h: i32, name: &str, l: &[&Ses], wait: bool) {
        let on = !l.is_empty(); let c = if wait && on { AMBER } else if on { hx(0x6a7a5a) } else { hx(0x34392f) }; self.tbox(x, y, w, h, &format!("{name} {}", l.len()), c, if wait && on { hx(0xffd080) } else if on { HONEY_T } else { FAINT });
        if wait { if on { self.tb_cell(x + 2, y + 1, "! NEEDS YOU", hx(0xffd080)); } else { self.pt(x + 2, y + 1, "nobody", FAINT); } }
        let y0 = y + 1 + (wait && on) as i32; let cap = ((h - 2 - (wait && on) as i32) / 2) as usize;
        for (i, s) in l.iter().enumerate() { let yy = y0 + i as i32 * 2; if i + 1 == cap && l.len() > cap { let ids: Vec<&str> = l[i..].iter().map(|z| z.id).collect(); let mut q = format!("+{}: ", ids.len()); for d in &ids { if (q.chars().count() + d.len() + 1) as i32 > w - 4 { break; } q.push_str(d); q.push(' '); } self.pt(x + 2, yy, q.trim_end(), DIM_T); break; } if i >= cap { break; }
            let v: (String, Rgb) = match s.act { Act::Work => (ac_name(s.ac).into(), HONEY_T), Act::Wait => (format!("waiting {}", s.since), AMBER), Act::Nap => ("zzz 7m".into(), hx(0x8a92c8)), _ => ("♪ idle 2m".into(), hx(0xc89ac8)) };
            self.pt(x + 2, yy, &format!("◆{}", s.id), mix(accent(s.agent), WHITE, 0.25)); if w >= 36 { self.pt(x + 10, yy, s.project, SEC); } self.pt(x + w - 2 - v.0.chars().count() as i32, yy, &v.0, v.1);
            let bw = w - 24; let (bx, by) = ((x + 4) * 2, yy * 4); self.r(bx, by, bx + bw * 2, by + 2, hx(0x2a2c1e)); self.r(bx, by, bx + (s.fill * (bw * 2) as f32).round() as i32, by + 2, GOLD[2]); self.pt(x + 5 + bw, yy + 1, s.work, TXT);
            if let Some(f) = s.ctx { let p = format!("{:.0}% ctx", f * 100.0); self.pt(x + w - 2 - p.len() as i32, yy + 1, &p, if f >= 0.85 { hx(0xe86a50) } else if f >= 0.6 { hx(0xe0a040) } else { hx(0xa89af0) }); } }
    }
    fn tb_cell(&mut self, x: i32, y: i32, s: &str, c: Rgb) { self.tx.push(Tx { x, y, s: s.into(), c, pill: 0.0, bold: true }); }
    fn tflask(&mut self, cx: i32, y0: i32, d: &Day) {
        // half-blocks only: every block is one cell wide and half a cell tall
        let (cx, y0) = (cx * 2, (y0 - 1) * 4); let h = 26; let rw = 13.0f32; let gl = hx(0x8ab8d0); let neck = 3; let top = 8;
        let hw = |j: i32| -> i32 { if j < top { neck } else { let v = ((j - top) as f32 + 0.5 - h as f32 / 2.0) / (h as f32 / 2.0); (((1.0 - v * v).max(0.0)).sqrt() * rw).round().max(neck as f32) as i32 } };
        let blk = |s: &mut Sc, x: i32, j: i32, c: Rgb| s.r(cx + x * 2, y0 + j * 2, cx + x * 2 + 2, y0 + j * 2 + 2, c);
        for x in -5..5 { blk(self, x, 0, gl); }
        for j in 1..top + h { let n = hw(j); let fill = j >= top && (top + h - j) as f32 / h as f32 <= d.f + 0.03; for x in -n..n { let c = if fill { if x < -n / 2 { GOLD[3] } else if x > n / 2 { GOLD[1] } else { GOLD[2] } } else { hx(0x1e2a34) }; blk(self, x, j, c); } let m = if j + 1 < top + h { (n - hw(j - 1)).abs().max(1) } else { n }; for e in 0..m.min(n) { blk(self, -n - 1 + e, j, gl); blk(self, n - e, j, gl); } }
        let yt = y0 / 4 + 1 + (top + h) / 2 + 1; let cx = cx / 2; let m = (d.tok / 0.5) as i32; let mut s = String::new(); for i in 0..6 { s.push(if i < m { '●' } else { '○' }); s.push(' '); } self.pt(cx - 6, yt, s.trim_end(), HONEY_T); self.pt(cx - 9, yt + 1, "one ● = 0.5M today", FAINT);
        let t = format!("{} today", d.today); self.tb_cell(cx - t.chars().count() as i32 / 2, yt + 2, &t, TXT); self.tb_cell(cx - d.value.chars().count() as i32 / 2, yt + 3, &d.value, hx(0xffe0a0));
    }
}
#[test]
#[ignore]
fn show_fallback() {
    for (l, ln) in [(Lw::F, "f"), (Lw::G, "g")] {
        let (c, t, d) = scene_cast("busy"); let la = lay(l, Sz::Full); let sim = Sim::new(la.w.clone(), c); let (_, ls) = state_at(&sim, &busy(), t); let ls = live(&ls);
        let mut s = Sc::new(120, 36, 1, true, 0.0); s.strip = 3; for p in &mut s.cv.px { *p = PAGE; }
        let mut x = s.pt(1, 0, "rootop", LEAF_T) + 2; for (i, v) in ["1 ops", "2 mach", "3 runs", "4 time", "5 disk", "6 tokens", "7 both"].iter().enumerate() { let on = i == 5; s.tx.push(Tx { x, y: 0, s: if on { format!(" {v} ") } else { v.to_string() }, c: if on { LEAF_T } else { SEC }, pill: 0.0, bold: on }); x += v.len() as i32 + if on { 4 } else { 2 }; } s.pt(x + 1, 0, "lab", MINT); s.pt(104, 0, "● 1s 21:00", SEC);
        let of = |r: R| -> Vec<&Ses> { ls.iter().filter(|z| room_of(z.act, z.ac) == r).collect() };
        if l == Lw::F {
            let left = [(R::Study, "STUDY"), (R::Press, "PRESS ROOM"), (R::Front, "FRONT DESK"), (R::Shop, "WORKSHOP")]; let right = [(R::Web, "OBSERVATORY"), (R::Meet, "MEETING"), (R::Lounge, "LOUNGE"), (R::Engine, "ENGINE ROOM")];
            for i in 0..4 { s.troom(1, 1 + i as i32 * 9, 43, 9, left[i].1, &of(left[i].0), left[i].0 == R::Front); s.troom(76, 1 + i as i32 * 9, 43, 9, right[i].1, &of(right[i].0), false); }
            s.troom(45, 1, 30, 6, "DORM", &of(R::Dorm), false); s.tflask(60, 10, &d);
        } else {
            for (i, (r, n)) in [(R::Study, "STUDY"), (R::Press, "PRESS ROOM"), (R::Web, "OBSERVATORY"), (R::Engine, "ENGINE ROOM")].into_iter().enumerate() { s.troom(1 + i as i32 * 30, 1, 28, 6, n, &of(r), false); }
            s.troom(1, 12, 38, 10, "FRONT DESK", &of(R::Front), true); s.troom(81, 12, 38, 10, "DORM", &of(R::Dorm), false); s.tflask(60, 8, &d);
            for (i, (r, n)) in [(R::Lounge, "LOUNGE"), (R::Meet, "MEETING"), (R::Shop, "WORKSHOP")].into_iter().enumerate() { s.troom(1 + i as i32 * 40, 30, 38, 7, n, &of(r), false); }
        }
        s.pt(1, 37, "TODAY", DIM_T); let mut x = 10; for (a, b) in &d.short { x = s.pt(x, 37, a, *b); } s.pt(1, 39, "text lab: this terminal has no Kitty graphics · gold bar = session tokens", FAINT); s.pt(92, 39, "mockup · synthetic data", FAINT);
        s.write(&out_dir().join(format!("{ln}-text-120x40.ppm")));
        if l == Lw::F { for k in [1, 2] { // too small for rooms: today's band stays
            let mut s = Sc::new(90, 12, k, true, 1.25); s.strip = 17; s.plates(0, 0, 180, 45, W_IRON, SEAM, (24, 10), true); s.slab(0, 44, 180, 4); s.main_h(2, 178, 5);
            for (i, z) in ["a3f9c1", "d06a47", "7be204", "01a211"].iter().filter_map(|d| ls.iter().find(|z| z.id == *d)).enumerate() { s.station(4 + i as i32 * 35, 44, 5, Some(z), OPT); s.label(5 + i as i32 * 35, 44, z, 0.55); } s.flask(160, 44, 14, 8, d.f, true); s.plaque_small(160, 32, &d);
            let mut x = s.pt(1, 0, "rootop", LEAF_T) + 2; for (i, v) in ["1", "2", "3", "4", "5", "6 tokens", "7"].iter().enumerate() { let on = i == 5; s.tx.push(Tx { x, y: 0, s: if on { format!(" {v} ") } else { v.to_string() }, c: if on { LEAF_T } else { SEC }, pill: 0.0, bold: on }); x += v.len() as i32 + if on { 4 } else { 2 }; } s.pt(84, 0, "21:00", SEC);
            s.pt(1, 13, "TODAY", DIM_T); let mut x = 10; for (a, b) in &d.short { x = s.pt(x, 13, a, *b); } for (i, z) in ls.iter().take(12).enumerate() { let y = 15 + i as i32; s.pt(1, y, &format!("◆{}", z.id), mix(accent(z.agent), WHITE, 0.2)); s.pt(10, y, z.project, SEC); s.pt(22, y, z.model, DIM_T); let v = match z.act { Act::Work => (ac_name(z.ac).to_string(), HONEY_T), Act::Wait => (format!("! waiting {}", z.since), AMBER), Act::Nap => ("napping 7m".into(), DIM_T), _ => ("idle 2m".into(), DIM_T) }; s.pt(36, y, &v.0, v.1); if let Some(f) = z.ctx { let q = format!("{:.0}%", f * 100.0); s.pt(60 - q.len() as i32, y, &q, hx(0xa89af0)); s.pt(61, y, "ctx", FAINT); } s.pt(72 - z.work.len() as i32, y, z.work, TXT); s.pt(80 - z.cost.len() as i32, y, z.cost, HONEY_T); }
            s.pt(1, 28, "the lab rooms need 112x38 (or 56x58 tall): showing the band", FAINT); s.write(&out_dir().join(format!("too-small-90x30-{}.ppm", if k == 2 { "hd" } else { "std" }))); } }
    }
}
// ---------------------------------------------------------------- the state map: one tile a state
#[test]
#[ignore]
fn show_states() {
    use Ac::*; let w = Act::Work;
    let tiles: Vec<(&str, &str, R, Act, Ac, &str, usize)> = vec![("THINKING", "Study, green or red chair", R::Study, w, Think, "a3f9c1", 1), ("READING", "Study, an open book", R::Study, w, Read, "a3f9c1", 1), ("WRITING", "Press room, typewriter", R::Press, w, Write, "a3f9c1", 1), ("RUNNING", "Engine room, boiler + wheel", R::Engine, w, Run, "a3f9c1", 1), ("WEB", "Observatory, globe + dish", R::Web, w, Web, "a3f9c1", 1), ("DELEGATING", "Meeting, one seedling each", R::Meet, w, Deleg, "d06a47", 1),
        ("WORKING, NO DETAIL", "Workshop, others", R::Shop, w, None, "01a211", 1), ("WAITING ON YOU", "Front desk, lamp + sign", R::Front, Act::Wait, None, "7be204", 1), ("IDLE UNDER 5 MIN", "Lounge, alone", R::Lounge, Act::Juggle, None, "c41d07", 1), ("IDLE, TWO OR MORE", "Lounge, a rally", R::Lounge, Act::Juggle, None, "c41d07", 4), ("NAPPING, OVER 5 MIN", "Dorm, eyes shut", R::Dorm, Act::Nap, None, "9e2b55", 1), ("NOBODY", "unlit, nothing moves", R::Press, w, None, "", 0)];
    for k in [1, 2] { let mut s = Sc::new(160, 53, k, true, 0.0); s.strip = 0; s.t = 1.7; for p in &mut s.cv.px { *p = PAGE; }
        for (i, (name, what, r, act, ac, id, n)) in tiles.iter().enumerate() { let (x0, y0) = (3 + (i as i32 % 3) * 106, 14 + (i as i32 / 3) * 52); let ids = ["4c2e19", "01a211", "7be204"];
            let mut xs: Vec<i32> = match r { R::Lounge => vec![12, 84, 34, 62], R::Engine => vec![44, 74, 17], R::Meet => vec![14, 84], _ => vec![17, 49, 81] }; if *r == R::Dorm { xs = vec![18, 50, 82]; }
            let q = rmk(*r, "", x0, x0 + 98, y0 + 34, y0 + 34, 34, &xs, &[]); let o = Occ { n: *n, acs: vec![*ac], spots: (0..*n).collect(), grips: vec![1.0; *n], subs: if *r == R::Meet { vec![(0, 3, 1.0)] } else { vec![] }, lit: if *n > 0 { 1.0 } else { 0.0 }, rt: 3.1, crown: false };
            let (t, st) = wall_of(*r); s.room(q.x0, q.fy - q.h, q.x1, q.fy, t, st); let fr = if *r == R::Lounge { 2 } else { q.spots.len() }; s.furn(*r, q.x0, q.x1, q.fy, q.h, &o, &q.spots[..fr]); if !matches!(r, R::Dorm | R::Lounge | R::Web | R::Front) { s.lampshade(x0 + 49, q.fy - q.h + 6, *n > 0); } if *n == 0 { s.ra(q.x0, q.fy - q.h, q.x1, q.fy, hx(0x070c16), 0.36); }
            for j in (0..*n).rev() { let idn = if j == 0 { *id } else { ids[j - 1] }; let mut z = busy().into_iter().find(|z| z.id == idn).unwrap(); z.act = *act; z.ac = *ac; let a = At { x: q.spots[j].0 as f32, y: q.spots[j].1 as f32, k: Ek::Walk, dir: 0, st: St::Parked, room: *r, spot: j, act: *act, ac: *ac, dact: *act, dac: *ac, grip: 1.0, arr: 9.0, since: 9.0, pour: 0.0, go: *r, leg: 0.0 }; s.agent(&z, &a, false); }
            s.furn_front(*r, q.x0, q.x1, q.fy, q.h, &o, &q.spots[..fr]); if *n == 0 { s.ra(q.x0, q.fy - 20, q.x1, q.fy, hx(0x070c16), 0.30); } s.r(q.x0, q.fy, q.x1, q.fy + 1, WOOD[3]); s.r(q.x0, q.fy + 1, q.x1, q.fy + 2, WOOD[1]);
            s.tb(x0, y0 - 9, name, if *act == Act::Wait { AMBER } else { TXT }, 0.0); s.tp(x0 + 2 * name.chars().count() as i32 + 3, y0 - 9, what, DIM_T, 0.0); }
        s.write(&out_dir().join(format!("state-map-{}.ppm", if k == 2 { "hd" } else { "std" })));
        // on the move, and a home slot
        let mut s = Sc::new(160, 14, k, true, 0.0); s.strip = 0; s.t = 1.7; for p in &mut s.cv.px { *p = PAGE; }
        let mv: [(&str, &str, Ek, St, &str, Act, Ac); 6] = [("WALKING", "a bubble says what for", Ek::Walk, St::Walk, "a3f9c1", w, Write), ("UP: LADDER", "", Ek::Climb, St::Walk, "01a211", w, None), ("DOWN: POLE", "", Ek::Pole, St::Walk, "b7719e", w, None), ("ZIP LINE", "top right to left", Ek::Zip, St::Walk, "6fb218", w, None), ("GOING TO THE DESK", "", Ek::Walk, St::Walk, "7be204", Act::Wait, None), ("FINISHED: POURS", "", Ek::Walk, St::Pour, "e2c063", Act::Juggle, None)];
        for (i, (n, what, ek, st, id, act, ac)) in mv.iter().enumerate() { let x = 24 + i as i32 * 46; let y = 48; let z = { let mut z = busy().into_iter().find(|z| z.id == *id).unwrap(); z.act = *act; z.ac = *ac; z }; if *ek == Ek::Climb { s.ladder(x, 12, 52); } if *ek == Ek::Pole { s.pole(x, 12, 52); } if *ek == Ek::Zip { s.rope((x as f32 + 20.0, 13.0), (x as f32 - 20.0, 27.0)); } if *ek == Ek::Walk { s.deck(x - 20, x + 20, y); }
            let a = At { x: x as f32, y: if *ek == Ek::Zip { 51.0 } else { y as f32 }, k: *ek, dir: if *ek == Ek::Zip { -1 } else { 1 }, st: *st, room: R::Shop, spot: 0, act: *act, ac: *ac, dact: *act, dac: *ac, grip: 1.0, arr: 9.0, since: 9.0, pour: 0.5, go: R::Shop, leg: 0.5 }; s.agent(&z, &a, false); s.tb(x - 20, 0, n, if *act == Act::Wait { AMBER } else { TXT }, 0.0); let _ = what; }
        let z = &busy()[1]; s.slot(292, 43, 24, Some(z), true); s.tb(284, 0, "HOME SLOT", TXT, 0.0);
        s.write(&out_dir().join(format!("state-moves-{}.ppm", if k == 2 { "hd" } else { "std" })));
    }
}
#[test]
#[ignore]
fn show_bench() {
    use std::time::Instant;
    for l in [Lw::F, Lw::G] { let la = lay(l, Sz::Full); let t0 = Instant::now(); let sim = Sim::new(la.w.clone(), pace_cast()); let plan = t0.elapsed().as_secs_f64() * 1e3; let nl: usize = sim.legs.iter().map(|x| x.iter().filter(|g| g.w == Wh::Put).count()).sum(); let t0 = Instant::now(); let sz = Sim::new(la.w.clone(), fuzz(1)); let pf = t0.elapsed().as_secs_f64() * 1e3; let nf: usize = sz.legs.iter().map(|x| x.iter().filter(|g| g.w == Wh::Put).count()).sum();
        println!("BENCH {} planner: pace {:.1} ms for {} moves, fuzz {:.1} ms for {} moves = {:.2} ms each", if l == Lw::F { "f" } else { "g" }, plan, nl, pf, nf, pf / nf as f64);
        for k in [1, 2] { let mut prev: Vec<Rgb> = vec![]; let (mut ch, mut dr, mut bg, mut n) = (0usize, 0.0, 0.0, 0); let mut rows = 0usize;
            for fr in 0..240 { let t = fr as f64 / 8.0; let mut s = Sc::new(la.cols, la.rows, k, true, 0.0); let t0 = Instant::now(); let _ = draw(&mut s, &la, &sim, &busy(), &day_full(), t); dr += t0.elapsed().as_secs_f64(); let mut q = Sc::new(la.cols, la.rows, k, true, 0.0); q.t = t; let t0 = Instant::now(); if l == Lw::F { bg_f(&mut q, &la) } else { bg_g(&mut q, &la) } bg += t0.elapsed().as_secs_f64();
                if !prev.is_empty() { ch += s.cv.px.iter().zip(&prev).filter(|(a, b)| a != b).count(); let w = (la.cols * 2 * k) as usize; let (tw, th) = (20 * k as usize, 20 * k as usize); let h = s.cv.px.len() / w; for ty in 0..h.div_ceil(th) { for tx in 0..w.div_ceil(tw) { let mut d = false; for y in ty * th..((ty + 1) * th).min(h) { let a = y * w + tx * tw; let b = (a + tw).min(y * w + w); if s.cv.px[a..b] != prev[a..b] { d = true; break; } } if d { rows += 1; } } } n += 1; } prev = s.cv.px.clone(); }
            let tot = prev.len(); let tiles = ((la.cols * 2) as usize).div_ceil(20) * ((la.rows * 4) as usize).div_ceil(20);
            println!("BENCH {} k{k}: draw {:.2} ms (of which backdrop {:.2}), pixels changed {:.2}% of {tot}, 20x20 tiles touched {:.1}% of {tiles}", if l == Lw::F { "f" } else { "g" }, dr / 240.0 * 1e3, bg / 240.0 * 1e3, ch as f64 / n as f64 / tot as f64 * 100.0, rows as f64 / n as f64 / tiles as f64 * 100.0); } }
}
