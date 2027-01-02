//! Position-aware edition input. A reference inside a footnote is ordered
//! at its first call, even when the definition is at the end of the source.
use super::{Cluster, Given, Output, Processor, Result};
use crate::{BlockId, BlockKind, CancellationToken, Inline, ParsedChapter, citations::References};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// The document address of one citation in a formatted edition.
#[derive(Clone, Debug)]
pub struct Occurrence {
    /// Physical source chapter and block within that chapter.
    pub block: BlockId,
    /// Span index in the parsed block, before expansion.
    pub span: usize,
    /// Zero-based citation chapter. A level-one heading can open a chapter.
    pub section: usize,
    /// Authored spelling to retain if no work matches this key.
    pub raw: Arc<str>,
    /// This citation occurs in the body of an existing authored note.
    pub in_note: bool,
    /// Optional resource identifier and the field containing the citation.
    pub caption: Option<(Arc<str>, &'static str)>,
}
/// Ordered citation inputs, available without composing or paginating a page.
#[derive(Debug, Default)]
pub struct Context {
    data: Arc<References>,
    clusters: Arc<[Cluster]>,
    addresses: Vec<Occurrence>,
    placed: bool,
    /// The chapters are the last ones of their book.
    pub(super) last: bool,
    /// The chapter of every citation is known.
    pub(super) divided: bool,
    /// What is wrong in the works that these chapters write.
    issues: Vec<crate::Diagnostic>,
}
impl Context {
    /// Extract references and put citations into reading order, in one edition.
    pub fn from_chapters<'a>(chapters: impl IntoIterator<Item = &'a ParsedChapter>) -> Result<Self> {
        Self::collect(None, chapters, None)
    }
    /// Collect citations in resource captions and notes when each resource
    /// is placed or first referenced, as well as the chapter body.
    pub fn for_document<'a>(
        doc: &crate::Document,
        chapters: impl IntoIterator<Item = &'a ParsedChapter>,
    ) -> Result<Self> {
        Self::collect(Some(doc), chapters, Some(doc.config()))
    }
    fn collect<'a>(
        doc: Option<&crate::Document>,
        chapters: impl IntoIterator<Item = &'a ParsedChapter>,
        edition: Option<&serde_json::Value>,
    ) -> Result<Self> {
        let mut anchored = BTreeSet::new();
        let chapters = chapters.into_iter().collect::<Vec<_>>();
        let data = References::from_chapters(chapters.iter().copied())?;
        let issues = data.diagnostics().to_vec();
        let mut out = Self { data: data.into(), last: true, divided: true, issues, ..Self::default() };
        let mut clusters = vec![];
        let mut note = 0;
        let mut section = 0;
        let mut occupied = false;
        for chapter in chapters {
            let mut anchored_here = BTreeSet::new();
            let mut notes = BTreeMap::new();
            let mut delayed = Vec::new();
            let mut entries = Vec::new();
            if occupied {
                section += 1;
                occupied = false;
            }
            for (index, b) in crate::markup::part::reading(chapter, edition) {
                if matches!(b.kind, BlockKind::Heading(1)) && occupied {
                    section += 1;
                    occupied = false;
                }
                if matches!(&b.kind,BlockKind::Directive(name) if name.as_ref()=="bibliography") {
                    out.placed = true;
                }
                for (span, run) in b.text.spans.iter().enumerate() {
                    if let Inline::Footnote(id) = &run.role
                        && b.footnote.is_none()
                        && !notes.contains_key(id)
                    {
                        note += 1;
                        notes.insert(id.clone(), (note, section));
                        occupied = true;
                    }
                    let Inline::Citation(raw) = &run.role else {
                        continue;
                    };
                    let Some(mut cluster) = Cluster::parse(raw) else {
                        continue;
                    };
                    let addr = Occurrence {
                        block: BlockId { chapter: chapter.number, index },
                        span,
                        section,
                        raw: raw.clone(),
                        in_note: b.footnote.is_some(),
                        caption: None,
                    };
                    if let Some(key) = &b.footnote {
                        delayed.push((key, addr, cluster));
                    } else {
                        note += 1;
                        cluster.note_index = note;
                        entries.push((addr, cluster));
                        occupied = true;
                    }
                }
                if let Some(doc) = doc.filter(|d| b.footnote.is_none() && !d.resources().is_empty()) {
                    let explicit = if let BlockKind::Resource(key) = &b.kind { Some(key) } else { None };
                    let linked = b
                        .text
                        .spans
                        .iter()
                        .filter_map(|s| if let Inline::Reference(key) = &s.role { Some(key) } else { None });
                    for id in explicit.into_iter().chain(linked) {
                        let Some(resource) =
                            doc.resource(id).or_else(|| doc.resource(crate::vdt::reference::unprefixed(id)?))
                        else {
                            continue;
                        };
                        // A later chapter that sets the figure again prints its words again.
                        let set = explicit.is_some_and(|own| own == id) && !anchored_here.contains(resource.id());
                        if !anchored.insert(resource.id()) && !set {
                            continue;
                        }
                        anchored_here.insert(resource.id());
                        let entry = resource.with_figure_words(chapter.figure_words(resource.id()));
                        for part in ["caption", "note"] {
                            let Some(value) = entry[part].as_str().filter(|v| v.contains('@')) else {
                                continue;
                            };
                            let text = crate::Parser::snippet(value, doc.config());
                            for (span, run) in text.spans.iter().enumerate() {
                                let Inline::Citation(raw) = &run.role else {
                                    continue;
                                };
                                let Some(mut cluster) = Cluster::parse(raw) else {
                                    continue;
                                };
                                cluster.note_index = note;
                                entries.push((
                                    Occurrence {
                                        block: BlockId { chapter: chapter.number, index },
                                        span,
                                        section,
                                        raw: raw.clone(),
                                        in_note: false,
                                        caption: Some((resource.id().into(), part)),
                                    },
                                    cluster,
                                ));
                                occupied = true;
                            }
                        }
                    }
                }
            }
            for (key, mut addr, mut cluster) in delayed {
                // A definition whose only call was suppressed contributes
                // neither a first mention nor a bibliography entry.
                (cluster.note_index, addr.section) = match notes.get(key).copied() {
                    Some(call) => call,
                    None if edition.is_some() => continue,
                    None => (0, section),
                };
                entries.push((addr, cluster));
            }
            entries.sort_by_key(|(_, cluster)| cluster.note_index);
            for (addr, cluster) in entries {
                out.addresses.push(addr);
                clusters.push(cluster);
            }
        }
        out.clusters = clusters.into();
        Ok(out)
    }
    /// The citations of a longer book that these chapters are a part of. Only
    /// their own have an address.
    pub(crate) fn of_book<'a>(
        doc: &crate::Document,
        chapters: impl IntoIterator<Item = &'a ParsedChapter>,
        book: &Given,
    ) -> Result<Self> {
        // A supplied book addresses citations by position in the source.
        // Filtering here would move later occurrences to the wrong slots.
        let own = Self::collect(Some(doc), chapters, None)?;
        let away = |section| Occurrence {
            block: BlockId::ELSEWHERE,
            span: 0,
            section,
            raw: "".into(),
            in_note: false,
            caption: None,
        };
        let section = |i: usize| book.sections.as_ref().map_or(0, |all| all[i]);
        let mut addresses: Vec<_> = (0..book.clusters.len()).map(|i| away(section(i))).collect();
        let mut place = |index: Option<&usize>, at: Occurrence| {
            // One that the book does not know yet prints as it is written.
            if let Some(slot) = index.and_then(|&i| addresses.get_mut(i)) {
                *slot = Occurrence { section: slot.section, ..at };
            }
        };
        let (worded, mut text): (Vec<_>, Vec<_>) = own.addresses.into_iter().partition(|at| at.caption.is_some());
        text.sort_by_key(|at| (at.block, at.span));
        for (at, index) in text.into_iter().zip(book.local.iter().map(Some).chain(std::iter::repeat(None))) {
            place(index, at);
        }
        let mut read = BTreeMap::<(String, &'static str), usize>::new();
        for at in worded {
            let Some((id, part)) = &at.caption else { continue };
            let key = (id.to_string(), *part);
            let index = read.entry(key.clone()).or_default();
            place(book.captions.get(&key).and_then(|all| all.get(*index)), at);
            *index += 1;
        }
        Ok(Self {
            data: book.works.clone(),
            clusters: book.clusters.clone(),
            addresses,
            // A scan made before the latest edit (or one that skipped
            // chapters without @) can miss the local directive. Never
            // append an automatic list after the one we just read.
            placed: own.placed || book.placed,
            last: book.last,
            divided: book.sections.is_some(),
            issues: own.issues,
        })
    }
    /// What is wrong in the works that these chapters write.
    pub(crate) fn issues(&self) -> &[crate::Diagnostic] {
        &self.issues
    }
    /// Whether the list of the works goes after these chapters, when nothing
    /// says where it goes.
    pub(crate) fn closes(&self) -> bool {
        self.last && !self.placed
    }
    /// The original works in source order, including uncited ones.
    pub fn references(&self) -> &References {
        &self.data
    }
    /// Each cluster is in note order and corresponds to the same ordinal in occurrences.
    pub fn clusters(&self) -> &[Cluster] {
        &self.clusters
    }
    /// Source addresses for the clusters and their formatted results.
    pub fn occurrences(&self) -> &[Occurrence] {
        &self.addresses
    }
    /// Whether the author explicitly placed a bibliography.
    pub fn placed(&self) -> bool {
        self.placed
    }
    /// Resolve explicit inclusions, including a wildcard, in addition to
    /// the distinct works cited by these clusters.
    pub fn selection(&self, all: bool) -> Vec<String> {
        if all || self.data.nocite().iter().any(|id| id == "*") {
            return self.data.items().iter().filter_map(|v| v["id"].as_str().map(str::to_owned)).collect();
        }
        let mut seen = BTreeSet::new();
        self.clusters
            .iter()
            .flat_map(|c| c.items.iter().map(|v| &v.id))
            .chain(self.data.nocite())
            .filter(|id| self.data.get(id).is_some() && seen.insert(*id))
            .cloned()
            .collect()
    }
    /// Process directly over parsed works and clusters. A missing reference
    /// remains explicit in the output instead of creating a fake entry.
    pub fn format(&self, processor: &Processor, include_uncited: bool, cancel: &CancellationToken) -> Result<Output> {
        processor.process_with(self.data.items(), &self.clusters, Some(&self.selection(include_uncited)), cancel)
    }
}
