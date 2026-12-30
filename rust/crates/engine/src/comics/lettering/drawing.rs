//! Backend-independent drawing of a selected lettering placement.
//! Projection to an exchange format is unnecessary. The same positioned
//! glyphs can be inspected, hit tested or sent to a display-list visitor.
mod cells;
mod position;

use super::{LetterBlock, LetterFace, LetterLine, LetterRun, LetterText, SetText};
use crate::{
    CancellationToken, Color, Error, FontLibrary, Glyph, GlyphRun, Letters, Point, Rect, Result, RunDirection,
    ShapeOptions, ShapedGlyph, Transform, Typesetter,
};
use std::{ops::Range, sync::Arc};

/// One draw in visual order. Locations are relative to the same parent
/// as the fitted block, including any translation applied before painting.
#[derive(Clone, Debug, PartialEq)]
pub struct LetterDraw {
    /// Index into the readings of the fitted item. None for the main text.
    pub reading: Option<usize>,
    /// Line number in that block.
    pub line: usize,
    /// Logical run index within the line.
    pub part: usize,
    /// Native glyph run. Its byte range refers to the logical displayed line.
    pub run: GlyphRun,
    /// UTF-16 range of the prepared text, or the base of a reading.
    pub units: Range<usize>,
    /// Map from baseline pixels to the coordinate space of the fitted block.
    /// The positioned glyphs already include this transformation.
    pub transform: Transform,
    /// Applied per-grapheme tracking before the transformation.
    pub tracking: f64,
    /// Units per em for the resolved face.
    pub upem: u16,
    logical: Arc<str>,
    substitute: Option<Arc<str>>,
}
impl LetterDraw {
    /// Complete logical line that owns the glyph cluster offsets.
    pub fn line_text(&self) -> &str {
        &self.logical
    }
    /// Logical characters to retain when copying or extracting text.
    pub fn text(&self) -> &str {
        &self.logical[self.run.text.clone()]
    }
    /// Characters passed to the shaper, including vertical replacements.
    pub fn paint_text(&self) -> &str {
        self.substitute.as_deref().unwrap_or_else(|| self.text())
    }
}

/// Immutable glyphs from the main block followed by its readings.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct LetterPaint {
    commands: Vec<LetterDraw>,
    glyphs: Vec<Glyph>,
}
impl LetterPaint {
    // Cached panel sources are relative to the first marked item.
    // The VDT owns fence-relative source positions for all its panels.
    pub(crate) fn offset_source(&mut self, base: usize) -> Result<()> {
        let base = u32::try_from(base).map_err(|_| Error::InvalidPosition)?;
        for g in &mut self.glyphs {
            g.source_start = g.source_start.checked_add(base).ok_or(Error::InvalidPosition)?;
            g.source_end = g.source_end.checked_add(base).ok_or(Error::InvalidPosition)?;
        }
        Ok(())
    }
    /// Ordered draws. Index [Self::glyphs] with each draw's run interval.
    pub fn commands(&self) -> &[LetterDraw] {
        &self.commands
    }
    /// Positioned glyphs with UTF-16 ranges relative to the original script.
    pub fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
    /// Missing glyphs in paint order, with the run and original source interval.
    pub fn missing(&self) -> impl Iterator<Item = (&LetterDraw, &Glyph)> {
        self.commands
            .iter()
            .flat_map(|d| self.glyphs[d.run.glyphs.clone()].iter().filter(|g| g.id == 0).map(move |g| (d, g)))
    }
    /// Union of actual face extents, independent of the metric fitting boxes.
    pub fn ink_bounds(&self) -> Option<Rect> {
        self.commands.iter().filter_map(|d| d.run.ink).reduce(|a, b| a.union(b))
    }
    /// Borrow the existing display-list primitive for one draw. Use the same
    /// font library that produced the fitted lines, or a clone of that library.
    pub fn letters<'a>(&'a self, fonts: &'a FontLibrary, index: usize) -> Option<Letters<'a>> {
        let d = self.commands.get(index)?;
        let run = &d.run;
        Some(Letters {
            origin: Point::ZERO,
            run,
            face: fonts.get(run.font)?,
            glyphs: &self.glyphs[run.glyphs.clone()],
            text: d.text(),
            color: run.color,
            ink: Default::default(),
        })
    }
}

/// Scratch storage for setting the final glyphs. Reuse across items and
/// placement changes. The returned [LetterPaint] owns its results.
#[derive(Default)]
pub struct LetterPainter {
    prepared: Vec<u16>,
    hidden: Vec<usize>,
    seen: Vec<bool>,
    visible: Vec<u32>,
    plan: cells::Plan,
    shaping: position::Buffer,
}

/// One output operation. A cancelled operation never publishes a partial result.
struct Output<'a, F> {
    fonts: &'a mut Typesetter,
    source: &'a [usize],
    result: LetterPaint,
    cancel: Option<&'a CancellationToken>,
    observe: F,
}

#[derive(Clone, Copy)]
struct Block<'a> {
    value: &'a LetterBlock,
    reading: Option<(usize, &'a Range<usize>)>,
    color: Color,
    anchor: Option<(u32, u32)>,
}

#[derive(Clone, Copy)]
struct Span<'a> {
    block: Block<'a>,
    line: &'a LetterLine,
    line_index: usize,
    run: &'a LetterRun,
    index: usize,
    /// Map each visible UTF-16 unit back to the prepared text. A
    /// reading is anchored to the entire base instead.
    map: &'a [u32],
    base: usize,
    origin: Point,
    transform: Transform,
}
impl Span<'_> {
    fn text(&self) -> &str {
        &self.line.text[self.run.bytes.clone()]
    }
    fn units(&self, range: Range<usize>) -> Result<Range<usize>> {
        if let Some((_, base)) = self.block.reading {
            return Ok(base.clone());
        }
        if range.is_empty() {
            return Ok(self.run.units.clone());
        }
        let Some([a, ..]) = self.map.get(range.clone()) else { return Err(Error::InvalidPosition) };
        Ok(*a as usize..self.map[range.end - 1] as usize + 1)
    }
}

impl LetterPainter {
    /// Draw a selected placement. Supply the prepared attributed text
    /// used for line selection. An inconsistent source map is an error.
    pub fn paint(&mut self, fonts: &mut Typesetter, text: &LetterText, set: &SetText) -> Result<LetterPaint> {
        self.paint_with(fonts, text, set, None, |_, _| {})
    }

    /// Like [Self::paint], with optional cancellation and a visitor for the
    /// original OpenType results in font units. The visitor borrows scratch
    /// data, runs synchronously and may see a prefix if a later draw fails.
    pub fn paint_with(
        &mut self,
        fonts: &mut Typesetter,
        text: &LetterText,
        set: &SetText,
        cancel: Option<&CancellationToken>,
        observe: impl FnMut(&LetterDraw, &[ShapedGlyph]),
    ) -> Result<LetterPaint> {
        if let Some(t) = cancel {
            t.check()?
        }
        if text.sources().len() > 32768 {
            return Err(Error::Limit("lettering length"));
        }
        self.prepared.clear();
        self.prepared.extend(text.text().encode_utf16());
        self.hidden.clear();
        self.hidden
            .extend(self.prepared.iter().enumerate().filter_map(|(i, &u)| matches!(u, 0x2066..=0x2069).then_some(i)));
        let mut out = Output { fonts, source: text.sources(), result: LetterPaint::default(), cancel, observe };
        out.result.glyphs.reserve(text.sources().len());
        out.result.commands.reserve(set.block.lines.len() + set.readings.len());
        self.block(&mut out, &set.block, None)?;
        for (i, r) in set.readings.iter().enumerate() {
            self.block(&mut out, &r.block, Some((i, &r.units)))?;
        }
        if let Some(t) = cancel {
            t.check()?
        }
        Ok(out.result)
    }

    fn block(
        &mut self,
        out: &mut Output<'_, impl FnMut(&LetterDraw, &[ShapedGlyph])>,
        value: &LetterBlock,
        reading: Option<(usize, &Range<usize>)>,
    ) -> Result<()> {
        let color =
            Color::from_hex(&value.color).ok_or_else(|| Error::Configuration("unresolved lettering color".into()))?;
        // A grouped reading can span many characters and contain many glyphs.
        // Resolve its complete authored interval only once.
        let anchor = reading.map(|(_, base)| position::original(out.source, base.clone())).transpose()?;
        let block = Block { value, reading, color, anchor };
        let turned = value.vertical.is_some();
        let axes = if turned {
            Transform([0., 1., -1., 0., value.bounds.right(), value.bounds.y])
        } else {
            Transform::IDENTITY
        };
        self.shaping.options.language.clear();
        if let Some(lang) = value.language.as_deref() {
            self.shaping.options.language.push_str(lang)
        }
        for (line_index, line) in value.lines.iter().enumerate() {
            if let Some(t) = out.cancel {
                t.check()?
            }
            if line.units.end > 32768 || line.units.start > line.units.end {
                return Err(Error::InvalidPosition);
            }
            if !line.order.is_empty() {
                if line.order.len() != line.runs.len() {
                    return Err(Error::InvalidPosition);
                }
                self.seen.clear();
                self.seen.resize(line.runs.len(), false);
                for &index in &line.order {
                    let bit = self.seen.get_mut(index).ok_or(Error::InvalidPosition)?;
                    if std::mem::replace(bit, true) {
                        return Err(Error::InvalidPosition);
                    }
                }
            }
            let mut x = if turned { line.offset } else { value.bounds.x + line.offset };
            for visual in 0..line.runs.len() {
                let index = line.order.get(visual).copied().unwrap_or(visual);
                let run = line.runs.get(index).ok_or(Error::InvalidPosition)?;
                if run.units.end > line.units.end || run.units.start > run.units.end {
                    return Err(Error::InvalidPosition);
                }
                let text = line.text.get(run.bytes.clone()).ok_or(Error::InvalidPosition)?;
                let mut base = run.units.start.checked_sub(line.units.start).ok_or(Error::InvalidPosition)?;
                if reading.is_none() {
                    base -= self.hidden.partition_point(|&i| i < run.units.start)
                        - self.hidden.partition_point(|&i| i < line.units.start)
                }
                self.visible.clear();
                if reading.is_none() {
                    let actual = self.prepared.get(run.units.clone()).ok_or(Error::InvalidPosition)?;
                    let mut expected = text.encode_utf16();
                    for (n, &u) in actual.iter().enumerate() {
                        if matches!(u, 0x2066..=0x2069) {
                            continue;
                        }
                        if expected.next() != Some(u) {
                            return Err(Error::InvalidPosition);
                        }
                        self.visible.push((run.units.start + n) as u32);
                    }
                    if expected.next().is_some() {
                        return Err(Error::InvalidPosition);
                    }
                }
                let origin = Point::new(x + run.inset.unwrap_or(0.), line.baseline + run.shift);
                let (origin, transform) = match run.scale {
                    Some(scale) => {
                        (Point::ZERO, Transform::scale(scale, 1.).then(Transform::translation(origin)).then(axes))
                    }
                    None => (origin, axes),
                };
                let span = Span { block, line, line_index, run, index, map: &self.visible, base, origin, transform };
                self.plan.parts(out.fonts, span)?;
                for piece in &self.plan.pieces {
                    if let Some(t) = out.cancel {
                        t.check()?
                    }
                    self.shaping.emit(out, span, piece)?;
                }
                x += run.width;
            }
        }
        Ok(())
    }
}
