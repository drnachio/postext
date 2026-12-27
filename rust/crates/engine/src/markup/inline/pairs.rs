//! Marks in pairs that hold no other mark of their kind: struck and underlined
//! words, and raised and lowered ones.
use super::{east, whole::Within};
use crate::markup::edges::space;

/// Where the words of `~~words~~` or `++words++` end, after the opening pair.
/// The next pair closes them or nothing does.
pub(super) fn struck(rest: &str, mark: char, pieces: Within<'_>, budget: &mut usize) -> Option<usize> {
    if rest.starts_with(|c| c == mark || space(c)) {
        return None;
    }
    let mut before = None;
    let mut chars = rest.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        *budget = budget.checked_sub(1)?;
        if c == '\\' {
            before = chars.next().map(|(_, c)| c).filter(|c| *c != mark).or(Some(c));
            continue;
        }
        if c == mark && chars.peek().is_some_and(|&(_, next)| next == mark) && !pieces.holds(i) {
            let closes = before.is_some_and(|c| c != mark && !space(c)) && !rest[i + 2..].starts_with(mark);
            return closes.then_some(i);
        }
        before = Some(c);
    }
    None
}

/// Where the raised or lowered words end, after the sign that opens them. They
/// begin and end with any sign but a space, even with one like it.
pub(super) fn raised(s: &str, before: Option<char>, pieces: Within<'_>, budget: &mut usize) -> Option<usize> {
    let mark = s.chars().next()?;
    let rest = &s[1..];
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    let first = rest.chars().next();
    if mark == '^' {
        let word = before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '.');
        if s.starts_with("^_^") || !word && (s.starts_with("^o^") || s.starts_with("^O^")) {
            return None;
        }
    } else if digit(before) && digit(first) || before.is_some_and(east) && first.is_some_and(east) {
        // The sign of a range.
        return None;
    }
    let after = pieces.after(1);
    let closes = |i: usize| {
        rest[i..].starts_with(mark)
            && !after.holds(i)
            && !(mark == '~' && digit(rest[..i].chars().next_back()) && digit(rest[i + 1..].chars().next()))
    };
    // A sign with its backslash is one.
    let size = |i: usize| {
        let mut chars = rest[i..].chars();
        let c = chars.next()?;
        let escaped = if c == '\\' { chars.next().map_or(0, char::len_utf8) } else { 0 };
        Some((c, c.len_utf8() + escaped))
    };
    let start = size(0).filter(|(c, _)| !space(*c))?.1;
    let mut i = start;
    while let Some((c, len)) = size(i) {
        *budget = budget.checked_sub(1)?;
        // Struck words can be inside.
        if mark == '~'
            && rest[i..].starts_with("~~")
            && !rest[..i].ends_with('~')
            && !after.holds(i)
            && let Some(end) = struck(&rest[i + 2..], mark, after.after(i + 2), budget)
        {
            i += end + 4;
            if closes(i) {
                return Some(i);
            }
            continue;
        }
        if !space(c) && closes(i + len) {
            return Some(i + len);
        }
        if c == '\n' || c == '\u{2028}' || c == mark && !after.holds(i) {
            break;
        }
        i += len;
    }
    closes(start).then_some(start)
}

/// Where the words of `[words]` end that hold no other bracket. With `marks`,
/// the mark of an index inside them is taken out before.
pub(super) fn label(s: &str, marks: bool, budget: &mut usize) -> Option<usize> {
    let mut chars = s.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        *budget = budget.checked_sub(1)?;
        match c {
            '\\' => _ = chars.next(),
            ']' => return Some(i),
            ':' if marks && s[i..].starts_with(":index[") => {
                let end = i + 6 + label(&s[i + 6..], false, budget)?;
                while chars.next().is_some_and(|(i, _)| i < end) {}
            }
            _ => (),
        }
    }
    None
}
