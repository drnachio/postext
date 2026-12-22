//! Position unruled dash cells. The shared solver has already stretched
//! the joined strokes. A single dash can have a real vertical form or
//! need the horizontal glyph turned about the centre of its ink.
use super::{Context, Form, Ink, Part, Piece};
use crate::{Result, Typesetter};
use std::ops::Range;

fn dash(code: u16) -> bool {
    matches!(code, 0x2014 | 0x2015 | 0x2e3a | 0x2e3b | 0x2013 | 0xff0d)
}

impl Ink {
    // A ligature across two proportional cells may be wider or narrower
    // than the individually measured dashes. Use the same threshold as
    // cellPieces and only split if two cells recover the original advance.
    fn split_pair(&mut self, worker: &mut Typesetter, ctx: &Context<'_>, p: &Piece) -> Result<bool> {
        let text = &ctx.input.units[p.units.clone()];
        if text.len() != 2 || text[0] != text[1] || !dash(text[0]) || ctx.style.text.host_shaping {
            return Ok(false);
        }
        let whole = (self.measure(worker, ctx, p)? - p.width).abs();
        if whole <= 0.02 {
            return Ok(false);
        }
        let one = Piece::new(p.units.start..p.units.start + 1, p.slot, p.level, false, 0.);
        let apart = (2. * self.measure(worker, ctx, &one)? - p.width).abs();
        Ok(apart < whole && apart <= (p.width.abs() * 0.0005).max(0.02))
    }

    fn orient_dash(&mut self, worker: &mut Typesetter, ctx: &Context<'_>, p: &mut Piece, cp: u16) -> Result<()> {
        let mut buffer = [0; 4];
        let text = char::from_u32(u32::from(cp)).expect("BMP dash").encode_utf8(&mut buffer);
        let font = ctx.faces.choose(worker, p.slot, text);
        let part = Part { text: 0..text.len(), unit: 0, font, script: 0 };
        p.rotation = 1;
        let plain = self.shape(worker, ctx, p, &part, text)?;
        let alternate = self.form(worker, ctx, p, &part, text, Form::Vertical)?;
        if let [glyph] = alternate.as_ref()
            && glyph.id != 0
            && plain.first().is_none_or(|g| g.id != glyph.id)
            && self.form(worker, ctx, p, &part, text, Form::FullWidth)?.first().is_none_or(|g| g.id != glyph.id)
        {
            p.vertical_form = true;
            p.rotation = 0;
            return Ok(());
        }
        let [glyph] = plain.as_ref() else { return Ok(()) };
        let em = ctx.faces.specs[p.slot].px;
        let scale = ctx.scale(worker, font, p.slot);
        let width = f64::from(glyph.x_advance) * scale;
        if width > 0. && width < em {
            p.scale = em / width;
        }
        p.ink += (em - width * p.scale) / 2.;
        let id = worker.slot(font)?.font_id;
        if let Some([_, top, _, height]) = worker.registry.glyph_extents(id, glyph.id)
            && height != 0
        {
            p.shift += (f64::from(top) + f64::from(height) * 0.5) * scale - ctx.faces.central_em * em;
        }
        Ok(())
    }

    /// The CJK solver may merge adjacent cells of equal measure. Restore
    /// the dash boundaries for drawing without rebreaking the line.
    pub(in crate::paragraph) fn dash_cells(
        &mut self,
        worker: &mut Typesetter,
        ctx: &Context<'_>,
        p: &Piece,
        out: &mut Vec<Piece>,
    ) -> Result<bool> {
        let input = ctx.input;
        let r = p.units.clone();
        let vertical = ctx.style.writing.vertical();
        if p.space
            || p.combined
            || r.is_empty()
            || (!vertical && r.len() != 2)
            || !input.units[r.clone()].iter().any(|&u| dash(u))
            || input.example(r.start).is_some()
        {
            return Ok(false);
        }
        let piece = |range: Range<usize>, width: f64| {
            let mut cell = Piece::new(range, p.slot, p.level, false, width);
            cell.extra_tracking = p.extra_tracking;
            cell.shift = p.shift;
            cell.ink = p.ink;
            cell
        };
        if !vertical {
            if !self.split_pair(worker, ctx, p)? {
                return Ok(false);
            }
            for at in r {
                out.push(piece(at..at + 1, p.width / 2.));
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

        for i in 0..count {
            let end = if edges.is_empty() { start + 1 } else { edges[from + i] as usize };
            let ch = input.units[start];
            if end == start + 1 && dash(ch) {
                if start > first {
                    out.push(piece(first..start, step * (i - first_cell) as f64));
                }
                let mut cell = piece(start..end, step);
                self.orient_dash(worker, ctx, &mut cell, ch)?;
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
