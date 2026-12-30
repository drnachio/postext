//! Names and marks of the manuscript that the parser accepts and that do
//! not do what they ask for.
use crate::{
    Block, BlockId, BlockKind, Offset, ParsedChapter, Position, Snapshot, SourceRange,
    layout::book_index,
    markup::{attribute_tokens, glossary, reads_callouts},
    math::numbering::labels,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::Arc,
};
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

/// What is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MarkProblem {
    /// The name of an attribute has letters that the format does not read.
    InvalidAttribute(Arc<str>),
    /// Two places of a chapter have the same name. The first one keeps it.
    DuplicateAnchor(Arc<str>),
    /// An index mark without words.
    EmptyIndexMark,
    /// An image on a line of its own whose file is not in the book.
    UnresolvedImage {
        /// The address as written.
        file: Arc<str>,
        /// The name that the picture would have.
        resource: Arc<str>,
    },
    /// A citation of a work that the references do not have.
    UnknownCitation(Arc<str>),
    /// References that cannot be read, and why.
    UnreadableReferences(Arc<str>),
    /// Entries of the glossary that cannot be read, and why.
    UnreadableGlossary(Arc<str>),
    /// An entry in a list of the glossary without a name.
    UnnamedEntry,
    /// The glossary already has another entry with this name.
    DuplicateEntry(Arc<str>),
    /// The words of an entry of the glossary, written as any other word.
    UnmarkedUse {
        /// The entry.
        id: Arc<str>,
        /// The words of the text.
        text: Arc<str>,
    },
    /// Markup typed in fullwidth characters, which is set as text.
    FullwidthMarkup {
        /// The characters of the text.
        typed: Arc<str>,
        /// What the parser reads.
        ascii: Arc<str>,
    },
    /// A chapter style that the settings do not have.
    UnknownChapterStyle {
        /// Its name.
        style: Arc<str>,
        /// Whether a part asks for it, and not the front matter.
        part: bool,
    },
    /// A chapter style asked for after the start of its chapter, where it
    /// changes nothing.
    StyleMidChapter {
        /// Its name.
        style: Arc<str>,
        /// Whether a `::section` line asks for it, and not a part.
        section: bool,
    },
    /// The page of a comic names a template. A composed page has four colons.
    ShortPageFence,
    /// Front matter that cannot be read, and why. The chapter has none.
    UnreadableFrontMatter(Arc<str>),
    /// A value of the metadata of an article that is not what it should be.
    ArticleValue {
        /// What is wrong, in one word: `orcid`, `doi`, `date`…
        code: &'static str,
        /// Its key in the front matter: `article.authors.0.orcid`.
        path: Arc<str>,
        /// The value.
        value: Option<Arc<str>>,
        /// What is wrong.
        message: Arc<str>,
    },
}

impl MarkProblem {
    /// The name of the finding in the 1.x report.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidAttribute(_) => "attributeKeyInvalid",
            Self::DuplicateAnchor(_) => "duplicateAnchor",
            Self::EmptyIndexMark => "indexMarkInvalid",
            Self::UnresolvedImage { .. } => "gfmImageUnresolved",
            Self::UnknownCitation(_) => "unknownCitationKey",
            Self::UnreadableReferences(_) => "referencesUnreadable",
            Self::UnreadableGlossary(_) | Self::UnnamedEntry | Self::DuplicateEntry(_) => "glossary",
            Self::UnmarkedUse { .. } => "glossaryUnmarkedUse",
            Self::FullwidthMarkup { .. } => "fullwidthMarkup",
            Self::UnknownChapterStyle { .. } => "chapterStyleUnknown",
            Self::StyleMidChapter { .. } => "partStyleMidChapter",
            Self::ShortPageFence => "pageFenceLength",
            Self::UnreadableFrontMatter(_) => "invalidFrontmatter",
            Self::ArticleValue { .. } => "articleMetadata",
        }
    }
}

/// One mark of the manuscript to correct.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkNotice {
    /// What is wrong.
    pub problem: MarkProblem,
    /// The mark as written.
    pub source: SourceRange,
    /// Zero-based physical page.
    pub page: Option<usize>,
}

fn letter(c: char) -> bool {
    c.general_category_group() == GeneralCategoryGroup::Letter
}

/// The names of attributes with characters outside ASCII, as byte ranges.
fn invalid_keys(blob: &str) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut at = 0;
    while let Some(c) = blob[at..].chars().next() {
        let close = match c {
            '"' | '\'' => Some(c),
            '“' => Some('”'),
            '「' => Some('」'),
            _ => None,
        };
        if let Some(close) = close {
            let inside = at + c.len_utf8();
            at = blob[inside..].find(close).map_or(blob.len(), |n| inside + n + close.len_utf8());
            continue;
        }
        if c != '_' && !letter(c) {
            at += c.len_utf8();
            continue;
        }
        let part = |c: char| matches!(c, '_' | '-') || letter(c) || c.is_numeric();
        let end = blob[at..].find(|c| !part(c)).map_or(blob.len(), |n| at + n);
        if !blob[at..end].is_ascii() && blob[end..].trim_start().starts_with(['=', '＝']) {
            out.push(at..end);
        }
        at = end;
    }
    out
}

/// The attributes written on a line: those of a fence, of a heading and of
/// the marks inside the text, as byte ranges.
fn attribute_blobs(line: &str) -> Vec<Range<usize>> {
    let mut out = vec![];
    let within = |part: &str| line.len() - part.len();
    let text = line.trim_start();
    let fence =
        text.strip_prefix(":::").map(str::trim_start).filter(|s| s.starts_with(|c: char| c.is_ascii_lowercase()));
    if fence.is_some() {
        let name = |c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        let rest = fence.map_or("", |s| s.trim_start_matches(|c| !name(c))).trim_start();
        if let Some(blob) = rest.strip_prefix('{')
            && let Some(end) = blob.find('}')
        {
            out.push(within(blob)..within(blob) + end);
        }
    }
    let title = text.trim_start_matches('#');
    if (1..=6).contains(&(text.len() - title.len()))
        && title.starts_with(char::is_whitespace)
        && let Some(open) = line.rfind('{')
        && let Some(end) = line[open + 1..].find('}')
        && line[open + 1 + end + 1..].trim().is_empty()
    {
        out.push(open + 1..open + 1 + end);
    }
    let mut at = 0;
    while let Some(n) = line[at..].find(':') {
        at += n;
        let rest = &line[at + 1..];
        at += 1;
        let Some((name, label)) = [("ref", false), ("swatch", false), ("index", true), ("chip", true)]
            .into_iter()
            .find(|(name, _)| rest.strip_prefix(name).is_some_and(|r| r.starts_with(['{', '['])))
        else {
            continue;
        };
        let mut tail = &rest[name.len()..];
        if let Some(words) = tail.strip_prefix('[').filter(|_| label) {
            let mut escaped = false;
            let close = words.find(|c| {
                let found = c == ']' && !escaped;
                escaped = c == '\\' && !escaped;
                found
            });
            let Some(close) = close else { continue };
            tail = &words[close + 1..];
        } else if name == "chip" {
            continue;
        }
        if let Some(blob) = tail.strip_prefix('{')
            && let Some(end) = blob.find('}')
        {
            let start = within(blob);
            out.push(start..start + end);
            at = start + end + 1;
        }
    }
    out
}

/// A name and its place in units of the chapter.
type Anchor = (String, Range<usize>);

/// The names that a chapter gives to its blocks, in the order in which the
/// first of two equal names is known.
fn anchors(chapter: &ParsedChapter, source: impl Fn(Range<usize>) -> String, callouts: &Value) -> Vec<Anchor> {
    let blocks: Vec<&Block> = chapter.blocks().collect();
    let hosts = |b: &Block| {
        matches!(b.kind, BlockKind::Heading(_) | BlockKind::Paragraph | BlockKind::Quote | BlockKind::ListItem(..))
    };
    // The name of a box belongs to the first text after its fence.
    let mut opened = BTreeMap::<usize, Vec<Anchor>>::new();
    for (index, b) in blocks.iter().enumerate() {
        let BlockKind::Begin(name) = &b.kind else { continue };
        let Some(id) = b.attrs.get("id").map(|s| s.trim()).filter(|s| !s.is_empty()) else { continue };
        let mut depth = 0;
        let host = blocks[index..].iter().take_while(|b| {
            match b.kind {
                BlockKind::Begin(_) => depth += 1,
                BlockKind::End(_) => depth -= 1,
                _ => (),
            }
            depth > 0 || &**name != "page"
        });
        let host = host.enumerate().find(|(_, b)| hosts(b)).map(|(n, _)| index + n);
        if let (Some(host), Some(range)) = (host, chapter.range(index)) {
            opened.entry(host).or_default().insert(0, (id.into(), range.start.utf16..range.end.utf16));
        }
    }
    let mut out = vec![];
    let mut items = BTreeMap::<usize, Anchor>::new();
    for (index, b) in blocks.iter().enumerate() {
        let Some(range) = chapter.range(index) else { continue };
        let start = range.start.utf16;
        let mut marks = opened.remove(&index).unwrap_or_default();
        for a in b.annotations.iter().filter(|a| a.name.as_ref() == "anchor") {
            let id = a.attrs.get("id").map_or(a.label.as_ref(), String::as_str).trim();
            let place = |n: i64| (start as i64 + n).max(0) as usize;
            if !id.is_empty() {
                marks.push((id.into(), place(a.range.start)..place(a.range.end)));
            }
        }
        match &b.kind {
            BlockKind::Math(tex) => {
                let raw = source(range.bytes());
                let mut written = vec![];
                for (part, id) in labels(&raw).filter(|(_, id)| !id.is_empty()) {
                    let at = start + Offset::len_of(&raw[..part.start]).utf16;
                    marks.push((id.into(), at..at + Offset::len_of(&raw[part]).utf16));
                    written.push(id);
                }
                // The name of a formula in MathML is not in TeX there. The
                // whole block has it.
                for (_, id) in labels(tex).filter(|(_, id)| !id.is_empty()) {
                    if !written.contains(&id) {
                        marks.push((id.into(), start..range.end.utf16));
                        written.push(id);
                    }
                }
            }
            BlockKind::Code(_) if reads_callouts(b, callouts) => {
                if let Some(id) = b.attrs.get("id").filter(|s| !s.is_empty()) {
                    let line = |n: usize| {
                        let before = b.text.value.split_inclusive('\n').take(n);
                        let unit = before.map(|l| Offset::len_of(l).utf16).sum();
                        start + b.text.original(unit).unwrap_or_default()
                    };
                    marks.push((id.clone(), line(0)..line(0)));
                    let mut numbers = BTreeSet::new();
                    let rows = b.model.as_deref().and_then(|m| m["callouts"].as_array()).into_iter().flatten();
                    for row in rows {
                        let at = line(row["line"].as_u64().unwrap_or_default() as usize);
                        for n in row["numbers"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
                            if numbers.insert(n) {
                                marks.push((format!("{id}-{n}"), at..at));
                            }
                        }
                    }
                    let mut read = BTreeSet::new();
                    let after = blocks.iter().enumerate().skip(index + 1).filter(|_| !numbers.is_empty());
                    for (i, item) in after {
                        match item.kind {
                            BlockKind::ListItem(_, depth, _) if depth > 1 && !read.is_empty() => (),
                            BlockKind::ListItem(crate::markup::ListKind::Ordered, 1, number) => {
                                let n = number.map_or(read.len() as u64 + 1, u64::from);
                                read.insert(n);
                                let text = item.text.original(0).unwrap_or_default();
                                let at = chapter.range(i).map_or(0, |r| r.start.utf16) + text;
                                items.insert(i, (format!("{id}-{n}-item"), at..at));
                            }
                            _ => break,
                        }
                    }
                }
            }
            _ => (),
        }
        marks.extend(items.remove(&index));
        let (before, after): (Vec<_>, Vec<_>) = marks.into_iter().partition(|m| m.1.end <= start && m.1.start < start);
        out.extend(before);
        if matches!(b.kind, BlockKind::Heading(_))
            && let Some(id) = b.attrs.get("id").filter(|s| !s.is_empty())
        {
            // Only a value in quotes has a place of its own.
            let raw = source(range.start.utf8..usize::MAX);
            let raw = raw.lines().next().unwrap_or_default();
            let quoted = raw.rfind('{').and_then(|open| {
                let blob = &raw[open + 1..raw.rfind('}').filter(|end| *end > open)?];
                let tokens = attribute_tokens(blob);
                let named = |t: &&postext_parse::attrs::AttrToken| &blob[t.key_start..t.key_end] == "id";
                let token = tokens.iter().rfind(named).filter(|t| t.quoted)?;
                Some(Offset::len_of(&raw[..open + 1]).utf16 + token.val_end_u16 as usize)
            });
            let end = quoted.or_else(|| b.text.original(b.text.units())).unwrap_or_default();
            out.push((id.clone(), start..start + end));
        }
        out.extend(after);
    }
    out
}

impl Snapshot {
    /// The page of a place in a chapter, or that of the text after it.
    pub(super) fn page_of(&self, chapter: usize, at: Offset) -> Option<usize> {
        let id = self.block_at(Position { chapter, byte: at.utf8 }).or_else(|| {
            let parsed = self.chapter(chapter)?;
            let after = |i: &usize| parsed.range(*i).is_some_and(|r| r.start.utf8 >= at.utf8);
            Some(BlockId { chapter, index: (0..parsed.len()).find(after)? })
        })?;
        self.page_around(id, at)
    }

    /// Names, marks, citations and images of the text that lead nowhere, in
    /// the order of the text.
    pub fn mark_notices(&self) -> Vec<MarkNotice> {
        let mut out = vec![];
        let settings = &self.styles().settings;
        let mut entries = BTreeMap::new();
        let unmarked = self.document().config()["glossary"]["checks"]["unmarkedUse"] == true;
        for number in 0..self.chapters.len() {
            let Some((parsed, own)) = self.chapter(number).zip(self.document().chapter(number)) else { continue };
            let mut found = vec![];
            let text = own.source.text();
            #[cfg(feature = "publication")]
            article_values(parsed, &text, &mut found);
            invalid_attributes(parsed, &text, &mut found);
            super::typed::review(self, number, parsed, &text, &mut found);
            let slice = |bytes: Range<usize>| text[bytes.start..bytes.end.min(text.len())].to_owned();
            let mut seen = BTreeSet::new();
            for (id, place) in anchors(parsed, slice, &settings["codeStyle"]["callouts"]) {
                if !seen.insert(id.clone()) {
                    found.push((MarkProblem::DuplicateAnchor(id.into()), place));
                }
            }
            for (index, b) in parsed.blocks().enumerate() {
                let glossary = matches!(&b.kind, BlockKind::Directive(name) if &**name == "terms");
                if let (true, Some(model), Some(range)) = (glossary, b.model.as_deref(), parsed.range(index)) {
                    let place = range.start.utf16..range.end.utf16;
                    found.extend(definitions(model, number, &mut entries).into_iter().map(|p| (p, place.clone())));
                }
            }
            if unmarked {
                let uses = crate::markup::unmarked(self.document(), &text, parsed.front.body).into_iter();
                found
                    .extend(uses.map(|u| (MarkProblem::UnmarkedUse { id: u.id.into(), text: u.text.into() }, u.range)));
            }
            let mut pictures = BTreeSet::new();
            for (index, b) in parsed.blocks().enumerate() {
                let Some(range) = parsed.range(index) else { continue };
                for a in b.annotations.iter().filter(|a| book_index::names_nothing(a, self.document().config())) {
                    let place = |n: i64| (range.start.utf16 as i64 + n).max(0) as usize;
                    found.push((MarkProblem::EmptyIndexMark, place(a.range.start)..place(a.range.end)));
                }
                let model = b.model.as_deref().filter(|m| m["kind"] == "image");
                if let (BlockKind::Resource(key), Some(file)) = (&b.kind, model.and_then(|m| m["file"].as_str())) {
                    if self.document().block_resource(b).is_some() {
                        pictures.insert(key.clone());
                    } else if !pictures.contains(key) {
                        let problem = MarkProblem::UnresolvedImage { file: file.into(), resource: key.clone() };
                        found.push((problem, range.start.utf16..range.end.utf16));
                    }
                }
            }
            #[cfg(feature = "csl")]
            self.unknown_citations(number, &mut found);
            for d in self.diagnostics() {
                let problem = match d.code {
                    "unreadableReferences" => MarkProblem::UnreadableReferences(d.message.as_str().into()),
                    "invalidFrontmatter" => MarkProblem::UnreadableFrontMatter(d.message.as_str().into()),
                    _ => continue,
                };
                if let Some(s) = d.source.filter(|s| s.chapter == number) {
                    found.push((problem, s.start.utf16..s.end.utf16));
                }
            }
            found.sort_by_key(|(_, place)| place.start);
            found.dedup();
            for (problem, place) in found {
                let ends = own.source.at_utf16(place.start).ok().zip(own.source.at_utf16(place.end).ok());
                let Some((start, end)) = ends else { continue };
                let source = SourceRange { chapter: number, start, end };
                out.push(MarkNotice { problem, source, page: self.page_of(number, start) });
            }
        }
        out
    }

    /// A name alone after `@` may be a person of a network, so only what is
    /// in brackets has to be a work.
    #[cfg(feature = "csl")]
    fn unknown_citations(&self, chapter: usize, found: &mut Vec<(MarkProblem, Range<usize>)>) {
        let Some(context) = self.citations().map(|c| c.context()) else { return };
        if context.references().items().is_empty() {
            return;
        }
        let rows = context.occurrences().iter().zip(context.clusters());
        for (o, cluster) in rows.filter(|(o, _)| o.block.chapter == chapter && o.caption.is_none()) {
            let Some(b) = self.block(o.block).filter(|_| o.raw.contains('[')) else { continue };
            let Some(span) = b.text.spans.get(o.span) else { continue };
            let Some(units) = span.replacement.clone().or_else(|| b.text.original_range(span.range.clone())) else {
                continue;
            };
            let Some(place) = self.source_units(o.block, units) else { continue };
            for item in cluster.items.iter().filter(|item| context.references().get(&item.id).is_none()) {
                let problem = MarkProblem::UnknownCitation(item.id.as_str().into());
                found.push((problem, place.start.utf16..place.end.utf16));
            }
        }
    }
}

/// What is wrong in a block of entries of the glossary. An entry repeated
/// with the same words in another chapter is right.
fn definitions(model: &Value, chapter: usize, entries: &mut BTreeMap<String, (usize, Value)>) -> Vec<MarkProblem> {
    let mut out = vec![];
    let mut define = |id: String, value: &Value| {
        if !value.is_object() {
            return None;
        }
        match entries.get_mut(&id) {
            Some((home, first)) => {
                let again = std::mem::replace(home, chapter) == chapter;
                (again || first != value).then(|| MarkProblem::DuplicateEntry(id.into()))
            }
            None => {
                entries.insert(id, (chapter, value.clone()));
                None
            }
        }
    };
    match model {
        Value::Null => (),
        Value::Array(list) => {
            for value in list {
                match glossary::field(value, "id") {
                    Some(id) => out.extend(define(id, value)),
                    None => out.push(MarkProblem::UnnamedEntry),
                }
            }
        }
        Value::Object(map) => match map.get("raw").and(map.get("error")).and_then(Value::as_str) {
            Some(error) => out.push(MarkProblem::UnreadableGlossary(error.lines().next().unwrap_or_default().into())),
            None => out.extend(map.iter().filter_map(|(id, value)| define(id.clone(), value))),
        },
        _ => out.push(MarkProblem::UnreadableGlossary("not a map of entries".into())),
    }
    out
}

/// The values of the `article` key that are wrong, each at its words or, if
/// they are written in another way, at the key.
#[cfg(feature = "publication")]
fn article_values(chapter: &ParsedChapter, text: &str, found: &mut Vec<(MarkProblem, Range<usize>)>) {
    let issues = crate::publication::scholarly::read_article(&chapter.front.metadata).1;
    let Some(front) = text.get(..chapter.front.body.utf8).filter(|_| !issues.is_empty()) else { return };
    let mut at = 0;
    let key = front.split_inclusive('\n').find_map(|line| {
        let start = at;
        at += line.len();
        let rest = line.strip_prefix("article")?;
        let space = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        rest[space..].starts_with(':').then_some(start..start + "article".len() + space + 1)
    });
    let from = key.as_ref().map_or(0, |k| k.start);
    for issue in issues {
        let own = issue.value.as_deref().and_then(|v| Some((front[from..].find(v)? + from, v.len())));
        let Some(place) = own.map(|(start, len)| start..start + len).or(key.clone()) else { continue };
        let units = |byte: usize| Offset::len_of(&front[..byte]).utf16;
        let problem = MarkProblem::ArticleValue {
            code: issue.code,
            path: issue.path.into(),
            value: issue.value.map(Into::into),
            message: issue.message.into(),
        };
        found.push((problem, units(place.start)..units(place.end)));
    }
}

fn invalid_attributes(chapter: &ParsedChapter, text: &str, found: &mut Vec<(MarkProblem, Range<usize>)>) {
    let mut at = chapter.front.body;
    let Some(body) = text.get(at.utf8..).filter(|s| !s.is_ascii()) else { return };
    let formulas = chapter.blocks().enumerate().filter(|(_, b)| matches!(b.kind, BlockKind::Math(_)));
    let formulas: Vec<_> = formulas.filter_map(|(i, _)| Some(chapter.range(i)?.bytes())).collect();
    for line in body.split_inclusive('\n') {
        let bytes = at.utf8..at.utf8 + line.trim_end_matches('\n').len();
        let formula = formulas.iter().any(|f| f.start <= bytes.end && f.end >= bytes.start);
        if line.contains('{') && !line.is_ascii() && !formula {
            for blob in attribute_blobs(line) {
                for key in invalid_keys(&line[blob.clone()]) {
                    let start = at.utf16 + Offset::len_of(&line[..blob.start + key.start]).utf16;
                    let name = &line[blob.start + key.start..blob.start + key.end];
                    let end = start + Offset::len_of(name).utf16;
                    found.push((MarkProblem::InvalidAttribute(name.into()), start..end));
                }
            }
        }
        at = at + Offset::len_of(line);
    }
}
