//! A small GIF89a writer: one global palette (median cut over every frame), NETSCAPE2.0
//! looping, LZW, and per-frame sub-rectangles where unchanged pixels are transparent
//! ("do not dispose"), so an ambient loop costs little more than its moving pixels.
use std::collections::HashMap;

/// A pixel of a frame: RGB, or `None` for "nothing here" (drawn as the transparent index).
pub type Px = Option<[u8; 3]>;

/// Index reserved for transparency (palette entries 0..255 hold colours).
pub const TRANSPARENT: u8 = 255;

/// Median cut: at most `n` colours for the weighted colour histogram, with every colour in
/// `fixed` kept exact (they take palette slots first).
pub fn median_cut(hist: &HashMap<[u8; 3], u32>, fixed: &[[u8; 3]], n: usize) -> Vec<[u8; 3]> {
    let mut pal: Vec<[u8; 3]> = vec![];
    for c in fixed {
        if !pal.contains(c) && pal.len() < n {
            pal.push(*c);
        }
    }
    let mut rest: Vec<([u8; 3], u32)> = hist.iter().filter(|(c, _)| !pal.contains(c)).map(|(c, w)| (*c, *w)).collect();
    rest.sort(); // deterministic order regardless of hash order
    let room = n - pal.len();
    if rest.len() <= room {
        pal.extend(rest.iter().map(|(c, _)| *c));
        return pal;
    }
    // boxes are index ranges into `rest`; split the one with the widest channel (weighted by
    // its pixel count, so big areas like the sky get the most shades) at its weighted median
    let mut boxes: Vec<(usize, usize)> = vec![(0, rest.len())];
    let spread = |b: &[([u8; 3], u32)]| -> (usize, u32) {
        let mut best = (0, 0);
        for ch in 0..3 {
            let lo = b.iter().map(|e| e.0[ch]).min().unwrap_or(0);
            let hi = b.iter().map(|e| e.0[ch]).max().unwrap_or(0);
            if (hi - lo) as u32 > best.1 {
                best = (ch, (hi - lo) as u32);
            }
        }
        best
    };
    while boxes.len() < room {
        let mut pick: Option<(usize, u64)> = None;
        for (k, &(a, b)) in boxes.iter().enumerate() {
            if b - a < 2 {
                continue;
            }
            let (_, s) = spread(&rest[a..b]);
            let w: u64 = rest[a..b].iter().map(|e| e.1 as u64).sum();
            let score = s as u64 * (w as f64).sqrt() as u64 + s as u64;
            if s > 0 && pick.is_none_or(|p| score > p.1) {
                pick = Some((k, score));
            }
        }
        let Some((k, _)) = pick else { break };
        let (a, b) = boxes[k];
        let (ch, _) = spread(&rest[a..b]);
        rest[a..b].sort_by_key(|e| (e.0[ch], e.0));
        let total: u64 = rest[a..b].iter().map(|e| e.1 as u64).sum();
        let mut acc = 0u64;
        let mut cut = a + 1;
        for (i, e) in rest[a..b].iter().enumerate() {
            acc += e.1 as u64;
            if acc * 2 >= total {
                cut = (a + i + 1).clamp(a + 1, b - 1);
                break;
            }
        }
        boxes[k] = (a, cut);
        boxes.push((cut, b));
    }
    for (a, b) in boxes {
        let w: u64 = rest[a..b].iter().map(|e| e.1 as u64).sum::<u64>().max(1);
        let mut s = [0u64; 3];
        for e in &rest[a..b] {
            for ch in 0..3 {
                s[ch] += e.0[ch] as u64 * e.1 as u64;
            }
        }
        pal.push([(s[0] / w) as u8, (s[1] / w) as u8, (s[2] / w) as u8]);
    }
    pal
}

/// Nearest palette entry (squared RGB distance), memoised per colour.
pub struct Mapper<'a> {
    pal: &'a [[u8; 3]],
    memo: HashMap<[u8; 3], u8>,
}
impl<'a> Mapper<'a> {
    pub fn new(pal: &'a [[u8; 3]]) -> Self {
        Mapper { pal, memo: HashMap::new() }
    }
    pub fn index(&mut self, c: [u8; 3]) -> u8 {
        if let Some(&i) = self.memo.get(&c) {
            return i;
        }
        let d = |p: &[u8; 3]| -> i32 { (0..3).map(|k| (p[k] as i32 - c[k] as i32).pow(2)).sum() };
        let i = self.pal.iter().enumerate().min_by_key(|(i, p)| (d(p), *i)).map(|(i, _)| i).unwrap_or(0) as u8;
        self.memo.insert(c, i);
        i
    }
}

/// GIF LZW for 8-bit indices (minimum code size 8), as the bytes of the image data (without
/// the leading code-size byte or the sub-block framing).
pub fn lzw(data: &[u8]) -> Vec<u8> {
    const CLEAR: u16 = 256;
    const EOI: u16 = 257;
    let mut out = Vec::with_capacity(data.len() / 2);
    let (mut acc, mut nbits) = (0u32, 0u32);
    let mut width = 9u32;
    let mut emit = |code: u16, width: u32, out: &mut Vec<u8>| {
        acc |= (code as u32) << nbits;
        nbits += width;
        while nbits >= 8 {
            out.push(acc as u8);
            acc >>= 8;
            nbits -= 8;
        }
    };
    let mut dict: HashMap<u32, u16> = HashMap::with_capacity(4096);
    let mut next = 258u16;
    emit(CLEAR, width, &mut out);
    let mut it = data.iter();
    let Some(&first) = it.next() else {
        emit(EOI, width, &mut out);
        if nbits > 0 {
            out.push(acc as u8);
        }
        return out;
    };
    let mut cur = first as u16;
    for &b in it {
        let key = (cur as u32) << 8 | b as u32;
        if let Some(&c) = dict.get(&key) {
            cur = c;
            continue;
        }
        emit(cur, width, &mut out);
        if next < 4096 {
            dict.insert(key, next);
            // the decoder adds its entry one code later, so widen once `next` passes 2^width
            if next as u32 == 1 << width && width < 12 {
                width += 1;
            }
            next += 1;
        } else {
            emit(CLEAR, width, &mut out);
            dict.clear();
            next = 258;
            width = 9;
        }
        cur = b as u16;
    }
    emit(cur, width, &mut out);
    // the decoder would have grown its table on this last code too
    if next < 4096 && next as u32 == 1 << width && width < 12 {
        width += 1;
    }
    emit(EOI, width, &mut out);
    if nbits > 0 {
        out.push(acc as u8);
    }
    out
}

fn sub_blocks(out: &mut Vec<u8>, data: &[u8]) {
    for c in data.chunks(255) {
        out.push(c.len() as u8);
        out.extend_from_slice(c);
    }
    out.push(0);
}

/// Encode `frames` (each `w*h` pixels) as a looping GIF at the given per-frame delays
/// (centiseconds). Frame 0 is written whole; later frames only their changed rectangle.
pub fn encode(w: u16, h: u16, frames: &[Vec<Px>], delays: &[u16], fixed: &[[u8; 3]]) -> Vec<u8> {
    let mut hist: HashMap<[u8; 3], u32> = HashMap::new();
    for f in frames {
        for c in f.iter().flatten() {
            *hist.entry(*c).or_insert(0) += 1;
        }
    }
    let pal = median_cut(&hist, fixed, 255);
    let mut map = Mapper::new(&pal);
    let idx: Vec<Vec<u8>> = frames.iter().map(|f| f.iter().map(|p| p.map(|c| map.index(c)).unwrap_or(TRANSPARENT)).collect()).collect();
    encode_indexed(w, h, &pal, &idx, delays)
}

/// Encode already-indexed frames (index 255 = transparent) with palette `pal` (≤ 255 colours).
pub fn encode_indexed(w: u16, h: u16, pal: &[[u8; 3]], idx: &[Vec<u8>], delays: &[u16]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"GIF89a");
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.push(0xF7); // global colour table, 8 bits of colour resolution, 256 entries
    out.push(TRANSPARENT); // background colour index
    out.push(0); // pixel aspect ratio
    for i in 0..256 {
        let c = pal.get(i).copied().unwrap_or([0, 0, 0]);
        out.extend_from_slice(&c);
    }
    // NETSCAPE2.0: loop forever
    out.extend_from_slice(&[0x21, 0xFF, 0x0B]);
    out.extend_from_slice(b"NETSCAPE2.0");
    out.extend_from_slice(&[0x03, 0x01, 0x00, 0x00, 0x00]);
    let (wu, hu) = (w as usize, h as usize);
    for (k, f) in idx.iter().enumerate() {
        // the changed rectangle against the previous frame (frame 0: everything)
        let (mut x0, mut y0, mut x1, mut y1) = (0usize, 0usize, wu, hu);
        if k > 0 {
            let p = &idx[k - 1];
            let (mut a, mut b, mut c, mut d) = (wu, hu, 0usize, 0usize);
            for y in 0..hu {
                let row = y * wu;
                for x in 0..wu {
                    if f[row + x] != p[row + x] {
                        a = a.min(x);
                        b = b.min(y);
                        c = c.max(x + 1);
                        d = d.max(y + 1);
                    }
                }
            }
            if c == 0 {
                (a, b, c, d) = (0, 0, 1, 1); // nothing changed: a 1×1 transparent patch
            }
            (x0, y0, x1, y1) = (a, b, c, d);
        }
        let delay = delays.get(k).copied().unwrap_or(8);
        // graphic control: disposal 1 (do not dispose), transparent index on
        out.extend_from_slice(&[0x21, 0xF9, 0x04, 0x05]);
        out.extend_from_slice(&delay.to_le_bytes());
        out.extend_from_slice(&[TRANSPARENT, 0x00]);
        out.push(0x2C);
        for v in [x0, y0, x1 - x0, y1 - y0] {
            out.extend_from_slice(&(v as u16).to_le_bytes());
        }
        out.push(0); // no local table, not interlaced
        let mut data = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0..y1 {
            for x in x0..x1 {
                let i = y * wu + x;
                let v = f[i];
                // unchanged pixels become transparent (the previous frame shows through)
                data.push(if k > 0 && idx[k - 1][i] == v { TRANSPARENT } else { v });
            }
        }
        out.push(8);
        sub_blocks(&mut out, &lzw(&data));
    }
    out.push(0x3B);
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Test-only GIF LZW decoder (minimum code size 8).
    fn unlzw(data: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        let mut dict: Vec<Vec<u8>> = vec![];
        let reset = |d: &mut Vec<Vec<u8>>| {
            d.clear();
            for i in 0..256 {
                d.push(vec![i as u8]);
            }
            d.push(vec![]);
            d.push(vec![]);
        };
        reset(&mut dict);
        let (mut acc, mut nbits, mut pos) = (0u32, 0u32, 0usize);
        let mut width = 9;
        let mut prev: Option<Vec<u8>> = None;
        loop {
            while nbits < width && pos < data.len() {
                acc |= (data[pos] as u32) << nbits;
                nbits += 8;
                pos += 1;
            }
            if nbits < width {
                panic!("ran out of data before EOI");
            }
            let code = (acc & ((1 << width) - 1)) as usize;
            acc >>= width;
            nbits -= width;
            if code == 256 {
                reset(&mut dict);
                width = 9;
                prev = None;
                continue;
            }
            if code == 257 {
                break;
            }
            let entry = if code < dict.len() {
                dict[code].clone()
            } else {
                let p = prev.clone().expect("KwKwK without a previous code");
                assert_eq!(code, dict.len(), "code out of range");
                let mut e = p.clone();
                e.push(p[0]);
                e
            };
            out.extend_from_slice(&entry);
            if let Some(p) = prev {
                if dict.len() < 4096 {
                    let mut e = p;
                    e.push(entry[0]);
                    dict.push(e);
                }
                if dict.len() == 1 << width && width < 12 {
                    width += 1;
                }
            }
            prev = Some(entry);
        }
        out
    }

    /// width, height, palette, frames composited as indices, delays, loops forever?
    pub type Decoded = (usize, usize, Vec<[u8; 3]>, Vec<Vec<u8>>, Vec<u16>, bool);

    /// Test-only GIF reader.
    pub fn decode(g: &[u8]) -> Decoded {
        assert_eq!(&g[..6], b"GIF89a");
        assert_eq!(*g.last().unwrap(), 0x3B, "trailer");
        let w = u16::from_le_bytes([g[6], g[7]]) as usize;
        let h = u16::from_le_bytes([g[8], g[9]]) as usize;
        assert_eq!(g[10] & 0x80, 0x80, "global colour table");
        let n = 2usize << (g[10] & 7);
        let pal: Vec<[u8; 3]> = (0..n).map(|i| [g[13 + 3 * i], g[14 + 3 * i], g[15 + 3 * i]]).collect();
        let mut p = 13 + 3 * n;
        let mut canvas = vec![TRANSPARENT; w * h];
        let (mut frames, mut delays, mut looping) = (vec![], vec![], false);
        let mut transp: Option<u8> = None;
        let blocks = |p: &mut usize| -> Vec<u8> {
            let mut d = vec![];
            loop {
                let len = g[*p] as usize;
                *p += 1;
                if len == 0 {
                    break;
                }
                d.extend_from_slice(&g[*p..*p + len]);
                *p += len;
            }
            d
        };
        loop {
            match g[p] {
                0x21 => {
                    let label = g[p + 1];
                    p += 2;
                    let d = blocks(&mut p);
                    if label == 0xF9 {
                        delays.push(u16::from_le_bytes([d[1], d[2]]));
                        transp = (d[0] & 1 == 1).then_some(d[3]);
                        assert_eq!((d[0] >> 2) & 7, 1, "do not dispose");
                    } else if label == 0xFF && d.starts_with(b"NETSCAPE2.0") {
                        looping = d[11] == 1 && d[12] == 0 && d[13] == 0;
                    }
                }
                0x2C => {
                    let r = |i: usize| u16::from_le_bytes([g[p + i], g[p + i + 1]]) as usize;
                    let (x0, y0, fw, fh) = (r(1), r(3), r(5), r(7));
                    assert_eq!(g[p + 9], 0, "no local table");
                    p += 10;
                    assert_eq!(g[p], 8, "min code size");
                    p += 1;
                    let px = unlzw(&blocks(&mut p));
                    assert_eq!(px.len(), fw * fh);
                    for y in 0..fh {
                        for x in 0..fw {
                            let v = px[y * fw + x];
                            if Some(v) != transp {
                                canvas[(y0 + y) * w + x0 + x] = v;
                            }
                        }
                    }
                    frames.push(canvas.clone());
                }
                0x3B => break,
                b => panic!("unexpected block {b:#x} at {p}"),
            }
        }
        (w, h, pal, frames, delays, looping)
    }

    #[test]
    fn lzw_round_trip() {
        let mut cases: Vec<Vec<u8>> = vec![vec![], vec![7], vec![0; 100_000], (0..=255u8).collect()];
        // a long, varied stream: the dictionary fills and is cleared several times
        let mut s = 12345u32;
        cases.push(
            (0..200_000)
                .map(|_| {
                    s = s.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    ((s >> 16) % 40) as u8
                })
                .collect(),
        );
        cases.push((0..50_000).map(|i| ((i / 7) % 255) as u8).collect());
        cases.push((0..70_000).map(|i| ((i * 31 + i / 3) % 256) as u8).collect());
        for c in cases {
            assert_eq!(unlzw(&lzw(&c)), c, "round trip of {} bytes", c.len());
        }
    }

    #[test]
    fn gif_round_trip_and_framing() {
        let (w, h) = (37u16, 21u16);
        let pal: Vec<[u8; 3]> = (0..40u32).map(|i| [(i * 6) as u8, (255 - i * 6) as u8, (i * 37 % 256) as u8]).collect();
        let mut frames = vec![];
        for k in 0..5usize {
            let f: Vec<u8> = (0..w as usize * h as usize)
                .map(|i| {
                    let (x, y) = (i % w as usize, i / w as usize);
                    if x < 3 {
                        TRANSPARENT // a transparent margin that never changes
                    } else if (x + k * 3) % 11 < 2 && y > 5 && y < 12 {
                        (30 + k) as u8 // something moving
                    } else {
                        ((x / 4 + y / 3) % 20) as u8
                    }
                })
                .collect();
            frames.push(f);
        }
        frames.push(frames[4].clone()); // an unchanged frame
        let delays = [8u16, 8, 9, 8, 8, 9];
        let g = encode_indexed(w, h, &pal, &frames, &delays);
        assert_eq!(&g[..6], b"GIF89a");
        assert_eq!(*g.last().unwrap(), 0x3B);
        let (dw, dh, dpal, dframes, ddelays, looping) = decode(&g);
        assert_eq!((dw, dh), (w as usize, h as usize));
        assert!(looping, "NETSCAPE2.0 loop forever");
        assert_eq!(&dpal[..pal.len()], &pal[..]);
        assert_eq!(ddelays, delays);
        assert_eq!(dframes, frames, "composited frames match");
    }

    #[test]
    fn median_cut_keeps_fixed_and_caps() {
        let mut hist = HashMap::new();
        for r in 0..64u8 {
            for g in 0..16u8 {
                hist.insert([r * 4, g * 16, 100], 1 + r as u32);
            }
        }
        let fixed = [[243, 234, 211], [10, 20, 30]];
        hist.insert(fixed[0], 5000);
        let pal = median_cut(&hist, &fixed, 255);
        assert!(pal.len() <= 255);
        assert_eq!(&pal[..2], &fixed[..]);
        let mut m = Mapper::new(&pal);
        assert_eq!(m.index(fixed[0]), 0);
        // few colours: exact
        let small: HashMap<[u8; 3], u32> = [([1, 2, 3], 4), ([9, 9, 9], 1)].into_iter().collect();
        let p = median_cut(&small, &[], 255);
        assert_eq!(p.len(), 2);
    }
}
