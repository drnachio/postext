//! Build the selected rows. Widths are recomputed here because line
//! isolation, punctuation, and final painting rules can differ from
//! the provisional measures used by the search.
use super::{Baseline, Format, LetterLine, LetterMeasure, LetterRun, Orientation};
use crate::{Error, Result, paragraph::cjk};
use postext_bidi::{WorkBuf, line_levels, resolve_paragraph, visual_order};
use postext_measure::{cjk::layout::*, rich::tokenize::needs_bidi_u16};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Bidi {
    work: WorkBuf,
    classes: Vec<u8>,
    paragraph: Vec<u8>,
    levels: Vec<u8>,
    pieces: Vec<u8>,
    visual: Vec<u32>,
}

fn shift(format: Format, em: f64) -> f64 {
    match format.script {
        Some(Baseline::Super) => -0.333 * em,
        Some(Baseline::Sub) => 0.15 * em,
        None => 0.,
    }
}

impl LetterMeasure<'_> {
    fn run(&self, units: Range<usize>, format: Format, width: f64) -> LetterRun {
        LetterRun {
            bytes: 0..0,
            units,
            face: self.face(format.slot),
            offset: 0.,
            width,
            level: 0,
            orientation: format.orient,
            shift: shift(format, self.options.style.size),
            inset: None,
            scale: None,
            stacked: false,
            slot: format.slot,
        }
    }

    fn cells(&mut self, range: &Range<usize>, runs: &mut Vec<LetterRun>) -> Result<Option<f64>> {
        if !cjk::design_cells(self.slice(range)?, self.options.vertical) {
            return Ok(None);
        }
        let Some(width) = self.compose_cells(range.clone(), false)? else { return Ok(None) };
        let out = &self.buffer.cjk.out;
        let mut at = range.start;
        let mut lead = 0.;
        let first = out.lines_u32[0] as usize;
        for i in first..first + out.lines_u32[1] as usize {
            let part = &out.segs_u32[3 * i..];
            let flags = part[2];
            let values = &out.segs_f64[5 * i..];
            if part[1] == 0 {
                if values[0] > 0. {
                    if let Some(last) = runs.last_mut() {
                        last.width += values[0];
                        last.inset.get_or_insert(0.);
                    } else {
                        lead += values[0];
                    }
                }
                continue;
            }
            if flags & CJK_SEG_FLAG_TEXT_IN_OUT == 0 {
                at = range.start + part[0] as usize
            }
            let end = at + part[1] as usize;
            if end > range.end {
                return Err(Error::InvalidPosition);
            }
            let spans = &self.buffer.spans;
            let f = spans.get(spans.partition_point(|s| s.range.end <= at)).ok_or(Error::InvalidPosition)?.format;
            let mut r = self.run(at..end, f, values[0]);
            r.orientation = if flags & CJK_SEG_FLAG_TCY != 0 {
                Some(f.orient.unwrap_or(Orientation::Combined(at + 1)))
            } else if flags & CJK_SEG_FLAG_ORIENT_UPRIGHT != 0 {
                Some(Orientation::Upright)
            } else if flags & CJK_SEG_FLAG_ORIENT_SIDEWAYS != 0 {
                Some(Orientation::Sideways)
            } else {
                None
            };
            r.inset = (flags & CJK_SEG_FLAG_HAS_INK_OFFSET != 0).then_some(values[2]);
            r.scale = (flags & CJK_SEG_FLAG_HAS_INK_SCALE != 0).then_some(values[3]);
            if flags & CJK_SEG_FLAG_HAS_BASELINE_SHIFT != 0 {
                r.shift = values[4];
            }
            if lead > 0. {
                r.width += lead;
                r.inset = Some(r.inset.unwrap_or(0.) + lead);
                lead = 0.;
            }
            runs.push(r);
            at = end;
        }
        // Design blocks retain an explicit zero inset when the natural
        // advance differs from the occupied punctuation cell.
        for r in runs {
            if r.inset.is_none() {
                let natural =
                    self.display_width(r.units.clone(), Format { slot: r.slot, ..Format::default() }, None)?;
                if (r.width - natural).abs() > 0.01 {
                    r.inset = Some(0.)
                }
            }
        }
        Ok(Some(width))
    }

    fn plain_runs(&mut self, range: &Range<usize>, runs: &mut Vec<LetterRun>) -> Result<f64> {
        let mut i = self.buffer.spans.partition_point(|s| s.range.end <= range.start);
        let mut previous = None;
        while let Some(s) = self.buffer.spans.get(i).filter(|s| s.range.start < range.end) {
            let span = s.range.start.max(range.start)..s.range.end.min(range.end);
            let f = s.format;
            let w = self.display_width(span.clone(), f, None)?;
            let mut run = self.run(span, f, w);
            if let Some(script) = previous.take()
                && f.script.is_some()
                && f.script != Some(script)
            {
                let last = runs.last_mut().unwrap();
                let sub = if script == Baseline::Sub { &mut *last } else { &mut run };
                sub.shift = 0.25 * self.options.style.size;
                last.stacked = true;
                run.width = last.width.max(run.width);
                last.width = 0.;
            } else {
                previous = f.script
            }
            runs.push(run);
            i += 1;
        }
        Ok(runs.iter().map(|r| r.width).sum())
    }

    fn directed_runs(
        &mut self,
        range: &Range<usize>,
        runs: &mut Vec<LetterRun>,
        explicit: &mut bool,
        width: &mut f64,
    ) -> Result<Box<[usize]>> {
        let text = &self.buffer.text[range.clone()];
        if self.options.vertical || text.is_empty() || (!self.rtl && !needs_bidi_u16(text)) {
            return Ok(Box::default());
        }
        let b = &mut self.buffer.bidi;
        let base =
            resolve_paragraph(text, i8::from(self.rtl), &[], false, &mut b.work, &mut b.classes, &mut b.paragraph);
        line_levels(base, &b.paragraph, &b.classes, 0, text.len(), &mut b.levels);
        if b.levels.iter().all(|&l| l == b.levels[0] && l & 1 == 0) {
            return Ok(Box::default());
        }
        *explicit = true;
        let painted = self.options.language.is_some();
        let initial = std::mem::take(runs);
        runs.reserve(initial.len());
        for r in initial {
            let whole = r.stacked || r.orientation.is_some();
            let mut at = r.units.start;
            let mut used = 0.;
            while at < r.units.end {
                let level = self.buffer.bidi.levels[at - range.start];
                let end = if whole {
                    r.units.end
                } else {
                    let mut e = at + 1;
                    while e < r.units.end && self.buffer.bidi.levels[e - range.start] == level {
                        e += 1
                    }
                    e
                };
                let advance = if (whole || !painted) && end == r.units.end {
                    r.width - used
                } else {
                    self.display_width(at..end, Format { slot: r.slot, ..Format::default() }, Some(level & 1 != 0))?
                };
                runs.push(LetterRun { units: at..end, level, width: advance, ..r.clone() });
                used += advance;
                at = end;
            }
        }
        if painted {
            let exact = runs.iter().map(|r| r.width).sum::<f64>();
            if (exact - *width).abs() > 1e-9 {
                *width = exact
            }
        }
        let b = &mut self.buffer.bidi;
        b.pieces.clear();
        b.pieces.extend(runs.iter().map(|r| r.level));
        visual_order(&b.pieces, 0, runs.len(), &mut b.visual);
        if self.options.mirrored {
            b.visual.reverse()
        }
        Ok(if b.visual.iter().enumerate().all(|(i, &j)| i == j as usize) {
            Box::default()
        } else {
            b.visual.iter().map(|&i| i as usize).collect()
        })
    }

    fn visible(&self, range: &Range<usize>, runs: &mut [LetterRun]) -> Result<std::sync::Arc<str>> {
        let full = self.slice(range)?;
        let mut cursor = range.start;
        if runs.iter().all(|r| {
            let adjacent = r.units.start == cursor;
            cursor = r.units.end;
            adjacent
        }) && cursor == range.end
            && !self.buffer.text[range.clone()].iter().any(|u| matches!(u, 0x2066..=0x2069))
        {
            let bytes = &self.buffer.bytes;
            let start = bytes[range.start];
            for r in runs {
                // Bounds can originate in Unicode and cell break tables.
                // Reject a boundary inside a supplementary character.
                self.slice(&r.units)?;
                r.bytes = (bytes[r.units.start] - start) as usize..(bytes[r.units.end] - start) as usize;
            }
            return Ok(full.into());
        }
        let mut text = String::with_capacity(full.len());
        for r in runs {
            let start = text.len();
            text.extend(self.slice(&r.units)?.chars().filter(|c| !matches!(c, '\u{2066}'..='\u{2069}')));
            r.bytes = start..text.len();
        }
        Ok(text.into())
    }

    pub(super) fn line(&mut self, range: Range<usize>, mut explicit: bool) -> Result<LetterLine> {
        let mut runs = Vec::with_capacity(1);
        let mut width = if let Some(w) = self.cells(&range, &mut runs)? {
            explicit = runs.len() > 1
                || runs.first().is_some_and(|r| {
                    r.face != self.face(0)
                        || r.shift != 0.
                        || r.orientation.is_some()
                        || r.inset.is_some()
                        || r.scale.is_some()
                });
            w
        } else {
            self.plain_runs(&range, &mut runs)?
        };
        let order = self.directed_runs(&range, &mut runs, &mut explicit, &mut width)?;
        let text = self.visible(&range, &mut runs)?;
        let mut offset = 0.;
        for i in 0..runs.len() {
            let run = &mut runs[order.get(i).copied().unwrap_or(i)];
            run.offset = offset;
            if !run.stacked {
                offset += run.width
            }
        }
        Ok(LetterLine {
            text,
            units: range,
            offset: 0.,
            baseline: 0.,
            width,
            runs: runs.into_boxed_slice(),
            order,
            explicit,
        })
    }
}
