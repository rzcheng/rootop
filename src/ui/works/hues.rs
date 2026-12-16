//! One colour per project, the same wherever it shows: its workers' scarves, its rows in the list,
//! its island in the sky. Cool ones only: warm stays with waiting on you.

use crate::ui::color::{Rgb, hex as hx};

/// (body, light) of each.
const HUES: [(u32, u32); 8] = [
    (0x2f8f86, 0x57c4b4),
    (0x6a58b8, 0x9a88e6),
    (0x3a72c0, 0x6ea8ee),
    (0xa8508a, 0xd884bc),
    (0x4c8a3c, 0x86c45e),
    (0x5a6c88, 0x92a6c4),
    (0x8a3f78, 0xc070b0),
    (0x2a6f94, 0x52a0c8),
];
pub const N: usize = HUES.len();

/// A project's colours (body, light) by its number (see [`Hues`]).
pub fn pair(i: u8) -> (Rgb, Rgb) {
    let h = HUES[i as usize % N];
    (hx(h.0), hx(h.1))
}

/// The colour a project's name asks for.
pub fn own(p: &str) -> u8 {
    (p.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) as usize % N) as u8
}

/// Which project has which: by its name, so it is the same the next time; when two here want the
/// same one, the later comer takes the next free one. Kept for as long as the project is here.
#[derive(Default, Debug, Clone)]
pub struct Hues(Vec<(String, u8)>);

impl Hues {
    /// Forget those gone, give the new ones theirs.
    pub fn keep(&mut self, projects: &[String]) {
        self.0.retain(|h| projects.contains(&h.0));
        for p in projects {
            if self.0.iter().any(|h| &h.0 == p) {
                continue;
            }
            let own = own(p) as usize;
            let free = (0..N).map(|j| (own + j) % N).find(|&j| !self.0.iter().any(|h| h.1 as usize == j));
            self.0.push((p.clone(), free.unwrap_or(own) as u8));
        }
    }
    pub fn of(&self, project: &str) -> u8 {
        self.0.iter().find(|h| h.0 == project).map_or(0, |h| h.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_project_keeps_its_colour() {
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut h = Hues::default();
        h.keep(&names(&["demo-lab", "web-app", "api-server", "docs-site"]));
        let was: Vec<u8> = ["demo-lab", "web-app", "api-server", "docs-site"].iter().map(|p| h.of(p)).collect();
        for (i, a) in was.iter().enumerate() {
            assert!(!was[..i].contains(a), "two projects of one colour: {was:?}");
        }
        h.keep(&names(&["tiny-tool", "docs-site", "web-app"]));
        assert_eq!((h.of("web-app"), h.of("docs-site")), (was[1], was[3]));
    }
}
