//! Pre-shaped boxes with a shared edge when kept on the same line.
//! A separator can be empty, for example after an existing hyphen.
use super::{
    NativeParagraph, SegWork,
    tokenize::{SpanIn, Token},
};

/// One word of a styled span, in increasing UTF-16 order. Each chain of
/// words must cover a complete input span. An unjoined word may stand alone.
#[derive(Clone, Copy, Debug)]
pub struct InlineWord {
    /// Position relative to the paragraph.
    pub start: u32,
    /// Number of UTF-16 units, excluding the following separator.
    pub len: u32,
    /// Advance with both edges exposed at a line break.
    pub width: f64,
    /// Fixed advance between this word and the next on the same line.
    /// Subtract the two edges which disappear, even if the result is
    /// negative. None marks the last word of the styled span.
    pub join: Option<f64>,
}

/// Explicit breaks and measured objects for one rich paragraph. None
/// of the slices is retained by the measurer.
#[derive(Clone, Copy, Debug)]
pub struct NativeLayout<'a> {
    /// Pre-shaped words and discretionary breaks outside the styled spans.
    pub paragraph: NativeParagraph<'a>,
    /// Optional zero-cost breaks between consecutive non-space tokens.
    pub boundaries: &'a [u32],
    /// Sequences of boxes with fixed, breakable joins.
    pub inline: &'a [InlineWord],
}

#[derive(Clone, Copy)]
pub(super) struct Boxes<'a>(pub &'a [InlineWord]);

fn boundary(text: &[u16], at: usize) -> bool {
    text.get(at).is_none_or(|u| !(0xdc00..=0xdfff).contains(u))
}

impl Boxes<'_> {
    pub fn isolate(&self, text: &[u16], projected: &mut [u16]) -> bool {
        for (i, w) in self.0.iter().enumerate() {
            let Some(end) = w.start.checked_add(w.len) else { return false };
            let a = w.start as usize;
            let b = end as usize;
            if a >= b || b > text.len() || !boundary(text, a) || !boundary(text, b) {
                return false;
            }
            let until = if w.join.is_some() {
                let Some(next) = self.0.get(i + 1) else { return false };
                next.start as usize
            } else {
                b
            };
            if until < b || until > text.len() {
                return false;
            }
            projected[a..until].fill(0xfffc);
        }
        true
    }

    /// Consume exactly one span, leaving the following one untouched.
    pub fn take(&mut self, text: &[u16], span: &SpanIn, out: &mut Vec<Token>) -> bool {
        let start = span.start;
        let Some(end) = start.checked_add(span.len) else { return false };

        let mut at = start;
        loop {
            let Some((word, rest)) = self.0.split_first() else { return false };
            let Some(until) = word.start.checked_add(word.len) else { return false };
            if word.start != at
                || word.len == 0
                || until > end
                || !word.width.is_finite()
                || word.width < 0.
                || !boundary(text, at as usize)
                || !boundary(text, until as usize)
            {
                return false;
            }
            let token = Token {
                start: at,
                len: word.len,
                width: word.width,
                bold: span.bold,
                italic: span.italic,
                font_slot: span.font_slot,
                is_space: false,
                hyphen_width: 0.,
                bp_start: 0,
                bp_count: 0,
                kashida: 0.,
                script_context: super::SC_NONE,
                script_rtl: false,
                own_pieces: false,
                own_spacing: 0.,
            };
            out.push(token);
            self.0 = rest;
            let Some(join) = word.join else { return until == end };
            let Some(next) = rest.first() else { return false };
            if next.start < until || next.start >= end || !join.is_finite() || join < -word.width.min(next.width) {
                return false;
            }
            out.push(Token { start: until, len: next.start - until, is_space: true, width: join, ..token });
            at = next.start;
        }
    }

    pub fn gap(&self, at: u32) -> bool {
        !self.0.is_empty()
            && self.0.binary_search_by_key(&at, |word| word.start + word.len).is_ok_and(|i| self.0[i].join.is_some())
    }
    pub fn contains(&self, at: u32) -> bool {
        !self.0.is_empty() && self.0.binary_search_by_key(&at, |word| word.start).is_ok()
    }
    /// Drop the internal breaks only after the actual line has been
    /// selected. Keep each label separate from surrounding word spaces.
    pub fn unite(&self, segments: &mut Vec<SegWork>, start: usize) {
        if self.0.is_empty() {
            return;
        }
        let mut read = start;
        let mut write = start;
        while read < segments.len() {
            let segment = segments[read];
            read += 1;
            if segment.is_space && write > start && read < segments.len() && self.gap(segment.text_start) {
                let next = segments[read];
                let left = &mut segments[write - 1];
                left.width += segment.width + next.width;
                left.text_len += segment.text_len + next.text_len;
                read += 1;
            } else {
                segments[write] = segment;
                write += 1;
            }
        }
        segments.truncate(write);
    }
}
