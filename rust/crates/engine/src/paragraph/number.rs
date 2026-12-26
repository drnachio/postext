//! Number words protected by #1549, shared by plain and rich overflow.
//! Read forwards through the token after trimming closing punctuation.
//! No backtracking through a long sequence of separators.
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

pub(super) fn digit(c: char) -> bool {
    c.general_category() == GeneralCategory::DecimalNumber
}
fn currency(c: char) -> bool {
    c.general_category() == GeneralCategory::CurrencySymbol
}
fn letter(c: char) -> bool {
    c.general_category_group() == GeneralCategoryGroup::Letter
}

pub(super) fn group(c: u16) -> bool {
    matches!(c, 0xa0 | 0x202f | 0x2007 | 0xfeff)
}

pub(super) fn protected(word: &str) -> bool {
    if word.len() < 2 || word.chars().next().is_none_or(|c| c.len_utf16() == 1 && word.len() == c.len_utf8()) {
        return false;
    }
    let body = word.trim_end_matches(|c| ")]}\u{22}'»”’›.,;:!?".contains(c));
    let mut chars = body.chars().peekable();
    while chars.next_if(|&c| "([{\u{22}'«“‘‹„".contains(c)).is_some() {}
    chars.next_if(|&c| "+-−±~≈<>≤≥".contains(c));
    chars.next_if(|&c| currency(c));
    if chars.next_if(|&c| digit(c)).is_none() {
        return false;
    }
    while chars
        .next_if(|&c| {
            digit(c)
                || matches!(c, '.' | ',' | '\'' | '’' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\u{2007}' | '٫' | '٬')
        })
        .is_some()
    {}
    // An e or E followed by letters may be the start of a unit.
    if matches!(chars.peek(), Some('e' | 'E')) {
        let mut exponent = chars.clone();
        exponent.next();
        exponent.next_if(|&c| matches!(c, '+' | '-' | '−'));
        if exponent.next_if(|&c| digit(c)).is_some() {
            while exponent.next_if(|&c| digit(c)).is_some() {}
            chars = exponent;
        }
    }
    if chars.peek().is_none() {
        return true;
    }
    chars.next_if(|&c| matches!(c, '\u{a0}' | '\u{202f}'));
    match chars.next() {
        Some(c) if currency(c) || matches!(c, '%' | '‰' | '‱' | '′' | '″') => {}
        Some('°') => {
            chars.next_if(|&c| matches!(c, 'C' | 'F' | 'K'));
        }
        Some(c) if letter(c) => {
            for _ in 1..6 {
                if chars.next_if(|&c| letter(c) || matches!(c, '²' | '³' | '/' | '·')).is_none() {
                    break;
                }
            }
        }
        _ => return false,
    }
    chars.next().is_none()
}

/// The number that is wider than its line, among the words of the line.
pub(crate) fn overflowing(line: &str) -> &str {
    let mut words = line.split([' ', '\t', '\n', '\u{2009}']);
    words.find(|word| protected(word)).unwrap_or(line.trim())
}

// A year range or a number joined by a hyphen is a single token.
// A dash between a word and a number already has its own break.
fn mixed(word: &str) -> bool {
    let mut chars = word.chars().peekable();
    let mut previous = None;
    while let Some(c) = chars.next() {
        if let (Some(left), Some(&right)) = (previous, chars.peek()) {
            match c {
                '–' if digit(left) && digit(right) => return true,
                '-' if (digit(left) && right.is_alphanumeric()) || (left.is_alphanumeric() && !letter(right)) => {
                    return true;
                }
                '‐' if left.is_alphanumeric() && right.is_alphanumeric() => return true,
                _ => {}
            }
        }
        previous = Some(c);
    }
    false
}

fn between_letters(units: &[u16], at: usize) -> bool {
    let letter =
        |i: Option<usize>| i.and_then(|i| units.get(i)).and_then(|&u| char::from_u32(u.into())).is_some_and(letter);
    at > 0 && units[at - 1] == u16::from(b'-') && letter(at.checked_sub(2)) && letter(Some(at))
}

// Keep a slash in a unit or a sign in an exponent with its value even
// when the Unicode boundary iterator offers an earlier break there.
pub(super) fn group_words(tokens: &mut Vec<super::general::Unit>, ctx: &super::ink::Context<'_>, host: bool) {
    let input = ctx.input;
    let mut i = 0;
    let mut removed = false;
    while i < tokens.len() {
        let first = &tokens[i].piece;
        let start = first.units.start;
        if first.space || input.units[start] == 9 || input.example(start).is_some() || input.inside_address(start) {
            i += 1;
            continue;
        }
        let mut next = i + 1;
        while let Some(t) = tokens.get(next) {
            let p = &t.piece;
            let at = p.units.start;
            if p.space
                || input.units[at] == 9
                || p.level != first.level
                || p.slot != first.slot
                || p.rotation != first.rotation
                // A syllable of the dictionary ends here.
                || tokens[next - 1].end == Some(true)
                || input.example(at).is_some()
                // A code such as `AF-B4EUK6-F1` still breaks after a hyphen
                // between two letters.
                || between_letters(&input.units, at)
                || input.link_edges.binary_search(&(at as u32)).is_ok()
                || input.spans.binary_search_by_key(&(at as u32), |s| s.start).is_ok()
            {
                break;
            }
            next += 1;
        }
        let end = tokens[next - 1].piece.units.end;
        let raw = &input.units[start..end];
        if raw.len() > 1
            && !raw.iter().copied().any(postext_measure::rich::tokenize::is_breaking_space_u16)
            && raw.iter().any(|&u| matches!(u,48..=57|128..=u16::MAX))
            && let Ok(text) = String::from_utf16(raw)
        {
            let is_number = protected(&text);
            let composite =
                !is_number && mixed(&text) && !(host && (1..raw.len()).any(|at| super::dash::host_numeric(raw, at)));
            if is_number || composite || (next > i + 1 && text.chars().all(super::fit::numeric) && text.contains('/')) {
                tokens[i].number = is_number;
                tokens[i].composite = composite;
                if next > i + 1 {
                    tokens[i].piece.units.end = end;
                    tokens[i].end = tokens[next - 1].end;
                    for t in &mut tokens[i + 1..next] {
                        t.piece.units = 0..0;
                    }
                    removed = true;
                }
            }
        }
        i = next;
    }
    if removed {
        tokens.retain(|t| !t.piece.units.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn units_currency_signs_exponents_and_closing_marks() {
        for n in [
            "3,600",
            "3.600,25",
            "−12.5",
            "+4",
            "1.2e-3",
            "(€1,250.00)",
            "37\u{a0}°C",
            "45%",
            "12kg",
            "120km/h",
            "1990s",
            "١٢٬٥",
            "“3,600”,",
            "0.5",
            "3.2E+8",
            "1.2e−9m²",
            "12\u{202f}345,67€",
            "३६००",
            "5Ω",
            "3E",
            "20µm",
        ] {
            assert!(protected(n), "{n}");
        }
        for word in [
            "COVID-19",
            "2026-11-13",
            "A4",
            "x",
            "7",
            "information",
            "10.1006/ijhc.2001.0458",
            "1990–2000",
            "v1.2",
            "١",
            "3.2e-",
            "12wordxyz",
            "1.2e+9\u{a0}",
            "3//",
            "10.000#",
        ] {
            assert!(!protected(word), "{word}");
        }
    }

    #[test]
    fn long_separator_runs_are_bounded_by_the_token_length() {
        for mark in ["'", "’", ".", ","] {
            let word = format!("1{}", mark.repeat(50000));
            assert!(protected(&word));
            assert!(!protected(&format!("{word}#")));
        }
    }
}
