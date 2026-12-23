//! Single-target words include glued punctuation in the interchange.
//! Keep the exact source ranges in the parsed spans and the glyphs.
use super::GlyphRun;
use crate::{
    Inline,
    markup::{Span, Text},
};
use std::num::NonZeroU32;

/// A change of hyperlink alone must not disable kerning around a word.
/// Neither does inline code that has no style of its own.
/// Authored styling and adjacent distinct targets retain their boundaries.
pub(super) fn joined(one: &Span, two: &Span, plain_code: bool) -> bool {
    let word = |s: &Span| matches!(s.role, Inline::Text) || plain_code && matches!(s.role, Inline::Code);
    let link = |s: &Span| matches!(s.role, Inline::Link(_));
    let code = matches!(one.role, Inline::Code) || matches!(two.role, Inline::Code);
    (word(one) && link(two) || link(one) && word(two) || code && word(one) && word(two))
        && one.marks == two.marks
        && one.range.end == two.range.start
}

pub(super) fn target(text: &Text, first: usize, end: usize) -> Option<NonZeroU32> {
    let spans = text.spans.get(first..)?;
    let delta = spans.iter().take_while(|s| s.range.start < end).position(|s| s.hyperlink().is_some())?;
    NonZeroU32::new((first + delta) as u32 + 1)
}

/// Two adjacent words using the same address share one activation area,
/// including their intervening word space.
pub(super) fn resolve(runs: &mut [GlyphRun], text: &Text) {
    let mut previous: Option<NonZeroU32> = None;
    for run in runs {
        if run.space {
            continue;
        }
        if let (Some(a), Some(b)) = (previous, run.link_span)
            && text.spans[(a.get() - 1) as usize].hyperlink() == text.spans[(b.get() - 1) as usize].hyperlink()
        {
            run.link_span = previous;
        }
        previous = run.link_span;
    }
}
