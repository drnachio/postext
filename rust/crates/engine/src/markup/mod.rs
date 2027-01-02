//! Native structured reading of Postext Markdown.
mod boundary;
mod callouts;
use crate::utf16::Utf16 as _;
pub(crate) use callouts::reads as reads_callouts;
#[cfg(feature = "csl")]
mod cited;
mod code;
mod comic;
mod conditions;
mod container;
#[cfg(feature = "publication")]
pub(crate) use conditions::Outline;
pub(crate) use conditions::Scope as EditionScope;
pub(crate) use conditions::Scope;
pub(crate) use rewrite::{faults, review, versions};
mod customs;
mod decode;
pub(crate) mod edges;
mod editing;
mod extended;
pub(crate) use extended::properties as line_attributes;
mod figure;
pub(crate) mod front;
mod gfm;
pub(crate) mod given;
pub(crate) use gfm::{definitions as link_definitions, key as link_label};
mod inline;
mod label;
pub(crate) mod mathml;
mod model;
pub(crate) mod part;
mod quotes;
mod rewrite;
mod runs;
pub(crate) use rewrite::glossary::{self, BookGlossary};
pub(crate) use rewrite::unmarked::unmarked;
pub(crate) mod section_break;
pub(crate) mod space;
mod strip;
pub(crate) use runs::Runs;
pub(crate) use strip::Strip;
mod text;
pub(crate) use text::Fragment;
mod verse;

use crate::sequence::Sequence;
use crate::{Diagnostic, Document, Error, Offset, Result, Source, SourceRange};
pub use boundary::AuthoredBoundary;
pub use figure::{Figure, FigureWord, FigureWords};
pub use front::FrontMatter;
pub use label::{FigureLabel, LabelPath, LabelSite};
pub use model::{
    Annotation, Attributes, Block, BlockId, BlockKind, Inline, Isolate, ListKind, Marks, ParsedChapter, Span, Text,
};
use postext_parse::{ChapterArena, ChapterParser, arena::*};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Read the inline marks of a design template, preserving whitespace.
/// Where the text of a chapter begins, after its front matter.
pub(crate) fn body_start(chapter: usize, text: &str) -> Offset {
    front::read(chapter, text, &mut Vec::new()).body
}
pub(crate) fn design_text(value: &str) -> Text {
    inline::design(value)
}

pub(crate) fn inline_affix(value: &str) -> Text {
    let mut out = text::Builder::new(value.len());
    inline::append(
        &mut out,
        &mut vec![],
        value,
        0,
        &Options { calls: false, cites: false, ..Options::new(&Value::Null) },
    );
    out.finish()
}

pub(super) type At = (Offset, Block);
type Links = BTreeMap<String, String>;

struct Options<'a> {
    flags: u32,
    space_breaks: bool,
    balloon: bool,
    fragment: bool,
    /// Read `:icon[…]{…}`, which the running text leaves as written.
    icons: bool,
    /// A `$` opens a formula only before a letter or sign, and closes it only
    /// after one and with no digit next, so that prices stay text.
    prices: bool,
    /// Read `[^id]` as the call of a note. A caption, a cell, a label and the
    /// words of a design keep it as written.
    calls: bool,
    /// Read `[@key]` and `@key` as citations.
    cites: bool,
    /// Whether the text being read is an exercise's own, where `[[…]]` is a gap.
    exercise: std::cell::Cell<bool>,
    config: &'a Value,
    links: Links,
    /// Where the block being read opens a formula and does not close it.
    dollar: std::cell::Cell<Option<usize>>,
    /// The same for the chapter, up to the end of each block.
    unclosed: std::cell::RefCell<Vec<(usize, usize)>>,
}

impl<'a> Options<'a> {
    fn new(config: &'a Value) -> Self {
        let mut flags = 0;
        if config["codeStyle"]["blocks"] != false {
            flags |= OPT_FENCES;
        }
        if config["codeStyle"]["indentedCode"] == true {
            flags |= OPT_INDENTED_CODE;
        }
        if config["scoreStyle"]["enabled"] != false {
            flags |= OPT_SCORES;
        }
        if config["diagrams"]["enabled"] != false {
            flags |= OPT_DIAGRAMS;
        }
        if config["markdown"]["compat"] != "none" {
            flags |= OPT_GFM;
        }
        if config["bodyText"]["plusUnderline"] == true {
            flags |= OPT_PLUS_UNDERLINE;
        }
        let space_breaks = flags & OPT_GFM != 0 && config["markdown"]["trailingSpaceBreaks"] != false;
        Self {
            flags,
            space_breaks,
            balloon: false,
            fragment: false,
            icons: false,
            prices: false,
            calls: true,
            cites: true,
            config,
            links: Links::new(),
            exercise: Default::default(),
            dollar: Default::default(),
            unclosed: Default::default(),
        }
    }

    /// The words of a resource, which are not part of the running text.
    fn snippet(config: &'a Value) -> Self {
        Self { icons: true, prices: true, calls: false, ..Self::new(config) }
    }

    fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
}

/// Reusable scanner state. No handle or borrowed buffer escapes a parse.
#[derive(Default)]
pub struct Parser {
    scanner: ChapterParser,
    arena: ChapterArena,
    units: Vec<u32>,
    /// Uses of a glossary that a footnote defines.
    pub(crate) footnoted: rewrite::glossary::Footnoted,
}

impl Parser {
    /// Start a reusable native reader.
    pub fn new() -> Self {
        Self::default()
    }

    /// A reader that gives the same as this one, for a thread.
    pub(crate) fn beside(&self) -> Self {
        Self { footnoted: self.footnoted.clone(), ..Self::default() }
    }

    /// Parse a caption, short title or table cell with the chapter's inline rules.
    /// Source positions are relative to the beginning of the snippet.
    pub fn snippet(raw: &str, config: &Value) -> Text {
        let mut item = Block::new(BlockKind::Paragraph, Offset::default());
        inline::read_snippet(&mut item, raw, &Options::snippet(config));
        item.text.mark_escapes(raw);
        item.text
    }

    /// The words of a snippet where a citation is text as it is written, with
    /// its emphasis: a cell or the title of a box.
    #[cfg(feature = "publication")]
    pub(crate) fn uncited(raw: &str, config: &Value) -> Text {
        let mut item = Block::new(BlockKind::Paragraph, Offset::default());
        inline::read_snippet(&mut item, raw, &Options { cites: false, ..Options::snippet(config) });
        item.text.mark_escapes(raw);
        item.text
    }

    /// A term of the index. A formula, a reference or a label in it is
    /// printed as it is written.
    pub(crate) fn term(raw: &str, config: &Value) -> Text {
        let mut out = text::Builder::new(raw.len());
        inline::append_term(&mut out, raw, &Options::snippet(config));
        out.finish()
    }

    /// The words of a chip with their emphasis. A formula, a reference or a
    /// citation in them is text as it is written, as 1.x prints it.
    #[cfg(feature = "publication")]
    pub(crate) fn chip(raw: &str, config: &Value) -> Text {
        // No formula is read, so a dollar needs no backslash.
        let raw = raw.replace("\\$", "$");
        Self::term(&raw.split_whitespace().collect::<Vec<_>>().join(" "), config)
    }

    pub(crate) fn balloon(raw: &str) -> (Text, Box<[Isolate]>) {
        let mut item = Block::new(BlockKind::Paragraph, Offset::ZERO);
        let mut options = Options::new(&Value::Null);
        options.space_breaks = false;
        options.balloon = true;
        options.calls = false;
        let mut isolates = Vec::new();
        inline::read_lines(&mut item, raw, 0, &options, true, Some(&mut isolates));
        item.text.mark_escapes(raw);
        isolates.retain(|d| !d.range.is_empty());
        (item.text, isolates.into_boxed_slice())
    }

    /// Parse a table cell. Each authored newline is an unconditional
    /// line break. Preserve whitespace and UTF-16 offsets, including
    /// indentation on list items and the second unit of CRLF. A citation
    /// is text as it is written.
    pub fn cell(raw: &str, config: &Value) -> Text {
        Self::cell_contents(raw, config, false)
    }

    /// The exercise grammar applies only to authored cells of its question.
    pub(crate) fn cell_contents(raw: &str, config: &Value, exercise: bool) -> Text {
        let options = Options { cites: false, ..Options::snippet(config) };
        options.exercise.set(exercise);
        let mut builder = text::Builder::new(raw.len());
        let mut start = 0;
        let mut annotations = Vec::new();
        for row in raw.split_inclusive('\n') {
            let line = row.strip_suffix('\n').unwrap_or(row);
            let line = line.strip_suffix('\r').unwrap_or(line);
            // The level of an item shows in the white space before it.
            let indent = crate::paragraph::cell::indent(line).unwrap_or(0);
            builder.plain(&line[..indent], start);
            let at = start + line[..indent].utf16_len();
            inline::append(&mut builder, &mut annotations, &line[indent..], at, &options);
            start += line.utf16_len();
            if row.len() > line.len() {
                builder.plain("\n", start);
                start += row.len() - line.len();
            }
        }
        let mut text = builder.finish();
        text.mark_escapes(raw);
        text
    }

    /// Parse one selected chapter, in the project's rule context.
    pub fn chapter(&mut self, book: &Document, index: usize) -> Result<ParsedChapter> {
        let chapter = book.chapter(index).ok_or(Error::InvalidPosition)?;
        self.read_with_book(index, &chapter.source, Options::new(book.config()), Some(book))
    }

    /// Parse raw source with explicit editorial settings.
    pub fn read(&mut self, chapter: usize, source: &Source, config: &Value) -> Result<ParsedChapter> {
        self.read_with_book(chapter, source, Options::new(config), None)
    }
    /// An isolated paragraph uses its document's view but takes no
    /// metadata or references from the beginning of the chapter.
    pub(crate) fn isolated(&mut self, chapter: usize, source: &Source, doc: &Document) -> Result<ParsedChapter> {
        let mut options = Options::new(doc.config());
        if doc.editing() {
            options.flags |= OPT_EDITING;
        }
        self.read_with_book(chapter, source, options, None)
    }
    /// Read a standalone Markdown fragment, including any leading
    /// thematic breaks. Like the unconfigured host parser, this keeps
    /// front matter in the block stream and disables GFM extensions.
    /// Use [`Self::read`] for a configured chapter.
    pub fn fragment(&mut self, chapter: usize, source: &Source) -> Result<ParsedChapter> {
        let mut options = Options::new(&Value::Null);
        options.flags &= !OPT_GFM;
        options.space_breaks = false;
        options.fragment = true;
        self.read_with_book(chapter, source, options, None)
    }

    // Flowing manuscripts keep the authored pipe syntax as paragraphs.
    // Retain normal inline parsing and both source coordinates, without
    // turning the same text back into a synthetic project resource.
    #[cfg(feature = "publication")]
    pub(crate) fn prose(&mut self, chapter: usize, source: &Source, config: &Value) -> Result<ParsedChapter> {
        let mut options = Options::new(config);
        options.flags &= !OPT_GFM;
        options.space_breaks = false;
        self.read_with_book(chapter, source, options, None)
    }

    /// Find the blocks. A chapter with a construct that the scanner does not
    /// know has every line offered to the reader of the extended grammar.
    fn scan(&mut self, input: &str, options: &mut Options<'_>, extra: &mut extended::Extra) -> bool {
        if !input.contains("::bank") && self.scanner.parse(input, options.flags, &mut self.arena) {
            return true;
        }
        if options.has(OPT_GFM) {
            extra.links = gfm::defined(input);
            options.links = std::mem::take(&mut extra.links.links);
        }
        let scanned = edges::scanned(input, options.flags);
        let (flags, options) = (options.flags, &*options);
        self.scanner
            .parse_extended(&scanned, flags, &mut self.arena, |lines, i| extra.consume(input, lines, i, options))
    }

    fn read_with_book(
        &mut self,
        chapter: usize,
        source: &Source,
        mut options: Options<'_>,
        book: Option<&Document>,
    ) -> Result<ParsedChapter> {
        let config = options.config;
        let editing = book.is_some_and(Document::editing) || options.has(OPT_EDITING);
        if source.len().utf8 > u32::MAX as usize / 2 {
            return Err(Error::Limit("chapter size"));
        }
        let text = source.text();
        let mut issues = Vec::new();
        let mut front = front::read(chapter, if options.fragment { "" } else { &text }, &mut issues);
        if let Some(fields) = book.and_then(|b| b.chapter_metadata(chapter)).and_then(Value::as_object) {
            for (key, value) in fields {
                front.metadata[key] = value.clone();
                front.fields.remove(key);
            }
        }
        let body = &text[front.body.utf8..];
        let formulas = !options.fragment && mathml::asked(config);
        let projected = rewrite::read(body, config, book.map(|d| (d, chapter)), &self.footnoted, formulas);
        if formulas && mathml::found(body) {
            for problem in rewrite::mathml::problems(body) {
                issues.push(problem.diagnostic(chapter, source, front.body.utf8)?);
            }
        }
        for (range, id) in &projected.undefined {
            let at = |n| source.at_utf16(front.body.utf16 + n);
            let place = SourceRange { chapter, start: at(range.start)?, end: at(range.end)? };
            let text = format!("no glossary defines the term {id}");
            issues.push(Diagnostic::warning("glossaryUndefinedTerm", text).at(place).with("id", id.as_str()));
        }
        let input = projected.text.as_ref();
        let mut extra = extended::Extra::default();
        if !self.scan(input, &mut options, &mut extra) {
            return Err(Error::Unsupported(format!("unresolved Markdown construct in chapter {chapter}")));
        }
        for line in edges::sections(body) {
            let place = |byte: usize| source.at_byte(front.body.utf8 + byte);
            let place = SourceRange { chapter, start: place(line.start)?, end: place(line.end)? };
            let issue = extended::Issue::new("partStyleMidChapter", 0, 0);
            issues.push(Diagnostic::warning(issue.code, issue.message()).at(place));
        }
        let cursor = Cursor::new(input, &mut self.units);
        let mut comics = Vec::new();
        let mut blocks = rows(&cursor, &mut options, &self.arena, &mut extra, |first, blocks| {
            let mut i = first;
            while i < blocks.len() {
                let (at, b) = &blocks[i];
                if let BlockKind::Directive(name) = &b.kind
                    && matches!(name.as_ref(), "page" | "strip")
                    && let Some((script, texts)) = projected.comic(source, front.body, *at, b.length)?
                {
                    comics.push((i, script));
                    // The Markdown of its text panels follows the comic.
                    let mut inner = vec![];
                    for range in texts {
                        inner.append(&mut comic::panel(&cursor, range, config)?);
                    }
                    let count = inner.len();
                    blocks.splice(i + 1..i + 1, inner);
                    i += count;
                }
                i += 1;
            }
            Ok(())
        })?;
        for issue in self.arena.issues_u32.as_chunks::<ISSUE_STRIDE>().0 {
            let code = match issue[0] {
                ISSUE_STRAY_FENCE => "strayFence",
                ISSUE_UNCLOSED_CONTAINER => "unclosedContainer",
                _ => "unclosedMathBlock",
            };
            let mut found = extended::Issue::new(code, issue[1] as usize, issue[2] as usize);
            if code == "strayFence" {
                found.name = decode::DIRECTIVES.get(issue[3] as usize).map(|name| Arc::from(*name));
            }
            extra.issues.push(found);
        }
        for (start, end) in options.unclosed.take() {
            extra.issues.push(extended::Issue::new("unclosedMath", start, end));
        }
        extra.finish(&cursor, &mut blocks);
        quotes::resolve(&mut blocks, config);
        customs::apply(&mut blocks, config, book.map_or("en-us", Document::default_text_language));
        for issue in extra.issues {
            let start = source.at_utf16(front.body.utf16 + projected.original(issue.start))?;
            let end = source.at_utf16(front.body.utf16 + projected.original(issue.end))?;
            issues.push(Diagnostic::warning(issue.code, issue.message()).at(SourceRange { chapter, start, end }));
        }
        if projected.changed() {
            projected.restore(source, front.body, &mut blocks)?;
        } else {
            for (at, _) in &mut blocks {
                *at = front.body + *at;
            }
        }
        if editing {
            editing::restore(
                &text,
                front.body,
                &mut blocks,
                &mut comics,
                config["bodyText"]["hardLineBreaks"] != false,
            );
        }
        let figures =
            if input.contains(":::figure") { figure::bind(&mut blocks, chapter, source, &mut issues)? } else { None };
        let labels = label::index(&blocks);
        let leading = blocks.first().map_or(source.len(), |entry| entry.0);
        let mut iter = blocks.into_iter().peekable();
        let mut parts = Vec::with_capacity(iter.len());
        let mut boundaries = boundary::Collector::default();
        while let Some((at, mut b)) = iter.next() {
            let end = iter.peek().map_or(source.len(), |entry| entry.0);
            if end.utf8 < at.utf8 || end.utf16 < at.utf16 {
                return Err(Error::InvalidPosition);
            }
            if !b.text.jumps.is_empty() {
                let raw = text.get(at.utf8..at.utf8 + b.length.utf8).ok_or(Error::InvalidPosition)?;
                b.text.mark_escapes(raw);
            }
            boundaries.push(chapter, parts.len(), &b);
            parts.push((Arc::new(b), delta(at, end)));
        }
        Ok(ParsedChapter {
            number: chapter,
            glossary_uses: rewrite::glossary::has_uses(body),
            figures,
            labels,
            comics: (!comics.is_empty()).then(|| comics.into()),
            front,
            diagnostics: issues.into(),
            leading,
            blocks: Sequence::from_items(parts),
            boundaries: boundaries.finish(),
        })
    }
}

/// Read the blocks that the scanner found. `extension` gets the first of the
/// blocks that a directive or a construct of the extended grammar gave.
fn rows(
    cursor: &Cursor<'_>,
    options: &mut Options<'_>,
    arena: &ChapterArena,
    extra: &mut extended::Extra,
    mut extension: impl FnMut(usize, &mut Vec<At>) -> Result<()>,
) -> Result<Vec<At>> {
    let mut blocks = Vec::with_capacity(arena.block_count() as usize);
    // Whether each open exercise, solution and hint is an exercise.
    let mut asked = vec![];
    for row in arena.blocks_u32.as_chunks::<BLOCK_STRIDE>().0 {
        let first = blocks.len();
        if row[0] == BLK_EXTENSION {
            if let Some(items) = extra.items.remove(&row[11]) {
                for (_, b) in &items {
                    match &b.kind {
                        BlockKind::Begin(name) if matches!(&**name, "exercise" | "solution" | "hint") => {
                            asked.push(&**name == "exercise")
                        }
                        BlockKind::End(name) if matches!(&**name, "exercise" | "solution" | "hint") => {
                            asked.pop();
                        }
                        _ => continue,
                    }
                    options.exercise.set(asked.last() == Some(&true));
                }
                blocks.extend(items);
            }
        } else {
            let entry = decode::block(cursor, options, arena, row)?;
            if row[1] & BFLAG_GFM_BREAK != 0 {
                section_break::push(entry, options.config, &mut blocks);
            } else {
                blocks.push(entry);
            }
        }
        if matches!(row[0], BLK_EXTENSION | BLK_DIRECTIVE) {
            extension(first, &mut blocks)?;
        }
    }
    Ok(blocks)
}

fn delta(a: Offset, b: Offset) -> Offset {
    Offset { utf8: b.utf8 - a.utf8, utf16: b.utf16 - a.utf16 }
}

impl Document {
    /// Borrow the chapter's Markdown and parse its structure without a host.
    pub fn parse(&self, chapter: usize) -> Result<ParsedChapter> {
        Parser::new().chapter(self, chapter)
    }
}

/// Decoder for the arena's UTF-16 indices. ASCII needs no offset table.
struct Cursor<'a> {
    text: &'a str,
    bytes: &'a [u32],
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str, bytes: &'a mut Vec<u32>) -> Self {
        bytes.clear();
        if !text.is_ascii() {
            for (i, c) in text.char_indices() {
                bytes.push(i as u32);
                if c.len_utf16() == 2 {
                    bytes.push(u32::MAX);
                }
            }
            bytes.push(text.len() as u32);
        }
        Self { text, bytes }
    }
    fn at(&self, unit: u32) -> Result<Offset> {
        let utf16 = unit as usize;
        let utf8 =
            if self.bytes.is_empty() { utf16 } else { *self.bytes.get(utf16).ok_or(Error::InvalidPosition)? as usize };
        if utf8 > self.text.len() {
            return Err(Error::InvalidPosition);
        }
        Ok(Offset { utf8, utf16 })
    }
    fn slice(&self, a: u32, b: u32) -> Result<&str> {
        self.text.get(self.at(a)?.utf8..self.at(b)?.utf8).ok_or(Error::InvalidPosition)
    }
}
