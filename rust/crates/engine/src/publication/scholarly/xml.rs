//! Internal XML writer for scholarly interchange. Names are chosen by
//! the encoder. Text, attributes and identifier spellings are distinct.
use super::{BitsVersion, JatsVersion, TagSet};
use crate::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use unicode_normalization::UnicodeNormalization;

pub(super) fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' | '\r' => out.push(c),
            '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => (),
            _ => out.push(c),
        }
    }
    out
}
pub(super) fn attr(s: &str) -> String {
    escape(s).replace('"', "&quot;").replace('\n', "&#10;")
}
pub(super) fn tag(name: &str, attrs: &[(&str, &str)], content: impl AsRef<str>) -> String {
    let content = content.as_ref();
    let mut s = String::with_capacity(content.len() + name.len() * 2 + 5);
    s.push('<');
    s.push_str(name);
    for &(k, v) in attrs {
        if !v.is_empty() {
            write!(s, " {k}=\"{}\"", attr(v)).unwrap();
        }
    }
    if content.is_empty() {
        s.push_str("/>")
    } else {
        s.push('>');
        s.push_str(content);
        s.push_str("</");
        s.push_str(name);
        s.push('>');
    }
    s
}
pub(super) fn node(name: &str, content: impl AsRef<str>) -> String {
    tag(name, &[], content)
}
pub(super) fn field(name: &str, value: &str, attrs: &[(&str, &str)]) -> String {
    if value.is_empty() {
        return String::new();
    }
    tag(name, attrs, escape(value))
}
pub(super) fn text(name: &str, value: &str) -> String {
    field(name, value, &[])
}
pub(super) fn group(name: &str, inner: impl AsRef<str>) -> String {
    if inner.as_ref().is_empty() { String::new() } else { node(name, inner) }
}
pub(super) fn ncname(s: &str, prefix: &str) -> String {
    let mut name = String::new();
    let mut gap = false;
    for c in s.nfkd() {
        if ('\u{300}'..='\u{36f}').contains(&c) {
            continue;
        }
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
            if gap {
                name.push('-');
                gap = false;
            }
            name.push(c);
        } else {
            gap = true
        }
    }
    let base = name.trim_matches('-');
    if base.is_empty() {
        return prefix.to_owned();
    }
    if base.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        base.to_owned()
    } else {
        format!("{prefix}-{base}")
    }
}

#[derive(Default)]
pub(super) struct Ids {
    assigned: BTreeMap<(&'static str, String), String>,
    used: BTreeSet<String>,
    next: BTreeMap<String, usize>,
}
impl Ids {
    pub fn fresh(&mut self, src: &str) -> String {
        let name = ncname(src, "id");
        if self.used.insert(name.clone()) {
            return name;
        }
        let seq = self.next.entry(name.clone()).or_insert(2);
        loop {
            let s = format!("{name}-{seq}");
            *seq += 1;
            if self.used.insert(s.clone()) {
                return s;
            }
        }
    }
    pub fn assign(&mut self, kind: &'static str, src: &str) -> String {
        let key = (kind, src.to_owned());
        if let Some(s) = self.assigned.get(&key) {
            return s.clone();
        }
        let id = self.fresh(&ncname(src, kind));
        self.assigned.insert(key, id.clone());
        id
    }
}

fn element_only(name: &str) -> bool {
    matches!(
        name,
        "article"
            | "front"
            | "journal-meta"
            | "journal-title-group"
            | "article-meta"
            | "article-categories"
            | "subj-group"
            | "title-group"
            | "trans-title-group"
            | "contrib-group"
            | "contrib"
            | "author-notes"
            | "history"
            | "pub-date"
            | "date"
            | "permissions"
            | "license"
            | "abstract"
            | "trans-abstract"
            | "kwd-group"
            | "funding-group"
            | "award-group"
            | "funding-source"
            | "institution-wrap"
            | "body"
            | "back"
            | "sec"
            | "fig"
            | "table-wrap"
            | "table-wrap-foot"
            | "table"
            | "colgroup"
            | "thead"
            | "tbody"
            | "tr"
            | "list"
            | "list-item"
            | "ref-list"
            | "ref"
            | "fn-group"
            | "fn"
            | "ack"
            | "boxed-text"
            | "disp-quote"
            | "caption"
            | "verse-group"
            | "supplementary-material"
            | "name"
            | "person-group"
            | "publisher"
            | "alternatives"
            | "book"
            | "collection-meta"
            | "book-meta"
            | "book-title-group"
            | "front-matter"
            | "front-matter-part"
            | "preface"
            | "foreword"
            | "dedication"
            | "named-book-part-body"
            | "book-body"
            | "book-part"
            | "book-part-meta"
            | "book-back"
            | "toc"
            | "toc-title-group"
            | "toc-entry"
            | "index"
            | "index-title-group"
            | "index-entry"
            | "glossary"
            | "def-list"
            | "def-item"
            | "def"
    )
}
/// Only for markup emitted here. Escaped text contains no raw angle
/// brackets. Mixed text and math descendants retain their exact whitespace.
pub(super) fn document(doctype: &str, raw: &str, limit: usize) -> Result<String> {
    let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{doctype}\n");
    if raw.len() > limit {
        return Err(Error::Limit("publication bytes"));
    }
    let mut rest = raw;
    let mut stack: Vec<&str> = vec![];
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find('>').ok_or_else(|| Error::Export("incomplete scholarly markup".into()))?;
        let piece = &rest[..=end];
        let close = piece.starts_with("</");
        let body = &piece[1 + usize::from(close)..end];
        let name = body.split([' ', '/', '\t', '\n']).next().unwrap_or("");
        let indent = if close {
            if stack.pop() != Some(name) {
                return Err(Error::Export(format!("unexpected closing tag {name}")));
            }
            element_only(name) && out.ends_with('>')
        } else {
            stack.last().is_some_and(|s| element_only(s))
        };
        if indent {
            out.push('\n');
            out.extend(std::iter::repeat_n(' ', 2 * stack.len()));
        }
        if !close && !piece.ends_with("/>") {
            if stack.len() >= 256 {
                return Err(Error::Limit("scholarly element nesting"));
            }
            stack.push(name);
        }
        out.push_str(piece);
        if out.len() > limit {
            return Err(Error::Limit("publication bytes"));
        }
        rest = &rest[end + 1..];
    }
    if !stack.is_empty() || !rest.is_empty() {
        return Err(Error::Export("unfinished scholarly markup".into()));
    }
    out.push('\n');
    if out.len() > limit {
        return Err(Error::Limit("publication bytes"));
    }
    Ok(out)
}

pub(super) fn jats_doctype(set: TagSet, version: JatsVersion) -> String {
    let (version, date) = match version {
        JatsVersion::V14 => ("1.4", "20241031"),
        JatsVersion::V13 => ("1.3", "20210610"),
    };
    let (name, folder, file) = match set {
        TagSet::Publishing => ("Journal Publishing", "publishing", "journalpublishing"),
        TagSet::Archiving => ("Journal Archiving and Interchange", "archiving", "archivearticle"),
        TagSet::Authoring => ("Article Authoring", "articleauthoring", "articleauthoring"),
    };
    let v = version.replace('.', "-");
    format!(
        "<!DOCTYPE article PUBLIC \"-//NLM//DTD JATS (Z39.96) {name} DTD with MathML3 v{version} {date}//EN\" \"https://jats.nlm.nih.gov/{folder}/{version}/JATS-{file}{v}-mathml3.dtd\">"
    )
}
pub(super) fn bits_doctype(version: BitsVersion) -> String {
    let (version, date) = match version {
        BitsVersion::V22 => ("2.2", "20250930"),
        BitsVersion::V21 => ("2.1", "20220202"),
    };
    let v = version.replace('.', "-");
    format!(
        "<!DOCTYPE book PUBLIC \"-//NLM//DTD BITS Book Interchange DTD v{version} {date}//EN\" \"https://jats.nlm.nih.gov/extensions/bits/{version}/BITS-book{v}.dtd\">"
    )
}
