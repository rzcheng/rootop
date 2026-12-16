//! TEMPORARY concept renders (not for commit): the full-panel agent lab, four directions.
#![allow(dead_code, clippy::all, unused_variables, unused_mut)]
use super::super::super::canvas::Canvas;
use super::super::super::hd::px::{Rgb, Spr, WHITE, hx, mix};
use super::*;
use crate::ui::lab::{self, *};

const TXT: Rgb = hx(0xEFEDE2);
const SEC: Rgb = hx(0xB4B2A9);
const DIM_T: Rgb = hx(0x888780);
const FAINT: Rgb = hx(0x5F5E5A);
const HONEY_T: Rgb = hx(0xE8B04B);
const LEAF_T: Rgb = hx(0xC0DD97);
const MINT: Rgb = hx(0x5DCAA5);
const PAGE: Rgb = hx(0x151a12);
const PETAL: Rgb = hx(0xF09AB0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ac {
    None,
    Think,
    Read,
    Write,
    Run,
    Web,
    Deleg,
}

#[derive(Clone)]
struct Ses {
    id: &'static str,
    agent: &'static str,
    project: &'static str,
    model: &'static str,
    act: Act,
    ac: Ac,
    rate: f32,
    fill: f32,
    work: &'static str,
    ctx: Option<f32>,
    comp: u16,
    cost: &'static str,
    sub: u16,
    since: &'static str,
    phase: f32,
}
fn ses(
    id: &'static str,
    agent: &'static str,
    project: &'static str,
    model: &'static str,
    act: Act,
    ac: Ac,
    rate: f32,
    fill: f32,
    work: &'static str,
    ctx: f32,
    comp: u16,
    cost: &'static str,
    sub: u16,
    since: &'static str,
) -> Ses {
    let h = id.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    Ses {
        id,
        agent,
        project,
        model,
        act,
        ac,
        rate,
        fill,
        work,
        ctx: if ctx > 0.0 { Some(ctx) } else { None },
        comp,
        cost,
        sub,
        since,
        phase: (h % 1000) as f32 / 1000.0,
    }
}
fn busy() -> Vec<Ses> {
    vec![
        ses("a3f9c1", "claude", "demo-lab", "opus-5.5", Act::Work, Ac::Write, 16000.0, 0.95, "519k", 0.62, 1, "$5.44", 0, "now"),
        ses("d06a47", "claude", "demo-lab", "opus-5.5", Act::Work, Ac::Deleg, 11000.0, 0.78, "424k", 0.88, 2, "$3.90", 3, "now"),
        ses("9e2b55", "gemini", "demo-lab", "gemini-3-pro", Act::Nap, Ac::None, 0.0, 0.14, "61k", 0.22, 0, "$0.18", 0, "7m"),
        ses("01a211", "codex", "web-app", "gpt-6.1-sol", Act::Work, Ac::None, 6400.0, 0.50, "271k", 0.35, 0, "$0.95", 0, "now"),
        ses("7be204", "claude", "web-app", "sonnet-5.5", Act::Wait, Ac::None, 0.0, 0.40, "214k", 0.50, 1, "$1.02", 0, "2m"),
        ses("e2c063", "claude", "web-app", "sonnet-5.5", Act::Work, Ac::Web, 4800.0, 0.44, "238k", 0.55, 0, "$1.11", 0, "now"),
        ses("4c2e19", "gemini", "api-server", "gemini-3-pro", Act::Work, Ac::None, 2100.0, 0.22, "97k", 0.18, 0, "$0.31", 0, "now"),
        ses("5f80aa", "claude", "api-server", "opus-5.5", Act::Work, Ac::Think, 3300.0, 0.30, "160k", 0.78, 3, "$1.22", 0, "now"),
        ses("c41d07", "claude", "docs-site", "haiku-5.5", Act::Cube, Ac::None, 0.0, 0.28, "119k", 0.30, 0, "$0.22", 0, "2m"),
        ses("3d90ee", "claude", "demo-lab", "sonnet-5.5", Act::Work, Ac::Run, 7200.0, 0.35, "188k", 0.41, 0, "$0.84", 0, "now"),
        ses("6fb218", "codex", "api-server", "gpt-6.1-sol", Act::Work, Ac::None, 3800.0, 0.26, "142k", 0.27, 0, "$0.52", 0, "now"),
        ses("b7719e", "chatgpt", "docs-site", "gpt-6.1", Act::Work, Ac::None, 1200.0, 0.20, "84k", 0.12, 0, "$0.40", 0, "now"),
    ]
}
fn accent(a: &str) -> Rgb {
    match a {
        "codex" => hx(0x3a9a8a),
        "gemini" => hx(0x6a7ae0),
        "chatgpt" => hx(0xB4A2F0),
        _ => hx(0xD97757),
    }
}
fn ac_name(a: Ac) -> &'static str {
    match a {
        Ac::Think => "thinking",
        Ac::Read => "reading",
        Ac::Write => "writing",
        Ac::Run => "running",
        Ac::Web => "web",
        Ac::Deleg => "delegating",
        Ac::None => "working",
    }
}
fn rate_s(r: f32) -> String {
    if r >= 10000.0 { format!("{:.0}k/m", r / 1000.0) } else { format!("{:.1}k/m", r / 1000.0) }
}

struct Tx {
    x: i32,
    y: i32,
    s: String,
    c: Rgb,
    pill: f32,
    bold: bool,
}
struct Sc {
    cv: Canvas,
    k: i32,
    t: f64,
    night: bool,
    /** how far into the night, 0..1, smooth over dusk and dawn */
    nf: f32,
    /** how much of the sky is dusk or dawn, 0..1 */
    dusk: f32,
    /** the engine's flywheel, in turns */
    wheel: f64,
    /** what a key or a click has it act out */
    play: Acting,
    /** the Rootworks: the strain, eased (0..3); the last cooling beat (frame clock); calm (no drift, no puffs) */
    heat: f32,
    cool: f64,
    calm: bool,
    cache: LabCache,
    tx: Vec<Tx>,
    /** the Rootworks: what no word may cover (signs and plates: std px, x0 y0 x1 y1) */
    keep: Vec<[i32; 4]>,
    /** no glow goes out of this (scene px, x0 y0 x1 y1) */
    clip: [i32; 4],
    cols: i32,
    rows: i32,
    top: i32,
    mile: f32,
    crown_names: bool,
    strip: i32,
    low: bool,
    walk: Vec<(f32, f32)>,
    /** pictures of what moves in steps, kept from one step to the next (see `Sc::on_step`) */
    steps: Vec<Step>,
}

/// small deterministic hash 0..1
fn hsh(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E3779B1) ^ (b as u32).wrapping_mul(0x85EBCA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A2D39);
    h ^= h >> 15;
    (h % 100000) as f32 / 100000.0
}

impl Sc {
    /// cols x rows of page; the scene takes `sr` rows from row `top`.
    fn new(cols: i32, sr: i32, k: i32, night: bool, t: f64) -> Sc {
        Sc {
            cv: Canvas::new(cols * 2 * k, sr * 4 * k),
            k,
            t,
            night,
            nf: night as i32 as f32,
            dusk: 0.0,
            wheel: 0.0,
            play: Acting::default(),
            heat: 0.0,
            cool: f64::NEG_INFINITY,
            calm: false,
            cache: LabCache::default(),
            tx: vec![],
            keep: vec![],
            clip: [0, 0, i32::MAX, i32::MAX],
            cols,
            rows: sr,
            top: 1,
            mile: -1.0,
            crown_names: false,
            strip: 9,
            low: false,
            walk: vec![],
            steps: vec![],
        }
    }
    fn w(&self) -> i32 {
        self.cv.w / self.k
    }
    fn h(&self) -> i32 {
        self.cv.h / self.k
    }
    /// text at scene std px
    fn tp(&mut self, x: i32, y: i32, s: &str, c: Rgb, pill: f32) {
        self.tx.push(Tx { x: x.div_euclid(2), y: y.div_euclid(4) + self.top, s: s.into(), c, pill, bold: false });
    }
    fn tb(&mut self, x: i32, y: i32, s: &str, c: Rgb, pill: f32) {
        self.tx.push(Tx { x: x.div_euclid(2), y: y.div_euclid(4) + self.top, s: s.into(), c, pill, bold: true });
    }
    fn pt(&mut self, x: i32, y: i32, s: &str, c: Rgb) -> i32 {
        self.tx.push(Tx { x, y, s: s.into(), c, pill: 0.0, bold: false });
        x + s.chars().count() as i32
    }
    /// rect in std px
    fn r(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb) {
        let (k, w) = (self.k, self.cv.w);
        let (xa, xb) = ((x0 * k).clamp(0, w), (x1 * k).clamp(0, w));
        if xa >= xb {
            return;
        }
        for y in (y0 * k).max(0)..(y1 * k).min(self.cv.h) {
            self.cv.px[(y * w + xa) as usize..(y * w + xb) as usize].fill(c);
        }
    }
    /// rect in scene px
    fn q(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb) {
        for y in y0..y1 {
            for x in x0..x1 {
                self.cv.set(x, y, c);
            }
        }
    }
    fn ra(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb, a: f32) {
        let k = self.k;
        for y in y0 * k..y1 * k {
            for x in x0 * k..x1 * k {
                self.cv.blend(x, y, c, a);
            }
        }
    }
    /// ellipse fill, std px centre; f(nx, ny, d, scene x, y) -> colour
    fn ell(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, f: &dyn Fn(f32, f32, f32, i32, i32) -> Option<Rgb>) {
        let k = self.k as f32;
        let (cx, cy, rx, ry) = (cx * k, cy * k, rx * k, ry * k);
        for y in (cy - ry) as i32 - 1..=(cy + ry) as i32 + 1 {
            for x in (cx - rx) as i32 - 1..=(cx + rx) as i32 + 1 {
                let (nx, ny) = ((x as f32 + 0.5 - cx) / rx, (y as f32 + 0.5 - cy) / ry);
                let d = nx.hypot(ny);
                if d <= 1.0 {
                    if let Some(c) = f(nx, ny, d, x, y) {
                        self.cv.set(x, y, c);
                    }
                }
            }
        }
    }
    fn glow(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        let k = self.k as f32;
        let (cx, cy, r) = (cx * k, cy * k, r * k);
        let [x0, y0, x1, y1] = self.clip;
        for y in y0.max((cy - r) as i32)..y1.min((cy + r) as i32 + 1) {
            for x in x0.max((cx - r) as i32)..x1.min((cx + r) as i32 + 1) {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let d = (dx * dx + dy * dy).sqrt() / r;
                // stepped, like the lab's lamps
                let s = if d < 0.35 {
                    1.0
                } else if d < 0.65 {
                    0.55
                } else if d < 1.0 {
                    0.25
                } else {
                    0.0
                };
                if s > 0.0 {
                    self.cv.blend(x, y, c, a * s);
                }
            }
        }
    }
    /// plate wall inside a box (scene std px)
    fn plates(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, tones: [Rgb; 3], seam: Rgb, (pw, ph): (i32, i32), rivets: bool) {
        let k = self.k;
        let hh = (y1 - y0).max(1);
        for y in y0 * k..y1 * k {
            let u = (y - y0 * k) as f32 / (hh * k) as f32;
            let base = if u < 0.28 {
                tones[0]
            } else if u < 0.6 {
                tones[1]
            } else {
                tones[2]
            };
            let row = (y - y0 * k) / (ph * k);
            let off = if row % 2 == 1 { pw * k / 2 } else { 0 };
            for x in x0 * k..x1 * k {
                let (gx, gy) = ((x - x0 * k + off) % (pw * k), (y - y0 * k) % (ph * k));
                let c = if gx == 0 || gy == 0 {
                    seam
                } else if k == 2 && gy == 1 {
                    mix(base, WHITE, 0.04)
                } else {
                    base
                };
                self.cv.set(x, y, c);
            }
        }
        if rivets {
            let mut row = 0;
            let mut y = y0 + 2;
            while y < y0 + hh * 6 / 10 {
                let mut x = x0 + if row % 2 == 1 { pw / 2 } else { 0 };
                while x < x1 - 2 {
                    for xx in [x + 2, x + pw - 2] {
                        if xx < x1 - 1 && xx > x0 {
                            let b = self.cv.get(xx * k, y * k);
                            rivet(&mut self.cv, k, xx * k, y * k, b);
                        }
                    }
                    x += pw;
                }
                y += ph;
                row += 1;
            }
        }
    }
    /// timber planks (vertical) / tiles
    fn planks(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, t: [Rgb; 3], seam: Rgb, pw: i32) {
        let k = self.k;
        for y in y0 * k..y1 * k {
            for x in x0 * k..x1 * k {
                let p = (x - x0 * k) / (pw * k);
                let g = (x - x0 * k) % (pw * k);
                let u = (y - y0 * k) as f32 / ((y1 - y0) * k) as f32;
                let mut c = t[if u < 0.3 {
                    0
                } else if u < 0.62 {
                    1
                } else {
                    2
                }];
                c = mix(c, if hsh(p, 3) < 0.5 { WHITE } else { INK }, 0.04 * hsh(p, 9));
                if g == 0 {
                    c = seam
                }
                let kn = (hsh(p, 5) * 40.0) as i32 * k;
                if (y - y0 * k - kn) % (34 * k) == 0 && g > 0 {
                    c = seam
                }
                self.cv.set(x, y, c);
            }
        }
    }
    fn bricks(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, t: [Rgb; 3], seam: Rgb) {
        self.plates(x0, y0, x1, y1, t, seam, (9, 4), false)
    }
    /// floor slab with lit lip + hazard/grate
    fn slab(&mut self, x0: i32, y: i32, x1: i32, h: i32) {
        let k = self.k;
        for yy in y * k..(y + h) * k {
            let j = yy - y * k;
            for x in x0 * k..x1 * k {
                let c = if j == 0 {
                    GRATE[4]
                } else if j < k + 1 {
                    GRATE[2]
                } else if yy >= (y + h) * k - 1 {
                    OL
                } else {
                    GRATE[1]
                };
                self.cv.set(x, yy, c);
            }
        }
    }
    /// a vertical / horizontal gold pipe with glass windows; `dir`: flow (+1 right/down, -1 left/up), flow phase
    fn main_h(&mut self, x0: i32, x1: i32, y: i32) {
        let k = self.k;
        main_pipe(&mut self.cv, k, (x0 * k, x1 * k - k), y * k);
    }
    fn flow_h(&mut self, x0: i32, x1: i32, y: i32, from: i32, to: i32, dir: f64) {
        // gold slugs in the windows of a main_h(x0..x1), only between from..to
        let k = self.k;
        let mut wx = x0 + 9;
        let mut i = 0;
        while wx < x1 {
            let we = (wx + 15).min(x1 - 1);
            let span = (we - wx + 3) as f64;
            let u = (self.t * 6.0 * dir + i as f64 * 7.0).rem_euclid(span);
            let sx = ((wx as f64 - 3.0 + u) * k as f64) as i32;
            for x in sx..sx + 3 * k {
                let xs = x / k;
                if xs < wx || xs >= we || xs < from || xs >= to || x < wx * k {
                    continue;
                }
                if k == 2 {
                    self.cv.set(x, y * k + 1, GOLD[2]);
                    self.cv.set(x, y * k + 2, GOLD[1]);
                } else {
                    self.cv.set(x, y * k, GOLD[2]);
                }
            }
            wx += 24;
            i += 1;
        }
    }
    fn main_v(&mut self, x: i32, y0: i32, y1: i32, flow: f64) {
        let k = self.k;
        for yy in y0 * k..y1 * k {
            let loc = (yy - y0 * k) % (24 * k);
            let glass = loc >= 9 * k;
            let fl = loc < k || (8 * k..9 * k).contains(&loc);
            for i in -1..=2 * k {
                let inside = (0..2 * k).contains(&i);
                if fl {
                    self.cv.set(x * k + i, yy, if inside { if i == 0 { BRASS[3] } else { BRASS[2] } } else { BRASS[1] });
                } else if inside {
                    let c = if glass {
                        if i == 0 {
                            mix(GLASS_LIT, INK, 0.15)
                        } else if i == 2 * k - 1 {
                            GLASS_DARK
                        } else {
                            GLASS_IN
                        }
                    } else if i == 0 {
                        COPPER[3]
                    } else if i < k {
                        COPPER[2]
                    } else {
                        COPPER[1]
                    };
                    self.cv.set(x * k + i, yy, c);
                } else {
                    shade(&mut self.cv, x * k + i, yy, INK, 0.6);
                }
            }
            if glass && flow != 0.0 {
                let u = ((yy as f64 / k as f64) - self.t * 6.0 * flow).rem_euclid(9.0);
                if u < 3.0 {
                    for i in (if k == 2 { 1..3 } else { 0..1 }) {
                        self.cv.set(x * k + i, yy, if u < 1.0 { GOLD[3] } else { GOLD[2] });
                    }
                }
            }
        }
    }
    /// a thin glass tube between two points (axis aligned), gold beads moving a->b
    fn tube(&mut self, a: (i32, i32), b: (i32, i32), beads: bool, sp: f64) {
        let k = self.k;
        if a.1 == b.1 {
            tube_h(&mut self.cv, k, (a.0 * k, b.0 * k), a.1 * k);
        } else {
            tube_v(&mut self.cv, k, a.0 * k, (a.1 * k, b.1 * k));
        }
        if beads {
            let len = ((b.0 - a.0).abs() + (b.1 - a.1).abs()) as f64;
            let n = (len / 8.0).ceil() as i32;
            for j in 0..n.max(1) {
                let u = ((self.t * sp / len) + j as f64 / n as f64).fract();
                let x = (a.0 as f64 + (b.0 - a.0) as f64 * u) * k as f64;
                let y = (a.1 as f64 + (b.1 - a.1) as f64 * u) * k as f64;
                for d in 0..=k {
                    let (xx, yy) = if a.1 == b.1 { (x as i32 + d, y as i32) } else { (x as i32, y as i32 + d) };
                    self.cv.set(xx, yy, if d == 0 { GOLD[3] } else { GOLD[2] });
                    if k == 2 {
                        if a.1 == b.1 {
                            self.cv.set(xx, yy + 1, GOLD[1]);
                        } else {
                            self.cv.set(xx + 1, yy, GOLD[1]);
                        }
                    }
                }
            }
        }
    }
    fn lamp(&mut self, x: i32, y: i32, on: bool, fy: i32) {
        let k = self.k;
        work_lamp(&mut self.cv, k, x * k, y * k, on, fy * k);
    }

    /// One bench with its scientist (the built station), left edge x0, floor fy, its riser up to `pipe` (std px).
    fn station(&mut self, x0: i32, fy: i32, pipe: i32, s: Option<&Ses>, o: Opt) {
        let k = self.k;
        let kind = s.map_or(Kind::Marigold, |s| kind_of(s.agent));
        let act = s.map_or(Act::Empty, |s| s.act);
        let working = act == Act::Work;
        let sundew = kind == Kind::Sundew;
        let (x0k, fyk, pk) = (x0 * k, fy * k, pipe * k);
        let g = {
            let ttop = fyk - 9 * k;
            let vw = 3 * k + i32::from(k == 2);
            if sundew {
                let (vx, vbot) = lectern::vial_at(k, x0k, fyk);
                Geo { x0: x0k, fy: fyk, ttop, sx: x0k + 3 * k, vx, vw, vh: 11 * k, vbot, pipe_y: pk }
            } else {
                Geo { x0: x0k, fy: fyk, ttop, sx: x0k + 3 * k, vx: x0k + 15 * k, vw, vh: o.vh * k, vbot: ttop, pipe_y: pk }
            }
        };
        if o.lamp {
            self.lamp(x0 + 8, pipe + 2, working || act == Act::Wait, fy);
        }
        let cv = &mut self.cv;
        if sundew {
            lectern::lectern(cv, k, g.x0, g.fy);
        } else {
            workbench(cv, k, (g.x0 + 12 * k, g.x0 + 30 * k), g.ttop, g.fy, working);
        }
        work_stool(cv, k, g.sx, g.fy);
        let (ax, ay) = (g.vx + g.vw + 2 * k, g.vbot - g.vh + 2 * k);
        tube_h(cv, k, (g.vx + g.vw, ax), ay);
        if o.riser {
            riser(cv, k, ax, (ay, pk + 2 * k));
            clamps(cv, k, ax, (ay, pk + 2 * k));
            if o.junction {
                junction(cv, k, ax, pk);
            }
        }
        let Some(s) = s else {
            cylinder(cv, k, (g.vx, g.vbot, g.vw, g.vh), 0.0, false, None, 1.0);
            return;
        };
        let lvl = cylinder(cv, k, (g.vx, g.vbot, g.vw, g.vh), s.fill, working, Some(accent(s.agent)), 1.0);
        let ph = self.t + s.phase as f64 * 10.0;
        if working && o.riser {
            let (y0, y1) = (ay, pk + 2 * k);
            let len = (y0 - y1).max(1) as f64;
            let n = ((len / k as f64) / 9.0).ceil().max(2.0);
            for j in 0..n as i32 {
                let u = (self.t * packet_speed(s.rate) * k as f64 / len + s.phase as f64 + j as f64 / n).fract();
                let yy = (y0 as f64 - u * len).round() as i32;
                for d in 0..=k {
                    cv.set(ax, yy + d, if d == 0 { GOLD[3] } else { GOLD[2] });
                    if k == 2 {
                        cv.set(ax + 1, yy + d, GOLD[1]);
                    }
                }
            }
            clamps(cv, k, ax, (y0, y1));
        }
        let seat = g.fy - 7 * k;
        let mut smoke = None;
        if let Some(f) = s.ctx {
            if sundew {
                let r = 4.0 * k as f32;
                let (cx, cy) = ((g.x0 + 16 * k) as f32, (g.fy - 25 * k) as f32);
                let v = lab::gauge::gauge(cv, k, (cx, cy, r), f, None, ph, 1.0);
                smoke = Some((v, f));
            } else {
                let (cx, cy, r) = ((g.x0 + 24 * k) as f32, (g.ttop - 5 * k) as f32, 4.0 * k as f32);
                let v = lab::gauge::gauge(cv, k, (cx, cy, r), f, Some(g.ttop), ph, 1.0);
                lab::gauge::plate(cv, k, (cx as i32, g.ttop + 1 + i32::from(k == 2)), s.comp, 1.0);
                smoke = Some((v, f));
            }
        }
        if sundew {
            lectern::sheet(cv, k, (g.x0, g.fy), working, ph, 1.0);
            if !working {
                lectern::parked_quill(cv, k, (g.vx + 2 * k, g.vbot - g.vh - k), 1.0);
            }
        }
        match act {
            Act::Empty => {}
            Act::Work if sundew => {
                let d = self.cache.pose(kind, Pose::Write, k);
                let hand = d.hand;
                d.spr.blit_at(cv, g.sx, seat, None, 1.0);
                lectern::quill(cv, k, (g.sx + hand.0, seat + hand.1), 0.0, 1.0);
            }
            Act::Work => {
                let st = Station {
                    kind,
                    accent: accent(s.agent),
                    act,
                    fill: s.fill,
                    phase: s.phase,
                    from: act,
                    since: 99.0,
                    flow: 0.0,
                    ctx: s.ctx,
                    compactions: s.comp,
                };
                pour_loop(cv, k, &g, &st, lvl, ph, 1.0, &mut self.cache);
            }
            Act::Wait => {
                let d = self.cache.pose(kind, Pose::HandUp, k);
                let head = d.head;
                d.spr.blit_at(cv, g.sx, seat, None, 1.0);
                let rx = body_of(kind).1 * k as f32 / 2.0;
                card(cv, k, (g.sx + rx as i32 - k, seat + head - 2 * k), AMBER);
            }
            Act::Cube => lab::cube::play(cv, k, (g.sx + k, g.fy), kind, ph, 1.0, &mut self.cache),
            Act::Juggle => {
                let x = g.sx + k;
                let d = self.cache.pose(kind, Pose::Juggle, k);
                let (lh, rh, head) = (d.lhand, d.hand, d.head);
                d.spr.blit_at(cv, x, g.fy, None, 1.0);
                for (j, c) in [hx(0xe06a8a), hx(0x7ad46a), hx(0x6aa0e8)].into_iter().enumerate() {
                    let u = (ph / 1.6 + j as f64 / 3.0).rem_euclid(1.0);
                    let (lx, rx) = ((x + lh.0) as f64, (x + rh.0) as f64);
                    let fx = rx + (lx - rx) * u;
                    let fyy = (g.fy + lh.1) as f64 - (u * std::f64::consts::PI).sin() * 12.0 * k as f64;
                    mini_flask(cv, k, (fx.round() as f32, fyy.round() as f32), c);
                }
            }
            Act::Plane => {
                let x = g.sx + k;
                let d = self.cache.pose(kind, Pose::Throw, k);
                let lh = d.lhand;
                d.spr.blit_at(cv, x, g.fy, None, 1.0);
                paper_plane(cv, k, ((x + lh.0 - 8 * k) as f32, (g.fy + lh.1 - 6 * k) as f32), -1.0);
            }
            Act::Nap if sundew => {
                let d = self.cache.pose(kind, Pose::Doze, k);
                let head = d.head;
                d.spr.blit_at(cv, g.sx, seat, None, 1.0);
                lectern::book_tent(cv, k, (g.sx, seat + head + 2 * k), 1.0);
            }
            Act::Nap => {
                let x = g.sx + k;
                let d = self.cache.pose(kind, Pose::Nap, k);
                let head = d.head;
                d.spr.blit_at(cv, x, g.fy, None, 1.0);
                for j in 0..2 {
                    let u = ((ph * 0.4) + j as f64 * 0.5).fract() as f32;
                    zee(cv, k, ((x + 4 * k) as f32 + u * 3.0 * k as f32, (g.fy + head) as f32 - u * 6.0 * k as f32), (1.0 - u) * 0.9);
                }
            }
        }
        if let Some((v, f)) = smoke {
            lab::gauge::clouds(cv, k, v, f, ph, 1.0);
        }
    }
    /// a bare scientist (feet at x, y std)
    fn who(&mut self, kind: Kind, pose: Pose, x: i32, y: i32) {
        let k = self.k;
        self.cache.pose(kind, pose, k).spr.blit_at(&mut self.cv, x * k, y * k, None, 1.0);
    }
    /// a seedling intern (a subagent): a small round sprout in its lead's colour, two leaves, feet at (x, y).
    fn intern(&mut self, x: i32, y: i32, lead: Kind, up: bool) {
        let k = self.k;
        let l = light();
        let (base, ..) = body_of(lead);
        let mut sp = Spr::new();
        let s = k as f32 / 2.0;
        let (rx, ry) = (4.6 * s + 0.4, 4.4 * s + 0.4);
        let leaf = (l.tone(hx(0x3f7a22), 0.6, None), l.tone(hx(0x8cc85a), 1.0, None));
        let top = -2.0 * ry;
        for j in 0..(2 * k) {
            sp.p(0.0, top - j as f32, leaf.0);
        }
        for sd in [-1.0f32, 1.0] {
            for j in 0..4 * k {
                for i in 0..4 * k {
                    let (u, v) = ((i as f32 + 0.5) / (2.0 * k as f32) - 1.0, (j as f32 + 0.5) / (1.1 * k as f32) - 1.0);
                    if u * u + v * v < 1.0 {
                        sp.p(
                            (sd * (1.7 * k as f32 + u * 1.8 * k as f32)).round(),
                            (top - 2.0 * k as f32 + v * 1.1 * k as f32 - u.abs() * 0.0).round(),
                            if v < -0.1 { leaf.1 } else { leaf.0 },
                        );
                    }
                }
            }
        }
        blob(&mut sp, &l, (0.0, -ry, rx, ry), mix(base, hx(0xa8d080), 0.35), 2.2, &[], base);
        outline(&mut sp);
        let ey = (-ry * 1.15).round();
        if k == 2 {
            for ox in [-2.0, 1.0] {
                sp.over(ox, ey, EYE);
                sp.over(ox, ey + 1.0, EYE);
            }
            sp.over(-1.0, ey + 3.0, EYE);
            sp.over(0.0, ey + 3.0, EYE);
        } else {
            for ox in [-1.0, 1.0] {
                sp.over(ox, ey, EYE);
            }
        }
        let dy = if up { -k } else { 0 };
        sp.blit_at(&mut self.cv, x * k, y * k + dy, None, 1.0);
    }
    /// a brass bell hung at (x, y): ringing = amber, swung, with sound arcs
    fn bell(&mut self, x: i32, y: i32, ring: bool) {
        let k = self.k;
        let kf = k as f32;
        if ring {
            self.glow(x as f32, y as f32 + 5.0, 12.0, AMBER, 0.28);
        }
        let mut sp = Spr::new();
        let sw = if ring { 1.2 * kf } else { 0.0 };
        for j in 0..2 * k {
            sp.p((x * k) as f32, (y * k + j) as f32, BRASS[1]);
        }
        let h = 7 * k;
        for j in 0..h {
            let u = j as f32 / h as f32;
            let hw = kf * (1.2 + 2.6 * u.powf(1.6)) + if j >= h - k { kf * 0.8 } else { 0.0 };
            let cx = (x * k) as f32 + sw * u;
            let mut xx = -hw.round();
            while xx <= hw.round() {
                let v = xx / hw;
                let m = if ring { [hx(0x9a5a10), AMBER, hx(0xffd070)] } else { [BRASS[1], BRASS[2], BRASS[3]] };
                sp.p(
                    cx + xx,
                    (y * k + 2 * k + j) as f32,
                    if v < -0.35 {
                        m[2]
                    } else if v < 0.4 {
                        m[1]
                    } else {
                        m[0]
                    },
                );
                xx += 1.0;
            }
        }
        for j in 0..k {
            for i in 0..k {
                sp.p((x * k) as f32 + sw * 1.4 + i as f32, (y * k + 2 * k + h + j) as f32, BRASS[0]);
            }
        }
        outline(&mut sp);
        sp.blit_at(&mut self.cv, 0, 0, None, 1.0);
        if ring {
            for s in [-1, 1] {
                for j in 0..3 * k {
                    let a = (j as f32 / (3 * k) as f32 - 0.5) * 1.6;
                    let xx = x * k + s * ((7.0 * kf * a.cos()) as i32);
                    self.cv.set(xx, (y + 6) * k + (a.sin() * 6.0 * kf) as i32, AMBER);
                }
            }
        }
    }
    /// sky: the HD rig's gradient in flat steps, stars and moon / sun and clouds
    fn sky(&mut self, y1: i32, sun: (i32, i32)) {
        let k = self.k;
        let m = if self.night { super::super::super::hd::rig::night() } else { super::super::super::hd::rig::day() };
        let steps = 12;
        for y in 0..y1 * k {
            let u = y as f32 / (y1 * k) as f32;
            let s = ((u * steps as f32).floor() / (steps - 1) as f32).min(1.0) * 3.0;
            let i = (s as usize).min(2);
            let c = mix(m.sky[i], m.sky[i + 1], s - i as f32);
            for x in 0..self.cv.w {
                self.cv.set(x, y, c);
            }
        }
        if self.night {
            for i in 0..(self.w() * y1 / 160) {
                let (x, y) = ((hsh(i, 1) * self.cv.w as f32) as i32, (hsh(i, 2) * (y1 * k) as f32) as i32);
                let a = 0.35 + 0.6 * hsh(i, 4);
                self.cv.blend(x, y, hx(0xe8ecff), a);
                if hsh(i, 6) > 0.93 {
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        self.cv.blend(x + dx, y + dy, hx(0xc8d0ff), 0.4);
                    }
                }
            }
            let (mx, my) = (sun.0 as f32, sun.1 as f32);
            self.glow(mx, my, 20.0, hx(0xa6bcff), 0.16);
            self.ell(mx, my, 8.0, 8.0, &|nx, ny, d, _, _| {
                Some(if (nx + 0.3).hypot(ny + 0.1) < 0.28 || (nx - 0.35).hypot(ny - 0.35) < 0.2 {
                    hx(0xcfd3dc)
                } else if nx + ny > 0.75 {
                    hx(0xb8c0d4)
                } else {
                    hx(0xf2f0e2)
                })
            });
        } else {
            let (mx, my) = (sun.0 as f32, sun.1 as f32);
            self.glow(mx, my, 22.0, hx(0xfff0b8), 0.3);
            self.ell(mx, my, 8.0, 8.0, &|nx, ny, _, _, _| Some(if nx + ny > 0.8 { hx(0xffd870) } else { hx(0xfff4c0) }));
        }
    }
    fn cloud(&mut self, x: i32, y: i32, s: f32, a: f32) {
        let (lit, dk) = if self.night { (hx(0x46568c), hx(0x2a3766)) } else { (hx(0xffffff), hx(0xc9dcf0)) };
        let k = self.k;
        let kf = k as f32;
        for pass in 0..2 {
            for (ox, oy, r) in [(0.0, 0.0, 6.0), (-8.0, 1.5, 4.5), (8.0, 1.0, 5.0), (-14.0, 3.0, 3.0), (14.0, 3.0, 3.2), (3.0, -3.5, 4.5), (-4.0, -3.0, 4.0)] {
                let (cx, cy, rr) = ((x as f32 + ox * s) * kf, (y as f32 + oy * s) * kf, r * s * kf);
                let base = (y as f32 + 4.0 * s) * kf;
                for yy in (cy - rr) as i32..=(cy + rr) as i32 {
                    if yy as f32 > base {
                        continue;
                    }
                    for xx in (cx - rr) as i32..=(cx + rr) as i32 {
                        let d = (xx as f32 + 0.5 - cx).hypot(yy as f32 + 0.5 - cy) / rr;
                        if d < 1.0 {
                            let low = yy as f32 > base - 2.2 * s * kf;
                            if pass == 0 && low {
                                self.cv.blend(xx, yy, dk, a);
                            }
                            if pass == 1 && !low {
                                self.cv.blend(xx, yy, lit, a);
                            }
                        }
                    }
                }
            }
        }
    }
    /// glass vessel, horizontal-ish label of days
    fn vial(&mut self, x: i32, ybot: i32, w: i32, h: i32, f: f32, bright: bool, trim: Option<Rgb>) {
        let k = self.k;
        cylinder(&mut self.cv, k, (x * k, ybot * k, w * k, h * k), f, bright, trim, 1.0);
    }
    /// a tiny pot plant, for dressing
    fn pot(&mut self, x: i32, y: i32, v: i32) {
        let k = self.k;
        let l = light();
        let mut sp = Spr::new();
        let pc = [hx(0x6a3424), hx(0x8e4a32), hx(0xb06a48)];
        for j in 0..4 * k {
            let hw = (2 * k) - j / (2 * k).max(1) * 0 - (j * k / (4 * k));
            for xx in -hw..=hw {
                sp.p(
                    (x * k + xx) as f32,
                    (y * k - 4 * k + j) as f32,
                    if j < k {
                        pc[2]
                    } else if xx < 0 {
                        pc[1]
                    } else {
                        pc[0]
                    },
                );
            }
        }
        let (g1, g2) = (l.tone(hx(0x2f6a3a), 0.6, None), l.tone(hx(0x6ab05a), 1.0, None));
        let n = 3 + v % 3;
        for i in 0..n {
            let a = (-160.0 + i as f32 * (140.0 / (n - 1) as f32)).to_radians();
            let len = (4.5 + (v % 2) as f32 * 1.5) * k as f32;
            for q in 0..24 {
                let u = q as f32 / 24.0;
                let w = (1.1 * k as f32) * (u * 3.14).sin().max(0.2);
                let (px, py) = ((x * k) as f32 + a.cos() * len * u, ((y - 4) * k) as f32 + a.sin() * len * u + u * u * 1.2 * k as f32);
                let w = w as i32;
                for dx in -w..=w {
                    sp.p((px + dx as f32).round(), py.round(), if dx < 0 || (w == 0 && i % 2 == 0) { g2 } else { g1 });
                }
            }
        }
        outline(&mut sp);
        sp.blit_at(&mut self.cv, 0, 0, None, 1.0);
    }
    fn label(&mut self, x: i32, y: i32, s: &Ses, pill: f32) {
        let (dc, what, c) = match s.act {
            Act::Work => (HONEY_T, rate_s(s.rate), HONEY_T),
            Act::Wait => (AMBER, format!("! {}", s.since), AMBER),
            Act::Nap => (FAINT, format!("z {}", s.since), DIM_T),
            _ => (FAINT, format!("idle {}", s.since), DIM_T),
        };
        self.tp(x, y, &format!("◆{}", s.id), mix(accent(s.agent), WHITE, 0.25), pill);
        self.tp(x + 16, y, &what, c, pill);
        let _ = dc;
    }

    // ------------------------------------------------------------ page chrome + the numbers strip
    fn chrome(&mut self, list: &[Ses], note: &str) {
        let cols = self.cols;
        let mut x = self.pt(1, 0, "rootop", LEAF_T) + 3;
        for (i, v) in ["1 ops", "2 machine", "3 runs", "4 timeline", "5 disk", "6 tokens", "7 both"].iter().enumerate() {
            let on = i == 5;
            self.tx.push(Tx { x, y: 0, s: if on { format!(" {v} ") } else { v.to_string() }, c: if on { LEAF_T } else { SEC }, pill: 0.0, bold: on });
            x += v.len() as i32 + if on { 4 } else { 2 };
        }
        self.pt(x + 2, 0, "lab", MINT);
        let cl = if self.night { "21:00" } else { "13:40" };
        self.pt(cols - 11, 0, "●", hx(0x8acb6a));
        self.pt(cols - 9, 0, "1s", SEC);
        self.pt(cols - 6, 0, cl, SEC);
        let y = self.top + self.rows;
        let hi = y + 8;
        // TODAY
        self.pt(1, y, "TODAY", DIM_T);
        let mut x = 10;
        for (s, c) in [
            ("2.2M", TXT),
            (" work tokens · ", DIM_T),
            ("24M", TXT),
            (" total · ", DIM_T),
            ("≈$14.75", HONEY_T),
            (" value · ", DIM_T),
            ("412", SEC),
            (" responses · ", DIM_T),
            ("cache ", DIM_T),
            ("93.8%", MINT),
            (" reused, saved ", DIM_T),
            ("≈$71", MINT),
        ] {
            x = self.pt(x, y, s, c);
        }
        if cols > 150 {
            let mut x = 112;
            for (s, c) in [
                ("116%", TXT),
                (" of yesterday · ", DIM_T),
                ("118%", HONEY_T),
                (" of your usual · ", DIM_T),
                ("19th", SEC),
                (" best of 133 days · ", DIM_T),
                ("✿ 41", PETAL),
                (" in a row", DIM_T),
            ] {
                x = self.pt(x, y, s, c);
            }
        }
        self.pt(1, y + 1, "SEATS", DIM_T);
        let half = if cols > 150 { 2 } else { 1 };
        let per = ((list.len() as i32 + half - 1) / half).min(5);
        for (i, s) in list.iter().enumerate() {
            let (cx, ry) = (10 + (i as i32 / per) * ((cols - 10) / half), y + 1 + i as i32 % per);
            if i as i32 / per >= half {
                break;
            }
            let st = match s.act {
                Act::Work => (ac_name(s.ac).to_string(), HONEY_T),
                Act::Wait => (format!("! waiting {}", s.since), AMBER),
                Act::Nap => (format!("napping {}", s.since), DIM_T),
                _ => (format!("idle {}", s.since), DIM_T),
            };
            self.pt(cx, ry, &format!("◆{}", s.id), mix(accent(s.agent), WHITE, 0.2));
            self.pt(cx + 9, ry, s.project, SEC);
            self.pt(cx + 21, ry, s.model, DIM_T);
            self.pt(cx + 35, ry, &st.0, st.1);
            if s.act == Act::Work {
                let r = rate_s(s.rate);
                self.pt(cx + 55 - r.len() as i32, ry, &r, HONEY_T);
            }
            if let Some(f) = s.ctx {
                let p = format!("{:.0}%", f * 100.0);
                self.pt(
                    cx + 62 - p.len() as i32,
                    ry,
                    &p,
                    if f >= 0.85 {
                        hx(0xe86a50)
                    } else if f >= 0.6 {
                        hx(0xe0a040)
                    } else {
                        hx(0xa89af0)
                    },
                );
                self.pt(cx + 63, ry, "ctx", FAINT);
            }
            self.pt(cx + 73 - s.work.len() as i32, ry, s.work, TXT);
            self.pt(cx + 81 - s.cost.len() as i32, ry, s.cost, HONEY_T);
            if s.comp > 0 {
                self.pt(cx + 83, ry, &lab::gauge::roman(s.comp), DIM_T);
            }
        }
        let y2 = y + 8;
        let _ = hi;
        self.pt(1, y2, "←→ ", SEC);
        self.pt(4, y2, "select a seat · ⏎ open · esc back · $ value · z calm", FAINT);
        self.pt(cols - note.chars().count() as i32 - 1, y2, note, FAINT);
    }
    /// compose the page at 12x24 px a cell and write it
    fn write(&self, path: &std::path::Path) {
        let (cw, ch) = (12i32, 24i32);
        let total = self.top + self.rows + self.strip;
        let (w, h) = (self.cols * cw, total * ch);
        let mut out = vec![0u8; (w * h * 3) as usize];
        let mut put = |x: i32, y: i32, c: Rgb| {
            if x >= 0 && y >= 0 && x < w && y < h {
                let i = ((y * w + x) * 3) as usize;
                for j in 0..3 {
                    out[i + j] = c[j].clamp(0.0, 255.0) as u8;
                }
            }
        };
        for y in 0..h {
            for x in 0..w {
                put(x, y, PAGE);
            }
        }
        let mut cv = self.cv.px.clone();
        let k = self.k;
        for t in &self.tx {
            if t.pill > 0.0 {
                let r = t.y - self.top;
                let n = t.s.chars().count() as i32;
                for py in r * 4 * k..(r + 1) * 4 * k {
                    for px in (t.x * 2 * k - k)..((t.x + n) * 2 * k + k) {
                        if px >= 0 && py >= 0 && px < self.cv.w && py < self.cv.h {
                            let i = (py * self.cv.w + px) as usize;
                            cv[i] = mix(cv[i], [10.0, 14.0, 8.0], t.pill);
                        }
                    }
                }
            }
        }
        let sc = 6 / k;
        for y in 0..self.cv.h {
            for x in 0..self.cv.w {
                let c = cv[(y * self.cv.w + x) as usize];
                for j in 0..sc {
                    for i in 0..sc {
                        put(x * sc + i, y * sc + j + self.top * ch, c);
                    }
                }
            }
        }
        let kit = std::path::PathBuf::from(std::env::var("LAB_KIT").unwrap());
        let load = |n: &str| {
            let b = std::fs::read(kit.join(n)).unwrap();
            let w = b.len() - {
                let mut nl = 0;
                let mut i = 0;
                while nl < 3 {
                    if b[i] == b'\n' {
                        nl += 1;
                    }
                    i += 1;
                }
                i
            };
            let off = b.len() - w;
            b[off..].to_vec()
        };
        let (ar, ab) = (load("r.pgm"), load("b.pgm"));
        let chars: Vec<char> = std::fs::read_to_string(kit.join("chars.txt")).unwrap().chars().collect();
        let aw = chars.len() as i32 * cw;
        for t in &self.tx {
            for (n, c) in t.s.chars().enumerate() {
                let gx = match chars.iter().position(|&q| q == c) {
                    Some(i) => i as i32 * cw,
                    None => continue,
                };
                let a = if t.bold { &ab } else { &ar };
                if t.y == 0 && t.bold {
                    for yy in 0..ch {
                        for xx in 0..cw {
                            put((t.x + n as i32) * cw + xx, yy, hx(0x2f3a24));
                        }
                    }
                }
                for yy in 0..ch {
                    for xx in 0..cw {
                        let v = a[(yy * aw + gx + xx) as usize] as f32 / 255.0;
                        if v > 0.02 {
                            let (px, py) = ((t.x + n as i32) * cw + xx, t.y * ch + yy);
                            if px < 0 || py < 0 || px >= w || py >= h {
                                continue;
                            }
                            let i = ((py * w + px) * 3) as usize;
                            let d = [0, 1, 2].map(|j| if false { 0.0 } else { 0.0 + j as f32 * 0.0 });
                            let _ = d;
                            BLEND.with(|b| b.borrow_mut().push((i, t.c, v)));
                        }
                    }
                }
            }
        }
        BLEND.with(|b| {
            for (i, c, v) in b.borrow_mut().drain(..) {
                for j in 0..3 {
                    let o = out[i + j] as f32;
                    out[i + j] = (o + (c[j] - o) * v) as u8;
                }
            }
        });
        let mut b = format!("P6 {w} {h} 255\n").into_bytes();
        b.extend(out);
        std::fs::write(path, b).unwrap();
    }
}
thread_local! { static BLEND: std::cell::RefCell<Vec<(usize, Rgb, f32)>> = const { std::cell::RefCell::new(vec![]) }; }

#[derive(Clone, Copy)]
struct Opt {
    lamp: bool,
    riser: bool,
    junction: bool,
    vh: i32,
}
const OPT: Opt = Opt { lamp: true, riser: true, junction: true, vh: 13 };

include!("full_scenes.rs");
include!("full_actors.rs");
include!("full_rooms.rs");
include!("full_sim.rs");
include!("full_final.rs");
include!("full_show.rs");

#[test]
#[ignore]
fn full_concepts() {
    let d = std::path::PathBuf::from(std::env::var("LAB_OUT").unwrap());
    let only = std::env::var("LAB_ONLY").unwrap_or_default();
    for (name, f) in SCENES {
        if !only.is_empty() && !only.contains(name) {
            continue;
        }
        for k in [1, 2] {
            for night in [true, false] {
                let list = busy();
                let mut s = Sc::new(200, 45, k, night, 1.25);
                f(&mut s, &list);
                s.chrome(&list, "mockup · synthetic data");
                s.write(&d.join(format!("{name}-{}-{}.ppm", if k == 2 { "hd" } else { "std" }, if night { "night" } else { "day" })));
            }
        }
    }
}
include!("isle.rs");
