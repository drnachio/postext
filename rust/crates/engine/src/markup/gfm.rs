use super::{BlockKind, Links, Options, edges};
use serde_json::{Value, json};
use std::collections::BTreeMap;

mod table;
pub(super) use table::{false_table, table};

/// The definitions of links of a text, the first one for each label.
#[derive(Default)]
pub(super) struct Definitions {
    pub links: Links,
    /// The titles of those that have one.
    pub titles: BTreeMap<String, String>,
    /// The lines that hold one.
    pub lines: Vec<u32>,
}

pub(crate) fn key(label: &str) -> String {
    label.split(edges::space).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ").to_lowercase()
}

/// A link definition alone on its line: `[label]: url`, with at most a
/// quoted title after it. Anything else there is text.
fn definition(line: &str) -> Option<(String, &str, &str)> {
    let start = line.trim_start_matches(' ');
    if line.len() - start.len() > 3 {
        return None;
    }
    let rest = start.strip_prefix('[')?;
    let end = until(rest, ']').filter(|&i| i > 0)?;
    let label = &rest[..end];
    if label.starts_with(['^', '@']) || edges::trim(label).is_empty() {
        return None;
    }
    let rest = rest[end + 1..].strip_prefix(':')?.trim_start_matches([' ', '\t']);
    let (url, rest) = match rest.strip_prefix('<').and_then(|s| s.split_once('>')) {
        Some((url, rest)) if !url.contains('<') && blank_before(rest) => (url, rest),
        _ => {
            let end = rest.find(edges::space).unwrap_or(rest.len());
            (rest.get(..end).filter(|s| !s.is_empty())?, &rest[end..])
        }
    };
    let title = rest.trim_matches([' ', '\t']);
    let whole = match title.chars().next() {
        None => true,
        Some(open @ ('"' | '\'' | '(')) => {
            let close = if open == '(' { ')' } else { open };
            let body = &title[1..];
            until(body, close).is_some_and(|i| i + 1 == body.len() && (open != '(' || !unescaped(body, '(')))
        }
        Some(_) => false,
    };
    whole.then(|| (key(label), url, title.get(1..title.len().saturating_sub(1)).unwrap_or_default()))
}

/// The address of `(address "title")` at the start of `t`, and the length of
/// the whole. Its parentheses balance, unless it stands in angle brackets.
pub(super) fn target(t: &str) -> Option<(&str, usize)> {
    target_read(t, &mut 0)
}

/// The same, with how much of the text it took to know it.
fn target_read<'a>(t: &'a str, read: &mut usize) -> Option<(&'a str, usize)> {
    let spaces = |s: &str| s.len() - s.trim_start_matches([' ', '\t', '\n', '\u{2028}']).len();
    let mut i = 1 + spaces(&t[1..]);
    let url = if let Some(rest) = t[i..].strip_prefix('<') {
        let end = until(rest, '>');
        *read = end.unwrap_or(t.len());
        let end = end.filter(|&n| !rest[..n].contains(['\n', '\u{2028}']) && !unescaped(&rest[..n], '<'))?;
        i += end + 2;
        &rest[..end]
    } else {
        let start = i;
        let mut depth = 0;
        let mut chars = t[i..].char_indices();
        i = t.len();
        while let Some((n, c)) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                    continue;
                }
                '(' => depth += 1,
                ')' if depth > 0 => depth -= 1,
                ')' | '\0'..=' ' | '\u{7f}' | '\u{2028}' => {
                    i = start + n;
                    break;
                }
                _ => (),
            }
        }
        *read = i;
        if depth > 0 {
            return None;
        }
        &t[start..i]
    };
    let gap = spaces(&t[i..]);
    i += gap;
    if gap > 0
        && let Some(quote @ ('"' | '\'' | '(')) = t[i..].chars().next()
    {
        let end = until(&t[i + 1..], if quote == '(' { ')' } else { quote });
        *read = end.map_or(t.len(), |end| i + end);
        i += 1 + end? + 1;
        i += spaces(&t[i..]);
    }
    t[i..].starts_with(')').then_some((url, i + 1))
}

/// Whether the address of a link or a picture starts before `end`.
pub(super) fn addressed(text: &str, end: usize, fuel: &mut usize) -> bool {
    text[..end].match_indices("](").any(|(i, _)| {
        let mut read = 0;
        let found = *fuel > 0
            && !text[..i].ends_with('\\')
            && target_read(&text[i + 1..], &mut read).is_some_and(|(url, _)| !url.is_empty());
        *fuel = fuel.saturating_sub(read);
        found
    })
}

fn blank_before(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with([' ', '\t'])
}

/// Where `end` first stands in `s` without a backslash before it.
fn until(s: &str, end: char) -> Option<usize> {
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if c == end {
            return Some(i);
        }
    }
    None
}

fn unescaped(s: &str, c: char) -> bool {
    until(s, c).is_some()
}

/// An address in angle brackets at the start of `t`: what it prints, where it
/// leads and its length.
pub(super) fn autolink(t: &str) -> Option<(&str, String, usize)> {
    let end = 1 + t[1..].find(|c: char| matches!(c, '<' | '>') || c.is_whitespace())?;
    let url = t[end..].starts_with('>').then(|| &t[1..end])?;
    let scheme = url.split_once(':').is_some_and(|(name, _)| {
        (2..=32).contains(&name.len())
            && name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
    });
    if scheme {
        return Some((url, url.to_owned(), end + 1));
    }
    let (name, host) = url.split_once('@')?;
    let named =
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_\x60{|}~-".contains(&b));
    let hosted = host.split('.').all(|part| {
        (1..=63).contains(&part.len())
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !part.starts_with('-')
            && !part.ends_with('-')
    });
    (named && hosted).then(|| (url, format!("mailto:{url}"), end + 1))
}

pub(crate) fn definitions(src: &str) -> Links {
    defined(src).links
}

/// Read the definitions outside listings and display formulas. Any fence of
/// the same character closes a listing here, as in 1.x.
pub(super) fn defined(src: &str) -> Definitions {
    let mut found = Definitions::default();
    if !src.contains("]:") {
        return found;
    }
    let mut code = None;
    let mut maths = false;
    for (n, line) in src.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let t = line.trim_start_matches(' ');
        let fence = ["\x60\x60\x60", "~~~"].into_iter().find(|f| line.len() - t.len() <= 3 && t.starts_with(f));
        if fence.is_some() {
            if code.is_none() {
                code = fence;
            } else if code == fence {
                code = None;
            }
        } else if code.is_some() {
        } else if edges::trim(line) == "$$" {
            maths = !maths;
        } else if !maths && let Some((label, url, title)) = definition(line) {
            found.lines.push(n as u32);
            if !found.links.contains_key(&label) {
                if !title.is_empty() {
                    found.titles.insert(label.clone(), title.to_owned());
                }
                found.links.insert(label, url.to_owned());
            }
        }
    }
    found
}

pub(super) fn hash(source: &str) -> String {
    let (mut h, mut n) = (5381u32, 0);
    for unit in source.encode_utf16() {
        h = h.wrapping_mul(33).wrapping_add(unit as u32);
        n += 1;
    }
    format!("{h:08x}{n:x}")
}

/// Whether a name can stand after `#` in the braces at the end of a line.
fn named(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_:.-".contains(&b))
}

/// The name in the braces that end the line of an image.
fn label(text: &str) -> (&str, Option<&str>) {
    let braces = text.strip_suffix('}').and_then(|s| s.rsplit_once('{')).filter(|(_, id)| !id.contains('}'));
    let id = braces.and_then(|(_, id)| edges::trim(id).strip_prefix('#')).filter(|id| named(id));
    braces.zip(id).map_or((text, None), |((prefix, _), id)| (edges::trim_end(prefix), Some(id)))
}

/// Text with the character after each backslash alone.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        out.extend(if c == '\\' { chars.next().or(Some(c)) } else { Some(c) });
    }
    out
}

/// Where the parenthesis of an address closes. The text starts after the
/// one that opens it.
fn destination_end(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let blank = |i: usize| matches!(bytes.get(i), Some(b' ' | b'\t' | b'\n' | b'\r'));
    let mut i = (0..).find(|i| !blank(*i))?;
    if bytes.get(i) == Some(&b'<') {
        i += 1;
        while *bytes.get(i)? != b'>' {
            if matches!(bytes[i], b'\n' | b'<') {
                return None;
            }
            i += if bytes[i] == b'\\' { 2 } else { 1 };
        }
        i += 1;
    } else {
        let mut depth = 0;
        while let Some(c) = bytes.get(i) {
            match c {
                b'\\' => i += 1,
                c if *c <= b' ' || *c == 0x7f => break,
                b'(' => depth += 1,
                b')' if depth == 0 => break,
                b')' => depth -= 1,
                _ => (),
            }
            i += 1;
        }
        if depth != 0 {
            return None;
        }
    }
    let after = (i..).find(|i| !blank(*i))?;
    let close = match bytes.get(after)? {
        c @ (b'"' | b'\'') if after > i => Some(*c),
        b'(' if after > i => Some(b')'),
        _ => None,
    };
    let mut end = after;
    if let Some(close) = close {
        end += 1;
        while *bytes.get(end)? != close {
            end += if bytes[end] == b'\\' { 2 } else { 1 };
        }
        end = (end + 1..).find(|i| !blank(*i))?;
    }
    (bytes.get(end) == Some(&b')')).then_some(end)
}

/// The alternative text and the address of the image at the start, and
/// what follows it.
fn image_at(text: &str) -> Option<(&str, &str, &str)> {
    let words = text.strip_prefix("![")?;
    let mut depth = 1;
    let mut escaped = false;
    let close = words.find(|c| {
        match c {
            _ if escaped => {
                escaped = false;
                return false;
            }
            '\\' => escaped = true,
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => (),
        }
        depth == 0
    })?;
    let address = words[close + 1..].strip_prefix('(')?;
    let end = destination_end(address)?;
    Some((&words[..close], &address[..end], &address[end + 1..]))
}

/// The address and the title of a destination.
fn destination(text: &str) -> (String, Option<String>) {
    let text = edges::trim(text);
    let (file, rest) = match text.strip_prefix('<') {
        Some(inner) => inner.split_once('>').unwrap_or((inner, "")),
        None => text.split_once(edges::space).unwrap_or((text, "")),
    };
    let title = edges::trim(rest)
        .strip_prefix(['"', '\'', '('])
        .and_then(|s| s.strip_suffix(['"', '\'', ')']))
        .map(|s| edges::trim(&plain(s)).to_owned())
        .filter(|s| !s.is_empty());
    (plain(file), title)
}

/// The words and the label of `![words][label]`.
fn referring(text: &str) -> Option<(&str, &str)> {
    let words = text.strip_prefix("![")?;
    let end = until(words, ']')?;
    let label = words[end + 1..].strip_prefix('[')?;
    until(label, ']').filter(|&n| n + 1 == label.len()).map(|n| (&words[..end], &label[..n]))
}

pub(super) fn image(
    source: &str,
    options: &Options<'_>,
    titles: &BTreeMap<String, String>,
) -> Option<(BlockKind, Value)> {
    let (original, name) = label(source);
    let mut href = None;
    let (alt, file, title) = if let Some(inner) = original.strip_prefix('[').filter(|s| s.starts_with("![")) {
        let (alt, address, rest) = image_at(inner)?;
        let link = rest.strip_prefix("](")?;
        let end = destination_end(link).filter(|end| end + 1 == link.len())?;
        href = Some(destination(&link[..end]).0);
        let (file, title) = destination(address);
        (alt, file, title)
    } else if let Some((alt, label)) = referring(original) {
        let label = key(if label.is_empty() { alt } else { label });
        (alt, options.links.get(&label)?.clone(), titles.get(&label).cloned())
    } else {
        let (alt, address, _) = image_at(original).filter(|(.., rest)| rest.is_empty())?;
        let (file, title) = destination(address);
        (alt, file, title)
    };
    if file.is_empty() {
        return None;
    }
    let id = name.map(str::to_owned).unwrap_or_else(|| format!("gfm-image-{}", hash(source)));
    let mut model = json!({"id":id,"kind":"image","typeId":"unnumbered","file":file,"alt":edges::trim(&plain(alt)),"placement":{"position":"here"}});
    if let Some(href) = href {
        model["link"] = href.into();
    }
    if let Some(title) = title {
        model["title"] = title.into();
    }
    Some((BlockKind::Resource(id.into()), model))
}
