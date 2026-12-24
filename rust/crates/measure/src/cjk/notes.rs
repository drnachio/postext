//! Warichu: a note inside the line, folded into two rows of small type.
//! Its characters are measured at the size of the note. The part of the
//! note on a line takes the advance of its wider row.
use super::classes::CjkLineBreakLevel;
use super::layout::{end_prohibited, is_letter_edge, start_prohibited};
use super::units::{
    CjkUnit, UFLAG_FIRST_CJK, UFLAG_GLUE_BEFORE, UFLAG_KUNTEN, UFLAG_LAST_CJK, UFLAG_NOTE, UFLAG_NOTE_SPACE,
    UFLAG_NOTE_START, UFLAG_ROW_END, UFLAG_ROW_START, UnitKind,
};

/// One note in UTF-16 positions of the paragraph. The brackets that enclose
/// it stand at the size of the text and belong to neither row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    /// Start of the opening bracket, or of the note without one.
    pub open: u32,
    /// First character of the note.
    pub start: u32,
    /// End of the note, exclusive.
    pub end: u32,
    /// End of the closing bracket, exclusive.
    pub close: u32,
}

/// Marks the characters of each note. They take no letter spacing, and a
/// word space among them is a character of its row.
pub(super) fn mark(units: &mut [CjkUnit], notes: &[Note], tracking: f64) {
    let mut rest = units;
    for note in notes {
        let from = rest.partition_point(|u| u.text_start < note.open);
        rest = &mut rest[from..];
        let count = rest.partition_point(|u| u.text_start < note.close);
        let mut previous = None;
        for u in &mut rest[..count] {
            u.width -= tracking * f64::from(u.graphemes);
            let part = u.text_start < note.start || u.text_start >= note.end;
            if part {
                if previous == Some(true) {
                    u.flags |= UFLAG_GLUE_BEFORE;
                }
            } else {
                u.flags |= if previous == Some(false) { UFLAG_NOTE } else { UFLAG_NOTE | UFLAG_NOTE_START };
                u.flags &= !UFLAG_KUNTEN;
                if u.kind == UnitKind::Space {
                    u.kind = UnitKind::Text;
                    u.flags = (u.flags & !(UFLAG_FIRST_CJK | UFLAG_LAST_CJK)) | UFLAG_NOTE_SPACE;
                }
            }
            previous = Some(part);
        }
        rest = &mut rest[count..];
    }
}

/// Records which characters may not open the lower row or close the upper one.
pub(super) fn rows(units: &mut [CjkUnit], level: CjkLineBreakLevel, text: &[u16], enclosed: bool) {
    for u in units.iter_mut().filter(|u| u.flag(UFLAG_NOTE)) {
        if u.flag(UFLAG_NOTE_SPACE) || start_prohibited(u, level, text) {
            u.flags |= UFLAG_ROW_START;
        }
        if end_prohibited(u, level, text, enclosed) {
            u.flags |= UFLAG_ROW_END;
        }
    }
}

/// End of the note's characters that start at `from`.
pub(super) fn end(units: &[CjkUnit], from: usize) -> usize {
    let more = units[from + 1..].iter().take_while(|u| u.flag(UFLAG_NOTE) && !u.flag(UFLAG_NOTE_START)).count();
    from + 1 + more
}

/// Where the lower row of a part starts, and the advance of each row. The
/// upper row is the first to reach half of the part. When no later place can
/// divide it the lower row is the longer, or everything stays on one row.
pub(super) fn split(part: &[CjkUnit]) -> (usize, f64, f64) {
    let total: f64 = part.iter().map(|u| u.width).sum();
    let mut half = 0;
    let mut prefix = 0.;
    while half < part.len() && prefix < total / 2. - 1e-9 {
        prefix += part[half].width;
        half += 1;
    }
    let bars = |at: usize| part[at].flag(UFLAG_ROW_START) || at > 0 && part[at - 1].flag(UFLAG_ROW_END);
    let at = (half..part.len()).find(|&at| !bars(at)).or_else(|| (1..half).rev().find(|&at| !bars(at)));
    let at = at.unwrap_or(part.len());
    let row = |part: &[CjkUnit]| part.iter().map(|u| u.width).sum();
    (at, row(&part[..at]), row(&part[at..]))
}

/// Removes the breaks that leave fewer than `least` letters of a note on
/// either side. Returns whether there was any.
pub(super) fn keep(units: &[CjkUnit], breaks: &[u8], least: usize, out: &mut Vec<u8>) -> bool {
    if least <= 1 {
        return false;
    }
    let letter = |u: &CjkUnit| !u.flag(UFLAG_NOTE_SPACE) && (is_letter_edge(u, false) || is_letter_edge(u, true));
    let mut changed = false;
    let mut from = 0;
    while from < units.len() {
        if !units[from].flag(UFLAG_NOTE) {
            from += 1;
            continue;
        }
        let to = end(units, from);
        let total = units[from..to].iter().filter(|u| letter(u)).count();
        let mut before = 0;
        for k in from..to {
            if k > from && breaks[k] != 0 && (before < least || total - before < least) {
                if !changed {
                    out.clear();
                    out.extend_from_slice(breaks);
                    changed = true;
                }
                out[k] = 0;
            }
            before += usize::from(letter(&units[k]));
        }
        from = to;
    }
    changed
}
