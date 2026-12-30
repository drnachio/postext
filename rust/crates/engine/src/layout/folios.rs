//! Page numbers follow the occupied page stream. A printed label can
//! override one sheet's identity without changing the running counter.
use super::Numbering;
use crate::{
    BlockId, Diagnostic, Document, Page, ParsedChapter, SourceRange, Styles, format_numeral, parse_number_format,
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The page where each block starts, as it is printed.
pub(super) fn labels(pages: &[Arc<Page>]) -> super::outline::Labels {
    let mut all: Vec<(BlockId, &Arc<str>)> = Vec::new();
    for page in pages {
        for f in page.fragments.iter() {
            if all.last().is_none_or(|(id, _)| *id != f.block) {
                all.push((f.block, &page.label));
            }
        }
    }
    // A stable sort keeps the first page of a block before the others.
    all.sort_by_key(|(id, _)| *id);
    all.dedup_by_key(|(id, _)| *id);
    let mut labels: BTreeMap<_, _> = all.into_iter().map(|(id, label)| (id, label.clone())).collect();
    for page in pages {
        if let Some(part) = page.part_opener() {
            labels.insert(part.block, page.label.clone());
        }
    }
    labels
}

impl Numbering {
    pub(super) fn read(start: Option<&str>, format: Option<&str>, locale: &str) -> Self {
        Self {
            start: start.and_then(positive),
            format: format.and_then(|s| parse_number_format(s, locale)),
            after: None,
        }
    }
}

pub(crate) fn positive(raw: &str) -> Option<i64> {
    let s = raw.trim();
    let mut n = 0i64;
    for c in s.strip_prefix('+').unwrap_or(s).chars() {
        let d = crate::markup::space::digit(c)?;
        n = n.checked_mul(10)?.checked_add(i64::from(d))?;
    }
    (n > 0).then_some(n)
}

pub(super) fn settings(doc: &Document, styles: &Styles, out: &mut Vec<Diagnostic>) {
    let config = doc.config();
    if let Some(raw) = config["page"]["pageNumbering"]["format"].as_str()
        && parse_number_format(raw, &styles.locale).is_none()
    {
        out.push(Diagnostic::warning(
            "unknownNumberFormat",
            format!("Unrecognized page numbering format {raw:?}. Using decimal."),
        ));
    }
    if let Some(raw) = config["numerals"].as_str()
        && raw != "auto"
        && crate::DigitSystem::from_name(raw).is_none()
    {
        out.push(Diagnostic::warning(
            "unknownNumerals",
            format!("Unrecognized numeral system {raw:?}. Using {}.", styles.numerals.name()),
        ));
    }
}

// Positive canonical decimal and Roman literals can advance across a spread.
// Abbreviations, leading zeros and mixed case are arbitrary literal labels.
pub(super) fn ordered(s: &str) -> Option<(i64, &'static str)> {
    if s.is_empty() || s.len() > 16 {
        return None;
    }
    if s.as_bytes()[0].is_ascii_digit() {
        let n = s.parse::<i64>().ok()?;
        return (!s.starts_with('0') && n <= 9_007_199_254_740_991).then_some((n, "decimal"));
    }
    let kind = if s.as_bytes()[0].is_ascii_uppercase() { "upper-roman" } else { "lower-roman" };
    let mut value = 0;
    let mut next = 0;
    for c in s.bytes().rev() {
        let number = match c.to_ascii_lowercase() {
            b'i' => 1,
            b'v' => 5,
            b'x' => 10,
            b'l' => 50,
            b'c' => 100,
            b'd' => 500,
            b'm' => 1000,
            _ => return None,
        };
        value += if number < next { -number } else { number };
        next = number;
    }
    ((1..=3999).contains(&value) && format_numeral(value, kind) == s).then_some((value, kind))
}

impl Page {
    /// Stable authored id on the opening sheet. A spread's second side
    /// and continuation sheets do not repeat it.
    pub fn stable_id(&self) -> Option<&str> {
        let c = self.composed.as_ref()?;
        if c.continuation != 0 || c.half == Some(1) {
            return None;
        }
        c.attrs.get("id").map(String::as_str).filter(|s| !s.is_empty())
    }

    /// Whether this sheet has a literal printed label. An explicitly
    /// empty label counts, including on the second side of a spread.
    pub fn has_explicit_label(&self) -> bool {
        let Some(c) = self.composed.as_ref() else { return false };
        c.continuation == 0
            && c.attrs.get("label").is_some_and(|s| c.half != Some(1) || s.is_empty() || ordered(s).is_some())
    }

    pub(super) fn stamp_label(&mut self) {
        let Some(c) = self.composed.as_ref() else { return };
        if c.continuation != 0 {
            return;
        }
        let Some(label) = c.attrs.get("label") else { return };
        let second = c.half == Some(1);
        if let Some((n, kind)) = ordered(label) {
            self.number = n + i64::from(second);
            self.number_format = kind.into();
            self.label = if second { format_numeral(n + 1, kind).into() } else { label.as_str().into() };
        } else if !second || label.is_empty() {
            self.label = label.as_str().into()
        }
    }
}

fn source(page: &Page, key: &str, doc: &Document, chapters: &[Arc<ParsedChapter>]) -> Option<SourceRange> {
    let c = page.composed.as_ref()?;
    let range = chapters.get(c.first.chapter)?.range(c.first.index)?;
    let Some(units) = c.sources.get(key) else {
        // The whole page, up to its closing fence.
        let last = chapters.get(c.last.chapter).and_then(|p| p.range(c.last.index));
        return Some(SourceRange { end: last.map_or(range.end, |r| r.end), ..range });
    };
    let source = &doc.chapter(range.chapter)?.source;
    Some(SourceRange {
        chapter: range.chapter,
        start: source.at_utf16(range.start.utf16 + units.start).ok()?,
        end: source.at_utf16(range.start.utf16 + units.end).ok()?,
    })
}

pub(super) fn check(
    pages: &[Arc<Page>],
    restarts: &[usize],
    doc: &Document,
    chapters: &[Arc<ParsedChapter>],
    out: &mut Vec<Diagnostic>,
) {
    let mut ids = BTreeMap::new();
    let mut explicit = false;
    let mut warn = |p: &Page, key: &str, code, message, details: Vec<(&str, serde_json::Value)>| {
        let d = Diagnostic::warning(code, message);
        let mut d = details.into_iter().fold(d, |d, (key, value)| d.with(key, value));
        d.source = source(p, key, doc, chapters);
        d.page = Some(p.index);
        out.push(d);
    };
    for p in pages {
        if let Some(id) = p.stable_id() {
            let first = *ids.entry(id).or_insert(p.index);
            if first != p.index {
                warn(
                    p,
                    "id",
                    "duplicatePageId",
                    format!("Page id {id:?} was first used on page {}.", first + 1),
                    vec![("id", id.into()), ("firstPageIndex", first.into())],
                );
            }
        }
        explicit |= p.has_explicit_label();
    }
    if !explicit {
        return;
    }
    let mut labels = BTreeMap::<&str, (usize, bool)>::new();
    let mut previous: Option<(i64, &str, &str)> = None;
    for p in pages {
        let label = p.label.as_ref();
        let authored = p.has_explicit_label();
        if !label.is_empty() {
            if let Some(&(first, custom)) = labels.get(label)
                && (authored || custom)
            {
                warn(
                    p,
                    "label",
                    "duplicatePageLabel",
                    format!("Label {label:?} was first used on page {}.", first + 1),
                    vec![("label", label.into()), ("firstPageIndex", first.into())],
                );
            } else {
                labels.insert(label, (p.index, authored));
            }
        }
        if restarts.binary_search(&p.index).is_ok() {
            previous = None
        }
        if let Some((value, format)) = ordered(label) {
            if authored
                && let Some((last, kind, before)) = previous
                && kind == format
                && value != last + 1
            {
                warn(
                    p,
                    "label",
                    "pageLabelOutOfSequence",
                    format!("Expected label {:?}. Found {label:?}.", format_numeral(last + 1, format)),
                    vec![
                        ("label", label.into()),
                        ("previousLabel", before.into()),
                        ("expectedLabel", format_numeral(last + 1, format).into()),
                    ],
                );
            }
            previous = Some((value, format, label));
        }
    }
}
