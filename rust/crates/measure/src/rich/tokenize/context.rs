//! Punctuation context for directional runs, in UTF-16 input coordinates.
use super::{SC_ARAB, SC_CYRL, SC_GREK, SC_HEBR, SC_LATN, SC_NONE};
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

pub(super) fn contains_neutral(text: &[u16]) -> bool {
    char::decode_utf16(text.iter().copied()).any(|ch| ch.is_ok_and(|c| script(c) == SC_NONE))
}

/// Resolve the script of an already verified letterless piece inside
/// its containing paragraph or isolate. Odd levels only consult
/// strong RTL letters. An unsupported neighbour suppresses fallback.
pub fn resolve_script_context(paragraph: &[u16], start: usize, end: usize, odd: bool, fallback: u8) -> u8 {
    if start >= end || end > paragraph.len() {
        return SC_NONE;
    }
    let relevant = |c: char| {
        if odd && !matches!(class_code(u32::from(c)), R | AL) {
            return None;
        }
        let sc = script(c);
        (sc != SC_NONE).then_some(sc)
    };
    let allowed = |s| {
        if s == OTHER || (odd && !matches!(s, SC_ARAB | SC_HEBR)) { SC_NONE } else { s }
    };
    let mut at = start;
    while at > 0 {
        let end = at;
        at -= 1;
        if (0xdc00..=0xdfff).contains(&paragraph[at]) && at > 0 {
            at -= 1;
        }
        let Some(Ok(c)) = char::decode_utf16(paragraph[at..end].iter().copied()).next() else { return SC_NONE };
        if let Some(s) = relevant(c) {
            return allowed(s);
        }
    }
    for c in char::decode_utf16(paragraph[end..].iter().copied()) {
        let Ok(c) = c else { return SC_NONE };
        if let Some(s) = relevant(c) {
            return allowed(s);
        }
    }
    allowed(fallback)
}
