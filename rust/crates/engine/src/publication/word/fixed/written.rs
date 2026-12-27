//! The runs of a line in the order of its words, with what the layout set
//! without a run of its own: the room before the number of an entry, and
//! the signs of a leader, which the text of the line does not hold.
use super::text::Content;
use crate::{GlyphRun, Line, publication::word::map::Fragment};
use std::{borrow::Cow, iter::Peekable, ops::Range, slice::Iter};

fn end(run: &GlyphRun) -> f64 {
    run.start + run.advance
}

/// Room of the line between two runs, as a blank of that width.
fn room(line: &Line, from: &GlyphRun, to: &GlyphRun) -> Option<GlyphRun> {
    // The words and the leader of an entry stand apart like the leader and
    // its number, with one blank in the text for both.
    let hole = from.text.end..if to.leader { from.text.end + 1 } else { to.text.start };
    if line.text.get(hole.clone())? != " " {
        return None;
    }
    let (start, stop) = if line.rtl { (end(to), from.start) } else { (end(from), to.start) };
    Some(GlyphRun {
        text: hole,
        start,
        advance: (stop - start).max(0.),
        space: true,
        leader: false,
        glyphs: 0..0,
        ink: None,
        ..from.clone()
    })
}

pub(super) fn runs(line: &Line) -> Vec<Cow<'_, GlyphRun>> {
    let mut sorted = line.runs.iter().collect::<Vec<_>>();
    // The signs of a leader follow the blank that they fill.
    sorted.sort_by_key(|r| (r.text.start, r.leader));
    let mut out: Vec<Cow<'_, GlyphRun>> = Vec::with_capacity(sorted.len() + 1);
    for run in sorted {
        let filled = |r: &&mut Cow<'_, GlyphRun>| run.leader && !r.leader && r.text.start == run.text.start;
        if let Some(tab) = out.last_mut().filter(filled) {
            // The blank keeps the room before the first sign.
            if !line.rtl && run.start < end(tab) {
                let advance = (run.start - tab.start).max(0.);
                tab.to_mut().advance = advance;
            }
        } else if (run.leader || !run.text.is_empty())
            && let Some(before) = out.last().filter(|r| r.leader && !run.leader || !r.text.is_empty())
            && let Some(hole) = room(line, before, run)
        {
            out.push(Cow::Owned(hole));
        }
        out.push(Cow::Borrowed(run));
    }
    out
}

/// The signs of a leader as they are painted.
pub(super) fn leader(line: &Line, run: &GlyphRun) -> String {
    let glyphs = line.run_glyphs(run).unwrap_or_default();
    let units: Vec<u16> = glyphs.iter().filter_map(|g| line.leader_units(run.font, g.id)).flatten().copied().collect();
    String::from_utf16_lossy(&units)
}

/// The signs of direction that the source has at this place, before the
/// words that follow them.
pub(super) fn directions(
    ctx: &Content<'_>,
    hidden: &mut Peekable<Iter<'_, Range<usize>>>,
    index: &mut usize,
    log: &mut Fragment,
) -> String {
    let mut out = String::new();
    let Some(text) = ctx.text else { return out };
    while hidden.peek().is_some_and(|h| text.original(*index) == Some(h.start)) {
        let unit = text.value.encode_utf16().nth(*index);
        let Some(sign) = unit.and_then(|u| char::from_u32(u.into())) else { break };
        if !matches!(sign, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            break;
        }
        hidden.next();
        out.push(sign);
        log.unit(ctx.original(*index));
        *index += 1;
    }
    log.text.push_str(&out);
    out
}
