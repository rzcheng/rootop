//! The Works in a small window: the rooms from 80x14, 51x24 or 40x33 (a terminal's size; the view has
//! two rows less), text under that, and nothing cut or lost on the way.

use super::super::*;
use super::{Crowd, T0, crowd, frame, frame_full, rows_of, sky, words_are_clear};

/// A made-up crowd of `n`, `waiting` of them on you.
fn some(n: usize, waiting: usize) -> Crowd {
    let mut q = demo::crowd(T0 + 30.0);
    demo::set_agents(&mut q, n);
    demo::set_waiters(&mut q.0, waiting.min(n), T0 + 30.0);
    Crowd { s: q.0, p: q.1, m: q.2, t: q.3 }
}

/// The view's cells in a terminal of `w` x `h`.
fn body(w: u16, h: u16) -> (u16, u16) {
    (w, h - 2)
}

/// The rooms show from the sizes the page and the docs name, and not a row or a column under.
#[test]
fn the_rooms_start_at_the_sizes_we_say() {
    let rooms = |w, h| scene_size(body(w, h).0, body(w, h).1, None).map(|z| z.rooms());
    for ((w, h), n) in [
        ((80, 14), 3),
        ((51, 24), 3),
        ((58, 23), 4),
        ((40, 33), 3),
        ((80, 24), 6),
        ((60, 50), 8),
        ((100, 30), 6),
        ((120, 20), 4),
        ((119, 60), 9),
        ((120, 38), 7),
    ] {
        assert_eq!(rooms(w, h), Some(n), "{w}x{h}");
    }
    for (w, h) in [(78, 14), (80, 13), (51, 23), (50, 24), (58, 22), (40, 32)] {
        assert_eq!(rooms(w, h), None, "{w}x{h}");
    }
}

/// At a spread of small sizes, either density: no word is cut by an edge, on another or on a face;
/// everyone is in a room or counted on the list's plank; everyone is in the open list.
#[test]
fn a_small_window_cuts_nothing_and_loses_no_one() {
    for (w, h) in [(80, 14), (80, 24), (100, 30), (60, 50), (120, 20), (40, 33), (51, 24), (72, 40), (119, 37), (160, 24), (90, 60)] {
        let size = body(w, h);
        for hd in [false, true] {
            for (n, waiting) in [(3, 1), (12, 2), (30, 6)] {
                let c = some(n, waiting);
                let at = format!("{w}x{h} hd={hd} {n} agents");
                let mut v = View::default();
                words_are_clear(&c, &mut v, size, hd, 30.0, &at);
                let text = rows_of(&frame(&c, &mut v, size, (true, hd), 30.0)).join("\n");
                let hid = v.cabinet.len() - v.spots.len();
                assert!(!v.spots.is_empty(), "{at}: nobody in the rooms");
                // (a window with a sky for it has the whole list there)
                if !text.contains("o all") || w >= 84 {
                    assert!(hid == 0 || text.contains("more"), "{at}: {hid} are nowhere\n{text}");
                } else {
                    assert!(hid == 0 || text.contains(&format!("+{hid} more")), "{at}: {hid} are nowhere\n{text}");
                }
                // the open list, page after page
                key(&mut v, KeyCode::Char('o'));
                let mut seen = std::collections::HashSet::new();
                for _ in 0..n + 1 {
                    frame(&c, &mut v, size, (true, hd), 30.0);
                    seen.extend(v.hits.iter().map(|h| h.1.clone()));
                    key(&mut v, KeyCode::Down);
                }
                assert_eq!(seen.len(), n, "{at}: the open list");
            }
        }
    }
}

/// The picked one's card fits any small window, says who it is, and never hides them.
#[test]
fn a_small_card_leaves_the_picked_one_in_sight() {
    let c = crowd(T0 + 30.0);
    for (w, h) in [(80, 14), (80, 24), (60, 50), (40, 33), (110, 24)] {
        let mut v = View::default();
        let size = body(w, h);
        frame(&c, &mut v, size, (true, false), 30.0);
        for (id, _, _) in v.spots.clone() {
            v.sel = Some(id.clone());
            let text = rows_of(&frame(&c, &mut v, size, (true, false), 30.0)).join("\n");
            let r = v.slip.as_ref().expect("a card").2;
            assert!(r.x + r.width <= size.0 && r.y + r.height < size.1, "{w}x{h}: {r:?}");
            assert!(text.contains("its page"), "{w}x{h}: the card's keys\n{text}");
            let (x, y, _, tall) = v.live.body(&id, 30.0).unwrap();
            let face = [x as i32 - 3, (y - tall) as i32 + 3, x as i32 + 3, (y - tall) as i32 + 9];
            assert!(!plaques::meet(face, plaques::px_of(&r)), "{w}x{h}: {id} is under its card");
        }
    }
}

/// Any size a terminal can have, with any board up, never panics, and what is drawn is only this
/// size's: the same picture as in a window that was never another size.
#[test]
fn any_size_draws_and_a_resize_leaves_nothing() {
    let c = crowd(T0 + 30.0);
    let keys = ["", "1", "o", ":?~3;", ":/fi;", "1z", ":w", "A", "o1d", "^20,8;~3;"];
    let mut v = View::default();
    let mut n = 0;
    for w in (40..=132).step_by(6) {
        for h in (6..=62).step_by(3) {
            let hd = (w / 2 + h) % 2 == 0;
            // (one window goes through all of them, another starts at this size)
            v.all = false;
            script(&mut v, "xxx");
            script(&mut v, keys[n % keys.len()]);
            let garden = sky(w, h, hd);
            frame_full(&c, &mut v, (w, h), hd, 30.0 + n as f64 * 0.1, garden.as_ref(), 1.0);
            script(&mut v, "xxx");
            n += 1;
        }
    }
    // (other rooms: everyone starts over, as in a new window)
    for (a, b) in [((60, 48), (80, 22)), ((200, 53), (80, 22)), ((80, 22), (120, 36)), ((50, 16), (80, 22)), ((80, 22), (50, 16))] {
        let [mut v, mut fresh] = [View::default(), View::default()];
        frame(&c, &mut v, a, (true, true), 30.0);
        for v in [&mut v, &mut fresh] {
            frame(&c, v, b, (true, true), 30.0);
        }
        let [got, want] = [&mut v, &mut fresh].map(|v| rows_of(&frame(&c, v, b, (true, true), 33.0)));
        assert_eq!(got[1..], want[1..], "{a:?} to {b:?}");
        assert_eq!((v.art_at, v.spots.len()), (fresh.art_at, fresh.spots.len()), "{a:?} to {b:?}");
    }
    // (the same rooms, wider or narrower: as many are in them, and the names still fit)
    for (a, b) in [((80, 22), (100, 28)), ((100, 28), (80, 22))] {
        let [mut v, mut fresh] = [View::default(), View::default()];
        frame(&c, &mut v, a, (true, true), 30.0);
        frame(&c, &mut v, b, (true, true), 30.0);
        frame(&c, &mut fresh, b, (true, true), 30.0);
        words_are_clear(&c, &mut v, b, true, 33.0, &format!("{a:?} to {b:?}"));
        assert_eq!(v.spots.len(), fresh.spots.len(), "{a:?} to {b:?}");
    }
}

/// Under the rooms' sizes, and without graphics, the page has a line for as many as there is height
/// for, and says how many more there are; the arrows bring the others up.
#[test]
fn the_text_page_names_who_is_at_what() {
    let c = crowd(T0 + 30.0);
    for (w, h, look) in [(60, 20, (true, true)), (40, 16, (true, false)), (80, 24, (false, false)), (50, 30, (true, false))] {
        let mut v = View::default();
        let size = body(w, h);
        let text = rows_of(&frame(&c, &mut v, size, look, 30.0)).join("\n");
        assert!(v.art_at.is_none() && text.contains("AGENTS") && text.contains("more · ↑↓"), "{w}x{h}:\n{text}");
        assert!(text.contains("quiet") || text.contains("thinking"), "{w}x{h}: what they do\n{text}");
        for id in v.cabinet.clone() {
            v.sel = Some(id.clone());
            frame(&c, &mut v, size, look, 30.0);
            // (more tickets wait than the page numbers: those are under "+N more")
            let ticket = v.tickets.contains(&id);
            assert!(ticket || v.hits.iter().any(|q| q.1 == id), "{w}x{h}: {id} is picked and out of sight");
        }
    }
}
