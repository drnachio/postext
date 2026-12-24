//! Punctuation context for directional runs, in UTF-16 input coordinates.
use super::{SC_ARAB, SC_CYRL, SC_GREK, SC_HANI, SC_HEBR, SC_LATN, SC_NONE};
use postext_bidi::{AL, R, class_code};
use unicode_script::{Script, UnicodeScript};

// An unsupported script stops the search. Only Common and Inherited
// characters allow the search to continue past them.
const OTHER: u8 = u8::MAX;

#[inline]
fn script(ch: char) -> u8 {
    if ch.is_ascii() {
        return if ch.is_ascii_alphabetic() { SC_LATN } else { SC_NONE };
    }
    match ch.script() {
        Script::Latin => SC_LATN,
        Script::Greek => SC_GREK,
        Script::Cyrillic => SC_CYRL,
        Script::Arabic => SC_ARAB,
        Script::Hebrew => SC_HEBR,
        Script::Common | Script::Inherited => SC_NONE,
        _ => OTHER,
    }
}

/// True when a nonempty piece contains only Common or Inherited
/// scalars. Malformed UTF-16 cannot acquire an adjacent script.
#[inline]
pub fn is_letterless_u16(text: &[u16]) -> bool {
    !text.is_empty() && char::decode_utf16(text.iter().copied()).all(|ch| ch.is_ok_and(|c| script(c) == SC_NONE))
}

/// First supported script of an even-level word which can yield a
/// neutral fragment. A word with only letters needs no hint. A word
/// with no letters receives its context from the paragraph instead.
pub fn word_piece_script_u16(word: &[u16]) -> u8 {
    let mut first = SC_NONE;
    let mut common = false;
    for scalar in char::decode_utf16(word.iter().copied()) {
        let Ok(ch) = scalar else { return SC_NONE };
        let sc = script(ch);
        if sc == SC_NONE {
            common |= ch.is_ascii() || ch.script() == Script::Common;
        } else if first == SC_NONE {
            if sc == OTHER {
                return SC_NONE;
            }
            first = sc;
        }
    }
    if common { first } else { SC_NONE }
}

/// Script of a neutral part of a mixed word. The caller supplies
/// the first letter's script from [word_piece_script_u16]. Search
/// backwards from the cut and never consult a neighbouring word.
pub fn piece_script_u16(word: &[u16], range: std::ops::Range<usize>, initial: u8) -> u8 {
    if initial == SC_NONE || !word.get(range.clone()).is_some_and(is_letterless_u16) {
        return SC_NONE;
    }
    resolve_script_context(&word[..range.end], range.start, range.end, false, initial)
}

pub(super) fn contains_neutral(text: &[u16]) -> bool {
    char::decode_utf16(text.iter().copied()).any(|ch| ch.is_ok_and(|c| script(c) == SC_NONE))
}

/// Added to a fallback script by a paragraph of a Chinese or Japanese
/// document. A doubled ellipsis or dash there takes the forms of Han text.
pub const HAN_MARKS: u8 = 0x80;

/// Length of the row of equal ellipses or dashes a text opens with, from
/// two of them on.
fn doubled(text: &[u16]) -> usize {
    let Some(&mark @ (0x2026 | 0x2014 | 0x2015)) = text.first() else { return 0 };
    let n = text.iter().take_while(|&&u| u == mark).count();
    if n > 1 { n } else { 0 }
}

/// Where a word without letters divides around its doubled ellipses and
/// dashes. Nothing for a word that is one of them.
pub fn doubled_cuts(word: &[u16]) -> Vec<usize> {
    let mut cuts = vec![];
    if !is_letterless_u16(word) {
        return cuts;
    }
    let mut at = 0;
    while at < word.len() {
        let n = doubled(&word[at..]);
        if n > 0 {
            cuts.extend([at, at + n]);
        }
        at += n.max(1);
    }
    cuts.retain(|&c| c > 0 && c < word.len());
    cuts.dedup();
    cuts
}

/// A lookup for neutral pieces of one paragraph or isolate. The last
/// gap between strong letters is retained for each bidi parity. Request
/// the pieces in source order for a linear scan with constant space.
pub struct ScriptResolver<'a> {
    paragraph: &'a [u16],
    fallback: u8,
    han_marks: bool,
    gaps: [Gap; 2],
}

#[derive(Default, Clone, Copy)]
struct Gap {
    start: usize,
    end: usize,
    script: u8,
}

impl<'a> ScriptResolver<'a> {
    /// Share the input and keep the fallback fixed for its lifetime.
    pub fn new(paragraph: &'a [u16], fallback: u8) -> Self {
        Self {
            paragraph,
            fallback: fallback & !HAN_MARKS,
            han_marks: fallback & HAN_MARKS != 0,
            gaps: [Gap::default(); 2],
        }
    }

    /// Resolve a verified letterless piece at UTF-16 scalar boundaries.
    /// Odd levels consider only strong RTL letters. A letter of an
    /// unsupported script stops the search without selecting a context.
    pub fn resolve(&mut self, start: usize, end: usize, odd: bool) -> u8 {
        if start >= end
            || end > self.paragraph.len()
            || (0xdc00..=0xdfff).contains(&self.paragraph[start])
            || (0xd800..=0xdbff).contains(&self.paragraph[end - 1])
        {
            return SC_NONE;
        }
        if self.han_marks && !odd && doubled(&self.paragraph[start..end]) == end - start {
            return SC_HANI;
        }
        let gap = &mut self.gaps[usize::from(odd)];
        if start >= gap.start && end <= gap.end {
            return gap.script;
        }
        let relevant = |c: char| {
            if odd && !matches!(class_code(u32::from(c)), R | AL) {
                return None;
            }
            let sc = script(c);
            (sc != SC_NONE).then_some(sc)
        };
        let mut left = start;
        let mut right = end;
        let mut found = None;
        while left > 0 {
            let mut at = left - 1;
            if (0xdc00..=0xdfff).contains(&self.paragraph[at]) {
                if at == 0 || !(0xd800..=0xdbff).contains(&self.paragraph[at - 1]) {
                    return SC_NONE;
                }
                at -= 1;
            }
            let Some(Ok(c)) = char::decode_utf16(self.paragraph[at..left].iter().copied()).next() else {
                return SC_NONE;
            };
            found = relevant(c);
            if found.is_some() {
                break;
            }
            left = at;
        }
        // A preceding letter wins throughout this gap. When it is
        // absent, every word in the gap sees the same following letter.
        for scalar in char::decode_utf16(self.paragraph[end..].iter().copied()) {
            let Ok(c) = scalar else {
                found = found.or(Some(OTHER));
                break;
            };
            if let Some(s) = relevant(c) {
                found = found.or(Some(s));
                break;
            }
            right += c.len_utf16();
        }
        let selected = found.unwrap_or(self.fallback);
        let script =
            if selected == OTHER || (odd && !matches!(selected, SC_ARAB | SC_HEBR)) { SC_NONE } else { selected };
        *gap = Gap { start: left, end: right, script };
        script
    }
}

/// One-off lookup for a letterless piece in its surrounding text.
/// Use [ScriptResolver] when visiting more than one piece.
pub fn resolve_script_context(paragraph: &[u16], start: usize, end: usize, odd: bool, fallback: u8) -> u8 {
    ScriptResolver::new(paragraph, fallback).resolve(start, end, odd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ops::Range;

    // Independent scalar scan. Include scripts outside the supported
    // set and vary the query order to exercise reuse across both sides.
    fn expected(text: &str, word: Range<usize>, odd: bool, fallback: u8) -> u8 {
        let eligible = |&c: &char| !odd || matches!(class_code(u32::from(c)), R | AL);
        let neighbours = text[..word.start].chars().rev().chain(text[word.end..].chars());
        let near = neighbours.filter(eligible).map(script).find(|s| *s != SC_NONE).unwrap_or(fallback);
        if near == OTHER || (odd && !matches!(near, SC_ARAB | SC_HEBR)) { SC_NONE } else { near }
    }

    #[test]
    fn doubled_marks_stand_alone_only_in_han_paragraphs() {
        let cuts = |s: &str| doubled_cuts(&s.encode_utf16().collect::<Vec<_>>());
        assert_eq!(cuts("」……。"), [1, 3]);
        assert_eq!(cuts("——"), [0; 0]);
        assert_eq!(cuts("…。"), [0; 0]);
        assert_eq!(cuts("a——b"), [0; 0]);
        for (mark, fallback, expected) in [
            ("……", SC_NONE | HAN_MARKS, SC_HANI),
            ("……", SC_NONE, SC_NONE),
            ("…", SC_NONE | HAN_MARKS, SC_NONE),
            ("—…", SC_NONE | HAN_MARKS, SC_NONE),
        ] {
            let raw: Vec<_> = mark.encode_utf16().collect();
            assert_eq!(ScriptResolver::new(&raw, fallback).resolve(0, raw.len(), false), expected, "{mark}");
        }
    }

    #[test]
    fn word_fragments_take_the_first_script_only_if_it_is_supported() {
        for (text, expected) in [
            ("Book", SC_NONE),
            ("4.0", SC_NONE),
            ("A\u{301}", SC_NONE),
            ("4.0-Book", SC_LATN),
            ("Δ4.0", SC_GREK),
            ("־ספר-4", SC_HEBR),
            ("نص 4", SC_ARAB),
            ("10.Ч", SC_CYRL),
            ("4.漢A", SC_NONE),
            ("𐐀-ABC", SC_NONE),
        ] {
            assert_eq!(word_piece_script_u16(&text.encode_utf16().collect::<Vec<_>>()), expected, "{text}");
        }
        assert_eq!(word_piece_script_u16(&[65, 45, 0xdc00]), SC_NONE);
    }

    #[test]
    fn neutral_parts_take_the_nearest_preceding_script_in_the_word() {
        let word: Vec<_> = "2-A-3-Δ-4-漢-5-А-6".encode_utf16().collect();
        let initial = word_piece_script_u16(&word);
        assert_eq!(initial, SC_LATN);
        for (range, expected) in [
            (0..2, SC_LATN),
            (2..4, SC_NONE),
            (4..6, SC_LATN),
            (8..10, SC_GREK),
            (12..14, SC_NONE),
            (16..17, SC_CYRL),
            (15..15, SC_NONE),
            (16..18, SC_NONE),
        ] {
            assert_eq!(piece_script_u16(&word, range.clone(), initial), expected, "{range:?}");
            assert_eq!(piece_script_u16(&word, range, SC_NONE), SC_NONE);
        }
    }

    #[test]
    fn reusing_a_gap_preserves_the_nearest_eligible_script_in_any_order() {
        let words = ["", "Latin", "नदी", "𐐀", "𞸀", "ζ", "א", "ع", "ܟ", "ק", "б", "🔖", "–", "ـ"];
        for i in 0..words.len() {
            let mut text = String::new();
            for w in words.iter().cycle().skip(i).take(words.len()) {
                text.push_str(" 4 . 7 ");
                text.push_str(w);
            }
            text.push_str(" 4 . 7");
            let units = text.encode_utf16().collect::<Vec<_>>();
            let positions = text
                .match_indices(['4', '.', '7'])
                .map(|(i, _)| (i, text[..i].encode_utf16().count()))
                .collect::<Vec<_>>();
            for fallback in [SC_NONE, SC_LATN, SC_HEBR] {
                let mut resolver = ScriptResolver::new(&units, fallback);
                for &(byte, at) in positions.iter().chain(positions.iter().rev()).chain(positions.iter().step_by(5)) {
                    for odd in [false, true] {
                        assert_eq!(
                            resolver.resolve(at, at + 1, odd),
                            expected(&text, byte..byte + 1, odd, fallback),
                            "{text:?} {byte} {odd}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn incomplete_surrogates_stop_a_search_and_malformed_ranges_are_rejected() {
        let raw = [0xd800, 0x20, 0x34, 0x20, 0xdc00];
        let mut r = ScriptResolver::new(&raw, SC_LATN);
        for (start, end) in [(2, 3), (3, 3), (4, 1), (4, usize::MAX), (usize::MAX, 0)] {
            assert_eq!(r.resolve(start, end, false), SC_NONE);
        }
        let units = "A 🔖 7".encode_utf16().collect::<Vec<_>>();
        let mut r = ScriptResolver::new(&units, SC_GREK);
        assert_eq!(r.resolve(5, 6, false), SC_LATN);
        assert_eq!(r.resolve(2, 3, false), SC_NONE);
        assert_eq!(r.resolve(3, 4, false), SC_NONE);
        assert_eq!(r.resolve(2, 4, false), SC_LATN);
        let raw = [0x41, 0xdc00, 0x34];
        assert_eq!(resolve_script_context(&raw, 2, 3, false, SC_LATN), SC_NONE);
        let raw = [0x41, 0x20, 0x34, 0x20, 0xdc00];
        let mut r = ScriptResolver::new(&raw, SC_NONE);
        assert_eq!(r.resolve(2, 3, false), SC_LATN);
        assert_eq!(r.resolve(2, 3, true), SC_NONE);
    }

    #[test]
    fn a_single_query_covers_the_entire_gap_but_stops_before_the_next_script() {
        let raw = "A 1 2 3 4 5 6 7 8 9 0 ב 4".encode_utf16().collect::<Vec<_>>();
        let mut r = ScriptResolver::new(&raw, SC_NONE);
        assert_eq!(r.resolve(4, 5, false), SC_LATN);
        assert_eq!(r.resolve(4, 5, true), SC_HEBR);
        assert_eq!((r.gaps[0].start, r.gaps[0].end), (1, 22));
        assert_eq!((r.gaps[1].start, r.gaps[1].end), (0, 22));
        assert_eq!(r.resolve(24, 25, false), SC_HEBR);
        assert_eq!(r.resolve(2, 3, false), SC_LATN);
    }
}
