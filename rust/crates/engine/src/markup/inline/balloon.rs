//! Balloon snippets use a different inline grammar from running
//! prose. Keep source positions while matching its precedence rules.
use super::{Attributes, Inline, cross_reference, east, is_ruby_base_char};

pub(super) fn reference(s: &str) -> Option<(Inline, Attributes, usize)> {
    let token = s[1..].split(|c: char| !(c.is_alphanumeric() || "_.:-".contains(c))).next()?;
    let token = &s[..token.len() + 1];
    // Chip extraction precedes the reference scan.
    let token = if s[token.len()..].starts_with('[') {
        token.strip_suffix(":chip").or_else(|| token.strip_suffix(":conum")).unwrap_or(token)
    } else {
        token
    };
    let token = token.trim_end_matches(['.', ':', '-']);
    let (role, attrs) = cross_reference(token)?;
    let (_, name) = token.split_once(':')?;
    name.starts_with(|c: char| c == '_' || c.is_alphanumeric()).then_some((role, attrs, token.len()))
}

pub(super) fn compact_ruby(s: &str) -> bool {
    s[1..].split_once('}').and_then(|(body, _)| body.split_once('|')).is_some_and(|(base, label)| {
        base.chars().any(is_ruby_base_char) && !label.is_empty() && !base.contains(['{', '='])
    })
}

use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

fn punct(c: char) -> bool {
    matches!(c.general_category_group(), GeneralCategoryGroup::Punctuation | GeneralCategoryGroup::Symbol)
        || c.general_category() == GeneralCategory::PrivateUse
}

fn flanking(inside: char, outside: Option<char>) -> bool {
    !inside.is_whitespace()
        && (!punct(inside)
            || matches!(inside,'\u{3000}'..='\u{303f}'|'\u{ff00}'..='\u{ff60}')
            || outside.is_none_or(|c| c.is_whitespace() || punct(c) || east(c)))
}

fn star_run(s: &str) -> usize {
    s.bytes().take_while(|&b| b == b'*').count()
}

// A run opens with its first stars and closes with its last. The
// stronger pair is selected before the italic scan, even if a shorter
// pair would end sooner. Delimiters in a chip or code are opaque.
fn stars(s: &str, before: Option<char>, fuel: &mut usize) -> Option<(usize, usize)> {
    if before == Some('*') {
        return None;
    }
    let open = star_run(s);
    if !flanking(s[open..].chars().next()?, before) {
        return None;
    }
    let mut i = open;
    let mut width = 0;
    let mut last = 0;
    let mut pending_bold = false;
    while i < s.len() {
        *fuel = fuel.checked_sub(1)?;
        let part = &s[i..];
        let c = part.chars().next()?;
        if matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
            break;
        }
        if c == '\\'
            && let Some(n) = part[1..].chars().next()
        {
            i += 1 + n.len_utf8();
            continue;
        }
        if c == ':' && (part.starts_with(":chip[") || part.starts_with(":conum[")) {
            let pos = if part.starts_with(":chip[") { 5 } else { 6 };
            if let Some(end) = super::close(&part[pos..], '[', ']', fuel) {
                i += pos + end + 1;
                continue;
            }
        }
        if c == '\x60'
            && let Some(end) = part[1..].find('\x60')
        {
            i += end + 2;
            continue;
        }
        if c != '*' {
            i += c.len_utf8();
            continue;
        }
        let count = star_run(part);
        let end = i + count;
        let left = s[..i].chars().next_back()?;
        let right = s[end..].chars().next();
        let k = count.min(open).min(3);
        if flanking(left, right) {
            if k > width {
                width = k;
                last = end;
            }
            if width == open.min(3) && width >= 2 {
                break;
            }
            if count >= 2 && pending_bold {
                return None;
            }
        }
        if open == 1 && count >= 2 && right.is_some_and(|r| flanking(r, Some(left))) {
            pending_bold = true;
        }
        if open == 1 && width == 1 && !pending_bold {
            break;
        }
        i = end;
    }
    (width > 0).then_some((width, last))
}

fn script(s: &str, before: Option<char>, fuel: &mut usize) -> Option<usize> {
    let mark = s.chars().next()?;
    let first = s[1..].chars().next()?;
    if first.is_whitespace()
        || mark == '~' && before.is_some_and(|b| b.is_ascii_digit() && first.is_ascii_digit() || east(b) && east(first))
    {
        return None;
    }
    let mut i = 1 + first.len_utf8();
    if first == '\\' && s[i..].starts_with(mark) {
        i += 1;
    }
    while i < s.len() {
        *fuel = fuel.checked_sub(1)?;
        let ch = s[i..].chars().next()?;
        if ch == '\n' {
            return None;
        }
        if ch == '\\' && s[i + 1..].starts_with(mark) {
            i += 2;
            continue;
        }
        if ch == mark {
            if s[i + 1..].starts_with(mark) {
                return Some(i + 2);
            }
            let prev = s[..i].chars().next_back()?;
            if prev.is_whitespace()
                || mark == '~' && prev.is_ascii_digit() && s[i + 1..].starts_with(|c: char| c.is_ascii_digit())
            {
                return None;
            }
            if mark == '^' && matches!(&s[1..i], "_" | "o" | "O") {
                return None;
            }
            return Some(i + 1);
        }
        i += ch.len_utf8();
    }
    None
}

pub(super) fn delimiter<'a>(
    s: &'a str,
    before: Option<char>,
    plus: bool,
    fuel: &mut usize,
) -> Option<(&'a str, &'a str, usize)> {
    let (width, end) = match s.as_bytes()[0] {
        b'*' => stars(s, before, fuel)?,
        b'~' | b'^' => {
            if s.starts_with("~~")
                && let Some((mark, words, len, _)) = super::delimiter(s, before, plus, Default::default(), fuel)
                && mark == "~~"
            {
                return Some((mark, words, len));
            }
            (1, script(s, before, fuel)?)
        }
        _ => {
            return super::delimiter(s, before, plus, Default::default(), fuel)
                .map(|(mark, words, len, _)| (mark, words, len));
        }
    };
    Some((&s[..width], &s[width..end - width], end))
}
