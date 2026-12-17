//! Unified text measurement, Arabic marks, glyph fallback, and rich/RTL
//! paragraph breaking engine for postext (#2406).

pub mod arabic_marks;
pub mod glyph_fallback;
pub mod rich;
pub mod word_measure;

pub use arabic_marks::{AmCandidateOut, AmLineIn, AmSegIn, ArabicMarksBatch, has_arabic_marks_u16};
pub use glyph_fallback::{CoverageSet, GlyphFallbackScanner};
pub use rich::{RichParagraphMeasurer, RichParams, tokenize::SpanIn};
pub use word_measure::{FaceSlot, FontSpec, MAX_FONT_STACK, WordMeasureCache, WordMetrics};
