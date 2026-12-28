//! Position-aware edition input. A reference inside a footnote is ordered
//! at its first call, even when the definition is at the end of the source.
use super::{Cluster, Output, Processor, Result};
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
    data: References,
    clusters: Vec<Cluster>,
    addresses: Vec<Occurrence>,
    placed: bool,
}
impl Context {
    /// Extract references and put citations into reading order, in one edition.
    pub fn from_chapters<'a>(chapters: impl IntoIterator<Item = &'a ParsedChapter>) -> Result<Self> {
        Self::collect(None, chapters)
    }
    /// Collect citations in resource captions and notes when each resource
    /// is placed or first referenced, as well as the chapter body.
    pub fn for_document<'a>(
        doc: &crate::Document,
        chapters: impl IntoIterator<Item = &'a ParsedChapter>,
    ) -> Result<Self> {
        Self::collect(Some(doc), chapters)
    }
    fn collect<'a>(
        doc: Option<&crate::Document>,
        chapters: impl IntoIterator<Item = &'a ParsedChapter>,
    ) -> Result<Self> {
        let mut anchored = BTreeSet::new();
        let chapters = chapters.into_iter().collect::<Vec<_>>();
        let data = References::from_chapters(chapters.iter().copied())?;
        let mut out = Self { data, ..Self::default() };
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
            for (index, b) in chapter.blocks().enumerate() {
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
                (cluster.note_index, addr.section) = notes.get(key).copied().unwrap_or((0, section));
                entries.push((addr, cluster));
            }
            entries.sort_by_key(|(_, cluster)| cluster.note_index);
            for (addr, cluster) in entries {
                out.addresses.push(addr);
                out.clusters.push(cluster);
            }
        }
        Ok(out)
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
