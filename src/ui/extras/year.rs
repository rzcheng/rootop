//! The turning year: what lies on the land is the season, how much is how far through it you are.
//! (Scaffold: `due` and `shown` stay `None`, which is the undressed garden.)
use super::{Gate, HdScene, Scene, Tick};
use crate::ui::canvas::Canvas;
use crate::ui::color::Rgb;
use crate::ui::garden::{Bed, Season};
use crate::ui::hd::px::{Light, Paint};
use crate::ui::hd::world::Geo;
use crate::ui::land;

/// Seconds of the demo round at which it must show in the final picture (true) or must not
/// (false): checked against a twin without it in `scenes::the_demo_round_shows_every_extra`.
#[cfg(test)]
pub const SHOWS: &[(f64, bool)] = &[];

/// What the land wears: the season, and how far through it (0 a little .. 3 full).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dress {
    pub season: Season,
    pub step: u8,
}

#[derive(Default)]
pub struct Year {
    /// what the calendar (or the demo) asks for, set on the data tick
    due: Option<Dress>,
    /// what the garden wears; `None` = undressed: the plain garden
    shown: Option<Dress>,
}

/// The ground cache being painted (standard looks): rows `top..h` of `w` px, over the grass lip.
pub struct Ground<'a> {
    pub out: &'a mut [Option<Rgb>],
    pub w: i32,
    pub top: i32,
    pub h: i32,
    /// px per cell column (1 = half blocks) and the scene's density
    pub pxc: i32,
    pub k: i32,
    /// how far the fire is in (0..1, in steps), 256 flat colours, the disk nearly full
    pub hq: f32,
    pub flat: bool,
    pub low: bool,
    pub crown_x0: f32,
    pub trunk_x: f32,
    pub beds: &'a [Bed],
    pub surf: &'a dyn Fn(f32) -> f32,
    pub grade: &'a land::Grade,
}

impl Year {
    pub fn feed(&mut self, _i: &Tick) {}
    /// Is another dress due? The garden strip then crossfades (`rewind::hold_frame`) and calls `turn`.
    pub fn turning(&self) -> bool {
        self.due != self.shown
    }
    pub fn turn(&mut self) {
        self.shown = self.due;
    }
    pub fn snap(&mut self) {}
    pub fn dress(&self) -> Option<Dress> {
        self.shown
    }
    /// The season to draw in: tint, snow and dress change in the same frame.
    pub fn season(&self, calendar: Season) -> Season {
        self.shown.map_or(calendar, |d| d.season)
    }
    /// The dress as one number for cache keys (0 = undressed).
    pub fn tag(&self) -> u32 {
        self.shown.map_or(0, |d| 1 + d.season.id() * 4 + d.step as u32)
    }
    /// What the ground's cache must know besides `tag` (nothing while undressed).
    pub fn ground_key(&self, _key: &mut Vec<u32>, _pxc: i32, _low: bool, _crown_x0: f32, _beds: &[Bed]) {}
    /// Litter on the grass, in the ground's cached build (standard looks).
    pub fn litter(&self, _g: &mut Ground) {}
    /// Petals, seeds, leaves, flakes. `dry`: 1 - how much of a shower is on show.
    pub fn flecks(&mut self, _cv: &mut Canvas, _sc: &Scene, _g: &Gate, _dry: f32) {}
    pub fn flecks_hd(&mut self, _cv: &mut Canvas, _sc: &HdScene, _g: &Gate, _dry: f32) {}
}

/// HD: litter on the island's grass (layer stage 11, after the beds). `low`: the disk is nearly full.
pub fn litter_hd<P: Paint>(_cv: &mut P, _l: &Light, _g: &Geo, _d: Dress, _ld: i32, _low: bool) {}
