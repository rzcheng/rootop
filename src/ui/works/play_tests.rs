//! The scene's answers, on a made-up clock: each key does its one thing, eases, and goes back.

use super::super::tests::{T0, crowd, inputs};
use super::super::{View, click, draw, hover, key, script};
use super::*;
use crate::ui::color::Palette;
use crate::ui::views::Pen;
use ratatui::buffer::Buffer;

type Look = (u16, u16, bool);
const HD: Look = (128, 60, true);

/// A frame at `t` (the crowd is the same all along, so only what is asked of the scene changes).
fn at(v: &mut View, (w, h, hd): Look, t: f64, calm: bool) -> Buffer {
    let c = crowd(T0 + 30.0);
    let area = Rect { x: 0, y: 0, width: w, height: h };
    let pal = Palette { truecolor: true, light: false };
    let mut buf = Buffer::empty(area);
    // (calm: the world stands still too, as what it shows does change: a core's load, the age of a wait)
    let mut inp = inputs(&c, T0 + if calm { 30.0 } else { t }, (true, hd), t);
    inp.calm = calm;
    if calm {
        inp.mach = super::super::demo_mach(30.0, 1.0);
    }
    draw(&mut Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 }, &inp, v);
    buf
}

fn words(buf: &Buffer) -> String {
    let a = buf.area;
    (0..a.height).map(|y| (0..a.width).map(|x| buf[(x, y)].symbol()).collect::<String>() + "\n").collect()
}

fn press(v: &mut View, c: char) -> Key {
    key(v, KeyCode::Char(c))
}

/// The middle cell of a thing in the scene.
fn cell(v: &View, what: Thing) -> (u16, u16) {
    let r = v.art_at.unwrap();
    let (_, q) = v.live.things().into_iter().find(|t| t.0 == what).unwrap_or_else(|| panic!("no {what:?}"));
    (r.x + ((q.0 + q.2) / 4) as u16, r.y + ((q.1 + q.3) / 8) as u16)
}

#[test]
fn a_level_eases_and_never_jumps() {
    let mut g = Glide::at_rest(0.0);
    g.go(1.0, 5.0, 0.5);
    assert_eq!(g.at(9.0), 0.0, "it begins with the next frame");
    g.t0 = 5.0;
    let mut was = 0.0;
    for f in 0..=40 {
        let t = 5.0 + f as f64 / 60.0;
        if f == 12 {
            // (called back half way: from where it is)
            g.go(0.0, t, 0.5);
            g.t0 = t;
        }
        let v = g.at(t);
        assert!((v - was).abs() < 0.09, "{was} to {v}");
        was = v;
    }
    assert_eq!(g.at(9.0), 0.0);
}

#[test]
fn slash_finds_by_task_project_and_branch() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, false);
    press(&mut v, '/');
    let one = v.play.folk.iter().find(|o| !o.waits).unwrap().clone();
    let word: String = one.name.split(' ').next_back().unwrap().to_uppercase();
    for c in word.chars() {
        assert_eq!(press(&mut v, c), Key::Done, "letters are letters, not keys");
    }
    let found: Vec<String> = v.play.find.as_ref().unwrap().hits(&v.play.folk).iter().map(|o| o.id.clone()).collect();
    assert!(found.contains(&one.id) && found.len() < v.play.folk.len(), "{word}: {found:?}");
    at(&mut v, HD, 30.1, false);
    let page = words(&at(&mut v, HD, 31.0, false));
    assert!(page.contains(&format!("1 of {}", found.len())), "{page}");
    for o in &v.play.folk {
        assert_eq!(v.play.level(&o.id) > 0.5, found.contains(&o.id), "only those who match are lit");
    }
    key(&mut v, KeyCode::Enter);
    assert_eq!(v.sel.as_ref(), found.first());
    at(&mut v, HD, 31.1, false);
    at(&mut v, HD, 32.0, false);
    assert_eq!(v.play.dark(), 0.0, "and the light is back on everyone");
}

#[test]
fn find_steps_and_closes() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, false);
    script(&mut v, ":/e;");
    let n = v.play.find.as_ref().unwrap().hits(&v.play.folk).len();
    assert!(n > 2);
    key(&mut v, KeyCode::BackTab);
    assert_eq!(v.play.find.as_ref().unwrap().at, n - 1);
    key(&mut v, KeyCode::Down);
    assert_eq!(v.play.find.as_ref().unwrap().at, 0);
    key(&mut v, KeyCode::Backspace);
    assert!(v.play.typing());
    key(&mut v, KeyCode::Backspace);
    assert!(!v.play.typing(), "nothing left to take away: it closes");
    script(&mut v, ":/zzz;");
    key(&mut v, KeyCode::Enter);
    assert!(v.play.typing() && v.sel.is_none(), "no one to go to");
    key(&mut v, KeyCode::Esc);
    assert!(!v.play.typing());
}

#[test]
fn a_snoozed_one_leaves_the_line_and_comes_back() {
    let mut v = View::default();
    assert!(matches!(press(&mut v, 's'), Key::Flash(_)), "nobody picked");
    at(&mut v, HD, 30.0, false);
    let n = v.tickets.len();
    assert!(n >= 2);
    let id = v.tickets[0].clone();
    press(&mut v, '1');
    assert!(matches!(press(&mut v, 's'), Key::Flash(s) if s.contains("15m")));
    let page = words(&at(&mut v, HD, 30.1, false));
    assert!(!v.tickets.contains(&id) && v.tickets.len() == n - 1);
    assert!(page.contains(&crate::attention::need_you(n - 1)), "{page}");
    assert!(page.contains("back in 15m") && !page.contains("back in 15m ·"), "said once: {page}");
    assert_eq!(v.live.doing(&id, 31.0), Some("idle"));
    // again: an hour; and again: back at once
    press(&mut v, 's');
    assert!((v.play.left(&id).unwrap() - 3600.0).abs() < 1.0);
    press(&mut v, 's');
    at(&mut v, HD, 30.2, false);
    assert_eq!(v.tickets[0], id);
    // and by itself, when its time is up
    press(&mut v, 's');
    at(&mut v, HD, 31.0, false);
    assert_eq!(v.tickets.len(), n - 1);
    at(&mut v, HD, 31.0 + SNOOZE[0], false);
    assert_eq!(v.tickets[0], id);
}

/// Whoever is put off has a moon that comes up, and goes down again when they are back; a pat
/// doesn't take it away.
#[test]
fn a_moon_comes_up_and_goes_down() {
    const LOOK: Look = (120, 37, false);
    let moon = |v: &View| v.live.play.who.iter().find_map(|w| if let Bit::Cup(m) = w.1 { Some(m) } else { None });
    let mut v = View::default();
    at(&mut v, LOOK, 30.0, false);
    script(&mut v, "1:s: ");
    let mut was = 0.0;
    for f in 1..40 {
        at(&mut v, LOOK, 30.0 + f as f64 / 30.0, false);
        let m = moon(&v).expect("a moon");
        assert!(m >= was && m - was < 0.2, "{was} to {m}");
        was = m;
    }
    assert_eq!(was, 1.0);
    assert!(v.live.play.who.iter().any(|w| matches!(w.1, Bit::Pat(_))), "with a hand on its head");
    script(&mut v, ":s:s");
    at(&mut v, LOOK, 31.4, false);
    at(&mut v, LOOK, 31.6, false);
    assert!(moon(&v).is_some_and(|m| m > 0.0 && m < 1.0), "it goes down slowly");
    at(&mut v, LOOK, 33.0, false);
    at(&mut v, LOOK, 33.1, false);
    assert_eq!(moon(&v), None);
}

/// Calm mode walks no one anywhere: who is put off is out of the porch at once, and who comes back
/// is in it again.
#[test]
fn calm_mode_seats_everyone_where_they_belong() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, true);
    let id = v.tickets[0].clone();
    let seen = |v: &View, t: f64| v.cabinet.iter().filter(|id| v.live.sprite(id, t).is_some()).count();
    let n = seen(&v, 30.0);
    assert!(v.live.in_porch(&id, 30.0));
    script(&mut v, "1:s");
    at(&mut v, HD, 30.5, true);
    assert!(!v.live.in_porch(&id, 30.5) && v.live.in_porch(&v.tickets[0], 30.5));
    assert!(seen(&v, 30.5) >= n, "and no one is sent up the hatch for it");
    script(&mut v, ":s:s");
    at(&mut v, HD, 31.0, true);
    assert!(v.tickets[0] == id && v.live.in_porch(&id, 31.0));
}

#[test]
fn w_dims_the_rest_but_never_hides_it() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, false);
    let before = v.art.px.clone();
    press(&mut v, 'w');
    let mut was = 0.0;
    for f in 1..40 {
        at(&mut v, HD, 30.0 + f as f64 / 60.0, false);
        let d = v.play.dark();
        assert!(d >= was && d - was < 0.08, "it falls slowly: {was} to {d}");
        was = d;
    }
    assert!(was > 0.8);
    for o in &v.play.folk {
        assert_eq!(v.play.level(&o.id) > 0.5, o.waits);
    }
    // under the crust it is darker, and nothing is black that was not
    let sum = |px: &[[f32; 3]]| px[px.len() / 2..].iter().map(|p| p[0] + p[1] + p[2]).sum::<f32>();
    assert!((0.25..0.85).contains(&(sum(&v.art.px) / sum(&before))));
    key(&mut v, KeyCode::Esc);
    at(&mut v, HD, 31.0, false);
    at(&mut v, HD, 32.0, false);
    assert_eq!(v.play.dark(), 0.0);
}

#[test]
fn h_hides_the_words_and_any_click_brings_them_back() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, false);
    press(&mut v, 'h');
    at(&mut v, HD, 30.1, false);
    let bare = at(&mut v, HD, 31.0, false);
    let under: String = words(&bare).lines().skip(1).collect();
    assert!(under.trim().is_empty(), "{under}");
    assert!(words(&bare).lines().next().unwrap().contains("need you"), "the count stays");
    assert!(v.live.keep.is_empty(), "no board hangs there without its words");
    assert!(click(&mut v, 60, 30));
    at(&mut v, HD, 31.1, false);
    assert!(words(&at(&mut v, HD, 32.0, false)).contains("engine") && !v.live.keep.is_empty());
}

/// One who was put off and comes back asks again: the words are there for it.
#[test]
fn someone_new_who_asks_brings_the_words_back() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, false);
    script(&mut v, "1:s:h");
    at(&mut v, HD, 30.1, false);
    at(&mut v, HD, 31.0, false);
    assert!(v.play.hushed() && v.play.words(31.0) == 0.0);
    at(&mut v, HD, 30.0 + SNOOZE[0], false);
    assert!(!v.play.hushed());
}

#[test]
fn the_sky_turns_and_goes_back_by_itself() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, false);
    (0..3).for_each(|_| drop(press(&mut v, '.')));
    press(&mut v, ',');
    let (mut was, mut most, mut t) = (0.0f64, 0.0f64, 30.0);
    while t < 30.0 + SKY_STAY + 6.0 {
        t += 1.0 / 30.0;
        at(&mut v, (120, 37, false), t, false);
        let s = v.play.sky_turn(t);
        assert!((s - was).abs() < 0.12, "{was} to {s}");
        (was, most) = (s, most.max(s));
    }
    assert!((most - 2.0).abs() < 1e-3, "two hours on: {most}");
    assert_eq!(was, 0.0);
}

#[test]
fn the_tour_visits_everyone_and_waits_for_you() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, false);
    v.play.touch();
    press(&mut v, 't');
    let n = v.cabinet.len();
    let mut seen = std::collections::HashSet::new();
    let first = v.tickets[0].clone();
    let mut t = 30.0;
    for i in 0..n {
        t += VISIT + 0.1;
        at(&mut v, (120, 37, false), t, false);
        if i == 0 {
            assert_eq!(v.sel.as_ref(), Some(&first), "those who need you first");
        }
        seen.insert(v.sel.clone().unwrap());
    }
    assert_eq!(seen.len(), n);
    // a key of your own: it stays where you are for a while
    v.play.touch();
    press(&mut v, '2');
    let mine = v.sel.clone();
    at(&mut v, (120, 37, false), t + VISIT * 2.0, false);
    at(&mut v, (120, 37, false), t + VISIT * 3.0, false);
    assert_eq!(v.sel, mine);
    at(&mut v, (120, 37, false), t + VISIT * 2.0 + QUIET + 1.0, false);
    assert_ne!(v.sel, mine, "and goes on");
    press(&mut v, 't');
    assert!(v.sel.is_none() && v.play.tour.is_none());
}

#[test]
fn what_is_clicked_is_what_is_there() {
    for look in [HD, (200, 53, false), (120, 37, true)] {
        let mut v = View::default();
        at(&mut v, look, 30.0, false);
        let all = v.live.things();
        for what in [Thing::Kiln(0), Thing::Kiln(11), Thing::Hour(9), Thing::Flask, Thing::Vein, Thing::Cistern, Thing::Gems, Thing::Whistle] {
            let (x, y) = cell(&v, what);
            assert_eq!(thing(&v, x, y).map(|t| t.0), Some(what), "{look:?}");
        }
        // none is off the picture, or under the words of another
        let (w, h) = (v.art.w / v.art.pxc * 2, v.art.h / v.art.pyr * 4);
        assert!(all.iter().all(|(_, r)| r.0 >= 0 && r.1 >= 0 && r.2 <= w + 1 && r.3 <= h + 1 && r.0 < r.2 && r.1 < r.3), "{look:?}: {all:?}");
    }
}

/// On a machine with more cores than the line has room for, each kiln says whose it is, and all
/// the cores are somewhere; one kind of core goes without its name.
#[test]
fn shared_kilns_say_which_cores_they_burn_for() {
    let c = crowd(T0 + 30.0);
    let area = Rect { x: 0, y: 0, width: 200, height: 53 };
    let pal = Palette { truecolor: true, light: false };
    let frame = |v: &mut View, (p, e): (usize, usize), t: f64| {
        let mut buf = Buffer::empty(area);
        let mut inp = inputs(&c, T0 + t, (true, true), t);
        inp.mach.cores = (0..p + e).map(|i| (i < p, if i < 4 { i as f32 * 0.2 } else { 0.5 })).collect();
        draw(&mut Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 }, &inp, v);
        words(&buf)
    };
    for (n, foot, first) in
        [((128, 0), "128 cores · 4 a kiln", " cores 1–4 "), ((96, 32), "96P 32E · 4 a kiln", "performance cores 1–4 "), ((4, 0), "4 cores", " core 1 ")]
    {
        let mut v = View::default();
        let page = frame(&mut v, n, 30.0);
        assert!(page.contains(foot), "{page}");
        let (x, y) = cell(&v, Thing::Kiln(0));
        hover(&mut v, x, y);
        frame(&mut v, n, 30.5);
        let page = frame(&mut v, n, 31.0);
        assert!(page.contains(first), "{first}: {page}");
        assert_eq!(page.contains("performance"), n.1 > 0);
        assert!(n.0 < 9 || page.contains("30%"), "their mean: {page}");
        // the machine changes under it: another kiln line, and no panic
        frame(&mut v, (2, 0), 32.0);
        assert_eq!(v.live.things().iter().filter(|t| matches!(t.0, Thing::Kiln(_))).count(), 2);
    }
}

#[test]
fn a_kiln_says_its_load_and_takes_a_log() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, false);
    let (x, y) = cell(&v, Thing::Kiln(2));
    // pointing: after a moment
    assert!(hover(&mut v, x, y) && !hover(&mut v, x, y), "said once");
    assert!(!words(&at(&mut v, HD, 30.05, false)).contains("core 3"));
    at(&mut v, HD, 30.5, false);
    let page = words(&at(&mut v, HD, 31.0, false));
    assert!(page.contains("performance core 3") && page.contains("python3.12"), "{page}");
    hover(&mut v, 1, 1);
    assert!(!words(&at(&mut v, HD, 31.1, false)).contains("core 3"));
    // a click pins it, and feeds the fire
    assert!(click(&mut v, x, y));
    at(&mut v, HD, 31.2, false);
    assert!(words(&at(&mut v, HD, 32.0, false)).contains("performance core 3"));
    assert_eq!(v.live.play.shows.len(), 1);
    key(&mut v, KeyCode::Esc);
    assert!(!words(&at(&mut v, HD, 35.0, false)).contains("core 3"));
    assert!(v.live.play.shows.is_empty());
}

#[test]
fn the_days_hours_and_the_rooms_say_what_is_in_them() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, false);
    for (what, has) in
        [(Thing::Hour(9), "09:00 to 10:00"), (Thing::Vein, "memory"), (Thing::Cistern, "swap"), (Thing::Gems, "graphics"), (Thing::Flask, "today")]
    {
        let (x, y) = cell(&v, what);
        click(&mut v, x, y);
        at(&mut v, HD, 30.1, false);
        let page = words(&at(&mut v, HD, 31.0, false));
        assert!(page.contains(has), "{what:?}: {page}");
        assert!(click(&mut v, x, y) || v.sel.is_none());
        // (it goes, and what it hung over can be clicked again)
        at(&mut v, HD, 31.1, false);
    }
}

/// What hangs over the scene hides no one's face, nor how many need you.
#[test]
fn no_board_hangs_over_a_face() {
    for look in [HD, (200, 53, false), (120, 37, true)] {
        let mut v = View::default();
        at(&mut v, look, 30.0, false);
        let clear = |v: &View, t: f64, what: &str| {
            let hung = v.play.hung();
            assert_eq!(hung.len(), 1, "{look:?}: {what}");
            let b = plaques::px_of(&hung[0]);
            let meets = |r: [i32; 4]| r[0] < b[2] && b[0] < r[2] && r[1] < b[3] && b[1] < r[3];
            assert!(b[0] >= 0 && b[2] <= look.0 as i32 * 2 && b[3] <= (look.1 as i32 - 1) * 4, "{look:?}: {what}: {b:?} is off the picture");
            for id in &v.cabinet {
                let Some((x, y, hw, tall)) = v.live.body(id, t) else { continue };
                let face = [x - hw, y - tall, x + hw, y].map(|q| q.round() as i32);
                assert!(!meets([face[0], face[1], face[2], face[3] - 3]), "{look:?}: {what} over {id}: {b:?}, {face:?}");
            }
            assert!(!v.live.keep.iter().any(|k| k[3] - k[1] >= 8 && meets(*k)), "{look:?}: {what} over the porch's sign");
        };
        let all = v.live.things();
        let asks = all.iter().filter(|q| !matches!(q.0, Thing::Bell | Thing::Whistle | Thing::Spring | Thing::Lamp(_)));
        for (n, &(what, place)) in asks.enumerate().filter(|q| q.0 % 4 == 0) {
            let t = 31.0 + n as f64 * 0.01;
            v.play.pinned = Some((what, place, 30.0));
            at(&mut v, look, t, false);
            clear(&v, t, &format!("{what:?}"));
        }
        v.play.pinned = None;
        press(&mut v, '?');
        at(&mut v, look, 32.0, false);
        at(&mut v, look, 33.0, false);
        clear(&v, 33.0, "the board of keys");
    }
}

#[test]
fn bell_whistle_pat_and_ducks_play_out() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, false);
    assert!(matches!(press(&mut v, ' '), Key::Flash(_)), "nobody to pat");
    press(&mut v, '1');
    for c in [' ', 'b', 'e', 'd', 'd'] {
        press(&mut v, c);
        press(&mut v, if c == 'd' { '0' } else { c });
    }
    at(&mut v, HD, 30.1, false);
    assert_eq!(v.live.play.shows.len(), 4, "a bell, a whistle, two ducks (a key held does not begin them again)");
    let waving = v.live.play.who.iter().filter(|w| matches!(w.1, Bit::Wave(_))).count();
    assert_eq!(waving, v.tickets.len(), "all who wait look up");
    at(&mut v, HD, 36.0, false);
    assert!(v.live.play.who.is_empty());
    at(&mut v, HD, 31.0 + DUCK, false);
    assert!(v.live.play.shows.is_empty(), "and it is as it was");
}

#[test]
fn calm_shows_each_act_as_one_still_picture() {
    let mut v = View::default();
    at(&mut v, HD, 30.0, true);
    let rest = v.art.px.clone();
    script(&mut v, "1:b: ");
    v.sel = None;
    at(&mut v, HD, 30.5, true);
    let one = v.art.px.clone();
    assert!(one != rest, "it shows");
    at(&mut v, HD, 31.0, true);
    assert!(v.art.px == one, "still");
    at(&mut v, HD, 40.0, true);
    assert!(v.art.px == rest, "and gone");
}

/// The picture just taken, held up over the scene, has no words on it: not those of an island's sign
/// behind it either.
#[test]
fn nothing_is_written_on_the_picture() {
    const LOOK: Look = (128, 72, true);
    let mut v = View::default();
    at(&mut v, LOOK, 30.0, false);
    v.play.card = Some(Card { t0: 30.0, ..small(&v.art, 64) });
    let buf = at(&mut v, LOOK, 32.0, false);
    let (r, pic) = (v.play.hung()[0], v.art_at.unwrap());
    let on: String = (r.y..r.y + r.height).flat_map(|y| (r.x..r.x + r.width).map(move |x| (pic.x + x, pic.y + y))).map(|c| buf[c].symbol()).collect();
    assert!(on.trim().is_empty(), "{r:?}: {on}");
}

#[test]
fn a_picture_is_the_scene_without_its_words() {
    let dir = std::env::temp_dir().join(format!("rootop-play-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = |n: usize| Film { n, next: 0.0, each: 0.1, size: (4, 2), hd: true, frames: vec![vec![pack([10.0, 200.0, 90.0]); 8]; n] };
    for (n, head) in [(1, b"\x89PNG".as_slice()), (3, b"GIF89a")] {
        let path = dir.join(format!("p{n}"));
        develop_to(&f(n), &path).unwrap();
        assert!(std::fs::read(&path).unwrap().starts_with(head));
    }
    std::fs::remove_dir_all(&dir).unwrap();
    let c = unpack(pack([10.0, 200.0, 90.0]));
    assert!(c.iter().zip([10.0, 200.0, 90.0]).all(|(a, b)| (*a as f32 - b).abs() < 9.0));
}

#[test]
fn the_board_of_keys_fits_and_closes() {
    for look in [HD, (200, 53, false), (120, 37, true)] {
        let mut v = View::default();
        at(&mut v, look, 30.0, false);
        press(&mut v, '?');
        at(&mut v, look, 30.1, false);
        let page = words(&at(&mut v, look, 31.0, false));
        for s in ["who and what", "put off who waits", "islands, or the garden", "pat the one you picked", "any key closes"] {
            assert!(page.contains(s), "{look:?}: {s}: {page}");
        }
        press(&mut v, '?');
        at(&mut v, look, 31.1, false);
        assert!(!words(&at(&mut v, look, 32.0, false)).contains("any key closes"));
    }
}

/// A picture is named after the day and the time it was taken, here.
#[test]
fn a_picture_is_named_after_its_day() {
    // (noon on 15 December in UTC: December everywhere)
    for (film, kind) in [(false, "png"), (true, "gif")] {
        let name = file_name(1_797_336_007.0, film);
        assert!(name.starts_with("rootworks-2026-12-1") && name.ends_with(&format!("07.{kind}")), "{name}");
    }
}
