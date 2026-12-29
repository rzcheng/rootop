//! The Sky Garden's frame: the cached layer (rebuilt in slices, crossfaded in) and everything
//! that moves over it. All motion is a function of the scene time `t`; speeds are capped at one
//! HD px per frame at the app's frame rate.
use super::px::*;
use super::rig;
use super::world::{self, BedGeo, Builder, Data, Geo, Inputs, K, Layer, MoodBits, SkelKey, Spots};
use crate::ui::canvas::Canvas;
use crate::ui::garden::{Garden, HdFrame, SceneIn};
use crate::ui::tree::Skeleton;
use std::time::Instant;

#[cfg(test)]
thread_local! {
    /// tests: time spent per part of the frame (s), for `hd_bench`
    pub static PROF: std::cell::RefCell<Vec<(&'static str, f64)>> = const { std::cell::RefCell::new(vec![]) };
}
#[cfg(test)]
fn prof(k: &'static str, t0: &mut Instant) {
    let d = t0.elapsed().as_secs_f64();
    PROF.with(|p| {
        let mut p = p.borrow_mut();
        match p.iter_mut().find(|e| e.0 == k) {
            Some(e) => e.1 += d,
            None => p.push((k, d)),
        }
    });
    *t0 = Instant::now();
}

#[cfg(test)]
fn diff_why(a: &Inputs, b: &Inputs) -> &'static str {
    if (a.w, a.h, a.gy) != (b.w, b.h, b.gy) {
        "rebuild: size"
    } else if a.skel != b.skel {
        "rebuild: tree"
    } else if a.dress != b.dress {
        "rebuild: year"
    } else if a.rig != b.rig || a.ld != b.ld {
        "rebuild: light"
    } else if a.beds != b.beds {
        "rebuild: beds"
    } else if a.spots != b.spots {
        "rebuild: spots"
    } else if a.cats != b.cats || a.low != b.low {
        "rebuild: disk"
    } else {
        "rebuild: other"
    }
}

/// How long a new layer crossfades in (s).
pub const FADE: f64 = 1.5;
/// The time budget for building a layer on one frame (ms): well under a frame.
const BUDGET_MS: f64 = 3.0;

pub struct Hd {
    /// the layer on show, and the one it is fading in from (with when the fade began)
    layer: Option<Layer>,
    old: Option<(Buf8, f64)>,
    building: Option<Builder>,
    /// build every layer at once (tests, recordings, the postcard): frames are deterministic
    pub sync: bool,
    pub calm: bool,
    /// while someone turns the sky to another hour: that hour. The layer is made for it at once and
    /// fades in while the light goes there, rather than once the light has arrived
    pub ahead: Option<f64>,
    /// actors: the sprouts' play, the bees, the wyrm
    pub play: super::play::Play,
    /// the thermometer's eased reading
    thermo: f32,
    frame: Option<HdFrame>,
    /// the layer fading out (its water and sap fade out with it), and when it began to
    prev: Option<(Layer, f64)>,
    /// the world's own clock: water, sap and beads; it pauses in calm (never jumps)
    wt: f64,
    wt_last: f64,
    /// today's blossoms (100k each, honey per 1M) and how far the newest has opened
    tok: (u32, f32),
    tints: Vec<Rgb>,
    /// a half-size canvas for the borrowed standard signals
    scratch: Option<Canvas>,
    /// the standard look's actors, drawn the HD way
    cast: super::cast::Cast,
    actors_buf: Vec<crate::ui::canvas::Actor>,
    /// tests: standard-look pixels painted into the scratch while its actors were being
    /// collected (a 1× sprite that would show at 2×; there must be none)
    #[cfg(test)]
    pub ld_px: usize,
    /// where the pond was dug (it stays while it can: see `spots`)
    pond_was: Option<(i32, i32)>,
    /// on fire: how far the fire is in, the pond simmering and turned to lava, the volcano
    /// awake (eased on real time), and when its plume began (world clock)
    fire: super::fire::Ramp,
    /// the tree panel's Elder Moss, on the pine's swing
    elder: crate::ui::elder::Elder,
}

impl Default for Hd {
    fn default() -> Self {
        Hd {
            layer: None,
            old: None,
            building: None,
            sync: false,
            calm: false,
            ahead: None,
            play: Default::default(),
            thermo: 0.0,
            frame: None,
            prev: None,
            wt: 0.0,
            wt_last: f64::NAN,
            tok: (0, 1.0),
            tints: vec![],
            scratch: None,
            cast: Default::default(),
            actors_buf: vec![],
            #[cfg(test)]
            ld_px: 0,
            pond_was: None,
            fire: Default::default(),
            elder: Default::default(),
        }
    }
}

/// The room left for the beds to grow before the pond has to move: two more runs (HD px).
const POND_SLACK: f32 = 60.0;

/// The HD Seedwyrm's flight length from this crown: it sets off inside the crown and leaves
/// over the left edge at `FLIGHT_V`, easing up to speed (the same at any frame rate).
pub fn flight_dur(s: &Skeleton) -> f32 {
    let x0 = (s.x0 + 0.45 * (s.x1 - s.x0)) * K;
    (x0 + 90.0) / super::play::FLIGHT_V + 0.9
}

/// The beds in HD px.
fn bed_geos(si: &SceneIn) -> Vec<BedGeo> {
    si.beds
        .iter()
        .map(|b| BedGeo {
            x0: (b.x0 as f32 * K) as i32,
            x1: ((b.x1 + 1) as f32 * K) as i32,
            slots: b.sprouts.iter().map(|s| s.x as f32 * K + 11.0).collect(),
            lift: (b.lift as f32 * K) as i32,
        })
        .collect()
}

/// Where play happens on the meadow between the beds and the knoll (HD px): left to right the
/// pond, leapfrog and the tower, each only when it fits; the swing hangs from the long limb.
pub fn spots(w: i32, h: i32, beds: &[BedGeo], right_x: i32, s: &Skeleton, pond_was: Option<(i32, i32)>) -> Spots {
    let mut sp = Spots::default();
    if h < world::SMALL_H {
        return sp; // a thin ledge: no room to roam
    }
    let end = beds.iter().map(|b| b.x1).max().unwrap_or(0) as f32;
    let flat = ((right_x - 2) as f32 * K).min(w as f32 - 20.0);
    let fits = |x: f32| x >= end + 22.0 && x + 54.0 <= flat;
    // the pond stays where it was dug while it fits there (clear of the beds and in the window;
    // beds that shrink leave it be); when it has to move it is dug with room for two more runs
    // before the beds reach it, so a run more or less doesn't move it (or the play spots past it)
    let kept = pond_was.map(|p| p.0 as f32 - 4.0).filter(|&x| fits(x));
    let mut x = kept.unwrap_or(if fits(end + 22.0 + POND_SLACK) { end + 22.0 + POND_SLACK } else { end + 22.0 });
    if fits(x) {
        sp.pond = Some(((x + 4.0) as i32, (x + 50.0) as i32));
        // the dive tower: its base 16 px from the water, its members waiting 22 and 44 px left
        // of it, all clear of the beds' end and the mailbox
        let bx = x + 4.0 - 16.0;
        if bx - 44.0 - 10.0 >= end + 14.0 {
            sp.dive = Some(bx);
        }
        x += 70.0;
    }
    if x + 3.0 * world::LEAP_GAP + 16.0 <= flat {
        sp.leap = Some(x + 6.0);
        x += 3.0 * world::LEAP_GAP + 34.0;
    }
    let before_tower = x;
    if x + 48.0 <= flat {
        sp.tower = Some(x + 24.0);
        x += 56.0;
    }
    // the swing: mid-bough where the standard tree ties it, or the clear stretch of the bough
    // nearest that (past the other spots and the bough's thin tip, high enough to swing under); with no room past the tower, the swing takes the tower's place
    let swing_at = |x: f32, gap: f32| -> Option<f32> {
        let (path, _, _) = s.limbs.first()?;
        let tx = s.tx * K;
        let tip = path.iter().map(|p| p.0).fold(f32::MAX, f32::min) * K;
        // (where the standard tree ties it: mid-bough)
        let tie = s.swing.map(|sg| (sg.ax[0] + sg.ax[1]) / 2.0 * K).unwrap_or(tip);
        let near = |v: f32| (v - tie).abs();
        let mut best = None;
        for seg in path.windows(2) {
            let ((ax, ay), (bx, by)) = (seg[0], seg[1]);
            for k in 0..=8 {
                let f = k as f32 / 8.0;
                let (lx, ly) = ((ax + (bx - ax) * f) * K, (ay + (by - ay) * f) * K);
                let ground = s.surf(lx / K) * K;
                // (the clear point nearest the tie, in from the bough's thin tip)
                if lx > x + gap && lx > tip + 14.0 && lx < tx - 26.0 && ground - ly > 34.0 && best.is_none_or(|b: f32| near(lx) < near(b)) {
                    best = Some(lx);
                }
            }
        }
        best
    };
    sp.swing = swing_at(x, 10.0);
    if sp.swing.is_none() && sp.tower.is_some() {
        sp.swing = swing_at(before_tower, 10.0);
        if sp.swing.is_some() {
            sp.tower = None;
        }
    }
    if sp.swing.is_none() && sp.pond.is_some() {
        // (a short meadow: the swing hangs just past the pond's bank)
        sp.swing = swing_at(x, -12.0);
    }
    // night: seats along the island's edge, past the pond (there's room for up to five)
    let seats = sp.pond.map(|p| p.1 as f32 + 16.0).unwrap_or(end + 30.0);
    if seats + 24.0 * 4.0 <= flat {
        sp.sit = Some((seats, 24.0));
    }
    sp
}

impl Hd {
    pub fn new() -> Self {
        Hd::default()
    }

    /// The scene x (HD px) the HUD pills end at: left of the crown, or `None` when the sky above
    /// the crown is free for them (`pill_h` HD px).
    pub fn hud_right(&self, pill_h: i32) -> Option<i32> {
        let l = self.layer.as_ref()?;
        if l.owner.y0 >= pill_h + 4 { None } else { Some((l.geo.cx0 - 4.0) as i32) }
    }

    /// Tests: how far each of the standard look's actors has faded in (key, 0..1).
    #[cfg(test)]
    pub fn cast_fades(&self) -> Vec<(String, f32)> {
        self.cast.fades.clone()
    }

    /// The next frame's layer is made at once and shows at once (a snapshot of a sky just turned).
    pub fn fresh(&mut self) {
        (self.layer, self.old, self.building, self.prev) = (None, None, None, None);
    }

    /// The layer on show (tests).
    #[cfg(test)]
    pub fn layer(&self) -> Option<&Layer> {
        self.layer.as_ref()
    }

    /// Draw one frame of the Sky Garden into `cv` (already sized to 4×8 px a cell).
    pub fn draw(&mut self, cv: &mut Canvas, si: &SceneIn, g: &mut Garden) {
        let (lw, lh) = (cv.w / K as i32, cv.h / K as i32);
        let fr = g.hd_frame(lw, lh, si, self.calm, &flight_dur);
        self.draw_frame(cv, si, g, fr, true);
    }

    /// The Disk view's tree panel (`cv` sized to 4×8 px a cell): the Guardian on its own, fitted
    /// to the panel as the standard panel fits it, on its island over the cloud sea, its crown
    /// ripening with the disk and its roots carrying the memory. No beds and no play.
    pub fn draw_tree_panel(&mut self, cv: &mut Canvas, si: &SceneIn, g: &mut Garden) {
        let (lw, lh) = (cv.w / K as i32, cv.h / K as i32);
        let fr = g.hd_panel_frame(lw, lh, si.disk_low > 0.5);
        self.draw_frame(cv, si, g, fr, false);
    }

    /// A frame of the world from `fr` (the tree and the ground line); `garden`: the garden strip
    /// (its beds, play, borrowed signals and thermometer) rather than the tree panel.
    fn draw_frame(&mut self, cv: &mut Canvas, si: &SceneIn, g: &mut Garden, fr: HdFrame, garden: bool) {
        let (w, h) = (cv.w, cv.h);
        cv.overlays.clear();
        (cv.ox, cv.oy, cv.clip_y) = (0, 0, i32::MAX);
        let gy = fr.gy * K as i32;
        let beds = if garden { bed_geos(si) } else { vec![] };
        let sp = if garden { spots(w, h, &beds, si.right_x, &fr.skel, self.pond_was) } else { Spots::default() };
        if sp.pond.is_some() {
            self.pond_was = sp.pond;
        }
        let ld = si.heat.round().clamp(0.0, 3.0) as i32;
        let winter = si.season == crate::ui::garden::Season::Winter;
        // the layer's light changes every two minutes of the clock and at each strain level
        let two = |hour: f64| (hour * 30.0).round() / 30.0;
        let hq = two(si.hour);
        let mood = rig::rig(self.ahead.map_or(hq, two), ld as f32, winter);
        let td = &g.tree_data;
        // (the crown ripens visibly in 1% steps of the disk; finer changes keep the layer)
        let q = |v: f32| (v * 100.0).round() as u16;
        let data = Data { cats: td.cats, swap: (td.swap * 20.0).round() / 20.0, big_fruit: td.big_fruit };
        let inp = Inputs {
            w,
            h,
            gy,
            skel: SkelKey::of(&fr.skel),
            rig: mood.key_bits(),
            mood: MoodBits(vec![]),
            ld,
            beds: beds.clone(),
            spots: sp.clone(),
            cats: td.cats.map(q),
            low: si.disk_low > 0.5,
            pressure: td.pressure,
            big_fruit: td.big_fruit,
            no_islets: crate::ui::works::sky::no_islets(),
            dress: g.extras.year.dress(),
        };
        #[cfg(test)]
        let mut pt = Instant::now();
        self.update_layer(inp, &fr, beds, sp, mood, data, si.t);
        #[cfg(test)]
        prof("layer", &mut pt);
        self.compose(cv, si.t);
        #[cfg(test)]
        prof("compose", &mut pt);
        let dt = if self.wt_last.is_nan() { 0.0 } else { (si.t - self.wt_last).clamp(0.0, 0.5) };
        self.wt_last = si.t;
        if !self.calm {
            self.wt += dt;
        }
        // a new blossom opens over a second
        let nb = (td.tok_m * 10.0).floor().max(0.0) as u32;
        if nb != self.tok.0 {
            self.tok = (nb, if nb > self.tok.0 && dt > 0.0 { 0.0 } else { 1.0 });
        }
        self.tok.1 = (self.tok.1 + dt as f32).min(1.0);
        self.ease_fire(si.heat, dt as f32);
        self.tints = td.tok_split.iter().filter(|s| s.1 > 0.05).map(|s| s.0).collect();
        // the characters' light: the hour's rig every two minutes, the strain eased in steps of a
        // twentieth (a colour step that small never shows; their baked poses keep)
        let live = rig::rig(hq, (si.heat * 20.0).round() / 20.0, winter);
        // the layer fading out takes its water and sap with it
        if let Some((pl, t0)) = self.prev.as_ref()
            && si.t - t0 < FADE
            && pl.img.w == w
            && pl.img.h == h
        {
            let u = ease(((si.t - t0) / FADE) as f32);
            let l = Light::new(live, w as f32, pl.geo.horizon as f32);
            self.moving_world(&mut Faded { cv, a: 1.0 - u }, pl, &l, td.mem, td.pressure, td.swap);
        }
        // (a layer of another size is never drawn from: its geometry is for another canvas)
        let fits = |l: &&Layer| l.img.w == w && l.img.h == h;
        if let Some(layer) = self.layer.as_ref().filter(fits) {
            let l = Light::new(live, w as f32, layer.geo.horizon as f32);
            let a = match self.prev.as_ref() {
                Some((pl, t0)) if si.t - t0 < FADE && pl.img.w == w && pl.img.h == h => ease(((si.t - t0) / FADE) as f32),
                _ => 1.0,
            };
            self.moving_world(&mut Faded { cv, a }, layer, &l, td.mem, td.pressure, td.swap);
            #[cfg(test)]
            prof("world", &mut pt);
        }
        // the tree panel: Elder Moss swings on the pine's swing
        if let Some(layer) = self.layer.as_ref().filter(fits).filter(|_| !garden)
            && let Some(sg) = layer.swing
        {
            let l = Light::new(live, w as f32, layer.geo.horizon as f32);
            let theta = crate::ui::elder::swing_theta(si.t, self.calm, &sg);
            let rope = crate::ui::pine::ROPE.map(|c| l.tone(c, 0.85, Some(0.45)));
            let plank = crate::ui::pine::PLANK.map(|c| l.tone(c, 0.8, Some(0.5)));
            let (sx, sy) = crate::ui::pine::swing(cv, &sg, 2, theta, rope, plank, true);
            let md = crate::ui::tree::Mood { night: live.night(), dusk: live.grade_k > 0.2, hot: ld >= 3, sweaty: ld == 2 };
            self.elder.draw(cv, sx, sy, 2, md, si.t, &sg, self.calm);
        }
        if let Some(layer) = self.layer.as_ref().filter(fits).filter(|_| garden) {
            let l = Light::new(live, w as f32, layer.geo.horizon as f32);
            g.extras.hd_behind(cv, &crate::ui::extras::HdScene { si, layer, l: &l });
            #[cfg(test)]
            prof("extras", &mut pt);
            self.play.draw(cv, layer, &l, si, &fr, g, self.calm);
            #[cfg(test)]
            prof("play", &mut pt);
            self.borrowed(cv, si, g, &l);
            #[cfg(test)]
            prof("borrowed", &mut pt);
            // (eased on real time: about 0.4 s, at any frame rate)
            self.thermo += (si.cpu - self.thermo) * (1.0 - (-dt / 0.4).exp()) as f32;
            super::sprites::thermo(cv, &l, 12.0, 8.0, self.thermo, si.heat, self.wt, self.calm);
            #[cfg(test)]
            self.play.probe.borrow_mut().push(("hud:thermo".into(), 12.0, 8.0));
        }
        if si.fade < 1.0 {
            let f = ease(si.fade);
            for p in cv.px.iter_mut() {
                *p = mix(crate::ui::color::BG, *p, f);
            }
        }
        self.frame = Some(fr);
    }

    /// The fire's eased states: it grows in over 2.5 s from strain 2.5 (and dies down the same
    /// way); the pond simmers from 2.2 (1.5 s) and turns to lava over 3.5 s; once the fire is
    /// mostly in, the volcano wakes over 4 s and its plume starts.
    fn ease_fire(&mut self, heat: f32, dt: f32) {
        let on = heat >= 2.5;
        let f = &mut self.fire;
        let step = |v: f32, target: bool, secs: f32| v + ((target as i32 as f32) - v).clamp(-dt / secs, dt / secs);
        let burn = step(f.k, on, 2.5);
        f.k = burn;
        f.simmer = step(f.simmer, heat >= 2.2, 1.5);
        f.lava = step(f.lava, on, 3.5);
        let was = f.wake;
        f.wake = step(f.wake, on && burn > 0.6, 4.0);
        if was == 0.0 && f.wake > 0.0 {
            f.plume_t0 = self.wt;
        }
    }

    /// The fire's states eased for drawing.
    fn fire_ramp(&self) -> super::fire::Ramp {
        let f = &self.fire;
        super::fire::Ramp { k: ease(f.k), simmer: ease(f.simmer), lava: ease(f.lava), wake: ease(f.wake), plume_t0: f.plume_t0 }
    }

    /// Keep the layer in step with its inputs: a change starts a new build (in slices, or at
    /// once when `sync`); a finished build crossfades in from what was on show.
    #[allow(clippy::too_many_arguments)]
    fn update_layer(&mut self, inp: Inputs, fr: &HdFrame, beds: Vec<BedGeo>, sp: Spots, mood: Mood, data: Data, t: f64) {
        let (inp_w, inp_h) = (inp.w, inp.h);
        let current = self.layer.as_ref().is_some_and(|l| l.inp == inp);
        let pending = self.building.as_ref().is_some_and(|b| b.inp == inp);
        if !current && !pending {
            #[cfg(test)]
            {
                let why = match (self.layer.as_ref(), self.building.as_ref()) {
                    (Some(l), _) => diff_why(&l.inp, &inp),
                    _ => "first",
                };
                PROF.with(|p| p.borrow_mut().push((why, 0.0)));
            }
            let geo = Geo::new(inp.w, inp.h, inp.gy, &fr.skel, beds, sp);
            self.building = Some(Builder::new(inp, geo, mood, data));
        }
        // the first layer, and the one for a new size, are built at once: nothing is ever drawn
        // from a layer of another size (a resize is rare; its one long frame is fine)
        let first = self.layer.as_ref().is_none_or(|l| l.img.w != inp_w || l.img.h != inp_h);
        if let Some(b) = self.building.as_mut() {
            if self.sync || first {
                while !b.step() {}
            } else {
                // (someone waits for it: a little more of each frame)
                let budget = if self.ahead.is_some() { 4.0 * BUDGET_MS } else { BUDGET_MS };
                let t0 = Instant::now();
                while !b.done() && t0.elapsed().as_secs_f64() * 1000.0 < budget {
                    b.step();
                }
            }
            if b.done() {
                let fresh = self.building.take().expect("builder").into_layer();
                if let Some(prev) = self.layer.as_ref() {
                    // fade from what was on show (scaled to the new size when it changed)
                    let from = match &self.old {
                        Some((o, t0)) if t - t0 < FADE => blend_now(o, &prev.img, ((t - t0) / FADE) as f32),
                        _ => prev.img.clone(),
                    };
                    self.old = Some((fit(&from, fresh.inp.w, fresh.inp.h), t));
                }
                let prev = self.layer.replace(fresh);
                self.prev = prev.map(|p| (p, t));
            }
        }
    }

    /// The standard look's actors the Sky Garden has no logic of its own for (the Lantern, bees
    /// that wait for you or fly their work): the standard code places and moves them over a
    /// half-size scratch, describing each one (`Canvas::actors`) instead of painting it, and
    /// they're drawn here the HD way.
    fn borrowed(&mut self, cv: &mut Canvas, si: &SceneIn, g: &mut Garden, l: &Light) {
        let has_calls = si.beds.iter().any(|b| !b.calls.is_empty());
        if g.lanterns.is_empty() && !has_calls && g.trails.flights.is_empty() && g.trails.homing.is_empty() {
            return;
        }
        let (w, h) = (cv.w / 2, cv.h / 2);
        let sc = self.scratch.get_or_insert_with(|| Canvas::new(w, h));
        sc.resize(w, h);
        (sc.pxc, sc.pyr, sc.density) = (2, 4, 1);
        (sc.ox, sc.oy, sc.clip_y) = (0, 0, i32::MAX);
        sc.actors = Some(std::mem::take(&mut self.actors_buf));
        #[cfg(test)]
        sc.px.fill([1.0, 2.0, 3.0]);
        g.hd_overlay(sc, si);
        #[cfg(test)]
        {
            self.ld_px += sc.px.iter().filter(|p| **p != [1.0, 2.0, 3.0]).count();
        }
        let mut actors = sc.actors.take().unwrap_or_default();
        cv.overlays.append(&mut sc.overlays);
        self.cast.draw(cv, l, &actors, si.t, self.calm);
        #[cfg(test)]
        self.play.probe.borrow_mut().extend(self.cast.drawn.iter().cloned());
        actors.clear();
        self.actors_buf = actors;
    }

    /// The layer (crossfading from the previous one) into the frame.
    fn compose(&mut self, cv: &mut Canvas, t: f64) {
        let Some(layer) = self.layer.as_ref() else { return };
        let img = &layer.img;
        if img.w != cv.w || img.h != cv.h {
            // a resize: the old layer stretched to the new size until the new one is built
            let tmp = fit(img, cv.w, cv.h);
            for (d, s) in cv.px.iter_mut().zip(tmp.px.iter()) {
                *d = [s[0] as f32, s[1] as f32, s[2] as f32];
            }
            return;
        }
        let fade = self.old.as_ref().filter(|(o, t0)| t - t0 < FADE && o.w == img.w && o.h == img.h);
        match fade {
            Some((o, t0)) => {
                let u = ease(((t - t0) / FADE) as f32);
                for ((d, a), b) in cv.px.iter_mut().zip(o.px.iter()).zip(img.px.iter()) {
                    for i in 0..3 {
                        d[i] = a[i] as f32 + (b[i] as f32 - a[i] as f32) * u;
                    }
                }
            }
            None => {
                self.old = None;
                for (d, s) in cv.px.iter_mut().zip(img.px.iter()) {
                    *d = [s[0] as f32, s[1] as f32, s[2] as f32];
                }
            }
        }
    }

    /// The world's own motion: the waterfall and thread falls shimmer (colour only), sap runs
    /// down the dangling roots as far as RAM is used, beads climb the swap vessels, and at night
    /// the fruit glows like lanterns and fireflies loop.
    fn moving_world<P: Paint>(&self, cv: &mut P, layer: &Layer, l: &Light, mem: f32, pressure: u8, swap: f32) {
        let m = &l.m;
        let g = &layer.geo;
        let tt = self.wt;
        // today's tokens: a blossom per 100k, a honey bloom per 1M, spaced along the crown's top
        // (each one fades in as it opens)
        let top = &layer.crown_top;
        // (ten small blossoms fold into a honey bloom at each million; they keep 6 px apart, so a
        // heavy day shows as many honey blooms as fit)
        let n_all = self.tok.0 as usize;
        let room = (top.len() / 6).max(1);
        let honey = (n_all / 10).min(room);
        // (a crown with no top line has no room at all)
        let n = if top.is_empty() { 0 } else { (honey + n_all % 10).min(room) };
        for i in 0..n {
            let (x, y) = top[((i as f32 + 0.5) / n as f32 * top.len() as f32) as usize];
            let k = if i + 1 == n { self.tok.1 } else { 1.0 };
            let mut f = FadeP { cv: &mut *cv, a: k };
            if i < honey {
                world::blossom(&mut f, x, y + 1, HONEY, HONEY, true);
            } else {
                let tints = &self.tints;
                let c = if tints.is_empty() { hx(0xF3ECD9) } else { tints[i % tints.len()] };
                world::blossom(&mut f, x, y + 1, c, HONEY, false);
            }
        }
        // on fire: the fire world's motion (behind the falls and the characters)
        let ramp = self.fire_ramp();
        if let Some(f) = layer.fire.as_ref() {
            let burners = self.play.burners.borrow();
            super::fire::world(cv, layer, f, &ramp, tt, &burners, self.calm);
        }
        // the pond's waterfall: a crisp ribbon whose streaks slide down in colour only (a
        // lavafall once the pond has turned)
        if let Some((fx, y0, b, fw)) = layer.fall {
            fall(cv, m, g, fx, y0, fw, tt);
            if layer.fire.is_some() && ramp.lava > 0.0 {
                super::fire::lavafall(cv, g, (fx, y0, b, fw), tt, ramp.lava);
            }
        }
        super::fire::simmer(cv, g, tt, &ramp, self.calm);
        let island = |x: i32, y: i32| {
            let xf = x as f32;
            (y as f32) >= g.surf_at(xf) - 8.0 && (y as f32) <= g.under_at(xf) + 2.0
        };
        for &f in &layer.threads {
            // (the islets' falls run lava on fire)
            if layer.fire.is_some() {
                super::fire::lava_thread(cv, f, tt, Some(&island));
            } else {
                world::thread_fall(cv, m, f, tt, Some(&island));
            }
        }
        // sap: memory, down the roots
        const SAP: [Rgb; 3] = [hx(0x9ccbb8), hx(0xd6a865), hx(0xd07a5e)];
        let sap = SAP[pressure.min(2) as usize];
        for (j, pts) in layer.roots.iter().enumerate() {
            let reach = mem * (0.8 + 0.2 * hs(j as f32, 1.0));
            for (i, &(x, y, tt_)) in pts.iter().enumerate() {
                let w = 3.2 * (1.0 - tt_).powf(0.9) + 1.0;
                let sx = x - w / 2.0 + (w / 2.0).floor().max(1.0);
                if tt_ <= reach {
                    // the sap pulses down in held steps (colour only)
                    let ph = ((i as f64 - tt * 3.0).rem_euclid(6.0)) < 3.0;
                    cv.p(sx, y, if ph { mix(sap, WHITE, 0.15) } else { sap });
                } else {
                    // the leading drop: a crisp bead (it glows at night)
                    cv.p(sx, y, mix(sap, WHITE, 0.4));
                    cv.p(sx + 1.0, y, sap);
                    cv.p(sx, y + 1.0, sap);
                    let nk = cl((m.night - 0.3) / 0.4);
                    if nk > 0.0 {
                        cv.glow(sx, y, 4.0, sap, 0.3 * nk);
                    }
                    break;
                }
            }
        }
        // swap: mint beads climb the left vessel (out), cream ones come down the right (in)
        // (in the bark grooves either side of the sap gauge; hidden where the trunk runs
        // behind a pad)
        let cols = &layer.vessels;
        let nr = cols.len() as i32;
        let open = |x: f32, y: f32| layer.owner.get(x as i32, y as i32) == 0;
        if nr > 10 && swap > 0.005 {
            let (y0, y1) = ((nr as f32 * 0.12) as i32, nr - 3);
            let hh = (y1 - y0) as f32;
            for i in 0..4 {
                let k = ((i as f64 / 4.0 + tt * 0.07) % 1.0) as f32;
                let yi = (y1 as f32 - k * hh).round() as i32;
                let (lx, _) = cols[yi.clamp(0, nr - 1) as usize];
                let y = (layer.vessel_top + yi) as f32;
                // each bead fades in at the vessel's foot and out at its top (it never pops)
                let fa = sm(0.0, 0.08, k) * (1.0 - sm(0.92, 1.0, k));
                if open(lx, y) {
                    cv.pa(lx, y, hx(0x9ccbb8), fa);
                    cv.pa(lx, y + 1.0, hx(0x9ccbb8), fa);
                }
                if i < 2 {
                    let k2 = ((i as f64 / 2.0 + tt * 0.05) % 1.0) as f32;
                    let y2 = (y0 as f32 + k2 * hh).round() as i32;
                    let (_, rx) = cols[y2.clamp(0, nr - 1) as usize];
                    let yy = (layer.vessel_top + y2) as f32;
                    if open(rx, yy) {
                        cv.pa(rx, yy, hx(0xeadbb0), sm(0.0, 0.08, k2) * (1.0 - sm(0.92, 1.0, k2)));
                    }
                }
            }
        }
        // the Cloud Pine's own motion: the sap gauge's bubble (and its ruby bead near full), the
        // light shafts by day and the fireflies among its pads at night, mist round its foot
        let fire = layer.inp.ld >= 3;
        if let Some((gg, level)) = layer.gauge {
            let used = ((gg.yb as f32 - level) / (gg.yb - gg.yt).max(1) as f32).clamp(0.0, 1.0);
            super::pine::gauge_motion(cv, gg, used, tt, fire);
        }
        super::pine::light(cv, m, g, &layer.owner, tt, fire, self.calm, 1.0);
        if !fire {
            super::pine::mist(cv, m, g, tt, self.calm, 1.0);
        }
        let nk = cl((m.night - 0.4) / 0.3);
        if nk > 0.0 {
            // the fruit: lanterns that pulse slowly, a phase per fruit (colour only)
            for (i, &(x, y, c)) in layer.fruit.iter().enumerate() {
                let p = 0.5 + 0.5 * ((tt * 0.8 + i as f64 * 1.7).sin() as f32);
                // two crisp rings of light round the fruit (no blur)
                let a = 0.2 * p * nk;
                for yy in (y - 6.0) as i32..=(y + 6.0) as i32 {
                    for xx in (x - 6.0) as i32..=(x + 6.0) as i32 {
                        let d = (xx as f32 - x).hypot(yy as f32 - y);
                        if (3.2..4.2).contains(&d) {
                            cv.pa(xx as f32, yy as f32, c, a);
                        } else if (4.2..5.2).contains(&d) {
                            cv.pa(xx as f32, yy as f32, c, a * 0.45);
                        }
                    }
                }
            }
            // fireflies on looping paths over the meadow and the sea
            let n = (g.w * (g.gy - g.horizon) / 2600).max(4);
            for i in 0..n {
                let fi = i as f32;
                let (bx, by) = (hs(fi, 1.0) * g.w as f32 * 0.92, g.horizon as f32 + 6.0 + hs(fi, 2.0) * (g.gy - g.horizon - 14) as f32);
                let ph = tt * (0.12 + 0.05 * hs(fi, 3.0) as f64) + fi as f64;
                let (x, y) = (bx + 9.0 * (ph.sin() as f32), by + 4.0 * ((ph * 2.0).sin() as f32));
                let on = 0.5 + 0.5 * ((tt * 0.9 + fi as f64 * 2.3).sin() as f32);
                cv.glow(x, y, 5.0, hx(0xd8f06a), 0.3 * on * nk);
                cv.add(x, y, [240.0, 255.0, 170.0], 0.9 * on * nk);
            }
        }
    }
}

/// The pond spills over its bank and falls past the island's face into the clouds: a crisp
/// ribbon whose streaks slide down in colour only, widening as it falls, breaking into droplets,
/// and a mist puff where it meets the sea.
fn fall<P: Paint>(cv: &mut P, m: &Mood, g: &Geo, fx: f32, y0: f32, w: i32, t: f64) {
    // moonlit at night (blending with the light as it goes)
    let nk = cl((m.night - 0.3) / 0.4);
    let body = mix(mix(hx(0xdaf0fc), m.haze, 0.08), hx(0x8aa0d0), nk);
    let edge = mix(mix(hx(0x8cbce0), m.haze, 0.08), hx(0x5a6ea8), nk);
    let hi = mix(WHITE, hx(0xc8d4f4), nk);
    let bot = g.under_at(fx) + 30.0;
    let y1 = (g.h as f32).min(bot + 30.0);
    let shift = (t * 16.0).floor() as i32;
    for y in y0 as i32..y1 as i32 {
        let f = (y as f32 - y0) / (bot - y0).max(1.0);
        let out = ((y as f32 - y0) * 0.7).min(4.0);
        let ww = w + (f > 0.45) as i32 + (f > 0.85) as i32;
        for q in 0..ww {
            let mut c = if q == 0 || q == ww - 1 { edge } else { body };
            if q > 0 && q < ww - 1 && hs(q as f32, (y - shift).div_euclid(4) as f32) < 0.3 {
                c = hi;
            }
            if f > 0.9 && hs((q * 7 + y) as f32, 3.3) < (f - 0.9) * 6.0 {
                continue;
            }
            cv.p(fx + out + q as f32 - (ww - w) as f32 / 2.0, y as f32, c);
        }
    }
    for (ox, oy, c) in [(-1.0, 0.0, hi), (0.0, -1.0, hi), (1.0, -1.0, body), (2.0, -1.0, hi), (3.0, 0.0, body), (4.0, 0.0, hi)] {
        cv.p(fx + ox, y0 + oy, c);
    }
    let (mx, my) = (fx + 4.0 + w as f32 / 2.0, bot + 26.0);
    for (ox, oy, r) in [(-5.0, 0.0, 4.0f32), (0.0, -2.0, 5.0), (5.0, 0.0, 4.0), (2.0, 3.0, 3.5), (-3.0, 3.0, 3.0)] {
        for yy in -r as i32..=r as i32 {
            for xx in -r as i32..=r as i32 {
                if ((xx * xx + yy * yy) as f32) <= r * r {
                    cv.p(mx + ox + xx as f32, my + oy + yy as f32, mix(m.cloud_lit, WHITE, if (yy as f32) < -r * 0.3 { 0.45 } else { 0.15 }));
                }
            }
        }
    }
}

/// A paint target drawn at a fixed opacity (what fades out with an old layer, and in with a new).
/// A generic paint target at an opacity.
struct FadeP<'a, P: Paint> {
    cv: &'a mut P,
    a: f32,
}
impl<P: Paint> Paint for FadeP<'_, P> {
    fn w(&self) -> i32 {
        self.cv.w()
    }
    fn h(&self) -> i32 {
        self.cv.h()
    }
    #[inline]
    fn put(&mut self, x: i32, y: i32, c: Rgb) {
        if self.a >= 1.0 {
            self.cv.put(x, y, c);
        } else {
            let p = self.cv.read(x, y);
            self.cv.put(x, y, mix(p, c, self.a));
        }
    }
    #[inline]
    fn read(&self, x: i32, y: i32) -> Rgb {
        self.cv.read(x, y)
    }
}

pub struct Faded<'a> {
    pub cv: &'a mut Canvas,
    pub a: f32,
}
impl Paint for Faded<'_> {
    fn w(&self) -> i32 {
        self.cv.w
    }
    fn h(&self) -> i32 {
        self.cv.h
    }
    #[inline]
    fn put(&mut self, x: i32, y: i32, c: Rgb) {
        let i = (y * self.cv.w + x) as usize;
        self.cv.px[i] = if self.a >= 1.0 { c } else { mix(self.cv.px[i], c, self.a) };
    }
    #[inline]
    fn read(&self, x: i32, y: i32) -> Rgb {
        self.cv.px[(y * self.cv.w + x) as usize]
    }
}

/// `a` blended toward `b` by `u` (eased), as 8-bit.
fn blend_now(a: &Buf8, b: &Buf8, u: f32) -> Buf8 {
    if a.w != b.w || a.h != b.h {
        return b.clone();
    }
    let u = ease(u);
    let px = a.px.iter().zip(b.px.iter()).map(|(p, q)| [0, 1, 2].map(|i| (p[i] as f32 + (q[i] as f32 - p[i] as f32) * u).round() as u8)).collect();
    Buf8 { w: a.w, h: a.h, px }
}

/// A layer stretched (nearest neighbour) to another size: what shows while a resize rebuilds.
fn fit(a: &Buf8, w: i32, h: i32) -> Buf8 {
    if a.w == w && a.h == h {
        return a.clone();
    }
    let mut out = Buf8::new(w, h);
    if a.w <= 0 || a.h <= 0 {
        return out;
    }
    for y in 0..h {
        let sy = (y as i64 * a.h as i64 / h as i64) as i32;
        for x in 0..w {
            let sx = (x as i64 * a.w as i64 / w as i64) as i32;
            out.px[(y * w + x) as usize] = a.px[(sy * a.w + sx) as usize];
        }
    }
    out
}
