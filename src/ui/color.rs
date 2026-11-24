//! Colors: 24-bit when the terminal supports it, otherwise a 256-color fallback
//! with a stable (position-based, never random) ordered dither for the pixel art.
use ratatui::style::Color;

pub type Rgb = [f32; 3];

pub const fn hex(v: u32) -> Rgb {
    [((v >> 16) & 255) as f32, ((v >> 8) & 255) as f32, (v & 255) as f32]
}

#[inline]
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

#[inline]
pub fn cl(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub const WHITE: Rgb = hex(0xffffff);
pub const BLACK: Rgb = hex(0x000000);

// Garden palette (from the prototypes)
pub const BG: Rgb = hex(0x151a12);
pub const BODY: Rgb = hex(0xC0DD97);
pub const EYE: Rgb = hex(0x173404);
pub const MOUTH: Rgb = hex(0x27500A);
pub const LEAF: Rgb = hex(0x639922);
pub const TIP: Rgb = hex(0x97C459);
pub const STEM: Rgb = hex(0x3B6D11);
pub const BLUSH: Rgb = hex(0xED93B1);
pub const PET: Rgb = hex(0xF4C0D1);
pub const PET2: Rgb = hex(0xFBEAF0);
pub const CTR: Rgb = hex(0xFAC775);
/// AI token usage (honey jars, token numbers)
pub const HONEY: Rgb = hex(0xE8B04B);
pub const TX: Rgb = hex(0xEAF3DE);
pub const DIM: Rgb = hex(0x888780);
pub const FAINT: Rgb = hex(0x5F5E5A);
pub const TRACK: Rgb = hex(0x222a1d);
pub const SHADE: Rgb = hex(0x2C2C2A);
pub const RED: Rgb = hex(0xE24B4A);
pub const ORG: Rgb = hex(0xEF9F27);
pub const YEL: Rgb = hex(0xFAC775);
pub const WHT: Rgb = hex(0xF1EFE8);
pub const TEAL: Rgb = hex(0x1D9E75);
pub const TEAL2: Rgb = hex(0x5DCAA5);
pub const SKYBLUE: Rgb = hex(0xB5D4F4);
pub const WATER: Rgb = hex(0x378ADD);
pub const WATER2: Rgb = hex(0x85B7EB);
pub const DANGER: Rgb = hex(0xF09595);
pub const PRO: Rgb = hex(0xAFA9EC);
pub const VIOLET: Rgb = hex(0x7F77DD);
pub const SEC: Rgb = hex(0xB4B2A9);

pub struct Palette {
    pub truecolor: bool,
    /// light terminal background (OSC 11): panel colours are remapped, the garden is not
    pub light: bool,
}

const LIGHT_BG: Rgb = hex(0xF4F6EF);

/// Map a dark-theme UI colour to the light variant: the dark background becomes paper,
/// everything else keeps its hue with lightness flipped so it stays readable.
fn light_map(c: Rgb) -> Rgb {
    let (r, g, b) = (c[0] / 255.0, c[1] / 255.0, c[2] / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let l = (mx + mn) / 2.0;
    if l < 0.16 && mx - mn < 0.12 {
        // backgrounds and near-black: paper, keeping subtle tints
        return mix(LIGHT_BG, hex(0xDCE3D2), (l / 0.16).clamp(0.0, 1.0) * 0.6);
    }
    let d = mx - mn;
    let (h, sat) = if d < 1e-6 {
        (0.0, 0.0)
    } else {
        let sat = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-6);
        let h = if mx == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if mx == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        (h * 60.0, sat.min(1.0))
    };
    if l < 0.62 {
        // mid tones (bars, data colours) read fine on paper: keep them
        return c;
    }
    let l2 = (1.0 - l) * 0.78 + 0.04;
    let c2 = (1.0 - (2.0 * l2 - 1.0).abs()) * sat;
    let x = c2 * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l2 - c2 / 2.0;
    let (r1, g1, b1) = match (h / 60.0) as i32 {
        0 => (c2, x, 0.0),
        1 => (x, c2, 0.0),
        2 => (0.0, c2, x),
        3 => (0.0, x, c2),
        4 => (x, 0.0, c2),
        _ => (c2, 0.0, x),
    };
    [(r1 + m) * 255.0, (g1 + m) * 255.0, (b1 + m) * 255.0]
}

const BAYER: [[f32; 4]; 4] = [[0.0, 8.0, 2.0, 10.0], [12.0, 4.0, 14.0, 6.0], [3.0, 11.0, 1.0, 9.0], [15.0, 7.0, 13.0, 5.0]];

impl Palette {
    pub fn detect(pref: &str) -> Self {
        let truecolor = match pref {
            "truecolor" | "24bit" => true,
            "256" => false,
            _ => {
                let ct = std::env::var("COLORTERM").unwrap_or_default().to_lowercase();
                let tp = std::env::var("TERM_PROGRAM").unwrap_or_default();
                let term = std::env::var("TERM").unwrap_or_default();
                if tp == "Apple_Terminal" {
                    false
                } else {
                    ct.contains("truecolor")
                        || ct.contains("24bit")
                        || ["ghostty", "iTerm.app", "WezTerm", "vscode", "claude-desktop", "Hyper", "kitty"].contains(&tp.as_str())
                        || term.contains("ghostty")
                        || term.contains("kitty")
                        || term.contains("direct")
                }
            }
        };
        Palette { truecolor, light: false }
    }
    /// Solid UI color (text, bars): nearest 256 color without dither.
    pub fn solid(&self, c: Rgb) -> Color {
        let c = if self.light { light_map(c) } else { c };
        self.raw(c)
    }
    /// The UI colour actually shown (light variant applied), as RGB.
    pub fn ui(&self, c: Rgb) -> Rgb {
        if self.light { light_map(c) } else { c }
    }
    /// Unmapped solid colour (text drawn over the garden scene).
    pub fn raw(&self, c: Rgb) -> Color {
        if self.truecolor { rgb(c) } else { Color::Indexed(nearest256(c, 0.0)) }
    }
    /// Pixel-art color: position-stable ordered dither in 256-color mode.
    pub fn px(&self, c: Rgb, x: i32, y: i32) -> Color {
        if self.truecolor {
            rgb(c)
        } else {
            let d = (BAYER[(y & 3) as usize][(x & 3) as usize] / 16.0 - 0.47) * 0.35;
            Color::Indexed(nearest256(c, d))
        }
    }
}

#[inline]
fn rgb(c: Rgb) -> Color {
    // steps of 2 per channel: invisible, but slow alpha drifts no longer rewrite cells every frame
    let q = |v: f32| ((v.clamp(0.0, 255.0) / 2.0).round() * 2.0).min(255.0) as u8;
    Color::Rgb(q(c[0]), q(c[1]), q(c[2]))
}

const CUBE: [f32; 6] = [0.0, 95.0, 135.0, 175.0, 215.0, 255.0];

fn cube_idx(v: f32, d: f32) -> usize {
    // position of v between cube levels, dithered by d (in units of one step)
    let mut i = 0;
    while i < 5 && v > CUBE[i + 1] {
        i += 1;
    }
    if i == 5 {
        return 5;
    }
    let lo = CUBE[i];
    let hi = CUBE[i + 1];
    let f = (v - lo) / (hi - lo);
    if f + d * 0.9 > 0.5 { i + 1 } else { i }
}

pub fn nearest256(c: Rgb, d: f32) -> u8 {
    let (r, g, b) = (c[0].clamp(0.0, 255.0), c[1].clamp(0.0, 255.0), c[2].clamp(0.0, 255.0));
    let (ri, gi, bi) = (cube_idx(r, d), cube_idx(g, d), cube_idx(b, d));
    let cube = 16 + 36 * ri + 6 * gi + bi;
    let cd = (CUBE[ri] - r).powi(2) + (CUBE[gi] - g).powi(2) + (CUBE[bi] - b).powi(2);
    // grey ramp 232..255: 8 + 10k
    let avg = (r + g + b) / 3.0 + d * 10.0;
    let gk = (((avg - 8.0) / 10.0).round()).clamp(0.0, 23.0);
    let gv = 8.0 + gk * 10.0;
    let gd = (gv - r).powi(2) + (gv - g).powi(2) + (gv - b).powi(2);
    if gd < cd { 232 + gk as u8 } else { cube as u8 }
}
