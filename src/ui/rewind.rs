//! v2 rewind: rootop remembers. `[` / `]` scrub the garden back and forth through the journal
//! (`crate::journal`), `\` or Esc returns live, `R` replays the last half hour in ~8 s.
//!
//! Motion rules: the display time glides (eased, time-based) toward the target; what the past
//! looks like (which sprouts exist, their status, stage and health, the strain level, memory,
//! the sky hour in 15-minute steps) is committed at most once per crossfade, and every commit
//! crossfades from the frame on screen, so nothing jumps or slides and the sun never sweeps
//! (it fades out at the old hour and in at the new one; the sky cache rebuilds once per commit).
//! While live, the per-frame cost is one branch.
use super::App;
use super::canvas::Canvas;
use super::color::*;
use super::garden::{Bed, St};
use crate::journal::{Journal, MarkKind, Sample};
use crate::progress::{Health, RunEvent};
use ratatui::crossterm::event::KeyCode;

/// glide of the display time toward a new target (s)
const GLIDE: f64 = 0.45;
/// crossfade between committed pasts (s)
const FADE: f64 = 0.4;
/// replay duration (s)
const REPLAY: f64 = 8.0;
/// the "while you were away" caption (s)
const CAPTION: f64 = 3.0;
/// the sky hour moves in steps of this (hours)
const HOUR_Q: f64 = 0.25;
/// the scrubber cursor's top speed (scene px per second: under 1 px per frame at 16 fps)
const CURSOR_SPEED: f32 = 14.0;
/// suffix of a past sprout's key
const PAST: &str = "\u{1}past";
/// the header clock's colour while rewound
pub const MUTED: Rgb = hex(0xA9A3C9);

enum Act {
    Key(char),
    Back(f64),
    Replay,
}

pub struct Rewind {
    pub j: Journal,
    /// showing the past (rewound or replaying)
    pub on: bool,
    demo: bool,
    target: f64,
    glide_from: f64,
    glide_t0: f64,
    shown: f64,
    /// replay: (app.t at start, unix time it starts from)
    replay: Option<(f64, f64)>,
    sig: u64,
    /// what is drawn while rewound (the live layout, as it was at the committed moment)
    pub beds: Vec<Bed>,
    committed: f64,
    pub hour: f64,
    pub level: i32,
    pub mem: u8,
    pub cpu: f32,
    fade_t: f64,
    prev: Vec<Rgb>,
    prev_wh: (i32, i32),
    /// what the running crossfade covers: the whole garden (sky, strain, entering and leaving)
    /// or just these rectangles (sprouts and beds that changed)
    full: bool,
    rects: Vec<[i32; 4]>,
    cursor_x: f32,
    drawn_t: f64,
    tick_t: f64,
    pub(super) caption: Option<(String, f64)>,
    pub unfocused_at: Option<f64>,
    script: Vec<(f64, Act)>,
}

impl Rewind {
    pub fn new(demo: bool) -> Self {
        let step = if demo { 1.0 } else { crate::journal::STEP };
        Rewind {
            j: Journal::new(step, crate::journal::SPAN),
            on: false,
            demo,
            target: 0.0,
            glide_from: 0.0,
            glide_t0: -10.0,
            shown: 0.0,
            replay: None,
            sig: 0,
            beds: vec![],
            committed: 0.0,
            hour: 12.0,
            level: 0,
            mem: 0,
            cpu: 0.0,
            fade_t: -10.0,
            prev: vec![],
            prev_wh: (0, 0),
            full: true,
            rects: vec![],
            cursor_x: -1.0,
            drawn_t: 0.0,
            tick_t: 0.0,
            caption: None,
            unfocused_at: None,
            script: debug_script(),
        }
    }
}

/// Debug / recording helpers (the recorder can't press keys):
/// `ROOTOP_REWIND=-60` (start 60 s rewound; `-60@20` at app time 20 s),
/// `ROOTOP_REPLAY=20` (start a replay at app time 20 s),
/// `ROOTOP_REWIND_KEYS="20:[,20.5:[,24:\"` (scripted key presses at app times).
fn debug_script() -> Vec<(f64, Act)> {
    let mut v = vec![];
    if let Ok(s) = std::env::var("ROOTOP_REWIND") {
        let (b, at) = s.split_once('@').unwrap_or((&s, "0"));
        if let (Ok(b), Ok(at)) = (b.trim().parse::<f64>(), at.trim().parse::<f64>()) {
            v.push((at, Act::Back(b.abs())));
        }
    }
    if let Some(at) = std::env::var("ROOTOP_REPLAY").ok().and_then(|s| s.trim().parse::<f64>().ok()) {
        v.push((at, Act::Replay));
    }
    if let Ok(s) = std::env::var("ROOTOP_REWIND_KEYS") {
        for p in s.split(',') {
            if let Some((at, k)) = p.split_once(':')
                && let (Ok(at), Some(c)) = (at.trim().parse::<f64>(), k.chars().next())
            {
                v.push((at, Act::Key(c)));
            }
        }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

// ------------------------------------------------------------------ data tick

/// Data tick: lifecycle marks from this tick's run events; a keyframe every journal step;
/// while rewound, the drawn beds follow the live layout.
pub fn tick(app: &mut App) {
    let now = app.m.snap.when;
    let rw = &mut app.rw;
    rw.tick_t = app.t;
    for e in &app.m.run_events {
        let (k, kind) = match e {
            RunEvent::Finished(_, k) => (k, MarkKind::Bloom),
            RunEvent::Wilted(_, k) => (k, MarkKind::Wilt),
            RunEvent::Stalled(_, k) => (k, MarkKind::Stall),
            RunEvent::Health(_, k, Health::Nan) => (k, MarkKind::Nan),
            _ => continue,
        };
        rw.j.mark(now, kind, k);
    }
    if now > 1.0 && rw.j.due(now) {
        // the live strain level from the raw reading (the eased one follows the past while rewound)
        let c = app.m.snap.machine;
        let mut level = [0.30, 0.75, 0.92].iter().filter(|&&x| c > x).count() as i32;
        if app.m.snap.thermal >= 2 {
            level = 3;
        }
        if let Some(f) = app.force_level {
            level = f;
        }
        let runs = app
            .m
            .tracker
            .projects
            .iter()
            .flat_map(|(n, p)| p.runs.iter().map(move |r| (r.path.to_str().unwrap_or(""), n.as_str(), r.frac(), r.status, r.health)));
        let agents = app.tok.sessions.iter().filter(|s| s.state != crate::tokens::AgentState::Idle).map(|s| (s.id.as_str(), s.project.as_str(), s.state));
        rw.j.record(Sample { t: now, hour: super::skyclock::hour_at(now), cpu: c, level, mem: app.m.snap.mem.pressure, runs, agents });
    }
    if rw.on {
        // the live layout moved under the past (a bed grew, a run started): crossfade only that
        let old = std::mem::take(&mut app.rw.beds);
        rebuild(app);
        refade(app, &old, false);
    }
}

/// Crossfade from the frame on screen over what differs between `old` and the beds now drawn.
fn refade(app: &mut App, old: &[Bed], full: bool) {
    let mut rects = std::mem::take(&mut app.rw.rects);
    diff_rects(old, &app.rw.beds, app.garden.land.gy, &mut rects);
    if !full && rects.is_empty() {
        app.rw.rects = rects;
        return;
    }
    // motion: the crossfade carries this change; the garden's actors take their new places at
    // once (no sprouts sinking or popping in, no glides under the fade)
    app.garden.snap_motion();
    // a fade still running continues from what is on screen, over the union of both areas
    let running = app.t - app.rw.fade_t < FADE;
    if running && !app.rw.full {
        rects.extend_from_slice(&std::mem::take(&mut app.rw.rects));
    }
    app.rw.full = full || (running && app.rw.full);
    app.rw.rects = rects;
    snapshot(app);
}

// ------------------------------------------------------------------ keys and focus

fn span(app: &App) -> (f64, f64) {
    let now = app.m.snap.when;
    (app.rw.j.first_t().unwrap_or(now).min(now), now)
}

fn set_target(app: &mut App, t: f64) {
    let rw = &mut app.rw;
    rw.glide_from = if rw.on { rw.shown } else { app.m.snap.when };
    rw.glide_t0 = app.t;
    rw.target = t;
    if !rw.on {
        rw.on = true;
        rw.shown = rw.glide_from;
        rw.cursor_x = -1.0;
        rw.sig = 0;
    }
    rw.replay = None;
}

/// `[` / `]`: one step is 1/40 of the journal's span (at least a minute; the demo's few minutes
/// of memory step in seconds).
fn step(app: &mut App, dir: f64) {
    let (t0, now) = span(app);
    if now - t0 < 2.0 {
        app.flash("rewind: nothing remembered yet");
        return;
    }
    let min = if app.rw.demo { 3.0 } else { 60.0 };
    let d = ((now - t0) / 40.0).max(min);
    let cur = if app.rw.on && app.rw.replay.is_none() { app.rw.target } else { app.rw.shown.max(t0).min(now) };
    let cur = if app.rw.on { cur } else { now };
    let t = (cur + dir * d).clamp(t0, now);
    if dir > 0.0 && t >= now - 0.5 {
        go_live(app);
    } else {
        set_target(app, t);
    }
}

pub fn go_live(app: &mut App) {
    if !app.rw.on {
        return;
    }
    app.rw.on = false;
    app.rw.replay = None;
    app.rw.full = true;
    snapshot(app);
    app.garden.snap_motion();
    // motion: under the crossfade back to live, the scene's eased inputs take their live values
    // at once (otherwise heat would ease across a level after the fade, switching looks with
    // no fade of their own)
    if app.m.ticks >= 2 {
        app.cpu_s = app.m.snap.machine;
    }
    app.update_level();
    app.heat = app.level as f32;
    app.mem_s = app.m.snap.mem.pressure as f32;
}

pub fn start_replay(app: &mut App) {
    let (t0, now) = span(app);
    let back = match app.script.as_ref() {
        Some(d) => d.phase(now),
        None => 1800.0,
    };
    let from = (now - back).max(t0);
    if now - from < 3.0 {
        app.flash("rewind: nothing to replay yet");
        return;
    }
    set_target(app, from);
    let rw = &mut app.rw;
    rw.shown = from;
    rw.glide_t0 = -10.0;
    rw.replay = Some((app.t, from));
}

/// Garden views: `[` back, `]` forward, `\` live, `R` replay; Esc returns live from anywhere.
pub fn key(app: &mut App, code: KeyCode) -> bool {
    let garden = app.garden_visible();
    match code {
        KeyCode::Char('[') if garden => step(app, -1.0),
        KeyCode::Char(']') if garden => step(app, 1.0),
        KeyCode::Char('\\') if app.rw.on => go_live(app),
        KeyCode::Esc if app.rw.on => go_live(app),
        KeyCode::Char('R') if garden => start_replay(app),
        _ => return false,
    }
    true
}

/// Back after being away long enough (`replay_after_mins`, 0 = off): a one-line offer in the
/// footer (`away 42m · 2 bloomed · R replays it`), or the replay itself with `replay_auto`.
/// The offer is the default: coming back to look at something specific should not be
/// interrupted by an 8 s animation.
pub fn focus_gained(app: &mut App) {
    let away = app.rw.unfocused_at.take().map(|t0| app.t - t0).unwrap_or(0.0);
    let mins = app.m.cfg.replay_after_mins;
    if mins <= 0.0 || away < mins * 60.0 || !app.garden_visible() || app.rw.on || app.calm {
        return;
    }
    if app.m.cfg.replay_auto {
        start_replay(app);
        return;
    }
    let now = app.m.snap.when;
    let (b, w) = app.rw.j.summary(now - away, now);
    let mut s = format!("away {}", crate::fmt::dur(away));
    if b > 0 {
        s += &format!(" · {b} bloomed");
    }
    if w > 0 {
        s += &format!(" · {w} wilted");
    }
    app.flash_for(&format!("{s} · R replays it"), 8.0);
}

// ------------------------------------------------------------------ per frame

fn ease_out(u: f64) -> f64 {
    1.0 - (1.0 - u.clamp(0.0, 1.0)).powi(3)
}
fn ease_sine(u: f64) -> f64 {
    0.5 - 0.5 * (std::f64::consts::PI * u.clamp(0.0, 1.0)).cos()
}

fn stage(st: St, f: f32) -> u8 {
    match st {
        St::Done => 5,
        _ if f < 0.05 => 0,
        _ if f < 0.3 => 1,
        _ if f < 0.6 => 2,
        _ if f < 0.9 => 3,
        _ => 4,
    }
}

/// A sprout at time `t`: None = it did not exist yet; keys the journal never saw (jobs without
/// progress data, resting seedlings) stay as they are.
fn past(j: &Journal, t: f64, key: &str, live: (St, f32, Health)) -> Option<(St, f32, Health)> {
    if j.id(key).is_none() {
        return Some(live);
    }
    match j.run_at(t, key) {
        None => None,
        Some(None) => None,
        Some(Some(r)) => Some((super::views::garden_st(r.st), r.frac(), r.health)),
    }
}

fn h64(h: u64, v: u64) -> u64 {
    (h ^ v).wrapping_mul(0x100000001b3)
}

/// What the past looks like at `t`, as a number (no allocation).
fn signature(app: &App, t: f64) -> u64 {
    let rw = &app.rw;
    let mut h = 0xcbf29ce484222325u64;
    if let Some(s) = rw.j.scene(t) {
        h = h64(h, ((s.hour / HOUR_Q).floor() as u64) << 8 | (s.level as u64) << 4 | s.mem as u64);
    }
    // every run then (order-free: the tracker's map has no fixed order); runs absent then add
    // nothing, so a run appearing or going changes the sum too
    let mut sum = 0u64;
    for r in rw.j.runs_at(t) {
        let st = super::views::garden_st(r.st);
        let v = (r.id as u64) << 16 | (st as u64) << 1 | (stage(st, r.frac()) as u64) << 4 | (r.health as u64) << 8;
        sum = sum.wrapping_add(h64(0x9e3779b97f4a7c15, v));
    }
    h64(h, sum)
}

/// Scene pixels a sprout (and what hangs off it) may cover, as a fade rectangle [x0, y0, x1, y1).
fn sprout_rect(x: i32, lift: i32, gy: i32) -> [i32; 4] {
    [x - 3, gy - lift - 36, x + 15, gy - lift + 7]
}

/// Where the past differs from what is on screen, so only those pixels crossfade (bees and
/// clouds passing elsewhere never double).
fn diff_rects(old: &[Bed], new: &[Bed], gy: i32, out: &mut Vec<[i32; 4]>) {
    out.clear();
    for (a, b) in [(old, new), (new, old)] {
        for bed in a {
            if !b.iter().any(|o| o.name == bed.name && o.x0 == bed.x0 && o.x1 == bed.x1 && o.lift == bed.lift) {
                out.push([bed.x0 - 2, gy - bed.lift - 36, bed.x1 + 3, gy + 8]);
                continue;
            }
            for sp in &bed.sprouts {
                let same = b
                    .iter()
                    .flat_map(|o| o.sprouts.iter())
                    .any(|o| o.key == sp.key && o.x == sp.x && o.st == sp.st && o.health == sp.health && stage(o.st, o.frac) == stage(sp.st, sp.frac));
                if !same {
                    out.push(sprout_rect(sp.x, bed.lift, gy));
                }
            }
        }
    }
}

/// The live layout's beds as they were at the committed moment (data tick or commit only).
fn rebuild(app: &mut App) {
    let t = app.rw.committed;
    let mut beds = app.beds.clone();
    // where runs that did not exist yet stand today: their places go to runs that were there
    let mut holes: Vec<(usize, i32)> = vec![];
    for (bi, b) in beds.iter_mut().enumerate() {
        b.sprouts.retain_mut(|sp| match past(&app.rw.j, t, &sp.key, (sp.st, sp.frac, sp.health)) {
            None => {
                holes.push((bi, sp.x));
                false
            }
            Some((st, f, hl)) => {
                sp.st = st;
                sp.frac = f;
                sp.health = hl;
                // a key of its own, so the live sprout's event animations (a bloom or wilt
                // happening now) don't play on its past self
                sp.key.push_str(PAST);
                true
            }
        });
        if b.lift == 0 {
            b.hidden = 0;
        }
    }
    add_gone(app, t, &mut beds, &mut holes);
    app.rw.beds = beds;
}

/// Runs that were in the garden at `t` but are gone live (the one that bloomed at lunch and
/// was cleaned up) get their place back: a hole in their project's bed first (a run that
/// started later stands there today), then a terrace behind the bed, then a small bed of
/// their own in the free soil before the right strip. What still doesn't fit stays out.
fn add_gone(app: &App, t: f64, beds: &mut Vec<Bed>, holes: &mut Vec<(usize, i32)>) {
    let j = &app.rw.j;
    let live: std::collections::HashSet<&str> = app.beds.iter().flat_map(|b| b.sprouts.iter().map(|s| s.key.as_str())).collect();
    let mut gone: Vec<&crate::journal::RunK> = j.runs_at(t).filter(|r| !live.contains(j.name(r.id))).collect();
    if gone.is_empty() {
        return;
    }
    gone.sort_by_key(|r| (r.project, r.id));
    let mk = |r: &crate::journal::RunK, x: i32| super::garden::Sprout {
        key: format!("{}{PAST}", j.name(r.id)),
        x,
        i: super::stable_i(j.name(r.id)),
        st: super::views::garden_st(r.st),
        frac: r.frac(),
        lbfgs: false,
        health: r.health,
    };
    let scene_h = app.garden_rows.max(1) * app.px_per_cell().1;
    let mut extra: Vec<Bed> = vec![];
    let mut free_x = beds.iter().filter(|b| b.lift == 0).map(|b| b.x1 + 3).max().unwrap_or(3);
    let mut i = 0;
    while i < gone.len() {
        let pid = gone[i].project;
        let proj = j.name(pid);
        let mut k = i;
        while k < gone.len() && gone[k].project == pid {
            k += 1;
        }
        let mut rest: Vec<&crate::journal::RunK> = gone[i..k].to_vec();
        i = k;
        // 1. holes in the project's own beds
        let terrace = format!("{proj}#terrace");
        while !rest.is_empty() {
            let Some(h) = holes.iter().position(|(bi, _)| beds[*bi].name == proj || beds[*bi].name == terrace) else { break };
            let (bi, x) = holes.remove(h);
            beds[bi].sprouts.push(mk(rest.remove(0), x));
            beds[bi].sprouts.sort_by_key(|s| s.x);
        }
        if rest.is_empty() {
            continue;
        }
        // 2. a terrace behind its bed (when it has none and the garden is tall enough)
        let front = beds.iter().find(|b| b.name == proj && b.lift == 0);
        if let Some(f) = front
            && !beds.iter().any(|b| b.name == terrace)
            && app.ground_y(app.cv.w, scene_h) >= 34
        {
            let dx = 13;
            let n = (((f.x1 - f.x0 - 14) / dx) + 1).max(1) as usize;
            let sp: Vec<super::garden::Sprout> = rest.drain(..n.min(rest.len())).enumerate().map(|(q, r)| mk(r, f.x0 + 4 + dx / 2 + q as i32 * dx)).collect();
            let x1 = (sp.last().map(|s| s.x + 14).unwrap_or(f.x1)).min(f.x1 - 1);
            extra.push(Bed { name: terrace.clone(), x0: f.x0 + 1, x1, sprouts: sp, lift: 14, ..Default::default() });
        }
        // 3. a small bed of its own in the free soil
        let room = app.right_x - 3 - free_x;
        if !rest.is_empty() && room >= 18 {
            let dx = 13;
            let n = (((room - 18) / dx) + 1) as usize;
            let sp: Vec<super::garden::Sprout> = rest.drain(..n.min(rest.len())).enumerate().map(|(q, r)| mk(r, free_x + 4 + q as i32 * dx)).collect();
            let x1 = free_x + 18 + (sp.len() as i32 - 1) * dx - 1;
            extra.push(Bed { name: proj.to_string(), x0: free_x, x1, sprouts: sp, ..Default::default() });
            free_x = x1 + 4;
        }
    }
    // terraces sit behind (lifted beds are drawn first)
    beds.extend(extra);
}

/// Crossfade the whole garden from the frame on screen to the next ones (0.4 s): for a scene
/// change outside Rewind that would otherwise switch at once (see `views::garden_strip`).
pub(super) fn hold_frame(app: &mut App) {
    snapshot(app);
    app.rw.full = true;
}

/// Take the "while you were away" caption down (it belongs to the garden, not to a scene over it).
pub(super) fn drop_caption(app: &mut App) {
    app.rw.caption = None;
}

/// Keep the frame on screen to crossfade from.
fn snapshot(app: &mut App) {
    let rw = &mut app.rw;
    rw.prev.clear();
    rw.prev.extend_from_slice(&app.cv.px);
    rw.prev_wh = (app.cv.w, app.cv.h);
    rw.fade_t = if app.calm { -10.0 } else { app.t };
}

fn commit(app: &mut App, sig: u64) {
    let entering = app.rw.sig == 0;
    let before = (app.rw.hour, app.rw.level, app.rw.mem);
    let t = app.rw.shown;
    let now = app.m.snap.when;
    let s = app.rw.j.scene(t).or_else(|| app.rw.j.scene(now));
    let rw = &mut app.rw;
    rw.sig = sig;
    rw.committed = t;
    if let Some(s) = s {
        rw.hour = (s.hour / HOUR_Q).floor() * HOUR_Q;
        rw.level = s.level;
        rw.mem = s.mem;
    }
    // under the crossfade the scene's eased inputs take their past values at once
    app.heat = app.rw.level as f32;
    app.mem_s = app.rw.mem as f32;
    // a new sky hour, strain level or memory state changes the whole garden; otherwise only
    // the sprouts and beds that differ fade
    let full = entering || before != (app.rw.hour, app.rw.level, app.rw.mem);
    let old = std::mem::take(&mut app.rw.beds);
    rebuild(app);
    refade(app, &old, full);
}

/// Per frame (from `App::ease`): scripted debug keys, the glide or replay of the display time,
/// and a commit when the past looks different and the last crossfade is done.
pub fn frame(app: &mut App) {
    while app.rw.script.first().map(|a| app.t >= a.0 && app.rw.j.len() >= 2).unwrap_or(false) {
        let (_, act) = app.rw.script.remove(0);
        match act {
            Act::Key(c) => {
                let code = if c == 'E' { KeyCode::Esc } else { KeyCode::Char(c) };
                key(app, code);
            }
            Act::Back(s) => {
                let (t0, now) = span(app);
                set_target(app, (now - s).max(t0));
                app.rw.shown = app.rw.target;
            }
            Act::Replay => start_replay(app),
        }
    }
    if !app.rw.on {
        return;
    }
    let now = app.m.snap.when;
    let (t0, _) = span(app);
    let rw = &mut app.rw;
    if let Some((r0, from)) = rw.replay {
        let u = (app.t - r0) / REPLAY;
        rw.shown = from + (now - from) * ease_sine(u);
        if u >= 1.0 {
            let (b, w) = rw.j.summary(from, now);
            let mut s = String::from("while you were away");
            if b > 0 {
                s += &format!(" · {b} bloomed");
            }
            if w > 0 {
                s += &format!(" · {w} wilted");
            }
            if b + w == 0 {
                s += " · all quiet";
            }
            rw.caption = Some((s, app.t));
            go_live(app);
            return;
        }
    } else {
        rw.target = rw.target.max(t0);
        rw.shown = rw.glide_from + (rw.target - rw.glide_from) * ease_out((app.t - rw.glide_t0) / GLIDE);
    }
    if let Some(s) = rw.j.scene(rw.shown) {
        rw.cpu = s.cpu;
    }
    let sig = signature(app, app.rw.shown);
    if sig != app.rw.sig && app.t - app.rw.fade_t >= FADE {
        commit(app, sig);
    }
}

// ------------------------------------------------------------------ drawing

impl Rewind {
    /// The moment on show while rewound (unix time).
    pub fn at(&self) -> f64 {
        self.committed
    }
}

/// The header clock while rewound: `◀ 14:02 · −2h14m`.
pub fn clock(app: &App) -> Option<String> {
    if !app.rw.on {
        return None;
    }
    let ago = (app.m.snap.when - app.rw.shown).max(0.0) as u64;
    let d = if ago < 60 {
        format!("{ago}s")
    } else if ago < 3600 {
        format!("{}m", ago / 60)
    } else {
        format!("{}h{:02}m", ago / 3600, (ago % 3600) / 60)
    };
    Some(format!("◀ {} · −{d}", crate::fmt::clock(app.rw.shown)))
}

/// A track length that changes rarely (so the marks keep still between data ticks).
fn scale(span: f64, demo: bool) -> f64 {
    // the demo's memory is a few minutes long: its track starts at two
    [if demo { 120.0 } else { 300.0 }, 300.0, 900.0, 1800.0, 3600.0, 7200.0, 10800.0, crate::journal::SPAN]
        .into_iter()
        .find(|&s| s >= span)
        .unwrap_or(crate::journal::SPAN)
}

/// After the garden is drawn: the scrubber and caption, then the crossfade from the last commit.
pub fn after_draw(app: &mut App) {
    let dt = (app.t - app.rw.drawn_t).clamp(0.0, 0.5) as f32;
    app.rw.drawn_t = app.t;
    let fading = app.t - app.rw.fade_t < FADE;
    if !app.rw.on && !fading && app.rw.caption.is_none() {
        return;
    }
    if app.rw.on {
        scrubber(app, dt);
    }
    if let Some((s, c0)) = &app.rw.caption {
        let u = app.t - c0;
        if u >= CAPTION {
            app.rw.caption = None;
        } else {
            let a = ((u / 0.3).min(1.0) * ((CAPTION - u) / 1.0).min(1.0)).clamp(0.0, 1.0) as f32;
            let cols = app.cv.w / app.cv.pxc;
            let row = app.cv.h / app.cv.pyr - 1;
            let n = s.chars().count() as i32;
            let s = s.clone();
            app.cv.text((cols - n) / 2, row, &s, TX, 0.85 * a);
        }
    }
    if fading && app.rw.prev_wh == (app.cv.w, app.cv.h) && app.rw.prev.len() == app.cv.px.len() {
        let u = ((app.t - app.rw.fade_t) / FADE).clamp(0.0, 1.0) as f32;
        let u = u * u * (3.0 - 2.0 * u);
        if app.rw.full {
            for (p, q) in app.cv.px.iter_mut().zip(&app.rw.prev) {
                *p = mix(*q, *p, u);
            }
        } else {
            // the scrubber row keeps its own motion (the cursor glides)
            let (w, h) = (app.cv.w, app.cv.h - app.cv.pyr);
            for r in &app.rw.rects {
                for y in r[1].max(0)..r[3].min(h) {
                    for x in r[0].max(0)..r[2].min(w) {
                        let i = (y * w + x) as usize;
                        app.cv.px[i] = mix(app.rw.prev[i], app.cv.px[i], u);
                    }
                }
            }
        }
    }
}

fn blend(cv: &mut Canvas, x: i32, y: i32, c: Rgb, a: f32) {
    let b = cv.get(x, y);
    cv.set(x, y, mix(b, c, a));
}

fn scrubber(app: &mut App, dt: f32) {
    let (t0, now) = span(app);
    // between data ticks the right end keeps sliding, so the marks creep left a pixel at a
    // time instead of hopping once a second
    let now = now + (app.t - app.rw.tick_t).clamp(0.0, app.tick_secs * 1.5);
    let cv = &mut app.cv;
    let (w, h, pxc, pyr) = (cv.w, cv.h, cv.pxc, cv.pyr);
    let x0 = 2 * pxc;
    let x1 = w - 2 * pxc - 1;
    if x1 - x0 < 10 {
        return;
    }
    let sc = scale(now - t0, app.rw.demo);
    let len = (x1 - x0) as f64;
    let xat = |t: f64| x1 as f64 - ((now - t) / sc).clamp(0.0, 1.0) * len;
    let ty = h - 1 - pyr / 4; // the track's pixel row
    let mh = (pyr / 2).max(1); // mark height
    let xs = xat(t0).round() as i32;
    // dim track: what the journal remembers a little brighter than before it
    for x in x0..=x1 {
        let c = if x >= xs { mix(BG, SEC, 0.5) } else { mix(BG, SEC, 0.2) };
        for y in h - pyr..h {
            blend(cv, x, y, BG, 0.6);
        }
        blend(cv, x, ty, c, 0.9);
    }
    // the moments
    for m in &app.rw.j.marks {
        let c = match m.kind {
            MarkKind::Bloom => PET,
            MarkKind::Wilt => DIM,
            MarkKind::Nan => VIOLET,
            MarkKind::Stall => SKYBLUE,
        };
        let x = xat(m.t).round() as i32;
        for dx in 0..pxc {
            for y in ty + 1 - mh..=ty {
                cv.set(x + dx, y, c);
            }
        }
    }
    // now: a small green post at the right end
    for y in ty + 1 - mh..=ty {
        cv.set(x1, y, BODY);
    }
    // the cursor glides toward the shown moment, never faster than CURSOR_SPEED
    let want = xat(app.rw.shown) as f32;
    let cx = &mut app.rw.cursor_x;
    if *cx < 0.0 {
        *cx = want;
    } else {
        let max = CURSOR_SPEED * dt.max(0.0);
        *cx += (want - *cx).clamp(-max, max);
    }
    let x = cx.round() as i32;
    let ch = (pyr * 3 / 4).max(2);
    for dx in 0..pxc {
        for y in h - ch..h {
            cv.set(x + dx, y, WHT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Status;

    #[test]
    fn only_what_changed_crossfades() {
        let sp = |key: &str, x: i32, st: St| super::super::garden::Sprout { key: key.into(), x, i: 0.0, st, frac: 0.5, lbfgs: false, health: Health::Good };
        let bed = |sprouts| Bed { name: "demo-lab".into(), x0: 3, x1: 40, sprouts, ..Default::default() };
        let a = vec![bed(vec![sp("a", 7, St::Run), sp("b", 20, St::Run)])];
        let mut out = vec![];
        diff_rects(&a, &a.clone(), 100, &mut out);
        assert!(out.is_empty());
        // one sprout bloomed: its place fades (seen from both sides), the other stays put
        let b = vec![bed(vec![sp("a", 7, St::Run), sp("b", 20, St::Done)])];
        diff_rects(&a, &b, 100, &mut out);
        assert_eq!(out, vec![sprout_rect(20, 0, 100); 2]);
        // a bed of past runs appears: its whole patch fades in
        let mut c = b.clone();
        c.push(Bed { name: "demo-lab".into(), x0: 50, x1: 70, sprouts: vec![sp("c", 54, St::Done)], ..Default::default() });
        diff_rects(&b, &c, 100, &mut out);
        assert_eq!(out, vec![[48, 64, 73, 108]]);
    }

    #[test]
    fn track_scale_changes_rarely() {
        assert_eq!(scale(10.0, false), 300.0);
        assert_eq!(scale(10.0, true), 120.0);
        assert_eq!(scale(301.0, false), 900.0);
        assert_eq!(scale(5.0 * 3600.0, false), crate::journal::SPAN);
        assert_eq!(scale(1e9, true), crate::journal::SPAN);
    }

    #[test]
    fn stages_follow_the_sprout_thresholds() {
        assert_eq!(stage(St::Run, 0.0), 0);
        assert_eq!(stage(St::Run, 0.5), 2);
        assert_eq!(stage(St::Done, 0.2), 5);
    }

    #[test]
    fn sprouts_the_journal_never_saw_keep_their_look() {
        let mut j = Journal::new(1.0, 100.0);
        j.record(Sample {
            t: 10.0,
            hour: 9.0,
            cpu: 0.1,
            level: 0,
            mem: 0,
            runs: [("demo-lab/a", "demo-lab", 0.4, Status::Running, Health::Good)],
            agents: std::iter::empty(),
        });
        let live = (St::Done, 1.0, Health::Good);
        assert_eq!(past(&j, 11.0, "seed:demo-lab:0", live), Some(live));
        assert_eq!(past(&j, 11.0, "demo-lab/a", live).map(|p| p.0), Some(St::Run));
        assert_eq!(past(&j, 5.0, "demo-lab/a", live), None);
    }
}
