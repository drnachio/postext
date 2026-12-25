//! Lines in a row that end, or start, on the same word or characters
//! (`bodyText.stacks`). The breaker weighs each pair of lines by the edges
//! the text would give them at every break.
use super::input::Input;
use postext_measure::rich::{Edges, Part, Rules};
use serde_json::Value;
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

/// Characters two lines share to stack, and what one costs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stacks {
    characters: usize,
    demerits: f64,
}

impl Stacks {
    pub fn read(body: &Value) -> Option<Self> {
        let demerits = body["stackPenalty"].as_f64().unwrap_or(3000.);
        let characters = body["stackMinCharacters"].as_f64().unwrap_or(3.).round().max(1.) as usize;
        (body["stacks"] == "avoid" && demerits > 0.).then_some(Self { characters, demerits })
    }
}

/// Stands for an object without letters. An edge that reaches one is not
/// compared.
pub(crate) const OPAQUE: char = '\u{fffc}';
const JOINT: char = '\u{200b}';
/// Stands for a note call, which the eye passes over.
pub(crate) const SOFT: char = '\u{ad}';
/// A longer word is none the eye catches.
const LONGEST: usize = 48;
/// The longest word, with the marks and spaces around it.
const WINDOW: usize = 96;

/// One edge of a line: its word and its characters, with how far each
/// reaches into the line.
#[derive(Clone, Debug, Default)]
pub(super) struct Edge {
    word: String,
    characters: String,
    reach: (usize, usize),
}

impl Edge {
    pub fn stacks(&self, other: &Self) -> bool {
        !self.word.is_empty() && self.word == other.word
            || !self.characters.is_empty() && self.characters == other.characters
    }
}

fn separates(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{feff}' | JOINT)
}
/// Scripts that set no space between words have no word at an edge.
fn unspaced(c: char) -> bool {
    use Script::*;
    c >= '\u{e00}'
        && matches!(c.script(), Han | Hiragana | Katakana | Bopomofo | Thai | Lao | Khmer | Myanmar | Tibetan)
}
fn meaningful(c: char) -> bool {
    matches!(c.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Number)
}
fn mark(c: char) -> bool {
    !meaningful(c) && c != OPAQUE
}
/// Without case or accents, as the eye compares them.
fn fold(text: impl Iterator<Item = char>) -> String {
    let bare = text.nfd().filter(|c| c.general_category_group() != GeneralCategoryGroup::Mark);
    bare.nfc().collect::<String>().to_lowercase()
}

/// The edge a text gives to a line, read from its end or its start. A
/// clipped text goes on beyond the window.
fn edge(text: &[char], characters: usize, end: bool, clipped: bool) -> Edge {
    let n = text.len();
    let at = |k: usize| text[if end { n - 1 - k } else { k }];
    let part = |from: usize, to: usize| if end { &text[n - to..n - from] } else { &text[from..to] };
    let mut out = Edge::default();
    let mut k = 0;
    while k < n {
        let from = k + (k..n).take_while(|&i| separates(at(i))).count();
        k = from + (from..n).take_while(|&i| !separates(at(i))).count();
        let word = part(from, k);
        if k == from || word.contains(&OPAQUE) {
            break;
        }
        if !word.iter().copied().any(meaningful) {
            continue;
        }
        if !(clipped && k == n) && !word.iter().copied().any(unspaced) {
            let letters: Vec<char> = word.iter().copied().filter(|&c| c != SOFT).collect();
            let from = letters.iter().position(|&c| !mark(c)).unwrap_or(0);
            let to = letters.iter().rposition(|&c| !mark(c)).map_or(0, |i| i + 1);
            let bare = &letters[from.min(to)..to];
            if bare.len() <= LONGEST {
                out.word = fold(bare.iter().copied());
                out.reach.0 = if out.word.is_empty() { 0 } else { k };
            }
        }
        break;
    }
    // The characters start past the marks at the edge.
    let mut kept = Vec::with_capacity(characters);
    for k in 0..n {
        let c = at(k);
        if matches!(c, SOFT | JOINT) || kept.is_empty() && mark(c) {
            continue;
        }
        kept.push(c);
        if kept.len() == characters {
            if !kept.iter().any(|&c| c == OPAQUE || unspaced(c)) {
                if end {
                    kept.reverse();
                }
                out.characters = fold(kept.into_iter());
                out.reach.1 = k + 1;
            }
            break;
        }
    }
    out
}

/// What two lines in a row repeat at their start or their end, as the first
/// one has it, without the marks around it.
pub(crate) fn repeated(first: &[char], second: &[char], characters: usize, start: bool) -> Option<String> {
    let bare = |line: &[char]| line.len() - line.iter().rev().take_while(|&&c| separates(c)).count();
    let line = &first[..if start { first.len() } else { bare(first) }];
    let other = &second[..if start { second.len() } else { bare(second) }];
    let [a, b] = [line, other].map(|l| edge(l, characters, !start, false));
    if !a.stacks(&b) {
        return None;
    }
    let word = !a.word.is_empty() && a.word == b.word;
    let reach = if word { a.reach.0 } else { a.reach.1 };
    let reached = if start { &line[..reach] } else { &line[line.len() - reach..] };
    // The word ends where a space parts it from the rest of the line.
    let reached = match word {
        true if start => reached.rsplit(|&c| separates(c)).next()?,
        true => reached.split(|&c| separates(c)).next()?,
        false => reached,
    };
    let from = reached.iter().position(|&c| meaningful(c))?;
    let to = reached.iter().rposition(|&c| meaningful(c))? + 1;
    Some(reached[from..to].iter().filter(|c| !matches!(**c, SOFT | OPAQUE)).collect())
}

/// A word with one run of vowels at most. Its repetition is seen at once
/// and costs twice.
fn monosyllable(word: &str) -> bool {
    let vowels = match word.chars().next().map(|c| c.script()) {
        Some(Script::Latin) => "aeiouyæœø",
        Some(Script::Greek) => "αεηιουω",
        Some(Script::Cyrillic) => "аеёиоуыэюяіїєў",
        _ => return false,
    };
    let script = word.chars().next().unwrap().script();
    let mut runs = 0;
    let mut inside = false;
    word.chars().all(|c| c.script() == script) && {
        for c in word.chars() {
            let vowel = vowels.contains(c);
            runs += usize::from(vowel && !inside);
            inside = vowel;
        }
        runs <= 1
    }
}

/// The text of a paragraph as its lines would show it.
pub(super) struct Paragraph<'a> {
    pub stacks: Stacks,
    pub input: &'a Input,
}

impl std::fmt::Debug for Paragraph<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.stacks.fmt(f)
    }
}

impl Paragraph<'_> {
    fn push(&self, out: &mut Vec<char>, start: usize, end: usize) {
        if self.input.advances.binary_search_by_key(&(start as u32), |v| v.0).is_ok() {
            out.push(OPAQUE);
        } else if !self.input.calls.iter().any(|r| r.contains(&start)) {
            let units = self.input.units[start..end].iter().copied();
            out.extend(char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)));
        }
    }

    /// The end of a line made of these runs, each a space or not.
    pub fn line_end(&self, runs: impl Iterator<Item = (std::ops::Range<usize>, bool)>) -> Edge {
        let mut text = vec![];
        for (units, space) in runs {
            if space { text.push(' ') } else { self.push(&mut text, units.start, units.end) }
        }
        while text.last().is_some_and(|&c| c.is_whitespace() || c == '\u{feff}') {
            text.pop();
        }
        edge(&text, self.stacks.characters, true, false)
    }
}

impl Edges for Paragraph<'_> {
    fn write(&self, parts: &mut dyn Iterator<Item = Part>, rules: &mut Rules) {
        let mut text = vec![];
        rules.offset.clear();
        for part in parts {
            rules.offset.push(text.len() as u32);
            match part {
                Part::Text(start, end) => self.push(&mut text, start as usize, end as usize),
                Part::Space => text.push(' '),
                Part::End => text.push('\n'),
                Part::Nothing => (),
            }
        }
        rules.offset.push(text.len() as u32);
        rules.stack_demerits = Some(self.stacks.demerits);
        let (mut words, mut runs) = (HashMap::new(), HashMap::new());
        let mut ids = |e: Edge| {
            let next = (words.len() as u32 + 1) << 1;
            let word = match e.word.is_empty() {
                true => 0,
                false => {
                    let syllable = u32::from(monosyllable(&e.word));
                    *words.entry(e.word).or_insert(next | syllable)
                }
            };
            let next = runs.len() as u32 + 1;
            let characters = if e.characters.is_empty() { 0 } else { *runs.entry(e.characters).or_insert(next) };
            [word, characters, e.reach.0 as u32, e.reach.1 as u32]
        };
        let mut rows: [Vec<u32>; 8] = Default::default();
        let mut last: Option<(usize, [u32; 4], [u32; 4])> = None;
        for &at in &rules.offset {
            let at = at as usize;
            // Items without text share their edges.
            let (end, start) = match last {
                Some((same, end, start)) if same == at => (end, start),
                _ => {
                    let from = at.saturating_sub(WINDOW);
                    let end = if at > 0 && !unspaced(text[at - 1]) {
                        edge(&text[from..at], self.stacks.characters, true, from > 0)
                    } else {
                        Edge::default()
                    };
                    let to = text.len().min(at + WINDOW);
                    let start = if at < text.len() && !unspaced(text[at]) {
                        edge(&text[at..to], self.stacks.characters, false, to < text.len())
                    } else {
                        Edge::default()
                    };
                    (ids(end), ids(start))
                }
            };
            last = Some((at, end, start));
            for (row, value) in rows.iter_mut().zip(end.into_iter().chain(start)) {
                row.push(value);
            }
        }
        [
            rules.end_word,
            rules.end_chars,
            rules.end_word_reach,
            rules.end_chars_reach,
            rules.start_word,
            rules.start_chars,
            rules.start_word_reach,
            rules.start_chars_reach,
        ] = rows;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, end: bool) -> (String, String) {
        let e = edge(&text.chars().collect::<Vec<_>>(), 4, end, false);
        (e.word, e.characters)
    }

    #[test]
    fn edges_ignore_case_accents_and_marks() {
        assert_eq!(read("se puso el sol.", true), ("sol".into(), " sol".into()));
        assert_eq!(read("la Sól»,", true), ("sol".into(), " sol".into()));
        assert_eq!(read("— «El sol", false), ("el".into(), "el s".into()));
        assert_eq!(read("con \u{fffc}", true), Default::default());
        assert_eq!(read("de 東京", true).0, "");
        let repeated = |a: &str, b: &str, start| {
            repeated(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>(), 3, start)
        };
        assert_eq!(repeated("se puso el sol, ", "no hay sol", false).as_deref(), Some("sol"));
        assert_eq!(repeated("«Eso es", "eso no", true).as_deref(), Some("Eso"));
        assert_eq!(repeated("la canción", "una misión", false).as_deref(), Some("ión"));
        assert_eq!(repeated("un perro", "un gato", false), None);
        assert!(monosyllable("que") && monosyllable("на") && !monosyllable("casa") && !monosyllable("東"));
    }
}
