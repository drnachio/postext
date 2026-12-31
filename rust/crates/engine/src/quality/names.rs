//! Names that lead nowhere: styles the book does not declare, figures it
//! does not have, notes without their text and figures left without a place.
use crate::utf16::Utf16 as _;
use crate::{
    Block, BlockId, BlockKind, CancellationToken, Inline, Result, Snapshot, SourceRange,
    markup::Text,
    style::annotations::{MARK, MARK_STYLE},
    vdt::reference,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// What a name was expected to be.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NameProblem {
    /// A figure or table set by its own line that the book does not have.
    UnknownEmbed,
    /// A reference to nothing.
    UnknownReference,
    /// A `:span` in a character style that is not declared.
    UnknownCharacterStyle,
    /// A `:mark` in a highlight that is not declared.
    UnknownMarkStyle,
    /// A `:chip` in a style that is not declared.
    UnknownChipStyle,
    /// A heading of this level in a style that is not declared.
    UnknownHeadingStyle(u8),
    /// Paragraphs in a style that is not declared.
    UnknownParagraphStyle,
    /// A note call without a note.
    UndefinedNote,
    /// A note that nothing calls.
    UnusedNote,
    /// A figure that asks to stand where the text sets it, and is only cited.
    HereNotEmbedded,
    /// A figure without a caption in a list of figures.
    ListCaptionMissing,
    /// A short caption that is longer than the caption.
    ListCaptionLonger,
    /// A table in a style that the settings do not have.
    UnknownTableStyle,
    /// The rows of a table do not make a whole grid.
    RaggedTable {
        /// The first fault is a row without all its cells, and not a cell
        /// under a merged one.
        missing: bool,
        /// Its row, from zero.
        row: usize,
        /// Its column, from zero.
        column: usize,
        /// Faults in the whole table.
        count: usize,
    },
}

impl NameProblem {
    /// Machine-readable content warning kind, as used by the 1.x builder.
    pub fn code(self) -> &'static str {
        match self {
            Self::UnknownEmbed | Self::UnknownReference => "unknownResourceId",
            Self::UnknownCharacterStyle => "unknownCharacterStyle",
            Self::UnknownMarkStyle => "unknownMarkStyle",
            Self::UnknownChipStyle => "unknownChipStyle",
            Self::UnknownHeadingStyle(_) => "unknownHeadingStyle",
            Self::UnknownParagraphStyle => "unknownParagraphStyle",
            Self::UndefinedNote => "undefinedFootnote",
            Self::UnusedNote => "unusedFootnote",
            Self::HereNotEmbedded => "hereNotEmbedded",
            Self::ListCaptionMissing => "listCaptionMissing",
            Self::ListCaptionLonger => "listCaptionLonger",
            Self::UnknownTableStyle => "unknownTableStyle",
            Self::RaggedTable { .. } => "raggedTableGrid",
        }
    }
}

/// A name to correct in the manuscript.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameNotice {
    /// What is wrong with it.
    pub problem: NameProblem,
    /// The name as written. That of a figure is its id.
    pub name: Arc<str>,
    /// The figure or table in whose words it is.
    pub within: Option<Arc<str>>,
    /// The mark or line that has it. For the words of a figure, the place
    /// that first uses the figure.
    pub source: SourceRange,
    /// Zero-based physical page.
    pub page: Option<usize>,
}

/// The names that a list of the settings declares.
struct Declared<'a> {
    characters: BTreeSet<&'a str>,
    marks: BTreeSet<&'a str>,
    chips: BTreeSet<&'a str>,
    headings: BTreeSet<&'a str>,
    paragraphs: BTreeSet<&'a str>,
    tables: BTreeSet<&'a str>,
}

impl<'a> Declared<'a> {
    fn of(settings: &'a Value) -> Self {
        let ids = |key: &str| settings[key].as_array().into_iter().flatten().filter_map(|s| s["id"].as_str()).collect();
        Self {
            characters: ids("characterStyles"),
            marks: ids("markStyles"),
            chips: ids("chipStyles"),
            headings: ids("headingStyles"),
            paragraphs: ids("paragraphStyles"),
            tables: ids("tableStyles"),
        }
    }

    /// The styles that a text names and nobody declares, with the first
    /// character of each run.
    fn missing(&self, text: &'a Text) -> Vec<(NameProblem, &'a str, usize)> {
        let mut out = vec![];
        let mut open = None;
        let mut marks = BTreeSet::new();
        for span in text.spans.iter() {
            let at = span.range.start;
            let character = span.marks.character.as_deref();
            if character != open {
                open = character;
                if let Some(name) = character.filter(|n| !self.characters.contains(n)) {
                    out.push((NameProblem::UnknownCharacterStyle, name, at));
                }
            }
            if let Some(id) = span.attrs.get(MARK) {
                let name = span.attrs.get(MARK_STYLE).map_or("", |s| s.trim());
                if !name.is_empty() && !self.marks.contains(name) && marks.insert(id.as_str()) {
                    out.push((NameProblem::UnknownMarkStyle, name, at));
                }
            }
            if matches!(&span.role, Inline::Object(kind, _) if &**kind == "chip")
                && let Some(name) = span.attrs.get("style").filter(|n| !self.chips.contains(n.as_str()))
            {
                out.push((NameProblem::UnknownChipStyle, name, at));
            }
        }
        out
    }
}

/// The first place where the cells of a table do not make a grid, and how
/// many there are.
fn grid_fault(rows: &[Value]) -> Option<NameProblem> {
    let rows: Vec<&[Value]> = rows.iter().map(|r| r.as_array().map_or(&[][..], Vec::as_slice)).collect();
    let columns = rows.iter().map(|r| r.len()).max()?;
    let span = |cell: &Value, key: &str| cell[key].as_f64().map_or(1, |n| (n.ceil() as usize).max(1));
    let mut covered = vec![false; rows.len() * columns];
    let mut first = None;
    let mut count = 0;
    let mut tell = |missing, row, column| {
        count += 1;
        first.get_or_insert((missing, row, column));
    };
    for (r, row) in rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate().filter(|(_, cell)| cell["hiddenBy"].is_null()) {
            if covered[r * columns + c] {
                tell(false, r, c);
            }
            for down in r..r.saturating_add(span(cell, "rowSpan")).min(rows.len()) {
                let last = c.saturating_add(span(cell, "colSpan")).min(columns);
                let from = c + usize::from(down == r);
                covered[down * columns..][from.min(last)..last].fill(true);
            }
        }
        if let Some(c) = (row.len()..columns).find(|c| !covered[r * columns + c]) {
            tell(true, r, c);
        }
    }
    first.map(|(missing, row, column)| NameProblem::RaggedTable { missing, row, column, count })
}

struct Review<'a> {
    book: &'a Snapshot,
    declared: Declared<'a>,
    embedded: BTreeSet<&'a str>,
    /// The figures that the text has used, in its order.
    used: BTreeSet<&'a str>,
    /// Those whose first citation in the printed order is read.
    named: BTreeSet<&'a str>,
    /// The tables that each chapter has used.
    tables: BTreeSet<(usize, &'a str)>,
    out: Vec<NameNotice>,
}

impl<'a> Review<'a> {
    fn push(&mut self, problem: NameProblem, name: &str, source: Option<SourceRange>, page: Option<usize>) {
        if let Some(source) = source {
            self.out.push(NameNotice { problem, name: name.into(), within: None, source, page });
        }
    }

    /// From a character of the block to the end of its attributes, or of
    /// the block.
    fn mark(&self, id: BlockId, start: usize) -> Option<SourceRange> {
        let whole = self.book.source(id)?;
        let raw = self.book.document().chapter(id.chapter)?.source.slice(whole.bytes()).ok()?;
        let from = crate::source::byte_of(&raw, start)?;
        let end = raw[from..].find('}').map_or(raw.len(), |n| from + n + 1);
        let end = start + raw[from..end].utf16_len();
        self.book.source_units(id, start..end)
    }

    /// The whole `:mark[…]{…}` around a character of the block.
    fn highlight(&self, id: BlockId, at: usize) -> Option<SourceRange> {
        let whole = self.book.source(id)?;
        let raw = self.book.document().chapter(id.chapter)?.source.slice(whole.bytes()).ok()?;
        let open = raw[..crate::source::byte_of(&raw, at)?].rfind(":mark[")?;
        let mut depth = 0;
        let mut escaped = false;
        let close = raw[open..].char_indices().find_map(|(n, c)| {
            let skip = escaped;
            escaped = c == '\\' && !skip;
            match c {
                '[' if !skip => depth += 1,
                ']' if !skip => {
                    depth -= 1;
                    return (depth == 0).then_some(open + n + 1);
                }
                _ => (),
            }
            None
        })?;
        let end = if raw[close..].starts_with('{') { close + raw[close..].find('}')? + 1 } else { close };
        let units = |s: &str| s.utf16_len();
        let start = units(&raw[..open]);
        self.book.source_units(id, start..start + units(&raw[open..end]))
    }

    /// The first line of a block.
    fn opening(&self, id: BlockId) -> Option<SourceRange> {
        let text = &self.book.document().chapter(id.chapter)?.source;
        text.opening(self.book.source(id)?).ok()
    }

    /// The title through the end of the style that failed to resolve.
    fn titled(&self, id: BlockId, b: &Block) -> Option<SourceRange> {
        let mut source = self.book.source(id)?;
        let text = &self.book.document().chapter(id.chapter)?.source;
        if let Some(style) = crate::composed::attributes(text, source, b).ok()?.get("style") {
            source.end = style.end;
        }
        Some(source)
    }

    fn block(&mut self, id: BlockId, b: &'a Block) {
        let doc = self.book.document();
        match &b.kind {
            BlockKind::Resource(key) => match doc.resource(key) {
                Some(r) => {
                    self.resource(r, self.book.source(id), None);
                    if let Some(figure) = &b.figure {
                        self.label_references(id, r.id(), &figure.labels);
                    }
                }
                None if b.model.is_none() => {
                    self.push(NameProblem::UnknownEmbed, key, self.book.source(id), None);
                }
                None => (),
            },
            BlockKind::Heading(level) => {
                let style = b.attrs.get("style").filter(|s| !s.is_empty());
                if let Some(name) = style.filter(|s| !self.declared.headings.contains(s.as_str())) {
                    let source = self.titled(id, b);
                    self.push(NameProblem::UnknownHeadingStyle(*level), name, source, self.book.page_with(id, 0));
                }
            }
            BlockKind::Begin(kind) if &**kind == "paragraphs" => {
                if let Some(name) = b.attrs.get("style").filter(|s| !self.declared.paragraphs.contains(s.as_str())) {
                    let page = self.book.page_with(id, 0);
                    self.push(NameProblem::UnknownParagraphStyle, name, self.book.source(id), page);
                }
            }
            // The first stanza has the attributes of the poem.
            BlockKind::Paragraph if b.verse && b.model.as_deref().is_some_and(|m| m["stanza"] == 0) => {
                if let Some(name) = b.attrs.get("style").filter(|s| !self.declared.paragraphs.contains(s.as_str())) {
                    let page = self.book.page_with(id, 0);
                    self.push(NameProblem::UnknownParagraphStyle, name, self.opening(id), page);
                }
            }
            _ => (),
        }
        for (problem, name, unit) in self.declared.missing(&b.text) {
            let Some(at) = b.text.original(unit) else { continue };
            // An object starts where its mark does.
            let span = b.text.spans.iter().find(|s| s.range.start == unit);
            let at = span.and_then(|s| s.replacement.as_ref()).map_or(at, |r| r.start);
            let source = match problem {
                NameProblem::UnknownMarkStyle => self.highlight(id, at).or_else(|| self.book.source(id)),
                _ => self.mark(id, at),
            };
            let page = source.and_then(|s| self.book.page_with(id, s.start.utf16));
            self.push(problem, name, source, page);
        }
        for span in b.text.spans.iter() {
            let Inline::Reference(key) = &span.role else { continue };
            let raw = key.trim_start_matches('#');
            let source = span.replacement.clone().or_else(|| b.text.original_range(span.range.clone()));
            let source = source.and_then(|units| self.book.source_units(id, units));
            let page = source.and_then(|s| self.book.page_with(id, s.start.utf16));
            match doc.resource(raw).or_else(|| doc.resource(reference::unprefixed(raw)?)) {
                Some(r) => {
                    // The notes of a chapter can be printed after all its text.
                    let new = match self.book.reference_target(r.id()) {
                        Some(target) => target.block == id && !self.named.contains(r.id()),
                        None => !self.used.contains(r.id()),
                    };
                    if new {
                        self.named.insert(r.id());
                    }
                    self.resource(r, source, page);
                    if new && !self.embedded.contains(r.id()) && r.placement(doc, "position") == "here" {
                        self.push(NameProblem::HereNotEmbedded, r.id(), source, page);
                    }
                }
                None if self.book.reference_target(key).is_none() && self.book.given_name(key).is_none() => {
                    self.push(NameProblem::UnknownReference, raw, source, page);
                }
                None => (),
            }
        }
    }

    /// Label, caption, note and cell references can name the same targets.
    fn missing_reference(&self, key: &str) -> bool {
        let doc = self.book.document();
        let raw = key.trim_start_matches('#');
        self.book.reference_target(key).is_none()
            && self.book.given_name(key).is_none()
            && doc.resource(raw).is_none()
            && reference::unprefixed(raw).and_then(|id| doc.resource(id)).is_none()
    }

    /// The labels belong to this declaration, even if an earlier citation
    /// already caused the resource's metadata to be checked.
    fn label_references(&mut self, id: BlockId, owner: &str, labels: &[crate::markup::FigureLabel]) {
        for label in labels {
            for span in label.text.spans.iter() {
                let Inline::Reference(key) = &span.role else { continue };
                if !self.missing_reference(key) {
                    continue;
                }
                let units = span.replacement.clone().or_else(|| label.text.original_range(span.range.clone()));
                let Some(source) = units.and_then(|at| self.book.source_units(id, at)) else { continue };
                let page = self
                    .book
                    .reference_location(owner)
                    .map(|at| at.page)
                    .or_else(|| self.book.page_with(id, source.start.utf16));
                self.out.push(NameNotice {
                    problem: NameProblem::UnknownReference,
                    name: key.trim_start_matches('#').into(),
                    within: Some(owner.into()),
                    source,
                    page,
                });
            }
        }
    }

    /// The words of a figure or table, where the text first uses it.
    fn resource(&mut self, r: &'a crate::project::Resource, source: Option<SourceRange>, page: Option<usize>) {
        let Some(source) = source else { return };
        let doc = self.book.document();
        let spec = r.metadata();
        let model = &spec["table"]["model"]["rows"];
        let mut table = vec![];
        if let Some(rows) = model.as_array().filter(|_| self.tables.insert((source.chapter, r.id()))) {
            let page = self.book.reference_location(r.id()).map(|at| at.page).or(page);
            let mut push = |problem, name: &str, within| {
                table.push(NameNotice { problem, name: name.into(), within, source, page });
            };
            let style =
                spec["table"]["styleId"].as_str().filter(|s| !s.is_empty() && !self.declared.tables.contains(s));
            if let Some(style) = style {
                push(NameProblem::UnknownTableStyle, style, Some(r.id().into()));
            }
            if let Some(problem) = grid_fault(rows) {
                push(problem, r.id(), None);
            }
        }
        if !self.used.insert(r.id()) {
            self.out.append(&mut table);
            return;
        }
        let cells = spec["table"]["model"]["rows"].as_array().into_iter().flatten().filter_map(Value::as_array);
        let cells = cells.flatten().filter(|c| c["hiddenBy"].is_null());
        let words = [&spec["caption"], &spec["note"]].into_iter().chain(cells.clone().map(|c| &c["content"]));
        let mut seen = BTreeSet::new();
        // The words are printed where the figure stands.
        let page = self.book.reference_location(r.id()).map(|at| at.page).or(page);
        let mut add = |out: &mut Vec<_>, problem, name: &str| {
            if seen.insert((problem, name.to_owned())) {
                let within = Some(r.id().into());
                out.push(NameNotice { problem, name: name.into(), within, source, page });
            }
        };
        for (i, text) in words.enumerate() {
            // The table itself comes between its caption and note and its cells.
            if i == 2 {
                self.out.append(&mut table);
            }
            let Some(text) = text.as_str().filter(|s| s.contains([':', '[', '@'])) else { continue };
            let text = crate::Parser::snippet(text, doc.config());
            let mut found = self.declared.missing(&text);
            for span in text.spans.iter() {
                if let Inline::Reference(key) = &span.role
                    && self.missing_reference(key)
                {
                    found.push((NameProblem::UnknownReference, key.trim_start_matches('#'), span.range.start));
                }
            }
            found.sort_by_key(|(_, _, at)| *at);
            for (problem, name, _) in found {
                add(&mut self.out, problem, name);
            }
        }
        self.out.append(&mut table);
        for id in cells.filter_map(|c| c["image"]["resourceId"].as_str()).filter(|id| doc.resource(id).is_none()) {
            add(&mut self.out, NameProblem::UnknownEmbed, id);
        }
    }

    /// The figures of each list that it cannot name well.
    fn list(&mut self, id: BlockId, b: &'a Block, seen: &mut BTreeSet<(NameProblem, &'a str)>) {
        let types = b.attrs.get("of").into_iter().flat_map(|s| s.split([',', ' '])).map(str::trim);
        let types: BTreeSet<_> = types.filter(|t| !t.is_empty()).collect();
        let source = self.book.source(id);
        let page = self.book.locations(id).first().map(|l| l.page);
        let mut found = vec![];
        for (key, target) in self.book.reference_targets() {
            let reference::ReferenceKind::Resource(kind) = &target.kind else { continue };
            let Some(r) = self.book.document().resource(key).filter(|_| types.contains(&**kind)) else { continue };
            let spec = r.metadata();
            let short = spec["listCaption"].as_str().or(spec["short"]["title"].as_str()).unwrap_or_default().trim();
            let title = target.title.trim();
            let problem = match (title.is_empty(), short.is_empty()) {
                (true, true) => NameProblem::ListCaptionMissing,
                (false, false) if short.chars().count() > title.chars().count() => NameProblem::ListCaptionLonger,
                _ => continue,
            };
            if seen.insert((problem, r.id())) {
                found.push((target.block, problem, r.id()));
            }
        }
        found.sort();
        for (_, problem, name) in found {
            self.push(problem, name, source, page);
        }
    }
}

impl Snapshot {
    /// The page that has a place of a block of the manuscript.
    pub(crate) fn page_with(&self, id: BlockId, at: usize) -> Option<usize> {
        let shown = |f: &crate::vdt::Fragment| {
            let ends = f.lines.last().and_then(|l| self.exchange_line_source(f, l));
            ends.is_none_or(|s| s.end.utf16 >= at)
        };
        let places = self.locations(id);
        let found = places.iter().find(|loc| self.fragment(**loc).is_some_and(shown));
        found.or(places.first()).map(|loc| loc.page).or_else(|| self.beside(id, at))
    }

    /// The page of what leaves no trace. It is that of the frame around it,
    /// or else of the text or the frame that comes next. At the end of a box
    /// it is the page of the text before it.
    fn beside(&self, id: BlockId, start: usize) -> Option<usize> {
        let mut frame: Option<(usize, usize)> = None;
        for (page, f) in self
            .pages()
            .filter_map(|p| Some((p.index, p.composed.as_ref()?)))
            .flat_map(|(n, c)| c.frames.iter().map(move |f| (n, f)))
        {
            let Some(s) = self.frame_source(page, &f.name).filter(|s| s.chapter == id.chapter) else {
                continue;
            };
            if (s.start.utf16..=s.end.utf16).contains(&start) {
                return Some(page);
            }
            if s.start.utf16 > start && frame.is_none_or(|(first, _)| s.start.utf16 < first) {
                frame = Some((s.start.utf16, page));
            }
        }
        let parsed = &self.chapters.get(id.chapter)?.parsed;
        let at = |index| self.locations(BlockId { index, ..id });
        let within = || {
            let (mut open, mut place) = (0, None);
            for index in (0..id.index).rev() {
                place = place.or_else(|| at(index).last());
                match parsed.block(index)?.kind {
                    BlockKind::End(_) => open += 1,
                    BlockKind::Begin(_) if open == 0 => return place,
                    BlockKind::Begin(_) => open -= 1,
                    _ => (),
                }
            }
            None
        };
        let mut open = usize::from(matches!(parsed.block(id.index)?.kind, BlockKind::Begin(_)));
        for (index, b) in parsed.blocks().enumerate().skip(id.index + 1) {
            if let Some(place) = at(index).first() {
                let text = self.source(BlockId { index, ..id }).map(|s| s.start.utf16);
                let sooner = frame.filter(|(first, _)| text.is_some_and(|t| *first < t));
                return Some(sooner.map_or(place.page, |(_, page)| page));
            }
            match b.kind {
                BlockKind::Begin(_) => open += 1,
                BlockKind::End(_) if open > 0 => open -= 1,
                BlockKind::End(_) => {
                    if let Some(place) = within() {
                        return Some(place.page);
                    }
                }
                _ => (),
            }
        }
        frame.map(|(_, page)| page)
    }

    /// A note from its mark, `[^name]:`, to the end of its text.
    fn note_source(&self, id: BlockId) -> Option<SourceRange> {
        let source = self.source(id)?;
        let text = &self.document().chapter(id.chapter)?.source;
        let before = text.slice(0..source.start.utf8).ok()?;
        let mark = before.trim_end().ends_with("]:").then(|| before.rfind("[^")).flatten();
        let start = mark.map_or(source.start, |at| crate::Offset {
            utf8: at,
            utf16: source.start.utf16 - before[at..].utf16_len(),
        });
        Some(SourceRange { start, ..source })
    }

    /// Names of styles, figures and notes that the book does not have, and
    /// figures whose place or caption is missing, in the order of the text.
    pub fn name_notices(&self) -> Vec<NameNotice> {
        self.name_notices_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Snapshot::name_notices].
    pub fn name_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<NameNotice>> {
        let blocks = || {
            self.chapters.iter().enumerate().flat_map(|(chapter, c)| {
                c.parsed.blocks().enumerate().map(move |(index, b)| (BlockId { chapter, index }, b))
            })
        };
        let embedded = blocks().filter_map(|(_, b)| match &b.kind {
            BlockKind::Resource(key) => Some(&**key),
            _ => None,
        });
        let mut review = Review {
            book: self,
            declared: Declared::of(&self.styles().settings),
            embedded: embedded.collect(),
            used: BTreeSet::new(),
            named: BTreeSet::new(),
            tables: BTreeSet::new(),
            out: vec![],
        };
        let mut listed = BTreeSet::new();
        // Notes belong to their chapter.
        let mut calls = BTreeMap::new();
        let mut notes = BTreeMap::new();
        for (id, b) in blocks() {
            cancel.check()?;
            review.block(id, b);
            if matches!(&b.kind, BlockKind::Directive(name) if &**name == "toc") && b.attrs.contains_key("of") {
                review.list(id, b, &mut listed);
            }
            if let Some(name) = &b.footnote {
                notes.entry((id.chapter, name.clone())).or_insert(id);
            }
            for span in b.text.spans.iter() {
                if let Inline::Footnote(name) = &span.role {
                    let at = span.replacement.clone().or_else(|| b.text.original_range(span.range.clone()));
                    calls.entry((id.chapter, name.clone())).or_insert((id, at));
                }
            }
        }
        for (key, (id, at)) in &calls {
            if !notes.contains_key(key) {
                let source = at.clone().and_then(|at| self.source_units(*id, at));
                let page = source.and_then(|s| self.page_with(*id, s.start.utf16));
                review.push(NameProblem::UndefinedNote, &key.1, source, page);
            }
        }
        for (key, id) in &notes {
            if !calls.contains_key(key) {
                review.push(NameProblem::UnusedNote, &key.1, self.note_source(*id), self.page_with(*id, 0));
            }
        }
        review.out.sort_by_key(|n| (n.source.chapter, n.source.start.utf16));
        Ok(review.out)
    }
}
