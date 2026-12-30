//! The week scene's tests: the facts, the geometry, and the whole app playing it.
use super::*;
use crate::ui::garden::motion_tests::pops;
use crate::ui::golden::when_at;
use crate::ui::scenes::{Data, Out, Sc, faults, play_with, setup};
use crate::ui::views;

/// A page whose last days (oldest first, today last) are `days`; every day's tokens fall evenly
/// on its 24 hours.
fn page(days: &[Option<u64>], now: f64) -> Page {
    let mut p = Page { today: crate::tokens::util::Days::new().of(now), ..Default::default() };
    p.day.year = days.to_vec();
    p.hours = vec![[0; 24]; 30];
    for (row, v) in p.hours.iter_mut().rev().zip(days.iter().rev()) {
        *row = [v.unwrap_or(0) / 24; 24];
    }
    p.wins[1].projects = vec![("demo-lab".into(), 700), ("web-app".into(), 300)];
    p
}
fn read_at(p: &Page, now: f64) -> Facts {
    let mut f = Facts::default();
    f.read(&Source { reader: true, agents: true, page: Some(p), now });
    f
}
const LOOKS: [Look; 3] = [Look::Half, Look::Std, Look::Hd];
const M: u64 = 1_000_000;

// ---------------------------------------------------------------- the facts
#[test]
fn facts_tell_no_data_from_no_tokens() {
    let now = when_at(13.0);
    let state = |reader, agents, page: Option<&Page>| {
        let mut f = Facts::default();
        f.read(&Source { reader, agents, page, now });
        (f.state, f.days)
    };
    let empty = Page::default();
    assert_eq!(state(false, true, Some(&empty)), (State::Off, [None; 7]));
    assert_eq!(state(true, true, None), (State::Reading, [None; 7]));
    assert_eq!(state(true, false, Some(&empty)), (State::NoAgents, [None; 7]));
    assert_eq!(state(true, true, Some(&empty)), (State::NoTokens, [None; 7]));
    let zeros = page(&[Some(0); 20], now);
    assert_eq!(state(true, false, Some(&zeros)), (State::NoAgents, [Some(0); 7]));
    // five days known, one of them without tokens
    let p = page(&[Some(3 * M), Some(0), Some(M), Some(2 * M), Some(M)], now);
    let f = read_at(&p, now);
    assert_eq!(f.state, State::Known);
    assert_eq!(f.days, [None, None, Some(3 * M), Some(0), Some(M), Some(2 * M), Some(M)]);
    assert_eq!((f.prev, f.change), ([None; 7], None));
    let k = Key::new(&f, Geo::new(160, 18, Look::Std), false);
    assert_eq!(&k.len[..4], &[UNKNOWN, UNKNOWN, k.geo.room as i16, BARE]);
    // nothing is claimed about a day before the logs are read
    let k = Key::new(&Facts { state: State::Reading, ..Default::default() }, k.geo, false);
    assert_eq!(k.len, [GRASS; 7]);
}

#[test]
fn the_change_compares_the_same_time_of_day() {
    // two equal weeks, today as far as the clock is
    let day = 24 * M;
    let at = |hour: f64| {
        let now = when_at(hour);
        let mut d = vec![Some(day); 14];
        d[13] = Some((day as f64 * hour / 24.0) as u64);
        read_at(&page(&d, now), now).change
    };
    assert_eq!((at(9.0), at(23.0)), (Some(0), Some(0)));
    let now = when_at(13.0);
    assert_eq!(read_at(&page(&[Some(day); 13], now), now).change, None, "13 days are not two weeks");
    let mut p = page(&[Some(day); 14], now);
    p.hours[30 - 8] = [0; 24];
    assert_eq!(read_at(&p, now).change, None, "that day's hours are gone");
    p.hours.clear();
    assert_eq!(read_at(&p, now).change, None);
    // a page some seconds old: no jump over the hour, no claim over midnight
    let base = when_at(14.0);
    let p = page(&[Some(day); 14], base - 30.0);
    let (a, b) = (read_at(&p, base - 10.0).change.unwrap(), read_at(&p, base + 5.0).change.unwrap());
    assert!((a - b).abs() <= 1, "{a} then {b}");
    let late = when_at(23.995);
    let p = page(&[Some(day); 14], late);
    assert!(read_at(&p, late).change.is_some());
    assert_eq!(read_at(&p, late + 25.0).change, None);
}

#[test]
fn best_top_and_busy_hold_at_the_edge() {
    let now = when_at(13.0);
    let mut d = [Some(M); 14];
    (d[9], d[11]) = (Some(5 * M), Some(5 * M));
    assert_eq!(read_at(&page(&d, now), now).best, Some(4), "a tie goes to the later day");
    let mut one = [Some(0); 14];
    one[10] = Some(M);
    let f = read_at(&page(&one, now), now);
    assert_eq!((f.best, f.busy), (None, None), "one day is no contest");

    // the project on show gives way at 2% of the week, the hours at 5%
    let mut p = page(&d, now);
    let mut f = read_at(&p, now);
    let read = |f: &mut Facts, p: &Page| f.read(&Source { reader: true, agents: true, page: Some(p), now });
    p.wins[1].projects = vec![("web-app".into(), 505), ("demo-lab".into(), 495)];
    read(&mut f, &p);
    assert_eq!(f.top, Some(("demo-lab".into(), 50)));
    p.wins[1].projects = vec![("web-app".into(), 515), ("demo-lab".into(), 485)];
    read(&mut f, &p);
    assert_eq!(f.top, Some(("web-app".into(), 52)));
    let hours = |ten: u64| {
        let mut h = [0u64; 24];
        (h[4], h[10]) = (1000, ten);
        vec![h; 30]
    };
    p.hours = hours(900);
    f.busy = None;
    read(&mut f, &p);
    let first = f.busy.unwrap();
    assert!((2..=4).contains(&first));
    p.hours = hours(1040);
    read(&mut f, &p);
    assert_eq!(f.busy, Some(first));
    p.hours = hours(1060);
    read(&mut f, &p);
    assert!((8..=10).contains(&f.busy.unwrap()));

    // the percent on show holds within 0.7
    let mut p = page(&[Some(24 * M); 14], now);
    let raw = |p: &Page| {
        let mut f = Facts { days: std::array::from_fn(|k| p.day.year[7 + k]), prev: std::array::from_fn(|k| p.day.year[k]), ..Default::default() };
        f.today = p.today;
        super::change(&f, p, now).unwrap()
    };
    let mut f = read_at(&p, now);
    let c = f.change.unwrap();
    let per = raw(&p);
    let week = 156.0 * M as f64; // (about the week before, up to 13:00)
    p.day.year[13] = Some((24.0 * M as f64 + (c as f64 + 0.6 - per) / 100.0 * week) as u64);
    assert!((raw(&p) - c as f64) > 0.5);
    read(&mut f, &p);
    assert_eq!(f.change, Some(c));
    p.day.year[13] = Some((24.0 * M as f64 + (c as f64 + 0.9 - per) / 100.0 * week) as u64);
    read(&mut f, &p);
    assert_eq!(f.change, Some(c + 1));
}

#[test]
fn weekdays_are_right() {
    assert_eq!((weekday(0), weekday(3), weekday(4), weekday(-1)), ("Thu", "Sun", "Mon", "Wed"));
}

#[test]
fn the_line_on_top_drops_whole_parts() {
    let f = Facts {
        state: State::Known,
        days: [Some(M); 7],
        change: Some(12),
        top: Some(("a-project-with-a-long-name".into(), 76)),
        busy: Some(10),
        ..Default::default()
    };
    let l = headline(&f, 160);
    assert_eq!(l, "7.0M tokens in 7 days · +12% on the week before · a-project-with-a-… 76% · busiest 10:00-13:00");
    assert_eq!(headline(&f, 60), "7.0M tokens in 7 days · +12% on the week before");
    assert_eq!(headline(&f, 40), "7.0M in 7 days");
    // the first days with rootop: the line names as many days as it adds up
    let first = |days, cols| headline(&Facts { state: State::Known, days, ..Default::default() }, cols);
    let one = [None, None, None, None, None, None, Some(M)];
    assert_eq!((first(one, 160), first(one, 40)), ("1.0M tokens in 1 day".into(), "1.0M in 1 day".into()));
    assert_eq!(first([None, None, None, Some(M), Some(0), Some(M), Some(M)], 160), "3.0M tokens in 4 days");
    let c = |change, top: &str| headline(&Facts { change: Some(change), top: Some((top.into(), 62)), busy: None, ..f.clone() }, 160);
    assert!(c(0, "").ends_with("· same as the week before"));
    assert!(c(1100, "x").contains("· x12 the week before ·"));
    assert!(c(-8, "other").ends_with("−8% on the week before · outside your projects 62%"));
}

// ---------------------------------------------------------------- the geometry
fn known(days: [Option<u64>; 7], prev: [Option<u64>; 7]) -> Facts {
    Facts { state: State::Known, days, prev, best: Some(1), ..Default::default() }
}

#[test]
fn stems_are_linear_from_zero() {
    for look in LOOKS {
        let rows = if look == Look::Half { 18 } else { 14 };
        let g = Geo::new(160, rows, look);
        let k = Key::new(&known([Some(M), Some(2 * M), Some(M / 2), Some(1), None, Some(0), Some(M)], [Some(M); 7]), g, false);
        assert_eq!(k.len[1] as i32, g.room);
        assert!((k.len[0] * 2 - k.len[1]).abs() <= 1 && (k.len[2] * 4 - k.len[1]).abs() <= 2, "{look:?} {:?}", k.len);
        assert_eq!(k.prev[0], k.len[0], "one scale for both weeks");
        assert!(g.g - g.room - 2 * g.r > g.t, "the biggest head stays under the words");
        // a day of a thousand times the others leaves them a head on the soil
        let k = Key::new(&known([Some(1000 * M), Some(M), Some(M), None, None, None, Some(M)], [None; 7]), g, false);
        assert_eq!(k.len[1], 0);
        let up = |dabs: &[Dab], key: &Key| {
            let mut cv = Canvas::new(g.w, g.h);
            plants(&mut Brush::new(&mut cv, false), key, dabs, f64::INFINITY);
            let x = g.cx(1) + g.sx;
            (0..g.g).filter(|y| cv.get(x, *y) != [0.0; 3]).count() as i32
        };
        assert!(up(&opening(g.r, false), &k) > 2 * g.r, "{look:?}: a head still shows");
    }
}

/// The leaves of a grown plant are whole, and clear of its head and its ribbon.
#[test]
fn leaves_are_whole_at_every_length() {
    for look in [Look::Std, Look::Hd] {
        for rows in [9, 18] {
            let g = Geo::new(160, rows, look);
            let dabs = opening(g.r, false);
            let mut pairs = 0;
            for len in 0..=g.room {
                for best in [7, 1] {
                    let mut k = Key { geo: g, flat: false, len: [BARE; 7], prev: [UNKNOWN; 7], best };
                    k.len[1] = len as i16;
                    let what = format!("{look:?} {rows} rows, {len} px, best {best}");
                    let mut cv = Canvas::new(g.w, g.h);
                    plants(&mut Brush::new(&mut cv, false), &k, &dabs, f64::INFINITY);
                    let x = g.cx(1) + g.sx;
                    let (near, far) = if look == Look::Hd { (3, 8) } else { (1, 2) };
                    // (left and right of the stem, from the head's foot down)
                    let foot = g.g - len + 1;
                    let px = |c: Rgb, sides: &[i32]| -> Vec<i32> {
                        (foot..g.g)
                            .flat_map(|y| (near..=far).map(move |d| (y, d)))
                            .filter(|(y, d)| sides.iter().any(|s| cv.get(x + s * d + i32::from(*s < 0 && near == 3), *y) == c))
                            .map(|p| p.0)
                            .collect()
                    };
                    let (left, right) = (px(LEAF_C, &[-1]), px(if look == Look::Hd { LEAF_C } else { CALYX }, &[1]));
                    let whole = if look == Look::Hd { 11 } else { 2 };
                    match k.leaves(1) {
                        Some(_) => {
                            pairs += 1;
                            assert_eq!((left.len(), right.len()), (whole, whole), "{what}");
                        }
                        None => assert_eq!((left.len(), right.len()), (0, 0), "{what}"),
                    }
                    if best == 1 && g.ribbon(len) {
                        let bow = px(RIBBON, &[-1, 1]);
                        assert!(!bow.is_empty(), "{what}");
                        let top = left.iter().chain(&right).min();
                        assert!(top.is_none_or(|t| *t > bow.iter().max().unwrap() + 1), "{what}: the ribbon lies on a leaf");
                    }
                }
            }
            assert!(pairs > 0, "{look:?} {rows}");
        }
    }
}

#[test]
fn plots_fit_at_every_size() {
    for look in LOOKS {
        for rows in 6..=24 {
            if rows * if look == Look::Half { 2 } else { 4 } < 24 {
                continue;
            }
            for cols in 40..=300 {
                let g = Geo::new(cols, rows, look);
                let what = format!("{look:?} {cols}x{rows}: {g:?}");
                assert!(g.t > g.ch && g.g < g.h && g.room >= 1, "{what}");
                // (the words' own rows hold no plant)
                assert!(g.g + g.dep <= g.h, "{what}");
                let edge = i32::from(g.r >= 2);
                // what one plot may paint, from its middle
                let mut l = g.sx - g.r - edge;
                let mut r = g.sx + g.r + edge;
                let bow = match (look, g.ghost) {
                    (Look::Hd, _) => (-5, 6),
                    (_, None) => (-1, 1),
                    (Look::Half, _) => (-2, 2),
                    _ => (-3, 3),
                };
                (l, r) = (l.min(g.sx + bow.0), r.max(g.sx + bow.1));
                if let Some((x, gr)) = g.ghost {
                    assert!(x - gr > r, "the pale ring touches the head: {what}");
                    r = r.max(x + gr + i32::from(look == Look::Hd));
                }
                (l, r) = (l.min(-g.hw), r.max(g.hw));
                assert!(r - l < g.pitch + 1, "{what}: {l}..{r}");
                assert!(g.cx(0) + l >= 0 && g.cx(6) + r < g.w, "{what}");
                // the labels keep a cell between them
                for i in 0..6 {
                    let widest = if !g.amounts {
                        3
                    } else if g.pc >= 8 {
                        7
                    } else {
                        5
                    };
                    assert!(g.col(i, widest) + widest < g.col(i + 1, widest) + i32::from(g.pc == widest), "{what}");
                }
                assert!(g.col(0, 3) >= 0 && g.col(6, 5) + 5 <= cols + 1, "{what}");
            }
        }
    }
}

#[test]
fn sprites_are_square() {
    for r in [1, 2, 3, 4, 6] {
        let n = 2 * r as usize + 1;
        let (a, b) = heads(r);
        for art in [a, b] {
            assert_eq!(art.len(), n, "r {r}");
            assert!(art.iter().all(|l| l.len() == n && l.chars().all(|c| c == '.' || ink(c).is_some())), "r {r}: {art:?}");
        }
    }
}

/// Honey means tokens here as everywhere; nothing else wears a colour that carries data.
#[test]
fn its_colours_carry_no_other_data() {
    for c in [PALE, RIBBON, KNOT, STAKE, PLATE, RIDGE, HILL, GRASS_LIP, TILLED, SOIL, STEM_C, LEAF_C, CALYX, CORE, SKY[0], SKY[1], SKY[2], SKY[3]] {
        let (n, d) = super::super::tests::nearest_data(c);
        assert!(d >= 30.0, "{c:?} is {d} from {n}");
    }
}

// ---------------------------------------------------------------- the whole app
fn press(app: &mut App, c: char) {
    app.key(KeyCode::Char(c), KeyModifiers::NONE);
}
fn wk(app: &App) -> &Week {
    &app.garden.extras.week
}
fn copy(cv: &Canvas) -> Canvas {
    let mut c = Canvas::new(1, 1);
    (c.w, c.h, c.pxc, c.pyr, c.px) = (cv.w, cv.h, cv.pxc, cv.pyr, cv.px.clone());
    c
}
/// Play `sc`, doing `act(app, t)` before each frame; the worst pop from `from` on.
fn worst_pop(sc: &Sc, fps: f64, from: f64, act: &mut dyn FnMut(&mut App, f64)) -> (usize, f64) {
    let mut last: Option<Canvas> = None;
    let mut worst = (0, 0.0);
    play_with(sc, fps, &mut |app, k| act(app, k as f64 / fps), &mut |app, _, k| {
        let t = k as f64 / fps;
        if t < from - 0.5 {
            return;
        }
        if let Some(a) = &last
            && t >= from
        {
            for (n, _) in pops(a, &app.cv) {
                if n > worst.0 {
                    worst = (n, t);
                }
            }
        }
        last = Some(copy(&app.cv));
    });
    worst
}
/// Does frame `k` at `fps` stand at time `t`?
fn is(t: f64, at: f64) -> bool {
    (t - at).abs() < 1e-6
}

#[test]
fn the_week_opens_and_closes_without_a_pop() {
    for (cols, rows, out, level) in [(160, 44, Out::Kitty, 0), (80, 24, Out::Blocks, 3), (160, 44, Out::Hd, 1)] {
        for fps in [16.0, 24.0] {
            // (a second past the closing, not more: HD's own small acts pop too, at 10.5 s here,
            // with or without the week)
            let sc = Sc { at: 10.0, level: Some(level), ..Sc::new(cols, rows, out, 3) };
            let worst = worst_pop(&sc, fps, 5.0, &mut |app, t| {
                if is(t, 5.0) || is(t, 9.0) {
                    press(app, 'v');
                    assert_eq!(wk(app).on, is(t, 5.0));
                }
            });
            assert!(worst.0 < 20, "{} at {fps} fps: {worst:?}", sc.name());
        }
        // closed while it grows, and opened again at once
        let sc = Sc { at: 8.0, level: Some(level), ..Sc::new(cols, rows, out, 3) };
        let worst = worst_pop(&sc, 16.0, 5.0, &mut |app, t| {
            if is(t, 5.0) || is(t, 6.0) || is(t, 6.1875) {
                press(app, 'v');
            }
        });
        assert!(worst.0 < 20, "{} reopened: {worst:?}", sc.name());
    }
}

#[test]
fn the_week_is_still() {
    for out in [Out::Blocks, Out::Kitty, Out::Hd] {
        // grown, faded in and at rest: the same px in every frame, and nothing painted
        let sc = Sc { at: 8.0, ..Sc::new(120, 40, out, 3) };
        let mut last: Option<Vec<Rgb>> = None;
        play_with(
            &sc,
            16.0,
            &mut |app, k| {
                if k == 32 {
                    press(app, 'v');
                }
            },
            &mut |app, _, k| {
                if k as f64 >= 32.0 + 16.0 * 4.0 {
                    assert!(wk(app).settled() && !app.garden_moves(), "{out:?} frame {k}");
                    assert!(last.as_ref().is_none_or(|l| *l == app.cv.px), "{out:?} frame {k}");
                    last = Some(app.cv.px.clone());
                }
            },
        );
        assert!(last.is_some());
        // calm: the first frame is the grown one
        let sc = Sc { at: 4.0, calm: true, ..Sc::new(120, 40, out, 3) };
        play_with(
            &sc,
            4.0,
            &mut |app, k| {
                if k == 8 {
                    press(app, 'v');
                }
            },
            &mut |app, _, k| {
                if k >= 8 {
                    assert!(wk(app).settled(), "{out:?} frame {k}");
                    assert_eq!(app.cv.px, wk(app).full);
                }
            },
        );
    }
    // calm on and off again while it grows never shortens a stem
    let sc = Sc { at: 5.0, ..Sc::new(120, 40, Out::Kitty, 3) };
    play_with(
        &sc,
        16.0,
        &mut |app, k| match k {
            32 => press(app, 'v'),
            48 | 56 => press(app, 'z'),
            _ => {}
        },
        &mut |app, _, k| {
            if k >= 48 {
                assert_eq!(wk(app).grow_t0, LONG_AGO, "frame {k}");
            }
        },
    );
}

#[test]
fn the_week_draws_in_every_look_and_size() {
    let sizes = [(1, 1), (2, 40), (200, 2), (39, 8), (40, 7), (40, 8), (41, 9), (52, 12), (64, 16), (80, 24), (60, 50), (40, 120), (160, 20), (300, 90)];
    let mut shown = 0;
    let mut draw = |sc: Sc| {
        play_with(
            &sc,
            4.0,
            &mut |app, k| {
                if k == 3 {
                    open(app, false, false, false);
                }
            },
            &mut |app, shot, k| {
                let bad = faults(&sc, shot);
                assert!(bad.is_empty(), "{} f{k}: {bad:?}", sc.name());
                if k >= 3 && wk(app).key.is_some() {
                    shown += 1;
                    if sc.out == Out::Ansi256 && wk(app).settled() {
                        assert!(app.cv.px.iter().all(|c| snap256(*c) == *c), "{}: a colour that would dither", sc.name());
                    }
                }
            },
        );
    };
    for (cols, rows) in sizes {
        for out in [Out::Blocks, Out::Ansi256, Out::Kitty, Out::Hd] {
            if cols as u32 * rows as u32 > 10_000 && out != Out::Kitty {
                continue;
            }
            draw(Sc { at: 5.0, ..Sc::new(cols, rows, out, 3) });
        }
    }
    for data in [Data::TokNone, Data::TokHeavy] {
        for out in [Out::Blocks, Out::Ansi256, Out::Kitty, Out::Hd] {
            draw(Sc { at: 5.0, data, ..Sc::new(80, 24, out, 3) });
        }
    }
    assert!(shown > 500, "{shown}");
}

/// In 256 colours what must be told apart lands on different colours.
#[test]
fn flat_colours_stay_apart() {
    let f = |c| tone(c, true);
    for (a, b) in [(PETAL_T, CORE), (HONEY, CORE), (RIDGE, HILL), (STEM_C, HILL), (STEM_C, RIDGE), (TILLED, GRASS_LIP), (TILLED, SOIL), (RIBBON, HONEY)] {
        assert_ne!(f(a), f(b), "{a:?} {b:?}");
    }
    for back in [SKY_FLAT[0], SKY_FLAT[1], SKY_FLAT[3], f(RIDGE), f(HILL)] {
        assert_eq!(snap256(back), back, "{back:?} is one of the 256");
        assert_ne!(snap256(mix(back, PALE, 0.38)), back, "a pale stem is lost on {back:?}");
    }
}

#[test]
fn the_week_costs_nothing_at_rest() {
    for (out, most) in [(Out::Kitty, 1000), (Out::Blocks, 500), (Out::Hd, 5000)] {
        let sc = Sc { at: 12.0, ..Sc::new(160, 44, out, 3) };
        let (mut bakes, mut before, mut grew, mut faded) = (0, 0, 0, 0);
        play_with(
            &sc,
            16.0,
            &mut |app, k| {
                if k == 32 {
                    press(app, 'v');
                }
            },
            &mut |app, _, k| {
                let w = wk(app);
                let frame = w.painted - before;
                before = w.painted;
                assert!(frame <= most, "{out:?}: {frame} px in frame {k}");
                grew = grew.max(frame);
                if k < 32 + 16 * 4 {
                    bakes = w.bakes;
                    return;
                }
                // (the demo's day grows by a px every few seconds, under a crossfade)
                assert_eq!(frame, 0, "{out:?} frame {k}");
                faded += usize::from(!w.settled());
                assert!(w.bakes <= bakes + 2, "{out:?} frame {k}");
            },
        );
        assert!(grew > 0 && bakes > 0 && faded <= 2 * 8, "{out:?}: {faded} frames faded");
        // a hundred frames without new data: nothing is baked
        let mut s = Stand::new(Sc::new(160, 44, out, 3), 3);
        press(&mut s.app, 'v');
        s.settle();
        let (bakes, px) = (wk(&s.app).bakes, s.app.cv.px.clone());
        for _ in 0..100 {
            s.draw(0.05);
            assert!(wk(&s.app).settled());
        }
        assert_eq!((wk(&s.app).bakes, s.app.cv.px == px), (bakes, true));
    }
}

/// A standing app with the week open and settled, and a way to draw and tick it.
struct Stand {
    app: App,
    term: ratatui::Terminal<ratatui::backend::TestBackend>,
    sc: Sc,
}
impl Stand {
    fn new(sc: Sc, view: usize) -> Stand {
        let (mut app, term) = setup(&sc);
        app.view = view - 1;
        let mut s = Stand { app, term, sc };
        s.app.t = 1.0;
        for _ in 0..3 {
            s.tick();
            s.draw(0.5);
        }
        s
    }
    fn tick(&mut self) {
        let when = when_at(self.sc.hour) + self.app.t;
        crate::ui::golden::sim_tick(&mut self.app, self.sc.cols, when);
    }
    fn draw(&mut self, dt: f64) {
        self.app.t += dt;
        self.app.ease(dt as f32);
        let app = &mut self.app;
        self.term.draw(|f| views::draw(f, app)).unwrap();
    }
    fn settle(&mut self) {
        for _ in 0..12 {
            self.draw(0.5);
        }
        assert!(wk(&self.app).settled(), "at rest");
    }
    /// Put `page` in place of the demo's (from here on nothing ticks but the week).
    fn give(&mut self, page: Option<Page>) {
        self.app.tok_settled = page.map(std::sync::Arc::new);
        tick(&mut self.app, None);
    }
    fn resize(&mut self, cols: u16, rows: u16) {
        self.term.backend_mut().resize(cols, rows);
        self.app.term = (cols, rows);
    }
    /// Row `y` of the screen.
    fn row(&self, y: usize) -> Vec<char> {
        let b = self.term.backend().buffer();
        let w = b.area.width as usize;
        b.content[y * w..(y + 1) * w].iter().map(|c| c.symbol().chars().next().unwrap_or(' ')).collect()
    }
    fn screen(&self) -> String {
        self.term.backend().buffer().content.iter().map(|c| c.symbol()).collect()
    }
}

#[test]
fn a_partial_page_changes_nothing() {
    let mut s = Stand::new(Sc::new(120, 40, Out::Kitty, 3), 3);
    press(&mut s.app, 'v');
    s.settle();
    let (bakes, screen) = (wk(&s.app).bakes, s.screen());
    assert!(screen.contains("tokens in 7 days") && screen.contains("the week · v or esc back"), "{screen}");
    assert!(!screen.contains("v week"), "the footer names the key only while it opens the week");
    // a publish in the middle of a read: half the projects, half the days
    s.app.script = None;
    let mut half = (*s.app.tok.page).clone();
    half.day.year.iter_mut().for_each(|v| *v = v.map(|v| v / 3));
    half.wins[1].projects.truncate(1);
    {
        let mut g = s.app.tokens.sh.lock().unwrap();
        g.page = std::sync::Arc::new(half);
        g.scanning = true;
    }
    s.app.refresh_tokens();
    read(&mut s.app);
    s.draw(0.0);
    assert_eq!((wk(&s.app).bakes, wk(&s.app).settled()), (bakes, true));
    let top = |s: &str| s.chars().skip(120).take(120).collect::<String>();
    assert_eq!(top(&s.screen()), top(&screen));
    // the finished one is shown, under a crossfade
    {
        let mut g = s.app.tokens.sh.lock().unwrap();
        g.page = std::sync::Arc::new((*g.page).clone());
        g.scanning = false;
    }
    s.app.refresh_tokens();
    read(&mut s.app);
    s.draw(0.0);
    assert_ne!(top(&s.screen()), top(&screen));
}

#[test]
fn it_is_painted_again_when_it_has_to_be() {
    let mut s = Stand::new(Sc::new(120, 40, Out::Kitty, 3), 3);
    press(&mut s.app, 'v');
    s.settle();
    let good = s.app.cv.px.clone();
    // another garden view, another size
    press(&mut s.app, '2');
    s.settle();
    press(&mut s.app, '3');
    s.settle();
    assert_eq!(s.app.cv.px, good);
    let b = wk(&s.app).bakes;
    s.term.backend_mut().resize(100, 40);
    s.app.term = (100, 40);
    s.settle();
    assert_eq!((wk(&s.app).bakes, s.app.cv.w), (b + 1, 200));
    // the HD look
    s.app.caps = crate::ui::kitty::Caps { graphics: true, cell_w: 14, cell_h: 34, hd: true };
    s.settle();
    assert_eq!(s.app.cv.px, wk(&s.app).full);
    // the Works close it, and it opens again as new
    press(&mut s.app, '8');
    assert!(!wk(&s.app).on);
    s.draw(0.5);
    press(&mut s.app, 'v');
    assert_eq!((s.app.view, wk(&s.app).on), (2, true));
    s.settle();
    assert_eq!(s.app.cv.px, wk(&s.app).full);
    press(&mut s.app, 'v');
    assert!(wk(&s.app).bg.is_empty() && wk(&s.app).full.is_empty() && wk(&s.app).dabs.is_empty());
}

/// A window too short for a garden empties the canvas: the picture comes back with the room.
#[test]
fn it_comes_back_after_a_window_too_short_for_it() {
    let whole = |s: &Stand, what: &str| {
        assert!(!wk(&s.app).full.is_empty() && s.app.cv.px == wk(&s.app).full, "{what}: the picture is not on the canvas");
        assert!(s.screen().contains("tokens in 7 days"), "{what}: the words are gone");
    };
    // the garden over the Tokens page is shorter than the one over the runs
    for (rows, out) in [(24, Out::Blocks), (20, Out::Blocks), (20, Out::Kitty), (20, Out::Hd)] {
        let mut s = Stand::new(Sc::new(80, rows, out, 3), 3);
        press(&mut s.app, 'v');
        s.settle();
        let what = format!("{out:?} 80x{rows}");
        whole(&s, &what);
        press(&mut s.app, '7');
        s.draw(0.5);
        s.draw(0.5);
        assert!(!fits(&s.app, s.app.garden_rows), "{what}: a case with no room");
        assert!(!s.screen().contains("flower: "), "{what}: nothing is there to explain");
        press(&mut s.app, '3');
        s.settle();
        whole(&s, &what);
    }
    for out in [Out::Blocks, Out::Kitty, Out::Hd] {
        let mut s = Stand::new(Sc::new(120, 40, out, 3), 3);
        press(&mut s.app, 'v');
        s.settle();
        s.resize(120, 8);
        s.draw(0.5);
        s.draw(0.5);
        s.resize(120, 40);
        s.settle();
        whole(&s, &format!("{out:?} resized"));
    }
}

/// Each plot says its own day: weekday, amount, and what stands in it.
#[test]
fn every_plot_tells_its_own_day() {
    for out in [Out::Blocks, Out::Kitty, Out::Hd] {
        let mut s = Stand::new(Sc::new(120, 40, out, 3), 3);
        let now = s.app.m.snap.when;
        // twelve known days: two of last week, then nothing, seven of this one with a gap and a zero
        let days = [Some(4 * M), Some(0), None, Some(2 * M), Some(3 * M), Some(M), Some(5 * M), None, Some(0), Some(6 * M), Some(2 * M), Some(3 * M)];
        s.app.tok_settled = Some(std::sync::Arc::new(page(&days, now)));
        press(&mut s.app, 'v');
        s.settle();
        let today = s.app.tok_settled.as_ref().unwrap().today;
        let k = wk(&s.app).key.clone().unwrap();
        let g = k.geo;
        // --- the words, read off the screen
        let rows = 0..40usize;
        let y = rows.clone().find(|y| s.row(*y).iter().collect::<String>().contains("today")).expect("the weekdays");
        let cells = |y: usize| -> Vec<String> {
            let row = s.row(y);
            (0..7)
                .map(|i| {
                    row[(g.margin + i * g.pc) as usize..(g.margin + (i + 1) * g.pc) as usize].iter().collect::<String>().trim_matches([' ', '▀']).to_string()
                })
                .collect()
        };
        let mut names: Vec<&str> = (1..7).rev().map(|age| ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][(today - age).rem_euclid(7) as usize]).collect();
        names.push("today");
        assert_eq!(cells(y), names, "{out:?}");
        assert_eq!(cells(y + 1), ["1.0M", "5.0M", "no data", "-", "6.0M", "2.0M", "3.0M"], "{out:?}");
        assert!(
            s.screen().contains("17.0M tokens in 6 days") || s.screen().contains("17M tokens in 6 days"),
            "{out:?}: {}",
            s.row(y).iter().collect::<String>()
        );
        // --- the picture
        let cv = &s.app.cv;
        let mut plain = Canvas::new(g.w, g.h);
        if g.look == Look::Hd {
            hd::backdrop(&mut plain, &k);
        } else {
            backdrop(&mut Brush::new(&mut plain, false), &k);
        }
        let plot = |i: usize| (0..g.g).flat_map(move |y| (g.cx(i) - g.pitch / 2..g.cx(i) + g.pitch / 2).map(move |x| (x, y)));
        let has = |i: usize, c: Rgb| plot(i).any(|(x, y)| cv.get(x, y) == c);
        for i in 0..7 {
            let what = format!("{out:?} plot {i}");
            assert_eq!(has(i, STAKE), i == 2, "{what}: a stake is a day without data");
            assert_eq!(has(i, RIBBON), i == 4, "{what}: the ribbon is on the biggest day");
            // (an open flower shows its heart, today's bud does not)
            assert_eq!(has(i, CORE), [0, 1, 4, 5].contains(&i), "{what}: open flowers");
            assert_eq!(has(i, HONEY), ![2, 3].contains(&i), "{what}: a head");
            // grass where nothing is known, tilled soil under a known day
            let soil = cv.get(g.cx(i) + g.patch / 2, g.g);
            assert_eq!(soil[0] > soil[1], i != 2, "{what}: {soil:?}");
            // the week before, in its own place: a stem, a dash for a day without tokens, or nothing
            let (gx, _) = g.ghost.unwrap();
            let x = g.cx(i) + gx;
            let pale = (0..g.g).filter(|y| cv.get(x, *y) != plain.get(x, *y)).count() as i32;
            let len = [None, None, Some(4 * M), Some(0), None, Some(2 * M), Some(3 * M)][i];
            match len {
                None => assert_eq!(pale, 0, "{what}"),
                Some(0) => assert_eq!(pale, 1, "{what}"),
                Some(v) => {
                    let want = (v as f64 / (6 * M) as f64 * g.room as f64).round() as i32;
                    assert!((want..=want + g.r + 2).contains(&pale), "{what}: {pale} px for {want}");
                }
            }
        }
    }
}

/// The label row explains what is in the picture and nothing else.
#[test]
fn the_hints_name_only_what_is_there() {
    let mut s = Stand::new(Sc::new(120, 40, Out::Kitty, 3), 3);
    let now = s.app.m.snap.when;
    press(&mut s.app, 'v');
    let mut says = |p: Option<Page>| {
        s.give(p);
        s.settle();
        let l = s.screen();
        assert!(l.contains("the week · v or esc back"));
        ["flower: ", "pale: ", "ribbon: "].map(|w| l.contains(w))
    };
    assert_eq!(says(None), [false; 3]);
    assert_eq!(says(Some(page(&[], now))), [false; 3]);
    assert_eq!(says(Some(page(&[Some(M)], now))), [true, false, false]);
    assert_eq!(says(Some(page(&[Some(M), Some(2 * M)], now))), [true, false, true]);
    assert_eq!(says(Some(page(&[Some(M); 14], now))), [true, true, true]);
}

/// From the first read to a new biggest day: every change of the data goes over under a
/// crossfade, and the first real data grows.
#[test]
fn new_data_never_pops() {
    for out in [Out::Blocks, Out::Kitty, Out::Hd] {
        let mut s = Stand::new(Sc::new(120, 40, out, 3), 3);
        let now = s.app.m.snap.when;
        s.app.tok_settled = None;
        press(&mut s.app, 'v');
        s.settle();
        let two: Vec<Option<u64>> = (0..14).map(|i| Some((1 + (i * 5) % 7) * M)).collect();
        // midnight: every day moves one plot on, and a new one starts
        let mut next = two.clone();
        next.push(Some(M / 4));
        let mut most = next.clone();
        most[14] = Some(20 * M);
        let mut later = page(&next, now);
        later.today += 1;
        let mut last = page(&most, now);
        last.today += 1;
        for (name, p) in [("no tokens", page(&[], now)), ("known", page(&two, now)), ("midnight", later), ("a new best", last)] {
            let first = name == "known";
            let mut prev = copy(&s.app.cv);
            let before = s.app.cv.px.clone();
            s.give(Some(p));
            for k in 0..80 {
                s.draw(1.0 / 16.0);
                if k == 0 {
                    assert!(!wk(&s.app).settled(), "{out:?} {name}: a crossfade");
                    let far = s.app.cv.px.iter().zip(&before).filter(|(a, b)| (0..3).any(|i| (a[i] - b[i]).abs() > 60.0)).count();
                    assert!(far < 20, "{out:?} {name}: {far} px jump in the first frame");
                }
                if first && k == 8 {
                    assert!(wk(&s.app).full.is_empty(), "{out:?}: the plants grow");
                }
                let worst = pops(&prev, &s.app.cv).into_iter().map(|p| p.0).max().unwrap_or(0);
                assert!(worst < 20, "{out:?} {name}, frame {k}: {worst} px");
                prev = copy(&s.app.cv);
            }
            assert!(wk(&s.app).settled() && s.app.cv.px == wk(&s.app).full && s.app.cv.px != before, "{out:?} {name}");
        }
    }
}

/// The past is never covered, and the garden's caption never lies on the scene.
#[test]
fn a_replay_that_starts_by_itself_closes_it() {
    let mut s = Stand::new(Sc::new(120, 40, Out::Kitty, 3), 3);
    for _ in 0..12 {
        s.tick();
        s.draw(1.0);
    }
    press(&mut s.app, 'v');
    s.settle();
    s.app.rw.caption = Some(("while you were away".into(), s.app.t));
    s.draw(0.1);
    assert!(s.app.rw.caption.is_none() && wk(&s.app).on);
    // (not through `App::key`, where the week gives way first)
    rewind::key(&mut s.app, KeyCode::Char('R'));
    assert!(s.app.rw.on && wk(&s.app).on);
    s.draw(0.1);
    assert!(s.app.rw.on && !wk(&s.app).on);
}

/// On the Tokens page under the garden, `l` and `h` turn the window: neither closes the scene.
#[test]
fn the_token_window_turns_under_it() {
    let mut s = Stand::new(Sc::new(160, 50, Out::Kitty, 3), 7);
    press(&mut s.app, 'v');
    s.settle();
    let win = s.app.tokv.win;
    press(&mut s.app, 'l');
    assert_eq!((s.app.tokv.win, wk(&s.app).on, s.app.closeup.on()), ((win + 1) % 3, true, false));
    press(&mut s.app, 'h');
    assert_eq!((s.app.tokv.win, wk(&s.app).on), (win, true));
    // with a session open `l` is the close-up's again
    s.app.tokv.open = Some("x".into());
    press(&mut s.app, 'l');
    assert!(!wk(&s.app).on);
}

#[test]
fn the_week_gives_way() {
    for c in ['[', 'l', '!', '8', '4', 'R', '\t', '\x1b'] {
        let mut s = Stand::new(Sc::new(120, 40, Out::Kitty, 3), 3);
        for _ in 0..12 {
            s.tick();
            s.draw(1.0);
        }
        press(&mut s.app, 'v');
        s.settle();
        let code = match c {
            '\t' => KeyCode::Tab,
            '\x1b' => KeyCode::Esc,
            c => KeyCode::Char(c),
        };
        s.app.key(code, KeyModifiers::NONE);
        assert!(!wk(&s.app).on, "{c:?}");
        match c {
            '[' | 'R' => assert!(s.app.rw.on, "{c:?} rewinds"),
            'l' => assert!(s.app.closeup.on()),
            '8' => assert_eq!(s.app.view, WORKS),
            '4' | '\t' => assert_eq!(s.app.view, 3),
            _ => assert_eq!(s.app.view, 2),
        }
        s.draw(0.1);
        // and the past gives way to it
        if s.app.rw.on {
            press(&mut s.app, 'v');
            assert!(wk(&s.app).on && !s.app.rw.on);
        }
    }
    for view in [1, 4, 5, 6, 8] {
        let mut s = Stand::new(Sc::new(120, 40, Out::Kitty, 3), view);
        press(&mut s.app, 'v');
        assert_eq!((s.app.view, wk(&s.app).on), (2, true), "from view {view}");
    }
    // at 120 columns the footer has room for its name
    let mut s = Stand::new(Sc::new(120, 40, Out::Kitty, 3), 3);
    s.app.attn.needs.clear();
    s.app.msg = None;
    s.draw(0.1);
    assert!(s.screen().contains("R replay · v week"), "{}", s.row(39).iter().collect::<String>());
    // while filtering, v is a letter; with ctrl it is nothing; switched off it is nothing
    let mut s = Stand::new(Sc::new(120, 40, Out::Kitty, 3), 1);
    press(&mut s.app, '/');
    press(&mut s.app, 'v');
    assert_eq!((s.app.filter.as_str(), wk(&s.app).on), ("v", false));
    let mut s = Stand::new(Sc::new(120, 40, Out::Kitty, 3), 3);
    s.app.key(KeyCode::Char('v'), KeyModifiers::CONTROL);
    assert!(!wk(&s.app).on);
    s.app.garden.extras.on.week = false;
    press(&mut s.app, 'v');
    s.draw(0.1);
    assert!(!wk(&s.app).on && !s.screen().contains("v week"));
    // no room for a garden, no room for the week
    let mut s = Stand::new(Sc::new(60, 12, Out::Blocks, 3), 3);
    press(&mut s.app, 'v');
    assert!(!wk(&s.app).on && s.app.msg.as_ref().is_some_and(|m| m.0.contains("too short")), "{:?}", s.app.garden_rows);
}

/// The demo opens it at the end of its round, closes it again, and keeps out of a hand's way.
#[test]
fn the_demo_shows_the_week() {
    // (the round, drawn four times a second near its end)
    let round = |view: usize, act: &mut dyn FnMut(&mut App, f64), want: &[(f64, bool)]| {
        let mut s = Stand::new(Sc::new(120, 40, Out::Kitty, 3), view);
        s.app.garden.extras.on = super::super::On { week: true, ..Default::default() };
        for k in 0..=(98 * 4) {
            let t = k as f64 / 4.0;
            s.app.t = t;
            act(&mut s.app, t);
            crate::ui::golden::sim_tick(&mut s.app, 120, when_at(13.0) + t);
            if t >= 84.0 {
                s.draw(0.0);
            }
            if let Some((_, on)) = want.iter().find(|w| w.0 == t) {
                assert_eq!(wk(&s.app).on, *on, "view {view}, {t} s");
                assert_eq!(s.app.garden_moves(), !(*on && t >= 92.0) && s.app.garden_visible(), "view {view}, {t} s");
            }
        }
        s
    };
    let on = |t: f64, at: f64, app: &mut App, c: char| {
        if t == at {
            press(app, c);
        }
    };
    let mut s = round(3, &mut |_, _| {}, &[(88.0, false), (92.0, true), (96.5, false)]);
    // the clock steps back out of its time
    s.app.t = 200.0;
    crate::ui::golden::sim_tick(&mut s.app, 120, when_at(13.0) + 96.0 + 90.0);
    assert!(wk(&s.app).on);
    crate::ui::golden::sim_tick(&mut s.app, 120, when_at(13.0) + 96.0 + 40.0);
    assert!(!wk(&s.app).on);
    round(3, &mut |app, t| on(t, 85.0, app, 'a'), &[(92.0, false), (96.5, false)]);
    round(3, &mut |app, t| on(t, 86.0, app, 'v'), &[(92.0, true), (96.5, true)]);
    round(3, &mut |app, t| on(t, 90.0, app, 'v'), &[(92.0, false), (96.5, false)]);
    round(8, &mut |_, _| {}, &[(92.0, false)]);
    // in calm mode and while paused it leaves the garden alone
    round(3, &mut |app, t| on(t, 70.0, app, 'z'), &[(92.0, false)]);
    round(3, &mut |app, t| on(t, 70.0, app, 'p'), &[(92.0, false)]);
}

#[test]
fn held_it_stands_from_the_first_tick() {
    let (mut app, term) = setup(&Sc::new(120, 40, Out::Hd, 3));
    app.garden.extras.held = super::super::Held::parse("week");
    let mut s = Stand { app, term, sc: Sc::new(120, 40, Out::Hd, 3) };
    s.tick();
    s.draw(0.1);
    assert!(wk(&s.app).settled());
    // another feature's pose: it stays away
    let (mut app, _) = setup(&Sc::new(120, 40, Out::Hd, 3));
    app.garden.extras.held = super::super::Held::parse("rain");
    tick(&mut app, Some(90.0));
    assert!(!wk(&app).on);
}

#[test]
fn closed_it_changes_nothing() {
    let play = |open: bool| {
        let sc = Sc { at: 12.0, data: Data::NoRuns, ..Sc::new(120, 40, Out::Kitty, 3) };
        let mut px = vec![];
        play_with(
            &sc,
            16.0,
            &mut |app, k| {
                if open && (k == 32 || k == 128) {
                    press(app, 'v');
                }
            },
            &mut |app, _, _| {
                px.clear();
                px.extend_from_slice(&app.cv.px);
                assert!(open || !wk(app).on);
            },
        );
        px
    };
    let (a, b) = (play(true), play(false));
    // (clouds, bees and flecks may stand elsewhere: they were not drawn for a while)
    let (w, h) = (240, a.len() / 240);
    let soil = |v: &[Rgb]| v[(h - 5) * w..].to_vec();
    let n = soil(&a).iter().zip(&soil(&b)).filter(|(p, q)| (0..3).any(|i| (p[i] - q[i]).abs() > 24.0)).count();
    assert!(n * 50 < 5 * w, "{n} px of the soil differ");
}

#[test]
fn a_postcard_never_opens_it() {
    let mut s = Stand::new(Sc::new(120, 40, Out::Kitty, 3), 3);
    s.app.garden.extras.still = true;
    press(&mut s.app, 'v');
    assert!(!wk(&s.app).on);
    tick(&mut s.app, Some(90.0));
    assert!(!wk(&s.app).on);
}

#[test]
fn closing_it_in_the_downpour_does_not_pop() {
    let sc = Sc { at: 66.5, ..Sc::new(120, 40, Out::Kitty, 3) };
    let worst = worst_pop(&sc, 16.0, 65.0, &mut |app, t| {
        if is(t, 60.0) || is(t, 65.0) {
            press(app, 'v');
        }
    });
    assert!(worst.0 < 20, "{worst:?}");
}

/// `cargo test --release week_cost -- --ignored --nocapture`: what a bake and a frame cost.
#[test]
#[ignore]
fn week_cost() {
    for (cols, rows, out) in [(160, 44, Out::Hd), (200, 53, Out::Hd), (160, 44, Out::Kitty), (160, 44, Out::Blocks)] {
        let mut s = Stand::new(Sc::new(cols, rows, out, 3), 3);
        let time = |s: &mut Stand, n: u32, f: &mut dyn FnMut(&mut Stand)| {
            let t = std::time::Instant::now();
            for _ in 0..n {
                f(s);
            }
            t.elapsed().as_secs_f64() * 1e3 / n as f64
        };
        press(&mut s.app, 'v');
        s.draw(0.0);
        let key = wk(&s.app).key.clone().unwrap();
        let bake = time(&mut s, 20, &mut |s| s.app.garden.extras.week.bake(key.clone()));
        let full = time(&mut s, 20, &mut |s| s.app.garden.extras.week.finish());
        s.app.garden.extras.week.full.clear();
        let grow = time(&mut s, 60, &mut |s| {
            s.app.garden.extras.week.settled = false;
            s.draw(0.02)
        });
        s.settle();
        let rest = time(&mut s, 200, &mut |s| s.draw(0.0));
        press(&mut s.app, 'v');
        s.draw(1.0);
        let garden = time(&mut s, 60, &mut |s| s.draw(0.04));
        println!("{cols}x{rows} {out:?}: bake {bake:.2} ms, full {full:.2} ms; a whole frame: growing {grow:.2}, at rest {rest:.2}, the garden {garden:.2}");
    }
}

/// The states the demo never shows, as pictures (px only, no text):
/// `WEEK_OUT=dir cargo test --release week_sheet -- --ignored`.
#[test]
#[ignore]
fn week_sheet() {
    let dir = std::env::var("WEEK_OUT").unwrap_or_else(|_| "target/week".into());
    std::fs::create_dir_all(&dir).unwrap();
    let few = known([None, None, None, Some(M), Some(0), Some(2 * M), Some(M / 3)], [None; 7]);
    let gaps = known([Some(M), Some(2 * M), Some(0), Some(40_000), Some(M), Some(0), Some(0)], [Some(0), Some(M), Some(M), None, Some(0), Some(M), Some(9000)]);
    for (name, facts, el) in [
        ("few", Facts { best: Some(5), ..few }, f64::INFINITY),
        ("gaps", gaps.clone(), f64::INFINITY),
        ("growing", gaps, 1.3),
        ("off", Facts::default(), f64::INFINITY),
    ] {
        for (look, cols, rows) in [(Look::Hd, 120, 15), (Look::Std, 120, 15), (Look::Half, 120, 15)] {
            let mut w = Week::default();
            w.bake(Key::new(&facts, Geo::new(cols, rows, look), false));
            let key = w.key.clone().unwrap();
            let mut cv = Canvas::new(key.geo.w, key.geo.h);
            cv.px.copy_from_slice(&w.bg);
            plants(&mut Brush::new(&mut cv, false), &key, &w.dabs, el);
            let mut b = format!("P6 {} {} 255\n", cv.w, cv.h).into_bytes();
            b.extend(cv.px.iter().flat_map(|c| c.map(|v| v.clamp(0.0, 255.0) as u8)));
            std::fs::write(format!("{dir}/{name}-{look:?}.ppm"), b).unwrap();
        }
    }
}
