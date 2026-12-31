//! Native flowing stories, with independently numbered sections, bookmarks
//! and a separate footnote part. No page composition is required.
pub(super) mod callout;
mod comics;
pub(super) mod composed;
mod empty;
mod equations;
mod exercises;
mod figures;
mod folios;
pub(super) mod group;
pub(super) mod lists;
mod section;
use folios::Folios;
pub(super) use folios::notes;
pub(super) use section::Foot;
use section::{Piece, Section, SectionEnd};
mod code;
mod heading;
pub(super) mod local;
mod part;
mod tables;
mod verse;
use super::{
    Diagnostic, Job, Manuscript, Result, Stage, Writer,
    map::{Fragment, Origin},
    numbering::{self, Marker},
    twips,
};
use crate::layout::BodyBlock;
use crate::{
    Block, BlockId, BlockKind, CancellationToken, SourceRange,
    markup::{ListKind, Text, section_break},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    ops::Range,
    sync::Arc,
};

fn can_place(resource: &crate::Resource) -> bool {
    let d = resource.metadata();
    d["bitmap"].is_object()
        || !d["svg"].is_null()
        || resource.is_picture_file()
        || resource.video_declaration().is_some()
        || d["video"]["poster"].is_object()
        || d["table"]["model"]["rows"].is_array()
}

pub(super) struct Story<'a> {
    pub source: &'a Manuscript<'a>,
    pub cancel: &'a CancellationToken,
    chapter: usize,
    counter: usize,
    last_list: Option<numbering::Run>,
    /// The margins of the pages under a heading style, and which it is.
    sides: Option<([f64; 2], usize)>,
    boxes: Vec<callout::Open>,
    groups: Vec<group::Group>,
    pub(super) in_resource: bool,
    /// The resource and the field whose words are being written.
    pub(super) citing: Option<(Arc<str>, Arc<str>)>,
    no_indent: bool,
    /// What opens the paragraph of each line of the poem being written that
    /// is still to come.
    pub(super) verses: std::vec::IntoIter<String>,
    /// The picture or the table being written has no entry in the catalog.
    local: bool,
    /// Pictures as wide as the page that a scope in columns cites. They
    /// follow it, for a scope has no columns of its own.
    later: Vec<(BlockId, Arc<str>)>,
    section: Section,
    /// The styled section that the text is in, and its sheets when they are
    /// not those of the book.
    styled: Option<Arc<crate::HeadingSection>>,
    /// The heading style whose running heads the text has come to, and the
    /// level of its heading.
    headed: Option<(usize, u8)>,
    sheet: Option<Arc<crate::Styles>>,
    folios: Folios,
    /// Only a piece of a block is being written.
    pub(super) piece: bool,
    /// The exercises whose solutions are still to be printed.
    pending: Vec<&'a crate::exercises::Exercise>,
    /// The next block with its gaps as they are printed.
    passage: Option<(Arc<crate::exercises::Looks>, Text)>,
    /// The templates of the page and the module that the text is in.
    sheets: Vec<composed::Sheet>,
    /// The pictures that belong over a frame, by its block.
    over: BTreeMap<usize, Vec<Range<usize>>>,
}
/// What the first pass over the book found: the names of each block, where
/// each scope ends, and the pictures already in place.
struct Track {
    anchors: BTreeMap<BlockId, Vec<String>>,
    scopes: BTreeMap<BlockId, usize>,
    cited_notes: BTreeSet<BlockId>,
    placed: BTreeSet<Arc<str>>,
}
impl Story<'_> {
    pub(super) fn callout_style(&self) -> Option<&Arc<crate::ParagraphStyle>> {
        self.named().map(|n| &n.paragraph).or_else(|| self.boxes.last().map(|o| &o.design.paragraph))
    }

    fn origin<'a>(&mut self, range: SourceRange, role: &'a str, note: bool) -> Origin<'a> {
        let chapter = self.chapter;
        let block = format!("c{chapter}b{}", self.counter);
        self.counter += 1;
        Origin { chapter, block, part: 0, range: range.start.utf16..range.end.utf16, role, note }
    }
}
impl Writer<'_> {
    fn reserve(&mut self, raw: &str) -> String {
        let mut name =
            raw.chars().take(40).map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect::<String>();
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            name.insert(0, 'b');
            name.truncate(40);
        }
        let mut result = name.clone();
        let mut i = 2;
        while !self.bookmarks.insert(result.to_ascii_lowercase()) {
            let suffix = format!("_{i}");
            name.truncate(40 - suffix.len());
            result = format!("{name}{suffix}");
            i += 1;
        }
        result
    }
    fn reserve_figure(&mut self, key: &str) {
        if !self.anchors.contains_key(key) {
            let name = self.reserve(key);
            self.anchors.insert(key.to_owned(), name);
        }
    }

    pub(super) fn flow(&mut self, source: &Manuscript<'_>, own: &[usize], job: &mut Job<'_>) -> Result<()> {
        self.body.push_str("<w:body>");
        let mut chapter_names = vec![];
        let mut numbering = Vec::with_capacity(source.chapters.len());
        let mut folios = if self.plain { Folios::default() } else { Folios::book(&self.styles) };
        let mut anchors = BTreeMap::<BlockId, Vec<String>>::new();
        let mut scopes = BTreeMap::new();
        let mut cited_notes = BTreeSet::new();
        for (id, name) in self.plan_contents(source, job.cancel)? {
            anchors.entry(id).or_default().push(name);
        }
        for (c, chapter) in source.document.chapters().enumerate() {
            let mut stack = Vec::new();
            job.cancel.check()?;
            let id = self.editor.map_or(chapter.file.as_ref(), |e| e.chapters[c].id.as_str());
            let name = self.reserve(&format!("chapter_{id}"));
            self.anchors.insert(id.to_owned(), name.clone());
            chapter_names.push(name);
            for (index, step) in source.outline.body(&source.chapters[c]) {
                let b = match step {
                    BodyBlock::Authored(b) => b,
                    BodyBlock::Picture(key) => {
                        if source.document.resource(key).is_some_and(|r| self.can_show(r)) {
                            self.reserve_figure(key);
                        }
                        continue;
                    }
                };
                for span in b.text.spans.iter() {
                    if let crate::Inline::Footnote(key) = &span.role
                        && let Some(&note) = source.outline.notes.get(&(c, key.clone()))
                    {
                        cited_notes.insert(note);
                    }
                }
                if b.footnote.is_some() {
                    continue;
                }
                if let BlockKind::Directive(name) = &b.kind
                    && name.as_ref() == "numbering"
                {
                    if !self.plain {
                        folios.change(b, &self.styles);
                    }
                    continue;
                }
                match &b.kind {
                    BlockKind::Begin(_) => stack.push(index),
                    BlockKind::End(name) => {
                        // The parser closes interrupted scopes with a
                        // zero-length recovery node. It owns no fence, and an
                        // open box keeps the source of its opening line.
                        if let Some(start) = stack.pop()
                            && (b.length.utf8 != 0 || !matches!(name.as_ref(), "callout" | "exercise" | "figure"))
                        {
                            scopes.insert(BlockId { chapter: c, index: start }, index);
                        }
                    }
                    _ => {}
                }
                // Reserve bookmarks for the figures this story will actually
                // place, including those after the first referring paragraph.
                if let BlockKind::Resource(key) = &b.kind
                    && (source.document.resource(key).is_some_and(|r| self.can_show(r))
                        || self.local(source.document, b).is_some())
                {
                    self.reserve_figure(key);
                } else {
                    for span in b.text.spans.iter() {
                        if let crate::Inline::Reference(key) = &span.role
                            && let Some((key, _)) = source.outline.cited_float(source.document, key)
                        {
                            self.reserve_figure(key);
                        }
                    }
                }
                if let BlockKind::Math(tex) = &b.kind {
                    for (_, key) in crate::math::numbering::labels(tex) {
                        if !self.anchors.contains_key(key) && source.outline.numbering.get(key).is_some() {
                            let name = self.reserve(key);
                            self.anchors.insert(key.into(), name);
                        }
                    }
                }
                if !matches!(b.kind, BlockKind::Resource(_))
                    && let Some(key) = b.attrs.get("id").filter(|v| !v.is_empty())
                {
                    let name = self.reserve(key);
                    self.anchors.entry(key.clone()).or_insert_with(|| name.clone());
                    anchors.entry(BlockId { chapter: c, index }).or_default().push(name);
                }
                for a in b.annotations.iter().filter(|a| a.name.as_ref() == "anchor") {
                    let key = a.attrs.get("id").map_or(a.label.as_ref(), String::as_str);
                    if !key.is_empty() && !self.anchors.contains_key(key) {
                        let name = self.reserve(key);
                        self.anchors.insert(key.into(), name.clone());
                        let id = BlockId { chapter: c, index };
                        if matches!(b.kind, BlockKind::Paragraph | BlockKind::ListItem(..) | BlockKind::Heading(_))
                            && let Some(range) = source.chapters[c].range(index)
                        {
                            let at = range.start.utf16 as i64 + a.anchor;
                            self.inline_anchors.entry(id).or_default().push((at, name));
                        } else {
                            anchors.entry(id).or_default().push(name);
                        }
                    }
                }
            }
            numbering.push(folios);
            folios = folios.next();
        }
        let mut track = Track { anchors, scopes, cited_notes, placed: BTreeSet::new() };
        let (mut styled, mut headed) = (None, None);
        for (c, chapter) in source.chapters.iter().enumerate() {
            job.send(Stage::Export, c, Some(source.chapters.len()))?;
            self.wear(own[c]);
            let from = self.reach();
            self.review.chapter();
            self.review.anchor(&chapter_names[c], &mut self.body)?;
            let mut s = Story {
                source,
                cancel: job.cancel,
                chapter: c,
                counter: 0,
                last_list: None,
                sides: None,
                boxes: Vec::new(),
                groups: Vec::new(),
                no_indent: false,
                verses: vec![].into_iter(),
                local: false,
                later: vec![],
                in_resource: false,
                citing: None,
                section: Section::default(),
                sheet: None,
                styled: styled.take(),
                headed,
                folios: numbering[c],
                piece: false,
                pending: vec![],
                passage: None,
                sheets: vec![],
                over: BTreeMap::new(),
            };
            s.sheet = self.sheet_of(s.styled.as_deref())?;
            let last = self.walk(&mut s, &mut track, c, 0..chapter.len())?;
            let last = BlockId { chapter: c, index: last };
            self.solutions(&mut s, &mut track, last, None)?;
            self.works(&mut s, last, false)?;
            self.section(&s, if c + 1 == source.chapters.len() { SectionEnd::Document } else { SectionEnd::Page })?;
            self.wore(from);
            (styled, headed) = (s.styled, s.headed);
        }
        job.send(Stage::Export, source.chapters.len(), Some(source.chapters.len()))
    }

    /// Writes some blocks of a chapter. Returns the last one that it wrote.
    fn walk(&mut self, s: &mut Story<'_>, track: &mut Track, chapter: usize, range: Range<usize>) -> Result<usize> {
        let source = s.source;
        let mut last = range.start;
        let mut next = range.start;
        // A box for the foot of its page, and the block that it goes before.
        let mut held: Option<(Range<usize>, usize)> = None;
        let whole = range == (0..source.chapters[chapter].len());
        for (index, step) in source.outline.body_from(&source.chapters[chapter], range.start) {
            if index >= range.end {
                break;
            }
            if let Some((block, _)) = held.take_if(|(_, until)| index >= *until) {
                self.walk(s, track, chapter, block)?;
            }
            if held.as_ref().is_some_and(|(block, _)| block.contains(&index)) {
                continue;
            }
            if index % 128 == 0 {
                s.cancel.check()?;
            }
            let id = BlockId { chapter, index };
            let b = match step {
                BodyBlock::Authored(b) => b,
                BodyBlock::Picture(key) => {
                    if let Some(resource) = source.document.resource(key)
                        && self.can_show(resource)
                        && track.placed.insert(key.clone())
                    {
                        s.last_list = None;
                        self.figure(s, id, resource, false)?;
                    }
                    continue;
                }
            };
            last = index;
            // An ornament is kept once, as the marker its author wrote.
            if index < next || section_break::fence(b) {
                continue;
            }
            if b.footnote.is_some() {
                if !track.cited_notes.contains(&id) && !self.note_ids.contains_key(&id) {
                    let mut range = source.chapters[chapter].range(index).unwrap();
                    // A parsed definition starts at its text. Include
                    // the source marker and indentation when retaining it.
                    let file = &source.document.chapter(chapter).unwrap().source;
                    let prefix = file.slice(0..range.start.utf8)?;
                    let line = prefix.rfind(['\r', '\n']).map_or(0, |i| i + 1);
                    if prefix[line..].trim_start().starts_with("[^") {
                        range.start = file.at_byte(line)?;
                    }
                    self.raw_source(s, range, &[], "footnote")?;
                }
                continue;
            }
            if whole
                && !s.nested()
                && let Some(until) = self.foot_box(&source.chapters[chapter], track, id)
            {
                held = Some((index..track.scopes[&id] + 1, until));
                continue;
            }
            next = self.step(s, track, id, b)?;
            let continues_list = matches!(b.kind, BlockKind::ListItem(..))
                && index + 1 < range.end
                && source.chapters[chapter]
                    .block(index + 1)
                    .is_some_and(|next| matches!(next.kind, BlockKind::ListItem(..)));
            if !s.nested() && !continues_list {
                for (id, key) in std::mem::take(&mut s.later) {
                    if let Some(resource) = source.document.resource(&key) {
                        self.figure(s, id, resource, false)?;
                    }
                }
            }
        }
        if let Some((block, _)) = held {
            self.walk(s, track, chapter, block)?;
        }
        Ok(last)
    }

    /// Where a box for the foot of its page is written: after the story that
    /// it closes. That is before the next heading as high as the last one, a
    /// new page or another of these boxes.
    fn foot_box(&self, chapter: &crate::ParsedChapter, track: &Track, id: BlockId) -> Option<usize> {
        let styles = crate::style::array(&self.styles.settings["calloutStyles"]);
        let low = |at: usize| {
            let b = chapter.block(at).filter(|b| matches!(&b.kind, BlockKind::Begin(n) if n.as_ref() == "callout"))?;
            let kind = b.attrs.get("type").map(String::as_str);
            let own = || styles.iter().find(|s| s["id"].as_str() == kind && kind.is_some())?["placement"].as_str();
            (b.attrs.get("placement").map(String::as_str).or_else(own) == Some("bottom")).then_some(())
        };
        low(id.index)?;
        let end = |at: usize| track.scopes.get(&BlockId { index: at, ..id }).copied().unwrap_or(at);
        let heading = |at: usize| match chapter.block(at)?.kind {
            BlockKind::Heading(level) => Some(level),
            _ => None,
        };
        let level = (0..id.index).rev().find_map(heading);
        let first = end(id.index) + 1;
        let mut at = first;
        while let Some(b) = chapter.block(at) {
            let last = end(at);
            let stops = matches!(&b.kind, BlockKind::Directive(n) if n.as_ref() == "pagebreak")
                || low(at).is_some()
                || (at..=last).find_map(heading).is_some_and(|h| level.is_none_or(|level| h <= level));
            if stops {
                break;
            }
            at = last + 1;
        }
        (at > first).then_some(at)
    }

    /// Writes one block. Returns the first block after what it printed, when
    /// that is more than itself.
    fn step(&mut self, s: &mut Story<'_>, track: &mut Track, id: BlockId, b: &Block) -> Result<usize> {
        let source = s.source;
        let chapter = &source.chapters[id.chapter];
        let index = id.index;
        let r = chapter.range(index).unwrap();
        if b.length.utf8 == 0 && matches!(&b.kind, BlockKind::End(n) if n.as_ref()=="callout") {
            return Ok(0);
        }
        self.turn_column(s, index)?;
        let level = match &b.kind {
            BlockKind::Heading(level) => Some(Some(*level)),
            BlockKind::Begin(name) if name.as_ref() == "part" => Some(None),
            _ => None,
        };
        if let Some(level) = level {
            source.outline.enter(&mut s.styled, id, level);
            s.sheet = self.sheet_of(s.styled.as_deref())?;
            s.headed = level.and_then(|level| self.styles.headed(s.headed, b, level));
            if s.nested() {
                s.section.reach(s.headed);
            }
        }
        self.works(s, id, true)?;
        match &b.kind {
            BlockKind::Begin(name) if name.as_ref() == "exercise" => return self.exercise(s, track, id, b),
            BlockKind::Heading(1) => self.solutions(s, track, id, None)?,
            BlockKind::Directive(name) if name.as_ref() == "solutions" => {
                self.solutions(s, track, id, Some(b))?;
                return Ok(0);
            }
            _ => {}
        }
        if chapter.comic(index).is_some() {
            return self.comic(s, track, id, b);
        }
        if let (BlockKind::Begin(name), Some(&end)) = (&b.kind, track.scopes.get(&id)) {
            if let Some(next) = self.part_scope(s, track, id, b, end)? {
                return Ok(next);
            }
            if let Some(next) = self.sheet_scope(s, track, id, b, end)? {
                return Ok(next);
            }
            let targets = track.anchors.get(&id).map_or(&[][..], Vec::as_slice);
            if name.as_ref() == "callout" {
                self.open_callout(s, id, b, end, targets)?;
                return Ok(0);
            }
            if group::groups(name) {
                if self.open_group(s, id, b, name, end, targets)? {
                    return Ok(end + 1);
                }
                return Ok(0);
            }
        }
        if s.groups.last().is_some_and(|open| open.end == index) {
            self.close_group(s)?;
            return Ok(0);
        }
        if s.boxes.last().is_some_and(|open| open.end == index) {
            self.close_callout(s)?;
            return Ok(0);
        }
        if matches!(b.kind, BlockKind::Score(_)) {
            if !self.score(s, b)? {
                let targets = track.anchors.get(&id).map_or(&[][..], Vec::as_slice);
                self.raw_source(s, r, targets, "score")?;
                self.warnings.push(
                    Diagnostic::warning(
                        "scoreWithoutFallback",
                        "Kept music notation because the score has no engraved systems.",
                    )
                    .at(r),
                );
            }
            return Ok(0);
        }
        if let Some(resource) = self.local(source.document, b)
            && self.cells_written(s, id, &resource)?
        {
            s.last_list = None;
            s.local = true;
            self.figure(s, id, &resource, true)?;
            s.local = false;
            return Ok(0);
        }
        if b.is_markdown_table() {
            self.band(s, id, Piece::Flow(false))?;
            self.literal_table(s, id, r, track.anchors.get(&id).map_or(&[], Vec::as_slice))?;
            return Ok(0);
        }
        if let BlockKind::Resource(key) = &b.kind {
            if let Some(resource) = source.document.resource(key).filter(|r| self.can_show(r)) {
                s.last_list = None;
                self.figure(s, id, resource, true)?;
                return Ok(0);
            }
            if b.model.as_deref().is_some_and(|m| m["kind"] == "figure") {
                // A standalone Markdown file can name a figure without
                // carrying the book's resources. Keep the entire fence and
                // its labels in one editable source control.
                s.last_list = None;
                self.band(s, id, Piece::Flow(false))?;
                let names = track.anchors.get(&id).map_or(&[][..], Vec::as_slice);
                self.raw_source(s, r, names, "figure")?;
                self.warnings
                    .push(Diagnostic::warning("docxSource", format!("kept figure {key} as editable source")).at(r));
                return Ok(0);
            }
        }
        if let BlockKind::Directive(name) = &b.kind {
            match name.as_ref() {
                // Data for the citations and the terms is not
                // reading matter. Its source stays as it is.
                "numbering" | "references" | "terms" | "bibliography" => return Ok(0),
                "toc" => {
                    self.contents(s, id)?;
                    return Ok(0);
                }
                "index" => {
                    self.index(s, id, b)?;
                    return Ok(0);
                }
                "glossary" => {
                    self.glossary(s, id)?;
                    return Ok(0);
                }
                "space" => {
                    self.space(s, id, b)?;
                    return Ok(0);
                }
                "pagebreak" | "columnbreak" => {
                    self.flow_break(s, id, name)?;
                    return Ok(0);
                }
                _ => {}
            }
        }
        let heading = matches!(b.kind, BlockKind::Heading(_)).then(|| self.styles.of(b));
        let piece = heading.as_deref().map_or(Piece::Flow(false), |h| Piece::Heading(b, h));
        self.band(s, id, piece)?;
        let targets = track.anchors.get(&id).map_or(&[][..], Vec::as_slice);
        let mut designed = false;
        if let Some(style) = heading {
            designed = self.designed_heading(s, id, b, r, targets, &style)?;
        }
        if !designed {
            self.paragraph(s, id, b, r, targets)?;
        }
        self.cited_pictures(s, track, id)?;
        Ok(0)
    }

    /// The pictures that a paragraph is the first to cite.
    fn cited_pictures(&mut self, s: &mut Story<'_>, track: &mut Track, id: BlockId) -> Result<()> {
        let source = s.source;
        let Some(b) = source.chapters[id.chapter].block(id.index) else { return Ok(()) };
        for span in b.text.spans.iter() {
            if let crate::Inline::Reference(key) = &span.role
                && let Some((key, resource)) = source.outline.cited_float(source.document, key)
                && track.placed.insert(key.clone())
            {
                let columns = super::columns::crossed(&self.sheet(s).page);
                let placement = resource.placement_in(source.document);
                // Keep the relative order of editable fragments identical
                // in the book and its plain review copy.
                let wide = placement.plate_area().is_some() || columns > 1 && placement.spans_page(columns, true);
                // Keep a float outside a box or a list. A designed frame
                // owns the picture and retains its local reading order.
                if s.sheets.is_empty()
                    && (!s.boxes.is_empty() || matches!(b.kind, BlockKind::ListItem(..)) || wide && s.nested())
                {
                    s.later.push((id, key.clone()));
                    continue;
                }
                self.figure(s, id, resource, false)?;
            }
        }
        Ok(())
    }

    pub(super) fn footnote(&mut self, s: &mut Story<'_>, key: &Arc<str>) -> Result<Option<usize>> {
        let Some(&id) = s.source.outline.notes.get(&(s.chapter, key.clone())) else {
            return Ok(None);
        };
        // Reusing a footnote id creates a second empty note in
        // LibreOffice. Leave subsequent calls in their source spelling.
        if self.note_ids.contains_key(&id) {
            return Ok(None);
        }
        self.notes_written += 1;
        let number = self.notes_written;
        self.note_ids.insert(id, number);
        let chapter = &s.source.chapters[id.chapter];
        let b = chapter.block(id.index).unwrap();
        let r = chapter.range(id.index).unwrap();
        let (runs, f) = self.runs(s, id, r, &b.text, true)?;
        write!(
            self.notes,
            r#"<w:footnote w:id="{number}"><w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> </w:t></w:r>"#
        )?;
        self.review.wrap(&mut self.notes, &runs, f, s.origin(r, "footnote", true))?;
        self.notes.push_str("</w:p></w:footnote>");
        Ok(Some(number))
    }

    /// Room for some lines of the text, as an empty paragraph.
    fn space(&mut self, s: &mut Story<'_>, id: BlockId, b: &Block) -> Result<()> {
        self.band(s, id, Piece::Flow(false))?;
        let lines = crate::markup::space::lines(b.attrs.get("lines").map(String::as_str));
        let line = if self.plain { 276. } else { twips(self.styles.body.text.leading, self.styles.page.dpi) as f64 };
        self.control("ptx:space", None)?;
        self.spacer(((line * lines).round() as i64).max(20), false)?;
        self.body.push_str("</w:sdtContent></w:sdt>");
        s.last_list = None;
        s.no_indent = true;
        Ok(())
    }

    fn literal_table(&mut self, s: &mut Story<'_>, id: BlockId, range: SourceRange, anchors: &[String]) -> Result<()> {
        let doc = s.source.document;
        let raw = doc.chapter(id.chapter).unwrap().source.slice(range.start.utf8..range.end.utf8)?;
        let text = crate::Source::new(raw.into_owned());
        let parsed = crate::Parser::new().prose(id.chapter, &text, doc.config())?;
        self.warnings.push(
            Diagnostic::warning("docxPipeTable", "kept the pipe table as editable source for Word review").at(range),
        );
        for (i, b) in parsed.blocks().enumerate() {
            s.cancel.check()?;
            let sub = parsed.range(i).unwrap();
            let at = SourceRange { chapter: id.chapter, start: range.start + sub.start, end: range.start + sub.end };
            s.passage = self.blanked(s, id, &b.text)?;
            self.paragraph(s, id, b, at, if i == 0 { anchors } else { &[] })?;
        }
        Ok(())
    }

    fn paragraph(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        b: &Block,
        r: SourceRange,
        anchors: &[String],
    ) -> Result<()> {
        let mut p = String::new();
        let mut replacement = None;
        let mut role = "body".to_owned();
        let mut style = "Normal".to_owned();
        if !matches!(b.kind, BlockKind::ListItem(..)) {
            s.last_list = None;
        }
        match &b.kind {
            BlockKind::Heading(n) => {
                let tone = self.tone().clone();
                let named =
                    crate::math::numbering::heading_style(b, &tone.settings).and_then(|(_, v)| v["id"].as_str());
                role = named.map_or_else(|| format!("heading:{n}"), |name| format!("heading:{n}:{name}"));
                let own = tone.of(b);
                style = match named {
                    Some(name) => self.heading_base(*n, Some((name, &*own)))?,
                    None => self.heading_in_part(*n)?,
                };
                let listed = s.source.outline.listed_heading(id);
                let outline = if listed { n.saturating_sub(1).min(8) } else { 9 };
                // The first line of a box is at its top.
                if s.boxes.last().is_some_and(|open| open.body_start == self.body.len()) {
                    p.push_str(r#"<w:spacing w:before="0"/>"#);
                }
                write!(p, r#"<w:outlineLvl w:val="{outline}"/>"#)?;
            }
            BlockKind::Paragraph if b.verse && s.passage.is_none() => return self.verse(s, (id, r), b, anchors),
            BlockKind::Paragraph if b.verse => {
                style = "PostextVerse".into();
                role = "verse".into();
            }
            BlockKind::Paragraph if section_break::stands(b) => return self.section_break(s, r, b, anchors),
            BlockKind::Paragraph => {
                self.body_tabs(&mut p, s, b)?;
                let named = s.named().map(|n| &n.id);
                if let Some(id) = named.or_else(|| s.boxes.last().map(|open| &open.design.body)) {
                    style = id.clone();
                    role = format!("para:{style}");
                }
                let flush = if self.plain {
                    s.no_indent
                        || s.boxes.last().is_some_and(|open| open.body_start == self.body.len())
                            && self.styles.settings["bodyText"]["indentFirstInBox"] != true
                } else {
                    let styles = self.tone();
                    let own = s.named().map(|n| &n.paragraph).or_else(|| s.boxes.last().map(|o| &o.design.paragraph));
                    let own = own.unwrap_or(&styles.body);
                    // A hanging first line stays.
                    own.first_indent > 0. && own.indent == 0. && {
                        let doc = (s.source.document, &**styles);
                        let chapter = &s.source.chapters[id.chapter];
                        crate::layout::stands_flush(doc, chapter, (id.index, b), s.boxes.is_empty(), |_| None)
                    }
                };
                if flush {
                    p.push_str(r#"<w:ind w:firstLine="0"/>"#);
                }
            }
            BlockKind::Quote => {
                role = "quote".into();
                style = "Quote".into();
            }
            BlockKind::ListItem(kind, level, start) => {
                let ordered = matches!(kind, ListKind::Ordered);
                let name = match kind {
                    ListKind::Ordered => "ordered",
                    ListKind::Bullet => "unordered",
                    ListKind::Task(_) => "task",
                };
                role = format!("list:{name}:{level}");
                let region = s.boxes.last();
                style = region.map_or("ListParagraph", |o| o.design.list.as_str()).into();
                if let Some(design) = region.map(|o| &o.design).filter(|d| d.known()) {
                    let look = (r#"<w:ind w:firstLine="0"/><w:contextualSpacing/>"#, "");
                    self.own_style(&design.list, &design.list_name, &design.body, look)?;
                }
                let chapter = &s.source.chapters[id.chapter];
                let items = |from: usize| (from..chapter.len()).map_while(|i| chapter.block(i)).map(|b| &b.kind);
                let series = self.callouts.series(region, self.plain);
                let item = (kind, *level, start.unwrap_or(1) as usize);
                let (run, list, first) = self.list_of(s.last_list, item, series, || Marker::levels(items(id.index)));
                s.last_list = Some(run);
                let tail = match items(id.index + 1).next() {
                    Some(BlockKind::ListItem(k, n, _)) => *n <= 1 && Marker::of(k) != run.first,
                    _ => true,
                };
                let level = level.saturating_sub(1).min(8);
                write!(p, r#"<w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{list}"/></w:numPr>"#)?;
                self.body_tabs(&mut p, s, b)?;
                let local = region.filter(|o| o.design.known()).map(|o| &o.design.lists);
                let settings = crate::style::ListSettings::new(&self.styles, ordered, local);
                let em = region.map_or(self.styles.body.text.size, |o| o.design.paragraph.text.size);
                let dpi = self.styles.page.dpi;
                let size = |v: &serde_json::Value| crate::style::pixels(v, dpi, em).ok();
                let gap = |key: &str, default: f64| twips(size(settings.dimension(key)).unwrap_or(em * default), dpi);
                // An item after a deeper one has the space of its own list.
                let between = match items(id.index + 1).next() {
                    Some(BlockKind::ListItem(k, n, _)) if n.saturating_sub(1).min(8) < level => {
                        let ordered = matches!(k, ListKind::Ordered);
                        let next = crate::style::ListSettings::new(&self.styles, ordered, local);
                        twips(size(next.dimension("itemSpacing")).unwrap_or(0.), dpi)
                    }
                    _ => gap("itemSpacing", 0.),
                };
                // A number much larger than the words does not open their line.
                let number = settings.level(0).get("fontSize").unwrap_or(&settings.base["numberFontSize"]);
                let tall = !self.plain && ordered && level == 0 && size(number).is_some_and(|px| px > em * 1.05);
                let tall = tall && !b.text.spans.iter().any(|s| matches!(s.role, crate::Inline::Math(_)));
                let line = region.map_or(self.styles.body.text.leading, |o| o.design.paragraph.text.leading);
                let line =
                    if tall { format!(r#" w:line="{}" w:lineRule="exact""#, twips(line, dpi)) } else { String::new() };
                let top = region.is_some_and(|o| o.body_start == self.body.len());
                let before = if self.plain || top { 0 } else { gap("marginTop", 1.5) };
                let after = match (self.plain, tail) {
                    (true, true) => 120,
                    (true, false) => 60,
                    (false, true) => gap("marginBottom", 1.5),
                    (false, false) => between,
                };
                let begin = if first { format!(r#" w:before="{before}""#) } else { String::new() };
                write!(p, r#"<w:spacing{begin} w:after="{after}"{line}/><w:contextualSpacing w:val="0"/>"#)?;
                if let Some(align) = s.named().map(|n| n.align).or_else(|| region.map(|o| o.design.align)) {
                    write!(p, r#"<w:jc w:val="{align}"/>"#)?;
                }
            }
            BlockKind::Math(tex) => {
                s.no_indent = true;
                return self.display_equation(s, id, r, tex, anchors);
            }
            BlockKind::Code(language) => return self.listing(s, (r, b), language, anchors),
            _ => {
                let raw = s.source.document.chapter(id.chapter).unwrap().source.slice(r.start.utf8..r.end.utf8)?;
                replacement = Some(Text::plain(&raw, 0));
                role = "source".into();
                style = "PostextSource".into();
                self.warnings.push(
                    Diagnostic::warning("docxSource", format!("kept {} as editable source", b.kind.name())).at(r),
                );
            }
        }
        s.no_indent = matches!(b.kind, BlockKind::Heading(_));
        if let Some((looks, text)) = s.passage.take() {
            write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{p}</w:pPr>"#)?;
            for name in anchors {
                self.review.anchor(name, &mut self.body)?;
            }
            self.words_of(s, (id, &looks), &text, "exercise:gaps", false)?;
            self.body.push_str("</w:p>");
            return Ok(());
        }
        let (runs, f) =
            self.runs(s, id, r, replacement.as_ref().unwrap_or_else(|| s.source.outline.title(id, b)), false)?;
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{p}</w:pPr>"#)?;
        for name in anchors {
            self.review.anchor(name, &mut self.body)?;
        }
        if s.no_indent
            && let Some(prefix) =
                s.source.outline.number(id).filter(|s| !s.is_empty()).map(String::from).or_else(|| s.badge(id))
        {
            let marker = self.generated_text(s, &prefix)?;
            self.body.push_str(&marker);
        }
        self.review.wrap(&mut self.body, &runs, f, s.origin(r, &role, false))?;
        self.body.push_str("</w:p>");
        Ok(())
    }
}
