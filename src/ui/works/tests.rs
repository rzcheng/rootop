//! The Rootworks board, tested on synthetic data only (the made-up crowd in `demo`).
use super::*;
use crate::tokens::page::Page;
use crate::tokens::{ProjTok, SessTok};
use crate::ui::color::Palette;

/// A fixed instant (a weekday afternoon).
pub(super) const T0: f64 = demo::EPOCH;

pub(super) struct Crowd {
    s: Vec<SessTok>,
    p: Page,
    m: HashMap<String, ProjTok>,
    t: ProjTok,
}

pub(super) fn crowd(at: f64) -> Crowd {
    let (s, mut p, m, t) = demo::crowd(at);
    // (a fixed hour, the pictures': the same whatever the time zone)
    demo::day(&mut p, &t, at, 13);
    Crowd { s, p, m, t }
}

pub(super) fn inputs<'a>(c: &'a Crowd, now: f64, (graphics, hd): (bool, bool), t: f64) -> Inputs<'a> {
    Inputs {
        feed: Feed { sessions: &c.s, page: &c.p, projects: &c.m, total: &c.t, now },
        t,
        calm: false,
        graphics,
        hd,
        show_cost: true,
        machine: "cpu 47% · mem 24.1/36G · swap 1.2G · load 5.2".into(),
        mach: super::demo_mach(t, 1.0),
        // (no Sky Garden in the tests: the soil starts under an empty sky)
        garden: None,
        hour: 13.6,
        ground: None,
        busy: super::play::Busy::demo(1.0),
        quiet: crate::ui::works::QUIET,
    }
}

/// Draw one frame into a fresh buffer.
fn frame(c: &Crowd, v: &mut View, (w, h): (u16, u16), look: (bool, bool), t: f64) -> Buffer {
    let pal = Palette { truecolor: true, light: false };
    let area = Rect { x: 0, y: 0, width: w, height: h };
    let mut buf = Buffer::empty(area);
    let inp = inputs(c, T0 + t, look, t);
    let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
    draw(&mut p, &inp, v);
    buf
}

fn fnv(s: &[u8], mut h: u64) -> u64 {
    for b in s {
        h = (h ^ *b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

/// The frame as text: each row's symbols and a digest of its colours, then the picture's digest.
fn frame_text(buf: &Buffer, v: &View) -> String {
    let (w, h) = (buf.area.width, buf.area.height);
    let mut out = String::new();
    for y in 0..h {
        let text: String = (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect();
        let style: String = (0..w).map(|x| format!("{:?}{:?}{:?}", buf[(x, y)].fg, buf[(x, y)].bg, buf[(x, y)].modifier)).collect();
        out.push_str(&format!("{}  │{:016x}\n", text.trim_end(), fnv(style.as_bytes(), 0xcbf29ce484222325)));
    }
    if let Some(r) = v.art_at {
        let px: Vec<u8> = v.art.px.iter().flat_map(|c| c.iter().map(|x| x.clamp(0.0, 255.0) as u8)).collect();
        out.push_str(&format!("art {}x{} at {},{} {}x{} cells: {:016x}\n", v.art.w, v.art.h, r.x, r.y, r.width, r.height, fnv(&px, 0xcbf29ce484222325)));
    }
    out
}

/// (name, size, graphics, hd, keys)
type Case = (&'static str, (u16, u16), bool, bool, &'static str);
const CASES: [Case; 14] = [
    ("full-200x53", (200, 53), true, false, ""),
    ("full-200x53-hd", (200, 53), true, true, ""),
    ("full-200x53-cells", (200, 53), false, false, ""),
    ("full-200x53-focus", (200, 53), true, false, "2"),
    ("full-200x53-focus-hd", (200, 53), true, true, "2"),
    ("tall-128x72", (128, 72), true, false, ""),
    ("tall-128x72-hd-focus", (128, 72), true, true, "rrrrrt"),
    ("tall-128x72-list", (128, 72), true, false, "o"),
    ("mid-120x38", (120, 38), true, false, ""),
    ("mid-120x38-hd-focus", (120, 38), true, true, "rrrr"),
    ("mid-120x38-cells-focus", (120, 38), false, false, "1"),
    ("small-80x22", (80, 22), true, false, ""),
    ("small-60x48-hd-focus", (60, 48), true, true, "1"),
    ("text-80x22", (80, 22), false, false, "1"),
];

/// Draw a case: one frame to lay it out (the keys need the tickets), the keys, then the frame.
fn run_case(c: &Crowd, size: (u16, u16), look: (bool, bool), keys: &str, t: f64) -> (Buffer, View) {
    let mut v = View::default();
    frame(c, &mut v, size, look, t);
    script(&mut v, keys);
    let buf = frame(c, &mut v, size, look, t);
    (buf, v)
}

/// Golden frames of the board at its three sizes, standard and HD, with and without graphics,
/// picked and not. Re-record after an intended change: `GOLDEN_UPDATE=1 cargo test works`.
#[test]
fn golden_frames_of_the_board() {
    let c = crowd(T0 + 30.0);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/works");
    let update = std::env::var("GOLDEN_UPDATE").is_ok();
    let mut bad = vec![];
    for (name, size, g, hd, keys) in CASES {
        let (buf, v) = run_case(&c, size, (g, hd), keys, 30.0);
        let got = frame_text(&buf, &v);
        let path = dir.join(format!("{name}.txt"));
        if update {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, &got).unwrap();
            continue;
        }
        let want = std::fs::read_to_string(&path).unwrap_or_default();
        if want != got {
            bad.push(format!("{name}: differs from {} (GOLDEN_UPDATE=1 to re-record)\n{got}", path.display()));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Renders to look at (ignored): `WORKS_OUT=dir cargo test --release works_sheet -- --ignored`
/// writes each case as an .mvg (`magick mvg:x.mvg x.png`) with the text and the picture, and
/// the picture alone as a PNG.
#[test]
#[ignore]
fn works_sheet() {
    let Ok(dir) = std::env::var("WORKS_OUT") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let at: f64 = std::env::var("WORKS_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(30.0);
    let c = crowd(T0 + at);
    let font = std::env::var("ROOTOP_FONT").unwrap_or("/System/Library/Fonts/Menlo.ttc".into());
    for (name, size, g, hd, keys) in CASES {
        let (buf, v) = run_case(&c, size, (g, hd), keys, at);
        let imgs: Vec<(&Canvas, Rect)> = v.art_at.map(|r| (&v.art, r)).into_iter().collect();
        crate::render::buffer_mvg(&format!("{dir}/{name}.mvg"), &buf, &imgs, &font).unwrap();
        if v.art_at.is_some() {
            let rgb: Vec<u8> = v.art.px.iter().flat_map(|p| p.map(|x| x.clamp(0.0, 255.0) as u8)).collect();
            crate::render::write_png(&format!("{dir}/{name}-art.png"), v.art.w as usize, v.art.h as usize, &rgb).unwrap();
        }
    }
}

/// Frames of the rooms in motion (the picture only), for a GIF or a contact strip:
/// `WORKS_OUT=dir [WORKS_AT=s WORKS_FOR=s WORKS_STEP=s WORKS_HD=1 WORKS_SIZE=200x53 WORKS_HEAT=0..3
/// WORKS_HEAT_TO=0..3 WORKS_HOUR=h WORKS_WAITERS=n WORKS_GARDEN=1 WORKS_CALM=1] cargo test --release
/// works_motion -- --ignored` (`WORKS_HEAT_TO`: the strain moves there over the run, eased as live)
#[test]
#[ignore]
fn works_motion() {
    let Ok(dir) = std::env::var("WORKS_OUT") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let num = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (at, dur, step) = (num("WORKS_AT", 30.0), num("WORKS_FOR", 20.0), num("WORKS_STEP", 0.125));
    let hd = std::env::var("WORKS_HD").is_ok();
    let size =
        std::env::var("WORKS_SIZE").ok().and_then(|v| v.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((200u16, 53u16));
    let (h0, h1) = (num("WORKS_HEAT", 1.0) as f32, num("WORKS_HEAT_TO", num("WORKS_HEAT", 1.0)) as f32);
    let waiters = std::env::var("WORKS_WAITERS").ok().and_then(|v| v.parse().ok());
    let g = if std::env::var("WORKS_GARDEN").is_ok() { sky(size.0, size.1, hd) } else { None };
    let pal = Palette { truecolor: true, light: false };
    let area = Rect { x: 0, y: 0, width: size.0, height: size.1 };
    let mut v = View::default();
    let mut who: Option<[String; 2]> = None;
    let mut i = 0;
    let mut t = at;
    while t < at + dur {
        let mut c = crowd(T0 + t);
        if let Some(n) = waiters {
            demo::set_waiters(&mut c.s, n, T0 + at);
        }
        // (WORKS_IDLE=n: n with nothing to do; WORKS_DUET=k: their scenes are number k;
        // WORKS_BREAK=secs: that long into the run the left one of the first scene is asked
        // for, WORKS_BREAK_R=secs: the right one gets work)
        if let Some(n) = std::env::var("WORKS_IDLE").ok().and_then(|v| v.parse().ok()) {
            demo::set_idle(&mut c.s, n, T0 + at);
        }
        // (WORKS_KEYS="1.5=:b 4=:d": the bell after 1.5 s, a duck after 4: see `script`)
        for (s, keys) in std::env::var("WORKS_KEYS").unwrap_or_default().split(' ').filter_map(|q| q.split_once('=')) {
            let s: f64 = s.parse().unwrap();
            if t - at >= s && t - at < s + step - 1e-6 {
                super::script(&mut v, keys);
            }
        }
        crate::ui::lab::rw::only_duet(std::env::var("WORKS_DUET").ok().and_then(|v| v.parse().ok()));
        if let Some(d) = v.live.duets(t).first() {
            who.get_or_insert(d.0.clone());
        }
        for (key, j, to) in [("WORKS_BREAK", 0, crate::tokens::AgentState::Waiting), ("WORKS_BREAK_R", 1, crate::tokens::AgentState::Working)] {
            let cut = num(key, f64::MAX);
            if t - at >= cut
                && let Some(x) = who.as_ref().and_then(|w| c.s.iter_mut().find(|x| x.id == w[j]))
            {
                (x.state, x.state_since, x.last_ts) = (to, T0 + at + cut, T0 + at + cut);
                x.activity = crate::tokens::state::Activity::Writing;
            }
        }
        let mut buf = Buffer::empty(area);
        let mut inp = inputs(&c, T0 + t, (true, hd), t);
        inp.hour = num("WORKS_HOUR", 13.6);
        inp.calm = std::env::var("WORKS_CALM").is_ok();
        inp.garden = g.as_ref();
        inp.ground = g.as_ref().map(|_| (hd, 1));
        inp.mach = super::demo_mach(t, if t - at < 0.5 { h0 } else { h1 });
        let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
        draw(&mut p, &inp, &mut v);
        let rgb: Vec<u8> = v.art.px.iter().flat_map(|p| p.map(|x| x.clamp(0.0, 255.0) as u8)).collect();
        crate::render::write_png(&format!("{dir}/f{i:04}.png"), v.art.w as usize, v.art.h as usize, &rgb).unwrap();
        i += 1;
        t += step;
    }
}

fn ticket_ids(v: &View) -> Vec<String> {
    v.tickets.clone()
}

#[test]
fn keys_pick_tickets_and_step_through_the_cabinet() {
    let c = crowd(T0 + 30.0);
    let mut v = View::default();
    frame(&c, &mut v, (200, 53), (false, false), 30.0);
    let tk = ticket_ids(&v);
    assert!(tk.len() >= 2, "the crowd has people waiting");
    assert_eq!(key(&mut v, KeyCode::Char('2')), Key::Done);
    assert_eq!(v.sel.as_deref(), Some(tk[1].as_str()));
    assert_eq!(key(&mut v, KeyCode::Enter), Key::Done);
    assert_eq!(v.den.whose(), Some(tk[1].as_str()));
    assert_eq!(key(&mut v, KeyCode::Char('t')), Key::Details(tk[1].clone()));
    key(&mut v, KeyCode::Esc);
    assert!(matches!(key(&mut v, KeyCode::Char('9')), Key::Flash(_)) || tk.len() >= 9);
    assert_eq!(key(&mut v, KeyCode::Esc), Key::Done);
    assert_eq!(v.sel, None);
    assert_eq!(key(&mut v, KeyCode::Esc), Key::Pass, "esc with nothing picked is the app's");
    // ↓ from nothing picks the first drawer, then steps in cabinet order, stopping at the ends
    key(&mut v, KeyCode::Down);
    assert_eq!(v.sel.as_deref(), Some(v.cabinet[0].as_str()));
    key(&mut v, KeyCode::Up);
    assert_eq!(v.sel.as_deref(), Some(v.cabinet[0].as_str()));
    key(&mut v, KeyCode::Down);
    assert_eq!(v.sel.as_deref(), Some(v.cabinet[1].as_str()));
    assert_eq!(key(&mut v, KeyCode::Tab), Key::Pass);
}

#[test]
fn a_click_picks_the_drawer_or_ticket_under_it() {
    let c = crowd(T0 + 30.0);
    for (size, g) in [((200u16, 53u16), true), ((120, 38), false), ((80, 22), false)] {
        let mut v = View::default();
        frame(&c, &mut v, size, (g, false), 30.0);
        let (r, id) = v.hits.iter().find(|h| v.tickets.first() == Some(&h.1)).cloned().expect("ticket 1 is clickable");
        assert!(click(&mut v, r.x + r.width / 2, r.y));
        assert_eq!(v.sel.as_ref(), Some(&id));
        // a drawer's hit box: every cell of it picks it
        let last = v.cabinet.last().unwrap().clone();
        if let Some((r, _)) = v.hits.iter().find(|h| h.1 == last).cloned() {
            assert!(click(&mut v, r.x + r.width - 1, r.y + r.height - 1));
            assert_eq!(v.sel.as_ref(), Some(&last));
        }
        // clicking the top line clears the pick
        assert!(click(&mut v, 0, 0));
        assert_eq!(v.sel, None);
    }
}

#[test]
fn calm_mode_is_still_and_waiting_alone_moves_fast() {
    let c = crowd(T0 + 30.0);
    let mut v = View::default();
    let pal = Palette { truecolor: true, light: false };
    let area = Rect { x: 0, y: 0, width: 200, height: 53 };
    let mut buf = Buffer::empty(area);
    let mut inp = inputs(&c, T0 + 30.0, (true, true), 30.0);
    inp.calm = true;
    let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
    draw(&mut p, &inp, &mut v);
    assert!(!v.moves, "calm: no frames needed");
    let first = v.art.px.clone();
    inp.t = 30.3;
    let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
    draw(&mut p, &inp, &mut v);
    assert!(first == v.art.px, "calm: the picture holds still between frames");
    // not calm: it moves while someone waits
    inp.calm = false;
    let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
    draw(&mut p, &inp, &mut v);
    assert!(v.moves);
}

/// What moves in steps (the kilns, the water, the vein) is kept between them: the same picture, to
/// the px, as with each drawn again in every frame.
#[test]
fn things_kept_between_steps_look_as_drawn_again() {
    let area = Rect { x: 0, y: 0, width: 200, height: 53 };
    let pal = Palette { truecolor: true, light: false };
    let c = crowd(T0 + 30.0);
    for hd in [false, true] {
        let (mut kept, mut fresh) = (View::default(), View::default());
        for f in 0..72 {
            let at = |v: &mut View| {
                let mut buf = Buffer::empty(area);
                let mut inp = inputs(&c, T0 + 30.0, (true, hd), 30.0 + f as f64 / 24.0);
                inp.mach = demo_mach(30.0, 1.0);
                draw(&mut Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 }, &inp, v);
            };
            fresh.live.forget_steps();
            at(&mut kept);
            at(&mut fresh);
            let off = (0..kept.art.px.len())
                .filter(|&i| kept.art.px[i] != fresh.art.px[i])
                .map(|i| (i as i32 % kept.art.w, i as i32 / kept.art.w))
                .collect::<Vec<_>>();
            assert!(off.is_empty(), "hd {hd}, frame {f}: {} px differ, the first at {:?}", off.len(), off[0]);
        }
    }
}

/// Calm: a new reading is drawn where it is shown and moves nobody, however long it has been.
/// Those at work change rooms at most every ten seconds, all at once; who starts to wait is on the
/// porch at once.
#[test]
fn calm_mode_moves_only_what_changed() {
    use crate::tokens::{AgentState, state::Activity};
    let area = Rect { x: 0, y: 0, width: 200, height: 53 };
    let pal = Palette { truecolor: true, light: false };
    for hd in [false, true] {
        let mut v = View::default();
        let at = |v: &mut View, c: &Crowd, t: f64, load: f32| {
            let mut buf = Buffer::empty(area);
            let mut inp = inputs(c, T0 + 30.0, (true, hd), t);
            (inp.calm, inp.mach) = (true, demo_mach(30.0, 1.0));
            inp.mach.cores[0].1 = load;
            draw(&mut Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 }, &inp, v);
            v.art.px.clone()
        };
        let mut c = crowd(T0 + 30.0);
        let a = at(&mut v, &c, 30.0, 0.2);
        let b = at(&mut v, &c, 47.3, 0.9);
        // (a kiln's fire: nothing from the lowest rooms up is another picture)
        let low = v.live.rooms().iter().map(|r| r.2.1).max().unwrap() * if hd { 2 } else { 1 };
        let off: Vec<(i32, i32)> = (0..a.len()).filter(|&i| a[i] != b[i]).map(|i| (i as i32 % v.art.w, i as i32 / v.art.w)).collect();
        assert!(!off.is_empty(), "hd {hd}: the kiln shows it");
        let over: Vec<_> = off.iter().filter(|p| p.1 < low).collect();
        assert!(over.is_empty(), "hd {hd}: {} px over the lowest rooms ({low}) change, from {:?}", over.len(), &over[..over.len().min(30)]);
        // one turns to other work, one starts to wait
        let mut busy = (0..c.s.len()).filter(|&i| c.s[i].state == AgentState::Working && c.s[i].agent == "claude" && c.s[i].activity != Activity::Running);
        let (i, j) = (busy.next().unwrap(), busy.next().unwrap());
        let (one, two) = (c.s[i].id.clone(), c.s[j].id.clone());
        let was = v.live.inside(&one, 47.3);
        c.s[i].activity = Activity::Running;
        (c.s[j].state, c.s[j].state_since) = (AgentState::Waiting, T0 + 29.0);
        at(&mut v, &c, 48.0, 0.9);
        assert!(v.live.in_porch(&two, 48.0), "hd {hd}: who needs you is on the porch at once");
        assert_eq!(v.live.inside(&one, 48.0), was, "hd {hd}: the other is still where it was");
        at(&mut v, &c, 58.0, 0.9);
        assert_ne!(v.live.inside(&one, 58.0), was, "hd {hd}: and now in the engine room");
    }
}

/// Saturated warm colour (amber, orange, red) belongs to waiting: with no one waiting, neither
/// the board's picture nor the words use it.
#[test]
fn warm_colour_is_reserved_for_waiting() {
    let warm = |c: Rgb| {
        let (r, g, b) = (c[0], c[1], c[2]);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let sat = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
        // hue between red and yellow-orange, bright and saturated
        r == mx && g < r * 0.8 && sat > 0.55 && mx > 150.0
    };
    let now = T0 + 30.0;
    let mut c = crowd(now);
    for s in &mut c.s {
        if matches!(s.state, crate::tokens::AgentState::Waiting | crate::tokens::AgentState::YourTurn) {
            s.state = crate::tokens::AgentState::Working;
        }
    }
    for (size, hd) in [((200u16, 53u16), false), ((200, 53), true), ((120, 38), false)] {
        let mut v = View::default();
        let buf = frame(&c, &mut v, size, (true, hd), 30.0);
        // with the scene, the list in the sky; the rest follows the design's light pass (the porch
        // glows only while someone waits)
        let sky = super::scene_size(size.0, size.1, None).map_or(v.art.h / v.art.pyr, |_| v.list.1 as i32);
        let (bx0, by0, by1) = (0, 0, sky * v.art.pyr);
        let hot = v.art.px.iter().enumerate().filter(|(i, p)| (*i as i32 % v.art.w) >= bx0 && (by0..by1).contains(&(*i as i32 / v.art.w)) && warm(**p)).count();
        assert_eq!(hot, 0, "{size:?} hd={hd}: {hot} warm px with no one waiting");
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                // (the top line and the list: the scene's own words follow the design)
                let on_board = y == 0 || (x as i32 * v.art.pxc >= bx0 && ((y as i32 - 1) * v.art.pyr) >= by0 && ((y as i32 - 1) * v.art.pyr) < by1);
                if let ratatui::style::Color::Rgb(r, g, b) = buf[(x, y)].fg
                    && buf[(x, y)].symbol() != " "
                    && on_board
                {
                    assert!(!warm([r as f32, g as f32, b as f32]), "warm text at {x},{y}: {:?}", buf[(x, y)].symbol());
                }
            }
        }
    }
    // and with people waiting there is some (the stripes, lamps, ages)
    let c = crowd(now);
    let mut v = View::default();
    frame(&c, &mut v, (200, 53), (true, false), 30.0);
    assert!(v.art.px.iter().any(|p| warm(*p)));
}

/// A lamp changes colour over 0.4 s, never in one frame.
#[test]
fn lamps_fade_between_states() {
    let now = T0 + 30.0;
    let mut c = crowd(now);
    let i = c.s.iter().position(|s| s.state == crate::tokens::AgentState::Working).unwrap();
    let id = c.s[i].id.clone();
    let mut v = View::default();
    frame(&c, &mut v, (200, 53), (true, false), 30.0);
    let before = v.lamps[&id].shown;
    c.s[i].state = crate::tokens::AgentState::Idle;
    let b = board::build(&Feed { sessions: &c.s, page: &c.p, projects: &c.m, total: &c.t, now }, &mut v.order);
    let target = draw::lamp_c(&b.agents[b.find(&id).unwrap()], now);
    let mut last = before;
    for k in 1..=8 {
        let t = 30.0 + k as f64 * 0.0625;
        let b = board::build(&Feed { sessions: &c.s, page: &c.p, projects: &c.m, total: &c.t, now }, &mut v.order);
        let cols = lamps(&mut v, &b, now, t, false);
        let cur = cols[b.find(&id).unwrap()];
        let step = (0..3).map(|j| (cur[j] - last[j]).abs()).fold(0.0, f32::max);
        let span = (0..3).map(|j| (target[j] - before[j]).abs()).fold(0.0, f32::max);
        assert!(step <= span * 0.2 + 1.0, "frame {k}: the lamp jumped {step} of {span}");
        last = cur;
    }
    assert!((0..3).all(|j| (last[j] - target[j]).abs() < 1.0), "it arrives within 0.5 s");
}

/// The text board at the smallest sizes keeps its first answers: who needs you and the agents.
#[test]
fn the_text_board_fits_small_windows() {
    let c = crowd(T0 + 30.0);
    for (w, h) in [(80u16, 22u16), (60, 18), (100, 30), (119, 37), (40, 6)] {
        let mut v = View::default();
        let buf = frame(&c, &mut v, (w, h), (false, false), 30.0);
        let text: String = (0..h).map(|y| (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>() + "\n").collect();
        assert!(text.contains("need you"), "{w}x{h}:\n{text}");
        if h >= 18 {
            assert!(text.contains("NEED YOU") && text.contains("AGENTS"), "{w}x{h}:\n{text}");
        }
    }
}

/// With nobody here, the Works says why: still reading, no logs where the agents keep them, or
/// no one at work lately; the board and the scene's list both show it.
#[test]
fn an_empty_works_says_why() {
    let mut tok = crate::tokens::Summary::default();
    assert!(super::quiet(&tok).contains("reading"), "before the first read");
    tok.ready = true;
    assert!(super::quiet(&tok).contains("no agent logs found"), "no log folder");
    tok.agents = vec!["claude".into()];
    assert_eq!(super::quiet(&tok), QUIET, "logs, but nobody lately");
    let c = Crowd { s: vec![], p: Page::default(), m: HashMap::new(), t: ProjTok::default() };
    let pal = Palette { truecolor: true, light: false };
    for (w, h, look) in [(100u16, 30u16, (false, false)), (200, 53, (true, false)), (128, 72, (true, true))] {
        let area = Rect { x: 0, y: 0, width: w, height: h };
        let mut buf = Buffer::empty(area);
        let inp = Inputs { quiet: "no agent logs found: see docs/works.md", ..inputs(&c, T0, look, 0.0) };
        draw(&mut Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 }, &inp, &mut View::default());
        let text: String = (0..h).map(|y| (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>() + "\n").collect();
        assert!(text.contains("no agent logs found"), "{w}x{h} {look:?}:\n{text}");
    }
}

/// A made-up Sky Garden strip for a scene of `w` × `h` cells: a flat sky over a grass line where
/// the garden would put its ground (what the scene's turf takes its colour from).
fn sky(w: u16, h: u16, hd: bool) -> Option<Canvas> {
    let z = super::scene_size(w, h, Some((hd, 1)))?;
    let k = if hd { 2 } else { 1 };
    let gh = z.garden_rows() * 4;
    let mut cv = Canvas::new(w as i32 * 2 * k, gh * k);
    let gy = super::garden_ground(gh, hd, 1);
    for y in 0..cv.h {
        let c = if y / k < gy { [70.0, 110.0, 170.0] } else { [70.0, 120.0, 50.0] };
        for x in 0..cv.w {
            cv.set(x, y, c);
        }
    }
    Some(cv)
}

/// One frame with a garden canvas over the scene and the machine at strain `heat`.
fn frame_full(c: &Crowd, v: &mut View, (w, h): (u16, u16), hd: bool, t: f64, garden: Option<&Canvas>, heat: f32) -> Buffer {
    let pal = Palette { truecolor: true, light: false };
    let area = Rect { x: 0, y: 0, width: w, height: h };
    let mut buf = Buffer::empty(area);
    let mut inp = inputs(c, T0 + t, (true, hd), t);
    inp.garden = garden;
    inp.ground = garden.map(|_| (hd, 1));
    inp.mach = super::demo_mach(t, heat);
    let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
    draw(&mut p, &inp, v);
    buf
}

/// Frame cost at 200×53 and 120×38, standard and HD, and 240×66 HD (ignored; run with --release);
/// then the same with a Sky Garden canvas over the scene and the machine on fire (heat 3: the
/// turf's colour, the underglow, cracks and embers are drawn every frame).
#[test]
#[ignore]
fn works_bench() {
    let c = crowd(T0 + 30.0);
    let cases = [((128u16, 72u16), false), ((128, 72), true), ((200, 53), false), ((200, 53), true), ((120, 38), false), ((120, 38), true), ((240, 66), true)];
    for (garden, heat) in [(false, 1.0f32), (true, 3.0)] {
        for (size, hd) in cases {
            let g = if garden { sky(size.0, size.1, hd) } else { None };
            let mut v = View::default();
            frame_full(&c, &mut v, size, hd, 30.0, g.as_ref(), heat);
            let n = 200;
            // thread CPU, not wall time: what else the machine is doing doesn't change it much
            let t0 = crate::ui::thread_cpu();
            for k in 0..n {
                frame_full(&c, &mut v, size, hd, 30.0 + k as f64 / 8.0, g.as_ref(), heat);
            }
            let ms = (crate::ui::thread_cpu() - t0) * 1000.0 / n as f64;
            println!(
                "BENCH works {}x{} {}{}: {ms:.2} ms CPU/frame",
                size.0,
                size.1,
                if hd { "HD" } else { "std" },
                if garden { " +garden heat 3" } else { "" }
            );
            crate::ui::lab::rw::prof_dump();
        }
    }
}

/// With graphics, the scene fills the window at any size from 120×38 up, with all nine rooms where
/// they fit (seven in the shortest windows), and the open list has everyone.
#[test]
fn the_scene_fills_any_window_and_shows_everyone() {
    let c = crowd(T0 + 30.0);
    // (and a 200x53 and a 120x38 terminal: the view under the tab bar)
    for (w, h, rooms) in
        [(200u16, 53u16, 9), (200, 52, 9), (200, 38, 9), (240, 66, 9), (128, 72, 9), (130, 42, 7), (160, 50, 9), (120, 38, 7), (120, 36, 7), (199, 70, 9)]
    {
        for hd in [false, true] {
            let mut v = View::default();
            frame(&c, &mut v, (w, h), (true, hd), 30.0);
            let k = if hd { 2 } else { 1 };
            let r = v.art_at.expect("a scene");
            let z = super::scene_size(w, h, None).unwrap();
            assert_eq!(z.rooms(), rooms, "{w}x{h}: rooms");
            assert_eq!((r.width, r.height), (w, h - 1), "{w}x{h}: the picture covers the window under the top line");
            assert_eq!((v.art.w, v.art.h), (w as i32 * 2 * k, (h as i32 - 1) * 4 * k));
            // no dark band: under the sky (the tests have no Sky Garden) the right edge is painted
            let dark = |p: &[f32; 3]| p.iter().all(|c| *c < 12.0);
            let y0 = z.garden_rows() * 4 * k;
            let right = (y0..v.art.h).filter(|y| dark(&v.art.px[(y * v.art.w + v.art.w - 1) as usize])).count();
            assert_eq!(right, 0, "{w}x{h} hd={hd}: the right edge is dark in {right} rows under the sky");
            // every worker on screen can be clicked, and so can everyone in the open list
            let ids = |v: &View| v.hits.iter().map(|h| h.1.clone()).filter(|s| !s.is_empty()).collect::<std::collections::HashSet<String>>();
            assert!(v.spots.len() >= 20 && v.spots.iter().all(|s| ids(&v).contains(&s.0)), "{w}x{h}: {} workers", v.spots.len());
            key(&mut v, KeyCode::Char('o'));
            frame(&c, &mut v, (w, h), (true, hd), 30.0);
            assert_eq!(ids(&v).len(), v.cabinet.len(), "{w}x{h}: everyone is in the open list");
        }
    }
}

/// The picked agent's card is in the sky: it hides no room.
#[test]
fn the_focus_card_hides_no_room() {
    let c = crowd(T0 + 30.0);
    for (w, h) in [(200u16, 53u16), (120, 38), (240, 66), (128, 72), (170, 50)] {
        let mut v = View::default();
        frame(&c, &mut v, (w, h), (true, true), 30.0);
        for id in v.cabinet.clone() {
            v.sel = Some(id.clone());
            let buf = frame(&c, &mut v, (w, h), (true, true), 30.0);
            let top = super::scene_size(w, h, None).unwrap().rooms_rows().0;
            let row = (0..h).find(|&y| (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>().contains("esc close")).expect("the card shows");
            assert!((row as i32) < top, "{w}x{h}: {id}'s card reaches row {row}, the rooms start at {top}");
        }
    }
}

/// In the rooms: the arrows go to whoever stands there, → alone reaches everyone on screen, Tab
/// goes down the list while someone is picked (and is the app's when no one is), `o` opens the
/// list, and a click picks a worker, its name, or its line.
#[test]
fn anyone_in_the_rooms_can_be_picked() {
    let c = crowd(T0 + 30.0);
    for size in [(128u16, 72u16), (120, 38), (220, 60)] {
        let mut v = View::default();
        let draw = |v: &mut View| frame(&c, v, size, (true, false), 30.0);
        draw(&mut v);
        assert_eq!(key(&mut v, KeyCode::Tab), Key::Pass, "no one picked: the next view");
        key(&mut v, KeyCode::Right);
        assert_eq!(v.sel, v.tickets.first().cloned(), "first, whoever has waited longest");
        while {
            let s = v.sel.clone();
            key(&mut v, KeyCode::Left);
            v.sel != s
        } {}
        let mut seen = std::collections::HashSet::new();
        while seen.insert(v.sel.clone()) {
            key(&mut v, KeyCode::Right);
        }
        assert_eq!(seen.len(), v.spots.len(), "{size:?}: → reaches every worker");
        // Tab: the list, round and round; Esc lets go
        v.sel = Some(v.cabinet[0].clone());
        for i in 1..=v.cabinet.len() {
            assert_eq!(key(&mut v, KeyCode::Tab), Key::Done);
            assert_eq!(v.sel.as_ref(), Some(&v.cabinet[i % v.cabinet.len()]));
        }
        key(&mut v, KeyCode::BackTab);
        assert_eq!(v.sel.as_ref(), v.cabinet.last());
        key(&mut v, KeyCode::Esc);
        assert_eq!(v.sel, None);
        // a click in the middle of every worker picks it, or a name over it
        draw(&mut v);
        for (id, _, _) in v.spots.clone() {
            let (x, y, ..) = v.live.body(&id, 30.0).unwrap();
            let area = v.art_at.unwrap();
            assert!(click(&mut v, area.x + x as u16 / 2, area.y + (y as u16 - 5) / 4) || v.sel.is_some());
            let got = v.sel.clone().unwrap();
            let (gx, gy, ..) = v.live.body(&got, 30.0).unwrap();
            assert!((gx - x).abs() <= 8.0 && (gy - y).abs() <= 14.0, "{size:?}: a click on {id} picked {got}");
        }
        // the list: "+N more" opens it, a line picks and closes it, a click beside it closes it
        let (r, _) = v.hits.iter().find(|h| h.1.is_empty()).cloned().expect("+N more");
        assert!(click(&mut v, r.x + 8, r.y) && v.all);
        draw(&mut v);
        let last = v.cabinet.last().unwrap().clone();
        let (r, _) = v.hits.iter().find(|h| h.1 == last).cloned().expect("everyone is in it");
        assert!(click(&mut v, r.x + 8, r.y) && !v.all);
        assert_eq!(v.sel, Some(last));
        key(&mut v, KeyCode::Char('o'));
        draw(&mut v);
        assert!(v.all && click(&mut v, 0, size.1 - 1) && !v.all);
    }
}

/// The slim list grows and shrinks on the clock (never a step), and not at all in calm mode.
#[test]
fn the_list_grows_smoothly() {
    let mut c = crowd(T0 + 30.0);
    let mut v = View::default();
    let all = c.s.clone();
    c.s.truncate(3);
    let edge = |v: &View| v.list;
    frame(&c, &mut v, (128, 72), (true, false), 30.0);
    let h0 = edge(&v).1;
    c.s = all;
    let mut last = h0;
    let mut tall = vec![];
    for j in 0..20 {
        let t = 30.1 + j as f64 / 30.0;
        frame(&c, &mut v, (128, 72), (true, false), t);
        let (from, to, t0) = edge(&v);
        let u = ((t - t0) / super::LIST_GROW).clamp(0.0, 1.0) as f32;
        let now = from + (to - from) * (1.0 - (1.0 - u).powi(3));
        assert!(now >= last - 1e-3 && now - last <= (to - h0) * 0.35, "the list jumps from {last} to {now} rows");
        last = now;
        tall.push(now);
    }
    assert!(last > h0 && last == edge(&v).1, "it arrives: {tall:?}");
}

/// The crust starts under the Sky Garden's ground at the same depth at every window size (the
/// garden keeps a quarter of a taller strip for its island's underside: without this the sky
/// showed between the island and the soil).
#[test]
fn the_crust_meets_the_garden_at_any_height() {
    for hd in [true, false] {
        for (w, h) in [(200u16, 53u16), (200, 70), (240, 66), (120, 38), (130, 42), (160, 50), (128, 72)] {
            let z = super::scene_size(w, h, Some((hd, 1))).unwrap();
            let d = z.crust() - super::garden_ground(z.garden_rows() * 4, hd, 1);
            assert_eq!(d, hd as i32, "{w}x{h} hd={hd}: the crust is {d} px under the garden's ground");
        }
    }
}

/// Every agent sitting or standing still is alive: over 8 s at 8 fps the picture round each one
/// changes again and again (breath, blinks, its sprout, its work), and no two neighbours change
/// in step. Standard and HD.
#[test]
fn every_agent_moves() {
    let c = crowd(T0 + 30.0);
    for hd in [true, false] {
        let k = if hd { 2 } else { 1 };
        let mut v = View::default();
        let mut boxes: Vec<(String, (f32, f32), Vec<u64>)> = vec![];
        for j in 0..64 {
            let t = 30.0 + j as f64 / 8.0;
            frame(&c, &mut v, (200, 53), (true, hd), t);
            if j == 0 {
                for id in v.cabinet.clone() {
                    if let Some((x, y, _)) = v.live.sprite(&id, t) {
                        boxes.push((id, (x, y), vec![]));
                    }
                }
            }
            for (id, (x0, y0), hs) in &mut boxes {
                // (only those that stay put the whole time)
                let Some((x, y, _)) = v.live.sprite(id, t) else {
                    hs.clear();
                    continue;
                };
                if (x - *x0).abs() > 0.01 || (y - *y0).abs() > 0.01 {
                    hs.push(u64::MAX - j);
                    continue;
                }
                let (bx, by) = ((*x0 as i32) * k, (*y0 as i32) * k);
                let mut h = 0xcbf29ce484222325u64;
                for yy in (by - 24 * k).max(0)..(by + k).min(v.art.h) {
                    for xx in (bx - 6 * k).max(0)..(bx + 7 * k).min(v.art.w) {
                        for ch in v.art.px[(yy * v.art.w + xx) as usize] {
                            h = (h ^ ch.to_bits() as u64).wrapping_mul(0x100000001b3);
                        }
                    }
                }
                hs.push(h);
            }
        }
        let still: Vec<_> = boxes.iter().filter(|b| b.2.len() == 64 && b.2.iter().all(|h| *h < u64::MAX - 64)).collect();
        assert!(still.len() >= 10, "hd={hd}: {} agents sat still", still.len());
        let mut pats = vec![];
        for (id, p, hs) in &still {
            let ch: Vec<bool> = hs.windows(2).map(|w| w[0] != w[1]).collect();
            let n = ch.iter().filter(|c| **c).count();
            assert!(n >= 6, "hd={hd}: {id} at {p:?} changed in only {n} of 63 frames");
            pats.push((p.1, p.0, ch));
        }
        pats.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for w in pats.windows(2) {
            // (where something round them moves every frame, a fire or a bell, there is no step)
            let busy = |c: &Vec<bool>| c.iter().filter(|x| **x).count() > 56;
            if w[0].0 == w[1].0 && !busy(&w[0].2) && !busy(&w[1].2) {
                assert_ne!(w[0].2, w[1].2, "hd={hd}: neighbours at {:?} and {:?} move in step", (w[0].1, w[0].0), (w[1].1, w[1].0));
            }
        }
    }
}

/// The porch is a queue you can count: its waiters stand in ticket order, the front row left to
/// right (number 1 at its left end), then the back bench; the rest wait by the hatch, left of
/// number 1, and in the house's count. Every count of them in the picture says all of them (the
/// porch's line on its beam and the header), and "+N" says how many past the numbered ones; no
/// one is pressed against the porch's left wall. 1, 5, 9, 12 and 20 waiting, full size and small.
#[test]
fn porch_is_in_ticket_order() {
    for (size, front, seats) in [((200u16, 53u16), 5usize, 9usize), ((120, 38), 3, 5)] {
        for n in [1usize, 5, 9, 12, 20] {
            let mut c = crowd(T0 + 30.0);
            demo::set_waiters(&mut c.s, n, T0 + 30.0);
            let mut v = View::default();
            let mut buf = frame(&c, &mut v, size, (true, true), 30.0);
            for j in 1..3 {
                buf = frame(&c, &mut v, size, (true, true), 30.0 + j as f64 * 0.125);
            }
            let t = 30.25;
            let ids = ticket_ids(&v);
            let n = ids.len();
            let pos: Vec<(f32, f32)> = ids
                .iter()
                .take(n.min(seats))
                .map(|id| v.live.sprite(id, t).map(|p| (p.0, p.1)).unwrap_or_else(|| panic!("{size:?} {n} waiting: {id} of {ids:?} is not in the scene")))
                .collect();
            let xs: Vec<f32> = pos.iter().map(|p| p.0).collect();
            let (fr, bk) = xs.split_at(n.min(front));
            assert!(fr.windows(2).all(|w| w[0] < w[1]) && bk.windows(2).all(|w| w[0] < w[1]), "{size:?} {n} waiting: porch x by ticket {xs:?}");
            if !bk.is_empty() {
                assert!(pos[front].1 < pos[0].1 - 4.0, "{size:?} {n} waiting: the back row is not up on its bench ({pos:?})");
            }
            // (the rest wait in the hall, left of number 1)
            for id in ids.iter().skip(seats) {
                if let Some((x, _, _)) = v.live.sprite(id, t) {
                    assert!(x < xs[0] && x >= 4.0, "{size:?} {n} waiting: {id} in the hall at {x}, number 1 at {}", xs[0]);
                }
            }
            // (the islands' signs count their own project's: together the whole line)
            let signs = &v.sky_out.2.signs;
            let on_sign = |r: &Rect, x: u16, y: u16| (r.x..r.x + r.width).contains(&x) && (r.y + 1..=r.y + r.height).contains(&y);
            let own = |r: &Rect| {
                let s: String = (r.y + 1..=r.y + r.height).flat_map(|y| (r.x..r.x + r.width).map(move |x| (x, y))).map(|at| buf[at].symbol()).collect();
                let w: Vec<&str> = s.split_whitespace().collect();
                let long = w.iter().position(|x| x.starts_with("need")).map(|i| w[i - 1]);
                long.or(w.iter().find_map(|x| x.strip_prefix('●'))).map_or(0, |x| x.parse::<usize>().unwrap_or(99))
            };
            let each: Vec<usize> = signs.iter().map(|s| own(&s.0)).collect();
            assert!(v.sky_out.2.more > 0 || each.iter().sum::<usize>() == n, "{size:?} {n} waiting: the signs say {each:?}");
            let cell = |x: u16, y: u16| if signs.iter().any(|s| on_sign(&s.0, x, y)) { " " } else { buf[(x, y)].symbol() };
            let text: String = (0..buf.area.height).map(|y| (0..buf.area.width).map(|x| cell(x, y)).collect::<String>() + "\n").collect();
            let text = text.replace("needs you", "need you");
            let counts: Vec<&str> = text.match_indices("need you").map(|(i, _)| text[..i].trim_end().rsplit([' ', '●']).next().unwrap_or("")).collect();
            assert!(!counts.is_empty() && counts.iter().all(|c| *c == n.to_string()), "{size:?} {n} waiting: the counts say {counts:?}");
            if n > seats {
                let more = format!("+{}", n - seats);
                assert!(text.contains(&more), "{size:?} {n} waiting: no {more} in the picture");
            }
        }
    }
}

/// No prop covers a face: for every agent at rest in the picture, over a minute of loops, its
/// face (its eyes' middle, 4 std px either side, from a px over the eyes to 4 under) is the same,
/// to 90% of its px, with the props and glows drawn and without. HD and standard, both layouts,
/// people waiting.
#[test]
fn no_prop_covers_a_face() {
    let mut c = crowd(T0 + 30.0);
    demo::set_waiters(&mut c.s, 9, T0 + 30.0);
    for size in [(200u16, 53u16), (120, 38)] {
        for hd in [true, false] {
            let mut v = View { keep: true, ..View::default() };
            for j in 0..3 {
                frame(&c, &mut v, size, (true, hd), 30.0 + j as f64 * 0.125);
            }
            let k = if hd { 2 } else { 1 };
            for j in 0..40 {
                let t = 30.5 + j as f64 * 1.37;
                crate::ui::lab::rw::faces_drawn();
                frame(&c, &mut v, size, (true, hd), t);
                let faces = crate::ui::lab::rw::faces_drawn();
                let full = v.live.cv.px.clone();
                crate::ui::lab::rw::bare_agents(true);
                frame(&c, &mut v, size, (true, hd), t);
                crate::ui::lab::rw::bare_agents(false);
                let (w, h, bare) = (v.live.cv.w, v.live.cv.h, &v.live.cv.px);
                for &(ex, ey) in &faces {
                    let (mut same, mut all) = (0, 0);
                    for py in ey - k..ey + 4 * k {
                        for px in ex - 4 * k..ex + 4 * k {
                            if px < 0 || py < 0 || px >= w || py >= h {
                                continue;
                            }
                            let o = (py * w + px) as usize;
                            all += 1;
                            if full[o] == bare[o] {
                                same += 1;
                            }
                        }
                    }
                    if !(all == 0 || same * 10 >= all * 9)
                        && let Ok(dir) = std::env::var("WORKS_OUT")
                    {
                        // (the two crops side by side, 8× up, to look at)
                        let (cw, ch) = (24 * k, 20 * k);
                        let mut rgb = vec![];
                        for y in 0..ch * 8 {
                            for half in [&full, bare] {
                                for x in 0..cw * 8 {
                                    let (px, py) = (ex - cw / 2 + x / 8, ey - ch / 2 + y / 8);
                                    let c = if px < 0 || py < 0 || px >= w || py >= h { [0.0; 3] } else { half[(py * w + px) as usize] };
                                    rgb.extend(c.map(|v| v.clamp(0.0, 255.0) as u8));
                                }
                            }
                        }
                        crate::render::write_png(&format!("{dir}/face.png"), (cw * 16) as usize, (ch * 8) as usize, &rgb).unwrap();
                    }
                    assert!(
                        all == 0 || same * 10 >= all * 9,
                        "{size:?} hd={hd} t={t:.2}: the face at ({}, {}) std px: a prop covers {} of {all} px",
                        ex / k,
                        ey / k,
                        all - same
                    );
                }
            }
        }
    }
}

/// Night is another picture, not a dimmer day: every tier's rooms are much darker at night than
/// by day, and what light there is gathers in the pools under the lamps (a few bright px, the
/// rest in shadow); dusk is rose. HD and standard.
#[test]
fn night_is_another_picture() {
    let mut c = crowd(T0 + 30.0);
    demo::set_waiters(&mut c.s, 3, T0 + 30.0);
    let luma = |p: [f32; 3]| 0.3 * p[0] + 0.59 * p[1] + 0.11 * p[2];
    for hd in [true, false] {
        let k = if hd { 2 } else { 1 };
        let shot = |hour: f64| {
            let pal = Palette { truecolor: true, light: false };
            let area = Rect { x: 0, y: 0, width: 128, height: 72 };
            let mut v = View { keep: true, ..View::default() };
            for j in 0..2 {
                let t = 30.0 + j as f64 * 0.125;
                let mut buf = Buffer::empty(area);
                let mut inp = inputs(&c, T0 + t, (true, hd), t);
                inp.hour = hour;
                let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
                draw(&mut p, &inp, &mut v);
            }
            let rooms = v.live.rooms();
            let cv = &v.live.cv;
            let mut tiers: Vec<Vec<[f32; 3]>> = vec![vec![]; 3];
            for (ti, _, (x0, y0, x1, y1)) in rooms {
                for y in y0 * k..y1 * k {
                    for x in x0 * k..x1 * k {
                        tiers[ti].push(cv.px[(y * cv.w + x) as usize]);
                    }
                }
            }
            tiers
        };
        let (day, dusk, night) = (shot(13.0), shot(18.5), shot(23.0));
        for ti in 0..3 {
            let mean = |v: &Vec<[f32; 3]>| v.iter().map(|p| luma(*p)).sum::<f32>() / v.len().max(1) as f32;
            let (d, n) = (mean(&day[ti]), mean(&night[ti]));
            eprintln!("hd={hd} tier {ti}: day {d:.1} night {n:.1}");
            assert!(n < d * 0.75, "hd={hd} tier {ti}: night {n:.1} is day {d:.1} dimmed, no more");
            // (at night the pools are the key: the brightest tenth well over the middle)
            let mut l: Vec<f32> = night[ti].iter().map(|p| luma(*p)).collect();
            l.sort_by(f32::total_cmp);
            let (mid, top) = (l[l.len() / 2], l[l.len() * 9 / 10]);
            assert!(top > mid * 1.8, "hd={hd} tier {ti}: at night the top tenth {top:.1}, the middle {mid:.1}: no pools");
            // (dusk: redder than day and than night, over the rooms)
            let red = |v: &Vec<[f32; 3]>| v.iter().map(|p| p[0] - p[2]).sum::<f32>() / v.len().max(1) as f32;
            assert!(red(&dusk[ti]) > red(&night[ti]), "hd={hd} tier {ti}: dusk is not rose");
        }
    }
}

/// The engine runs on the machine, not on who is there: its flywheel turns, the boiler whistles,
/// so the room moves over two seconds whoever is in it (counted where no agent stands: from its
/// last stoker's back to its wall). HD, at 200x53.
#[test]
fn the_engine_runs_on_its_own() {
    let c = crowd(T0 + 30.0);
    let mut v = View { keep: true, ..View::default() };
    let mut frames = vec![];
    for j in 0..8 {
        frame(&c, &mut v, (200, 53), (true, true), 30.0 + j as f64 * 0.25);
        frames.push(v.live.cv.px.clone());
    }
    let (_, _, (x0, y0, x1, y1)) = v.live.rooms().into_iter().find(|r| r.1 == "engine").expect("an engine room");
    let (k, w) = (2, v.live.cv.w);
    let mut moved = 0;
    for y in y0 * k..y1 * k {
        for x in (x1 - 26).max(x0) * k..x1 * k {
            let o = (y * w + x) as usize;
            if frames.windows(2).any(|f| f[0][o] != f[1][o]) {
                moved += 1;
            }
        }
    }
    assert!(moved >= 150, "the engine's machine moved {moved} px over 2 s");
}

/// Resizing the window carries everyone with their rooms: nobody jumps to another seat.
#[test]
fn a_resize_moves_nobody_to_another_seat() {
    let c = crowd(T0 + 30.0);
    let mut v = View::default();
    for j in 0..3 {
        frame(&c, &mut v, (200, 53), (true, true), 30.0 + j as f64 * 0.125);
    }
    let before: Vec<(String, f32)> = v.cabinet.clone().into_iter().filter_map(|id| v.live.sprite(&id, 30.25).map(|p| (id, p.0))).collect();
    for size in [(200u16, 56u16), (240, 66), (200, 53)] {
        frame(&c, &mut v, size, (true, true), 30.375);
        for (id, x0) in &before {
            // (the rooms keep their x at the same layout; the crust moves them only down)
            if let Some((x, _, _)) = v.live.sprite(id, 30.375)
                && size.0 == 200
            {
                assert!((x - x0).abs() < 0.01, "{size:?}: {id} moved from x {x0} to {x}");
            }
        }
    }
}

/// Full colour for everyone: one at work is as colourful as the same one asleep or waiting
/// (nobody is greyed for not needing you).
#[test]
fn every_agent_keeps_its_full_colour() {
    let c = crowd(T0 + 30.0);
    for hd in [true, false] {
        // the bodies: where the picture differs from the one without them
        let shot = |unseen: bool| {
            crate::ui::lab::rw::bare_agents(true);
            crate::ui::lab::rw::unseen_agents(unseen);
            let (_, v) = run_case(&c, (200, 53), (true, hd), "", 30.0);
            crate::ui::lab::rw::unseen_agents(false);
            crate::ui::lab::rw::bare_agents(false);
            v
        };
        let (with, without) = (shot(false), shot(true));
        let sat = |p: [f32; 3]| {
            let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
            if mx < 60.0 { 0.0 } else { (mx - mn) / mx }
        };
        let body: Vec<f32> = with.art.px.iter().zip(&without.art.px).filter(|(a, b)| a != b).map(|(a, _)| sat(*a)).collect();
        assert!(!body.is_empty(), "no agents drawn");
        let mean = body.iter().sum::<f32>() / body.len() as f32;
        eprintln!("hd={hd}: mean body saturation {mean:.3} over {} px", body.len());
        assert!(mean >= FULL_COLOUR, "hd={hd}: the agents are washed out: mean saturation {mean:.3}");
    }
}
/// (with everyone but the waiters greyed it was 0.28 in HD, 0.25 in standard; in full colour 0.38 and 0.34)
const FULL_COLOUR: f32 = 0.31;

/// saturated warm (amber, gold, orange): hue 28°–52°, saturation ≥ 0.55, value ≥ 0.5
fn warm_px(p: [f32; 3]) -> bool {
    let (r, g, b) = (p[0] / 255.0, p[1] / 255.0, p[2] / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    if mx < 0.5 || mx <= 0.0 || (mx - mn) / mx < 0.55 {
        return false;
    }
    let d = mx - mn;
    let h = if mx == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (28.0..=52.0).contains(&h)
}

/// The warm budget over the whole picture: with no one waiting, at levels 0 and 3, by day and
/// by night, standard and HD, nothing in the rooms or in anyone's hands is saturated amber or
/// gold (a few edge px of blending at most). The agents' bodies are left out: they wear their
/// own full colours wherever they are.
#[test]
fn warm_is_for_waiting_over_the_whole_scene() {
    let mut c = crowd(T0 + 30.0);
    demo::set_waiters(&mut c.s, 0, T0 + 30.0);
    for hd in [true, false] {
        for heat in [0.0f32, 3.0] {
            for hour in [13.0, 23.0] {
                let pal = Palette { truecolor: true, light: false };
                let area = Rect { x: 0, y: 0, width: 200, height: 53 };
                let mut v = View::default();
                for j in 0..2 {
                    let t = 30.0 + j as f64 * 0.125;
                    let mut buf = Buffer::empty(area);
                    let mut inp = inputs(&c, T0 + t, (true, hd), t);
                    inp.mach = super::demo_mach(t, heat);
                    inp.hour = hour;
                    let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
                    crate::ui::lab::rw::unseen_agents(true);
                    draw(&mut p, &inp, &mut v);
                    crate::ui::lab::rw::unseen_agents(false);
                }
                let hot: Vec<(i32, i32)> =
                    v.art.px.iter().enumerate().filter(|(_, p)| warm_px(**p)).map(|(i, _)| (i as i32 % v.art.w, i as i32 / v.art.w)).collect();
                let (x0, x1) = hot.iter().fold((i32::MAX, i32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
                let (y0, y1) = hot.iter().fold((i32::MAX, i32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
                eprintln!("hd={hd} heat={heat} hour={hour}: {} warm px in x {x0}..{x1} y {y0}..{y1}", hot.len());
                let mut cols: Vec<((i32, i32), [u8; 3])> = vec![];
                for &(x, y) in &hot {
                    let p = v.art.px[(y * v.art.w + x) as usize];
                    let c = [p[0] as u8, p[1] as u8, p[2] as u8];
                    if !cols.iter().any(|q| q.1 == c) && cols.len() < 12 {
                        cols.push(((x, y), c));
                    }
                }
                assert!(hot.len() <= 20, "hd={hd} heat={heat} hour={hour}: {} warm px, e.g. {cols:?}", hot.len());
            }
        }
    }
}

/// The first `n` of the crowd, all asleep for a while.
fn nappers(n: usize, now: f64) -> Crowd {
    let mut c = crowd(now);
    c.s.truncate(n);
    for x in &mut c.s {
        (x.state, x.last_ts, x.rate) = (crate::tokens::AgentState::Idle, now - 1500.0, 0.0);
        (x.state_since, x.log_ts) = (x.last_ts, x.last_ts);
    }
    c
}

/// Picked in its bunk, upper berth or lower, a sleeper has the brackets round itself, its click
/// box over itself, and its name clear of its face; the one in the other berth has none of them.
#[test]
fn the_brackets_go_round_a_sleeper_in_either_berth() {
    let (mut high, mut low) = (0, 0);
    for size in [(200u16, 53u16), (128, 72), (240, 66)] {
        for hd in [true, false] {
            let k = if hd { 2 } else { 1 };
            for n in [2usize, 6] {
                let c = nappers(n, T0 + 30.0);
                let mut v = View::default();
                frame(&c, &mut v, size, (true, hd), 30.0);
                for id in v.cabinet.clone() {
                    let at = format!("{size:?} hd={hd}, {id} of {n}");
                    v.sel = Some(id.clone());
                    crate::ui::lab::rw::sleepers_drawn();
                    frame(&c, &mut v, size, (true, hd), 30.0);
                    // (std px: the eyes drawn, and whose they are: by their bunk, then their berth)
                    let mut eyes = crate::ui::lab::rw::sleepers_drawn();
                    eyes.iter_mut().for_each(|e| *e = (e.0 / k, e.1 / k));
                    let (x, y, _) = v.live.sprite(&id, 30.0).unwrap();
                    let up = v.live.berth_up(&id, 30.0).unwrap_or_else(|| panic!("{at}: not in a bunk"));
                    *(if up { &mut high } else { &mut low }) += 1;
                    let mine = |e: &(i32, i32)| (e.0 - x as i32).abs() <= 8 && (y as i32 - e.1 > 13) == up;
                    let &(ex, ey) = eyes.iter().find(|e| mine(e)).unwrap_or_else(|| panic!("{at}: no face"));
                    // the brackets: what is in their colour, but for the name's plate and its stem
                    let pic = v.art_at.unwrap();
                    let tag = v.hits.iter().find(|h| h.1 == id && h.0.height == 1 && (h.0.y - pic.y) as i32 * 4 > v.live.crust_y()).map(|h| h.0);
                    let tag = tag.unwrap_or_else(|| panic!("{at}: no name"));
                    let (tx0, ty0) = ((tag.x - pic.x) as i32 * 2, (tag.y - pic.y) as i32 * 4);
                    let (tx1, ty1) = (tx0 + tag.width as i32 * 2, ty0 + 4);
                    let (mut x0, mut x1, mut y1) = (i32::MAX, 0, 0);
                    for py in v.live.crust_y() * k..v.art.h {
                        for px in 0..v.art.w {
                            let (qx, qy) = (px / k, py / k);
                            let plate = qy >= ty0 && qy < ty1 && qx >= tx0 - 1 && qx <= tx1;
                            if !plate && v.art.px[(py * v.art.w + px) as usize] == draw::LINE {
                                (x0, x1, y1) = (x0.min(qx), x1.max(qx), y1.max(qy));
                            }
                        }
                    }
                    assert!(x0 <= ex - 3 && x1 >= ex + 9 && x1 - x0 <= 24, "{at}: its eyes at {ex}, the brackets from {x0} to {x1}");
                    assert!((4..=8).contains(&(y1 - ey)), "{at}: its eyes at {ey}, the brackets' foot at {y1}");
                    // its name is off its face
                    assert!(tx1 < ex - 4 || tx0 > ex + 4 || ty1 <= ey - 2 || ty0 > ey + 3, "{at}: its name is on its face");
                    // a click on a face picks whose it is
                    let cell = |e: &(i32, i32)| (pic.x + e.0 as u16 / 2, pic.y + e.1 as u16 / 4);
                    for e in &eyes {
                        v.sel = None;
                        let (cx, cy) = cell(e);
                        assert!(click(&mut v, cx, cy), "{at}: nobody at {e:?}");
                        assert_eq!(v.sel.as_ref() == Some(&id), mine(e), "{at}: a click on the face at {e:?}");
                    }
                }
            }
        }
    }
    assert!(high >= 10 && low >= 10, "{high} in upper berths, {low} in lower ones");
}

/// Sleepers in both berths, each picked in turn, to look at (ignored): `WORKS_OUT=dir cargo test
/// --release works_dorm_sheet -- --ignored` writes `dorm-{hd,sd}-{i}.mvg`.
#[test]
#[ignore]
fn works_dorm_sheet() {
    let Ok(dir) = std::env::var("WORKS_OUT") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let font = std::env::var("ROOTOP_FONT").unwrap_or("/System/Library/Fonts/Menlo.ttc".into());
    let n: usize = std::env::var("WORKS_NAPS").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
    let mut c = nappers(n, T0 + 30.0);
    // (the last one has no title)
    let x = c.s.last_mut().unwrap();
    (x.agent, x.peek) = ("codex".into(), None);
    for hd in [true, false] {
        let mut v = View::default();
        frame(&c, &mut v, (200, 53), (true, hd), 30.0);
        for (i, id) in v.cabinet.clone().into_iter().enumerate() {
            v.sel = Some(id);
            let buf = frame(&c, &mut v, (200, 53), (true, hd), 30.0);
            let imgs: Vec<(&Canvas, Rect)> = v.art_at.map(|r| (&v.art, r)).into_iter().collect();
            crate::render::buffer_mvg(&format!("{dir}/dorm-{}-{i}.mvg", if hd { "hd" } else { "sd" }), &buf, &imgs, &font).unwrap();
        }
    }
}

/// The crowd with `n` of them at rest, and the view's scene number `k` set on.
fn at_rest(n: usize, t0: f64) -> Crowd {
    let mut c = crowd(T0 + t0);
    demo::set_idle(&mut c.s, n, T0 + t0);
    c
}

/// Runs the scene until a duet is `into` seconds in (or fails), and returns the time.
fn until_duet(c: &Crowd, v: &mut View, look: (bool, bool), t0: f64, into: f64) -> (f64, [String; 2]) {
    for j in 0..60 {
        let t = t0 + j as f64 * 0.4;
        frame(c, v, (120, 38), look, t);
        if let Some(d) = v.live.duets(t).first().cloned() {
            frame(c, v, (120, 38), look, d.2 + into);
            return (d.2 + into, d.0);
        }
    }
    panic!("no scene in 20 s");
}

/// Idle neighbours have short scenes together: one at a time in a room, each a few seconds, with
/// a rest between, all five of them sooner or later, and the same ones whatever order the
/// sessions come in and however often the data is read again.
#[test]
fn idle_neighbours_play_one_pair_at_a_time() {
    let run = |shuffle: bool, dt: f64| {
        let mut c = at_rest(8, 30.0);
        let mut v = View::default();
        let mut seen: Vec<([String; 2], &'static str, f64)> = vec![];
        let mut quiet = 0;
        for j in 0..(90.0 / dt) as usize {
            let t = 30.0 + j as f64 * dt;
            if shuffle {
                c.s.rotate_left(1);
            }
            frame(&c, &mut v, (128, 72), (true, false), t);
            let d = v.live.duets(t);
            assert!(d.len() <= 1, "one room of them: one scene at a time");
            quiet += d.is_empty() as usize;
            for (who, k, t0, _, _) in d {
                if seen.last().is_none_or(|s| s.2 != t0) {
                    assert!(seen.last().is_none_or(|s| s.1 != k || s.0 != who), "a pair does not repeat itself");
                    seen.push((who, k, t0));
                }
            }
        }
        assert!(seen.len() >= 5, "{seen:?}");
        assert!(quiet as f64 * dt > 20.0, "they rest between scenes");
        seen.into_iter().map(|s| (s.0, s.1)).collect::<Vec<_>>()
    };
    let a = run(false, 0.1);
    assert_eq!(a, run(true, 0.1));
    let kinds: std::collections::HashSet<_> = a.iter().map(|s| s.1).collect();
    assert!(kinds.len() >= 3, "{kinds:?}");
}

/// Only the idle are in a scene: never anyone who works, waits, naps or is in trouble.
#[test]
fn only_the_idle_are_in_a_scene() {
    let mut v = View::default();
    for j in 0..900 {
        let t = 30.0 + j as f64 * 0.1;
        let c = crowd(T0 + t);
        frame(&c, &mut v, (128, 72), (true, false), t);
        for (who, _, _, over, _) in v.live.duets(t) {
            for id in who.iter().filter(|_| !over) {
                let s = c.s.iter().find(|s| s.id == *id).unwrap();
                assert_eq!(s.state, crate::tokens::AgentState::Idle, "{id} at {t}");
            }
        }
    }
}

/// A scene can be cut short at any moment, by either of the two, for any reason: the one called
/// away shows its new state in that very frame, nobody jumps, whoever stays goes back to its own
/// pastime, and within half a second nothing of the scene is left.
#[test]
fn a_scene_can_be_left_at_any_moment() {
    use crate::tokens::AgentState;
    use crate::tokens::state::Activity;
    for kind in 0..5 {
        crate::ui::lab::rw::only_duet(Some(kind));
        for (n, into) in [0.05, 0.3, 0.9, 1.6, 2.3, 3.1, 4.0, 4.9, 5.7, 6.6, 7.5, 8.2].into_iter().enumerate() {
            for me in 0..2 {
                let mut c = at_rest(8, 30.0);
                let mut v = View::default();
                let look = (true, n % 2 == 1);
                let (t0, who) = until_duet(&c, &mut v, look, 30.0, into);
                let what = format!("scene {kind}, {into} s in, number {me} leaves");
                // called away: it asks, gets work, or is gone
                let i = c.s.iter().position(|s| s.id == who[me]).unwrap();
                let why = (n + me + kind) % 3;
                match why {
                    0 => (c.s[i].state, c.s[i].state_since) = (AgentState::Waiting, T0 + t0),
                    1 => (c.s[i].state, c.s[i].activity, c.s[i].last_ts, c.s[i].log_ts) = (AgentState::Working, Activity::Writing, T0 + t0, T0 + t0),
                    _ => {
                        c.s.remove(i);
                    }
                }
                let mut last: Vec<_> = who.iter().map(|id| v.live.drawn_at(id)).collect();
                let mut level = v.live.duets(t0)[0].4;
                let seat = v.live.sprite(&who[1 - me], t0).unwrap();
                for j in 1..26 {
                    let t = t0 + j as f64 * 0.04;
                    frame(&c, &mut v, (120, 38), look, t);
                    let d = v.live.duets(t).into_iter().find(|d| d.0 == who);
                    if j == 1 {
                        assert!(d.as_ref().is_none_or(|d| d.3), "{what}: over at once");
                        if why < 2 {
                            assert_eq!(v.live.doing(&who[me], t), Some(if why == 0 { "wait" } else { "work" }), "{what}: no delay");
                        }
                    }
                    let now = d.as_ref().map_or(0.0, |d| d.4);
                    assert!(now <= level + if j == 1 { 0.14 } else { 1e-3 } && level - now < 0.25, "{what}: it goes evenly, {level} to {now}");
                    level = now;
                    for (z, id) in who.iter().enumerate() {
                        let p = v.live.drawn_at(id);
                        if let (Some(a), Some(b)) = (last[z], p) {
                            // (a walk is at most 2 px a frame at this pace)
                            assert!((a.0 - b.0).abs() <= 2.6 && (a.1 - b.1).abs() <= 2.6, "{what}: {id} jumps from {a:?} to {b:?} at +{:.2}", t - t0);
                        }
                        last[z] = p;
                    }
                    if j >= 12 {
                        assert!(d.is_none(), "{what}: nothing of it is left");
                    }
                }
                // (the one left stays in its seat)
                assert_eq!(v.live.sprite(&who[1 - me], t0 + 1.0).map(|s| (s.0, s.1)), Some((seat.0, seat.1)), "{what}");
            }
        }
    }
    crate::ui::lab::rw::only_duet(None);
}

/// What they handle in a scene covers neither of their faces.
#[test]
fn a_scene_covers_no_face() {
    for kind in 0..5 {
        crate::ui::lab::rw::only_duet(Some(kind));
        for hd in [true, false] {
            let c = at_rest(8, 30.0);
            let mut v = View { keep: true, ..View::default() };
            let (t0, who) = until_duet(&c, &mut v, (true, hd), 30.0, 0.5);
            let seats: Vec<f32> = who.iter().map(|id| v.live.sprite(id, t0).unwrap().0).collect();
            let k = if hd { 2 } else { 1 };
            for j in 0..80 {
                let t = t0 + j as f64 * 0.1;
                crate::ui::lab::rw::faces_drawn();
                frame(&c, &mut v, (120, 38), (true, hd), t);
                let faces = crate::ui::lab::rw::faces_drawn();
                let full = v.live.cv.px.clone();
                crate::ui::lab::rw::bare_agents(true);
                frame(&c, &mut v, (120, 38), (true, hd), t);
                crate::ui::lab::rw::bare_agents(false);
                let w = v.live.cv.w;
                for &(ex, ey) in faces.iter().filter(|f| seats.iter().any(|x| (f.0 as f32 / k as f32 - x).abs() < 4.0)) {
                    let at = |p: &[[f32; 3]]| {
                        (ey - k..ey + 4 * k)
                            .flat_map(|y| (ex - 4 * k..ex + 4 * k).map(move |x| (y, x)))
                            .map(|(y, x)| p[(y * w + x) as usize])
                            .collect::<Vec<_>>()
                    };
                    let (a, b) = (at(&full), at(&v.live.cv.px));
                    let off = a.iter().zip(&b).filter(|(a, b)| (0..3).any(|i| (a[i] - b[i]).abs() > 24.0)).count();
                    // (a ring on the water may touch a chin)
                    let most = a.len() * 3 / 20;
                    assert!(off <= most, "scene {kind} hd={hd} {:.1} s in: {off} of {} px of the face at ({}, {})", t - t0 + 0.5, a.len(), ex / k, ey / k);
                }
            }
        }
    }
    crate::ui::lab::rw::only_duet(None);
}

/// The still's day: every hour's tokens as the page has them, whose they were from the sessions'
/// timelines, and nothing of a day that is over.
#[test]
fn the_still_shows_the_day_by_hour_and_project() {
    let now = T0 + 30.0;
    let c = crowd(now);
    let day = |now: f64| {
        let inp = inputs(&c, now, (true, true), 30.0);
        let b = board::build(&inp.feed, &mut board::Order::default());
        super::live_day(&b, &inp.feed, inp.hour)
    };
    let d = day(now);
    let h = d.now as usize;
    assert!(d.hours[..=h].iter().all(|v| (0.0..=1.0).contains(v)) && d.hours.iter().any(|v| *v > 0.0));
    assert!(d.hours[h + 1..].iter().all(|v| *v == 0.0), "nothing in the hours to come");
    assert_eq!(d.who.len(), 4, "every project of the crowd");
    assert!(d.who.windows(2).all(|w| w[0].all >= w[1].all), "the biggest first");
    assert!((d.who.iter().map(|w| w.all).sum::<f32>() - 1.0).abs() < 0.02, "they make up the whole day");
    for i in (0..24).filter(|&i| d.hours[i] > 0.05) {
        let s: f32 = d.who.iter().map(|w| w.part[i]).sum();
        assert!((s - 1.0).abs() < 0.02, "hour {i}: {s}");
    }
    let next = day(now + 86_400.0);
    assert!(next.hours.iter().all(|v| *v == 0.0) && next.who.is_empty(), "the page is yesterday's until it is built again");
}

/// However many cores the machine has, each has its kiln or, where they no longer fit, a share of
/// one that is broad enough to read; none stands in the GPU's niche.
#[test]
fn every_core_has_a_kiln() {
    for (w, h) in [(120u16, 38u16), (128, 72), (160, 50), (200, 53), (240, 66)] {
        let z = super::scene_size(w, h, None).unwrap();
        for (p, e) in [(1, 0), (2, 0), (4, 4), (8, 4), (12, 4), (16, 8), (8, 0), (8, 16), (24, 8), (64, 0), (96, 32), (128, 0), (384, 0)] {
            let (of, clear, slim) = z.kilns(p, e);
            let at = format!("{w}x{h}, {p}P {e}E: {of:?}");
            assert_eq!(of.iter().sum::<usize>(), p + e, "{at}");
            assert_eq!(clear, of.len(), "{at}");
            assert!(of.iter().all(|&n| n >= 1) && (of.iter().all(|&n| n == 1) || slim >= 4), "{at}, {slim} px");
            assert!(p + e > 24 || of.len() == p + e, "one each: {at}");
        }
    }
}

/// What a frame says, row by row.
fn rows_of(buf: &Buffer) -> Vec<String> {
    (0..buf.area.height).map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect()).collect()
}

/// The three ways the view is drawn: the scene, the board on cells, text.
const LOOKS: [((u16, u16), (bool, bool)); 3] = [((128, 72), (true, true)), ((200, 53), (false, false)), ((100, 30), (false, false))];

/// `n` goes down the tickets and round again, also from someone who isn't waiting, and keeps to the
/// project in focus.
#[test]
fn n_goes_to_the_next_who_needs_you() {
    let mut c = crowd(T0 + 30.0);
    demo::set_waiters(&mut c.s, 4, T0 + 30.0);
    for (size, look) in LOOKS {
        let mut v = View::default();
        frame(&c, &mut v, size, look, 30.0);
        let tk = ticket_ids(&v);
        assert_eq!(tk.len(), 4);
        for k in 0..6 {
            assert_eq!(key(&mut v, KeyCode::Char('n')), Key::Done);
            assert_eq!(v.sel.as_ref(), Some(&tk[k % 4]), "press {k}");
        }
        v.sel = v.cabinet.iter().find(|id| !tk.contains(id)).cloned();
        key(&mut v, KeyCode::Char('n'));
        assert_eq!(v.sel.as_ref(), Some(&tk[0]), "from anyone else: the first");
        let home = v.who[&tk[1]].1.clone();
        v.focus_on(Some(home.clone()));
        let mut seen = std::collections::HashSet::new();
        for _ in 0..4 {
            key(&mut v, KeyCode::Char('n'));
            seen.insert(v.who[v.sel.as_ref().unwrap()].1.clone());
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), [home]);
    }
    // nobody waits: it says so
    demo::set_waiters(&mut c.s, 0, T0 + 30.0);
    let mut v = View::default();
    frame(&c, &mut v, (128, 72), (true, true), 30.0);
    assert!(matches!(key(&mut v, KeyCode::Char('n')), Key::Flash(_)) && v.sel.is_none());
}

/// `y` hands the app the picked one's command, and the card says "copied" for a moment.
#[test]
fn y_copies_the_resume_command_and_says_so() {
    let c = crowd(T0 + 30.0);
    for (size, look) in LOOKS {
        let mut v = View::default();
        frame(&c, &mut v, size, look, 30.0);
        assert!(matches!(key(&mut v, KeyCode::Char('y')), Key::Flash(_)), "nobody picked");
        for s in &c.s {
            v.sel = Some(s.id.clone());
            let want = match s.agent.as_str() {
                "codex" => format!("codex resume {}", s.id),
                a => format!("{a} --resume {}", s.id),
            };
            assert!(matches!(key(&mut v, KeyCode::Char('y')), Key::Copy(cmd, _) if cmd == want), "{want}");
        }
        let says = |v: &mut View, t: f64| rows_of(&frame(&c, v, size, look, t)).iter().any(|r| r.contains("y copied"));
        assert!(says(&mut v, 30.1), "{size:?}");
        assert!(!says(&mut v, 30.0 + COPIED + 0.1), "{size:?}: not for ever");
    }
    // an agent with no such command
    let mut c = crowd(T0 + 30.0);
    c.s[0].agent = "chatgpt".into();
    let mut v = View { sel: Some(c.s[0].id.clone()), ..Default::default() };
    let buf = frame(&c, &mut v, (128, 72), (true, true), 30.0);
    assert!(!rows_of(&buf).iter().any(|r| r.contains("copy resume")), "not offered where there is none");
    assert!(matches!(key(&mut v, KeyCode::Char('y')), Key::Flash(_)));
}

/// `f` brings each project into focus in turn, then none; its own come first in the list; Esc, its
/// name in the top line and the project leaving let go of it.
#[test]
fn f_brings_one_project_after_another_into_focus() {
    let mut c = crowd(T0 + 30.0);
    let (size, look) = ((200, 53), (true, true));
    let mut v = View::default();
    frame(&c, &mut v, size, look, 30.0);
    let all = v.projects.clone();
    assert_eq!(all.len(), 4);
    for p in &all {
        key(&mut v, KeyCode::Char('f'));
        assert_eq!(v.in_focus(), Some(p.as_str()));
        frame(&c, &mut v, size, look, 30.0);
        let own = c.s.iter().filter(|s| &s.project == p).count();
        assert!(v.cabinet[..own].iter().all(|id| &v.who[id].1 == p), "{p}'s own come first");
        assert_eq!(v.cabinet.len(), c.s.len(), "and nobody is hidden");
    }
    key(&mut v, KeyCode::Char('f'));
    assert_eq!(v.in_focus(), None);
    key(&mut v, KeyCode::Char('f'));
    assert_eq!(key(&mut v, KeyCode::Esc), Key::Done);
    assert_eq!(v.in_focus(), None);
    // a click on its name, and another
    let (r, p) = v.chips[2].clone();
    assert!(click(&mut v, r.x + 2, r.y) && v.in_focus() == Some(p.as_str()));
    assert!(click(&mut v, r.x + 2, r.y) && v.in_focus().is_none());
    // everyone on it leaves
    v.focus_on(Some(all[0].clone()));
    c.s.retain(|s| s.project != all[0]);
    frame(&c, &mut v, size, look, 31.0);
    assert_eq!(v.in_focus(), None);
}

/// Back after a while, in each look: the note is there, over no room, gives way to a card only
/// where there is no place for both, and Esc closes it before anything else.
#[test]
fn the_note_shows_when_you_are_back() {
    let mut c = crowd(T0 + 30.0);
    demo::set_waiters(&mut c.s, 4, T0 + 30.0);
    for (size, look) in LOOKS.into_iter().chain([((120, 38), (true, false))]) {
        let mut v = View::default();
        frame(&c, &mut v, size, look, 30.0);
        script(&mut v, "A");
        let says = |v: &mut View| rows_of(&frame(&c, v, size, look, 30.2)).iter().position(|r| r.contains("away") && r.contains("42m"));
        let row = says(&mut v).unwrap_or_else(|| panic!("{size:?}: no note")) as i32;
        if look.0 {
            assert!(row < super::scene_size(size.0, size.1, None).unwrap().rooms_rows().0);
        }
        v.sel = v.tickets.first().cloned();
        assert_eq!(says(&mut v).is_some(), size != (120, 38), "{size:?}: beside the card");
        v.sel = None;
        assert!(says(&mut v).is_some());
        assert_eq!(key(&mut v, KeyCode::Esc), Key::Done);
        assert!(says(&mut v).is_none());
    }
}

/// The list's rows say who, what is asked and for how long, whole numbers first; nothing runs into
/// anything else at either width.
#[test]
fn a_row_says_what_is_asked() {
    let mut c = crowd(T0 + 30.0);
    demo::set_waiters(&mut c.s, 3, T0 + 30.0);
    for size in [(128u16, 72u16), (120, 38), (240, 66)] {
        let mut v = View::default();
        let buf = frame(&c, &mut v, size, (true, true), 30.0);
        let b = board::build(&Feed { sessions: &c.s, page: &c.p, projects: &c.m, total: &c.t, now: T0 + 30.0 }, &mut v.order);
        for (k, &i) in b.tickets.iter().enumerate() {
            let (r, _) = v.hits.iter().rev().find(|h| h.1 == b.agents[i].id && h.0.width >= 40).expect("its row").clone();
            let row: String = (r.x..r.x + r.width).map(|x| buf[(x, r.y)].symbol().to_string()).collect();
            let a = &b.agents[i];
            assert!(row.contains(&format!("{} {}", k + 1, &draw::terse(&a.name)[..8])), "{row}");
            assert!(row.contains(&format!(" {}", board::age(a.wait_age(T0 + 30.0)))), "{row}");
            let ask = board::now_at(a);
            assert!(row.contains(&ask.trim_start_matches("run ")[..6]), "{ask}: {row}");
        }
    }
}

#[test]
fn a_long_ask_wraps_at_words() {
    let w = |s: &str, n, most| draw::wrap(s, n, most);
    assert_eq!(w("run cargo test --workspace", 40, 2), ["run cargo test --workspace"]);
    assert_eq!(w("run cargo test --workspace", 16, 2), ["run cargo test", "--workspace"]);
    assert_eq!(w("run cargo test --workspace and then some", 16, 2), ["run cargo test", "--workspace and…"]);
    assert_eq!(w("abcdefghijklmnop", 6, 3), ["abcdef", "ghijkl", "mnop"]);
    assert!(w("", 10, 2).is_empty());
}

/// The top line keeps its first answer at any width and never runs into itself.
#[test]
fn the_top_line_fits_any_width() {
    let mut c = crowd(T0 + 30.0);
    for (p, n) in [("web-app", 12), ("demo-lab", 23)] {
        c.m.get_mut(p).unwrap().done = n;
    }
    for w in (40..=260).step_by(7) {
        let mut v = View::default();
        let buf = frame(&c, &mut v, (w, 53), (false, false), 30.0);
        let top = rows_of(&buf)[0].clone();
        assert!(top.contains("need you"), "{w}: {top}");
        assert!(w < 110 || top.contains("35 done"), "{w}: {top}");
        assert!(w < 220 || ["demo-lab", "web-app", "api-server", "docs-site"].iter().all(|p| top.contains(p)), "{w}: {top}");
        assert!(top.ends_with(' '), "{w}: {top}");
    }
}

/// Every word over the picture this frame: (what, its first cell, its row, how many).
fn words(v: &View) -> Vec<(String, i32, i32, i32)> {
    let scene = v.live.tx.iter().map(|w| (w.s.clone(), w.x, w.y, w.s.chars().count() as i32));
    scene.chain(v.tags.drawn.iter().map(|d| (d.1.clone(), d.2, d.3, d.4))).collect()
}

/// No two words over each other, no name over a sign or a plate, no word over a face.
/// Returns how many names there were.
fn words_are_clear(c: &Crowd, v: &mut View, size: (u16, u16), hd: bool, t: f64, at: &str) -> usize {
    crate::ui::lab::rw::faces_drawn();
    frame(c, v, size, (true, hd), t);
    let faces = crate::ui::lab::rw::faces_drawn();
    let k = if hd { 2 } else { 1 };
    let w = words(v);
    for (i, a) in w.iter().enumerate() {
        for b in &w[..i] {
            // (a part of a line may be written again in its own colour: the same letters in the same cells)
            let at_cell = |w: &(String, i32, i32, i32), x: i32| w.0.chars().nth((x - w.1) as usize);
            let same = || (a.1.max(b.1)..(a.1 + a.3).min(b.1 + b.3)).all(|x| at_cell(a, x) == at_cell(b, x));
            assert!(a.2 != b.2 || a.1 >= b.1 + b.3 || b.1 >= a.1 + a.3 || same(), "{at}: {a:?} over {b:?}");
        }
        assert!(a.1 >= 0 && a.1 + a.3 <= size.0 as i32, "{at}: {a:?} is cut by the window's edge");
        let (x0, y0, x1, y1) = (a.1 * 2 * k, a.2 * 4 * k, (a.1 + a.3) * 2 * k, (a.2 + 1) * 4 * k);
        for &(ex, ey) in &faces {
            // (from the rim of its glasses, one px over its eyes at either size, down to its mouth)
            let on = x0 < ex + 4 * k && ex - 4 * k < x1 && y0 < ey + 4 * k && ey - 1 < y1;
            let near = || {
                v.spots
                    .iter()
                    .filter_map(|s| v.live.body(&s.0, t))
                    .filter(|b| (b.0 - (ex / k) as f32).abs() < 9.0 && (b.1 - (ey / k) as f32).abs() < 20.0)
                    .collect::<Vec<_>>()
            };
            assert!(!on, "{at}: {a:?} is on the face at ({}, {}) std px, of one of {:?}", ex / k, ey / k, near());
        }
    }
    for d in &v.tags.drawn {
        let r = [d.2 * 2 - 2, d.3 * 4, (d.2 + d.4) * 2 + 1, d.3 * 4 + 4];
        for s in &v.live.keep {
            // (its top edge may be touched, never its letters or the pips along its foot)
            let on = r[0] < s[2] - 1 && s[0] + 1 < r[2] && r[1] < s[3] && s[1] + 1 < r[3];
            assert!(!on, "{at}: the name {d:?} is on a sign at {s:?}");
        }
    }
    v.tags.drawn.len()
}

/// At any size, density and head count, at any moment, while people walk to other rooms and back.
#[test]
fn no_word_covers_another_or_a_face() {
    for size in [(200u16, 53u16), (128, 72), (120, 38), (160, 50)] {
        for hd in [true, false] {
            for n in [5usize, 14, 30] {
                let mut v = View::default();
                let mut most = 0;
                for j in 0..36 {
                    // (who waits changes every few seconds: some walk to the porch, some back)
                    let t = 30.0 + j as f64 * 0.45;
                    let mut q = demo::crowd(T0 + 30.0);
                    demo::set_agents(&mut q, n);
                    demo::set_waiters(&mut q.0, [2, 4, 1, 9][j / 9].min(n), T0 + 30.0);
                    let c = Crowd { s: q.0, p: q.1, m: q.2, t: q.3 };
                    most = most.max(words_are_clear(&c, &mut v, size, hd, t, &format!("{size:?} hd={hd} {n} agents t={t:.2}")));
                }
                assert!(most >= n.min(10) * 2 / 3, "{size:?} hd={hd} {n} agents: {most} names at most");
            }
        }
    }
}

/// A name on the picture: whose it is, its words, its first cell, its row, how many cells.
type Name = (String, String, i32, i32, i32);

/// A name is read as that of whoever it is nearest to: below or beside its worker it is nearer
/// their head than anyone else's on that floor (on the beam between two floors, than anyone's), and
/// it only hangs over the head of another whose own is plainly below or beside them. (With nobody
/// picked, and everyone in their place.)
fn names_are_by_their_own(v: &View, t: f64, at: &str) {
    // (who, their room, the middle of their face)
    let mut heads = vec![];
    for (id, _, _) in &v.spots {
        if let (Some(b), Some(room), true) = (v.live.body(id, t), v.live.inside(id, t), v.live.settled(id, t)) {
            let [x, y, tall] = [b.0, b.1, b.3].map(|q| q.round() as i32);
            heads.push((id, room, (x, y - tall + if tall < 14 { tall / 2 } else { 7 })));
        }
    }
    let mid = |d: &Name| (d.2 * 2 + d.4, d.3 * 4 + 2);
    // (higher than a face, and over its column)
    let over = |d: &Name, f: (i32, i32)| mid(d).1 < f.1 && d.2 * 2 - 2 < f.0 + 4 && f.0 - 4 < (d.2 + d.4) * 2 + 1;
    for d in &v.tags.drawn {
        let &(_, room, own) = heads.iter().find(|h| *h.0 == d.0).expect("its worker");
        if !over(d, own) {
            let (x, y) = mid(d);
            let far = |f: (i32, i32)| (f.0 - x).pow(2) + (f.1 - y).pow(2);
            let near = heads.iter().find(|h| *h.0 != d.0 && (y >= room.3 || h.1.3 == room.3) && far(h.2) <= far(own));
            assert!(near.is_none(), "{at}: the name {d:?} is nearer {near:?} than its own, at {own:?}");
        }
        for h in heads.iter().filter(|h| *h.0 != d.0 && h.1 == room && over(d, h.2)) {
            // (the first head down is the one it is over: there are berths under berths)
            if heads.iter().any(|o| o.1 == room && over(d, o.2) && (o.2.0 - h.2.0).abs() < 6 && o.2.1 < h.2.1) {
                continue;
            }
            let theirs = v.tags.drawn.iter().find(|o| o.0 == *h.0);
            assert!(theirs.is_some_and(|o| !over(o, h.2)), "{at}: the name {d:?} hangs over {h:?}, whose own is {theirs:?}");
        }
    }
}

/// Nobody's name can be taken for another's, however many there are and wherever they sit.
#[test]
fn a_name_is_by_its_own_worker() {
    for size in [(200u16, 53u16), (128, 72), (120, 38), (160, 50)] {
        for (n, waiting) in [(5usize, 1usize), (14, 1), (14, 3), (30, 2), (30, 6)] {
            for t in [30.0, 100.0, 270.0] {
                let mut q = demo::crowd(T0 + t);
                demo::set_agents(&mut q, n);
                demo::set_waiters(&mut q.0, waiting, T0 + t);
                let c = Crowd { s: q.0, p: q.1, m: q.2, t: q.3 };
                let mut v = View::default();
                frame(&c, &mut v, size, (true, false), t);
                names_are_by_their_own(&v, t, &format!("{size:?} {n} agents, {waiting} waiting, t={t}"));
            }
        }
    }
}

/// A name stays where it is for as long as its worker and those round it do; when it has to move
/// it fades out there and in here, it is never in one place in one frame and elsewhere in the next.
#[test]
fn names_keep_their_places() {
    for size in [(128u16, 72u16), (120, 38)] {
        let mut v = View::default();
        let mut last: HashMap<String, (String, i32, i32)> = HashMap::new();
        let (mut moved, mut first) = (0, None);
        for j in 0..320 {
            let t = 30.0 + j as f64 / 16.0;
            let mut q = demo::crowd(T0 + 30.0);
            demo::set_waiters(&mut q.0, if t < 40.0 { 3 } else { 6 }, T0 + 30.0);
            let c = Crowd { s: q.0, p: q.1, m: q.2, t: q.3 };
            frame(&c, &mut v, size, (true, true), t);
            let now: HashMap<String, (String, i32, i32)> = v.tags.drawn.iter().map(|d| (d.0.clone(), (d.1.clone(), d.2, d.3))).collect();
            // (once everyone is in their place)
            if (36.0..40.0).contains(&t) {
                assert_eq!(first.get_or_insert_with(|| now.clone()), &now, "{size:?} t={t:.2}: nobody moved");
                names_are_by_their_own(&v, t, &format!("{size:?} t={t:.2}"));
            }
            for (id, p) in &now {
                if let Some(q) = last.get(id) {
                    assert_eq!(p, q, "{size:?} t={t:.2}: {id}'s name jumped");
                }
            }
            moved += last.iter().filter(|(id, p)| now.get(*id) != Some(*p)).count();
            last = now;
        }
        assert!(moved > 0 && last.len() >= 8, "{size:?}: {moved} names went, {} are there", last.len());
    }
}

/// Whoever is picked has their name wherever they are. The porch's line is named whole or not at all:
/// never only some of it, and all of it while one or two wait and the porch has a row to spare.
#[test]
fn the_picked_and_the_waiting_are_named() {
    for size in [(200u16, 53u16), (128, 72), (120, 38)] {
        let c = crowd(T0 + 30.0);
        let mut v = View::default();
        let mut t = 30.0;
        frame(&c, &mut v, size, (true, true), t);
        for (id, _, _) in v.spots.clone() {
            v.sel = Some(id.clone());
            for _ in 0..2 {
                t += 3.0;
                frame(&c, &mut v, size, (true, true), t);
            }
            let named = v.tags.drawn.iter().any(|d| d.0 == id);
            assert!(named, "{size:?}: {id} is picked and has no name ({:?} in {:?})", v.live.body(&id, t), v.live.inside(&id, t));
        }
        for n in 1..=9 {
            let mut c = crowd(T0 + 30.0);
            demo::set_waiters(&mut c.s, n, T0 + 30.0);
            let mut v = View::default();
            frame(&c, &mut v, size, (true, true), 30.0);
            let line = ticket_ids(&v);
            let named = line.iter().filter(|id| v.tags.drawn.iter().any(|d| &d.0 == *id)).count();
            assert!(named == 0 || named == line.len(), "{size:?}: {named} of the {n} who wait are named");
            assert!(named == n || n > 2 || size == (120, 38), "{size:?}: {n} wait, and none of them is named");
        }
    }
}

#[path = "small_tests.rs"]
mod small;
