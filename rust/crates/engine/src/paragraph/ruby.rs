//! Readings are shaped separately from their addressable bases. They
//! never insert caret stops into the paragraph or change plain offsets.
mod kunten;
mod labels;
mod placement;
pub use kunten::Kunten;
pub(crate) use kunten::written as written_kunten;
pub(super) use kunten::{Marks, attach as attach_kunten, prepare as prepare_kunten};
pub(super) use labels::Labels;
mod prepare;
use super::Line;
use crate::{Point, Rect};
pub(super) use placement::attach;
pub use postext_measure::cjk::ruby::Side as RubyPosition;
pub(crate) use prepare::annotation_style;
pub(super) use prepare::{Seed, measures, prepare};
use std::ops::Range;
use std::sync::Arc;

/// One positioned reading fragment. A fragment may include several
/// scripts, fonts and glyph runs. Offsets in its line refer to the
/// pronunciation. Use [Reading::source] for document positions.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadingRun {
    /// Shaped text and glyph positions in local coordinates.
    pub line: Arc<Line>,
    /// Translate the shaped line by this vector from the base line's
    /// aligned origin before applying any page or frame transforms.
    pub origin: Point,
    /// Inline displacement from the start of the allocated base.
    pub dx: f64,
    /// Cross-axis displacement from the parent baseline. Negative is over.
    pub dy: f64,
    /// A tone mark that remains upright in vertical text.
    pub upright: bool,
}

impl ReadingRun {
    /// Tight glyph bounds in the enclosing line's local axes.
    pub fn ink_bounds(&self) -> Option<Rect> {
        self.line.runs.iter().filter_map(|r| r.ink).reduce(Rect::union).map(|r| r.translate(self.origin))
    }
}

/// A pronunciation associated with a base on one composed line.
/// All distances are document pixels and offsets are UTF-16. The
/// ordinal identifies an annotation in this paragraph only.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// Original text of the reading, before any full-size kana substitution.
    pub text: Arc<str>,
    /// Span of the base in the resolved paragraph. It is also the
    /// span on its glyph runs. A span can use several fallback faces.
    pub span: u32,
    /// Base in the displayed paragraph.
    pub base: Range<usize>,
    /// Original source interval of the base, excluding annotation syntax.
    pub source: Range<usize>,
    /// One-based annotation ordinal, shared by paired cells of a word.
    pub id: usize,
    /// True for a reading covering the entire unsplittable base.
    pub group: bool,
    /// True if neighbouring readings participate in the same word.
    pub jukugo: bool,
    /// Set by the Japanese rules, which place the words of a line together.
    pub(crate) japanese: bool,
    /// Placement relative to the written line.
    pub position: RubyPosition,
    /// Language used for reading glyph selection.
    pub language: Arc<str>,
    /// Start of the allocated base relative to the aligned line origin.
    pub start: f64,
    /// Base advance before making space for the reading.
    pub base_width: f64,
    /// Base advance in the interchange tree, equal to [Self::base_width].
    /// The allocated box can be wider at either line edge.
    pub exchange_base_width: f64,
    /// Allocated width, excluding any following justification gap.
    pub width: f64,
    /// Total reading advance, or the side column and its gap.
    pub reading_width: f64,
    /// Additional leading inset of the base ink.
    pub inset: f64,
    /// Additional tracking of the base glyphs.
    pub tracking: f64,
    /// Shaped reading fragments in logical order.
    pub runs: Arc<[ReadingRun]>,
}

impl Reading {
    /// Union of the fragment ink bounds relative to the aligned line.
    pub fn ink_bounds(&self) -> Option<Rect> {
        self.runs.iter().filter_map(ReadingRun::ink_bounds).reduce(Rect::union)
    }
}

impl Line {
    /// Index of the reading attached to a particular base glyph run.
    /// The run must belong to this line. All fallback runs of a single
    /// base resolve to the same entry in [Line::readings].
    pub fn reading_index(&self, run: &crate::GlyphRun) -> Option<usize> {
        self.readings.as_ref()?.binary_search_by_key(&run.span?, |r| r.span).ok()
    }

    /// Attached reading ink in logical order. The base glyph runs
    /// remain in [Line::runs] and the base text stays in [Line::text].
    pub fn readings(&self) -> &[Reading] {
        self.readings.as_ref().map_or(&[], |r| r.as_slice())
    }
}
