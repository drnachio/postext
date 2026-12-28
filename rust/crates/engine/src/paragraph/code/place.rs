use super::{CodeBox, Example};
use crate::{Error, Glyph, GlyphRun, Result, Transform, paragraph::ink::Context};
use std::ops::Range;

pub(in crate::paragraph) struct Placement<'a> {
    pub gaps: &'a [(usize, f64)],
    pub interval: Range<usize>,
    pub bytes: Range<usize>,
    pub unit: usize,
    pub baseline: f64,
    pub natural_start: f64,
    pub start: f64,
    pub width: f64,
    pub runs: &'a mut Vec<GlyphRun>,
    pub glyphs: &'a mut Vec<Glyph>,
    pub letters: &'a mut Vec<(u32, f64)>,
}

impl Example {
    pub(in crate::paragraph) fn place(&self, ctx: &Context<'_>, slot: Placement<'_>) -> Result<CodeBox> {
        let Placement { gaps, interval, bytes, unit, baseline, natural_start, start, width, runs, glyphs, letters } =
            slot;
        let span = &ctx.text.spans[self.span];
        let link = crate::paragraph::links::target(ctx.text, self.span, span.range.end);
        let vertical = ctx.style.writing.vertical();
        // A whole label can borrow the same contour at every position.
        // Partial labels need new edges after the actual line break.
        let frame = if self.units == interval && self.label.frame.width == width {
            self.label.frame.clone()
        } else {
            super::border((*self.label.frame).clone(), width)
        };
        let transform = frame.placement(start, baseline, vertical);
        let start_run = runs.len();
        let a = interval.start - self.units.start;
        let b = interval.end - self.units.start;
        let first = self.label.parts.partition_point(|p| p.at < a);
        let parts = &self.label.parts[first..self.label.parts.partition_point(|p| p.at < b)];
        let Some(head) = parts.first().filter(|p| p.at == a) else {
            return Err(Error::Layout("split inside code word".into()));
        };
        let mut pen = start + frame.padding + frame.border;
        let mut gaps = gaps.iter().peekable();
        for part in parts {
            let line = &part.line;
            let advance = gaps
                .next_if(|(at, _)| *at == part.at - a)
                .map_or(part.width, |(_, width)| width + 2. * (frame.padding + frame.border));
            let correction = advance - line.advance;
            let position = unit + part.at - a;
            let byte = bytes.start + part.byte - head.byte;
            let mapping = if vertical {
                Transform([0., 1., -1., 0., baseline + line.baseline, pen])
            } else {
                Transform::translation(crate::Point::new(pen, baseline - line.baseline))
            };
            let first_glyph = glyphs.len();
            for mut g in line.glyphs.iter().copied() {
                let base = self.units.start + part.at;
                let range = base + g.cluster as usize..base + g.cluster_end as usize;
                if range.end > interval.end {
                    return Err(Error::InvalidPosition);
                }
                let source = ctx.text.original_range(ctx.input.plain(range)).ok_or(Error::InvalidPosition)?;
                g.source_start = source.start as u32;
                g.source_end = source.end as u32;
                g.cluster += position as u32;
                g.cluster_end += position as u32;
                g.pen += pen;
                g.origin = mapping.apply(g.origin);
                glyphs.push(g);
            }
            letters.extend(line.letter_edges.iter().map(|(at, x)| (position as u32 + at, x + pen)));
            for (i, item) in line.runs.iter().enumerate() {
                let mut run = item.clone();
                // Each part is one measured word, face span or fixed join.
                // Keep script-specific shaping runs and expose their common
                // measured interval only within that part and direction.
                run.continuation = i > 0 && {
                    let before = &line.runs[i - 1];
                    before.font == item.font
                        && before.level == item.level
                        && before.size == item.size
                        && before.weight == item.weight
                        && before.italic == item.italic
                        && before.space == item.space
                        && before.rotation == item.rotation
                };
                run.span = Some(self.span as u32);
                run.link_span = link;
                run.underline |= span.marks.underline;
                run.strike |= span.marks.strike;
                run.glyphs = first_glyph + item.glyphs.start..first_glyph + item.glyphs.end;
                run.text = byte + item.text.start..byte + item.text.end;
                if run.text.end > bytes.end {
                    return Err(Error::InvalidPosition);
                }
                run.rotation = (item.rotation + u8::from(vertical)) % 4;
                run.start += pen;
                run.ink = item.ink.map(|r| mapping.bounds(r));
                runs.push(run);
            }
            if correction != 0. {
                if let Some(last) = glyphs[first_glyph..].last_mut() {
                    last.advance += correction;
                }
                if !line.runs.is_empty()
                    && let Some(last) = runs.last_mut()
                {
                    last.advance += correction;
                }
            }
            pen += advance;
        }
        Ok(CodeBox { text: bytes, runs: start_run..runs.len(), frame, natural_start, start, transform })
    }
}
