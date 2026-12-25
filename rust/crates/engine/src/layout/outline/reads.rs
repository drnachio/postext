//! What a chapter reads from the outline of its book. When the text of
//! another chapter changes, its pages stand if all of this is the same.
use super::{Labels, Outline, ReferenceTarget, ResourceLabel};
use crate::{BlockId, BlockKind, Inline, ParsedChapter, vdt::reference};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Names whose destination or number is another one.
pub(in crate::layout) struct Changes {
    names: BTreeSet<Arc<str>>,
}

impl Changes {
    pub fn between(old: &Outline, new: &Outline) -> Self {
        let mut names = BTreeSet::new();
        if !Arc::ptr_eq(&old.targets, &new.targets) {
            differ::<ReferenceTarget>(&old.targets, &new.targets, &mut names);
        }
        differ::<ResourceLabel>(&old.resources, &new.resources, &mut names);
        names.extend(old.explicit.symmetric_difference(&new.explicit).cloned());
        names.extend(old.pictures.placed.symmetric_difference(&new.pictures.placed).cloned());
        Self { names }
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Whether a chapter names any of them.
    pub fn reach(&self, chapter: &ParsedChapter) -> bool {
        if self.names.is_empty() {
            return false;
        }
        let named = |key: &str| {
            let key = key.trim_start_matches('#');
            self.names.contains(key) || reference::unprefixed(key).is_some_and(|k| self.names.contains(k))
        };
        chapter.blocks().any(|b| {
            matches!(&b.kind, BlockKind::Resource(key) if named(key))
                || b.attrs.values().any(|v| v.split([' ', ',']).any(named))
                || b.text.spans.iter().any(|s| match &s.role {
                    Inline::Reference(key) => named(key),
                    Inline::Link(to) => to.strip_prefix('#').is_some_and(named),
                    _ => false,
                })
        })
    }
}

fn differ<T: PartialEq>(a: &BTreeMap<Arc<str>, T>, b: &BTreeMap<Arc<str>, T>, out: &mut BTreeSet<Arc<str>>) {
    out.extend(a.iter().filter(|(key, value)| b.get(*key) != Some(value)).map(|(key, _)| key.clone()));
    out.extend(b.keys().filter(|key| !a.contains_key(*key)).cloned());
}

fn same<T: PartialEq>(a: &BTreeMap<BlockId, T>, b: &BTreeMap<BlockId, T>, chapter: usize) -> bool {
    let of = |m| BTreeMap::range(m, BlockId { chapter, index: 0 }..BlockId { chapter: chapter + 1, index: 0 });
    a.is_empty() && b.is_empty() || of(a).eq(of(b))
}

fn same_notes<T: PartialEq>(
    a: &BTreeMap<(usize, Arc<str>), T>,
    b: &BTreeMap<(usize, Arc<str>), T>,
    chapter: usize,
) -> bool {
    if a.is_empty() && b.is_empty() {
        return true;
    }
    let of = |m| BTreeMap::range(m, (chapter, Arc::from(""))..(chapter + 1, Arc::from("")));
    of(a).eq(of(b))
}

impl Outline {
    /// Whether both have the same titles in the same places, with the same
    /// numbers. The words of a title are those of its block.
    pub(in crate::layout) fn same_contents(&self, other: &Self) -> bool {
        self.contents == other.contents
    }

    /// Whether two outlines differ only in what their chapters hold, so
    /// that chapters can be compared one by one.
    pub(in crate::layout) fn comparable(&self, other: &Self) -> bool {
        #[cfg(feature = "csl")]
        if self.needs_citations || other.needs_citations || self.citation_pages.is_some() {
            return false;
        }
        let single = |o: &Self| {
            o.parts.is_empty()
                && o.fences.is_empty()
                && !o.needs.marks
                && o.marks.is_empty()
                && o.glossary.is_none()
                && !o.links.noted()
        };
        single(self)
            && single(other)
            && self.needs.resources == other.needs.resources
            && self.through_document == other.through_document
            && self.defaults == other.defaults
    }

    /// Whether an unchanged chapter has the same numbers, titles and
    /// objects in both. Names of other chapters are compared apart.
    pub(in crate::layout) fn same_in(&self, other: &Self, chapter: usize) -> bool {
        self.numbering.same_in(&other.numbering, chapter)
            && same(&self.prefixes, &other.prefixes, chapter)
            && same(&self.spaced, &other.spaced, chapter)
            && same(&self.titles, &other.titles, chapter)
            && same(&self.heading_values, &other.heading_values, chapter)
            && same(&self.sections, &other.sections, chapter)
            && same(&self.chapters, &other.chapters, chapter)
            && same(&self.strip_labels, &other.strip_labels, chapter)
            && same(&self.pictures.after, &other.pictures.after, chapter)
            && same(&self.cited_declarations, &other.cited_declarations, chapter)
            && same_notes(&self.notes, &other.notes, chapter)
            && same_notes(&self.note_numbers, &other.note_numbers, chapter)
    }

    /// Whether everything that a list or a reference can print is on the
    /// same folio in both.
    pub(in crate::layout) fn same_folios(&self, a: &Labels, b: &Labels) -> bool {
        // A list of contents asks for the first block from its title on.
        let entry = |l: &Labels, id: BlockId| {
            l.range(id..).next().filter(|(k, _)| k.chapter == id.chapter).map(|(k, label)| (*k, label.clone()))
        };
        self.contents.iter().all(|t| entry(a, t.id) == entry(b, t.id))
            && self.targets.values().all(|t| a.get(&t.block) == b.get(&t.block))
    }

    /// Whether the text of a chapter prints a list or a folio.
    pub(in crate::layout) fn prints_folios(&self, chapter: &ParsedChapter) -> bool {
        self.dependent
            && chapter.blocks().any(|b| {
                lists(&b.kind)
                    || b.text.spans.iter().any(|s| {
                        matches!(&s.role, Inline::Reference(key) if reference::find(&self.targets, key)
                            .is_some_and(|dest| dest.needs_folio(&s.attrs, &self.defaults)))
                    })
            })
    }
}

/// A list of the titles, the figures or the terms of the whole book.
pub(in crate::layout) fn lists(kind: &BlockKind) -> bool {
    matches!(kind, BlockKind::Directive(name)
        if matches!(name.as_ref(), "toc" | "index" | "references" | "bibliography" | "terms" | "glossary"))
}
