const SCENES: [(&str, fn(&mut Sc, &[Ses])); 4] = [("a-stillhouse", scene_a), ("b-crossbar", scene_b), ("c-rootlab", scene_c), ("d-airship", scene_d)];

fn find<'a>(l: &'a [Ses], id: &str) -> Option<&'a Ses> { l.iter().find(|s| s.id == id) }

// wall palettes: dark, low contrast, one hue a project
const W_TEAL: [Rgb; 3] = [hx(0x1c2a2c), hx(0x17221f), hx(0x121a19)];
const W_PLUM: [Rgb; 3] = [hx(0x2c2336), hx(0x241c2c), hx(0x1b1622)];
const W_UMBER: [Rgb; 3] = [hx(0x32261c), hx(0x291f18), hx(0x201813)];
const W_SLATE: [Rgb; 3] = [hx(0x1e2836), hx(0x18202c), hx(0x131a23)];
const W_OLIVE: [Rgb; 3] = [hx(0x262c1c), hx(0x1f2418), hx(0x181c13)];
const W_IRON: [Rgb; 3] = [hx(0x172020), hx(0x131b1b), hx(0x101716)];
const SEAM: Rgb = hx(0x0c1110);

impl Sc {
    fn room(&mut self, x0: i32, y0: i32, x1: i32, fy: i32, tones: [Rgb; 3], style: i32) {
        match style { 0 => self.plates(x0, y0, x1, fy, tones, SEAM, (24, 10), true), 1 => self.planks(x0, y0, x1, fy, tones, SEAM, 8), _ => self.bricks(x0, y0, x1, fy, tones, SEAM) }
        // wainscot, ceiling beam, side posts
        self.r(x0, fy - 4, x1, fy, mix(tones[2], INK, 0.45));
        self.r(x0, fy - 4, x1, fy - 3, mix(tones[0], WHITE, 0.06));
        self.r(x0, y0, x1, y0 + 3, hx(0x22302f)); self.r(x0, y0 + 2, x1, y0 + 3, hx(0x3a4c48));
        self.r(x0, y0, x0 + 2, fy, hx(0x1a2422)); self.r(x1 - 2, y0, x1, fy, hx(0x0f1514));
    }
    /// shelf with little bottles, a wall decoration
    fn shelf(&mut self, x0: i32, x1: i32, y: i32) {
        self.r(x0, y, x1, y + 1, WOOD[2]); self.r(x0, y + 1, x1, y + 2, WOOD[0]);
        let mut x = x0 + 2; let mut i = 0;
        while x < x1 - 3 {
            let h = 3 + (hsh(x, y) * 4.0) as i32; let w = 2 + (hsh(x, 8) * 2.0) as i32;
            let c = [hx(0x3a5a52), hx(0x5a4030), hx(0x3a4a6a), hx(0x5a5a38)][(hsh(x, 3) * 4.0) as usize % 4];
            self.r(x, y - h, x + w, y, c); self.r(x, y - h, x + 1, y, mix(c, WHITE, 0.2));
            x += w + 1 + (hsh(x, 5) * 3.0) as i32; i += 1;
        }
    }
    fn window(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let k = self.k;
        let (a, b) = if self.night { (hx(0x101c40), hx(0x24345e)) } else { (hx(0x6fb4e0), hx(0xc8e6f4)) };
        for y in y0 * k..y1 * k { let u = (y - y0 * k) as f32 / ((y1 - y0) * k) as f32; let c = mix(a, b, (u * 4.0).floor() / 4.0); for x in x0 * k..x1 * k { self.cv.set(x, y, c); } }
        if self.night { for i in 0..5 { let (x, y) = (x0 * k + (hsh(i, x0) * ((x1 - x0) * k) as f32) as i32, y0 * k + (hsh(i, y0 + 3) * ((y1 - y0) * k) as f32) as i32); self.cv.set(x, y, hx(0xc8d0f0)); } }
        let f = hx(0x3a4a44);
        self.r(x0 - 1, y0 - 1, x1 + 1, y0, f); self.r(x0 - 1, y1, x1 + 1, y1 + 1, hx(0x55685f)); self.r(x0 - 1, y0, x0, y1, f); self.r(x1, y0, x1 + 1, y1, f);
        let mut x = x0 + 8; while x < x1 - 2 { self.r(x, y0, x + 1, y1, f); x += 9; }
    }
    /// the day's flask with its usual line and the drops
    fn flask(&mut self, cx: i32, ybot: i32, r: i32, neck: i32, f: f32, drip: bool) -> (i32, i32) {
        let k = self.k;
        let (top, level) = big_flask(&mut self.cv, k, ((cx * k) as f32, ybot * k, (r * k) as f32, (8 * k) as f32, (neck * k) as f32), f, 1.0);
        if drip { let hw = (((r * k) as f32 - 1.0).powi(2) - (level as f32 + 0.5 - (ybot - r) as f32 * k as f32).powi(2)).max(1.0).sqrt() as i32 - 1; drops(&mut self.cv, k, (cx * k, top, level, hw), self.t * 2.2, 0.45); }
        // usual mark: a leaf line
        let ym = ybot * k - (((2 * r + neck) * k) as f32 * 0.5) as i32;
        let hw = (((r * k) as f32).powi(2) - (ym as f32 - ((ybot - r) * k) as f32).powi(2)).max(1.0).sqrt() as i32;
        for x in cx * k - hw..cx * k + hw { if x.rem_euclid(3 * k) < 2 * k { self.cv.blend(x, ym, hx(0x8acb4a), 0.75); } }
        for i in 0..4 * k { self.cv.set(cx * k + hw + i, ym, hx(0x8acb4a)); }
        (top / k, level / k)
    }
    /// this many gold coins etc. not used
    fn week(&mut self, x0: i32, ybot: i32, w: i32, h: i32, gap: i32) {
        for (i, f) in [0.38f32, 0.62, 0.48, 0.93, 0.55, 0.66, 0.76].iter().enumerate() {
            let x = x0 + i as i32 * (w + gap);
            self.vial(x, ybot, w, h, *f, i == 6, if i == 3 { Some(PETAL) } else { None });
        }
    }
}
const DAYS: [&str; 7] = ["F", "S", "S", "M", "T", "W", "T"];

// =============================================================== A · the stillhouse
fn scene_a(s: &mut Sc, l: &[Ses]) {
    let k = s.k;
    s.sky(18, (356, 8));
    if !s.night { s.cloud(70, 8, 1.0, 0.9); s.cloud(280, 6, 0.8, 0.8); }
    // glass roof over both wings
    for (x0, x1) in [(4, 160), (240, 396)] {
        for y in 8..16 { let ins = (16 - y) / 2; s.ra(x0 + ins, y, x1 - ins, y + 1, hx(0x9ad0d8), if s.night { 0.16 } else { 0.35 }); }
        s.r(x0 + 4, 8, x1 - 4, 9, hx(0x4a6a64)); let mut x = x0 + 6; while x < x1 - 4 { s.r(x, 8, x + 1, 16, hx(0x35504b)); x += 13; }
        s.r(x0, 15, x1, 16, hx(0x55776f));
    }
    // ground
    for y in 172..180 { for x in 0..400 { let c = if y == 172 { hx(0x4a7a34) } else if y == 173 { hx(0x33552a) } else if hsh(x / 3, y) > 0.8 { hx(0x4a3826) } else { hx(0x38291c) }; s.r(x, y, x + 1, y + 1, c); } }
    // outer walls: sky shows at the two edges
    let sky = if s.night { hx(0x30406e) } else { hx(0xcfe4f2) };
    for x in [(0, 4), (396, 400)] { s.r(x.0, 16, x.1, 172, sky); }
    let f3 = 64; let f2 = 116; let f1 = 168;
    // the wings
    s.room(4, 16, 160, f3, W_SLATE, 0);          // archive
    s.room(240, 16, 396, f3, W_IRON, 0);         // control
    s.room(4, 68, 104, f2, W_PLUM, 1);           // demo-lab
    s.room(106, 68, 160, f2, W_OLIVE, 2);        // meeting room
    s.room(240, 68, 344, f2, W_TEAL, 0);         // web-app
    s.room(346, 68, 396, f2, W_OLIVE, 1);        // conservatory
    s.room(4, 120, 80, f1, W_UMBER, 2);          // api-server
    s.room(82, 120, 160, f1, W_TEAL, 1);         // docs-site
    s.room(240, 120, 396, f1, W_IRON, 0);        // vault
    for (x0, x1) in [(4, 160), (240, 396)] { for y in [f3, f2, f1] { s.slab(x0 - 2, y, x1 + 2, 4); } }
    // the still shaft
    s.bricks(160, 4, 240, 172, [hx(0x1d1917), hx(0x191513), hx(0x151210)], hx(0x0d0b0a));
    for x in [160, 237] { s.r(x, 4, x + 3, 172, hx(0x2c3a37)); s.r(x, 4, x + 1, 172, hx(0x47605a)); }
    for y in (10..172).step_by(8) { s.r(161, y, 162, y + 1, hx(0x6a8078)); s.r(238, y, 239, y + 1, hx(0x6a8078)); }
    // column with 24 hour trays
    for y in 6..82 { for x in 190 * k..210 * k { let u = (x - 190 * k) as f32 / (20 * k) as f32; let c = if u < 0.12 { COPPER[2] } else if u < 0.3 { COPPER[3] } else if u < 0.7 { COPPER[2] } else if u < 0.88 { COPPER[1] } else { COPPER[0] };
        for j in 0..k { s.cv.set(x, y * k + j, mix(c, hx(0x3a2416), 0.35)); } } }
    let hours = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.3, 0.55, 0.8, 0.9, 0.6, 0.35, 0.7, 1.0, 0.85, 0.6, 0.3, 0.2, 0.45, 0.7, 0.5, 0.0, 0.0f32];
    for (i, h) in hours.iter().enumerate() { let y = 9 + i as i32 * 3; s.r(194, y, 206, y + 2, if *h > 0.0 { mix(hx(0x2a1a10), GOLD[2], 0.25 + 0.75 * h) } else { hx(0x1a1210) }); s.r(194, y, 206, y + 1, if *h > 0.0 { mix(hx(0x3a2414), GOLD[3], 0.2 + 0.7 * h) } else { hx(0x231815) }); }
    for y in [6, 80] { s.r(187, y, 213, y + 2, BRASS[2]); s.r(187, y, 213, y + 1, BRASS[3]); }
    s.r(196, 0, 204, 6, COPPER[1]); s.r(196, 0, 198, 6, COPPER[3]);
    s.tp(218, 10, "00", FAINT, 0.5); s.tp(218, 44, "12", FAINT, 0.5); s.tp(218, 70, "23h", FAINT, 0.5);
    // mains into the shaft
    for (fy, on_l, on_r) in [(f2, true, true), (f1, true, false)] {
        let p = fy - 38;
        s.main_h(8, if p < 90 { 190 } else { 186 }, p); s.main_h(if p < 90 { 210 } else { 214 }, 394, p);
        s.flow_h(8, 186, p, 0, if on_l { 186 } else { 0 }, 1.0);
        s.flow_h(214, 394, p, 0, if on_r { 340 } else { 0 }, -1.0);
    }
    // flask and tally tube
    s.glow(200.0, 134.0, 62.0, hx(0xffc860), 0.10);
    let (_, lvl) = s.flask(200, 168, 34, 12, 0.62, true);
    s.main_v(199, 82, 90, 1.0);
    s.tb(188, 128, "2.2M today", TXT, 0.55); s.tb(192, 132, "≈$14.75", hx(0xffe0a0), 0.55);
    let _ = lvl;
    s.slab(158, 168, 242, 4);
    // tally tube: each agent's share, stacked
    let mut y = 164; for (n, sh) in [("claude", 40), ("codex", 8), ("gemini", 5), ("chatgpt", 3)] { let c = accent(n); s.r(165, y - sh, 169, y, c); s.r(165, y - sh, 166, y, mix(c, WHITE, 0.35)); y -= sh; }
    for j in [164, 169] { s.r(j, 104, j + 1, 165, GLASS_MID); } s.r(163, 103, 171, 104, BRASS[2]); s.r(163, 165, 171, 167, BRASS[1]);
    // bells: one per seat, the waiting one rings
    s.r(166, 22, 186, 23, WOOD[2]); for (i, r) in [false, true, false].iter().enumerate() { s.bell(169 + i as i32 * 8, 23, *r); }
    s.tp(163, 40, "! 7be204", AMBER, 0.7);
    // ---- F3 left: the archive (the week)
    s.tp(8, 20, "ARCHIVE  this week 12.7M ≈$84", SEC, 0.6);
    s.r(12, 56, 124, 58, WOOD[2]); s.r(12, 58, 124, 59, WOOD[0]);
    s.week(16, 56, 11, 28, 5);
    for i in 0..7 { s.tp(20 + i * 16, 60, DAYS[i as usize], if i == 6 { HONEY_T } else { DIM_T }, 0.0); }
    s.shelf(130, 156, 36); s.shelf(130, 156, 52); s.pot(143, 64, 1);
    for i in 0..20 { let x = 10 + i * 6; let c = [PETAL, hx(0x6aa0e8), hx(0x7ad46a), HONEY_T][i as usize % 4]; s.r(x, 25, x + 3, 26, c); s.r(x, 26, x + 2, 27, c); s.r(x + 1, 27, x + 2, 28, mix(c, INK, 0.3)); s.r(x - 2, 24, x + 5, 25, hx(0x4a4436)); }
    s.tp(130, 24, "✿ 41 days", PETAL, 0.6);
    // ---- F3 right: control room (hours heatmap, cache, week)
    s.tp(244, 20, "CONTROL  when you work", SEC, 0.6);
    s.r(246, 28, 346, 60, hx(0x0d1413)); s.r(245, 27, 347, 28, BRASS[1]); s.r(245, 60, 347, 61, BRASS[0]);
    for d in 0..7 { for h in 0..24 { let v = (hours[h as usize] * (0.4 + 0.8 * hsh(d, h))).min(1.0); let c = if v > 0.02 { mix(hx(0x2a2012), GOLD[2], v) } else { hx(0x161d1b) }; s.r(248 + h * 4, 30 + d * 4, 251 + h * 4, 33 + d * 4, c); } }
    { let (x, y, r) = ((368 * k) as f32, (42 * k) as f32, (11 * k) as f32); lab::gauge::gauge(&mut s.cv, k, (x, y, r), 0.94, None, 0.0, 1.0); }
    s.tp(356, 56, "cache 94%", MINT, 0.6);
    // ---- rooms
    let o = OPT;
    let seat = |s: &mut Sc, x: i32, fy: i32, id: Option<&str>| { let p = fy - 38; let st = id.and_then(|i| find(l, i)); s.station(x, fy, p, st, o); if let Some(q) = st { s.label(x + 2, fy, q, 0.35); } };
    s.shelf(8, 40, f2 - 26); s.shelf(52, 98, f2 - 26);
    s.tp(8, 72, "demo-lab  27k/m", mix(hx(0xb9a0d8), WHITE, 0.3), 0.6);
    seat(s, 8, f2, Some("a3f9c1")); seat(s, 40, f2, Some("9e2b55")); seat(s, 72, f2, Some("d06a47"));
    // meeting room: the table and the lead's interns, glass wall to the lead
    s.r(104, 71, 106, f2, hx(0x3a5468)); s.r(104, 71, 105, f2, hx(0x6f93b5));
    s.tp(110, 72, "MEETING  3 subagents", hx(0xd8e0b8), 0.6);
    s.r(115, 84, 151, 100, hx(0x1e2a26)); s.r(114, 83, 152, 84, WOOD[3]); s.r(114, 100, 152, 101, WOOD[1]); s.r(114, 84, 115, 100, WOOD[2]); s.r(151, 84, 152, 100, WOOD[1]);
    for (i, h) in [4, 7, 9].iter().enumerate() { let x = 120 + i as i32 * 11; s.r(x, 98 - h, x + 6, 98, GOLD[2]); s.r(x, 98 - h, x + 2, 98, GOLD[3]); }
    for i in 0..3 { s.intern(119 + i * 14, 109, Kind::Marigold, i == 1); }
    s.r(110, 109, 157, 111, WOOD[3]); s.r(110, 111, 157, 112, WOOD[1]); s.r(114, 112, 116, f2, WOOD[0]); s.r(151, 112, 153, f2, WOOD[0]);
    for i in 0..3 { s.tp(116 + i * 14, f2, ["31k", "52k", "68k"][i as usize], HONEY_T, 0.35); }
    s.tp(244, 72, "web-app  11k/m", hx(0xa8d8cc), 0.6);
    s.window(262, 84, 276, 98); s.window(294, 84, 308, 98); s.window(326, 84, 340, 98);
    seat(s, 246, f2, Some("01a211")); seat(s, 278, f2, Some("7be204")); seat(s, 310, f2, Some("e2c063"));
    s.tp(350, 72, "CONSERVATORY", SEC, 0.6); s.window(352, 82, 391, 106); s.r(350, 94, 393, 95, WOOD[2]); for i in 0..4 { s.pot(356 + i * 10, 94, i + 2); s.pot(356 + i * 10, f2, i + 1); }
    s.tp(8, 124, "api-server  5.4k/m", hx(0xe0c0a0), 0.6); s.window(30, 136, 50, 150);
    seat(s, 9, f1, Some("4c2e19")); seat(s, 45, f1, Some("5f80aa"));
    s.tp(86, 124, "docs-site  1.2k/m", hx(0xa8d8cc), 0.6); s.shelf(90, 110, 148); s.shelf(130, 156, 148);
    seat(s, 88, f1, Some("c41d07")); seat(s, 122, f1, Some("b7719e"));
    s.tp(244, 124, "VAULT  30 days by agent", SEC, 0.6);
    for (i, (n, f)) in [("claude 61M", 0.86f32), ("codex 9.2M", 0.4), ("gemini 4.1M", 0.25), ("chatgpt 1.8M", 0.15)].iter().enumerate() { let x = 244 + i as i32 * 38; tank(&mut s.cv, k, (x * k, 34 * k, 132 * k, f1 * k, 156 * k), 7, (((x + 22) * k) as f32, (146 * k) as f32, -60.0 + 40.0 * i as f32), *f); s.r(x + 3, 142, x + 8, 166, BRASS[1]); s.r(x + 4, 143, x + 7, 165, hx(0x12181a)); let gt = 165 - (f * 22.0) as i32; s.r(x + 4, gt, x + 7, 165, GOLD[2]); s.r(x + 4, gt, x + 5, 165, GOLD[3]); s.tp(x + 4, f1, n, SEC, 0.3); }
}

// =============================================================== B · the crossbar
fn scene_b(s: &mut Sc, l: &[Ses]) {
    let k = s.k;
    let w = 400; let gal = 96;
    s.plates(0, 0, w, gal, [hx(0x1a2424), hx(0x161f1f), hx(0x121a1a)], SEAM, (24, 10), true);
    // tall windows with the sky, between machines
    for x in [58, 112, 266, 320] { s.window(x, 14, x + 18, 58); }
    s.r(0, 0, w, 3, TANK[1]); s.r(0, 2, w, 3, TANK[3]);
    s.main_h(20, 188, 6); s.main_h(212, 392, 6);
    s.flow_h(20, 188, 6, 0, 200, 1.0); s.flow_h(212, 392, 6, 200, 400, -1.0);
    for (x, _) in [(186, 0), (212, 0)] { s.main_v(x, 8, 14, 0.0); }
    s.r(186, 12, 214, 15, COPPER[1]); s.r(186, 12, 214, 13, COPPER[3]); s.main_v(199, 15, 20, 0.0);
    // gallery floor
    s.slab(0, gal, w, 4);
    for x in (0..w).step_by(6) { if (x / 6) % 2 == 0 { s.r(x, gal + 1, x + 3, gal + 2, hx(0x6a5226)); } }
    let mach = [(28, Ac::Think), (80, Ac::Read), (134, Ac::Write), (272, Ac::Run), (320, Ac::Web), (372, Ac::Deleg)];
    let count = |a: Ac| l.iter().filter(|q| q.act == Act::Work && q.ac == a).count();
    for (cx, a) in mach {
        let on = count(a) > 0;
        if on { s.glow(cx as f32, 60.0, 34.0, hx(0xffd68a), 0.10); }
        // plinth and output riser to the main
        s.r(cx - 22, gal - 4, cx + 22, gal, STEEL[1]); s.r(cx - 22, gal - 4, cx + 22, gal - 3, STEEL[3]);
        let (px, pt) = match a { Ac::Think => (cx - 1, 26), Ac::Read => (cx - 3, 30), Ac::Write => (cx - 2, 26), Ac::Run => (cx + 14, 28), Ac::Web => (cx + 12, 50), _ => (cx - 1, 31) };
        s.main_v(px, 9, pt, if on { -1.0 } else { 0.0 });
        machine(s, cx, gal - 4, a, on);
        let nm = match a { Ac::Think => "THINKING", Ac::Read => "READING", Ac::Write => "WRITING", Ac::Run => "RUNNING", Ac::Web => "WEB", _ => "DELEGATING" };
        s.tp(cx - 20, gal, &format!("{nm} {}", count(a)), if on { HONEY_T } else { DIM_T }, 0.6);
    }
    // the flask on its plinth
    s.glow(200.0, 56.0, 50.0, hx(0xffc860), 0.10);
    s.flask(200, 90, 32, 8, 0.62, true);
    s.r(172, 90, 228, 96, hx(0x2a2420)); s.r(172, 90, 228, 91, BRASS[2]);
    s.tb(190, 56, "2.2M today", TXT, 0.55); s.tb(192, 60, "≈$14.75", hx(0xffe0a0), 0.55);
    s.tp(232, 48, "usual", hx(0x8acb4a), 0.5);
    // the crossbar panel
    s.plates(0, 100, w, 134, [hx(0x10181a), hx(0x0f1618), hx(0x0e1516)], hx(0x0b1011), (40, 34), false);
    let rails = [(Ac::Think, "thinking"), (Ac::Read, "reading"), (Ac::Write, "writing"), (Ac::Run, "running"), (Ac::Web, "web"), (Ac::Deleg, "delegating"), (Ac::None, "direct")];
    let ry = |i: i32| 102 + i * 4;
    let bx = |i: i32| 24 + i * 33;
    let nodex = |i: i32| bx(i) + 15 + 3 + 2;
    for (i, (a, nm)) in rails.iter().enumerate() {
        let y = ry(i as i32); let on = l.iter().any(|q| q.act == Act::Work && q.ac == *a);
        s.tp(2, y, nm, if on { HONEY_T } else { FAINT }, 0.0);
        tube_h(&mut s.cv, k, (26 * k, 396 * k), y * k);
        // the riser from the rail up to its machine (or straight to the flask's plinth)
        let mx = mach.iter().find(|m| m.1 == *a).map_or(200, |m| m.0);
        tube_v(&mut s.cv, k, mx * k, (y * k, 100 * k));
    }
    // YOU rail
    let yy = ry(7);
    let wait = l.iter().any(|q| q.act == Act::Wait);
    s.tp(2, yy, "you", if wait { AMBER } else { FAINT }, 0.0);
    s.q(26 * k, yy * k - 1, 396 * k, yy * k + k, if wait { mix(AMBER, INK, 0.35) } else { hx(0x2a2418) });
    // gold along the rails
    for (i, q) in l.iter().enumerate() {
        let nx = nodex(i as i32) + if q.agent == "chatgpt" { 11 } else { 0 };
        if q.act == Act::Work {
            let ri = rails.iter().position(|r| r.0 == q.ac).unwrap() as i32; let y = ry(ri);
            let mx = mach.iter().find(|m| m.1 == q.ac).map_or(200, |m| m.0);
            // lit run
            let (a, b) = (nx.min(mx), nx.max(mx));
            for x in a * k..b * k { let u = ((x as f64 / k as f64) * if mx > nx { 1.0 } else { -1.0 } - s.t * 8.0).rem_euclid(9.0); s.cv.blend(x, y * k, GOLD[1], 0.55); if u < 3.0 { s.cv.set(x, y * k, GOLD[2]); if k == 2 { s.cv.set(x, y * k + 1, GOLD[1]); } } }
            for yv in 100 * k..y * k { let u = (yv as f64 / k as f64 + s.t * 8.0).rem_euclid(8.0); s.cv.blend(mx * k, yv, GOLD[1], 0.5); if u < 3.0 { s.cv.set(mx * k, yv, GOLD[2]); } }
        }
    }
    // benches below: floor
    s.plates(0, 134, w, 172, [hx(0x141c1c), hx(0x111818), hx(0x0e1414)], SEAM, (24, 10), false);
    s.slab(0, 172, w, 8);
    for x in 0..w { if (x / 3) % 2 == 0 { s.r(x, 173, x + 1, 174, hx(0x6a5226)); } }
    for i in 0..11 {
        let st = l.get(i as usize);
        // riser through the crossbar
        s.station(bx(i), 172, 100, st, Opt { lamp: false, riser: true, junction: false, vh: 13 });
        if let Some(q) = st { let nx = nodex(i) + if q.agent == "chatgpt" { 11 } else { 0 };
            for (ri, r) in rails.iter().enumerate() { let y = ry(ri as i32); let lit = q.act == Act::Work && q.ac == r.0;
                if lit { s.glow(nx as f32, y as f32, 6.0, hx(0xffc860), 0.35); s.ell(nx as f32 + 0.3, y as f32 + 0.3, 2.6, 2.6, &|nx, ny, d, _, _| Some(if d > 0.7 { BRASS[3] } else if nx + ny < -0.2 { GOLD[3] } else { GOLD[2] })); }
                else { s.ell(nx as f32 + 0.3, y as f32 + 0.3, 1.4, 1.4, &|_, _, d, _, _| Some(if d > 0.6 { STEEL[0] } else { hx(0x16202a) })); } }
            if q.act == Act::Wait { s.glow(nx as f32, yy as f32, 7.0, AMBER, 0.4); s.ell(nx as f32 + 0.3, yy as f32 + 0.3, 2.8, 2.8, &|nx, ny, d, _, _| Some(if d > 0.7 { hx(0xffe0a0) } else { AMBER })); s.r(0, 0, 0, 0, INK); }
            s.label(bx(i) + 2, 172, q, 0.55);
            s.tp(bx(i) + 2, 176, q.project, DIM_T, 0.55);
        }
    }
    s.bell(391, 133, wait); if wait { s.tp(384, 148, "7be204", AMBER, 0.6); }
}

/// the six activity machines, standing on y (centre cx), about 44 wide and 80 tall
fn machine(s: &mut Sc, cx: i32, y: i32, a: Ac, on: bool) {
    let k = s.k; let kf = k as f32;
    let t = s.t;
    let gl = if on { 1.0 } else { 0.0 };
    match a {
        Ac::Think => { // a think tank: a glass dome of slow bubbles round a glowing root-brain
            s.r(cx - 16, y - 12, cx + 16, y, STEEL[1]); s.r(cx - 16, y - 12, cx + 16, y - 11, STEEL[3]); for i in 0..4 { s.r(cx - 12 + i * 8, y - 8, cx - 8 + i * 8, y - 4, STEEL[0]); }
            s.ell(cx as f32, (y - 36) as f32, 17.0, 26.0, &|nx, ny, d, _, _| Some(if d > 0.93 { if nx + ny < -0.2 { GLASS_LIT } else { GLASS_DARK } } else { mix(hx(0x1a3440), hx(0x12222c), (ny + 1.0) / 2.0) }));
            for (i, (ox, oy, r)) in [(-5.0, -38.0, 6.0), (5.0, -38.0, 6.0), (-6.0, -30.0, 5.0), (6.0, -30.0, 5.0), (0.0, -44.0, 5.0), (0.0, -33.0, 6.0)].iter().enumerate() { let c = if on { [hx(0xb060c0), hx(0xd080d8), hx(0x8a4aa0)] } else { [hx(0x4a3a5a), hx(0x5a4a6a), hx(0x3a2e48)] }; s.ell(cx as f32 + ox, y as f32 + oy, *r, *r, &|nx, ny, d, _, _| Some(if nx + ny < -0.6 { c[1] } else if d > 0.75 && nx + ny > 0.3 { c[2] } else { c[0] })); let _ = i; }
            s.r(cx - 1, y - 28, cx + 1, y - 12, if on { hx(0x8a4aa0) } else { hx(0x3a2e48) });
            for i in 0..7 { let u = ((t * 0.3 + hsh(i, 4) as f64).fract()) as f32; let (x, yy) = (cx as f32 - 11.0 + hsh(i, 1) * 22.0, (y - 16) as f32 - u * 40.0); if on { s.ell(x, yy, 1.2, 1.2, &|_, _, d, _, _| Some(hx(0xbfe8f0))); } }
            s.r(cx - 18, y - 14, cx + 18, y - 12, BRASS[2]); s.r(cx - 18, y - 14, cx + 18, y - 13, BRASS[3]);
            s.r(cx - 4, y - 66, cx + 4, y - 62, BRASS[1]);
        }
        Ac::Read => { // a card catalogue with a big brass magnifier
            s.r(cx - 18, y - 62, cx + 14, y, WOOD[1]); s.r(cx - 18, y - 62, cx + 14, y - 60, WOOD[3]); s.r(cx - 18, y - 62, cx - 17, y, WOOD[3]);
            for r in 0..7 { for c in 0..3 { let (x, yy) = (cx - 16 + c * 10, y - 57 + r * 8); s.r(x, yy, x + 8, yy + 6, WOOD[2]); s.r(x, yy, x + 8, yy + 1, WOOD[3]); s.r(x + 3, yy + 3, x + 5, yy + 4, BRASS[2]); if on && r == 2 && c == 1 { s.r(x - 1, yy - 1, x + 9, yy + 7, WOOD[3]); s.r(x, yy - 3, x + 8, yy + 1, hx(0xeae2cc)); s.r(x + 1, yy - 2, x + 7, yy - 1, hx(0xb8a888)); } } }
            s.r(cx + 15, y - 40, cx + 17, y, BRASS[1]);
            s.ell(cx as f32 + 10.0, (y - 46) as f32, 11.0, 11.0, &|nx, ny, d, _, _| if d > 0.84 { Some(if nx + ny < 0.0 { BRASS[3] } else { BRASS[1] }) } else if on { Some(mix(hx(0x8ab8d8), hx(0x3a5a70), (nx + ny + 1.4) / 2.8)) } else { Some(hx(0x26343c)) });
            if on { for j in 0..3 { s.r(cx + 4, y - 50 + j * 4, cx + 16, y - 49 + j * 4, hx(0xf0e8d0)); } }
        }
        Ac::Write => { // a press: rollers, a sheet running out with gold lines
            s.r(cx - 20, y - 50, cx - 14, y, STEEL[1]); s.r(cx - 20, y - 50, cx - 19, y, STEEL[3]); s.r(cx + 12, y - 50, cx + 18, y, STEEL[1]); s.r(cx + 12, y - 50, cx + 13, y, STEEL[3]);
            s.r(cx - 22, y - 56, cx + 20, y - 49, hx(0x3c6e5a)); s.r(cx - 22, y - 56, cx + 20, y - 54, hx(0x5a9278));
            s.r(cx - 3, y - 64, cx + 1, y - 56, STEEL[2]); s.r(cx - 12, y - 66, cx + 10, y - 63, BRASS[2]); s.r(cx - 12, y - 66, cx + 10, y - 65, BRASS[3]);
            for (yy, r) in [(y - 40, 8.0), (y - 24, 8.0)] { s.ell(cx as f32 - 1.0, yy as f32, 13.0, r, &|nx, ny, d, _, _| Some(if ny < -0.5 { STEEL[3] } else if ny < 0.2 { STEEL[2] } else { STEEL[1] })); }
            s.r(cx - 10, y - 33, cx + 8, y - 4, hx(0xeae2cc)); s.r(cx + 7, y - 33, cx + 8, y - 4, hx(0xc8bea4));
            let off = if on { (t * 4.0) as i32 % 4 } else { 0 };
            for j in 0..6 { let yy = y - 31 + j * 4 + off; if yy < y - 5 { s.r(cx - 8, yy, cx + 2 + (hsh(j, 2) * 4.0) as i32, yy + 1, if on { GOLD[1] } else { hx(0xb8ae94) }); } }
            s.r(cx - 14, y - 5, cx + 12, y, WOOD[1]); s.r(cx - 14, y - 5, cx + 12, y - 4, WOOD[3]);
        }
        Ac::Run => { // a steam engine's flywheel and piston
            s.r(cx - 20, y - 14, cx + 20, y, hx(0x24443a)); s.r(cx - 20, y - 14, cx + 20, y - 13, hx(0x5a9278));
            let (fx, fy, r) = (cx as f32 - 4.0, (y - 34) as f32, 22.0);
            s.ell(fx, fy, r, r, &|nx, ny, d, _, _| if d > 0.82 { Some(if nx + ny < -0.3 { hx(0xb85a40) } else if nx + ny < 0.6 { hx(0x8e3a2a) } else { hx(0x5a2418) }) } else if d < 0.2 { Some(BRASS[2]) } else { let a = ny.atan2(nx) + if on { t as f32 * 2.0 } else { 0.4 }; if (a * 3.0).sin().abs() < 0.22 / d { Some(hx(0x7a3426)) } else { None } });
            s.r(cx + 8, y - 26, cx + 22, y - 18, STEEL[2]); s.r(cx + 8, y - 26, cx + 22, y - 25, STEEL[3]); s.r(cx - 4, y - 24, cx + 8, y - 22, STEEL[3]);
            s.r(cx + 12, y - 62, cx + 18, y - 26, STEEL[1]); s.r(cx + 12, y - 62, cx + 14, y - 26, STEEL[2]); s.r(cx + 10, y - 64, cx + 20, y - 62, BRASS[2]);
            if on { for i in 0..3 { s.ell((cx + 15 + i * 3) as f32, (y - 68 - i * 4) as f32, 3.0 + i as f32, 3.0 + i as f32, &|_, _, _, _, _| Some(hx(0x9aa2aa))); } }
        }
        Ac::Web => { // a dish on a mast, a globe in a ring
            s.r(cx - 14, y - 10, cx + 14, y, STEEL[1]); s.r(cx - 14, y - 10, cx + 14, y - 9, STEEL[3]);
            s.ell(cx as f32 - 6.0, (y - 24) as f32, 13.0, 13.0, &|nx, ny, d, _, _| if d > 0.9 { Some(BRASS[2]) } else { let land = ((nx * 5.0).sin() + (ny * 4.0 + nx * 2.0).cos()) > 0.5; Some(match (land, on) { (true, true) => hx(0x5aa05a), (true, false) => hx(0x344a38), (false, true) => if nx + ny < -0.3 { hx(0x5aa0d8) } else { hx(0x2f6aa8) }, _ => hx(0x22343f) }) });
            for j in 0..34 { let hw = if j > 24 { 2 } else { 1 }; s.r(cx + 13 - hw, y - 10 - j, cx + 13 + hw, y - 9 - j, STEEL[2]); }
            for j in 0..24 { let yy = y - 70 + j; let hw = ((j as f32 / 24.0) * (1.0 - j as f32 / 24.0) * 4.0).sqrt() * 13.0; s.r(cx + 12 - (hw * 0.9) as i32, yy, cx + 12 - (hw * 0.15) as i32, yy + 1, if j < 8 { hx(0xd8dee4) } else { hx(0x9aa6b2) }); }
            s.r(cx + 1, y - 59, cx + 12, y - 58, STEEL[3]); s.ell(cx as f32, (y - 58) as f32, 1.8, 1.8, &|_, _, _, _, _| Some(if on { hx(0xff6a50) } else { hx(0x5a2a24) }));
            if on { for j in 0..3 { let r = 4.0 + j as f32 * 4.0; for q in -6..=6 { let a = std::f32::consts::PI + q as f32 * 0.09; let (x, yy) = (cx as f32 - 1.0 + a.cos() * r, (y - 58) as f32 + a.sin() * r); s.cv.p(x * kf, yy * kf, mix(hx(0x8ad8f0), INK, j as f32 * 0.25)); } } }
        }
        _ => { // the nursery: a glass case of seedlings (subagents), one pot a subagent
            s.r(cx - 20, y - 14, cx + 20, y, WOOD[1]); s.r(cx - 20, y - 14, cx + 20, y - 12, WOOD[3]);
            for j in 0..2 { let yb = y - 14 - j * 24; s.r(cx - 20, yb - 22, cx + 20, yb, hx(0x182a2c)); s.r(cx - 20, yb - 22, cx - 19, yb, GLASS_LIT); s.r(cx + 19, yb - 22, cx + 20, yb, GLASS_DARK); s.r(cx - 20, yb - 23, cx + 20, yb - 22, GLASS_MID); s.r(cx - 20, yb - 1, cx + 20, yb + 1, WOOD[2]); s.r(cx - 10, yb - 22, cx + 10, yb - 21, if on { hx(0xffe8b0) } else { hx(0x4a4a40) }); }
            if on { s.glow(cx as f32, (y - 28) as f32, 16.0, hx(0xffd68a), 0.14); for i in 0..3 { let x = cx - 13 + i * 13; s.r(x - 4, y - 18, x + 4, y - 15, hx(0x8e4a32)); s.intern(x, y - 17, Kind::Marigold, i == 1); } }
            for i in 0..3 { let x = cx - 13 + i * 13; s.r(x - 4, y - 42, x + 4, y - 39, hx(0x5a3424)); s.r(x - 1, y - 45, x, y - 42, hx(0x3a6a2a)); }
        }
    }
}

// =============================================================== C · the root lab
fn scene_c(s: &mut Sc, l: &[Ses]) {
    let k = s.k;
    let gy = 30;
    s.sky(gy, (330, 12));
    if !s.night { s.cloud(60, 12, 1.0, 0.9); s.cloud(250, 9, 0.8, 0.85); } else { s.cloud(90, 12, 0.9, 0.5); }
    // far hills
    for x in 0..400 * k { let h = (6.0 + 3.0 * ((x as f32 / k as f32) * 0.03).sin() + 2.0 * ((x as f32 / k as f32) * 0.011 + 1.0).sin()) * k as f32; let c = if s.night { hx(0x17284a) } else { hx(0x8cb8a0) }; for y in (gy * k - h as i32)..gy * k { s.cv.set(x, y, c); } }
    // soil: seven strata, a day each, thickness by that day's tokens (today on top)
    let days = [("today", 2.2f32), ("Wed", 1.9), ("Tue", 1.6), ("Mon", 2.7), ("Sun", 1.4), ("Sat", 1.8), ("Fri", 1.1)];
    let tot: f32 = days.iter().map(|d| d.1).sum();
    let tones = [hx(0x46311f), hx(0x35271c), hx(0x40301f), hx(0x2f2219), hx(0x3a2a1e), hx(0x2a1f18), hx(0x32261c)];
    let mut edges = vec![gy as f32];
    for d in days { let last = *edges.last().unwrap(); edges.push(last + d.1 / tot * (180 - gy) as f32); }
    for y in gy * k..180 * k { for x in 0..400 * k {
        let (xs, ys) = (x as f32 / k as f32, y as f32 / k as f32);
        let wv = 1.6 * (xs * 0.035).sin() + 1.1 * (xs * 0.083 + 2.0).sin();
        let i = (0..7).rev().find(|&i| ys + wv >= edges[i]).unwrap_or(0);
        let mut c = tones[i];
        let g = hsh(x / (2 * k) + 7 * i as i32, y / (2 * k));
        if g > 0.975 { c = mix(c, hx(0x8a7a60), 0.35) } else if g < 0.04 { c = mix(c, INK, 0.35) }
        if ys + wv - edges[i] < 0.9 && i > 0 { c = mix(c, hx(0x6a5030), 0.45) }
        s.cv.set(x, y, c);
    } }
    // stones, fossils
    for i in 0..26 { let (x, y) = (hsh(i, 21) * 400.0, 44.0 + hsh(i, 22) * 130.0); let r = 1.5 + hsh(i, 23) * 2.5; s.ell(x, y, r * 1.4, r, &|nx, ny, _, _, _| Some(if nx + ny < -0.3 { hx(0x5c5448) } else { hx(0x40392f) })); }
    // grass
    for x in 0..400 * k { let h = (hsh(x / k, 5) * 3.0) as i32 * k; let (a, b) = if s.night { (hx(0x2f5a3a), hx(0x21422e)) } else { (hx(0x7ab84a), hx(0x4f8a34)) }; for y in gy * k - h..gy * k + 2 * k { s.cv.set(x, y, if y < gy * k { a } else { b }); } }
    // the pine's trunk foot, its taproot, the flask hung in it
    let bark = [hx(0x3a2818), hx(0x5a3e26), hx(0x7a5634), hx(0x9a7248)];
    let root = |s: &mut Sc, pts: &[(f32, f32)], w0: f32, w1: f32, gold: f32| {
        // a Catmull-Rom root, gold core when flowing
        let n = pts.len(); let mut path = vec![];
        for i in 0..n - 1 { let p = |j: i32| pts[j.clamp(0, n as i32 - 1) as usize]; let (p0, p1, p2, p3) = (p(i as i32 - 1), p(i as i32), p(i as i32 + 1), p(i as i32 + 2));
            for q in 0..40 { let t = q as f32 / 40.0; let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t); path.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1))); } }
        let m = path.len() as f32;
        for pass in 0..3 { for (i, (x, y)) in path.iter().enumerate() { let u = i as f32 / m; let w = w0 + (w1 - w0) * u;
            let (r, c) = match pass { 0 => (w + 0.6, hx(0x1a120c)), 1 => (w, bark[1]), _ => (w * 0.45, if gold > 0.0 { mix(hx(0x5a3a14), GOLD[1], 0.5) } else { bark[2] }) };
            s.ell(*x, *y, r, r, &|_, _, _, _, _| Some(c)); } }
        if gold > 0.0 { let mut acc = 0.0; let mut prev = path[0]; for (i, p) in path.iter().enumerate() { acc += (p.0 - prev.0).hypot(p.1 - prev.1); prev = *p; let u = (acc as f64 - s.t * 8.0).rem_euclid(11.0); if u < 3.2 { let r = 0.9; s.ell(p.0, p.1, r, r, &|_, _, _, _, _| Some(if u > 2.2 { GOLD[3] } else { GOLD[2] })); } let _ = i; } }
    };
    root(s, &[(200.0, 30.0), (200.0, 44.0), (200.0, 60.0)], 13.0, 7.0, 0.0);
    for (dx, e) in [(-1.0f32, 60.0f32), (1.0, 64.0)] { root(s, &[(200.0 + dx * 12.0, 34.0), (200.0 + dx * 42.0, 46.0), (200.0 + dx * 52.0, 80.0), (200.0 + dx * 40.0, 140.0), (200.0 + dx * 26.0, 172.0)], 5.0, 1.0, 0.0); let _ = e; }
    // the trunk over the root heads
    for y in 0..gy * k + 6 * k { let u = y as f32 / (gy * k) as f32; let hw = (11.0 + 16.0 * u.powf(2.4)) * k as f32; for x in (200.0 * k as f32 - hw) as i32..(200.0 * k as f32 + hw) as i32 { let v = (x as f32 - 200.0 * k as f32) / hw; let g = ((x as f32 * 0.5 / k as f32 + (y as f32 / k as f32 * 0.2).sin() * 1.5).sin() > 0.55) as i32; if y > gy * k && (v * 9.0).sin() * 3.0 * (k as f32) + 3.0 * (k as f32) < (y - gy * k) as f32 { continue; } let c = if v < -0.6 { bark[3] } else if v < 0.1 { bark[2] } else if v < 0.65 { bark[1] } else { bark[0] }; s.cv.set(x, y, if g == 1 { mix(c, INK, 0.25) } else { c }); } }
    // chambers
    let cx = [44, 124, 276, 356];
    let fl = [76, 124, 172];
    let ids: [(&str, usize, usize); 10] = [("a3f9c1", 1, 1), ("d06a47", 1, 2), ("9e2b55", 0, 0), ("01a211", 2, 0), ("7be204", 2, 1), ("e2c063", 3, 1), ("4c2e19", 0, 1), ("5f80aa", 0, 2), ("c41d07", 3, 0), ("b7719e", 2, 2)];
    // roots from each chamber to the flask (drawn behind the chambers)
    for (id, c, r) in ids { let q = find(l, id); let w = q.map_or(1.0, |q| 1.2 + 2.0 * q.fill); let g = q.map_or(false, |q| q.act == Act::Work);
        let (x, y) = (cx[c] as f32, (fl[r] - 30) as f32); let side = if c < 2 { -1.0 } else { 1.0 };
        let gap = y - 12.0;
        let inx = cx[if c < 2 { 1 } else { 2 }] as f32;
        let cage = 200.0 + side * 38.0;
        let ty = gap + if r == 0 { 34.0 } else { 6.0 };
        if c == 0 || c == 3 { root(s, &[(x, y + 1.0), (x - side * 12.0, gap + 1.0), ((x + inx) / 2.0, gap + 2.0), (inx, gap), (inx - side * 30.0, gap + 2.0), (200.0 + side * 46.0, (gap + ty) / 2.0), (cage, ty)], w, w, if g { 1.0 } else { 0.0 }); }
        else { root(s, &[(x, y + 1.0), (x - side * 12.0, gap + 1.0), (x - side * 30.0, gap + 4.0), (200.0 + side * 44.0, (gap + ty) / 2.0 + 2.0), (cage, ty + 2.0)], w, w, if g { 1.0 } else { 0.0 }); } }
    let spots: Vec<(usize, usize)> = (0..4).flat_map(|c| (0..3).map(move |r| (c, r))).collect();
    for (c, r) in spots {
        let q = ids.iter().find(|i| i.1 == c && i.2 == r).and_then(|i| find(l, i.0));
        let on = q.map_or(false, |q| q.act == Act::Work || q.act == Act::Wait);
        let (x, fy) = (cx[c], fl[r]);
        let wob = |a: f32| 1.0 + 0.05 * (a * 3.0 + c as f32).sin() + 0.03 * (a * 5.0 + r as f32).cos();
        // the carved chamber: rim, then warm or cold wall
        let (w1, w2) = if on { (hx(0x3e2c1c), hx(0x2c2016)) } else { (hx(0x221a15), hx(0x1a1411)) };
        for pass in 0..2 { let (rx, ry) = if pass == 0 { (34.5, 20.5) } else { (33.0, 19.0) };
            let cyf = (fy - 18) as f32;
            s.ell(x as f32, cyf, rx * 1.1, ry * 1.1, &|nx, ny, d, px, py| { let a = ny.atan2(nx); if py >= fy * k { return None; } let _ = d; let dd = if ny < 0.0 { nx.hypot(ny) } else { nx.hypot(ny * 0.3) }; if dd * 1.1 > wob(a) { return None; } Some(if pass == 0 { if ny < -0.1 { hx(0x1a120c) } else { hx(0x1a120c) } } else { mix(w1, w2, ((ny + 1.0) * 2.0).floor() / 4.0) }) }); }
        // the floor
        s.r(x - 33, fy - 2, x + 33, fy, hx(0x1c140e)); s.r(x - 34, fy, x + 34, fy + 1, hx(0x7a5a38)); s.r(x - 33, fy + 1, x + 33, fy + 3, hx(0x4a3624));
        // hanging rootlets and a lantern mushroom
        for i in 0..5 { let xx = x - 26 + i * 13; let h = 3 + (hsh(xx, fy) * 5.0) as i32; s.r(xx, fy - 35 + (i - 2).abs() * 2, xx + 1, fy - 35 + (i - 2).abs() * 2 + h, hx(0x4a3624)); }
        let (lx, ly) = (x - 15, fy - 30);
        if on { let c = if q.unwrap().act == Act::Wait { AMBER } else { hx(0xffd68a) }; s.glow(lx as f32 + 6.0, ly as f32 + 10.0, 24.0, c, 0.16); }
        s.ell(lx as f32, ly as f32, 5.0, 4.0, &|nx, ny, _, _, _| if ny > 0.15 { None } else { Some(if on { if nx < 0.0 { hx(0xffe8a8) } else { hx(0xf0b84a) } } else { hx(0x5a4a34) }) });
        s.r(lx - 1, ly + 1, lx + 1, ly + 4, if on { hx(0xe8d8a8) } else { hx(0x4a4032) });
        if let Some(q) = q {
            s.station(x - 20, fy, fy - 34, Some(q), Opt { lamp: false, riser: true, junction: false, vh: 11 });
            s.label(x - 18, fy, q, 0.0);
            let what = if q.act == Act::Work { ac_name(q.ac) } else { "" };
            s.tp(x + 14, fy, what, DIM_T, 0.0);
            s.shelf(x + 14, x + 30, fy - 14); if (c + r) % 2 == 0 { s.pot(x + 22, fy - 2, (c + r) as i32); } else { s.r(x + 16, fy - 9, x + 27, fy - 2, WOOD[1]); s.r(x + 16, fy - 9, x + 27, fy - 8, WOOD[3]); s.r(x + 21, fy - 9, x + 22, fy - 2, WOOD[0]); }
        } else { // sealed: a round door of roots
            s.ell(x as f32, (fy - 13) as f32, 13.0, 13.0, &|nx, ny, d, _, _| Some(if d > 0.86 { hx(0x6a4a2c) } else if (nx * 9.0).sin() > 0.5 { hx(0x3a2818) } else { hx(0x4a3420) }));
            s.ell((x + 6) as f32, (fy - 13) as f32, 1.4, 1.4, &|_, _, _, _, _| Some(BRASS[2]));
            s.tp(x - 4, fy, "free", DIM_T, 0.0);
        }
    }
    // the flask in the heart
    s.glow(200.0, 100.0, 62.0, hx(0xffc860), 0.14);
    s.flask(200, 134, 33, 10, 0.62, true);
    for dx in [-1.0f32, 1.0] { root(s, &[(200.0 + dx * 12.0, 138.0), (200.0 + dx * 32.0, 126.0), (200.0 + dx * 39.0, 100.0), (200.0 + dx * 30.0, 70.0), (200.0 + dx * 14.0, 58.0), (200.0 + dx * 5.0, 55.0)], 1.8, 2.6, 1.0); }
    s.r(194, 54, 206, 56, BRASS[2]); s.r(194, 54, 206, 55, BRASS[3]);
    s.tb(190, 100, "2.2M today", TXT, 0.55); s.tb(192, 104, "≈$14.75", hx(0xffe0a0), 0.55);
    // the nursery: the delegating lead's seedlings in their own pods
    root(s, &[(156.0, 152.0), (178.0, 147.0), (200.0, 148.0), (222.0, 147.0)], 1.4, 1.2, 1.0);
    for (i, x) in [178, 200, 222].iter().enumerate() {
        root(s, &[(*x as f32, 148.0), (*x as f32, 154.0)], 1.0, 0.8, 0.0);
        s.ell(*x as f32, 162.0, 10.0, 10.0, &|nx, ny, d, _, _| Some(if d > 0.88 { hx(0x7a5a38) } else { mix(hx(0x4a3420), hx(0x2c2016), (ny + 1.0) / 2.0) }));
        s.intern(*x, 169, Kind::Marigold, i == 1);
    }
    s.tp(180, 172, "d06a47's 3 subagents", hx(0xe0c0a0), 0.5);
    // the strata's legend
    let lab_at = |i: usize| (edges[i] + edges[i + 1]) / 2.0;
    for i in 0..7 { s.tp(0, lab_at(i) as i32, days[i].0, if i == 0 { HONEY_T } else { DIM_T }, 0.6); let v = format!("{:.1}M", days[i].1); s.tp(390, lab_at(i) as i32, &v, if i == 3 { PETAL } else { DIM_T }, 0.6); }
}

// =============================================================== D · the airship
fn scene_d(s: &mut Sc, l: &[Ses]) {
    let nt = s.night;
    let k = s.k; let kf = k as f32;
    s.sky(180, (30, 20));
    for (x, y, z) in [(40, 60, 1.2), (365, 40, 1.4), (350, 120, 1.1), (30, 128, 1.3), (200, 176, 1.8), (110, 174, 1.4), (300, 172, 1.5)] { s.cloud(x, y, z, if s.night { 0.55 } else { 0.9 }); }
    // land far below
    for x in 0..400 * k { let xs = x as f32 / kf; let h = 6.0 + 3.0 * (xs * 0.025).sin() + 2.0 * (xs * 0.07).sin(); for y in ((180.0 - h) * kf) as i32..180 * k { let j = y as f32 / kf - (180.0 - h); s.cv.set(x, y, if s.night { if j < 1.0 { hx(0x2c4a5a) } else { hx(0x1a2e3e) } } else if j < 1.0 { hx(0x8ac86a) } else { hx(0x5a9a5a) }); } }
    // last week's balloons, smaller the less
    for (i, (d, v, x, y)) in [("F", 1.1f32, 14, 124), ("S", 1.8, 40, 108), ("S", 1.4, 14, 88), ("M", 2.7, 38, 70), ("T", 1.6, 378, 62), ("W", 1.9, 384, 28)].iter().enumerate() {
        let r = 3.0 + 3.0 * v.sqrt();
        s.ell(*x as f32, *y as f32, r, r * 1.1, &|nx, ny, d, _, _| { let g = (nx * 4.0).sin() > 0.0; let c = if *v > 2.5 { if g { hx(0xF09AB0) } else { hx(0xd87890) } } else if g { hx(0xd8a850) } else { hx(0xb8843a) }; Some(mix(if d > 0.85 && nx + ny > 0.3 { mix(c, INK, 0.35) } else if nx + ny < -0.6 { mix(c, WHITE, 0.3) } else { c }, if nt { hx(0x24325c) } else { hx(0xcfe4f2) }, 0.25)) });
        s.r(*x - 1, *y + r as i32 + 3, *x + 2, *y + r as i32 + 5, WOOD[1]); let _ = i;
        s.tp(*x - 2, *y + r as i32 + 6, &format!("{d} {v:.1}M"), if s.night { SEC } else { hx(0x2a3a4a) }, if s.night { 0.3 } else { 0.0 });
    }
    for x in 300..358 { let u = (x - 300) as f32 / 58.0; let dy = 38.0 * (1.0 - ((x as f32 - 200.0) / 150.0).powi(2)).max(0.0).sqrt(); let h = 8.0 + 26.0 * u.sqrt();
        let (a, b) = ((45.0 - h.max(dy)) as i32, (45.0 + h.max(dy)) as i32);
        let reach = (6.0 + u * 30.0) as i32;
        s.r(x, (45 - reach).min(a), x + 1, 45, if (x / 5) % 2 == 0 { hx(0x3c6e5a) } else { hx(0x35624f) }); s.r(x, 45, x + 1, (45 + reach).max(b), if (x / 5) % 2 == 0 { hx(0x2b5244) } else { hx(0x26493c) });
        s.r(x, (45 - reach).min(a), x + 1, (45 - reach).min(a) + 1, hx(0x6aa58a)); }
    // the envelope: one long glass vessel, gold to the day's level
    let (ex, ey, rx, ry) = (200.0f32, 45.0f32, 150.0f32, 38.0f32);
    let level = ey + ry - 0.62 * 2.0 * ry;
    if s.night { s.glow(ex, ey + 10.0, 120.0, hx(0xffc860), 0.08); }
    let nightm = s.night;
    s.ell(ex, ey, rx, ry, &|nx, ny, d, _, py| {
        let y = py as f32 / kf; let a = ny.abs();
        let grad = ((nx / rx).powi(2) + (ny / ry).powi(2)).sqrt() / d.max(0.01);
        if (1.0 - d) / grad.max(1e-6) < 1.6 { return Some(if ny < -0.2 || nx < -0.6 { GLASS_LIT } else if ny < 0.5 { GLASS_MID } else { GLASS_DARK }); }
        let hw = (1.0 - ny * ny).max(0.0).sqrt(); let u = nx / hw.max(0.01);
        if y > level { let g = ((y - level) / (ey + ry - level) * 4.0).floor() / 4.0; let c = if u < -0.86 { GOLD[3] } else if u < -0.3 { mix(GOLD[2], GOLD[3], 0.2) } else if u < 0.4 { GOLD[2] } else if u < 0.8 { GOLD[1] } else { GOLD[0] }; let c = mix(c, GOLD[0], g * 0.55); return Some(if y - level < 1.0 { mix(c, GOLD[3], 0.6) } else { c }); }
        Some(mix(hx(0x243240), if nightm { hx(0x3a5478) } else { hx(0x9cc8e0) }, 0.35 + 0.35 * -ny))
    });
    // ribs
    for i in -4..=4 { let u = i as f32 / 5.0; for q in 0..200 { let a = -1.0 + q as f32 / 100.0; let x = ex + u * rx * (1.0 - a * a).max(0.0).sqrt(); let y = ey + a * ry; s.cv.blend((x * kf) as i32, (y * kf) as i32, BRASS[1], 0.75); if k == 2 { s.cv.blend((x * kf) as i32 + 1, (y * kf) as i32, BRASS[3], 0.35); s.cv.blend((x * kf) as i32, (y * kf) as i32 + 1, BRASS[1], 0.5); } } }
    // usual line and highlights
    let yu = (ey - 2.0) as i32; let hw = (rx * (1.0 - ((yu as f32 - ey) / ry).powi(2)).sqrt()) as i32; let mut x = 200 - hw; while x < 200 + hw { s.r(x, yu, x + 3, yu + 1, hx(0x8acb4a)); x += 7; }
    for i in 0..26 { let x = 92 + i; let y = 16 - i / 5; s.cv.blend(x * k, y * k, WHITE, 0.8); s.cv.blend(x * k + 1, y * k, WHITE, 0.8); }
    s.tp(332, yu, "usual", hx(0x8acb4a), 0.55);
    s.tb(178, 52, "2.2M work tokens today", TXT, 0.55);
    s.tb(178, 56, "≈$14.75, 118% of usual", hx(0xffe0a0), 0.55);
    // bow and stern caps, fins, the streak's pennants
    s.ell(52.0, 45.0, 7.0, 13.0, &|nx, ny, _, _, _| if nx > 0.4 { None } else { Some(if ny < -0.2 { BRASS[3] } else if ny < 0.4 { BRASS[2] } else { BRASS[1] }) });
    s.ell(348.0, 45.0, 7.0, 13.0, &|nx, ny, _, _, _| if nx < -0.4 { None } else { Some(if ny < -0.2 { BRASS[2] } else { BRASS[1] }) });
    // struts and hoses
    for x in [72, 136, 200, 264, 328] { let dy = if (x - 200i32).abs() > 100 { 66 } else { 80 }; for q in dy..90 { s.r(x, q, x + 1, q + 1, hx(0x2a3432)); } }
    // the gondola
    let (d1, d2) = (128, 168);
    s.planks(62, 88, 338, d1, [hx(0x33261c), hx(0x2a1f18), hx(0x211914)], hx(0x15100c), 10);
    s.planks(78, 132, 322, d2, [hx(0x2c2a20), hx(0x24221b), hx(0x1c1a15)], hx(0x12110d), 10);
    for (x0, x1, y0) in [(62, 338, 88), (78, 322, 132)] { let mut x = x0 + 10; while x < x1 - 14 { s.window(x, y0 + 12, x + 12, y0 + 22); x += 32; } }
    // rounded hull ends
    for j in 0..40 { let w = ((j as f32 / 40.0 * 1.5707).cos() * 16.0) as i32; s.r(62 - w / 2, 88 + j, 62, 89 + j, hx(0x4a3222)); s.r(338, 88 + j, 338 + w / 2, 89 + j, hx(0x2a1c14)); }
    s.r(56, 85, 344, 88, WOOD[2]); s.r(56, 85, 344, 86, WOOD[3]);
    for i in 0..11i32 { let x = 64 + i * 25; let c = [PETAL, hx(0x6aa0e8), hx(0x7ad46a), HONEY_T][i as usize % 4]; let yy = 86 + (i % 2); s.r(x, yy, x + 4, yy + 1, c); s.r(x, yy + 1, x + 3, yy + 2, c); s.r(x + 1, yy + 2, x + 2, yy + 3, mix(c, INK, 0.2)); }
    s.main_h(64, 336, 90); s.flow_h(64, 198, 90, 0, 200, 1.0); s.flow_h(64, 336, 90, 200, 330, -1.0);
    s.main_v(199, 82, 90, -1.0);
    s.main_h(80, 320, 133); 
    s.slab(54, d1, 346, 4); s.slab(74, d2, 326, 4);
    for j in 0..7 { s.r(82 + j * 6, 172 + j, 318 - j * 6, 173 + j, if j == 0 { WOOD[3] } else if j < 4 { WOOD[2] } else { WOOD[1] }); }
    let o = Opt { lamp: true, riser: true, junction: true, vh: 13 };
    let mut up: Vec<&Ses> = l.iter().take(8).collect(); if let Some(p) = up.iter().position(|q| q.sub > 0) { let q = up.remove(p); up.push(q); }
    for (i, q) in up.into_iter().enumerate() { let x = 66 + i as i32 * 34; s.station(x, d1, 90, Some(q), o); s.label(x + 2, d1, q, 0.35); }
    let o2 = Opt { lamp: true, riser: true, junction: true, vh: 11 };
    for (i, q) in l.iter().skip(8).take(2).enumerate() { let x = 150 + i as i32 * 36; s.station(x, d2, 133, Some(q), o2); s.label(x + 2, d2, q, 0.35); }
    s.station(222, d2, 133, None, o2); s.tp(228, d2, "free berth", FAINT, 0.35);
    // engine room and propeller (speed = all agents' rate)
    s.tp(84, 136, "ENGINE 45k/m", HONEY_T, 0.6);
    s.ell(104.0, 154.0, 13.0, 13.0, &|nx, ny, d, _, _| if d > 0.8 { Some(if nx + ny < 0.0 { hx(0xb85a40) } else { hx(0x7a3020) }) } else if d < 0.22 { Some(BRASS[2]) } else if ((ny.atan2(nx) + 0.5) * 3.0).sin().abs() < 0.22 / d { Some(hx(0x7a3426)) } else { None });
    s.r(62, 153, 92, 155, STEEL[2]); s.r(117, 153, 126, 155, STEEL[2]);
    for x in 124..144 { let u = (x - 124) as f32 / 20.0; let c = if u < 0.15 { COPPER[2] } else if u < 0.35 { COPPER[3] } else if u < 0.7 { COPPER[2] } else { COPPER[1] }; let in_ = ((u - 0.5).abs() * 2.0).powi(4) * 4.0; s.r(x, 144 + in_ as i32, x + 1, d2 - 1, mix(c, hx(0x3a2416), 0.25)); }
    for y in [149, 163] { s.r(123, y, 145, y + 2, BRASS[2]); s.r(123, y, 145, y + 1, BRASS[3]); } s.r(130, 153, 138, 161, hx(0x1a1210)); s.r(131, 156, 137, 160, hx(0xe07030)); s.r(132, 157, 136, 160, GOLD[2]);
    s.ell(60.0, 154.0, 3.0, 16.0, &|nx, _, d, _, _| Some(if nx < 0.0 { mix(WOOD[3], WHITE, 0.2) } else { WOOD[2] })); s.ell(61.0, 154.0, 3.0, 3.0, &|_, _, _, _, _| Some(BRASS[2]));
    // the saloon: the waiting bell and the chart table
    s.tp(262, 136, "CALLS", AMBER, 0.6); s.bell(272, 140, true); s.bell(286, 140, false); s.bell(300, 140, false); s.tp(262, 156, "! 7be204 2m", AMBER, 0.6);
    s.r(264, 164, 312, 166, WOOD[3]); s.r(268, 166, 270, d2, WOOD[1]); s.r(306, 166, 308, d2, WOOD[1]); s.pot(310, d2, 2);
    // subagents: little balloons tethered to their lead's berth
    for (i, (x, y)) in [(360, 118), (382, 134), (358, 148)].iter().enumerate() {
        for q in 0..60 { let u = q as f32 / 60.0; let xx = 340.0 + (*x as f32 - 340.0) * u; let yy = 110.0 + (*y as f32 - 110.0) * u + (u * 3.14159).sin() * 6.0; s.cv.set((xx * kf) as i32, (yy * kf) as i32, hx(0xb89a68)); }
        s.ell(*x as f32, *y as f32 - 12.0, 8.0, 8.5, &|nx, ny, d, _, _| Some(if d > 0.86 { if nx + ny < 0.0 { hx(0xf0b090) } else { hx(0x8a4028) } } else if (nx * 5.0).sin() > 0.0 { hx(0xD97757) } else { hx(0xe89878) }));
        s.r(*x - 5, *y + 3, *x + 6, *y + 8, WOOD[2]); s.r(*x - 5, *y + 3, *x + 6, *y + 4, WOOD[3]);
        s.intern(*x, *y + 5, Kind::Marigold, false);
        s.r(*x - 5, *y + 4, *x + 6, *y + 8, WOOD[1]); s.r(*x - 5, *y + 4, *x + 6, *y + 5, WOOD[3]);
        s.tp(*x - 4, *y + 8, ["31k", "52k", "68k"][i], if s.night { HONEY_T } else { hx(0x3a240c) }, if s.night { 0.4 } else { 0.0 });
    }
    s.tp(342, 160, "d06a47's 3 subagents", if s.night { SEC } else { hx(0x2a3a4a) }, if s.night { 0.3 } else { 0.0 });
}

