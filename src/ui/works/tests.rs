//! The Rootworks board, tested on synthetic data only (the made-up crowd in `demo`).
use super::*;
use crate::tokens::page::Page;
use crate::tokens::{ProjTok, SessTok};
use crate::ui::color::Palette;

/// A fixed instant (a weekday afternoon).
const T0: f64 = 1_790_000_000.0;

struct Crowd {
    s: Vec<SessTok>,
    p: Page,
    m: HashMap<String, ProjTok>,
    t: ProjTok,
}

fn crowd(at: f64) -> Crowd {
    let (s, p, m, t) = demo::crowd(at);
    Crowd { s, p, m, t }
}

fn inputs<'a>(c: &'a Crowd, now: f64, (graphics, hd): (bool, bool), t: f64) -> Inputs<'a> {
    Inputs {
        feed: Feed { sessions: &c.s, page: &c.p, projects: &c.m, total: &c.t, now },
        t,
        calm: false,
        graphics,
        hd,
        show_cost: true,
        machine: "cpu 47% · mem 24.1/36G · swap 1.2G · load 5.2".into(),
        mach: super::demo_mach(t),
        // (no Sky Garden in the tests: the soil starts under an empty sky)
        garden: None,
        hour: 13.6,
        ground: None,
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
const CASES: [Case; 9] = [
    ("full-200x53", (200, 53), true, false, ""),
    ("full-200x53-hd", (200, 53), true, true, ""),
    ("full-200x53-cells", (200, 53), false, false, ""),
    ("full-200x53-focus", (200, 53), true, false, "2"),
    ("full-200x53-focus-hd", (200, 53), true, true, "2"),
    ("mid-120x38", (120, 38), true, false, ""),
    ("mid-120x38-hd-focus", (120, 38), true, true, "dddd"),
    ("mid-120x38-cells-focus", (120, 38), false, false, "1"),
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

/// Frames of the rooms in motion (the picture only), for a GIF:
/// `WORKS_OUT=dir [WORKS_AT=s WORKS_FOR=s WORKS_HD=1] cargo test --release works_motion -- --ignored`
#[test]
#[ignore]
fn works_motion() {
    let Ok(dir) = std::env::var("WORKS_OUT") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let num = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (at, dur) = (num("WORKS_AT", 30.0), num("WORKS_FOR", 20.0));
    let hd = std::env::var("WORKS_HD").is_ok();
    let mut v = View::default();
    let mut i = 0;
    let mut t = at;
    while t < at + dur {
        let c = crowd(T0 + t);
        frame(&c, &mut v, (200, 53), (true, hd), t);
        let rgb: Vec<u8> = v.art.px.iter().flat_map(|p| p.map(|x| x.clamp(0.0, 255.0) as u8)).collect();
        crate::render::write_png(&format!("{dir}/f{i:04}.png"), v.art.w as usize, v.art.h as usize, &rgb).unwrap();
        i += 1;
        t += 0.125;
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
    assert_eq!(key(&mut v, KeyCode::Enter), Key::Details(tk[1].clone()));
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
        // with the scene, the board (in the vault); the scene's props, kilns and petals follow
        // the design's light pass (its porch glows only while someone waits)
        let (bx0, by0, by1) = match super::scene_size(size.0, size.1) {
            Some(z) => {
                let (x0, y0, _, y1) = z.vault();
                (x0 * v.art.pxc, y0 * v.art.pyr, y1 * v.art.pyr)
            }
            None => (0, 0, v.art.h),
        };
        let hot = v.art.px.iter().enumerate().filter(|(i, p)| (*i as i32 % v.art.w) >= bx0 && (by0..by1).contains(&(*i as i32 / v.art.w)) && warm(**p)).count();
        assert_eq!(hot, 0, "{size:?} hd={hd}: {hot} warm px with no one waiting");
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                // (the top line, and the board in the vault: the scene's own words follow the design)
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

/// Frame cost at 200×53 and 120×38, standard and HD, and 240×66 HD (ignored; run with --release).
#[test]
#[ignore]
fn works_bench() {
    let c = crowd(T0 + 30.0);
    for (size, hd) in [((200u16, 53u16), false), ((200, 53), true), ((120, 38), false), ((120, 38), true), ((240, 66), true)] {
        let mut v = View::default();
        frame(&c, &mut v, size, (true, hd), 30.0);
        let n = 200;
        let t0 = std::time::Instant::now();
        for k in 0..n {
            frame(&c, &mut v, size, (true, hd), 30.0 + k as f64 / 8.0);
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / n as f64;
        println!("BENCH works {}x{} {}: {ms:.2} ms/frame", size.0, size.1, if hd { "HD" } else { "std" });
        crate::ui::lab::rw::prof_dump();
    }
}

/// With graphics, the scene fills the window at any size from 120×38 up (extra rows go to the
/// sky, extra columns to the board), and from the full design's size up every agent on the
/// board has a drawer (the smaller layout shows at least two in three).
#[test]
fn the_scene_fills_any_window_and_shows_everyone() {
    let c = crowd(T0 + 30.0);
    // (and a 200x53 and a 120x38 terminal: the view under the tab bar)
    for (w, h, all) in [(200u16, 53u16, true), (200, 52, true), (240, 66, true), (200, 60, true), (130, 42, false), (160, 50, true), (120, 38, false), (120, 37, false), (199, 70, true)] {
        for hd in [false, true] {
            let mut v = View::default();
            frame(&c, &mut v, (w, h), (true, hd), 30.0);
            let k = if hd { 2 } else { 1 };
            let r = v.art_at.expect("a scene");
            assert_eq!(super::scene_size(w, h).unwrap().full, w >= 200, "{w}x{h}: the full layout from 200 columns");
            assert_eq!((r.width, r.height), (w, h - 1), "{w}x{h}: the picture covers the window under the top line");
            assert_eq!((v.art.w, v.art.h), (w as i32 * 2 * k, (h as i32 - 1) * 4 * k));
            // no dark band: under the sky (the tests have no Sky Garden) the right edge is painted
            let dark = |p: &[f32; 3]| p.iter().all(|c| *c < 12.0);
            let y0 = super::scene_size(w, h).unwrap().garden_rows() * 4 * k;
            let right = (y0..v.art.h).filter(|y| dark(&v.art.px[(y * v.art.w + v.art.w - 1) as usize])).count();
            assert_eq!(right, 0, "{w}x{h} hd={hd}: the right edge is dark in {right} rows under the sky");
            let ids: std::collections::HashSet<&String> = v.hits.iter().map(|h| &h.1).collect();
            if all {
                assert_eq!(ids.len(), v.cabinet.len(), "{w}x{h}: every agent has a drawer");
            } else {
                assert!(ids.len() * 3 >= v.cabinet.len() * 2, "{w}x{h}: most agents have a drawer ({} of {})", ids.len(), v.cabinet.len());
            }
        }
    }
}

/// In the scene, the picked agent's card goes in the rooms (left of the board), not over it.
#[test]
fn the_focus_card_sits_in_the_rooms() {
    let c = crowd(T0 + 30.0);
    for (w, h) in [(200u16, 53u16), (120, 38), (240, 66)] {
        let mut v = View::default();
        frame(&c, &mut v, (w, h), (true, true), 30.0);
        let first = v.cabinet[0].clone();
        v.sel = Some(first);
        let buf = frame(&c, &mut v, (w, h), (true, true), 30.0);
        let z = super::scene_size(w, h).unwrap();
        let (vx0, _, _, _) = z.vault();
        let row = (0..h).find(|&y| (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>().contains("branch")).expect("the card shows");
        let x = (0..w).map(|x| buf[(x, row)].symbol().to_string()).collect::<String>().find("branch").unwrap();
        assert!((x as i32) < vx0, "{w}x{h}: the card is in the rooms (x {x}, board from {vx0})");
    }
}

/// The crust starts under the Sky Garden's ground at the same depth at every window size (the
/// garden keeps a quarter of a taller strip for its island's underside: without this the sky
/// showed between the island and the soil).
#[test]
fn the_crust_meets_the_garden_at_any_height() {
    for hd in [true, false] {
        let mut gap = None;
        for (w, h) in [(200u16, 53u16), (200, 70), (240, 66), (120, 38), (130, 42), (160, 50)] {
            let z = super::scene_size(w, h).unwrap();
            let ground = |g| super::garden_ground(g, hd, 1);
            let c = z.crust_under(ground);
            let d = c - ground(z.garden_rows() * 4);
            let base = (z.full, d);
            match gap {
                None => gap = Some(vec![base]),
                Some(ref mut v) => {
                    if let Some(&(_, d0)) = v.iter().find(|b| b.0 == z.full) {
                        assert_eq!(d, d0, "{w}x{h} hd={hd}: the crust is {d} px under the garden's ground, not {d0}");
                    } else {
                        v.push(base);
                    }
                }
            }
            assert!((0..=10).contains(&d), "{w}x{h} hd={hd}: crust {d} px under the ground");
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
                let Some((x, y, _)) = v.live.sprite(id, t) else { hs.clear(); continue };
                if (x - *x0).abs() > 0.01 || (y - *y0).abs() > 0.01 { hs.push(u64::MAX - j); continue; }
                let (bx, by) = ((*x0 as i32) * k, (*y0 as i32) * k);
                let mut h = 0xcbf29ce484222325u64;
                for yy in (by - 24 * k).max(0)..(by + k).min(v.art.h) {
                    for xx in (bx - 6 * k).max(0)..(bx + 7 * k).min(v.art.w) {
                        for ch in v.art.px[(yy * v.art.w + xx) as usize] { h = (h ^ ch.to_bits() as u64).wrapping_mul(0x100000001b3); }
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
