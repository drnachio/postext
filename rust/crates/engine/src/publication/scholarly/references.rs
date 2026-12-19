//! Numbered citations and structured CSL fields. One entry per cited
//! work, in first-use order, followed by any explicit nocite requests.
use super::{
    Finding, References,
    contrib::joined,
    metadata::{doi, first, list, s, scalar},
    xml::{Ids, escape, field, node, tag, text},
};
use crate::citations;
use serde_json::Value;
use std::collections::BTreeMap;

fn kind(key: &str) -> &'static str {
    match key {
        "article-journal" | "article" | "review" | "review-book" => "journal",
        "article-magazine" => "magazine",
        "article-newspaper" => "newspaper",
        "book" | "chapter" | "entry-encyclopedia" | "entry-dictionary" | "classic" => "book",
        "paper-conference" => "confproc",
        "thesis" => "thesis",
        "report" => "report",
        "patent" => "patent",
        "webpage" | "post-weblog" | "post" => "webpage",
        "dataset" => "data",
        "software" => "software",
        "standard" => "standard",
        "legislation" | "legal_case" => "legal-doc",
        "manuscript" => "manuscript",
        "preprint" => "preprint",
        _ => "other",
    }
}
fn names(ty: &str, people: &Value) -> String {
    let mut inner = String::new();
    for p in list(people) {
        if let Some(org) = p["literal"].as_str() {
            inner += &text("collab", org);
        } else if let Some(family) = p["family"].as_str() {
            let family = joined(&[s(&p["non-dropping-particle"]), family], " ");
            let given = joined(&[s(&p["given"]), s(&p["dropping-particle"])], " ");
            inner += &node(
                "name",
                text("surname", &family) + &text("given-names", &given) + &text("suffix", s(&p["suffix"])),
            );
        }
    }
    if inner.is_empty() {
        return inner;
    }
    tag("person-group", &[("person-group-type", ty)], inner)
}
pub(super) fn date_parts(d: &Value) -> [String; 3] {
    if let Some(p) = d["date-parts"].get(0)
        && !p[0].is_null()
    {
        return std::array::from_fn(|i| {
            let t = scalar(&p[i]);
            if i > 0 && t.len() == 1 { format!("0{t}") } else { t }
        });
    }
    let raw = first(d, &["literal", "raw"]);
    let year = raw.split(|c: char| !c.is_ascii_digit()).find_map(|s| s.get(..4)).unwrap_or("");
    [year.to_owned(), String::new(), String::new()]
}
fn page(p: &str) -> bool {
    let n = p.strip_prefix(|c: char| c.is_ascii_alphabetic()).unwrap_or(p);
    !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())
}
fn pages(value: &str) -> String {
    if page(value) {
        return text("fpage", value);
    }
    let dash = ['-', '–', '—'];
    if let Some((a, b)) = value.split_once(dash) {
        let first = a.trim();
        let last = b.trim_start_matches(dash).trim();
        if page(first) && page(last) {
            return text("fpage", first) + &text("lpage", last);
        }
    }
    text("elocation-id", value)
}
fn element(item: &Value, ty: &str, date: &[String; 3]) -> String {
    let mut inner = String::new();
    for key in ["author", "editor", "translator"] {
        inner += &names(key, &item[key]);
    }
    let title = s(&item["title"]);
    let container = s(&item["container-title"]);
    match ty {
        "book" if matches!(s(&item["type"]), "chapter" | "entry-encyclopedia" | "entry-dictionary") => {
            inner += &text("chapter-title", title);
            inner += &text("source", container);
        }
        "book" => inner += &text("source", title),
        "data" => {
            inner += &text("data-title", title);
            inner += &text("source", first(item, &["container-title", "publisher"]));
        }
        "journal" | "preprint" | "magazine" | "newspaper" | "confproc" => {
            inner += &text("article-title", title);
            inner += &text("source", container);
            if ty == "confproc" {
                inner += &text("conf-name", first(item, &["event-title", "event"]));
            }
        }
        _ if container.is_empty() => inner += &text("source", title),
        _ => {
            inner += &text("article-title", title);
            inner += &text("source", container);
        }
    }
    for (key, name) in [("edition", "edition"), ("publisher-place", "publisher-loc"), ("publisher", "publisher-name")] {
        inner += &text(name, &scalar(&item[key]));
    }
    for (key, part) in ["year", "month", "day"].into_iter().zip(date) {
        inner += &text(key, part);
    }
    inner += &text("volume", &scalar(&item["volume"]));
    inner += &text("issue", &scalar(&item["issue"]));
    let range = scalar(&item["page"]);
    inner += &pages(&range);
    if range.is_empty() && ty == "journal" {
        inner += &text("elocation-id", &scalar(&item["number"]));
    }
    inner += &text("version", &scalar(&item["version"]));
    let key = doi(s(&item["DOI"]));
    inner += &field("pub-id", key, &[("pub-id-type", "doi")]);
    for name in ["PMID", "PMCID"] {
        inner += &field("pub-id", &scalar(&item[name]), &[("pub-id-type", &name.to_ascii_lowercase())]);
    }
    inner += &text("isbn", &scalar(&item["ISBN"]));
    let url = s(&item["URL"]);
    if !url.is_empty() {
        if key.is_empty() {
            inner += &field("ext-link", url, &[("ext-link-type", "uri"), ("xlink:href", url)]);
        }
        let [y, m, d] = date_parts(&item["accessed"]);
        if !y.is_empty() {
            let iso = joined(&[&y, &m, &d], "-");
            inner += &field("date-in-citation", &iso, &[("content-type", "access-date"), ("iso-8601-date", &iso)]);
        }
    }
    tag("element-citation", &[("publication-type", ty)], inner)
}
fn mixed(item: &Value, ty: &str, date: &[String; 3]) -> String {
    let people = if item["author"].is_null() { &item["editor"] } else { &item["author"] };
    let names = list(people)
        .iter()
        .map(|p| first(p, &["family", "literal"]))
        .filter(|n| !n.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let mut inner = String::new();
    if !names.is_empty() {
        inner += &escape(&names);
        inner += ". ";
    }
    inner += &text("italic", s(&item["title"]));
    if !date[0].is_empty() {
        inner += ". ";
        inner += &escape(&date[0]);
    }
    inner += ".";
    tag("mixed-citation", &[("publication-type", ty)], inner)
}
pub(super) struct Citations {
    data: citations::References,
    numbers: BTreeMap<String, usize>,
    order: Vec<String>,
}
impl Citations {
    pub fn new(data: citations::References) -> Self {
        Self { data, numbers: BTreeMap::new(), order: Vec::new() }
    }
    fn add(&mut self, key: &str) {
        if !self.numbers.contains_key(key) && self.data.get(key).is_some() {
            self.order.push(key.to_owned());
            self.numbers.insert(key.to_owned(), self.order.len());
        }
    }
    pub fn scan(&mut self, raw: &str) {
        for key in citations::keys(raw) {
            self.add(key);
        }
    }
    pub fn contains(&self, key: &str) -> bool {
        self.data.get(key).is_some()
    }
    pub fn xref(&mut self, raw: &str, ids: &mut Ids) -> String {
        let mut targets = Vec::new();
        let mut numbers = Vec::new();
        for key in citations::keys(raw) {
            self.add(key);
            if let Some(n) = self.numbers.get(key) {
                targets.push(ids.assign("ref", key));
                numbers.push(n.to_string());
            }
        }
        if targets.is_empty() {
            return escape(raw);
        }
        tag("xref", &[("ref-type", "bibr"), ("rid", &targets.join(" "))], format!("[{}]", numbers.join(",")))
    }
    pub fn finish(&mut self) {
        if self.data.nocite().iter().any(|k| k == "*") {
            for item in self.data.items() {
                let key = s(&item["id"]);
                if !self.numbers.contains_key(key) {
                    self.order.push(key.into());
                    self.numbers.insert(key.into(), self.order.len());
                }
            }
        } else {
            for key in self.data.nocite().to_vec() {
                self.add(&key);
            }
        }
    }
    pub fn works(&self) -> Vec<Value> {
        self.order.iter().filter_map(|k| self.data.get(k)).cloned().collect()
    }
    pub fn xml(&self, ids: &mut Ids, lang: &str, mode: References, authoring: bool, out: &mut Vec<Finding>) -> String {
        if self.order.is_empty() {
            return String::new();
        }
        let title = match lang.split('-').next().unwrap_or("") {
            "es" => "Referencias",
            "pt" => "Referências",
            "fr" => "Références",
            "de" => "Literatur",
            "it" => "Bibliografia",
            "ca" => "Referències",
            _ => "References",
        };
        let mut inner = text("title", title);
        for key in &self.order {
            let Some(work) = self.data.get(key) else {
                continue;
            };
            let id = ids.assign("ref", key);
            let d = date_parts(&work["issued"]);
            let missing = list(&work["author"]).is_empty()
                && list(&work["editor"]).is_empty()
                && s(&work["publisher"]).is_empty();
            if missing || d[0].is_empty() || s(&work["title"]).is_empty() {
                out.push(Finding {
                    code: "referenceUnstructured",
                    message: format!(
                        "The reference \"{key}\" lacks an author, a title or a year: its element-citation is incomplete"
                    ),
                    path: Some(key.clone()),
                });
            }
            let ty = kind(s(&work["type"]));
            let mut entry = String::new();
            if !authoring {
                entry += &text("label", &self.numbers[key].to_string());
            }
            if mode != References::Mixed {
                entry += &element(work, ty, &d);
            }
            if mode != References::Element {
                entry += &mixed(work, ty, &d);
            }
            inner += &tag("ref", &[("id", &id)], entry);
        }
        node("ref-list", inner)
    }
}
