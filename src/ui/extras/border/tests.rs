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
    assert_eq!(b.open, Some((4, 5.0)), "one still rising fades as high as it stands (`paint` ends the act)");
    assert_eq!(b.count(Some(200), 8.0, 8.0, true), None, "a jump over three plants is no news");
    // told, but not acted, when nobody watches
    let mut b = Border::default();
    b.count(Some(149), 0.0, 0.0, false);
    assert_eq!((b.count(Some(150), 1.0, 1.0, false), b.open), (Some(4), None));
    assert_eq!(news(4), "spiral succulent · 150 days remembered · next at 300");
    assert_eq!(news(5), "moon tree · 300 days remembered");
    // (the plant and its days fit the footer of 80 columns, beside the stats)
    assert!((0..6).all(|p| news(p).split(" remembered").next().unwrap().chars().count() <= 28));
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
    use Look::{Blocks, Hd, Std};
    // (window, look: width, the tree's crown and trunk, compact, look) -> left slots, right slot
    type Row = (i32, f32, f32, bool, Look, &'static [i32], i32);
    let table: [Row; 8] = [
        (80, 46.0, 63.0, true, Blocks, &[], 76),
        (120, 83.0, 102.0, true, Blocks, &[], 116),
        (160, 119.0, 140.0, false, Blocks, &[121, 113, 105], 156),
        (200, 141.0, 178.0, false, Blocks, &[143, 135, 127, 119, 111, 103], 196),
        (160, 118.0, 140.0, false, Std, &[112], 154),
        (240, 170.0, 214.0, false, Std, &[164, 154, 144, 134, 124], 234),
        (320, 242.0, 291.0, false, Std, &[236, 226, 216, 206, 196, 186], 314),
        (400, 310.0, 367.0, false, Std, &[304, 294, 284, 274, 264, 254], 394),
    ];
    for (w, crown, trunk, compact, look, left, right) in table {
        let s = slots(w, crown, trunk, compact, look, None);
        assert_eq!((&s.left[..s.n], s.right), (left, Some(right)), "{w} px, {look:?}");
        // a full bed of six ends at 96 in the narrowest window, HD's mailbox 8 px later
        for (look, end) in [(Blocks, 97), (Std, 97), (Hd, 105)] {
            let s = slots(w, crown, trunk, compact, look, None);
            assert!(s.left[..s.n].iter().all(|x| x - s.hw > end), "{w} px, {look:?}: {s:?}");
        }
        // HD's pond: the row is what is left between it and the tree, and it may be nothing
        for pond in (0..w).step_by(7) {
            let s = slots(w, crown, trunk, compact, Hd, Some(pond));
            assert!(s.left[..s.n].iter().all(|x| x - s.hw > pond + 2), "{w} px, a pond to {pond}: {s:?}");
            assert!(s.n > 0 || s.right == Some(w - 6));
        }
    }
    assert_eq!(slots(320, 242.0, 291.0, false, Hd, Some(200)).left[..4], [236, 226, 216, 0]);
    // every window with its real tree: slots a plant's room apart, on the canvas, clear of the
    // trunk and of the three weeds
    let mut tree = Tree::new();
    for w in 1..=600 {
        for blocks in [true, false] {
            let h = if blocks { 30 } else { 60 };
            let gy = land::layout(w, h, false, 1).gy;
            tree.prepare(gy, h, w - 4, false);
            let compact = w < 150;
            let s = slots(w, tree.crown_x0(), tree.trunk_x(), compact, if blocks { Blocks } else { Std }, None);
            let mut xs: Vec<i32> = s.left[..s.n].iter().rev().copied().chain(s.right).collect();
            assert!(xs.is_sorted(), "{w}: {xs:?}");
            assert!(xs.windows(2).all(|p| p[1] - p[0] >= 2 * s.hw), "{w}: {xs:?}");
            assert!(xs.iter().all(|x| x - s.hw >= 0 && x + s.hw <= w), "{w}: {xs:?}");
            // (in half blocks the row reaches under the crown: the tallest plant has air above it)
            if blocks && s.n > 0 {
                let tall = art::BLOCKS.iter().map(|m| m.len() as i32).max().unwrap();
                let leaf = (s.left[0] - s.hw..=s.left[0] + s.hw).filter_map(|x| tree.crown_bottom(x)).max().unwrap_or(-1);
                let foot = tree.surf(s.left[0] as f32).round() as i32;
                assert!(foot - tall > leaf + 1, "{w}: leaves down to {leaf} over a plant that stands on {foot}");
            }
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
    let s = slots(320, 242.0, 291.0, false, Look::Std, None);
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

// ---------------------------------------------------------------- the painter on a plain stage

/// A border on flat ground with a plain backdrop, drawn at 24 fps by the real painter.
struct Stage {
    b: Border,
    look: Look,
    slots: Slots,
    g: Gate,
    cv: Canvas,
    /// the crown's lowest leaf (every column)
    leaf: i32,
}
const BACK: Rgb = [120.0, 160.0, 170.0];
const SOIL: i32 = 40;

impl Stage {
    fn new(look: Look) -> Stage {
        let mut cv = Canvas::new(if look == Look::Hd { 640 } else { 320 }, 48);
        cv.pxc = [1, 2, 4][look as usize];
        Stage { b: Border::default(), look, slots: slots(320, 242.0, 291.0, false, look, None), g: Gate::default(), cv, leaf: -1 }
    }
    /// Draw at `t`: how much ink there is (each pixel by how far it is from the backdrop), and
    /// the highest row it reaches.
    fn frame(&mut self, t: f64) -> (f32, i32) {
        self.cv.px.fill(BACK);
        self.b.place(self.slots, t, &|_, _| false);
        self.b.light(1, |_, c| [c; 3]);
        let leaf = self.leaf;
        self.b.paint(&mut self.cv, &Ground { look: self.look, surf: &|_| SOIL, leaf: &|_| leaf }, t, &self.g);
        let far = |c: &Rgb| (0..3).map(|i| (c[i] - BACK[i]).abs()).sum::<f32>();
        let top = self.cv.px.iter().position(|c| far(c) > 6.0).map_or(SOIL, |i| i as i32 / self.cv.w);
        (self.cv.px.iter().map(far).sum(), top)
    }
    /// The columns with ink in them.
    fn cols(&self) -> Vec<i32> {
        (0..self.cv.w).filter(|&x| (0..self.cv.h).any(|y| self.cv.get(x, y) != BACK)).collect()
    }
}
const LOOKS: [Look; 3] = [Look::Blocks, Look::Std, Look::Hd];

/// The opening has the shape of a rise: next to nothing on its first frame, half a plant half way,
/// no frame that adds a lump. Then the motes, and then rest.
#[test]
fn an_opening_rises_bit_by_bit() {
    for look in LOOKS {
        // (`b` never had the day; the seedling, which starts again, is left out of both)
        let (mut a, mut b) = (Stage::new(look), Stage::new(look));
        for s in [&mut a, &mut b] {
            s.slots.right = None;
            s.b.count(Some(149), 0.0, 0.0, false);
            s.frame(9.9);
        }
        a.b.count(Some(150), 10.0, 10.0, true);
        let (mut extra, mut tall) = (vec![], vec![]);
        for k in 0..=(6 * 24) {
            let t = 10.0 + k as f64 / 24.0;
            extra.push(a.frame(t).0 - b.frame(t).0);
            let mine = |y: &i32| (0..a.cv.w).any(|x| a.cv.get(x, *y) != b.cv.get(x, *y));
            tall.push(SOIL - (0..SOIL).find(mine).unwrap_or(SOIL));
        }
        let full = extra[6 * 24];
        assert!(full > 100.0 && extra[0] < full * 0.05, "{look:?}: {} of {full} at once", extra[0]);
        // (half blocks: a plant is six rows, so a row is a lot of it)
        let lump = if look == Look::Blocks { 0.3 } else { 0.2 };
        let most = extra.windows(2).map(|w| w[1] - w[0]).fold(0.0, f32::max);
        assert!(most < full * lump, "{look:?}: {most} of {full} in one frame");
        assert!(tall[36] > 0 && tall[36] < tall[144], "{look:?}: {} of {} px half way", tall[36], tall[144]);
        // the motes: above the plant at 2.8 s, gone after 5
        assert!(tall[67] > tall[144] && tall[122] == tall[144], "{look:?}: the motes");
    }
}

/// A count that comes late (a long first read) fades in; one that was there first is just there.
#[test]
fn a_late_first_count_fades_in() {
    for look in LOOKS {
        let mut s = Stage::new(look);
        s.b.count(Some(150), 0.0, 0.0, true);
        let full = s.frame(0.0).0;
        assert!(full > 100.0, "{look:?}: simply there");
        let mut s = Stage::new(look);
        let mut last = 0.0;
        for k in 0..48 {
            let t = 10.0 + k as f64 / 24.0;
            if k == 12 {
                assert_eq!(s.b.count(Some(150), t, t, true), None);
            }
            let ink = s.frame(t).0;
            assert!(ink - last < full * 0.2, "{look:?}: {last} -> {ink} of {full}");
            last = ink;
        }
        assert!((last - full).abs() < 1.0);
    }
}

/// The count falls back while the plant is half out of the soil: it fades at that height.
#[test]
fn a_half_risen_plant_fades_where_it_is() {
    for look in LOOKS {
        let mut s = Stage::new(look);
        s.slots.right = None;
        s.b.count(Some(149), 0.0, 0.0, false);
        let before = s.frame(9.9).0;
        s.b.count(Some(150), 10.0, 10.0, true);
        let mut last = s.frame(10.0).0;
        for k in 1..=(5 * 24) {
            let t = 10.0 + k as f64 / 24.0;
            if k == 20 {
                s.b.count(Some(149), t, t, true);
            }
            let ink = s.frame(t).0;
            assert!(k < 20 || ink < last + 0.06 * before, "{look:?} at {t}: {last} -> {ink}");
            last = ink;
        }
        assert_eq!((last, s.b.open), (before, None), "{look:?}");
    }
}

/// HD's pond is dug somewhere else: each plant fades out where it stood and in at its new place.
#[test]
fn a_row_that_moves_crossfades() {
    let mut s = Stage::new(Look::Hd);
    s.b.count(Some(300), 0.0, 0.0, false);
    let full = s.frame(10.0).0;
    let was = s.cols();
    let mut last = full;
    for (n, pond) in [Some(200), Some(238), None].into_iter().enumerate() {
        s.slots = slots(320, 242.0, 291.0, false, Look::Hd, pond);
        let t0 = 10.0 + 4.0 * n as f64;
        for k in 1..=(3 * 24) {
            let ink = s.frame(t0 + k as f64 / 24.0).0;
            if k == 1 && n == 0 {
                assert_eq!(s.cols(), was, "nothing has jumped yet");
            }
            assert!((ink - last).abs() < full * 0.2, "pond {pond:?}: {last} -> {ink} of {full}");
            last = ink;
        }
        assert_eq!(s.b.on_show(), [vec![3, 4, 5], vec![5], (0..6).collect()][n], "pond {pond:?}");
        // (frames go on between the moves)
        for k in 0..24 {
            s.frame(t0 + 3.0 + k as f64 / 24.0);
        }
    }
    assert_eq!((s.cols(), last), (was.clone(), full), "back where it was");
    // a new window is no move: it is laid out at once
    s.slots = slots(320, 242.0, 291.0, false, Look::Hd, Some(200));
    s.cv = Canvas::new(640, 50);
    s.frame(23.0);
    assert!(s.cols().iter().all(|x| *x > 400), "{:?}", s.cols());
}

/// Calm, a postcard, Rewind and the Works end an act; `snap` settles it; Rewind shows its count.
#[test]
fn an_act_ends_where_nothing_may_move() {
    for look in LOOKS {
        let mut settled = Stage::new(look);
        settled.b.count(Some(150), 0.0, 0.0, false);
        let full = settled.frame(20.0).0;
        let quiet = Gate::default();
        for g in [Gate { calm: true, ..quiet }, Gate { still: true, ..quiet }, Gate { works: true, ..quiet }, Gate { past: Some(150.0), ..quiet }] {
            let mut s = Stage::new(look);
            s.b.count(Some(149), 0.0, 0.0, false);
            s.frame(9.9);
            s.b.count(Some(150), 100.0, 10.0, true);
            s.frame(10.0);
            s.g = g;
            s.frame(10.5);
            assert_eq!(s.b.open, None, "{look:?} {g:?}");
            if g.calm {
                assert_eq!(s.frame(10.6).0, full, "{look:?}: calm finishes it at once");
            }
            // (2.8 s in, when the motes would fly)
            for k in 0..60 {
                s.frame(10.6 + k as f64 / 24.0);
            }
            assert_eq!(s.frame(12.8).0, full, "{look:?} {g:?}: no motes");
        }
        // Rewind to before the day: the picture of 149 days
        let mut s = Stage::new(look);
        s.b.count(Some(149), 100.0, 0.0, false);
        let then = s.frame(1.0).0;
        s.b.count(Some(150), 200.0, 5.0, false);
        assert_eq!(s.frame(9.0).0, full);
        s.g.past = Some(150.0);
        assert_eq!(s.frame(20.0).0, then, "{look:?}: the count of then");
        assert_ne!(then, full);
        // entering and leaving it is a crossfade of whole pictures: `snap` settles the border
        s.b.snap();
        s.g.past = None;
        assert_eq!(s.frame(20.04).0, full, "{look:?}: settled at once");
    }
}

/// Only a garden that is being watched acts an opening, and the line is told all the same.
#[test]
fn an_opening_is_acted_only_when_seen() {
    let quiet = Gate { seen: true, ..Default::default() };
    let gates = [(quiet, true), (Gate { seen: false, ..quiet }, false), (Gate { calm: true, ..quiet }, false), (Gate { still: true, ..quiet }, false)];
    for (gate, acts) in gates {
        let mut b = Border::default();
        let mut feed = |p: f64| {
            let i = Tick {
                act: Act::Script(p),
                now: p,
                t: p,
                gate,
                machine: 0.0,
                load: 0.0,
                cores: 1,
                heat: 0.0,
                flying: false,
                tokens_on: true,
                agents: true,
                page: None,
                tok_today: 0,
                oldest: None,
            };
            b.feed(&i).map(|n| n.text)
        };
        assert_eq!(feed(12.0), None);
        assert_eq!(feed(12.5), Some(news(4)), "{gate:?}");
        assert_eq!(b.open.is_some(), acts, "{gate:?}");
    }
}

/// The seedling: each step looks different, the last wears the next plant's colours, and leaves
/// hide what is behind them.
#[test]
fn the_seedling_grows_and_leaves_hide_what_is_behind() {
    for look in LOOKS {
        let mut seen = vec![];
        for days in [75, 94, 113, 132, 299] {
            let mut s = Stage::new(look);
            s.b.count(Some(days), 0.0, 0.0, false);
            s.frame(10.0);
            // (the right slot's part of the picture)
            let k = if look == Look::Hd { 2 } else { 1 };
            let x0 = (s.slots.right.unwrap() - s.slots.hw) * k;
            let part: Vec<Rgb> = (0..s.cv.h).flat_map(|y| (x0..s.cv.w).map(move |x| (x, y))).map(|(x, y)| s.cv.get(x, y)).collect();
            assert!(part.iter().any(|c| *c != BACK), "{look:?}: no seedling at {days} days");
            assert!(!seen.contains(&part), "{look:?}: {days} days look like fewer");
            seen.push(part);
        }
        let mut s = Stage::new(look);
        s.b.count(Some(300), 0.0, 0.0, false);
        s.leaf = SOIL - 4;
        let (_, top) = s.frame(10.0);
        assert_eq!(top, SOIL - 3, "{look:?}: painted over a leaf");
    }
}
