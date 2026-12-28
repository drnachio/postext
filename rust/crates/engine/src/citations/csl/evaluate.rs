use super::{
    Cite, Node, Processor, Result, Rich, Value,
    catalog::{invalid, language},
    date::{page_range, plural, year},
    list, present,
    rich::safe_url,
    s, scalar,
};
use crate::{Error, citations::east, format_numeral};
use std::collections::BTreeSet;

#[derive(Default, Copy, Clone)]
pub(super) struct Position {
    pub subsequent: bool,
    pub ibid: bool,
    pub ibid_locator: bool,
    pub near: bool,
    pub first_note: usize,
}
#[derive(Default)]
pub(super) struct Part {
    pub v: Rich,
    pub hit: bool,
    attempted: bool,
}
impl Part {
    pub fn variable(v: Rich) -> Self {
        Self { hit: !v.is_empty(), v, attempted: true }
    }
    fn literal(v: impl Into<String>) -> Self {
        Self { v: Rich::text(v), ..Self::default() }
    }
}
pub(super) struct Eval<'a> {
    pub p: &'a Processor,
    pub data: &'a Value,
    pub cite: &'a Cite,
    pub area: &'a Node,
    pub sequence: usize,
    pub suffix: &'a str,
    pub position: Position,
    pub bib: bool,
    pub sorting: bool,
    /// Whether something other than the number was set already.
    printed: bool,
    pub ambiguous: bool,
    pub initials: bool,
    pub layout_language: &'a str,
    pub block: bool,
    pub suppress: bool,
    pub lead: Rich,
    pub names_parent: Option<&'a Node>,
    pub consumed: BTreeSet<String>,
    remaining: usize,
    bytes: usize,
}

fn cap(t: &str) -> String {
    let Some((i, c)) = t.char_indices().find(|(_, c)| c.is_alphabetic()) else {
        return t.into();
    };
    if t[..i].ends_with(char::is_numeric) {
        return t.into();
    }
    if c.is_lowercase() && t[i + c.len_utf8()..].starts_with('.') && matches!(c as u32, 0x0370..=0x03ff) {
        return t.into();
    }
    let mut v = t[..i].to_owned();
    v.extend(c.to_uppercase());
    v += &t[i + c.len_utf8()..];
    v
}
/// Words that title case leaves as they are, except at either end.
fn minor(word: &str) -> bool {
    #[rustfmt::skip]
    const WORDS: &[&str] = &[
        "a", "about", "above", "across", "afore", "after", "against", "al", "along", "alongside", "amid", "amidst",
        "among", "amongst", "an", "and", "anenst", "apropos", "apud", "around", "as", "aside", "astride", "at",
        "athwart", "atop", "barring", "before", "behind", "below", "beneath", "beside", "besides", "between",
        "beyond", "but", "by", "c", "ca", "circa", "d'", "de", "despite", "down", "during", "et", "except", "for",
        "forenenst", "from", "given", "in", "inside", "into", "lest", "like", "modulo", "near", "next", "nor",
        "notwithstanding", "of", "off", "on", "onto", "or", "out", "over", "per", "plus", "pro", "qua", "sans",
        "since", "so", "than", "the", "through", "throughout", "thruout", "till", "to", "toward", "towards",
        "under", "underneath", "until", "unto", "up", "upon", "v", "v.", "van", "versus", "via", "vis-à-vis", "von",
        "vs", "vs.", "with", "within", "without", "yet",
    ];
    WORDS.binary_search(&word).is_ok()
}

fn title(t: &str, all: bool) -> String {
    let mut out = String::new();
    let mut first = true;
    for word in t.split_inclusive([' ', '-', '\u{a0}']) {
        let w = word.trim_end_matches(['-', ' ', '\u{a0}']);
        let lower = w.to_lowercase();
        if all || first || out.len() + word.len() >= t.len() || !minor(&lower) {
            if all || w == lower && (first || w.chars().count() != 2 || !w.ends_with('.')) {
                out += &cap(word);
            } else {
                out += word;
            }
        } else {
            out += word;
        }
        first = w.ends_with([':', '!', '?']);
    }
    out
}
fn mentions_note(n: &Node) -> bool {
    n.get("variable") == "first-reference-note-number"
        || n.get("macro").contains("first-reference-note-number")
        || n.kids.iter().any(mentions_note)
}
impl<'a> Eval<'a> {
    pub fn new(p: &'a Processor, area: &'a Node, data: &'a Value, cite: &'a Cite, sequence: usize) -> Self {
        Self {
            p,
            area,
            data,
            cite,
            sequence,
            suffix: "",
            bib: area.tag == "bibliography",
            sorting: false,
            printed: false,
            ambiguous: false,
            initials: false,
            layout_language: "",
            block: false,
            position: Position::default(),
            suppress: false,
            lead: Rich::default(),
            consumed: BTreeSet::new(),
            names_parent: None,
            remaining: 100_000,
            bytes: 0,
        }
    }
    fn has(&self, k: &str) -> bool {
        if self.consumed.contains(k) {
            return false;
        }
        match k {
            "locator" => !self.cite.locator.is_empty(),
            "citation-number" => true,
            "first-reference-note-number" => self.position.first_note != 0,
            "year-suffix" => !self.suffix.is_empty(),
            "page-first" => present(&self.data["page"]) || present(&self.data[k]),
            _ => present(&self.data[k]),
        }
    }
    fn numeric(&self, k: &str) -> bool {
        let owned;
        let v = if k == "locator" {
            self.cite.locator.as_str()
        } else {
            owned = scalar(&self.data[k]);
            owned.as_str()
        };
        if v.is_empty() {
            return false;
        }
        v.split_whitespace()
            .filter(|s| !matches!(*s, "&" | "-" | "–" | ","))
            .all(|token| token.contains(char::is_numeric))
    }
    fn matches(&self, n: &Node) -> bool {
        if n.tag == "else" {
            return true;
        }
        if self.p.options.unnumbered_notes && n.get("position") == "subsequent" && mentions_note(n) {
            return false;
        }
        let mode = n.get("match");
        let pos = self.position;
        let mut some = false;
        for (attr, values) in &n.attrs {
            for v in values.split_whitespace() {
                let hit = match attr.as_str() {
                    "variable" => self.has(v),
                    "type" => s(&self.data["type"]) == v,
                    "locator" => self.cite.label() == v,
                    "is-numeric" => self.numeric(v),
                    "is-uncertain-date" => self.data[v]["circa"] == true || self.data[v]["circa"] == 1,
                    "disambiguate" => self.ambiguous == (v == "true"),
                    "position" => {
                        !self.bib
                            && match v {
                                "first" => !pos.subsequent,
                                "subsequent" => pos.subsequent,
                                "ibid" => pos.ibid || pos.ibid_locator,
                                "ibid-with-locator" => pos.ibid_locator,
                                "near-note" => pos.near,
                                _ => false,
                            }
                    }
                    _ => continue,
                };
                if mode == "any" && hit {
                    return true;
                }
                if mode == "none" && hit {
                    return false;
                }
                if !matches!(mode, "any" | "none") && !hit {
                    return false;
                }
                some = true;
            }
        }
        some && mode != "any"
    }
    fn value(&self, k: &str, form: &str) -> String {
        let v = &self.data[k];
        if form == "short" {
            if k == "container-title" && present(&self.data["journalAbbreviation"]) {
                return scalar(&self.data["journalAbbreviation"]);
            }
            let short = &self.data[format!("{k}-short")];
            if present(short) {
                return scalar(short);
            }
        }
        match k {
            "citation-number" => self.sequence.to_string(),
            "year-suffix" => self.suffix.into(),
            "first-reference-note-number" if self.position.first_note > 0 => self.position.first_note.to_string(),
            "locator" if self.cite.locator.contains('–') => self.cite.locator.clone(),
            "locator" => page_range(self.p, &self.cite.locator),
            "page" => page_range(self.p, &scalar(v)),
            "page-first" if !present(v) => {
                scalar(&self.data["page"]).split([',', '-', '–', '—']).next().unwrap_or("").trim().into()
            }
            "issued" | "accessed" | "original-date" | "submitted" | "event-date" => year(v),
            _ => scalar(v),
        }
    }
    fn variable(&mut self, n: &Node, k: &str) -> Part {
        if k == "year-suffix" && self.suffix.is_empty() {
            return Part::default();
        }
        if !self.has(k) {
            return Part::variable(Rich::default());
        }
        let form = n.get("form");
        let mut v = self.value(k, form);
        let mut out = match n.tag.as_str() {
            "date" => self.date(n),
            "label" => {
                let name = if k == "locator" { self.cite.label() } else { k };
                let many = match n.get("plural") {
                    "always" => true,
                    "never" => false,
                    _ => {
                        if self.data[k].is_array() {
                            list(&self.data[k]).len() > 1
                        } else if matches!(k, "number-of-pages" | "number-of-volumes") {
                            v != "1"
                        } else {
                            plural(&v)
                        }
                    }
                };
                Rich::text(self.p.term(name, form, many))
            }
            "number" => {
                if let Ok(i) = v.parse::<usize>() {
                    v = match form {
                        "roman" if (1..1_000_000).contains(&i) => format_numeral(i as i64, "roman"),
                        "long-ordinal" | "ordinal" => self.p.ordinal(i, form == "long-ordinal", k),
                        _ => v,
                    };
                }
                Rich::text(v)
            }
            _ if k == "DOI" || k == "URL" => {
                let href = if k == "DOI" && !safe_url(&v) { format!("https://doi.org/{v}") } else { v.clone() };
                if k == "DOI" && n.get("prefix").ends_with("doi.org/") && !safe_url(&v) {
                    v = format!("https://doi.org/{v}");
                }
                let mut a = Rich::text(v);
                if safe_url(&href)
                    && let Some(first) = a.0.first_mut()
                {
                    first.href = Some(href);
                }
                a
            }
            _ => Rich::affix(&v),
        };
        if self.names_parent.is_some() && !out.is_empty() && n.tag != "label" {
            self.consumed.insert(k.to_owned());
        }
        if self.sorting && k == "citation-number" {
            out = Rich::text(format!("{:020}", self.sequence));
        }
        Part::variable(out)
    }
    pub fn decorate(&self, v: &mut Rich, n: &Node) {
        if v.is_empty() || self.sorting {
            return;
        }
        if n.is("strip-periods") {
            v.map(|t| t.replace('.', ""));
        }
        let lang = language(s(&self.data["language"]));
        match n.get("text-case") {
            "capitalize-first" => {
                if let Some(r) = v.0.first_mut() {
                    r.text = cap(&r.text);
                }
            }
            "capitalize-all" => v.map(|t| title(t, true)),
            "uppercase" => v.map(str::to_uppercase),
            "lowercase" => v.map(str::to_lowercase),
            "title" if lang == "en" || lang.is_empty() && self.p.tag.starts_with("en") => v.map(|t| title(t, false)),
            "title" if n.tag == "label" && lang.is_empty() => v.map(cap),
            "sentence" => {
                if let Some(r) = v.0.first_mut() {
                    r.text = cap(&r.text.to_lowercase());
                }
            }
            _ => (),
        }
        let cjk = n.has("font-style")
            && (n.has("variable") || n.tag == "et-al")
            && n.get("variable") != "author"
            && v.0.iter().all(|r| r.text.contains(east) && !r.text.contains(|c: char| c.is_ascii_alphabetic()));
        if !cjk {
            v.format(n);
        }
        if n.is("quotes") {
            let open = self.p.term("open-inner-quote", "", false);
            let close = self.p.term("close-inner-quote", "", false);
            if !open.is_empty() && !close.is_empty() {
                let mut opening = true;
                v.map(|value| {
                    let mut quoted = String::new();
                    for c in value.chars() {
                        if c == '"' {
                            quoted += if opening { open } else { close };
                            opening = !opening;
                        } else {
                            quoted.push(c);
                        }
                    }
                    quoted
                });
            }
            v.wrap(self.p.term("open-quote", "", false), self.p.term("close-quote", "", false));
        }
        let mut prefix = n.get("prefix");
        if n.get("variable") == "DOI" && prefix.ends_with("doi.org/") {
            prefix = prefix.split("http").next().unwrap_or("");
        }
        v.wrap(prefix, n.get("suffix"));
    }
    fn children(&mut self, n: &'a Node, depth: usize, delimiter: &str) -> Result<Part> {
        if depth > 72 {
            return Err(Error::Limit("CSL expansion"));
        }
        let mut part = Part::default();
        let printed = self.printed;
        for child in &n.kids {
            let value = if child.tag == "choose" {
                if let Some(case) = child.kids.iter().find(|c| self.matches(c)) {
                    self.children(case, depth + 1, delimiter)?
                } else {
                    Part::default()
                }
            } else {
                self.node(child, depth + 1)?
            };
            part.hit |= value.hit;
            part.attempted |= value.attempted;
            part.v.append(value.v, delimiter);
        }
        if matches!(n.tag.as_str(), "group" | "macro") && part.attempted && !part.hit {
            self.printed = printed;
            part.v = Rich::default();
        }
        // A group with text counts as a variable for the group around it (CSL 1.0.2).
        part.hit |= n.tag == "group" && !part.v.is_empty();
        Ok(part)
    }
    pub fn node(&mut self, n: &'a Node, depth: usize) -> Result<Part> {
        if self.remaining == 0 || depth > 72 || self.bytes > 16 * 1024 * 1024 {
            return Err(Error::Limit("CSL expansion"));
        }
        self.remaining -= 1;
        let mut part = match n.tag.as_str() {
            "names" => self.names(n, depth)?,
            "choose" => {
                if let Some(case) = n.kids.iter().find(|c| self.matches(c)) {
                    self.children(case, depth + 1, "")?
                } else {
                    Part::default()
                }
            }
            "text" | "key" | "number" | "label" | "date" => {
                if let Some(id) = n.attr("macro") {
                    let group = self.p.style.macros.get(id).ok_or_else(|| invalid(&format!("unknown macro {id:?}")))?;
                    let part = self.children(group, depth + 1, "")?;
                    if part.v.is_empty() { part } else { Part::variable(part.v) }
                } else if let Some(k) = n.attr("variable") {
                    self.variable(n, k)
                } else if let Some(t) = n.attr("term") {
                    let term = self.p.term(t, n.get("form"), n.is("plural")).replace('\'', "’");
                    // A term that opens an entry or a note starts a sentence.
                    let opens = !self.printed && !self.sorting && (self.bib || self.p.is_note());
                    Part::literal(if opens { cap(&term) } else { term })
                } else {
                    Part::literal(n.get("value"))
                }
            }
            "group" | "macro" | "if" | "else-if" | "else" => self.children(n, depth, n.get("delimiter"))?,
            _ => return Err(invalid(&format!("render element {:?}", n.tag))),
        };
        let leaf =
            matches!(n.tag.as_str(), "names" | "text" | "number" | "label" | "date") && n.attr("macro").is_none();
        self.printed |= leaf && !part.v.is_empty() && n.get("variable") != "citation-number";
        if n.get("display") == "block" && !part.v.is_empty() {
            self.block = true;
        }
        self.decorate(&mut part.v, n);
        self.bytes = self.bytes.saturating_add(part.v.bytes());
        if self.bytes > 16 * 1024 * 1024 {
            return Err(Error::Limit("CSL expansion"));
        }
        Ok(part)
    }
    pub fn layout(&mut self, layout: &'a Node, separate: bool) -> Result<(Rich, Rich)> {
        self.layout_language = layout.get("locale");
        let mut label = Rich::default();
        let mut body = Rich::default();
        for (i, k) in layout.kids.iter().enumerate() {
            let capture = self.suppress && self.lead.is_empty();
            let v = self.node(k, 0)?.v;
            if capture && !self.lead.is_empty() && v.is_empty() {
                self.lead.wrap(k.get("prefix"), k.get("suffix"));
            }
            if i == 0 && separate || k.get("display") == "left-margin" {
                label.push(v);
            } else {
                body.push(v);
            }
        }
        label.trim();
        if self.bib {
            body.trim();
        }
        Ok((label, body))
    }
}
