//! Native premeasured portions of a Western run inside a CJK paragraph.
//! The caller can shape an overlong word using the same dictionary and
//! fallback faces as the paragraph. Preserve the surrounding punctuation,
//! annotations and actual line widths through the retry.
use super::{CjkComposer, classes::cjk_class_of, units::*};
use crate::rich::WordAdvance;

#[derive(Clone, Copy, Debug)]
pub struct Overflow {
    /// UTF-16 start in the prepared text.
    pub start: u32,
    /// Number of UTF-16 units.
    pub len: u32,
    /// Index of the first line available for this run.
    pub line: usize,
    /// Measure of that line including any paragraph-start adjustment.
    pub measure: f64,
    /// Face and style slot of the run.
    pub slot: u8,
    /// An address to cut at a joint. The measure is then the room after the
    /// words before it.
    pub address: bool,
}

/// A portion of a run that the caller has divided.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub advance: WordAdvance,
    /// It opens a line.
    pub opens: bool,
    /// The rest of an address, which another line can cut.
    pub address: bool,
}

/// What to do with an address that passes the end of a line.
pub(super) struct Cut<'a> {
    pub whole: Option<&'a [(u32, u32)]>,
    pub asked: Option<Overflow>,
}

/// Stands for every address in every line.
pub(super) const ANY: &[(u32, u32)] = &[(u32::MAX, u32::MAX)];

impl Cut<'_> {
    pub fn ask(&mut self, u: &CjkUnit, line: usize, room: f64) -> bool {
        let Some(whole) = self.whole else { return true };
        if std::ptr::eq(whole, ANY) || whole.contains(&(u.text_start, line as u32)) {
            return false;
        }
        self.asked = Some(Overflow {
            start: u.text_start,
            len: u.text_len,
            line,
            measure: room,
            slot: u.font_slot,
            address: true,
        });
        true
    }
}

impl CjkComposer {
    /// On a failed composition, the first overwide Western run requiring
    /// a host dictionary. A successful call always clears the request.
    pub fn overflow(&self) -> Option<Overflow> {
        self.overflow
    }

    pub(super) fn overrun(&self, asked: Option<Overflow>, reserve: f64) -> Option<Overflow> {
        if asked.is_some() {
            return asked;
        }
        let mut i = self.ranges.last().map_or(0, |r| r.end);
        while self.units.get(i).is_some_and(|u| u.kind == UnitKind::Space) {
            i += 1;
        }
        let u = self.units.get(i)?;
        let line = self.ranges.len();
        let measure = *self.measures_work.get(line).or_else(|| self.measures_work.last())? - reserve;
        (u.flag(UFLAG_RUN) && !u.flag(UFLAG_ATOMIC | UFLAG_DIVIDED) && u.width > measure).then_some(Overflow {
            start: u.text_start,
            len: u.text_len,
            line,
            measure,
            slot: u.font_slot,
            address: false,
        })
    }

    pub(super) fn apply_divisions(&mut self, parts: &[Part], text: &[u16], enclosed: bool) -> bool {
        if parts.is_empty() {
            return true;
        }
        let mut next = 0;
        self.scratch_units.clear();
        for u in &self.units {
            if !u.flag(UFLAG_RUN) || parts.get(next).is_none_or(|p| p.advance.start != u.text_start) {
                self.scratch_units.push(*u);
                continue;
            }
            let mut start = u.text_start;
            let Some(end) = start.checked_add(u.text_len) else {
                return false;
            };
            while start < end {
                let Some(&Part { advance: p, address, .. }) = parts.get(next) else {
                    return false;
                };
                let Some(stop) = start.checked_add(p.len) else {
                    return false;
                };
                if p.start != start
                    || stop > end
                    || p.len == 0
                    || !p.width.is_finite()
                    || p.width < 0.
                    || p.graphemes == 0
                    || p.graphemes > p.len
                {
                    return false;
                }
                let Some(slice) = text.get(start as usize..stop as usize) else {
                    return false;
                };
                if (0xdc00..=0xdfff).contains(&slice[0]) || (0xd800..=0xdbff).contains(&slice[slice.len() - 1]) {
                    return false;
                }
                let mut part = *u;
                if !address {
                    part.flags = (part.flags & !UFLAG_URL) | UFLAG_DIVIDED;
                }
                part.text_start = start;
                part.text_len = p.len;
                part.graphemes = p.graphemes;
                part.width = p.width;
                if start != u.text_start {
                    part.flags &= !(UFLAG_GLUE_BEFORE | UFLAG_FIRST_CJK | UFLAG_CELL_START);
                    part.first = cjk_class_of(u32::from(slice[0]), enclosed);
                }
                if stop < end {
                    part.flags &= !(UFLAG_LAST_CJK | UFLAG_CELL_END);
                    part.last = cjk_class_of(u32::from(slice[slice.len() - 1]), enclosed);
                }
                self.scratch_units.push(part);
                start = stop;
                next += 1;
            }
        }
        std::mem::swap(&mut self.scratch_units, &mut self.units);
        next == parts.len()
    }
}

// Keep the division at the line that requested it. Otherwise a short
// first piece could incorrectly move back onto the preceding line.
pub(super) fn force(units: &[CjkUnit], breaks: &mut [u8], parts: &[Part], openings: &[u32]) {
    if parts.is_empty() {
        return;
    }
    for (i, u) in units.iter().enumerate() {
        let part = parts.binary_search_by_key(&u.text_start, |p| p.advance.start);
        if u.flag(UFLAG_RUN) && part.is_ok_and(|n| parts[n].opens)
            || u.text_len != 0 && openings.binary_search(&u.text_start).is_ok()
        {
            breaks[i] = 2;
        }
    }
}
