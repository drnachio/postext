//! Likely scripts for the locale matcher and the layout defaults.
//! scripts.txt has sorted ten-byte records. The language and territory
//! use three and two columns, dot padded. The next four hold the script.
//! A lookup on the borrowed file needs no global cache or heap storage.
use std::borrow::Cow;

const SCRIPTS: &[[u8; 10]] = {
    let (rows, tail) = include_bytes!("../../data/scripts.txt").as_chunks::<10>();
    assert!(tail.is_empty());
    rows
};
fn likely(language: &str, region: &str) -> &'static str {
    if !matches!(language.len(), 2 | 3) || !language.bytes().all(|c| c.is_ascii_lowercase()) {
        return "latn";
    }
    let mut key = [b'.'; 5];
    key[..language.len()].copy_from_slice(language.as_bytes());
    let find = |k: &[u8; 5]| {
        let i = SCRIPTS.binary_search_by(|row| row[..5].cmp(k)).ok()?;
        std::str::from_utf8(&SCRIPTS[i][5..9]).ok()
    };
    if region.len() == 2 {
        let mut local = key;
        local[3..].copy_from_slice(region.as_bytes());
        if let Some(script) = find(&local) {
            return script;
        }
    }
    find(&key).unwrap_or("latn")
}

pub(crate) fn normalized(tag: &str) -> Cow<'_, str> {
    let tag = tag.trim();
    if tag.bytes().any(|c| c == b'_' || c.is_ascii_uppercase()) {
        let mut value = tag.replace('_', "-");
        value.make_ascii_lowercase();
        Cow::Owned(value)
    } else {
        Cow::Borrowed(tag)
    }
}
pub(crate) struct Parts<'a> {
    pub language: &'a str,
    pub script: &'a str,
    pub region: &'a str,
    pub explicit: bool,
}
impl Parts<'_> {
    pub fn rtl(&self) -> bool {
        matches!(
            self.script,
            "arab"
                | "aran"
                | "hebr"
                | "syrc"
                | "thaa"
                | "nkoo"
                | "adlm"
                | "rohg"
                | "mand"
                | "samr"
                | "mend"
                | "gara"
                | "armi"
                | "avst"
                | "chrs"
                | "cprt"
                | "elym"
                | "hatr"
                | "hung"
                | "khar"
                | "lydi"
                | "mani"
                | "narb"
                | "sarb"
                | "nbat"
                | "orkh"
                | "ougr"
                | "palm"
                | "phli"
                | "phlp"
                | "phnx"
                | "prti"
                | "sogd"
                | "sogo"
                | "yezi"
        )
    }
}

// Read the normalized base tag. Script-like text in a variant, private
// use sequence or Unicode extension cannot set the writing direction.
pub(crate) fn parts(tag: &str) -> Parts<'_> {
    let mut tags = tag.split('-');
    let language = tags.next().unwrap_or("");
    let mut script = "";
    let mut region = "";
    for sub in tags {
        match sub.len() {
            4 if script.is_empty() && region.is_empty() && sub.bytes().all(|c| c.is_ascii_alphabetic()) => script = sub,
            2 if region.is_empty() && sub.bytes().all(|c| c.is_ascii_alphabetic()) => region = sub,
            3 if region.is_empty() && sub.bytes().all(|c| c.is_ascii_digit()) => region = sub,
            _ => break,
        }
    }
    if script.is_empty() {
        script = likely(language, region);
    }
    let explicit = !region.is_empty();
    if !explicit {
        region = match (language, script) {
            ("zh", "hant") => "tw",
            ("zh", _) => "cn",
            ("pt", _) => "br",
            ("en", _) => "us",
            ("es", _) => "es",
            ("fr", _) => "fr",
            ("de", _) => "de",
            ("sr", _) => "rs",
            _ => "",
        }
    }
    Parts { language, script, region, explicit }
}

/// Whether two tags name one language, whatever their script or region.
pub(crate) fn same(one: &str, two: &str) -> bool {
    parts(&normalized(one)).language == parts(&normalized(two)).language
}

/// A language that never divides a word at a line end. No other language's
/// patterns stand in for its own.
pub(crate) fn undivided(tag: &str) -> bool {
    let tag = normalized(tag);
    let tag = parts(&tag);
    // Chinese and Japanese in Latin letters have no patterns either.
    tag.rtl()
        || matches!(tag.language, "zh" | "ja" | "ko")
        || matches!(
            tag.script,
            "hans"
                | "hant"
                | "hani"
                | "jpan"
                | "hira"
                | "kana"
                | "kore"
                | "hang"
                | "bopo"
                | "thai"
                | "laoo"
                | "khmr"
                | "mymr"
        )
}

/// Default base direction for a locale. An explicit script takes
/// precedence over the likely script of its language and territory.
/// This is separate from the Unicode bidirectional analysis of text.
pub fn right_to_left(locale: &str) -> bool {
    parts(&normalized(locale)).rtl()
}

/// The direction of the first letter that has one (UAX #9, rule P2): true
/// from right to left. Digits and signs have none.
pub(crate) fn first_letter_rtl(text: &str) -> Option<bool> {
    text.chars().find_map(|c| match postext_bidi::class_code(c as u32) {
        postext_bidi::L => Some(false),
        postext_bidi::R | postext_bidi::AL => Some(true),
        _ => None,
    })
}

/// Whether books in a language divide words at the end of a line. Those in
/// Chinese, Japanese and Korean, in the scripts written from the right and
/// in the scripts without spaces do not.
pub(crate) fn divides_words(locale: &str) -> bool {
    let tag = normalized(locale);
    let parts = parts(&tag);
    !tag.is_empty()
        && !parts.rtl()
        && !matches!(parts.language, "zh" | "ja" | "ko")
        && !matches!(parts.script, "thai" | "laoo" | "khmr" | "mymr")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_has_unique_sorted_keys() {
        assert!(!SCRIPTS.is_empty());
        assert!(SCRIPTS.windows(2).all(|p| p[0][..5] < p[1][..5]));
        for row in SCRIPTS {
            assert_eq!(row[9], b'\n');
            assert!(row[5..9].iter().all(u8::is_ascii_lowercase));
        }
    }
}
