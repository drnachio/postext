//! Text as the original reads it.
use std::borrow::Cow;

/// White space of its patterns, which is not quite that of Unicode.
pub(super) fn space(c: char) -> bool {
    c == '\u{feff}' || c.is_whitespace() && c != '\u{85}'
}
pub(super) fn trim(text: &str) -> &str {
    text.trim_matches(space)
}
/// Without the spaces of the source at both ends.
pub(super) fn trim_ascii(text: &str) -> &str {
    text.trim_matches([' ', '\u{c}', '\n', '\r', '\t', '\u{b}', '\u{200b}'])
}
pub(super) fn plain_spaces(text: &str) -> Cow<'_, str> {
    if text.chars().any(|c| c != ' ' && space(c)) { text.replace(space, " ").into() } else { text.into() }
}
/// Length in the units of JavaScript.
pub(super) fn length(text: &str) -> usize {
    text.encode_utf16().count()
}
/// The number a text begins with, or not a number.
pub(super) fn parse_float(text: &str) -> f64 {
    let text = text.trim_start_matches(space);
    let mut dot = false;
    let end = text
        .char_indices()
        .find(|(at, c)| match c {
            '0'..='9' => false,
            '+' | '-' => *at > 0,
            '.' => std::mem::replace(&mut dot, true),
            _ => true,
        })
        .map_or(text.len(), |(at, _)| at);
    text[..end].trim_end_matches('.').parse().unwrap_or(f64::NAN)
}
pub(super) fn parse_int(text: &str) -> f64 {
    let text = text.trim_start_matches(space);
    let from = usize::from(text.starts_with(['+', '-']));
    let digits = text[from..].bytes().take_while(u8::is_ascii_digit).count();
    text[..from + digits].parse().unwrap_or(f64::NAN)
}
