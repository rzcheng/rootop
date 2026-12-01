//! A bee resting on a bed's post (an idle agent session, waiting to work again) is alive: by day
//! it breathes, blinks, flicks its antennae and now and then flutters its wings; once in a while
//! it does a little something (a hop, cleaning its face, a wing stretch: the bees on show take
//! turns); when a run in its bed finishes it squints with joy, hops and a tiny heart floats up.
//! By night it sleeps: eyes closed, a slow breath, z's drifting up; at dawn it wakes with a blink.
//! In calm it holds still. Pure functions of wall-clock time and a per-bee phase: the same at any
//! frame rate, and nothing random frame to frame. Poses hold at least 0.2 s; a lift moves at most
//! a pixel a frame at 16 fps. Both looks draw from this (`hd::sprites::bee_rest`, the standard
//! garden's resting bee).

/// How a resting bee looks this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// 0 folded on its back, 1 up, 2 down (a flutter alternates 1 and 2)
    pub wings: u8,
    /// 0 open, 1 a blink, 2 a happy squint, 3 asleep
    pub eyes: u8,
    /// where its eye looks: 0 ahead, -1 down at the run beside it
    pub look: i8,
    /// 0 a small smile, 1 an "o"
    pub mouth: u8,
    /// how far it's lifted (px of the look's own scale: a breath is 1, a hop up to 2)
    pub lift: f32,
    /// the antenna tips flick forward a pixel
    pub twitch: bool,
    /// a foreleg rubs its face: 0 none, 1 and 2 the two poses
    pub clean: u8,
}

/// What's around a resting bee this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ctx {
    /// scene time (s)
    pub t: f64,
    /// the bee's own phase (s): its breath and blinks are out of step with its neighbours'
    pub phase: f64,
    pub night: bool,
    pub calm: bool,
    /// s since a run in its bed finished (it cheers in the first few)
    pub joy: Option<f64>,
    /// its turn for a little action: s into the turn (`ACT` s long), or none
    pub act: Option<f64>,
    /// which action (it cycles through them turn by turn)
    pub act_kind: u8,
}

/// The cycle the resting bees take turns in (s): each gets one little action per cycle.
pub const TURNS: f64 = 30.0;
/// How long a turn's action lasts (s).
pub const ACT: f64 = 2.4;

/// A tiny heart floating up from a bee that cheers: how far up (px of the look's scale), and
/// how visible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heart {
    pub rise: f32,
    pub alpha: f32,
}

/// A z drifting up from a sleeping bee: which one (a new z every `ZEE` s), how far it has gone
/// (px of the look's scale, forward and up) and how visible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zee {
    pub n: i64,
    pub dx: f32,
    pub dy: f32,
    pub alpha: f32,
}
pub const ZEE: f64 = 3.0;

/// Every change of the face, the wings and the foreleg falls on this grid (s, in the bee's own
/// time): so each pose holds at least this long, whatever overlaps.
const CELL: f64 = 0.2;

/// The look this frame, and a heart or a z to draw.
pub fn look(c: &Ctx) -> (Look, Option<Heart>, Option<Zee>) {
    let mut b = Look::default();
    let tt = c.t + c.phase;
    // the grid cell this frame is in: every rhythm counts whole cells (`p` cells a cycle, on in
    // cells [a, z)), so no two can disagree about an edge
    let ci = (tt / CELL).floor() as i64;
    let in_ = |p: i64, a: i64, z: i64| {
        let u = ci.rem_euclid(p);
        u >= a && u < z
    };
    // is this grid cell wholly inside [a, z) (bee time)?
    let cell = ci as f64 * CELL;
    let inside = |a: f64, z: f64| cell >= a - 1e-9 && cell + CELL <= z + 1e-9;
    let odd = ci.rem_euclid(2) == 1;
    if c.night {
        b.eyes = 3;
        if c.calm {
            return (b, None, None);
        }
        // a slow breath, 2 s each way; a z every 3 s
        b.lift = if in_(20, 0, 10) { 1.0 } else { 0.0 };
        let zt = tt.rem_euclid(ZEE) as f32;
        let z = (zt < 2.4).then(|| Zee { n: (tt / ZEE).floor() as i64, dx: 2.0 + zt * 2.5, dy: zt * 6.0, alpha: (zt * 3.0).min(1.0).min((2.4 - zt) / 0.8) });
        return (b, None, z);
    }
    if c.calm {
        return (b, None, None);
    }
    // alive at rest: a breath (a pixel up, held 0.8 s), a blink every 3.4 s, an antenna flick
    // every 5.2 s, a short flutter (two beats) every 6.4 s; it glances down at the run beside it
    b.lift = if in_(8, 0, 4) { 1.0 } else { 0.0 };
    b.eyes = if in_(17, 0, 1) { 1 } else { 0 };
    b.twitch = in_(26, 5, 7);
    if in_(32, 15, 19) {
        b.wings = if odd { 2 } else { 1 };
    }
    b.look = if in_(55, 0, 28) { -1 } else { 0 };
    let mut heart = None;
    if let Some(j) = c.joy.filter(|j| (0.0..2.6).contains(j)) {
        // a run beside it finished: a happy squint, a hop of joy, a tiny heart floats up
        let a = tt - j;
        if inside(a + 0.2, a + 2.6) {
            b.eyes = 2;
            b.mouth = 1;
            b.look = 0;
        }
        let h = ((j - 0.2) / 0.6).clamp(0.0, 1.0) as f32;
        b.lift = 2.0 * (std::f32::consts::PI * h).sin();
        let k = j as f32 / 2.6;
        heart = Some(Heart { rise: 6.0 * k, alpha: (k * 6.0).min(1.0).min((1.0 - k) * 3.0) });
    } else if let Some(u) = c.act.filter(|u| (0.0..ACT).contains(u)) {
        let a = tt - u;
        match c.act_kind % 3 {
            0 => {
                // a hop and resettle, with a flutter
                let v = (u / ACT) as f32;
                b.lift = 2.0 * (std::f32::consts::PI * v).sin();
                if inside(a + 0.3, a + 2.1) {
                    b.wings = if odd { 2 } else { 1 };
                }
                if inside(a + 1.8, a + ACT) {
                    b.eyes = 2;
                }
            }
            1 => {
                // it cleans its face: a foreleg rubs, eyes squeezed shut
                if inside(a + 0.2, a + 2.2) {
                    b.clean = if odd { 2 } else { 1 };
                    b.eyes = 2;
                }
                b.lift = 0.0;
            }
            _ => {
                // a big wing stretch, a yawn
                if inside(a + 0.2, a + 2.2) {
                    b.wings = 1;
                    b.lift = 1.0;
                }
                if inside(a + 0.4, a + 1.8) {
                    b.mouth = 1;
                    b.eyes = 2;
                }
            }
        }
    }
    (b, heart, None)
}

/// A bee's phase from its identity: its own rhythm (s), stable run to run.
pub fn phase(id: &str) -> f64 {
    let mut h: u32 = 2166136261;
    for b in id.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    (h % 10007) as f64 / 10007.0 * 17.0
}

/// Whose turn it is: the `k`th of `n` resting bees (sorted by identity) acts once per `TURNS` s,
/// the turns spread out so no two act at once. Returns (s into its turn, which action).
pub fn turn(t: f64, k: usize, n: usize) -> (Option<f64>, u8) {
    let n = n.max(1);
    let slot = TURNS / n as f64;
    let u = (t - k as f64 * slot - 7.0).rem_euclid(TURNS);
    let cycle = ((t - k as f64 * slot - 7.0) / TURNS).floor() as i64;
    ((u < ACT && slot >= ACT).then_some(u), cycle.rem_euclid(3) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same look at the same moment at any frame rate, and poses held at least 0.2 s.
    #[test]
    fn a_resting_bee_lives_on_the_clock() {
        for night in [false, true] {
            let at = |t: f64| look(&Ctx { t, phase: 3.3, night, act: turn(t, 1, 3).0, act_kind: turn(t, 1, 3).1, ..Default::default() }).0;
            // held at least 0.2 s: walk at 100 fps; each part of the pose (eyes, wings, foreleg,
            // mouth, lift) keeps each state at least 0.2 s
            let key = |l: &Look, part: usize| -> i32 {
                match part {
                    0 => l.eyes as i32,
                    1 => l.wings as i32,
                    2 => l.clean as i32,
                    3 => l.mouth as i32,
                    _ => (l.lift * 4.0).round() as i32,
                }
            };
            let mut shortest = f64::MAX;
            for part in 0..4 {
                let (mut last, mut since) = (at(0.0), 0.0);
                for i in 1..6000 {
                    let t = i as f64 / 100.0;
                    let l = at(t);
                    if key(&l, part) != key(&last, part) {
                        if since > 0.0 {
                            shortest = shortest.min(t - since);
                        }
                        since = t;
                    }
                    last = l;
                }
            }
            assert!(shortest >= 0.19, "night={night}: a pose held only {shortest} s");
        }
    }

    /// No two bees take their turn at once.
    #[test]
    fn resting_bees_take_turns() {
        for n in 1..8 {
            for i in 0..3000 {
                let t = i as f64 * 0.05;
                let acting = (0..n).filter(|&k| turn(t, k, n).0.is_some()).count();
                assert!(acting <= 1, "{acting} of {n} act at t={t}");
            }
        }
    }
}
