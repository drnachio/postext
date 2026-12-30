//! Closed dashes and the letter-to-letter divisions retained by the
//! formatted first-fit breaker. Keep the two sides of a range together.
use crate::utf16::Utf16 as _;
use postext_measure::rich::{Opportunity, tokenize::is_breaking_space_u16};
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

fn letter(c: char) -> bool {
    c.general_category_group() == GeneralCategoryGroup::Letter
}

fn number(c: char) -> bool {
    c.general_category_group() == GeneralCategoryGroup::Number
}

fn word(c: char) -> bool {
    letter(c) || number(c)
}

fn closes(c: char) -> bool {
    word(c) || ".,;:!?)]}…".contains(c)
}

/// A closing quote can precede a dash. Do not isolate an opening
/// quote or the initial dash of a reply.
pub(super) fn allowed(mark: char, before: Option<char>, previous: Option<char>, next: Option<char>) -> bool {
    let (Some(left), Some(right)) = (previous, next) else { return false };
    if !word(right) || (mark == '–' && number(left) && number(right)) {
        return false;
    }
    match left {
        '“' | '«' => before.is_some_and(|c| word(c) || ".!?…".contains(c)),
        '»' if matches!(before, Some('\u{a0}' | '\u{202f}')) => true,
        '"' | '\'' | '»' | '”' | '’' => before.is_some_and(closes),
        _ => closes(left),
    }
}

fn last(text: &[u16]) -> Option<char> {
    let n = if matches!(text.last(), Some(0xdc00..=0xdfff)) { 2 } else { 1 };
    char::decode_utf16(text.get(text.len().checked_sub(n)?..)?.iter().copied()).next()?.ok()
}

fn sides(text: &[u16], at: usize) -> Option<(char, char)> {
    let left = last(text.get(..at.checked_sub(1)?)?)?;
    let right = char::decode_utf16(text.get(at..)?.iter().copied()).next()?.ok()?;
    Some((left, right))
}

/// Numeric compounds that the plain host-language path measures
/// separately, including a range. Full numbers are still protected
/// after segmentation (in particular, a negative exponent).
pub(super) fn host_numeric(text: &[u16], at: usize) -> bool {
    match text[at - 1] {
        0x2d => sides(text, at).is_some_and(|(a, b)| word(a) && word(b) && (number(a) || number(b))),
        0x2013 => sides(text, at).is_some_and(|(a, b)| number(a) && number(b)),
        _ => false,
    }
}

/// The breaks of Unicode inside the words of `text` that are not in `breaks`.
/// 1.x asks for them only next to a character that is not of Latin-1.
/// Optimal ragged text keeps a closed dash with its prefix. Justified
/// and greedy text measure the two sides even when no line ends there.
pub(super) fn parts(text: &[u16], breaks: &[Opportunity], keep_prefix: bool) -> Vec<u32> {
    if text.iter().all(|&u| u < 0x100) {
        return vec![];
    }
    let Ok(value) = String::from_utf16(text) else { return vec![] };
    let (mut bytes, mut at) = (0, 0);
    let mut parts = vec![];
    for (to, _) in unicode_linebreak::linebreaks(&value) {
        at += value[bytes..to].utf16_len();
        bytes = to;
        let inside =
            at < text.len() && !is_breaking_space_u16(text[at - 1]) && (text[at - 1] > 0xff || text[at] > 0xff);
        if inside
            && !(keep_prefix && protected(text, at))
            && breaks.binary_search_by_key(&(at as u32), |b| b.at).is_err()
        {
            parts.push(at as u32);
        }
    }
    parts
}

/// The Unicode line breaker can suggest either side of an em dash
/// and the right side of an en dash in a range. A closed dash stays
/// with its prefix and a numeric range stays together.
pub(super) fn protected(text: &[u16], at: usize) -> bool {
    (matches!(text.get(at), Some(0x2013 | 0x2014))
        && sides(text, at + 1).is_some_and(|(a, b)| !a.is_whitespace() && word(b)))
        || (text[at - 1] == 0x2013 && sides(text, at).is_some_and(|(a, b)| number(a) && number(b)))
}

/// Whether a formula and a word that is not of cells meet at `at`.
pub(super) fn formula(text: &[u16], at: usize) -> bool {
    let word = |c: char| !c.is_whitespace() && !postext_measure::cjk::classes::is_cjk_code_point(c.into(), false);
    let next = char::decode_utf16(text[at..].iter().copied()).next().and_then(|c| c.ok());
    let (before, after) = (last(&text[..at]), next);
    (before == Some('\u{fffc}') || after == Some('\u{fffc}')) && before.is_some_and(word) && after.is_some_and(word)
}

/// Whether a dash begins at `at`, right after a word that is not of cells.
pub(super) fn opens(text: &[u16], at: usize) -> bool {
    let word = |c: char| !c.is_whitespace() && !postext_measure::cjk::classes::is_cjk_code_point(c.into(), false);
    matches!(text.get(at), Some(0x2013 | 0x2014)) && last(&text[..at]).is_some_and(word)
}

/// Unicode also divides a word after a hyphen beside a sign, as in `->` or
/// `-x`, and after `!`, `?`, `|` or an ellipsis. The words of an alphabet
/// stay whole there.
pub(super) fn closed(text: &[u16], at: usize) -> bool {
    let next = text.get(at..).and_then(|t| char::decode_utf16(t.iter().copied()).next()?.ok());
    let Some(next) = next.filter(|&c| matches!(u32::from(c), 0..=0xdff | 0x1e00..=0x2e7f)) else { return false };
    match text[at - 1] {
        0x2d => !(letter(next) && last(&text[..at - 1]).is_some_and(letter)),
        0x21 | 0x3f | 0x7c | 0x2026 => true,
        _ => false,
    }
}

/// Some divisions add no glyph. A typed hyphen is the only one
/// carrying the hard-hyphen flag. A legacy greedy dash between
/// letters is still legal when the optimal dash option is off.
pub(super) fn division(input: &super::Input, at: usize) -> Option<bool> {
    let &mark = input.units.get(at.checked_sub(1)?)?;
    if !matches!(mark, 0x2d | 0x2013 | 0x2014) || input.inside_address(at) {
        return None;
    }
    let typed = mark == 0x2d;
    if input.breaks.binary_search_by_key(&(at as u32), |b| b.at).is_ok()
        || sides(&input.units, at).is_some_and(|(a, b)| letter(a) && letter(b))
    {
        Some(typed)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_quotes_and_opening_quotes_do_not_offer_the_same_break() {
        for (prefix, yes) in [
            ("words", true),
            ("a.", true),
            ("a.”", true),
            ("a»", true),
            ("« non\u{a0}»", true),
            ("„Nein!“", true),
            ("n,", true),
            (" «", false),
            (",“", false),
            ("—", false),
            ("", false),
        ] {
            let mut s = prefix.chars().rev();
            let previous = s.next();
            assert_eq!(allowed('—', s.next(), previous, Some('n')), yes, "{prefix}");
        }
        assert!(!allowed('—', None, Some('o'), Some('¿')));
        assert!(!allowed('–', None, Some('7'), Some('６')));
        assert!(allowed('—', None, Some('7'), Some('６')));
    }

    #[test]
    fn both_sides_of_a_range_survive_surrogate_pairs() {
        for (left, right) in [("١", "٢"), ("𝟡", "𝟘"), ("4", "７")] {
            let units = format!("{left}–{right}").encode_utf16().collect::<Vec<_>>();
            let at = left.utf16_len();
            assert!(protected(&units, at));
            assert!(protected(&units, at + 1));
        }
        let units = "𐐀—𐐂".encode_utf16().collect::<Vec<_>>();
        assert!(protected(&units, 2));
        assert!(!protected(&units, 3));
    }
}
