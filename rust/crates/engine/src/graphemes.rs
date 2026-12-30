//! Characters as a reader counts them. Most of a text has letters that stand
//! alone, which need no look in the tables of Unicode.
use unicode_segmentation::UnicodeSegmentation as _;

/// Whether a character and another one like it are always two.
fn alone(c: char) -> bool {
    matches!(c, ' '..='~' | 'À'..='ſ' | 'А'..='я' | '\u{620}'..='\u{64a}' | '\u{2010}'..='\u{2027}'
        | '\u{3000}'..='\u{3029}' | 'ぁ'..='ゖ' | 'ァ'..='ヺ' | '\u{4e00}'..='\u{9fff}' | '！'..='～')
}

/// The extended grapheme clusters of a text and where they start.
pub(crate) fn graphemes(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let rest = &text[at..];
        let mut chars = rest.chars();
        let first = chars.next()?;
        let end = if alone(first) && chars.next().is_none_or(alone) {
            first.len_utf8()
        } else {
            rest.graphemes(true).next()?.len()
        };
        let found = (at, &rest[..end]);
        at += end;
        Some(found)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_that_stand_alone_are_never_joined() {
        for c in ('\0'..='\u{ffff}').filter(|&c| alone(c)) {
            for near in ['a', '字', 'か', 'ب'] {
                let (after, before) = (format!("{c}{near}"), format!("{near}{c}"));
                assert_eq!((after.graphemes(true).count(), before.graphemes(true).count()), (2, 2), "{c}");
            }
        }
    }

    #[test]
    fn the_clusters_are_those_of_the_tables() {
        for text in [
            "",
            "Plain words, a\u{301}e\u{308}\r\n\tx",
            "كِتَابٌ وَلَد ـ",
            "が\u{3099}か゛春、「夏」Ａ",
            "👩‍👩‍👧 🇪🇸🇫🇷🇯 ✍🏽 क्षि 각 \u{600}ب a\u{200d}b",
        ] {
            let all: Vec<_> = text.grapheme_indices(true).collect();
            assert_eq!(graphemes(text).collect::<Vec<_>>(), all, "{text}");
        }
    }
}
