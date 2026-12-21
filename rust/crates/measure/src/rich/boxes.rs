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

/// Project measured labels onto a UTF-16 scratch copy for paragraph BiDi.
///
/// Use one directional class per label, including its joins. The first
/// strong letter orders adjacent words. Formatting controls, brackets
/// and kashida opportunities are private to the shaped label. Keep the
/// original buffer for glyphs, source ranges and the visible text.
///
/// Returns false for malformed intervals. Discard the scratch copy on
/// failure. Requires increasing, non-overlapping words as in `NativeLayout`.
pub fn project_inline_direction(text: &mut [u16], words: &[InlineWord]) -> bool {
    use postext_bidi::{AL, L, R, class_code};
    let mut start = None;
    let mut previous = 0;
    for word in words {
        let Some(end) = word.start.checked_add(word.len) else { return false };
        let a = word.start as usize;
        let b = end as usize;
        if a < previous || a >= b || b > text.len() || !boundary(text, a) || !boundary(text, b) {
            return false;
        }
        previous = b;
        let from = *start.get_or_insert(a);
        if word.join.is_some() {
            continue;
        }
        let label = &mut text[from..b];
        let marker = char::decode_utf16(label.iter().copied())
            .flatten()
            .find_map(|c| match c {
                '\u{061c}' | '\u{200e}' | '\u{200f}' => None,
                _ => match class_code(c as u32) {
                    L => Some(0x200e),
                    R | AL => Some(0x200f),
                    _ => None,
                },
            })
            .unwrap_or(0xfffc);
        label.fill(marker);
        start = None;
    }
    start.is_none()
}

impl Boxes<'_> {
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

#[cfg(test)]
mod tests {
    use super::*;
    fn word(start: u32, len: u32, join: bool) -> InlineWord {
        InlineWord { start, len, width: 4., join: join.then_some(0.) }
    }

    #[test]
    fn only_a_labels_first_strong_letter_orders_its_neighbours() {
        for (src, marker) in [
            ("12 (שלום) echo", 0x200f),
            ("١٢ (في) echo", 0x200f),
            ("\u{200f}\u{202e}[a] ش", 0x200e),
            ("\u{061c}\u{2067}𐐀 \u{2069}ش", 0x200e),
            ("\u{200e}𞤀 ?", 0x200f),
            ("{}+ \u{202c}\u{2069}", 0xfffc),
        ] {
            let mut s: Vec<_> = format!("א {src} ب").encode_utf16().collect();
            let len = src.encode_utf16().count();
            let split = src.split_once(' ').unwrap().0.encode_utf16().count();
            let words = [word(2, split as u32, true), word(3 + split as u32, (len - 1 - split) as u32, false)];
            assert!(project_inline_direction(&mut s, &words));
            assert_eq!(&s[..2], &['א' as u16, 32]);
            assert_eq!(&s[len + 2..], &[32, 'ب' as u16]);
            assert_eq!(&s[2..len + 2], vec![marker; len], "{src}");
        }
    }

    #[test]
    fn projection_rejects_malformed_chains_and_split_surrogates() {
        let s: Vec<_> = "x𐐀ab".encode_utf16().collect();
        for words in [
            vec![word(0, 0, false)],
            vec![word(0, 2, false)],
            vec![word(2, 2, false)],
            vec![word(0, 6, false)],
            vec![word(u32::MAX, 1, false)],
            vec![word(1, 2, true)],
            vec![word(3, 1, false), word(1, 2, false)],
            vec![word(1, 3, true), word(3, 2, false)],
        ] {
            assert!(!project_inline_direction(&mut s.clone(), &words));
        }
    }
}
