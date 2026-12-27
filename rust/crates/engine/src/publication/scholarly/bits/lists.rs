//! Resolve index destinations before emission, and drop dangling pointers
//! after all front and body matter has been written.
use super::super::metadata::{first, s};
use super::{Item, Piece, Writer, escape, node, tag, text};
use crate::{
    BlockKind, Error, Result,
    language::collate::{Collator, Han},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn title<'n>(lang: &str, kind: &'n str) -> &'n str {
    let i = match lang.split(['-', '_']).next().unwrap_or(lang) {
        "es" => 1,
        "pt" => 2,
        "fr" => 3,
        "de" => 4,
        "it" => 5,
        "ca" => 6,
        _ => 0,
    };
    (match kind {
        "toc" => ["Contents", "Índice", "Sumário", "Table des matières", "Inhalt", "Indice", "Índex"],
        "index" => {
            ["Index", "Índice analítico", "Índice remissivo", "Index", "Register", "Indice analitico", "Índex analític"]
        }
        "main" => ["Glossary", "Glosario", "Glossário", "Glossaire", "Glossar", "Glossario", "Glossari"],
        "abbreviations" => [
            "Abbreviations",
            "Abreviaturas",
            "Abreviaturas",
            "Abréviations",
            "Abkürzungen",
            "Abbreviazioni",
            "Abreviatures",
        ],
        "symbols" => ["Symbols", "Símbolos", "Símbolos", "Symboles", "Symbole", "Simboli", "Símbols"],
        _ => return kind,
    })[i]
}
/// Entries in the order of the text, which those that file alike keep.
#[derive(Default)]
struct Level {
    list: Vec<Entry>,
    named: BTreeMap<String, usize>,
}
impl Level {
    fn entry(&mut self, term: String) -> &mut Entry {
        let at = *self.named.entry(term).or_insert_with_key(|term| {
            self.list.push(Entry { term: term.clone(), ..Entry::default() });
            self.list.len() - 1
        });
        &mut self.list[at]
    }
}
#[derive(Default)]
struct Entry {
    term: String,
    sort: String,
    rids: Vec<String>,
    see: Vec<String>,
    also: Vec<String>,
    children: Level,
}
fn entries(level: &Level, order: &Collator, limit: usize) -> Result<String> {
    let mut list = level.list.iter().collect::<Vec<_>>();
    // Accents and capitals do not count.
    list.sort_by_cached_key(|e| order.key(if e.sort.is_empty() { &e.term } else { &e.sort }).letters);
    let mut xml = String::new();
    for e in list {
        let mut v = String::new();
        for rid in &e.rids {
            v += &tag("nav-pointer", &[("rid", rid)], "");
        }
        for t in &e.see {
            v += &text("see-entry", t);
        }
        for t in &e.also {
            v += &text("see-also-entry", t);
        }
        v += &entries(&e.children, order, limit)?;
        if !v.is_empty() {
            xml += &node("index-entry", text("term", &e.term) + &v);
        }
        if xml.len() > limit {
            return Err(Error::Limit("publication bytes"));
        }
    }
    Ok(xml)
}
/// The order of the entries, by reading or strokes in Chinese.
fn filing(lang: &str) -> Collator {
    let tag = lang.to_lowercase();
    let traditional = ["hant", "tw", "hk", "mo"].iter().any(|part| tag.split(['-', '_']).any(|p| p == *part));
    let han = tag.starts_with("zh").then_some(if traditional { Han::Strokes } else { Han::Pinyin });
    Collator::new(lang, han)
}
fn add(list: &mut Vec<String>, value: &str) {
    if !value.is_empty() && !list.iter().any(|k| k == value) {
        list.push(value.to_owned());
    }
}
fn kind(v: &Value) -> &str {
    match s(&v["kind"]) {
        "" if !s(&v["short"]).is_empty() && !s(&v["long"]).is_empty() => "acronym",
        "" if !s(&v["symbol"]).is_empty() => "symbol",
        name => name,
    }
}
fn headword<'s>(v: &'s Value, id: &'s str) -> &'s str {
    let term = match kind(v) {
        "acronym" => first(v, &["short", "term"]),
        "symbol" => first(v, &["symbol", "term"]),
        _ => first(v, &["term", "long"]),
    };
    if term.is_empty() { id } else { term }
}
impl Writer<'_> {
    pub(super) fn plan_lists(&mut self, items: &[Item<'_>]) -> Result<Vec<String>> {
        let mut order = vec![];
        let mut count = 0;
        for i in items {
            if i.b.annotations.iter().any(|a| &*a.name == "index")
                && matches!(i.b.kind, BlockKind::Paragraph | BlockKind::ListItem(..) | BlockKind::Quote)
            {
                count += 1;
                self.index.insert(i.id, self.ids.fresh(&format!("idx{count}")));
            }
            if matches!(&i.b.kind,BlockKind::Directive(n) if &**n=="terms")
                && let Some(model) = i.b.model.as_deref()
            {
                let mut insert = |name: &str, v: &Value| {
                    if !name.is_empty() && !self.terms.contains_key(name) && v.is_object() {
                        let id = self.ids.fresh(&format!("gls-{name}"));
                        order.push(name.to_owned());
                        self.terms.insert(name.to_owned(), (id, v.clone()));
                    }
                };
                match model {
                    Value::Array(a) => {
                        for v in a {
                            insert(s(&v["id"]), v);
                        }
                    }
                    Value::Object(o) => {
                        for (name, v) in o {
                            insert(name, v);
                        }
                    }
                    _ => (),
                }
                self.guard(0)?;
            }
        }
        Ok(order)
    }
    pub(super) fn glossary(&mut self, order: &[String], heading: Option<(String, String)>) -> Result<String> {
        if order.is_empty() {
            return Ok(String::new());
        }
        let mut lists: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        let mut names = vec![];
        for name in order {
            let v = &self.terms[name].1;
            let list = match s(&v["list"]) {
                "" => match kind(v) {
                    "acronym" => "abbreviations",
                    "symbol" => "symbols",
                    _ => "main",
                },
                name => name,
            };
            if !lists.contains_key(list) {
                names.push(list.to_owned());
            }
            lists.entry(list.to_owned()).or_default().push(name);
        }
        let multiple = names.len() > 1;
        let (id, caption) = heading.unwrap_or_else(|| {
            (String::new(), title(&self.lang, if multiple { "main" } else { &names[0] }).to_owned())
        });
        let mut out = text("title", &caption);
        let by = filing(&self.lang);
        for name in names {
            let list = lists.get_mut(&name).unwrap();
            if name != "symbols" {
                list.sort_by_cached_key(|id| {
                    let v = &self.terms[*id].1;
                    let sort = first(v, &["sort", "yomi"]);
                    by.key(if sort.is_empty() { headword(v, id) } else { sort }).letters
                });
            }
            let mut defs = String::new();
            for id in list {
                let (rid, v) = &self.terms[*id];
                let head = headword(v, id).to_owned();
                let mut fields = vec![];
                if kind(v) == "acronym" {
                    fields.push(s(&v["long"]).to_owned());
                }
                fields.push(s(&v["description"]).to_owned());
                if kind(v) == "symbol" && !s(&v["unit"]).is_empty() {
                    fields.push(format!("({})", s(&v["unit"])));
                }
                fields.retain(|v| !v.is_empty());
                let rid = rid.clone();
                let mut t = tag("term", &[("id", &rid)], self.snippet(&head, " ")?);
                if !fields.is_empty() {
                    t += &node("def", node("p", self.snippet(&fields.join(". "), " ")?));
                }
                defs += &node("def-item", t);
                self.guard(defs.len())?;
            }
            let xml = node("def-list", defs);
            if multiple {
                let title = if name == "main" { String::new() } else { text("title", title(&self.lang, &name)) };
                out += &node("glossary", title + &xml);
            } else {
                out += &xml;
            }
        }
        Ok(tag("glossary", &[("id", &id)], out))
    }
    pub(super) fn index_xml(
        &mut self,
        items: &[Item<'_>],
        pieces: &[Piece<'_, '_>],
        front: &str,
        body: &str,
    ) -> Result<String> {
        let written: BTreeSet<_> = [front, body]
            .into_iter()
            .flat_map(|xml| xml.split(" id=\"").skip(1).filter_map(|s| s.split_once('"').map(|(id, _)| id)))
            .collect();
        let mut indexes = BTreeMap::<&str, Level>::new();
        let mut unplaced = 0;
        let config = self.book.document.config();
        for i in items {
            let rid = self.index.get(&i.id).or_else(|| self.heads.get(&i.id).map(|h| &h.xml_id));
            for a in i.b.annotations.iter().filter(|a| &*a.name == "index") {
                let get = |key: &str| a.attrs.get(key).map_or("", |s| s.trim());
                let name = get("index");
                if name == "postext-glossary" {
                    continue;
                }
                let path = crate::layout::book_index::path(a, config);
                if path.is_empty() {
                    continue;
                }
                let mut level = indexes.entry(name).or_default();
                let mut path = path.into_iter().peekable();
                let mut depth = 0;
                while let Some(part) = path.next() {
                    depth += 1;
                    if depth > 32 {
                        return Err(Error::Limit("index depth"));
                    }
                    let e = level.entry(part);
                    if path.peek().is_none() {
                        let sort =
                            ["yomi", "reading", "sort"].map(get).into_iter().find(|s| !s.is_empty()).unwrap_or("");
                        if !sort.is_empty() {
                            e.sort = sort.to_owned();
                        }
                        add(&mut e.see, get("see"));
                        add(&mut e.also, get("seealso"));
                        if get("see").is_empty() {
                            if let Some(id) = rid.filter(|id| written.contains(id.as_str())) {
                                add(&mut e.rids, id);
                            } else {
                                unplaced += 1;
                            }
                        }
                    }
                    level = &mut e.children;
                }
            }
        }
        if unplaced > 0 {
            let (suffix, whose) = if unplaced == 1 { ("", "its entry has") } else { ("s", "their entries have") };
            self.warn("indexMarkUnplaced",format!("{unplaced} index mark{suffix} in text the BITS file cannot point to (a caption, a box heading): {whose} no pointer"),None);
        }
        let by = filing(&self.lang);
        let mut xml = String::new();
        let mut indexes: Vec<_> = indexes.into_iter().collect();
        indexes.sort_by_cached_key(|(name, _)| by.key(name));
        for (name, level) in indexes {
            let entries = entries(&level, &by, self.asset_budget)?;
            if entries.is_empty() {
                continue;
            }
            let heading = pieces.iter().filter(|p| p.list == "index" && p.index == name).find_map(|p| self.head(p));
            let (id, caption) = heading.map_or(("", title(&self.lang, "index")), |h| (&*h.xml_id, &*h.title));
            xml += &tag(
                "index",
                &[("id", id), ("index-type", name)],
                node("index-title-group", node("title", escape(caption))) + &entries,
            );
        }
        Ok(xml)
    }
}
