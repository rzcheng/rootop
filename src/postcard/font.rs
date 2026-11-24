//! A tiny built-in 3×5 pixel font (capitals, digits, a little punctuation). Each glyph is five
//! rows of three bits (4 = left pixel, 2 = middle, 1 = right; `~` is five wide); lowercase
//! draws as capitals.

fn glyph(c: char) -> Option<[u8; 5]> {
    let g: [u8; 5] = match c.to_ascii_uppercase() {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [6, 1, 2, 4, 7],
        '3' => [6, 1, 2, 1, 6],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 6, 1, 6],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 1, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [3, 4, 5, 5, 3],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 2],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [6, 5, 5, 5, 5],
        'O' => [2, 5, 5, 5, 2],
        'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 7, 3],
        'R' => [6, 5, 6, 5, 5],
        'S' => [3, 4, 2, 1, 6],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'W' => [5, 5, 7, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        ':' => [0, 2, 0, 2, 0],
        '·' => [0, 0, 2, 0, 0],
        '.' => [0, 0, 0, 0, 2],
        ',' => [0, 0, 0, 2, 4],
        '-' => [0, 0, 7, 0, 0],
        '~' => [0, 0, 0b01101, 0b10010, 0], // five wide
        '/' => [1, 1, 2, 4, 4],
        '+' => [0, 2, 7, 2, 0],
        '%' => [5, 1, 2, 4, 5],
        '=' => [0, 7, 0, 7, 0],
        '!' => [2, 2, 2, 0, 2],
        '_' => [0, 0, 0, 0, 7],
        '(' => [1, 2, 2, 2, 1],
        ')' => [4, 2, 2, 2, 4],
        '#' => [5, 7, 5, 7, 5],
        '\'' => [2, 2, 0, 0, 0],
        '×' => [0, 5, 2, 5, 0],
        '✓' => [0, 1, 1, 6, 2],
        ' ' => [0; 5],
        _ => return None,
    };
    Some(g)
}

/// Advance of one character in pixels (space and dots are narrower).
fn advance(c: char) -> i32 {
    match c {
        ' ' => 3,
        '.' | ':' | '·' | '\'' | '!' | ',' => 3,
        '~' => 6,
        _ => 4,
    }
}

/// Width in pixels of `s` (no trailing gap).
pub fn width(s: &str) -> i32 {
    let w: i32 = s.chars().map(advance).sum();
    (w - 1).max(0)
}

/// Calls `dot(x, y)` for every lit pixel of `s` drawn with its top-left at (x, y).
pub fn draw(s: &str, x: i32, y: i32, mut dot: impl FnMut(i32, i32)) {
    let mut cx = x;
    for c in s.chars() {
        let g = glyph(c).unwrap_or([7, 1, 2, 0, 2]); // unknown: '?'
        // narrow glyphs sit in the middle column of their 2-px cell
        let shift = if advance(c) == 3 && c != ' ' { -1 } else { 0 };
        let cols = if c == '~' { 5 } else { 3 };
        for (row, bits) in g.iter().enumerate() {
            for col in 0..cols {
                if bits & ((1 << (cols - 1)) >> col) != 0 {
                    dot(cx + col + shift, y + row as i32);
                }
            }
        }
        cx += advance(c);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn widths_and_glyphs() {
        assert_eq!(super::width("12"), 7);
        assert_eq!(super::width(""), 0);
        let mut n = 0;
        super::draw("8", 0, 0, |_, _| n += 1);
        assert_eq!(n, 13);
        // every caption character has a glyph
        for c in "0123456789 abcdefghijklmnopqrstuvwxyz:·~-".chars() {
            assert!(super::glyph(c).is_some(), "{c}");
        }
    }
}
