//! Pixel framebuffer (1 scene pixel = half a terminal cell) with alpha blending,
//! plus text overlays, blitted into a ratatui buffer as ▀ half blocks.
use super::color::{Palette, Rgb};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

#[inline]
pub fn jsround(v: f32) -> i32 {
    (v + 0.5).floor() as i32
}

pub struct Overlay {
    pub x: i32,   // cell column
    pub row: i32, // cell row
    pub text: String,
    pub fg: Rgb,
    pub alpha: f32,
    pub pill: f32, // darken background by this much (0 = transparent)
    pub bold: bool,
    /// image mode: the scene px columns the pill darkens (it glides to the text's width when
    /// the text changes; None = exactly the text's cells)
    pub span: Option<(f32, f32)>,
}

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<Rgb>,
    pub ox: i32,
    pub oy: i32,
    pub clip_y: i32,
    pub overlays: Vec<Overlay>,
    /// scene pixels per terminal cell: 1×2 for half blocks, 2×4 when drawn as an image
    pub pxc: i32,
    pub pyr: i32,
    /// Optional coverage mask (same indexing as `px`): while `mask_lvl > 0`, `pa` (and so `p`
    /// and `disc`) skips pixels whose mask value is `>= mask_lvl`. Lets a cached backdrop keep
    /// its opaque layers while the things drawn behind them are drawn on top of it.
    pub mask: Vec<u8>,
    pub mask_lvl: u8,
    /// scene density: scene px per today-px (1; an HD look would draw at 2). The scene's
    /// constants are written in today's px times this (see `kitty::Caps::density`).
    pub density: i32,
    /// HD (beta): while set, the standard look's lanterns and its waiting and working bees
    /// describe themselves here instead of painting (the Sky Garden draws them its own way).
    pub actors: Option<Vec<Actor>>,
}

/// An actor of the standard look, described for the HD Sky Garden instead of painted (scene px of
/// the standard look: HD draws at twice that).
#[derive(Clone, Debug, PartialEq)]
pub enum Actor {
    /// A bee: `x` the left end of its 3-px body, `y` its row; `bob` the hover's 1-px lift, kept
    /// apart (HD bobs 1 HD px); `face` -1 / 1, or 0 to face the way it goes; `fly` its wings beat
    /// (else they are folded: it rests); `small` a sister bee; `basket` carried pollen; `lamp` a
    /// lantern it holds up (core colour, alpha, glow); `glint` a sparkle beside it (colour,
    /// alpha, side: -1 / 1, or 0 above); `glow` a soft glow round it (colour, alpha).
    Bee {
        id: u64,
        x: f32,
        y: f32,
        bob: f32,
        face: f32,
        fly: bool,
        small: bool,
        a: f32,
        basket: Option<Rgb>,
        lamp: Option<(Rgb, f32, f32)>,
        glint: Option<(Rgb, f32, f32)>,
        glow: Option<(Rgb, f32)>,
    },
    /// The Lantern: its body's top-left (3 px wide), its 1-px bob apart; `alert` amber (else
    /// mint); `g` its breath 0..1, `a` its fade; `ring` the `!` spotlight's ring (0 none).
    Lantern { id: u64, x: f32, y: f32, bob: f32, alert: bool, g: f32, a: f32, night: bool, ring: f32 },
    /// A speck of light (a running bee's trail, dropped pollen): colour, alpha.
    Speck { x: f32, y: f32, c: Rgb, a: f32 },
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Canvas {
            w,
            h,
            px: vec![[0.0; 3]; (w.max(1) * h.max(1)) as usize],
            ox: 0,
            oy: 0,
            clip_y: i32::MAX,
            overlays: vec![],
            pxc: 1,
            pyr: 2,
            mask: vec![],
            mask_lvl: 0,
            density: 1,
            actors: None,
        }
    }
    /// HD (beta): describe `a` instead of painting it, while actors are being collected. True
    /// when it was (the caller paints nothing).
    pub fn record(&mut self, a: impl FnOnce() -> Actor) -> bool {
        match self.actors.as_mut() {
            Some(v) => {
                v.push(a());
                true
            }
            None => false,
        }
    }
    pub fn resize(&mut self, w: i32, h: i32) {
        if w != self.w || h != self.h {
            let (pxc, pyr, k) = (self.pxc, self.pyr, self.density);
            *self = Canvas::new(w, h);
            self.pxc = pxc;
            self.pyr = pyr;
            self.density = k;
        }
    }
    /// Text anchored at a scene-pixel position (converted to the cell grid of the current mode).
    pub fn text_px(&mut self, x: f32, y: f32, s: &str, fg: Rgb, alpha: f32) {
        let col = (x / self.pxc as f32).floor() as i32;
        let row = (y / self.pyr as f32).floor() as i32;
        self.text(col, row, s, fg, alpha);
    }
    /// Image mode: darken the scene under pill overlays (the image is drawn under the text).
    pub fn bake_pills(&mut self) {
        let pills: Vec<(i32, i32, i32, f32)> = self
            .overlays
            .iter()
            .filter(|o| o.pill > 0.0)
            .map(|o| {
                let text = ((o.x * self.pxc) as f32, ((o.x + o.text.chars().count() as i32) * self.pxc) as f32);
                let (x0, x1) = o.span.unwrap_or(text);
                (x0.round() as i32, x1.round() as i32, o.row, o.pill)
            })
            .collect();
        for (x0, x1, row, k) in pills {
            for py in row * self.pyr..(row + 1) * self.pyr {
                for px in x0..x1 {
                    if px >= 0 && py >= 0 && px < self.w && py < self.h {
                        let i = (py * self.w + px) as usize;
                        self.px[i] = super::color::mix(self.px[i], [10.0, 14.0, 8.0], k);
                    }
                }
            }
        }
    }
    /// Image mode: blank cells over the image, plus the overlay text on a transparent background.
    pub fn blit_text(&self, buf: &mut Buffer, area: Rect, pal: &Palette) {
        let rows = area.height as i32;
        let cols = area.width as i32;
        for r in 0..rows {
            for x in 0..cols {
                if let Some(cell) = buf.cell_mut((area.x + x as u16, area.y + r as u16)) {
                    cell.set_symbol(" ");
                    cell.set_bg(ratatui::style::Color::Reset);
                    cell.modifier = ratatui::style::Modifier::empty();
                }
            }
        }
        for o in &self.overlays {
            if o.row < 0 || o.row >= rows {
                continue;
            }
            for (k, ch) in o.text.chars().enumerate() {
                let x = o.x + k as i32;
                if x < 0 || x >= cols {
                    continue;
                }
                // colour of the scene under this cell, for alpha-blending the text
                let (sx, sy) = (x * self.pxc, o.row * self.pyr);
                let a = self.get(sx, sy);
                let b = self.get(sx + self.pxc - 1, sy + self.pyr - 1);
                let under = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
                let bg = if o.pill > 0.0 { super::color::mix(under, [10.0, 14.0, 8.0], o.pill) } else { under };
                let fg = super::color::mix(bg, o.fg, o.alpha);
                if let Some(cell) = buf.cell_mut((area.x + x as u16, area.y + o.row as u16)) {
                    let mut tmp = [0u8; 4];
                    cell.set_symbol(ch.encode_utf8(&mut tmp));
                    cell.set_fg(pal.raw(fg));
                    cell.set_bg(ratatui::style::Color::Reset);
                    cell.modifier = if o.bold { ratatui::style::Modifier::BOLD } else { ratatui::style::Modifier::empty() };
                }
            }
        }
    }
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> Rgb {
        if x >= 0 && y >= 0 && x < self.w && y < self.h { self.px[(y * self.w + x) as usize] } else { [0.0; 3] }
    }
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.0 {
            return;
        }
        let i = (y * self.w + x) as usize;
        if a >= 1.0 {
            self.px[i] = c;
        } else {
            let d = &mut self.px[i];
            d[0] += (c[0] - d[0]) * a;
            d[1] += (c[1] - d[1]) * a;
            d[2] += (c[2] - d[2]) * a;
        }
    }
    /// Prototype `px(x,y,c,a)`: rounds like JS Math.round, honours offset + clip.
    #[inline]
    pub fn p(&mut self, x: f32, y: f32, c: Rgb) {
        self.pa(x, y, c, 1.0)
    }
    #[inline]
    pub fn pa(&mut self, x: f32, y: f32, c: Rgb, a: f32) {
        let yi = jsround(y) + self.oy;
        if yi >= self.clip_y {
            return;
        }
        let xi = jsround(x) + self.ox;
        if self.mask_lvl > 0
            && xi >= 0
            && yi >= 0
            && xi < self.w
            && yi < self.h
            && self.mask.get((yi * self.w + xi) as usize).is_some_and(|&m| m >= self.mask_lvl)
        {
            return;
        }
        self.blend(xi, yi, c, a.clamp(0.0, 1.0));
    }
    pub fn row(&mut self, y: i32, c: Rgb) {
        if y < 0 || y >= self.h {
            return;
        }
        let s = (y * self.w) as usize;
        for v in &mut self.px[s..s + self.w as usize] {
            *v = c;
        }
    }
    pub fn disc(&mut self, cx: f32, cy: f32, r: i32, c: Rgb, a: f32) {
        let rr = (r * r) as f32 + r as f32 * 0.8;
        for dy in -r..=r {
            for dx in -r..=r {
                if (dx * dx + dy * dy) as f32 <= rr {
                    self.pa(cx + dx as f32, cy + dy as f32, c, a);
                }
            }
        }
    }
    pub fn text(&mut self, x: i32, row: i32, s: &str, fg: Rgb, alpha: f32) {
        self.overlays.push(Overlay { x, row, text: s.to_string(), fg, alpha, pill: 0.0, bold: false, span: None });
    }
    pub fn pill(&mut self, x: i32, row: i32, s: &str, fg: Rgb, pill: f32, bold: bool) {
        self.overlays.push(Overlay { x, row, text: s.to_string(), fg, alpha: 1.0, pill, bold, span: None });
    }

    /// Blit rows [y0, y0+rows) of cells (2 px each) to the buffer area.
    pub fn blit(&self, buf: &mut Buffer, area: Rect, cell_row0: i32, pal: &Palette) {
        let rows = area.height as i32;
        let cols = (area.width as i32).min(self.w);
        for r in 0..rows {
            let py = (cell_row0 + r) * 2;
            for x in 0..cols {
                let top = self.get(x, py);
                let bot = if py + 1 < self.h { self.get(x, py + 1) } else { top };
                if let Some(cell) = buf.cell_mut((area.x + x as u16, area.y + r as u16)) {
                    cell.set_symbol("▀");
                    cell.set_fg(pal.px(top, x, py));
                    cell.set_bg(pal.px(bot, x, py + 1));
                    cell.modifier = ratatui::style::Modifier::empty();
                }
            }
        }
        for o in &self.overlays {
            let r = o.row - cell_row0;
            if r < 0 || r >= rows {
                continue;
            }
            for (k, ch) in o.text.chars().enumerate() {
                let x = o.x + k as i32;
                if x < 0 || x >= cols {
                    continue;
                }
                let py = (cell_row0 + r) * 2;
                let a = self.get(x, py);
                let b = self.get(x, py + 1);
                let mut bg = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
                if o.pill > 0.0 {
                    bg = super::color::mix(bg, [10.0, 14.0, 8.0], o.pill);
                }
                let fg = super::color::mix(bg, o.fg, o.alpha);
                if let Some(cell) = buf.cell_mut((area.x + x as u16, area.y + r as u16)) {
                    let mut tmp = [0u8; 4];
                    cell.set_symbol(ch.encode_utf8(&mut tmp));
                    cell.set_fg(pal.raw(fg));
                    cell.set_bg(pal.raw(bg));
                    cell.modifier = if o.bold { ratatui::style::Modifier::BOLD } else { ratatui::style::Modifier::empty() };
                }
            }
        }
    }
}
