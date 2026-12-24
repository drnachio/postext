//! A word shaped once can carry a highlight, an underline or a strike on
//! some of its letters. Divide its positioned glyphs where the paint starts
//! and ends, without moving any of them.
use super::{Context, Part};
use crate::{
    Glyph, GlyphRun,
    markup::Text,
    paragraph::{decor::Seat, links::repainted},
};

/// Whether the text from span `first` up to `end` changes its paint.
pub(super) fn crosses(text: &Text, first: usize, end: usize) -> bool {
    text.spans.get(first..).is_some_and(|spans| {
        spans.windows(2).take_while(|pair| pair[1].range.start < end).any(|pair| repainted(&pair[0], &pair[1]))
    })
}

/// Advance of the glyphs from `end` on, which the text does not have.
pub(super) fn hyphen(glyphs: &[Glyph], end: usize) -> f64 {
    glyphs.iter().filter(|g| g.cluster as usize >= end).map(|g| g.advance).sum()
}

/// The part of a line that one run covers.
pub(super) struct Word<'a> {
    /// First code unit in the paragraph.
    pub units: usize,
    /// Code units of the text, without the hyphen that divides it.
    pub length: usize,
    /// First code unit in the line.
    pub unit: usize,
    pub part: &'a Part,
    pub text: &'a str,
    pub slot: usize,
    pub shift: f64,
    pub trail: f64,
    /// Ink of the letters without a highlight.
    pub color: crate::Color,
}

impl Word<'_> {
    /// Runs in visual order. A ligature keeps the paint of its first letter.
    pub fn split(
        &self,
        fonts: &crate::FontLibrary,
        ctx: &Context<'_>,
        run: GlyphRun,
        glyphs: &[Glyph],
    ) -> Vec<GlyphRun> {
        let spans = &ctx.text.spans;
        let span = |g: &Glyph| {
            let at = ctx.input.map[self.units + (g.cluster as usize - self.unit).min(self.length.saturating_sub(1))]
                as usize;
            spans.partition_point(|s| s.range.end <= at)
        };
        let byte = |cluster: u32| {
            let local = (cluster as usize).saturating_sub(self.unit + self.part.unit);
            let mut units = 0;
            let found = self.text.char_indices().find(|(_, c)| {
                let here = units;
                units += c.len_utf16();
                here >= local
            });
            found.map_or(self.text.len(), |(at, _)| at)
        };
        let end = run.start + run.advance;
        let mut out: Vec<GlyphRun> = vec![];
        let mut from = run.glyphs.start;
        while from < run.glyphs.end {
            let index = span(&glyphs[from]);
            let to = (from + 1..run.glyphs.end).find(|&k| span(&glyphs[k]) != index).unwrap_or(run.glyphs.end);
            let own = &glyphs[from..to];
            let first = own.iter().map(|g| g.cluster).min().unwrap_or_default();
            let last = own.iter().map(|g| g.cluster_end).max().unwrap_or_default();
            let mark = spans.get(index);
            let start = if from == run.glyphs.start { run.start } else { own[0].pen };
            if let Some(previous) = out.last_mut() {
                previous.advance = start - previous.start;
            }
            let at = |cluster: u32| self.units + (cluster as usize - self.unit).min(self.length);
            let upto = ctx.input.plain(self.units..at(last)).end;
            let underline = mark.is_some_and(|s| s.marks.underline);
            let strike = ctx.style.strike || mark.is_some_and(|s| s.marks.strike);
            let seat = Seat {
                plain: ctx.input.plain(at(first)..at(last)),
                font: ctx.faces.stack(self.slot)[0],
                span: mark.map(|_| index),
                shift: self.shift,
                trail: self.trail,
                hyphen: hyphen(own, self.unit + self.length),
                ruled: underline || strike,
            };
            out.push(GlyphRun {
                glyphs: from..to,
                text: run.text.start + byte(first)..run.text.start + byte(last),
                underline,
                strike,
                color: ctx.input.look(index).and_then(|d| d.color()).unwrap_or(self.color),
                decor: seat.decor(fonts, ctx),
                span: mark.map(|_| index as u32),
                link_span: crate::paragraph::links::target(ctx.text, index, upto),
                continuation: run.continuation || !out.is_empty() && run.level.is_multiple_of(2) && !run.combined,
                start,
                advance: end - start,
                ..run.clone()
            });
            from = to;
        }
        out
    }
}
