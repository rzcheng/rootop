//! The tapestry over the den: the session's time, woven from left to right. A lane for each kind
//! of work, a thread of cream where you spoke, a notch where a step failed, bare cloth where it
//! waited for you.

use super::super::data::{self, Facts};
use super::paint::*;
use crate::tokens::story::What;
use crate::ui::color::{Rgb, mix};
use ratatui::layout::Rect;

/// Cells at the left for the lanes' names.
pub const NAMES: u16 = 9;

/// Where a moment is on the cloth, in standard px.
pub struct Scale {
    pub x0: f32,
    pub x1: f32,
    pub from: f64,
    pub to: f64,
}

impl Scale {
    pub fn of(r: Rect, span: (f64, f64)) -> Scale {
        Scale { x0: (r.x + NAMES) as f32 * 2.0, x1: (r.x + r.width) as f32 * 2.0 - 5.0, from: span.0, to: span.1 }
    }
    pub fn x(&self, t: f64) -> f32 {
        self.x0 + (self.x1 - self.x0) * (((t - self.from) / (self.to - self.from)).clamp(0.0, 1.0)) as f32
    }
    pub fn per_px(&self) -> f64 {
        (self.to - self.from) / (self.x1 - self.x0).max(1.0) as f64
    }
}

/// The clock marks under it: whole steps of time that leave room for their words.
pub fn marks(s: &Scale) -> Vec<f64> {
    let span = s.to - s.from;
    let cells = (s.x1 - s.x0) as f64 / 2.0;
    let step = [60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0].into_iter().find(|d| d / span * cells >= 11.0).unwrap_or(7200.0);
    let off = crate::tokens::util::utc_offset(s.to as i64) as f64;
    let mut t = ((s.from + off) / step).ceil() * step - off;
    let mut v = vec![];
    while t < s.to {
        v.push(t);
        t += step;
    }
    v
}

/// The cloth `r` (its first five rows are the lanes, the sixth the hem with the clock).
pub fn weave_it(p: &mut Pt, r: Rect, f: &Facts, hue: (Rgb, Rgb), rod: Rgb) {
    let (x0, y0, x1, y1) = super::room::cells(r);
    let one = 1.0 / p.k as f32;
    let cloth = tones(mix(hue.0, DEEP, 0.50));
    let hem = tones(hue.0);
    // the rod it hangs from, its shadow on the wall
    p.shade(x0 + 1.0, y0 + 2.0, x1 + 2.0, y1 + 3.0, DEEP, 0.45);
    let rt = tones(rod);
    p.rect(x0 - 3.0, y0 - 2.0, x1 + 3.0, y0 - 0.5, rt[3]);
    p.rect(x0 - 3.0, y0 - 2.0, x1 + 3.0, y0 - 2.0 + one, rt[5]);
    for x in [x0 - 4.0, x1 + 2.0] {
        p.ell(x + 1.0, y0 - 1.2, 2.2, 2.2, hem[4]);
    }
    let lanes = y0 + 20.0;
    p.fill((x0, y0, x1, y1), |x, y, px, py| {
        if y >= lanes {
            // the hem, darker for the clock's words
            return Some(if y < lanes + one { hem[2] } else { mix(cloth[0], DEEP, 0.35) });
        }
        let lane = ((y - y0) / 4.0) as i32;
        let weft = (px / p_k(one) + py / p_k(one)) % 4 == 0;
        let b = if lane % 2 == 0 { mix(cloth[1], DEEP, 0.30) } else { mix(cloth[1], DEEP, 0.42) };
        Some(if x < x0 + (NAMES as f32) * 2.0 - 2.0 {
            mix(b, DEEP, 0.45)
        } else if weft {
            mix(b, hue.0, 0.14)
        } else {
            b
        })
    });
    // its edges, and the fringe
    p.rect(x0, y0, x0 + 1.0, y1, hem[3]);
    p.rect(x1 - 1.0, y0, x1, y1, hem[2]);
    for i in 0..((x1 - x0) / 2.0) as i32 {
        let x = x0 + i as f32 * 2.0;
        p.rect(x, y1, x + 1.0, y1 + 1.0 + (i % 3 == 0) as i32 as f32, hem[if i % 2 == 0 { 3 } else { 2 }]);
    }
    let Some(st) = f.story.filter(|s| !s.beats.is_empty()) else { return };
    let s = Scale::of(r, data::span(st, f.now));
    // where it was at work the cloth is lit; where it waited for you it is bare
    for (a, b) in f.turns() {
        if b < s.from {
            continue;
        }
        let (a, b) = (s.x(a), s.x(b));
        p.tint((a, y0, b, lanes), |x, _, _, _| (x >= a && x < b).then_some((hue.1, 0.13)));
    }
    for m in marks(&s) {
        let x = s.x(m).floor();
        p.shade(x, y0, x + one, lanes, hue.1, 0.22);
    }
    for b in st.beats.iter().filter(|b| if b.open() { true } else { b.end.max(b.at) >= s.from }) {
        let (a, end) = (s.x(b.at), s.x(if b.open() { f.now } else { b.end.max(b.at) }));
        match (data::lane(b.what), b.what) {
            (Some(l), _) => {
                // a stitch: as long as the step took, a px and a half at least
                let y = y0 + l as f32 * 4.0;
                let t = tones(if b.what == What::Tool { data::OTHER } else { data::LANES[l].1 });
                let z = end.max(a + 1.5).min(s.x1 + 2.0);
                p.fill((a, y + 0.5, z, y + 3.5), |x, y2, px, py| {
                    let v = (y2 - y - 0.5) / 3.0;
                    let slant = ((px + py) / p_k(one)) % 3 == 0;
                    Some(
                        t[if v < 0.3 {
                            4
                        } else if v > 0.7 || slant {
                            2
                        } else {
                            3
                        }],
                    )
                });
                if b.bad {
                    p.rect(z - 1.5, y, z + 0.5, y + 4.0, data::BAD);
                }
            }
            (None, What::You) => {
                p.rect(a, y0, a + 1.0, lanes, data::YOU);
                p.ell(a + 0.5, y0 + 1.0, 1.6, 1.6, data::YOU);
            }
            (None, What::Compacted) => {
                for i in 0..5 {
                    p.rect(a - 1.0 + (i % 2) as f32, y0 + i as f32 * 4.0, a + (i % 2) as f32, y0 + i as f32 * 4.0 + 4.0, crate::ui::works::draw::COMP_T);
                }
            }
            (None, What::Failed) => p.rect(a - 0.5, y0, a + 0.5, lanes, data::BAD),
            _ => {}
        }
    }
}

fn p_k(one: f32) -> i32 {
    (1.0 / one).round() as i32
}

/// The needle at a moment: where the journal's picked line is, or now.
pub fn needle(p: &mut Pt, r: Rect, x: f32, c: Rgb) {
    let (_, y0, ..) = super::room::cells(r);
    let one = 1.0 / p.k as f32;
    let x = (x * p.k as f32).round() / p.k as f32;
    p.rect(x - one, y0 - 1.0, x + 1.0 + one, y0 + 21.0, DEEP);
    p.rect(x, y0 - 2.0, x + 1.0, y0 + 20.0, c);
    p.ell(x + 0.5, y0 - 2.0, 1.8, 1.8, c);
}
