//! The agent lab: a band across the top of the Tokens page in graphics terminals, where each
//! live agent session is a scientist at a bench (docs/concepts/agent-lab).
//!
//! - **Who:** a species per agent: Claude a marigold, Codex a Venus flytrap, Gemini a star-cap
//!   mushroom, all in round gold glasses. (Leaflings are the garden's processes, so no agent is
//!   one.)
//! - **Working:** on its stool with a dropper over its vial (that session's tokens); gold packets
//!   climb the vial's tube to the ceiling pipe, which feeds the big flask (today's total).
//! - **Waiting for you:** blocked on a question or an approval: at its bench, an amber `!` card
//!   held up, so it never reads as play.
//! - **Idle:** its turn done: off its stool doing something silly (juggling flasks, a paper
//!   plane, a Rubik's cube), napping after 5 minutes; its lamp is off.
//!
//! Drawn at 2×4 scene px a cell, or 4×8 in HD (`k` = 1 or 2), in the HD sprite style (one
//! outline round each silhouette, stepped light from the top left). Each character pose is
//! painted once and cached; the room behind them is a cached layer; a frame draws only the fills,
//! drips, packets and gags. Motion is time-based (`t`, seconds).
mod cube;
mod gauge;
mod lectern;
mod room;
/// the Rootworks scene (view 8)
pub(crate) use room::full_concepts as rw;

use super::canvas::Canvas;
use super::hd::px::{Light, Rgb, Spr, WHITE, hx, mix};
use std::collections::HashMap;

/// The scientists' species.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Marigold,
    Flytrap,
    Mushroom,
    /// a ChatGPT work chat: a sundew, at the scribe's lectern instead of a workbench
    Sundew,
}

/// The species of an agent ("claude", "codex", "gemini", "chatgpt"; others are marigolds).
pub fn kind_of(agent: &str) -> Kind {
    match agent {
        "codex" => Kind::Flytrap,
        "gemini" => Kind::Mushroom,
        "chatgpt" => Kind::Sundew,
        _ => Kind::Marigold,
    }
}

/// What a station shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Act {
    Work,
    /// blocked on you (a question or an approval)
    Wait,
    Juggle,
    Plane,
    /// solving a Rubik's cube (see [`cube_play`])
    Cube,
    Nap,
    /// a free bench (no session)
    Empty,
}

/// One bench.
#[derive(Clone, Debug)]
pub struct Station {
    pub kind: Kind,
    /// the agent's colour (the vial's band)
    pub accent: Rgb,
    pub act: Act,
    /// the vial's fill, 0..1
    pub fill: f32,
    /// a stable 0..1 offset so stations don't move in step
    pub phase: f32,
    /// what it was doing before `act`, and how long ago that changed (seconds): it hops from the
    /// old spot to the new one rather than jumping
    pub from: Act,
    pub since: f32,
    /// how far its gold packets have climbed (standard px, summed frame by frame from the rate:
    /// see [`packet_speed`]), so a change of rate changes their pace, never their place
    pub flow: f64,
    /// the session's context fill (0..1), when its window is known: the bench's gauge
    pub ctx: Option<f32>,
    /// how many times the session has compacted: the plate under the gauge
    pub compactions: u16,
}

/// The gold packets' climbing speed for a rate (work tokens a minute), in standard px a second:
/// about 2 to 7 (× k in scene px).
pub fn packet_speed(rate: f32) -> f64 {
    2.0 + (rate as f64 / 4000.0).min(5.0)
}

/// The week shelf in calendar order (Sunday first): each day's fill, the best day, each day's
/// letter for the slate under it, and today's slot. Slots after today hold last week's days,
/// drawn fainter.
#[derive(Clone, Copy, Debug)]
pub struct Week {
    pub fills: [f32; 7],
    pub best: Option<usize>,
    pub days: [char; 7],
    pub today: usize,
}

/// What the band shows.
pub struct LabIn<'a> {
    pub stations: &'a [Station],
    /// today's flask fill, 0..1
    pub flask: f32,
    /// the week shelf (Sunday first), when shown
    pub week: Option<Week>,
    /// seconds, for motion
    pub t: f64,
    /// scene px per standard px: 1 normal, 2 HD
    pub k: i32,
    pub bg: Rgb,
    /// 0..1, the page's fade
    pub fade: f32,
}

/// Cells a station takes, the flask's area, the week shelf's.
pub const STATION_COLS: u16 = 16;
pub const FLASK_COLS: u16 = 24;
pub const SHELF_COLS: u16 = 20;

/// Where the stations start (cells from the band's left), with and without the week shelf.
pub fn stations_x(shelf: bool) -> u16 {
    FLASK_COLS + if shelf { SHELF_COLS } else { 0 }
}

// ------------------------------------------------------------------ palette and light

const INK: Rgb = hx(0x0e1210);
const EYE: Rgb = hx(0x1c2414);
/// Gold, dark to light (the lab's and the honey jars').
pub(crate) const GOLD: [Rgb; 4] = [hx(0x9A5A1C), hx(0xD99A2B), hx(0xF6C453), hx(0xFFEBB0)];
const GLASS_LIT: Rgb = hx(0xb8d4ec);
const GLASS_MID: Rgb = hx(0x6f93b5);
const GLASS_DARK: Rgb = hx(0x3d5670);
const GLASS_IN: Rgb = hx(0x243240);
const COPPER: [Rgb; 4] = [hx(0x5a2e1a), hx(0xa0582e), hx(0xd88a52), hx(0xf6c49a)];
const BRASS: [Rgb; 4] = [hx(0x5a4320), hx(0x8a6a30), hx(0xC9A24A), hx(0xF0D890)];
/// the Rootworks' brass: old and greenish, under the warm band (amber is the waiters')
const OLD_BRASS: [Rgb; 4] = [hx(0x4a4030), hx(0x7a6c48), hx(0xa89a6a), hx(0xd8d0a8)];
const WOOD: [Rgb; 4] = [hx(0x3a2616), hx(0x5a3c24), hx(0x7a5232), hx(0x9a6c44)];
const STEEL: [Rgb; 4] = [hx(0x2a3038), hx(0x4a5562), hx(0x7a8898), hx(0xb8c4d0)];
const FRAME: Rgb = hx(0xD8A64A);
const FRAME_DK: Rgb = hx(0x8a6424);
const AMBER: Rgb = hx(0xEF9F27);

/// The lab's light: a warm lamp from the top left, a cool fill.
fn light() -> Light {
    let mut m = super::hd::rig::day();
    m.sky = [hx(0x1a2030), hx(0x22304a), hx(0x3a5070), hx(0x6a8ab0)];
    m.key = hx(0xffe2b0);
    m.key_k = 1.15;
    m.amb = hx(0x6a7ab0);
    m.amb_k = 0.72;
    m.haze = hx(0x30384a);
    m.sun = (0.3, 0.1);
    Light::new(m, 100.0, 100.0)
}

/// Light direction for every sprite (characters are cached, so the light doesn't follow them).
const LDIR: (f32, f32, f32) = (-0.385, -0.577, 0.731);

fn outline(sp: &mut Spr) {
    sp.outline(LDIR.0, LDIR.1, INK, 0.8, 0.45);
}

// ------------------------------------------------------------------ the scientists

/// A pose, cached per species and density.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Pose {
    /// on the stool, a little flask of gold held low (between pours)
    WorkHold,
    /// on the stool, the flask lifted over the funnel (and tipped to pour)
    WorkLift,
    /// on the stool, the right arm straight up (holding a card)
    HandUp,
    /// standing, both arms up (juggling)
    Juggle,
    /// standing, the left arm up and out (throwing)
    Throw,
    /// standing, arms down behind the body: its hands are the mittens on the cube it holds
    Cube,
    /// sitting on the floor, asleep
    Nap,
    /// standing, both arms stretched up, eyes shut: a yawn before a nap
    Yawn,
    /// on the stool, the right hand forward on the lectern's page (the sundew writing)
    Write,
    /// on the stool, arms down, asleep (the sundew dozing under its book)
    Doze,
}

/// A painted pose: the sprite (feet centre at 0,0) and the top of its head (negative px).
struct Drawn {
    spr: Spr,
    head: i32,
    /// the right hand and the left, relative to the feet
    hand: (i32, i32),
    lhand: (i32, i32),
    /// its arms' light and mid tones (the mittens on a held cube)
    skin: (Rgb, Rgb),
}

fn blob(sp: &mut Spr, l: &Light, (cx, cy, rx, ry): (f32, f32, f32, f32), base: Rgb, p: f32, ribs: &[f32], rib_c: Rgb) {
    let [sh, md, lt, hi] = l.ramp4(base);
    let (lx, ly, lz) = LDIR;
    for yy in (cy - ry - 2.0).floor() as i32..(cy + ry + 2.0).ceil() as i32 {
        let dy = (yy as f32 + 0.5 - cy) / ry;
        if dy.abs() > 1.0 {
            continue;
        }
        let hw = rx * (1.0 - dy.abs().powf(p)).powf(1.0 / p);
        for xx in (cx - rx - 2.0).floor() as i32..(cx + rx + 3.0).ceil() as i32 {
            let dx = (xx as f32 + 0.5 - cx) / hw.max(0.01);
            if dx.abs() > 1.0 {
                continue;
            }
            let nx = dx * hw / rx;
            let nz = (1.0 - nx * nx - dy * dy * 0.85).max(0.0).sqrt();
            let diff = nx * lx + dy * ly + nz * lz;
            let mut c = if diff < 0.18 {
                sh
            } else if diff < 0.6 {
                md
            } else {
                lt
            };
            for &r in ribs {
                if (dx - r).abs() < 1.1 / hw.max(1.0) && dy.abs() < 0.92 {
                    c = rib_c;
                }
            }
            sp.p(xx as f32, yy as f32, c);
        }
    }
    let (hx_, hy_) = (cx + lx * rx * 0.42, cy - ry * 0.45 + ly * 1.5);
    for (ox, oy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
        sp.p(hx_ + ox, hy_ + oy, hi);
    }
}

/// A leaf or petal from (ox, oy) at `ang` degrees, `ln` long and `wd` wide; the side toward the
/// light lighter.
#[allow(clippy::too_many_arguments)]
fn petal(sp: &mut Spr, (ox, oy): (f32, f32), ang: f32, ln: f32, wd: f32, dark: Rgb, light: Rgb, round: bool) {
    let (sa, ca) = ang.to_radians().sin_cos();
    let r = ln + wd;
    for yy in (oy - r).floor() as i32 - 1..(oy + r).ceil() as i32 + 2 {
        for xx in (ox - r).floor() as i32 - 1..(ox + r).ceil() as i32 + 2 {
            let (px, py) = (xx as f32 + 0.5 - ox, yy as f32 + 0.5 - oy);
            let u = px * ca + py * sa;
            let v = -px * sa + py * ca;
            if u < 0.0 || u > ln {
                continue;
            }
            let t = u / ln;
            let hw = if round {
                wd * 0.5 * (std::f32::consts::PI * (t * 0.9 + 0.1).min(1.0)).sin().powf(0.45)
            } else {
                wd * 0.5 * (std::f32::consts::PI * (t * 1.15).min(1.0)).sin().powf(0.7)
            };
            if v.abs() > hw {
                continue;
            }
            sp.p(xx as f32, yy as f32, if v * ca < 0.3 { light } else { dark });
        }
    }
}

fn body_of(kind: Kind) -> (Rgb, f32, f32, f32) {
    match kind {
        Kind::Marigold => (hx(0xF7D7AE), 9.0, 8.5, 2.2),
        Kind::Flytrap => (hx(0x86BE5E), 8.5, 7.5, 2.2),
        Kind::Mushroom => (hx(0xEFE2C8), 8.0, 7.5, 2.3),
        Kind::Sundew => (hx(0xB0C474), 8.5, 8.0, 2.2),
    }
}

/// Paints a scientist in `pose` with its feet centred on (0, 0); `s` = 1 HD, 0.5 normal.
fn scientist(l: &Light, kind: Kind, pose: Pose, s: f32) -> Drawn {
    let mut sp = Spr::new();
    let (base, rx0, ry0, p) = body_of(kind);
    let (rx, ry) = (rx0 * s, ry0 * s);
    let hd = s >= 1.0;
    let sit = pose == Pose::Nap;
    let bottom = if sit {
        0.0
    } else if hd {
        -2.0
    } else {
        -1.0
    };
    let cy = bottom - ry;
    let cx = 0.0;
    let g1 = l.tone(hx(0x3f7a22), 0.5, None);
    let g2 = l.tone(hx(0x8cc85a), 1.0, None);
    // behind the body: the marigold's petal ruff
    if kind == Kind::Marigold {
        let (pd, pl) = (l.tone(hx(0xC85E36), 0.55, Some(0.6)), l.tone(hx(0xF09A5E), 1.0, Some(0.6)));
        let n = if hd { 7 } else { 5 };
        for i in 0..n {
            let a = -195.0 + i as f32 * (210.0 / (n - 1) as f32);
            let r0 = ry * 0.45;
            let (sa, ca) = a.to_radians().sin_cos();
            petal(&mut sp, (cx + ca * r0, cy - ry * 0.15 + sa * r0), a, 8.0 * s + 0.5, 6.5 * s + 0.5, pd, pl, true);
        }
    }
    // behind the body: the sundew's crown of red tentacles (their dew is added after the outline)
    let mut dew: Vec<(f32, f32)> = vec![];
    let mut crown = cy - ry;
    if kind == Kind::Sundew {
        let (st1, st2) = (l.tone(hx(0xA83838), 0.6, None), l.tone(hx(0xE06050), 1.0, None));
        let n = if hd { 9 } else { 5 };
        for i in 0..n {
            let (sa, ca) = (-190.0 + i as f32 * (200.0 / (n - 1) as f32)).to_radians().sin_cos();
            let r0 = ry * 0.75;
            let ln = if i % 2 == 1 { 6.5 } else { 5.0 } * s + 1.0;
            let (sx, sy) = (cx + ca * r0, cy - 0.5 * s + sa * r0);
            let steps = (ln * 2.0) as i32;
            for j in 0..steps {
                let u = j as f32 / steps as f32;
                sp.p(sx + ca * ln * u, sy + sa * ln * u, if u > 0.5 { st2 } else { st1 });
            }
            let tip = (sx + ca * ln, sy + sa * ln);
            crown = crown.min(tip.1);
            dew.push(tip);
        }
    }
    // arms
    let arms: (f32, f32) = match pose {
        Pose::WorkHold => (140.0, 40.0),
        Pose::WorkLift => (140.0, -80.0),
        Pose::HandUp => (140.0, -95.0),
        Pose::Juggle => (220.0, -40.0),
        Pose::Throw => (215.0, 20.0),
        Pose::Cube => (100.0, 80.0),
        Pose::Nap => (130.0, 50.0),
        Pose::Yawn => (235.0, -55.0),
        Pose::Write => (150.0, -15.0),
        Pose::Doze => (130.0, 50.0),
    };
    let arm_base = if kind == Kind::Mushroom { hx(0xEFE2C8) } else { base };
    let [_, amd, alt, _] = l.ramp4(arm_base);
    let (mut hand, mut lhand) = ((0, 0), (0, 0));
    for (side, a) in [(-1.0f32, arms.0), (1.0, arms.1)] {
        let (sa, ca) = a.to_radians().sin_cos();
        let (sx0, sy0) = (cx + side * (rx - 1.5 * s), cy + 2.5 * s);
        let n = if hd { 5 } else { 3 };
        for kk in 0..n {
            let step = if hd { 0.85 } else { 0.85 * 1.6 * s };
            let (ax, ay) = (sx0 + ca * kk as f32 * step, sy0 + sa * kk as f32 * step);
            if hd {
                for (ox, oy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    sp.p(ax + ox - 0.5, ay + oy - 0.5, if oy == 1.0 { amd } else { alt });
                }
            } else {
                sp.p(ax, ay, alt);
            }
            if kk == n - 1 {
                let tip = (ax.round() as i32, ay.round() as i32);
                if side > 0.0 {
                    hand = tip;
                } else {
                    lhand = tip;
                }
            }
        }
    }
    // the body
    let rib_c = l.tone(mix(base, hx(0x2e5a22), 0.45), 0.45, None);
    blob(&mut sp, l, (cx, cy, rx, ry), base, p, &[], rib_c);
    // feet (none while sitting)
    if !sit {
        let fc = l.tone(mix(base, hx(0x2e2a24), 0.55), 0.4, None);
        let fcl = l.tone(mix(base, hx(0x2e2a24), 0.4), 0.8, None);
        if hd {
            for fx in [-5.0, 3.0] {
                for dx in 0..3 {
                    sp.p(cx + fx + dx as f32, -1.0, fcl);
                    sp.p(cx + fx + dx as f32, 0.0, fc);
                }
            }
        } else {
            for fx in [-2.0, 1.0] {
                sp.p(cx + fx, 0.0, fc);
                sp.p(cx + fx + 1.0, 0.0, fc);
            }
        }
    }
    // what grows on top
    let top = cy - ry;
    let head = match kind {
        Kind::Marigold => {
            sp.p(cx, top - 1.0, g1);
            petal(&mut sp, (cx, top), -60.0, 4.0 * s + 1.0, 3.0 * s + 1.0, g1, g2, false);
            top - 4.0 * s - 1.0
        }
        Kind::Flytrap => {
            // the trap: two lobes open upward, pink inside, teeth on each rim
            let (pk1, pk2) = (l.tone(hx(0xC8505A), 0.6, None), l.tone(hx(0xF08A8A), 1.0, None));
            let (hcx, hcy) = (cx, top - s);
            let r = 7.5 * s + 0.5;
            for side in [-1.0f32, 1.0] {
                let (uy, ux) = (-90.0 + side * 38.0f32).to_radians().sin_cos();
                for yy in (hcy - r).floor() as i32 - 1..hcy.ceil() as i32 + 2 {
                    for xx in (hcx - r).floor() as i32 - 1..(hcx + r).ceil() as i32 + 2 {
                        let (dx, dy) = (xx as f32 + 0.5 - hcx, yy as f32 + 0.5 - hcy);
                        let along = dx * ux + dy * uy;
                        let across = -dx * uy + dy * ux;
                        if along < 0.0 || along > r || across.abs() > r * 0.5 * (std::f32::consts::PI * (along / r).min(1.0)).sin().powf(0.6) + 0.3 {
                            continue;
                        }
                        let inner = across * side < 0.0;
                        let c = if inner {
                            if along < r * 0.75 { pk2 } else { pk1 }
                        } else if side < 0.0 {
                            g2
                        } else {
                            g1
                        };
                        sp.p(xx as f32, yy as f32, c);
                    }
                }
                let teeth = if hd { 4 } else { 2 };
                for i in 0..teeth {
                    let t = (i as f32 + 0.7) / (teeth as f32 + 0.2);
                    let a = (-90.0 + side * 38.0f32).to_radians();
                    let off = r * 0.42 * (std::f32::consts::PI * t).sin().powf(0.6) + 1.2;
                    let (bx, by) = (hcx + a.cos() * r * t + (a + side * 1.57).cos() * off, hcy + a.sin() * r * t + (a + side * 1.57).sin() * off);
                    sp.p(bx, by, l.tone(hx(0xE8F4C8), 1.0, None));
                }
            }
            hcy - r * 0.85
        }
        Kind::Mushroom => {
            let cap = hx(0x6A62D0);
            let (cr, ch) = (rx * 1.55, ry * 1.0);
            let (ccx, ccy) = (cx, cy - ry * 0.25);
            let (lx, ly, lz) = LDIR;
            for yy in (ccy - ch).floor() as i32 - 1..ccy.ceil() as i32 + 1 {
                for xx in (ccx - cr).floor() as i32 - 1..(ccx + cr).ceil() as i32 + 2 {
                    let (dx, dy) = ((xx as f32 + 0.5 - ccx) / cr, (yy as f32 + 0.5 - ccy) / ch);
                    if dx * dx + dy * dy > 1.0 || dy > 0.0 {
                        continue;
                    }
                    let nz = (1.0 - dx * dx - dy * dy).max(0.0).sqrt();
                    let diff = dx * lx + dy * ly + nz * lz;
                    let mut c = l.tone(
                        cap,
                        if diff < 0.18 {
                            0.28
                        } else if diff < 0.6 {
                            0.62
                        } else {
                            1.0
                        },
                        Some(0.6),
                    );
                    if yy >= ccy.floor() as i32 - if hd { 1 } else { 0 } {
                        c = l.tone(hx(0xC8B49A), 0.45, None); // the gills under the rim
                    }
                    sp.p(xx as f32, yy as f32, c);
                }
            }
            let stars: &[(f32, f32)] = if hd { &[(-6.0, -5.0), (3.0, -7.0), (8.0, -3.0), (-10.0, -2.0)] } else { &[(-2.0, -2.0), (2.0, -3.0)] };
            for &(ox, oy) in stars {
                let (sx, sy) = (ccx + ox, ccy + oy);
                sp.over(sx, sy, hx(0xF4F0FF));
                if hd {
                    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                        sp.over(sx + dx, sy + dy, mix(hx(0xF4F0FF), cap, 0.45));
                    }
                }
            }
            ccy - ch
        }
        Kind::Sundew => crown - 1.0,
    };
    outline(&mut sp);
    // the face, with glasses
    let mut ey = if hd { (cy - 4.0 * s).round() } else { (cy - 1.0).round() };
    if kind == Kind::Mushroom {
        ey += (1.5 * s).round();
    }
    face(&mut sp, cx, ey, matches!(pose, Pose::Nap | Pose::Yawn | Pose::Doze), hd);
    // the sundew's dew: a glistening drop on each tentacle's tip (after the outline)
    for &(tx, ty) in &dew {
        if hd {
            for (ox, oy, c) in
                [(0.0, 0.0, hx(0xF0A0A8)), (1.0, 0.0, hx(0xD86070)), (0.0, 1.0, hx(0xD86070)), (1.0, 1.0, hx(0xB84050)), (0.0, -1.0, hx(0xFFF4F4))]
            {
                sp.over((tx + ox - 0.5).round(), (ty + oy - 0.5).round(), c);
            }
        } else {
            sp.over(tx.round(), ty.round(), hx(0xF8B8C0));
        }
    }
    Drawn { spr: sp, head: head.floor() as i32 - 1, hand, lhand, skin: (alt, amd) }
}

fn face(sp: &mut Spr, cx: f32, ey: f32, asleep: bool, hd: bool) {
    face_m(sp, cx, ey, asleep, hd, 0)
}

/// The face with a mouth: 0 a smile, 1 an open "o", 2 flat.
fn face_m(sp: &mut Spr, cx: f32, ey: f32, asleep: bool, hd: bool, mouth: u8) {
    face_mt(sp, cx, ey, asleep, hd, mouth, 0)
}

/// The face, turned (`turn` -1 or 1: a three-quarter view): the far eye a px nearer the near one,
/// the far blush gone.
fn face_mt(sp: &mut Spr, cx: f32, ey: f32, asleep: bool, hd: bool, mouth: u8, turn: i8) {
    let catch = mix(WHITE, hx(0x6a8ab0), 0.2);
    let ey_i = ey as i32;
    if !hd {
        let (el, er) = (if turn > 0 { -1.0 } else { -2.0 }, if turn < 0 { 0.0 } else { 1.0 });
        for ox in [el, er] {
            if asleep {
                sp.over(cx + ox, ey + 1.0, EYE);
            } else {
                sp.over(cx + ox, ey, EYE);
                sp.over(cx + ox, ey + 1.0, EYE);
            }
        }
        let mut bx = el + 1.0;
        while bx < er {
            sp.over(cx + bx, ey, FRAME);
            bx += 1.0;
        }
        for ox in [el - 1.0, er + 1.0] {
            sp.over(cx + ox, ey, mix(WHITE, FRAME, 0.3));
        }
        sp.over(cx - 0.5, ey + 3.0, EYE);
        if mouth == 1 {
            sp.over(cx - 0.5, ey + 4.0, hx(0x6a2a2a));
        }
        return;
    }
    let (lx0, rx0) = ((cx - 6.0).round() as i32 + (turn > 0) as i32, (cx + 2.0).round() as i32 - (turn < 0) as i32);
    for x0 in [lx0, rx0] {
        if asleep {
            sp.pat(x0, ey_i + 2, &["E..E", ".EE."], &[('E', EYE)], true);
        } else {
            sp.pat(x0, ey_i, &[".EE.", "EwEE", "EwEE", "EEcE", ".EE."], &[('E', EYE), ('w', catch), ('c', mix(catch, EYE, 0.45))], true);
        }
    }
    let mo = cx.round() as i32 - 2;
    match mouth {
        1 => sp.pat(mo + 1, ey_i + 6, &[".EE.", "EmmE", ".EE."], &[('E', EYE), ('m', hx(0x8a3a3a))], true),
        2 => sp.pat(mo + 1, ey_i + 7, &["EEEE"], &[('E', EYE)], true),
        _ => sp.pat(mo + 1, ey_i + 6, &["E..E", ".EE."], &[('E', EYE)], true),
    }
    let bl = mix(hx(0xF09AB0), hx(0xffe2b0), 0.1);
    for (bx, far) in [((cx - 9.0).round() as i32, turn > 0), ((cx + 6.0).round() as i32, turn < 0)] {
        if far {
            continue;
        }
        for ox in 0..3 {
            if let Some(c) = sp.at(bx + ox, ey_i + 5) {
                sp.over((bx + ox) as f32, (ey_i + 5) as f32, mix(c, bl, 0.55));
            }
        }
    }
    // round gold wire glasses: a frame a little bigger than each eye, a bridge, temples
    let ring: [(i32, i32); 16] =
        [(0, -1), (1, -1), (2, -1), (3, -1), (-1, 0), (4, 0), (-1, 1), (4, 1), (-1, 2), (4, 2), (-1, 3), (4, 3), (0, 4), (1, 4), (2, 4), (3, 4)];
    for x0 in [lx0, rx0] {
        for &(ox, oy) in &ring {
            sp.over((x0 + ox) as f32, (ey_i + oy) as f32, if oy <= 1 { FRAME } else { FRAME_DK });
        }
        sp.over((x0 + 3) as f32, ey, mix(WHITE, FRAME, 0.15));
    }
    for bx in lx0 + 4..rx0 {
        sp.over(bx as f32, ey, FRAME);
    }
    sp.over((lx0 - 2) as f32, ey + 1.0, FRAME_DK);
    sp.over((rx0 + 5) as f32, ey + 1.0, FRAME_DK);
}

// ------------------------------------------------------------------ props

fn tube_v(cv: &mut Canvas, k: i32, x: i32, (y0, y1): (i32, i32)) {
    for y in y0.min(y1)..=y0.max(y1) {
        cv.set(x - 1, y, mix(GLASS_LIT, INK, 0.35));
        if k == 2 {
            cv.set(x, y, GLASS_IN);
            cv.set(x + 1, y, mix(GLASS_DARK, INK, 0.2));
        } else {
            cv.set(x, y, mix(GLASS_DARK, INK, 0.3));
        }
    }
}

fn tube_h(cv: &mut Canvas, k: i32, (x0, x1): (i32, i32), y: i32) {
    for x in x0.min(x1)..=x0.max(x1) {
        cv.set(x, y - 1, mix(GLASS_LIT, INK, 0.35));
        if k == 2 {
            cv.set(x, y, GLASS_IN);
            cv.set(x, y + 1, mix(GLASS_DARK, INK, 0.2));
        } else {
            cv.set(x, y, mix(GLASS_DARK, INK, 0.3));
        }
    }
}

/// A graduated cylinder standing on `y_bot`: glass lit from the left, gold to `f`, ticks, a lip,
/// a band in `trim`. Returns the gold's surface row.
fn cylinder(cv: &mut Canvas, k: i32, (x0, y_bot, w, h): (i32, i32, i32, i32), f: f32, bright: bool, trim: Option<Rgb>, fade: f32) -> i32 {
    let mut sp = Spr::new();
    let g = |c: Rgb| if bright { mix(c, WHITE, 0.12) } else { c };
    let top = y_bot - h;
    let level = y_bot as f32 - 1.0 - f.clamp(0.0, 1.0) * (h - 2 * k) as f32;
    for y in top..y_bot {
        for x in x0..x0 + w {
            let c = if x == x0 {
                g(GLASS_LIT)
            } else if x == x0 + w - 1 {
                g(GLASS_DARK)
            } else {
                let amt = (y as f32 - level).clamp(0.0, 1.0);
                let u = (x - x0) as f32 / (w - 1) as f32;
                let gold = if u < 0.25 {
                    GOLD[3]
                } else if u < 0.55 {
                    GOLD[2]
                } else if u < 0.85 {
                    GOLD[1]
                } else {
                    GOLD[0]
                };
                let gold = if y == level.floor() as i32 + 1 { mix(gold, GOLD[3], 0.5) } else { gold };
                mix(g(GLASS_IN), gold, amt)
            };
            sp.p(x as f32, y as f32, c);
        }
    }
    for x in x0 - 1..x0 + w + 1 {
        sp.p(x as f32, (top - 1) as f32, if x < x0 + w - 1 { g(GLASS_LIT) } else { g(GLASS_MID) });
    }
    for x in x0 - k..x0 + w + k {
        sp.p(x as f32, y_bot as f32, g(GLASS_MID));
        if k == 2 {
            sp.p(x as f32, (y_bot + 1) as f32, g(GLASS_DARK));
        }
    }
    outline(&mut sp);
    let mut y = y_bot - 3 * k;
    while y > top + 2 * k {
        sp.over((x0 + w - 2) as f32, y as f32, mix(g(GLASS_LIT), WHITE, 0.3));
        y -= 3 * k;
    }
    sp.over((x0 + 1) as f32, (top + 2 * k) as f32, mix(WHITE, GLASS_LIT, 0.3));
    if let Some(tc) = trim {
        for x in x0 + 1..x0 + w - 1 {
            sp.over(x as f32, (top + 2 * k + 2) as f32, tc);
        }
    }
    sp.blit_at(cv, 0, 0, None, fade);
    level.floor() as i32
}

/// The day's flask: a round bulb on a brass ring, a long neck; gold to `f` by height.
fn big_flask(cv: &mut Canvas, k: i32, (cx, y_bot, r, neck_w, neck_h): (f32, i32, f32, f32, f32), f: f32, fade: f32) -> (i32, i32) {
    let mut sp = Spr::new();
    let cy = y_bot as f32 - r;
    let top = (cy - r - neck_h).floor() as i32;
    let span = (y_bot - 1 - (top + 2)) as f32;
    let level = (y_bot - 1) as f32 - f.clamp(0.0, 1.0) * span;
    for y in top..=y_bot {
        for x in (cx - r - 2.0).floor() as i32..(cx + r + 3.0).ceil() as i32 {
            let (fx, fy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let d = fx.hypot(fy);
            let inb = d < r - 1.0;
            let wl = d >= r - 1.0 && d < r + 0.05 && !(fx.abs() < neck_w / 2.0 && (y as f32) < cy);
            let inn = fx.abs() < neck_w / 2.0 - 1.0 && (y as f32) < cy - r + 3.0;
            let nwall = (fx.abs() - (neck_w / 2.0 - 0.5)).abs() < 0.5 && (y as f32) < cy - r + 3.0;
            if wl || (nwall && !inb) {
                let dd = if nwall && !wl { if fx < 0.0 { 1.0 } else { -1.0 } } else { -((fx / r) * -0.6 + (fy / r) * -0.8) };
                sp.p(
                    x as f32,
                    y as f32,
                    if dd > 0.35 {
                        GLASS_LIT
                    } else if dd > -0.3 {
                        GLASS_MID
                    } else {
                        GLASS_DARK
                    },
                );
            } else if inb || inn {
                let mut c = GLASS_IN;
                let amt = (y as f32 - level).clamp(0.0, 1.0);
                if amt > 0.0 {
                    let hw = if inb { ((r - 1.0).powi(2) - fy * fy).max(1.0).sqrt() } else { neck_w / 2.0 };
                    let u = fx / hw;
                    let gc = if u < -0.72 {
                        GOLD[3]
                    } else if u < -0.1 {
                        GOLD[2]
                    } else if u < 0.6 {
                        GOLD[1]
                    } else {
                        GOLD[0]
                    };
                    let gc = if y == level.floor() as i32 + 1 { mix(gc, GOLD[3], 0.5) } else { gc };
                    c = mix(c, gc, amt);
                }
                sp.p(x as f32, y as f32, c);
            }
        }
    }
    for x in (cx - neck_w / 2.0 - k as f32).floor() as i32..=(cx + neck_w / 2.0 + k as f32).ceil() as i32 {
        sp.p(x as f32, (top - 1) as f32, GLASS_LIT);
    }
    for x in (cx - r * 0.7).floor() as i32..=(cx + r * 0.7).ceil() as i32 {
        for j in 0..=k {
            sp.p(x as f32, (y_bot - k + j) as f32, if j == 0 { BRASS[2] } else { BRASS[1] });
        }
    }
    outline(&mut sp);
    let (gx, gy) = (cx - r * 0.55, cy - r * 0.45);
    for (ox, oy, a) in [(0.0, 0.0, 0.9), (0.0, 1.0, 0.5), (1.0, -1.0, 0.5), (0.0, 2.0, 0.3)] {
        sp.over(gx + ox * k as f32, gy + oy * k as f32, mix(WHITE, GLASS_LIT, 1.0 - a));
    }
    sp.blit_at(cv, 0, 0, None, fade);
    (top, level.floor() as i32)
}

fn mini_flask(cv: &mut Canvas, k: i32, (x, y): (f32, f32), c: Rgb) {
    let mut sp = Spr::new();
    sp.p(x, y - 2.0 * k as f32, GLASS_LIT);
    for oy in -k..=k {
        for ox in -k..=k {
            if ox * ox + oy * oy <= k * k + i32::from(k == 1) {
                sp.p(x + ox as f32, y + oy as f32, if oy >= 0 { c } else { GLASS_IN });
            }
        }
    }
    outline(&mut sp);
    sp.blit_at(cv, 0, 0, None, 1.0);
}

/// A tiny "z" (3×3 in HD, 2×2 normal), `a` its opacity.
fn zee(cv: &mut Canvas, k: i32, (x, y): (f32, f32), a: f32) {
    let c = hx(0xdfe6ff);
    let pts: &[(f32, f32)] = if k == 2 {
        &[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (1.0, 1.0), (0.0, 2.0), (1.0, 2.0), (2.0, 2.0)]
    } else {
        &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
    };
    for &(ox, oy) in pts {
        cv.pa(x + ox, y + oy, c, a);
    }
}

fn paper_plane(cv: &mut Canvas, k: i32, (x, y): (f32, f32), d: f32) {
    let pts: &[(f32, f32)] = if k == 2 {
        &[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0), (4.0, 1.0), (1.0, 1.0), (2.0, 1.0), (3.0, 1.0), (2.0, 2.0), (3.0, 2.0)]
    } else {
        &[(0.0, 0.0), (1.0, 0.0), (2.0, 1.0), (1.0, 1.0)]
    };
    for &(ox, oy) in pts {
        cv.p(x + ox * d, y + oy, if oy < 2.0 { WHITE } else { hx(0xc8d0d8) });
    }
}

/// A card held up: amber with a `!` (waiting on you) or mint (your turn).
fn card(cv: &mut Canvas, k: i32, (x, y): (i32, i32), c: Rgb) {
    let mut sp = Spr::new();
    let (w, h) = (3 * k + 1, 4 * k);
    for yy in y..y + h {
        for xx in x..x + w {
            sp.p(xx as f32, yy as f32, if xx == x { mix(c, WHITE, 0.3) } else { c });
        }
    }
    outline(&mut sp);
    let mx = x + w / 2;
    for yy in y + 1..y + h - k {
        sp.over(mx as f32, yy as f32, hx(0x2a1c0c));
    }
    sp.over(mx as f32, (y + h - 1) as f32, hx(0x2a1c0c));
    sp.blit_at(cv, 0, 0, None, 1.0);
}

// ------------------------------------------------------------------ the band

/// The lab's cached parts: character poses and the room behind them.
#[derive(Default)]
pub struct LabCache {
    poses: HashMap<(Kind, Pose, i32), Drawn>,
    room_key: Vec<i64>,
    room: Vec<Rgb>,
    /// the main's glass windows (scene px)
    wins: Vec<(i32, i32)>,
    /// the droplets into the flask: drops so far (summed frame by frame, so a change in the number
    /// of working benches changes their pace, not their place), and the clock at the last frame
    drip: f64,
    drip_t: f64,
}

impl std::fmt::Debug for LabCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LabCache {{ poses: {} }}", self.poses.len())
    }
}

impl LabCache {
    fn pose(&mut self, kind: Kind, pose: Pose, k: i32) -> &Drawn {
        self.poses.entry((kind, pose, k)).or_insert_with(|| scientist(&light(), kind, pose, k as f32 / 2.0))
    }
}

/// Station geometry (scene px): its left edge, the floor, the bench top, the stool's x.
struct Geo {
    x0: i32,
    fy: i32,
    ttop: i32,
    sx: i32,
    vx: i32,
    vw: i32,
    vh: i32,
    /// the vial's bottom: on the bench top, or in the lectern's brass holder
    vbot: i32,
    pipe_y: i32,
}

fn geo(cv: &Canvas, k: i32, rows: i32, x0_cells: i32, kind: Kind) -> Geo {
    let fy = cv.h - if rows >= 12 { 6 * k } else { 5 * k };
    let x0 = x0_cells * 2 * k;
    let ttop = fy - 9 * k;
    let vw = 3 * k + i32::from(k == 2);
    if kind == Kind::Sundew {
        // the lectern's ink well, a little shorter, in its holder past the tray
        let (vx, vbot) = lectern::vial_at(k, x0, fy);
        let vh = if rows >= 12 { 11 * k } else { 8 * k };
        return Geo { x0, fy, ttop, sx: x0 + 3 * k, vx, vw, vh, vbot, pipe_y: 4 * k };
    }
    let vh = if rows >= 12 { 13 * k } else { 9 * k };
    Geo { x0, fy, ttop, sx: x0 + 3 * k, vx: x0 + 15 * k, vw, vh, vbot: ttop, pipe_y: 4 * k }
}

/// Draws the band into `cv` (already sized to the band: cells × 2k by rows × 4k).
pub fn draw(cv: &mut Canvas, lab: &LabIn, cache: &mut LabCache) {
    let k = lab.k;
    let rows = cv.h / (4 * k);
    let shelf = lab.week.is_some();
    let st0 = stations_x(shelf) as i32;
    let fy = cv.h - if rows >= 12 { 6 * k } else { 5 * k };
    let pipe_y = 4 * k;
    // ---- the room (cached): wall, floor, pipe, shelf plank, benches, stools, lamps
    let mut key: Vec<i64> = vec![cv.w as i64, cv.h as i64, k as i64, shelf as i64, (lab.bg[0] + lab.bg[1] * 7.0 + lab.bg[2] * 49.0) as i64];
    key.extend(
        lab.stations
            .iter()
            .map(|s| matches!(s.act, Act::Work) as i64 * 2 + matches!(s.act, Act::Empty) as i64 + (s.kind == Kind::Sundew) as i64 * 4 + gauged(s) as i64 * 8),
    );
    let r = if rows >= 12 { 13.0 } else { 9.5 } * k as f32;
    let neck_h = if rows >= 12 { 8.0 } else { 5.0 } * k as f32;
    let fcx = 12 * 2 * k;
    let ftop = (fy as f32 - 2.0 * r - neck_h).floor() as i32;
    if cache.room_key != key || cache.room.len() != cv.px.len() {
        room::tank_hall(cv, k, fy, rows);
        // the lamps first (their light falls on the wall), then the main over their cords
        let geos: Vec<Geo> = lab.stations.iter().enumerate().map(|(i, s)| geo(cv, k, rows, st0 + i as i32 * STATION_COLS as i32, s.kind)).collect();
        for (g, s) in geos.iter().zip(lab.stations) {
            room::work_lamp(cv, k, g.x0 + 8 * k, pipe_y + 2 * k, s.act == Act::Work, fy);
        }
        cache.wins = room::main_pipe(cv, k, (22 * k, cv.w - 2 * k), pipe_y);
        room::downpipe(cv, k, fcx, pipe_y, ftop);
        if shelf {
            let sx0 = FLASK_COLS as i32 * 2 * k + 2 * k;
            for x in sx0..sx0 + 36 * k {
                cv.set(x, 18 * k, WOOD[3]);
                for j in 1..=k {
                    cv.set(x, 18 * k + j, WOOD[1]);
                }
            }
        }
        for (g, s) in geos.iter().zip(lab.stations) {
            if s.kind == Kind::Sundew {
                lectern::lectern(cv, k, g.x0, fy);
            } else {
                room::workbench(cv, k, (g.x0 + 12 * k, g.x0 + 30 * k), g.ttop, fy, s.act == Act::Work);
            }
            room::work_stool(cv, k, g.sx, fy);
            // the vial's side arm, its riser up to the main, the brass saddle where they meet
            let (ax, ay) = (g.vx + g.vw + 2 * k, g.vbot - g.vh + 2 * k);
            tube_h(cv, k, (g.vx + g.vw, ax), ay);
            room::riser(cv, k, ax, (ay, pipe_y + 2 * k));
            room::clamps(cv, k, ax, (ay, pipe_y + 2 * k));
            room::junction(cv, k, ax, pipe_y);
            if s.kind == Kind::Sundew || gauged(s) {
                continue;
            }
            // a beaker of something green on the bench (its place taken by the context gauge when
            // the session has one)
            let bx = g.x0 + 26 * k;
            for j in 0..4 * k {
                for ox in -k - 1..=k + 1 {
                    let edge = ox == -k - 1 || ox == k + 1;
                    let c = if edge {
                        if ox < 0 { GLASS_LIT } else { GLASS_DARK }
                    } else if j > 2 * k {
                        GLASS_IN
                    } else {
                        hx(0x7ad46a)
                    };
                    cv.set(bx + ox, g.ttop - 1 - j, c);
                }
            }
        }
        cache.room_key = key;
        cache.room = cv.px.clone();
    } else {
        cv.px.copy_from_slice(&cache.room);
    }
    let t = lab.t;
    let t_prev = std::mem::replace(&mut cache.drip_t, t);
    // ---- the day's flask, fed by the main: gold in its windows downstream of the working benches,
    // and a stream into the neck while anything flows
    let (_, level) = big_flask(cv, k, (fcx as f32, fy, r, 6.0 * k as f32, neck_h), lab.flask, lab.fade);
    let far = (0..lab.stations.len())
        .filter(|&i| lab.stations[i].act == Act::Work)
        .map(|i| {
            let g = geo(cv, k, rows, st0 + i as i32 * STATION_COLS as i32, lab.stations[i].kind);
            g.vx + g.vw + 2 * k
        })
        .max();
    if let Some(far) = far {
        room::main_flow(cv, k, pipe_y, &cache.wins, far, t);
        let working = lab.stations.iter().filter(|s| s.act == Act::Work).count();
        let period = room::drip_period(working);
        cache.drip += (t - t_prev).clamp(0.0, 0.5) / period;
        let cyf = fy as f32 - r;
        let hw = if (level as f32) < cyf - r + 3.0 {
            3 * k - 1 // in the neck
        } else {
            ((r - 1.0).powi(2) - (level as f32 + 0.5 - cyf).powi(2)).max(1.0).sqrt() as i32 - 1
        };
        room::drops(cv, k, (fcx, ftop, level, hw), cache.drip, period);
    }
    // ---- the week, little vials on the shelf
    if let Some(w) = lab.week {
        let sx0 = FLASK_COLS as i32 * 2 * k + 2 * k;
        for (i, &f) in w.fills.iter().enumerate() {
            let trim = (w.best == Some(i)).then_some(hx(0xF09AB0));
            // last week's days (past today's slot) a step back
            let fade = if i > w.today { lab.fade * 0.55 } else { lab.fade };
            cylinder(cv, k, (sx0 + 2 * k + i as i32 * 5 * k, 18 * k, 3 * k, 8 * k), f, i == w.today, trim, fade);
        }
        nameplate(cv, k, sx0, &w);
    }
    // ---- the stations
    let mut smoke: Vec<((f32, f32), f32, f64)> = vec![];
    for (i, s) in lab.stations.iter().enumerate() {
        let g = geo(cv, k, rows, st0 + i as i32 * STATION_COLS as i32, s.kind);
        let working = s.act == Act::Work;
        let lvl = cylinder(cv, k, (g.vx, g.vbot, g.vw, g.vh), s.fill, working, (s.act != Act::Empty).then_some(s.accent), lab.fade);
        let ph = t + s.phase as f64 * 10.0;
        if working {
            // gold packets climbing the tube, faster with the rate (about 4..14 px a second in HD)
            let ax = g.vx + g.vw + 2 * k;
            let (y0, y1) = (g.vbot - g.vh + 2 * k, g.pipe_y + 2 * k);
            let len = (y0 - y1).max(1) as f64;
            for j in 0..3 {
                let u = ((s.flow * k as f64 / len) + s.phase as f64 + j as f64 / 3.0).fract();
                let yy = (y0 as f64 - u * len).round() as i32;
                for d in 0..=k {
                    cv.set(ax, yy + d, if d == 0 { GOLD[3] } else { GOLD[2] });
                    if k == 2 {
                        cv.set(ax - 1, yy + d, GOLD[1]);
                        cv.set(ax + 1, yy + d, GOLD[1]);
                    }
                }
            }
            room::clamps(cv, k, ax, (y0, y1));
            // bubbles in the beaker
            if s.kind != Kind::Sundew && !gauged(s) {
                let bx = g.x0 + 26 * k;
                let bu = (ph * 0.8).fract();
                cv.set(bx, g.ttop - 1 - (bu * 3.0 * k as f64) as i32, hx(0xbff0a8));
            }
        }
        let seat = g.fy - 7 * k;
        let fade = lab.fade;
        // the context gauge, its plate, and (drawn last) its smoke
        let valve = gauged(s).then(|| {
            let f = s.ctx.unwrap_or(0.0);
            let kf = k as f32;
            if s.kind == Kind::Sundew {
                // over the lectern, plumbed into the main, its plate beside it
                // halfway between the main and the lectern's desk, on a pipe down from the main
                let r = if rows >= 12 { 4.0 } else { 3.0 } * kf;
                let (cx, cy) = ((g.x0 + 16 * k) as f32, ((pipe_y + 2 * k) + (g.fy - 12 * k)) as f32 / 2.0);
                let px = (cx - r * 0.4) as i32;
                for y in pipe_y + 2 * k..(cy - r) as i32 + 1 {
                    for dx in 0..k {
                        cv.set(px + dx, y, if dx == 0 { BRASS[2] } else { BRASS[1] });
                    }
                }
                let v = gauge::gauge(cv, k, (cx, cy, r), f, None, ph, fade);
                gauge::plate(cv, k, (cx as i32 + r as i32 + 5 * k, cy as i32 - 3 * k), s.compactions, fade);
                (v, f)
            } else {
                let (cx, cy, r) = ((g.x0 + 24 * k) as f32, (g.ttop - 5 * k) as f32, 4.0 * kf);
                let v = gauge::gauge(cv, k, (cx, cy, r), f, Some(g.ttop), ph, fade);
                gauge::plate(cv, k, (cx as i32, g.ttop + 1 + i32::from(k == 2)), s.compactions, fade);
                (v, f)
            }
        });
        if let Some((v, f)) = valve {
            smoke.push((v, f, ph));
        }
        if s.kind == Kind::Sundew && s.act != Act::Empty {
            lectern::sheet(cv, k, (g.x0, g.fy), working, ph, fade);
            if !working {
                lectern::parked_quill(cv, k, (g.vx + 2 * k, g.vbot - g.vh - k), fade);
            }
        }
        // moving between spots (stool, floor): a hop of HOP seconds, arms up, instead of a jump
        let spot = |a: Act| -> Option<(i32, i32)> {
            match a {
                Act::Work | Act::Wait => Some((g.sx, seat)),
                Act::Juggle | Act::Plane | Act::Cube => Some((g.sx + k, g.fy)),
                Act::Nap if s.kind == Kind::Sundew => Some((g.sx, seat)),
                Act::Nap => Some((g.sx + k, g.fy)),
                Act::Empty => None,
            }
        };
        let moved = matches!((spot(s.from), spot(s.act)), (Some(a), Some(b)) if a != b);
        // settling into a nap: (after the hop) a stretch and a yawn, standing, then it sits
        if s.act == Act::Nap && !matches!(s.from, Act::Nap | Act::Empty) {
            let start = if moved { HOP } else { 0.0 };
            if (start..start + YAWN).contains(&s.since)
                && let Some((x, y)) = spot(Act::Nap)
            {
                cache.pose(s.kind, Pose::Yawn, k).spr.blit_at(cv, x, y, None, fade);
                continue;
            }
        }
        if s.since < HOP
            && moved
            && let (Some(a), Some(b)) = (spot(s.from), spot(s.act))
        {
            let u = ease((s.since / HOP).clamp(0.0, 1.0));
            let x = a.0 as f32 + (b.0 - a.0) as f32 * u;
            let y = a.1 as f32 + (b.1 - a.1) as f32 * u - (u * std::f32::consts::PI).sin() * 4.0 * k as f32;
            cache.pose(s.kind, Pose::Juggle, k).spr.blit_at(cv, x.round() as i32, y.round() as i32, None, fade);
            continue;
        }
        match s.act {
            Act::Empty => {}
            Act::Work if s.kind == Kind::Sundew => {
                // writing at the lectern: the nib scratching on the page
                let d = cache.pose(s.kind, Pose::Write, k);
                let hand = d.hand;
                d.spr.blit_at(cv, g.sx, seat, None, fade);
                let bob = ((ph * 9.0).sin() * 0.5) as f32 * k as f32;
                lectern::quill(cv, k, (g.sx + hand.0, seat + hand.1), bob.round(), fade);
            }
            Act::Work => pour_loop(cv, k, &g, s, lvl, ph, fade, cache),
            Act::Wait => {
                let d = cache.pose(s.kind, Pose::HandUp, k);
                let head = d.head;
                d.spr.blit_at(cv, g.sx, seat, None, fade);
                let bob = if (ph / 0.6).floor() as i64 % 2 == 0 { 0 } else { -1 };
                let rx = body_of(s.kind).1 * k as f32 / 2.0;
                card(cv, k, (g.sx + rx as i32 - k, seat + head - 2 * k + bob), AMBER);
            }
            Act::Juggle => {
                // juggling between its hands: each flask is tossed from one hand high over its head
                // and caught by the other, then tossed back lower (1.6 s a loop, a third apart)
                let x = g.sx + k;
                let bob = i32::from((ph / 0.35).floor() as i64 % 2 == 0);
                let d = cache.pose(s.kind, Pose::Juggle, k);
                let (lh, rh, head) = (d.lhand, d.hand, d.head);
                d.spr.blit_at(cv, x, g.fy - bob, None, fade);
                let (lx, ly) = ((x + lh.0) as f64, (g.fy - bob + lh.1 - k) as f64);
                let (rx, ry) = ((x + rh.0) as f64, (g.fy - bob + rh.1 - k) as f64);
                // both arcs clear the head: a high toss one way, a lower one back
                let clear = (ly.min(ry) - (g.fy - bob + head) as f64).max(0.0);
                let (high, low) = (clear + 6.0 * k as f64, clear + 2.0 * k as f64);
                for (j, c) in [hx(0xe06a8a), hx(0x7ad46a), hx(0x6aa0e8)].into_iter().enumerate() {
                    let u = (ph / 1.6 + j as f64 / 3.0).rem_euclid(1.0);
                    let (fx, fy) = if u < 0.6 {
                        // up from the right hand, high over the head, down into the left
                        let v = u / 0.6;
                        (rx + (lx - rx) * v, ry + (ly - ry) * v - (v * std::f64::consts::PI).sin() * high)
                    } else {
                        // back over, lower, left to right
                        let v = (u - 0.6) / 0.4;
                        (lx + (rx - lx) * v, ly + (ry - ly) * v - (v * std::f64::consts::PI).sin() * low)
                    };
                    mini_flask(cv, k, (fx.round() as f32, fy.round() as f32), c);
                }
            }
            Act::Plane => {
                // on the floor in front of its stool: the plane held in its raised hand, thrown
                // from there round a loop out to the left and back, caught by the same hand
                let x = g.sx + k;
                let u = (ph / 3.2).rem_euclid(1.0);
                let flying = (0.08..0.86).contains(&u);
                let pose = if flying { Pose::Juggle } else { Pose::Throw };
                let d = cache.pose(s.kind, pose, k);
                let lh = d.lhand;
                d.spr.blit_at(cv, x, g.fy, None, fade);
                // the hand that holds it: the throwing hand, and the same (left) hand to catch
                // held by its tail in the fingers, nose out
                let (hx0, hy0) = ((x + lh.0) as f64 - 1.0, (g.fy + lh.1) as f64 - 1.0);
                let (px, py, dir) = if flying {
                    let v = (u - 0.08) / 0.78;
                    let px = hx0 - (v * std::f64::consts::PI).sin() * 15.0 * k as f64;
                    let py = hy0 - (v * std::f64::consts::PI).sin() * 4.0 * k as f64 - (v * std::f64::consts::TAU).sin() * 2.0 * k as f64;
                    (px, py, if v < 0.5 { -1.0 } else { 1.0 })
                } else {
                    (hx0, hy0, -1.0)
                };
                paper_plane(cv, k, (px.round() as f32, py.round() as f32), dir);
            }
            Act::Cube => cube::play(cv, k, (g.sx + k, g.fy), s.kind, ph, fade, cache),
            Act::Nap if s.kind == Kind::Sundew => {
                // dozing on its stool under an open book, z's rising
                let breath = i32::from((ph / 1.2).floor() as i64 % 2 == 0);
                let d = cache.pose(s.kind, Pose::Doze, k);
                let head = d.head;
                d.spr.blit_at(cv, g.sx, seat - breath, None, fade);
                // the book rests on the dew-tipped crown's middle, a little below its top
                let crown = seat - breath + head + 2 * k;
                lectern::book_tent(cv, k, (g.sx, crown), fade);
                for j in 0..2 {
                    let u = ((ph * 0.4) + j as f64 * 0.5).fract() as f32;
                    zee(cv, k, ((g.sx + 5 * k) as f32 + u * 3.0 * k as f32, (crown - 4 * k) as f32 - u * 6.0 * k as f32), (1.0 - u) * 0.9);
                }
            }
            Act::Nap => {
                let x = g.sx + k;
                let breath = i32::from((ph / 1.2).floor() as i64 % 2 == 0);
                let d = cache.pose(s.kind, Pose::Nap, k);
                let head = d.head - breath;
                d.spr.blit_at(cv, x, g.fy - breath, None, fade);
                for j in 0..2 {
                    let u = ((ph * 0.4) + j as f64 * 0.5).fract() as f32;
                    zee(cv, k, ((x + 4 * k) as f32 + u * 3.0 * k as f32, (g.fy + head) as f32 - u * 6.0 * k as f32), (1.0 - u) * 0.9);
                }
            }
        }
    }
    // ---- smoke from the gauges nearing full, over everything
    for (v, f, ph) in smoke {
        gauge::clouds(cv, k, v, f, ph, lab.fade);
    }
}

/// A bench shows a context gauge when its session has one (a known window).
fn gauged(s: &Station) -> bool {
    s.act != Act::Empty && s.ctx.is_some()
}

/// Day letters for the slate: 3×5 (normal) and 5×5 (HD).
fn letter(ch: char, hd: bool) -> &'static [&'static str] {
    match (ch, hd) {
        ('M', false) => &["X.X", "XXX", "X.X", "X.X", "X.X"],
        ('T', false) => &["XXX", ".X.", ".X.", ".X.", ".X."],
        ('W', false) => &["X.X", "X.X", "X.X", "XXX", "X.X"],
        ('F', false) => &["XXX", "X..", "XX.", "X..", "X.."],
        ('S', false) => &[".XX", "X..", ".X.", "..X", "XX."],
        ('M', true) => &["X...X", "XX.XX", "X.X.X", "X...X", "X...X"],
        ('T', true) => &["XXXXX", "..X..", "..X..", "..X..", "..X.."],
        ('W', true) => &["X...X", "X...X", "X.X.X", "XX.XX", "X...X"],
        ('F', true) => &["XXXX.", "X....", "XXX..", "X....", "X...."],
        ('S', true) => &[".XXXX", "X....", ".XXX.", "....X", "XXXX."],
        _ => &[],
    }
}

/// A little chalk slate in a wooden frame under the week shelf: a day letter chalked under each
/// vial (every other one a touch fainter, as chalk goes), today's circled in honey chalk, a pink
/// chalk star over the best day's.
fn nameplate(cv: &mut Canvas, k: i32, sx0: i32, w: &Week) {
    let hd = k == 2;
    let slate = hx(0x1e2624);
    let chalk = hx(0xc8ccc4);
    let (x0, x1) = (sx0 + k, sx0 + 35 * k);
    let y0 = 18 * k + k + 2;
    let y1 = (y0 + 5 + 3 * k + 2).min(cv.h - 5 * k);
    let mut sp = Spr::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let frame = x == x0 || x == x1 - 1 || y == y0 || y == y1 - 1 || (hd && (x == x0 + 1 || x == x1 - 2 || y == y0 + 1 || y == y1 - 2));
            let c = if !frame {
                slate
            } else if y <= y0 + i32::from(hd) || x <= x0 + i32::from(hd) {
                WOOD[3]
            } else {
                WOOD[1]
            };
            sp.p(x as f32, y as f32, c);
        }
    }
    outline(&mut sp);
    sp.blit_at(cv, 0, 0, None, 1.0);
    let ty = y0 + (y1 - y0 - 5) / 2;
    let honey = mix(GOLD[2], slate, 0.2);
    for (i, &ch) in w.days.iter().enumerate() {
        let lx = sx0 + 2 * k + i as i32 * 5 * k + (3 * k) / 2 - 1 - i32::from(hd);
        let glyph = letter(ch, hd);
        let wd = glyph.first().map_or(0, |r| r.len() as i32);
        let c = if i > w.today {
            mix(chalk, slate, 0.5)
        } else if i % 2 == 1 {
            mix(chalk, slate, 0.15)
        } else {
            chalk
        };
        for (j, row) in glyph.iter().enumerate() {
            for (n, b) in row.bytes().enumerate() {
                if b == b'X' {
                    cv.set(lx + n as i32, ty + j as i32, c);
                }
            }
        }
        if i == w.today {
            // today, circled
            let (cx, cy) = (lx as f32 + wd as f32 / 2.0, ty as f32 + 2.5);
            let (rx, ry) = (wd as f32 / 2.0 + 1.6, 3.9);
            for a in 0..40 {
                let th = a as f32 / 40.0 * std::f32::consts::TAU;
                let (x, y) = ((cx + th.cos() * rx - 0.5).round() as i32, (cy + th.sin() * ry - 0.5).round() as i32);
                if (y0 + 1..y1 - 1).contains(&y) {
                    cv.set(x, y, honey);
                }
            }
        } else if w.best == Some(i) {
            // the best day: a little chalk star over its letter
            let (sx, sy) = (lx + wd / 2, ty - 2);
            let pts: &[(i32, i32)] = if hd { &[(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] } else { &[(0, 0)] };
            for &(dx, dy) in pts {
                if sy + dy > y0 {
                    cv.set(sx + dx, sy + dy, hx(0xF09AB0));
                }
            }
        }
    }
}

/// Seconds a hop between spots takes, and the yawn before a nap.
const HOP: f32 = 0.7;
const YAWN: f32 = 0.9;

fn ease(u: f32) -> f32 {
    u * u * (3.0 - 2.0 * u)
}

/// How far out from the hand the held flask's centre sits (× k, plus a pixel), clear of the face.
const FLASK_OUT: i32 = 2;

/// The little flask of gold a working scientist holds out at its side: clear glass over the gold,
/// outlined so it reads against any species; upright, or tipped with its neck pointing down to
/// the right. Returns its mouth.
fn held_flask(cv: &mut Canvas, k: i32, (hx_, hy): (i32, i32), tipped: bool, fade: f32) -> (i32, i32) {
    let mut sp = Spr::new();
    let (bx, by) = (hx_ + FLASK_OUT * k + 1, hy - k);
    let r = 2.0 * k as f32 + 0.2;
    let ri = r.ceil() as i32;
    for yy in by - ri..=by + ri {
        for xx in bx - ri..=bx + ri {
            let (dx, dy) = (xx as f32 + 0.5 - (bx as f32 + 0.5), yy as f32 + 0.5 - (by as f32 + 0.5));
            let d = dx.hypot(dy);
            if d > r {
                continue;
            }
            // gold in the lower part (the right part, tipped); glass above with a lit rim
            let gold = if tipped { dx + dy * 0.4 > -0.3 } else { dy > -0.6 };
            let c = if gold {
                if dx < -0.4 * r {
                    GOLD[3]
                } else if dx < 0.4 * r {
                    GOLD[2]
                } else {
                    GOLD[1]
                }
            } else if d > r - 1.2 && dx + dy < 0.0 {
                GLASS_LIT
            } else {
                GLASS_IN
            };
            sp.p(xx as f32, yy as f32, c);
        }
    }
    let n = k + 1;
    let mouth = if tipped {
        // the neck tips down to the right
        for i in 1..=n {
            let (x, y) = (bx + ri - 1 + i, by - ri / 2 + i);
            sp.p(x as f32, y as f32, GLASS_LIT);
            if k == 2 {
                sp.p(x as f32, (y - 1) as f32, GLASS_MID);
            }
        }
        (bx + ri - 1 + n, by - ri / 2 + n + 1)
    } else {
        for i in 1..=n {
            sp.p(bx as f32, (by - ri + 1 - i) as f32, GLASS_LIT);
            if k == 2 {
                sp.p((bx + 1) as f32, (by - ri + 1 - i) as f32, GLASS_MID);
            }
        }
        (bx, by - ri - n)
    };
    outline(&mut sp);
    sp.over((bx - ri / 2) as f32, (by - ri / 2) as f32, mix(WHITE, GLASS_LIT, 0.2));
    sp.blit_at(cv, 0, 0, None, fade);
    mouth
}

/// A working scientist's pour, a loop of 2.6 s: it holds a flask of gold low, lifts it over the
/// glass funnel at its vial's side, tips it (two drops fall into the funnel, run through the inlet
/// and ripple the vial's gold), and lowers it again.
#[allow(clippy::too_many_arguments)]
fn pour_loop(cv: &mut Canvas, k: i32, g: &Geo, s: &Station, lvl: i32, ph: f64, fade: f32, cache: &mut LabCache) {
    let seat = g.fy - 7 * k;
    let u = ph.rem_euclid(2.6);
    let lifted = (0.7..1.95).contains(&u);
    let tipped = (1.0..1.8).contains(&u);
    // the funnel sits under the tipped flask's mouth (the same place in every pose)
    let lift = cache.pose(s.kind, Pose::WorkLift, k).hand;
    let ri = (2.0 * k as f32 + 0.2).ceil() as i32;
    let (mx, my) = (g.sx + lift.0 + FLASK_OUT * k + 1 + ri - 1 + k + 1, seat + lift.1 - k - ri / 2 + k + 2);
    let (fx, fty) = (mx, my + 2 * k);
    let iy = (fty + 3 * k).min(g.ttop - 2 * k);
    // the funnel: a glass cone narrowing to its stem, the stem down to the inlet, the inlet into the vial
    for row in 0..2 * k {
        let hw = 2 * k - row;
        for dx in -hw..=hw {
            let c = if dx == -hw {
                GLASS_LIT
            } else if dx == hw {
                GLASS_DARK
            } else if row == 0 {
                mix(GLASS_LIT, WHITE, 0.2)
            } else {
                GLASS_IN
            };
            cv.set(fx + dx, fty + row, c);
        }
    }
    for y in fty + 2 * k..=iy {
        cv.set(fx, y, GLASS_MID);
    }
    for x in fx..g.vx {
        cv.set(x, iy - 1, mix(GLASS_LIT, INK, 0.35));
        cv.set(x, iy, if k == 2 { GLASS_IN } else { GLASS_MID });
        if k == 2 {
            cv.set(x, iy + 1, mix(GLASS_DARK, INK, 0.2));
        }
    }
    // the scientist (a little hop as it lifts) and its flask
    let pose = if lifted { Pose::WorkLift } else { Pose::WorkHold };
    let hop = i32::from((0.7..0.85).contains(&u));
    let d = cache.pose(s.kind, pose, k);
    let hand = d.hand;
    d.spr.blit_at(cv, g.sx, seat - hop, None, fade);
    let mouth = held_flask(cv, k, (g.sx + hand.0, seat - hop + hand.1), tipped, fade);
    // two drops a pour: into the funnel, down its stem, along the inlet, a ripple in the vial
    for start in [1.05, 1.4] {
        let a = u - start;
        if !(0.0..0.9).contains(&a) {
            continue;
        }
        if a < 0.25 {
            let v = a / 0.25;
            let y = mouth.1 + ((fty - mouth.1) as f64 * v * v) as i32;
            cv.set(mouth.0, y, GOLD[3]);
            if k == 2 {
                cv.set(mouth.0, y + 1, GOLD[2]);
            }
        } else if a < 0.45 {
            let v = (a - 0.25) / 0.2;
            cv.set(fx, fty + 2 * k + ((iy - fty - 2 * k) as f64 * v) as i32, GOLD[2]);
            cv.set(fx, fty + 2 * k - 1, GOLD[1]);
        } else if a < 0.65 {
            let v = (a - 0.45) / 0.2;
            let x = fx + ((g.vx - fx) as f64 * v) as i32;
            cv.set(x, iy, GOLD[3]);
            if k == 2 {
                cv.set(x - 1, iy, GOLD[2]);
            }
        } else {
            // the vial's gold ripples where the drop came in
            let w = 1 + ((a - 0.65) / 0.25 * (g.vw - 2) as f64) as i32;
            for dx in 1..=w.min(g.vw - 2) {
                cv.set(g.vx + dx, lvl + 1, mix(GOLD[3], WHITE, 0.3));
            }
        }
    }
}

/// Whether anything in the band moves (frames are needed).
pub fn moves(stations: &[Station]) -> bool {
    stations.iter().any(|s| s.act != Act::Empty)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Vec<Station> {
        let mk = |kind, act, fill| Station { kind, accent: hx(0xD97757), act, fill, phase: 0.3, from: act, since: 99.0, flow: 0.0, ctx: None, compactions: 0 };
        let mut st = vec![
            mk(Kind::Marigold, Act::Work, 0.6),
            mk(Kind::Flytrap, Act::Wait, 0.3),
            mk(Kind::Mushroom, Act::Juggle, 0.2),
            mk(Kind::Marigold, Act::Nap, 0.1),
            mk(Kind::Flytrap, Act::Plane, 0.4),
            mk(Kind::Marigold, Act::Cube, 0.35),
            mk(Kind::Sundew, Act::Work, 0.5),
            mk(Kind::Sundew, Act::Nap, 0.3),
            mk(Kind::Mushroom, Act::Empty, 0.0),
        ];
        // context gauges: none, then fuller and more compacted along the row (I gold … V green)
        for (s, (c, n)) in st.iter_mut().zip([(0.3, 0), (0.5, 1), (0.7, 2), (0.9, 3), (0.97, 5), (0.92, 4), (0.4, 1), (0.6, 2)]) {
            s.ctx = Some(c);
            s.compactions = n;
        }
        st
    }

    #[test]
    fn the_lab_draws_at_both_densities_and_caches_its_room() {
        for k in [1, 2] {
            let st = demo();
            let cols = stations_x(true) as i32 + st.len() as i32 * STATION_COLS as i32;
            let mut cv = Canvas::new(cols * 2 * k, 12 * 4 * k);
            let mut cache = LabCache::default();
            let week = Week { fills: [0.2, 0.5, 0.3, 0.9, 0.4, 0.5, 0.6], best: Some(1), days: ['S', 'M', 'T', 'W', 'T', 'F', 'S'], today: 4 };
            let lab = LabIn { stations: &st, flask: 0.55, week: Some(week), t: 1.25, k, bg: hx(0x161a12), fade: 1.0 };
            draw(&mut cv, &lab, &mut cache);
            let first = cv.px.clone();
            // LAB_DUMP=dir: the frame as a PPM, to look at
            if let Ok(d) = std::env::var("LAB_DUMP") {
                let mut b = format!("P6 {} {} 255\n", cv.w, cv.h).into_bytes();
                b.extend(cv.px.iter().flat_map(|c| c.iter().map(|x| x.clamp(0.0, 255.0) as u8)));
                std::fs::write(std::path::Path::new(&d).join(format!("lab-k{k}.ppm")), b).unwrap();
            }
            // LAB_SEQ=dir: 32 frames, 1/8 s apart, to look at the motion
            if let Ok(d) = std::env::var("LAB_SEQ") {
                for f in 0..32 {
                    let lf = LabIn { t: 1.0 + f as f64 / 8.0, ..lab };
                    draw(&mut cv, &lf, &mut cache);
                    let mut b = format!("P6 {} {} 255\n", cv.w, cv.h).into_bytes();
                    b.extend(cv.px.iter().flat_map(|c| c.iter().map(|x| x.clamp(0.0, 255.0) as u8)));
                    std::fs::write(std::path::Path::new(&d).join(format!("k{k}-{f:02}.ppm")), b).unwrap();
                }
            }
            draw(&mut cv, &lab, &mut cache);
            assert_eq!(first, cv.px, "the same input draws the same frame (k {k})");
            assert!(cache.poses.len() >= 5, "a pose per act drawn, cached (k {k})");
            // gold somewhere (the flask), and the frame moves with time
            assert!(cv.px.iter().any(|c| c[0] > 200.0 && c[2] < 120.0));
            let lab2 = LabIn { t: 1.75, ..lab };
            draw(&mut cv, &lab2, &mut cache);
            assert_ne!(first, cv.px, "packets, drips and gags move (k {k})");
        }
    }

    #[test]
    fn a_finished_turn_hops_off_the_stool_rather_than_jumping() {
        // a session that just finished its turn: from its stool to the floor in front of it
        let frame = |since: f32, t: f64| {
            let st = vec![Station {
                kind: Kind::Marigold,
                accent: hx(0xD97757),
                act: Act::Plane,
                fill: 0.4,
                phase: 0.0,
                from: Act::Work,
                since,
                flow: 0.0,
                ctx: None,
                compactions: 0,
            }];
            let mut cv = Canvas::new((stations_x(false) + STATION_COLS) as i32 * 4, 12 * 8);
            let mut cache = LabCache::default();
            draw(&mut cv, &LabIn { stations: &st, flask: 0.5, week: None, t, k: 2, bg: hx(0x161a12), fade: 1.0 }, &mut cache);
            cv.px
        };
        // the scientist's pixels (cream body) by row: where it is
        // the scientist's glasses (their gold wire frames are its own colour): the row they're on
        let w = (stations_x(false) + STATION_COLS) as usize * 4;
        let top = |px: &[Rgb]| px.iter().position(|c| *c == FRAME).map(|i| i / w);
        let (start, mid, end) = (top(&frame(0.0, 1.0)), top(&frame(0.35, 1.0)), top(&frame(5.0, 1.0)));
        assert!(start.is_some() && mid.is_some() && end.is_some());
        assert!(mid < start && mid < end, "it rises in the middle of the hop: {start:?} {mid:?} {end:?}");
        assert!(end > start, "and lands lower, on the floor: {start:?} {end:?}");
        if let Ok(d) = std::env::var("LAB_HOP") {
            for f in 0..24 {
                let px = frame(f as f32 / 16.0, 1.0 + f as f64 / 16.0);
                let w = (stations_x(false) + STATION_COLS) as i32 * 4;
                let mut b = format!("P6 {} {} 255\n", w, 96).into_bytes();
                b.extend(px.iter().flat_map(|c| c.iter().map(|x| x.clamp(0.0, 255.0) as u8)));
                std::fs::write(std::path::Path::new(&d).join(format!("hop-{f:02}.ppm")), b).unwrap();
            }
        }
    }

    #[test]
    fn falling_asleep_after_work_hops_down_yawns_then_sits() {
        let frame = |since: f32| {
            let st = vec![Station {
                kind: Kind::Mushroom,
                accent: hx(0x6a7ae0),
                act: Act::Nap,
                fill: 0.4,
                phase: 0.0,
                from: Act::Work,
                since,
                flow: 0.0,
                ctx: None,
                compactions: 0,
            }];
            let mut cv = Canvas::new((stations_x(false) + STATION_COLS) as i32 * 4, 12 * 8);
            let mut cache = LabCache::default();
            draw(&mut cv, &LabIn { stations: &st, flask: 0.5, week: None, t: 1.0, k: 2, bg: hx(0x161a12), fade: 1.0 }, &mut cache);
            (cv.px, cache.poses.keys().map(|p| p.1).collect::<Vec<_>>())
        };
        assert!(frame(0.3).1.contains(&Pose::Juggle), "hopping down");
        assert!(frame(1.0).1.contains(&Pose::Yawn), "then a yawn, standing");
        assert!(frame(2.0).1.contains(&Pose::Nap), "then asleep");
    }

    #[test]
    fn a_cube_solver_draws_its_twists() {
        // a scientist with its cube: each twist changes the frame, the same time the same frame
        for k in [1, 2] {
            let st = vec![Station {
                kind: Kind::Marigold,
                accent: hx(0xD97757),
                act: Act::Cube,
                fill: 0.4,
                phase: 0.0,
                from: Act::Cube,
                since: 99.0,
                flow: 0.0,
                ctx: None,
                compactions: 0,
            }];
            let w = (stations_x(false) + STATION_COLS) as i32 * 2 * k;
            let mut cv = Canvas::new(w, 12 * 4 * k);
            let mut cache = LabCache::default();
            let mut frame = |t: f64| {
                draw(&mut cv, &LabIn { stations: &st, flask: 0.5, week: None, t, k, bg: hx(0x161a12), fade: 1.0 }, &mut cache);
                cv.px.clone()
            };
            assert_eq!(frame(2.05), frame(2.05));
            assert_ne!(frame(2.05), frame(2.4), "mid-turn (k {k})");
            assert_ne!(frame(2.05), frame(2.55), "a twist later (k {k})");
            // LAB_CUBE=dir: 10 s (a loop and a half), 1/8 s apart as the lab draws, to look at
            if let Ok(d) = std::env::var("LAB_CUBE") {
                for f in 0..80 {
                    let px = frame(f as f64 / 8.0);
                    let mut b = format!("P6 {} {} 255\n", w, 12 * 4 * k).into_bytes();
                    b.extend(px.iter().flat_map(|c| c.iter().map(|x| x.clamp(0.0, 255.0) as u8)));
                    std::fs::write(std::path::Path::new(&d).join(format!("cube-k{k}-{f:02}.ppm")), b).unwrap();
                }
            }
        }
    }

    #[test]
    fn agents_get_their_species() {
        assert_eq!(kind_of("claude"), Kind::Marigold);
        assert_eq!(kind_of("codex"), Kind::Flytrap);
        assert_eq!(kind_of("gemini"), Kind::Mushroom);
        assert_eq!(kind_of("chatgpt"), Kind::Sundew);
        assert_eq!(kind_of("other"), Kind::Marigold);
    }
}
