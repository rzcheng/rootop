//! Where the page's parts go, and the light in the room.
use super::*;

const SIZES: [(u16, u16); 6] = [(120, 36), (128, 70), (160, 48), (200, 51), (240, 64), (260, 90)];

fn check(g: &Geo, w: u16, h: u16) {
    let apart = |a: &Rect, b: &Rect| a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y;
    let mut all = vec![g.head, g.tape, g.scene, g.now, g.log];
    all.extend(g.todo);
    all.extend(g.cubs.iter().map(|c| c.1));
    all.retain(|r| r.width > 0 && r.height > 0);
    for (i, a) in all.iter().enumerate() {
        assert!(a.x + a.width <= w && a.y + a.height <= h, "{w}x{h}: {a:?} is out of the window");
        for b in &all[i + 1..] {
            assert!(apart(a, b), "{w}x{h}: {a:?} over {b:?}");
        }
    }
}

#[test]
fn every_part_has_a_place_of_its_own_at_any_size() {
    for w in (MIN.0..280).step_by(3) {
        for h in MIN.1..96 {
            // (the niches as tall as they get, and as low)
            let most = most(w, h);
            for lines in [most, [most[0].min(8), most[1].min(5)]] {
                let g = geo(w, h, lines);
                check(&g, w, h);
                assert!(g.log.height >= 6 && g.now.width >= 55 && g.scene.height >= 15, "{w}x{h}: {g:?}");
                let p = room::place(&g);
                assert!(p.r >= 15.0 && p.cx - p.r > p.x0 && p.glass.0 + p.glass.1 < p.x1 && p.win.3 > p.win.1 + 12.0, "{w}x{h}: {p:?}");
            }
        }
    }
    for w in (20..240).step_by(7) {
        for h in 4..80 {
            check(&geo_text(w, h), w, h);
        }
    }
}

/// The room itself is never warm, but when it waits for you.
#[test]
fn the_room_is_warm_only_when_it_waits() {
    // saturated amber, gold or orange, as the Works' own test has it
    let warm = |p: &Rgb| {
        let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        let d = mx - mn;
        mx > 127.0 && mx == p[0] && d / mx >= 0.55 && (28.0..=52.0).contains(&(60.0 * (p[1] - p[2]) / d))
    };
    let g = geo(200, 51, [8, 0]);
    for kind in [Kind::Marigold, Kind::Flytrap, Kind::Mushroom, Kind::Sundew] {
        for m in [Mood::Lively, Mood::Soft, Mood::Moon, Mood::Cold] {
            for hour in [13.0, 23.0] {
                for hue in [0, 1, 3, 6] {
                    let n = room::still(&g, 1, kind, hues::pair(hue), m, hour, 7).cv.px.iter().filter(|p| warm(p)).count();
                    assert!(n <= 20, "{kind:?} {m:?} at {hour}: {n} warm px");
                }
            }
        }
    }
}

/// The clock's words under the tapestry have room between them.
#[test]
fn the_clock_marks_have_room() {
    for (w, _) in SIZES {
        for span in [600.0, 2000.0, 5400.0] {
            let s = tape::Scale::of(geo(w, 48, most(w, 48)).tape, (10_000.0 - span, 10_000.0));
            let m = tape::marks(&s);
            assert!(m.len() >= 2 && m.windows(2).all(|w| s.x(w[1]) - s.x(w[0]) >= 21.0), "{w} {span}: {m:?}");
        }
    }
}
