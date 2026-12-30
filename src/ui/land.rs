//! The land behind the garden (A2 · Hearth Hill): how the garden's height is shared out
//! (soil, horizon, hills), the far range and the forested ridge, overlapping hills with slope
//! light and groves, a footpath, a far lake, meadow flowers and a lone tree, each only where
//! there is room. Every plane is mixed toward the sky's horizon colour (farther is hazier), so
//! the land follows the clock and the weather for free. All of it is static: the garden caches
//! it with the sky rows and rebuilds it only when its inputs change.
//!
//! Sizes are written in today's scene pixels times `k`, the scene density (`Canvas::density`,
//! 1 for now; an HD look would set 2).
use super::color::*;

/// The calendar season, of the hemisphere the machine is in. It tints the land (hills, crest and
/// far trees, the grass lip, and snow on edges) and picks what lies on it (`extras::year`),
/// never the Guardian's crown colours, which belong to the data.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Season {
    Spring,
    #[default]
    Summer,
    Autumn,
    Winter,
}

impl Season {
    /// The season of a month (0 = January), northern hemisphere.
    pub fn of_month(m: u32) -> Season {
        match m {
            2..=4 => Season::Spring,
            5..=7 => Season::Summer,
            8..=10 => Season::Autumn,
            _ => Season::Winter,
        }
    }
    /// The season at a unix time (local date). `ROOTOP_SEASON=winter|spring|summer|autumn`
    /// overrides it (for renders and checks).
    pub fn at(unix: f64) -> Season {
        if let Some(s) = Self::forced() {
            return s;
        }
        Self::of(local_date(unix).0, *SOUTH.get().unwrap_or(&false))
    }
    /// The season of a month (0 = January) in the north or, half a year away, in the south.
    fn of(mon0: u32, south: bool) -> Season {
        Self::of_month((mon0 + if south { 6 } else { 0 }) % 12)
    }
    pub fn now() -> Season {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
        Self::at(t)
    }
    pub(super) fn forced() -> Option<Season> {
        static F: std::sync::OnceLock<Option<Season>> = std::sync::OnceLock::new();
        *F.get_or_init(|| match std::env::var("ROOTOP_SEASON").unwrap_or_default().to_lowercase().as_str() {
            "spring" => Some(Season::Spring),
            "summer" => Some(Season::Summer),
            "autumn" | "fall" => Some(Season::Autumn),
            "winter" => Some(Season::Winter),
            _ => None,
        })
    }
    pub fn id(self) -> u32 {
        self as u32
    }
}

fn local_tm(unix: f64) -> libc::tm {
    let t = unix as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm
}
/// The local month (0 = January) and day of the month at a unix time.
pub fn local_date(unix: f64) -> (u32, u32) {
    let tm = local_tm(unix);
    (tm.tm_mon.clamp(0, 11) as u32, tm.tm_mday.clamp(1, 31) as u32)
}

/// Is this machine in the south? Set once by the app; unset (tests, `--scene`) = north.
static SOUTH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Whose seasons (`[garden] hemisphere`): "north", "south", or "auto", which reads it off the
/// time zone's summer time.
pub fn set_hemisphere(choice: &str) {
    // (the offsets on 15 January and 15 July of this year)
    let now = crate::tokens::util::now() as i64;
    let new_year = now - local_tm(now as f64).tm_yday as i64 * 86400;
    let off = |yday: i64| crate::tokens::util::utc_offset(new_year + yday * 86400);
    SOUTH.get_or_init(|| chosen(choice, off(14), off(195)));
}
#[cfg(test)]
pub fn hemisphere_is_set() -> bool {
    SOUTH.get().is_some()
}
fn chosen(choice: &str, jan: i64, jul: i64) -> bool {
    match choice {
        "north" => false,
        "south" => true,
        _ => south(jan, jul),
    }
}
/// Summer time (the larger UTC offset) in January: the south. With none it can't be told: north.
fn south(jan: i64, jul: i64) -> bool {
    jan > jul
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Hill,
    Grass,
    FarTree,
}

/// Tint a land colour for the season (never in the hellscape).
pub fn season_tint(c: Rgb, s: Season, kind: Kind) -> Rgb {
    match (s, kind) {
        (Season::Winter, Kind::Hill) => mix(c, hex(0xe8eef6), 0.55),
        (Season::Winter, Kind::Grass) => mix(c, hex(0xe8eef6), 0.75),
        (Season::Winter, Kind::FarTree) => mix(c, hex(0xe8eef6), 0.35),
        (Season::Autumn, Kind::Hill) => mix(c, hex(0xd8a24a), 0.22),
        (Season::Autumn, Kind::FarTree) => mix(sat(c, 1.3), hex(0xe8902a), 0.55),
        (Season::Spring, Kind::FarTree) => mix(c, hex(0xf4c0d1), 0.3),
        _ => c,
    }
}

/// Is a `w`×`h` px garden (at `pxc`×`pyr` px per cell) a portrait one? (cells are twice as tall
/// as wide: a tall, narrow panel)
pub fn is_portrait(w: i32, h: i32, pxc: i32, pyr: i32) -> bool {
    let (cw, ch) = (w as f32 / pxc.max(1) as f32, h as f32 / pyr.max(1) as f32 * 2.0);
    ch >= 0.75 * cw
}

/// One rolling hill: it rises on one side (alternating), overlaps the one behind it.
#[derive(Clone, Copy, Debug)]
pub struct Hill {
    pub base: f32,
    pub amp: f32,
    pub cx: f32,
    pub sig: f32,
    pub seed: f32,
    /// 0 far .. 1 nearest
    pub near: f32,
    /// haze: how much of the sky's horizon colour it takes
    pub depth: f32,
}

impl Hill {
    pub fn top(&self, x: f32, k: f32) -> f32 {
        let g = ((x - self.cx) / self.sig).powi(2);
        self.base - self.amp * (0.22 + 0.78 * (-g).exp()) - 1.2 * k * (x * 0.09 / k + self.seed).sin()
    }
}

/// How the garden's height is shared out.
#[derive(Clone, Debug)]
pub struct Land {
    /// scene density (px per today-px)
    pub k: f32,
    pub w: i32,
    pub h: i32,
    pub portrait: bool,
    /// soil rows below the ground line `gy`
    pub soil: i32,
    pub gy: i32,
    /// where the land meets the sky (about halfway down the air)
    pub horizon: i32,
    /// the far range's height above the horizon
    pub mh: f32,
    pub hills: Vec<Hill>,
}

/// Share the height out: soil about 15% (22% in portrait), never under 8 px; the horizon
/// halfway down the air (46% in portrait); one hill per ~24 px of land, at most 4.
pub fn layout(w: i32, h: i32, portrait: bool, k: i32) -> Land {
    let soil = ((h as f32 * if portrait { 0.22 } else { 0.15 }).round() as i32).max(8 * k.max(1));
    layout_at(w, h, h - soil, portrait, k)
}

/// The same sharing out above a given ground line (the Disk view's panel fits its own).
pub fn layout_at(w: i32, h: i32, gy: i32, portrait: bool, k: i32) -> Land {
    let kf = k.max(1) as f32;
    let soil = h - gy;
    let air = gy as f32;
    let horizon = gy - ((air * if portrait { 0.46 } else { 0.5 }).round() as i32).max(4 * k.max(1));
    let span = (gy - horizon) as f32;
    let n = ((span / (24.0 * kf)).round() as i32).clamp(1, 4) as usize;
    let mh = (4.0 * kf).max((horizon as f32 * 0.5).min(40.0 * kf));
    let wf = w as f32;
    let hills = (0..n)
        .map(|i| {
            let near = (i + 1) as f32 / n as f32;
            let base = horizon as f32 + span * near.powf(1.15);
            let cx = wf * (if i % 2 == 0 { 0.22 } else { 0.74 } + 0.08 * (hs(i as f32, 3.0) - 0.5));
            let sig = if portrait { wf * (0.45 + 0.1 * i as f32) } else { wf * (0.3 + 0.08 * i as f32) };
            let amp = if n > 1 { span / n as f32 * (1.1 + 0.6 * near) } else { span * 0.7 };
            Hill { base, amp, cx, sig, seed: 2.0 + i as f32 * 1.7, near, depth: 0.48 * (1.0 - near) + 0.08 }
        })
        .collect();
    Land { k: kf, w, h, portrait, soil, gy, horizon, mh, hills }
}

impl Land {
    /// The far range's top edge (rounded mountains, two-thirds lost in haze).
    pub fn far_top(&self, x: f32) -> f32 {
        let f = 0.03 / self.k;
        let v = (0.5 + 0.5 * (x * f + 1.0).cos()).powf(1.6) * 0.8 + 0.2 * (0.5 + 0.5 * (x * f * 2.3 + 1.0).sin());
        self.horizon as f32 + 2.0 * self.k - self.mh * v
    }
    /// The forested ridge in front of it.
    pub fn ridge_top(&self, x: f32) -> f32 {
        let f = 0.05 / self.k;
        let v = 0.55 + 0.3 * (x * f + 3.3).sin() + 0.15 * (x * f * 2.7 + 3.3 * 2.3).sin();
        self.horizon as f32 + 3.0 * self.k - self.mh * 0.42 * v
    }
    /// The hill the hellscape's volcano and flame wall take (the second one, or the only one).
    pub fn volcano_hill(&self) -> usize {
        1.min(self.hills.len().saturating_sub(1))
    }
    /// The volcano: its x, the crest it stands on, and its height.
    pub fn volcano(&self) -> (f32, f32, f32) {
        // (between the beds and the tree, where today's garden has always had it)
        let hl = &self.hills[self.volcano_hill()];
        let vc = (self.w as f32 * 0.72).round();
        let vh = 15.0 * self.fire_scale();
        (vc, hl.top(vc, self.k), vh)
    }
    /// How big the hellscape's set pieces are drawn (the volcano, the flame wall): with the far
    /// range's height, so they stay in proportion to the land in a big window.
    pub fn fire_scale(&self) -> f32 {
        (self.mh / 10.0).clamp(0.6, 1.8)
    }
    /// The volcano's skyline at x (its crater dips 2 px).
    pub fn volcano_top(&self, x: f32) -> f32 {
        let (vc, base, vh) = self.volcano();
        let d = (x - vc).abs();
        let mut h = (vh - d * 0.62).max(0.0);
        if d < 2.5 * self.k {
            h -= 2.0 * self.k;
        }
        let hl = &self.hills[self.volcano_hill()];
        (base.min(hl.top(x, self.k)) - h).round()
    }
}

pub fn hs(a: f32, b: f32) -> f32 {
    let x = ((a as f64) * 12.9898 + (b as f64) * 78.233).sin() * 43758.5453;
    (x - x.floor()) as f32
}
fn sm(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn sat(c: Rgb, k: f32) -> Rgb {
    let g = (c[0] + c[1] + c[2]) / 3.0;
    [g + (c[0] - g) * k, g + (c[1] - g) * k, g + (c[2] - g) * k]
}

/// Grading of a land material for the light: the time of day (phase weights dawn, day, dusk,
/// night, as the sky crossfades them), busy and sweaty warmth, a calm garden's extra colour,
/// the desert's yellow cast, then haze toward the sky's horizon colour by depth.
#[derive(Clone, Copy, Debug)]
pub struct Grade {
    pub w: [f32; 4],
    pub warm: f32,
    pub calm: f32,
    pub desert: f32,
    pub bot: Rgb,
}

impl Grade {
    pub fn g(&self, c: Rgb, depth: f32) -> Rgb {
        let [wa, wd, wk, wn] = self.w;
        let mut o = [0.0f32; 3];
        let dawn = {
            let m = mix(c, hex(0xC9A0C8), 0.16);
            [m[0] * 0.95, m[1] * 0.9, m[2] * 0.95]
        };
        let dusk = mix([c[0], c[1] * 0.8, c[2] * 0.82], hex(0x6a3a6a), 0.16);
        let night = mix([c[0] * 0.5, c[1] * 0.58, c[2] * 0.85], hex(0x0e1430), 0.42);
        for i in 0..3 {
            o[i] = dawn[i] * wa + c[i] * wd + dusk[i] * wk + night[i] * wn;
        }
        let mut o = mix(o, hex(0xD98A40), 0.16 * self.warm);
        if self.calm > 0.0 {
            o = sat(o, 1.0 + 0.06 * self.calm);
        }
        o = mix(o, YEL, 0.1 * self.desert);
        mix(o, self.bot, depth)
    }
    /// A moonlit colour with the machine's heat and the drought in it (as `g` tints the rest).
    fn weather(&self, c: Rgb) -> Rgb {
        mix(mix(c, hex(0xD98A40), 0.16 * self.warm), YEL, 0.1 * self.desert)
    }
    /// The land by moonlight. Graded straight, the night's land came out a flat pale grey (snow
    /// worst of all); now each plane is a deep blue of its own, the near ones darker, and `c`
    /// only says where it is lighter or darker than its plane's own colour `of`, so slopes,
    /// groves and snow keep their shapes. `near`: 0 at the horizon, 1 at the garden.
    pub fn moon(&self, c: Rgb, of: Rgb, near: f32, snow: bool) -> Rgb {
        let wn = self.w[3];
        if wn <= 0.0 {
            return c;
        }
        let luma = |c: Rgb| (c[0] * 0.3 + c[1] * 0.55 + c[2] * 0.15) / 255.0;
        let plane = mix(hex(if snow { 0x46589a } else { 0x36497f }), hex(if snow { 0x1f2d60 } else { 0x15234a }), near);
        // (a breath of its own colour, so green hills are not snowy ones)
        let plane = mix(plane, sat(mix(of, plane, 0.5), 1.2), if snow { 0.0 } else { 0.1 });
        let d = (luma(c) - luma(of)) * 3.4;
        let lit = if d > 0.0 { mix(plane, hex(0x9db2f2), d.min(0.7)) } else { mix(plane, hex(0x0b1230), (-d).min(0.75)) };
        mix(c, self.weather(lit), wn)
    }
    /// The night share of the light (for glows that only show after dark).
    pub fn night(&self) -> f32 {
        self.w[3]
    }
}

/// The exact colour the 256-colour palette shows for `c` (no dither: a flat fill).
pub fn snap256(c: Rgb) -> Rgb {
    let i = nearest256(c, 0.0);
    if i >= 232 {
        let v = 8.0 + (i - 232) as f32 * 10.0;
        return [v, v, v];
    }
    const CUBE: [f32; 6] = [0.0, 95.0, 135.0, 175.0, 215.0, 255.0];
    let j = (i - 16) as usize;
    [CUBE[j / 36], CUBE[(j / 6) % 6], CUBE[j % 6]]
}

/// A static layer the size of the air (rows 0..gy), set pixel by pixel.
pub struct Layer {
    pub w: i32,
    pub h: i32,
    pub px: Vec<Option<Rgb>>,
}
impl Layer {
    pub fn new(w: i32, h: i32) -> Self {
        Layer { w, h, px: vec![None; (w.max(0) * h.max(0)) as usize] }
    }
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = Some(c);
        }
    }
    /// Blend over what this layer already holds there (nothing yet: `under`).
    fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f32, under: Rgb) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = (y * self.w + x) as usize;
            let b = self.px[i].unwrap_or(under);
            self.px[i] = Some(mix(b, c, a));
        }
    }
    fn disc(&mut self, cx: f32, cy: f32, r: f32, c: Rgb) {
        for y in (cy - r - 1.0).floor() as i32..=(cy + r + 1.0).ceil() as i32 {
            for x in (cx - r - 1.0).floor() as i32..=(cx + r + 1.0).ceil() as i32 {
                if (x as f32 - cx).hypot(y as f32 - cy) <= r {
                    self.set(x, y, c);
                }
            }
        }
    }
}

/// What the land builder needs besides the layout.
pub struct Look<'a> {
    pub grade: Grade,
    pub season: Season,
    /// the sun's (or moon's) x: slopes facing it are lit, and the light fades out right under it
    pub sun_x: f32,
    /// 256 colours: each hill one flat colour (smooth light would band into patches)
    pub flat: bool,
    /// where the footpath leaves the garden (between the last bed and the tree)
    pub gate: f32,
    /// the trunk's x and the crown's width (groves keep clear of the tree; the lake's size)
    pub tree_x: f32,
    pub crown_w: f32,
    /// the sky colour of a row (for the far cloud streaks)
    pub sky: &'a dyn Fn(i32) -> Rgb,
    /// clouds and the path, lake and flowers are left out (the hellscape covers the land)
    pub quiet: bool,
    /// what the far trees wear (`None`: the season only tints them)
    pub dress: Option<super::extras::year::Dress>,
}

/// The far planes (cover 1: far range and forested ridge), the near planes (cover 2: hills,
/// groves, path, lake, flowers, the lone tree) and the far cloud streaks (drawn on the sky rows).
pub struct Planes {
    pub far: Layer,
    pub near: Layer,
    pub streaks: Layer,
}

/// The hills by moonlight: each is folded into rounded shoulders, one before the other, and every
/// shoulder is drawn in a few clear tones: a bright crest, a lit face toward the moon, and a dark
/// hollow where it goes down behind the next. (By day the hills are smooth; at night smooth ones
/// were one flat blue.)
struct Folds {
    k: f32,
    moon_x: f32,
    /// crest, lit, mid, base, hollow: at the horizon and at the garden
    tones: [[Rgb; 5]; 2],
}

impl Folds {
    fn new(land: &Land, lk: &Look) -> Folds {
        let far = [0x93a6e6, 0x6478be, 0x4f61a4, 0x3d4d8c, 0x2c3a72];
        let near = [0x8295da, 0x5064ae, 0x394a8e, 0x273570, 0x17224c];
        // (snow is brighter where the moon lies on it; grass keeps a breath of its green)
        let (own, how) = if lk.season == Season::Winter { (hex(0xc2d0fa), [0.35, 0.22, 0.1, 0.0, 0.0]) } else { (hex(0x2a6a78), [0.1, 0.16, 0.2, 0.2, 0.12]) };
        let set = |t: [u32; 5]| std::array::from_fn(|i| lk.grade.weather(mix(hex(t[i]), own, how[i])));
        Folds { k: land.k, moon_x: lk.sun_x, tones: [set(far), set(near)] }
    }
    /// How far apart this hill's shoulders lie.
    fn step(&self, hl: &Hill) -> f32 {
        (10.0 + 5.0 * hl.near) * self.k
    }
    /// The top of shoulder `j` of hill `i` (0: the hill's own crest).
    fn top(&self, i: usize, hl: &Hill, j: i32, x: f32) -> f32 {
        if j == 0 {
            return hl.top(x, self.k);
        }
        let (fj, seed) = (j as f32, i as f32 * 7.3 + j as f32 * 3.1);
        let u = x / self.k;
        // round knolls that meet in creases, no two alike
        let u = u + 9.0 * (u * 0.031 + seed).sin();
        let wide = 0.030 + 0.016 * hs(fj, i as f32 + 0.5);
        let knoll = (u * wide + seed).sin().abs() * (0.75 + 0.25 * (u * 0.017 + seed * 2.0).sin());
        hl.top(x, self.k) + self.step(hl) * (fj + 0.4 - 0.85 * knoll)
    }
    /// The shoulders of hill `i` at `x`, down to `y1`: where each begins, and how far it is turned
    /// to the moon (neither way right under it).
    fn column(&self, i: usize, hl: &Hill, x: f32, y1: i32) -> Vec<(i32, f32)> {
        let h = 2.0 * self.k;
        let side = (if self.moon_x > x { 1.0 } else { -1.0 }) * sm(0.0, 30.0 * self.k, (self.moon_x - x).abs());
        let n = ((y1 as f32 - hl.top(x, self.k)) / self.step(hl) + 1.0).max(0.0) as i32;
        (0..=n)
            .map(|j| {
                let slope = (self.top(i, hl, j, x + h) - self.top(i, hl, j, x - h)) / (2.0 * h);
                (self.top(i, hl, j, x).round() as i32, (side * slope).clamp(-0.7, 0.7))
            })
            .collect()
    }
    /// The colour at (`x`, `y`), in a hill whose shoulders there are `col`.
    fn at(&self, hl: &Hill, col: &[(i32, f32)], x: f32, y: i32) -> Rgb {
        let (j, &(top, face)) = col.iter().enumerate().rev().find(|(_, q)| y >= q.0).unwrap_or((0, &(y, 0.0)));
        let d = (y - top) as f32 / self.step(hl);
        // (the edges between tones wander a little)
        let (u, v) = (x / self.k, y as f32 / self.k);
        let wander = 0.1 * (u * 0.23 + v * 0.11 + j as f32).sin() * (u * 0.07 - v * 0.31).sin();
        let light = 0.6 + 0.75 * face - 0.62 * d + wander;
        let tone = if ((y - top) as f32) < self.k {
            if light > 0.4 { 0 } else { 2 }
        } else if light > 0.6 {
            1
        } else if light > 0.36 {
            2
        } else if light > 0.08 {
            3
        } else {
            4
        };
        mix(self.tones[0][tone], self.tones[1][tone], hl.near)
    }
}

/// A far tree without its leaves, in the place of a round one of radius `r`: a trunk and two forks
/// with snow on them. One too small for a trunk is a low thicket with a white top in half blocks;
/// on a finer grid that is a stray speck, so there it is bare to nothing.
#[allow(clippy::too_many_arguments)]
fn bare_tree(near: &mut Layer, k: f32, x: f32, y: f32, r: f32, twig: Rgb, thicket: Rgb, snow: Rgb) {
    if r < 2.2 * k {
        if k > 1.0 {
            return;
        }
        let (r, y) = ((r - k).max(k), y + 0.6 * k);
        near.disc(x, y, r, thicket);
        // (snow lies only where there is thicket under it, never out over the edge)
        for px in (x - r).ceil() as i32..=(x + r).floor() as i32 {
            let rise = (r * r - (px as f32 - x).powi(2)).max(0.0).sqrt();
            let (top, foot) = ((y - rise).ceil() as i32, (y + rise).floor() as i32);
            if foot - top >= k as i32 {
                near.set(px, top, snow);
            }
        }
        return;
    }
    let (cx, foot) = (x.round() as i32, (y + r).round() as i32);
    let tall = (2.0 * r).round() as i32;
    let fork = (tall as f32 * 0.4).round() as i32;
    for dy in 0..=tall {
        near.set(cx, foot - dy, twig);
    }
    for (side, up) in [(-1, 0), (1, 1)] {
        let n = tall - fork - up;
        for q in 1..=(n * 2 / 3).max(1) {
            near.set(cx + side * q, foot - fork - up - q, twig);
        }
        let q = (n * 2 / 3).max(1);
        near.set(cx + side * q, foot - fork - up - q - 1, snow);
    }
    near.set(cx, foot - tall - 1, snow);
}

pub fn build(land: &Land, lk: &Look) -> Planes {
    let (w, gy) = (land.w, land.gy);
    let k = land.k;
    let wf = w as f32;
    let g = &lk.grade;
    let flat = |c: Rgb| if lk.flat { snap256(c) } else { c };
    let snowy = lk.season == Season::Winter;
    let night = g.night();
    let mut far = Layer::new(w, gy);
    let mut near = Layer::new(w, gy);
    let mut streaks = Layer::new(w, gy);
    let horizon = land.horizon as f32;
    let sky_h = horizon;
    // ---- far cloud streaks: flat, barely there, near the horizon (their count follows the sky)
    if !lk.quiet {
        let night = g.night();
        let bot = g.bot;
        let cc = mix(mix(WHITE, bot, 0.2), mix(hex(0x3a4070), bot, 0.3), night);
        let n = ((wf * sky_h / 2600.0 / (k * k)) as i32).clamp(1, 12);
        for i in 0..n {
            let fi = i as f32;
            let x = hs(fi, 4.4) * wf;
            let y = (horizon - 4.0 * k - hs(fi, 6.1) * sky_h * 0.25).round();
            let len = ((8.0 + hs(fi, 2.0) * 14.0) * k) as i32;
            for j in 0..len {
                let xi = (x + j as f32).round() as i32;
                streaks.blend(xi, y as i32, cc, 0.25, (lk.sky)(y as i32));
                if (2.0 * k) < j as f32 && (j as f32) < 10.0 * k {
                    streaks.blend(xi + (2.0 * k) as i32, y as i32 - 1, cc, 0.2, (lk.sky)(y as i32 - 1));
                }
            }
        }
    }
    // ---- the far range (snow on its peaks) and the forested ridge before it
    let far_d = season_tint(g.g(hex(0x5a78a8), 0.6), lk.season, Kind::Hill);
    let ridge_d = season_tint(g.g(hex(0x3f6a5a), 0.5), lk.season, Kind::Hill);
    let far_c = flat(g.moon(far_d, far_d, 0.0, snowy));
    let snow = flat(g.moon(g.g(hex(0xf2f6fb), 0.45), far_d, 0.0, snowy));
    let ridge_c = flat(g.moon(ridge_d, ridge_d, 0.3, snowy));
    let ridge_hi = flat(g.moon(mix(ridge_d, WHITE, 0.08 + 0.1 * night), ridge_d, 0.3, snowy));
    let ridge_dk = flat(g.moon(mix(ridge_d, BLACK, 0.06 + 0.12 * night), ridge_d, 0.3, snowy));
    for x in 0..w {
        let xf = x as f32;
        let t = land.far_top(xf).round() as i32;
        for y in t.max(0)..gy {
            let peak = (y - t) < (2.0 * k) as i32 && (t as f32) < horizon - land.mh * 0.55;
            far.set(x, y, if peak { snow } else { far_c });
        }
        let t = land.ridge_top(xf).round() as i32;
        for y in t.max(0)..gy {
            far.set(x, y, if y == t { ridge_hi } else { ridge_c });
        }
    }
    // the forest along the ridge: tiny round tops on its edge
    let mut x = 2.0;
    while x < wf {
        far.disc(x, land.ridge_top(x) + 0.5 * k, 1.2 * k, ridge_dk);
        x += (2.0 + hs(x, 5.0) * 3.0) * k;
    }
    // ---- the hills, far to near: each lit on its sun-facing slope (fading out under the sun),
    // a few groves on each, the footpath winding back to the horizon through them
    let n = land.hills.len();
    let span = (gy as f32 - horizon).max(1.0);
    let far_x = wf * if land.portrait { 0.3 } else { 0.42 };
    let path_on = n >= 2 && !lk.quiet;
    let path_at = |y: f32| -> (f32, f32) {
        let kk = ((y - horizon) / span).clamp(0.0, 1.0);
        let x = far_x + (lk.gate - far_x) * kk.powf(1.6) + (kk * 7.0).sin() * wf * 0.05 * (1.0 - kk * 0.5);
        (x, (0.4 + 3.2 * kk.powf(1.5)) * k)
    };
    let folds = if night > 0.0 && !lk.flat { Some(Folds::new(land, lk)) } else { None };
    const GREENS: [u32; 4] = [0x5e8a58, 0x6a9a50, 0x587f4c, 0x72a052];
    for (i, hl) in land.hills.iter().enumerate() {
        let green = hex(GREENS[i % 4]);
        let dep = hl.depth;
        let day = season_tint(g.g(green, dep), lk.season, Kind::Hill);
        // (by moonlight the slopes are lit and shaded more, and the crest catches the moon)
        let moon = |c: Rgb| g.moon(c, day, 0.35 + 0.65 * hl.near, snowy);
        let col = moon(day);
        let lit_c = moon(mix(day, mix(g.g(hex(0xd8ecc0), dep), WHITE, 0.7 * night), 0.18));
        let shade_c = moon(mix(day, g.g(hex(0x2a4a36), dep), 0.14 + 0.26 * night));
        let crest = moon(mix(day, WHITE, 0.06 + 0.14 * night));
        let crest_lit = moon(mix(day, WHITE, 0.12 + 0.24 * night));
        let (fcol, ftop) = (flat(col), flat(moon(mix(day, WHITE, 0.1 + 0.1 * night))));
        for x in 0..w {
            let xf = x as f32;
            let top = hl.top(xf, k);
            let t = top.round() as i32;
            let slope = (hl.top(xf + 6.0 * k, k) - hl.top(xf - 6.0 * k, k)) / (12.0 * k);
            let face = (if lk.sun_x > xf { slope } else { -slope }) * sm(0.0, 30.0 * k, (lk.sun_x - xf).abs());
            let kk = sm(0.05, 0.5, face.abs());
            // (down to where a nearer hill covers this one)
            let y1 = land.hills[i + 1..].iter().map(|h| h.top(xf, k).round() as i32).min().unwrap_or(gy);
            let col_at = folds.as_ref().map(|f| (f, f.column(i, hl, xf, y1)));
            for y in t.max(0)..gy {
                let c = if lk.flat {
                    if y == t { ftop } else { fcol }
                } else if y == t {
                    mix(crest, crest_lit, if face > 0.0 { kk } else { 0.0 })
                } else if face > 0.0 {
                    mix(col, lit_c, kk * if (y - t) < (8.0 * k) as i32 { 1.0 } else { 0.55 })
                } else {
                    mix(col, shade_c, kk)
                };
                let c = match &col_at {
                    Some((f, col)) if y < y1 => mix(c, f.at(hl, col, xf, y), night),
                    _ => c,
                };
                near.set(x, y, c);
            }
        }
        // groves of 3-7 round trees, bigger on nearer hills (the Guardian's own species far off)
        let wood = season_tint(g.g(hex(0x3e6c44), dep * 0.9), lk.season, Kind::FarTree);
        // (dark against the moonlit hill, whatever the season)
        let grove = |c: Rgb| g.moon(mix(c, BLACK, 0.1 * night), mix(wood, day, 0.35 * night), 0.75 + 0.25 * hl.near, false);
        let tcol = flat(grove(wood));
        let thi = flat(grove(mix(wood, WHITE, 0.22 + 0.15 * night)));
        let tdk = flat(grove(mix(wood, BLACK, 0.22)));
        let tlit = flat(grove(mix(wood, WHITE, 0.1 + 0.1 * night)));
        // (dressed, the far trees blossom, turn and go bare one by one: `year::turned`)
        let coat = |s: Season| {
            use super::extras::year::{LILAC, LILAC_DK, RUSSET, RUSSET_DK, RUSSET_LT};
            let green = g.g(hex(0x3e6c44), dep * 0.9);
            let c = |c: Rgb, k: f32| mix(green, g.g(c, dep * 0.9), k);
            // (by moonlight only light and dark are left of a colour: blossom and russet keep a
            // breath of their own, or every season's trees are the same dark blobs)
            let own = |t: [Rgb; 4], c: [Rgb; 4]| -> [Rgb; 4] { std::array::from_fn(|i| flat(mix(grove(t[i]), c[i], 0.34 * night))) };
            // body, highlight, underside, lit cap
            match s {
                Season::Spring => own([c(LILAC, 0.65), c(LILAC, 1.0), c(LILAC_DK, 0.35), c(LILAC, 0.85)], [LILAC_DK, LILAC, LILAC_DK, LILAC]),
                Season::Autumn => own([c(RUSSET, 0.6), c(RUSSET_LT, 1.0), c(RUSSET_DK, 0.75), c(RUSSET_LT, 0.7)], [RUSSET, RUSSET_LT, RUSSET_DK, RUSSET_LT]),
                _ => [green, mix(green, WHITE, 0.22 + 0.15 * night), mix(green, BLACK, 0.22), mix(green, WHITE, 0.1 + 0.1 * night)].map(|c| flat(grove(c))),
            }
        };
        let season_coats = lk.dress.map(|d| {
            // (one that hasn't turned yet is still green; in winter it still has autumn's leaves)
            let before = if d.season == Season::Winter { Season::Autumn } else { Season::Summer };
            (d, coat(before), coat(d.season))
        });
        let coat_of = |tree: usize| -> Option<[Rgb; 4]> {
            match season_coats {
                None => Some([tcol, thi, tdk, tlit]),
                Some((d, before, _)) if !super::extras::year::turned(tree, d.step) => Some(before),
                Some((d, ..)) if d.season == Season::Winter => None, // bare
                Some((_, _, now)) => Some(now),
            }
        };
        let twig = flat(grove(g.g(super::extras::year::BARK, dep * 0.9)));
        let twigs = flat(mix(grove(g.g(super::extras::year::BARK, dep * 0.9)), col, 0.4));
        // (at night the moon lights the snow: weighed against the pale hill it came out black)
        let cap = flat(mix(g.g(super::extras::year::SNOW, dep * 0.6), g.weather(mix(col, hex(0x9db2f2), 0.8)), night));
        // (bigger on nearer hills, and smaller in a short land, where they would crowd the beds)
        let r0 = (0.9 + 2.8 * hl.near) * k * (span / (60.0 * k)).clamp(0.4, 1.0);
        let groves = 2 + if wf > 300.0 * k { 1 } else { 0 };
        for gi in 0..groves {
            let gx = wf * hs((gi + i * 7) as f32, 5.3);
            if i == n - 1 && (gx - lk.tree_x).abs() < lk.crown_w * 0.6 {
                continue;
            }
            let m = 3 + (hs(gi as f32, (i + 1) as f32) * 5.0) as usize;
            for j in 0..m {
                let jf = j as f32;
                let x = gx + (jf - m as f32 / 2.0) * r0 * 1.5 + hs(jf, gi as f32) * r0;
                let r = r0 * (0.7 + 0.6 * hs(x, i as f32));
                let y = hl.top(x, k) - r * 0.5 + 0.6 + if j % 2 == 1 { hs(jf, 9.0) * r0 } else { 0.0 };
                let Some([tcol, thi, tdk, tlit]) = coat_of(i * 64 + gi * 8 + j) else {
                    bare_tree(&mut near, k, x, y, r, twig, twigs, cap);
                    continue;
                };
                near.disc(x, y, r, tcol);
                if r > 2.2 * k {
                    // round: a lit cap at the top left, a shaded underside at the bottom right
                    near.disc(x - r * 0.3, y - r * 0.35, r * 0.5, tlit);
                    near.disc(x + r * 0.35, y + r * 0.4, r * 0.45, tdk);
                }
                near.set((x - r * 0.4).round() as i32, (y - r * 0.5).round() as i32, thi);
            }
        }
        // a lone tree on the nearest crest
        if i == n - 1 && n >= 2 {
            let lx = (wf * if land.portrait { 0.12 } else { 0.08 }).round();
            let ly = hl.top(lx, k);
            let bark = flat(mix(g.g(hex(0x5a463a), dep), hex(0x10162e), 0.5 * night));
            for kk in 0..(r0 * 1.2) as i32 {
                for q in 0..k as i32 {
                    near.set(lx as i32 + q, (ly - kk as f32).round() as i32, bark);
                }
            }
            match coat_of(i * 64 + 63) {
                Some([tcol, thi, ..]) => {
                    near.disc(lx, ly - r0 * 2.0, r0 * 1.3, tcol);
                    near.set((lx - r0 * 0.5).round() as i32, (ly - r0 * 2.6).round() as i32, thi);
                }
                None => bare_tree(&mut near, k, lx, ly - r0 * 1.8, r0 * 1.3, bark, twigs, cap),
            }
        }
        // the footpath, where this hill shows (nearer hills cover it in turn)
        if path_on {
            // (by night a pale ribbon, not a dark crack)
            let pc = flat(mix(g.g(mix(hex(0xc8b48a), green, 0.25), dep * 0.8), mix(col, hex(0xb4c4f4), 0.5), night));
            let y0 = (hl.base - hl.amp - 2.0 * k).max(horizon) as i32;
            for y in y0..gy {
                let (px, pw) = path_at(y as f32);
                let (xa, xb) = ((px - pw / 2.0).round() as i32, (px + pw / 2.0).round() as i32);
                for x in xa..=xb.max(xa) {
                    if y > hl.top(x as f32, k).round() as i32 {
                        near.set(x, y, pc);
                    }
                }
            }
        }
        // a far lake in tall gardens: it catches the sky
        if i == 0 && n >= 3 && !lk.quiet {
            let lx0 = wf * 0.08;
            let lx1 = lx0 + (wf * 0.28).min(lk.crown_w * 0.8);
            let ly = hl.top((lx0 + lx1) / 2.0, k) + 2.0 * k;
            for y in ly as i32..(ly + 3.0 * k) as i32 {
                let dy = y as f32 - ly;
                for x in (lx0 + dy * 3.0) as i32..(lx1 - dy * 4.0) as i32 {
                    if (y as f32) > hl.top(x as f32, k) + k {
                        let mut c = mix(mix(g.bot, hex(0x5a78c4), 0.7 * night), g.g(hex(0x2b5a6a), 0.0), 0.2 + 0.12 * dy / k);
                        if y == ly as i32 + 1 && hs((x / 2) as f32, y as f32) < 0.3 {
                            c = mix(c, WHITE, 0.35);
                        }
                        near.set(x, y, flat(c));
                    }
                }
            }
        }
        // meadow flowers in the nearest hill
        if i == n - 1 && n >= 2 && !lk.quiet && lk.season != Season::Winter {
            let fl = [hex(0xf4c0d1), hex(0xfbeaf0), hex(0xfac775)];
            for j in 0..(wf / 6.0 / k) as i32 {
                let jf = j as f32;
                let fx = hs(jf, 1.9) * wf;
                let top = hl.top(fx, k);
                let fy = top + 2.0 * k + hs(jf, 4.2) * (gy as f32 - top - 3.0 * k);
                if fy < gy as f32 - k {
                    near.set(fx.round() as i32, fy.round() as i32, flat(g.g(fl[j as usize % 3], dep * 0.6)));
                }
            }
        }
    }
    Planes { far, near, streaks }
}

/// The hellscape's land: every plane a black ridge lit crimson along its top, hazed toward the
/// burning horizon by depth. Returns each pixel's cover: 1 the far planes (and the hills
/// behind the volcano's), 2 the volcano's hill and nearer ones (the flame wall burns behind
/// them), 3 the volcano (its smoke rises behind it). `px` is the hell canvas (w × gy).
pub fn hell(land: &Land, px: &mut [Rgb], cover: &mut [u8], haze: Rgb) {
    let (w, gy) = (land.w, land.gy);
    let k = land.k;
    let tone = |c: Rgb, depth: f32| mix(c, haze, depth);
    let mut put = |x: i32, y: i32, c: Rgb, cv: u8| {
        if x >= 0 && y >= 0 && x < w && y < gy {
            let i = (y * w + x) as usize;
            px[i] = c;
            cover[i] = cv;
        }
    };
    let plane = |top: f32, y: i32, depth: f32| -> Rgb {
        let t = top.round() as i32;
        tone(
            if y == t {
                hex(0x6a1a18)
            } else if y == t + 1 {
                hex(0x3a0c12)
            } else {
                hex(0x24070c)
            },
            depth,
        )
    };
    for x in 0..w {
        let xf = x as f32;
        let t = land.far_top(xf);
        for y in (t.round() as i32).max(0)..gy {
            put(x, y, plane(t, y, 0.45), 1);
        }
        let t = land.ridge_top(xf);
        for y in (t.round() as i32).max(0)..gy {
            put(x, y, plane(t, y, 0.35), 1);
        }
    }
    let v = land.volcano_hill();
    for (i, hl) in land.hills.iter().enumerate() {
        for x in 0..w {
            let t = hl.top(x as f32, k);
            for y in (t.round() as i32).max(0)..gy {
                put(x, y, plane(t, y, hl.depth * 0.55), if i < v { 1 } else { 2 });
            }
        }
    }
    // the volcano: a cone on the crest of its hill
    let (vc, _, vh) = land.volcano();
    let hl = land.hills[v];
    for x in (vc - vh / 0.62 - 1.0) as i32..=(vc + vh / 0.62 + 1.0) as i32 {
        let top = land.volcano_top(x as f32).round() as i32;
        let floor = hl.top(x as f32, k).round() as i32;
        for y in top.max(0)..=floor {
            put(x, y, if y == top { hex(0x5c1818) } else { hex(0x1a0608) }, 3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The land of a 128-column window, all night or all day.
    fn hills(season: Season, night: bool) -> (Land, Planes) {
        dressed(season, None, night)
    }
    fn dressed(season: Season, step: Option<u8>, night: bool) -> (Land, Planes) {
        let w = if night { [0.0, 0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0, 0.0] };
        let grade = Grade { w, warm: 0.0, calm: 0.0, desert: 0.0, bot: hex(if night { 0x2a2f6a } else { 0xbfe0f4 }) };
        let land = layout_at(256, 157, 133, false, 1);
        let sky = |_: i32| hex(0x101840);
        let dress = step.map(|step| crate::ui::extras::year::Dress { season, step });
        let lk = Look { grade, season, sun_x: 90.0, flat: false, gate: 190.0, tree_x: 230.0, crown_w: 60.0, sky: &sky, quiet: true, dress };
        let p = build(&land, &lk);
        (land, p)
    }

    #[test]
    fn the_south_is_half_a_year_away() {
        assert!(south(39600, 36000), "Sydney: summer time in January");
        assert!(!south(3600, 7200), "Berlin: in July");
        assert!(!south(0, 0), "UTC tells nothing");
        for m in 0..12 {
            assert_eq!(Season::of(m, false), Season::of_month(m));
            assert_eq!(Season::of(m, true), Season::of_month((m + 6) % 12));
        }
        assert_eq!(Season::of(11, true), Season::Summer, "a December in Sydney");
        assert_eq!(Season::of(6, true), Season::Winter);
        for (jan, jul) in [(39600, 36000), (3600, 7200)] {
            assert_eq!(["auto", "north", "south"].map(|c| chosen(c, jan, jul)), [jan > jul, false, true]);
        }
    }

    /// The far trees wear the season: they blossom, turn and go bare one by one, and by moonlight
    /// the snow on bare ones is lighter than the hill behind (it came out black).
    #[test]
    fn the_far_trees_wear_the_season() {
        let luma = |c: Rgb| c[0] * 0.3 + c[1] * 0.55 + c[2] * 0.15;
        for season in [Season::Spring, Season::Summer, Season::Autumn, Season::Winter] {
            for night in [false, true] {
                // (px that differ between two lands of the same season: only the trees)
                let near = |step| dressed(season, step, night).1.near.px;
                let apart = |a: &[Option<Rgb>], b: &[Option<Rgb>]| a.iter().zip(b).filter(|(p, q)| p != q).count();
                let (none, few, full) = (near(None), near(Some(0)), near(Some(3)));
                if season == Season::Summer {
                    assert_eq!(apart(&few, &full), 0, "summer's trees are green from the start");
                    continue;
                }
                assert!(apart(&few, &full) >= 20, "{season:?}: no tree turns");
                assert!(apart(&none, &full) >= 20, "{season:?}: no coat");
            }
        }
        // by day only the snow on bare twigs is as white as this
        let near = |step, night| dressed(Season::Winter, step, night).1.near.px;
        let white = |px: &[Option<Rgb>]| (0..px.len()).filter(|&i| px[i].is_some_and(|c| luma(c) > 232.0)).collect::<Vec<_>>();
        let (none, caps) = (white(&near(None, false)), white(&near(Some(3), false)));
        assert!(none.is_empty() && caps.len() >= 6, "no bare trees: {} px of snow, then {}", none.len(), caps.len());
        // and the same px by moonlight
        let night = near(Some(3), true);
        let hill = night.iter().flatten().map(|c| luma(*c)).sum::<f32>() / night.iter().flatten().count() as f32;
        for l in caps.iter().filter_map(|&i| night[i]).map(luma) {
            assert!(l > hill + 20.0, "snow of luma {l:.0} on a hill of {hill:.0}");
        }
    }

    /// The snow on a small thicket never hangs out over its edge, into the air.
    #[test]
    fn snow_lies_on_the_thicket_under_it() {
        let (twig, thicket, snow) = ([1.0; 3], [2.0; 3], [3.0; 3]);
        for k in [1.0, 2.0] {
            for n in 0..60 {
                // (on the finer grid nothing is drawn where there is no room for a trunk)
                let none = k > 1.0;
                let mut l = Layer::new(40, 40);
                bare_tree(&mut l, k, 20.0 + n as f32 * 0.13, 20.0 + n as f32 * 0.31, (0.6 + n as f32 * 0.02) * k, twig, thicket, snow);
                assert_eq!(l.px.contains(&Some(thicket)), !none, "thicket at {k}");
                assert!(!none || l.px.iter().all(|p| p.is_none()), "a speck");
                for i in 0..l.px.len() - 40 {
                    assert!(l.px[i] != Some(snow) || l.px[i + 40].is_some(), "snow in the air");
                }
            }
        }
    }

    /// By moonlight the hills are deep blue in every season (snow came out a pale grey), and not
    /// one flat blue: there is bright crest, lit slope and dark hollow in them.
    #[test]
    fn the_night_hills_are_deep_blue_and_folded() {
        for season in [Season::Spring, Season::Summer, Season::Autumn, Season::Winter] {
            let (land, p) = hills(season, true);
            let luma = |c: &Rgb| c[0] * 0.3 + c[1] * 0.55 + c[2] * 0.15;
            let top = (land.hills[0].base as i32 * land.w) as usize;
            let px: Vec<&Rgb> = p.near.px[top..].iter().flatten().collect();
            let n = px.len() as f32;
            assert!(n > 5000.0, "{season:?}: {n} px of hill");
            let mean = px.iter().map(|c| luma(c)).sum::<f32>() / n;
            assert!(mean < 95.0, "{season:?}: a pale night, luma {mean:.0}");
            let blue = px.iter().filter(|c| c[2] > c[0] + 30.0).count() as f32 / n;
            assert!(blue > 0.95, "{season:?}: only {:.0}% blue", blue * 100.0);
            let share = |f: &dyn Fn(f32) -> bool| px.iter().filter(|c| f(luma(c))).count() as f32 / n;
            let (bright, dark) = (share(&|l| l > 110.0), share(&|l| l < 52.0));
            assert!(bright > 0.02 && bright < 0.3, "{season:?}: {:.0}% bright", bright * 100.0);
            assert!(dark > 0.08, "{season:?}: {:.0}% in shadow", dark * 100.0);
        }
    }
}
