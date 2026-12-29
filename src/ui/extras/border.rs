//! The heirloom border: six perennials, one for each milestone in days with agent tokens.
//! (Scaffold: bare soil.)
use super::{Gate, HdScene, Note, Scene, Tick};
use crate::ui::canvas::Canvas;

/// Seconds of the demo round at which it must show in the final picture (true) or must not
/// (false): checked against a twin without it in `scenes::the_demo_round_shows_every_extra`.
#[cfg(test)]
pub const SHOWS: &[(f64, bool)] = &[];

#[derive(Default)]
pub struct Border {}

impl Border {
    pub fn feed(&mut self, _i: &Tick) -> Option<Note> {
        None
    }
    pub fn snap(&mut self) {}
    pub fn draw(&mut self, _cv: &mut Canvas, _sc: &Scene, _g: &Gate) {}
    pub fn draw_hd(&mut self, _cv: &mut Canvas, _sc: &HdScene, _g: &Gate) {}
}
