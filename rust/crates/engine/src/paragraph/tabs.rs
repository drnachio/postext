//! Tabs are dynamic advances. Keep the same paragraph projection, bidi
//! levels, faces and line builder as other text. Never put leader text in
//! the logical string or its mapping back to Markdown.
mod field;
mod leaders;

use super::{
    Context, Ink, Kunten, Line, Widths,
    general::{self, Unit},
    ink::{LineSpec, Piece},
};
use crate::{Alignment, Inline, ParagraphStyle, Result, TabAlign, Typesetter, markup::Text};
use field::{Field, Outcome, Stops};
use std::sync::Arc;

/// Visible material in a tab gap. These glyphs have no logical text.
#[derive(Clone, Debug, PartialEq)]
pub enum TabLeaderKind {
    /// Shaped repetitions with any final whitespace removed.
    Text(Arc<str>),
    /// A solid horizontal rule.
    Rule,
}

/// Decoration inside a tab, in logical line coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct TabLeader {
    /// Repeated pattern or rule.
    pub kind: TabLeaderKind,
    /// Distance from the logical start of the line, excluding indentation.
    pub start: f64,
    /// Physical left edge within the shaped line, including bidi reordering.
    pub x: f64,
    /// Final width after shaping.
    pub width: f64,
}

/// A field placed on a composed line. All distances are in document pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct TabPlacement {
    /// UTF-16 offset in the displayed paragraph before this tab.
    pub offset: usize,
    /// Position of the stop relative to the paragraph measure, including indent.
    pub at: f64,
    /// How the next field was aligned.
    pub align: TabAlign,
    /// Logical tab start relative to this line, excluding indent.
    pub start: f64,
    /// Logical start of the following field, excluding indent.
    pub end: f64,
    /// Physical left edge within the shaped line after bidi reordering.
    pub x: f64,
    source: std::ops::Range<u32>,
    /// Final leader geometry, if there was room for one.
    pub leader: Option<TabLeader>,
}

impl TabPlacement {
    fn new(offset: usize, at: f64, align: TabAlign, start: f64, end: f64, leader: Option<TabLeader>) -> Self {
        Self { offset, at, align, start, end, leader, x: start, source: 0..0 }
    }

    /// UTF-16 interval in the owning block or local text field. Consecutive
    /// literal tabs may share a single source interval and display offset.
    pub fn source(&self) -> std::ops::Range<usize> {
        self.source.start as usize..self.source.end as usize
    }
}

impl Line {
    /// Aligned fields in reading order. A literal space or a tab after
    /// the last available stop does not create an entry.
    pub fn tabs(&self) -> &[TabPlacement] {
        self.fields.as_ref().map_or(&[], |f| &f.stops)
    }
    // The breaker can work on a suffix or on text stripped of an initial.
    // Once that projection is placed, expose offsets in the original text.
    // The source range is already block-relative, as are glyph sources.
    pub(crate) fn map_inline_offsets(&mut self, original: impl Fn(usize) -> usize) {
        if let Some(readings) = &mut self.readings {
            for reading in Arc::make_mut(readings) {
                reading.base = original(reading.base.start)..original(reading.base.end);
            }
        }
        if let Some(marks) = &mut self.kunten {
            for Kunten { marks, .. } in Arc::make_mut(marks) {
                marks.base = original(marks.base.start)..original(marks.base.end);
            }
        }
        if let Some(fields) = &mut self.fields
            && !fields.stops.is_empty()
        {
            for tab in &mut Arc::make_mut(fields).stops {
                tab.offset = original(tab.offset);
            }
        }
    }

    /// Address a line set from a cut of the text in the whole paragraph.
    pub(crate) fn rebase(&mut self, units: usize, spans: usize) -> Result<()> {
        self.plain = self.plain.start + units..self.plain.end + units;
        self.map_inline_offsets(|n| n + units);
        if let Some(readings) = self.readings.as_mut().filter(|_| spans != 0) {
            for reading in Arc::make_mut(readings) {
                reading.span = reading.span.checked_add(spans as u32).ok_or(crate::Error::InvalidPosition)?;
            }
        }
        if spans != 0 && self.runs.iter().any(|r| r.span.is_some() || r.link_span.is_some()) {
            for run in Arc::make_mut(&mut self.runs) {
                if let Some(span) = &mut run.span {
                    *span = span.checked_add(spans as u32).ok_or(crate::Error::InvalidPosition)?;
                }
                if let Some(span) = run.link_span {
                    run.link_span = span.get().checked_add(spans as u32).and_then(std::num::NonZeroU32::new);
                }
            }
        }
        Ok(())
    }

    /// Address a longer text that holds this one from `start` on. Runs that
    /// meet there can be one run of it.
    pub(crate) fn within(&mut self, part: &Text, whole: &Text, start: usize) {
        self.plain = self.plain.start + start..self.plain.end + start;
        self.map_inline_offsets(|n| n + start);
        let place = |n: u32| {
            let at = part.spans.get(n as usize)?.range.start + start;
            u32::try_from(whole.spans.partition_point(|s| s.range.end <= at)).ok()
        };
        if let Some(readings) = &mut self.readings {
            for reading in Arc::make_mut(readings) {
                reading.span = place(reading.span).unwrap_or(reading.span);
            }
        }
        if self.runs.iter().any(|r| r.span.is_some() || r.link_span.is_some()) {
            for run in Arc::make_mut(&mut self.runs) {
                run.span = run.span.and_then(place);
                run.link_span = run.link_span.and_then(|n| std::num::NonZeroU32::new(place(n.get() - 1)? + 1));
            }
        }
    }

    /// Size in document pixels used to resolve the stops and their rules.
    /// Independent of the line height and of emphasis in adjacent fields.
    pub fn tab_em(&self) -> Option<f64> {
        self.fields.as_ref().filter(|f| !f.stops.is_empty()).map(|f| f.em)
    }
}

// Code, list markers and the separator of a verse pair have their own
// contracts. Only collapse authored prose tabs. This changes neither
// the number of bytes nor the number of UTF-16 code units.
pub(super) fn project(text: &Text, style: &ParagraphStyle) -> Option<Text> {
    if !text.value.contains('\t') {
        return None;
    }
    if text.spans.iter().any(|s| matches!(s.role, Inline::Ruby(..))) {
        let mut out = text.clone();
        out.value = text.value.replace('\t', " ").into();
        return Some(out);
    }
    if !style.writing.vertical() && style.tabs.is_some() {
        return None;
    }
    let mut value = None;
    let mut byte = 0;
    for (span, part) in text.runs() {
        let directive = matches!(&span.role, Inline::Mark(name) if &**name == "tab");
        if part.contains('\t')
            && (matches!(span.role, Inline::Text | Inline::Link(_) | Inline::Tabs(_))
                || directive && style.writing.vertical())
        {
            let buffer = value.get_or_insert_with(|| text.value.to_string());
            for (at, _) in part.match_indices('\t') {
                buffer.replace_range(byte + at..byte + at + 1, " ");
            }
        }
        byte += part.len();
    }
    value.map(|s| {
        let mut out = text.clone();
        out.value = s.into();
        out
    })
}

fn is_tab(ctx: &Context<'_>, u: &Unit) -> bool {
    ctx.input.units[u.piece.units.start] == 9
}

fn blank(ctx: &Context<'_>, u: &Unit) -> bool {
    u.piece.space && !is_tab(ctx, u)
}

fn carry(ctx: &Context<'_>, tokens: &[Unit], from: usize, end: usize) -> usize {
    if let Some(at) = tokens[from..end].iter().rposition(|u| blank(ctx, u))
        && tokens[from..from + at].iter().any(|u| !u.piece.space)
    {
        from + at
    } else {
        end
    }
}

/// What each unit gains or loses by following the one before it. A word is
/// divided at its hyphens, dashes and syllables, and the kerning across
/// those places belongs to it for as long as the line does not end there.
fn seams(worker: &mut Typesetter, ink: &mut Ink, ctx: &Context<'_>, tokens: &mut [Unit]) -> Result<Vec<f64>> {
    // A dash or quotation mark stands in a cell only beside a sign that does.
    let wide =
        |u: &Unit| ctx.input.units[u.piece.units.clone()].iter().any(|&c| c >= 0x2e80 || (0x2460..0x2500).contains(&c));
    let near = tokens.iter().map(wide).collect::<Vec<_>>();
    for (token, _) in tokens.iter_mut().zip(&near).filter(|(u, near)| !u.piece.space && **near) {
        if let Some(width) = super::cjk::cells_width(worker, ink, ctx, &token.piece)? {
            token.piece.width = width;
        }
    }
    let mut seams = vec![0.; tokens.len()];
    let mut before = tokens.first().map_or(0., |u| u.piece.width);
    for i in 1..tokens.len() {
        let (one, two) = (&tokens[i - 1].piece, &tokens[i].piece);
        let own = two.width;
        if one.joins(two, ctx.input)
            && !is_tab(ctx, &tokens[i])
            && !is_tab(ctx, &tokens[i - 1])
            && !((near[i - 1] || near[i]) && super::cjk::meets_cell(ctx, two.units.start))
        {
            let mut pair = one.clone();
            pair.units.end = two.units.end;
            seams[i] = ink.measure(worker, ctx, &pair)? - before - own;
            tokens[i].piece.width += seams[i];
        }
        before = own;
    }
    Ok(seams)
}

// A dangling start stop can end a line. Non-start stops can instead
// carry one preceding word, but never cross an earlier aligned field.
pub(super) fn set(
    worker: &mut Typesetter,
    mut segmentation: general::Segmentation<'_>,
    ink: &mut Ink,
    ctx: &Context<'_>,
    widths: &Widths<'_>,
    lines: &mut Vec<Arc<Line>>,
    split_words: bool,
) -> Result<(bool, bool)> {
    if ctx.input.units.iter().all(|&u| matches!(u, 9..=13 | 32 | 0xfeff | 0x2028 | 0x2029)) {
        return Ok((false, false));
    }
    let mut tokens = general::units(worker, &mut segmentation, ink, ctx, false)?;
    // A tab and the spaces before it read as the paragraph does, whatever the
    // words at its sides do.
    let mut parts = false;
    for token in tokens.iter_mut().rev() {
        parts = is_tab(ctx, token) || parts && token.piece.space;
        if parts {
            token.piece.level = u8::from(ctx.style.rtl);
        }
    }
    let mut seams = seams(worker, ink, ctx, &mut tokens)?;
    let whole = ctx.input.divided(ctx.style);
    let mut pieces = vec![];
    let mut start = 0;
    let mut n = 0;
    let mut forced = false;
    while start < tokens.len() {
        if blank(ctx, &tokens[start]) {
            start += 1;
            continue;
        }
        // Nothing stands before the first unit of a line.
        tokens[start].piece.width -= std::mem::take(&mut seams[start]);
        let (width, indent) = widths.at(n);
        let mut stops = None;
        let mut placements = vec![];
        // The last tab of the line that is only a space.
        let mut loose = None;
        let mut z = start;
        let lead = super::repeat::mark(worker, ink, ctx, &tokens[start].piece)?;
        let mut x = lead.as_ref().map_or(0., |p| p.width);
        let mut word = false;
        let mut since = start;
        let mut last = None;
        let mut hyphen = false;
        let mut head = None;
        let mut division = None;
        'fill: while z < tokens.len() {
            if is_tab(ctx, &tokens[z]) {
                let active = stops.get_or_insert_with(|| Stops::new(ctx, width, indent));
                let field = Field::new(ctx, &tokens, z);
                let count = field.repeats(ctx);
                let before = placements.len();
                let initial_x = x;
                let empty = field.empty();
                for i in 1..=count {
                    // Consecutive literal tabs take multiple stops but
                    // retain just one character in the display string.
                    let following = if i < count { &empty } else { &field };
                    let place = match active.place(ctx, following, x, worker, ink)? {
                        Outcome::Placed(place) => {
                            active.used = place.at;
                            place
                        }
                        Outcome::Overrun(_) if !word => {
                            TabPlacement::new(field.offset, indent + x, TabAlign::Start, x, x, None)
                        }
                        Outcome::Overrun(align) => {
                            placements.truncate(before);
                            if align != TabAlign::Start {
                                z = carry(ctx, &tokens, since, z);
                            }
                            break 'fill;
                        }
                        Outcome::Space => {
                            if word {
                                loose = Some(z);
                                let space = ctx.faces.space + ctx.style.text.tracking + ctx.style.text.word_spacing;
                                x += space.max(0.5);
                            }
                            continue;
                        }
                    };
                    x = place.end;
                    placements.push(place);
                }
                tokens[z].piece.width = x - initial_x;
                if placements.len() > before {
                    z += 1;
                    since = z;
                    last = Some((z, false));
                    continue;
                }
                if !word {
                    z += 1;
                    if placements.is_empty() {
                        start = z;
                        since = z;
                    }
                    continue;
                }
                x = initial_x;
            }
            let item = &tokens[z];
            let room = width + if placements.is_empty() { 1e-8 } else { 0.01 };
            if x + item.piece.width > room {
                if z == start {
                    forced = true;
                    if split_words
                        && let Some(cut) = general::emergency(
                            worker,
                            segmentation.lang,
                            ink,
                            ctx,
                            item,
                            width - lead.as_ref().map_or(0., |p| p.width),
                            false,
                        )?
                    {
                        hyphen = true;
                        division = cut.division;
                        head = Some(cut.head);
                        tokens[z].piece = cut.rest;
                    } else {
                        z += 1;
                    }
                } else if let Some((end, mark)) = last.filter(|_| !item.piece.space) {
                    z = end;
                    hyphen = mark;
                }
                break;
            }
            word |= !item.piece.space;
            x += item.piece.width;
            z += 1;
            if let Some(mark) = item.end {
                if mark {
                    let mut trial = item.piece.clone();
                    trial.hyphen = true;
                    if x + ink.measure(worker, ctx, &trial)? - item.piece.width > room {
                        continue;
                    }
                }
                last = Some((z, mark));
            }
        }
        pieces.clear();
        if let Some(head) = head {
            pieces.push(head);
        } else {
            let mut end = z;
            while end > start && (blank(ctx, &tokens[end - 1]) || loose == Some(end - 1)) {
                end -= 1
            }
            for token in &tokens[start..end] {
                let piece = token.piece.clone();
                if ctx.input.breaks.binary_search_by_key(&(piece.units.start as u32), |b| b.at).is_ok() {
                    Piece::append(&mut pieces, piece, ctx.input);
                } else {
                    pieces.push(piece);
                }
            }
            if hyphen && let Some(p) = pieces.last_mut() {
                p.hyphen = true;
                p.width = ink.measure(worker, ctx, p)?;
            }
            // Only the cut a line uses separates measured chunks.
            if whole {
                for part in pieces.iter_mut().filter(|p| !p.cuts.is_empty()) {
                    part.cuts.clear();
                    part.width = ink.measure(worker, ctx, part)?;
                }
            }
            start = z;
        }
        if pieces.is_empty() {
            continue;
        }
        if let Some(mark) = lead {
            pieces.insert(0, mark);
        }
        ink.split_hyphen(worker, ctx, &mut pieces)?;
        let last = tokens[start..].iter().all(|u| blank(ctx, u));
        let natural = pieces.iter().map(|p| p.width).sum::<f64>();
        let aligned = !placements.is_empty();
        let mut ratio = None;
        if !last && ctx.style.align == Alignment::Justify {
            let after = placements.last().map(|v| v.offset);
            let spaces = |p: &Piece| {
                p.space
                    && ctx.input.units[p.units.start] != 9
                    && after.is_none_or(|a| ctx.input.map[p.units.start] as usize > a)
            };
            let count = pieces.iter().filter(|p| spaces(p)).count();
            if count > 0 {
                let delta = (width - natural) / count as f64;
                if aligned {
                    if width > natural + 0.01 {
                        for p in &mut pieces {
                            if spaces(p) {
                                p.width += delta
                            }
                        }
                    }
                } else if ctx.faces.space > 0. {
                    ratio = Some((ctx.faces.space + delta) / ctx.faces.space);
                }
            }
        }
        let end = pieces.last().map_or(0, |p| p.units.end);
        let next = tokens.get(start).filter(|t| !hyphen && !last && t.piece.units.start == end);
        let joint = next.and_then(|_| ctx.input.joint(end));
        let spec = LineSpec {
            pieces: &pieces,
            width,
            indent,
            natural,
            ratio,
            tracking: 0.,
            hyphenated: hyphen || joint.is_some(),
            hard: joint == Some(true),
            last,
        };
        let mut row = ink.line(worker, ctx, spec)?;
        if let Some(kind) = division {
            Arc::make_mut(&mut row).word_divided = Some(kind);
        }
        if aligned {
            let line = Arc::make_mut(&mut row);
            line.fields = Some(Arc::new(super::leader::Fields {
                stops: placements.into(),
                em: ctx.style.text.size,
                ..Default::default()
            }));
            if matches!(ctx.style.align, Alignment::Center | Alignment::Right | Alignment::End) {
                if line.rtl {
                    line.alignment = (width - line.advance).max(0.);
                } else {
                    line.alignment = 0.;
                }
                line.natural = line.advance.max(width);
            } else {
                line.natural = line.advance;
            }
        }
        lines.push(row);
        n += 1;
    }
    Ok((false, forced))
}
