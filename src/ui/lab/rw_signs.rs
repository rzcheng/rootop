// ================================================================ THE SIGNS: every word of the scene has something to be written on
// A word is terminal text: a cell is 2×4 std px, its row starts on a multiple of 4. So each board, plate and slab
// here is drawn round its cells, and the letters sit exactly in it. What stays put is drawn once a layout (`Stamp`).
// - a name board hangs on two cords under each room's ceiling beam, in the room's colour, clear of pipes and ladders;
// - the porch has the one lit sign of the whole view: amber, with its own glow, while anyone waits on you;
// - a ticket is a small lit plate with its number, set at its waiter's feet;
// - the machine's words are on flat stones in the soil.
/// what a lit sign's letters are cut out of
const SIGN_INK: Rgb = hx(0x2a1206);
const SIGN_LIT: Rgb = hx(0xffd27a);
/// the soil's flat stones, and the words on them: what it is, its figure
const STONE: [Rgb; 4] = [hx(0x3c3c48), hx(0x262731), hx(0x1b1c25), hx(0x0c0c12)];
const STONE_T: Rgb = hx(0x8d90a4);
const STONE_N: Rgb = hx(0xd3d6e2);

/// How a name board's ends are cut.
#[derive(Clone, Copy, PartialEq)]
enum End { Square, Round, Point, Notch }
/// A room's board: (its wood or metal, its edge, its letters) and its ends.
fn board_look(r: R) -> ([Rgb; 3], End) {
    match r {
        R::Web => ([hx(0x123a44), hx(0x4aa6b4), hx(0xbfeaf0)], End::Notch),
        R::Study => ([hx(0x1c3a22), hx(0x66a860), hx(0xd2ecc0)], End::Square),
        R::Press => ([hx(0x421c34), hx(0xb05c86), hx(0xf2cbdc)], End::Notch),
        R::Shop => ([hx(0x1c2f48), hx(0x5c86b4), hx(0xc8def4)], End::Square),
        R::Meet => ([hx(0x3a3420), hx(0xa89c70), hx(0xf2f0d0)], End::Point),
        R::Engine => ([hx(0x431c20), hx(0xb0525a), hx(0xf4cdc8)], End::Square),
        R::Lounge => ([hx(0x0f3c3c), hx(0x40a89c), hx(0xbdf0e2)], End::Round),
        R::Dorm => ([hx(0x282250), hx(0x7a6cc4), hx(0xd6cff8)], End::Round),
        _ => ([hx(0x2c2420), hx(0x7a6a5c), hx(0xe0d8cc)], End::Square),
    }
}
/// A room's name board: the px its first letter starts at (its row: a multiple of 4), and its width in cells (the
/// name, a gap, the head count).
#[derive(Clone, Copy, Debug)]
struct NameBoard { r: R, name: &'static str, x: i32, y: i32, n: i32 }
impl NameBoard {
    /// the board's outside (std px)
    fn rect(&self) -> [i32; 4] { [self.x - 3, self.y - 1, self.x + 2 * self.n + 3, self.y + 5] }
}
/// The first text row a board can hang on under ceiling `c`: just under the beam.
fn board_row(c: i32) -> i32 { (c + 1 + 3).div_euclid(4) * 4 }
/// Where each room's name hangs, for a layout: as near its left corner as leaves it whole, clear of the ladders,
/// poles and pipes that come through the ceiling and of whoever sits or climbs high enough to reach it.
fn name_boards(rw: &Rw) -> Vec<NameBoard> {
    rw.rooms.iter().filter(|q| q.r != R::Front).map(|q| {
        let (y, n) = (board_row(q.ceil), q.name.chars().count() as i32 + 2);
        // (px spans along the ceiling that something else has)
        let mut busy: Vec<(i32, i32)> = vec![];
        for s in &rw.shafts { if s.bot >= q.fy && s.top < q.fy || s.top == q.fy { busy.push((s.x - 5, s.x + 6)); } }
        if q.r == R::Web { busy.push((rw.scope - 3, rw.scope + 4)); busy.push((q.x1 - 10, q.x1)); }
        for (p, _) in q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Wire) { busy.push((p.0 + 2, p.0 + 9)); }
        for p in &q.spots { if p.1 - 19 < y + 5 { busy.push((p.0 - 9, p.0 + 10)); } }
        let x0 = q.x0 + 7 + (q.x0 + 7).rem_euclid(2);
        let at = |n: i32| (x0..=q.x1 - 6 - 2 * n).step_by(2).find(|&x| busy.iter().all(|s| x + 2 * n + 3 <= s.0 || x - 3 >= s.1));
        // (where the head count does not fit between two pipes, the pips say it alone)
        let (x, n) = [n, n - 2].into_iter().find_map(|n| Some((at(n)?, n))).unwrap_or((x0, n));
        NameBoard { r: q.r, name: q.name, x, y, n }
    }).collect()
}

impl Sc {
    /// A board round a row of cells: `rect` is its outside; a lit top edge, a shaded foot, its ends cut as `end`.
    fn plank(&mut self, [x0, y0, x1, y1]: [i32; 4], [wood, edge, _]: [Rgb; 3], end: End) {
        let one = 1.0 / self.k as f32; let (fx0, fx1, fy0, fy1) = (x0 as f32, x1 as f32, y0 as f32, y1 as f32); let mid = (fy0 + fy1) * 0.5; let hh = (fy1 - fy0) * 0.5;
        self.each((x0, y0, x1, y1), |p, x, y, gx, gy| {
            let v = ((y - mid) / hh).abs();
            // how far in from the board's end this row starts
            let cut = match end { End::Square => if v > 0.9 { one } else { 0.0 }, End::Round => 2.2 * (1.0 - (1.0 - v * v).max(0.0).sqrt()), End::Point => 2.4 * v, End::Notch => if one < 1.0 && v < 0.36 || one == 1.0 && v > 0.8 { 1.0 } else { 0.0 } };
            let d = (x - fx0).min(fx1 - x) - cut;
            if d < 0.0 { return; }
            let side = d < one; let top = y - fy0 < one; let foot = fy1 - y < one;
            // (the grain runs along it)
            let g = hsh((gx / 7) + gy * 13, gy * 5 + 3); let face = mix(mix(wood, edge, 0.16 * (1.0 - (y - fy0) / (fy1 - fy0))), INK, if g > 0.8 { 0.16 } else if g < 0.16 { 0.08 } else { 0.0 });
            *p = if foot { mix(wood, INK, 0.62) } else if top { edge } else if side { mix(edge, INK, 0.28) } else if y - fy0 < 2.0 * one { mix(wood, INK, 0.3) } else { face };
        });
    }
    /// A name board as it always is (the words and the pips go on it each frame).
    fn rw_board_still(&mut self, b: &NameBoard, rw: &Rw) {
        let (look, end) = board_look(b.r); let edge = look[1]; let [x0, y0, x1, y1] = b.rect();
        let c = rw.room(b.r).map_or(y0 - 2, |q| q.ceil);
        // two cords from the beam, a nail at the end of each
        for x in [x0 + 4, x1 - 5] { self.r(x, c, x + 1, y0, mix(edge, INK, 0.45)); self.p1(x, c, mix(edge, WHITE, 0.25)); }
        self.plank([x0, y0, x1, y1], look, end);
        // what is the room's own: moss on the spring's, bolts on the shop's and the engine's, a star on the dorm's
        let f = |s: &mut Sc, x: f32, y: f32, c: Rgb| s.fra(x, y, x + 0.5, y + 0.5, c, 1.0);
        match b.r {
            R::Lounge => for (dx, c) in [(2, MOSS[1]), (3, MOSS[2]), (4, MOSS[1]), (x1 - x0 - 5, MOSS[2]), (x1 - x0 - 4, MOSS[1])] { self.p1(x0 + dx, y0, c); if self.k == 2 && dx % 2 == 1 { self.fine((x0 + dx) * 2, y0 * 2 + 2, c); } },
            R::Shop | R::Engine if self.k == 2 => for x in [x0 as f32 + 1.0, x1 as f32 - 1.5] { for y in [y0 as f32 + 1.0, y1 as f32 - 1.5] { f(self, x, y, mix(edge, WHITE, 0.3)); } },
            R::Dorm if self.k == 2 => { let (x, y) = (x0 as f32 + 1.5, y0 as f32 + 1.5); f(self, x, y, WHITE); for (dx, dy) in [(-0.5, 0.0), (0.5, 0.0), (0.0, -0.5), (0.0, 0.5)] { f(self, x + dx, y + dy, edge); } }
            _ => {}
        }
    }
    /// The names on their boards: brighter with someone in, the head count, and along the foot a pip for each one
    /// there in its project's colour.
    fn rw_boards(&mut self, cx: &Cx, boards: &[(NameBoard, Stamp)]) {
        for (b, still) in boards {
            let [wood, _, ink] = board_look(b.r).0; let on = cx.lit(b.r); let [x0, _, _, y1] = b.rect();
            self.keep.push(b.rect());
            // (darker in an empty room, and by night; its letters are always there to read)
            self.stamp_lit(still, (0.7 + 0.3 * on) * (1.0 - 0.28 * self.nf));
            let here: Vec<usize> = (0..cx.ags.len()).filter(|&i| cx.ats[i].st == St::Parked && cx.ats[i].room == b.r).collect();
            self.tp(b.x, b.y, b.name, mix(mix(ink, wood, 0.38), ink, on), 0.0);
            if !here.is_empty() && b.n > b.name.chars().count() as i32 { self.tb(b.x + 2 * (b.n - 1), b.y, &here.len().to_string(), mix(ink, WHITE, 0.5), 0.0); }
            for (j, &i) in here.iter().enumerate().take(((2 * b.n + 2) / 3) as usize) { let x = x0 + 3 + 3 * j as i32; let (body, light) = cx.ags[i].hue;
                self.r(x, y1 - 1, x + 2, y1, light); if self.k == 2 { self.fra(x as f32, y1 as f32 - 0.5, x as f32 + 2.0, y1 as f32, body, 1.0); } }
        }
    }

    /// The porch's sign, on the beam over its line: how many need you and the oldest wait. Lit, with the light of
    /// it on the wood and the earth round it, while anyone waits (the one place in the view that shines amber); a
    /// plain dark board that says "all clear" when nobody does. In front of everything: nobody's letter covers it.
    fn porch_sign(&mut self, rw: &Rw, n: usize, oldest: f64, on: f32) {
        let Some(q) = rw.room(R::Front) else { return };
        let (long, lx) = (q.x1 - porch_line_x(rw, q) >= 56, porch_line_x(rw, q));
        let cells = if long { 24 } else { 16 };
        let ly = (q.ceil - 2).div_euclid(4) * 4;
        let on = if n > 0 { on.max(0.35) } else { on };
        let say = if n == 0 { "all clear".to_string() } else if long { format!("{n} need you · oldest {}", age_s(oldest)) } else { format!("{n} need you · {}", age_s(oldest)) };
        let len = say.chars().count() as i32; let cells = cells.max(len);
        let (x0, x1, y0, y1) = (lx - 3, lx + 2 * cells + 3, ly - 2, ly + 6);
        let c = age_c(oldest); let k = self.k; let one = 1.0 / k as f32;
        // the light of it
        let breath = if self.calm { 1.0 } else { 0.9 + 0.1 * (self.t * 1.6).sin() as f32 };
        if on > 0.01 { const R0: i32 = 13; let (fx0, fx1, fy0, fy1) = (x0 as f32, x1 as f32, y0 as f32, y1 as f32); let a0 = (0.5 - 0.2 * self.nf) * on * breath;
            self.each((x0 - R0, y0 - R0, x1 + R0, y1 + R0), |p, x, y, _, _| { let dx = (fx0 - x).max(x - fx1).max(0.0); let dy = (fy0 - y).max(y - fy1).max(0.0); let d = dx * dx + dy * dy; if d > (R0 * R0) as f32 || d == 0.0 { return; } let u = 1.0 - d.sqrt() / R0 as f32; let a = a0 * u * u;
                *p = [(p[0] + c[0] * a).min(255.0), (p[1] + c[1] * a * 0.82).min(255.0), (p[2] + c[2] * a * 0.6).min(255.0)]; }); }
        // two iron straps up into the earth, the bronze frame, the glass
        let frame = mix(hx(0x2c2420), hx(0x9a5420), on);
        for x in [x0 + 5, x1 - 7] { self.r(x, y0 - 3, x + 2, y0, mix(STEEL[1], INK, 0.3)); self.r(x, y0 - 3, x + 1, y0, STEEL[2]); }
        let (w, h) = ((x1 - x0) as f32, (y1 - y0) as f32);
        self.each((x0, y0, x1, y1), |p, x, y, _, _| { let (u, v) = (x - x0 as f32, y - y0 as f32); let (eu, ev) = (u.min(w - u), v.min(h - v)); let e = eu.min(ev);
            // (its corners rounded off)
            if eu + ev < 1.0 + one { *p = mix(*p, c, 0.4 * on); return; }
            if e < 1.0 { *p = if v < one { mix(frame, SIGN_LIT, 0.25 + 0.25 * on) } else if h - v < one { mix(frame, INK, 0.55) } else if e > 1.0 - one && k == 2 { mix(frame, INK, 0.5) } else { frame }; return; }
            // (the lamp behind the glass: brightest along the middle, and toward the top)
            let q = ((v - h * 0.45) / (h * 0.5)).powi(2) * 0.5 + ((u - w * 0.5) / (w * 0.5)).powi(4) * 0.45;
            let lit = mix(SIGN_LIT, c, (0.12 + q).min(1.0)); let dark = mix(hx(0x1c2420), hx(0x141a18), v / h);
            *p = mix(dark, lit, on * (0.92 + 0.08 * breath)); });
        // little bulbs along the frame, a slow ripple of light running through them
        if on > 0.3 { let m = (x1 - x0 - 6) / 5; let gap = (x1 - x0 - 1) as f32 / (m + 1) as f32; for j in 0..=m + 1 { let x = (x0 as f32 + j as f32 * gap).round(); if j == 0 || j == m + 1 { continue; }
            let a = on * if self.calm { 0.85 } else { 0.5 + 0.5 * ((self.t * 2.2 - j as f64 * 0.8).sin() * 0.5 + 0.5) as f32 };
            for (y, dy) in [(y0 as f32, -0.5), (y1 as f32 - 1.0, 0.5)] { let b = mix(c, hx(0xfff4d0), a); if k == 2 { self.fra(x - 0.5, y + 0.5 + dy * 0.2, x + 1.5, y + 1.0, mix(frame, b, 0.35), 1.0); self.fra(x, y + dy, x + 1.0, y + 1.0 + dy, b, 1.0); } else { self.fra(x, y, x + 1.0, y + 1.0, b, 1.0); } } } }
        let ink = if n == 0 { hx(0x8fd07a) } else { SIGN_INK }; let tx = lx + 2 * ((cells - len) / 2);
        self.tb(tx, ly, &say, if n == 0 { ink } else { mix(hx(0xffe0a0), ink, ((on - 0.3) * 3.0).clamp(0.0, 1.0)) }, 0.0);
        self.keep.push([x0, y0, x1, y1]);
    }

    /// A ticket's plate: its number cut out of a small lit plate in the wait's colour, over the cells at (`lx`,
    /// `ly`). `foot`: a notch that points up at whose it is; `a`: how much of it shows.
    fn ticket_plate(&mut self, lx: i32, ly: i32, s: &str, c: Rgb, foot: bool, a: f32) {
        if a <= 0.0 { return; }
        let w = 2 * s.chars().count() as i32; let (x0, x1) = (lx as f32 - 1.0, (lx + w) as f32 + 1.0); let half = if self.k == 2 { 0.5 } else { 0.0 }; let (y0, y1) = (ly as f32 - half, (ly + 4) as f32);
        // (its light on the beam)
        self.glow((x0 + x1) * 0.5, (y0 + y1) * 0.5, 6.0, c, 0.22 * a);
        let one = 1.0 / self.k as f32;
        // (its corners cut, where a px is small enough to lose)
        let cut = if self.k == 2 { one } else { 0.0 };
        self.fra(x0, y0 + cut, x1, y1 - cut, c, a); self.fra(x0 + cut, y0, x1 - cut, y1, c, a);
        self.fra(x0 + cut, y0, x1 - cut, y0 + one, mix(c, SIGN_LIT, 0.75), a); if self.k == 2 { self.fra(x0 + one, y1 - one, x1 - one, y1, mix(c, INK, 0.45), a); }
        if foot { let m = ((x0 + x1) * 0.5).floor(); self.fra(m - 0.5, y0 - 0.5, m + 1.0, y0, c, a); if self.k == 2 { self.fra(m, y0 - 1.0, m + 0.5, y0 - 0.5, c, a); } }
        if a > 0.5 { self.tb(lx, ly, s, SIGN_INK, 0.0); }
    }

    /// Words on a flat stone in the soil, from the cell at (`lx`, `ly`), a line a row: (word, the px it starts at from
    /// `lx`, its colour).
    fn soil_slab(&mut self, lx: i32, ly: i32, cells: i32, lines: &[Vec<(String, i32, Rgb)>]) {
        let (x0, x1, y0, y1) = (lx - 3, lx + 2 * cells + 3, ly - 1, ly + 4 * lines.len() as i32 + 1); let one = 1.0 / self.k as f32; let (w, h) = ((x1 - x0) as f32, (y1 - y0) as f32);
        self.each((x0, y0, x1, y1), |p, x, y, gx, gy| {
            let (u, v) = (x - x0 as f32, y - y0 as f32);
            // (a stone, not a box: its corners worn round, a chip off its edge here and there)
            let c = (3.0 - v.min(h - v)).max(0.0) / 3.0; let e = u.min(w - u) - 2.4 * (1.0 - (1.0 - c * c).max(0.0).sqrt());
            if e < 0.0 { return; }
            let g = hsh(gx * 3 + 11, gy * 7 + x0); let c = mix(STONE[1], STONE[2], v / h);
            *p = if v < one { if hsh(gx / 3, x0) > 0.2 { STONE[0] } else { STONE[1] } } else if h - v < one || e < one { STONE[3] } else if g > 0.95 { mix(c, STONE[0], 0.45) } else if g < 0.05 { mix(c, INK, 0.3) } else { c }; });
        for (j, l) in lines.iter().enumerate() { for (s, dx, c) in l { self.tp(lx + dx, ly + 4 * j as i32, s, *c, 0.0); } }
        self.keep.push([x0, y0, x1, y1]);
    }
    /// One line of them: each word a space after the last.
    fn soil_words(&mut self, lx: i32, ly: i32, words: &[(&str, Rgb)]) {
        let mut n = 0; let l = words.iter().map(|(s, c)| { let x = 2 * n; n += s.chars().count() as i32 + 1; (s.to_string(), x, *c) }).collect();
        self.soil_slab(lx + lx.rem_euclid(2), ly, n - 1, &[l]);
    }
    /// The soil band's text row under the turf at `crust`.
    fn soil_row(crust: i32) -> i32 { (crust + 2 + 3).div_euclid(4) * 4 }
}

#[cfg(test)]
mod sign_tests {
    use super::*;
    /// At every window each room's board hangs whole inside its room, on the cell grid, clear of the ladders and pipes
    /// that come through the ceiling there.
    #[test]
    fn a_board_is_cut_by_nothing() {
        for hd in [false, true] { for cols in (120..200).chain((200..420).step_by(7)) { for rows in [35, 41, 52, 65, 71, 90] {
            let rw = rw_of(LiveSize::fit(cols, rows, |h| crate::ui::works::garden_ground(h, hd, 1) + hd as i32).unwrap());
            let bs = name_boards(&rw); assert_eq!(bs.len(), rw.rooms.len() - 1);
            for b in &bs { let q = rw.room(b.r).unwrap(); let at = format!("{cols}x{rows}: {b:?}"); let [x0, y0, x1, y1] = b.rect();
                assert!(b.x % 2 == 0 && b.y % 4 == 0, "{at}: off the cells"); assert!(x0 >= q.x0 + 3 && x1 <= q.x1 - 3 && y0 > q.ceil - 1 && y1 < q.ceil + 12, "{at}: out of its room");
                let mut pipes: Vec<(i32, i32)> = rw.shafts.iter().filter(|s| s.top < q.fy && s.bot >= q.fy || s.top == q.fy).map(|s| (s.x - 4, s.x + 5)).collect();
                if b.r == R::Web { pipes.push((rw.scope - 2, rw.scope + 3)); pipes.push((q.x1 - 9, q.x1 - 3)); pipes.extend(q.spots.iter().zip(&q.kinds).filter(|(_, k)| **k == Seat::Wire).map(|(p, _)| (p.0 + 3, p.0 + 8))); }
                for p in pipes { assert!(x1 <= p.0 || x0 >= p.1, "{at}: {p:?} goes through it"); } }
        } } }
    }
}
