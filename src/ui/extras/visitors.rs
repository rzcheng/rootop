//! Rare visitors: Cloudback (a record day of tokens) and the Old Tortoise (a run over 24 hours).
//! (Scaffold: nobody comes.)
use super::{Gate, HdScene, Note, Scene, Tick};
use crate::ui::canvas::Canvas;

/// Seconds of the demo round at which it must show in the final picture (true) or must not
/// (false): checked against a twin without it in `scenes::the_demo_round_shows_every_extra`.
#[cfg(test)]
pub const SHOWS: &[(f64, bool)] = &[];

#[derive(Default)]
pub struct Visitors {}

impl Visitors {
    pub fn feed(&mut self, _i: &Tick) -> Option<Note> {
        None
    }
    pub fn snap(&mut self) {}
    /// `wet`: the columns a shower takes, as shares of the width: no visitor starts where they overlap.
    pub fn draw(&mut self, _cv: &mut Canvas, _sc: &Scene, _g: &Gate, _wet: Option<(f32, f32)>) {}
    pub fn draw_hd(&mut self, _cv: &mut Canvas, _sc: &HdScene, _g: &Gate, _wet: Option<(f32, f32)>) {}
}
