//! Queue rain: a local shower whose strength is how much work waits for a core.
//! (Scaffold: always dry.)
use super::{Act, Gate, HdScene, Note, Scene, Tick};
use crate::ui::canvas::Canvas;

/// Seconds of the demo round at which it must show in the final picture (true) or must not
/// (false): checked against a twin without it in `scenes::the_demo_round_shows_every_extra`.
#[cfg(test)]
pub const SHOWS: &[(f64, bool)] = &[];

#[derive(Default)]
pub struct Rain {}

/// The load per core the demo acts (`None`: keep the machine's own reading).
pub fn acted(_act: Act) -> Option<f64> {
    None
}

impl Rain {
    pub fn feed(&mut self, _i: &Tick) -> Option<Note> {
        None
    }
    /// Its footer line was shown at `t` (the ten minutes count from here).
    pub fn said(&mut self, _t: f64) {}
    /// Once per frame; `gap`: the garden was not on screen, take your place at once.
    pub fn frame(&mut self, _g: &Gate, _gap: bool) {}
    pub fn snap(&mut self) {}
    /// How much of a shower is on show, 0..1.
    pub fn presence(&self) -> f32 {
        0.0
    }
    /// The columns the shower on show takes, as shares of the width (`None` when dry).
    pub fn span(&self) -> Option<(f32, f32)> {
        None
    }
    pub fn draw(&mut self, _cv: &mut Canvas, _sc: &Scene, _g: &Gate) {}
    pub fn draw_hd(&mut self, _cv: &mut Canvas, _sc: &HdScene, _g: &Gate) {}
}
