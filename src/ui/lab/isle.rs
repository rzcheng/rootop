// ================================================================ the Isle (one scene: machine + agents)
fn wppm(cv: &Canvas, p: &std::path::Path) { let mut out = format!("P6\n{} {}\n255\n", cv.w, cv.h).into_bytes(); out.extend(cv.px.iter().flat_map(|p| p.map(|v| v.clamp(0.0, 255.0) as u8))); std::fs::write(p, out).unwrap(); }
#[test]
#[ignore]
fn isle_bg_try() {
    for (hd, rows, hour) in [(false, 20, 13.0), (true, 20, 13.0), (true, 14, 22.5), (false, 14, 22.5)] {
        let mut g = crate::ui::hd::isle_bg::Garden::new(200, rows, hour, 1.0, hd);
        for i in 0..40 { g.frame(100.0 + i as f64 / 16.0, 4); }
        let gy = g.ground(); let cv = g.frame(102.5, 4);
        println!("bg hd={hd} rows={rows} size {}x{} ground {gy}", cv.w, cv.h);
        wppm(cv, &out_dir().join(format!("bg-{}-{rows}-{hour}.ppm", if hd { "hd" } else { "std" })));
    }
}
/// paste the garden canvas at the top of the scene
fn paste(s: &mut Sc, g: &Canvas, y0: i32) {
    let n = g.w.min(s.cv.w) as usize;
    for y in (-y0).max(0)..g.h.min(s.cv.h - y0) { let (a, b) = ((y * g.w) as usize, ((y + y0) * s.cv.w) as usize); s.cv.px[b..b + n].copy_from_slice(&g.px[a..a + n]); }
}
#[test]
#[ignore]
fn rw_lineup() {
    for k in [1, 2] {
        let mut s = Sc::new(120, 30, k, false, 100.0); s.top = 0; s.strip = 0;
        let mut g = crate::ui::hd::isle_bg::Garden::new(120, 14, 13.0, 1.0, k == 2);
        let cv = g.frame(100.0, 4); paste(&mut s, &cv, 0);
        s.r(0, 56, 240, 120, hx(0x1c2420));
        let kinds = [Kind::Marigold, Kind::Flytrap, Kind::Mushroom, Kind::Sundew];
        let poses = [STAND, Pz { la: 235, ra: -55, ..STAND }, Pz { gaze: 2, fl: (1, 2), la: 145, ra: 35, ..STAND }, Pz { sit: true, shut: true, ..STAND }, Pz { ra: -95, la: 130, ..STAND }];
        for (i, kd) in kinds.iter().enumerate() { for (j, pz) in poses.iter().enumerate() {
            let x = 12 + j as i32 * 16 + i as i32 * 0; let y = 76 + i as i32 * 15;
            doll(*kd, *pz, look_by(j as u32), k).blit(&mut s.cv, x * k, y * k, 1.0, &dye(NO_HUE), &Glim::PLAIN);
            let d2 = actor(*kd, *pz, k); d2.spr.blit_at(&mut s.cv, (110 + j as i32 * 26 + (i as i32 % 2) * 0) * k, (if i < 2 { 84 + i as i32 * 32 } else { 84 + (i as i32 - 2) * 32 }) * k, None, 1.0);
        } }
        s.write(&out_dir().join(format!("lineup-{k}.ppm")));
    }
}
include!("rw_lay.rs");
include!("rw_snug.rs");
include!("rw_play.rs");
include!("rw_art.rs");
include!("rw_light.rs");
include!("rw_earth.rs");
include!("rw_vault.rs");
include!("rw_kiln.rs");
include!("rw_still.rs");
include!("rw_cab.rs");
include!("rw_folk.rs");
include!("rw_signs.rs");
include!("rw_agents.rs");
include!("rw_slate.rs");
include!("rw_spring.rs");
include!("rw_duo.rs");
include!("rw_life.rs");
include!("rw_show.rs");
include!("rw_live.rs");
