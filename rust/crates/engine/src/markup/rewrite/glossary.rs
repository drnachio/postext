//! Glossary uses substitute display wording while keeping their original
//! source anchor. Definitions are read before order-dependent first uses.
use super::{Projection, Writer, fence, units};
use crate::markup::front;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Entries = BTreeMap<String, Value>;

fn entries(body: &str) -> Entries {
    let mut result = Entries::new();
    let mut lines = body.lines();
    let mut marker: Option<&str> = None;
    while let Some(line) = lines.next() {
        if let Some(m) = marker {
            if line.trim().starts_with(m) {
                marker = None;
            }
            continue;
        }
        if let Some((m, ..)) = fence(line) {
            marker = Some(m);
            continue;
        }
        if !line.trim().starts_with(":::terms") {
            continue;
        }
        let data = lines.by_ref().take_while(|line| line.trim() != ":::").collect::<Vec<_>>().join("\n");
        match front::yaml(&data) {
            Ok(Value::Object(map)) => {
                for (id, value) in map {
                    result.entry(id).or_insert(value);
                }
            }
            Ok(Value::Array(entries)) => {
                for value in entries {
                    if let Some(id) = value["id"].as_str() {
                        result.entry(id.to_owned()).or_insert(value);
                    }
                }
            }
            _ => (),
        }
    }
    result
}

struct Use<'a> {
    id: &'a str,
    own: Option<&'a str>,
    form: &'a str,
    plural: bool,
    case: &'a str,
    link: Option<bool>,
    consumed: usize,
}

fn parse(s: &str) -> Option<Use<'_>> {
    let rest = s.strip_prefix(":gls").or_else(|| s.strip_prefix(":Gls"))?;
    let plural = rest.starts_with("pl");
    let rest = rest.strip_prefix("pl").unwrap_or(rest);
    let (own, rest) = if let Some(rest) = rest.strip_prefix('[') {
        let (words, rest) = rest.split_once(']')?;
        (Some(words), rest)
    } else {
        (None, rest)
    };
    let (body, rest) = rest.strip_prefix('{')?.split_once('}')?;
    let mut u = Use {
        id: "",
        own,
        form: "",
        case: if s.starts_with(":G") { "capitalize" } else { "" },
        plural,
        link: None,
        consumed: s.len() - rest.len(),
    };
    for token in body.split_whitespace() {
        let (k, v) = token.split_once('=').unwrap_or(("", token));
        let v = v.trim_matches(['"', '\'']);
        match k {
            "id" => u.id = v,
            "form" => u.form = v,
            "case" => u.case = v,
            "plural" => u.plural = v != "false",
            "link" => u.link = Some(!matches!(v, "false" | "none")),
            "" if u.id.is_empty() => u.id = v.trim_start_matches('#'),
            "" => match v {
                "plural" => u.plural = true,
                "short" | "long" | "full" | "term" | "symbol" => u.form = v,
                "upper" | "lower" | "cap" | "capitalize" => u.case = v,
                "nolink" => u.link = Some(false),
                _ => (),
            },
            _ => (),
        }
    }
    (!u.id.is_empty()).then_some(u)
}

fn wording(u: &Use<'_>, e: &Value, first: bool, settings: &Value) -> String {
    if let Some(own) = u.own {
        return own.into();
    }
    let mut kind = e["kind"].as_str().unwrap_or("");
    if kind.is_empty() {
        kind = if e["short"].is_string() {
            "acronym"
        } else if e["symbol"].is_string() {
            "symbol"
        } else {
            "term"
        };
    }
    let plural = |word: &str, value: Option<&str>| {
        if u.plural { value.map_or_else(|| format!("{word}s"), str::to_owned) } else { word.to_owned() }
    };
    let term = e["term"].as_str().or_else(|| e["long"].as_str()).unwrap_or(u.id);
    let words = match kind {
        "symbol" if matches!(u.form, "" | "symbol") => e["symbol"].as_str().unwrap_or(term).to_owned(),
        "acronym" => {
            let short = plural(e["short"].as_str().unwrap_or(u.id), e["shortPlural"].as_str());
            let long = e["long"].as_str().map_or_else(|| short.clone(), |s| plural(s, e["longPlural"].as_str()));
            let form = if first && u.form.is_empty() {
                settings["firstUse"]["form"].as_str().unwrap_or("long-short")
            } else {
                u.form
            };
            match form {
                "full" | "long-short" if long != short => format!("{long} ({short})"),
                "short-long" if long != short => format!("{short} ({long})"),
                "long" | "term" => long,
                _ => short,
            }
        }
        _ => plural(term, e["plural"].as_str().or_else(|| e["longPlural"].as_str())),
    };
    let words = match u.case {
        "upper" => words.to_uppercase(),
        "lower" => words.to_lowercase(),
        "cap" | "capitalize" if !words.is_empty() => {
            let mut chars = words.chars();
            format!("{}{}", chars.next().unwrap().to_uppercase(), chars.as_str())
        }
        _ => words,
    };
    if first && settings["firstUse"]["italic"] == true && kind == "term" { format!("*{words}*") } else { words }
}

/// One edition's lazy glossary. A single first-use chapter per entry is
/// enough to answer out-of-order chapter requests without a prefix copy.
#[derive(Default)]
pub(crate) struct BookGlossary {
    entries: Entries,
    first: BTreeMap<String, usize>,
}

impl BookGlossary {
    pub(super) fn collect(doc: &crate::Document) -> Self {
        let mut book = Self::default();
        for chapter in doc.chapters() {
            let raw = chapter.source.text();
            if raw.contains(":::terms") {
                for (id, v) in entries(&raw) {
                    book.entries.entry(id).or_insert(v);
                }
            }
        }
        let settings = &doc.config()["glossary"];
        if !book.entries.is_empty() && settings["firstUse"]["scope"].as_str().unwrap_or("book") == "book" {
            for (i, c) in doc.chapters().enumerate() {
                let raw = c.source.text();
                if !has_uses(&raw) {
                    continue;
                }
                let fm = front::read(i, &raw, &mut vec![]);
                let mut p = super::conditions(&raw[fm.body.utf8..], doc.config());
                for id in expand_from(&mut p, settings, &book.entries, None) {
                    book.first.entry(id).or_insert(i);
                }
            }
        }
        book
    }
}
pub(crate) fn has_uses(raw: &str) -> bool {
    raw.contains(":gls") || raw.contains(":Gls")
}
pub(super) fn expand(p: &mut Projection<'_>, settings: &Value, context: Option<(&crate::Document, usize)>) {
    if let Some((doc, chapter)) = context.filter(|(doc, _)| doc.chapter_count() > 1) {
        let book = doc.glossary.get_or_init(|| BookGlossary::collect(doc));
        expand_from(p, settings, &book.entries, Some((&book.first, chapter)));
    } else {
        let own = entries(&p.text);
        expand_from(p, settings, &own, None);
    }
}
fn expand_from(
    p: &mut Projection<'_>,
    settings: &Value,
    entries: &Entries,
    before: Option<(&BTreeMap<String, usize>, usize)>,
) -> BTreeSet<String> {
    let mut out = Writer::default();
    let mut seen = BTreeSet::new();
    let mut at = 0;
    let mut terms = false;
    let mut code: Option<&str> = None;
    for raw in p.text.split_inclusive('\n') {
        let line = raw.trim_start();
        let skip = if let Some(marker) = code {
            if line.starts_with(marker) {
                code = None;
            }
            true
        } else if let Some((m, ..)) = fence(raw) {
            code = Some(m);
            true
        } else if terms {
            if line.trim() == ":::" {
                terms = false;
            }
            true
        } else if line.starts_with(":::terms") {
            terms = true;
            true
        } else {
            false
        };
        if skip {
            out.push(raw, at, false);
            at += units(raw);
            continue;
        }
        let heading = line.starts_with('#') && line.trim_start_matches('#').starts_with(' ');
        if heading && settings["firstUse"]["scope"] == "section" {
            seen.clear();
        }
        let mut last = 0;
        let mut pos = 0;
        while let Some(i) = raw[pos..].find([':', '\x60', '\\']) {
            pos += i;
            let rest = &raw[pos..];
            if rest.starts_with('\x60')
                && let Some(n) = rest[1..].find('\x60')
            {
                pos += n + 2;
                continue;
            }
            if let Some(s) = rest.strip_prefix('\\') {
                pos += 1 + s.chars().next().map_or(0, char::len_utf8);
                continue;
            }
            let Some(u) = parse(rest) else {
                pos += 1;
                continue;
            };
            out.push(&raw[last..pos], at, false);
            at += units(&raw[last..pos]);
            if let Some(entry) = entries.get(u.id) {
                let first = !heading
                    && u.own.is_none()
                    && settings["firstUse"]["scope"] != "none"
                    && !before.is_some_and(|(first, c)| first.get(u.id).is_some_and(|n| *n < c))
                    && seen.insert(u.id.to_owned());
                let words = wording(&u, entry, first, settings);
                let link = u.link.unwrap_or_else(|| match settings["link"].as_str() {
                    Some("all") => true,
                    Some("none") => false,
                    _ => first || u.own.is_some(),
                });
                if !heading {
                    let id = u.id.replace(['"', '!'], "");
                    out.push(&format!(":index{{term=\"{id}\" index=\"postext-glossary\"}}"), at, true);
                }
                if !heading && link && !words.contains(['[', ']']) {
                    out.push(&format!("[{words}](#gls-{})", u.id), at, true);
                } else {
                    out.push(&words, at, true);
                }
            } else {
                out.push(u.own.unwrap_or(u.id), at, true);
            }
            at += units(&rest[..u.consumed]);
            pos += u.consumed;
            last = pos;
        }
        out.push(&raw[last..], at, false);
        at += units(&raw[last..]);
    }
    if out.text != p.text {
        p.install(out);
    }
    seen
}
