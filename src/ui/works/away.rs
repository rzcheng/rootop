//! While you were away: after some minutes with no key pressed, the next one brings a short note of
//! what changed since the last. It comes from what the board sees anyway, is held in memory only,
//! and goes by itself.
//!
//! Every key ([`Away::touch`]) is a sign of you. The board as it stood shortly after the last one
//! is the start; on the first key after [`AWAY_S`], the board as it is now is compared with it.

use super::board::{Board, Prob, Wait};

/// No key for this long is away: longer than reading a diff takes, shorter than a coffee.
pub const AWAY_S: f64 = 300.0;
/// What happens this soon after a key you still saw (and a board just opened is still filling up).
const SETTLE_S: f64 = 30.0;
/// How long the note stays, and the ease at either end of it (frame clock).
const SHOW_S: f64 = 16.0;
const EASE_S: f64 = 0.4;
/// A note there was no room for this long (a card was in its place) is old news.
const STALE_S: f64 = 90.0;

/// The board as you last saw it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Seen {
    /// when (the board's clock)
    from: f64,
    at: f64,
    cost: f64,
    done: u32,
}

/// What changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    /// seconds without a key
    pub secs: f64,
    /// began to ask you something, and still do
    pub asks: usize,
    /// turns finished
    pub finished: u32,
    pub crashed: usize,
    pub started: usize,
    /// ≈$
    pub spend: f64,
    /// whose turns they were, the latest first, each once
    pub who: Vec<String>,
}

impl Note {
    fn anything(&self) -> bool {
        self.asks + self.crashed + self.started > 0 || self.finished > 0
    }
}

#[derive(Clone, Debug, Default)]
pub struct Away {
    /// the last key (wall clock, unix secs)
    key: Option<f64>,
    seen: Option<Seen>,
    /// back after this long, and when: a note is due at the next look
    back: Option<(f64, f64)>,
    /// the note, since when it waits, and since when it shows (frame clock)
    note: Option<(Note, f64, Option<f64>)>,
    /// (renders: how long it has been up when it first shows)
    up: f64,
}

impl Away {
    /// The view is open: if nothing was pressed yet, away counts from here.
    pub fn open(&mut self, wall: f64) {
        self.key.get_or_insert(wall);
    }

    /// A key or a click at `wall`.
    pub fn touch(&mut self, wall: f64) {
        let secs = self.key.map_or(0.0, |k| wall - k);
        self.key = Some(wall);
        // (you came back, but to another view, and stayed there)
        if self.back.is_some_and(|b| wall - b.1 > STALE_S) {
            (self.back, self.seen) = (None, None);
        }
        if secs >= AWAY_S && self.seen.is_some() {
            self.back = Some((secs, wall));
        } else if self.back.is_none() {
            self.seen = None;
        }
    }

    /// The board of this frame (`now` its clock, `t` the frame's).
    pub fn look(&mut self, b: &Board, now: f64, t: f64) {
        if let (Some((secs, _)), Some(seen)) = (self.back.take(), self.seen) {
            let n = since(b, seen, now, secs);
            if n.anything() {
                self.note = Some((n, t, None));
            }
            self.seen = None;
        }
        let s = self.seen.get_or_insert(Seen { from: now, ..Default::default() });
        if now - s.from < SETTLE_S || s.at == 0.0 {
            *s = Seen { from: s.from, at: now, cost: b.top.cost_today.unwrap_or(0.0), done: b.top.done };
        }
        if let Some((_, due, shown)) = &self.note
            && match shown {
                Some(s) => t - s > SHOW_S,
                None => t - due > STALE_S,
            }
        {
            self.note = None;
        }
    }

    /// The note, if there is one to show or waiting for room.
    pub fn note(&self) -> Option<&Note> {
        self.note.as_ref().map(|n| &n.0)
    }

    /// It is drawn at `t` (its time starts with the first): how solid it is.
    pub fn show(&mut self, t: f64, calm: bool) -> f32 {
        let Some((_, _, shown)) = &mut self.note else { return 0.0 };
        let s = t - *shown.get_or_insert(t - self.up);
        if calm { 1.0 } else { ((s / EASE_S).min((SHOW_S - s) / EASE_S) as f32).clamp(0.0, 1.0) }
    }

    /// Is it on screen?
    pub fn showing(&self) -> bool {
        matches!(self.note, Some((_, _, Some(_))))
    }

    /// Esc.
    pub fn close(&mut self) {
        self.note = None;
    }

    /// For renders: as if you had been away `secs` already, and the note had been up for a moment.
    pub fn pretend(&mut self, secs: f64) {
        if let Some(s) = &mut self.seen {
            *s = Seen { from: s.from - secs, at: s.at - secs, cost: (s.cost - 3.2).max(0.0), done: s.done.saturating_sub(5) };
            self.back = Some((secs, 0.0));
            self.up = 1.0;
        }
    }
}

fn since(b: &Board, seen: Seen, now: f64, secs: f64) -> Note {
    let new = |x: f64| x > seen.at;
    let count = |f: &dyn Fn(&super::board::Agent) -> bool| b.agents.iter().filter(|a| f(a)).count();
    // (a new day starts its counts over)
    let grew = |now: f64, was: f64| if now >= was { now - was } else { now };
    // the logs count finished turns where they can; those still waiting for you are a floor
    let waiting = count(&|a| a.waiting() == Some(Wait::Done) && new(a.since)) as u32;
    let mut fins: Vec<(f64, usize)> = b.plots.iter().flat_map(|p| &p.fins).filter(|f| new(f.end)).filter_map(|f| f.who.map(|w| (f.end, w))).collect();
    fins.extend((0..b.agents.len()).filter(|&i| b.agents[i].waiting() == Some(Wait::Done) && new(b.agents[i].since)).map(|i| (b.agents[i].since, i)));
    fins.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut who: Vec<String> = vec![];
    for (_, i) in fins {
        let n = &b.agents[i].name;
        if !who.contains(n) {
            who.push(n.clone());
        }
    }
    Note {
        secs,
        asks: count(&|a| a.waiting() == Some(Wait::Ask) && new(a.since)),
        finished: (grew(b.top.done as f64, seen.done as f64) as u32).max(waiting),
        crashed: count(&|a| matches!(a.prob, Prob::Crashed(ago) if new(now - ago))),
        started: count(&|a| new(a.first)),
        spend: grew(b.top.cost_today.unwrap_or(0.0), seen.cost),
        who,
    }
}

#[cfg(test)]
mod tests {
    use super::super::board::{Feed, Order, build, tests::sess};
    use super::*;
    use crate::tokens::page::{Page, Sess};
    use crate::tokens::{AgentState::*, ProjTok, SessTok, peek::Fail, peek::Peek};
    use std::collections::HashMap;

    /// A made-up clock: the wall's, the board's and the frames' all start somewhere else.
    const WALL: f64 = 5_000_000.0;
    const NOW: f64 = 1_000_000.0;

    fn board(s: &[SessTok], (cost, done): (f64, u32), began: &[(&str, f64)], at: f64) -> Board {
        let p = Page { sess: began.iter().map(|(id, f)| Sess { id: id.to_string(), first: *f, ..Default::default() }).collect(), ..Default::default() };
        let m: HashMap<String, ProjTok> = [("web-app".to_string(), ProjTok { done, ..Default::default() })].into();
        let t = ProjTok { cost_today: cost, ..Default::default() };
        build(&Feed { sessions: s, page: &p, projects: &m, total: &t, now: NOW + at }, &mut Order::default())
    }

    /// Look at `b` at the second `at` of all three clocks.
    fn look(a: &mut Away, b: &Board, at: f64) {
        a.look(b, NOW + at, at);
    }

    #[test]
    fn what_changed_while_no_key_was_pressed() {
        let mut a = Away::default();
        a.open(WALL);
        let old = [("a", NOW - 900.0), ("b", NOW - 900.0), ("c", NOW - 900.0)];
        let s = vec![sess("a", "web-app", Working, 5.0, NOW), sess("b", "web-app", Waiting, 60.0, NOW), sess("c", "web-app", Working, 5.0, NOW)];
        look(&mut a, &board(&s, (10.0, 4), &old, 0.0), 0.0);
        a.touch(WALL + 100.0);
        look(&mut a, &board(&s, (10.5, 4), &old, 101.0), 101.0);
        // forty minutes on: a finished, b still asks, c hit an error, d came and asks
        let at = 100.0 + 2400.0;
        let mut s = vec![
            sess("a", "web-app", YourTurn, 500.0, NOW + at),
            sess("b", "web-app", Waiting, at + 60.0, NOW + at),
            sess("c", "web-app", YourTurn, 300.0, NOW + at),
            sess("d", "web-app", Waiting, 200.0, NOW + at),
        ];
        s[2].peek =
            Some(std::sync::Arc::new(Peek { title: Some("Shrink the bundle".into()), fail: Some(Fail::Error(NOW + at - 300.0)), ..Default::default() }));
        let now = [old[0], old[1], old[2], ("d", NOW + at - 700.0)];
        let b = board(&s, (13.7, 9), &now, at);
        look(&mut a, &b, at);
        assert_eq!(a.note(), None, "no key yet");
        a.touch(WALL + at);
        look(&mut a, &b, at);
        let n = a.note().expect("a note").clone();
        assert_eq!((n.asks, n.finished, n.crashed, n.started), (1, 5, 1, 1), "{n:?}");
        assert!((n.spend - 3.2).abs() < 1e-9 && n.secs == 2400.0, "{n:?}");
        assert_eq!(n.who[0], "Shrink the bundle", "the latest first");
        // it shows, stays through more keys, and goes by itself
        assert_eq!(a.show(at, false), 0.0);
        assert!(a.showing());
        assert_eq!(a.show(at + 1.0, false), 1.0);
        a.touch(WALL + at + 2.0);
        look(&mut a, &b, at + 2.0);
        assert!(a.note().is_some());
        look(&mut a, &b, at + SHOW_S + 0.1);
        assert_eq!(a.note(), None);
    }

    #[test]
    fn no_note_for_a_short_break_or_when_nothing_changed() {
        let s = vec![sess("a", "web-app", Working, 5.0, NOW)];
        let old = [("a", NOW - 900.0)];
        for (gap, done, want) in [(AWAY_S - 1.0, 9, false), (AWAY_S + 1.0, 9, true), (AWAY_S + 1.0, 4, false)] {
            let mut a = Away::default();
            a.open(WALL);
            look(&mut a, &board(&s, (1.0, 4), &old, 0.0), 0.0);
            a.touch(WALL + 10.0);
            look(&mut a, &board(&s, (1.0, 4), &old, 11.0), 11.0);
            a.touch(WALL + 10.0 + gap);
            look(&mut a, &board(&s, (2.0, done), &old, 10.0 + gap), 10.0 + gap);
            assert_eq!(a.note().is_some(), want, "after {gap} s with {done} done");
        }
    }

    #[test]
    fn coming_back_to_another_view_for_long_brings_no_old_note() {
        let s = vec![sess("a", "web-app", Working, 5.0, NOW)];
        let old = [("a", NOW - 900.0)];
        for (stay, want) in [(20.0, true), (STALE_S + 60.0, false)] {
            let mut a = Away::default();
            a.open(WALL);
            look(&mut a, &board(&s, (1.0, 1), &old, 0.0), 0.0);
            a.touch(WALL + 900.0);
            a.touch(WALL + 900.0 + stay);
            look(&mut a, &board(&s, (2.0, 5), &old, 901.0 + stay), 901.0 + stay);
            assert_eq!(a.note().is_some(), want, "after {stay} s elsewhere");
        }
    }

    #[test]
    fn esc_closes_it_and_midnight_does_not_upset_it() {
        let s = vec![sess("a", "web-app", Working, 5.0, NOW)];
        let old = [("a", NOW - 900.0)];
        let mut a = Away::default();
        a.open(WALL);
        look(&mut a, &board(&s, (40.0, 30), &old, 0.0), 0.0);
        a.touch(WALL + 900.0);
        look(&mut a, &board(&s, (1.5, 2), &old, 900.0), 900.0);
        let n = a.note().unwrap();
        assert_eq!((n.finished, n.spend), (2, 1.5), "the new day's own");
        a.close();
        assert!(a.note().is_none() && !a.showing());
    }

    #[test]
    fn a_note_with_no_room_waits_then_goes_stale() {
        let s = vec![sess("a", "web-app", Working, 5.0, NOW)];
        let old = [("a", NOW - 900.0)];
        let mut a = Away::default();
        a.open(WALL);
        look(&mut a, &board(&s, (1.0, 1), &old, 0.0), 0.0);
        a.touch(WALL + 400.0);
        let b = board(&s, (2.0, 3), &old, 400.0);
        look(&mut a, &b, 400.0);
        look(&mut a, &b, 400.0 + SHOW_S + 5.0);
        assert!(a.note().is_some() && !a.showing(), "its time has not started");
        look(&mut a, &b, 401.0 + STALE_S);
        assert!(a.note().is_none());
    }
}
