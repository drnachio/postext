//! Lines that end where the paragraph says. Each one is set whole, however
//! wide it is, and then brought to its measure. The words after them are
//! divided as those of any other paragraph.
use super::{Result, Widths, forced};
use crate::{Alignment, ParagraphStyle, markup::given::Kept, source::byte_of};

/// Wide enough for any line.
const ONE_LINE: f64 = 1e7;

/// The measure and the style that set a line whole, with what the line needs
/// to come back to its own measure. No word of it is divided, and nothing
/// weighs its end.
pub(super) fn whole(
    style: &ParagraphStyle,
    widths: &Widths<'_>,
    hyphen: bool,
    last: bool,
) -> (Option<forced::Given>, Widths<'static>, ParagraphStyle) {
    let (width, indent) = widths.at(0);
    let line = forced::Given { width, indent, hyphen, justify: style.align == Alignment::Justify, last };
    let one =
        Widths { sizes: vec![ONE_LINE; 2], indents: vec![indent; 2], avoid: &[], looseness: 0, whole_words: false };
    let mut own = style.clone();
    own.optimal = false;
    own.hyphenate = false;
    own.stacks = None;
    own.runt.0 = 0.;
    (Some(line), one, own)
}

pub(super) fn set<'a, L>(
    text: &'a str,
    kept: &[Kept],
    looseness: i32,
    mut compose: impl FnMut(forced::Segment<'a>, &mut Vec<L>) -> Result<(bool, bool)>,
) -> Result<forced::Outcome<L>> {
    let mut result = forced::Outcome { lines: vec![], runt: false, emergency: false };
    let byte = |unit| byte_of(text, unit).ok_or(crate::Error::InvalidPosition);
    let mut from = 0;
    for line in kept {
        let raw = &text[byte(line.units.start)?..byte(line.units.end)?];
        let start = result.lines.len();
        let piece = forced::Segment {
            raw,
            offset: line.units.start,
            last: false,
            start,
            looseness: 0,
            given: Some(line.hyphen),
        };
        let status = compose(piece, &mut result.lines)?;
        result.record(status);
        from = line.next;
    }
    let raw = &text[byte(from)?..];
    if !raw.is_empty() {
        let start = result.lines.len();
        let status = compose(
            forced::Segment { raw, offset: from, last: true, start, looseness, given: None },
            &mut result.lines,
        )?;
        result.record(status);
    }
    Ok(result)
}
