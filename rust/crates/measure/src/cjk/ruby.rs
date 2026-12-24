//! Inline-axis geometry of annotated bases. The caller supplies real
//! glyph advances for the base and reading. No font access, strings
//! or graphical backend are needed while trying alternative breaks.
mod jis;
mod plan;
#[cfg(test)]
mod tests;

use super::classes::{CjkClass, cjk_class_of, is_cjk_grapheme};
use super::units::{CjkSpanIn, CjkUnit, ORIENT_NONE, UFLAG_FIRST_CJK, UFLAG_LAST_CJK, UFLAG_RUBY, UnitKind};
pub(super) use plan::Plan;

const EPS: f64 = 1e-6;

/// Position on the cross axis. Right is a column beside a horizontal base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Over,
    Under,
    Right,
}

/// Treatment of extra advance in a Japanese annotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Center,
    Start,
    Jis,
}

/// How much of a longer reading may extend onto adjacent units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overhang {
    Quarter,
    None,
    Kana,
    Any,
}

/// Extra Japanese composition rules. A nonzero word identifies the
/// contiguous per-character readings in a single jukugo annotation.
#[derive(Clone, Copy, Debug)]
pub struct Jis {
    pub align: Align,
    pub overhang: Overhang,
    pub word: u32,
}

/// One unbreakable base and its pronunciation in the same coordinate
/// system as the enclosing paragraph. Advances include authored spacing.
#[derive(Clone, Copy, Debug)]
pub struct Base {
    /// Start of a complete input span in UTF-16.
    pub start: u32,
    /// Base advance, before spreading it for the reading.
    pub width: f64,
    /// Number of extended graphemes in the base.
    pub graphemes: u32,
    /// First scalar of the first and last grapheme, for break classes.
    pub edges: [u32; 2],
    /// Reading advance. For a side column this includes its gap and tone.
    pub reading: f64,
    /// Number of extended graphemes in the reading.
    pub count: u32,
    /// Nominal reading size before scaling a phonetic symbol.
    pub em: f64,
    /// Side of the annotated base.
    pub side: Side,
    /// Phonetic symbols use a narrower gap between consecutive readings.
    pub zhuyin: bool,
    /// Optional Japanese spacing and edge rules.
    pub jis: Option<Jis>,
}

impl Base {
    pub(super) fn unit(&self, span: &CjkSpanIn, si: usize, enclosed: bool, mut flags: u32) -> Option<CjkUnit> {
        if self.start != span.start
            || self.graphemes == 0
            || self.graphemes > span.len
            || self.count == 0
            || !self.em.is_finite()
            || self.em <= 0.
            || !self.width.is_finite()
            || self.width < 0.
            || !self.reading.is_finite()
            || self.reading < 0.
        {
            return None;
        }
        let [first, last] = self.edges;
        if is_cjk_grapheme(first, enclosed) {
            flags |= UFLAG_FIRST_CJK;
        }
        if is_cjk_grapheme(last, enclosed) {
            flags |= UFLAG_LAST_CJK;
        }
        Some(CjkUnit {
            kind: UnitKind::Text,
            text_start: self.start,
            text_len: span.len,
            width: self.width,
            full_width: 0.,
            graphemes: self.graphemes,
            first: cjk_class_of(first, enclosed),
            last: cjk_class_of(last, enclosed),
            font_slot: span.font_slot,
            orient: ORIENT_NONE,
            span_idx: si as u32,
            style_key: span.style_key,
            flags: flags | UFLAG_RUBY,
            place: [0.; 2],
            scale: 0.,
            shift: 0.,
            punct: Default::default(),
        })
    }
}

/// Final positions in the inline direction, relative to the start
/// of this base's allocated box. A negative reading start is valid.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Source start of the corresponding input base.
    pub start: u32,
    /// Allocated advance before any following inter-unit justification.
    pub width: f64,
    /// Amount by which the base ink moves into the allocated box.
    pub inset: f64,
    /// Extra tracking between base graphemes.
    pub tracking: f64,
    /// Leading edge of the first reading grapheme.
    pub dx: f64,
    /// Space between reading graphemes, zero for an unbroken run.
    pub gap: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Allow {
    start: f64,
    end: f64,
}

fn blank(class: CjkClass) -> bool {
    matches!(class, CjkClass::IdeoSpace | CjkClass::Dash | CjkClass::Ellipsis)
}
