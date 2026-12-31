use crate::{BlockId, Snapshot, markup::Attributes};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Logical destination kind, independent of pagination.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReferenceKind {
    /// Heading level from one to six.
    Heading(u8),
    /// Authored or generated anchor.
    Anchor,
    /// Resource class, for instance figure or table.
    Resource(Arc<str>),
}

/// Numbering and content of a named destination in this revision.
/// Use [Snapshot::reference_location] for its actual placement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferenceTarget {
    /// Block owning the destination.
    pub block: BlockId,
    /// Semantic role for checking author-supplied link text.
    pub kind: ReferenceKind,
    /// Number as printed, including any authored punctuation.
    pub number: Arc<str>,
    /// Authored title or anchor text, if available.
    pub title: Arc<str>,
    /// Label used when comparing a reference with its target.
    pub label: Arc<str>,
}

pub(crate) type Targets = BTreeMap<Arc<str>, ReferenceTarget>;
pub(crate) fn unprefixed(key: &str) -> Option<&str> {
    let (prefix, rest) = key.split_once(':')?;
    matches!(prefix, "sec" | "fig" | "tbl" | "eq" | "lst").then_some(rest)
}
pub(crate) fn find<'a, T>(map: &'a BTreeMap<Arc<str>, T>, key: &str) -> Option<&'a T> {
    find_entry(map, key).map(|(_, value)| value)
}
pub(crate) fn find_entry<'a, T>(map: &'a BTreeMap<Arc<str>, T>, key: &str) -> Option<(&'a Arc<str>, &'a T)> {
    let key = key.trim_start_matches('#');
    map.get_key_value(key).or_else(|| map.get_key_value(unprefixed(key)?))
}

impl Snapshot {
    /// Resolve a direct or Pandoc-prefixed destination in logarithmic time.
    /// Exact identifiers take precedence over a stripped prefix.
    pub fn reference_target(&self, key: &str) -> Option<&ReferenceTarget> {
        find(&self.targets, key)
    }
    /// The name of a destination in the longer book of this document, and what
    /// the book says of it. A resource that the document numbers goes first.
    pub(crate) fn given_name(&self, key: &str) -> Option<(&str, &crate::book_context::Named)> {
        let book = self.document().context()?.outline.as_deref()?;
        let own = self.targets.get(key.trim_start_matches('#'));
        if own.is_some_and(|t| matches!(t.kind, ReferenceKind::Resource(_))) {
            return None;
        }
        book.named(key).map(|(key, named)| (key.as_ref(), named))
    }
    /// The registered name of a destination.
    pub(crate) fn reference_key(&self, key: &str) -> Option<&str> {
        find_entry(&self.targets, key).map(|(key, _)| key.as_ref())
    }
    /// Locate the first placed fragment of a named destination in this revision.
    ///
    /// Text anchors use their owning block, and an entry of a glossary or
    /// a bibliography the row of its list. A figure placed by a citation can
    /// share a block with text and other figures. Only the matching object
    /// qualifies in that case. Missing and unplaced destinations return `None`.
    /// The search visits only the owning block's indexed locations.
    pub fn reference_location(&self, key: &str) -> Option<super::Location> {
        let (key, target) = find_entry(&self.targets, key)?;
        let locations = self.locations(target.block);
        if !matches!(target.kind, ReferenceKind::Resource(_)) {
            let first = locations.first().copied();
            let row = |&at: &super::Location| {
                self.fragment(at).is_some_and(|f| f.generated.is_some() && f.anchor.as_ref() == Some(key))
            };
            let row = locations.iter().copied().find(row);
            return row.or_else(|| self.marked(key, target.block, locations)).or(first);
        }
        locations.iter().copied().find(|&at| {
            self.fragment(at).is_some_and(|f| {
                matches!(f.role, super::Role::Figure | super::Role::Table) && f.anchor.as_ref() == Some(key)
            })
        })
    }
    /// The part of a block that holds the character an inline anchor or a
    /// mark of the index stands at.
    fn marked(&self, key: &str, id: crate::BlockId, locations: &[super::Location]) -> Option<super::Location> {
        let marks = &self.block(id)?.annotations;
        let mark = match key.strip_prefix("index-mark-") {
            Some(place) => {
                let number = place.split('-').nth(2).map_or(Some(1), |n| n.parse::<usize>().ok())?;
                marks.iter().filter(|m| m.name.as_ref() == "index").nth(number.checked_sub(1)?)
            }
            None => marks.iter().find(|m| m.name.as_ref() == "anchor" && m.attrs.get("id").is_some_and(|v| v == key)),
        }?;
        let source = self.source(id)?;
        let at = source.start.utf16 as i64 + mark.anchor;
        // A mark alone in its block, or after the last one of its page, stands
        // at the text beside it.
        let before = mark.anchor < mark.range.start;
        if locations.is_empty() || !before && at > source.end.utf16 as i64 {
            let printed = |index: usize| {
                let list = self.locations(crate::BlockId { index, ..id });
                list.first().copied().zip(list.last().copied())
            };
            let next = || (id.index + 1..self.chapter(id.chapter)?.len()).find_map(printed).map(|l| l.0);
            let last = || (0..id.index).rev().find_map(printed).map(|l| l.1);
            let beside = if before { last().or_else(next) } else { next().or_else(last) };
            return beside.or(locations.last().copied());
        }
        if locations.len() < 2 {
            return None;
        }
        // The text and a floating picture or table that it calls can
        // share the block. The caption and cells use the block's start
        // in the exchange, even when printed on a much later page.
        let mut first = None;
        for &location in locations.iter().rev() {
            let Some(f) = self.fragment(location) else { continue };
            if f.hidden || f.object.is_some() {
                continue;
            }
            let Some(line) = f.lines.iter().find(|line| line.role.is_text()) else { continue };
            first = Some(location);
            if self.exchange_line_source(f, line).is_some_and(|s| s.start.utf16 as i64 <= at) {
                break;
            }
        }
        first
    }
    /// Borrow the destination page. Its zero-based index and printed label
    /// remain available even when a reference prints only the resource number.
    pub fn reference_page(&self, key: &str) -> Option<&super::Page> {
        self.page(self.reference_location(key)?.page)
    }
    /// Logical destinations and their resolved editorial numbers.
    pub fn reference_targets(&self) -> impl Iterator<Item = (&str, &ReferenceTarget)> {
        self.targets.iter().map(|(key, value)| (key.as_ref(), value))
    }
}

pub(crate) fn resolve(settings: &mut Value, config: &Value, locale: &str) {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let data = DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/cross-references.json")).expect("cross-reference templates")
    });
    let tag = crate::project::label_key(config["locale"].as_str().unwrap_or(locale));
    let defaults = data.get(&tag).unwrap_or(&data["en"]);
    if !settings["crossRefs"].is_object() {
        settings["crossRefs"] = defaults.clone();
    }
    for key in ["chapter", "section", "page"] {
        let template = config["crossRefs"][key].as_str().filter(|s| !s.trim().is_empty());
        settings["crossRefs"][key] = match template {
            Some(s) if !s.contains("{n}") => format!("{}\u{a0}{{n}}", s.trim_end()).into(),
            Some(s) => s.into(),
            None => defaults[key].clone(),
        };
    }
}

pub(crate) fn letter_case(text: &str, case: Option<&str>) -> String {
    match case {
        Some("upper") => text.to_uppercase(),
        Some("lower") => text.to_lowercase(),
        Some("capitalize") if !text.is_empty() => {
            let mut chars = text.chars();
            chars.next().unwrap().to_uppercase().collect::<String>() + chars.as_str()
        }
        _ => text.into(),
    }
}
fn apply(template: &str, n: &str, case: Option<&str>) -> String {
    let Some((before, after)) = template.split_once("{n}") else { return letter_case(template, case) };
    let start = letter_case(before, case);
    let end = if start.trim().is_empty() { letter_case(after, case) } else { after.into() };
    format!("{start}{n}{end}")
}
fn already_worded(number: &str, template: &str) -> bool {
    if number.contains(char::is_whitespace) {
        return true;
    }
    let Some((before, after)) = template.split_once("{n}") else {
        return false;
    };
    let (before, after) = (before.trim().to_lowercase(), after.trim().to_lowercase());
    let number = number.to_lowercase();
    (!before.is_empty() && number.starts_with(&before)) || (!after.is_empty() && number.ends_with(&after))
}
fn style<'a>(attrs: &'a Attributes, defaults: &'a Value) -> &'a str {
    attrs
        .get("style")
        .map(String::as_str)
        .or_else(|| {
            ["kind", "type", "show", "format", "mode"]
                .iter()
                .any(|k| attrs.get(*k).is_some_and(|s| s == "page"))
                .then_some("page")
        })
        .or_else(|| defaults["defaultStyle"].as_str())
        .unwrap_or("default")
}
impl ReferenceTarget {
    pub(crate) fn needs_folio(&self, attrs: &Attributes, defaults: &Value) -> bool {
        if matches!(self.kind, ReferenceKind::Resource(_)) || attrs.get("text").is_some_and(|s| !s.is_empty()) {
            return false;
        }
        matches!(style(attrs, defaults), "page" | "pageNumber") || (self.title.is_empty() && self.number.is_empty())
    }
    pub(crate) fn render(&self, attrs: &Attributes, defaults: &Value, folio: Option<&str>) -> String {
        if let Some(text) = attrs.get("text").filter(|s| !s.is_empty()) {
            return text.clone();
        }
        let page = folio.filter(|s| !s.is_empty()).unwrap_or("?");
        let case = attrs.get("case").map(String::as_str);
        let style = style(attrs, defaults);
        let page_label = || apply(defaults["page"].as_str().unwrap_or("p.\u{a0}{n}"), page, case);
        if style == "pageNumber" {
            return page.into();
        }
        if style == "page" {
            return page_label();
        }
        if self.kind == ReferenceKind::Anchor && !self.number.is_empty() && !self.label.is_empty() {
            return match style {
                "number" => self.number.to_string(),
                "title" if !self.title.is_empty() => self.title.to_string(),
                _ => letter_case(&self.label, case),
            };
        }
        let number = self.number.trim_end_matches(|c: char| c.is_whitespace() || ".:)、。".contains(c)).trim();
        if style == "number" {
            return if !number.is_empty() {
                number.into()
            } else if !self.title.is_empty() {
                self.title.to_string()
            } else {
                page.into()
            };
        }
        if style != "title"
            && !number.is_empty()
            && let ReferenceKind::Heading(level) = self.kind
        {
            let key = if level == 1 { "chapter" } else { "section" };
            let template = defaults[key].as_str().unwrap_or("{n}");
            return if already_worded(number, template) { number.into() } else { apply(template, number, case) };
        }
        if self.title.is_empty() { page_label() } else { self.title.to_string() }
    }
}
