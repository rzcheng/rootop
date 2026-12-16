//! An agent's page, on made-up sessions only.
use super::super::{self as works, board::Feed, script};
use super::*;
use crate::tokens::ProjTok;
use crate::tokens::page::Page;
use crate::tokens::story::{Beat, What};
use crate::ui::color::Palette;
use crate::ui::views::audit;
use ratatui::buffer::Buffer;
use std::collections::HashMap;

const T0: f64 = works::demo::EPOCH + 30.0;
const SIZES: [(u16, u16); 6] = [(120, 36), (128, 70), (160, 48), (200, 51), (240, 64), (260, 90)];
const STATES: [&str; 14] = ["ask", "done", "write", "read", "run", "think", "web", "lead", "tinker", "idle", "nap", "stall", "limit", "crash"];
const WHO: [&str; 4] = ["claude", "codex", "gemini", "chatgpt"];

type Crowd = (Vec<SessTok>, Page, HashMap<String, ProjTok>, ProjTok);

/// The made-up crowd, agent `i` in the state `how` ("codex,run").
fn crowd(i: usize, how: &str) -> (Crowd, String, Vec<Proc>) {
    let mut c = works::demo::crowd(T0);
    let id = c.0[i].id.clone();
    let procs = demo::enrich(&mut c.0, &id, how, T0);
    (c, id, procs)
}

struct Look {
    hd: bool,
    graphics: bool,
    calm: bool,
    hour: f64,
}
const HD: Look = Look { hd: true, graphics: true, calm: false, hour: 13.6 };
const SD: Look = Look { hd: false, ..HD };

fn frame(c: &Crowd, procs: &[Proc], v: &mut View, size: (u16, u16), l: &Look, t: f64) -> Buffer {
    frame_at(c, procs, v, size, l, t, T0 + t)
}

/// A frame at `t` of the frame clock and `now` in the world.
fn frame_at(c: &Crowd, procs: &[Proc], v: &mut View, (w, h): (u16, u16), l: &Look, t: f64, now: f64) -> Buffer {
    let pal = Palette { truecolor: true, light: false };
    let area = Rect { x: 0, y: 0, width: w, height: h };
    let mut buf = Buffer::empty(area);
    let inp = Inputs {
        feed: Feed { sessions: &c.0, page: &c.1, projects: &c.2, total: &c.3, now },
        t,
        calm: l.calm,
        graphics: l.graphics,
        hd: l.hd,
        show_cost: true,
        machine: String::new(),
        mach: works::demo_mach(t, 1.0),
        garden: None,
        hour: l.hour,
        ground: None,
        busy: Default::default(),
    };
    v.den.procs = procs.to_vec();
    let mut p = Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 };
    works::draw(&mut p, &inp, v);
    buf
}

/// The page of agent `i`, open and at rest at `t`.
fn open(i: usize, how: &str, size: (u16, u16), l: &Look, t: f64) -> (Buffer, View) {
    let (c, id, procs) = crowd(i, how);
    let mut v = View { sel: Some(id.clone()), ..Default::default() };
    enter(&mut v, id);
    v.den.settle();
    frame(&c, &procs, &mut v, size, l, t);
    (frame(&c, &procs, &mut v, size, l, t), v)
}

fn text(b: &Buffer) -> String {
    (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>() + "\n").collect()
}

// ------------------------------------------------------------------ what it says

fn told(v: &[(f64, f64, What, &str)]) -> Story {
    Story { beats: v.iter().map(|b| Beat::new(b.0, b.1, b.2, b.3)).collect(), ..Default::default() }
}

#[test]
fn the_journal_joins_alike_steps_and_shows_the_waits() {
    let st = told(&[
        (0.0, 0.0, What::You, "fix it"),
        (5.0, 6.0, What::Read, "a.rs"),
        (7.0, 8.0, What::Read, "b.rs"),
        (9.0, 10.0, What::Read, "a.rs"),
        (11.0, 30.0, What::Run, "make test"),
        (31.0, 31.0, What::Done, "done"),
        (200.0, 200.0, What::You, "and the other one"),
        (204.0, 0.0, What::Run, "make all"),
    ]);
    let j = data::journal(&st);
    let line: Vec<(&str, &str, usize)> = j.iter().rev().map(|r| (r.verb(), r.text.as_str(), r.n)).collect();
    assert_eq!(
        line,
        [
            ("you", "fix it", 1),
            ("read", "a.rs, b.rs", 3),
            ("run", "make test", 1),
            ("done", "done", 1),
            ("waited", "for you", 1),
            ("you", "and the other one", 1),
            ("run", "make all", 1)
        ]
    );
    assert_eq!((j[2].at, j[2].end), (31.0, 200.0));
    assert_eq!(j[0].end, 0.0);
    // its turns: one over, one still on
    assert_eq!(data::turns(&st, 300.0), [(0.0, 31.0), (200.0, 300.0)]);
}

/// The time a question waited for your answer is not work.
#[test]
fn a_question_stops_the_clock() {
    let st = told(&[(0.0, 0.0, What::You, "go"), (10.0, 70.0, What::Asks, "which one?"), (80.0, 0.0, What::Run, "make")]);
    assert_eq!(data::turns(&st, 100.0), [(0.0, 10.0), (70.0, 100.0)]);
    let (c, id, procs) = crowd(1, "claude,done");
    let feed = Feed { sessions: &c.0, page: &c.1, projects: &c.2, total: &c.3, now: T0 };
    let b = board::build(&feed, &mut Default::default());
    let story = c.0[1].peek.as_ref().unwrap().story.as_deref();
    let f = Facts::of(&b, b.find(&id).unwrap(), &c.1, story, &procs, 0.0, T0, true);
    let (work, wait) = f.shares().unwrap();
    let all = T0 - story.unwrap().beats[0].at;
    assert!((work + wait - all).abs() < 1e-6 && work > 0.0 && wait >= 95.0 - 1e-6, "{work} {wait} of {all}");
}

/// One you put off leaves the line, but its page still says what it asks, and until when.
#[test]
fn a_put_off_one_still_says_what_it_asks() {
    let (c, id, procs) = crowd(0, "claude,ask");
    let feed = Feed { sessions: &c.0, page: &c.1, projects: &c.2, total: &c.3, now: T0 };
    let mut b = board::build(&feed, &mut Default::default());
    let i = b.find(&id).unwrap();
    let story = c.0[0].peek.as_ref().unwrap().story.as_deref();
    let asks = data::matter(&Facts::of(&b, i, &c.1, story, &procs, 0.0, T0, true)).what;
    (b.agents[i].doing, b.agents[i].put_off) = (board::Doing::Idle, Some(600.0));
    let f = Facts::of(&b, i, &c.1, story, &procs, 0.0, T0, true);
    assert_eq!(data::headline(&f), ("put off by you".to_string(), "10m more".to_string()));
    assert_eq!(data::matter(&f).what, asks);
}

/// A stalled one names what it hangs on, a crashed one its error.
#[test]
fn trouble_is_named() {
    let t = text(&open(1, "claude,stall", (160, 48), &SD, 5.0).0);
    assert!(t.contains("Gone quiet") && t.contains("Nothing new in its log for 7m"), "{t}");
    let t = text(&open(1, "claude,crash", (160, 48), &SD, 5.0).0);
    assert!(t.contains("API Error: 529"), "{t}");
}

#[test]
fn the_cloth_shows_ten_minutes_at_least_and_ninety_at_most() {
    let st = |t: f64| told(&[(t, t, What::You, "go")]);
    assert_eq!(data::span(&st(9_990.0), 10_000.0), (9_400.0, 10_000.0));
    assert_eq!(data::span(&st(0.0), 10_000.0), (4_600.0, 10_000.0));
}

/// What is asked stands on the page in full, with its answers; a log that says nothing is said so.
#[test]
fn it_says_what_is_asked_and_what_is_not_known() {
    let mut asked = false;
    for i in 0..12 {
        let (b, v) = open(i, "claude,ask", (160, 48), &SD, 5.0);
        let t = text(&b);
        assert!(t.contains("Asks you") && t.contains("claude --resume"), "{t}");
        if t.contains("Keep it as an alias") {
            asked = true;
            assert!(t.contains("Move both pages now") && t.contains("3 Leave it out"), "{t}");
        }
        assert_eq!(v.den.whose(), v.sel.as_deref());
    }
    assert!(asked, "nobody asked a question");
    let c = works::demo::crowd(T0);
    let i = c.0.iter().position(|s| s.agent == "gemini").unwrap();
    let t = text(&open(i, "", (160, 48), &SD, 5.0).0);
    assert!(t.contains("not reported"), "{t}");
}

/// Every state of every species, at every size, in both densities: no word over another, none cut
/// off at the window's edge.
#[test]
fn every_state_draws_at_every_size() {
    for (n, how) in STATES.iter().enumerate() {
        for (m, size) in SIZES.into_iter().enumerate() {
            let who = WHO[(n + m) % 4];
            for l in [&SD, &HD, &Look { graphics: false, ..HD }] {
                if l.hd && l.graphics && (n + m) % 3 != 0 {
                    continue;
                }
                let (c, id, procs) = crowd(n, &format!("{who},{how}"));
                let mut v = View { sel: Some(id.clone()), ..Default::default() };
                enter(&mut v, id);
                v.den.settle();
                audit::start();
                let b = frame(&c, &procs, &mut v, size, l, 7.0);
                let bad = audit::take();
                assert!(bad.is_empty(), "{who} {how} {size:?} graphics {}: {bad:?}\n{}", l.graphics, text(&b));
                assert_eq!(v.art_at.is_some(), l.graphics);
            }
        }
    }
}

#[test]
fn the_page_of_words_fits_small_windows() {
    for size in [(80, 22), (60, 16), (40, 10), (100, 30), (118, 33), (90, 50)] {
        let (b, _) = open(2, "claude,ask", size, &Look { graphics: false, ..SD }, 3.0);
        let t = text(&b);
        assert!(t.contains("Asks you"), "{size:?}\n{t}");
    }
}

// ------------------------------------------------------------------ how it moves

#[test]
fn calm_is_still() {
    let l = Look { calm: true, ..SD };
    for how in STATES {
        let (c, id, procs) = crowd(1, how);
        let mut v = View { sel: Some(id.clone()), ..Default::default() };
        enter(&mut v, id);
        // (the same moment of the world, another of the frame clock)
        frame_at(&c, &procs, &mut v, (160, 48), &l, 3.0, T0);
        let a = v.art.px.clone();
        assert!(!v.moves, "{how} asks for frames");
        frame_at(&c, &procs, &mut v, (160, 48), &l, 3.9, T0);
        let off = a.iter().zip(&v.art.px).filter(|(a, b)| a != b).count();
        assert_eq!(off, 0, "{how}: px moved in calm mode");
    }
}

/// From frame to frame little of the picture changes, in any state: nothing pops.
#[test]
fn nothing_jumps() {
    for how in STATES {
        let (c, id, procs) = crowd(3, how);
        let mut v = View { sel: Some(id.clone()), ..Default::default() };
        enter(&mut v, id);
        v.den.settle();
        let mut last: Option<Vec<Rgb>> = None;
        let mut worst = 0.0f32;
        for k in 0..60 {
            frame(&c, &procs, &mut v, (160, 48), &SD, 20.0 + k as f64 / 24.0);
            if let Some(l) = &last {
                let n = l.iter().zip(&v.art.px).filter(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs()).sum::<f32>() > 60.0).count();
                worst = worst.max(n as f32 / l.len() as f32);
            }
            last = Some(v.art.px.clone());
        }
        assert!(worst < 0.035, "{how}: {:.1}% of the picture changed at once", worst * 100.0);
    }
}

// ------------------------------------------------------------------ the way through

/// In by ⏎, on through everyone, out by Esc with the last one picked; the zoom goes both ways and
/// can be turned round halfway.
#[test]
fn the_keys_go_in_round_and_out() {
    let (c, _, _) = crowd(0, "");
    let mut v = View::default();
    let size = (160, 48);
    frame(&c, &[], &mut v, size, &SD, 10.0);
    script(&mut v, "1");
    let first = v.sel.clone().unwrap();
    works::key(&mut v, KeyCode::Enter);
    assert_eq!(v.den.whose(), Some(first.as_str()));
    let works = v.den.back.px.clone();
    assert!(works.len() > 1, "the Works' picture is kept for the zoom");
    frame(&c, &[], &mut v, size, &SD, 10.0);
    assert_eq!(v.art.px.len(), works.len());
    let same = v.art.px.iter().zip(&works).filter(|(a, b)| (0..3).all(|i| (a[i] - b[i]).abs() < 2.0)).count();
    assert!(same as f32 > 0.98 * works.len() as f32, "the zoom starts from the Works as they were");
    assert!(v.den.rushes(10.1) && !v.den.rushes(11.0));
    // halfway, back out, and in again: it goes on from where it is
    frame(&c, &[], &mut v, size, &SD, 10.2);
    let u = v.den.u(10.2);
    assert!((0.3..0.7).contains(&u));
    key(&mut v, KeyCode::Esc);
    assert_eq!(v.den.whose(), None);
    assert!((v.den.u(10.2) - u).abs() < 1e-3 && v.den.u(10.25) < u);
    frame(&c, &[], &mut v, size, &SD, 10.25);
    let u = v.den.u(10.25);
    works::key(&mut v, KeyCode::Enter);
    assert!((v.den.u(10.25) - u).abs() < 1e-3 && v.den.u(10.3) > u);
    frame(&c, &[], &mut v, size, &SD, 11.5);
    // everyone once round
    let all = v.cabinet.len();
    let mut seen = vec![];
    for k in 0..all {
        seen.push(v.den.whose().unwrap().to_string());
        assert_eq!(works::key(&mut v, KeyCode::Right), Key::Done);
        frame(&c, &[], &mut v, size, &SD, 12.0 + k as f64);
    }
    assert_eq!(v.den.whose(), Some(first.as_str()));
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), all);
    // n: the next who waits; t: the Tokens page
    works::key(&mut v, KeyCode::Char('n'));
    assert_eq!(v.den.whose(), Some(v.tickets[1].as_str()));
    let who = v.den.whose().unwrap().to_string();
    assert_eq!(works::key(&mut v, KeyCode::Char('t')), Key::Details(who.clone()));
    assert!(matches!(works::key(&mut v, KeyCode::Char('y')), Key::Copy(..) | Key::Flash(_)));
    // out: the Works again, the last one still picked, the zoom over
    let at = 12.5 + all as f64;
    frame(&c, &[], &mut v, size, &SD, at);
    works::key(&mut v, KeyCode::Esc);
    frame(&c, &[], &mut v, size, &SD, at + 0.2);
    assert!(v.den.id.is_some());
    frame(&c, &[], &mut v, size, &SD, at + 1.0);
    assert!(v.den.id.is_none() && v.sel.as_ref() == Some(&who));
}

/// What the Works' own keys do, they do not do in here.
#[test]
fn the_keys_of_the_works_stay_outside() {
    let (_, mut v) = open(1, "claude,run", (160, 48), &SD, 5.0);
    let who = v.sel.clone();
    for c in "fio?/swhcCbed,<.> ".chars() {
        assert_eq!(works::key(&mut v, KeyCode::Char(c)), Key::Done, "{c}");
        assert!(v.den.whose() == who.as_deref() && v.den.cur.is_none(), "{c}");
    }
}

/// One that leaves the board (idle for an hour, or its log gone) takes its page with it.
#[test]
fn a_page_closes_with_its_agent() {
    for gone in [true, false] {
        let (mut c, id, procs) = crowd(1, "claude,run");
        let mut v = View { sel: Some(id.clone()), ..Default::default() };
        enter(&mut v, id.clone());
        frame(&c, &procs, &mut v, (160, 48), &SD, 5.0);
        v.den.mind(&c.0, T0);
        assert_eq!(v.den.whose(), Some(id.as_str()));
        if gone {
            c.0.remove(1);
        } else {
            (c.0[1].state, c.0[1].last_ts) = (AgentState::Idle, T0 - 3700.0);
        }
        // (a frame that comes before `mind` shows the Works as well)
        frame(&c, &[], &mut v, (160, 48), &SD, 6.0);
        assert!(v.den.whose().is_none() && v.sel.is_none() && !v.cabinet.contains(&id));
        enter(&mut v, id);
        v.den.mind(&c.0, T0);
        assert!(v.den.whose().is_none());
    }
}

#[test]
fn the_journal_scrolls_and_keeps_its_place() {
    let (_, mut v) = open(1, "claude,run", (160, 48), &SD, 5.0);
    let n = v.den.lines;
    assert!(n > 20, "{n} lines");
    script(&mut v, "dd");
    assert_eq!(v.den.cur, Some(1));
    key(&mut v, KeyCode::End);
    assert_eq!(v.den.cur, Some(n - 1));
    let (c, _, procs) = crowd(1, "claude,run");
    let b = frame(&c, &procs, &mut v, (160, 48), &SD, 5.0);
    let asked = c.0[1].peek.as_ref().unwrap().story.as_ref().unwrap().beats[0].text.chars().take(20).collect::<String>();
    assert!(text(&b).contains(&asked), "its first line shows at the end");
    key(&mut v, KeyCode::Home);
    assert_eq!(v.den.cur, None);
    // a click on a line picks it, a second one lets go
    let (r, _) = v.den.hits.iter().find(|h| matches!(h.1, Hit::Line(_))).cloned().unwrap();
    assert!(click(&mut v, r.x + 3, r.y) && v.den.cur.is_some());
    assert!(click(&mut v, r.x + 3, r.y) && v.den.cur.is_none());
    assert!(!click(&mut v, 3, 30));
}

/// `cargo test --release den_bench -- --ignored --nocapture`
#[test]
#[ignore]
fn den_bench() {
    for (size, l) in [((120, 36), &SD), ((160, 48), &HD), ((200, 51), &SD), ((200, 51), &HD), ((240, 64), &HD)] {
        let (c, id, procs) = crowd(2, "claude,run");
        let mut v = View { sel: Some(id.clone()), ..Default::default() };
        enter(&mut v, id);
        let t0 = crate::ui::thread_cpu();
        frame(&c, &procs, &mut v, size, l, 30.0);
        let first = (crate::ui::thread_cpu() - t0) * 1e3;
        let t0 = crate::ui::thread_cpu();
        for k in 0..100 {
            frame(&c, &procs, &mut v, size, l, 31.0 + k as f64 / 8.0);
        }
        println!(
            "BENCH den {}x{} {}: first {first:.1} ms, {:.2} ms CPU/frame",
            size.0,
            size.1,
            if l.hd { "HD" } else { "std" },
            (crate::ui::thread_cpu() - t0) * 10.0
        );
    }
}
