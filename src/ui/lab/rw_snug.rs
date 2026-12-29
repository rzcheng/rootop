// ================================================================ SNUG: the rooms in a window under 120x38
// The rooms are what the view is for, so in a small window everything else goes first: the garden, then the
// machine under the rooms, then the soil over them. Then rooms are merged, the least missed first, and what is
// left keeps its order: the porch is always top left. Like the big layouts it goes by the window alone.

/// A floor of rooms and the beam under it (std px).
const FLOOR: i32 = 37;
/// The rooms in the order they go along the floors, top left first.
const ORDER: [R; 9] = [R::Front, R::Web, R::Study, R::Shop, R::Meet, R::Press, R::Engine, R::Lounge, R::Dorm];
/// Those that go first when there is no room for all: their agents share another room (`Rw::map`).
const MERGED: [R; 6] = [R::Dorm, R::Meet, R::Web, R::Press, R::Engine, R::Study];
/// Fewer rooms than this say too little: the page of text says more.
const FEWEST: usize = 3;
/// The machine under the rooms, and the least soil over them (std px).
const BAND: i32 = 20;
const SOIL: i32 = 5;

fn snug_name(r: R) -> &'static str {
    match r { R::Front => "bell porch", R::Web => "periscope", R::Study => "study", R::Shop => "workshop", R::Meet => "hive", R::Press => "press", R::Engine => "engine", R::Lounge => "hot spring", R::Dorm => "dorm", R::Out => "" }
}
/// The narrowest each room can be with its furniture whole, and how wide it would like to be (std px).
fn snug_wide(r: R) -> (i32, i32) {
    match r { R::Front => (56, 72), R::Web => (50, 58), R::Study => (52, 90), R::Shop => (52, 84), R::Meet => (62, 66), R::Press => (58, 84), R::Engine => (52, 88), R::Lounge => (50, 66), R::Dorm | R::Out => (54, 78) }
}
/// Which rooms there are when `n` fit.
fn snug_rooms(n: usize) -> Vec<R> { let gone = &MERGED[..MERGED.len().min(9 - n.min(9))]; ORDER.into_iter().filter(|r| !gone.contains(r)).collect() }
/// `rooms`, in their order, on `n` floors of `w` px, the floors as evenly full as can be; None: they don't fit.
fn snug_floors(rooms: &[R], n: usize, w: i32) -> Option<Vec<Vec<R>>> {
    // (every way to cut the row of rooms: nine at most, so few)
    fn cut(rooms: &[R], n: usize, w: i32) -> Option<(i32, Vec<Vec<R>>)> {
        let sum = |v: &[R]| v.iter().map(|r| snug_wide(*r).0).sum::<i32>();
        if n == 1 { return (!rooms.is_empty() && sum(rooms) <= w).then(|| (sum(rooms), vec![rooms.to_vec()])); }
        (1..rooms.len()).filter(|&i| sum(&rooms[..i]) <= w).filter_map(|i| { let (s, mut v) = cut(&rooms[i..], n - 1, w)?; v.insert(0, rooms[..i].to_vec()); Some((s.max(sum(&rooms[..i])), v)) }).min_by_key(|c| c.0)
    }
    if n == 0 || n > rooms.len() { return None; }
    cut(rooms, n, w).map(|c| c.1)
}
/// How many rooms, on how many floors, in `w` × `h` px: as many rooms as fit, on as few floors as hold them.
fn snug_fit(w: i32, h: i32) -> Option<(usize, i32)> {
    // (a narrow porch's sign is under the list's plank: a row between them)
    let most = (h - if w < 116 { SOIL + 4 } else { SOIL }) / FLOOR;
    (FEWEST..=9).rev().find_map(|r| { let v = snug_rooms(r); (1..=most).find(|&n| snug_floors(&v, n as usize, w).is_some()).map(|n| (r, n)) })
}
/// The seats of a room `w` px wide, from its left wall: the big layouts' own where it is as wide as there.
fn snug_seats(r: R, w: i32, dorm: bool) -> Vec<(i32, i32, Seat, i8)> {
    use Seat::*;
    match r {
        R::Study if w < 76 => { let mut v = vec![(22, 0, Chair, 1), (38, 0, Floor, -1)]; if w >= 64 { v.push((w - 12, 0, Lectern, -1)); } v.push((8, 9, Shelf, -1)); v }
        R::Press if w < 76 => { let mut v = vec![(16, 0, Stool, 1), (if w >= 66 { 48 } else { 42 }, 0, PressBar, 0)]; if w >= 66 { v.insert(1, (32, 0, Stool, -1)); } v }
        R::Shop if w < 76 => { let mut v = vec![(10, 0, Bench, 1), (26, 4, Bench, -1), (42, 3, Crate, 0)]; if w >= 68 { v.push((56, 0, Anvil, 1)); } v }
        R::Engine if w < 88 => if w >= 68 { vec![(24, 0, Stoke, 1), (48, 12, Gauge, 1), (w - 8, 0, Stoke, -1)] } else { vec![(24, 0, Stoke, 1), (w - 7, 0, Stoke, -1)] },
        r => open_seats(r, w, dorm),
    }
}
/// The layout: `n` rooms on `floors` floors in `w` × `h` px, the turf at `crust`, a machine `band` px high (0: none).
fn rw_snug(w: i32, h: i32, crust: i32, n: usize, floors: i32, band: i32) -> Rw {
    const TH: i32 = 32;
    let names = snug_rooms(n);
    let plan = snug_floors(&names, floors as usize, w).unwrap_or_else(|| vec![names.clone()]);
    let tiers: Vec<(i32, i32)> = (0..floors).map(|i| { let f = h - band - 5 - (floors - 1 - i) * FLOOR; (f - TH, f) }).collect();
    let mut rooms: Vec<Rm4> = vec![]; let mut scope = 0;
    for (row, &t) in plan.iter().zip(&tiers) {
        // (what is over goes to those that miss it most)
        let least: i32 = row.iter().map(|r| snug_wide(*r).0).sum(); let miss = |r: &R| { let (a, b) = snug_wide(*r); b - a + 6 }; let all: i32 = row.iter().map(miss).sum();
        let (mut x0, mut got) = (0, 0); let mut upto = 0;
        for (i, r) in row.iter().enumerate() {
            upto += miss(r); let more = (w - least).max(0) * upto / all.max(1) - got; got += more;
            let x1 = if i + 1 == row.len() { w } else { (x0 + snug_wide(*r).0 + more) / 2 * 2 };
            let seats: Vec<_> = snug_seats(*r, x1 - x0, n == 9).into_iter().map(|s| (s.0 + x0, s.1, s.2, s.3)).collect();
            if *r == R::Web { scope = x0 + 7; }
            rooms.push(rm4(*r, snug_name(*r), x0, x1, t, &seats)); x0 = x1;
        }
    }
    // a ladder from each floor to the next: where it is furthest from anyone's seat, by a wall if it can
    let mut shafts: Vec<Shaft> = vec![];
    for p in tiers.windows(2) {
        let on = |f: i32| rooms.iter().filter(move |q| q.fy == f);
        let clear = |x: i32| {
            let near = |f: i32| on(f).flat_map(|q| q.spots.iter()).map(|s| (s.0 - x).abs()).min().unwrap_or(99);
            let walls = on(p[0].1).chain(on(p[1].1)).flat_map(|q| [q.x0, q.x1]).map(|v| (v - x).abs()).min().unwrap_or(99);
            let last = shafts.last().map_or(99, |s| (s.x - x).abs()).min((x - 12).abs());
            // (not into the water, nor through the boiler)
            let wet = on(p[1].1).any(|q| x >= q.x0 && x < q.x1 && (q.r == R::Lounge || q.r == R::Dorm || q.r == R::Engine && x < q.x0 + 36));
            (near(p[1].1).min(near(p[0].1) + 3).min(12) * 4 + last.min(14) * 3 - if walls < 6 { 60 } else { 0 } - if wet { 9 } else { 0 } - walls.min(12) / 3, x)
        };
        let x = (8..w - 7).map(clear).max().map_or(w - 8, |c| c.1);
        shafts.push(Shaft { x, top: p[0].1, bot: p[1].1, k: Ek::Climb });
    }
    // the machine's end: the still only where the kilns keep a line of their own
    let gx = if band == 0 { w } else if w >= WIDE { w * 13 / 20 / 2 * 2 } else if w >= 240 { (152 + (w - 240) / 4) / 2 * 2 } else if w >= 216 { (w - 88) / 2 * 2 } else { w / 2 * 2 };
    Rw { w, h, crust, gy: crust + 4, vault: (w - 6, crust, w, crust), boil: (0, h - band, w, h), shafts, hatch: 12, trunk: w - 26, vent: 0, scope, z: Sz4::Mid, open: true, gx, mech: band > 0, still: band > 0 && w >= 216, vein: tiers[0].0 - crust >= 12, tiers, rooms }
}
/// The sky where there is no garden to show one: a strip of the hour's colour over the turf.
fn bare_sky(cv: &mut Canvas, to: i32, hour: f64, heat: f32) {
    const SKY: [[Rgb; 2]; 5] = [[hx(0x0e1838), hx(0x30406e)], [hx(0x6458a8), hx(0xf0b4a4)], [hx(0x5a98e2), hx(0xcfe6f8)], [hx(0x8a6ab4), hx(0xf0a88c)], [hx(0x3a0c14), hx(0xa83420)]];
    let w = crate::ui::hd::rig::weights(hour); let hot = sstep((heat - 2.2).clamp(0.0, 0.8) / 0.8); let n = cv.w as usize;
    let at = |j: usize| { let mut c = [0.0; 3]; for (s, k) in SKY.iter().zip(w) { for (c, v) in c.iter_mut().zip(s[j]) { *c += v * k; } } mix(c, SKY[4][j], hot) };
    let (a, b) = (at(0), at(1));
    for y in 0..to.clamp(0, cv.h) as usize { cv.px[y * n..(y + 1) * n].fill(mix(a, b, (y as f32 + 0.5) / to as f32)); }
}
