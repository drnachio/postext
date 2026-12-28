//! Choose vertical alternates and turns independently of inline progression.
//! The shared solver has already stretched and joined long dash rules.
use super::{
    Context, Form, Ink, Part, Piece,
    orientation::{Mark, dash, mark},
};
use crate::utf16::Utf16 as _;
use crate::{
    Result, Typesetter,
    paragraph::{
        canvas,
        cjk::{region, upright_digits},
    },
};
use postext_measure::cjk::{
    classes::{cjk_class_of, upright_digit_runs, vertical_cell_ems},
    units::{ORIENT_SIDEWAYS, ORIENT_UPRIGHT},
};
use postext_measure::rich::tokenize::joining_script_in;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

impl Ink {
    /// The parts of a segment whose characters were measured one by one,
    /// with their widths, if a face sets them otherwise together: a
    /// ligature of two dashes, or a kana and the full stop after it. None
    /// for a segment that is as wide as its glyphs, or for one that has the
    /// width of neither. The limits are those of `cellPieces` in 1.x.
    fn cells_apart(
        &mut self,
        worker: &mut Typesetter,
        ctx: &Context<'_>,
        p: &Piece,
    ) -> Result<Option<Vec<(usize, f64)>>> {
        let units = &ctx.input.units[p.units.clone()];
        let dashes = units.len() == 2 && units[0] == units[1] && dash(units[0]);
        if units.len() < 2 || ctx.style.text.host_shaping || !dashes && units.iter().all(|&u| u < 0x2020) {
            return Ok(None);
        }
        let Ok(text) = String::from_utf16(units) else { return Ok(None) };
        if !dashes && !canvas::may_cut(&text) || joining_script_in(units) {
            return Ok(None);
        }
        let whole =
            (self.measure(worker, ctx, p)? + p.extra_tracking * text.graphemes(true).count() as f64 - p.width).abs();
        if whole <= 0.02 {
            return Ok(None);
        }
        let mut one = |range: Range<usize>, count: f64| -> Result<f64> {
            let one = Piece::new(range, p.slot, p.level, false, 0.);
            Ok(self.measure(worker, ctx, &one)? + p.extra_tracking * count)
        };
        // Characters that keep their places in one string stay together.
        let mut cells: Vec<(usize, f64)> = Vec::new();
        let (mut at, mut sum, mut open) = (p.units.start, 0., false);
        let mut add = |start: usize, text: &str| -> Result<()> {
            let from = cells.len();
            let (mut end, mut width) = (start, 0.);
            for g in text.graphemes(true) {
                let next = end + g.utf16_len();
                let w = one(end..next, 1.)?;
                cells.push((next, w));
                (end, width) = (next, width + w);
            }
            sum += width;
            let kept =
                cells.len() - from == 1 || (one(start..end, (cells.len() - from) as f64)? - width).abs() <= 0.001;
            if kept {
                cells.truncate(from);
                match cells.last_mut().filter(|_| open) {
                    Some(last) => *last = (end, last.1 + width),
                    None => cells.push((end, width)),
                }
            }
            open = kept;
            Ok(())
        };
        for word in canvas::words(&text) {
            let word = &text[word];
            add(at, word)?;
            at += word.utf16_len();
        }
        let apart = (sum - p.width).abs();
        if apart >= whole || apart > (p.width.abs() * 0.0005).max(0.02) {
            return Ok(None);
        }
        // The segment ends where it was measured.
        if let Some(last) = cells.last_mut() {
            last.1 += p.width - sum;
        }
        Ok(Some(cells))
    }

    fn orient_mark(
        &mut self,
        worker: &mut Typesetter,
        ctx: &Context<'_>,
        p: &mut Piece,
        ch: char,
        mark: Mark,
    ) -> Result<()> {
        let mut buffer = [0; 4];
        let probe = if let Mark::Bracket(look_up, _) = mark { look_up } else { ch };
        let text = probe.encode_utf8(&mut buffer);
        let font = ctx.faces.choose(worker, p.slot, text);
        let part = Part { text: 0..text.len(), unit: 0, font, script: 0 };
        let plain = self.form(worker, ctx, p, &part, text, Form::Upright)?;
        let alternate = self.form(worker, ctx, p, &part, text, Form::Vertical)?;
        if let [glyph] = alternate.as_ref()
            && glyph.id != 0
            && plain.first().is_none_or(|g| g.id != glyph.id)
            && self.form(worker, ctx, p, &part, text, Form::FullWidth)?.first().is_none_or(|g| g.id != glyph.id)
        {
            p.form = Form::Vertical;
            p.paint_as = (probe != ch).then_some(probe);
            return Ok(());
        }
        let em = ctx.faces.specs[p.slot].px;
        if let Mark::Offset(x, y) = mark {
            p.shift += em * x;
            p.ink += em * y;
            return Ok(());
        }
        let turned = if let Mark::Bracket(_, fallback) = mark { fallback } else { ch };
        let (font, shape) = if turned == probe {
            (font, plain)
        } else {
            let text = turned.encode_utf8(&mut buffer);
            let font = ctx.faces.choose(worker, p.slot, text);
            let part = Part { text: 0..text.len(), unit: 0, font, script: 0 };
            (font, self.form(worker, ctx, p, &part, text, Form::Upright)?)
        };
        let [glyph] = shape.as_ref() else { return Ok(()) };
        if glyph.id == 0 {
            return Ok(());
        }
        p.rotation = 1;
        p.form = Form::Ordinary;
        p.paint_as = (turned != ch).then_some(turned);
        let scale = ctx.scale(worker, font, p.slot);
        let width = f64::from(glyph.x_advance) * scale;
        let region = region(ctx.style);
        let cell = em * vertical_cell_ems(region, cjk_class_of(ch as u32, ctx.style.cjk["enclosedAsCjk"] != false));
        if matches!(mark, Mark::Turn { stretch: true }) && width > 0. && width < cell {
            p.scale = cell / width;
        }
        p.ink += (cell - width * p.scale) / 2.;
        let id = worker.slot(font)?.font_id;
        if matches!(mark, Mark::Turn { .. })
            && let Some([_, top, _, height]) = worker.registry.glyph_extents(id, glyph.id)
            && height != 0
        {
            p.shift += (f64::from(top) + f64::from(height) * 0.5) * scale - ctx.faces.central_em * em;
        }
        Ok(())
    }

    /// Restore the boundaries of individually oriented cells without
    /// breaking the line again. Ordinary text can stay grouped.
    pub(in crate::paragraph) fn cell_pieces(
        &mut self,
        worker: &mut Typesetter,
        ctx: &Context<'_>,
        p: &mut Piece,
        out: &mut Vec<Piece>,
    ) -> Result<bool> {
        let input = ctx.input;
        let r = p.units.clone();
        let vertical = ctx.style.writing.vertical();
        if p.space || p.combined || r.is_empty() || (!vertical && r.len() < 2) || input.example(r.start).is_some() {
            return Ok(false);
        }
        let text = &input.units[r.clone()];
        let forced = input.orientation(r.start).map(|(_, kind)| *kind);
        if vertical {
            if forced == Some(ORIENT_SIDEWAYS) {
                return Ok(false);
            }
            if p.rotation != 0 {
                // Western number runs can have an upright advance even
                // without an explicit :tcy span on the source.
                if forced.is_none()
                    && text[0] >= 0x30
                    && text[0] <= 0x39
                    && upright_digit_runs(text, upright_digits(ctx.style))
                        .next()
                        .is_some_and(|(start, len)| start == 0 && usize::from(len) == text.len())
                {
                    p.combined = true;
                    p.rotation = 0;
                }
                return Ok(false);
            }
            p.form = Form::Upright;
        }
        let piece = |range: Range<usize>, width: f64| {
            let tail = vertical && range.start > p.units.start;
            let mut cell = Piece::new(range, p.slot, p.level, false, width);
            cell.cell_tail = tail;
            cell.extra_tracking = p.extra_tracking;
            cell.cell = p.cell;
            cell.shift = p.shift;
            cell.row = p.row;
            cell.ink = p.ink;
            cell.form = p.form;
            cell
        };
        if !vertical {
            let Some(cells) = self.cells_apart(worker, ctx, p)? else { return Ok(false) };
            let mut at = r.start;
            for (end, width) in cells {
                out.push(piece(at..end, width));
                at = end;
            }
            return Ok(true);
        }
        // Never split a variation selector or a combining sequence.
        let edges = &input.clusters;
        let from = edges.partition_point(|&e| e as usize <= r.start);
        let to = edges.partition_point(|&e| e as usize <= r.end);
        let count = if edges.is_empty() { r.len() } else { to - from };
        if count == 0
            || !edges.is_empty()
                && (edges[to - 1] as usize != r.end
                    || (r.start > 0 && (from == 0 || edges[from - 1] as usize != r.start)))
        {
            return Ok(false);
        }
        let step = p.width / count as f64;
        let mut first = r.start;
        let mut first_cell = 0;
        let mut start = r.start;

        let region = region(ctx.style);
        for i in 0..count {
            let end = if edges.is_empty() { start + 1 } else { edges[from + i] as usize };
            let ch = char::decode_utf16(input.units[start..end].iter().copied()).next().and_then(|v| v.ok());
            let special = ch
                .and_then(|c| (c.len_utf16() == end - start).then_some(c))
                .and_then(|c| mark(c, region).map(|m| (c, m)));
            // A forced upright cell has its original glyph even when
            // neighbouring letters in a word would form a ligature.
            if forced == Some(ORIENT_UPRIGHT) || special.is_some() {
                if start > first {
                    out.push(piece(first..start, step * (i - first_cell) as f64));
                }
                let mut cell = piece(start..end, step);
                if forced.is_none()
                    && let Some((ch, action)) = special
                {
                    self.orient_mark(worker, ctx, &mut cell, ch, action)?;
                }
                out.push(cell);
                first = end;
                first_cell = i + 1;
            }
            start = end;
        }
        if first == r.start {
            return Ok(false);
        }
        if first < r.end {
            out.push(piece(first..r.end, step * (count - first_cell) as f64));
        }
        Ok(true)
    }
}

// The line breaker can put many adjacent upright graphemes in one
// segment. They need separate shaping when only some have alternates.
// Reunite their positioned glyphs for painting within the same segment.
pub(super) fn append_cell(runs: &mut Vec<crate::GlyphRun>, run: crate::GlyphRun, tail: bool, pen: f64) {
    if tail
        && let Some(previous) = runs.last_mut()
        && previous.glyphs.end == run.glyphs.start
        && previous.text.end == run.text.start
        && previous.font == run.font
        && previous.scale == run.scale
        && previous.rotation == run.rotation
        && previous.rotation == 0
        && previous.span == run.span
        && previous.link_span == run.link_span
        && previous.script_context == run.script_context
        && previous.color == run.color
        && previous.cell == run.cell
        && previous.level == run.level
        && !previous.rtl()
        && !previous.combined
        && !run.combined
        && previous.equation.is_none()
        && run.equation.is_none()
        && previous.chip.is_none()
        && run.chip.is_none()
    {
        previous.text.end = run.text.end;
        previous.glyphs.end = run.glyphs.end;
        previous.advance = pen - previous.start;
        if let Some(rect) = run.ink {
            previous.ink = Some(previous.ink.map_or(rect, |r| r.union(rect)));
        }
        return;
    }
    runs.push(run);
}
