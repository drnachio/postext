//! A CJK paragraph can include a Western word wider than its line.
//! Ask for discretionary points only once the word has a measured line.
//! Prefix and hyphen are charged independently, as in the 1.x composer.
use super::{Context, Ink, Piece};
use crate::utf16::Utf16 as _;
use crate::{Error, Languages, Result, Typesetter};
use postext_measure::{
    cjk::{Overflow, Part},
    rich::{
        WordAdvance,
        tokenize::{inside_joining_word, joining_script_in},
    },
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// The two sides of a Western run must use the same vertical cells
/// as the undivided run. An upright symbol consumes its cell, not its
/// advance on a horizontal baseline.
fn advance(worker: &mut Typesetter, ink: &mut Ink, ctx: &Context<'_>, piece: &Piece) -> Result<f64> {
    let p = ctx.style;
    if p.writing.vertical() {
        let font = &ctx.faces.specs[piece.slot];
        if let Some(stats) = postext_measure::cjk::classes::measure_vertical_western_run(
            &mut worker.registry,
            &mut worker.words,
            font,
            font.px,
            &ctx.input.units[piece.units.clone()],
            super::region(p),
            super::upright_digits(p),
            super::composition(p, true).enclosed_as_cjk,
        ) {
            return Ok(stats.width + p.text.tracking * f64::from(stats.track_count));
        }
    }
    ink.measure(worker, ctx, piece)
}

#[derive(Default)]
pub(in crate::paragraph) struct Divisions {
    pub parts: Vec<Part>,
    pub openings: Vec<u32>,
    /// The addresses without a joint that fits in a line.
    pub whole: Vec<(u32, u32)>,
    marks: Vec<(usize, bool)>,
    joints: Vec<usize>,
}
impl Divisions {
    /// Whether an address goes on in the next line.
    pub fn joint(&self, end: usize) -> bool {
        self.joints.binary_search(&end).is_ok()
    }

    pub fn at(&self, end: usize) -> Option<bool> {
        self.marks.binary_search_by_key(&end, |m| m.0).ok().map(|i| self.marks[i].1)
    }

    pub fn divide(
        &mut self,
        worker: &mut Typesetter,
        lang: &mut Languages,
        ink: &mut Ink,
        ctx: &Context<'_>,
        word: Overflow,
        line_width: impl Fn(usize) -> f64,
    ) -> Result<bool> {
        let mut start = word.start as usize;
        let end = start + word.len as usize;
        // The rest of an address is divided again.
        let rest = self.parts.pop_if(|p| p.address && p.advance.start == word.start);
        if self.parts.last().is_some_and(|p| p.advance.start + p.advance.len > word.start) {
            return Ok(false);
        }
        if word.address {
            self.cut(worker, ink, ctx, &word, rest, line_width)?;
            return Ok(true);
        }
        let raw = &ctx.input.units;
        let text = String::from_utf16(&raw[start..end]).map_err(|_| Error::InvalidPosition)?;
        let joining = joining_script_in(&raw[start..end]);
        let mut stops = Vec::new();
        let mut at = start;
        for g in text.graphemes(true) {
            at += g.utf16_len();
            stops.push(at);
        }
        let mut points = Vec::new();
        // A line end discards the shaping across its joint. Subtracting
        // repeated prefix widths from the advance of the full run would
        // accumulate that kerning in its last fragment (#2851).
        let mut part = Piece::new(start..end, word.slot as usize, 0, false, 0.);
        part.rotation = 1;
        let mut mark = Piece::new(end..end, part.slot, 0, false, 0.);
        mark.rotation = 1;
        mark.hyphen = true;
        let hyphen = if joining { 0. } else { ink.measure(worker, ctx, &mark)? };
        let mut room = word.measure;
        let mut line = word.line;
        let mut first = 0;
        while start < end {
            part.units.start = start;
            let mut measure = |at: usize| -> Result<f64> {
                part.units.end = at;
                advance(worker, ink, ctx, &part)
            };
            // Search only the prefix that can be visible on this line.
            // A pasted identifier may be much longer than the measure.
            let mut fit = first;
            let mut beyond = stops.len();
            let mut step = 1;
            while fit + step <= beyond {
                let j = fit + step;
                if measure(stops[j - 1])? > room + 1e-8 {
                    beyond = j - 1;
                    break;
                }
                fit = j;
                step *= 2;
            }
            while fit < beyond {
                let j = (fit + beyond).div_ceil(2);
                if measure(stops[j - 1])? <= room + 1e-8 {
                    fit = j;
                } else {
                    beyond = j - 1;
                }
            }
            // Each new line begins a new word for the dictionary. Use
            // only the prefix that can fit and 32 units of context beyond
            // the first that cannot. Re-reading the entire suffix at each
            // cut would be quadratic for a long pasted identifier.
            let mut found = None;
            if fit < stops.len() && fit > first {
                let limit = stops[fit].saturating_add(32).min(end);
                let until = stops[stops.partition_point(|&e| e < limit)];
                let tail = String::from_utf16(&raw[start..until]).map_err(|_| Error::InvalidPosition)?;
                // A currency amount can also be the suffix exposed by a
                // preceding division. Never add a mark inside the amount.
                if !super::super::number::protected(&tail) {
                    points.clear();
                    if !joining {
                        let divided = lang.hyphenate(&tail, &ctx.style.dictionary, &ctx.style.rules)?;
                        let mut at = start;
                        for c in divided.chars() {
                            if matches!(c, '\u{ad}' | '\u{200b}') {
                                points.push(at);
                            } else {
                                at += c.len_utf16();
                            }
                        }
                    }
                    // Prefer a URL joint, then a dictionary point. A remaining
                    // grapheme boundary is available only in an emergency.
                    for phase in 0..3 {
                        for j in (first..fit).rev() {
                            let at = stops[j];
                            let hard = raw[at - 1] == 45;
                            let joint = raw[at - 1] == 47 && at > start + 1 && raw[at - 2] != 47 && raw[at] != 47;
                            if phase == 0 && !joint || phase == 1 && points.binary_search(&at).is_err() {
                                continue;
                            }
                            if raw[at] == 45 || joining && inside_joining_word(raw, at) {
                                continue;
                            }
                            let add = if hard || joint { 0. } else { hyphen };
                            let width = measure(at)? + add;
                            if width <= room + 1e-8 {
                                found = Some((j + 1, at, width, hard, add > 0.));
                                break;
                            }
                        }
                        if found.is_some() {
                            break;
                        }
                    }
                }
            }
            let (j, at, width) = if let Some((j, at, width, hard, added)) = found {
                if hard || added {
                    self.marks.push((at, hard));
                }
                (j, at, width)
            } else {
                (stops.len(), end, measure(end)?)
            };
            let advance =
                WordAdvance { start: start as u32, len: (at - start) as u32, width, graphemes: (j - first) as u32 };
            self.parts.push(Part { advance, opens: true, address: false });
            start = at;
            first = j;
            line += 1;
            room = line_width(line);
        }
        Ok(true)
    }

    /// Cut an address at the last joint that fits after the words before it.
    /// Nothing is added at the break.
    fn cut(
        &mut self,
        worker: &mut Typesetter,
        ink: &mut Ink,
        ctx: &Context<'_>,
        word: &Overflow,
        rest: Option<Part>,
        line_width: impl Fn(usize) -> f64,
    ) -> Result<()> {
        let (start, end) = (word.start as usize, (word.start + word.len) as usize);
        let mut part = |units: Range<usize>| -> Result<WordAdvance> {
            let text = String::from_utf16_lossy(&ctx.input.units[units.clone()]);
            let mut piece = Piece::new(units.clone(), word.slot as usize, 0, false, 0.);
            piece.rotation = 1;
            Ok(WordAdvance {
                start: units.start as u32,
                len: units.len() as u32,
                width: advance(worker, ink, ctx, &piece)?,
                graphemes: text.graphemes(true).count() as u32,
            })
        };
        // A Western run next to an ideograph need not begin a whitespace-
        // delimited token. Resolve joints from the run itself, including
        // the new start of each continuation, as for a separate address.
        let raw = &ctx.input.units;
        let joints: Vec<_> = (start + 4..end.saturating_sub(1))
            .filter(|&at| {
                let next = char::from_u32(u32::from(raw[at])).unwrap_or(char::REPLACEMENT_CHARACTER);
                super::super::address::joint(&raw[start..at], next)
            })
            .collect();
        // A joint fixes where the next line starts. Resolve all such
        // continuations here, then let the cell composer fit the final
        // piece with the surrounding text. Rebuilding the paragraph for
        // every slash in a long address would be quadratic.
        let mut from = start;
        let mut line = word.line;
        let mut room = word.measure;
        let mut opens = rest.is_some_and(|p| p.opens);
        let mut joints = &joints[..];
        loop {
            // The first four units of a new run are never a joint.
            joints = &joints[joints.partition_point(|&at| at < from + 4)..];
            // Only later lines can take the whole remainder. The first
            // line has already overflowed in the cell composer.
            let mut hi = joints.len() + usize::from(from != start);
            let mut lo = 0;
            let mut best = None;
            let mut step = 1;
            while lo < hi {
                // Exponential search bounds the work by what fits here,
                // even if the remaining URL contains thousands of joints.
                let i = (lo + step).min(hi) - 1;
                let candidate = part(from..joints.get(i).copied().unwrap_or(end))?;
                if candidate.width > room + 1e-8 {
                    hi = i;
                    break;
                }
                (best, lo) = (Some(candidate), i + 1);
                step *= 2;
            }
            while lo < hi {
                let i = (lo + hi) / 2;
                let candidate = part(from..joints[i])?;
                if candidate.width <= room + 1e-8 {
                    (best, lo) = (Some(candidate), i + 1);
                } else {
                    hi = i;
                }
            }
            let Some(head) = best else {
                // A section longer than its line needs ordinary word
                // division. Keep its address status for that retry.
                self.whole.push((from as u32, line as u32));
                if from == start {
                    self.parts.extend(rest);
                } else {
                    self.parts.push(Part { advance: part(from..end)?, opens, address: true });
                }
                break;
            };
            from = (head.start + head.len) as usize;
            self.parts.push(Part { advance: head, opens, address: from == end });
            if from == end {
                break;
            }
            self.joints.push(from);
            opens = true;
            line += 1;
            room = line_width(line);
        }
        Ok(())
    }
}
