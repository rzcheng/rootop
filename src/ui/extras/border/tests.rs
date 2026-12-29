//! The border's rules without a garden: the count, the slots, the art. How it looks and moves in
//! a garden is tested in `motion_tests`, `hd::tests` and `scenes`.
use super::*;
use crate::ui::extras::tests::{data_colours, nearest_data};
use crate::ui::tree::Tree;

#[test]
fn a_plant_opens_on_its_day() {
    for (i, d) in DAYS.into_iter().enumerate() {
        assert_eq!((planted(d - 1), planted(d)), (i, i + 1), "at {d} days");
    }
    assert_eq!((planted(0), planted(u32::MAX)), (0, 6));
    // the seedling: four equal steps toward the next plant, none after the last
    let steps = |ns: &[u32]| ns.iter().map(|n| step_of(*n)).collect::<Vec<_>>();
    assert_eq!(steps(&[1, 2, 3, 4, 5, 7, 9]), [Some((0, 1)), Some((0, 2)), Some((1, 0)), Some((1, 0)), Some((1, 1)), Some((1, 2)), Some((1, 3))]);
    assert_eq!(steps(&[75, 93, 94, 112, 113, 131, 132, 149]), [0, 0, 1, 1, 2, 2, 3, 3].map(|k| Some((4, k))));
    assert_eq!(steps(&[150, 299, 300, 9000]), [Some((5, 0)), Some((5, 3)), None, None]);
}

#[test]
fn only_a_day_lived_through_is_news() {
    let mut b = Border::default();
    assert_eq!(b.count(None, 0.0, 0.0, true), None);
    assert_eq!(b.count(Some(100), 1.0, 1.0, true), None, "the first count: they are simply there");
    assert_eq!(b.count(Some(100), 2.0, 2.0, true), None);
    assert_eq!(b.count(None, 3.0, 3.0, true), None);
    assert_eq!(b.days, Some(100), "an unsettled read keeps what was known");
    assert_eq!(b.count(Some(149), 4.0, 4.0, true), None, "49 days found in old logs");
    assert_eq!(b.count(Some(150), 5.0, 5.0, true), Some(4));
    assert_eq!(b.open, Some((4, 5.0)));
    assert_eq!(b.count(Some(150), 6.0, 6.0, true), None, "told once");
    assert_eq!(b.count(Some(20), 7.0, 7.0, true), None);
    assert_eq!(b.open, None, "a lower count ends the act");
    assert_eq!(b.count(Some(200), 8.0, 8.0, true), None, "a jump over three plants is no news");
    // told, but not acted, when nobody watches
    let mut b = Border::default();
    b.count(Some(149), 0.0, 0.0, false);
    assert_eq!((b.count(Some(150), 1.0, 1.0, false), b.open), (Some(4), None));
    assert_eq!(news(4), "rootop remembers 150 days with agents: the spiral succulent opened · next at 300");
    assert_eq!(news(5), "rootop remembers 300 days with agents: the moon tree opened");
    for n in 0..100 {
        b.count(Some(n), n as f64, 0.0, false);
    }
    assert_eq!(b.log.len(), 8, "the log stays short");
}

#[test]
fn the_past_has_its_own_count() {
    let mut b = Border::default();
    b.count(Some(149), 100.0, 0.0, false);
    b.count(Some(150), 200.0, 1.0, false);
    let at = |past| planted(b.shown(past));
    assert_eq!([at(Some(50.0)), at(Some(150.0)), at(Some(250.0)), at(None)], [4, 4, 5, 5]);
}

#[test]
fn slots_follow_the_window() {
    // (window, look: width, the tree's crown and trunk, compact, blocks) -> left slots, right slot
    type Row = (i32, f32, f32, bool, bool, &'static [i32], i32);
    let table: [Row; 8] = [
        (80, 46.0, 63.0, true, true, &[], 76),
        (120, 83.0, 102.0, true, true, &[], 116),
        (160, 119.0, 140.0, false, true, &[113, 105], 156),
        (200, 141.0, 178.0, false, true, &[135, 127, 119, 111, 103], 196),
        (160, 118.0, 140.0, false, false, &[112, 102], 154),
        (240, 170.0, 214.0, false, false, &[164, 154, 144, 134, 124], 234),
        (320, 242.0, 291.0, false, false, &[236, 226, 216, 206, 196, 186], 314),
        (400, 310.0, 367.0, false, false, &[304, 294, 284, 274, 264, 254], 394),
    ];
    for (w, crown, trunk, compact, blocks, left, right) in table {
        let s = slots(w, crown, trunk, compact, blocks);
        assert_eq!((&s.left[..s.n], s.right), (left, Some(right)), "{w} px, blocks {blocks}");
    }
    // every window with its real tree: slots a plant's room apart, on the canvas, clear of the
    // trunk and of the three weeds
    let mut tree = Tree::new();
    for w in 1..=600 {
        for blocks in [true, false] {
            let h = if blocks { 30 } else { 60 };
            let gy = land::layout(w, h, false, 1).gy;
            tree.prepare(gy, h, w - 4, false);
            let compact = w < 150;
            let s = slots(w, tree.crown_x0(), tree.trunk_x(), compact, blocks);
            let mut xs: Vec<i32> = s.left[..s.n].iter().rev().copied().chain(s.right).collect();
            assert!(xs.is_sorted(), "{w}: {xs:?}");
            assert!(xs.windows(2).all(|p| p[1] - p[0] >= 2 * s.hw), "{w}: {xs:?}");
            assert!(xs.iter().all(|x| x - s.hw >= 0 && x + s.hw <= w), "{w}: {xs:?}");
            xs.retain(|x| (*x as f32 - tree.trunk_x()).abs() < s.hw as f32 + 6.0);
            assert!(xs.is_empty(), "{w}: in the trunk {xs:?}");
            let right_x = w - if compact { 26 } else { 36 };
            for k in 0..3 {
                let weed = if compact { right_x + 1 + 3 * k } else { right_x + 5 + 5 * k };
                let clear = |x: &i32| (x - weed).abs() > s.hw;
                assert!(s.left[..s.n].iter().chain(&s.right).all(clear), "{w} blocks {blocks}: a weed at {weed}, {s:?}");
            }
        }
    }
    // the newest plants stand, each in a slot of its own, however many there are
    for n in 1..=6 {
        let s = Slots { n, ..Default::default() };
        for have in 0..=6 {
            let mut on: Vec<usize> = (0..6).filter(|i| s.stands(*i, have)).filter_map(|i| s.of(i)).collect();
            on.sort_unstable();
            on.dedup();
            assert_eq!(on.len(), have.min(n), "{have} plants in {n} slots");
            assert!(have == 0 || s.stands(have - 1, have), "the newest is always on show");
        }
    }
}

#[test]
fn an_edge_that_wobbles_does_not_make_a_plant_blink() {
    let mut b = Border::default();
    let s = slots(320, 242.0, 291.0, false, false);
    let mut seen = vec![];
    for k in 0..40 {
        // a bed's edge comes near the leftmost slot, goes to and fro by 1 px, and leaves
        let edge = if k < 5 { 170.0 } else { 180.0 + (k % 2) as f32 } - if k > 30 { 10.0 } else { 0.0 };
        b.place(s, k as f64 * 0.05, &|x, reach| x - reach <= edge);
        b.last_t = k as f64 * 0.05;
        seen.push(b.taken);
    }
    assert!(seen.iter().all(|t| !t[..5].contains(&true)), "only the plant it reaches gives way");
    let turns = seen.windows(2).filter(|w| w[0] != w[1]).count();
    assert_eq!(turns, 2, "taken once, freed once");
}

/// (what a look's sprites may measure, and their sheet)
fn sheets() -> [(Look, (i32, i32)); 3] {
    [(Look::Blocks, (7, 8)), (Look::Std, (9, 14)), (Look::Hd, (21, 22))]
}
fn span(v: impl Iterator<Item = i8>) -> i32 {
    let v: Vec<i32> = v.map(|x| x as i32).collect();
    v.iter().max().unwrap() - v.iter().min().unwrap() + 1
}

#[test]
fn art_is_well_formed() {
    let maps = art::STD.iter().chain(&art::BLOCKS).chain(&art::SEED_STD).chain(&art::SEED_BLOCKS);
    for m in maps.chain([&art::STONES_STD, &art::STONES_BLOCKS, &art::RING_STD, &art::RING_BLOCKS]) {
        assert!(m.iter().all(|r| r.len() == m[0].len()), "{m:?}");
    }
    let known = |r: u8| art::PAL.iter().any(|p| p.0 == r);
    for (look, (w, h)) in sheets() {
        let s = sheet(look);
        assert_eq!((s.plants.len(), s.seeds.len()), (6, 4));
        for (i, px) in s.plants.iter().chain(&s.seeds).enumerate() {
            assert!(px.iter().all(|p| known(p.role) && p.dy < 0 && p.ink < 3), "{look:?} {i}");
            assert!(px.is_sorted_by_key(|p| (p.dx, p.dy)), "{look:?} {i}: sorted by column");
            assert!(px.iter().any(|p| p.dy == -1), "{look:?} {i} stands on the grass");
            let size = (span(px.iter().map(|p| p.dx)), span(px.iter().map(|p| p.dy)));
            assert!(size.0 <= w && size.1 <= h, "{look:?} {i}: {size:?}");
        }
        assert!(s.edging.iter().chain(&s.ring).all(|p| known(p.role)));
        // a white crown with this much slate in it is no snowed-on tree
        let n = |r: &[u8]| s.plants[5].iter().filter(|p| p.ink == 0 && r.contains(&p.role)).count();
        assert!(3 * n(b"x") >= n(b"xwW"), "{look:?}: {} of {} px of the moon tree are slate", n(b"x"), n(b"xwW"));
        // the seedling grows
        let tall: Vec<i32> = s.seeds.iter().map(|px| -px.iter().map(|p| p.dy as i32).min().unwrap()).collect();
        assert!(tall.windows(2).all(|w| w[1] >= w[0]) && tall[3] > tall[0], "{look:?}: {tall:?}");
    }
}

#[test]
fn colours_carry_no_data() {
    let far = |a: Rgb, b: Rgb| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
    assert!(!data_colours().is_empty());
    for (role, c) in art::PAL {
        let (name, d) = nearest_data(hex(c));
        assert!(d >= 30.0, "{} ({c:06x}) is {d:.0} from {name}", role as char);
        // (bells, pods and leaves are not a day shower's streaks either)
        if b"dmlhefgnbBqpPuvV".contains(&role) {
            for rain in [0x5f7796, 0x4f6788] {
                assert!(far(hex(c), hex(rain)) >= 30.0, "{} looks like rain", role as char);
            }
        }
    }
}
