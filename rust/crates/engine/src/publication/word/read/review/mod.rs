//! Apply a mapped Word review to an immutable project. The primary key is
//! the chapter file id, independent of order. Neither a Word style nor a
//! visible paragraph number is a source address.
mod copies;
mod cut;
mod diff;
mod equation;
mod field;
mod figures;
mod fragment;
mod heading;
mod marks;
mod merge;
mod passages;
mod resources;
mod source;
mod statement;
mod structure;
mod typed;
pub(super) use diff::{Hunk, difference, shortest};
pub(super) use marks::parse as marked;

use super::{CancellationToken, Diagnostic, Document, Index, Record, Result, Value, WordDocument, invalid, map};
use crate::{Offset, ResourceTarget};
use passages::Passage;
use std::collections::BTreeSet;
use std::ops::Range;

/// The Word edition declared by a verified Postext export map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordVariant {
    /// Neutral, editable manuscript.
    Semantic,
    /// Editable manuscript using the book design.
    Formatted,
    /// Page-anchored text frames.
    Facsimile,
}
/// Kind of contribution in a returned Word file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    /// Visible text or an editable equation.
    Text,
    /// Inline marks.
    Format,
    /// Paragraph boundary.
    Paragraph,
    /// A tracked insertion or deletion in the accepted view.
    Tracked,
}
/// Disposition of a proposed source change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeStatus {
    /// Applied in the returned revision.
    Applied,
    /// Competes with another edit, or no longer has a matching target.
    Conflict,
    /// Protected or unverified content. The original source is retained.
    Rejected,
}
/// An individual contribution. Applied coordinates refer to the current
/// input document before applying this batch. Conflicts and rejections use
/// coordinates from the export-time snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Stable chapter filename. Empty for a resource field.
    pub chapter: String,
    /// When present, both offsets are within this resource field.
    pub resource: Option<ResourceTarget>,
    /// Inclusive UTF-8 and UTF-16 boundary.
    pub start: Offset,
    /// Exclusive UTF-8 and UTF-16 boundary.
    pub end: Offset,
    /// Previous Markdown, or visible text for a protected generated label.
    pub before: String,
    /// Proposed replacement.
    pub after: String,
    /// Source of the contribution.
    pub kind: ChangeKind,
    /// Whether the contribution is included in the returned book.
    pub status: ChangeStatus,
    /// Machine-readable explanation for unresolved changes.
    /// On an applied edit, `bookmark-placed` identifies a paragraph
    /// matched by likeness, and `bookmark-unpaired` a deletion inferred
    /// beside such a match.
    /// `heading-copies` and `figure-copies` preserve the current source
    /// and report each distinct reading of one original field. An
    /// `ambiguous-figure-map` rejection has no reliable field offset.
    /// A `figure-syntax` rejection preserves the enclosing caption or note.
    /// Callout titles and labels use `callout-syntax`, `callout-copies`
    /// and `ambiguous-callout-map` for the corresponding outcomes.
    /// Paragraphs that stay as they were have their own reasons:
    /// `moved`, `joined`, `resource-removed`, `table-row`, `table-added`,
    /// `note-paragraph` and `unplaced`. A file that lost every bookmark
    /// gives a single `bookmarks-lost`. A surviving chapter mark can
    /// identify a sole stanza or an emptied box with its structure intact.
    pub reason: Option<&'static str>,
    /// Cited key, or all keys in order for a generated cluster.
    pub citation: Option<String>,
    /// Author-supplied `prefix`, `locator` or `suffix`, when identifiable.
    pub citation_part: Option<&'static str>,
}
/// A review annotation placed on the supplied book before applying edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// Chapter filename. Empty for a resource field.
    pub chapter: String,
    /// When present, both offsets are within this resource field.
    pub resource: Option<ResourceTarget>,
    /// Inclusive boundary.
    pub start: Offset,
    /// Exclusive boundary.
    pub end: Offset,
    /// Reviewer attribution, when included in the package.
    pub author: Option<String>,
    /// Visible annotation text.
    pub text: String,
}
/// A proposed book and the disposition of its edits. Discarding a
/// revision leaves the current document intact.
#[derive(Clone)]
pub struct Revision {
    /// Project with the accepted changes, sharing all unaffected chapters.
    pub document: Document,
    /// Edition the reviewer received.
    pub variant: WordVariant,
    /// Export-time identifier. This is a label, not a signature.
    pub export_id: String,
    /// Individual changes, including rejected edits and conflicts.
    pub changes: Vec<Change>,
    /// Historical code listings recovered from matching whole-line
    /// offsets when the writer recorded a pre-expansion range.
    pub recovered_code_ranges: usize,
    /// Annotations that could be placed on the input source.
    pub comments: Vec<Comment>,
    /// What to know of a file whose map was written again from the book.
    /// See [WordDocument::recover].
    pub notes: Vec<super::RecoveryNote>,
    /// Findings including unsupported and unanchored material.
    pub diagnostics: Vec<Diagnostic>,
}
impl Revision {
    /// True if at least one change was applied.
    pub fn changed(&self) -> bool {
        self.changes.iter().any(|e| e.status == ChangeStatus::Applied)
    }
}
impl WordDocument {
    /// Compare the embedded version 1 review map with this document and
    /// return a proposed revision. No filesystem operation occurs.
    pub fn apply(&self, current: &Document) -> Result<Revision> {
        self.apply_with(current, &CancellationToken::new())
    }
    /// Apply a mapped review with cooperative cancellation. A missing map,
    /// malformed source address or inconsistent anchor is an error. Read
    /// the returned outcomes before adopting the proposed document.
    pub fn apply_with(&self, current: &Document, cancel: &CancellationToken) -> Result<Revision> {
        cancel.check()?;
        let ids = current.chapters().enumerate().map(|(i, c)| (c.file.to_string(), i)).collect();
        self.apply_to(current, &ids, false, cancel)
    }

    /// Compare a returned file against the editor's chapter identifiers.
    /// Supply one unique nonempty identifier per current chapter, in current
    /// order. Unlike project filenames, editor identifiers are opaque strings.
    /// Empty input denotes a book from which all chapters have been removed.
    /// Editor reports include attempts to rewrite generated labels and
    /// retain the editor's distinct footnote and endnote prefixes.
    pub fn apply_named<'a>(
        &self,
        current: &Document,
        ids: impl IntoIterator<Item = &'a str>,
        cancel: &CancellationToken,
    ) -> Result<Revision> {
        cancel.check()?;
        let mut current_ids = Index::default();
        for (i, id) in ids.into_iter().enumerate() {
            if i >= current.chapter_count() || id.is_empty() || current_ids.insert(id.to_owned(), i).is_some() {
                return Err(crate::Error::Configuration("invalid or duplicate review chapter id".into()));
            }
        }
        if current_ids.len() != current.chapter_count() && !current_ids.is_empty() {
            return Err(crate::Error::Configuration("missing review chapter id".into()));
        }
        self.apply_to(current, &current_ids, true, cancel)
    }

    fn apply_to(
        &self,
        current: &Document,
        current_ids: &Index<usize>,
        editor: bool,
        cancel: &CancellationToken,
    ) -> Result<Revision> {
        let source = self.review.source.as_ref().ok_or_else(|| invalid("missing Postext export map"))?;
        if self.review.damaged {
            return Err(invalid("ambiguous or incomplete review bookmarks or fields"));
        }
        let variant = match (source["variant"].as_str(), source["design"].as_str()) {
            (Some("semantic"), Some("book")) => WordVariant::Formatted,
            (Some("semantic"), Some("plain") | None) => WordVariant::Semantic,
            (Some("formatted"), _) => WordVariant::Facsimile,
            _ => return Err(invalid("unknown Word design")),
        };
        let mut result = Revision {
            document: current.clone(),
            variant,
            export_id: string(&source["exportId"])?.into(),
            changes: vec![],
            recovered_code_ranges: 0,
            comments: vec![],
            notes: self.review.recovery.clone(),
            diagnostics: self.diagnostics.clone(),
        };
        if self.review.alike != 0 {
            result.diagnostics.push(Diagnostic::warning(
                "docxPlacedBookmark",
                format!("{} passages without bookmark were told from the text beside them", self.review.alike),
            ));
        }
        let mut bases = chapters(source)?;
        let fragments = array(&source["fragments"])?;
        let figures = figures::Figures::from_snapshot(&bases, fragments, variant, cancel)?;
        let mut fields = resources::Fields::default();
        let mut ids = BTreeSet::new();
        let empty = Record { complete: true, ..Record::default() };
        let mut list = Vec::with_capacity(fragments.len());
        // LibreOffice may rename the only bookmark in a note. A copy
        // made by the reviewer uses the same suffix. Never substitute
        // one for a surviving original, or choose between two copies.
        let mut renamed = std::collections::BTreeMap::new();
        for (name, record) in &self.review.records {
            if let Some((id, n)) = name.rsplit_once("_Copy_")
                && !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit())
                && !self.review.records.contains_key(id)
            {
                renamed.entry(id).and_modify(|v| *v = None).or_insert(Some(record));
            }
        }
        let mut matched = 0;
        let mut generated = vec![];
        let protected =
            if variant == WordVariant::Facsimile { heading::protected(fragments, cancel)? } else { BTreeSet::new() };
        for f in fragments {
            cancel.check()?;
            let id = string(&f["id"])?;
            if id.is_empty() || id.len() > 40 || !ids.insert(id) {
                return Err(invalid("invalid or duplicate fragment id"));
            }
            let Some(record) =
                self.review.records.get(id).or_else(|| renamed.get(id).copied().flatten()).filter(|r| r.complete)
            else {
                list.push(Passage { f, record: None });
                continue;
            };
            list.push(Passage { f, record: Some(record) });
            matched += 1;
            match f["target"]["kind"].as_str() {
                Some("markdown") => {
                    let index = number(&f["target"]["chapter"])?;
                    let ch = bases.get_mut(index).ok_or_else(|| invalid("unknown review chapter"))?;
                    ch.fragments.push((f, record));
                }
                Some("generated") => {
                    if editor {
                        let before = string(&f["text"])?;
                        let visible = |c: &char| !c.is_whitespace();
                        if !before.chars().filter(visible).eq(record.text.chars().filter(visible)) {
                            generated.push(Change {
                                chapter: String::new(),
                                resource: None,
                                start: Offset::default(),
                                end: Offset::default(),
                                before: before.to_owned(),
                                after: record.text.replace('\u{2029}', "\n"),
                                kind: ChangeKind::Text,
                                status: ChangeStatus::Rejected,
                                citation: None,
                                citation_part: None,
                                reason: Some("generated"),
                            });
                        }
                    }
                    if !fragment::unchanged(string(&f["text"])?, &record.text, variant == WordVariant::Facsimile) {
                        result.diagnostics.push(Diagnostic::warning(
                            "docxGeneratedReview",
                            format!("Ignored changed generated label in fragment {id}"),
                        ));
                    }
                }
                Some("resource") => {
                    fields.collect(source, f, record, &figures, &mut result)?;
                }
                _ => return Err(invalid("unknown review target")),
            }
        }
        let texts: Vec<_> = bases.iter().map(|b| b.text).collect();
        let structure = structure::Structure::new(self, &list, &texts, variant, editor, &mut result);
        for f in &structure.emptied {
            fields.collect(source, f, &empty, &figures, &mut result)?;
        }
        if self.review.records.len() > matched {
            result
                .diagnostics
                .push(Diagnostic::warning("docxExtraBookmarks", "Ignored source bookmarks absent from the export map"));
        }
        for (mut chapter, (outline, typed)) in bases.into_iter().zip(structure.chapters) {
            cancel.check()?;
            let index = current_ids.get(chapter.id).copied();
            chapter.fragments.retain(|(f, _)| f["id"].as_str().is_none_or(|id| !outline.skip.contains(id)));
            let mut plans = fragment::plan(
                &chapter,
                variant,
                cancel,
                &mut result.diagnostics,
                &protected,
                &structure.notes,
                self.review.marked_holders(),
            )?;
            result.recovered_code_ranges += plans.recovered;
            outline.finish(&mut plans, &self.review);
            plans.edits.extend(typed);
            structure.notes.close(&plans.original, &mut plans.edits);
            merge::place(merge::Address::Chapter(current, index), &chapter, plans, &self.review, &mut result, cancel)?;
        }
        fields.apply(current, &self.review, &mut result, cancel)?;
        result.changes.extend(generated);
        if result.comments.len() < self.review.comments.len() {
            result
                .diagnostics
                .push(Diagnostic::warning("docxCommentRange", "Some comments could not be placed safely"));
        }
        cancel.check()?;
        Ok(result)
    }
}
struct Base<'a> {
    id: &'a str,
    text: &'a str,
    fragments: Vec<(&'a Value, &'a Record)>,
}
fn chapters(map: &Value) -> Result<Vec<Base<'_>>> {
    let meta = array(&map["chapters"])?;
    let source = array(&map["snapshot"]["chapters"])?;
    if meta.len() != source.len() || meta.is_empty() {
        return Err(invalid("missing review chapter snapshots"));
    }
    let mut ids = BTreeSet::new();
    let mut out = Vec::with_capacity(meta.len());
    for (spec, data) in meta.iter().zip(source) {
        let id = string(&spec["id"])?;
        let text = string(&data["markdown"])?;
        if id.is_empty() || !ids.insert(id) || id != string(&data["id"])? || map::hash(text) != string(&spec["hash"])? {
            return Err(invalid("inconsistent chapter snapshot"));
        }
        out.push(Base { id, text, fragments: vec![] });
    }
    Ok(out)
}
pub(super) fn array(v: &Value) -> Result<&[Value]> {
    v.as_array().map(Vec::as_slice).ok_or_else(|| invalid("expected review array"))
}
fn number(v: &Value) -> Result<usize> {
    v.as_u64().and_then(|n| usize::try_from(n).ok()).ok_or_else(|| invalid("invalid source offset"))
}
pub(super) fn string(v: &Value) -> Result<&str> {
    v.as_str().ok_or_else(|| invalid("expected review string"))
}
pub(super) fn utf16(v: &[u16]) -> Result<String> {
    String::from_utf16(v).map_err(|_| invalid("split UTF-16 scalar"))
}

#[derive(Default)]
struct Plans {
    placements: Vec<(Range<usize>, bool)>,
    fields: Vec<field::Field>,
    recovered: usize,
    original: Vec<u16>,
    edits: Vec<Edit>,
    comments: Vec<(String, Range<usize>)>,
}
enum Issue {
    Rejected(&'static str, String),
    Copies(&'static str),
}

struct Citation {
    key: String,
    part: Option<&'static str>,
}
struct Edit {
    citation: Option<Box<Citation>>,
    at: Range<usize>,
    text: String,
    kind: ChangeKind,
    issue: Option<Issue>,
}
