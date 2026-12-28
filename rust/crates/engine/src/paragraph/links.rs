//! Single-target words include glued punctuation in the interchange.
//! Keep the exact source ranges in the parsed spans and the glyphs.
use super::GlyphRun;
use crate::style::annotations::{FOLD, MARK};
use crate::{
    Inline, TextStyle,
    markup::{Span, Text},
};
use std::num::NonZeroU32;

/// Whether a highlight, an underline or a strike differs. They are painted
/// over the letters and leave their positions alone.
pub(super) fn repainted(one: &Span, two: &Span) -> bool {
    one.attrs.get(MARK) != two.attrs.get(MARK)
        || one.marks.underline != two.marks.underline
        || one.marks.strike != two.marks.strike
}

fn highlighted(span: &Span) -> bool {
    matches!(&span.role, Inline::Mark(name) if &**name == "mark")
}

/// Whether some words of a text have a look of their own, or its letters or
/// words are spaced out.
pub(super) fn formatted(text: &Text, style: &TextStyle) -> bool {
    let plain = |s: &Span| matches!(s.role, Inline::Text | Inline::Link(_) | Inline::Code) || highlighted(s);
    let marks = |s: &Span| s.marks.bold || s.marks.italic || s.marks.small_caps || s.marks.character.is_some();
    style.tracking != 0. || style.word_spacing != 0. || text.spans.iter().any(|s| !plain(s) || marks(s))
}

/// A change of hyperlink alone must not disable kerning around a word.
/// Neither does inline code that has no style of its own, or paint over
/// the same letters. Other authored styling and adjacent distinct targets
/// retain their boundaries. So do, in a `formatted` text, the links that the
/// book makes itself: to an entry of the bibliography or a page of the index.
pub(super) fn joined(one: &Span, two: &Span, (plain_code, formatted): (bool, bool)) -> bool {
    let word =
        |s: &Span| matches!(s.role, Inline::Text) || plain_code && matches!(s.role, Inline::Code) || highlighted(s);
    let own = |url: &str| url.starts_with("#ref-") || url.starts_with("#index-mark-");
    let link = |s: &Span| matches!(&s.role, Inline::Link(url) if !(formatted && own(url)));
    let code = matches!(one.role, Inline::Code) || matches!(two.role, Inline::Code);
    let face = |s: &Span| (s.marks.bold, s.marks.italic, s.marks.small_caps, s.marks.character.clone());
    (word(one) && link(two) || link(one) && word(two) || (code || one.apart() || repainted(one, two)) && word(one) && word(two))
        && face(one) == face(two)
        // The full stop after an address of an entry is kerned with it, and
        // stands apart where the address is a link.
        && !(one.apart() && matches!(one.role, Inline::Link(_)))
        && !two.apart()
        && one.attrs.get(FOLD) == two.attrs.get(FOLD)
        && one.passage_language() == two.passage_language()
        && one.range.end == two.range.start
}

pub(super) fn target(text: &Text, first: usize, end: usize) -> Option<NonZeroU32> {
    let spans = text.spans.get(first..)?;
    let delta = spans.iter().take_while(|s| s.range.start < end).position(|s| s.hyperlink().is_some())?;
    NonZeroU32::new((first + delta) as u32 + 1)
}

/// A word read from the right is one link, also when the link starts or ends
/// inside it. Its letters would otherwise be read as two words.
fn whole(runs: &mut [GlyphRun], text: &Text) {
    let blank = |run: &GlyphRun| text.value.get(run.text.clone()).is_some_and(|t| t.trim().is_empty());
    let part = |run: &GlyphRun| {
        run.rtl()
            && !run.space
            && !run.script_size
            && !blank(run)
            && run.chip.is_none()
            && run.equation.is_none()
            && !run.text.is_empty()
    };
    let word = |a: &GlyphRun, b: &GlyphRun| {
        part(a) && part(b) && a.level == b.level && (a.text.start == b.text.end || b.text.start == a.text.end)
    };
    for word in runs.chunk_by_mut(word) {
        let link = |run: &GlyphRun| {
            let n = run.link_span?;
            matches!(text.spans.get((n.get() - 1) as usize)?.role, Inline::Link(_)).then_some(n)
        };
        for i in 1..word.len() {
            if word[i].link_span.is_none() {
                word[i].link_span = link(&word[i - 1]);
            }
        }
        for i in (1..word.len()).rev() {
            if word[i - 1].link_span.is_none() {
                word[i - 1].link_span = link(&word[i]);
            }
        }
    }
}

/// Two adjacent words using the same address share one activation area,
/// including their intervening word space.
pub(super) fn resolve(runs: &mut [GlyphRun], text: &Text) {
    whole(runs, text);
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
        run.linked = run.hyperlink(text).is_some_and(crate::style::links::authored);
    }
}
