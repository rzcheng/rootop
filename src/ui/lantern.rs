//! The Lantern, on screen: the app side (needs on the data tick, title / OSC 9 bytes, the `!`
//! jump) and the garden side (a tiny paper lantern hovering over whatever needs you).
//! The needs themselves are computed in `crate::attention`.
use super::App;
use super::canvas::Canvas;
use super::color::*;
use super::garden::Bed;
use crate::attention::{self, Kind, Need, Sev};

/// A lantern the garden should show: where (scene px) and how loud.
#[derive(Clone, Debug, PartialEq)]
pub struct Lantern {
    /// the need's id (fades are tracked by it)
    pub id: String,
    /// scene x of the lantern's centre
    pub x: f32,
    /// hover height: scene px above the ground line (lift included)
    pub top: i32,
    /// short gardens (no sky above the sprout): hang beside it instead, at this x, `side_h`
    /// scene px above the ground line
    pub side_x: f32,
    pub side_h: i32,
    pub alert: bool,
    /// `!` spotlight: glow full until this scene time
    pub spot_until: f64,
}

/// The garden's per-lantern fade state (owned by Garden, private to this module's drawing).
#[derive(Default)]
pub struct Fx {
    items: Vec<FxItem>,
    last_t: f64,
}
struct FxItem {
    l: Lantern,
    /// motion: where it is drawn (x and y glide to a new place: a layout change, a stage hop)
    pos: (f32, f32),
    glide: super::motion::Glide,
    on: f64,
    off: Option<f64>,
}

/// Lanterns drawn at most (the pill counts the rest).
pub const MAX: usize = 3;
const FADE: f64 = 1.0;
// sprout leaf heights by stage (garden.rs HOF)
const HOF: [i32; 6] = [0, 2, 3, 5, 6, 6];

fn stage_of(p: f32) -> usize {
    [0.05, 0.3, 0.6, 0.9].iter().filter(|&&s| p >= s).count()
}

/// Where each need's lantern hovers, given the beds (data tick). Needs without a place in the
/// garden (disk, memory, a session of a project without a bed) get none.
pub fn place(needs: &[Need], beds: &[Bed], spot: &Option<(String, f64)>) -> Vec<Lantern> {
    let mut v: Vec<Lantern> = vec![];
    for n in needs {
        if v.len() >= MAX {
            break;
        }
        let at = match n.kind {
            Kind::Nan | Kind::Wilted | Kind::Stalled | Kind::Spike => beds.iter().find_map(|b| {
                b.sprouts.iter().find(|s| s.key == n.target).map(|s| {
                    (s.x as f32 + 5.0, b.lift + 10 + if n.kind == Kind::Wilted { 0 } else { HOF[stage_of(s.frac)] } + 3, s.x as f32 + 11.0, b.lift + 7)
                })
            }),
            Kind::Waiting | Kind::YourTurn => beds.iter().find(|b| b.name == n.project && b.lift == 0).map(|b| (b.x0 as f32 + 2.0, 15, b.x0 as f32 + 2.0, 12)),
            Kind::Disk | Kind::Memory => None,
        };
        let Some((x, top, side_x, side_h)) = at else { continue };
        let id = n.id();
        let spot_until = spot.as_ref().filter(|s| s.0 == id).map(|s| s.1).unwrap_or(0.0);
        v.push(Lantern { id, x, top, side_x, side_h, alert: n.sev == Sev::Alert, spot_until });
    }
    // never two on top of each other: keep ≥ 7 px apart, left to right
    v.sort_by(|a, b| a.x.total_cmp(&b.x));
    for i in 1..v.len() {
        if v[i].x - v[i - 1].x < 7.0 {
            v[i].x = v[i - 1].x + 7.0;
        }
        if v[i].side_x - v[i - 1].side_x < 7.0 {
            v[i].side_x = v[i - 1].side_x + 7.0;
        }
    }
    v
}

/// Draw the lanterns (called from Garden::draw, after the bees: they float in front).
/// `gy`: ground line; `calm`: held still (no bob, steady glow) but still shown.
pub fn draw(cv: &mut Canvas, fx: &mut Fx, want: &[Lantern], gy: i32, t: f64, calm: bool, night: bool) {
    // keep below the HUD pills (two cell rows) with the cap and halo
    let ymin = (2 * cv.pyr + 3) as f32;
    // fades: new ids fade in, missing ones fade out, then go
    for l in want {
        match fx.items.iter_mut().find(|f| f.l.id == l.id) {
            Some(f) => {
                if f.off.is_some() {
                    // back before it faded out: fade in again from where it is
                    let a = alpha(f, t);
                    f.on = t - a as f64 * FADE;
                    f.off = None;
                }
                f.l = l.clone();
            }
            None => {
                let p = (l.x(gy, ymin), l.y(gy, ymin));
                fx.items.push(FxItem {
                    l: l.clone(),
                    pos: p,
                    glide: super::motion::Glide::start_at(p, t, super::motion::Frame::new(cv.w, gy)),
                    on: if calm { t - FADE } else { t },
                    off: None,
                })
            }
        }
    }
    for f in fx.items.iter_mut() {
        if f.off.is_none() && !want.iter().any(|l| l.id == f.l.id) {
            f.off = Some(if calm { t - FADE } else { t });
        }
    }
    fx.items.retain(|f| f.off.map(|o| t < o + FADE).unwrap_or(true));
    // glide to a new place (layout change, a stage hop) at ≤ 1 px per frame (motion::Glide;
    // calm draws once a tick, so it snaps there)
    fx.last_t = t;
    let frame = super::motion::Frame::new(cv.w, gy);
    for f in fx.items.iter_mut() {
        let to = (f.l.x(gy, ymin), f.l.y(gy, ymin));
        f.pos = if calm { to } else { f.glide.at(to, t, frame, 0.0) };
    }
    for f in fx.items.iter() {
        let a = alpha(f, t);
        if a <= 0.0 {
            continue;
        }
        // (a stable phase per lantern: its breath never jumps when another one leaves)
        let ph = (super::motion::key(&[f.l.id.as_bytes()]) % 1000) as f64 * 0.0063;
        let spot = t < f.l.spot_until;
        // breathing: a sum of slow sines (2.6 s and 4.3 s), color and alpha only
        let g = if calm && !spot {
            0.7
        } else if spot {
            1.0
        } else {
            let tau = std::f64::consts::TAU;
            (0.55 + 0.30 * (t * tau / 2.6 + ph).sin() + 0.15 * (t * tau / 4.3 + ph * 1.3).sin()).clamp(0.0, 1.0) as f32
        };
        // a 1-px bob on a slow 3.4 s cycle (held still in calm mode)
        let bob = if calm { 0.0 } else { (((t * std::f64::consts::TAU / 3.4 + ph).sin() > 0.35) as i32) as f32 };
        let ring = if spot { 0.5 * (1.0 - t.fract() as f32) * a } else { 0.0 };
        let id = super::motion::key(&[f.l.id.as_bytes()]);
        let (x, y, alert) = (f.pos.0 - 1.0, f.pos.1, f.l.alert);
        if cv.record(|| super::canvas::Actor::Lantern { id, x, y, bob, alert, g, a, night, ring }) {
            continue;
        }
        let y0 = f.pos.1.round() + bob;
        lantern(cv, f.pos.0.round() - 1.0, y0, f.l.alert, g, a, night, spot, t);
    }
}

impl Lantern {
    fn above(&self, gy: i32, ymin: f32) -> bool {
        (gy - self.top) as f32 - 3.0 >= ymin
    }
    /// scene x of the centre: above the sprout, or beside it in a short garden
    fn x(&self, gy: i32, ymin: f32) -> f32 {
        if self.above(gy, ymin) { self.x } else { self.side_x }
    }
    /// scene y of the body's top row (before the bob)
    fn y(&self, gy: i32, ymin: f32) -> f32 {
        if self.above(gy, ymin) { (gy - self.top) as f32 - 3.0 } else { ((gy - self.side_h) as f32).max(ymin) }
    }
}

fn alpha(f: &FxItem, t: f64) -> f32 {
    let e = |u: f64| {
        let u = u.clamp(0.0, 1.0) as f32;
        u * u * (3.0 - 2.0 * u)
    };
    let on = e((t - f.on) / FADE);
    let off = f.off.map(|o| 1.0 - e((t - o) / FADE)).unwrap_or(1.0);
    on.min(off)
}

/// One paper lantern, 3 px wide: thread, dark cap, a glowing 3×2 body, a bottom rim and a
/// tassel, wrapped in a soft halo that breathes. (x, y): the body's top-left pixel.
#[allow(clippy::too_many_arguments)]
fn lantern(cv: &mut Canvas, x: f32, y: f32, alert: bool, g: f32, a: f32, night: bool, spot: bool, t: f64) {
    let (lit, core, side, cap, halo, loud) = if alert {
        (hex(0xF6B54C), hex(0xFFF0C4), hex(0xC9782A), hex(0x6E3C16), hex(0xFFC766), 1.0)
    } else {
        (hex(0x86DDBC), hex(0xE2FFF2), hex(0x3F9C7C), hex(0x2A5A48), hex(0x9BF0D0), 0.8)
    };
    let a = a * loud;
    // halo first (behind): stronger at night, faint by day
    let hk = if night { 0.30 } else { 0.22 } * (0.45 + 0.55 * g) * a * if alert { 1.0 } else { 0.7 };
    // by day a pale glow reads as light on the sky; at night (and in the hellscape) a warm one
    let halo = if night { halo } else { mix(halo, core, 0.7) };
    for (dx, dy, w) in [
        (-1.0, -1.0, 0.6),
        (3.0, -1.0, 0.6),
        (-1.0, 0.0, 1.0),
        (-1.0, 1.0, 1.0),
        (3.0, 0.0, 1.0),
        (3.0, 1.0, 1.0),
        (-1.0, 2.0, 0.6),
        (3.0, 2.0, 0.6),
        (-2.0, 0.0, 0.45),
        (-2.0, 1.0, 0.45),
        (4.0, 0.0, 0.45),
        (4.0, 1.0, 0.45),
        (0.0, 3.0, 0.35),
        (2.0, 3.0, 0.35),
    ] {
        if night || w > 0.5 {
            cv.pa(x + dx, y + dy, halo, hk * w);
        }
    }
    if spot {
        // `!`: a wider ring that swells once a second
        let u = (t.fract()) as f32;
        let r = 0.5 * (1.0 - u) * a;
        for (dx, dy) in [(-3.0, 0.0), (-3.0, 1.0), (5.0, 0.0), (5.0, 1.0), (1.0, -3.0), (1.0, 4.0), (-2.0, -2.0), (4.0, -2.0), (-2.0, 3.0), (4.0, 3.0)] {
            cv.pa(x + dx, y + dy, halo, r);
        }
    }
    // thread and cap
    cv.pa(x + 1.0, y - 2.0, cap, 0.55 * a);
    for dx in 0..3 {
        cv.pa(x + dx as f32, y - 1.0, cap, 0.95 * a);
    }
    // body: lit paper, the centre glows with the breath, the sides fall into shade
    let c = mix(lit, core, 0.25 + 0.75 * g);
    cv.pa(x, y, lit, a);
    cv.pa(x + 1.0, y, c, a);
    cv.pa(x + 2.0, y, mix(lit, side, 0.35), a);
    cv.pa(x, y + 1.0, mix(lit, side, 0.45), a);
    cv.pa(x + 1.0, y + 1.0, mix(lit, c, 0.6), a);
    cv.pa(x + 2.0, y + 1.0, side, a);
    // bottom rim and tassel
    cv.pa(x + 1.0, y + 2.0, cap, 0.9 * a);
    cv.pa(x + 1.0, y + 3.0, mix(side, cap, 0.3), 0.55 * a);
}

impl App {
    /// Data tick: recompute needs, place lanterns, queue the title and notifications.
    pub(super) fn attention_tick(&mut self) {
        let now = self.m.snap.when;
        let disk = (self.fs.total > 0).then_some(self.fs.free as f32 / self.fs.total as f32);
        let runs = self.m.tracker.projects.iter().flat_map(|(p, pr)| pr.runs.iter().map(move |r| (p.as_str(), r)));
        let raw = attention::gather(runs, &self.tok.sessions, disk, self.m.snap.mem.pressure, now);
        let was_quiet = !self.attn.any_alert();
        let rising = self.attn.update(raw, now);
        if was_quiet && self.attn.any_alert() {
            self.attn_t0 = self.t;
        }
        self.place_lanterns();
        // the window title, on change only
        let title = attention::title(&self.attn.needs);
        if title != self.attn_title {
            self.attn_out.extend_from_slice(format!("\x1b]2;{}\x07", attention::osc_safe(&title)).as_bytes());
            self.attn_title = title;
        }
        if self.m.cfg.notify_terminal {
            self.attn_notify.push(&rising, self.focused);
            if let Some(msg) = self.attn_notify.poll(&self.attn.needs, now) {
                self.attn_out.extend_from_slice(format!("\x1b]9;{}\x07", attention::osc_safe(&msg)).as_bytes());
            }
        }
    }

    pub(super) fn place_lanterns(&mut self) {
        if self.attn_spot.as_ref().map(|s| self.t >= s.1).unwrap_or(false) {
            self.attn_spot = None;
        }
        self.garden.lanterns = place(&self.attn.needs, &self.beds, &self.attn_spot);
    }

    /// `!`: go to the most important need (its view, its row) and spotlight it in the garden.
    pub(super) fn jump_to_need(&mut self) {
        let Some(n) = self.attn.top().cloned() else {
            self.flash("nothing needs you");
            return;
        };
        let view = match n.kind {
            Kind::Nan | Kind::Wilted | Kind::Stalled | Kind::Spike => 2,
            Kind::Waiting | Kind::YourTurn => 0,
            Kind::Disk => 4,
            Kind::Memory => 1,
        };
        self.switch(view);
        if view == 0 {
            self.expanded.insert(n.project.clone());
            if let Some(i) = self.ops_rows.iter().position(|r| r.as_deref() == Some(n.project.as_str())) {
                self.sel = i;
            }
        }
        // the garden turns to look, and the lantern glows full for a few seconds
        let x = self.garden.lanterns.iter().find(|l| l.id == n.id()).map(|l| l.x);
        if let Some(x) = x {
            self.garden.attention(x, self.t, 3.0);
            self.attn_spot = Some((n.id(), self.t + 3.0));
            self.place_lanterns();
            if !self.calm {
                self.burst(3.0);
            }
        }
        let who = if n.project.is_empty() { n.text.clone() } else { format!("{} · {}", n.project, n.text) };
        self.flash(&who);
    }
}

/// Header cells the pill needs at least (` ● 9 ` plus a gap).
pub const PILL_MIN: u16 = 7;

/// The header pill between the tabs (ending at `x0`) and the live light (`x1`): the most
/// detail that fits, amber when anything is an alert, mint when all are gentle; it fades in.
pub(super) fn pill(p: &mut super::views::Pen, x0: u16, x1: u16, app: &App) {
    let needs = &app.attn.needs;
    // a gap on both sides
    let room = x1.saturating_sub(x0 + 1);
    let Some((count, detail)) = attention::pill(needs, room) else { return };
    let a = if app.calm { 1.0 } else { (((app.t - app.attn_t0) / 0.6) as f32).clamp(0.0, 1.0) };
    let col = if app.attn.any_alert() { hex(0xF2B14E) } else { TEAL2 };
    let bg = mix(BG, col, 0.16 * a);
    let w = attention::pill_w(&count, &detail);
    // right-aligned against the status part, so it never touches the tabs
    let x = x1.saturating_sub(w);
    let fade = p.fade;
    p.fade = a;
    let mut cx = p.put_bg(x, 0, " ● ", col, bg, false);
    cx = p.put_bg(cx, 0, &count, col, bg, true);
    cx = p.put_bg(cx, 0, &detail, SEC, bg, false);
    p.put_bg(cx, 0, " ", col, bg, false);
    p.fade = fade;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::garden::{Sprout, St};

    fn bed(name: &str, keys: &[&str]) -> Bed {
        let sprouts = keys
            .iter()
            .enumerate()
            .map(|(i, k)| Sprout { key: k.to_string(), x: 4 + i as i32 * 15, i: 0.0, st: St::Run, frac: 0.5, lbfgs: false, health: Default::default() })
            .collect();
        Bed { name: name.into(), x0: 0, x1: 60, sprouts, ..Default::default() }
    }
    fn need(kind: Kind, target: &str) -> Need {
        Need { kind, sev: Sev::Alert, project: "demo-lab".into(), target: target.into(), text: String::new(), since: 0.0 }
    }

    #[test]
    fn lanterns_find_their_sprout_or_bed_and_keep_apart() {
        let beds = [bed("demo-lab", &["a", "b", "c", "d"])];
        let needs =
            [need(Kind::Stalled, "b"), need(Kind::Disk, ""), need(Kind::Waiting, "s1"), need(Kind::Nan, "zz"), need(Kind::Wilted, "a"), need(Kind::Nan, "d")];
        let ls = place(&needs, &beds, &None);
        assert_eq!(ls.len(), MAX);
        // the disk has no lantern; the unknown run neither; the 4th placeable one is left out
        assert!(ls.iter().all(|l| !l.id.contains("Disk") && !l.id.contains("zz") && !l.id.contains("|d")));
        assert_eq!(ls.iter().find(|l| l.id.ends_with("|b")).unwrap().x, 4.0 + 15.0 + 5.0);
        for w in ls.windows(2) {
            assert!(w[1].x - w[0].x >= 7.0);
        }
    }
}
