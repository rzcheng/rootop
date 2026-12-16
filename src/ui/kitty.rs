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
//!
//! Patches (`Kitty::patched`, the Rootworks): most of that picture is still at any moment, with
//! small things moving all over it, which any fixed grid cuts badly. One image holds the whole
//! picture; each frame the changed cells are gathered into a few rectangles and laid over it as
//! small images, each frame's above the last (`z` counts up, far below the text's). An image that
//! newer ones have covered completely is reused for the next patch. See `Patches`.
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
    /// stays at this density; HD draws its own scene at 2× over it, see `hd_on`).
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
    /// for the current (image size, scene size): where each scene px starts across the picture (see
    /// `widen`), and the scene row each output row shows
    runs: Vec<u32>,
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
    /// send only what changed, as small images over the first (`Kitty::patched`)
    patch: Option<Patches>,
}

/// What a patched picture has on screen.
#[derive(Default)]
struct Patches {
    /// the scene as last sent, 8-bit RGB (empty: nothing sent yet)
    prev: Vec<u8>,
    /// live images by slot: how many cells of the picture still show it (0: covered, free to reuse)
    shown: Vec<u32>,
    /// the slot each cell of the picture shows
    owner: Vec<u16>,
    /// cells held by all live images, covered or not (what the terminal keeps in memory)
    held: Vec<u32>,
    z: i32,
    frame: u32,
    /// what the images lying about in each block have cost since it was last sent afresh (see
    /// `Patches::tidy`)
    debt: Vec<u32>,
    /// this frame's changed cells, and the rectangles gathered from them
    dirty: Vec<bool>,
    rects: Vec<Rect>,
}

impl Patches {
    /// Older images that still show a little are drawn in every frame: what each block's have cost
    /// so far is added up (`debt`), and once that is more than sending their place afresh, so it
    /// is, with this frame's patches (`rects`, over a picture `w` cells wide). The same for a big
    /// image of which little shows, when the images hold more than `most` cells.
    fn tidy(&mut self, w: u16, most: u32) {
        let area = |r: &Rect| r.width as u32 * r.height as u32;
        let h = (self.owner.len() / w.max(1) as usize) as u16;
        // where each image still shows
        let mut seen: Vec<Option<Rect>> = vec![None; self.shown.len()];
        for (y, row) in (0u16..).zip(self.owner.chunks(w as usize)) {
            let mut x = 0;
            while x < w {
                let o = row[x as usize];
                let x0 = x;
                while x < w && row[x as usize] == o {
                    x += 1;
                }
                if let Some(s) = seen.get_mut(o as usize) {
                    let r = Rect { x: x0, y, width: x - x0, height: 1 };
                    *s = Some(s.map_or(r, |s| s.union(r)));
                }
            }
        }
        let (bw, bh) = PATCH_BLOCK;
        let cols = w.div_ceil(bw) as usize;
        let mut crowd: Vec<(u32, Option<Rect>)> = vec![(0, None); cols * h.div_ceil(bh) as usize];
        self.debt.resize(crowd.len(), 0);
        for r in seen.iter().flatten().filter(|r| r.width <= bw && r.height <= bh) {
            let b = ((r.y + r.height / 2) / bh) as usize * cols + ((r.x + r.width / 2) / bw) as usize;
            let c = &mut crowd[b];
            *c = (c.0 + 1, Some(c.1.map_or(*r, |q| q.union(*r))));
        }
        for (debt, (n, r)) in self.debt.iter_mut().zip(crowd) {
            *debt += n.saturating_sub(2) * PATCH_LIVE;
            if let Some(r) = r.filter(|r| *debt > area(r) + PATCH_SEND) {
                *debt = 0;
                self.rects.push(r);
            }
        }
        let mut held: u32 = self.held.iter().sum();
        if held > most {
            let mut big: Vec<(u32, Rect)> = self.held.iter().zip(&seen).filter_map(|(h, s)| Some((*h, (*s)?))).filter(|(h, r)| area(r) * 3 < *h).collect();
            big.sort_by_key(|(h, _)| std::cmp::Reverse(*h));
            for (h, r) in big {
                if held <= most / 4 * 3 {
                    break;
                }
                held -= h;
                self.rects.push(r);
            }
        }
        join(&mut self.rects);
    }
}

/// What an image costs the terminal, in cells of pixels: to send one, and to have one up, changed
/// or not, in every frame. Measured in Ghostty (CPU per frame, 16x34-pixel cells): a cell 1.5 us,
/// sending an image 50 us, each image on screen 30 us.
const PATCH_SEND: u32 = 35;
const PATCH_LIVE: u32 = 20;
/// So two patches are worth joining when it adds fewer cells than this.
const PATCH_COST: u32 = PATCH_SEND + PATCH_LIVE / 2;
/// The first image's depth: above the cells' background, below the text, with a year of frames
/// at 30 a second between it and the depth every other picture uses.
const PATCH_Z: i32 = -1_000_000_000;

/// A cell is sent again when a colour in it is more than this many of 255 levels off what is on
/// screen: light that breathes over a whole room changes by one level here and there in every
/// frame, which no one sees. It adds up against the sent picture, so it never drifts further off
/// than this, and everything goes out exact once in this many frames (a row of cells at a time, so
/// no frame has to carry it all).
const PATCH_FAINT: u8 = 2;
const PATCH_SWEEP: u32 = 96;
/// Where small leftovers of older images crowd, that block (cells) is sent afresh as one.
const PATCH_BLOCK: (u16, u16) = (40, 13);
/// The cells all images up may hold (the terminal keeps them in memory): so many, or three times
/// the picture if that is more.
const PATCH_HELD: u32 = 30_000;

/// Mark the cells (`N` bytes of a pixel row each) where two rows differ by more than `faint`.
fn mark<const N: usize>(a: &[u8], b: &[u8], row: &mut [bool], faint: u8) {
    for ((d, a), b) in row.iter_mut().zip(a.as_chunks::<N>().0).zip(b.as_chunks::<N>().0) {
        if !*d && a != b {
            *d = a.iter().zip(b).fold(0, |m, (a, b)| m.max(a.abs_diff(*b))) > faint;
        }
    }
}

/// Gather the changed cells (`dirty`, rows of `w`) into rectangles that cover them all: from one
/// round them all, cut in two wherever the cells that leaves out cost more than another image
/// does, and so on with each part; then any two that are cheaper as one are joined.
fn gather(dirty: &[bool], w: u16, out: &mut Vec<Rect>) {
    let area = |r: &Rect| r.width as u32 * r.height as u32;
    out.clear();
    let mut todo = vec![Rect { x: 0, y: 0, width: w, height: (dirty.len() / w.max(1) as usize) as u16 }];
    // the changed cells' reach in each column and row of the part at hand: (first, last + 1)
    const NONE: (u16, u16) = (u16::MAX, 0);
    let wide = |a: (u16, u16), b: (u16, u16)| (a.0.min(b.0), a.1.max(b.1));
    let (mut cols, mut rows) = (vec![], vec![]);
    while let Some(r) = todo.pop() {
        cols.clear();
        cols.resize(r.width as usize, NONE);
        rows.clear();
        rows.resize(r.height as usize, NONE);
        for y in 0..r.height {
            let at = (r.y + y) as usize * w as usize + r.x as usize;
            let row = &dirty[at..at + r.width as usize];
            let Some(a) = row.iter().position(|d| *d) else { continue };
            let b = row.iter().rposition(|d| *d).unwrap_or(a);
            rows[y as usize] = (a as u16, b as u16 + 1);
            for (c, _) in cols[a..=b].iter_mut().zip(&row[a..=b]).filter(|(_, d)| **d) {
                *c = wide(*c, (y, y + 1));
            }
        }
        let (x, y) = (reach(&cols), reach(&rows));
        if x.0 >= x.1 {
            continue;
        }
        let part = |x: (u16, u16), y: (u16, u16)| Rect { x: r.x + x.0, y: r.y + y.0, width: x.1 - x.0, height: y.1 - y.0 };
        let all = part(x, y);
        // the best cut: down between two columns, or across between two rows
        let mut best: Option<(u32, Rect, Rect)> = None;
        for (lines, (a, b), down) in [(&cols, x, true), (&rows, y, false)] {
            let lines = &lines[a as usize..b as usize];
            let n = lines.len();
            // how far the cells after each cut reach, from the back
            let mut after = vec![NONE; n + 1];
            for i in (0..n).rev() {
                after[i] = wide(lines[i], after[i + 1]);
            }
            let (mut before, mut end) = (NONE, 0);
            for i in 1..n {
                if lines[i - 1].1 > 0 {
                    (before, end) = (wide(before, lines[i - 1]), i);
                }
                // (only where something starts: the empty lines before it are in neither part)
                if lines[i].1 == 0 {
                    continue;
                }
                let cost = end as u32 * (before.1 - before.0) as u32 + (n - i) as u32 * (after[i].1 - after[i].0) as u32;
                if best.as_ref().is_none_or(|b| cost < b.0) {
                    let (p, q) = ((a, a + end as u16), (a + i as u16, b));
                    best = Some(if down { (cost, part(p, before), part(q, after[i])) } else { (cost, part(before, p), part(after[i], q)) });
                }
            }
        }
        match best {
            Some((cost, a, b)) if cost + PATCH_COST < area(&all) => todo.extend([a, b]),
            _ => out.push(all),
        }
    }
    join(out);
}

/// The first of what any of these lines reach, and the last + 1 (as an index range of lines).
fn reach(lines: &[(u16, u16)]) -> (u16, u16) {
    let a = lines.iter().position(|l| l.1 > 0);
    a.map_or((0, 0), |a| (a as u16, lines.iter().rposition(|l| l.1 > 0).unwrap_or(a) as u16 + 1))
}

/// Join any two rectangles that are cheaper as one image, until none are.
fn join(out: &mut Vec<Rect>) {
    let area = |r: &Rect| r.width as u32 * r.height as u32;
    let mut i = 0;
    while i < out.len() {
        let mut j = i + 1;
        let mut joined = false;
        while j < out.len() {
            let u = out[i].union(out[j]);
            if area(&u) <= area(&out[i]) + area(&out[j]) + PATCH_COST {
                out[i] = u;
                out.swap_remove(j);
                joined = true;
            } else {
                j += 1;
            }
        }
        if !joined {
            i += 1;
        }
    }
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

/// A row of scene px (`src`, RGB) as the output px `x0..x1` of it: scene px `i` is the output px
/// `runs[i]..runs[i + 1]`. `out` has room for 16 bytes more than that.
fn widen(src: &[u8], runs: &[u32], (x0, x1): (u32, u32), out: &mut [u8]) {
    // a px, six times over: multiplied by this
    const SIX: u128 = 1 | 1 << 24 | 1 << 48 | 1 << 72 | 1 << 96 | 1 << 120;
    // (the first run that ends past x0)
    let first = runs.partition_point(|&e| e <= x0).saturating_sub(1);
    let (mut at, all) = (0, (x1 - x0) as usize * 3);
    for (c, &end) in src.as_chunks::<3>().0[first..].iter().zip(&runs[first + 1..]) {
        // five px at a time, mostly once: the next run goes over what is too much
        let px = (u32::from_le_bytes([c[0], c[1], c[2], 0]) as u128).wrapping_mul(SIX).to_le_bytes();
        let end = (end - x0) as usize * 3;
        loop {
            out[at..at + 16].copy_from_slice(&px);
            at += 15;
            if at >= end || at >= all {
                break;
            }
        }
        if end >= all {
            return;
        }
        at = end;
    }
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
            runs: vec![],
            ymap: vec![],
            map_key: (0, 0, 0, 0),
            auto: auto_ok && tile == (0, 0),
            tile,
            grid: vec![],
            grid_h: vec![],
            busy: 1.0,
            hold: 0,
            patch: None,
        }
    }

    /// A picture that sends only what changed, as small images over the first (`ROOTOP_TILE`
    /// turns it off: a fixed tiling, or one image always).
    pub fn patched(caps: Caps, id: u32) -> Self {
        let patch = std::env::var("ROOTOP_TILE").is_err().then(Patches::default);
        Kitty { patch, ..Kitty::new(caps, id) }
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
            // (x shows scene px x * cv.w / iw: px i starts at the first x that does)
            self.runs = (0..=cv.w as u64).map(|i| (i * iw as u64).div_ceil(cv.w as u64) as u32).collect();
            self.ymap = (0..ih).map(|y| (y as u64 * cv.h as u64 / ih as u64) as u32).collect();
            self.map_key = (iw, ih, cv.w, cv.h);
        }
        #[cfg(test)]
        let mut prof = super::golden::Prof::start();
        // the scene as 8-bit RGB, once
        let n = (cv.w * cv.h) as usize;
        self.rgb.resize(n * 3, 0);
        for (d, p) in self.rgb.iter_mut().zip(cv.px.as_flattened()) {
            *d = *p as u8; // (the cast holds it to 0..=255)
        }
        #[cfg(test)]
        prof.mark("kitty: to u8");
        let w3 = cv.w as usize * 3;
        // (patches are cut on cell edges, so each cell must be a whole number of scene px)
        let whole_cells = (cv.w as u32).is_multiple_of(area.width as u32) && (cv.h as u32).is_multiple_of(area.height as u32);
        if !scene
            && whole_cells
            && let Some(mut p) = self.patch.take()
        {
            let r = self.show_patches(out, cv, area, &mut p);
            self.patch = Some(p);
            #[cfg(test)]
            prof.mark("kitty: patches");
            r?;
            return out.flush();
        }
        if self.patch.as_ref().is_some_and(|p| !p.held.is_empty()) {
            self.hide(out)?; // (it was patched until now: start clean)
        }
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
            let (id, cells) = (t.id, t.cells);
            let sent = self.send_tile(out, cv, id, cells, -1, scene)?;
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

    /// Send what changed since the last frame (`self.rgb` holds this one).
    fn show_patches<W: Write>(&mut self, out: &mut W, cv: &Canvas, area: Rect, p: &mut Patches) -> io::Result<()> {
        let (w, h) = (area.width as usize, area.height as usize);
        let (cpx, cpy) = (cv.w as usize / w * 3, cv.h as usize / h); // bytes across a cell, rows down it
        let w3 = cv.w as usize * 3;
        let fresh = p.prev.len() != self.rgb.len() || p.owner.len() != w * h || !self.tiles[0].sent;
        p.dirty.clear();
        p.dirty.resize(w * h, fresh);
        if fresh {
            p.owner.clear();
            p.owner.resize(w * h, u16::MAX);
            p.prev.resize(self.rgb.len(), 0);
            p.shown.fill(0); // (whatever was up before is covered now, and goes below)
        } else {
            p.frame = p.frame.wrapping_add(1);
            let exact = (p.frame % PATCH_SWEEP) as usize;
            for y in 0..h * cpy {
                let faint = if y / cpy % PATCH_SWEEP as usize == exact { 0 } else { PATCH_FAINT };
                let (a, b) = (&self.rgb[y * w3..(y + 1) * w3], &p.prev[y * w3..(y + 1) * w3]);
                if a != b {
                    let row = &mut p.dirty[y / cpy * w..(y / cpy + 1) * w];
                    match cpx {
                        12 => mark::<12>(a, b, row, faint), // HD: 4 px across a cell
                        6 => mark::<6>(a, b, row, faint),   // standard: 2
                        _ => row.iter_mut().zip(a.chunks_exact(cpx)).zip(b.chunks_exact(cpx)).for_each(|((d, a), b)| *d |= a != b),
                    }
                }
            }
        }
        gather(&p.dirty, area.width, &mut p.rects);
        if p.rects.is_empty() {
            return Ok(());
        }
        let cells = |r: &Rect| r.width as u32 * r.height as u32;
        let all = (w * h) as u32;
        let most = PATCH_HELD.max(all * 3);
        if !fresh {
            p.tidy(area.width, most);
        }
        // the whole picture instead when that costs less, or when the images hold too much even so
        let held: u32 = p.held.iter().sum();
        let cost: u32 = p.rects.iter().map(|r| cells(r) + PATCH_SEND).sum();
        if fresh || cost > all || held > most / 4 * 5 || p.z > -1000 {
            p.rects.clear();
            p.rects.push(Rect { x: 0, y: 0, width: area.width, height: area.height });
        }
        let whole = p.rects.len() == 1 && cells(&p.rects[0]) == all;
        // (a whole picture starts the depth over: what it covers is removed right after it)
        p.z = if whole { PATCH_Z } else { p.z + 1 };
        // images nothing shows any more at the end of the last frame are free
        let free: Vec<usize> = (0..p.shown.len()).filter(|&i| p.shown[i] == 0).collect();
        let mut free = free.into_iter();
        let mut ok = true;
        for k in 0..p.rects.len() {
            let r = p.rects[k];
            let slot = free.next().unwrap_or_else(|| {
                p.shown.push(0);
                p.held.push(0);
                p.shown.len() - 1
            });
            let at = Rect { x: area.x + r.x, y: area.y + r.y, ..r };
            if !self.send_tile(out, cv, self.tile_id(slot as u32), at, p.z, false)? {
                ok = false; // no shared memory just now: those cells stay changed (below)
                continue;
            }
            p.held[slot] = cells(&r);
            for y in r.y as usize..r.bottom() as usize {
                for o in &mut p.owner[y * w + r.x as usize..y * w + r.right() as usize] {
                    if *o != u16::MAX {
                        p.shown[*o as usize] -= 1;
                    }
                    *o = slot as u16;
                }
                p.shown[slot] += r.width as u32;
            }
            let x3 = cpx / 3 * 3;
            for y in r.y as usize * cpy..r.bottom() as usize * cpy {
                let span = y * w3 + r.x as usize * x3..y * w3 + r.right() as usize * x3;
                p.prev[span.clone()].copy_from_slice(&self.rgb[span]);
            }
        }
        self.placed |= ok;
        self.tiles[0].sent |= ok;
        if whole && ok {
            p.debt.fill(0);
        }
        // what newer ones have covered goes
        for i in 0..p.shown.len() {
            if p.shown[i] == 0 && p.held[i] > 0 {
                write!(out, "\x1b_Ga=d,d=I,i={},q=2\x1b\\", self.tile_id(i as u32))?;
                p.held[i] = 0;
            }
        }
        Ok(())
    }

    /// The cells of the picture that were found changed in the last frame (tests).
    #[cfg(test)]
    pub fn changed(&self) -> &[bool] {
        self.patch.as_ref().map_or(&[], |p| &p.dirty)
    }

    /// How many images are up, covered or not (tests).
    #[cfg(test)]
    pub fn up(&self) -> usize {
        self.placed_ids().len()
    }

    /// Every image id on screen.
    fn placed_ids(&self) -> Vec<u32> {
        match &self.patch {
            Some(p) if !p.held.is_empty() => (0..p.held.len()).filter(|&i| p.held[i] > 0).map(|i| self.tile_id(i as u32)).collect(),
            _ => self.tiles.iter().map(|t| t.id).collect(),
        }
    }

    /// Transmit a rectangle of cells (absolute) through a fresh shared-memory object and place
    /// it. Returns false when the shared memory could not be made (retried next frame).
    fn send_tile<W: Write>(&mut self, out: &mut W, cv: &Canvas, id: u32, cells: Rect, z: i32, scene: bool) -> io::Result<bool> {
        let (tw, th) = if scene { (cv.w as u32, cv.h as u32) } else { (cells.width as u32 * self.cw, cells.height as u32 * self.ch) };
        let (gx0, gy0) = ((cells.x - self.last_area.x) as u32 * self.cw, (cells.y - self.last_area.y) as u32 * self.ch);
        let size = (tw * th * 3) as usize;
        self.seq = self.seq.wrapping_add(1);
        // unique per picture: the garden and the tower count frames separately (macOS caps
        // shm names at 31 bytes; this stays under 30)
        let name = format!("/rootop-{}-{}-{}", std::process::id(), id, self.seq % 1_000_000);
        let cname = CString::new(name.clone()).unwrap();
        let w3 = cv.w as usize * 3;
        self.row.resize(tw as usize * 3 + 16, 0); // (and room past the end: see `widen`)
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
            for (y, line) in dst.chunks_exact_mut(tw as usize * 3).enumerate() {
                let sy = if scene { y as u32 } else { self.ymap[gy0 as usize + y] };
                if sy != last_sy {
                    let base = sy as usize * w3;
                    let src = &self.rgb[base..base + w3];
                    if scene {
                        self.row[..tw as usize * 3].copy_from_slice(&src[..tw as usize * 3]);
                    } else {
                        widen(src, &self.runs, (gx0, gx0 + tw), &mut self.row);
                    }
                    last_sy = sy;
                }
                line.copy_from_slice(&self.row[..line.len()]);
            }
            libc::munmap(map, size);
        }
        // save cursor, move to the tile, transmit+place (z<0: under the text, so labels and pills
        // drawn as cells stay readable), restore cursor. q=2: no replies.
        write!(
            out,
            "\x1b7\x1b[{};{}H\x1b_Ga=T,i={},p=1,f=24,t=s,s={tw},v={th},c={},r={},S={size},C=1,q=2,z={z};{}\x1b\\\x1b8",
            cells.y + 1,
            cells.x + 1,
            id,
            cells.width,
            cells.height,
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
            for id in self.placed_ids().into_iter().chain(std::mem::take(&mut self.stale)) {
                write!(out, "\x1b_Ga=d,d=I,i={id},q=2\x1b\\")?;
            }
            out.flush()?;
            self.placed = false;
            for t in self.tiles.iter_mut() {
                t.sent = false;
            }
            if let Some(p) = &mut self.patch {
                *p = Patches::default();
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

    /// A patched picture, drawn as a terminal stacks it (by depth, then id), is the exact picture
    /// after every frame: still ones, small movers all over, a burst, a resize and a hide.
    #[test]
    fn patches_stack_up_to_the_exact_picture_and_cost_little() {
        let caps = Caps { graphics: true, cell_w: 6, cell_h: 12, hd: false };
        let mut k = Kitty { patch: Some(Patches::default()), ..Kitty::new(caps, 7396) };
        // id → (depth, cells, pixels)
        let mut term: std::collections::BTreeMap<u32, (i32, Rect, Vec<u8>)> = Default::default();
        let mut seed = 5u32;
        let mut rnd = |n: i32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as i32 % n
        };
        let mut area = Rect { x: 2, y: 1, width: 60, height: 24 };
        let mut cv = Canvas::new(240, 192);
        let (mut sent, mut most) = (0usize, 0);
        for f in 0..260 + PATCH_SWEEP as i32 {
            if f == 200 {
                area = Rect { x: 0, y: 1, width: 50, height: 30 };
                cv = Canvas::new(200, 240);
            }
            // the last frames are still: the picture is exact by the end of them
            let still = f >= 260 + PATCH_SWEEP as i32 - 1;
            if f < 260 && f % 3 == 0 {
                // a light that breathes over a quarter of it, a level or so a frame
                for i in 0..cv.w * cv.h / 4 {
                    let c = cv.get(i % cv.w, i / cv.w);
                    cv.set(i % cv.w, i / cv.w, [c[0], c[1], 20.0 + (f % 40) as f32 * 0.6]);
                }
            }
            // movers: a few blobs that wander, and now and then a band that changes all at once
            for b in 0..if f < 260 { 6 } else { 0 } {
                let (x, y) = ((b * 37 + f * (b % 3)) % (cv.w - 12), (b * 31 + f / 2) % (cv.h - 12));
                for _ in 0..40 {
                    cv.set(x + rnd(12), y + rnd(12), [rnd(256) as f32, rnd(256) as f32, 9.0]);
                }
            }
            if f % 50 == 49 {
                (0..cv.w * cv.h * 9 / 10).for_each(|i| cv.set(i % cv.w, i / cv.w, [f as f32 % 200.0, (i % 90) as f32, 3.0]));
            }
            let mut out = vec![];
            if f == 120 {
                k.hide(&mut out).unwrap();
                let s = String::from_utf8(std::mem::take(&mut out)).unwrap();
                term.retain(|id, _| !s.contains(&format!("i={id},q=2")));
                assert!(term.is_empty(), "hide leaves nothing up: {:?}", term.keys());
            }
            k.show(&mut out, &cv, area).unwrap();
            let s = String::from_utf8_lossy(&out).to_string();
            let iw = area.width as usize * 6;
            for part in s.split("\x1b_G").skip(1).map(|p| p.split("\x1b\\").next().unwrap()) {
                let num = |key: &str| {
                    part.split([',', ';']).find_map(|f| f.strip_prefix(key)).and_then(|v| v.split('\x1b').next()).map(|v| v.parse::<i64>().unwrap())
                };
                let id = num("i=").unwrap() as u32;
                if part.starts_with("a=d") {
                    assert!(term.remove(&id).is_some());
                    continue;
                }
                let at = s.find(part).unwrap();
                let pos = s[..at].rsplit("\x1b[").next().unwrap().split('H').next().unwrap();
                let (r, c) = pos.split_once(';').map(|(a, b)| (a.parse::<u16>().unwrap(), b.parse::<u16>().unwrap())).unwrap();
                let cells = Rect { x: c - 1, y: r - 1, width: num("c=").unwrap() as u16, height: num("r=").unwrap() as u16 };
                let mut pic = vec![0u8; iw * area.height as usize * 12 * 3];
                let one = format!("\x1b7\x1b[{pos}H\x1b_G{part}\x1b\\");
                composite(one.as_bytes(), &k, area, &mut pic);
                term.insert(id, (num("z=").unwrap() as i32, cells, pic));
                sent += if f % 50 == 49 || f == 0 { 0 } else { cells.area() as usize };
            }
            most = most.max(term.len());
            let mut pic = vec![0u8; iw * area.height as usize * 12 * 3];
            let mut up: Vec<_> = term.iter().collect();
            up.sort_by_key(|(id, t)| (t.0, **id));
            for (_, (z, c, p)) in up {
                assert!((i32::MIN / 2..0).contains(z), "under the text, over the background: {z}");
                for y in (c.y - area.y) as usize * 12..(c.bottom() - area.y) as usize * 12 {
                    let span = (y * iw + (c.x - area.x) as usize * 6) * 3..(y * iw + (c.right() - area.x) as usize * 6) * 3;
                    pic[span.clone()].copy_from_slice(&p[span]);
                }
            }
            for (i, p) in pic.as_chunks::<3>().0.iter().enumerate() {
                let (x, y) = (i % iw, i / iw);
                let c = cv.get((x * cv.w as usize / iw) as i32, (y * cv.h as usize / (area.height as usize * 12)) as i32);
                let off = p.iter().zip(c).map(|(a, b)| a.abs_diff(b as u8)).max().unwrap();
                assert!(off <= if still { 0 } else { PATCH_FAINT }, "frame {f}: pixel {x},{y} is {off} off");
            }
        }
        assert!(sent < 260 * 60 * 24 / 5, "a fifth of the picture a frame at most: {}", sent / 260);
        assert!(most < 120, "{most} images up at once");
        // nothing changed: nothing sent
        for _ in 0..PATCH_SWEEP {
            let mut out = vec![];
            k.show(&mut out, &cv, area).unwrap();
            assert!(out.is_empty());
        }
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
