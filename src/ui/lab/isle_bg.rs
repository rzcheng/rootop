//! TEMPORARY (concept mock): the real Sky Garden, drawn for the isle concept's sky and surface.
use super::tests::{Sc, beds};
use crate::ui::canvas::Canvas;
use crate::ui::garden::{SceneIn, St::*};

pub struct Garden {
    pub sc: Sc,
    pub hd: bool,
}

impl Garden {
    pub fn new(cols: i32, rows: i32, hour: f64, heat: f32, hd: bool) -> Garden {
        let mut sc = Sc::new("isle", cols, rows, hour, 16.0);
        sc.heat = heat;
        if !hd {
            sc.cv = Canvas::new(cols * 2, rows * 4);
            (sc.cv.pxc, sc.cv.pyr, sc.cv.density) = (2, 4, 1);
        }
        sc.g.tree_data = crate::ui::tree::TreeData::mock(0.31, 0.5);
        sc.g.tree_data.tok_m = 2.2;
        Garden { sc, hd }
    }
    /// one frame at time t; the runs are the garden's sprouts
    pub fn frame(&mut self, t: f64, runs: usize) -> &Canvas {
        let all = [("r1", Run, 0.55), ("r2", Run, 0.8), ("r3", Done, 1.0), ("r4", Stall, 0.4), ("r5", Run, 0.2), ("r6", Done, 1.0)];
        let b = beds(&[("demo-lab", all[..runs.min(6)].to_vec()), ("web-app", vec![("w1", Run, 0.35), ("w2", Done, 1.0)])]);
        if self.hd {
            self.sc.frame(&b, t);
        } else {
            let sc = &mut self.sc;
            let lw = sc.cols * 2;
            let right_x = lw - if lw < 150 { 26 } else { 36 };
            let si = SceneIn {
                t,
                hour: sc.hour,
                heat: sc.heat,
                change_t: -9.0,
                mem: 0.5,
                disk: 0.31,
                disk_low: 0.0,
                cpu: [0.2, 0.55, 0.85, 0.97][sc.heat.round().clamp(0.0, 3.0) as usize],
                beds: &b,
                weeds: [0.0; 3],
                right_x,
                compact: lw < 150,
                fade: 1.0,
                season: crate::ui::garden::Season::Summer,
            };
            sc.g.draw(&mut sc.cv, &si);
        }
        &self.sc.cv
    }
    pub fn ground(&self) -> i32 {
        if self.hd { self.sc.hd.layer().map(|l| l.geo.gy).unwrap_or(0) } else { self.sc.g.ground_y() }
    }
}
