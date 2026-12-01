//! The Sky Garden's light rigs: one per time of day (night, dawn, day, dusk), blended over the
//! same 20 minutes around each boundary as the standard sky, and the CPU weather on top
//! (calm → busy → sweaty → on fire). Two-Tone's gradient map grades dawn and dusk at 30%.
//! From the concept's `hd3.LOOKS`, `hd5.LOOKS5` and `hd2.MOODS`.
use super::px::{Mood, Rgb, hx, mix};

const GRADE_DUSK: [Rgb; 5] = [hx(0x1e1c50), hx(0x4a2e72), hx(0xb4587a), hx(0xf2a070), hx(0xffdca6)];
const GRADE_DAWN: [Rgb; 5] = [hx(0x24285a), hx(0x54407e), hx(0xc07a92), hx(0xf6b88a), hx(0xffe6c4)];
const NO_GRADE: [Rgb; 5] = [hx(0x000000), hx(0x404040), hx(0x808080), hx(0xc0c0c0), hx(0xffffff)];

/// Sky Garden at golden hour (dusk): `LOOKS5["island"]`.
pub fn dusk() -> Mood {
    Mood {
        sky: [hx(0x283a7c), hx(0x6458a8), hx(0xe48c9c), hx(0xffd2a4)],
        key: hx(0xffc890),
        key_k: 1.35,
        amb: hx(0x6a70c4),
        amb_k: 0.62,
        haze: hx(0xf6c4b4),
        sun: (0.26, 0.8),
        bloom: 0.55,
        rays: 0.1,
        backlit: 0.9,
        mist: 0.0,
        night: 0.0,
        cloud_lit: hx(0xffe0c4),
        cloud_dark: hx(0x9a8ac8),
        grade: GRADE_DUSK,
        grade_k: 0.3,
        heat: 0.0,
        snow: 0.0,
    }
}

/// Morning: the golden rig's cooler, gentler sister (round 1's morning mist light), the sun
/// low on the other side of the sky.
pub fn dawn() -> Mood {
    Mood {
        sky: [hx(0x3c4a92), hx(0x8a86c6), hx(0xeab4bc), hx(0xffe2c6)],
        key: hx(0xffdcb4),
        key_k: 1.2,
        amb: hx(0x8a92d4),
        amb_k: 0.7,
        haze: hx(0xf2d8dc),
        sun: (0.62, 0.84),
        bloom: 0.45,
        rays: 0.08,
        backlit: 0.75,
        mist: 0.4,
        night: 0.0,
        cloud_lit: hx(0xfff0e4),
        cloud_dark: hx(0xa8a6d4),
        grade: GRADE_DAWN,
        grade_k: 0.3,
        heat: 0.0,
        snow: 0.0,
    }
}

/// Afternoon: `LOOKS5["island_day"]`.
pub fn day() -> Mood {
    Mood {
        sky: [hx(0x2f6fd0), hx(0x5a98e2), hx(0x9cc8f0), hx(0xdff0fb)],
        key: hx(0xfff1d6),
        key_k: 1.15,
        amb: hx(0x86a8e0),
        amb_k: 0.62,
        haze: hx(0xd2e6f6),
        sun: (0.3, 0.3),
        bloom: 0.18,
        rays: 0.0,
        backlit: 0.3,
        mist: 0.0,
        night: 0.0,
        cloud_lit: hx(0xffffff),
        cloud_dark: hx(0xa8bce0),
        grade: NO_GRADE,
        grade_k: 0.0,
        heat: 0.0,
        snow: 0.0,
    }
}

/// Moonlight: `LOOKS["island_night"]`.
pub fn night() -> Mood {
    Mood {
        sky: [hx(0x050818), hx(0x0e1838), hx(0x1c2c5c), hx(0x30406e)],
        key: hx(0xa6bcff),
        key_k: 0.5,
        amb: hx(0x23325e),
        amb_k: 0.62,
        haze: hx(0x2c3e6c),
        sun: (0.22, 0.28),
        bloom: 0.22,
        rays: 0.02,
        backlit: 0.35,
        mist: 0.0,
        night: 1.0,
        cloud_lit: hx(0x7a8ac4),
        cloud_dark: hx(0x222c58),
        grade: NO_GRADE,
        grade_k: 0.0,
        heat: 0.0,
        snow: 0.0,
    }
}

/// Sweaty: heat haze (`hd2.MOODS["sweaty"]`), blended over the hour's rig.
fn sweaty() -> Mood {
    Mood {
        sky: [hx(0xb8643a), hx(0xd88a52), hx(0xf2b878), hx(0xfbdcaa)],
        key: hx(0xffc88a),
        key_k: 1.35,
        amb: hx(0xa87868),
        amb_k: 0.7,
        haze: hx(0xf4cc9c),
        sun: (0.4, 0.3),
        bloom: 0.45,
        rays: 0.05,
        backlit: 0.5,
        mist: 0.35,
        night: 0.0,
        cloud_lit: hx(0xffe2b8),
        cloud_dark: hx(0xc89078),
        grade: NO_GRADE,
        grade_k: 0.0,
        heat: 2.0,
        snow: 0.0,
    }
}

/// On fire: the hellscape (`hd2.MOODS["fire"]`): a black sun, ember light from below, a sea of
/// embers under the island.
pub fn fire() -> Mood {
    Mood {
        sky: [hx(0x14060c), hx(0x3a0c14), hx(0x8a1c14), hx(0xd8501c)],
        key: hx(0xff7a2a),
        key_k: 1.25,
        amb: hx(0x3a1428),
        amb_k: 0.55,
        haze: hx(0x6a1c18),
        sun: (0.36, 0.3),
        bloom: 0.3,
        rays: 0.0,
        backlit: 1.0,
        mist: 0.0,
        night: 0.0,
        cloud_lit: hx(0xd8603a),
        cloud_dark: hx(0x2a0c14),
        grade: NO_GRADE,
        grade_k: 0.0,
        heat: 3.0,
        snow: 0.0,
    }
}

/// The phase weights at `hour` (night, dawn, day, dusk), crossfading over 20 minutes around
/// each boundary, as the standard sky does (`garden::phase_w`).
pub fn weights(hour: f64) -> [f32; 4] {
    let phase = |h: f64| -> usize {
        if (5.5..8.0).contains(&h) {
            1
        } else if (8.0..17.0).contains(&h) {
            2
        } else if (17.0..20.0).contains(&h) {
            3
        } else {
            0
        }
    };
    let bounds = [(5.5, 0usize, 1usize), (8.0, 1, 2), (17.0, 2, 3), (20.0, 3, 0)];
    let mut w = [0.0f32; 4];
    for (b, from, to) in bounds {
        let d = hour - b;
        if d.abs() < 1.0 / 6.0 {
            let k = ((d + 1.0 / 6.0) / (1.0 / 3.0)) as f32;
            w[from] = 1.0 - k;
            w[to] = k;
            return w;
        }
    }
    w[phase(hour)] = 1.0;
    w
}

/// The rig for an hour and a CPU strain level (`heat` 0..3, eased). The key light drifts across
/// the sky through each phase (a little; the layer is rebuilt as it moves).
pub fn rig(hour: f64, heat: f32, snow: bool) -> Mood {
    let w = weights(hour);
    let mut rigs = [night(), dawn(), day(), dusk()];
    // the sun's slow drift within its phase
    let within = |a: f64, b: f64| (((hour - a) / (b - a)).clamp(0.0, 1.0)) as f32;
    rigs[1].sun.0 = 0.66 - 0.08 * within(5.5, 8.0);
    rigs[1].sun.1 = 0.9 - 0.12 * within(5.5, 8.0);
    rigs[2].sun.0 = 0.5 - 0.22 * within(8.0, 17.0);
    rigs[3].sun.0 = 0.3 - 0.08 * within(17.0, 20.0);
    rigs[3].sun.1 = 0.72 + 0.14 * within(17.0, 20.0);
    // the moon crosses the night (20:00 to 05:30, over midnight)
    let hn = if hour < 12.0 { hour + 24.0 } else { hour };
    rigs[0].sun.0 = 0.16 + 0.12 * (((hn - 20.0) / 9.5).clamp(0.0, 1.0)) as f32;
    // blend the phases (at most two weigh in at once)
    let mut idx: Vec<usize> = (0..4).filter(|&i| w[i] > 0.0).collect();
    idx.sort_by(|a, b| w[*b].total_cmp(&w[*a]));
    let mut m = rigs[idx[0]];
    if idx.len() > 1 {
        let (a, b) = (idx[0], idx[1]);
        m = rigs[a].lerp(&rigs[b], w[b] / (w[a] + w[b]));
    }
    // the weather: sweaty leans the light hot, on fire takes it over
    let heat = heat.clamp(0.0, 3.0);
    if heat > 1.0 {
        let k = (heat - 1.0).min(1.0) * if m.night() { 0.35 } else { 0.55 };
        let s = sweaty();
        let keep_sun = m.sun;
        m = m.lerp(&s, k);
        m.sun = keep_sun;
        m.heat = heat.min(2.0);
    } else {
        m.heat = heat;
    }
    if heat > 2.0 {
        let k = (heat - 2.0).min(1.0);
        let f = fire();
        m = m.lerp(&f, k);
        m.heat = heat;
    }
    m.snow = if snow && heat < 2.5 { 1.0 } else { 0.0 };
    m
}

/// A colour on the grade's ramp for a luminance (Two-Tone's gradient map).
pub fn grade_at(ramp: &[Rgb; 5], v: f32) -> Rgb {
    let v = (v * 1.05).clamp(0.0, 1.0);
    let n = ramp.len() - 1;
    let i = ((v * n as f32) as usize).min(n - 1);
    mix(ramp[i], ramp[i + 1], v * n as f32 - i as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_phases_crossfade_and_always_sum_to_one() {
        let mut h = 0.0;
        while h < 24.0 {
            let w = weights(h);
            assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-4, "{h}: {w:?}");
            h += 0.01;
        }
        // a minute either side of a boundary: no jump in the blended rig
        let a = rig(16.99, 1.0, false);
        let b = rig(17.01, 1.0, false);
        assert!((a.sky[0][0] - b.sky[0][0]).abs() < 8.0);
    }

    #[test]
    fn dawn_and_dusk_are_graded_and_day_is_not() {
        assert!((rig(18.5, 0.0, false).grade_k - 0.3).abs() < 1e-4);
        assert!((rig(6.5, 0.0, false).grade_k - 0.3).abs() < 1e-4);
        assert_eq!(rig(12.0, 0.0, false).grade_k, 0.0);
        assert!(rig(23.0, 0.0, false).night());
    }
}
