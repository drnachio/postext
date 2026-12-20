//! Encode literal IDML text independently of generated markup.
use super::super::super::literal::{escape_between, guard, identifier};
use unicode_script::{Script, UnicodeScript};
pub(super) const JOIN: char = '\u{2060}';

pub(super) fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                chars.next_if_eq(&'\n');
                out.push(' ');
            }
            '\n' => out.push(' '),
            '\0'..='\u{8}'
            | '\u{b}'
            | '\u{c}'
            | '\u{e}'..='\u{1f}'
            | '\u{7f}'
            | '\u{feff}'
            | '\u{e000}'..='\u{f8ff}' => {}
            _ => out.push(c),
        }
    }
    out
}
fn ruby(tail: &str) -> bool {
    let mut eastern = false;
    for c in tail.chars() {
        match c {
            '{' | '}' | '\n' => return false,
            '|' => return eastern,
            _ => eastern |= matches!(c.script(), Script::Han | Script::Hiragana | Script::Katakana | Script::Bopomofo),
        }
    }
    false
}
fn special(tail: &str) -> bool {
    ["tab", "index", "anchor"].iter().any(|key| {
        tail.strip_prefix(key)
            .is_some_and(|s| !s.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
    })
}
/// Protect text from Markdown and Postext directives. Supply adjacent
/// literal characters across formatting boundaries for intra-word underscores.
pub fn escape_story(text: &str, before: Option<char>, after: Option<char>) -> String {
    let text = clean(text).replace('\\', "\\\u{2060}");
    let escaped = escape_between(&text, before, after);
    let mut out = String::with_capacity(escaped.len());
    let mut prev = None;
    for (i, c) in escaped.char_indices() {
        let rest = &escaped[i + c.len_utf8()..];
        if c == '{' && ruby(rest) || c == '_' && ((prev != Some('\\') && rest.starts_with('_')) || prev == Some('_')) {
            out.push('\\')
        }
        out.push(c);
        if match c {
            ']' => rest.starts_with('{'),
            '@' => !prev.is_some_and(identifier) && rest.starts_with(|ch| identifier(ch) || ch == '-'),
            ':' => !matches!(prev, Some('\\' | ':')) && special(rest),
            '!' => rest.starts_with('['),
            '+' => rest.starts_with('+'),
            _ => false,
        } {
            out.push(JOIN)
        }
        prev = Some(c);
    }
    out
}
/// Guard a literal line that would introduce a block, list or table.
pub fn guard_block_start(line: &str) -> String {
    let guarded = guard(line);
    if guarded == line
        && (["---", "\x60\x60\x60", "~~~", "===", "|"].iter().any(|k| line.starts_with(k))
            || matches!(line.trim(), "-" | "*" | "+"))
    {
        format!("{JOIN}{line}")
    } else {
        guarded
    }
}

pub(super) fn attribute(text: &str) -> (String, bool) {
    let flat = super::flat(&clean(text));
    let value = flat.replace('"', "”").replace(['{', '}'], "");
    let changed = value != flat;
    (value, changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_remains_literal_in_story_syntax() {
        for (src, want) in [
            ("_ * ^ ~ $", "\\_ \\* \\^ \\~ \\$"),
            ("a_b", "a_b"),
            ("x__y", "x\\_\\_y"),
            ("漢_字", "漢\\_字"),
            ("a\r\nb\tc\u{e012}\u{feff}", "a b\tc"),
            ("@book a@b", "@\u{2060}book a@b"),
            ("{読|よ} {a|b}", "\\{読|よ} {a|b}"),
            ("![art](x)", "!\u{2060}[art]\u{2060}(x)"),
            (":tab :tabs :ref[a]", ":\u{2060}tab :tabs :\u{2060}ref[a]"),
            ("[text]{a} ++", "[text]\u{2060}{a} +\u{2060}+"),
            ("\\[x]", "\\\u{2060}[x]"),
        ] {
            assert_eq!(escape_story(src, None, None), want, "{src}");
        }
        assert_eq!(escape_story("_", Some('x'), Some('y')), "_");
        assert_eq!(escape_story("_", Some('字'), Some('y')), "\\_");
        for s in ["|", "---", "===", "٣. body", "-", ":::page", "#### x"] {
            assert_eq!(guard_block_start(s), format!("{JOIN}{s}"));
        }
        assert_eq!(guard_block_start("plain"), "plain");
    }
}
