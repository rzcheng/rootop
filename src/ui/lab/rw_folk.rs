// ================================================================ the Rootworks — the workers themselves: how each is drawn
// A worker is a round body with its kind's crown, a pair of glasses, two short arms, and a scarf
// in its project's colour. Its id gives it its own look (`Look`): what it wears, its frames, the
// shape of its leaves, how it ties its scarf; never its size. A pose (`Pz`) of a look is painted
// once on a small grid (`Clay`), kept as a list of px, and its scarf dyed as it is drawn, so one
// drawing serves every project.

/// What makes one of them itself.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub(crate) struct Look { /** what it wears: 0 nothing, 1 a blossom, 2 a pencil, 3 headphones, 4 a bow, 5 a ladybird, 6 a star clip */ acc: u8, /** its frames: colour, and whether they are big */ frame: u8, /** the shape of its crown's leaves, lobes, spots or hairs */ crown: u8, /** how its scarf is tied: a tail, two tails, a striped one */ scarf: u8, /** 0 a blush, 1 freckles, 2 a plaster */ cheek: u8, /** its skin, a touch paler or deeper */ tint: u8 }
/// The look that goes with an agent's id (`seed_of` it): the one place that decides it, for the view
/// and for anything else that draws the same worker.
pub(crate) fn look_by(seed: u32) -> Look {
    let h = |n: u32, m: u32| { let mut x = seed ^ n.wrapping_mul(0x9e37_79b9); x ^= x >> 15; x = x.wrapping_mul(0x2c1b_3c6d); x ^= x >> 12; x = x.wrapping_mul(0x297a_2d39); ((x ^ (x >> 15)) % m) as u8 };
    Look { acc: [0, 1, 2, 3, 4, 5, 6, 3, 2, 0][h(1, 10) as usize], frame: h(2, 6), crown: h(3, 3), scarf: h(4, 3), cheek: [0, 0, 0, 1, 1, 2][h(5, 6) as usize], tint: h(6, 3) }
}

/// A scarf's five tones, deep to bright, from its project's (body, light).
fn dye((body, light): (Rgb, Rgb)) -> [Rgb; 5] {
    [mix(body, hx(0x140c2c), 0.5), mix(body, hx(0x1a1440), 0.12), mix(body, light, 0.45), mix(light, WHITE, 0.06), mix(light, WHITE, 0.42)]
}
/// the colours of no project (tests, sheets)
#[cfg(test)]
const NO_HUE: (Rgb, Rgb) = (hx(0x2f8f86), hx(0x57c4b4));

/// The light a worker stands in. Workers are the brightest things in their rooms, so it is a touch
/// only: the room's air over all of it, its lamp's colour along the top, a cool rim down the sides.
/// It comes with the dusk; by day they keep their own colours as they are.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Glim { air: Rgb, top: Rgb, top_a: f32, rim: Rgb, rim_a: f32, /** how far the underside sinks */ low: f32 }
impl Glim { const PLAIN: Glim = Glim { air: [1.0; 3], top: WHITE, top_a: 0.0, rim: WHITE, rim_a: 0.0, low: 0.0 }; }
impl Sc {
    /// The light at (`x`, `y`) std px: its room's, shared with the next one's on the way between
    /// two (nothing changes at once), and the earth's own dark blue where there is none.
    fn glim(&self, cx: &Cx, x: f32, y: f32) -> Glim {
        let (nf, dk) = (self.nf, self.dusk * (1.0 - self.nf));
        let near = |q: &Rm4| { let out = (q.x0 as f32 - x).max(x - q.x1 as f32).max(q.ceil as f32 - y).max(y - 1.0 - q.fy as f32).max(0.0); 1.0 - sstep(out / 10.0) };
        let rooms: f32 = cx.rw.rooms.iter().map(near).sum(); let dark = (1.0 - rooms).max(0.0); let sum = rooms + dark;
        let (mut key, mut wall) = (hx(0xc8d4f0).map(|v| v * dark), hx(0x8c9cc8).map(|v| v * dark));
        for q in &cx.rw.rooms { let w = near(q); if w > 0.0 { let h = hue(q.r); for j in 0..3 { key[j] += h.key[j] * w; wall[j] += h.w[4][j] * w; } } }
        let (key, wall) = (key.map(|v| v / sum), wall.map(|v| v / sum));
        // (the air leans to the wall's colour, no darker for it; at night a little darker too; in
        // standard mode edges are a third of the body, so they take less)
        let l = (0.3 * wall[0] + 0.59 * wall[1] + 0.11 * wall[2]).max(1.0); let air = mix([1.0; 3], wall.map(|v| v / l), 0.16 * nf + 0.06 * dk).map(|v| v * (1.0 - 0.07 * nf));
        let rim = mix(mix(wall, WHITE, 0.2), mix(hx(0x86a4f4), wall, 0.45), nf); let f = if self.k == 1 { 0.7 } else { 1.0 };
        Glim { air, top: mix(key, hx(0xffc4d0), 0.35 * dk), top_a: (0.28 * nf + 0.12 * dk) * f, rim, rim_a: (0.38 * nf + 0.12 * dk) * f, low: 0.20 * nf + 0.08 * dk }
    }
    /// Its shadow on the floor, under its feet (`x`, `y` std px): soft, darkest in the middle.
    fn foot_shadow(&mut self, x: f32, y: f32, a: f32) {
        let k = self.k; let (cx, y0) = ((x * k as f32).round() as i32, (y * k as f32).round() as i32); let w = 6 * k;
        for j in 0..k { for i in -w..=w { let u = i as f32 / (w as f32 + 0.5) * if j > 0 { 1.2 } else { 1.0 }; let v = 1.0 - u * u; if v > 0.0 { self.cv.blend(cx + i, y0 + j, hx(0x0c0816), a * v * 0.5); } } }
    }
}

/// A px of a drawn pose, the low two bits of its last byte: 0 a colour, 1 a scarf's tone, 2 the
/// dark line round it; and which way its edge faces.
const PX_UP: u8 = 4;
const PX_SIDE: u8 = 8;
const PX_LOW: u8 = 16;
/// A drawn pose: its px from its feet, and where its head's top, its hands and its eyes' middle are.
struct Doll { px: Vec<(i8, i8, [u8; 3], u8)>, head: i32, hand: (i32, i32), lhand: (i32, i32), eye: (i32, i32) }
impl Doll {
    /// draw it with its feet at `x`, `y` (canvas px); `alpha` under 1 fades it in
    fn blit(&self, cv: &mut Canvas, x: i32, y: i32, alpha: f32, dye: &[Rgb; 5], l: &Glim) {
        if alpha <= 0.0 { return; }
        for &(px, py, c, w) in &self.px {
            let (xx, yy) = (x + px as i32, y + py as i32);
            let col = if w & 3 == 1 { dye[c[0] as usize] } else { c.map(|v| v as f32) };
            let mut col = [col[0] * l.air[0], col[1] * l.air[1], col[2] * l.air[2]];
            if w & PX_UP != 0 { col = mix(col, l.top, l.top_a); } else if w & PX_SIDE != 0 { col = mix(col, l.rim, l.rim_a); } else if w & PX_LOW != 0 { col = col.map(|v| v * (1.0 - l.low)); }
            if w == 2 { cv.blend(xx, yy, col, 0.82 * alpha); } else if alpha >= 1.0 { cv.set(xx, yy, col); } else { cv.blend(xx, yy, col, alpha); }
        }
    }
}
type Dolls = std::collections::HashMap<(u8, Pz, Look, i32), std::rc::Rc<Doll>, std::hash::BuildHasherDefault<crate::ui::hd::px::FxH>>;
thread_local! { static DOLLS: std::cell::RefCell<(Dolls, Dolls)> = Default::default(); }
/// how many poses are kept, and their px
#[cfg(test)]
fn dolls_stat() -> (usize, usize) { DOLLS.with(|m| { let m = m.borrow(); (m.0.len() + m.1.len(), m.0.values().chain(m.1.values()).map(|a| a.px.len()).sum()) }) }
/// A worker in a pose. Painted once, then kept: the last 1500 and, until those are full, the
/// 1500 before them still asked for (6 bytes a px: about 9 MB in HD at most, 3 in standard).
fn doll(kind: Kind, pz: Pz, look: Look, k: i32) -> std::rc::Rc<Doll> {
    DOLLS.with(|m| {
        let (new, old) = &mut *m.borrow_mut();
        let key = (kid(kind), pz, look, k);
        if let Some(a) = new.get(&key) { return a.clone(); }
        if new.len() >= 1500 { *old = std::mem::take(new); }
        let a = old.remove(&key).unwrap_or_else(|| std::rc::Rc::new(doll_paint(kind, pz, look, k)));
        new.insert(key, a.clone());
        a
    })
}

/// A small grid to paint one of them on: each cell nothing, a colour, or a tone of its scarf.
struct Clay { px: Vec<u32> }
const CLAY_W: i32 = 64;
const CLAY_H: i32 = 56;
/// where its feet are on the grid
const CLAY_AT: (i32, i32) = (32, 48);
const SCARF: u32 = 2 << 24;
impl Clay {
    fn new() -> Clay { Clay { px: vec![0; (CLAY_W * CLAY_H) as usize] } }
    fn at(x: i32, y: i32) -> Option<usize> { let (x, y) = (x + CLAY_AT.0, y + CLAY_AT.1); (x >= 1 && y >= 1 && x < CLAY_W - 1 && y < CLAY_H - 1).then_some((y * CLAY_W + x) as usize) }
    fn pack(c: Rgb) -> u32 { let c = c.map(|v| v.round().clamp(0.0, 255.0) as u32); 1 << 24 | c[0] << 16 | c[1] << 8 | c[2] }
    fn rgb(v: u32) -> Rgb { [(v >> 16 & 255) as f32, (v >> 8 & 255) as f32, (v & 255) as f32] }
    fn raw(&mut self, x: i32, y: i32, v: u32) { if let Some(i) = Clay::at(x, y) { self.px[i] = v; } }
    fn p(&mut self, x: i32, y: i32, c: Rgb) { self.raw(x, y, Clay::pack(c)); }
    /// only over what is there already
    fn over(&mut self, x: i32, y: i32, c: Rgb) { if self.has(x, y) { self.p(x, y, c); } }
    fn has(&self, x: i32, y: i32) -> bool { Clay::at(x, y).is_some_and(|i| self.px[i] != 0) }
    /// tint what is there
    fn tone(&mut self, x: i32, y: i32, c: Rgb, a: f32) { if let Some(i) = Clay::at(x, y) && self.px[i] >> 24 == 1 { self.px[i] = Clay::pack(mix(Clay::rgb(self.px[i]), c, a)); } }
    /// a tone of the scarf
    fn s(&mut self, x: i32, y: i32, tone: i32) { self.raw(x, y, SCARF | tone.clamp(0, 4) as u32); }
    /// an ellipse: `f(nx, ny, d)` gives each px its colour
    fn ell(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, f: &dyn Fn(f32, f32, f32) -> Option<Rgb>) {
        for y in (cy - ry).floor() as i32..=(cy + ry).ceil() as i32 { for x in (cx - rx).floor() as i32..=(cx + rx).ceil() as i32 {
            let (nx, ny) = ((x as f32 + 0.5 - cx) / rx, (y as f32 + 0.5 - cy) / ry); let d = nx.hypot(ny);
            if d <= 1.0 && let Some(c) = f(nx, ny, d) { self.p(x, y, c); } } }
    }
    /// a leaf from (ox, oy) at `ang` degrees, `ln` long and `wd` wide, one half lighter than the
    /// other, its tip bright
    fn leaf(&mut self, (ox, oy): (f32, f32), ang: f32, ln: f32, wd: f32, [dark, light, hi]: [Rgb; 3]) {
        let (sa, ca) = ang.to_radians().sin_cos(); let r = (ln + 1.0).ceil() as i32;
        for y in oy as i32 - r..=oy as i32 + r { for x in ox as i32 - r..=ox as i32 + r {
            let (dx, dy) = (x as f32 + 0.5 - ox, y as f32 + 0.5 - oy); let (a, b) = (dx * ca + dy * sa, -dx * sa + dy * ca);
            if a < -0.4 || a > ln { continue; }
            let u = (a / ln).clamp(0.0, 1.0); let hw = (wd * 0.5 * (std::f32::consts::PI * u.powf(0.8)).sin().max(0.0)).max(0.55);
            if b.abs() > hw { continue; }
            // (the half toward the light, whichever way it lies)
            let lit = b * if ca >= 0.0 { 1.0 } else { -1.0 } < 0.2;
            self.p(x, y, if lit && u > 0.45 && b.abs() > hw * 0.45 { hi } else if lit { light } else { dark });
        } }
    }
    fn line(&mut self, a: (f32, f32), b: (f32, f32), c: Rgb) { let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs())).ceil().max(1.0) as i32; for i in 0..=n { let u = i as f32 / n as f32; self.p((a.0 + (b.0 - a.0) * u).floor() as i32, (a.1 + (b.1 - a.1) * u).floor() as i32, c); } }
    /// rows of letters, each a colour; `over`: only where something is already
    fn pat(&mut self, x: i32, y: i32, rows: &[&str], cols: &[(char, Rgb)], over: bool) {
        for (j, row) in rows.iter().enumerate() { for (i, ch) in row.chars().enumerate() { if let Some(c) = cols.iter().find(|c| c.0 == ch) { let (x, y) = (x + i as i32, y + j as i32); if over { self.over(x, y, c.1); } else { self.p(x, y, c.1); } } } }
    }
}

/// five tones of a colour, shaded toward violet and lit toward cream: bright, light, mid, shade, deep
fn flesh(base: Rgb) -> [Rgb; 5] { let v = hx(0x5e2a5c); [mix(base, hx(0xfff6da), 0.5), mix(base, hx(0xfff0cc), 0.1), mix(base, v, 0.14), mix(base, v, 0.32), mix(base, v, 0.54)] }
fn skin_of(kind: Kind, tint: u8) -> Rgb {
    let b = match kind { Kind::Marigold => hx(0xF8D4A4), Kind::Flytrap => hx(0x86C854), Kind::Mushroom => hx(0xEFDEC2), Kind::Sundew => hx(0xC0CE7C) };
    match tint { 0 => b, 1 => mix(b, WHITE, 0.14), _ => mix(b, if kind == Kind::Marigold { hx(0xd89a78) } else { hx(0x7a9a6a) }, 0.16) }
}
/// (frame, its shade) of a pair of glasses
fn frames_of(f: u8) -> (Rgb, Rgb) { match f { 0 => (hx(0xC9A05A), hx(0x7c5a2c)), 1 => (hx(0x5aa8b8), hx(0x2c5a6c)), 2 => (hx(0xb06a8a), hx(0x5e3450)), 3 => (hx(0x5a5266), hx(0x2e2a3a)), 4 => (hx(0xa8b4c4), hx(0x586478)), _ => (hx(0x8a5a40), hx(0x4a2e24)) } }

/// Every one of them is this size, whatever its kind or look: half its width and height, and how
/// far its body is off the ground (px).
fn body_px(k: i32) -> (f32, f32, f32) { if k == 2 { (8.8, 8.5, 2.0) } else { (5.0, 4.5, 1.0) } }

fn doll_paint(kind: Kind, pz: Pz, look: Look, k: i32) -> Doll {
    let hd = k == 2; let mut c = Clay::new();
    let (rx0, ry0, off) = body_px(k);
    let sq = pz.sq as f32 * 0.5;
    // (standard: a squash takes a whole row, or nothing)
    let (rx, ry) = if hd { (rx0 + sq * 0.7, ry0 - sq) } else { (rx0, ry0 - sq.clamp(-0.5, 0.5)) };
    let bottom = if pz.sit { 0.0 } else { -off };
    let cy = bottom - ry; let top = cy - ry;
    let turn = pz.turn.signum();
    let base = skin_of(kind, look.tint); let skin = flesh(base);
    // the crown's sway: what it trails by, and (turned) away from where it faces
    let sway = (pz.tip - turn).clamp(-2, 2) as f32;

    crown_back(&mut c, kind, look, hd, (cy, rx, ry), sway, pz.wilt);
    // ---- the arms that hang behind the body
    let (arms, hand, lhand) = arms_of(kind, &pz, hd, (cy, rx, ry), base);
    for (front, px) in &arms { if !front { for &(x, y, col) in px { c.p(x, y, col); } } }
    // ---- the feet: small boots; sitting, their soles toward you
    let boot = flesh(mix(base, hx(0x4a3038), 0.62));
    if !pz.sit {
        for (fx, (dx, up)) in [(if hd { -6 } else { -3 }, pz.fl), (if hd { 2 } else { 1 }, pz.fr)] {
            let (x, y) = (fx + dx as i32, -(up as i32));
            if hd { for j in 0..4 { c.p(x + j, y - 1, boot[3]); c.p(x + j, y - 2, boot[if j < 2 { 1 } else { 2 }]); c.p(x + j, y - 3, boot[2]); } }
            else { c.p(x, y - 1, boot[2]); c.p(x + 1, y - 1, boot[3]); c.p(x, y - 2, boot[2]); c.p(x + 1, y - 2, boot[3]); }
        }
    }
    // ---- the body
    let (lx, ly, lz) = LDIR;
    let hw = |y: i32| { let dy = (y as f32 + 0.5 - cy) / ry; if dy.abs() >= 1.0 { 0.0 } else { rx * (1.0 - dy.abs().powf(2.3)).powf(1.0 / 2.3) } };
    for y in top.floor() as i32..bottom.ceil() as i32 { let w = hw(y); let ny = (y as f32 + 0.5 - cy) / ry; if w <= 0.0 { continue; }
        for x in (-w).floor() as i32..w.ceil() as i32 { let fx = x as f32 + 0.5; if fx.abs() > w { continue; }
            let nx = fx / rx; let nz = (1.0 - nx * nx - ny * ny * 0.85).max(0.0).sqrt(); let d = nx * lx + ny * ly + nz * lz;
            // (a cool light back off the floor on its far underside)
            let rim = hd && nx > 0.35 && ny > 0.25 && fx > w - 1.2;
            c.p(x, y, if rim { mix(skin[3], hx(0x8a9ae0), 0.35) } else if d > 0.955 { skin[0] } else if d > 0.6 { skin[1] } else if d > 0.22 { skin[2] } else { skin[3] }); } }
    // (turned: what is farther from you is in shade)
    if turn != 0 { for y in -40..0 { for x in -20..20 { if (x as f32 + 0.5) * -(turn as f32) > rx * 0.5 { c.tone(x, y, hx(0x3a2a60), 0.14); } } } }
    if pz.sit { for fx in if hd { [-7, 3] } else { [-4, 2] } {
        if hd { c.pat(fx, -3, &[".bb.", "baab", "dccd"], &[('a', boot[0]), ('b', boot[1]), ('c', boot[2]), ('d', boot[3])], false); } else { c.p(fx, -1, boot[1]); c.p(fx + 1, -1, boot[2]); }
    } }
    // ---- the face: it moves toward where it looks, and more with the body turned
    let mut ey = if hd { (cy - 5.5).round() as i32 } else { (cy - 3.5).round() as i32 };
    if pz.up { ey -= 1; } if pz.dn { ey += 1; }
    let fx = if hd { pz.gaze as i32 + turn as i32 * 2 } else { (pz.gaze.signum() as i32 + turn as i32).clamp(-1, 1) };
    face_paint(&mut c, &pz, look, hd, fx, ey, &skin);
    // (its glasses go before its crown and what it wears: both eyes are whole, whichever way it looks)
    let eyes: Vec<(usize, u32)> = lenses(fx, ey, turn as i32, hd).into_iter().filter_map(|(x, y)| Clay::at(x, y)).map(|i| (i, c.px[i])).collect();
    let head = crown_front(&mut c, kind, look, hd, (cy, rx, ry), sway, pz.wilt);
    wear(&mut c, kind, look, hd, (cy, top), sway, turn as i32);
    for (i, v) in eyes { if v != 0 { c.px[i] = v; } }
    scarf_paint(&mut c, &pz, look, hd, (cy, rx), &hw);
    // ---- the arms in front, a dark edge under them where they cross the body
    for (front, px) in &arms { if !front { continue; }
        let mine = |x: i32, y: i32| px.iter().any(|p| (p.0, p.1) == (x, y));
        for &(x, y, _) in px { for (dx, dy) in [(0, 1), (1, 0), (-1, 0)] { if (dx >= 0 || hd) && !mine(x + dx, y + dy) && let Some(i) = Clay::at(x + dx, y + dy) { let v = c.px[i];
            // (over the scarf its own deepest tone)
            if v >> 24 == 2 { c.px[i] = SCARF; } else if v != 0 { c.px[i] = Clay::pack(mix(Clay::rgb(v), hx(0x2a1a40), if dx < 0 { 0.22 } else { 0.42 })); } } } }
        for &(x, y, col) in px { c.p(x, y, col); } }
    let eye = (fx, ey + !hd as i32);
    finish(c, pz.lean, hd, head.floor() as i32 - 1, hand, lhand, eye)
}

/// Leans the whole figure (its feet stay where they are), draws the dark line round it, and packs
/// it.
fn finish(c: Clay, lean: i8, hd: bool, head: i32, hand: (i32, i32), lhand: (i32, i32), eye: (i32, i32)) -> Doll {
    let tall = if hd { 17.0 } else { 9.0 };
    let off = |y: i32| if lean == 0 { 0 } else { (lean as f32 * ((-y as f32 - 1.5) / tall).clamp(0.0, 1.35)).round() as i32 };
    let mut d = Clay::new();
    if lean == 0 { d = c; } else { for y in 0..CLAY_H { let o = off(y - CLAY_AT.1); for x in 2..CLAY_W - 2 { let v = c.px[(y * CLAY_W + x) as usize]; if v != 0 && (1..CLAY_W - 1).contains(&(x + o)) { d.px[(y * CLAY_W + x + o) as usize] = v; } } } }
    let mut px = vec![];
    for y in 0..CLAY_H { for x in 0..CLAY_W {
        let v = d.px[(y * CLAY_W + x) as usize]; let (px0, py0) = ((x - CLAY_AT.0) as i8, (y - CLAY_AT.1) as i8);
        if v != 0 {
            // (an edge: nothing of it above, beside or below)
            let bare = |dx: i32, dy: i32| { let (a, b) = (x + dx, y + dy); a < 0 || b < 0 || a >= CLAY_W || b >= CLAY_H || d.px[(b * CLAY_W + a) as usize] == 0 };
            let edge = if bare(0, -1) { PX_UP } else if bare(-1, 0) || bare(1, 0) { PX_SIDE } else if bare(0, 1) { PX_LOW } else { 0 };
            px.push((px0, py0, if v >> 24 == 2 { [(v & 255) as u8, 0, 0] } else { [(v >> 16) as u8, (v >> 8) as u8, v as u8] }, (v >> 24 == 2) as u8 | edge)); continue;
        }
        // the line: the colour beside it, sunk deep
        let near = [(0, 1), (0, -1), (1, 0), (-1, 0)].iter().filter_map(|(dx, dy)| { let (a, b) = (x + dx, y + dy); if a < 0 || b < 0 || a >= CLAY_W || b >= CLAY_H { return None; } let v = d.px[(b * CLAY_W + a) as usize]; (v != 0).then_some(v) }).next();
        if let Some(n) = near { let ink = hx(0x120c1c); let l = if n >> 24 == 2 { ink } else { mix(Clay::rgb(n), ink, 0.84) }; px.push((px0, py0, l.map(|v| v as u8), 2)); }
    } }
    let mv = |p: (i32, i32)| (p.0 + off(p.1), p.1);
    Doll { px, head, hand: mv(hand), lhand: mv(lhand), eye: mv(eye) }
}

/// The two arms: their px (behind the body or before it), and where the right and the left hand
/// are. A shoulder at the body's rim, a short arm, a mitten. One that hangs at its side goes
/// behind the body; one raised over the shoulder, or reaching across the body, before it. A raised
/// hand stays beside the head, never over the eyes.
#[allow(clippy::type_complexity)]
fn arms_of(kind: Kind, pz: &Pz, hd: bool, (cy, rx, ry): (f32, f32, f32), base: Rgb) -> (Vec<(bool, Vec<(i32, i32, Rgb)>)>, (i32, i32), (i32, i32)) {
    let s = if hd { 1.0f32 } else { 0.5 }; let sk = flesh(if kind == Kind::Mushroom { hx(0xEFE2C8) } else { base });
    let face_hw: f32 = if hd { 7.0 } else { 4.0 };
    let (mut hand, mut lhand) = ((0, 0), (0, 0)); let mut out = vec![];
    for (side, a) in [(-1.0f32, pz.la as f32), (1.0, pz.ra as f32)] {
        let (sa, ca) = a.to_radians().sin_cos();
        let front = sa < -0.2 || side * ca < 0.3;
        let (sx0, sy0) = (side * rx * 0.85, cy + 1.5 * s);
        // (raised, a little longer, so the hand clears the body's outline)
        let hi = pz.hi && side > 0.0;
        let seg = if hi { if hd { 2.5 } else { 1.5 } } else if sa < -0.5 { if hd { 1.35 } else { 0.85 } } else { 1.15 * s } * if pz.stub { 0.62 } else { 1.0 };
        let mut px: Vec<(i32, i32, Rgb)> = vec![]; let mut tip = (0.0f32, 0.0f32);
        let steps = if hd { 7 } else { 7 };
        for q in 0..=steps {
            let d = q as f32 * seg * 6.0 / steps as f32;
            let (mut ax, ay) = (sx0 + ca * d, sy0 + sa * d);
            // (up beside the body and the head, just outside its outline: never over the face)
            if ay < sy0 - 0.5 { let lim = face_hw.max(rx + 1.5 * s); let u = ((sy0 - ay) / (2.0 * s)).min(1.0); let lim = side * sx0 + (lim - side * sx0) * u; if side * ax < lim { ax = side * lim; } }
            // (held up over the head: past its top the hand comes in over it)
            if hi { let top = cy - ry - 1.0; if ay < top { let v = ((top - ay) / (4.0 * s)).min(1.0); ax += (3.0 * s - ax) * v; } }
            tip = (ax, ay);
            if hd { for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { px.push(((ax - 0.5).round() as i32 + ox, (ay - 0.5).round() as i32 + oy, sk[if oy == 0 { 1 } else { 2 }])); } }
            else { px.push((ax.round() as i32, ay.round() as i32, sk[1])); }
        }
        let (hx0, hy0) = (tip.0.round() as i32, tip.1.round() as i32);
        if hd { for (ox, oy, t) in [(-1, -1, 1), (0, -1, 0), (1, -1, 1), (-1, 0, 1), (0, 0, 1), (1, 0, 2), (0, 1, 2), (-1, 1, 2), (1, 1, 3)] { px.push((hx0 + ox, hy0 + oy, sk[t])); } }
        else { px.push((hx0, hy0, sk[1])); }
        if side > 0.0 { hand = (hx0, hy0) } else { lhand = (hx0, hy0) }
        // (the last colour given to a px is the one that shows)
        let mut seen: Vec<(i32, i32, Rgb)> = vec![]; for p in px.into_iter().rev() { if !seen.iter().any(|q| (q.0, q.1) == (p.0, p.1)) { seen.push(p); } }
        out.push((front, seen));
    }
    (out, hand, lhand)
}

/// the left column of each eye; `x` how far the face has moved
fn eyes_x(x: i32, turn: i32, hd: bool) -> [i32; 2] { let (l, r) = if hd { (-6, 2) } else { (-3, 1) }; [x + l + (turn > 0) as i32, x + r - (turn < 0) as i32] }
/// The px of its two eyes, in HD with the rims of its glasses round them (`ey`: their top row).
fn lenses(x: i32, ey: i32, turn: i32, hd: bool) -> Vec<(i32, i32)> {
    let mut v = vec![];
    for x0 in eyes_x(x, turn, hd) { if hd { for b in -1..5 { for a in -1..5 { if b >= 0 || (0..4).contains(&a) { v.push((x0 + a, ey + b)); } } } } else { for b in 0..3 { for a in 0..2 { v.push((x0 + a, ey + b)); } } } }
    v
}
/// Eyes, glasses, mouth and cheeks; `x` how far the face has moved, `ey` its eyes' top row.
fn face_paint(c: &mut Clay, pz: &Pz, look: Look, hd: bool, x: i32, ey: i32, skin: &[Rgb; 5]) {
    let (fr, fd) = frames_of(look.frame); let big = look.frame % 2 == 0;
    let eye = hx(0x1a1826); let glint = hx(0xe8f2ff); let low = hx(0x5a6a8a); let red = hx(0x8a3444); let tongue = hx(0xe08a90);
    let lid = if pz.shut { 2 } else { pz.lid }; let turn = pz.turn.signum() as i32;
    if !hd {
        let [l, r] = eyes_x(x, turn, hd);
        let soft = mix(hx(0x6a2c38), skin[3], 0.25); let sheen = hx(0x4c5684);
        for (x0, out) in [(l, l - 1), (r, r + 2)] {
            match lid {
                2 => { c.over(x0, ey + 2, eye); c.over(x0 + 1, ey + 2, eye); }
                3 => { let (a, b) = if x0 == l { (x0, x0 + 1) } else { (x0 + 1, x0) }; c.over(b, ey + 1, eye); c.over(a, ey + 1, eye); c.over(a, ey + 2, eye); }
                1 | 4 => { let h = (lid == 4) as i32; for a in 0..2 { for b in 1 + h..3 { c.over(x0 + a, ey + b, eye); } c.over(x0 + a, ey + h, mix(skin[3], eye, 0.3)); } c.over(x0, ey + 1 + h, if lid == 1 { sheen } else { eye }); }
                _ => { for a in 0..2 { for b in 0..3 { c.over(x0 + a, ey + b, eye); } } c.over(x0, ey, sheen); c.over(x0 + 1, ey, sheen); }
            }
            if big { c.over(out, ey + 1, mix(fr, skin[1], 0.35)); }
        }
        for b in l + 2..r { c.over(b, ey + 1, mix(fr, skin[1], 0.25)); }
        let m = x - 1;
        match pz.mo { 1 => { c.over(m, ey + 4, red); c.over(m + 1, ey + 4, red); c.over(m, ey + 5, red); c.over(m + 1, ey + 5, red); } 3 => { for j in [-1, 2] { c.over(m + j, ey + 3, mix(red, skin[1], 0.2)); } for j in 0..2 { c.over(m + j, ey + 4, red); c.over(m + j, ey + 5, tongue); } } 4 => { c.over(m, ey + 4, soft); c.over(m + 1, ey + 4, soft); c.over(m + 2, ey + 4, tongue); } 2 => { c.over(m, ey + 4, mix(soft, skin[2], 0.4)); c.over(m + 1, ey + 4, mix(soft, skin[2], 0.4)); } _ => { c.over(m, ey + 4, soft); c.over(m + 1, ey + 4, soft); let side = mix(soft, skin[1], 0.35); c.over(m - 1, ey + 3, side); c.over(m + 2, ey + 3, side); } }
        let ck = hx(0xf08a94);
        if turn <= 0 { c.tone(x - 4, ey + 3, ck, 0.55); } if turn >= 0 { c.tone(x + 3, ey + 3, ck, 0.55); }
        if look.cheek == 2 { c.over(x + 3, ey + 3, hx(0xf6ecdc)); }
        return;
    }
    let [l, r] = eyes_x(x, turn, hd);
    // the cheeks first, under the rims
    for (bx, far) in [(x - 9, turn > 0), (x + 6, turn < 0)] { if far { continue; }
        for yy in 0..2 { for xx in 0..3 { c.tone(bx + xx, ey + 5 + yy, hx(0xf0808e), if yy == 0 { 0.5 } else { 0.34 }); } }
        if look.cheek == 1 { c.tone(bx, ey + 4, hx(0x8a4a3a), 0.6); c.tone(bx + 2, ey + 5, hx(0x8a4a3a), 0.6); c.tone(bx + 1, ey + 7, hx(0x8a4a3a), 0.5); } }
    if look.cheek == 2 && turn >= 0 { c.pat(x + 5, ey + 5, &["PPP", "PpP"], &[('P', hx(0xf4e6d4)), ('p', hx(0xd0a89a))], true); }
    for x0 in [l, r] {
        // the lens, a paler patch, then the eye
        for yy in 0..5 { for xx in 0..4 { c.tone(x0 + xx, ey + yy, hx(0xf4faff), 0.30); } }
        let m = [('E', eye), ('w', glint), ('c', low)];
        match lid {
            2 => c.pat(x0, ey + 2, &["E..E", ".EE."], &m, true),
            3 => c.pat(x0, ey + 1, &[".EE.", "E..E", "E..E"], &m, true),
            1 => { c.pat(x0, ey + 1, &["EEEE", "EwEE", "EEcE", ".EE."], &m, true); }
            4 => { for xx in 0..4 { c.tone(x0 + xx, ey, skin[2], 0.8); c.tone(x0 + xx, ey + 1, skin[2], 0.8); } c.pat(x0, ey + 2, &["EEEE", "EEcE", ".EE."], &m, true); }
            _ => c.pat(x0, ey, &[".EE.", "EwEE", "EwEE", "EEcE", ".EE."], &m, true),
        }
        // the rim: round, its top lit, its foot in shade; a big pair a px wider
        let (a, b) = if big { (x0 - 1, x0 + 4) } else { (x0 - 1, x0 + 4) };
        for xx in x0..x0 + 4 { c.over(xx, ey - 1, fr); if big || xx > x0 && xx < x0 + 3 { c.over(xx, ey + 5, fd); } }
        for yy in 0..5 { let col = if yy < 2 { fr } else { fd }; if big || yy < 3 { c.over(a, ey + yy, col); c.over(b, ey + yy, col); } }
    }
    for xx in l + 5..r - 1 { c.over(xx, ey + 1, fr); }
    c.over(l, ey - 1, mix(fr, WHITE, 0.5));
    let m = [('E', eye), ('m', red), ('t', tongue)]; let mx = x - 2;
    match pz.mo {
        1 => c.pat(mx, ey + 6, &[".EE.", "EmmE", ".EE."], &m, true),
        2 => c.pat(mx, ey + 7, &["EEEE"], &m, true),
        4 => c.pat(mx, ey + 7, &["EEEE.", "..tt."], &m, true),
        3 => c.pat(mx - 1, ey + 6, &["EEEEEE", ".EmtE.", "..EE.."], &m, true),
        _ => c.pat(mx, ey + 6, &["E..E", ".EE."], &m, true),
    }
}

/// What of the crown is behind the head: the marigold's petals, the sundew's hairs.
fn crown_back(c: &mut Clay, kind: Kind, look: Look, hd: bool, (cy, rx, ry): (f32, f32, f32), sway: f32, wilt: bool) {
    match kind {
        Kind::Marigold => {
            let (pd, pm, pl, ph) = (hx(0xa8432e), hx(0xd8663a), hx(0xf08c50), hx(0xffc08a));
            if hd {
                // two rings of round petals, the farther one darker; how many is its own
                let n = [9, 10, 8][look.crown as usize % 3];
                for (ring, r0, pr) in [(0, 1.14f32, 3.1f32), (1, 1.02, 3.3)] { let n = n - ring; for i in 0..n {
                    let a = (-205.0 + 230.0 * i as f32 / (n - 1) as f32 + sway * 1.5).to_radians(); let sag = if wilt { 1.5 } else { 0.0 };
                    let (px, py) = (a.cos() * rx * r0, cy - 1.0 + a.sin() * ry * r0 + sag);
                    c.ell(px, py, pr, pr, &|nx, ny, _| { let l = -nx * 0.5 - ny * 0.8; Some(if ring == 0 { if l > 0.45 { pm } else { pd } } else if l > 0.72 { ph } else if l > 0.0 { pl } else { pm }) }); } }
            } else {
                for y in -13..0 { for x in -8..8 { let (dx, dy) = ((x as f32 + 0.5) / (rx + 1.6), (y as f32 + 0.5 - cy + 0.5) / (ry + 1.5)); let d = dx.hypot(dy); let a = dy.atan2(dx);
                    if d > 1.0 + 0.10 * (a * 8.0 + look.crown as f32).cos() || dy > 0.45 { continue; }
                    let up = -dx * 0.5 - dy * 0.8; let alt = ((a * 4.0 / std::f32::consts::PI + 8.0 + look.crown as f32 * 0.5) as i32) % 2 == 0;
                    c.p(x, y, if up > 0.55 { if alt { ph } else { pl } } else if up > -0.1 { if alt { pl } else { pm } } else if alt { pm } else { pd }); } }
            }
        }
        Kind::Sundew => {
            let (d1, d2) = (hx(0x8e2c40), hx(0xd24e58)); let n = if hd { [9, 8, 10][look.crown as usize % 3] } else { 7 };
            for i in 0..n { let deg = -198.0 + 216.0 * i as f32 / (n - 1) as f32; let long = if i % 2 == 1 { 1.0 } else { 0.72 };
                let a = (deg + sway * 5.0).to_radians(); let a0 = deg.to_radians(); let ln = if hd { 6.6 * long } else { 2.7 + 0.5 * (i % 2) as f32 };
                let (x0, y0) = (a0.cos() * rx * 0.9, cy + a0.sin() * ry * 0.9); let sag = if wilt { ln * 0.55 } else { 0.0 };
                let (x1, y1) = (x0 + a.cos() * ln, y0 + a.sin() * ln + sag);
                if hd { c.line((x0 + 1.0, y0), (x1 + 1.0, y1), d1); c.line((x0, y0), (x1, y1), d2);
                    c.ell(x1 + 0.5, y1, 1.6, 1.6, &|nx, ny, _| Some(if nx + ny < -0.5 { hx(0xfff0f2) } else if nx + ny < 0.5 { hx(0xf4a0b0) } else { hx(0xc85878) })); }
                else { c.line((x0, y0), (x1, y1), mix(d1, d2, 0.6)); c.p(x1.floor() as i32, y1.floor() as i32, if i % 2 == 1 { hx(0xf8b8c4) } else { hx(0xe87a90) }); } }
        }
        _ => {}
    }
}

/// What of the crown is on top of the head: the marigold's sprout, the flytrap's trap, the
/// mushroom's cap. Returns its top.
fn crown_front(c: &mut Clay, kind: Kind, look: Look, hd: bool, (cy, rx, ry): (f32, f32, f32), sway: f32, wilt: bool) -> f32 {
    let top = cy - ry; let green = if wilt { [hx(0x5a6a2c), hx(0x8a9a48), hx(0xa8b468)] } else { [hx(0x3c7a2c), hx(0x6cb444), hx(0xa8e070)] };
    let o = sway.round() as i32;
    match (kind, hd) {
        (Kind::Marigold, true) => {
            let (sx, sy) = (sway * 0.7, top - 2.5);
            c.line((0.0, top + 1.0), (sx, sy), green[0]); c.line((-1.0, top + 1.0), (sx - 1.0, sy), green[1]);
            let t = sway * 13.0;
            if wilt { c.leaf((sx, sy), 38.0 + t, 7.0, 3.6, green); c.leaf((sx - 0.5, sy), 142.0 + t, 6.0, 3.4, green); return top - 3.0; }
            match look.crown {
                0 => { c.leaf((sx - 0.5, sy), -148.0 + t, 6.5, 4.0, green); c.leaf((sx, sy), -38.0 + t, 8.0, 4.6, green); }
                1 => { c.leaf((sx, sy), -62.0 + t, 8.2, 5.4, green); c.leaf((sx - 0.5, sy + 0.5), -165.0 + t, 4.0, 3.0, green); }
                _ => { c.leaf((sx - 0.5, sy), -160.0 + t, 5.6, 3.4, green); c.leaf((sx, sy), -20.0 + t, 5.6, 3.4, green); c.leaf((sx - 0.5, sy), -92.0 + t, 6.4, 3.8, green); }
            }
            top - 7.0
        }
        (Kind::Marigold, false) => {
            let t = top.round() as i32; let m = [('g', green[0]), ('L', green[2]), ('G', green[1])];
            let rows: &[&str] = if wilt { &["......", ".LggG.", ".L.gG."] } else { match look.crown { 0 => &["LL..GG", ".LGGG.", "..gg.."], 1 => &["...LLG", "..LLG.", "..gg.."], _ => &["..LL..", "LLGGGG", "..gg.."] } };
            for (j, r) in rows.iter().enumerate() { c.pat(-3 + if j < 2 { o } else { 0 }, t - 4 + j as i32, &[r], &m, false); }
            top - 4.0
        }
        (Kind::Flytrap, true) => {
            // two lobes, hinged at the top of the head, pink inside, a row of teeth round each
            let open = if wilt { 14.0 } else { [40.0, 30.0, 50.0][look.crown as usize % 3] };
            let (pd, pl, ph) = (hx(0xb83e5c), hx(0xec7688), hx(0xffacb0)); let tooth = hx(0xeaf6cc); let (ox, oy) = (0.0f32, top + 1.5);
            for side in [1.0f32, -1.0] {
                let a = (-90.0 + side * open + sway * 8.0).to_radians(); let (sa, ca) = a.sin_cos(); let ln = 8.6;
                for y in (oy - 12.0) as i32..=oy as i32 + 2 { for x in -13..13 {
                    let (dx, dy) = (x as f32 + 0.5 - ox, y as f32 + 0.5 - oy); let (u, b) = (dx * ca + dy * sa, (-dx * sa + dy * ca) * side);
                    if !(-0.5..=ln).contains(&u) { continue; } let v = (u / ln).clamp(0.0, 1.0); let w = 3.7 * (std::f32::consts::PI * (v * 0.9 + 0.1).powf(0.9)).sin().max(0.0).powf(0.55);
                    // (the inside faces the other lobe)
                    if b.abs() > w { continue; } c.p(x, y, if b > w * 0.25 { if side < 0.0 { green[2] } else { green[0] } } else if b > -w * 0.1 { green[1] } else if v > 0.7 { ph } else if v > 0.3 { pl } else { pd }); } }
                for i in 0..4 { let v = 0.34 + i as f32 * 0.2; let w = 3.7 * (std::f32::consts::PI * (v * 0.9 + 0.1).powf(0.9)).sin().max(0.0).powf(0.55); let (u, b) = (v * ln, -(w + 0.9) * side);
                    let (x, y) = (ox + u * ca - b * sa, oy + u * sa + b * ca); c.p(x.floor() as i32, y.floor() as i32, tooth); let (x, y) = (x + ca * 0.9, y + sa * 0.9); c.p(x.floor() as i32, y.floor() as i32, tooth); }
            }
            top - 7.0
        }
        (Kind::Flytrap, false) => {
            let t = top.round() as i32; let m = [('w', hx(0xeaf6cc)), ('g', green[2]), ('G', green[0]), ('P', hx(0xe0647c)), ('p', hx(0xffa4ac))];
            let rows: &[&str] = if wilt { &["..w.w...", ".gPpPG..", ".ggPGG.."] } else { match look.crown { 0 => &["w.w..w.w", "gPp..pPG", "gPPppPPG", ".gPPPPG."], 1 => &[".w.ww.w.", ".gPppPG.", ".gPPPPG.", "..gGGG.."], _ => &["w.w..w.w", "gpP..PpG", ".gPPPPG.", "..gPPG.."] } };
            for (j, r) in rows.iter().enumerate() { c.pat(-4 + if j < 2 { o.clamp(-1, 1) } else { 0 }, t - rows.len() as i32 + 1 + j as i32, &[r], &m, false); }
            top - 3.0
        }
        (Kind::Mushroom, _) => {
            let cap = hx(0x7468dc); let cf = [mix(cap, WHITE, 0.42), mix(cap, WHITE, 0.12), mix(cap, hx(0x2a1a70), 0.24), mix(cap, hx(0x201050), 0.48)];
            let (cr, ch) = if hd { ([12.6, 12.0, 13.0][look.crown as usize % 3], [8.6, 10.2, 7.8][look.crown as usize % 3]) } else { (6.6, if look.crown == 1 { 6.2 } else { 5.2 }) };
            // (its brim just over the glasses; wilting, it comes down at the sides)
            let by = if hd { cy - 5.5 } else { cy - 3.5 }; let (lx, ly, lz) = LDIR; let sh = sway * if hd { 0.7 } else { 0.4 };
            for y in (by - ch).floor() as i32..=by as i32 + 3 { for x in -15..15 {
                let fx = x as f32 + 0.5 - sh * ((by - y as f32) / ch).clamp(0.0, 1.0); let dx = fx / cr; let droop = if wilt { dx * dx * if hd { 2.6 } else { 1.2 } } else { dx * dx * if hd { 1.0 } else { 0.0 } };
                let dy = (y as f32 + 0.5 - by - droop) / ch; if dx.abs() > 1.0 { continue; } if dy > 0.0 || dx * dx + dy * dy > 1.0 { continue; }
                let nz = (1.0 - dx * dx - dy * dy).max(0.0).sqrt(); let d = dx * lx + dy * ly + nz * lz;
                let edge = dy * ch > -1.0;
                c.p(x, y, if edge { if hd { mix(hx(0xd8c4b4), cf[3], if dx > 0.2 { 0.45 } else { 0.2 }) } else if x % 2 == 0 { hx(0xb8a4b4) } else { cf[3] } } else if d > 0.95 { cf[0] } else if d > 0.62 { cf[1] } else if d > 0.25 { cf[2] } else { cf[3] });
            } }
            let spot = hx(0xf4f0ff); let sd = mix(spot, cap, 0.4); let u = if hd { 1.0 } else { 0.5 };
            for &(ox, oy, r) in match look.crown { 0 => &[(-6.0f32, -4.2f32, 1.5f32), (2.0, -6.2, 1.9), (8.0, -3.2, 1.3), (-1.8, -2.6, 0.9)][..], 1 => &[(-5.0, -5.4, 1.8), (4.8, -4.4, 1.6), (0.4, -8.2, 1.2), (-9.4, -2.4, 1.0)][..], _ => &[(0.0, -5.0, 2.1), (-7.6, -3.0, 1.4), (7.4, -3.4, 1.4)][..] } {
                let (x, y) = (ox * u + sh, by + oy * u);
                if hd { let mut d = std::mem::replace(c, Clay { px: vec![] }); let has = |q: &Clay, x: f32, y: f32| q.has(x as i32, y as i32); if has(&d, x, y) { d.ell(x, y, r, r, &|nx, ny, _| Some(if nx + ny > 0.7 { sd } else { spot })); } *c = d; }
                else { c.over(x.floor() as i32, y.floor() as i32, spot); if r > 1.4 { c.over(x.floor() as i32 + 1, y.floor() as i32, sd); } } }
            by - ch
        }
        (Kind::Sundew, _) => {
            // a curl of a young leaf on top
            if hd { let sx = sway * 0.8; c.line((0.0, top + 1.0), (sx, top - 2.0), green[1]); let side = if look.crown == 1 { -1.0 } else { 1.0 }; c.leaf((sx, top - 1.5), if wilt { 50.0 } else { -90.0 + side * 52.0 } + sway * 12.0, 5.2, 3.4, green); }
            top - if hd { 5.0 } else { 2.0 }
        }
    }
}

/// What it wears, over its crown and beside its face.
fn wear(c: &mut Clay, kind: Kind, look: Look, hd: bool, (cy, top): (f32, f32), sway: f32, turn: i32) {
    let cap = kind == Kind::Mushroom; let t = top.round() as i32; let y = cy.round() as i32;
    match (look.acc, hd) {
        // a blossom tucked by the ear (that ear turned away: it peeps out from behind the head)
        (1, true) => { let (x, y) = (-10 - 3 * (turn < 0) as i32, y - 7 - cap as i32); c.pat(x, y, &[".ww.", "wppw", "wpyw", ".ww."], &[('w', hx(0xfdf4ff)), ('p', hx(0xf6a8cc)), ('y', hx(0xd8608c))], false); c.p(x + 4, y + 3, hx(0x5f9e3c)); c.p(x + 4, y + 2, hx(0x8ccc58)); }
        (1, false) => { c.pat(-6, y - 4, &["wp", "pw"], &[('w', hx(0xfdf4ff)), ('p', hx(0xf090c0))], false); }
        // a pencil behind the other
        (2, true) => { let (x, y) = (6, y - 8); for j in 0..7 { let (px, py) = (x + j, y + 3 - j * 2 / 3); let col = match j { 0 => hx(0x2a2634), 1 => hx(0xead8c0), 6 => hx(0xf090a8), _ => hx(0x5ab8c8) }; c.p(px, py, col); c.p(px, py + 1, if j == 0 { hx(0xead8c0) } else { mix(col, hx(0x1a2050), 0.35) }); } }
        (2, false) => { for (j, col) in [hx(0xead8c0), hx(0x6ac8d8), hx(0x5ab8c8), hx(0xf090a8)].into_iter().enumerate() { c.p(3 + j as i32, y - 3 - j as i32 * 2 / 3, col); } }
        // headphones: a band over the head (under a cap, only the cups show)
        (3, true) => {
            if !cap { for x in -9..9 { let u = (x as f32 + 0.5) / 9.6; let yy = (cy - 1.0 - (1.0 - u * u).sqrt() * (cy - top + 1.2)).round() as i32; for q in 0..2 { c.p(x, yy + q, if q == 0 { hx(0x9aa8c0) } else { hx(0x48506a) }); } } for q in 0..5 { if turn <= 0 { c.p(9, y - 6 + q, hx(0x48506a)); } if turn >= 0 { c.p(-10, y - 6 + q, hx(0x7a88a4)); } } }
            for (x, m) in [(if turn > 0 { -9 } else { -11 }, false), (if turn < 0 { 6 } else { 8 }, true)] { if (turn > 0 && m) || (turn < 0 && !m) { continue; } let rows = if m { ["abd.", "abdd", "abdd", "abdd", "abd."] } else { [".bad", "bbad", "bbad", "bbad", ".bad"] }; c.pat(x, y - 3, &rows, &[('a', hx(0xc8d4e4)), ('b', hx(0x8494b0)), ('d', hx(0x4a5470))], false); }
        }
        (3, false) => { if !cap { for x in -4..4 { c.p(x, t - if (-3..3).contains(&x) { 1 } else { 0 }, hx(0x8a98b4)); } } for q in 0..3 { c.p(-6, y - 2 + q, hx(0xb4c2d8)); c.p(5, y - 2 + q, hx(0x7482a0)); } }
        // a bow, in its hair over one eye
        (4, true) => { let (x, yy) = (3 + sway.round() as i32 * cap as i32, t - 2); c.pat(x, yy, &["aa...aa", "abaeaba", "abbebbd", "ad...dd"], &[('a', hx(0xe0c8ff)), ('b', hx(0xb090e8)), ('e', hx(0xfaf0ff)), ('d', hx(0x7c5cb8))], false); }
        (4, false) => { c.pat(2, t - 2, &["a.a", "bab"], &[('a', hx(0xd8bcff)), ('b', hx(0xa080e0))], false); }
        // a ladybird, come to sit
        (5, true) => { let (x, yy) = if cap { (-8, t - 1) } else { (3, t - 2) }; c.pat(x, yy, &[".rrr.", "krkrR", "krrkR", ".d.d."], &[('r', hx(0xe8485a)), ('R', hx(0xa82840)), ('k', hx(0x261c2a)), ('d', hx(0x261c2a))], false); }
        (5, false) => { c.p(2, t - 1, hx(0xe8485a)); c.p(3, t - 1, hx(0xe8485a)); c.p(4, t - 1, hx(0x261c2a)); }
        // a star clip
        (6, true) => { let (x, y) = (5, y - 10 + cap as i32); c.pat(x, y, &["..s..", "sSSSs", ".SSs.", "sS.sd"], &[('S', hx(0xd8fff4)), ('s', hx(0x86e0d4)), ('d', hx(0x4a9ca0))], false); }
        (6, false) => { c.pat(2, t - 2, &[".S.", "sSs"], &[('S', hx(0xe4fff8)), ('s', hx(0x7ad8cc))], false); }
        _ => {}
    }
}

/// The scarf: two turns round the neck under the chin, a knot to one side, and its tail, which
/// hangs when it stands and streams out behind when it goes (`sw`: how far, and which way).
fn scarf_paint(c: &mut Clay, pz: &Pz, look: Look, hd: bool, (cy, rx): (f32, f32), hw: &dyn Fn(i32) -> f32) {
    let sw = pz.sw as f32; let two = look.scarf == 1; let striped = look.scarf == 2;
    let side: i32 = if pz.sw > 1 { 1 } else if pz.sw < -1 { -1 } else if look.tint == 1 { 1 } else { -1 }; let trail = pz.sw.abs() > 1;
    if hd {
        let sy = (cy + 2.5).round() as i32;
        let tail = |c: &mut Clay, x0: f32, sw: f32, len: f32| {
            // a strip three px wide that bends toward its end
            let (mut x, mut y) = (x0, sy as f32 + if trail { 1.0 } else { 3.0 }); let n = (len * 2.0) as i32;
            for q in 0..n { let u = q as f32 / n as f32; let bend = (sw * (13.0 + 15.0 * u)).clamp(-86.0, 86.0); let a = (90.0 - bend).to_radians(); x += a.cos() * 0.5; y += a.sin() * 0.5;
                let (nx, ny) = (-a.sin(), a.cos());
                for w in -1..=1 { let (px, py) = ((x + nx * w as f32).floor() as i32, (y + ny * w as f32).floor() as i32); if py >= 0 { continue; } let t = if u > 0.84 { if w == 0 { 1 } else { 4 } } else if striped && (u * 4.0) as i32 % 2 == 1 { 4 } else if w == 1 { 3 } else if w == 0 { 2 } else { 1 }; c.s(px, py, t); } }
        };
        let sf = side as f32;
        if trail { if two { tail(c, sf * (rx - 1.0), sw * 0.62, 6.5); } tail(c, sf * (rx - 1.0), sw, 8.5); }
        else { if two { tail(c, sf * 5.0 - sf * 3.0, sw * 0.6 - sf * 0.8, 3.0); } tail(c, sf * 5.0, sw + sf * 0.5, 5.0); }
        for x in -11..11 { let fx = x as f32 + 0.5; let dip = (1.4 * (1.0 - (fx / 9.5).powi(2))).round() as i32;
            for j in 0..3 { let y = sy + dip + j; if fx.abs() > hw(y) + 0.9 { continue; }
                let t = [3, 2, 1][j as usize] - (fx > 4.5) as i32 + (fx < -3.0 && j == 0) as i32; let t = if striped && (x + 12 + j / 2).rem_euclid(4) == 0 { 4 } else { t };
                c.s(x, y, t); } }
        // the knot
        if !trail { let x = side * 5; for (dx, dy, t) in [(-1, 0, 4), (0, 0, 3), (1, 0, 3), (-2, 1, 3), (-1, 1, 3), (0, 1, 2), (1, 1, 1), (-1, 2, 2), (0, 2, 1), (1, 2, 0), (-2, 2, 0)] { c.s(x + dx, sy + 1 + dy, t); } }
        return;
    }
    let sy = (cy + 1.5).round() as i32;
    // (streaming out: it waves, up at its end and down again, and narrows to one px)
    if trail { let x0 = side * 5 - (side < 0) as i32; for (j, drop) in (if pz.sw.abs() > 2 { [1, 1, 0] } else { [1, 2, 2] }).into_iter().enumerate() { let x = x0 + side * j as i32; c.s(x, sy + drop, if j == 2 { 4 } else { 2 }); if j < 2 { c.s(x, sy + 1 + drop, 0); } } }
    for x in -6i32..6 { let fx = x as f32 + 0.5; for j in 0..2 { if fx.abs() > hw(sy + j).max(4.6) + 0.3 { continue; } let t = if j == 0 { 3 } else { 1 } + (striped && x.rem_euclid(3) == 0) as i32 - (fx > 3.0 && j == 0) as i32; c.s(x, sy + j, t); } }
    if !trail { let x = if side < 0 { -4 } else { 2 }; let o = (pz.sw as i32).clamp(-1, 1); c.s(x, sy + 1, 4); c.s(x + 1, sy + 1, 2); for j in 2..4 { let x = x + if j == 3 { o } else { 0 }; c.s(x, sy + j, if j == 3 { 4 } else { 3 }); c.s(x + 1, sy + j, if two { 3 } else { 1 }); } }
}

// ---------------------------------------------------------------- what each carries from one frame to the next
/// How a worker is, this frame.
#[derive(Clone, Copy, Debug)]
struct Mood { /** how hard it is at it, 0 to 1, from its token rate, eased */ vig: f32, /** its own clock: it runs faster the harder it works, and never jumps */ beat: f64, /** seconds since it finished a turn, and where it was */ done: f32, done_at: (f32, f32), /** seconds since it stepped off the hatch's ladder, new here */ hello: f32, /** the bundle it comes and goes with: how much of it is there, 0 to 1 */ bag: f32 }
impl Mood { const PLAIN: Mood = Mood { vig: 0.5, beat: f64::NAN, done: 99.0, done_at: (0.0, 0.0), hello: 99.0, bag: 0.0 }; }
impl Cx<'_> {
    /// how agent `i` is (in the mock, nothing in particular)
    fn mood(&self, i: usize) -> Mood { self.mood.get(i).copied().unwrap_or(Mood { beat: self.t, ..Mood::PLAIN }) }
}
#[derive(Clone, Copy)]
struct Mind { vig: f32, beat: f64, act: Act, done: f64, done_at: (f32, f32), /** new here, and not yet in a seat */ new: bool, hello: f64, bag: f32, seen: f64 }
/// Every worker's mind, by its id.
#[derive(Default)]
struct Folk { by: std::collections::HashMap<&'static str, Mind>, last: f64 }
/// how hard `rate` tokens a minute is: 0 at a thousand, 1 at sixteen thousand
fn vigour(rate: f32) -> f32 { ((rate.max(1.0) / 1000.0).ln() / 16f32.ln()).clamp(0.0, 1.0) }
impl Folk {
    /// One frame on.
    fn step(&mut self, ags: &[Ag], ats: &[At], t: f64, calm: bool) -> Vec<Mood> {
        if t < self.last { self.by.clear(); }
        let first = self.by.is_empty(); let dt = if first { 0.0 } else { (t - self.last).clamp(0.0, 0.5) }; self.last = t;
        let out = ags.iter().zip(ats).map(|(g, a)| {
            let v = vigour(g.s.rate);
            let m = self.by.entry(g.s.id).or_insert(Mind { vig: v, beat: t, act: a.act, done: f64::NEG_INFINITY, done_at: (0.0, 0.0), new: !first && a.st == St::Out, hello: f64::NEG_INFINITY, bag: 0.0, seen: t });
            m.seen = t; m.vig += (v - m.vig) * (1.0 - (-dt as f32 / 1.5).exp()); m.beat += dt * (0.5 + 1.1 * m.vig as f64);
            // a turn done: it was at work, and now waits for you with the answer (or rests)
            if m.act != a.act { if m.act == Act::Work && !matches!(a.act, Act::Work | Act::Empty) && !(a.act == Act::Wait && g.wk == Wk::Ask) && a.st != St::Out { m.done = t; m.done_at = (a.x, a.y); } m.act = a.act; }
            // a newcomer: off the ladder it says hello; its bundle goes with it to its first seat
            if m.new && a.st == St::Walk && a.k == Ek::Walk && m.hello == f64::NEG_INFINITY { m.hello = t; }
            if m.new && a.st == St::Parked { m.new = false; }
            let want = (m.new || a.act == Act::Empty) as i32 as f32; m.bag = if m.new && a.st == St::Out { 1.0 } else { m.bag + (want - m.bag).clamp(-dt as f32 / 0.5, dt as f32 / 0.3) };
            if calm { return Mood { bag: 0.0, beat: t, ..Mood::PLAIN }; }
            Mood { vig: m.vig, beat: m.beat, done: (t - m.done).min(99.0) as f32, done_at: m.done_at, hello: (t - m.hello).min(99.0) as f32, bag: m.bag }
        }).collect();
        if self.by.len() > ags.len() + 20 { self.by.retain(|_, m| t - m.seen < 60.0); }
        out
    }
}
/// a value through (when, what) points, easing in and out of each
fn keys(u: f32, ks: &[(f32, f32)]) -> f32 {
    if u <= ks[0].0 { return ks[0].1; }
    for w in ks.windows(2) { if u <= w[1].0 { return w[0].1 + (w[1].1 - w[0].1) * sstep((u - w[0].0) / (w[1].0 - w[0].0).max(1e-4)); } }
    ks[ks.len() - 1].1
}
/// an arm's angle, to the nearest 6 degrees (a hand moves under a px: finer is the same picture)
fn deg(v: f32) -> i16 { (v / 6.0).round() as i16 * 6 }

#[cfg(test)]
mod folk_tests {
    use super::*;
    const KINDS: [Kind; 4] = [Kind::Marigold, Kind::Flytrap, Kind::Mushroom, Kind::Sundew];

    /// A crowd of people, not stamps: thirty ids give at least twenty looks, an id always the same
    /// one; and whatever the look, the body, the eyes and the hands are in the same place.
    #[test]
    fn a_look_goes_with_an_id_and_changes_no_size() {
        let ids: Vec<u32> = (0..30).map(|i| seed_of(&format!("session-{i}"))).collect();
        let all: std::collections::HashSet<Look> = ids.iter().map(|s| look_by(*s)).collect();
        assert!(all.len() >= 20, "only {} looks in thirty", all.len());
        assert!(ids.iter().all(|s| look_by(*s) == look_by(*s)));
        for k in [1, 2] { for kind in KINDS {
            let plain = doll(kind, STAND, Look::default(), k);
            for s in &ids { let d = doll(kind, STAND, look_by(*s), k); assert_eq!((d.eye, d.hand, d.lhand), (plain.eye, plain.hand, plain.lhand), "{} k={k}: {:?} moves it", kid(kind), look_by(*s)); }
        } }
    }

    /// Whatever it wears, and whichever way it looks: both its eyes are as they would be without it.
    #[test]
    fn what_it_wears_leaves_its_eyes_whole() {
        // (the eyes' own colours)
        let own = [0x1a1826, 0xe8f2ff, 0x5a6a8a, 0x4c5684].map(|c| hx(c).map(|v| v as u8));
        for k in [2, 1] { for kind in KINDS { for sq in -1..=2 { for turn in -1..=1 { for gaze in -1..=1 { for (up, dn) in [(false, false), (true, false), (false, true)] {
            let pz = Pz { sq, turn, gaze, up, dn, ..STAND };
            let eyes = |acc: u8| -> Vec<(i8, i8, [u8; 3])> {
                let d = doll(kind, pz, Look { acc, ..Look::default() }, k); let at = lenses(d.eye.0, d.eye.1 - (k == 1) as i32, turn as i32, k == 2);
                d.px.iter().filter(|p| p.3 & 3 == 0 && own.contains(&p.2) && at.contains(&(p.0 as i32, p.1 as i32))).map(|p| (p.0, p.1, p.2)).collect()
            };
            let bare = eyes(0); assert!(bare.len() >= (6 * k * k) as usize, "{} k={k}: its crown is over its eyes: sq {sq}, turn {turn}, gaze {gaze}, up {up}", kid(kind));
            for acc in 1..=6 { assert!(eyes(acc) == bare, "{} k={k}: what it wears ({acc}) is over an eye: sq {sq}, turn {turn}, gaze {gaze}, up {up}, down {dn}", kid(kind)); }
        } } } } } }
    }

    /// Between the porch's sign and the brows of the row on the bench a letter fits, whatever the window's size.
    #[test]
    fn a_letter_fits_under_the_porchs_sign() {
        for cols in [120, 128, 160, 200, 240, 320] { for rows in 35..=90 {
            let Some(z) = LiveSize::fit(cols, rows, |h| h - 8) else { continue };
            let rw = rw_of(z); let q = rw.room(R::Front).unwrap();
            let Some(bench) = q.kinds.iter().position(|s| *s == Seat::Step).map(|s| q.spots[s].1) else { continue };
            for k in [1, 2] {
                let d = doll(Kind::Marigold, Pz { hi: true, up: true, ..STAND }, Look::default(), k); let brow = bench as f32 + (d.eye.1 - k) as f32 / k as f32;
                assert!((Sc::sign_y(&rw, q) + 10) as f32 <= brow, "{cols}x{rows} k={k}: a letter under the sign is over a face");
            }
        } }
    }

    /// The project's colour shows on every one of them: a scarf of so many px, in its five tones,
    /// standing, sitting, at work and on the way.
    #[test]
    fn the_scarf_always_shows() {
        for (k, least) in [(1, 10), (2, 36)] { for kind in KINDS { for (j, pz) in [STAND, Pz { sit: true, ..STAND }, Pz { la: 30, ra: 150, dn: true, ..STAND }, Pz { la: 252, ra: -72, up: true, ..STAND }, going(Ek::Walk, 1, 0.2, k == 2), going(Ek::Walk, -1, 0.7, k == 2)].into_iter().enumerate() {
            let n = doll(kind, pz, Look::default(), k).px.iter().filter(|p| p.3 & 3 == 1).count();
            assert!(n >= least, "{} k={k} pose {j}: {n} px of scarf", kid(kind));
        } } }
    }

    fn crew(t: f64) -> (Vec<Ag>, Vec<At>) { let c = rw_cast("busy", Sz4::Full); let sim = Sim::new(rw_full(43).world(), c.who.clone()); let ats = (0..c.ags.len()).map(|i| sim.at(i, t)).collect(); (c.ags, ats) }

    /// However its token rate jumps about, a worker's own clock runs on smoothly: never back,
    /// never by more than 1.7 times the time gone; and the fast ones' runs twice the slow ones'.
    #[test]
    fn effort_is_eased_and_its_clock_never_jumps() {
        let (mut ags, ats) = crew(100.0); let mut f = Folk::default(); let dt = 0.0625;
        let mut was = f.step(&ags, &ats, 100.0, false);
        for n in 1..600 {
            for (i, a) in ags.iter_mut().enumerate() { a.s.rate = match (n / 40 + i) % 3 { 0 => 0.0, 1 => 16_000.0, _ => 2_500.0 }; }
            let now = f.step(&ags, &ats, 100.0 + n as f64 * dt, false);
            for (a, b) in was.iter().zip(&now) { let d = b.beat - a.beat; assert!((0.4 * dt..1.7 * dt).contains(&d), "the clock moved {d:.3} in {dt}"); assert!((b.vig - a.vig).abs() < 0.06, "effort jumped {} to {}", a.vig, b.vig); }
            was = now;
        }
        let run = |rate: f32| { let (mut ags, ats) = crew(100.0); ags.iter_mut().for_each(|a| a.s.rate = rate); let mut f = Folk::default(); let a = f.step(&ags, &ats, 100.0, false)[0].beat; let mut b = a; for n in 1..=160 { b = f.step(&ags, &ats, 100.0 + n as f64 * dt, false)[0].beat; } b - a };
        assert!(run(16_000.0) > 2.0 * run(900.0), "a fast one is no livelier than a slow one");
    }

    /// The moments: a turn done is cheered once and where it was; being asked something is no
    /// cause for cheer; nobody is new on the first frame.
    #[test]
    fn a_turn_done_is_cheered_and_a_question_is_not() {
        let (mut ags, mut ats) = crew(100.0); let mut f = Folk::default();
        assert!(f.step(&ags, &ats, 100.0, false).iter().all(|m| m.hello > 50.0 && m.done > 50.0 && m.bag < 0.5));
        let work: Vec<usize> = (0..ags.len()).filter(|&i| ats[i].act == Act::Work).take(2).collect(); let [a, b] = work[..] else { panic!("two at work") };
        (ats[a].act, ags[a].wk) = (Act::Wait, Wk::Turn); (ats[b].act, ags[b].wk) = (Act::Wait, Wk::Ask);
        let m = f.step(&ags, &ats, 100.1, false);
        assert!(m[a].done == 0.0 && m[a].done_at == (ats[a].x, ats[a].y), "no cheer for a turn done");
        assert!(m[b].done > 50.0, "a cheer for a question");
        assert!((f.step(&ags, &ats, 101.1, false)[a].done - 1.0).abs() < 1e-3, "cheered again");
    }

    /// The light on a worker comes and goes with the way it walks: never a jump from one px to the
    /// next, through a wall or up a ladder. By night it only touches its colours, by day not at all.
    #[test]
    fn the_light_on_a_worker_never_jumps() {
        let c = rw_cast("busy", Sz4::Full); let rw = rw_full(43); let sim = Sim::new(rw.world(), c.who.clone()); let ats: Vec<At> = (0..c.ags.len()).map(|i| sim.at(i, 0.0)).collect();
        let cx = Cx { t0: 0.0, rw: &rw, sim: &sim, ags: &c.ags, ats: &ats, m: &c.m, t: 0.0, ask: 0, turn: 0, oldest: 0.0, subs: 0, chalk: (0, 0, 0.0), duos: &[], mood: &[] };
        for night in [false, true] {
            let s = Sc::new(34, 10, 1, night, 0.0); let far = |a: Glim, b: Glim| (0..3).map(|j| (a.top[j] - b.top[j]).abs().max((a.rim[j] - b.rim[j]).abs()).max((a.air[j] - b.air[j]).abs() * 255.0)).fold(0.0, f32::max);
            for y in (rw.crust..rw.h).step_by(3) { for x in 0..rw.w - 1 {
                let (x, y) = (x as f32, y as f32); let l = s.glim(&cx, x, y);
                assert!(far(l, s.glim(&cx, x + 1.0, y)) < 24.0 && far(l, s.glim(&cx, x, y + 1.0)) < 24.0, "the light jumps at ({x}, {y})");
                assert!(l.air.iter().all(|v| (0.74..1.2).contains(v)), "({x}, {y}): the air is too thick: {:?}", l.air);
                assert!(night || (l.air, l.top_a, l.rim_a, l.low) == ([1.0; 3], 0.0, 0.0, 0.0), "({x}, {y}): it is day: {l:?}");
            } }
        }
    }
    /// A look at a neighbour is returned: whoever looks one way, the one there looks back.
    #[test]
    fn glances_are_returned() {
        let c = rw_cast("busy", Sz4::Full); let rw = rw_full(43); let sim = Sim::new(rw.world(), c.who.clone()); let mut seen = 0;
        for n in 0..200 {
            let t = 100.0 + n as f64 * 0.43; let ats: Vec<At> = (0..c.ags.len()).map(|i| sim.at(i, t)).collect();
            let cx = Cx { t0: 0.0, rw: &rw, sim: &sim, ags: &c.ags, ats: &ats, m: &c.m, t, ask: 0, turn: 0, oldest: 0.0, subs: 0, chalk: (0, 0, 0.0), duos: &[], mood: &[] };
            let s = Sc::new(4, 4, 1, false, t); let meet: Vec<i8> = (0..ats.len()).map(|i| s.meet_of(&cx, i)).collect();
            for i in 0..ats.len() { if meet[i] == 0 { continue; } seen += 1;
                // (the second starts its look a moment later: it is there, beside it, either way)
                let back = (0..ats.len()).any(|j| j != i && ats[j].room == ats[i].room && (ats[j].x - ats[i].x).abs() < 24.0 && (ats[j].x - ats[i].x).signum() as i8 == meet[i] && (meet[j] == -meet[i] || meet[j] == 0));
                assert!(back, "agent {i} looks at nobody at t={t:.2}"); }
        }
        assert!(seen > 20, "nobody ever looks at anybody ({seen})");
    }
}
