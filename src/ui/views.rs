//! The views. Text is laid out directly into the ratatui buffer.
use super::canvas::Canvas;
use super::color::*;
use super::garden::{SceneIn, St};
use super::{App, Sort, VIEWS};
use crate::fmt;
use crate::model::{EvKind, SHELLS};
use crate::progress::Status;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

// ------------------------------------------------------------------ text helpers
pub struct Pen<'a> {
    pub buf: &'a mut Buffer,
    pub area: Rect,
    pub pal: &'a Palette,
    pub fade: f32,
}

/// Layout audit (debug snapshots only, `ROOTOP_SNAP_AUDIT`): remembers which write owns each
/// cell this frame and reports text that lands on other text or graphics, and text cut off
/// at the panel edge without an ellipsis.
pub mod audit {
    use std::cell::RefCell;
    use std::collections::HashMap;
    #[derive(Default)]
    pub struct Audit {
        pub owner: HashMap<(u16, u16), (usize, char)>,
        pub what: Vec<String>,
        pub issues: Vec<String>,
    }
    thread_local! { pub static A: RefCell<Option<Audit>> = const { RefCell::new(None) }; }
    static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    pub fn start() {
        ON.store(true, std::sync::atomic::Ordering::Relaxed);
        A.with(|a| *a.borrow_mut() = Some(Audit::default()));
    }
    pub fn take() -> Vec<String> {
        A.with(|a| a.borrow_mut().take().map(|a| a.issues).unwrap_or_default())
    }
    /// One write of `s` starting at absolute (x, y); `limit` = cells that fit before the edge.
    pub fn note(x: u16, y: u16, s: &str, limit: usize, text: bool) {
        if !ON.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        A.with(|a| {
            let mut g = a.borrow_mut();
            let Some(au) = g.as_mut() else { return };
            let id = au.what.len();
            au.what.push(s.to_string());
            let n = s.chars().count();
            if text && n > limit && s.chars().skip(limit).any(|c| c != ' ') {
                au.issues.push(format!("clip  ({x},{y}) {:?} cut to {limit} of {n}", s.trim_end()));
            }
            let mut hit: Vec<usize> = vec![];
            for (k, ch) in s.chars().take(limit).enumerate() {
                let pos = (x + k as u16, y);
                if ch != ' ' {
                    // the same character again is a recolour (e.g. an agent tag), not an overlap
                    if let Some(&(prev, pch)) = au.owner.get(&pos)
                        && prev != id
                        && pch != ch
                        && au.what[prev] != *s
                        && !hit.contains(&prev)
                    {
                        hit.push(prev);
                        let ps = au.what[prev].trim_end().to_string();
                        au.issues.push(format!("over  ({},{}) {:?} over {:?}", pos.0, pos.1, s.trim_end(), ps));
                    }
                    au.owner.insert(pos, (id, ch));
                }
            }
        });
    }
}

impl<'a> Pen<'a> {
    fn style(&self, fg: Rgb, bg: Rgb, bold: bool) -> Style {
        let fg = mix(bg, fg, self.fade);
        let mut s = Style::default().fg(self.pal.solid(fg)).bg(self.pal.solid(bg));
        if bold {
            s = s.add_modifier(Modifier::BOLD);
        }
        s
    }
    /// Write text at (x,y) relative to area; returns x after the text. Clips to the area.
    pub fn put(&mut self, x: u16, y: u16, s: &str, fg: Rgb) -> u16 {
        self.put_bg(x, y, s, fg, BG, false)
    }
    pub fn bold(&mut self, x: u16, y: u16, s: &str, fg: Rgb) -> u16 {
        self.put_bg(x, y, s, fg, BG, true)
    }
    pub fn put_bg(&mut self, x: u16, y: u16, s: &str, fg: Rgb, bg: Rgb, bold: bool) -> u16 {
        if y >= self.area.height || x >= self.area.width {
            if !s.trim().is_empty() {
                audit::note(self.area.x + x, self.area.y + y, s, 0, true);
            }
            return x + s.chars().count() as u16;
        }
        audit::note(self.area.x + x, self.area.y + y, s, (self.area.width - x) as usize, true);
        let st = self.style(fg, bg, bold);
        for (cx, ch) in (x..).zip(s.chars()) {
            if cx >= self.area.width {
                break;
            }
            if let Some(c) = self.buf.cell_mut((self.area.x + cx, self.area.y + y)) {
                let mut tmp = [0u8; 4];
                c.set_symbol(ch.encode_utf8(&mut tmp));
                c.set_style(st);
            }
        }
        x + s.chars().count() as u16
    }
    /// Text over a picture: the cells keep no background of their own (the picture shows).
    pub fn over(&mut self, x: u16, y: u16, s: &str, fg: Rgb, bold: bool) -> u16 {
        let fg = self.pal.solid(mix(BG, fg, self.fade));
        for (cx, ch) in (x..).zip(s.chars()) {
            if cx >= self.area.width || y >= self.area.height {
                break;
            }
            if let Some(c) = self.buf.cell_mut((self.area.x + cx, self.area.y + y)) {
                let mut tmp = [0u8; 4];
                c.set_symbol(ch.encode_utf8(&mut tmp));
                c.set_fg(fg);
                c.set_bg(ratatui::style::Color::Reset);
                c.modifier = if bold { Modifier::BOLD } else { Modifier::empty() };
            }
        }
        x + s.chars().count() as u16
    }
    pub fn right(&mut self, xr: u16, y: u16, s: &str, fg: Rgb) {
        let n = s.chars().count() as u16;
        self.put(xr.saturating_sub(n), y, s, fg);
    }
    pub fn cell(&mut self, x: u16, y: u16, sym: &str, fg: Rgb, bg: Rgb) {
        if y >= self.area.height || x >= self.area.width {
            return;
        }
        audit::note(self.area.x + x, self.area.y + y, sym, 1, false);
        let st = self.style(fg, bg, false);
        if let Some(c) = self.buf.cell_mut((self.area.x + x, self.area.y + y)) {
            c.set_symbol(sym);
            c.set_style(st);
        }
    }
}

const EIGHTHS: [&str; 9] = [" ", "▏", "▎", "▍", "▌", "▋", "▊", "▉", "█"];
const SPARK: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];

fn spark(v: &[f32], hi: f32) -> String {
    if hi > 0.0 {
        return v.iter().map(|x| SPARK[((x / hi).clamp(0.0, 1.0) * 7.0).round() as usize]).collect();
    }
    // auto scale between the samples' own min and max, so small changes stay visible
    let mx = v.iter().cloned().fold(f32::MIN, f32::max);
    let mn = v.iter().cloned().fold(f32::MAX, f32::min);
    let lo = mn - (mx - mn) * 0.6;
    let span = (mx - lo).max(mx.abs() * 0.05).max(1e-6);
    v.iter().map(|x| SPARK[(((x - lo) / span).clamp(0.0, 1.0) * 7.0).round() as usize]).collect()
}

fn fill_bg(buf: &mut Buffer, area: Rect, pal: &Palette) {
    let st = Style::default().bg(pal.solid(BG)).fg(pal.solid(TX));
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            if let Some(c) = buf.cell_mut((x, y)) {
                c.set_symbol(" ");
                c.set_style(st);
                c.modifier = Modifier::empty();
            }
        }
    }
}

// ------------------------------------------------------------------ entry
pub fn draw(f: &mut Frame, app: &mut App) {
    // the CPU graph's fast part: every reading as it arrives (one dot column each)
    let when = app.m.snap.when;
    if app.m.ticks > 0 && app.live_cpu.back().is_none_or(|b| when > b.0 + 1e-9) {
        app.live_cpu.push_back((when, app.m.snap.machine));
    }
    while app.live_cpu.len() > FAST_KEEP {
        app.live_cpu.pop_front();
    }
    let area = f.area();
    // portrait (tall, narrow panel) vs landscape: re-picked on every resize, eased with the slide
    let was = app.portrait();
    app.term = (area.width, area.height);
    if app.portrait() != was && app.t > 1.0 {
        app.view_t0 = app.t;
    }
    let buf = f.buffer_mut();
    fill_bg(buf, area, &app.pal);
    if area.height < 8 || area.width < 40 {
        let mut p = Pen { buf, area, pal: &app.pal, fade: 1.0 };
        p.put(0, 0, "rootop: terminal too small", DIM);
        return;
    }
    let fade = if app.started_popin || app.calm { 1.0 } else { 0.0 };
    let panel_fade = (((app.t - 0.4) / 0.6) as f32).clamp(0.0, 1.0).max(fade);
    header(buf, area, app);
    let body = Rect { x: area.x, y: area.y + 1, width: area.width, height: area.height - 2 };
    match app.view {
        0 => ops(buf, body, app, panel_fade),
        1 => machine(buf, body, app, panel_fade),
        2 => runs(buf, body, app, panel_fade),
        3 => timeline(buf, body, app, panel_fade),
        4 => disk(buf, body, app, panel_fade),
        super::TOKENS => super::tokens_view::draw_view(buf, body, app, panel_fade),
        super::BOTH => both(buf, body, app, panel_fade),
        super::WORKS => super::works::draw_view(buf, body, app, panel_fade),
        // a new view must get its own arm here (and in `footer`)
        v => debug_assert!(false, "no draw arm for view {v}"),
    }
    // tab switch: the panel area slides in from the right (6 frames, ease-out)
    let u = ((app.t - app.view_t0) / 0.2) as f32;
    if (0.0..1.0).contains(&u) && !app.calm {
        let off = ((1.0 - (1.0 - (1.0 - u).powi(3))) * 12.0).round() as u16;
        let gtop = if app.garden_visible() { app.garden_rows as u16 + 1 } else { 0 };
        let r = Rect { x: body.x, y: body.y + gtop, width: body.width, height: body.height.saturating_sub(gtop) };
        shift_right(buf, r, off, &app.pal);
    }
    footer(buf, Rect { x: area.x, y: area.y + area.height - 1, width: area.width, height: 1 }, app);
}

fn shift_right(buf: &mut Buffer, r: Rect, off: u16, pal: &Palette) {
    if off == 0 {
        return;
    }
    for y in r.y..r.y + r.height {
        for x in (r.x..r.x + r.width).rev() {
            let src = if x >= r.x + off { buf.cell((x - off, y)).cloned() } else { None };
            if let Some(c) = buf.cell_mut((x, y)) {
                match src {
                    Some(s) => *c = s,
                    None => {
                        c.set_symbol(" ");
                        c.set_style(Style::default().bg(pal.solid(BG)));
                    }
                }
            }
        }
    }
}

/// A slow breath 0..1 (period `per` s) in scene time, or a steady 1 when it can't be shown
/// smoothly (frames too seldom: no animation and a tick slower than 4 Hz; or 256 colours, where
/// a fade is two steps): never a blink.
fn breath(app: &App, per: f64) -> f32 {
    let smooth = app.pal.truecolor && ((app.garden_moves() && !app.calm) || app.tick_secs <= 0.25);
    if smooth { (0.5 + 0.5 * (app.t * std::f64::consts::TAU / per).sin()) as f32 } else { 1.0 }
}

/// The header's live light, the usual live dot, its colour the state (never a blink):
/// - green `●`: data is arriving (it breathes softly, 3.2 s, the same at any rate);
/// - amber `●`: data is late (no tick for 3 ticks and at least 2 s); it eases over from green;
/// - grey `○`: paused.
pub(super) fn live_light(app: &App) -> (&'static str, Rgb) {
    if app.paused {
        return ("○", FAINT);
    }
    let late = (3.0 * app.tick_secs).max(2.0);
    let k = super::tree::smooth(late as f32, late as f32 + 1.0, (app.t - app.tick_at) as f32);
    let live = mix(mix(TIP, BG, 0.3), TIP, breath(app, 3.2));
    ("●", mix(live, AMBER_LATE, k))
}

/// the live light's "late" amber
const AMBER_LATE: Rgb = hex(0xE0A040);

fn header(buf: &mut Buffer, area: Rect, app: &App) {
    let mut p = Pen { buf, area: Rect { height: 1, ..area }, pal: &app.pal, fade: 1.0 };
    let w = area.width;
    let (dot, hb) = live_light(app);
    let mut right = crate::config::rate_label(app.tick_secs);
    if app.paused {
        right = format!("paused · {right}");
    }
    if app.calm {
        right = format!("calm · {right}");
    }
    let clock = super::rewind::clock(app).unwrap_or_else(|| fmt::clock(app.m.snap.when)); // v2 rewind
    // narrow panels: other tabs shrink to their number, then the title and the clock go
    let tab = |k: usize, full: bool| if full { format!(" {} {} ", k + 1, VIEWS[k]) } else { format!(" {} ", k + 1) };
    let tabs_w = |short: bool| -> u16 { (0..VIEWS.len()).map(|k| tab(k, !short || k == app.view).chars().count() as u16).sum() };
    let mut fit = None;
    // the Lantern's pill needs room for at least its count
    // (always reserved, so the tabs never re-fit when a need comes or goes)
    let reserve = super::lantern::PILL_MIN;
    for (short, title, with_clock) in [(false, true, true), (true, true, true), (true, false, true), (true, false, false)] {
        let rs = if with_clock { format!("{right}  {clock} ") } else { format!("{right} ") };
        let lead = if title { 9 } else { 1 };
        if lead + tabs_w(short) + 2 + rs.chars().count() as u16 + 2 + reserve <= w {
            fit = Some((short, title, rs));
            break;
        }
    }
    let (short, title, rs) = fit.unwrap_or((true, false, format!("{right} ")));
    let mut x = if title { p.bold(1, 0, "rootop", BODY) + 2 } else { 1 };
    let tabsel_bg = mix(BG, BODY, 0.22);
    for k in 0..VIEWS.len() {
        let s = tab(k, !short || k == app.view);
        if k == app.view {
            x = p.put_bg(x, 0, &s, BODY, tabsel_bg, true);
        } else {
            x = p.put(x, 0, &s, SEC);
        }
    }
    p.right(w, 0, &rs, if app.rw.on { super::rewind::MUTED } else { DIM }); // v2 rewind
    p.put(w.saturating_sub(rs.chars().count() as u16 + 2), 0, dot, hb);
    super::lantern::pill(&mut p, x + 1, w.saturating_sub(rs.chars().count() as u16 + 3), app);
}

fn footer(buf: &mut Buffer, area: Rect, app: &App) {
    let mut p = Pen { buf, area, pal: &app.pal, fade: 1.0 };
    let hints_full = match app.view {
        0 => "↑↓ move · ⏎ expand · s sort · / filter · a all",
        1 => "per-core heat · who is using the cpu · ⏎ token page",
        2 => "n notify when done · a all",
        3 => "←→ scrub · ⏎ details at cursor · 12h kept in memory",
        4 => "sizes are blocks on disk · rootop never deletes",
        super::TOKENS | super::BOTH => super::tokens_view::hints(&app.tokv),
        super::WORKS => super::works::hints(&app.works),
        _ => "",
    };
    // v2 rewind: its keys in the garden views (`\` first while rewound)
    let rw_hint;
    let hints_full = if app.rw.on {
        rw_hint = format!("\\ live · [ ] scrub · {hints_full}");
        rw_hint.as_str()
    } else if app.garden_visible() {
        let week = if app.garden.extras.on.week && app.view != super::WORKS && !app.garden.extras.week.on() { " · v week" } else { "" };
        rw_hint = format!("{hints_full} · [ ] rewind · R replay{week}");
        rw_hint.as_str()
    } else {
        hints_full
    };
    // the Lantern: while something needs you, `!` goes there (first hint, so it survives narrowing)
    let lantern_hint;
    let hints_full = if app.attn.needs.is_empty() {
        hints_full
    } else {
        lantern_hint = format!("! go to it · {hints_full}");
        lantern_hint.as_str()
    };
    let fps = app.frames.len() as f32 / 60.0f32.min(app.t as f32).max(1.0);
    let bps = match (app.out_bytes.front(), app.out_bytes.back()) {
        (Some(a), Some(b)) if b.0 > a.0 => (b.1 - a.1) as f64 / (b.0 - a.0),
        _ => 0.0,
    };
    // stats on the right; narrow panels drop the least useful parts from the end
    let mut parts = vec![
        // fixed-width fields: the stats never change width as digits change
        format!("self {:>4.1}%", app.m.snap.self_cpu.min(99.9)),
        format!("{:>4}", fmt::bytes(app.m.snap.self_mem as f64)),
        format!("{fps:>2.0} fps"),
        format!("{:>5}/s out", fmt::bytes(bps)),
        "q quit".to_string(),
    ];
    while parts.len() > 1 && parts.join(" · ").chars().count() as u16 + 2 > area.width.saturating_sub(10) {
        parts.remove(if parts.len() > 2 { parts.len() - 2 } else { 1 });
    }
    let s = format!("{} ", parts.join(" · "));
    // keep only the whole hints that fit left of the stats (never cut one mid-word)
    let room = area.width.saturating_sub(s.chars().count() as u16 + 4) as usize;
    let mut hints = String::new();
    for part in hints_full.split(" · ") {
        let next = if hints.is_empty() { part.to_string() } else { format!("{hints} · {part}") };
        if next.chars().count() > room {
            break;
        }
        hints = next;
    }
    let hints = hints.as_str();
    if app.filtering {
        p.put(1, 0, &format!("filter: {}▏", app.filter), BODY);
    } else if let Some((m, t0)) = &app.msg {
        if app.t - t0 < 3.0 {
            p.put(1, 0, &fmt::trunc(m, area.width.saturating_sub(2) as usize), BODY);
        } else {
            p.put(1, 0, hints, FAINT);
        }
    } else {
        p.put(1, 0, hints, FAINT);
    }
    // on narrow panels the stats win over the hint drawn before them
    let sl = s.chars().count() as u16;
    for x in area.width.saturating_sub(sl + 1)..area.width {
        p.cell(x, 0, " ", FAINT, BG);
    }
    p.right(area.width, 0, &s, FAINT);
}

// ------------------------------------------------------------------ garden strip
pub(crate) fn garden_strip(buf: &mut Buffer, area: Rect, app: &mut App, rows: u16) {
    // half blocks: 1×2 scene pixels per cell; kitty graphics: 2×4 (sent as a crisp image)
    let (pxc, pyr) = app.px_per_cell();
    let h = rows as i32 * pyr;
    app.garden_rows = rows as i32;
    // motion: the beds were laid out (on the data tick, or on a resize) for the garden height
    // of the frame before; a new height (the first frame, a resize, `g`, Machine ↔ Runs) can
    // change which runs stand on a terrace. Lay them out again now, before they are drawn, so
    // they move once instead of once now and again at the next tick
    if app.layout_rows != app.garden_rows && !app.rw.on {
        app.layout(app.term.0 as i32);
    }
    // HD: the Sky Garden draws 4×8 px a cell; the layout stays in 2×4 px
    let hd = app.hd();
    let (cpx, cpy) = if hd { (pxc * 2, pyr * 2) } else { (pxc, pyr) };
    app.cv.pxc = cpx;
    app.cv.pyr = cpy;
    app.cv.density = if hd { 2 } else { app.caps.density() };
    let wh0 = (app.cv.w, app.cv.h);
    app.cv.resize(area.width as i32 * cpx, rows as i32 * cpy);
    // a garden too short to draw (a terminal only a few rows tall): leave it out rather than
    // draw a sky with no room below it (the scene needs its 8-px soil plus some sky)
    if h < 24 {
        // (and the resize left the canvas empty: the week's picture is gone from it)
        app.garden.extras.week.unsettle();
        return;
    }
    // motion: the hellscape's looks (the tree's lava and embers, the eclipse, the flames, the
    // lanterns) switch together where the eased heat crosses 2.5; the frame before dissolves
    // into the new one (Rewind's 0.4 s crossfade) instead of every one of them popping
    // (and so do the tree's cracks, sap and dry patch when memory pressure steps down: stepping
    // up plays its own act; the crown's low-disk palette; a sprout that stops burning)
    let hot = app.heat > 2.5;
    let pressure = app.m.snap.mem.pressure.min(2);
    let eased_off = pressure < app.garden_pressure;
    // (the crown's palette for a nearly full disk switches at the eased low-disk weight's middle)
    let low = app.disk_low_s > 0.5;
    // (on fire, a sprout whose run finishes or ends drops its flames and its scared face)
    let burning = if hot { app.garden.burning_sig(&app.beds, app.t) } else { 0 };
    let burn_change = hot && app.garden_hot && burning != app.garden_burning;
    // (and the season's dress, when the calendar turns it; not in the past, which keeps its own)
    let turn = app.garden.extras.year.turning() && !app.rw.on;
    let week = app.garden.extras.week.on() && app.view != super::WORKS;
    if (hot != app.garden_hot || eased_off || low != app.garden_low || burn_change || turn)
        && !week
        && !hd
        && !app.rw.on
        && wh0 == (app.cv.w, app.cv.h)
        && app.started_popin
    {
        super::rewind::hold_frame(app);
    }
    (app.garden_hot, app.garden_pressure, app.garden_low, app.garden_burning) = (hot, pressure, low, burning);
    if turn {
        app.garden.extras.year.turn();
    }
    // the week scene stands in for the garden while it is open (extras::week)
    let r = Rect { x: area.x, y: area.y, width: area.width, height: rows };
    if week && super::extras::week::strip(app, hd) {
        super::rewind::after_draw(app);
        return blit_strip(buf, r, app);
    }
    app.garden.extras.week.unsettle();
    let mut weeds = [0f32; 3];
    for (k, o) in app.m.snap.others.iter().take(3).enumerate() {
        weeds[k] = o.cpu;
    }
    // (the Works can turn its sky a few hours for a moment)
    let clock = super::skyclock::hour_at(app.m.snap.when.max(1.0));
    let (turn, to) = if app.view == super::WORKS { (app.works.play.sky_turn(app.t), app.works.play.sky_to(app.t)) } else { (0.0, None) };
    let hour = (clock + turn).rem_euclid(24.0);
    app.hd.ahead = to.filter(|_| !app.rw.on).map(|to| (clock + to).rem_euclid(24.0));
    // v2 rewind: the past's sky hour and beds; the sky clock's forecasts and the lanterns
    // (both about now) sit out
    let hour = if app.rw.on { app.rw.hour } else { hour };
    let sky_clock = if app.rw.on { Some((std::mem::take(&mut app.garden.sky_clock), std::mem::take(&mut app.garden.lanterns))) } else { None };
    let fade = if app.calm { 1.0 } else { ((app.t / 0.6) as f32).clamp(0.0, 1.0) };
    app.closeup_env(); // v2 closeup
    let si = SceneIn {
        // motion: one clock in both modes (calm draws once a tick, so it is still between
        // ticks; toggling it never moves scene time)
        t: app.t,
        hour,
        heat: app.heat,
        change_t: app.change_t,
        mem: app.mem_s,
        disk: app.disk_s,
        disk_low: app.disk_low_s,
        cpu: app.cpu_s,
        beds: if app.rw.on { &app.rw.beds } else { &app.beds }, // v2 rewind
        weeds,
        right_x: app.right_x,
        compact: app.compact,
        fade,
        season: app.garden.extras.year.season(app.season),
    };
    // v2 closeup: the close-up (or its crossfade) replaces the garden while it's open
    if hd {
        app.hd.draw(&mut app.cv, &si, &mut app.garden);
    } else if !app.closeup.frame(&mut app.cv, &mut app.garden, &si, &app.m.tracker, app.calm) {
        app.garden.draw(&mut app.cv, &si);
    }
    if let Some((sc, ln)) = sky_clock {
        (app.garden.sky_clock, app.garden.lanterns) = (sc, ln); // v2 rewind
    }
    let ov0 = app.cv.overlays.len();
    // v2 closeup end
    #[cfg(test)]
    let mut prof = super::golden::Prof::start();
    // a defined bottom edge: the last pixel row of soil reads as a dark bedrock line
    for x in 0..app.cv.w {
        let c = app.cv.get(x, app.cv.h - 1);
        app.cv.set(x, app.cv.h - 1, mix(c, BG, 0.65));
    }
    super::rewind::after_draw(app); // v2 rewind
    #[cfg(test)]
    prof.mark("strip: bedrock");
    // HUD pills (top right of the scene)
    let ld = app.ld_now;
    let mood = ["calm", "working", "sweating", "EVERYTHING IS ON FIRE"][ld.clamp(0, 3) as usize];
    let s1 = format!(" cpu {:.0}% · {} ", app.cpu_s * 100.0, mood);
    let s1w = s1.chars().count() as i32;
    let (fg1, pill1) = match ld {
        3 => (WHITE, 0.15 + 0.1 * (app.t * 3.0).sin() as f32),
        2 => (WHITE, 0.55),
        _ => (TX, 0.5),
    };
    // pills are placed in cells, left of the floating thermometer (they keep the tree clear),
    // or top right when the sky above the crown is free or there is no room left of the dock
    let s2w_max = 30;
    let hud_right = if hd { app.hd.hud_right(2 * cpy).map(|x| x / 2) } else { app.garden.hud_right(2 * pyr) };
    let wc = match hud_right {
        Some(x) if x / pxc - 1 - s2w_max >= 0 => (x / pxc).min(area.width as i32),
        _ => area.width as i32,
    };
    // (never left of the window: a pill cut at its start loses words; past the right edge it
    // only loses its end padding)
    app.cv.pill((wc - 1 - s1w).max(0), 0, &s1, fg1, pill1, ld >= 2);
    let pressure = ["ok", "drought", "desert · swapping"][app.m.snap.mem.pressure.min(2) as usize];
    let s2 = format!(" memory {} · disk {:.0}% free ", pressure, app.disk_s * 100.0);
    let s2w = s2.chars().count() as i32;
    let warn = app.m.snap.mem.pressure >= 1 || app.disk_s < 0.10;
    app.cv.pill((wc - 1 - s2w).max(0), 1, &s2, if warn { YEL } else { TX }, 0.5, false);
    // motion: in image mode each pill darkens the scene under it; when its text changes length
    // ("memory desert · swapping" → "memory ok") that band glides to the new width instead of
    // uncovering or covering a stretch of sky in one frame (the text itself changes as text)
    let n = app.cv.overlays.len();
    let pxc = app.cv.pxc as f32;
    let same = wh0 == (app.cv.w, app.cv.h);
    for (j, idx) in [(0usize, n - 2), (1, n - 1)] {
        let o = &app.cv.overlays[idx];
        let target = (o.x as f32 * pxc, (o.x + o.text.chars().count() as i32) as f32 * pxc);
        let (x0, x1, t0) = app.pill_span[j];
        let dt = app.t - t0;
        let glide = same && !app.calm && t0 >= 0.0 && (0.0..super::motion::GAP).contains(&dt);
        let mut cur = target;
        if glide {
            // eased out, at most 20 cells a second (a 14-cell change takes ~0.7 s)
            let k = 1.0 - (-(dt as f32) / 0.15).exp();
            let cap = 20.0 * pxc * dt as f32;
            let step = |from: f32, to: f32| from + ((to - from) * k).clamp(-cap, cap);
            cur = (step(x0, target.0), step(x1, target.1));
            if (cur.0 - target.0).abs() < 0.5 && (cur.1 - target.1).abs() < 0.5 {
                cur = target;
            }
        }
        app.pill_span[j] = (cur.0, cur.1, app.t);
        app.cv.overlays[idx].span = Some(cur);
    }
    if ld == 3 {
        // red pill: tint the overlay text background via a warm fg; the pill itself darkens
        if let Some(o) = app.cv.overlays.iter_mut().rev().nth(1) {
            o.fg = mix(WHITE, hex(0xF7C1C1), 0.5 + 0.5 * (app.t * 3.0).sin() as f32);
        }
    }
    if app.closeup.on() || app.view == super::WORKS {
        app.cv.overlays.truncate(ov0); // v2 closeup (and the Rootworks): no HUD pills
    }
    #[cfg(test)]
    prof.mark("strip: pills");
    blit_strip(buf, r, app);
    #[cfg(test)]
    prof.mark("strip: blit");
}

/// The garden's canvas onto the screen: as an image with its text over it, or in half blocks.
fn blit_strip(buf: &mut Buffer, r: Rect, app: &mut App) {
    if app.graphics() {
        app.cv.bake_pills();
        app.cv.blit_text(buf, r, &app.pal);
        app.garden_rect = Some(r);
    } else {
        app.cv.blit(buf, r, 0, &app.pal);
    }
}

/// Thin soil-toned rule separating the garden (scene + bed labels) from the panel below.
fn garden_rule(buf: &mut Buffer, area: Rect, y: u16, app: &App) {
    let mut p = Pen { buf, area, pal: &app.pal, fade: 1.0 };
    let rule = mix(BG, hex(0x7a5c3c), 0.45);
    for x in 0..area.width {
        p.cell(x, y, "─", rule, BG);
    }
}

fn garden_labels(buf: &mut Buffer, area: Rect, y: u16, app: &App) {
    let mut p = Pen { buf, area, pal: &app.pal, fade: 1.0 };
    if app.garden.extras.week.on() && app.view != super::WORKS {
        return super::extras::week::hint_row(&mut p, y, app);
    }
    if app.closeup.on() {
        return super::closeup::hint_row(&mut p, y, app); // v2 closeup
    }
    let w = area.width as i32;
    let k = app.px_per_cell().0; // bed positions are in scene pixels
    let mut next_free = 0i32;
    for b in app.beds.iter().filter(|b| b.lift == 0) {
        let (bx0, bx1) = (b.x0 / k, b.x1 / k);
        let x = bx0.max(next_free) as u16;
        let width = (bx1 - bx0 + 3).max(8) as usize;
        let g = app.m.snap.projects.iter().find(|g| g.name == b.name);
        let name = fmt::trunc(&b.name, width.saturating_sub(2));
        let mut xe = p.put(x, y, &name, BODY);
        let info = if b.idle {
            match g {
                Some(g) if g.cpu >= 5.0 => format!(" · {:.0}%", g.cpu),
                _ => " · idle".to_string(),
            }
        } else {
            let n = app.m.runs_for(&b.name).map(|r| r.runs.len()).unwrap_or(0);
            let ses = g.map(|g| g.cc_sessions.max(g.agents.len() as u32)).unwrap_or(0);
            let mut s = format!("  {n} run{}", if n == 1 { "" } else { "s" });
            if ses > 0 {
                s += &format!(" · {ses} agent{}", if ses == 1 { "" } else { "s" });
            }
            if b.hidden > 0 {
                s += &format!(" · {} not shown", b.hidden);
            }
            s
        };
        let room = (bx0 + width as i32 - xe as i32 - 1).max(0) as usize;
        xe = p.put(xe, y, &fmt::trunc(&info, room), DIM);
        next_free = xe as i32 + 1;
    }
    let ox = (app.right_x + if app.compact { 0 } else { 4 }) / k;
    if ox >= next_free {
        p.put(ox as u16, y, "other", FAINT);
    }
    let tx = (app.right_x + if app.compact { 10 } else { 19 } + 6) / k;
    let free = app.fs.free as f64;
    let s = if app.disk_s < 0.04 { "EMPTY".to_string() } else { format!("{} free", fmt::bytes(free)) };
    let sx = (tx - s.chars().count() as i32 / 2).min(w - s.chars().count() as i32);
    if sx > ox + 5 {
        p.put(sx.max(0) as u16, y, &s, if app.disk_s < 0.1 { ORG } else { DIM });
    }
}

// ------------------------------------------------------------------ 3 · Runs
fn run_rows_needed(app: &App) -> usize {
    let mut n = 0;
    for (_, pr) in sorted_runs_projects(app) {
        // the DONE row is always counted: room for it is kept before the first run finishes
        n += 3 + pr.runs.len();
    }
    n.max(2)
}

fn sorted_runs_projects(app: &App) -> Vec<(&String, &crate::progress::ProjectRuns)> {
    let live: std::collections::HashSet<&str> = app.m.snap.projects.iter().map(|g| g.name.as_str()).collect();
    let mut v: Vec<_> = app
        .m
        .tracker
        .projects
        .iter()
        .filter(|(k, p)| {
            !p.runs.is_empty()
                && (live.contains(k.as_str())
                    || app.show_all
                    || p.runs.iter().any(|r| r.ended_at.is_some() || r.status == Status::Running || r.status == Status::Stalled))
        })
        .collect();
    v.sort_by(|a, b| b.1.runs.len().cmp(&a.1.runs.len()).then(a.0.cmp(b.0)));
    v
}

fn runs(buf: &mut Buffer, area: Rect, app: &mut App, fade: f32) {
    let need = run_rows_needed(app) as u16;
    let size = (area.width, area.height);
    if app.run_need.0 != size || need > app.run_need.1 {
        app.run_need = (size, need);
    }
    let rows = app.garden_rows_for(area.height, app.run_need.1 + 2);
    garden_strip(buf, area, app, rows);
    garden_labels(buf, area, rows, app);
    garden_rule(buf, area, rows + 1, app);
    let tab = Rect { x: area.x, y: area.y + rows + 2, width: area.width, height: area.height.saturating_sub(rows + 2) };
    let used = run_table(buf, tab, app, fade).max(need);
    if app.run_used.0 != size || used > app.run_used.1 {
        app.run_used = (size, used);
    }
    let used = app.run_used.1;
    // the height left under the table shows the machine's pulse and recent events
    let free = tab.height.saturating_sub(used + 1);
    if free >= 6 {
        let r = Rect { x: area.x, y: tab.y + used + 1, width: area.width, height: free };
        pulse(buf, r, app, fade);
    }
}

/// Portrait filler under the run table: CPU (10 min), memory, and the latest events.
fn pulse(buf: &mut Buffer, r: Rect, app: &App, fade: f32) {
    let mut p = Pen { buf, area: r, pal: &app.pal, fade };
    let w = r.width;
    let rule = mix(BG, hex(0x7a5c3c), 0.45);
    for x in 0..w {
        p.cell(x, 0, "─", rule, BG);
    }
    let s = &app.m.snap;
    let x = 1 + CPU_LABEL_W + 2;
    let gw = w.saturating_sub(x + 10) as usize;
    p.put(1, 1, &cpu_label(app, gw), FAINT);
    let x2 = p.put(w.saturating_sub(9), 1, &format!("{:>4.0}% ", s.machine * 100.0), cpu_col(s.machine));
    let _ = x2;
    // the graph grows into height the event list does not need
    let gh = r.height.saturating_sub(5 + 12).clamp(2, 8);
    cpu_graph(&mut p, x, 1, gw, gh as usize, app, false);
    let my = gh + 2;
    let m = &s.mem;
    let used = m.app + m.wired + m.compressed;
    let x = p.put(1, my, "MEMORY   ", FAINT);
    let bw = w.saturating_sub(x + 14);
    let f = (used as f32 / m.total.max(1) as f32 * bw as f32).round() as u16;
    let pc = [TIP, ORG, RED][m.pressure.min(2) as usize];
    for k in 0..bw {
        p.cell(x + k, my, if k < f { "█" } else { "░" }, if k < f { pc } else { hex(0x3a3a36) }, BG);
    }
    p.put(x + bw + 1, my, &format!("{} / {}", gib(used), gib(m.total)), TX);
    let mut y = my + 2;
    if y < r.height {
        p.put(1, y, "recent", FAINT);
        y += 1;
    }
    let evs: Vec<_> = app.m.events.iter().rev().take(r.height.saturating_sub(y) as usize).collect();
    if evs.is_empty() && y < r.height {
        p.put(1, y, "no events yet", FAINT);
    }
    for e in evs {
        let col = match e.kind {
            EvKind::Finished => TIP,
            EvKind::Exited => RED,
            EvKind::Warn => ORG,
            EvKind::Info => DIM,
        };
        let x = p.put(1, y, e.kind.glyph(), col);
        let x = p.put(x + 1, y, &fmt::clock(e.t), DIM);
        let text = if e.project.is_empty() { e.text.clone() } else { format!("{} · {}", e.project, e.text) };
        p.put(x + 1, y, &fmt::trunc(&text, w.saturating_sub(x + 2) as usize), TX);
        y += 1;
    }
}

/// Draws the run table; returns how many rows it used.
fn run_table(buf: &mut Buffer, area: Rect, app: &App, fade: f32) -> u16 {
    let w = area.width;
    let mut p = Pen { buf, area, pal: &app.pal, fade };
    let projs = sorted_runs_projects(app);
    let mut y = 0u16;
    // jobs that are working but report no progress: CPU, memory and running time instead of a bar
    let active_progress: std::collections::HashSet<&str> =
        projs.iter().filter(|(_, pr)| pr.runs.iter().any(|r| r.status == Status::Running || r.status == Status::Stalled)).map(|(n, _)| n.as_str()).collect();
    let mut busy: Vec<(&crate::collect::ProjectGroup, Vec<&crate::collect::ProcRow>)> = vec![];
    let me = std::process::id() as i32;
    for g in &app.m.snap.projects {
        if g.scratch || active_progress.contains(g.name.as_str()) {
            continue;
        }
        let jobs: Vec<&crate::collect::ProcRow> =
            g.procs.iter().filter(|q| q.pid != me && q.cpu >= 20.0 && q.up_secs >= 10.0 && !SHELLS.contains(&q.name.as_str())).collect();
        if !jobs.is_empty() {
            busy.push((g, jobs));
        }
    }
    if projs.is_empty() && busy.is_empty() {
        let tw = w.saturating_sub(3) as usize;
        p.put(2, 1, &fmt::trunc("Nothing running with progress or heavy CPU right now.", tw), DIM);
        p.put(2, 2, &fmt::trunc("Call report(run, step, total) from a training loop (examples/rootop_progress.py),", tw), FAINT);
        p.put(2, 3, &fmt::trunc("or map a job's own JSON with [[progress]] in ~/.config/rootop/config.toml.", tw), FAINT);
        return 4;
    }
    for (g, jobs) in &busy {
        if y + 2 >= area.height {
            break;
        }
        p.put(1, y, "●", TIP);
        let x = p.bold(3, y, &g.name, BODY);
        p.put(x, y, "  working · no progress data", DIM);
        y += 1;
        for (s, x, right) in [("job", 2u16, false), ("cpu", 34, true), ("memory", 44, true), ("running", 56, true)] {
            if right {
                p.right(x, y, s, FAINT)
            } else {
                p.put(x, y, s, FAINT);
            }
        }
        y += 1;
        for q in jobs.iter().take(6) {
            if y >= area.height {
                break;
            }
            let label = if q.detail.is_empty() { q.name.clone() } else { format!("{} {}", q.name, q.detail) };
            p.put(2, y, &fmt::trunc(&label, 26), TX);
            p.right(34, y, &format!("{:.0}%", q.cpu), cpu_col(q.cpu / 100.0));
            p.right(44, y, &fmt::bytes(q.mem as f64), SEC);
            p.right(56, y, &fmt::dur(q.up_secs), SEC);
            y += 1;
        }
        y += 1;
    }
    if projs.is_empty() {
        if y + 1 < area.height {
            p.put(2, y, "tip: report(run, step, total) from the job turns these into progress sprouts (examples/rootop_progress.py)", FAINT);
        }
        return y + 1;
    }
    // narrow (portrait) panels: shorter run / phase columns and no it/s column
    let narrow = w < 96;
    // very narrow: no phase column (the leaves' colour still shows it) and a short eta column
    let tiny = w < 64;
    // vital signs: a loss column (sparkline + latest) wherever there is room, reserved even
    // before any run reports a loss, so the bars never shift when the first loss arrives
    let loss_col = !narrow && w >= 112;
    let (c_run, c_ph, c_bar) = if tiny {
        (2u16, 12u16, 12u16)
    } else if narrow {
        (2u16, 15u16, 22u16)
    } else {
        (2u16, 18u16, 26u16)
    };
    let bar_w = if tiny {
        (w as i32 - c_bar as i32 - 6 - 9).clamp(4, 40) as u16
    } else if narrow {
        (w as i32 - c_bar as i32 - 6 - 17).clamp(6, 40) as u16
    } else {
        (w as i32 - 70 - if loss_col { LOSS_W as i32 + 1 } else { 0 }).clamp(10, 40) as u16
    };
    let c_pct = c_bar + bar_w + 6;
    let c_rate = if narrow { w + 10 } else { c_pct + 2 };
    let c_eta = w - 2;
    let c_loss = c_rate + 18;
    let now = app.m.snap.when;
    for (name, pr) in projs {
        if y >= area.height {
            break;
        }
        // project heading
        p.put(1, y, "●", BODY);
        let x = p.bold(3, y, &fmt::trunc(name, w.saturating_sub(6) as usize), BODY);
        let batch = pr.batch.clone().unwrap_or_default();
        let live: Vec<_> = pr.runs.iter().filter(|r| r.status == Status::Running || r.status == Status::Stalled).collect();
        let rate: f64 = live.iter().filter(|r| r.status == Status::Running).map(|r| r.rate).sum();
        let rem: f64 = live.iter().map(|r| (r.total - r.done).max(0.0)).sum();
        let note = app.garden.batch_note.clone().filter(|(_, t0)| app.t >= *t0 - 0.5);
        // the batch label sits between the name and the right-hand note, only where it fits
        let right_w = if note.is_some() || pr.batch_done_at.is_some() {
            24
        } else if rate > 0.0 {
            format!("batch eta ≈ ❀ {} ({})", fmt::clock(now + rem / rate), fmt::eta(rem / rate)).chars().count() as u16
        } else {
            0
        };
        if !batch.is_empty() && x + 2 + batch.chars().count() as u16 + 2 + right_w < w {
            p.put(x, y, &format!("  {batch}"), DIM);
        }
        if let Some((txt, t0)) = note {
            let a = (((app.t - t0) / 0.5) as f32).clamp(0.0, 1.0);
            p.right(w - 1, y, &txt, mix(BG, PET, a));
        } else if let Some(done_at) = pr.batch_done_at {
            let d = done_at - pr.batch_start.unwrap_or(done_at);
            p.right(w - 1, y, &format!("✿ batch complete · {}", fmt::dur(d)), PET);
        } else if rate > 0.0 {
            // narrow: "≈ 04:23 (1m)" without the words, and never over the project name
            let lead = if x + 2 + right_w < w { "batch eta ≈ " } else { "≈ " };
            let s = format!("{lead}❀ {} ({})", fmt::clock(now + rem / rate), fmt::eta(rem / rate));
            let n = s.chars().count() as u16;
            let x0 = (w - 1).saturating_sub(n).max(x + 1);
            let x1 = p.put(x0, y, lead, DIM);
            let x1 = p.put(x1, y, "❀ ", PET); // the batch's flower-star on the sun's arc
            let x2 = p.put(x1, y, &fmt::clock(now + rem / rate), WATER2);
            p.put(x2, y, &format!(" ({})", fmt::eta(rem / rate)), DIM);
            if app.notify.contains(name) {
                p.put(x0.saturating_sub(10), y, "🔔 notify", YEL);
            }
        }
        y += 1;
        // column header
        for (s, x, right) in [
            ("run", c_run, false),
            ("phase", c_ph, false),
            ("progress", c_bar, false),
            ("done", c_pct, true),
            ("rate", c_rate, false),
            ("eta", c_eta, true),
            ("loss", c_loss, false),
        ] {
            if (s == "phase" && tiny) || (s == "rate" && narrow) || (s == "progress" && bar_w < 9) || (s == "loss" && !loss_col) {
                continue;
            }
            if right {
                p.right(x, y, s, FAINT);
            } else {
                p.put(x, y, s, FAINT);
            }
        }
        y += 1;
        let space = area.height.saturating_sub(y + 1) as usize;
        let fold_done = pr.runs.len() > space;
        let mut done_list = vec![];
        for (i, r) in pr.runs.iter().enumerate() {
            if fold_done && r.status == Status::Done {
                done_list.push(r);
                continue;
            }
            if y >= area.height.saturating_sub(1) {
                break;
            }
            let key = r.path.to_string_lossy().to_string();
            // a finished run is always 100% with a full bar (the eased display value may lag);
            // a running one never rounds up to 100%
            let f = if r.status == Status::Done { 1.0 } else { app.disp_frac(&key, r.frac() as f32).min(0.999) };
            if i % 2 == 0 {
                for xx in 1..w - 1 {
                    p.cell(xx, y, " ", TX, mix(BG, WHITE, 0.02));
                }
            }
            let rowbg = if i % 2 == 0 { mix(BG, WHITE, 0.02) } else { BG };
            let dead = r.status == Status::Wilted;
            p.put_bg(c_run, y, &fmt::trunc(&r.label, (c_ph - c_run - 1) as usize), if dead { DANGER } else { TX }, rowbg, false);
            let lb = app.later_phase(r);
            if !tiny {
                p.put_bg(c_ph, y, &fmt::trunc(&r.phase, (c_bar - c_ph - 1) as usize), if lb { TEAL2 } else { DIM }, rowbg, false);
            }
            // the bar and its percentage glide to each new progress reading
            let f = gv(app, &format!("run·{}", r.path.display()), f);
            bar(&mut p, c_bar, y, bar_w, f, r.status, lb, app.t, app.heat, rowbg);
            let pct = format!("{:.0}%", (f * 100.0).floor());
            p.put_bg(c_pct - pct.chars().count() as u16, y, &pct, TX, rowbg, false);
            let (txt, col) = match r.status {
                Status::Done => {
                    // the rate column shows the run's average speed; the eta column how long it took
                    let took = r.took();
                    if took > 0.0 && r.done > 0.0 && !narrow {
                        p.put_bg(c_rate, y, &format!("{:>5.2} it/s avg", r.done / took), FAINT, rowbg, false);
                    }
                    (if tiny { format!("✿ {}", fmt::dur(took)) } else { format!("✿ done in {}", fmt::dur(took)) }, PET)
                }
                Status::Stalled if tiny => (format!("z {}", fmt::dur(now - r.mtime)), SKYBLUE),
                Status::Stalled => (format!("asleep · {}", fmt::dur(now - r.mtime)), SKYBLUE),
                Status::Wilted if tiny => ("✗ wilted".to_string(), DANGER),
                Status::Wilted => (format!("✗ wilted · {}", fmt::clock(r.ended_at.unwrap_or(now))), DANGER),
                Status::Running => {
                    let rate_col = if app.heat > 1.5 { ORG } else { DIM };
                    if !narrow {
                        let rs = format!("{:>5.2} it/s ", r.rate);
                        let xr = p.put_bg(c_rate, y, &rs, rate_col, rowbg, false);
                        let hist: Vec<f32> = r.rate_hist.iter().cloned().collect();
                        p.put_bg(xr, y, &spark(&hist, 0.0), if app.heat > 1.5 { ORG } else { LEAF }, rowbg, false);
                    }
                    let e = r.eta().map(fmt::eta).unwrap_or("…".into());
                    (
                        e,
                        if app.heat > 2.5 {
                            DANGER
                        } else if app.heat > 1.5 {
                            ORG
                        } else {
                            DIM
                        },
                    )
                }
            };
            p.put_bg(c_eta - txt.chars().count() as u16, y, &txt, col, rowbg, false);
            if loss_col && !r.loss_hist.is_empty() {
                loss_cell(&mut p, c_loss, y, r, rowbg);
            }
            // the sky clock's mark for this run (same glyph and colour as on the sun's arc)
            if matches!(r.status, Status::Running | Status::Stalled) && !tiny {
                let mc = if r.status == Status::Stalled {
                    SKYBLUE
                } else if lb {
                    TEAL2
                } else {
                    PET
                };
                // a fixed column left of the widest eta text, so the mark never steps with the digits
                let slot = if r.status == Status::Stalled { 14 } else { 6 };
                p.put_bg(c_eta - (txt.chars().count() as u16).max(slot) - 2, y, "✦", mc, rowbg, false);
            }
            y += 1;
        }
        // DONE row
        let done: Vec<_> = if fold_done { done_list } else { pr.runs.iter().filter(|r| r.status == Status::Done).collect() };
        if !done.is_empty() && y < area.height {
            let mut x = p.put(c_run, y, "DONE ", FAINT);
            let avg = done.iter().map(|r| r.took()).sum::<f64>() / done.len() as f64;
            for r in &done {
                let s = format!("✓ {} {}  ", r.label, fmt::dur(r.took()));
                if x + s.chars().count() as u16 > w - 18 {
                    x = p.put(x, y, "… ", DIM);
                    break;
                }
                x = p.put(x, y, "✓ ", LEAF);
                x = p.put(x, y, &format!("{} {}  ", r.label, fmt::dur(r.took())), TX);
            }
            p.right(w - 2, y, &format!("avg {}/run", fmt::dur(avg)), DIM);
            y += 1;
        }
        y += 0;
    }
    y
}

/// width of the loss column: an 8-cell sparkline, a space, a 6-wide value
const LOSS_W: u16 = 15;

/// The loss column: a log-scale sparkline of the run's loss history and its latest value,
/// tinted by health (dim good, amber plateau / spike, red NaN).
fn loss_cell(p: &mut Pen, x: u16, y: u16, r: &crate::progress::Run, rowbg: Rgb) {
    use crate::progress::Health;
    let h = &r.loss_hist;
    let n = h.len();
    let buckets = n.min(8);
    let logs = h.iter().all(|v| !v.is_finite() || *v > 0.0);
    let val: Vec<f32> = (0..buckets)
        .map(|b| {
            let (a, z) = (b * n / buckets, ((b + 1) * n / buckets).max(b * n / buckets + 1));
            let (mut sum, mut k) = (0.0f32, 0);
            for v in h.range(a..z) {
                if !v.is_finite() {
                    return f32::INFINITY;
                }
                sum += if logs { v.log10() } else { *v };
                k += 1;
            }
            sum / k.max(1) as f32
        })
        .collect();
    let fin = val.iter().filter(|v| v.is_finite());
    let mx = fin.clone().fold(f32::MIN, |a, &b| a.max(b));
    let mn = fin.fold(f32::MAX, |a, &b| a.min(b));
    let span = mx - mn;
    let sp: String = val
        .iter()
        .map(|v| {
            if !v.is_finite() {
                SPARK[7]
            } else if span < 1e-6 {
                SPARK[3]
            } else {
                SPARK[((v - mn) / span * 7.0).round().clamp(0.0, 7.0) as usize]
            }
        })
        .collect();
    let col = if r.status == Status::Done {
        FAINT
    } else {
        match r.health {
            Health::Nan => DANGER,
            Health::Plateau | Health::Spike => ORG,
            Health::Good => DIM,
            Health::Unknown => FAINT,
        }
    };
    p.put_bg(x, y, &sp, col, rowbg, false);
    let last = *h.back().unwrap_or(&0.0);
    let a = last.abs();
    let s = if last.is_nan() {
        "NaN".to_string()
    } else if last.is_infinite() {
        if last > 0.0 { "inf".into() } else { "-inf".into() }
    } else if a >= 1e5 || (a > 0.0 && a < 1e-3) {
        format!("{last:.0e}")
    } else if a >= 100.0 {
        format!("{last:.0}")
    } else if a >= 10.0 {
        format!("{last:.1}")
    } else if a >= 1.0 {
        format!("{last:.2}")
    } else {
        format!("{last:.4}")
    };
    let vcol = if r.health == Health::Good && r.status != Status::Done { SEC } else { col };
    p.put_bg(x + LOSS_W - s.chars().count() as u16, y, &s, vcol, rowbg, false);
}

#[allow(clippy::too_many_arguments)]
fn bar(p: &mut Pen, x: u16, y: u16, n: u16, f: f32, st: Status, lbfgs: bool, t: f64, heat: f32, rowbg: Rgb) {
    let fl = f.clamp(0.0, 1.0) * n as f32;
    let tip = fl.ceil() as i32 - 1;
    for k in 0..n {
        let u = k as f32 / (n - 1).max(1) as f32;
        let mut c = if u < 0.5 { mix(hex(0x854F0B), LEAF, u * 2.0) } else { mix(LEAF, TIP, (u - 0.5) * 2.0) };
        if lbfgs {
            c = mix(c, if u < 0.5 { hex(0x0F6E56) } else { TEAL2 }, 0.7);
        }
        match st {
            Status::Done => c = mix(c, TIP, 0.6),
            Status::Wilted => {
                c = mix(c, FAINT, 0.8);
                if k as i32 == tip {
                    c = mix(c, RED, 0.8);
                }
            }
            Status::Stalled if k as i32 == tip => c = mix(c, SKYBLUE, 0.5 + 0.5 * (t * 3.0).sin() as f32),
            Status::Running if heat > 2.5 && k as i32 == tip => c = mix(RED, YEL, 0.5 + 0.5 * (t * 4.0).sin() as f32),
            _ => {}
        }
        let fr = (fl - k as f32).clamp(0.0, 1.0);
        if fr <= 0.0 {
            p.cell(x + k, y, "▉", TRACK, rowbg);
        } else if fr >= 1.0 {
            p.cell(x + k, y, "▉", c, rowbg);
        } else {
            let e = ((fr * 8.0).round() as usize).clamp(1, 7);
            p.cell(x + k, y, EIGHTHS[e], c, TRACK);
        }
    }
    if st == Status::Done {
        p.cell(x + n + 1, y, "✿", PET, rowbg);
    }
}

// ------------------------------------------------------------------ 1 · Ops
pub fn ops_toggle(app: &mut App) {
    if let Some(name) = app.ops_rows.get(app.sel).and_then(|r| r.clone()) {
        if is_expanded(app, &name, 0) {
            app.expanded.remove(&name);
            app.collapsed.insert(name);
        } else {
            app.collapsed.remove(&name);
            app.expanded.insert(name);
        }
    }
}
fn is_expanded(app: &App, name: &str, rank: usize) -> bool {
    if app.collapsed.contains(name) {
        return false;
    }
    app.expanded.contains(name) || rank == 0
}

fn mini_bed(app: &App, name: &str, w: i32) -> Canvas {
    // 2-row (4 px) bed: tiny sprouts per run, bees for sessions
    let mut cv = Canvas::new(w, 4);
    for y in 0..4 {
        cv.row(y, app.pal.ui(BG));
    }
    for x in 0..w {
        cv.set(x, 3, hex(0x3a2a1c));
    }
    let mut x = 1;
    if let Some(pr) = app.m.runs_for(name) {
        for r in &pr.runs {
            if x + 3 > w - 3 {
                break;
            }
            let (body, dead) = match r.status {
                Status::Wilted => (DIM, true),
                _ => (BODY, false),
            };
            let xf = x as f32;
            cv.p(xf, 2.0, body);
            cv.p(xf + 1.0, 2.0, body);
            cv.p(xf + 2.0, 2.0, body);
            cv.p(xf + 1.0, 1.0, body);
            if dead {
                cv.p(xf + 2.0, 1.0, hex(0x854F0B));
            } else {
                let st = r.stage();
                let lc = if app.later_phase(r) { TEAL } else { LEAF };
                if st >= 1 {
                    cv.p(xf + 2.0, 0.0, lc);
                }
                if st >= 2 {
                    cv.p(xf, 0.0, lc);
                }
                if st == 4 {
                    cv.p(xf + 1.0, 0.0, BLUSH);
                }
                if st == 5 {
                    cv.p(xf + 1.0, 0.0, PET);
                }
                if r.status == Status::Stalled {
                    cv.p(xf + 1.0, 1.0, SKYBLUE);
                }
            }
            x += 4;
        }
    }
    if let Some(g) = app.m.snap.projects.iter().find(|g| g.name == name) {
        for k in 0..g.cc_sessions.min(2) as i32 {
            let bx = (w - 3 - k * 4) as f32;
            let by = if g.cc_cpu > 1.5 { ((app.t * 1.5 + k as f64).sin() * 0.6 + 0.6).round() as f32 } else { 2.0 };
            cv.p(bx, by, YEL);
            cv.p(bx + 1.0, by, SHADE);
            cv.p(bx + 2.0, by, YEL);
        }
    }
    cv
}

fn ops(buf: &mut Buffer, area: Rect, app: &mut App, fade: f32) {
    let w = area.width;
    // AI tokens column (today's work tokens + 7-day sparkline) when any agent's logs exist
    let show_tok = app.tok.any();
    let mut cols: Vec<(&str, u16)> = vec![("CPU", 7), ("MEM", 7), ("THR", 5), ("DISK r/w", 15), ("CPU-TIME", 10), ("UP", 7), ("", 1)];
    if show_tok {
        cols.insert(3, ("AI tok · 7d", 15));
    }
    let tok_cell = |name: &str| -> (String, Rgb) {
        match app.tok.projects.get(name) {
            Some(pt) if pt.all > 0 => {
                let wk: Vec<f32> = pt.week.iter().map(|v| *v as f32).collect();
                let hi = wk.iter().cloned().fold(1.0, f32::max);
                let v = if app.show_cost && pt.cost_today > 0.0 { format!("≈${:.2}", pt.cost_today) } else { fmt::count(pt.today.work()) };
                (format!("{v} {}", spark(&wk, hi)), if pt.live { HONEY } else { SEC })
            }
            _ => ("--".into(), FAINT),
        }
    };
    // narrow panels: columns drop (uptime first, the AI column last) until the name has room
    let all_cols: Vec<&str> = cols.iter().map(|c| c.0).collect();
    for d in ["UP", "CPU-TIME", "THR", "DISK r/w", "AI tok · 7d"] {
        if w.saturating_sub(cols.iter().map(|c| c.1).sum::<u16>() + 2) >= 36 {
            break;
        }
        cols.retain(|c| c.0 != d);
    }
    let kept = |name: &str| cols.iter().any(|c| c.0 == name);
    // the values of a row, in the original column order, reduced to the columns on screen
    let on_screen = |vals: Vec<String>| -> Vec<(&str, String)> { all_cols.iter().cloned().zip(vals).filter(|(n, _)| kept(n)).collect() };
    let col_of = |name: &str| cols.iter().position(|c| c.0 == name);
    let fixed: u16 = cols.iter().map(|c| c.1).sum();
    let name_w = w.saturating_sub(fixed + 2).max(20);
    let colx = |k: usize| -> u16 { 1 + name_w + cols[..=k].iter().map(|c| c.1).sum::<u16>() };
    // build row list
    let mut projects: Vec<&crate::collect::ProjectGroup> = app
        .m
        .snap
        .projects
        .iter()
        .filter(|g| {
            app.show_all
                || g.procs.iter().any(|p| !SHELLS.contains(&p.name.as_str()))
                || g.cc > 0
                || app.m.runs_for(&g.name).map(|r| !r.runs.is_empty()).unwrap_or(false)
        })
        .filter(|g| {
            app.filter.is_empty()
                || g.name.to_lowercase().contains(&app.filter.to_lowercase())
                || g.procs.iter().any(|p| p.name.contains(&app.filter) || p.detail.contains(&app.filter))
        })
        .collect();
    match app.sort {
        Sort::Cpu => projects.sort_by(|a, b| b.cpu.total_cmp(&a.cpu)),
        Sort::Mem => projects.sort_by_key(|g| std::cmp::Reverse(g.mem)),
        Sort::Disk => projects.sort_by(|a, b| (b.rd + b.wr).total_cmp(&(a.rd + a.wr))),
        Sort::Name => projects.sort_by_key(|g| g.name.to_lowercase()),
    }
    let mut rows_meta: Vec<Option<String>> = vec![];
    let sel = app.sel;
    {
        let mut p = Pen { buf, area, pal: &app.pal, fade };
        let sort_s = match app.sort {
            Sort::Cpu => "cpu",
            Sort::Mem => "mem",
            Sort::Disk => "disk",
            Sort::Name => "name",
        };
        p.put(1, 0, "PROJECT / PROCESS", FAINT);
        for (k, (s, _)) in cols.iter().enumerate() {
            p.right(colx(k) - 1, 0, s, FAINT);
        }
        let fl = if app.filter.is_empty() { String::new() } else { format!(" · filter: {}", app.filter) };
        let sort_label = format!("  sort: {sort_s}▾{fl}");
        // only where it clears the first column heading
        if 18 + sort_label.chars().count() as u16 + 1 < colx(0).saturating_sub(5) {
            p.put(18, 0, &sort_label, DIM);
        }
        let mut y = 1u16;
        let maxy = area.height.saturating_sub(2);
        for (rank, g) in projects.iter().enumerate() {
            if y >= maxy {
                break;
            }
            let exp = is_expanded(app, &g.name, rank);
            let is_sel = rows_meta.len() == sel;
            rows_meta.push(Some(g.name.clone()));
            let bg = if is_sel { mix(BG, BODY, 0.14) } else { BG };
            for xx in 0..w {
                p.cell(xx, y, " ", TX, bg);
            }
            let tri = if exp { "▾ " } else { "▸ " };
            let x = p.put_bg(1, y, tri, BODY, bg, false);
            let x = p.put_bg(x, y, &fmt::trunc(&g.name, name_w as usize - 18), WATER2, bg, true);
            let nruns = app.active_runs_label(&g.name);
            // the run count stops short of the mini bed drawn at the end of the name column
            let room = name_w.saturating_sub(14).saturating_sub(x + 1) as usize;
            p.put_bg(x + 1, y, &fmt::trunc(&nruns, room), DIM, bg, false);
            let threads: u32 = g.procs.iter().filter_map(|p| p.threads).sum();
            let mut vals = vec![
                format!("{:.0}%", g.cpu),
                fmt::bytes(g.mem as f64),
                if threads > 0 { threads.to_string() } else { "--".into() },
                format!("{} / {}", fmt::rate(g.rd), fmt::rate(g.wr)),
                fmt::dur(g.cpu_secs),
                fmt::dur(g.up_secs),
            ];
            let (tv, tcol) = tok_cell(&g.name);
            if show_tok {
                vals.insert(3, tv);
            }
            for (k, (cn, v)) in on_screen(vals).iter().enumerate() {
                let n = v.chars().count() as u16;
                let col = if k == 0 {
                    cpu_col(g.cpu / 100.0)
                } else if cn.starts_with("AI") {
                    tcol
                } else {
                    TX
                };
                p.put_bg(colx(k).saturating_sub(1 + n), y, v, col, bg, k == 0);
            }
            y += 1;
            // mini bed line (second row of the 2-row bed)
            if y < maxy {
                rows_meta.push(None);
                y += 1;
            }
            if exp {
                let mut idle_n = 0;
                let mut idle_mem = 0u64;
                for pr in &g.procs {
                    let busy = pr.cpu >= 0.5 || pr.mem > 80_000_000 || pr.rd + pr.wr > 10_000.0;
                    if !busy || SHELLS.contains(&pr.name.as_str()) && pr.cpu < 0.5 {
                        idle_n += 1;
                        idle_mem += pr.mem;
                        continue;
                    }
                    if y >= maxy {
                        break;
                    }
                    rows_meta.push(None);
                    let lab = app.run_label_for_pid(&g.name, pr.pid).unwrap_or_default();
                    // the agent session that started it, read from the inherited environment
                    let tag = pr.agent.as_ref().map(|a| format!("◆{a} ")).unwrap_or_default();
                    let s = format!("{:>6} {tag}{} {}", pr.pid, fmt::trunc(&pr.name, 14), if lab.is_empty() { pr.detail.clone() } else { lab });
                    p.put(4, y, &fmt::trunc(&s, name_w as usize - 4), TX);
                    if !tag.is_empty() && name_w as usize > 4 + 7 + 8 {
                        p.put(4 + 7, y, &tag, PRO);
                    }
                    let stalled_io = pr.cpu > 50.0 && pr.wr < 1.0 && false;
                    let mut vals = vec![
                        format!("{:.0}%", pr.cpu),
                        fmt::bytes(pr.mem as f64),
                        pr.threads.map(|t| t.to_string()).unwrap_or("--".into()),
                        format!("{} / {}", fmt::rate(pr.rd), fmt::rate(pr.wr)),
                        fmt::dur(pr.cpu_secs),
                        fmt::dur(pr.up_secs),
                    ];
                    if show_tok {
                        vals.insert(3, String::new());
                    }
                    for (k, (_, v)) in on_screen(vals).iter().enumerate() {
                        let n = v.chars().count() as u16;
                        let col = if k == 0 {
                            cpu_col(pr.cpu / 100.0)
                        } else if stalled_io {
                            ORG
                        } else {
                            SEC
                        };
                        p.put(colx(k).saturating_sub(1 + n), y, v, col);
                    }
                    y += 1;
                }
                if idle_n > 0 && y < maxy {
                    rows_meta.push(None);
                    p.put(4, y, &format!("+{idle_n} idle (shells, helpers)"), FAINT);
                    let m = fmt::bytes(idle_mem as f64);
                    p.put(colx(1) - 1 - m.chars().count() as u16, y, &m, FAINT);
                    y += 1;
                }
                if g.cc > 0 && y < maxy {
                    rows_meta.push(None);
                    let ids: Vec<&str> = g.agents.iter().take(3).map(|a| a.session.as_str()).collect();
                    let ids = if ids.is_empty() { String::new() } else { format!(" ◆{}", ids.join(" ◆")) };
                    p.put(4, y, &fmt::trunc(&format!("  agents ×{}{ids}", g.cc_sessions.max(g.agents.len() as u32).max(1)), name_w as usize - 4), PRO);
                    let vals = [format!("{:.0}%", g.cc_cpu), fmt::bytes(g.cc_mem as f64)];
                    for (k, v) in vals.iter().enumerate() {
                        p.put(colx(k) - 1 - v.chars().count() as u16, y, v, SEC);
                    }
                    y += 1;
                }
                // AI sessions of this project: tokens today and live rate per session
                if show_tok {
                    let t_now = app.m.snap.when;
                    for st in app.tok.sessions.iter().filter(|st| st.project == g.name && (st.today > 0 || t_now - st.last_ts < 3600.0)).take(4) {
                        if y >= maxy {
                            break;
                        }
                        rows_meta.push(None);
                        let id: String = st.id.chars().take(6).collect();
                        let line = format!("  ◆{id} {} {} · {} today", st.agent, st.model, fmt::count(st.today));
                        p.put(4, y, &fmt::trunc(&line, name_w as usize - 4), PRO);
                        let (r, rc) = match super::bees::label(st, t_now) {
                            Some(l) => l,
                            None if st.rate >= 1.0 => (format!("{}/min", fmt::count(st.rate as u64)), HONEY),
                            None => ("idle".into(), FAINT),
                        };
                        if let Some(k) = col_of("AI tok · 7d") {
                            p.put(colx(k).saturating_sub(1 + r.chars().count() as u16), y, &r, rc);
                        }
                        y += 1;
                    }
                    // per-agent / per-model split of today's (else this week's) work tokens
                    if let Some(pt) = app.tok.projects.get(&g.name).filter(|pt| pt.all > 0)
                        && y < maxy
                    {
                        rows_meta.push(None);
                        let (ms, when) = if pt.models_today.is_empty() { (&pt.models_week, "7d") } else { (&pt.models_today, "today") };
                        let tot: u64 = ms.iter().map(|m| m.2).sum::<u64>().max(1);
                        let split: Vec<String> = ms
                            .iter()
                            .take(4)
                            .map(|(a, m, v)| {
                                format!(
                                    "{}{m} {:.0}%",
                                    if a == "claude" || m.starts_with(a.as_str()) { String::new() } else { format!("{a} ") },
                                    *v as f64 / tot as f64 * 100.0
                                )
                            })
                            .collect();
                        let rate = if pt.rate >= 1.0 { format!(" · {}/min", fmt::count(pt.rate as u64)) } else { String::new() };
                        let cost = if app.show_cost {
                            if pt.cost_unknown && pt.cost_today == 0.0 { " · ≈$ —".to_string() } else { format!(" · ≈${:.2}", pt.cost_today) }
                        } else {
                            String::new()
                        };
                        let line = format!("  AI {when} {}{rate}{cost} · {}", fmt::count(ms.iter().map(|m| m.2).sum()), split.join(" "));
                        p.put(4, y, &fmt::trunc(&line, w.saturating_sub(6) as usize), FAINT);
                        y += 1;
                    }
                }
            }
        }
        // OTHER strip
        let y = area.height.saturating_sub(1);
        // whole items only: the strip ends where the next one would not fit
        let mut x = p.put(1, y, "OTHER  ", FAINT);
        for o in app.m.snap.others.iter().take(3) {
            let pct = format!(" {:.0}%", o.cpu);
            if x + (o.name.chars().count() + pct.len()) as u16 > w {
                break;
            }
            x = p.put(x, y, &o.name, SEC);
            x = p.put(x, y, &pct, cpu_col(o.cpu / 100.0)) + 3;
        }
        let ncores = app.m.snap.cores.len() as f32;
        let sys = (app.m.snap.machine * ncores * 100.0 - app.m.snap.user_cpu).max(0.0);
        let ss = format!("system & other users {:.0}%", sys);
        if x + ss.chars().count() as u16 <= w {
            p.put(x, y, &ss, FAINT);
        }
    }
    // mini beds (2 rows) at the left of each project row, drawn after text
    let bw = 14i32;
    for (i, meta) in rows_meta.iter().enumerate() {
        let y = 1 + i as u16;
        if let Some(name) = meta {
            let cv = mini_bed(app, name, bw);
            let x0 = area.x + name_w.saturating_sub(bw as u16 - 1);
            let r = Rect { x: x0, y: area.y + y, width: bw as u16, height: 2.min(area.height.saturating_sub(y)) };
            cv.blit(buf, r, 0, &app.pal);
        }
    }
    app.sel = app.sel.min(rows_meta.len().saturating_sub(1));
    // only project rows are selectable: snap selection to the nearest project row
    while app.sel > 0 && rows_meta.get(app.sel).map(|m| m.is_none()).unwrap_or(false) {
        app.sel -= 1;
    }
    app.ops_rows = rows_meta;
}

pub(super) fn cpu_col(f: f32) -> Rgb {
    if f < 0.05 {
        DIM
    } else if f < 0.6 {
        TIP
    } else if f < 0.9 {
        mix(TIP, ORG, (f - 0.6) / 0.3)
    } else {
        mix(ORG, RED, ((f - 0.9) / 0.6).min(1.0))
    }
}

// ------------------------------------------------------------------ 2 · Machine
/// One group of rows in the Machine view.
#[derive(Clone, Copy, PartialEq, Debug)]
enum MB {
    Cores,
    Who,
    Ai,
    Mem,
    Status,
    Graph,
    Top,
}

#[derive(Clone, Copy, Debug)]
struct Blk {
    k: MB,
    /// rows (minimum, then grown)
    h: u16,
    /// rows it can grow to with spare height
    max: u16,
    /// higher = kept longer when the window is short
    prio: u8,
    /// order in which the blank row above it is given (lower first)
    gap_pref: u8,
    /// named in the "+N more" hint when dropped
    hint: &'static str,
}

/// Stack metric groups into `avail` rows. Calm spacing first: a blank row between groups,
/// given out boundary by boundary as the height allows; then stretchy groups grow; when even
/// the tight stack does not fit, the lowest-priority groups drop and are named in a hint.
/// Returns (block, y) pairs and the names of hidden groups.
fn stack(v: Vec<Blk>, avail: u16) -> (Vec<(Blk, u16)>, Vec<&'static str>) {
    // fillers (priority ≤ 1) only come in when they fit with calm spacing all around
    let mut keep: Vec<bool> = vec![true; v.len()];
    let need_calm = |keep: &[bool]| v.iter().zip(keep).filter(|(_, k)| **k).map(|(b, _)| b.h + 1).sum::<u16>().saturating_sub(1);
    for i in 0..v.len() {
        if v[i].prio <= 1 && need_calm(&keep) > avail {
            keep[i] = false;
        }
    }
    let fillers: Vec<bool> = v.iter().zip(&keep).map(|(b, k)| b.prio <= 1 && !k).collect();
    // tight stack: drop the lowest-priority groups until it fits (a named drop costs a hint row)
    let fits = |keep: &[bool]| {
        let min: u16 = v.iter().zip(keep).filter(|(_, k)| **k).map(|(b, _)| b.h).sum();
        let hint = v.iter().zip(keep).zip(&fillers).any(|((b, k), f)| !k && !f && !b.hint.is_empty());
        min + u16::from(hint) <= avail
    };
    while !fits(&keep) {
        let Some(i) = (0..v.len()).filter(|&i| keep[i]).min_by_key(|&i| v[i].prio) else { break };
        keep[i] = false;
    }
    // a smaller group dropped earlier may fit again now that a bigger one has gone
    let mut back: Vec<usize> = (0..v.len()).filter(|&i| !keep[i] && !fillers[i]).collect();
    back.sort_by_key(|&i| std::cmp::Reverse(v[i].prio));
    for i in back {
        keep[i] = true;
        if !fits(&keep) {
            keep[i] = false;
        }
    }
    let mut hidden: Vec<&'static str> = (0..v.len()).filter(|&i| !keep[i] && !fillers[i]).map(|i| v[i].hint).collect();
    let mut v: Vec<Blk> = v.iter().zip(&keep).filter(|(_, k)| **k).map(|(b, _)| *b).collect();
    hidden.retain(|h| !h.is_empty());
    let reserve = u16::from(!hidden.is_empty());
    let min: u16 = v.iter().map(|b| b.h).sum();
    let mut spare = avail.saturating_sub(min + reserve);
    // blank rows between groups, most important boundaries first
    let mut gap = vec![0u16; v.len()];
    let mut order: Vec<usize> = (1..v.len()).collect();
    order.sort_by_key(|&i| v[i].gap_pref);
    for i in order {
        if spare == 0 {
            break;
        }
        gap[i] = 1;
        spare -= 1;
    }
    // then the stretchy groups (graph first, then the top list) take what is left
    let mut grow: Vec<usize> = (0..v.len()).filter(|&i| v[i].max > v[i].h).collect();
    grow.sort_by_key(|&i| std::cmp::Reverse(v[i].prio));
    for i in grow {
        let g = (v[i].max - v[i].h).min(spare);
        v[i].h += g;
        spare -= g;
    }
    let mut y = 0u16;
    let mut out = vec![];
    for (i, b) in v.into_iter().enumerate() {
        y += gap[i];
        out.push((b, y));
        y += b.h;
    }
    (out, hidden)
}

/// 7 · both: the Machine view (garden, cores, memory, the CPU graph) on top and the Tokens page
/// under it, each drawn by its own view into its share of the height, with a rule between.
/// The Machine half gets 45% (at least 22 rows when there's room for both); the Tokens page
/// lays itself out for the rows it gets.
fn both(buf: &mut Buffer, area: Rect, app: &mut App, fade: f32) {
    let h = area.height;
    let top = if h >= 44 { (h * 45 / 100).max(22) } else { h / 2 };
    let m = Rect { height: top, ..area };
    let t = Rect { y: area.y + top + 1, height: h.saturating_sub(top + 1), ..area };
    machine(buf, m, app, fade);
    let mut p = Pen { buf, area, pal: &app.pal, fade };
    let rule = mix(BG, hex(0x7a5c3c), 0.45);
    for x in 0..area.width {
        p.cell(x, top, "─", rule, BG);
    }
    if t.height > 0 {
        super::tokens_view::draw_view(buf, t, app, fade);
    }
}

fn machine(buf: &mut Buffer, area: Rect, app: &mut App, fade: f32) {
    let rows = app.garden_rows_for(area.height, 12);
    garden_strip(buf, area, app, rows);
    garden_labels(buf, area, rows, app);
    garden_rule(buf, area, rows + 1, app);
    // one blank row under the garden rule when there is height to spare
    let top_pad = u16::from(area.height.saturating_sub(rows + 2) >= 16);
    let a = Rect { x: area.x, y: area.y + rows + 2 + top_pad, width: area.width, height: area.height.saturating_sub(rows + 2 + top_pad) };
    let w = a.width;
    // wide landscape: two columns (bars, memory and the top list | status and the cpu graph)
    let two = !app.portrait() && w >= 140;
    let (lw, rx) = if two { (w * 11 / 20, w * 11 / 20 + 2) } else { (w, 0) };
    let rw = w.saturating_sub(rx);
    let narrow = lw < 84;
    let blk = |k: MB, h: u16, max: u16, prio: u8, gap_pref: u8, hint: &'static str| Blk { k, h, max, prio, gap_pref, hint };
    // one kind of core takes one row where its meters and the headroom fit on it
    let s = &app.m.snap;
    let one_kind = s.n_e == 0 && core_meters(s.cores.len(), 0, lw.saturating_sub(10), 24, 1) == (2, 1);
    let cores_h = if narrow && !one_kind { 2 } else { 1 };
    let status_h = |cw: u16| if cw < 76 { 2 } else { 1 };
    let cores = blk(MB::Cores, cores_h, 0, 9, 5, "cores");
    let who = blk(MB::Who, 2, 0, 8, 4, "who");
    let ai = blk(MB::Ai, 1, 0, 4, 6, "ai");
    let mem = blk(MB::Mem, 2, 0, 7, 2, "memory");
    // portrait: a shorter graph, so the rows go to the process list below it
    let graph = blk(MB::Graph, 3, if app.portrait() { 8 } else { 11 }, 5, 1, "cpu 10m");
    // a fixed budget (header + 12 rows; fewer processes leave blank rows), so neither this list
    // nor the graph sized against it changes height when processes cross the cutoff
    // single column with height to spare (portrait): at least five processes show
    let top_min = if !two && a.height >= 28 { 6 } else { 4 };
    let top = blk(MB::Top, top_min, 13, 1, 3, "");
    app.ai_row |= app.tok.any();
    let has_ai = app.ai_row;
    let mut left = vec![cores, who];
    if has_ai {
        left.push(ai);
    }
    left.push(mem);
    let cols: Vec<(u16, u16, Vec<Blk>)> = if two {
        left.push(top);
        let status = blk(MB::Status, status_h(rw), 0, 6, 0, "pressure/gpu");
        // the graph grows to end level with the left column (no lopsided empty corner)
        let (placed, _) = stack(left.clone(), a.height);
        let left_end = placed.last().map(|(b, y)| y + b.h).unwrap_or(0);
        let graph = Blk { max: left_end.saturating_sub(status.h + 1).clamp(graph.max, 24), ..graph };
        vec![(0, lw, left), (rx, rw, vec![status, graph])]
    } else {
        let status = blk(MB::Status, status_h(w), 0, 6, 0, "pressure/gpu");
        left.extend([status, graph, top]);
        vec![(0, w, left)]
    };
    let mut p = Pen { buf, area: a, pal: &app.pal, fade };
    for (x0, cw, blocks) in cols {
        let (placed, hidden) = stack(blocks, a.height);
        for (b, y) in &placed {
            machine_block(&mut p, app, b.k, x0, *y, cw, b.h);
        }
        if !hidden.is_empty() {
            let s = format!("+{} more · {}", hidden.len(), hidden.join(" · "));
            p.put(x0 + 1, a.height - 1, &fmt::trunc(&s, cw.saturating_sub(2) as usize), FAINT);
        }
    }
}

/// The value to draw for `key`: it glides toward each new reading between data ticks.
fn gv(app: &App, key: &str, v: f32) -> f32 {
    app.vals.borrow_mut().get(key, v)
}

/// A bar `w` cells wide, filled left to right by `segs` (value, colour) out of `total`, to an eighth
/// of a cell: the cell where one segment ends shows it and the next one side by side. The empty
/// track after the last segment is drawn in `track`.
pub(super) fn stacked(p: &mut Pen, x: u16, y: u16, w: u16, segs: &[(f32, Rgb)], total: f32, track: Rgb) {
    let total = total.max(1e-6);
    let w8 = w as f32 * 8.0;
    let mut acc = 0.0f32;
    let ends: Vec<(u32, Rgb)> = segs
        .iter()
        .map(|(v, c)| {
            acc += v.max(0.0);
            ((acc / total * w8).round().clamp(0.0, w8) as u32, *c)
        })
        .collect();
    let col_at = |e: u32| ends.iter().find(|(end, _)| e < *end).map(|(_, c)| *c);
    for k in 0..w {
        let a = k as u32 * 8;
        match (col_at(a), col_at(a + 7)) {
            (None, _) => p.cell(x + k, y, "░", track, BG),
            (Some(l), Some(r)) if l == r => p.cell(x + k, y, "█", l, BG),
            (Some(l), r) => {
                let e = ends.iter().map(|(e, _)| *e).find(|e| *e > a).unwrap_or(a + 8) - a;
                p.cell(x + k, y, EIGHTHS[(e as usize).clamp(1, 7)], l, r.unwrap_or(BG));
            }
        }
    }
}

/// How the core meters fit in `w` cells after their label, with `head` more for the headroom, on
/// one row or two: how far apart they stand, and how many cores share one. Every core is in a
/// meter: they close up first, then share.
fn core_meters(fast: usize, slow: usize, w: u16, head: u16, h: u16) -> (u16, usize) {
    let fits = |step: usize, share: usize| {
        let (f, s) = (fast.div_ceil(share) * step, slow.div_ceil(share) * step);
        if h >= 2 {
            f <= w as usize && s + if slow > 0 { head as usize } else { 0 } <= w as usize
        } else {
            f + s + if slow > 0 { 12 } else { 0 } + head as usize <= w as usize
        }
    };
    if fits(2, 1) {
        return (2, 1);
    }
    (1, (1..=fast + slow).find(|&n| fits(1, n)).unwrap_or(fast.max(slow).max(1)))
}

/// Draw one Machine group at row `y` of the panel, in the column starting at `x0`, `cw` wide.
fn machine_block(p: &mut Pen, app: &App, k: MB, x0: u16, y: u16, cw: u16, h: u16) {
    let s = &app.m.snap;
    let lab = x0 + 10;
    let xr = x0 + cw; // column's right edge (exclusive)
    let ncores = s.cores.len().max(1);
    let bw = cw.saturating_sub(12);
    match k {
        MB::Cores => {
            // the slow kind comes first in the readings; a machine with one kind has none
            let (slow, fast) = s.cores.split_at(s.n_e.min(s.cores.len()));
            let pinned = !fast.is_empty() && fast.iter().all(|&c| c > 0.95);
            // pinned: the label glows and dims (brightness only, the same at any data rate)
            let lcol = if pinned { mix(FAINT, ORG, breath(app, 1.6)) } else { FAINT };
            let (f, l) = s.kinds.letters();
            let two = !slow.is_empty();
            p.put(x0 + 1, y, &if two { format!("{f}-CORES") } else { "CORES".into() }, lcol);
            let hs = format!("{:.1} cores", (1.0 - s.machine) * ncores as f32);
            let head = 3 + 9 + hs.len() as u16;
            let (step, share) = core_meters(fast.len(), slow.len(), xr.saturating_sub(lab), head, h);
            let bars = |p: &mut Pen, mut x: u16, y: u16, v: &[f32]| {
                for c in v.chunks(share) {
                    let c = c.iter().sum::<f32>() / c.len() as f32;
                    p.cell(x, y, SPARK[(c.clamp(0.0, 1.0) * 7.0).round() as usize], heat_col(c), BG);
                    x += step;
                }
                x
            };
            let end = bars(p, lab, y, fast);
            let ey = if h >= 2 { y + 1 } else { y };
            let mut x = if h >= 2 { lab } else { end };
            if two {
                let lx = if h >= 2 { x0 + 1 } else { end + 4 - step };
                x = p.put(lx, ey, &format!("{l}-CORES "), FAINT);
                x = bars(p, if h >= 2 { lab } else { x }, ey, slow);
            }
            // two rows: start past the longer (fast cores') bar row where there is room, so it
            // clears both; with nothing before it on its row, it starts at the bars' left
            if h >= 2 {
                x = if !two {
                    lab - 3
                } else if x.max(end) + head <= xr {
                    x.max(end)
                } else {
                    x
                };
            }
            if x + head <= xr {
                let headroom = (1.0 - s.machine) * ncores as f32;
                let mut x2 = p.put(x + 3, ey, "headroom ", FAINT);
                x2 = p.put(x2, ey, &hs, if headroom < 1.0 { ORG } else { TIP });
                let note = format!(" · {share} cores a bar");
                if share > 1 && x2 + note.chars().count() as u16 <= xr {
                    p.put(x2, ey, &note, FAINT);
                }
            }
        }
        MB::Who => {
            let total = ncores as f32 * 100.0;
            let mut segs: Vec<(String, f32, Rgb)> = vec![];
            let pcols = [PRO, VIOLET, hex(0x534AB7), hex(0xCECBF6)];
            for (k, g) in s.projects.iter().filter(|g| g.cpu > 1.0).take(4).enumerate() {
                segs.push((short(&g.name), g.cpu, pcols[k % 4]));
            }
            let ocols = [WATER2, WATER, hex(0x185FA5)];
            for (k, o) in s.others.iter().filter(|o| o.cpu > 1.0).take(3).enumerate() {
                segs.push((short(&o.name), o.cpu, ocols[k]));
            }
            // the bright orange marks the biggest cpu user (the part that matters most)
            if let Some(top) = segs.iter_mut().max_by(|a, b| a.1.total_cmp(&b.1)) {
                top.2 = ORG;
            }
            let shown: f32 = segs.iter().map(|x| x.1).sum();
            let restu = (s.user_cpu - shown).max(0.0);
            let sys = (s.machine * total - s.user_cpu).max(0.0);
            segs.push(("other".into(), restu, hex(0xB4B2A9)));
            segs.push(("sys".into(), sys, DIM));
            // every segment glides to its new share between ticks
            for (name, v, _) in segs.iter_mut() {
                *v = gv(app, &format!("who·{name}"), *v);
            }
            p.put(x0 + 1, y, "WHO", FAINT);
            let bar: Vec<(f32, Rgb)> = segs.iter().map(|(_, v, c)| (*v, *c)).collect();
            stacked(p, lab, y, bw, &bar, total, hex(0x3a3a36));
            let mut legend = lab;
            for (name, v, col) in &segs {
                let l = format!("{} {:.0}%  ", name, v / total * 100.0);
                if *v / total > 0.02 && legend + l.trim_end().chars().count() as u16 <= xr {
                    legend = p.put(legend, y + 1, &l, *col);
                }
            }
            let idle = format!("idle {:.0}%", (1.0 - gv(app, "who·idle", s.machine)) * 100.0);
            if legend + idle.len() as u16 <= xr {
                p.put(legend, y + 1, &idle, FAINT);
            }
        }
        MB::Ai => {
            // AI line: today's work tokens, the week, and the per-agent / per-model split
            let t = &app.tok.total;
            p.put(x0 + 1, y, "AI", if t.live { HONEY } else { FAINT });
            let mut x = lab;
            if app.tok.scanning && t.all == 0 {
                let msg = format!("reading agent logs… {} of {} files left", app.tok.pending, app.tok.files);
                p.put(x, y, &fmt::trunc(&msg, xr.saturating_sub(x) as usize), FAINT);
            } else {
                let v = if app.show_cost && t.cost_today > 0.0 {
                    format!("≈${:.2} today", t.cost_today)
                } else {
                    format!("{} today", fmt::count(t.today.work()))
                };
                x = p.put(x, y, &v, TX);
                // v2: agent sessions that need you (amber) or finished their turn (mint)
                let now = app.m.snap.when;
                let nw = super::bees::waiting(&app.tok.sessions).count();
                let ny = app.tok.sessions.iter().filter(|s| s.state == crate::tokens::AgentState::YourTurn).count();
                for (n, what, col) in [(nw, "waiting", super::bees::AMBER), (ny, "your turn", super::bees::MINT)] {
                    if n == 0 {
                        continue;
                    }
                    let item = if n == 1 && what == "waiting" {
                        super::bees::waiting(&app.tok.sessions).next().and_then(|s| super::bees::label(s, now)).map(|l| l.0).unwrap_or_default()
                    } else if n == 1 {
                        what.to_string()
                    } else {
                        format!("{n} {what}")
                    };
                    if x + 3 + item.chars().count() as u16 <= xr {
                        x = p.put(x, y, " · ", FAINT);
                        x = p.put(x, y, &item, col);
                    }
                }
                let wk: Vec<f32> = t.week.iter().map(|v| *v as f32).collect();
                let hi = wk.iter().cloned().fold(1.0, f32::max);
                if x + 6 + wk.len() as u16 <= xr {
                    x = p.put(x, y, " · 7d ", FAINT);
                    x = p.put(x, y, &spark(&wk, hi), HONEY);
                }
                let ms = if t.models_today.is_empty() { &t.models_week } else { &t.models_today };
                let tot: u64 = ms.iter().map(|m| m.2).sum::<u64>().max(1);
                let multi = app.tok.agents.len() > 1;
                let mut first = true;
                for (a, m, v) in ms.iter().take(5) {
                    let item = if multi && a != "claude" && !m.starts_with(a.as_str()) {
                        format!("{a}·{m} {:.0}%", *v as f64 / tot as f64 * 100.0)
                    } else {
                        format!("{m} {:.0}%", *v as f64 / tot as f64 * 100.0)
                    };
                    let sep = if first { " · " } else { "  " };
                    if x + (sep.len() + item.chars().count()) as u16 > xr {
                        break;
                    }
                    x = p.put(x, y, sep, FAINT);
                    x = p.put(x, y, &item, SEC);
                    first = false;
                }
                let r = format!("  {}/min", fmt::count(t.rate as u64));
                if t.rate >= 1.0 && x + r.chars().count() as u16 <= xr {
                    p.put(x, y, &r, HONEY);
                }
            }
        }
        MB::Mem => {
            let m = &s.mem;
            let tot = m.total.max(1) as f32;
            let msegs = [("apps", m.app, ORG), ("wired", m.wired, WATER2), ("compressed", m.compressed, PRO), ("cached", m.cached, hex(0x444441))];
            let used = m.app + m.wired + m.compressed;
            let mem_lab_col = if m.pressure >= 1 { mix(FAINT, ORG, breath(app, 1.6)) } else { FAINT };
            p.put(x0 + 1, y, "MEMORY", mem_lab_col);
            let bwm = bw.saturating_sub(12);
            let bar: Vec<(f32, Rgb)> = msegs.iter().map(|(name, v, col)| (gv(app, &format!("mem·{name}"), *v as f32), *col)).collect();
            stacked(p, lab, y, bwm, &bar, tot, hex(0x3a3a36));
            let x = lab + bwm;
            let mut lx = lab;
            for (name, v, col) in msegs {
                let item = format!("{} {}  ", name, gib(v));
                if lx + item.trim_end().chars().count() as u16 <= xr {
                    lx = p.put(lx, y + 1, &item, col);
                } else {
                    lx = xr;
                }
            }
            p.put(x + 2, y, &format!("{} / {}", gib(used), gib(m.total)), TX);
            let fr = format!("free {}", gib(m.free));
            if lx + fr.chars().count() as u16 <= xr {
                p.put(lx, y + 1, &fr, FAINT);
            }
        }
        MB::Status => {
            let m = &s.mem;
            // every field is padded to its widest value, so nothing to its right ever shifts
            let pr_name = format!("{:<8}", ["ok", "warn", "critical"][m.pressure.min(2) as usize]);
            let x = p.put(x0 + 1, y, "PRESSURE ", FAINT);
            let x = p.put(x, y, &pr_name, [TIP, ORG, RED][m.pressure.min(2) as usize]);
            // 12 marks over the last ~24 s whatever the tick: each mark is the worst reading in its slot
            let per = ((2.0 / app.m.hist_step()).round() as usize).max(1);
            let recent: Vec<f32> = app.m.pressure_hist.v.iter().rev().take(12 * per).rev().cloned().collect();
            let ph: Vec<f32> = recent.rchunks(per).rev().map(|c| c.iter().cloned().fold(0.0, f32::max)).collect();
            // always 12 marks wide (a filling history starts blank on the left)
            let sp = spark(&ph.iter().map(|v| v + 0.3).collect::<Vec<_>>(), 2.3);
            let x = p.put(x + 1, y, &format!("{sp:>12}"), DIM);
            let x = p.put(x + 3, y, "SWAP ", FAINT);
            let x = p.put(x, y, &format!("{:<6}", gib(m.swap_used)), if m.swap_used > 1 << 30 { ORG } else { TX });
            let th = &format!("{:<8}", crate::model::thermal_name(s.thermal));
            let th_col = if s.thermal >= 2 {
                RED
            } else if s.thermal == 1 {
                ORG
            } else {
                TIP
            };
            // very narrow: THERMAL moves down to the GPU row
            let th_down = h >= 2 && x + 3 + 8 + th.len() as u16 > xr;
            let x = if th_down {
                x
            } else {
                let x = p.put(x + 3, y, "THERMAL ", FAINT);
                p.put(x, y, th, th_col)
            };
            let (gx, gy) = if h >= 2 { (x0 + 1, y + 1) } else { (x + 3, y) };
            let gx = if th_down {
                let x = p.put(gx, gy, "THERMAL ", FAINT);
                p.put(x, gy, th, th_col) + 3
            } else {
                gx
            };
            let x = p.put(gx, gy, "GPU", FAINT);
            let x = if h >= 2 && !th_down { lab } else { x + 1 };
            let g = gv(app, "gpu", s.gpu.unwrap_or(0.0));
            let gw = 16u16.min(xr.saturating_sub(x + 6));
            stacked(p, x, gy, gw, &[(g, TIP)], 100.0, hex(0x3a3a36));
            p.put(x + gw + 1, gy, &s.gpu.map(|_| format!("{g:.0}%")).unwrap_or("n/a".into()), TX);
        }
        MB::Graph => {
            // CPU history braille graph (and the live strip); tall panels give it more rows (up
            // to 10), then the load line
            // the graph starts after the label (past the other rows' labels when it's longer);
            // the label's widest form is reserved, so the span it names matches the graph
            let g0 = lab.max(x0 + 2 + CPU_LABEL_W);
            let gw = cw.saturating_sub(12 + (g0 - lab)) as usize;
            p.put(x0 + 1, y, &cpu_label(app, gw), FAINT);
            let gh = h.saturating_sub(1).max(1);
            let top = cpu_graph(p, g0, y, gw, gh as usize, app, true);
            if gh >= 3 {
                // the scale, right-aligned against the graph
                p.right(g0, y + 1, &format!("{:.0}% ", top * 100.0), FAINT);
                p.right(g0, y + gh - 1, "0% ", FAINT);
            }
            let ly = y + gh;
            let load = format!("load avg {:.1} · {} procs · uptime {}", s.load, s.nprocs, fmt::dur(s.uptime));
            p.put(x0 + 1, ly, &fmt::trunc(&load, cw.saturating_sub(2) as usize), FAINT);
        }
        MB::Top => {
            // the biggest cpu users, with their memory
            let mut top: Vec<(String, f32, u64, Rgb)> = s.projects.iter().map(|g| (g.name.clone(), g.cpu, g.mem, PRO)).collect();
            top.extend(s.others.iter().map(|o| (o.name.clone(), o.cpu, o.mem, WATER2)));
            top.sort_by(|a, b| b.1.total_cmp(&a.1));
            top.retain(|t| t.1 >= 0.5);
            p.put(x0 + 1, y, "TOP", FAINT);
            p.put(lab, y, "cpu", FAINT);
            p.right(xr.saturating_sub(1), y, "memory", FAINT);
            let maxc = top.first().map(|t| t.1).unwrap_or(1.0).max(1.0);
            let name_w = 16u16;
            let bar_w = cw.saturating_sub(10 + name_w + 16);
            for (i, (name, cpu, mem, col)) in top.iter().take(h.saturating_sub(1) as usize).enumerate() {
                let y = y + 1 + i as u16;
                p.put(x0 + 1, y, &fmt::trunc(name, (10 + name_w - 8) as usize), *col);
                let bx = lab + name_w;
                let cpu = &gv(app, &format!("top·{name}"), *cpu);
                let f = (cpu / maxc * bar_w as f32).round() as u16;
                for k in 0..bar_w {
                    p.cell(bx + k, y, if k < f.max(1) { "▆" } else { " " }, if k < f.max(1) { heat_col(cpu / 100.0) } else { TX }, BG);
                }
                p.right(bx, y, &format!("{:.0}% ", cpu), TX);
                p.right(xr.saturating_sub(1), y, &gib(*mem), DIM);
            }
        }
    }
}

/// A braille area graph's dot columns from `v` (0..1, oldest first) over a window of `span`
/// samples: the whole window spans the width, so a history still filling up starts partway in.
/// Each dot column shows the peak of the samples it covers (`cpu_graph` scales and draws them:
/// `auto` scales to the smallest of 25/50/100% that holds the peak, so a quiet machine still
/// has shape; a faint baseline marks the floor). `now`: the reading this tick, drawn as the newest dot column (history keeps one sample a
/// second over its window, so without it the graph would move once every few seconds while the
/// numbers beside it follow every tick).
fn braille_cols(v: &[f32], span: usize, cols: usize, now: Option<f32>) -> Vec<Option<f32>> {
    let span = span.max(v.len()).max(1);
    let first = span - v.len(); // the window position of the oldest sample
    let mut samples: Vec<Option<f32>> = (0..cols)
        .map(|k| {
            let a = k * span / cols;
            let b = ((k + 1) * span / cols).max(a + 1);
            (a.max(first)..b).map(|i| v[i - first].clamp(0.0, 1.0)).reduce(f32::max)
        })
        .collect();
    if let (Some(n), Some(last)) = (now, samples.last_mut()) {
        *last = Some(n.clamp(0.0, 1.0));
    }
    samples
}

/// "CPU 10m┊6s": the history's span (`history_mins`), then the fast part's: its dot columns times
/// the data interval (one reading a column), so it follows `--hz` and the graph's width.
fn cpu_label(app: &App, graph_w: usize) -> String {
    let cols = fast_split(graph_w).1 * 2;
    if cols == 0 {
        return format!("CPU {}m", app.m.cfg.history_mins);
    }
    format!("CPU {}m┊{}", app.m.cfg.history_mins, span_label(cols as f64 * app.data_tick()))
}

/// The label's widest form ("CPU 10m┊99s"): layouts reserve this much so the graph's width (and
/// with it the span the label names) doesn't depend on the label.
const CPU_LABEL_W: u16 = 11;

/// A short span: "4s", "13s", "99s", then whole minutes ("2m"), then hours ("2h").
fn span_label(secs: f64) -> String {
    if secs < 99.5 {
        format!("{:.0}s", secs.max(1.0))
    } else if secs < 59.5 * 60.0 {
        format!("{:.0}m", secs / 60.0)
    } else {
        format!("{:.0}h", secs / 3600.0)
    }
}

/// Readings kept for the fast part (more than the widest graph's dot columns).
pub const FAST_KEEP: usize = 1024;

/// The graph's split: (history cells, fast cells). Narrow graphs keep only the history; otherwise
/// the fast part takes two thirds, after a one-cell divider.
fn fast_split(w: usize) -> (usize, usize) {
    if w >= 24 { (w / 3, w - w / 3 - 1) } else { (w, 0) }
}

/// The fast part's dot columns, oldest on the left: one reading a column, the newest at the right
/// edge, so each reading slides the picture exactly one column (as smooth as the data rate).
/// Columns older than the first reading are empty.
fn fast_cols(live: &std::collections::VecDeque<(f64, f32)>, cols: usize) -> Vec<Option<f32>> {
    let have = live.len().min(cols);
    let mut out = vec![None; cols - have];
    out.extend(live.iter().skip(live.len() - have).map(|(_, v)| Some(v.clamp(0.0, 1.0))));
    out
}

/// The CPU graph: the long history (`history_mins`, a column every few seconds, its newest
/// column live) on the left third, and the latest readings on the right two thirds, one dot
/// column each, sliding a column a reading, on one scale, after a dotted divider. Returns the ceiling used (0..1).
fn cpu_graph(p: &mut Pen, x0: u16, y0: u16, w: usize, h: usize, app: &App, auto: bool) -> f32 {
    let hist: Vec<f32> = app.m.cpu_hist.v.iter().cloned().collect();
    let now = Some(app.m.snap.machine);
    let (mw, fw) = fast_split(w);
    let main = braille_cols(&hist, app.m.cpu_hist.cap(), mw * 2, now);
    let fast = if fw > 0 { fast_cols(&app.live_cpu, fw * 2) } else { vec![] };
    let peak = main.iter().chain(fast.iter()).flatten().fold(0f32, |m, x| m.max(*x));
    let vmax = if auto { [0.25, 0.5, 1.0].into_iter().find(|c| peak <= *c).unwrap_or(1.0) } else { 1.0 };
    braille_draw(p, x0, y0, mw, h, &main, vmax, app.heat);
    if fw > 0 {
        // the dotted divider: minutes on its left, the last seconds on its right
        for cy in 0..h {
            p.cell(x0 + mw as u16, y0 + cy as u16, "┊", mix(BG, FAINT, 0.6), BG);
        }
        braille_draw(p, x0 + mw as u16 + 1, y0, fw, h, &fast, vmax, app.heat);
    }
    vmax
}

/// Draw dot columns (two per cell) as braille, `vmax` at the top.
#[allow(clippy::too_many_arguments)]
fn braille_draw(p: &mut Pen, x0: u16, y0: u16, w: usize, h: usize, samples: &[Option<f32>], vmax: f32, heat: f32) {
    if w == 0 || h == 0 || samples.len() < w * 2 {
        return;
    }
    let dots = h * 4;
    let col = if heat > 2.5 {
        RED
    } else if heat > 1.5 {
        ORG
    } else {
        TIP
    };
    let floor = mix(BG, FAINT, 0.45);
    for cx in 0..w {
        for cy in 0..h {
            let mut bits = 0u32;
            for sub in 0..2 {
                let Some(val) = samples[cx * 2 + sub] else { continue };
                let lvl = ((val / vmax * dots as f32).round() as usize).min(dots);
                for d in 0..4 {
                    let row_from_bottom = (h - 1 - cy) * 4 + (3 - d);
                    if row_from_bottom < lvl {
                        bits |= match (sub, d) {
                            (0, 0) => 0x01,
                            (0, 1) => 0x02,
                            (0, 2) => 0x04,
                            (0, 3) => 0x40,
                            (1, 0) => 0x08,
                            (1, 1) => 0x10,
                            (1, 2) => 0x20,
                            _ => 0x80,
                        };
                    }
                }
            }
            let (bits, fg) = if bits == 0 && cy == h - 1 { (0xC0, floor) } else { (bits, col) };
            let ch = char::from_u32(0x2800 + bits).unwrap_or(' ');
            let mut tmp = [0u8; 4];
            p.cell(x0 + cx as u16, y0 + cy as u16, ch.encode_utf8(&mut tmp), fg, BG);
        }
    }
}

fn heat_col(c: f32) -> Rgb {
    if c < 0.5 {
        mix(hex(0x3B6D11), TIP, c * 2.0)
    } else if c < 0.85 {
        mix(TIP, ORG, (c - 0.5) / 0.35)
    } else {
        mix(ORG, RED, (c - 0.85) / 0.15)
    }
}

fn gib(b: u64) -> String {
    let g = b as f64 / (1u64 << 30) as f64;
    if g >= 10.0 {
        format!("{g:.0}G")
    } else if g >= 1.0 {
        format!("{g:.1}G")
    } else {
        format!("{:.0}M", b as f64 / (1u64 << 20) as f64)
    }
}

fn short(s: &str) -> String {
    fmt::trunc(s, 14)
}

// ------------------------------------------------------------------ 4 · Timeline
fn timeline(buf: &mut Buffer, area: Rect, app: &mut App, fade: f32) {
    let w = area.width;
    let lab = 18u16;
    let cols = w.saturating_sub(lab + 2) as usize;
    let tl = &app.m.timeline;
    let n = tl.len();
    // one column per minute when it fits, otherwise several minutes per column
    let per = n.div_ceil(cols.max(1)).max(1);
    let ncol = n.div_ceil(per);
    let now = app.m.snap.when;
    let start_min = (now / 60.0).floor() as i64 - (n as i64 - 1);
    let mut p = Pen { buf, area, pal: &app.pal, fade };
    p.put(1, 0, &format!("last {}", fmt::dur(n as f64 * 60.0)), FAINT);
    // time ticks
    let x_of = |i: usize| lab + (cols - ncol) as u16 + (i / per) as u16;
    let mut last_tick_x = 0u16;
    for i in 0..n {
        let m = start_min + i as i64;
        let every = if n > 360 {
            180
        } else if n > 120 {
            60
        } else if n > 30 {
            15
        } else {
            5
        };
        if m.rem_euclid(every) == 0 {
            let x = x_of(i);
            if x >= last_tick_x + 7 && x + 6 < lab + cols as u16 - 1 {
                p.put(x, 0, &fmt::clock(m as f64 * 60.0), FAINT);
                p.put(x, 1, "│", hex(0x3a3a36));
                last_tick_x = x;
            }
        }
    }
    p.put(lab + cols as u16 - 1, 0, "now", FAINT);
    p.put(lab + cols as u16 - 1, 1, "▼", FAINT);
    // lanes
    let mut lanes: Vec<(String, bool)> = vec![];
    for (name, _) in &tl.lanes {
        lanes.push((name.clone(), name.starts_with('\u{1}')));
    }
    for g in &app.m.snap.projects {
        if !g.scratch && !lanes.iter().any(|(n, _)| *n == g.name) && g.cpu > 0.5 {
            lanes.push((g.name.clone(), false));
        }
    }
    lanes.sort_by_key(|(n, other)| (*other, n.to_lowercase()));
    let max_lanes = area.height.saturating_sub(9) as usize;
    let mut y = 2u16;
    let glyph = |cpu: f32| {
        if cpu < 0.5 {
            " "
        } else if cpu < 25.0 {
            "░"
        } else if cpu < 100.0 {
            "▒"
        } else if cpu < 400.0 {
            "▓"
        } else {
            "█"
        }
    };
    for (name, other) in lanes.iter().take(max_lanes) {
        let disp = if *other { format!("{} (other)", &name[1..]) } else { name.clone() };
        p.put(1, y, &fmt::trunc(&disp, lab as usize - 2), if *other { SEC } else { PRO });
        let v = tl.lane(name);
        for c in 0..ncol {
            let lo = c * per;
            let hi = ((c + 1) * per).min(v.len());
            if lo >= hi {
                continue;
            }
            let mx = v[lo..hi].iter().cloned().max().unwrap_or(0) as f32 / 255.0 * 1200.0;
            let col = if *other { WATER2 } else { PRO };
            p.cell(lab + (cols - ncol) as u16 + c as u16, y, glyph(mx), col, BG);
        }
        // event markers on this lane
        for e in app.m.events.iter().filter(|e| e.project == *name && e.kind != EvKind::Info) {
            let i = ((e.t / 60.0).floor() as i64 - start_min).clamp(0, n as i64 - 1) as usize;
            let col = match e.kind {
                EvKind::Finished => TIP,
                EvKind::Exited => RED,
                _ => ORG,
            };
            p.cell(x_of(i), y, e.kind.glyph(), col, BG);
        }
        y += 1;
    }
    // memory pressure lane
    p.put(1, y, "MEM PRESSURE", FAINT);
    let pv: Vec<u8> = tl.pressure.iter().cloned().chain(std::iter::once((app.m.snap.mem.pressure as f32 / 2.0 * 127.0) as u8)).collect();
    for c in 0..ncol {
        let lo = c * per;
        let hi = ((c + 1) * per).min(pv.len());
        if lo >= hi {
            continue;
        }
        let mx = *pv[lo..hi].iter().max().unwrap_or(&0) as f32 / 127.0;
        let (g, col) = if mx < 0.25 {
            ("▁", TIP)
        } else if mx < 0.75 {
            ("▃", ORG)
        } else {
            ("▅", RED)
        };
        p.cell(lab + (cols - ncol) as u16 + c as u16, y, g, col, BG);
    }
    y += 1;
    // cursor
    if let Some(cur) = app.tl_cursor {
        let cur = cur.min(n.saturating_sub(1));
        let x = x_of(cur);
        p.cell(x, 1, "▼", BODY, BG);
        let tmin = start_min + cur as i64;
        p.put(1, y, &format!("cursor {}", fmt::clock(tmin as f64 * 60.0)), BODY);
        if app.tl_detail {
            let mut s = vec![];
            for (name, other) in &lanes {
                let v = tl.lane(name);
                if let Some(&b) = v.get(cur) {
                    let cpu = b as f32 / 255.0 * 1200.0;
                    if cpu >= 1.0 {
                        s.push(format!("{} {:.0}%", if *other { &name[1..] } else { name }, cpu));
                    }
                }
            }
            p.put(18, y, &fmt::trunc(&s.join(" · "), w as usize - 20), TX);
        }
        y += 1;
    }
    // event log
    y += 1;
    let evs: Vec<_> = app.m.events.iter().rev().take(area.height.saturating_sub(y) as usize).collect();
    if evs.is_empty() {
        p.put(1, y, &fmt::trunc("no events yet · history covers the time rootop has been open", w.saturating_sub(2) as usize), FAINT);
    }
    for e in evs {
        if y >= area.height {
            break;
        }
        let col = match e.kind {
            EvKind::Finished => TIP,
            EvKind::Exited => RED,
            EvKind::Warn => ORG,
            EvKind::Info => DIM,
        };
        let x = p.put(1, y, e.kind.glyph(), col);
        let x = p.put(x + 1, y, &fmt::clock(e.t), DIM);
        let proj = if e.project.is_empty() { String::new() } else { format!("{} · ", e.project) };
        let x = p.put(x + 1, y, &proj, FAINT);
        p.put(x, y, &e.text, TX);
        y += 1;
    }
}

// ------------------------------------------------------------------ 5 · Disk
fn disk(buf: &mut Buffer, area: Rect, app: &mut App, fade: f32) {
    crate::disk::draw_view(buf, area, app, fade);
}

impl App {
    /// Garden height in rows: compact by default (a share of the window), `g` expands it;
    /// it always leaves `need` rows for the panel below when it can.
    pub fn garden_rows_for(&self, avail: u16, need: u16) -> u16 {
        let h = avail as f32;
        // portrait panels have height to spare: the garden takes a larger share there
        let tall = self.portrait();
        // wider windows get a taller garden too (never a flatter one)
        let cols = self.term.0.max(1) as f32;
        let (lo, target) = match (self.graphics(), tall, self.garden_big) {
            // landscape is a strip, a little taller on big windows (a taller image costs CPU
            // in proportion to its area: 11 vs 10 rows at 120×40 is +0.2% of a core)
            (true, false, false) => (8.0, (h * 0.28 + cols * 0.04).clamp(8.0, 24.0)),
            (true, false, true) => (8.0, (h * 0.5).clamp(12.0, 18.0)),
            (true, true, false) => (10.0, (h * 0.33).clamp(10.0, 22.0)),
            (true, true, true) => (10.0, (h * 0.55).clamp(14.0, 26.0)),
            // half blocks in a short window give a row back to the panel below; 13 rows (18-px sky)
            // is the smallest the garden is drawn for (crown, trunk and sprout leaves all fit)
            (false, false, false) => (if h < 26.0 { 13.0 } else { 14.0 }, (h * 0.28 + cols * 0.04).clamp(14.0, 24.0)),
            (false, false, true) => (12.0, (h * 0.55).clamp(16.0, 30.0)),
            (false, true, false) => (14.0, (h * 0.35).clamp(14.0, 24.0)),
            (false, true, true) => (14.0, (h * 0.6).clamp(18.0, 30.0)),
        };
        let room = avail.saturating_sub(need) as f32;
        (target.min(room).max(lo).min(h - 4.0).max(1.0)) as u16
    }

    pub fn active_runs_label(&self, name: &str) -> String {
        match self.m.runs_for(name) {
            Some(pr) if !pr.runs.is_empty() => {
                let live = pr.runs.iter().filter(|r| r.status == Status::Running).count();
                format!("{} run{} · {} live", pr.runs.len(), if pr.runs.len() == 1 { "" } else { "s" }, live)
            }
            _ => String::new(),
        }
    }
    /// For pid-named progress files (.rootop/<pid>.json) we know the run label exactly.
    pub fn run_label_for_pid(&self, project: &str, pid: i32) -> Option<String> {
        self.m.runs_for(project)?.runs.iter().find(|r| r.pid == Some(pid)).map(|r| r.label.clone())
    }
}

pub fn garden_st(s: Status) -> St {
    match s {
        Status::Running => St::Run,
        Status::Stalled => St::Stall,
        Status::Done => St::Done,
        Status::Wilted => St::Dead,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn b(k: MB, h: u16, max: u16, prio: u8, gap_pref: u8, hint: &'static str) -> Blk {
        Blk { k, h, max, prio, gap_pref, hint }
    }
    fn machine_blocks() -> Vec<Blk> {
        vec![
            b(MB::Cores, 1, 0, 9, 5, "cores"),
            b(MB::Who, 2, 0, 8, 4, "who"),
            b(MB::Ai, 1, 0, 4, 6, "ai"),
            b(MB::Mem, 2, 0, 7, 2, "memory"),
            b(MB::Status, 1, 0, 6, 0, "pressure/gpu"),
            b(MB::Graph, 3, 11, 5, 1, "cpu 10m"),
            b(MB::Top, 4, 6, 1, 3, ""),
        ]
    }

    #[test]
    fn tall_panel_gets_a_blank_row_between_every_group() {
        let (out, hidden) = stack(machine_blocks(), 40);
        assert!(hidden.is_empty());
        assert_eq!(out.len(), 7);
        for w in out.windows(2) {
            assert_eq!(w[1].1, w[0].1 + w[0].0.h + 1, "{:?} -> {:?}", w[0].0.k, w[1].0.k);
        }
        // the graph grew with the spare height and nothing runs past the panel
        let last = out.last().unwrap();
        assert!(last.1 + last.0.h <= 40);
        assert!(out.iter().find(|(b, _)| b.k == MB::Graph).unwrap().0.h > 3);
    }

    #[test]
    fn short_panel_tightens_spacing_before_dropping_anything() {
        // 10 rows of content: everything but the filler fits with no gaps at all
        let (out, hidden) = stack(machine_blocks(), 10);
        assert!(hidden.is_empty());
        assert!(!out.iter().any(|(b, _)| b.k == MB::Top), "the top list is a filler");
        let last = out.last().unwrap();
        assert_eq!(last.1 + last.0.h, 10);
    }

    #[test]
    fn very_short_panel_drops_by_priority_names_them_and_refills() {
        // 7 rows: cores, who, memory, status = 6 + hint row; the graph goes, then the ai line
        // is tried again but no longer fits
        let (out, hidden) = stack(machine_blocks(), 7);
        let kinds: Vec<MB> = out.iter().map(|(b, _)| b.k).collect();
        assert_eq!(kinds, vec![MB::Cores, MB::Who, MB::Mem, MB::Status]);
        assert_eq!(hidden, vec!["ai", "cpu 10m"]);
        // 8 rows: the ai line comes back once the graph has gone
        let (out, hidden) = stack(machine_blocks(), 8);
        assert!(out.iter().any(|(b, _)| b.k == MB::Ai));
        assert_eq!(hidden, vec!["cpu 10m"]);
    }
}

#[cfg(test)]
mod live_strip_tests {
    use super::*;

    /// Every core is in a meter, and the headroom fits beside them, on any machine.
    #[test]
    fn core_meters_fit_every_machine() {
        assert_eq!(core_meters(8, 4, 108, 22, 1), (2, 1), "as roomy as it was");
        for (f, s) in [(1usize, 0usize), (4, 0), (8, 4), (12, 4), (8, 16), (24, 8), (64, 0), (96, 32), (128, 0), (384, 0)] {
            for w in [50u16, 68, 98, 108, 180] {
                for h in [1, 2] {
                    let (step, share) = core_meters(f, s, w, 24, h);
                    let (a, b) = (f.div_ceil(share) * step as usize, s.div_ceil(share) * step as usize);
                    let row = if h == 2 { a.max(b) } else { a + b + 24 };
                    assert!(row <= w as usize, "{f}+{s} in {w}, {h} rows: {row}");
                    assert!(share == 1 || step == 1, "they close up before they share");
                }
            }
        }
    }

    /// The Machine view on other machines: the kinds it has, and no others.
    #[test]
    fn the_machine_view_names_the_kinds_there_are() {
        super::super::DEMO.store(true, std::sync::atomic::Ordering::Relaxed);
        let pal = Palette { truecolor: true, light: false };
        let mut app = App::new(crate::config::Config { graphics: "off".into(), ..Default::default() }, Some(2));
        let mut rows = |cores: usize, n_e: usize, kinds, w: u16, h: u16| {
            (app.m.snap.cores, app.m.snap.n_e, app.m.snap.kinds, app.m.snap.machine) = (vec![0.5; cores], n_e, kinds, 0.5);
            let area = Rect { x: 0, y: 0, width: w, height: 2 };
            let mut buf = Buffer::empty(area);
            machine_block(&mut Pen { buf: &mut buf, area, pal: &pal, fade: 1.0 }, &app, MB::Cores, 0, 0, w, h);
            (0..2).map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>().trim_end().to_string()).collect::<Vec<_>>()
        };
        let k = crate::sys::Kinds::default();
        assert_eq!(rows(12, 4, k, 120, 1)[0], " P-CORES  ▅ ▅ ▅ ▅ ▅ ▅ ▅ ▅   E-CORES ▅ ▅ ▅ ▅    headroom 6.0 cores");
        assert_eq!(rows(4, 0, k, 120, 1)[0], " CORES    ▅ ▅ ▅ ▅    headroom 2.0 cores");
        let r = rows(128, 0, k, 80, 2);
        assert_eq!((r[0].matches('▅').count(), &r[1][..]), (64, "          headroom 64.0 cores · 2 cores a bar"));
        // a chip that calls its kinds something else
        let r = rows(18, 12, crate::sys::Kinds { fast: "super", slow: "performance" }, 80, 2);
        assert!(r[0].starts_with(" S-CORES  ▅") && r[1].starts_with(" P-CORES  ▅"), "{r:?}");
    }

    #[test]
    fn the_fast_part_slides_one_column_a_reading() {
        let mut live = std::collections::VecDeque::new();
        let cols = 120;
        // fewer readings than columns: right-aligned, empty on the left
        for k in 0..50 {
            live.push_back((k as f64 / 16.0, k as f32 / 200.0));
        }
        let a = fast_cols(&live, cols);
        assert_eq!(a.len(), cols);
        assert!(a[..cols - 50].iter().all(|c| c.is_none()));
        assert_eq!(a[cols - 1], Some(49.0 / 200.0));
        // each new reading shifts everything exactly one column left
        live.push_back((50.0 / 16.0, 1.0));
        let b = fast_cols(&live, cols);
        assert_eq!(&b[..cols - 1], &a[1..]);
        assert_eq!(b[cols - 1], Some(1.0));
        // more readings than columns: only the newest
        for k in 51..400 {
            live.push_back((k as f64 / 16.0, 0.5));
        }
        let c = fast_cols(&live, cols);
        assert!(c.iter().all(|v| *v == Some(0.5)));
    }

    #[test]
    fn the_span_label_stays_short() {
        assert_eq!(span_label(240.0 / 16.0), "15s");
        assert_eq!(span_label(4.2), "4s");
        assert_eq!(span_label(0.3), "1s");
        assert_eq!(span_label(150.0), "2m");
        assert_eq!(span_label(7200.0), "2h");
        for s in [1.0, 9.9, 99.0, 99.6, 600.0, 3500.0, 3600.0, 36000.0] {
            assert!(span_label(s).len() <= 3, "{s}");
        }
    }
}

#[cfg(test)]
mod short_terminal_tests {
    /// Terminals only a few rows tall: every view draws without panicking (a garden too short to
    /// draw is left out; the mountains and the close-up's loss axis once panicked here).
    #[test]
    fn every_view_draws_in_a_few_rows() {
        let dir = std::env::temp_dir().join(format!("rootop-short-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (c, r) in [(100u16, 8u16), (60, 9)] {
            for v in 1..=6 {
                let out = dir.join(format!("v{v}_{c}x{r}.png"));
                super::super::snapshot_png(crate::config::Config::default(), v, c, r, out.to_str().unwrap()).unwrap();
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
