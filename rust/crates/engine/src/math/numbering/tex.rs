//! Scan only flat TeX command arguments used for labels and references.
//! Nested structures are never interpreted as identifiers.
use super::Numbering;
use std::ops::Range;

pub(super) fn command<'a>(tex: &'a str, name: &str, space: bool) -> Option<(Range<usize>, &'a str)> {
    let mut start = 0;
    while let Some(i) = tex[start..].find(name) {
        let at = start + i;
        let mut tail = &tex[at + name.len()..];
        if space {
            tail = tail.trim_start();
        }
        let Some(argument) = tail.strip_prefix('{') else {
            start = at + 1;
            continue;
        };
        let j = argument.find(['{', '}'])?;
        let end = tex.len() - argument.len() + j;
        if argument.as_bytes()[j] == b'}' {
            return Some((at..end + 1, argument[..j].trim()));
        }
        start = tex.len() - argument.len();
    }
    None
}
/// Iterate through explicit labels in source order. The returned offsets
/// are UTF-8 byte ranges of the complete command within the supplied TeX.
pub fn labels(tex: &str) -> impl Iterator<Item = (Range<usize>, &str)> {
    let mut i = 0;
    std::iter::from_fn(move || {
        let (range, key) = command(&tex[i..], "\\label", false)?;
        let start = range.start + i;
        i += range.end;
        Some((start..i, key))
    })
}
pub(super) fn drop_labels(tex: &str, tag: &str) -> String {
    let mut out = String::new();
    let mut end = 0;
    for (r, _) in labels(tex) {
        out += &tex[end..r.start];
        if end == 0 {
            out += tag;
        }
        end = r.end;
    }
    out += &tex[end..];
    out
}
pub(super) fn tex_text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' | '^' | '~' => continue,
            '{' | '}' | '$' | '#' | '%' | '&' | '_' => out.push('\\'),
            _ => (),
        }
        out.push(c);
    }
    out
}
pub(super) fn suppress(row: &str) -> String {
    let mut out = String::new();
    let mut end = 0;
    for (i, _) in row.match_indices('\\') {
        let tail = &row[i..];
        if let Some(after) = tail.strip_prefix("\\notag").or_else(|| tail.strip_prefix("\\nonumber"))
            && !after.starts_with(|c: char| c.is_ascii_alphabetic())
        {
            out += &row[end..i];
            end = row.len() - after.len();
        }
    }
    out += &row[end..];
    out
}
pub(super) fn environment(tex: &str) -> Option<(&str, &str, &str)> {
    let tex = tex.trim();
    let (env, mut body) = tex.strip_prefix("\\begin{")?.split_once('}')?;
    if !matches!(env.strip_suffix('*').unwrap_or(env), "align" | "alignat" | "flalign" | "gather" | "eqnarray") {
        return None;
    }
    if let Some(t) = body.strip_prefix('{')
        && let Some(i) = t.find(['{', '}'])
        && t.as_bytes()[i] == b'}'
    {
        body = &t[i + 1..];
    }
    let end = body.strip_suffix('}')?.strip_suffix(env)?.strip_suffix("\\end{")?;
    let tail = &tex[tex.len() - body.len() + end.len()..];
    Some((&tex[..tex.len() - body.len()], end, tail))
}
pub(super) fn split_rows(mut body: &str, mut visit: impl FnMut(&str)) {
    let mut braces = 0usize;
    let mut nested = 0usize;
    let mut rest = body;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '\\' => {
                if rest.starts_with("begin{") {
                    nested += 1;
                }
                if rest.starts_with("end{") {
                    nested = nested.saturating_sub(1);
                }
                if let Some(next) = rest.chars().next() {
                    rest = &rest[next.len_utf8()..];
                    if next == '\\' && braces == 0 && nested == 0 {
                        visit(&body[..body.len() - rest.len()]);
                        body = rest;
                    }
                }
            }
            '{' => braces += 1,
            '}' => braces = braces.saturating_sub(1),
            _ => (),
        }
    }
    visit(body);
}
impl Numbering {
    /// Replace references within math by the corresponding TeX text,
    /// using the formatted label for eqref and the bare number for ref.
    pub fn resolve(&self, tex: &str) -> String {
        self.resolve_if_needed(tex).into_owned()
    }
    pub(crate) fn resolve_if_needed<'a>(&self, tex: &'a str) -> std::borrow::Cow<'a, str> {
        if !tex.contains("ref") {
            return std::borrow::Cow::Borrowed(tex);
        }
        let mut out = String::new();
        let mut end = 0;
        for (i, _) in tex.match_indices('\\') {
            if i < end {
                continue;
            }
            let tail = &tex[i..];
            let eq = tail.starts_with("\\eqref");
            let name = if eq { "\\eqref" } else { "\\ref" };
            let Some(after) = tail.strip_prefix(name).and_then(|t| t.trim_start().strip_prefix('{')) else {
                continue;
            };
            let Some(n) = after.find(['{', '}']) else {
                break;
            };
            if after.as_bytes()[n] != b'}' {
                continue;
            }
            let key = after[..n].trim();
            let text = self
                .get(key)
                .or_else(|| self.elsewhere.get(key))
                .map_or(if eq { "(?)" } else { "?" }, |t| if eq { t.label.as_str() } else { t.number.as_str() });
            out += &tex[end..i];
            out += "\\text{";
            out += &tex_text(text);
            out.push('}');
            end = tex.len() - after.len() + n + 1;
        }
        if end == 0 {
            return std::borrow::Cow::Borrowed(tex);
        }
        out += &tex[end..];
        std::borrow::Cow::Owned(out)
    }
    /// TeX for semantic editions. Labels become external XML identifiers.
    pub fn unlabelled(&self, tex: &str) -> String {
        self.resolve(drop_labels(tex, "").trim())
    }
}
