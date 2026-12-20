//! The edition's argument-substitution macros. These are plain text
//! rewrites, not a TeX interpreter. No host commands or IO are involved.
use super::{Error, Result};
use std::{borrow::Cow, collections::BTreeMap};

const LIMIT: usize = 65_536;
const PASSES: usize = 16;

/// Compiled argument templates from the edition's math.macros setting.
/// Names are ASCII words, optionally prefixed by a backslash. An argument
/// is a balanced group, a control word, or one Unicode scalar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Macros(BTreeMap<String, (String, usize)>);
impl Macros {
    /// Compile one edition. Invalid names and non-string bodies are ignored.
    pub fn from_settings(settings: &crate::Setting) -> Self {
        let mut table = BTreeMap::new();
        if let Some(obj) = settings.as_object() {
            for (raw, v) in obj {
                let name = raw.strip_prefix('\\').unwrap_or(raw);
                if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphabetic()) {
                    continue;
                }
                let Some(body) = v.as_str() else { continue };
                let args = body.as_bytes().windows(2).filter_map(parameter).max().unwrap_or(0);
                table.insert(name.to_owned(), (body.to_owned(), args));
            }
        }
        Self(table)
    }
    /// Perform up to sixteen passes. Expansion is bounded by the same
    /// size limit as the native parser, including intermediate results.
    pub fn expand<'a>(&self, tex: &'a str) -> Result<Cow<'a, str>> {
        if tex.len() > LIMIT {
            return Err(Error::Limit("formula length"));
        }
        if self.0.is_empty() || !tex.contains('\\') {
            return Ok(Cow::Borrowed(tex));
        }
        let mut value = Cow::Borrowed(tex);
        for _ in 0..PASSES {
            let Some(next) = self.pass(&value)? else { break };
            value = Cow::Owned(next);
        }
        Ok(value)
    }
    fn pass(&self, tex: &str) -> Result<Option<String>> {
        let mut out = String::new();
        let mut rest = tex;
        let mut last = tex;
        while let Some((_, tail)) = rest.split_once('\\') {
            let start = tex.len() - tail.len() - 1;
            let name = control(tail);
            rest = &tail[name.len()..];
            let Some((body, count)) = self.0.get(name) else { continue };
            let mut args = [""; 9];
            let mut end = rest;
            let complete = args[..*count].iter_mut().all(|a| {
                let Some((arg, after)) = argument(end) else { return false };
                *a = arg;
                end = after;
                true
            });
            if !complete {
                continue;
            }
            append(&mut out, &tex[tex.len() - last.len()..start])?;
            append(&mut out, "{")?;
            let mut piece = 0;
            for (i, _) in body.match_indices('#') {
                if i - piece > LIMIT {
                    return Err(Error::Limit("formula macro expansion"));
                }
                if let Some(n) = parameter(&body.as_bytes()[i..]) {
                    append(&mut out, &body[piece..i])?;
                    append(&mut out, args[n - 1])?;
                    piece = i + 2;
                }
            }
            append(&mut out, &body[piece..])?;
            append(&mut out, "}")?;
            last = end;
            rest = end;
        }
        if out.is_empty() {
            return Ok(None);
        }
        append(&mut out, last)?;
        Ok(Some(out))
    }
}
fn append(out: &mut String, s: &str) -> Result<()> {
    if s.len() > LIMIT - out.len() {
        return Err(Error::Limit("formula macro expansion"));
    }
    out.push_str(s);
    Ok(())
}
fn parameter(bytes: &[u8]) -> Option<usize> {
    match bytes {
        [b'#', n @ b'1'..=b'9', ..] => Some((n - b'0') as usize),
        _ => None,
    }
}
fn control(s: &str) -> &str {
    let n = s.bytes().take_while(u8::is_ascii_alphabetic).count();
    if n == 0 { s.chars().next().map_or("", |c| &s[..c.len_utf8()]) } else { &s[..n] }
}
fn argument(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
    let n = match s.chars().next()? {
        '{' => {
            let mut depth = 0;
            let mut chars = s.char_indices();
            while let Some((i, c)) = chars.next() {
                match c {
                    '\\' => {
                        chars.next();
                    }
                    '{' => depth += 1,
                    '}' if depth == 1 => return Some((&s[1..i], &s[i + 1..])),
                    '}' => depth -= 1,
                    _ => (),
                }
            }
            return None;
        }
        '\\' if s.len() == 1 => return None,
        '\\' => control(&s[1..]).len() + 1,
        c => c.len_utf8(),
    };
    Some(s.split_at(n))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn edition_groups_escapes_recursion_and_limits() {
        let m = Macros::from_settings(
            &json!({"R":"\\mathbb{R}","\\pair":"#1+#2","p":"\\pair{a}b","cycle":"\\cycle","boom":"\\boom\\boom","bad-key":"xx"}),
        );
        for (src, want) in [
            (r"\p", r"{{a+b}}"),
            (r"\pair \R 🜂", r"{{\mathbb{R}}+🜂}"),
            (r"\pair{x_\{a\}}{b{c}}", r"{x_\{a\}+b{c}}"),
            (r"\\R \Red", r"\\R \Red"),
            (r"\pair{a}", r"\pair{a}"),
            (r"\pair xy \pair{z", r"{x+y} \pair{z"),
        ] {
            assert_eq!(m.expand(src).unwrap(), want);
        }
        assert_eq!(m.expand(r"\cycle").unwrap().len(), 38);
        assert!(matches!(m.expand(r"\boom"), Err(Error::Limit(_))));
    }
}
