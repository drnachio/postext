//! Native bibliography input. References are kept in CSL-JSON form so
//! extension fields, script-specific names and date ranges survive export.
//! The reader never executes TeX or contacts a bibliographic service.
mod bibtex;
#[cfg(feature = "csl")]
pub mod csl;
mod item;
mod latex;
mod names;

use crate::{BlockKind, Diagnostic, ParsedChapter, Result};
pub use bibtex::{Bibliography, BibtexIssue, parse_bibtex};
pub use latex::latex_to_text;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn date(v: &Value, depth: usize) -> Option<Value> {
    if depth > 20 {
        return None;
    }
    if v.is_number() {
        return Some(json!({"date-parts":[[v]]}));
    }
    if let Some(s) = v.as_str() {
        return Some(item::iso(s.trim(), true).map_or_else(|| json!({"literal":s}), |d| json!({"date-parts":[d]})));
    }
    if let Some(list) = v.as_array() {
        let first = date(list.first()?, depth + 1)?;
        if let Some(second) = list.get(1).and_then(|v| date(v, depth + 1))
            && let (Some(a), Some(b)) = (first["date-parts"].get(0), second["date-parts"].get(0))
        {
            return Some(json!({"date-parts":[a,b]}));
        }
        return Some(first);
    }
    if ["date-parts", "raw", "literal"].iter().any(|k| !v[k].is_null()) {
        return Some(v.clone());
    }
    if v.get("year").is_some() {
        let parts: Vec<_> = ["year", "month", "day"]
            .into_iter()
            .filter_map(|k| v.get(k))
            .map(|x| x.as_str().map_or_else(|| x.clone(), |s| json!(s.parse::<i32>().ok())))
            .collect();
        return Some(json!({"date-parts":[parts]}));
    }
    None
}
fn name_field(key: &str) -> bool {
    matches!(
        key,
        "author"
            | "editor"
            | "translator"
            | "container-author"
            | "collection-editor"
            | "composer"
            | "director"
            | "interviewer"
            | "recipient"
            | "reviewed-author"
            | "editorial-director"
            | "illustrator"
            | "chair"
            | "compiler"
            | "contributor"
            | "curator"
            | "executive-producer"
            | "guest"
            | "host"
            | "narrator"
            | "organizer"
            | "performer"
            | "producer"
            | "script-writer"
            | "series-creator"
    )
}

/// Normalize a CSL-YAML or CSL-JSON record while retaining unknown keys.
/// Returns None when the record has no usable citation key.
pub fn normalize(item: &Value) -> Option<Value> {
    let obj = item.as_object()?;
    let key = obj.get("id").filter(|v| !v.is_null()).or_else(|| obj.get("citation-key"))?;
    let id = match key {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    if id.is_empty() {
        return None;
    }
    let mut out = json!({"id":id,"type":item["type"].as_str().unwrap_or("book")});
    for (key, v) in obj {
        match key.as_str() {
            "id" | "type" => continue,
            "issued" | "accessed" | "event-date" | "original-date" | "submitted" | "available-date" => {
                if let Some(d) = date(v, 0) {
                    out[key] = d;
                }
            }
            k if name_field(k) => {
                let people: Vec<_> = as_list(v).iter().filter_map(names::normalize).collect();
                if !people.is_empty() {
                    out[key] = Value::Array(people);
                }
            }
            _ if v.is_number() => out[key] = v.to_string().into(),
            _ if !v.is_null() => out[key] = v.clone(),
            _ => (),
        }
    }
    Some(out)
}
fn as_list(v: &Value) -> &[Value] {
    v.as_array().map_or_else(|| std::slice::from_ref(v), Vec::as_slice)
}
fn id_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
fn punctuation(c: char) -> bool {
    ":.#$%&-+?<>~/".contains(c)
}
pub(crate) fn east(c: char) -> bool {
    use unicode_script::{Script, UnicodeScript};
    matches!(c.script(), Script::Han | Script::Hangul | Script::Katakana | Script::Hiragana)
}
pub(crate) fn key(tail: &str) -> Option<&str> {
    let first = tail.chars().next().filter(|c| id_char(*c))?;
    let mixed = east(first);
    let mut end = first.len_utf8();
    let mut was_punct = false;
    for (off, c) in tail.char_indices().skip(1) {
        if id_char(c) && (mixed || !east(c)) {
            end = off + c.len_utf8();
            was_punct = false;
        } else if punctuation(c) && !was_punct {
            was_punct = true;
        } else {
            break;
        }
    }
    Some(&tail[..end])
}
pub(crate) fn cluster_item(part: &str) -> Option<(&str, bool, &str, &str)> {
    for (i, _) in part.match_indices('@') {
        let prev = &part[..i];
        let head = prev.strip_suffix('-').unwrap_or(prev);
        if head.chars().next_back().is_some_and(|c| !(c.is_whitespace() || "[(".contains(c))) {
            continue;
        }
        let rest = &part[i + 1..];
        if let Some(id) = key(rest) {
            return Some((head.trim(), head.len() != prev.len(), id, &rest[id.len()..]));
        }
    }
    None
}
/// Extract citation keys from authored clusters or narrative citations.
/// Keys containing Unicode letters and internal punctuation are preserved.
pub fn keys(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices('@').filter_map(move |(i, _)| {
        let head = text[..i].strip_suffix('-').unwrap_or(&text[..i]);
        if head.chars().next_back().is_some_and(|c| !(c.is_whitespace() || "[(;".contains(c))) {
            return None;
        }
        key(&text[i + 1..])
    })
}

/// The works of one edition. The first occurrence of a key wins.
#[derive(Debug, Default)]
pub struct References {
    items: Vec<Value>,
    index: BTreeMap<String, usize>,
    pub(crate) nocite: Vec<String>,
    diagnostics: Vec<Diagnostic>,
}
impl References {
    /// Read front matter and structured or BibTeX blocks in chapter order.
    pub fn from_chapters<'a>(chapters: impl IntoIterator<Item = &'a ParsedChapter>) -> Result<Self> {
        let mut result = Self::default();
        for chapter in chapters {
            let fm = &chapter.front.metadata;
            if let Some(list) = fm["references"].as_array() {
                for item in list.iter().filter_map(normalize) {
                    result.add(item);
                }
            }
            for field in as_list(&fm["nocite"]).iter().filter_map(Value::as_str) {
                for (i, _) in field.match_indices('@') {
                    let tail = &field[i + 1..];
                    if tail.starts_with('*') {
                        result.nocite.push("*".into());
                    } else if tail.starts_with(id_char) {
                        let len = tail.find(|c| !id_char(c) && !punctuation(c)).unwrap_or(tail.len());
                        result.nocite.push(tail[..len].to_owned());
                    }
                }
            }
            for (i, b) in chapter.blocks().enumerate() {
                if !matches!(&b.kind,BlockKind::Directive(name) if &**name=="references") {
                    continue;
                }
                let Some(v) = b.model.as_deref() else {
                    continue;
                };
                let mut warn = |message: String| {
                    let mut d = Diagnostic::warning("unreadableReferences", message);
                    d.source = chapter.range(i);
                    result.diagnostics.push(d);
                };
                if let Some(src) = v["source"].as_str()
                    && matches!(v["format"].as_str(), Some("bibtex" | "biblatex" | "bib"))
                {
                    let read = parse_bibtex(src)?;
                    for issue in read.issues {
                        warn(issue.message);
                    }
                    for item in read.items {
                        result.add(item);
                    }
                } else if let Some(message) = v["error"].as_str().filter(|_| v.get("raw").is_some()) {
                    warn(message.into());
                } else {
                    let data = v.get("references").filter(|d| d.is_array()).unwrap_or(v);
                    for item in as_list(data).iter().filter_map(normalize) {
                        result.add(item);
                    }
                }
            }
        }
        Ok(result)
    }
    pub(crate) fn add(&mut self, item: Value) {
        if let Some(key) = item["id"].as_str()
            && !self.index.contains_key(key)
        {
            self.index.insert(key.into(), self.items.len());
            self.items.push(item);
        }
    }
    /// Look up a work by its exact citation key.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.index.get(key).map(|i| &self.items[*i])
    }
    /// Normalized works in their original order.
    pub fn items(&self) -> &[Value] {
        &self.items
    }
    /// Family names and unparsed names of all the people of these works.
    #[cfg(feature = "csl")]
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        let fields = self.items.iter().filter_map(Value::as_object).flat_map(|item| item.values());
        fields
            .filter_map(Value::as_array)
            .flatten()
            .flat_map(|person| [&person["family"], &person["literal"]])
            .filter_map(Value::as_str)
    }
    /// Additional works requested in the bibliography. An asterisk means all.
    pub fn nocite(&self) -> &[String] {
        &self.nocite
    }
    /// Incomplete records and malformed inputs, with source anchors.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
}
