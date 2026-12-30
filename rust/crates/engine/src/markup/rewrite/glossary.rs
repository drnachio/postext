//! Glossary uses substitute display wording while keeping their original
//! source anchor. Definitions are read before order-dependent first uses.
use super::{Projection, Writer, fence, units};
use crate::markup::front;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Entries = BTreeMap<String, Value>;

/// What an entry is, which sets the form of its uses.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Term,
    Acronym,
    Symbol,
}

/// A field of an entry. YAML reads a bare number as one.
pub(crate) fn field(e: &Value, key: &str) -> Option<String> {
    match &e[key] {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.as_f64().map_or_else(|| n.to_string(), |n| n.to_string())),
        _ => None,
    }
}

pub(crate) fn kind(e: &Value) -> Kind {
    match e["kind"].as_str() {
        Some("term") => Kind::Term,
        Some("acronym") => Kind::Acronym,
        Some("symbol") => Kind::Symbol,
        _ if field(e, "short").is_some() => Kind::Acronym,
        _ if field(e, "symbol").is_some() => Kind::Symbol,
        _ => Kind::Term,
    }
}

/// The word an entry is looked up by.
pub(crate) fn headword(id: &str, e: &Value) -> String {
    let own = match kind(e) {
        Kind::Acronym => field(e, "short"),
        Kind::Symbol => field(e, "symbol"),
        Kind::Term => None,
    };
    own.or_else(|| field(e, "term")).unwrap_or_else(|| id.into())
}

/// The definition of an entry on its own, beside the text or in a note.
pub(crate) fn definition(id: &str, e: &Value, head: bool) -> Option<String> {
    let folded = |s: String| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let written = |s: &String| !s.is_empty();
    let kind = kind(e);
    let long = || field(e, "long").filter(|_| kind == Kind::Acronym);
    let mut out = field(e, "description").map(folded).filter(written).or_else(long).filter(written)?;
    if let Some(unit) = field(e, "unit").filter(written).filter(|_| kind == Kind::Symbol) {
        out += &format!(" ({unit})");
    }
    Some(if head { format!("**{}** {out}", headword(id, e)) } else { out })
}

/// The uses whose definition found no room in the margin, by chapter, entry
/// and number among the uses of that entry. A footnote defines them.
pub(crate) type Footnoted = BTreeSet<(usize, String, usize)>;

fn entries(body: &str) -> Entries {
    let mut result = Entries::new();
    for (id, value) in ordered(body) {
        result.entry(id).or_insert(value);
    }
    result
}

/// The entries of a text in the order in which they are written, with those
/// that repeat a name.
pub(super) fn ordered(body: &str) -> Vec<(String, Value)> {
    let mut result = vec![];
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
                result.extend(map);
            }
            Ok(Value::Array(entries)) => {
                for value in entries {
                    if let Some(id) = field(&value, "id") {
                        result.push((id, value));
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
    let kind = kind(e);
    let get = |key: &str| field(e, key);
    let plural =
        |word: String, value: Option<String>| if u.plural { value.unwrap_or_else(|| format!("{word}s")) } else { word };
    let term = get("term").or_else(|| get("long")).unwrap_or_else(|| u.id.into());
    let words = match kind {
        Kind::Symbol if matches!(u.form, "" | "symbol") => get("symbol").unwrap_or(term),
        Kind::Acronym => {
            let short = plural(get("short").unwrap_or_else(|| u.id.into()), get("shortPlural"));
            let long = get("long").map_or_else(|| short.clone(), |s| plural(s, get("longPlural")));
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
        _ => plural(term, get("plural").or_else(|| get("longPlural"))),
    };
    let words = match u.case {
        "upper" => words.to_uppercase(),
        "lower" => words.to_lowercase(),
        "cap" | "capitalize" => match words.char_indices().find(|(_, c)| c.is_alphabetic()) {
            Some((at, c)) => format!("{}{}{}", &words[..at], c.to_uppercase(), &words[at + c.len_utf8()..]),
            None => words,
        },
        _ => words,
    };
    if first && settings["firstUse"]["italic"] == true && kind == Kind::Term { format!("*{words}*") } else { words }
}

/// What the words of a use are, for a reading application: the first use of
/// a term, or a short form with what it stands for.
fn about(u: &Use<'_>, e: &Value, first: bool, settings: &Value) -> String {
    let short = |u: &Use<'_>| {
        let form = match u.form {
            "" if first => settings["firstUse"]["form"].as_str().unwrap_or("long-short"),
            form => form,
        };
        !matches!(form, "full" | "long-short" | "short-long" | "long" | "term")
    };
    match kind(e) {
        _ if u.own.is_some() => String::new(),
        Kind::Term if first => " use=\"term\"".into(),
        Kind::Acronym if short(u) => {
            let Some(long) = field(e, "long").filter(|v| Some(v) != field(e, "short").as_ref()) else {
                return String::new();
            };
            let long = if u.plural { field(e, "longPlural").unwrap_or_else(|| format!("{long}s")) } else { long };
            let long = crate::Parser::snippet(&long, &Value::Null).value.replace(['"', '}'], "");
            format!(" use=\"short\" long=\"{long}\"")
        }
        _ => String::new(),
    }
}

/// One edition's lazy glossary. A single first-use chapter per entry is
/// enough to answer out-of-order chapter requests without a prefix copy.
#[derive(Default)]
pub(crate) struct BookGlossary {
    entries: Entries,
    first: BTreeMap<String, usize>,
    /// Those that a longer book introduced before all of this document.
    before: BTreeSet<String>,
}

impl BookGlossary {
    /// Whether an earlier chapter introduced an entry.
    pub(crate) fn introduced(&self, id: &str, chapter: usize) -> bool {
        self.before.contains(id) || self.first.get(id).is_some_and(|n| *n < chapter)
    }

    /// Whether other chapters than its own can define or introduce an entry.
    pub(crate) fn applies(doc: &crate::Document) -> bool {
        doc.chapter_count() > 1 || doc.context().is_some_and(|c| c.glossary.is_some())
    }

    pub(crate) fn collect(doc: &crate::Document) -> Self {
        let mut book = Self::default();
        let settings = &doc.config()["glossary"];
        let through = settings["firstUse"]["scope"].as_str().unwrap_or("book") == "book";
        if let Some(carried) = doc.context().and_then(|c| c.glossary.as_deref()) {
            book.entries.extend(carried.entries.iter().cloned());
            if through {
                book.before.clone_from(&carried.used);
            }
        }
        for chapter in doc.chapters() {
            let raw = chapter.source.text();
            if raw.contains(":::terms") {
                for (id, v) in entries(&raw) {
                    book.entries.entry(id).or_insert(v);
                }
            }
        }
        if !book.entries.is_empty() && through && doc.chapter_count() > 1 {
            for (i, c) in doc.chapters().enumerate() {
                let raw = c.source.text();
                if !has_uses(&raw) {
                    continue;
                }
                let fm = front::read(i, &raw, &mut vec![]);
                let mut p = super::conditions(&raw[fm.body.utf8..], doc.config());
                for id in expand_from(&mut p, settings, &book.entries, &|_| false, None) {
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
pub(super) fn expand(
    p: &mut Projection<'_>,
    settings: &Value,
    context: Option<(&crate::Document, usize)>,
    footnoted: &Footnoted,
) {
    let notes = context.filter(|_| !footnoted.is_empty()).map(|(_, chapter)| (footnoted, chapter));
    if let Some((doc, chapter)) = context.filter(|(doc, _)| BookGlossary::applies(doc)) {
        let book = doc.glossary.get_or_init(|| BookGlossary::collect(doc));
        expand_from(p, settings, &book.entries, &|id| book.introduced(id, chapter), notes);
    } else {
        let own = entries(&p.text);
        expand_from(p, settings, &own, &|_| false, notes);
    }
}
fn expand_from(
    p: &mut Projection<'_>,
    settings: &Value,
    entries: &Entries,
    introduced: &dyn Fn(&str) -> bool,
    footnoted: Option<(&Footnoted, usize)>,
) -> BTreeSet<String> {
    let mut undefined = vec![];
    let mut notes = String::new();
    let mut count = BTreeMap::<String, usize>::new();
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
        // A chapter opens at each title of the first level.
        if heading && settings["firstUse"]["scope"] == "chapter" && !line.starts_with("##") {
            seen.clear();
        }
        let mut last = 0;
        let mut pos = 0;
        while let Some(i) = raw[pos..].find([':', '\x60', '\\']) {
            pos += i;
            let rest = &raw[pos..];
            if rest.starts_with('\x60') {
                let ticks = rest.len() - rest.trim_start_matches('\x60').len();
                pos += ticks + rest[ticks..].find(&rest[..ticks]).map_or(0, |n| n + ticks);
                continue;
            }
            if let Some(s) = rest.strip_prefix('\\') {
                pos += 1 + s.chars().next().map_or(0, char::len_utf8);
                continue;
            }
            let Some(u) = parse(rest).filter(|_| !raw[..pos].ends_with(':')) else {
                pos += 1;
                continue;
            };
            out.push(&raw[last..pos], at, false);
            at += units(&raw[last..pos]);
            if let Some(entry) = entries.get(u.id) {
                let first = !heading
                    && u.own.is_none()
                    && settings["firstUse"]["scope"] != "none"
                    && !introduced(u.id)
                    && seen.insert(u.id.to_owned());
                let words = wording(&u, entry, first, settings);
                let link = u.link.unwrap_or_else(|| match settings["link"].as_str() {
                    Some("all") => true,
                    Some("none") => false,
                    _ => first || u.own.is_some(),
                });
                if !heading {
                    let id = u.id.replace(['"', '!'], "");
                    let about = about(&u, entry, first, settings);
                    out.push(&format!(":index{{term=\"{id}\" index=\"postext-glossary\"{about}}}"), at, true);
                }
                if !heading && link && !words.contains(['[', ']']) {
                    out.push(&format!("[{words}](#gls-{})", u.id), at, true);
                } else {
                    out.push(&words, at, true);
                }
                if let Some((set, chapter)) = footnoted.filter(|_| !heading) {
                    let n = count.entry(u.id.to_owned()).or_default();
                    *n += 1;
                    if set.contains(&(chapter, u.id.to_owned(), *n))
                        && let Some(text) = definition(u.id, entry, true)
                    {
                        let name = |c: char| if c.is_alphanumeric() || "_.:-".contains(c) { c } else { '-' };
                        let label = format!("[^gls-margin-{}-{n}]", u.id.chars().map(name).collect::<String>());
                        out.push(&label, at, true);
                        notes += &format!("\n\n{label}: {text}");
                    }
                }
            } else {
                out.push(u.own.unwrap_or(u.id), at, true);
                let end = at + units(&rest[..u.consumed]);
                undefined.push((p.original(at)..p.original(end), u.id.to_owned()));
            }
            at += units(&rest[..u.consumed]);
            pos += u.consumed;
            last = pos;
        }
        out.push(&raw[last..], at, false);
        at += units(&raw[last..]);
    }
    if !notes.is_empty() {
        notes.push('\n');
        out.push(&notes, at, true);
    }
    if out.text != p.text {
        p.install(out);
    }
    p.undefined = undefined;
    seen
}
