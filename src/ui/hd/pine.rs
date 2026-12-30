//! The Sky Garden's Cloud Pine (HD, 1-px detail): the shared shape (`ui::pine`) painted in the
//! Sky Garden's light. The static parts go into the world's cached layer (`world::Builder`):
//! the crown's soft shadow on the grass, the six cloud pads lit as volumes (sunlit needle tips,
//! a shaded underside with a bounce rim, the shadows the high pads cast on the low ones, haze on
//! the far ones), the pads' shadows on the trunk and boughs, the sap gauge in its carved window
//! and the pine cones under the bough (big recent files). What moves is drawn per frame
//! (`scene::Hd::moving_world`): the gauge's bubble and its ruby bead near full, slow light
//! shafts by day, low mist round the foot and fireflies among the pads at night.
use super::px::*;
use super::world::{Geo, K, Owner};
use crate::ui::pine::{self, Pad, Part};

/// The pads in HD px, and HD px per tree unit.
pub fn pads(g: &Geo) -> (Vec<Pad>, f32) {
    let p = g.skel.pads.iter().map(|&(cx, cy, rx, ry)| Pad { cx: cx * K, cy: cy * K, rx: rx * K, ry: ry * K }).collect();
    (p, g.skel.unit * K)
}

/// The crown's box (x0, y0, x1, y1) in HD px, with room for the tufts.
pub fn crown_box(g: &Geo) -> (f32, f32, f32, f32) {
    let (p, _) = pads(g);
    if p.is_empty() {
        return (g.tx - 8.0, g.gy as f32 - 40.0, g.tx + 8.0, g.gy as f32 - 20.0);
    }
    let x0 = p.iter().map(|p| p.cx - p.rx).fold(f32::MAX, f32::min);
    let x1 = p.iter().map(|p| p.cx + p.rx).fold(f32::MIN, f32::max);
    let y0 = p.iter().map(|p| p.cy - p.ry * 1.4).fold(f32::MAX, f32::min);
    let y1 = p.iter().map(|p| p.cy + p.ry).fold(f32::MIN, f32::max);
    (x0, y0, x1, y1)
}

/// The needles' ramp for the strain and the disk: the pine; charred on fire; drying toward
/// straw when sweaty; low disk rusts the lit tips.
fn ramp(ld: i32, low: bool) -> [Rgb; 5] {
    if ld >= 3 {
        pine::CHAR
    } else if low {
        std::array::from_fn(|k| mix(pine::PINE[k], pine::RUST[k], 0.6))
    } else if ld == 2 {
        std::array::from_fn(|k| mix(pine::PINE[k], pine::DRY[k], 0.42))
    } else {
        pine::PINE
    }
}

/// The crown's soft shadow on the grass, thrown a little right (the sun is up and to the left).
pub fn ground_shadow<P: Paint>(cv: &mut P, l: &Light, g: &Geo) {
    if g.skel.pads.is_empty() {
        return;
    }
    let (x0, _, x1, _) = crown_box(g);
    let (cx, hw) = ((x0 + x1) / 2.0 + 6.0 * g.skel.unit * K, (x1 - x0) / 2.0 * 0.8);
    let k = if l.m.night() { 0.6 } else { 1.0 };
    for x in (cx - hw) as i32..=(cx + hw) as i32 {
        let f = (x as f32 + 0.5 - cx).abs() / hw.max(1.0);
        if f >= 1.0 || x < 0 || x >= g.w {
            continue;
        }
        let top = g.surf_at(x as f32).round() as i32;
        let depth = ((1.0 - f * f) * 6.0) as i32;
        for y in top..=top + depth {
            if cv.ok(x, y) {
                let c = cv.read(x, y);
                let m = 1.0 - k * if f < 0.7 { 0.22 } else { 0.12 };
                cv.put(x, y, [c[0] * m, c[1] * m, c[2] * m]);
            }
        }
    }
}

/// The cloud pads, lit as volumes (see `ui::pine::cells`), each pixel marked in `owner` with
/// its pad (index + 1).
pub fn paint_pads<P: Paint>(cv: &mut P, l: &Light, g: &Geo, ld: i32, low: bool, owner: &mut Owner) {
    let (p, unit) = pads(g);
    if p.is_empty() {
        return;
    }
    let m = &l.m;
    let fire = ld >= 3;
    let night = m.night;
    let r = ramp(ld, low);
    let keep = 0.55 - 0.25 * night;
    let lv = |c: Rgb| if fire { c } else { mix(l.sh(c, 0.85), c, keep) };
    let hi = mix(lv(r[4]), mix(m.key, WHITE, 0.3), 0.45);
    let bounce = mix(lv(r[1]), mix(hx(0xc8a050), hx(0x4a5a90), night), 0.35);
    for c in pine::cells(&p, unit, false) {
        let sunny = !fire && night < 0.5;
        let mut col = match c.part {
            Part::TopTuft => {
                if c.tip && sunny {
                    hi
                } else {
                    lv(r[3])
                }
            }
            Part::BotTuft => lv(r[0]),
            Part::Body => {
                let base = lv(r[c.tone.round().clamp(0.0, 4.0) as usize]);
                if c.tip && sunny {
                    hi // the sun on the needle tips
                } else if c.bounce && !fire {
                    mix(base, bounce, 0.55) // the bounce from the ground on the underside's rim
                } else {
                    base
                }
            }
        };
        if !fire && c.haze > 0.0 {
            col = mix(col, m.haze, c.haze);
        }
        if !fire && c.rim && night > 0.0 {
            col = mix(col, hx(0x8fb4e8), 0.25 * night); // the moon on the pads' top edge
        }
        if fire {
            if c.bounce || c.part == Part::BotTuft {
                col = mix(col, hx(0xc8401a), 0.3); // the fire lights the undersides
            }
            let (ax, ay) = ((c.x / 4) as f32, (c.y / 4) as f32);
            if pine::hs(ax, ay) < 0.05 && pine::hs(ax * 1.3 + 2.0, ay) < 0.7 {
                col = mix(hx(0xc8401a), hx(0xffb040), pine::hs(c.x as f32, c.y as f32)); // clustered embers
            }
        }
        if m.snow > 0.5 && c.rim && c.part == Part::TopTuft && !fire {
            col = mix(col, hx(0xf4f8ff), 0.85);
        }
        cv.pi(c.x, c.y, col);
        owner.set(c.x, c.y, c.pad as u16 + 1);
    }
}

/// The pads' shadows across the trunk and boughs (`wood`: their pixels).
pub fn wood_shade<P: Paint>(cv: &mut P, g: &Geo, wood: &[(i32, i32)], owner: &Owner) {
    let (p, unit) = pads(g);
    if p.is_empty() {
        return;
    }
    let reach = (14.0 * unit) as i32;
    for &(x, y) in wood {
        if owner.get(x, y) > 0 || !cv.ok(x, y) {
            continue;
        }
        let dd = pine::shadowed(&p, x as f32, y as f32, None, None, reach, 2);
        if dd > 0 {
            let k = if (dd as f32) < 8.0 * unit { 0.55 } else { 0.72 };
            let c = cv.read(x, y);
            cv.put(x, y, [c[0] * k, c[1] * k, c[2] * k]);
        }
    }
}

/// The sap gauge's window in HD px: left edge, top and bottom row, width.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gauge {
    pub x0: i32,
    pub yt: i32,
    pub yb: i32,
    pub w: i32,
}

pub fn gauge(g: &Geo) -> Option<Gauge> {
    let s = g.skel.gauge;
    (s.w > 0).then(|| Gauge { x0: (s.x0 as f32 * K) as i32, yt: (s.yt as f32 * K) as i32, yb: (s.yb as f32 * K) as i32 + 1, w: (s.w as f32 * K) as i32 })
}

/// The categories' colour at a fill position (0..1 of the used space), in the crown's fill order.
fn cat_at(cats: &[f32; 6], f: f32) -> usize {
    let tot: f32 = cats.iter().sum::<f32>().max(1e-6);
    let mut acc = 0.0;
    for (k, c) in cats.iter().enumerate() {
        acc += c / tot;
        if f <= acc + 1e-6 {
            return k;
        }
    }
    5
}

/// The sap gauge (static part): a glass vial in a carved window in the trunk; amber sap in
/// bands of the categories' colours, bottom up; a meniscus glint; ruby near full; it glows
/// like a lamp at night. Returns the sap's top row.
pub fn paint_gauge<P: Paint>(cv: &mut P, l: &Light, gg: Gauge, cats: &[f32; 6], ld: i32) -> f32 {
    let Gauge { x0, yt, yb, w } = gg;
    let m = &l.m;
    let night = m.night;
    let fire = ld >= 3;
    let lt = |c: Rgb| if fire { mix(c, BLACK, 0.3) } else { l.tone(c, 0.7, Some(0.6)) };
    let (lip_hi, lip_lo, dark) = (lt(hx(0xa08868)), lt(hx(0x4a3426)), mix(hx(0x140c08), BLACK, 0.2));
    // the carved lip, 2 px, its corners rounded
    for y in yt - 2..=yb + 2 {
        for x in x0 - 2..x0 + w + 2 {
            let inside = x0 <= x && x < x0 + w && yt <= y && y <= yb;
            let corner = (y <= yt + 1 || y >= yb - 1) && (x == x0 || x == x0 + w - 1);
            let outer_corner = (y < yt || y > yb) && (x < x0 || x >= x0 + w) && (y == yt - 2 || y == yb + 2 || x == x0 - 2 || x == x0 + w + 1);
            if outer_corner {
                continue;
            }
            if !inside || corner {
                cv.pi(x, y, if y < yt || x < x0 { lip_hi } else { lip_lo });
            } else {
                cv.pi(x, y, dark);
            }
        }
    }
    let used: f32 = cats.iter().sum::<f32>().clamp(0.0, 1.0);
    let hgt = (yb - yt) as f32;
    let level = yb as f32 - hgt * used;
    let full = used > 0.92;
    let ly = level.ceil() as i32;
    for y in ly..=yb {
        let f = (yb - y) as f32 / (hgt * used).max(1.0);
        let mut c = mix(crate::ui::tree::CATS[cat_at(cats, f)], hx(0xf0b040), 0.22);
        if full {
            c = mix(c, hx(0xe0503a), 0.4);
        }
        c = if fire { mix(c, BLACK, 0.25) } else { mix(mix(l.tone(c, 0.8, Some(0.7)), c, 0.5 * night), hx(0xffe0a0), 0.2 * night) };
        for x in x0..x0 + w {
            if (y <= yt + 1 || y >= yb - 1) && (x == x0 || x == x0 + w - 1) {
                continue;
            }
            let k = if x == x0 + 1 {
                1.12
            } else if x == x0 + w - 1 {
                0.86
            } else {
                1.0
            };
            cv.pi(x, y, [c[0] * k, c[1] * k, c[2] * k].map(|v| v.min(255.0)));
        }
    }
    if used > 0.02 {
        for x in x0 + 1..x0 + w - 1 {
            let c = cv.read(x, ly.min(cv.h() - 1).max(0));
            cv.pi(x, ly, mix(c, WHITE, 0.5)); // the meniscus glint
        }
    }
    for y in yt + 2..ly.min(yb - 1) {
        let c = cv.read(x0 + 1, y);
        cv.pi(x0 + 1, y, mix(c, WHITE, 0.25)); // the glass's highlight
    }
    if (night > 0.5 && !fire) || full {
        let (cx, cy) = (x0 as f32 + w as f32 / 2.0, (level + yb as f32) / 2.0);
        let col = if full { hx(0xff5030) } else { hx(0xffb050) };
        let r = 10.0;
        for y in (cy - r - 1.0) as i32..=(cy + r + 1.0) as i32 {
            for x in (cx - r - 1.0) as i32..=(cx + r + 1.0) as i32 {
                let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) / r;
                if d < 1.0 && !(x0 - 2 <= x && x < x0 + w + 2 && yt - 2 <= y && y <= yb + 2) {
                    cv.pa(x as f32, y as f32, col, 0.16 * ((1.0 - d) * 3.0).ceil() / 3.0);
                }
            }
        }
    }
    level
}

/// The gauge's motion: a slow bubble rising through the sap; near full the ruby breathes and a
/// bead swells on the lip and runs down the bark.
pub fn gauge_motion<P: Paint>(cv: &mut P, gg: Gauge, used: f32, t: f64, fire: bool) {
    let Gauge { x0, yt, yb, w } = gg;
    let hgt = (yb - yt) as f32;
    if used > 0.02 {
        let fill = (hgt * used).max(1.0);
        let v = ((t / (4.5 + fill as f64 * 0.06)).rem_euclid(1.0)) as f32;
        let by = (yb as f32 - v * fill).round();
        let bx = (x0 + w / 2) as f32;
        let a = sm(0.0, 0.15, v) * (1.0 - sm(0.85, 1.0, v));
        cv.pa(bx, by, WHITE, 0.45 * a);
        cv.pa(bx - 1.0, by, WHITE, 0.25 * a);
    }
    if used > 0.92 {
        let ph = (t / 3.0).rem_euclid(1.0) as f32;
        let ruby = if fire { hx(0xd04020) } else { hx(0xf07050) };
        let (bx, ly) = ((x0 + w / 2) as f32, (yt - 3) as f32);
        if ph < 0.45 {
            let a = sm(0.0, 0.45, ph);
            cv.pa(bx, ly, ruby, a);
            cv.pa(bx + 1.0, ly, ruby, a);
            cv.pa(bx, ly + 1.0, ruby, a);
        } else {
            let k = (ph - 0.45) / 0.55;
            let y = ly + k * (hgt + 6.0);
            let a = 1.0 - sm(0.7, 1.0, k);
            cv.pa((x0 + w + 2) as f32, y.round(), ruby, a);
            cv.pa((x0 + w + 2) as f32, y.round() + 1.0, mix(ruby, WHITE, 0.3), a);
        }
    }
}

/// Day: soft shafts of light slanting down through the gaps between the tiers (they breathe
/// slowly). Night: fireflies among the pads.
#[allow(clippy::too_many_arguments)]
pub fn light<P: Paint>(cv: &mut P, m: &Mood, g: &Geo, owner: &Owner, t: f64, fire: bool, calm: bool, a: f32) {
    if g.skel.pads.is_empty() || fire {
        return;
    }
    let (x0, y0, x1, _) = crown_box(g);
    let gy = g.gy as f32;
    let night = m.night;
    let day = 1.0 - night;
    if day > 0.02 && m.rays >= 0.0 {
        let col = mix(m.key, WHITE, 0.3);
        let fall = (gy - y0).max(1.0);
        for (k, off) in [0.2f32, 0.45, 0.7].into_iter().enumerate() {
            let bx = x0 + (x1 - x0) * off;
            let hw = (6 + 4 * (k % 2)) as f32;
            let breathe = if calm { 0.85 } else { 0.75 + 0.25 * (t * 0.5 + k as f64 * 2.0).sin() as f32 };
            for y in y0 as i32..g.gy {
                let xc = bx + (y as f32 - y0) * 0.55;
                let fade = 1.0 - (y as f32 - y0) / fall;
                for x in (xc - hw) as i32..=(xc + hw) as i32 {
                    if owner.get(x, y) > 0 {
                        continue;
                    }
                    let f = (x as f32 + 0.5 - xc).abs() / hw;
                    let al = 0.09 * (1.0 - f).max(0.0) * fade * breathe * day * a;
                    if al > 0.004 {
                        cv.add(x as f32, y as f32, col, al);
                    }
                }
            }
        }
    }
    if night > 0.4 {
        let nk = ((night - 0.4) / 0.3).clamp(0.0, 1.0) * a;
        for i in 0..10 {
            let fi = i as f32;
            let tt = if calm { 0.0 } else { t };
            let x = x0 + pine::hs(fi, 1.0) * (x1 - x0) + (tt * 0.6 + fi as f64 * 1.3).sin() as f32 * 6.0;
            let y = y0 + (0.4 + 0.6 * pine::hs(fi, 2.0)) * (gy - y0) + (tt * 0.5 + fi as f64).cos() as f32 * 4.0;
            let on = 0.5 + 0.5 * (tt * 2.0 + fi as f64 * 1.7).sin() as f32;
            for yy in (y - 5.0) as i32..=(y + 5.0) as i32 {
                for xx in (x - 5.0) as i32..=(x + 5.0) as i32 {
                    let d = (xx as f32 + 0.5 - x).hypot(yy as f32 + 0.5 - y) / 5.0;
                    if d < 1.0 {
                        cv.add(xx as f32, yy as f32, hx(0xc8ff70), 0.14 * on * nk * ((1.0 - d) * 3.0).ceil() / 3.0);
                    }
                }
            }
            cv.pa(x.floor(), y.floor(), hx(0xe8ff90), on * nk);
        }
    }
}

/// Low wisps of mist drifting round the pine's foot (not on fire).
pub fn mist<P: Paint>(cv: &mut P, m: &Mood, g: &Geo, t: f64, calm: bool, a: f32) {
    if g.skel.pads.is_empty() {
        return;
    }
    let u = g.skel.unit * K;
    let col = mix(hx(0xf4f6fa), hx(0x6a78a8), m.night);
    let tt = if calm { 0.0 } else { t };
    for i in 0..4 {
        let fi = i as f32;
        let cx = g.tx + (-40.0 + fi * 22.0) * u + (tt * 0.2 + fi as f64).sin() as f32 * 8.0;
        let cy = g.gy as f32 - (3.0 + (i % 2) as f32 * 2.0) * 2.0;
        let (rx, ry) = ((14.0 + 4.0 * (i % 3) as f32) * u, 4.0);
        for y in (cy - ry) as i32..=(cy + ry) as i32 {
            for x in (cx - rx) as i32..=(cx + rx) as i32 {
                let d = ((x as f32 + 0.5 - cx) / rx).powi(2) + ((y as f32 + 0.5 - cy) / ry).powi(2);
                if d < 1.0 {
                    // (in three crisp steps, no blur)
                    let k = ((1.0 - d) * 3.0).ceil() / 3.0;
                    cv.pa(x as f32, y as f32, col, 0.13 * k * a);
                }
            }
        }
    }
}

/// A pine cone hanging under the bough at (x, y) (a big recent file): rows of scales, lit at
/// the top left.
pub fn cone<P: Paint>(cv: &mut P, l: &Light, x: f32, y: f32, fire: bool) {
    let t = |c: Rgb| if fire { mix(c, BLACK, 0.4) } else { l.tone(c, 0.7, Some(0.55)) };
    let (lo, md, hi) = (t(hx(0x5a3a22)), t(hx(0x8a5a32)), t(hx(0xc08a50)));
    let stem = t(hx(0x4a3020));
    cv.p(x, y, stem);
    cv.p(x, y + 1.0, stem);
    let rows: [&[i32]; 7] = [&[0], &[-1, 0, 1], &[-2, -1, 0, 1, 2], &[-2, -1, 0, 1, 2], &[-1, 0, 1, 2], &[-1, 0, 1], &[0]];
    for (ry, row) in rows.iter().enumerate() {
        for &rx in row.iter() {
            let c = if (rx + ry as i32) % 2 == 0 { if rx < 0 { hi } else { md } } else { lo };
            cv.p(x + rx as f32, y + 2.0 + ry as f32, c);
        }
    }
}

/// The trunk's foot going into the ground: root buttresses flaring out along the grass on both
/// sides and sinking into it (lit along their tops, dark where they meet the ground), a contact
/// shadow round the foot, and grass growing up over the roots' tips. `rows`: the trunk's rows
/// (centre, half width) from `top`; `frost`: how white the season leaves that grass. Returns the
/// roots' pixels (the pads shade them too).
pub fn foot<P: Paint>(cv: &mut P, l: &Light, g: &Geo, top: i32, rows: &[(f32, f32)], straw: f32, frost: f32) -> Vec<(i32, i32)> {
    let mut wood = vec![];
    let Some(&(cx, hw)) = rows.last() else { return wood };
    // (the roots follow the pine's own trunk width, not the swell round the gauge: a narrow
    // window's tree keeps a narrow foot)
    let r = g.skel.trunk.first().map(|t| t.2 * K / 2.0).unwrap_or(hw).min(hw);
    let foot = top + rows.len() as i32 - 1;
    let fire = l.m.heat >= 2.5;
    let bark = |diff: f32| if fire { mix(hx(0x2a201d), hx(0x524038), diff) } else { l.shade(hx(0x7a5a40), diff, 0.8, 1.0) };
    // the contact shadow: the grass darkens toward the foot
    let reach = hw + r * 1.6;
    for x in (cx - reach) as i32..=(cx + reach) as i32 {
        if !cv.ok(x, 0) {
            continue;
        }
        let f = ((x as f32 + 0.5 - cx).abs() / reach).min(1.0);
        let k = 0.35 * (1.0 - f * f);
        let sy = g.surf_at(x as f32).round() as i32;
        for y in sy - 1..=sy + 3 {
            if cv.ok(x, y) {
                let c = cv.read(x, y);
                cv.put(x, y, mix(c, [c[0] * 0.45, c[1] * 0.42, c[2] * 0.4], k));
            }
        }
    }
    // root buttresses: two each side, the near one longer and thicker
    let roots: [(f32, f32, f32, f32); 4] = [(-1.0, 0.25, 0.6, 0.55), (-1.0, 0.75, 1.3, 0.8), (1.0, 0.3, 0.5, 0.45), (1.0, 0.8, 1.1, 0.7)];
    for (i, &(side, at, len, thick)) in roots.iter().enumerate() {
        let x0 = cx + side * hw * at;
        let ln = r * len + 3.0;
        let thick = (r * thick).clamp(3.0, 9.0);
        let n = ln as i32;
        for d in 0..=n {
            let f = d as f32 / ln;
            let x = x0 + side * d as f32;
            let xi = x.round() as i32;
            let sy = g.surf_at(x).round();
            // it rises off the trunk's flank and tapers into the grass (a gentle hump)
            let h = thick * (1.0 - f).powf(1.4) + 0.8 * (f * 9.0 + i as f32).sin().max(0.0) * (1.0 - f);
            let ytop = (sy + 1.0 - h).round() as i32;
            let ybot = sy as i32 + 1;
            for y in ytop..=ybot {
                let v = (y - ytop) as f32 / (ybot - ytop).max(1) as f32;
                // lit along its top toward the sun (left), dark underneath where it meets the soil
                let toward = if side < 0.0 { 0.15 } else { 0.0 };
                let diff = if y == ytop { 0.85 + toward } else { 0.55 - 0.45 * v };
                let mut c = bark(diff.clamp(0.0, 1.0));
                if y >= ybot - 1 {
                    c = mix(c, hx(0x1e140e), 0.35);
                }
                if y == ytop && d > 0 && i % 2 == 0 {
                    // (the short root sits behind the long one: a dark crease where they meet)
                    c = mix(c, hx(0x1e140e), 0.25);
                }
                cv.pi(xi, y, c);
                wood.push((xi, y));
            }
        }
    }
    // the trunk's own bottom rows darken into the ground (contact occlusion)
    for (j, &(rcx, rhw)) in rows.iter().enumerate().rev().take(5) {
        let y = top + j as i32;
        let k = 0.12 * (5 - (foot - y)).max(0) as f32;
        for x in (rcx - rhw) as i32..=(rcx + rhw) as i32 {
            if cv.ok(x, y) {
                let c = cv.read(x, y);
                cv.put(x, y, mix(c, hx(0x1e140e), k));
            }
        }
    }
    // grass growing up over the roots' tips and the foot's edges
    if !fire {
        let gc = |c: Rgb| l.sh(mix(mix(c, hx(0xc8b070), straw), hx(0xe8eef6), frost), 0.8);
        let (lit, mid) = (gc(hx(0x8cc860)), gc(hx(0x6aa84a)));
        for x in (cx - reach) as i32..=(cx + reach) as i32 {
            let xf = x as f32;
            if (xf - cx).abs() < hw + r * 0.9 || hs(xf, 5.1) > 0.6 {
                continue;
            }
            let sy = g.surf_at(xf).round();
            let hgt = 2 + (hs(xf, 6.3) * 3.0) as i32;
            for k in 0..hgt {
                cv.p(xf, sy - k as f32, if k == hgt - 1 { lit } else { mid });
            }
        }
    }
    wood
}
