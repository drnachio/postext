//! Ruby placement uses the uncompressed prefix advance. Reordered
//! labels take the base's offset inside its visual run.
use super::{LetterBlock, LetterLine, LetterMeasure, LetterText, LetterWorker, RubyBlock};
use crate::{CancellationToken, Point, Rect, Result};
use std::ops::Range;

impl LetterMeasure<'_> {
    fn extent(&mut self, line: &LetterLine, base: &Range<usize>) -> Result<Option<(f64, f64)>> {
        if !line.order.is_empty() || line.runs.iter().any(|r| r.level & 1 != 0) {
            let Some(run) = line.runs.iter().find(|r| r.units.start <= base.start && base.end <= r.units.end) else {
                return Ok(None);
            };
            if run.level & 1 != 0 {
                return Ok(None);
            }
            let from = run.offset + self.flow(run.units.start..base.start)?;
            return Ok(Some((from, from + self.flow(base.clone())?)));
        }
        let from = self.flow(line.units.start..base.start)?;
        let to = self.flow(line.units.start..base.end)?;
        Ok(Some((from, to)))
    }

    pub(super) fn rubies(
        &mut self,
        block: &LetterBlock,
        ink: &[Rect],
        cancel: Option<&CancellationToken>,
    ) -> Result<Vec<RubyBlock>> {
        let mut out = Vec::new();
        if !self.has_ruby {
            return Ok(out);
        }
        let mut buffer = LetterWorker::default();
        let em = self.options.style.size;
        let size = em * 0.5;
        let mut style = self.options.style.clone();
        style.size = size;
        style.italic = Some(false);
        style.letter_spacing = 0.;
        style.line_height = 1.;
        style.align_start = false;
        let cfg = super::LetterOptions { style: &style, mirrored: false, ..self.options };
        for (line, b) in block.lines.iter().filter(|l| !l.text.is_empty()).zip(ink) {
            let mut k = line.units.start;
            while k < line.units.end {
                if let Some(t) = cancel {
                    t.check()?
                }
                let c = self.slice(&(k..line.units.end))?.chars().next().unwrap();
                let mut e = k + c.len_utf16();
                let Some(r) = self.input.marks(k).and_then(|m| m.ruby.as_ref()) else {
                    k = e;
                    continue;
                };
                if r.group {
                    while e < line.units.end
                        && self.input.marks(e).and_then(|m| m.ruby.as_ref()).is_some_and(|next| next.id == r.id)
                    {
                        e += 1;
                    }
                }
                let base = k..e;
                k = e;
                let Some((from, to)) = self.extent(line, &base)? else { continue };
                let reading = LetterText::plain(&r.text);
                let mut m = buffer.measure(self.worker, &reading, cfg)?;
                m.rtl = false;
                let mut rb = m.block(std::iter::once(0..reading.sources().len()), cancel)?;
                let origin = if cfg.vertical {
                    Point::new(
                        b.right() + 0.04 * em - rb.bounds.x,
                        b.y + (from + to) / 2. - (rb.bounds.y + rb.bounds.height / 2.),
                    )
                } else {
                    Point::new(
                        block.bounds.x + line.offset + (from + to) / 2. - (rb.bounds.x + rb.bounds.width / 2.),
                        b.y - 0.06 * em - rb.bounds.bottom() + 0.12 * size,
                    )
                };
                rb.translate(origin);
                out.push(RubyBlock { id: r.id, units: base, block: rb });
            }
        }
        Ok(out)
    }
}
