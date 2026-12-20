//! Inline conversion keeps formatting runs separate from structural
//! delimiters until the complete paragraph can be inspected.
use super::Flags;
use unicode_script::{Script, UnicodeScript};
#[derive(Default)]
pub(super) struct Runs(Vec<Run>);
struct Run {
    text: String,
    flags: Flags,
    raw: bool,
}
fn word(c: char) -> bool {
    c == '_'
        || (c.is_alphanumeric()
            && !matches!(c.script(), Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul))
}
fn plain(r: &Run) -> bool {
    !r.raw && r.flags.href.is_empty() && r.flags.script.is_empty() && r.flags.style.is_empty()
}

impl Runs {
    pub fn push(&mut self, text: &str, flags: Flags, raw: bool) {
        if text.is_empty() {
            return;
        }
        if let Some(r) = self.0.last_mut()
            && r.flags == flags
            && r.raw == raw
        {
            r.text.push_str(text);
        } else {
            self.0.push(Run { text: text.into(), flags, raw });
        }
    }
    pub fn raw(&mut self, text: &str) {
        self.push(text, Flags::default(), true);
    }
    fn normalize(&mut self) {
        for i in 0..self.0.len() {
            let r = &self.0[i];
            if plain(r) && r.text.trim().is_empty() {
                let prev = i.checked_sub(1).and_then(|i| self.0.get(i)).filter(|r| plain(r));
                let next = self.0.get(i + 1).filter(|r| plain(r));
                self.0[i].flags = prev
                    .zip(next)
                    .filter(|(a, b)| a.flags == b.flags)
                    .map_or_else(Flags::default, |(a, _)| a.flags.clone());
            }
        }
        // A word broken into several partial runs keeps the dominant
        // style. Work on boundaries once so a long chain stays bounded.
        let mut out = Runs::default();
        for mut r in self.0.drain(..) {
            if let Some(a) = out.0.last_mut()
                && plain(a)
                && plain(&r)
                && a.flags != r.flags
            {
                let left = a.text.trim_end_matches(word).len();
                let right = r.text.len() - r.text.trim_start_matches(word).len();
                if left < a.text.len() && right > 0 {
                    if a.text[left..].encode_utf16().count() >= r.text[..right].encode_utf16().count() {
                        a.text.push_str(&r.text[..right]);
                        r.text.drain(..right);
                    } else {
                        r.text.insert_str(0, &a.text[left..]);
                        a.text.truncate(left);
                        if a.text.is_empty() {
                            out.0.pop();
                        }
                    }
                }
            }
            out.push(&r.text, r.flags, r.raw);
        }
        *self = out;
    }
    pub fn render(mut self, tidy: bool, cell: bool, verse: bool) -> String {
        let mut indent = String::new();
        if verse {
            for r in &mut self.0 {
                if r.raw {
                    break;
                }
                let n = r.text.len() - r.text.trim_start_matches([' ', '\t']).len();
                indent.push_str(&r.text[..n]);
                r.text.drain(..n);
                if !r.text.is_empty() {
                    break;
                }
            }
        }
        if tidy {
            self.normalize();
        }
        let text = render(&self.0, 0, tidy);
        let mut out = String::with_capacity(text.len());
        let mut space = false;
        for c in text.chars() {
            if (tidy || cell) && matches!(c, ' ' | '\t' | '\r') || (!cell && c == '\n') {
                if !space {
                    out.push(' ');
                }
                space = true;
            } else {
                out.push(c);
                space = false;
            }
        }
        let trimmed = out.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        if verse {
            if trimmed.strip_prefix('+').is_some_and(|s| s.starts_with(char::is_whitespace)) {
                indent.push('\\');
            }
            indent.push_str(trimmed);
            return indent;
        }
        if trimmed.contains('\u{2028}') {
            return trimmed
                .split('\u{2028}')
                .map(|s| s.trim_matches([' ', '\t']))
                .filter(|s| !s.trim().is_empty())
                .enumerate()
                .map(|(i, s)| if i == 0 { s.into() } else { guard(s) })
                .collect::<Vec<_>>()
                .join("\\\n");
        }
        trimmed.into()
    }
}
pub(super) fn guard(text: &str) -> String {
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c,'٠'..='٩'|'۰'..='۹'));
    let level = text.bytes().take_while(|b| *b == b'#').count();
    let trap = rest.len() < text.len()
        && rest.strip_prefix(['.', ')']).is_some_and(|t| t.starts_with(char::is_whitespace))
        || (1..=6).contains(&level) && text[level..].starts_with(char::is_whitespace)
        || text.strip_prefix(['-', '+', '*']).is_some_and(|s| s.starts_with(char::is_whitespace))
        || [">", ":::", "::resource", "$$"].iter().any(|s| text.starts_with(s))
        || text.starts_with("[^") && text.contains("]:");
    if trap { format!("\u{2060}{text}") } else { text.into() }
}
pub(in super::super) fn escape(text: &str) -> String {
    let mut out = String::new();
    let mut last = None;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next = chars.peek().map(|(_, c)| *c);
        if matches!(c, '*' | '^' | '~' | '$' | '\x60')
            || c == '_' && !(last.is_some_and(word) && next.is_some_and(word))
        {
            out.push('\\');
        }
        out.push(c);
        if c == ']' && next == Some('(')
            || c == ':'
                && !matches!(last, Some('\\' | ':'))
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
fn url(href: &str) -> String {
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
fn bracketed(s: &str) -> String {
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
fn key(f: &Flags, depth: u8) -> &str {
    match depth {
        0 => {
            if f.href.is_empty() {
                &f.style
            } else {
                &f.href
            }
        }
        1 if f.bold => "**",
        2 if f.italic => "*",
        3 if f.small_caps => "sc",
        4 => &f.script,
        _ => "",
    }
}
fn render(mut runs: &[Run], depth: u8, tidy: bool) -> String {
    let mut out = String::new();
    if depth == 5 {
        for r in runs {
            if r.raw {
                out.push_str(&r.text);
            } else {
                out.push_str(&escape(&r.text));
            }
        }
        return out;
    }
    while let Some(first) = runs.first() {
        let k = key(&first.flags, depth);
        let end = 1 + runs[1..].iter().take_while(|r| key(&r.flags, depth) == k).count();
        let body = render(&runs[..end], depth + 1, tidy);
        runs = &runs[end..];
        if k.is_empty() || body.trim().is_empty() {
            out.push_str(&body);
            continue;
        }
        let text = if tidy { body.trim() } else { &body };
        if tidy {
            out.push_str(&body[..body.len() - body.trim_start().len()]);
        }
        match depth {
            0 if !first.flags.href.is_empty() => out.push_str(&format!("[{text}]({})", url(k))),
            0 => {
                if let Some((tag, style)) = k.split_once(':') {
                    out.push_str(&format!(":{tag}[{}]{{style=\"{style}\"}}", bracketed(text)));
                }
            }
            1 | 2 => {
                out.push_str(k);
                out.push_str(text);
                out.push_str(k);
            }
            3 => out.push_str(&format!(":smallcaps[{}]", bracketed(text))),
            _ => {
                let mark = if k == "sup" { '^' } else { '~' };
                out.push(mark);
                out.push_str(text);
                out.push(mark);
            }
        }
        if tidy {
            out.push_str(&body[body.trim_end().len()..]);
        }
    }
    out
}
