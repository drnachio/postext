//! Resolve style-dependent citations once, before pagination. The parser
//! keeps original blocks. Each synthesized paragraph shares its owner's
//! address and has a separate revision-local identity in the VDT.
use super::{Content, Item, Outline, Plan, outline::note_label};
use crate::{
    Alignment, BlockId, BlockKind, CancellationToken, Composer, Diagnostic, Document, Error, Inline, Offset,
    ParagraphStyle, ParsedChapter, Result, Styles,
    citations::csl::{Edition, Entry, Given},
    markup::{Block, Marks, Span, Text},
    style::dim,
    vdt::{Generated, GeneratedKind, LineRole, ReferenceKind, ReferenceTarget, Role},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

type Key = (usize, Arc<str>);
type Replacements = BTreeMap<usize, Text>;

#[derive(Default)]
pub(super) struct Citations {
    pub changes: BTreeMap<BlockId, Replacements>,
    pub notes: BTreeMap<Key, Arc<Generated>>,
    pub captions: Worded,
    pub resource_notes: Worded,
    pub calls: BTreeMap<(BlockId, usize), Arc<str>>,
    pub(super) lists: BTreeMap<(BlockId, bool), Vec<Arc<Generated>>>,
    pub(super) label_width: usize,
    pub(super) seq: usize,
}
/// The words of the resources that cite, as they are written and as they are
/// printed. The figures of two chapters can give a resource different ones.
#[derive(Default)]
pub(super) struct Worded(BTreeMap<Arc<str>, Vec<(Arc<str>, Text)>>);

impl Worded {
    pub fn get(&self, key: &str, words: &str) -> Option<&Text> {
        self.0.get(key)?.iter().find(|(own, _)| own.as_ref() == words).map(|(_, text)| text)
    }
}

#[derive(Default)]
struct Read<'a> {
    section: Option<usize>,
    here: BTreeSet<&'a str>,
    so_far: BTreeSet<&'a str>,
    printed: BTreeSet<&'a str>,
    listed: bool,
}
impl<'a> Read<'a> {
    fn count(&mut self, edition: &'a Edition, index: usize) {
        if edition.printed(index).is_none() {
            return;
        }
        self.section = Some(edition.context().occurrences()[index].section);
        for item in &edition.context().clusters()[index].items {
            self.here.insert(&item.id);
            self.so_far.insert(&item.id);
        }
    }
    fn select(&mut self, edition: &'a Edition, scope: &str) -> Vec<&'a Entry> {
        let local = if scope == "book" { None } else { self.section.and_then(|n| edition.section(n)) };
        let entries = local.unwrap_or(&edition.output().bibliography.entries);
        let mut selected = vec![];
        for e in entries {
            if match scope {
                "chapter" => self.here.contains(e.id.as_str()),
                "new" => self.so_far.contains(e.id.as_str()) && !self.printed.contains(e.id.as_str()),
                _ => true,
            } {
                self.printed.insert(&e.id);
                selected.push(e);
            }
        }
        selected
    }
}
struct List<'a> {
    owner: BlockId,
    end: Option<usize>,
    title: &'a str,
    entries: Vec<&'a Entry>,
}
impl Citations {
    fn append(&mut self, list: List<'_>, outline: &mut Outline, (right, rtl): (bool, bool)) -> Result<()> {
        if list.entries.is_empty() {
            return Ok(());
        }
        let before = list.end.is_none();
        let at = list.end.unwrap_or(0);
        let items = self.lists.entry((list.owner, before)).or_default();
        let mut append = |kind: GeneratedKind, text: Text| -> Result<()> {
            if self.seq >= 1_000_000 {
                return Err(Error::Limit("generated bibliography paragraphs"));
            }
            items.push(Arc::new(Generated {
                ordinal: self.seq,
                kind,
                design: None,
                text,
                code: None,
                before,
                source: at..at,
            }));
            self.seq += 1;
            Ok(())
        };
        let title = list.title.trim();
        if !title.is_empty() {
            let strong = Marks { bold: true, ..Marks::default() };
            append(GeneratedKind::BibliographyHeading, Text::labelled(title, "", strong, Marks::default()))?;
        }
        for e in list.entries {
            let label = e.label.plain();
            self.label_width = self.label_width.max(label.chars().count());
            let text = Text::bibliography(e, right, rtl);
            Arc::make_mut(&mut outline.targets).entry(format!("ref-{}", e.id).into()).or_insert_with(|| {
                ReferenceTarget {
                    block: list.owner,
                    kind: ReferenceKind::Anchor,
                    number: label.into(),
                    title: text.value.clone(),
                    label: e.id.as_str().into(),
                }
            });
            append(GeneratedKind::BibliographyEntry(e.id.as_str().into()), text)?;
        }
        Ok(())
    }

    fn replacement(
        edition: &Edition,
        index: usize,
        span: &Span,
        links: bool,
        note: Option<(&str, bool)>,
        noted: (bool, bool),
    ) -> Option<Text> {
        let marker = edition.printed(index)?;
        let cluster = &edition.context().clusters()[index];
        let first = cluster.items.iter().find(|it| edition.entry(&it.id).is_some());
        let target = first.filter(|_| links).map(|it| format!("#ref-{}", it.id));
        let unknown = cluster
            .items
            .iter()
            .filter(|it| edition.context().references().get(&it.id).is_none())
            .map(|it| format!("@{}", it.id))
            .collect::<Vec<_>>()
            .join("; ");
        Some(Text::cited(span, marker, target.as_deref(), &unknown, note, noted))
    }

    /// Pagination may restart note numbering in a new column or spread.
    /// The call number changes independently of the CSL note body.
    pub(super) fn refresh(&mut self, numbers: &BTreeMap<Key, String>) {
        for (&(id, span), key) in &self.calls {
            if let Some(value) = numbers.get(&(id.chapter, key.clone()))
                && let Some(text) = self.changes.get_mut(&id).and_then(|row| row.get_mut(&span))
                && let Some(i) = text.spans.iter().position(|s| matches!(s.role, Inline::Footnote(_)))
            {
                *text = text.expanded("", &BTreeMap::from([(i, value.clone())]));
            }
        }
    }

    fn style(&self, styles: &Styles) -> Result<ParagraphStyle> {
        entries(styles, self.label_width)
    }
}

/// The type of a bibliography. `label` is the width in characters of its
/// widest label.
pub(crate) fn entries(styles: &Styles, label: usize) -> Result<ParagraphStyle> {
    let settings = &styles.settings;
    let b = &settings["citations"]["bibliography"];
    let page = &styles.page;
    let mut p = styles.body.overlay(b, page)?;
    let em = p.text.size;
    if b["lineHeight"].is_null() {
        p.text.leading = dim(&settings["bodyText"]["lineHeight"], page.dpi, em, p.text.leading);
    }
    p.text.italic = false;
    // A list of works stands at the start of the book's lines, whatever the
    // language of each entry.
    p.align = if settings["direction"] == "rtl" { Alignment::Right } else { Alignment::Left };
    // Ragged entries divide words only where ragged text may.
    p.local_breaks(&settings["bodyText"], &serde_json::Value::Null, &styles.locale);
    p.first_indent = 0.;
    p.indent = if label > 0 {
        dim(&b["labelWidth"], page.dpi, em, (label as f64 * 0.6 + 0.8) * em)
    } else {
        dim(&b["hangingIndent"], page.dpi, em, 2. * em)
    };
    p.before = em * 0.5;
    p.after = dim(&b["entrySpacing"], page.dpi, em, em * 0.3);
    p.snap = false;
    Ok(p)
}

/// A last chapter without text gets a block where the works are listed: it
/// opens a page of its own, and the list stands on it. A block of an earlier
/// revision goes when the list has another place.
///
/// Only the last chapter of `book` lists its works.
pub(crate) fn place_works(
    doc: &Document,
    chapters: &mut [Arc<ParsedChapter>],
    settings: &serde_json::Value,
    book: Option<&Given>,
) {
    let listed = |b: &Block| matches!(&b.kind, BlockKind::Directive(name) if name.as_ref() == "bibliography");
    let Some((last, before)) = chapters.split_last_mut() else { return };
    let ours = last.len() == 1 && last.block(0).is_some_and(|b| listed(b) && b.length == Offset::ZERO);
    if !ours && !last.is_empty() {
        return;
    }
    let bib = &settings["citations"]["bibliography"];
    let given = |c: &ParsedChapter| !c.front.metadata["nocite"].is_null();
    let cites = |b: &Block| b.own_spans().any(|s| matches!(s.role, Inline::Citation(_)));
    let wanted = bib["auto"] != false
        && bib["scope"] != "chapter"
        && match book {
            Some(book) => !book.placed && book.last && book.lists(bib["includeUncited"] == true),
            None => {
                !before.iter().any(|c| crate::markup::part::reading(c, Some(settings)).any(|(_, b)| listed(b)))
                    && (given(last)
                        || before.iter().any(|c| {
                            given(c) || crate::markup::part::reading(c, Some(settings)).any(|(_, b)| cites(b))
                        })
                        || bib["includeUncited"] == true
                        || doc.resources().iter().any(cited_words))
            }
        };
    if wanted != ours {
        let block = Block::new(BlockKind::Directive("bibliography".into()), Offset::ZERO);
        let items = wanted.then(|| (Arc::new(block), Offset::ZERO));
        Arc::make_mut(last).blocks = crate::sequence::Sequence::from_items(items);
    }
}
/// Whether the caption or the note of a resource may cite.
fn cited_words(r: &crate::Resource) -> bool {
    ["caption", "note"].iter().any(|key| r.metadata()[key].as_str().is_some_and(|s| s.contains('@')))
}

impl Outline {
    pub(super) fn may_cite(&self, doc: &Document, chapters: &[Arc<ParsedChapter>]) -> bool {
        let given =
            |c: &Arc<ParsedChapter>| !c.front.metadata["nocite"].is_null() || !c.front.metadata["references"].is_null();
        self.needs_citations
            || self.cited.as_ref().is_some_and(|book| book.last && !book.placed)
            || chapters.iter().any(given)
            || doc.resources().iter().any(cited_words)
    }

    pub(super) fn prepare_citations(
        &mut self,
        doc: &Document,
        chapters: &[Arc<ParsedChapter>],
        styles: &Styles,
        cancel: &CancellationToken,
    ) -> Result<()> {
        // The names of the book are never divided, whoever cites them.
        let named = self.cited.is_some() && styles.settings["citations"]["hyphenateNames"] == false;
        if !named && !self.may_cite(doc, chapters) {
            return Ok(());
        }
        let edition = self.citations(doc, chapters, cancel)?.clone();
        let data = edition.as_ref();
        let cfg = &styles.settings["citations"];
        let bib = &cfg["bibliography"];
        let automatic = bib["auto"] != false;
        let scope = bib["scope"].as_str().unwrap_or("book");
        let chapter_lists = scope == "chapter";
        let right = bib["labelAlign"] == "right";
        let rtl = styles.settings["direction"] == "rtl";
        let ctx = data.context();
        let links = cfg["link"] != false && (automatic || ctx.placed());
        let foot = &styles.settings["footnotes"];
        let warichu = data.notes() && cfg["notes"] == "warichu";
        let mut index = BTreeMap::<BlockId, Vec<usize>>::new();
        let mut output = Citations::default();
        self.diagnostics.extend_from_slice(ctx.issues());
        for (i, occurrence) in ctx.occurrences().iter().enumerate() {
            if occurrence.block == BlockId::ELSEWHERE {
                continue;
            }
            index.entry(occurrence.block).or_default().push(i);
            let block = occurrence.block;
            for key in &ctx.clusters()[i].items {
                if ctx.references().get(&key.id).is_none() {
                    self.diagnostics.push(
                        Diagnostic::warning("unknown-citation-key", format!("unknown citation key {}", key.id))
                            .at(chapters[block.chapter].range(block.index).unwrap()),
                    );
                }
            }
        }
        let mut read = None;
        for occurrence in ctx.occurrences() {
            let Some((key, field)) = &occurrence.caption else { continue };
            // The citations of one text follow one another.
            let at = (occurrence.block.chapter, key, *field);
            if read.replace(at) == Some(at) {
                continue;
            }
            let Some(resource) = doc.resource(key) else { continue };
            let spec = resource.with_figure_words(chapters[at.0].figure_words(key));
            let words = spec[field].as_str().unwrap_or_default();
            let worded = if *field == "caption" { &mut output.captions } else { &mut output.resource_notes };
            if worded.get(key, words).is_some() {
                continue;
            }
            let text = crate::Parser::snippet(words, doc.config());
            let mut replace = Replacements::new();
            for (i, s) in text.spans.iter().enumerate() {
                if let Inline::Citation(_) = &s.role
                    && let Some(index) = data.worded(at.0, key, field, i)
                    && let Some(entry) = Citations::replacement(data, index, s, links, None, (false, rtl))
                {
                    replace.insert(i, entry);
                }
            }
            if !replace.is_empty() {
                let printed = text.decorated("", &BTreeMap::new(), None, None, Some(&replace));
                worded.0.entry(key.clone()).or_default().push((words.into(), printed));
            }
        }
        let mut next = styles.start.note.unwrap_or(0) as usize;
        for (chapter, c) in chapters.iter().enumerate() {
            let mut active = Read::default();
            let continuous = matches!(foot["numbering"].as_str(), Some("document" | "book"));
            if !continuous {
                next = 0;
            }
            let mut seen = BTreeSet::new();
            for (i, b) in crate::markup::part::reading(c, Some(&styles.settings)) {
                cancel.check()?;
                let id = BlockId { chapter, index: i };
                if let BlockKind::Directive(name) = &b.kind
                    && name.as_ref() == "bibliography"
                {
                    let which = b
                        .attrs
                        .get("scope")
                        .map(String::as_str)
                        .filter(|s| matches!(*s, "book" | "chapter" | "new"))
                        .unwrap_or(scope);
                    let title = b.attrs.get("title").map_or(data.title(), String::as_str);
                    output.append(
                        List { owner: id, end: None, title, entries: active.select(data, which) },
                        self,
                        (right, rtl),
                    )?;
                    active.listed = true;
                    continue;
                }
                if chapter_lists && matches!(b.kind, BlockKind::Heading(1)) {
                    if automatic && !active.listed && !active.here.is_empty() {
                        output.append(
                            List { owner: id, end: None, title: data.title(), entries: active.select(data, "chapter") },
                            self,
                            (right, rtl),
                        )?;
                    }
                    active.here.clear();
                    active.listed = false;
                }
                if let Some(at) = index.get(&id) {
                    for &n in at {
                        active.count(data, n);
                    }
                }
                if b.kind == BlockKind::Heading(1)
                    && !continuous
                    && crate::math::numbering::counted(b, &styles.settings)
                {
                    next = 0;
                }
                if self.titles.contains_key(&id) {
                    continue;
                }
                let folded = warichu && b.footnote.is_none();
                // A note reads as the document does, whatever cites it.
                let own = if data.notes() && b.footnote.is_none() && !warichu { None } else { b.direction.as_deref() };
                let around = own.map_or(rtl, |dir| dir == "rtl");
                let closings = if folded { b.text.closings() } else { vec![] };
                for (j, span) in b.text.spans.iter().enumerate() {
                    if let Some(key) = self.links.call(id, j)
                        && seen.insert(key.clone())
                    {
                        next += 1;
                        self.note_numbers.insert((chapter, key.clone()), note_label(next, styles));
                    }
                    if let Inline::Footnote(key) = &span.role
                        && b.footnote.is_none()
                        && seen.insert(key.clone())
                    {
                        next += 1;
                        self.note_numbers.insert((chapter, key.clone()), note_label(next, styles));
                    }
                    let Inline::Citation(_) = &span.role else { continue };
                    let Some(n) = data.index(id, j) else { continue };
                    let note = folded.then(|| (data.narrative(n), closings.get(j + 1) == Some(&true)));
                    let noted = data.notes() && b.footnote.is_none() && !warichu;
                    let raised = noted || b.footnote.is_some();
                    let Some(mut text) = Citations::replacement(data, n, span, links, note, (raised, around)) else {
                        continue;
                    };
                    if noted {
                        let mut key: Arc<str> = format!("__cite-{n}").into();
                        while self.notes.contains_key(&(chapter, key.clone())) {
                            key = format!("_{key}").into();
                        }
                        next += 1;
                        let label = note_label(next, styles);
                        self.notes.insert((chapter, key.clone()), id);
                        self.note_numbers.insert((chapter, key.clone()), label.clone());
                        output.calls.insert((id, j), key.clone());
                        let repl = Text::citation_call(span, data.narrative(n), key.clone(), &label);
                        output.notes.insert(
                            (chapter, key.clone()),
                            Arc::new(Generated {
                                design: None,
                                ordinal: output.seq,
                                kind: GeneratedKind::CitationNote(key),
                                text,
                                before: false,
                                code: None,
                                source: 0..b.length.utf16,
                            }),
                        );
                        output.seq += 1;
                        text = repl;
                    }
                    output.changes.entry(id).or_default().insert(j, text);
                }
            }
            let tail = if chapter_lists {
                !active.listed && !active.here.is_empty()
            } else {
                // The block of `place_works` is the list itself.
                let made = active.listed && c.block(0).is_some_and(|b| b.length == Offset::ZERO);
                ctx.closes() && chapter + 1 == chapters.len() && !made
            };
            if automatic
                && tail
                && let Some(i) = c.len().checked_sub(1)
            {
                let owner = BlockId { chapter, index: i };
                let n = c.block(i).unwrap().length.utf16;
                output.append(
                    List { owner, end: Some(n), title: data.title(), entries: active.select(data, scope) },
                    self,
                    (right, rtl),
                )?;
            }
        }
        self.citation_pages = Some(Box::new(output));
        Ok(())
    }

    pub(super) fn note_key<'a>(&'a self, id: BlockId, span: usize, role: &'a Inline) -> Option<&'a Arc<str>> {
        match role {
            Inline::Footnote(key) => Some(key),
            Inline::Citation(_) => self.citation_pages.as_ref()?.calls.get(&(id, span)),
            _ => None,
        }
    }
}

/// The entries keep the size of the text of the document. `styles` leaves
/// out what a section changes in its own text.
pub(super) fn append_list(
    (plan, styles): (&Plan<'_>, &Styles),
    id: BlockId,
    before: bool,
    items: &mut Vec<Item>,
    worker: &mut Composer,
    width: f64,
    cancel: &CancellationToken,
) -> Result<()> {
    let Some(citations) = plan.outline.citation_pages.as_deref() else { return Ok(()) };
    let Some(list) = citations.lists.get(&(id, before)) else { return Ok(()) };
    let base = citations.style(styles)?;
    for (i, entry) in list.iter().enumerate() {
        cancel.check()?;
        let mut style = base.clone();
        if i > 0 {
            style.before = 0.;
        }
        let anchor = match &entry.kind {
            GeneratedKind::BibliographyEntry(key) => Some(format!("ref-{key}").into()),
            _ => None,
        };
        let text = &entry.text;
        let paragraph = worker.short(text, &style, width)?;
        if paragraph.lines.is_empty() {
            continue;
        }
        items.push(Item {
            skip: 0.,
            id,
            role: Role::Other("bibliography".into()),
            anchor,
            style: Arc::new(style),
            content: Content::Text {
                paragraph,
                kind: LineRole::Generated,
                marker: None,
                generated: Some(entry.clone()),
            },
        });
    }
    Ok(())
}

impl crate::Snapshot {
    /// Borrow the citation edition used by this composition if any
    /// citation, bibliography or reference data was present.
    pub fn citations(&self) -> Option<&crate::citations::csl::Edition> {
        self.citations.as_deref()
    }

    /// Additional calls to carry into the next chapter when numbering
    /// footnotes through the document. These calls were generated by CSL
    /// and are absent from the source footnote count.
    pub fn citation_footnotes(&self) -> usize {
        self.citation_footnotes
    }
}
