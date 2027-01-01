//! Spaces inside the label of a reference. A label made of words breaks
//! at them. A number, a Roman numeral or a single letter keeps to the word
//! before it, and a generated label (`Fig. 3`) is never divided.
use super::Input;
use crate::{Inline, markup::Text};
use postext_measure::rich::tokenize::is_breaking_space_u16;
use std::ops::Range;

/// Marks a label set as one word. No authored attribute has a slash.
pub(super) const WHOLE: &str = "postext/whole";

impl Text {
    /// Keep the labels whole that `divides` does not name as words.
    pub(crate) fn keep_labels(&mut self, divides: impl Fn(&str, &crate::markup::Attributes, &str) -> bool) {
        if !self.spans.iter().any(|s| matches!(s.role, Inline::Reference(_))) {
            return;
        }
        let whole = |(i, (span, words)): (usize, (&crate::markup::Span, &str))| {
            let Inline::Reference(key) = &span.role else { return None };
            (words.contains(' ') && !divides(key, &span.attrs, words)).then_some(i)
        };
        let whole: Vec<usize> = self.runs().enumerate().filter_map(whole).collect();
        if whole.is_empty() {
            return;
        }
        let spans = std::sync::Arc::make_mut(&mut self.spans);
        for i in whole {
            spans[i].attrs.insert(WHOLE.into(), String::new());
        }
    }
}

/// Whether a word of a label keeps to the word before it.
fn kept(word: &str) -> bool {
    if word.chars().any(char::is_numeric) {
        return true;
    }
    let core = word.trim_matches(|c: char| !c.is_alphanumeric());
    let mut chars = core.chars();
    let single = chars.next().is_some() && chars.next().is_none();
    single || !core.is_empty() && core.chars().all(|c| "IVXLCDM".contains(c))
}

/// Whether a space at a unit of a text, in a label, belongs to its word: the line never
/// ends there.
pub(crate) fn joins(label: &str, span: &crate::markup::Span, at: usize) -> bool {
    let mut place = span.range.start;
    let after = label.char_indices().find(|(_, c)| {
        place += c.len_utf16();
        place > at
    });
    let rest = after.map_or("", |(i, c)| &label[i + c.len_utf8()..]);
    let word = rest.split(' ').next().unwrap_or_default();
    span.attrs.contains_key(WHOLE) || at == span.range.start || word.is_empty() || kept(word)
}

impl Input {
    /// A space that divides nothing is a character of its word.
    pub(super) fn keep_label_spaces(&mut self, text: &Text) {
        self.kept.clear();
        if text.editing {
            // Leading spaces are typed characters on the first or forced
            // line. Use the same shaped-space path as reference labels.
            let count = self.units.iter().take_while(|&&u| u == 32).count();
            self.kept.extend(0..count);
            self.units[..count].fill(0xa0);
        }
        let (Some(&first), Some(&end)) = (self.map.first(), self.map.last()) else { return };
        let from = text.spans.partition_point(|s| s.range.end <= first as usize);
        for span in text.spans[from..].iter().take_while(|s| s.range.start < end as usize) {
            if !matches!(span.role, Inline::Reference(_)) {
                continue;
            }
            let at = |position: usize| self.map.partition_point(|&m| (m as usize) < position).min(self.units.len());
            let label = at(span.range.start)..at(span.range.end);
            let whole = span.attrs.contains_key(WHOLE);
            let mut start = label.start;
            while let Some(space) = self.next_space(start..label.end) {
                let next = self.next_space(space.end..label.end).map_or(label.end, |s| s.start);
                let word = String::from_utf16_lossy(&self.units[space.end..next]);
                if whole || space.start == label.start || word.is_empty() || kept(&word) {
                    self.kept.extend(space.clone());
                    self.units[space.clone()].fill(0xa0);
                }
                start = space.end;
            }
        }
    }

    /// The dictionary already keeps a repetition mark with an adjacent
    /// word. Treat intervening word spaces like the spaces in a label.
    pub(super) fn keep_repetition_spaces(&mut self) {
        let prior = self.kept.len();
        for end in 1..self.units.len() {
            if self.units[end - 1] != 32 || !postext_wordseg::is_repeat(self.units[end]) {
                continue;
            }
            let mut start = end - 1;
            while start > 0 && self.units[start - 1] == 32 {
                start -= 1;
            }
            if start > 0 {
                self.units[start..end].fill(0xa0);
                self.kept.extend(start..end);
            }
        }
        if prior != 0 && self.kept.len() != prior {
            self.kept.sort_unstable();
        }
    }

    /// The words of a line hold the space the author wrote.
    pub(super) fn restore_label_spaces(&self, units: &Range<usize>, line: &mut String, start: usize) {
        let from = self.kept.partition_point(|&at| at < units.start);
        let count = self.kept[from..].iter().take_while(|&&at| at < units.end).count();
        if count == 0 {
            return;
        }
        let mut at = units.start;
        let word: String = line[start..]
            .chars()
            .map(|c| {
                let kept = self.kept.binary_search(&at).is_ok();
                at += c.len_utf16();
                if kept { ' ' } else { c }
            })
            .collect();
        line.replace_range(start.., &word);
    }

    fn next_space(&self, range: Range<usize>) -> Option<Range<usize>> {
        let space = |&u: &u16| is_breaking_space_u16(u);
        let start = range.start + self.units[range.clone()].iter().position(space)?;
        let len = self.units[start..range.end].iter().take_while(|u| space(u)).count();
        Some(start..start + len)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_and_letters_keep_to_the_word_before_them() {
        for word in ["1a", "(12)", "3.2", "IV", "A", "b.", "«C»"] {
            assert!(super::kept(word), "{word}");
        }
        for word in ["plate", "Iva", "", "—", "to"] {
            assert!(!super::kept(word), "{word}");
        }
    }
}
