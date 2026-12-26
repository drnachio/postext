//! The hyphen of a compound, repeated at the start of the line after a
//! break at it ("vencer-" | "-se"). It is no part of the text: its piece
//! covers no unit, and its width holds the kerning with the next letter.
use super::ink::{Context, Ink, Piece};
use super::input::Input;
use crate::{Result, Typesetter};
use postext_measure::rich::tokenize::is_breaking_space_u16;

/// Whether the text has a hyphen between two letters.
pub(super) fn compound(text: &str) -> bool {
    text.match_indices('-').any(|(i, _)| {
        text[..i].chars().next_back().is_some_and(char::is_alphabetic)
            && text[i + 1..].chars().next().is_some_and(char::is_alphabetic)
    })
}

/// Whether a line that starts at this unit repeats the hyphen before it.
pub(super) fn opens(input: &Input, at: usize) -> bool {
    let units = &input.units;
    let before = |i: usize| char::decode_utf16(units[..i].iter().rev().take(2).rev().copied()).last();
    let after = char::decode_utf16(units[at.min(units.len())..].iter().take(2).copied()).next();
    at > 1
        && units[at - 1] == u16::from(b'-')
        && matches!(before(at - 1), Some(Ok(c)) if c.is_alphabetic())
        && matches!(after, Some(Ok(c)) if c.is_alphabetic())
        && !input.inside_address(at)
}

/// The hyphen that opens a line whose first word is `rest`.
pub(super) fn mark(worker: &mut Typesetter, ink: &mut Ink, ctx: &Context<'_>, rest: &Piece) -> Result<Option<Piece>> {
    let at = rest.units.start;
    if !ctx.style.repeat_hyphen || rest.space || !opens(ctx.input, at) {
        return Ok(None);
    }
    let units = &ctx.input.units;
    let next = ctx.input.spans.iter().map(|s| s.start as usize).find(|&s| s > at).unwrap_or(units.len());
    let end = (at..next).find(|&i| is_breaking_space_u16(units[i])).unwrap_or(next);
    let mut word = Piece::new(at..end, rest.slot, rest.level, false, 0.);
    word.context_script = rest.context_script;
    word.rotation = rest.rotation;
    let alone = ink.measure(worker, ctx, &word)?;
    word.lead = true;
    let whole = ink.measure(worker, ctx, &word)?;
    Ok(Some(head(rest, whole - alone)))
}

/// A hyphen of this width in the style of the piece after it. Beside small
/// capitals it keeps its full size.
pub(super) fn head(rest: &Piece, width: f64) -> Piece {
    let slot = rest.slot & !usize::from(super::capitals::SMALL);
    let mut mark = Piece::new(rest.units.start..rest.units.start, slot, rest.level, false, width);
    mark.lead = true;
    mark.rotation = rest.rotation;
    mark
}

/// The width that a break at each compound adds to the next line.
pub(super) fn leads(worker: &mut Typesetter, ink: &mut Ink, ctx: &Context<'_>) -> Result<Vec<(u32, f64)>> {
    let mut out = vec![];
    if !ctx.style.repeat_hyphen {
        return Ok(out);
    }
    for b in ctx.input.breaks.iter().filter(|b| b.bare) {
        let span = ctx.input.spans.partition_point(|s| s.start <= b.at).saturating_sub(1);
        let slot = ctx.input.spans.get(span).map_or(0, |s| usize::from(s.font_slot));
        let mut rest = Piece::new(b.at as usize..b.at as usize, slot, 0, false, 0.);
        rest.rotation = u8::from(ctx.style.writing.vertical());
        if let Some(mark) = mark(worker, ink, ctx, &rest)? {
            out.push((b.at, mark.width));
        }
    }
    Ok(out)
}
