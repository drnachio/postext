use crate::{Error, Result, Snapshot};
use serde_json::Value;
use std::borrow::Cow;
use uuid::Uuid;

/// Metadata shared by publication writers. Nonempty values override
/// front matter and project values. Empty lists inherit the source lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    /// Publication title.
    pub title: String,
    /// Optional subtitle.
    pub subtitle: String,
    /// Creators in reading order.
    pub creators: Vec<String>,
    /// BCP 47 content language.
    pub language: String,
    /// ISBN, URI or other stable identifier.
    pub identifier: String,
    /// Publication date, independent of file creation time.
    pub date: String,
    /// Modification time in UTC, e.g. 2026-01-01T00:00:00Z.
    pub modified: String,
    /// Imprint or publishing organization.
    pub publisher: String,
    /// Rights statement.
    pub rights: String,
    /// Plain-language description.
    pub description: String,
    /// Subjects in declared order.
    pub subjects: Vec<String>,
}
/// The words of a value. YAML reads `isbn: 9780306406157` and
/// `title: 1984` as numbers.
fn text(v: &Value) -> Option<Cow<'_, str>> {
    match v {
        Value::Number(n) => Some(n.as_i64().map_or_else(|| n.to_string(), |n| n.to_string()).into()),
        Value::Bool(b) => Some(b.to_string().into()),
        _ => {
            let words = v.as_str().or_else(|| v["text"].as_str()).or_else(|| v["name"].as_str());
            words.map(str::trim).filter(|s| !s.is_empty()).map(Cow::Borrowed)
        }
    }
}
fn list(v: &Value) -> Vec<String> {
    if let Some(a) = v.as_array() {
        a.iter()
            .filter_map(|x| {
                text(x).map(Cow::into_owned).or_else(|| {
                    let parts: Vec<_> =
                        ["given", "givenNames", "family", "surname"].into_iter().filter_map(|k| text(&x[k])).collect();
                    (!parts.is_empty()).then(|| parts.join(" "))
                })
            })
            .collect()
    } else {
        text(v).map_or_else(Vec::new, |s| vec![s.into_owned()])
    }
}
/// The authors of an article as they are read, "Ada Lovelace" for an author
/// written as "Lovelace, Ada".
pub(super) fn article_authors(article: &Value) -> Vec<String> {
    let name = |p: &Value| {
        let n = &p["name"];
        if let Some(s) = p["collab"].as_str().or_else(|| n["literal"].as_str()) {
            return s.to_owned();
        }
        let parts = ["given", "family", "suffix"].map(|k| n[k].as_str().unwrap_or_default().trim());
        parts.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
    };
    let all = article["authors"].as_array().into_iter().flatten();
    all.map(name).filter(|s| !s.is_empty()).collect()
}
fn uuid(name: &str) -> String {
    format!("urn:uuid:{}", Uuid::new_v5(&Uuid::NAMESPACE_URL, name.as_bytes()))
}
fn identifier(raw: &str) -> String {
    let raw = raw.trim();
    let s: String = raw.chars().filter(|c| *c != '-' && !c.is_whitespace()).collect();
    if s.is_ascii()
        && (s.len() == 10 || s.len() == 13 && (s.starts_with("978") || s.starts_with("979")))
        && s[..s.len() - 1].bytes().all(|c| c.is_ascii_digit())
        && s.ends_with(|c: char| c.is_ascii_digit() || matches!(c, 'X' | 'x'))
    {
        format!("urn:isbn:{}", s.to_ascii_uppercase())
    } else {
        raw.to_owned()
    }
}
fn valid_stamp(s: &str) -> bool {
    if s.len() != 20 || !s.is_ascii() {
        return false;
    }
    let b = s.as_bytes();
    if b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' {
        return false;
    }
    let n = |start: usize, len: usize| {
        let v = &s[start..start + len];
        if v.bytes().all(|c| c.is_ascii_digit()) { v.parse::<usize>().unwrap_or(10000) } else { 10000 }
    };
    is_day(n(0, 4), n(5, 2), n(8, 2)) && n(11, 2) < 24 && n(14, 2) < 60 && n(17, 2) < 60
}
/// Whether the rights to mine the text are reserved, by TDMRep, and the
/// address of the policy of the publisher. None when a book says neither.
pub(super) fn reservation(tdm: &Value) -> Option<(bool, &str)> {
    let v = if tdm.is_object() { &tdm["reservation"] } else { tdm };
    let written = v.as_str().map(str::trim);
    let yes = v == true || v == 1 || written == Some("1");
    if !yes && v != false && v != 0 && written != Some("0") {
        return None;
    }
    let policy = tdm["policy"]
        .as_str()
        .map(str::trim)
        .filter(|p| yes && (p.starts_with("https://") || p.starts_with("http://")) && super::book::external(p));
    Some((yes, policy.unwrap_or_default()))
}
/// Whether the calendar has this day.
pub(super) fn is_day(year: usize, month: usize, day: usize) -> bool {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    (1..=9999).contains(&year) && (1..=days).contains(&day)
}
/// A language tag as it is written: `en-GB`, `sr-Latn`.
fn canonical(tag: &str) -> String {
    let mut out = String::with_capacity(tag.len());
    let mut special = false;
    for (i, part) in tag.trim().split(['-', '_']).enumerate() {
        if i > 0 {
            out.push('-');
        }
        let part = part.to_ascii_lowercase();
        let letters = part.bytes().all(|c| c.is_ascii_alphabetic());
        match part.get(1..) {
            Some(rest) if i > 0 && !special && letters && part.len() == 4 => {
                out.push_str(&part[..1].to_ascii_uppercase());
                out.push_str(rest);
            }
            _ if i > 0 && !special && letters && part.len() == 2 => out.push_str(&part.to_ascii_uppercase()),
            _ => out.push_str(&part),
        }
        special |= part.len() == 1;
    }
    out
}
impl Metadata {
    /// Resolve an edition's metadata. A missing modification time is
    /// represented by the Unix epoch, without consulting the system clock.
    pub fn resolve(&self, view: &Snapshot) -> Result<Self> {
        let fm = view.chapter(0).map(|c| &c.front.metadata).unwrap_or(&Value::Null);
        self.for_document(view.document(), fm)
    }
    pub(super) fn for_document(&self, d: &crate::Document, fm: &Value) -> Result<Self> {
        let meta = d.metadata();
        let article = &fm["article"];
        let pick = |given: &str, values: &[&Value], fallback: &str| {
            if given.trim().is_empty() {
                values.iter().find_map(|v| text(v)).map_or_else(|| fallback.to_owned(), Cow::into_owned)
            } else {
                given.trim().to_owned()
            }
        };
        let title = pick(&self.title, &[&fm["title"], &article["title"]], d.name());
        let language = pick(&self.language, &[&d.config()["locale"], &fm["lang"]], d.locale());
        let language = canonical(&language);
        if language.is_empty()
            || language.split('-').any(|s| s.is_empty() || s.len() > 8 || !s.bytes().all(|c| c.is_ascii_alphanumeric()))
        {
            return Err(Error::Configuration("publication language".into()));
        }
        let mut creators = self.creators.clone();
        let mut subjects = self.subjects.clone();
        if creators.is_empty() {
            if article["authors"].is_array() {
                creators = article_authors(&super::scholarly::article_metadata(fm).0);
            }
            if creators.is_empty() {
                creators = [&article["authors"], &fm["author"], &fm["authors"], &meta["authors"]]
                    .into_iter()
                    .map(list)
                    .find(|v| !v.is_empty())
                    .unwrap_or_default()
            }
        }
        if subjects.is_empty() {
            subjects = list(&fm["keywords"]);
            if subjects.is_empty() {
                subjects = list(&article["keywords"])
            }
        }
        let mut id = pick(
            &self.identifier,
            &[&fm["isbn"], &fm["identifier"], &meta["identifier"], &d.manifest()["identifier"]],
            "",
        );
        if id.is_empty() {
            if let Some(doi) = text(&article["doi"]) {
                id = format!("doi:{doi}")
            } else if let Some(preset) = d.manifest()["id"].as_str().filter(|&s| s != "book") {
                id = uuid(&format!("postext-sandbox:preset:{preset}:{}", d.locale()))
            } else {
                let mut key = format!("postext-epub\n{}", title.trim());
                for c in &creators {
                    key.push('\n');
                    key.push_str(c.trim())
                }
                key.push('\n');
                key.push_str(&language.trim().to_lowercase());
                id = uuid(&key);
            }
        }
        let modified = if self.modified.is_empty() { "1970-01-01T00:00:00Z" } else { self.modified.as_str() };
        if !valid_stamp(modified) {
            return Err(Error::Configuration("expected UTC modification time YYYY-MM-DDThh:mm:ssZ".into()));
        }
        Ok(Self {
            title,
            language,
            creators,
            identifier: identifier(&id),
            subjects,
            modified: modified.into(),
            subtitle: pick(&self.subtitle, &[&fm["subtitle"]], ""),
            date: pick(&self.date, &[&article["dates"]["published"], &fm["publishDate"], &fm["date"]], ""),
            publisher: pick(&self.publisher, &[&fm["publisher"], &article["journal"]["publisher"]], ""),
            rights: pick(
                &self.rights,
                &[
                    &fm["rights"],
                    &article["license"]["statement"],
                    &article["copyright"]["statement"],
                    &fm["copyright"],
                    &fm["license"],
                ],
                "",
            ),
            // What the project says of itself, for a shelf of samples, is no
            // description of the book.
            description: pick(&self.description, &[&fm["description"], &fm["abstract"], &article["abstract"]], ""),
        })
    }
}
