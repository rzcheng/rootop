// The small life of the hill: the creatures that live in it without being anyone's agent, and the sky's
// light and weather coming down through the soil. Each is a quiet surprise: it comes on the clock (picked
// by hash, so everyone sees the same minute), does one small thing well, and rests a long while.
//
// Some of it means something: the cat wakes when a turn finishes or someone crashes, and looks up; the
// ants hurry when the network is busy; snow or petals come down the hatch with the garden's season.
//
// All of it is drawn behind the agents (never over a face), moves at most a pixel a frame, and comes and
// goes by a hole, a crack or a slow fade, never at once. Calm: the cat asleep, the beams, the
// snow at the ladder's foot, and nothing that moves.

/// What the small life keeps between frames (the rest is a function of the clock).
#[derive(Clone, Default)]
pub(crate) struct Wild {
    /// the last frame's clock
    t: f64,
    /// how far the ants have come (px, all told): their pace follows the network without a jump
    ants: f64,
    /// the network's traffic, eased (0 to 1)
    busy: f32,
    /// when the cat was last woken
    wake: f64,
    /// the window the hill was laid out for (who was placed by it starts afresh in another)
    size: (i32, i32),
    /// the mole's latest dig
    mole: Option<Dig>,
    /// the moth's visit, and the lamp it came to
    moth: (i32, Option<(i32, i32)>),
    /// the garden over the hill, if there is one
    pub sky: Option<Sky>,
    /// tests: who was drawn where (std px), and how solid
    #[cfg(test)]
    seen: Vec<(&'static str, f32, f32, f32)>,
    #[cfg(test)]
    off: bool,
}

/// The garden over the hill, as the small life knows it: its season, where its beds end, and where anyone
/// out on its grass is (std px).
#[derive(Clone)]
pub(crate) struct Sky { pub season: crate::ui::garden::Season, pub beds: i32, pub out: Vec<f32> }

/// A mole's dig: which of its spells it is, whether the grass was free for it, where it runs from and where
/// it comes up (std px), and that patch of the garden as it was when it began.
#[derive(Clone, Default)]
struct Dig { n: i32, on: bool, from: f32, site: f32, was: Vec<Rgb> }

/// The cat's nap after it is woken: how long it takes to settle again (s).
const CAT_UP: f64 = 14.0;
/// How long the cat keeps to one cushion before it walks to the other (s).
const CAT_STAY: f64 = 420.0;

/// The `n`th spell of something that comes once in `every` s for `len` s, at a time of its own in each
/// round: (n, seconds into it), if one is on at `t`.
fn spell(t: f64, key: i32, every: f64, len: f64) -> Option<(i32, f64)> {
    let t = t + every * hsh(key, 611) as f64;
    let n = (t / every).floor();
    let at = t - n * every - (every - len) * hsh(n as i32 % 9973, key) as f64;
    (0.0..len).contains(&at).then_some((n as i32 % 9973, at))
}
/// 0 to 1 over `a`..`b`, eased (seconds).
fn over(a: f64, b: f64, t: f64) -> f32 { sstep(((t - a) / (b - a)) as f32) }
/// In over its first `e` s of `len`, out over its last.
fn in_out(t: f64, len: f64, e: f64) -> f32 { over(0.0, e, t) * (1.0 - over(len - e, len, t)) }

// ---------------------------------------------------------------- the creatures' px, HD then standard
const CAT_CURL: [&[&str]; 2] = [
    &[
        ".......oooooo.......",
        ".....oolllbbboo.....",
        "...oollbbdbbbdboo...",
        "..oblbbdbbbdbbbdbo..",
        ".oblbbbdbbbdbbbdbbo.",
        ".obbbbbbbbbbbbbbbbo.",
        "obbbbbbbbbbbbbbbbbbo",
        "obbbddddddddddddobbo",
        "owbbbdbbbdbbbdbbbdbo",
        ".oooooooooooooooooo.",
    ],
    &["...llll...", ".bblblbbb.", "bbbdbbdbbb", "bbbdbbdbbd", "wbbbbbbbd."],
];
const CAT_HEAD: [&[&str]; 2] = [
    &[".o......o.", "olo....olo", "olpo..oplo", "obdboobdbo", "obEbbbbEbo", "obEbppbEbo", "obwwddwwbo", ".obwwwwbo.", "..oooooo.."],
    &["l...l", "bbbbb", "bEbEb", ".wpw."],
];
const CAT_YAWN: [&[&str]; 2] = [
    &[".o......o.", "olo....olo", "olpo..oplo", "obbboobbbo", "oeebbbbeeo", "obbwppwbbo", "obweeeewbo", ".owepppew.", "..owwwwo.."],
    &["l...l", "bbbbb", "bdbdb", ".pep."],
];
const CAT_SIT: [&[&str]; 2] = [
    &[
        "..obbbbo.....",
        "..owwbbbo....",
        "..owwwbbbo...",
        "..owwwbdbbo..",
        "..owwbbdbbbo.",
        "..obwbbbbdbo.",
        "..obwbobbdbbo",
        "..obwbobbbbbo",
        "..owwbowwwbbo",
        "...oooooooooo",
    ],
    &[".wbb..", ".wwbb.", ".wwbdb", ".wbbdb", ".wbwwb"],
];
/// Between lying and sitting: its front is up, its back not yet.
const CAT_RISE: [&[&str]; 2] = [
    &[
        "...obbbbboo.....",
        "..owwbbdbbboo...",
        "..owwbbbdbbbboo.",
        "..owwbbdbbbdbbo.",
        "..obwbbbdbbbdbbo",
        "..obwbobbbbbbbbo",
        "..obwbobbdbbdbbo",
        "..owwbowwwbbbbbo",
        "...oooooooooooo.",
    ],
    &[".wbbb...", ".wwbbbb.", ".wbbdbdb", ".wbwbwwb"],
];
const CAT_BODY: [&[&str]; 2] = [
    &["..oooooooooooo..", ".oblllblllblllo.", "obbdbbbdbbbdbbbo", "obbdbbbdbbbdbbbo", "obbbbbbbbbbbbbbo", ".owwwbbbbbbwwbo."],
    &["dllllllb", "dbdbbdbb", "dwwbbwwb"],
];
const MOUSE: [&[&str]; 2] = [&["..oo......", ".oppo.ooo.", "obpbbblbbo", "ebbbbbbbbo", "pbbbbbbbbo", ".owwwwwwo."], &["..p..", "bebbl", "pbwwb"]];
const MOLE: [&[&str]; 2] = [
    &[
        "......oooooo......",
        "....oolllbbboo....",
        "...ollbbbbbbbbo...",
        "..olbbbbbbbbbbbo..",
        "..obbebbppbbebbo..",
        "..obbbbppppbbbbo..",
        "..obbwwpqqpwwbbo..",
        "ooobbwwwqqwwwbbooo",
        "oppobbwwwwwwbboppo",
        "oqpqpobbbbbbopqpqo",
        ".oooo.obbbbo.oooo.",
    ],
    &["...lll...", "..lbbbb..", ".lbebebb.", ".bbbpbbb.", "ppbwwwbpp", "ppbbbbbpp"],
];
const SPIDER: [&[&str]; 2] = [&["l.o.o.l", ".lbbbl.", "lobwbol", ".lbbbl.", "l.l.l.l"], &["l.b.l", ".bwb.", "l.b.l"]];

impl Sc {
    /// Sprite rows with their feet's middle at (x, y) std px, each density in its own px, mirrored if `flip`,
    /// lit by the room's light `lm` (part of it: small things keep a little of their own), `a` solid.
    #[allow(clippy::too_many_arguments)]
    fn critter(&mut self, lm: &[Rgb], x: f32, y: f32, rows: &[&str], flip: bool, a: f32, lit: f32, pal: &dyn Fn(u8) -> Rgb) {
        if a < 0.02 || rows.is_empty() { return; }
        let (k, w) = (self.k, self.cv.w);
        let cw = rows[0].len() as i32;
        let (ox, oy) = ((x * k as f32).round() as i32 - cw / 2, (y * k as f32).round() as i32 - rows.len() as i32);
        for (j, r) in rows.iter().enumerate() {
            for (i, &c) in r.as_bytes().iter().enumerate() {
                if c == b'.' { continue; }
                let (px, py) = (ox + if flip { cw - 1 - i as i32 } else { i as i32 }, oy + j as i32);
                self.lit_px(lm, (px, py), w, pal(c), a, lit);
            }
        }
    }
    /// How far the sky is from burning (1: as ever; 0: on fire). What comes from it, and who looks up at it,
    /// goes as the fire comes and returns after it.
    fn cool_sky(&self) -> f32 { 1.0 - sstep((self.heat - 1.9) / 0.6) }
    /// One device px of something small, under the room's light.
    fn lit_px(&mut self, lm: &[Rgb], (x, y): (i32, i32), w: i32, c: Rgb, a: f32, lit: f32) {
        if x < 0 || x >= w || y < 0 || y >= self.cv.h { return; }
        let l = lm.get((y * w + x) as usize).copied().unwrap_or([1.0; 3]);
        self.cv.blend(x, y, [0, 1, 2].map(|i| (c[i] * (lit + (1.0 - lit) * l[i])).min(255.0)), a);
    }
    /// The sky's light and weather under the ground, then the creatures, behind the agents.
    fn rw_life(&mut self, cx: &Cx, lm: &[Rgb], l: &mut Wild) {
        #[cfg(test)]
        l.seen.clear();
        l.step(cx);
        #[cfg(test)]
        if l.off { return; }
        self.life_beams(cx);
        self.life_hatch(cx, l);
        self.life_mouse(cx, lm, l);
        self.life_cat(cx, lm, l);
        if self.calm { return; }
        self.life_fireflies(cx, l);
        self.life_ants(cx, lm, l);
        self.life_spider(cx, lm, l);
        self.life_moth(cx, lm, l);
    }
}

impl Wild {
    /// The little that adds up from frame to frame: the ants' way, the cat's waking.
    fn step(&mut self, cx: &Cx) {
        let dt = (cx.t - self.t).clamp(0.0, 0.5);
        if self.t == 0.0 { self.wake = f64::MIN; }
        if self.size != (cx.rw.w, cx.rw.h) { (self.size, self.mole, self.moth) = ((cx.rw.w, cx.rw.h), None, (-1, None)); }
        self.t = cx.t;
        let net = ((cx.m.net + cx.m.net_in) / 6.0).clamp(0.0, 1.0);
        self.busy += (net - self.busy) * (1.0 - (-dt as f32 / 2.0).exp());
        self.ants += dt * (4.0 + 7.0 * self.busy) as f64;
        // a turn just finished, or someone just crashed (once awake it is not woken again till it naps)
        let news = cx.ags.iter().zip(cx.ats).any(|(a, at)| (at.act == Act::Wait && a.wk == Wk::Turn && (0.0..2.0).contains(&(cx.t - a.wt))) || matches!(a.prob, Prob::Crash(m) if m < 0.05));
        if news && cx.t - self.wake > CAT_UP { self.wake = cx.t; }
    }
    #[cfg(test)]
    fn saw(&mut self, who: &'static str, x: f32, y: f32, a: f32) { self.seen.push((who, x, y, a)); }
    #[cfg(not(test))]
    fn saw(&mut self, _: &'static str, _: f32, _: f32, _: f32) {}
}

// ---------------------------------------------------------------- where there is room for them
/// The place in a room furthest from its seats and ladders (x, how far), for something to lie or hang.
fn quiet_x(rw: &Rw, q: &Rm4, edge: i32, floor: bool) -> (i32, i32) {
    let far = |x: i32| {
        let seats = q.spots.iter().enumerate().filter(|(i, _)| !floor || q.rise(*i) < 12).map(|(_, p)| (p.0 - x).abs());
        let wells = rw.shafts.iter().filter(|s| s.top == q.fy || s.bot == q.fy).map(|s| (s.x - x).abs());
        seats.chain(wells).chain((q.r == R::Front).then(|| (rw.hatch - x).abs())).min().unwrap_or(99)
    };
    (q.x0 + edge..q.x1 - edge).map(|x| (x, far(x))).max_by_key(|p| (p.1, -p.0)).unwrap_or((q.x0 + edge, 0))
}

// ---------------------------------------------------------------- the cat
fn cat_pal(c: u8) -> Rgb {
    match c { b'o' => hx(0x1a1d36), b'l' => hx(0xc4cce8), b'd' => hx(0x5c6690), b'w' => hx(0xeef0fb), b'p' => hx(0xb98fb4), b'e' => hx(0x1a1d36), _ => hx(0x929dc4) }
}
/// The cat's two cushions (x, floor), if there is a study: there, and in another room along the same floor
/// with no water on the way.
fn cushions(rw: &Rw) -> Vec<(i32, i32)> {
    let Some(a) = rw.room(R::Study) else { return vec![] };
    let mut v = vec![(quiet_x(rw, a, 12, true).0, a.fy)];
    let dry = |b: &Rm4| !rw.rooms.iter().any(|q| q.fy == a.fy && q.r == R::Lounge && (q.x0 - a.x0) * (q.x0 - b.x0) < 0);
    let b = rw.rooms.iter().filter(|q| q.fy == a.fy && q.r != R::Study && q.r != R::Front && q.r != R::Lounge && dry(q));
    if let Some(b) = b.max_by_key(|q| quiet_x(rw, q, 12, true).1) { v.push((quiet_x(rw, b, 12, true).0, b.fy)); }
    v
}
/// The cushion the cat is on, or on its way to, at `t`.
fn cat_bed(beds: &[(i32, i32)], t: f64) -> (i32, i32) { beds[(hsh((t / CAT_STAY).floor() as i32 % 9973, 620) * 2.0) as usize % beds.len()] }
impl Sc {
    fn cushion(&mut self, lm: &[Rgb], x: i32, y: i32) {
        let (k, w) = (self.k, self.cv.w);
        let (hw, h) = (6 * k + 1, 2 * k);
        for j in 0..h { for i in -hw..hw {
            let edge = i == -hw || i == hw - 1;
            if edge && (j == 0 || j == h - 1) { continue; }
            let c = if j == 0 { hx(0x9a86cc) } else if j == h - 1 { hx(0x3c3064) } else if edge { hx(0x7664a8) } else { hx(0x6250a0) };
            self.lit_px(lm, (x * k + i, y * k - h + j), w, c, 1.0, 0.35);
        } }
    }
    /// The cat: asleep on its cushion most of the day, breathing, an ear or the tip of its tail moving. When a
    /// turn finishes or someone crashes it lifts its head, sits up and looks over, yawns and lies down again;
    /// every few minutes it walks to its other cushion.
    fn life_cat(&mut self, cx: &Cx, lm: &[Rgb], l: &mut Wild) {
        let rw = cx.rw; let beds = cushions(rw);
        if beds.is_empty() { return; }
        for &(x, y) in &beds { self.cushion(lm, x, y); }
        let t = cx.t; let top = 2.0;
        let at = t.rem_euclid(CAT_STAY);
        let (from, to) = if self.calm { (beds[0], beds[0]) } else { (cat_bed(&beds, t - CAT_STAY), cat_bed(&beds, t)) };
        let (xa, xb) = (from.0 as f32, to.0 as f32);
        // up, off the cushion, along the floor at a stroll, up on the other one, down
        const UP: f64 = 7.0; const V: f64 = 8.0;
        let walk = (xb - xa).abs() as f64 / V + 1.0;
        if from != to && at < UP + walk + 2.0 {
            if at >= UP && at < UP + walk {
                let u = (at - UP) / walk; let dist = (xb - xa).abs() as f64;
                // (an even pace, eased over its first and last half second)
                let d = (u * walk - 0.5 * over(0.0, 1.0, at - UP) as f64).max(0.0).min(dist / V) * V;
                let x = xa + (xb - xa).signum() * d as f32;
                let off = over(0.0, 0.6, at - UP) * (1.0 - over(walk - 0.6, walk, at - UP));
                self.cat_walk(lm, x, to.1 as f32 - top * (1.0 - off), d, xb > xa, off);
                l.saw("cat", x, to.1 as f32, 1.0);
                return;
            }
            let (x, y, s) = if at < UP { (xa, from.1, at + CAT_UP - UP - 3.0) } else { (xb, to.1, at - UP - walk + CAT_UP - 2.6) };
            // (it wakes, or settles, as it does after news)
            let s = if at < UP { at.min(8.0) } else { s };
            self.cat_at(lm, x, y as f32 - top, s, t);
            l.saw("cat", x, y as f32, 1.0);
            return;
        }
        let s = if self.calm { CAT_UP } else { t - l.wake };
        self.cat_at(lm, xb, to.1 as f32 - top, s, t);
        l.saw("cat", xb, to.1 as f32, 1.0);
    }
    /// The cat on its cushion `s` seconds after it was woken (past `CAT_UP`: asleep).
    fn cat_at(&mut self, lm: &[Rgb], x: f32, y: f32, s: f64, t: f64) {
        let hd = self.k == 2; let d = if hd { 0 } else { 1 };
        let awake = s < CAT_UP; let k = self.k as f32;
        // it sits up over half a second and lies down over half of one
        let sit = if awake { over(3.0, 3.7, s) * (1.0 - over(11.2, 11.9, s)) } else { 0.0 };
        let lift = if awake { over(0.3, 1.0, s) * (1.0 - over(12.4, 13.6, s)) } else { 0.0 };
        let yawn = (8.6..10.2).contains(&s);
        let blink = (t * 0.37 + 0.2).fract() < 0.05 || (5.0..5.15).contains(&s);
        let shut = !awake || s < 0.5 || s > 12.8 || blink;
        let eye = if !shut { hx(0xbfeac0) } else if hd { hx(0x1a1d36) } else { hx(0x4a527a) };
        // (its head turns a little toward the porch, where the news is, and back)
        let look = -1.0 * over(3.8, 4.6, s) as f32 * (1.0 - over(7.4, 8.2, s)) / k * if awake { 1.0 } else { 0.0 };
        let pal = |c: u8| if c == b'E' { eye } else { cat_pal(c) };
        if sit > 0.18 && sit <= 0.6 {
            self.critter(lm, x + 0.5, y, CAT_RISE[d], false, 1.0, 0.5, &pal);
        } else if sit > 0.6 {
            // sitting: its tail round its feet, the tip flicking
            let tip = if (t * 0.9).fract() < 0.22 { 2 } else { 1 };
            self.critter(lm, x + 0.5, y, CAT_SIT[d], false, 1.0, 0.5, &pal);
            let (tx, ty) = (((x + 3.5) * k) as i32, (y * k) as i32 - 1);
            for i in 0..4 * self.k { self.lit_px(lm, (tx + i, ty - if i >= 3 * self.k { tip } else { 0 }), self.cv.w, if i % 3 == 2 { cat_pal(b'd') } else { cat_pal(b'b') }, 1.0, 0.5); }
        } else {
            // curled up: its back rises and falls; now and then the tip of its tail lifts
            let breath = !self.calm && hd && (t * 0.31).fract() < 0.45;
            let rows = CAT_CURL[d];
            if breath { self.critter(lm, x + 0.5, y - (rows.len() as f32 - 4.0) / k, &rows[..5], false, 1.0, 0.5, &pal); }
            self.critter(lm, x + 0.5, y, if breath { &rows[4..] } else { rows }, false, 1.0, 0.5, &pal);
            if !self.calm && hsh((t / 7.0) as i32 % 9973, 633) > 0.6 && (0.3..0.75).contains(&(t / 7.0).fract()) {
                let (tx, ty) = (((x - 4.5) * k) as i32, (y * k) as i32);
                self.lit_px(lm, (tx, ty - 1 - self.k), self.cv.w, cat_pal(b'w'), 1.0, 0.5);
            }
        }
        // the head: down on its paws asleep, up when it has heard something, over its chest when it sits
        let up = lerp((if hd { 6.0 } else { 2.0 }) / k * lift, (CAT_SIT[d].len() as f32 - 1.0) / k, sit);
        let hx0 = x - 3.0 + 2.0 * sit;
        let ear = !self.calm && !awake && (t / 5.3).fract() < 0.03;
        let rows = if yawn { CAT_YAWN[d] } else { CAT_HEAD[d] };
        self.critter(lm, hx0 + look, y - (up * k).round() / k, rows, false, 1.0, 0.55, &pal);
        if ear && hd { let (ex, ey) = ((hx0 * k).round() as i32 - 5, (y * k).round() as i32 - 9); for dy in 0..2 { self.lit_px(lm, (ex + 1, ey + dy), self.cv.w, cat_pal(b'o'), 1.0, 0.5); } }
        if shut && hd && !yawn {
            // (closed eyes are little bowls: both corners of the lid turn up)
            let (ex, ey) = (((hx0 + look) * k).round() as i32 - 5, ((y - (up * k).round() / k) * k).round() as i32 - 9);
            for (dx, dy, c) in [(2, 4, cat_pal(b'b')), (7, 4, cat_pal(b'b')), (1, 4, hx(0x2b3058)), (3, 4, hx(0x2b3058)), (6, 4, hx(0x2b3058)), (8, 4, hx(0x2b3058))] { self.lit_px(lm, (ex + dx, ey + dy), self.cv.w, c, 1.0, 0.55); }
        }
    }
    /// The cat walking, `d` px into its walk: diagonal pairs of legs, its head low and steady, its tail up.
    /// `off`: how far it is off its cushion (its head comes forward as it gets up, 0 to 1).
    fn cat_walk(&mut self, lm: &[Rgb], x: f32, y: f32, d: f64, right: bool, off: f32) {
        let (hd, k, w) = (self.k == 2, self.k, self.cv.w); let m = if right { -1.0 } else { 1.0 }; let i = if hd { 0 } else { 1 };
        let kf = k as f32; let legs = if hd { 5 } else { 2 };
        let ph = (d / 7.0).fract() as f32;
        let (ox, oy) = ((x * kf).round(), (y * kf).round() as i32);
        // (the far pair first, darker)
        for (j, (lx, o)) in [(-2.6f32, 0.5f32), (2.9, 0.0), (-3.2, 0.0), (2.3, 0.5)].into_iter().enumerate() {
            let p = (ph + o).fract(); let (sw, rise) = if p < 0.5 { (1.4 - 5.6 * p, 0.0) } else { (-1.4 + 5.6 * (p - 0.5), ((p - 0.5) * std::f32::consts::TAU).sin().max(0.0)) };
            let c = if j < 2 { hx(0x4a527a) } else { hx(0x7f8ab4) };
            for q in 0..legs + 1 {
                let u = q as f32 / legs as f32; let px = ox + m * (lx + sw * u) * kf; let py = oy - legs + q - if q == legs { (rise * kf * 0.6).round() as i32 } else { 0 };
                for e in 0..if hd { 2 } else { 1 } { self.lit_px(lm, (px as i32 + e, py - 1), w, if q == legs && j >= 2 { cat_pal(b'w') } else { c }, 1.0, 0.5); }
            }
        }
        let by = y - (legs as f32 - 1.0) / kf;
        self.critter(lm, x, by, CAT_BODY[i], right, 1.0, 0.5, &cat_pal);
        // the tail, up in a question mark, swaying behind
        let sway = (d * 0.5).sin() as f32 * 1.2;
        let n = if hd { 12 } else { 8 };
        for q in 0..n {
            let u = q as f32 / (n - 1) as f32; let px = ox + m * (4.0 + 2.4 * u + (sway - 1.2) * u * u) * kf; let py = by - (CAT_BODY[i].len() as f32 - 2.0) / kf - u * 5.0;
            for e in 0..if hd { 2 } else { 1 } { self.lit_px(lm, (px.round() as i32 + e, (py * kf).round() as i32), w, if q + 2 >= n { cat_pal(b'w') } else if q % 4 == 2 { cat_pal(b'd') } else { cat_pal(b'b') }, 1.0, 0.5); }
        }
        let nod = if hd && (ph * 2.0).fract() < 0.5 { 0.5 } else { 0.0 };
        let (hx0, hy) = (lerp(x - 1.0, x - m * 4.6, off), lerp(y - (CAT_SIT[i].len() as f32 - 1.0) / kf, by - 1.0 + nod, off));
        self.critter(lm, hx0, hy, CAT_HEAD[i], right, 1.0, 0.55, &|c| if c == b'E' { hx(0xbfeac0) } else { cat_pal(c) });
    }
}

// ---------------------------------------------------------------- the mouse in the press
impl Sc {
    /// A mouse comes out of its hole in the press's skirting, looks about, runs to the sheets that have
    /// dropped on the floor, and carries one home over its head.
    fn life_mouse(&mut self, cx: &Cx, lm: &[Rgb], l: &mut Wild) {
        let rw = cx.rw; let Some(q) = rw.room(R::Press) else { return }; let (k, w) = (self.k, self.cv.w); let kf = k as f32;
        let y = q.fy as f32;
        // its hole by the wall with more room; the sheets a short run away, clear of everyone's feet
        let gap = |x: i32| q.spots.iter().map(|p| (p.0 - x).abs()).chain(rw.shafts.iter().filter(|s| s.bot == q.fy || s.top == q.fy).map(|s| (s.x - x).abs())).min().unwrap_or(99);
        let right = gap(q.x1 - 8) >= gap(q.x0 + 8);
        let hole = if right { q.x1 - 8 } else { q.x0 + 8 }; let dir = if right { -1.0f32 } else { 1.0 };
        for j in 0..4 * k { for i in -2 * k..2 * k + 1 {
            let r = (i as f32 / (2.2 * kf)).powi(2) + ((j as f32 - 1.6 * kf) / (2.4 * kf)).max(0.0).powi(2);
            if r < 1.0 { self.lit_px(lm, (hole * k + i, q.fy * k - 1 - j), w, if r > 0.62 { hx(0x8a6a58) } else { hx(0x0a0912) }, 1.0, 0.25); }
        } }
        if self.calm { return; }
        let Some((n, s)) = spell(cx.t, 640, 170.0, 15.0) else { return };
        // (not while the cat sleeps in here)
        let beds = cushions(rw); let here = |t: f64| !beds.is_empty() && { let b = cat_bed(&beds, t); b.1 == q.fy && (q.x0..q.x1).contains(&b.0) };
        if here(cx.t - s) || here(cx.t - s + 15.0) { return; }
        let way = 18.0 + 10.0 * hsh(n, 641); let v = 13.0;
        // (out: a peek, a run, a stop to listen, a run; a pause at the sheets; home without stopping)
        let stop = way * 0.5; let t1 = 2.2; let t2 = t1 + stop as f64 / v; let t3 = t2 + 1.4; let t4 = t3 + (way - stop) as f64 / v; let t5 = t4 + 1.6; let t6 = t5 + way as f64 / v;
        let ramp = |a: f64, b: f64| (((s - a) / (b - a)).clamp(0.0, 1.0)) as f32;
        let (x, home) = if s < t5 { (stop * ramp(t1, t2) + (way - stop) * ramp(t3, t4), false) } else { (way * (1.0 - ramp(t5, t6)), true) };
        let peek = over(0.0, 0.8, s); let gone = ramp(t6, t6 + 0.3);
        let sheet = |sc: &mut Sc, x: f32, y: f32, a: f32| {
            let rows: &[&str] = if k == 2 { &["wwwwwwwww", "wswwwwwsw", "wwswwwsww", "wwwsbswww", "sssssssss"] } else { &["wwww", "wbws", "ssss"] };
            sc.critter(lm, x, y, rows, false, a, 0.5, &|c| match c { b'w' => hx(0xeef2ff), b'b' => hx(0x6a86d8), _ => hx(0xa8b2d0) });
        };
        let a = in_out(s, 15.0, 0.8);
        let (hx0, sx) = (hole as f32 + 0.5, hole as f32 + 0.5 + dir * (way + 4.0));
        // the sheet, lying there from a moment before it comes, until it is picked up
        if s < t5 - 0.6 { sheet(self, sx, y, a); }
        if gone >= 1.0 { return; }
        let moving = (t1..t2).contains(&s) || (t3..t4).contains(&s) || (t5..t6).contains(&s);
        let px = hx0 + dir * (x + 2.0 * peek - 2.0 * gone);
        // (it fades into the dark of its hole, over its last steps)
        let fa = if x < 3.0 { (0.25 + 0.75 * peek) * (1.0 - gone) * peek } else { 1.0 };
        let face_right = (dir > 0.0) != home;
        let hop = if moving && (s * 7.0).fract() < 0.5 { 0.5 } else { 0.0 };
        self.critter(lm, px, y - if k == 2 { 0.5 } else { 0.0 } - hop, MOUSE[if k == 2 { 0 } else { 1 }], face_right, fa, 0.5, &|c| match c { b'o' => hx(0x23213a), b'p' => hx(0xc79ac0), b'e' => hx(0x15142a), b'w' => hx(0xdcdcf0), b'l' => hx(0xc2c4e0), _ => hx(0x9c9ec4) });
        // its tail, a thin S behind it
        let back = if face_right { -1.0 } else { 1.0 };
        for i in 0..5 * k { let u = i as f32 / (5 * k) as f32; let tx = (px + back * (2.6 + 3.5 * u)) * kf; let ty = (y - 1.2 - 1.2 * (u * 5.0 - s as f32 * if moving { 14.0 } else { 2.0 }).sin() * u) * kf; self.lit_px(lm, (tx as i32, ty as i32), w, hx(0xb08ab0), fa, 0.5); }
        if s >= t5 - 0.6 { let u = over(t5 - 0.6, t5, s); sheet(self, sx + (px - sx) * u, y - 3.2 * u - hop, fa); }
        l.saw("mouse", px, y, fa);
    }
}

// ---------------------------------------------------------------- the ants, the spider, the moth, the fireflies
impl Sc {
    /// A file of ants along a floor beam, from one crack to another, every third one with a crumb or a bit of
    /// leaf. They hurry when the network does (and then come more often).
    fn life_ants(&mut self, cx: &Cx, lm: &[Rgb], l: &mut Wild) {
        let rw = cx.rw; let (k, w) = (self.k, self.cv.w);
        let Some((n, s)) = spell(cx.t, 650, 210.0, 95.0) else { return };
        // a stretch of beam with no ladder through it, and no pool's stone edge
        let mut ways: Vec<(i32, i32, i32)> = vec![];
        for &(_, f) in &rw.tiers {
            let mut cut: Vec<(i32, i32)> = rw.shafts.iter().filter(|z| z.top == f).map(|z| (z.x - 7, z.x + 7)).chain(rw.rooms.iter().filter(|q| q.fy == f && q.r == R::Lounge).map(|q| (q.x0 - 3, q.x1 + 3))).collect();
            cut.sort(); cut.push((rw.w - 6, rw.w)); let mut x = 6;
            for (a, b) in cut { if a - x >= 44 { ways.push((x, a, f)); } x = x.max(b); }
        }
        if ways.is_empty() { return; }
        let (wa, wb, floor) = ways[(hsh(n, 651) * ways.len() as f32) as usize % ways.len()];
        let len = ((wb - wa - 4) as f64).min(74.0); let x0 = (wa as f32 + 2.0 + hsh(n, 652) * ((wb - wa - 4) as f32 - len as f32)).floor(); let rev = hsh(n, 653) > 0.5;
        let a = in_out(s, 95.0, 2.5);
        let y = floor * k + k + k / 2;
        // the cracks they come out of and go into
        for x in [x0, x0 + len as f32] { for i in -k..=k { for j in 0..k { if (i.abs() + j) <= k { self.lit_px(lm, ((x * k as f32) as i32 + i, y + j - k / 2), w, hx(0x0c0810), 0.85 * a, 1.0); } } } }
        let gap = 6.5; let first = (l.ants / gap).floor();
        for j in 0..(len / gap) as i32 + 1 {
            let d = l.ants - (first - j as f64) * gap; let id = (first as i64 - j as i64).rem_euclid(9973) as i32;
            if d < 0.0 || d > len { continue; }
            // (a little uneven: each has its own place in the file)
            let dd = d + 1.4 * (hsh(id, 654) as f64 - 0.5); let edge = ((dd.min(len - dd) / 2.5) as f32).clamp(0.0, 1.0) * a;
            let x = x0 + if rev { len - dd } else { dd } as f32; let (px, m) = ((x * k as f32).round() as i32, if rev { -1 } else { 1 });
            let step = (dd * 1.3).fract() < 0.5;
            if k == 2 {
                for (i, c) in [(-2, 0x6a5a88), (-1, 0x8474a4), (0, 0x6a5a88), (1, 0x9c8cba)] { self.lit_px(lm, (px + i * m, y), w, hx(c), edge, 1.0); }
                for i in if step { [-2, 1] } else { [-1, 0] } { self.lit_px(lm, (px + i * m, y + 1), w, hx(0x6a5a88), 0.8 * edge, 1.0); }
            } else { for i in 0..2 { self.lit_px(lm, (px + i * m, y), w, hx(0x6a5a88), edge, 1.0); } }
            if id % 3 == 0 { let c = if id % 2 == 0 { hx(0xe6e8f4) } else { hx(0x7cc06a) }; for i in 0..k { for jj in 0..k { if i + jj < 2 * k - 1 || k == 1 { self.lit_px(lm, (px + i * m, y - 1 - jj), w, mix(c, hx(0x101028), 0.25 * (i + jj) as f32 / k as f32), edge, 0.9); } } } }
        }
    }
    /// A spider lets itself down on a thread, hangs turning in the draught, and climbs back.
    fn life_spider(&mut self, cx: &Cx, lm: &[Rgb], l: &mut Wild) {
        let rw = cx.rw; let (k, w) = (self.k, self.cv.w); let kf = k as f32;
        let Some((n, s)) = spell(cx.t, 660, 190.0, 46.0) else { return };
        let rooms: Vec<&Rm4> = rw.rooms.iter().filter(|q| matches!(q.r, R::Web | R::Meet | R::Press | R::Shop | R::Study)).collect();
        if rooms.is_empty() { return; }
        let q = rooms[(hsh(n, 661) * rooms.len() as f32) as usize % rooms.len()];
        let (x, _) = quiet_x(rw, q, 9, false); let reach = 9.0 + 5.0 * hsh(n, 662);
        // (down in three goes, a rest between each; up in one)
        let go = |a: f64, b: f64| over(a, b, s);
        let drop = reach * (0.4 * go(0.0, 4.0) + 0.35 * go(6.0, 9.0) + 0.25 * go(13.0, 15.0)) * (1.0 - go(34.0, 45.0));
        let sway = ((s * 0.9).sin() * 0.9 + (s * 0.37).sin() * 0.6) as f32 * (drop / reach);
        let (top, y) = (q.ceil as f32 + 3.0, q.ceil as f32 + 3.0 + drop);
        let a = in_out(s, 46.0, 1.5);
        for j in 0..(drop * kf) as i32 { let u = j as f32 / (drop * kf).max(1.0); let g = if (u * 3.0 - s as f32 * 0.5).rem_euclid(3.0) < 0.25 { 0.75 } else { 0.32 }; self.lit_px(lm, (((x as f32 + 0.5 + sway * u * u) * kf) as i32, (top * kf) as i32 + j), w, hx(0xd8e0f8), g * a, 0.6); }
        let px = x as f32 + 0.5 + sway;
        self.critter(lm, px, y + 1.5, SPIDER[if k == 2 { 0 } else { 1 }], false, a, 0.55, &|c| match c { b'o' => hx(0x2c2a48), b'b' => hx(0x6a66a0), b'w' => hx(0xe0e4ff), _ => hx(0x8a88b8) });
        l.saw("spider", px, y, a);
    }
    /// A moth at a lamp that is lit: round and round its light, a rest on the wall, and off into the dark.
    fn life_moth(&mut self, cx: &Cx, lm: &[Rgb], l: &mut Wild) {
        let (k, w) = (self.k, self.cv.w); let kf = k as f32;
        let Some((n, s)) = spell(cx.t, 670, 75.0, 38.0) else { return };
        if self.nf < 0.05 { return; }
        // (it keeps to the lamp it chose when it came, and to no lamp if none was lit)
        if l.moth.0 != n {
            let ls: Vec<(i32, i32)> = cx.rw.rooms.iter().filter(|q| cx.lit(q.r) > 0.5).flat_map(|q| lamps(q).into_iter().map(|z| (z.0, z.1))).collect();
            l.moth = (n, (!ls.is_empty()).then(|| ls[(hsh(n, 671) * ls.len() as f32) as usize % ls.len()]));
        }
        let Some((lx, ly)) = l.moth.1 else { return };
        // it flies a wandering loop (never over a pixel a frame); from 15 s to 24 s it sits by the lamp
        let fly = |s: f64| ((s * 1.7).sin() * 4.2 + (s * 2.9 + 1.0).sin() * 1.3, (s * 1.7 + 0.6).sin() * 2.4 + (s * 2.9).sin() * 1.1);
        let (rx, ry) = (6.0, 1.0);
        let rest = over(13.0, 16.0, s) * (1.0 - over(24.0, 27.0, s)); let (fx, fy) = fly(s);
        let away = 1.0 - in_out(s, 38.0, 3.0);
        let x = lx as f32 + 0.5 + fx as f32 * (1.0 - rest) + rx * rest + 9.0 * away * if hsh(n, 672) > 0.5 { 1.0 } else { -1.0 };
        let y = ly as f32 + 4.0 + fy as f32 * (1.0 - rest) + ry * rest - 3.0 * away;
        let a = (1.0 - away) * self.nf.min(1.0);
        if a < 0.03 { return; }
        let (px, py) = ((x * kf).round() as i32, (y * kf).round() as i32);
        let open = if rest > 0.9 { (s * 0.4).fract() < 0.2 } else { (s * 9.0).fract() < 0.5 };
        let (wing, lit, body) = (hx(0xb8bcd8), hx(0xe8eafc), hx(0x6c6a90));
        let shape: &[(i32, i32, u8)] = if k == 2 {
            if open { &[(-2, -1, 1), (-1, -1, 0), (1, -1, 0), (2, -1, 1), (-2, 0, 0), (-1, 0, 0), (1, 0, 0), (2, 0, 0), (0, -1, 2), (0, 0, 2), (0, 1, 2)] } else { &[(-1, -2, 1), (1, -2, 1), (-1, -1, 0), (1, -1, 0), (0, -1, 2), (0, 0, 2), (0, 1, 2)] }
        } else if open { &[(-1, 0, 1), (0, 0, 2), (1, 0, 1)] } else { &[(0, -1, 1), (0, 0, 2)] };
        for &(dx, dy, c) in shape { self.lit_px(lm, (px + dx, py + dy), w, [wing, lit, body][c as usize], a, 0.7); }
        l.saw("moth", x, y, a);
    }
    /// Fireflies in the dorm, after dark: each lights up slowly where it is, goes out, and wanders on unseen.
    fn life_fireflies(&mut self, cx: &Cx, l: &mut Wild) {
        let Some(q) = cx.rw.room(R::Dorm) else { return };
        if self.nf < 0.1 { return; }
        let (w, h) = ((q.x1 - q.x0) as f32, (q.fy - q.ceil) as f32); let k = self.k; let kf = k as f32;
        for i in 0..5 {
            let per = 5.2 + 3.0 * hsh(i, 680) as f64; let u = (cx.t / per + hsh(i, 681) as f64).fract();
            let g = if u < 0.5 { ((u * 2.0 * std::f64::consts::PI).sin().powi(2)) as f32 } else { 0.0 } * self.nf;
            let s = cx.t * (0.11 + 0.05 * hsh(i, 682) as f64) + i as f64 * 1.9;
            let x = q.x0 as f32 + w * (0.5 + 0.40 * (s.sin() * 0.7 + (s * 2.3 + 1.0).sin() * 0.3) as f32);
            let y = q.ceil as f32 + h * (0.44 + 0.24 * ((s * 1.7 + 2.0).sin() * 0.7 + (s * 3.1).sin() * 0.3) as f32);
            if i == 0 { l.saw("firefly", x, y, g); }
            if g < 0.03 { continue; }
            self.glow(x, y, 4.5, hx(0x9fe86a), 0.30 * g);
            let (px, py) = ((x * kf) as i32, (y * kf) as i32);
            self.cv.blend(px, py, hx(0xe4ffc0), g);
            if k == 2 { self.cv.blend(px + 1, py, hx(0xb8f088), 0.8 * g); self.cv.blend(px, py + 1, hx(0xb8f088), 0.6 * g); }
        }
    }
}

// ---------------------------------------------------------------- the sky, underground
impl Sc {
    /// The sky finds its way in through cracks in the turf: a few thin slanting beams in the top tier's rooms,
    /// blue by moonlight, pale by day, swelling and fading slowly as clouds pass, with dust turning in them.
    fn life_beams(&mut self, cx: &Cx) {
        let rw = cx.rw; let (k, kf) = (self.k, self.k as f32); let (c, f) = rw.tiers[0];
        let nf = self.nf; let col = mix(hx(0xe8f0ff), hx(0x8fb0ff), nf); let t = if self.calm { 0.0 } else { cx.t };
        let cool = self.cool_sky(); if cool <= 0.0 { return; }
        for (ri, q) in rw.rooms.iter().filter(|q| q.fy == f && !matches!(q.r, R::Front | R::Lounge)).enumerate() {
            for b in 0..2 {
                let i = ri as i32 * 2 + b;
                let x0 = q.x0 as f32 + (q.x1 - q.x0) as f32 * (0.16 + 0.5 * b as f32 + 0.16 * hsh(i, 690)); let wd = 2.0 + 3.0 * hsh(i, 691);
                let pass = 0.55 + 0.45 * (t * (0.07 + 0.04 * hsh(i, 692) as f64) + i as f64 * 2.1).sin() as f32;
                let pass = pass * cool; let a = (0.08 + 0.24 * nf) * pass; let slant = 0.42; let h = (f - c) as f32 * (0.78 + 0.2 * hsh(i, 693));
                if a < 0.01 { continue; }
                for y in ((c + 2) * k)..((c as f32 + h) * kf) as i32 {
                    let d = (y as f32 + 0.5) / kf - c as f32; let hw = wd * (0.5 + 0.35 * d / h); let mid = x0 + d * slant;
                    // (brightest at the crack it comes in by)
                    let fade = 1.0 - d / h + if y < (c + 3) * k { 1.3 } else { 0.0 };
                    for x in ((mid - hw) * kf) as i32..((mid + hw) * kf) as i32 {
                        if x < (q.x0 + 3) * k || x >= (q.x1 - 3) * k { continue; }
                        let e = (((x as f32 + 0.5) / kf - mid) / hw).abs();
                        self.cv.blend(x, y, col, a * fade * if e < 0.55 { 1.0 } else { 0.5 });
                    }
                }
                // dust: three motes to a beam, adrift, bright only in the light
                for j in 0..3 {
                    let per = 16.0 + 9.0 * hsh(i * 7 + j, 694) as f64; let v = t / per + hsh(i * 7 + j, 695) as f64; let u = v.fract() as f32;
                    let d = h * (0.12 + 0.75 * u); let m = x0 + d * slant + wd * 0.7 * ((v * 11.0).sin() as f32);
                    let on = (u * 5.0).min((1.0 - u) * 5.0).min(1.0) * pass * (0.35 + 0.35 * (t * 1.3 + j as f64 * 2.0).sin() as f32);
                    if on > 0.02 && m > q.x0 as f32 + 3.0 && m < q.x1 as f32 - 3.0 { self.cv.blend((m * kf) as i32, ((c as f32 + d) * kf) as i32, hx(0xdfe8ff), on); }
                }
            }
        }
    }
    /// What the season drops down the hatch: snow in winter, petals in spring, leaves in autumn, thistledown
    /// in summer; they sway down the shaft and fade on the porch floor (the snow lies there a little).
    fn life_hatch(&mut self, cx: &Cx, l: &mut Wild) {
        use crate::ui::garden::Season as S;
        let Some(season) = l.sky.as_ref().map(|s| s.season) else { return };
        let rw = cx.rw; let (k, w) = (self.k, self.cv.w); let kf = k as f32; let x = rw.hatch as f32 + 0.5;
        let (y0, y1) = (rw.crust as f32 - 1.0, rw.tiers[0].1 as f32 - 0.5);
        let cool = self.cool_sky(); if cool <= 0.0 { return; }
        let (n, c, d, v) = match season { S::Winter => (9, hx(0xf0f5ff), hx(0xb4c4ee), 5.0), S::Spring => (4, hx(0xf2c6dc), hx(0xc48ab0), 4.0), S::Autumn => (3, hx(0xa8b060), hx(0x6c7a48), 4.4), S::Summer => (2, hx(0xe4ecf4), hx(0x9eb0c4), 2.6) };
        if season == S::Winter {
            // a little drift at the ladder's foot
            for i in -5 * k..=5 * k { let h = ((1.0 - (i as f32 / (5.2 * kf)).powi(2)).max(0.0).sqrt() * 1.6 * cool * kf * (0.75 + 0.25 * hsh(i / k, 702))).round() as i32; for j in 0..h { self.lit_px(&[], ((x * kf) as i32 + i, (y1 + 0.5) as i32 * k - 1 - j), w, mix(mix(c, d, if j + 1 == h { 0.0 } else { 0.7 }), hx(0x5068b0), 0.45 * self.nf), 0.92, 1.0); } }
        } else if season != S::Summer {
            // a few petals, or leaves, that have come to rest there
            for i in 0..6 { let px = ((x + 10.0 * (hsh(i, 706) - 0.5)) * kf) as i32; for o in 0..k { self.lit_px(&[], (px + o, (y1 + 0.5) as i32 * k - 1), w, mix(if i % 2 == 0 { c } else { d }, hx(0x5068b0), 0.4 * self.nf), 0.85 * cool, 1.0); } }
        }
        if self.calm { return; }
        let fall = (y1 - y0) as f64 / v;
        for i in 0..n {
            let p = cx.t / fall + i as f64 / n as f64 + 0.3 * hsh(i, 703) as f64; let u = p.fract() as f32; let id = p.floor() as i32 % 9973;
            let y = y0 + (y1 - y0) * u; let spread = 1.6 + 2.6 * u;
            let px = x + spread * (hsh(i * 31 + id, 704) * 2.0 - 1.0) * 0.8 + 0.9 * (p * fall * 1.1 + i as f64).sin() as f32 * (u * 4.0).min(1.0);
            let a = (u * 8.0).min(1.0) * ((1.0 - u) * 9.0).min(1.0) * 0.95 * cool;
            let (dx, dy) = ((px * kf).round() as i32, (y * kf).round() as i32);
            self.cv.blend(dx, dy, c, a);
            let turn = (cx.t * 1.2 + i as f64 * 0.7).fract() < 0.5;
            if k == 2 { match season {
                S::Winter => if i % 3 == 0 { for (ox, oy) in [(1, 0), (0, 1), (1, 1)] { self.cv.blend(dx + ox, dy + oy, d, 0.8 * a); } },
                S::Summer => for (ox, oy) in [(-1, -1), (1, -1), (0, 1)] { self.cv.blend(dx + ox, dy + oy, d, 0.6 * a); },
                _ => { let o = if turn { [(1, 0), (2, 1)] } else { [(0, 1), (1, 2)] }; self.cv.blend(dx + o[0].0, dy + o[0].1, c, a); self.cv.blend(dx + o[1].0, dy + o[1].1, d, a); }
            } } else if season != S::Winter && season != S::Summer { let o = if turn { (1, 0) } else { (0, 1) }; self.cv.blend(dx + o.0, dy + o.1, d, 0.8 * a); }
            if i == 0 { l.saw("flake", px, y, a); }
        }
    }
}

// ---------------------------------------------------------------- the mole, out on the grass
/// Where on the turf a mole may come up: a stretch with no pipe, hatch or bed in it, the one by the tree
/// if it is wide enough (the garden's pond and can are further left).
fn mole_lawn(rw: &Rw, beds: i32) -> Option<(f32, f32)> {
    let mut v = vec![(rw.hatch + 8).max(beds), rw.trunk - 24];
    if let Some(q) = rw.room(R::Web) { v.extend([rw.scope, q.x1 - 6]); }
    if let Some(q) = rw.room(R::Meet) { v.push(q.x1 - 2); }
    v.retain(|&x| x >= beds && x <= rw.trunk - 24); v.sort();
    v.windows(2).map(|p| (p[0] as f32 + 6.0, p[1] as f32 - 6.0)).filter(|p| p.1 - p.0 >= 24.0).last()
}
impl Sc {
    /// Now and then something pushes along under the turf; it stops, a hill of soil grows, and a mole puts its
    /// nose out, sniffs at the sky, blinks and goes back down. Its hill sinks away after it. It keeps clear of
    /// the beds, and whoever comes by in the `garden` passes in front of it.
    fn life_mole(&mut self, cx: &Cx, garden: &Canvas, l: &mut Wild) {
        let rw = cx.rw; const LEN: f64 = 34.0;
        #[cfg(test)]
        if l.off { return; }
        let cool = self.cool_sky();
        if self.calm || cool <= 0.0 || garden.w != self.cv.w { return; }
        let Some((n, s)) = spell(cx.t, 720, 140.0, LEN) else { return };
        let (k, w) = (self.k, self.cv.w); let kf = k as f32;
        let (gy0, gy1) = (((rw.crust - 14) * k).max(0), garden.h.min(rw.crust * k));
        // (its columns, from 9 px before where it starts or comes up to 9 px after)
        let span = |from: f32, site: f32| (((from.min(site) - 9.0) as i32 * k).max(0), ((from.max(site) + 9.0) as i32 * k).min(w));
        if l.mole.as_ref().is_none_or(|d| d.n != n) {
            let Some((a, b)) = mole_lawn(rw, l.sky.as_ref().map_or(0, |s| s.beds)) else { return };
            let left = hsh(n, 721) > 0.5; let run = 16.0f32.min(b - a - 12.0);
            let site = a + 6.0 + (b - a - 12.0 - run) * hsh(n, 722) + if left { 0.0 } else { run }; let from = site + if left { run } else { -run };
            let (gx0, gx1) = span(from, site);
            // (not where somebody is out on the grass already: it would come up in front of them)
            let on = !l.sky.iter().flat_map(|s| &s.out).any(|&x| x > from.min(site) - 14.0 && x < from.max(site) + 14.0);
            l.mole = Some(Dig { n, on, from, site, was: (gy0..gy1).flat_map(|y| garden.px[(y * w + gx0) as usize..(y * w + gx1) as usize].iter().copied()).collect() });
        }
        if !l.mole.as_ref().is_some_and(|d| d.on) { return; }
        let Some(dig) = l.mole.take() else { return };
        let (from, site) = (dig.from, dig.site); let (gx0, gx1) = span(from, site);
        // where the ground is, column by column, is the garden's; it is pushed up by lifting its own px
        let gy = (rw.crust - 1) * k;
        let swell = |sc: &mut Sc, x: f32, hw: f32, h: f32| {
            for px in ((x - hw) * kf) as i32..=((x + hw) * kf) as i32 {
                let u = ((px as f32 + 0.5) / kf - x) / hw; let up = ((1.0 - u * u).max(0.0) * h * kf).round() as i32;
                if up <= 0 || px < 0 || px >= w { continue; }
                for y in gy - 2 * k - up..gy + k { let c = sc.cv.get(px, y + up); sc.cv.set(px, y, if y + up >= gy + k - up { mix(c, hx(0x14101c), 0.18) } else { c }); }
            }
        };
        // the run: a bump that travels, with crumbs thrown off it
        let go = ((s - 0.5) / 4.5).clamp(0.0, 1.0) as f32; let bx = from + (site - from) * go;
        let bump = over(0.0, 0.8, s) * (1.0 - over(5.0, 6.5, s)) * cool;
        if bump > 0.02 { swell(self, bx, 5.0, 1.6 * bump); l.saw("bump", bx, rw.crust as f32, bump); }
        // the hill: it grows in three pushes, and sinks at the end
        let hill = (0.4 * over(5.0, 5.7, s) + 0.3 * over(6.2, 6.8, s) + 0.3 * over(7.3, 8.0, s)) * (1.0 - over(LEN - 8.0, LEN - 0.5, s)) * cool;
        let nf = self.nf; let night = 1.0 - 0.42 * nf; let soil = |c: u32| { let c = hx(c); [c[0] * night * (1.0 - 0.15 * nf), c[1] * night, c[2] * (night + 0.14 * nf)] };
        let (hw, hh) = (6.5, 3.4 * hill); let base = gy as f32 / kf - 0.5;
        // up it comes behind the crest of its hill: eyes, nose, paws on the edge
        let up = (over(9.0, 10.4, s) * (1.0 - over(22.0, 23.0, s)) - 0.35 * over(15.0, 15.4, s) * (1.0 - over(16.2, 16.8, s))) * cool;
        let rows = MOLE[if k == 2 { 0 } else { 1 }];
        if up > 0.02 {
            let show = ((rows.len() as f32) * up).round() as usize; let sniff = (11.5..14.5).contains(&s) || (17.5..20.0).contains(&s);
            let nose = if sniff && (s * 3.2).fract() < 0.5 { 1 } else { 0 }; let shut = (s * 0.8).fract() < 0.07 || (20.6..22.5).contains(&s);
            // (its nose twitches: the px of the muzzle a step to the side)
            let turn = if (17.0..20.4).contains(&s) { 1.0 } else if (11.0..14.8).contains(&s) { -1.0 } else { 0.0 } / kf;
            self.critter(&[], site + 0.5 + turn, base - hh * 0.35 + 0.5, &rows[..show.min(rows.len())], false, 1.0, 1.0, &|c| {
                let c = match c { b'o' => 0x1b1730, b'l' => 0x8a82b4, b'e' => if shut { 0x5d5688 } else { 0x0c0a18 }, b'p' => if nose == 1 { 0xf0b8dc } else { 0xdc9cc8 }, b'q' => 0x9c6a94, b'w' => 0xb9b2d4, _ => 0x5d5688 };
                let c = hx(c); [c[0] * (0.5 + 0.5 * night), c[1] * (0.5 + 0.5 * night), c[2] * (0.6 + 0.4 * night)]
            });
            l.saw("mole", site, base - hh, up);
        }
        if hh > 0.2 {
            for px in ((site - hw) * kf) as i32..=((site + hw) * kf) as i32 {
                let u = ((px as f32 + 0.5) / kf - site) / hw; let rough = 0.82 + 0.3 * hsh(px / k, 723);
                let h = ((1.0 - u.abs().powf(1.7)).max(0.0) * hh * rough * kf).round() as i32;
                for j in 0..h { let v = hsh(px, j + 724); let c = if j + 1 == h { mix(soil(0xa08890), hx(0x8ea4e4), 0.35 * nf) } else if j + 2 == h && u < 0.2 { soil(0x7d646c) } else if v > 0.86 { soil(0x7a6268) } else if v < 0.12 { soil(0x2c2230) } else if u < -0.1 { soil(0x5c4852) } else { soil(0x46363f) }; self.cv.set(px, (base * kf) as i32 + k - j, c); }
            }
        }
        // clods thrown as it digs: each in its own little arc, rolling to a stop
        for i in 0..7 {
            let t0 = if i < 3 { 1.0 + 1.3 * i as f64 } else { 5.0 + 0.7 * (i - 3) as f64 }; let u = ((s - t0) / 0.9) as f32; if !(0.0..1.6).contains(&u) { continue; }
            let x0 = if i < 3 { from + (site - from) * (((t0 - 0.5) / 4.5) as f32) } else { site }; let dir = if hsh(n + i, 725) > 0.5 { 1.0 } else { -1.0 };
            let v = u.min(1.0); let x = x0 + dir * (2.0 + 4.5 * v); let y = base - 2.0 * hill - 9.0 * v * (1.0 - v); let a = (1.6 - u).min(0.4) / 0.4 * cool;
            for ox in 0..k { for oy in 0..k { self.cv.blend((x * kf) as i32 + ox, (y * kf) as i32 + oy, if oy == 0 { soil(0x8a6f78) } else { soil(0x4c3a44) }, a); } }
        }
        // whoever has come into the patch since passes in front: someone solid, not a blade of grass that
        // sways, nor the whole garden in another light (how much most of it has changed does not count)
        if !dig.was.is_empty() && dig.was.len() == ((gx1 - gx0) * (gy1 - gy0)) as usize {
            let now = |i: usize| garden.px[((gy0 + i as i32 / (gx1 - gx0)) * w + gx0 + i as i32 % (gx1 - gx0)) as usize];
            let mut d: Vec<f32> = Vec::with_capacity(dig.was.len());
            let light = [0, 1, 2].map(|q| { d.clear(); d.extend(dig.was.iter().enumerate().map(|(i, p)| now(i)[q] - p[q])); let m = d.len() / 2; *d.select_nth_unstable_by(m, f32::total_cmp).1 });
            let new = |x: i32, y: i32| (gx0..gx1).contains(&x) && (gy0..gy1).contains(&y) && {
                let i = ((y - gy0) * (gx1 - gx0) + x - gx0) as usize; let (p, c) = (dig.was[i], now(i)); (0..3).map(|q| (c[q] - p[q] - light[q]).abs()).sum::<f32>() > 70.0
            };
            for y in gy0..gy1 { for x in gx0..gx1 {
                if new(x, y) && [-2, -1, 1, 2].iter().filter(|&&d| new(x + d * k, y)).count() >= 2 && (new(x, y - 2 * k) || new(x, y + 2 * k)) { let i = (y * w + x) as usize; self.cv.px[i] = garden.px[i]; }
            } }
        }
        l.mole = Some(dig);
    }
}

#[cfg(test)]
mod life_tests {
    use super::*;

    /// When each of them next comes after `LIFE_FROM` (or 0), for renders (ignored).
    #[test]
    #[ignore]
    fn life_times() {
        let from: f64 = std::env::var("LIFE_FROM").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        for (who, key, every, len) in [("mouse", 640, 170.0, 15.0), ("ants", 650, 210.0, 95.0), ("spider", 660, 190.0, 46.0), ("moth", 670, 75.0, 38.0), ("mole", 720, 140.0, 34.0)] {
            let mut t = from; let mut v = vec![];
            while v.len() < 4 { if let Some((n, s)) = spell(t, key, every, len) { v.push(format!("{:.1} (n {n})", t - s)); t += len; } t += 0.25; }
            println!("{who}: {}", v.join(", "));
        }
        let side = |n: i32| (hsh(n, 620) * 2.0) as i32;
        println!("cat walks: {:?}", (1..20).filter(|&n| side(n) != side(n - 1)).map(|n| n * CAT_STAY as i32).collect::<Vec<_>>());
    }

    /// A sheet of one creature's motion: `LIFE_OUT=file.png LIFE_WHO=cat LIFE_FROM=s LIFE_STEP=s LIFE_N=n`,
    /// `LIFE_K=2` for HD, `LIFE_BOX=40x24` std px, `LIFE_WAKE=s`: the cat is woken then (ignored).
    #[test]
    #[ignore]
    fn life_sheet() {
        let Ok(out) = std::env::var("LIFE_OUT") else { return }; let var = |n: &str, d: &str| std::env::var(n).unwrap_or(d.into()); let num = |n: &str, d: &str| var(n, d).parse::<f64>().unwrap();
        let (who, k, n, from, step) = (var("LIFE_WHO", "cat"), num("LIFE_K", "2") as i32, num("LIFE_N", "24") as i32, num("LIFE_FROM", "100"), num("LIFE_STEP", "0.25"));
        let bx = var("LIFE_BOX", "40x24"); let (bw, bh) = bx.split_once('x').map(|(a, b)| (a.parse::<i32>().unwrap() * k, b.parse::<i32>().unwrap() * k)).unwrap();
        let (mut l, garden, z) = hill(SIZES[0], k, from - 0.5); let cols = num("LIFE_COLS", "6") as i32; let big = 8 / k;
        let mut sheet = Canvas::new(cols * (bw + 2), (n + cols - 1) / cols * (bh + 2)); let mut at = None;
        for i in 0..n {
            let t = from + i as f64 * step; if let Ok(w) = std::env::var("LIFE_WAKE") { l.life.wake = w.parse().unwrap(); if t < l.life.wake { l.life.wake = -99.0; } }
            live_frame(&mut l, z, k, &[], &LiveMach::default(), &garden, t, num("LIFE_HOUR", "23"), false);
            if at.is_none() { at = l.life.seen.iter().find(|q| q.0 == who).map(|q| (q.1 as i32 * k - bw / 2, q.2 as i32 * k - bh * 3 / 4)); }
            let (x0, y0) = at.unwrap_or((0, 0));
            for y in 0..bh { for x in 0..bw { sheet.set(i % cols * (bw + 2) + x, i / cols * (bh + 2) + y, l.cv.get(x0 + x, y0 + y)); } }
        }
        let (w, h) = (sheet.w * big, sheet.h * big);
        let rgb: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| sheet.get(x / big, y / big).map(|v| v.clamp(0.0, 255.0) as u8)).collect();
        crate::render::write_png(&out, w as usize, h as usize, &rgb).unwrap();
    }
    /// The whole page with the demo's agents, as `--demo --view 8 --png` writes it, from the test build:
    /// `LIFE_PAGE=file.mvg LIFE_SIZE=128x72` and the `ROOTOP_SNAP_*`, `ROOTOP_DEMO_*` settings (ignored).
    #[test]
    #[ignore]
    fn life_page() {
        let Ok(out) = std::env::var("LIFE_PAGE") else { return }; let size = std::env::var("LIFE_SIZE").unwrap_or("128x72".into());
        let (w, h) = size.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap();
        crate::ui::DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
        crate::ui::snapshot_png(Default::default(), 8, w, h, &out).unwrap();
    }
    const SIZES: [(u16, u16); 4] = [(128, 71), (200, 52), (120, 37), (240, 65)];
    fn ag(id: &str, wait: Option<f64>) -> LiveAg {
        LiveAg { id: id.into(), provider: "claude".into(), project: "demo-lab".into(), model: "opus-5.5".into(), work: wait.is_none().then_some(crate::tokens::state::Activity::Writing), wait: wait.map(|t| (false, t)), ..LiveAg::default() }
    }
    /// A hill of this size with a garden over it, a few at work, at clock `t`.
    fn hill((w, h): (u16, u16), k: i32, t: f64) -> (Live, Canvas, LiveSize) {
        let z = LiveSize::fit(w as i32, h as i32, |h| h - 8).unwrap();
        let mut garden = Canvas::new(w as i32 * 2 * k, z.garden_rows() * 4 * k); garden.px.fill([40.0, 60.0, 110.0]);
        let mut l = Live::default(); l.life.sky = Some(Sky { season: crate::ui::garden::Season::Winter, beds: 60, out: vec![] });
        live_frame(&mut l, z, k, &[ag("a1", None), ag("b2", None), ag("c3", None)], &LiveMach::default(), &garden, t, 23.0, false);
        (l, garden, z)
    }
    /// The small life alone at `t` (no agents): who was seen where.
    fn alone(l: &mut Live, s: &mut Sc, garden: &Canvas, t: f64) -> Vec<(&'static str, f32, f32, f32)> {
        let m = mach_of(&LiveMach::default(), 1);
        let cx = Cx { t0: t, rw: l.rw.as_ref().unwrap(), sim: l.sim.as_ref().unwrap(), ags: &[], ats: &[], m: &m, t, ask: 0, turn: 0, oldest: 0.0, subs: 0, chalk: (0, 0, 0.0), duos: &[], mood: &[] };
        s.t = t; s.rw_life(&cx, &l.ground.lmap, &mut l.life); s.life_mole(&cx, garden, &mut l.life);
        l.life.seen.clone()
    }

    /// Over half an hour at every size: at 16 frames a second nobody moves more than a px a frame, and they
    /// come and go only where they cannot be seen to (faded out, or in their holes). Everyone has a turn.
    #[test]
    fn the_small_life_never_jumps() {
        for (i, size) in SIZES.into_iter().enumerate() {
            let (mut l, garden, _) = hill(size, 1, 10.0);
            let mut s = Sc::new(size.0 as i32, size.1 as i32, 1, true, 0.0); s.top = 0;
            let mut had: std::collections::BTreeMap<&str, (f32, f32, f32)> = Default::default(); let mut met = std::collections::BTreeSet::new();
            for f in 0..if i == 0 { 1800 * 16 } else { 500 * 16 } {
                let t = 10.0 + f as f64 / 16.0;
                // (in the second, the sky burns for a while every minute and a half: it comes on in 4 s)
                if i == 1 { let u = t % 90.0; s.heat = 1.0 + 2.0 * (((u - 40.0) / 4.0).clamp(0.0, 1.0) - ((u - 60.0) / 8.0).clamp(0.0, 1.0)) as f32; }
                let now: std::collections::BTreeMap<_, _> = alone(&mut l, &mut s, &garden, t).into_iter().map(|q| (q.0, (q.1, q.2, q.3))).collect();
                for (who, &(x, y, a)) in &now {
                    met.insert(*who);
                    let faint = |a: f32| a <= 0.25;
                    match had.get(who) {
                        Some(&(x0, y0, a0)) if !(faint(a) && faint(a0)) => assert!((x - x0).abs() <= 1.05 && (y - y0).abs() <= 1.05, "{size:?} {who} at {t:.2}: ({x0:.1},{y0:.1}) to ({x:.1},{y:.1})"),
                        None if f > 0 => assert!(faint(a), "{size:?} {who} at {t:.2} appears at {a:.2}"),
                        _ => {}
                    }
                }
                for (who, q) in &had { if f > 0 && !now.contains_key(who) { assert!(q.2 <= 0.25, "{size:?} {who} at {t:.2} vanishes from {:.2}", q.2); } }
                had = now;
            }
            if i == 0 { for who in ["cat", "mouse", "spider", "moth", "mole", "firefly", "flake"] { assert!(met.contains(who), "no {who} in half an hour: {met:?}"); } }
        }
    }

    /// Calm, the small life is one still picture: the cat, asleep.
    #[test]
    fn calm_the_small_life_is_still() {
        for k in [1, 2] {
            let (mut l, garden, _) = hill(SIZES[0], k, 10.0);
            let mut at = |t: f64| { let mut s = Sc::new(128, 71, k, true, t); s.top = 0; s.calm = true; alone(&mut l, &mut s, &garden, t); s.cv.px };
            let a = at(100.0);
            for t in [101.3, 333.0, 2000.0] { assert!(a == at(t), "k {k}: changed by {t}"); }
        }
    }

    /// Grass that sways behind the mole stays behind it; someone who walks by passes in front.
    #[test]
    fn whoever_passes_the_mole_is_in_front() {
        for k in [1, 2] {
            let (mut l, garden, _) = hill(SIZES[0], k, 10.0);
            let mut shot = |g: &Canvas, t: f64| { let mut s = Sc::new(128, 71, k, true, 0.0); s.top = 0; let v = alone(&mut l, &mut s, g, t); (s.cv, v) };
            let t = (0..4000).map(|i| i as f64 * 0.25).find(|&t| spell(t, 720, 140.0, 34.0).is_some_and(|z| z.1 < 0.3)).unwrap();
            shot(&garden, t); let (plain, seen) = shot(&garden, t + 14.0);
            let (_, x, y, _) = *seen.iter().find(|z| z.0 == "mole").expect("the mole is up"); let (x, y) = (x as i32 * k, y as i32 * k);
            let paint = |hw: i32| { let mut g = Canvas::new(garden.w, garden.h); g.px.clone_from(&garden.px); for yy in y - 5 * k..y + k { for xx in x - hw..=x + hw { g.set(xx, yy, [250.0, 250.0, 250.0]); } } g };
            assert!(shot(&paint(0), t + 14.0).0.px == plain.px, "k {k}: a blade of grass over the mole");
            assert_eq!(shot(&paint(4 * k), t + 14.0).0.get(x, y - 2 * k), [250.0, 250.0, 250.0], "k {k}: the mole over a passer-by");
            // (the sun comes up while it is out: the garden is another colour all over, and it is still there)
            let mut dawn = Canvas::new(garden.w, garden.h); dawn.px.fill([150.0, 130.0, 120.0]);
            assert_eq!(shot(&dawn, t + 14.0).0.get(x, y - 2 * k), plain.get(x, y - 2 * k), "k {k}: the mole gone with the light");
            // (somebody stands there when it would begin: not this time, even after they have gone)
            for out in [vec![(x / k) as f32], vec![]] {
                let began = out.is_empty(); l.life.sky.as_mut().unwrap().out = out; if !began { l.life.mole = None; }
                let mut s = Sc::new(128, 71, k, true, 0.0); s.top = 0;
                assert!(!alone(&mut l, &mut s, &garden, t + 14.0).iter().any(|z| z.0 == "mole"), "k {k}: the mole in front of someone");
            }
        }
    }

    /// A turn that finishes wakes the cat; it settles again, and news while it is up does not start it over.
    #[test]
    fn the_cat_wakes_when_a_turn_finishes() {
        let (mut l, garden, z) = hill(SIZES[0], 2, 10.0);
        assert!(10.5 - l.life.wake > CAT_UP);
        for (t, since) in [(11.0, 10.9), (14.0, 13.9)] {
            live_frame(&mut l, z, 2, &[ag("a1", Some(since)), ag("b2", None)], &LiveMach::default(), &garden, t, 23.0, false);
            assert_eq!(l.life.wake, 11.0);
        }
    }

    /// They live behind the agents: with them or without, every agent's face is the same (but for
    /// the little that shows through the thin dark line round it).
    #[test]
    fn no_face_is_ever_covered() {
        let mut faces = 0;
        let ids = ["a1", "b2", "c3", "d4", "e5", "f6", "a7", "b8", "c9", "d0"];
        for size in SIZES { for t in [48.0, 60.0, 79.0, 97.0, 101.0, 140.0] {
            let (mut l, garden, z) = hill(size, 1, t - 30.0); l.life.off = true; let (mut m, _, _) = hill(size, 1, t - 30.0);
            let acts = [A::Writing, A::Reading, A::Running, A::Web, A::Delegating, A::Thinking];
            let ags: Vec<LiveAg> = ids.iter().enumerate().map(|(i, id)| LiveAg { work: Some(acts[i % 6]), ..ag(id, None) }).collect();
            for l in [&mut l, &mut m] { for f in [-30.0, 0.0] { l.sim = None; live_frame(l, z, 1, &ags, &LiveMach::default(), &garden, t + f, 23.0, false); } }
            assert!(l.cv.px != m.cv.px, "{size:?} at {t}: the small life is nowhere");
            for id in ids {
                let Some((x, y, _, tall)) = m.body(id, t) else { continue }; faces += 1;
                for yy in (y - tall * 0.62) as i32..(y - tall * 0.3) as i32 { for xx in x as i32 - 2..=x as i32 + 2 { let (a, b) = (l.cv.get(xx, yy), m.cv.get(xx, yy)); assert!((0..3).all(|c| (a[c] - b[c]).abs() < 8.0), "{size:?} at {t}: {id}'s face at ({xx},{yy}): {a:?} or {b:?}"); } }
            }
        } }
        assert!(faces > 150, "only {faces} faces looked at");
    }
    use crate::tokens::state::Activity as A;
}
