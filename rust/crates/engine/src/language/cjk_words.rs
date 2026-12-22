//! Minimum-cost Chinese and Japanese word hints used in comic lettering.
//! The table borrows read-only bytes generated from the ICU 78.3 word
//! costs. See data/CJ_WORDS_LICENSE.txt and migration/comics/pack-words.py.
//! No locale data is obtained from the host.
use crate::Offset;
use std::cmp::Ordering;
use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfkc_quick};
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

const TABLE: &[u8] = include_bytes!("../../data/cj-words.bin");
const UNKNOWN: u64 = 255;
const KATAKANA: [u64; 9] = [8192, 984, 408, 240, 204, 252, 300, 372, 480];

fn offset(i: usize) -> usize {
    u32::from_le_bytes(TABLE[i..i + 4].try_into().unwrap()) as usize
}

// Each entry holds the one-character cost and a sequence of fixed-width
// groups sorted by suffix length. Supplementary characters always use
// the unknown-character cost in this version of the dictionary.
fn entry(c: char) -> &'static [u8] {
    let n = c as usize;
    if n > 0xffff {
        return &[];
    }
    let page = offset((n >> 8) * 4);
    if page == 0 {
        return &[];
    }
    let i = page + 4 * (n & 255);
    &TABLE[offset(i)..offset(i + 4)]
}

#[derive(Clone, Copy)]
struct Unit {
    ch: char,
    end: Offset,
}

fn cost(records: &[u8], word: &[Unit]) -> Option<u64> {
    let stride = word.len() * 2 + 1;
    let (mut lo, mut hi) = (0, records.len() / stride);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let row = &records[mid * stride..(mid + 1) * stride];
        let cmp = row
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u32::from(u16::from_be_bytes(pair)))
            .cmp(word.iter().map(|u| u.ch as u32));
        match cmp {
            Ordering::Less => lo = mid + 1,
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(u64::from(row[stride - 1])),
        }
    }
    None
}

fn katakana(ch: char) -> bool {
    matches!(ch,'ァ'..='ヺ'|'ー'..='ヾ'|'ｦ'..='ﾟ')
}
fn dictionary(ch: char) -> bool {
    matches!(ch.script(), Script::Han | Script::Hiragana | Script::Katakana) || matches!(ch, 'ー' | 'ｰ' | 'ﾞ' | 'ﾟ')
}

/// The end of one lexical segment, including punctuation and whitespace.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WordEnd {
    /// Exclusive position in the original UTF-8 and UTF-16 text.
    pub end: Offset,
    /// Whether this segment is word-like for interior break penalties.
    pub word: bool,
}

#[derive(Clone, Copy)]
struct Path {
    cost: u64,
    previous: usize,
}

/// Reusable scratch space for comic word hints. The immutable lexicon
/// is shared by all instances. The returned offsets always refer to
/// the caller's text, even when dictionary matching requires NFKC.
#[derive(Default)]
pub struct CjkWords {
    units: Vec<Unit>,
    paths: Vec<Path>,
    ends: Vec<WordEnd>,
}

impl CjkWords {
    /// Segment Chinese and Japanese runs for comic word hinting. Other
    /// scripts use Unicode word boundaries. This does not select ordinary
    /// paragraph line breaks or perform language-specific hyphenation.
    pub fn segment(&mut self, text: &str) -> &[WordEnd] {
        self.ends.clear();
        let mut at = Offset::ZERO;
        let mut start = 0;
        let mut state = false;
        for (byte, c) in text.char_indices() {
            let cj = dictionary(c);
            if cj != state {
                if state {
                    self.run(&text[start..byte], &mut at);
                } else {
                    self.between(text, start, byte, &mut at);
                }
                start = byte;
                state = cj;
            }
        }
        if state {
            self.run(&text[start..], &mut at);
        } else {
            self.between(text, start, text.len(), &mut at);
        }
        &self.ends
    }

    fn between(&mut self, text: &str, start: usize, end: usize, at: &mut Offset) {
        use GeneralCategory::*;
        let mut s = &text[start..end];
        // Extenders stay with the preceding word. Dictionary lookup
        // restarts on the far side of the mark. The Unicode Katakana
        // rule can join the two edge pieces across that gap.
        if start > 0
            && let Some(previous) = self.ends.last_mut()
        {
            let mark = |c: char| {
                matches!(c.general_category(), NonspacingMark | SpacingMark | EnclosingMark | Format)
                    || matches!(c, '゛' | '゜')
            };
            let rest = s.trim_start_matches(mark);
            let attached = &s[..s.len() - rest.len()];
            if !attached.is_empty() {
                *at = *at + Offset::len_of(attached);
                previous.end = *at;
                if rest.is_empty()
                    && end < text.len()
                    && (attached.ends_with(['゛', '゜'])
                        || text[..start].chars().next_back().is_some_and(katakana)
                            && text[end..].chars().next().is_some_and(katakana))
                {
                    self.ends.pop();
                }
            }
            s = rest;
        }
        for part in s.split_word_bounds() {
            *at = *at + Offset::len_of(part);
            let word = part
                .chars()
                .any(|c| c.is_alphabetic() || c.general_category() == DecimalNumber || matches!(c, '゛' | '゜'));
            self.ends.push(WordEnd { end: *at, word });
        }
    }

    fn run(&mut self, s: &str, at: &mut Offset) {
        self.units.clear();
        if is_nfkc_quick(s.chars()) == IsNormalized::Yes {
            self.units.extend(s.chars().map(|ch| {
                *at = *at + Offset { utf8: ch.len_utf8(), utf16: ch.len_utf16() };
                Unit { ch, end: *at }
            }));
        } else {
            // Multiple normalized characters can describe a single
            // original cluster. Retain the original boundary only once.
            for cluster in s.graphemes(true) {
                *at = *at + Offset::len_of(cluster);
                self.units.extend(cluster.nfkc().map(|ch| Unit { ch, end: *at }));
            }
        }
        self.divide();
    }

    fn divide(&mut self) {
        let units = &self.units;
        self.paths.clear();
        self.paths.resize(units.len() + 1, Path { cost: u64::MAX, previous: 0 });
        self.paths[0].cost = 0;
        let mut kana = false;
        for (i, u) in units.iter().enumerate() {
            let start = self.paths[i].cost;
            let mut visit = |length: usize, weight: u64| {
                let p = &mut self.paths[i + length];
                // Preserve the first (longer final word) path on a tie.
                if start + weight < p.cost {
                    *p = Path { cost: start + weight, previous: i };
                }
            };
            let mut data = entry(u.ch);
            if let Some((&one, rest)) = data.split_first() {
                visit(1, u64::from(one));
                data = rest;
                while !data.is_empty() {
                    let length = usize::from(data[0]);
                    if length > units.len() - i {
                        break;
                    }
                    let count = usize::from(u16::from_le_bytes([data[1], data[2]]));
                    let (records, rest) = data[3..].split_at(count * (2 * length - 1));
                    if let Some(value) = cost(records, &units[i + 1..i + length]) {
                        visit(length, value);
                    }
                    data = rest;
                }
            } else {
                visit(1, UNKNOWN);
            }
            let now = katakana(u.ch);
            if now && !kana {
                let len = units[i..].iter().take(20).take_while(|u| katakana(u.ch)).count();
                if len < 20 {
                    visit(len, KATAKANA.get(len).copied().unwrap_or(KATAKANA[0]));
                }
            }
            kana = now;
        }
        let base = self.ends.len();
        let mut end = units.len();
        while end > 0 {
            let at = units[end - 1].end;
            if self.ends.last().is_none_or(|v| v.end != at) {
                self.ends.push(WordEnd { end: at, word: true });
            }
            end = self.paths[end].previous;
        }
        self.ends[base..].reverse();
    }
}
