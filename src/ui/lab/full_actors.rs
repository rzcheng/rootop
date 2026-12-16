// ---------------------------------------------------------------- the scientists at twice the band's size
/// A pose. Life (the Rootworks): `sq` squashes the body by that many sprite px (breath), `tip`
/// sways the sprout a px either way, `up` lifts the eyes a px, `mo` is the mouth (0 a smile, 1
/// an open "o", 2 flat). `turn` turns the body (`gaze` only the eyes): -1 a three-quarter view
/// to the left, 1 to the right. `hi`: the right hand held up over the head (a bell rung overhead).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Pz { la: i16, ra: i16, fl: (i8, i8), fr: (i8, i8), shut: bool, gaze: i8, sit: bool, sq: i8, tip: i8, up: bool, mo: u8, turn: i8, hi: bool, /** short arms, held close (on the move) */ stub: bool }
const STAND: Pz = Pz { la: 120, ra: 60, fl: (0, 0), fr: (0, 0), shut: false, gaze: 0, sit: false, sq: 0, tip: 0, up: false, mo: 0, turn: 0, hi: false, stub: false };
/// A drawn pose: its px (baked: x, y, colour, the face's over the body's), where its head's top,
/// its hands and its eyes' middle are (sprite px from its feet).
struct Act2 { spr: Spr, pix: Vec<(i16, i16, [u8; 3])>, head: i32, hand: (i32, i32), lhand: (i32, i32), eye: (i32, i32) }
impl Act2 {
    /// draw at `x`, `y` (canvas px of its feet), `alpha` < 1 fades it in
    fn blit(&self, cv: &mut Canvas, x: i32, y: i32, alpha: f32) {
        if !self.pix.is_empty() {
            for &(px, py, c) in &self.pix { let (xx, yy) = (x + px as i32, y + py as i32); let c = [c[0] as f32, c[1] as f32, c[2] as f32];
                if alpha >= 1.0 { cv.set(xx, yy, c); } else if alpha > 0.0 { let d = cv.get(xx, yy); cv.set(xx, yy, mix(d, c, alpha)); } }
        } else { self.spr.blit_at(cv, x, y, None, alpha); }
    }
}
type Poses = std::collections::HashMap<(u8, Pz, i32, i32), std::rc::Rc<Act2>>;
thread_local! { static ACTORS: std::cell::RefCell<Poses> = Default::default(); static SMALL: std::cell::RefCell<(Poses, Poses)> = Default::default(); }

fn kid(k: Kind) -> u8 { match k { Kind::Marigold => 0, Kind::Flytrap => 1, Kind::Mushroom => 2, Kind::Sundew => 3 } }
fn actor(kind: Kind, pz: Pz, k: i32) -> std::rc::Rc<Act2> {
    ACTORS.with(|m| m.borrow_mut().entry((kid(kind), pz, k, 0)).or_insert_with(|| std::rc::Rc::new(actor_draw(kind, pz, k, k as f32))).clone())
}
/// how many poses are cached, and their px
#[cfg(test)]
fn actors_stat() -> (usize, usize) { SMALL.with(|m| { let m = m.borrow(); (m.0.len() + m.1.len(), m.0.values().chain(m.1.values()).map(|a| a.pix.len()).sum()) }) }
/// half the size: the band's own scale (std 0.5, HD 1.0), for a crowd; baked to a list of px
/// (breath, blinks and glances multiply the poses: the last 2000 and, until those are full, the
/// 2000 before them that have not been asked for since; about 12 MB in HD at most)
fn actor_s(kind: Kind, pz: Pz, k: i32) -> std::rc::Rc<Act2> {
    SMALL.with(|m| {
        let (new, old) = &mut *m.borrow_mut();
        let key = (kid(kind), pz, k, 1);
        if let Some(a) = new.get(&key) { return a.clone(); }
        if new.len() >= 2000 { *old = std::mem::take(new); }
        let a = old.remove(&key).unwrap_or_else(|| {
            let mut a = actor_draw(kind, pz, 1, k as f32 * 0.5);
            let mut all: std::collections::BTreeMap<(i32, i32), Rgb> = a.spr.px.iter().map(|(&p, &c)| (p, c)).collect();
            for (&p, &c) in &a.spr.top { all.insert(p, c); }
            a.pix = all.into_iter().map(|((x, y), c)| (x as i16, y as i16, c.map(|v| v.round().clamp(0.0, 255.0) as u8))).collect();
            a.spr = Spr::new();
            std::rc::Rc::new(a)
        });
        new.insert(key, a.clone());
        a
    })
}
fn actor_draw(kind: Kind, pz: Pz, k: i32, s: f32) -> Act2 {
    let l = &light();
    let mut sp = Spr::new();
    let (base, rx0, ry0, p) = body_of(kind);
    // (turned, the sprout leans away from where it faces)
    let sq = pz.sq as f32; let tip = (pz.tip - pz.turn).clamp(-1, 1) as f32; let turn = pz.turn.signum() as f32;
    let (rx, ry) = (rx0 * s + sq * 0.5, ry0 * s - sq * 0.5);
    let bottom = if pz.sit { 0.0 } else { -2.0 * s };
    let (cx, cy) = (0.0f32, bottom - ry);
    let g1 = l.tone(hx(0x3f7a22), 0.5, None); let g2 = l.tone(hx(0x8cc85a), 1.0, None);
    if kind == Kind::Marigold {
        let (pd, pl) = (l.tone(hx(0xC85E36), 0.55, Some(0.6)), l.tone(hx(0xF09A5E), 1.0, Some(0.6)));
        let n = if s >= 2.0 { 9 } else { 7 };
        for i in 0..n { let a = -195.0 + i as f32 * (210.0 / (n - 1) as f32); let r0 = ry * 0.45; let (sa, ca) = a.to_radians().sin_cos();
            petal(&mut sp, (cx + ca * r0, cy - ry * 0.15 + sa * r0), a, 8.0 * s + 0.5, (if s >= 2.0 { 5.6 } else { 6.5 }) * s + 0.5, pd, pl, true); }
    }
    let mut dew = vec![]; let mut crown = cy - ry;
    if kind == Kind::Sundew {
        let (st1, st2) = (l.tone(hx(0xA83838), 0.6, None), l.tone(hx(0xE06050), 1.0, None));
        for i in 0..9 { let (sa, ca) = (-190.0 + i as f32 * 25.0f32 + tip * 6.0).to_radians().sin_cos(); let r0 = ry * 0.75; let ln = (if i % 2 == 1 { 6.5 } else { 5.0 }) * s + 1.0;
            let (sx, sy) = (cx + ca * r0, cy - 0.5 * s + sa * r0);
            let st = (ln * 2.0) as i32; for j in 0..st { let u = j as f32 / st as f32; for o in 0..k { sp.p(sx + ca * ln * u + o as f32, sy + sa * ln * u, if u > 0.5 { st2 } else { st1 }); } }
            let tip = (sx + ca * ln, sy + sa * ln); crown = crown.min(tip.1); dew.push(tip); }
    }
    // The arms: a shoulder at the body's rim, 7 sprite px (s) long, 2 device px thick in HD
    // (1 in standard), a mitten at the hand. An arm that hangs out at its side goes behind the
    // body; one raised over the shoulder, or reaching across the body, is drawn in front of it
    // (after the head), with a dark edge where it lies over the body, so every pose reads. A raised
    // hand stays beside the head, never over the eyes.
    let arm_base = if kind == Kind::Mushroom { hx(0xEFE2C8) } else { base };
    let [ash, amd, alt, ahi] = l.ramp4(arm_base);
    let hdq = s >= 0.75;
    let face_hw = if hdq { 7.0 } else { 4.0 } * (s / if hdq { 1.0 } else { 0.5 });
    let (mut hand, mut lhand) = ((0, 0), (0, 0));
    let mut fronts: Vec<Vec<(i32, i32, Rgb)>> = vec![];
    for (side, a) in [(-1.0f32, pz.la as f32), (1.0, pz.ra as f32)] {
        let (sa, ca) = a.to_radians().sin_cos();
        let front = sa < -0.2 || side * ca < 0.3;
        let (sx0, sy0) = (cx + side * rx * 0.85, cy + 1.5 * s);
        // (raised, a little longer, so the hand clears the body's outline)
        let hi = pz.hi && side > 0.0;
        let seg = if hi { if hdq { 2.5 * s } else { 3.0 * s } } else if sa < -0.5 { if hdq { 1.35 * s } else { 1.7 * s } } else { 1.15 * s } * if pz.stub { 0.62 } else { 1.0 };
        let mut px: Vec<(i32, i32, Rgb)> = vec![];
        let mut tip = (0.0f32, 0.0f32);
        let steps = if hdq { 6 } else { 7 };
        for q in 0..=steps {
            let d = q as f32 * seg * 6.0 / steps as f32;
            let (mut ax, ay) = (sx0 + ca * d, sy0 + sa * d);
            // (up beside the body and the head, just outside its outline: never over the face)
            if ay < sy0 - 0.5 { let lim = face_hw.max(rx + 1.5 * s); let u = ((sy0 - ay) / (2.0 * s)).min(1.0); let lim = side * (sx0 - cx) + (lim - side * (sx0 - cx)) * u; if side * (ax - cx) < lim { ax = cx + side * lim; } }
            // (held up over the head: past the top of the head the hand comes in over it)
            if hi { let top = cy - ry - 1.0; if ay < top { let v = ((top - ay) / (4.0 * s)).min(1.0); ax += (cx + 3.0 * s - ax) * v; } }
            tip = (ax, ay);
            if hdq {
                for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { px.push(((ax - 0.5).round() as i32 + ox, (ay - 0.5).round() as i32 + oy, if oy == 0 { alt } else { amd })); }
            } else { px.push((ax.round() as i32, ay.round() as i32, alt)); }
        }
        // the mitten
        let (hx0, hy0) = ((tip.0).round() as i32, (tip.1).round() as i32);
        if hdq {
            for (ox, oy, c) in [(-1, -1, alt), (0, -1, ahi), (1, -1, alt), (-1, 0, alt), (0, 0, alt), (1, 0, amd), (0, 1, amd), (-1, 1, amd)] { px.push((hx0 + ox, hy0 + oy, c)); }
        } else { px.push((hx0, hy0, ahi)); }
        if side > 0.0 { hand = (hx0, hy0) } else { lhand = (hx0, hy0) }
        if front { fronts.push(px); } else { for (x, y, c) in px { sp.p(x as f32, y as f32, c); } }
    }
    if !pz.sit {
        let fc = l.tone(mix(base, hx(0x2e2a24), 0.55), 0.4, None); let fcl = l.tone(mix(base, hx(0x2e2a24), 0.4), 0.8, None);
        for (fx, (dx, up)) in [(-5.0f32, pz.fl), (2.0, pz.fr)] { for x in 0..3 * k { for y in 0..2 * k + 1 + up as i32 * 0 { sp.p(fx * s + (dx as i32 * k + x) as f32, (-y - up as i32 * k) as f32, if y >= k { fcl } else { fc }); } } }
    }
    blob(&mut sp, l, (cx, cy, rx, ry), base, p, &[], base);
    // turned: the far third of the body (and what is behind it) in shade
    if turn != 0.0 { for (&(x, _), c) in sp.px.iter_mut() { if (x as f32 + 0.5 - cx) * -turn > rx * 0.4 { *c = [c[0] * 0.85, c[1] * 0.85, c[2] * 0.85]; } } }
    let top = cy - ry;
    let head = match kind {
        // (standard: a straight 3 px stem and a 2×1 leaf each side, only the leaves sway, by a
        // whole px: no diagonal 1 px lines to alias into dashes)
        Kind::Marigold if s < 0.75 => { let sx = cx.round();
            for j in 0..3 { sp.p(sx, top - j as f32, g1); }
            let (ly, o) = (top - 3.0, tip.signum());
            for (dx, c) in [(-2.0, g1), (-1.0, g2), (1.0, g2), (2.0, g1)] { sp.p(sx + dx + o, ly, c); }
            sp.p(sx, ly, g2); top - 4.0 }
        Kind::Marigold => { let n = 2 * k; for j in 0..n { sp.p(cx + (tip * j as f32 / n as f32).round(), top - j as f32, g1); }
            let o = (cx + tip, top - s + 1.0); petal(&mut sp, o, -60.0 + tip * 16.0, 4.5 * s + 1.0, 3.0 * s + 1.0, g1, g2, false); petal(&mut sp, o, -130.0 + tip * 16.0, 3.0 * s + 1.0, 2.4 * s + 1.0, g1, g2, false); top - 5.0 * s }
        Kind::Flytrap => {
            let (pk1, pk2) = (l.tone(hx(0xC8505A), 0.6, None), l.tone(hx(0xF08A8A), 1.0, None));
            let (hcx, hcy) = (cx, top - s); let r = 7.5 * s + 0.5;
            for side in [-1.0f32, 1.0] {
                let (uy, ux) = (-90.0 + side * 38.0f32 + tip * 7.0).to_radians().sin_cos();
                for yy in (hcy - r).floor() as i32 - 1..hcy.ceil() as i32 + 2 { for xx in (hcx - r).floor() as i32 - 1..(hcx + r).ceil() as i32 + 2 {
                    let (dx, dy) = (xx as f32 + 0.5 - hcx, yy as f32 + 0.5 - hcy); let along = dx * ux + dy * uy; let across = -dx * uy + dy * ux;
                    if along < 0.0 || along > r || across.abs() > r * 0.5 * (std::f32::consts::PI * (along / r).min(1.0)).sin().powf(0.6) + 0.3 { continue; }
                    sp.p(xx as f32, yy as f32, if across * side < 0.0 { if along < r * 0.75 { pk2 } else { pk1 } } else if side < 0.0 { g2 } else { g1 }); } }
                for i in 0..4 { let t = (i as f32 + 0.7) / 4.2; let a = (-90.0 + side * 38.0f32 + tip * 7.0).to_radians(); let off = r * 0.42 * (std::f32::consts::PI * t).sin().powf(0.6) + 1.2 * s;
                    let (bx, by) = (hcx + a.cos() * r * t + (a + side * 1.57).cos() * off, hcy + a.sin() * r * t + (a + side * 1.57).sin() * off);
                    for o in 0..k { sp.p(bx + o as f32, by, l.tone(hx(0xE8F4C8), 1.0, None)); } }
            }
            hcy - r * 0.85
        }
        Kind::Mushroom => {
            let cap = hx(0x6A62D0); let (cr, ch) = (rx * 1.55, ry); let (ccx, ccy) = (cx, cy - ry * 0.25); let (lx, ly, lz) = LDIR;
            for yy in (ccy - ch).floor() as i32 - 1..ccy.ceil() as i32 + 1 { for xx in (ccx - cr).floor() as i32 - 1..(ccx + cr).ceil() as i32 + 2 {
                let (dx, dy) = ((xx as f32 + 0.5 - ccx) / cr, (yy as f32 + 0.5 - ccy) / ch); if dx * dx + dy * dy > 1.0 || dy > 0.0 { continue; }
                let nz = (1.0 - dx * dx - dy * dy).max(0.0).sqrt(); let d = dx * lx + dy * ly + nz * lz;
                let mut c = l.tone(cap, if d < 0.18 { 0.28 } else if d < 0.6 { 0.62 } else { 1.0 }, Some(0.6));
                if yy >= ccy.floor() as i32 - k { c = l.tone(hx(0xC8B49A), 0.45, None); }
                sp.p(xx as f32, yy as f32, c); } }
            for (ox, oy) in [(-6.0f32, -5.0f32), (3.0, -7.0), (8.0, -3.0), (-10.0, -2.0)] { let (sx, sy) = (ccx + ox * s, ccy + oy * s); let r = k - 1; for a in -r..=r { for b in -r..=r { if a.abs() + b.abs() <= r { sp.over(sx + a as f32, sy + b as f32, hx(0xF4F0FF)); } } }
                let q = k as f32; for (dx, dy) in [(q, 0.0), (-q, 0.0), (0.0, q), (0.0, -q)] { sp.over(sx + dx, sy + dy, mix(hx(0xF4F0FF), cap, 0.45)); } }
            ccy - ch
        }
        Kind::Sundew => crown - 1.0,
    };
    // the arms in front: over the body, a dark edge on the side away from the light
    let edge = mix(ash, hx(0x1a2216), 0.35);
    for px in &fronts {
        let mine: std::collections::HashSet<(i32, i32)> = px.iter().map(|p| (p.0, p.1)).collect();
        for &(x, y, _) in px { for (dx, dy) in [(0, 1), (1, 0)] { let q = (x + dx, y + dy); if !mine.contains(&q) && sp.has(q.0, q.1) { sp.p(q.0 as f32, q.1 as f32, edge); } } }
        for &(x, y, c) in px { sp.p(x as f32, y as f32, c); }
    }
    outline(&mut sp);
    let mut ey = (cy - 4.0 * s).round(); if kind == Kind::Mushroom { ey += (1.5 * s).round(); } if pz.up { ey -= 1.0; }
    // (turned, the face moves toward where it faces: 2 device px in HD, 1 in standard)
    let fxo = (pz.gaze as f32 * s).round() + turn * if hdq { 2.0 } else { 1.0 };
    if s < 0.75 { face_mt(&mut sp, cx + fxo, ey, pz.shut, false, pz.mo, pz.turn); } else if s < 1.5 { face_mt(&mut sp, cx + fxo, ey, pz.shut, true, pz.mo, pz.turn); } else { face2(&mut sp, cx + fxo, ey, pz.shut); }
    // (the dew under a raised hand: the hand stays in front)
    let arm_at: std::collections::HashSet<(i32, i32)> = fronts.iter().flatten().map(|p| (p.0, p.1)).collect();
    for (tx, ty) in dew { let r = if s >= 2.0 { 2 } else { 0 }; for a in -r..=r.max(1) { for b in -r..=r.max(1) { if r > 0 && a * a + b * b > 5 { continue; } if arm_at.contains(&((tx + a as f32).round() as i32, (ty + b as f32).round() as i32)) { continue; } sp.over((tx + a as f32).round(), (ty + b as f32).round(), if a + b < -1 { hx(0xFFF4F4) } else if a + b < 1 { hx(0xF0A0A8) } else { hx(0xC85060) }); } } }
    Act2 { spr: sp, pix: vec![], head: head.floor() as i32 - 1, hand, lhand, eye: ((cx + fxo).round() as i32, ey as i32) }
}
/// the face at four times the band's pixels: eyes, glasses, a smile, a blush
fn face2(sp: &mut Spr, cx: f32, ey: f32, shut: bool) {
    let (cy, e) = (ey + 5.0, [cx - 8.5, cx + 7.5]);
    let mut el = |sp: &mut Spr, x: f32, y: f32, rx: f32, ry: f32, lo: f32, c: Rgb| { for yy in (y - ry) as i32 - 1..=(y + ry) as i32 + 1 { for xx in (x - rx) as i32 - 2..=(x + rx) as i32 + 2 { let d = ((xx as f32 - x) / rx).hypot((yy as f32 - y) / ry); if d <= 1.0 && d >= lo { sp.over(xx as f32, yy as f32, c); } } } };
    for x in e {
        if shut { for q in -4..=4i32 { let y = cy + 2.0 - (q * q) as f32 / 9.0; sp.over(x + q as f32, y, EYE); sp.over(x + q as f32, y - 1.0, EYE); } }
        else { el(sp, x, cy, 3.8, 4.9, 0.0, EYE); el(sp, x - 1.0, cy - 2.0, 1.6, 1.9, 0.0, mix(WHITE, hx(0x6a8ab0), 0.15)); el(sp, x + 1.5, cy + 2.5, 1.1, 1.1, 0.0, hx(0x8a98a8)); }
        el(sp, x, cy - 0.5, 6.3, 6.6, 0.84, FRAME_DK); el(sp, x, cy - 1.2, 6.3, 5.8, 0.86, FRAME);
        for q in 0..3 { sp.over(x + 3.0 + q as f32 * 0.7, cy - 5.0 + q as f32, mix(WHITE, FRAME, 0.2)); }
    }
    for x in (e[0] + 6.0) as i32..(e[1] - 5.0) as i32 { sp.over(x as f32, cy - 2.0, FRAME); sp.over(x as f32, cy - 1.0, FRAME_DK); }
    for (x, d) in [(e[0] - 7.0, -1.0f32), (e[1] + 7.0, 1.0)] { for q in 0..3 { sp.over(x + d * q as f32, cy - 2.0, FRAME_DK); } }
    for q in -3..=3i32 { let y = cy + 9.0 - (q * q) as f32 / 4.0; sp.over(cx - 0.5 + q as f32, y, EYE); if q.abs() < 3 { sp.over(cx - 0.5 + q as f32, y - 1.0, EYE); } }
    for x in [e[0] - 7.5, e[1] + 7.0] { for yy in 0..3 { for xx in 0..5 { let (px, py) = ((x - 2.0) as i32 + xx, (cy + 6.0) as i32 + yy); if let Some(c) = sp.at(px, py) { sp.over(px as f32, py as f32, mix(c, hx(0xF09AB0), 0.5)); } } } }
}

