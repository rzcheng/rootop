//! v2: bees that know when you're needed. An agent session that waits for the user (a
//! permission prompt, a question) leaves its loop and hovers in front of its project's bed,
//! facing you, holding up a small amber lantern that breathes; one that finished its turn lands
//! on the bed's corner post, wings folded, with a single mint glint. Everything else stays as it
//! was (working bees fly, idle bees rest).
//!
//! The data tick keeps a tiny memo per session (state and since when, in scene time) so the
//! bee can fly in and back out along an eased path; drawing is a handful of pixels per bee.

use super::canvas::Canvas;
use super::color::*;
use crate::tokens::{AgentState, SessTok};

/// How long the fly-in / fly-back may take at most (seconds).
pub const TRAVEL_MAX: f64 = 8.0;

/// One bee that is out of its usual loop because its session needs (or needed) the user.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    /// Waiting or YourTurn
    pub state: AgentState,
    /// scene time the state began
    pub since: f64,
    /// scene time the state ended (the bee is flying back), if it did
    pub left: Option<f64>,
    /// v2 trails: the session (its working bee hands over to this one and back)
    pub sid: String,
}

/// Sessions' call states over time (updated on the data tick).
#[derive(Default)]
pub struct Memo {
    items: Vec<(String, String, Call)>,
}

impl Memo {
    /// `when`: unix seconds now; `t`: scene seconds now.
    pub fn update(&mut self, sessions: &[SessTok], when: f64, t: f64) {
        for s in sessions {
            let calls = matches!(s.state, AgentState::Waiting | AgentState::YourTurn);
            let cur = self.items.iter().position(|i| i.0 == s.id && i.2.left.is_none());
            match (cur, calls) {
                (Some(k), true) if self.items[k].2.state == s.state => {}
                (Some(k), _) => {
                    self.items[k].2.left = Some(t);
                    if calls {
                        self.items.push((s.id.clone(), s.project.clone(), Call { state: s.state, since: t, left: None, sid: s.id.clone() }));
                    }
                }
                (None, true) => {
                    // a state that began before we saw it (startup): already in place
                    let since = t - (when - s.state_since).max(0.0);
                    self.items.push((s.id.clone(), s.project.clone(), Call { state: s.state, since, left: None, sid: s.id.clone() }));
                }
                (None, false) => {}
            }
        }
        // sessions that vanished from the summary fly back too
        for i in self.items.iter_mut().filter(|i| i.2.left.is_none()) {
            if !sessions.iter().any(|s| s.id == i.0) {
                i.2.left = Some(t);
            }
        }
        self.items.retain(|i| i.2.left.map(|l| t - l < TRAVEL_MAX + 0.5).unwrap_or(true));
    }

    /// This project's bees out of their loop (at most 3, oldest first).
    pub fn for_bed(&self, project: &str) -> Vec<Call> {
        self.items.iter().filter(|i| i.1 == project).take(3).map(|i| i.2.clone()).collect()
    }
}

fn ease(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Where the call bee is: eased between its usual spot (`from`, which may itself move) and its
/// call spot; `None` once it has flown back (the usual bee takes over at the same pixel).
/// Returns (x, y, arrived 0..1, travel time).
pub fn place(c: &Call, from: (f32, f32), spot: (f32, f32), t: f64) -> (f32, f32, f32, f64) {
    let d = ((spot.0 - from.0).hypot(spot.1 - from.1) as f64 / 4.5).clamp(1.5, TRAVEL_MAX);
    let u_in = ease((t - c.since) / d);
    let u = match c.left {
        Some(l) => u_in * (1.0 - ease((t - l) / d)),
        None => u_in,
    } as f32;
    (from.0 + (spot.0 - from.0) * u, from.1 + (spot.1 - from.1) * u, u, d)
}

/// The call spot of bee `i` of a bed: waiting bees hover in front of the bed's corner posts
/// (left, then right, then above the bed), finished ones sit on the posts (right, then left).
pub fn spot(state: AgentState, i: usize, x0: i32, x1: i32, gy: f32) -> (f32, f32) {
    match state {
        AgentState::Waiting => match i {
            0 => ((x0 - 1) as f32, gy - 7.0),
            1 => ((x1 - 1) as f32, gy - 7.0),
            _ => ((x0 + 4 + (i as i32 - 2) * 8) as f32, gy - 14.0),
        },
        _ => {
            let x = if i.is_multiple_of(2) { x1 - 1 } else { x0 - 1 };
            (x as f32, gy - 3.0)
        }
    }
}

pub const AMBER: Rgb = hex(0xF5A83A);
const AMBER_HI: Rgb = hex(0xFFD58A);
pub const MINT: Rgb = hex(0x9FE6C4);

/// Compact text for a session that needs the user: "waiting 2m" (amber) or "your turn" (mint).
/// `now`: unix seconds. None for working / idle sessions.
pub fn label(s: &SessTok, now: f64) -> Option<(String, Rgb)> {
    match s.state {
        AgentState::Waiting => Some((format!("waiting {}", crate::fmt::dur(now - s.state_since)), AMBER)),
        AgentState::YourTurn => Some(("your turn".into(), MINT)),
        _ => None,
    }
}

/// Sessions blocked on the user (a permission prompt or a question), longest-waiting first.
pub fn waiting(sessions: &[SessTok]) -> impl Iterator<Item = &SessTok> {
    let mut v: Vec<&SessTok> = sessions.iter().filter(|s| s.state == AgentState::Waiting).collect();
    v.sort_by(|a, b| a.state_since.total_cmp(&b.state_since));
    v.into_iter()
}

/// Draw one call bee at (x, y) (left end of its 3-px body). `u`: how far it has arrived;
/// `travel`: how long the trip takes (from [`place`]); `outward`: -1 holds the lantern on the
/// left, 1 on the right (away from the bed's sprouts).
pub fn draw(cv: &mut Canvas, c: &Call, (x, y, u, travel): (f32, f32, f32, f64), outward: f32, t: f64) {
    if cv.actors.is_some() {
        record(cv, c, (x, y, u, travel), outward, t);
        return;
    }
    let (x, y) = (x.round(), y.round());
    match c.state {
        AgentState::Waiting => {
            // hovering: a slow 1-px bob (2.4 s), only once it has arrived
            let bob = if u >= 1.0 && (t * std::f64::consts::TAU / 2.4).sin() < -0.2 { 1.0 } else { 0.0 };
            let y = y + bob;
            // facing you: a round body (stripe, then the tail below), wings up on both sides
            cv.p(x, y, YEL);
            cv.p(x + 1.0, y, SHADE);
            cv.p(x + 2.0, y, YEL);
            cv.p(x + 1.0, y + 1.0, YEL);
            let flap = (t * 4.0).floor() as i64 % 2 == 0;
            cv.pa(x - 1.0, y - if flap { 1.0 } else { 0.0 }, WHT, 0.7);
            cv.pa(x + 3.0, y - if flap { 1.0 } else { 0.0 }, WHT, 0.7);
            // the lantern, held up on the outer side: a dark cap and a glow that breathes
            // (3.2 s) and deepens a little after two minutes of waiting; it lights up as the bee
            // arrives
            let a = u.clamp(0.0, 1.0);
            if a > 0.0 {
                let lx = if outward < 0.0 { x - 2.0 } else { x + 4.0 };
                let o = if outward < 0.0 { -1.0 } else { 1.0 };
                let waited = (t - c.since) as f32;
                let deep = ((waited - 120.0) / 60.0).clamp(0.0, 1.0);
                let br = 0.5 + 0.5 * (t * std::f64::consts::TAU / 3.2).sin() as f32;
                let core = mix(mix(AMBER, AMBER_HI, br * (1.0 - 0.5 * deep)), ORG, 0.35 * deep);
                cv.pa(lx, y - 2.0, SHADE, 0.9 * a);
                cv.pa(lx, y - 1.0, core, a);
                cv.pa(lx, y, mix(core, ORG, 0.45), a);
                // a soft halo, brightness only (never position)
                let h = (0.12 + 0.18 * br + 0.06 * deep) * a;
                for (dx, dy) in [(o, -1.0), (o, 0.0), (0.0, 1.0), (o, -2.0)] {
                    cv.pa(lx + dx, y + dy, AMBER_HI, h);
                }
            }
        }
        _ => {
            // your turn: flying in, then resting on the post with wings folded
            cv.p(x, y, YEL);
            cv.p(x + 1.0, y, SHADE);
            cv.p(x + 2.0, y, YEL);
            if u < 1.0 {
                let flap = (t * 5.0).floor() as i64 % 2 == 1;
                if flap {
                    cv.pa(x + 1.0, y - 1.0, WHT, 0.85);
                } else {
                    cv.pa(x, y - 1.0, WHT, 0.85);
                    cv.pa(x + 2.0, y - 1.0, WHT, 0.85);
                }
            } else {
                // wings folded flat along the back
                cv.pa(x + 1.0, y - 1.0, WHT, 0.45);
                // one soft mint glint on landing (fades over 1.2 s, once)
                let g = 1.0 - (t - c.since - travel) as f32 / 1.2;
                if (0.0..=1.0).contains(&g) && c.left.is_none() {
                    cv.pa(x + 1.0, y - 2.0, MINT, 0.9 * g);
                    cv.pa(x + 3.0, y - 1.0, MINT, 0.5 * g);
                    cv.pa(x - 1.0, y - 1.0, MINT, 0.5 * g);
                }
            }
        }
    }
}

/// HD (beta): the call bee described for the Sky Garden (what `draw` paints, as an actor).
fn record(cv: &mut Canvas, c: &Call, (x, y, u, travel): (f32, f32, f32, f64), outward: f32, t: f64) {
    use super::canvas::Actor;
    let id = super::motion::key(&[c.sid.as_bytes(), b"bee"]);
    let bee =
        |bob: f32, face: f32, fly: bool, lamp, glint| Actor::Bee { id, x, y, bob, face, fly, small: false, a: 1.0, basket: None, lamp, glint, glow: None };
    let a = match c.state {
        AgentState::Waiting => {
            let bob = if u >= 1.0 && (t * std::f64::consts::TAU / 2.4).sin() < -0.2 { 1.0 } else { 0.0 };
            let a = u.clamp(0.0, 1.0);
            let lamp = (a > 0.0).then(|| {
                let deep = (((t - c.since) as f32 - 120.0) / 60.0).clamp(0.0, 1.0);
                let br = 0.5 + 0.5 * (t * std::f64::consts::TAU / 3.2).sin() as f32;
                let core = mix(mix(AMBER, AMBER_HI, br * (1.0 - 0.5 * deep)), ORG, 0.35 * deep);
                (core, a, (0.12 + 0.18 * br + 0.06 * deep) * a)
            });
            bee(bob, if outward < 0.0 { -1.0 } else { 1.0 }, true, lamp, None)
        }
        _ => {
            let g = 1.0 - (t - c.since - travel) as f32 / 1.2;
            let glint = (u >= 1.0 && (0.0..=1.0).contains(&g) && c.left.is_none()).then_some((MINT, 0.9 * g, 0.0));
            bee(0.0, 0.0, u < 1.0, None, glint)
        }
    };
    cv.record(|| a);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sess(id: &str, state: AgentState, since: f64) -> SessTok {
        SessTok { id: id.into(), project: "demo-lab".into(), state, state_since: since, ..Default::default() }
    }
    #[test]
    fn memo_enters_and_leaves() {
        let mut m = Memo::default();
        m.update(&[sess("a", AgentState::Working, 0.0)], 1000.0, 10.0);
        assert!(m.for_bed("demo-lab").is_empty());
        m.update(&[sess("a", AgentState::Waiting, 999.0)], 1001.0, 11.0);
        let c = m.for_bed("demo-lab");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].since, 9.0);
        m.update(&[sess("a", AgentState::Waiting, 999.0)], 1002.0, 12.0);
        assert_eq!(m.for_bed("demo-lab")[0].since, 9.0);
        m.update(&[sess("a", AgentState::Working, 1003.0)], 1003.0, 13.0);
        assert_eq!(m.for_bed("demo-lab")[0].left, Some(13.0));
        m.update(&[sess("a", AgentState::Working, 1003.0)], 1020.0, 30.0);
        assert!(m.for_bed("demo-lab").is_empty());
    }
    #[test]
    fn path_is_eased_and_slow() {
        let c = Call { state: AgentState::Waiting, since: 0.0, left: None, sid: String::new() };
        let (from, to) = ((0.0, 0.0), (30.0, -8.0));
        let mut prev = place(&c, from, to, 0.0);
        assert_eq!((prev.0, prev.1), from);
        for k in 1..=120 {
            let p = place(&c, from, to, k as f64 / 12.0);
            assert!((p.0 - prev.0).abs() <= 1.0 && (p.1 - prev.1).abs() <= 1.0, "frame {k}");
            prev = p;
        }
        assert_eq!((prev.0, prev.1), to);
    }
}
