//! The sky over the rooms, when it shows the projects (`s` goes through them; the choice is kept in
//! `~/.cache/rootop/sky`, and `ROOTOP_SKY=islands|tree|railway|garden` wins over it): an island, a
//! bough or a train for each project with an agent here or a turn finished today
//! ([`Plot`](super::board::Plot)). The plain Sky Garden stays the default.

#[cfg(test)]
mod tests;

pub mod art;
mod isles;
mod rail;
mod tree;

use super::board::Board;
use crate::ui::canvas::Canvas;
use crate::ui::hd::px::Light;
use crate::ui::hd::rig;
use crate::ui::views::Pen;
use ratatui::layout::Rect;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Garden,
    Islands,
    Tree,
    Railway,
}
impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Garden, Kind::Islands, Kind::Tree, Kind::Railway];
    pub fn name(self) -> &'static str {
        ["garden", "islands", "tree", "railway"][self as usize]
    }
    pub fn title(self) -> &'static str {
        ["the Sky Garden", "Project Islands", "the Great Tree", "the Sky Railway"][self as usize]
    }
    fn of(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == s.trim())
    }
    pub fn next(self) -> Kind {
        Kind::ALL[(self as usize + 1) % Kind::ALL.len()]
    }
}

fn file() -> std::path::PathBuf {
    crate::config::expand("~/.cache/rootop/sky")
}

/// The sky, and what each remembers between frames.
#[derive(Default)]
pub struct Sky {
    pub kind: Kind,
    /// keep the choice (not in the demo, nor in tests)
    keep: bool,
    isles: isles::State,
    tree: tree::State,
    rail: rail::State,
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
        self.kind = self.kind.next();
        if self.keep {
            let _ = std::fs::create_dir_all(crate::config::expand("~/.cache/rootop"));
            let _ = std::fs::write(file(), self.kind.name());
        }
    }
    /// Draw it over the scene: `p` its cells (the first row is the sky's first), `cv` its picture.
    pub fn draw(&mut self, p: &mut Pen, cv: &mut Canvas, f: &Frame) -> Out {
        let mut out = Out::default();
        match self.kind {
            Kind::Garden => {}
            Kind::Islands => isles::draw(p, cv, f, &mut self.isles, &mut out),
            Kind::Tree => tree::draw(p, cv, f, &mut self.tree, &mut out),
            Kind::Railway => rail::draw(p, cv, f, &mut self.rail, &mut out),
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
    /// unix seconds (a [`Fin`](super::board::Fin) ended so long ago)
    pub now: f64,
    /// the frame clock: what drifts, blinks and turns goes by it. Stands still in calm mode
    pub t: f64,
    pub calm: bool,
    pub show_cost: bool,
    pub k: i32,
    /// the whole width, and the column the agents' list (and the garden's own tree) start at
    pub w: i32,
    pub right: i32,
    /// the sky's rows
    pub sky: i32,
    /// the grass line (std px)
    pub ground: i32,
    /// nothing of a sky's own goes lower than this (std px), legs and a trunk excepted: the
    /// garden's leaflings stand under it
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

/// What the Sky Garden leaves out this frame, for the sky over it ([`NO_ISLETS`], [`NO_TREE`]).
static BARE: AtomicU8 = AtomicU8::new(0);
pub const NO_ISLETS: u8 = 1;
pub const NO_TREE: u8 = 2;
pub fn bare() -> u8 {
    BARE.load(Ordering::Relaxed)
}
/// Set it round the garden's drawing on the Rootworks; every other view has the whole garden.
pub fn set_bare(kind: Option<Kind>) {
    let v = match kind {
        None | Some(Kind::Garden) => 0,
        Some(Kind::Tree) => NO_ISLETS | NO_TREE,
        Some(_) => NO_ISLETS,
    };
    BARE.store(v, Ordering::Relaxed);
}
