//! The week in the garden (`v`): the last seven days, one plot each, in place of the garden.
//! (Scaffold: it never opens.)
use crate::ui::App;
use crate::ui::views::Pen;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};

/// Seconds of the demo round at which it must show in the final picture (true) or must not
/// (false): checked against a twin without it in `scenes::the_demo_round_shows_every_extra`.
#[cfg(test)]
pub const SHOWS: &[(f64, bool)] = &[];

#[derive(Default)]
pub struct Week {
    on: bool,
    settled: bool,
}

impl Week {
    /// The scene stands in for the garden.
    pub fn on(&self) -> bool {
        self.on
    }
    /// The finished picture is on the canvas: nothing moves until the data does.
    pub fn settled(&self) -> bool {
        self.on && self.settled
    }
    /// Something else drew on the garden's canvas (the Works' sky): the picture must be painted again.
    pub fn unsettle(&mut self) {
        self.settled = false;
    }
}

/// The data tick. `phase`: seconds into the demo's round; `ROOTOP_DEMO_SHOW=week` is `extras.held`.
pub fn tick(_app: &mut App, _phase: Option<f64>) {}
/// Every key that reaches the app, before anyone acts on it (the demo does not open the scene over someone).
pub fn touched(_app: &mut App) {}
/// `v`, and the keys that close the scene first. True: the key is used up.
pub fn key(_app: &mut App, _code: KeyCode, _mods: KeyModifiers) -> bool {
    false
}
/// Another view is coming up: a view without a garden closes the scene, with no fade.
pub fn leaving(_app: &mut App, _to: usize) {}
/// Draw the scene instead of the garden. False: the garden draws.
pub fn strip(_app: &mut App, _hd: bool) -> bool {
    false
}
/// The label row under the strip while the scene is open.
pub fn hint_row(_p: &mut Pen, _y: u16, _app: &App) {}
