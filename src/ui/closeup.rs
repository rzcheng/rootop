//! v2 "Look closer": `l` turns the garden into a close-up of one run. Its sprout stands big
//! (the garden's own drawing, scaled up in whole pixels) on a strip of soil at the left, and
//! its stem rises into a vine that traces the run's whole loss curve across the scene:
//! x = time since the run started (reaching across as the run completes), y = log loss
//! (lower is higher up, so a healthy run climbs). Leaves along the vine, a bud at the tip (a
//! flower once done); a spike leaves a red-orange thorn, a plateau stretch goes pale and flat,
//! NaN breaks the end of the vine off in violet. Faint trellis strings mark each decade (or
//! half-decade) of loss.
//!
//! Cost: nothing at all while closed. Open, the vine's geometry is rebuilt only when the run's
//! curve, the run or the size changes (the data tick); each frame copies the cached sky and
//! soil, draws one sprout twice into a tiny canvas, and walks the vine's columns.
//! `←`/`→` step to the neighbouring run, `l` or Esc leave; every change crossfades (0.4 s).
use super::App;
use super::canvas::Canvas;
use super::color::*;
use super::garden::{Garden, SceneIn, Sprout, St};
use crate::progress::{Health, Run, Status, Tracker};
use std::f32::consts::PI;

/// crossfade length (s)
const FADE: f64 = 0.4;
/// how fast the vine's tip grows toward a new sample (scene px per second: ≤ 1 px a frame at 16 fps)
const GROW: f32 = 14.0;
/// the sprite canvas the sprout is drawn into (garden pixels): its size, the sprout's left
/// edge and the ground line inside it
const SW: i32 = 24;
const SH: i32 = 30;
const SBX: i32 = 6;
const SGY: i32 = 26;
/// the garden's stem heights per stage (above the head)
const HOF: [i32; 6] = [0, 2, 3, 5, 6, 6];
const SICK: Rgb = hex(0xA680D8);
const PALE: Rgb = hex(0xB9C27A);
const PALE_LEAF: Rgb = hex(0x9DAE52);
const THORN: Rgb = hex(0xE0623A);
const STRING: Rgb = hex(0xE8DCC0);

/// What one vine column shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Col {
    Good,
    Plateau,
    Spike,
    Nan,
}

/// The vine and the scene layout for one run at one size (rebuilt on the data tick).
struct Geo {
    key: (String, u64, i32, i32, i32, u8),
    /// the sprout: scale, sprite origin (scene px), its ground line
    s: i32,
    sx: i32,
    sy: i32,
    gy: i32,
    /// the vine's first column, and per column from there: y (scene px) and what it shows
    x0: i32,
    ys: Vec<f32>,
    kinds: Vec<Col>,
    /// where the stem leaves the sprout's head (the vine's start)
    stem: (f32, f32),
    /// trellis strings: y and their label
    strings: Vec<(f32, String)>,
    /// spike thorns (column index)
    thorns: Vec<usize>,
    /// the best point (column index)
    best: Option<usize>,
    /// the first NaN column (where the vine breaks)
    nan_from: Option<usize>,
    /// seconds per column, and the loss range's low end (log10): the scales, held between ticks
    spp: f64,
    lo: f32,
}

/// The close-up's state (owned by the App; all of it idle while closed).
#[derive(Default)]
pub struct Closeup {
    /// the run on show (its progress-file key); None = closed
    pub key: Option<String>,
    /// a crossfade from `snap` (the last frame before the change) started at `fade_t0`
    fade_t0: f64,
    snap: Vec<Rgb>,
    snap_wh: (i32, i32),
    geo: Option<Geo>,
    /// the vine's tip as drawn (columns from x0), eased toward the newest sample
    tip: f32,
    last_t: f64,
    /// cached sky + soil for (hour minute, size, density)
    bg_key: (i64, i32, i32, i32),
    bg: Vec<Rgb>,
    sprite_b: Option<Canvas>,
    sprite_w: Option<Canvas>,
    /// `ROOTOP_LOOK=<run label>`: open on that run once it appears (debug / recorder)
    pending: Option<String>,
    pending_checked: bool,
    calm_now: bool,
    /// the shown run's label (to follow it when its key changes)
    label: String,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A loss in 3 significant digits ("0.0123", "1.25", "NaN").
pub fn fmt_loss(l: f32) -> String {
    if !l.is_finite() {
        return "NaN".into();
    }
    if l <= 0.0 {
        return "0".into();
    }
    let d = (2 - l.log10().floor() as i32).clamp(0, 6) as usize;
    format!("{l:.d$}")
}

/// A trellis label for 10^e (e in half decades): "1", "0.3", "0.1", "30" …
fn fmt_mark(e2: i32) -> String {
    let r = if e2 % 2 == 0 { 10f64.powi(e2 / 2) } else { 3.0 * 10f64.powi(e2.div_euclid(2)) };
    if r >= 1.0 {
        format!("{}", r.round() as i64)
    } else {
        let d = ((-r.log10()).ceil() as usize).min(6);
        format!("{r:.d$}")
    }
}

/// The vertical mapping: log loss onto [top, base] (lower loss higher up). `hi` (the run's
/// starting loss) sits at `base`; losses above it fall below, toward `floor`.
#[derive(Clone, Copy, Debug)]
pub struct YMap {
    pub lo: f32,
    pub hi: f32,
    pub top: f32,
    pub base: f32,
    pub floor: f32,
}
impl YMap {
    pub fn new(losses: &[f32], top: f32, base: f32, floor: f32) -> Option<YMap> {
        let fin: Vec<f32> = losses.iter().copied().filter(|l| l.is_finite() && *l > 0.0).collect();
        let first = *fin.first()?;
        let lo = fin.iter().fold(f32::INFINITY, |a, &b| a.min(b)).log10();
        // the start (the median of the first few readings, so one noisy sample can't set it)
        let mut head: Vec<f32> = fin.iter().take(3).copied().collect();
        head.sort_by(|a, b| a.total_cmp(b));
        let hi = head.get(head.len() / 2).copied().unwrap_or(first).log10().max(lo);
        // at least 0.4 decades tall, so a flat curve stays flat instead of filling the sky
        let lo = lo.min(hi - 0.4);
        Some(YMap { lo, hi, top, base, floor })
    }
    pub fn y(&self, l: f32) -> f32 {
        let v = l.max(1e-12).log10();
        let k = (self.hi - v) / (self.hi - self.lo);
        // min/max, not clamp: a tiny garden can leave top > floor, which clamp panics on
        (self.base - k * (self.base - self.top)).min(self.floor).max(self.top)
    }
}

impl Closeup {
    pub fn on(&self) -> bool {
        self.key.is_some()
    }

    /// Start a crossfade from what `cv` shows now.
    fn snapshot(&mut self, cv: &Canvas, t: f64, calm: bool) {
        if calm || cv.px.is_empty() {
            self.snap.clear();
            return;
        }
        self.snap.clear();
        self.snap.extend_from_slice(&cv.px);
        self.snap_wh = (cv.w, cv.h);
        self.fade_t0 = t;
    }

    pub fn open(&mut self, key: String, cv: &Canvas, t: f64, calm: bool, fade: bool) {
        if fade {
            self.snapshot(cv, t, calm);
        } else {
            self.snap.clear();
        }
        self.key = Some(key);
        self.geo = None;
    }

    pub fn close(&mut self, cv: &Canvas, t: f64, calm: bool) {
        self.snapshot(cv, t, calm);
        self.key = None;
        self.geo = None;
        self.sprite_b = None;
        self.sprite_w = None;
        self.bg = vec![];
        self.bg_key = Default::default();
    }

    /// Draw the close-up (or the garden while fading back to it) into `cv`. Returns false
    /// when the close-up has nothing to do: the caller draws the garden as usual.
    pub fn frame(&mut self, cv: &mut Canvas, garden: &mut Garden, si: &SceneIn, tracker: &Tracker, calm: bool) -> bool {
        self.calm_now = calm;
        let u = if self.snap.is_empty() { 1.0 } else { ((si.t - self.fade_t0) / FADE) as f32 };
        let mut run = self.key.as_ref().and_then(|k| tracker.projects.values().flat_map(|p| p.runs.iter()).find(|r| r.path.to_string_lossy() == *k));
        if self.key.is_some() && run.is_none() {
            // the run is gone: a run of the same name that took its place (a restart, the demo's
            // next cycle) is followed with a crossfade, otherwise it's back to the garden
            let same = tracker.projects.values().flat_map(|p| p.runs.iter()).find(|r| !self.label.is_empty() && r.label == self.label);
            match same {
                Some(r) => {
                    self.open(r.path.to_string_lossy().to_string(), cv, si.t, calm, true);
                    run = Some(r);
                }
                None => self.close(cv, si.t, calm),
            }
        }
        if let Some(r) = run
            && r.label != self.label
        {
            self.label = r.label.clone();
        }
        match run {
            None => {
                if u >= 1.0 || self.snap.is_empty() {
                    self.snap = vec![];
                    return false;
                }
                garden.draw(cv, si);
            }
            Some(r) => {
                let sp = si.beds.iter().flat_map(|b| b.sprouts.iter()).find(|s| Some(&s.key) == self.key.as_ref()).cloned();
                self.draw(cv, garden, si, r, sp, if u < 1.0 { smooth(u) } else { 1.0 });
            }
        }
        // (a rescale of the vine may have started a crossfade while drawing)
        let u = if self.snap.is_empty() { 1.0 } else { ((si.t - self.fade_t0) / FADE) as f32 };
        if u < 1.0 && self.snap_wh == (cv.w, cv.h) && self.snap.len() == cv.px.len() {
            // (the close-up keeps the garden's size; a resize mid-fade just shows the new frame)
            let k = smooth(u);
            for (p, s) in cv.px.iter_mut().zip(self.snap.iter()) {
                *p = mix(*s, *p, k);
            }
        } else if u >= 1.0 && !self.snap.is_empty() {
            self.snap = vec![];
        }
        true
    }

    fn build(&mut self, cv: &Canvas, r: &Run, stage: u8, t: f64, calm: bool) {
        let (w, h, pxc, pyr) = (cv.w, cv.h, cv.pxc, cv.pyr);
        let key = (r.path.to_string_lossy().to_string(), r.loss_long.version, w, h, pxc, stage);
        if self.geo.as_ref().is_some_and(|g| g.key == key) {
            return;
        }
        // the soil strip: two text rows (the bottom one carries the labels)
        let gy = h - 2 * pyr;
        // the sprout: as big as fits in about 3/4 of the sky, at most 3× its garden size
        // (the same scale at every stage, so it never jumps as the run grows)
        let s = (((gy - pyr) as f32 * 0.75 / 18.0).floor() as i32).clamp(1, 3);
        let sx = pxc - SBX * s + pxc.max(2) * 2;
        let sy = gy - SGY * s;
        let cx = sx + (SBX + 5) * s + s / 2;
        let stem = (cx as f32, (sy + (SGY - 10 - HOF[stage as usize]) * s) as f32);
        // the vine spans from the stem to the right edge (room for the bud and its label); in a
        // short garden (the close-up keeps the garden's height) the space above the head is too
        // little to climb in, so the vine starts from the soil beside the sprout and uses the
        // whole sky instead
        let top = (pyr + 2 * pxc) as f32;
        let tall = stem.1 - (2 * s) as f32 - top >= 0.45 * (gy as f32 - top);
        let (x0, base) = if tall { (cx, stem.1 - (2 * s) as f32) } else { (sx + (SBX + 12) * s + 2 * pxc, (gy - 3) as f32) };
        let x1 = w - 8 * pxc;
        let pts = &r.loss_long.pts;
        let losses: Vec<f32> = pts.iter().map(|p| p.1).collect();
        let mut map = YMap::new(&losses, top, base.max(top + 4.0), (gy - 2) as f32);
        // the scales hold still between ticks: the loss range steps in quarter decades, and the
        // time scale (seconds per column) only changes when it is off by 15% or the vine would
        // run out of room; either change crossfades instead of jumping
        if let Some(m) = map.as_mut() {
            m.lo = (m.lo * 4.0).floor() / 4.0;
        }
        let prev = self.geo.as_ref().filter(|g| g.key.0 == key.0 && (g.key.2, g.key.3, g.key.4) == (w, h, pxc)).map(|g| (g.spp, g.lo));
        let mut geo =
            Geo { key, s, sx, sy, gy, x0, ys: vec![], kinds: vec![], stem, strings: vec![], thorns: vec![], best: None, nan_from: None, spp: 0.0, lo: 0.0 };
        if let (Some(map), Some(first), Some(last)) = (map, pts.first(), pts.last()) {
            let span = (last.0 - first.0).max(1e-6);
            // the vine's full width is the whole run: done, or estimated from progress so far
            let reach = if matches!(r.status, Status::Done) || r.total <= 0.0 { 1.0 } else { r.frac().max(0.2) };
            let room = (x1 - x0).max(4) as f64;
            let target = span / reach / room;
            let spp = match prev {
                Some((p, _)) if p > 0.0 && (target / p - 1.0).abs() < 0.15 && span / p <= room => p,
                _ => target,
            };
            geo.spp = spp;
            geo.lo = map.lo;
            if let Some((p, lo)) = prev
                && (p != spp || lo != map.lo)
            {
                self.snapshot(cv, t, calm);
                self.tip = f32::MAX;
            }
            let colx = |t: f64| ((t - first.0) / spp) as f32;
            // what each point shows: plateau (no new best by 1% over 6 points, past 5%), spike
            // (≥ 3× the low of the 4 before), NaN
            let n = pts.len();
            let mut kind = vec![Col::Good; n];
            let mut best = f32::INFINITY;
            let mut best_at = 6usize.min(n);
            for i in 0..n {
                let l = pts[i].1;
                if !l.is_finite() {
                    kind[i] = Col::Nan;
                    continue;
                }
                let lo4 = pts[i.saturating_sub(4)..i].iter().map(|p| p.1).filter(|x| x.is_finite()).fold(f32::INFINITY, f32::min);
                if lo4.is_finite() && l >= 3.0 * lo4 {
                    kind[i] = Col::Spike;
                }
                if l < best * 0.99 {
                    best = l;
                    best_at = i;
                }
                if kind[i] == Col::Good && i >= best_at + 6 && i >= 8 {
                    kind[i] = Col::Plateau;
                }
            }
            // a plateau is a stretch, so it reads from where it began
            for i in 0..n {
                if kind[i] == Col::Plateau {
                    let mut j = i;
                    while j > 0 && i - j < 6 && kind[j - 1] == Col::Good {
                        j -= 1;
                        kind[j] = Col::Plateau;
                    }
                }
            }
            let ncol = colx(last.0).round() as usize + 1;
            geo.ys = Vec::with_capacity(ncol);
            geo.kinds = Vec::with_capacity(ncol);
            let xs: Vec<f32> = pts.iter().map(|p| colx(p.0)).collect();
            let mut seg = 0usize;
            let mut last_y = map.y(losses[0]);
            let mut nan_from: Option<usize> = None;
            for c in 0..ncol {
                let cf = c as f32;
                while seg + 1 < n && xs[seg + 1] <= cf {
                    seg += 1;
                }
                let (a, b) = (seg, (seg + 1).min(n - 1));
                let k = if b > a && xs[b] > xs[a] { ((cf - xs[a]) / (xs[b] - xs[a])).clamp(0.0, 1.0) } else { 0.0 };
                let (la, lb) = (losses[a], losses[b]);
                let ka = kind[a];
                let kb = kind[b];
                let col_kind = if ka == Col::Nan || (kb == Col::Nan && k > 0.5) {
                    Col::Nan
                } else if (ka == Col::Spike && k < 0.5) || (kb == Col::Spike && k >= 0.5) {
                    Col::Spike
                } else if ka == Col::Plateau && (kb == Col::Plateau || k < 0.5) {
                    Col::Plateau
                } else {
                    Col::Good
                };
                let y = if col_kind == Col::Nan || !la.is_finite() || !lb.is_finite() {
                    // the broken end droops from where the curve last was
                    let from = *nan_from.get_or_insert(c);
                    let d = (c - from) as f32 / pxc as f32;
                    last_y + d * d * 0.05
                } else {
                    let y = map.y(la) + (map.y(lb) - map.y(la)) * smooth(k);
                    last_y = y;
                    y
                };
                geo.ys.push(y.min((gy - 2) as f32));
                geo.kinds.push(col_kind);
            }
            geo.nan_from = nan_from;
            for i in 0..n {
                if kind[i] == Col::Spike && (i == 0 || kind[i - 1] != Col::Spike) {
                    geo.thorns.push((xs[i].round() as usize).min(ncol - 1));
                }
            }
            if best.is_finite() {
                geo.best = Some((xs[best_at.min(n - 1)].round() as usize).min(ncol - 1));
            }
            // trellis strings: each decade, or each half-decade when fewer than 2 decades show
            let (lo, hi) = (map.lo, map.hi);
            let decades: Vec<i32> = ((lo.ceil() as i32)..=(hi.floor() as i32)).collect();
            let marks: Vec<i32> =
                if decades.len() >= 2 { decades.iter().map(|d| d * 2).collect() } else { ((lo * 2.0).ceil() as i32..=(hi * 2.0).floor() as i32).collect() };
            for e2 in marks {
                let y = map.y(10f32.powf(e2 as f32 / 2.0));
                if y > map.top && y <= map.base {
                    geo.strings.push((y.round(), fmt_mark(e2)));
                }
            }
        }
        // a new run (or a resize) shows its whole vine at once; a new sample grows the tip
        let grow = self.geo.as_ref().is_some_and(|g| g.key.0 == geo.key.0 && (g.key.2, g.key.3, g.key.4) == (w, h, pxc));
        let n = geo.ys.len() as f32;
        if !grow {
            self.tip = n;
        }
        self.tip = self.tip.min(n);
        self.geo = Some(geo);
    }

    fn draw_bg(&mut self, cv: &mut Canvas, hour: f64, gy: i32) {
        let key = ((hour * 60.0).floor() as i64, cv.w, cv.h, cv.pxc);
        let n = (cv.w * cv.h) as usize;
        if key != self.bg_key || self.bg.len() != n {
            self.bg_key = key;
            self.bg = vec![BG; n];
            let (t0, t1, ph) = Garden::sky_at(hour);
            let w = cv.w as usize;
            for y in 0..cv.h {
                let row = &mut self.bg[y as usize * w..(y as usize + 1) * w];
                if y < gy {
                    let mut c = mix(t0, t1, y as f32 / (gy - 1).max(1) as f32);
                    if y > gy - 8 {
                        c = mix(c, WHITE, 0.06 * (y - (gy - 8)) as f32 / 8.0 * if ph == "night" { 0.3 } else { 1.0 });
                    }
                    row.fill(c);
                } else {
                    // soil: a darker band under a lit top edge, with a few fixed pebbles
                    let d = (y - gy) as f32 / (cv.h - gy).max(1) as f32;
                    let soil = mix(hex(0x6b4a2e), hex(0x3a2818), d);
                    for (x, p) in row.iter_mut().enumerate() {
                        let hsh = ((x as u32).wrapping_mul(2654435761) ^ (y as u32).wrapping_mul(40503)) >> 24;
                        *p = if y == gy {
                            mix(hex(0x7e9a4a), soil, 0.35)
                        } else if hsh < 6 {
                            mix(soil, hex(0x9a8670), 0.5)
                        } else {
                            soil
                        };
                    }
                }
            }
            // grass tufts along the soil's edge (fixed)
            for x in (3..cv.w).step_by(7) {
                let hsh = (x as u32).wrapping_mul(2246822519) >> 28;
                if hsh < 9 {
                    for dy in 1..=(1 + (hsh % 2) as i32) {
                        let i = ((gy - dy) * cv.w + x) as usize;
                        if i < n {
                            self.bg[i] = mix(self.bg[i], LEAF, 0.8);
                        }
                    }
                }
            }
        }
        cv.px.copy_from_slice(&self.bg);
    }

    fn sun(cv: &mut Canvas, hour: f64, gy: i32, t: f64) {
        let (_, _, ph) = Garden::sky_at(hour);
        let (sx, sk) = (cv.w as f32 / 170.0, gy as f32 / 44.0);
        if ph == "night" {
            let u = ((((hour - 18.0) + 24.0) % 24.0) as f32 / 12.0).clamp(0.0, 1.0);
            let (x, y) = ((10.0 + u * 150.0) * sx, ((24.0 - (PI * u).sin() * 17.0) * sk).round());
            cv.disc(x, y, 5, WHT, 0.06);
            cv.disc(x, y, 2, WHT, 1.0);
            let bg = cv.get(x as i32 + 3, y as i32 - 3);
            cv.disc(x + 1.0, y - 1.0, 1, bg, 1.0);
        } else {
            let u = (((hour - 6.0) / 12.0) as f32).clamp(0.0, 1.0);
            let (x, y) = ((10.0 + u * 150.0) * sx, ((30.0 - (PI * u).sin() * 22.0) * sk).round());
            let tb = (t * 4.0).floor() / 4.0;
            cv.disc(x, y, 10, YEL, 0.04 * (0.85 + 0.15 * (tb * 1.2).sin() as f32));
            cv.disc(x, y, 6, YEL, 0.07);
            cv.disc(x, y, 3, YEL, 1.0);
            cv.p(x - 1.0, y - 1.0, mix(YEL, WHITE, 0.5));
        }
    }

    fn draw(&mut self, cv: &mut Canvas, garden: &mut Garden, si: &SceneIn, r: &Run, sp: Option<Sprout>, text_a: f32) {
        cv.overlays.clear();
        cv.ox = 0;
        cv.oy = 0;
        cv.clip_y = i32::MAX;
        let sp = sp.unwrap_or_else(|| Sprout {
            key: r.path.to_string_lossy().to_string(),
            x: 0,
            i: 0.3,
            st: super::views::garden_st(r.status),
            frac: r.frac() as f32,
            lbfgs: false,
            health: r.health,
        });
        let stage = if sp.st == St::Done {
            5
        } else {
            match sp.frac {
                f if f < 0.05 => 0,
                f if f < 0.3 => 1,
                f if f < 0.6 => 2,
                f if f < 0.9 => 3,
                _ => 4,
            }
        };
        self.build(cv, r, stage, si.t, self.calm_now);
        let dt = if self.last_t > 0.0 { (si.t - self.last_t).clamp(0.0, 0.5) as f32 } else { 0.0 };
        self.last_t = si.t;
        let Some(g) = self.geo.take() else { return };
        let (pxc, pyr) = (cv.pxc, cv.pyr);
        self.draw_bg(cv, si.hour, g.gy);
        Self::sun(cv, si.hour, g.gy, si.t);
        let n = g.ys.len();
        self.tip = if self.calm_now { n as f32 } else { (self.tip + GROW * dt).min(n as f32) };
        let tip = self.tip;
        let night = Garden::sky_at(si.hour).2 == "night";
        // trellis strings (dotted, faint) and their labels at the left, once
        let mut last_label = f32::NEG_INFINITY;
        for (y, label) in &g.strings {
            // (beside the sprout when the string passes behind it)
            let lx = if *y > g.stem.1 - pyr as f32 { g.x0 / pxc + 1 } else { 1 };
            // (a label only where it has its own text row; its string runs from the left edge)
            let room = *y - last_label >= 1.5 * pyr as f32;
            let x_from = if room { (lx + label.chars().count() as i32 + 1) * pxc } else { (lx + 1) * pxc };
            for x in (x_from..cv.w - 2 * pxc).step_by(2) {
                cv.pa(x as f32, *y, STRING, if night { 0.10 } else { 0.22 });
            }
            if room {
                last_label = *y;
                cv.text_px((lx * pxc) as f32, y - (pyr / 2) as f32, label, if night { SEC } else { WHT }, 0.55 * text_a);
            }
        }
        // the vine, column by column up to the (eased) tip
        let wilted = r.status == Status::Wilted;
        let q = g.s.max(pxc).clamp(1, 3) as f32;
        let th = q as i32;
        let ncols = (tip.floor() as usize).min(n);
        let col_of = |k: Col| -> (Rgb, Rgb) {
            let (a, b) = match k {
                Col::Good => (STEM, LEAF),
                Col::Plateau => (mix(STEM, PALE, 0.55), PALE),
                Col::Spike => (mix(STEM, THORN, 0.55), mix(LEAF, THORN, 0.6)),
                Col::Nan => (mix(SICK, SHADE, 0.3), SICK),
            };
            if wilted { (mix(a, hex(0x6b5a44), 0.6), mix(b, hex(0x8a7a60), 0.6)) } else { (a, b) }
        };
        // the stem's rise into the vine's first column, from the soil behind the sprout (its
        // body and its own stem cover the lower part; a wilted, slumped one still holds on)
        if n > 0 {
            let (sx0, sy0) = (g.x0 as f32, (g.gy - 1) as f32);
            let stem_c = col_of(Col::Good);
            let y1 = g.ys[0];
            let steps = ((sy0 - y1).abs().ceil() as i32).max(1);
            for k in 0..=steps {
                let y = sy0 + (y1 - sy0) * k as f32 / steps as f32;
                for d in 0..th {
                    cv.p(sx0 + d as f32 - (th / 2) as f32, y, if d == 0 { stem_c.0 } else { stem_c.1 });
                }
            }
        }
        for c in 0..ncols {
            let x = (g.x0 + c as i32) as f32;
            let y = g.ys[c];
            let kd = g.kinds[c];
            // broken: the NaN end comes apart into a dashed, drooping run
            if kd == Col::Nan {
                // it snaps where NaN began, then hangs on in violet pieces
                let d = c - g.nan_from.unwrap_or(c);
                let p = 2 * pxc as usize;
                if d < p || (d / p) % 3 == 2 {
                    continue;
                }
            }
            let (dark, lit) = col_of(kd);
            let yp = if c > 0 { g.ys[c - 1] } else { y };
            let (ya, yb) = (yp.min(y).round() as i32, yp.max(y).round() as i32);
            for yy in ya..=yb.max(ya) {
                cv.p(x, yy as f32, lit);
                for d in 1..th {
                    cv.p(x, (yy + d) as f32, dark);
                }
            }
        }
        // leaves at regular intervals, alternating sides; the newest one sways at the tip
        let every = (7.0 * q).round() as usize + 2;
        let leaf = |cv: &mut Canvas, x: f32, y: f32, up: bool, c: Rgb, tipc: Rgb, a: f32| {
            let sg = if up { -1.0 } else { 1.0 };
            // a small pointed leaf rising off the vine (mirrored below it)
            let shape: [(f32, f32, bool); 8] = [
                (0.0, 1.0, false),
                (1.0, 1.0, false),
                (1.0, 2.0, false),
                (2.0, 2.0, false),
                (3.0, 2.0, false),
                (2.0, 3.0, true),
                (3.0, 3.0, true),
                (4.0, 3.0, true),
            ];
            for (dx, dy, t) in shape {
                for ax in 0..q as i32 {
                    for ay in 0..q as i32 {
                        cv.pa(x + dx * q + ax as f32, y + sg * (dy * q) - if up { ay as f32 } else { -(ay as f32) }, if t { tipc } else { c }, a);
                    }
                }
            }
        };
        let mut last_leaf = None;
        let mut side = false;
        let mut c = every / 2;
        while c + 3 < ncols {
            let kd = g.kinds[c];
            if kd != Col::Nan {
                let (lc, tc) = match kd {
                    Col::Plateau => (PALE_LEAF, PALE),
                    Col::Spike => (mix(LEAF, THORN, 0.35), TIP),
                    _ => (LEAF, TIP),
                };
                let (lc, tc) = if wilted { (mix(lc, hex(0x8a7a60), 0.6), mix(tc, hex(0x8a7a60), 0.6)) } else { (lc, tc) };
                // (a leaf that would dip into the soil grows up instead)
                let side = side || g.ys[c] + 4.0 * q >= g.gy as f32;
                last_leaf = Some((c, side, lc, tc));
                if c + every < ncols {
                    let y = g.ys[c] + if side { 0.0 } else { (th - 1) as f32 };
                    leaf(cv, (g.x0 + c as i32) as f32, y, side, lc, tc, 1.0);
                }
            }
            side = !side;
            c += every;
        }
        // the newest leaf sways: drawn between two pixel positions with split alpha (no jumps)
        if let Some((c, side, lc, tc)) = last_leaf {
            let sw = (si.t as f32 * 1.7 + sp.i).sin() * 0.5 + 0.5;
            let y = g.ys[c] + if side { 0.0 } else { (th - 1) as f32 };
            let x = (g.x0 + c as i32) as f32;
            leaf(cv, x, y, side, lc, tc, 1.0 - sw);
            leaf(cv, x + 1.0, y, side, lc, tc, sw);
        }
        // spike thorns: a small red-orange hook under the kink
        for &c in &g.thorns {
            if c >= ncols {
                continue;
            }
            let (x, y) = ((g.x0 + c as i32) as f32, g.ys[c] + th as f32);
            for k in 0..(2 * q as i32 + 1) {
                cv.p(x - k as f32 * 0.5, y + k as f32, THORN);
                cv.pa(x + 1.0, y + k as f32, THORN, 0.5);
            }
        }
        // the best point: a small honey glint just above the vine
        if let Some(b) = g.best.filter(|&b| b < ncols && b + 6 < ncols) {
            let (x, y) = ((g.x0 + b as i32) as f32, g.ys[b] - 2.0 * q);
            cv.pa(x, y, HONEY, 0.9);
            cv.pa(x, y - 1.0, HONEY, 0.35);
            cv.pa(x - 1.0, y, HONEY, 0.35);
            cv.pa(x + 1.0, y, HONEY, 0.35);
        }
        // the tip: a bud (a flower once done), or nothing where NaN broke it off
        if ncols > 0 {
            let c = ncols - 1;
            let (x, y) = ((g.x0 + c as i32) as f32, g.ys[c]);
            let kd = g.kinds[c];
            let bob = (si.t as f32 * 1.3 + sp.i).sin() * 0.5 + 0.5;
            if r.status == Status::Done {
                let pet = [(0.0, -2.0), (0.0, 2.0), (-2.0, 0.0), (2.0, 0.0), (-1.5, -1.5), (1.5, -1.5), (-1.5, 1.5), (1.5, 1.5)];
                let cy = y - 2.0 * q;
                for (dx, dy) in pet {
                    for a in 0..q as i32 {
                        for b in 0..q as i32 {
                            cv.p(x + 1.0 + dx * q * 0.75 + a as f32, cy + dy * q * 0.75 + b as f32, if dy < 0.0 { PET2 } else { PET });
                        }
                    }
                }
                for a in 0..q as i32 {
                    for b in 0..q as i32 {
                        cv.p(x + 1.0 + a as f32, cy + b as f32, CTR);
                    }
                }
            } else if kd != Col::Nan && !wilted {
                // a closed bud nodding a little (between two rows, alpha-split)
                let bud = if r.status == Status::Stalled { mix(TIP, SKYBLUE, 0.4) } else { mix(PET, BLUSH, 0.3) };
                for (k, a) in [(0.0, 1.0 - bob), (1.0, bob)] {
                    let by = y - q - k;
                    for i in 0..(q as i32 + 1) {
                        for j in 0..(q as i32 + 1) {
                            cv.pa(x + 1.0 + i as f32, by - j as f32, if j == q as i32 { bud } else { TIP }, a);
                        }
                    }
                }
            }
        }
        if n == 0 {
            // a run that writes no `loss`: nothing to trace, say so once, softly
            let msg = "no loss reported · the vine follows the `loss` field";
            let col = ((g.x0 / pxc) + 4).min(cv.w / pxc - msg.chars().count() as i32 - 1).max(0);
            cv.text(col, (g.stem.1 as i32 / pyr - 1).max(1), msg, if night { SEC } else { WHT }, 0.6 * text_a);
        }
        // the sprout itself, drawn by the garden into a small canvas and scaled up
        let sun_left = {
            let u = ((si.hour - 6.0) / 12.0) as f32;
            u < 0.12
        };
        self.sprout(cv, garden, si, &sp, &g, sun_left);
        // labels: the run on the soil under the sprout, the loss by the tip, best and eta at right
        let row = cv.h / pyr - 1;
        let cols = cv.w / pxc;
        let label = r.label.clone();
        let lcol = ((g.stem.0 as i32 / pxc) - label.chars().count() as i32 / 2).max(1);
        cv.text(lcol, row, &label, TX, 0.95 * text_a);
        let last = r.loss_long.pts.last().map(|p| p.1).or(r.loss_hist.back().copied());
        if let (Some(l), true) = (last, ncols > 0) {
            let c = ncols - 1;
            let s = match r.health {
                Health::Nan => "loss NaN".to_string(),
                _ => fmt_loss(l),
            };
            let tx = (g.x0 + c as i32) / pxc + 2;
            let ty = ((g.ys[c] - 2.0 * q) as i32 / pyr - 1).max(0);
            let tx = if tx + s.chars().count() as i32 >= cols { (tx - s.chars().count() as i32 - 3).max(0) } else { tx };
            let fg = match r.health {
                Health::Nan => mix(SICK, WHITE, 0.45),
                Health::Spike => mix(THORN, WHITE, 0.2),
                Health::Plateau => PALE,
                _ => TX,
            };
            cv.text(tx, ty, &s, fg, 0.95 * text_a);
        }
        let best = r.loss_long.pts.iter().map(|p| p.1).filter(|l| l.is_finite()).fold(f32::INFINITY, f32::min);
        let mut right = vec![];
        if best.is_finite() {
            right.push(format!("best {}", fmt_loss(best)));
        }
        match r.status {
            Status::Done => right.push(format!("done in {}", crate::fmt::dur(r.took()))),
            Status::Wilted => right.push("exited early".into()),
            Status::Stalled => right.push("asleep".into()),
            Status::Running => {
                if let Some(e) = r.eta() {
                    right.push(format!("eta {}", crate::fmt::eta(e)));
                }
            }
        }
        let s = right.join(" · ");
        let x = cols - s.chars().count() as i32 - 1;
        if x > lcol + label.chars().count() as i32 + 2 {
            cv.text(x, row, &s, DIM, 0.95 * text_a);
        }
        self.geo = Some(g);
    }

    /// The sprout at `g.s`× its garden size: drawn twice (on black and on white) so each
    /// pixel's coverage is exact, then blended up in s×s blocks.
    fn sprout(&mut self, cv: &mut Canvas, garden: &mut Garden, si: &SceneIn, sp: &Sprout, g: &Geo, sun_left: bool) {
        let mut b = self.sprite_b.take().unwrap_or_else(|| Canvas::new(SW, SH));
        let mut w = self.sprite_w.take().unwrap_or_else(|| Canvas::new(SW, SH));
        let one = Sprout { x: SBX, ..sp.clone() };
        for (c, fill) in [(&mut b, BLACK), (&mut w, WHITE)] {
            c.px.fill(fill);
            c.overlays.clear();
            garden.draw_sprout_alone(c, &one, SGY, si.t, si.hour, si.heat, si.mem, sun_left);
        }
        let s = g.s;
        for y in 0..SH {
            for x in 0..SW {
                let i = (y * SW + x) as usize;
                let (pb, pw) = (b.px[i], w.px[i]);
                let a = 1.0 - ((pw[0] - pb[0]) + (pw[1] - pb[1]) + (pw[2] - pb[2])) / (3.0 * 255.0);
                if a < 0.02 {
                    continue;
                }
                let c = [pb[0] / a, pb[1] / a, pb[2] / a];
                for dy in 0..s {
                    for dx in 0..s {
                        cv.blend(g.sx + x * s + dx, g.sy + y * s + dy, c, a.min(1.0));
                    }
                }
            }
        }
        // its text (the sleeping z's), carried over to the scene
        for o in b.overlays.drain(..) {
            let (px, py) = (g.sx + o.x * s, g.sy + o.row * 2 * s);
            cv.text_px(px as f32, py as f32, &o.text, o.fg, o.alpha);
        }
        self.sprite_b = Some(b);
        self.sprite_w = Some(w);
    }
}

// ------------------------------------------------------------------ the App's side (keys)
impl App {
    /// The runs the close-up steps through, in garden order (left to right).
    /// (Runs the garden has no room for come after, by project and label.)
    fn closeup_runs(&self) -> Vec<String> {
        let all: Vec<(&String, &Run)> = self.m.tracker.projects.iter().flat_map(|(n, p)| p.runs.iter().map(move |r| (n, r))).collect();
        let mut v: Vec<(i32, i32, String)> = self
            .beds
            .iter()
            .flat_map(|b| b.sprouts.iter().map(move |s| (b.lift, s.x, s.key.clone())))
            .filter(|(_, _, k)| all.iter().any(|(_, r)| r.path.to_string_lossy() == *k))
            .collect();
        v.sort_by_key(|(lift, x, _)| (*lift, *x));
        let mut keys: Vec<String> = v.into_iter().map(|x| x.2).collect();
        let mut rest: Vec<(&String, &str, String)> =
            all.iter().map(|(n, r)| (*n, r.label.as_str(), r.path.to_string_lossy().to_string())).filter(|(_, _, k)| !keys.contains(k)).collect();
        rest.sort();
        keys.extend(rest.into_iter().map(|x| x.2));
        keys
    }

    /// The run `l` opens on: the top "needs you" run, else the first running one, else the first.
    fn closeup_pick(&self) -> Option<String> {
        let runs = self.closeup_runs();
        if let Some(n) = self.attn.needs.iter().find(|n| runs.contains(&n.target)) {
            return Some(n.target.clone());
        }
        let running = runs
            .iter()
            .find(|k| self.m.tracker.projects.values().flat_map(|p| p.runs.iter()).any(|r| r.path.to_string_lossy() == **k && r.status == Status::Running));
        running.or(runs.first()).cloned()
    }

    /// `l`: open the close-up (from any view: it shows over the Runs garden), or leave it.
    pub(super) fn closeup_toggle(&mut self) {
        if self.closeup.on() {
            self.closeup.close(&self.cv, self.t, self.calm);
            self.burst(FADE);
            return;
        }
        let fade = self.garden_visible();
        if !fade {
            self.switch(2);
        }
        match self.closeup_pick() {
            Some(k) => self.closeup_open(k, fade),
            None => self.flash("no runs to look at"),
        }
    }

    fn closeup_open(&mut self, key: String, fade: bool) {
        self.closeup.open(key, &self.cv, self.t, self.calm, fade);
        self.flash("look closer · ←/→ runs · l or esc back");
        if !self.calm {
            self.burst(FADE);
        }
    }

    /// `←`/`→`: the neighbouring run (crossfade).
    pub(super) fn closeup_step(&mut self, d: i32) {
        let runs = self.closeup_runs();
        if runs.is_empty() {
            return;
        }
        let i = self.closeup.key.as_ref().and_then(|k| runs.iter().position(|r| r == k)).unwrap_or(0) as i32;
        let j = (i + d).rem_euclid(runs.len() as i32) as usize;
        if Some(&runs[j]) != self.closeup.key.as_ref() {
            self.closeup.open(runs[j].clone(), &self.cv, self.t, self.calm, true);
            if !self.calm {
                self.burst(FADE);
            }
        }
    }

    /// Esc: leave the close-up (crossfade back). Returns false when it wasn't open.
    pub(super) fn closeup_esc(&mut self) -> bool {
        if !self.closeup.on() {
            return false;
        }
        self.closeup.close(&self.cv, self.t, self.calm);
        if !self.calm {
            self.burst(FADE);
        }
        true
    }

    /// After `!`: when what needs you is a run, look closer at it.
    pub(super) fn closeup_on_need(&mut self) {
        let Some(n) = self.attn.top().cloned() else { return };
        if !self.closeup_runs().contains(&n.target) {
            return;
        }
        if self.closeup.key.as_ref() != Some(&n.target) {
            self.closeup.open(n.target.clone(), &self.cv, self.t, self.calm, self.garden_visible());
        }
    }

    /// `ROOTOP_LOOK=<run label>` (debug, e.g. for `--record`): open on that run once it shows.
    pub(super) fn closeup_env(&mut self) {
        if !self.closeup.pending_checked {
            self.closeup.pending_checked = true;
            self.closeup.pending = std::env::var("ROOTOP_LOOK").ok().filter(|v| !v.is_empty());
        }
        // `label` opens at launch; `label@secs` opens that many seconds in, with its crossfade
        let Some(want) = self.closeup.pending.clone() else { return };
        let (label, at) = match want.split_once('@') {
            Some((l, a)) => (l.to_string(), a.parse::<f64>().ok()),
            None => (want.clone(), None),
        };
        if at.is_some_and(|a| self.t < a) {
            return;
        }
        let key = self.m.tracker.projects.values().flat_map(|p| p.runs.iter()).find(|r| r.label == label).map(|r| r.path.to_string_lossy().to_string());
        if let Some(k) = key {
            self.closeup.pending = None;
            self.closeup.open(k, &self.cv, self.t, self.calm || at.is_none(), at.is_some());
        }
    }
}

/// The row under the scene while the close-up is open: where you are and the keys.
pub(super) fn hint_row(p: &mut super::views::Pen, y: u16, app: &App) {
    let runs = app.closeup_runs();
    let i = app.closeup.key.as_ref().and_then(|k| runs.iter().position(|r| r == k)).map(|i| i + 1).unwrap_or(0);
    let proj = app
        .m
        .tracker
        .projects
        .iter()
        .find(|(_, pr)| pr.runs.iter().any(|r| Some(r.path.to_string_lossy().to_string()) == app.closeup.key))
        .map(|(n, _)| n.as_str())
        .unwrap_or("");
    let x = p.put(1, y, proj, BODY);
    let x = p.put(x, y, &format!("  run {i}/{}", runs.len()), DIM);
    p.put(x, y, "  ·  ←/→ next run  ·  l or esc back", FAINT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vine_height_is_monotonic_in_log_loss() {
        let losses: Vec<f32> = (0..60).map(|k| 0.08 + 2.0 * (-(k as f32) * 0.1).exp()).collect();
        let m = YMap::new(&losses, 4.0, 40.0, 50.0).unwrap();
        // lower loss is higher up (smaller y), strictly while inside the range
        let mut prev = f32::NEG_INFINITY;
        for l in [3.0f32, 2.0, 1.0, 0.5, 0.3, 0.2, 0.12, 0.09, 0.08] {
            let y = m.y(l);
            assert!(prev == f32::NEG_INFINITY || y <= prev, "{l}: {y} > {prev}");
            prev = y;
        }
        assert!(m.y(0.08) < m.y(0.5) && m.y(0.5) < m.y(2.0));
        // the start sits at the base, the best at the top, a spike above the start sinks below
        assert!((m.y(losses[1]) - 40.0).abs() < 1.0);
        assert!((m.y(0.08) - 4.0).abs() < 0.5);
        assert!(m.y(6.0) > 40.0 && m.y(6.0) <= 50.0);
        // equal steps in log loss are equal steps in height
        let (a, b, c) = (m.y(1.0), m.y(0.316_227_8), m.y(0.1));
        assert!(((a - b) - (b - c)).abs() < 0.01);
    }

    #[test]
    fn flat_curve_stays_flat() {
        let losses = vec![0.5f32; 30];
        let m = YMap::new(&losses, 0.0, 40.0, 50.0).unwrap();
        assert_eq!(m.y(0.5), 40.0);
        assert!(YMap::new(&[f32::NAN], 0.0, 40.0, 50.0).is_none());
    }

    /// `cargo test --release closeup_cost -- --ignored --nocapture`: µs per frame of the
    /// close-up against the garden it replaces, on the same canvas (a 200×55 kitty garden).
    #[test]
    #[ignore]
    fn closeup_cost() {
        use super::super::garden::Bed;
        use crate::progress::{ProjectRuns, push_loss_at};
        let mut tr = Tracker::new(vec![]);
        let mut pr = ProjectRuns::demo("demo-lab", "sweep a");
        let mut r = Run::demo("demo/0/lr4 s0", "lr4 s0", 5000.0, 1000.0);
        for k in 0..3600 {
            let t = 1000.0 + k as f64;
            r.done = k as f64;
            push_loss_at(&mut r, 0.1 + 2.0 * (-(k as f32) / 600.0).exp(), k as f64 / 5000.0, t);
        }
        let key = r.path.to_string_lossy().to_string();
        pr.runs.push(r);
        tr.projects.insert("demo-lab".into(), pr);
        let sp = Sprout { key: key.clone(), x: 10, i: 0.3, st: St::Run, frac: 0.7, lbfgs: false, health: Health::Good };
        let beds = vec![Bed { name: "demo-lab".into(), x0: 3, x1: 40, sprouts: vec![sp], ..Default::default() }];
        let mut cv = Canvas::new(400, 88);
        cv.pxc = 2;
        cv.pyr = 4;
        let mut garden = Garden::new();
        let mut cu = Closeup::default();
        let si = |t: f64| SceneIn {
            t,
            hour: 10.0,
            heat: 0.0,
            change_t: 0.0,
            mem: 0.0,
            disk: 0.3,
            disk_low: 0.0,
            cpu: 0.1,
            beds: &beds,
            weeds: [0.0; 3],
            right_x: 360,
            compact: false,
            fade: 1.0,
            season: Default::default(),
        };
        let n = 160;
        let t0 = std::time::Instant::now();
        for k in 0..n {
            garden.draw(&mut cv, &si(k as f64 / 16.0));
        }
        let g = t0.elapsed().as_secs_f64() / n as f64;
        let t0 = std::time::Instant::now();
        for k in 0..n {
            assert!(!cu.frame(&mut cv, &mut garden, &si(10.0 + k as f64 / 16.0), &tr, false));
        }
        let closed = t0.elapsed().as_secs_f64() / n as f64;
        cu.open(key, &cv, 20.0, true, false);
        let t0 = std::time::Instant::now();
        for k in 0..n {
            assert!(cu.frame(&mut cv, &mut garden, &si(20.0 + k as f64 / 16.0), &tr, false));
        }
        let open = t0.elapsed().as_secs_f64() / n as f64;
        eprintln!("garden {:.1} µs · close-up closed {:.2} µs · open {:.1} µs per frame", g * 1e6, closed * 1e6, open * 1e6);
    }

    #[test]
    fn vine_climbs_and_its_scales_hold_between_ticks() {
        let mut r = Run::demo("demo/0/lr4 s0", "lr4 s0", 1000.0, 1000.0);
        let feed = |r: &mut Run, k: i32| {
            r.done = k as f64;
            crate::progress::push_loss_at(r, 0.1 + 2.0 * (-(k as f32) / 40.0).exp(), k as f64 / 1000.0, 1000.0 + k as f64);
        };
        for k in 0..300 {
            feed(&mut r, k);
        }
        let mut cv = Canvas::new(400, 72);
        cv.pxc = 2;
        cv.pyr = 4;
        let mut cu = Closeup::default();
        cu.build(&cv, &r, 2, 0.0, true);
        let g = cu.geo.as_ref().unwrap();
        let (n0, spp0, lo0) = (g.ys.len(), g.spp, g.lo);
        // a falling loss climbs: never lower than a step before (rounding aside), and well up
        assert!(g.ys.windows(2).all(|w| w[1] <= w[0] + 0.01), "{:?}", g.ys);
        assert!(g.ys[n0 - 1] < g.ys[0] - 10.0);
        // the whole run fits, at the run's progress (30% of the way across)
        let room = (cv.w - 8 * cv.pxc - g.x0) as f32;
        assert!(((n0 as f32) / room - 0.3).abs() < 0.03, "{n0} of {room}");
        // a few more ticks at the same pace: the same scales, a longer vine
        for k in 300..304 {
            feed(&mut r, k);
        }
        cu.build(&cv, &r, 2, 1.0, true);
        let g = cu.geo.as_ref().unwrap();
        assert_eq!((g.spp, g.lo), (spp0, lo0));
        assert!(g.ys.len() > n0);
    }

    #[test]
    fn loss_and_trellis_labels() {
        assert_eq!(fmt_loss(0.01234), "0.0123");
        assert_eq!(fmt_loss(1.25), "1.25");
        assert_eq!(fmt_loss(f32::NAN), "NaN");
        assert_eq!(fmt_mark(0), "1");
        assert_eq!(fmt_mark(-2), "0.1");
        assert_eq!(fmt_mark(-1), "0.3");
        assert_eq!(fmt_mark(-3), "0.03");
    }
}
