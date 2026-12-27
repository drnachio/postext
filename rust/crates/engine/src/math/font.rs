//! Reader for the packaged TeX metrics and contours. Only this module
//! knows the binary layout. The tables are private, trusted crate data.
//! See data/tex/NOTICE and rust/migration/tex-data.mjs.
use crate::{Point, paint::PathElement};
const DATA: &[u8] = include_bytes!("../../data/tex/glyphs.bin");
const OPERATORS: &[u8] = include_bytes!("../../data/tex/operators.bin");
const fn word(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}
const fn long(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}
const START: usize = 12 + 6 * long(DATA, 4) as usize;
const PATHS: usize = START + 16 * long(DATA, 8) as usize;

// Two packed indices use the same search. Upper bits select a variant
// or operator form, lower 21 bits are the scalar itself.
fn search(bytes: &[u8], tag: u8, c: char) -> Option<u16> {
    let key = ((tag as u32) << 21) | (c as u32);
    let mut lo = 0;
    let mut hi = bytes.len() / 6;
    while lo < hi {
        let i = (hi + lo) / 2;
        match long(bytes, i * 6).cmp(&key) {
            std::cmp::Ordering::Less => lo = i + 1,
            std::cmp::Ordering::Greater => hi = i,
            std::cmp::Ordering::Equal => return Some(word(bytes, i * 6 + 4)),
        }
    }
    None
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Variant(pub u8);
impl Variant {
    pub const NORMAL: Self = Self(0);
    pub const ITALIC: Self = Self(2);
    pub const ALTERNATIVE: Self = Self(23);
    pub fn named(name: &str) -> Option<Self> {
        NAMES.iter().position(|n| *n == name).map(|i| Self(i as u8))
    }
    pub fn size(index: usize) -> Self {
        Self([0, 14, 15, 16, 17, 23].get(index).copied().unwrap_or(0))
    }
    pub fn get(self, c: char) -> Option<Glyph> {
        let index = &DATA[12..START];
        let id = search(index, self.0, c).or_else(|| if self.0 != 0 { search(index, 0, c) } else { None })?;
        (id != u16::MAX).then_some(Glyph(id))
    }
}

/// A glyph handle is local to this version of the embedded data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Glyph(u16);
impl Glyph {
    fn at(self) -> usize {
        START + 16 * self.0 as usize
    }
    pub fn metrics(self) -> [f64; 5] {
        let i = self.at();
        std::array::from_fn(|j| word(DATA, i + 2 * j) as i16 as f64 / 10000.)
    }
    fn body(self) -> (bool, &'static [u8]) {
        let len = word(DATA, self.at() + 10);
        let start = PATHS + long(DATA, self.at() + 12) as usize;
        (len >= 32768, &DATA[start..start + (len & 32767) as usize])
    }
    pub fn alias(self) -> Option<&'static str> {
        let (alias, body) = self.body();
        if alias { std::str::from_utf8(body).ok() } else { None }
    }
    pub fn outline(self) -> impl Iterator<Item = PathElement> {
        let (alias, body) = self.body();
        Contour { bytes: if alias { &[] } else { body }, pen: Point::ZERO, tangent: Point::ZERO }
    }
}

struct Contour {
    bytes: &'static [u8],
    pen: Point,
    tangent: Point,
}
impl Contour {
    fn byte(&mut self) -> u8 {
        let b = self.bytes[0];
        self.bytes = &self.bytes[1..];
        b
    }
    fn delta(&mut self) -> f64 {
        let n = self.byte() as i32;
        let z = if n < 128 { n } else { n - 128 + 128 * self.byte() as i32 };
        ((z >> 1) ^ -(z & 1)) as f64
    }
    fn point(&mut self) -> Point {
        self.pen + Point::new(self.delta(), self.delta())
    }
}
impl Iterator for Contour {
    type Item = PathElement;
    fn next(&mut self) -> Option<Self::Item> {
        if self.bytes.is_empty() {
            return None;
        }
        let op = self.byte();
        let cubic = (op == 7).then(|| self.point());
        let control = match op {
            3 | 7 => Some(self.point()),
            6 => Some(self.pen + self.tangent),
            _ => None,
        };
        self.pen = match op {
            0 => return Some(PathElement::Close),
            4 => Point::new(self.pen.x + self.delta(), self.pen.y),
            5 => Point::new(self.pen.x, self.pen.y + self.delta()),
            _ => self.point(),
        };
        self.tangent = control.map_or(Point::ZERO, |c| self.pen - c);
        Some(if let Some(p) = control {
            if let Some(c) = cubic { PathElement::Cubic(c, p, self.pen) } else { PathElement::Quad(p, self.pen) }
        } else if op == 1 {
            PathElement::Move(self.pen)
        } else {
            PathElement::Line(self.pen)
        })
    }
}
pub(super) fn operator(form: u8, c: char) -> Option<(i8, u8)> {
    search(OPERATORS, form, c).map(|v| (v as i8, (v >> 8) as u8))
}
#[derive(Debug)]
pub(super) struct Delimiter {
    pub code: u32,
    pub vertical: bool,
    pub glyph: u32,
    pub sizes: &'static [f64],
    pub parts: &'static [u32],
    pub dims: &'static [f64],
    pub min: f64,
    pub variants: &'static [usize],
    pub codes: &'static [u32],
    pub full: &'static [f64],
}
include!("../../data/tex/delimiters.rs");
pub(super) fn delimiter(c: char) -> Option<&'static Delimiter> {
    STRETCH.binary_search_by_key(&(c as u32), |d| d.code).ok().map(|i| &STRETCH[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn font_is_sorted_and_all_contours_match_the_reference() {
        assert_eq!(&DATA[..4], b"MJT1");
        assert_eq!(long(DATA, 8), 2400);
        for table in [&DATA[12..START], OPERATORS] {
            assert_eq!(table.len() % 6, 0);
            let mut last = None;
            for r in table.as_chunks::<6>().0 {
                let n = long(r, 0);
                assert!(last.is_none_or(|k| k < n));
                last = Some(n);
                let ch = char::from_u32(n & 0x1fffff).unwrap();
                assert_eq!(search(table, (n >> 21) as u8, ch), Some(word(r, 4)));
            }
        }
        let mut count = 0;
        let mut checksum = 2166136261u32;
        let mut add = |value: i32| {
            count += 1;
            checksum = (checksum ^ value as u32).wrapping_mul(16777619);
        };
        for id in 0..long(DATA, 8) as u16 {
            let glyph = Glyph(id);
            if glyph.body().0 {
                assert!(!glyph.alias().unwrap().is_empty());
            }
            for part in glyph.outline() {
                match part {
                    PathElement::Move(p) | PathElement::Line(p) => {
                        add(if matches!(part, PathElement::Move(_)) { 'M' } else { 'L' } as i32);
                        add(p.x as i32);
                        add(-p.y as i32);
                    }
                    PathElement::Quad(p, q) => {
                        add('Q' as i32);
                        add(p.x as i32);
                        add(-p.y as i32);
                        add(q.x as i32);
                        add(-q.y as i32);
                    }
                    PathElement::Close => add('Z' as i32),
                    PathElement::Cubic(a, b, c) => {
                        add('C' as i32);
                        for point in [a, b, c] {
                            add(point.x as i32);
                            add(-point.y as i32);
                        }
                    }
                }
            }
        }
        assert_eq!(count, 442072);
        assert_eq!(checksum, 3024385038);
    }
}
