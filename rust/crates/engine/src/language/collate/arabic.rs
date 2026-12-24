//! What an Arabic entry files by: its letters without the vowel signs, the
//! seats of the hamza or, where the index leaves it out, the article.
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

/// Signs over and under a letter, and the stretch of a joint. The hamza
/// signs are left: one on an alif tells a word from one with the article.
fn sign(c: char) -> bool {
    matches!(c, '\u{610}'..='\u{61a}' | '\u{640}' | '\u{64b}'..='\u{653}' | '\u{656}'..='\u{65f}' | '\u{670}'
        | '\u{6d6}'..='\u{6dc}' | '\u{6df}'..='\u{6e4}' | '\u{6e7}' | '\u{6e8}' | '\u{6ea}'..='\u{6ed}'
        | '\u{8d3}'..='\u{8e1}' | '\u{8e3}'..='\u{8ff}')
}

/// A word without its article. One that is part of the name of God stays,
/// as do two letters that only look like it at the start of a short word.
fn without_article(word: &str) -> &str {
    let Some(rest) = word.strip_prefix(['\u{627}', '\u{671}']).and_then(|s| s.strip_prefix('\u{644}')) else {
        return word;
    };
    if rest.strip_prefix("\u{644}\u{647}").is_some_and(|s| !s.starts_with(char::is_alphabetic)) {
        return word;
    }
    if rest.chars().take(2).filter(|c| c.is_alphabetic()).count() == 2 { rest } else { word }
}

pub(crate) fn key(text: &str, article: bool) -> String {
    let plain: String = text.nfc().filter(|c| !sign(*c)).collect();
    let plain = plain.trim();
    let mut out = String::with_capacity(plain.len());
    let mut arabic = false;
    for c in if article { plain } else { without_article(plain) }.nfkd() {
        if c.general_category_group() == GeneralCategoryGroup::Mark {
            if !arabic {
                out.push(c);
            }
            continue;
        }
        arabic = c.script() == Script::Arabic;
        out.push(match c {
            '\u{671}'..='\u{673}' | '\u{621}' => '\u{627}',
            '\u{649}' => '\u{64a}',
            '\u{629}' => '\u{647}',
            _ => c,
        });
    }
    out.nfc().collect()
}
