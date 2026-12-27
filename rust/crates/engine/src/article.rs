//! What a design prints from the front matter: `{title}`, `{publishDate}`
//! and the `article` key of a journal paper (`{authors}`, `{doi}`,
//! `{received}`…). The scholarly exports share the readers of loose values.
use crate::language::{dates, right_to_left};
use crate::{Document, ParsedChapter};
use serde_json::{Value, json};
use std::borrow::Cow;
use std::fmt::Write;

pub(crate) fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("").trim()
}
pub(crate) fn scalar(v: &Value) -> String {
    if v.is_number() { v.to_string() } else { s(v).to_owned() }
}
pub(crate) fn list(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        Value::Null => &[],
        _ => std::slice::from_ref(v),
    }
}
pub(crate) fn strings(v: &Value) -> Vec<String> {
    if v.is_string() {
        s(v).split([';', ',']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
    } else {
        list(v).iter().map(scalar).filter(|x| !x.is_empty()).collect()
    }
}
pub(crate) fn first<'a>(v: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter().map(|k| s(&v[*k])).find(|t| !t.is_empty()).unwrap_or("")
}
pub(crate) fn selected<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    if a.is_null() { b } else { a }
}
pub(crate) fn yes(v: &Value) -> bool {
    v == true || s(v).eq_ignore_ascii_case("true") || s(v).eq_ignore_ascii_case("yes")
}
pub(crate) fn set(v: &mut Value, key: &str, t: impl AsRef<str>) {
    let t = t.as_ref().trim();
    if !t.is_empty() {
        v[key] = t.into();
    }
}
pub(crate) fn clear_url<'a>(mut text: &'a str, prefixes: &[&str]) -> &'a str {
    for p in prefixes {
        if text.get(..p.len()).is_some_and(|t| t.eq_ignore_ascii_case(p)) {
            text = text[p.len()..].trim_start();
            break;
        }
    }
    text
}
pub(crate) fn doi(t: &str) -> &str {
    clear_url(t, &["doi:", "http://doi.org/", "https://doi.org/", "http://dx.doi.org/", "https://dx.doi.org/"])
}
/// The DOI of an article or, without one, that of its front matter.
pub(crate) fn own_doi(article: &Value, other: &Value) -> String {
    let text = Some(scalar(&article["doi"])).filter(|t| !t.is_empty()).unwrap_or_else(|| scalar(other));
    doi(&text).to_owned()
}
pub(crate) fn person(v: &Value) -> Option<Value> {
    let mut name = json!({});
    if v.is_object() {
        let first = |keys: &[&str]| keys.iter().map(|k| scalar(&v[*k])).find(|t| !t.is_empty()).unwrap_or_default();
        let family = first(&["family", "surname", "last"]);
        if !family.is_empty() {
            name["family"] = family.into();
            set(&mut name, "given", first(&["given", "given-names", "first"]));
            set(&mut name, "suffix", first(&["suffix"]));
            return Some(name);
        }
    }
    let raw = scalar(if v.is_object() { &v["literal"] } else { v });
    let raw = raw.as_str();
    if raw.is_empty() {
        return None;
    }
    let (family, given) = if let Some(pair) = raw.split_once(',').filter(|(l, _)| !l.is_empty()) {
        pair
    } else if let Some((given, family)) = raw.rsplit_once(' ') {
        (family, given)
    } else {
        (raw, "")
    };
    set(&mut name, "family", family);
    set(&mut name, "given", given);
    Some(name)
}

/// The fields that a design prints and that are not of a journal paper.
pub(crate) const PRINTED: [&str; 4] = ["title", "subtitle", "author", "publishDate"];

/// The front matter a design reads: the first chapter's fields over those
/// of the project.
#[derive(Clone, Copy)]
pub(crate) struct Front<'a> {
    own: &'a Value,
    project: &'a Value,
    /// Which of [PRINTED] were written as YAML dates, not as quoted text.
    dated: [bool; 4],
    locale: &'a str,
}

impl<'a> Front<'a> {
    pub fn new(doc: &'a Document, first: Option<&'a ParsedChapter>, locale: &'a str) -> Self {
        let dated = PRINTED.map(|key| {
            let field = first.and_then(|c| c.front.fields.get(key));
            field.zip(doc.chapter(0)).is_some_and(|(at, chapter)| {
                let at = at.start.utf8;
                at > 0 && chapter.source.slice(at - 1..at).is_ok_and(|mark| !matches!(&*mark, "\"" | "'"))
            })
        });
        Self { own: first.map_or(&Value::Null, |c| &c.front.metadata), project: doc.metadata(), dated, locale }
    }
    #[cfg(feature = "publication")]
    pub fn merged(meta: &'a Value, locale: &'a str) -> Self {
        Self { own: meta, project: &Value::Null, dated: [false; 4], locale }
    }

    fn value(&self, key: &str) -> &'a Value {
        self.own.get(key).or_else(|| self.project["front"].get(key)).unwrap_or(&self.project[key])
    }

    /// A field as printed: numbers and flags as written, a list joined.
    pub fn text(&self, key: &str) -> Cow<'a, str> {
        let value = self.value(key);
        if PRINTED.iter().position(|k| *k == key).is_some_and(|i| self.dated[i])
            && let Some(date) = value.as_str().filter(|d| d.len() == 10).and_then(|d| dates::long(d, self.locale))
        {
            return date.into();
        }
        match value {
            Value::String(s) => Cow::Borrowed(s),
            Value::Array(items) => {
                self.joined(items.iter().map(|v| if v.is_string() { v.as_str().unwrap().into() } else { plain(v) }))
            }
            _ => plain(value).into(),
        }
    }

    fn joined(&self, items: impl Iterator<Item = String>) -> Cow<'a, str> {
        let separator = if right_to_left(self.locale) { "، " } else { ", " };
        items.filter(|s| !s.is_empty()).collect::<Vec<_>>().join(separator).into()
    }

    /// The value of a placeholder named without its braces, or `None` for
    /// a name that does not belong to the front matter. A field the
    /// document leaves out prints nothing.
    pub fn field(&self, name: &str) -> Option<Cow<'a, str>> {
        if PRINTED.contains(&name) {
            return Some(self.text(name));
        }
        let translated = name.split_once('.').and_then(|(field, language)| {
            let field = match field {
                "translatedTitle" => "title",
                "translatedAbstract" => "abstract",
                "translatedKeywords" => "keywords",
                _ => return None,
            };
            (!language.is_empty()).then_some((field, language))
        });
        if translated.is_none() && !ARTICLE.contains(&name) {
            return None;
        }
        let article = self.value("article");
        if article.is_null() || article == false {
            return Some(Cow::Borrowed(""));
        }
        Some(match translated {
            Some((field, language)) => self.translated(article, field, language),
            None => self.article(article, name),
        })
    }

    fn translated(&self, article: &'a Value, field: &str, language: &str) -> Cow<'a, str> {
        let Some(table) = article["translations"].as_object() else { return "".into() };
        let base = |tag: &str| tag.split('-').next().unwrap_or_default().to_lowercase();
        let entry = table.iter().find(|(k, _)| k.eq_ignore_ascii_case(language)).or_else(|| {
            let mut near = table.iter().filter(|(k, _)| base(k) == base(language));
            near.next().filter(|_| near.next().is_none())
        });
        let Some((_, entry)) = entry else { return "".into() };
        if field == "keywords" { self.joined(strings(&entry[field]).into_iter()) } else { scalar(&entry[field]).into() }
    }

    fn article(&self, a: &'a Value, name: &str) -> Cow<'a, str> {
        let journal = &a["journal"];
        let title = || if journal.is_string() { s(journal).to_owned() } else { scalar(&journal["title"]) };
        let abbreviated = || Some(scalar(&journal["abbrev"])).filter(|s| !s.is_empty()).unwrap_or_else(title);
        let doi = || own_doi(a, self.value("doi"));
        match name {
            "authors" => self.authors(a).into(),
            "affiliations" => affiliations(a).into(),
            "correspondence" => {
                let mut out = String::new();
                for author in list(&a["authors"]).iter().filter(|v| yes(&v["corresponding"])) {
                    let Some(name) = named(author) else { continue };
                    out.push_str(if out.is_empty() { "" } else { "; " });
                    out.push_str(&name);
                    let email = scalar(&author["email"]);
                    if !email.is_empty() {
                        let _ = write!(out, ", {email}");
                    }
                }
                out.into()
            }
            "doi" => doi().into(),
            "doiUrl" if doi().is_empty() => "".into(),
            "doiUrl" => format!("https://doi.org/{}", doi()).into(),
            "journal" => title().into(),
            "journalAbbrev" => abbreviated().into(),
            "volume" | "issue" => scalar(&a[name]).into(),
            "pages" => pages(a).into(),
            "citation" => {
                let issue = scalar(&a["issue"]);
                let volume = scalar(&a["volume"]) + &if issue.is_empty() { issue } else { format!("({issue})") };
                let place = [volume, pages(a)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(": ");
                [abbreviated(), place].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ").into()
            }
            "received" | "accepted" | "published" => {
                let mut date = scalar(&a["dates"][name]);
                if !iso(&date) {
                    date.clear();
                }
                if date.is_empty() && name == "published" {
                    date = Some(scalar(self.value("publishDate"))).filter(|d| iso(d)).unwrap_or_default();
                }
                dates::long(&date, self.locale).unwrap_or(date).into()
            }
            "license" if a["license"].is_string() => Cow::Borrowed(a["license"].as_str().unwrap()),
            "license" => first(&a["license"], &["statement", "type", "url"]).into(),
            "keywords" => self.joined(strings(selected(&a["keywords"], self.value("keywords"))).into_iter()),
            _ => Some(scalar(&a["type"])).filter(|t| !t.is_empty()).map_or("research-article".into(), Cow::Owned),
        }
    }

    fn authors(&self, a: &Value) -> String {
        let order = numbered(a);
        let mut out = String::new();
        let mut separate = |name: &str| {
            out.push_str(if out.is_empty() { "" } else { ", " });
            out.push_str(name);
        };
        let mut found = false;
        for author in list(&a["authors"]) {
            let Some(mut name) = named(author) else { continue };
            found = true;
            if order.len() > 1 {
                let mut comma = "";
                for id in strings(selected(&author["affiliations"], &author["affiliation"])) {
                    if let Some(at) = order.iter().position(|(own, _)| *own == id) {
                        name.push_str(std::mem::replace(&mut comma, ","));
                        raised(&mut name, at + 1);
                    }
                }
            }
            if yes(&author["corresponding"]) {
                name.push('*');
            }
            separate(&name);
        }
        if !found {
            for name in strings(self.value("author")) {
                if let Some(name) = person(&Value::String(name)) {
                    separate(&full(&name))
                }
            }
        }
        out
    }
}

const ARTICLE: [&str; 17] = [
    "authors",
    "affiliations",
    "correspondence",
    "doi",
    "doiUrl",
    "journal",
    "journalAbbrev",
    "volume",
    "issue",
    "pages",
    "citation",
    "received",
    "accepted",
    "published",
    "license",
    "keywords",
    "articleType",
];

fn plain(v: &Value) -> String {
    if v.is_number() || v.is_boolean() { v.to_string() } else { s(v).to_owned() }
}
fn iso(date: &str) -> bool {
    matches!(date.len(), 4 | 7 | 10)
        && date.bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() })
}
fn pages(a: &Value) -> String {
    let (from, to) = (scalar(&a["fpage"]), scalar(&a["lpage"]));
    if from.is_empty() {
        scalar(&a["elocation"])
    } else if to.is_empty() || to == from {
        from
    } else {
        format!("{from}–{to}")
    }
}
fn full(name: &Value) -> String {
    ["given", "family", "suffix"].iter().map(|k| s(&name[*k])).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
}
fn named(author: &Value) -> Option<String> {
    let collab = s(&author["collab"]);
    if !collab.is_empty() {
        return Some(collab.to_owned());
    }
    person(selected(&author["name"], author)).map(|name| full(&name))
}
fn raised(out: &mut String, n: usize) {
    out.extend(
        n.to_string().bytes().map(|d| ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][usize::from(d - b'0')]),
    );
}

/// Affiliations in the order the authors first name them, then the ones no
/// author names. An author's number is the position in this list.
fn numbered(a: &Value) -> Vec<(String, &Value)> {
    let mut declared: Vec<(String, &Value)> = vec![];
    for (i, v) in list(&a["affiliations"]).iter().enumerate().filter(|(_, v)| v.is_string() || v.is_object()) {
        let id = Some(scalar(&v["id"])).filter(|id| !id.is_empty()).unwrap_or_else(|| format!("aff{}", i + 1));
        if !declared.iter().any(|(own, _)| *own == id) {
            declared.push((id, v));
        }
    }
    let mut out = vec![];
    for author in list(&a["authors"]) {
        for id in strings(selected(&author["affiliations"], &author["affiliation"])) {
            if let Some(at) = declared.iter().position(|(own, _)| *own == id) {
                out.push(declared.remove(at));
            }
        }
    }
    out.append(&mut declared);
    out
}
fn affiliations(a: &Value) -> String {
    let order = numbered(a);
    let mut out = String::new();
    for (i, (_, v)) in order.iter().enumerate() {
        let text = if v.is_string() { s(v).to_owned() } else { scalar(&v["text"]) };
        let line = if text.is_empty() {
            ["department", "institution", "city", "country"]
                .iter()
                .map(|k| scalar(&v[*k]))
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            text
        };
        if line.is_empty() && order.len() < 2 {
            continue;
        }
        out.push_str(if out.is_empty() { "" } else { " · " });
        if order.len() > 1 {
            raised(&mut out, i + 1);
            out.push(' ');
        }
        out.push_str(&line);
    }
    out
}

#[cfg(all(test, feature = "publication"))]
mod tests {
    use super::*;

    #[test]
    fn designs_print_the_article() {
        let meta = json!({"publishDate": "2026-05-02", "keywords": "mill, flour", "article": {
            "journal": {"title": "Journal of Examples", "abbrev": "J Ex"}, "volume": 7, "issue": "2",
            "fpage": 41, "lpage": 44, "doi": "https://doi.org/10.1000/mill",
            "dates": {"received": "2026-02", "accepted": "soon"},
            "affiliations": [{"id": "b", "institution": "Mill", "country": "ES"}, {"id": "a", "text": "Town Hall"}],
            "authors": [
                {"name": "Ana Ruiz", "affiliations": ["a", "b"], "corresponding": "yes", "email": "ana@example.org"},
                {"name": {"family": "Pérez", "given": "Luis"}, "affiliation": "b"},
                {"collab": "The Mill Group"},
            ],
            "translations": {"pt-BR": {"title": "Moinhos", "keywords": ["moinho", "farinha"]}},
        }});
        let front = Front::merged(&meta, "en");
        for (name, text) in [
            ("authors", "Ana Ruiz¹,²*, Luis Pérez², The Mill Group"),
            ("affiliations", "¹ Town Hall · ² Mill, ES"),
            ("correspondence", "Ana Ruiz, ana@example.org"),
            ("doiUrl", "https://doi.org/10.1000/mill"),
            ("citation", "J Ex 7(2): 41–44"),
            ("journal", "Journal of Examples"),
            ("received", "February 2026"),
            ("accepted", ""),
            ("published", "May 2, 2026"),
            ("license", ""),
            ("keywords", "mill, flour"),
            ("articleType", "research-article"),
            ("translatedTitle.pt", "Moinhos"),
            ("translatedKeywords.pt", "moinho, farinha"),
            ("translatedAbstract.fr", ""),
        ] {
            assert_eq!(front.field(name).as_deref(), Some(text), "{name}");
        }
        assert!(front.field("pageNumber").is_none());
        assert_eq!(Front::merged(&json!({}), "en").field("authors").as_deref(), Some(""));
    }
}
