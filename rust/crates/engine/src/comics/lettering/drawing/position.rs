//! Convert shaper clusters to native glyphs. Logical line positions
//! are independent of visual order, orientation and paint substitutions.
use super::{
    Error, Glyph, GlyphRun, LetterDraw, Output, Point, Result, RunDirection, ShapeOptions, ShapedGlyph, Span,
    cells::Piece,
};
use crate::utf16::Utf16 as _;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub(super) struct Buffer {
    pub options: ShapeOptions,
    raw: Vec<ShapedGlyph>,
    ends: Vec<usize>,
}

pub(super) fn original(map: &[usize], units: Range<usize>) -> Result<(u32, u32)> {
    let positions = map.get(units).ok_or(Error::InvalidPosition)?;
    let start = *positions.iter().min().ok_or(Error::InvalidPosition)?;
    let end = positions.iter().max().and_then(|i| i.checked_add(1)).ok_or(Error::InvalidPosition)?;
    Ok((
        u32::try_from(start).map_err(|_| Error::InvalidPosition)?,
        u32::try_from(end).map_err(|_| Error::InvalidPosition)?,
    ))
}

impl Buffer {
    pub(super) fn emit(
        &mut self,
        out: &mut Output<'_, impl FnMut(&LetterDraw, &[ShapedGlyph])>,
        s: Span<'_>,
        p: &Piece,
    ) -> Result<()> {
        let face = s.run.face;
        let rtl = s.run.level & 1 != 0;
        self.options.direction = if rtl { RunDirection::RightToLeft } else { RunDirection::LeftToRight };
        let text = &s.text()[p.bytes.clone()];
        let painted = p.substitute.as_deref().unwrap_or(text);
        out.fonts.shape_graphemes_into(face.id, painted, &self.options, &mut self.raw)?;
        let upem = out.fonts.slot(face.id)?.upem as u16;
        let k = face.size / f64::from(upem);
        let transform = p.transform;
        let [a, b, c, d, _, _] = transform.0;
        let (rotation, scale) = if b == 0. { (0, Point::new(a, d)) } else { (1, Point::new(b, -c)) };
        if !transform.0.into_iter().all(f64::is_finite)
            || scale.x <= 0.
            || scale.y <= 0.
            || !k.is_finite()
            || k <= 0.
            || !p.tracking.is_finite()
        {
            return Err(Error::Layout("invalid lettering transform".into()));
        }
        let len = text.utf16_len();
        let units = s.units(p.offset..p.offset + len)?;
        self.ends.clear();
        if p.tracking != 0. {
            let mut end = 0;
            for g in text.graphemes(true) {
                end += g.utf16_len();
                self.ends.push(end)
            }
        }
        let first = out.result.glyphs.len();
        let mut pen = 0.;
        let mut i = 0;
        while i < self.raw.len() {
            let cluster = self.raw[i].cluster;
            let mut j = i + 1;
            while j < self.raw.len() && self.raw[j].cluster == cluster {
                j += 1
            }
            let start = cluster as usize;
            let limit = if rtl {
                if i == 0 { len } else { self.raw[i - 1].cluster as usize }
            } else {
                self.raw.get(j).map_or(len, |g| g.cluster as usize)
            };
            if start >= limit || limit > len {
                return Err(Error::InvalidPosition);
            }
            let (source_start, source_end) = match s.block.anchor {
                Some(anchor) => anchor,
                None => original(out.source, s.units(p.offset + start..p.offset + limit)?)?,
            };
            let tracking = if p.tracking != 0. {
                let n = self.ends.partition_point(|&e| e <= limit) - self.ends.partition_point(|&e| e <= start);
                p.tracking * n as f64
            } else {
                0.
            };
            for (n, g) in self.raw[i..j].iter().enumerate() {
                let delta = f64::from(g.x_advance) * k + if i + n + 1 == j { tracking } else { 0. };
                let origin = transform.apply(Point::new(pen + f64::from(g.x_offset) * k, -f64::from(g.y_offset) * k));
                if !(origin.x.is_finite()
                    && origin.y.is_finite()
                    && (pen * scale.x).is_finite()
                    && (delta * scale.x).is_finite())
                {
                    return Err(Error::Layout("invalid lettering position".into()));
                }
                out.result.glyphs.push(Glyph {
                    id: g.id,
                    cluster: (s.base + p.offset + start) as u32,
                    cluster_end: (s.base + p.offset + limit) as u32,
                    source_start,
                    source_end,
                    origin,
                    pen: pen * scale.x,
                    advance: delta * scale.x,
                });
                pen += delta;
            }
            i = j;
        }
        let mut run = GlyphRun {
            chip: None,
            equation: None,
            glyphs: first..out.result.glyphs.len(),
            text: s.run.bytes.start + p.bytes.start..s.run.bytes.start + p.bytes.end,
            font: face.id,
            asked: face.id,
            weight: face.weight,
            italic: face.italic,
            script_size: s.run.shift != 0.,
            small_caps: false,
            figures: 0,
            size: face.size,
            color: s.block.color,
            level: s.run.level,
            script_context: None,
            rotation,
            scale,
            combined: p.combined,
            space: !text.is_empty() && text.chars().all(char::is_whitespace),
            underline: false,
            strike: false,
            overline: false,
            decor: None,
            span: None,
            leader: false,
            cell: Default::default(),
            continuation: false,
            link_span: None,
            linked: false,
            ink: None,
            start: 0.,
            advance: pen * scale.x,
        };
        run.measure_ink(out.fonts, &out.result.glyphs, upem)?;
        let draw = LetterDraw {
            reading: s.block.reading.map(|v| v.0),
            line: s.line_index,
            part: s.index,
            run,
            units,
            transform,
            tracking: p.tracking,
            upem,
            logical: s.line.text.clone(),
            substitute: p.substitute.as_deref().map(Into::into),
        };
        (out.observe)(&draw, &self.raw);
        out.result.commands.push(draw);
        Ok(())
    }
}
