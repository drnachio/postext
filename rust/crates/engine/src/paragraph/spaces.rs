//! Word spaces a line should not end at (`bodyText.citationBreaks`,
//! `operatorBreaks` and `wordTies`): those before and inside a numbered
//! citation, those around an operator and those between words the language
//! keeps together. They stretch with the others, but a break
//! there costs demerits.
use super::ties::{Language, Tie};
use crate::utf16::Utf16 as _;
use serde_json::Value;
use std::collections::BTreeMap;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

const SPACE: u16 = 0x20;
const OPERATORS: &str = "=<>≤≥±×≈≠÷−+·→";

/// What keeps a line from ending at a space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    Citation,
    Operator,
    Tie { strict: bool },
}

/// A space that belongs inside a line.
#[derive(Clone, Debug, PartialEq)]
struct Held {
    space: u32,
    hold: Hold,
    /// The citation, the sign or the two words, in units of the text.
    words: std::ops::Range<usize>,
}

/// Demerits of a break at each kind of space. Zero leaves it free.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Costs {
    citations: f64,
    operators: f64,
    /// A strict tie costs this much, a soft one half.
    ties: f64,
    language: Option<Language>,
    /// What a tie costs in a passage whose language has them, in a
    /// document whose own has none.
    passage: f64,
}

impl Costs {
    pub fn read(body: &Value) -> Self {
        let cost = |rule: &str, cost: &str| {
            if body[rule] == "avoid" { body[cost].as_f64().unwrap_or(10_000.).max(0.) } else { 0. }
        };
        let language = body["wordTieLanguage"].as_str().and_then(Language::of);
        let penalty = body["wordTiePenalty"].as_f64().unwrap_or(50_000.).max(0.);
        Self {
            citations: cost("citationBreaks", "citationBreakPenalty"),
            operators: cost("operatorBreaks", "operatorBreakPenalty"),
            ties: if body["wordTies"] == "avoid" { penalty } else { 0. },
            language,
            passage: if language.is_none() { penalty } else { 0. },
        }
    }

    /// The rules whose broken spaces the author wants to know of.
    pub fn reported(body: &Value) -> Self {
        let cost = |rule: &str| if body[rule] == "allow" { 0. } else { 1. };
        Self {
            citations: cost("citationBreaks"),
            operators: cost("operatorBreaks"),
            ties: cost("wordTies"),
            language: body["wordTieLanguage"].as_str().and_then(Language::of),
            passage: 0.,
        }
    }

    /// The same rules after words in another language.
    pub fn passage(&mut self, tag: &str) {
        if self.ties() {
            self.language = Language::of(tag);
        }
    }

    /// What a break between these two lines parts, whether the second line
    /// opens with it, and its text.
    pub fn between(&self, before: &str, after: &str) -> Option<(Hold, bool, String)> {
        let space = |c: char| c.is_whitespace() || c == '\u{feff}';
        let (head, tail) = (before.trim_end_matches(space), after.trim_start_matches(space));
        if head.is_empty() || tail.is_empty() || head.ends_with(['-', '\u{ad}', '\u{2010}']) {
            return None;
        }
        let text: Vec<u16> = format!("{head} {tail}").encode_utf16().collect();
        let at = head.utf16_len();
        let held = self.held(&text, &[]).into_iter().find(|h| h.space as usize == at)?;
        let start = held.hold != Hold::Operator || held.words.start > at;
        Some((held.hold, start, String::from_utf16_lossy(&text[held.words])))
    }

    pub fn any(&self) -> bool {
        self.citations > 0. || self.operators > 0. || self.ties()
    }

    fn ties(&self) -> bool {
        self.ties > 0. && self.language.is_some()
    }

    /// The same costs in a passage in another language.
    pub fn speak(&mut self, tag: &str) {
        self.language = Language::of(tag);
        if self.language.is_some() && self.passage > 0. {
            self.ties = self.passage;
        }
    }

    /// Position and cost of the ruled spaces of a text, in order. A run
    /// that names its language takes the ties of that language.
    pub fn spaces(&self, text: &[u16], runs: &[(std::ops::Range<usize>, Option<Language>)]) -> Vec<(u32, f64)> {
        let cost = |hold| match hold {
            Hold::Citation => self.citations,
            Hold::Operator => self.operators,
            Hold::Tie { strict: true } => self.ties,
            Hold::Tie { strict: false } => self.ties / 2.,
        };
        let mut out: Vec<_> = self.held(text, runs).into_iter().map(|h| (h.space, cost(h.hold))).collect();
        out.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
        out.dedup_by_key(|s| s.0);
        out
    }

    /// The spaces under each rule: those of citations, of signs and of ties.
    fn held(&self, text: &[u16], runs: &[(std::ops::Range<usize>, Option<Language>)]) -> Vec<Held> {
        let mut out = vec![];
        if self.citations > 0. {
            let mut at = 0;
            while let Some(space) = find(text, at) {
                at = space + 1;
                let opens = matches!(text.get(at), Some(0x28 | 0x5b)) && ends_word(&text[..space]);
                let Some(end) = opens.then(|| citation_end(text, at)).flatten() else { continue };
                if own_breaks(text, space, end) {
                    let inner = (at..end).filter(|&i| text[i] == SPACE);
                    let held = |i| Held { space: i as u32, hold: Hold::Citation, words: at..end };
                    out.extend([space].into_iter().chain(inner).map(held));
                }
                at = end;
            }
        }
        if self.operators > 0. {
            let mut at = 0;
            while let Some(space) = find(text, at) {
                at = space + 1;
                let set_off = space > 0
                    && !blank(text[space - 1])
                    && text.get(at).is_some_and(|&u| OPERATORS.chars().any(|c| c as u32 == u32::from(u)))
                    && text.get(at + 1) == Some(&SPACE)
                    && text.get(at + 2).is_some_and(|&u| !blank(u));
                if set_off {
                    if own_breaks(text, space, space + 3) {
                        let held = |i| Held { space: i as u32, hold: Hold::Operator, words: at..at + 1 };
                        out.extend([space, space + 2].map(held));
                    }
                    at = space + 3;
                }
            }
        }
        if self.ties() {
            let at = |space: u32| {
                let space = space as usize;
                let run = runs.get(runs.partition_point(|(r, _)| r.end <= space));
                run.filter(|(r, _)| r.start <= space).map_or(self.language, |r| r.1)
            };
            let mut languages = vec![self.language];
            for (_, language) in runs {
                if !languages.contains(language) {
                    languages.push(*language);
                }
            }
            for language in languages.into_iter().flatten() {
                let ties = language.ties(text).into_iter().filter(|t| at(t.space) == Some(language));
                out.extend(ties.map(|Tie { space, words, strict }| Held { space, hold: Hold::Tie { strict }, words }));
            }
        }
        out
    }
}

/// Whether a text has any of the spaces its style rules.
pub(super) fn ruled(text: &str, style: &crate::ParagraphStyle) -> bool {
    !style.writing.vertical() && !style.spaces.spaces(&text.encode_utf16().collect::<Vec<_>>(), &[]).is_empty()
}

fn find(text: &[u16], from: usize) -> Option<usize> {
    text.get(from..)?.iter().position(|&u| u == SPACE).map(|i| from + i)
}

fn blank(unit: u16) -> bool {
    char::from_u32(unit.into()).is_some_and(|c| c.is_whitespace() || c == '\u{feff}')
}

/// A citation follows a word or the mark that closes one. After a number,
/// as in "2016 (3)", the parenthesis holds an issue.
fn ends_word(before: &[u16]) -> bool {
    let tail = &before[before.len().saturating_sub(2)..];
    char::decode_utf16(tail.iter().copied()).last().and_then(Result::ok).is_some_and(|c| {
        ".,;:!?»”’)]".contains(c)
            || matches!(c.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Mark)
    })
}

/// Whether the words from the space before `from` to the one after `to`
/// are in a script that breaks lines by the rules of word spaces.
fn own_breaks(text: &[u16], from: usize, to: usize) -> bool {
    use Script::*;
    let start = text[..from].iter().rposition(|&u| u == SPACE).map_or(0, |i| i + 1);
    let end = find(text, to).unwrap_or(text.len());
    char::decode_utf16(text[start..end].iter().copied()).flatten().all(|c| {
        c.is_ascii()
            || !matches!(
                c.script(),
                Arabic
                    | Hebrew
                    | Syriac
                    | Thaana
                    | Han
                    | Hiragana
                    | Katakana
                    | Hangul
                    | Thai
                    | Lao
                    | Khmer
                    | Myanmar
                    | Tibetan
            )
    })
}

/// End of the numbered citation whose bracket is at `open`: "[12, 14]",
/// "(12–15)" or "[3a, p. 12]". Every unit is read a bounded number of
/// times, however long a list that never closes.
fn citation_end(text: &[u16], open: usize) -> Option<usize> {
    let closes = |i: usize| matches!(text.get(i), Some(0x29 | 0x5d));
    let number = |from: usize| {
        let digits = text[from..].iter().take_while(|u| (0x30..=0x39).contains(*u)).count();
        let end = from + digits;
        (digits > 0).then(|| end + usize::from(text.get(end).is_some_and(|u| (0x61..=0x7a).contains(u))))
    };
    let skip = |from: usize| from + text[from..].iter().take_while(|u| blank(**u)).count();
    let mut end = number(open + 1)?;
    let mut ends = vec![end];
    loop {
        let separator = skip(end);
        if !matches!(text.get(separator), Some(0x2c | 0x3b | 0x2013 | 0x2d)) {
            break;
        }
        let Some(next) = number(skip(separator + 1)) else { break };
        end = next;
        ends.push(end);
    }
    if closes(end) {
        return Some(end + 1);
    }
    let mut known = BTreeMap::new();
    let mut word = |from: usize| {
        let mut end = from;
        while end < text.len() && !closes(end) && !blank(text[end]) {
            if let Some(&found) = known.get(&end) {
                end = found;
                break;
            }
            end += 1;
        }
        known.insert(from, end);
        end
    };
    // A locator after a comma has one word or two joined by a fixed space.
    ends.iter().rev().filter(|&&at| text.get(at) == Some(&0x2c)).find_map(|&at| {
        let first = skip(at + 1);
        let end = word(first);
        if end == first {
            return None;
        }
        if closes(end) {
            return Some(end + 1);
        }
        let second = (text.get(end) == Some(&0xa0)).then_some(end + 1)?;
        let end = word(second);
        (end > second && closes(end)).then_some(end + 1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ruled(text: &str) -> Vec<u32> {
        let costs = Costs { citations: 1., operators: 1., ..Costs::default() };
        costs.spaces(&text.encode_utf16().collect::<Vec<_>>(), &[]).into_iter().map(|s| s.0).collect()
    }

    #[test]
    fn spaces_of_citations_and_operators() {
        assert_eq!(ruled("authors [12, 14] say"), [7, 12]);
        assert_eq!(ruled("authors, (3a–5; 7) say"), [8, 15]);
        assert_eq!(ruled("as [3, p.\u{a0}12] said"), [2, 6]);
        assert_eq!(ruled("with p < 0.05 and 3 × 4"), [6, 8, 19, 21]);
        for free in ["in 2016 (3) and", "the word [see] or", "a [12, and more", "a - b", "a =  b", "= b"] {
            assert!(ruled(free).is_empty(), "{free}");
        }
        let costs = Costs { citations: 1., operators: 1., ..Costs::default() };
        let between = |a, b| costs.between(a, b).map(|(_, start, text)| (start, text));
        assert_eq!(between("of the third [7, ", "9] and"), Some((true, "[7, 9]".into())));
        assert_eq!(between("p <", "0.05"), Some((false, "<".into())));
        assert_eq!(between("p", "< 0.05"), Some((true, "<".into())));
        assert_eq!(between("of the third-", "[7] and"), None);
        assert!(ruled("كلمة [12] كلمة").is_empty());
        let long = format!("a [{}", "1, ".repeat(20_000));
        assert!(ruled(&long).is_empty());
    }
}
