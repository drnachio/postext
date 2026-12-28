//! A forced break consumes one source unit. It neither ends a paragraph
//! nor resets the running line index used by measures and insets.
use super::ink::{Context, Ink, LineSpec, Piece};
use super::{Cell, Line, Result};
use crate::utf16::Utf16 as _;
use postext_linebreak::adjust_line;
use postext_measure::rich::tokenize::joining_script_in;
use unicode_segmentation::UnicodeSegmentation;

pub(super) const BREAKS: [char; 3] = ['\n', '\u{2028}', '\u{2029}'];

#[derive(Clone, Copy)]
pub(super) struct Segment<'a> {
    pub raw: &'a str,
    pub offset: usize,
    pub last: bool,
    pub start: usize,
    pub looseness: i32,
    /// The line that the paragraph gives, for a segment that is one.
    pub given: Option<bool>,
}

pub(super) struct Outcome<L> {
    pub lines: Vec<L>,
    pub runt: bool,
    pub emergency: bool,
}
impl<L> Outcome<L> {
    pub fn record(&mut self, (runt, emergency): (bool, bool)) {
        self.runt = runt;
        self.emergency |= emergency;
    }
}

/// The line before a forced break, set to the measure of its place as
/// any other line of a justified paragraph.
#[derive(Clone, Copy, Default)]
pub(super) struct Close {
    /// The line has no word space, or too few for its measure.
    pub short: bool,
    /// The line ends where the paragraph says.
    pub given: Option<Given>,
}

#[derive(Clone, Copy)]
pub(super) struct Given {
    pub width: f64,
    /// A bracket that opens the line does not move it, as it does the first
    /// line of a paragraph.
    pub indent: f64,
    pub hyphen: bool,
    pub justify: bool,
    pub last: bool,
}

impl Close {
    pub fn apply(&mut self, ctx: &Context<'_>, spec: &mut LineSpec<'_>) -> Option<Vec<Piece>> {
        let style = ctx.style;
        if self.given.is_some_and(|line| !line.justify || line.last) {
            return None;
        }
        let spaces = spec.pieces.iter().filter(|p| p.space).count() as f64;
        // The room between an ideograph and a Latin word is no word space.
        let own = spec.pieces.iter().filter(|p| p.space && !p.cell.has(Cell::GAP)).count() as f64;
        self.short = own == 0.;
        if self.short {
            return None;
        }
        let space = ctx.faces.space;
        let ratio = |pieces: &[Piece]| {
            let words: f64 = pieces.iter().filter(|p| !p.space).map(|p| p.width).sum();
            (spec.width - words) / spaces / space
        };
        let natural = ratio(spec.pieces);
        self.short = Line::loose_ratio(style.align, false, Some(natural)).is_some();
        spec.last = false;
        spec.ratio = Some(natural);
        if style.justify_tracking <= 0. || !ctx.input.labels().is_empty() {
            return None;
        }
        let count = |p: &Piece| {
            let text = String::from_utf16_lossy(&ctx.input.units[p.units.clone()]);
            let joins =
                p.space || ctx.input.fixed(p.units.start) || joining_script_in(&ctx.input.units[p.units.clone()]);
            // 1.x counts the hyphen of a given line as one more letter.
            let mark = if p.hyphen { 1. } else { 0. };
            if joins { 0. } else { text.graphemes(true).count() as f64 + mark }
        };
        let chars = spec.pieces.iter().map(count).sum();
        let room = spec.width - spec.pieces.iter().map(|p| p.width).sum::<f64>();
        let give = |share: f64| own * space * share.max(0.);
        let stretch = give(style.max_space - 1.);
        let tracking =
            adjust_line(room, stretch, give(1. - style.min_space), chars, style.justify_tracking, true).tracking;
        if tracking == 0. {
            return None;
        }
        let mut pieces = spec.pieces.to_vec();
        for p in &mut pieces {
            p.width += tracking * count(p);
        }
        let tracked = ratio(&pieces);
        spec.ratio = Some(tracked);
        if Line::loose_ratio(style.align, false, spec.ratio).is_some() {
            return None;
        }
        spec.tracking += tracking;
        spec.natural = pieces.iter().map(|p| p.width).sum();
        Some(pieces)
    }
}

/// Set the lines of a piece whose end is justified. A piece that ends
/// on a line too short for the measure is set one line shorter when the
/// breaker can. `compose` also tells whether its end was too short.
pub(super) fn close<'a, L>(
    piece: Segment<'a>,
    lines: &mut Vec<L>,
    mut compose: impl FnMut(Segment<'a>, &mut Vec<L>) -> Result<((bool, bool), bool)>,
) -> Result<(bool, bool)> {
    let start = lines.len();
    let (status, short) = compose(piece, lines)?;
    if !short || lines.len() < start + 2 {
        return Ok(status);
    }
    let mut tighter = vec![];
    let (other, _) = compose(Segment { looseness: piece.looseness - 1, ..piece }, &mut tighter)?;
    if tighter.is_empty() || tighter.len() >= lines.len() - start {
        return Ok(status);
    }
    lines.truncate(start);
    lines.append(&mut tighter);
    Ok(other)
}

pub(super) fn set<'a, L>(
    text: &'a str,
    wanted: i32,
    mut compose: impl FnMut(Segment<'a>, &mut Vec<L>) -> Result<(bool, bool)>,
) -> Result<Outcome<L>> {
    let mut result = Outcome { lines: Vec::new(), runt: false, emergency: false };
    let mut offset = 0;
    let mut trials = vec![];
    let mut parts = text.split(BREAKS).peekable();
    while let Some(raw) = parts.next() {
        let start = result.lines.len();
        let last = parts.peek().is_none();
        let separate = wanted != 0 && (!last || offset != 0);
        let piece = Segment { raw, offset, last, start, looseness: if separate { 0 } else { wanted }, given: None };
        let status = compose(piece, &mut result.lines)?;
        if separate {
            trials.push((piece, result.lines.len() - start, result.emergency));
        }
        result.record(status);
        if !last {
            offset += raw.utf16_len() + 1;
        }
    }
    if trials.is_empty() {
        return Ok(result);
    }

    // Try the last segment first. Earlier pieces take up only what
    // remains of the requested difference in the total line count.
    let mut remaining = wanted;
    let mut scratch = vec![];
    for (piece, len, earlier_emergency) in trials.iter_mut().rev() {
        if *len == 0 {
            continue;
        }
        scratch.clear();
        let status = compose(Segment { looseness: remaining, ..*piece }, &mut scratch)?;
        let delta = scratch.len() as i64 - *len as i64;
        if delta.signum() == i64::from(remaining.signum()) {
            piece.looseness = remaining;
            remaining = (i64::from(remaining) - delta) as i32;
            if remaining == 0 {
                if piece.last {
                    // The common case. The tail has already been measured at
                    // the right position and no following inset can move.
                    result.lines.truncate(piece.start);
                    result.lines.append(&mut scratch);
                    result.emergency = *earlier_emergency;
                    result.record(status);
                    return Ok(result);
                }
                break;
            }
        }
    }
    if remaining == wanted {
        return Ok(result);
    }
    // A changed line count can alter the insets used by every later
    // segment. Rebuild them at their actual first line and source.
    let mut changed = trials.into_iter().skip_while(|(piece, ..)| piece.looseness == 0).peekable();
    if let Some((piece, _, earlier_emergency)) = changed.peek() {
        result.lines.truncate(piece.start);
        result.emergency = *earlier_emergency;
    }
    for (mut piece, ..) in changed {
        piece.start = result.lines.len();
        let status = compose(piece, &mut result.lines)?;
        result.record(status);
    }
    Ok(result)
}

/// In ragged text a word whose first syllable does not fit is divided again
/// as a whole from the start of the line. A very long one keeps the
/// syllables it has. The syllables are returned for the rest of the word.
pub(super) fn rejoin(
    worker: &mut super::Typesetter,
    ink: &mut Ink,
    ctx: &Context<'_>,
    tokens: &mut Vec<super::general::Unit>,
    start: usize,
) -> Result<Vec<super::general::Unit>> {
    const LONGEST: usize = 256;
    let from = tokens[start].piece.units.start;
    let mut last = start;
    while tokens[last].end == Some(true)
        && !ctx.input.authored_break(tokens[last].piece.units.end)
        && let Some(next) = tokens.get(last + 1)
        && !next.piece.space
        && !next.number
        && tokens[last].piece.joins(&next.piece, ctx.input)
    {
        if next.piece.units.end - from > LONGEST {
            return Ok(Vec::new());
        }
        last += 1;
    }
    let mut parts = Vec::new();
    if last > start {
        let end = &tokens[last];
        let (to, after) = (end.piece.units.end, end.end);
        parts.extend_from_slice(&tokens[start..=last]);
        let word = &mut tokens[start];
        word.piece.units.end = to;
        word.piece.cuts.clear();
        word.end = after;
        word.piece.width = ink.measure(worker, ctx, &word.piece)?;
        tokens.drain(start + 1..=last);
    }
    Ok(parts)
}

/// The rest of a word cut by `rejoin` has its syllables again.
pub(super) fn reopen(
    worker: &mut super::Typesetter,
    ink: &mut Ink,
    ctx: &Context<'_>,
    tokens: &mut Vec<super::general::Unit>,
    start: usize,
    mut parts: Vec<super::general::Unit>,
) -> Result<()> {
    let from = tokens[start].piece.units.start;
    parts.retain(|part| part.piece.units.end > from);
    if parts.len() < 2 {
        return Ok(());
    }
    if parts[0].piece.units.start < from {
        let mut first = tokens[start].piece.clone();
        first.units.end = parts[0].piece.units.end;
        first.width = ink.measure(worker, ctx, &first)?;
        parts[0].piece = first;
    }
    tokens.splice(start..=start, parts);
    Ok(())
}
