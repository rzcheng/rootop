//! The sky over the rooms: an island for each project with an agent here or a turn finished today
//! ([`Plot`](super::board::Plot)), or (`i`) the plain Sky Garden. The choice is kept in
//! `~/.cache/rootop/sky`; `ROOTOP_SKY=islands|garden` wins over it.

#[cfg(test)]
mod tests;

mod isles;

use super::board::Board;
use crate::ui::canvas::Canvas;
use crate::ui::hd::px::Light;
use crate::ui::hd::rig;
use crate::ui::views::Pen;
use ratatui::layout::Rect;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Islands,
    Garden,
}
impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Islands, Kind::Garden];
    pub fn name(self) -> &'static str {
        ["islands", "garden"][self as usize]
    }
    /// What the footer says when it comes.
    pub fn title(self) -> &'static str {
        ["an island for each project", "the Sky Garden"][self as usize]
    }
    fn of(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == s.trim())
    }
}

fn file() -> std::path::PathBuf {
    crate::config::expand("~/.cache/rootop/sky")
}

/// The sky, and what it remembers between frames.
#[derive(Default)]
pub struct Sky {
    pub kind: Kind,
    /// keep the choice (not in the demo, nor in tests)
    keep: bool,
    isles: isles::State,
}

impl Sky {
    /// The sky chosen last time (`keep`), or by `ROOTOP_SKY`.
    pub fn open(keep: bool) -> Sky {
        let env = std::env::var("ROOTOP_SKY").ok().and_then(|v| Kind::of(&v));
        let kept = || std::fs::read_to_string(file()).ok().filter(|_| keep).and_then(|v| Kind::of(&v));
        Sky { kind: env.or_else(kept).unwrap_or_default(), keep, ..Default::default() }
    }
    /// On to the next one.
    pub fn turn(&mut self) {
        self.kind = Kind::ALL[(self.kind as usize + 1) % Kind::ALL.len()];
        if self.keep {
            let _ = std::fs::create_dir_all(crate::config::expand("~/.cache/rootop"));
            let _ = std::fs::write(file(), self.kind.name());
        }
    }
    /// Draw it over the scene: `p` its cells (the first row is the sky's first), `cv` its picture.
    pub fn draw(&mut self, p: &mut Pen, cv: &mut Canvas, f: &Frame) -> Out {
        let mut out = Out::default();
        if self.kind == Kind::Islands {
            isles::draw(p, cv, f, &mut self.isles, &mut out);
        }
        out
    }
}

/// What a sky drew, for clicks and tests.
#[derive(Default)]
pub struct Out {
    /// where a click picks an agent: (absolute cells, its index in [`Board::agents`])
    pub hits: Vec<(Rect, usize)>,
    /// the signs: (cells of the sky, the plot's index)
    pub signs: Vec<(Rect, usize)>,
    /// how many projects had no room (a sky says so: "+2 more"); never one that waits on you while
    /// one that doesn't has a sign
    pub more: usize,
}

/// What a sky draws from. Sizes are cells, or standard px (2x4 a cell) where it says so; the
/// canvas has `k` px to a standard one (2 in HD).
pub struct Frame<'a> {
    pub b: &'a Board,
    /// the frame clock: what drifts, blinks and turns goes by it. Stands still in calm mode
    pub t: f64,
    pub calm: bool,
    pub show_cost: bool,
    /// the project in focus (`f`)
    pub focus: Option<&'a str>,
    /// how solid its signs are (0: the words are away, or a picture is being taken)
    pub show: f32,
    pub k: i32,
    /// the whole width, and the column the garden's own tree starts at
    pub w: i32,
    pub right: i32,
    /// the sky's rows
    pub sky: i32,
    /// the grass line (std px)
    pub ground: i32,
    /// nothing of a sky's own goes lower than this (std px): the garden's leaflings stand under it
    pub floor: i32,
    /// the agents' list (drawn over the sky later, with the card: keep clear of it), and where the
    /// picked agent's card comes (cells); `picked`: it is there now
    pub list: Rect,
    pub card: Option<Rect>,
    pub picked: bool,
    pub l: &'a Light,
}

/// The sky's light at an hour and a strain level, as the Sky Garden's own.
pub fn light(hour: f64, heat: f32, w: i32, sky_px: i32) -> Light {
    Light::new(rig::rig((hour * 30.0).round() / 30.0, (heat * 20.0).round() / 20.0, false), w as f32, sky_px as f32 * 0.6)
}

/// The Sky Garden leaves its own far islets out this frame, for the islands over it.
static NO_ISLETS: AtomicBool = AtomicBool::new(false);
pub fn no_islets() -> bool {
    NO_ISLETS.load(Ordering::Relaxed)
}
/// Set it round the garden's drawing on the Works; every other view has the whole garden.
pub fn set_no_islets(on: bool) {
    NO_ISLETS.store(on, Ordering::Relaxed);
}
