//! Unified text measurement, Arabic marks, glyph fallback, rich/RTL, and
//! CJK horizontal & vertical paragraph composer for postext (#2406).

pub mod arabic_marks;
pub mod cjk;
pub mod glyph_fallback;
pub mod rich;
pub mod word_measure;

pub use arabic_marks::{AmCandidateOut, AmLineIn, AmSegIn, ArabicMarksBatch, has_arabic_marks_u16};
pub use cjk::{
    CjkComposer, CjkParams,
    classes::{CjkLineBreakLevel, CjkRegion},
    punct::{CjkCompositionCfg, CjkHanging, CjkParaStartBracket, CjkPunctWidth},
    units::{CjkDashMetrics, CjkRouteMode, CjkSpanIn},
};
pub use glyph_fallback::{CoverageSet, GlyphFallbackScanner};
pub use rich::{RichParagraphMeasurer, RichParams, tokenize::SpanIn};
pub use word_measure::{FaceSlot, FontSpec, MAX_FONT_STACK, WordMeasureCache, WordMetrics};
