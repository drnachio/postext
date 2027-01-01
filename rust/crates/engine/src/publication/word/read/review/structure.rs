//! What became of the paragraphs of the book as a whole.
use super::super::WordDocument;
use super::{
    Change, ChangeKind, ChangeStatus, Diagnostic, Edit, Offset, Revision, Value, WordVariant,
    passages::{Outline, Passage, standing},
    typed::{self, Notes},
};
use crate::{ResourceField, ResourceTarget};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Structure<'a> {
    /// The outline of each chapter, and the paragraphs typed in it.
    pub chapters: Vec<(Outline<'a>, Vec<Edit>)>,
    /// Fields of a resource that the file holds with no text.
    pub emptied: Vec<&'a Value>,
    pub notes: Notes,
}

fn rejected(resource: Option<ResourceTarget>, reason: &'static str, before: String) -> Change {
    let zero = Offset::default();
    Change {
        chapter: String::new(),
        resource,
        start: zero,
        end: zero,
        before,
        after: String::new(),
        kind: ChangeKind::Paragraph,
        status: ChangeStatus::Rejected,
        citation: None,
        citation_part: None,
        reason: Some(reason),
    }
}
fn resource<'a>(p: &Passage<'a>) -> Option<&'a str> {
    (p.kind() == "resource").then(|| p.f["target"]["resourceId"].as_str()).flatten()
}
fn field(p: &Passage<'_>) -> Option<ResourceField> {
    let target = &p.f["target"];
    let n = |k: &str| target[k].as_u64().unwrap_or_default() as usize;
    match target["field"].as_str()? {
        "caption" => Some(ResourceField::Caption),
        "note" => Some(ResourceField::Note),
        "cell" => Some(ResourceField::Cell { row: n("row"), column: n("col") }),
        _ => None,
    }
}

impl<'a> Structure<'a> {
    pub fn new(
        doc: &WordDocument,
        list: &[Passage<'a>],
        texts: &[&str],
        variant: WordVariant,
        editor: bool,
        result: &mut Revision,
    ) -> Self {
        let mut used = BTreeSet::new();
        // Losing every source bookmark by itself says nothing about
        // deletion. The sole contents of a chapter can be an exception
        // when both the chapter mark and the emptied box survived.
        let empty_box = texts.len() == 1
            && doc.review.chapters == 1
            && doc.review.loose.is_empty()
            && doc.review.records.is_empty()
            && texts[0].trim_start().trim_start_matches(':').starts_with("callout")
            && texts[0].lines().filter(|l| super::source::opens(l)).count() == 1
            && texts[0].lines().filter(|l| super::source::closes(l)).count() == 1
            && matches!(doc.review.empty_boxes.as_slice(), [kind] if list.iter().all(|p|
                p.chapter() == Some(0) && p.role().strip_prefix("para:PostextBox") == Some(kind)));
        let lost = !empty_box && !list.is_empty() && list.iter().all(|p| p.record.is_none());
        let kept = if lost { list.iter().map(Passage::id).collect() } else { standing(doc, list, &mut used) };
        let mut told = BTreeSet::new();
        let emptied = if lost { vec![] } else { resources(doc, list, &kept, &mut told, result) };
        let mut chapters: Vec<Vec<Passage<'a>>> = vec![vec![]; texts.len()];
        for p in list {
            if let Some(c) = p.chapter().and_then(|c| chapters.get_mut(c)) {
                c.push(*p);
            }
        }
        let notes = if lost { Notes::default() } else { Notes::new(doc, list, texts, editor) };
        let some = !lost && used.len() < doc.review.loose.len();
        let cleared = doc.review.cleared_notes();
        let outlines: Vec<_> = chapters
            .iter()
            .zip(texts)
            .map(|(own, text)| Outline::new(text, own, &kept, variant, some, &cleared))
            .collect();
        let (typed, left) =
            if some { typed::place(doc, list, &outlines, &used, &notes, &mut result.changes) } else { (vec![], 0) };
        let mut typed = typed.into_iter();
        if left > 0 {
            result
                .diagnostics
                .push(Diagnostic::warning("docxUnmapped", format!("{left} unanchored paragraphs were left out")));
        }
        for o in &outlines {
            told.extend(o.told());
        }
        // A label that the writer prints goes with what it labels.
        for run in list.chunk_by(|a, b| a.record.is_none() == b.record.is_none()) {
            if run[0].record.is_none() && run.iter().any(|p| told.contains(p.id())) {
                told.extend(run.iter().filter(|p| p.kind() == "generated").map(Passage::id));
            }
        }
        let missing = list
            .iter()
            .filter(|p| p.record.is_none() && !told.contains(p.id()) && (lost || !p.text().trim().is_empty()))
            .count();
        if missing > 0 {
            result.diagnostics.push(Diagnostic::warning(
                "docxLostBookmarks",
                format!("{missing} missing source bookmarks. Unanchored source was preserved"),
            ));
        }
        if lost {
            result.changes.push(rejected(None, "bookmarks-lost", String::new()));
        }
        let chapters = outlines.into_iter().map(|o| (o, typed.next().unwrap_or_default())).collect();
        Self { chapters, emptied, notes }
    }
}

/// A figure deleted whole still stands in the book, and so does a row of a
/// table. They are told and nothing is changed. A field without text in a
/// figure that stays is a field emptied.
fn resources<'a>(
    doc: &WordDocument,
    list: &[Passage<'a>],
    kept: &BTreeSet<&str>,
    told: &mut BTreeSet<&'a str>,
    result: &mut Revision,
) -> Vec<&'a Value> {
    let missing = |p: &Passage<'_>| p.record.is_none() && !kept.contains(p.id());
    if !list.iter().any(|p| resource(p).is_some() && missing(p)) {
        return vec![];
    }
    let standing: BTreeSet<_> = list.iter().filter(|p| !missing(p)).filter_map(resource).collect();
    let mut rows: BTreeMap<(&str, usize), (bool, Vec<usize>)> = BTreeMap::new();
    let mut removed = BTreeSet::new();
    let mut out = vec![];
    for (i, p) in list.iter().enumerate() {
        let Some(id) = resource(p) else { continue };
        let cell = field(p).and_then(|f| if let ResourceField::Cell { row, .. } = f { Some(row) } else { None });
        if let Some(row) = cell {
            let row = rows.entry((id, row)).or_insert((true, vec![]));
            row.0 &= missing(p) || p.text().trim().is_empty();
            row.1.push(i);
        }
        if !missing(p) {
            continue;
        }
        if !standing.contains(id) {
            told.insert(p.id());
            if let Some(field) = field(p).filter(|_| removed.insert(id)) {
                result.changes.push(rejected(
                    Some(ResourceTarget::new(id, field)),
                    "resource-removed",
                    p.text().into(),
                ));
            }
        } else if cell.is_none() && field(p).is_some() && !p.text().trim().is_empty() {
            told.insert(p.id());
            out.push(p.f);
        }
    }
    let mut whole: BTreeMap<&str, bool> = BTreeMap::new();
    for ((id, _), (gone, _)) in &rows {
        *whole.entry(id).or_insert(true) &= gone;
    }
    for ((id, row), (gone, cells)) in rows {
        let cells: Vec<_> =
            cells.into_iter().filter(|&i| missing(&list[i]) && !list[i].text().trim().is_empty()).collect();
        let (Some(&first), Some(&last)) = (cells.first(), cells.last()) else { continue };
        if !standing.contains(id) {
            continue;
        }
        told.extend(cells.iter().map(|&i| list[i].id()));
        // The cells stand there with no text, or the row went.
        let low = list[..first].iter().rev().find_map(|p| p.record).map_or(0, |r| r.place.to);
        let high = list[last + 1..].iter().find_map(|p| p.record).map_or(usize::MAX, |r| r.place.from);
        if gone && !doc.review.blanks.iter().any(|b| b.0 > low && b.0 < high) {
            let field = ResourceField::Cell { row, column: 0 };
            if whole[id] {
                if removed.insert(id) {
                    let before = list[first].text().into();
                    result.changes.push(rejected(Some(ResourceTarget::new(id, field)), "resource-removed", before));
                }
                continue;
            }
            let text: Vec<_> = cells.iter().map(|&i| list[i].text()).collect();
            result.changes.push(rejected(Some(ResourceTarget::new(id, field)), "table-row", text.join(" | ")));
        } else {
            out.extend(cells.iter().map(|&i| list[i].f));
        }
    }
    out
}
