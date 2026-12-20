//! Literal Markdown shared by the Word and IDML readers. Delimiter
//! decisions at range boundaries use the nearest visible neighbour.
use unicode_properties::{GeneralCategoryGroup as Group, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};
pub(super) fn identifier(c: char) -> bool {
    c == '_' || matches!(c.general_category_group(), Group::Letter | Group::Number)
}

pub(super) fn word(c: char) -> bool {
    identifier(c) && !matches!(c.script(), Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul)
}
pub(super) fn guard(text: &str) -> String {
    let western = text.trim_start_matches(|c: char| c.is_ascii_digit());
    let arabic = text.trim_start_matches(|c: char| matches!(c,'٠'..='٩'|'۰'..='۹'));
    let level = text.bytes().take_while(|b| *b == b'#').count();
    let trap = [western, arabic].iter().any(|rest| {
        rest.len() < text.len() && rest.strip_prefix(['.', ')']).is_some_and(|t| t.starts_with(char::is_whitespace))
    }) || (1..=6).contains(&level) && text[level..].starts_with(char::is_whitespace)
        || text.strip_prefix(['-', '+', '*']).is_some_and(|s| s.starts_with(char::is_whitespace))
        || [">", ":::", "::resource", "$$"].iter().any(|s| text.starts_with(s))
        || text.strip_prefix("[^").and_then(|s| s.split_once(']')).is_some_and(|(_, tail)| tail.starts_with(':'));
    if trap { format!("\u{2060}{text}") } else { text.into() }
}
pub(super) fn escape_between(text: &str, before: Option<char>, after: Option<char>) -> String {
    let mut out = String::new();
    let mut last = before;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next = chars.peek().map(|(_, c)| *c);
        if matches!(c, '*' | '^' | '~' | '$' | '\x60')
            || c == '_' && !(last.is_some_and(word) && next.or(after).is_some_and(word))
        {
            out.push('\\');
        }
        out.push(c);
        if c == ']' && next == Some('(')
            || c == ':'
                && (i == 0 || !matches!(last, Some('\\' | ':')))
                && next.is_some_and(|v| v.is_ascii_lowercase())
                && text[i + 1..]
                    .trim_start_matches(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                    .starts_with(['[', '{'])
        {
            out.push('\u{2060}');
        }
        last = Some(c);
    }
    out
}
pub(super) fn url(href: &str) -> String {
    let mut depth = 0_i64;
    let ok = href.chars().all(|c| {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        depth >= 0
    }) && depth == 0;
    let mut out = String::new();
    for c in href.trim().chars() {
        if c.is_whitespace() {
            out.push_str("%20");
        } else if matches!(c, '$' | '\\' | '<' | '>') || !ok && matches!(c, '(' | ')') {
            out.push_str(&format!("%{:02X}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}
pub(super) fn bracketed(s: &str) -> String {
    let mut out = String::new();
    let mut escaped = false;
    for c in s.chars() {
        if c == ']' && !escaped {
            out.push('\\');
        }
        out.push(c);
        escaped = c == '\\' && !escaped;
    }
    out
}
