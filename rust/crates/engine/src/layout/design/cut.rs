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
    /// is cut at a no-break space, a written joint, a syllable or a grapheme.
    /// A word that fits on its own row stays whole, even at a hyphen. With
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
            let mut points = Breaks::new(text, start, end);
            // Joined letters are never parted.
            let joined = text[start..end].chars().any(joins_letters);
            if start > begin && !fits(worker, rows.len(), begin, &text[begin..end])? {
                let row = rows.len();
                let whole = fill && !joined && !text[start..end].contains('\u{ad}');
                let found = if whole {
                    points.syllable(worker, style, begin, |w, words| fits(w, row, begin, words))?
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
                    points = Breaks::new(text, begin, end);
                    continue;
                }
                if joined {
                    break;
                }
                if let Some(stop) = joint(&text[begin..end], style.slashes, |head| fits(worker, row, begin, head))? {
                    rows.push((units(begin), text[begin..begin + stop].to_owned(), None));
                    begin += stop;
                    points = Breaks::new(text, begin, end);
                    continue;
                }
                if style.hyphenate
                    && let Some((words, stop)) =
                        points.syllable(worker, style, begin, |w, words| fits(w, row, begin, words))?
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
                let Some(&limit) = stops.get(low.max(1) - 1) else { break };
                // The letters may just fit without their separator. Move the
                // last grapheme with it so it cannot start the next row.
                let stop =
                    if low > 1 && text[limit..end].starts_with(['-', '‐', '/']) { stops[low - 2] } else { limit };
                rows.push((units(begin), text[begin..stop].to_owned(), Some(WordDivision::Character)));
                points.emergency = true;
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

/// Prefer a separator the author already wrote to a dictionary hyphen
/// or a split between letters. Keep it with the head, also when the
/// design disables automatic hyphenation. A ratio, a URL scheme and a
/// non-breaking hyphen offer no joint here.
fn joint(word: &str, slashes: bool, mut fits: impl FnMut(&str) -> Result<bool>) -> Result<Option<usize>> {
    let mut best = None;
    for (i, mark) in word.match_indices(['-', '\u{2010}', '/']) {
        let end = i + mark.len();
        let Some(left) = word[..i].graphemes(true).next_back().and_then(|g| g.chars().next()) else { continue };
        let Some(right) = word[end..].chars().next() else { break };
        if !left.is_alphabetic() || !right.is_alphabetic() || (mark == "/" && !slashes) {
            continue;
        }
        if !fits(&word[..end])? {
            break;
        }
        best = Some(end);
    }
    Ok(best)
}

/// A syllable depends on the letters on both sides, including those
/// already printed on an earlier line. Keep the two sets of break points
/// (with and without editorial overrides) only while cutting this word.
struct Breaks<'a> {
    text: &'a str,
    start: usize,
    near: usize,
    emergency: bool,
    points: [Option<Vec<(usize, usize)>>; 2],
}

impl<'a> Breaks<'a> {
    fn new(text: &'a str, start: usize, end: usize) -> Self {
        let mut near = end.min(start + NEAR);
        while !text.is_char_boundary(near) {
            near -= 1;
        }
        Self { text: &text[..end], start, near, emergency: false, points: [None, None] }
    }

    /// The last syllable that leaves room for its hyphen. The document
    /// rules take priority. Try the dictionary alone on an otherwise
    /// empty line before cutting through a syllable.
    fn syllable(
        &mut self,
        worker: &mut Composer,
        style: &ParagraphStyle,
        begin: usize,
        mut fits: impl FnMut(&mut Composer, &str) -> Result<bool>,
    ) -> Result<Option<Syllable>> {
        // Bound both the input to the dictionary and the retained points
        // for an arbitrarily long, unspaced string.
        if self.near < self.text.len() && begin >= self.start + NEAR / 2 {
            *self = Self::new(self.text, begin, self.text.len());
        }
        let text = self.text;
        let start = self.start;
        let first = text[..start].chars().next_back().is_none_or(breaking);
        let ruled = begin >= start && style.rules.has_overrides();
        for (i, rules) in [true, false].into_iter().take(1 + usize::from(ruled)).enumerate() {
            let points = match &mut self.points[i] {
                Some(points) => points,
                slot @ None => slot.insert(worker.syllables(&text[start..self.near], style, (rules, first))?),
            };
            let mut best = None;
            let from = points.partition_point(|&(stop, _)| start + stop <= begin);
            for &(stop, next) in &points[from..] {
                // A measure too narrow for whole syllables can leave a
                // single letter on a row with a dictionary hyphen, even
                // several cuts after the first emergency. Keep a written
                // soft hyphen and an explicit one-letter minimum.
                if self.emergency
                    && stop == next
                    && style.rules.left.unwrap_or(2) > 1
                    && text[begin..start + stop].graphemes(true).nth(1).is_none()
                {
                    continue;
                }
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
}
