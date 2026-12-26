//! A CJK paragraph can include a Western word wider than its line.
//! Ask for discretionary points only once the word has a measured line.
//! Prefix and hyphen are charged independently, as in the 1.x composer.
use super::{Context, Ink, Piece, Widths};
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

#[derive(Default)]
pub(super) struct Divisions {
    pub parts: Vec<Part>,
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
        widths: &Widths<'_>,
        word: Overflow,
    ) -> Result<bool> {
        let mut start = word.start as usize;
        let end = start + word.len as usize;
        // The rest of an address is divided again.
        let rest = self.parts.pop_if(|p| p.address && p.advance.start == word.start);
        if self.parts.last().is_some_and(|p| p.advance.start + p.advance.len > word.start) {
            return Ok(false);
        }
        if word.address {
            self.cut(worker, ink, ctx, &word, rest)?;
            return Ok(true);
        }
        let raw = &ctx.input.units;
        let text = String::from_utf16(&raw[start..end]).map_err(|_| Error::InvalidPosition)?;
        let joining = joining_script_in(&raw[start..end]);
        let numbers =
            text.chars().any(|c| c.is_ascii_digit()) && text.chars().all(|c| c.is_numeric() || "-,.+%".contains(c));
        let mut stops = Vec::new();
        let mut at = start;
        for g in text.graphemes(true) {
            at += g.utf16_len();
            stops.push(at);
        }
        let mut points = Vec::new();
        if !numbers && !joining {
            let divided = lang.hyphenate(&text, &ctx.style.dictionary, &ctx.style.rules)?;
            let mut at = start;
            for c in divided.chars() {
                if matches!(c, '\u{ad}' | '\u{200b}') {
                    points.push(at);
                } else {
                    at += c.len_utf16();
                }
            }
        }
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
                ink.measure(worker, ctx, &part)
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
            let mut found = None;
            if fit < stops.len() && !numbers {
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
            room = widths.at(line).0;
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
    ) -> Result<()> {
        let (start, end) = (word.start as usize, (word.start + word.len) as usize);
        let mut part = |units: Range<usize>| -> Result<WordAdvance> {
            let text = String::from_utf16_lossy(&ctx.input.units[units.clone()]);
            let mut piece = Piece::new(units.clone(), word.slot as usize, 0, false, 0.);
            piece.rotation = 1;
            Ok(WordAdvance {
                start: units.start as u32,
                len: units.len() as u32,
                width: ink.measure(worker, ctx, &piece)?,
                graphemes: text.graphemes(true).count() as u32,
            })
        };
        let joints: Vec<_> = (start + 1..end).filter(|&at| ctx.input.address_joint(at)).collect();
        // The prefixes grow, so only a few of them have to be measured.
        let (mut fit, mut beyond) = (None, joints.len());
        let mut low = 0;
        while low < beyond {
            let middle = (low + beyond) / 2;
            let head = part(start..joints[middle])?;
            if head.width <= word.measure + 1e-8 {
                (fit, low) = (Some(head), middle + 1);
            } else {
                beyond = middle;
            }
        }
        let opens = rest.is_some_and(|p| p.opens);
        match fit {
            Some(head) => {
                let at = (head.start + head.len) as usize;
                self.parts.push(Part { advance: head, opens, address: false });
                self.parts.push(Part { advance: part(at..end)?, opens: true, address: true });
                self.joints.push(at);
            }
            None => {
                self.whole.push((word.start, word.line as u32));
                self.parts.extend(rest);
            }
        }
        Ok(())
    }
}
