//! Pictures to look at (ignored): the things an island gets, and the sky in motion.
use super::*;
use crate::ui::hd::rig;

fn png(cv: &Canvas, up: i32, path: &str) {
    let mut rgb = vec![];
    for y in 0..cv.h * up {
        for x in 0..cv.w * up {
            rgb.extend(cv.px[((y / up) * cv.w + x / up) as usize].map(|v| v.clamp(0.0, 255.0) as u8));
        }
    }
    crate::render::write_png(path, (cv.w * up) as usize, (cv.h * up) as usize, &rgb).unwrap();
}

/// `SKY_OUT=dir cargo test --release isles_sheet -- --ignored`: every project's island by how much
/// got done, whole and small.
#[test]
#[ignore]
fn isles_sheet() {
    let dir = std::env::var("SKY_OUT").unwrap();
    for (name, mini, s, hour) in [("full", false, 1.5f32, 13.0), ("mini", true, 0.9, 13.0), ("night", false, 1.5, 23.0)] {
        let days: &[u32] = if name == "night" { &[12, 48, 100] } else { &[0, 1, 3, 7, 13, 18, 26, 41, 64, 100] };
        let (cw, ch) = ((140.0 * s) as i32, (104.0 * s) as i32);
        let mut cv = Canvas::new(cw * days.len() as i32, ch * 8);
        let m = rig::rig(hour, 0.0, false);
        let l = Light::new(m, cv.w as f32, cv.h as f32 * 0.6);
        for y in 0..cv.h {
            for x in 0..cv.w {
                cv.set(x, y, mix(m.sky[1], m.sky[3], (y % ch) as f32 / ch as f32 * 0.8));
            }
        }
        for own in 0..8 {
            for (j, &done) in days.iter().enumerate() {
                let slot = Slot {
                    x: 0.0,
                    y: 0.0,
                    g: 1.0,
                    w: if mini { 34.0 } else { 50.0 },
                    d: if mini { 14.0 } else { 24.0 },
                    far: 0.0,
                    mini,
                    say: Say::Full,
                    cols: 24,
                };
                let form = Form { w: wide(&slot, done), d: slot.d, own, mini };
                let mut grown = [0.0; N];
                for (g, t) in grown.iter_mut().zip(&THINGS) {
                    *g = (t.from <= done) as i32 as f32;
                }
                let (ox, oy) = ((cw * j as i32 + cw / 2) as f32, ch as f32 * own as f32 + 58.0 * s);
                let mut b = Brush { cv: &mut cv, l: &l, s, ox, oy, t: 4.2, hue: hue(own as u8), far: 0.0, a: 1.0, lit: 1.0 };
                let now = Now { grown: &grown, work: 1.0, turn: 0.5, parcels: parcels(done) as f32, landed: 99.0 };
                b.beams(&form, &now);
                b.isle(&form, &grown);
                b.alive(&form, &now);
                if j == 3 {
                    b.lanterns(&form, 1.0 + own as f32 / 2.0, 99.0, false);
                }
                if j == 4 {
                    b.rain(&form, 1.0, 50.0);
                }
                for (i, job) in JOBS.into_iter().enumerate().take(j) {
                    let x = (-0.8 + 0.3 * i as f32) * form.w;
                    b.sub((x, form.gy(x, 0.95)), 1.0, |b| b.sprout(job, 1.0, i as i32 * 7 + own));
                }
            }
        }
        png(&cv, if mini { 2 } else { 1 }, &format!("{dir}/sheet-{name}.png"));
    }
}
