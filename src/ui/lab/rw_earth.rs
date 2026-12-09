// ================================================================ ROUND 5: rooms carved out of the earth
// One earth ramp for every room, tinted a little toward the room's own colour; root posts, hanging rootlets,
// stone where the work is hot, rock round the spring, glow-worms over the dorm. Pattern contrast stays at one step.
const EARTH: [Rgb; 4] = [hx(0x4a3828), hx(0x3e2f22), hx(0x34271c), hx(0x2a2017)];
fn earth(r: R, i: usize) -> Rgb { let t = wall_rw(r)[1]; mix(EARTH[i.min(3)], t, match r { R::Lounge | R::Web | R::Dorm | R::Shop => 0.38, R::Study | R::Meet => 0.28, _ => 0.18 }) }
impl Sc {
    fn rw_chamber2(&mut self, q: &Rm4) {
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy); let r = q.r;
        // packed earth: soft strata, one step of speckle
        for y in c..f { for x in x0..x1 { let s = (y - c) as f32 + 2.0 * ((x as f32) * 0.09 + (r as i32) as f32).sin(); let u = s / (f - c) as f32;
            let i = if u < 0.22 { 0 } else if u < 0.55 { 1 } else if u < 0.85 { 2 } else { 3 }; let mut col = earth(r, i);
            let n = hsh(x * 3 + r as i32 * 101, y * 5); if n > 0.94 { col = earth(r, i.saturating_sub(1)); } else if n < 0.05 { col = mix(col, INK, 0.25); }
            self.p1(x, y, col); } }
        match r {
            R::Engine => { // fieldstone, rounded, dark mortar
                let mut y = c + 3; let mut row = 0; while y < f - 2 { let mut x = x0 + 3 + if row % 2 == 1 { 5 } else { 0 }; while x < x1 - 3 { let w = 8 + (hsh(x, y) * 4.0) as i32; let h = 5;
                    let base = mix(hx(0x3a3632), hx(0x2e2a26), hsh(x + 1, y)); self.ell(x as f32 + w as f32 * 0.5, y as f32 + h as f32 * 0.5, w as f32 * 0.5 - 0.4, h as f32 * 0.5 - 0.3, &|nx, ny, d, _, _| Some(if nx + ny < -0.6 && d > 0.55 { mix(base, WHITE, 0.07) } else if nx + ny > 0.7 && d > 0.6 { mix(base, INK, 0.3) } else { base }));
                    x += w + 1; } y += 6; row += 1; } }
            R::Lounge => { // big rocks, moss in the seams
                for i in 0..((x1 - x0) / 7) { let (rx, ry) = (x0 + 4 + i * 7 + (hsh(i, 5) * 3.0) as i32, f - 9 - (hsh(i, 6) * 8.0) as i32); let (w, h) = (3.0 + hsh(i, 7) * 2.5, 2.2 + hsh(i, 8) * 1.5);
                    let base = mix(hx(0x3a4a4a), hx(0x2c3a3a), hsh(i, 9)); self.ell(rx as f32, ry as f32, w, h, &|nx, ny, d, _, _| Some(if ny < -0.6 && d > 0.6 { mix(base, hx(0x5a8a4a), 0.5) } else if nx + ny < -0.5 { mix(base, WHITE, 0.08) } else if d > 0.85 { mix(base, INK, 0.3) } else { base })); } }
            R::Front | R::Study | R::Dorm => { // root-wood panelling, low, with grain
                let wy = f - 12; for x in x0..x1 { let p = (x - x0) % 6; let base = if p == 0 { hx(0x24180f) } else { mix(hx(0x4a3220), hx(0x3e2a1a), hsh(x / 6, 3)) };
                    for y in wy..f { let g = ((y as f32 * 0.8 + (x / 6) as f32 * 2.3).sin() * 0.5 + 0.5) * 0.08; self.p1(x, y, mix(base, INK, g)); } }
                self.r(x0, wy - 1, x1, wy, ROOT[3]); self.r(x0, wy, x1, wy + 1, ROOT[1]); }
            R::Shop => { // the pegboard is a board on the wall now, framed, not the wall
                let (bx0, bx1, by0, by1) = (x0 + 8, x1 - 10, c + 5, f - 13); self.r(bx0 - 1, by0 - 1, bx1 + 1, by1 + 1, ROOT[1]); self.r(bx0, by0, bx1, by1, hx(0x3a3024));
                for y in (by0 + 2..by1 - 1).step_by(3) { for x in (bx0 + 2..bx1 - 1).step_by(3) { self.p1(x, y, hx(0x241c14)); } } }
            R::Meet => { // a comb panel, the rest earth
                let (bx0, bx1, by0, by1) = (x1 - 40, x1 - 6, c + 4, f - 14); for y in (by0..by1).step_by(6) { for x in (bx0..bx1).step_by(8) { let o = if (y - by0) / 6 % 2 == 1 { 4 } else { 0 }; let (hx2, hy) = (x + o, y);
                    if hx2 + 4 > bx1 { continue; } for (dx, dy) in [(1, 0), (2, 0), (0, 1), (3, 1), (0, 2), (3, 2), (1, 3), (2, 3)] { self.p1(hx2 + dx, hy + dy, mix(earth(r, 1), HONEY[0], 0.55)); } } } }
            R::Press => { // a few stones in the earth
                for i in 0..6 { let (sx, sy) = (x0 + 6 + (hsh(i, 41) * (x1 - x0 - 12) as f32) as i32, c + 4 + (hsh(i, 42) * 10.0) as i32); let b = hx(0x4a4038); self.ell(sx as f32, sy as f32, 1.6, 1.1, &|nx, ny, _, _, _| Some(if nx + ny < 0.0 { mix(b, WHITE, 0.1) } else { b })); } }
            _ => {}
        }
        if r == R::Dorm { // glow-worms on threads, the dorm's own night sky
            for i in 0..((x1 - x0) / 5) { let gx = x0 + 4 + (hsh(i, 60) * (x1 - x0 - 8) as f32) as i32; let len = 2 + (hsh(i, 61) * 9.0) as i32; let a = 0.45 + 0.45 * ((self.t * 0.5 + hsh(i, 62) as f64 * 9.0).sin() * 0.5 + 0.5) as f32;
                self.r(gx, c + 2, gx + 1, c + 2 + len, mix(earth(r, 0), WHITE, 0.08)); self.pa1(gx, c + 2 + len, hx(0x9af0d8), a); } }
        // rootlets hanging from the ceiling, a lighter tip; a slow sway
        let n = ((x1 - x0) / 14).max(2);
        for i in 0..n { let rx = x0 + 6 + (hsh(i + r as i32 * 17, 90) * (x1 - x0 - 12) as f32) as i32; let len = 3.0 + hsh(i, 91 + r as i32) * 6.0; let sw = ((self.t * 0.4 + i as f64).sin() * 0.6) as f32;
            self.ln((rx as f32, c as f32 + 1.0), (rx as f32 + sw + 0.8, c as f32 + 1.0 + len), ROOT[1], 0.8); self.p1((rx as f32 + sw + 0.8) as i32, (c as f32 + 1.0 + len) as i32, ROOT[3]); }
    }
    /// the frame: a soil lip for a ceiling with rounded corners, root posts, a root-wood floor beam
    fn rw_frame2(&mut self, q: &Rm4) {
        let (x0, x1, c, f) = (q.x0, q.x1, q.ceil, q.fy);
        // ceiling lip, a ragged lower edge
        for x in x0..x1 { let j = (hsh(x / 2, c) * 2.0) as i32; self.r(x, c, x + 1, c + 2 + j, SOIL[2]); if j == 1 { self.p1(x, c + 2 + j, mix(SOIL[2], INK, 0.4)); } }
        // rounded top corners
        for (cx0, dir) in [(x0 + 3, 1), (x1 - 4, -1)] { for k in 0..4 { let w = 4 - k; for d in 0..w { self.p1(cx0 + dir * d, c + 2 + k, SOIL[2]); } } }
        // root posts, a little twisted
        for (px, d) in [(x0, 1), (x1 - 3, -1)] { for y in c..f { let o = (((y as f32) * 0.35).sin() * 0.7) as i32 * d; self.r(px + o.max(0), y, px + 3 + o.min(0), y + 1, ROOT[1]); self.p1(px + if d > 0 { 2 } else { 0 } + o, y, ROOT[2]); self.p1(px + if d > 0 { 0 } else { 2 } + o, y, ROOT[0]); } }
        // the floor: one root-wood beam, a highlight on top
        self.r(x0, f, x1, f + 1, ROOT[3]); self.r(x0, f + 1, x1, f + 3, ROOT[2]); self.r(x0, f + 3, x1, f + 5, mix(ROOT[0], INK, 0.2));
        let mut x = x0 + 5; while x < x1 { self.p1(x, f + 2, ROOT[1]); x += 11 + (hsh(x, f) * 5.0) as i32; }
        self.ra(x0 + 3, f - 2, x1 - 3, f, INK, 0.22);
    }
}
