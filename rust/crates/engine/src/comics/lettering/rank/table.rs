//! A table over legal boundary pairs. Row j stores only widths starting
//! after j cuts, up to and including the next mandatory cut.
use super::{BreakPoint, check};
use crate::{CancellationToken, Error, Result, comics::parse::space};
use postext_measure::cjk::classes::is_cjk_code_point;
use std::ops::Range;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

const MAX_WIDTHS: usize = 1 << 20;
const MAX_CUTS: usize = 4096;

#[derive(Clone, Copy, Debug, Default)]
struct Counts {
    letters: u32,
    east: u32,
    visible: u32,
}

impl Counts {
    fn add(&mut self, c: char) {
        if ('\u{2066}'..='\u{2069}').contains(&c) {
            return;
        }
        let category = c.general_category_group();
        self.letters += u32::from(matches!(category, GeneralCategoryGroup::Letter | GeneralCategoryGroup::Number));
        self.east += u32::from(is_cjk_code_point(c as u32, false));
        self.visible += u32::from(
            !space(c) && !matches!(category, GeneralCategoryGroup::Punctuation | GeneralCategoryGroup::Symbol),
        );
    }
}

// One forward scan for the two possible positions at every break.
// An index between the halves of a supplementary character is invalid.
struct Scan<'a> {
    chars: std::str::Chars<'a>,
    count: Counts,
    units: usize,
}
impl Scan<'_> {
    fn to(&mut self, position: usize) -> Result<Counts> {
        while self.units < position {
            let c = self.chars.next().ok_or(Error::InvalidPosition)?;
            self.units += c.len_utf16();
            self.count.add(c);
        }
        if self.units != position {
            return Err(Error::InvalidPosition);
        }
        Ok(self.count)
    }
}

#[derive(Clone, Copy, Debug)]
struct Row {
    start: Counts,
    end: Counts,
    index: usize,
    until: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Width {
    pub pixels: f64,
    pub lone: f64,
}

pub(super) struct Table<'a, M> {
    pub points: &'a [BreakPoint],
    pub forced: usize,
    pub cjk: bool,
    rows: Vec<Row>,
    values: Vec<Width>,
    total: Option<f64>,
    pub(super) measure: M,
}

impl<'a, M: super::LineMeasure> Table<'a, M> {
    pub fn new(text: &str, points: &'a [BreakPoint], measure: M) -> Result<Self> {
        if points.len() > MAX_CUTS || text.len() > 4 << 20 {
            return Err(Error::Limit("balloon break input"));
        }
        if !points.last().is_some_and(|p| p.forced && p.end == p.next) {
            return Err(Error::Layout("missing final balloon break".into()));
        }
        let mut scan = Scan { chars: text.chars(), units: 0, count: Counts::default() };
        let mut start = scan.count;
        let mut rows = Vec::with_capacity(points.len());
        let mut from = 0;
        let mut entries = 0;
        let mut forced = 0;
        for (i, p) in points.iter().enumerate() {
            if !p.penalty.is_finite() {
                return Err(Error::Layout("non-finite break penalty".into()));
            }
            if i + 1 != points.len() && p.next <= scan.units {
                return Err(Error::InvalidPosition);
            }
            let end = scan.to(p.end)?;
            rows.push(Row { start, end, index: 0, until: 0 });
            start = scan.to(p.next)?;
            if p.forced {
                forced += 1;
                for (offset, row) in rows[from..=i].iter_mut().enumerate() {
                    row.index = entries;
                    row.until = i + 1;
                    entries += i + 1 - from - offset;
                }
                if entries > MAX_WIDTHS {
                    return Err(Error::Limit("balloon width table"));
                }
                from = i + 1;
            }
        }
        if scan.chars.next().is_some() {
            return Err(Error::InvalidPosition);
        }
        let values = vec![Width { pixels: f64::NAN, lone: 0. }; entries];
        Ok(Self { points, forced, cjk: start.east != 0, rows, values, total: None, measure })
    }

    pub fn start(&self, j: usize) -> usize {
        if j == 0 { 0 } else { self.points[j - 1].next }
    }
    pub fn until(&self, j: usize) -> usize {
        self.rows[j].until
    }

    fn measure(&mut self, range: Range<usize>) -> Result<f64> {
        let w = self.measure.advance(range)?;
        if w < 0. || !w.is_finite() {
            return Err(Error::Layout("invalid lettering advance".into()));
        }
        Ok(w)
    }

    pub fn total(&mut self, cancel: Option<&CancellationToken>) -> Result<f64> {
        if let Some(w) = self.total {
            return Ok(w);
        }
        check(cancel)?;
        let last = self.points.len() - 1;
        let w = if self.forced == 1 { self.width(0, last)?.pixels } else { self.measure(0..self.points[last].end)? };
        self.total = Some(w);
        Ok(w)
    }

    pub fn width(&mut self, j: usize, k: usize) -> Result<Width> {
        let row = self.rows[j];
        debug_assert!(j <= k && k < row.until);
        let index = row.index + (k - j);
        let cached = self.values[index];
        if !cached.pixels.is_nan() {
            return Ok(cached);
        }
        let range = self.start(j)..self.points[k].end;
        let pixels = self.measure(range)?;
        let end = self.rows[k].end;
        // A whole explicitly requested line is never a stranded word.
        let lone = if self.points[k].forced && (j == 0 || self.points[j - 1].forced) {
            0.
        } else if end.letters == row.start.letters {
            9.
        } else if end.east > row.start.east && end.visible - row.start.visible <= 1 {
            4.
        } else {
            0.
        };
        let w = Width { pixels, lone };
        self.values[index] = w;
        Ok(w)
    }
}
