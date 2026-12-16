//! The Lantern: one calm answer to "does anything need me right now, and what?"
//!
//! [`gather`] turns the model into a short list of needs on the data tick (never per frame);
//! [`Attention`] keeps when each need was first seen and reports rising edges (a need that was
//! not there last tick); [`Notifier`] turns alert-severity rising edges into at most one
//! terminal notification (OSC 9) per minute, merged. The views draw the header pill
//! ([`pill`]), the window title ([`title`]) and the garden's lanterns from the same list.
use crate::progress::{Health, Run, Status};
use crate::tokens::{AgentState, SessTok};
use std::collections::{HashMap, HashSet};

/// What needs you. The order is the priority within a severity.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// a run's loss went NaN / inf: it is producing garbage
    Nan,
    /// an agent session is blocked on you (approval or a question)
    Waiting,
    /// a run exited before finishing (recently)
    Wilted,
    /// a run stopped reporting progress
    Stalled,
    /// the disk is almost full
    Disk,
    /// macOS says memory pressure is critical
    Memory,
    /// a sudden loss jump (recovers on its own)
    Spike,
    /// an agent finished its turn: the next move is yours (never alarming)
    YourTurn,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Sev {
    Alert,
    Gentle,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    pub kind: Kind,
    pub sev: Sev,
    pub project: String,
    /// run key (progress file path), session id, or "" for machine-wide needs
    pub target: String,
    /// ≤ 24 chars, e.g. `lr4 s1 · loss NaN`
    pub text: String,
    /// unix seconds the need began (first seen, when the data has no better time)
    pub since: f64,
}

impl Need {
    /// Stable identity across ticks (the text may change, e.g. `waiting · 2m`).
    pub fn id(&self) -> String {
        format!("{:?}|{}", self.kind, self.target)
    }
}

pub const TEXT_MAX: usize = 24;
/// Wilted runs count as a need for this long after they exit.
pub const WILT_RECENT: f64 = 30.0 * 60.0;
/// An agent's finished turn counts (gently) for this long.
pub const TURN_RECENT: f64 = 30.0 * 60.0;
/// At most one terminal notification per this many seconds.
pub const NOTIFY_GAP: f64 = 60.0;

/// `label · what`, shortening the label (never the verdict) to fit [`TEXT_MAX`].
fn labelled(label: &str, what: &str) -> String {
    let room = TEXT_MAX.saturating_sub(what.chars().count() + 3);
    let n = label.chars().count();
    let l = if n <= room { label.to_string() } else { format!("{}…", label.chars().take(room.saturating_sub(1)).collect::<String>()) };
    format!("{l} · {what}")
}

fn ago(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m", s / 60)
    } else {
        format!("{}h", s / 3600)
    }
}

/// Everything that needs the user right now, unordered (see [`Attention::update`]).
/// `disk_free`: free fraction of the data volume (None when unknown); `mem_pressure`: 0 ok,
/// 1 warn, 2 critical.
pub fn gather<'a>(runs: impl Iterator<Item = (&'a str, &'a Run)>, sessions: &[SessTok], disk_free: Option<f32>, mem_pressure: u8, now: f64) -> Vec<Need> {
    let mut v = vec![];
    for (project, r) in runs {
        let key = r.path.to_string_lossy().to_string();
        let label = if r.label.is_empty() { r.stem.as_str() } else { r.label.as_str() };
        let mut push = |kind: Kind, sev: Sev, what: &str, since: f64| {
            v.push(Need { kind, sev, project: project.to_string(), target: key.clone(), text: labelled(label, what), since });
        };
        match r.status {
            Status::Wilted => {
                let at = r.ended_at.unwrap_or(r.mtime);
                if now - at < WILT_RECENT {
                    push(Kind::Wilted, Sev::Alert, "exited early", at);
                }
                continue;
            }
            Status::Done => continue,
            Status::Stalled => push(Kind::Stalled, Sev::Alert, "stalled", r.mtime),
            Status::Running => {}
        }
        match r.health {
            Health::Nan => push(Kind::Nan, Sev::Alert, "loss NaN", now),
            Health::Spike => push(Kind::Spike, Sev::Gentle, "loss spike", now),
            _ => {}
        }
    }
    for s in sessions {
        let since = if s.state_since > 0.0 { s.state_since } else { now };
        match s.state {
            AgentState::Waiting => v.push(Need {
                kind: Kind::Waiting,
                sev: Sev::Alert,
                project: s.project.clone(),
                target: s.id.clone(),
                text: format!("agent waiting · {}", ago(now - since)),
                since,
            }),
            AgentState::YourTurn if now - since < TURN_RECENT => v.push(Need {
                kind: Kind::YourTurn,
                sev: Sev::Gentle,
                project: s.project.clone(),
                target: s.id.clone(),
                text: "agent · your turn".into(),
                since,
            }),
            _ => {}
        }
    }
    if let Some(f) = disk_free
        && f < 0.10
    {
        let pct = (f * 100.0).floor().max(0.0) as u32;
        v.push(Need { kind: Kind::Disk, sev: Sev::Alert, project: String::new(), target: String::new(), text: format!("disk {pct}% free"), since: now });
    }
    if mem_pressure >= 2 {
        v.push(Need { kind: Kind::Memory, sev: Sev::Alert, project: String::new(), target: String::new(), text: "memory pressure".into(), since: now });
    }
    v
}

/// The current needs, in display order, and their edges.
#[derive(Default)]
pub struct Attention {
    /// severity, then kind (NaN, waiting, crashed, stalled, disk, memory, ...), then age (oldest
    /// first) and target: stable from tick to tick
    pub needs: Vec<Need>,
    /// when each need id was first seen (needs whose data has no time of their own keep this)
    first: HashMap<String, f64>,
    primed: bool,
}

impl Attention {
    /// Take this tick's needs; returns the rising edges (needs that were not there last tick).
    /// The very first tick seeds the state and reports nothing (what was already wrong when
    /// rootop started is shown, not announced).
    pub fn update(&mut self, mut raw: Vec<Need>, now: f64) -> Vec<Need> {
        // one need per (kind, target)
        let mut seen = HashSet::new();
        raw.retain(|n| seen.insert(n.id()));
        let mut rising = vec![];
        for n in raw.iter_mut() {
            let id = n.id();
            match self.first.get(&id) {
                Some(&t0) => n.since = n.since.min(t0),
                None => {
                    self.first.insert(id, n.since.min(now));
                    if self.primed {
                        rising.push(n.clone());
                    }
                }
            }
        }
        self.first.retain(|id, _| seen.contains(id));
        raw.sort_by(|a, b| a.sev.cmp(&b.sev).then(a.kind.cmp(&b.kind)).then(a.since.total_cmp(&b.since)).then(a.target.cmp(&b.target)));
        self.needs = raw;
        self.primed = true;
        rising
    }
    pub fn top(&self) -> Option<&Need> {
        self.needs.first()
    }
    pub fn any_alert(&self) -> bool {
        self.needs.iter().any(|n| n.sev == Sev::Alert)
    }
}

/// Terminal notifications (OSC 9): alert rising edges while the terminal is unfocused,
/// merged, at most one per [`NOTIFY_GAP`] seconds.
#[derive(Default)]
pub struct Notifier {
    last: Option<f64>,
    pending: Vec<Need>,
}

impl Notifier {
    pub fn push(&mut self, rising: &[Need], focused: bool) {
        if focused {
            return;
        }
        for n in rising.iter().filter(|n| n.sev == Sev::Alert) {
            if !self.pending.iter().any(|p| p.id() == n.id()) {
                self.pending.push(n.clone());
            }
        }
    }
    /// The user is looking: nothing waiting to be announced is news any more.
    pub fn focus(&mut self) {
        self.pending.clear();
    }
    /// The notification to send now, if any. Pending needs that resolved meanwhile are dropped.
    pub fn poll(&mut self, current: &[Need], now: f64) -> Option<String> {
        self.pending.retain(|p| current.iter().any(|c| c.id() == p.id()));
        if self.pending.is_empty() || self.last.map(|l| now - l < NOTIFY_GAP).unwrap_or(false) {
            return None;
        }
        self.last = Some(now);
        let msg = match self.pending.as_slice() {
            [one] if one.project.is_empty() => format!("rootop: {}", one.text),
            [one] => format!("rootop: {} · {}", one.project, one.text),
            many => format!("rootop: {} things need you", many.len()),
        };
        self.pending.clear();
        Some(msg)
    }
}

/// "1 needs you", "3 need you".
pub fn need_you(n: usize) -> String {
    format!("{n} need{} you", if n == 1 { "s" } else { "" })
}

/// The window / tab title: `rootop`, or `rootop · 2 need you`.
/// Only alerts count: gentle cues (an agent's turn, a loss spike) stay in the garden, so the
/// title and the pill stay quiet unless something is actually wrong or blocked.
pub fn title(needs: &[Need]) -> String {
    match alerts(needs) {
        0 => "rootop".into(),
        n => format!("rootop · {}", need_you(n)),
    }
}

/// How many needs are alerts (what the pill and the title count).
pub fn alerts(needs: &[Need]) -> usize {
    needs.iter().filter(|n| n.sev == Sev::Alert).count()
}

/// OSC 2 (set title) and OSC 9 (notify) bodies: no control characters may leak through.
pub fn osc_safe(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

/// The header pill's text for `room` cells (most detail that fits), or None.
/// One need: `● lr4 s1 · loss NaN`; several: `● 2 need you · lr4 s1 · loss NaN`, then
/// `● 2 need you`, then `● 2`. Returned as (count part, detail part); the pill is
/// ` ● {count}{detail} ` and its width is [`pill_w`].
pub fn pill(needs: &[Need], room: u16) -> Option<(String, String)> {
    let n = alerts(needs);
    // alerts sort first, so the top need is the most important alert
    let top = needs.first().filter(|_| n > 0)?;
    let opts: Vec<(String, String)> = if n == 1 {
        vec![(top.text.clone(), String::new()), (format!("{n}"), String::new())]
    } else {
        vec![(format!("{n} need you"), format!(" · {}", top.text)), (format!("{n} need you"), String::new()), (format!("{n}"), String::new())]
    };
    opts.into_iter().find(|(a, b)| pill_w(a, b) <= room)
}

/// Cells the pill takes: ` ● ` + count + detail + ` `.
pub fn pill_w(count: &str, detail: &str) -> u16 {
    (3 + count.chars().count() + detail.chars().count() + 1) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Run;

    fn run(label: &str, st: Status) -> Run {
        let mut r = Run::demo(&format!("demo/0/{label}"), label, 100.0, 1000.0);
        r.status = st;
        r
    }
    fn sess(id: &str, st: AgentState, since: f64) -> SessTok {
        SessTok { id: id.into(), project: "demo-lab".into(), state: st, state_since: since, ..Default::default() }
    }

    #[test]
    fn gathers_every_kind_with_short_text() {
        let mut nan = run("lr4 s1", Status::Running);
        nan.health = Health::Nan;
        let mut spike = run("lr3 s0", Status::Running);
        spike.health = Health::Spike;
        let mut wilt = run("lr5 s1", Status::Wilted);
        wilt.ended_at = Some(990.0);
        let mut old = run("lr5 s0", Status::Wilted);
        old.ended_at = Some(1000.0 - WILT_RECENT - 1.0);
        let stall = run("lr3 s1", Status::Stalled);
        let done = run("lr2 s0", Status::Done);
        let runs = [nan, spike, wilt, old, stall, done];
        let ss = [sess("a1", AgentState::Waiting, 880.0), sess("b2", AgentState::YourTurn, 990.0), sess("c3", AgentState::Working, 0.0)];
        let v = gather(runs.iter().map(|r| ("demo-lab", r)), &ss, Some(0.065), 2, 1000.0);
        let kinds: Vec<Kind> = v.iter().map(|n| n.kind).collect();
        for k in [Kind::Nan, Kind::Spike, Kind::Wilted, Kind::Stalled, Kind::Waiting, Kind::YourTurn, Kind::Disk, Kind::Memory] {
            assert_eq!(kinds.iter().filter(|x| **x == k).count(), 1, "{k:?} in {kinds:?}");
        }
        let text = |k: Kind| v.iter().find(|n| n.kind == k).unwrap().text.clone();
        assert_eq!(text(Kind::Nan), "lr4 s1 · loss NaN");
        assert_eq!(text(Kind::Waiting), "agent waiting · 2m");
        assert_eq!(text(Kind::Disk), "disk 6% free");
        assert!(v.iter().all(|n| n.text.chars().count() <= TEXT_MAX), "{v:?}");
        assert_eq!(v.iter().find(|n| n.kind == Kind::YourTurn).unwrap().sev, Sev::Gentle);
        // calm machine: nothing
        assert!(gather(std::iter::empty(), &[], Some(0.4), 1, 1000.0).is_empty());
    }

    #[test]
    fn long_labels_shorten_but_keep_the_verdict() {
        let s = labelled("a-very-long-run-label-indeed", "exited early");
        assert!(s.chars().count() <= TEXT_MAX && s.ends_with(" · exited early"), "{s}");
    }

    #[test]
    fn rising_edges_and_stable_order() {
        let mut a = Attention::default();
        let need = |kind, sev, tgt: &str, since| Need { kind, sev, project: "p".into(), target: tgt.into(), text: tgt.into(), since };
        // first tick seeds: shown, not announced
        assert!(a.update(vec![need(Kind::Stalled, Sev::Alert, "x", 10.0)], 100.0).is_empty());
        assert_eq!(a.needs.len(), 1);
        // same need again: ongoing; a new one: rising
        let r = a.update(
            vec![need(Kind::YourTurn, Sev::Gentle, "s", 99.0), need(Kind::Stalled, Sev::Alert, "x", 10.0), need(Kind::Nan, Sev::Alert, "y", 101.0)],
            101.0,
        );
        assert_eq!(r.iter().map(|n| n.target.as_str()).collect::<Vec<_>>(), vec!["s", "y"]);
        // alerts first, then by kind: a new NaN outranks an older stall
        assert_eq!(a.needs.iter().map(|n| n.target.as_str()).collect::<Vec<_>>(), vec!["y", "x", "s"]);
        // since sticks to the first sighting even when the data says "now" each tick
        a.update(vec![need(Kind::Nan, Sev::Alert, "y", 150.0)], 150.0);
        assert_eq!(a.needs[0].since, 101.0);
        // gone, then back: rising again
        a.update(vec![], 151.0);
        assert!(a.needs.is_empty());
        assert_eq!(a.update(vec![need(Kind::Nan, Sev::Alert, "y", 152.0)], 152.0).len(), 1);
    }

    #[test]
    fn notifications_merge_and_rate_limit() {
        let need =
            |tgt: &str, sev| Need { kind: Kind::Stalled, sev, project: "demo-lab".into(), target: tgt.into(), text: format!("{tgt} · stalled"), since: 0.0 };
        let mut n = Notifier::default();
        // focused: nothing
        n.push(&[need("a", Sev::Alert)], true);
        assert_eq!(n.poll(&[need("a", Sev::Alert)], 0.0), None);
        // unfocused: one, then quiet for a minute
        n.push(&[need("a", Sev::Alert), need("g", Sev::Gentle)], false);
        assert_eq!(n.poll(&[need("a", Sev::Alert)], 1.0).as_deref(), Some("rootop: demo-lab · a · stalled"));
        let cur = [need("a", Sev::Alert), need("b", Sev::Alert), need("c", Sev::Alert), need("d", Sev::Alert)];
        n.push(&cur[1..3], false);
        assert_eq!(n.poll(&cur, 30.0), None);
        n.push(&cur[3..], false);
        // a burst becomes one merged line; resolved ones drop out
        assert_eq!(n.poll(&cur[..3], 61.0).as_deref(), Some("rootop: 2 things need you"));
        assert_eq!(n.poll(&cur, 200.0), None);
        // focus clears what was waiting
        n.push(&cur[..1], false);
        n.focus();
        assert_eq!(n.poll(&cur, 300.0), None);
    }

    #[test]
    fn pill_shrinks_to_fit() {
        let need = |t: &str| Need { kind: Kind::Nan, sev: Sev::Alert, project: String::new(), target: t.into(), text: "lr4 s1 · loss NaN".into(), since: 0.0 };
        let two = [need("a"), need("b")];
        let full = pill(&two, 200).unwrap();
        assert_eq!(format!("{}{}", full.0, full.1), "2 need you · lr4 s1 · loss NaN");
        assert_eq!(pill(&two, pill_w(&full.0, &full.1)), Some(full.clone()));
        assert_eq!(pill(&two, pill_w(&full.0, &full.1) - 1).unwrap(), ("2 need you".into(), String::new()));
        assert_eq!(pill(&two, 6).unwrap(), ("2".into(), String::new()));
        assert_eq!(pill(&two, 4), None);
        assert_eq!(pill(&two[..1], 30).unwrap().0, "lr4 s1 · loss NaN");
        assert_eq!(pill(&two[..1], 8).unwrap().0, "1");
        assert_eq!(pill(&[], 80), None);
        for room in 0..60 {
            if let Some((a, b)) = pill(&two, room) {
                assert!(pill_w(&a, &b) <= room);
            }
        }
    }

    #[test]
    fn titles() {
        assert_eq!(title(&[]), "rootop");
        let need = |kind, sev| Need { kind, sev, project: "p".into(), target: "t".into(), text: "lr4 s1 · loss NaN".into(), since: 1.0 };
        // gentle cues (your turn, spikes) never light the title or the pill
        let gentle = [need(Kind::YourTurn, Sev::Gentle), need(Kind::Spike, Sev::Gentle)];
        assert_eq!(title(&gentle), "rootop");
        assert_eq!(pill(&gentle, 80), None);
        let mixed = [need(Kind::Nan, Sev::Alert), need(Kind::YourTurn, Sev::Gentle)];
        assert_eq!(title(&mixed), "rootop · 1 needs you");
        assert_eq!(pill(&mixed, 80), Some(("lr4 s1 · loss NaN".into(), String::new())));
        assert_eq!(osc_safe("a\x07b\x1bc"), "abc");
    }
}
