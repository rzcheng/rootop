//! Kitty graphics protocol output for the garden (Ghostty, kitty, WezTerm …).
//! The scene is rendered at 2× density (2×4 scene pixels per cell instead of 1×2 half blocks),
//! upscaled with nearest-neighbour to the terminal's real pixel size, and handed over through
//! POSIX shared memory (`t=s`): the escape sequence is ~100 bytes per image and the terminal
//! unlinks the memory after reading it.
//! The scene is converted to 8-bit once per frame and hashed; an unchanged picture is not sent.
//!
//! Optional tiling (`ROOTOP_TILE=16x4`, cells): the picture is cut into cell-aligned tiles, each
//! its own image, and only changed tiles are re-sent. Measured on the demo cycle (5-minute
//! averages, 80×24 … 200×60) it cuts the bytes handed to the terminal by 45–55% but leaves
//! rootop's own CPU unchanged (the extra shared-memory objects cost what the bytes saved), and
//! gives the terminal many more images to handle, so one image per frame stays the default.
use super::canvas::Canvas;
use ratatui::layout::Rect;
use std::ffi::CString;
use std::io::{self, Write};

/// Probe results gathered at startup (before the input reader starts).
#[derive(Clone, Copy, Debug, Default)]
pub struct Caps {
    pub graphics: bool,
    pub cell_w: u32,
    pub cell_h: u32,
    /// HD asked for (the default; `--sd` / `garden_density = "sd"` turns it off); it only applies with graphics and
    /// cells of at least 12×24 device px (see `Caps::hd_on`)
    pub hd: bool,
}

impl Caps {
    /// The Sky Garden at twice the density: opted in, a graphics terminal, and cells big enough
    /// that each HD scene px is still at least 3×3 device px.
    pub fn hd_on(&self) -> bool {
        self.hd && self.graphics && self.cell_w >= 12 && self.cell_h >= 24
    }
    /// Scene density: scene px per today-px. The one place it comes from; fixed at 1 (the layout
    /// stays at this density; HD (beta) draws its own scene at 2× over it, see `hd_on`).
    pub fn density(&self) -> i32 {
        1
    }
}

struct Tile {
    id: u32,
    /// cells, absolute (terminal coordinates)
    cells: Rect,
    /// scene pixel rectangle the tile shows (inclusive start, exclusive end)
    sx: (u32, u32),
    sy: (u32, u32),
    hash: u64,
    sent: bool,
}

pub struct Kitty {
    id: u32,
    cw: u32,
    ch: u32,
    seq: u64,
    last_area: Rect,
    last_scene: (i32, i32),
    placed: bool,
    tiles: Vec<Tile>,
    /// ids placed earlier that the current tiling no longer uses (deleted on the next frame)
    stale: Vec<u32>,
    /// the scene as 8-bit RGB, converted once per frame
    rgb: Vec<u8>,
    row: Vec<u8>,
    /// output pixel → scene pixel, per axis, for the current (image size, scene size)
    xmap: Vec<u32>,
    ymap: Vec<u32>,
    map_key: (u32, u32, i32, i32),
    /// tile size in cells; 0 = the whole picture in one image (default)
    tile: (u16, u16),
    /// automatic tiling for big pictures (no `ROOTOP_TILE`): tiles while most of the picture
    /// is still, one image while most of it moves (tiles then only add per-image overhead)
    auto: bool,
    /// the auto grid's scene rectangles and their hashes last frame
    grid: Vec<((u32, u32), (u32, u32))>,
    grid_h: Vec<u64>,
    /// eased share of grid blocks that changed per frame, and frames since the last switch
    busy: f32,
    hold: u32,
}

/// Auto tiling: pictures of at least this many output pixels (a Retina-sized garden), tiles of
/// about a quarter of the width by 6 rows, switching with hysteresis.
const AUTO_MIN_PX: u32 = 1_000_000;
const AUTO_ROWS: u16 = 6;
const AUTO_TILED_BELOW: f32 = 0.85;
const AUTO_WHOLE_ABOVE: f32 = 0.95;
const AUTO_HOLD: u32 = 24;

fn auto_cols(width: u16) -> u16 {
    width.div_ceil(4).max(16)
}

/// FNV-style hash of a scene rectangle of the 8-bit picture, a word at a time.
fn hash_rect(rgb: &[u8], w3: usize, sx: (u32, u32), sy: (u32, u32)) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325 ^ ((sx.0 as u64) << 32 | sy.0 as u64);
    for y in sy.0..sy.1 {
        let row = &rgb[y as usize * w3 + sx.0 as usize * 3..y as usize * w3 + sx.1 as usize * 3];
        let (words, rest) = row.as_chunks::<8>();
        for c in words {
            h = (h ^ u64::from_le_bytes(*c)).wrapping_mul(0x100000001b3).rotate_left(29);
        }
        for &b in rest {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
    }
    h
}

fn b64(s: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(s.len().div_ceil(3) * 4);
    for c in s.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}

impl Kitty {
    /// `id`: a fixed image id per picture (garden 7310, tower 7311), replaced in place each frame.
    /// When tiled, tile 0 uses it and the others `id * 1000 + k`, so pictures never share ids.
    pub fn new(caps: Caps, id: u32) -> Self {
        // `ROOTOP_TILE=WxH` fixes a tiling (cells), `ROOTOP_TILE=off` keeps one image always
        let tile_env = std::env::var("ROOTOP_TILE").ok();
        let auto_ok = tile_env.as_deref() != Some("off");
        let tile =
            std::env::var("ROOTOP_TILE").ok().and_then(|v| v.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((0, 0));
        Kitty {
            id,
            cw: caps.cell_w.max(1),
            ch: caps.cell_h.max(1),
            seq: 0,
            last_area: Rect::default(),
            last_scene: (0, 0),
            placed: false,
            tiles: vec![],
            stale: vec![],
            rgb: vec![],
            row: vec![],
            xmap: vec![],
            ymap: vec![],
            map_key: (0, 0, 0, 0),
            auto: auto_ok && tile == (0, 0),
            tile,
            grid: vec![],
            grid_h: vec![],
            busy: 1.0,
            hold: 0,
        }
    }

    fn tile_id(&self, k: u32) -> u32 {
        if k == 0 { self.id } else { self.id * 1000 + k }
    }

    /// Cut `area` into cell-aligned tiles and work out the scene pixels each one shows, with the
    /// same output→scene mapping the whole picture would use.
    fn retile(&mut self, cv: &Canvas, area: Rect, iw: u32, ih: u32) {
        let old: Vec<u32> = if self.placed { self.tiles.iter().map(|t| t.id).collect() } else { vec![] };
        self.tiles.clear();
        for (k, (cells, sx, sy)) in Kitty::cut(cv, area, iw, ih, self.tile).into_iter().enumerate() {
            self.tiles.push(Tile { id: self.tile_id(k as u32), cells, sx, sy, hash: 0, sent: false });
        }
        // ids the new tiling no longer places are removed once the new ones are up
        let live: Vec<u32> = self.tiles.iter().map(|t| t.id).collect();
        self.stale.extend(old.into_iter().filter(|i| !live.contains(i)));
    }

    /// Cell-aligned pieces of `area` of `tile` cells (0 = whole), with their scene pixels.
    #[allow(clippy::type_complexity)]
    fn cut(cv: &Canvas, area: Rect, iw: u32, ih: u32, tile: (u16, u16)) -> Vec<(Rect, (u32, u32), (u32, u32))> {
        let mut v = vec![];
        let map_x = |gx: u32| (gx as u64 * cv.w as u64 / iw as u64) as u32;
        let map_y = |gy: u32| (gy as u64 * cv.h as u64 / ih as u64) as u32;
        let (pw, ph) = (iw / area.width.max(1) as u32, ih / area.height.max(1) as u32);
        let tcols = if tile.0 == 0 { area.width } else { tile.0 };
        let trows = if tile.1 == 0 { area.height } else { tile.1 };
        let mut ty = 0u16;
        while ty < area.height {
            let th = trows.min(area.height - ty);
            let mut tx = 0u16;
            while tx < area.width {
                let tw = tcols.min(area.width - tx);
                let (gx0, gx1) = (tx as u32 * pw, (tx + tw) as u32 * pw);
                let (gy0, gy1) = (ty as u32 * ph, (ty + th) as u32 * ph);
                v.push((Rect { x: area.x + tx, y: area.y + ty, width: tw, height: th }, (map_x(gx0), map_x(gx1 - 1) + 1), (map_y(gy0), map_y(gy1 - 1) + 1)));
                tx += tw;
            }
            ty += th;
        }
        v
    }

    /// Show the canvas over the cell rectangle `area` (cells). Skips an unchanged picture (or,
    /// when tiled, unchanged tiles).
    pub fn show<W: Write>(&mut self, out: &mut W, cv: &Canvas, area: Rect) -> io::Result<()> {
        // native: upscale to the terminal's pixel size ourselves (never blurred by the terminal);
        // scene (debug): one scene-sized image, scaled by the terminal
        let scene = std::env::var("ROOTOP_KITTY_SCALE").map(|v| v == "scene").unwrap_or(false);
        if area.width == 0 || area.height == 0 || cv.w <= 0 || cv.h <= 0 {
            return Ok(());
        }
        let (iw, ih) = (area.width as u32 * self.cw, area.height as u32 * self.ch);
        if area != self.last_area || (cv.w, cv.h) != self.last_scene || self.tiles.is_empty() {
            if scene {
                let old: Vec<u32> = if self.placed { self.tiles.iter().map(|t| t.id).collect() } else { vec![] };
                self.tiles = vec![Tile { id: self.id, cells: area, sx: (0, cv.w as u32), sy: (0, cv.h as u32), hash: 0, sent: false }];
                self.stale.extend(old.into_iter().filter(|&i| i != self.id));
            } else {
                self.retile(cv, area, iw, ih);
            }
            self.last_area = area;
            self.last_scene = (cv.w, cv.h);
            self.grid.clear();
        }
        // the nearest-neighbour mapping, computed once per size instead of a division per pixel
        if !scene && self.map_key != (iw, ih, cv.w, cv.h) {
            self.xmap = (0..iw).map(|x| (x as u64 * cv.w as u64 / iw as u64) as u32).collect();
            self.ymap = (0..ih).map(|y| (y as u64 * cv.h as u64 / ih as u64) as u32).collect();
            self.map_key = (iw, ih, cv.w, cv.h);
        }
        #[cfg(test)]
        let mut prof = super::golden::Prof::start();
        // the scene as 8-bit RGB, once
        let n = (cv.w * cv.h) as usize;
        self.rgb.resize(n * 3, 0);
        for (d, p) in self.rgb.as_chunks_mut::<3>().0.iter_mut().zip(cv.px.iter()) {
            d[0] = p[0].clamp(0.0, 255.0) as u8;
            d[1] = p[1].clamp(0.0, 255.0) as u8;
            d[2] = p[2].clamp(0.0, 255.0) as u8;
        }
        #[cfg(test)]
        prof.mark("kitty: to u8");
        let w3 = cv.w as usize * 3;
        // auto tiling: measure how much of the picture moves, switch with hysteresis
        let auto = self.auto && !scene && iw * ih >= AUTO_MIN_PX;
        if auto {
            if self.grid.is_empty() {
                let g = Kitty::cut(cv, area, iw, ih, (auto_cols(area.width), AUTO_ROWS));
                self.grid = g.into_iter().map(|(_, sx, sy)| (sx, sy)).collect();
                self.grid_h = vec![0; self.grid.len()];
            }
            let mut changed = 0;
            for (k, &(sx, sy)) in self.grid.iter().enumerate() {
                let h = hash_rect(&self.rgb, w3, sx, sy);
                changed += (h != self.grid_h[k]) as usize;
                self.grid_h[k] = h;
            }
            self.busy += (changed as f32 / self.grid.len().max(1) as f32 - self.busy) * 0.15;
            self.hold = self.hold.saturating_add(1);
            let tiled = self.tile != (0, 0);
            if self.hold > AUTO_HOLD && ((!tiled && self.busy < AUTO_TILED_BELOW) || (tiled && self.busy > AUTO_WHOLE_ABOVE)) {
                self.tile = if tiled { (0, 0) } else { (auto_cols(area.width), AUTO_ROWS) };
                self.retile(cv, area, iw, ih);
                self.hold = 0;
            }
        }
        let use_grid = auto && self.tile != (0, 0) && self.grid.len() == self.tiles.len();
        for i in 0..self.tiles.len() {
            let t = &self.tiles[i];
            let h = if use_grid { self.grid_h[i] } else { hash_rect(&self.rgb, w3, t.sx, t.sy) };
            #[cfg(test)]
            prof.mark("kitty: hash");
            if t.sent && t.hash == h {
                continue;
            }
            let sent = self.send_tile(out, cv, i, iw, ih, scene)?;
            #[cfg(test)]
            prof.mark("kitty: upscale+shm");
            if sent {
                self.tiles[i].hash = h;
                self.tiles[i].sent = true;
                self.placed = true;
            }
        }
        // placements the tiling no longer uses go after the new ones are up (no blank frame)
        for id in std::mem::take(&mut self.stale) {
            write!(out, "\x1b_Ga=d,d=I,i={id},q=2\x1b\\")?;
        }
        out.flush()
    }

    /// Transmit one tile through a fresh shared-memory object and place it. Returns false when
    /// the shared memory could not be made (the tile is retried next frame).
    fn send_tile<W: Write>(&mut self, out: &mut W, cv: &Canvas, i: usize, iw: u32, ih: u32, scene: bool) -> io::Result<bool> {
        let t = &self.tiles[i];
        let (tw, th) = if scene { (cv.w as u32, cv.h as u32) } else { (t.cells.width as u32 * self.cw, t.cells.height as u32 * self.ch) };
        let (gx0, gy0) = ((t.cells.x - self.last_area.x) as u32 * self.cw, (t.cells.y - self.last_area.y) as u32 * self.ch);
        let size = (tw * th * 3) as usize;
        self.seq = self.seq.wrapping_add(1);
        // unique per picture: the garden and the tower count frames separately (macOS caps
        // shm names at 31 bytes; this stays under 30)
        let name = format!("/rootop-{}-{}-{}", std::process::id(), t.id, self.seq % 1_000_000);
        let cname = CString::new(name.clone()).unwrap();
        let w3 = cv.w as usize * 3;
        self.row.resize(tw as usize * 3, 0);
        unsafe {
            let fd = libc::shm_open(cname.as_ptr(), libc::O_CREAT | libc::O_EXCL | libc::O_RDWR, 0o600 as libc::c_uint);
            if fd < 0 {
                return Ok(false);
            }
            if libc::ftruncate(fd, size as libc::off_t) != 0 {
                libc::close(fd);
                libc::shm_unlink(cname.as_ptr());
                return Ok(false);
            }
            let map = libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0);
            libc::close(fd);
            if map == libc::MAP_FAILED {
                libc::shm_unlink(cname.as_ptr());
                return Ok(false);
            }
            let dst = std::slice::from_raw_parts_mut(map as *mut u8, size);
            // nearest-neighbour upscale with the picture's global mapping: one source row is built
            // once and copied for each output row it covers
            let mut last_sy = u32::MAX;
            let _ = (iw, ih);
            for y in 0..th as usize {
                let sy = if scene { y as u32 } else { self.ymap[gy0 as usize + y] };
                if sy != last_sy {
                    let base = sy as usize * w3;
                    let src = &self.rgb[base..base + w3];
                    if scene {
                        self.row.copy_from_slice(&src[..tw as usize * 3]);
                    } else {
                        let xs = &self.xmap[gx0 as usize..gx0 as usize + tw as usize];
                        for (d, &sx) in self.row.as_chunks_mut::<3>().0.iter_mut().zip(xs) {
                            let i = sx as usize * 3;
                            *d = [src[i], src[i + 1], src[i + 2]];
                        }
                    }
                    last_sy = sy;
                }
                dst[y * tw as usize * 3..(y + 1) * tw as usize * 3].copy_from_slice(&self.row);
            }
            libc::munmap(map, size);
        }
        // save cursor, move to the tile, transmit+place (z=-1: under the text, so labels and pills
        // drawn as cells stay readable), restore cursor. q=2: no replies.
        write!(
            out,
            "\x1b7\x1b[{};{}H\x1b_Ga=T,i={},p=1,f=24,t=s,s={tw},v={th},c={},r={},S={size},C=1,q=2,z=-1;{}\x1b\\\x1b8",
            t.cells.y + 1,
            t.cells.x + 1,
            t.id,
            t.cells.width,
            t.cells.height,
            b64(name.as_bytes())
        )?;
        Ok(true)
    }

    /// Forget what was sent (after the screen was cleared): the next `show` re-sends every tile.
    pub fn invalidate(&mut self) {
        for t in self.tiles.iter_mut() {
            t.sent = false;
        }
    }

    /// Remove the picture (view without a garden, exit).
    pub fn hide<W: Write>(&mut self, out: &mut W) -> io::Result<()> {
        if self.placed {
            for id in self.tiles.iter().map(|t| t.id).chain(std::mem::take(&mut self.stale)) {
                write!(out, "\x1b_Ga=d,d=I,i={id},q=2\x1b\\")?;
            }
            out.flush()?;
            self.placed = false;
            for t in self.tiles.iter_mut() {
                t.sent = false;
            }
        }
        Ok(())
    }
}

/// Parse the replies of the startup probe: kitty graphics query + CSI 16 t (cell size in pixels).
pub fn parse_caps(reply: &str) -> Caps {
    let mut c = Caps { graphics: reply.contains("_Gi=31;OK"), ..Default::default() };
    if let Some(i) = reply.find("\x1b[6;") {
        let rest = &reply[i + 4..];
        if let Some(end) = rest.find('t') {
            let mut it = rest[..end].split(';');
            let h = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            let w = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            c.cell_w = w;
            c.cell_h = h;
        }
    }
    if c.cell_w == 0 || c.cell_h == 0 {
        c.graphics = false;
    }
    c
}

/// The probe sent at startup: graphics query, cell size, then primary DA as a terminator that
/// every terminal answers (so terminals without graphics support do not leave us waiting).
///
/// The graphics query asks about the medium the frames really use, shared memory (`t=s`), with
/// a one-pixel object made for it. A terminal that takes kitty graphics but can't read our
/// shared memory (one drawn in a web page such as xterm.js, or any terminal across SSH) answers
/// with an error, and the garden stays in half blocks. Asking about inline data instead would
/// get an OK there, and every frame after it would be a shared-memory object nobody reads or
/// unlinks. Returns the probe and the object's name, for `end_probe`.
pub fn probe() -> (String, Option<CString>) {
    const REST: &str = "\x1b[16t\x1b[c";
    let name = format!("/rootop-{}-probe", std::process::id());
    let cname = CString::new(name.clone()).unwrap();
    let made = unsafe {
        libc::shm_unlink(cname.as_ptr()); // a leftover from a crashed run with this pid
        let fd = libc::shm_open(cname.as_ptr(), libc::O_CREAT | libc::O_EXCL | libc::O_RDWR, 0o600 as libc::c_uint);
        if fd < 0 {
            false
        } else {
            let ok = libc::ftruncate(fd, 3) == 0;
            libc::close(fd);
            if !ok {
                libc::shm_unlink(cname.as_ptr());
            }
            ok
        }
    };
    if !made {
        // no shared memory here: no graphics either, just the cell size
        return (REST.to_string(), None);
    }
    (format!("\x1b_Gi=31,s=1,v=1,a=q,t=s,f=24,S=3;{}\x1b\\{REST}", b64(name.as_bytes())), Some(cname))
}

/// After the probe's replies are in: unlink its object, in case the terminal didn't read it.
pub fn end_probe(name: Option<CString>) {
    if let Some(n) = name {
        unsafe {
            libc::shm_unlink(n.as_ptr());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The probe asks about shared memory with a real object, which `end_probe` removes.
    #[test]
    fn probe_asks_about_shared_memory() {
        let (q, name) = probe();
        let name = name.expect("shared memory is available here");
        let shm = name.to_str().unwrap().to_string();
        assert!(q.starts_with("\x1b_Gi=31,s=1,v=1,a=q,t=s,f=24,S=3;"));
        assert!(q.contains(&b64(shm.as_bytes())));
        assert!(q.ends_with("\x1b[16t\x1b[c"));
        let exists = |n: &CString| unsafe {
            let fd = libc::shm_open(n.as_ptr(), libc::O_RDONLY, 0);
            if fd >= 0 {
                libc::close(fd);
            }
            fd >= 0
        };
        assert!(exists(&name));
        end_probe(Some(name.clone()));
        assert!(!exists(&name));
    }

    /// Read back every tile placed in `out` from its shared memory into a full picture.
    fn composite(out: &[u8], k: &Kitty, area: Rect, pic: &mut [u8]) -> usize {
        let s = String::from_utf8_lossy(out).to_string();
        let iw = area.width as usize * k.cw as usize;
        let mut n = 0;
        for part in s.split("\x1b7\x1b[").skip(1) {
            let (pos, rest) = part.split_once('H').unwrap();
            let (r, c): (usize, usize) = pos.split_once(';').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap();
            let get = |key: &str| rest.split([',', ';']).find_map(|f| f.strip_prefix(key)).unwrap().parse::<usize>().unwrap();
            let (tw, th, size) = (get("s="), get("v="), get("S="));
            let b = rest.split(';').nth(1).unwrap().split('\x1b').next().unwrap();
            let name = String::from_utf8(
                b.as_bytes()
                    .chunks(4)
                    .flat_map(|q| {
                        let v = |ch: u8| "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".find(ch as char).map(|i| i as u32);
                        let d: Vec<u32> = q.iter().filter_map(|&ch| v(ch)).collect();
                        let x = d.iter().enumerate().fold(0u32, |a, (i, &e)| a | e << (18 - 6 * i));
                        let bytes = [(x >> 16) as u8, (x >> 8) as u8, x as u8];
                        bytes[..d.len() - 1].to_vec()
                    })
                    .collect(),
            )
            .unwrap();
            let cn = CString::new(name).unwrap();
            unsafe {
                let fd = libc::shm_open(cn.as_ptr(), libc::O_RDONLY, 0);
                assert!(fd >= 0);
                let map = libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ, libc::MAP_SHARED, fd, 0);
                libc::close(fd);
                libc::shm_unlink(cn.as_ptr());
                let src = std::slice::from_raw_parts(map as *const u8, size);
                let (ox, oy) = ((c - 1 - area.x as usize) * k.cw as usize, (r - 1 - area.y as usize) * k.ch as usize);
                for y in 0..th {
                    let d0 = ((oy + y) * iw + ox) * 3;
                    pic[d0..d0 + tw * 3].copy_from_slice(&src[y * tw * 3..(y + 1) * tw * 3]);
                }
                libc::munmap(map, size);
            }
            n += 1;
        }
        n
    }

    #[test]
    fn tiles_reassemble_the_exact_upscaled_picture_and_unchanged_tiles_are_not_resent() {
        let caps = Caps { graphics: true, cell_w: 14, cell_h: 34, hd: false };
        let area = Rect { x: 3, y: 2, width: 37, height: 11 };
        let mut cv = Canvas::new(area.width as i32 * 2, area.height as i32 * 4);
        let mut seed = 7u32;
        for y in 0..cv.h {
            for x in 0..cv.w {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                cv.set(x, y, [(seed >> 24) as f32, (seed >> 16 & 255) as f32, (seed >> 8 & 255) as f32]);
            }
        }
        let mut k = Kitty::new(caps, 7310);
        k.tile = (16, 4);
        let mut out = vec![];
        k.show(&mut out, &cv, area).unwrap();
        let (iw, ih) = (area.width as usize * 14, area.height as usize * 34);
        let mut pic = vec![0u8; iw * ih * 3];
        let n = composite(&out, &k, area, &mut pic);
        assert_eq!(n, 3 * 3, "37×11 cells in 16×4 tiles");
        for y in 0..ih {
            for x in 0..iw {
                let c = cv.get((x * cv.w as usize / iw) as i32, (y * cv.h as usize / ih) as i32);
                let i = (y * iw + x) * 3;
                assert_eq!(&pic[i..i + 3], &[c[0] as u8, c[1] as u8, c[2] as u8], "pixel {x},{y}");
            }
        }
        // the same frame again: nothing is sent
        let mut out2 = vec![];
        k.show(&mut out2, &cv, area).unwrap();
        assert_eq!(composite(&out2, &k, area, &mut pic), 0);
        // one scene pixel changes: exactly one tile goes out
        cv.set(40, 5, [1.0, 2.0, 3.0]);
        let mut out3 = vec![];
        k.show(&mut out3, &cv, area).unwrap();
        assert_eq!(composite(&out3, &k, area, &mut pic), 1);
    }

    #[test]
    fn big_pictures_tile_while_still_and_go_whole_while_busy() {
        let caps = Caps { graphics: true, cell_w: 14, cell_h: 34, hd: false };
        let area = Rect { x: 0, y: 1, width: 120, height: 30 };
        let mut cv = Canvas::new(240, 120);
        let mut k = Kitty::new(caps, 7397);
        k.tile = (0, 0);
        k.auto = true;
        let frame = |k: &mut Kitty, cv: &Canvas| {
            let mut out = vec![];
            k.show(&mut out, cv, area).unwrap();
            let s = String::from_utf8_lossy(&out).to_string();
            unlink_names(&s);
            s
        };
        // a still picture with one small moving thing: tiles after the hold
        let mut switched = None;
        for f in 0..60 {
            cv.set(f % 10, 5, [f as f32 * 3.0, 0.0, 0.0]);
            let s = frame(&mut k, &cv);
            if k.tile != (0, 0) && switched.is_none() {
                switched = Some(f);
                // the switch frame places every tile, then removes the whole image's extra ids
                assert!(s.matches("a=T").count() > 1);
            }
        }
        assert!(switched.is_some_and(|f| f >= AUTO_HOLD as i32), "{switched:?}");
        let s = frame(&mut k, &cv);
        assert!(s.matches("a=T").count() <= 1, "only the changed tile goes out");
        // everything moves: back to one image
        for f in 0..60 {
            for y in 0..cv.h {
                for x in 0..cv.w {
                    cv.set(x, y, [((x + y + f) % 200) as f32, 0.0, 0.0]);
                }
            }
            frame(&mut k, &cv);
        }
        assert_eq!(k.tile, (0, 0));
        cv.set(0, 0, [7.0, 7.0, 7.0]);
        let s = frame(&mut k, &cv);
        assert_eq!(s.matches("a=T").count(), 1, "one image while busy");
    }

    /// Unlink the shared memory named in kitty output (no terminal reads it in tests).
    fn unlink_names(s: &str) {
        for part in s.split("t=s,").skip(1) {
            let Some(b) = part.split(';').nth(1).and_then(|x| x.split('\x1b').next()) else { continue };
            let bytes: Vec<u8> = b
                .as_bytes()
                .chunks(4)
                .flat_map(|q| {
                    let v = |ch: u8| "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".find(ch as char).map(|i| i as u32);
                    let d: Vec<u32> = q.iter().filter_map(|&ch| v(ch)).collect();
                    let x = d.iter().enumerate().fold(0u32, |a, (i, &e)| a | e << (18 - 6 * i));
                    [(x >> 16) as u8, (x >> 8) as u8, x as u8][..d.len().saturating_sub(1)].to_vec()
                })
                .collect();
            if let Ok(c) = CString::new(bytes) {
                unsafe {
                    libc::shm_unlink(c.as_ptr());
                }
            }
        }
    }

    #[test]
    fn default_is_one_image_with_the_picture_id() {
        let caps = Caps { graphics: true, cell_w: 14, cell_h: 34, hd: false };
        let area = Rect { x: 0, y: 1, width: 80, height: 22 };
        let mut cv = Canvas::new(160, 88);
        cv.set(3, 3, [200.0, 10.0, 10.0]);
        // its own id: tests run in parallel in one process, and frame names are per picture
        let mut k = Kitty::new(caps, 7399);
        let mut out = vec![];
        k.show(&mut out, &cv, area).unwrap();
        let s = String::from_utf8_lossy(&out).to_string();
        assert_eq!(s.matches("a=T").count(), 1);
        assert!(s.contains("i=7399,"));
        let mut pic = vec![0u8; 80 * 14 * 22 * 34 * 3];
        composite(&out, &k, area, &mut pic);
        let mut out2 = vec![];
        k.show(&mut out2, &cv, area).unwrap();
        assert!(out2.is_empty(), "unchanged frame sends nothing");
    }
}
