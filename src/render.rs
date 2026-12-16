//! Debug renderer: draws the UI (or a mock garden scene) into a PNG so visuals can be
//! checked against the reference prototypes without a terminal. Not used at runtime.
use crate::ui::canvas::Canvas;
use crate::ui::color::*;
use crate::ui::garden::{Bed, Garden, SceneIn, Sprout, St};
use ratatui::buffer::Buffer;
use ratatui::style::Color;

fn crc32(data: &[u8]) -> u32 {
    let mut c: u32 = 0xffff_ffff;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

pub fn write_png(path: &str, w: usize, h: usize, rgb: &[u8]) -> std::io::Result<()> {
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        raw.push(0);
        raw.extend_from_slice(&rgb[y * w * 3..(y + 1) * w * 3]);
    }
    // zlib, stored blocks
    let mut z = vec![0x78, 0x01];
    for (i, chunk) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(if last { 1 } else { 0 });
        let n = chunk.len() as u16;
        z.extend_from_slice(&n.to_le_bytes());
        z.extend_from_slice(&(!n).to_le_bytes());
        z.extend_from_slice(chunk);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |ty: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = ty.to_vec();
        c.extend_from_slice(data);
        out.extend_from_slice(&c);
        out.extend_from_slice(&crc32(&c).to_be_bytes());
    };
    let mut ihdr = vec![];
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    std::fs::write(path, out)
}

fn col(c: Color) -> [u8; 3] {
    match c {
        Color::Rgb(r, g, b) => [r, g, b],
        Color::Indexed(i) => {
            let i = i as usize;
            if i >= 232 {
                let v = (8 + (i - 232) * 10) as u8;
                [v, v, v]
            } else if i >= 16 {
                let lv = [0u8, 95, 135, 175, 215, 255];
                let k = i - 16;
                [lv[k / 36], lv[(k / 6) % 6], lv[k % 6]]
            } else {
                [128, 128, 128]
            }
        }
        _ => [21, 26, 18],
    }
}

/// Debug PNG of a frame: each cell = 6×12 px, half blocks exact, text drawn as a fg bar (layout
/// check). Canvases are composited over their cell rectangles the way a kitty-graphics terminal
/// shows them (under the text, so glyphs over the image stay visible).
pub fn buffer_png_with(path: &str, buf: &Buffer, imgs: &[(&Canvas, ratatui::layout::Rect)]) -> std::io::Result<()> {
    let mut txt = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            txt.push_str(buf[(x, y)].symbol());
        }
        txt.push('\n');
    }
    std::fs::write(format!("{path}.txt"), txt)?;
    let (cw, ch) = (6usize, 12usize);
    let w = buf.area.width as usize * cw;
    let h = buf.area.height as usize * ch;
    let mut img = vec![0u8; w * h * 3];
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            let c = &buf[(x, y)];
            let fg = col(c.fg);
            let bg = col(c.bg);
            let sym = c.symbol();
            for py in 0..ch {
                for px in 0..cw {
                    let p = match sym {
                        "▀" => {
                            if py < ch / 2 {
                                fg
                            } else {
                                bg
                            }
                        }
                        " " => bg,
                        s if s.starts_with('▏')
                            || s.starts_with('▎')
                            || s.starts_with('▍')
                            || s.starts_with('▌')
                            || s.starts_with('▋')
                            || s.starts_with('▊')
                            || s.starts_with('▉')
                            || s == "█" =>
                        {
                            let e = match s {
                                "▏" => 1,
                                "▎" => 2,
                                "▍" => 3,
                                "▌" => 4,
                                "▋" => 5,
                                "▊" => 6,
                                "▉" => 7,
                                _ => 8,
                            };
                            if px * 8 < e * cw { fg } else { bg }
                        }
                        _ => {
                            if (3..ch - 3).contains(&py) && (1..cw - 1).contains(&px) {
                                fg
                            } else {
                                bg
                            }
                        }
                    };
                    // under-text image: replaces the cell background
                    let mut p = p;
                    let is_bg = p == bg;
                    if is_bg {
                        for (cv, r) in imgs {
                            if x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height {
                                let lx = (x - r.x) as usize * cw + px;
                                let ly = (y - r.y) as usize * ch + py;
                                let sx = (lx * cv.w as usize / (r.width as usize * cw)) as i32;
                                let sy = (ly * cv.h as usize / (r.height as usize * ch)) as i32;
                                let c = cv.get(sx, sy);
                                p = [c[0].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8, c[2].clamp(0.0, 255.0) as u8];
                            }
                        }
                    }
                    let i = ((y as usize * ch + py) * w + x as usize * cw + px) * 3;
                    img[i..i + 3].copy_from_slice(&p);
                }
            }
        }
    }
    write_png(path, w, h, &img)
}

/// Debug: a mock garden scene (`rootop --scene`). 1 px = `scale`×`scale` image px.
#[allow(clippy::too_many_arguments)] // one argument per --scene flag
pub fn mock_scene(
    path: &str,
    w: i32,
    rows: i32,
    hour: f64,
    level: f32,
    mem: f32,
    disk: f32,
    t: f64,
    scale: usize,
    event: Option<(&str, f64)>,
) -> std::io::Result<()> {
    let mut cv = Canvas::new(w, rows * 2);
    let mut g = Garden::new();
    g.tree_data = crate::ui::tree::TreeData::mock(disk, mem);
    let runs = [
        ("w2 s0", 0.62, St::Run),
        ("w2 s1", 0.57, St::Run),
        ("w4 s0", 1.0, St::Done),
        ("w4 s1", 0.38, St::Stall),
        ("w8 s0", 0.12, St::Run),
        ("w8 s1", 0.34, St::Dead),
    ];
    let sprouts: Vec<Sprout> = runs
        .iter()
        .enumerate()
        .map(|(i, r)| Sprout { key: r.0.into(), x: 8 + i as i32 * 15, i: i as f32, st: r.2, frac: r.1, lbfgs: false, health: Default::default() })
        .collect();
    let beds = vec![
        Bed { name: "llm-finetune".into(), x0: 4, x1: 97, sprouts, bees_fly: 2, bees_rest: 0, idle: false, hidden: 0, lift: 0, calls: vec![] },
        Bed { name: "web-app".into(), x0: 100, x1: 130, sprouts: vec![], bees_fly: 0, bees_rest: 2, idle: true, hidden: 0, lift: 0, calls: vec![] },
    ];
    let si = SceneIn {
        t,
        hour,
        heat: level,
        change_t: -9.0,
        mem,
        disk,
        disk_low: if disk < 0.1 { 1.0 } else { 0.0 },
        cpu: [0.12, 0.62, 0.88, 0.99][level.round().clamp(0.0, 3.0) as usize],
        beds: &beds,
        weeds: [[6.0, 119.0, 160.0, 190.0][level as usize], [4.0, 40.0, 45.0, 60.0][level as usize], [2.0, 13.0, 30.0, 55.0][level as usize]],
        right_x: (w - 36).max(135),
        compact: false,
        fade: 1.0,
        season: crate::ui::garden::Season::now(),
    };
    if let Some((ev, at)) = event {
        // draw once to establish geometry, then fire the event at t - at and redraw at each step
        let t0 = t - at;
        let mut si0 = SceneIn { t: t0, ..si };
        g.draw(&mut cv, &si0);
        let k = "w2 s1";
        match ev {
            "plant" => g.ev_plant(k, 23, t0),
            "finish" => g.ev_finish(k, 23, 0.57, t0),
            "wilt" => g.ev_wilt(k, 23, 2, t0),
            "stage" => g.ev_stage(k, 23, 3, t0),
            "phase" => g.ev_phase(k, 23, t0),
            "batch" => g.ev_batch(&beds, "llm-finetune", "batch".into(), t0),
            other => {
                if let Some(kind) = crate::ui::choreo::Kind::parse(other) {
                    g.ev_tree(kind, t0, Some(28.0)); // the Seedwyrm drops its seed on the w2 s1 sprout
                }
            }
        }
        // intermediate draws so particles spawned mid-way exist
        let mut tt = t0;
        while tt < t {
            si0.t = tt;
            g.draw(&mut cv, &si0);
            tt += 0.05;
        }
        let mut b2 = beds.clone();
        if ev == "finish" || ev == "batch" {
            for s in b2[0].sprouts.iter_mut() {
                if ev == "batch" || s.key == k {
                    s.st = St::Done;
                }
            }
        }
        if ev == "wilt" {
            b2[0].sprouts[1].st = St::Dead;
        }
        let si2 = SceneIn { beds: &b2, ..si };
        g.draw(&mut cv, &si2);
    } else {
        g.draw(&mut cv, &si);
    }
    let (iw, ih) = (w as usize * scale, cv.h as usize * scale);
    let mut img = vec![0u8; iw * ih * 3];
    for y in 0..ih {
        for x in 0..iw {
            let c = cv.get((x / scale) as i32, (y / scale) as i32);
            let i = (y * iw + x) * 3;
            img[i] = c[0].clamp(0.0, 255.0) as u8;
            img[i + 1] = c[1].clamp(0.0, 255.0) as u8;
            img[i + 2] = c[2].clamp(0.0, 255.0) as u8;
        }
    }
    let _ = BG;
    write_png(path, iw, ih, &img)
}

/// Terminal-accurate vector frame (ImageMagick MVG): half blocks, partial blocks, braille and
/// box lines are exact rectangles, other glyphs are text in a monospace font. Used to make the
/// README images from the real views: `magick mvg:frame.mvg frame.png`.
///
/// `ROOTOP_SNAP_CELL=12x24`: the cell's size in px (10x20 unless set; a multiple of 4x8 keeps HD's
/// px square and even). `ROOTOP_SNAP_BASE=1`: everything but the letters goes into a picture
/// beside it (`frame.mvg.png`, which the frame names), so ImageMagick has only text to draw: the
/// same frame, many times sooner.
pub fn buffer_mvg(path: &str, buf: &Buffer, imgs: &[(&Canvas, ratatui::layout::Rect)], font: &str) -> std::io::Result<()> {
    use std::fmt::Write;
    let cell = std::env::var("ROOTOP_SNAP_CELL").ok().and_then(|v| v.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))));
    let (cw, ch): (i32, i32) = cell.filter(|c: &(i32, i32)| (4..=64).contains(&c.0) && (8..=128).contains(&c.1)).unwrap_or((10, 20));
    let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    let fgc = |c: Color| match c {
        Color::Rgb(..) | Color::Indexed(_) => col(c),
        _ => [214, 222, 204],
    };
    let (w, h) = (buf.area.width as i32, buf.area.height as i32);
    let mut m = String::new();
    let (iw, ih) = ((w * cw) as usize, (h * ch) as usize);
    let _ = writeln!(m, "viewbox 0 0 {iw} {ih}\nfont '{font}'\nfont-size {}\ntext-antialias 1\nstroke-antialias 0", 16.6 * ch as f32 / 20.0);
    let base = std::env::var("ROOTOP_SNAP_BASE").is_ok_and(|v| v == "1");
    let pic = std::cell::RefCell::new(vec![0u8; if base { iw * ih * 3 } else { 0 }]);
    if base {
        let _ = writeln!(m, "image Over 0,0 0,0 '{path}.png'");
    }
    let rect = |m: &mut String, c: [u8; 3], x0: i32, y0: i32, x1: i32, y1: i32| {
        if !base {
            let _ = writeln!(m, "fill '{}' rectangle {x0},{y0} {},{}", hex(c), x1 - 1, y1 - 1);
            return;
        }
        let mut pic = pic.borrow_mut();
        let (a, b) = (x0.clamp(0, iw as i32) as usize, x1.clamp(0, iw as i32) as usize);
        for y in y0.max(0) as usize..y1.clamp(0, ih as i32) as usize {
            pic[(y * iw + a) * 3..(y * iw + b.max(a)) * 3].chunks_exact_mut(3).for_each(|p| p.copy_from_slice(&c));
        }
    };
    // backgrounds, merged per row
    for y in 0..h {
        let mut x = 0;
        while x < w {
            let b = col(buf[(x as u16, y as u16)].bg);
            let mut x2 = x + 1;
            while x2 < w && col(buf[(x2 as u16, y as u16)].bg) == b {
                x2 += 1;
            }
            rect(&mut m, b, x * cw, y * ch, x2 * cw, (y + 1) * ch);
            x = x2;
        }
    }
    // graphics-mode pictures (the garden, the token page's jars): canvases as exact pixels (runs
    // of equal color merged)
    for &(cv, r) in imgs {
        // scene px → device px (HD's 4×8 px a cell needn't divide the cell evenly)
        let (pxc, pyr) = (cv.pxc.max(1), cv.pyr.max(1));
        let (ox, oy) = (r.x as i32 * cw, r.y as i32 * ch);
        let px = |x: i32, y: i32| {
            let c = cv.get(x, y);
            [c[0].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8, c[2].clamp(0.0, 255.0) as u8]
        };
        for y in 0..cv.h.min(r.height as i32 * cv.pyr) {
            let mut x = 0;
            while x < cv.w {
                let c = px(x, y);
                let mut x2 = x + 1;
                while x2 < cv.w && px(x2, y) == c {
                    x2 += 1;
                }
                rect(&mut m, c, ox + x * cw / pxc, oy + y * ch / pyr, ox + x2 * cw / pxc, oy + (y + 1) * ch / pyr);
                x = x2;
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            let c = &buf[(x as u16, y as u16)];
            let sym = c.symbol();
            let f = fgc(c.fg);
            let (px, py) = (x * cw, y * ch);
            let ch0 = sym.chars().next().unwrap_or(' ');
            let line = |m: &mut String, x0: i32, y0: i32, x1: i32, y1: i32| rect(m, f, x0, y0, x1 + 1, y1 + 1);
            let (mx, my) = (px + cw / 2, py + ch / 2);
            match ch0 {
                ' ' => {}
                '▀' => rect(&mut m, f, px, py, px + cw, py + ch / 2),
                '▄' => rect(&mut m, f, px, py + ch / 2, px + cw, py + ch),
                '█' => rect(&mut m, f, px, py, px + cw, py + ch),
                '▉'..='▏' => {
                    let e = match ch0 {
                        '▏' => 1,
                        '▎' => 2,
                        '▍' => 3,
                        '▌' => 4,
                        '▋' => 5,
                        '▊' => 6,
                        _ => 7,
                    };
                    rect(&mut m, f, px, py, px + (cw * e + 7) / 8, py + ch);
                }
                '▁'..='▇' => {
                    let e = ch0 as i32 - '▁' as i32 + 1;
                    rect(&mut m, f, px, py + ch - ch * e / 8, px + cw, py + ch);
                }
                '\u{2800}'..='\u{28FF}' => {
                    let bits = ch0 as u32 - 0x2800;
                    let dots = [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)];
                    for (k, (dx, dy)) in dots.iter().enumerate() {
                        if bits & (1 << k) != 0 {
                            let (x0, y0) = (px + (2 + dx * 4) * cw / 10, py + (2 + dy * 5) * ch / 20);
                            rect(&mut m, f, x0, y0, x0 + 3 * cw / 10, y0 + 3 * ch / 20);
                        }
                    }
                }
                '─' => line(&mut m, px, my, px + cw - 1, my),
                '│' => line(&mut m, mx, py, mx, py + ch - 1),
                '╭' | '┌' => {
                    line(&mut m, mx, my, px + cw - 1, my);
                    line(&mut m, mx, my, mx, py + ch - 1);
                }
                '╮' | '┐' => {
                    line(&mut m, px, my, mx, my);
                    line(&mut m, mx, my, mx, py + ch - 1);
                }
                '╰' | '└' => {
                    line(&mut m, mx, my, px + cw - 1, my);
                    line(&mut m, mx, py, mx, my);
                }
                '╯' | '┘' => {
                    line(&mut m, px, my, mx, my);
                    line(&mut m, mx, py, mx, my);
                }
                '├' => {
                    line(&mut m, mx, py, mx, py + ch - 1);
                    line(&mut m, mx, my, px + cw - 1, my);
                }
                '┤' => {
                    line(&mut m, mx, py, mx, py + ch - 1);
                    line(&mut m, px, my, mx, my);
                }
                '┬' => {
                    line(&mut m, px, my, px + cw - 1, my);
                    line(&mut m, mx, my, mx, py + ch - 1);
                }
                '┴' => {
                    line(&mut m, px, my, px + cw - 1, my);
                    line(&mut m, mx, py, mx, my);
                }
                _ => {
                    let s: String = sym
                        .chars()
                        .flat_map(|c| match c {
                            '\\' => vec!['\\', '\\'],
                            '"' => vec!['\\', '"'],
                            c => vec![c],
                        })
                        .collect();
                    let _ = writeln!(m, "fill '{}' text {},{} \"{}\"", hex(f), px, py + 15 * ch / 20, s);
                }
            }
        }
    }
    if base {
        write_png(&format!("{path}.png"), iw, ih, &pic.borrow())?;
    }
    std::fs::write(path, m)
}
