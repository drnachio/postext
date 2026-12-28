use super::{
    Cite, Node, Processor, Result, Rich, Value,
    ambiguity::{Naming, People},
    case,
    catalog::{Test, invalid, language},
    date::year,
    field, list, mark,
    number::{self, Number},
    present,
    rich::safe_url,
    s, scalar,
};
use crate::{Error, citations::east};
use std::{cell::Cell, collections::BTreeSet};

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
    /// In a sort key, a date that the work does not have, and one that it has.
    gap: bool,
    day: bool,
}
impl Part {
    pub fn variable(v: Rich) -> Self {
        Self { hit: !v.is_empty(), v, attempted: true, ..Self::default() }
    }
    fn literal(v: impl Into<String>) -> Self {
        Self { v: Rich::text(v), ..Self::default() }
    }
}
pub(super) struct Eval<'a> {
    pub p: &'a Processor,
    pub data: &'a Value,
    /// The type of the work.
    kind: &'a str,
    pub cite: &'a Cite,
    pub area: &'a Node,
    pub sequence: usize,
    pub suffix: &'a str,
    pub position: Position,
    pub bib: bool,
    pub sorting: bool,
    /// Inside a macro with a date of its own, by which alone a key sorts.
    dates: bool,
    /// The least number of names that a sort key cuts, and how many it keeps.
    pub limits: [Option<usize>; 2],
    /// Whether something other than the number was set already.
    pub printed: bool,
    /// How many conditions on `disambiguate` hold, as many as it takes to
    /// tell the work from another one.
    pub ambiguous: usize,
    /// How many of them came up.
    asked: Cell<usize>,
    /// Whether the year of the work was set already, with its letter.
    pub dated: bool,
    pub naming: Option<&'a Naming>,
    /// The field whose people were named first.
    pub role: &'a str,
    /// Who was named first in the entry before, and what stands for them.
    pub repeated: Option<(&'a str, &'a str)>,
    /// Who is named first in this one, none if nobody is.
    pub named: Option<String>,
    /// A list passed over had a form of its own.
    pub apart: bool,
    /// The author ended the first list with "and others".
    pub cut_short: bool,
    /// The fields of people that it read, where somebody asks for them.
    pub met: Option<Vec<String>>,
    /// Who the work named already.
    pub seen: People,
    pub block: bool,
    pub suppress: bool,
    /// Only the letter of the year is set, not the year.
    pub letter: bool,
    /// It printed a field of the work that is neither a name nor a date.
    pub told: bool,
    pub lead: Rich,
    pub names_parent: Option<&'a Node>,
    /// The first field in the place of the author, and whether to take it
    /// out of the text around it.
    pub opening: Option<Rich>,
    pub opens: bool,
    placed: bool,
    pub consumed: BTreeSet<String>,
    /// What the text in the place of an author has printed so far. That
    /// text does not repeat it, but it can still have its label: "2nd ed.".
    pub pending: Vec<String>,
    remaining: usize,
    bytes: usize,
}

fn mentions_note(n: &Node) -> bool {
    n.get("variable") == "first-reference-note-number"
        || n.get("macro").contains("first-reference-note-number")
        || n.kids.iter().any(mentions_note)
}
/// Whether a macro writes a date itself, not through another macro.
fn dated(node: &Node) -> bool {
    node.kids.iter().any(|kid| kid.tag == "date" || dated(kid))
}
impl<'a> Eval<'a> {
    pub fn new(p: &'a Processor, area: &'a Node, data: &'a Value, cite: &'a Cite, sequence: usize) -> Self {
        Self {
            p,
            area,
            data,
            kind: s(field(data, "type")),
            cite,
            sequence,
            suffix: "",
            bib: area.tag == "bibliography",
            sorting: false,
            dates: false,
            limits: [None; 2],
            printed: false,
            ambiguous: 0,
            asked: Cell::new(0),
            dated: false,
            naming: None,
            role: "",
            repeated: None,
            named: None,
            apart: false,
            cut_short: false,
            met: None,
            seen: People::default(),
            block: false,
            position: Position::default(),
            suppress: false,
            letter: false,
            told: false,
            lead: Rich::default(),
            opening: None,
            opens: false,
            placed: false,
            consumed: BTreeSet::new(),
            pending: Vec::new(),
            names_parent: None,
            remaining: 100_000,
            bytes: 0,
        }
    }
    /// Who is named first, none if nobody is.
    pub fn author(&self) -> Option<String> {
        (!self.role.is_empty()).then(|| self.lead.plain())
    }
    fn has(&self, k: &str) -> bool {
        !self.consumed.contains(k) && self.holds(k)
    }
    /// Whether the work has a value, set already or not.
    fn holds(&self, k: &str) -> bool {
        match k {
            "locator" => !self.cite.locator.is_empty(),
            "citation-number" => true,
            "first-reference-note-number" => self.position.first_note != 0,
            "year-suffix" => !self.suffix.is_empty(),
            "page-first" => present(field(self.data, "page")) || present(field(self.data, k)),
            _ => present(field(self.data, k)),
        }
    }
    /// What the place of a citation counts, which the place itself may say.
    fn place(&self) -> &str {
        let given = self.cite.label();
        let own =
            if self.cite.locator.contains(' ') { Number::read("locator", &self.cite.locator).label } else { None };
        match own.unwrap_or(given) {
            "sub verbo" => "sub-verbo",
            "article" => "article-locator",
            "title" => "title-locator",
            name => name,
        }
    }
    /// The number of a variable, as the reference or the citation gives it.
    fn given(&self, k: &str) -> String {
        match k {
            "locator" => self.cite.locator.clone(),
            "page-first" if !present(field(self.data, k)) => {
                Number::read("page", &scalar(field(self.data, "page"))).first().to_owned()
            }
            _ => scalar(field(self.data, k)),
        }
    }
    fn numeric(&self, k: &str) -> bool {
        k == "citation-number" || self.holds(k) && Number::read(k, &self.given(k)).numeric
    }
    pub fn matches(&self, n: &Node) -> bool {
        if n.tag == "else" {
            return true;
        }
        if self.p.options.unnumbered_notes && n.get("position") == "subsequent" && mentions_note(n) {
            return false;
        }
        let mode = n.get("match");
        let pos = self.position;
        for (test, v) in &n.tests {
            let v = v.as_str();
            let hit = match test {
                Test::Variable => self.holds(v),
                Test::Type => self.kind == v,
                Test::Locator => self.place() == v || self.cite.label() == v && v == "article",
                Test::Numeric => self.numeric(v),
                Test::Uncertain => {
                    let circa = field(field(self.data, v), "circa");
                    let doubt = s(field(field(self.data, v), "raw")).ends_with('?');
                    *circa == true || *circa == 1 || doubt
                }
                Test::Disambiguate => {
                    let more = self.asked.get() < self.ambiguous;
                    if more && v == "true" {
                        self.asked.set(self.asked.get() + 1);
                    }
                    more == (v == "true")
                }
                Test::Position => {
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
            };
            match mode {
                "any" if hit => return true,
                "none" if hit => return false,
                "any" | "none" => (),
                _ if !hit => return false,
                _ => (),
            }
        }
        !n.tests.is_empty() && mode != "any"
    }
    fn value(&self, k: &str, form: &str) -> String {
        let v = field(self.data, k);
        if form == "short" {
            if k == "container-title" && present(field(self.data, "journalAbbreviation")) {
                return scalar(field(self.data, "journalAbbreviation"));
            }
            let short = field(self.data, &format!("{k}-short"));
            if present(short) {
                return scalar(short);
            }
        }
        match k {
            "citation-number" => self.sequence.to_string(),
            "year-suffix" => self.suffix.into(),
            "first-reference-note-number" if self.position.first_note > 0 => self.position.first_note.to_string(),
            _ if number::holds(k) => self.given(k),
            "issued" | "accessed" | "original-date" | "submitted" | "event-date" => year(v),
            _ => scalar(v),
        }
    }
    fn variable(&mut self, n: &Node, k: &str) -> Part {
        if k == "year-suffix" && self.suffix.is_empty() {
            return Part::default();
        }
        // The place of a citation is said once.
        if k == "locator" && n.tag != "label" && std::mem::replace(&mut self.placed, true) {
            return Part::variable(Rich::default());
        }
        let form = n.get("form");
        if n.tag == "label" && k != "locator" && !self.holds(k) {
            // It names a number that the reference gives in another field.
            return Part::literal(self.p.term(k, form, n.get("plural") == "always"));
        }
        let mut v = self.value(k, form);
        let day = self.sorting && n.tag == "date";
        let labelled = n.tag == "label" && self.pending.iter().any(|name| name == k);
        if !self.has(k) && !labelled && (form != "short" || self.consumed.contains(k) || v.is_empty()) {
            return Part { gap: day, ..Part::variable(Rich::default()) };
        }
        let mut out = match n.tag.as_str() {
            "date" => self.date(n),
            "label" => {
                let own = if k == "locator" { self.place() } else { k };
                let (name, plural) = if field(self.data, k).is_array() {
                    (own, list(field(self.data, k)).len() > 1)
                } else if number::holds(k) {
                    let number = Number::read(k, &v);
                    (number.label.filter(|_| k != "locator").unwrap_or(own), number.plural)
                } else {
                    (own, Number::read(k, &v).plural)
                };
                let many = match n.get("plural") {
                    "always" => true,
                    "never" => false,
                    _ => plural,
                };
                Rich::text(self.p.term(name, form, many).replace('\'', "’"))
            }
            _ if number::holds(k) => {
                let kind = if k == "locator" { self.place() } else { k };
                let printed = Number::read(k, &v).print(self.p, k, kind, (n.tag == "number").then_some(form));
                v = printed;
                Rich::text(mark::read(self.p, &v))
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
            _ => Rich::text(mark::read(self.p, &v)),
        };
        if self.names_parent.is_some() && !out.is_empty() && n.tag != "label" {
            self.consumed.insert(k.to_owned());
            self.pending.push(k.to_owned());
        }
        if self.sorting && k == "citation-number" {
            out = Rich::text(format!("{:020}", self.sequence));
        }
        // A label says nothing of its own: a group needs the number too.
        if n.tag == "label" { Part { v: out, ..Part::default() } } else { Part { day, ..Part::variable(out) } }
    }
    pub fn decorate(&self, v: &mut Rich, n: &Node) {
        if v.is_empty() || n.bare {
            return;
        }
        let own = language(s(field(self.data, "language")));
        let lang = if own.is_empty() { language(self.p.tag) } else { own };
        match n.get("text-case") {
            "capitalize-first" => {
                if let Some(r) = v.0.first_mut() {
                    r.text = case::first(&r.text, lang);
                }
            }
            "capitalize-all" => v.map(|t| case::title(t, true, lang)),
            "uppercase" => v.map(|t| case::upper(t, lang)),
            "lowercase" => v.map(|t| case::lower(t, lang)),
            "title" if n.tag == "label" => v.map(|t| case::label(t, lang)),
            // A reference manager writes the name of the language too, "English".
            "title" if lang.get(..2).is_some_and(|two| two.eq_ignore_ascii_case("en")) => {
                v.map(|t| case::title(t, false, lang))
            }
            "sentence" => {
                if let Some(r) = v.0.first_mut() {
                    r.text = case::sentence(&r.text, lang);
                }
            }
            _ => (),
        }
        if n.is("strip-periods") {
            v.map(|t| t.replace('.', ""));
        }
        let cjk = n.has("font-style")
            && (n.has("variable") || n.tag == "et-al")
            && n.get("variable") != "author"
            && v.0.iter().all(|r| r.text.contains(east) && !r.text.contains(|c: char| c.is_ascii_alphabetic()));
        if !cjk {
            v.format(n);
        }
        if n.is("quotes") {
            v.quote(self.p);
        }
        let mut prefix = n.get("prefix");
        if n.get("variable") == "DOI" && prefix.ends_with("doi.org/") {
            prefix = prefix.split("http").next().unwrap_or("");
        }
        v.wrap(&mark::affix(self.p, prefix), &mark::affix(self.p, n.get("suffix")));
        if !cjk
            && n.has("suffix")
            && (n.has("font-style") || n.has("font-weight"))
            && let Some(last) = v.0.last_mut()
        {
            last.text.push(mark::SEALED);
        }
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
            if part.gap && part.v.is_empty() && value.day {
                // Before any date: "2015" and then "(1927) 2015".
                part.v = Rich::text("0 ");
            }
            part.gap |= value.gap;
            part.day |= value.day;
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
            "names" if self.dates => Part::default(),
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
                    let outer = self.dates;
                    self.dates |= self.sorting && dated(group);
                    let part = self.children(group, depth + 1, "")?;
                    self.dates = outer;
                    if part.v.is_empty() { part } else { Part { day: part.day, ..Part::variable(part.v) } }
                } else if let Some(k) = n.attr("variable") {
                    let part = self.variable(n, k);
                    self.told |=
                        n.tag == "text" && part.hit && !matches!(k, "year-suffix" | "locator" | "citation-label");
                    part
                } else if let Some(t) = n.attr("term") {
                    let term = self.p.term(t, n.get("form"), n.is("plural")).replace('\'', "’");
                    // A term that opens an entry or a note starts a sentence.
                    let opens = !self.printed
                        && !(self.suppress && !self.lead.is_empty())
                        && !self.sorting
                        && (self.bib || self.p.is_note());
                    Part::literal(if opens { case::first(&term, language(self.p.tag)) } else { term })
                } else {
                    let value = n.get("value");
                    let solid = value.starts_with(['.', ',', ';', ':']);
                    Part::literal(if solid { format!("{}{value}", mark::SOLID) } else { value.to_owned() })
                }
            }
            "group" | "macro" | "if" | "else-if" | "else" => self.children(n, depth, n.get("delimiter"))?,
            _ => return Err(invalid(&format!("render element {:?}", n.tag))),
        };
        let leaf =
            matches!(n.tag.as_str(), "names" | "text" | "number" | "label" | "date") && n.attr("macro").is_none();
        if self.dates && leaf && n.tag != "date" {
            part.v = Rich::default();
        }
        self.printed |= leaf && !part.v.is_empty() && n.get("variable") != "citation-number";
        if n.get("display") == "block" && !part.v.is_empty() {
            self.block = true;
        }
        if matches!(n.tag.as_str(), "group" | "macro") || n.has("macro") {
            part.v.loosen();
        }
        self.decorate(&mut part.v, n);
        if n.tag == "group" {
            part.v.loosen();
        }
        if self.suppress && leaf && self.opening.is_none() && self.names_parent.is_some() && !part.v.is_empty() {
            self.opening = Some(match () {
                () if !n.has("variable") => Rich::default(),
                () if self.opens => std::mem::take(&mut part.v),
                () => part.v.clone(),
            });
        }
        self.bytes = self.bytes.saturating_add(part.v.bytes());
        if self.bytes > 16 * 1024 * 1024 {
            return Err(Error::Limit("CSL expansion"));
        }
        Ok(part)
    }
    pub fn layout(&mut self, layout: &'a Node, separate: bool) -> Result<(Rich, Rich)> {
        self.p = self.p.within(layout);
        let mut label = Rich::default();
        let mut body = Rich::default();
        for (i, k) in layout.kids.iter().enumerate() {
            let capture = self.suppress && self.lead.is_empty();
            let v = self.node(k, 0)?.v;
            if capture && !self.lead.is_empty() && v.is_empty() {
                self.lead.wrap(&mark::affix(self.p, k.get("prefix")), &mark::affix(self.p, k.get("suffix")));
            }
            // A block of its own needs at least a space where all is one line.
            if k.has("display") && !v.is_empty() && body.last().is_some_and(|c| !c.is_whitespace()) {
                body.join(Rich::text(" "));
            }
            if i == 0 && separate || k.get("display") == "left-margin" {
                label.push(v);
            } else {
                body.push(v);
            }
        }
        label.trim();
        if self.bib {
            body.trim_start();
        }
        Ok((label, body))
    }
}
