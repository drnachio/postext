//! Rows of a text whose words are wider than its box.
use super::{Label, breaking};
use crate::utf16::Utf16 as _;
use crate::{Composer, ParagraphStyle, Result, WordDivision};
use postext_measure::rich::tokenize::joins_letters;
use unicode_segmentation::UnicodeSegmentation;

/// A row of a title: where it starts, its text and how it parts a word.
type CutRow = (usize, String, Option<WordDivision>);

const NO_BREAK: [char; 4] = ['\u{a0}', '\u{2007}', '\u{202f}', '\u{feff}'];

/// The part of a very long word whose syllables are looked for at once.
const NEAR: usize = 1024;

/// A syllable where a row ends: its words with their hyphen, and where the
/// next row goes on.
type Syllable = (String, usize);

impl Label {
    /// Rows of a text, each with its place, where a row has the width that
    /// its number tells. A word wider than its row starts one of its own and
    /// is cut at a no-break space, at a syllable or where the row ends. A
    /// hyphen, a dash or a slash of the word itself is no place to cut. With
    /// `fill`, a row takes the syllables of the next word that it has room for.
    pub(in crate::layout) fn cut(
        &self,
        worker: &mut Composer,
        style: &ParagraphStyle,
        text: &str,
        at: usize,
        width: impl Fn(usize) -> f64,
        fill: bool,
    ) -> Result<Vec<CutRow>> {
        let listed = worker.listed_words(text)?;
        let units = |byte: usize| text[..byte].utf16_len();
        let fits = |worker: &mut Composer, row: usize, from: usize, words: &str| -> Result<bool> {
            let width = width(row);
            Ok(self.measured(worker, style, words, at + units(from), width, None)?.natural <= width)
        };
        let mut rows = Vec::new();
        let (mut begin, mut word) = (0, 0);
        while word < text.len() {
            let start = word + text[word..].find(|c| !breaking(c)).unwrap_or(text.len() - word);
            let end = start + text[start..].find(breaking).unwrap_or(text.len() - start);
            let end = listed.get(listed.partition_point(|&at| at <= start)).map_or(end, |&at| end.min(at));
            // Joined letters are never parted.
            let joined = text[start..end].chars().any(joins_letters);
            if start > begin && !fits(worker, rows.len(), begin, &text[begin..end])? {
                let row = rows.len();
                let whole = fill && !joined && !text[start..end].contains('\u{ad}');
                let found = if whole {
                    syllable(worker, style, text, (begin, start, end), |w, words| fits(w, row, begin, words))?
                } else {
                    None
                };
                if let Some((words, stop)) = found {
                    rows.push((units(begin), words, None));
                    begin = stop;
                } else {
                    if !text[begin..start].trim().is_empty() {
                        rows.push((units(begin), text[begin..start].to_owned(), None));
                    }
                    begin = start;
                }
            }
            while !fits(worker, rows.len(), begin, &text[begin..end])? {
                let row = rows.len();
                if let Some((stop, next)) = tied(&text[begin..end], |head| fits(worker, row, begin, head))? {
                    rows.push((units(begin), text[begin..begin + stop].to_owned(), None));
                    begin += next;
                    continue;
                }
                if joined {
                    break;
                }
                if style.hyphenate
                    && let Some((words, stop)) =
                        syllable(worker, style, text, (begin, begin, end), |w, words| fits(w, row, begin, words))?
                {
                    rows.push((units(begin), words, Some(WordDivision::Syllable)));
                    begin = stop;
                    continue;
                }
                let stops: Vec<_> = text[begin..end].grapheme_indices(true).skip(1).map(|(i, _)| begin + i).collect();
                // Look near the start first: a row holds a small part of a
                // very long word.
                let (mut low, mut high) = (0, stops.len().min(32));
                while high < stops.len() && fits(worker, row, begin, &text[begin..stops[high - 1]])? {
                    (low, high) = (high, high.saturating_mul(2).min(stops.len()));
                }
                while low < high {
                    let middle = (low + high).div_ceil(2);
                    if fits(worker, row, begin, &text[begin..stops[middle - 1]])? {
                        low = middle
                    } else {
                        high = middle - 1
                    }
                }
                let Some(&stop) = stops.get(low.max(1) - 1) else { break };
                rows.push((units(begin), text[begin..stop].to_owned(), Some(WordDivision::Character)));
                begin = stop;
            }
            word = end;
        }
        rows.push((units(begin), text[begin..].to_owned(), None));
        Ok(rows)
    }
}

/// The last no-break space of a word that leaves a head that fits: where the
/// head ends, and where the rest starts.
fn tied(word: &str, mut fits: impl FnMut(&str) -> Result<bool>) -> Result<Option<(usize, usize)>> {
    for (at, space) in word.rmatch_indices(NO_BREAK) {
        let next = at + space.len();
        if at > 0 && next < word.len() && !word[..at].ends_with(NO_BREAK) && fits(&word[..at])? {
            return Ok(Some((at, next)));
        }
    }
    Ok(None)
}

/// The last syllable of the word `start..end` that a row from `begin` on has
/// room for. A word that the rules of the document keep whole is divided as
/// its dictionary says when nothing else fits.
fn syllable(
    worker: &mut Composer,
    style: &ParagraphStyle,
    text: &str,
    (begin, start, end): (usize, usize, usize),
    mut fits: impl FnMut(&mut Composer, &str) -> Result<bool>,
) -> Result<Option<Syllable>> {
    let mut near = end.min(start + NEAR);
    while !text.is_char_boundary(near) {
        near -= 1;
    }
    // The rest of a word forgets the soft hyphens that its author typed.
    let first = text[..start].chars().next_back().is_none_or(breaking);
    let ruled = begin == start && style.rules.has_overrides();
    for rules in [true, false].into_iter().take(1 + usize::from(ruled)) {
        let mut best = None;
        for (stop, next) in worker.syllables(&text[start..near], style, (rules, first))? {
            let mut words = text[begin..start + stop].replace('\u{ad}', "");
            // The hyphen takes the place of the dot of `l·l`.
            if words.ends_with("l·") || words.ends_with("L·") {
                words.pop();
            }
            words.push('-');
            if !fits(worker, &words)? {
                break;
            }
            best = Some((words, start + next));
        }
        if best.is_some() {
            return Ok(best);
        }
    }
    Ok(None)
}
