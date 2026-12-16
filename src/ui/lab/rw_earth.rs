// ================================================================ Rooms carved out of the earth
// Each room has its own colours (`hue`), its own back wall (`back`) and its own ceiling line
// (`roof`), so it is known by its shape and colour before anything in it is read. A wall is three
// layers deep: what lies behind it (arches, shelves, comb cells, the cave mouth), the wall, and the
// rim of earth it is dug out of. All of it is painted once per layout and then lit.

/// A room's colours: its wall from deepest to palest, its furniture's timber, its lamps' light.
struct Hue { w: [Rgb; 5], wood: [Rgb; 4], key: Rgb }
fn hue(r: R) -> Hue {
    let h = |w: [u32; 5], t: [u32; 4], key: u32| Hue { w: w.map(hx), wood: t.map(hx), key: hx(key) };
    match r {
        // the porch: rosewood and old rose plaster, cream light
        R::Front => h([0x2a1422, 0x47202f, 0x66323f, 0x8c5358, 0xd2a69c], [0x34181e, 0x57292c, 0x7c4440, 0xa97066], 0xfff0dc),
        // the periscope: an observatory under a deep teal dome
        R::Web => h([0x07202e, 0x0d3444, 0x15505e, 0x2a7a82, 0x8fd6d0], [0x12262c, 0x234049, 0x3f6468, 0x7c9c94], 0xc4ecff),
        // the study: a walnut library, moss on it, green glass lamps
        R::Study => h([0x14231a, 0x1f3a26, 0x305636, 0x4c7a48, 0xa4c284], [0x2c1916, 0x4b2c25, 0x6f4638, 0x9c6c56], 0xf6f8cc),
        // the press: plum paper over cream boards
        R::Press => h([0x34142e, 0x52244a, 0x763862, 0x9c547e, 0xe6b4c8], [0x361c2a, 0x5a3244, 0x865664, 0xbc9092], 0xfff2e4),
        // the workshop: slate blue stone, steel
        R::Shop => h([0x161f38, 0x243450, 0x374b70, 0x577399, 0xacc4e0], [0x2a2838, 0x474658, 0x6c6a78, 0x9c9aa0], 0xe4eeff),
        // the hive: wax and comb, a muted olive honey
        R::Meet => h([0x2a2410, 0x463c1e, 0x6a5c34, 0x92825a, 0xdcd0a4], [0x342a18, 0x584828, 0x7e6c46, 0xaa9a74], 0xfff4d0),
        // the engine: iron and coal
        R::Engine => h([0x1a181f, 0x302e38, 0x484652, 0x6a6876, 0xbcb8c6], [0x1c1c22, 0x36353e, 0x585662, 0x8e8c98], 0xf0ecf4),
        // the hot spring: a turquoise grotto
        R::Lounge => h([0x06282c, 0x0b444a, 0x146a6c, 0x2f968e, 0x9af0dc], [0x24302e, 0x40524c, 0x647a70, 0x9ab0a0], 0xa4f6e8),
        // the dorm: a violet cave with glow-worms
        R::Dorm => h([0x170f36, 0x271c54, 0x3c2e78, 0x5c4aa0, 0xb8a8f0], [0x2a2044, 0x463864, 0x6a5a8c, 0x9c8cba], 0xc8bcff),
        R::Out => h([0x202020; 5], [0x202020; 4], 0xffffff),
    }
}
/// the earth the rooms are dug out of: a cool umber, so the rooms' own colours stand out of it
const DUG: [Rgb; 4] = [hx(0x150e12), hx(0x21161a), hx(0x2f2024), hx(0x4a3434)];
/// the cream boards of the press
const BOARDS: [Rgb; 4] = [hx(0x4c3444), hx(0x84686e), hx(0xa88e8c), hx(0xd2bcae)];

/// smooth noise, 0 to 1
fn vn(x: f32, y: f32, s: i32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor()); let (u, v) = (sstep(x - ix), sstep(y - iy)); let h = |a: i32, b: i32| hsh(ix as i32 + a + s * 131, iy as i32 + b + s * 57);
    let (t, b) = (h(0, 0) + (h(1, 0) - h(0, 0)) * u, h(0, 1) + (h(1, 1) - h(0, 1)) * u); t + (b - t) * v
}
/// A ramp's colour at `v` (0 to its last), in half steps, two neighbours checkered where they meet.
fn tone(w: &[Rgb], v: f32, gx: i32, gy: i32) -> Rgb {
    let b = [0.0, 0.5, 0.75, 0.25][((gx & 1) + 2 * (gy & 1)) as usize]; let n = (w.len() - 1) as f32 * 2.0;
    let j = (v * 2.0 + (b - 0.375) * 0.3).clamp(0.0, n).round() as usize; if j % 2 == 0 { w[j / 2] } else { mix(w[j / 2], w[j / 2 + 1], 0.5) }
}
/// The hexagon (pointy side up, `s` from its middle to a corner) at (`x`, `y`): its column and row,
/// how far out from its middle (1 at its edge), and where in it (-1 to 1, right and down).
fn hexes(x: f32, y: f32, s: f32) -> (i32, i32, f32, f32, f32) {
    let (w, h) = (s * 1.732, s * 1.5); let mut best = (f32::MAX, 0, 0, 0.0, 0.0);
    let r0 = (y / h).floor() as i32;
    for r in r0..=r0 + 1 { let o = if r.rem_euclid(2) == 1 { 0.5 } else { 0.0 }; let c = (x / w - o).round() as i32;
        let (dx, dy) = (x - (c as f32 + o) * w, y - r as f32 * h); let d = dx * dx + dy * dy; if d < best.0 { best = (d, c, r, dx, dy); } }
    let (_, c, r, dx, dy) = best; let (a, b) = (dx.abs(), dy.abs()); let d = (a / (w * 0.5)).max((a * 0.5 + b * 0.866) / (w * 0.5));
    (c, r, d, dx / s, dy / s)
}
/// How many bays a room's wall is divided into, each about `about` std px wide, and their width.
fn bays(q: &Rm4, about: f32) -> f32 { let w = (q.x1 - q.x0) as f32; w / (w / about).round().max(1.0) }
/// the bunks' middles in the dorm
fn bunk_xs(q: &Rm4) -> Vec<i32> { let mut xs: Vec<i32> = q.spots.iter().zip(&q.kinds).filter(|(_, k)| matches!(k, Seat::Bunk(_))).map(|(p, _)| p.0).collect(); xs.sort(); xs.dedup(); xs }

/// How far the earth hangs below a room's top at `x` (std px): the room's ceiling line.
fn roof(q: &Rm4, x: f32) -> f32 {
    let (a, b) = (x - q.x0 as f32 - 3.0, q.x1 as f32 - 3.0 - x); let e = a.min(b).max(0.0); let u = ((x - (q.x0 + q.x1) as f32 * 0.5) / ((q.x1 - q.x0) as f32 * 0.5 - 3.0)).clamp(-1.0, 1.0);
    let rag = 0.5 * vn(x * 0.7, q.ceil as f32, 3);
    match q.r {
        // a dome
        R::Web => 2.6 + 13.0 * (1.0 - (1.0 - u.abs().powf(3.2)).max(0.0).sqrt()),
        // a vault in three flat sides, as a comb cell's
        R::Meet => 2.8 + (8.0 - e * 0.75).max(0.0),
        // eaves: a chamfer either side, as under a roof
        R::Press => 2.6 + (6.0 - e).max(0.0),
        R::Engine => 2.6 + if e < 4.0 { 4.0 } else { 0.0 },
        R::Shop => 2.8,
        // stalactites, in clusters
        R::Lounge => { let mut d = 3.0 + 2.0 * vn(x * 0.16, 1.0, 9) + (4.0 - e * 0.6).max(0.0); let i0 = (x / 5.0).floor() as i32;
            for i in i0 - 1..=i0 + 1 { let h = hsh(i, 611); if h < 0.35 { continue; } let cx = (i as f32 + 0.5 + (hsh(i, 612) - 0.5) * 0.7) * 5.0; let (hw, l) = (1.0 + 1.5 * h, 2.0 + 7.0 * h * hsh(i, 613)); let t = (x - cx).abs() / hw; if t < 1.0 { d = d.max(3.0 + l * (1.0 - t)); } }
            d },
        // a scallop over each bunk
        R::Dorm => { let xs = bunk_xs(q); let w = if xs.len() > 1 { (xs[1] - xs[0]) as f32 } else { 25.0 }; let d = xs.iter().map(|&b| (x - b as f32 - 0.5).abs()).fold(f32::MAX, f32::min) / (w * 0.5); 2.6 + rag + 6.0 * (1.0 - (1.0 - d.min(1.0).powi(3)).max(0.0).sqrt()) }
        _ => 2.4 + rag + (3.5 - (e * (7.0 - e).max(0.0)).sqrt()).max(0.0) * (e < 3.5) as i32 as f32,
    }
}

/// A room's back wall at one scene px (`x`, `y` its middle, std px).
fn back(q: &Rm4, p: &Hue, x: f32, y: f32, gx: i32, gy: i32, k: i32) -> Rgb {
    let (x0, c, f) = (q.x0 as f32, q.ceil as f32, q.fy as f32); let (w, one) = (&p.w, 1.0 / k as f32); let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let grit = (hsh(ix * 3 + 7, iy * 5 + 1) - 0.5) * 0.35; let cloud = vn(x * 0.11, y * 0.17, q.r as i32) - 0.5; let t = |v: f32| tone(w, v, gx, gy);
    match q.r {
        R::Front => {
            if y > f - 13.0 { // rosewood panelling, a rail on top
                if y < f - 12.0 { return p.wood[3]; } if y < f - 11.0 { return p.wood[0]; }
                let b = ((x - x0) / 7.0).floor(); let u = (x - x0) - b * 7.0; let v = y - (f - 11.0);
                if u < one { return p.wood[0]; } let inset = u > 1.5 && u < 6.0 && v > 1.5 && v < 7.5;
                if inset { return if v < 1.5 + one || u < 1.5 + one { p.wood[0] } else if v > 7.5 - one { mix(p.wood[2], p.wood[3], 0.4) } else { mix(p.wood[1], INK, 0.12 + 0.2 * (hsh(ix, 5) < 0.3) as i32 as f32) }; }
                return mix(p.wood[1], p.wood[2], 0.35 + 0.5 * hsh(b as i32, 6));
            }
            // an arcade: a dark arch behind every bay, plaster between
            let bw = bays(q, 20.0); let u = (x - x0).rem_euclid(bw) - bw * 0.5; let hw = bw * 0.5 - 3.2; let spring = c + 11.0;
            let d = if y > spring { u.abs() / hw } else { (u / hw).hypot((y - spring) / 6.5) };
            if d < 1.0 { let dep = (1.0 - d) * hw; if dep < 1.0 { w[0] } else { t(0.75 + 0.9 * ((y - c) / 20.0) + cloud * 0.6) } }
            else if (d - 1.0) * hw < 1.0 { if u < 0.0 || y < spring - 3.0 { w[3] } else { w[2] } } else { t(1.9 + cloud + grit) }
        }
        R::Web => { // the dome's ribs and rings, stars painted between
            let (mx, hw) = ((q.x0 + q.x1) as f32 * 0.5, (q.x1 - q.x0) as f32 * 0.5); let up = f - y;
            if up < 9.0 { // a console along the foot of it
                if up > 8.0 { return p.wood[3]; } if up > 7.0 { return p.wood[0]; }
                let b = ((x - x0) / 9.0).floor(); let u = (x - x0) - b * 9.0; if u < one { return w[0]; }
                return if up > 2.0 && up < 6.0 && u > 2.0 && u < 8.0 { if up > 6.0 - one { w[0] } else { mix(w[1], w[0], 0.5) } } else { mix(p.wood[1], w[2], 0.3) };
            }
            let r = (1.0 - (up / 37.0).powi(2)).max(0.03).sqrt(); let s = (x - mx) / (hw * r) * 4.0; let off = (s - s.round()) * hw * r / 4.0;
            if off.abs() < 0.5 { return if off < 0.0 { mix(w[2], w[3], 0.55) } else { w[1] }; }
            for ring in [17.0f32, 25.0] { if (up - ring).abs() < 0.5 { return mix(w[2], w[1], 0.2); } }
            let n = hsh(ix * 7 + 3, iy * 11); if n > 0.982 && (k == 1 || (gx & 1, gy & 1) == (0, 0) || n > 0.994) { return if n > 0.992 { w[4] } else { w[3] }; }
            t(0.7 + 0.8 * (1.0 - up / 34.0) + cloud * 0.9)
        }
        R::Study => { // shelves from wall to wall, sunk in the moss
            let top = c + 5.5; let bw = bays(q, 23.0); let u = (x - x0).rem_euclid(bw); let post = u < 2.0 || u > bw - 1.0;
            if y < top || post { if post && y >= top { return if u < one || u > bw - 1.0 { p.wood[1] } else { mix(p.wood[0], p.wood[1], 0.4) }; } return t(1.9 + cloud * 1.4 + grit); }
            let row = ((y - top) / 8.0).floor(); let v = (y - top) - row * 8.0;
            if v < 1.0 { return mix(p.wood[1], p.wood[2], 0.5); } if v < 2.2 { return mix(p.wood[0], INK, 0.45); }
            // the books: dim, far back, a paler band on some
            let b = ((x - x0) / 2.5).floor() as i32; let ub = (x - x0) - b as f32 * 2.5; let h = hsh(b, row as i32 + 31 + q.x0); let tall = 2.6 + 2.6 * hsh(b, row as i32 + 77); let down = 8.0 - v;
            if down > tall || h < 0.12 { return mix(p.wood[0], INK, 0.35); }
            let cols = [hx(0x3c5c46), hx(0x5a3440), hx(0x34505e), hx(0x6a5448), hx(0x4a3c5c), hx(0x50683c)]; let bc = cols[(h * 97.0) as usize % 6];
            if ub < one { mix(bc, WHITE, 0.16) } else if h > 0.6 && (down - tall * 0.6).abs() < 0.5 { mix(bc, hx(0xd8d0b0), 0.4) } else { mix(bc, INK, 0.22) }
        }
        R::Press => {
            if y > f - 12.0 { // cream boards
                if y < f - 11.0 { return BOARDS[3]; } if y < f - 10.0 { return BOARDS[0]; }
                let b = ((x - x0) / 5.0).floor(); let u = (x - x0) - b * 5.0; if u < one { return BOARDS[0]; }
                return mix(BOARDS[1], BOARDS[2], 0.2 + 0.5 * hsh(b as i32, 8) + if u < 2.0 * one { 0.4 } else { 0.0 } - 0.3 * ((y - f + 10.0) / 10.0));
            }
            // plum paper: broad stripes, a small sprig printed on the pale ones
            let b = ((x - x0) / 7.0).floor(); let (u, pale) = ((x - x0) - b * 7.0, b as i32 % 2 == 0); let v = (y - c + if b as i32 % 4 == 0 { 0.0 } else { 4.0 }).rem_euclid(8.0);
            if pale { let (a, d) = ((u - 3.5).abs(), (v - 4.0).abs()); if a + d < 1.6 || (a < 0.5 && (v - 4.0) > 0.0 && d < 2.6) { return mix(w[3], w[4], 0.25); } }
            if u < one { return w[1]; } t(if pale { 2.1 } else { 1.5 } + cloud * 0.5)
        }
        R::Shop => { // dressed slate, staggered, each with a lit top edge
            let row = ((y - c) / 7.0).floor(); let o = hsh(row as i32, 3) * 9.0 + (row as i32 % 2) as f32 * 7.0; let b = ((x - x0 + o) / 14.0).floor(); let (u, v) = ((x - x0 + o) - b * 14.0, (y - c) - row * 7.0); let h = hsh(b as i32 * 5 + q.x0, row as i32 + 11);
            if u < one || v < one { return w[0]; } if v < 2.0 * one && u > 1.0 { return mix(w[2], w[3], 0.35 + 0.4 * h); } if v > 7.0 - one || u > 14.0 - one { return w[1]; }
            t(1.45 + h * 0.8 + cloud * 0.6 + grit * 0.8)
        }
        R::Meet => { // comb: open cells in shadow, cells of honey, a few capped with wax
            let (hc, hr, d, dx, dy) = hexes(x - x0 - 1.0, y - c + 1.0, 4.0); let h = hsh(hc * 3 + q.x0, hr * 7 + 5);
            if d > 0.86 { return if dy < -0.1 || dx < -0.4 { mix(w[3], w[2], 0.35) } else { mix(w[2], w[3], 0.25) }; }
            let deep = (0.86 - d) * 3.5; let lit = dy * 0.8 + dx * 0.5;
            if h < 0.42 { if lit < -0.25 { w[0] } else { t(0.35 + 0.6 * lit.max(0.0)) } }
            else if h < 0.8 { if deep < 0.5 && lit < 0.0 { w[1] } else if (dx + 0.25).abs() < 0.16 && dy < -0.05 && dy > -0.45 { w[4] } else { t(1.5 + 0.5 * lit + h * 0.4) } }
            else { t(2.45 - 0.5 * lit + grit) }
        }
        R::Engine => { // riveted iron, streaked under the rivets; darker at the foot with coal dust
            let row = ((y - c) / 10.0).floor(); let o = (row as i32 % 2) as f32 * 9.0; let b = ((x - x0 + o) / 18.0).floor(); let (u, v) = ((x - x0 + o) - b * 18.0, (y - c) - row * 10.0); let h = hsh(b as i32 + q.x0 * 3, row as i32 + 21);
            if u < one || v < one { return w[0]; } if v < 2.0 * one { return mix(w[2], w[3], 0.5); }
            let riv = ((u - 2.0).rem_euclid(4.5), v); if riv.0 < 1.0 && (1.5..2.5).contains(&riv.1) { return if k == 2 && (riv.0 > 0.5 || riv.1 > 2.0) { w[1] } else { w[3] }; }
            if riv.0 < 0.7 && v > 2.5 && v < 4.0 + 4.0 * hsh(ix, row as i32) && h > 0.4 { return mix(w[2], hx(0x6a3c44), 0.45); }
            t(1.5 + 0.6 * h + cloud * 0.8 + grit - 0.7 * ((y - f + 9.0) / 9.0).max(0.0))
        }
        R::Lounge => { // rock in facets, wet; light comes through from behind the fall
            let (cw, ch) = (8.0f32, 6.0f32); let (cx, cy) = ((x / cw).floor() as i32, (y / ch).floor() as i32); let mut a = (f32::MAX, 0.0, 0.0, 0); let mut second = f32::MAX;
            for j in cy - 1..=cy + 1 { for i in cx - 1..=cx + 1 { let (px, py) = ((i as f32 + 0.15 + 0.7 * hsh(i, j * 3 + 601)) * cw, (j as f32 + 0.15 + 0.7 * hsh(i, j * 3 + 602)) * ch); let (dx, dy) = ((x - px) / cw, (y - py) / ch); let d = dx.hypot(dy);
                if d < a.0 { second = a.0; a = (d, dx, dy, i * 31 + j); } else if d < second { second = d; } } }
            let glow = (1.0 - ((x - fall_x(q) as f32) / 22.0).hypot((y - c - 13.0) / 13.0)).max(0.0);
            if second - a.0 < 0.07 { return mix(w[0], w[2], glow * 0.8); }
            t(0.9 + 1.2 * hsh(a.3, 603) - (a.1 + a.2 * 1.3) * 1.1 + 1.5 * glow + grit * 0.6)
        }
        R::Dorm => { // soft stone in folds, flecks of mica
            let n = hsh(ix * 5 + 1, iy * 9 + 2); if n > 0.985 { return w[if n > 0.994 { 4 } else { 3 }]; }
            let fold = ((y - c) * 0.42 + 2.2 * (x * 0.075 + 0.6).sin() + 1.6 * vn(x * 0.09, y * 0.1, 5)).sin(); t(1.5 + 0.75 * fold + cloud * 0.8)
        }
        R::Out => w[1],
    }
}
/// A room's floor, seen a little from above: `v` 0 at the wall to 1 at the front.
fn ground_px(q: &Rm4, p: &Hue, x: f32, v: f32, gx: i32, gy: i32) -> Rgb {
    let u = x - q.x0 as f32; let mid = (q.x1 - q.x0) as f32 * 0.5; let fan = (u - mid) / (0.86 + 0.14 * v); let lit = 0.25 + 0.75 * v;
    match q.r {
        // tiles
        R::Web | R::Engine => { let b = (fan / 5.0).floor() as i32 + (v > 0.5) as i32; let (a, d) = if q.r == R::Web { (p.w[2], p.w[1]) } else { (p.w[3], p.w[1]) }; mix(if b % 2 == 0 { a } else { d }, INK, 0.35 * (1.0 - lit)) }
        R::Dorm | R::Lounge => mix(p.w[1], p.w[3], lit * (0.4 + 0.3 * vn(x * 0.3, gy as f32, 2))),
        // boards
        _ => { if (fan / 7.0 - (fan / 7.0).round()).abs() * 7.0 < 0.35 { return mix(p.wood[0], INK, 0.2); } let _ = gx; mix(p.wood[1], p.wood[2], lit * (0.6 + 0.4 * hsh((fan / 7.0).round() as i32, 12))) }
    }
}

impl Sc {
    /// The room itself: its back wall, its floor, and what is far behind.
    fn rw_chamber2(&mut self, q: &Rm4) {
        let (x0, x1, c, f, k) = (q.x0, q.x1, q.ceil, q.fy, self.k); let p = hue(q.r);
        self.each((x0, c, x1, f), |d, x, y, gx, gy| *d = back(q, &p, x, y, gx, gy, k));
        self.each((x0, f - 3, x1, f), |d, x, y, gx, gy| *d = ground_px(q, &p, x, (y - (f - 3) as f32) / 3.0, gx, gy));
        // (the wall's foot: a dark line where the floor meets it)
        self.ra(x0, f - 4, x1, f - 3, INK, 0.4);
        match q.r {
            R::Web => { // two constellations on the dome, clear of the glass
                let w = (x1 - x0) as f32; let sky: [(f32, &[(f32, f32)]); 2] = [(w * 0.30, &[(0.0, 11.0), (4.0, 8.0), (8.0, 9.5), (11.0, 6.5), (8.0, 9.5), (9.0, 13.5)]), (w * 0.72, &[(0.0, 8.0), (3.5, 11.5), (0.5, 15.0), (-3.5, 12.0), (0.0, 8.0), (-1.0, 4.8)])];
                for (ox, pts) in sky { let at = |p: (f32, f32)| (x0 as f32 + ox + p.0, c as f32 + p.1); for s in pts.windows(2) { self.thin(at(s[0]), at(s[1]), mix(p.w[2], p.w[3], 0.6)); } for &s in pts { let (a, b) = at(s); self.fpx(a, b, p.w[4]); } }
            }
            R::Lounge => { // the cave goes on behind the fall
                let wx = fall_x(q) as f32; self.each((x0 + 3, c, x1 - 3, f - 6), |d, x, y, _, _| { let e = ((x - wx) / 9.5).hypot((y - c as f32 - 13.0) / 9.5) + 0.12 * vn(x * 0.5, y * 0.5, 8); if e < 1.0 { *d = if e > 0.9 { p.w[0] } else if e > 0.62 { mix(p.w[2], p.w[3], 0.3) } else { mix(p.w[3], p.w[4], 0.35 * (1.0 - e)) }; } });
            }
            _ => {}
        }
    }
    /// What frames it: the earth it is dug out of (its ceiling line), a root post at either side,
    /// and the beam it stands on.
    fn rw_frame2(&mut self, q: &Rm4) {
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy); let p = hue(q.r); let one = 1.0 / self.k as f32;
        let edge = mix(DUG[3], p.w[3], 0.55); let hi = self.k;
        self.each((x0, c, x1, c + 18), |d, x, y, gx, gy| { let v = y - c as f32 - roof(q, x); if v > 2.4 { return; }
            // (its shadow on the wall; its lip, lit from below; the earth, a crumb here and there)
            *d = if v > 0.0 { mix(*d, INK, if v < 1.2 { 0.5 } else { 0.22 }) } else if v > -one { edge } else if v > -1.0 - one { DUG[2] } else { let n = hsh(gx / hi * 3 + 1, gy / hi * 7 + c); if n > 0.94 { DUG[3] } else if n < 0.12 { DUG[0] } else { DUG[1] } }; });
        // beams and trusses that belong to the room
        match q.r {
            R::Shop => { self.r(x0 + 3, c + 2, x1 - 3, c + 3, STEEL[1]); self.r(x0 + 3, c + 5, x1 - 3, c + 6, STEEL[0]); let mut x = x0 + 3; while x < x1 - 6 { self.ln((x as f32 + 0.5, c as f32 + 5.0), (x as f32 + 3.5, c as f32 + 3.0), STEEL[1], 0.5); self.ln((x as f32 + 3.5, c as f32 + 3.0), (x as f32 + 6.5, c as f32 + 5.0), STEEL[0], 0.5); x += 6; } }
            R::Press => { for s in [(x0 + 4, 1), (x1 - 5, -1)] { self.ln((s.0 as f32, c as f32 + 9.0), ((s.0 + s.1 * 6) as f32, c as f32 + 3.0), p.wood[2], 1.0); } }
            _ => {}
        }
        // root posts, a little twisted, a light along the side that faces the room
        for (px, d) in [(x0, 1.0f32), (x1 - 3, -1.0)] { self.each((px, c, px + 3, f), |e, x, y, gx, gy| {
            // (`u`: 0 at the earth's side, 3 at the room's; the grain winds round it)
            let u = if d > 0.0 { x - px as f32 } else { (px + 3) as f32 - x }; let w = 0.45 * (y * 0.33 + px as f32).sin(); let bark = hsh(gx, (gy as f32 * one + 3.0 * w) as i32 / 4 + px);
            *e = if u > 3.0 - one { mix(ROOT[3], p.w[3], 0.35) } else if u < one { DUG[0] } else if (u - 1.4 - w).abs() < one * 0.6 { ROOT[0] } else if u > 1.6 + w { if bark > 0.75 { ROOT[2] } else { ROOT[1] } } else if bark > 0.7 { ROOT[1] } else { mix(DUG[1], ROOT[0], 0.6) }; }); }
        // the floor: one beam, its front edge catching the room's light
        self.r(x0, f, x1, f + 1, mix(ROOT[3], p.w[4], 0.3)); self.r(x0, f + 1, x1, f + 3, mix(ROOT[1], p.w[2], 0.25)); self.r(x0, f + 3, x1, f + 5, DUG[1]); self.r(x0, f + 4, x1, f + 5, DUG[0]);
        let mut x = x0 + 5; while x < x1 { self.p1(x, f + 2, ROOT[0]); self.r(x - 3, f + 1, x - 1, f + 2, mix(ROOT[2], p.w[2], 0.25)); x += 11 + (hsh(x, f) * 5.0) as i32; }
    }
    /// What hangs in front, along the ceiling and down the walls: drawn over the furniture, thin,
    /// so it frames the room and hides nothing.
    fn rw_fringe(&mut self, q: &Rm4) {
        let (x0, x1, c) = (q.x0, q.x1, q.ceil); let w = x1 - x0; let p = hue(q.r); let hd = self.k == 2; let seed = q.r as i32 * 17;
        match q.r {
            R::Study | R::Front | R::Lounge => { // ivy, its leaves in pairs
                let (lf, dk) = match q.r { R::Lounge => (hx(0x5cb48a), hx(0x2a7460)), R::Front => (hx(0x7a9468), hx(0x44603e)), _ => (hx(0x7cac5a), hx(0x3e6c34)) };
                for i in 0..(w / 9).max(4) { let e = (i as f32 + 0.5) / (w / 9).max(4) as f32; let side = (e - 0.5).abs() * 2.0; if hsh(i, 91 + seed) > 0.35 + 0.65 * side { continue; }
                    let x = x0 as f32 + 4.0 + e * (w - 8) as f32; let top = c as f32 + roof(q, x) - 0.5; let len = 2.0 + (3.0 + 6.0 * side) * hsh(i, 92 + seed); let bend = (hsh(i, 93 + seed) - 0.5) * 2.0;
                    self.hair((x, top), (x + bend, top + len * 0.5), (x + bend * 0.6, top + len), dk, 1.4); let mut v = 1.0; let mut s = 1.0f32;
                    while v < len { let (lx, ly) = (x + bend * v / len, top + v); self.fpx(lx + s * if hd { 0.5 } else { 1.0 }, ly, lf); if hd { self.fpx(lx + s, ly, lf); self.fpx(lx + s, ly + 0.5, dk); } s = -s; v += 1.5; } }
            }
            R::Dorm | R::Meet => {} // (threads and wax: in the rooms' still things)
            _ => { // hair roots through the ceiling
                for i in 0..w / 12 { let x = x0 as f32 + 6.0 + hsh(i, 94 + seed) * (w - 12) as f32; let top = c as f32 + roof(q, x) - 0.5; let len = 2.0 + 4.0 * hsh(i, 95 + seed); self.hair((x, top), (x + 0.6, top + len * 0.5), (x + (hsh(i, 96 + seed) - 0.5) * 3.0, top + len), mix(ROOT[3], p.w[3], 0.4), 0.8); }
            }
        }
    }
}
