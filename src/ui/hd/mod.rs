//! HD (beta): the Sky Garden, drawn at 4×8 scene px per cell (twice the kitty density) for
//! graphics terminals with big cells. On by default; `--sd` (or `garden_density = "sd"`) picks the standard look.
//! The app keeps its layout in standard kitty px (2×4 a cell); this scene draws it at 2×.
//!
//! A frame is the cached layer (`world`: sky, clouds, the island, the Guardian, rebuilt in
//! slices on idle frames and crossfaded in over 1.5 s) plus what moves (`scene`): the sprouts
//! and their play, the bees, the Seedwyrm, water, sap, lanterns.
pub mod cast;
pub mod fire;
pub mod pine;
pub mod play;
pub mod px;
pub mod rig;
pub mod scene;
pub mod sprites;
pub mod world;
pub mod wyrm;

pub use scene::Hd;
#[cfg(test)]
mod concept;
#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "../lab/isle_bg.rs"]
pub(crate) mod isle_bg;
