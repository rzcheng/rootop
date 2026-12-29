//! The border's palette, and its pixel maps for the standard look and for half blocks. Each letter
//! is a role (`PAL`); a map's last row stands on the grass.

pub const PAL: [(u8, u32); 24] = [
    // moss and stems, dark to light; the moss's spore heads
    (b'd', 0x2f4a2a),
    (b'm', 0x4a6b38),
    (b'l', 0x71904e),
    (b'h', 0x8fa06a),
    // fern
    (b'e', 0x24463a),
    (b'f', 0x3a6a4c),
    (b'g', 0x689a5c),
    // bells: plum (blue ones looked like falling rain)
    (b'n', 0x463a58),
    (b'b', 0x6b5a7e),
    (b'B', 0xa893b4),
    // papery pods: a dusty brown (green ones were sprouts)
    (b'q', 0x5b4540),
    (b'p', 0x8c6c60),
    (b'P', 0xb99a8a),
    // the succulent's jade heart
    (b'u', 0x3c4f42),
    (b'v', 0x5f7d68),
    (b'V', 0xa9bfa0),
    // bark
    (b't', 0x4a3a34),
    (b'T', 0x77655a),
    // moon leaves: silver, a little green (blue-white ones were snow)
    (b'x', 0x70857c),
    (b'w', 0xabbdb0),
    (b'W', 0xd6ebe4),
    // edging stones
    (b'r', 0x6e675e),
    (b'R', 0xa39a8c),
    // a mote, which is its own light
    (b'*', 0xd6ebe4),
];

/// The rim of an HD mote.
pub const MOTE_RIM: u32 = 0x5f7d68;

/// One plant's rows.
pub type Map = &'static [&'static str];

/// The standard look, 2x4 px a cell (moss, fern, bell, pod, spiral, moon).
pub const STD: [Map; 6] = [
    &["..h...h..", ".mlm.ll..", "mllmmllmd", "dmmddmmdd"],
    &[".....ggg.", "....geeeg", ".gg.gegeg", "geeggegg.", "gegg.fe..", "gge..f...", ".f..fe...", ".fe.f..g.", "g.fff.g..", ".gffeg...", "..fef...."],
    &["...ll..", "..l..b.", ".bl.bBb", "bBb.b.b", "b.b.m..", "..lm...", ".bm....", "bBbm.b.", "b.b.mBb", "...mb.b", ".l.m.l.", "..dmd.."],
    &["....P....", "...pPp...", ".P.qPq.P.", "pPp.q.pPp", "qPq.P.qPq", ".q.pPp.q.", ".t.qPq.t.", "..t.q.t..", "..tTtTt..", "...tT...."],
    &["....l....", "..l.m.l..", "l.mlmlm.l", "mlmvVvmlm", ".mvVuVvm.", "lmmvuVmml", ".dmmvmmd.", "..ddmdd.."],
    &[
        "...Ww....",
        "..WWwx...",
        "..Wwxx.W.",
        "WW.xx.WWw",
        "WwxT..Wwx",
        "wxxT..xxx",
        ".xxTT.Tx.",
        "...TTT...",
        "....T....",
        "....TT...",
        "...TT....",
        "...T.....",
        "...Tt....",
        "..tTTt...",
    ],
];

/// Half blocks, 1x2 px a cell.
pub const BLOCKS: [Map; 6] = [
    &[".h..h..", "mllmll.", "dmmddmd"],
    &["....gg.", ".gg.geg", "geg.gg.", "gg..f..", ".f.f..g", ".gff.g.", "..fe..."],
    &["..ll...", ".bl.b..", "bBbmBb.", "b.bmb.b", "..bm...", ".bBbm..", "...m...", "..dmd.."],
    &["...P...", ".P.p.P.", "pPp.pPp", ".q.P.q.", ".tpPpt.", "..tqt..", "...T..."],
    &["...l...", "l.lml.l", "mlvVvlm", ".mVuVm.", "lmvuVml", ".ddmdd."],
    &["..Ww...", ".WWwx..", "..xx.W.", "WW.TWWx", "wxxT.xx", "...T...", "...TT..", "..tTt.."],
];

/// The seedling's four steps. `W` and `w` are its closed bud: they wear the next plant's colours.
pub const SEED_STD: [Map; 4] = [
    &["l.l", ".d."],
    &[".l.l.", "..m..", "..d.."],
    &["..W..", "..w..", ".lml.", "..m..", "..d.."],
    &["..W..", ".wWw.", "..w..", "..m..", ".lml.", "..m..", "..d.."],
];
pub const SEED_BLOCKS: [Map; 4] = [&["l.l", ".d."], &["l.l", ".m.", ".d."], &[".W.", "lml", ".d."], &[".W.", "wWw", ".m.", "lml", ".d."]];

/// The edging stones along the lip (on the row the grass stands in), and the seedling's own ring:
/// a patch of bare soil between two raised stones, so even its first step is seen in the grass.
pub const STONES_STD: Map = &["Rr.Rr..Rr."];
pub const STONES_BLOCKS: Map = &["Rr..Rr.."];
pub const RING_STD: Map = &["R.......R", "rrtttttrr"];
pub const RING_BLOCKS: Map = &["R.....R", "rrtttrr"];

/// The next plant's colours for the seedling's bud (light, dark).
pub const BUD: [(u8, u8); 6] = [(b'h', b'm'), (b'g', b'f'), (b'B', b'b'), (b'P', b'p'), (b'V', b'v'), (b'W', b'w')];
